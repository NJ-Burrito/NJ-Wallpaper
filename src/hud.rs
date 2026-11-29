//! HUD widget above the taskbar clock (NJ-Flush style): frog, wallpaper name, status, ⏸ ⏭ ⚙.
//! A per-pixel-alpha layered window drawn with Direct2D + DirectWrite (Arabic shaped by Windows).
use std::cell::RefCell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action { TogglePause, Next, Settings }

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HudState { pub name: String, pub status: String, pub paused: bool, pub manual_paused: bool, pub arabic: bool }

// logical size at 96 dpi
const W: f32 = 340.0;
const H: f32 = 64.0;
const BTN: f32 = 28.0;
const MOUSELEAVE: u32 = 0x02A3; // WM_MOUSELEAVE

#[derive(Default)]
struct Ui { hover: bool, hot: Option<usize>, actions: Vec<Action>, arabic: bool, dirty: bool }
thread_local! { static UI: RefCell<Ui> = RefCell::new(Ui::default()); }

/// Button centres (logical px), left to right as drawn: in Arabic the row is mirrored.
fn buttons(arabic: bool) -> [(f32, f32); 3] {
    let y = H / 2.0;
    let xs = [W - 12.0 - BTN * 2.5 - 16.0, W - 12.0 - BTN * 1.5 - 8.0, W - 12.0 - BTN * 0.5];
    xs.map(|x| (if arabic { W - x } else { x }, y))
}

/// Which button (0 pause, 1 next, 2 settings) is under a logical point.
pub fn hit(x: f32, y: f32, arabic: bool) -> Option<usize> {
    buttons(arabic).iter().position(|&(cx, cy)| (x - cx).abs() <= BTN / 2.0 && (y - cy).abs() <= BTN / 2.0)
}

fn scale(hwnd: HWND) -> f32 { unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 } }

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let logical = || {
        let s = scale(h);
        ((l.0 & 0xFFFF) as i16 as f32 / s, ((l.0 >> 16) & 0xFFFF) as i16 as f32 / s)
    };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => UI.with(|u| {
            let mut u = u.borrow_mut();
            let (x, y) = logical();
            let hot = hit(x, y, u.arabic);
            if !u.hover {
                u.hover = true;
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                unsafe { let _ = TrackMouseEvent(&mut t); }
                u.dirty = true;
            }
            if hot != u.hot { u.hot = hot; u.dirty = true; }
        }),
        MOUSELEAVE => UI.with(|u| { let mut u = u.borrow_mut(); u.hover = false; u.hot = None; u.dirty = true; }),
        WM_LBUTTONUP => UI.with(|u| {
            let mut u = u.borrow_mut();
            let (x, y) = logical();
            match hit(x, y, u.arabic) {
                Some(0) => u.actions.push(Action::TogglePause),
                Some(1) => u.actions.push(Action::Next),
                Some(2) => u.actions.push(Action::Settings),
                _ => {}
            }
        }),
        WM_LBUTTONDBLCLK => UI.with(|u| u.borrow_mut().actions.push(Action::Settings)),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

pub struct Hud {
    hwnd: HWND,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    state: HudState,
    shown: bool,
}

