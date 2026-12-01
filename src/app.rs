//! The wallpaper process: one surface per monitor, frame pacing, auto-pause, config watch, tray.
use crate::config::{self, Act, Config};
use crate::media::{self, Content};
use crate::monitors::{self, Monitor};
use crate::pet::host::{Host, View};
use crate::layer::Layer;
use crate::surface::Surface;
use crate::{desktop, gfx::Gfx, pause, tray, update};
use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::Shell::NIN_BALLOONUSERCLICK;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct Events { display: bool, locked: Option<bool>, tray_left: bool, tray_right: bool, taskbar: bool, update: Option<usize>, balloon: bool }

thread_local! { static EV: RefCell<Events> = RefCell::new(Events::default()); }
static mut TASKBAR_CREATED: u32 = 0;
/// An update check on its worker thread is done; wparam = `update::Code`.
const WM_UPDATE: u32 = WM_APP + 2;

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let set = |f: fn(&mut Events)| EV.with(|e| f(&mut e.borrow_mut()));
    match m {
        WM_CLOSE | WM_ENDSESSION => unsafe { PostQuitMessage(0) },
        WM_DISPLAYCHANGE | WM_DPICHANGED => set(|e| e.display = true),
        WM_WTSSESSION_CHANGE if w.0 == WTS_SESSION_LOCK as usize => set(|e| e.locked = Some(true)),
        WM_WTSSESSION_CHANGE if w.0 == WTS_SESSION_UNLOCK as usize => set(|e| e.locked = Some(false)),
        tray::WM_TRAY => match (l.0 as u32) & 0xFFFF {
            WM_LBUTTONUP => set(|e| e.tray_left = true),
            WM_RBUTTONUP | WM_CONTEXTMENU => set(|e| e.tray_right = true),
            NIN_BALLOONUSERCLICK => set(|e| e.balloon = true),
            _ => {}
        },
        WM_UPDATE => EV.with(|e| e.borrow_mut().update = Some(w.0)),
        // explorer restarted: tray icon and desktop parent must be re-made
        _ if m == unsafe { TASKBAR_CREATED } && m != 0 => set(|e| e.taskbar = true),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

struct Screen { mon: Monitor, surface: Surface, content: Option<Content>, file: Option<String>, fit: media::fit::FitOpts, paused: bool, act: Act, reason: Option<pause::Reason>,
    /// The still under the frog (primary screen, frog on, not a video).
    cache: Option<ID3D11Texture2D> }

fn view(s: &Screen, scale: f32) -> View {
    let dpi = unsafe { GetDpiForWindow(s.surface.hwnd) }.max(96) as f32 / 96.0;
    View { mon: s.mon.rect, scale, size: s.surface.size, k: dpi * scale, over: false }
}

/// The pets on the overlay: it covers the monitor 1:1, so there is no quality scale.
fn overlay_view(s: &Screen) -> View {
    let dpi = unsafe { GetDpiForWindow(s.surface.hwnd) }.max(96) as f32 / 96.0;
    let r = s.mon.rect;
    View { mon: r, scale: 1.0, size: (r.right - r.left, r.bottom - r.top), k: dpi, over: true }
}

struct App {
    gfx: Gfx,
    hwnd: HWND,
    parent: HWND,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    screens: Vec<Screen>,
    locked: bool,
    probe: pause::Probe,
    /// The version a silent check found, until the user acts on its balloon.
    update_tag: String,
    pet: Option<Host>,
    /// The pets' layer above the icons (None: they walk behind the icons on the wallpaper, as before).
    layer: Option<Layer>,
    /// Whether `pet` was made for the overlay (its coordinates are then the monitor's, not the quality-scaled backbuffer's).
    pet_over: bool,
    next_pet: Instant,
    /// Writes the pets' mood and hunger for the settings window.
    pet_state: crate::pet_state::Publisher,
    ar: bool,
}

pub fn log(msg: &str) {
    use std::io::Write;
    let dir = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("NJ-Wallpaper");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("log.txt")) {
        let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {msg}");
    }
}

