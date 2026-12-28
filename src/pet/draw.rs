//! Draws the pets and their speech bubbles into a backbuffer with Direct2D on the wallpaper's own
//! D3D11 device. The animals are painted sprites, rendered ahead of time from the one art source
//! `tools/pets3d` (each pet's `SHEET` and the `ROWS` / `Art`
//! tables below must agree; a test checks every sheet's size):
//! - frog, cricket, lizard: seen from above, 8 headings (45° steps, lit from the top left) = columns,
//!   one row per pose (crouch, leap, tripod step, walk phase, bite ...). The nearest heading is picked and turned the last few degrees.
//! - penguin: stands upright, front / side / back = columns, one row per pose (steps, flap, dip, toss, slide, held, arm, sleep). The arm row
//!   has no flipper on the right: `draw/penguin_gear.rs` draws it live, holding the marker or the net's pole. The sleep row is the squat
//!   front picture with its eyes shut, whichever way it faces.
//!
//! The sprites have empty eye sockets: the pupils and the closed lids are drawn here, live, so the eyes follow the cursor.
//! Squash, stretch, the step roll, lunges, the tongue, crumbs, shadows, the night cap and the food are drawn here too.
//! The frog's two rump cheeks are their own painted sheet (`frogcheeks.png`: 8 headings x left / right), drawn over the body
//! with a small scale and offset driven by the brain's springs, so they jiggle. Faces (lids, spiral eyes, open mouth) and marks
//! (hearts, veins, steam, stars, a rumbling tummy) are drawn live from `Pose::face`.
use super::brain::{ease_in_out, ease_out, Anim, EatKind, Face, Gear, Pose, Species};
use crate::gfx::Gfx;
use std::cell::RefCell;
use std::rc::Rc;
use std::f32::consts::{FRAC_PI_2, PI};
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC, D3D11_USAGE_IMMUTABLE};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_BC3_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Sprite cell in pixels, and the art units one cell spans (the animal's centre is the cell's centre).
pub const CELL: f32 = 160.0;
const UNITS: f32 = 280.0;
/// Pixels the sampled source rect is pulled in from its cell's edge: with linear filtering a sample on the very edge would blend in
/// the neighbouring cell of the sheet (a coloured line along the cell's edge, worst when the sprite is turned).
const INSET: f32 = 0.5;
/// Where the standing penguin's feet are below the cell centre, in art units.
const FEET: f32 = 83.0;
/// Occupancy mask resolution per cell (for picking the pet up by its pixels).
const MASK: usize = 32;

/// What the painter needs to know about one animal's sprite sheet.
pub struct Art {
    pub png: &'static [u8],
    pub cols: u32, pub rows: u32,
    /// Size of one cell on screen, logical units.
    pub size: f32,
    pub stand: bool,
    /// Eye sockets in art units with the head up (front view for the penguin), and their scale.
    eyes: &'static [(f32, f32)], eye_s: f32,
    /// Radius of a big round pupil in art units; 0 = the small oval one.
    pupil: f32,
    /// Colour of a closed lid.
    lid: u32,
    /// Distance from the cell centre to the snout, in art units (where the tongue starts).
    snout: f32,
    /// Ground shadow: half length, half width (logical units) along the body, and its shift towards the tail.
    shadow: (f32, f32, f32),
}

pub fn art(sp: Species) -> Art {
    match sp {
        Species::Frog => Art { png: include_bytes!("../../assets/pets/frog.png"), cols: 8, rows: 17, size: 166.0, stand: false,
            eyes: &[(72.9, 59.4), (127.1, 59.4)], eye_s: 1.52, pupil: 11.4, lid: 0xE9651B, snout: 59.0, shadow: (36.0, 34.0, -1.56) },
        Species::Cricket => Art { png: include_bytes!("../../assets/pets/cricket.png"), cols: 8, rows: 16, size: 120.0, stand: false,
            eyes: &[(77.2, 50.0), (122.8, 50.0)], eye_s: 2.1, pupil: 13.6, lid: 0x7EC22A, snout: 75.0, shadow: (33.0, 20.0, 0.0) },
        Species::Lizard => Art { png: include_bytes!("../../assets/pets/lizard.png"), cols: 8, rows: 12, size: 130.0, stand: false,
            eyes: &[(71.0, 40.3), (129.0, 40.3)], eye_s: 1.8, pupil: 10.6, lid: 0xF7A51C, snout: 87.4, shadow: (50.0, 21.0, 6.0) },
        Species::Penguin => Art { png: include_bytes!("../../assets/pets/penguin.png"), cols: 3, rows: 12, size: 120.0, stand: true,
            eyes: &[(78.0, 93.5), (122.0, 93.5)], eye_s: 1.85, pupil: 10.5, lid: 0xF3E5D3, snout: 0.0, shadow: (0.0, 0.0, 0.0) },
    }
}

/// The frog's painted rump cheeks: 8 headings x (left, right).
const CHEEKS_PNG: &[u8] = include_bytes!("../../assets/pets/frogcheeks.png");
/// Where the cheeks sit on the frog (art units, head up): x of the left and right one, and their common y.
const CHEEK_AT: ([f32; 2], f32) = ([84.6, 115.4], 136.9);

/// The frog's night cap: where its band sits (the fraction of the way from the centre to the snout) and its size. The band is
/// narrow enough, and far enough back, to sit between the frog's eyes without covering their inner edges.
const FROG_CAP: (f32, f32) = (0.45, 0.6);
/// The cricket's: its big eyes fill the front of the head, so the band sits behind them.
const CRICKET_CAP: (f32, f32) = (0.22, 0.62);
/// The lizard's ground shadow: (art units ahead of the pivot, half width) down the body, legs' span included; the painter turns them into a
/// polygon that lies along the heading.
const LIZARD_SHADOW: [(f32, f32); 16] = [(103.0, 4.0), (97.0, 28.0), (82.0, 45.0), (66.0, 50.0), (50.0, 44.0), (34.0, 52.0), (18.0, 34.0), (-4.0, 36.0),
    (-24.0, 34.0), (-48.0, 56.0), (-62.0, 30.0), (-80.0, 30.0), (-92.0, 34.0), (-104.0, 36.0), (-112.0, 24.0), (-118.0, 4.0)];
/// The model is moved by this much towards the head so its mass sits on the pivot (`DY` in `tools/pets3d/lizard.py`, in art units).
const LIZARD_DY: f32 = 3.7;
/// The cricket's bite: where the leaf in its mandibles is bitten (the crumbs start there), as art units from the cell centre,
/// forward along the body and to its right. The sprite's body centre is the cell centre (`tools/pets3d/cricket.py`).
const BITE: (f32, f32) = (103.0, 10.0);

/// Eye socket of the penguin seen from the side.
const SIDE_EYE: (f32, f32) = (126.0, 90.0);
/// Where the penguin's beak sits in the art (units, standing pose): from the front, and from the side (its middle), where a startled mouth opens.
const BEAK_FRONT: (f32, f32) = (100.0, 112.0);
const BEAK_SIDE: (f32, f32) = (153.0, 101.0);
/// Where the penguin's two feet stand left and right of the sprite's middle (art units): front and back view, and side view (near, far).
const FOOT_X_FRONT: [f32; 2] = [-27.0, 27.0];
const FOOT_X_SIDE: [f32; 2] = [8.0, 29.0];
/// When the dip turns into the toss (seconds into the meal): the fish leaves the ice and is in the beak.
const TOSS_AT: f32 = 0.32;

/// Per-species row of the sprite sheet for a pose (the order is `SHEET` in the pet's file in tools/pets3d).
pub fn row_of(p: &Pose) -> u32 {
    let alt = |rate: f32| ((p.t * rate) as u32) % 2 == 0;
    match p.species {
        // idle, crouch, launch, air, land, mouth, then the in-between frames of the hop (6..10), sleep, grab, pull, sit, hold (no right forearm: the
        // app draws it with what it holds). The order is `SHEET` in tools/pets3d/frog.py
        Species::Frog => if p.zz { 11 } else if p.hop >= 0.0 { frog::hop_row(p.hop) } else { match p.anim {
            Anim::Ears => 16,
            Anim::Tug => [12, 13, 3, 14][super::brain::tug_stage(p.t).0 as usize],
            Anim::Idle if matches!(p.gear, Some(Gear::Marker { .. })) => 15,
            Anim::Crouch => 1, Anim::Launch => 2, Anim::Air => 3, Anim::Land => 4,
            Anim::Held => if alt(8.0) { 3 } else { 2 },
            Anim::Eat(_) => if p.eat.is_some_and(|e| tongue_ext(e.t) > 0.0) { 5 } else { 0 },
            _ => 0,
        } },
        // idle, tripA, tripB, crouch, air, nibble, chirp, nibble2 (the jaws shut: the leaf stays in the picture between bites)
        // + chirp frames B and C, asleep, writing (round 5; see `cricket.rs`)
        Species::Cricket => cricket::row(p),
        // idle, walkA, walkB, walkC, walkD, bite, hold (no right front limb: the app draws that arm live, holding the pen or the thread, see
        // `lizard_r5.rs`), the in-between steps walkAB, walkBC, walkCD, walkDA, sleep. The order is `SHEET` in tools/pets3d/lizard.py
        Species::Lizard => if p.zz { 11 } else if p.gear.is_some() && matches!(p.anim, Anim::Idle | Anim::Walk) { 6 } else { match p.anim {
            Anim::Walk => [1, 7, 2, 8, 3, 9, 4, 10][((p.cycle.rem_euclid(2.0 * PI) / (PI / 4.0)) as usize) % 8], // eight looks a stride
            Anim::Launch | Anim::Air => 1,
            Anim::Held => if alt(10.0) { 1 } else { 3 },
            Anim::Eat(_) => if p.eat.is_some_and(|e| (0.06..0.34).contains(&e.t)) { 5 } else { 0 },
            _ => 0,
        } },
        // idle, stepL, stepR, flap, dip, toss, slide, dangle, arm (no flipper on the right: the app draws it, holding the gear), sleep,
        // and the half steps of the waddle (10, 11). The order is `SHEET` in tools/pets3d/penguin.py
        Species::Penguin => if p.zz && p.anim == Anim::Idle { 9 } else if p.gear.is_some() && matches!(p.anim, Anim::Idle | Anim::Walk) { 8 } else { match p.anim {
            Anim::Walk => { let s = p.cycle.sin(); if s > 0.7 { 1 } else if s < -0.7 { 2 } else if s > 0.25 { 10 } else if s < -0.25 { 11 } else { 0 } }
            Anim::Launch | Anim::Air => 3,
            Anim::Slide => 6, Anim::Held => if alt(9.0) { 7 } else { 3 }, // the flippers and legs kick: two real frames
            Anim::Eat(_) => match p.eat.map(|e| e.t) { Some(t) if t < TOSS_AT => 4, Some(t) if t < 0.62 => 5, _ => 0 },
            _ => 0,
        } },
    }
}

/// How far the tongue is out (0..1): flicks out fast, holds a beat, snaps back.
pub fn tongue_ext(t: f32) -> f32 {
    if t < 0.05 { 0.0 } else if t < 0.17 { ease_out((t - 0.05) / 0.12) } else if t < 0.28 { 1.0 } else if t < 0.42 { 1.0 - ease_in_out((t - 0.28) / 0.14) } else { 0.0 }
}

/// The lizard's lunge (0..1): a quick dart forward and a slower recovery.
pub fn lunge(t: f32) -> f32 {
    if t < 0.12 { ease_out(t / 0.12) } else if t < 0.4 { 1.0 - ease_in_out((t - 0.12) / 0.28) } else { 0.0 }
}

mod props;
mod penguin_gear;
mod cricket;
mod frog;
pub use frog::PEN_TIP;
pub use props::{dynamic_boxes, home_moment, home_scale, merge_boxes, nests_of, union, NestDraw, Rect4, Scene};
#[cfg(test)]
pub use props::{dynamic_bbox, nest_bbox};

