//! The colony: what makes the second and third pet of any animal their own. One personality table (the same for frog, lizard, cricket
//! and penguin: slot 0 is the main pet, slot 1 the kinder one, slot 2 the grumpier one), one social decision, the names and the colour
//! variants. Pure: positions, dice and the clock come in as arguments, so every rule is testable. Nothing here knows an animal's art.
use super::brain::{Feel, Species};
use super::scrawl::{signature, Feeling};

/// Pets in a colony, at most.
pub const MAX: usize = 3;

/// A personality. Slot 0 is the identity: a lone pet behaves exactly as before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Persona {
    /// Chance, each time it is free and its cooldown is over, that it reaches out to a mate; seconds between two such moves.
    pub warmth: f32, pub cool: f32,
    /// Personal space (logical units) and the chance it shoos a mate that comes inside it.
    pub space: f32, pub touchy: f32,
    /// The mood it settles to, how much of a good thing it feels (1 = as before), the chance it gives away a meal it was handed,
    /// and the chance it answers a hello with a hop.
    pub bias: f32, pub joy: f32, pub share: f32, pub hop: f32,
}

pub fn persona(slot: u8) -> Persona {
    match slot {
        0 => Persona { warmth: 0.35, cool: 40.0, space: 70.0, touchy: 0.1, bias: 0.0, joy: 1.0, share: 0.3, hop: 0.3 },
        1 => Persona { warmth: 0.8, cool: 25.0, space: 40.0, touchy: 0.0, bias: 0.1, joy: 1.3, share: 0.9, hop: 0.8 },
        _ => Persona { warmth: 0.08, cool: 80.0, space: 170.0, touchy: 0.7, bias: -0.12, joy: 0.65, share: 0.0, hop: 0.05 },
    }
}

/// Seconds before a pet greets the same mate again.
pub const GREET_EVERY: f32 = 70.0;

/// What a pet knows of a mate: where it is, whether it is up and free (not carried or falling), how it feels and how hungry it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mate { pub slot: u8, pub species: Species, pub x: f32, pub y: f32, pub awake: bool, pub free: bool, pub feel: Feel, pub hunger: f32,
    /// Where its home is, when it has one.
    pub home: Option<(f32, f32)> }

/// How two pets go about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bond {
    /// Walks up and says hello.
    Greet,
    /// Tags along after a mate, hopping (play).
    Follow,
    /// Goes to bed: beside the main pet, or away from everyone.
    Bed,
    /// Moves off from a mate.
    Away,
    /// The cricket plays for a friend; the friend covers its ears, then bobs along.
    Serenade, Listen,
    /// The cricket sits down on the lizard's rock; the lizard looks at it.
    Perch, Stare,
    /// The frog kicks a ball to the penguin; the penguin kicks air.
    Ball, Fumble,
}

/// A note one pet leaves for another; the host carries it between frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mail { Hello, Shoo, Gift((f32, f32)),
    /// A tune begins; somebody sits on your rock; the owner of the rock is looking; a ball comes your way.
    Song, Perched, Glare, Pass }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Msg { pub to: u8, pub from: u8, pub mail: Mail }

/// The first awake mate (nearest to `at`) for which `ok` holds.
pub fn nearest<'a>(mates: &'a [Mate], at: (f32, f32), ok: impl Fn(&Mate) -> bool) -> Option<&'a Mate> {
    mates.iter().filter(|m| ok(m)).min_by(|a, b| (a.x - at.0).hypot(a.y - at.1).total_cmp(&(b.x - at.0).hypot(b.y - at.1)))
}

/// What a free pet does about its mates, if anything: shoo one that is too close (the touchy ones), or reach out. `r1`, `r2` are dice in 0..1;
/// `since` is the seconds since it last met each slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move { Shoo(u8), Reach(u8, Bond) }

pub fn decide(slot: u8, at: (f32, f32), kp: f32, mates: &[Mate], since: &[f32; MAX], r1: f32, r2: f32) -> Option<Move> {
    let p = persona(slot);
    if let Some(m) = nearest(mates, at, |m| m.awake && (m.x - at.0).hypot(m.y - at.1) < p.space * kp) {
        if r1 < p.touchy { return Some(Move::Shoo(m.slot)); }
    }
    if r2 >= p.warmth { return None; }
    // the mate it has not met for longest; ties go to the nearer one
    let m = mates.iter().filter(|m| m.awake && m.free).max_by(|a, b| {
        let (sa, sb) = (since[a.slot as usize % MAX], since[b.slot as usize % MAX]);
        sa.total_cmp(&sb).then_with(|| ((b.x - at.0).hypot(b.y - at.1)).total_cmp(&(a.x - at.0).hypot(a.y - at.1)))
    })?;
    if since[m.slot as usize % MAX] >= GREET_EVERY { Some(Move::Reach(m.slot, Bond::Greet)) }
    else if r1 < p.hop { Some(Move::Reach(m.slot, Bond::Follow)) }
    else { None }
}

