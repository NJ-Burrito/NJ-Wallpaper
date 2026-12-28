//! Checks on the penguin's painted sheet and on how `draw.rs` lays its overlays on it (child module of `draw`, so it sees the
//! private layout). The sheet is decoded with WIC like the app does, as straight (not premultiplied) BGRA.
use super::*;
use super::super::brain::Eating;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

const C: usize = CELL as usize;
const K: f32 = CELL / (UNITS * 1.0); // sheet pixels per art unit (the art spans UNITS units in one 160 px cell)
const ROWS: [&str; 12] = ["idle", "stepL", "stepR", "flap", "dip", "toss", "slide", "dangle", "arm", "sleep", "stepL-half", "stepR-half"];

struct Sheet { w: usize, px: Vec<u8> }
impl Sheet {
    fn load() -> Sheet {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = wic.CreateStream().unwrap();
            stream.InitializeFromMemory(art(Species::Penguin).png).unwrap();
            let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
            let conv = wic.CreateFormatConverter().unwrap();
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
            let (mut w, mut h) = (0u32, 0u32);
            conv.GetSize(&mut w, &mut h).unwrap();
            let mut px = vec![0u8; (w * h * 4) as usize];
            conv.CopyPixels(std::ptr::null(), w * 4, &mut px).unwrap();
            Sheet { w: w as usize, px }
        }
    }
    /// BGRA at (x, y) of cell (col, row).
    fn at(&self, col: usize, row: usize, x: usize, y: usize) -> [u8; 4] {
        let i = ((row * C + y) * self.w + col * C + x) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    fn alpha(&self, col: usize, row: usize, x: usize, y: usize) -> u8 { self.at(col, row, x, y)[3] }
    /// Bounding box (x0, y0, x1, y1) of the pixels above `min` alpha in a cell, limited to the rows `y0..y1`.
    fn bbox(&self, col: usize, row: usize, min: u8, ys: std::ops::Range<usize>) -> Option<(usize, usize, usize, usize)> {
        let (mut x0, mut y0, mut x1, mut y1) = (C, C, 0, 0);
        for y in ys { for x in 0..C { if self.alpha(col, row, x, y) > min { x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); } } }
        (x1 >= x0 && y1 >= y0).then_some((x0, y0, x1, y1))
    }
    /// The colour at an art-unit point of a cell, as (r, g, b, a).
    fn art_px(&self, col: usize, row: usize, p: (f32, f32)) -> (i32, i32, i32, i32) {
        let (x, y) = (((p.0 + 40.0) * K).round() as usize, ((p.1 + 40.0) * K).round() as usize);
        let b = self.at(col, row, x, y);
        (b[2] as i32, b[1] as i32, b[0] as i32, b[3] as i32)
    }
}
/// Where the dangle (row 7) puts an art point: the whole figure is stretched about its feet, (100, 183).
fn at_row(row: usize, e: (f32, f32)) -> (f32, f32) { if row == 7 { (100.0 + (e.0 - 100.0) * 0.97, 183.0 + (e.1 - 183.0) * 1.08) } else { e } }

/// No pose touches or is cut by its cell: nothing in the 2 px band at the cell edge (so linear filtering never reads the
/// neighbour) and at least 4 px of clear gutter round the paint.
#[test]
fn penguin_cells_keep_a_clear_gutter() {
    let s = Sheet::load();
    assert_eq!((s.w, art(Species::Penguin).rows as usize), (3 * C, 12));
    for row in 0..12 { for col in 0..3 {
        let edge = (0..C).flat_map(|i| [(i, 0), (i, 1), (i, C - 1), (i, C - 2), (0, i), (1, i), (C - 1, i), (C - 2, i)]).map(|(x, y)| s.alpha(col, row, x, y)).max().unwrap();
        assert_eq!(edge, 0, "{} col {col}: alpha {edge} in the 2 px band at the cell edge", ROWS[row]);
        let (x0, y0, x1, y1) = s.bbox(col, row, 8, 0..C).expect("an empty cell");
        let gutter = x0.min(y0).min(C - 1 - x1).min(C - 1 - y1);
        assert!(gutter >= 4, "{} col {col}: only {gutter} px of gutter", ROWS[row]);
    } }
}

