//! The penguin's own ways, kept apart so the other animals' crews never share a line with them. A child of `brain` (it shares the pet's
//! private state). Test helpers at the bottom run the real brain for the pictures and checks in `pet_penguin_checks.rs`.
use super::*;
use crate::pet::scrawl;
use crate::pet::tools::{self, StrokeSpec};

/// Where the pen rests, to the side of the penguin and above its feet (logical units at scale 1): the flipper hangs out and down to it.
const REACH: (f32, f32) = (46.0, 6.0);

/// The box (left, top, right, bottom) of everything a scribble will put on the page: the pen's path over every stroke (lines of words get
/// a line's height round it).
fn area(specs: &[StrokeSpec], origin: (f32, f32)) -> (f32, f32, f32, f32) {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for s in specs {
        let o = if s.anchor.is_some() { (origin.0 + s.at.0, origin.1 + s.at.1) } else { s.at };
        let pad = if s.kind.is_text() { s.size * 0.5 } else { 0.0 };
        for i in 0..=12 {
            let q = tools::tip_of(s, s.dur * i as f32 / 12.0);
            let (x, y) = (o.0 + q.0, o.1 + q.1);
            l = l.min(x); r = r.max(x); t = t.min(y - pad); b = b.max(y + pad);
        }
    }
    (l, t, r, b)
}

/// The penguin writing: where its pen is `t` seconds in, and where it stands. It stands beside the page, on the side the writing starts from
/// (the left for English, the right for Arabic; the other side when that one has no room), its pen resting at the page's near edge and
/// scribbling a few units about that spot while the ink appears along the page. The pen does not follow the line, and the body is never over
/// the ink.
pub(super) fn write(specs: &[StrokeSpec], origin: (f32, f32), t: f32, kp: f32, screen: (f32, f32)) -> ((f32, f32), (f32, f32)) {
    let (l, top, r, b) = area(specs, origin);
    let rtl = specs.first().is_some_and(|s| s.kind.is_text() && scrawl::is_rtl(&s.text));
    let room = |side: f32| if side > 0.0 { l - (REACH.0 - 6.0 + 34.0) * kp } else { screen.0 - r - (REACH.0 - 6.0 + 34.0) * kp };
    let want = if rtl { -1.0f32 } else { 1.0 };
    let side = if room(want) >= 0.0 || room(-want) < room(want) { want } else { -want };
    let rest = (if side > 0.0 { l + 6.0 * kp } else { r - 6.0 * kp }, (top + b) / 2.0);
    // a quick little scribble: two beats of different speeds, wider than tall
    let jx = (t * 11.0).sin() * 7.0 + (t * 23.0).sin() * 2.5;
    let jy = (t * 8.3 + 1.0).sin() * 5.0 + (t * 19.0).cos() * 2.0;
    ((rest.0 + jx * kp, rest.1 + jy * kp), (rest.0 - side * REACH.0 * kp, rest.1 + REACH.1 * kp))
}

#[cfg(test)]
pub(crate) mod frames {
    use super::*;
    use crate::pet::tools::Tools;

    /// One real frame: the pose and every stroke the pet has asked for so far.
    pub struct Shot { pub pose: Pose, pub tools: Tools }

    /// The penguin scribbling beside item `i` of `items`, with its first stroke `frac` written. `words`: a line of words (else any picture).
    /// None when the dice made another sort of scribble.
    pub fn writing(k: f32, size: (f32, f32), items: &[Item], i: usize, seed: u32, words: bool, frac: f32) -> Option<Shot> {
        let mut w = World::plain(size.0, size.1, k, 12, items);
        w.over = true; w.tools = true; w.nest = Some((size.0 - 100.0, size.1 - 100.0)); w.bottom = size.1 - 20.0; w.mischief = 0.0;
        let mut p = Pet::new(seed, size.0, size.1);
        p.species = Species::Penguin;
        p.begin(Goal::Scribble(Some(i)), &w);
        let mut t = Tools::default();
        for _ in 0..(60.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            for e in p.drain_events() { if let Ev::Stroke(s) = e { t.add_stroke(s); } }
            p.drain_sfx();
            t.tick(1.0 / 30.0);
            if let Some(first) = t.strokes.first() {
                if first.spec.kind.is_text() != words { return None; }
                if t.local_t(first) >= frac * first.spec.dur { let mut pose = p.pose(&w); pose.bubble = None; return Some(Shot { pose, tools: t }); }
            }
        }
        None
    }

    /// The penguin hunting prey `dx` to the side of where it starts (`from`), with the net `swing` of the way across.
    pub fn hunting(k: f32, size: (f32, f32), from: (f32, f32), dx: f32, swing: f32) -> Option<Pose> {
        let items: Vec<Item> = vec![];
        let mut w = World::plain(size.0, size.1, k, 12, &items);
        w.over = true; w.tools = true; w.bottom = size.1 - 20.0; w.mischief = 0.0; w.hunt = false;
        let mut p = Pet::new(5, size.0, size.1);
        p.species = Species::Penguin;
        p.place(from.0, from.1);
        p.lure_at = Some((from.0 + dx, from.1));
        p.begin(Goal::Stalk, &w);
        for _ in 0..(20.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            p.drain_sfx(); p.drain_events();
            if let Some(Gear::Net { swing: s, .. }) = p.gear { if s >= swing { let mut pose = p.pose(&w); pose.bubble = None; return Some(pose); } }
        }
        None
    }

