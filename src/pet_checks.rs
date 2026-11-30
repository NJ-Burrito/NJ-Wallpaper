//! Checks on the pet that must live outside `src/pet/`: the no-write gate (so its own patterns
//! don't match themselves), a rendered contact sheet (which writes a PNG) and the memory budget.
use crate::pet::brain::Pose;

/// The pet is pretend-only: its module must never write, move, rename or delete anything,
/// touch the registry, or reposition icons.
#[test]
fn pet_module_has_no_writes() {
    let sources = [
        ("mod.rs", include_str!("pet/mod.rs")),
        ("icons.rs", include_str!("pet/icons.rs")),
        ("brain.rs", include_str!("pet/brain.rs")),
        ("draw.rs", include_str!("pet/draw.rs")),
        ("host.rs", include_str!("pet/host.rs")),
        ("sound.rs", include_str!("pet/sound.rs")),
    ];
    let banned = ["fs::write", "fs::remove", "fs::rename", "fs::create", "fs::copy", "File::create", "OpenOptions",
        "Reg", "SHFileOperation", "IFileOperation", "SHEmptyRecycleBin", "SelectAndPositionItem", "MoveFile", "DeleteFile",
        "CopyFile", "SetItemPosition", "LVM_SETITEMPOSITION"];
    for (name, src) in sources {
        for b in banned {
            assert!(!src.contains(b), "src/pet/{name} contains `{b}`: the pet must not change anything");
        }
    }
}

