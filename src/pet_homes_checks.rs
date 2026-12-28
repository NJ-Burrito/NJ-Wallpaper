//! The homes as the painter really draws them with their sleepers (round 6): each animal asleep in its own home as the brain puts it to bed,
//! and a colony of three with a home each, tinted like its pet. Writes `measurements/ui/r6-homes-<tag>.png` (`NJW_HOMES_TAG`, "after" by
//! default) for a look by eye; the other tests measure that each sleeper fits inside its home and that a colony pet's home wears its tint.
use crate::pet::brain::{route, snapshot, Pet, Pose, Species, World, SPECIES};
use crate::pet::colony::Mate;
use crate::pet::draw::{nest_bbox, NestDraw, Scene};
use crate::pet::tools::Tools;

const K: f32 = 1.25;
const SIZE: (f32, f32) = (1500.0, 980.0);

/// `homes.len()` pets of one animal, each put to bed (hour 2) in its own home; the poses after they have settled.
fn asleep(sp: Species, homes: &[(f32, f32)]) -> Vec<Pose> {
    let others: Vec<Vec<(f32, f32)>> = (0..homes.len()).map(|i| (0..homes.len()).filter(|&j| j != i).map(|j| homes[j]).collect()).collect();
    let mut pets: Vec<Pet> = homes.iter().enumerate().map(|(i, h)| {
        let mut p = Pet::new(7 + 7919 * (i as u32 + 1), SIZE.0, SIZE.1);
        p.species = sp; p.slot = i as u8; p.place(h.0 + 260.0, h.1 - 110.0);
        p
    }).collect();
    for _ in 0..(150.0 * 30.0) as usize {
        let all = snapshot(&pets);
        for (i, p) in pets.iter_mut().enumerate() {
            let mates: Vec<Mate> = all.iter().filter(|m| m.slot != p.slot).copied().collect();
            let mut w = World::plain(SIZE.0, SIZE.1, K, 2, &[]);
            w.over = true; w.nest = Some(homes[i]); w.other_homes = &others[i]; w.bottom = SIZE.1 - 20.0; w.mates = &mates;
            p.step(1.0 / 30.0, &w);
            p.drain_sfx(); p.drain_events();
        }
        route(&mut pets);
    }
    pets.iter().enumerate().map(|(i, p)| { let mut w = World::plain(SIZE.0, SIZE.1, K, 2, &[]); w.over = true; w.nest = Some(homes[i]); w.other_homes = &others[i]; let mut o = p.pose(&w); o.bubble = None; o }).collect()
}

/// Every group of homes in one frame: (animal, the homes of its colony). The poses go back to front, as the host sends them.
fn frame(painter: &crate::pet::draw::Painter, tex: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D, groups: &[(Species, Vec<(f32, f32)>)]) {
    let tools = Tools::default();
    let mut poses: Vec<Pose> = Vec::new();
    let mut draws: Vec<(u8, NestDraw)> = Vec::new();
    for (sp, homes) in groups {
        poses.extend(asleep(*sp, homes));
        for (i, h) in homes.iter().enumerate() { draws.push((i as u8, NestDraw { species: *sp, x: h.0, y: h.1, moving: false })); }
    }
    poses.sort_by(|a, b| a.y.total_cmp(&b.y));
    let first = draws.remove(0).1;
    let sc = Scene { poses: &poses, nest: Some(first), colony: &draws, tools: &tools, items: &[] };
    painter.draw_scene(tex, &sc, K, SIZE, false, None).unwrap();
}

#[test]
fn render_homes_with_sleepers() {
    let tag = std::env::var("NJW_HOMES_TAG").unwrap_or_else(|_| "after".into());
    let px = crate::pet_checks::render_png("r6-tmp.png", (SIZE.0 as u32, SIZE.1 as u32), [150, 160, 150], &[], &|painter, tex| {
        let mut groups: Vec<(Species, Vec<(f32, f32)>)> = SPECIES.into_iter().enumerate().map(|(i, sp)| (sp, vec![(190.0 + i as f32 * 370.0, 170.0)])).collect();
        groups.push((Species::Frog, vec![(220.0, 520.0), (560.0, 400.0), (480.0, 640.0)]));
        groups.push((Species::Cricket, vec![(950.0, 520.0), (1200.0, 400.0), (1280.0, 640.0)]));
        groups.push((Species::Lizard, vec![(200.0, 860.0), (520.0, 800.0), (760.0, 880.0)]));
        frame(painter, tex, &groups);
    });
    save(&format!("r6-homes-{tag}.png"), SIZE.0 as u32, SIZE.1 as u32, &px, [150, 160, 150]);
}

/// The painted box (left, top, right, bottom) of an overlay read-back (premultiplied BGRA), where the alpha is clearly there.
fn painted_box(px: &[u8], w: usize) -> (i32, i32, i32, i32) {
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (i, p) in px.chunks_exact(4).enumerate() {
        if p[3] > 40 { let (x, y) = ((i % w) as i32, (i / w) as i32); l = l.min(x); r = r.max(x); t = t.min(y); b = b.max(y); }
    }
    (l, t, r, b)
}

