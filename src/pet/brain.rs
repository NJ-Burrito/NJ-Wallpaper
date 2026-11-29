//! The pet's mind: mood, hunger, what to do next, where to hop. Pure: time, hour and dice come in
//! as arguments, so every rule is testable. Positions are backbuffer pixels; `k` = pixels per
//! logical (96-dpi) unit.
use super::icons::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood { Sleepy, Active, Tired, Asleep }

/// 06–10 sleepy, 10–18 active, 18–23 tired, 23–06 asleep.
pub fn mood(hour: u32) -> Mood {
    match hour { 6..=9 => Mood::Sleepy, 10..=17 => Mood::Active, 18..=22 => Mood::Tired, _ => Mood::Asleep }
}

/// The animal on the desktop. Each has its own way of moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species { Frog, Penguin, Lizard, Cricket }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gait {
    /// Sit, crouch, leap at 45° on a ballistic arc (range d: apex d/4, air time √(2d/g)), land, pause.
    /// `max` = longest leap in logical units.
    Leap { max: f32 },
    /// Short fast runs with a freeze between them; never leaves the ground.
    Scurry { speed: f32 },
    /// Slow side-to-side walk.
    Waddle { speed: f32 },
}

/// Gravity in logical units per s².
pub const G: f32 = 900.0;
/// Height of the on-the-spot jump when clicked.
pub const JUMP: f32 = 30.0;

/// One place for the sizes the brain, the hit test and the drawing all need (logical units):
/// `r` = half-width on the ground, `top` = top of the head above the feet when sitting.
pub struct Body { pub r: f32, pub top: f32, pub gait: Gait }

impl Species {
    pub fn body(self) -> Body {
        match self {
            Species::Frog => Body { r: 36.0, top: 48.0, gait: Gait::Leap { max: 130.0 } },
            Species::Penguin => Body { r: 30.0, top: 50.0, gait: Gait::Waddle { speed: 45.0 } },
            Species::Lizard => Body { r: 28.0, top: 26.0, gait: Gait::Scurry { speed: 240.0 } },
            Species::Cricket => Body { r: 26.0, top: 30.0, gait: Gait::Leap { max: 190.0 } },
        }
    }
    /// Highest the body ever rises above the ground.
    pub fn max_lift(self) -> f32 {
        match self.body().gait { Gait::Leap { max } => (max / 4.0).max(JUMP), _ => JUMP }
    }
    /// (English, Arabic) name of the animal.
    fn noun(self) -> (&'static str, &'static str) {
        match self { Species::Frog => ("Frog", "الضفدع"), Species::Penguin => ("Penguin", "البطريق"),
            Species::Lizard => ("Lizard", "السحلية"), Species::Cricket => ("Cricket", "صرار الليل") }
    }
}

#[derive(Debug, Clone)]
pub struct Item { pub name: String, pub kind: Kind, pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
impl Item { fn cx(&self) -> f32 { (self.l + self.r) / 2.0 } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal { Wander, Bin, Tongue(usize), Visit(usize), Name(usize), Hunt, Fly }

pub const HUNGRY: f32 = 1.0;
/// Hunger fills in 20 minutes.
const HUNGER_PER_S: f32 = 1.0 / 1200.0;

/// What to do next. `roll` is a fresh random number.
pub fn pick(m: Mood, hunger: f32, cursor_resting: bool, hunt_on: bool, items: &[Item], roll: u32) -> Goal {
    if m == Mood::Asleep { return Goal::Wander; } // never used: asleep frogs stay in Sleep
    if hunt_on && hunger >= HUNGRY && cursor_resting { return Goal::Hunt; }
    let files: Vec<usize> = idx(items, |k| matches!(k, Kind::File(_)));
    let folders: Vec<usize> = idx(items, |k| matches!(k, Kind::Folder));
    let named: Vec<usize> = (0..items.len()).collect();
    let bin = items.iter().any(|i| i.kind == Kind::Bin);
    // weights: wander, bin, tongue, visit, name
    let w: [u32; 5] = match m {
        Mood::Active => [30, 20, 20, 15, 15],
        _ => [50, 30, 10, 0, 10],
    };
    let w = [w[0], if bin { w[1] } else { 0 }, if files.is_empty() { 0 } else { w[2] },
        if folders.is_empty() { 0 } else { w[3] }, if named.is_empty() { 0 } else { w[4] }];
    let total: u32 = w.iter().sum();
    let mut r = roll % total.max(1);
    let choice = w.iter().position(|&x| { if r < x { true } else { r -= x; false } }).unwrap_or(0);
    let any = |v: &[usize]| v[(roll / 7) as usize % v.len()];
    match choice {
        1 => Goal::Bin,
        2 => Goal::Tongue(any(&files)),
        3 => Goal::Visit(any(&folders)),
        4 => Goal::Name(any(&named)),
        _ => Goal::Wander,
    }
}

fn idx(items: &[Item], f: impl Fn(&Kind) -> bool) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, i)| f(&i.kind)).map(|(n, _)| n).collect()
}

