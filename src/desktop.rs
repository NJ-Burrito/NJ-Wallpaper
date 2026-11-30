//! Finds the window behind the desktop icons, and gives the normal wallpaper back on exit.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Window our per-monitor surfaces are parented to.
/// 24H2+/26H2: `0x052C` makes a WorkerW *inside* Progman (spike 2026-11-29).
/// Older builds: a top-level WorkerW right after the one hosting SHELLDLL_DefView.
pub fn wallpaper_parent() -> Result<HWND> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None)?;
        let mut r = 0usize;
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, Some(&mut r));
        if let Ok(w) = FindWindowExW(progman, None, w!("WorkerW"), None) {
            return Ok(w);
        }
        let mut found = HWND::default();
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            if FindWindowExW(h, None, w!("SHELLDLL_DefView"), None).is_ok() {
                if let Ok(w) = FindWindowExW(None, h, w!("WorkerW"), None) {
                    *(l.0 as *mut HWND) = w;
                }
            }
            TRUE
        }
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
        if found.0.is_null() { Err(Error::new(E_FAIL, "no desktop WorkerW found")) } else { Ok(found) }
    }
}

/// The top-level window that holds the desktop icons (SHELLDLL_DefView): Progman on 24H2+, else a WorkerW. The pets' overlay is owned by it.
pub fn icons_owner() -> Result<HWND> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok();
        let has_view = progman.is_some_and(|p| FindWindowExW(p, None, w!("SHELLDLL_DefView"), None).is_ok());
        let mut found = HWND::default();
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            if FindWindowExW(h, None, w!("SHELLDLL_DefView"), None).is_ok() { *(l.0 as *mut HWND) = h; }
            TRUE
        }
        if !has_view { let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize)); }
        let w = crate::overlay::icon_host(progman.map(|p| p.0 as isize), has_view, (!found.0.is_null()).then_some(found.0 as isize));
        w.map(|h| HWND(h as *mut _)).ok_or_else(|| Error::new(E_FAIL, "no window holds the desktop icons"))
    }
}

/// True when explorer restarted and our parent is gone.
pub fn needs_reattach(parent: HWND) -> bool {
    unsafe { !IsWindow(parent).as_bool() }
}

/// Re-apply the current Windows wallpaper so the desktop repaints without us.
pub fn restore() {
    unsafe {
        let mut buf = [0u16; 520];
        let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(buf.as_mut_ptr() as _), SPIF_SENDCHANGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn null_parent_needs_reattach() {
        assert!(needs_reattach(HWND(std::ptr::null_mut())));
    }
}
