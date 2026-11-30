//! Real monitors, in virtual-screen pixels, keyed by device name (stable across replug).
use crate::config::{Config, ScreenCfg};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor { pub id: String, pub rect: RECT, pub primary: bool }

pub fn list() -> Vec<Monitor> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let out = &mut *(l.0 as *mut Vec<Monitor>);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
            out.push(Monitor {
                id: String::from_utf16_lossy(&mi.szDevice[..n]),
                rect: mi.monitorInfo.rcMonitor,
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        TRUE
    }
    let mut v: Vec<Monitor> = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}

/// Top-left of the virtual screen (can be negative when a screen sits left of the primary).
pub fn virtual_origin() -> POINT {
    unsafe { POINT { x: GetSystemMetrics(SM_XVIRTUALSCREEN), y: GetSystemMetrics(SM_YVIRTUALSCREEN) } }
}

/// Size of the virtual screen (all monitors together).
pub fn virtual_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) }
}

/// The desktop WorkerW's client area starts at the virtual-screen origin.
pub fn to_parent(r: RECT, origin: POINT) -> RECT {
    RECT { left: r.left - origin.x, top: r.top - origin.y, right: r.right - origin.x, bottom: r.bottom - origin.y }
}

/// Pair each present monitor with its saved choice; unplugged screens keep theirs in `cfg`.
pub fn assign(mons: &[Monitor], cfg: &Config) -> Vec<(Monitor, ScreenCfg)> {
    mons.iter().map(|m| (m.clone(), cfg.screens.get(&m.id).cloned().unwrap_or_default())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn to_parent_offsets_negative_origin() {
        let r = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(to_parent(r, POINT { x: -1920, y: 0 }), RECT { left: 0, top: 0, right: 1920, bottom: 1080 });
    }
    #[test]
    fn assign_remembers_unplugged() {
        let mut cfg = Config::default();
        cfg.screens.insert("A".into(), ScreenCfg { file: Some("a.mp4".into()), ..Default::default() });
        cfg.screens.insert("B".into(), ScreenCfg { file: Some("b.jpg".into()), ..Default::default() });
        let before = cfg.clone();
        let mons = [Monitor { id: "A".into(), rect: RECT::default(), primary: true }];
        let got = assign(&mons, &cfg);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1.file.as_deref(), Some(std::path::Path::new("a.mp4")));
        assert_eq!(cfg, before);
    }
}
