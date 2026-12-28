//! The pet's mind: mood, hunger, what to do next, where to hop, how it eats, how it is picked up and
//! dropped. Pure: time, hour and dice come in as arguments, so every rule is testable. Positions are
//! backbuffer pixels; `k` = pixels per logical (96-dpi) unit, `kp` = `k` times the pet's size setting.
use super::icons::Kind;
use crate::config::Freq;
use std::f32::consts::{PI, TAU};

mod play;
#[cfg(test)]
pub(crate) use play::cricket_pen::NET_STAND as CRICKET_NET_STAND;
mod penguin;
#[cfg(test)]
pub(crate) use penguin::frames as penguin_frames;
mod social;
mod friends;
mod frog;
pub use frog::frog_pen_tip;
mod lizard_hand;
pub use play::{nets, toy_of, Ev, Gear, Lure, PropKind, PropPose};
pub use social::{route, snapshot};
use super::colony::{self, Bond};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood { Sleepy, Active, Tired, Asleep }

/// 06–10 sleepy, 10–18 active, 18–23 tired, 23–06 asleep.
pub fn mood(hour: u32) -> Mood {
    match hour { 6..=9 => Mood::Sleepy, 10..=17 => Mood::Active, 18..=22 => Mood::Tired, _ => Mood::Asleep }
}

/// The animal on the desktop. Each has its own way of moving and its own diet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species { Frog, Penguin, Lizard, Cricket }

pub const SPECIES: [Species; 4] = [Species::Frog, Species::Penguin, Species::Lizard, Species::Cricket];

/// How an animal eats: the frog flicks its tongue, the lizard lunges and bites, the cricket nibbles,
/// the penguin dips its beak, tosses its head and swallows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EatKind { Tongue, Bite, Nibble, Swallow }

