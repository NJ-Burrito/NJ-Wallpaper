//! Round 5, lizard: the marker in its own front foot, and its mood marks. Everything here is for the lizard only (the other animals have
//! their own); `props.rs` `gear` and `draw.rs` `overlay` call in with one line each.
//!
//! The pen: the lizard's front feet are painted into its sprite (`lizard()` in `pets.html`), so the pen is held where the painted foot of the
//! sprite row on screen is (`lizard_front_feet`, the same `leg` cycle as the art), not on a second arm of its own. The foot nearer the pen holds it:
//! three toes curl over the barrel, the hand shakes a little and the tip scribbles in the area of the ink instead of tracing it.
//! The marks: they float at the head, wherever it points, and are bigger than the other animals' (`MARK`).
use super::*;
use crate::pet::brain::{Face, Pose};

/// How much bigger than the others' the lizard's mood marks are drawn.
pub const MARK: f32 = 1.5;
/// How far (in logical units) from the foot the pen may reach before it stops at its length (the ink starts a moment after the pet arrives).
const PEN_REACH: f32 = 44.0;

/// Art position (head up, before the sprite's turn) of the lizard's front foot `side` (-1 left, +1 right) in sprite row `row`: the `leg` cycle of `lizard()`
/// in `pets.html` (the front-left foot runs at the phase of the cycle, the front-right half a cycle later; the bite stands with both feet forward).
fn foot_art(row: u32, side: f32) -> (f32, f32) {
    let la = 24.0f32;
    let leg = |u: f32| { let u = u.rem_euclid(1.0); if u < 0.5 { (la * (1.0 - 4.0 * u), 0.0) } else { (-la + 4.0 * la * (u - 0.5), (2.0 * PI * (u - 0.5)).sin()) } };
    let (f, lift) = match row {
        1..=4 => { let ph = ((row - 1) as f32 + 0.5) / 4.0; leg(if side < 0.0 { ph } else { ph + 0.5 }) }
        5 => (15.0, 0.0),
        _ => (0.0, 0.0),
    };
    (100.0 + side * (72.0 - 8.0 * lift), 82.0 + LIZARD_DY - f)
}

/// Where the lizard's two front feet (left, right) are on screen, for the sprite row that `p` draws.
pub fn lizard_front_feet(p: &Pose, k: f32) -> [(f32, f32); 2] {
    let lay = layout(p, k);
    [-1.0f32, 1.0].map(|s| {
        let (ax, ay) = foot_art(lay.row, s);
        // the cell is the head-up art already turned by `ang`; the sprite's own matrix (the last few degrees, the squash) goes on top
        let v = apply(lay.m, apply(rot(lay.ang), ((ax - 100.0) * lay.u, (ay - 100.0) * lay.u)));
        (lay.at.0 + v.0, lay.at.1 + v.1)
    })
}

impl Painter {
    /// The marker held in the front foot nearer the pen: the barrel runs from behind the foot to the tip, the colour of the ink at the cap, and three
    /// toes curl over it at the grip.
    pub(super) unsafe fn lizard_marker(&self, tip: (f32, f32), color: u32, p: &Pose, k: f32) {
        let dc = &self.dc;
        let kp = k * p.scale;
        let feet = lizard_front_feet(p, k);
        let d = |f: (f32, f32)| (f.0 - tip.0).hypot(f.1 - tip.1);
        let foot = if d(feet[0]) <= d(feet[1]) { feet[0] } else { feet[1] };
        // the hand scribbles: the grip and the tip both move a little, in small circles of their own
        let (wa, wb) = ((p.fx * 17.0).sin(), (p.fx * 23.0).cos());
        let g = (foot.0 + wa * 1.6 * kp, foot.1 + wb * 1.6 * kp);
        let (sa, sb) = ((p.fx * 13.0).cos(), (p.fx * 19.0).sin());
        let wanted = (tip.0 + sa * 1.8 * kp, tip.1 + sb * 1.8 * kp);
        // from the tip towards the grip; a pen out of reach stops at its length, short of the ink (the pet is still arriving)
        let (mut ux, mut uy) = (g.0 - wanted.0, g.1 - wanted.1);
        let l = ux.hypot(uy);
        if l < 1.0 { (ux, uy) = (0.0, -1.0); } else { ux /= l; uy /= l; }
        let t = if l > PEN_REACH * kp { (g.0 - ux * PEN_REACH * kp, g.1 - uy * PEN_REACH * kp) } else { wanted };
        let back = (g.0 + ux * 20.0 * kp, g.1 + uy * 20.0 * kp);
        let (nx, ny) = (-uy, ux);
        dc.DrawLine(pt(back.0, back.1), pt(t.0, t.1), self.c(0x30343C, 1.0), 6.0 * k, None); // the barrel
        dc.DrawLine(pt(back.0, back.1), pt(t.0 + ux * 9.0 * k, t.1 + uy * 9.0 * k), self.c(color, 1.0), 6.2 * k, None); // the cap, in the ink's colour
        dc.FillEllipse(&el(t.0, t.1, 2.6 * k, 2.6 * k), self.c(color, 1.0));
        // the toes: three short bars over the barrel, ink-dark edge under the foot colour
        for i in -1..=1 {
            let c = (g.0 + ux * i as f32 * 3.8 * kp, g.1 + uy * i as f32 * 3.8 * kp);
            let (a, b) = (pt(c.0 - nx * 5.2 * kp, c.1 - ny * 5.2 * kp), pt(c.0 + nx * 5.2 * kp, c.1 + ny * 5.2 * kp));
            dc.DrawLine(a, b, self.c(0x4A1C0A, 1.0), 4.6 * kp, None);
            dc.DrawLine(a, b, self.c(0xE08038, 1.0), 3.2 * kp, None);
        }
    }

