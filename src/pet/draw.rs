//! Draws the pet and its speech bubble into a backbuffer with Direct2D on the wallpaper's own
//! D3D11 device. The view is an angled god view: the camera looks down from above, so each animal
//! is a stack of flat ellipses at different heights, turned to its heading, flattened by the tilt
//! and pushed up the screen by its height. That gives any heading from one table of parts.
use super::brain::{Pose, Species};
use crate::gfx::Gfx;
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

/// Camera tilt: how much the ground is flattened, and how far one unit of height moves up the screen.
const FLAT: f32 = 0.80;
const RISE: f32 = 0.62;

/// One ellipse of a body, in the animal's own frame: `f` forward, `s` sideways, `z` up.
#[derive(Clone, Copy)]
struct Part { f: f32, s: f32, z: f32, rx: f32, ry: f32, ink: u32, line: bool, pair: bool, ext: f32, sw: f32, wag: f32 }

const fn p(f: f32, s: f32, z: f32, rx: f32, ry: f32, ink: u32) -> Part {
    Part { f, s, z, rx, ry, ink, line: true, pair: false, ext: 0.0, sw: 0.0, wag: 0.0 }
}
impl Part {
    /// Drawn on both sides.
    const fn pair(mut self) -> Part { self.pair = true; self }
    /// No outline (a marking on the skin).
    const fn flat(mut self) -> Part { self.line = false; self }
    /// Slides forward by this much when the hind legs kick out.
    const fn ext(mut self, e: f32) -> Part { self.ext = e; self }
    /// Swings forward and back with the step cycle; the two sides alternate.
    const fn sw(mut self, a: f32) -> Part { self.sw = a; self }
    /// Wags sideways with the step cycle (a tail).
    const fn wag(mut self, a: f32) -> Part { self.wag = a; self }
}

