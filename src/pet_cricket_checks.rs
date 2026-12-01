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

/// Round 5 review sheet (Nader 2026-12-01): the chirp frames, the sleeping pose, every mood and the marker, drawn offscreen with the real painter
/// to `measurements/ui/r5-cricket-<tag>.png` (`NJW_R5_TAG`, default "after"). A look-by-eye sheet; it checks only that every cell holds a cricket.
#[test]
fn render_cricket_r5_sheet() {
    use crate::pet::brain::{Gear, Feel};
    use crate::pet::draw::Scene;
    let tag = std::env::var("NJW_R5_TAG").unwrap_or_else(|_| "after".into());
    let (k, cw) = (2.0f32, 280.0f32);
    let faces = [Face::Happy, Face::Annoyed, Face::Angry, Face::Hungry, Face::Surprised, Face::Resigned, Face::Dizzy, Face::Plain];
    let mut poses = Vec::new();
    for col in 0..8usize {
        let x = col as f32 * cw + cw / 2.0;
        let at = |row: usize| (x, row as f32 * cw + 190.0);
        let up = -std::f32::consts::FRAC_PI_2;
        // row 0: the chirp over a third of a second (four frames), then at the other headings
        let (cx, cy) = at(0);
        let (heading, t) = if col < 4 { (up, col as f32 * 0.035) } else { ((col as f32 - 4.0) * 0.9 - 0.4, 0.07) };
        poses.push(Pose { x: cx, y: cy, heading, anim: Anim::Chirp, t, fx: t, ..Pose::at_rest(Species::Cricket) });
        // row 1: asleep, at four headings, cap on and eyes shut (and awake at rest for the next four, for the comparison)
        let (cx, cy) = at(1);
        poses.push(if col < 4 { Pose { x: cx, y: cy, heading: up + col as f32 * 1.1, zz: true, cap: true, look: None, ..Pose::at_rest(Species::Cricket) } }
            else { Pose { x: cx, y: cy, heading: up + (col as f32 - 4.0) * 1.1, ..Pose::at_rest(Species::Cricket) } });
        // row 2: every mood, looking at the viewer's right
        let (cx, cy) = at(2);
        poses.push(Pose { x: cx, y: cy, heading: up + 0.5, face: faces[col], feel: Feel::Content, fx: 0.7, look: Some((0.7, -0.2)), ..Pose::at_rest(Species::Cricket) });
        // row 3: holding the marker, the pen's tip 46 units ahead and 15 to the left (as the brain stands it; one to the right, one near the middle), eyes on the pen, with its focus face
        let (cx, cy) = at(3);
        let (ang, off) = [(up, -14.0f32), (up, -8.0), (up, 15.0), (0.0, -15.0), (std::f32::consts::PI, -15.0), (up + 0.6, -15.0), (up - 0.6, -15.0), (std::f32::consts::FRAC_PI_2, -15.0)][col];
        let tip = (cx + ang.cos() * 46.0 * k - ang.sin() * off * k, cy + ang.sin() * 46.0 * k + ang.cos() * off * k);
        poses.push(Pose { x: cx, y: cy, heading: ang, fx: 0.3 + col as f32 * 0.17, gear: Some(Gear::Marker { tip, color: 0x3A7BD5 }), look: Some((0.0, -0.5)), ..Pose::at_rest(Species::Cricket) });
    }
    let size = (2250.0, 1180.0);
    let tools = crate::pet::tools::Tools::default();
    let raw = crate::pet_checks::render_png(&format!("r5-cricket-{tag}.png"), (2250, 1180), [40, 70, 110], &[], &|painter, tex| {
        painter.draw_scene(tex, &Scene { poses: &poses, nest: None, colony: &[], tools: &tools, items: &[] }, k, size, false, None).unwrap();
    });
    for (i, p) in poses.iter().enumerate() {
        let (x, y) = (p.x as usize, p.y as usize);
        let n = crate::pet_checks::painted_in(&raw, 2250, (x - 60, y - 60, x + 60, y + 60));
        assert!(n > 800, "pose {i}: no cricket at ({x}, {y})");
    }
}

/// Round 6 review sheet (Nader 2026-12-01): the pen and the net as the real painter draws them, at real size (k = 1.25), with the target at
/// growing distances from the body (the old pen and net stretched to reach it). Saved to `measurements/ui/r6-cricket-<tag>.png`
/// (`NJW_R6_TAG`, default "after"); row 0 the pen (heading up, tip 30..140 ahead), row 1 the net (heading right, prey 40..150 away).
#[test]
fn render_cricket_r6_sheet() {
    use crate::pet::brain::{Gear, Lure};
    use crate::pet::draw::Scene;
    let tag = std::env::var("NJW_R6_TAG").unwrap_or_else(|_| "after".into());
    let (k, cw) = (1.25f32, 240.0f32);
    let up = -std::f32::consts::FRAC_PI_2;
    let mut poses = Vec::new();
    for col in 0..8usize {
        let x = col as f32 * cw + cw / 2.0;
        let ahead = [30.0f32, 46.0, 60.0, 75.0, 90.0, 110.0, 130.0, 150.0][col] * k;
        let (cx, cy) = (x, 200.0);
        poses.push(Pose { x: cx, y: cy, heading: up, fx: 0.3, gear: Some(Gear::Marker { tip: (cx - 15.0 * k, cy - ahead), color: 0x3A7BD5 }), look: Some((0.0, -0.5)), ..Pose::at_rest(Species::Cricket) });
        let (cx, cy) = (x - 60.0, 460.0);
        let dist = [40.0f32, 61.0, 61.0, 61.0, 80.0, 100.0, 125.0, 150.0][col] * k;
        let swing = [0.5f32, 0.0, 0.5, 1.0, 0.5, 0.5, 0.5, 0.5][col];
        let at = (cx + dist, cy);
        poses.push(Pose { x: cx, y: cy, heading: 0.0, gear: Some(Gear::Net { at, swing }), lure: Some(Lure { x: at.0, y: at.1 }), ..Pose::at_rest(Species::Cricket) });
    }
    let (w, h) = (8 * cw as u32, 600u32);
    let tools = crate::pet::tools::Tools::default();
    let raw = crate::pet_checks::render_png("r6-cricket-unsaved.png", (w, h), [40, 70, 110], &[], &|painter, tex| {
        painter.draw_scene(tex, &Scene { poses: &poses, nest: None, tools: &tools, items: &[], colony: &[] }, k, (w as f32, h as f32), false, None).unwrap();
    });
    for (i, p) in poses.iter().enumerate() {
        let (x, y) = (p.x as usize, p.y as usize);
        assert!(crate::pet_checks::painted_in(&raw, w as usize, (x - 40, y - 40, x + 40, y + 40)) > 600, "pose {i}: no cricket at ({x}, {y})");
    }
    let bg = [40u32, 70, 110];
    let mut sheet = vec![0u8; (w * h * 4) as usize];
    for i in 0..(w * h) as usize {
        let (s, a) = (&raw[i * 4..i * 4 + 4], raw[i * 4 + 3] as u32);
        for c in 0..3 { sheet[i * 4 + c] = (s[c] as u32 + bg[c] * (255 - a) / 255).min(255) as u8; }
        sheet[i * 4 + 3] = 255;
    }
    crate::pet_checks::save_sheet(&format!("r6-cricket-{tag}.png"), w as usize, h as usize, &sheet);
}
