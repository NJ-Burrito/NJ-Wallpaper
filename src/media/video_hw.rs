//! Hardware video: Media Engine decodes and converts colour on the GPU (spike 2026-11-29: <1 % CPU).
use super::{fit_rect, visible};
use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::Path;
use windows::core::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;

#[implement(IMFMediaEngineNotify)]
struct Notify;
impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _p1: usize, p2: u32) -> Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { eprintln!("video error hr=0x{p2:08x}"); }
        Ok(())
    }
}

pub struct HwPlayer { eng: IMFMediaEngine, paused: bool }

impl HwPlayer {
    pub fn new(gfx: &Gfx, path: &Path) -> Result<HwPlayer> {
        unsafe {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 3)?;
            let attrs: IMFAttributes = attrs.unwrap();
            let notify: IMFMediaEngineNotify = Notify.into();
            attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, gfx.dxgi_manager.as_ref().unwrap())?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attrs.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let cf: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let eng = cf.CreateInstance(0, &attrs)?;
            eng.SetMuted(true)?;
            eng.SetLoop(true)?;
            eng.SetSource(&BSTR::from(path.to_string_lossy().as_ref()))?;
            eng.Play()?;
            Ok(HwPlayer { eng, paused: false })
        }
    }

    pub fn tick(&mut self, s: &Surface, fit: Fit) -> bool {
        if self.paused { return false; }
        unsafe {
            if self.eng.OnVideoStreamTick().is_err() { return false; }
            let (mut w, mut h) = (0u32, 0u32);
            if self.eng.GetNativeVideoSize(Some(&mut w), Some(&mut h)).is_err() || w == 0 { return false; }
            // shortcut: Media Engine keeps aspect, so Stretch shows as Fit for video; add a shader pass if wanted.
            let (src, dst) = visible(fit_rect((w, h), s.size, fit), s.size);
            let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
            let Ok(bb) = s.backbuffer() else { return false };
            // 0xC00D4E26 before the first sample is queued: just no frame yet.
            self.eng.TransferVideoFrame(&bb, Some(&src), &dst, Some(&black)).is_ok()
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused == self.paused { return; }
        self.paused = paused;
        unsafe { let _ = if paused { self.eng.Pause() } else { self.eng.Play() }; }
    }
}

impl Drop for HwPlayer {
    fn drop(&mut self) { unsafe { let _ = self.eng.Shutdown(); } }
}