pub struct Painter { dev: ID3D11Device, kinds: RefCell<Vec<Species>>, dc: ID2D1DeviceContext, dw: IDWriteFactory, fonts: Option<IDWriteFontCollection>, ink: ID2D1SolidColorBrush,
    /// Round 3 shapes (leaf, star, crown ...), made on first use.
    factory: ID2D1Factory1, geo: RefCell<Option<Rc<props::Geo>>>,
    /// The homes' sheet (`nests.png`), decoded on first use.
    nests: RefCell<Option<ID2D1Bitmap1>>,
    /// The overlay's bitmap as a Direct2D target (made once: the texture never changes) and the last speech bubble's text layout.
    tgt: RefCell<Option<(usize, ID2D1Bitmap1)>>, bubble_cache: RefCell<Option<(String, u32, bool, IDWriteTextLayout, DWRITE_TEXT_METRICS)>>,
    /// Bubble tail and night cap, built once.
    tail: ID2D1PathGeometry1, cap: ID2D1PathGeometry1,
    /// Unit half disc (flat edge on y = 0, round side up) for lids, and a unit heart.
    half: ID2D1PathGeometry1, heart: ID2D1PathGeometry1,
    /// The lizard's shadow, in logical units, +x towards the snout.
    liz_shadow: ID2D1PathGeometry1,
    /// Only the animal on screen is kept decoded (and its pick-up mask); the frog's cheeks only while the frog is.
    art: RefCell<Vec<(Species, ID2D1Bitmap1, Rc<Vec<u32>>)>>, cheeks: RefCell<Option<ID2D1Bitmap1>>,
    /// Round 5: the colony's colour variants (the sprite sheet, or the frog's cheeks, tinted for slot 1 or 2), made on first use and kept only while that slot is in use.
    tinted: RefCell<Vec<(Species, u8, bool, ID2D1Bitmap1)>>,
    /// Round 6: a home tinted for the pet of slot 1 or 2 (its back cell, and under it the front cell when the home has one), 250 KB each.
    nest_tint: RefCell<Vec<(Species, u8, ID2D1Bitmap1)>> }

use crate::house_font::{house_type, FAMILY as FONT};
const NAVY: u32 = 0x15173A;
const WHITE: u32 = 0xFFFFFF;
const PUPIL: u32 = 0x1C150F;

/// Row-vector 2×2 matrices, as Direct2D uses them: [m11, m12, m21, m22].
type M2 = [f32; 4];
fn mul(a: M2, b: M2) -> M2 { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3]] }
/// Clockwise on the screen.
fn rot(a: f32) -> M2 { let (s, c) = a.sin_cos(); [c, s, -s, c] }
fn apply(m: M2, v: (f32, f32)) -> (f32, f32) { (v.0 * m[0] + v.1 * m[2], v.0 * m[1] + v.1 * m[3]) }
fn inverse(m: M2) -> Option<M2> {
    let det = m[0] * m[3] - m[1] * m[2];
    (det.abs() > 1e-6).then(|| [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det])
}

/// The deformation of cheek `i` (0 left, 1 right) at spring value `j`, in the sprite's own pixel space: a 2x2 matrix and a
/// translation such that the cheek's centre stays where it is (plus a nudge back along the body). In the head-up frame the cheek
/// grows along the body and narrows across it when `j` > 0 (and the reverse when squeezed); the sprite is baked turned by `ang`.
pub fn cheek_local(ang: f32, u: f32, i: usize, j: f32) -> (M2, (f32, f32)) {
    let c = apply(rot(ang), ((CHEEK_AT.0[i] - 100.0) * u, (CHEEK_AT.1 - 100.0) * u));
    let r = mul(mul(rot(-ang), [1.0 - 0.10 * j, 0.0, 0.0, 1.0 + 0.22 * j]), rot(ang));
    let off = apply(rot(ang), (0.0, 3.0 * j * u));
    (r, (c.0 + off.0 - (c.0 * r[0] + c.1 * r[2]), c.1 + off.1 - (c.0 * r[1] + c.1 * r[3])))
}

/// How far the pet's head reaches above its pose point, in logical units: the body's `top`, but a penguin on its belly is much lower
/// (a lying penguin seen from the side is about as thick as it is wide), so its marks and bubble come down with it.
fn top_of(p: &Pose) -> f32 {
    let top = p.species.body().top;
    if p.species == Species::Penguin && p.zz && p.anim == Anim::Idle { return 50.0; } // asleep: squat
    if p.species == Species::Penguin && p.anim == Anim::Slide { 58.0 } else { top }
}

/// Which sprite to show for a heading (radians, 0 = right, π/2 = towards the viewer): the column
/// of the nearest 45° step and the turn left over, in radians.
pub fn heading_cell(heading: f32) -> (u32, f32) {
    let deg = (heading.to_degrees() + 90.0).rem_euclid(360.0); // the art faces up at 0
    let i = (deg / 45.0).round() as u32 % 8;
    let mut rest = deg - i as f32 * 45.0;
    if rest > 180.0 { rest -= 360.0; }
    (i, rest.to_radians())
}

/// The source and the destination rect to draw sprite cell (`col`, `row`) of a sheet into `dest`. The source is inset by `INSET`
/// and the destination shrinks by the same fraction of its size, so every pixel of the cell still lands exactly where it did.
fn cell_rects(col: u32, row: u32, dest: D2D_RECT_F) -> (D2D_RECT_F, D2D_RECT_F) {
    let (x, y) = (col as f32 * CELL, row as f32 * CELL);
    let (dx, dy) = ((dest.right - dest.left) * INSET / CELL, (dest.bottom - dest.top) * INSET / CELL);
    (rf(x + INSET, y + INSET, x + CELL - INSET, y + CELL - INSET), rf(dest.left + dx, dest.top + dy, dest.right - dx, dest.bottom - dy))
}

/// Where and how one pose is drawn: the sprite cell, the 2×2 transform around the anchor, and where the anchor goes.
struct Lay {
    sp: Species,
    col: u32, row: u32, m: M2, at: (f32, f32), dest: D2D_RECT_F,
    /// The snout in screen pixels, and the eye sockets in the sprite's own coordinates (relative to `at`).
    mouth: (f32, f32), eyes: Vec<(f32, f32)>, live_eyes: bool,
    /// Screen pixels per art unit, and the pet's own pixels per logical unit.
    u: f32, kp: f32,
    /// The heading step of the sprite (radians): the baked sprite is the head-up art rotated by this.
    ang: f32,
}

fn layout(p: &Pose, k: f32) -> Lay {
    let a = art(p.species);
    let kp = k * p.scale;
    let half = a.size * kp / 2.0;
    let u = 2.0 * half / UNITS;
    let row = if p.species == Species::Lizard && lizard_r5::holds_thread(p, k) { 6 } else if p.species == Species::Frog && frog::holds_thread(p, k) { 15 } else { row_of(p) };
    let (sn, cs) = p.heading.sin_cos();
    // squash and stretch run along the body
    let mut stretch = p.squash;
    let (col, m, at, dest, mouth, eyes, live);
    let mut ang_out = 0.0f32;
    if a.stand {
        let side = sn.abs() <= 0.5;
        // asleep (row 9): the front view, whichever way it was facing. The arm row has no flipper on the viewer's right (front, back): it is
        // turned round when the gear is on the left (the side view turns with the heading as always)
        col = if row == 9 || sn > 0.5 { 0 } else if side { 1 } else { 2 };
        let flip = if row == 9 { 1.0 } else if side { if cs < 0.0 { -1.0 } else { 1.0 } } else if row == 8 && penguin_gear::arm_on_left(p) { -1.0 } else { 1.0 };
        // waddle: the body rolls from foot to foot; dangling: it swings
        let roll = match p.anim { Anim::Walk => 0.14 * p.cycle.sin(), Anim::Held => 0.15 * (p.t * 17.0).sin(), _ => 0.0 };
        if p.anim == Anim::Slide { stretch = (stretch + 0.04).min(0.2); }
        if row == 9 { stretch *= 1.6; } // asleep: the breath is made big enough to see (it scales the ball about its feet)
        let (along, across) = (1.0 + stretch * 0.5, 1.0 - stretch * 0.25);
        m = mul([flip * across, 0.0, 0.0, along], rot(roll));
        let sway = if p.anim == Anim::Walk { 3.0 * kp * p.cycle.sin() } else { 0.0 };
        // the roll turns the body about the middle of its feet; lift it so the foot that stays planted stays on the ground line
        let planted = if p.anim == Anim::Walk { (if col == 1 { FOOT_X_SIDE } else { FOOT_X_FRONT }).iter().map(|x| x * u * m[1]).fold(f32::MIN, f32::max) } else { 0.0 };
        at = (p.x + sway, p.y - p.lift - planted);
        let feet = FEET / UNITS * 2.0 * half;
        dest = rf(-half, -half - feet, half, half - feet);
        // the dangle (row 7) is the held pose: stretched about its feet (100, 183) in the art, so its sockets and beak sit a little higher
        live = (row <= 3 || row == 7 || row == 8 || row >= 10) && col != 2;
        let at_row = |e: (f32, f32)| if row == 7 { (100.0 + (e.0 - 100.0) * 0.97, 183.0 + (e.1 - 183.0) * 1.08) } else { e };
        // the beak, through the sprite's own transform (the roll, the flip to the left, the stretch)
        let bk = at_row(if col == 1 { BEAK_SIDE } else { BEAK_FRONT });
        let bv = apply(m, ((bk.0 - 100.0) * u, (bk.1 - 100.0) * u - feet));
        mouth = (at.0 + bv.0, at.1 + bv.1);
        eyes = if col == 1 { vec![{ let e = at_row(SIDE_EYE); ((e.0 - 100.0) * u, (e.1 - 100.0) * u - feet) }] }
            else { a.eyes.iter().map(|&e| { let e = at_row(e); ((e.0 - 100.0) * u, (e.1 - 100.0) * u - feet) }).collect() };
    } else {
        let (i, mut rest) = heading_cell(p.heading);
        col = i;
        if p.anim == Anim::Held { rest += 0.12 * (p.t * 17.0).sin(); }
        let l = if let (Species::Lizard, Anim::Eat(EatKind::Bite), Some(e)) = (p.species, p.anim, p.eat) { lunge(e.t) } else { 0.0 };
        stretch += 0.14 * l;
        let up = p.lift / kp; // logical units
        let grow = 1.0 + up / 260.0;
        let (along, across) = (1.0 + stretch * 0.5, 1.0 - stretch * 0.25);
        let ang = i as f32 * PI / 4.0;
        ang_out = ang;
        m = mul(mul(mul(rot(-ang), [across, 0.0, 0.0, along]), rot(ang + rest)), [grow, 0.0, 0.0, grow]);
        let lunge_px = 20.0 * kp * l;
        at = (p.x - p.lift * 0.25 + cs * lunge_px, p.y - p.lift * 0.6 + sn * lunge_px);
        dest = rf(-half, -half, half, half);
        let reach = a.snout * u * (1.0 + stretch * 0.5);
        mouth = (at.0 + cs * reach, at.1 + sn * reach);
        live = !(matches!(p.species, Species::Frog | Species::Lizard) && row == 11); // asleep their lids are painted
        eyes = a.eyes.iter().map(|e| apply(rot(ang), ((e.0 - 100.0) * u, (e.1 - 100.0) * u))).collect();
    }
    Lay { sp: p.species, col, row, m, at, dest, mouth, eyes, live_eyes: live, u, kp, ang: ang_out }
}

