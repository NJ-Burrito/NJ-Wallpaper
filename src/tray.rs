//! Tray icon: left-click opens Settings; right-click opens the control menu (see `model`).
use crate::config::{Config, PetKind, Quality, Rule};
use crate::settings::tr;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 1;

/// The exe's own icon (resource 1, embedded by build.rs from assets/app.ico) at the exact size: Windows picks
/// the hand-tuned frame. Reading the .ico bytes with LookupIconIdFromDirectoryEx was wrong: that wants a
/// resource directory, not a file, so the tray showed a wrong or default icon.
pub fn icon(px: i32) -> HICON {
    unsafe {
        let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
        match LoadImageW(HINSTANCE(module.0), PCWSTR(1 as _), IMAGE_ICON, px, px, LR_DEFAULTCOLOR) {
            Ok(h) => HICON(h.0),
            Err(_) => LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
        }
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

pub fn tooltip(cfg: &Config, current: Option<&str>) -> String {
    let q = match cfg.quality { Quality::Low => "Low", Quality::Balanced => "Balanced", Quality::High => "High" };
    match (cfg.paused, current) {
        (true, _) => "NJ-Wallpaper — Paused".into(),
        (false, Some(f)) => format!("NJ-Wallpaper — {f} · {q}"),
        (false, None) => format!("NJ-Wallpaper · {q}"),
    }
}

/// Copy `text` into a fixed UTF-16 field of the notify structure, cut to fit and NUL-ended.
fn put(dst: &mut [u16], text: &str) {
    let w: Vec<u16> = text.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

fn set_tip(nid: &mut NOTIFYICONDATAW, tip: &str) { put(&mut nid.szTip, tip); }

pub fn add(hwnd: HWND, tip: &str) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon(unsafe { GetSystemMetrics(SM_CXSMICON) });
    set_tip(&mut nid, tip);
    unsafe { let _ = Shell_NotifyIconW(NIM_ADD, &nid); }
}

pub fn update(hwnd: HWND, tip: &str) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_TIP;
    set_tip(&mut nid, tip);
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &nid); }
}

pub fn remove(hwnd: HWND) {
    unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd)); }
}

/// What a menu entry does. The wallpaper process turns each into a config change or an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd { Pause, Mute, Volume(u8), Next(usize), Pet, Tools, Normal, Toy(u32), Kind(PetKind), Rule(Rule), Quality(Quality), Settings, Update, Quit }

/// The menu as plain data (labels already in the app language), so it can be tested without a window.
#[derive(Debug, Clone, PartialEq)]
pub enum Item { Cmd { cmd: Cmd, label: String, on: bool }, Sub(String, Vec<Item>), Sep }

pub const VOLUMES: [u8; 5] = [10, 25, 50, 75, 100];
const KINDS: [PetKind; 5] = [PetKind::Auto, PetKind::Frog, PetKind::Cricket, PetKind::Lizard, PetKind::Penguin];

fn rule_key(r: Rule) -> &'static str {
    match r { Rule::Audio => "ap_audio", Rule::Focus => "ap_focus", Rule::Covered => "ap_covered", Rule::Fullscreen => "ap_fullscreen",
        Rule::Battery => "ap_battery", Rule::Saver => "ap_saver", Rule::Locked => "ap_locked" }
}

