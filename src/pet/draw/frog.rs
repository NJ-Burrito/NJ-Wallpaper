//! The frog's own hand at work (frog crew, round 5): the marker and the thread of the hunt are held in the frog's real right hand, which is
//! painted in its sprite, and the arm that reaches out of the body is its own forearm. Nothing here follows the line of a doodle: the brain
//! (`brain/frog.rs`) puts the pen tip in the area being drawn, the hand scribbles around it, and this file only draws what that hand holds.
use super::*;
use crate::pet::brain::Lure;

/// The sprite's right forearm, in art units with the head up (`tools/pets3d/frog.py`, the idle pose): the elbow, and the middle of the hand.
const ELBOW: (f32, f32) = (156.0, 94.6);
const HAND: (f32, f32) = (166.0, 62.0);
/// The pen tip when the frog holds a marker: logical units from the frog's centre, head up (x to its right, y down). The pen runs from the
/// tip to the hand along `PEN_DIR` (tip towards hand) for `PEN_LEN`. The brain stands the frog so that the area being drawn is at the tip.
pub const PEN_TIP: (f32, f32) = (27.0, -40.0);
const PEN_DIR: (f32, f32) = (0.25, 0.97);
pub const PEN_LEN: f32 = 13.0;
/// Where the right hand holds the hunt's thread: logical units from the frog's centre, head up.
const HOLD: (f32, f32) = (37.0, -32.0);
const SKIN: u32 = 0xEC5C14;
const SKIN_LIT: u32 = 0xFF9A4A;
const SKIN_EDGE: u32 = 0x4A1404;

/// The row of the leap at `Pose::hop`: gathering, six looks from take-off to touch-down, and back to rest.
pub fn hop_row(hop: f32) -> u32 {
    const LEAP: [(f32, u32); 9] = [(0.5, 6), (1.0, 1), (1.07, 7), (1.18, 2), (1.28, 8), (1.68, 3), (1.84, 9), (2.5, 4), (3.0, 10)];
    LEAP.iter().find(|e| hop < e.0).map_or(0, |e| e.1)
}

/// The frog stands with the hunt's thread in its hand: its sprite is the one without that forearm.
pub fn holds_thread(p: &Pose, k: f32) -> bool {
    let Some(l) = p.lure else { return false };
    if !matches!(p.anim, Anim::Idle | Anim::Eat(_) | Anim::Walk) || p.hop >= 0.0 || p.zz || p.eat.is_some() { return false; }
    let kp = k * p.scale;
    let g = art(Species::Frog).size * kp / UNITS;
    let h = apply(rot(p.heading + FRAC_PI_2), ((HAND.0 - 100.0) * g, (HAND.1 - 100.0) * g));
    (l.x - p.x - h.0).hypot(l.y - 6.0 * k - p.y - h.1) < 95.0 * kp
}

/// A point of the head-up art, on the screen (the sprite's own placement, squash and lift included).
fn world(lay: &Lay, art: (f32, f32)) -> (f32, f32) {
    let q = apply(rot(lay.ang), ((art.0 - 100.0) * lay.u, (art.1 - 100.0) * lay.u));
    let m = apply(lay.m, q);
    (lay.at.0 + m.0, lay.at.1 + m.1)
}

/// The pen's direction from its tip towards the hand, on the screen, for a frog heading `heading`.
pub fn pen_dir(heading: f32) -> (f32, f32) { apply(rot(heading + FRAC_PI_2), PEN_DIR) }