/// How one animal looks. Sizes for the brain live in `Species::body`.
struct Look { parts: &'static [Part], dark: u32, skin: u32, eye: (f32, f32, f32), bump: f32, white: f32, mouth: (f32, f32), scale: f32, antennae: bool }

// Fat orange frog: wider than long, two round rump cheeks at the back.
const ORANGE: u32 = 0xF28C28;
static FROG: Look = Look { dark: 0x8A3B0A, skin: ORANGE, eye: (21.0, 10.5, 13.0), bump: 7.0, white: 5.2, mouth: (31.0, 5.0), scale: 1.15, antennae: false,
    parts: &[
        p(-20.0, 27.0, 0.0, 9.0, 5.0, 0xE57A1E).pair().ext(-20.0),  // hind feet
        p(-8.0, 23.0, 1.0, 13.0, 9.0, ORANGE).pair().ext(-9.0),     // thighs
        p(17.0, 21.0, 0.0, 6.0, 4.5, 0xE57A1E).pair(),              // front feet
        p(0.0, 0.0, 4.0, 23.0, 26.0, ORANGE),                       // body
        p(4.0, 10.0, 5.0, 3.5, 3.0, 0xD96F1A).pair().flat(),        // back spots
        p(-3.0, 0.0, 5.0, 3.0, 3.0, 0xD96F1A).flat(),
        p(-15.0, 9.5, 6.0, 11.0, 10.5, 0xF7A64A).pair(),            // rump cheeks
        p(-18.0, 11.5, 7.0, 3.2, 2.6, 0xFCCB8F).pair().flat(),      // their shine
        p(19.0, 0.0, 6.0, 13.0, 18.0, ORANGE),                      // head
        p(22.0, 13.5, 6.5, 3.0, 2.2, 0xF58A8A).pair().flat(),       // blush
    ] };

// Winter penguin: black back, white face, orange beak and feet, a red scarf.
const COAL: u32 = 0x23283A;
static PENGUIN: Look = Look { dark: 0x10131F, skin: COAL, eye: (18.0, 5.5, 16.0), bump: 0.0, white: 3.2, mouth: (28.0, 12.0), scale: 1.25, antennae: false,
    parts: &[
        p(8.0, 9.0, 0.0, 8.0, 5.0, 0xF59A23).pair().sw(4.0),        // feet
        p(-17.0, 0.0, 3.0, 5.0, 5.0, COAL),                         // tail
        p(0.0, 0.0, 5.0, 17.0, 19.0, COAL),                         // body
        p(0.0, 20.0, 5.0, 11.0, 4.5, COAL).pair().sw(3.0),          // flippers
        p(9.0, 0.0, 5.5, 9.0, 13.0, 0xF4F6FA).flat(),               // white chest
        p(11.0, 0.0, 9.0, 9.0, 13.0, 0xD8413C),                     // scarf
        p(13.0, 0.0, 13.0, 11.0, 12.5, COAL),                       // head
        p(17.0, 0.0, 13.2, 7.0, 9.0, 0xF4F6FA).flat(),              // face
        p(25.0, 0.0, 12.0, 5.0, 3.5, 0xF59A23),                     // beak
    ] };

// Autumn lizard: rust body, long wagging tail, splayed legs that step in diagonal pairs.
const RUST: u32 = 0xC2703A;
static LIZARD: Look = Look { dark: 0x5E3414, skin: RUST, eye: (27.0, 6.0, 5.5), bump: 3.6, white: 2.8, mouth: (33.0, 3.0), scale: 1.15, antennae: false,
    parts: &[
        p(-63.0, 0.0, 0.5, 5.0, 1.8, RUST).wag(15.0),               // tail, tip first
        p(-55.0, 0.0, 0.5, 6.0, 2.5, RUST).wag(12.0),
        p(-45.0, 0.0, 1.0, 7.0, 3.5, RUST).wag(9.0),
        p(-34.0, 0.0, 1.0, 8.0, 4.5, RUST).wag(6.0),
        p(-22.0, 0.0, 1.0, 9.0, 5.5, RUST).wag(3.0),
        p(12.0, 20.0, 0.0, 4.5, 3.5, 0xA85A2A).pair().sw(6.0),      // front feet
        p(10.0, 13.0, 0.0, 4.0, 7.0, RUST).pair().sw(5.0),          // front legs
        p(-14.0, 20.0, 0.0, 4.5, 3.5, 0xA85A2A).pair().sw(-6.0),    // hind feet
        p(-12.0, 13.0, 0.0, 4.0, 7.0, RUST).pair().sw(-5.0),        // hind legs
        p(0.0, 0.0, 2.0, 20.0, 9.5, RUST),                          // body
        p(6.0, 0.0, 3.0, 3.0, 2.5, 0xE9B44C).flat(),                // spots
        p(-4.0, 0.0, 3.0, 3.5, 3.0, 0xE9B44C).flat(),
        p(-13.0, 0.0, 2.5, 2.5, 2.0, 0xE9B44C).flat(),
        p(24.0, 0.0, 3.0, 9.5, 8.0, RUST),                          // head
    ] };

// Summer cricket: olive body, folded wings, long hind legs that kick out on a leap.
const OLIVE: u32 = 0x8A9A3E;
static CRICKET: Look = Look { dark: 0x3C4A1C, skin: OLIVE, eye: (19.0, 6.0, 6.5), bump: 0.0, white: 3.2, mouth: (24.0, 4.0), scale: 1.25, antennae: true,
    parts: &[
        p(-16.0, 18.0, 0.0, 11.0, 2.5, 0x5F6E2A).pair().ext(-14.0), // hind shins
        p(-4.0, 13.0, 3.0, 13.0, 4.5, 0x6F7F30).pair().ext(-8.0),   // hind thighs
        p(8.0, 12.0, 0.0, 3.0, 6.0, 0x5F6E2A).pair(),               // middle legs
        p(14.0, 11.0, 0.0, 3.0, 5.0, 0x5F6E2A).pair(),              // front legs
        p(-8.0, 0.0, 3.0, 16.0, 9.0, OLIVE),                        // abdomen
        p(-9.0, 3.5, 5.0, 14.0, 5.0, 0xB2BF5E).pair(),              // wings
        p(8.0, 0.0, 4.0, 8.0, 8.5, OLIVE),                          // thorax
        p(17.0, 0.0, 4.5, 7.5, 8.0, OLIVE),                         // head
    ] };

fn look(sp: Species) -> &'static Look {
    match sp { Species::Frog => &FROG, Species::Penguin => &PENGUIN, Species::Lizard => &LIZARD, Species::Cricket => &CRICKET }
}

pub struct Painter { dc: ID2D1DeviceContext, dw: IDWriteFactory, ink: ID2D1SolidColorBrush,
    /// Night cap and bubble tail, built once.
    cap: ID2D1PathGeometry1, tail: ID2D1PathGeometry1 }

const FONT: PCWSTR = w!("Thmanyah Sans");
const NAVY: u32 = 0x15173A;
const WHITE: u32 = 0xFFFFFF;

