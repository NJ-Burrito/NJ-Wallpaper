//! The pets' tools, as plain data: marker strokes, costumes on icons and the nest's free spot. Everything here is a picture on the
//! overlay (pretend-only): it is tracked so "back to normal" can clear it in one call, and it is anchored to an icon by that icon's
//! name, so it follows the icon when the desktop re-lays out and is dropped when the icon is gone. Nothing here touches a file.
use super::brain::Item;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink { Doodle, Heart, Foot, Squiggle }

/// One marker stroke to draw. `at` is relative to the anchor icon's top-left, or absolute (backbuffer px) with no anchor.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeSpec { pub kind: Ink, pub anchor: Option<String>, pub at: (f32, f32), pub size: f32, pub color: u32, pub seed: u32, pub dur: f32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost { Party, Crown, Cap, Star, Heart, Tint, Tag }

#[derive(Debug, Clone, PartialEq)]
pub struct CostumeSpec { pub anchor: String, pub kind: Cost, pub color: u32 }

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke { pub spec: StrokeSpec, pub born: f32, /** seconds its icon has been missing */ pub lost: f32 }
#[derive(Debug, Clone, PartialEq)]
pub struct Costume { pub spec: CostumeSpec, pub born: f32, pub lost: f32 }

pub const MAX_STROKES: usize = 24;
pub const MAX_COSTUMES: usize = 8;
/// How long an icon may be missing from the map before what hangs on it is dropped.
pub const GONE_S: f32 = 12.0;
/// The cosmetic wipe after "back to normal", in seconds.
pub const WIPE_S: f32 = 0.7;

fn rng(seed: &mut u32) -> f32 { let mut x = *seed | 1; x ^= x << 13; x ^= x >> 17; x ^= x << 5; *seed = x; (x % 10_000) as f32 / 10_000.0 }

/// The points of a stroke, relative to its `at`, in drawing order. Footprints are the points themselves (one print each).
pub fn stroke_points(s: &StrokeSpec) -> Vec<(f32, f32)> {
    let mut seed = s.seed;
    let z = s.size;
    match s.kind {
        Ink::Heart => (0..=32).map(|i| { let t = i as f32 / 32.0 * TAU; (z * 0.5 * 16.0 * t.sin().powi(3) / 16.0 * 2.0, -z * 0.5 * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 16.0 * 2.0) }).collect(),
        Ink::Squiggle => (0..=36).map(|i| { let u = i as f32 / 36.0; (u * z * 3.0, (u * 5.0 * TAU).sin() * z * 0.16) }).collect(),
        Ink::Foot => (0..8).map(|i| { let u = i as f32; (u * z * 0.55, if i % 2 == 0 { -z * 0.18 } else { z * 0.18 } + (rng(&mut seed) - 0.5) * 2.0) }).collect(),
        Ink::Doodle => {
            // a loose spiral with a wobble: it reads as a scribble, and every seed gives its own
            let turns = 2.4 + rng(&mut seed);
            (0..=48).map(|i| { let u = i as f32 / 48.0; let a = u * turns * TAU; let r = z * 0.5 * (0.25 + 0.75 * u) + (rng(&mut seed) - 0.5) * z * 0.06; (a.cos() * r, a.sin() * r * 0.8) }).collect()
        }
    }
}

/// How many of `n` points are on the page `t` seconds into a stroke that takes `dur`.
pub fn revealed(n: usize, t: f32, dur: f32) -> usize { ((t / dur.max(0.1)).clamp(0.0, 1.0) * n as f32).ceil() as usize }

#[derive(Debug, Default, Clone)]
pub struct Tools {
    pub strokes: Vec<Stroke>,
    pub costumes: Vec<Costume>,
    /// Seconds since the tools started (drives the drawing of strokes).
    pub clock: f32,
    /// The cosmetic wipe's progress in seconds, while it runs.
    pub wipe: Option<f32>,
}

impl Tools {
    pub fn is_empty(&self) -> bool { self.strokes.is_empty() && self.costumes.is_empty() }

    pub fn add_stroke(&mut self, spec: StrokeSpec) {
        self.strokes.push(Stroke { spec, born: self.clock, lost: 0.0 });
        if self.strokes.len() > MAX_STROKES { self.strokes.remove(0); }
    }