    /// The penguin put to bed at night beside its home at `nest`: where it lies down.
    pub fn sleeping(k: f32, size: (f32, f32), nest: (f32, f32)) -> Option<Pose> {
        let items: Vec<Item> = vec![];
        let mut w = World::plain(size.0, size.1, k, 2, &items);
        w.over = true; w.tools = true; w.nest = Some(nest); w.bottom = size.1 - 20.0;
        let mut p = Pet::new(7, size.0, size.1);
        p.species = Species::Penguin;
        p.place(nest.0 + 260.0, nest.1 - 120.0);
        for _ in 0..(90.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            p.drain_sfx(); p.drain_events();
            if matches!(p.act, Act::Sleep) && p.t > 3.0 { let mut pose = p.pose(&w); pose.bubble = None; return Some(pose); }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::icons::Kind;

    fn item(name: &str, l: f32, t: f32) -> Item { Item { name: name.into(), kind: Kind::Folder, l, t, r: l + 95.0, b: t + 120.0 } }

    /// Whole scribbles on the real brain, frame by frame: from the second the pen is down the flipper's tip is within the flipper's reach of
    /// the pen (so the hand really holds it), the pen stays about one spot (a few units of scribble, never along the line), and the body is
    /// never over the page.
    #[test]
    fn the_pen_is_in_the_flipper_scribbling_about_one_spot_and_the_body_is_off_the_page() {
        let (k, size) = (1.6f32, (1800.0f32, 1100.0f32));
        // English on the left, Arabic on the right, one in the middle; with the room on both sides and with none on the preferred one
        let items = vec![item("Holiday Photos", 60.0, 140.0), item("تقرير الشهر.docx", 1600.0, 140.0), item("Budget 2026", 760.0, 600.0), item("Edge", 4.0, 700.0)];
        let mut seen = 0;
        for (i, _) in items.iter().enumerate() {
            for seed in 1..60u32 {
                let mut w = World::plain(size.0, size.1, k, 12, &items);
                w.over = true; w.tools = true; w.nest = Some((size.0 - 100.0, size.1 - 100.0)); w.bottom = size.1 - 20.0; w.mischief = 0.0;
                let mut p = Pet::new(seed, size.0, size.1);
                p.species = Species::Penguin;
                p.begin(Goal::Scribble(Some(i)), &w);
                let (mut tips, mut specs): (Vec<(f32, f32)>, Vec<StrokeSpec>) = (vec![], vec![]);
                for n in 0..(40.0 * 30.0) as usize {
                    p.step(1.0 / 30.0, &w);
                    for e in p.drain_events() { if let Ev::Stroke(s) = e { specs.push(s); } }
                    p.drain_sfx();
                    let pose = p.pose(&w);
                    let Some(Gear::Marker { tip, .. }) = pose.gear else { continue };
                    if specs.is_empty() || p.t < 1.2 || n < 30 { continue; }
                    let kp = k * pose.scale;
                    // the shoulder it reaches from: the viewer's side the pen is on (art (158, 108) of a 280-unit sprite of 120 units: 0.4286 a unit)
                    let u = 120.0 / 280.0 * kp;
                    let side = if tip.0 >= pose.x { 1.0 } else { -1.0 };
                    let shoulder = (pose.x + side * 58.0 * u, pose.y - 83.0 * u + 8.0 * u);
                    let reach = (tip.0 - shoulder.0).hypot(tip.1 - shoulder.1);
                    // (the flipper, the pen's grip, and the scribble's own swing)
                    assert!(reach <= (51.0 + 30.0 + 28.0) * u, "seed {seed} item {i}: the pen is {:.0} px from the shoulder, the flipper, the grip and the scribble reach {:.0}", reach, 109.0 * u);
                    tips.push(tip);
                    // the body is off the page: the whole figure (half a body wide) is clear of the ink's box
                    let (l, _, r, _) = area(&specs, (items[i].l, items[i].t));
                    let half = 30.0 * kp;
                    assert!(pose.x + half <= l + 8.0 * kp || pose.x - half >= r - 8.0 * kp, "seed {seed} item {i}: the penguin at {:.0} stands over the ink {l:.0}..{r:.0}", pose.x);
                }
                if tips.len() < 30 { continue; }
                seen += 1;
                let span = |f: &dyn Fn(&(f32, f32)) -> f32| tips.iter().map(f).fold(f32::MIN, f32::max) - tips.iter().map(f).fold(f32::MAX, f32::min);
                assert!(span(&|t| t.0) < 24.0 * k && span(&|t| t.1) < 16.0 * k, "seed {seed} item {i}: the pen wanders {:.0} x {:.0} px, it should scribble about one spot", span(&|t| t.0), span(&|t| t.1));
                if seed > 12 { break; }
            }
        }
        assert!(seen >= 4, "too few scribbles were seen ({seen})");
    }

    /// At night it lies down on its igloo's doorstep: its feet on the sill, and drawn from the sleeping picture.
    #[test]
    fn asleep_it_lies_on_the_doorstep_of_its_igloo() {
        let (k, size, nest) = (1.25f32, (1800.0f32, 1100.0f32), (900.0f32, 600.0f32));
        let pose = frames::sleeping(k, size, nest).expect("it never went to bed");
        assert!(pose.zz && (pose.x - nest.0).abs() < 4.0 && (pose.y - (nest.1 + Species::Penguin.home_dy() * k)).abs() < 4.0, "it sleeps at ({:.0}, {:.0}), not on the doorstep of {nest:?}", pose.x, pose.y);
        assert_eq!(crate::pet::draw::row_of(&pose), 9, "the sleeping picture");
    }
}
