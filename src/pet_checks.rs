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
        // round 3: file verbs, the tools' data, the new behaviour and the new drawing
        ("verbs.rs", include_str!("pet/verbs.rs")),
        ("tools.rs", include_str!("pet/tools.rs")),
        ("brain/play.rs", include_str!("pet/brain/play.rs")),
        ("draw/props.rs", include_str!("pet/draw/props.rs")),
        // round 5: the penguin's flipper holding its gear, and its hand and bed in the brain
        ("draw/penguin_gear.rs", include_str!("pet/draw/penguin_gear.rs")),
        ("brain/penguin.rs", include_str!("pet/brain/penguin.rs")),
        // round 4: what the pets scribble, and the toys Nader summons
        ("scrawl.rs", include_str!("pet/scrawl.rs")),
        // round 5: the colony (personalities, social rules, names, colour variants) and its part of the pet's mind
        ("colony.rs", include_str!("pet/colony.rs")),
        ("brain/social.rs", include_str!("pet/brain/social.rs")),
        ("toybox.rs", include_str!("pet/toybox.rs")),
        // round 5: the cricket's own drawing and its pen
        ("draw/cricket.rs", include_str!("pet/draw/cricket.rs")),
        ("brain/play/cricket_pen.rs", include_str!("pet/brain/play/cricket_pen.rs")),
        // round 5: the frog's own hand (behaviour and drawing)
        ("brain/frog.rs", include_str!("pet/brain/frog.rs")),
        ("draw/frog.rs", include_str!("pet/draw/frog.rs")),
        ("brain/lizard_hand.rs", include_str!("pet/brain/lizard_hand.rs")),
        ("draw/lizard_r5.rs", include_str!("pet/draw/lizard_r5.rs")),
        // round 7: the friends' games and the pictures' compression
        ("brain/friends.rs", include_str!("pet/brain/friends.rs")),
        ("bc3.rs", include_str!("pet/bc3.rs")),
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

