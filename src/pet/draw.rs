//! Draws the pet and its speech bubble into a backbuffer with Direct2D on the wallpaper's own
//! D3D11 device. The animals are painted sprites, rendered ahead of time from the one art source
//! `assets/pets/pets.html` by `tools/make-sprites.ps1`:
//! - frog, cricket, lizard: seen from above, 8 headings (45° steps, lit from the top left) by 3 rows
//!   (at rest, moving, eyes closed). The nearest heading is picked and turned the last few degrees.
//! - penguin: stands upright, front / side / back by 2 rows (eyes open, closed), and wiggles as it walks.
use super::brain::{Pose, Species};
use crate::gfx::Gfx;
use std::cell::RefCell;
use std::f32::consts::PI;
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Sprite cell in pixels, and the art units one cell spans (the animal's centre is the cell's centre).
const CELL: f32 = 160.0;
const UNITS: f32 = 280.0;
/// Where the standing penguin's feet are below the cell centre, in art units.
const FEET: f32 = 83.0;

struct Sheet { png: &'static [u8], /// size of one cell on screen, logical units
    size: f32, stand: bool }

fn sheet(sp: Species) -> Sheet {
    match sp {
        Species::Frog => Sheet { png: include_bytes!("../../assets/pets/frog.png"), size: 150.0, stand: false },
        Species::Cricket => Sheet { png: include_bytes!("../../assets/pets/cricket.png"), size: 120.0, stand: false },
        Species::Lizard => Sheet { png: include_bytes!("../../assets/pets/lizard.png"), size: 130.0, stand: false },
        Species::Penguin => Sheet { png: include_bytes!("../../assets/pets/penguin.png"), size: 120.0, stand: true },
    }
}

pub struct Painter { dc: ID2D1DeviceContext, dw: IDWriteFactory, ink: ID2D1SolidColorBrush,
    /// Bubble tail, built once.
    tail: ID2D1PathGeometry1,
    /// Only the animal on screen is kept decoded.
    art: RefCell<Option<(Species, ID2D1Bitmap1)>> }

const FONT: PCWSTR = w!("Thmanyah Sans");
const NAVY: u32 = 0x15173A;
const WHITE: u32 = 0xFFFFFF;

/// Row-vector 2×2 matrices, as Direct2D uses them: [m11, m12, m21, m22].
type M2 = [f32; 4];
fn mul(a: M2, b: M2) -> M2 { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]] }
/// Clockwise on the screen.
fn rot(a: f32) -> M2 { let (s, c) = a.sin_cos(); [c, s, -s, c] }

/// Which sprite to show for a heading (radians, 0 = right, π/2 = towards the viewer): the column
/// of the nearest 45° step and the turn left over, in radians.
pub fn heading_cell(heading: f32) -> (u32, f32) {
    let deg = (heading.to_degrees() + 90.0).rem_euclid(360.0); // the art faces up at 0
    let i = (deg / 45.0).round() as u32 % 8;
    let mut rest = deg - i as f32 * 45.0;
    if rest > 180.0 { rest -= 360.0; }
    (i, rest.to_radians())
}

