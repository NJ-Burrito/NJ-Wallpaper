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

/// The status as JSON text: one entry per pet, hunger as a fraction (1.0 = hungry enough to hunt), rounded to 1 %.
pub fn render(stats: &[(Species, Feel, f32)], unix: u64) -> String {
    let pets: Vec<Value> = stats.iter().map(|&(s, f, h)| json!({"animal": animal_name(s), "feel": feel_name(f), "hunger": (h.clamp(0.0, 1.5) as f64 * 100.0).round() / 100.0})).collect();
    json!({"ts": unix, "pets": pets}).to_string()
}

fn unix() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Keeps the file current: `last` is what was written and `at` when; writes when the content moved or the keepalive is due.
pub struct Publisher { last: String, at: Option<Instant>, file: PathBuf }
impl Publisher {
    pub fn new() -> Publisher { Publisher::to(path()) }
    pub fn to(file: PathBuf) -> Publisher { Publisher { last: String::new(), at: None, file } }
    /// True when this call wrote the file.
    pub fn publish(&mut self, stats: &[(Species, Feel, f32)], now: Instant) -> bool {
        let body = render(stats, 0);
        let due = self.at.map_or(true, |t| now.duration_since(t) >= KEEPALIVE);
        if body == self.last && !due { return false; }
        self.last = body;
        self.at = Some(now);
        if let Some(d) = self.file.parent() { let _ = std::fs::create_dir_all(d); }
        std::fs::write(&self.file, render(stats, unix())).is_ok()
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
        let s = render(&[(Species::Frog, Feel::Happy, 0.4567), (Species::Frog, Feel::Angry, 2.5)], 1000);
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["pets"][0]["animal"], "Frog");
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
        assert!(p.publish(&a, t0), "first write");
        assert!(!p.publish(&a, t0 + Duration::from_secs(1)), "unchanged, keepalive not due");
        assert!(p.publish(&[(Species::Lizard, Feel::Annoyed, 0.2)], t0 + Duration::from_secs(2)), "a mood change is written");
        assert!(p.publish(&[(Species::Lizard, Feel::Annoyed, 0.2)], t0 + Duration::from_secs(11)), "keepalive");
        let back = read_from(&file);
        assert_eq!(back["fresh"], true);
        assert_eq!(back["pets"][0]["feel"], "Annoyed");
    }
}
