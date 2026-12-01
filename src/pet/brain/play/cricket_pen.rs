//! Where the cricket's marker is while it writes (round 5, Nader 2026-12-01): the hand does not follow the line of the doodle, it scribbles in small
//! loops around the area the stroke is being drawn in, and the cricket stands where that area is within reach of its own front leg.
use crate::pet::tools::{self, StrokeSpec};

/// How far ahead of its centre the cricket stands from the area it writes in, and how far to the side of its front leg (logical units): the hand
/// is out in front of the leg, level with the head, and the pen never has to cross the face.
pub const AHEAD: f32 = 46.0;
pub const ASIDE: f32 = 15.0;
/// How far from the prey the cricket stands to net it (units of its own size): the hoop of its fixed-length net, swung from the front hip (a test in
/// `draw/cricket.rs` holds this to the drawn net). The net never stretches, so the cricket walks to this distance instead.
pub const NET_STAND: f32 = 61.3;

/// `(tip, area)` for the stroke `now` (placed at `o`), `local_t` seconds into it and `t` seconds into the job: the area is where the stroke is being
/// made (the whole of a doodle, the edge of the wipe for words), the tip is the pen, wandering around the area in small loops.
pub fn hand(now: &StrokeSpec, o: (f32, f32), local_t: f32, t: f32, kp: f32) -> ((f32, f32), (f32, f32)) {
    let local_t = local_t.max(0.0);
    let q = if now.kind.is_text() {
        tools::tip_of(now, local_t)
    } else {
        // a doodle: the middle of the whole picture, so the pen stays over it and never traces its line
        let n = 6;
        let (mut sx, mut sy) = (0.0, 0.0);
        for i in 0..=n { let p = tools::tip_of(now, now.dur * i as f32 / n as f32); sx += p.0; sy += p.1; }
        (sx / (n + 1) as f32, sy / (n + 1) as f32)
    };
    let area = (o.0 + q.0, o.1 + q.1);
    let amp = (now.size * 0.12).clamp(5.0 * kp, 10.0 * kp);
    let w = (
        (t * 11.0).sin() * 0.9 + (t * 4.1 + 1.0).sin() * 0.4,
        (t * 9.3).cos() * 0.6 + (t * 5.3).sin() * 0.35,
    );
    ((area.0 + w.0 * amp, area.1 + w.1 * amp), area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::tools::{Ink, StrokeSpec};

    fn spec(kind: Ink, text: &str) -> StrokeSpec { StrokeSpec { kind, anchor: None, at: (300.0, 200.0), size: 60.0, color: 0, seed: 3, dur: 3.0, text: text.into(), delay: 0.0 } }

    /// The pen of a doodle stays within a small disc around one fixed point however far the picture has been drawn (it does not follow the line),
    /// while it does move (it scribbles).
    #[test]
    fn the_hand_scribbles_in_place_over_a_doodle() {
        let s = spec(Ink::Doodle, "");
        let mut area0 = None;
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for i in 0..90 {
            let t = i as f32 / 30.0;
            let (tip, area) = hand(&s, (0.0, 0.0), t, t, 1.0);
            assert_eq!(*area0.get_or_insert(area), area, "the area of a doodle stays put");
            assert!((tip.0 - area.0).hypot(tip.1 - area.1) < 14.0, "the pen strays {:?} from {:?}", tip, area);
            lo = (lo.0.min(tip.0), lo.1.min(tip.1)); hi = (hi.0.max(tip.0), hi.1.max(tip.1));
        }
        assert!(hi.0 - lo.0 > 6.0 && hi.1 - lo.1 > 3.0, "the pen scribbles: it moved over {:?}..{:?}", lo, hi);
    }

    /// Words: the area travels with the wipe, from one end of the line to the other.
    #[test]
    fn the_area_of_words_travels_along_the_line() {
        let s = spec(Ink::Words, "Business-Wrap writes");
        let (a, b) = (hand(&s, (0.0, 0.0), 0.0, 0.0, 1.0).1, hand(&s, (0.0, 0.0), 3.0, 3.0, 1.0).1);
        assert!((b.0 - a.0).abs() > 50.0, "the area moves along the words: {a:?} to {b:?}");
    }
}
