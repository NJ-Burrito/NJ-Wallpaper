//! The bubbles' face, NJ Sans (SIL OFL: assets/fonts), built into the program so it does not depend on what the PC has installed.
//! It lives outside `pet/` because loading it registers a font loader with DirectWrite, for this process only.
use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::DirectWrite::*;

pub const FAMILY: PCWSTR = w!("NJ Sans");
const FACES: [&[u8]; 3] = [include_bytes!("../assets/fonts/NJSans-Regular.ttf"), include_bytes!("../assets/fonts/NJSans-Medium.ttf"), include_bytes!("../assets/fonts/NJSans-Bold.ttf")];

/// A DirectWrite factory and a private font collection over `FACES`, made once per thread (the loader stays registered with it).
pub fn house_type() -> Result<(IDWriteFactory, Option<IDWriteFontCollection>)> {
    thread_local! { static TYPE: std::cell::OnceCell<(IDWriteFactory, Option<IDWriteFontCollection>)> = const { std::cell::OnceCell::new() }; }
    TYPE.with(|t| {
        if let Some(v) = t.get() { return Ok(v.clone()); }
        let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)? };
        let fonts = unsafe { collection(&dw) };
        if let Err(e) = &fonts { crate::app::log(&format!("NJ Sans not loaded, bubbles fall back to a system font: {e}")); }
        Ok(t.get_or_init(|| (dw, fonts.ok())).clone())
    })
}

unsafe fn collection(dw: &IDWriteFactory) -> Result<IDWriteFontCollection> {
    let f: IDWriteFactory5 = dw.cast()?;
    let loader = f.CreateInMemoryFontFileLoader()?;
    f.RegisterFontFileLoader(&loader)?;
    let set = f.CreateFontSetBuilder()?;
    for face in FACES {
        set.AddFontFile(&loader.CreateInMemoryFontFileReference(dw, face.as_ptr().cast(), face.len() as u32, None)?)?;
    }
    f.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
}

#[cfg(test)]
#[test]
fn the_bubble_face_ships_in_the_program() {
    let (_, fonts) = house_type().unwrap();
    let fonts = fonts.expect("the embedded faces load");
    unsafe {
        let (mut i, mut ok) = (0u32, BOOL(0));
        fonts.FindFamilyName(FAMILY, &mut i, &mut ok).unwrap();
        assert!(ok.as_bool(), "no NJ Sans family");
        let family = fonts.GetFontFamily(i).unwrap();
        for w in [DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_BOLD] {
            assert_eq!(family.GetFirstMatchingFont(w, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).unwrap().GetWeight(), w);
        }
    }
}
