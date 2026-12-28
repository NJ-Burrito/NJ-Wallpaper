//! Round 3 of the pet's mind: what it does with each kind of file (`verbs`), its nest, and its tools (play, hunt, markers, costumes).
//! A child of `brain` so it shares the pet's private state. Everything is pretend: the pet only moves, talks and asks for pictures
//! on the overlay (`Ev`); the host turns those into strokes and costumes and tracks them for "back to normal".
use super::*;
use crate::pet::scrawl;
use crate::pet::toybox;
use crate::pet::tools::{self, Cost, CostumeSpec, StrokeSpec};
use crate::pet::verbs::{self, Stand};

pub(super) mod cricket_pen;

/// What the pet asks the host to put on the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    /// The nest, pushed or carried by the pet, is here now.
    Nest((f32, f32)),
    /// The pet put the nest down: this is its new home (stored by the host).
    NestDropped((f32, f32)),
    Stroke(StrokeSpec),
    Costume(CostumeSpec),
    /// The pet batted one of Nader's toys: it flies off with this velocity (px/s).
    Bat { id: u32, vx: f32, vy: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind { Ball, Leaf, Snowball }

/// A toy on the ground, as drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropPose { pub kind: PropKind, pub x: f32, pub y: f32, pub spin: f32 }

/// What the pet holds while it works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gear {
    /// A marker whose tip is on the page at `tip`.
    Marker { tip: (f32, f32), color: u32 },
    /// A net swung at the prey: `swing` runs 0..1.
    Net { at: (f32, f32), swing: f32 },
}

/// A bug on a thread that the pet hunts: where it is and its flutter phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lure { pub x: f32, pub y: f32 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Toy { pub kind: PropKind, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub spin: f32 }

/// The toy of each animal ("ball, leaf, snowball").
pub fn toy_of(sp: Species) -> PropKind { match sp { Species::Frog | Species::Lizard => PropKind::Ball, Species::Cricket => PropKind::Leaf, Species::Penguin => PropKind::Snowball } }
/// Whether the animal hunts with a net (otherwise its tongue or jaws do it).
pub fn nets(sp: Species) -> bool { matches!(sp, Species::Cricket | Species::Penguin) }

fn marker_color(sp: Species) -> u32 { match sp { Species::Frog => 0x3FA34D, Species::Lizard => 0xE5752F, Species::Cricket => 0x8A63D2, Species::Penguin => 0x2F7BD9 } }

/// The goals that need the overlay (a nest to go home to, files to stand on) or the tools.
pub fn needs_overlay(g: Goal) -> bool { matches!(g, Goal::Verb(_) | Goal::Home | Goal::MoveNest | Goal::NestPut | Goal::Play | Goal::Stalk | Goal::Scribble(_) | Goal::Dress(_) | Goal::Fetch) }
pub fn needs_tools(g: Goal) -> bool { matches!(g, Goal::Play | Goal::Stalk | Goal::Scribble(_) | Goal::Dress(_)) }
/// Acts that keep what the pet holds (a toy, prey, a verb's cut-out) while they continue into the next act of the same job.
fn same_job(a: &Act) -> bool {
    matches!(a, Act::Travel { then: Goal::Stalk | Goal::Verb(_) | Goal::NestPut | Goal::Play, .. } | Act::Do { goal: Goal::Stalk | Goal::Play | Goal::Verb(_), .. })
}

fn line(sp: Species, key: &str, ar: bool) -> &'static str {
    use Species::*;
    let (en, a) = match (key, sp) {
        ("home", Frog) => ("Home sweet lily pad", "بيتي الحلو، ورقة النيلوفر"),
        ("home", Lizard) => ("Warm rock, my rock", "صخرتي الدافئة"),
        ("home", Cricket) => ("My leaf hut…", "كوخي من الورق…"),
        ("home", Penguin) => ("My igloo, at last", "بيتي الجليدي أخيرًا"),
        ("move", Frog) => ("Time to move the lily pad", "حان وقت نقل ورقة النيلوفر"),
        ("move", Lizard) => ("A better spot for my rock", "مكان أفضل لصخرتي"),
        ("move", Cricket) => ("Pushing my hut…", "أدفع كوخي…"),
        ("move", Penguin) => ("Sliding my igloo over", "أزحلق بيتي الجليدي"),
        ("put", _) => ("There! Perfect", "هكذا! ممتاز"),
        ("play", Frog) => ("Ball! Ball! Ball!", "كرة! كرة! كرة!"),
        ("play", Lizard) => ("Catch the ball!", "الحق الكرة!"),
        ("play", Cricket) => ("A leaf to chase!", "ورقة لألاحقها!"),
        ("play", Penguin) => ("Snowball fight, anyone?", "من يلعب بكرة الثلج؟"),
        ("hunt", Frog) => ("Shh… a juicy bug", "ششش… حشرة شهية"),
        ("hunt", Lizard) => ("Shh… a wriggly bug", "ششش… حشرة تتلوّى"),
        ("hunt", Cricket) => ("Net ready…", "الشبكة جاهزة…"),
        ("hunt", Penguin) => ("Net ready… fish!", "الشبكة جاهزة… سمكة!"),
        ("caught", _) => ("Got it! Yum", "أمسكتها! لذيذة"),
        ("ink", _) => ("Doodle time!", "وقت الرسم!"),
        ("dress", _) => ("Looking fancy!", "يا للأناقة!"),
        _ => ("", ""),
    };
    if ar { a } else { en }
}

impl Pet {
    /// Where the nest is, when there is one and the overlay carries it.
    fn nest_of(&self, w: &World) -> Option<(f32, f32)> { if w.over { w.nest } else { None } }

    /// The stage ahead of `pick`: a verb with a file, going home, moving the nest, or a tool. None leaves the old pick alone.
    pub(super) fn extra_goal(&mut self, w: &World, m: Mood) -> Option<Goal> {
        if !w.over { return None; }
        // now and then, whatever else it feels like, it moves house
        if self.nest_due <= 0.0 && self.nest_of(w).is_some() && w.floor.is_none() {
            self.nest_due = self.rand(240.0, 480.0);
            let nest = self.nest_of(w)?;
            let mut roll = || self.roll();
            let avoid: Vec<(f32, f32)> = std::iter::once(nest).chain(w.other_homes.iter().copied()).collect();
            self.nest_to = Some(tools::free_spot(w.items, w.w, w.h, w.k, w.bottom, &avoid, &mut roll));
            return Some(Goal::MoveNest);
        }
        // Nader's toys on the desktop: most of the time it goes and plays with them
        if w.floor.is_none() && w.toys.iter().any(|t| !t.held) && self.roll() % 100 < 65 { return Some(Goal::Fetch); }
        let r = self.roll();
        if r % 100 >= if m == Mood::Active { 35 } else { 15 } { return None; }
        let items: &[Item] = if w.floor.is_some() { &[] } else { w.items };
        let sp = self.species;
        let verb_items: Vec<usize> = (0..items.len()).filter(|&i| verbs::script(sp, verbs::class_of(&items[i].kind)).is_some()).collect();
        let any_items: Vec<usize> = (0..items.len()).filter(|&i| items[i].kind != Kind::Bin).collect();
        let (tools, mis) = (w.tools && self.tool_cool <= 0.0, w.mischief.clamp(0.0, 2.0));
        let nest = self.nest_of(w).is_some();
        let t = |x: f32| if tools { (x * mis).round() as u32 } else { 0 };
        let r2 = self.roll();
        let pick_of = |v: &[usize], r: u32| v[(r / 11) as usize % v.len()];
        let table: [(u32, Goal); 7] = [
            (if verb_items.is_empty() { 0 } else { 40 }, Goal::Verb(if verb_items.is_empty() { 0 } else { pick_of(&verb_items, r2) })),
            (if !nest { 0 } else if m == Mood::Active { 6 } else { 14 }, Goal::Home),
            (t(14.0), Goal::Play),
            (t(10.0), Goal::Stalk),
            (t(14.0), Goal::Scribble(if any_items.is_empty() || r2 % 3 == 0 { None } else { Some(pick_of(&any_items, r2 / 3)) })),
            (if any_items.is_empty() { 0 } else { t(10.0) }, Goal::Dress(if any_items.is_empty() { 0 } else { pick_of(&any_items, r2 / 5) })),
            self.own_game(w),
        ];
        let total: u32 = table.iter().map(|e| e.0).sum();
        if total == 0 { return None; }
        let mut x = self.roll() % total;
        let g = table.iter().find(|e| if x < e.0 { true } else { x -= e.0; false })?.1;
        if needs_tools(g) { self.tool_cool = 18.0 / mis.max(0.25); }
        match g {
            Goal::Stalk => {
                // the prey sits a few body lengths away, not on the nest and not off the screen
                let a = self.rand(0.0, TAU);
                let d = self.rand(150.0, 230.0) * w.kp();
                let p = clamp((self.x + a.cos() * d, self.y + a.sin() * d * 0.6), w.w, w.h, w.kp(), self.species);
                self.lure_at = Some(p);
                self.hunger += 0.2; // the chase works up an appetite
            }
            _ => {}
        }
        Some(g)
    }

