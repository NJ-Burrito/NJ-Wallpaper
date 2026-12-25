#![windows_subsystem = "windows"]
mod app;
mod config;
mod desktop;
mod gfx;
mod house_font;
mod install;
mod layer;
mod media;
mod monitors;
mod overlay;
mod pause;
mod pet;
mod pet_state;
mod settings;
#[cfg(test)]
mod pet_checks;
#[cfg(test)]
mod pet_cricket_checks;
#[cfg(test)]
mod pet_homes_checks;
#[cfg(test)]
mod pet_penguin_checks;
mod pet_colony_checks;
mod surface;
mod tray;
mod update;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::Media::MediaFoundation::{MFShutdown, MFStartup, MFSTARTUP_FULL, MF_VERSION};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a.eq_ignore_ascii_case(&format!("/{name}")) || a.eq_ignore_ascii_case(&format!("--{name}")))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); // sabotage-ok: skips argv[0] (the exe path), not a test
    let settings = has(&args, "settings");
    if has(&args, "uninstall") {
        install::stop_running();
        app::set_autostart(false);
        std::thread::sleep(std::time::Duration::from_millis(1500));
        desktop::restore();
        app::log("uninstalled (autostart removed; files kept in %LOCALAPPDATA%\\NJ-Wallpaper)");
        return;
    }
    // NJW_DEV: run a build in place (no self-install, which would stop and replace the installed copy)
    if !install::dev() && install::relocate_if_needed(&args) { return; }
    unsafe {
        let name = match (settings, install::dev()) {
            (true, false) => w!("Local\\NJ-Wallpaper-Settings"), (false, false) => w!("Local\\NJ-Wallpaper"),
            (true, true) => w!("Local\\NJ-Wallpaper-Settings-Dev"), (false, true) => w!("Local\\NJ-Wallpaper-Dev"),
        };
        let _mutex = CreateMutexW(None, false, name);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // double-click while running opens the settings window (like NJ-Flush's panel)
            if !settings { app::open_settings(); }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if settings { settings::run(); return; } // WebView2 needs an STA thread, so it initialises COM itself
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() { app::log("Media Foundation unavailable"); }
        if let Err(e) = app::run() { app::log(&format!("fatal: {e}")); }
        let _ = MFShutdown();
    }
}
