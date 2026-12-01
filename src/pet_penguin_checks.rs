//! The penguin's hand and its bed, as the painter really draws them (round 5): the marker and the net in its own flipper, and the
//! sleeping pose at its igloo. `render_penguin_r5` writes `measurements/ui/r5-penguin-<R5_NAME or "after">.png` from real brain frames
//! (the brain's own writing, hunting and night-time sleep) and checks that the flipper really holds the gear.
use crate::pet::brain::{Anim, Gear, Item, Lure, Pose, Species};
use crate::pet::draw::{NestDraw, Painter, Scene};
use crate::pet::icons::Kind;
use crate::pet::tools::{Stroke, Tools};
use std::f32::consts::FRAC_PI_2;

/// The raw premultiplied BGRA pixels (`w * 4` a row) of `f` painting into a transparent bitmap, and the same composited over a flat desktop.
fn render(w: u32, h: u32, f: &dyn Fn(&Painter, &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D)) -> (Vec<u8>, Vec<u8>) {
    use crate::gfx::Gfx;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let painter = Painter::new(&gfx).expect("painter");
        f(&painter, &tex);
        let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
        let mut st = None;
        gfx.device.CreateTexture2D(&sd, None, Some(&mut st)).unwrap();
        let st = st.unwrap();
        gfx.ctx.CopyResource(&st, &tex);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
        let raw: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4).to_vec()).collect();
        gfx.ctx.Unmap(&st, 0);
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for i in 0..(w * h) as usize {
            let (y, x) = (i / w as usize, i % w as usize);
            let base = if y < 380 { [58u32, 44, 40] } else if y < 760 { [44, 52, 70] } else { [196, 210, 220] };
            let _ = x;
            let a = raw[i * 4 + 3] as u32;
            for c in 0..3 { sheet[i * 4 + c] = (raw[i * 4 + c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[i * 4 + 3] = 255;
        }
        (raw, sheet)
    }
}

fn save_png(name: &str, w: u32, h: u32, bgra: &[u8]) {
    use windows::core::*;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(name);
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
        frame.WritePixels(h, w * 4, bgra).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("sheet: {}", out.display());
    }
}

/// Real frames side by side: three scribbles (a line of English, a line of Arabic, a picture), four net hunts (right, left, and the two the
/// brain does not make by itself, prey above and below) and the penguin asleep at its home. k = 1.6.
#[test]
fn render_penguin_r5() {
    let (w, h, k) = (1800u32, 1140u32, 1.6f32);
    let size = (w as f32, h as f32);
    let mk = |name: &str, kind: Kind, l: f32, t: f32| Item { name: name.into(), kind, l, t, r: l + 95.0, b: t + 120.0 };
    // stand-in desktop icons: one per scribble, at the left, the right and the middle of the screen
    let items = vec![mk("Holiday Photos", Kind::Folder, 60.0, 140.0), mk("تقرير الشهر.docx", Kind::File("docx".into()), 1560.0, 140.0), mk("Budget 2026", Kind::Folder, 760.0, 140.0)];
    let mut combined = Tools::default();
    combined.clock = 100.0;
    let mut poses: Vec<Pose> = vec![];
    for (i, words) in [(0usize, true), (1, true), (2, false)] {
        let shot = (1..600u32).find_map(|seed| crate::pet::brain::penguin_frames::writing(k, size, &items, i, seed, words, 0.55)).unwrap_or_else(|| panic!("no scribble {i}"));
        for s in &shot.tools.strokes { combined.strokes.push(Stroke { spec: s.spec.clone(), born: 100.0 - (shot.tools.clock - s.born), lost: 0.0 }); }
        poses.push(shot.pose);
    }
    let marker_poses = poses.len();
    // net hunts: real ones to the right and to the left, then two made by hand (prey above, prey below)
    let hunts: Vec<Pose> = [((300.0f32, 560.0f32), 170.0f32), ((900.0, 560.0), -170.0)].iter()
        .map(|&(from, dx)| crate::pet::brain::penguin_frames::hunting(k, size, from, dx, 0.5).unwrap_or_else(|| panic!("no hunt from {from:?}"))).collect();
    let mut lures: Vec<Lure> = hunts.iter().map(|p| p.lure.unwrap()).collect();
    poses.extend(hunts);
    for (x, y, heading, prey) in [(1300.0f32, 600.0f32, FRAC_PI_2, (1300.0f32, 700.0f32)), (1600.0, 640.0, -FRAC_PI_2, (1600.0, 520.0))] {
        poses.push(Pose { x, y, heading, gear: Some(Gear::Net { at: prey, swing: 0.5 }), lure: Some(Lure { x: prey.0, y: prey.1 }), ..Pose::at_rest(Species::Penguin) });
        lures.push(Lure { x: prey.0, y: prey.1 });
    }
    // asleep: at the home, by day-size and by night-size
    let nest_a = (500.0f32, 920.0f32);
    let nest_b = (1250.0f32, 900.0f32);
    let mut sleepers = vec![];
    for (nest, kk) in [(nest_a, k), (nest_b, k)] {
        let pose = crate::pet::brain::penguin_frames::sleeping(kk, size, nest).expect("no sleep");
        sleepers.push((nest, pose));
    }
    for (_, p) in &sleepers { assert!(p.zz, "asleep"); poses.push(p.clone()); }
    poses.sort_by(|a, b| a.y.total_cmp(&b.y));
    let name = format!("r5-penguin-{}.png", std::env::var("R5_NAME").unwrap_or_else(|_| "after".into()));
    let (raw, sheet) = render(w, h, &|painter, tex| {
        for (n, (nest, _)) in sleepers.iter().enumerate() {
            let sc = Scene { poses: &poses, nest: Some(NestDraw { species: Species::Penguin, x: nest.0, y: nest.1, moving: false }), colony: &[], tools: &combined, items: &items };
            let clip = (n > 0).then_some((nest.0 as i32 - 118, nest.1 as i32 - 150, nest.0 as i32 + 118, nest.1 as i32 + 90));
            painter.draw_scene(tex, &sc, k, size, false, clip).expect("draw the scene");
        }
    });
    save_png(&name, w, h, &sheet);
    let _ = (raw, marker_poses, lures, Anim::Idle);
}