impl Hud {
    pub fn new() -> Result<Hud> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_HAND)?, lpszClassName: w!("NJWallpaperHud"), ..Default::default() };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                w!("NJWallpaperHud"), w!("NJ-Wallpaper widget"), WS_POPUP, 0, 0, 1, 1, None, None, hinst, None)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Hud { hwnd, d2d, dw, state: HudState::default(), shown: false })
        }
    }

    pub fn take_actions(&self) -> Vec<Action> { UI.with(|u| std::mem::take(&mut u.borrow_mut().actions)) }

    /// Show/hide and redraw when the state or hover changed.
    pub fn update(&mut self, st: &HudState, visible: bool) {
        let dirty = UI.with(|u| { let mut u = u.borrow_mut(); u.arabic = st.arabic; std::mem::take(&mut u.dirty) });
        if !visible {
            if self.shown { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } self.shown = false; }
            return;
        }
        if dirty || *st != self.state || !self.shown {
            self.state = st.clone();
            if let Err(e) = self.render() { crate::app::log(&format!("hud render: {e}")); }
            if !self.shown { unsafe { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); } self.shown = true; }
        }
    }

    fn render(&self) -> Result<()> {
        let s = scale(self.hwnd);
        let (pw, ph) = ((W * s).round() as i32, (H * s).round() as i32);
        let pos = place(pw, ph);
        let (hover, hot) = UI.with(|u| { let u = u.borrow(); (u.hover, u.hot) });
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(screen);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: pw, biHeight: -ph,
                biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(mem, bmp);

            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0 * s, dpiY: 96.0 * s, ..Default::default() };
            let rt = self.d2d.CreateDCRenderTarget(&props)?;
            rt.BindDC(mem, &RECT { left: 0, top: 0, right: pw, bottom: ph })?;
            rt.BeginDraw();
            rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
            self.draw(&rt.cast::<ID2D1RenderTarget>()?, hover, hot)?;
            rt.EndDraw(None, None)?;

            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0,
                SourceConstantAlpha: if hover { 255 } else { 102 }, AlphaFormat: AC_SRC_ALPHA as u8 };
            let r = UpdateLayeredWindow(self.hwnd, screen, Some(&pos), Some(&SIZE { cx: pw, cy: ph }), mem,
                Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            r
        }
    }

    unsafe fn draw(&self, rt: &ID2D1RenderTarget, hover: bool, hot: Option<usize>) -> Result<()> {
        let st = &self.state;
        let br = |c: D2D1_COLOR_F| rt.CreateSolidColorBrush(&c, None);
        // card (NJ family navy, thin lighter border)
        let card = D2D1_ROUNDED_RECT { rect: rectf(0.5, 0.5, W - 0.5, H - 0.5), radiusX: 12.0, radiusY: 12.0 };
        rt.FillRoundedRectangle(&card, &br(rgba(0x15, 0x17, 0x3a, 0.96))?);
        rt.DrawRoundedRectangle(&card, &br(rgba(0x3a, 0x3f, 0x7a, 1.0))?, 1.0, None);

        // frog badge (same drawing as the icon, vector)
        let fx = if st.arabic { W - 32.0 } else { 32.0 };
        frog(rt, fx, H / 2.0 + 2.0, 0.9, st.paused)?;

        // text block
        // text runs from the frog to 8 px before the first button
        let gap = W - (buttons(false)[0].0 - BTN / 2.0) + 8.0;
        let (tl, tr) = if st.arabic { (gap, W - 58.0) } else { (58.0, W - gap) };
        let name = text_format(&self.dw, 15.0, DWRITE_FONT_WEIGHT_BOLD, st.arabic)?;
        let small = text_format(&self.dw, 12.0, DWRITE_FONT_WEIGHT_NORMAL, st.arabic)?;
        let w16 = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        rt.DrawText(&w16(&st.name), &name, &rectf(tl, 10.0, tr, 32.0), &br(rgba(0xff, 0xff, 0xff, 1.0))?,
            D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        let sc = if st.paused { rgba(0xf5, 0xb5, 0x4a, 1.0) } else { rgba(0x9b, 0xa3, 0xd6, 1.0) };
        rt.DrawText(&w16(&st.status), &small, &rectf(tl, 34.0, tr, 54.0), &br(sc)?,
            D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);

        // buttons: ⏸/▶, ⏭, ⚙ drawn as geometry (no icon font)
        let fg = br(rgba(0xe8, 0xea, 0xff, if hover { 1.0 } else { 0.85 }))?;
        let accent = br(rgba(0x6e, 0xbe, 0x5a, 1.0))?;
        for (i, &(cx, cy)) in buttons(st.arabic).iter().enumerate() {
            let pill = D2D1_ROUNDED_RECT { rect: rectf(cx - BTN / 2.0, cy - BTN / 2.0, cx + BTN / 2.0, cy + BTN / 2.0), radiusX: 8.0, radiusY: 8.0 };
            let on = hot == Some(i);
            rt.FillRoundedRectangle(&pill, &br(if on { rgba(0x6e, 0xbe, 0x5a, 0.25) } else { rgba(0x24, 0x27, 0x58, 1.0) })?);
            let ink: &ID2D1SolidColorBrush = if on { &accent } else { &fg };
            match i {
                0 if st.manual_paused => tri(&self.d2d, rt, ink, cx - 4.0, cy - 6.0, cx + 6.0, cy, cx - 4.0, cy + 6.0)?,
                0 => { rt.FillRectangle(&rectf(cx - 5.0, cy - 6.0, cx - 2.0, cy + 6.0), ink); rt.FillRectangle(&rectf(cx + 2.0, cy - 6.0, cx + 5.0, cy + 6.0), ink); }
                1 => {
                    let d = if st.arabic { -1.0 } else { 1.0 }; // "next" points the reading way
                    tri(&self.d2d, rt, ink, cx - 5.0 * d, cy - 6.0, cx + 3.0 * d, cy, cx - 5.0 * d, cy + 6.0)?;
                    let bx = cx + 4.0 * d;
                    rt.FillRectangle(&rectf(bx.min(bx + 2.5 * d), cy - 6.0, bx.max(bx + 2.5 * d), cy + 6.0), ink);
                }
                _ => {
                    rt.DrawEllipse(&ellipse(cx, cy, 4.5), ink, 2.0, None);
                    for k in 0..8 {
                        let a = k as f32 * std::f32::consts::FRAC_PI_4;
                        rt.DrawLine(pt(cx + a.cos() * 6.0, cy + a.sin() * 6.0), pt(cx + a.cos() * 8.5, cy + a.sin() * 8.5), ink, 2.2, None);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn hwnd(&self) -> HWND { self.hwnd }
}

impl Drop for Hud {
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } }
}

/// Bottom-right of the primary work area, above the clock; stacked above NJ-Flush's widget if it is there.
fn place(pw: i32, ph: i32) -> POINT {
    let mut wa = RECT::default();
    unsafe { let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    let mut bottom = wa.bottom - 12;
    if let Some(r) = nj_flush_widget(&wa) { bottom = bottom.min(r.top - 8); }
    POINT { x: wa.right - pw - 12, y: bottom - ph }
}

fn nj_flush_widget(wa: &RECT) -> Option<RECT> {
    struct S { wa: RECT, found: Option<RECT> }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let s = &mut *(l.0 as *mut S);
        if !IsWindowVisible(h).as_bool() { return TRUE; }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        let corner = r.right > s.wa.right - 400 && r.bottom > s.wa.bottom - 300 && w < 500 && hh < 250 && w > 0;
        if corner && process_name(h).eq_ignore_ascii_case("NJ-Flush.exe") { s.found = Some(r); return FALSE; }
        TRUE
    }
    let mut s = S { wa: *wa, found: None };
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut s as *mut _ as isize)); }
    s.found
}