/// `screens` = the number shown for each screen ("Screen 2"), main one first.
pub fn model(cfg: &Config, ar: bool, screens: &[usize]) -> Vec<Item> {
    let item = |cmd, key: &str, on| Item::Cmd { cmd, label: tr(key, ar), on };
    let screen = |n: usize| tr("screen", ar).replace("{n}", &n.to_string());
    let mut m = vec![
        item(Cmd::Pause, if cfg.paused { "tray_resume" } else { "tray_pause" }, false),
        item(Cmd::Mute, "tray_mute", cfg.audio.muted),
        Item::Sub(tr("tray_volume", ar), VOLUMES.iter().map(|&v| Item::Cmd { cmd: Cmd::Volume(v), label: format!("{v}%"), on: cfg.audio.volume == v }).collect()),
    ];
    match screens {
        [] => {}
        [_] => m.push(item(Cmd::Next(0), "tray_next", false)),
        _ => m.push(Item::Sub(tr("tray_next", ar), screens.iter().enumerate().map(|(i, &n)| Item::Cmd { cmd: Cmd::Next(i), label: screen(n), on: false }).collect())),
    }
    let mut pet = vec![item(Cmd::Pet, "pet_on", cfg.pet.enabled), Item::Sep];
    pet.extend(KINDS.iter().map(|&k| item(Cmd::Kind(k), &format!("pet_{k:?}"), cfg.pet.kind == k)));
    pet.extend([Item::Sep, item(Cmd::Tools, "pet_tools", cfg.pet.tools), item(Cmd::Normal, "pet_normal", false)]);
    // toys to play with: each button drops one on the desktop; the last removes them all
    pet.extend([Item::Sep, item(Cmd::Toy(1), "toy_ball", false), item(Cmd::Toy(2), "toy_leaf", false), item(Cmd::Toy(3), "toy_snow", false), item(Cmd::Toy(crate::pet::toybox::CLEAR), "toy_clear", false)]);
    m.push(Item::Sub(tr("pet_title", ar), pet));
    m.push(Item::Sub(tr("tray_rules", ar), Rule::ALL.iter().map(|&r| item(Cmd::Rule(r), rule_key(r), cfg.auto_pause.get(r) != crate::config::Act::Keep)).collect()));
    m.push(Item::Sub(tr("quality", ar), [Quality::Low, Quality::Balanced, Quality::High].iter().map(|&q| item(Cmd::Quality(q), &format!("q_{q:?}"), cfg.quality == q)).collect()));
    m.extend([Item::Sep, item(Cmd::Settings, "tray_settings", false), item(Cmd::Update, "tray_update", false), Item::Sep, item(Cmd::Quit, "footer_quit", false)]);
    m
}

/// Apply a command that only changes the config; false for the ones the app handles itself.
pub fn apply(cfg: &mut Config, cmd: Cmd) -> bool {
    match cmd {
        Cmd::Pause => cfg.paused = !cfg.paused,
        Cmd::Mute => cfg.audio.muted = !cfg.audio.muted,
        // picking a level is asking to hear it
        Cmd::Volume(v) => { cfg.audio.volume = v; cfg.audio.muted = false; }
        Cmd::Pet => cfg.pet.enabled = !cfg.pet.enabled,
        Cmd::Tools => cfg.pet.tools = !cfg.pet.tools,
        // back to normal: the tools go off, which clears every doodle and costume (the wallpaper process does it on seeing the change)
        Cmd::Normal => cfg.pet.tools = false,
        Cmd::Toy(code) => cfg.pet.toy = crate::pet::toybox::press(cfg.pet.toy, code),
        Cmd::Kind(k) => cfg.pet.kind = k,
        Cmd::Rule(r) => cfg.auto_pause.toggle(r),
        Cmd::Quality(q) => cfg.quality = q,
        Cmd::Next(_) | Cmd::Settings | Cmd::Update | Cmd::Quit => return false,
    }
    true
}

unsafe fn build(items: &[Item], cmds: &mut Vec<Cmd>) -> Option<HMENU> {
    let m = CreatePopupMenu().ok()?;
    for it in items {
        let _ = match it {
            Item::Sep => AppendMenuW(m, MF_SEPARATOR, 0, None),
            Item::Cmd { cmd, label, on } => {
                cmds.push(*cmd);
                AppendMenuW(m, if *on { MF_STRING | MF_CHECKED } else { MF_STRING }, cmds.len(), &HSTRING::from(label.as_str()))
            }
            Item::Sub(label, kids) => match build(kids, cmds) { Some(s) => AppendMenuW(m, MF_POPUP, s.0 as usize, &HSTRING::from(label.as_str())), None => Ok(()) },
        };
    }
    Some(m)
}