impl Painter {
    pub fn new(gfx: &Gfx) -> Result<Painter> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = factory.CreateDevice(&gfx.device.cast::<IDXGIDevice>()?)?;
            let dc = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            let (dw, fonts) = house_type()?;
            let ink = dc.CreateSolidColorBrush(&rgba(0, 1.0), None)?;
            let tail = factory.CreatePathGeometry()?;
            let s = tail.Open()?;
            s.BeginFigure(pt(-7.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(pt(7.0, 0.0));
            s.AddLine(pt(0.0, 10.0));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            // night cap in logical units, +x = the way the animal faces: a cone that droops back, a pompom at its tip
            let cap = factory.CreatePathGeometry()?;
            let s = cap.Open()?;
            s.BeginFigure(pt(6.0, -12.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-8.0, -16.0), point2: pt(-22.0, -8.0), point3: pt(-30.0, 8.0) });
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-18.0, 4.0), point2: pt(-4.0, 12.0), point3: pt(6.0, 12.0) });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            let half = factory.CreatePathGeometry()?;
            let s = half.Open()?;
            s.BeginFigure(pt(-1.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddArc(&D2D1_ARC_SEGMENT { point: pt(1.0, 0.0), size: D2D_SIZE_F { width: 1.0, height: 1.0 }, rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            let heart = factory.CreatePathGeometry()?;
            let s = heart.Open()?;
            s.BeginFigure(pt(0.0, 1.0), D2D1_FIGURE_BEGIN_FILLED);
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-0.2, 0.8), point2: pt(-1.0, 0.4), point3: pt(-1.0, -0.25) });
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-1.0, -0.85), point2: pt(-0.1, -0.9), point3: pt(0.0, -0.35) });
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(0.1, -0.9), point2: pt(1.0, -0.85), point3: pt(1.0, -0.25) });
            s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(1.0, 0.4), point2: pt(0.2, 0.8), point3: pt(0.0, 1.0) });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            let liz_shadow = factory.CreatePathGeometry()?;
            let s = liz_shadow.Open()?;
            let at = |(y, w): (f32, f32), side: f32| { let g = 130.0 / UNITS; pt(y * g, side * w * g) };
            s.BeginFigure(at(LIZARD_SHADOW[0], 1.0), D2D1_FIGURE_BEGIN_FILLED);
            for &e in &LIZARD_SHADOW[1..] { s.AddLine(at(e, 1.0)); }
            for &e in LIZARD_SHADOW.iter().rev() { s.AddLine(at(e, -1.0)); }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Ok(Painter { dev: gfx.device.clone(), kinds: RefCell::new(Vec::new()), dc, dw, fonts, ink, tail, cap, half, heart, liz_shadow, factory, geo: RefCell::new(None), nests: RefCell::new(None), tgt: RefCell::new(None), bubble_cache: RefCell::new(None), art: RefCell::new(Vec::new()), cheeks: RefCell::new(None), tinted: RefCell::new(Vec::new()), nest_tint: RefCell::new(Vec::new()) })
        }
    }

    /// The one brush, set to a colour.
    fn c(&self, rgb: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.ink.SetColor(&rgba(rgb, a)); }
        &self.ink
    }

    /// The decoded sprite sheet of `sp` and its pick-up mask (made on first use; the previous animal's is dropped).
    unsafe fn decode(&self, png: &[u8]) -> Result<IWICFormatConverter> {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(png)?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        Ok(conv)
    }

    /// Premultiplied BGRA as a bitmap: block-compressed (a quarter of the memory), or plain on a card that does not take that.
    unsafe fn packed(&self, px: &[u8], w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        if let Ok(b) = self.packed_bc3(px, w, h) { return Ok(b); }
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr().cast()), w * 4, &props)
    }

    /// The block-compressed one. The sides are multiples of 4.
    unsafe fn packed_bc3(&self, px: &[u8], w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        let blocks = super::bc3::encode(px, w as usize, h as usize);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_BC3_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: blocks.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 };
        let mut tex = None;
        self.dev.CreateTexture2D(&desc, Some(&data), Some(&mut tex))?;
        let tex = tex.ok_or(windows::Win32::Foundation::E_FAIL)?;
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_BC3_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        self.dc.CreateBitmapFromDxgiSurface(&tex.cast::<IDXGISurface>()?, Some(&props))
    }

    /// All pixels of a decoded picture, and its size.
    unsafe fn pixels(conv: &IWICFormatConverter) -> Result<(Vec<u8>, u32, u32)> {
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h)?;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(&WICRect { X: 0, Y: 0, Width: w as i32, Height: h as i32 }, w * 4, &mut buf)?;
        Ok((buf, w, h))
    }

    unsafe fn sheet(&self, sp: Species) -> Result<(ID2D1Bitmap1, Rc<Vec<u32>>)> {
        if let Some((_, bmp, mask)) = self.art.borrow().iter().find(|e| e.0 == sp) { return Ok((bmp.clone(), mask.clone())); }
        let a = art(sp);
        let (px, w, h) = Self::pixels(&self.decode(a.png)?)?;
        let bmp = self.packed(&px, w, h)?;
        // the cheeks belong to the frog alone
        if sp == Species::Frog { let (px, w, h) = Self::pixels(&self.decode(CHEEKS_PNG)?)?; *self.cheeks.borrow_mut() = Some(self.packed(&px, w, h)?); }
        // the pick-up mask: one bit per 5×5 block of each cell that holds any paint, a row of cells at a time
        let band = (w * 4) as usize * CELL as usize;
        let mask: Vec<u32> = px.chunks(band).flat_map(|b| build_mask(b, a.cols as usize)).collect();
        let mask = Rc::new(mask);
        let mut art = self.art.borrow_mut();
        if art.len() >= 3 { art.remove(0); } // three pets at most, so three sheets at most
        art.push((sp, bmp.clone(), mask.clone()));
        Ok((bmp, mask))
    }

    /// The sprite sheet (or the frog's cheek sheet) as slot `slot` of the colony wears it: the same drawing with every colour's lightness and
    /// saturation moved, the hue kept (`colony::tint_bgra`). The main pet's own sheet is returned as it is.
    unsafe fn variant(&self, sp: Species, slot: u8, cheeks: bool) -> Result<ID2D1Bitmap1> {
        if let Some(e) = self.tinted.borrow().iter().find(|e| e.0 == sp && e.1 == slot && e.2 == cheeks) { return Ok(e.3.clone()); }
        let (mut buf, w, h) = Self::pixels(&self.decode(if cheeks { CHEEKS_PNG } else { art(sp).png })?)?;
        super::colony::tint_bgra(&mut buf, slot);
        let bmp = self.packed(&buf, w, h)?;
        self.tinted.borrow_mut().push((sp, slot, cheeks, bmp.clone()));
        Ok(bmp)
    }

    /// The animals on the desktop, by slot: whatever belongs to others is dropped.
    pub fn keep(&self, kinds: &[Species]) {
        if *self.kinds.borrow() == kinds { return; }
        let here = |sp: Species, slot: u8| kinds.get(slot as usize) == Some(&sp);
        self.art.borrow_mut().retain(|e| kinds.contains(&e.0));
        self.tinted.borrow_mut().retain(|e| here(e.0, e.1));
        self.nest_tint.borrow_mut().retain(|e| here(e.0, e.1));
        if !kinds.contains(&Species::Frog) { *self.cheeks.borrow_mut() = None; }
        *self.kinds.borrow_mut() = kinds.to_vec();
    }

    /// The slot whose tint a pet wears: its own among its own kind (to tell them apart), none for the only one of its kind.
    fn tone(&self, sp: Species, slot: u8) -> u8 {
        let k = self.kinds.borrow();
        if k.len() > 1 && k.iter().filter(|&&x| x == sp).count() == 1 { 0 } else { slot }
    }

    /// Is the screen point `pt` on the pet's own pixels (with a little slack)? Used to pick it up.
    pub fn hit(&self, p: &Pose, k: f32, pt: (f32, f32)) -> bool {
        let Ok((_, mask)) = (unsafe { self.sheet(p.species) }) else { return false };
        hit_mask(&mask, p, k, pt)
    }

    /// Draw the pets into `target` (a backbuffer already holding the wallpaper frame), back to front.
    /// `k` = pixels per logical unit; `size` = target size in pixels.
    pub fn draw(&self, target: &ID3D11Texture2D, poses: &[Pose], k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let bmp = self.dc.CreateBitmapFromDxgiSurface(&target.cast::<IDXGISurface>()?, Some(&props))?;
            self.dc.SetTarget(&bmp);
            self.dc.BeginDraw();
            let mut r = Ok(());
            for p in poses { r = r.and(self.paint(p, k)); }
            for p in poses { r = r.and(self.overlay(p, k, size, ar)); }
            let end = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None); // let the swapchain release its buffers on rebuild
            r.and(end)
        }
    }

    unsafe fn paint(&self, p: &Pose, k: f32) -> Result<()> {
        let dc = &self.dc;
        let a = art(p.species);
        let body = p.species.body();
        let (bmp, _) = self.sheet(p.species)?;
        let slot = self.tone(p.species, p.slot);
        let bmp = if slot == 0 { bmp } else { self.variant(p.species, slot, false).unwrap_or(bmp) };
        let lid = super::colony::tint_rgb(a.lid, slot); // a closed lid is skin: it wears the body's colour
        let id = Matrix3x2::identity();
        let lay = layout(p, k);
        let kp = lay.kp;
        let (sn, cs) = p.heading.sin_cos();
        dc.SetTransform(&id);
        // the penguin's fish is in its beak from the toss on (the side-view toss paints it there)
        let in_beak = p.species == Species::Penguin && p.eat.is_some_and(|e| e.t >= TOSS_AT);
        // the cricket's leaf is in its mandibles once it eats (the painted one), so the loose one is not drawn on top of it
        let in_jaws = p.species == Species::Cricket && p.eat.is_some();
        if let (Some((fx, fy)), false) = (p.fly, in_beak || in_jaws) { self.food(p.species, fx, fy, kp); }

        // ground shadow
        if a.stand {
            // upright: the shadow lies at the feet, the body rocks around them
            // it follows the body's sway; a belly slide lies along the ground, so its shadow is longer and flatter
            let up = p.lift / kp;
            let (rx, ry) = if p.anim == Anim::Slide { (if lay.col == 1 { 36.0 } else { 33.0 }, 9.0) } else { (body.r * 0.9, body.r * 0.24) };
            dc.FillEllipse(&el(lay.at.0, p.y, rx * kp * (1.0 - up / 160.0).max(0.6), ry * kp), self.c(0, 0.3));
        } else {
            // shaped to the body and turned with it; height shows as a shadow that slides away and shrinks
            let up = p.lift / kp;
            let shr = (1.0 - up / 160.0).max(0.55);
            let (hl, hw, shift) = a.shadow;
            let (ox, oy) = ((3.0 + up * 0.35) * kp, (5.0 + up * 0.45) * kp);
            if p.species == Species::Lizard {
                // the shape of the body, around the pivot on the ground (so it goes with the lunge), turned with the heading
                let g = (lay.at.0 + p.lift * 0.25 + ox, lay.at.1 + p.lift * 0.6 + oy);
                let s = kp * shr;
                dc.SetTransform(&Matrix3x2 { M11: cs * s, M12: sn * s, M21: -sn * s, M22: cs * s, M31: g.0, M32: g.1 });
                dc.FillGeometry(&self.liz_shadow, self.c(0, 0.13), None);
                dc.SetTransform(&Matrix3x2 { M11: cs * s * 0.82, M12: sn * s * 0.82, M21: -sn * s * 0.72, M22: cs * s * 0.72, M31: g.0, M32: g.1 });
                dc.FillGeometry(&self.liz_shadow, self.c(0, 0.13), None);
                dc.SetTransform(&id);
            } else {
            let c = (p.x + ox - cs * shift * kp, p.y + oy - sn * shift * kp);
            dc.SetTransform(&Matrix3x2 { M11: cs, M12: sn, M21: -sn, M22: cs, M31: c.0, M32: c.1 });
            dc.FillEllipse(&el(0.0, 0.0, hl * kp * shr, hw * kp * shr), self.c(0, 0.13));
            dc.FillEllipse(&el(0.0, 0.0, hl * kp * shr * 0.78, hw * kp * shr * 0.78), self.c(0, 0.13));
            dc.SetTransform(&id);
            }
        }

        // the sprite
        let m = Matrix3x2 { M11: lay.m[0], M12: lay.m[1], M21: lay.m[2], M22: lay.m[3], M31: lay.at.0, M32: lay.at.1 };
        dc.SetTransform(&m);
        let (src, dest) = cell_rects(lay.col, lay.row, lay.dest);
        dc.DrawBitmap(&bmp, Some(&dest), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&src), None);

        // the frog's rump cheeks: a painted layer over the body, scaled and nudged by the brain's springs
        if p.species == Species::Frog { self.draw_cheeks(p, &lay); }
        dc.SetTransform(&m);

        // writing with the marker (and in no worse mood): the face of a child drawing, eyes narrowed on the tip of the pen
        let focus = !p.zz && matches!(p.gear, Some(Gear::Marker { .. })) && !matches!(p.face, Face::Angry | Face::Dizzy | Face::Surprised | Face::Resigned);
        let face = if focus { Face::Focus } else { p.face };
        let look = match (focus, p.look, p.gear) {
            (true, Some(_), Some(Gear::Marker { tip, .. })) => { let (dx, dy) = (tip.0 - p.x, tip.1 - (p.y - 30.0 * kp)); let d = dx.hypot(dy).max(1.0); Some((dx / d, dy / d)) }
            _ => p.look,
        };
        // eyes: pupils that follow the look vector, spiral eyes when dizzy, or closed lids (still under the sprite's own transform);
        // lids drawn over them carry the expression (angry, annoyed, hungry, resigned, smiling)
        if lay.live_eyes {
            let s = a.eye_s;
            let inv = inverse(lay.m);
            let u = lay.u;
            let n = lay.eyes.len();
            for (ei, &(ex, ey)) in lay.eyes.iter().enumerate() {
                let inner = if n == 1 || ei == 0 { 1.0 } else { -1.0 }; // +1: this eye's inner side is towards +x
                if face == Face::Dizzy {
                    let (rm, turns, w) = (6.4 * s * u, 3.0f32, 1.4 * u);
                    let mut prev = (ex, ey);
                    for k in 1..=24 {
                        let t = k as f32 / 24.0;
                        let th = p.fx * 8.0 * inner + t * turns * 2.0 * PI;
                        let q = (ex + th.cos() * rm * t, ey + th.sin() * rm * t);
                        dc.DrawLine(pt(prev.0, prev.1), pt(q.0, q.1), self.c(0x2A2118, 1.0), w, None);
                        prev = q;
                    }
                } else if let (Some((lx, ly)), Some(inv)) = (look, inv) {
                    let ps = if face == Face::Surprised { 0.55 } else { 1.0 };
                    if a.pupil > 0.0 {
                        // a big dark pupil in its amber ring, two lights on it; it moves a little, so it never leaves the eye
                        let d = apply(inv, (lx * 2.4 * u, ly * 2.4 * u));
                        let (c, r) = ((ex + d.0, ey + d.1), a.pupil * u * ps);
                        dc.FillEllipse(&el(c.0, c.1, r, r), self.c(PUPIL, 1.0));
                        dc.FillEllipse(&el(c.0 - 0.36 * r, c.1 - 0.38 * r, 0.27 * r, 0.27 * r), self.c(WHITE, 0.97));
                        dc.FillEllipse(&el(c.0 + 0.36 * r, c.1 + 0.36 * r, 0.12 * r, 0.12 * r), self.c(WHITE, 0.8));
                        self.lid(&lay, face, ex, ey, s, inner, lid);
                        continue;
                    }
                    let d = apply(inv, (lx * 2.6 * s * u, ly * 2.6 * s * u));
                    let (cx, cy) = (ex + d.0, ey + d.1);
                    dc.FillEllipse(&el(cx, cy, 5.2 * s * u * ps, 6.4 * s * u * ps), self.c(PUPIL, 1.0));
                    dc.FillEllipse(&el(cx - 1.8 * s * u * ps, cy - 3.0 * s * u * ps, 1.8 * s * u * ps, 1.8 * s * u * ps), self.c(WHITE, 0.95));
                } else {
                    // a closed lid: the socket filled with skin and a curved lash line (an arch when content, a bowl when asleep)
                    let (rx, ry) = (8.9 * s * u, 9.7 * s * u);
                    dc.FillEllipse(&el(ex, ey, rx, ry), self.c(lid, 1.0));
                    if a.pupil > 0.0 { self.round_lid(ex, ey, rx, ry, lid); }
                    let w = 2.0 * u;
                    let dip = if matches!(face, Face::Sated | Face::Happy) { -3.4 } else { 2.6 };
                    let (l, r, mid) = (pt(ex - 6.0 * s * u, ey - 0.5 * s * u), pt(ex + 6.0 * s * u, ey - 0.5 * s * u), pt(ex, ey + dip * s * u));
                    dc.DrawLine(l, mid, self.c(0x2A2118, 1.0), w, None);
                    dc.DrawLine(mid, r, self.c(0x2A2118, 1.0), w, None);
                }
                if look.is_some() { self.lid(&lay, face, ex, ey, s, inner, lid); }
            }
            dc.SetTransform(&m);
        }
        // an open mouth when surprised (the penguin's back, and its baked poses, have no live face)
        if p.face == Face::Surprised && (!a.stand || lay.live_eyes) {
            dc.SetTransform(&id);
            let mp = if a.stand { lay.mouth } else { (lay.at.0 + (lay.mouth.0 - lay.at.0) * 0.93, lay.at.1 + (lay.mouth.1 - lay.at.1) * 0.93) };
            dc.FillEllipse(&el(mp.0, mp.1, 3.4 * kp, 4.4 * kp), self.c(0x8B2A3E, 1.0));
            dc.DrawEllipse(&el(mp.0, mp.1, 3.4 * kp, 4.4 * kp), self.c(0x2A1A0E, 1.0), 1.1 * kp, None);
        }
        dc.SetTransform(&id);
        if focus { self.focus_mouth(p, &lay); }

        // the night cap, on the head of an animal seen from above
        if p.cap && !a.stand {
            let (frac, size) = match p.species { Species::Cricket => CRICKET_CAP, Species::Lizard => (0.58, 0.56), Species::Frog => FROG_CAP, _ => (0.5, 1.0) };
            let hc = (lay.at.0 + cs * a.snout * frac * lay.u, lay.at.1 + sn * a.snout * frac * lay.u);
            let cs_ = kp * size;
            dc.SetTransform(&Matrix3x2 { M11: cs * cs_, M12: sn * cs_, M21: -sn * cs_, M22: cs * cs_, M31: hc.0, M32: hc.1 });
            dc.FillGeometry(&self.cap, self.c(0xD9584A, 1.0), None);
            dc.DrawGeometry(&self.cap, self.c(0x4A1C0A, 1.0), 1.4, None);
            // soft wool: a light fold along it and a darker one under it
            for (w, a) in [(5.0f32, 0.10f32), (3.0, 0.14), (1.4, 0.22)] {
                dc.DrawLine(pt(3.0, -5.5), pt(-14.0, -6.0), self.c(0xFFE3D2, a), w, None);
                dc.DrawLine(pt(2.0, 7.0), pt(-15.0, 3.5), self.c(0x6A1410, a), w, None);
            }
            dc.FillEllipse(&el(-30.0, 8.0, 5.5, 5.5), self.c(0xFFF3DF, 1.0));
            dc.DrawEllipse(&el(-30.0, 8.0, 5.5, 5.5), self.c(0x4A1C0A, 1.0), 1.2, None);
            dc.FillEllipse(&el(-28.6, 9.8, 3.4, 3.0), self.c(0xC9A27C, 0.35));
            dc.DrawLine(pt(6.0, -12.0), pt(6.0, 12.0), self.c(0xFFF3DF, 1.0), 4.0, None);
            dc.SetTransform(&id);
        }

        if let Some(e) = p.eat {
            match e.kind {
                EatKind::Tongue if p.species == Species::Lizard => self.lizard_tongue(e.t, e.target, &lay),
                EatKind::Tongue => {
                    let ext = tongue_ext(e.t);
                    if ext > 0.0 {
                        // aimed at the target, at most about two body lengths out
                        let (dx, dy) = (e.target.0 - lay.mouth.0, e.target.1 - lay.mouth.1);
                        let d = dx.hypot(dy).max(1.0);
                        let len = (d * ext).min(150.0 * kp * ext.max(0.0));
                        let tip = (lay.mouth.0 + dx / d * len, lay.mouth.1 + dy / d * len);
                        // the tongue grows out of the open mouth (a little inside the snout), thick at its root and thinner towards its sticky tip
                        let root = (lay.at.0 + (lay.mouth.0 - lay.at.0) * 0.93, lay.at.1 + (lay.mouth.1 - lay.at.1) * 0.93);
                        let at = |t: f32| (root.0 + (tip.0 - root.0) * t, root.1 + (tip.1 - root.1) * t);
                        for (t0, t1, w) in [(0.0f32, 0.4f32, 6.2f32), (0.4, 0.75, 5.0), (0.75, 1.0, 4.0)] {
                            let (a, b) = (at(t0), at(t1));
                            dc.DrawLine(pt(a.0, a.1), pt(b.0, b.1), self.c(0xF06E8C, 1.0), w * kp, None);
                        }
                        dc.FillEllipse(&el(tip.0, tip.1, 4.8 * kp, 4.8 * kp), self.c(0xF06E8C, 1.0));
                        dc.FillEllipse(&el(tip.0 - 1.4 * kp, tip.1 - 1.4 * kp, 1.5 * kp, 1.5 * kp), self.c(0xFFC4D2, 0.9));
                    }
                }
                // crumbs fly off a nibbled leaf
                EatKind::Nibble => for i in 0..4 {
                    let ph = (e.t * 2.5 + i as f32 * 0.27) % 1.0;
                    let bite = (lay.at.0 + (cs * BITE.0 - sn * BITE.1) * lay.u, lay.at.1 + (sn * BITE.0 + cs * BITE.1) * lay.u);
                    let (bx, by) = (bite.0 + ((i as f32 * 2.1).sin() * 6.0 + (i as f32 - 1.5) * 2.0) * kp, bite.1 + (ph * 16.0 - 2.0) * kp);
                    dc.FillEllipse(&el(bx, by, 1.8 * kp, 1.5 * kp), self.c(0x6FC25A, 1.0 - ph));
                },
                EatKind::Bite | EatKind::Swallow => {}
            }
        }
        if p.dig {
            for (x, y) in [(-1.0, -0.2), (-1.15, -0.55), (1.05, -0.3), (1.2, -0.65)] {
                dc.FillEllipse(&el(p.x + x * body.r * kp, p.y + y * body.r * kp, 2.4 * kp, 2.4 * kp), self.c(0x8A6A48, 1.0));
            }
        }
        Ok(())
    }

    /// A transform for something placed in the sprite's own pixel space: `l` (2x2) and `t` first, then the sprite's matrix.
    fn local(lay: &Lay, l: M2, t: (f32, f32)) -> Matrix3x2 {
        let lin = mul(l, lay.m);
        let tt = apply(lay.m, t);
        Matrix3x2 { M11: lin[0], M12: lin[1], M21: lin[2], M22: lin[3], M31: tt.0 + lay.at.0, M32: tt.1 + lay.at.1 }
    }

    /// The frog's two cheeks, each bulging and pushed back by its own spring value `j` (+) or squeezed (-).
    unsafe fn draw_cheeks(&self, p: &Pose, lay: &Lay) {
        let Some(bmp) = self.cheeks.borrow().clone() else { return };
        let slot = self.tone(Species::Frog, p.slot);
        let bmp = if slot == 0 { bmp } else { self.variant(Species::Frog, slot, true).unwrap_or(bmp) };
        for i in 0..2 {
            let (r, t) = cheek_local(lay.ang, lay.u, i, p.cheeks[i]);
            self.dc.SetTransform(&Self::local(lay, r, t));
            let (src, dest) = cell_rects(lay.col, i as u32, lay.dest);
            self.dc.DrawBitmap(&bmp, Some(&dest), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, Some(&src), None);
        }
    }

    /// The light and the dark edge that make a closed lid a ball like the painted eye under it.
    unsafe fn round_lid(&self, x: f32, y: f32, rx: f32, ry: f32, skin: u32) {
        let dark = (0..3).fold(0, |c, i| c | ((skin >> (8 * i) & 255) * 3 / 10) << (8 * i));
        for (i, a) in [(0usize, 0.22f32), (1, 0.16), (2, 0.10)] {
            let g = 1.0 - 0.07 * i as f32;
            self.dc.DrawEllipse(&el(x, y, rx * g, ry * g), self.c(dark, a), 0.14 * rx, None);
        }
        for (g, a) in [(0.62f32, 0.10f32), (0.42, 0.16), (0.2, 0.45)] {
            self.dc.FillEllipse(&el(x - 0.28 * rx, y - 0.32 * ry, rx * g, ry * g * 0.8), self.c(0xFFE0B8, a));
        }
    }

    /// The lid that gives an eye its expression: a half disc over the top (angry, annoyed, resigned, hungry) or the bottom
    /// (smiling) of the socket at (`ex`, `ey`), tilted for anger (inner end down) or hunger (outer end down).
    unsafe fn lid(&self, lay: &Lay, face: Face, ex: f32, ey: f32, s: f32, inner: f32, skin: u32) {
        let (q, tilt, bottom) = match face {
            Face::Angry => (0.55, 0.5 * inner, false), Face::Annoyed | Face::Resigned => (0.5, 0.0, false),
            Face::Hungry => (0.38, -0.32 * inner, false), Face::Happy => (0.34, 0.0, true), Face::Focus => (0.52, 0.2 * inner, false), _ => return };
        let (u, hw, hh) = (lay.u, 8.9 * s * lay.u, 9.7 * s * lay.u);
        let flat = if bottom { (1.0 - 2.0 * q) * hh } else { (2.0 * q - 1.0) * hh };
        let ry = q * 2.0 * hh + 0.6 * s * u;
        let off = apply(rot(lay.ang), (0.0, flat));
        let centre = (ex + off.0, ey + off.1);
        let turn = rot(tilt + lay.ang);
        let l = mul([hw, 0.0, 0.0, if bottom { -ry } else { ry }], turn);
        self.dc.SetTransform(&Self::local(lay, l, centre));
        self.dc.FillGeometry(&self.half, self.c(skin, 1.0), None);
        if art(lay.sp).pupil > 0.0 { // lit along its bulge like the painted skin
            self.dc.SetTransform(&Self::local(lay, [1.0, 0.0, 0.0, 1.0], (0.0, 0.0)));
            let up = apply(rot(lay.ang), (0.0, if bottom { 0.55 * hh } else { -0.55 * hh }));
            self.dc.FillEllipse(&el(ex + up.0 - 0.2 * hw, ey + up.1 - 0.1 * hh, 0.34 * hw, 0.2 * hh), self.c(WHITE, 0.28));
        }
        // the ink edge of the lid, drawn unscaled
        self.dc.SetTransform(&Self::local(lay, [1.0, 0.0, 0.0, 1.0], (0.0, 0.0)));
        let e = apply(turn, (hw, 0.0));
        self.dc.DrawLine(pt(centre.0 - e.0, centre.1 - e.1), pt(centre.0 + e.0, centre.1 + e.1), self.c(0x2A2118, 1.0), 1.6 * u, None);
    }

    /// The child's face of concentration at the mouth: the tongue pokes out of its corner and wiggles with the pen; the frog also bites
    /// its lower lip. `lay.mouth` is the snout (the beak for the penguin); the pet's left is the side the tongue comes out on.
    unsafe fn focus_mouth(&self, p: &Pose, lay: &Lay) {
        let dc = &self.dc;
        let kp = lay.kp;
        let (sn, cs) = p.heading.sin_cos();
        let (fwd, left) = ((cs, sn), (sn, -cs)); // the animal's left, seen from above
        let w = (p.fx * 9.0).sin();
        let (mx, my) = lay.mouth;
        let (tx, ty) = if p.species == Species::Penguin {
            // upright: the tongue peeps out under the beak, towards the side it is turned to
            (mx + cs.signum() * 2.5 * kp + w * 0.8 * kp, my + 4.0 * kp)
        } else {
            (mx - fwd.0 * 4.0 * kp + left.0 * 5.4 * kp + left.0 * w * 0.9 * kp, my - fwd.1 * 4.0 * kp + left.1 * 5.4 * kp + left.1 * w * 0.9 * kp)
        };
        let tg = if p.species == Species::Lizard { 1.25 } else { 1.0 }; // the lizard's small head needs a bigger tongue to read
        let (rx, ry) = (4.2 * kp * tg, 3.2 * kp * tg);
        dc.FillEllipse(&el(tx, ty, rx, ry), self.c(0xF2708C, 1.0));
        dc.DrawEllipse(&el(tx, ty, rx, ry), self.c(0x8A2A44, 1.0), 0.9 * kp, None);
        dc.DrawLine(pt(tx - 1.2 * kp, ty), pt(tx + 1.2 * kp, ty), self.c(0xC9506C, 0.9), 0.8 * kp, None);
        if p.species == Species::Frog {
            // the lower lip, bitten: a short dark lip line with one little white tooth over it
            let (bx, by) = (mx - fwd.0 * 3.0 * kp - left.0 * 3.0 * kp, my - fwd.1 * 3.0 * kp - left.1 * 3.0 * kp);
            dc.DrawLine(pt(bx - fwd.0 * 3.0 * kp, by - fwd.1 * 3.0 * kp), pt(bx + fwd.0 * 3.0 * kp, by + fwd.1 * 3.0 * kp), self.c(0x7A3A1C, 0.9), 1.3 * kp, None);
            dc.FillEllipse(&el(bx, by, 1.5 * kp, 1.9 * kp), self.c(WHITE, 1.0));
            dc.DrawEllipse(&el(bx, by, 1.5 * kp, 1.9 * kp), self.c(0x7A3A1C, 0.8), 0.6 * kp, None);
        }
    }

    /// A small red anger mark (four corner brackets) at (`x`, `y`).
    unsafe fn vein(&self, x: f32, y: f32, k: f32, pulse: f32) {
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (a, b) = (2.2 * k * pulse, 5.6 * k * pulse);
            self.dc.DrawLine(pt(x + sx * a, y + sy * b), pt(x + sx * a, y + sy * a), self.c(0xD93A2B, 1.0), 1.9 * k, None);
            self.dc.DrawLine(pt(x + sx * a, y + sy * a), pt(x + sx * b, y + sy * a), self.c(0xD93A2B, 1.0), 1.9 * k, None);
        }
    }

    /// The marks that float near the head or body: hearts, veins, steam, a swirl with stars, "!", a sweat drop, a rumbling tummy.
    unsafe fn marks(&self, p: &Pose, k: f32) {
        let dc = &self.dc;
        let kp = k * p.scale;
        let body = p.species.body();
        let (hx, hy) = (p.x + body.r * 0.45 * kp, p.y - p.lift - top_of(p) * kp);
        // the cricket's marks float close over its head and are bigger (its own frame, `cricket.rs`)
        let (hx, hy, kp) = if p.species == Species::Cricket { cricket::marks_frame(p, k) } else { (hx, hy, kp) };
        let f = p.fx;
        match p.face {
            Face::Happy => {
                let ph = (f % 2.2) / 2.2;
                let a = (ph * PI).sin();
                let (cx, cy, sz) = (hx, hy - 2.0 * kp - ph * 26.0 * kp, 5.5 * kp);
                dc.SetTransform(&Matrix3x2 { M11: sz, M12: 0.0, M21: 0.0, M22: sz, M31: cx, M32: cy });
                dc.FillGeometry(&self.heart, self.c(0xF0587A, a), None);
                dc.DrawGeometry(&self.heart, self.c(0x8A1F3C, a), 1.1 / sz.max(1.0), None);
                dc.SetTransform(&Matrix3x2::identity());
            }
            Face::Annoyed => self.vein(hx, hy - 8.0 * kp, kp, 1.0 + 0.12 * (f * 10.0).sin()),
            Face::Angry => {
                self.vein(hx, hy - 9.0 * kp, kp * 1.15, 1.0 + 0.18 * (f * 14.0).sin());
                for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    let ph = (f * 0.9 + i as f32 * 0.5) % 1.0;
                    let (cx, cy, r) = (p.x + side * body.r * 0.62 * kp, hy + 8.0 * kp - ph * 26.0 * kp, (2.6 + ph * 3.6) * kp);
                    dc.FillEllipse(&el(cx, cy, r, r), self.c(WHITE, 0.85 * (1.0 - ph)));
                    dc.DrawEllipse(&el(cx, cy, r, r), self.c(0x6C7288, 0.8 * (1.0 - ph)), 1.0 * kp, None);
                }
            }
            Face::Dizzy => {
                let (cx, cy) = (p.x, hy - 9.0 * kp);
                let mut prev = (cx, cy);
                for i in 1..=28 {
                    let t = i as f32 / 28.0;
                    let th = f * 5.0 + t * 3.0 * 2.0 * PI;
                    let q = (cx + th.cos() * 9.0 * kp * t, cy + th.sin() * 4.5 * kp * t);
                    dc.DrawLine(pt(prev.0, prev.1), pt(q.0, q.1), self.c(0xFFFFFF, 0.95), 1.6 * kp, None);
                    prev = q;
                }
                for i in 0..3 {
                    let a = f * 3.5 + i as f32 * 2.094;
                    let (sx, sy) = (cx + a.cos() * 16.0 * kp, cy + a.sin() * 5.5 * kp);
                    dc.DrawLine(pt(sx - 3.0 * kp, sy), pt(sx + 3.0 * kp, sy), self.c(0xFFD84A, 1.0), 1.7 * kp, None);
                    dc.DrawLine(pt(sx, sy - 3.0 * kp), pt(sx, sy + 3.0 * kp), self.c(0xFFD84A, 1.0), 1.7 * kp, None);
                }
            }
            Face::Surprised => {
                let (cx, cy) = (hx, hy - 12.0 * kp);
                dc.DrawLine(pt(cx, cy - 7.0 * kp), pt(cx, cy + 1.0 * kp), self.c(0xE8453C, 1.0), 2.8 * kp, None);
                dc.FillEllipse(&el(cx, cy + 6.0 * kp, 1.7 * kp, 1.7 * kp), self.c(0xE8453C, 1.0));
            }
            Face::Resigned => {
                let (cx, cy) = (hx + 2.0 * kp, hy + 3.0 * kp);
                dc.FillEllipse(&el(cx, cy, 2.4 * kp, 3.4 * kp), self.c(0x9CD3F2, 0.95));
                dc.DrawEllipse(&el(cx, cy, 2.4 * kp, 3.4 * kp), self.c(NAVY, 0.9), 0.9 * kp, None);
            }
            Face::Hungry => {
                // three short squiggles beside the body that shiver: the tummy rumbles
                let (bx, by) = (p.x - body.r * 1.08 * kp, p.y - p.lift - 6.0 * kp);
                for i in 0..3 {
                    let x = bx - i as f32 * 5.0 * kp;
                    let w = 1.7 * kp * (f * 26.0 + i as f32 * 1.7).sin();
                    let pts = [(x, by - 7.0 * kp), (x + w, by - 3.0 * kp), (x - w, by + 1.0 * kp), (x, by + 5.0 * kp)];
                    for s in pts.windows(2) { dc.DrawLine(pt(s[0].0, s[0].1), pt(s[1].0, s[1].1), self.c(NAVY, 0.85), 1.5 * kp, None); }
                }
            }
            Face::Plain | Face::Sated | Face::Focus => {}
        }
    }

    /// "z z" and the speech bubble: drawn after every body so they are never covered.
    unsafe fn overlay(&self, p: &Pose, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        let dc = &self.dc;
        let kp = k * p.scale;
        let body = p.species.body();
        dc.SetTransform(&Matrix3x2::identity());
        let top = p.y - p.lift - top_of(p) * kp;
        if p.zz {
            let f = self.format(13.0 * k, DWRITE_FONT_WEIGHT_BOLD, false)?;
            let x = p.x + body.r * 0.5 * kp;
            // (a penguin sleeps against its pale igloo: the pale letters get a dark edge, or they would vanish on the ice)
            if p.species == Species::Penguin { dc.DrawText(&w16("z z"), &f, &rf(x + 1.2 * k, top - 18.8 * k, x + 60.0 * k, top + 2.0 * k), self.c(NAVY, 0.75), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL); }
            dc.DrawText(&w16("z z"), &f, &rf(x, top - 20.0 * k, x + 60.0 * k, top + 2.0 * k), self.c(0xE8EAFF, 0.9), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
        if p.species == Species::Lizard { self.lizard_marks(p, k); } else { self.marks(p, k); }
        if let Some(text) = &p.bubble { self.bubble(text, p.x, top, k, size, ar)?; }
        Ok(())
    }

    /// The thing the pet is after: a fly for the frog, a beetle for the lizard, a leaf for the cricket, a fish for the penguin.
    unsafe fn food(&self, sp: Species, x: f32, y: f32, k: f32) {
        let dc = &self.dc;
        match sp {
            Species::Frog => {
                dc.FillEllipse(&el(x - 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), self.c(WHITE, 0.94));
                dc.FillEllipse(&el(x + 3.0 * k, y - 3.5 * k, 3.2 * k, 2.2 * k), self.c(WHITE, 0.94));
                dc.FillEllipse(&el(x, y, 3.0 * k, 2.4 * k), self.c(0x191E19, 1.0));
            }
            Species::Lizard => {
                for s in [-1.0f32, 1.0] { for dy in [-3.0f32, 0.0, 3.0] {
                    dc.DrawLine(pt(x + s * 3.0 * k, y + dy * k), pt(x + s * 7.0 * k, y + (dy * 1.6) * k), self.c(0x2A1A0E, 1.0), 1.1 * k, None);
                } }
                dc.FillEllipse(&el(x, y, 4.6 * k, 6.0 * k), self.c(0x5B3A1E, 1.0));
                dc.FillEllipse(&el(x, y - 7.0 * k, 2.4 * k, 2.4 * k), self.c(0x2A1A0E, 1.0));
                dc.DrawLine(pt(x, y - 4.0 * k), pt(x, y + 5.0 * k), self.c(0x2A1A0E, 0.7), 0.9 * k, None);
            }
            Species::Cricket => {
                dc.SetTransform(&Matrix3x2 { M11: 0.8 * k, M12: -0.6 * k, M21: 0.6 * k, M22: 0.8 * k, M31: x, M32: y });
                dc.FillEllipse(&el(0.0, 0.0, 10.0, 5.2), self.c(0x6FC25A, 1.0));
                dc.DrawEllipse(&el(0.0, 0.0, 10.0, 5.2), self.c(0x22330D, 1.0), 1.0, None);
                dc.DrawLine(pt(-10.0, 0.0), pt(10.0, 0.0), self.c(0x22330D, 0.8), 0.9, None);
                dc.SetTransform(&Matrix3x2::identity());
            }
            Species::Penguin => {
                dc.FillEllipse(&el(x, y, 8.5 * k, 3.6 * k), self.c(0xC5D6E6, 1.0));
                dc.DrawEllipse(&el(x, y, 8.5 * k, 3.6 * k), self.c(0x34506B, 1.0), 0.9 * k, None);
                for dy in [-4.0f32, 4.0] { dc.DrawLine(pt(x + 7.5 * k, y), pt(x + 13.0 * k, y + dy * k), self.c(0xA9BFD3, 1.0), 2.0 * k, None); }
                dc.FillEllipse(&el(x - 5.0 * k, y - 0.8 * k, 0.9 * k, 0.9 * k), self.c(0x11162A, 1.0));
            }
        }
    }

    fn format(&self, px: f32, weight: DWRITE_FONT_WEIGHT, ar: bool) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dw.CreateTextFormat(FONT, self.fonts.as_ref(), weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL,
                px, if ar { w!("ar-jo") } else { w!("en-us") })?;
            if ar { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
            Ok(f)
        }
    }

    /// A speech bubble above the head at (`x`, `head`).
    unsafe fn bubble(&self, text: &str, x: f32, head: f32, k: f32, size: (f32, f32), ar: bool) -> Result<()> {
        // the same bubble is drawn for seconds: its layout is made once
        let cached = self.bubble_cache.borrow().as_ref().filter(|c| c.0 == text && c.1 == k.to_bits() && c.2 == ar).map(|c| (c.3.clone(), c.4));
        let (layout, m) = match cached {
            Some(c) => c,
            None => {
                let f = self.format(14.0 * k, DWRITE_FONT_WEIGHT_MEDIUM, ar)?;
                let layout = self.dw.CreateTextLayout(&w16(text), &f, 240.0 * k, 200.0 * k)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut m)?;
                *self.bubble_cache.borrow_mut() = Some((text.to_string(), k.to_bits(), ar, layout.clone(), m));
                (layout, m)
            }
        };
        let pad = 9.0 * k;
        let (bw, bh) = (m.width + pad * 2.0, m.height + pad * 1.6);
        let left = (x - bw / 2.0).clamp(4.0 * k, (size.0 - bw - 4.0 * k).max(0.0));
        let top = (head - 12.0 * k - bh).max(4.0 * k);
        let card = D2D1_ROUNDED_RECT { rect: rf(left, top, left + bw, top + bh), radiusX: 10.0 * k, radiusY: 10.0 * k };
        let tx = x.clamp(left + 12.0 * k, left + bw - 12.0 * k);
        self.dc.FillRoundedRectangle(&card, self.c(WHITE, 0.94));
        self.dc.DrawRoundedRectangle(&card, self.c(NAVY, 1.0), 1.0 * k, None);
        // the tail covers the card's bottom edge where it joins
        self.dc.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: tx, M32: top + bh - 1.0 * k });
        self.dc.FillGeometry(&self.tail, self.c(WHITE, 1.0), None);
        self.dc.SetTransform(&Matrix3x2::identity());
        // text box starts at the layout's own left edge (centred lines may begin after 0)
        self.dc.DrawTextLayout(pt(left + pad - m.left, top + pad * 0.8), &layout, self.c(NAVY, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE);
        Ok(())
    }
}

