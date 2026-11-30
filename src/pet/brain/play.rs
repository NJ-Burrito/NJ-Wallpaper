//! Round 3 of the pet's mind: what it does with each kind of file (`verbs`), its nest, and its tools (play, hunt, markers, costumes).
//! A child of `brain` so it shares the pet's private state. Everything is pretend: the pet only moves, talks and asks for pictures
//! on the overlay (`Ev`); the host turns those into strokes and costumes and tracks them for "back to normal".
use super::*;
use crate::pet::tools::{self, Cost, CostumeSpec, Ink, StrokeSpec};
use crate::pet::verbs::{self, Stand};

/// What the pet asks the host to put on the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    /// The nest, pushed or carried by the pet, is here now.
    Nest((f32, f32)),
    /// The pet put the nest down: this is its new home (stored by the host).
    NestDropped((f32, f32)),
    Stroke(StrokeSpec),
    Costume(CostumeSpec),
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
pub fn needs_overlay(g: Goal) -> bool { matches!(g, Goal::Verb(_) | Goal::Home | Goal::MoveNest | Goal::NestPut | Goal::Play | Goal::Stalk | Goal::Scribble(_) | Goal::Dress(_)) }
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
            (if !nest { 0 } else if m == Mood::Active { 3 } else { 14 }, Goal::Home),
            (if nest { 4 } else { 0 }, Goal::MoveNest),
            (t(14.0), Goal::Play),
            (t(10.0), Goal::Stalk),
            (t(14.0), Goal::Scribble(if any_items.is_empty() || r2 % 3 == 0 { None } else { Some(pick_of(&any_items, r2 / 3)) })),
            (if any_items.is_empty() { 0 } else { t(10.0) }, Goal::Dress(if any_items.is_empty() { 0 } else { pick_of(&any_items, r2 / 5) })),
        ];
        let total: u32 = table.iter().map(|e| e.0).sum();
        if total == 0 { return None; }
        let mut x = self.roll() % total;
        let g = table.iter().find(|e| if x < e.0 { true } else { x -= e.0; false })?.1;
        if needs_tools(g) { self.tool_cool = 18.0 / mis.max(0.25); }
        match g {
            Goal::MoveNest => {
                let nest = self.nest_of(w)?;
                let mut roll = || self.roll();
                let to = tools::free_spot(items, w.w, w.h, w.k, w.bottom, &[nest], &mut roll);
                self.nest_to = Some(to);
            }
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
                    _ => beside(it),
                },
                None => (self.x, self.y),
            },
            Goal::Home => self.nest_of(w).map(|n| (n.0, n.1 + 6.0 * k)).unwrap_or((self.x, self.y)),
            Goal::MoveNest => match (self.nest_of(w), self.nest_to) {
                (Some(n), Some(to)) => { let (dx, dy) = (to.0 - n.0, to.1 - n.1); let d = dx.hypot(dy).max(1.0); (n.0 - dx / d * 58.0 * w.kp(), n.1 - dy / d * 58.0 * w.kp()) }
                _ => (self.x, self.y),
            },
            Goal::Stalk => match self.lure_at {
                Some((lx, ly)) => (lx - (lx - self.x).signum() * self.species.food_gap().min(48.0) * w.kp(), ly + 14.0 * k),
                None => (self.x, self.y),
            },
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
            Goal::Scribble(_) => 3.2, Goal::Dress(_) => 2.8,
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
        let len = eat_len(self.species.eat_kind());
        if !nets(self.species) { self.eating(prey); }
        else {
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

    /// The marker: one stroke, drawn as the pet follows its tip with the marker in hand.
    fn ink_frame(&mut self, item: Option<usize>, first: bool, w: &World) {
        let kp = w.kp();
        if first {
            let r = self.roll();
            let kind = [Ink::Doodle, Ink::Heart, Ink::Foot, Ink::Squiggle][(r % 4) as usize];
            let color = if kind == Ink::Heart { 0xE8506E } else { marker_color(self.species) };
            let it = item.and_then(|i| w.items.get(i));
            let size = 38.0 * w.k;
            let spec = match it {
                // on an icon: around it, anchored to it by name
                Some(it) => {
                    let (iw, ih) = (it.r - it.l, it.b - it.t);
                    let at = match kind { Ink::Heart => (iw * 0.5, -size * 0.2), Ink::Squiggle => (iw * 0.05, ih + 10.0 * w.k), Ink::Foot => (-size * 0.2, ih * 0.9), Ink::Doodle => (iw + size * 0.7, ih * 0.4) };
                    StrokeSpec { kind, anchor: Some(it.name.clone()), at, size, color, seed: r | 1, dur: 2.6 }
                }
                None => StrokeSpec { kind, anchor: None, at: (self.x + 30.0 * kp, self.y - 10.0 * kp), size: size * 1.3, color, seed: r | 1, dur: 2.6 },
            };
            let s = line(self.species, "ink", w.ar); self.say(s, 2.0);
            self.ink = Some((spec.clone(), it.map_or((0.0, 0.0), |i| (i.l, i.t))));
            self.ev.push(Ev::Stroke(spec));
        }
        let Some((spec, origin)) = self.ink.clone() else { return };
        let o = if spec.anchor.is_some() { (origin.0 + spec.at.0, origin.1 + spec.at.1) } else { spec.at };
        let pts = tools::stroke_points(&spec);
        let n = tools::revealed(pts.len(), self.t, spec.dur).max(1).min(pts.len());
        let tip = (o.0 + pts[n - 1].0, o.1 + pts[n - 1].1);
        self.gear = Some(Gear::Marker { tip, color: spec.color });
        // the pet trails the tip a little and faces it
        let (dx, dy) = (tip.0 - self.x, tip.1 - self.y);
        let d = dx.hypot(dy).max(1.0);
        if d > 46.0 * kp { let a = 1.0 - (-0.016f32 * 60.0 * 2.0).exp(); self.x += dx / d * (d - 46.0 * kp) * a; self.y += dy / d * (d - 46.0 * kp) * a; }
        self.turn(tip.0, tip.1);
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
            if (needs_overlay(g) && !w.over) || (needs_tools(g) && !w.tools) { self.carrying = false; self.nest_to = None; self.set(Act::Rest(0.6)); }
        }
        if self.carrying {
            self.nest_now = (self.x + self.carry_off.0, self.y + self.carry_off.1);
            self.ev.push(Ev::Nest(self.nest_now));
        }
    }

    /// Forget the toy, the prey, the marker and the cut-out (an act that is not part of the same job began).
    pub(super) fn drop_tools(&mut self, next: &Act) {
        if same_job(next) { return; }
        self.toy = None; self.lure_at = None; self.gear = None; self.ink = None; self.cut = None; self.doze = false; self.did_tag = false;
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
