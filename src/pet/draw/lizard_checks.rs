//! Checks on the lizard's sprite sheet and on the live overlays that sit on it (the lizard crew, 2026-11-30): the body does not jump from frame
//! to frame, nothing touches the cell edge, the pupils and the jaw land on the painted sockets and mouth, the art and the code agree on the
//! stride, the pivot and the eye line, and the open jaw is where the beetle is at the top of the lunge.
use super::*;
use super::super::brain::{Eating, Gait};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

const C: usize = CELL as usize;

/// The lizard sheet as premultiplied BGRA, with its width.
fn sheet() -> (Vec<u8>, usize) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let a = art(Species::Lizard);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let stream = wic.CreateStream().unwrap();
        stream.InitializeFromMemory(a.png).unwrap();
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
        let conv = wic.CreateFormatConverter().unwrap();
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
        let (w, h) = (a.cols as usize * C, a.rows as usize * C);
        let mut buf = vec![0u8; w * h * 4];
        conv.CopyPixels(std::ptr::null(), (w * 4) as u32, &mut buf).unwrap();
        (buf, w)
    }
}

/// Pixel (x, y) of cell (col, row): [b, g, r, a].
fn px(s: &(Vec<u8>, usize), col: usize, row: usize, x: usize, y: usize) -> [u8; 4] {
    let i = ((row * C + y) * s.1 + col * C + x) * 4;
    [s.0[i], s.0[i + 1], s.0[i + 2], s.0[i + 3]]
}

/// Where a point of the head-up art lands in the cell of heading column `col` (cell pixels): scaled, then turned `col` x 45 degrees about the cell centre.
fn cell_xy(art_pt: (f32, f32), col: usize) -> (f32, f32) {
    let g = CELL / UNITS;
    let d = ((art_pt.0 + 40.0) * g - CELL / 2.0, (art_pt.1 + 40.0) * g - CELL / 2.0);
    let (x, y) = apply(rot(col as f32 * PI / 4.0), d);
    (CELL / 2.0 + x, CELL / 2.0 + y)
}

/// Alpha-weighted centre of the whole cell (cell pixels).
fn centroid(s: &(Vec<u8>, usize), col: usize, row: usize) -> (f32, f32) {
    let (mut sw, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64);
    for y in 0..C { for x in 0..C {
        let a = px(s, col, row, x, y)[3] as f64;
        sw += a; sx += a * x as f64; sy += a * y as f64;
    } }
    ((sx / sw) as f32, (sy / sw) as f32)
}

const ROWS: usize = 12; // idle, walkA..walkD, bite, hold, walkAB..walkDA, sleep
/// The rows of one stride, in the order they are shown.
const STRIDE: [usize; 8] = [1, 7, 2, 8, 3, 9, 4, 10];

/// A stride shows all eight walk looks in order, and a sleeper is curled up whatever else it was doing.
#[test]
fn lizard_walk_has_eight_looks_and_sleep_its_own_row() {
    let row = |cycle: f32, zz: bool| row_of(&Pose { anim: Anim::Walk, cycle, zz, ..Pose::at_rest(Species::Lizard) }) as usize;
    let seen: Vec<usize> = (0..8).map(|j| row((j as f32 + 0.5) * PI / 4.0, false)).collect();
    assert_eq!(seen, STRIDE);
    assert_eq!((row(0.3, true), row_of(&Pose { zz: true, ..Pose::at_rest(Species::Lizard) })), (11, 11));
}

/// The sheet has the rows the code counts on.
#[test]
fn lizard_sheet_has_the_rows_the_code_uses() {
    assert_eq!((art(Species::Lizard).cols, art(Species::Lizard).rows), (8, ROWS as u32));
}

/// No pose touches or is cut by its cell edge: the 4 px band (and so the 2 px band, and the 0.5 px the linear filter can reach) is empty in all 96 cells.
#[test]
fn lizard_cells_keep_a_gutter_of_alpha_zero() {
    let s = sheet();
    for row in 0..ROWS { for col in 0..8 {
        for y in 0..C { for x in 0..C {
            if x < 4 || y < 4 || x >= C - 4 || y >= C - 4 {
                assert_eq!(px(&s, col, row, x, y)[3], 0, "row {row} heading {col}: paint at ({x}, {y}) inside the 4 px gutter");
            }
        } }
    } }
}