/// The animal asleep in its home, as the brain lies it down, fits inside the home's drawing with room at both sides (measured on the real
/// painter's pixels: the home alone, then the sleeper alone). The penguin's igloo is the penguin crew's pose and is not measured here.
#[test]
fn the_sleeper_fits_inside_its_home() {
    for sp in [Species::Frog, Species::Cricket, Species::Lizard] {
        let at = (400.0f32, 330.0f32);
        let size = (800u32, 600u32);
        let tools = Tools::default();
        let home = crate::pet_checks::render_png("r6-tmp.png", size, [0, 0, 0], &[], &|painter, tex| {
            let sc = Scene { poses: &[], nest: Some(NestDraw { species: sp, x: at.0, y: at.1, moving: false }), colony: &[], tools: &tools, items: &[] };
            painter.draw_scene(tex, &sc, K, (size.0 as f32, size.1 as f32), false, None).unwrap();
        });
        let mut pose = asleep(sp, &[at]).remove(0);
        pose.zz = false; pose.cap = false; // the sprite alone (the "z z" and the cap float above it)
        let pet = crate::pet_checks::render_png("r6-tmp.png", size, [0, 0, 0], &[], &|painter, tex| {
            painter.draw_scene(tex, &Scene { poses: &[pose.clone()], nest: None, colony: &[], tools: &tools, items: &[] }, K, (size.0 as f32, size.1 as f32), false, None).unwrap();
        });
        let (h, p) = (painted_box(&home, size.0 as usize), painted_box(&pet, size.0 as usize));
        assert!(p.0 >= h.0 + 12 && p.2 <= h.2 - 12, "{sp:?}: the sleeper spans x {}..{} but its home only {}..{}", p.0, p.2, h.0, h.2);
        assert!(p.3 <= h.3 && p.1 >= h.1, "{sp:?}: the sleeper spans y {}..{} but its home {}..{}", p.1, p.3, h.1, h.3);
    }
}

/// A colony pet's home wears its pet's colour: the second pet's is lighter and the third's darker than the main pet's, the same drawing.
#[test]
fn a_colony_home_wears_its_pets_tint() {
    let tools = Tools::default();
    for sp in SPECIES {
        let mean = |slot: u8| {
            let n = NestDraw { species: sp, x: 400.0, y: 300.0, moving: false };
            let px = crate::pet_checks::render_png("r6-tmp.png", (800, 600), [0, 0, 0], &[], &|painter, tex| {
                let sc = if slot == 0 { Scene { poses: &[], nest: Some(n), colony: &[], tools: &tools, items: &[] } } else { Scene { poses: &[], nest: None, colony: &[(slot, n)], tools: &tools, items: &[] } };
                painter.draw_scene(tex, &sc, K, (800.0, 600.0), false, None).unwrap();
            });
            let (mut sum, mut cnt) = (0.0f64, 0.0f64);
            for p in px.chunks_exact(4).filter(|p| p[3] > 250) { sum += 0.114 * p[0] as f64 + 0.587 * p[1] as f64 + 0.299 * p[2] as f64; cnt += 1.0; }
            (sum / cnt, cnt)
        };
        let (m0, m1, m2) = (mean(0), mean(1), mean(2));
        assert!(m1.0 > m0.0 && m0.0 > m2.0, "{sp:?}: lightness of slots 0, 1, 2 is {:.1}, {:.1}, {:.1}", m0.0, m1.0, m2.0);
        assert!((m1.1 - m0.1).abs() < 40.0 && (m2.1 - m0.1).abs() < 40.0, "{sp:?}: the tinted home is the same drawing");
    }
}

fn save(name: &str, w: u32, h: u32, raw: &[u8], bg: [u32; 3]) {
    use windows::core::*;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    let mut sheet = vec![0u8; (w * h * 4) as usize];
    for i in 0..(w * h) as usize {
        let a = raw[i * 4 + 3] as u32;
        for c in 0..3 { sheet[i * 4 + c] = (raw[i * 4 + c] as u32 + bg[2 - c] * (255 - a) / 255).min(255) as u8; }
        sheet[i * 4 + 3] = 255;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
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
        frame.WritePixels(h, w * 4, &sheet).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
        println!("homes sheet: {}", out.display());
    }
}

/// The four homes in the middle of their own moment, to measurements/ui/r7-home-*.png, and every one of them shows something it does
/// not show at rest, all of it inside its own box.
#[test]
fn every_home_has_a_moment_of_its_own() {
    let size = (1600u32, 420u32);
    for (i, sp) in crate::pet::brain::SPECIES.into_iter().enumerate() {
        let n = NestDraw { species: sp, x: 200.0 + 400.0 * i as f32, y: 240.0, moving: false };
        let shot = |clock: f32| {
            let tools = Tools { clock, ..Tools::default() };
            crate::pet_checks::render_png("tmp.png", size, [58, 44, 40], &[], &|painter, tex| {
                painter.draw_scene(tex, &Scene { poses: &[], nest: Some(n), colony: &[], tools: &tools, items: &[] }, K, (size.0 as f32, size.1 as f32), false, None).unwrap();
            })
        };
        let (rest, live) = (shot(0.0), shot(21.2));
        let b = crate::pet::draw::nest_bbox(&n, K, (size.0 as f32, size.1 as f32));
        let diff: Vec<(i32, i32)> = rest.chunks(4).zip(live.chunks(4)).enumerate().filter(|(_, (p, q))| p != q).map(|(i, _)| ((i as u32 % size.0) as i32, (i as u32 / size.0) as i32)).collect();
        assert!(diff.len() > 60, "{sp:?}: nothing happens ({} pixels)", diff.len());
        assert!(diff.iter().all(|&(x, y)| x >= b.0 && x < b.2 && y >= b.1 && y < b.3), "{sp:?}: its moment leaves its box {b:?}");
    }
    let tools = Tools { clock: 21.2, ..Tools::default() };
    for sp in crate::pet::brain::SPECIES {
        crate::pet_checks::render_png(&format!("r7-home-{sp:?}.png"), (420, 420), [58, 44, 40], &[], &|painter, tex| {
            painter.draw_scene(tex, &Scene { poses: &[], nest: Some(NestDraw { species: sp, x: 210.0, y: 240.0, moving: false }), colony: &[], tools: &tools, items: &[] }, K, (420.0, 420.0), false, None).unwrap();
        });
    }
}