/// Renders every animal in a dozen poses (gait phases, leap, eating, picked up, asleep ...) to
/// measurements/ui/pets-contact-sheet.png for a look by eye.
#[test]
fn render_preview() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Anim, Eating, Species};
    use std::f32::consts::{FRAC_PI_2, PI};
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (2640u32, 1000u32);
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
        let bg = [115i32, 77, 41]; // the clear colour as BGR bytes
        // one row per animal: what each does, in the order of its motion, then picked up, asleep, blinking, after food
        for (row, sp) in [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin].into_iter().enumerate() {
            let y = 150.0 + row as f32 * 240.0;
            let eat = |t: f32| Some(Eating { kind: sp.eat_kind(), t, target: (100.0 + 188.0 * 5.0 + 160.0, y - 40.0) });
            let mk = |n: usize, f: &dyn Fn(Pose) -> Pose| f(Pose { x: 100.0 + n as f32 * 188.0, y, ..Pose::at_rest(sp) });
            let frames: Vec<Pose> = match sp {
                Species::Frog => vec![
                    mk(0, &|p| p),
                    mk(1, &|p| Pose { anim: Anim::Crouch, squash: -0.2, heading: 0.0, ..p }),
                    mk(2, &|p| Pose { anim: Anim::Launch, squash: 0.2, lift: 14.0, heading: 0.0, ..p }),
                    mk(3, &|p| Pose { anim: Anim::Air, squash: 0.12, lift: 34.0, heading: 0.0, ..p }),
                    mk(4, &|p| Pose { anim: Anim::Land, squash: -0.25, heading: 0.0, ..p }),
                    mk(5, &|p| Pose { anim: Anim::Eat(sp.eat_kind()), eat: eat(0.2), t: 0.2, heading: 0.0, ..p }),
                ],
                Species::Cricket => vec![
                    mk(0, &|p| p),
                    mk(1, &|p| Pose { anim: Anim::Walk, cycle: 0.1, heading: 0.0, ..p }),
                    mk(2, &|p| Pose { anim: Anim::Walk, cycle: PI, heading: 0.0, ..p }),
                    mk(3, &|p| Pose { anim: Anim::Crouch, squash: -0.2, heading: 0.0, ..p }),
                    mk(4, &|p| Pose { anim: Anim::Air, lift: 40.0, squash: 0.15, heading: 0.0, ..p }),
                    mk(5, &|p| Pose { anim: Anim::Eat(sp.eat_kind()), eat: eat(0.1), t: 0.1, heading: 0.0, ..p }),
                    mk(6, &|p| Pose { anim: Anim::Chirp, ..p }),
                ],
                Species::Lizard => vec![
                    mk(0, &|p| p),
                    mk(1, &|p| Pose { anim: Anim::Walk, cycle: 0.1, heading: 0.0, ..p }),
                    mk(2, &|p| Pose { anim: Anim::Walk, cycle: FRAC_PI_2 + 0.1, heading: 0.0, ..p }),
                    mk(3, &|p| Pose { anim: Anim::Walk, cycle: PI + 0.1, heading: 0.0, ..p }),
                    mk(4, &|p| Pose { anim: Anim::Walk, cycle: 3.0 * FRAC_PI_2 + 0.1, heading: 0.0, ..p }),
                    mk(5, &|p| Pose { anim: Anim::Eat(sp.eat_kind()), eat: eat(0.15), t: 0.15, heading: 0.0, ..p }),
                ],
                Species::Penguin => vec![
                    mk(0, &|p| Pose { heading: PI / 2.0, ..p }),
                    mk(1, &|p| Pose { anim: Anim::Walk, cycle: 1.2, heading: PI / 2.0, ..p }),
                    mk(2, &|p| Pose { anim: Anim::Walk, cycle: -1.2, heading: PI / 2.0, ..p }),
                    mk(3, &|p| Pose { anim: Anim::Walk, cycle: 1.2, heading: 0.0, ..p }),
                    mk(4, &|p| Pose { anim: Anim::Air, lift: 20.0, heading: 0.0, ..p }),
                    mk(5, &|p| Pose { anim: Anim::Eat(sp.eat_kind()), eat: eat(0.1), t: 0.1, heading: 0.0, ..p }),
                    mk(6, &|p| Pose { anim: Anim::Eat(sp.eat_kind()), eat: eat(0.4), t: 0.4, heading: 0.0, ..p }),
                    mk(7, &|p| Pose { anim: Anim::Slide, heading: 0.0, ..p }),
                ],
            };
            let n = frames.len();
            let extra = [
                mk(n, &|p| Pose { anim: Anim::Held, t: 0.02, lift: 42.0, ..p }),
                mk(n + 1, &|p| Pose { anim: Anim::Held, t: 0.16, lift: 42.0, ..p }),
                mk(n + 2, &|p| Pose { zz: true, cap: true, look: None, heading: if sp == Species::Penguin { PI / 2.0 } else { -2.4 }, ..p }),
                mk(n + 3, &|p| Pose { look: None, heading: 2.2, ..p }),
                mk(n + 4, &|p| Pose { look: Some((-0.9, 0.2)), heading: 0.4, fly: Some((p.x + 70.0, p.y + 30.0)),
                    bubble: Some(crate::pet::brain::line(crate::pet::brain::Line::NotFood, false, sp).into()), ..p }),
            ];
            let all: Vec<Pose> = frames.into_iter().chain(extra).collect();
            painter.draw(&tex, &all, k, (w as f32, h as f32), false).expect("draw");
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
        for (row, name) in ["frog", "cricket", "lizard", "penguin"].into_iter().enumerate() {
            let band = &px[(40 + row * 240) * stride..(260 + row * 240) * stride];
            let n = band.chunks(4).filter(|c| (c[0] as i32 - bg[0]).abs() + (c[1] as i32 - bg[1]).abs() + (c[2] as i32 - bg[2]).abs() > 90).count();
            assert!(n > 30_000, "too little of the {name} drawn: {n} pixels");
        }

        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("pets-contact-sheet.png");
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
        println!("preview: {}", out.display());
    }
}

