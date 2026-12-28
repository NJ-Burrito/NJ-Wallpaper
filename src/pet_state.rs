//! The pets' live status for the settings window, which is a separate process: the wallpaper host writes a tiny
//! JSON file every few seconds (and when a mood or the hunger moves visibly) and the settings page polls it through
//! the "petstate" command. It lives outside `src/pet/` because the pet module itself never writes anything.
use crate::pet::brain::{Feel, Species};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A status older than this many seconds means the wallpaper is not running (or the pet is off).
pub const STALE_S: u64 = 20;
/// The host rewrites an unchanged status this often so the page can tell it is alive.
const KEEPALIVE: Duration = Duration::from_secs(8);

/// Next to the config file in a dev run (`NJW_CONFIG`), otherwise in `%LOCALAPPDATA%\NJ-Wallpaper`.
pub fn path() -> PathBuf {
    match std::env::var_os("NJW_CONFIG") {
        Some(p) => PathBuf::from(p).with_extension("pet.json"),
        None => crate::install::dir().join("pet-state.json"),
    }
}

fn feel_name(f: Feel) -> &'static str {
    match f { Feel::Happy => "Happy", Feel::Content => "Content", Feel::Annoyed => "Annoyed", Feel::Angry => "Angry", Feel::Dizzy => "Dizzy" }
}
fn animal_name(s: Species) -> &'static str {
    match s { Species::Frog => "Frog", Species::Penguin => "Penguin", Species::Lizard => "Lizard", Species::Cricket => "Cricket" }
}

/// Where each pet's home is, as a fraction of the screen (its home on the overlay): (animal, slot, where). Kept here, never as a desktop file.
/// The main pet's (slot 0) are the file's "nests" as before; the colony's other pets' are "nests_more": animal -> slot -> where.
pub type Homes = [(Species, u8, (f32, f32))];

/// The status as JSON text: one entry per pet, hunger as a fraction (1.0 = hungry enough to hunt), rounded to 1 %, and the nests.
pub fn render(stats: &[(Species, Feel, f32)], homes: &Homes, unix: u64) -> String {
    // the stats come in slot order: 0 the main pet, 1 the kinder one, 2 the grumpier one, each with its own name (see `pet::colony`)
    let pets: Vec<Value> = stats.iter().enumerate().map(|(i, &(s, f, h))| {
        let of = if stats.iter().filter(|e| e.0 == s).count() == 1 { 0 } else { i as u8 }; // the only one of its kind goes by its plain name
        json!({"animal": animal_name(s), "slot": i, "name": crate::pet::colony::name(s, of, false), "name_ar": crate::pet::colony::name(s, of, true),
        "feel": feel_name(f), "hunger": (h.clamp(0.0, 1.5) as f64 * 100.0).round() / 100.0})}).collect();
    let at = |(x, y): (f32, f32)| json!([(x as f64 * 1000.0).round() / 1000.0, (y as f64 * 1000.0).round() / 1000.0]);
    let nests: serde_json::Map<String, Value> = homes.iter().filter(|h| h.1 == 0).map(|&(s, _, p)| (animal_name(s).to_string(), at(p))).collect();
    let mut more = serde_json::Map::new();
    for &(s, slot, p) in homes.iter().filter(|h| h.1 > 0) {
        more.entry(animal_name(s).to_string()).or_insert_with(|| json!({})).as_object_mut().map(|m| m.insert(slot.to_string(), at(p)));
    }
    json!({"ts": unix, "pets": pets, "nests": nests, "nests_more": more}).to_string()
}

/// The nests an earlier run stored (an old file without them gives none; a bad number is skipped).
pub fn read_homes() -> Vec<(Species, u8, (f32, f32))> {
    let v: Option<Value> = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok());
    v.map(|v| homes_of(&v)).unwrap_or_default()
}

pub fn homes_of(v: &Value) -> Vec<(Species, u8, (f32, f32))> {
    let point = |a: &Value| -> Option<(f32, f32)> {
        let a = a.as_array()?;
        let (x, y) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
        ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x as f32, y as f32))
    };
    let mut out = Vec::new();
    for s in [Species::Frog, Species::Penguin, Species::Lizard, Species::Cricket] {
        if let Some(p) = point(&v["nests"][animal_name(s)]) { out.push((s, 0, p)); }
        for slot in 1..crate::pet::colony::MAX as u8 { if let Some(p) = point(&v["nests_more"][animal_name(s)][slot.to_string()]) { out.push((s, slot, p)); } }
    }
    out
}

fn unix() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Keeps the file current: `last` is what was written and `at` when; writes when the content moved or the keepalive is due.
pub struct Publisher { last: String, at: Option<Instant>, file: PathBuf }
impl Publisher {
    pub fn new() -> Publisher { Publisher::to(path()) }
    pub fn to(file: PathBuf) -> Publisher { Publisher { last: String::new(), at: None, file } }
    /// True when this call wrote the file.
    pub fn publish(&mut self, stats: &[(Species, Feel, f32)], homes: &Homes, now: Instant) -> bool {
        let body = render(stats, homes, 0);
        let due = self.at.map_or(true, |t| now.duration_since(t) >= KEEPALIVE);
        if body == self.last && !due { return false; }
        self.last = body;
        self.at = Some(now);
        if let Some(d) = self.file.parent() { let _ = std::fs::create_dir_all(d); }
        std::fs::write(&self.file, render(stats, homes, unix())).is_ok()
    }
}