/// Where a pet bedding down goes (None = sleeps where it is): the kinder one beside the main pet, the grumpy one away from whoever is near
/// (`dir` is -1 or 1, a die for the side), the main one stays put.
pub fn bed_spot(slot: u8, at: (f32, f32), kp: f32, mates: &[Mate], dir: f32, bounds: (f32, f32)) -> Option<(f32, f32)> {
    let side = |x: f32| x.clamp(40.0 * kp, bounds.0 - 40.0 * kp);
    match slot {
        0 => None,
        1 => {
            let m = mates.iter().find(|m| m.slot == 0)?;
            let beside = (side(m.x + dir * 64.0 * kp), m.y + 4.0 * kp);
            ((beside.0 - at.0).hypot(beside.1 - at.1) > 30.0 * kp).then_some(beside)
        }
        _ => {
            let reach = persona(slot).space * 1.5 * kp;
            let m = nearest(mates, at, |_| true)?;
            let d = (m.x - at.0).hypot(m.y - at.1);
            if d >= reach { return None; }
            // away from the nearest, along the floor, to the roomier side
            let away = if at.0 >= m.x { 1.0 } else { -1.0 };
            let x = at.0 + away * (reach - d + 40.0 * kp);
            let x = if x < 40.0 * kp || x > bounds.0 - 40.0 * kp { at.0 - away * (reach - d + 40.0 * kp) } else { x };
            Some((side(x), at.1))
        }
    }
}

// ---------------------------------------------------------------- names and lines

/// The pet's own name: the animal's (`scrawl::signature`) for the main pet, "<name> Jr" for the kinder one, "Old <name>" for the grumpier one.
pub fn name(sp: Species, slot: u8, ar: bool) -> String {
    let base = signature(sp, ar);
    match (slot, ar) { (0, _) => base.to_string(), (1, false) => format!("{base} Jr"), (1, true) => format!("{base} الصغير"),
        (_, false) => format!("Old {base}"), (_, true) => format!("{base} العجوز") }
}

/// What it feels about another slot, for a scribble about them: the kind love everyone, the main one puts up with all, the grumpy one
/// cannot stand the cheerful one.
pub fn opinion(me: u8, other: u8) -> Feeling {
    if me >= 2 && other == 1 { Feeling::Hate } else { Feeling::Like }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say { Hello, Reply, Shoo, Sorry, Gift, Thanks, Follow }

/// A line for a social moment, in the voice of the speaker's personality; `n` is the mate's name.
pub fn say(s: Say, slot: u8, n: &str, ar: bool) -> String {
    let (en, a): (String, String) = match (s, slot.min(2)) {
        (Say::Hello, 0) => (format!("Hello, {n}."), format!("مرحبًا يا {n}.")),
        (Say::Hello, 1) => (format!("Hi {n}! Let's play!"), format!("أهلًا يا {n}! هيا نلعب!")),
        (Say::Hello, _) => (format!("…Oh. It's you, {n}."), format!("…آه. أنت يا {n}.")),
        (Say::Reply, 0) => (format!("Hi {n}!"), format!("أهلًا يا {n}!")),
        (Say::Reply, 1) => (format!("Hi {n}! Yay!"), format!("أهلًا يا {n}! هيه!")),
        (Say::Reply, _) => ("Hmph.".to_string(), "همم.".to_string()),
        (Say::Shoo, 0) => ("Hey, give me room.".to_string(), "هيه، أعطني مساحة.".to_string()),
        (Say::Shoo, _) => (format!("Hmph! My space, {n}!"), format!("همم! هذا مكاني يا {n}!")),
        (Say::Sorry, 1) => (format!("Oops, sorry {n}!"), format!("آسف يا {n}!")),
        (Say::Sorry, 0) => ("Fine, fine.".to_string(), "حسنًا، حسنًا.".to_string()),
        (Say::Sorry, _) => ("Hmph!".to_string(), "همم!".to_string()),
        (Say::Gift, _) => (format!("Here, {n}, have this!"), format!("تفضّل يا {n}، هذه لك!")),
        (Say::Thanks, 2) => ("…thanks.".to_string(), "…شكرًا.".to_string()),
        (Say::Thanks, _) => (format!("Thanks, {n}!"), format!("شكرًا يا {n}!")),
        (Say::Follow, _) => (format!("Wait for me, {n}!"), format!("انتظرني يا {n}!")),
    };
    if ar { a } else { en }
}

// ---------------------------------------------------------------- colour variants

/// How a slot's colours move: the share of the way to white a mid tone is lifted by, the lightness factor, the saturation factor.
fn shift(slot: u8) -> Option<(f32, f32, f32)> {
    match slot { 0 => None, 1 => Some((0.2, 1.0, 1.16)), _ => Some((0.0, 0.68, 0.96)) }
}

/// The hue, saturation and lightness of a colour (0..1 channels), to measure that a variant keeps its hue.
#[cfg(test)]
fn hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx - mn < 1e-6 { return (0.0, 0.0, l); }
    let d = mx - mn;
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, s, l)
}

