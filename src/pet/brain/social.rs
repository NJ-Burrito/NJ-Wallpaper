//! Round 5 of the pet's mind: its life with the other pets of the colony. A child of `brain` so it shares the pet's private state. The
//! rules and the personality table live in `colony` (the same for every animal); this file turns them into goals, lines and notes
//! left for the other pet. A lone pet never gets here: with no mates nothing below rolls a die or changes a thing.
use super::*;
use crate::pet::colony::{Mail, Mate, Move, Msg, Say, MAX};
use crate::pet::scrawl::Topic;

/// A pet's social memory: the cooldown to its next move of its own, the seconds since it last met each slot, the notes waiting for it
/// (age, from, what) and the notes it has left for the others.
pub(super) struct Social { cool: f32, met: [f32; MAX], inbox: Vec<(f32, u8, Mail)>, out: Vec<Msg>,
    /// How many times it has walked up again because its mate moved off before it could say hello.
    chase: u8 }

impl Social {
    pub(super) fn new() -> Social { Social { cool: 8.0, met: [colony::GREET_EVERY; MAX], inbox: Vec::new(), out: Vec::new(), chase: 0 } }
    pub(super) fn tell(&mut self, m: Msg) { self.out.push(m); }
}

impl Species {
    /// The two friends that join this animal: pairs that have something to do with each other.
    pub fn friends(self) -> [Species; 2] {
        use Species::*;
        match self { Frog => [Cricket, Penguin], Cricket => [Frog, Lizard], Lizard => [Cricket, Frog], Penguin => [Frog, Cricket] }
    }
    /// The heading an animal lies at in its home (None: the way it already faces). The frog, lizard and cricket sprites are seen from above and
    /// turn with the heading; at their homes they lie across the picture, the head to the right, so the sleeper lies along its bed.
    pub fn home_heading(self) -> Option<f32> {
        match self { Species::Frog => Some(0.0), Species::Lizard => Some(0.0), Species::Cricket => Some(0.0), Species::Penguin => None }
    }
}

/// What each pet shows the others, for one frame (the slice a pet gets in its `World` leaves out itself).
pub fn snapshot(pets: &[Pet]) -> Vec<Mate> {
    pets.iter().map(|p| Mate { slot: p.slot, species: p.species, home: None, x: p.x, y: p.y, awake: !matches!(p.act, Act::Sleep), free: !matches!(p.act, Act::Held | Act::Fall),
        feel: p.feel(), hunger: p.hunger }).collect()
}

/// Carry the notes the pets left this frame to the pets they are for.
pub fn route(pets: &mut [Pet]) {
    let mail: Vec<Msg> = pets.iter_mut().flat_map(|p| std::mem::take(&mut p.soc.out)).collect();
    for m in mail {
        if let Some(p) = pets.iter_mut().find(|p| p.slot == m.to) { p.soc.inbox.push((0.0, m.from, m.mail)); }
    }
}

/// A hello is said from within this many logical units (a bit over a body's length and a half).
const GREET_RANGE: f32 = 130.0;

impl Pet {
    fn mate(&self, w: &World, slot: u8) -> Option<Mate> { w.mates.iter().find(|m| m.slot == slot).copied() }

    /// A mood a click (or the like) would give, as this personality feels it: a cheerful pet feels the good more, a grumpy one less.
    pub(super) fn gain(&self, to: f32) -> f32 {
        if self.slot == 0 || to <= self.v { return to; }
        (self.v + (to - self.v) * colony::persona(self.slot).joy).clamp(-1.0, 1.0)
    }

    /// A happy mate nearby cheers up a pet that is down (never past content); an angry one sours a pet that is fine (never past annoyed).
    pub(super) fn catch_mood(&mut self, dt: f32, w: &World) {
        let (p, near) = (colony::persona(self.slot), 300.0 * w.kp());
        for m in w.mates.iter().filter(|m| m.awake && (m.x - self.x).hypot(m.y - self.y) < near) {
            match m.feel {
                Feel::Happy if self.v < 0.0 => self.v = (self.v + 0.02 * dt * (0.5 + p.warmth)).min(0.0),
                Feel::Angry if self.v > -0.3 => self.v = (self.v - 0.012 * dt * (1.0 - p.warmth)).max(-0.3),
                _ => {}
            }
        }
    }