fn mtime() -> Option<SystemTime> { std::fs::metadata(config::path()).and_then(|m| m.modified()).ok() }

thread_local!(static FRAMES: RefCell<(Option<Instant>, Vec<f32>)> = RefCell::new((None, Vec::new())));

/// A tick that drew nothing (the pet stood still or was calm) ends the run of consecutive frames the statistics are about.
fn frame_stats_break() { FRAMES.with(|t| t.borrow_mut().0 = None); }

/// Dev measurement (`NJW_FRAMESTATS=1`): logs the spread of the moving pet's frame intervals every 300 frames.
fn frame_stats() {
    if std::env::var_os("NJW_FRAMESTATS").is_none() { return; }
    FRAMES.with(|t| {
        let (last, v) = &mut *t.borrow_mut();
        let now = Instant::now();
        // a gap over 120 ms is the pet standing still (nothing was presented), not a late frame
        if let Some(l) = last.replace(now) { let ms = (now - l).as_secs_f32() * 1000.0; if ms < 120.0 { v.push(ms); } }
        if v.len() >= 300 {
            v.sort_by(f32::total_cmp);
            let q = |p: f32| v[((v.len() - 1) as f32 * p) as usize];
            log(&format!("pet frames ms: p5 {:.1} p50 {:.1} p95 {:.1} max {:.1}", q(0.05), q(0.5), q(0.95), v[v.len() - 1]));
            v.clear();
        }
    });
}

/// Dev measurement (`NJW_FRAMESTATS=1`): the overlay's updates and pixels sent, every 10 seconds.
fn overlay_stats(l: &Layer) {
    use std::cell::RefCell;
    thread_local!(static T: RefCell<(Option<Instant>, u64, u64, u64, f32)> = RefCell::new((None, 0, 0, 0, 0.0)));
    if std::env::var_os("NJW_FRAMESTATS").is_none() { return; }
    T.with(|t| {
        let (at, f0, p0, u0, m0) = &mut *t.borrow_mut();
        let now = Instant::now();
        let start = *at.get_or_insert(now);
        if now.duration_since(start).as_secs() >= 10 {
            // a new layer (the old one was dropped in a rebuild) starts its counters from zero again
            if l.frames < *f0 { (*f0, *p0, *u0, *m0) = (0, 0, 0, 0.0); }
            let n = (l.frames - *f0).max(1) as f32;
            log(&format!("overlay parts (ms per update, since the start): paint {:.2}, read back {:.2}, send {:.2}", l.ms_parts[0] / l.frames.max(1) as f32, l.ms_parts[1] / l.frames.max(1) as f32, l.ms_parts[2] / l.frames.max(1) as f32));
            log(&format!("overlay: {} updates ({} whole), {} Kpx sent in {:.0} s; paint+send {:.1} ms avg, {:.1} ms worst", l.frames - *f0, l.fulls - *u0, (l.sent_px - *p0) / 1000,
                now.duration_since(start).as_secs_f32(), (l.ms_total - *m0) / n, l.ms_max));
            (*at, *f0, *p0, *u0, *m0) = (Some(now), l.frames, l.sent_px, l.fulls, l.ms_total);
        }
    });
}

/// "Back to normal" is the tools being switched off (the tray item, the settings button or the switch): the wallpaper process then
/// clears every stroke and costume at once.
fn tools_switched_off(old: &Config, new: &Config) -> bool { old.pet.tools && !new.pet.tools }

/// Same files and fits on every screen (a screen's sound settings are not a visual change).
fn same_looks(a: &Config, b: &Config) -> bool {
    a.screens.len() == b.screens.len()
        && a.screens.iter().zip(&b.screens).all(|((ka, sa), (kb, sb))| ka == kb && sa.file == sb.file && sa.fit == sb.fit
            && sa.anchor == sb.anchor && sa.zoom == sb.zoom && sa.bg == sb.bg && sa.blur == sb.blur)
}