/// The gait frames (idle, step left, step right, flap) hold the body in place: the head and hat stay within 1 px of the idle
/// frame's, in every view, and every standing frame (steps, flap, dip, toss) keeps a foot on the same ground line.
#[test]
fn penguin_frames_stay_registered_and_on_the_ground() {
    let s = Sheet::load();
    // head and hat, in the rows above the flippers and scarf: centre x and top y
    let head = |col, row| { let (x0, y0, x1, _) = s.bbox(col, row, 40, 44..58).unwrap(); ((x0 + x1) as f32 / 2.0, y0 as f32) };
    let top = |col, row| s.bbox(col, row, 40, 0..C).unwrap().1 as f32;
    let ground = |col, row| s.bbox(col, row, 40, 0..C).unwrap().3 as f32;
    for col in 0..3 {
        let (hx, _) = head(col, 0);
        let (t0, g0) = (top(col, 0), ground(col, 0));
        for row in [1, 2, 3, 8, 10, 11] {
            let (x, _) = head(col, row);
            assert!((x - hx).abs() <= 1.0, "{} col {col}: the head moved {:.1} px sideways from idle", ROWS[row], x - hx);
            assert!((top(col, row) - t0).abs() <= 1.0, "{} col {col}: the hat top moved {:.1} px", ROWS[row], top(col, row) - t0);
        }
        for row in [0, 1, 2, 3, 4, 5, 8, 10, 11] {
            assert!((ground(col, row) - g0).abs() <= 1.0, "{} col {col}: the feet are {:.1} px off the idle ground line", ROWS[row], ground(col, row) - g0);
        }
        // the belly slide lies on the ground: its lowest paint is the ground line too
        assert!((ground(col, 6) - g0).abs() <= 2.0, "slide col {col}: {:.1} px off the ground line", ground(col, 6) - g0);
        // asleep: it sits on the same ground line, a little lower than it stands (it is squat) and not wider than a cell
        assert!((ground(col, 9) - g0).abs() <= 2.0, "sleep col {col}: {:.1} px off the ground line", ground(col, 9) - g0);
        assert!(top(col, 9) > t0 + 12.0, "sleep col {col}: not squat, its top is {:.1} px below the standing one", top(col, 9) - t0);
    }
}

/// Round 6: asleep it is a tucked ball, not the standing bird squashed. The paint is no wider than the igloo's doorway tunnel (50 units; a sheet
/// pixel is 0.75 units), both lids are painted shut (a dark lash line where each eye is, no open socket), and the hat is pulled down over the
/// head: its brim lies well below the standing bird's.
#[test]
fn penguin_asleep_is_a_tucked_ball_with_shut_eyes() {
    let s = Sheet::load();
    let dark = |p: (i32, i32, i32, i32)| p.3 > 200 && p.0.max(p.1).max(p.2) < 90;
    for col in 0..3 {
        let (x0, _, x1, _) = s.bbox(col, 9, 40, 0..C).unwrap();
        let width = (x1 - x0 + 1) as f32 * 0.75;
        assert!(width <= 50.0, "asleep col {col}: {width:.1} units wide, the doorway tunnel is 50");
        // lids: the lash line's middle, under the brim, in both eyes
        for ex in [88.0f32, 118.0] {
            let n = (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy))).filter(|&(dx, dy)| dark(s.art_px(col, 9, (ex + dx as f32, 126.0 + dy as f32)))).count();
            assert!(n >= 3, "asleep col {col}: no shut lid at ({ex}, 126)");
        }
        for &e in art(Species::Penguin).eyes { assert!(!(|p: (i32, i32, i32, i32)| p.3 > 200 && p.2 >= p.0 && p.0.min(p.1).min(p.2) > 170)(s.art_px(col, 9, e)), "asleep col {col}: an open eye at {e:?}"); }
        // the hat's knitted brim (red, opaque) is below the standing bird's (its brim ends above art y 85)
        let wool = |p: (i32, i32, i32, i32)| p.3 > 200 && p.0 > 100 && p.1 < 90 && p.2 < 90; // red wool, not the orange beak
        let low = |c: usize, row: usize| (20..150).filter(|&y| wool(s.art_px(c, row, (100.0, y as f32)))).max().expect("no brim");
        assert!(low(0, 0) < 85, "standing: the brim is at {}", low(0, 0));
        let brim = low(col, 9);
        assert!(brim >= 105, "asleep col {col}: the brim is at {brim}, the hat is not pulled down");
    }
}