    /// A meal was dropped by this pet: a generous one that is not hungry hands it to a hungrier mate instead of eating it. True when it did.
    pub(super) fn hand_on_meal(&mut self, at: (f32, f32), w: &World) -> bool {
        if w.mates.is_empty() { return false; }
        let share = colony::persona(self.slot).share;
        let hunger = self.hunger;
        if share <= 0.0 || hunger > 0.6 { return false; }
        let Some(m) = colony::nearest(w.mates, (self.x, self.y), |m| m.awake && m.free && m.hunger >= hunger + 0.25) else { return false };
        if self.rand(0.0, 1.0) >= share { return false; }
        self.soc.out.push(Msg { to: m.slot, from: self.slot, mail: Mail::Gift(at) });
        let s = colony::say(Say::Gift, self.slot, &self.name_of(m.slot, w), w.ar);
        self.chat(s, 2.4, w);
        self.joy(0.2);
        true
    }

    /// Per frame with mates (or notes waiting): the timers, and the notes. A hello is answered by any pet that is up (it hops if it is resting);
    /// a shoo is obeyed by a pet that is resting; a gift of food is taken at once; a note that cannot be answered yet waits a few seconds.
    pub(super) fn colony_frame(&mut self, dt: f32, m: Mood, w: &World) {
        let s = &mut self.soc;
        s.cool = (s.cool - dt).max(0.0);
        for t in &mut s.met { *t += dt; }
        for e in &mut s.inbox { e.0 += dt; }
        // on its way to greet or tag along with a mate that keeps moving: the trip ends where the mate is now (the leaps and steps follow `to`)
        if let Act::Travel { then: Goal::Social(who, b @ (Bond::Greet | Bond::Follow)), .. } = self.act {
            let mut at = self.spot_social(who, b, w);
            if let Some(fy) = w.floor { at.1 = fy; }
            let at = clamp(at, w.w, w.h, w.kp(), self.species);
            if let Act::Travel { to, .. } = &mut self.act { *to = at; }
        }
        let s = &mut self.soc;
        // a note waits a few seconds; a meal handed on waits much longer (the giver has let go of it: it must not vanish while the mate is carried or asleep)
        s.inbox.retain(|e| e.0 < if matches!(e.2, Mail::Gift(_)) { 300.0 } else { 6.0 });
        if s.inbox.is_empty() { return; }
        let p = colony::persona(self.slot);
        let up = m != Mood::Asleep && !self.is_held() && self.act != Act::Fall;
        for (age, from, mail) in std::mem::take(&mut self.soc.inbox) {
            let free = matches!(self.act, Act::Rest(_)) && self.dizzy <= 0.0 && up;
            let n = self.name_of(from, w);
            match mail {
                Mail::Gift(at) if up => {
                    self.fly = Some(at);
                    let s = colony::say(Say::Thanks, self.slot, &n, w.ar);
                    self.chat(s, 2.0, w);
                    self.joy(0.1);
                    if free { self.begin(Goal::Fly, w); } // otherwise the resting pet goes for the food it was given when its rest is over
                }
                Mail::Hello if up => {
                    if let Some(f) = self.mate(w, from) { self.turn(f.x, f.y); }
                    self.soc.met[from as usize % MAX] = 0.0;
                    let s = colony::say(Say::Reply, self.slot, &n, w.ar);
                    self.chat(s, 2.0, w);
                    self.joy(0.25 * p.hop);
                    if free && self.rand(0.0, 1.0) < p.hop { self.set(Act::Jump); self.kick(-5.0, -5.0); } // a happy hop (a pet that is busy just answers)
                }
                Mail::Shoo if free => {
                    if self.moods_on { self.v = (self.v - 0.15 * (0.5 + p.warmth)).max(-1.0); }
                    let s = colony::say(Say::Sorry, self.slot, &n, w.ar);
                    self.chat(s, 2.0, w);
                    self.begin(Goal::Social(from, Bond::Away), w);
                }
                m if free && self.answer(from, m, w) => {}
                other => self.soc.inbox.push((age, from, other)),
            }
        }
    }

