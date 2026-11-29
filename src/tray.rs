//! Tray icon: left-click opens Settings; right-click menu = Pause, Quality, Settings, Quit.
use crate::config::{Config, PetKind, Quality};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 1;
pub const ID_PAUSE: usize = 1;
pub const ID_LOW: usize = 2;
pub const ID_BALANCED: usize = 3;
pub const ID_HIGH: usize = 4;
pub const ID_SETTINGS: usize = 5;
pub const ID_QUIT: usize = 6;
pub const ID_PET: usize = 7;
/// ID_KIND + n picks the n-th entry of KINDS.
pub const ID_KIND: usize = 10;
pub const KINDS: [(PetKind, PCWSTR); 5] = [(PetKind::Auto, w!("By season")), (PetKind::Frog, w!("Frog (spring)")),
    (PetKind::Cricket, w!("Cricket (summer)")), (PetKind::Lizard, w!("Lizard (autumn)")), (PetKind::Penguin, w!("Penguin (winter)"))];

static ICO: &[u8] = include_bytes!("../assets/frog.ico");

fn icon(px: i32) -> HICON {
    unsafe {
        let id = LookupIconIdFromDirectoryEx(ICO.as_ptr(), true, px, px, LR_DEFAULTCOLOR);
        if id <= 0 { return LoadIconW(None, IDI_APPLICATION).unwrap_or_default(); }
        let bits = &ICO[id as usize..];
        CreateIconFromResourceEx(bits, true, 0x0003_0000, px, px, LR_DEFAULTCOLOR).unwrap_or_default()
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

fn set_tip(nid: &mut NOTIFYICONDATAW, tip: &str) {
    let w: Vec<u16> = tip.encode_utf16().take(nid.szTip.len() - 1).collect();
    nid.szTip[..w.len()].copy_from_slice(&w);
    nid.szTip[w.len()] = 0;
}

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

/// Shows the menu at the cursor and returns the chosen command id (0 = none).
pub fn menu(hwnd: HWND, cfg: &Config) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        let Ok(q) = CreatePopupMenu() else { return 0 };
        let radio = |_id: usize, on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(q, radio(ID_LOW, cfg.quality == Quality::Low), ID_LOW, w!("Low"));
        let _ = AppendMenuW(q, radio(ID_BALANCED, cfg.quality == Quality::Balanced), ID_BALANCED, w!("Balanced"));
        let _ = AppendMenuW(q, radio(ID_HIGH, cfg.quality == Quality::High), ID_HIGH, w!("High"));
        let _ = AppendMenuW(m, MF_STRING, ID_PAUSE, if cfg.paused { w!("Resume wallpaper") } else { w!("Pause wallpaper") });
        let _ = AppendMenuW(m, MF_POPUP, q.0 as usize, w!("Quality"));
        let Ok(pet) = CreatePopupMenu() else { return 0 };
        let _ = AppendMenuW(pet, radio(ID_PET, cfg.pet.enabled), ID_PET, w!("Show the pet"));
        let _ = AppendMenuW(pet, MF_SEPARATOR, 0, None);
        for (n, (kind, label)) in KINDS.iter().enumerate() { let _ = AppendMenuW(pet, radio(ID_KIND + n, cfg.pet.kind == *kind), ID_KIND + n, *label); }
        let _ = AppendMenuW(m, MF_POPUP, pet.0 as usize, w!("Desktop pet"));
        let _ = AppendMenuW(m, MF_STRING, ID_SETTINGS, w!("Settings…"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING, ID_QUIT, w!("Quit NJ-Wallpaper"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd); // so the menu closes when clicking elsewhere
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(m);
        id.0 as usize
    }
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
    #[test]
    fn icon_directory_parses() {
        let id = unsafe { LookupIconIdFromDirectoryEx(ICO.as_ptr(), true, 32, 32, LR_DEFAULTCOLOR) };
        assert!(id > 0 && (id as usize) < ICO.len());
    }
}