/// The live overlays sit on what is painted: each eye socket (empty, light) is under the anchor, the back of the head has none,
/// and the beak anchor is on the beak.
#[test]
fn penguin_overlay_anchors_are_on_the_painting() {
    let s = Sheet::load();
    let a = art(Species::Penguin);
    let socket = |p: (i32, i32, i32, i32)| p.3 > 200 && p.2 >= p.0 && p.0.min(p.1).min(p.2) > 170; // opaque, bluish white
    let beak = |p: (i32, i32, i32, i32)| p.3 > 200 && p.0 > 130 && p.0 - p.1 > 25 && p.1 - p.2 > 25; // opaque warm orange / brown (not the cream belly, the red hat or the blue body)
    for row in [0usize, 1, 2, 3, 7, 8, 10, 11] {
        for &e in a.eyes { let e = at_row(row, e); assert!(socket(s.art_px(0, row, e)), "{} front: no socket under {e:?}: {:?}", ROWS[row], s.art_px(0, row, e)); }
        let e = at_row(row, SIDE_EYE);
        assert!(socket(s.art_px(1, row, e)), "{} side: no socket under {e:?}: {:?}", ROWS[row], s.art_px(1, row, e));
        // the back view paints no eyes: the front sockets' spots are plain body there
        for &e in a.eyes { let p = s.art_px(2, row, at_row(row, e)); assert!(!socket(p), "{} back view has an eye at {e:?}: {p:?}", ROWS[row]); }
        let (bf, bs) = (at_row(row, BEAK_FRONT), at_row(row, BEAK_SIDE));
        assert!(beak(s.art_px(0, row, bf)), "{} front: no beak under {bf:?}: {:?}", ROWS[row], s.art_px(0, row, bf));
        assert!(beak(s.art_px(1, row, bs)), "{} side: no beak under {bs:?}: {:?}", ROWS[row], s.art_px(1, row, bs));
    }
}

fn pose(heading: f32, f: impl Fn(Pose) -> Pose) -> Pose { f(Pose { x: 500.0, y: 400.0, heading, ..Pose::at_rest(Species::Penguin) }) }

/// The beak anchor follows the sprite's own transform: straight below the pet's middle seen from the front at any nearby heading,
/// mirrored when it faces left, and level with the sprite's beak (not at the face) from the side.
#[test]
fn penguin_mouth_follows_the_beak() {
    let k = 1.25;
    for h in [0.9f32, FRAC_PI_2, 2.2] {
        let l = layout(&pose(h, |p| p), k);
        assert_eq!(l.col, 0);
        assert!((l.mouth.0 - l.at.0).abs() < 1e-3, "front view at heading {h}: the mouth is {} px off the middle", l.mouth.0 - l.at.0);
    }
    let (r, l) = (layout(&pose(0.0, |p| p), k), layout(&pose(PI, |p| p), k));
    assert_eq!((r.col, l.col), (1, 1));
    assert!((r.mouth.0 - r.at.0 + (l.mouth.0 - l.at.0)).abs() < 1e-3 && (r.mouth.1 - l.mouth.1).abs() < 1e-3, "left is not the mirror of right");
    // seen from the side the beak is a long way in front of the middle: about 57 art units
    assert!((r.mouth.0 - r.at.0 - (BEAK_SIDE.0 - 100.0) * r.u).abs() < 1e-3);
    // the sockets are in the sprite's own space (the flip is in its matrix): the same left and right, and the matrix turns it round
    assert!(r.eyes[0] == l.eyes[0] && r.m[0] > 0.0 && l.m[0] < 0.0);
}