    /// A costume on an icon replaces the one it already wears.
    pub fn add_costume(&mut self, spec: CostumeSpec) {
        self.costumes.retain(|c| c.spec.anchor != spec.anchor);
        self.costumes.push(Costume { spec, born: self.clock, lost: 0.0 });
        if self.costumes.len() > MAX_COSTUMES { self.costumes.remove(0); }
    }

    /// Back to normal: every stroke and costume is gone at once; the wipe is only the animation over the empty desktop.
    pub fn normal(&mut self) {
        if !self.is_empty() { self.wipe = Some(0.0); }
        self.strokes.clear();
        self.costumes.clear();
    }

    /// Advance the clock; true while something on the overlay is still animating (a stroke being drawn, a costume popping in, the wipe).
    pub fn tick(&mut self, dt: f32) -> bool {
        self.clock += dt;
        if let Some(w) = &mut self.wipe { *w += dt; if *w >= WIPE_S { self.wipe = None; return true; } }
        self.animating()
    }

    pub fn animating(&self) -> bool {
        self.wipe.is_some() || self.strokes.iter().any(|s| self.clock - s.born < s.spec.dur + 0.1) || self.costumes.iter().any(|c| self.clock - c.born < 0.5)
    }

    /// Follow the icons: drop what hangs on an icon that has been gone for `GONE_S` seconds (the icon map is re-read every few seconds
    /// and can be empty for a moment while the shell redraws, which must not take every hat with it). True when something was dropped.
    pub fn reanchor(&mut self, items: &[Item], dt: f32) -> bool {
        let (a, b) = (self.strokes.len(), self.costumes.len());
        let live = |n: &str| items.iter().any(|i| i.name == n);
        for s in &mut self.strokes { if s.spec.anchor.as_deref().map_or(true, live) { s.lost = 0.0; } else { s.lost += dt; } }
        for c in &mut self.costumes { if live(&c.spec.anchor) { c.lost = 0.0; } else { c.lost += dt; } }
        self.strokes.retain(|s| s.lost < GONE_S);
        self.costumes.retain(|c| c.lost < GONE_S);
        a != self.strokes.len() || b != self.costumes.len()
    }

    /// A stroke's points in backbuffer pixels, as far as they are drawn by now; None when its icon is not on the desktop.
    pub fn stroke_now(&self, s: &Stroke, items: &[Item]) -> Option<Vec<(f32, f32)>> {
        let o = match &s.spec.anchor { Some(n) => items.iter().find(|i| &i.name == n).map(|i| (i.l + s.spec.at.0, i.t + s.spec.at.1))?, None => s.spec.at };
        let pts = stroke_points(&s.spec);
        let n = revealed(pts.len(), self.clock - s.born, s.spec.dur);
        Some(pts.into_iter().take(n).map(|p| (o.0 + p.0, o.1 + p.1)).collect())
    }
}

/// How far a nest centred at `p` is from the nearest icon, as a margin: below 0 the nest's circle touches an icon or is within 14 units of one.
pub fn clearance(items: &[Item], p: (f32, f32), k: f32) -> f32 {
    items.iter().map(|i| {
        let (dx, dy) = ((p.0 - p.0.clamp(i.l, i.r)).abs(), (p.1 - p.1.clamp(i.t, i.b)).abs());
        dx.hypot(dy) - 52.0 * k - 14.0 * k
    }).fold(f32::MAX, f32::min)
}

/// Where the nest may go: inside the screen with a margin, above the taskbar line, clear of every icon and of the `avoid` points
/// (where it is now). `roll` gives fresh random numbers. Falls back to the best of the candidates when the desktop is crowded.
pub fn free_spot(items: &[Item], w: f32, _h: f32, k: f32, bottom: f32, avoid: &[(f32, f32)], roll: &mut dyn FnMut() -> u32) -> (f32, f32) {
    let r = 52.0 * k; // the nest's half size
    let (x0, x1, y0, y1) = (r + 20.0 * k, (w - r - 20.0 * k).max(r + 21.0 * k), r + 20.0 * k, (bottom - r - 10.0 * k).max(r + 21.0 * k));
    let clear = |p: (f32, f32)| clearance(items, p, k);
    let far = |p: (f32, f32)| avoid.iter().map(|a| (a.0 - p.0).hypot(a.1 - p.1)).fold(f32::MAX, f32::min);
    let mut best = ((w * 0.5, y1), f32::MIN);
    for _ in 0..80 {
        let p = (x0 + (roll() % 10_000) as f32 / 10_000.0 * (x1 - x0), y0 + (roll() % 10_000) as f32 / 10_000.0 * (y1 - y0));
        let (c, f) = (clear(p), far(p));
        if c >= 0.0 && f >= 220.0 * k { return p; }
        let score = c.min(0.0) * 4.0 + f.min(220.0 * k) / 8.0;
        if score > best.1 { best = (p, score); }
    }
    best.0
}

