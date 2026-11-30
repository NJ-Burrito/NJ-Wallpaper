//! Hardware video: Media Engine decodes and converts colour on the GPU (spike 2026-11-29: <1 % CPU).
//! While paused the engine is shut down (its ~75 MB of decoder surfaces freed); the last frame
//! stays on screen, and playback resumes from the same position (a Stop starts over).
//! Sound is the engine's own: volume 0 and muted until the app asks for more, faded over 300 ms.
use super::fit::{clip, cover_rect, layout, needs_bg, FitOpts};
use super::gpu::Aux;
use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;

#[implement(IMFMediaEngineNotify)]
struct Notify;
impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _p1: usize, p2: u32) -> Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { crate::app::log(&format!("video error hr=0x{p2:08x}")); }
        Ok(())
    }
}

/// Ticks in a row the engine may refuse the helper texture before it is given up on (about 3 s at 30 fps).
/// The first few misses are normal: no frame has been decoded yet.
const AUX_MISS_MAX: u32 = 90;

/// A blurred background is the frame drawn this much smaller and scaled back up.
const BLUR_DOWN: i32 = 24;
const FADE: Duration = Duration::from_millis(300);

pub struct HwPlayer {
    eng: Option<IMFMediaEngine>, mgr: IMFDXGIDeviceManager, path: PathBuf, pos: f64,
    /// Current volume, the one it is fading to, and where and when the fade began.
    vol: f32, tgt: f32, from: f32, t0: Instant,
    /// Texture + Direct2D helper for Stretch and the blurred background; dropped for good if the GPU refuses it.
    aux: Option<Aux>, aux_failed: bool, aux_miss: u32,
}

fn start(mgr: &IMFDXGIDeviceManager, path: &Path, pos: f64, vol: f32) -> Result<IMFMediaEngine> {
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 3)?;
        let attrs: IMFAttributes = attrs.unwrap();
        let notify: IMFMediaEngineNotify = Notify.into();
        attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, mgr)?;
        attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
        attrs.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let cf: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
        let eng = cf.CreateInstance(0, &attrs)?;
        eng.SetVolume(vol as f64)?;
        eng.SetMuted(vol <= 0.0)?;
        eng.SetLoop(true)?;
        eng.SetSource(&BSTR::from(path.to_string_lossy().as_ref()))?;
        if pos > 0.0 { let _ = eng.SetCurrentTime(pos); }
        eng.Play()?;
        Ok(eng)
    }
}

impl HwPlayer {
    pub fn new(gfx: &Gfx, path: &Path) -> Result<HwPlayer> {
        let mgr = gfx.dxgi_manager.clone().unwrap();
        let eng = start(&mgr, path, 0.0, 0.0)?;
        Ok(HwPlayer { eng: Some(eng), mgr, path: path.to_path_buf(), pos: 0.0, vol: 0.0, tgt: 0.0, from: 0.0, t0: Instant::now(), aux: None, aux_failed: false, aux_miss: 0 })
    }

    pub fn tick(&mut self, gfx: &Gfx, s: &Surface, o: &FitOpts) -> bool {
        self.fade();
        let Some(eng) = self.eng.clone() else { return false };
        unsafe {
            if eng.OnVideoStreamTick().is_err() { return false; }
            let (mut w, mut h) = (0u32, 0u32);
            if eng.GetNativeVideoSize(Some(&mut w), Some(&mut h)).is_err() || w == 0 { return false; }
            let Ok(bb) = s.backbuffer() else { return false };
            let border = MFARGB { rgbBlue: o.bg[2], rgbGreen: o.bg[1], rgbRed: o.bg[0], rgbAlpha: 255 };
            // Stretch: the engine would letterbox, so the frame goes through a texture
            if o.fit == Fit::Stretch && !self.aux_failed {
                match self.stretch(gfx, &eng, &bb, (w, h), s.size, &border) {
                    Ok(true) => { self.aux_miss = 0; return true; }
                    Ok(false) => if self.miss("stretch") { return false; },
                    Err(e) => { crate::app::log(&format!("stretch via Direct2D failed, showing Fit: {e}")); self.aux_failed = true; }
                }
            }
            if needs_bg(o) {
                if o.blur && !self.aux_failed {
                    match self.blur_bg(gfx, &eng, &bb, (w, h), s.size, &border) {
                        Ok(true) => self.aux_miss = 0,
                        Ok(false) => if self.miss("blurred background") { return false; } else { let _ = s.clear_rgb(gfx, o.bg); },
                        Err(e) => { crate::app::log(&format!("blurred background failed, using the colour: {e}")); self.aux_failed = true; let _ = s.clear_rgb(gfx, o.bg); }
                    }
                } else { let _ = s.clear_rgb(gfx, o.bg); }
            }
            // 0xC00D4E26 before the first sample is queued: just no frame yet.
            let mut any = false;
            for p in layout((w, h), s.size, o) {
                let src = MFVideoNormalizedRect { left: p.src[0], top: p.src[1], right: p.src[2], bottom: p.src[3] };
                any |= eng.TransferVideoFrame(&bb, Some(&src), &p.dst, Some(&border)).is_ok();
            }
            any
        }
    }