/// Keep the pet's feet inside the screen with a margin for its body and its highest leap.
pub fn clamp(p: (f32, f32), w: f32, h: f32, k: f32, sp: Species) -> (f32, f32) {
    let b = sp.body();
    let (mx, top, bottom) = ((b.r + 4.0) * k, (b.top + sp.max_lift() + 6.0) * k, 8.0 * k);
    (p.0.clamp(mx, (w - mx).max(mx)), p.1.clamp(top, (h - bottom).max(top)))
}

/// "This PC" → "ThisFrog", "Reports" → "Repfrogs", "Branding" → "BrandingFrog".
/// The other animals keep it simple: "Reports" → "Reports Penguin".
pub fn frogname(name: &str, kind: &Kind, arabic: bool, sp: Species) -> String {
    let (en, ar) = sp.noun();
    match (kind, sp) {
        (Kind::ThisPc, Species::Frog) => return if arabic { "ضفدعي".into() } else { "ThisFrog".into() },
        (Kind::ThisPc, _) => return if arabic { format!("حاسوب {ar}") } else { format!("This{en}") },
        (Kind::Bin, _) => {
            let (e, a) = match sp { Species::Frog => ("Frog Pond", "بركة الضفادع"), Species::Penguin => ("Ice Hole", "حفرة الجليد"),
                Species::Lizard => ("Warm Rock", "الصخرة الدافئة"), Species::Cricket => ("Tall Grass", "العشب الطويل") };
            return if arabic { a.into() } else { e.into() };
        }
        _ => {}
    }
    let stem = match kind { Kind::File(e) if !e.is_empty() => name.strip_suffix(&format!(".{e}")).unwrap_or(name), _ => name };
    if stem.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) { return format!("{stem} {ar}"); }
    if sp != Species::Frog { return format!("{stem} {en}"); }
    if let Some((head, _)) = stem.rsplit_once(' ') { return format!("{head} Frog"); }
    let chars: Vec<char> = stem.chars().collect();
    match chars.iter().enumerate().skip(2).find(|(_, c)| c.eq_ignore_ascii_case(&'o')) { // sabotage-ok: iterator skip (an 'o' from the 3rd letter on), not a test
        Some((i, _)) => {
            let plural = chars.last().is_some_and(|c| c.eq_ignore_ascii_case(&'s'));
            format!("{}frog{}", chars[..i].iter().collect::<String>(), if plural { "s" } else { "" })
        }
        None => format!("{stem}Frog"),
    }
}