    /// What a resting pet does about its mates, if anything (the stage ahead of the old pick): see `colony::decide`.
    pub(super) fn social_goal(&mut self, w: &World) -> Option<Goal> {
        if w.mates.is_empty() || self.soc.cool > 0.0 || self.fly.is_some() { return None; }
        if let Some(g) = self.pair_goal(w) { self.soc.cool = colony::persona(self.slot).cool; return Some(g); }
        let (r1, r2) = (self.rand(0.0, 1.0), self.rand(0.0, 1.0));
        let mv = colony::decide(self.slot, (self.x, self.y), w.kp(), w.mates, &self.soc.met, r1, r2)?;
        self.soc.cool = colony::persona(self.slot).cool;
        Some(match mv {
            Move::Shoo(to) => {
                self.soc.out.push(Msg { to, from: self.slot, mail: Mail::Shoo });
                let s = colony::say(Say::Shoo, self.slot, &self.name_of(to, w), w.ar);
                self.chat(s, 2.2, w);
                Goal::Social(to, Bond::Away)
            }
            Move::Reach(to, b) => Goal::Social(to, b),
        })
    }

    /// Where to stand for a social goal: a body's length from the mate on this pet's side, or well away from it.
    pub(super) fn spot_social(&self, s: u8, b: Bond, w: &World) -> (f32, f32) {
        let (kp, here) = (w.kp(), (self.x, self.y));
        let Some(m) = self.mate(w, s) else { return here };
        let side = if m.x >= self.x { -1.0 } else { 1.0 };
        match b {
            Bond::Greet => (m.x + side * 70.0 * kp, m.y),
            Bond::Follow => (m.x + side * 90.0 * kp, m.y),
            Bond::Away => {
                let (dx, dy) = if (self.x - m.x).hypot(self.y - m.y) < 1.0 { (1.0, 0.0) } else { (self.x - m.x, self.y - m.y) };
                let d = dx.hypot(dy);
                (self.x + dx / d * 220.0 * kp, self.y + dy / d * 150.0 * kp)
            }
            Bond::Bed => here,
            _ => self.spot_friends(Goal::Social(s, b), w),
        }
    }

