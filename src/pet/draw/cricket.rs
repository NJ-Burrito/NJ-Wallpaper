//! The cricket's own drawing (round 5, Nader 2026-12-01): which sprite row it shows (the three chirp frames, the curled-up sleep, the writing pose),
//! the marker held in its own front leg, and where its mood marks float. Everything here is for the cricket alone; the other animals never call it.
use super::*;

/// Sprite rows added in round 5 (the order is `LAYOUT.cricket.rows` in `pets.html`): the other two chirp frames, asleep, writing (no front legs painted).
pub(super) const CHIRP_B: u32 = 8;
pub(super) const CHIRP_C: u32 = 9;
pub(super) const SLEEP: u32 = 10;
pub(super) const INK: u32 = 11;

/// The sprite row of a pose.
pub(super) fn row(p: &Pose) -> u32 {
    let alt = |rate: f32| ((p.t * rate) as u32) % 2 == 0;
    let step4 = || ((p.cycle.rem_euclid(2.0 * PI) / FRAC_PI_2) as usize) % 4;
    // writing: both front legs are drawn live, one of them around the marker, so the sprite has none
    if matches!(p.gear, Some(Gear::Marker { .. })) && !matches!(p.anim, Anim::Held | Anim::Launch | Anim::Air) { return INK; }
    match p.anim {
        Anim::Walk => [1, 0, 2, 0][step4()],
        Anim::Crouch | Anim::Land => 3, Anim::Launch | Anim::Air => 4,
        Anim::Held => if alt(10.0) { 1 } else { 2 },
        Anim::Eat(_) => if alt(5.0) { 5 } else { 7 },
        // the wings part and close again, a quarter of a second to a round, so the song looks like a shiver of the wings
        Anim::Chirp => [CHIRP_B, 6, CHIRP_C, 6][((p.t * 20.0) as usize) % 4],
        _ if p.zz => SLEEP,
        _ => 0,
    }
}

/// Mood marks: where they float and how big they are, as (x, y, unit). They sit just above the top of the body, over its head, and are
/// half as big again as before (they used to hang 52 units above the animal, far from a body that is only 30 to 60 units long).
pub(super) fn marks_frame(p: &Pose, k: f32) -> (f32, f32, f32) {
    let kp = k * p.scale;
    let (sn, cs) = p.heading.sin_cos();
    let head = (p.x + cs * 24.0 * kp, p.y - p.lift + sn * 24.0 * kp);
    let top = p.y - p.lift - (28.0 * sn.abs() + 18.0 * cs.abs()) * kp;
    (head.0 + 4.0 * kp, top.min(head.1 - 9.0 * kp) - 4.0 * kp, kp * 1.5)
}

/// The front hips in art units (head up, the body's centre at (100, 100)): the painted ones, `CHIP.f` in `pets.html` less the sheet's shift of 5.
const HIP: [(f32, f32); 2] = [(80.0, 61.0), (120.0, 61.0)];
/// A front leg's two segments in art units, and its resting angles (degrees, 180 = straight out to the left, 270 = forward).
const SEG: (f32, f32) = (19.0, 17.0);
const REST: (f32, f32) = (198.0, 200.0);
/// The leg that holds the pen reaches further than the painted one (a third longer): a pen held out in front is out of the painted leg's reach.
const REACH: (f32, f32) = (27.0, 23.0);
const LEG: u32 = 0x84AD3A;
const EDGE: u32 = 0x22330D;

