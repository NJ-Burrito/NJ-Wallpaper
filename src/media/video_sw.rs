//! No-GPU fallback: Source Reader decodes on the CPU to RGB32; frames are scaled (nearest) into the buffer.
use super::fit::{layout, FitOpts};
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::Media::MediaFoundation::*;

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
    // shortcut: no blur here (no GPU, no shader): a letterbox gets the chosen colour; upgrade with a box blur if the fallback matters.
    pub fn tick(&mut self, gfx: &Gfx, s: &Surface, o: &FitOpts) -> bool {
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
            compose(src, self.size, s.size, o, &mut self.buf);
            let _ = mb.Unlock();
            s.blit(gfx, RECT { left: 0, top: 0, right: s.size.0, bottom: s.size.1 }, &self.buf, (s.size.0 * 4) as u32).is_ok()
        }
    }
}

/// A buffer-sized BGRA image of one RGB32 frame: the background colour, then every placement (nearest sampling).
pub fn compose(frame: &[u8], size: (u32, u32), dst: (i32, i32), o: &FitOpts, out: &mut Vec<u8>) {
    let (bw, bh) = (dst.0.max(1) as usize, dst.1.max(1) as usize);
    out.resize(bw * bh * 4, 0);
    for px in out.chunks_exact_mut(4) { px.copy_from_slice(&[o.bg[2], o.bg[1], o.bg[0], 255]); }
    let (sw, sh) = (size.0 as usize, size.1 as usize);
    if frame.len() < sw * sh * 4 { return; }
    for p in layout(size, dst, o) {
        let (fw, fh) = ((p.full.right - p.full.left) as usize, (p.full.bottom - p.full.top) as usize);
        for y in p.dst.top..p.dst.bottom {
            let sy = (((y - p.full.top) as usize) * sh / fh).min(sh - 1);
            for x in p.dst.left..p.dst.right {
                let sx = (((x - p.full.left) as usize) * sw / fw).min(sw - 1);
                let (si, di) = ((sy * sw + sx) * 4, (y as usize * bw + x as usize) * 4);
                out[di..di + 3].copy_from_slice(&frame[si..si + 3]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Anchor, Fit};

    /// 4 x 2 frame in RGB32 byte order (B, G, R, x): left half red, right half blue.
    fn frame() -> Vec<u8> { (0..8).flat_map(|i| if i % 4 < 2 { [0, 0, 255, 0] } else { [255, 0, 0, 0] }).collect() }
    fn px(b: &[u8], w: usize, x: usize, y: usize) -> [u8; 3] { let i = (y * w + x) * 4; [b[i + 2], b[i + 1], b[i]] }

    #[test]
    fn every_mode_lands_where_the_layout_says() {
        let mut b = Vec::new();
        compose(&frame(), (4, 2), (8, 8), &FitOpts { bg: [0, 200, 0], ..FitOpts::plain(Fit::Fit) }, &mut b);
        assert_eq!((px(&b, 8, 4, 0), px(&b, 8, 1, 4), px(&b, 8, 6, 4)), ([0, 200, 0], [255, 0, 0], [0, 0, 255]));
        compose(&frame(), (4, 2), (8, 8), &FitOpts::plain(Fit::Stretch), &mut b);
        assert_eq!((px(&b, 8, 1, 0), px(&b, 8, 6, 7)), ([255, 0, 0], [0, 0, 255]));
        compose(&frame(), (4, 2), (8, 8), &FitOpts { anchor: Anchor::TopLeft, ..FitOpts::plain(Fit::Tile) }, &mut b);
        assert_eq!((px(&b, 8, 0, 0), px(&b, 8, 3, 1), px(&b, 8, 4, 2), px(&b, 8, 7, 7)), ([255, 0, 0], [0, 0, 255], [255, 0, 0], [0, 0, 255]));
        compose(&frame(), (4, 2), (8, 8), &FitOpts { zoom: 300, anchor: Anchor::Left, ..FitOpts::plain(Fit::Fill) }, &mut b);
        assert_eq!((px(&b, 8, 0, 0), px(&b, 8, 7, 7)), ([255, 0, 0], [255, 0, 0]));
        // a frame that is shorter than its size says (a torn sample) draws the background, not garbage or a panic
        compose(&frame()[..10], (4, 2), (8, 8), &FitOpts { bg: [1, 2, 3], ..FitOpts::plain(Fit::Fill) }, &mut b);
        assert_eq!(px(&b, 8, 3, 3), [1, 2, 3]);
    }
}