/// The body does not jump: the middle of the animal moves at most 1 px between consecutive walk frames (including the wrap from the last to the first),
/// and between rest, bite and the walk, at every heading. (The S-curve and the tail beat move mass sideways; the hips swing against the tail so the sum stays.)
#[test]
fn lizard_body_centre_drifts_at_most_one_pixel_between_frames() {
    let s = sheet();
    let mut worst = 0.0f32;
    for col in 0..8 {
        let c: Vec<(f32, f32)> = (0..ROWS).map(|r| centroid(&s, col, r)).collect();
        let d = |a: usize, b: usize| (c[a].0 - c[b].0).hypot(c[a].1 - c[b].1);
        let stride = (0..8).map(|i| (STRIDE[i], STRIDE[(i + 1) % 8]));
        let rest = STRIDE.into_iter().map(|r| (0, r));
        for (a, b) in stride.chain(rest).chain([(0, 5), (5, 1), (5, 3)]) {
            worst = worst.max(d(a, b));
            assert!(d(a, b) <= 1.0, "heading {col}: rows {a} and {b} differ by {:.2} px {:?} {:?}", d(a, b), c[a], c[b]);
        }
        // and the pivot of every turn (the cell centre) is where the mass is
        for (r, &(x, y)) in c.iter().enumerate() {
            // the hold row (6) has no right front limb: the app draws that arm live, so its painted mass sits a few px off the pivot (the anchor is the cell's centre, not the mass)
            let limit = if r == 6 { 4.5 } else { 1.5 };
            assert!((x - CELL / 2.0).hypot(y - CELL / 2.0) <= limit, "heading {col} row {r}: the mass is ({x:.2}, {y:.2}), the pivot (80, 80)");
        }
    }
    println!("lizard worst centre drift between frames: {worst:.2} px");
}

/// The mean colour (r, g, b) of the paint within 4 px of a point of a cell, and whether all of it is solid.
fn patch(s: &(Vec<u8>, usize), col: usize, row: usize, (x, y): (f32, f32)) -> ([f32; 3], bool) {
    let (mut c, mut n, mut solid) = ([0.0f32; 3], 0.0f32, true);
    for dy in -4..=4i32 { for dx in -4..=4i32 {
        if dx * dx + dy * dy > 16 { continue; }
        let p = px(s, col, row, (x.round() as i32 + dx) as usize, (y.round() as i32 + dy) as usize);
        solid &= p[3] == 255;
        for i in 0..3 { c[i] += p[2 - i] as f32; }
        n += 1.0;
    } }
    (c.map(|v| v / n), solid)
}

/// The live pupils and lids sit on the painted eyes: at every heading each awake pose has solid pale iris under the anchor (its blue is near
/// half its red; skin, the sleeper's lid included, has a quarter), and the same iris as the resting pose (so the head has not moved under
/// the pupil). The sleeper's painted lash is where its eyes were.
#[test]
fn lizard_eye_anchors_are_on_the_painted_eyes() {
    let s = sheet();
    for col in 0..8 { for &e in art(Species::Lizard).eyes {
        let at = cell_xy(e, col);
        let (rest, _) = patch(&s, col, 0, at);
        for row in 0..ROWS - 1 {
            let (c, solid) = patch(&s, col, row, at);
            assert!(solid && c[0] > 150.0 && c[0] > c[1] && c[2] > 0.38 * c[0], "row {row} heading {col}: eye anchor {at:?} is not on the iris: {c:?}");
            let off = (0..3).map(|i| (c[i] - rest[i]).abs()).fold(0.0, f32::max);
            assert!(off <= 14.0, "row {row} heading {col}: the eye under the anchor differs from the resting one by {off:.0}: the head moved");
        }
        let (lid, _) = patch(&s, col, ROWS - 1, cell_xy((e.0 - 2.2, e.1 + 3.5), col));
        assert!(lid[2] < 0.33 * lid[0], "heading {col}: the closed lid {lid:?} reads as iris, so the check above proves nothing");
        // the lash (8 art units under the eye's middle; the curled sleeper lies 2.2 left and 3.5 back of the others)
        let (x, y) = cell_xy((e.0 - 2.2, e.1 + 11.5), col);
        let dark = (-2..=2i32).flat_map(|dy| (-2..=2i32).map(move |dx| (dx, dy))).any(|(dx, dy)| { let p = px(&s, col, ROWS - 1, (x.round() as i32 + dx) as usize, (y.round() as i32 + dy) as usize); p[3] == 255 && p[2] < 110 });
        assert!(dark, "heading {col}: no painted lash under the closed eye at ({x:.1}, {y:.1})");
    } }
}