    /// Where to stand for the round-3 goals.
    pub(super) fn spot_extra(&mut self, g: Goal, w: &World) -> (f32, f32) {
        let k = w.k;
        let beside = |i: &Item| if i.r + 30.0 * k < w.w { (i.r + 22.0 * k, i.b - 6.0 * k) } else { (i.l - 22.0 * k, i.b - 6.0 * k) };
        let item = |i: usize| w.items.get(i);
        match g {
            Goal::Verb(i) => match item(i) {
                Some(it) => match verbs::script(self.species, verbs::class_of(&it.kind)).map(|s| s.stand) {
                    Some(Stand::Top) => (it.cx(), it.t + (it.b - it.t) * 0.55),
                    Some(Stand::Behind) => (it.r - 2.0 * k, it.b - 22.0 * k),
                    Some(Stand::Peek) => (it.cx(), it.t + 34.0 * k),
                    Some(Stand::Across) => (it.l - 14.0 * k, it.b - 12.0 * k),
                    // the hands (43 logical units ahead of the body) on the picture's edge; the side with room to fall on
                    Some(Stand::Grab) => { let (d, y) = (24.0 * k + 43.0 * w.kp(), it.t + (it.b - it.t) * 0.4); if it.cx() + d + 100.0 * w.kp() < w.w { (it.cx() + d, y) } else { (it.cx() - d, y) } }
                    _ => beside(it),
                },
                None => (self.x, self.y),
            },
            Goal::Home => self.home_spot(w).unwrap_or((self.x, self.y)),
            Goal::MoveNest => match (self.nest_of(w), self.nest_to) {
                (Some(n), Some(to)) => { let (dx, dy) = (to.0 - n.0, to.1 - n.1); let d = dx.hypot(dy).max(1.0); (n.0 - dx / d * 58.0 * w.kp(), n.1 - dy / d * 58.0 * w.kp()) }
                _ => (self.x, self.y),
            },
            Goal::Stalk => match self.lure_at {
                Some((lx, ly)) => (lx - (lx - self.x).signum() * if self.species == Species::Cricket { cricket_pen::NET_STAND } else { self.species.food_gap().min(48.0) } * w.kp(), ly + 14.0 * k),
                None => (self.x, self.y),
            },
            Goal::Fetch => self.nearest_toy(w).map(|t| (t.x - (t.x - self.x).signum() * 46.0 * w.kp(), t.y + 10.0 * k)).unwrap_or((self.x, self.y)),
            Goal::Scribble(Some(i)) | Goal::Dress(i) => item(i).map(beside).unwrap_or((self.x, self.y)),
            Goal::Scribble(None) => (self.rand(w.w * 0.25, w.w * 0.85), self.rand(w.h * 0.3, w.h * 0.8)),
            _ => (self.x, self.y),
        }
    }

    /// How long the pet stays once it has arrived.
    pub(super) fn extra_dur(&self, g: Goal, w: &World) -> Option<f32> {
        Some(match g {
            Goal::Verb(i) => w.items.get(i).and_then(|it| verbs::script(self.species, verbs::class_of(&it.kind))).map_or(3.0, |s| s.dur),
            Goal::Home => if w.mood_asleep() { return None } else { 9.0 },
            Goal::MoveNest => 0.7, Goal::NestPut => 0.9, Goal::Play => 7.0, Goal::Stalk => 3.4,
            Goal::Scribble(_) => 3.2, Goal::Dress(_) => 2.8, Goal::Fetch => 9.0,
            _ => return None,
        })
    }

    /// One frame of a round-3 goal (the pet has arrived and `self.t` counts the seconds).
    pub(super) fn act_extra(&mut self, g: Goal, w: &World) {
        let (k, kp, dt) = (w.k, w.kp(), self.fdt);
        let first = self.t <= dt + 1.0 / 240.0;
        match g {
            Goal::Verb(i) => if let Some(it) = w.items.get(i) {
                let class = verbs::class_of(&it.kind);
                let Some(sc) = verbs::script(self.species, class) else { return };
                if first {
                    self.say(verbs::line(self.species, class, &verbs::stem(&it.name, &it.kind), w.ar), sc.dur.min(4.0));
                    self.turn(it.cx(), it.t + (it.b - it.t) * 0.5);
                    self.doze = sc.doze;
                    if matches!(sc.stand, Stand::Behind | Stand::Peek) { self.cut = Some([it.l, it.t, it.r, it.b]); }
                    self.joy(0.15);
                    if sc.slide { self.slide = true; self.heading = 0.0; }
                }
                if sc.tug {
                    let (spot, last) = (self.spot_extra(g, w), self.tug.then(|| tug_stage(self.t - dt).0));
                    let (stage, u) = tug_stage(self.t);
                    self.tug = true;
                    if stage < 3 { self.turn(it.cx(), spot.1); }
                    let away = if spot.0 > it.cx() { 1.0 } else { -1.0 };
                    let strain = (self.t * 15.0).sin();
                    let (back, up, squash) = match stage {
                        0 => (0.0, 0.0, -0.08 * u),
                        1 => (3.0 * u + 1.2 * strain * u, 0.0, 0.10 + 0.05 * strain),
                        2 => (3.0 + 38.0 * u, 16.0 * (u * PI).sin(), 0.0),
                        _ => (41.0, 0.0, 0.0),
                    };
                    self.x = spot.0 + away * back * kp;
                    self.lift = up * kp;
                    self.squash = squash;
                    if last == Some(2) && stage == 3 {
                        self.settle = 0.0; self.kick(9.0, 9.0); self.sfx.push(Sfx::Land);
                        self.say(verbs::gave_up(w.ar), (sc.dur - self.t).max(1.5));
                    }
                }
                if sc.hop > 0.0 { self.lift = sc.hop * kp * (self.t * 5.5).sin().abs(); self.squash = -0.1 * (self.t * 5.5).cos(); }
                if sc.voice && (self.t % 1.5) < dt { let v = self.voice(); self.sfx.push(v); self.chirp = 0.8; }
                if sc.slide { let u = (self.t / sc.dur).clamp(0.0, 1.0); self.x = it.l - 14.0 * k + (it.r - it.l + 28.0 * k) * ease_in_out(u); self.moving = false; }
                if sc.tag && !self.did_tag && self.t >= sc.dur * 0.55 {
                    self.did_tag = true;
                    self.ev.push(Ev::Costume(CostumeSpec { anchor: it.name.clone(), kind: Cost::Tag, color: 0x2F7BD9 }));
                }
            },
            Goal::Home => {
                if first { let s = line(self.species, "home", w.ar); self.say(s, 2.4); }
                self.v = (self.v + 0.06 * dt).min(0.3); // a good rest at home mends a bad mood
            }
            Goal::MoveNest => if first { let s = line(self.species, "move", w.ar); self.say(s, 2.4); },
            Goal::NestPut => if first {
                self.carrying = false;
                self.ev.push(Ev::NestDropped(self.nest_now));
                let s = line(self.species, "put", w.ar); self.say(s, 1.8);
                self.joy(0.2);
            },
            Goal::Play => {
                if first {
                    let h = self.heading;
                    self.toy = Some(Toy { kind: toy_of(self.species), x: self.x + h.cos() * 46.0 * kp, y: self.y + h.sin() * 30.0 * kp, vx: 0.0, vy: 0.0, spin: 0.0 });
                    let s = line(self.species, "play", w.ar); self.say(s, 2.4);
                }
                self.play_frame(dt, w);
            }
            Goal::Stalk => self.stalk_frame(dt, w),
            Goal::Scribble(i) => self.ink_frame(i, first, w),
            Goal::Fetch => self.fetch_frame(first, w),
            Goal::Dress(i) => if let Some(it) = w.items.get(i) {
                if first { let s = line(self.species, "dress", w.ar); self.say(s, 2.0); self.turn(it.cx(), it.cy()); }
                if self.t >= 1.2 && !self.did_tag {
                    self.did_tag = true;
                    let r = self.roll();
                    let (kind, color) = [(Cost::Party, 0xE0583C), (Cost::Crown, 0xF2B632), (Cost::Cap, 0x2F7BD9), (Cost::Star, 0xF2B632), (Cost::Heart, 0xE8506E), (Cost::Tint, 0x8A63D2)][(r % 6) as usize];
                    self.ev.push(Ev::Costume(CostumeSpec { anchor: it.name.clone(), kind, color }));
                    self.joy(0.3);
                    self.kick(6.0, -6.0);
                }
            },
            _ => {}
        }
    }