fn flavour(ext: &str) -> (&'static str, &'static str) {
    match ext {
        "pdf" => ("crunchy", "مقرمش"), "exe" | "msi" => ("spicy", "حار"),
        "doc" | "docx" | "txt" | "md" => ("papery", "ورقي"), "xls" | "xlsx" | "csv" => ("numbery", "بطعم الأرقام"),
        "jpg" | "jpeg" | "png" | "gif" | "webp" => ("colourful", "ملوّن"), "mp4" | "mov" | "mkv" => ("chewy", "مطاطي"),
        "zip" | "7z" | "rar" => ("lumpy", "متكتل"), "lnk" | "url" => ("hollow", "فارغ"),
        "html" | "htm" => ("webby", "بطعم الشبكة"), _ => ("mysterious", "غامض"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line { Grumble, BinFull, BinNap, BinEmptied, Downloads, DesktopDir, Hello, Missed, NotAFly, Yum, Yawn }

pub fn line(l: Line, ar: bool) -> &'static str {
    let (en, a) = match l {
        Line::Grumble => ("Mmh… five more minutes", "همم… خمس دقائق بعد"),
        Line::BinFull => ("So much junk!", "كم هذه الخردة!"),
        Line::BinNap => ("Cosy pond…", "بركة دافئة…"),
        Line::BinEmptied => ("Hey! Where did it all go?", "هيه! أين ذهب كل شيء؟"),
        Line::Downloads => ("So messy!", "يا للفوضى!"),
        Line::DesktopDir => ("Turtles all the way down", "سلاحف حتى القاع"),
        Line::Hello => ("Nice pond!", "بركة جميلة!"),
        Line::Missed => ("Missed!", "فاتني!"),
        Line::NotAFly => ("Gulp… not a fly", "بلعته… ليس ذبابة"),
        Line::Yum => ("Yum!", "لذيذ!"),
        Line::Yawn => ("*yawn*", "*تثاؤب*"),
    };
    if ar { a } else { en }
}

pub fn burp(ext: &str, ar: bool) -> String {
    let (en, a) = flavour(ext);
    let e = if ext.is_empty() { String::new() } else { format!(" .{ext}") };
    if ar { format!("*تجشؤ* ملف{e} {a}") } else { format!("*burp* {en}{e}") }
}

/// What each animal says when clicked.
pub fn sound(sp: Species, ar: bool) -> &'static str {
    let (en, a) = match sp { Species::Frog => ("Croak!", "نق نق!"), Species::Penguin => ("Noot noot!", "واك واك!"),
        Species::Lizard => ("Tsk tsk!", "تسك تسك!"), Species::Cricket => ("Chirp chirp!", "صرّ صرّ!") };
    if ar { a } else { en }
}

pub fn naming(name: &str, kind: &Kind, ar: bool, sp: Species) -> String {
    let n = frogname(name, kind, ar, sp);
    if ar { format!("سأسميك «{n}»") } else { format!("I'll call you {n}") }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinAct { Nap, Dig }
pub fn bin_act(full: bool) -> BinAct { if full { BinAct::Dig } else { BinAct::Nap } }

/// Everything the frog knows about this moment.
pub struct World<'a> {
    pub w: f32, pub h: f32, pub k: f32,
    pub hour: u32,
    pub items: &'a [Item],
    pub bin_full: bool,
    /// Cursor in backbuffer pixels, only while the desktop is in front.
    pub cursor: Option<(f32, f32)>,
    pub cursor_still_s: f32,
    pub click_frog: bool,
    /// Double-click on empty desktop: drop a fly there.
    pub dbl: Option<(f32, f32)>,
    pub hunt: bool,
    pub ar: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Act { Rest(f32), Travel { to: (f32, f32), then: Goal }, Do { goal: Goal, dur: f32 }, Jump, Sleep }

/// Where a leaping animal is in one leap.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hop { Crouch, Air { from: (f32, f32), to: (f32, f32), dur: f32, apex: f32 }, Land }
const CROUCH_S: f32 = 0.18;
const LAND_S: f32 = 0.14;

/// What to draw this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub species: Species,
    pub x: f32, pub y: f32, pub lift: f32,
    /// Direction it faces on the screen, radians (0 = right, π/2 = towards the viewer).
    pub heading: f32,
    /// Squash and stretch along the body: below 0 squashed (crouch, landing), above 0 stretched (take-off).
    pub squash: f32,
    /// Hind legs: 0 folded, 1 fully kicked out.
    pub legs: f32,
    /// Step cycle in radians (legs, tail, waddle).
    pub cycle: f32,
    /// Pupil direction (-1..1) or None for closed eyes.
    pub look: Option<(f32, f32)>,
    pub tongue: Option<(f32, f32)>,
    pub bubble: Option<String>,
    pub zz: bool, pub cap: bool, pub dig: bool,
    pub fly: Option<(f32, f32)>,
}

pub struct Pet {
    pub species: Species,
    x: f32, y: f32, heading: f32, lift: f32, squash: f32, legs: f32, cycle: f32, breath: f32,
    hop: Hop, ht: f32,
    act: Act, t: f32,
    pub hunger: f32,
    bubble: Option<(String, f32)>,
    tongue: Option<(f32, f32)>,
    fly: Option<(f32, f32)>,
    hunt_cool: f32,
    blink: f32,
    bin_was_full: bool,
    dig: bool,
    rng: u32,
}

impl Pet {
    pub fn new(seed: u32, w: f32, h: f32) -> Pet {
        Pet { species: Species::Frog, x: w * 0.5, y: h * 0.6, heading: 0.6, lift: 0.0, squash: 0.0, legs: 0.0, cycle: 0.0, breath: 0.0,
            hop: Hop::Crouch, ht: 0.0, act: Act::Rest(2.0), t: 0.0, hunger: 0.0,
            bubble: None, tongue: None, fly: None, hunt_cool: 0.0, blink: 3.0, bin_was_full: false, dig: false, rng: seed | 1 }
    }

    fn roll(&mut self) -> u32 { // xorshift32
        let mut x = self.rng; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.rng = x; x
    }
    fn rand(&mut self, lo: f32, hi: f32) -> f32 { lo + (self.roll() % 10_000) as f32 / 10_000.0 * (hi - lo) }

    fn say(&mut self, s: impl Into<String>, secs: f32) { self.bubble = Some((s.into(), secs)); }

    fn set(&mut self, a: Act) {
        self.act = a; self.t = 0.0; self.tongue = None; self.dig = false;
        self.hop = Hop::Crouch; self.ht = 0.0; self.squash = 0.0; self.legs = 0.0;
    }

    fn turn(&mut self, tx: f32, ty: f32) {
        if (tx - self.x).abs() + (ty - self.y).abs() > 1.0 { self.heading = (ty - self.y).atan2(tx - self.x); }
    }

    /// One frame of a leaping animal's travel: crouch, fly, land, pause, repeat until `to`.
    fn leap(&mut self, dt: f32, to: (f32, f32), then: Goal, max: f32, pause: f32, w: &World) {
        self.ht += dt;
        match self.hop {
            Hop::Crouch => {
                let (dx, dy) = (to.0 - self.x, to.1 - self.y);
                let d = dx.hypot(dy);
                if d < 1.0 { self.x = to.0; self.y = to.1; return self.arrive(then, w); }
                self.heading = dy.atan2(dx);
                self.squash = -0.22 * (self.ht / CROUCH_S).min(1.0);
                if self.ht >= CROUCH_S {
                    let leg = d.min(max * w.k);
                    self.hop = Hop::Air { from: (self.x, self.y), to: (self.x + dx / d * leg, self.y + dy / d * leg),
                        dur: (2.0 * leg / (G * w.k)).sqrt(), apex: leg / 4.0 };
                    self.ht = 0.0;
                }
            }
            Hop::Air { from, to: land, dur, apex } => {
                let u = (self.ht / dur).min(1.0);
                self.x = from.0 + (land.0 - from.0) * u;
                self.y = from.1 + (land.1 - from.1) * u;
                self.lift = 4.0 * apex * u * (1.0 - u); // = v0·t − ½g·t²
                self.squash = 0.25 * (1.0 - 2.0 * u).max(0.0);
                self.legs = (1.0 - u / 0.45).max(0.0);
                if u >= 1.0 { self.lift = 0.0; self.squash = -0.28; self.legs = 0.0; self.hop = Hop::Land; self.ht = 0.0; }
            }
            Hop::Land => {
                self.squash = -0.28 * (1.0 - self.ht / LAND_S).max(0.0);
                if self.ht >= LAND_S + pause { self.hop = Hop::Crouch; self.ht = 0.0; }
            }
        }
    }

    /// Where to stand for a goal.
    fn spot(&mut self, g: Goal, w: &World) -> (f32, f32) {
        let it = |i: usize| &w.items[i.min(w.items.len().saturating_sub(1))];
        let beside = |i: &Item| if i.r + 30.0 * w.k < w.w { (i.r + 22.0 * w.k, i.b - 6.0 * w.k) } else { (i.l - 22.0 * w.k, i.b - 6.0 * w.k) };
        let p = match g {
            Goal::Wander => (self.rand(0.0, w.w), self.rand(0.0, w.h)),
            Goal::Bin => w.items.iter().find(|i| i.kind == Kind::Bin).map(|i| (i.cx(), i.t + (i.b - i.t) * 0.55)).unwrap_or((self.x, self.y)),
            Goal::Tongue(i) => beside(it(i)),
            Goal::Visit(i) => { let i = it(i); (i.cx(), i.t + (i.b - i.t) * 0.5) }
            Goal::Name(i) => { let i = it(i); (i.cx(), i.b + 40.0 * w.k) }
            Goal::Hunt => w.cursor.map(|(cx, cy)| { let d = if cx > self.x { -1.0 } else { 1.0 }; (cx + d * 70.0 * w.k, cy + 30.0 * w.k) }).unwrap_or((self.x, self.y)),
            Goal::Fly => self.fly.map(|(fx, fy)| (fx - (fx - self.x).signum() * 60.0 * w.k, fy + 20.0 * w.k)).unwrap_or((self.x, self.y)),
        };
        clamp(p, w.w, w.h, w.k, self.species)
    }

    fn begin(&mut self, g: Goal, w: &World) {
        let to = self.spot(g, w);
        self.set(Act::Travel { to, then: g });
    }

    fn arrive(&mut self, g: Goal, w: &World) {
        let dur = match g { Goal::Wander => 0.0, Goal::Visit(_) => 2.5, Goal::Bin => 6.0, _ => 3.0 };
        if g == Goal::Bin { self.bin_was_full = w.bin_full; }
        let a = if dur == 0.0 { Act::Rest(self.rest_for(w)) } else { Act::Do { goal: g, dur } };
        self.set(a);
    }

    fn rest_for(&mut self, w: &World) -> f32 {
        match mood(w.hour) { Mood::Active => self.rand(3.0, 6.0), _ => self.rand(6.0, 12.0) }
    }

    pub fn step(&mut self, dt: f32, w: &World) {
        let dt = dt.clamp(0.0, 0.25);
        let m = mood(w.hour);
        self.t += dt;
        self.hunger += dt * HUNGER_PER_S;
        self.hunt_cool = (self.hunt_cool - dt).max(0.0);
        self.breath += dt * 2.2;
        self.blink -= dt;
        if self.blink < -0.15 { self.blink = self.rand(2.5, 6.0); }
        if let Some((_, left)) = &mut self.bubble { *left -= dt; if *left <= 0.0 { self.bubble = None; } }
        if self.lift > 0.0 && !matches!(self.act, Act::Travel { .. } | Act::Jump) { self.lift = 0.0; }

        if let Some(p) = w.dbl { self.fly = Some(p); if m != Mood::Asleep { self.begin(Goal::Fly, w); } }
        if w.click_frog {
            if m == Mood::Asleep { let s = line(Line::Grumble, w.ar); self.say(s, 2.5); }
            else { self.set(Act::Jump); let s = sound(self.species, w.ar); self.say(s, 1.5); }
        }
        if m == Mood::Asleep && !matches!(self.act, Act::Sleep) { self.set(Act::Sleep); }
        if m != Mood::Asleep && self.act == Act::Sleep { self.set(Act::Rest(1.0)); }

        match self.act.clone() {
            Act::Sleep => {}
            Act::Jump => {
                // straight up and down under the same gravity: apex h takes √(8h/g) in the air
                let u = (self.t - CROUCH_S) / (8.0 * JUMP / G).sqrt();
                if u < 0.0 { self.squash = -0.22 * (self.t / CROUCH_S); }
                else if u < 1.0 {
                    self.lift = 4.0 * JUMP * w.k * u * (1.0 - u);
                    self.squash = 0.25 * (1.0 - 2.0 * u).max(0.0);
                    self.legs = (1.0 - u / 0.45).max(0.0);
                } else { self.lift = 0.0; self.set(Act::Rest(1.5)); }
            }
            Act::Rest(d) => if self.t >= d {
                let resting = w.cursor.is_some() && w.cursor_still_s >= 1.0 && self.hunt_cool == 0.0;
                let r = self.roll();
                let g = pick(m, self.hunger, resting, w.hunt, w.items, r);
                if m == Mood::Sleepy && r % 5 == 0 { let s = line(Line::Yawn, w.ar); self.say(s, 2.0); }
                self.begin(g, w);
            },
            Act::Travel { to, then } => {
                let active = m == Mood::Active;
                match self.species.body().gait {
                    Gait::Leap { max } => self.leap(dt, to, then, if active { max } else { max * 0.6 }, if active { 0.35 } else { 0.9 }, w),
                    gait @ (Gait::Scurry { speed } | Gait::Waddle { speed }) => {
                        self.ht += dt;
                        // a lizard runs for half a second, then freezes
                        let frozen = matches!(gait, Gait::Scurry { .. }) && self.ht % 1.1 >= 0.5;
                        let (dx, dy) = (to.0 - self.x, to.1 - self.y);
                        let d = dx.hypot(dy);
                        let mv = speed * if active { 1.0 } else { 0.6 } * w.k * dt;
                        if d <= mv.max(1.0) { self.x = to.0; self.y = to.1; self.arrive(then, w); }
                        else if !frozen {
                            self.heading = dy.atan2(dx);
                            self.x += dx / d * mv; self.y += dy / d * mv;
                            self.cycle += mv / w.k * 0.22;
                        }
                    }
                }
            }
            Act::Do { goal, dur } => {
                self.act_do(goal, w);
                if self.t >= dur { let r = self.rest_for(w); self.set(Act::Rest(r)); }
            }
        }
    }

    fn act_do(&mut self, g: Goal, w: &World) {
        let first = self.t <= 0.0001 + 1.0 / 240.0 || self.bubble.is_none() && self.t < 0.3;
        let item = |i: usize| w.items.get(i);
        match g {
            Goal::Bin => {
                if self.bin_was_full && !w.bin_full { let s = line(Line::BinEmptied, w.ar); self.say(s, 2.5); self.bin_was_full = false; }
                self.dig = bin_act(w.bin_full) == BinAct::Dig;
                if first { let s = line(if self.dig { Line::BinFull } else { Line::BinNap }, w.ar); self.say(s, 3.0); }
            }
            Goal::Tongue(i) => if let Some(it) = item(i) {
                self.turn(it.cx(), it.t + (it.b - it.t) * 0.35);
                self.tongue = (self.t < 0.45).then(|| (it.cx(), it.t + (it.b - it.t) * 0.35));
                if self.t >= 0.45 && self.bubble.is_none() {
                    let ext = if let Kind::File(e) = &it.kind { e.clone() } else { String::new() };
                    self.say(burp(&ext, w.ar), 2.5);
                }
            },
            Goal::Visit(i) => if let Some(it) = item(i) {
                if self.t >= 1.5 && self.bubble.is_none() {
                    let n = it.name.to_lowercase();
                    let s = if n == "downloads" || it.name == "التنزيلات" { line(Line::Downloads, w.ar).to_string() }
                        else if n == "desktop" || it.name == "سطح المكتب" { line(Line::DesktopDir, w.ar).to_string() }
                        else { line(Line::Hello, w.ar).to_string() };
                    self.say(s, 2.5);
                    self.y = (it.b + 30.0 * w.k).min(w.h - 8.0 * w.k); // pops out below the icon
                }
            },
            Goal::Name(i) => if let Some(it) = item(i) { if first { let s = naming(&it.name, &it.kind, w.ar, self.species); self.say(s, 3.0); } },
            Goal::Hunt => {
                self.hunt_cool = 40.0;
                if let Some(c) = w.cursor { self.turn(c.0, c.1); self.tongue = (self.t < 0.4).then_some(c); }
                if self.t >= 0.4 && self.bubble.is_none() { let l = if self.roll() % 2 == 0 { Line::Missed } else { Line::NotAFly }; let s = line(l, w.ar); self.say(s, 2.0); }
            }
            Goal::Fly => {
                if let Some(f) = self.fly { self.turn(f.0, f.1); self.tongue = (self.t < 0.4).then_some(f); }
                if self.t >= 0.4 && self.fly.is_some() { self.fly = None; self.hunger = 0.0; let s = line(Line::Yum, w.ar); self.say(s, 2.0); }
            }
            Goal::Wander => {}
        }
    }

    pub fn pose(&self, w: &World) -> Pose {
        let asleep = matches!(self.act, Act::Sleep) || matches!(self.act, Act::Do { goal: Goal::Bin, .. }) && !self.dig && self.t > 1.0;
        let look = if asleep || self.blink < 0.0 { None } else {
            let target = self.tongue.or(w.cursor);
            Some(target.map(|(tx, ty)| {
                let (dx, dy) = (tx - self.x, ty - (self.y - 30.0 * w.k));
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                (dx / d, dy / d)
            }).unwrap_or((self.heading.cos() * 0.4, self.heading.sin() * 0.4)))
        };
        // never frozen: a resting body breathes; a penguin rolls as it walks
        let resting = matches!(self.act, Act::Rest(_) | Act::Sleep | Act::Do { .. });
        let squash = self.squash + if resting { 0.02 * self.breath.sin() } else { 0.0 };
        let roll = if self.species == Species::Penguin { 0.14 * self.cycle.sin() } else { 0.0 };
        Pose { species: self.species, x: self.x, y: self.y, lift: self.lift, heading: self.heading + roll, squash, legs: self.legs, cycle: self.cycle, look, tongue: self.tongue,
            bubble: self.bubble.as_ref().map(|b| b.0.clone()), zz: asleep, cap: mood(w.hour) == Mood::Tired,
            dig: self.dig, fly: self.fly }
    }

    /// True when nothing moves but blinking: the app can draw at 10 fps.
    pub fn calm(&self) -> bool {
        matches!(self.act, Act::Rest(_) | Act::Sleep) && self.bubble.is_none() && self.fly.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(name: &str, kind: Kind, x: f32) -> Item { Item { name: name.into(), kind, l: x, t: 10.0, r: x + 95.0, b: 132.0 } }
    fn world<'a>(items: &'a [Item], hour: u32) -> World<'a> {
        World { w: 1920.0, h: 1200.0, k: 1.25, hour, items, bin_full: false, cursor: None, cursor_still_s: 0.0, click_frog: false, dbl: None, hunt: true, ar: false }
    }

    #[test]
    fn mood_by_hour() {
        assert_eq!(mood(7), Mood::Sleepy);
        assert_eq!(mood(10), Mood::Active);
        assert_eq!(mood(17), Mood::Active);
        assert_eq!(mood(18), Mood::Tired);
        assert_eq!(mood(23), Mood::Asleep);
        assert_eq!(mood(3), Mood::Asleep);
        assert_eq!(mood(6), Mood::Sleepy);
    }

    #[test]
    fn frognaming_rule() {
        let f = Species::Frog;
        assert_eq!(frogname("This PC", &Kind::ThisPc, false, f), "ThisFrog");
        assert_eq!(frogname("Recycle Bin", &Kind::Bin, false, f), "Frog Pond");
        assert_eq!(frogname("Reports", &Kind::Folder, false, f), "Repfrogs");
        assert_eq!(frogname("Branding", &Kind::Folder, false, f), "BrandingFrog");
        assert_eq!(frogname("Taqneen email footer", &Kind::Folder, false, f), "Taqneen email Frog");
        assert_eq!(frogname("NJ-Flush.exe", &Kind::File("exe".into()), false, f), "NJ-FlushFrog");
        assert_eq!(frogname("Book.docx", &Kind::File("docx".into()), false, f), "Bofrog");
        assert_eq!(frogname("Downloads", &Kind::Folder, false, f), "Downlfrogs");
        assert_eq!(frogname("التقارير", &Kind::Folder, true, f), "التقارير الضفدع");
        assert_eq!(frogname("This PC", &Kind::ThisPc, true, f), "ضفدعي");
        assert_eq!(frogname("Reports", &Kind::Folder, false, Species::Penguin), "Reports Penguin");
        assert_eq!(frogname("This PC", &Kind::ThisPc, false, Species::Lizard), "ThisLizard");
        assert_eq!(frogname("Recycle Bin", &Kind::Bin, false, Species::Cricket), "Tall Grass");
        assert_eq!(frogname("التقارير", &Kind::Folder, true, Species::Penguin), "التقارير البطريق");
        assert_ne!(sound(Species::Frog, false), sound(Species::Cricket, false));
    }

    #[test]
    fn picker_hunger_and_bin() {
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("a.pdf", Kind::File("pdf".into()), 200.0)];
        assert_eq!(pick(Mood::Active, 1.2, true, true, &items, 5), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 0.5, true, true, &items, 5), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 1.2, false, true, &items, 5), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 1.2, true, false, &items, 5), Goal::Hunt);
        let no_bin = [item("a.pdf", Kind::File("pdf".into()), 200.0)];
        assert!((0..500).all(|r| pick(Mood::Active, 0.0, false, true, &no_bin, r) != Goal::Bin));
        assert!((0..500).any(|r| pick(Mood::Active, 0.0, false, true, &items, r) == Goal::Bin));
        assert!((0..500).all(|r| pick(Mood::Active, 0.0, false, true, &[], r) == Goal::Wander));
        assert_eq!(bin_act(true), BinAct::Dig);
        assert_eq!(bin_act(false), BinAct::Nap);
    }

    #[test]
    fn every_animal_stays_inside_the_monitor() {
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("edge.pdf", Kind::File("pdf".into()), 1825.0), item("Reports", Kind::Folder, 900.0)];
        for sp in [Species::Frog, Species::Penguin, Species::Lizard, Species::Cricket] {
            let mut p = Pet::new(42, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            let mut seen_travel = 0;
            for n in 0..20_000 {
                w.cursor = if n % 3000 < 1500 { Some((1915.0, 5.0)) } else { None };
                w.cursor_still_s = 5.0;
                w.click_frog = n % 977 == 0; // clicked now and then, also in mid-air
                p.hunger = if n > 10_000 { 2.0 } else { p.hunger };
                p.step(1.0 / 30.0, &w);
                let s = p.pose(&w);
                if matches!(p.act, Act::Travel { .. }) { seen_travel += 1; }
                assert!(s.x >= 0.0 && s.x <= 1920.0 && s.y >= 0.0 && s.y <= 1200.0, "{sp:?} left the screen at {n}: {s:?}");
                assert!(s.y - s.lift - sp.body().top * w.k >= 0.0, "{sp:?}'s head left the top at {n}");
                assert!(s.lift <= sp.max_lift() * w.k + 0.01, "{sp:?} flew too high at {n}: {}", s.lift);
                if !matches!(sp.body().gait, Gait::Leap { .. }) && !matches!(p.act, Act::Jump) { assert_eq!(s.lift, 0.0, "{sp:?} left the ground walking"); }
            }
            assert!(seen_travel > 100, "{sp:?} never moved");
        }
    }

    /// A leap is a real 45° ballistic arc: range d gives apex d/4 and √(2d/g) in the air,
    /// with a crouch before and a squash on landing.
    #[test]
    fn leap_follows_ballistics() {
        let items: [Item; 0] = [];
        let w = world(&items, 12);
        let mut p = Pet::new(1, 1920.0, 1200.0);
        let (x0, y0) = (p.x, p.y);
        p.set(Act::Travel { to: (x0 + 700.0, y0), then: Goal::Wander });
        let range = 130.0 * w.k; // the frog's longest leap, in pixels
        let dt = 1.0 / 240.0;
        let (mut apex, mut air, mut crouched, mut stretched, mut landed_squash) = (0f32, 0f32, false, false, false);
        for _ in 0..2000 {
            p.step(dt, &w);
            match p.hop {
                Hop::Crouch => { assert_eq!(p.lift, 0.0); crouched |= p.squash < -0.1; }
                Hop::Air { .. } => { air += dt; apex = apex.max(p.lift); stretched |= p.squash > 0.1 && p.legs > 0.5; }
                Hop::Land => { landed_squash |= p.squash < -0.1; break; }
            }
        }
        assert!(crouched && stretched && landed_squash, "crouch {crouched}, stretch {stretched}, landing squash {landed_squash}");
        assert!((p.x - (x0 + range)).abs() < 0.5 && (p.y - y0).abs() < 0.01, "landed at {} not {}", p.x, x0 + range);
        assert!((apex - range / 4.0).abs() < range * 0.01, "apex {apex}, expected {}", range / 4.0);
        let t = (2.0 * range / (G * w.k)).sqrt();
        assert!((air - t).abs() <= 2.0 * dt, "air time {air}, expected {t}");
    }

    #[test]
    fn fly_resets_hunger_and_asleep_grumbles() {
        let items: [Item; 0] = [];
        let mut p = Pet::new(7, 1920.0, 1200.0);
        p.hunger = 1.5;
        let mut w = world(&items, 12);
        w.dbl = Some((500.0, 500.0));
        p.step(0.03, &w);
        w.dbl = None;
        for _ in 0..600 { p.step(1.0 / 30.0, &w); }
        assert!(p.hunger < 0.1, "fly not eaten: {}", p.hunger);
        let mut night = world(&items, 2);
        p.step(0.03, &night);
        assert!(p.pose(&night).zz);
        night.click_frog = true;
        p.step(0.03, &night);
        assert_eq!(p.pose(&night).bubble.as_deref(), Some(line(Line::Grumble, false)));
        assert!(p.pose(&night).zz, "goes back to sleep");
    }
}
