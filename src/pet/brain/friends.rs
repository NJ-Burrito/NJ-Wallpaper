//! Round 7 of the pet's mind: what the different animals do with each other, and two games of their own. The cricket plays for a friend (who
//! covers its ears, then bobs along), lands on the lizard's rock and leaves at one look; the frog plays ball with the penguin, who misses; the
//! penguin runs after the cursor and slides home; the cricket jumps at the taskbar's clock and is always late. A child of `brain`.
use super::*;
use crate::pet::colony::{Mail, Mate, Msg};

/// Seconds the listener keeps its ears covered before the tune gets to it.
pub const EARS_S: f32 = 2.4;
/// One wait-and-jump at the clock, and when in it the cricket leaves the ground and is back on it.
const TICK: (f32, f32, f32) = (1.6, 1.0, 1.42);

fn line(k: &str, n: &str, ar: bool) -> String {
    let (en, a) = match k {
        "song" => ("This one is for you, {n}!", "هذه لك يا {n}!"),
        "ears" => ("My ears!", "أذناي!"),
        "bob" => ("…it's catchy, actually", "…لحن جميل في الحقيقة"),
        "rock" => ("My rock.", "صخرتي."),
        "leave" => ("Leaving! Leaving!", "ذاهب! ذاهب!"),
        "ball" => ("Catch, {n}!", "التقطها يا {n}!"),
        "miss" => ("I meant to do that", "قصدت ذلك"),
        "goal" => ("Goal!", "هدف!"),
        "chase" => ("Come back, little arrow!", "عُد أيها السهم الصغير!"),
        _ => ("Now! …almost", "الآن! …كدت أصل"),
    };
    (if ar { a } else { en }).replace("{n}", n)
}

impl Pet {
    /// The name of the pet in slot `slot`: a friend may be another animal.
    pub(super) fn name_of(&self, slot: u8, w: &World) -> String {
        let kind = |s: u8| if s == self.slot { Some(self.species) } else { w.mates.iter().find(|m| m.slot == s).map(|m| m.species) };
        let sp = kind(slot).unwrap_or(self.species);
        // "Jr" and "Old" tell a family apart; the only one of its kind goes by its plain name
        let family = (0..colony::MAX as u8).filter(|&s| kind(s) == Some(sp)).count();
        colony::name(sp, if family == 1 { 0 } else { slot }, w.ar)
    }

    /// Something this animal does with that one, when such a pair is on the desktop (no pair: no die is rolled).
    pub(super) fn pair_goal(&mut self, w: &World) -> Option<Goal> {
        let near_home = |m: &Mate| m.home.is_some_and(|h| (h.0 - m.x).hypot(h.1 - m.y) < 500.0 * w.kp());
        let me = self.species;
        let acts: Vec<Goal> = w.mates.iter().filter(|m| m.awake && m.free && m.species != me).flat_map(|m| {
            let play = (me == Species::Cricket).then_some(Bond::Serenade);
            let perch = (me == Species::Cricket && m.species == Species::Lizard && w.over && near_home(m)).then_some(Bond::Perch);
            let ball = (me == Species::Frog && m.species == Species::Penguin && w.tools && w.floor.is_none()).then_some(Bond::Ball);
            [play, perch, ball].into_iter().flatten().map(|b| Goal::Social(m.slot, b))
        }).collect();
        if acts.is_empty() || self.roll() % 100 >= 45 { return None; }
        Some(acts[self.roll() as usize % acts.len()])
    }

    /// A game this animal plays alone: the weight of it in the pick, 0 when it cannot be played now.
    pub(super) fn own_game(&self, w: &World) -> (u32, Goal) {
        match self.species {
            Species::Penguin if w.hunt && w.floor.is_none() && w.cursor.is_some() && w.cursor_still_s < 2.0 => (16, Goal::Chase),
            Species::Cricket if w.floor.is_none() && w.bottom < w.h - 20.0 * w.k => (12, Goal::Clock),
            _ => (0, Goal::Wander),
        }
    }