    /// The lizard's mood marks, at its head and bigger than the others'. The head is a little forward of the pose point along the heading; the marks
    /// float above it, and below it when it points down (the body and the forelegs are above it then).
    pub(super) unsafe fn lizard_marks(&self, p: &Pose, k: f32) {
        let dc = &self.dc;
        let kp = k * p.scale;
        let ms = kp * MARK;
        let (sn, cs) = p.heading.sin_cos();
        let lay = layout(p, k);
        let head = (lay.at.0 + cs * 24.0 * kp, lay.at.1 + sn * 24.0 * kp);
        let (hx, hy) = if sn > 0.5 { (head.0, head.1 + 24.0 * kp) } else { (head.0, head.1 - 20.0 * kp) };
        let f = p.fx;
        match p.face {
            Face::Happy => {
                let ph = (f % 2.2) / 2.2;
                let a = (ph * PI).sin();
                let (cx, cy, sz) = (hx, hy - ph * 20.0 * kp, 5.5 * ms);
                dc.SetTransform(&Matrix3x2 { M11: sz, M12: 0.0, M21: 0.0, M22: sz, M31: cx, M32: cy });
                dc.FillGeometry(&self.heart, self.c(0xF0587A, a), None);
                dc.DrawGeometry(&self.heart, self.c(0x8A1F3C, a), 1.1 / sz.max(1.0), None);
                dc.SetTransform(&Matrix3x2::identity());
            }
            Face::Annoyed => self.vein(hx, hy - 4.0 * kp, ms, 1.0 + 0.12 * (f * 10.0).sin()),
            Face::Angry => {
                self.vein(hx, hy - 4.0 * kp, ms * 1.1, 1.0 + 0.18 * (f * 14.0).sin());
                for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    let ph = (f * 0.9 + i as f32 * 0.5) % 1.0;
                    let (cx, cy, r) = (hx + side * 17.0 * kp, hy + 14.0 * kp - ph * 20.0 * kp, (2.6 + ph * 3.6) * ms * 0.8);
                    dc.FillEllipse(&el(cx, cy, r, r), self.c(WHITE, 0.85 * (1.0 - ph)));
                    dc.DrawEllipse(&el(cx, cy, r, r), self.c(0x6C7288, 0.8 * (1.0 - ph)), 1.0 * kp, None);
                }
            }
            Face::Dizzy => {
                let (cx, cy) = (hx, hy - 4.0 * kp);
                let mut prev = (cx, cy);
                for i in 1..=28 {
                    let t = i as f32 / 28.0;
                    let th = f * 5.0 + t * 3.0 * 2.0 * PI;
                    let q = (cx + th.cos() * 9.0 * ms * t, cy + th.sin() * 4.5 * ms * t);
                    dc.DrawLine(pt(prev.0, prev.1), pt(q.0, q.1), self.c(0xFFFFFF, 0.95), 1.6 * kp * 1.3, None);
                    prev = q;
                }
                for i in 0..3 {
                    let a = f * 3.5 + i as f32 * 2.094;
                    let (sx, sy) = (cx + a.cos() * 14.0 * ms, cy + a.sin() * 5.5 * ms);
                    dc.DrawLine(pt(sx - 3.0 * ms, sy), pt(sx + 3.0 * ms, sy), self.c(0xFFD84A, 1.0), 1.7 * kp * 1.3, None);
                    dc.DrawLine(pt(sx, sy - 3.0 * ms), pt(sx, sy + 3.0 * ms), self.c(0xFFD84A, 1.0), 1.7 * kp * 1.3, None);
                }
            }
            Face::Surprised => {
                let (cx, cy) = (hx, hy - 4.0 * kp);
                dc.DrawLine(pt(cx, cy - 7.0 * ms), pt(cx, cy + 1.0 * ms), self.c(0xE8453C, 1.0), 2.8 * ms, None);
                dc.FillEllipse(&el(cx, cy + 6.0 * ms, 1.7 * ms, 1.7 * ms), self.c(0xE8453C, 1.0));
            }
            Face::Resigned => {
                let (cx, cy) = (hx + 13.0 * kp, hy + if sn > 0.5 { -6.0 } else { 14.0 } * kp);
                dc.FillEllipse(&el(cx, cy, 2.4 * ms, 3.4 * ms), self.c(0x9CD3F2, 0.95));
                dc.DrawEllipse(&el(cx, cy, 2.4 * ms, 3.4 * ms), self.c(NAVY, 0.9), 0.9 * ms, None);
            }
            Face::Hungry => {
                // three short squiggles beside the belly that shiver: the tummy rumbles
                let (bx, by) = (lay.at.0 - 34.0 * kp, lay.at.1 - 6.0 * kp);
                for i in 0..3 {
                    let x = bx - i as f32 * 6.5 * kp;
                    let w = 1.7 * ms * (f * 26.0 + i as f32 * 1.7).sin();
                    let pts = [(x, by - 7.0 * ms), (x + w, by - 3.0 * ms), (x - w, by + 1.0 * ms), (x, by + 5.0 * ms)];
                    for s in pts.windows(2) { dc.DrawLine(pt(s[0].0, s[0].1), pt(s[1].0, s[1].1), self.c(NAVY, 0.85), 1.5 * ms, None); }
                }
            }
            Face::Plain | Face::Sated | Face::Focus => {}
        }
    }
}