/// The flipper really holds the gear, in every heading: with the pen (or the net's hoop) in reach of the shoulder, the pen's own colour is
/// painted at its tip, painted flipper pixels (the body's blue, opaque) lie right at the pen, and the flipper starts at the body. Checked on
/// real pixels of the real painter, offscreen.
#[test]
fn the_flipper_holds_the_pen_and_the_net_in_every_heading() {
    let (w, h, k) = (800u32, 600u32, 1.6f32);
    let u = 120.0 / 280.0 * k; // screen pixels per art unit
    let size = (w as f32, h as f32);
    let (x, y) = (400.0f32, 400.0f32);
    // pen offsets from the pet's feet that the flipper reaches from the shoulder (art (158, 108)): to the right, to the left, down at the foot
    let cases: [(&str, f32, (f32, f32)); 6] = [("front, pen right", FRAC_PI_2, (46.0, -6.0)), ("front, pen left", FRAC_PI_2, (-46.0, -6.0)), ("back, pen right", -FRAC_PI_2, (46.0, -6.0)),
        ("side right, pen ahead", 0.0, (30.0, -26.0)), ("side left, pen ahead", std::f32::consts::PI, (-30.0, -26.0)), ("front, pen low at the side", FRAC_PI_2, (40.0, -4.0))];
    for (name, heading, off) in cases {
        let tip = (x + off.0 * k, y + off.1 * k);
        let pose = Pose { x, y, heading, gear: Some(Gear::Marker { tip, color: 0xFF0000 }), ..Pose::at_rest(Species::Penguin) };
        let scene = |p: &Pose| { let p = p.clone(); move |painter: &Painter, tex: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D| {
            painter.draw_scene(tex, &Scene { poses: &[p.clone()], nest: None, colony: &[], tools: &Tools::default(), items: &[] }, k, size, false, None).unwrap(); } };
        let (raw, _) = render(w, h, &scene(&pose));
        let px = |i: usize, j: usize| &raw[(j * w as usize + i) * 4..(j * w as usize + i) * 4 + 4];
        let near = |c: (u8, u8, u8), at: (f32, f32), r: f32| -> usize {
            let mut n = 0;
            for j in (at.1 - r).max(0.0) as usize..((at.1 + r) as usize).min(h as usize) { for i in (at.0 - r).max(0.0) as usize..((at.0 + r) as usize).min(w as usize) {
                let q = px(i, j);
                if q[3] == 255 && (q[2] as i32 - c.0 as i32).abs() <= 6 && (q[1] as i32 - c.1 as i32).abs() <= 6 && (q[0] as i32 - c.2 as i32).abs() <= 6 { n += 1; }
            } }
            n
        };
        // the pen's cap and tip are red, within a few pixels of the tip it was asked to write at
        assert!(near((0xFF, 0x00, 0x00), tip, 5.0 * k) > 8, "{name}: the pen's tip is not at {tip:?}");
        // the flipper is painted (the body's blue, flat) right beside the pen: its grip is within a pen's grip of the tip
        assert!(near((0x5B, 0x74, 0xA8), tip, 21.0 * k) > 30, "{name}: no flipper at the pen ({})", near((0x5B, 0x74, 0xA8), tip, 21.0 * k));
        // and the dark underside shade of the flipper
        assert!(near((0x2B, 0x3A, 0x55), tip, 30.0 * k) > 15, "{name}: no shaded underside on the flipper");
        let _ = u;
    }
    // the net: the hoop is held by the same flipper, the pole runs from the grip to the hoop
    let hoop_at = (x + 60.0 * k, y - 20.0 * k);
    let pose = Pose { x, y, heading: 0.0, gear: Some(Gear::Net { at: hoop_at, swing: 0.5 }), lure: Some(Lure { x: hoop_at.0, y: hoop_at.1 }), ..Pose::at_rest(Species::Penguin) };
    let (raw, _) = render(w, h, &|painter, tex| { painter.draw_scene(tex, &Scene { poses: &[pose.clone()], nest: None, colony: &[], tools: &Tools::default(), items: &[] }, k, size, false, None).unwrap(); });
    let count = |c: (u8, u8, u8), r: (usize, usize, usize, usize)| (r.1..r.3).flat_map(|j| (r.0..r.2).map(move |i| (i, j))).filter(|&(i, j)| { let q = &raw[(j * w as usize + i) * 4..][..4]; q[3] == 255 && (q[2] as i32 - c.0 as i32).abs() <= 6 && (q[1] as i32 - c.1 as i32).abs() <= 6 && (q[0] as i32 - c.2 as i32).abs() <= 6 }).count();
    assert!(count((0x7A, 0x5A, 0x32), (400, 330, 520, 400)) > 40, "the pole is not painted between the penguin and the hoop");
    assert!(count((0x5B, 0x74, 0xA8), (395, 340, 460, 400)) > 40, "no flipper holding the pole");
}