/// The overlay's window and GPU files must not write either. They cannot share the list above: `RegisterClassW` (the overlay's one
/// window class) and `CopySubresourceRegion` contain the bare text `Reg`, which the list bans to catch the registry API. Here the
/// registry is banned by the names of its calls instead, and everything else on the list stays banned.
#[test]
fn overlay_files_have_no_writes() {
    let sources = [("overlay.rs", include_str!("overlay.rs")), ("layer.rs", include_str!("layer.rs")), ("house_font.rs", include_str!("house_font.rs"))];
    let banned = ["fs::write", "fs::remove", "fs::rename", "fs::create", "fs::copy", "File::create", "OpenOptions",
        "RegSetValue", "RegCreateKey", "RegDeleteKey", "RegDeleteValue", "RegOpenKey", "RegSetKeyValue", "RegCloseKey", "RegSaveKey", "RegLoadKey",
        "SHFileOperation", "IFileOperation", "SHEmptyRecycleBin", "SelectAndPositionItem", "MoveFile", "DeleteFile",
        "CopyFile", "SetItemPosition", "LVM_SETITEMPOSITION", "SendMessage", "PostMessage", "SetParent", "SetWindowLong"];
    for (name, src) in sources {
        // the test module at the bottom may use what it needs; only the shipped code is held to the list
        let shipped = src.split("mod tests {").next().unwrap_or(src); // (the files may have CRLF line ends, so the split is on the module header alone)
        for b in banned {
            // `SetWindowLongW` is allowed once, on our own window (the click-through style); every other window call on the list stays banned
            let n = shipped.matches(b).count();
            let allowed = if b == "SetWindowLong" { 1 } else { 0 };
            assert!(n <= allowed, "src/{name} contains `{b}` {n} time(s): the overlay must not change anything but its own window");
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

/// Round 3 rendered offscreen (the overlay's own bitmap, composited over a flat desktop with stand-in icons; no screen is copied) to
/// measurements/ui/pets3-sheet.png: the four nests, marker strokes and costumes on icons, the toys, the net, the marker in hand, and
/// pets over icon rects (on top, hiding behind one, peeking out of one). The asserts hold the numbers: each part painted something.
#[test]
fn render_round_three_sheets() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Anim, Gear, Item, Lure, PropKind, PropPose, Species};
    use crate::pet::draw::{NestDraw, Scene};
    use crate::pet::icons::Kind;
    use crate::pet::tools::{Cost, CostumeSpec, Ink, StrokeSpec, Tools};
    use std::f32::consts::FRAC_PI_2;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1800u32, 1130u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let k = 1.25f32;
        // eight stand-in icons (the real desktop's icons are only ever read, never drawn here)
        let icons: Vec<Item> = (0..8).map(|i| { let x = 70.0 + i as f32 * 215.0; Item { name: format!("icon{i}"), kind: Kind::Folder, l: x, t: 430.0, r: x + 95.0, b: 550.0 } }).collect();
        let mut tools = Tools::default();
        for (i, (kind, color)) in [(Cost::Party, 0xE0583C), (Cost::Crown, 0xF2B632), (Cost::Cap, 0x2F7BD9), (Cost::Star, 0xF2B632), (Cost::Heart, 0xE8506E), (Cost::Tint, 0x8A63D2), (Cost::Tag, 0x2F7BD9)].into_iter().enumerate() {
            tools.add_costume(CostumeSpec { anchor: format!("icon{i}"), kind, color });
        }
        for (i, (kind, color)) in [(Ink::Heart, 0xE8506E), (Ink::Squiggle, 0x3FA34D), (Ink::Foot, 0xE5752F), (Ink::Doodle, 0x2F7BD9)].into_iter().enumerate() {
            tools.add_stroke(StrokeSpec { kind, anchor: None, at: (150.0 + i as f32 * 330.0, 640.0), size: 55.0, color, seed: 9 + i as u32, dur: 2.0, text: String::new(), delay: 0.0 });
        }
        tools.tick(10.0);
        let at = |x: f32, y: f32, sp: Species, f: &dyn Fn(Pose) -> Pose| f(Pose { x, y, heading: 0.4, ..Pose::at_rest(sp) });
        let mid = |i: usize| (icons[i].l + icons[i].r) / 2.0;
        let rect = |i: usize| Some([icons[i].l, icons[i].t, icons[i].r, icons[i].b]);
        let mut poses = vec![
            // row 1: each animal near its nest: asleep with a night cap, a toy, prey, a snowball
            at(350.0, 255.0, Species::Frog, &|p| Pose { zz: true, look: None, cap: true, heading: -FRAC_PI_2, ..p }),
            at(780.0, 255.0, Species::Cricket, &|p| Pose { prop: Some(PropPose { kind: PropKind::Leaf, x: 850.0, y: 290.0, spin: 0.8 }), ..p }),
            at(1130.0, 255.0, Species::Lizard, &|p| Pose { lure: Some(Lure { x: 1230.0, y: 280.0 }), ..p }),
            at(1500.0, 255.0, Species::Penguin, &|p| Pose { heading: FRAC_PI_2, prop: Some(PropPose { kind: PropKind::Snowball, x: 1600.0, y: 275.0, spin: 0.0 }), ..p }),
            // row 3: over the icons: sitting on one, hiding behind one, peeking out of one, hopping on one; the net, the marker, the ball
            at(mid(0), 490.0, Species::Frog, &|p| Pose { bubble: Some("Comfy, this Holiday folder!".into()), ..p }),
            at(icons[1].r - 2.0, icons[1].b - 22.0, Species::Lizard, &|p| Pose { cut: rect(1), heading: 0.0, ..p }),
            at(mid(2), icons[2].t + 34.0 * k, Species::Penguin, &|p| Pose { cut: rect(2), heading: FRAC_PI_2, ..p }),
            at(mid(3), 470.0, Species::Cricket, &|p| Pose { anim: Anim::Air, lift: 30.0, ..p }),
            at(1000.0, 880.0, Species::Cricket, &|p| Pose { gear: Some(Gear::Net { at: (1130.0, 900.0), swing: 0.5 }), lure: Some(Lure { x: 1130.0, y: 900.0 }), ..p }),
            at(300.0, 880.0, Species::Frog, &|p| Pose { gear: Some(Gear::Marker { tip: (400.0, 960.0), color: 0x3FA34D }), ..p }),
            at(1500.0, 880.0, Species::Frog, &|p| Pose { prop: Some(PropPose { kind: PropKind::Ball, x: 1600.0, y: 910.0, spin: 0.6 }), ..p }),
        ];
        poses.sort_by(|a, b| a.y.total_cmp(&b.y));
        // each pass paints the whole scene with one nest, clipped to that nest's box (the first one unclipped)
        let nests = [(Species::Frog, 350.0f32, 255.0f32), (Species::Cricket, 700.0, 255.0), (Species::Lizard, 1050.0, 255.0), (Species::Penguin, 1400.0, 255.0)];
        for (i, &(sp, nx, ny)) in nests.iter().enumerate() {
            let sc = Scene { poses: &poses, nest: Some(NestDraw { species: sp, x: nx, y: ny, moving: false }), colony: &[], tools: &tools, items: &icons };
            let clip = (i > 0).then_some((nx as i32 - 80, ny as i32 - 80, nx as i32 + 80, ny as i32 + 70));
            painter.draw_scene(&tex, &sc, k, (w as f32, h as f32), false, clip).expect("draw the scene");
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
        // composite over a flat desktop with a lighter square for each stand-in icon
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize { for x in 0..w as usize {
            let on_icon = icons.iter().any(|i| (x as f32) >= i.l && (x as f32) < i.r && (y as f32) >= i.t && (y as f32) < i.b);
            let base = if on_icon { [150u32, 120, 100] } else { [58, 44, 40] };
            let s = &px[y * stride + x * 4..y * stride + x * 4 + 4];
            let a = s[3] as u32;
            for c in 0..3 { sheet[(y * w as usize + x) * 4 + c] = (s[c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[(y * w as usize + x) * 4 + 3] = 255;
        } }
        let painted = |x0: usize, y0: usize, x1: usize, y1: usize| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px[y * stride + x * 4 + 3] > 40).count();
        let mut counts = Vec::new();
        for (name, r) in [("frog lily pad", (270usize, 215usize, 430usize, 300usize)), ("cricket hut", (640, 190, 760, 300)), ("lizard rock", (990, 200, 1110, 300)), ("penguin igloo", (1340, 190, 1460, 300)),
            ("heart stroke", (120, 600, 260, 700)), ("net hunt", (1090, 850, 1180, 930)), ("marker", (350, 920, 420, 990)), ("party hat", (70, 380, 170, 440)), ("tag", (1360, 525, 1460, 560))] {
            let n = painted(r.0, r.1, r.2, r.3);
            counts.push((name, n));
            assert!(n > 300, "{name}: only {n} painted pixels in {r:?}");
        }
        println!("round 3 painted pixels: {counts:?}");
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("pets3-sheet.png");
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
        frame.WritePixels(h, w * 4, &sheet).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("round 3 sheet: {}", out.display());
    }
}

/// The card rounds a scaled picture one level (of 255) up or down when a clip box cuts it: that is no smear. Anything more is.
const ROUNDING: u8 = 1;

/// The dirty-rect path paints exactly what a whole-layer paint would. A frame is painted over the previous one inside the union of both
/// frames' boxes (what `Layer::render` does); the result must equal a fresh paint of the same frame, pixel for pixel. The frames put a pet
/// with a long bubble at each side edge of the screen (the painter shifts such a bubble to keep it on screen), food dropped far from the pet,
/// a toy, prey, a net, a cut-out pet, and still things (a nest, a stroke and a costume on an icon) that the pet walks over.
#[test]
fn a_dirty_rect_paint_equals_a_whole_paint() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Anim, Gear, Item, Lure, PropKind, PropPose, Species};
    use crate::pet::draw::{dynamic_boxes, merge_boxes, NestDraw, Scene};
    use crate::pet::icons::Kind;
    use crate::pet::tools::{Cost, CostumeSpec, Ink, StrokeSpec, Tools};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1920u32, 1200u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mk = || { let mut t = None; gfx.device.CreateTexture2D(&desc, None, Some(&mut t)).unwrap(); t.unwrap() };
        let (partial, whole) = (mk(), mk());
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let (k, size) = (1.25f32, (w as f32, h as f32));
        let icons: Vec<Item> = (0..4).map(|i| Item { name: format!("icon{i}"), kind: Kind::Folder, l: 30.0, t: 40.0 + i as f32 * 140.0, r: 125.0, b: 160.0 + i as f32 * 140.0 }).collect();
        let mut tools = Tools::default();
        tools.add_costume(CostumeSpec { anchor: "icon1".into(), kind: Cost::Crown, color: 0xF2B632 });
        tools.add_stroke(StrokeSpec { kind: Ink::Heart, anchor: Some("icon2".into()), at: (130.0, 10.0), size: 50.0, color: 0xE8506E, seed: 5, dur: 1.0, text: String::new(), delay: 0.0 });
        tools.tick(5.0);
        let nest = Some(NestDraw { species: Species::Frog, x: 200.0, y: 300.0, moving: false });
        let long = "Comfy, this Holiday folder!".to_string();
        let at = |x: f32, y: f32, sp: Species, f: &dyn Fn(Pose) -> Pose| f(Pose { x, y, heading: 0.4, ..Pose::at_rest(sp) });
        let frames: Vec<Vec<Pose>> = vec![
            vec![at(55.0, 300.0, Species::Frog, &|p| Pose { bubble: Some(long.clone()), ..p })],
            vec![at(70.0, 320.0, Species::Frog, &|p| Pose { bubble: Some(long.clone()), ..p })],
            vec![at(1880.0, 700.0, Species::Cricket, &|p| Pose { bubble: Some(long.clone()), ..p })],
            vec![at(1890.0, 60.0, Species::Penguin, &|p| Pose { bubble: Some("A bubble at the top corner".into()), heading: 1.57, ..p })],
            vec![at(900.0, 600.0, Species::Lizard, &|p| Pose { fly: Some((1500.0, 900.0)), ..p })],
            vec![at(900.0, 600.0, Species::Lizard, &|p| p), at(300.0, 900.0, Species::Frog, &|p| Pose { gear: Some(Gear::Marker { tip: (420.0, 960.0), color: 0x3FA34D }), ..p })],
            vec![at(1000.0, 880.0, Species::Cricket, &|p| Pose { gear: Some(Gear::Net { at: (1130.0, 900.0), swing: 0.5 }), lure: Some(Lure { x: 1130.0, y: 900.0 }), prop: Some(PropPose { kind: PropKind::Leaf, x: 1200.0, y: 850.0, spin: 1.0 }), ..p })],
            vec![at(90.0, 170.0, Species::Lizard, &|p| Pose { cut: Some([30.0, 40.0, 125.0, 160.0]), heading: 0.0, ..p }), at(200.0, 300.0, Species::Penguin, &|p| Pose { anim: Anim::Slide, ..p })],
            // three pets far apart (three separate boxes), then all three moved
            vec![at(300.0, 900.0, Species::Frog, &|p| Pose { bubble: Some("Left".into()), ..p }), at(1000.0, 200.0, Species::Lizard, &|p| p), at(1700.0, 950.0, Species::Cricket, &|p| Pose { bubble: Some(long.clone()), ..p })],
            vec![at(320.0, 880.0, Species::Frog, &|p| p), at(1040.0, 230.0, Species::Lizard, &|p| Pose { bubble: Some("Hi".into()), ..p }), at(1650.0, 930.0, Species::Cricket, &|p| p)],
            vec![],
        ];
        let read = |t: &ID3D11Texture2D| -> Vec<u8> {
            let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
            let mut st = None;
            gfx.device.CreateTexture2D(&sd, None, Some(&mut st)).unwrap();
            let st = st.unwrap();
            gfx.ctx.CopyResource(&st, t);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
            let rows: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4).to_vec()).collect();
            gfx.ctx.Unmap(&st, 0);
            rows
        };
        let scene = |p: &'static [Pose]| Scene { poses: p, nest, colony: &[], tools: &tools, items: &icons };
        let mut last: Vec<crate::pet::draw::Rect4> = Vec::new();
        let mut most_boxes = 0;
        for (n, f) in frames.iter().enumerate() {
            let leaked: &'static [Pose] = Box::leak(f.clone().into_boxed_slice());
            let sc = scene(leaked);
            let now = dynamic_boxes(&sc, k, size);
            // the first frame is the whole layer; later ones paint over the last inside the merged boxes of both frames (what `Layer::render` does)
            let rects = if n == 0 { vec![(0, 0, w as i32, h as i32)] } else { merge_boxes(now.iter().chain(last.iter()).copied().collect()) };
            most_boxes = most_boxes.max(rects.len());
            for r in &rects { painter.draw_scene(&partial, &sc, k, size, false, Some(*r)).unwrap(); }
            painter.draw_scene(&whole, &sc, k, size, false, None).unwrap();
            last = now;
            let clip = rects.clone();
            let (a, b) = (read(&partial), read(&whole));
            let bad = a.chunks(4).zip(b.chunks(4)).enumerate().filter(|(_, (x, y))| x.iter().zip(*y).any(|(p, q)| p.abs_diff(*q) > ROUNDING)).map(|(i, _)| ((i % w as usize) as i32, (i / w as usize) as i32)).collect::<Vec<_>>();
            assert!(bad.is_empty(), "frame {n}: {} pixels differ between the dirty-rect paint and a whole paint, first at {:?}, boxes {clip:?}", bad.len(), bad.first());
        }
        assert!(most_boxes >= 3, "three far-apart pets must stay three boxes, not one across the screen (most boxes in a frame: {most_boxes})");
    }
}

