//! Thumbnails from the Windows shell (so videos need no decoder here), cached as PNG, sent to the page as data URLs.
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::{E_FAIL, GENERIC_WRITE, HWND, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

pub fn cache_dir() -> PathBuf { crate::install::dir().join("thumbs") }

fn cache_file(dir: &Path, src: &Path) -> Option<PathBuf> {
    let m = std::fs::metadata(src).ok()?;
    let secs = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (src.to_string_lossy().to_lowercase(), secs, m.len()).hash(&mut h);
    Some(dir.join(format!("{:016x}.png", h.finish())))
}

/// PNG data URL of `src`'s thumbnail, from the cache when present. None = no thumbnail available.
pub fn data_url(dir: &Path, src: &Path) -> Option<String> {
    let cf = cache_file(dir, src)?;
    if !cf.is_file() {
        let _ = std::fs::create_dir_all(dir);
        let tmp = cf.with_extension("tmp");
        let ok = unsafe { shell_bitmap(src).and_then(|b| { let r = save_png(b, &tmp); let _ = DeleteObject(b); r }) };
        if ok.is_err() || std::fs::rename(&tmp, &cf).is_err() { let _ = std::fs::remove_file(&tmp); return None; }
    }
    Some(format!("data:image/png;base64,{}", base64(&std::fs::read(cf).ok()?)))
}

unsafe fn shell_bitmap(src: &Path) -> Result<HBITMAP> {
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(src.as_os_str()), None)?;
    f.GetImage(SIZE { cx: 256, cy: 144 }, SIIGBF_BIGGERSIZEOK | SIIGBF_THUMBNAILONLY)
}

unsafe fn save_png(bmp: HBITMAP, dest: &Path) -> Result<()> {
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let src = wic.CreateBitmapFromHBITMAP(bmp, None, WICBitmapIgnoreAlpha)?;
    let (mut w, mut h) = (0u32, 0u32);
    src.GetSize(&mut w, &mut h)?;
    let stream = wic.CreateStream()?;
    stream.InitializeFromFilename(&HSTRING::from(dest.as_os_str()), GENERIC_WRITE.0)?;
    let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let (mut frame, mut props) = (None, None);
    enc.CreateNewFrame(&mut frame, &mut props)?;
    let frame = frame.ok_or_else(|| Error::from(E_FAIL))?;
    frame.Initialize(props.as_ref())?;
    frame.SetSize(w, h)?;
    let mut pf = GUID_WICPixelFormat32bppBGR;
    frame.SetPixelFormat(&mut pf)?;
    frame.WriteSource(&src, std::ptr::null())?;
    frame.Commit()?;
    enc.Commit()
}

/// Dev/test only: save a picture of a window (used for the measurement screenshots).
pub fn shot_window(hwnd: HWND, dest: &Path) -> Result<()> {
    unsafe {
        let mut r = Default::default();
        GetWindowRect(hwnd, &mut r)?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp);
        let _ = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)); // 2 = PW_RENDERFULLCONTENT (captures WebView2)
        SelectObject(dc, old);
        let res = save_png(bmp, dest);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        res
    }
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() / 3 * 4 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    /// Real shell thumbnail of a real library picture, then served from the cache.
    #[test]
    fn thumbnail_of_a_picture_is_cached() {
        let pics = PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join("Pictures").join("NJ-Wallpaper").join("Meadow.jpg");
        if !pics.is_file() { return; } // machine without the sample library
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let dir = std::env::temp_dir().join(format!("njw-thumbs-{}", std::process::id()));
        let a = data_url(&dir, &pics).expect("thumbnail");
        assert!(a.starts_with("data:image/png;base64,iVBOR") && a.len() > 2000);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(data_url(&dir, &pics).unwrap(), a);
    }
}
