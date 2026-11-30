//! The cricket as the painter really draws it, at all eight headings: pupils and lids on the painted eyes, the mouth, the night cap,
//! the leaf in its jaws against the loose leaf it is after, the shadow. Renders a contact sheet for a look by eye (a PNG in the
//! temp folder, or where `NJW_CRICKET_LIVE_OUT` says) and checks that every row holds a real drawing.
use crate::pet::brain::{Anim, Eating, Face, Pose, Species};

#[test]
fn render_cricket_live() {
    use crate::gfx::Gfx;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::Foundation::GENERIC_WRITE;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (cw, w, h) = (170.0f32, 8 * 170u32, 8 * 170u32);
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
        let sp = Species::Cricket;
        // one row per thing to look at; the 8 columns are the 8 sprite headings (heading 0 = right, art column = heading + 90 degrees)
        let mut poses = Vec::new();
        for row in 0..8usize { for col in 0..8usize {
            let heading = (col as f32 * 45.0 - 90.0).to_radians();
            let (x, y) = (col as f32 * cw + cw / 2.0, row as f32 * cw + cw / 2.0);
            let food = (x + heading.cos() * 55.0, y + heading.sin() * 55.0); // where the cricket's bite reaches
            let base = Pose { x, y, heading, ..Pose::at_rest(sp) };
            poses.push(match row {
                0 => Pose { look: Some((0.7, -0.3)), ..base },
                1 => Pose { look: Some((0.0, 0.0)), face: Face::Surprised, ..base },
                2 => Pose { look: None, cap: true, face: Face::Happy, zz: false, ..base },
                3 => Pose { look: Some((-0.6, 0.4)), face: Face::Angry, ..base },
                // it has just arrived at the leaf: the loose leaf is where the bite will be
                4 => Pose { fly: Some(food), ..base },
                // eating: the painted leaf in the jaws, the loose one no longer drawn; both bite frames
                5 => Pose { anim: Anim::Eat(sp.eat_kind()), t: 0.1, eat: Some(Eating { kind: sp.eat_kind(), t: 0.1, target: food }), fly: Some(food), ..base },
                6 => Pose { anim: Anim::Eat(sp.eat_kind()), t: 0.3, eat: Some(Eating { kind: sp.eat_kind(), t: 0.3, target: food }), fly: Some(food), ..base },
                // the bubble over the leaf in its jaws
                _ => Pose { anim: Anim::Eat(sp.eat_kind()), t: 0.1, eat: Some(Eating { kind: sp.eat_kind(), t: 0.1, target: food }), fly: Some(food),
                    bubble: Some(crate::pet::brain::line(crate::pet::brain::Line::Yum, false, sp).into()), ..base },
            });
        } }
        painter.draw(&tex, &poses, k, (w as f32, h as f32), false).expect("draw");

        let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
        let mut st = None;
        gfx.device.CreateTexture2D(&sd, None, Some(&mut st)).unwrap();
        let st = st.unwrap();
        gfx.ctx.CopyResource(&st, &tex);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
        let px = std::slice::from_raw_parts(map.pData as *const u8, (map.RowPitch * h) as usize).to_vec();
        gfx.ctx.Unmap(&st, 0);
        // every row holds eight real drawings (BGRA, the clear colour is 115, 77, 41)
        let stride = map.RowPitch as usize;
        for row in 0..8usize {
            for col in 0..8usize {
                let mut n = 0;
                for y in row * 170..(row + 1) * 170 { for x in col * 170..(col + 1) * 170 {
                    let c = &px[y * stride + x * 4..y * stride + x * 4 + 3];
                    if (c[0] as i32 - 115).abs() + (c[1] as i32 - 77).abs() + (c[2] as i32 - 41).abs() > 90 { n += 1; }
                } }
                assert!(n > 1500, "row {row} column {col}: too little of the cricket drawn: {n} pixels");
            }
        }

        let out = std::env::var_os("NJW_CRICKET_LIVE_OUT").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("njw-cricket-live.png"));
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
        println!("live cricket: {}", out.display());
    }
}