/// The waddle rolls the body about its feet, and whichever foot is down stays exactly on the ground line.
#[test]
fn penguin_planted_foot_stays_on_the_ground() {
    let k = 1.25;
    for h in [FRAC_PI_2, 0.0, PI] {
        for n in 0..64 {
            let p = pose(h, |p| Pose { anim: Anim::Walk, cycle: n as f32 * 0.1, ..p });
            let l = layout(&p, k);
            let feet = if l.col == 1 { FOOT_X_SIDE } else { FOOT_X_FRONT };
            // the screen y of each foot: a point on the sprite's ground line, `x` units either side of the middle
            let low = feet.iter().map(|x| l.at.1 + apply(l.m, (x * l.u, 0.0)).1).fold(f32::MIN, f32::max);
            assert!((low - p.y).abs() < 1e-3, "heading {h} cycle {}: the planted foot is {:.3} px off the ground", p.cycle, low - p.y);
        }
    }
}

/// The hit mask follows the drawn pixels under every transform the penguin gets (roll, sway, flip, stretch): every well-painted
/// pixel of the cell that `layout` picks is a hit, and a spot well outside the sprite is not.
#[test]
fn penguin_hit_mask_follows_the_drawn_pixels() {
    let s = Sheet::load();
    let mut mask = Vec::new();
    for r in 0..art(Species::Penguin).rows as usize {
        let mut band = vec![0u8; 3 * C * C * 4];
        band.copy_from_slice(&s.px[r * C * s.w * 4..(r + 1) * C * s.w * 4]);
        mask.extend(build_mask(&band, 3));
    }
    let k = 1.25;
    let eat = |t: f32| Some(Eating { kind: EatKind::Swallow, t, target: (0.0, 0.0) });
    let poses = [
        ("idle front", pose(FRAC_PI_2, |p| p)), ("idle side", pose(0.0, |p| p)), ("idle side left", pose(PI, |p| p)), ("idle back", pose(-FRAC_PI_2, |p| p)),
        ("step", pose(FRAC_PI_2, |p| Pose { anim: Anim::Walk, cycle: 1.2, ..p })), ("half step", pose(FRAC_PI_2, |p| Pose { anim: Anim::Walk, cycle: 0.5, ..p })), ("half step right", pose(0.0, |p| Pose { anim: Anim::Walk, cycle: -0.5, ..p })), ("step right", pose(0.0, |p| Pose { anim: Anim::Walk, cycle: -1.2, ..p })),
        ("flap", pose(FRAC_PI_2, |p| Pose { anim: Anim::Air, lift: 20.0, ..p })),
        ("dip", pose(0.0, |p| Pose { anim: Anim::Eat(EatKind::Swallow), eat: eat(0.1), t: 0.1, ..p })),
        ("toss", pose(PI, |p| Pose { anim: Anim::Eat(EatKind::Swallow), eat: eat(0.4), t: 0.4, ..p })),
        ("slide", pose(0.0, |p| Pose { anim: Anim::Slide, ..p })), ("slide front", pose(FRAC_PI_2, |p| Pose { anim: Anim::Slide, ..p })),
        ("held", pose(FRAC_PI_2, |p| Pose { anim: Anim::Held, t: 0.02, lift: 40.0, ..p })),
        // round 5: the arm row (the gear on the right, on the left, in the side view) and the sleeping pose
        ("write right", pose(FRAC_PI_2, |p| Pose { gear: Some(Gear::Marker { tip: (p.x + 60.0, p.y - 10.0), color: 0xFF0000 }), ..p })),
        ("write left", pose(FRAC_PI_2, |p| Pose { gear: Some(Gear::Marker { tip: (p.x - 60.0, p.y - 10.0), color: 0xFF0000 }), ..p })),
        ("net side", pose(0.0, |p| Pose { gear: Some(Gear::Net { at: (p.x + 60.0, p.y - 10.0), swing: 0.5 }), ..p })),
        ("net side left", pose(PI, |p| Pose { gear: Some(Gear::Net { at: (p.x - 60.0, p.y - 10.0), swing: 0.5 }), ..p })),
        ("asleep", pose(0.0, |p| Pose { zz: true, ..p })), ("asleep back", pose(-FRAC_PI_2, |p| Pose { zz: true, ..p })),
    ];
    for (name, p) in poses {
        let l = layout(&p, k);
        let (w, h) = (l.dest.right - l.dest.left, l.dest.bottom - l.dest.top);
        let (mut n, mut missed) = (0, 0);
        for y in (0..C).step_by(3) { for x in (0..C).step_by(3) {
            if s.alpha(l.col as usize, l.row as usize, x, y) < 200 { continue; }
            let local = (l.dest.left + (x as f32 + 0.5) / CELL * w, l.dest.top + (y as f32 + 0.5) / CELL * h);
            let v = apply(l.m, local);
            n += 1;
            if !hit_mask(&mask, &p, k, (l.at.0 + v.0, l.at.1 + v.1)) { missed += 1; }
        } }
        assert!(n > 200 && missed == 0, "{name}: {missed} of {n} painted pixels are not hits");
        assert!(!hit_mask(&mask, &p, k, (l.at.0 + 400.0, l.at.1)), "{name}: far away is a hit");
    }
}