impl Painter {
    /// The forearm from the sprite's elbow to a fist at `hand`: as thick as the painted forearm, round at both ends.
    unsafe fn frog_arm(&self, _p: &Pose, lay: &Lay, hand: (f32, f32)) {
        let dc = &self.dc;
        let kp = lay.kp;
        let e = world(lay, ELBOW);
        let (ax, ay) = (hand.0 - e.0, hand.1 - e.1);
        let al = ax.hypot(ay).max(1.0);
        // a forearm that thins towards the wrist: two segments, the upper one thicker, with a round joint at the elbow
        let m = ((e.0 + hand.0) / 2.0, (e.1 + hand.1) / 2.0);
        for (w0, w1, c) in [(13.2f32 * kp, 11.0f32 * kp, SKIN_EDGE), (11.2 * kp, 9.0 * kp, SKIN)] {
            dc.DrawLine(pt(e.0, e.1), pt(m.0, m.1), self.c(c, 1.0), w0, None);
            dc.DrawLine(pt(m.0, m.1), pt(hand.0, hand.1), self.c(c, 1.0), w1, None);
            dc.FillEllipse(&el(e.0, e.1, w0 * 0.5, w0 * 0.5), self.c(c, 1.0));
            dc.FillEllipse(&el(m.0, m.1, w1 * 0.5 + 0.3 * kp, w1 * 0.5 + 0.3 * kp), self.c(c, 1.0));
        }
        // the light runs along its upper side, as on the painted limbs
        let lit = |q: (f32, f32)| pt(q.0 - 1.9 * kp, q.1 - 2.3 * kp);
        dc.DrawLine(lit(e), lit(m), self.c(SKIN_LIT, 0.75), 3.4 * kp, None);
        dc.DrawLine(lit(m), lit(hand), self.c(SKIN_LIT, 0.75), 2.8 * kp, None);
        // the fist: it covers the painted hand it replaces; fingers wrap the pen with a thumb across
        dc.FillEllipse(&el(hand.0, hand.1, 7.4 * kp, 6.8 * kp), self.c(SKIN_EDGE, 1.0));
        dc.FillEllipse(&el(hand.0, hand.1, 6.0 * kp, 5.4 * kp), self.c(SKIN, 1.0));
        let (ux, uy) = (ay / al, -ax / al);
        for s in [-1.0f32, 0.0, 1.0] {
            let c = (hand.0 + ux * s * 3.0 * kp, hand.1 + uy * s * 3.0 * kp);
            dc.DrawLine(pt(c.0 - ax / al * 2.2 * kp, c.1 - ay / al * 2.2 * kp), pt(c.0 + ax / al * 3.6 * kp, c.1 + ay / al * 3.6 * kp), self.c(SKIN_EDGE, 0.55), 0.9 * kp, None);
        }
    }

    /// The marker in the frog's right hand, its tip at `tip` (the brain moves the tip in small scribbles around the area it is drawing).
    pub(super) unsafe fn frog_marker(&self, tip: (f32, f32), color: u32, p: &Pose, k: f32) {
        let dc = &self.dc;
        let lay = layout(p, k);
        let kp = lay.kp;
        let (ux, uy) = pen_dir(p.heading);
        let hand = (tip.0 + ux * PEN_LEN * kp, tip.1 + uy * PEN_LEN * kp);
        let back = (tip.0 + ux * (PEN_LEN + 22.0) * kp, tip.1 + uy * (PEN_LEN + 22.0) * kp);
        self.frog_arm(p, &lay, hand);
        dc.DrawLine(pt(back.0, back.1), pt(tip.0, tip.1), self.c(0x30343C, 1.0), 6.0 * k, None); // the barrel
        dc.DrawLine(pt(back.0, back.1), pt(back.0 - ux * 10.0 * k, back.1 - uy * 10.0 * k), self.c(color, 1.0), 6.4 * k, None); // the cap at the back, in the ink's colour
        dc.DrawLine(pt(tip.0 + ux * 1.0 * k, tip.1 + uy * 1.0 * k), pt(tip.0 + ux * 5.0 * k, tip.1 + uy * 5.0 * k), self.c(color, 1.0), 4.0 * k, None); // the nib
        dc.FillEllipse(&el(tip.0, tip.1, 2.6 * k, 2.6 * k), self.c(color, 1.0));
        // the fingers over the barrel
        let (nx, ny) = (-uy, ux);
        dc.FillEllipse(&el(hand.0, hand.1, 5.4 * kp, 4.8 * kp), self.c(SKIN, 1.0));
        dc.DrawLine(pt(hand.0 - nx * 4.4 * kp, hand.1 - ny * 4.4 * kp), pt(hand.0 + nx * 4.4 * kp, hand.1 + ny * 4.4 * kp), self.c(SKIN_EDGE, 0.8), 1.0 * kp, None);
    }