#[cfg(test)]
mod looks_tests {
    use super::*;
    #[test]
    fn fit_options_rebuild_and_sound_does_not() {
        let mut a = Config::default();
        a.screens.insert("S".into(), config::ScreenCfg::default());
        for f in [|s: &mut config::ScreenCfg| s.zoom = 150, |s: &mut config::ScreenCfg| s.blur = true,
                  |s: &mut config::ScreenCfg| s.bg = "#112233".into(), |s: &mut config::ScreenCfg| s.anchor = config::Anchor::TopLeft] {
            let mut b = a.clone(); f(b.screens.get_mut("S").unwrap());
            assert!(needs_rebuild(&a, &b));
        }
        let mut b = a.clone(); b.screens.get_mut("S").unwrap().volume = Some(40);
        assert!(!needs_rebuild(&a, &b));
    }
}

/// Changes that need surfaces rebuilt (anything except pause, rules, sound, language, autostart).
fn needs_rebuild(a: &Config, b: &Config) -> bool {
    a.quality != b.quality || !same_looks(a, b) || a.pet.enabled != b.pet.enabled || a.pet.over_icons != b.pet.over_icons
}

impl App {
    /// The pets' layer: made when the pet and "walk over icons" are on and the shell has an icon window; else the old way (behind the icons).
    fn make_layer(&mut self) {
        self.layer = None; // a window of ours that outlives its owner would be left behind
        if !(self.cfg.pet.enabled && self.cfg.pet.over_icons) { return; }
        let Some(mon) = monitors::list().into_iter().find(|m| m.primary) else { return };
        match desktop::icons_owner().and_then(|o| Layer::new(&self.gfx, o, mon.rect)) {
            Ok(l) => self.layer = Some(l),
            Err(e) => log(&format!("pets: no layer over the icons, they walk behind them: {e}")),
        }
    }

    fn rebuild(&mut self) {
        self.screens.clear();
        self.make_layer();
        let over = self.layer.is_some();
        self.parent = match desktop::wallpaper_parent() { Ok(p) => p, Err(e) => { log(&format!("no desktop parent: {e}")); return; } };
        let origin = monitors::virtual_origin();
        for (mon, sc) in monitors::assign(&monitors::list(), &self.cfg) {
            let rect = monitors::to_parent(mon.rect, origin);
            let surface = match Surface::new(&self.gfx, self.parent, rect, self.cfg.quality.scale()) {
                Ok(s) => s, Err(e) => { log(&format!("surface {}: {e}", mon.id)); continue; }
            };
            let span = media::fit::span_for(mon.rect, (origin.x, origin.y), monitors::virtual_size(), self.cfg.quality.scale());
            let fit = media::fit::FitOpts::from_cfg(&sc, self.cfg.quality.scale(), Some(span));
            let content = sc.file.as_ref().and_then(|f| match media::open(&self.gfx, &surface, f, &fit) {
                Ok(c) => Some(c),
                Err(e) => { log(&format!("can't play {}: {e}", f.display())); None }
            });
            let video = matches!(content, Some(Content::Video(_)));
            if content.is_none() { let _ = surface.clear(&self.gfx); }
            let cache = if self.cfg.pet.enabled && mon.primary && !video && !over {
                surface.snapshot(&self.gfx).map_err(|e| log(&format!("frog: no still copy: {e}"))).ok()
            } else { None };
            if !video { let _ = surface.present(0); }
            let file = sc.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
            self.screens.push(Screen { mon, surface, content, file, fit, paused: false, act: Act::Keep, reason: None, cache });
        }
        // the frog lives in App, so its state survives a rebuild
        if !self.cfg.pet.enabled || self.pet_over != over { self.pet = None; }
        self.pet_over = over;
        if self.cfg.pet.enabled && self.pet.is_none() {
            if let Some(i) = self.pet_screen() {
                let r = self.screens[i].mon.rect;
                let size = if over { (r.right - r.left, r.bottom - r.top) } else { self.screens[i].surface.size };
                match Host::new(&self.gfx, size, crate::pet_state::read_homes()) { Ok(h) => self.pet = Some(h), Err(e) => log(&format!("frog: {e}")) }
            }
        }
        log(&format!("rebuilt: {} screen(s), quality {:?}, warp={}, pets on the overlay={}", self.screens.len(), self.cfg.quality, self.gfx.is_warp(), over));
    }