/// Screen position to a fraction of the screen and back (the nest is stored as fractions, so it survives another resolution).
pub fn to_frac(p: (f32, f32), w: f32, h: f32) -> (f32, f32) { ((p.0 / w).clamp(0.0, 1.0), (p.1 / h).clamp(0.0, 1.0)) }
pub fn from_frac(f: (f32, f32), w: f32, h: f32) -> (f32, f32) { (f.0.clamp(0.0, 1.0) * w, f.1.clamp(0.0, 1.0) * h) }


#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::icons::Kind;
    fn it(name: &str, x: f32, y: f32) -> Item { Item { name: name.into(), kind: Kind::Folder, l: x, t: y, r: x + 95.0, b: y + 120.0 } }
    fn spec(kind: Ink, anchor: Option<&str>) -> StrokeSpec { StrokeSpec { kind, anchor: anchor.map(Into::into), at: (10.0, 20.0), size: 40.0, color: 0x3FA34D, seed: 7, dur: 2.0 } }

    #[test]
    fn strokes_appear_as_they_are_drawn() {
        for k in [Ink::Doodle, Ink::Heart, Ink::Foot, Ink::Squiggle] {
            let p = stroke_points(&spec(k, None));
            assert!(p.len() >= 8 && p.iter().all(|q| q.0.is_finite() && q.1.is_finite()), "{k:?}");
            assert_eq!((revealed(p.len(), 0.0, 2.0), revealed(p.len(), 1.0, 2.0), revealed(p.len(), 9.0, 2.0)), (0, (p.len() + 1) / 2, p.len()));
        }
        let mut t = Tools::default();
        t.add_stroke(spec(Ink::Squiggle, None));
        assert!(t.tick(0.5), "a stroke being drawn keeps the overlay animating");
        let half = t.stroke_now(&t.strokes[0], &[]).unwrap().len();
        t.tick(1.0);
        assert!(t.stroke_now(&t.strokes[0], &[]).unwrap().len() > half, "it grows");
        t.tick(1.0);
        assert!(!t.tick(0.5), "a finished stroke is still: no repaint is needed");
    }

    #[test]
    fn tools_are_capped_and_a_costume_replaces_its_own() {
        let mut t = Tools::default();
        for i in 0..40 { t.add_stroke(StrokeSpec { seed: i, ..spec(Ink::Doodle, None) }); }
        assert_eq!(t.strokes.len(), MAX_STROKES);
        for i in 0..12 { t.add_costume(CostumeSpec { anchor: format!("f{i}"), kind: Cost::Party, color: 1 }); }
        assert_eq!(t.costumes.len(), MAX_COSTUMES);
        t.add_costume(CostumeSpec { anchor: "f11".into(), kind: Cost::Crown, color: 2 });
        assert_eq!((t.costumes.len(), t.costumes.last().unwrap().spec.kind), (MAX_COSTUMES, Cost::Crown), "the same icon wears one costume");
    }

    /// Strokes and costumes follow their icon and go when it goes (no hat floats where an icon used to be).
    #[test]
    fn anchored_tools_follow_their_icon_and_drop_with_it() {
        let mut t = Tools::default();
        t.add_stroke(spec(Ink::Heart, Some("Holiday")));
        t.add_stroke(spec(Ink::Doodle, None));
        t.add_costume(CostumeSpec { anchor: "Holiday".into(), kind: Cost::Cap, color: 1 });
        t.tick(5.0);
        let before = t.stroke_now(&t.strokes[0], &[it("Holiday", 100.0, 200.0)]).unwrap()[0];
        let after = t.stroke_now(&t.strokes[0], &[it("Holiday", 300.0, 400.0)]).unwrap()[0];
        assert_eq!((after.0 - before.0, after.1 - before.1), (200.0, 200.0), "the icon moved: the heart moved with it");
        assert!(!t.reanchor(&[it("Holiday", 1.0, 1.0)], 1.0));
        // the icon map is empty for a moment: nothing is dropped yet, and nothing is drawn while it is
        assert!(!t.reanchor(&[], 5.0) && t.stroke_now(&t.strokes[0], &[]).is_none() && t.strokes.len() == 2 && t.costumes.len() == 1);
        assert!(!t.reanchor(&[it("Holiday", 1.0, 1.0)], 1.0) && t.strokes[0].lost == 0.0, "the icon came back: the clock starts again");
        assert!(!t.reanchor(&[it("Other", 1.0, 1.0)], GONE_S - 1.0), "not gone long enough");
        assert!(t.reanchor(&[it("Other", 1.0, 1.0)], 2.0), "gone for good");
        assert_eq!((t.strokes.len(), t.costumes.len()), (1, 0), "only the free doodle is left");
        assert!(t.stroke_now(&Stroke { spec: spec(Ink::Heart, Some("Gone")), born: 0.0, lost: 0.0 }, &[]).is_none());
    }

    /// "Back to normal": nothing is left, at once; the wipe is only animation and ends by itself.
    #[test]
    fn back_to_normal_clears_everything_at_once() {
        let mut t = Tools::default();
        t.add_stroke(spec(Ink::Foot, None));
        t.add_costume(CostumeSpec { anchor: "A".into(), kind: Cost::Tag, color: 1 });
        t.normal();
        assert!(t.is_empty() && t.wipe == Some(0.0), "empty at once, the sweep starts");
        assert!(t.animating(), "the wipe repaints the overlay");
        t.tick(WIPE_S + 0.1);
        assert!(t.wipe.is_none() && t.is_empty() && !t.animating());
        let mut empty = Tools::default();
        empty.normal();
        assert!(empty.wipe.is_none(), "nothing to wipe, nothing to animate");
    }

    #[test]
    fn the_nest_goes_where_no_icon_is() {
        // a column of icons down the left side, like a real desktop
        let items: Vec<Item> = (0..8).map(|i| it(&format!("f{i}"), 20.0, 20.0 + i as f32 * 130.0)).collect();
        let k = 1.25;
        for seed in 1..60u32 {
            let mut s = seed.wrapping_mul(2654435761) | 1;
            let mut roll = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
            let p = free_spot(&items, 1920.0, 1200.0, k, 1160.0, &[(900.0, 600.0)], &mut roll);
            assert!(items.iter().all(|i| { let (dx, dy) = ((p.0 - p.0.clamp(i.l, i.r)).abs(), (p.1 - p.1.clamp(i.t, i.b)).abs()); dx.hypot(dy) >= 52.0 * k }), "seed {seed}: {p:?} touches an icon");
            assert!(p.0 > 60.0 && p.0 < 1860.0 && p.1 > 60.0 && p.1 < 1160.0, "seed {seed}: {p:?} is off the screen or on the taskbar");
            assert!((p.0 - 900.0).hypot(p.1 - 600.0) >= 220.0 * k, "seed {seed}: it moved too little");
        }
        // a nest on an icon is found, whether it was put there or an icon was dropped on it later
        assert!(clearance(&items, (60.0, 80.0), k) < 0.0 && clearance(&items, (1000.0, 600.0), k) > 0.0);
        assert!(clearance(&[], (60.0, 80.0), k) > 1.0e30, "no icons: nothing in the way");
        // a desktop full of icons still gives a spot on the screen
        let full: Vec<Item> = (0..14).flat_map(|c| (0..9).map(move |r| it(&format!("i{c}{r}"), 10.0 + c as f32 * 135.0, 10.0 + r as f32 * 128.0))).collect();
        let mut s = 5u32;
        let p = free_spot(&full, 1920.0, 1200.0, k, 1160.0, &[], &mut || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s });
        assert!(p.0.is_finite() && p.1.is_finite() && p.0 > 0.0 && p.1 > 0.0);
    }

    #[test]
    fn fractions_round_trip_and_clamp() {
        let f = to_frac((960.0, 300.0), 1920.0, 1200.0);
        assert_eq!(f, (0.5, 0.25));
        assert_eq!(from_frac(f, 3840.0, 2400.0), (1920.0, 600.0));
        assert_eq!(from_frac((2.0, -1.0), 100.0, 100.0), (100.0, 0.0), "a hand-edited file cannot put the nest off the screen");
    }
}
