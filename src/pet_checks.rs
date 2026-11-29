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

/// Renders a few frog poses to target/frog-preview.png for a look by eye.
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
        let (w, h) = (900u32, 300u32);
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
        let base = Pose { x: 0.0, y: 270.0, lift: 0.0, face: 1.0, look: Some((0.6, -0.3)), tongue: None, bubble: None, zz: false, cap: false, dig: false, fly: None };
        let poses = [
            Pose { x: 110.0, bubble: Some("I'll call you ThisFrog".into()), ..base.clone() },
            Pose { x: 330.0, lift: 18.0, tongue: Some((430.0, 160.0)), look: Some((0.8, -0.5)), ..base.clone() },
            Pose { x: 560.0, look: None, zz: true, cap: true, ..base.clone() },
            Pose { x: 780.0, bubble: Some("سأسميك «ضفدعي»".into()), fly: Some((850.0, 140.0)), dig: true, ..base.clone() },
        ];
        for (n, p) in poses.iter().enumerate() {
            painter.draw(&tex, p, k, (w as f32, h as f32), n == 3).expect("draw");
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
        // something green was drawn
        let greenish = px.chunks(4).filter(|c| c[1] > 150 && c[0] < 120 && c[2] < 140).count();
        assert!(greenish > 2000, "no frog pixels: {greenish}");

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