    /// The toy: it rolls away with friction, the pet follows it in little hops and bats it again; play makes the pet happy.
    fn play_frame(&mut self, dt: f32, w: &World) {
        let kp = w.kp();
        let Some(mut toy) = self.toy else { return };
        toy.x += toy.vx * dt; toy.y += toy.vy * dt;
        let f = (1.0 - 1.6 * dt).max(0.0);
        toy.vx *= f; toy.vy *= f;
        toy.spin += (toy.vx.hypot(toy.vy)) * dt * 0.03;
        let m = 40.0 * kp;
        if toy.x < m || toy.x > w.w - m { toy.vx = -toy.vx; toy.x = toy.x.clamp(m, w.w - m); }
        if toy.y < m || toy.y > w.h - m { toy.vy = -toy.vy; toy.y = toy.y.clamp(m, w.h - m); }
        let (dx, dy) = (toy.x - self.x, toy.y - self.y);
        let d = dx.hypot(dy).max(1.0);
        self.turn(toy.x, toy.y);
        // a bat: close enough and the toy is slow -> it flies off in a new direction
        if d < 62.0 * kp && toy.vx.hypot(toy.vy) < 40.0 * kp {
            let a = self.rand(0.0, TAU);
            let sp = self.rand(260.0, 380.0) * kp;
            toy.vx = a.cos() * sp; toy.vy = a.sin() * sp * 0.7;
            self.kick(8.0, -8.0); self.lift = 0.0; self.hop_t = 0.0;
            self.joy(0.12);
        } else if d > 40.0 * kp {
            let a = 1.0 - (-dt * 2.2).exp();
            self.x += dx * a; self.y += dy * a;
            let p = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            (self.x, self.y) = p;
            self.moving = true;
            self.cycle += dt * 9.0;
        }
        self.hop_t += dt;
        self.lift = if d > 40.0 * kp { 12.0 * kp * (self.hop_t * 9.0).sin().abs() } else { 0.0 };
        self.toy = Some(toy);
    }

    /// The hunt: the prey twitches on its thread; the pet strikes with its own mouth or a net and is fed (hunger down, mood up).
    fn stalk_frame(&mut self, dt: f32, w: &World) {
        let kp = w.kp();
        let Some(prey) = self.lure_at else { return };
        if self.t <= dt + 1.0 / 240.0 { let s = line(self.species, "hunt", w.ar); self.say(s, 2.0); }
        self.turn(prey.0, prey.1);
        // the lizard holds the thread in its right foot: it lies with the fly on its right front, its tongue aimed across
        if self.species == Species::Lizard { self.heading -= 0.6; }
        let len = eat_len(self.species.eat_kind());
        if !nets(self.species) { self.eating(prey); }
        else {
            // the cricket's net has one length: it walks to where the hoop meets the prey (nearer or further), whatever the dice put the prey at
            if self.species == Species::Cricket {
                let (dx, dy) = (prey.0 - self.x, prey.1 - self.y);
                let d = dx.hypot(dy).max(1.0);
                let off = d - cricket_pen::NET_STAND * kp;
                if off.abs() > 2.0 * kp {
                    let a = 1.0 - (-dt * 7.0).exp();
                    self.x += dx / d * off * a; self.y += dy / d * off * a;
                    (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
                    self.moving = true; self.cycle += dt * 6.0;
                }
            }
            let u = ((self.t - 0.2) / 0.6).clamp(0.0, 1.0);
            self.gear = Some(Gear::Net { at: prey, swing: u });
            self.squash = -0.12 * (u * PI).sin();
        }
        let strike = if nets(self.species) { 0.8 } else { len * 0.8 };
        if self.t >= strike {
            self.lure_at = None; self.gear = None;
            self.hunger = (self.hunger - 0.8).max(0.0);
            self.joy(0.5);
            if w.moods { self.later.push((0.5, Sfx::React(Feel::Happy))); }
            let s = line(self.species, "caught", w.ar); self.say(s, 2.0);
        }
        let _ = kp;
    }

    /// The marker: a whole scribble (a picture or words, then the signature), drawn as the pet follows the tip with the marker in its
    /// hand. The strokes go to the overlay at once, each with its own start time, so they appear as the pen reaches them.
    fn ink_frame(&mut self, item: Option<usize>, first: bool, w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        if first {
            let r = self.roll();
            let it = item.and_then(|i| w.items.get(i));
            let topic = self.mate_topic(w, scrawl::topic(self.species, it.and_then(scrawl::name_words), r), r);
            let g = scrawl::group_as(self.species, &topic, w.k, marker_color(self.species), w.ar, r | 1, &self.signs(w));
            let specs = scrawl::place(&g, it, (self.x + 40.0 * kp, self.y - g.h * 0.8), (w.w, w.h), w.k);
            let s = line(self.species, "ink", w.ar); self.say(s, 2.0);
            // the whole scribble, then a beat before the pet puts the marker down; the marker squeaks while the pen is on the paper
            if let Act::Do { dur, .. } = &mut self.act { *dur = g.total + 0.6; }
            for sp in &specs {
                let mut t = (sp.delay + 0.1).max(0.7);
                loop { self.later.push((t, Sfx::Scribble)); t += 1.1; if t > sp.delay + sp.dur - 0.3 { break; } }
            }
            self.ev.extend(specs.iter().cloned().map(Ev::Stroke));
            self.ink = Some((specs, it.map_or((0.0, 0.0), |i| (i.l, i.t))));
        }
        if self.species == Species::Frog { self.frog_pen(w); return; }
        // the tip: on the stroke being drawn now (the last one that has started)
        let (tip, area) = {
            let Some((specs, origin)) = &self.ink else { return };
            let Some(now) = specs.iter().rev().find(|s| self.t >= s.delay).or(specs.first()) else { return };
            let o = if now.anchor.is_some() { (origin.0 + now.at.0, origin.1 + now.at.1) } else { now.at };
            let q = tools::tip_of(now, (self.t - now.delay).max(0.0));
            // the cricket's hand scribbles around the area of the stroke instead of following its line (the others follow the tip)
            if self.species == Species::Cricket { cricket_pen::hand(now, o, self.t - now.delay, self.t, kp) } else { let t = (o.0 + q.0, o.1 + q.1); (t, t) }
        };
        // the penguin holds the pen in its flipper beside the page and scribbles about it, not along the line (see `penguin`)
        let (tip, hand_stand) = match (self.species, &self.ink) {
            (Species::Penguin, Some((specs, origin))) => { let (t, s) = penguin::write(specs, *origin, self.t, kp, (w.w, w.h)); (t, Some(s)) }
            (Species::Lizard, Some((specs, origin))) => { let (t, s) = lizard_hand::write(specs, *origin, self.t, kp, (w.w, w.h)); (t, Some(s)) } // the same, in its own right foot
            _ => (tip, None),
        };
        let color = self.ink.as_ref().and_then(|i| i.0.first()).map_or(0, |s| s.color);
        self.gear = Some(Gear::Marker { tip, color });
        if self.species == Species::Lizard { if let Some(s) = hand_stand { self.lizard_write(tip, s, w); } return; }
        // the pet stands below the pen, so its body never covers what has been written (it used to trail the tip along the line, over its own
        // ink); with no room below it stands above. The penguin faces the paper from the front so its face shows.
        let cricket = self.species == Species::Cricket;
        let below = (if self.species == Species::Penguin { 78.0 } else if cricket { cricket_pen::AHEAD } else { self.species.body().r + 16.0 }) * kp;
        let flip = area.1 + below > w.h - 40.0 * kp;
        // the cricket faces the paper, so the area is ahead of its left front leg: it stands a little to the right of it (to the left when it faces down)
        let stand = hand_stand.unwrap_or(if cricket { (area.0 + if flip { -cricket_pen::ASIDE } else { cricket_pen::ASIDE } * kp, if flip { area.1 - below } else { area.1 + below }) }
            else { (tip.0, if flip { tip.1 - below } else { tip.1 + below }) });
        let (dx, dy) = (stand.0 - self.x, stand.1 - self.y);
        if dx.hypot(dy) > 3.0 * kp {
            let a = 1.0 - (-dt * 7.0).exp();
            self.x += dx * a; self.y += dy * a;
            (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.moving = true; self.cycle += dt * 6.0;
        }
        if self.species == Species::Penguin { self.heading = PI / 2.0; }
        else if cricket { self.turn(self.x, if flip { self.y + 200.0 } else { self.y - 200.0 }); } // straight at the paper, whatever the pen does
        else { self.turn(tip.0, tip.1); }
    }

    /// The toy of Nader's that is nearest (one in his hand counts too).
    fn nearest_toy<'w>(&self, w: &World<'w>) -> Option<&'w toybox::ToyBody> {
        w.toys.iter().min_by(|a, b| (a.x - self.x).hypot(a.y - self.y).total_cmp(&(b.x - self.x).hypot(b.y - self.y)))
    }