/// The marks and the bubble sit on the head: a penguin on its belly is much lower than a standing one, and `top_of` says so.
#[test]
fn penguin_head_height_follows_the_pose() {
    let s = Sheet::load();
    let ground = s.bbox(1, 0, 40, 0..C).unwrap().3 as f32;
    for (col, heading) in [(1usize, 0.0f32), (0, FRAC_PI_2)] {
        let standing = pose(heading, |p| p);
        assert_eq!(top_of(&standing), Species::Penguin.body().top);
        let sliding = pose(heading, |p| Pose { anim: Anim::Slide, ..p });
        let drawn = (ground - s.bbox(col, 6, 40, 0..C).unwrap().1 as f32) * 120.0 / CELL; // logical units at k = 1
        assert!((top_of(&sliding) - drawn).abs() <= 3.0, "col {col}: the slide is {drawn:.1} tall, top_of says {}", top_of(&sliding));
        let hat = (ground - s.bbox(col, 0, 40, 0..C).unwrap().1 as f32) * 120.0 / CELL;
        assert!((Species::Penguin.body().top - hat).abs() <= 3.0, "col {col}: the standing penguin is {hat:.1} tall, body.top says {}", Species::Penguin.body().top);
    }
}

/// While the fish is in the beak (from the toss on) the ground fish is not drawn twice, and the dip reaches the fish: the beak of the
/// dip pose ends within a few pixels of where the brain stands the feet from it.
#[test]
fn penguin_dip_beak_reaches_the_fish() {
    let s = Sheet::load();
    // the beak's tip in the side-view dip: the orange pixel farthest to the right and above the feet
    let mut tip = (0usize, 0usize);
    for y in 70..110 { for x in 0..C { let b = s.at(1, 4, x, y); if b[3] > 200 && b[2] > 190 && b[1] > 115 && b[0] < 150 && b[2] as i32 - b[0] as i32 > 70 && x > tip.0 { tip = (x, y); } } }
    assert!(tip.0 > 100, "no beak found in the dip");
    // distance from the feet's middle (cell centre x = 80, ground line at 183 art units) in units of the pet's logical size at k = 1 (cell = 120)
    let (dx, dy) = ((tip.0 as f32 + 0.5 - 80.0) * 120.0 / CELL, ((183.0 + 40.0) * K - tip.1 as f32 - 0.5) * 120.0 / CELL);
    // the fish: its head is 8.5 units left of its middle; the brain stands the feet 48 right/left of it and 27 below
    let (want_dx, want_dy) = (48.0 - 8.5, 27.0);
    assert!((dx - want_dx).abs() < 4.0 && (dy - want_dy).abs() < 5.0, "beak tip at ({dx:.1}, {dy:.1}) vs the fish at ({want_dx:.1}, {want_dy:.1})");
}