    /// Paint the overlay once, whole (no pet tick runs while the wallpaper is paused, but "back to normal" must still show at once).
    fn repaint_overlay(&mut self) {
        let (Some(i), Some(host), Some(layer)) = (self.screens.iter().position(|s| s.mon.primary), &mut self.pet, &mut self.layer) else { return };
        let v = overlay_view(&self.screens[i]);
        if let Err(e) = host.render(layer, &self.gfx, v.k, self.ar, true) { log(&format!("pets: overlay paint: {e}")); }
    }

    fn tip(&self) -> String {
        let primary = self.screens.iter().find(|s| s.mon.primary).or(self.screens.first());
        tray::tooltip(&self.cfg, primary.and_then(|s| s.file.as_deref()))
    }

    fn apply_config(&mut self, new: Config) {
        let rebuild = needs_rebuild(&self.cfg, &new);
        if new.start_with_windows != self.cfg.start_with_windows { set_autostart(new.start_with_windows); }
        let back_to_normal = tools_switched_off(&self.cfg, &new);
        let toy = crate::pet::toybox::command(self.cfg.pet.toy, new.pet.toy);
        self.cfg = new;
        self.ar = self.cfg.lang.is_arabic();
        if rebuild { self.rebuild(); }
        // "back to normal" (the tools switched off): every doodle and costume goes now, even while the wallpaper is paused
        if back_to_normal { if let Some(h) = &mut self.pet { h.normal(); } self.repaint_overlay(); }
        // a toy button (tray or settings): a toy drops onto the desktop, or every toy goes
        if let (Some(cmd), Some(h)) = (toy, &mut self.pet) {
            match cmd { crate::pet::toybox::Cmd::Summon(kind) => { h.summon(kind); } crate::pet::toybox::Cmd::Clear => { h.clear_toys(); self.repaint_overlay(); } }
        }
        self.probe_pause();
        tray::update(self.hwnd, &self.tip());
    }

    fn save_and_apply(&mut self, new: Config) {
        if let Err(e) = config::save(&new) { log(&format!("save config: {e}")); }
        self.cfg_mtime = mtime();
        self.apply_config(new);
    }

    fn probe_pause(&mut self) {
        let mons: Vec<Monitor> = self.screens.iter().map(|s| s.mon.clone()).collect();
        // another app's sound matters when the rule pauses, or when a video that is audible could be muted by it
        let rule = self.cfg.auto_pause.audio;
        let audible = self.screens.iter().any(|s| matches!(s.content, Some(Content::Video(_))) && self.cfg.volume_for(&s.mon.id) > 0.0);
        let st = self.probe.run(&mons, self.locked, &self.cfg, rule >= Act::Pause || (rule == Act::Mute && audible));
        for s in &mut self.screens {
            let (act, why) = pause::decide(&s.mon.id, &st, &self.cfg);
            let p = act >= Act::Pause;
            if let Some(Content::Video(v)) = &mut s.content {
                v.set_volume(if act >= Act::Mute { 0.0 } else { self.cfg.volume_for(&s.mon.id) });
                if p != s.paused || act != s.act { v.set_paused(p, act == Act::Stop); }
            }
            if act != s.act { log(&format!("{}: {:?} -> {:?} ({:?})", s.mon.id, s.act, act, why)); }
            (s.act, s.reason) = (act, why);
            if p != s.paused {
                s.paused = p;
                if let (true, Some(host)) = (s.mon.primary, &mut self.pet) {
                    host.set_awake(!p);
                    if let Some(layer) = &mut self.layer {
                        // the pets sleep on the overlay while the wallpaper is paused; waking them repaints it whole
                        if p { host.asleep_poses(); let v = overlay_view(s); let _ = host.render(layer, &self.gfx, v.k, self.ar, true); } else { layer.invalidate(); }
                    } else if let (true, Some(c)) = (p, &s.cache) {
                        // a still stays on screen while paused: leave the frog curled up asleep on it
                        let v = view(s, self.cfg.quality.scale());
                        if s.surface.restore(&self.gfx, c).is_ok() {
                            if let Ok(bb) = s.surface.backbuffer() { host.draw_asleep(&bb, &v, self.ar); }
                            let _ = s.surface.present(0);
                        }
                    }
                }
            }
        }
    }

