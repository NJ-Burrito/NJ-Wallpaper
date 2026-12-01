//! The pets' tools, as plain data: marker strokes, costumes on icons and the nest's free spot. Everything here is a picture on the
//! overlay (pretend-only): it is tracked so "back to normal" can clear it in one call, and it is anchored to an icon by that icon's
//! name, so it follows the icon when the desktop re-lays out and is dropped when the icon is gone. Nothing here touches a file.
use super::brain::{Item, Species};
use super::scrawl;
use super::toybox::ToyBody;
use std::f32::consts::TAU;

/// What a marker stroke draws: the four doodles; words written with a clip-wipe (`Words`, and the animal's signature `Sign`, which ends
/// with its mark); an animal as a child draws it; the cross-out and the angry mark of a dislike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink { Doodle, Heart, Foot, Squiggle, Words, Sign(Species), Portrait(Species), Cross, Anger }

impl Ink { pub fn is_text(self) -> bool { matches!(self, Ink::Words | Ink::Sign(_)) } }

/// One marker stroke to draw. `at` is relative to the anchor icon's top-left, or absolute (backbuffer px) with no anchor. A stroke starts
/// `delay` seconds after it was added and takes `dur` seconds to draw. Words: `size` is the font size in px, `at` is where the line
/// starts (its right edge for right-to-left text) and `text` is what is written. Other kinds: `size` is the side of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeSpec { pub kind: Ink, pub anchor: Option<String>, pub at: (f32, f32), pub size: f32, pub color: u32, pub seed: u32, pub dur: f32, pub text: String, pub delay: f32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost { Party, Crown, Cap, Star, Heart, Tint, Tag }

#[derive(Debug, Clone, PartialEq)]
pub struct CostumeSpec { pub anchor: String, pub kind: Cost, pub color: u32 }

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke { pub spec: StrokeSpec, pub born: f32, /** seconds its icon has been missing */ pub lost: f32 }
#[derive(Debug, Clone, PartialEq)]
pub struct Costume { pub spec: CostumeSpec, pub born: f32, pub lost: f32 }

/// A scribble is several strokes (the picture or the words, then the signature) added together: past the cap the oldest scribble goes whole.
pub const MAX_STROKES: usize = 60;
pub const MAX_COSTUMES: usize = 8;
/// How long an icon may be missing from the map before what hangs on it is dropped.
pub const GONE_S: f32 = 12.0;
/// The cosmetic wipe after "back to normal", in seconds.
pub const WIPE_S: f32 = 0.7;

fn rng(seed: &mut u32) -> f32 { let mut x = *seed | 1; x ^= x << 13; x ^= x >> 17; x ^= x << 5; *seed = x; (x % 10_000) as f32 / 10_000.0 }

/// The pen paths of a stroke, relative to its `at`, in drawing order (a pen lift between paths). Footprints are the points themselves
/// (one print each). Words have no paths: they are written by a wipe (`words_box`).
pub fn stroke_paths(s: &StrokeSpec) -> Vec<Vec<(f32, f32)>> {
    let mut seed = s.seed;
    let z = s.size;
    match s.kind {
        Ink::Heart => vec![(0..=32).map(|i| { let t = i as f32 / 32.0 * TAU; (z * 0.5 * 16.0 * t.sin().powi(3) / 16.0 * 2.0, -z * 0.5 * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 16.0 * 2.0) }).collect()],
        Ink::Squiggle => vec![(0..=36).map(|i| { let u = i as f32 / 36.0; (u * z * 3.0, (u * 5.0 * TAU).sin() * z * 0.16) }).collect()],
        Ink::Foot => vec![(0..8).map(|i| { let u = i as f32; (u * z * 0.55, if i % 2 == 0 { -z * 0.18 } else { z * 0.18 } + (rng(&mut seed) - 0.5) * 2.0) }).collect()],
        Ink::Doodle => {
            // a loose spiral with a wobble: it reads as a scribble, and every seed gives its own
            let turns = 2.4 + rng(&mut seed);
            vec![(0..=48).map(|i| { let u = i as f32 / 48.0; let a = u * turns * TAU; let r = z * 0.5 * (0.25 + 0.75 * u) + (rng(&mut seed) - 0.5) * z * 0.06; (a.cos() * r, a.sin() * r * 0.8) }).collect()]
        }
        Ink::Portrait(sp) => scrawl::portrait_paths(sp, z),
        Ink::Cross => scrawl::cross_paths(z),
        Ink::Anger => scrawl::anger_paths(z),
        Ink::Words | Ink::Sign(_) => vec![],
    }
}