impl Painter {
    pub fn new(gfx: &Gfx) -> Result<Painter> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = factory.CreateDevice(&gfx.device.cast::<IDXGIDevice>()?)?;
            let dc = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let ink = dc.CreateSolidColorBrush(&rgba(0, 1.0), None)?;
            let tail = factory.CreatePathGeometry()?;
            let s = tail.Open()?;
            s.BeginFigure(pt(-7.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(pt(7.0, 0.0));
            s.AddLine(pt(0.0, 10.0));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            let p = Painter { dc, dw, ink, tail, art: RefCell::new(None) };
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

    /// The one brush, set to a colour.
    fn c(&self, rgb: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.ink.SetColor(&rgba(rgb, a)); }
        &self.ink
    }

    /// The decoded sprite sheet of `sp` (decoded on first use; the previous animal's is dropped).
    unsafe fn art(&self, sp: Species) -> Result<ID2D1Bitmap1> {
        if let Some((have, bmp)) = &*self.art.borrow() { if *have == sp { return Ok(bmp.clone()); } }
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(sheet(sp).png)?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let bmp = self.dc.CreateBitmapFromWicBitmap(&conv, None)?;
        *self.art.borrow_mut() = Some((sp, bmp.clone()));
        Ok(bmp)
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
        let sh = sheet(p.species);
        let body = p.species.body();
        let art = self.art(p.species)?;
        let id = Matrix3x2::identity();
        let half = sh.size * k / 2.0;
        let closed = p.look.is_none();
        let (sn, cs) = p.heading.sin_cos();
        // squash and stretch run along the body
        let (along, across) = (1.0 + p.squash * 0.5, 1.0 - p.squash * 0.25);
        dc.SetTransform(&id);
        if let Some((fx, fy)) = p.fly { self.fly(fx, fy, k); }

        // (column, row) of the sprite, the 2×2 transform around the anchor, and where the anchor goes
        let (col, row, m, at, dest, mouth);
        if sh.stand {
            // upright: the shadow lies at the feet, the body rocks around them
            dc.FillEllipse(&el(p.x, p.y, body.r * k * 0.9, body.r * k * 0.24), self.c(0, 0.3));
            let side = sn.abs() <= 0.5;
            col = if sn > 0.5 { 0 } else if side { 1 } else { 2 };
            row = closed as u32;
            let flip = if side && cs < 0.0 { -1.0 } else { 1.0 };
            m = mul([flip * across, 0.0, 0.0, along], rot(0.14 * p.cycle.sin()));
            at = (p.x + 3.0 * k * p.cycle.sin(), p.y - p.lift);
            let feet = FEET / UNITS * 2.0 * half;
            dest = rf(-half, -half - feet, half, half - feet);
            mouth = (p.x + cs * 10.0 * k, p.y - p.lift - body.top * 0.5 * k);
        } else {
            // from above: height shows as a bigger body and a shadow that slides away and shrinks
            let up = p.lift / k; // logical units
            let grow = 1.0 + up / 260.0;
            let shr = (1.0 - up / 160.0).max(0.55);
            dc.FillEllipse(&el(p.x + (3.0 + up * 0.35) * k, p.y + (5.0 + up * 0.45) * k, body.r * k * 0.78 * shr, body.r * k * 0.74 * shr), self.c(0, 0.2));
            let (i, rest) = heading_cell(p.heading);
            col = i;
            let moving = match p.species { Species::Lizard => p.cycle.sin() > 0.0, _ => p.legs > 0.3 };
            row = if closed { 2 } else { moving as u32 };
            let a = i as f32 * PI / 4.0;
            m = mul(mul(mul(rot(-a), [across, 0.0, 0.0, along]), rot(a + rest)), [grow, 0.0, 0.0, grow]);
            at = (p.x - p.lift * 0.25, p.y - p.lift * 0.6);
            dest = rf(-half, -half, half, half);
            mouth = (at.0 + cs * body.top * 0.9 * k, at.1 + sn * body.top * 0.9 * k);
        }
        dc.SetTransform(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: at.0, M32: at.1 });
        let src = rf(col as f32 * CELL, row as f32 * CELL, (col + 1) as f32 * CELL, (row + 1) as f32 * CELL);
        dc.DrawBitmap(&art, Some(&dest), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&src), None);
        dc.SetTransform(&id);

