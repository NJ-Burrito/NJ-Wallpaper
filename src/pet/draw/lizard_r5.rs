//! The lizard's right front foot at work (rounds 5 and 6). Everything here is for the lizard only (the other animals have their own); `props.rs` and
//! `draw.rs` call in with a line each.
//!
//! Round 6: the pen and the thread of the hunt are held in the lizard's own right front foot. The sprite has a `hold` row (row 6) with no right front
//! limb; this file draws that limb live, from the sprite's own shoulder (under the body, like the painted ones) to a hand that is always at the
//! thing it holds, and the foot over it: a small palm with three toes curled round the pen or the thread. The pen does not follow the line of the
//! doodle: the brain (`brain/lizard_hand.rs`) stands the lizard beside the page, as the penguin stands, and the hand scribbles a few units about the
//! page's near edge. The marks: they float at the head, wherever it points, and are bigger than the other animals' (`MARK`).
use super::*;
use crate::pet::brain::{Face, Pose};

/// How much bigger than the others' the lizard's mood marks are drawn.
pub const MARK: f32 = 1.5;
/// The right front limb's start in the head-up art: just inside the body at the shoulder (`lizard()` in `tools/pets3d/lizard.py`).
const SHOULDER: (f32, f32) = (118.0, 85.0 - LIZARD_DY);
/// Where the right foot holds the thread of the hunt, in the head-up art (a little forward of where the painted foot rests).
const HOLD: (f32, f32) = (170.0, 68.0 - LIZARD_DY);
/// The pen, in logical units at scale 1: from its tip to the grip, and from the grip to the butt; its slant from the horizontal (tip lower).
pub const PEN_GRIP: f32 = 12.0;
const PEN_BUTT: f32 = 13.0;
const PEN_SLANT: f32 = 0.55;
/// How far the live arm reaches from its shoulder (logical units at scale 1).
pub const ARM_MAX: f32 = 44.0;
/// The painted limbs' colours: amber gold, its lit side, the dark painted edge, the leopard spots and the pink toe pads.
const SKIN: u32 = 0xF99A12;
const SKIN_LIT: u32 = 0xFFD45A;
const LINE: u32 = 0x5A2602;
const SPOT: u32 = 0x4A1E06;
const PAD: u32 = 0xFFB6A4;

/// A point of the head-up art on the screen (the sprite's own turn, squash and lift included).
fn world(lay: &Lay, a: (f32, f32)) -> (f32, f32) {
    let v = apply(lay.m, apply(rot(lay.ang), ((a.0 - 100.0) * lay.u, (a.1 - 100.0) * lay.u)));
    (lay.at.0 + v.0, lay.at.1 + v.1)
}

fn unit(v: (f32, f32)) -> (f32, f32) { let l = v.0.hypot(v.1); if l < 1e-4 { (1.0, 0.0) } else { (v.0 / l, v.1 / l) } }

/// The fly on its thread: where it hangs for pose `p` (it trembles a little).
fn fly_top(l: &crate::pet::brain::Lure, p: &Pose, k: f32) -> (f32, f32) {
    (l.x + (p.fx * 23.0).sin() * 2.0 * k, l.y - 6.0 * k + (p.fx * 31.0).cos() * 1.6 * k)
}

/// Whether the lizard holds the thread of the hunt in its right foot: it stands (or strikes) near the fly. Only standing still: its legs are
/// painted in the walk frames. The sprite then takes its `hold` row.
pub fn holds_thread(p: &Pose, k: f32) -> bool {
    let Some(l) = p.lure else { return false };
    if !matches!(p.anim, Anim::Idle | Anim::Eat(_)) { return false; }
    let kp = k * p.scale;
    // the hold point from the pose alone (the sprite's own turn is a few degrees at most: near enough for a yes or no)
    let (s, c) = (p.heading + FRAC_PI_2).sin_cos();
    let (lx, ly) = (32.5 * kp, -16.0 * kp);
    let h = (p.x + lx * c - ly * s, p.y + lx * s + ly * c);
    (l.x - h.0).hypot(l.y - 6.0 * k - h.1) < 95.0 * kp
}

