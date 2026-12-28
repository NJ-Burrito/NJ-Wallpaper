//! Live glue for the pets on the primary screen: a background thread keeps the icon map fresh
//! (only while the pets are awake), the cursor and the mouse button are polled each pet frame (no input
//! hooks, so a moving mouse never wakes a sleeping pet), the brains are stepped, their sounds played and the poses drawn.
//!
//! Mouse: the wallpaper window sits behind the icons and gets no mouse input, so a press is seen by polling and
//! is never consumed (the desktop still gets it). A press on a pet's own pixels (and not on an icon) is held back
//! until it is clear what it is: a quick release is a click (the pet jumps), moving or holding is a pick-up
//! (the pet dangles under the cursor until the button is let go, then falls and lands).
use super::brain::{Drag, Ev, Item, Pet, Pose, Species, World};
use super::draw::{NestDraw, Painter, Scene};
use super::tools::{self, Tools};
use super::toybox;
use super::icons::{self, DesktopItem};
use super::sound::Audio;
use crate::config::{PetCfg, PetKind};
use crate::gfx::Gfx;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SystemParametersInfoW, SM_SWAPBUTTON, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

#[derive(Default)]
struct Shared { items: Mutex<(Vec<DesktopItem>, bool)>, awake: AtomicBool, stop: AtomicBool,
    /// The first icon map has arrived (before that the desktop looks empty, and a nest placed then could land on an icon).
    ready: AtomicBool }

/// Where the pet screen sits: monitor rect (screen px), backbuffer size and pixels per logical unit.
/// `over`: the pets are drawn on the overlay above the icons (then `scale` is 1 and `size` is the monitor's size).
pub struct View { pub mon: RECT, pub scale: f32, pub size: (i32, i32), pub k: f32, pub over: bool }

/// Pets in a colony, at most (each has a home).
const MAXPETS: usize = crate::pet::colony::MAX;

/// A press on a pet that is not yet a click or a pick-up.
struct Press { pet: usize, at: POINT, since: Instant }

/// A press moved this many screen pixels, or held this long, is a pick-up.
const DRAG_PX: i32 = 6;
const DRAG_AFTER: Duration = Duration::from_millis(260);
/// A frame later than this after the previous one (the pets were paused) cannot tell a press made meanwhile from one on a pet.
const STALE_S: f32 = 0.5;

/// What a press on a pet that is not yet a click or a pick-up becomes on this frame.
#[derive(Debug, PartialEq)]
enum PressStep { Wait, Grab, Click, Drop }

/// A press that is still waiting needs the desktop in front: once another window has the foreground the press belongs to that
/// window (a click that raised or closed one), so it is dropped, never turned into a click or a pick-up of the pet beneath it.
fn press_step(down: bool, released: bool, front: bool, grabbing: bool, moved: bool, held: Duration) -> PressStep {
    if !front && !grabbing { PressStep::Drop }
    else if down && !grabbing && (moved || held >= DRAG_AFTER) { PressStep::Grab }
    else if released { PressStep::Click }
    else if !down { PressStep::Drop }
    else { PressStep::Wait }
}

/// Where the carrying hand is, in backbuffer pixels. `front` is the cursor while the desktop is in front on this monitor; when
/// that drops out (another window takes the foreground for a moment, the cursor crosses to another monitor) the real cursor
/// still says where the hand is, and failing that the last known spot. Never the pet's own position: the brain offsets the
/// pet from the hand, so a hand "on the pet" made it slide away and snap back, and the jumps counted as shaking (dizzy).
fn hand_at(front: Option<(f32, f32)>, real: Option<(f32, f32)>, last: (f32, f32)) -> (f32, f32) { front.or(real).unwrap_or(last) }

/// A press and release between two frames is read from the "pressed since the last call" bit, which also holds presses made while
/// the desktop was not in front (a click that minimises a window, closes it or shows the desktop). It counts as a tap on a pet only
/// when the desktop was already in front on the previous frame, and that frame was recent.
fn tap_counts(tapped: bool, front_before: bool, gap_s: f32) -> bool { tapped && front_before && gap_s <= STALE_S }

