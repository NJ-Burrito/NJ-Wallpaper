//! The pets' layer on the GPU side: paints one overlay frame with the pet painter into a transparent bitmap and sends only what
//! changed to the overlay window (dirty rect). Nothing moves, nothing is sent: a still desktop costs no update at all.
use crate::gfx::Gfx;
use crate::overlay::Overlay;
use crate::pet::draw::{dynamic_boxes, merge_boxes, Painter, Rect4, Scene};
use std::hash::{Hash, Hasher};
use windows::core::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// Rows read back per step in the big-area path, and the largest area read back without waiting for the GPU.
const BAND: u32 = 256;
const ASYNC_W: u32 = 1280;
const ASYNC_H: u32 = 640;

pub struct Layer {
    pub ov: Overlay,
    tex: ID3D11Texture2D,
    /// Two staging textures that alternate, and the frame waiting in one of them (which, where on the layer).
    stage: [Option<ID3D11Texture2D>; 2],
    pending: Option<(usize, Rect4)>,
    flip: usize,
    pub size: (i32, i32),
    /// The box of the moving things as last drawn, and a fingerprint of the still ones.
    last: Vec<Rect4>,
    sig: u64,
    full: bool,
    pub frames: u64,
    /// Pixels sent to the screen so far (dev measurement).
    pub sent_px: u64,
    /// Whole-layer repaints, and the time spent painting and sending (dev measurement).
    pub fulls: u64, pub ms_total: f32, pub ms_max: f32,
    /// Where the time goes: painting, reading back, sending (ms totals).
    pub ms_parts: [f32; 3],
}

