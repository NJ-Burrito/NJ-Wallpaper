//! The frog's round-5 behaviour (frog crew, 2026-12-01): how it holds the marker.
//!
//! The pen is in its real right hand and does NOT follow the line of the doodle: the frog stands so that the area it is drawing is a pen's length
//! in front of that hand, and the hand scribbles in small loops around the area while the stroke reveals itself. The area is the middle of the
//! stroke being drawn, leaning a quarter of the way to where its ink has reached.
use super::*;
use crate::pet::draw::PEN_TIP;
use crate::pet::tools;

/// Where the frog stands to draw at `area` facing `heading`: the pen tip (`PEN_TIP`, in the frog's own frame) lands on the area.
pub fn stand_for(area: (f32, f32), heading: f32, kp: f32) -> (f32, f32) {
    let (s, c) = (heading + std::f32::consts::FRAC_PI_2).sin_cos();
    let local = (PEN_TIP.0 * kp, PEN_TIP.1 * kp);
    (area.0 - (local.0 * c - local.1 * s), area.1 - (local.0 * s + local.1 * c))
}

/// The small scribble of the hand around the area, `t` seconds into the job (logical units, before `kp`): loops about 2 times a second, a few units wide.
pub fn scribble(t: f32) -> (f32, f32) {
    ((t * 13.0).cos() * 6.5 + (t * 5.3).sin() * 3.0, (t * 16.0).sin() * 4.5 + (t * 6.1).cos() * 2.5)
}