/// Offscreen render helper for the sheets below: `f` paints into a transparent bitmap of `w` x `h` (the overlay's own painter), which is read back
/// and composited over a flat desktop colour with a lighter square for each stand-in icon, then saved as `measurements/ui/<name>`. Returns the raw
/// premultiplied pixels (BGRA, `w * 4` bytes a row) for the asserts. No screen is copied.
pub(crate) fn render_png(name: &str, (w, h): (u32, u32), bg: [u32; 3], icons: &[crate::pet::brain::Item], f: &dyn Fn(&crate::pet::draw::Painter, &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D)) -> Vec<u8> {
    use crate::gfx::Gfx;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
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
        for y in 0..h as usize { for x in 0..w as usize {
            let on_icon = icons.iter().any(|i| (x as f32) >= i.l && (x as f32) < i.r && (y as f32) >= i.t && (y as f32) < i.b);
            let base = if on_icon { [bg[0] + 90, bg[1] + 76, bg[2] + 60] } else { bg };
            let s = &raw[(y * w as usize + x) * 4..(y * w as usize + x) * 4 + 4];
            let a = s[3] as u32;
            for c in 0..3 { sheet[(y * w as usize + x) * 4 + c] = (s[c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[(y * w as usize + x) * 4 + 3] = 255;
        } }
        // (only the two sheets to look at are kept; the progressive-paint checks use this helper just to read pixels back)
        if name == "play4-scribbles.png" || name == "play4-focus.png" || name.starts_with("r5-") || name.starts_with("r7-") {
            let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(name);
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
            frame.WritePixels(h, w * 4, &sheet).unwrap();
            frame.Commit().unwrap();
            enc.Commit().unwrap();
            println!("sheet: {}", out.display());
        }
        raw
    }
}

/// Write a finished BGRA sheet (`w` x `h`, opaque) as `measurements/ui/<name>`: the frog crew's contact sheet of the frog at work.
pub(crate) fn save_sheet(name: &str, w: usize, h: usize, px: &[u8]) {
    use windows::core::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(name);
        let _ = std::fs::create_dir_all(out.parent().unwrap());
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let stream = wic.CreateStream().unwrap();
        stream.InitializeFromFilename(&HSTRING::from(out.as_os_str()), windows::Win32::Foundation::GENERIC_WRITE.0).unwrap();
        let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap();
        enc.Initialize(&stream, WICBitmapEncoderNoCache).unwrap();
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).unwrap();
        let frame = frame.unwrap();
        frame.Initialize(None).unwrap();
        frame.SetSize(w as u32, h as u32).unwrap();
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt).unwrap();
        frame.WritePixels(h as u32, (w * 4) as u32, px).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("sheet: {}", out.display());
    }
}