/// What the right foot holds, for the pose `p`: the hand, the shoulder it reaches from, and the direction along the held thing away from the hand
/// (towards the pen's tip, or towards the fly), all in screen pixels.
pub struct Grip { pub hand: (f32, f32), pub shoulder: (f32, f32), pub axis: (f32, f32), pub tip: (f32, f32), pub pen: bool }

fn grip_of(p: &Pose, lay: &Lay, k: f32) -> Option<Grip> {
    let kp = lay.kp;
    let shoulder = world(lay, SHOULDER);
    if let Some(Gear::Marker { tip, .. }) = p.gear {
        // the pen slants from the paper back towards the body: the page is on the side of the tip
        let s = if tip.0 >= lay.at.0 { 1.0f32 } else { -1.0 };
        let a = PEN_SLANT + 0.16 * (p.fx * 17.0).sin();
        let back = (-s * a.cos(), -a.sin()); // from the tip towards the grip
        let mut hand = (tip.0 + back.0 * PEN_GRIP * kp, tip.1 + back.1 * PEN_GRIP * kp);
        // a pen out of reach (the pet is still arriving): the hand stops at its length and the pen's tip is short of the ink
        let (dx, dy) = (hand.0 - shoulder.0, hand.1 - shoulder.1);
        let (l, max) = (dx.hypot(dy), ARM_MAX * kp);
        if l > max { hand = (shoulder.0 + dx / l * max, shoulder.1 + dy / l * max); }
        let tip = (hand.0 - back.0 * PEN_GRIP * kp, hand.1 - back.1 * PEN_GRIP * kp);
        return Some(Grip { hand, shoulder, axis: (-back.0, -back.1), tip, pen: true });
    }
    let l = p.lure?;
    if !holds_thread(p, k) { return None; }
    let hand = world(lay, HOLD);
    let top = fly_top(&l, p, k);
    Some(Grip { hand, shoulder, axis: unit((top.0 - hand.0, top.1 - hand.1)), tip: top, pen: false })
}

/// The right foot's grip on whatever it holds (None when it holds nothing), for the tests and the painter.
pub fn lizard_grip(p: &Pose, k: f32) -> Option<Grip> { if p.species == Species::Lizard { grip_of(p, &layout(p, k), k) } else { None } }

impl Painter {
    /// The right arm, drawn before the body so that its root hides under it, as the painted limbs' roots do: from the sprite's shoulder, bending
    /// back at the elbow like the painted one, to the hand.
    pub(super) unsafe fn lizard_arm_under(&self, p: &Pose, k: f32) {
        let lay = layout(p, k);
        let Some(g) = grip_of(p, &lay, k) else { return };
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let u = lay.u;
        let back = unit(apply(lay.m, apply(rot(lay.ang), (0.0, 1.0))));
        let (sh, hd) = (g.shoulder, g.hand);
        let mid = ((sh.0 + hd.0) / 2.0, (sh.1 + hd.1) / 2.0);
        let ctl = (mid.0 + back.0 * 22.0 * u, mid.1 + back.1 * 22.0 * u);
        let mut pts = [(0.0f32, 0.0f32); 11];
        for (i, q) in pts.iter_mut().enumerate() {
            let t = i as f32 / 10.0;
            let m = 1.0 - t;
            *q = (m * m * sh.0 + 2.0 * m * t * ctl.0 + t * t * hd.0, m * m * sh.1 + 2.0 * m * t * ctl.1 + t * t * hd.1);
        }
        // as thick as the painted forelegs, thinning towards the wrist
        for (w0, w1, c, a, off) in [(30.0 * u, 20.0 * u, LINE, 1.0, 0.0), (26.0 * u, 16.0 * u, SKIN, 1.0, 0.0), (9.0 * u, 5.0 * u, SKIN_LIT, 0.55, -4.0 * u)] {
            for (i, s) in pts.windows(2).enumerate() {
                let w = w0 + (w1 - w0) * i as f32 / 9.0;
                dc.DrawLine(pt(s[0].0 + off, s[0].1 + off), pt(s[1].0 + off, s[1].1 + off), self.c(c, a), w, None);
                dc.FillEllipse(&el(s[1].0 + off, s[1].1 + off, w / 2.0, w / 2.0), self.c(c, a));
            }
        }
        for (i, r) in [(4usize, 4.6f32), (7, 3.6)] { dc.FillEllipse(&el(pts[i].0, pts[i].1, r * u, r * u), self.c(SPOT, 1.0)); }
    }

