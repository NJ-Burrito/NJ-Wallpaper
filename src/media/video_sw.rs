//! No-GPU fallback: Source Reader decodes on the CPU to RGB32; frames are scaled (nearest) into the buffer.
use super::{fit_rect, visible};
use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::Path;
use windows::core::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Variant::*;

pub struct SwPlayer { reader: IMFSourceReader, size: (u32, u32), buf: Vec<u8> }

const VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

impl SwPlayer {
    pub fn new(path: &Path) -> Result<SwPlayer> {
        unsafe {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 1)?;
            let attrs: IMFAttributes = attrs.unwrap();
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(VIDEO_STREAM, None, &mt)?;
            let cur = reader.GetCurrentMediaType(VIDEO_STREAM)?;
            let packed = cur.GetUINT64(&MF_MT_FRAME_SIZE)?;
            Ok(SwPlayer { reader, size: ((packed >> 32) as u32, packed as u32), buf: Vec::new() })
        }
    }

    // shortcut: one decoded frame per app tick (no timestamp pacing); fine for the Low-preset fallback.
    pub fn tick(&mut self, gfx: &Gfx, s: &Surface, fit: Fit) -> bool {
        unsafe {
            let (mut flags, mut sample) = (0u32, None);
            if self.reader.ReadSample(VIDEO_STREAM, 0, None, Some(&mut flags), None, Some(&mut sample)).is_err() { return false; }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                let zero = PROPVARIANT::from(0i64);
                let _ = self.reader.SetCurrentPosition(&GUID::zeroed(), &zero);
                return false;
            }
            let Some(sample) = sample else { return false };
            let Ok(mb) = sample.ConvertToContiguousBuffer() else { return false };
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            if mb.Lock(&mut p, None, Some(&mut len)).is_err() { return false; }
            let src = std::slice::from_raw_parts(p, len as usize);
            let fr = fit_rect(self.size, s.size, fit);
            let (_, dst) = visible(fr, s.size);
            let (vw, vh) = ((dst.right - dst.left) as usize, (dst.bottom - dst.top) as usize);
            let (fw, fh) = ((fr.right - fr.left) as usize, (fr.bottom - fr.top) as usize);
            let (sw, sh) = (self.size.0 as usize, self.size.1 as usize);
            self.buf.resize(vw * vh * 4, 0);
            for y in 0..vh {
                let sy = ((y + (dst.top - fr.top) as usize) * sh / fh).min(sh - 1);
                for x in 0..vw {
                    let sx = ((x + (dst.left - fr.left) as usize) * sw / fw).min(sw - 1);
                    let si = (sy * sw + sx) * 4;
                    let di = (y * vw + x) * 4;
                    self.buf[di..di + 3].copy_from_slice(&src[si..si + 3]);
                    self.buf[di + 3] = 255;
                }
            }
            let _ = mb.Unlock();
            s.blit(gfx, dst, &self.buf, (vw * 4) as u32).is_ok()
        }
    }
}
