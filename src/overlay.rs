//! The pets' layer: a click-through, per-pixel-alpha popup that sits above the desktop icons and under every
//! app window. It is owned by the window that holds the icons (Progman, or the WorkerW that holds SHELLDLL_DefView), so Windows
//! keeps it above them, and Show desktop / Win+D leave it where it is. Pixels come from the pet painter through a CPU bitmap and
//! `UpdateLayeredWindowIndirect` with a dirty rect: nothing is sent while nothing changes.
//! It only creates and updates this one window; it never touches another window's content, an icon or the registry.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("NJWallpaperOverlay");

/// What a top-level window is to the stacking rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role { Overlay, Desktop, App, Other }

/// `order` = the top-level windows from the front to the back. The overlay belongs above the desktop and below every app window.
pub fn placement_ok(order: &[Role]) -> bool {
    let (Some(o), Some(d)) = (order.iter().position(|&r| r == Role::Overlay), order.iter().position(|&r| r == Role::Desktop)) else { return false };
    o < d && order.iter().enumerate().all(|(i, &r)| r != Role::App || i < o)
}

/// Where to put the overlay: just under the lowest app window (index into `order`), or None when there is no app window
/// (then it stays just above the desktop, which its owner keeps true).
pub fn insert_after(order: &[Role]) -> Option<usize> { order.iter().rposition(|&r| r == Role::App) }

/// The window that holds the icons: Progman when SHELLDLL_DefView is its child, else the WorkerW that holds it (older shells).
pub fn icon_host(progman: Option<isize>, progman_has_view: bool, worker_with_view: Option<isize>) -> Option<isize> {
    if progman_has_view { progman } else { worker_with_view.or(progman) }
}

pub struct Overlay {
    pub hwnd: HWND,
    pub owner: HWND,
    /// The monitor it covers, in virtual-screen pixels.
    pub rect: RECT,
    mem: HDC,
    dib: HBITMAP,
    bits: *mut u8,
    pub size: (i32, i32),
    shown: bool,
    capture: bool,
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // a click the layer took (only while the cursor is on a pet) would otherwise leave the focus where it was; the desktop is
        // what a click on the pet used to activate, and the pets' mouse rules wait for that
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            unsafe { if let Ok(owner) = GetWindow(h, GW_OWNER) { let _ = SetForegroundWindow(owner); } }
            LRESULT(0)
        }
        // a right-click on a toy deletes it: the click is ours, and no desktop menu may follow it
        WM_CONTEXTMENU => LRESULT(0),
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

fn register() -> Result<()> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let mut res = Ok(());
    ONCE.call_once(|| unsafe {
        let hinst = match GetModuleHandleW(None) { Ok(h) => h, Err(e) => { res = Err(e); return; } };
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        if RegisterClassW(&wc) == 0 { res = Err(Error::from_win32()); }
    });
    res
}

fn role_of(h: HWND, me: HWND, desktop: HWND) -> Role {
    if h == me { return Role::Overlay; }
    if h == desktop { return Role::Desktop; }
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return Role::Other; }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 { return Role::Other; }
        if GetWindow(h, GW_OWNER).map(|o| !o.0.is_null()).unwrap_or(false) { return Role::Other; }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        let mut r = RECT::default();
        if cloaked != 0 || GetWindowRect(h, &mut r).is_err() || r.right <= r.left || r.bottom <= r.top { return Role::Other; }
        // the taskbar and the shell's own helpers are not apps
        let mut buf = [0u16; 64];
        let n = GetClassNameW(h, &mut buf) as usize;
        match String::from_utf16_lossy(&buf[..n]).as_str() {
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "NotifyIconOverflowWindow" => Role::Other,
            _ => Role::App,
        }
    }
}

/// Every top-level window, front to back, as (window, role).
pub fn stack(me: HWND, desktop: HWND) -> Vec<(HWND, Role)> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); TRUE }
    let mut all: Vec<HWND> = Vec::new();
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut all as *mut _ as isize)); }
    all.into_iter().map(|h| (h, role_of(h, me, desktop))).collect()
}