    pub(super) fn spot_friends(&self, g: Goal, w: &World) -> (f32, f32) {
        let (kp, here) = (w.kp(), (self.x, self.y));
        if g == Goal::Clock { return (w.w - 70.0 * w.k, w.bottom - 48.0 * w.k); }
        let Goal::Social(s, b) = g else { return here };
        let Some(m) = w.mates.iter().find(|m| m.slot == s) else { return here };
        let side = if m.x >= self.x { -1.0 } else { 1.0 };
        match b {
            Bond::Serenade => (m.x + side * 105.0 * kp, m.y),
            Bond::Ball => (m.x + side * 170.0 * kp, m.y),
            Bond::Perch => m.home.unwrap_or(here),
            _ => here,
        }
    }

    pub(super) fn friends_dur(g: Goal) -> Option<f32> {
        Some(match g {
            Goal::Chase => 8.0, Goal::Clock => TICK.0 * 3.0 + 1.2,
            Goal::Social(_, b) => match b { Bond::Serenade => 7.0, Bond::Listen => 6.6, Bond::Perch => 6.0, Bond::Stare => 2.8, Bond::Ball => 4.6, Bond::Fumble => 2.4, _ => return None },
            _ => return None,
        })
    }

    /// A friend's note that starts an act at once, where the pet stands. True when it was one.
    pub(super) fn answer(&mut self, from: u8, mail: Mail, w: &World) -> bool {
        let b = match mail {
            Mail::Song => Bond::Listen, Mail::Perched => Bond::Stare, Mail::Pass => Bond::Fumble,
            Mail::Glare => { self.chat(line("leave", "", w.ar), 1.8, w); self.begin(Goal::Social(from, Bond::Away), w); return true; }
            _ => return false,
        };
        let goal = Goal::Social(from, b);
        self.set(Act::Do { goal, dur: Self::friends_dur(goal).unwrap_or(2.0) });
        true
    }

    fn tell(&mut self, to: u8, mail: Mail) { self.soc.tell(Msg { to, from: self.slot, mail }); }

    /// Whether the clock passed `at` in this frame (an act's own clock is `self.t`).
    fn at(&self, at: f32) -> bool { self.t >= at && self.t - self.fdt < at }

