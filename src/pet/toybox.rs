//! The toys Nader summons onto the desktop and plays with: a ball, a leaf, a snowball. Pure data and rules (the mouse, the painter and
//! the brain only call into it): a toy rolls with friction, can be picked up and thrown, is deleted by a right-click or by leaving the
//! screen, and the pet bats it around. Everything is a picture on the overlay (pretend-only): no file, icon or registry is touched.
use super::brain::PropKind;
use std::f32::consts::TAU;

/// One toy on the desktop. Positions are overlay pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToyBody { pub id: u32, pub kind: PropKind, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub spin: f32, /** in Nader's hand */ pub held: bool }

/// How many toys may be on the desktop at once.
pub const MAX_TOYS: usize = 6;
/// The ground's friction: the speed falls by this fraction each second (a bat of 320 px/s rolls about 200 px).
pub const FRICTION: f32 = 1.6;
/// Under this speed (px/s) a toy lies still.
pub const REST_SPEED: f32 = 6.0;
/// The fastest a throw goes (px/s).
pub const MAX_THROW: f32 = 1600.0;

/// What the three buttons (tray, settings) summon, and the code of "remove all" (the low four bits of the config's toy command).
pub const KINDS: [PropKind; 3] = [PropKind::Ball, PropKind::Leaf, PropKind::Snowball];
pub const CLEAR: u32 = 15;

/// A toy command from the config's `pet.toy` number: the counter in the high bits, what to do in the low four. None when `new` is not a
/// later press than `old` (the same press seen twice, or none yet).
pub fn command(old: u32, new: u32) -> Option<Cmd> {
    if new >> 4 == old >> 4 { return None; }
    match new & 15 { CLEAR => Some(Cmd::Clear), n @ 1..=3 => Some(Cmd::Summon(KINDS[n as usize - 1])), _ => None }
}
/// The next command number after `cur` for button `code` (1 ball, 2 leaf, 3 snowball, 15 remove all).
pub fn press(cur: u32, code: u32) -> u32 { ((cur >> 4).wrapping_add(1) & 0x0FFF_FFFF) << 4 | (code & 15) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd { Summon(PropKind), Clear }

/// The pick-up radius around a toy's centre (its art is 11 units).
pub fn grab_radius(k: f32) -> f32 { 24.0 * k }

/// Drop a new toy near the middle of the screen with a small toss. False when there are too many already.
pub fn summon(toys: &mut Vec<ToyBody>, next_id: &mut u32, kind: PropKind, w: f32, h: f32, k: f32, seed: u32) -> bool {
    if toys.len() >= MAX_TOYS { return false; }
    let mut s = seed | 1;
    let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s % 10_000) as f32 / 10_000.0 };
    let (a, v) = (r() * TAU, (90.0 + r() * 80.0) * k);
    *next_id += 1;
    toys.push(ToyBody { id: *next_id, kind, x: w * (0.4 + 0.2 * r()), y: h * (0.35 + 0.2 * r()), vx: a.cos() * v, vy: a.sin() * v * 0.7, spin: 0.0, held: false });
    true
}

/// A toy is moving when it is held or not yet at rest (the overlay repaints around it).
pub fn moving(t: &ToyBody) -> bool { t.held || t.vx.hypot(t.vy) > 0.0 }

/// One step of every toy: rolling with friction. A toy outside the screen (rolled or thrown out, or dragged out) is deleted; the ids are returned.
pub fn step(toys: &mut Vec<ToyBody>, dt: f32, w: f32, h: f32) -> Vec<u32> {
    for t in toys.iter_mut() {
        if t.held { continue; }
        t.x += t.vx * dt; t.y += t.vy * dt;
        let f = (1.0 - FRICTION * dt).max(0.0);
        t.vx *= f; t.vy *= f;
        t.spin += t.vx.hypot(t.vy) * dt * 0.03;
        if t.vx.hypot(t.vy) < REST_SPEED { t.vx = 0.0; t.vy = 0.0; }
    }
    // (a toy in Nader's hand is gone once the cursor is at the very edge: on one monitor the cursor stops there and can never go past it)
    let edge = |t: &ToyBody| t.held && (t.x <= 1.0 || t.x >= w - 1.0 || t.y <= 1.0 || t.y >= h - 1.0);
    let gone: Vec<u32> = toys.iter().filter(|t| !(0.0..=w).contains(&t.x) || !(0.0..=h).contains(&t.y) || edge(t)).map(|t| t.id).collect();
    toys.retain(|t| !gone.contains(&t.id));
    gone
}