/// What the settings page shows: the pets and whether the status is fresh (the wallpaper wrote it lately).
pub fn read() -> Value { read_from(&path()) }

pub fn read_from(file: &std::path::Path) -> Value {
    let text = std::fs::read_to_string(file).ok();
    let v: Option<Value> = text.and_then(|t| serde_json::from_str(&t).ok());
    let Some(v) = v else { return json!({"fresh": false, "pets": []}) };
    parse(&v, unix())
}

/// Pure half of `read`: the file's JSON and the time now.
pub fn parse(v: &Value, now: u64) -> Value {
    let ts = v["ts"].as_u64().unwrap_or(0);
    let fresh = now.saturating_sub(ts) <= STALE_S && ts > 0;
    json!({"fresh": fresh, "pets": if fresh { v["pets"].clone() } else { json!([]) }})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_round_trips_and_goes_stale() {
        let s = render(&[(Species::Frog, Feel::Happy, 0.4567), (Species::Frog, Feel::Angry, 2.5)], &[], 1000);
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["pets"][0]["animal"], "Frog");
        assert_eq!((v["pets"][0]["slot"].as_u64(), v["pets"][0]["name"].as_str(), v["pets"][0]["name_ar"].as_str()), (Some(0), Some("Froggo"), Some("ضفدوع")));
        assert_eq!((v["pets"][1]["slot"].as_u64(), v["pets"][1]["name"].as_str(), v["pets"][1]["name_ar"].as_str()), (Some(1), Some("Froggo Jr"), Some("ضفدوع الصغير")), "the second pet is named for what it is");
        assert_eq!(v["pets"][0]["feel"], "Happy");
        assert!((v["pets"][0]["hunger"].as_f64().unwrap() - 0.46).abs() < 1e-6, "rounded to 1 %");
        assert_eq!(v["pets"][1]["hunger"], 1.5, "capped");
        let fresh = parse(&v, 1000 + STALE_S);
        assert_eq!((fresh["fresh"].as_bool(), fresh["pets"].as_array().map(|a| a.len())), (Some(true), Some(2)));
        let old = parse(&v, 1000 + STALE_S + 1);
        assert_eq!((old["fresh"].as_bool(), old["pets"].as_array().map(|a| a.len())), (Some(false), Some(0)), "a dead wallpaper shows nothing");
        assert_eq!(parse(&json!({}), 5)["fresh"], false);
    }

    /// An unchanged status is not rewritten every frame; a changed one is written at once.
    #[test]
    fn publisher_writes_on_change_or_keepalive() {
        let dir = std::env::temp_dir().join(format!("njw-petstate-{}", std::process::id()));
        let file = dir.join("c.pet.json");
        let mut p = Publisher::to(file.clone());
        let t0 = Instant::now();
        let a = [(Species::Lizard, Feel::Content, 0.2)];
        assert!(p.publish(&a, &[], t0), "first write");
        assert!(!p.publish(&a, &[], t0 + Duration::from_secs(1)), "unchanged, keepalive not due");
        assert!(p.publish(&[(Species::Lizard, Feel::Annoyed, 0.2)], &[], t0 + Duration::from_secs(2)), "a mood change is written");
        let home = [(Species::Lizard, 0u8, (0.8f32, 0.6f32)), (Species::Lizard, 1, (0.3, 0.7))];
        assert!(p.publish(&[(Species::Lizard, Feel::Annoyed, 0.2)], &home, t0 + Duration::from_secs(3)), "a moved nest is written at once");
        assert!(p.publish(&[(Species::Lizard, Feel::Annoyed, 0.2)], &home, t0 + Duration::from_secs(12)), "keepalive");
        let back = read_from(&file);
        assert_eq!(back["fresh"], true);
        assert_eq!(back["pets"][0]["feel"], "Annoyed");
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(homes_of(&raw), vec![(Species::Lizard, 0, (0.8, 0.6)), (Species::Lizard, 1, (0.3, 0.7))], "the homes are stored as screen fractions in the status file");
    }

    /// The nests survive a restart; an older file without them, or one with nonsense, is still read.
    #[test]
    fn nests_read_back_and_old_files_still_load() {
        let v: Value = serde_json::from_str(&render(&[], &[(Species::Frog, 0, (0.25, 0.75)), (Species::Frog, 2, (0.5, 0.5)), (Species::Penguin, 0, (0.9, 0.1))], 5)).unwrap();
        assert_eq!(homes_of(&v), vec![(Species::Frog, 0, (0.25, 0.75)), (Species::Frog, 2, (0.5, 0.5)), (Species::Penguin, 0, (0.9, 0.1))], "each pet of a colony keeps its own home");
        assert!(v["nests"]["Frog"].is_array() && v["nests_more"]["Frog"]["2"].is_array() && v["nests_more"]["Frog"]["1"].is_null(), "slot 0 stays in the old key, the others are filed by slot");
        assert!(homes_of(&json!({"ts": 5, "pets": []})).is_empty(), "a file from before the nests");
        assert!(homes_of(&json!({"nests": {"Frog": [3.0, 0.5], "Lizard": "x", "Cricket": [0.5]}, "nests_more": {"Frog": {"1": [2.0, 0.1], "7": [0.5, 0.5], "2": "x"}}})).is_empty(), "off-screen or malformed entries are dropped");
        assert_eq!(parse(&v, 5)["fresh"], true, "the settings page still reads the pets");
    }
}