impl Pet {
    /// One frame of a frog's scribble after the strokes were asked for: the area being drawn, the frog standing behind its hand, the tip scribbling.
    pub(super) fn frog_pen(&mut self, w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        let area = {
            let Some((specs, origin)) = &self.ink else { return };
            let Some(now) = specs.iter().rev().find(|s| self.t >= s.delay).or(specs.first()) else { return };
            let o = if now.anchor.is_some() { (origin.0 + now.at.0, origin.1 + now.at.1) } else { now.at };
            let (l, t, r, b) = if now.kind.is_text() { tools::words_box(now) } else {
                let pts = tools::stroke_points(now);
                pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, q| (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1)))
            };
            let head = tools::tip_of(now, (self.t - now.delay).max(0.0));
            let c = ((l + r) / 2.0, (t + b) / 2.0);
            (o.0 + c.0 * 0.75 + head.0 * 0.25, o.1 + c.1 * 0.75 + head.1 * 0.25)
        };
        let sc = scribble(self.t);
        let tip = (area.0 + sc.0 * kp, area.1 + sc.1 * kp);
        let color = self.ink.as_ref().and_then(|i| i.0.first()).map_or(0, |s| s.color);
        self.gear = Some(Gear::Marker { tip, color });
        // facing up with the paper above it; with no room below the paper the frog stands above it and faces down
        let up = -std::f32::consts::FRAC_PI_2;
        let face = if stand_for(area, up, kp).1 > w.h - 40.0 * kp { -up } else { up };
        let target = clamp(stand_for(area, face, kp), w.w, w.h, kp, self.species);
        self.heading = turn_toward(self.heading, face, 9.0 * dt);
        let (dx, dy) = (target.0 - self.x, target.1 - self.y);
        if dx.hypot(dy) > 2.0 * kp {
            let a = 1.0 - (-dt * 7.0).exp();
            self.x += dx * a; self.y += dy * a;
            (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.moving = true; self.cycle += dt * 6.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::pet::draw::{Scene, PEN_TIP};
    use crate::pet::icons::Kind;
    use crate::pet::tools::Tools;
    use windows::core::*;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;

    pub(super) fn items() -> Vec<Item> {
        vec![Item { name: "Holiday Photos".into(), kind: Kind::Folder, l: 60.0, t: 200.0, r: 155.0, b: 320.0 }]
    }

    const TILE: (usize, usize) = (400, 320);

    /// One real frog doing `goal` in a 2250 x 600 desktop: the poses (with the strokes drawn so far) at the moments `pick` accepts, one per call.
    fn snapshots(seed: u32, goal: Goal, items: &[Item], want: usize, pick: &dyn Fn(&Pose, &Tools, usize) -> bool) -> Vec<(Pose, Tools)> {
        let k = 1.25;
        let mut w = World::plain(2250.0, 600.0, k, 12, items);
        w.over = true; w.tools = true; w.nest = Some((2150.0, 500.0)); w.bottom = 580.0; w.mischief = 0.0;
        let mut p = Pet::new(seed, 2250.0, 600.0);
        p.species = Species::Frog; p.hunger = 0.3;
        if goal == Goal::Stalk { p.lure_at = Some((p.x + 150.0, p.y)); }
        p.begin(goal, &w);
        let mut t = Tools::default();
        let (mut out, mut n_pick) = (vec![], 0usize);
        for _ in 0..(40.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            for e in p.drain_events() { if let Ev::Stroke(s) = e { t.add_stroke(s); } }
            p.drain_sfx();
            t.tick(1.0 / 30.0);
            let pose = p.pose(&w);
            if pick(&pose, &t, n_pick) { out.push((pose, t.clone())); n_pick += 1; if out.len() >= want { break; } }
        }
        out
    }

    /// Paint one pose into a tile of the contact sheet (crop around the pet).
    fn tile(sheet: &mut [u8], sw: usize, at: (usize, usize), pose: &Pose, tools: &Tools, items: &[Item]) {
        let k = 1.25f32;
        let (w, h) = (2250usize, 600usize);
        let raw = crate::pet_checks::render_png("r5-frog-scratch.png", (w as u32, h as u32), [58, 44, 40], &[], &|painter, tex| {
            let sc = Scene { poses: std::slice::from_ref(pose), nest: None, tools, items };
            painter.draw_scene(tex, &sc, k, (w as f32, h as f32), false, None).unwrap();
        });
        let (cx, cy) = (pose.x as i32 - TILE.0 as i32 / 2, pose.y as i32 - TILE.1 as i32 / 2 - 20);
        for y in 0..TILE.1 { for x in 0..TILE.0 {
            let (sx, sy) = (cx + x as i32, cy + y as i32);
            let on = sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h;
            let src = if on { let i = (sy as usize * w + sx as usize) * 4; [raw[i], raw[i + 1], raw[i + 2], raw[i + 3]] } else { [0, 0, 0, 0] };
            let edge = x == 0 || y == 0 || x == TILE.0 - 1 || y == TILE.1 - 1;
            let base = if edge { [120u32, 110, 100] } else { [58, 44, 40] };
            let a = src[3] as u32;
            let o = ((at.1 + y) * sw + at.0 + x) * 4;
            for c in 0..3 { sheet[o + c] = (src[c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[o + 3] = 255;
        } }
    }

    fn save(name: &str, w: usize, h: usize, px: &[u8]) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(name);
            let _ = std::fs::create_dir_all(out.parent().unwrap());
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = wic.CreateStream().unwrap();
            stream.InitializeFromFilename(&HSTRING::from(out.as_os_str()), GENERIC_WRITE.0).unwrap();
            let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap();
            enc.Initialize(&stream, WICBitmapEncoderNoCache).unwrap();
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).unwrap();
            let frame = frame.unwrap();
            frame.Initialize(None).unwrap();
            frame.SetSize(w as u32, h as u32).unwrap();
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut fmt).unwrap();
            frame.WritePixels(h as u32, (w * 4) as u32, px).unwrap();
            frame.Commit().unwrap();
            enc.Commit().unwrap();
            println!("sheet: {}", out.display());
        }
    }

    /// A frog's scribble: the pen tip stays a pen's length in front of the frog's right hand wherever the frog stands (the frog stands for it), the
    /// hand scribbles in small loops (the tip changes direction many times a second and never runs far from the area), and the frog faces the paper.
    #[test]
    fn the_frogs_pen_stays_at_its_hand_and_scribbles_in_small_loops() {
        let its = items();
        let k = 1.25f32;
        let mut w = World::plain(2250.0, 600.0, k, 12, &its);
        w.over = true; w.tools = true; w.nest = Some((2150.0, 500.0)); w.bottom = 580.0; w.mischief = 0.0;
        let mut settled = 0usize;
        for seed in [3u32, 8, 21, 34, 55] {
            let mut p = Pet::new(seed, 2250.0, 600.0);
            p.species = Species::Frog;
            p.begin(Goal::Scribble(Some(0)), &w);
            let mut tips: Vec<(f32, f32)> = vec![];
            let mut prev = (0.0f32, 0.0f32);
            for _ in 0..(14.0 * 30.0) as usize {
                p.step(1.0 / 30.0, &w);
                p.drain_events(); p.drain_sfx();
                let pose = p.pose(&w);
                let Some(Gear::Marker { tip, .. }) = pose.gear else { continue };
                // where the tip is in the frog's own frame (x to its right, y down, head up), logical units at scale 1
                let (s, c) = (-(pose.heading + std::f32::consts::FRAC_PI_2)).sin_cos();
                let (dx, dy) = ((tip.0 - pose.x) / k, (tip.1 - pose.y) / k);
                let local = (dx * c - dy * s, dx * s + dy * c);
                let still = (pose.x - prev.0).hypot(pose.y - prev.1) < 0.3 && p.t > 0.5;
                prev = (pose.x, pose.y);
                if still {
                    settled += 1;
                    let off = (local.0 - PEN_TIP.0).hypot(local.1 - PEN_TIP.1);
                    assert!(off <= 14.0, "seed {seed}: the pen is {off:.1} units from where its hand holds it (frog at {:.0},{:.0} heading {:.2}, tip {tip:?}, t={:.2})", pose.x, pose.y, pose.heading, p.t);
                    assert!(pose.heading.sin().abs() > 0.99, "seed {seed}: facing the paper (heading {})", pose.heading);
                }
                tips.push(tip);
            }
            assert!(tips.len() > 100, "seed {seed}: it never held the marker");
            // small loops: over every half second the tip wanders over a few units (it is moving) but nowhere near a line's length (it is not following one)
            let mut spans: Vec<f32> = tips.chunks(15).filter(|c| c.len() == 15).map(|c| {
                let (x0, x1) = c.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
                let (y0, y1) = c.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.1), a.1.max(q.1)));
                (x1 - x0).hypot(y1 - y0)
            }).collect();
            spans.sort_by(|a, b| a.total_cmp(b));
            let median = spans[spans.len() / 2];
            assert!((10.0..=60.0).contains(&median), "seed {seed}: the tip wanders {median:.1} px over half a second");
        }
        assert!(settled > 100, "the frog never stood still at its paper ({settled})");
    }

    /// The contact sheet of the frog at work: twelve moments of scribbling (three seeds x four moments of the first stroke), the hunt (the bug
    /// on its thread, the tongue out) and the four jump poses. `NJW_R5_NAME=r5-frog-before.png` names the file (default `r5-frog-after.png`).
    #[test]
    fn render_the_frog_at_work() {
        let its = items();
        let mut tiles: Vec<(Pose, Tools)> = vec![];
        for (seed, goal) in [(3u32, Goal::Scribble(None)), (8, Goal::Scribble(Some(0))), (21, Goal::Scribble(None)), (34, Goal::Scribble(Some(0)))] {
            let marks = [0.15f32, 0.4, 0.65, 0.9];
            tiles.extend(snapshots(seed, goal, &its, 3, &|pose: &Pose, t: &Tools, n| {
                matches!(pose.gear, Some(Gear::Marker { .. })) && t.strokes.first().is_some_and(|s| t.local_t(s) >= marks[n.min(3)] * s.spec.dur)
            }));
        }
        // the hunt: the bug on its thread, the tongue out
        for seed in [5u32, 12] {
            tiles.extend(snapshots(seed, Goal::Stalk, &its, 1, &|pose: &Pose, _: &Tools, _| pose.lure.is_some() && pose.eat.is_none() && pose.anim == Anim::Idle));
            tiles.extend(snapshots(seed, Goal::Stalk, &its, 1, &|pose: &Pose, _: &Tools, _| pose.eat.is_some_and(|e| e.t >= 0.2)));
        }
        // the jump: crouch, launch, air, land
        for (i, a) in [Anim::Crouch, Anim::Launch, Anim::Air, Anim::Land].into_iter().enumerate() {
            let p = Pose { x: 200.0, y: 260.0, heading: -0.6 + i as f32 * 0.3, anim: a, lift: if a == Anim::Air { 30.0 } else { 0.0 }, ..Pose::at_rest(Species::Frog) };
            tiles.push((p, Tools::default()));
        }
        let (cols, rows) = (5usize, (tiles.len() + 4) / 5);
        let (sw, sh) = (cols * TILE.0, rows * TILE.1);
        let mut sheet = vec![0u8; sw * sh * 4];
        for (i, (p, t)) in tiles.iter().enumerate() { tile(&mut sheet, sw, ((i % cols) * TILE.0, (i / cols) * TILE.1), p, t, &its); }
        let name = std::env::var("NJW_R5_NAME").unwrap_or_else(|_| "r5-frog-after.png".into());
        save(&name, sw, sh, &sheet);
        assert!(tiles.len() >= 16, "only {} moments found", tiles.len());
    }
}