/// All the points of a stroke's paths, in drawing order.
pub fn stroke_points(s: &StrokeSpec) -> Vec<(f32, f32)> { stroke_paths(s).into_iter().flatten().collect() }

/// How far paint may reach past a line's box: the line is tilted a little in its own hand, and the marker's width.
pub fn words_pad(s: &StrokeSpec) -> f32 { let (l, _, r, _) = words_box(s); s.size * 0.4 + (r - l) * 0.12 }

/// The box a line of words takes, relative to its `at` (left, top, right, bottom): an over-estimate, since the painter measures the real
/// width only when it draws. The signature has room for its mark.
pub fn words_box(s: &StrokeSpec) -> (f32, f32, f32, f32) {
    let (w, h) = scrawl::text_extent(&s.text, s.size);
    let w = w + if matches!(s.kind, Ink::Sign(_)) { s.size * 1.6 } else { 0.0 };
    if scrawl::is_rtl(&s.text) { (-w, 0.0, 0.0, h) } else { (0.0, 0.0, w, h) }
}

/// How many of `n` points are on the page `t` seconds into a stroke that takes `dur`.
pub fn revealed(n: usize, t: f32, dur: f32) -> usize { ((t / dur.max(0.1)).clamp(0.0, 1.0) * n as f32).ceil() as usize }

/// The part of `paths` drawn `t` seconds into a stroke that takes `dur`. With `smooth` the pen is between two points: the last segment is
/// drawn as far as it has got, so the line grows continuously instead of by whole points.
pub fn reveal(paths: &[Vec<(f32, f32)>], t: f32, dur: f32, smooth: bool) -> Vec<Vec<(f32, f32)>> {
    let n: usize = paths.iter().map(|p| p.len()).sum();
    if !smooth { return take(paths, revealed(n, t, dur), None); }
    let f = (t / dur.max(0.1)).clamp(0.0, 1.0) * n as f32;
    take(paths, f.floor() as usize, Some(f.fract()))
}

fn take(paths: &[Vec<(f32, f32)>], mut left: usize, frac: Option<f32>) -> Vec<Vec<(f32, f32)>> {
    let mut out = vec![];
    for p in paths {
        if left == 0 { break; }
        let k = left.min(p.len());
        let mut v: Vec<(f32, f32)> = p[..k].to_vec();
        left -= k;
        if let (0, Some(fr), true) = (left, frac, k < p.len()) {
            let (a, b) = (p[k - 1], p[k]);
            if fr > 0.0 { v.push((a.0 + (b.0 - a.0) * fr, a.1 + (b.1 - a.1) * fr)); }
        }
        out.push(v);
    }
    out
}

/// Where the marker's tip is `t` seconds into stroke `s` (relative to `at`): the end of the line drawn so far, or the wipe's edge for words.
pub fn tip_of(s: &StrokeSpec, t: f32) -> (f32, f32) {
    let u = (t / s.dur.max(0.1)).clamp(0.0, 1.0);
    if s.kind.is_text() {
        let (l, top, r, b) = words_box(s);
        let rtl = scrawl::is_rtl(&s.text);
        return (if rtl { r - (r - l) * u } else { l + (r - l) * u }, top + (b - top) * 0.65);
    }
    let r = reveal(&stroke_paths(s), t, s.dur, s.kind != Ink::Foot);
    r.iter().rev().find_map(|p| p.last().copied()).or_else(|| stroke_paths(s).first().and_then(|p| p.first().copied())).unwrap_or((0.0, 0.0))
}