    fn animating(&self) -> bool {
        self.screens.iter().any(|s| !s.paused && matches!(s.content, Some(Content::Video(_))))
    }

    /// Present interval in refreshes: animation is paced by the display, never by a coarse timer
    /// (a 15.6 ms timer gave 31/47 ms frames at 30 fps: the pet juddered and looked doubled).
    fn sync(&self) -> u32 { if self.cfg.quality.fps() >= 60 { 1 } else { 2 } }

    /// The primary screen plays a video: the pet is stepped on the video's frames (one clock, one wait for the display per loop):
    /// drawn into the video's frame, or, on the overlay, painted and sent right after the frame is presented.
    fn pet_on_video(&self) -> bool {
        self.pet_screen().is_some_and(|i| !self.screens[i].paused && matches!(self.screens[i].content, Some(Content::Video(_))))
    }

    /// True when at least one frame was presented (and so waited for the display).
    fn draw_frame(&mut self) -> bool {
        let (scale, sync, ar) = (self.cfg.quality.scale(), self.sync(), self.ar);
        let on_overlay = self.layer.is_some();
        let (mut shown, mut pet_frame) = (false, false);
        for s in &mut self.screens {
            if s.paused { continue; }
            if let Some(Content::Video(v)) = &mut s.content {
                if v.tick(&self.gfx, &s.surface, &s.fit) {
                    if let (true, false, Some(host), Ok(bb)) = (s.mon.primary, on_overlay, &mut self.pet, s.surface.backbuffer()) {
                        let vw = view(s, scale);
                        host.step(&vw, &self.cfg.pet, ar, pause::desktop_in_front());
                        host.draw(&bb, &vw, ar);
                    }
                    // only the first screen waits for the refresh; the others present in the same interval
                    let _ = s.surface.present(if shown { 0 } else { sync });
                    shown = true;
                    pet_frame |= s.mon.primary;
                }
            }
        }
        // the pets on the overlay ride the same clock: no wait of their own (the present above was the wait)
        if pet_frame && on_overlay && self.pet.is_some() { self.pet_tick_overlay(false); }
        shown
    }

    fn pet_screen(&self) -> Option<usize> { self.screens.iter().position(|s| s.mon.primary) }

    fn pet_active(&self) -> bool {
        self.pet.is_some() && self.pet_screen().is_some_and(|i| !self.screens[i].paused)
    }

    /// On a still: step the pet, repaint the still and the pet. A moving pet presents on the display's
    /// refresh (Duration::ZERO: the present itself waits); a calm one repaints at 10 fps to save power.
    fn pet_tick(&mut self) -> Duration {
        if self.layer.is_some() { return self.pet_tick_overlay(true); }
        let sync = self.sync();
        let (Some(i), Some(host)) = (self.pet_screen(), &mut self.pet) else { return Duration::from_secs(1) };
        let s = &self.screens[i];
        let v = view(s, self.cfg.quality.scale());
        let calm = host.step(&v, &self.cfg.pet, self.ar, pause::desktop_in_front());
        self.pet_state.publish(&host.stats(), host.homes(), Instant::now());
        if let Some(c) = &s.cache {
            if s.surface.restore(&self.gfx, c).is_ok() {
                if let Ok(bb) = s.surface.backbuffer() { host.draw(&bb, &v, self.ar); }
                if s.surface.present(if calm { 0 } else { sync }).is_ok() && !calm { frame_stats(); return Duration::ZERO; }
            }
        }
        Duration::from_millis(100)
    }

