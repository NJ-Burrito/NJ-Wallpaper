//! Round 6, lizard: where it stands while it writes. Copied from the penguin's approach (`brain/penguin.rs`): the lizard stands beside the page, on the
//! side the writing starts from (the left for English, the right for Arabic; the other side when that one has no room), lying along the page's
//! edge with its right front foot (the sprite's `hold` row; the arm is drawn live, `draw/lizard_r5.rs`) holding the pen at the page's near edge. The
//! hand scribbles a few units about that spot while the ink appears along the page; the pen does not follow the line, and the body is never over the
//! ink. It faces up when the page is on its right and down when the page is on its left, so that it is always the same (right) foot that writes.
use super::*;
use crate::pet::{scrawl, tools};
use crate::pet::tools::StrokeSpec;

/// From the body's centre to the pen's rest, sideways (logical units at scale 1): the arm's length less the pen's grip, with the foot's room.
const REACH_X: f32 = 42.0;
/// The body's centre sits this far below the pen's rest.
const REACH_Y: f32 = 4.0;
/// From the body's centre to its far side feet: the room the body needs away from the page.
const BODY_W: f32 = 46.0;
/// The body, without its feet (half width, with the tail): what must be clear of the ink.
pub const BODY_HALF: f32 = 20.0;

/// The box (left, top, right, bottom) of everything a scribble will put on the page (lines of words get a line's height round them).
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

/// The lizard writing: where its pen is `t` seconds in, and where it stands (the body's centre), as the penguin does it: beside the page, the pen at
/// the page's near edge, a quick small scribble about that spot.
pub(super) fn write(specs: &[StrokeSpec], origin: (f32, f32), t: f32, kp: f32, screen: (f32, f32)) -> ((f32, f32), (f32, f32)) {
    let (l, top, r, b) = area(specs, origin);
    let rtl = specs.first().is_some_and(|s| s.kind.is_text() && scrawl::is_rtl(&s.text));
    let room = |side: f32| if side > 0.0 { l + 6.0 * kp - (REACH_X + BODY_W) * kp } else { screen.0 - (r - 6.0 * kp + (REACH_X + BODY_W) * kp) };
    let want = if rtl { -1.0f32 } else { 1.0 };
    let side = if room(want) >= 0.0 || room(-want) < room(want) { want } else { -want };
    let rest = (if side > 0.0 { l + 6.0 * kp } else { r - 6.0 * kp }, (top + b) / 2.0);
    let jx = (t * 11.0).sin() * 5.5 + (t * 23.0).sin() * 2.0;
    let jy = (t * 8.3 + 1.0).sin() * 4.0 + (t * 19.0).cos() * 1.6;
    ((rest.0 + jx * kp, rest.1 + jy * kp), (rest.0 - side * REACH_X * kp, rest.1 + REACH_Y * kp))
}