/// Memory the pet layer adds to the process, per animal (working set and private commit), printed
/// for the report and held to a budget: the painter plus one decoded sheet at a time. The other tests
/// allocate in parallel and would blur the numbers, so the measuring runs in a child copy of this test
/// binary that runs only this test.
#[test]
fn ram_of_the_pet_layer() {
    if std::env::var_os("NJW_RAM_CHILD").is_none() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "pet_checks::ram_of_the_pet_layer", "--nocapture", "--test-threads=1"]).env("NJW_RAM_CHILD", "1").output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        println!("{}", text.lines().filter(|l| l.contains("RAM") || l.contains("own sheet")).collect::<Vec<_>>().join("
"));
        assert!(out.status.success(), "the measuring child failed:
{text}
{}", String::from_utf8_lossy(&out.stderr));
        return;
    }
    use crate::gfx::Gfx;
    use crate::pet::brain::Species;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    fn mem() -> (f64, f64) {
        unsafe {
            let mut c = PROCESS_MEMORY_COUNTERS::default();
            let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            c.cb = cb;
            let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, cb);
            (c.WorkingSetSize as f64 / 1048576.0, c.PagefileUsage as f64 / 1048576.0)
        }
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let desc = D3D11_TEXTURE2D_DESC { Width: 800, Height: 600, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let (ws0, pv0) = mem();
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let (ws1, pv1) = mem();
        println!("RAM painter only: working set +{:.1} MB, private +{:.1} MB", ws1 - ws0, pv1 - pv0);
        let (mut worst, mut prev) = ((0.0f64, 0.0f64), (ws1, pv1));
        for sp in [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin] {
            let pose = Pose { x: 300.0, y: 300.0, ..Pose::at_rest(sp) };
            painter.draw(&tex, &[pose], 1.25, (800.0, 600.0), false).expect("draw");
            let (ws, pv) = mem();
            println!("RAM {sp:?} drawn: working set +{:.1} MB, private +{:.1} MB over the start", ws - ws0, pv - pv0);
            println!("    that animal's own sheet: working set +{:.1} MB, private +{:.1} MB", ws - prev.0, pv - prev.1);
            worst = (worst.0.max(ws - prev.0), worst.1.max(pv - prev.1));
            prev = (ws, pv);
        }
        println!("RAM worst single sheet: working set +{:.1} MB, private +{:.1} MB", worst.0, worst.1);
        assert!(worst.0 < 40.0 && worst.1 < 40.0, "the pet layer is too heavy: {worst:?}");
    }
}


/// The faces and the frog's cheeks, rendered to measurements/ui/pets2-contact-sheet.png for a look by eye: one row per animal
/// (plain, full, happy, annoyed, angry, dizzy, just grabbed, held calmly, hungry), then the frog's rump at rest and mid-jiggle.
#[test]
fn render_moods_sheet() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Anim, Face, Feel, Species};
    use std::f32::consts::{FRAC_PI_2, PI};
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1800u32, 1380u32);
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
        let faces = [(Face::Plain, Feel::Content), (Face::Sated, Feel::Content), (Face::Happy, Feel::Happy), (Face::Annoyed, Feel::Annoyed),
            (Face::Angry, Feel::Angry), (Face::Dizzy, Feel::Dizzy), (Face::Surprised, Feel::Content), (Face::Resigned, Feel::Content), (Face::Hungry, Feel::Content)];
        for (row, sp) in [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin].into_iter().enumerate() {
            let y = 150.0 + row as f32 * 220.0;
            let poses: Vec<Pose> = faces.iter().enumerate().map(|(n, &(face, feel))| {
                let held = matches!(face, Face::Surprised | Face::Resigned);
                Pose { x: 110.0 + n as f32 * 195.0, y, face, feel, fx: 0.9, hunger: if face == Face::Hungry { 1.2 } else if face == Face::Sated { 0.05 } else { 0.4 },
                    heading: if sp == Species::Penguin { FRAC_PI_2 } else { -FRAC_PI_2 }, anim: if held { Anim::Held } else { Anim::Idle }, lift: if held { 30.0 } else { 0.0 }, t: if face == Face::Resigned { 0.17 } else { 0.1 }, // the two held frames
                    look: match face { Face::Dizzy => Some((0.8, 0.5)), Face::Resigned => Some((0.0, 0.75)), _ => Some((0.5, 0.35)) }, ..Pose::at_rest(sp) }
            }).collect();
            painter.draw(&tex, &poses, k, (w as f32, h as f32), false).expect("draw");
        }
        // the frog's rump, big: at rest, bulging, squeezed, one of each, and turned to the right
        let big = |n: usize, heading: f32, c: [f32; 2]| Pose { x: 230.0 + n as f32 * 340.0, y: 1130.0, scale: 2.0, heading, cheeks: c, ..Pose::at_rest(Species::Frog) };
        let rump = [big(0, -FRAC_PI_2, [0.0, 0.0]), big(1, -FRAC_PI_2, [0.9, 0.9]), big(2, -FRAC_PI_2, [-0.8, -0.8]), big(3, -FRAC_PI_2, [0.9, -0.7]), big(4, 0.0, [0.9, 0.9])];
        painter.draw(&tex, &rump, k, (w as f32, h as f32), false).expect("draw");
        let _ = PI;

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
        let bg = [115i32, 77, 41];
        for row in 0..5 {
            let band = &px[(row * 220 * stride).min(px.len())..((row * 220 + 220).min(h as usize) * stride).min(px.len())];
            let n = band.chunks(4).filter(|c| (c[0] as i32 - bg[0]).abs() + (c[1] as i32 - bg[1]).abs() + (c[2] as i32 - bg[2]).abs() > 90).count();
            assert!(n > 20_000, "row {row} of the moods sheet is almost empty: {n} pixels");
        }
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("pets2-contact-sheet.png");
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
        println!("moods sheet: {}", out.display());
    }
}