    /// One frame of an act with a friend.
    pub(super) fn act_pair(&mut self, s: u8, b: Bond, m: Mate, w: &World) {
        let (kp, t) = (w.kp(), self.t);
        let first = t <= self.fdt + 1.0 / 240.0;
        match b {
            Bond::Serenade => {
                self.turn(m.x, m.y);
                if first { let l = line("song", &self.name_of(s, w), w.ar); self.chat(l, 2.0, w); self.tell(s, Mail::Song); }
                self.chirp = 0.3;
                if t % 0.9 < self.fdt { let v = self.voice(); self.sfx.push(v); }
                self.squash = 0.05 * (t * 14.0).sin();
                if t > 5.0 { self.joy(0.2 * self.fdt); }
            }
            Bond::Listen => {
                self.turn(m.x, m.y);
                self.ears = t < EARS_S;
                if self.at(1.7) { self.chat(line("ears", "", w.ar), 1.0, w); } // once the cricket's own words are gone
                if self.at(EARS_S + 0.4) { self.chat(line("bob", "", w.ar), 2.6, w); self.joy(0.12); }
                // it gives in little by little: the bob grows with the tune
                let into = ((t - EARS_S) / 2.0).clamp(0.0, 1.0);
                self.lift = 9.0 * kp * into * (t * 7.0).sin().abs();
                self.squash = if self.ears { -0.08 + 0.02 * (t * 30.0).sin() } else { -0.08 * into * (t * 14.0).cos() };
            }
            Bond::Perch => if first { self.tell(s, Mail::Perched); self.joy(0.1); } else { self.squash = 0.03 * (t * 9.0).sin(); },
            Bond::Stare => {
                // slowly round to the guest, then one look is enough
                let to = (m.y - self.y).atan2(m.x - self.x);
                let off = (to - self.heading + PI).rem_euclid(TAU) - PI;
                self.heading += off * (1.0 - (-self.fdt * 3.5).exp());
                if self.at(1.3) { self.chat(line("rock", "", w.ar), 1.5, w); self.tell(s, Mail::Glare); }
                if t > 1.3 { self.squash = -0.06; }
            }
            Bond::Ball => {
                self.turn(m.x, m.y);
                let side = if m.x >= self.x { 1.0 } else { -1.0 };
                let (near, far) = (self.x + side * 46.0 * kp, m.x - side * 30.0 * kp);
                if first { let l = line("ball", &self.name_of(s, w), w.ar); self.chat(l, 1.8, w); }
                if self.at(0.8) { self.tell(s, Mail::Pass); self.kick(-5.0, -5.0); self.sfx.push(Sfx::Step); }
                let u = if t < 0.8 { 0.0 } else if t < 1.7 { ease_in_out((t - 0.8) / 0.9) } else { 1.0 - ease_in_out(((t - 1.9) / 0.9).clamp(0.0, 1.0)) };
                let x = near + (far - near) * u;
                self.toy = Some(play::Toy { kind: PropKind::Ball, x, y: self.y + 12.0 * kp, vx: 0.0, vy: 0.0, spin: (x - near) / (14.0 * kp) });
                self.squash = if t < 0.8 { -0.14 * (t / 0.8) } else { 0.14 * (1.0 - (t - 0.8) * 4.0).max(0.0) };
                if self.at(2.8) { self.chat(line("goal", "", w.ar), 1.6, w); self.joy(0.12); }
                if t > 2.8 { self.lift = 20.0 * kp * ((t - 2.8) * 6.0).sin().abs(); }
            }
            Bond::Fumble => {
                self.turn(m.x, m.y);
                let side = if m.x >= self.x { 1.0 } else { -1.0 };
                // it winds up, kicks air, and goes down on its belly past the ball
                self.squash = if t < 0.75 { -0.12 * (t / 0.75) } else { 0.0 };
                self.slide = self.species == Species::Penguin && (0.75..1.7).contains(&t);
                if (0.75..1.15).contains(&t) { self.x = (self.x - side * 60.0 * kp * self.fdt).clamp(0.0, w.w); }
                if self.at(0.75) { self.sfx.push(Sfx::Step); }
                if self.at(1.75) { self.settle = 0.0; self.chat(line("miss", "", w.ar), 2.0, w); }
            }
            _ => {}
        }
    }

    /// The penguin runs after the cursor, faster and faster; when the cursor stops, leaves or its breath is gone it overshoots and slides home.
    pub(super) fn chase_frame(&mut self, w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        if self.t <= dt + 1.0 / 240.0 { self.chat(line("chase", "", w.ar), 2.0, w); self.run = (0.0, 0.0); }
        if !self.slide {
            if let (Some((cx, cy)), true) = (w.cursor, self.t < 5.0) {
                let (dx, dy) = (cx - self.x, cy + 30.0 * w.k - self.y);
                let d = dx.hypot(dy).max(1.0);
                if d > 24.0 * kp {
                    let v = (90.0 + 70.0 * self.t).min(380.0) * kp;
                    self.run = (dx / d * v, dy / d * v);
                    self.heading = dy.atan2(dx);
                    self.moving = true;
                    self.cycle += v / kp * dt * TAU / 42.0;
                } else { self.run = (self.run.0 * 0.9, self.run.1 * 0.9); }
            } else {
                self.slide = true;
                self.sfx.push(Sfx::Step);
                let v = self.run.0.hypot(self.run.1);
                if v < 160.0 * kp { let h = self.heading; self.run = (h.cos() * 160.0 * kp, h.sin() * 160.0 * kp); }
            }
        } else { let f = (-dt * 1.6).exp(); self.run = (self.run.0 * f, self.run.1 * f); }
        (self.x, self.y) = clamp((self.x + self.run.0 * dt, self.y + self.run.1 * dt), w.w, w.h, kp, self.species);
        if self.slide && self.run.0.hypot(self.run.1) < 50.0 * kp {
            if w.over && w.nest.is_some() { self.begin(Goal::Home, w); self.slide = true; } else { self.set(Act::Rest(2.0)); }
        }
    }