    /// The pen in the foot, or the foot on the thread: over the body.
    pub(super) unsafe fn lizard_marker(&self, color: u32, p: &Pose, k: f32) {
        let lay = layout(p, k);
        let Some(g) = grip_of(p, &lay, k) else { return };
        let (dc, kp) = (&self.dc, lay.kp);
        dc.SetTransform(&Matrix3x2::identity());
        if g.pen {
            let a = g.axis;
            let butt = (g.hand.0 - a.0 * PEN_BUTT * kp, g.hand.1 - a.1 * PEN_BUTT * kp);
            let cap = (butt.0 + a.0 * 7.0 * kp, butt.1 + a.1 * 7.0 * kp);
            let nib = (g.tip.0 - a.0 * 4.0 * kp, g.tip.1 - a.1 * 4.0 * kp);
            dc.DrawLine(pt(butt.0, butt.1), pt(g.tip.0, g.tip.1), self.c(0x30343C, 1.0), 5.4 * kp, None); // the barrel
            dc.DrawLine(pt(butt.0, butt.1), pt(cap.0, cap.1), self.c(color, 1.0), 5.8 * kp, None); // the cap, in the ink's colour
            dc.DrawLine(pt(nib.0, nib.1), pt(g.tip.0, g.tip.1), self.c(color, 1.0), 4.0 * kp, None); // the nib
            dc.FillEllipse(&el(g.tip.0, g.tip.1, 2.5 * kp, 2.5 * kp), self.c(color, 1.0));
        }
        self.lizard_paw(&g, kp);
    }

    /// The foot over what it holds: a small palm beside it and three short toes laid across it from the body's side, each with a round pink pad.
    unsafe fn lizard_paw(&self, g: &Grip, kp: f32) {
        let dc = &self.dc;
        let a = g.axis;
        let mut n = (-a.1, a.0);
        if n.0 * (g.shoulder.0 - g.hand.0) + n.1 * (g.shoulder.1 - g.hand.1) < 0.0 { n = (-n.0, -n.1); } // across it, towards the body
        let palm = (g.hand.0 + n.0 * 3.4 * kp - a.0 * 1.2 * kp, g.hand.1 + n.1 * 3.4 * kp - a.1 * 1.2 * kp);
        dc.FillEllipse(&el(palm.0, palm.1, 6.6 * kp, 6.6 * kp), self.c(LINE, 1.0));
        dc.FillEllipse(&el(palm.0, palm.1, 5.2 * kp, 5.2 * kp), self.c(SKIN, 1.0));
        dc.FillEllipse(&el(palm.0 - 1.6 * kp, palm.1 - 1.6 * kp, 2.2 * kp, 2.2 * kp), self.c(SKIN_LIT, 0.7));
        for i in -1..=1 {
            let c = (g.hand.0 + a.0 * i as f32 * 4.0 * kp, g.hand.1 + a.1 * i as f32 * 4.0 * kp);
            let (s, e) = ((c.0 + n.0 * 3.0 * kp, c.1 + n.1 * 3.0 * kp), (c.0 - n.0 * 3.2 * kp + a.0 * 0.8 * kp, c.1 - n.1 * 3.2 * kp + a.1 * 0.8 * kp));
            for (w, col) in [(6.6 * kp, LINE), (4.4 * kp, SKIN)] {
                dc.DrawLine(pt(s.0, s.1), pt(e.0, e.1), self.c(col, 1.0), w, None);
                dc.FillEllipse(&el(e.0, e.1, w / 2.0, w / 2.0), self.c(col, 1.0));
            }
            dc.FillEllipse(&el(e.0, e.1, 2.7 * kp, 2.7 * kp), self.c(PAD, 1.0)); // the round pad
        }
    }