/// Painted pixels (alpha over 40) of `raw` (`w` pixels a row) inside `r` = (left, top, right, bottom).
pub(crate) fn painted_in(raw: &[u8], w: usize, r: (usize, usize, usize, usize)) -> usize {
    (r.1..r.3).flat_map(|y| (r.0..r.2).map(move |x| (x, y))).filter(|&(x, y)| raw[y * w * 4 + x * 4 + 3] > 40).count()
}

/// Paint `tools` the way `Layer::render` does for `steps` frames of 1/60 s: the whole layer first, then only the boxes of what moved (now and
/// as last drawn), each painted over the previous frame.
fn paint_steps(painter: &crate::pet::draw::Painter, tex: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, tools: &mut crate::pet::tools::Tools, items: &[crate::pet::brain::Item],
    size: (f32, f32), k: f32, steps: usize, each: &mut dyn FnMut(usize, &crate::pet::tools::Tools)) {
    use crate::pet::draw::{dynamic_boxes, merge_boxes, Scene};
    let mut last = vec![];
    for n in 0..=steps {
        if n > 0 { tools.tick(1.0 / 60.0); }
        let sc = Scene { poses: &[], nest: None, colony: &[], tools, items };
        let now = dynamic_boxes(&sc, k, size);
        let rects = if n == 0 { vec![(0, 0, size.0 as i32, size.1 as i32)] } else { merge_boxes(now.iter().chain(last.iter()).copied().collect()) };
        for r in &rects { painter.draw_scene(tex, &sc, k, size, false, Some(*r)).unwrap(); }
        last = now;
        each(n, tools);
    }
}