/// Renders the penguin in the poses that matter (gait, held and startled, dip with the fish, toss, slide, left and right) through the
/// real painter, live pupils and mouth included, to measurements/ui/penguin-fix-live.png for a look by eye.
#[test]
fn penguin_live_sheet() {
    use crate::gfx::Gfx;
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let gfx = Gfx::new().expect("d3d device");
        let (w, h) = (1800u32, 1140u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex)).unwrap();
        let tex = tex.unwrap();
        let mut rtv = None;
        gfx.device.CreateRenderTargetView(&tex, None, Some(&mut rtv)).unwrap();
        gfx.ctx.ClearRenderTargetView(&rtv.unwrap(), &[0.16, 0.30, 0.45, 1.0]);
        let painter = Painter::new(&gfx).expect("painter");
        let k = 1.8;
        let kp = k;
        let sw = |t: f32| Some(Eating { kind: EatKind::Swallow, t, target: (0.0, 0.0) });
        let at = |row: usize, n: usize, f: &dyn Fn(Pose) -> Pose| { let p = Pose { x: 110.0 + n as f32 * 220.0, y: 250.0 + row as f32 * 380.0, ..Pose::at_rest(Species::Penguin) }; f(p) };
        let fish = |p: &Pose, dir: f32| Some((p.x + dir * 48.0 * kp, p.y - 27.0 * kp));
        let mut poses = vec![
            at(0, 0, &|p| Pose { heading: FRAC_PI_2, ..p }), at(0, 1, &|p| Pose { heading: 0.0, ..p }), at(0, 2, &|p| Pose { heading: -FRAC_PI_2, ..p }),
            at(0, 3, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Walk, cycle: 1.2, ..p }), at(0, 4, &|p| Pose { heading: PI, anim: Anim::Walk, cycle: -1.2, ..p }),
            at(0, 5, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Air, lift: 20.0, ..p }),
            at(0, 6, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Held, t: 0.02, lift: 42.0, face: Face::Surprised, look: Some((0.0, 0.5)), ..p }),
            at(0, 7, &|p| Pose { heading: 0.0, anim: Anim::Held, t: 0.16, lift: 42.0, face: Face::Surprised, look: Some((0.7, 0.2)), ..p }),
        ];
        let dip = at(1, 0, &|p| Pose { heading: 0.0, anim: Anim::Eat(EatKind::Swallow), eat: sw(0.1), t: 0.1, ..p });
        let dip = Pose { fly: fish(&dip, 1.0), ..dip };
        let toss = at(1, 1, &|p| Pose { heading: 0.0, anim: Anim::Eat(EatKind::Swallow), eat: sw(0.45), t: 0.45, ..p });
        let toss = Pose { fly: fish(&toss, 1.0), ..toss };
        poses.extend([dip, toss,
            at(1, 2, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Eat(EatKind::Swallow), eat: sw(0.45), t: 0.45, ..p }),
            at(1, 3, &|p| Pose { heading: 0.0, anim: Anim::Slide, ..p }), at(1, 4, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Slide, ..p }),
            at(1, 5, &|p| Pose { heading: PI, face: Face::Surprised, look: Some((-0.6, 0.2)), ..p }),
            at(1, 6, &|p| Pose { heading: FRAC_PI_2, face: Face::Surprised, look: Some((0.0, 0.5)), ..p }),
            at(1, 7, &|p| Pose { heading: FRAC_PI_2, zz: true, look: None, ..p }),
            // the half steps, a blink, lids with a mood, and the flipper drawn live with the pen
            at(2, 0, &|p| Pose { heading: FRAC_PI_2, anim: Anim::Walk, cycle: 0.5, ..p }), at(2, 1, &|p| Pose { heading: 0.0, anim: Anim::Walk, cycle: -0.5, ..p }),
            at(2, 2, &|p| Pose { heading: FRAC_PI_2, look: None, ..p }), at(2, 3, &|p| Pose { heading: 0.0, look: None, ..p }),
            at(2, 4, &|p| Pose { heading: FRAC_PI_2, face: Face::Angry, look: Some((0.3, 0.2)), ..p }), at(2, 5, &|p| Pose { heading: FRAC_PI_2, face: Face::Happy, look: Some((0.0, 0.3)), ..p }),
            at(2, 6, &|p| Pose { heading: FRAC_PI_2, gear: Some(Gear::Marker { tip: (p.x + 70.0, p.y - 20.0), color: 0xD9584A }), look: Some((0.8, 0.3)), ..p }),
            at(2, 7, &|p| Pose { heading: 0.0, gear: Some(Gear::Marker { tip: (p.x + 70.0, p.y - 30.0), color: 0xD9584A }), look: Some((0.8, 0.3)), ..p })]);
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
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("measurements").join("ui").join("penguin-fix-live.png");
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
        println!("live sheet: {}", out.display());
    }
}

