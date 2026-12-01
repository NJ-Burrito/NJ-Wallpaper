//! Round 5, lizard: where it stands while it writes, so that the marker sits in its own front foot (the painted forelimb, see
//! `draw/lizard_r5.rs`) and the foot reaches the pen without stretching. The lizard lies along the line it writes, below it (or above it when
//! there is no room), facing the way the pen travels; the foot on the line's side holds the pen. The body steps along in small hops; it does not
//! trail the tip, and the hand scribbles in the area in front of it while the ink is revealed.
use super::*;
use crate::pet::{scrawl, tools};

/// The front foot at rest, in the body frame: (forward, sideways) in logical units (art (72, 17.4) x 130 / 280 in `pets.html` `lizard()`).
pub const FOOT: (f32, f32) = (8.1, 33.4);
/// Where the pen's tip lies when the pet has settled, in the same frame: just forward of and beyond the foot.
pub const TIP_AT: (f32, f32) = (14.0, 46.0);
/// How far from its settled place the body may be before it steps again (logical units): the foot reaches that far.
pub const DEAD_ZONE: f32 = 8.0;

impl Pet {
    /// The lizard's part of a scribble frame: face along the line, stand below the tip (above it with no room below) at the place that puts
    /// the front foot a hand from it, and step there only when the tip has gone out of the foot's reach.
    pub(super) fn lizard_write(&mut self, tip: (f32, f32), w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        // the direction the pen travels: Arabic words go right to left, everything else left to right
        let rtl = self.ink.as_ref().is_some_and(|(specs, _)| {
            specs.iter().rev().find(|s| self.t >= s.delay).or(specs.first()).is_some_and(|s: &tools::StrokeSpec| s.kind.is_text() && scrawl::is_rtl(&s.text))
        });
        let dir = if rtl { -1.0f32 } else { 1.0 };
        let below = tip.1 + TIP_AT.1 * kp <= w.h - 40.0 * kp;
        let target = (tip.0 - dir * TIP_AT.0 * kp, tip.1 + if below { TIP_AT.1 } else { -TIP_AT.1 } * kp);
        self.heading = turn_toward(self.heading, if rtl { PI } else { 0.0 }, 7.0 * dt);
        let (dx, dy) = (target.0 - self.x, target.1 - self.y);
        if dx.hypot(dy) > DEAD_ZONE * kp {
            let a = 1.0 - (-dt * 8.0).exp();
            self.x += dx * a; self.y += dy * a;
            (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.moving = true; self.cycle += dt * 6.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::draw::{lizard_front_feet, Scene};

    /// A lizard scribbling beside item `i` of `items`: its pose every 1/30 s from the first stroke on, with the strokes the pet asked for.
    fn write(items: &[Item], i: Option<usize>, seed: u32, k: f32, (sw, sh): (f32, f32)) -> Vec<(Pose, tools::Tools)> {
        let mut w = World::plain(sw, sh, k, 12, items);
        w.over = true; w.tools = true; w.nest = Some((sw - 100.0, sh - 100.0)); w.bottom = sh - 20.0; w.mischief = 0.0;
        let mut p = Pet::new(seed, sw, sh);
        p.species = Species::Lizard;
        p.begin(Goal::Scribble(i), &w);
        let mut t = tools::Tools::default();
        let mut out = vec![];
        for _ in 0..(60.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            for e in p.drain_events() { if let Ev::Stroke(s) = e { t.add_stroke(s); } }
            p.drain_sfx();
            t.tick(1.0 / 30.0);
            if !t.strokes.is_empty() { out.push((p.pose(&w), t.clone())); }
            if matches!(p.act, Act::Rest(_)) && !out.is_empty() { break; }
        }
        out
    }

    fn items() -> Vec<Item> {
        vec![Item { name: "Holiday Photos".into(), kind: Kind::Folder, l: 300.0, t: 200.0, r: 395.0, b: 320.0 },
             Item { name: "تقرير الشهر.docx".into(), kind: Kind::File("docx".into()), l: 1500.0, t: 200.0, r: 1595.0, b: 320.0 }]
    }

    /// The pen is in the lizard's own front foot: while it writes, the foot nearer the pen is within a hand of the tip (the pen's reach), the
    /// lizard faces along the line, and the foot keeps up as the line grows (English and Arabic words, a doodle with no icon).
    #[test]
    fn the_pen_is_in_the_lizards_own_front_foot() {
        let k = 1.25;
        let its = items();
        let mut report = vec![];
        for (i, seed) in [(Some(0), 3u32), (Some(1), 4), (None, 5), (Some(0), 11), (Some(1), 12)] {
            let frames = write(&its, i, seed, k, (2250.0, 600.0));
            let mut far = 0usize; let mut n = 0usize; let mut worst = 0.0f32;
            for (p, t) in frames.iter().skip(75) { // after the first 2.5 s: it has arrived
                let Some(Gear::Marker { tip, .. }) = p.gear else { continue };
                if t.strokes.iter().all(|s| t.local_t(s) <= 0.0 || t.local_t(s) >= s.spec.dur) { continue; } // between strokes
                let d = lizard_front_feet(p, k).iter().map(|f| (f.0 - tip.0).hypot(f.1 - tip.1)).fold(f32::MAX, f32::min);
                n += 1; worst = worst.max(d); if d > 44.0 * k { far += 1; if std::env::var("NJW_DBG").is_ok() { println!("far: t={:.2} d={:.0} tip=({:.0},{:.0}) pet=({:.0},{:.0}) h={:.2} anim={:?}", p.t, d, tip.0, tip.1, p.x, p.y, p.heading, p.anim); } }
            }
            report.push((i, seed, n, far, worst));
            assert!(n > 20, "{i:?}: it wrote for {n} frames");
            assert!(far * 10 <= n, "{i:?}: the foot is out of reach of the pen in {far} of {n} frames (worst {worst:.0} px)");
        }
        println!("PEN IN FOOT (item, seed, frames, frames out of reach, worst px): {report:?}");
    }

    /// The lizard lies along the line it writes: facing right for English, left for Arabic.
    #[test]
    fn the_lizard_faces_the_way_the_pen_travels() {
        let its = items();
        for (i, seed, want) in [(Some(0), 3u32, 0.0f32), (Some(1), 4, PI)] {
            let frames = write(&its, i, seed, 1.25, (2250.0, 600.0));
            let (p, _) = &frames[frames.len() / 2];
            let h = p.heading.rem_euclid(TAU);
            let off = ((h - want + PI).rem_euclid(TAU) - PI).abs();
            assert!(off < 0.3, "{i:?}: heading {h:.2}, wanted {want:.2}");
        }
    }

    /// Look by eye: the lizard 60 % of the way through an English line, an Arabic line and a doodle, to measurements/ui/r5-lizard-marker-<tag>.png.
    #[test]
    fn render_the_lizard_marker_sheet() {
        let tag = std::env::var("NJW_R5_TAG").unwrap_or_else(|_| "after".into());
        let (k, size) = (1.6f32, (2250.0f32, 600.0f32));
        let its = items();
        let mut combined = tools::Tools::default();
        combined.clock = 100.0;
        let mut poses = vec![];
        for (n, (i, seed)) in [(Some(0usize), 3u32), (Some(1), 4), (None, 5)].into_iter().enumerate() {
            let frames = write(&its, i, seed, k, size);
            let at = frames.iter().position(|(_, t)| t.strokes.first().is_some_and(|s| t.local_t(s) >= 0.6 * s.spec.dur)).unwrap_or(frames.len() / 2);
            let (mut pose, t) = frames[at].clone();
            pose.bubble = None;
            for s in &t.strokes { combined.strokes.push(tools::Stroke { spec: s.spec.clone(), born: 100.0 - (t.clock - s.born), lost: 0.0 }); }
            poses.push(pose);
            let _ = n;
        }
        // the third scribble is free (no icon): it lies wherever the pet stood; the sheet only needs it in view
        let raw = crate::pet_checks::render_png("r5-scratch.png", (2250, 600), [58, 44, 40], &its, &|painter, tex| {
            painter.draw_scene(tex, &Scene { poses: &poses, nest: None, colony: &[], tools: &combined, items: &its }, k, size, false, None).unwrap();
        });
        crate::pet::draw::save_png(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(format!("r5-lizard-marker-{tag}.png")), (2250, 600), &raw, [58, 44, 40]);
    }
}
