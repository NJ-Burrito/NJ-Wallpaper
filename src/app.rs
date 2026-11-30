//! The wallpaper process: one surface per monitor, frame pacing, auto-pause, config watch, tray.
use crate::config::{self, Config};
use crate::media::{self, Content};
use crate::monitors::{self, Monitor};
use crate::pet::host::{Host, View};
use crate::surface::Surface;
use crate::{desktop, gfx::Gfx, pause, tray};
use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct Events { display: bool, locked: Option<bool>, tray_left: bool, tray_right: bool, taskbar: bool }

thread_local! { static EV: RefCell<Events> = RefCell::new(Events::default()); }
static mut TASKBAR_CREATED: u32 = 0;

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
            _ => {}
        },
        // explorer restarted: tray icon and desktop parent must be re-made
        _ if m == unsafe { TASKBAR_CREATED } && m != 0 => set(|e| e.taskbar = true),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

struct Screen { mon: Monitor, surface: Surface, content: Option<Content>, file: Option<String>, fit: media::fit::FitOpts, paused: bool, reason: Option<pause::Reason>,
    /// The still under the frog (primary screen, frog on, not a video).
    cache: Option<ID3D11Texture2D> }

fn view(s: &Screen, scale: f32) -> View {
    let dpi = unsafe { GetDpiForWindow(s.surface.hwnd) }.max(96) as f32 / 96.0;
    View { mon: s.mon.rect, scale, size: s.surface.size, k: dpi * scale }
}

struct App {
    gfx: Gfx,
    hwnd: HWND,
    parent: HWND,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    screens: Vec<Screen>,
    locked: bool,
    pet: Option<Host>,
    next_pet: Instant,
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

/// Changes that need surfaces rebuilt (anything except pause, auto-pause, language, autostart).
fn needs_rebuild(a: &Config, b: &Config) -> bool {
    a.quality != b.quality || a.screens != b.screens || a.pet.enabled != b.pet.enabled
}

impl App {
    fn rebuild(&mut self) {
        self.screens.clear();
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
            let cache = if self.cfg.pet.enabled && mon.primary && !video {
                surface.snapshot(&self.gfx).map_err(|e| log(&format!("frog: no still copy: {e}"))).ok()
            } else { None };
            if !video { let _ = surface.present(0); }
            let file = sc.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
            self.screens.push(Screen { mon, surface, content, file, fit, paused: false, reason: None, cache });
        }
        // the frog lives in App, so its state survives a rebuild
        if !self.cfg.pet.enabled { self.pet = None; }
        else if self.pet.is_none() {
            if let Some(i) = self.pet_screen() {
                match Host::new(&self.gfx, self.screens[i].surface.size) { Ok(h) => self.pet = Some(h), Err(e) => log(&format!("frog: {e}")) }
            }
        }
        log(&format!("rebuilt: {} screen(s), quality {:?}, warp={}", self.screens.len(), self.cfg.quality, self.gfx.is_warp()));
    }

    fn tip(&self) -> String {
        let primary = self.screens.iter().find(|s| s.mon.primary).or(self.screens.first());
        tray::tooltip(&self.cfg, primary.and_then(|s| s.file.as_deref()))
    }