fn luma(c: (f32, f32, f32)) -> f32 { 0.2126 * c.0 + 0.7152 * c.1 + 0.0722 * c.2 }

/// A colour (straight, not premultiplied, 0..1 each) as the slot wears it. Only straight arithmetic on the channels, so the hue cannot
/// move: a mid tone is lifted towards white (brighter variant) or every channel is scaled down (dimmer one, so a cream belly stays a pale
/// cream and not a yellow), then the colour is pushed away from, or pulled towards, its own grey. The darkest tones (outlines, pupils)
/// hardly rise in the brighter variant, so the drawing keeps its line.
pub fn tint(c: (f32, f32, f32), slot: u8) -> (f32, f32, f32) {
    let Some((lift, gain, sat)) = shift(slot) else { return c };
    let t = ((luma(c) - 0.12) / 0.26).clamp(0.0, 1.0);
    let t = lift * t * t * (3.0 - 2.0 * t);
    let m = |v: f32| (v + (1.0 - v) * t) * gain;
    let (r, g, b) = (m(c.0), m(c.1), m(c.2));
    let l = luma((r, g, b));
    let s = |v: f32| (l + (v - l) * sat).clamp(0.0, 1.0);
    (s(r), s(g), s(b))
}

/// `0xRRGGBB` through `tint`.
pub fn tint_rgb(c: u32, slot: u8) -> u32 {
    if shift(slot).is_none() { return c; }
    let f = |v: u32| (v & 255) as f32 / 255.0;
    let (r, g, b) = tint((f(c >> 16), f(c >> 8), f(c)), slot);
    let q = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    q(r) << 16 | q(g) << 8 | q(b)
}