#[derive(Debug, Default, Clone)]
pub struct Tools {
    pub strokes: Vec<Stroke>,
    pub costumes: Vec<Costume>,
    /// Seconds since the tools started (drives the drawing of strokes).
    pub clock: f32,
    /// The cosmetic wipe's progress in seconds, while it runs.
    pub wipe: Option<f32>,
    /// The toys Nader summoned (see `toybox`): "back to normal" takes them away too.
    pub toys: Vec<ToyBody>,
    pub next_toy: u32,
}

impl Tools {
    pub fn is_empty(&self) -> bool { self.strokes.is_empty() && self.costumes.is_empty() && self.toys.is_empty() }

    pub fn add_stroke(&mut self, spec: StrokeSpec) {
        self.strokes.push(Stroke { spec, born: self.clock, lost: 0.0 });
        while self.strokes.len() > MAX_STROKES {
            // the oldest scribble goes with all its strokes (they share their birth moment), never leaving half a picture on the desktop
            let b = self.strokes[0].born;
            if self.strokes.iter().any(|s| s.born != b) { self.strokes.retain(|s| s.born != b); } else { self.strokes.remove(0); }
        }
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
        self.toys.clear();
    }

    /// Advance the clock; true while something on the overlay is still animating (a stroke being drawn, a costume popping in, the wipe).
    pub fn tick(&mut self, dt: f32) -> bool {
        self.clock += dt;
        if let Some(w) = &mut self.wipe { *w += dt; if *w >= WIPE_S { self.wipe = None; return true; } }
        self.animating()
    }