    fn apply_config(&mut self, new: Config) {
        let rebuild = needs_rebuild(&self.cfg, &new);
        if new.start_with_windows != self.cfg.start_with_windows { set_autostart(new.start_with_windows); }
        self.cfg = new;
        self.ar = self.cfg.lang.is_arabic();
        if rebuild { self.rebuild(); }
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
        let st = pause::probe(&mons, self.locked);
        for s in &mut self.screens {
            s.reason = pause::reason(&s.mon.id, &st, &self.cfg);
            let p = s.reason.is_some();
            if p != s.paused {
                s.paused = p;
                if let Some(Content::Video(v)) = &mut s.content { v.set_paused(p); }
                if let (true, Some(host)) = (s.mon.primary, &mut self.pet) {
                    host.set_awake(!p);
                    // a still stays on screen while paused: leave the frog curled up asleep on it
                    if let (true, Some(c)) = (p, &s.cache) {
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

    fn draw_frame(&mut self) {
        let scale = self.cfg.quality.scale();
        for s in &mut self.screens {
            if s.paused { continue; }
            if let Some(Content::Video(v)) = &mut s.content {
                if v.tick(&self.gfx, &s.surface, &s.fit) {
                    if let (true, Some(host), Ok(bb)) = (s.mon.primary, &self.pet, s.surface.backbuffer()) { host.draw(&bb, &view(s, scale), self.ar); }
                    let _ = s.surface.present(0);
                }
            }
        }
    }

    fn pet_screen(&self) -> Option<usize> { self.screens.iter().position(|s| s.mon.primary) }

    fn pet_active(&self) -> bool {
        self.pet.is_some() && self.pet_screen().is_some_and(|i| !self.screens[i].paused)
    }

    /// Step the frog; on a still, repaint the still and the frog (a video draws it on its own frames).
    fn pet_tick(&mut self) -> Duration {
        let (Some(i), Some(host)) = (self.pet_screen(), &mut self.pet) else { return Duration::from_secs(1) };
        let s = &self.screens[i];
        let v = view(s, self.cfg.quality.scale());
        let calm = host.step(&v, &self.cfg.pet, self.ar, pause::desktop_in_front());
        if let Some(c) = &s.cache {
            if s.surface.restore(&self.gfx, c).is_ok() {
                if let Ok(bb) = s.surface.backbuffer() { host.draw(&bb, &v, self.ar); }
                let _ = s.surface.present(0);
            }
        }
        let video = matches!(s.content, Some(Content::Video(_)));
        let fps = if calm && !video { 10 } else { self.cfg.quality.fps() };
        Duration::from_micros(1_000_000 / fps as u64)
    }

    fn on_tray_menu(&mut self) {
        let mut c = self.cfg.clone();
        match tray::menu(self.hwnd, &self.cfg) {
            tray::ID_PAUSE => c.paused = !c.paused,
            tray::ID_LOW => c.quality = config::Quality::Low,
            tray::ID_BALANCED => c.quality = config::Quality::Balanced,
            tray::ID_HIGH => c.quality = config::Quality::High,
            tray::ID_PET => c.pet.enabled = !c.pet.enabled,
            id if (tray::ID_KIND..tray::ID_KIND + tray::KINDS.len()).contains(&id) => c.pet.kind = tray::KINDS[id - tray::ID_KIND].0,
            tray::ID_SETTINGS => { open_settings(); return; }
            tray::ID_QUIT => { unsafe { PostQuitMessage(0) }; return; }
            _ => return,
        }
        self.save_and_apply(c);
    }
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
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: w!("NJWallpaperHost"), ..Default::default() };
        RegisterClassW(&wc);
        // hidden top-level window (message-only windows miss WM_DISPLAYCHANGE broadcasts)
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, w!("NJWallpaperHost"), w!("NJ-Wallpaper"), WS_POPUP, 0, 0, 0, 0, None, None, hinst, None)?;
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);

        let cfg = config::load_or_keep(None);
        if !cfg.library.exists() { let _ = std::fs::create_dir_all(&cfg.library); }
        let mut app = App { gfx: Gfx::new()?, hwnd, parent: HWND::default(), cfg_mtime: mtime(), ar: cfg.lang.is_arabic(), cfg, screens: vec![], locked: false, pet: None, next_pet: Instant::now() };
        app.rebuild();
        app.probe_pause();
        tray::add(hwnd, &app.tip());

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
                if desktop::needs_reattach(app.parent) { log("desktop parent gone: re-attaching"); app.rebuild(); }
            }
            if app.animating() && now >= next_frame {
                app.draw_frame();
                let step = Duration::from_micros(1_000_000 / app.cfg.quality.fps() as u64);
                next_frame += step;
                if next_frame < now { next_frame = now + step; }
            }
            if app.pet_active() && now >= app.next_pet {
                let step = app.pet_tick();
                app.next_pet = now + step;
            }
        }
        tray::remove(hwnd);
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
    }
}