fn triangle(f: &ID2D1Factory1, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Result<ID2D1PathGeometry1> {
    unsafe {
        let g = f.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(a.0, a.1), D2D1_FIGURE_BEGIN_FILLED);
        s.AddLine(pt(b.0, b.1));
        s.AddLine(pt(c.0, c.1));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        Ok(g)
    }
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
            let cap = triangle(&factory, (-9.0, 0.0), (9.0, -2.0), (14.0, -19.0))?;
            let tail = triangle(&factory, (-7.0, 0.0), (7.0, 0.0), (0.0, 10.0))?;
            let p = Painter { dc, dw, ink, cap, tail };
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
        let l = look(p.species);
        let body = p.species.body();
        let ks = k * l.scale;
        let (sn, cs) = p.heading.sin_cos();
        // squash and stretch run along the body; a squashed body is also lower
        let (sx, sy, sz) = (1.0 + p.squash, 1.0 - p.squash * 0.5, 1.0 + p.squash.min(0.0));
        // a point of the animal's own frame, on the screen
        let at = |f: f32, s: f32, z: f32| {
            let (a, b) = (f * sx, s * sy);
            (p.x + (a * cs - b * sn) * ks, p.y - p.lift + (a * sn + b * cs) * FLAT * ks - z * sz * RISE * ks)
        };
        let id = Matrix3x2::identity();

        // the shadow stays on the ground and shrinks while the body is in the air
        dc.SetTransform(&id);
        let sh = (1.0 - p.lift / (220.0 * k)).max(0.5);
        dc.FillEllipse(&el(p.x, p.y, body.r * k * 0.85 * sh, body.r * k * 0.36 * sh), self.c(0, 0.28));
        if let Some((fx, fy)) = p.fly { self.fly(fx, fy, k); }

        // painter's order: low parts first, and of two parts at one height the one nearer the camera last,
        // so a head turned away sinks behind the body and the rump comes to the front
        let mut order = [(0.0f32, 0usize, 1.0f32); 40];
        let mut n = 0;
        for (i, part) in l.parts.iter().enumerate() {
            for side in if part.pair { [1.0f32, -1.0].iter() } else { [1.0f32].iter() } {
                if n < order.len() { order[n] = (part.z + 0.1 * (part.f * sn + part.s * side * cs), i, *side); n += 1; }
            }
        }
        order[..n].sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, i, side) in &order[..n] {
            let part = &l.parts[i];
            let phase = if side < 0.0 { PI } else { 0.0 };
            let f = part.f + part.ext * p.legs + part.sw * (p.cycle + phase).sin();
            let s = part.s * side + part.wag * (p.cycle * 0.5 + part.f * 0.05).sin();
            let (cx, cy) = at(f, s, part.z);
            dc.SetTransform(&Matrix3x2 { M11: sx * cs * ks, M12: sx * sn * FLAT * ks, M21: -sy * sn * ks, M22: sy * cs * FLAT * ks, M31: cx, M32: cy });
            dc.FillEllipse(&el(0.0, 0.0, part.rx, part.ry), self.c(part.ink, 1.0));
            if part.line { dc.DrawEllipse(&el(0.0, 0.0, part.rx, part.ry), self.c(l.dark, 1.0), 1.4, None); }
        }
        dc.SetTransform(&id);

        if l.antennae {
            for side in [1.0f32, -1.0] {
                let (a, b) = (at(l.eye.0 + 3.0, 3.0 * side, l.eye.2), at(l.eye.0 + 24.0, (13.0 + 2.0 * (p.cycle + side).sin()) * side, l.eye.2 + 4.0));
                dc.DrawLine(pt(a.0, a.1), pt(b.0, b.1), self.c(l.dark, 1.0), 1.3 * ks, None);
            }
        }
        // eyes are balls on top of the head; from behind only the bumps show, not the pupils
        let away = sn < -0.35;
        for side in [1.0f32, -1.0] {
            let (ex, ey) = at(l.eye.0, l.eye.1 * side, l.eye.2);
            if l.bump > 0.0 {
                dc.FillEllipse(&el(ex, ey, l.bump * ks, l.bump * ks), self.c(l.skin, 1.0));
                dc.DrawEllipse(&el(ex, ey, l.bump * ks, l.bump * ks), self.c(l.dark, 1.0), 1.4 * ks, None);
            }
            if away { continue; }
            match p.look {
                Some((lx, ly)) => {
                    dc.FillEllipse(&el(ex, ey, l.white * ks, l.white * ks), self.c(WHITE, 1.0));
                    let r = l.white * 0.52 * ks;
                    dc.FillEllipse(&el(ex + lx * (l.white * ks - r), ey + ly * (l.white * ks - r), r, r), self.c(0x191E19, 1.0));
                }
                None => dc.DrawLine(pt(ex - l.white * 0.8 * ks, ey), pt(ex + l.white * 0.8 * ks, ey), self.c(l.dark, 1.0), 1.8 * ks, None),
            }
        }
        let mouth = at(l.mouth.0, 0.0, l.mouth.1);
        if let Some((tx, ty)) = p.tongue {
            dc.FillEllipse(&el(mouth.0, mouth.1, 3.6 * ks, 2.6 * ks), self.c(l.dark, 1.0));
            dc.DrawLine(pt(mouth.0, mouth.1), pt(tx, ty), self.c(0xF06E8C, 1.0), 3.2 * k, None);
            dc.FillEllipse(&el(tx, ty, 4.2 * k, 4.2 * k), self.c(0xF06E8C, 1.0));
        }
        let head = at(l.eye.0, 0.0, l.eye.2 + l.bump.max(l.white) + 1.0);
        if p.cap {
            dc.SetTransform(&Matrix3x2 { M11: ks, M12: 0.0, M21: 0.0, M22: ks, M31: head.0, M32: head.1 });
            dc.FillGeometry(&self.cap, self.c(0x5A6FD6, 1.0), None);
            dc.FillEllipse(&el(14.0, -19.0, 3.2, 3.2), self.c(WHITE, 1.0));
            dc.SetTransform(&id);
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