    /// The engine refused the helper texture this tick. True = keep waiting for a frame; false = gave up (logged, plain path from now on).
    fn miss(&mut self, what: &str) -> bool {
        self.aux_miss += 1;
        if self.aux_miss <= AUX_MISS_MAX { return true; }
        crate::app::log(&format!("{what}: the Media Engine never filled the helper texture, using the plain path"));
        self.aux_failed = true;
        false
    }

    fn aux(&mut self, gfx: &Gfx) -> Result<&mut Aux> {
        if self.aux.is_none() { self.aux = Some(Aux::new(gfx)?); }
        Ok(self.aux.as_mut().unwrap())
    }

    /// Ok(false) = the engine has no frame yet; Err = the GPU path itself failed.
    unsafe fn stretch(&mut self, gfx: &Gfx, eng: &IMFMediaEngine, bb: &ID3D11Texture2D, native: (u32, u32), dst: (i32, i32), border: &MFARGB) -> Result<bool> {
        let tex = self.aux(gfx)?.texture(gfx, native)?;
        let whole = RECT { left: 0, top: 0, right: native.0 as i32, bottom: native.1 as i32 };
        if eng.TransferVideoFrame(&tex, None, &whole, Some(border)).is_err() { return Ok(false); }
        self.aux(gfx)?.draw(&tex, bb, RECT { left: 0, top: 0, right: dst.0, bottom: dst.1 })?;
        Ok(true)
    }

    /// Paint the whole buffer with a blurred copy of the frame: the frame covering the buffer is copied small, then drawn large.
    unsafe fn blur_bg(&mut self, gfx: &Gfx, eng: &IMFMediaEngine, bb: &ID3D11Texture2D, native: (u32, u32), dst: (i32, i32), border: &MFARGB) -> Result<bool> {
        let Some(c) = clip(cover_rect(native, dst), dst) else { return Ok(true) };
        let small = ((dst.0 / BLUR_DOWN).max(2) as u32, (dst.1 / BLUR_DOWN).max(2) as u32);
        let tex = self.aux(gfx)?.texture(gfx, small)?;
        let src = MFVideoNormalizedRect { left: c.src[0], top: c.src[1], right: c.src[2], bottom: c.src[3] };
        let whole = RECT { left: 0, top: 0, right: small.0 as i32, bottom: small.1 as i32 };
        if eng.TransferVideoFrame(&tex, Some(&src), &whole, Some(border)).is_err() { return Ok(false); }
        self.aux(gfx)?.draw(&tex, bb, RECT { left: 0, top: 0, right: dst.0, bottom: dst.1 })?;
        Ok(true)
    }

    /// Fade to `v` (0..1) over 300 ms. A paused video has no engine: it starts at `v` when it resumes.
    pub fn set_volume(&mut self, v: f32) {
        if v == self.tgt { return; }
        (self.from, self.tgt, self.t0) = (self.vol, v, Instant::now());
        if self.eng.is_none() { self.vol = v; }
    }

    /// Called every frame while the video plays, so the fade needs no timer of its own.
    fn fade(&mut self) {
        if self.vol == self.tgt { return; }
        let k = (self.t0.elapsed().as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        self.vol = if k >= 1.0 { self.tgt } else { self.from + (self.tgt - self.from) * k };
        if let Some(e) = &self.eng { unsafe { let _ = e.SetVolume(self.vol as f64); let _ = e.SetMuted(self.vol <= 0.0); } }
    }

    /// `stop` (only meaningful with `paused`): the next resume starts from the beginning.
    pub fn set_paused(&mut self, paused: bool, stop: bool) {
        match (&self.eng, paused) {
            (Some(eng), true) => unsafe {
                self.pos = if stop { 0.0 } else { eng.GetCurrentTime() };
                crate::app::log(&format!("video {}: engine released at {:.1} s, resumes from {:.1} s", if stop { "stopped" } else { "paused" }, eng.GetCurrentTime(), self.pos));
                let _ = eng.Shutdown();
                self.eng = None;
                self.vol = self.tgt;
            },
            (None, true) if stop => self.pos = 0.0,
            (None, false) => match start(&self.mgr, &self.path, self.pos, self.vol) {
                Ok(e) => { crate::app::log(&format!("video resumed from {:.1} s at volume {:.2}", self.pos, self.vol)); self.eng = Some(e) }
                Err(e) => crate::app::log(&format!("resume video: {e}")),
            },
            _ => {}
        }
    }
}

impl Drop for HwPlayer {
    fn drop(&mut self) { if let Some(e) = &self.eng { unsafe { let _ = e.Shutdown(); } } }
}
