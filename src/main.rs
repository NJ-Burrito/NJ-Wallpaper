#![windows_subsystem = "windows"]
mod app;
mod config;
mod desktop;
mod gfx;
mod media;
mod monitors;
mod pause;
mod surface;
mod tray;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::Media::MediaFoundation::{MFShutdown, MFStartup, MFSTARTUP_FULL, MF_VERSION};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

fn main() {
    let settings = std::env::args().any(|a| a == "--settings");
    unsafe {
        let name = if settings { w!("Local\\NJ-Wallpaper-Settings") } else { w!("Local\\NJ-Wallpaper") };
        let _mutex = CreateMutexW(None, false, name);
        if GetLastError() == ERROR_ALREADY_EXISTS { return; } // one instance of each
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if settings {
            app::log("settings window not built yet");
            return;
        }
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() { app::log("Media Foundation unavailable"); }
        if let Err(e) = app::run() { app::log(&format!("fatal: {e}")); }
        let _ = MFShutdown();
    }
}
