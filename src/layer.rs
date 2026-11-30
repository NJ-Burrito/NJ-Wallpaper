//! The pets' layer on the GPU side: paints one overlay frame with the pet painter into a transparent bitmap and sends only what
//! changed to the overlay window (dirty rect). Nothing moves, nothing is sent: a still desktop costs no update at all.
use crate::gfx::Gfx;
use crate::overlay::Overlay;
use crate::pet::draw::{dynamic_bbox, union, Painter, Rect4, Scene};
use std::hash::{Hash, Hasher};
use windows::core::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

pub struct Layer {
    pub ov: Overlay,
    tex: ID3D11Texture2D,
    staging: Option<(ID3D11Texture2D, (u32, u32))>,
    pub size: (i32, i32),
    /// The box of the moving things as last drawn, and a fingerprint of the still ones.
    last: Option<Rect4>,
    sig: u64,
    full: bool,
    pub frames: u64,
    /// Pixels sent to the screen so far (dev measurement).
    pub sent_px: u64,
    /// Whole-layer repaints, and the time spent painting and sending (dev measurement).
    pub fulls: u64, pub ms_total: f32, pub ms_max: f32,
}

/// Fingerprint of what is drawn without moving by itself: the nest when it rests, the strokes and costumes with the icons they hang on.
/// A change means the old pixels may be anywhere, so the whole layer is painted again.
pub fn still_sig(s: &Scene) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(n) = s.nest.filter(|n| !n.moving) { (n.x as i32, n.y as i32, n.species as u8).hash(&mut h); }
    let rect = |name: &str| s.items.iter().find(|i| i.name == name).map(|i| (i.l as i32, i.t as i32));
    for st in &s.tools.strokes { (st.spec.seed, st.spec.anchor.as_deref().and_then(rect)).hash(&mut h); }
    for c in &s.tools.costumes { (c.spec.kind as u8, rect(&c.spec.anchor)).hash(&mut h); }
    s.tools.strokes.len().hash(&mut h);
    s.tools.costumes.len().hash(&mut h);
    h.finish()
}

impl Layer {
    pub fn new(gfx: &Gfx, owner: HWND, mon: RECT) -> Result<Layer> {
        let ov = Overlay::new(owner, mon)?;
        let size = ov.size;
        let desc = D3D11_TEXTURE2D_DESC { Width: size.0 as u32, Height: size.1 as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        unsafe { gfx.device.CreateTexture2D(&desc, None, Some(&mut tex))?; }
        Ok(Layer { ov, tex: tex.unwrap(), staging: None, size, last: None, sig: 0, full: true, frames: 0, sent_px: 0, fulls: 0, ms_total: 0.0, ms_max: 0.0 })
    }

    /// Paint everything again on the next frame (the layer was covered, the pets woke, "back to normal").
    pub fn invalidate(&mut self) { self.full = true; }

    /// Paint `scene` and send what changed. True when an update went to the screen.
    pub fn render(&mut self, gfx: &Gfx, painter: &Painter, scene: &Scene, k: f32, ar: bool, moved: bool) -> Result<bool> {
        let size = (self.size.0 as f32, self.size.1 as f32);
        let now = dynamic_bbox(scene, k, size);
        let sig = still_sig(scene);
        let whole = (0, 0, self.size.0, self.size.1);
        let dirty = if self.full || sig != self.sig { Some(whole) } else if moved { union(now, self.last) } else { None };
        if dirty.is_some() { self.last = now; }
        self.sig = sig;
        let Some(d) = dirty else { return Ok(false) };
        let t0 = std::time::Instant::now();
        if d == whole { self.fulls += 1; }
        if d.2 <= d.0 || d.3 <= d.1 { return Ok(false); }
        self.full = false;
        painter.draw_scene(&self.tex, scene, k, size, ar, Some(d))?;
        let (w, h) = ((d.2 - d.0) as u32, (d.3 - d.1) as u32);
        unsafe {
            if self.staging.as_ref().map_or(true, |s| s.1 .0 < w || s.1 .1 < h) {
                let (sw, sh) = (w.max(256).next_power_of_two().min(self.size.0 as u32), h.max(256).next_power_of_two().min(self.size.1 as u32));
                let desc = D3D11_TEXTURE2D_DESC { Width: sw, Height: sh, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
                let mut t = None;
                gfx.device.CreateTexture2D(&desc, None, Some(&mut t))?;
                self.staging = Some((t.unwrap(), (sw, sh)));
            }
            let st = &self.staging.as_ref().unwrap().0;
            let b = D3D11_BOX { left: d.0 as u32, top: d.1 as u32, front: 0, right: d.2 as u32, bottom: d.3 as u32, back: 1 };
            gfx.ctx.CopySubresourceRegion(st, 0, 0, 0, 0, &self.tex, 0, Some(&b));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let bytes = std::slice::from_raw_parts(map.pData as *const u8, map.RowPitch as usize * h as usize);
            self.ov.update(RECT { left: d.0, top: d.1, right: d.2, bottom: d.3 }, bytes, map.RowPitch as usize);
            gfx.ctx.Unmap(st, 0);
        }
        self.frames += 1;
        self.sent_px += (w * h) as u64;
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.ms_total += ms; self.ms_max = self.ms_max.max(ms);
        Ok(true)
    }
}