/// The mouth anchor (the jaw's middle, where the open mouth and a beetle meet) is inside the head at every row and heading, and on the red of the
/// open mouth in the bite row.
#[test]
fn lizard_mouth_anchor_is_in_the_head_and_on_the_open_jaw() {
    let s = sheet();
    let snout = art(Species::Lizard).snout;
    for row in 0..ROWS { for col in 0..8 {
        let (x, y) = cell_xy((100.0, 100.0 - snout), col);
        let p = px(&s, col, row, x.round() as usize, y.round() as usize);
        assert!(p[3] == 255, "row {row} heading {col}: the mouth anchor ({x:.1}, {y:.1}) is outside the head: {p:?}");
        if row == 5 { // the open mouth is a pink red: red well above green and blue above it too, which no skin, spot or lip has
            assert!(p[2] as i32 > p[1] as i32 + 60 && p[0] as i32 > p[1] as i32 + 6, "bite, heading {col}: the anchor is not on the mouth: {p:?}");
        }
    } }
    // and the Surprised "o" (0.93 of the way from the pivot) is still inside the head
    for col in 0..8 {
        let (x, y) = cell_xy((100.0, 100.0 - snout * 0.93), col);
        assert_eq!(px(&s, col, 0, x.round() as usize, y.round() as usize)[3], 255, "heading {col}: the surprised mouth is outside the head");
    }
}

/// The model and the code agree: one stride is 4 x LA art units of ground, the model is moved up by DY, and the eyes and the jaw sit where
/// that puts them. (Change the model without the code, or the code without the model, and this fails.)
#[test]
fn lizard_art_and_code_agree_on_stride_pivot_and_eyes() {
    let model = include_str!("../../../tools/pets3d/lizard.py");
    let num = |name: &str| -> f32 {
        let line = model.lines().find(|l| l.starts_with(&format!("{name} = "))).unwrap_or_else(|| panic!("lizard.py has no {name}"));
        line[name.len() + 3..].split('#').next().unwrap().trim().parse().unwrap()
    };
    let (la, dy, ex, ey, jaw) = (num("LA"), num("DY") * 100.0, num("EYE_X") * 100.0, num("EYE_Y") * 100.0, num("JAW_Y") * 100.0);
    let a = art(Species::Lizard);
    let Gait::Scurry { stride, .. } = Species::Lizard.body().gait else { panic!("the lizard scurries") };
    let want = 4.0 * la * a.size / UNITS;
    assert!((stride - want).abs() / want < 0.01, "a stride of {stride} does not match the art's {want:.2} (LA = {la}): the feet would slide on the ground");
    assert!((dy - LIZARD_DY).abs() < 1e-4, "DY in lizard.py is {dy} art units, LIZARD_DY here is {LIZARD_DY}");
    for (&(x, y), side) in a.eyes.iter().zip([-1.0f32, 1.0]) {
        assert!((x - (100.0 + side * ex)).abs() < 1e-3 && (y - (100.0 - ey - dy)).abs() < 1e-3, "eye ({x}, {y}) is not the model's");
    }
    assert!((a.snout - (jaw + dy)).abs() < 1e-3, "snout {} is not the jaw's middle, {}", a.snout, jaw + dy);
}

/// At the top of the lunge the open jaw is on the beetle (the lizard stands 60 units from it, as the brain puts it): within 3 px.
#[test]
fn lizard_jaw_is_on_the_beetle_at_the_top_of_the_lunge() {
    let k = 1.25f32;
    let (x0, y0) = (400.0f32, 300.0f32);
    let target = (x0 + 60.0 * k, y0 + 20.0 * k);
    let heading = (target.1 - y0).atan2(target.0 - x0);
    for t in [0.12f32] {
        let p = Pose { x: x0, y: y0, heading, anim: Anim::Eat(EatKind::Bite), t, eat: Some(Eating { kind: EatKind::Bite, t, target }), fly: Some(target), ..Pose::at_rest(Species::Lizard) };
        let lay = layout(&p, k);
        let off = (lay.mouth.0 - target.0).hypot(lay.mouth.1 - target.1);
        println!("lizard jaw to beetle at the top of the lunge: {off:.2} px");
        assert!(off <= 3.0, "the jaw is {off:.1} px from the beetle");
        assert_eq!(row_of(&p), 5, "the jaw is open");
    }
}

