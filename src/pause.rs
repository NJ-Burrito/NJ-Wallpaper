//! Playback rules: what each monitor's wallpaper does (Keep / Mute / Pause / Stop) from the user's Pause,
//! a locked or remote session, battery, battery saver, another app's sound or focus, a maximised or
//! full-screen window on that monitor. `decide` is pure; `Probe` reads the system once per tick.
use crate::config::{Act, Config};
use crate::monitors::Monitor;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SysState {
    pub fullscreen_on: Vec<String>,
    pub covered: Vec<String>,
    /// Monitors whose foreground window is another app (not the desktop, not us).
    pub focused_on: Vec<String>,
    pub on_battery: bool,
    pub saver: bool,
    pub locked: bool,
    pub remote: bool,
    /// Another process is playing sound on the default output.
    pub audio: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason { Manual, Locked, Battery, Saver, Audio, Fullscreen, Covered, Focus }

/// What this monitor's wallpaper does now and why: the strongest applicable rule (the first one on a tie).
pub fn decide(monitor_id: &str, s: &SysState, cfg: &Config) -> (Act, Option<Reason>) {
    let r = cfg.auto_pause;
    let on = |cond: bool, a: Act| if cond { a } else { Act::Keep };
    let here = |v: &[String]| v.iter().any(|m| m == monitor_id);
    [
        (Reason::Manual, on(cfg.paused, Act::Pause)),
        (Reason::Locked, on(s.locked || s.remote, r.locked)),
        (Reason::Battery, on(s.on_battery, r.battery)),
        (Reason::Saver, on(s.saver, r.saver)),
        (Reason::Audio, on(s.audio, r.audio)),
        (Reason::Fullscreen, on(here(&s.fullscreen_on), r.fullscreen)),
        (Reason::Covered, on(here(&s.covered), r.covered)),
        (Reason::Focus, on(here(&s.focused_on), r.focus)),
    ].into_iter().fold((Act::Keep, None), |best, (why, a)| if a > best.0 { (a, Some(why)) } else { best })
}

/// Reads the system. Holds the audio-session manager (re-fetched now and then so a new default
/// output is followed) and a short hold so the gap between two tracks does not flap the rule.
pub struct Probe { mgr: Option<IAudioSessionManager2>, mgr_age: u32, hold_until: Option<Instant>, fake: Vec<String> }

impl Probe {
    pub fn new() -> Probe {
        // dev only: NJW_FAKE=battery,saver,locked,remote,audio forces what a laptop on battery or a locked session would report
        let fake = if crate::install::dev() { std::env::var("NJW_FAKE").unwrap_or_default().split(',').map(str::to_string).collect() } else { vec![] };
        Probe { mgr: None, mgr_age: 0, hold_until: None, fake }
    }

    /// shortcut: "covered" only looks at the foreground window (maximised); a stack of
    /// smaller windows that together cover the screen is not detected. Upgrade if it matters.
    /// `listen`: read other apps' sound (only worth it when the answer can change what anything does).
    pub fn run(&mut self, mons: &[Monitor], locked: bool, cfg: &Config, listen: bool) -> SysState {
        let mut s = SysState { locked, ..Default::default() };
        unsafe {
            let mut ps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut ps).is_ok() { s.on_battery = ps.ACLineStatus == 0; s.saver = ps.SystemStatusFlag == 1; }
            s.remote = GetSystemMetrics(SM_REMOTESESSION) != 0;
            if listen { s.audio = self.audio_elsewhere(&cfg.audio.ignore); }
            let fg = GetForegroundWindow();
            if !(fg.0.is_null() || is_desktop(fg) || is_own(fg)) {
                if let Some(mon) = mons.iter().find(|m| monitor_id(MonitorFromWindow(fg, MONITOR_DEFAULTTONULL)).as_deref() == Some(m.id.as_str())) {
                    let mut wr = RECT::default();
                    let _ = GetWindowRect(fg, &mut wr);
                    let quns = SHQueryUserNotificationState().unwrap_or(QUNS_ACCEPTS_NOTIFICATIONS);
                    let covers = wr.left <= mon.rect.left && wr.top <= mon.rect.top && wr.right >= mon.rect.right && wr.bottom >= mon.rect.bottom;
                    s.focused_on.push(mon.id.clone());
                    if covers || quns == QUNS_RUNNING_D3D_FULL_SCREEN || quns == QUNS_PRESENTATION_MODE || quns == QUNS_BUSY {
                        s.fullscreen_on.push(mon.id.clone());
                    } else if IsZoomed(fg).as_bool() {
                        s.covered.push(mon.id.clone());
                    }
                }
            }
        }
        for f in &self.fake {
            match f.as_str() { "battery" => s.on_battery = true, "saver" => s.saver = true, "locked" => s.locked = true, "remote" => s.remote = true, "audio" => s.audio = true, _ => {} }
        }
        s
    }

    /// An active session of another process, not the system sounds, that is making sound (peak > 0).
    /// Read-only: nothing here changes any app's volume or session.
    fn audio_elsewhere(&mut self, ignore: &[String]) -> bool {
        let now = Instant::now();
        let loud = unsafe { self.loud_session(ignore) }.unwrap_or(false);
        if loud { self.hold_until = Some(now + Duration::from_secs(3)); }
        loud || self.hold_until.is_some_and(|t| now < t)
    }

    unsafe fn loud_session(&mut self, ignore: &[String]) -> windows::core::Result<bool> {
        if self.mgr.is_none() || self.mgr_age >= 30 {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            self.mgr = Some(en.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?);
            self.mgr_age = 0;
        }
        self.mgr_age += 1;
        let list = self.mgr.as_ref().unwrap().GetSessionEnumerator()?;
        let me = GetCurrentProcessId();
        for i in 0..list.GetCount()? {
            let c = list.GetSession(i)?;
            if c.GetState()? != AudioSessionStateActive { continue; }
            let c2: IAudioSessionControl2 = c.cast()?;
            if c2.IsSystemSoundsSession() == S_OK || c2.GetProcessId()? == me { continue; }
            if c.cast::<IAudioMeterInformation>()?.GetPeakValue()? <= 0.001 { continue; }
            // loud: only now look up whose it is (another copy of this program, or a processor that echoes everything, is not "another app")
            let exe = exe_of(c2.GetProcessId()?).unwrap_or_default();
            if !is_ours(&exe) && !ignore.iter().any(|i| exe.contains(&i.to_lowercase())) { return Ok(true); }
        }
        Ok(false)
    }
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

/// Lower-case full path of a process's exe (None when it cannot be opened).
fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

/// Any copy of this program (the wallpaper, its settings window, an installed copy).
fn is_ours(exe: &str) -> bool { exe.ends_with("\\nj-wallpaper.exe") }

/// A window of this program (its tray menu or the settings window): not "another app".
pub(crate) fn is_own(h: HWND) -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    pid == unsafe { GetCurrentProcessId() } || exe_of(pid).is_some_and(|e| is_ours(&e))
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
    fn with(f: impl FnOnce(&mut crate::config::AutoPause)) -> Config { let mut c = Config::default(); f(&mut c.auto_pause); c }
    fn on(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }

    #[test]
    fn our_own_exe_is_never_another_app() {
        assert!(is_ours(r"c:\users\a\appdata\local\nj-wallpaper\nj-wallpaper.exe") && is_ours(r"c:\temp\nj-wallpaper-update\nj-wallpaper.exe"));
        assert!(!is_ours(r"c:\program files\spotify\spotify.exe") && !is_ours(""));
        let ig = crate::config::AudioCfg::default().ignore;
        assert!(ig.iter().any(|i| r"c:\program files\fxsound\fxsound.exe".contains(i.as_str())));
    }

    #[test]
    fn manual_and_locked_pause() {
        let mut c = Config::default();
        assert_eq!(decide("A", &st(), &c), (Act::Keep, None));
        c.paused = true;
        assert_eq!(decide("A", &st(), &c), (Act::Pause, Some(Reason::Manual)));
        assert_eq!(decide("A", &SysState { locked: true, ..st() }, &Config::default()), (Act::Pause, Some(Reason::Locked)));
        assert_eq!(decide("A", &SysState { remote: true, ..st() }, &Config::default()), (Act::Pause, Some(Reason::Locked)));
    }

    /// The whole table: every rule, each action, on the screen it applies to and on the one it does not.
    #[test]
    fn each_rule_does_what_it_is_set_to() {
        let cases: [(&str, SysState, fn(&mut crate::config::AutoPause, Act)); 7] = [
            ("audio", SysState { audio: true, ..st() }, |a, x| a.audio = x),
            ("focus", SysState { focused_on: on(&["A"]), ..st() }, |a, x| a.focus = x),
            ("covered", SysState { covered: on(&["A"]), ..st() }, |a, x| a.covered = x),
            ("fullscreen", SysState { fullscreen_on: on(&["A"]), ..st() }, |a, x| a.fullscreen = x),
            ("battery", SysState { on_battery: true, ..st() }, |a, x| a.battery = x),
            ("saver", SysState { saver: true, ..st() }, |a, x| a.saver = x),
            ("locked", SysState { locked: true, ..st() }, |a, x| a.locked = x),
        ];
        for (name, s, set) in cases {
            for act in [Act::Keep, Act::Mute, Act::Pause, Act::Stop] {
                let c = with(|a| set(a, act));
                assert_eq!(decide("A", &s, &c).0, act, "{name} = {act:?} on A");
            }
            let c = with(|a| set(a, Act::Stop));
            let global = matches!(name, "audio" | "battery" | "saver" | "locked");
            assert_eq!(decide("B", &s, &c).0, if global { Act::Stop } else { Act::Keep }, "{name} on the other screen");
        }
    }

    #[test]
    fn battery_only_when_opted_in() {
        let s = SysState { on_battery: true, ..st() };
        let mut c = Config::default();
        assert_eq!(decide("A", &s, &c).0, Act::Keep);
        c.auto_pause.battery = Act::Pause;
        assert_eq!(decide("A", &s, &c), (Act::Pause, Some(Reason::Battery)));
    }

    #[test]
    fn fullscreen_is_per_monitor() {
        let s = SysState { fullscreen_on: on(&["B"]), ..st() };
        let c = Config::default();
        assert_eq!(decide("A", &s, &c).0, Act::Keep);
        assert_eq!(decide("B", &s, &c), (Act::Pause, Some(Reason::Fullscreen)));
        assert_eq!(decide("B", &s, &with(|a| a.fullscreen = Act::Keep)).0, Act::Keep);
    }

    #[test]
    fn strongest_rule_wins_and_the_first_on_a_tie() {
        let s = SysState { audio: true, locked: true, fullscreen_on: on(&["A"]), ..st() };
        // audio mutes, locked and fullscreen pause: the first Pause in rule order is Locked
        assert_eq!(decide("A", &s, &Config::default()), (Act::Pause, Some(Reason::Locked)));
        let c = with(|a| a.fullscreen = Act::Stop);
        assert_eq!(decide("A", &s, &c), (Act::Stop, Some(Reason::Fullscreen)));
        // sound elsewhere alone only mutes, and a manual Pause beats it
        let only_audio = SysState { audio: true, ..st() };
        assert_eq!(decide("A", &only_audio, &Config::default()), (Act::Mute, Some(Reason::Audio)));
        let mut c = Config::default();
        c.paused = true;
        assert_eq!(decide("A", &only_audio, &c), (Act::Pause, Some(Reason::Manual)));
    }
}