/// A doodle is drawn progressively on the overlay (the dirty-rect path painted offscreen frame by frame): its painted pixels grow with the
/// drawing time instead of the whole stroke being there from the first frame, and the finished picture equals a whole paint.
#[test]
fn a_stroke_grows_on_the_overlay_frame_by_frame() {
    use crate::pet::tools::{Ink, StrokeSpec, Tools};
    let (w, h, k) = (400u32, 300u32, 1.25f32);
    let mut counts: Vec<usize> = vec![];
    let raw = render_png("play4-grow.png", (w, h), [58, 44, 40], &[], &|painter, tex| {
        let mut t = Tools::default();
        t.add_stroke(StrokeSpec { kind: Ink::Doodle, anchor: None, at: (200.0, 150.0), size: 120.0, color: 0xFF0000, seed: 7, dur: 2.6, text: String::new(), delay: 0.0 });
        let mut seen = vec![];
        paint_steps(painter, tex, &mut t, &[], (w as f32, h as f32), k, 170, &mut |n, _| seen.push(n));
        assert_eq!(seen.len(), 171);
    });
    let _ = &mut counts;
    // the same stroke at four moments, each painted through the steps up to it
    let at = |steps: usize| {
        let r = render_png(&format!("play4-grow-{steps}.png"), (w, h), [58, 44, 40], &[], &|painter, tex| {
            let mut t = Tools::default();
            t.add_stroke(StrokeSpec { kind: Ink::Doodle, anchor: None, at: (200.0, 150.0), size: 120.0, color: 0xFF0000, seed: 7, dur: 2.6, text: String::new(), delay: 0.0 });
            paint_steps(painter, tex, &mut t, &[], (w as f32, h as f32), k, steps, &mut |_, _| {});
        });
        painted_in(&r, w as usize, (0, 0, w as usize, h as usize))
    };
    let (a, b, c, d) = (at(10), at(50), at(100), at(170));
    println!("GROWTH painted pixels at 10, 50, 100, 170 frames: {a} {b} {c} {d}");
    assert!(a > 0 && a * 3 < d && a < b && b < c && c < d, "the stroke is drawn over its time, not all at once: {a} {b} {c} {d}");
    assert_eq!(painted_in(&raw, w as usize, (0, 0, w as usize, h as usize)), d, "the same picture at the end");
}

/// A line of words is written by a wipe from the side it starts on: English from the left, Arabic from the right (never letter by letter,
/// which would break Arabic's joined letters); each painted through the dirty-rect steps, so this is what the overlay shows.
#[test]
fn the_wipe_runs_from_the_side_the_text_starts_on() {
    use crate::pet::tools::{Ink, StrokeSpec, Tools};
    let (w, h, k) = (1000u32, 300u32, 1.25f32);
    let spec = |text: &str, x: f32, y: f32| StrokeSpec { kind: Ink::Words, anchor: None, at: (x, y), size: 30.0, color: 0xFF0000, seed: 50, dur: 2.0, text: text.into(), delay: 0.0 };
    let mut out = vec![];
    for steps in [30usize, 60, 119] {
        let raw = render_png(&format!("play4-wipe-{steps}.png"), (w, h), [58, 44, 40], &[], &|painter, tex| {
            let mut t = Tools::default();
            t.add_stroke(spec("Holiday photos from last year", 40.0, 40.0));
            t.add_stroke(spec("تقرير الشهر الماضي للمشروع", 960.0, 160.0));
            paint_steps(painter, tex, &mut t, &[], (w as f32, h as f32), k, steps, &mut |_, _| {});
        });
        let px = |r| painted_in(&raw, w as usize, r);
        out.push((px((0, 0, 220, 110)), px((220, 0, 520, 110)), px((480, 110, 740, 300)), px((740, 110, 1000, 300))));
    }
    println!("WIPE (en-left, en-right, ar-left, ar-right) at 25 %, 50 %, 100 %: {out:?}");
    // (the lines are about 400 px long: the first 220 px are where a line starts, the rest is its far end)
    let (q, m, e) = (out[0], out[1], out[2]);
    assert!(q.0 > 50 && q.1 * 4 < q.0, "English at a quarter: ink at the left ({}), none yet at the right ({})", q.0, q.1);
    assert!(q.3 > 50 && q.2 * 4 < q.3, "Arabic at a quarter: ink at the right ({}), none yet at the left ({})", q.3, q.2);
    assert!(m.0 > q.0 && m.3 > q.3, "it keeps growing: {q:?} then {m:?}");
    assert!(e.1 > m.1 && e.2 > m.2 && e.1 > 100 && e.2 > 100, "and the far end fills in last: {m:?} then {e:?}");
}