pub struct Host {
    brains: Vec<Pet>,
    painter: Painter,
    audio: Audio,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    last: Instant,
    cursor: Option<POINT>,
    still_since: Instant,
    down: bool,
    last_press: Option<(Instant, POINT)>,
    press: Option<Press>,
    /// The hand's last known place while a pet is carried (backbuffer pixels).
    hand: (f32, f32),
    /// The pet being carried.
    grab: Option<usize>,
    seed: u32,
    pub poses: Vec<Pose>,
    /// The poses back to front, as the overlay draws them.
    ordered: Vec<Pose>,
    /// Marker strokes and costumes on the overlay (cleared by "back to normal").
    pub tools: Tools,
    tools_on: bool,
    /// The icons on this screen as the last frame saw them (strokes and costumes hang on them).
    items: Vec<Item>,
    /// Each pet's home, as a fraction of the screen: (animal, slot, where). Every pet of the colony has its own; they are kept for good, so
    /// a third pet that is switched off and on again finds its home where it left it.
    homes: Vec<(Species, u8, (f32, f32))>,
    /// Where each slot's home is now (overlay pixels) and whether its pet is carrying it; `colony_homes` is the drawing of slots 1 and 2.
    nests: [Option<(f32, f32)>; MAXPETS],
    nests_moving: [bool; MAXPETS],
    colony_homes: Vec<(u8, NestDraw)>,
    home_size: (i32, i32),
    /// The animal the current homes belong to (each animal has its own).
    home_for: Species,
    species: Species, kinds: Vec<Species>, home_kinds: Vec<Species>, beat: i64,
    /// The cursor is on a pet's own pixels (the overlay then takes the click so the icon under the pet does not get it).
    pub hover: bool,
    /// What the overlay last showed of each pet (see `pose_sig`), to send nothing while nothing moves.
    shown: Vec<Vec<i64>>,
    /// Nader's toys: the one in his hand (its id) and the hand's speed, the other mouse button's last state, and the overlay's size and scale
    /// as the last frame saw them (a toy summoned from the tray lands on that screen).
    toys_hand: toybox::Hand, down2: bool, view: Option<(f32, f32, f32)>,
}

fn refresh_loop(s: Arc<Shared>) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut logged = false;
    while !s.stop.load(Ordering::Relaxed) {
        if s.awake.load(Ordering::Relaxed) {
            match icons::desktop_items() {
                Ok(v) => { *s.items.lock().unwrap() = (v, icons::bin_full()); s.ready.store(true, Ordering::Relaxed); logged = false; }
                // explorer restarting: keep the last map, retry next round
                Err(e) => if !logged { crate::app::log(&format!("pet: no icon map yet: {e}")); logged = true; },
            }
        }
        for _ in 0..25 { if s.stop.load(Ordering::Relaxed) { break; } std::thread::sleep(Duration::from_millis(200)); }
    }
    unsafe { CoUninitialize(); }
}

/// The work area's bottom edge (the top of the taskbar) in screen pixels, for the primary monitor.
fn work_bottom() -> Option<i32> {
    let mut r = RECT::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?; }
    Some(r.bottom)
}