/// Shows the menu at the cursor and returns the chosen command.
pub fn menu(hwnd: HWND, items: &[Item], rtl: bool) -> Option<Cmd> {
    unsafe {
        let mut cmds = Vec::new();
        let m = build(items, &mut cmds)?;
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd); // so the menu closes when clicking elsewhere
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | if rtl { TPM_LAYOUTRTL } else { TPM_LEFTALIGN };
        let id = TrackPopupMenu(m, flags, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(m);
        (id.0 as usize).checked_sub(1).and_then(|i| cmds.get(i).copied())
    }
}

/// A balloon over the tray icon (update news).
pub fn balloon(hwnd: HWND, title: &str, text: &str) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    put(&mut nid.szInfoTitle, title);
    put(&mut nid.szInfo, text);
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &nid); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tooltip_text() {
        let mut c = Config::default();
        assert_eq!(tooltip(&c, Some("Rain.mp4")), "NJ-Wallpaper — Rain.mp4 · Balanced");
        c.paused = true;
        assert_eq!(tooltip(&c, Some("Rain.mp4")), "NJ-Wallpaper — Paused");
    }
    fn cmds(items: &[Item]) -> Vec<(Cmd, bool)> {
        items.iter().flat_map(|i| match i {
            Item::Cmd { cmd, on, .. } => vec![(*cmd, *on)],
            Item::Sub(_, k) => cmds(k),
            Item::Sep => vec![],
        }).collect()
    }
    fn label(items: &[Item], c: Cmd) -> String {
        items.iter().find_map(|i| match i {
            Item::Cmd { cmd, label, .. } if *cmd == c => Some(label.clone()),
            Item::Sub(_, k) => Some(label(k, c)).filter(|l| !l.is_empty()),
            _ => None,
        }).unwrap_or_default()
    }

    #[test]
    fn menu_model_has_every_control_and_reflects_state() {
        let mut c = Config::default();
        let m = model(&c, false, &[1]);
        let all = cmds(&m);
        for want in [Cmd::Pause, Cmd::Mute, Cmd::Volume(50), Cmd::Next(0), Cmd::Pet, Cmd::Tools, Cmd::Normal, Cmd::Toy(1), Cmd::Toy(3), Cmd::Toy(15), Cmd::Kind(PetKind::Penguin), Cmd::Rule(Rule::Audio),
                     Cmd::Rule(Rule::Locked), Cmd::Quality(Quality::High), Cmd::Settings, Cmd::Update, Cmd::Quit] {
            assert!(all.iter().any(|(x, _)| *x == want), "{want:?} missing");
        }
        let on = |c: Cmd| all.iter().find(|(x, _)| *x == c).unwrap().1;
        assert!(on(Cmd::Mute) && on(Cmd::Volume(50)) && !on(Cmd::Volume(25)), "muted on first run, 50 %");
        assert!(on(Cmd::Rule(Rule::Audio)) && on(Cmd::Rule(Rule::Fullscreen)) && !on(Cmd::Rule(Rule::Battery)));
        assert!(on(Cmd::Pet) && on(Cmd::Kind(PetKind::Auto)) && on(Cmd::Quality(Quality::Balanced)));
        assert_eq!(label(&m, Cmd::Pause), "Pause all");
        c.paused = true; c.audio.muted = false;
        let m = model(&c, false, &[1]);
        assert_eq!(label(&m, Cmd::Pause), "Resume all");
        assert!(!cmds(&m).iter().find(|(x, _)| *x == Cmd::Mute).unwrap().1);
    }

    /// The toy buttons are commands: each press bumps a counter the wallpaper process sees, whatever the button, and the config
    /// otherwise stays as it was.
    #[test]
    fn the_toy_buttons_are_new_presses_each_time() {
        use crate::pet::toybox::{command, Cmd as ToyCmd, CLEAR};
        let mut c = Config::default();
        let before = c.clone();
        let mut last = c.pet.toy;
        for code in [1, 1, 2, 3, CLEAR] {
            assert!(apply(&mut c, Cmd::Toy(code)));
            assert!(command(last, c.pet.toy).is_some(), "button {code} is a new press");
            last = c.pet.toy;
        }
        assert_eq!(command(0, c.pet.toy), Some(ToyCmd::Clear));
        c.pet.toy = before.pet.toy;
        assert_eq!(c, before, "nothing else in the config changed");
        assert_eq!(label(&model(&c, false, &[1]), Cmd::Toy(1)), "Ball");
    }

    #[test]
    fn next_wallpaper_is_per_screen_only_with_several_screens() {
        let c = Config::default();
        assert!(!model(&c, false, &[1]).iter().any(|i| matches!(i, Item::Sub(l, _) if l == "Next wallpaper")));
        let m = model(&c, false, &[1, 2]);
        assert_eq!(label(&m, Cmd::Next(1)), "Screen 2");
        assert!(cmds(&model(&c, false, &[])).iter().all(|(x, _)| !matches!(x, Cmd::Next(_))));
    }

    #[test]
    fn menu_is_arabic_when_asked() {
        let c = Config::default();
        let (en, ar) = (model(&c, false, &[1]), model(&c, true, &[1]));
        assert_eq!(cmds(&en), cmds(&ar));
        assert_eq!(label(&ar, Cmd::Pause), "إيقاف الكل مؤقتًا");
        assert_ne!(label(&ar, Cmd::Quit), label(&en, Cmd::Quit));
    }

    #[test]
    fn every_menu_label_exists_in_both_languages() {
        fn labels(items: &[Item], out: &mut Vec<String>) {
            for i in items { match i { Item::Cmd { label, .. } => out.push(label.clone()), Item::Sub(l, k) => { out.push(l.clone()); labels(k, out); } Item::Sep => {} } }
        }
        for ar in [false, true] {
            let mut all = vec![];
            labels(&model(&Config::default(), ar, &[1, 2]), &mut all);
            assert!(all.len() > 30 && all.iter().all(|l| !l.trim().is_empty() && !l.contains("{n}")), "ar={ar}: {all:?}");
        }
    }

    #[test]
    fn commands_change_the_config() {
        let mut c = Config::default();
        assert!(apply(&mut c, Cmd::Volume(75)));
        assert_eq!((c.audio.volume, c.audio.muted), (75, false), "a volume preset unmutes");
        assert!(apply(&mut c, Cmd::Mute) && c.audio.muted);
        assert!(apply(&mut c, Cmd::Pause) && c.paused);
        assert!(apply(&mut c, Cmd::Rule(Rule::Battery)) && c.auto_pause.battery == crate::config::Act::Pause);
        assert!(apply(&mut c, Cmd::Rule(Rule::Battery)) && c.auto_pause.battery == crate::config::Act::Keep);
        assert!(apply(&mut c, Cmd::Kind(PetKind::Lizard)) && c.pet.kind == PetKind::Lizard);
        assert!(apply(&mut c, Cmd::Pet) && !c.pet.enabled);
        assert!(c.pet.tools && apply(&mut c, Cmd::Tools) && !c.pet.tools && apply(&mut c, Cmd::Tools) && c.pet.tools);
        assert!(apply(&mut c, Cmd::Normal) && !c.pet.tools, "back to normal switches the tools off");
        assert!(apply(&mut c, Cmd::Normal) && !c.pet.tools, "and stays off when pressed again");
        let before = c.clone();
        assert!(!apply(&mut c, Cmd::Quit) && !apply(&mut c, Cmd::Update) && !apply(&mut c, Cmd::Next(0)) && !apply(&mut c, Cmd::Settings));
        assert_eq!(c, before);
    }

    #[test]
    fn the_embedded_icon_loads_at_tray_sizes() {
        for px in [16, 20, 24, 32] {
            let module = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap() };
            assert!(unsafe { LoadImageW(HINSTANCE(module.0), PCWSTR(1 as _), IMAGE_ICON, px, px, LR_DEFAULTCOLOR) }.is_ok(), "{px} px");
        }
    }
}
