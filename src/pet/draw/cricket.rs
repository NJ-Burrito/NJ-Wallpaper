//! The cricket's own drawing (round 5, Nader 2026-12-01): which sprite row it shows (the three chirp frames, the curled-up sleep, the writing pose),
//! the marker held in its own front leg, and where its mood marks float. Everything here is for the cricket alone; the other animals never call it.
use super::*;

/// Sprite rows added in round 5 (the order is `LAYOUT.cricket.rows` in `pets.html`): the other two chirp frames, asleep, writing (no front legs painted).
pub(super) const CHIRP_B: u32 = 8;
pub(super) const CHIRP_C: u32 = 9;
pub(super) const SLEEP: u32 = 10;
pub(super) const INK: u32 = 11;
/// Round 7, the 3D sheet: the in-between steps of the walk, and the two ends of a leap. The order is `SHEET` in tools/pets3d/cricket.py.
pub(super) const TRIP_AB: u32 = 12;
pub(super) const TRIP_BA: u32 = 13;
pub(super) const LAUNCH: u32 = 14;
pub(super) const LAND: u32 = 15;

/// The row of the leap at `Pose::hop`: gathering, stretching off the ground, flying, touching down, gathering again and back to rest.
fn hop_row(hop: f32) -> u32 {
    const LEAP: [(f32, u32); 6] = [(0.35, 0), (1.0, 3), (1.28, LAUNCH), (1.72, 4), (2.5, LAND), (3.0, 3)];
    LEAP.iter().find(|e| hop < e.0).map_or(0, |e| e.1)
}