/// The scribble sheet: every kind of scribble, by each animal, in English and in Arabic, as the overlay shows it when done (synthetic file names;
/// stand-in icons) to measurements/ui/play4-scribbles.png. The asserts hold that each group painted something and the signature is below the picture.
#[test]
fn render_the_scribble_sheet() {
    use crate::pet::brain::{Item, Species};
    use crate::pet::icons::Kind;
    use crate::pet::scrawl::{group, others, place, Topic};
    use crate::pet::tools::{Ink, Tools};
    let (w, h, k) = (1900u32, 1100u32, 1.25f32);
    let size = (w as f32, h as f32);
    let colors = [(Species::Frog, 0x3FA34D), (Species::Cricket, 0x8A63D2), (Species::Lizard, 0xE5752F), (Species::Penguin, 0x2F7BD9)];
    // icons for the names: synthetic names only
    let icons: Vec<Item> = ["Holiday Photos", "Budget 2026.xlsx", "تقرير الشهر.docx", "Project Plan.pdf"].iter().enumerate().map(|(i, n)| {
        let kind = if n.contains('.') { Kind::File(n.rsplit('.').next().unwrap().into()) } else { Kind::Folder };
        Item { name: n.to_string(), kind, l: 30.0, t: 30.0 + i as f32 * 130.0, r: 125.0, b: 150.0 + i as f32 * 130.0 }
    }).collect();
    let mut tools = Tools::default();
    let mut sheet_groups: Vec<(Species, Topic, bool, Option<usize>, (f32, f32))> = vec![];
    for (i, &(sp, _)) in colors.iter().enumerate() {
        let o = others(sp);
        let x = 560.0 + (i % 2) as f32 * 620.0;
        let y = 40.0 + (i / 2) as f32 * 520.0;
        sheet_groups.push((sp, Topic::Opinion(o[0]), false, None, (x, y)));
        sheet_groups.push((sp, Topic::Opinion(o[2]), i % 2 == 1, None, (x, y + 150.0)));
        sheet_groups.push((sp, Topic::Tool(i), i >= 2, None, (x, y + 300.0)));
        sheet_groups.push((sp, Topic::Myself, i % 2 == 0, None, (x + 400.0, y)));
        sheet_groups.push((sp, Topic::Plain, false, None, (x + 400.0, y + 150.0)));
    }
    // the names next to the stand-in icons
    for (i, it) in icons.iter().enumerate() {
        let sp = colors[i].0;
        let name = crate::pet::scrawl::name_words(it).unwrap();
        sheet_groups.push((sp, Topic::Name(name), false, Some(i), (0.0, 0.0)));
    }
    for (n, (sp, topic, ar, item, free)) in sheet_groups.iter().enumerate() {
        let color = colors.iter().find(|c| c.0 == *sp).unwrap().1;
        let g = group(*sp, topic, k, color, *ar, 11 + n as u32 * 3);
        // (pushed straight in: this sheet shows more scribbles than the desktop's cap)
        for spec in place(&g, item.map(|i| &icons[i]), *free, size, k) { tools.strokes.push(crate::pet::tools::Stroke { spec, born: 0.0, lost: 0.0 }); }
    }
    tools.tick(30.0);
    let raw = render_png("play4-scribbles.png", (w, h), [58, 44, 40], &icons, &|painter, tex| {
        let sc = crate::pet::draw::Scene { poses: &[], nest: None, colony: &[], tools: &tools, items: &icons };
        painter.draw_scene(tex, &sc, k, size, false, None).unwrap();
    });
    let area = |x0: f32, y0: f32, x1: f32, y1: f32| painted_in(&raw, w as usize, (x0 as usize, y0 as usize, (x1 as usize).min(w as usize), (y1 as usize).min(h as usize)));
    for (n, (sp, topic, _, item, free)) in sheet_groups.iter().enumerate() {
        let g = group(*sp, topic, k, 0, false, 11 + n as u32 * 3);
        let (x, y) = match item { Some(i) => (icons[*i].r + 8.0 * k, icons[*i].t + (icons[*i].b - icons[*i].t) * 0.2), None => *free };
        assert!(area(x, y, x + g.w, y + g.h) > 150, "{sp:?} {topic:?}: nothing painted");
        let sign = g.specs.last().unwrap();
        assert!(matches!(sign.kind, Ink::Sign(_)) && sign.at.1 >= g.h * 0.4, "the signature is below the picture");
    }
}