impl Pet {
    /// The lizard's part of a scribble frame: lie along the page's edge, the page on the right foot's side, and ease to the standing place.
    pub(super) fn lizard_write(&mut self, tip: (f32, f32), stand: (f32, f32), w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        // page on its right: head up (its right is the screen's right); on its left: head down
        self.heading = turn_toward(self.heading, if tip.0 >= stand.0 { -PI / 2.0 } else { PI / 2.0 }, 7.0 * dt);
        let (dx, dy) = (stand.0 - self.x, stand.1 - self.y);
        if dx.hypot(dy) > 3.0 * kp {
            let a = 1.0 - (-dt * 7.0).exp();
            self.x += dx * a; self.y += dy * a;
            (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.moving = true; self.cycle += dt * 6.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::draw::{holds_thread, lizard_grip, ARM_MAX};
    use crate::pet::icons::Kind;

    fn item(name: &str, l: f32, t: f32) -> Item { Item { name: name.into(), kind: Kind::Folder, l, t, r: l + 95.0, b: t + 120.0 } }

    /// Whole scribbles on the real brain, frame by frame: once it has settled, the lizard lies along the page's edge (head up when the page is on its
    /// right, down when on its left), its right foot holds the pen within the arm's reach and the pen is not stretched out of the hand, the pen
    /// stays about one spot (a few units of scribble, never along the line) and the body is never over the ink.
    #[test]
    fn the_pen_is_in_the_right_foot_scribbling_about_one_spot_and_the_body_is_off_the_page() {
        let (k, size) = (1.25f32, (1800.0f32, 1100.0f32));
        let items = vec![item("Holiday Photos", 60.0, 140.0), item("تقرير الشهر.docx", 1600.0, 140.0), item("Budget 2026", 760.0, 600.0), item("Edge", 4.0, 700.0)];
        let mut seen = 0;
        for (i, _) in items.iter().enumerate() {
            for seed in 1..60u32 {
                let mut w = World::plain(size.0, size.1, k, 12, &items);
                w.over = true; w.tools = true; w.nest = Some((size.0 - 100.0, size.1 - 100.0)); w.bottom = size.1 - 20.0; w.mischief = 0.0;
                let mut p = Pet::new(seed, size.0, size.1);
                p.species = Species::Lizard;
                p.begin(Goal::Scribble(Some(i)), &w);
                let (mut tips, mut specs): (Vec<(f32, f32)>, Vec<StrokeSpec>) = (vec![], vec![]);
                for n in 0..(40.0 * 30.0) as usize {
                    p.step(1.0 / 30.0, &w);
                    for e in p.drain_events() { if let Ev::Stroke(s) = e { specs.push(s); } }
                    p.drain_sfx();
                    let pose = p.pose(&w);
                    let Some(Gear::Marker { tip, .. }) = pose.gear else { continue };
                    if specs.is_empty() || p.t < 1.6 || n < 45 { continue; }
                    let kp = k * pose.scale;
                    let g = lizard_grip(&pose, k).expect("a lizard with a pen has a grip");
                    let reach = (g.hand.0 - g.shoulder.0).hypot(g.hand.1 - g.shoulder.1);
                    assert!(reach <= ARM_MAX * kp + 0.5, "seed {seed} item {i}: the hand is {reach:.0} px from the shoulder, the arm reaches {:.0}", ARM_MAX * kp);
                    let held = (g.tip.0 - tip.0).hypot(g.tip.1 - tip.1);
                    assert!(held <= 1.5, "seed {seed} item {i} t={:.2}: the pen's tip is {held:.1} px short of the ink: the arm is stretched (reach {reach:.0} px, body ({:.0},{:.0}) tip ({:.0},{:.0}) hand ({:.0},{:.0}) shoulder ({:.0},{:.0}))", p.t, pose.x, pose.y, tip.0, tip.1, g.hand.0, g.hand.1, g.shoulder.0, g.shoulder.1);
                    // the right foot is the one on the page's side
                    let page_right = tip.0 >= pose.x;
                    assert!(pose.heading.sin().abs() > 0.97 && (pose.heading.sin() < 0.0) == page_right, "seed {seed} item {i}: heading {:.2} with the page on the {}", pose.heading, if page_right { "right" } else { "left" });
                    assert!((g.shoulder.0 > pose.x) == page_right, "seed {seed} item {i}: the shoulder is not on the page's side");
                    tips.push(tip);
                    let (l, _, r, _) = area(&specs, (items[i].l, items[i].t));
                    let half = BODY_HALF * kp;
                    assert!(pose.x + half <= l + 8.0 * kp || pose.x - half >= r - 8.0 * kp, "seed {seed} item {i}: the lizard at {:.0} lies over the ink {l:.0}..{r:.0}", pose.x);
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

    /// The hunt: the fly hangs on its thread from the lizard's right foot, and the lizard catches it with its tongue (not its jaws).
    #[test]
    fn it_holds_the_fly_on_its_thread_and_catches_it_with_its_tongue() {
        let k = 1.25f32;
        let items: Vec<Item> = vec![];
        let mut w = World::plain(2250.0, 600.0, k, 12, &items);
        w.over = true; w.tools = true; w.nest = Some((2150.0, 500.0)); w.bottom = 580.0; w.mischief = 0.0; w.hunt = false;
        for seed in [5u32, 12, 21] {
            let mut p = Pet::new(seed, 2250.0, 600.0);
            p.species = Species::Lizard; p.hunger = 0.3;
            p.lure_at = Some((p.x + 150.0, p.y));
            p.begin(Goal::Stalk, &w);
            let (mut held, mut struck) = (0usize, 0usize);
            for _ in 0..(20.0 * 30.0) as usize {
                p.step(1.0 / 30.0, &w);
                p.drain_sfx(); p.drain_events();
                let pose = p.pose(&w);
                if let (true, Some(g)) = (holds_thread(&pose, k), lizard_grip(&pose, k)) {
                    held += 1;
                    let reach = (g.hand.0 - g.shoulder.0).hypot(g.hand.1 - g.shoulder.1);
                    assert!(reach <= ARM_MAX * k * pose.scale + 0.5, "seed {seed}: the foot on the thread is {reach:.0} px from the shoulder");
                }
                if let Some(e) = pose.eat { assert_eq!(e.kind, EatKind::Tongue, "seed {seed}: it strikes with its mouth, not its tongue"); struck += 1; }
            }
            assert!(held > 8 && struck > 5, "seed {seed}: held the thread for {held} frames and struck for {struck}");
        }
    }
}

/// The lizard's look-by-eye sheet (round 6): the feet, the doodling at four moments, the hunt. It uses only the public face of the brain and the
/// painter, so the same test makes the before and the after picture. `NJW_R6_NAME` names the file (default `r6-lizard-after.png`).
#[cfg(test)]
mod sheet {
    use super::*;
    use crate::pet::draw::Scene;
    use crate::pet::tools::Tools;

    /// A tile is 256 x 208 logical units, so a closer look (`NJW_R6_K`) keeps the same view.
    fn tile_size(k: f32) -> (usize, usize) { ((256.0 * k) as usize, (208.0 * k) as usize) }

    fn items() -> Vec<Item> {
        vec![Item { name: "Holiday Photos".into(), kind: Kind::Folder, l: 300.0, t: 200.0, r: 395.0, b: 320.0 },
             Item { name: "تقرير الشهر.docx".into(), kind: Kind::File("docx".into()), l: 1500.0, t: 200.0, r: 1595.0, b: 320.0 }]
    }

    fn view_k() -> f32 { std::env::var("NJW_R6_K").ok().and_then(|v| v.parse().ok()).unwrap_or(1.25) }

    fn snapshots(seed: u32, goal: Goal, items: &[Item], want: usize, pick: &dyn Fn(&Pose, &Tools, usize) -> bool) -> Vec<(Pose, Tools)> {
        let k = view_k();
        let mut w = World::plain(2250.0, 600.0, k, 12, items);
        w.over = true; w.tools = true; w.nest = Some((2150.0, 500.0)); w.bottom = 580.0; w.mischief = 0.0;
        let mut p = Pet::new(seed, 2250.0, 600.0);
        p.species = Species::Lizard; p.hunger = 0.3;
        if goal == Goal::Stalk { p.lure_at = Some((p.x + 150.0, p.y)); }
        p.begin(goal, &w);
        let mut t = Tools::default();
        let (mut out, mut n_pick) = (vec![], 0usize);
        for _ in 0..(40.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            for e in p.drain_events() { if let Ev::Stroke(s) = e { t.add_stroke(s); } }
            p.drain_sfx();
            t.tick(1.0 / 30.0);
            let mut pose = p.pose(&w);
            pose.bubble = None;
            if pick(&pose, &t, n_pick) { out.push((pose, t.clone())); n_pick += 1; if out.len() >= want { break; } }
        }
        out
    }

    fn tile(sheet: &mut [u8], sw: usize, at: (usize, usize), pose: &Pose, tools: &Tools, items: &[Item], k: f32) {
        let (w, h) = (2250usize, 600usize);
        let raw = crate::pet_checks::render_png("r6-lizard-scratch.png", (w as u32, h as u32), [58, 44, 40], &[], &|painter, tex| {
            let sc = Scene { poses: std::slice::from_ref(pose), nest: None, tools, items, colony: &[] };
            painter.draw_scene(tex, &sc, k, (w as f32, h as f32), false, None).unwrap();
        });
        let tl = tile_size(k);
        let (cx, cy) = (pose.x as i32 - tl.0 as i32 / 2, pose.y as i32 - tl.1 as i32 / 2 - 10);
        for y in 0..tl.1 { for x in 0..tl.0 {
            let (sx, sy) = (cx + x as i32, cy + y as i32);
            let on = sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h;
            let src = if on { let i = (sy as usize * w + sx as usize) * 4; [raw[i], raw[i + 1], raw[i + 2], raw[i + 3]] } else { [0, 0, 0, 0] };
            let edge = x == 0 || y == 0 || x == tl.0 - 1 || y == tl.1 - 1;
            let base = if edge { [120u32, 110, 100] } else { [58, 44, 40] };
            let a = src[3] as u32;
            let o = ((at.1 + y) * sw + at.0 + x) * 4;
            for c in 0..3 { sheet[o + c] = (src[c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[o + 3] = 255;
        } }
    }

    #[test]
    fn render_the_lizard_at_work() {
        let its = items();
        let k = view_k();
        let mut tiles: Vec<(Pose, Tools)> = vec![];
        // the feet: the four walk frames seen from above, at rest, and the bite
        for (i, a) in [Anim::Walk, Anim::Walk, Anim::Walk, Anim::Walk, Anim::Idle, Anim::Held].into_iter().enumerate() {
            let p = Pose { x: 160.0, y: 130.0, heading: -std::f32::consts::FRAC_PI_2 + if i == 5 { 0.4 } else { 0.0 }, anim: a, cycle: i as f32 * std::f32::consts::FRAC_PI_2 + 0.1, t: 0.05, ..Pose::at_rest(Species::Lizard) };
            tiles.push((p, Tools::default()));
        }
        // the doodling: English beside a folder, Arabic beside a file, a free doodle
        for (seed, goal) in [(3u32, Goal::Scribble(Some(0))), (4, Goal::Scribble(Some(1))), (5, Goal::Scribble(None))] {
            let marks = [0.2f32, 0.5, 0.8];
            tiles.extend(snapshots(seed, goal, &its, 3, &|pose: &Pose, t: &Tools, n| {
                matches!(pose.gear, Some(Gear::Marker { .. })) && t.strokes.first().is_some_and(|s| t.local_t(s) >= marks[n.min(2)] * s.spec.dur)
            }));
        }
        // the hunt: the fly on its thread, then the strike
        for seed in [5u32, 12] {
            tiles.extend(snapshots(seed, Goal::Stalk, &its, 1, &|pose: &Pose, _: &Tools, _| pose.lure.is_some() && pose.eat.is_none() && pose.anim == Anim::Idle && pose.t > 0.2));
            tiles.extend(snapshots(seed, Goal::Stalk, &its, 1, &|pose: &Pose, _: &Tools, _| pose.eat.is_some_and(|e| e.t >= 0.2)));
        }
        let (cols, rows) = (5usize, (tiles.len() + 4) / 5);
        let tl = tile_size(k);
        let (sw, sh) = (cols * tl.0, rows * tl.1);
        let mut sheet = vec![0u8; sw * sh * 4];
        for (i, (p, t)) in tiles.iter().enumerate() { tile(&mut sheet, sw, ((i % cols) * tl.0, (i / cols) * tl.1), p, t, &its, k); }
        let name = std::env::var("NJW_R6_NAME").unwrap_or_else(|_| "r6-lizard-after.png".into());
        crate::pet_checks::save_sheet(&name, sw, sh, &sheet);
    }
}