    /// The fly on its thread, the thread held in the lizard's right foot (drawn before the body; the foot itself comes after, `lizard_marker`).
    pub(super) unsafe fn lizard_lure(&self, l: &crate::pet::brain::Lure, p: &Pose, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let top = fly_top(l, p, k);
        let (x, y) = (top.0, top.1 + 6.0 * k);
        if p.gear.is_none() {
            if let Some(g) = lizard_grip(p, k) {
                let h = g.hand;
                // a taut thread with a little sag
                let (mx, my) = ((h.0 + top.0) / 2.0, (h.1 + top.1) / 2.0 + 4.0 * k);
                let mut prev = h;
                for i in 1..=10 {
                    let t = i as f32 / 10.0;
                    let q = ((1.0 - t) * (1.0 - t) * h.0 + 2.0 * t * (1.0 - t) * mx + t * t * top.0, (1.0 - t) * (1.0 - t) * h.1 + 2.0 * t * (1.0 - t) * my + t * t * top.1);
                    dc.DrawLine(pt(prev.0, prev.1), pt(q.0, q.1), self.c(0x6A5A48, 0.9), 1.1 * k, None);
                    prev = q;
                }
            }
        }
        let flap = 0.55 + 0.45 * (p.fx * 50.0).sin().abs();
        for s in [-1.0f32, 1.0] { dc.FillEllipse(&el(x + s * 6.0 * k, y - 3.0 * k, 6.0 * k * flap, 3.4 * k), self.c(0xDCEBFF, 0.82)); }
        dc.FillEllipse(&el(x, y, 3.2 * k, 5.2 * k), self.c(0x2A1F18, 1.0));
        dc.FillEllipse(&el(x, y - 5.0 * k, 2.0 * k, 2.0 * k), self.c(0x2A1F18, 1.0));
    }

    /// The tongue of the hunt: the mouth opens a little as it flicks out, thin and long, forked at the sticky tip.
    pub(super) unsafe fn lizard_tongue(&self, t: f32, target: (f32, f32), lay: &Lay) {
        let ext = tongue_ext(t);
        if ext <= 0.0 { return; }
        let (dc, kp) = (&self.dc, lay.kp);
        let root = (lay.at.0 + (lay.mouth.0 - lay.at.0) * 0.93, lay.at.1 + (lay.mouth.1 - lay.at.1) * 0.93);
        dc.FillEllipse(&el(root.0, root.1, 3.8 * kp * ext.min(1.0), 3.0 * kp * ext.min(1.0)), self.c(0x8B2A3E, 1.0));
        dc.DrawEllipse(&el(root.0, root.1, 3.8 * kp * ext.min(1.0), 3.0 * kp * ext.min(1.0)), self.c(0x2A1A0E, 1.0), 0.9 * kp, None);
        let (dx, dy) = (target.0 - lay.mouth.0, target.1 - lay.mouth.1);
        let d = dx.hypot(dy).max(1.0);
        let len = (d * ext).min(150.0 * kp * ext);
        let (ux, uy) = (dx / d, dy / d);
        let tip = (lay.mouth.0 + ux * len, lay.mouth.1 + uy * len);
        for (t0, t1, w) in [(0.0f32, 0.45f32, 4.4f32), (0.45, 0.8, 3.6), (0.8, 1.0, 2.8)] {
            let (a, b) = ((root.0 + (tip.0 - root.0) * t0, root.1 + (tip.1 - root.1) * t0), (root.0 + (tip.0 - root.0) * t1, root.1 + (tip.1 - root.1) * t1));
            dc.DrawLine(pt(a.0, a.1), pt(b.0, b.1), self.c(0xF06E8C, 1.0), w * kp, None);
        }
        // the fork: two short tines
        for s in [-1.0f32, 1.0] {
            let (nx, ny) = (-uy * s, ux * s);
            dc.DrawLine(pt(tip.0, tip.1), pt(tip.0 + (ux * 0.8 + nx * 0.6) * 4.6 * kp, tip.1 + (uy * 0.8 + ny * 0.6) * 4.6 * kp), self.c(0xF06E8C, 1.0), 2.0 * kp, None);
        }
    }
}

impl Painter {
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
