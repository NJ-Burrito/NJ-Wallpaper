//! Checks on the pet that must live outside `src/pet/`: the no-write gate (so its own patterns
//! don't match themselves) and a rendered preview (which writes a PNG).
use crate::pet::brain::Pose;

/// The frog is pretend-only: its module must never write, move, rename or delete anything,
/// touch the registry, or reposition icons.
#[test]
fn pet_module_has_no_writes() {
    let sources = [
        ("mod.rs", include_str!("pet/mod.rs")),
        ("icons.rs", include_str!("pet/icons.rs")),
        ("brain.rs", include_str!("pet/brain.rs")),
        ("draw.rs", include_str!("pet/draw.rs")),
        ("host.rs", include_str!("pet/host.rs")),
    ];
    let banned = ["fs::write", "fs::remove", "fs::rename", "fs::create", "fs::copy", "File::create", "OpenOptions",
        "Reg", "SHFileOperation", "IFileOperation", "SHEmptyRecycleBin", "SelectAndPositionItem", "MoveFile", "DeleteFile",
        "CopyFile", "SetItemPosition", "LVM_SETITEMPOSITION"];
    for (name, src) in sources {
        for b in banned {
            assert!(!src.contains(b), "src/pet/{name} contains `{b}`: the frog must not change anything");
        }
    }
}

/// Renders every animal in six poses to target/frog-preview.png for a look by eye.
#[test]
fn render_preview() {
    use crate::gfx::Gfx;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1320u32, 760u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let mut rtv = None;
        gfx.device.CreateRenderTargetView(&tex, None, Some(&mut rtv)).unwrap();
        gfx.ctx.ClearRenderTargetView(&rtv.unwrap(), &[0.16, 0.30, 0.45, 1.0]);

        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let k = 1.25;
        use crate::pet::brain::Species;
        use std::f32::consts::PI;
        // one row per animal: sitting, crouched, mid-leap, seen from behind, asleep, towards the viewer
        for (row, sp) in [Species::Frog, Species::Penguin, Species::Lizard, Species::Cricket].into_iter().enumerate() {
            let y = 160.0 + row as f32 * 180.0;
            let base = Pose { species: sp, x: 0.0, y, lift: 0.0, heading: 0.5, squash: 0.0, legs: 0.0, cycle: 1.0, look: Some((0.6, 0.3)),
                tongue: None, bubble: None, zz: false, cap: false, dig: false, fly: None };
            let poses = [
                Pose { x: 120.0, bubble: Some(crate::pet::brain::naming("This PC", &crate::pet::icons::Kind::ThisPc, false, sp)), ..base.clone() },
                Pose { x: 330.0, squash: -0.22, heading: 0.0, ..base.clone() },
                Pose { x: 540.0, lift: 36.0, squash: 0.2, legs: 0.9, heading: 0.0, tongue: (sp == Species::Frog).then_some((650.0, y - 90.0)), ..base.clone() },
                Pose { x: 760.0, heading: -PI / 2.0, look: Some((0.0, -0.8)), cycle: 2.6, ..base.clone() },
                Pose { x: 960.0, heading: -2.4, look: None, zz: true, cap: true, ..base.clone() },
                Pose { x: 1180.0, heading: PI / 2.0, look: Some((0.0, 0.6)), bubble: Some(crate::pet::brain::sound(sp, true).into()), dig: true, ..base.clone() },
            ];
            for (n, p) in poses.iter().enumerate() {
                painter.draw(&tex, p, k, (w as f32, h as f32), n == 5).expect("draw");
            }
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
        // every animal's row holds a real drawing: plenty of pixels that are not the background (BGRA)
        let stride = map.RowPitch as usize;
        for (row, name) in ["frog", "penguin", "lizard", "cricket"].into_iter().enumerate() {
            let band = &px[(40 + row * 180) * stride..(220 + row * 180) * stride];
            let n = band.chunks(4).filter(|c| (c[0] as i32 - 115).abs() + (c[1] as i32 - 77).abs() + (c[2] as i32 - 41).abs() > 90).count();
            assert!(n > 12_000, "too little of the {name} drawn: {n} pixels");
        }

        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("frog-preview.png");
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
        println!("preview: {}", out.display());
    }
}

use windows::Win32::Foundation::GENERIC_WRITE;