    /// One frame of a social goal once the pet is there (`self.t` counts the seconds).
    pub(super) fn act_social(&mut self, s: u8, b: Bond, w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        let Some(m) = self.mate(w, s) else { return self.set(Act::Rest(1.0)) }; // the other one has gone
        let first = self.t <= dt + 1.0 / 240.0;
        let n = self.name_of(s, w);
        match b {
            Bond::Greet => {
                self.turn(m.x, m.y);
                // the mate has moved off since the trip began: walk up again (twice at most) instead of calling across the screen
                if first && self.soc.chase < 2 && (m.x - self.x).hypot(m.y - self.y) > GREET_RANGE * kp {
                    self.soc.chase += 1;
                    let to = self.spot_social(s, Bond::Greet, w);
                    return self.go(to, Goal::Social(s, Bond::Greet), w);
                }
                if first {
                    self.soc.chase = 0;
                    let line = colony::say(Say::Hello, self.slot, &n, w.ar);
                    self.chat(line, 2.4, w);
                    self.soc.out.push(Msg { to: s, from: self.slot, mail: Mail::Hello });
                    self.soc.met[s as usize % MAX] = 0.0;
                    self.joy(0.15);
                    self.kick(6.0, -6.0);
                }
            }
            Bond::Follow => {
                if first {
                    let line = colony::say(Say::Follow, self.slot, &n, w.ar);
                    self.chat(line, 2.0, w);
                    self.joy(0.2);
                }
                self.turn(m.x, m.y);
                // it trails its mate in little hops, a body's length behind
                let (dx, dy) = (m.x - self.x, m.y - self.y);
                let d = dx.hypot(dy).max(1.0);
                let gap = 90.0 * kp;
                self.hop_t += dt;
                if d > gap {
                    let a = 1.0 - (-dt * 2.4).exp();
                    self.x += dx * a * (d - gap) / d; self.y += dy * a * (d - gap) / d;
                    (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
                    self.moving = true;
                    self.cycle += dt * 9.0;
                    self.lift = 12.0 * kp * (self.hop_t * 9.0).sin().abs();
                } else { self.lift = 0.0; }
            }
            Bond::Bed | Bond::Away => {}
            _ => self.act_pair(s, b, m, w),
        }
    }

    /// Where this pet beds down: at its own home (every pet of the colony has one, `World::nest` is this pet's).
    pub(super) fn home_spot(&self, w: &World) -> Option<(f32, f32)> {
        let n = if w.over { w.nest? } else { return None };
        Some((n.0, n.1 + self.species.home_dy() * w.k))
    }

    /// It lies at its own home's resting spot (within a body's length of it).
    pub(super) fn at_home(&self, w: &World) -> bool {
        self.home_spot(w).is_some_and(|h| (h.0 - self.x).hypot(h.1 - self.y) < 30.0 * w.kp())
    }

    /// Night, no nest: sleep here (alone, or the main pet), beside the main pet (the kinder one), or away from the others (the grumpy one).
    pub(super) fn bedtime(&mut self, w: &World) {
        if w.mates.is_empty() { return self.set(Act::Sleep); }
        let dir = if self.roll() % 2 == 0 { 1.0 } else { -1.0 };
        match colony::bed_spot(self.slot, (self.x, self.y), w.kp(), w.mates, dir, (w.w, w.h)) {
            Some(to) => { let to = clamp(to, w.w, w.h, w.kp(), self.species); self.go(to, Goal::Social(0, Bond::Bed), w); }
            None => self.set(Act::Sleep),
        }
    }

    /// A scribble about a mate instead of about another animal (chosen from the die the topic already used, so a lone pet is untouched).
    pub(super) fn mate_topic(&self, w: &World, t: Topic, r: u32) -> Topic {
        match t {
            Topic::Opinion(_) if !w.mates.is_empty() && (r / 100) % 2 == 0 => {
                let m = &w.mates[(r / 200) as usize % w.mates.len()];
                if m.species == self.species { Topic::Pal(self.slot, m.slot) } else { Topic::Opinion(m.species) }
            }
            t => t,
        }
    }

    /// The name this pet signs with.
    pub(super) fn signs(&self, w: &World) -> String { colony::name(self.species, self.slot, w.ar) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::scrawl;
    use crate::pet::tools::Ink;

    const K: f32 = 1.25;
    const SEEDS: u32 = 12;
    const APART: [(f32, f32); 3] = [(500.0, 600.0), (687.0, 600.0), (875.0, 600.0)];

    /// `n` pets of one colony, one per slot, at `at`.
    fn colony(n: usize, seed: u32, at: &[(f32, f32)]) -> Vec<Pet> {
        (0..n).map(|i| {
            let mut p = Pet::new(seed.wrapping_mul(2654435761).wrapping_add(7919 * (i as u32 + 1)), 1920.0, 1200.0);
            p.slot = i as u8; p.place(at[i].0, at[i].1); p.leave_nest_alone();
            p
        }).collect()
    }

    /// One frame of the whole colony, wired as the host wires it (the snapshot, one world per pet without itself, the notes carried on).
    fn frame(pets: &mut [Pet], hour: u32, nest: Option<(f32, f32)>, tweak: &dyn Fn(usize, &mut World)) {
        let all = snapshot(pets);
        for (i, p) in pets.iter_mut().enumerate() {
            let mates: Vec<Mate> = all.iter().filter(|m| m.slot != p.slot).copied().collect();
            let mut w = World::plain(1920.0, 1200.0, K, hour, &[]);
            w.eat = Freq::Rare; w.hunt = false; w.mates = &mates; w.over = nest.is_some(); w.nest = nest;
            tweak(i, &mut w);
            p.step(1.0 / 30.0, &w);
            p.drain_sfx(); p.drain_events();
        }
        route(pets);
    }
    fn run(pets: &mut [Pet], secs: f32, hour: u32, mut each: impl FnMut(&[Pet])) {
        for _ in 0..(secs * 30.0) as usize { frame(pets, hour, None, &|_, _| {}); each(pets); }
    }
    fn social(p: &Pet) -> Option<(u8, Bond)> {
        match &p.act { Act::Travel { then: Goal::Social(s, b), .. } | Act::Do { goal: Goal::Social(s, b), .. } => Some((*s, *b)), _ => None }
    }
    fn dist(a: &Pet, b: &Pet) -> f32 { (a.x - b.x).hypot(a.y - b.y) }

    /// How many social moves each slot started: (a greeting or a game of tag, a move away from a mate).
    fn starts(seed: u32, secs: f32) -> [(u32, u32); 3] {
        let mut pets = colony(3, seed, &APART);
        let (mut prev, mut count) = (vec![None; 3], [(0u32, 0u32); 3]);
        run(&mut pets, secs, 12, |ps| for (i, p) in ps.iter().enumerate() {
            let now = social(p);
            if prev[i].is_none() { match now { Some((_, Bond::Greet | Bond::Follow)) => count[i].0 += 1, Some((_, Bond::Away)) => count[i].1 += 1, _ => {} } }
            prev[i] = now;
        });
        count
    }

    /// A lone pet is untouched: no mates, no social goal, no note, whatever the seed.
    #[test]
    fn a_lone_pet_has_no_social_life() {
        for seed in 0..SEEDS {
            let mut pets = colony(1, seed, &APART);
            run(&mut pets, 90.0, 12, |ps| assert!(social(&ps[0]).is_none() && ps[0].soc.out.is_empty() && ps[0].soc.inbox.is_empty(), "seed {seed}"));
        }
    }

    /// Over many seeds the kinder pet reaches out most and the grumpy one least; the grumpy one is the one that sends mates away.
    #[test]
    fn the_kinder_pet_reaches_out_and_the_grumpy_one_keeps_to_itself() {
        let mut total = [(0u32, 0u32); 3];
        for seed in 0..SEEDS { let c = starts(seed, 300.0); for i in 0..3 { total[i].0 += c[i].0; total[i].1 += c[i].1; } }
        println!("social starts per slot over {SEEDS} seeds (reach, away): {total:?}");
        assert!(total[1].0 > total[0].0 && total[0].0 > total[2].0, "reach: kinder {} > main {} > grumpy {}", total[1].0, total[0].0, total[2].0);
        assert!(total[1].0 >= 2 * total[2].0.max(1), "the kinder one reaches out at least twice as often as the grumpy one");
        assert!(total[2].1 > 0, "the grumpy one shoos somebody over the seeds: {total:?}");
    }

    /// A hello is answered: the greeted pet counts the greeter as met just now (it turned and spoke) within a few seconds.
    #[test]
    fn a_greeting_is_answered() {
        let (mut greeted, mut answered, mut gaps, mut per_seed) = (0, 0, Vec::new(), Vec::new());
        for seed in 0..SEEDS {
            let before = greeted;
            let mut pets = colony(2, seed, &[(700.0, 600.0), (900.0, 600.0)]);
            let mut prev = false;
            for _ in 0..(240.0 * 30.0) as usize {
                frame(&mut pets, 12, None, &|_, _| {});
                let now = matches!(pets[1].act, Act::Do { goal: Goal::Social(0, Bond::Greet), .. }) && pets[1].t < 0.1; // it has arrived and speaks
                if now && !prev {
                    greeted += 1;
                    gaps.push(dist(&pets[1], &pets[0]));
                    let mut ok = false;
                    for _ in 0..(8.0 * 30.0) as usize { frame(&mut pets, 12, None, &|_, _| {}); ok |= pets[0].soc.met[1] < 3.0; if ok { break; } }
                    answered += ok as u32;
                }
                prev = now;
            }
            per_seed.push(greeted - before);
        }
        gaps.sort_by(|a, b| a.total_cmp(b));
        println!("hellos {greeted} (per seed {per_seed:?}), answered {answered}; distance at the hello: median {:.0}, worst {:.0}", gaps[gaps.len() / 2], gaps[gaps.len() - 1]);
        assert!(greeted >= 15 && per_seed.iter().filter(|&&n| n >= 2).count() >= SEEDS as usize / 2, "the kinder pet greets again and again over 240 s, not once ({greeted}, {per_seed:?})");
        assert!(gaps.iter().filter(|&&g| g <= GREET_RANGE * K * 1.3).count() * 10 >= gaps.len() * 8, "a hello is said close up, not across the screen: {gaps:?}");
        assert!(answered * 10 >= greeted * 7, "most hellos are answered ({answered} of {greeted})");
    }

    /// The grumpy pet shoos a mate that stands inside its space, and only then; the two end up apart.
    #[test]
    fn the_grumpy_pet_shoos_a_mate_that_is_too_close() {
        const N: u32 = 24;
        let trial = |main_at: (f32, f32)| {
            let (mut spoke, mut apart) = (0, 0);
            for seed in 0..N {
                let mut pets = colony(3, seed, &[main_at, (1700.0, 1000.0), (980.0, 600.0)]);
                pets[2].soc.cool = 0.0;
                pets[0].soc.cool = f32::MAX; pets[1].soc.cool = f32::MAX; // the others do not come over by themselves: only wandering brings them near
                let mut said = false;
                run(&mut pets, 60.0, 12, |ps| said |= ps[2].bubble.as_ref().is_some_and(|b| b.0.contains("space")));
                spoke += said as u32;
                apart += (dist(&pets[2], &pets[0]) > colony::persona(2).space * K) as u32;
            }
            (spoke, apart)
        };
        let (near, apart) = trial((900.0, 600.0));
        let (far, _) = trial((100.0, 100.0));
        println!("grumpy spoke up: with a mate beside it {near}, with the mate far off {far}, of {N}; pair apart afterwards {apart}");
        assert!(near * 2 >= N, "the grumpy pet speaks up in at least half the seeds ({near})");
        assert!(near >= far + 6, "and it is the mate being close that does it, though pets that wander into each other are shooed too ({far} vs {near})");
        assert!(apart * 10 >= N * 8, "the pair is apart afterwards in most ({apart})");
    }

    /// Bedtime without a nest: the kinder pet beside the main one, the grumpy one off on its own, everybody asleep.
    #[test]
    fn they_sleep_near_each_other_or_not_by_temper() {
        let (mut kind, mut grumpy) = (0.0f32, 0.0f32);
        for seed in 0..SEEDS {
            let mut pets = colony(3, seed, &APART);
            run(&mut pets, 100.0, 2, |_| {});
            assert!(pets.iter().all(|p| matches!(p.act, Act::Sleep)), "seed {seed}: all asleep");
            kind += dist(&pets[1], &pets[0]);
            grumpy += dist(&pets[2], &pets[0]).min(dist(&pets[2], &pets[1]));
        }
        let (kind, grumpy) = (kind / SEEDS as f32, grumpy / SEEDS as f32);
        println!("mean sleeping distance: kinder to main {kind:.0}, grumpy to nearest {grumpy:.0}");
        assert!(kind < 130.0, "the kinder pet sleeps next to the main one: {kind}");
        assert!(grumpy > kind + 150.0, "the grumpy pet sleeps farther from the others: {grumpy} vs {kind}");
    }

    /// Every pet of the colony has a home of its own, placed apart, and sleeps in that one (never in a mate's, never stacked).
    #[test]
    fn each_pet_sleeps_in_its_own_home() {
        const HOMES: [(f32, f32); 3] = [(1400.0, 800.0), (1000.0, 700.0), (1650.0, 400.0)];
        const OTHERS: [[(f32, f32); 2]; 3] = [[HOMES[1], HOMES[2]], [HOMES[0], HOMES[2]], [HOMES[0], HOMES[1]]];
        let homes = HOMES;
        for seed in 0..SEEDS {
            let mut pets = colony(3, seed, &APART);
            for _ in 0..(150.0 * 30.0) as usize {
                frame(&mut pets, 2, Some(homes[0]), &|i, w| { w.nest = Some(HOMES[i]); w.other_homes = &OTHERS[i]; });
            }
            assert!(pets.iter().all(|p| matches!(p.act, Act::Sleep | Act::Do { goal: Goal::Home, .. })), "seed {seed}: all in bed");
            for (i, p) in pets.iter().enumerate() {
                let (hx, hy) = (homes[i].0, homes[i].1 + p.species.home_dy() * K);
                assert!((p.x - hx).hypot(p.y - hy) < 12.0, "seed {seed}: pet {i} sleeps at ({:.0}, {:.0}), not in its own home at ({hx:.0}, {hy:.0})", p.x, p.y);
            }
        }
    }

    /// A meal dropped on a pet that is not hungry goes to a hungrier mate: nearly always from the kinder pet, now and then from the main
    /// one, never from the grumpy one.
    #[test]
    fn generous_pets_pass_a_meal_to_a_hungrier_mate() {
        let gifts = |giver: u8| (0..20u32).filter(|&seed| {
            let mut pets = colony(2, seed, &[(700.0, 600.0), (800.0, 600.0)]);
            pets[0].slot = giver; pets[1].slot = if giver == 0 { 1 } else { 0 }; // pet 0 gets the meal; pet 1 is the hungry mate
            pets[0].hunger = 0.1; pets[1].hunger = 0.9;
            let mut got = false;
            for n in 0..45 { frame(&mut pets, 12, None, &|i, w| if n == 0 && i == 0 { w.dbl = Some((760.0, 640.0)); }); got |= pets[1].fly.is_some(); }
            got && pets[0].fly.is_none() // the hungry one was given the meal (it may have eaten it by the end), and the giver does not go for it
        }).count();
        let (kind, main, grumpy) = (gifts(1), gifts(0), gifts(2));
        println!("meals handed on, of 20: kinder {kind}, main {main}, grumpy {grumpy}");
        assert!(kind >= 14 && grumpy == 0 && kind >= main + 4, "kinder {kind}, main {main}, grumpy {grumpy}");
    }

    /// A meal handed on is never lost: a mate that is carried for ten seconds still gets it when it is put down.
    #[test]
    fn a_handed_on_meal_waits_for_a_mate_that_is_being_carried() {
        let mut kept = 0;
        for seed in 0..SEEDS {
            let mut pets = colony(2, seed, &[(700.0, 600.0), (800.0, 600.0)]);
            pets[0].slot = 1; pets[1].slot = 0; // the kinder pet gets the meal, the hungry main pet is picked up at once and carried
            pets[0].hunger = 0.1; pets[1].hunger = 0.9;
            let mut got_after = false;
            for n in 0..(25.0 * 30.0) as usize {
                frame(&mut pets, 12, None, &|i, w| {
                    if n == 0 && i == 0 { w.dbl = Some((760.0, 640.0)); }
                    if i == 1 { w.drag = if n == 0 { Drag::Start((800.0, 600.0)) } else if n < 300 { Drag::Hold((800.0, 600.0)) } else if n == 300 { Drag::Release } else { Drag::None }; }
                });
                if n > 300 { got_after |= pets[1].fly.is_some(); }
            }
            // either the giver kept the meal (it did not hand it on this seed), or the carried pet got it once it was down
            kept += (got_after || pets[0].fly.is_some() || pets[0].hunger < 0.01 || pets[1].hunger < 0.5) as u32;
        }
        assert_eq!(kept, SEEDS, "no seed loses the meal");
    }

    /// The first click delights the kinder pet most and the grumpy one least (the main pet as it always was); left alone they settle to
    /// their own mood.
    #[test]
    fn temper_shapes_the_mood() {
        let after_click = |slot: u8| {
            let mut p = Pet::new(9, 1920.0, 1200.0);
            p.slot = slot;
            let mut w = World::plain(1920.0, 1200.0, K, 12, &[]);
            w.click_frog = true;
            p.step(1.0 / 30.0, &w);
            p.v
        };
        let (main, kind, grumpy) = (after_click(0), after_click(1), after_click(2));
        assert!(kind > main && main > grumpy, "after one click: kinder {kind} > main {main} > grumpy {grumpy}");
        assert!((main - 0.6).abs() < 1e-3, "the main pet is delighted by exactly what it always was: {main}");
        let settled = |slot: u8| {
            let mut p = Pet::new(3, 1920.0, 1200.0);
            p.slot = slot;
            let w = World::plain(1920.0, 1200.0, K, 12, &[]);
            for _ in 0..(300.0 * 30.0) as usize { p.hunger = 0.0; p.mood_tick(1.0 / 30.0, &w); }
            p.v
        };
        let (m, k, g) = (settled(0), settled(1), settled(2));
        assert!(k > 0.05 && m.abs() < 1e-6 && g < -0.05, "they settle to {m} / {k} / {g}");
    }

    /// A happy mate nearby lifts a pet that is down, faster than time alone does (and never past content).
    #[test]
    fn a_happy_mate_cheers_a_pet_that_is_down() {
        let end = |happy_mate: bool| {
            let mut pets = colony(2, 1, &[(700.0, 600.0), (780.0, 600.0)]);
            pets[0].v = -0.3;
            for _ in 0..(20.0 * 30.0) as usize {
                if happy_mate { pets[1].v = 1.0; }
                frame(&mut pets, 12, None, &|_, _| {});
                pets[0].place(700.0, 600.0); pets[1].place(780.0, 600.0); // they stay side by side
            }
            pets[0].v
        };
        let (alone, cheered) = (end(false), end(true));
        assert!(cheered > alone + 0.08 && cheered <= 1e-3, "alone {alone}, with a happy mate {cheered}");
    }

    /// A scribble about a mate shows the same animal twice with a heart or a cross, and is signed with the pet's own name.
    #[test]
    fn scribbles_about_mates_are_signed_with_the_pets_own_name() {
        for sp in crate::pet::brain::SPECIES {
            for (me, other, love) in [(0u8, 1u8, true), (1, 2, true), (2, 1, false)] {
                let name = colony::name(sp, me, false);
                let g = scrawl::group_as(sp, &Topic::Pal(me, other), K, 0x3FA34D, false, 7, &name);
                let sign = g.specs.last().unwrap();
                assert!(sign.text == name && matches!(sign.kind, Ink::Sign(s) if s == sp), "{sp:?} {me}: signed {:?}", sign.text);
                let portraits = g.specs.iter().filter(|s| matches!(s.kind, Ink::Portrait(a) if a == sp)).count();
                assert_eq!(portraits, 2, "the animal twice");
                assert_eq!(g.specs.iter().any(|s| s.kind == Ink::Heart), love, "{me} about {other}: heart iff liked");
                assert_eq!(g.specs.iter().any(|s| s.kind == Ink::Cross), !love);
            }
        }
        // only a pet with mates picks the topic, from the die the old topic used: a lone pet's scribbles are unchanged
        let p = Pet::new(1, 1920.0, 1200.0);
        let alone = World::plain(1920.0, 1200.0, K, 12, &[]);
        assert_eq!(p.mate_topic(&alone, Topic::Opinion(Species::Cricket), 0), Topic::Opinion(Species::Cricket));
        let mates = [Mate { slot: 1, species: p.species, home: None, x: 0.0, y: 0.0, awake: true, free: true, feel: Feel::Content, hunger: 0.0 }];
        let mut w = alone;
        w.mates = &mates;
        assert_eq!(p.mate_topic(&w, Topic::Opinion(Species::Cricket), 0), Topic::Pal(0, 1));
        assert_eq!(p.mate_topic(&w, Topic::Plain, 0), Topic::Plain);
    }
}