fn process_name(h: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if !ok { return String::new(); }
        let full = String::from_utf16_lossy(&buf[..n as usize]);
        full.rsplit('\\').next().unwrap_or("").to_string()
    }
}

fn text_format(dw: &IDWriteFactory, size: f32, weight: DWRITE_FONT_WEIGHT, arabic: bool) -> Result<IDWriteTextFormat> {
    unsafe {
        let f = dw.CreateTextFormat(w!("Thmanyah Sans"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
            size, if arabic { w!("ar-jo") } else { w!("en-us") })?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let sign = dw.CreateEllipsisTrimmingSign(&f)?;
        f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign)?;
        if arabic { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
        Ok(f)
    }
}

unsafe fn frog(rt: &ID2D1RenderTarget, cx: f32, cy: f32, k: f32, sleepy: bool) -> Result<()> {
    let green = rt.CreateSolidColorBrush(&rgba(0x6e, 0xbe, 0x5a, 1.0), None)?;
    let dark = rt.CreateSolidColorBrush(&rgba(0x28, 0x5f, 0x2d, 1.0), None)?;
    let white = rt.CreateSolidColorBrush(&rgba(0xff, 0xff, 0xff, 1.0), None)?;
    let pupil = rt.CreateSolidColorBrush(&rgba(0x19, 0x1e, 0x19, 1.0), None)?;
    let cheek = rt.CreateSolidColorBrush(&rgba(0xf5, 0x96, 0x96, 1.0), None)?;
    let s = |v: f32| v * k;
    for ex in [-8.0, 8.0] {
        rt.FillEllipse(&ellipse(cx + s(ex), cy - s(9.0), s(6.5)), &green);
        rt.DrawEllipse(&ellipse(cx + s(ex), cy - s(9.0), s(6.5)), &dark, 1.2, None);
    }
    let head = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: s(15.0), radiusY: s(11.0) };
    rt.FillEllipse(&head, &green);
    rt.DrawEllipse(&head, &dark, 1.4, None);
    for ex in [-8.0, 8.0] {
        if sleepy { // closed eyes while paused
            rt.DrawLine(pt(cx + s(ex) - s(3.5), cy - s(9.0)), pt(cx + s(ex) + s(3.5), cy - s(9.0)), &dark, 1.6, None);
        } else {
            rt.FillEllipse(&ellipse(cx + s(ex), cy - s(9.0), s(4.8)), &white);
            rt.FillEllipse(&ellipse(cx + s(ex), cy - s(8.5), s(2.4)), &pupil);
        }
    }
    for ex in [-10.0, 10.0] { rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cx + s(ex), cy + s(3.0)), radiusX: s(2.6), radiusY: s(1.6) }, &cheek); }
    rt.DrawLine(pt(cx - s(5.0), cy + s(4.0)), pt(cx, cy + s(6.5)), &dark, 1.6, None);
    rt.DrawLine(pt(cx, cy + s(6.5)), pt(cx + s(5.0), cy + s(4.0)), &dark, 1.6, None);
    Ok(())
}

unsafe fn tri(f: &ID2D1Factory, rt: &ID2D1RenderTarget, b: &ID2D1SolidColorBrush, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) -> Result<()> {
    let g = f.CreatePathGeometry()?;
    let sink = g.Open()?;
    sink.BeginFigure(pt(x1, y1), D2D1_FIGURE_BEGIN_FILLED);
    sink.AddLine(pt(x2, y2));
    sink.AddLine(pt(x3, y3));
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    rt.FillGeometry(&g, b, None);
    Ok(())
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a } }
fn rectf(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn ellipse(x: f32, y: f32, r: f32) -> D2D1_ELLIPSE { D2D1_ELLIPSE { point: pt(x, y), radiusX: r, radiusY: r } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_hit_and_mirror() {
        let [p, n, g] = buttons(false);
        assert_eq!(hit(p.0, p.1, false), Some(0));
        assert_eq!(hit(n.0, n.1, false), Some(1));
        assert_eq!(hit(g.0, g.1, false), Some(2));
        assert_eq!(hit(30.0, 32.0, false), None); // the frog is not a button
        let [pa, _, ga] = buttons(true);
        assert!((pa.0 - (W - p.0)).abs() < 0.01 && (ga.0 - (W - g.0)).abs() < 0.01);
        assert!(ga.0 < pa.0, "settings sits leftmost in Arabic");
    }
}