/// One `MASK`×`MASK` bit grid per cell of one row of cells (`band` = that row's pixels), set where the cell holds paint.
fn build_mask(band: &[u8], cols: usize) -> Vec<u32> {
    let cell = CELL as usize;
    let block = cell / MASK;
    let stride = cols * cell * 4;
    let mut out = vec![0u32; cols * MASK];
    for c in 0..cols { for by in 0..MASK {
        let mut bits = 0u32;
        for bx in 0..MASK {
            let (x0, y0) = (c * cell + bx * block, by * block);
            let painted = (0..block).any(|dy| (0..block).any(|dx| band[(y0 + dy) * stride + (x0 + dx) * 4 + 3] > 40));
            if painted { bits |= 1 << bx; }
        }
        out[c * MASK + by] = bits;
    } }
    out
}

/// Is `pt` on the sprite of pose `p`? Undoes the draw transform, then looks the spot up in the cell's mask
/// (a one-block margin makes a thin leg easy to grab).
fn hit_mask(mask: &[u32], p: &Pose, k: f32, pt: (f32, f32)) -> bool {
    let lay = layout(p, k);
    let Some(inv) = inverse(lay.m) else { return false };
    let (lx, ly) = apply(inv, (pt.0 - lay.at.0, pt.1 - lay.at.1));
    let (w, h) = (lay.dest.right - lay.dest.left, lay.dest.bottom - lay.dest.top);
    let (fx, fy) = ((lx - lay.dest.left) / w, (ly - lay.dest.top) / h);
    if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) { return false; }
    let (bx, by) = ((fx * MASK as f32) as i32, (fy * MASK as f32) as i32);
    let cols = art(p.species).cols as usize;
    let base = (lay.row as usize * cols + lay.col as usize) * MASK;
    (-1..=1).any(|dy| (-1..=1).any(|dx| {
        let (x, y) = (bx + dx, by + dy);
        x >= 0 && y >= 0 && x < MASK as i32 && y < MASK as i32 && mask.get(base + y as usize).is_some_and(|row| row >> x & 1 == 1)
    }))
}

fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: (rgb >> 16 & 255) as f32 / 255.0, g: (rgb >> 8 & 255) as f32 / 255.0, b: (rgb & 255) as f32 / 255.0, a }
}
fn rf(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn el(x: f32, y: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE { D2D1_ELLIPSE { point: pt(x, y), radiusX: rx, radiusY: ry } }
fn w16(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

#[cfg(test)]
mod lizard_checks;
#[cfg(test)]
pub(crate) use lizard_checks::save_png;
mod lizard_r5;
pub use lizard_r5::{holds_thread, lizard_grip, ARM_MAX};

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::brain::{Eating, SPECIES};

    #[test]
    fn heading_picks_the_nearest_sprite() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // up the screen is the art's own direction: first column, nothing left to turn
        let (i, rest) = heading_cell(-PI / 2.0);
        assert!(i == 0 && near(rest, 0.0), "{i} {rest}");
        assert_eq!(heading_cell(0.0).0, 2);        // right
        assert_eq!(heading_cell(PI / 2.0).0, 4);   // towards the viewer
        assert_eq!(heading_cell(PI).0, 6);         // left
        // 10° past "right": same sprite, turned the last 10°
        let (i, rest) = heading_cell(10f32.to_radians());
        assert!(i == 2 && near(rest, 10f32.to_radians()), "{i} {rest}");
        // just short of a full turn wraps to the first column, turned back a little
        let (i, rest) = heading_cell((-90.0f32 - 5.0).to_radians());
        assert!(i == 0 && near(rest, (-5.0f32).to_radians()), "{i} {rest}");
        for d in 0..720 { let (_, rest) = heading_cell((d as f32 - 360.0).to_radians()); assert!(rest.abs() <= 22.6f32.to_radians()); }
    }

    /// The sheets the app embeds are exactly cols×160 by rows×160: the art page, the render script and this table agree.
    #[test]
    fn sheet_sizes_match_the_layout() {
        for sp in SPECIES {
            let a = art(sp);
            assert_eq!(&a.png[1..4], b"PNG");
            let (w, h) = (u32::from_be_bytes(a.png[16..20].try_into().unwrap()), u32::from_be_bytes(a.png[20..24].try_into().unwrap()));
            assert_eq!((w, h), (a.cols * CELL as u32, a.rows * CELL as u32), "{sp:?} sheet is {w}x{h}");
        }
        // the frog's cheeks: 8 headings x (left, right)
        assert_eq!(&CHEEKS_PNG[1..4], b"PNG");
        let (w, h) = (u32::from_be_bytes(CHEEKS_PNG[16..20].try_into().unwrap()), u32::from_be_bytes(CHEEKS_PNG[20..24].try_into().unwrap()));
        assert_eq!((w, h), (8 * CELL as u32, 2 * CELL as u32), "cheek sheet is {w}x{h}");
    }

    /// At rest the cheeks are not deformed at all; bulging makes them longer along the body, narrower across and nudges them back;
    /// the centre of the cheek stays put (bar the nudge), at every heading.
    #[test]
    fn cheek_deformation_keeps_the_cheek_in_place() {
        let u = 0.5;
        for i in 0..2 { for h in 0..8 {
            let ang = h as f32 * PI / 4.0;
            let (r, t) = cheek_local(ang, u, i, 0.0);
            assert!(r.iter().zip([1.0f32, 0.0, 0.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-5) && t.0.abs() < 1e-4 && t.1.abs() < 1e-4, "rest is not identity: {r:?} {t:?}");
            for j in [-1.0f32, 0.6, 1.2] {
                let (r, t) = cheek_local(ang, u, i, j);
                let c = apply(rot(ang), ((CHEEK_AT.0[i] - 100.0) * u, (CHEEK_AT.1 - 100.0) * u));
                let moved = apply(r, c);
                let nudge = apply(rot(ang), (0.0, 3.0 * j * u));
                assert!((moved.0 + t.0 - c.0 - nudge.0).abs() < 1e-4 && (moved.1 + t.1 - c.1 - nudge.1).abs() < 1e-4, "centre drifted at heading {h}, j {j}");
                // along the body (head-up y) it grows with j, across it (x) it shrinks
                let along = apply(mul(mul(rot(ang), r), rot(-ang)), (0.0, 1.0));
                let across = apply(mul(mul(rot(ang), r), rot(-ang)), (1.0, 0.0));
                assert!((along.1 - (1.0 + 0.22 * j)).abs() < 1e-4 && (across.0 - (1.0 - 0.10 * j)).abs() < 1e-4, "wrong axes at heading {h}");
            }
        } }
    }

    /// Every pose of every animal names a row that exists, and the eating poses use the animal's own mouth frames.
    #[test]
    fn every_pose_maps_to_a_real_row() {
        let anims = [Anim::Idle, Anim::Walk, Anim::Crouch, Anim::Launch, Anim::Air, Anim::Land, Anim::Slide, Anim::Held, Anim::Chirp,
            Anim::Eat(EatKind::Tongue), Anim::Eat(EatKind::Bite), Anim::Eat(EatKind::Nibble), Anim::Eat(EatKind::Swallow)];
        for sp in SPECIES {
            let rows = art(sp).rows;
            for an in anims { for cyc in 0..40 { for t in 0..60 {
                let p = Pose { anim: an, cycle: cyc as f32 * 0.4, t: t as f32 * 0.03, eat: Some(Eating { kind: sp.eat_kind(), t: t as f32 * 0.03, target: (0.0, 0.0) }), ..Pose::at_rest(sp) };
                assert!(row_of(&p) < rows, "{sp:?} {an:?} -> row {}", row_of(&p));
            } } }
        }
        let at = |sp, t| row_of(&Pose { anim: Anim::Eat(sp_kind(sp)), t, eat: Some(Eating { kind: sp_kind(sp), t, target: (0.0, 0.0) }), ..Pose::at_rest(sp) });
        fn sp_kind(sp: Species) -> EatKind { sp.eat_kind() }
        assert_eq!((at(Species::Frog, 0.01), at(Species::Frog, 0.2)), (0, 5), "the frog opens its mouth for the tongue");
        assert_eq!((at(Species::Lizard, 0.01), at(Species::Lizard, 0.15)), (0, 5), "the lizard opens its jaws to bite");
        assert_eq!((at(Species::Penguin, 0.1), at(Species::Penguin, 0.4), at(Species::Penguin, 0.8)), (4, 5, 0), "dip, toss, swallow");
        assert_ne!(at(Species::Cricket, 0.0), at(Species::Cricket, 0.25), "the cricket's head bobs");
    }

    #[test]
    fn tongue_and_lunge_curves() {
        assert_eq!(tongue_ext(0.0), 0.0);
        assert!(tongue_ext(0.17) > 0.99 && tongue_ext(0.25) == 1.0 && tongue_ext(0.5) == 0.0);
        assert!(tongue_ext(0.1) > 0.0 && tongue_ext(0.1) < 1.0 && tongue_ext(0.35) > 0.0 && tongue_ext(0.35) < 1.0);
        assert!(lunge(0.12) > 0.99 && lunge(0.0) == 0.0 && lunge(0.45) == 0.0 && lunge(0.26) > 0.2 && lunge(0.26) < 0.8);
    }

    /// The hit test follows the drawn pixels: the middle of the body is a hit, empty corners and far-away points are not,
    /// and it still works when the pet is turned, scaled and lifted.
    #[test]
    fn hit_test_uses_the_sprites_own_pixels() {
        // a fake mask: a solid disc in the middle of every cell
        let (cols, rows) = (8usize, 7usize);
        let mut mask = vec![0u32; cols * rows * MASK];
        for cell in 0..cols * rows { for y in 0..MASK { for x in 0..MASK {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if dx * dx + dy * dy < 100.0 { mask[cell * MASK + y] |= 1 << x; }
        } } }
        let k = 1.25;
        for sp in [Species::Frog, Species::Lizard, Species::Cricket] {
            for heading in [0.0f32, 1.0, 2.5, -1.2] {
                let p = Pose { x: 500.0, y: 400.0, heading, scale: 1.3, lift: 12.0, ..Pose::at_rest(sp) };
                let lay = layout(&p, k);
                assert!(hit_mask(&mask, &p, k, lay.at), "{sp:?} {heading}: the centre is a hit");
                assert!(!hit_mask(&mask, &p, k, (lay.at.0 + 600.0, lay.at.1)), "far away is not");
                // the corner of the cell is empty in the mask
                let corner = apply(lay.m, (lay.dest.left * 0.95, lay.dest.top * 0.95));
                assert!(!hit_mask(&mask, &p, k, (lay.at.0 + corner.0, lay.at.1 + corner.1)), "{sp:?} {heading}: a corner of the cell is empty");
            }
        }
    }

    /// The painter's own mask of the real sheets: the centre of every frog frame is paint.
    #[test]
    fn real_sheets_have_paint_where_the_body_is() {
        use crate::gfx::Gfx;
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let gfx = Gfx::new().expect("d3d device");
            let painter = Painter::new(&gfx).expect("painter");
            for sp in SPECIES {
                let rows = art(sp).rows;
                for row in 0..rows {
                    let an = match (sp, row) { (_, 0) => Anim::Idle, (Species::Frog, 1) => Anim::Crouch, (Species::Frog, 2) => Anim::Launch, (Species::Frog, 3) => Anim::Air, (Species::Frog, 4) => Anim::Land,
                        (Species::Lizard, 1..=4) => Anim::Walk, (Species::Cricket, 1..=2) => Anim::Walk, (Species::Penguin, 1..=2) => Anim::Walk, _ => Anim::Idle };
                    let p = Pose { x: 400.0, y: 400.0, anim: an, cycle: match (sp, row) { (Species::Lizard, r) => (r as f32 - 1.0) * FRAC_PI_2 + 0.1, (Species::Cricket, 2) => PI, (Species::Penguin, 1) => 1.2, (Species::Penguin, 2) => -1.2, _ => 0.1 }, heading: 0.0, ..Pose::at_rest(sp) };
                    if row_of(&p) != row || (sp == Species::Penguin && row > 2) { continue; } // frames reached only through eating poses are checked below
                    let lay = layout(&p, 1.25);
                    let inside = painter.hit(&p, 1.25, (lay.at.0, lay.at.1 - if art(sp).stand { 40.0 } else { 0.0 }));
                    assert!(inside, "{sp:?} row {row}: no paint at the body's centre");
                }
            }
        }
    }

    // ---- the frog's sheets, measured ----

    /// The decoded sheet as BGRA bytes (premultiplied, which leaves alpha alone) with its width.
    fn pixels(png: &[u8]) -> (usize, Vec<u8>) {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = wic.CreateStream().unwrap();
            stream.InitializeFromMemory(png).unwrap();
            let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
            let conv = wic.CreateFormatConverter().unwrap();
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
            let (mut w, mut h) = (0u32, 0u32);
            conv.GetSize(&mut w, &mut h).unwrap();
            let mut buf = vec![0u8; (w * h * 4) as usize];
            conv.CopyPixels(std::ptr::null(), w * 4, &mut buf).unwrap();
            (w as usize, buf)
        }
    }
    const FROG_PNG: &[u8] = include_bytes!("../../assets/pets/frog.png");
    const C: usize = CELL as usize;
    /// BGRA of the pixel (`x`, `y`) of cell (`col`, `row`).
    fn px(sheet: &(usize, Vec<u8>), col: usize, row: usize, x: usize, y: usize) -> [u8; 4] {
        let i = ((row * C + y) * sheet.0 + col * C + x) * 4;
        sheet.1[i..i + 4].try_into().unwrap()
    }
    /// Where art point (`ax`, `ay`) lands in cell pixels at heading column `col` (the sprite is baked turned by col x 45 degrees).
    fn art_px(col: usize, (ax, ay): (f32, f32)) -> (f32, f32) {
        let u = CELL / UNITS;
        let v = apply(rot(col as f32 * PI / 4.0), ((ax - 100.0) * u, (ay - 100.0) * u));
        (CELL / 2.0 + v.0, CELL / 2.0 + v.1)
    }
    /// The alpha-weighted centre of a cell's paint, relative to the cell centre, optionally only inside a disc of radius `r` px.
    fn paint_centre(sheet: &(usize, Vec<u8>), col: usize, row: usize, r: Option<f32>) -> (f32, f32) {
        let (mut sx, mut sy, mut sw) = (0.0f64, 0.0f64, 0.0f64);
        for y in 0..C { for x in 0..C {
            let (dx, dy) = (x as f32 + 0.5 - CELL / 2.0, y as f32 + 0.5 - CELL / 2.0);
            if r.is_some_and(|r| dx * dx + dy * dy > r * r) { continue; }
            let a = px(sheet, col, row, x, y)[3] as f64;
            sx += a * dx as f64; sy += a * dy as f64; sw += a;
        } }
        ((sx / sw) as f32, (sy / sw) as f32)
    }

    /// No pose of the frog or of its cheeks touches its cell: a 4 px band along every edge of every cell is fully transparent.
    /// (The air pose's hind legs used to run out of the cell on the four diagonal headings and were cut off.)
    #[test]
    fn frog_cells_keep_a_clear_gutter() {
        const GUTTER: usize = 4;
        for (name, png, rows) in [("frog", FROG_PNG, 17usize), ("frogcheeks", CHEEKS_PNG, 2)] {
            let sheet = pixels(png);
            for row in 0..rows { for col in 0..8usize { for y in 0..C { for x in 0..C {
                let edge = x < GUTTER || y < GUTTER || x >= C - GUTTER || y >= C - GUTTER;
                assert!(!edge || px(&sheet, col, row, x, y)[3] == 0, "{name} row {row} col {col}: paint at ({x}, {y}) inside the {GUTTER} px gutter");
            } } } }
        }
    }

    /// The body sits where it did in every pose: the centre of the paint near the middle of the cell moves by 1 px at most between
    /// the idle frame and any other, at every heading (the limbs change, the body does not hop between frames).
    #[test]
    fn frog_body_does_not_drift_between_poses() {
        let sheet = pixels(FROG_PNG);
        for col in 0..8 {
            let base = paint_centre(&sheet, col, 0, Some(38.0));
            for row in 1..17 {
                let c = paint_centre(&sheet, col, row, Some(38.0));
                let d = (c.0 - base.0).hypot(c.1 - base.1);
                assert!(d <= 1.0, "heading {col}, row {row}: the body centre moved {d:.2} px from the idle frame");
            }
        }
    }

    /// The live overlays are drawn at fixed art coordinates; at every heading they must fall on the painted features: the pupils on
    /// the eye sockets (and the lids with them), the tongue and the open mouth at the snout, the cheeks over the rump.
    #[test]
    fn frog_overlay_anchors_fall_on_the_painted_features() {
        let (frog, cheeks) = (pixels(FROG_PNG), pixels(CHEEKS_PNG));
        let a = art(Species::Frog);
        for col in 0..8usize {
            // eye sockets: the pupil disc (radius 4 art units) is on opaque paint, in every pose
            for row in 0..17usize { for &e in a.eyes {
                for (dx, dy) in [(0.0f32, 0.0f32), (4.0, 0.0), (-4.0, 0.0), (0.0, 4.0), (0.0, -4.0)] {
                    let (x, y) = art_px(col, (e.0 + dx, e.1 + dy));
                    assert_eq!(px(&frog, col, row, x as usize, y as usize)[3], 255, "row {row}, heading {col}: eye anchor {e:?}+({dx},{dy}) is not on paint");
                }
            } }
            // the snout (where the tongue starts) is on the head's edge: paint just inside it, nothing well beyond
            for row in 0..17usize {
                let (x, y) = art_px(col, (100.0, 100.0 - a.snout + 4.0));
                assert_eq!(px(&frog, col, row, x as usize, y as usize)[3], 255, "row {row}, heading {col}: the snout is not on the head");
                let (x, y) = art_px(col, (100.0, 100.0 - a.snout - 8.0));
                // (the open mouth of row 5 reaches past the snout by design)
                assert!(row == 5 || px(&frog, col, row, x as usize, y as usize)[3] == 0, "row {row}, heading {col}: the snout anchor floats away from the head");
            }
            // the open mouth is drawn at 93 % of the snout: that spot is the painted red mouth on the mouth frame (BGRA: red above green)
            let (x, y) = art_px(col, (100.0, 100.0 - a.snout * 0.93));
            let m = px(&frog, col, 5, x as usize, y as usize);
            assert!(m[3] == 255 && m[2] > m[1] + 60, "heading {col}: the mouth anchor is not on the painted mouth: {m:?}");
            // the cheeks: each one's paint is centred on its anchor, and the anchor is on the body
            for i in 0..2usize {
                let c = paint_centre(&cheeks, col, i, None);
                let want = art_px(col, (CHEEK_AT.0[i], CHEEK_AT.1));
                let d = (c.0 + CELL / 2.0 - want.0).hypot(c.1 + CELL / 2.0 - want.1);
                assert!(d < 0.5, "heading {col}, cheek {i}: painted {d:.2} px away from its anchor");
                for row in 0..17usize { assert_eq!(px(&frog, col, row, want.0 as usize, want.1 as usize)[3], 255, "row {row}, heading {col}, cheek {i}: the anchor is off the body"); }
            }
        }
    }

    /// While a cheek bulges, squeezes or is pushed back by its spring (-1.3 .. 1.3), its centre stays on the frog's body: it never
    /// comes loose from the rump, at any heading.
    #[test]
    fn frog_cheeks_stay_on_the_body_through_the_jiggle() {
        let (frog, cheeks) = (pixels(FROG_PNG), pixels(CHEEKS_PNG));
        let u = CELL / UNITS;
        for col in 0..8usize { for i in 0..2usize {
            let c = paint_centre(&cheeks, col, i, None);
            for j in [-1.3f32, -0.7, 0.0, 0.7, 1.3] {
                let (r, t) = cheek_local(col as f32 * PI / 4.0, u, i, j);
                let q = apply(r, c);
                let (qx, qy) = (CELL / 2.0 + q.0 + t.0, CELL / 2.0 + q.1 + t.1);
                for row in 0..17usize { assert_eq!(px(&frog, col, row, qx as usize, qy as usize)[3], 255, "row {row}, heading {col}, cheek {i}, spring {j}: its centre left the body ({qx:.1}, {qy:.1})"); }
            }
        } }
    }

    /// The source rect is pulled in by half a pixel on every side, inside its cell, and the destination shrinks with it so every
    /// pixel of the cell still lands where it did.
    #[test]
    fn sampled_source_rects_stay_inside_their_cell_and_keep_the_mapping() {
        let dest = rf(-75.0, -75.0, 75.0, 75.0);
        for (col, row) in [(0u32, 0u32), (7, 5), (3, 2)] {
            let (src, d) = cell_rects(col, row, dest);
            let (x, y) = (col as f32 * CELL, row as f32 * CELL);
            assert_eq!((src.left, src.top, src.right, src.bottom), (x + 0.5, y + 0.5, x + CELL - 0.5, y + CELL - 0.5));
            // cell pixel positions 0 .. 160 map to the same destination as with the whole cell
            for cx in [0.0f32, 40.0, 100.0, 160.0] {
                let new = d.left + (x + cx - src.left) / (src.right - src.left) * (d.right - d.left);
                let old = dest.left + cx / CELL * (dest.right - dest.left);
                assert!((new - old).abs() < 1e-3, "cell {col},{row}: x {cx} maps to {new}, was {old}");
            }
        }
    }

    /// The night cap's band (12 logical units half-width in cap space) sits between the frog's eyes: it clears their inner edges
    /// across the body, and its band is no further forward than the eyes' centres along it.
    #[test]
    fn frog_night_cap_sits_between_the_eyes() {
        let a = art(Species::Frog);
        let to_logical = a.size / UNITS; // logical units per art unit
        let (frac, size) = FROG_CAP;
        let half_width = 12.0 * size;
        let eye_inner = (a.eyes[1].0 - 100.0 - 8.9 * a.eye_s) * to_logical;
        assert!(half_width < eye_inner, "the cap ({half_width:.2}) is wider than the gap between the eyes ({eye_inner:.2})");
        let band = a.snout * frac * to_logical + 6.0 * size;
        let eye_centre = (100.0 - a.eyes[0].1) * to_logical;
        assert!(band <= eye_centre, "the cap's band ({band:.1}) lies ahead of the eyes ({eye_centre:.1})");
        // the pompom stays on the frog's back, short of the cheeks
        let pompom = a.snout * frac * to_logical - 30.0 * size;
        let cheek_front = -(CHEEK_AT.1 - 24.0 - 100.0) * to_logical;
        assert!(pompom - 5.5 * size > cheek_front, "the pompom ({pompom:.1}) reaches the cheeks ({cheek_front:.1})");
    }

    /// All eight headings are baked about the cell's centre, the same pivot the app turns the last few degrees around: the body
    /// centre of every heading, turned back to head-up, is where it is in the first column (so a turn in place never swings the
    /// body, and the switch from one heading to the next at 22.5 degrees does not jump).
    #[test]
    fn frog_headings_share_one_pivot() {
        let sheet = pixels(FROG_PNG);
        for row in 0..17 {
            let base = paint_centre(&sheet, 0, row, Some(38.0));
            for col in 1..8 {
                let back = apply(rot(-(col as f32) * PI / 4.0), paint_centre(&sheet, col, row, Some(38.0)));
                let d = (back.0 - base.0).hypot(back.1 - base.1);
                assert!(d < 0.5, "row {row}, heading {col}: the body centre sits {d:.2} px off the first heading's once turned back");
            }
        }
    }

    /// The ground shadow is centred under the body: its shift towards the tail is how far the body's centre (the extent of the paint
    /// along the head axis) lies behind the sprite's centre, in logical units, in every pose that does not open the mouth.
    #[test]
    fn frog_shadow_is_centred_under_the_body() {
        let sheet = pixels(FROG_PNG);
        let a = art(Species::Frog);
        for row in [0usize, 1, 4] { // the poses with the legs out at the sides: in a leap they trail behind the rump and hide where it ends
            // the head on the centre line, the rump at the cheeks (the cleft between them dips in on the centre line)
            let col_ys = |x: usize| -> Vec<usize> { (0..C).filter(|&y| px(&sheet, 0, row, x, y)[3] > 128).collect() };
            let cheek_x = |i: usize| ((CHEEK_AT.0[i] - 100.0) * CELL / UNITS + CELL / 2.0) as usize;
            let top = col_ys(C / 2 - 1)[0];
            let bottom = (0..2).map(|i| *col_ys(cheek_x(i)).last().unwrap()).max().unwrap();
            let behind = ((top + bottom + 1) as f32 / 2.0 - CELL / 2.0) * a.size / CELL;
            assert!((behind - a.shadow.2).abs() < 0.3, "row {row}: the body's centre is {behind:.2} behind the sprite's, the shadow is shifted {:.2}", a.shadow.2);
        }
    }

    /// The cricket fix crew's sheet checks, in their own module: their helpers share names with the frog's.
    mod cricket_sheet {
        use super::*;
        // ---- the cricket's sprite sheet: registration, gutter, connectivity, overlay anchors (Nader 2026-11-30, per-pet fix crews) ----

        /// The cricket sheet as premultiplied BGRA bytes (the way the painter sees it), `w` x `h`.
        fn cricket_pixels() -> (Vec<u8>, usize, usize) {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
                let stream = wic.CreateStream().unwrap();
                stream.InitializeFromMemory(art(Species::Cricket).png).unwrap();
                let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
                let conv = wic.CreateFormatConverter().unwrap();
                conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
                let (mut w, mut h) = (0u32, 0u32);
                conv.GetSize(&mut w, &mut h).unwrap();
                let mut buf = vec![0u8; (w * h * 4) as usize];
                conv.CopyPixels(std::ptr::null(), w * 4, &mut buf).unwrap();
                (buf, w as usize, h as usize)
            }
        }

        /// One pixel (b, g, r, a) of cell (`row`, `col`).
        fn px(sheet: &(Vec<u8>, usize, usize), row: usize, col: usize, x: usize, y: usize) -> [u8; 4] {
            let i = ((row * CELL as usize + y) * sheet.1 + col * CELL as usize + x) * 4;
            [sheet.0[i], sheet.0[i + 1], sheet.0[i + 2], sheet.0[i + 3]]
        }

        /// Cell pixels per art unit, and an art point (head up) in the cell after the heading column `col` turned the sprite clockwise.
        const K: f32 = CELL / UNITS;
        fn art_px(col: usize, p: (f32, f32)) -> (f32, f32) {
            let (x, y) = ((p.0 - 100.0) * K, (p.1 - 100.0) * K);
            let t = col as f32 * FRAC_PI_2 / 2.0;
            (CELL / 2.0 + x * t.cos() - y * t.sin(), CELL / 2.0 + x * t.sin() + y * t.cos())
        }

        /// No pose of the cricket touches its cell's edge: the 4 px gutter all round is fully transparent, and the sheet has all its rows.
        #[test]
        fn cricket_cells_keep_a_transparent_gutter() {
            let sheet = cricket_pixels();
            let cell = CELL as usize;
            assert_eq!((sheet.1, sheet.2), (8 * cell, art(Species::Cricket).rows as usize * cell));
            for row in 0..art(Species::Cricket).rows as usize { for col in 0..8 {
                for y in 0..cell { for x in 0..cell {
                    if x >= 4 && x < cell - 4 && y >= 4 && y < cell - 4 { continue; }
                    assert_eq!(px(&sheet, row, col, x, y)[3], 0, "row {row} col {col}: paint in the gutter at ({x}, {y})");
                } }
            } }
        }

        /// The body does not move between the frames of a gait (or rest, crouch, the air, a bite): over the body's own area every frame
        /// lines up with the idle frame to within 1 px at every heading. (The chirp row raises the wings, so it is not compared.)
        #[test]
        fn cricket_body_does_not_drift_between_frames() {
            let sheet = cricket_pixels();
            let lum = |row: usize, col: usize, x: usize, y: usize| { let c = px(&sheet, row, col, x, y); (c[2] as f32 * 0.3 + c[1] as f32 * 0.59 + c[0] as f32 * 0.11) * c[3] as f32 / 255.0 };
            for col in 0..8usize {
                let t = col as f32 * FRAC_PI_2 / 2.0;
                let c = art_px(col, (100.0, 100.0));
                // the body's inner ellipse: 26 units across, 66 along
                let win: Vec<(usize, usize)> = (8..152usize).flat_map(|y| (8..152usize).map(move |x| (x, y))).filter(|&(x, y)| {
                    let (dx, dy) = (x as f32 - c.0, y as f32 - c.1);
                    let (u, v) = (dx * t.cos() + dy * t.sin(), -dx * t.sin() + dy * t.cos());
                    (u / (26.0 * K)).powi(2) + (v / (66.0 * K)).powi(2) <= 1.0
                }).collect();
                for row in [1usize, 2, 3, 4, 5, 7, 12, 13, 14, 15] {
                    let ssd = |dx: i32, dy: i32| win.iter().map(|&(x, y)| {
                        let (sx, sy) = ((x as i32 - dx) as usize, (y as i32 - dy) as usize);
                        (lum(0, col, x, y) - lum(row, col, sx, sy)).powi(2)
                    }).sum::<f32>() / win.len() as f32;
                    let mut best = (0i32, 0i32, f32::MAX);
                    for dy in -3..=3 { for dx in -3..=3 { let e = ssd(dx, dy); if e < best.2 { best = (dx, dy, e); } } }
                    let par = |m: f32, z: f32, p: f32| { let d = m - 2.0 * z + p; if d <= 1e-9 { 0.0 } else { 0.5 * (m - p) / d } };
                    let sx = if best.0.abs() < 3 { par(ssd(best.0 - 1, best.1), best.2, ssd(best.0 + 1, best.1)) } else { 0.0 };
                    let sy = if best.1.abs() < 3 { par(ssd(best.0, best.1 - 1), best.2, ssd(best.0, best.1 + 1)) } else { 0.0 };
                    let (ox, oy) = (best.0 as f32 + sx, best.1 as f32 + sy);
                    assert!(ox.abs() <= 1.0 && oy.abs() <= 1.0, "row {row} col {col}: the body drifted ({ox:.2}, {oy:.2}) px from the idle frame");
                }
            }
        }

        /// The body's own centre is the pivot the app turns the sprite about (the cell centre): measured on the idle frame, the body's
        /// ends along its axis are as far from the centre one way as the other, the snout is where the art table says, and the ground
        /// shadow is the body's length and width, centred on it.
        #[test]
        fn cricket_turns_about_its_body_centre() {
            let sheet = cricket_pixels();
            // heading 0, down the centre column: only the body is there (legs and feelers are off to the sides)
            let ys: Vec<usize> = (0..160).filter(|&y| px(&sheet, 0, 0, 80, y)[3] > 128).collect();
            let (top, bottom) = (*ys.first().unwrap() as f32, *ys.last().unwrap() as f32 + 1.0);
            let centre = (top + bottom) / 2.0;
            assert!((centre - 80.0).abs() <= 1.0, "the body's centre is {centre} px down the cell, not 80");
            let a = art(Species::Cricket);
            assert!(((80.0 - top) / K - a.snout).abs() <= 2.0, "snout {} vs the head tip {} art units from the centre", a.snout, (80.0 - top) / K);
            let u = a.size / UNITS; // logical units per art unit
            let (hl, hw, shift) = a.shadow;
            assert!(shift.abs() <= 0.5, "the shadow is shifted {shift} from the pivot, the body is not");
            assert!((1.0..=1.1).contains(&(hl / (75.0 * u))), "shadow half length {hl} vs the body's {}", 75.0 * u);
            assert!((1.0..=1.25).contains(&(hw / (44.0 * u))), "shadow half width {hw} vs the body's {}", 44.0 * u);
        }

        /// The legs and feelers are part of the body in every frame: one connected piece of paint per cell (nothing floats free).
        #[test]
        fn cricket_has_no_loose_pieces() {
            let sheet = cricket_pixels();
            let cell = CELL as usize;
            for row in 0..art(Species::Cricket).rows as usize { for col in 0..8 {
                let mut seen = vec![false; cell * cell];
                let mut pieces = Vec::new();
                for sy in 0..cell { for sx in 0..cell {
                    if seen[sy * cell + sx] || px(&sheet, row, col, sx, sy)[3] <= 20 { continue; }
                    let (mut n, mut stack) = (0, vec![(sx, sy)]);
                    seen[sy * cell + sx] = true;
                    while let Some((x, y)) = stack.pop() {
                        n += 1;
                        for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                            if nx < 0 || ny < 0 || nx >= cell as i32 || ny >= cell as i32 { continue; }
                            let (nx, ny) = (nx as usize, ny as usize);
                            if !seen[ny * cell + nx] && px(&sheet, row, col, nx, ny)[3] > 20 { seen[ny * cell + nx] = true; stack.push((nx, ny)); }
                        }
                    }
                    pieces.push(n);
                } }
                assert_eq!(pieces.len(), 1, "row {row} col {col}: loose pieces of paint {pieces:?}");
            } }
        }

        /// The live overlays land on the painted sprite in every pose and heading: both eye sockets (the pupils, lids and spiral eyes are
        /// drawn there) are on the cream ring of the painted eye, the mouth point is on the head, and in the nibble poses the bite point is
        /// on the edge of the leaf in the jaws.
        #[test]
        fn cricket_overlay_anchors_fall_on_the_painted_parts() {
            let sheet = cricket_pixels();
            let a = art(Species::Cricket);
            let ring = |c: [u8; 4]| c[3] == 255 && c[2] >= 200 && c[1] >= 180 && c[0] >= 110 && c[2] >= c[1]; // the warm gold eyeball: light, and never greener than it is red as the skin is
            for row in 0..a.rows as usize { for col in 0..8usize {
                // the head's middle, in front of the eyes' line, is green skin: the eye colour is found in the sockets and not all over the head
                let (x, y) = art_px(col, (100.0, 56.0));
                let c = px(&sheet, row, col, x.round() as usize, y.round() as usize);
                assert!(c[3] == 255 && !ring(c), "row {row} col {col}: the head between the eyes reads as eye: {c:?}");
                for &e in a.eyes {
                    // the middle of the socket (the pupil moves 2.4 units in it) is the eyeball's colour
                    for (fx, fy) in [(0.0f32, 0.0f32), (0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3)] {
                        let (x, y) = art_px(col, (e.0 + fx * 8.6 * a.eye_s, e.1 + fy * 9.4 * a.eye_s));
                        let c = px(&sheet, row, col, x.round() as usize, y.round() as usize);
                        assert!(ring(c), "row {row} col {col}: socket point ({fx}, {fy}) of eye {e:?} is not eye ring: {c:?}");
                    }
                }
                // the mouth: the surprised mouth is drawn at 0.93 of the snout; that and a point a little behind it are head
                for f in [0.93f32, 0.8] {
                    let (x, y) = art_px(col, (100.0, 100.0 - a.snout * f));
                    assert!(px(&sheet, row, col, x.round() as usize, y.round() as usize)[3] >= 240, "row {row} col {col}: the mouth at {f} of the snout is off the head");
                }
                if row == 5 || row == 7 {
                    let (x, y) = art_px(col, (100.0 + BITE.1, 100.0 - BITE.0));
                    let (x, y) = (x.round() as i32, y.round() as i32);
                    let alphas: Vec<u8> = (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (dx, dy))).map(|(dx, dy)| px(&sheet, row, col, (x + dx) as usize, (y + dy) as usize)[3]).collect();
                    assert!(alphas.iter().any(|&v| v == 255) && alphas.iter().any(|&v| v < 40), "row {row} col {col}: the bite point is not on the leaf's edge");
                }
            } }
            // the cricket stands where its mandibles reach the leaf it is after
            let reach = BITE.0 * a.size / UNITS;
            let g = Species::Cricket.food_gap();
            assert!(((g * g + 20.0 * 20.0).sqrt() - reach).abs() < 1.5, "gap {g} puts the leaf {} away, the bite is {reach} away", (g * g + 400.0).sqrt());
        }
    }

}

#[cfg(test)]
#[path = "penguin_checks.rs"]
mod penguin_checks;