    /// The pets on the overlay: step, then paint and send only what changed. A moving pet is paced by the display (one wait for the
    /// next composition per refresh, as the wallpaper's own present does; `wait` is false when a video's present already waited);
    /// a still one costs nothing but a 10 Hz look at the cursor.
    fn pet_tick_overlay(&mut self, wait: bool) -> Duration {
        let sync = self.sync();
        let (Some(i), Some(host), Some(layer)) = (self.pet_screen(), &mut self.pet, &mut self.layer) else { return Duration::from_secs(1) };
        let v = overlay_view(&self.screens[i]);
        let calm = host.step(&v, &self.cfg.pet, self.ar, pause::desktop_in_front());
        self.pet_state.publish(&host.stats(), host.homes(), Instant::now());
        overlay_stats(layer);
        // the layer takes the click only while the cursor is on a pet, so the icon under the pet does not also get it
        layer.ov.set_capture(host.hover && !self.cfg.pet.click_through);
        match host.render(layer, &self.gfx, v.k, self.ar, false) {
            Ok(true) if !calm => { frame_stats(); if wait { for _ in 0..sync { unsafe { let _ = DwmFlush(); } } } return Duration::ZERO; }
            Ok(_) => frame_stats_break(),
            Err(e) => log(&format!("pets: overlay paint: {e}")),
        }
        if calm { Duration::from_millis(100) } else { Duration::from_millis(8) }
    }

    fn on_tray_menu(&mut self) {
        let mut shown: Vec<&Screen> = self.screens.iter().collect();
        shown.sort_by_key(|s| (!s.mon.primary, s.mon.id.clone()));
        let nums: Vec<usize> = shown.iter().enumerate().map(|(i, s)| screen_number(&s.mon.id, i)).collect();
        let ids: Vec<String> = shown.iter().map(|s| s.mon.id.clone()).collect();
        let Some(cmd) = tray::menu(self.hwnd, &tray::model(&self.cfg, self.ar, &nums), self.ar) else { return };
        let mut c = self.cfg.clone();
        if !tray::apply(&mut c, cmd) {
            match cmd {
                tray::Cmd::Next(i) => if !ids.get(i).is_some_and(|id| next_wallpaper(&mut c, id).is_some()) { return },
                tray::Cmd::Settings => { open_settings(); return; }
                tray::Cmd::Update => { self.check_update(true); return; }
                tray::Cmd::Quit => { unsafe { PostQuitMessage(0) }; return; }
                _ => return,
            }
        }
        self.save_and_apply(c);
    }

    /// Check on a worker thread (the network can be slow); `WM_UPDATE` brings the result back here.
    fn check_update(&self, manual: bool) {
        let h = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let (code, tag) = update::run(manual);
            *UPDATE_TAG.lock().unwrap_or_else(|e| e.into_inner()) = tag;
            if manual || code == update::Code::Available { unsafe { let _ = PostMessageW(HWND(h as _), WM_UPDATE, WPARAM(code as usize), LPARAM(0)); } }
        });
    }

    fn on_update(&mut self, code: update::Code) {
        let tag = UPDATE_TAG.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.update_tag = if code == update::Code::Available { tag.clone() } else { String::new() };
        tray::balloon(self.hwnd, "NJ-Wallpaper", &crate::settings::tr(code.key(), self.ar).replace("{tag}", &tag));
    }
}

static UPDATE_TAG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// "Screen N" number from the device name (DISPLAY2 -> 2), the same one the settings window shows.
fn screen_number(id: &str, i: usize) -> usize {
    id.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(i + 1)
}

/// The file after `current` in the library (wrapping); an empty library gives None.
pub fn next_in(files: &[std::path::PathBuf], current: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let at = current.and_then(|c| files.iter().position(|f| f.to_string_lossy().eq_ignore_ascii_case(&c.to_string_lossy())));
    files.get(at.map_or(0, |i| (i + 1) % files.len())).cloned()
}