        if let Some((tx, ty)) = p.tongue {
            dc.DrawLine(pt(mouth.0, mouth.1), pt(tx, ty), self.c(0xF06E8C, 1.0), 3.2 * k, None);
            dc.FillEllipse(&el(tx, ty, 4.2 * k, 4.2 * k), self.c(0xF06E8C, 1.0));
        }
        if p.dig {
            for (x, y) in [(-1.0, -0.2), (-1.15, -0.55), (1.05, -0.3), (1.2, -0.65)] {
                dc.FillEllipse(&el(p.x + x * body.r * k, p.y + y * body.r * k, 2.4 * k, 2.4 * k), self.c(0x8A6A48, 1.0));
            }
        }
        let top = p.y - p.lift - body.top * k;
        if p.zz {
            let f = self.format(13.0 * k, DWRITE_FONT_WEIGHT_BOLD, false)?;
            let x = p.x + body.r * 0.5 * k;
            dc.DrawText(&w16("z z"), &f, &rf(x, top - 20.0 * k, x + 60.0 * k, top + 2.0 * k), self.c(0xE8EAFF, 0.9), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        if let Some(text) = &p.bubble { self.bubble(text, p.x, top, k, size, ar)?; }
        Ok(())
    }

    unsafe fn fly(&self, x: f32, y: f32, k: f32) {
        self.dc.FillEllipse(&el(x - 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), self.c(WHITE, 0.94));
        self.dc.FillEllipse(&el(x + 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), self.c(WHITE, 0.94));
        self.dc.FillEllipse(&el(x, y, 3.0 * k, 2.4 * k), self.c(0x191E19, 1.0));
    }

    fn format(&self, px: f32, weight: DWRITE_FONT_WEIGHT, ar: bool) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dw.CreateTextFormat(FONT, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
                px, if ar { w!("ar-jo") } else { w!("en-us") })?;
            if ar { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
            Ok(f)
        }
    }

    /// A speech bubble above the head at (`x`, `head`).
    unsafe fn bubble(&self, text: &str, x: f32, head: f32, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        let f = self.format(14.0 * k, DWRITE_FONT_WEIGHT_MEDIUM, ar)?;
        let layout = self.dw.CreateTextLayout(&w16(text), &f, 240.0 * k, 200.0 * k)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        let pad = 9.0 * k;
        let (bw, bh) = (m.width + pad * 2.0, m.height + pad * 1.6);
        let left = (x - bw / 2.0).clamp(4.0 * k, (size.0 - bw - 4.0 * k).max(0.0));
        let top = (head - 12.0 * k - bh).max(4.0 * k);
        let card = D2D1_ROUNDED_RECT { rect: rf(left, top, left + bw, top + bh), radiusX: 10.0 * k, radiusY: 10.0 * k };
        let tx = x.clamp(left + 12.0 * k, left + bw - 12.0 * k);
        self.dc.FillRoundedRectangle(&card, self.c(WHITE, 0.94));
        self.dc.DrawRoundedRectangle(&card, self.c(NAVY, 1.0), 1.0 * k, None);
        // the tail covers the card's bottom edge where it joins
        self.dc.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: tx, M32: top + bh - 1.0 * k });
        self.dc.FillGeometry(&self.tail, self.c(WHITE, 1.0), None);
        self.dc.SetTransform(&Matrix3x2::identity());
        // text box starts at the layout's own left edge (centred lines may begin after 0)
        self.dc.DrawTextLayout(pt(left + pad - m.left, top + pad * 0.8), &layout, self.c(NAVY, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(())
    }
}

fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: (rgb >> 16 & 255) as f32 / 255.0, g: (rgb >> 8 & 255) as f32 / 255.0, b: (rgb & 255) as f32 / 255.0, a }
}
fn rf(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn el(x: f32, y: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE { D2D1_ELLIPSE { point: pt(x, y), radiusX: rx, radiusY: ry } }
fn w16(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heading_picks_the_nearest_sprite() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // up the screen is the art's own direction: first column, nothing left to turn
        let (i, rest) = heading_cell(-PI / 2.0);
        assert!(i == 0 && near(rest, 0.0), "{i} {rest}");
        assert_eq!(heading_cell(0.0).0, 2);        // right
        assert_eq!(heading_cell(PI / 2.0).0, 4);   // towards the viewer
        assert_eq!(heading_cell(PI).0, 6);         // left
        // 10° past "right": same sprite, turned the last 10°
        let (i, rest) = heading_cell(10f32.to_radians());
        assert!(i == 2 && near(rest, 10f32.to_radians()), "{i} {rest}");
        // just short of a full turn wraps to the first column, turned back a little
        let (i, rest) = heading_cell((-90.0f32 - 5.0).to_radians());
        assert!(i == 0 && near(rest, (-5.0f32).to_radians()), "{i} {rest}");
        for d in 0..720 { let (_, rest) = heading_cell((d as f32 - 360.0).to_radians()); assert!(rest.abs() <= 22.6f32.to_radians()); }
    }
}
