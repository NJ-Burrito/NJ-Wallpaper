//! The penguin's marker and net, held in its own flipper. The sprite's "arm" row (row 8) has no flipper on the viewer's right (and none on
//! the near side in the side view): the flipper is drawn here, live, from the same shoulder, as long as the gear needs and pointing at it, in
//! the painted flipper's colours. The pen or the pole is gripped at the flipper's tip. Nothing here reads or writes a file.
use super::*;

/// Where the live flipper's root is in the art (units): the viewer's right shoulder in the front and back views (the sprite is turned
/// round when the gear is on the left), and the near flipper's root in the side view.
const ROOT_FRONT: (f32, f32) = (154.0, 108.0);
const ROOT_SIDE: (f32, f32) = (84.0, 128.0);
/// The flipper from its root to its tip, in art units, and the angle its painted shape rests at (from straight down, outwards).
const FLIPPER_LEN: f32 = 51.0;
/// The painted flipper's outline (the thick paddle of tools/pets3d/penguin.py), from its root with outwards = +x, down = +y: start,
/// then two cubic curves.
const OUTER: [(f32, f32); 3] = [(29.0, 12.0), (32.0, 40.0), (15.0, 53.0)];
const INNER: [(f32, f32); 3] = [(1.0, 42.0), (-4.0, 18.0), (-4.0, 2.0)];
const START: (f32, f32) = (4.0, -4.0);

/// The side of the sprite the gear is on, for the front and back views: true when the viewer's left.
pub(super) fn arm_on_left(p: &Pose) -> bool {
    match p.gear { Some(Gear::Marker { tip, .. }) => tip.0 < p.x, Some(Gear::Net { at, .. }) => at.0 < p.x, None => false }
}

fn bezier(a: (f32, f32), c: &[(f32, f32); 3]) -> Vec<(f32, f32)> {
    (1..=10).map(|i| {
        let t = i as f32 / 10.0;
        let m = 1.0 - t;
        (m * m * m * a.0 + 3.0 * m * m * t * c[0].0 + 3.0 * m * t * t * c[1].0 + t * t * t * c[2].0,
         m * m * m * a.1 + 3.0 * m * m * t * c[0].1 + 3.0 * m * t * t * c[1].1 + t * t * t * c[2].1)
    }).collect()
}

/// The flipper's outline and its two shading lines (the dark underside, the pale rim) as screen points, for the root `s0`, the outward
/// side `ss` (+1 right, -1 left), turned `theta` from straight down (outwards), at `u` pixels per art unit.
fn flipper(s0: (f32, f32), ss: f32, theta: f32, u: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let rest = (15.0f32).atan2(53.0);
    let (sd, cd) = (theta - rest).sin_cos();
    let map = |q: (f32, f32)| (s0.0 + ss * (q.0 * cd + q.1 * sd) * u, s0.1 + (-q.0 * sd + q.1 * cd) * u);
    let (outer, inner) = (bezier(START, &OUTER), bezier(OUTER[2], &INNER));
    let mut shape = vec![START];
    shape.extend(&outer);
    shape.extend(&inner);
    let shade: Vec<_> = inner.iter().map(|q| (q.0 + 3.4, q.1)).collect();
    let rim: Vec<_> = outer.iter().map(|q| (q.0 - 3.0, q.1 + 1.0)).collect();
    (shape.into_iter().map(map).collect(), shade.into_iter().map(map).collect(), rim.into_iter().map(map).collect())
}

impl Painter {
    /// The marker or the net held in the flipper.
    pub(super) unsafe fn penguin_gear(&self, g: &Gear, p: &Pose, k: f32) {
        let _ = self.penguin_arm(g, p, k);
    }

