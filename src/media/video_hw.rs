//! Hardware video: Media Engine decodes and converts colour on the GPU (spike 2026-11-29: <1 % CPU).
//! While paused the engine is shut down (its ~75 MB of decoder surfaces freed); the last frame
//! stays on screen, and playback resumes from the same position.
use super::{fit_rect, visible};
use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::{Path, PathBuf};
use windows::core::*;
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

pub struct HwPlayer { eng: Option<IMFMediaEngine>, mgr: IMFDXGIDeviceManager, path: PathBuf, pos: f64 }

fn start(mgr: &IMFDXGIDeviceManager, path: &Path, pos: f64) -> Result<IMFMediaEngine> {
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
        eng.SetMuted(true)?;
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
        let eng = start(&mgr, path, 0.0)?;
        Ok(HwPlayer { eng: Some(eng), mgr, path: path.to_path_buf(), pos: 0.0 })
    }

    pub fn tick(&mut self, s: &Surface, fit: Fit) -> bool {
        let Some(eng) = &self.eng else { return false };
        unsafe {
            if eng.OnVideoStreamTick().is_err() { return false; }
            let (mut w, mut h) = (0u32, 0u32);
            if eng.GetNativeVideoSize(Some(&mut w), Some(&mut h)).is_err() || w == 0 { return false; }
            // shortcut: Media Engine keeps aspect, so Stretch shows as Fit for video; add a shader pass if wanted.
            let (src, dst) = visible(fit_rect((w, h), s.size, fit), s.size);
            let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
            let Ok(bb) = s.backbuffer() else { return false };
            // 0xC00D4E26 before the first sample is queued: just no frame yet.
            eng.TransferVideoFrame(&bb, Some(&src), &dst, Some(&black)).is_ok()
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        match (&self.eng, paused) {
            (Some(eng), true) => unsafe {
                self.pos = eng.GetCurrentTime();
                let _ = eng.Shutdown();
                self.eng = None;
            },
            (None, false) => match start(&self.mgr, &self.path, self.pos) {
                Ok(e) => self.eng = Some(e),
                Err(e) => crate::app::log(&format!("resume video: {e}")),
            },
            _ => {}
        }
    }
}

impl Drop for HwPlayer {
    fn drop(&mut self) { if let Some(e) = &self.eng { unsafe { let _ = e.Shutdown(); } } }
}