/// The frog drawn live (sprite, cheeks, pupils, lids, night cap, tongue, open mouth, shadow) at all eight headings, to
/// measurements/ui/frog-fix-live.png: the overlays are checked against the painted art by eye, and the sheet asserts that every
/// cell holds a drawing and that the resting and the angry frog stay inside their 190 x 200 px slot.
#[test]
fn render_frog_live_sheet() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Anim, Eating, Face, Feel, Species};
    use std::f32::consts::FRAC_PI_2;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (8 * 190u32, 5 * 200u32);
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
        let sp = Species::Frog;
        for row in 0..5usize {
            let poses: Vec<Pose> = (0..8usize).map(|n| {
                let (x, y) = (95.0 + n as f32 * 190.0, 105.0 + row as f32 * 200.0);
                let heading = -FRAC_PI_2 + n as f32 * std::f32::consts::FRAC_PI_4;
                let base = Pose { x, y, heading, ..Pose::at_rest(sp) };
                match row {
                    0 => Pose { look: Some((0.7, 0.7)), ..base },
                    1 => Pose { cap: true, look: None, face: Face::Sated, ..base },
                    2 => Pose { anim: Anim::Eat(sp.eat_kind()), t: 0.2, eat: Some(Eating { kind: sp.eat_kind(), t: 0.2, target: (x + 220.0 * heading.cos(), y + 220.0 * heading.sin()) }), ..base },
                    3 => Pose { face: Face::Surprised, anim: Anim::Held, t: 0.1, lift: 20.0, cheeks: [1.0, -0.8], ..base },
                    _ => Pose { face: Face::Angry, feel: Feel::Angry, cheeks: [-1.2, 1.2], fx: 0.4, ..base },
                }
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
        let bg = [115i32, 77, 41];
        let drawn = |x: usize, y: usize| { let c = &px[y * stride + x * 4..y * stride + x * 4 + 3]; (c[0] as i32 - bg[0]).abs() + (c[1] as i32 - bg[1]).abs() + (c[2] as i32 - bg[2]).abs() > 90 };
        let mut clipped = Vec::new();
        for row in 0..5usize { for n in 0..8usize {
            let (x0, y0) = (n * 190, row * 200);
            let count = (0..200).flat_map(|y| (0..190).map(move |x| (x, y))).filter(|&(x, y)| drawn(x0 + x, y0 + y)).count();
            assert!(count > 6_000, "row {row} heading {n}: almost nothing drawn ({count} px)");
            // nothing is cut by the slot it is drawn in (its neighbours are 190 x 200 apart and the frog is under 190 px wide)
            let edge = (0..200).any(|y| drawn(x0, y0 + y) || drawn(x0 + 189, y0 + y)) || (0..190).any(|x| drawn(x0 + x, y0) || drawn(x0 + x, y0 + 199));
            if edge && matches!(row, 0 | 4) { clipped.push((row, n)); } // the other rows draw a tongue, a lifted frog and marks that leave the slot by design
        } }
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("frog-fix-live.png");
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
        println!("frog live sheet: {}", out.display());
        assert!(clipped.is_empty(), "paint reaches the edge of its slot at (row, heading) {clipped:?}");
    }
}

use windows::Win32::Foundation::GENERIC_WRITE;