    unsafe fn penguin_arm(&self, g: &Gear, p: &Pose, k: f32) -> Result<()> {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let lay = layout(p, k);
        let (u, kp) = (lay.u, lay.kp);
        let art_pt = |a: (f32, f32)| { let v = apply(lay.m, ((a.0 - 100.0) * u, (a.1 - 100.0) * u - FEET * u)); (lay.at.0 + v.0, lay.at.1 + v.1) };
        let side_view = lay.col == 1;
        // the outward side: the way the sprite faces in the side view, the side of the missing flipper in the other two
        let ss = if lay.m[0] < 0.0 { -1.0f32 } else { 1.0 };
        let s0 = art_pt(if side_view { ROOT_SIDE } else { ROOT_FRONT });
        let target = match *g {
            Gear::Marker { tip, .. } => tip,
            Gear::Net { at, swing } => {
                let u = swing.clamp(0.0, 1.0);
                (at.0 + (u - 0.5) * 70.0 * k, at.1 - (1.0 - (2.0 * u - 1.0).powi(2)) * 26.0 * k - 6.0 * k)
            }
        };
        let (dx, dy) = (target.0 - s0.0, target.1 - s0.1);
        let dist = dx.hypot(dy).max(1.0);
        // the flipper points at the gear's tip but never into its own body or over its face
        let theta = (ss * dx).atan2(dy).clamp(0.14, if side_view { 2.3 } else { 1.9 });
        let dir = (ss * theta.sin(), theta.cos());
        let len = FLIPPER_LEN * u;
        let grip = 13.0 * kp; // from the flipper's tip to the pen's tip (the net's pole goes on to the hoop)
        let hand_d = (dist - grip).clamp(0.7 * len, len);
        let hand = (s0.0 + dir.0 * hand_d, s0.1 + dir.1 * hand_d);
        let (hx, hy) = (target.0 - hand.0, target.1 - hand.1);
        let hl = hx.hypot(hy);
        let pu = if hl > 1.0 { (hx / hl, hy / hl) } else { dir };
        let (limb, edge) = (0x44557E, 0x141B30);

        match *g {
            Gear::Marker { tip: _, color } => {
                // the pen first, then the flipper over its middle and the curled tip over that: the pen's butt is under the flipper, its tip beyond
                let t = (hand.0 + pu.0 * grip.min(hl), hand.1 + pu.1 * grip.min(hl));
                let butt = (hand.0 - pu.0 * 9.0 * kp, hand.1 - pu.1 * 9.0 * kp);
                let band = (t.0 - pu.0 * 8.0 * kp, t.1 - pu.1 * 8.0 * kp);
                dc.DrawLine(pt(butt.0, butt.1), pt(band.0, band.1), self.c(0x30343C, 1.0), 5.0 * kp, None); // the barrel
                dc.DrawLine(pt(band.0, band.1), pt(t.0, t.1), self.c(color, 1.0), 5.0 * kp, None); // the cap, in the ink's colour
                dc.FillEllipse(&el(t.0, t.1, 2.5 * kp, 2.5 * kp), self.c(color, 1.0));
                self.flipper(s0, ss, theta, u, limb, edge)?;
                self.grip(hand, pu, kp, limb, edge);
            }
            Gear::Net { .. } => {
                // the pole runs from behind the hand to the hoop; the hoop is the one the other animals swing
                let butt = (hand.0 - pu.0 * 14.0 * kp, hand.1 - pu.1 * 14.0 * kp);
                dc.DrawLine(pt(butt.0, butt.1), pt(target.0, target.1), self.c(0x7A5A32, 1.0), 3.2 * k, None);
                let (rx, ry) = (24.0 * k, 17.0 * k);
                let (hx, hy) = target;
                dc.FillEllipse(&el(hx, hy, rx, ry), self.c(0xFFFFFF, 0.22));
                for i in -2..=2 { let o = i as f32 * 0.4; dc.DrawLine(pt(hx + o * rx, hy - ry * (1.0 - o * o).max(0.0).sqrt()), pt(hx + o * rx, hy + ry * (1.0 - o * o).max(0.0).sqrt()), self.c(0xFFFFFF, 0.5), 0.9 * k, None); }
                for i in -1..=1 { let o = i as f32 * 0.5; dc.DrawLine(pt(hx - rx * (1.0 - o * o).sqrt(), hy + o * ry), pt(hx + rx * (1.0 - o * o).sqrt(), hy + o * ry), self.c(0xFFFFFF, 0.5), 0.9 * k, None); }
                dc.DrawEllipse(&el(hx, hy, rx, ry), self.c(0x7A5A32, 1.0), 2.6 * k, None);
                self.flipper(s0, ss, theta, u, limb, edge)?;
                self.grip(hand, pu, kp, limb, edge);
            }
        }
        Ok(())
    }

    /// The flipper itself: the painted flipper's shape in its colours, with the dark underside and the pale rim.
    unsafe fn flipper(&self, s0: (f32, f32), ss: f32, theta: f32, u: f32, fill: u32, line: u32) -> Result<()> {
        let dc = &self.dc;
        let (shape, shade, rim) = flipper(s0, ss, theta, u);
        let g = self.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(shape[0].0, shape[0].1), D2D1_FIGURE_BEGIN_FILLED);
        for q in &shape[1..] { s.AddLine(pt(q.0, q.1)); }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        dc.FillGeometry(&g, self.c(fill, 1.0), None);
        for w in shade.windows(2) { dc.DrawLine(pt(w[0].0, w[0].1), pt(w[1].0, w[1].1), self.c(0x2B3A55, 1.0), 7.5 * u, None); }
        for w in rim.windows(2) { dc.DrawLine(pt(w[0].0, w[0].1), pt(w[1].0, w[1].1), self.c(0xA9BCE4, 0.55), 2.4 * u, None); }
        dc.DrawGeometry(&g, self.c(line, 1.0), 2.8 * u, None);
        Ok(())
    }

    /// The tip of the flipper curled over what it holds.
    unsafe fn grip(&self, hand: (f32, f32), pu: (f32, f32), kp: f32, fill: u32, line: u32) {
        let dc = &self.dc;
        dc.FillEllipse(&el(hand.0, hand.1, 5.6 * kp, 5.2 * kp), self.c(line, 1.0));
        dc.FillEllipse(&el(hand.0, hand.1, 4.5 * kp, 4.1 * kp), self.c(fill, 1.0));
        let n = (-pu.1, pu.0);
        dc.DrawLine(pt(hand.0 - n.0 * 3.4 * kp, hand.1 - n.1 * 3.4 * kp), pt(hand.0 + n.0 * 3.4 * kp, hand.1 + n.1 * 3.4 * kp), self.c(line, 0.8), 0.9 * kp, None);
    }
}