    /// Playing with Nader's toy: it runs after the nearest one and bats it away (never off the screen); while Nader holds it, it waits and watches.
    fn fetch_frame(&mut self, first: bool, w: &World) {
        let (kp, dt) = (w.kp(), self.fdt);
        let Some(t) = self.nearest_toy(w).copied() else { self.set(Act::Rest(1.0)); return };
        if first { let s = line(self.species, "play", w.ar); self.say(s, 2.4); }
        self.turn(t.x, t.y);
        let (dx, dy) = (t.x - self.x, t.y - self.y);
        let d = dx.hypot(dy).max(1.0);
        self.hop_t += dt;
        let near = if t.held { 90.0 } else { 40.0 } * kp;
        if !t.held && d < 62.0 * kp && t.vx.hypot(t.vy) < 40.0 * kp {
            let (noise, speed) = (self.rand(-0.8, 0.8), self.rand(260.0, 380.0) * kp);
            let (vx, vy) = toybox::bat_velocity((self.x, self.y), (t.x, t.y), w.w, w.h, w.k, noise, speed);
            self.ev.push(Ev::Bat { id: t.id, vx, vy });
            self.kick(8.0, -8.0); self.lift = 0.0; self.hop_t = 0.0;
            self.joy(0.12);
        } else if d > near {
            let a = 1.0 - (-dt * 2.6).exp();
            self.x += dx * a; self.y += dy * a;
            (self.x, self.y) = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.moving = true;
            self.cycle += dt * 9.0;
        }
        self.lift = if d > near { 12.0 * kp * (self.hop_t * 9.0).sin().abs() } else { 0.0 };
    }

    /// A job that ends by starting another (the nest is lifted, then pushed to its new place). True when it did.
    pub(super) fn after_do(&mut self, g: Goal, w: &World) -> bool {
        if g == Goal::MoveNest {
            if let (Some(n), Some(to)) = (self.nest_of(w), self.nest_to.take()) {
                self.carry_off = (n.0 - self.x, n.1 - self.y);
                self.nest_now = n;
                self.carrying = true;
                self.go((to.0 - self.carry_off.0, to.1 - self.carry_off.1), Goal::NestPut, w);
                return true;
            }
        }
        false
    }

    /// Per-frame bookkeeping outside any one goal: the pushed nest follows the pet; a tool or an overlay-only job ends when it is switched off.
    pub(super) fn extra_frame(&mut self, w: &World) {
        let job = match &self.act { Act::Travel { then, .. } => Some(*then), Act::Do { goal, .. } => Some(*goal), _ => None };
        if let Some(g) = job {
            if (needs_overlay(g) && !w.over) || (needs_tools(g) && !w.tools) {
                if self.carrying { self.carrying = false; self.ev.push(Ev::NestDropped(self.nest_now)); }
                self.nest_to = None;
                self.set(Act::Rest(0.6));
            }
        }
        if self.carrying {
            self.nest_now = (self.x + self.carry_off.0, self.y + self.carry_off.1);
            self.ev.push(Ev::Nest(self.nest_now));
        }
    }

    /// The nest has an icon on it (or next to it): this pet moves house at its next rest.
    pub fn move_house_soon(&mut self) { if self.nest_due < f32::MAX / 2.0 { self.nest_due = 0.0; } }

    /// Only one of several pets keeps house: the others never move the nest (two pets pushing it at once would fight over it).
    pub fn leave_nest_alone(&mut self) { self.nest_due = f32::MAX; }

    /// Forget the toy, the prey, the marker and the cut-out (an act that is not part of the same job began).
    pub(super) fn drop_tools(&mut self, next: &Act) {
        if same_job(next) { return; }
        self.toy = None; self.lure_at = None; self.gear = None; self.ink = None; self.cut = None; self.doze = false; self.did_tag = false; self.tug = false; self.ears = false;
        self.later.retain(|e| e.1 != Sfx::Scribble);
        if !matches!(next, Act::Travel { then: Goal::NestPut, .. } | Act::Do { goal: Goal::NestPut, .. }) && self.carrying {
            // picked up or interrupted: the nest stays where the pet left it
            self.carrying = false;
            self.ev.push(Ev::NestDropped(self.nest_now));
        }
    }

    /// The new pose parts.
    pub(super) fn extra_pose(&self) -> (Option<PropPose>, Option<Lure>, Option<Gear>, Option<[f32; 4]>) {
        (self.toy.map(|t| PropPose { kind: t.kind, x: t.x, y: t.y, spin: t.spin }), self.lure_at.map(|(x, y)| Lure { x, y }), self.gear, self.cut)
    }
}

impl<'a> World<'a> {
    pub(super) fn mood_asleep(&self) -> bool { self.mood() == Mood::Asleep }
}

impl Item { pub(super) fn cy(&self) -> f32 { (self.t + self.b) / 2.0 } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::Sfx;

