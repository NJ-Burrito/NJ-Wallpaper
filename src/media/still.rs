//! Still images: WIC decodes and scales once on the CPU; the result is copied into the buffer.
use super::{fit_rect, visible};
use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{GENERIC_READ, RECT};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

pub fn draw(gfx: &Gfx, s: &Surface, path: &Path, fit: Fit) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let dec = wic.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h)?;
        let fr = fit_rect((w, h), s.size, fit);
        let (fw, fh) = ((fr.right - fr.left) as u32, (fr.bottom - fr.top) as u32);
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&conv, fw, fh, WICBitmapInterpolationModeHighQualityCubic)?;
        let (_, dst) = visible(fr, s.size);
        let (vw, vh) = ((dst.right - dst.left) as u32, (dst.bottom - dst.top) as u32);
        let crop = WICRect { X: dst.left - fr.left, Y: dst.top - fr.top, Width: vw as i32, Height: vh as i32 };
        let stride = vw * 4;
        let mut px = vec![0u8; (stride * vh) as usize];
        scaler.CopyPixels(&crop, stride, &mut px)?;
        s.clear(gfx)?;
        // the caller presents (after keeping a copy for the frog)
        s.blit(gfx, RECT { left: dst.left, top: dst.top, right: dst.right, bottom: dst.bottom }, &px, stride)
    }
}