/// The arm row leaves the working flipper to the painter: the viewer's right flipper (front, back) is not in the sheet there but the left one
/// is, and the egg's edge is under the live flipper's root, so it grows out of the body.
#[test]
fn penguin_arm_row_leaves_the_working_flipper_to_the_painter() {
    let s = Sheet::load();
    let a = |col: usize, row: usize, p: (f32, f32)| s.art_px(col, row, p).3;
    for col in [0usize, 2] {
        assert!(a(col, 0, (172.0, 140.0)) > 200, "idle col {col}: the right flipper is painted (the check's spot is on it)");
        assert_eq!(a(col, 8, (172.0, 140.0)), 0, "arm col {col}: the right flipper must be left out");
        assert!(a(col, 8, (28.0, 140.0)) > 200, "arm col {col}: the left flipper stays");
        assert!(a(col, 8, (150.0, 112.0)) > 200, "arm col {col}: the body is under the live flipper's root");
    }
    // the live root is drawn on the egg's edge: just outside it is empty, just inside it is body
    for col in [0usize, 2] { assert_eq!(a(col, 8, (172.0, 112.0)), 0); }
}

/// The sleeping pose is the same picture in every column (the layout always shows the front), with closed eyes (no empty socket to put a
/// pupil in), and a pet asleep is drawn from it whichever way it faces.
#[test]
fn penguin_asleep_is_the_squat_front_picture() {
    let k = 1.25;
    for h in [0.0f32, PI, FRAC_PI_2, -FRAC_PI_2] {
        let p = pose(h, |p| Pose { zz: true, ..p });
        let l = layout(&p, k);
        assert_eq!((l.col, l.row, l.live_eyes), (0, 9, false), "heading {h}: asleep is row 9, front view, no live eyes");
        assert_eq!(l.m[0], 1.0, "heading {h}: not turned round");
    }
    assert_ne!(row_of(&pose(0.0, |p| Pose { zz: true, anim: Anim::Held, ..p })), 9, "picked up while asleep is the dangle, not the bed");
    // it sits lower than it stands: the marks and the bubble come down with it
    assert!(top_of(&pose(0.0, |p| Pose { zz: true, ..p })) < top_of(&pose(0.0, |p| p)) - 10.0);
    let s = Sheet::load();
    for col in 0..3 {
        let (_, _, _, g1) = s.bbox(col, 9, 40, 0..C).unwrap();
        let (_, t1, _, _) = s.bbox(0, 9, 40, 0..C).unwrap();
        assert!(g1 > 100 && t1 > 40, "col {col}: the sleeper fills its cell: {t1}..{g1}");
    }
}

/// The gear row follows the gear: `arm_on_left` picks the turned-round sprite when the pen or the net is on the viewer's left, and the
/// arm row is only for the poses that stand or step (a pet in the air or on its belly keeps its own picture).
#[test]
fn penguin_gear_picks_the_arm_row_and_its_side() {
    let k = 1.25;
    let marker = |dx: f32| pose(FRAC_PI_2, |p| Pose { gear: Some(Gear::Marker { tip: (p.x + dx, p.y - 10.0), color: 0 }), ..p });
    let (r, l) = (layout(&marker(50.0), k), layout(&marker(-50.0), k));
    assert_eq!((r.row, l.row, r.col, l.col), (8, 8, 0, 0));
    assert!(r.m[0] > 0.0 && l.m[0] < 0.0, "the pen on the left turns the sprite round");
    // the side view turns with the heading as always
    let net = |h: f32, dx: f32| pose(h, |p| Pose { gear: Some(Gear::Net { at: (p.x + dx, p.y), swing: 0.5 }), ..p });
    assert!(layout(&net(0.0, 50.0), k).m[0] > 0.0 && layout(&net(PI, -50.0), k).m[0] < 0.0);
    assert_eq!(row_of(&pose(FRAC_PI_2, |p| Pose { anim: Anim::Slide, gear: Some(Gear::Marker { tip: (0.0, 0.0), color: 0 }), ..p })), 6);
}