impl Host {
    pub fn new(gfx: &Gfx, size: (i32, i32), homes: Vec<(Species, u8, (f32, f32))>) -> Result<Host> {
        let shared = Arc::new(Shared::default());
        shared.awake.store(true, Ordering::Relaxed);
        let s2 = shared.clone();
        let thread = std::thread::Builder::new().name("pet-icons".into()).spawn(move || refresh_loop(s2)).ok();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1);
        Ok(Host { brains: vec![Pet::new(seed, size.0 as f32, size.1 as f32)], painter: Painter::new(gfx)?, audio: Audio::new(), shared, thread,
            last: Instant::now(), cursor: None, still_since: Instant::now(), down: false, last_press: None, press: None, hand: (0.0, 0.0), grab: None, seed, poses: Vec::new(),
            ordered: Vec::new(), tools: Tools::default(), tools_on: false, items: Vec::new(), homes, nests: [None; MAXPETS], nests_moving: [false; MAXPETS], colony_homes: Vec::new(), home_size: (0, 0), home_for: Species::Frog,
            species: Species::Frog, kinds: Vec::new(), home_kinds: Vec::new(), beat: 0, hover: false, shown: Vec::new(), toys_hand: toybox::Hand::default(), down2: false, view: None })
    }

    pub fn set_awake(&mut self, on: bool) {
        self.shared.awake.store(on, Ordering::Relaxed);
        if on { self.last = Instant::now(); }
        self.cursor = None; // the next frame starts afresh: nothing seen before the pause counts as "already in front"
        if !on { self.audio.stop(); self.press = None; self.grab = None; self.let_go_of_toy(); }
    }

    /// Advance the pets to now and keep their poses for drawing. Returns true when they are calm
    /// (only blinking), so the caller can drop to 10 fps.
    pub fn step(&mut self, v: &View, cfg: &PetCfg, ar: bool, desktop_in_front: bool) -> bool {
        let now = Instant::now();
        let clock = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let species = match cfg.kind.resolve(clock.wMonth as u32) {
            PetKind::Penguin => Species::Penguin, PetKind::Lizard => Species::Lizard, PetKind::Cricket => Species::Cricket, _ => Species::Frog };
        // 1-3 pets, started apart
        let want = cfg.pets();
        while self.brains.len() < want {
            let n = self.brains.len() as u32;
            let mut b = Pet::new(self.seed.wrapping_add(7919 * (n + 1)), v.size.0 as f32, v.size.1 as f32);
            let at = self.brains[0].pos();
            b.place(at.0 + 150.0 * v.k * n as f32, at.1);
            b.slot = n as u8; // 1 = the kinder, brighter one, 2 = the grumpier, dimmer one
            self.brains.push(b);
        }
        self.brains.truncate(want);
        if self.grab.is_some_and(|g| g >= want) || self.press.as_ref().is_some_and(|p| p.pet >= want) { self.grab = None; self.press = None; }
        // friends of other kinds, or a family of the same one
        let kinds: Vec<Species> = if cfg.mixed { [species, species.friends()[0], species.friends()[1]][..want].to_vec() } else { vec![species; want] };
        for (b, &k) in self.brains.iter_mut().zip(&kinds) { b.species = k; }
        self.painter.keep(&kinds);
        self.species = species;
        self.kinds = kinds;
        let (scale, kp) = (cfg.scale(), v.k * cfg.scale());
        let body = species.body();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let to_buf = |x: i32, y: i32| ((x - v.mon.left) as f32 * v.scale, (y - v.mon.top) as f32 * v.scale);

        let (items, bin_full) = {
            let g = self.shared.items.lock().unwrap();
            let items: Vec<Item> = g.0.iter().filter(|d| d.rect.right > v.mon.left && d.rect.left < v.mon.right && d.rect.bottom > v.mon.top && d.rect.top < v.mon.bottom)
                .map(|d| { let (l, t) = to_buf(d.rect.left, d.rect.top); let (r, b) = to_buf(d.rect.right, d.rect.bottom);
                    Item { name: d.name.clone(), kind: d.kind.clone(), l, t, r, b } }).collect();
            (items, g.1)
        };

        let mut p = POINT::default();
        let got = unsafe { GetCursorPos(&mut p).is_ok() };
        let on_screen = got && p.x >= v.mon.left && p.x < v.mon.right && p.y >= v.mon.top && p.y < v.mon.bottom;
        let front_before = self.cursor.is_some();
        let cur = (desktop_in_front && on_screen).then_some(p);
        if cur.map(|c| (c.x, c.y)) != self.cursor.map(|c| (c.x, c.y)) { self.still_since = now; }
        self.cursor = cur;
        let cursor = cur.map(|c| to_buf(c.x, c.y));
        let real = got.then(|| to_buf(p.x, p.y));

        // ---- the mouse button, polled (a very short tap between two frames can be missed: good enough for a toy) ----
        let vk = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
        let st = unsafe { GetAsyncKeyState(vk.0 as i32) };
        let down = st < 0;
        let pressed = down && !self.down && dt <= STALE_S;
        let released = !down && self.down;
        let tapped = tap_counts(!down && !self.down && st & 1 != 0, front_before, dt); // pressed and released between two frames
        self.down = down;
        // the other button (a right-click, unless the buttons are swapped) deletes a toy
        let down2 = unsafe { GetAsyncKeyState((if vk == VK_LBUTTON { VK_RBUTTON } else { VK_LBUTTON }).0 as i32) } < 0;
        let pressed2 = down2 && !self.down2 && dt <= STALE_S;
        self.down2 = down2;
        self.view = Some((v.size.0 as f32, v.size.1 as f32, v.k));
        let mut toy_took = false;
        let (mut click, mut dbl) = (None::<usize>, None);
        let mut drag = (None::<usize>, Drag::None);
        if !cfg.click_through && v.over {
            // Nader's toys are above everything else on the overlay: a press on one picks it up (let go while moving = a throw), the other
            // button deletes it, and one carried off the screen is gone (`toybox::step` below)
            toy_took = self.toys_hand.mouse(&mut self.tools.toys, v.k, cursor, real, down, pressed, pressed2, dt);
        } else if self.toys_hand.grab.is_some() { self.let_go_of_toy(); }
        if !cfg.click_through {
            // the pet lowest on the screen is in front: it is the one picked
            let on_pet = |me: &Self, (bx, by): (f32, f32)| (0..me.poses.len().min(me.brains.len())).filter(|&i| me.painter.hit(&me.poses[i], v.k, (bx, by)))
                .max_by(|&a, &b| me.poses[a].y.total_cmp(&me.poses[b].y));
            let on_icon = |(bx, by): (f32, f32)| items.iter().any(|i| bx >= i.l && bx <= i.r && by >= i.t && by <= i.b);
            if let (true, Some(c), Some(b)) = ((pressed || tapped) && !toy_took, cur, cursor) {
                let hit = if on_icon(b) && !v.over { None } else { on_pet(self, b) };
                let quick = self.last_press.is_some_and(|(t, q)| now.duration_since(t).as_millis() <= unsafe { GetDoubleClickTime() } as u128
                    && (q.x - c.x).abs() <= 8 && (q.y - c.y).abs() <= 8);
                match hit {
                    Some(i) if tapped => { click = Some(i); self.last_press = None; }
                    Some(i) => { self.press = Some(Press { pet: i, at: c, since: now }); self.last_press = None; }
                    None if quick && !on_icon(b) => { dbl = Some(b); self.last_press = None; }
                    None => self.last_press = Some((now, c)),
                }
            }
            self.hover = cursor.is_some_and(|b| on_pet(self, b).is_some() || toybox::hit(&self.tools.toys, b, v.k).is_some()) || toy_took || self.toys_hand.grab.is_some();
            if let Some(pr) = &self.press {
                let moved = cur.is_some_and(|c| (c.x - pr.at.x).abs() > DRAG_PX || (c.y - pr.at.y).abs() > DRAG_PX);
                match press_step(down, released, cur.is_some(), self.grab.is_some(), moved, now.duration_since(pr.since)) {
                    PressStep::Grab => {
                        // it is a pick-up: start it under the cursor position of the press
                        let (i, at) = (pr.pet, pr.at);
                        drag = (Some(i), Drag::Start(to_buf(at.x, at.y)));
                        self.hand = to_buf(at.x, at.y);
                        self.grab = Some(i);
                        self.press = None;
                    }
                    PressStep::Click => { click = Some(pr.pet); self.press = None; }
                    PressStep::Drop => self.press = None,
                    PressStep::Wait => {}
                }
            }
            if let Some(g) = self.grab {
                if released || !down { drag = (Some(g), Drag::Release); self.grab = None; }
                else if drag.0.is_none() { self.hand = hand_at(cursor, real, self.hand); drag = (Some(g), Drag::Hold(self.hand)); }
            }
        } else { self.press = None; self.grab = None; self.hover = false; }

        // ---- the brains ----
        let hour = clock.wHour as u32;
        let floor = cfg.floor.then(|| work_bottom().map(|b| (b - v.mon.top) as f32 * v.scale)).flatten()
            .map(|line| (line - if super::draw::art(species).stand { 2.0 * kp } else { body.r * 0.55 * kp }).min(v.size.1 as f32 - (body.r + 4.0) * kp));
        let over = v.over;
        let tools_on = over && cfg.tools;
        let ready = self.shared.ready.load(Ordering::Relaxed);
        let homes_now: [Option<(f32, f32)>; MAXPETS] = if over && ready { self.nests_for(v, &items) } else { [None; MAXPETS] };
        // an icon dropped on a home (or a stored home over today's icons): its pet moves house at its next rest
        for (i, b) in self.brains.iter_mut().enumerate() {
            if let (Some(h), false) = (homes_now[i], self.nests_moving[i]) { if tools::clearance(&items, h, v.k) < 0.0 { b.move_house_soon(); } }
        }
        let bottom = work_bottom().map(|b| (b - v.mon.top) as f32 * v.scale).unwrap_or(v.size.1 as f32);
        let toys = self.tools.toys.clone();
        let base = World { w: v.size.0 as f32, h: v.size.1 as f32, k: v.k, hour, items: &items, bin_full, cursor,
            cursor_still_s: now.duration_since(self.still_since).as_secs_f32(), click_frog: false, dbl: None, hunt: cfg.hunt, ar,
            scale, energy: cfg.energy(), eat: cfg.eat, talk: cfg.talk, night_sleep: cfg.night_sleep, floor, drag: Drag::None, moods: cfg.moods,
            over, tools: tools_on, mischief: cfg.mischief(), nest: None, other_homes: &[], bottom, toys: &toys, mates: &[] };
        // a dropped fly goes to the nearest pet
        let nearest = dbl.map(|(x, y)| (0..self.brains.len()).min_by(|&a, &b| {
            let d = |i: usize| { let q = self.brains[i].pos(); (q.0 - x).hypot(q.1 - y) };
            d(a).total_cmp(&d(b)) }).unwrap_or(0));
        let mut calm = true;
        let mut poses = Vec::with_capacity(self.brains.len());
        let mut events: Vec<(usize, Ev)> = Vec::new();
        let n_pets = self.brains.len();
        let mut all = super::brain::snapshot(&self.brains); // what each pet shows the others this frame
        for (m, h) in all.iter_mut().zip(homes_now) { m.home = h; }
        for (i, b) in self.brains.iter_mut().enumerate() {
            let mates: Vec<super::colony::Mate> = all.iter().filter(|m| m.slot != b.slot).copied().collect();
            // this pet's own home, and the others' (its house is never moved onto one of them)
            let others: Vec<(f32, f32)> = (0..n_pets).filter(|&j| j != i).filter_map(|j| homes_now[j]).collect();
            let w = World { click_frog: click == Some(i), dbl: if nearest == Some(i) { dbl } else { None },
                drag: if drag.0 == Some(i) { drag.1 } else { Drag::None }, mates: &mates, nest: homes_now[i], other_homes: &others, ..base };
            b.step(dt, &w);
            events.extend(b.drain_events().into_iter().map(|e| (i, e)));
            for s in b.drain_sfx() {
                // a bubble's own call only when the bubble is shown
                if cfg.sound && (cfg.bubbles || !matches!(s, super::brain::Sfx::Bubble(_))) { self.audio.play(s, b.species, cfg.volume, now); }
            }
            let mut pose = b.pose(&w);
            if !cfg.bubbles { pose.bubble = None; }
            calm &= b.calm();
            poses.push(pose);
        }
        super::brain::route(&mut self.brains); // the notes the pets left for each other
        self.poses = poses; // in brain order: `press` and `grab` index into it
        self.ordered = self.poses.clone();
        self.ordered.sort_by(|a, b| a.y.total_cmp(&b.y));
        self.take_events(events, v, tools_on);
        self.colony_homes = (1..self.brains.len().min(MAXPETS)).filter_map(|i| self.nests[i].map(|(x, y)| (i as u8, NestDraw { species: self.brains[i].species, x, y, moving: self.nests_moving[i] }))).collect();
        // the toys roll; one that leaves the screen is deleted
        let gone = toybox::step(&mut self.tools.toys, dt.clamp(0.0, 0.1), v.size.0 as f32, v.size.1 as f32);
        if !gone.is_empty() {
            dev_log(&format!("toys: {} left the screen and were deleted", gone.len()));
            if self.toys_hand.grab.is_some_and(|g| gone.contains(&g)) { self.toys_hand.grab = None; }
        }
        // the tools follow the icons, and "back to normal" (the tools switched off) clears them at once
        if self.tools_on && !tools_on { self.tools.normal(); }
        if !over { self.tools.normal(); self.tools.wipe = None; }
        self.tools_on = tools_on;
        self.tools.reanchor(&items, dt);
        let animating = self.tools.tick(dt);
        self.items = items;
        let moment = (0..n_pets as u8).any(|s| super::draw::home_moment(s, self.tools.clock).is_some()); // a home's own moment runs smoothly
        calm && !moment && cursor.is_none() && self.press.is_none() && self.grab.is_none() && !animating && !self.nests_moving.iter().any(|&m| m)
    }

    /// The homes of the pets now on the desktop (overlay pixels), one per pet: each the stored one, or a free spot picked once, apart from
    /// the homes already there (the first one also from the top left, where the pets start).
    fn nests_for(&mut self, v: &View, items: &[Item]) -> [Option<(f32, f32)>; MAXPETS] {
        let (w, h) = (v.size.0 as f32, v.size.1 as f32);
        if self.home_size != v.size || self.home_kinds != self.kinds { self.nests = [None; MAXPETS]; self.nests_moving = [false; MAXPETS]; }
        self.home_size = v.size;
        self.home_kinds = self.kinds.clone();
        let bottom = work_bottom().map(|b| (b - v.mon.top) as f32 * v.scale).unwrap_or(h);
        for slot in 0..self.brains.len().min(MAXPETS) {
            if self.nests[slot].is_some() { continue; }
            let stored = self.homes.iter().find(|e| e.0 == self.brains[slot].species && e.1 == slot as u8).map(|e| e.2);
            self.nests[slot] = Some(match stored {
                Some(f) => tools::from_frac(f, w, h),
                None => {
                    // first time: a free spot, away from the icons and the other homes
                    let mut s = (self.seed ^ (slot as u32 + 1).wrapping_mul(0x9E37_79B9)) | 1;
                    let mut roll = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
                    let mut avoid: Vec<(f32, f32)> = self.nests.iter().flatten().copied().collect();
                    if slot == 0 { avoid.push((w * 0.1, h * 0.3)); }
                    let p = tools::free_spot(items, w, h, v.k, bottom, &avoid, &mut roll);
                    self.set_home(slot, p, w, h);
                    p
                }
            });
        }
        self.nests
    }

    fn set_home(&mut self, slot: usize, p: (f32, f32), w: f32, h: f32) {
        let f = tools::to_frac(p, w, h);
        let sp = self.brains.get(slot).map_or(self.species, |b| b.species);
        match self.homes.iter_mut().find(|e| e.0 == sp && e.1 == slot as u8) { Some(e) => e.2 = f, None => self.homes.push((sp, slot as u8, f)) }
    }

    /// What the pets asked for on the overlay: a pushed nest, its new home (from the pet `i` it belongs to), strokes, costumes.
    fn take_events(&mut self, events: Vec<(usize, Ev)>, v: &View, tools_on: bool) {
        for (i, e) in events {
            match e {
                Ev::Nest(p) => if i < MAXPETS { self.nests[i] = Some(p); self.nests_moving[i] = true; },
                Ev::NestDropped(p) => if i < MAXPETS { self.nests[i] = Some(p); self.nests_moving[i] = false; self.set_home(i, p, v.size.0 as f32, v.size.1 as f32); },
                Ev::Stroke(s) => if tools_on { dev_log(&format!("pets: a {:?} stroke", s.kind)); self.tools.add_stroke(s); },
                Ev::Costume(c) => if tools_on { dev_log(&format!("pets: a {:?} costume on {}", c.kind, c.anchor)); self.tools.add_costume(c); },
                Ev::Bat { id, vx, vy } => if let Some(t) = self.tools.toys.iter_mut().find(|t| t.id == id && !t.held) { t.vx = vx; t.vy = vy; dev_log("toys: the pet batted one"); },
            }
        }
    }

    /// The homes to keep in the status file (as fractions of the screen).
    pub fn homes(&self) -> &[(Species, u8, (f32, f32))] { &self.homes }

    /// True when what the overlay shows differs from the last frame sent (a pet moved, a bubble came, a stroke is being drawn ...).
    /// Marks the frame as sent, so call it once per frame.
    pub fn changed(&mut self) -> bool {
        let now: Vec<Vec<i64>> = self.ordered.iter().map(pose_sig).collect();
        let beat = (self.tools.clock * 20.0) as i64; // ripples and puffs are soft: twenty pictures a second are enough for them
        let c = now != self.shown || self.tools.animating() || self.nests_moving.iter().any(|&m| m)
            // a home's own moment, and the one frame after it that wipes it
            || beat != self.beat && (0..self.brains.len() as u8).any(|s| super::draw::home_moment(s, self.tools.clock).is_some() || super::draw::home_moment(s, self.tools.clock - 0.12).is_some());
        self.beat = beat;
        self.shown = now;
        c
    }

    /// Paint the overlay frame if anything changed (or `force`); true when an update was sent.
    pub fn render(&mut self, layer: &mut crate::layer::Layer, gfx: &Gfx, k: f32, ar: bool, force: bool) -> Result<bool> {
        if force { layer.invalidate(); self.shown.clear(); }
        let changed = self.changed();
        // (called even when nothing changed: the layer sends the frame still waiting to be read back, and notices a moved icon)
        layer.render(gfx, &self.painter, &self.scene(), k, ar, changed || force)
    }

    /// Everything one overlay frame shows.
    pub fn scene(&self) -> Scene<'_> {
        Scene { poses: &self.ordered, nest: self.nests[0].map(|(x, y)| NestDraw { species: self.species, x, y, moving: self.nests_moving[0] }), colony: &self.colony_homes, tools: &self.tools, items: &self.items }
    }

    /// Nader summoned a toy (the tray or the settings page): it drops onto the desktop. False when there is no overlay to show it on or
    /// there are too many already.
    pub fn summon(&mut self, kind: super::brain::PropKind) -> bool {
        let Some((w, h, k)) = self.view else { return false };
        let seed = self.seed ^ (self.tools.next_toy + 1).wrapping_mul(2654435761);
        let ok = toybox::summon(&mut self.tools.toys, &mut self.tools.next_toy, kind, w, h, k, seed);
        dev_log(&format!("toys: summoned {kind:?} ({} on the desktop)", self.tools.toys.len()));
        ok
    }

    /// Delete every toy (the tray or the settings page).
    pub fn clear_toys(&mut self) { dev_log(&format!("toys: {} removed", self.tools.toys.len())); self.tools.toys.clear(); self.toys_hand.grab = None; }

    /// Put down a toy that is in the hand (the pets paused, the mouse switched off): it stays where it is.
    fn let_go_of_toy(&mut self) {
        self.toys_hand.let_go(&mut self.tools.toys);
    }

    /// "Back to normal", at once (the tray and the settings button): every stroke and costume goes, and the pets put their tools down.
    pub fn normal(&mut self) {
        dev_log(&format!("pets: back to normal ({} strokes, {} costumes, {} toys cleared)", self.tools.strokes.len(), self.tools.costumes.len(), self.tools.toys.len()));
        self.tools.normal();
        self.toys_hand.grab = None;
    }

    /// The pets curl up on the overlay (the wallpaper is paused): closed eyes, "z z", no bubble, no tools in hand.
    pub fn asleep_poses(&mut self) {
        for p in &mut self.poses { p.look = None; p.zz = true; p.bubble = None; p.eat = None; p.lift = 0.0; p.squash = 0.0; p.anim = super::brain::Anim::Idle; p.gear = None; p.hop = -1.0; p.prop = None; p.lure = None; p.cut = None; }
        self.ordered = self.poses.clone();
        self.ordered.sort_by(|a, b| a.y.total_cmp(&b.y));
    }

    /// Each pet's animal, feeling and hunger (1.0 = hungry enough to hunt), for the settings page's status (written by `pet_state`).
    pub fn stats(&self) -> Vec<(Species, super::brain::Feel, f32)> { self.brains.iter().map(|b| (b.species, b.feel(), b.hunger_level())).collect() }

    pub fn draw(&self, target: &ID3D11Texture2D, v: &View, ar: bool) {
        if !self.poses.is_empty() {
            // back to front, so a pet lower on the screen draws over one above it
            let mut ordered = self.poses.clone();
            ordered.sort_by(|a, b| a.y.total_cmp(&b.y));
            if let Err(e) = self.painter.draw(target, &ordered, v.k, (v.size.0 as f32, v.size.1 as f32), ar) { crate::app::log(&format!("pet draw: {e}")); }
        }
    }

    /// The pets curl up: closed eyes, "z z", no bubble (drawn once when the wallpaper pauses).
    pub fn draw_asleep(&mut self, target: &ID3D11Texture2D, v: &View, ar: bool) {
        for p in &mut self.poses { p.look = None; p.zz = true; p.bubble = None; p.eat = None; p.lift = 0.0; p.squash = 0.0; p.anim = super::brain::Anim::Idle; }
        self.draw(target, v, ar);
    }
}

