//! When to stop animating: the user's Pause, a locked session, battery (opt-in),
//! a full-screen app or a maximised window on that monitor.
use crate::config::Config;
use crate::monitors::Monitor;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SysState {
    pub fullscreen_on: Vec<String>,
    pub covered: Vec<String>,
    pub on_battery: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason { Manual, Locked, Battery, Fullscreen, Covered }

/// Why this monitor's wallpaper should not animate (first reason that applies), or None.
pub fn reason(monitor_id: &str, s: &SysState, cfg: &Config) -> Option<Reason> {
    let ap = cfg.auto_pause;
    if cfg.paused { Some(Reason::Manual) }
    else if s.locked { Some(Reason::Locked) }
    else if ap.battery && s.on_battery { Some(Reason::Battery) }
    else if ap.fullscreen && s.fullscreen_on.iter().any(|m| m == monitor_id) { Some(Reason::Fullscreen) }
    else if ap.covered && s.covered.iter().any(|m| m == monitor_id) { Some(Reason::Covered) }
    else { None }
}

#[cfg(test)]
pub fn should_pause(monitor_id: &str, s: &SysState, cfg: &Config) -> bool { reason(monitor_id, s, cfg).is_some() }

/// shortcut: "covered" only looks at the foreground window (maximised); a stack of
/// smaller windows that together cover the screen is not detected. Upgrade if it matters.
pub fn probe(mons: &[Monitor], locked: bool) -> SysState {
    let mut s = SysState { locked, ..Default::default() };
    unsafe {
        let mut ps = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut ps).is_ok() { s.on_battery = ps.ACLineStatus == 0; }
        let fg = GetForegroundWindow();
        if fg.0.is_null() || is_desktop(fg) { return s; }
        let hm = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        let Some(mon) = mons.iter().find(|m| monitor_id(hm).as_deref() == Some(m.id.as_str())) else { return s };
        let mut wr = RECT::default();
        let _ = GetWindowRect(fg, &mut wr);
        let quns = SHQueryUserNotificationState().unwrap_or(QUNS_ACCEPTS_NOTIFICATIONS);
        let covers = wr.left <= mon.rect.left && wr.top <= mon.rect.top && wr.right >= mon.rect.right && wr.bottom >= mon.rect.bottom;
        if covers || quns == QUNS_RUNNING_D3D_FULL_SCREEN || quns == QUNS_PRESENTATION_MODE {
            s.fullscreen_on.push(mon.id.clone());
        } else if IsZoomed(fg).as_bool() {
            s.covered.push(mon.id.clone());
        }
    }
    s
}

/// The desktop itself (not the taskbar) is the foreground window.
pub fn desktop_in_front() -> bool {
    let h = unsafe { GetForegroundWindow() };
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    matches!(String::from_utf16_lossy(&buf[..n]).as_str(), "Progman" | "WorkerW")
}

fn is_desktop(h: HWND) -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    matches!(String::from_utf16_lossy(&buf[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
}

fn monitor_id(h: HMONITOR) -> Option<String> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() }.then(|| {
        let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
        String::from_utf16_lossy(&mi.szDevice[..n])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn st() -> SysState { SysState::default() }
    #[test]
    fn manual_and_locked_pause() {
        let mut c = Config::default();
        assert!(!should_pause("A", &st(), &c));
        c.paused = true;
        assert!(should_pause("A", &st(), &c));
        assert!(should_pause("A", &SysState { locked: true, ..st() }, &Config::default()));
    }
    #[test]
    fn battery_only_when_opted_in() {
        let s = SysState { on_battery: true, ..st() };
        let mut c = Config::default();
        assert!(!should_pause("A", &s, &c));
        c.auto_pause.battery = true;
        assert!(should_pause("A", &s, &c));
    }
    #[test]
    fn fullscreen_is_per_monitor() {
        let s = SysState { fullscreen_on: vec!["B".into()], ..st() };
        let c = Config::default();
        assert!(!should_pause("A", &s, &c));
        assert!(should_pause("B", &s, &c));
        let mut off = c.clone();
        off.auto_pause.fullscreen = false;
        assert!(!should_pause("B", &s, &off));
    }
    #[test]
    fn manual_reason_wins() {
        let mut c = Config::default();
        c.paused = true;
        let s = SysState { locked: true, fullscreen_on: vec!["A".into()], ..st() };
        assert_eq!(reason("A", &s, &c), Some(Reason::Manual));
        assert_eq!(reason("A", &SysState { covered: vec!["A".into()], ..st() }, &Config::default()), Some(Reason::Covered));
    }
}
