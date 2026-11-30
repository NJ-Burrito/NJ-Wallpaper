pub mod still;
pub mod video_hw;
pub mod video_sw;

use crate::config::Fit;
use crate::gfx::Gfx;
use crate::surface::Surface;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{E_INVALIDARG, RECT};
use windows::Win32::Media::MediaFoundation::MFVideoNormalizedRect;

/// Where a `src`-sized picture lands in a `dst`-sized buffer. May extend past the buffer (Fill).
pub fn fit_rect(src: (u32, u32), dst: (i32, i32), fit: Fit) -> RECT {
    let (sw, sh) = (src.0 as f64, src.1 as f64);
    let (dw, dh) = (dst.0 as f64, dst.1 as f64);
    let (w, h) = match fit {
        Fit::Stretch => return RECT { left: 0, top: 0, right: dst.0, bottom: dst.1 },
        Fit::Center => (sw, sh),
        Fit::Fill => { let k = (dw / sw).max(dh / sh); (sw * k, sh * k) }
        Fit::Fit => { let k = (dw / sw).min(dh / sh); (sw * k, sh * k) }
    };
    let (w, h) = (w.round() as i32, h.round() as i32);
    let (l, t) = ((dst.0 - w) / 2, (dst.1 - h) / 2);
    RECT { left: l, top: t, right: l + w, bottom: t + h }
}

/// Clip a fit rect to the buffer: the part of the source to show (0..1) and where it goes.
pub fn visible(fit: RECT, dst: (i32, i32)) -> (MFVideoNormalizedRect, RECT) {
    let v = RECT { left: fit.left.max(0), top: fit.top.max(0), right: fit.right.min(dst.0), bottom: fit.bottom.min(dst.1) };
    let (fw, fh) = ((fit.right - fit.left) as f32, (fit.bottom - fit.top) as f32);
    let src = MFVideoNormalizedRect {
        left: (v.left - fit.left) as f32 / fw, top: (v.top - fit.top) as f32 / fh,
        right: (v.right - fit.left) as f32 / fw, bottom: (v.bottom - fit.top) as f32 / fh,
    };
    (src, v)
}

pub enum Content { Still, Video(Player) }

pub enum Player { Hw(video_hw::HwPlayer), Sw(video_sw::SwPlayer) }

impl Player {
    /// Draw the next frame if one is due. Returns true when the backbuffer changed.
    pub fn tick(&mut self, gfx: &Gfx, s: &Surface, fit: Fit) -> bool {
        match self {
            Player::Hw(p) => p.tick(s, fit),
            Player::Sw(p) => p.tick(gfx, s, fit),
        }
    }
    pub fn set_paused(&mut self, paused: bool, stop: bool) {
        if let Player::Hw(p) = self { p.set_paused(paused, stop) }
    }
    /// 0..1, faded. The no-GPU fallback has no sound.
    pub fn set_volume(&mut self, v: f32) {
        if let Player::Hw(p) = self { p.set_volume(v) }
    }
}

const STILL: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "tif", "tiff"];
const VIDEO: &[&str] = &["mp4", "webm", "mkv", "mov", "m4v", "wmv"];

pub fn kind(path: &Path) -> Option<&'static str> {
    let e = path.extension()?.to_str()?.to_ascii_lowercase();
    if STILL.contains(&e.as_str()) { Some("still") } else if VIDEO.contains(&e.as_str()) { Some("video") } else { None }
}

/// Open a wallpaper file onto a surface. Stills are drawn once here; videos return a player.
pub fn open(gfx: &Gfx, s: &Surface, path: &Path, fit: Fit) -> Result<Content> {
    if !path.is_file() { return Err(Error::new(E_INVALIDARG, "wallpaper file not found")); }
    match kind(path) {
        Some("still") => { still::draw(gfx, s, path, fit)?; Ok(Content::Still) }
        Some(_) => Ok(Content::Video(if gfx.is_warp() {
            Player::Sw(video_sw::SwPlayer::new(path)?)
        } else {
            Player::Hw(video_hw::HwPlayer::new(gfx, path)?)
        })),
        None => Err(Error::new(E_INVALIDARG, "unsupported wallpaper file type")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(l: i32, t: i32, rr: i32, b: i32) -> RECT { RECT { left: l, top: t, right: rr, bottom: b } }
    #[test]
    fn fit_rect_modes() {
        assert_eq!(fit_rect((1920, 1080), (1920, 1200), Fit::Fill), r(-106, 0, 2027, 1200));
        assert_eq!(fit_rect((1920, 1080), (1920, 1200), Fit::Fit), r(0, 60, 1920, 1140));
        assert_eq!(fit_rect((1920, 1080), (1920, 1200), Fit::Stretch), r(0, 0, 1920, 1200));
        assert_eq!(fit_rect((1280, 720), (1920, 1200), Fit::Center), r(320, 240, 1600, 960));
    }
    #[test]
    fn visible_crops_fill() {
        let (src, dst) = visible(r(-106, 0, 2027, 1200), (1920, 1200));
        assert_eq!(dst, r(0, 0, 1920, 1200));
        assert!((src.left - 106.0 / 2133.0).abs() < 1e-6 && (src.right - 2026.0 / 2133.0).abs() < 1e-6);
        assert_eq!((src.top, src.bottom), (0.0, 1.0));
    }
    #[test]
    fn kind_by_extension() {
        assert_eq!(kind(Path::new("a.MP4")), Some("video"));
        assert_eq!(kind(Path::new("a.jpeg")), Some("still"));
        assert_eq!(kind(Path::new("a.txt")), None);
    }
}