/// The topmost (last drawn) toy under `p`.
pub fn hit(toys: &[ToyBody], p: (f32, f32), k: f32) -> Option<usize> {
    (0..toys.len()).rev().find(|&i| (toys[i].x - p.0).hypot(toys[i].y - p.1) <= grab_radius(k))
}

/// Pick the toy up: it stops, and `hand` is where the cursor is.
pub fn grab(t: &mut ToyBody) { t.held = true; t.vx = 0.0; t.vy = 0.0; }

/// Carry a held toy to the cursor; returns the hand's velocity so the throw keeps it (a smoothed estimate over the last frames).
pub fn carry(t: &mut ToyBody, hand: (f32, f32), dt: f32, v: (f32, f32)) -> (f32, f32) {
    let (nvx, nvy) = ((hand.0 - t.x) / dt.max(1.0 / 240.0), (hand.1 - t.y) / dt.max(1.0 / 240.0));
    t.x = hand.0; t.y = hand.1;
    t.spin += 0.05;
    (v.0 * 0.6 + nvx * 0.4, v.1 * 0.6 + nvy * 0.4)
}

/// Let go: the toy flies off with the hand's velocity (capped), or lies where it was dropped.
pub fn release(t: &mut ToyBody, v: (f32, f32)) {
    t.held = false;
    let s = v.0.hypot(v.1);
    let c = if s > MAX_THROW { MAX_THROW / s } else { 1.0 };
    (t.vx, t.vy) = if s < 40.0 { (0.0, 0.0) } else { (v.0 * c, v.1 * c) };
}

/// Nader's hand on the toys: which one he holds, where his hand is and how fast it moves.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hand { pub grab: Option<u32>, pub v: (f32, f32), pub at: (f32, f32) }

impl Hand {
    /// One frame of the mouse. `cursor` is the cursor while the desktop is in front, `real` the cursor wherever it is (it can be off this screen),
    /// `down` the main button, `pressed` its press this frame and `pressed2` the press of the other button. A press on a toy picks it up and
    /// carrying it follows the hand; letting go throws it with the hand's speed; the other button deletes the toy under the cursor. True while
    /// the mouse is busy with a toy (so the pet under it must not also get the press).
    pub fn mouse(&mut self, toys: &mut Vec<ToyBody>, k: f32, cursor: Option<(f32, f32)>, real: Option<(f32, f32)>, down: bool, pressed: bool, pressed2: bool, dt: f32) -> bool {
        if let (true, Some(b)) = (pressed2, cursor) {
            if let Some(i) = hit(toys, b, k) { let id = toys.remove(i).id; if self.grab == Some(id) { self.grab = None; } }
        }
        match self.grab.and_then(|id| toys.iter().position(|t| t.id == id)) {
            None => {
                self.grab = None;
                if let (true, Some(b)) = (pressed, cursor) {
                    if let Some(i) = hit(toys, b, k) { grab(&mut toys[i]); self.grab = Some(toys[i].id); self.v = (0.0, 0.0); self.at = b; return true; }
                }
                false
            }
            Some(i) => if down {
                self.at = cursor.or(real).unwrap_or(self.at);
                self.v = carry(&mut toys[i], self.at, dt, self.v);
                true
            } else {
                release(&mut toys[i], self.v);
                self.grab = None;
                false
            },
        }
    }

    /// Put down whatever is held where it is (the pets paused, the mouse switched off).
    pub fn let_go(&mut self, toys: &mut [ToyBody]) { for t in toys { t.held = false; t.vx = 0.0; t.vy = 0.0; } self.grab = None; }
}