/// The dirty-rect path with lines of words and rolling toys: English and Arabic lines mid-wipe, a signature that waits for its turn, a doodle,
/// a toy that is thrown across the screen (and deleted at the far side) and a pet with a bubble walking over the lines. Every frame, painting only
/// the boxes of what moved (now and as last drawn, as `Layer::render` does, and the whole layer when the strokes or toys changed) must equal a
/// fresh whole paint pixel for pixel: the cull trusts `text_extent`'s estimate of where the words reach.
#[test]
fn a_dirty_rect_paint_equals_a_whole_paint_with_words_and_toys() {
    use crate::gfx::Gfx;
    use crate::pet::brain::{Pose, PropKind, Species};
    use crate::pet::draw::{dynamic_boxes, merge_boxes, Scene};
    use crate::pet::toybox::{self, ToyBody};
    use crate::pet::tools::{Ink, StrokeSpec, Tools};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (900u32, 400u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mk = || { let mut t = None; gfx.device.CreateTexture2D(&desc, None, Some(&mut t)).unwrap(); t.unwrap() };
        let (partial, whole) = (mk(), mk());
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let (k, size) = (1.25f32, (w as f32, h as f32));
        let words = |text: &str, x: f32, y: f32, kind: Ink, delay: f32| StrokeSpec { kind, anchor: None, at: (x, y), size: 28.0, color: 0xE0583C, seed: 21, dur: 1.2, text: text.into(), delay };
        let mut tools = Tools::default();
        tools.add_stroke(words("Holiday photos from last year", 40.0, 50.0, Ink::Words, 0.0));
        tools.add_stroke(words("تقرير الشهر الماضي للمشروع", 860.0, 130.0, Ink::Words, 0.2));
        tools.add_stroke(words("Froggo", 560.0, 210.0, Ink::Sign(Species::Frog), 0.5));
        tools.add_stroke(words("نوت", 300.0, 300.0, Ink::Sign(Species::Penguin), 0.7));
        tools.add_stroke(StrokeSpec { kind: Ink::Doodle, anchor: None, at: (700.0, 330.0), size: 90.0, color: 0x3FA34D, seed: 4, dur: 1.5, text: String::new(), delay: 0.3 });
        tools.toys.push(ToyBody { id: 1, kind: PropKind::Ball, x: 100.0, y: 250.0, vx: 2200.0, vy: -120.0, spin: 0.0, held: false });
        tools.toys.push(ToyBody { id: 2, kind: PropKind::Leaf, x: 470.0, y: 200.0, vx: 0.0, vy: 0.0, spin: 0.3, held: false });
        let read = |t: &ID3D11Texture2D| -> Vec<u8> {
            let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
            let mut st = None;
            gfx.device.CreateTexture2D(&sd, None, Some(&mut st)).unwrap();
            let st = st.unwrap();
            gfx.ctx.CopyResource(&st, t);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
            let rows: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4).to_vec()).collect();
            gfx.ctx.Unmap(&st, 0);
            rows
        };
        let mut last: Vec<crate::pet::draw::Rect4> = vec![];
        let (mut ids, mut gone_total) = (vec![1u32, 2], 0);
        for n in 0..110 {
            tools.tick(1.0 / 60.0);
            gone_total += toybox::step(&mut tools.toys, 1.0 / 60.0, w as f32, h as f32).len();
            let now_ids: Vec<u32> = tools.toys.iter().map(|t| t.id).collect();
            let pose = Pose { x: 100.0 + n as f32 * 6.0, y: 230.0, heading: 0.3, bubble: (n % 60 < 30).then(|| "Comfy, this Holiday folder!".to_string()), ..Pose::at_rest(Species::Lizard) };
            let poses = [pose];
            let sc = Scene { poses: &poses, nest: None, colony: &[], tools: &tools, items: &[] };
            let now = dynamic_boxes(&sc, k, size);
            // (the layer repaints whole when the set of toys changes, as `still_sig` says)
            let rects = if n == 0 || now_ids != ids { vec![(0, 0, w as i32, h as i32)] } else { merge_boxes(now.iter().chain(last.iter()).copied().collect()) };
            ids = now_ids;
            for r in &rects { painter.draw_scene(&partial, &sc, k, size, false, Some(*r)).unwrap(); }
            painter.draw_scene(&whole, &sc, k, size, false, None).unwrap();
            last = now;
            let (a, b) = (read(&partial), read(&whole));
            // (Direct2D draws an antialiased shape that a clip cuts through a few levels differently from the same shape unclipped: measured on a lone
            // ball, 4 edge pixels of a few percent. Such a pixel is not a leak; a wrong box shows as ink or a clear that is missing, many levels off.)
            let bad = a.chunks(4).zip(b.chunks(4)).enumerate().filter(|(_, (x, y))| x.iter().zip(y.iter()).any(|(p, q)| (*p as i32 - *q as i32).abs() > 24)).map(|(i, _)| ((i % w as usize) as i32, (i / w as usize) as i32)).collect::<Vec<_>>();
            let small = a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count();
            assert!(small < 40, "frame {n}: {small} pixels differ slightly between the dirty-rect paint and a whole paint");
            let detail: Vec<_> = bad.iter().take(5).map(|&(x, y)| { let o = (y as usize * w as usize + x as usize) * 4; (x, y, a[o..o + 4].to_vec(), b[o..o + 4].to_vec()) }).collect();
            assert!(bad.is_empty(), "frame {n}: {} pixels differ between the dirty-rect paint and a whole paint, first at {:?}, boxes {rects:?}, partial vs whole {detail:?}", bad.len(), bad.first());
        }
        assert_eq!(gone_total, 1, "the thrown ball left the screen and was deleted; the leaf at rest stayed");
        assert_eq!(tools.toys.len(), 1);
    }
}