/// Fingerprint of what is drawn without moving by itself: the nest when it rests, the strokes and costumes with the icons they hang on, the toys' ids.
/// A change means the old pixels may be anywhere, so the whole layer is painted again.
pub fn still_sig(s: &Scene) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (slot, n) in crate::pet::draw::nests_of(s).filter(|(_, n)| !n.moving) { (n.x as i32, n.y as i32, n.species as u8, slot).hash(&mut h); }
    let rect = |name: &str| s.items.iter().find(|i| i.name == name).map(|i| (i.l as i32, i.t as i32));
    for st in &s.tools.strokes { (st.spec.seed, st.spec.anchor.as_deref().and_then(rect), &st.spec.text).hash(&mut h); }
    // which toys there are (a toy added or deleted repaints the layer whole; one that rolls is in the moving boxes, one at rest is still paint)
    for t in &s.tools.toys { t.id.hash(&mut h); }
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
        Ok(Layer { ov, tex: tex.unwrap(), stage: [None, None], pending: None, flip: 0, size, last: Vec::new(), sig: 0, full: true, frames: 0, sent_px: 0, fulls: 0, ms_total: 0.0, ms_max: 0.0, ms_parts: [0.0; 3] })
    }

    /// Paint everything again on the next frame (the layer was covered, the pets woke, "back to normal").
    pub fn invalidate(&mut self) { self.full = true; }

    /// Paint `scene` and send what changed. True when a frame was painted. The picture read back is the previous one (two staging textures
    /// alternate, so the CPU never waits for the GPU); a frame that has nothing after it is sent at the next call.
    pub fn render(&mut self, gfx: &Gfx, painter: &Painter, scene: &Scene, k: f32, ar: bool, moved: bool) -> Result<bool> {
        let size = (self.size.0 as f32, self.size.1 as f32);
        let now = dynamic_boxes(scene, k, size);
        let sig = still_sig(scene);
        let whole = (0, 0, self.size.0, self.size.1);
        // what must be painted again: the whole layer, or the boxes of the moving things now and as last drawn (apart when far apart)
        let rects: Vec<Rect4> = if self.full || sig != self.sig { vec![whole] }
            else if moved { merge_boxes(now.iter().chain(self.last.iter()).copied().collect()) } else { Vec::new() };
        if !rects.is_empty() { self.last = now; }
        self.sig = sig;
        // nothing new: show the frame still waiting in a staging texture
        if rects.is_empty() { self.flush(gfx)?; return Ok(false); }
        let t0 = std::time::Instant::now();
        self.full = false;
        if rects.len() > 1 {
            // several separate areas: each is painted and read back on its own (small, so the wait is short)
            self.flush(gfx)?;
            for &d in &rects {
                painter.draw_scene(&self.tex, scene, k, size, ar, Some(d))?;
                unsafe { self.read_bands(gfx, d)?; }
                self.sent_px += ((d.2 - d.0) as u64) * ((d.3 - d.1) as u64);
            }
            self.frames += 1;
            let ms = t0.elapsed().as_secs_f32() * 1000.0;
            self.ms_total += ms; self.ms_max = self.ms_max.max(ms);
            return Ok(true);
        }
        let d = rects[0];
        if d == whole { self.fulls += 1; }
        painter.draw_scene(&self.tex, scene, k, size, ar, Some(d))?;
        let t1 = std::time::Instant::now();
        let (w, h) = ((d.2 - d.0) as u32, (d.3 - d.1) as u32);
        if w <= ASYNC_W && h <= ASYNC_H {
            // the previous frame was copied a tick ago: it is ready now. This one is copied and read at the next call.
            self.flush(gfx)?;
            unsafe {
                if self.stage[self.flip].is_none() {
                    let desc = D3D11_TEXTURE2D_DESC { Width: ASYNC_W, Height: ASYNC_H, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
                    let mut t = None;
                    gfx.device.CreateTexture2D(&desc, None, Some(&mut t))?;
                    self.stage[self.flip] = t;
                }
                let b = D3D11_BOX { left: d.0 as u32, top: d.1 as u32, front: 0, right: d.2 as u32, bottom: d.3 as u32, back: 1 };
                gfx.ctx.CopySubresourceRegion(self.stage[self.flip].as_ref().unwrap(), 0, 0, 0, 0, &self.tex, 0, Some(&b));
            }
            self.pending = Some((self.flip, d));
            self.flip ^= 1;
        } else {
            // a big area (the first paint, the layer woken, a nest moved across the screen): read back in bands now, through a temporary texture.
            // The frame still waiting was painted before this one and may hold the clear of something this paint does not cover: send it first.
            if d == whole { self.pending = None; } else { self.flush(gfx)?; }
            unsafe { self.read_bands(gfx, d)?; }
        }
        self.ms_parts[0] += (t1 - t0).as_secs_f32() * 1000.0;
        self.ms_parts[1] += t1.elapsed().as_secs_f32() * 1000.0;
        self.frames += 1;
        self.sent_px += (w * h) as u64;
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.ms_total += ms; self.ms_max = self.ms_max.max(ms);
        Ok(true)
    }

    /// Send the frame waiting in a staging texture, if any.
    fn flush(&mut self, gfx: &Gfx) -> Result<()> {
        let Some((i, d)) = self.pending.take() else { return Ok(()) };
        let t2 = std::time::Instant::now();
        unsafe {
            let st = self.stage[i].as_ref().unwrap();
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let rows = (d.3 - d.1) as usize;
            self.ov.write(RECT { left: d.0, top: d.1, right: d.2, bottom: d.3 }, std::slice::from_raw_parts(map.pData as *const u8, map.RowPitch as usize * rows), map.RowPitch as usize);
            gfx.ctx.Unmap(st, 0);
            self.ov.commit(RECT { left: d.0, top: d.1, right: d.2, bottom: d.3 });
        }
        self.ms_parts[2] += t2.elapsed().as_secs_f32() * 1000.0;
        Ok(())
    }

    /// Read `d` back in bands of at most BAND rows and show it.
    unsafe fn read_bands(&mut self, gfx: &Gfx, d: Rect4) -> Result<()> {
        let (w, band) = ((d.2 - d.0) as u32, ((d.3 - d.1) as u32).min(BAND));
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: band, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
        let mut t = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut t))?;
        let st = t.unwrap();
        let mut y = d.1;
        while y < d.3 {
            let y2 = (y + band as i32).min(d.3);
            let b = D3D11_BOX { left: d.0 as u32, top: y as u32, front: 0, right: d.2 as u32, bottom: y2 as u32, back: 1 };
            gfx.ctx.CopySubresourceRegion(&st, 0, 0, 0, 0, &self.tex, 0, Some(&b));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            self.ov.write(RECT { left: d.0, top: y, right: d.2, bottom: y2 }, std::slice::from_raw_parts(map.pData as *const u8, map.RowPitch as usize * (y2 - y) as usize), map.RowPitch as usize);
            gfx.ctx.Unmap(&st, 0);
            y = y2;
        }
        self.ov.commit(RECT { left: d.0, top: d.1, right: d.2, bottom: d.3 });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::{Pose, Species};
    use crate::pet::draw::{NestDraw, Scene};
    use crate::pet::tools::Tools;
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    fn scene<'a>(p: &'a [Pose], tools: &'a Tools) -> Scene<'a> {
        Scene { poses: p, nest: Some(NestDraw { species: Species::Frog, x: 900.0, y: 500.0, moving: false }), colony: &[], tools, items: &[] }
    }

    fn mem() -> (f64, f64) {
        let mut c = PROCESS_MEMORY_COUNTERS::default();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        unsafe { let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb); }
        (c.WorkingSetSize as f64 / 1048576.0, c.PagefileUsage as f64 / 1048576.0)
    }
    fn cpu_s() -> f64 {
        let (mut a, mut b, mut k, mut u) = (Default::default(), Default::default(), Default::default(), Default::default());
        unsafe { let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); }
        ((k.dwHighDateTime as u64) << 32 | k.dwLowDateTime as u64) as f64 / 1e7 + ((u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64) as f64 / 1e7
    }

    /// Live cost of the layer over the real desktop (`cargo test live_layer_cost -- --ignored --nocapture`, add `--release` for the shipped build):
    /// memory the layer adds, then idle (a still scene: nothing may be sent) and moving (a pet crossing the screen with a bubble: time per frame).
    #[test]
    #[ignore]
    fn live_layer_cost() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let gfx = Gfx::new().expect("device");
        let painter = Painter::new(&gfx).expect("painter");
        let mon = crate::monitors::list().into_iter().find(|m| m.primary).expect("primary monitor");
        let owner = crate::desktop::icons_owner().expect("icon host");
        let (ws0, pv0) = mem();
        let mut layer = Layer::new(&gfx, owner, mon.rect).expect("layer");
        let (ws1, pv1) = mem();
        let tools = Tools::default();
        let size = layer.size;
        let still = |x: f32| [Pose { x, y: 600.0, ..Pose::at_rest(Species::Frog) }];
        // the first frame is a whole-layer paint
        let t = std::time::Instant::now();
        assert!(layer.render(&gfx, &painter, &scene(&still(300.0), &tools), 1.25, false, true).unwrap());
        let first = t.elapsed();
        let (ws2, pv2) = mem();
        // idle: the same scene 600 times: nothing may be sent
        let sent0 = layer.frames;
        let c0 = cpu_s();
        for _ in 0..600 { layer.render(&gfx, &painter, &scene(&still(300.0), &tools), 1.25, false, false).unwrap(); }
        let idle_sent = layer.frames - sent0;
        // moving: 300 frames across the screen, a bubble through the middle third
        let (sent1, c1, t1) = (layer.frames, cpu_s(), std::time::Instant::now());
        for i in 0..300 {
            let p = [Pose { x: 200.0 + i as f32 * 5.0, y: 600.0 + (i as f32 * 0.1).sin() * 80.0, bubble: (100..200).contains(&i).then(|| "Comfy, this Holiday folder!".to_string()), ..Pose::at_rest(Species::Frog) }];
            layer.render(&gfx, &painter, &scene(&p, &tools), 1.25, false, true).unwrap();
        }
        let (dt, dc, dn) = (t1.elapsed().as_secs_f64(), cpu_s() - c1, layer.frames - sent1);
        println!("LAYER memory: window+bitmaps +{:.1} MB working set, +{:.1} MB private; first paint {:?} (+{:.1} MB working set, +{:.1} MB private)", ws1 - ws0, pv1 - pv0, first, ws2 - ws1, pv2 - pv1);
        println!("LAYER idle: {idle_sent} updates sent in 600 identical frames, {:.3} s of CPU", c1 - c0);
        println!("LAYER moving: {dn} updates, {:.2} ms per frame (paint + send), {:.1} % of one core if run at 30 fps", dt * 1000.0 / dn as f64, dc / dn as f64 * 30.0 * 100.0);
        println!("LAYER size {size:?}");
        assert_eq!(idle_sent, 0, "a still scene must send nothing");
    }

    /// The whole path a scribble takes to the screen, live (`cargo test live_scribble_is_progressive -- --ignored --nocapture`): the host's clock and
    /// `Layer::render` with its dirty rects, async read-back and the window's own bitmap, paced like the app (one frame per ~16 ms). The pixels the
    /// window's bitmap holds for a line of words and a doodle must grow over their drawing time, not all be there at the first frame.
    #[test]
    #[ignore]
    fn live_scribble_is_progressive() {
        use crate::pet::tools::{Ink, StrokeSpec};
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let gfx = Gfx::new().expect("device");
        let painter = Painter::new(&gfx).expect("painter");
        let mon = crate::monitors::list().into_iter().find(|m| m.primary).expect("primary monitor");
        let mut layer = Layer::new(&gfx, crate::desktop::icons_owner().expect("icon host"), mon.rect).expect("layer");
        let mut tools = Tools::default();
        tools.add_stroke(StrokeSpec { kind: Ink::Words, anchor: None, at: (200.0, 300.0), size: 27.0, color: 0xFF0000, seed: 5, dur: 2.0, text: "Synthetic words for the check".into(), delay: 0.0 });
        tools.add_stroke(StrokeSpec { kind: Ink::Doodle, anchor: None, at: (600.0, 500.0), size: 80.0, color: 0xFF0000, seed: 7, dur: 2.6, text: String::new(), delay: 0.0 });
        let mut rows = vec![];
        let t0 = std::time::Instant::now();
        let mut last = t0;
        while t0.elapsed().as_secs_f32() < 3.2 {
            let now = std::time::Instant::now();
            tools.tick(now.duration_since(last).as_secs_f32());
            last = now;
            let sc = Scene { poses: &[], nest: None, colony: &[], tools: &tools, items: &[] };
            layer.render(&gfx, &painter, &sc, 1.25, false, tools.animating()).unwrap();
            let r = |l, t, rr, b| layer.ov.painted(RECT { left: l, top: t, right: rr, bottom: b });
            rows.push((t0.elapsed().as_millis() / 100, r(190, 280, 900, 380), r(500, 400, 800, 640)));
            std::thread::sleep(std::time::Duration::from_millis(14));
        }
        let mut by_tenth: Vec<(u128, usize, usize)> = vec![];
        for r in rows { if by_tenth.last().map_or(true, |l| l.0 != r.0) { by_tenth.push(r); } }
        println!("LIVE (tenth of a second, painted pixels of the words, of the doodle): {by_tenth:?}");
        let (first, mid, last) = (by_tenth[1], by_tenth[by_tenth.len() / 2], *by_tenth.last().unwrap());
        assert!(first.1 * 3 < last.1 && first.2 * 3 < last.2, "all there at the first frame: {first:?} then {last:?}");
        assert!(mid.1 > first.1 && mid.1 < last.1 && mid.2 > first.2 && mid.2 < last.2, "growing in between: {first:?} {mid:?} {last:?}");
    }

    /// Where the painting time goes (`cargo test --release live_paint_cost -- --ignored --nocapture`): the old whole-pet draw against the scene draw.
    #[test]
    #[ignore]
    fn live_paint_cost() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let gfx = Gfx::new().expect("device");
        let painter = Painter::new(&gfx).expect("painter");
        let mon = crate::monitors::list().into_iter().find(|m| m.primary).expect("primary monitor");
        let layer = Layer::new(&gfx, crate::desktop::icons_owner().expect("icon host"), mon.rect).expect("layer");
        let tools = Tools::default();
        let p = [Pose { x: 700.0, y: 600.0, ..Pose::at_rest(Species::Frog) }];
        let nest = Some(NestDraw { species: Species::Frog, x: 900.0, y: 500.0, moving: false });
        let sc = |nest| Scene { poses: &p, nest, colony: &[], tools: &tools, items: &[] };
        let time = |label: &str, f: &dyn Fn()| { f(); let t = std::time::Instant::now(); for _ in 0..300 { f(); } println!("PAINT {label}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 300.0); };
        let box_ = Some((500, 400, 900, 800));
        time("old draw (poses only, no clip)", &|| painter.draw(&layer.tex, &p, 1.25, (1920.0, 1200.0), false).unwrap());
        time("scene, poses only, 400x400 clip", &|| painter.draw_scene(&layer.tex, &sc(None), 1.25, (1920.0, 1200.0), false, box_).unwrap());
        time("scene, poses + nest, 400x400 clip", &|| painter.draw_scene(&layer.tex, &sc(nest), 1.25, (1920.0, 1200.0), false, box_).unwrap());
        time("scene, poses + nest, whole layer", &|| painter.draw_scene(&layer.tex, &sc(nest), 1.25, (1920.0, 1200.0), false, None).unwrap());
    }
}