/// The sprite row of a pose.
pub(super) fn row(p: &Pose) -> u32 {
    let alt = |rate: f32| ((p.t * rate) as u32) % 2 == 0;
    let step4 = || ((p.cycle.rem_euclid(2.0 * PI) / FRAC_PI_2) as usize) % 4;
    // writing: both front legs are drawn live, one of them around the marker, so the sprite has none
    if matches!(p.gear, Some(Gear::Marker { .. } | Gear::Net { .. })) && !matches!(p.anim, Anim::Held | Anim::Launch | Anim::Air) { return INK; }
    if p.hop >= 0.0 && !p.zz && p.anim != Anim::Held { return hop_row(p.hop); }
    match p.anim {
        Anim::Walk => [1, TRIP_AB, 2, TRIP_BA][step4()],
        Anim::Crouch => 3, Anim::Launch => LAUNCH, Anim::Air => 4, Anim::Land => LAND,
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

/// The front hips in art units (head up, the body's centre at (100, 100)): where the painted ones come out from under the head (tools/pets3d/cricket.py).
const HIP: [(f32, f32); 2] = [(60.0, 70.0), (140.0, 70.0)];
/// A front leg's two segments in art units, and its resting angles (degrees, 180 = straight out to the left, 270 = forward).
const SEG: (f32, f32) = (20.0, 19.0);
const REST: (f32, f32) = (216.0, 239.0);
/// The leg that holds the pen reaches further than the painted one (a third longer): a pen held out in front is out of the painted leg's reach.
const REACH: (f32, f32) = (32.0, 27.0);
/// The live leg wears the painted one's colours: leaf green with a lit side, an amber knee, a pale round foot, the dark painted edge.
const LEG: u32 = 0x5CB026;
const LEG_MID: u32 = 0x7DBE38;
const LEG_LIT: u32 = 0xA2CC4A;
const JOINT: u32 = 0xD8901C;
const FOOT: u32 = 0xEBCB60;
const EDGE: u32 = 0x1D3A08;

type P = (f32, f32);
fn norm(v: P) -> P { let d = v.0.hypot(v.1).max(1e-3); (v.0 / d, v.1 / d) }

/// A front leg as drawn: two rigid segments from the hip, and the leg at rest on the other side. Every length is fixed (`REACH` in art units),
/// whatever the hand is asked to reach: the hand is held between 0.4 and 0.97 of the leg's length from the hip, so the leg never stretches.
pub(super) struct Rig { pub u: f32, pub hip: P, pub knee: P, pub hand: P, rest: [P; 3] }

/// Which front leg is nearer the screen point `at` (the cricket's left one when level with it).
fn is_left(p: &Pose, at: P) -> bool { let (sn, cs) = p.heading.sin_cos(); (at.0 - p.x) * sn - (at.1 - p.y) * cs >= 0.0 }

/// The leg on side `left`, its hand as near `want(hip, out)` (`out` = away from the body) as the leg can reach, bent at the knee away from the body.
fn rig(p: &Pose, k: f32, left: bool, want: impl FnOnce(P, P) -> P) -> Rig {
    let lay = layout(p, k);
    let u = lay.u;
    let at = |a: P| { let b = apply(rot(lay.ang), ((a.0 - 100.0) * u, (a.1 - 100.0) * u)); let s = apply(lay.m, b); (lay.at.0 + s.0, lay.at.1 + s.1) };
    let (sn, cs) = p.heading.sin_cos();
    let l_out = (sn, -cs); // the cricket's left, on the screen
    let out = if left { l_out } else { (-l_out.0, -l_out.1) };
    let (hip_a, other) = (HIP[if left { 0 } else { 1 }], HIP[if left { 1 } else { 0 }]);
    let hip = at(hip_a);
    let (l1, l2) = (REACH.0 * u, REACH.1 * u);
    let w = want(hip, out);
    let hv = (w.0 - hip.0, w.1 - hip.1);
    let d = hv.0.hypot(hv.1).clamp(0.4 * (l1 + l2), 0.97 * (l1 + l2));
    let dir = if hv.0.hypot(hv.1) > 1e-3 { norm(hv) } else { out };
    let hand = (hip.0 + dir.0 * d, hip.1 + dir.1 * d);
    // the knee: two rigid segments from hip to hand, bent away from the body
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let perp = (-dir.1, dir.0);
    let sg = if perp.0 * out.0 + perp.1 * out.1 >= 0.0 { 1.0 } else { -1.0 };
    let knee = (hip.0 + dir.0 * a + perp.0 * sg * h, hip.1 + dir.1 * a + perp.1 * sg * h);
    // the other front leg at rest (the painted pose): hip, knee, foot; mirrored when it is the right one
    let rad = |d: f32| d * PI / 180.0;
    let mir = if left { -1.0 } else { 1.0 };
    let o1 = (other.0 + mir * (SEG.0 * rad(REST.0).cos()), other.1 + SEG.0 * rad(REST.0).sin());
    let o2 = (o1.0 + mir * (SEG.1 * rad(REST.1).cos()), o1.1 + SEG.1 * rad(REST.1).sin());
    Rig { u, hip, knee, hand, rest: [at(other), at(o1), at(o2)] }
}

/// From the foot's grip to the nib, and to the barrel's end (units of the pet's own size, `kp`): the pen is always their sum long.
pub(super) const PEN_NIB: f32 = 11.0;
pub(super) const PEN_END: f32 = 10.0;

/// The pen as drawn: the leg, the nib, the cap in the ink's colour, the barrel's end. When the wanted tip is beyond the leg's reach, the leg and the
/// pen are drawn together where the leg can reach (the body walks up to it), never lengthened.
pub(super) struct Marker { pub rig: Rig, pub tip: P, pub end: P, pub cap: P, pub axis: P }

pub(super) fn marker(p: &Pose, tip: P, k: f32) -> Marker {
    let kp = k * p.scale;
    let (mut back, mut want) = ((0.0, 0.0), (0.0, 0.0));
    // the pen leans back towards the body and out to the side; the foot grips it a little behind the nib
    let rig = rig(p, k, is_left(p, tip), |hip, out| {
        back = norm({ let t = norm((hip.0 - tip.0, hip.1 - tip.1)); (t.0 + out.0 * 0.45, t.1 + out.1 * 0.45) });
        want = (tip.0 + back.0 * PEN_NIB * kp, tip.1 + back.1 * PEN_NIB * kp);
        want
    });
    // out of reach: the whole pen is carried by what the hand could not follow
    let tip = (tip.0 + rig.hand.0 - want.0, tip.1 + rig.hand.1 - want.1);
    let end = (rig.hand.0 + back.0 * PEN_END * kp, rig.hand.1 + back.1 * PEN_END * kp);
    let cap = (tip.0 + back.0 * 8.0 * kp, tip.1 + back.1 * 8.0 * kp);
    Marker { rig, tip, end, cap, axis: (-back.0, -back.1) }
}

/// The hand's distance from the hip as a fraction of the leg's full length, and the pole from the hand to the hoop's centre (art units).
pub(super) const NET_ARM: f32 = 0.88;
pub(super) const NET_POLE: f32 = 72.0;
/// How far the net swings to each side of the prey (radians), and the hoop's radii (units of the pet's size).
pub(super) const NET_SWEEP: f32 = 0.6;
pub(super) const HOOP: (f32, f32) = (24.0, 17.0);

/// The net as drawn (Nader 2026-12-01: it used to stretch to the fly): the leg on the prey's side swings it from the hip, the hand `NET_ARM` of the
/// leg's length out, the hoop's centre a fixed `NET_POLE` beyond the hand. All lengths are fixed; the body walks to where the hoop meets the prey.
pub(super) struct Net { pub rig: Rig, pub centre: P, pub dir: P }

pub(super) fn net(p: &Pose, at: P, swing: f32, k: f32) -> Net {
    let u = art(p.species).size * k * p.scale / UNITS;
    let th = (swing.clamp(0.0, 1.0) - 0.5) * 2.0 * NET_SWEEP;
    let mut dir = (1.0, 0.0);
    let rig = rig(p, k, is_left(p, at), |hip, _| {
        let d0 = norm((at.0 - hip.0, at.1 - hip.1));
        dir = (d0.0 * th.cos() - d0.1 * th.sin(), d0.0 * th.sin() + d0.1 * th.cos());
        let r = NET_ARM * (REACH.0 + REACH.1) * u;
        (hip.0 + dir.0 * r, hip.1 + dir.1 * r)
    });
    Net { centre: (rig.hand.0 + dir.0 * NET_POLE * u, rig.hand.1 + dir.1 * NET_POLE * u), dir, rig }
}

impl Painter {
    unsafe fn leg_tubes(&self, r: &Rig) {
        let (dc, u) = (&self.dc, r.u);
        let ball = |q: P, r: f32, c: u32| dc.FillEllipse(&el(q.0, q.1, r * u, r * u), self.c(c, 1.0));
        for pts in [&r.rest[..], &[r.hip, r.knee, r.hand][..]] {
            // two thick segments, thinner towards the foot; the dark edge first, then the colour, then the light on its upper left
            let seg = [(pts[0], pts[1], 15.0f32), (pts[1], pts[2], 12.0)];
            for (grow, c, lit) in [(2.6f32, EDGE, false), (0.0, LEG, false), (-5.0, LEG_MID, true), (-9.0, LEG_LIT, true)] {
                let off = if lit { -2.6 * u } else { 0.0 };
                for &(a, b, w) in &seg {
                    dc.DrawLine(pt(a.0 + off, a.1 + off), pt(b.0 + off, b.1 + off), self.c(c, 1.0), (w + grow) * u, None);
                    for q in [a, b] { ball((q.0 + off, q.1 + off), (w + grow) / 2.0, c); }
                }
            }
            ball(pts[1], 9.4, EDGE); ball(pts[1], 8.4, JOINT); ball((pts[1].0 - 2.4 * u, pts[1].1 - 2.4 * u), 2.6, FOOT);
            ball(pts[2], 11.2, EDGE); ball(pts[2], 10.0, FOOT); ball((pts[2].0 - 3.0 * u, pts[2].1 - 3.0 * u), 3.2, 0xFFF0B8);
        }
    }

    /// The marker in the cricket's own front leg: the leg grows from its painted hip, bends at the knee and its foot holds the pen; the other
    /// front leg stands at rest, as painted. The sprite of this pose has no front legs, so none is drawn twice. The leg and the pen keep one
    /// length (see `marker`).
    pub(super) unsafe fn cricket_marker(&self, p: &Pose, tip: (f32, f32), color: u32, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let kp = k * p.scale;
        let m = marker(p, tip, k);
        let tip = m.tip;
        self.leg_tubes(&m.rig);
        // the pen: barrel, the cap in the ink's colour, the nib; the foot's claws close over it
        dc.DrawLine(pt(m.end.0, m.end.1), pt(tip.0, tip.1), self.c(0x30343C, 1.0), 4.4 * kp, None);
        dc.DrawLine(pt(m.cap.0, m.cap.1), pt(tip.0, tip.1), self.c(color, 1.0), 4.6 * kp, None);
        dc.FillEllipse(&el(tip.0, tip.1, 2.0 * kp, 2.0 * kp), self.c(color, 1.0));
        self.claws(m.rig.hand, m.axis, kp);
    }

    /// The fly net in the cricket's own front leg: the leg and a pole of fixed length, the hoop at its end (see `net`).
    pub(super) unsafe fn cricket_net(&self, p: &Pose, at: (f32, f32), swing: f32, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let kp = k * p.scale;
        let n = net(p, at, swing, k);
        let (hand, (hx, hy)) = (n.rig.hand, n.centre);
        self.leg_tubes(&n.rig);
        dc.DrawLine(pt(hand.0, hand.1), pt(hx, hy), self.c(0x7A5A32, 1.0), 3.2 * kp, None); // the pole
        let (rx, ry) = (HOOP.0 * kp, HOOP.1 * kp);
        dc.FillEllipse(&el(hx, hy, rx, ry), self.c(0xFFFFFF, 0.22));
        for i in -2..=2 { let o = i as f32 * 0.4; dc.DrawLine(pt(hx + o * rx, hy - ry * (1.0 - o * o).max(0.0).sqrt()), pt(hx + o * rx, hy + ry * (1.0 - o * o).max(0.0).sqrt()), self.c(0xFFFFFF, 0.5), 0.9 * kp, None); }
        for i in -1..=1 { let o = i as f32 * 0.5; dc.DrawLine(pt(hx - rx * (1.0 - o * o).sqrt(), hy + o * ry), pt(hx + rx * (1.0 - o * o).sqrt(), hy + o * ry), self.c(0xFFFFFF, 0.5), 0.9 * kp, None); }
        dc.DrawEllipse(&el(hx, hy, rx, ry), self.c(0x7A5A32, 1.0), 2.6 * kp, None);
        self.claws(hand, n.dir, kp);
    }

    /// The foot over what it holds: a pad, and the claws closing across it.
    unsafe fn claws(&self, hand: P, axis: P, kp: f32) {
        let dc = &self.dc;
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
        assert_eq!(row(&Pose { anim: Anim::Walk, zz: true, ..pose() }), [1, TRIP_AB, 2, TRIP_BA][((pose().cycle.rem_euclid(2.0 * PI) / FRAC_PI_2) as usize) % 4], "walking is never the sleeping pose");
        let step = |i: usize| row(&Pose { anim: Anim::Walk, cycle: i as f32 * FRAC_PI_2 + 0.1, ..pose() });
        assert_eq!([step(0), step(1), step(2), step(3)], [1, TRIP_AB, 2, TRIP_BA], "a step goes through its in-between frames");
        // a leap: gather, launch, air, land, gather, rest, in that order
        let mut leap: Vec<u32> = (0..300).map(|i| row(&Pose { hop: i as f32 * 0.01, ..pose() })).collect();
        leap.dedup();
        assert_eq!(leap, vec![0, 3, LAUNCH, 4, LAND, 3]);
        assert_eq!(row(&Pose { gear: Some(Gear::Marker { tip: (0.0, -50.0), color: 0 }), ..pose() }), INK);
        assert_ne!(row(&Pose { gear: Some(Gear::Marker { tip: (0.0, -50.0), color: 0 }), anim: Anim::Held, ..pose() }), INK, "picked up, it drops the pen's leg");
        assert!([CHIRP_B, CHIRP_C, SLEEP, INK, TRIP_AB, TRIP_BA, LAUNCH, LAND].iter().all(|&r| r < rows));
    }

    fn dist(a: P, b: P) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }

    /// Nader 2026-12-01: the pen, and the net, kept growing when what they reached for was far. Across headings, scales and every distance of the tip
    /// from the body (well past the leg's reach), the drawn leg segments, the pen (nib to barrel's end) and the net's pole keep exactly one length.
    #[test]
    fn the_leg_the_pen_and_the_net_never_change_length() {
        let (k, mut worst) = (1.25f32, 0.0f32);
        for scale in [1.0f32, 1.4] {
            for h in 0..16 {
                let heading = h as f32 * PI / 8.0;
                let p = Pose { x: 600.0, y: 500.0, heading, scale, ..Pose::at_rest(Species::Cricket) };
                let kp = k * scale;
                let u = layout(&p, k).u;
                for d in (0..=300).step_by(10) {
                    for side in [-1.0f32, -0.4, 0.0, 0.4, 1.0] {
                        let a = heading + side;
                        let target = (p.x + a.cos() * d as f32, p.y + a.sin() * d as f32);
                        let m = marker(&p, target, k);
                        let err = [dist(m.rig.hip, m.rig.knee) - REACH.0 * u, dist(m.rig.knee, m.rig.hand) - REACH.1 * u, dist(m.tip, m.end) - (PEN_NIB + PEN_END) * kp];
                        // and the pen reaches the wanted tip whenever the leg can
                        worst = err.iter().fold(worst, |w, e| w.max(e.abs()));
                        for swing in [0.0f32, 0.3, 0.5, 1.0] {
                            let n = net(&p, target, swing, k);
                            let err = [dist(n.rig.hip, n.rig.knee) - REACH.0 * u, dist(n.rig.knee, n.rig.hand) - REACH.1 * u, dist(n.rig.hand, n.centre) - NET_POLE * u, dist(n.rig.hip, n.rig.hand) - NET_ARM * (REACH.0 + REACH.1) * u];
                            worst = err.iter().fold(worst, |w, e| w.max(e.abs()));
                        }
                    }
                }
            }
        }
        assert!(worst < 0.02, "a leg, pen or net pole changed length by {worst} px");
    }

    /// The pen's nib is exactly on the wanted tip when the tip is within the leg's reach (so the writing is where the ink is).
    #[test]
    fn the_nib_is_on_the_tip_when_in_reach() {
        let k = 1.25;
        let p = Pose { x: 600.0, y: 500.0, heading: -FRAC_PI_2, ..Pose::at_rest(Species::Cricket) };
        let tip = (600.0 - 15.0 * k, 500.0 - 46.0 * k);
        let m = marker(&p, tip, k);
        assert!(dist(m.tip, tip) < 0.01, "the nib sits {} px off the tip as the brain stands the cricket", dist(m.tip, tip));
    }

    /// The brain's `NET_STAND` is where the fixed net's hoop meets the prey: stood that far from it (facing it), the swing's middle is on the prey.
    #[test]
    fn the_hoop_meets_the_prey_at_the_brains_stand() {
        let k = 1.25;
        let p = Pose { x: 600.0, y: 500.0, heading: 0.0, ..Pose::at_rest(Species::Cricket) };
        let prey = (600.0 + crate::pet::brain::CRICKET_NET_STAND * k, 500.0);
        let n = net(&p, prey, 0.5, k);
        assert!(dist(n.centre, prey) < 2.0 * k, "the hoop is {} px from the prey", dist(n.centre, prey));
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