    /// Whether the frog holds the thread: only standing near the bug (its arms are in the idle pose), never mid-leap.
    fn frog_holds(&self, p: &Pose, k: f32) -> bool { holds_thread(p, k) }

    /// Where the frog's right hand holds the thread of its hunt: out along its right side and a little forward of its painted hand, whatever the
    /// bug does (the thread runs from there to the bug).
    fn frog_hold(&self, p: &Pose, lay: &Lay) -> (f32, f32) {
        let (s, c) = (p.heading + FRAC_PI_2).sin_cos();
        let (lx, ly) = (HOLD.0 * lay.kp, HOLD.1 * lay.kp);
        (lay.at.0 + lx * c - ly * s, lay.at.1 + lx * s + ly * c)
    }

    /// The bug on its thread, the thread held in the frog's right hand (drawn before the frog, so its hand is not on it: see `frog_hold_hand`).
    pub(super) unsafe fn frog_lure(&self, l: &Lure, p: &Pose, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let lay = layout(p, k);
        let (jx, jy) = ((p.fx * 23.0).sin() * 2.0 * k, (p.fx * 31.0).cos() * 1.6 * k);
        let (x, y) = (l.x + jx, l.y + jy);
        let top = (x, y - 6.0 * k);
        if self.frog_holds(p, k) {
            let h = self.frog_hold(p, &lay);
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
        let flap = 0.55 + 0.45 * (p.fx * 50.0).sin().abs();
        for s in [-1.0f32, 1.0] { dc.FillEllipse(&el(x + s * 6.0 * k, y - 3.0 * k, 6.0 * k * flap, 3.4 * k), self.c(0xDCEBFF, 0.82)); }
        dc.FillEllipse(&el(x, y, 3.2 * k, 5.2 * k), self.c(0x2A1F18, 1.0));
        dc.FillEllipse(&el(x, y - 5.0 * k, 2.0 * k, 2.0 * k), self.c(0x2A1F18, 1.0));
    }

    /// The frog's hand that holds the thread, drawn over its body (the thread itself is under the frog).
    pub(super) unsafe fn frog_hold_hand(&self, p: &Pose, k: f32) {
        self.dc.SetTransform(&Matrix3x2::identity());
        let lay = layout(p, k);
        if !self.frog_holds(p, k) { return; }
        let h = self.frog_hold(p, &lay);
        self.frog_arm(p, &lay, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pen is held where the sprite's own right hand is: the fist the pen needs is a short reach from the painted hand (not a new hand
    /// somewhere else), and the thread's hold is a short reach too. Logical units at pet scale 1 (the art is 166 units across 280 art units).
    #[test]
    fn the_pen_and_the_thread_are_held_in_the_painted_right_hand() {
        let u = 166.0 / 280.0;
        let painted = ((HAND.0 - 100.0) * u, (HAND.1 - 100.0) * u);
        let elbow = ((ELBOW.0 - 100.0) * u, (ELBOW.1 - 100.0) * u);
        let fist = (PEN_TIP.0 + PEN_DIR.0 * PEN_LEN, PEN_TIP.1 + PEN_DIR.1 * PEN_LEN);
        let d = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
        assert!(painted.0 > 0.0, "it is the frog's right hand");
        assert!(d(fist, painted) <= 15.0, "the fist is {:.1} units from the painted hand", d(fist, painted));
        assert!(d(HOLD, painted) <= 24.0, "the thread's hold is {:.1} units from the painted hand", d(HOLD, painted));
        assert!(d(fist, elbow) <= 3.2 * d(painted, elbow), "the forearm is not stretched past 3x its painted length");
        // the pen runs from the tip towards the hand, forward-up: the tip is further forward than the fist
        assert!(PEN_TIP.1 < fist.1);
    }
}