/// Writes premultiplied BGRA pixels (`w * 4` bytes a row) as a PNG over a flat colour, for a look by eye.
pub(crate) fn save_png(out: &std::path::Path, (w, h): (u32, u32), raw: &[u8], bg: [u32; 3]) {
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::core::HSTRING;
    let mut flat = vec![0u8; raw.len()];
    for (i, p) in raw.chunks(4).enumerate() {
        let a = p[3] as u32;
        for c in 0..3 { flat[i * 4 + c] = (p[c] as u32 + bg[c] * (255 - a) / 255).min(255) as u8; }
        flat[i * 4 + 3] = 255;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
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
        frame.WritePixels(h, w * 4, &flat).unwrap();
        frame.Commit().unwrap();
        enc.Commit().unwrap();
    }
}

/// Round 5 look-by-eye sheet: the lizard through the real painter (feet in every walk frame, the bite, then each mood face seen from four sides)
/// to measurements/ui/r5-lizard-<tag>.png (`NJW_R5_TAG`, default "after"). No asserts beyond that it paints.
#[test]
fn lizard_r5_live_sheet() {
    let tag = std::env::var("NJW_R5_TAG").unwrap_or_else(|_| "after".into());
    let (w, h, k) = (2400u32, 1740u32, 2.0f32);
    let faces = [Face::Happy, Face::Annoyed, Face::Angry, Face::Dizzy, Face::Surprised, Face::Resigned, Face::Hungry];
    let raw = crate::pet_checks::render_png("r5-scratch.png", (w, h), [38, 60, 90], &[], &|painter, tex| {
        let cell = |c: usize, r: usize| (150.0 + c as f32 * 300.0, 190.0 + r as f32 * 340.0);
        let mut poses = vec![];
        for c in 0..4 { let (x, y) = cell(c, 0); poses.push(Pose { x, y, heading: -FRAC_PI_2, anim: Anim::Walk, cycle: c as f32 * FRAC_PI_2 + 0.1, look: Some((0.0, -0.5)), ..Pose::at_rest(Species::Lizard) }); }
        let (x, y) = cell(4, 0);
        poses.push(Pose { x, y, heading: -FRAC_PI_2, look: Some((0.0, -0.5)), ..Pose::at_rest(Species::Lizard) });
        let (x, y) = cell(5, 0);
        poses.push(Pose { x, y, heading: 0.0, anim: Anim::Walk, cycle: 0.1, look: Some((0.5, 0.0)), ..Pose::at_rest(Species::Lizard) });
        let (x, y) = cell(6, 0);
        poses.push(Pose { x, y, heading: 0.9, anim: Anim::Held, t: 0.05, look: Some((0.5, 0.2)), ..Pose::at_rest(Species::Lizard) });
        for (r, hd) in [-FRAC_PI_2, FRAC_PI_2, 0.0].into_iter().enumerate() {
            for (c, f) in faces.iter().enumerate() {
                let (x, y) = cell(c, r + 1);
                poses.push(Pose { x, y, heading: hd, face: *f, fx: 1.0, look: Some((0.3, -0.3)), ..Pose::at_rest(Species::Lizard) });
            }
        }
        for c in 0..8 {
            let (x, y) = cell(c, 4);
            poses.push(Pose { x, y, heading: -FRAC_PI_2, anim: Anim::Walk, cycle: (c as f32 + 0.5) * PI / 4.0, look: Some((0.0, -0.5)), ..Pose::at_rest(Species::Lizard) });
        }
        let (x, y) = cell(7, 0);
        poses.push(Pose { x, y, heading: -FRAC_PI_2, zz: true, face: Face::Sated, ..Pose::at_rest(Species::Lizard) });
        painter.draw(tex, &poses, k, (w as f32, h as f32), false).expect("draw");
    });
    save_png(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join(format!("r5-lizard-{tag}.png")), (w, h), &raw, [38, 60, 90]);
}