    /// The cricket under the clock: it watches, gathers, jumps, and comes down flat a moment late. Three times.
    pub(super) fn clock_frame(&mut self, w: &World) {
        self.turn(self.x + 20.0 * w.k, w.h);
        let (n, u) = ((self.t / TICK.0) as u32, self.t % TICK.0);
        self.lift = 0.0;
        if n >= 3 { self.squash = 0.0; if self.at(TICK.0 * 3.0) { self.chat(line("clock", "", w.ar), 2.0, w); } return; }
        if u < TICK.1 { self.squash = -0.2 * (u / TICK.1) + 0.02 * (u * 40.0).sin(); }
        else if u < TICK.2 { let a = (u - TICK.1) / (TICK.2 - TICK.1); self.lift = 34.0 * w.kp() * 4.0 * a * (1.0 - a); self.squash = 0.18 * (1.0 - a); }
        else { self.squash = -0.42 * (1.0 - (u - TICK.2) / (TICK.0 - TICK.2)); }
        if self.at(n as f32 * TICK.0 + TICK.1) { self.sfx.push(Sfx::Jump); }
        if self.at(n as f32 * TICK.0 + TICK.2) { self.sfx.push(Sfx::Land); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: f32 = 1.25;

    /// Two friends (`a` in slot 0, `b` in slot 1) from the moment `a` starts `g`: what each one did, frame by frame.
    fn meet(a: Species, b: Species, bond: Bond, secs: f32) -> (Vec<Pet>, Vec<[Pose; 2]>) {
        let mut pets: Vec<Pet> = [(a, 600.0), (b, 900.0)].iter().enumerate().map(|(i, &(sp, x))| {
            let mut p = Pet::new(77 + i as u32, 1920.0, 1200.0);
            p.species = sp; p.slot = i as u8; p.place(x, 600.0); p.leave_nest_alone(); p.set(Act::Rest(60.0)); p
        }).collect();
        let homes = [Some((400.0, 900.0)), Some((1000.0, 640.0))];
        let mut seen = Vec::new();
        for n in 0..(secs * 60.0) as usize {
            let mut all = snapshot(&pets);
            for (m, h) in all.iter_mut().zip(homes) { m.home = h; }
            for i in 0..2 {
                let mates: Vec<Mate> = all.iter().filter(|m| m.slot != i as u8).copied().collect();
                let w = World { over: true, tools: true, mates: &mates, nest: homes[i], ..World::plain(1920.0, 1200.0, K, 14, &[]) };
                if n == 0 && i == 0 { pets[0].begin(Goal::Social(1, bond), &w); }
                pets[i].step(1.0 / 60.0, &w);
            }
            route(&mut pets);
            let at = |i: usize, p: &Pet| { let w = World { over: true, nest: homes[i], ..World::plain(1920.0, 1200.0, K, 14, &[]) }; p.pose(&w) };
            seen.push([at(0, &pets[0]), at(1, &pets[1])]);
        }
        (pets, seen)
    }

    /// The cricket plays; the frog covers its ears first and only then bobs.
    #[test]
    fn the_frog_covers_its_ears_then_bobs_along() {
        let (_, seen) = meet(Species::Cricket, Species::Frog, Bond::Serenade, 12.0);
        let first_ears = seen.iter().position(|f| f[1].anim == Anim::Ears).expect("the frog covers its ears");
        let last_ears = seen.iter().rposition(|f| f[1].anim == Anim::Ears).unwrap();
        assert!(seen[first_ears][0].anim == Anim::Chirp, "while the cricket plays");
        assert!(((last_ears - first_ears) as f32 / 60.0 - EARS_S).abs() < 0.1);
        let bob = seen[last_ears + 1..].iter().map(|f| f[1].lift).fold(0.0, f32::max);
        // one speaks after the other: their bubbles hang side by side and would cover each other
        assert!(seen[..last_ears].iter().filter(|f| f[0].bubble.is_some() && f[1].bubble.is_some()).count() <= 20, "they talk over each other");
        assert!(seen.iter().any(|f| f[1].bubble.as_deref() == Some(&line("ears", "", false))));
        // (a small joy: a big one would put its stock line over this one)
        assert!(seen.iter().any(|f| f[1].bubble.as_deref() == Some(&line("bob", "", false))), "it says what it thinks of the tune");
        assert!(bob > 6.0 * K && seen[..last_ears].iter().all(|f| f[1].lift < 1.0), "it bobs after, not before: {bob}");
    }

    /// The cricket sits down on the lizard's rock; the lizard looks at it; the cricket goes and the lizard has not moved.
    #[test]
    fn one_look_clears_the_rock() {
        let (_, seen) = meet(Species::Cricket, Species::Lizard, Bond::Perch, 14.0);
        let rock = (1000.0, 640.0);
        let d = |p: &Pose| (p.x - rock.0).hypot(p.y - rock.1);
        let on = seen.iter().position(|f| d(&f[0]) < 12.0 * K).expect("it lands on the rock");
        assert!(d(&seen.last().unwrap()[0]) > 100.0 * K, "and leaves it");
        let look = seen[on..].iter().position(|f| f[1].bubble.is_some()).expect("the lizard speaks once it has looked");
        let q = &seen[on + look];
        let to = (q[0].y - q[1].y).atan2(q[0].x - q[1].x);
        assert!(((to - q[1].heading + PI).rem_euclid(TAU) - PI).abs() < 0.35, "it faces its guest");
        assert!((seen[on][1].x - q[1].x).abs() < 1.0);
    }

    /// The ball goes to the penguin and comes back; the penguin goes down on its belly, the frog jumps for joy after that.
    #[test]
    fn the_penguin_misses_the_ball() {
        let (_, seen) = meet(Species::Frog, Species::Penguin, Bond::Ball, 12.0);
        let ball: Vec<(usize, f32)> = seen.iter().enumerate().filter_map(|(i, f)| f[0].prop.map(|b| (i, b.x))).collect();
        let (from, to) = (ball[0].1, ball.iter().map(|b| b.1).fold(f32::MIN, f32::max));
        assert!(to - from > 60.0 * K && (ball.last().unwrap().1 - from).abs() < 6.0 * K, "there and back: {from} {to} {:?}", ball.last());
        let down = seen.iter().position(|f| f[1].anim == Anim::Slide).expect("the penguin slips");
        let joy = seen.iter().position(|f| f[0].prop.is_some() && f[0].lift > 8.0 * K).expect("the frog jumps");
        assert!(joy > down);
        for (i, k) in [(0, "goal"), (1, "miss")] { assert!(seen.iter().any(|f| f[i].bubble.as_deref() == Some(&line(k, "", false))), "nobody hears \"{k}\""); }
    }

    /// The penguin follows a moving cursor ever faster, slides on when it is gone, and ends at its igloo.
    #[test]
    fn the_penguin_slides_home_from_the_chase() {
        let mut p = Pet::new(5, 1920.0, 1200.0);
        p.species = Species::Penguin; p.place(300.0, 600.0); p.leave_nest_alone();
        let base = World { over: true, tools: true, nest: Some((1500.0, 800.0)), ..World::plain(1920.0, 1200.0, K, 14, &[]) };
        p.set(Act::Do { goal: Goal::Chase, dur: 8.0 });
        let (mut slid, mut speeds, mut home) = (false, Vec::new(), false);
        for n in 0..60 * 20 {
            let t = n as f32 / 60.0;
            let w = World { cursor: (t < 3.0).then_some((500.0 + 420.0 * t, 600.0)), ..base };
            let x = p.x;
            p.step(1.0 / 60.0, &w);
            if t < 3.0 { speeds.push((p.x - x) * 60.0); }
            slid |= p.pose(&w).anim == Anim::Slide;
            home |= (p.x - 1500.0).abs() < 40.0 * K && (p.y - 800.0).abs() < 60.0 * K;
            if home { break; }
        }
        assert!(speeds[150] > speeds[30] * 1.4, "it speeds up: {} then {}", speeds[30], speeds[150]);
        assert!(slid && home, "slid {slid}, home {home} (at {}, {})", p.x, p.y);
    }

    /// Three jumps under the clock, each landing flat, and a word about it at the end.
    #[test]
    fn the_cricket_is_always_late_for_the_clock() {
        let mut p = Pet::new(5, 1920.0, 1200.0);
        p.species = Species::Cricket;
        let w = World { over: true, bottom: 1140.0, ..World::plain(1920.0, 1200.0, K, 14, &[]) };
        let to = p.spot(Goal::Clock, &w);
        assert!(to.0 > 1920.0 - 130.0 * K && to.1 < 1140.0, "beside the clock, on the desktop: {to:?}");
        (p.x, p.y) = to;
        p.arrive(Goal::Clock, &w);
        let (mut lands, mut up, mut jumps, mut said) = (0, false, 0, false);
        for _ in 0..(5.8 * 60.0) as usize {
            p.step(1.0 / 60.0, &w);
            let q = p.pose(&w);
            if q.lift > 2.0 && !up { jumps += 1; }
            if up && q.lift <= 2.0 { lands += 1; }
            up = q.lift > 2.0;
            said |= q.bubble.is_some();
        }
        assert_eq!((jumps, lands, said), (3, 3, true));
    }

    /// Same animals only: none of this starts and no die is rolled for it.
    #[test]
    fn a_family_of_one_kind_keeps_its_old_ways() {
        let mut p = Pet::new(9, 1920.0, 1200.0);
        let mates = [Mate { slot: 1, species: Species::Frog, x: 0.0, y: 0.0, awake: true, free: true, feel: Feel::Content, hunger: 0.0, home: None }];
        let w = World { over: true, tools: true, mates: &mates, ..World::plain(1920.0, 1200.0, K, 14, &[]) };
        let dice = p.rng;
        assert_eq!((p.pair_goal(&w), p.rng), (None, dice));
        // a family is told apart by name, a friend of another kind is not
        assert_eq!(p.name_of(1, &w), colony::name(Species::Frog, 1, false));
        let mates = [Mate { species: Species::Penguin, ..mates[0] }];
        let w = World { mates: &mates, ..w };
        assert_eq!((p.name_of(1, &w), p.name_of(0, &w)), (colony::name(Species::Penguin, 0, false), colony::name(Species::Frog, 0, false)));
    }

    /// A film of three scenes from the real minds and the real painter, 960 x 540 at 30 fps, as raw BGRA to the file named by NJW_FILM
    /// (tools/pets3d/film.sh turns it into a video). It checks nothing: run it by hand, with -- --ignored.
    #[test]
    #[ignore = "writes a film to look at"]
    fn film_of_the_friends() {
        use crate::pet::draw::{NestDraw, Scene};
        let (w, h, k) = (960.0f32, 540.0f32, 1.0f32);
        let folder = Item { name: "Holiday".into(), kind: Kind::Folder, l: 60.0, t: 60.0, r: 155.0, b: 180.0 };
        let items = [folder];
        use Species::*;
        // who, where, whose home, the first one's act, seconds
        type Cast = ([(Species, (f32, f32), (f32, f32)); 2], Goal, f32);
        let scenes: [Cast; 6] = [
            ([(Frog, (560.0, 380.0), (700.0, 380.0)), (Cricket, (840.0, 170.0), (830.0, 170.0))], Goal::Verb(0), 9.0),
            ([(Cricket, (300.0, 300.0), (150.0, 380.0)), (Frog, (640.0, 300.0), (800.0, 380.0))], Goal::Social(1, Bond::Serenade), 8.0),
            ([(Cricket, (300.0, 250.0), (150.0, 400.0)), (Lizard, (600.0, 200.0), (660.0, 370.0))], Goal::Social(1, Bond::Perch), 7.5),
            ([(Frog, (360.0, 330.0), (150.0, 400.0)), (Penguin, (600.0, 330.0), (810.0, 380.0))], Goal::Social(1, Bond::Ball), 7.0),
            ([(Penguin, (200.0, 300.0), (760.0, 390.0)), (Lizard, (180.0, 120.0), (190.0, 430.0))], Goal::Chase, 9.0),
            ([(Cricket, (640.0, 330.0), (200.0, 380.0)), (Frog, (420.0, 200.0), (480.0, 220.0))], Goal::Clock, 9.0),
        ];
        for (n, (cast, goal, secs)) in scenes.into_iter().enumerate() {
            let mut pets: Vec<Pet> = cast.iter().enumerate().map(|(i, &(sp, at, _))| {
                let mut p = Pet::new(31 + (n * 7 + i) as u32, w, h);
                p.species = sp; p.slot = i as u8; p.place(at.0, at.1); p.leave_nest_alone(); p.set(Act::Rest(60.0)); p
            }).collect();
            let homes = [Some(cast[0].2), Some(cast[1].2)];
            let kinds = [cast[0].0, cast[1].0];
            let mut tools = crate::pet::tools::Tools { clock: 18.6, ..Default::default() };
            let mut shots: Vec<(Vec<Pose>, f32)> = Vec::new();
            for f in 0..(secs * 60.0) as usize {
                let t = f as f32 / 60.0;
                let mut all = snapshot(&pets);
                for (m, h) in all.iter_mut().zip(homes) { m.home = h; }
                for i in 0..2 {
                    let mates: Vec<Mate> = all.iter().filter(|m| m.slot != i as u8).copied().collect();
                    let cursor = (goal == Goal::Chase && t < 3.6).then_some((300.0 + 130.0 * t, 300.0 - 90.0 * (t * 1.5).sin()));
                    let world = World { over: true, tools: true, mates: &mates, nest: homes[i], bottom: 500.0, cursor, ..World::plain(w, h, k, 14, &items) };
                    if f == 24 && i == 0 { if goal == Goal::Chase { pets[0].set(Act::Do { goal, dur: 8.0 }); } else { pets[0].begin(goal, &world); } }
                    pets[i].step(1.0 / 60.0, &world);
                    if f % 2 == 0 { if i == 0 { shots.push((Vec::new(), tools.clock)); } shots.last_mut().unwrap().0.push(pets[i].pose(&world)); }
                }
                route(&mut pets);
                tools.clock += 1.0 / 60.0;
            }
            let shots = std::cell::RefCell::new(shots);
            crate::pet_checks::film(&mut |painter, frame| {
                painter.keep(&kinds);
                for (poses, clock) in shots.borrow_mut().iter_mut() {
                    poses.sort_by(|a, b| a.y.total_cmp(&b.y));
                    tools.clock = *clock;
                    let nest = |i: usize| NestDraw { species: kinds[i], x: cast[i].2.0, y: cast[i].2.1, moving: false };
                    frame(&Scene { poses, nest: Some(nest(0)), colony: &[(1, nest(1))], tools: &tools, items: &items });
                }
            }, n == 0, (960, 540), k);
        }
    }
}