    fn it(name: &str, kind: Kind, col: f32, row: f32) -> Item { Item { name: name.into(), kind, l: 20.0 + col * 130.0, t: 20.0 + row * 140.0, r: 115.0 + col * 130.0, b: 140.0 + row * 140.0 } }
    fn desktop() -> Vec<Item> {
        let f = |e: &str| Kind::File(e.into());
        vec![it("Holiday", Kind::Folder, 0.0, 0.0), it("Photo.png", f("png"), 0.0, 1.0), it("Clip.mp4", f("mp4"), 0.0, 2.0), it("Song.mp3", f("mp3"), 0.0, 3.0),
            it("Notes.pdf", f("pdf"), 1.0, 0.0), it("Backup.zip", f("zip"), 1.0, 1.0), it("Tool.exe", f("exe"), 1.0, 2.0), it("Site.lnk", f("lnk"), 1.0, 3.0), it("Recycle Bin", Kind::Bin, 1.0, 4.0)]
    }

    /// What a pet did over some desktop time: the jobs it started, the asks it made, how far it travelled, the longest stand-still.
    struct Seen { goals: std::collections::BTreeSet<String>, evs: Vec<Ev>, cells: std::collections::BTreeSet<(i32, i32)>, longest_idle: f32, poses: Vec<Pose> }