impl Painter {
    /// The marker in the cricket's own front leg: the leg grows from its painted hip, bends at the knee and its foot holds the pen; the other
    /// front leg stands at rest, as painted. The sprite of this pose has no front legs, so none is drawn twice. The pen leans out and back, and
    /// the foot is held to the leg's length (it never stretches: far pens are held further up the barrel).
    pub(super) unsafe fn cricket_marker(&self, p: &Pose, tip: (f32, f32), color: u32, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let lay = layout(p, k);
        let (kp, u) = (lay.kp, lay.u);
        let at = |a: (f32, f32)| { let b = apply(rot(lay.ang), ((a.0 - 100.0) * u, (a.1 - 100.0) * u)); let s = apply(lay.m, b); (lay.at.0 + s.0, lay.at.1 + s.1) };
        let (sn, cs) = p.heading.sin_cos();
        let left = (sn, -cs); // the cricket's left, on the screen
        // the leg on the pen's side holds it
        let is_left = (tip.0 - p.x) * left.0 + (tip.1 - p.y) * left.1 >= 0.0;
        let (hip, other) = (HIP[if is_left { 0 } else { 1 }], HIP[if is_left { 1 } else { 0 }]);
        let out = if is_left { left } else { (-left.0, -left.1) }; // away from the body, on the hand's side
        let hip_s = at(hip);
        let (l1, l2) = (REACH.0 * u, REACH.1 * u);
        let norm = |v: (f32, f32)| { let d = v.0.hypot(v.1).max(1e-3); (v.0 / d, v.1 / d) };
        // the pen leans back towards the body and out to the side; the foot grips it a little behind the nib
        let back = norm({ let t = norm((hip_s.0 - tip.0, hip_s.1 - tip.1)); (t.0 + out.0 * 0.45, t.1 + out.1 * 0.45) });
        let mut hand = (tip.0 + back.0 * 11.0 * kp, tip.1 + back.1 * 11.0 * kp);
        let reach = (l1 + l2) * 0.97;
        let hv = (hand.0 - hip_s.0, hand.1 - hip_s.1);
        let d = hv.0.hypot(hv.1);
        if d > reach { hand = (hip_s.0 + hv.0 / d * reach, hip_s.1 + hv.1 / d * reach); }
        // the knee: two rigid segments from hip to hand, bent away from the body
        let hv = (hand.0 - hip_s.0, hand.1 - hip_s.1);
        let d = hv.0.hypot(hv.1).clamp(0.4 * (l1 + l2), l1 + l2);
        let dir = norm(hv);
        let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
        let h = (l1 * l1 - a * a).max(0.0).sqrt();
        let perp = (-dir.1, dir.0);
        let sg = if perp.0 * out.0 + perp.1 * out.1 >= 0.0 { 1.0 } else { -1.0 };
        let knee = (hip_s.0 + dir.0 * a + perp.0 * sg * h, hip_s.1 + dir.1 * a + perp.1 * sg * h);
        // the other front leg at rest (the painted pose): hip, knee, foot
        let rad = |d: f32| d * PI / 180.0;
        let mir = if is_left { -1.0 } else { 1.0 }; // the resting leg is on the other side: mirrored when it is the right one
        let o1 = (other.0 + mir * (SEG.0 * rad(REST.0).cos()), other.1 + SEG.0 * rad(REST.0).sin());
        let o2 = (o1.0 + mir * (SEG.1 * rad(REST.1).cos()), o1.1 + SEG.1 * rad(REST.1).sin());
        let rest = [at(other), at(o1), at(o2)];
        let tube = |pts: &[(f32, f32)]| {
            for (w, c) in [(11.8 * u, EDGE), (5.8 * u, LEG)] {
                for s in pts.windows(2) { dc.DrawLine(pt(s[0].0, s[0].1), pt(s[1].0, s[1].1), self.c(c, 1.0), w, None); }
                for q in pts { dc.FillEllipse(&el(q.0, q.1, w / 2.0, w / 2.0), self.c(c, 1.0)); }
            }
        };
        tube(&rest);
        tube(&[hip_s, knee, hand]);
        // the pen: barrel, the cap in the ink's colour, the nib; the foot's claws close over it
        let axis = norm((tip.0 - hand.0, tip.1 - hand.1));
        let end = (hand.0 - axis.0 * 10.0 * kp, hand.1 - axis.1 * 10.0 * kp);
        let cap = (tip.0 - axis.0 * 8.0 * kp, tip.1 - axis.1 * 8.0 * kp);
        dc.DrawLine(pt(end.0, end.1), pt(tip.0, tip.1), self.c(0x30343C, 1.0), 4.4 * kp, None);
        dc.DrawLine(pt(cap.0, cap.1), pt(tip.0, tip.1), self.c(color, 1.0), 4.6 * kp, None);
        dc.FillEllipse(&el(tip.0, tip.1, 2.0 * kp, 2.0 * kp), self.c(color, 1.0));
        let n = (-axis.1, axis.0);
        dc.FillEllipse(&el(hand.0, hand.1, 3.0 * kp, 2.7 * kp), self.c(EDGE, 1.0));
        dc.FillEllipse(&el(hand.0, hand.1, 2.2 * kp, 2.0 * kp), self.c(LEG, 1.0));
        for s in [-1.0f32, 1.0] {
            dc.DrawLine(pt(hand.0 + n.0 * s * 3.4 * kp - axis.0 * kp, hand.1 + n.1 * s * 3.4 * kp - axis.1 * kp), pt(hand.0 - n.0 * s * 0.6 * kp + axis.0 * 1.6 * kp, hand.1 - n.1 * s * 0.6 * kp + axis.1 * 1.6 * kp), self.c(EDGE, 1.0), 1.3 * kp, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose() -> Pose { Pose { heading: -FRAC_PI_2, ..Pose::at_rest(Species::Cricket) } }

    /// Chirping runs through three different wing frames (the song is a shiver of the wings), asleep and writing have their own rows, and no
    /// row is past the end of the sheet.
    #[test]
    fn the_new_rows_are_chosen_and_exist() {
        let rows = art(Species::Cricket).rows;
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..40 { let p = Pose { anim: Anim::Chirp, t: i as f32 * 0.01, ..pose() }; seen.insert(row(&p)); }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![6, CHIRP_B, CHIRP_C], "the chirp plays all three frames");
        assert_eq!(row(&Pose { zz: true, ..pose() }), SLEEP);
        assert_eq!(row(&Pose { anim: Anim::Walk, zz: true, ..pose() }), 0 + [1, 0, 2, 0][((pose().cycle.rem_euclid(2.0 * PI) / FRAC_PI_2) as usize) % 4], "walking is never the sleeping pose");
        assert_eq!(row(&Pose { gear: Some(Gear::Marker { tip: (0.0, -50.0), color: 0 }), ..pose() }), INK);
        assert_ne!(row(&Pose { gear: Some(Gear::Marker { tip: (0.0, -50.0), color: 0 }), anim: Anim::Held, ..pose() }), INK, "picked up, it drops the pen's leg");
        assert!([CHIRP_B, CHIRP_C, SLEEP, INK].iter().all(|&r| r < rows));
    }

    /// The marks float over the head, close to the body and bigger than before: they used to hang `top` = 52 units above the pose point at 1x.
    #[test]
    fn marks_sit_close_over_the_head_and_are_bigger() {
        for heading in [-FRAC_PI_2, 0.0, 1.0, PI, 2.2] {
            let p = Pose { heading, x: 500.0, y: 400.0, ..Pose::at_rest(Species::Cricket) };
            let (_, y, u) = marks_frame(&p, 1.0);
            assert!(u > 1.4, "{heading}: the marks are 1.5 times as big (unit {u})");
            let old = 400.0 - Species::Cricket.body().top;
            assert!(y > old + 10.0 && y < 400.0, "{heading}: the marks float at {y}, they used to be at {old}");
        }
    }
}