    pub fn animating(&self) -> bool {
        self.wipe.is_some() || self.strokes.iter().any(|s| self.clock - s.born < s.spec.delay + s.spec.dur + 0.1) || self.costumes.iter().any(|c| self.clock - c.born < 0.5)
            || self.toys.iter().any(super::toybox::moving)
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

    /// Where a stroke's `at` is on the screen; None when its icon is not on the desktop.
    pub fn origin(&self, s: &Stroke, items: &[Item]) -> Option<(f32, f32)> {
        match &s.spec.anchor { Some(n) => items.iter().find(|i| &i.name == n).map(|i| (i.l + s.spec.at.0, i.t + s.spec.at.1)), None => Some(s.spec.at) }
    }

    /// Seconds into the stroke's own drawing (negative while it waits for its turn).
    pub fn local_t(&self, s: &Stroke) -> f32 { self.clock - s.born - s.spec.delay }

    /// How far the words' wipe has got, 0..1.
    pub fn wipe_u(&self, s: &Stroke) -> f32 { (self.local_t(s) / s.spec.dur.max(0.1)).clamp(0.0, 1.0) }

    /// The pen paths of a stroke in backbuffer pixels, as far as they are drawn by now; None when its icon is not on the desktop.
    pub fn paths_now(&self, s: &Stroke, items: &[Item]) -> Option<Vec<Vec<(f32, f32)>>> {
        let o = self.origin(s, items)?;
        let t = self.local_t(s);
        if t <= 0.0 { return Some(vec![]); }
        let r = reveal(&stroke_paths(&s.spec), t, s.spec.dur, s.spec.kind != Ink::Foot);
        Some(r.into_iter().map(|p| p.into_iter().map(|q| (o.0 + q.0, o.1 + q.1)).collect()).collect())
    }

    /// A stroke's points in backbuffer pixels, as far as they are drawn by now (for the overlay's dirty boxes: a line of words gives the
    /// two corners of its box); None when its icon is not on the desktop.
    pub fn stroke_now(&self, s: &Stroke, items: &[Item]) -> Option<Vec<(f32, f32)>> {
        if s.spec.kind.is_text() {
            let o = self.origin(s, items)?;
            if self.local_t(s) <= 0.0 { return Some(vec![]); }
            let (l, t, r, b) = words_box(&s.spec);
            let pad = words_pad(&s.spec);
            return Some(vec![(o.0 + l - pad, o.1 + t - pad), (o.0 + r + pad, o.1 + b + pad)]);
        }
        Some(self.paths_now(s, items)?.into_iter().flatten().collect())
    }
}

/// A home's half size (units) as the desktop must keep it clear: the biggest home is the frog's lily pad, 180 units across. Two homes are
/// kept at least `HOME_APART` units (centre to centre) from each other, so a colony's homes never touch.
pub const HOME_R: f32 = 74.0;
pub const HOME_APART: f32 = 240.0;

/// How far a nest centred at `p` is from the nearest icon, as a margin: below 0 the nest's circle touches an icon or is within 14 units of one.
pub fn clearance(items: &[Item], p: (f32, f32), k: f32) -> f32 {
    items.iter().map(|i| {
        let (dx, dy) = ((p.0 - p.0.clamp(i.l, i.r)).abs(), (p.1 - p.1.clamp(i.t, i.b)).abs());
        dx.hypot(dy) - HOME_R * k - 14.0 * k
    }).fold(f32::MAX, f32::min)
}

/// Where the nest may go: inside the screen with a margin, above the taskbar line, clear of every icon and of the `avoid` points
/// (where it is now). `roll` gives fresh random numbers. Falls back to the best of the candidates when the desktop is crowded.
pub fn free_spot(items: &[Item], w: f32, _h: f32, k: f32, bottom: f32, avoid: &[(f32, f32)], roll: &mut dyn FnMut() -> u32) -> (f32, f32) {
    let r = HOME_R * k; // the nest's half size
    let (x0, x1, y0, y1) = (r + 20.0 * k, (w - r - 20.0 * k).max(r + 21.0 * k), r + 20.0 * k, (bottom - r - 10.0 * k).max(r + 21.0 * k));
    let clear = |p: (f32, f32)| clearance(items, p, k);
    let far = |p: (f32, f32)| avoid.iter().map(|a| (a.0 - p.0).hypot(a.1 - p.1)).fold(f32::MAX, f32::min);
    let mut best = ((w * 0.5, y1), f32::MIN);
    for _ in 0..80 {
        let p = (x0 + (roll() % 10_000) as f32 / 10_000.0 * (x1 - x0), y0 + (roll() % 10_000) as f32 / 10_000.0 * (y1 - y0));
        let (c, f) = (clear(p), far(p));
        if c >= 0.0 && f >= HOME_APART * k { return p; }
        let score = c.min(0.0) * 4.0 + f.min(HOME_APART * k) / 8.0;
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
    fn spec(kind: Ink, anchor: Option<&str>) -> StrokeSpec { StrokeSpec { kind, anchor: anchor.map(Into::into), at: (10.0, 20.0), size: 40.0, color: 0x3FA34D, seed: 7, dur: 2.0, text: String::new(), delay: 0.0 } }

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

    /// The pen moves between points: a line grows by the fraction of its last segment too, so nothing pops in by whole points; a stroke
    /// that waits for its turn (the signature after the picture) draws nothing until then and its tip is at the start.
    #[test]
    fn a_line_grows_smoothly_and_a_later_stroke_waits_its_turn() {
        let path = vec![vec![(0.0f32, 0.0f32), (10.0, 0.0), (20.0, 0.0)]];
        let at = |t: f32| reveal(&path, t, 3.0, true);
        assert!(at(0.0).is_empty());
        let a = at(1.0); // 1.0 of 3.0 over 3 points: one whole point
        assert_eq!(a, vec![vec![(0.0, 0.0)]]);
        let b = at(1.5); // 1.5 points: the first, and half way to the second
        assert_eq!(b, vec![vec![(0.0, 0.0), (5.0, 0.0)]]);
        assert_eq!(at(3.0), path, "done: everything");
        assert_eq!(reveal(&path, 1.5, 3.0, false), vec![vec![(0.0, 0.0), (10.0, 0.0)]], "footprints come whole");
        // two pen paths: the pen lifts between them, no segment joins them
        let two = vec![vec![(0.0f32, 0.0f32), (1.0, 0.0)], vec![(5.0, 5.0), (6.0, 5.0)]];
        assert_eq!(reveal(&two, 2.0, 4.0, true), vec![two[0].clone()]);
        assert_eq!(reveal(&two, 3.0, 4.0, true)[1], vec![(5.0, 5.0)]);
        let mut t = Tools::default();
        t.add_stroke(StrokeSpec { delay: 2.0, ..spec(Ink::Squiggle, None) });
        t.tick(1.0);
        assert!(t.paths_now(&t.strokes[0], &[]).unwrap().is_empty() && t.animating(), "waiting: nothing drawn, still animating");
        t.tick(1.5);
        assert!(!t.paths_now(&t.strokes[0], &[]).unwrap().is_empty());
        t.tick(3.0);
        assert!(!t.animating());
        let s = StrokeSpec { delay: 1.0, ..spec(Ink::Squiggle, None) };
        assert_eq!(tip_of(&s, 0.0), stroke_paths(&s)[0][0], "the tip waits at the start");
        let end = *stroke_paths(&s)[0].last().unwrap();
        assert_eq!(tip_of(&s, 99.0), end);
    }

    /// Words: written by a wipe from the side they start on (left to right in English, right to left in Arabic), inside an estimated box
    /// on the side the text runs to; the dirty box of a line of words is that box, and the portraits and marks give real paths.
    #[test]
    fn words_wipe_from_their_own_side_and_have_a_box() {
        let words = |text: &str| StrokeSpec { kind: Ink::Words, text: text.into(), size: 27.0, dur: 2.0, ..spec(Ink::Words, None) };
        let (en, ar) = (words("Holiday"), words("تقرير الشهر"));
        let (l, t, r, b) = words_box(&en);
        assert!(l == 0.0 && t == 0.0 && r > 7.0 * 27.0 * 0.5 && b > 27.0, "English runs to the right of `at`: {:?}", (l, t, r, b));
        let (l2, _, r2, _) = words_box(&ar);
        assert!(r2 == 0.0 && l2 < -11.0 * 27.0 * 0.4, "Arabic runs to the left of `at`");
        assert!(tip_of(&en, 1.0).0 > tip_of(&en, 0.2).0, "the pen moves right along English");
        assert!(tip_of(&ar, 1.0).0 < tip_of(&ar, 0.2).0, "and left along Arabic");
        let mut tools = Tools::default();
        tools.add_stroke(en.clone());
        tools.add_stroke(StrokeSpec { kind: Ink::Sign(Species::Frog), ..words("Froggo") });
        assert_eq!(tools.stroke_now(&tools.strokes[0], &[]).unwrap().len(), 0, "before its first moment: nothing");
        tools.tick(0.5);
        let c = tools.stroke_now(&tools.strokes[0], &[]).unwrap();
        assert_eq!(c.len(), 2, "two corners of the box");
        assert!(c[0].0 < 10.0 && c[1].0 > 10.0 + r && c[1].1 > b, "the box with its padding holds the whole line: {c:?}");
        assert!(tools.wipe_u(&tools.strokes[0]) > 0.2 && tools.wipe_u(&tools.strokes[0]) < 0.3);
        assert!(words_box(&tools.strokes[1].spec).2 > words_box(&StrokeSpec { kind: Ink::Words, ..tools.strokes[1].spec.clone() }).2, "a signature has room for its mark");
        for k in [Ink::Portrait(Species::Lizard), Ink::Cross, Ink::Anger] {
            let sp = StrokeSpec { kind: k, size: 60.0, ..spec(Ink::Doodle, None) };
            assert!(stroke_paths(&sp).len() >= 2 && stroke_points(&sp).iter().all(|p| p.0.is_finite() && p.1.is_finite()), "{k:?}");
        }
        assert!(stroke_paths(&words("x")).is_empty());
    }

    /// Past the cap the oldest scribble goes whole: none of its strokes (picture, words, signature) is left alone on the desktop.
    #[test]
    fn the_oldest_scribble_goes_whole() {
        let mut t = Tools::default();
        for g in 0..30u32 {
            t.clock = g as f32;
            for part in 0..3 { t.add_stroke(StrokeSpec { seed: g * 10 + part, ..spec(Ink::Doodle, None) }); }
        }
        assert!(t.strokes.len() <= MAX_STROKES && t.strokes.len() % 3 == 0, "{}", t.strokes.len());
        let first = t.strokes[0].born;
        assert!(first > 0.0 && t.strokes.iter().filter(|s| s.born == first).count() == 3, "the oldest left is a whole scribble");
        assert_eq!(t.strokes.last().unwrap().spec.seed, 292, "the newest is kept");
    }

    #[test]
    fn tools_are_capped_and_a_costume_replaces_its_own() {
        let mut t = Tools::default();
        for i in 0..(MAX_STROKES as u32 + 16) { t.add_stroke(StrokeSpec { seed: i, ..spec(Ink::Doodle, None) }); }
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
        t.toys.push(ToyBody { id: 1, kind: super::super::brain::PropKind::Ball, x: 5.0, y: 5.0, vx: 0.0, vy: 0.0, spin: 0.0, held: false });
        t.normal();
        assert!(t.is_empty() && t.toys.is_empty() && t.wipe == Some(0.0), "empty at once (the toys too), the sweep starts");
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
            assert!(items.iter().all(|i| { let (dx, dy) = ((p.0 - p.0.clamp(i.l, i.r)).abs(), (p.1 - p.1.clamp(i.t, i.b)).abs()); dx.hypot(dy) >= HOME_R * k }), "seed {seed}: {p:?} touches an icon");
            assert!(p.0 > 60.0 && p.0 < 1860.0 && p.1 > 60.0 && p.1 < 1160.0, "seed {seed}: {p:?} is off the screen or on the taskbar");
            assert!((p.0 - 900.0).hypot(p.1 - 600.0) >= HOME_APART * k, "seed {seed}: it moved too little");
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

    /// A colony's homes are placed one after another, each apart from the ones already there and clear of the icons.
    #[test]
    fn a_colonys_homes_are_placed_apart() {
        let items: Vec<Item> = (0..8).map(|i| it(&format!("f{i}"), 20.0, 20.0 + i as f32 * 130.0)).collect();
        let k = 1.25;
        for seed in 1..40u32 {
            let mut s = seed.wrapping_mul(2654435761) | 1;
            let mut roll = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
            let mut homes: Vec<(f32, f32)> = vec![];
            for _ in 0..3 { let p = free_spot(&items, 1920.0, 1200.0, k, 1160.0, &homes, &mut roll); homes.push(p); }
            for i in 0..3 { for j in i + 1..3 {
                assert!((homes[i].0 - homes[j].0).hypot(homes[i].1 - homes[j].1) >= HOME_APART * k, "seed {seed}: homes {i} and {j} are too close: {homes:?}");
            } }
            assert!(homes.iter().all(|&p| clearance(&items, p, k) >= 0.0), "seed {seed}: a home touches an icon");
        }
    }

    #[test]
    fn fractions_round_trip_and_clamp() {
        let f = to_frac((960.0, 300.0), 1920.0, 1200.0);
        assert_eq!(f, (0.5, 0.25));
        assert_eq!(from_frac(f, 3840.0, 2400.0), (1920.0, 600.0));
        assert_eq!(from_frac((2.0, -1.0), 100.0, 100.0), (100.0, 0.0), "a hand-edited file cannot put the nest off the screen");
    }
}