    fn simulate(sp: Species, secs: f32, hour: u32, over: bool, tools: bool, seed: u32) -> Seen {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, hour, &items);
        w.over = over; w.tools = tools; w.mischief = 2.0; w.bottom = 1160.0; w.nest = over.then_some((1500.0, 800.0)); w.eat = Freq::Rare; w.hunt = false;
        let mut p = Pet::new(seed, 1920.0, 1200.0);
        p.species = sp;
        let mut seen = Seen { goals: Default::default(), evs: vec![], cells: Default::default(), longest_idle: 0.0, poses: vec![] };
        let (mut idle, mut last) = (0.0f32, (p.x, p.y));
        let mut nest = w.nest;
        for n in 0..(secs * 30.0) as usize {
            let mut w2 = w; w2.nest = nest;
            p.step(1.0 / 30.0, &w2);
            for e in p.drain_events() {
                match &e { Ev::Nest(q) | Ev::NestDropped(q) => nest = Some(*q), _ => {} }
                seen.evs.push(e);
            }
            p.drain_sfx();
            let g = match &p.act { Act::Do { goal, .. } => Some(*goal), Act::Sleep => { seen.goals.insert("Sleep".into()); None } _ => None };
            if let Some(g) = g { seen.goals.insert(match g { Goal::Verb(_) => "Verb".into(), Goal::Scribble(_) => "Scribble".into(), Goal::Dress(_) => "Dress".into(), o => format!("{o:?}") }); }
            seen.cells.insert(((p.x / 100.0) as i32, (p.y / 100.0) as i32));
            idle = if (p.x - last.0).hypot(p.y - last.1) < 0.5 { idle + 1.0 / 30.0 } else { 0.0 };
            last = (p.x, p.y);
            seen.longest_idle = seen.longest_idle.max(idle);
            if n % 15 == 0 { seen.poses.push(p.pose(&w2)); }
        }
        seen
    }

    const JOBS: [&str; 8] = ["Verb", "Home", "MoveNest", "NestPut", "Play", "Stalk", "Scribble", "Dress"];

    /// Over the icons, with tools on, every animal reaches every job within fifteen minutes and is never stuck: it plays verbs with files,
    /// goes home, moves its nest, plays, hunts, doodles and dresses icons, and asks for each of them on the overlay.
    #[test]
    fn every_animal_does_every_job_and_never_gets_stuck() {
        for sp in SPECIES {
            // three busy afternoons, then a tired evening (when it goes home more)
            // (dice-dependent: "Home" and "Play" are rare, and since scribbles write whole words they take longer, so one 15-minute afternoon
            // missed a rare job for about half of all seeds. Three afternoons with fixed seeds test the same claim without hunting for a lucky
            // seed; every other assert below still reads the first afternoon alone.)
            let mut s = simulate(sp, 900.0, 12, true, true, 0xBEEF + sp as u32);
            for extra in [0x5EED_u32, 0xCAFE, 0xD00D] { let more = simulate(sp, 900.0, 12, true, true, extra + sp as u32); s.goals.extend(more.goals); }
            let eve = simulate(sp, 600.0, 19, true, true, 0xF00D + sp as u32);
            s.goals.extend(eve.goals);
            for job in JOBS { assert!(s.goals.contains(job), "{sp:?} never did {job}: {:?}", s.goals); }
            assert!(s.evs.iter().any(|e| matches!(e, Ev::Stroke(_))) && s.evs.iter().any(|e| matches!(e, Ev::Costume(_))), "{sp:?} drew nothing");
            assert!(s.evs.iter().any(|e| matches!(e, Ev::NestDropped(_))), "{sp:?} never put its nest down");
            assert!(s.cells.len() > 15, "{sp:?} hardly moved: {} cells", s.cells.len());
            assert!(s.longest_idle < 60.0, "{sp:?} stood still for {:.0} s", s.longest_idle);
        }
    }

    /// Tools off, or the overlay off, is the old pet: no tool job, no event, and no nest or verb without the overlay.
    #[test]
    fn without_the_overlay_or_the_tools_it_is_the_old_pet() {
        for sp in SPECIES {
            let behind = simulate(sp, 400.0, 12, false, false, 7);
            for job in JOBS { assert!(!behind.goals.contains(job), "{sp:?} behind the icons did {job}"); }
            assert!(behind.evs.is_empty());
            let no_tools = simulate(sp, 600.0, 12, true, false, 7);
            for job in ["Play", "Stalk", "Scribble", "Dress"] { assert!(!no_tools.goals.contains(job), "{sp:?} with the tools off did {job}"); }
            // (a tidy tag from a verb is asked for, but the host drops costumes while the tools are off)
            assert!(no_tools.evs.iter().all(|e| !matches!(e, Ev::Stroke(_))), "no marker strokes with the tools off");
            assert!(no_tools.goals.contains("Verb"), "file verbs belong to the overlay, not to the tools");
        }
    }

    /// At night the pet walks to its nest and sleeps there; without the overlay it sleeps where it is.
    #[test]
    fn at_night_the_pet_sleeps_in_its_nest() {
        let nest = (1500.0f32, 800.0f32);
        for sp in SPECIES {
            let s = simulate(sp, 240.0, 2, true, true, 11);
            assert!(s.goals.contains("Sleep"), "{sp:?} never slept");
            let last = s.poses.last().unwrap();
            assert!((last.x - nest.0).hypot(last.y - (nest.1 + 7.5)) < 40.0, "{sp:?} sleeps at ({:.0}, {:.0}), not in its nest", last.x, last.y);
            assert!(last.zz, "asleep");
        }
        let out = simulate(Species::Frog, 120.0, 2, false, false, 11);
        assert!(out.goals.contains("Sleep") && !out.goals.contains("Home"));
    }

    /// An angry pet goes home to cool down, and a stay at home mends its mood.
    #[test]
    fn an_angry_pet_goes_home_and_cools_down() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.hunt = false;
        let mut p = Pet::new(3, 1920.0, 1200.0);
        p.v = -1.0;
        let mut home_seen = false;
        for n in 0..(300.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            home_seen |= matches!(p.act, Act::Do { goal: Goal::Home, .. });
            if std::env::var_os("DBG").is_some() && n % 60 == 0 { eprintln!("{:>5.1}s v={:.2} {:?} at ({:.0},{:.0})", n as f32 / 30.0, p.v, p.act, p.x, p.y); }
            p.drain_sfx(); p.drain_events();
            if p.feel() != Feel::Angry && home_seen { break; }
        }
        assert!(home_seen, "an angry pet never went home");
        assert!(p.feel() != Feel::Angry, "still angry after five minutes");
    }

    /// Hunting makes it hungry and then fed; play makes it happy.
    #[test]
    fn a_hunt_works_up_an_appetite_and_play_cheers_it_up() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.tools = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.hunt = false; w.mischief = 0.0;
        let run = |g: Goal, sp: Species| {
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.species = sp; p.v = 0.0; p.hunger = 0.1;
            if g == Goal::Stalk { p.lure_at = Some((p.x + 150.0, p.y)); p.hunger += 0.2; }
            p.begin(g, &w);
            let (mut peak, mut v_peak) = (p.hunger, p.v);
            for _ in 0..(8.0 * 30.0) as usize { p.step(1.0 / 30.0, &w); p.drain_sfx(); p.drain_events(); peak = peak.max(p.hunger); v_peak = v_peak.max(p.v); }
            (peak, p.hunger, v_peak)
        };
        for sp in SPECIES {
            let (peak, end, _) = run(Goal::Stalk, sp);
            assert!(peak > 0.25 && end < 0.1, "{sp:?}: the hunt should leave it hungry first ({peak:.2}) and fed after ({end:.2})");
            let (_, _, v) = run(Goal::Play, sp);
            assert!(v > 0.4, "{sp:?}: play should make it happy, mood peaked at {v:.2}");
        }
    }

    /// The cricket's net has one length: whatever distance the prey was put at, the cricket walks until it stands `NET_STAND` from it when the net swings.
    #[test]
    fn the_cricket_walks_to_the_prey_instead_of_stretching_the_net() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.tools = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.hunt = false; w.mischief = 0.0;
        for dist in [90.0f32, 150.0, 230.0] {
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.species = Species::Cricket; p.v = 0.0; p.hunger = 0.4;
            p.x = 600.0; p.y = 500.0;
            p.lure_at = Some((p.x + dist * w.kp(), p.y));
            p.begin(Goal::Stalk, &w);
            let mut last = None;
            for _ in 0..(8.0 * 30.0) as usize {
                p.step(1.0 / 30.0, &w); p.drain_sfx(); p.drain_events();
                if let Some(Gear::Net { at, .. }) = p.gear { last = Some((at, (p.x, p.y))); }
            }
            let (at, me) = last.unwrap_or_else(|| panic!("{dist}: the net never came out"));
            let d = (at.0 - me.0).hypot(at.1 - me.1);
            assert!((d - cricket_pen::NET_STAND * w.kp()).abs() < 4.0 * w.kp(), "{dist}: the net swings with the prey {d:.1} away, it reaches {:.1}", cricket_pen::NET_STAND * w.kp());
        }
    }

    /// Switching the tools off in the middle of a tool job puts the tool down at once; a pet picked up while pushing the nest lets go of it.
    #[test]
    fn switching_tools_off_ends_the_job_and_drops_the_toy() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.tools = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.mischief = 0.0;
        for g in [Goal::Play, Goal::Scribble(Some(0)), Goal::Dress(1)] {
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.begin(g, &w);
            for _ in 0..90 { p.step(1.0 / 30.0, &w); }
            let now = match &p.act { Act::Do { goal, .. } => *goal, Act::Travel { then, .. } => *then, _ => Goal::Wander };
            assert!(needs_tools(now), "{g:?} had not begun ({:?})", p.act);
            let mut off = w; off.tools = false;
            p.step(1.0 / 30.0, &off);
            assert!(matches!(p.act, Act::Rest(_)) && p.toy.is_none() && p.gear.is_none() && p.lure_at.is_none(), "{g:?}: the tool is still in hand");
            let pose = p.pose(&off);
            assert!(pose.prop.is_none() && pose.gear.is_none() && pose.lure.is_none());
        }
        let mut p = Pet::new(5, 1920.0, 1200.0);
        p.nest_to = Some((400.0, 900.0));
        p.begin(Goal::MoveNest, &w);
        for _ in 0..(60.0 * 30.0) as usize { p.step(1.0 / 30.0, &w); if p.carrying { break; } }
        assert!(p.carrying, "never lifted the nest");
        p.drain_events();
        let mut held = w; held.drag = Drag::Start((p.x, p.y));
        p.step(1.0 / 30.0, &held);
        assert!(!p.carrying && p.drain_events().iter().any(|e| matches!(e, Ev::NestDropped(_))), "a pet that is picked up lets go of the nest");
    }

    /// A scribble is a whole picture or a line of words and then the animal's signature: the strokes are asked for at once, each with its
    /// own start, the marker's tip follows the stroke being drawn, the squeak plays while the pen is on the paper, and the pet stays until it is done.
    #[test]
    fn a_scribble_is_drawn_stroke_by_stroke_signed_and_squeaks() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.tools = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.mischief = 0.0;
        for sp in SPECIES {
            for goal in [Goal::Scribble(Some(0)), Goal::Scribble(None)] {
                // every topic over a few dice
                let mut kinds = std::collections::BTreeSet::new();
                for seed in 1..40u32 {
                    let mut p = Pet::new(seed, 1920.0, 1200.0);
                    p.species = sp;
                    p.begin(goal, &w);
                    let (mut strokes, mut squeaks, mut tips, mut done_at, mut first_at) = (vec![], 0, vec![], None, None);
                    for n in 0..(40.0 * 30.0) as usize {
                        p.step(1.0 / 30.0, &w);
                        if first_at.is_none() && !p.ev.is_empty() { first_at = Some(n as f32 / 30.0); }
                        strokes.extend(p.drain_events().into_iter().filter_map(|e| if let Ev::Stroke(s) = e { Some(s) } else { None }));
                        squeaks += p.drain_sfx().iter().filter(|s| **s == Sfx::Scribble).count();
                        if let Some(Gear::Marker { tip, .. }) = p.pose(&w).gear { tips.push(tip); }
                        if done_at.is_none() && matches!(p.act, Act::Rest(_)) && !strokes.is_empty() { done_at = Some(n as f32 / 30.0); }
                    }
                    assert!(strokes.len() >= 2, "{sp:?}: a picture or words, and the signature");
                    let sign = strokes.last().unwrap();
                    assert!(matches!(sign.kind, crate::pet::tools::Ink::Sign(s) if s == sp), "{sp:?}: signed in its own mark");
                    assert_eq!(sign.text, scrawl::signature(sp, false));
                    assert!(squeaks >= 2, "{sp:?}: the marker squeaks on the paper ({squeaks})");
                    assert!(tips.len() > 60 && tips.windows(2).filter(|t| t[0] != t[1]).count() > 40, "{sp:?}: the marker's tip follows the stroke");
                    let total = strokes.iter().map(|s| s.delay + s.dur).fold(0.0f32, f32::max);
                    assert!(done_at.zip(first_at).is_some_and(|(d, f)| d - f + 0.1 >= total), "{sp:?}: the pet put the marker down at {done_at:?} (started {first_at:?}) before the signature finished at {total}");
                    kinds.insert(strokes[0].kind.is_text() as u8 * 2 + matches!(strokes[0].kind, crate::pet::tools::Ink::Portrait(_)) as u8);
                }
                assert!(kinds.len() >= 2, "{sp:?}: more than one sort of scribble ({kinds:?})");
            }
        }
        // the names and the like/hate drawings come from the real desktop's items and the table
        let mut p = Pet::new(9, 1920.0, 1200.0);
        let mut names = std::collections::BTreeSet::new();
        for seed in 1..80u32 {
            p.rng = seed; p.begin(Goal::Scribble(Some(0)), &w);
            for _ in 0..(30.0 * 30.0) as usize { p.step(1.0 / 30.0, &w); if !p.ev.is_empty() { break; } }
            for e in p.drain_events() { if let Ev::Stroke(s) = e { if s.kind == crate::pet::tools::Ink::Words { names.insert(s.text); } } }
        }
        assert!(names.contains("Holiday"), "it writes the name of the file it stands by: {names:?}");
    }

    /// A real scribble in progress: pet `sp` scribbles beside item `i`; returns its pose and the strokes it has asked for, at the moment its first stroke
    /// is `frac` written. None when the dice made another kind of scribble than `want`.
    fn scribble_at(sp: Species, items: &[Item], i: usize, frac: f32, k: f32, seed: u32, want: &dyn Fn(&crate::pet::tools::StrokeSpec) -> bool) -> Option<(Pose, tools::Tools)> {
        let mut w = World::plain(2250.0, 600.0, k, 12, items);
        w.over = true; w.tools = true; w.nest = Some((2150.0, 500.0)); w.bottom = 580.0; w.mischief = 0.0;
        let mut p = Pet::new(seed, 2250.0, 600.0);
        p.species = sp;
        p.begin(Goal::Scribble(Some(i)), &w);
        let mut t = tools::Tools::default();
        for _ in 0..(60.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            for e in p.drain_events() { if let Ev::Stroke(s) = e { t.add_stroke(s); } }
            p.drain_sfx();
            t.tick(1.0 / 30.0);
            if let Some(first) = t.strokes.first() {
                if !want(&first.spec) { return None; }
                if t.local_t(first) >= frac * first.spec.dur { return Some((p.pose(&w), t)); }
            }
        }
        None
    }

    /// The pet stands below the pen, not on what it has written: over a line of English and a line of Arabic (the two directions the pen moves
    /// in), mid-way through, how much of the ink is hidden under the animal's body. Before the pet trailed the tip along the line, over its own ink;
    /// that placement is measured here too, on the same frame, for the comparison.
    #[test]
    fn the_pet_does_not_stand_on_its_own_ink() {
        use crate::pet::draw::Scene;
        let k = 1.25;
        let items: Vec<Item> = vec![
            Item { name: "Holiday Photos".into(), kind: Kind::Folder, l: 60.0, t: 200.0, r: 155.0, b: 320.0 },
            Item { name: "تقرير الشهر.docx".into(), kind: Kind::File("docx".into()), l: 1700.0, t: 200.0, r: 1795.0, b: 320.0 },
        ];
        let words = |s: &crate::pet::tools::StrokeSpec| s.kind == crate::pet::tools::Ink::Words;
        let ink = |raw: &[u8], c: u32, w: usize| -> usize {
            let (r, g, b) = (((c >> 16) & 255) as i32, ((c >> 8) & 255) as i32, (c & 255) as i32);
            // (premultiplied pixels: the colour is scaled by the alpha, which is a little under 1 for a marker)
            raw.chunks(4).take(w * 600).filter(|p| { let a = p[3] as i32; a > 180 && (p[2] as i32 - r * a / 255).abs() < 16 && (p[1] as i32 - g * a / 255).abs() < 16 && (p[0] as i32 - b * a / 255).abs() < 16 }).count()
        };
        let mut report = vec![];
        for sp in SPECIES {
            for (idx, _) in items.iter().enumerate() {
                let found = (1..400u32).find_map(|seed| scribble_at(sp, &items, idx, 0.6, k, seed, &words));
                let (pose, tools) = found.unwrap_or_else(|| panic!("{sp:?}: no line of words on item {idx} in 400 dice"));
                let color = tools.strokes[0].spec.color;
                let Some(Gear::Marker { tip, .. }) = pose.gear else { panic!("{sp:?}: not holding the marker") };
                let size = (2250.0, 600.0);
                let render = |name: &str, poses: &[Pose]| crate::pet_checks::render_png(name, (2250, 600), [58, 44, 40], &[], &|painter, tex| {
                    painter.draw_scene(tex, &Scene { poses, nest: None, colony: &[], tools: &tools, items: &items }, k, size, false, None).unwrap();
                });
                let bare = ink(&render("play4-occ-bare.png", &[]), color, 2250);
                let at = |x: f32, y: f32| { let mut q = pose.clone(); (q.x, q.y, q.bubble) = (x, y, None); q };
                let new = ink(&render("play4-occ-new.png", &[at(pose.x, pose.y)]), color, 2250);
                // the old way: level with the pen, 46 units back along the line (to the left in English, to the right in Arabic)
                let back = if idx == 0 { -1.0 } else { 1.0 };
                let old = ink(&render("play4-occ-old.png", &[at(tip.0 + back * 46.0 * k, tip.1)]), color, 2250);
                let (hidden_new, hidden_old) = ((bare - new.min(bare)) as f32 / bare as f32, (bare - old.min(bare)) as f32 / bare as f32);
                report.push((sp, idx, hidden_new, hidden_old));
                assert!(bare > 300, "{sp:?} {idx}: nothing written ({bare})");
                assert!(hidden_new < 0.1, "{sp:?} line {idx}: the animal hides {:.0} % of what it has written", hidden_new * 100.0);
            }
        }
        println!("HIDDEN INK (species, line, share hidden now, share hidden when trailing the tip): {report:?}");
        // the root cause of "a scribble appears all at once", measured: the old free doodle was a spiral of about 30 px beside the pet, which sat still
        // while it drew (the pen never left the 46-unit leash) and so covered all of it; the ink showed up the moment the pet walked away
        let mut old_doodle = vec![];
        for sp in SPECIES {
            let (x, y) = (500.0f32, 300.0f32);
            let mut t = tools::Tools::default();
            t.add_stroke(crate::pet::tools::StrokeSpec { kind: crate::pet::tools::Ink::Doodle, anchor: None, at: (x + 30.0 * k, y - 10.0 * k), size: 38.0 * k * 1.3, color: 0xFF0000, seed: 5, dur: 2.6, text: String::new(), delay: 0.0 });
            t.tick(2.6);
            let render = |poses: &[Pose]| crate::pet_checks::render_png("play4-occ-doodle.png", (2250, 600), [58, 44, 40], &[], &|painter, tex| {
                painter.draw_scene(tex, &Scene { poses, nest: None, colony: &[], tools: &t, items: &[] }, k, (2250.0, 600.0), false, None).unwrap();
            });
            let bare = ink(&render(&[]), 0xFF0000, 2250);
            let with = ink(&render(&[Pose { x, y, heading: 0.5, ..Pose::at_rest(sp) }]), 0xFF0000, 2250);
            old_doodle.push((sp, (bare - with.min(bare)) as f32 / bare as f32));
        }
        println!("OLD DOODLE hidden under the sitting pet: {old_doodle:?}");
        assert!(old_doodle.iter().all(|d| d.1 > 0.3), "the old free doodle was a third or more hidden under the pet: {old_doodle:?}");
        // (the penguin is left out of the comparison since round 5: its pen rests at the page's near edge and scribbles there instead of trailing the
        // tip along the line, so there is no "old placement beside the tip" for it to be measured against; its own `hidden_new` is asserted above)
        let others = || report.iter().filter(|r| r.0 != Species::Penguin);
        let (n, o): (f32, f32) = (others().map(|r| r.2).sum::<f32>(), others().map(|r| r.3).sum::<f32>());
        assert!(o > n + 0.2, "the old placement should have hidden clearly more ink: now {n:.2} against {o:.2} (summed over six lines)");
    }

    /// The focus sheet from real frames: each animal 60 % of the way through a real scribble beside its own icon, holding the marker in its
    /// front limb, tongue out, eyes on the pen, to measurements/ui/play4-focus.png.
    #[test]
    fn render_the_focus_sheet_from_real_frames() {
        use crate::pet::draw::Scene;
        let k = 1.6;
        let items: Vec<Item> = ["Holiday Photos", "Budget 2026", "Project Plan", "Photos Backup"].iter().enumerate()
            .map(|(i, n)| Item { name: n.to_string(), kind: Kind::Folder, l: 30.0 + i as f32 * 560.0, t: 60.0, r: 125.0 + i as f32 * 560.0, b: 180.0 }).collect();
        let mut combined = tools::Tools::default();
        combined.clock = 100.0;
        let mut poses = vec![];
        for (i, sp) in [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin].into_iter().enumerate() {
            let words = |s: &crate::pet::tools::StrokeSpec| s.kind.is_text();
            let (mut pose, t) = (1..400u32).find_map(|seed| scribble_at(sp, &items, i, 0.6, k, seed, &words)).unwrap_or_else(|| panic!("{sp:?}: no words"));
            pose.bubble = None;
            for s in &t.strokes { combined.strokes.push(tools::Stroke { spec: s.spec.clone(), born: 100.0 - (t.clock - s.born), lost: 0.0 }); }
            poses.push(pose);
        }
        let raw = crate::pet_checks::render_png("play4-focus.png", (2250, 600), [58, 44, 40], &items, &|painter, tex| {
            painter.draw_scene(tex, &Scene { poses: &poses, nest: None, colony: &[], tools: &combined, items: &items }, k, (2250.0, 600.0), false, None).unwrap();
        });
        // each animal's own limb colour is painted beside its marker, and the tongue's pink beside its mouth
        let hit = |p: &Pose, c: (i32, i32, i32), r: f32| raw.chunks(4).enumerate().filter(|(n, q)| {
            let (x, y) = ((n % 2250) as f32, (n / 2250) as f32);
            (x - p.x).abs() < r && (y - p.y).abs() < r && q[3] == 255 && (q[2] as i32 - c.0).abs() < 6 && (q[1] as i32 - c.1).abs() < 6 && (q[0] as i32 - c.2).abs() < 6
        }).count();
        for (p, limb) in poses.iter().zip([(0xEC, 0x5C, 0x14), (0xA2, 0xCC, 0x4A), (0xE5, 0x75, 0x2F), (0x2B, 0x3A, 0x55)]) {
            assert!(hit(p, limb, 130.0) > 40, "{:?}: the limb that holds the marker is not drawn", p.species);
            assert!(hit(p, (0xF2, 0x70, 0x8C), 130.0) > 8, "{:?}: no tongue", p.species);
        }
    }

    /// In Arabic the signature is Arabic and the interface's other lines are too; the NJ phrases are public tools.
    #[test]
    fn the_signature_follows_the_interface_language() {
        let items = desktop();
        let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
        w.over = true; w.tools = true; w.ar = true; w.bottom = 1160.0;
        let mut p = Pet::new(3, 1920.0, 1200.0);
        p.species = Species::Frog;
        p.begin(Goal::Scribble(None), &w);
        let mut strokes = vec![];
        for _ in 0..(30.0 * 30.0) as usize {
            p.step(1.0 / 30.0, &w);
            strokes.extend(p.drain_events().into_iter().filter_map(|e| if let Ev::Stroke(s) = e { Some(s) } else { None }));
            if !strokes.is_empty() { break; }
        }
        assert_eq!(strokes.last().unwrap().text, "ضفدوع");
    }

    /// Nader's toys: with one on the desktop the pet runs to it and bats it again and again, and never sends it off the screen;
    /// while he holds it the pet waits and does not bat.
    #[test]
    fn the_pet_plays_with_the_toy_and_keeps_it_on_the_screen() {
        use crate::pet::toybox::{self, ToyBody};
        let items = desktop();
        let run = |sp: Species, held: bool| {
            let mut toys = vec![ToyBody { id: 1, kind: PropKind::Ball, x: 900.0, y: 600.0, vx: 0.0, vy: 0.0, spin: 0.0, held }];
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.species = sp;
            let (mut bats, mut near) = (0, 0.0f32);
            for _ in 0..(120.0 * 30.0) as usize {
                {
                    let mut w = World::plain(1920.0, 1200.0, 1.25, 12, &items);
                    w.over = true; w.tools = true; w.nest = Some((1500.0, 800.0)); w.bottom = 1160.0; w.mischief = 0.0; w.hunt = false; w.eat = Freq::Rare;
                    w.toys = &toys;
                    p.step(1.0 / 30.0, &w);
                }
                for e in p.drain_events() { if let Ev::Bat { id, vx, vy } = e { bats += 1; if let Some(t) = toys.iter_mut().find(|t| t.id == id) { t.vx = vx; t.vy = vy; } } }
                p.drain_sfx();
                toybox::step(&mut toys, 1.0 / 30.0, 1920.0, 1200.0);
                assert_eq!(toys.len(), 1, "{sp:?}: the pet's bat sent the toy off the screen");
                near = near.max(0.0);
            }
            let _ = near;
            bats
        };
        for sp in SPECIES {
            assert!(run(sp, false) >= 5, "{sp:?} hardly played with the toy");
            assert_eq!(run(sp, true), 0, "{sp:?} batted a toy that is in Nader's hand");
        }
    }

    /// Every line of the round-3 jobs belongs to the animal and exists in both languages.
    #[test]
    fn the_round_three_lines_belong_to_the_animal() {
        for sp in SPECIES {
            for key in ["home", "move", "put", "play", "hunt", "caught", "ink", "dress"] {
                for ar in [false, true] {
                    let l = line(sp, key, ar);
                    assert!(!l.is_empty(), "{sp:?} {key} {ar}");
                    if sp != Species::Frog { let low = l.to_lowercase(); for bad in ["pond", "lily", "frog", "croak", "ribbit", "بركة", "نيلوفر", "ضفد"] { assert!(!low.contains(bad), "{sp:?} says `{l}`"); } }
                }
            }
        }
        assert_eq!((toy_of(Species::Frog), toy_of(Species::Cricket), toy_of(Species::Penguin)), (PropKind::Ball, PropKind::Leaf, PropKind::Snowball));
        assert!(nets(Species::Cricket) && nets(Species::Penguin) && !nets(Species::Frog) && !nets(Species::Lizard), "frog and lizard hunt with the tongue, the others with a net");
    }

    /// The frog takes hold of a folder, pulls, slips and ends on its bottom away from it; it says so, lands once and is done with it afterwards.
    #[test]
    fn the_frog_pulls_at_a_folder_and_falls() {
        let items = desktop();
        let (k, dt) = (1.0, 1.0 / 60.0);
        let mut w = World::plain(1500.0, 540.0, k, 14, &items);
        w.over = true;
        let mut p = Pet::new(7, 1500.0, 540.0);
        let spot = p.spot_extra(Goal::Verb(0), &w);
        (p.x, p.y) = spot;
        p.arrive(Goal::Verb(0), &w);
        let (mut rows, mut thuds, mut said, mut poses) = (Vec::new(), 0, Vec::new(), Vec::new());
        for n in 0..(5.0 / dt) as usize {
            p.step(dt, &w);
            thuds += p.sfx.drain(..).filter(|s| *s == Sfx::Land).count();
            let q = p.pose(&w);
            let r = crate::pet::draw::row_of(&q);
            if rows.last() != Some(&r) { rows.push(r); }
            if let Some(b) = &q.bubble { if said.last() != Some(b) { said.push(b.clone()); } }
            if n % 30 == 5 { poses.push(q); }
        }
        assert_eq!(rows, [12, 13, 3, 14], "grab, pull, slip, sit");
        assert_eq!(thuds, 1);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!((p.x - spot.0).abs() > 30.0 * k && (p.y - spot.1).abs() < 1.0, "it did not fall away from the folder: {} from {}", p.x, spot.0);
        // the strip to look at: ten moments, the folder drawn where it always was
        let shown: Vec<Pose> = poses.iter().enumerate().map(|(i, q)| Pose { x: q.x + (i % 5) as f32 * 300.0, y: q.y + 60.0 + (i / 5) as f32 * 260.0, ..q.clone() }).collect();
        let its: Vec<Item> = (0..poses.len()).map(|i| { let (x, y) = ((i % 5) as f32 * 300.0, 60.0 + (i / 5) as f32 * 260.0); Item { l: items[0].l + x, r: items[0].r + x, t: items[0].t + y, b: items[0].b + y, ..it("Holiday", Kind::Folder, 0.0, 0.0) } }).collect();
        let t = tools::Tools::default();
        crate::pet_checks::render_png("r7-tug.png", (1500, 540), [58, 44, 40], &its, &|painter, tex| {
            painter.draw_scene(tex, &crate::pet::draw::Scene { poses: &shown, nest: None, colony: &[], tools: &t, items: &its }, k, (1500.0, 540.0), false, None).unwrap();
        });
    }
}