/// Point screen `id` at the next library file.
fn next_wallpaper(c: &mut Config, id: &str) -> Option<()> {
    // same order as the library grid (random has no fixed order here, so seed 0)
    let files: Vec<std::path::PathBuf> = crate::settings::library::list(&c.library, c.lib_sort, 0).into_iter().map(|e| e.path).collect();
    let sc = c.screens.entry(id.to_string()).or_default();
    sc.file = Some(next_in(&files, sc.file.as_deref())?);
    Some(())
}

pub fn open_settings() {
    if let Ok(exe) = std::env::current_exe() {
        if let Err(e) = std::process::Command::new(exe).arg("/settings").spawn() { log(&format!("settings: {e}")); }
    }
}

pub fn set_autostart(on: bool) {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Run"), 0, KEY_SET_VALUE, &mut k).is_err() { return; }
        if on {
            let exe = std::env::current_exe().map(|p| format!("\"{}\"", p.display())).unwrap_or_default();
            let w: Vec<u16> = exe.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
            let _ = RegSetValueExW(k, w!("NJ-Wallpaper"), 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(k, w!("NJ-Wallpaper"));
        }
        let _ = RegCloseKey(k);
    }
}

pub fn run() -> Result<()> {
    unsafe {
        TASKBAR_CREATED = RegisterWindowMessageW(w!("TaskbarCreated"));
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: crate::install::host_class(), ..Default::default() };
        RegisterClassW(&wc);
        // hidden top-level window (message-only windows miss WM_DISPLAYCHANGE broadcasts)
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, crate::install::host_class(), w!("NJ-Wallpaper"), WS_POPUP, 0, 0, 0, 0, None, None, hinst, None)?;
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);

        let cfg = config::load_or_keep(None);
        if !cfg.library.exists() { let _ = std::fs::create_dir_all(&cfg.library); }
        let mut app = App { gfx: Gfx::new()?, hwnd, parent: HWND::default(), cfg_mtime: mtime(), ar: cfg.lang.is_arabic(), cfg, screens: vec![], locked: false, probe: pause::Probe::new(), update_tag: String::new(), pet: None, layer: None, pet_over: false, next_pet: Instant::now(), pet_state: crate::pet_state::Publisher::new() };
        app.rebuild();
        app.probe_pause();
        tray::add(hwnd, &app.tip());
        if app.cfg.update.check_on_start && update::due() { app.check_update(false); }

        let (mut next_frame, mut next_cfg, mut next_probe, mut next_attach) = (Instant::now(), Instant::now(), Instant::now(), Instant::now());
        'main: loop {
            let now = Instant::now();
            let mut wake = if app.animating() { next_frame.min(next_cfg) } else { next_cfg };
            if app.pet_active() { wake = wake.min(app.next_pet); }
            let ms = wake.saturating_duration_since(now).as_millis().min(INFINITE as u128 - 1) as u32;
            MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { break 'main; }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let ev = EV.with(|e| std::mem::take(&mut *e.borrow_mut()));
            if let Some(l) = ev.locked { app.locked = l; app.probe_pause(); }
            if ev.taskbar { tray::add(hwnd, &app.tip()); app.rebuild(); }
            if ev.display { app.rebuild(); }
            if ev.tray_left { open_settings(); }
            if ev.tray_right { app.on_tray_menu(); }
            if let Some(c) = ev.update { app.on_update(update::Code::from_u8(c)); }
            if ev.balloon && !app.update_tag.is_empty() { app.update_tag.clear(); app.check_update(true); }

            let now = Instant::now();
            if now >= next_cfg {
                next_cfg = now + Duration::from_millis(500);
                let m = mtime();
                if m != app.cfg_mtime {
                    app.cfg_mtime = m;
                    let new = config::load_or_keep(Some(&app.cfg));
                    if new != app.cfg { app.apply_config(new); }
                }
            }
            if now >= next_probe { next_probe = now + Duration::from_secs(1); app.probe_pause(); }
            if now >= next_attach {
                next_attach = now + Duration::from_secs(2);
                if desktop::needs_reattach(app.parent) || app.layer.as_ref().is_some_and(|l| desktop::needs_reattach(l.ov.owner)) { log("desktop parent gone: re-attaching"); app.rebuild(); }
                else if let Some(l) = &app.layer { l.ov.restack(); } // an app window never ends up under the pets
            }
            if app.animating() && now >= next_frame {
                // a presented frame already waited for the display; without one (no new video frame yet)
                // wait a short while on the timer instead of spinning
                next_frame = if app.draw_frame() { Instant::now() } else { now + Duration::from_millis(4) };
            }
            if app.pet_active() && !app.pet_on_video() && now >= app.next_pet {
                let step = app.pet_tick();
                app.next_pet = now + step;
            }
        }
        tray::remove(hwnd);
        app.pet = None;
        app.layer = None; // the overlay window goes with the process, not after it
        app.screens.clear();
        desktop::restore();
        log("quit");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rebuild_only_for_visual_changes() {
        let a = Config::default();
        let mut b = a.clone();
        b.paused = true;
        b.lang = config::Lang::Ar;
        assert!(!needs_rebuild(&a, &b));
        b.quality = config::Quality::High;
        assert!(needs_rebuild(&a, &b));
        let mut c = a.clone();
        c.pet.bubbles = false;
        assert!(!needs_rebuild(&a, &c));
        c.pet.enabled = false;
        assert!(needs_rebuild(&a, &c), "the still copy under the frog is made in rebuild");
        // the layer above the icons is made in rebuild; the tools and the mischief level are read live (nothing to rebuild)
        let mut d = a.clone();
        d.pet.over_icons = false;
        assert!(needs_rebuild(&a, &d), "walking over the icons needs the layer made or dropped");
        d = a.clone();
        d.pet.tools = false; d.pet.mischief = 100;
        assert!(!needs_rebuild(&a, &d));
        assert!(tools_switched_off(&a, &d) && !tools_switched_off(&d, &a) && !tools_switched_off(&a, &a), "only switching the tools off is back to normal");
    }

    #[test]
    fn sound_and_rules_never_restart_a_video() {
        let mut a = Config::default();
        a.screens.insert("A".into(), config::ScreenCfg { file: Some("a.mp4".into()), ..Default::default() });
        let mut b = a.clone();
        b.audio = config::AudioCfg { volume: 80, muted: false, ..Default::default() };
        b.auto_pause.audio = Act::Stop;
        b.screens.get_mut("A").unwrap().muted = true;
        b.screens.get_mut("A").unwrap().volume = Some(10);
        assert!(!needs_rebuild(&a, &b));
        b.screens.get_mut("A").unwrap().fit = config::Fit::Fit;
        assert!(needs_rebuild(&a, &b), "a different fit is a visual change");
        let mut c = a.clone();
        c.screens.get_mut("A").unwrap().file = Some("b.mp4".into());
        assert!(needs_rebuild(&a, &c));
    }

    #[test]
    fn next_wallpaper_walks_the_library_and_wraps() {
        let f: Vec<std::path::PathBuf> = ["a.jpg", "b.mp4", "c.png"].iter().map(Into::into).collect();
        assert_eq!(next_in(&f, None), Some("a.jpg".into()));
        assert_eq!(next_in(&f, Some(std::path::Path::new("a.jpg"))), Some("b.mp4".into()));
        assert_eq!(next_in(&f, Some(std::path::Path::new("C.PNG"))), Some("a.jpg".into()), "wraps; Windows paths ignore case");
        assert_eq!(next_in(&f, Some(std::path::Path::new("gone.jpg"))), Some("a.jpg".into()));
        assert_eq!(next_in(&[], None), None);
        assert_eq!(screen_number(r"\\.\DISPLAY2", 0), 2);
    }
}
