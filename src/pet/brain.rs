//! The frog's mind: mood, hunger, what to do next, where to hop. Pure: time, hour and dice come in
//! as arguments, so every rule is testable. Positions are backbuffer pixels; `k` = pixels per
//! logical (96-dpi) unit.
use super::icons::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood { Sleepy, Active, Tired, Asleep }

/// 06–10 sleepy, 10–18 active, 18–23 tired, 23–06 asleep.
pub fn mood(hour: u32) -> Mood {
    match hour { 6..=9 => Mood::Sleepy, 10..=17 => Mood::Active, 18..=22 => Mood::Tired, _ => Mood::Asleep }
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

/// Keep the frog's feet inside the screen with a margin for its body.
pub fn clamp(p: (f32, f32), w: f32, h: f32, k: f32) -> (f32, f32) {
    let (mx, top, bottom) = (30.0 * k, 85.0 * k, 8.0 * k); // top: body 50 + jump 30
    (p.0.clamp(mx, (w - mx).max(mx)), p.1.clamp(top, (h - bottom).max(top)))
}

/// "This PC" → "ThisFrog", "Reports" → "Repfrogs", "Branding" → "BrandingFrog".
pub fn frogname(name: &str, kind: &Kind, arabic: bool) -> String {
    match kind {
        Kind::ThisPc => return if arabic { "ضفدعي".into() } else { "ThisFrog".into() },
        Kind::Bin => return if arabic { "بركة الضفادع".into() } else { "Frog Pond".into() },
        _ => {}
    }
    let stem = match kind { Kind::File(e) if !e.is_empty() => name.strip_suffix(&format!(".{e}")).unwrap_or(name), _ => name };
    if stem.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) { return format!("{stem} الضفدع"); }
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
pub enum Line { Croak, Grumble, BinFull, BinNap, BinEmptied, Downloads, DesktopDir, Hello, Missed, NotAFly, Yum, Yawn }

pub fn line(l: Line, ar: bool) -> &'static str {
    let (en, a) = match l {
        Line::Croak => ("Croak!", "نق نق!"),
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

pub fn naming(name: &str, kind: &Kind, ar: bool) -> String {
    let n = frogname(name, kind, ar);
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

/// What to draw this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub x: f32, pub y: f32, pub lift: f32, pub face: f32,
    /// Pupil direction (-1..1) or None for closed eyes.
    pub look: Option<(f32, f32)>,
    pub tongue: Option<(f32, f32)>,
    pub bubble: Option<String>,
    pub zz: bool, pub cap: bool, pub dig: bool,
    pub fly: Option<(f32, f32)>,
}

pub struct Pet {
    x: f32, y: f32, face: f32, lift: f32, travelled: f32,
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
        Pet { x: w * 0.5, y: h * 0.6, face: 1.0, lift: 0.0, travelled: 0.0, act: Act::Rest(2.0), t: 0.0, hunger: 0.0,
            bubble: None, tongue: None, fly: None, hunt_cool: 0.0, blink: 3.0, bin_was_full: false, dig: false, rng: seed | 1 }
    }

    fn roll(&mut self) -> u32 { // xorshift32
        let mut x = self.rng; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.rng = x; x
    }
    fn rand(&mut self, lo: f32, hi: f32) -> f32 { lo + (self.roll() % 10_000) as f32 / 10_000.0 * (hi - lo) }

    fn say(&mut self, s: impl Into<String>, secs: f32) { self.bubble = Some((s.into(), secs)); }

    fn set(&mut self, a: Act) { self.act = a; self.t = 0.0; self.tongue = None; self.dig = false; }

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
            Goal::Fly => self.fly.map(|(fx, fy)| (fx - self.face * 50.0 * w.k, fy + 20.0 * w.k)).unwrap_or((self.x, self.y)),
        };
        clamp(p, w.w, w.h, w.k)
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
        self.blink -= dt;
        if self.blink < -0.15 { self.blink = self.rand(2.5, 6.0); }
        if let Some((_, left)) = &mut self.bubble { *left -= dt; if *left <= 0.0 { self.bubble = None; } }
        if self.lift > 0.0 && !matches!(self.act, Act::Travel { .. } | Act::Jump) { self.lift = 0.0; }

        if let Some(p) = w.dbl { self.fly = Some(p); if m != Mood::Asleep { self.begin(Goal::Fly, w); } }
        if w.click_frog {
            if m == Mood::Asleep { let s = line(Line::Grumble, w.ar); self.say(s, 2.5); }
            else { self.set(Act::Jump); let s = line(Line::Croak, w.ar); self.say(s, 1.5); }
        }
        if m == Mood::Asleep && !matches!(self.act, Act::Sleep) { self.set(Act::Sleep); }
        if m != Mood::Asleep && self.act == Act::Sleep { self.set(Act::Rest(1.0)); }

        match self.act.clone() {
            Act::Sleep => {}
            Act::Jump => {
                self.lift = (self.t / 0.6 * std::f32::consts::PI).sin().max(0.0) * 30.0 * w.k;
                if self.t >= 0.6 { self.lift = 0.0; self.set(Act::Rest(1.5)); }
            }
            Act::Rest(d) => if self.t >= d {
                let resting = w.cursor.is_some() && w.cursor_still_s >= 1.0 && self.hunt_cool == 0.0;
                let r = self.roll();
                let g = pick(m, self.hunger, resting, w.hunt, w.items, r);
                if m == Mood::Sleepy && r % 5 == 0 { let s = line(Line::Yawn, w.ar); self.say(s, 2.0); }
                self.begin(g, w);
            },
            Act::Travel { to, then } => {
                let speed = if m == Mood::Active { 150.0 } else { 80.0 } * w.k;
                let (dx, dy) = (to.0 - self.x, to.1 - self.y);
                let d = (dx * dx + dy * dy).sqrt();
                if dx.abs() > 1.0 { self.face = dx.signum(); }
                let mv = speed * dt;
                if d <= mv {
                    self.x = to.0; self.y = to.1; self.lift = 0.0;
                    self.arrive(then, w);
                } else {
                    self.x += dx / d * mv; self.y += dy / d * mv;
                    self.travelled += mv;
                    let hop = 60.0 * w.k;
                    self.lift = ((self.travelled % hop) / hop * std::f32::consts::PI).sin() * 16.0 * w.k;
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
                self.face = if it.cx() > self.x { 1.0 } else { -1.0 };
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
            Goal::Name(i) => if let Some(it) = item(i) { if first { let s = naming(&it.name, &it.kind, w.ar); self.say(s, 3.0); } },
            Goal::Hunt => {
                self.hunt_cool = 40.0;
                if let Some(c) = w.cursor { self.face = if c.0 > self.x { 1.0 } else { -1.0 }; self.tongue = (self.t < 0.4).then_some(c); }
                if self.t >= 0.4 && self.bubble.is_none() { let l = if self.roll() % 2 == 0 { Line::Missed } else { Line::NotAFly }; let s = line(l, w.ar); self.say(s, 2.0); }
            }
            Goal::Fly => {
                if let Some(f) = self.fly { self.tongue = (self.t < 0.4).then_some(f); }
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
            }).unwrap_or((self.face * 0.4, 0.0)))
        };
        Pose { x: self.x, y: self.y, lift: self.lift, face: self.face, look, tongue: self.tongue,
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
        assert_eq!(frogname("This PC", &Kind::ThisPc, false), "ThisFrog");
        assert_eq!(frogname("Recycle Bin", &Kind::Bin, false), "Frog Pond");
        assert_eq!(frogname("Reports", &Kind::Folder, false), "Repfrogs");
        assert_eq!(frogname("Branding", &Kind::Folder, false), "BrandingFrog");
        assert_eq!(frogname("Taqneen email footer", &Kind::Folder, false), "Taqneen email Frog");
        assert_eq!(frogname("NJ-Flush.exe", &Kind::File("exe".into()), false), "NJ-FlushFrog");
        assert_eq!(frogname("Book.docx", &Kind::File("docx".into()), false), "Bofrog");
        assert_eq!(frogname("Downloads", &Kind::Folder, false), "Downlfrogs");
        assert_eq!(frogname("التقارير", &Kind::Folder, true), "التقارير الضفدع");
        assert_eq!(frogname("This PC", &Kind::ThisPc, true), "ضفدعي");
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
    fn hops_stay_inside_the_monitor() {
        let items = [item("Recycle Bin", Kind::Bin, 0.0), item("edge.pdf", Kind::File("pdf".into()), 1825.0), item("Reports", Kind::Folder, 900.0)];
        let mut p = Pet::new(42, 1920.0, 1200.0);
        let mut w = world(&items, 12);
        let mut seen_travel = 0;
        for n in 0..20_000 {
            w.cursor = if n % 3000 < 1500 { Some((1915.0, 5.0)) } else { None };
            w.cursor_still_s = 5.0;
            p.hunger = if n > 10_000 { 2.0 } else { p.hunger };
            p.step(1.0 / 30.0, &w);
            let s = p.pose(&w);
            if matches!(p.act, Act::Travel { .. }) { seen_travel += 1; }
            assert!(s.x >= 0.0 && s.x <= 1920.0 && s.y >= 0.0 && s.y <= 1200.0, "frog left the screen at {n}: {s:?}");
            assert!(s.y - s.lift - 50.0 * w.k >= 0.0, "frog's head left the top at {n}");
        }
        assert!(seen_travel > 100, "the frog never moved");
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