/// The four homes alone, offscreen (the overlay's own bitmap composited over flat colours; no screen is copied), to
/// measurements/ui/homes4-after.png: row 1 empty on a dark ground, row 2 with the animal asleep on it over a light ground (real size,
/// 125 %), row 3 the same homes at 2x for a close look. The asserts hold the numbers: each home paints a real area and stays inside `nest_bbox`.
#[test]
fn render_homes_sheet() {
    use crate::gfx::Gfx;
    use crate::pet::brain::Species;
    use crate::pet::draw::{nest_bbox, NestDraw, Scene};
    use crate::pet::tools::Tools;
    use windows::core::*;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (2200u32, 1100u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let tools = Tools::default();
        let size = (w as f32, h as f32);
        let species = [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin];
        // (row centre y, k, with the animal asleep on it)
        let rows = [(150.0f32, 1.25f32, false), (390.0, 1.25, true), (840.0, 2.5, false)];
        let mut boxes = Vec::new();
        for &(ry, k, pet) in &rows {
            for (i, &sp) in species.iter().enumerate() {
                let (nx, ny) = (290.0 + i as f32 * 540.0, ry);
                let nest = NestDraw { species: sp, x: nx, y: ny, moving: false };
                let b = nest_bbox(&nest, k, size);
                let pose = Pose { x: nx, y: ny + 6.0 * k, heading: sp.home_heading().unwrap_or(0.4), zz: pet, cap: pet && sp == Species::Frog, look: None, scale: k / 1.25, ..Pose::at_rest(sp) };
                let poses = if pet { vec![pose] } else { vec![] };
                let sc = Scene { poses: &poses, nest: Some(nest), colony: &[], tools: &tools, items: &[] };
                painter.draw_scene(&tex, &sc, k, size, false, Some(b)).expect("draw the home");
                boxes.push((sp, k, pet, b));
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
        let stride = map.RowPitch as usize;
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize { for x in 0..w as usize {
            let base = if y < 270 { [44u32, 52, 70] } else if y < 520 { [196, 210, 220] } else { [128, 116, 98] };
            let s = &px[y * stride + x * 4..y * stride + x * 4 + 4];
            let a = s[3] as u32;
            for c in 0..3 { sheet[(y * w as usize + x) * 4 + c] = (s[c] as u32 + base[c] * (255 - a) / 255).min(255) as u8; }
            sheet[(y * w as usize + x) * 4 + 3] = 255;
        } }
        for (sp, k, pet, b) in boxes.iter().filter(|b| !b.2) {
            let n = (b.1..b.3).flat_map(|y| (b.0..b.2).map(move |x| (x, y))).filter(|&(x, y)| px[y as usize * stride + x as usize * 4 + 3] > 40).count() as f32;
            let area = ((b.2 - b.0) * (b.3 - b.1)) as f32;
            assert!(n / area > 0.25, "{sp:?} at {k}x ({pet}): the home paints only {n} of {area} pixels of its box");
            // nothing is painted on the very edge of the box: the box holds the whole drawing
            let edge = (b.0..b.2).flat_map(|x| [(x, b.1), (x, b.3 - 1)]).chain((b.1..b.3).flat_map(|y| [(b.0, y), (b.2 - 1, y)]))
                .filter(|&(x, y)| px[y as usize * stride + x as usize * 4 + 3] > 8).count();
            assert_eq!(edge, 0, "{sp:?} at {k}x: paint reaches the edge of nest_bbox");
        }
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("homes4-after.png");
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
        frame.WritePixels(h, w * 4, &sheet).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("homes sheet: {}", out.display());
    }
}

/// The homes' sheet (`assets/pets/nests.png`) is 2 x 3 cells of 280 x 224: the four homes, then in the third row the front layer painted over
/// the sleeper (the cricket's quilt) and an empty cell. Each cell is painted, and a 4 px band along every cell edge is fully transparent (so
/// filtering never pulls a neighbour's paint into a home, and the drawing stays inside `nest_bbox`). The sheet stays small.
#[test]
fn the_homes_sheet_has_four_painted_cells_with_a_clear_gutter() {
    use windows::core::*;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    const PNG: &[u8] = include_bytes!("../assets/pets/nests.png");
    assert!(PNG.len() < 400_000, "the homes sheet is {} bytes: keep it compact", PNG.len());
    let (w, buf) = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let stream = wic.CreateStream().unwrap();
        stream.InitializeFromMemory(PNG).unwrap();
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
        let conv = wic.CreateFormatConverter().unwrap();
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).unwrap();
        assert_eq!((w, h), (560, 672), "two columns and three rows of 280 x 224");
        let mut buf = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut buf).unwrap();
        (w as usize, buf)
    };
    for (i, name) in ["frog", "cricket", "lizard", "penguin", "cricket front", "(empty)"].into_iter().enumerate() {
        let (x0, y0) = ((i % 2) * 280, (i / 2) * 224);
        let a = |x: usize, y: usize| buf[((y0 + y) * w + x0 + x) * 4 + 3];
        let painted = (0..224).flat_map(|y| (0..280).map(move |x| (x, y))).filter(|&(x, y)| a(x, y) > 40).count();
        match i { 4 => assert!((3_000..14_000).contains(&painted), "{name}: {painted} painted pixels (a quilt, not a whole home)"), 5 => assert_eq!(painted, 0, "the spare cell stays empty"), _ => assert!(painted > 14_000, "{name}: only {painted} painted pixels") }
        let edge = (0..224).flat_map(|y| (0..280).map(move |x| (x, y))).filter(|&(x, y)| (x < 4 || y < 4 || x >= 276 || y >= 220) && a(x, y) > 0).count();
        assert_eq!(edge, 0, "{name}: paint in the 4 px gutter of its cell");
    }
}

/// Hands `f` a painter and a way to paint one scene after another on the same off-screen overlay; each frame goes as raw premultiplied BGRA to
/// the file named by NJW_FILM (a new one when `start`, else to its end). Without that name nothing is written.
pub(crate) fn film(f: &mut dyn FnMut(&crate::pet::draw::Painter, &mut dyn FnMut(&crate::pet::draw::Scene)), start: bool, (w, h): (u32, u32), k: f32) {
    use std::io::Write;
    let Some(out) = std::env::var_os("NJW_FILM") else { return };
    let mut out = std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).write(true).append(!start).truncate(start).open(out).unwrap());
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = crate::gfx::Gfx::new().expect("d3d device");
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let (mut tex, mut st) = (None, None);
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        gfx.device.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc }, None, Some(&mut st)).unwrap();
        let (tex, st) = (tex.unwrap(), st.unwrap());
        let painter = crate::pet::draw::Painter::new(&gfx).expect("painter");
        let mut frame = |sc: &crate::pet::draw::Scene| {
            painter.draw_scene(&tex, sc, k, (w as f32, h as f32), false, None).unwrap();
            gfx.ctx.CopyResource(&st, &tex);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
            for y in 0..h as usize { out.write_all(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4)).unwrap(); }
            gfx.ctx.Unmap(&st, 0);
        };
        f(&painter, &mut frame);
    }
}
