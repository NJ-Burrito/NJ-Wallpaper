//! Live glue for the frog on the primary screen: a background thread keeps the icon map fresh
//! (only while the frog is awake), the cursor and clicks are polled each pet frame (no input hooks,
//! so a moving mouse never wakes a sleeping frog), and the brain is stepped and drawn.
use super::brain::{Item, Pet, Pose, Species, World};
use super::draw::Painter;
use super::icons::{self, DesktopItem};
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
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON};

#[derive(Default)]
struct Shared { items: Mutex<(Vec<DesktopItem>, bool)>, awake: AtomicBool, stop: AtomicBool }

/// Where the pet screen sits: monitor rect (screen px), backbuffer size and pixels per logical unit.
pub struct View { pub mon: RECT, pub scale: f32, pub size: (i32, i32), pub k: f32 }

pub struct Host {
    brain: Pet,
    painter: Painter,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    last: Instant,
    cursor: Option<POINT>,
    still_since: Instant,
    down: bool,
    last_press: Option<(Instant, POINT)>,
    pub pose: Option<Pose>,
}

fn refresh_loop(s: Arc<Shared>) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut logged = false;
    while !s.stop.load(Ordering::Relaxed) {
        if s.awake.load(Ordering::Relaxed) {
            match icons::desktop_items() {
                Ok(v) => { *s.items.lock().unwrap() = (v, icons::bin_full()); logged = false; }
                // explorer restarting: keep the last map, retry next round
                Err(e) => if !logged { crate::app::log(&format!("frog: no icon map yet: {e}")); logged = true; },
            }
        }
        for _ in 0..25 { if s.stop.load(Ordering::Relaxed) { break; } std::thread::sleep(Duration::from_millis(200)); }
    }
    unsafe { CoUninitialize(); }
}

impl Host {
    pub fn new(gfx: &Gfx, size: (i32, i32)) -> Result<Host> {
        let shared = Arc::new(Shared::default());
        shared.awake.store(true, Ordering::Relaxed);
        let s2 = shared.clone();
        let thread = std::thread::Builder::new().name("frog-icons".into()).spawn(move || refresh_loop(s2)).ok();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1);
        Ok(Host { brain: Pet::new(seed, size.0 as f32, size.1 as f32), painter: Painter::new(gfx)?, shared, thread,
            last: Instant::now(), cursor: None, still_since: Instant::now(), down: false, last_press: None, pose: None })
    }

    pub fn set_awake(&mut self, on: bool) {
        self.shared.awake.store(on, Ordering::Relaxed);
        if on { self.last = Instant::now(); }
    }

    /// Advance the frog to now and keep the pose for drawing. Returns true when it is calm
    /// (only blinking), so the caller can drop to 10 fps.
    pub fn step(&mut self, v: &View, cfg: &PetCfg, ar: bool, desktop_in_front: bool) -> bool {
        let now = Instant::now();
        let clock = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        self.brain.species = match cfg.kind.resolve(clock.wMonth as u32) {
            PetKind::Penguin => Species::Penguin, PetKind::Lizard => Species::Lizard, PetKind::Cricket => Species::Cricket, _ => Species::Frog };
        let body = self.brain.species.body();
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
        let on_screen = unsafe { GetCursorPos(&mut p).is_ok() } && p.x >= v.mon.left && p.x < v.mon.right && p.y >= v.mon.top && p.y < v.mon.bottom;
        let cur = (desktop_in_front && on_screen).then_some(p);
        if cur.map(|c| (c.x, c.y)) != self.cursor.map(|c| (c.x, c.y)) { self.still_since = now; }
        self.cursor = cur;
        let cursor = cur.map(|c| to_buf(c.x, c.y));

        // clicks: polled, so a very short tap between two frames can be missed (shortcut: good
        // enough for a toy; Raw Input would catch every one but wakes the loop on each mouse move)
        let vk = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
        let st = unsafe { GetAsyncKeyState(vk.0 as i32) };
        let down = st < 0;
        let pressed = (down && !self.down) || (!down && st & 1 != 0);
        self.down = down;
        let (mut click_frog, mut dbl) = (false, None);
        if let (true, Some(c), Some((bx, by))) = (pressed, cur, cursor) {
            let pose = self.brain.pose(&World { w: 0.0, h: 0.0, k: v.k, hour: 12, items: &[], bin_full, cursor: None, cursor_still_s: 0.0, click_frog: false, dbl: None, hunt: false, ar });
            let on_frog = (bx - pose.x).abs() <= body.r * v.k && by >= pose.y - pose.lift - (body.top + 6.0) * v.k && by <= pose.y + body.r * v.k;
            let on_icon = items.iter().any(|i| bx >= i.l && bx <= i.r && by >= i.t && by <= i.b);
            let quick = self.last_press.is_some_and(|(t, q)| now.duration_since(t).as_millis() <= unsafe { GetDoubleClickTime() } as u128
                && (q.x - c.x).abs() <= 8 && (q.y - c.y).abs() <= 8);
            if on_frog { click_frog = true; self.last_press = None; }
            else if quick && !on_icon { dbl = Some((bx, by)); self.last_press = None; }
            else { self.last_press = Some((now, c)); }
        }

        let hour = clock.wHour as u32;
        let w = World { w: v.size.0 as f32, h: v.size.1 as f32, k: v.k, hour, items: &items, bin_full, cursor,
            cursor_still_s: now.duration_since(self.still_since).as_secs_f32(), click_frog, dbl, hunt: cfg.hunt, ar };
        self.brain.step(dt, &w);
        let mut pose = self.brain.pose(&w);
        if !cfg.bubbles { pose.bubble = None; }
        self.pose = Some(pose);
        self.brain.calm() && cursor.is_none()
    }

    pub fn draw(&self, target: &ID3D11Texture2D, v: &View, ar: bool) {
        if let Some(p) = &self.pose {
            if let Err(e) = self.painter.draw(target, p, v.k, (v.size.0 as f32, v.size.1 as f32), ar) { crate::app::log(&format!("frog draw: {e}")); }
        }
    }

    /// The frog curls up: closed eyes, "z z", no bubble (drawn once when the wallpaper pauses).
    pub fn draw_asleep(&mut self, target: &ID3D11Texture2D, v: &View, ar: bool) {
        if let Some(p) = &mut self.pose { p.look = None; p.zz = true; p.bubble = None; p.tongue = None; p.lift = 0.0; p.squash = 0.0; p.legs = 0.0; }
        self.draw(target, v, ar);
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}
