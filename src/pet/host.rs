//! Live glue for the pets on the primary screen: a background thread keeps the icon map fresh
//! (only while the pets are awake), the cursor and the mouse button are polled each pet frame (no input
//! hooks, so a moving mouse never wakes a sleeping pet), the brains are stepped, their sounds played and the poses drawn.
//!
//! Mouse: the wallpaper window sits behind the icons and gets no mouse input, so a press is seen by polling and
//! is never consumed (the desktop still gets it). A press on a pet's own pixels (and not on an icon) is held back
//! until it is clear what it is: a quick release is a click (the pet jumps), moving or holding is a pick-up
//! (the pet dangles under the cursor until the button is let go, then falls and lands).
use super::brain::{Drag, Item, Pet, Pose, Species, World};
use super::draw::Painter;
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
struct Shared { items: Mutex<(Vec<DesktopItem>, bool)>, awake: AtomicBool, stop: AtomicBool }

/// Where the pet screen sits: monitor rect (screen px), backbuffer size and pixels per logical unit.
pub struct View { pub mon: RECT, pub scale: f32, pub size: (i32, i32), pub k: f32 }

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
}

fn refresh_loop(s: Arc<Shared>) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut logged = false;
    while !s.stop.load(Ordering::Relaxed) {
        if s.awake.load(Ordering::Relaxed) {
            match icons::desktop_items() {
                Ok(v) => { *s.items.lock().unwrap() = (v, icons::bin_full()); logged = false; }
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
    pub fn new(gfx: &Gfx, size: (i32, i32)) -> Result<Host> {
        let shared = Arc::new(Shared::default());
        shared.awake.store(true, Ordering::Relaxed);
        let s2 = shared.clone();
        let thread = std::thread::Builder::new().name("pet-icons".into()).spawn(move || refresh_loop(s2)).ok();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1);
        Ok(Host { brains: vec![Pet::new(seed, size.0 as f32, size.1 as f32)], painter: Painter::new(gfx)?, audio: Audio::new(), shared, thread,
            last: Instant::now(), cursor: None, still_since: Instant::now(), down: false, last_press: None, press: None, hand: (0.0, 0.0), grab: None, seed, poses: Vec::new() })
    }

    pub fn set_awake(&mut self, on: bool) {
        self.shared.awake.store(on, Ordering::Relaxed);
        if on { self.last = Instant::now(); }
        self.cursor = None; // the next frame starts afresh: nothing seen before the pause counts as "already in front"
        if !on { self.audio.stop(); self.press = None; self.grab = None; }
    }

    /// Advance the pets to now and keep their poses for drawing. Returns true when they are calm
    /// (only blinking), so the caller can drop to 10 fps.
    pub fn step(&mut self, v: &View, cfg: &PetCfg, ar: bool, desktop_in_front: bool) -> bool {
        let now = Instant::now();
        let clock = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let species = match cfg.kind.resolve(clock.wMonth as u32) {
            PetKind::Penguin => Species::Penguin, PetKind::Lizard => Species::Lizard, PetKind::Cricket => Species::Cricket, _ => Species::Frog };
        // 1-3 pets, all the same animal, started apart
        let want = cfg.pets();
        while self.brains.len() < want {
            let n = self.brains.len() as u32;
            let mut b = Pet::new(self.seed.wrapping_add(7919 * (n + 1)), v.size.0 as f32, v.size.1 as f32);
            let at = self.brains[0].pos();
            b.place(at.0 + 150.0 * v.k * n as f32, at.1);
            self.brains.push(b);
        }
        self.brains.truncate(want);
        if self.grab.is_some_and(|g| g >= want) || self.press.as_ref().is_some_and(|p| p.pet >= want) { self.grab = None; self.press = None; }
        for b in &mut self.brains { b.species = species; }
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
        let (mut click, mut dbl) = (None::<usize>, None);
        let mut drag = (None::<usize>, Drag::None);
        if !cfg.click_through {
            // the pet lowest on the screen is in front: it is the one picked
            let on_pet = |me: &Self, (bx, by): (f32, f32)| (0..me.poses.len().min(me.brains.len())).filter(|&i| me.painter.hit(&me.poses[i], v.k, (bx, by)))
                .max_by(|&a, &b| me.poses[a].y.total_cmp(&me.poses[b].y));
            let on_icon = |(bx, by): (f32, f32)| items.iter().any(|i| bx >= i.l && bx <= i.r && by >= i.t && by <= i.b);
            if let (true, Some(c), Some(b)) = (pressed || tapped, cur, cursor) {
                let hit = if on_icon(b) { None } else { on_pet(self, b) };
                let quick = self.last_press.is_some_and(|(t, q)| now.duration_since(t).as_millis() <= unsafe { GetDoubleClickTime() } as u128
                    && (q.x - c.x).abs() <= 8 && (q.y - c.y).abs() <= 8);
                match hit {
                    Some(i) if tapped => { click = Some(i); self.last_press = None; }
                    Some(i) => { self.press = Some(Press { pet: i, at: c, since: now }); self.last_press = None; }
                    None if quick && !on_icon(b) => { dbl = Some(b); self.last_press = None; }
                    None => self.last_press = Some((now, c)),
                }
            }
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
        } else { self.press = None; self.grab = None; }

        // ---- the brains ----
        let hour = clock.wHour as u32;
        let floor = cfg.floor.then(|| work_bottom().map(|b| (b - v.mon.top) as f32 * v.scale)).flatten()
            .map(|line| (line - if super::draw::art(species).stand { 2.0 * kp } else { body.r * 0.55 * kp }).min(v.size.1 as f32 - (body.r + 4.0) * kp));
        let base = World { w: v.size.0 as f32, h: v.size.1 as f32, k: v.k, hour, items: &items, bin_full, cursor,
            cursor_still_s: now.duration_since(self.still_since).as_secs_f32(), click_frog: false, dbl: None, hunt: cfg.hunt, ar,
            scale, energy: cfg.energy(), eat: cfg.eat, talk: cfg.talk, night_sleep: cfg.night_sleep, floor, drag: Drag::None, moods: cfg.moods };
        // a dropped fly goes to the nearest pet
        let nearest = dbl.map(|(x, y)| (0..self.brains.len()).min_by(|&a, &b| {
            let d = |i: usize| { let q = self.brains[i].pos(); (q.0 - x).hypot(q.1 - y) };
            d(a).total_cmp(&d(b)) }).unwrap_or(0));
        let mut calm = true;
        let mut poses = Vec::with_capacity(self.brains.len());
        for (i, b) in self.brains.iter_mut().enumerate() {
            let w = World { click_frog: click == Some(i), dbl: if nearest == Some(i) { dbl } else { None },
                drag: if drag.0 == Some(i) { drag.1 } else { Drag::None }, ..base };
            b.step(dt, &w);
            for s in b.drain_sfx() {
                // a bubble's own call only when the bubble is shown
                if cfg.sound && (cfg.bubbles || !matches!(s, super::brain::Sfx::Bubble(_))) { self.audio.play(s, species, cfg.volume, now); }
            }
            let mut pose = b.pose(&w);
            if !cfg.bubbles { pose.bubble = None; }
            calm &= b.calm();
            poses.push(pose);
        }
        self.poses = poses; // in brain order: `press` and `grab` index into it
        calm && cursor.is_none() && self.press.is_none() && self.grab.is_none()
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
