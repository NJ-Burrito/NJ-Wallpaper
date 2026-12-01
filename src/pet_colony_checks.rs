//! The colony's colour variants as the painter really draws them: every animal in its three slots side by side (the main pet's own
//! colours, the brighter and kinder second, the dimmer and grumpier third), plus the numbers that say the variants differ and stay readable.
//! Renders `measurements/ui/r5-colony-<tag>.png` for a look by eye (`NJW_COLONY_TAG` names the tag, "after" by default).
use crate::pet::brain::{Anim, Face, Feel, Pose, SPECIES};

#[test]
fn render_colony_sheet() {
    use crate::gfx::Gfx;
    use windows::core::*;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1500u32, 1180u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let mut rtv = None;
        gfx.device.CreateRenderTargetView(&tex, None, Some(&mut rtv)).unwrap();
        gfx.ctx.ClearRenderTargetView(&rtv.unwrap(), &[0.16, 0.30, 0.45, 1.0]);
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let k = 1.25f32;
        // one row per animal: the three slots, each twice (a plain idle pose and the mood its personality leans to)
        for (row, sp) in SPECIES.into_iter().enumerate() {
            let y = 150.0 + row as f32 * 285.0;
            let poses: Vec<Pose> = (0..6usize).map(|n| {
                let slot = n / 2;
                let mood = n % 2 == 1;
                let (face, feel) = if !mood { (Face::Plain, Feel::Content) } else { match slot { 0 => (Face::Sated, Feel::Content), 1 => (Face::Happy, Feel::Happy), _ => (Face::Annoyed, Feel::Annoyed) } };
                Pose { x: 120.0 + n as f32 * 245.0, y, scale: 1.45, face, feel, fx: 0.9, slot: slot as u8, anim: Anim::Idle,
                    heading: std::f32::consts::FRAC_PI_2, look: Some((0.4, 0.5)), ..Pose::at_rest(sp) }
            }).collect();
            painter.draw(&tex, &poses, k, (w as f32, h as f32), false).expect("draw");
        }
        let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
        let mut st = None;
        gfx.device.CreateTexture2D(&sd, None, Some(&mut st)).unwrap();
        let st = st.unwrap();
        gfx.ctx.CopyResource(&st, &tex);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
        let px = std::slice::from_raw_parts(map.pData as *const u8, (map.RowPitch * h) as usize).to_vec();
        gfx.ctx.Unmap(&st, 0);
        let stride = map.RowPitch as usize;
        let tag = std::env::var("NJW_COLONY_TAG").unwrap_or_else(|_| "after".into());
        // the mean luminance and hue of the painted pixels of each variant (pixels that are not the background): dimmer < main < brighter
        let bg = [115i32, 77, 41];
        for (row, sp) in SPECIES.into_iter().enumerate() {
            let mut lum = [0.0f32; 3];
            for slot in 0..3usize {
                let (x0, x1) = ((120 + slot * 490 - 100) as usize, (120 + slot * 490 + 380) as usize);
                let (y0, y1) = ((150.0 + row as f32 * 285.0) as usize - 120, (150.0 + row as f32 * 285.0) as usize + 100);
                let (mut sum, mut n) = (0.0f32, 0u32);
                for y in y0..y1 { for x in x0..x1.min(w as usize) {
                    let p = &px[y * stride + x * 4..y * stride + x * 4 + 4];
                    if (p[0] as i32 - bg[0]).abs() + (p[1] as i32 - bg[1]).abs() + (p[2] as i32 - bg[2]).abs() > 90 { sum += 0.2126 * p[2] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[0] as f32; n += 1; }
                } }
                assert!(n > 4_000, "{sp:?} slot {slot}: almost nothing drawn ({n} px)");
                lum[slot] = sum / n as f32;
            }
            println!("{sp:?} mean luminance per slot: {lum:?}");
            if tag != "before" { assert!(lum[2] < lum[0] && lum[0] < lum[1], "{sp:?}: dimmer < main < brighter, got {lum:?}"); }
        }
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(format!("r5-colony-{tag}.png"));
        let _ = std::fs::create_dir_all(out.parent().unwrap());
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let stream = wic.CreateStream().unwrap();
        stream.InitializeFromFilename(&HSTRING::from(out.as_os_str()), GENERIC_WRITE.0).unwrap();
        let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap();
        enc.Initialize(&stream, WICBitmapEncoderNoCache).unwrap();
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).unwrap();
        let frame = frame.unwrap();
        frame.Initialize(None).unwrap();
        frame.SetSize(w, h).unwrap();
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt).unwrap();
        frame.WritePixels(h, map.RowPitch, &px).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("colony sheet: {}", out.display());
    }
}