/// Dev measurement (`NJW_FRAMESTATS=1`): what the pets ask for goes to the log.
fn dev_log(s: &str) { if std::env::var_os("NJW_FRAMESTATS").is_some() { crate::app::log(s); } }

/// What makes a pose look different on screen, quantised so that breathing and the clock alone change nothing: positions to half a
/// pixel, the squash to 0.05 (a breath is 0.02), the running clock only while a mark that moves with it is on screen.
pub fn pose_sig(p: &Pose) -> Vec<i64> {
    use super::brain::{Anim, Face};
    let q = |v: f32, m: f32| (v * m).round() as i64;
    let marks = !matches!(p.face, Face::Plain | Face::Sated);
    let anim = match p.anim { Anim::Idle => 0, Anim::Walk => 1, Anim::Crouch => 2, Anim::Launch => 3, Anim::Air => 4, Anim::Land => 5, Anim::Slide => 6, Anim::Held => 7, Anim::Chirp => 8, Anim::Tug => 9, Anim::Ears => 20, Anim::Eat(k) => 10 + k as i64 };
    let moving = matches!(p.anim, Anim::Walk | Anim::Held | Anim::Slide | Anim::Eat(_) | Anim::Chirp | Anim::Tug);
    let bub = p.bubble.as_ref().map_or(0, |b| { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); b.hash(&mut h); (h.finish() >> 8) as i64 | 1 });
    let opt = |o: Option<(f32, f32)>| o.map_or([i64::MIN; 2], |(a, b)| [q(a, 2.0), q(b, 2.0)]);
    let mut v = vec![q(p.x, 2.0), q(p.y, 2.0), q(p.lift, 2.0), q(p.heading, 30.0), q(p.squash, 20.0), anim, p.face as i64, p.feel as i64, p.slot as i64, p.zz as i64, p.cap as i64, p.dig as i64, bub,
        q(p.cheeks[0], 10.0), q(p.cheeks[1], 10.0), q(p.scale, 100.0), p.cut.is_some() as i64, q(p.hop, 12.0)];
    v.extend(opt(p.look.map(|l| (l.0 * 8.0, l.1 * 8.0))));
    v.extend(opt(p.fly));
    if moving { v.push(q(p.cycle, 10.0)); v.push(q(p.t, 16.0)); }
    if let Some(e) = p.eat { v.push(q(e.t, 20.0)); v.extend(opt(Some(e.target))); }
    if marks { v.push(q(p.fx, 30.0)); }
    if let Some(t) = p.prop { v.extend([q(t.x, 2.0), q(t.y, 2.0), q(t.spin, 10.0)]); }
    if let Some(l) = p.lure { v.extend([q(l.x, 2.0), q(l.y, 2.0), q(p.fx, 30.0)]); }
    match p.gear { Some(super::brain::Gear::Marker { tip, .. }) => v.extend([1, q(tip.0, 2.0), q(tip.1, 2.0)]), Some(super::brain::Gear::Net { at, swing }) => v.extend([2, q(at.0, 2.0), q(swing, 30.0)]), None => {} }
    v
}

