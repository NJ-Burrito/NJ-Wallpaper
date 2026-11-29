//! The wallpaper process: one surface per monitor, frame pacing, auto-pause, config watch, tray.
use crate::config::{self, Config};
use crate::media::{self, Content};
use crate::monitors::{self, Monitor};
use crate::surface::Surface;
use crate::{desktop, gfx::Gfx, hud, pause, tray};
use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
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

struct Screen { mon: Monitor, surface: Surface, content: Option<Content>, file: Option<String>, fit: config::Fit, paused: bool, reason: Option<pause::Reason> }

struct App {
    gfx: Gfx,
    hwnd: HWND,
    parent: HWND,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    screens: Vec<Screen>,
    locked: bool,
    hud: Option<hud::Hud>,
    fullscreen_primary: bool,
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
    a.quality != b.quality || a.screens != b.screens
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
            let content = sc.file.as_ref().and_then(|f| match media::open(&self.gfx, &surface, f, sc.fit) {
                Ok(c) => Some(c),
                Err(e) => { log(&format!("can't play {}: {e}", f.display())); None }
            });
            if content.is_none() { let _ = surface.clear(&self.gfx).and_then(|_| surface.present(0)); }
            let file = sc.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
            self.screens.push(Screen { mon, surface, content, file, fit: sc.fit, paused: false, reason: None });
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
        self.fullscreen_primary = self.screens.iter().any(|s| s.mon.primary && st.fullscreen_on.contains(&s.mon.id));
        for s in &mut self.screens {
            s.reason = pause::reason(&s.mon.id, &st, &self.cfg);
            let p = s.reason.is_some();
            if p != s.paused {
                s.paused = p;
                if let Some(Content::Video(v)) = &mut s.content { v.set_paused(p); }
            }
        }
    }

    fn animating(&self) -> bool {
        self.screens.iter().any(|s| !s.paused && matches!(s.content, Some(Content::Video(_))))
    }

    fn draw_frame(&mut self) {
        for s in &mut self.screens {
            if s.paused { continue; }
            if let Some(Content::Video(v)) = &mut s.content {
                if v.tick(&self.gfx, &s.surface, s.fit) { let _ = s.surface.present(0); }
            }
        }
    }

    fn hud_state(&self) -> hud::HudState {
        let ar = self.cfg.lang.is_arabic();
        let primary = self.screens.iter().find(|s| s.mon.primary).or(self.screens.first());
        let q = match (self.cfg.quality, ar) {
            (config::Quality::Low, false) => "Low", (config::Quality::Balanced, false) => "Balanced", (config::Quality::High, false) => "High",
            (config::Quality::Low, true) => "منخفضة", (config::Quality::Balanced, true) => "متوازنة", (config::Quality::High, true) => "عالية",
        };
        let name = primary.and_then(|s| s.file.clone()).unwrap_or_else(|| "NJ-Wallpaper".into());
        let status = match primary {
            None => if ar { "لا توجد شاشة".into() } else { "No screen found".into() },
            Some(s) if s.content.is_none() => if ar { "لا توجد خلفية · اخترها من الإعدادات".into() } else { "No wallpaper · pick one in Settings".into() },
            Some(s) if matches!(s.content, Some(Content::Still)) => if ar { "صورة ثابتة".into() } else { "Still image".into() },
            Some(s) => match (s.reason, ar) {
                (None, false) => format!("Playing · {q} · {} fps", self.cfg.quality.fps()),
                (None, true) => format!("قيد التشغيل · {q} · {} إطاراً/ث", self.cfg.quality.fps()),
                (Some(r), _) => pause_text(r, ar).into(),
            },
        };
        hud::HudState { name, status, paused: primary.map(|s| s.reason.is_some()).unwrap_or(false), manual_paused: self.cfg.paused, arabic: ar }
    }

    /// Next file in the library (by name) on the primary screen.
    fn next_wallpaper(&mut self) {
        let Some(primary) = self.screens.iter().find(|s| s.mon.primary).or(self.screens.first()) else { return };
        let id = primary.mon.id.clone();
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&self.cfg.library).into_iter().flatten().flatten()
            .map(|e| e.path()).filter(|p| media::kind(p).is_some()).collect();
        files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        if files.is_empty() { open_settings(); return; }
        let cur = self.cfg.screens.get(&id).and_then(|s| s.file.clone());
        let i = cur.and_then(|c| files.iter().position(|f| *f == c)).map(|i| (i + 1) % files.len()).unwrap_or(0);
        let mut c = self.cfg.clone();
        c.screens.entry(id).or_default().file = Some(files[i].clone());
        self.save_and_apply(c);
    }

    fn on_tray_menu(&mut self) {
        let mut c = self.cfg.clone();
        match tray::menu(self.hwnd, &self.cfg) {
            tray::ID_PAUSE => c.paused = !c.paused,
            tray::ID_LOW => c.quality = config::Quality::Low,
            tray::ID_BALANCED => c.quality = config::Quality::Balanced,
            tray::ID_HIGH => c.quality = config::Quality::High,
            tray::ID_SETTINGS => { open_settings(); return; }
            tray::ID_QUIT => { unsafe { PostQuitMessage(0) }; return; }
            _ => return,
        }
        self.save_and_apply(c);
    }
}

fn pause_text(r: pause::Reason, ar: bool) -> &'static str {
    use pause::Reason::*;
    match (r, ar) {
        (Manual, false) => "Paused",
        (Manual, true) => "متوقفة مؤقتاً",
        (Locked, false) => "Paused · screen locked",
        (Locked, true) => "متوقفة · الشاشة مقفلة",
        (Battery, false) => "Paused · on battery",
        (Battery, true) => "متوقفة · على البطارية",
        (Fullscreen | Covered, false) => "Paused · desktop covered",
        (Fullscreen | Covered, true) => "متوقفة · سطح المكتب مغطّى",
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
        let mut app = App { gfx: Gfx::new()?, hwnd, parent: HWND::default(), cfg_mtime: mtime(), cfg, screens: vec![], locked: false,
            hud: hud::Hud::new().map_err(|e| log(&format!("hud: {e}"))).ok(), fullscreen_primary: false };
        app.rebuild();
        app.probe_pause();
        tray::add(hwnd, &app.tip());

        let (mut next_frame, mut next_cfg, mut next_probe, mut next_attach) = (Instant::now(), Instant::now(), Instant::now(), Instant::now());
        'main: loop {
            let now = Instant::now();
            let wake = if app.animating() { next_frame.min(next_cfg) } else { next_cfg };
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
            let acts = app.hud.as_ref().map(|h| h.take_actions()).unwrap_or_default();
            for a in acts {
                match a {
                    hud::Action::TogglePause => { let mut c = app.cfg.clone(); c.paused = !c.paused; app.save_and_apply(c); }
                    hud::Action::Next => app.next_wallpaper(),
                    hud::Action::Settings => open_settings(),
                }
            }
            let (hs, show) = (app.hud_state(), app.cfg.show_widget && !app.fullscreen_primary);
            if let Some(h) = app.hud.as_mut() { h.update(&hs, show); }
            if app.animating() && now >= next_frame {
                app.draw_frame();
                let step = Duration::from_micros(1_000_000 / app.cfg.quality.fps() as u64);
                next_frame += step;
                if next_frame < now { next_frame = now + step; }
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
    }
}
