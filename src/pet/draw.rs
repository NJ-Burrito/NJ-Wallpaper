//! Draws the frog (vector, same character as the app icon) and its speech bubble into a
//! backbuffer with Direct2D on the wallpaper's own D3D11 device.
use super::brain::Pose;
use crate::gfx::Gfx;
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};

struct Ink { green: ID2D1SolidColorBrush, belly: ID2D1SolidColorBrush, dark: ID2D1SolidColorBrush, white: ID2D1SolidColorBrush,
    pupil: ID2D1SolidColorBrush, cheek: ID2D1SolidColorBrush, tongue: ID2D1SolidColorBrush, shadow: ID2D1SolidColorBrush,
    cap: ID2D1SolidColorBrush, paper: ID2D1SolidColorBrush, navy: ID2D1SolidColorBrush, soil: ID2D1SolidColorBrush, zz: ID2D1SolidColorBrush }

pub struct Painter { factory: ID2D1Factory1, dc: ID2D1DeviceContext, dw: IDWriteFactory, ink: Ink }

const FONT: PCWSTR = w!("Thmanyah Sans");

impl Painter {
    pub fn new(gfx: &Gfx) -> Result<Painter> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = factory.CreateDevice(&gfx.device.cast::<IDXGIDevice>()?)?;
            let dc = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let b = |r, g, bl, a| dc.CreateSolidColorBrush(&rgba(r, g, bl, a), None);
            let ink = Ink { green: b(0x6e, 0xbe, 0x5a, 1.0)?, belly: b(0xb4, 0xe0, 0x96, 1.0)?, dark: b(0x28, 0x5f, 0x2d, 1.0)?,
                white: b(0xff, 0xff, 0xff, 1.0)?, pupil: b(0x19, 0x1e, 0x19, 1.0)?, cheek: b(0xf5, 0x96, 0x96, 1.0)?,
                tongue: b(0xf0, 0x6e, 0x8c, 1.0)?, shadow: b(0, 0, 0, 0.28)?, cap: b(0x5a, 0x6f, 0xd6, 1.0)?,
                paper: b(0xff, 0xff, 0xff, 0.94)?, navy: b(0x15, 0x17, 0x3a, 1.0)?, soil: b(0x8a, 0x6a, 0x48, 1.0)?, zz: b(0xe8, 0xea, 0xff, 0.9)? };
            let p = Painter { factory, dc, dw, ink };
            if !p.font_found() { crate::app::log("Thmanyah Sans not installed: bubbles fall back to a system font"); }
            Ok(p)
        }
    }

    fn font_found(&self) -> bool {
        unsafe {
            let mut fc = None;
            if self.dw.GetSystemFontCollection(&mut fc, false).is_err() { return false; }
            let (mut i, mut ok) = (0u32, BOOL(0));
            fc.is_some_and(|c| c.FindFamilyName(FONT, &mut i, &mut ok).is_ok() && ok.as_bool())
        }
    }

    /// Draw `pose` into `target` (a backbuffer already holding the wallpaper frame).
    /// `k` = pixels per logical unit; `size` = target size in pixels.
    pub fn draw(&self, target: &ID3D11Texture2D, pose: &Pose, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let bmp = self.dc.CreateBitmapFromDxgiSurface(&target.cast::<IDXGISurface>()?, Some(&props))?;
            self.dc.SetTarget(&bmp);
            self.dc.BeginDraw();
            let r = self.paint(pose, k, size, ar);
            let end = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None); // let the swapchain release its buffers on rebuild
            r.and(end)
        }
    }

    unsafe fn paint(&self, p: &Pose, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        let dc = &self.dc;
        let i = &self.ink;
        dc.SetTransform(&Matrix3x2::identity());
        // shadow stays on the ground while the frog hops
        dc.FillEllipse(&el(p.x, p.y, 17.0 * k, 4.0 * k), &i.shadow);
        if let Some((fx, fy)) = p.fly { self.fly(fx, fy, k); }

        // frog in logical units, origin at its feet
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: p.x, M32: p.y - p.lift };
        dc.SetTransform(&m);
        let line = 1.4;
        for x in [-13.0, 13.0] { dc.FillEllipse(&el(x, -2.0, 7.5, 3.5), &i.green); dc.DrawEllipse(&el(x, -2.0, 7.5, 3.5), &i.dark, line, None); }
        dc.FillEllipse(&el(0.0, -16.0, 18.0, 15.0), &i.green);
        dc.DrawEllipse(&el(0.0, -16.0, 18.0, 15.0), &i.dark, line, None);
        dc.FillEllipse(&el(0.0, -13.0, 11.0, 9.0), &i.belly);
        // head and eye bumps (the icon's face)
        for x in [-9.0, 9.0] { dc.FillEllipse(&el(x, -44.0, 7.0, 7.0), &i.green); dc.DrawEllipse(&el(x, -44.0, 7.0, 7.0), &i.dark, line, None); }
        dc.FillEllipse(&el(0.0, -34.0, 17.0, 12.0), &i.green);
        dc.DrawEllipse(&el(0.0, -34.0, 17.0, 12.0), &i.dark, line, None);
        for x in [-9.0, 9.0] {
            match p.look {
                Some((lx, ly)) => {
                    dc.FillEllipse(&el(x, -44.0, 5.2, 5.2), &i.white);
                    dc.FillEllipse(&el(x + lx * 2.2, -44.0 + ly * 2.2, 2.6, 2.6), &i.pupil);
                }
                None => dc.DrawLine(pt(x - 3.8, -44.0), pt(x + 3.8, -44.0), &i.dark, 1.8, None),
            }
        }
        for x in [-11.0, 11.0] { dc.FillEllipse(&el(x, -31.0, 2.8, 1.7), &i.cheek); }
        if p.tongue.is_some() {
            dc.FillEllipse(&el(0.0, -28.5, 4.0, 2.6), &i.dark);
        } else {
            dc.DrawLine(pt(-5.0, -29.5), pt(0.0, -27.0), &i.dark, 1.6, None);
            dc.DrawLine(pt(0.0, -27.0), pt(5.0, -29.5), &i.dark, 1.6, None);
        }
        if p.cap {
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(pt(-13.0, -45.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(pt(13.0, -48.0));
            s.AddLine(pt(19.0, -64.0));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            dc.FillGeometry(&g, &i.cap, None);
            dc.FillEllipse(&el(19.0, -64.0, 3.2, 3.2), &i.white);
        }
        if p.dig { for (x, y) in [(-22.0, -8.0), (-26.0, -16.0), (23.0, -10.0), (27.0, -19.0)] { dc.FillEllipse(&el(x, y, 2.2, 2.2), &i.soil); } }
        dc.SetTransform(&Matrix3x2::identity());

        if let Some((tx, ty)) = p.tongue {
            let mouth = pt(p.x, p.y - p.lift - 28.5 * k);
            dc.DrawLine(mouth, pt(tx, ty), &i.tongue, 3.2 * k, None);
            dc.FillEllipse(&el(tx, ty, 4.2 * k, 4.2 * k), &i.tongue);
        }
        if p.zz {
            let f = self.format(13.0 * k, DWRITE_FONT_WEIGHT_BOLD, false)?;
            let x = p.x + 16.0 * k;
            let y = p.y - p.lift - 78.0 * k;
            dc.DrawText(&w16("z z"), &f, &rf(x, y, x + 60.0 * k, y + 22.0 * k), &i.zz, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        if let Some(text) = &p.bubble { self.bubble(text, p, k, size, ar)?; }
        Ok(())
    }

    unsafe fn fly(&self, x: f32, y: f32, k: f32) {
        let i = &self.ink;
        self.dc.FillEllipse(&el(x - 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), &i.paper);
        self.dc.FillEllipse(&el(x + 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), &i.paper);
        self.dc.FillEllipse(&el(x, y, 3.0 * k, 2.4 * k), &i.pupil);
    }

    fn format(&self, px: f32, weight: DWRITE_FONT_WEIGHT, ar: bool) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dw.CreateTextFormat(FONT, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
                px, if ar { w!("ar-jo") } else { w!("en-us") })?;
            if ar { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
            Ok(f)
        }
    }

    unsafe fn bubble(&self, text: &str, p: &Pose, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        let f = self.format(14.0 * k, DWRITE_FONT_WEIGHT_MEDIUM, ar)?;
        let layout = self.dw.CreateTextLayout(&w16(text), &f, 240.0 * k, 200.0 * k)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        let pad = 9.0 * k;
        let (bw, bh) = (m.width + pad * 2.0, m.height + pad * 1.6);
        let head = p.y - p.lift - 56.0 * k;
        let left = (p.x - bw / 2.0).clamp(4.0 * k, (size.0 - bw - 4.0 * k).max(0.0));
        let top = (head - 10.0 * k - bh).max(4.0 * k);
        let i = &self.ink;
        let card = D2D1_ROUNDED_RECT { rect: rf(left, top, left + bw, top + bh), radiusX: 10.0 * k, radiusY: 10.0 * k };
        // tail towards the frog's head
        let tx = p.x.clamp(left + 12.0 * k, left + bw - 12.0 * k);
        let g = self.factory.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(tx - 7.0 * k, top + bh - 1.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(pt(tx + 7.0 * k, top + bh - 1.0));
        s.AddLine(pt(p.x, (top + bh + 9.0 * k).min(head)));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        self.dc.FillRoundedRectangle(&card, &i.paper);
        self.dc.FillGeometry(&g, &i.paper, None);
        self.dc.DrawRoundedRectangle(&card, &i.navy, 1.0 * k, None);
        // text box starts at the layout's own left edge (centred lines may begin after 0)
        self.dc.DrawTextLayout(pt(left + pad - m.left, top + pad * 0.8), &layout, &i.navy, D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(())
    }
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a } }
fn rf(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn el(x: f32, y: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE { D2D1_ELLIPSE { point: pt(x, y), radiusX: rx, radiusY: ry } }
fn w16(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