impl Drop for Host {
    fn drop(&mut self) {
        self.audio.stop();
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::brain::Shake;

    /// A resting pet that only breathes and blinks-not sends nothing; a real move, a bubble or a new pose does.
    #[test]
    fn a_resting_pet_sends_no_updates_until_something_shows() {
        use super::super::brain::{Anim, Face};
        let rest = Pose { x: 400.0, y: 300.0, ..Pose::at_rest(Species::Frog) };
        let breathe = Pose { squash: 0.02, fx: 7.3, t: 9.0, cycle: 4.0, ..rest.clone() };
        assert_eq!(pose_sig(&rest), pose_sig(&breathe), "a breath and the clock are invisible");
        assert_ne!(pose_sig(&rest), pose_sig(&Pose { look: None, ..rest.clone() }), "a blink shows");
        assert_ne!(pose_sig(&rest), pose_sig(&Pose { x: 401.0, ..rest.clone() }), "a pixel's move shows");
        assert_ne!(pose_sig(&rest), pose_sig(&Pose { slot: 1, ..rest.clone() }), "the same pet in another colour shows (the colony's second pet)");
        assert_ne!(pose_sig(&rest), pose_sig(&Pose { bubble: Some("Hi".into()), ..rest.clone() }));
        assert_ne!(pose_sig(&rest), pose_sig(&Pose { anim: Anim::Crouch, squash: -0.2, ..rest.clone() }));
        let happy = Pose { face: Face::Happy, ..rest.clone() };
        assert_ne!(pose_sig(&happy), pose_sig(&Pose { fx: 0.5, ..happy.clone() }), "floating hearts move with the clock");
    }

    /// The hand never falls back to the pet's own place: a dropout of the in-front cursor keeps the real cursor, then the last spot.
    #[test]
    fn the_hand_falls_back_to_the_real_cursor_then_the_last_spot() {
        assert_eq!(hand_at(Some((10.0, 20.0)), Some((11.0, 21.0)), (0.0, 0.0)), (10.0, 20.0));
        assert_eq!(hand_at(None, Some((11.0, 21.0)), (0.0, 0.0)), (11.0, 21.0), "desktop lost the foreground: the real cursor");
        assert_eq!(hand_at(None, None, (5.0, 6.0)), (5.0, 6.0), "no cursor at all: where the hand was");
    }

    /// The root cause of a pet turning dizzy under a steady hand: while carried, the pet sits `grab_off` away from the hand, and the
    /// old fallback for a missing cursor was the pet's own position, so the hand "jumped" by that offset and back on every dropout
    /// (a foreground flicker, or the cursor crossing to the other monitor); four such reversals in 1.3 s read as a shake.
    #[test]
    fn a_dropout_of_the_front_cursor_is_not_a_shake() {
        let (k, off) = (1.25f32, (46.0f32, 0.0f32)); // the pet's centre is 46 px from where it was grabbed
        let amp = 30.0 * k;
        let run = |hand: &dyn Fn(Option<(f32, f32)>, (f32, f32), (f32, f32)) -> (f32, f32)| {
            let (mut shake, mut last, mut pet, mut shaken) = (Shake::new(), (600.0f32, 400.0f32), (646.0f32, 400.0f32), false);
            for n in 0..120 {
                let real = (600.0 + n as f32 * 2.0, 400.0); // a steady, slow carry to the right
                let front = (n % 3 != 0).then_some(real); // the desktop drops out of the foreground every third frame
                let h = hand(front, last, pet);
                last = h;
                pet = (h.0 + off.0, h.1 + off.1);
                shaken |= shake.feed(1.0 / 60.0, h, amp);
            }
            shaken
        };
        assert!(run(&|front, _, pet| front.unwrap_or(pet)), "the old rule (the pet's own place) must show up as a shake");
        assert!(!run(&|front, last, _| hand_at(front, None, last)), "the new rule keeps the last hand and shows no shake");
    }

    /// A press that has not yet become a click or a pick-up never survives the desktop losing the foreground.
    #[test]
    fn a_pending_press_ends_when_the_desktop_loses_the_foreground() {
        let ms = Duration::from_millis;
        use PressStep::*;
        assert_eq!(press_step(true, false, true, false, false, ms(50)), Wait, "held a moment on the desktop");
        assert_eq!(press_step(true, false, true, false, true, ms(50)), Grab, "moved: a pick-up");
        assert_eq!(press_step(true, false, true, false, false, ms(300)), Grab, "held long: a pick-up");
        assert_eq!(press_step(false, true, true, false, false, ms(80)), Click, "let go in place: a click");
        assert_eq!(press_step(true, false, false, false, false, ms(300)), Drop, "another window took the foreground: not a pick-up");
        assert_eq!(press_step(false, true, false, false, false, ms(80)), Drop, "released after another window took the foreground: not a click");
        assert_eq!(press_step(false, false, true, false, false, ms(80)), Drop, "no longer down");
    }

    /// A tap is read from a sticky "pressed since the last call" bit: a click that minimised a window and revealed the desktop
    /// under the cursor, or one made while the pets were paused, is not a tap on the pet beneath.
    #[test]
    fn a_stale_press_is_not_a_tap_on_a_pet() {
        assert!(tap_counts(true, true, 0.033), "a real tap: the desktop was in front on the previous frame");
        assert!(!tap_counts(true, false, 0.033), "the desktop only just came to the front: the click was made elsewhere");
        assert!(!tap_counts(true, true, 3.0), "the previous frame is old (the pets were paused)");
        assert!(!tap_counts(false, true, 0.033), "no press at all");
    }
}