impl Overlay {
    /// A hidden-until-first-update popup covering `rect`, owned by `owner` (the icon host).
    pub fn new(owner: HWND, rect: RECT) -> Result<Overlay> {
        register()?;
        let size = (rect.right - rect.left, rect.bottom - rect.top);
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, CLASS, w!("NJ-Wallpaper pets"), WS_POPUP,
                rect.left, rect.top, size.0, size.1, owner, None, GetModuleHandleW(None)?, None)?;
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.0, biHeight: -size.1, biPlanes: 1,
                biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mem = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let dib = match CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(d) => d, Err(e) => { let _ = DeleteDC(mem); let _ = DestroyWindow(hwnd); return Err(e); }
            };
            SelectObject(mem, dib);
            Ok(Overlay { hwnd, owner, rect, mem, dib, bits: bits as *mut u8, size, shown: false, capture: false })
        }
    }

    pub fn stride(&self) -> usize { self.size.0 as usize * 4 }

    /// Put the stacking right: just above the desktop and under every app window. Cheap when it already is.
    pub fn restack(&self) {
        let st = stack(self.hwnd, self.owner);
        let order: Vec<Role> = st.iter().map(|s| s.1).collect();
        if self.shown && placement_ok(&order) { return; }
        let after = insert_after(&order).map(|i| st[i].0).unwrap_or(HWND_TOP);
        unsafe { let _ = SetWindowPos(self.hwnd, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }

    #[cfg(test)]
    pub fn placed_ok(&self) -> bool { placement_ok(&stack(self.hwnd, self.owner).iter().map(|s| s.1).collect::<Vec<_>>()) }

    /// Copy BGRA premultiplied pixels (`src_stride` bytes per row, the first row is `dirty`'s top row) into the bitmap; nothing is shown until `commit`.
    pub fn write(&mut self, dirty: RECT, src: &[u8], src_stride: usize) {
        let dirty = RECT { left: dirty.left.max(0), top: dirty.top.max(0), right: dirty.right.min(self.size.0), bottom: dirty.bottom.min(self.size.1) };
        if dirty.right <= dirty.left || dirty.bottom <= dirty.top { return; }
        let row = (dirty.right - dirty.left) as usize * 4;
        for (n, y) in (dirty.top..dirty.bottom).enumerate() {
            let Some(s) = src.get(n * src_stride..n * src_stride + row) else { return };
            unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), self.bits.add(y as usize * self.stride() + dirty.left as usize * 4), row); }
        }
    }

    /// How many pixels in `r` have any paint (alpha over 40) in the bitmap now (what the window shows, since the bitmap is what is sent).
    #[cfg(test)]
    pub fn painted(&self, r: RECT) -> usize {
        let (x0, x1, y0, y1) = (r.left.max(0), r.right.min(self.size.0), r.top.max(0), r.bottom.min(self.size.1));
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| unsafe { *self.bits.add(y as usize * self.stride() + x as usize * 4 + 3) } > 40).count()
    }

    /// Send the part of the bitmap in `dirty` to the screen.
    pub fn commit(&mut self, dirty: RECT) { self.push(dirty); }

    /// `write` then `commit` in one call.
    #[cfg(test)]
    pub fn update(&mut self, dirty: RECT, src: &[u8], src_stride: usize) { self.write(dirty, src, src_stride); self.commit(dirty); }

    /// Fill a rect with one premultiplied colour (a flat test fill).
    #[cfg(test)]
    pub fn fill(&mut self, r: RECT, bgra: [u8; 4]) {
        let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
        let row: Vec<u8> = (0..w).flat_map(|_| bgra).collect();
        let all: Vec<u8> = (0..h).flat_map(|_| row.clone()).collect();
        self.update(r, &all, w * 4);
    }

    /// Send the whole bitmap (the same as the first update, without the show).
    #[cfg(test)]
    pub fn push_full(&mut self) {
        unsafe {
            let (pos, size, src) = (POINT { x: self.rect.left, y: self.rect.top }, SIZE { cx: self.size.0, cy: self.size.1 }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, HDC::default(), Some(&pos), Some(&size), self.mem, Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    fn push(&mut self, dirty: RECT) {
        unsafe {
            let first = !self.shown;
            // (the position and size are given every time: a dirty-rect update without them is ignored by the window manager, measured)
            let pos = POINT { x: self.rect.left, y: self.rect.top };
            let size = SIZE { cx: self.size.0, cy: self.size.1 };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, hdcDst: HDC::default(),
                pptDst: &pos, psize: &size, hdcSrc: self.mem, pptSrc: &src, crKey: COLORREF(0),
                pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: if first { std::ptr::null() } else { &dirty } };
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
            if first {
                self.shown = true;
                self.restack();
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.restack();
            }
        }
    }

    /// While the cursor is on a pet the layer takes the click itself (so the desktop under the pet does not get it);
    /// everywhere else it is transparent to the mouse. Only the pet's own painted pixels can catch a click: empty pixels never do.
    pub fn set_capture(&mut self, on: bool) {
        if on == self.capture { return; }
        self.capture = on;
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let ex = if on { ex & !WS_EX_TRANSPARENT.0 } else { ex | WS_EX_TRANSPARENT.0 };
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, ex as i32);
        }
    }

}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.mem);
            let _ = DeleteObject(self.dib);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::Overlay;
    use Role::{App, Desktop, Other, Overlay as Ov};

    #[test]
    fn the_overlay_sits_above_the_desktop_and_under_every_app() {
        assert!(placement_ok(&[App, Other, Ov, Desktop, Other]), "an app on top, the pets over the desktop");
        assert!(placement_ok(&[App, App, Ov, Desktop]));
        assert!(placement_ok(&[Other, Ov, Desktop]), "no app window at all (Show desktop)");
        assert!(!placement_ok(&[Ov, App, Desktop]), "over an app: wrong");
        assert!(!placement_ok(&[App, Desktop, Ov]), "under the icons: wrong");
        assert!(!placement_ok(&[App, Desktop]), "no overlay window at all");
    }

    #[test]
    fn the_fix_goes_just_under_the_lowest_app() {
        assert_eq!(insert_after(&[App, Other, App, Other, Desktop]), Some(2));
        assert_eq!(insert_after(&[Other, Ov, Desktop]), None);
        // applying it makes any order with an overlay and a desktop right
        let mut o = vec![Ov, App, Other, App, Desktop];
        let i = insert_after(&o).unwrap();
        let ov = o.remove(0);
        o.insert(i, ov); // after the removal the lowest app is at i - 1, so inserting at i lands right behind it
        assert!(placement_ok(&o), "{o:?}");
    }

    #[test]
    fn the_icon_host_is_progman_or_the_workerw_that_holds_the_view() {
        assert_eq!(icon_host(Some(5), true, Some(9)), Some(5), "24H2+: the view is a child of Progman");
        assert_eq!(icon_host(Some(5), false, Some(9)), Some(9), "older shells: the WorkerW that holds it");
        assert_eq!(icon_host(Some(5), false, None), Some(5));
        assert_eq!(icon_host(None, false, None), None);
    }

    /// Live spike (`cargo test live_overlay -- --ignored --nocapture`): the layer over the real desktop, under a plain window of our own.
    #[test]
    #[ignore]
    fn live_overlay() {
        let owner = crate::desktop::icons_owner().expect("icon host");
        let mon = crate::monitors::list().into_iter().find(|m| m.primary).expect("primary monitor");
        let mut ov = Overlay::new(owner, mon.rect).expect("overlay");
        ov.fill(RECT { left: 300, top: 300, right: 700, bottom: 600 }, [128, 0, 128, 128]); // translucent magenta, premultiplied
        let pump = |ms: u64| { let t = std::time::Instant::now(); while t.elapsed().as_millis() < ms as u128 { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = DispatchMessageW(&m); } } std::thread::sleep(std::time::Duration::from_millis(10)); } };
        pump(300);
        let name = |h: HWND| { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) };
        let show = |label: &str, ov: &Overlay| {
            let st = stack(ov.hwnd, ov.owner);
            let top: Vec<String> = st.iter().take_while(|s| s.1 != Role::Desktop).filter(|s| matches!(s.1, Role::App | Role::Overlay)).map(|s| format!("{:?}:{}", s.1, name(s.0))).collect();
            println!("{label}: apps and overlay above the desktop, front to back: {}  ok={}", top.join(" > "), ov.placed_ok());
        };
        // a dirty update after the first one must show in a window-only capture too (PrintWindow)
        let grab = |ov: &Overlay, x: i32, y: i32| -> [u8; 4] {
            use windows::Win32::Graphics::Gdi::*;
            let (w, h) = ov.size;
            unsafe {
                let mem = CreateCompatibleDC(None);
                let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
                let mut bits = std::ptr::null_mut();
                let dib = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
                let old = SelectObject(mem, dib);
                let _ = windows::Win32::Storage::Xps::PrintWindow(ov.hwnd, mem, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
                let a = *((bits as *const u8).add((y as usize * w as usize + x as usize) * 4) as *const [u8; 4]);
                SelectObject(mem, old); let _ = DeleteObject(dib); let _ = DeleteDC(mem);
                a
            }
        };
        println!("capture BGRA: first fill {:?}, empty spot {:?}", grab(&ov, 500, 450), grab(&ov, 1000, 450));
        ov.fill(RECT { left: 900, top: 300, right: 1100, bottom: 600 }, [0, 128, 0, 128]); // a dirty update
        pump(300);
        println!("capture BGRA: after a dirty update, the new rect {:?}", grab(&ov, 1000, 450));
        ov.push_full();
        pump(300);
        println!("capture BGRA: after a FULL update, the new rect {:?}", grab(&ov, 1000, 450));
        show("overlay only", &ov);
        assert!(ov.placed_ok(), "above the desktop with no app");
        let at = |x: i32, y: i32| unsafe { WindowFromPoint(POINT { x, y }) };
        println!("click-through: window at (500,450) is {} (overlay is {})", name(at(500, 450)), name(ov.hwnd));
        assert_ne!(at(500, 450), ov.hwnd, "the layer is transparent to the mouse");
        // Click-through, measured: the layer is put on top of everything for a moment (so no app hides the answer), the point under a
        // painted pixel must still belong to what is below it; with capture on, a painted pixel is the layer's and an empty pixel is not.
        let below = at(500, 450);
        unsafe { let _ = SetWindowPos(ov.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        pump(200);
        println!("on top of everything: the point under a painted pixel is {} (below it: {})", name(at(500, 450)), name(below));
        assert_ne!(at(500, 450), ov.hwnd, "painted pixels still let the click through");
        assert_eq!(at(500, 450), below, "the click reaches what is under the layer");
        ov.set_capture(true);
        pump(200);
        let (on_paint, on_empty) = (at(500, 450), at(1500, 1100));
        println!("capture on: painted pixel -> {}, empty pixel -> {}", name(on_paint), name(on_empty));
        assert_eq!(on_paint, ov.hwnd, "a painted pixel takes the click while capturing");
        assert_ne!(on_empty, ov.hwnd, "an empty pixel never takes a click");
        ov.set_capture(false);
        pump(200);
        assert_ne!(at(500, 450), ov.hwnd, "back to click-through");
        unsafe { let _ = SetWindowPos(ov.hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        ov.restack();
        pump(200);
        assert!(ov.placed_ok(), "back under the apps");
        // a click the layer takes activates the desktop (its message handler): the layer must still be under the apps afterwards
        let before = unsafe { GetForegroundWindow() };
        unsafe { SendMessageW(ov.hwnd, WM_LBUTTONDOWN, WPARAM(1), LPARAM(0)); }
        pump(400);
        println!("after a click on the layer: foreground is {}, placement ok = {}", name(unsafe { GetForegroundWindow() }), ov.placed_ok());
        assert!(ov.placed_ok(), "activating the desktop must not lift the layer over the apps");
        if !before.0.is_null() { unsafe { let _ = SetForegroundWindow(before); } } // the focus goes back where it was
        assert!(crate::pause::is_own(ov.hwnd), "the playback rules never count our own overlay as another app");
        // a plain top-level window of our own stands in for an app: it must cover the overlay
        let app = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("NJ-Wallpaper test window"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 400, 300, 700, 400, None, None, None, None) }.expect("test window");
        pump(500);
        show("with an app window", &ov);
        assert!(ov.placed_ok(), "a normal window covers the overlay");
        ov.restack();
        show("after restack", &ov);
        assert!(ov.placed_ok());
        unsafe { let _ = DestroyWindow(app); }
        pump(300);
        let hw = ov.hwnd;
        drop(ov);
        assert!(!unsafe { IsWindow(hw) }.as_bool(), "the overlay window is gone");
        assert!(unsafe { FindWindowW(CLASS, None) }.is_err(), "no overlay window of ours remains");
    }
}