/// The pet's bat: it sends the toy away from itself with a bit of sideways noise, but never to where it would roll off the screen
/// (the toy stops about `speed / FRICTION` px away; a direction that would end near an edge is turned towards the middle).
pub fn bat_velocity(pet: (f32, f32), toy: (f32, f32), w: f32, h: f32, k: f32, noise: f32, speed: f32) -> (f32, f32) {
    let mut a = (toy.1 - pet.1).atan2(toy.0 - pet.0) + noise;
    let reach = speed / FRICTION + 30.0 * k;
    let end = |a: f32| (toy.0 + a.cos() * reach, toy.1 + a.sin() * reach);
    let inside = |p: (f32, f32)| p.0 > 20.0 * k && p.0 < w - 20.0 * k && p.1 > 20.0 * k && p.1 < h - 20.0 * k;
    if !inside(end(a)) {
        // towards the middle of the screen, then off a little to whichever side the pet gave
        a = (h * 0.5 - toy.1).atan2(w * 0.5 - toy.0) + noise * 0.3;
    }
    (a.cos() * speed, a.sin() * speed * 0.7)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(id: u32, x: f32, y: f32) -> ToyBody { ToyBody { id, kind: PropKind::Ball, x, y, vx: 0.0, vy: 0.0, spin: 0.0, held: false } }

    /// A toy that leaves the screen is deleted (rolled, thrown or dragged out); one that stays on it is kept.
    #[test]
    fn a_toy_that_leaves_the_screen_is_deleted() {
        let mut toys = vec![ball(1, 1900.0, 600.0), ball(2, 900.0, 600.0), ball(3, 500.0, 1190.0)];
        toys[0].vx = 400.0;
        let mut gone = vec![];
        for _ in 0..120 { gone.extend(step(&mut toys, 1.0 / 60.0, 1920.0, 1200.0)); }
        assert_eq!(gone, vec![1], "the one rolling out is deleted exactly once");
        assert_eq!(toys.iter().map(|t| t.id).collect::<Vec<_>>(), vec![2, 3]);
        // dragged out while held: deleted at once
        toys[0].held = true; toys[0].x = -5.0;
        assert_eq!(step(&mut toys, 1.0 / 60.0, 1920.0, 1200.0), vec![2]);
        // every edge counts
        for (x, y) in [(-1.0, 5.0), (1921.0, 5.0), (5.0, -1.0), (5.0, 1201.0)] {
            let mut t = vec![ball(9, x, y)];
            assert_eq!(step(&mut t, 0.016, 1920.0, 1200.0), vec![9], "({x}, {y})");
        }
    }

    #[test]
    fn friction_stops_a_toy_and_a_throw_is_capped() {
        let mut toys = vec![ToyBody { vx: 320.0, ..ball(1, 200.0, 600.0) }];
        for _ in 0..600 { step(&mut toys, 1.0 / 60.0, 1920.0, 1200.0); }
        let t = toys[0];
        assert!(!moving(&t) && (t.x - 200.0 - 320.0 / FRICTION).abs() < 25.0, "it rolled about speed / friction and lies still: {t:?}");
        let mut t = ball(1, 0.0, 0.0);
        grab(&mut t);
        release(&mut t, (9000.0, 0.0));
        assert_eq!((t.vx, t.vy, t.held), (MAX_THROW, 0.0, false));
        grab(&mut t);
        release(&mut t, (10.0, 5.0));
        assert_eq!((t.vx, t.vy), (0.0, 0.0), "a gentle drop lies where it is");
    }

    /// Summon adds one toy (up to the cap), delete is by id, the topmost toy is the one hit, and a held toy follows the hand and carries its speed.
    #[test]
    fn summon_hit_carry_and_cap() {
        let (mut toys, mut id) = (vec![], 0);
        for n in 0..MAX_TOYS + 3 {
            let ok = summon(&mut toys, &mut id, KINDS[n % 3], 1920.0, 1200.0, 1.25, n as u32 + 1);
            assert_eq!(ok, n < MAX_TOYS, "toy {n}");
        }
        assert_eq!(toys.len(), MAX_TOYS);
        assert!(toys.iter().all(|t| t.x > 0.0 && t.x < 1920.0 && t.y > 0.0 && t.y < 1200.0), "a new toy is on the screen");
        assert_eq!(toys.iter().map(|t| t.id).collect::<std::collections::BTreeSet<_>>().len(), MAX_TOYS, "ids are unique");
        let mut two = vec![ball(1, 100.0, 100.0), ball(2, 110.0, 100.0)];
        assert_eq!(hit(&two, (105.0, 100.0), 1.25), Some(1), "the one drawn last is on top");
        assert_eq!(hit(&two, (400.0, 400.0), 1.25), None);
        grab(&mut two[0]);
        let mut v = (0.0, 0.0);
        for n in 1..=20 { v = carry(&mut two[0], (100.0 + n as f32 * 10.0, 100.0), 1.0 / 60.0, v); }
        assert_eq!(two[0].x, 300.0);
        assert!(v.0 > 400.0 && v.1.abs() < 1.0, "the hand moves 600 px/s: the estimate is near it, {v:?}");
        release(&mut two[0], v);
        assert!(two[0].vx > 400.0 && !two[0].held);
    }

    /// The mouse: a press on a toy picks it up, carrying follows the hand, letting go throws it, the other button deletes it, a toy carried or thrown
    /// off the screen is deleted, and a press beside a toy is left to the pet under it.
    #[test]
    fn the_mouse_picks_up_throws_and_deletes_toys() {
        let (w, h, k, dt) = (1920.0, 1200.0, 1.25, 1.0 / 60.0);
        let mut toys = vec![ball(1, 500.0, 500.0), ball(2, 900.0, 500.0)];
        let mut hand = Hand::default();
        // a press beside any toy: not the toy's
        assert!(!hand.mouse(&mut toys, k, Some((700.0, 700.0)), Some((700.0, 700.0)), true, true, false, dt) && hand.grab.is_none());
        // a press on one picks it up; the hand then carries it; while it is held the pet does not get the press
        assert!(hand.mouse(&mut toys, k, Some((505.0, 500.0)), Some((505.0, 500.0)), true, true, false, dt) && hand.grab == Some(1) && toys[0].held);
        for n in 1..=30 {
            let c = (505.0 + n as f32 * 10.0, 500.0);
            assert!(hand.mouse(&mut toys, k, Some(c), Some(c), true, false, false, dt));
            step(&mut toys, dt, w, h);
        }
        assert_eq!((toys[0].x, toys[0].held), (805.0, true), "it follows the hand");
        // let go while moving at 600 px/s: it flies on with that speed and rolls to a stop on the screen
        assert!(!hand.mouse(&mut toys, k, Some((805.0, 500.0)), Some((805.0, 500.0)), false, false, false, dt));
        assert!(!toys[0].held && toys[0].vx > 400.0 && hand.grab.is_none(), "thrown: {:?}", toys[0]);
        for _ in 0..600 { step(&mut toys, dt, w, h); }
        assert!(toys.len() == 2 && toys[0].x > 805.0 && !moving(&toys[0]), "rolled and stopped");
        // a right-click deletes the toy under the cursor and only that one
        let (x2, y2) = (toys[1].x, toys[1].y);
        hand.mouse(&mut toys, k, Some((x2 + 3.0, y2)), Some((x2, y2)), false, false, true, dt);
        assert_eq!(toys.iter().map(|t| t.id).collect::<Vec<_>>(), vec![1]);
        // a right-click on empty desktop deletes nothing
        hand.mouse(&mut toys, k, Some((10.0, 10.0)), Some((10.0, 10.0)), false, false, true, dt);
        assert_eq!(toys.len(), 1);
        // dragged off the screen: on one monitor the cursor stops at the edge pixel (it never goes past it), and a toy carried to the edge is deleted at once
        let (x1, y1) = (toys[0].x, toys[0].y);
        assert!(hand.mouse(&mut toys, k, Some((x1, y1)), Some((x1, y1)), true, true, false, dt));
        for n in 1..=40 { let c = ((x1 + n as f32 * 50.0).min(w - 1.0), y1); hand.mouse(&mut toys, k, Some(c), Some(c), true, false, false, dt); if !step(&mut toys, dt, w, h).is_empty() { break; } }
        assert!(toys.is_empty(), "carried to the edge of the screen: deleted");
        // a toy held still near (not at) the edge stays; the real cursor off the screen (another monitor) deletes it too
        let mut toys = vec![ball(5, 1900.0, 600.0)];
        hand.mouse(&mut toys, k, Some((1900.0, 600.0)), Some((1900.0, 600.0)), true, true, false, dt);
        assert!(step(&mut toys, dt, w, h).is_empty(), "20 px from the edge is still the screen");
        hand.mouse(&mut toys, k, None, Some((-40.0, 600.0)), true, false, false, dt);
        assert_eq!(step(&mut toys, dt, w, h), vec![5]);
        // deleting the toy that is held lets go of the hand; a hand that lets go keeps nothing
        let mut toys = vec![ball(7, 300.0, 300.0)];
        hand.mouse(&mut toys, k, Some((300.0, 300.0)), Some((300.0, 300.0)), true, true, false, dt);
        assert_eq!(hand.grab, Some(7));
        hand.mouse(&mut toys, k, Some((300.0, 300.0)), Some((300.0, 300.0)), true, false, true, dt);
        assert!(toys.is_empty() && hand.grab.is_none());
        let mut toys = vec![ball(8, 300.0, 300.0)];
        hand.mouse(&mut toys, k, Some((300.0, 300.0)), Some((300.0, 300.0)), true, true, false, dt);
        hand.let_go(&mut toys);
        assert!(!toys[0].held && hand.grab.is_none());
    }

    /// The command number: a press is later than the last one, the same one is not replayed, the low bits say what to do.
    #[test]
    fn the_command_number_survives_the_config_file() {
        let mut cur = 0;
        let mut seen = vec![];
        for code in [1, 3, 15, 2] {
            let next = press(cur, code);
            seen.push(command(cur, next));
            assert_eq!(command(next, next), None, "the same press is never replayed");
            cur = next;
        }
        assert_eq!(seen, vec![Some(Cmd::Summon(PropKind::Ball)), Some(Cmd::Summon(PropKind::Snowball)), Some(Cmd::Clear), Some(Cmd::Summon(PropKind::Leaf))]);
        assert_eq!(command(0, 0), None, "a config with no press does nothing at start");
        assert_eq!(command(press(0, 1), press(press(0, 1), 1)), Some(Cmd::Summon(PropKind::Ball)), "the same button twice is two toys");
        assert_eq!(command(0, press(0, 7)), None, "an unknown code is ignored");
        assert_eq!(command(0xFFFF_FFF0, press(0xFFFF_FFF0, 1)), Some(Cmd::Summon(PropKind::Ball)), "the counter wraps without sticking");
    }

    /// The pet's bat never sends a toy off the screen: every toy position, every direction, every speed it uses.
    #[test]
    fn the_pets_bat_keeps_the_toy_on_the_screen() {
        let (w, h, k) = (1920.0, 1200.0, 1.25);
        let mut s = 99u32;
        let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s % 10_000) as f32 / 10_000.0 };
        for _ in 0..4000 {
            let toy = (30.0 + r() * (w - 60.0), 30.0 + r() * (h - 60.0));
            let pet = (toy.0 + (r() - 0.5) * 100.0, toy.1 + (r() - 0.5) * 100.0);
            let (noise, speed) = ((r() - 0.5) * 1.6, (260.0 + r() * 120.0) * k);
            let (vx, vy) = bat_velocity(pet, toy, w, h, k, noise, speed);
            let mut toys = vec![ToyBody { vx, vy, ..ball(1, toy.0, toy.1) }];
            for _ in 0..900 { step(&mut toys, 1.0 / 60.0, w, h); }
            assert_eq!(toys.len(), 1, "a bat at {toy:?} from {pet:?} rolled the toy off the screen");
        }
    }
}