/// Tint a premultiplied BGRA sprite sheet in place. Transparent pixels stay transparent (nothing is added to them), and a half-covered
/// edge pixel is unpremultiplied first, so the edge keeps its colour.
pub fn tint_bgra(px: &mut [u8], slot: u8) {
    if shift(slot).is_none() { return; }
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as f32;
        if a == 0.0 { continue; }
        let u = |v: u8| (v as f32 / a).min(1.0);
        let (r, g, b) = tint((u(p[2]), u(p[1]), u(p[0])), slot);
        p[2] = (r * a).round() as u8; p[1] = (g * a).round() as u8; p[0] = (b * a).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::SPECIES;

    /// Each animal's own name gets a variant: "Froggo", "Froggo Jr", "Old Froggo", and in Arabic too; all different, none empty.
    #[test]
    fn every_pet_has_its_own_name_in_both_languages() {
        for sp in SPECIES {
            for ar in [false, true] {
                let n: Vec<String> = (0..3).map(|s| name(sp, s, ar)).collect();
                assert_eq!(n[0], signature(sp, ar), "the main pet keeps the animal's own name");
                assert!(n[1].starts_with(&n[0]) && n[2].contains(&n[0]) && n[0] != n[1] && n[1] != n[2] && n[0] != n[2], "{n:?}");
            }
        }
        assert_eq!((name(Species::Frog, 1, false), name(Species::Frog, 2, false)), ("Froggo Jr".into(), "Old Froggo".into()));
        assert_eq!((name(Species::Frog, 1, true), name(Species::Frog, 2, true)), ("ضفدوع الصغير".into(), "ضفدوع العجوز".into()));
    }

    /// The second is brighter and the third dimmer, in every hue the animals wear, and the hue itself does not move.
    #[test]
    fn the_variants_keep_the_hue_and_differ_in_light() {
        let colours = [(0.24, 0.62, 0.30), (0.90, 0.46, 0.18), (0.54, 0.39, 0.82), (0.20, 0.45, 0.85), (0.96, 0.60, 0.17), (0.64, 0.80, 0.29), (0.35, 0.45, 0.66)];
        for c in colours {
            let (h0, ..) = hsl(c.0, c.1, c.2);
            let (b, d) = (tint(c, 1), tint(c, 2));
            assert!(luma(d) < luma(c) && luma(c) < luma(b), "{c:?}: dimmer {:.3} < main {:.3} < brighter {:.3}", luma(d), luma(c), luma(b));
            for v in [b, d] {
                let (h1, ..) = hsl(v.0, v.1, v.2);
                let dh = ((h1 - h0 + 540.0) % 360.0 - 180.0).abs();
                assert!(dh < 3.0, "{c:?} -> {v:?}: the hue moved {dh:.1} degrees");
            }
            assert_eq!(tint(c, 0), c, "the main pet keeps its colours");
        }
    }

    /// Line stays line: the darkest tones (outline, pupil) stay dark in both variants, and white stays the lightest tone of the brighter one.
    #[test]
    fn outlines_and_whites_stay_readable() {
        let ink = (0.08, 0.07, 0.10);
        for slot in [1u8, 2] { assert!(luma(tint(ink, slot)) < 0.14, "slot {slot}: the outline stays dark"); }
        assert!(luma(tint((1.0, 1.0, 1.0), 1)) > 0.98);
        let belly = tint((0.97, 0.96, 0.92), 2);
        assert!(luma(belly) < 0.75 && luma(belly) > 0.45, "a dimmer white is still a light tone: {belly:?}");
        assert!(luma(belly) - luma(tint(ink, 2)) > 0.4, "outline against belly keeps its contrast");
        assert_eq!(tint_rgb(0xF59A2C, 0), 0xF59A2C);
        assert!(tint_rgb(0xF59A2C, 1) != 0xF59A2C && tint_rgb(0xF59A2C, 2) != 0xF59A2C);
    }

    /// Transparent pixels stay transparent (an additive lift on a premultiplied pixel would paint a box); an edge pixel keeps its colour.
    #[test]
    fn tinting_a_sheet_never_paints_the_empty_cells() {
        let mut empty = vec![0u8; 64];
        for slot in [1u8, 2] { tint_bgra(&mut empty, slot); assert!(empty.iter().all(|&b| b == 0), "slot {slot}"); }
        // a half-covered orange pixel (premultiplied BGRA)
        let a = 128u8;
        let px = [(47.0f32 * 0.5) as u8, (117.0f32 * 0.5) as u8, (229.0f32 * 0.5) as u8, a];
        for slot in [1u8, 2] {
            let mut p = px;
            tint_bgra(&mut p, slot);
            assert_eq!(p[3], a);
            let (h0, ..) = hsl(229.0, 117.0, 47.0);
            let (h1, ..) = hsl(p[2] as f32, p[1] as f32, p[0] as f32);
            assert!((h1 - h0).abs() < 4.0 && p[2] <= a && p[1] <= a && p[0] <= a, "slot {slot}: {p:?}");
        }
        let mut same = px; tint_bgra(&mut same, 0); assert_eq!(same, px, "slot 0 is untouched");
    }

    fn mate(slot: u8, x: f32, y: f32) -> Mate { Mate { slot, species: Species::Frog, home: None, x, y, awake: true, free: true, feel: Feel::Content, hunger: 0.0 } }

    /// How often each personality does what, over many dice (never one lucky seed): the kinder pet reaches out most and never shoos, the
    /// grumpy one shoos a mate that stands too close and almost never reaches out.
    #[test]
    fn personalities_decide_differently() {
        let dice = |f: &dyn Fn(f32, f32) -> Option<Move>| {
            let n = 40usize;
            let all: Vec<Option<Move>> = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| f((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32)).collect();
            (all.iter().filter(|m| matches!(m, Some(Move::Reach(..)))).count() as f32 / all.len() as f32, all.iter().filter(|m| matches!(m, Some(Move::Shoo(_)))).count() as f32 / all.len() as f32)
        };
        let met = [GREET_EVERY + 1.0; MAX];
        // each one has a mate 100 px away and another far off
        let (main_reach, main_shoo) = dice(&|a, b| decide(0, (0.0, 0.0), 1.0, &[mate(1, 100.0, 0.0), mate(2, 1000.0, 0.0)], &met, a, b));
        let (kind_reach, kind_shoo) = dice(&|a, b| decide(1, (0.0, 0.0), 1.0, &[mate(0, 100.0, 0.0), mate(2, 1000.0, 0.0)], &met, a, b));
        let (grump_reach, grump_shoo) = dice(&|a, b| decide(2, (0.0, 0.0), 1.0, &[mate(0, 100.0, 0.0), mate(1, 1000.0, 0.0)], &met, a, b));
        assert!(kind_reach > main_reach && main_reach > grump_reach, "reach: kind {kind_reach} > main {main_reach} > grumpy {grump_reach}");
        assert_eq!(kind_shoo, 0.0, "the kinder pet never shoos");
        assert!(grump_shoo > 0.5 && grump_shoo > main_shoo, "the grumpy pet shoos a mate inside its space: {grump_shoo} vs {main_shoo}");
        // alone, nothing happens
        assert_eq!(decide(1, (0.0, 0.0), 1.0, &[], &met, 0.0, 0.0), None);
    }

    /// A mate met a moment ago is not greeted again; it is played with instead (the kinder pet) or left alone.
    #[test]
    fn a_recent_hello_is_not_repeated() {
        let mates = [mate(0, 200.0, 0.0)];
        assert_eq!(decide(1, (0.0, 0.0), 1.0, &mates, &[GREET_EVERY + 1.0; MAX], 0.99, 0.0), Some(Move::Reach(0, Bond::Greet)));
        assert_eq!(decide(1, (0.0, 0.0), 1.0, &mates, &[5.0; MAX], 0.99, 0.0), None, "met five seconds ago, not in the mood to play");
        assert_eq!(decide(1, (0.0, 0.0), 1.0, &mates, &[5.0; MAX], 0.0, 0.0), Some(Move::Reach(0, Bond::Follow)));
    }

    /// Bedtime: the kinder pet sleeps next to the main pet, the grumpy one keeps its distance, the main one stays where it is.
    #[test]
    fn bedtime_spots_follow_the_personality() {
        let mates = [mate(0, 600.0, 500.0), mate(1, 640.0, 500.0), mate(2, 560.0, 500.0)];
        assert_eq!(bed_spot(0, (600.0, 500.0), 1.0, &mates[1..], 1.0, (1920.0, 1200.0)), None);
        let k = bed_spot(1, (1200.0, 300.0), 1.0, &mates[..1], 1.0, (1920.0, 1200.0)).expect("goes to the main pet");
        assert!((k.0 - 600.0).hypot(k.1 - 500.0) < 80.0, "beside it: {k:?}");
        let g = bed_spot(2, (560.0, 500.0), 1.0, &mates[..2], 1.0, (1920.0, 1200.0)).expect("too close: moves off");
        assert!((g.0 - 600.0).abs() > 200.0, "away from the nearest: {g:?}");
        assert_eq!(bed_spot(2, (1500.0, 500.0), 1.0, &mates[..2], 1.0, (1920.0, 1200.0)), None, "already far enough");
    }

    /// The grumpy pet cannot stand the cheerful one; nobody else minds anyone.
    #[test]
    fn opinions_have_one_grudge() {
        assert_eq!(opinion(2, 1), Feeling::Hate);
        assert_eq!([(0, 1), (0, 2), (1, 0), (1, 2), (2, 0)].map(|(a, b)| opinion(a, b)), [Feeling::Like; 5]);
    }

    /// Every line has words in both languages for every speaker.
    #[test]
    fn every_line_is_spoken_in_both_languages() {
        for s in [Say::Hello, Say::Reply, Say::Shoo, Say::Sorry, Say::Gift, Say::Thanks, Say::Follow] {
            for slot in 0..3u8 { for ar in [false, true] { assert!(!say(s, slot, "Zizo", ar).is_empty(), "{s:?} {slot} {ar}"); } }
        }
        assert!(say(Say::Hello, 1, "Zizo", false).contains("Zizo") && say(Say::Hello, 1, "زيزو", true).contains("زيزو"));
    }
}