/// Seconds an eating animation lasts.
pub fn eat_len(k: EatKind) -> f32 {
    match k { EatKind::Tongue => 0.5, EatKind::Bite => 0.55, EatKind::Nibble => 2.0, EatKind::Swallow => 0.95 }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gait {
    /// Sit, crouch, leap at 45° on a ballistic arc (range d: apex d/4, air time √(2d/g)), land, pause.
    /// `max` = longest leap in logical units.
    Leap { max: f32 },
    /// Short fast runs with a freeze between them; never leaves the ground. `stride` = logical units per step cycle.
    Scurry { speed: f32, stride: f32 },
    /// Side-to-side walk.
    Waddle { speed: f32, stride: f32 },
}

/// Gravity in logical units per s².
pub const G: f32 = 900.0;
/// Height of the on-the-spot jump when clicked, and of the pet in the hand.
pub const JUMP: f32 = 30.0;
pub const HELD_LIFT: f32 = 34.0;

/// One place for the sizes the brain, the hit test and the drawing all need (logical units):
/// `r` = half-width on the ground, `top` = how far the body reaches above its pose point (the centre
/// of an animal seen from above, the feet of the standing penguin).
pub struct Body { pub r: f32, pub top: f32, pub gait: Gait, /// (speed, stride, farthest distance) of a short walk between leaps
    pub walk: Option<(f32, f32, f32)> }

impl Species {
    pub fn body(self) -> Body {
        match self {
            Species::Frog => Body { r: 40.0, top: 50.0, gait: Gait::Leap { max: 130.0 }, walk: None },
            Species::Penguin => Body { r: 28.0, top: 72.0, gait: Gait::Waddle { speed: 45.0, stride: 22.0 }, walk: None },
            Species::Lizard => Body { r: 34.0, top: 46.0, gait: Gait::Scurry { speed: 240.0, stride: 44.6 }, walk: None },
            Species::Cricket => Body { r: 32.0, top: 52.0, gait: Gait::Leap { max: 190.0 }, walk: Some((62.0, 20.0, 80.0)) },
        }
    }
    /// How far to the side of its food the animal stands to eat it (logical units): the cricket close enough for its mandibles to hold the leaf.
    /// How far below its nest's position the animal lies when it is at home (logical units): the penguin on the doorstep of its igloo, the rest on theirs.
    pub fn home_dy(self) -> f32 { if self == Species::Penguin { 36.0 } else { 6.0 } }
    pub fn food_gap(self) -> f32 { if self == Species::Cricket { 39.0 } else { 60.0 } }
    /// Highest the body ever rises above the ground.
    pub fn max_lift(self) -> f32 {
        match self.body().gait { Gait::Leap { max } => (max / 4.0).max(JUMP).max(HELD_LIFT), _ => JUMP.max(HELD_LIFT) }
    }
    pub fn eat_kind(self) -> EatKind {
        match self { Species::Frog => EatKind::Tongue, Species::Lizard => EatKind::Bite, Species::Cricket => EatKind::Nibble, Species::Penguin => EatKind::Swallow }
    }
    /// (English, Arabic) name of the animal.
    fn noun(self) -> (&'static str, &'static str) {
        match self { Species::Frog => ("Frog", "الضفدع"), Species::Penguin => ("Penguin", "البطريق"),
            Species::Lizard => ("Lizard", "السحلية"), Species::Cricket => ("Cricket", "صرار الليل") }
    }
}

/// `a` turned towards `b` by at most `max` radians (the short way round).
fn turn_toward(a: f32, b: f32, max: f32) -> f32 { let d = (b - a + PI).rem_euclid(TAU) - PI; a + d.clamp(-max, max) }

/// Smooth start and stop, 0..1 to 0..1.
pub fn ease_in_out(u: f32) -> f32 { let t = u.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Fast start, soft stop.
pub fn ease_out(u: f32) -> f32 { let t = 1.0 - u.clamp(0.0, 1.0); 1.0 - t * t * t }

#[derive(Debug, Clone)]
pub struct Item { pub name: String, pub kind: Kind, pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
impl Item { fn cx(&self) -> f32 { (self.l + self.r) / 2.0 } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Wander, Bin, Tongue(usize), Visit(usize), Name(usize), Hunt, Fly, Avoid,
    /// Round 3: a verb with a file, the nest (home, moving it, putting it down), the tools.
    Verb(usize), Home, MoveNest, NestPut, Play, Stalk, Scribble(Option<usize>), Dress(usize),
    /// Plays with a toy Nader put on the desktop.
    Fetch,
    /// Round 5: with another pet of the colony (its slot): greet, follow, bed down, move off.
    Social(u8, Bond),
    /// Round 7: the penguin runs after the cursor; the cricket jumps at the taskbar's clock.
    Chase, Clock,
}

pub const HUNGRY: f32 = 1.0;
/// Hunger fills in 20 minutes.
const HUNGER_PER_S: f32 = 1.0 / 1200.0;

fn mul_of(f: Freq) -> f32 { match f { Freq::Rare => 0.3, Freq::Normal => 1.0, Freq::Often => 2.2 } }

/// What to do next. `roll` is a fresh random number; `eat` and `talk` tilt the weights.
pub fn pick(m: Mood, hunger: f32, cursor_resting: bool, hunt_on: bool, items: &[Item], roll: u32, eat: Freq, talk: Freq) -> Goal {
    if m == Mood::Asleep { return Goal::Wander; } // never used: asleep animals stay in Sleep
    if hunt_on && hunger >= HUNGRY && cursor_resting { return Goal::Hunt; }
    let files: Vec<usize> = idx(items, |k| matches!(k, Kind::File(_)));
    let folders: Vec<usize> = idx(items, |k| matches!(k, Kind::Folder));
    let named: Vec<usize> = (0..items.len()).collect();
    let bin = items.iter().any(|i| i.kind == Kind::Bin);
    // weights: wander, bin, eat a file, visit, name
    let w: [u32; 5] = match m {
        Mood::Active => [30, 20, 20, 15, 15],
        _ => [50, 30, 10, 0, 10],
    };
    let scale = |x: u32, f: Freq| if f == Freq::Rare && x > 0 { 1 } else { (x as f32 * mul_of(f)).round() as u32 };
    let w = [w[0], if bin { w[1] } else { 0 }, if files.is_empty() { 0 } else { scale(w[2], eat) },
        if folders.is_empty() { 0 } else { w[3] }, if named.is_empty() || talk == Freq::Rare { 0 } else { scale(w[4], talk) }];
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
    let (mx, top, bottom) = ((b.r + 4.0) * k, (b.top + sp.max_lift() + 6.0) * k, (b.r + 4.0) * k);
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
pub enum Line { Grumble, BinFull, BinNap, BinEmptied, Downloads, DesktopDir, Hello, Missed, NotFood, Yum, Yawn, Held, Dropped, Hungry }

/// Every line is the animal's own: nothing about ponds or flies for the lizard, the cricket or the penguin.
pub fn line(l: Line, ar: bool, sp: Species) -> &'static str {
    use Species::*;
    let (en, a) = match (l, sp) {
        (Line::Grumble, _) => ("Mmh… five more minutes", "همم… خمس دقائق بعد"),
        (Line::BinFull, _) => ("So much junk!", "كم هذه الخردة!"),
        (Line::BinNap, Frog) => ("Cosy pond…", "بركة دافئة…"),
        (Line::BinNap, Penguin) => ("Cosy snow bank…", "كثيب ثلج دافئ…"),
        (Line::BinNap, Lizard) => ("Warm rock…", "صخرة دافئة…"),
        (Line::BinNap, Cricket) => ("Cosy grass…", "عشب دافئ…"),
        (Line::BinEmptied, _) => ("Hey! Where did it all go?", "هيه! أين ذهب كل شيء؟"),
        (Line::Downloads, _) => ("So messy!", "يا للفوضى!"),
        (Line::DesktopDir, _) => ("A folder inside a folder…", "مجلد داخل مجلد…"),
        (Line::Hello, Frog) => ("Nice pond!", "بركة جميلة!"),
        (Line::Hello, Penguin) => ("Nice iceberg!", "جبل جليدي جميل!"),
        (Line::Hello, Lizard) => ("Nice rock!", "صخرة جميلة!"),
        (Line::Hello, Cricket) => ("Nice meadow!", "مرج جميل!"),
        (Line::Missed, Frog) => ("Missed!", "فاتني!"),
        (Line::Missed, Lizard) => ("Missed the bug!", "فاتتني الحشرة!"),
        (Line::Missed, Cricket) => ("Too crunchy!", "قاسية جدًا!"),
        (Line::Missed, Penguin) => ("Missed the fish!", "فاتتني السمكة!"),
        (Line::NotFood, Frog) => ("Gulp… not a fly", "بلعته… ليس ذبابة"),
        (Line::NotFood, Lizard) => ("Crunch… not a bug", "قرمشة… ليست حشرة"),
        (Line::NotFood, Cricket) => ("Nibble… not a leaf", "قضمة… ليست ورقة"),
        (Line::NotFood, Penguin) => ("Gulp… not a fish", "بلعتها… ليست سمكة"),
        (Line::Yum, Frog) => ("Yum, a fly!", "لذيذ، ذبابة!"),
        (Line::Yum, Lizard) => ("Yum, a beetle!", "لذيذ، خنفساء!"),
        (Line::Yum, Cricket) => ("Yum, a leaf!", "لذيذ، ورقة!"),
        (Line::Yum, Penguin) => ("Yum, a fish!", "لذيذ، سمكة!"),
        (Line::Yawn, _) => ("*yawn*", "*تثاؤب*"),
        (Line::Held, _) => ("Whoa! Put me down!", "واو! أنزلني!"),
        (Line::Dropped, _) => ("Phew…", "هوه…"),
        (Line::Hungry, Frog) => ("My tummy rumbles… a fly?", "بطني يقرقر… ذبابة؟"),
        (Line::Hungry, Penguin) => ("My tummy rumbles… a fish?", "بطني يقرقر… سمكة؟"),
        (Line::Hungry, Lizard) => ("My tummy rumbles… a bug?", "بطني يقرقر… حشرة؟"),
        (Line::Hungry, Cricket) => ("My tummy rumbles… a leaf?", "بطني يقرقر… ورقة؟"),
    };
    if ar { a } else { en }
}

/// "*burp* crunchy .pdf": each animal's own eating sound, then what the file tasted like.
pub fn burp(ext: &str, ar: bool, sp: Species) -> String {
    let (en, a) = flavour(ext);
    let e = if ext.is_empty() { String::new() } else { format!(" .{ext}") };
    let (se, sa) = match sp { Species::Frog => ("*burp*", "*تجشؤ*"), Species::Lizard => ("*crunch*", "*قرمشة*"),
        Species::Cricket => ("*nom nom*", "*قضم*"), Species::Penguin => ("*gulp*", "*بلع*") };
    if ar { format!("{sa} ملف{e} {a}") } else { format!("{se} {en}{e}") }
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

/// How the pet feels about the way it is treated (the time-of-day `Mood` above is separate).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feel { Happy, Content, Annoyed, Angry, Dizzy }

/// The expression on its face: from the feeling, the hunger and whether it is in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face { Plain, Sated, Happy, Annoyed, Angry, Dizzy, Surprised, Resigned, Hungry,
    /// Writing with the marker: eyes narrowed on the paper, tongue out (the painter shows it while the pet holds a marker; the brain never sets it)
    Focus }

/// Valence runs -1 (furious) .. +1 (delighted) and drifts back to 0 at this rate per second (about 80 s from furious to content).
pub const MOOD_DECAY: f32 = 0.008;
/// Clicks closer together than this many seconds count as one burst.
pub const CLICK_WINDOW: f32 = 4.0;
/// Seconds the pet stays dizzy after the last shake.
pub const DIZZY_S: f32 = 4.0;
/// A grab shows surprise for this long, then the pet hangs resigned.
pub const SURPRISE_S: f32 = 1.2;
/// Hungry from this fraction of `HUNGRY`; fresh from a meal below `SATED`.
pub const HUNGRY_FACE: f32 = 0.8;
pub const SATED: f32 = 0.15;

pub fn feel_of(v: f32, dizzy: f32) -> Feel {
    if dizzy > 0.0 { Feel::Dizzy } else if v >= 0.4 { Feel::Happy } else if v <= -0.8 { Feel::Angry } else if v <= -0.35 { Feel::Annoyed } else { Feel::Content }
}

/// Valence after the `n`-th click of a burst: one click delights, two are still fine, three annoy, five enrage.
pub fn after_click(v: f32, n: usize) -> f32 {
    match n { 0 | 1 => (v + 0.6).min(1.0), 2 => (v - 0.1).max(-1.0), 3 | 4 => v.min(-0.5 - 0.05 * (n - 3) as f32), _ => -1.0 }
}

/// The face to draw. `held` = seconds in the hand, None when it is not being carried.
pub fn face_for(feel: Feel, hunger: f32, held: Option<f32>, asleep: bool, moods: bool) -> Face {
    if asleep || !moods { return Face::Plain; }
    if let Some(t) = held { return if feel == Feel::Dizzy { Face::Dizzy } else if t < SURPRISE_S { Face::Surprised } else { Face::Resigned }; }
    match feel {
        Feel::Dizzy => Face::Dizzy, Feel::Angry => Face::Angry, Feel::Annoyed => Face::Annoyed, Feel::Happy => Face::Happy,
        Feel::Content => if hunger >= HUNGRY * HUNGRY_FACE { Face::Hungry } else if hunger < SATED { Face::Sated } else { Face::Plain },
    }
}

/// What the pet says when its feeling changes (Happy, Annoyed, Angry, Dizzy; Content has nothing to say).
pub fn react_line(f: Feel, ar: bool, sp: Species) -> &'static str {
    use Species::*;
    let (en, a) = match (f, sp) {
        (Feel::Happy, Frog) => ("Ribbit! More, please!", "نق نق! المزيد من فضلك!"),
        (Feel::Happy, Penguin) => ("Noot noot! Yay!", "واك واك! هيه!"),
        (Feel::Happy, Lizard) => ("Tsk tsk! Nice!", "تسك تسك! جميل!"),
        (Feel::Happy, Cricket) => ("Chirp chirp! Yay!", "صرّ صرّ! هيه!"),
        (Feel::Annoyed, Frog) => ("Ribbit… stop poking", "نق… كفى نكزًا"),
        (Feel::Annoyed, Penguin) => ("Noot… stop poking", "واك… كفى نكزًا"),
        (Feel::Annoyed, Lizard) => ("Tsk… stop poking", "تسك… كفى نكزًا"),
        (Feel::Annoyed, Cricket) => ("Chirp… stop poking", "صرّ… كفى نكزًا"),
        (Feel::Angry, Frog) => ("CROAK! Hands off!", "نق! ابعد يدك!"),
        (Feel::Angry, Penguin) => ("NOOT! Hands off!", "واك! ابعد يدك!"),
        (Feel::Angry, Lizard) => ("HISS! Hands off!", "هسس! ابعد يدك!"),
        (Feel::Angry, Cricket) => ("CHIRP! Hands off!", "صرّ! ابعد يدك!"),
        (Feel::Dizzy, Frog) => ("Whoa… the pond is spinning", "واو… البركة تدور"),
        (Feel::Dizzy, Penguin) => ("Whoa… the ice is spinning", "واو… الجليد يدور"),
        (Feel::Dizzy, Lizard) => ("Whoa… the rock is spinning", "واو… الصخرة تدور"),
        (Feel::Dizzy, Cricket) => ("Whoa… the meadow is spinning", "واو… المرج يدور"),
        (Feel::Content, _) => ("", ""),
    };
    if ar { a } else { en }
}

/// Tells a shake from a carry. A shake = the hand turns back by `amp` pixels at least four times within `SHAKE_WINDOW`
/// seconds, on either axis; a slow carry or a gentle swing never gets there.
pub const SHAKE_WINDOW: f32 = 1.3;
#[derive(Default, Clone)]
struct Swing { init: bool, dir: f32, ext: f32, revs: Vec<f32> }
impl Swing {
    fn feed(&mut self, t: f32, v: f32, amp: f32) -> bool {
        if !self.init { self.init = true; self.ext = v; return false; }
        if self.dir == 0.0 {
            if (v - self.ext).abs() >= amp { self.dir = (v - self.ext).signum(); self.ext = v; }
            return false;
        }
        if (v - self.ext) * self.dir > 0.0 { self.ext = v; }
        else if (self.ext - v) * self.dir >= amp { self.dir = -self.dir; self.ext = v; self.revs.push(t); }
        self.revs.retain(|&r| t - r <= SHAKE_WINDOW);
        self.revs.len() >= 4
    }
}
#[derive(Default, Clone)]
pub struct Shake { x: Swing, y: Swing, t: f32 }
impl Shake {
    pub fn new() -> Shake { Shake::default() }
    /// One frame of the hand at `p` (pixels); true while it is being shaken.
    pub fn feed(&mut self, dt: f32, p: (f32, f32), amp: f32) -> bool {
        self.t += dt;
        let (a, b) = (self.x.feed(self.t, p.0, amp), self.y.feed(self.t, p.1, amp));
        a || b
    }
}

/// Damped springs of the frog's two rump cheeks: stiffness, damping per cheek (slightly different, so they never move in lockstep).
const JIG_K: [f32; 2] = [230.0, 190.0];
const JIG_C: [f32; 2] = [6.5, 5.5];
/// Advance the two cheek springs `(x, v)` by `dt`; x is the bulge (+) or squeeze (-), clamped to ±1.3.
pub fn jig_step(j: &mut [(f32, f32); 2], dt: f32) {
    let n = (dt / 0.004).ceil().max(1.0) as usize;
    let h = dt / n as f32;
    for _ in 0..n { for i in 0..2 {
        let (x, v) = j[i];
        let v = v + (-JIG_K[i] * x - JIG_C[i] * v) * h;
        j[i] = ((x + v * h).clamp(-1.3, 1.3), v);
    } }
}
pub fn jig_at_rest(j: &[(f32, f32); 2]) -> bool { j.iter().all(|&(x, v)| x.abs() < 0.015 && v.abs() < 0.2) }

/// What the mouse is doing to this pet right now (the host decides which pet, if any).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag { None, Start((f32, f32)), Hold((f32, f32)), Release }

/// Everything the pet knows about this moment.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub w: f32, pub h: f32, pub k: f32,
    pub hour: u32,
    pub items: &'a [Item],
    pub bin_full: bool,
    /// Cursor in backbuffer pixels, only while the desktop is in front.
    pub cursor: Option<(f32, f32)>,
    pub cursor_still_s: f32,
    pub click_frog: bool,
    /// Double-click on empty desktop: drop food there.
    pub dbl: Option<(f32, f32)>,
    pub hunt: bool,
    pub ar: bool,
    // settings
    /// Size factor (1.0 = normal) and energy factor (1.0 = normal).
    pub scale: f32, pub energy: f32,
    pub eat: Freq, pub talk: Freq,
    pub night_sleep: bool,
    /// Backbuffer y of the line above the taskbar when the pet may not roam.
    pub floor: Option<f32>,
    pub drag: Drag,
    /// Moods and reactions on (the setting).
    pub moods: bool,
    /// The pets are on the overlay above the icons (file verbs and the nest need it), the tools are on, how often it reaches for one (1.0 = normal).
    pub over: bool, pub tools: bool, pub mischief: f32,
    /// Where this pet's own nest is (backbuffer px), where the colony's other homes are (a nest is never put on one of them), and the line above the taskbar.
    pub nest: Option<(f32, f32)>, pub other_homes: &'a [(f32, f32)], pub bottom: f32,
    /// The toys Nader summoned.
    pub toys: &'a [super::toybox::ToyBody],
    /// The other pets of the colony (never this one); empty for a lone pet.
    pub mates: &'a [colony::Mate],
}

impl<'a> World<'a> {
    /// A plain world: noon, nothing on the desktop, every setting at its default.
    pub fn plain(w: f32, h: f32, k: f32, hour: u32, items: &'a [Item]) -> World<'a> {
        World { w, h, k, hour, items, bin_full: false, cursor: None, cursor_still_s: 0.0, click_frog: false, dbl: None, hunt: true, ar: false,
            scale: 1.0, energy: 1.0, eat: Freq::Normal, talk: Freq::Normal, night_sleep: true, floor: None, drag: Drag::None, moods: true,
            over: false, tools: false, mischief: 1.0, nest: None, other_homes: &[], bottom: h, toys: &[], mates: &[] }
    }
    fn kp(&self) -> f32 { self.k * self.scale }
    fn mood(&self) -> Mood {
        let m = mood(self.hour);
        if !self.night_sleep && m == Mood::Asleep { Mood::Tired } else { m }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Act { Rest(f32), Travel { to: (f32, f32), then: Goal }, Do { goal: Goal, dur: f32 }, Jump, Sleep, Held, Fall }

/// Where a leaping animal is in one leap.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hop { Crouch, Air { from: (f32, f32), to: (f32, f32), dur: f32, apex: f32 }, Land }
const CROUCH_S: f32 = 0.18;
const LAND_S: f32 = 0.14;

/// Which set of frames to show. The painter turns it into a row of the animal's sprite sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Anim {
    Idle,
    /// Walking or running: the step cycle is `Pose::cycle`.
    Walk,
    /// Anticipation before a leap, the first and last part of the air time, and the landing.
    Crouch, Launch, Air, Land,
    Eat(EatKind),
    /// Penguin on its belly.
    Slide,
    /// Picked up: the legs wiggle.
    Held,
    /// Cricket chirping.
    Chirp,
    /// Hands over the ears.
    Ears,
    /// The frog pulls at an icon with both hands, slips and lands on its bottom (`tug_stage` of `Pose::t`).
    Tug,
}

/// An eating animation in progress: `t` seconds in, aimed at `target`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eating { pub kind: EatKind, pub t: f32, pub target: (f32, f32) }

/// Sounds the pet asks for; the host plays them (so the tests stay silent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sfx {
    Voice, Step, Eat(EatKind), Pickup, Drop,
    /// A leaping animal (frog, cricket) leaves the ground / touches down.
    Jump, Land,
    /// The pet's reaction call to a feeling (Content = its plain voice).
    React(Feel),
    /// A speech bubble just appeared: a short call of the animal, in the feeling it has now.
    Bubble(Feel),
    /// The marker on the paper (a real recording of a felt-tip; the same for every animal).
    Scribble,
}

/// What to draw this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub species: Species,
    pub x: f32, pub y: f32, pub lift: f32,
    /// Direction it faces on the screen, radians (0 = right, π/2 = towards the viewer).
    pub heading: f32,
    /// Squash and stretch along the body: below 0 squashed (crouch, landing), above 0 stretched (take-off).
    pub squash: f32,
    pub anim: Anim,
    /// Seconds in the current action (drives the wiggle when held).
    pub t: f32,
    /// Step cycle in radians (legs, tail, waddle).
    pub cycle: f32,
    /// Pupil direction (-1..1) or None for closed eyes.
    pub look: Option<(f32, f32)>,
    pub eat: Option<Eating>,
    pub bubble: Option<String>,
    pub zz: bool, pub cap: bool, pub dig: bool,
    /// The food the pet is after (a fly, a beetle, a leaf, a fish).
    pub fly: Option<(f32, f32)>,
    /// Size factor.
    pub scale: f32,
    /// How it feels, the face that shows it, how hungry it is (1.0 = hungry enough to hunt), the bulge of its two rump
    /// cheeks (-1.3..1.3) and a running clock in seconds (drives the little marks: hearts, steam, stars).
    pub feel: Feel, pub face: Face, pub hunger: f32, pub cheeks: [f32; 2], pub fx: f32,
    /// Round 3: the toy it plays with, the prey it hunts, what it holds, and the icon rect it hides behind (drawn cut out).
    pub prop: Option<PropPose>, pub lure: Option<Lure>, pub gear: Option<Gear>, pub cut: Option<[f32; 4]>,
    /// Round 5: which pet of the colony this is (0 main, 1 kinder and brighter, 2 grumpier and dimmer): the painter tints by it.
    pub slot: u8,
    /// Where a leap is: 0..1 gathering, 1..2 in the air, 2..3 landing; below 0 when it does not leap (smooth in-between frames).
    pub hop: f32,
}

/// The tug at an icon, `t` seconds in: 0 takes hold, 1 pulls, 2 slips, 3 sits there; and how far through that stage it is.
pub fn tug_stage(t: f32) -> (u8, f32) {
    const ENDS: [f32; 3] = [0.6, 2.4, 2.75];
    if t < ENDS[0] { (0, t / ENDS[0]) } else if t < ENDS[1] { (1, (t - ENDS[0]) / (ENDS[1] - ENDS[0])) } else if t < ENDS[2] { (2, (t - ENDS[1]) / (ENDS[2] - ENDS[1])) } else { (3, 1.0) }
}

impl Pose {
    /// A resting pose of `sp` at the origin (for previews and tests).
    pub fn at_rest(sp: Species) -> Pose {
        Pose { species: sp, x: 0.0, y: 0.0, lift: 0.0, heading: 0.5, squash: 0.0, anim: Anim::Idle, t: 0.0, cycle: 1.0, look: Some((0.6, 0.3)),
            eat: None, bubble: None, zz: false, cap: false, dig: false, fly: None, scale: 1.0,
            feel: Feel::Content, face: Face::Plain, hunger: 0.0, cheeks: [0.0; 2], fx: 0.0, prop: None, lure: None, gear: None, cut: None, slot: 0, hop: -1.0 }
    }
}

pub struct Pet {
    pub species: Species,
    /// Which pet of the colony it is (0 main, 1 kinder, 2 grumpier): its personality and colour (`colony`).
    pub slot: u8,
    soc: social::Social,
    x: f32, y: f32, heading: f32, lift: f32, squash: f32, cycle: f32, breath: f32,
    hop: Hop, ht: f32,
    act: Act, t: f32,
    pub hunger: f32,
    bubble: Option<(String, f32)>,
    eat_target: Option<(f32, f32)>,
    /// How the meal in `eat_target` is eaten (the lizard bites its food but catches the hunt's fly with its tongue).
    eat_as: EatKind,
    fly: Option<(f32, f32)>,
    hunt_cool: f32,
    blink: f32,
    bin_was_full: bool,
    dig: bool,
    rng: u32,
    // movement state
    moving: bool, frozen: bool, slide: bool, burst: i32,
    /// Pulling at an icon (`Anim::Tug`).
    tug: bool,
    /// Hands over its ears (`Anim::Ears`), and the speed it runs or slides at in the chase (px/s).
    ears: bool, run: (f32, f32),
    // held and falling
    grab_off: (f32, f32), vy: f32,
    /// Seconds since the last hard landing (drives the damped wobble).
    settle: f32,
    chirp: f32,
    did_sfx: bool,
    sfx: Vec<Sfx>,
    cur: Anim,
    // feelings
    /// Valence, -1 (furious) .. 1 (delighted); decays to 0.
    v: f32,
    /// Ages in seconds of the clicks of the current burst.
    clicks: Vec<f32>,
    /// Seconds of dizziness left.
    dizzy: f32,
    held_t: f32, shake: Shake, shaken: bool,
    feel_prev: Feel, mood_cool: f32, moods_on: bool, was_hungry: bool,
    clock: f32,
    /// The rump cheeks' springs (position, velocity) and the time to the next idle wiggle.
    jig: [(f32, f32); 2], wig: f32,
    /// Sounds due after a delay (a happy call after a meal).
    later: Vec<(f32, Sfx)>,
    // round 3: toys, prey, marker, verbs, nest
    fdt: f32, hop_t: f32, tool_cool: f32, nest_due: f32, doze: bool, did_tag: bool,
    toy: Option<play::Toy>, lure_at: Option<(f32, f32)>, gear: Option<Gear>, cut: Option<[f32; 4]>, ink: Option<(Vec<super::tools::StrokeSpec>, (f32, f32))>,
    carrying: bool, carry_off: (f32, f32), nest_now: (f32, f32), nest_to: Option<(f32, f32)>, ev: Vec<Ev>,
}

impl Pet {
    pub fn new(seed: u32, w: f32, h: f32) -> Pet {
        Pet { species: Species::Frog, slot: 0, soc: social::Social::new(), x: w * 0.5, y: h * 0.6, heading: 0.6, lift: 0.0, squash: 0.0, cycle: 0.0, breath: 0.0,
            hop: Hop::Crouch, ht: 0.0, act: Act::Rest(2.0), t: 0.0, hunger: 0.0,
            bubble: None, eat_target: None, eat_as: EatKind::Swallow, fly: None, hunt_cool: 0.0, blink: 3.0, bin_was_full: false, dig: false, rng: seed | 1,
            moving: false, frozen: false, slide: false, tug: false, ears: false, run: (0.0, 0.0), burst: -1, grab_off: (0.0, 0.0), vy: 0.0, settle: 10.0, chirp: 0.0, did_sfx: false,
            sfx: Vec::new(), cur: Anim::Idle,
            v: 0.0, clicks: Vec::new(), dizzy: 0.0, held_t: 0.0, shake: Shake::new(), shaken: false, feel_prev: Feel::Content, mood_cool: 0.0,
            moods_on: true, was_hungry: false, clock: 0.0, jig: [(0.0, 0.0); 2], wig: 4.0, later: Vec::new(),
            fdt: 0.0, hop_t: 0.0, tool_cool: 20.0, nest_due: 120.0 + (seed % 90) as f32, doze: false, did_tag: false, toy: None, lure_at: None, gear: None, cut: None, ink: None,
            carrying: false, carry_off: (0.0, 0.0), nest_now: (0.0, 0.0), nest_to: None, ev: Vec::new() }
    }

    /// Put the pet at a spot (several pets start apart).
    pub fn place(&mut self, x: f32, y: f32) { self.x = x; self.y = y; }
    pub fn pos(&self) -> (f32, f32) { (self.x, self.y) }
    pub fn is_held(&self) -> bool { matches!(self.act, Act::Held) }
    /// The sounds asked for since the last call.
    pub fn drain_sfx(&mut self) -> Vec<Sfx> { std::mem::take(&mut self.sfx) }
    /// What the pet asked for on the overlay since the last call.
    pub fn drain_events(&mut self) -> Vec<Ev> { std::mem::take(&mut self.ev) }
    /// How it feels now (always Content while moods are off).
    pub fn feel(&self) -> Feel { if self.moods_on { feel_of(self.v, self.dizzy) } else { Feel::Content } }
    /// Hunger as a fraction of "hungry enough to hunt" (may pass 1.0) for the status page.
    pub fn hunger_level(&self) -> f32 { self.hunger / HUNGRY }
    /// Its own call for the way it feels: the plain voice when content.
    fn voice(&self) -> Sfx { match self.feel() { Feel::Content => Sfx::Voice, f => Sfx::React(f) } }
    /// Push both rump cheeks (they are springs: the same kick moves them a little differently).
    fn kick(&mut self, a: f32, b: f32) { self.jig[0].1 += a; self.jig[1].1 += b; }
    fn joy(&mut self, d: f32) { if self.moods_on { let d = if d > 0.0 && self.slot != 0 { d * colony::persona(self.slot).joy } else { d }; self.v = (self.v + d).clamp(-1.0, 1.0); } }

    fn roll(&mut self) -> u32 { // xorshift32
        let mut x = self.rng; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.rng = x; x
    }
    fn rand(&mut self, lo: f32, hi: f32) -> f32 { lo + (self.roll() % 10_000) as f32 / 10_000.0 * (hi - lo) }

    fn say(&mut self, s: impl Into<String>, secs: f32) { self.bubble = Some((s.into(), secs)); self.sfx.push(Sfx::Bubble(self.feel())); }
    /// A line nobody asked for: skipped when the pet is set to talk rarely.
    fn chat(&mut self, s: impl Into<String>, secs: f32, w: &World) { if w.talk != Freq::Rare { self.say(s, secs); } }

    fn set(&mut self, a: Act) {
        self.drop_tools(&a);
        self.act = a; self.t = 0.0; self.burst = -1; self.eat_target = None; self.dig = false;
        self.hop = Hop::Crouch; self.ht = 0.0; self.squash = 0.0; self.slide = false; self.did_sfx = false; self.frozen = false;
    }

    fn turn(&mut self, tx: f32, ty: f32) {
        if (tx - self.x).abs() + (ty - self.y).abs() > 1.0 { self.heading = (ty - self.y).atan2(tx - self.x); }
    }

    /// One frame of a leaping animal's travel: crouch, fly, land, pause, repeat until `to`.
    fn leap(&mut self, dt: f32, to: (f32, f32), then: Goal, max: f32, pause: f32, w: &World) {
        let kp = w.kp();
        self.ht += dt;
        match self.hop {
            Hop::Crouch => {
                let (dx, dy) = (to.0 - self.x, to.1 - self.y);
                let d = dx.hypot(dy);
                if d < 1.0 { self.x = to.0; self.y = to.1; return self.arrive(then, w); }
                self.heading = dy.atan2(dx);
                // anticipation: the body sinks and gathers (eased), then the leap
                self.squash = -0.24 * ease_in_out(self.ht / CROUCH_S);
                if self.ht >= CROUCH_S {
                    let leg = d.min(max * kp);
                    self.hop = Hop::Air { from: (self.x, self.y), to: (self.x + dx / d * leg, self.y + dy / d * leg),
                        dur: (2.0 * leg / (G * kp)).sqrt(), apex: leg / 4.0 };
                    self.ht = 0.0;
                    self.kick(-5.0, -5.0);
                    self.sfx.push(Sfx::Jump);
                }
            }
            Hop::Air { from, to: land, dur, apex } => {
                let u = (self.ht / dur).min(1.0);
                self.x = from.0 + (land.0 - from.0) * u;
                self.y = from.1 + (land.1 - from.1) * u;
                self.lift = 4.0 * apex * u * (1.0 - u); // = v0·t − ½g·t²
                self.squash = 0.25 * (1.0 - 2.0 * u).max(0.0);
                if u >= 1.0 { self.lift = 0.0; self.squash = -0.28; self.hop = Hop::Land; self.ht = 0.0; self.kick(9.0, 9.0); self.sfx.push(Sfx::Land); }
            }
            Hop::Land => {
                // follow-through: the squash overshoots once and settles
                self.squash = -0.28 * (-9.0 * self.ht).exp() * (16.0 * self.ht).cos();
                if self.ht >= LAND_S + pause { self.hop = Hop::Crouch; self.ht = 0.0; }
            }
        }
    }

    /// One frame of walking, scurrying or waddling towards `to`. `stride` = logical units per step cycle.
    fn walk(&mut self, dt: f32, to: (f32, f32), then: Goal, speed: f32, stride: f32, w: &World) {
        let kp = w.kp();
        let (dx, dy) = (to.0 - self.x, to.1 - self.y);
        let d = dx.hypot(dy);
        let mv = speed * kp * dt;
        if d <= mv.max(1.0) { self.x = to.0; self.y = to.1; return self.arrive(then, w); }
        self.heading = dy.atan2(dx);
        self.x += dx / d * mv; self.y += dy / d * mv;
        self.cycle += mv / kp * TAU / stride;
        self.moving = true;
    }

    /// Where to stand for a goal.
    fn spot(&mut self, g: Goal, w: &World) -> (f32, f32) {
        let it = |i: usize| &w.items[i.min(w.items.len().saturating_sub(1))];
        let beside = |i: &Item| if i.r + 30.0 * w.k < w.w { (i.r + 22.0 * w.k, i.b - 6.0 * w.k) } else { (i.l - 22.0 * w.k, i.b - 6.0 * w.k) };
        let mut p = match g {
            Goal::Wander => (self.rand(0.0, w.w), self.rand(0.0, w.h)),
            Goal::Bin => w.items.iter().find(|i| i.kind == Kind::Bin).map(|i| (i.cx(), i.t + (i.b - i.t) * 0.55)).unwrap_or((self.x, self.y)),
            Goal::Tongue(i) => beside(it(i)),
            Goal::Visit(i) => { let i = it(i); (i.cx(), i.t + (i.b - i.t) * 0.5) }
            Goal::Name(i) => { let i = it(i); (i.cx(), i.b + 40.0 * w.k) }
            Goal::Hunt => w.cursor.map(|(cx, cy)| { let d = if cx > self.x { -1.0 } else { 1.0 }; (cx + d * 70.0 * w.kp(), cy + 30.0 * w.k) }).unwrap_or((self.x, self.y)),
            Goal::Avoid => w.cursor.map(|(cx, cy)| { let (dx, dy) = (self.x - cx, self.y - cy); let d = dx.hypot(dy).max(1.0);
                (self.x + dx / d * 300.0 * w.kp(), self.y + dy / d * 220.0 * w.kp()) }).unwrap_or((self.x, self.y)),
            Goal::Verb(_) | Goal::Home | Goal::MoveNest | Goal::NestPut | Goal::Play | Goal::Stalk | Goal::Scribble(_) | Goal::Dress(_) | Goal::Fetch => self.spot_extra(g, w),
            Goal::Social(s, b) => self.spot_social(s, b, w),
            Goal::Clock => self.spot_friends(g, w),
            Goal::Chase => (self.x, self.y),
            Goal::Fly => self.fly.map(|(fx, fy)| {
                // where the feet stand so the mouth reaches the food: the penguin's beak, bent down in the dip, reaches ~40 px out and ~27 px up
                let (dx, dy) = if self.species == Species::Penguin { (48.0 * w.kp(), 27.0 * w.kp()) } else { (self.species.food_gap() * w.kp(), 20.0 * w.k) };
                (fx - (fx - self.x).signum() * dx, fy + dy)
            }).unwrap_or((self.x, self.y)),
        };
        if let Some(fy) = w.floor { p.1 = fy; }
        clamp(p, w.w, w.h, w.kp(), self.species)
    }

    fn begin(&mut self, g: Goal, w: &World) {
        let to = self.spot(g, w);
        self.go(to, g, w);
    }

    fn go(&mut self, to: (f32, f32), g: Goal, w: &World) {
        self.set(Act::Travel { to, then: g });
        // a long way on the ice: the penguin sometimes goes on its belly
        if self.species == Species::Penguin {
            let d = (to.0 - self.x).hypot(to.1 - self.y);
            self.slide = d > 260.0 * w.kp() && self.roll() % 3 == 0;
            if self.slide { self.sfx.push(Sfx::Step); }
        }
    }

    #[cfg(test)]
    fn begin_to(&mut self, to: (f32, f32), w: &World) { self.go(to, Goal::Wander, w); }

    fn arrive(&mut self, g: Goal, w: &World) {
        if g == Goal::Home && w.mood_asleep() { return self.set(Act::Sleep); } // home at night: to bed
        match g {
            Goal::Social(_, Bond::Bed) => return self.set(Act::Sleep), // beside the main pet, or away from the others
            Goal::Social(_, Bond::Away) => { let r = self.rest_for(w); return self.set(Act::Rest(r)); }
            _ => {}
        }
        let dur = self.extra_dur(g, w).or(Self::friends_dur(g)).unwrap_or(match g { Goal::Wander => 0.0, Goal::Visit(_) => 2.5, Goal::Bin => 6.0, Goal::Social(_, Bond::Follow) => 8.0, _ => 3.0 });
        if g == Goal::Bin { self.bin_was_full = w.bin_full; }
        let a = if dur == 0.0 { Act::Rest(self.rest_for(w)) } else { Act::Do { goal: g, dur } };
        self.set(a);
    }

    fn rest_for(&mut self, w: &World) -> f32 {
        let base = match w.mood() { Mood::Active => self.rand(3.0, 6.0), _ => self.rand(6.0, 12.0) };
        base / w.energy
    }

    pub fn step(&mut self, dt: f32, w: &World) {
        let dt = dt.clamp(0.0, 0.25);
        let kp = w.kp();
        let m = w.mood();
        self.fdt = dt;
        self.tool_cool = (self.tool_cool - dt).max(0.0);
        self.nest_due -= dt;
        self.t += dt;
        self.settle = (self.settle + dt).min(10.0);
        self.hunger += dt * HUNGER_PER_S * mul_of(w.eat);
        self.hunt_cool = (self.hunt_cool - dt).max(0.0);
        self.chirp = (self.chirp - dt).max(0.0);
        self.breath += dt * 2.2;
        self.blink -= dt;
        self.moving = false;
        self.clock = (self.clock + dt) % 10_000.0;
        self.moods_on = w.moods;
        if self.blink < -0.15 { let slow = if w.moods && self.hunger < SATED { 1.8 } else { 1.0 }; self.blink = self.rand(2.5, 6.0) * slow; }
        if let Some((_, left)) = &mut self.bubble { *left -= dt; if *left <= 0.0 { self.bubble = None; } }
        if self.lift > 0.0 && !matches!(self.act, Act::Travel { .. } | Act::Jump | Act::Held | Act::Fall) { self.lift = 0.0; }
        self.mood_tick(dt, w);
        jig_step(&mut self.jig, dt);
        self.wig -= dt;
        if self.wig <= 0.0 {
            let happy = self.feel() == Feel::Happy;
            self.wig = if happy { self.rand(1.5, 3.5) } else { self.rand(3.5, 8.0) };
            if matches!(self.act, Act::Rest(_) | Act::Do { .. }) { self.kick(7.0, -7.0); }
        }
        for e in &mut self.later { e.0 -= dt; }
        let due: Vec<Sfx> = self.later.iter().filter(|e| e.0 <= 0.0).map(|e| e.1).collect();
        self.later.retain(|e| e.0 > 0.0);
        self.sfx.extend(due);

        // picked up with the mouse: from any state, even asleep or mid-air
        if let Drag::Start(c) = w.drag {
            if !self.is_held() {
                self.grab_off = (self.x - c.0, self.y - c.1);
                self.set(Act::Held);
                self.held_t = 0.0; self.shake = Shake::new(); self.shaken = false;
                self.kick(6.0, -6.0);
                self.sfx.push(Sfx::Pickup);
                self.say(line(Line::Held, w.ar, self.species), 2.4);
            }
        }
        if let Some(p) = w.dbl { if !self.hand_on_meal(p, w) { self.fly = Some(p); if m != Mood::Asleep && !self.is_held() && self.act != Act::Fall { self.begin(Goal::Fly, w); } } }
        if !w.mates.is_empty() { self.colony_frame(dt, m, w); }
        if w.click_frog && !self.is_held() {
            if m == Mood::Asleep { let s = line(Line::Grumble, w.ar, self.species); self.say(s, 2.5); }
            else { self.click(w); }
        }
        let busy = matches!(self.act, Act::Held | Act::Fall);
        self.extra_frame(w);
        let heading_home = matches!(self.act, Act::Travel { then: Goal::Home | Goal::Social(_, Bond::Bed), .. }) || self.carrying;
        if m == Mood::Asleep && !matches!(self.act, Act::Sleep) && !busy && !heading_home {
            // at night the pet goes to its nest first, then sleeps there
            match self.home_spot(w) {
                Some(h) if (h.0 - self.x).hypot(h.1 - self.y) > 30.0 * kp => self.begin(Goal::Home, w),
                Some(_) => self.set(Act::Sleep),
                None => self.bedtime(w), // no nest: beside the main pet, or away from the others
            }
        }
        if m != Mood::Asleep && self.act == Act::Sleep { self.set(Act::Rest(1.0)); }

        match self.act.clone() {
            Act::Sleep => {}
            Act::Held => match w.drag {
                Drag::Start(c) | Drag::Hold(c) => {
                    let (tx, ty) = (c.0 + self.grab_off.0, c.1 + self.grab_off.1);
                    let a = 1.0 - (-dt * 20.0).exp(); // follows the hand a hair late
                    self.x += (tx - self.x) * a; self.y += (ty - self.y) * a;
                    let p = clamp((self.x, self.y), w.w, w.h, kp, self.species);
                    self.x = p.0; self.y = p.1;
                    self.lift += (HELD_LIFT * kp - self.lift) * (1.0 - (-dt * 14.0).exp());
                    self.squash = 0.07 * (self.t * 9.0).sin(); // it dangles and struggles
                    self.held_t += dt;
                    if w.moods {
                        if self.shake.feed(dt, c, 30.0 * w.k) {
                            if !self.shaken { self.shaken = true; self.v = (self.v - 0.3).max(-1.0); self.kick(8.0, -8.0); }
                            self.dizzy = DIZZY_S;
                        } else if self.held_t > 6.0 && self.v > -0.45 { self.v = -0.45; } // a long carry is annoying
                    }
                }
                _ => {
                    // a gentle lift is nice; a shake was not
                    if w.moods && !self.shaken && (0.3..=6.0).contains(&self.held_t) { self.v = (self.v + 0.5).min(1.0); }
                    self.vy = 0.0; self.set(Act::Fall);
                }
            },
            Act::Fall => {
                self.vy += G * kp * dt;
                self.lift -= self.vy * dt;
                if self.lift <= 0.0 {
                    self.lift = 0.0; self.settle = 0.0;
                    self.kick(14.0, 12.0);
                    self.sfx.push(Sfx::Drop);
                    if self.dizzy > 0.0 && w.moods { self.later.push((0.4, Sfx::React(Feel::Dizzy))); } // it lands still dizzy
                    self.set(Act::Rest(1.4));
                    if w.talk != Freq::Rare { let s = line(Line::Dropped, w.ar, self.species); self.say(s, 1.8); }
                }
            }
            Act::Jump => {
                // straight up and down under the same gravity: apex h takes √(8h/g) in the air
                let u = (self.t - CROUCH_S) / (8.0 * JUMP / G).sqrt();
                if u < 0.0 { self.squash = -0.24 * ease_in_out(self.t / CROUCH_S); }
                else if u < 1.0 {
                    self.lift = 4.0 * JUMP * kp * u * (1.0 - u);
                    self.squash = 0.25 * (1.0 - 2.0 * u).max(0.0);
                } else { self.lift = 0.0; self.settle = 0.0; self.kick(8.0, 8.0); self.set(Act::Rest(1.5)); }
            }
            Act::Rest(d) => {
                self.rest_mood(dt, w);
                // food still waiting (a carry or a nap interrupted the trip): go and eat it first
                if self.t >= d && self.dizzy <= 0.0 && self.fly.is_some() && m != Mood::Asleep { self.begin(Goal::Fly, w); }
                else if self.t >= d && self.dizzy <= 0.0 {
                    let resting = w.cursor.is_some() && w.cursor_still_s >= 1.0 && self.hunt_cool == 0.0;
                    let r = self.roll();
                    let items: &[Item] = if w.floor.is_some() { &[] } else { w.items };
                    let g = pick(m, self.hunger, resting, w.hunt, items, r, w.eat, w.talk);
                    if m == Mood::Sleepy && r % 5 == 0 { let s = line(Line::Yawn, w.ar, self.species); self.chat(s, 2.0, w); }
                    // now and then it makes its own sound (a croak, a chirp ...), in the voice of its mood
                    let every = match w.talk { Freq::Rare => 0, Freq::Normal => 11, Freq::Often => 4 };
                    if every > 0 && (r / 13) % every == 0 { let v = self.voice(); self.sfx.push(v); self.chirp = 1.0; if w.talk == Freq::Often && self.bubble.is_none() { let s = sound(self.species, w.ar); self.say(s, 1.5); } }
                    let f = self.feel();
                    let near = w.cursor.is_some_and(|c| (c.0 - self.x).hypot(c.1 - self.y) < 360.0 * kp);
                    if f == Feel::Angry && near { self.begin(Goal::Avoid, w); }                       // keeps away from the hand
                    else if f == Feel::Angry && w.over && w.nest.is_some() && r % 3 != 0 { self.begin(Goal::Home, w); }                  // an angry pet goes home
                    else if f == Feel::Angry && r % 3 == 0 { self.set(Act::Jump); self.kick(-5.0, -5.0); self.sfx.push(Sfx::React(f)); } // a stomp
                    else if f == Feel::Happy && r % 3 == 0 { self.set(Act::Jump); self.kick(-5.0, -5.0); }                                  // a happy hop
                    else if let Some(sg) = self.social_goal(w) { self.begin(sg, w); }                                                       // with another pet
                    else {
                        let extra = if g == Goal::Hunt || f == Feel::Angry { None } else { self.extra_goal(w, m) };
                        self.begin(extra.unwrap_or(g), w);
                    }
                }
            }
            Act::Travel { to, then } => {
                let active = m == Mood::Active;
                let e = w.energy;
                let body = self.species.body();
                match body.gait {
                    Gait::Leap { max } => {
                        let d = (to.0 - self.x).hypot(to.1 - self.y);
                        match body.walk {
                            // a cricket walks a short way on its six legs instead of leaping
                            Some((speed, stride, below)) if matches!(self.hop, Hop::Crouch) && d < below * kp => {
                                self.ht = 0.0;
                                self.walk(dt, to, then, speed * e * if active { 1.0 } else { 0.7 }, stride, w);
                            }
                            _ => { self.leap(dt, to, then, if active { max } else { max * 0.6 }, (if active { 0.35 } else { 0.9 }) / e, w) }
                        }
                    }
                    Gait::Scurry { speed, stride } => {
                        self.ht += dt;
                        // a lizard runs for half a second (quick start, soft stop), then freezes
                        let u = (self.ht % 1.1) / 0.5;
                        self.frozen = u >= 1.0;
                        let id = (self.ht / 1.1).floor() as i32;
                        if id != self.burst { self.burst = id; if id == 0 { self.sfx.push(Sfx::Step); } } // once per trip, not per burst
                        let v = if self.frozen { 0.0 } else { (std::f32::consts::PI * u).sin().max(0.0).powf(0.6) * 1.25 };
                        if self.frozen { self.arrive_if_near(to, then, w); } else { self.walk(dt, to, then, speed * v * e * if active { 1.0 } else { 0.6 }, stride, w); }
                    }
                    Gait::Waddle { speed, stride } => {
                        self.ht += dt;
                        if self.slide {
                            // belly slide: eases into speed, glides, slows into the spot
                            let d = (to.0 - self.x).hypot(to.1 - self.y);
                            let v = ease_out(self.ht / 0.35) * (0.3 + 0.7 * (d / (70.0 * kp)).min(1.0));
                            self.walk(dt, to, then, speed * 3.0 * v.max(0.12) * e, stride, w);
                            self.moving = false;
                        } else {
                            self.walk(dt, to, then, speed * e * if active { 1.0 } else { 0.6 }, stride, w);
                        }
                    }
                }
            }
            Act::Do { goal, dur } => {
                self.act_do(goal, w);
                if self.t >= dur && !self.after_do(goal, w) { let r = self.rest_for(w); self.set(Act::Rest(r)); }
            }
        }
        self.feel_change(w);
        self.cur = self.derive_anim();
    }

    /// Moods drift back to content; a click burst, a meal or a shake moves them (see `after_click`).
    fn mood_tick(&mut self, dt: f32, w: &World) {
        let hungry = self.hunger >= HUNGRY;
        if hungry && !self.was_hungry && w.moods { let s = line(Line::Hungry, w.ar, self.species); self.chat(s, 2.6, w); }
        self.was_hungry = hungry;
        if !w.moods { self.v = 0.0; self.dizzy = 0.0; self.clicks.clear(); self.feel_prev = Feel::Content; return; }
        let target = (if hungry { -0.2 } else { 0.0 }) + if self.slot != 0 { colony::persona(self.slot).bias } else { 0.0 };
        self.v += (target - self.v).clamp(-MOOD_DECAY * dt, MOOD_DECAY * dt);
        if !w.mates.is_empty() { self.catch_mood(dt, w); }
        self.dizzy = (self.dizzy - dt).max(0.0);
        for a in &mut self.clicks { *a += dt; }
        self.clicks.retain(|&a| a < CLICK_WINDOW);
        self.mood_cool = (self.mood_cool - dt).max(0.0);
    }

    /// The pet was clicked (and is awake): it jumps and answers in the voice of the mood the click puts it in.
    fn click(&mut self, w: &World) {
        self.set(Act::Jump);
        self.kick(-5.0, -5.0);
        self.chirp = 1.0;
        if w.moods {
            self.clicks.push(0.0);
            self.v = self.gain(after_click(self.v, self.clicks.len()));
            let f = self.feel();
            self.feel_prev = f; // answered here, not again by `feel_change`
            if f != Feel::Content {
                self.sfx.push(Sfx::React(f));
                let s = react_line(f, w.ar, self.species);
                self.say(s, 1.8);
                return;
            }
        }
        self.sfx.push(Sfx::Voice);
        let s = sound(self.species, w.ar);
        self.say(s, 1.5);
    }

    /// A new feeling (not from a click) gets its call and its line, at most once every five seconds.
    fn feel_change(&mut self, w: &World) {
        let f = self.feel();
        if f == self.feel_prev { return; }
        self.feel_prev = f;
        if (self.mood_cool > 0.0 && f != Feel::Dizzy) || f == Feel::Content || matches!(self.act, Act::Sleep) { return; } // a shake is always answered
        self.mood_cool = 5.0;
        self.sfx.push(Sfx::React(f)); // before the bubble, so the call wins the one-second gap over the bubble's own sound
        let s = react_line(f, w.ar, self.species);
        if matches!(f, Feel::Angry | Feel::Dizzy) { self.say(s, 2.4); } else { self.chat(s, 2.4, w); }
    }

    /// What a resting pet does with its feelings: a dizzy one staggers in wobbling circles; an angry one turns its back on the cursor.
    fn rest_mood(&mut self, dt: f32, w: &World) {
        if !w.moods { return; }
        let kp = w.kp();
        if self.dizzy > 0.0 {
            self.heading += dt * (1.4 + 1.6 * (self.clock * 3.1).sin());
            let sp = 26.0 * kp * dt * (0.6 + 0.6 * (self.clock * 5.0).sin());
            self.x += self.heading.cos() * sp; self.y += self.heading.sin() * sp;
            if let Some(fy) = w.floor { self.y = fy; }
            let p = clamp((self.x, self.y), w.w, w.h, kp, self.species);
            self.x = p.0; self.y = p.1;
            self.cycle += sp / kp * TAU / 22.0;
            self.moving = true;
        } else if self.feel() == Feel::Angry {
            if let Some(c) = w.cursor { self.heading = turn_toward(self.heading, (self.y - c.1).atan2(self.x - c.0), 3.0 * dt); }
        }
    }

    fn arrive_if_near(&mut self, to: (f32, f32), then: Goal, w: &World) {
        if (to.0 - self.x).hypot(to.1 - self.y) <= 1.0 { self.x = to.0; self.y = to.1; self.arrive(then, w); }
    }

    /// Start (or continue) the species' own way of eating at `target`.
    fn eating(&mut self, target: (f32, f32)) {
        let kind = self.eat_kind_now();
        self.eat_as = kind;
        self.eat_target = (self.t < eat_len(kind)).then_some(target);
        if !self.did_sfx { self.did_sfx = true; self.sfx.push(Sfx::Eat(self.species.eat_kind())); }
    }

    fn act_do(&mut self, g: Goal, w: &World) {
        let first = self.t <= 0.0001 + 1.0 / 240.0 || self.bubble.is_none() && self.t < 0.3;
        let item = |i: usize| w.items.get(i);
        let len = eat_len(self.species.eat_kind());
        match g {
            Goal::Bin => {
                if self.bin_was_full && !w.bin_full { let s = line(Line::BinEmptied, w.ar, self.species); self.say(s, 2.5); self.bin_was_full = false; }
                self.dig = bin_act(w.bin_full) == BinAct::Dig;
                if first { let s = line(if self.dig { Line::BinFull } else { Line::BinNap }, w.ar, self.species); self.say(s, 3.0); }
            }
            Goal::Tongue(i) => if let Some(it) = item(i) {
                let tg = (it.cx(), it.t + (it.b - it.t) * 0.35);
                self.turn(tg.0, tg.1);
                self.eating(tg);
                if self.t >= len && self.bubble.is_none() {
                    let ext = if let Kind::File(e) = &it.kind { e.clone() } else { String::new() };
                    self.hunger = (self.hunger - 0.5).max(0.0); self.joy(0.3); // a (pretend) snack
                    self.say(burp(&ext, w.ar, self.species), 2.5);
                }
            },
            Goal::Visit(i) => if let Some(it) = item(i) {
                if self.t >= 1.5 && self.bubble.is_none() {
                    let n = it.name.to_lowercase();
                    let l = if n == "downloads" || it.name == "التنزيلات" { Line::Downloads }
                        else if n == "desktop" || it.name == "سطح المكتب" { Line::DesktopDir } else { Line::Hello };
                    let s = line(l, w.ar, self.species);
                    self.chat(s, 2.5, w);
                    self.y = (it.b + 30.0 * w.k).min(w.h - 8.0 * w.k); // pops out below the icon
                }
            },
            Goal::Name(i) => if let Some(it) = item(i) { if first { let s = naming(&it.name, &it.kind, w.ar, self.species); self.chat(s, 3.0, w); } },
            Goal::Hunt => {
                self.hunt_cool = 40.0;
                if let Some(c) = w.cursor { self.turn(c.0, c.1); self.eating(c); }
                if self.t >= len && self.bubble.is_none() { let l = if self.roll() % 2 == 0 { Line::Missed } else { Line::NotFood }; let s = line(l, w.ar, self.species); self.say(s, 2.0); }
            }
            Goal::Fly => {
                if let Some(f) = self.fly { self.turn(f.0, f.1); self.eating(f); }
                if self.t >= len * 0.7 && self.fly.is_some() {
                    self.fly = None; self.hunger = 0.0; self.joy(0.7);
                    if w.moods { self.later.push((1.1, Sfx::React(Feel::Happy))); } // after the bite, so the two calls do not collide
                    let s = line(Line::Yum, w.ar, self.species); self.say(s, 2.0);
                }
            }
            Goal::Wander | Goal::Avoid => {}
            Goal::Verb(_) | Goal::Home | Goal::MoveNest | Goal::NestPut | Goal::Play | Goal::Stalk | Goal::Scribble(_) | Goal::Dress(_) | Goal::Fetch => self.act_extra(g, w),
            Goal::Social(s, b) => self.act_social(s, b, w),
            Goal::Chase => self.chase_frame(w),
            Goal::Clock => self.clock_frame(w),
        }
    }

    /// How it eats now: the lizard bites its food, but catches the fly of the hunt (on its thread) with its tongue.
    fn eat_kind_now(&self) -> EatKind {
        if self.species == Species::Lizard && self.lure_at.is_some() { EatKind::Tongue } else { self.species.eat_kind() }
    }

    fn derive_anim(&self) -> Anim {
        let kind = self.eat_as;
        match &self.act {
            Act::Held => Anim::Held,
            Act::Fall => Anim::Air,
            Act::Sleep => Anim::Idle,
            Act::Jump => {
                let u = (self.t - CROUCH_S) / (8.0 * JUMP / G).sqrt();
                if u < 0.0 { Anim::Crouch } else if u < 0.18 { Anim::Launch } else if u < 0.8 { Anim::Air } else { Anim::Land }
            }
            Act::Travel { .. } => match self.hop {
                _ if self.moving => if self.slide { Anim::Slide } else { Anim::Walk },
                _ if self.slide => Anim::Slide,
                _ if self.frozen => Anim::Idle,
                Hop::Crouch if matches!(self.species.body().gait, Gait::Leap { .. }) => if self.squash < -0.02 { Anim::Crouch } else { Anim::Idle },
                Hop::Air { dur, .. } => { let u = self.ht / dur; if u < 0.18 { Anim::Launch } else if u > 0.8 { Anim::Land } else { Anim::Air } }
                Hop::Land => if self.ht < LAND_S + 0.06 { Anim::Land } else { Anim::Idle },
                _ => Anim::Idle,
            },
            Act::Do { goal: Goal::Verb(_), .. } if self.tug => Anim::Tug,
            Act::Do { goal: Goal::Social(_, Bond::Listen), .. } if self.ears => Anim::Ears,
            Act::Do { .. } => if self.eat_target.is_some() { Anim::Eat(kind) } else if self.slide { Anim::Slide }
                else if self.chirp > 0.0 && self.species == Species::Cricket { Anim::Chirp } else if self.lift > 1.0 { Anim::Air } else if self.moving { Anim::Walk } else { Anim::Idle },
            Act::Rest(_) => if self.chirp > 0.0 && self.species == Species::Cricket { Anim::Chirp } else if self.moving { Anim::Walk } else { Anim::Idle },
        }
    }

    /// `Pose::hop` of a leaping animal.
    fn hop_phase(&self) -> f32 {
        match self.act {
            Act::Jump => { let u = (self.t - CROUCH_S) / (8.0 * JUMP / G).sqrt(); if u < 0.0 { (self.t / CROUCH_S).clamp(0.0, 0.999) } else { 1.0 + u.min(0.999) } }
            Act::Travel { .. } if matches!(self.species.body().gait, Gait::Leap { .. }) && !self.moving && !self.frozen => match self.hop {
                Hop::Crouch => (self.ht / CROUCH_S).clamp(0.0, 0.999),
                Hop::Air { dur, .. } => 1.0 + (self.ht / dur).clamp(0.0, 0.999),
                Hop::Land => if self.ht < LAND_S + 0.06 { 2.0 + self.ht / (LAND_S + 0.06) } else { -1.0 },
            },
            _ => -1.0,
        }
    }

    pub fn pose(&self, w: &World) -> Pose {
        let mood = w.mood();
        let asleep = matches!(self.act, Act::Sleep) || matches!(self.act, Act::Do { goal: Goal::Bin, .. }) && !self.dig && self.t > 1.0
            || matches!(self.act, Act::Do { goal: Goal::Home, .. }) && self.t > 1.0 || self.doze && matches!(self.act, Act::Do { .. }) && self.t > 0.8;
        let kp = w.kp();
        let heading = if asleep && self.at_home(w) { self.species.home_heading().unwrap_or(self.heading) } else { self.heading }; // lies the way its home was made for
        let feel = self.feel();
        let held = matches!(self.act, Act::Held).then_some(self.held_t);
        let face = face_for(feel, self.hunger, held, asleep, w.moods);
        let look = if asleep { None } else if face == Face::Dizzy { Some(((self.clock * 9.0).cos(), (self.clock * 9.0).sin())) }
            else if self.blink < 0.0 { None } else if face == Face::Resigned { Some((0.0, 0.75)) } else {
            let target = self.eat_target.or(w.cursor);
            Some(target.map(|(tx, ty)| {
                let (dx, dy) = (tx - self.x, ty - (self.y - 30.0 * kp));
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                (dx / d, dy / d)
            }).unwrap_or((self.heading.cos() * 0.4, self.heading.sin() * 0.4)))
        };
        // never frozen: a resting body breathes; a hard landing wobbles once and settles
        let resting = matches!(self.act, Act::Rest(_) | Act::Sleep | Act::Do { .. });
        let wobble = if self.settle < 0.8 { -0.3 * (-7.0 * self.settle).exp() * (18.0 * self.settle).cos() } else { 0.0 };
        let squash = self.squash + wobble + if resting { (if asleep && self.species == Species::Penguin { 0.07 } else { 0.02 }) * self.breath.sin() } else { 0.0 } + if feel == Feel::Dizzy { 0.06 * (self.clock * 8.0).sin() } else { 0.0 };
        Pose { species: self.species, x: self.x, y: self.y, lift: self.lift, heading, squash, anim: self.cur, t: self.t, cycle: self.cycle, look,
            eat: self.eat_target.map(|target| Eating { kind: self.eat_as, t: self.t, target }),
            bubble: self.bubble.as_ref().map(|b| b.0.clone()), zz: asleep, cap: matches!(mood, Mood::Tired | Mood::Asleep),
            dig: self.dig, fly: self.fly, scale: w.scale,
            feel, face, hunger: self.hunger, cheeks: [self.jig[0].0, self.jig[1].0], fx: self.clock,
            prop: self.extra_pose().0, lure: self.extra_pose().1, gear: self.extra_pose().2, cut: self.extra_pose().3, slot: self.slot, hop: self.hop_phase() }
    }

    /// True when nothing moves but blinking: the app can draw at 10 fps.
    pub fn calm(&self) -> bool {
        (matches!(self.act, Act::Rest(_) | Act::Sleep) || matches!(self.act, Act::Do { goal: Goal::Home, .. }) && self.t > 1.0) && self.bubble.is_none() && self.fly.is_none() && self.chirp <= 0.0 && self.settle >= 0.8
            && (self.species != Species::Frog || jig_at_rest(&self.jig)) && matches!(self.feel(), Feel::Content) && self.dizzy <= 0.0 && self.later.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(name: &str, kind: Kind, x: f32) -> Item { Item { name: name.into(), kind, l: x, t: 10.0, r: x + 95.0, b: 132.0 } }
    fn world<'a>(items: &'a [Item], hour: u32) -> World<'a> { World::plain(1920.0, 1200.0, 1.25, hour, items) }

    /// The penguin stands where its dipped beak reaches the fish (48 px out, 27 up, in logical units); the others keep their distance.
    #[test]
    fn penguin_stands_a_beak_from_the_fish() {
        let items = [item("a.pdf", Kind::File("pdf".into()), 300.0)];
        let w = world(&items, 12);
        // the cricket stands closer: its mandibles hold the leaf (cricket fix crew, checked in draw.rs cricket_sheet)
        for (sp, dx, dy) in [(Species::Penguin, 48.0, 27.0), (Species::Frog, 60.0, 20.0), (Species::Lizard, 60.0, 20.0), (Species::Cricket, 39.0, 20.0)] {
            for side in [-1.0f32, 1.0] {
                let mut p = Pet::new(9, 1920.0, 1200.0);
                p.species = sp; p.x = 900.0 + side * 300.0; p.y = 600.0;
                p.fly = Some((900.0, 600.0));
                let to = p.spot(Goal::Fly, &w);
                let (gx, gy) = if sp == Species::Penguin { (dx * w.kp(), dy * w.kp()) } else { (dx * w.kp(), dy * w.k) };
                assert!((to.0 - (900.0 + side * gx)).abs() < 1e-3 && (to.1 - (600.0 + gy)).abs() < 1e-3, "{sp:?} from the {side}: stands at {to:?}");
            }
        }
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
        assert_eq!(frogname("Holiday photos footer", &Kind::Folder, false, f), "Holiday photos Frog");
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
        let (n, t) = (Freq::Normal, Freq::Normal);
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("a.pdf", Kind::File("pdf".into()), 200.0)];
        assert_eq!(pick(Mood::Active, 1.2, true, true, &items, 5, n, t), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 0.5, true, true, &items, 5, n, t), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 1.2, false, true, &items, 5, n, t), Goal::Hunt);
        assert_ne!(pick(Mood::Active, 1.2, true, false, &items, 5, n, t), Goal::Hunt);
        let no_bin = [item("a.pdf", Kind::File("pdf".into()), 200.0)];
        assert!((0..500).all(|r| pick(Mood::Active, 0.0, false, true, &no_bin, r, n, t) != Goal::Bin));
        assert!((0..500).any(|r| pick(Mood::Active, 0.0, false, true, &items, r, n, t) == Goal::Bin));
        assert!((0..500).all(|r| pick(Mood::Active, 0.0, false, true, &[], r, n, t) == Goal::Wander));
        assert_eq!(bin_act(true), BinAct::Dig);
        assert_eq!(bin_act(false), BinAct::Nap);
    }

    /// How often it eats and talks changes what it picks.
    #[test]
    fn eat_and_talk_frequency_tilt_the_picker() {
        let items = [item("a.pdf", Kind::File("pdf".into()), 200.0), item("Reports", Kind::Folder, 400.0)];
        let count = |eat, talk, f: &dyn Fn(Goal) -> bool| (0..2000).filter(|&r| f(pick(Mood::Active, 0.0, false, true, &items, r, eat, talk))).count();
        let eats = |g: Goal| matches!(g, Goal::Tongue(_));
        let names = |g: Goal| matches!(g, Goal::Name(_));
        assert!(count(Freq::Often, Freq::Normal, &eats) > count(Freq::Normal, Freq::Normal, &eats));
        assert!(count(Freq::Normal, Freq::Normal, &eats) > count(Freq::Rare, Freq::Normal, &eats));
        assert!(count(Freq::Rare, Freq::Normal, &eats) > 0, "rare is not never");
        assert_eq!(count(Freq::Normal, Freq::Rare, &names), 0, "a pet set to talk rarely never volunteers a naming bubble");
        assert!(count(Freq::Normal, Freq::Often, &names) > count(Freq::Normal, Freq::Normal, &names));
    }

    #[test]
    fn every_animal_stays_inside_the_monitor() {
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("edge.pdf", Kind::File("pdf".into()), 1825.0), item("Reports", Kind::Folder, 900.0)];
        for sp in SPECIES {
            let mut p = Pet::new(42, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            let (mut seen_travel, mut steps) = (0, 0usize);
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
                steps += p.drain_sfx().iter().filter(|s| **s == Sfx::Step).count();
            }
            // light: a scuttle or a belly-slide whoosh at most once every few seconds on average over 11 minutes
            assert!(steps < 220, "{sp:?} asked for {steps} step sounds in 20000 frames");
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
        let mut anims = std::collections::BTreeSet::new();
        for _ in 0..2000 {
            p.step(dt, &w);
            anims.insert(format!("{:?}", p.pose(&w).anim));
            match p.hop {
                Hop::Crouch => { assert_eq!(p.lift, 0.0); crouched |= p.squash < -0.1; }
                Hop::Air { .. } => { air += dt; apex = apex.max(p.lift); stretched |= p.squash > 0.1; }
                Hop::Land => { landed_squash |= p.squash < -0.1; break; }
            }
        }
        assert!(crouched && stretched && landed_squash, "crouch {crouched}, stretch {stretched}, landing squash {landed_squash}");
        assert!((p.x - (x0 + range)).abs() < 0.5 && (p.y - y0).abs() < 0.01, "landed at {} not {}", p.x, x0 + range);
        assert!((apex - range / 4.0).abs() < range * 0.01, "apex {apex}, expected {}", range / 4.0);
        let t = (2.0 * range / (G * w.k)).sqrt();
        assert!((air - t).abs() <= 2.0 * dt, "air time {air}, expected {t}");
        // the frames follow the motion: crouch, launch, air, land
        for a in ["Crouch", "Launch", "Air", "Land"] { assert!(anims.contains(a), "no {a} frame in {anims:?}"); }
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
        assert_eq!(p.pose(&night).bubble.as_deref(), Some(line(Line::Grumble, false, Species::Frog)));
        assert!(p.pose(&night).zz, "goes back to sleep");
        // with night sleep off it stays up at 02:00
        let mut up = world(&items, 2);
        up.night_sleep = false;
        let mut q = Pet::new(7, 1920.0, 1200.0);
        for _ in 0..60 { q.step(1.0 / 30.0, &up); }
        assert!(!q.pose(&up).zz && !matches!(q.act, Act::Sleep));
    }

    /// Each animal eats its own way, with its own words: no tongue and no fly for anybody but the frog.
    #[test]
    fn every_animal_eats_its_own_way() {
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("a.pdf", Kind::File("pdf".into()), 300.0), item("Reports", Kind::Folder, 600.0)];
        let want = [(Species::Frog, EatKind::Tongue), (Species::Lizard, EatKind::Bite), (Species::Cricket, EatKind::Nibble), (Species::Penguin, EatKind::Swallow)];
        for (sp, kind) in want {
            assert_eq!(sp.eat_kind(), kind);
            for goal in [Goal::Tongue(1), Goal::Hunt, Goal::Fly] {
                let mut p = Pet::new(9, 1920.0, 1200.0);
                p.species = sp;
                p.fly = Some((800.0, 700.0));
                let mut w = world(&items, 12);
                w.cursor = Some((900.0, 600.0));
                p.begin(goal, &w);
                let (mut ate, mut said) = (false, Vec::new());
                for _ in 0..1500 {
                    p.step(1.0 / 30.0, &w);
                    let pose = p.pose(&w);
                    if let Some(e) = pose.eat { assert_eq!(e.kind, kind, "{sp:?} {goal:?}"); ate = true; assert!(matches!(pose.anim, Anim::Eat(k) if k == kind)); }
                    if let Some(b) = pose.bubble { said.push(b); }
                }
                assert!(ate, "{sp:?} never ate for {goal:?}");
                let sfx = p.drain_sfx();
                assert!(sfx.contains(&Sfx::Eat(kind)), "{sp:?} made no {kind:?} sound: {sfx:?}");
                if sp != Species::Frog { assert!(!said.is_empty()); }
            }
        }
    }

    /// Nothing a non-frog says mentions ponds, flies, frogs or tongues, in English or Arabic.
    #[test]
    fn lines_belong_to_the_animal() {
        let lines = [Line::Grumble, Line::BinFull, Line::BinNap, Line::BinEmptied, Line::Downloads, Line::DesktopDir, Line::Hello, Line::Missed,
            Line::NotFood, Line::Yum, Line::Yawn, Line::Held, Line::Dropped, Line::Hungry];
        let kinds = [Kind::Bin, Kind::ThisPc, Kind::Folder, Kind::File("pdf".into())];
        for sp in [Species::Penguin, Species::Lizard, Species::Cricket] {
            let mut all: Vec<String> = Vec::new();
            for ar in [false, true] {
                all.extend(lines.iter().map(|&l| line(l, ar, sp).to_string()));
                all.push(sound(sp, ar).into());
                all.push(burp("pdf", ar, sp));
                all.extend(kinds.iter().map(|k| naming("Reports", k, ar, sp)));
            }
            for s in &all {
                let l = s.to_lowercase();
                for bad in ["pond", "fly", "frog", "tongue", "ribbit", "croak", "بركة", "ذباب", "ضفد"] {
                    assert!(!l.contains(bad), "{sp:?} says `{s}` (contains `{bad}`)");
                }
            }
        }
        // and the frog still has them
        assert!(line(Line::BinNap, false, Species::Frog).contains("pond"));
        assert!(line(Line::NotFood, false, Species::Frog).contains("fly"));
        // the four animals do not share one set of words
        let sets: Vec<String> = SPECIES.iter().map(|&s| format!("{}|{}|{}|{}", line(Line::NotFood, false, s), line(Line::Yum, false, s), line(Line::Hello, false, s), burp("pdf", false, s))).collect();
        for i in 0..sets.len() { for j in i + 1..sets.len() { assert_ne!(sets[i], sets[j]); } }
    }

    /// Penguin: long trips are sometimes a belly slide; cricket: short trips are a six-legged walk, long ones a leap.
    #[test]
    fn gaits_differ_by_animal() {
        let items: [Item; 0] = [];
        let w = world(&items, 12);
        let anims = |sp: Species, dist: f32, seed: u32| {
            let mut p = Pet::new(seed, 1920.0, 1200.0);
            p.species = sp;
            let (x0, y0) = (p.x, p.y);
            p.begin_to((x0 + dist, y0), &w);
            let mut set = std::collections::BTreeSet::new();
            for _ in 0..3000 { p.step(1.0 / 60.0, &w); set.insert(format!("{:?}", p.pose(&w).anim)); if matches!(p.act, Act::Rest(_)) { break; } }
            set
        };
        let short = anims(Species::Cricket, 60.0, 3);
        assert!(short.contains("Walk") && !short.contains("Air"), "{short:?}");
        let long = anims(Species::Cricket, 600.0, 3);
        assert!(long.contains("Air") && long.contains("Crouch"), "{long:?}");
        let slid = (1..40).any(|seed| anims(Species::Penguin, 700.0, seed).contains("Slide"));
        assert!(slid, "the penguin never slid");
        let waddle = (1..8).all(|seed| anims(Species::Penguin, 120.0, seed).contains("Walk"));
        assert!(waddle);
        let liz = anims(Species::Lizard, 500.0, 5);
        assert!(liz.contains("Walk") && liz.contains("Idle"), "the lizard runs and freezes: {liz:?}");
    }

    /// Press, hold, move, release: picked up, follows the hand, dangles, falls, lands with a squash, goes on.
    #[test]
    fn drag_state_machine() {
        let items: [Item; 0] = [];
        for sp in SPECIES {
            let mut p = Pet::new(11, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            for _ in 0..30 { p.step(1.0 / 30.0, &w); }
            let (x0, y0) = p.pos();
            // press on the pet
            w.drag = Drag::Start((x0 + 5.0, y0 + 5.0));
            p.step(1.0 / 60.0, &w);
            assert!(p.is_held(), "{sp:?} not picked up");
            assert!(p.drain_sfx().contains(&Sfx::Pickup));
            assert_eq!(p.pose(&w).anim, Anim::Held);
            assert!(p.pose(&w).bubble.is_some(), "it says something when picked up");
            // drag it across the screen, also off the edge
            let mut max_lift = 0f32;
            for n in 0..120 {
                let c = (x0 + 5.0 + n as f32 * 9.0, y0 + 5.0 - n as f32 * 6.0);
                w.drag = Drag::Hold(if n > 100 { (5000.0, -300.0) } else { c });
                p.step(1.0 / 60.0, &w);
                let s = p.pose(&w);
                assert!(s.x >= 0.0 && s.x <= 1920.0 && s.y - s.lift - sp.body().top * w.k >= 0.0 && s.y <= 1200.0, "{sp:?} left the screen while held: {s:?}");
                max_lift = max_lift.max(s.lift);
                assert!(s.lift <= sp.max_lift() * w.k + 0.01);
            }
            assert!(p.is_held() && max_lift > 20.0 * w.k, "{sp:?} not lifted: {max_lift}");
            let (hx, hy) = p.pos();
            assert!(hx > x0 + 400.0 && hy < y0 - 200.0, "{sp:?} did not follow the hand: {hx},{hy}");
            // release: falls under gravity, lands, squashes, then carries on
            w.drag = Drag::Release;
            p.step(1.0 / 60.0, &w);
            w.drag = Drag::None;
            assert!(!p.is_held());
            let at = p.pos();
            let (mut fell, mut dropped, mut squashed, mut steps) = (false, false, false, 0);
            while steps < 600 && !(dropped && steps > 120) {
                p.step(1.0 / 60.0, &w);
                steps += 1;
                let s = p.pose(&w);
                fell |= s.lift > 0.0 && s.anim == Anim::Air;
                squashed |= s.squash < -0.1;
                dropped |= p.drain_sfx().contains(&Sfx::Drop);
                if !dropped { assert_eq!(p.pos(), at, "it slid sideways while falling"); }
            }
            assert!(fell && dropped && squashed, "{sp:?}: fell {fell}, landed {dropped}, squashed {squashed}");
            // the air time of a fall from the hand is the ballistic one: √(2h/g)
            for _ in 0..1200 { p.step(1.0 / 30.0, &w); }
            let moved = (p.pos().0 - at.0).hypot(p.pos().1 - at.1);
            assert!(moved > 1.0, "{sp:?} never went on after the drop");
        }
    }

    /// A sleeping pet can be picked up too, and falls back asleep where it is put down.
    #[test]
    fn sleeping_pet_can_be_carried() {
        let items: [Item; 0] = [];
        let mut p = Pet::new(5, 1920.0, 1200.0);
        let mut w = world(&items, 2);
        for _ in 0..10 { p.step(1.0 / 30.0, &w); }
        assert!(p.pose(&w).zz);
        w.drag = Drag::Start((p.pos().0, p.pos().1));
        p.step(1.0 / 30.0, &w);
        assert!(p.is_held());
        for n in 0..30 { w.drag = Drag::Hold((300.0 + n as f32, 300.0)); p.step(1.0 / 30.0, &w); assert!(p.is_held(), "asleep rule must not drop it"); }
        w.drag = Drag::Release;
        p.step(1.0 / 30.0, &w);
        w.drag = Drag::None;
        for _ in 0..120 { p.step(1.0 / 30.0, &w); }
        assert!(p.pose(&w).zz && (p.pos().0 - 300.0).abs() < 60.0, "asleep again near where it was put: {:?}", p.pos());
    }

    /// Energy speeds the animal up; the floor setting keeps it on one line; size scales its leap.
    #[test]
    fn settings_change_the_motion() {
        let items = [item("a.pdf", Kind::File("pdf".into()), 300.0)];
        let travelled = |energy: f32| {
            let mut p = Pet::new(2, 1920.0, 1200.0);
            p.species = Species::Penguin;
            let mut w = world(&items, 12);
            w.energy = energy;
            p.begin_to((p.x + 1500.0, p.y), &w);
            let x0 = p.x;
            for _ in 0..300 { p.step(1.0 / 60.0, &w); }
            p.x - x0
        };
        assert!(travelled(1.5) > travelled(1.0) * 1.3 && travelled(1.0) > travelled(0.5) * 1.3);
        // floor: after the first goal every spot lies on the line
        let mut p = Pet::new(3, 1920.0, 1200.0);
        let mut w = world(&items, 12);
        w.floor = Some(1080.0);
        for n in 0..6000 {
            p.step(1.0 / 30.0, &w);
            if n > 300 && matches!(p.act, Act::Travel { .. } | Act::Rest(_)) && p.lift == 0.0 { assert!((p.y - 1080.0).abs() < 1.0 || matches!(p.hop, Hop::Air { .. }) , "off the line at {n}: {}", p.y); }
        }
        // size: a bigger frog leaps further
        let reach = |scale: f32| {
            let mut p = Pet::new(1, 1920.0, 1200.0);
            let mut w = world(&[], 12);
            w.scale = scale;
            p.set(Act::Travel { to: (p.x + 900.0, p.y), then: Goal::Wander });
            for _ in 0..200 { p.step(1.0 / 120.0, &w); if matches!(p.hop, Hop::Land) { break; } }
            p.x - 960.0
        };
        assert!(reach(1.5) > reach(1.0) * 1.4);
    }

    /// A fresh pet, noon, nothing on the desktop; `click` for one frame.
    fn click(p: &mut Pet, w: &World) {
        let mut c = *w;
        c.click_frog = true;
        p.step(1.0 / 30.0, &c);
    }

    /// One click delights, two still do, three annoy, five enrage; the mood fades back to content in a minute or two.
    #[test]
    fn click_bursts_escalate_and_the_mood_decays() {
        // the rule itself
        let mut v = 0.0;
        let seen: Vec<Feel> = (1..=5).map(|n| { v = after_click(v, n); feel_of(v, 0.0) }).collect();
        assert_eq!(seen, [Feel::Happy, Feel::Happy, Feel::Annoyed, Feel::Annoyed, Feel::Angry]);
        // on a real pet: clicks 0.3 s apart
        let items: [Item; 0] = [];
        let w = world(&items, 12);
        for sp in SPECIES {
            let mut p = Pet::new(3, 1920.0, 1200.0);
            p.species = sp;
            let mut feels = Vec::new();
            for _ in 0..5 {
                click(&mut p, &w);
                feels.push(p.feel());
                for _ in 0..9 { p.step(1.0 / 30.0, &w); }
            }
            assert_eq!(feels, [Feel::Happy, Feel::Happy, Feel::Annoyed, Feel::Annoyed, Feel::Angry], "{sp:?}");
            let sfx = p.drain_sfx();
            assert!(sfx.contains(&Sfx::React(Feel::Happy)) && sfx.contains(&Sfx::React(Feel::Angry)), "{sp:?} reacted silently: {sfx:?}");
            assert_eq!(p.pose(&w).face, Face::Angry);
            // 40 s later it is still cross; after two minutes it is calm again
            for _ in 0..(40 * 30) { p.step(1.0 / 30.0, &w); }
            assert!(matches!(p.feel(), Feel::Annoyed | Feel::Angry), "{sp:?} forgave after 40 s: {:?}", p.feel());
            for _ in 0..(80 * 30) { p.step(1.0 / 30.0, &w); }
            assert_eq!(p.feel(), Feel::Content, "{sp:?} still cross after two minutes");
        }
        // a click once in a while (outside the 4 s window) is always a happy one
        let mut p = Pet::new(5, 1920.0, 1200.0);
        for _ in 0..3 { click(&mut p, &w); assert_eq!(p.feel(), Feel::Happy); for _ in 0..(5 * 30) { p.step(1.0 / 30.0, &w); } }
    }

    /// With "moods and reactions" off a click is the old plain jump and croak, and nothing else changes.
    #[test]
    fn moods_off_means_the_plain_voice() {
        let items: [Item; 0] = [];
        let mut w = world(&items, 12);
        w.moods = false;
        let mut p = Pet::new(3, 1920.0, 1200.0);
        for _ in 0..6 { click(&mut p, &w); for _ in 0..9 { p.step(1.0 / 30.0, &w); } }
        assert_eq!(p.feel(), Feel::Content);
        assert_eq!(p.pose(&w).face, Face::Plain);
        let sfx = p.drain_sfx();
        assert!(sfx.contains(&Sfx::Voice) && !sfx.iter().any(|s| matches!(s, Sfx::React(_))), "{sfx:?}");
    }

    /// Hunger rises with time (faster when it eats often) and falls when it eats its own food; the face follows mood and hunger.
    #[test]
    fn hunger_rises_feeding_resets_it_and_the_face_follows() {
        let items: [Item; 0] = [];
        let mut w = world(&items, 12);
        let mut p = Pet::new(7, 1920.0, 1200.0);
        for _ in 0..(600 * 4) { p.step(0.25, &w); }
        assert!((p.hunger - 0.5).abs() < 0.02, "10 minutes should be half hungry: {}", p.hunger);
        assert!((p.hunger_level() - p.hunger).abs() < 1e-6);
        let mut often = Pet::new(7, 1920.0, 1200.0);
        w.eat = Freq::Often;
        for _ in 0..(600 * 4) { often.step(0.25, &w); }
        assert!(often.hunger > p.hunger * 2.0, "eating often = hungrier sooner");
        // crossing "hungry enough" is announced, with the animal's own words and a bubble sound
        w.eat = Freq::Normal;
        let mut q = Pet::new(7, 1920.0, 1200.0);
        q.hunger = HUNGRY - 0.0001;
        for _ in 0..10 { q.step(0.1, &w); }
        assert_eq!(q.pose(&w).bubble.as_deref(), Some(line(Line::Hungry, false, Species::Frog)));
        assert!(q.drain_sfx().contains(&Sfx::Bubble(Feel::Content)));
        assert_eq!(q.pose(&w).face, Face::Hungry);
        // feeding: its own food (a double click on the desktop) empties the tummy and makes it happy, with a call a moment later
        w.dbl = Some((700.0, 600.0));
        q.step(0.03, &w);
        w.dbl = None;
        let mut sfx = Vec::new();
        for _ in 0..600 {
            q.step(1.0 / 30.0, &w);
            sfx.extend(q.drain_sfx());
            if q.hunger == 0.0 && q.fly.is_none() { break; }
        }
        assert!(q.hunger < 0.05, "still hungry: {}", q.hunger);
        assert_eq!(q.feel(), Feel::Happy);
        for _ in 0..60 { q.step(1.0 / 30.0, &w); sfx.extend(q.drain_sfx()); }
        assert!(sfx.contains(&Sfx::React(Feel::Happy)), "no happy call after the meal: {sfx:?}");
        assert!(q.pose(&w).hunger < 0.05);
        // the expression choice
        use Feel::*;
        let f = |feel, hunger, held, asleep, moods| face_for(feel, hunger, held, asleep, moods);
        assert_eq!(f(Content, 0.05, None, false, true), Face::Sated, "full: content blink");
        assert_eq!(f(Content, 0.5, None, false, true), Face::Plain);
        assert_eq!(f(Content, 0.85, None, false, true), Face::Hungry);
        assert_eq!(f(Content, 1.4, None, false, true), Face::Hungry);
        assert_eq!(f(Happy, 1.4, None, false, true), Face::Happy, "a happy pet is happy even when hungry");
        assert_eq!(f(Annoyed, 0.0, None, false, true), Face::Annoyed);
        assert_eq!(f(Angry, 0.0, None, false, true), Face::Angry);
        assert_eq!(f(Dizzy, 0.0, None, false, true), Face::Dizzy);
        assert_eq!(f(Happy, 0.0, Some(0.4), false, true), Face::Surprised, "just grabbed");
        assert_eq!(f(Happy, 0.0, Some(SURPRISE_S + 0.1), false, true), Face::Resigned, "held calmly");
        assert_eq!(f(Dizzy, 0.0, Some(0.1), false, true), Face::Dizzy, "grabbed and shaken");
        assert_eq!(f(Angry, 1.4, None, true, true), Face::Plain, "asleep");
        assert_eq!(f(Angry, 1.4, None, false, false), Face::Plain, "moods off");
    }

    /// A shake (the hand turning back four times in about a second) is told from a slow carry or a gentle swing.
    #[test]
    fn a_shake_is_detected_and_a_slow_carry_is_not() {
        let run = |f: &dyn Fn(f32) -> (f32, f32), secs: f32| {
            let mut s = Shake::new();
            let (mut hit_at, dt) = (None, 1.0 / 60.0);
            for n in 0..(secs / dt) as usize { let t = n as f32 * dt; if s.feed(dt, f(t), 30.0) && hit_at.is_none() { hit_at = Some(t); } }
            hit_at
        };
        let tau = std::f32::consts::TAU;
        let at = run(&|t| (600.0 + 70.0 * (tau * 3.0 * t).sin(), 400.0), 2.0).expect("a 3 Hz shake of 70 px must be seen");
        assert!(at < 1.3, "detected after {at} s");
        assert!(run(&|t| (400.0, 300.0 + 80.0 * (tau * 3.5 * t).sin()), 2.0).is_some(), "up and down counts too");
        assert!(run(&|t| (100.0 + 300.0 * t, 400.0 - 100.0 * t), 4.0).is_none(), "a slow carry across the screen");
        assert!(run(&|t| (600.0 + 70.0 * (tau * 0.5 * t).sin(), 400.0), 8.0).is_none(), "a lazy swing, once every two seconds");
        assert!(run(&|t| (600.0 + 12.0 * (tau * 6.0 * t).sin(), 400.0), 3.0).is_none(), "hand tremor below the swing size");
        assert!(run(&|_| (500.0, 500.0), 3.0).is_none(), "holding still");
    }

    /// Food put down, then the pet picked up on its way and dropped: it still goes and eats it (Nader 2026-12-01).
    #[test]
    fn food_is_not_forgotten_after_a_carry() {
        let items: [Item; 0] = [];
        for sp in SPECIES {
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            for _ in 0..30 { p.step(1.0 / 30.0, &w); }
            w.dbl = Some((1500.0, 900.0));
            p.step(1.0 / 30.0, &w);
            w.dbl = None;
            let (x0, y0) = p.pos();
            w.drag = Drag::Start((x0, y0));
            p.step(1.0 / 60.0, &w);
            for n in 0..60 { w.drag = Drag::Hold((x0 - n as f32 * 3.0, y0)); p.step(1.0 / 60.0, &w); }
            w.drag = Drag::Release;
            p.step(1.0 / 60.0, &w);
            w.drag = Drag::None;
            let mut ate = false;
            for _ in 0..1200 { p.step(1.0 / 30.0, &w); if p.fly.is_none() { ate = true; break; } }
            assert!(ate, "{sp:?} forgot its food after being carried");
        }
    }

    /// Picked up: surprise, then a resigned dangle. Shaken: dizzy face and call, staggering after the drop for a few seconds.
    #[test]
    fn grab_shake_and_release_show_the_right_faces() {
        let items: [Item; 0] = [];
        for sp in SPECIES {
            let mut p = Pet::new(11, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            for _ in 0..30 { p.step(1.0 / 30.0, &w); }
            let (x0, y0) = p.pos();
            // a calm carry: surprised first, resigned after, happy when put down gently
            w.drag = Drag::Start((x0, y0));
            p.step(1.0 / 60.0, &w);
            assert_eq!(p.pose(&w).face, Face::Surprised, "{sp:?}");
            for n in 0..240 { w.drag = Drag::Hold((x0 + n as f32 * 1.5, y0 - n as f32)); p.step(1.0 / 60.0, &w); }
            assert_eq!(p.pose(&w).face, Face::Resigned, "{sp:?}");
            assert_ne!(p.feel(), Feel::Dizzy);
            w.drag = Drag::Release;
            p.step(1.0 / 60.0, &w);
            w.drag = Drag::None;
            assert_eq!(p.feel(), Feel::Happy, "{sp:?}: a gentle carry is nice");
            for _ in 0..300 { p.step(1.0 / 30.0, &w); }
            p.drain_sfx();
            // now shake it
            let (x1, y1) = p.pos();
            w.drag = Drag::Start((x1, y1));
            p.step(1.0 / 60.0, &w);
            let mut dizzy_at = None;
            for n in 0..120 {
                let t = n as f32 / 60.0;
                w.drag = Drag::Hold((x1 + 80.0 * (std::f32::consts::TAU * 3.0 * t).sin(), y1));
                p.step(1.0 / 60.0, &w);
                if dizzy_at.is_none() && p.pose(&w).face == Face::Dizzy { dizzy_at = Some(t); }
            }
            assert!(dizzy_at.is_some_and(|t| t < 1.4), "{sp:?} never got dizzy: {dizzy_at:?}");
            assert_eq!(p.pose(&w).feel, Feel::Dizzy);
            assert!(p.drain_sfx().contains(&Sfx::React(Feel::Dizzy)), "{sp:?}: no dizzy call");
            w.drag = Drag::Release;
            p.step(1.0 / 60.0, &w);
            w.drag = Drag::None;
            // it lands, then staggers: still dizzy two seconds on, moving, turning; fine after DIZZY_S
            for _ in 0..30 { p.step(1.0 / 30.0, &w); }
            let at = p.pos();
            let (mut turned, mut walked) = (0f32, false);
            let mut prev = p.pose(&w).heading;
            for _ in 0..30 {
                p.step(1.0 / 30.0, &w);
                let h = p.pose(&w).heading;
                turned += (h - prev).abs(); prev = h;
                walked |= p.pose(&w).anim == Anim::Walk;
            }
            assert_eq!(p.feel(), Feel::Dizzy, "{sp:?} recovered too soon");
            assert!(turned > 0.5 && (p.pos().0 - at.0).hypot(p.pos().1 - at.1) > 3.0 && walked, "{sp:?} did not stagger: turned {turned}");
            for _ in 0..(6 * 30) { p.step(1.0 / 30.0, &w); }
            assert_ne!(p.feel(), Feel::Dizzy, "{sp:?} stayed dizzy");
        }
    }

    /// Cursor motion alone never moves a mood: the shake detector is fed only by a carried pet's hand, and a click needs `click_frog`.
    /// A cursor that whips about over a pet for a minute (also when it rests on it) leaves every animal content and silent.
    #[test]
    fn a_moving_cursor_without_a_grab_changes_no_mood() {
        let items: [Item; 0] = [];
        for sp in SPECIES {
            let mut p = Pet::new(5, 1920.0, 1200.0);
            p.species = sp;
            let mut w = world(&items, 12);
            for n in 0..(60 * 30) {
                let t = n as f32 / 30.0;
                // 6 Hz sweeps of 300 px, then 3 s resting on the pet, over and over
                let (px, py) = p.pos();
                w.cursor = Some(if (t % 8.0) < 5.0 { (px + 300.0 * (std::f32::consts::TAU * 6.0 * t).sin(), py + 40.0 * (t * 9.0).cos()) } else { (px, py) });
                p.step(1.0 / 30.0, &w);
                assert_eq!(p.feel(), Feel::Content, "{sp:?} at {t:.1}s");
            }
            assert!(!p.drain_sfx().iter().any(|s| matches!(s, Sfx::React(_))), "{sp:?} reacted to a cursor that never touched it");
        }
    }

    /// With no mouse input at all (no cursor, click, double click or grab) a pet that snacks on desktop files can still turn Happy by
    /// itself, by design: each pretend snack is a small joy (0.3), and two within about 25 s cross the Happy line (0.4). It is the only
    /// route to Happy without input; Dizzy has none (it needs a carried pet's hand to shake). This pins both facts.
    #[test]
    fn happy_without_input_comes_only_from_snacks_and_dizzy_never() {
        let files: Vec<Item> = (0..6).map(|i| item(&format!("f{i}.pdf"), Kind::File("pdf".into()), 100.0 + 200.0 * i as f32)).collect();
        let none: [Item; 0] = [];
        for sp in SPECIES {
            let (mut happy_with, mut happy_without, mut dizzy) = (0, 0, 0);
            for seed in 1..=12u32 {
                for (items, count) in [(&files[..], &mut happy_with), (&none[..], &mut happy_without)] {
                    let mut p = Pet::new(seed, 1920.0, 1200.0);
                    p.species = sp;
                    let mut w = world(items, 12);
                    w.eat = Freq::Often;
                    w.cursor = None;
                    for _ in 0..(10 * 60 * 30) {
                        p.step(1.0 / 30.0, &w);
                        if p.feel() == Feel::Happy { *count += 1; break; }
                        if p.feel() == Feel::Dizzy { dizzy += 1; }
                    }
                }
            }
            println!("{sp:?}: happy by itself in {happy_with}/12 runs with files, {happy_without}/12 without; dizzy {dizzy}");
            assert_eq!(happy_without, 0, "{sp:?} turned happy with nothing on the desktop and no input");
            assert_eq!(dizzy, 0, "{sp:?} turned dizzy with no input");
        }
    }

    /// An angry pet keeps away from the cursor and turns its back to it; a happy one hops now and then.
    #[test]
    fn angry_pets_avoid_the_cursor_and_happy_ones_hop() {
        let items: [Item; 0] = [];
        let mut w = world(&items, 12);
        w.cursor = Some((1060.0, 720.0));
        let mut p = Pet::new(9, 1920.0, 1200.0);
        p.v = -1.0;
        let d0 = (p.x - 1060.0).hypot(p.y - 720.0);
        for _ in 0..(12 * 30) { p.step(1.0 / 30.0, &w); }
        let d1 = (p.x - 1060.0).hypot(p.y - 720.0);
        assert!(d1 > d0 + 150.0, "an angry pet stayed near the cursor: {d0} -> {d1}");
        // its back is to the cursor: heading points away (cos of the angle between "away" and heading > 0)
        let away = (p.y - 720.0).atan2(p.x - 1060.0);
        assert!((p.heading - away).cos() > 0.5, "not turned away: heading {} away {away}", p.heading);
        // happy: hops in place from time to time
        let mut h = Pet::new(9, 1920.0, 1200.0);
        let w2 = world(&items, 12);
        let mut jumps = 0;
        for _ in 0..(60 * 30) { h.v = 0.9; let was = matches!(h.act, Act::Jump); h.step(1.0 / 30.0, &w2); if !was && matches!(h.act, Act::Jump) { jumps += 1; } }
        assert!(jumps >= 2, "a happy pet never hopped: {jumps}");
    }

    /// The frog's cheeks are damped springs: a kick makes them swing both ways and they settle; the hops, landings, drops and wiggles kick them.
    #[test]
    fn cheek_spring_wobbles_then_settles() {
        let mut j = [(0.0f32, 14.0f32), (0.0, 12.0)];
        let (mut peak, mut flips, mut prev) = (0f32, 0, 0f32);
        for n in 0..(3 * 60) {
            jig_step(&mut j, 1.0 / 60.0);
            peak = peak.max(j[0].0.abs());
            if n > 0 && j[0].0 * prev < 0.0 { flips += 1; }
            prev = j[0].0;
            assert!(j[0].0.abs() <= 1.3 + 1e-4);
        }
        assert!(peak > 0.4, "too stiff to see: {peak}");
        assert!(flips >= 3, "no bounce: {flips} zero crossings");
        assert!(jig_at_rest(&j), "not settled after 3 s: {j:?}");
        assert!((j[0].0 - j[1].0).abs() > 0.0 || j[0].1 != j[1].1, "the two cheeks must not move in lockstep");
        // a long frame (0.25 s, the brain's cap) is integrated in small steps: still stable
        let mut k = [(0.0f32, 14.0f32), (0.0, 14.0)];
        for _ in 0..40 { jig_step(&mut k, 0.25); }
        assert!(jig_at_rest(&k));
        // events on a real frog
        let items: [Item; 0] = [];
        let w = world(&items, 12);
        let moved = |p: &mut Pet, n: usize| { let mut m = 0f32; for _ in 0..n { p.step(1.0 / 60.0, &w); m = m.max(p.pose(&w).cheeks[0].abs()); } m };
        let mut p = Pet::new(1, 1920.0, 1200.0);
        moved(&mut p, 600); // rest
        let (x0, y0) = p.pos();
        p.set(Act::Travel { to: (x0 + 400.0, y0), then: Goal::Wander });
        assert!(moved(&mut p, 400) > 0.3, "a hop does not jiggle the cheeks");
        let mut q = Pet::new(1, 1920.0, 1200.0);
        let mut c = w; c.drag = Drag::Start(q.pos());
        q.step(1.0 / 60.0, &c);
        c.drag = Drag::Release;
        q.step(1.0 / 60.0, &c);
        assert!(moved(&mut q, 120) > 0.5, "being dropped does not jiggle the cheeks");
        assert!(!q.calm() || jig_at_rest(&q.jig), "the app must keep drawing while they move");
        let mut r = Pet::new(1, 1920.0, 1200.0);
        r.wig = 0.0;
        assert!(moved(&mut r, 90) > 0.2, "an idle wiggle does not jiggle the cheeks");
        // and they come to rest by themselves
        for _ in 0..(20 * 60) { r.step(1.0 / 60.0, &w); }
        assert!(jig_at_rest(&r.jig) || r.wig < 8.0);
    }

    /// Every speech bubble asks for a short call of the animal; the call is in the voice of the mood when it has one.
    #[test]
    fn every_bubble_asks_for_a_sound() {
        let items: [Item; 0] = [];
        let w = world(&items, 2);
        let mut p = Pet::new(7, 1920.0, 1200.0);
        for _ in 0..10 { p.step(0.03, &w); }
        p.drain_sfx();
        let mut c = w;
        c.click_frog = true;
        p.step(0.03, &c); // asleep: "five more minutes"
        assert!(p.pose(&c).bubble.is_some());
        assert!(p.drain_sfx().contains(&Sfx::Bubble(Feel::Content)));
        // an angry pet's bubble is an angry call
        let w = world(&items, 12);
        let mut q = Pet::new(7, 1920.0, 1200.0);
        for _ in 0..5 { click(&mut q, &w); for _ in 0..9 { q.step(1.0 / 30.0, &w); } }
        let sfx = q.drain_sfx();
        assert!(sfx.contains(&Sfx::Bubble(Feel::Angry)) && sfx.contains(&Sfx::React(Feel::Angry)), "{sfx:?}");
        // the reaction call comes before the bubble's, so the one-second gap keeps the call
        let first = sfx.iter().rposition(|s| *s == Sfx::React(Feel::Angry)).unwrap();
        assert!(sfx[first + 1..].iter().all(|s| matches!(s, Sfx::Bubble(_))));
    }

    /// The reaction lines belong to each animal too, in both languages.
    #[test]
    fn reaction_lines_belong_to_the_animal() {
        for sp in SPECIES {
            let mut seen = std::collections::BTreeSet::new();
            for f in [Feel::Happy, Feel::Annoyed, Feel::Angry, Feel::Dizzy] {
                for ar in [false, true] {
                    let s = react_line(f, ar, sp);
                    assert!(!s.is_empty(), "{sp:?} {f:?} {ar} has no line");
                    seen.insert(s);
                    if sp != Species::Frog {
                        let l = s.to_lowercase();
                        for bad in ["pond", "fly", "frog", "tongue", "ribbit", "croak", "بركة", "ذباب", "ضفد"] { assert!(!l.contains(bad), "{sp:?} says `{s}` (contains `{bad}`)"); }
                    }
                }
            }
            assert_eq!(seen.len(), 8, "{sp:?}: lines repeat");
            for ar in [false, true] { assert!(!line(Line::Hungry, ar, sp).is_empty()); }
        }
        assert_eq!(react_line(Feel::Content, false, Species::Frog), "");
    }
}
