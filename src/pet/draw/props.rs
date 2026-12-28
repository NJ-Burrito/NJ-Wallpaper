//! Round 3 drawing: the nest of each animal, toys, prey, the net and the marker, strokes, costumes on icons and the wipe, all painted as
//! vectors with Direct2D onto the overlay's transparent bitmap. `Scene` is what one overlay frame shows; `draw_scene` paints it
//! inside a clip (the dirty rect) so only that part of the bitmap is touched. Nothing here reads or writes a file.
use super::*;
use crate::pet::brain::{Gear, Item, Lure, PropKind, PropPose};
use crate::pet::scrawl;
use crate::pet::tools::{self, Cost, Ink, Stroke, Tools, WIPE_S};
use windows::Win32::Graphics::Direct2D::Common::D2D1_FILL_MODE_ALTERNATE;

/// The nest as drawn: where, and whether the pet is carrying it (lifted a little).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NestDraw { pub species: Species, pub x: f32, pub y: f32, pub moving: bool }

/// One overlay frame. Positions are overlay pixels; `poses` come back to front. `nest` is the main pet's home; `colony` holds the homes of
/// the colony's other pets as (slot, home): each is tinted like its pet.
pub struct Scene<'a> { pub poses: &'a [Pose], pub nest: Option<NestDraw>, pub colony: &'a [(u8, NestDraw)], pub tools: &'a Tools, pub items: &'a [Item] }

/// Every home of the frame with its slot (the main pet's first).
pub fn nests_of<'s>(s: &'s Scene) -> impl Iterator<Item = (u8, NestDraw)> + 's { s.nest.map(|n| (0u8, n)).into_iter().chain(s.colony.iter().copied()) }

/// How much bigger than its sheet cell (2 art px a unit) each home is drawn, so that the animal asleep on it fits with room round it: a
/// top-down frog is about 100 units across, a lizard 130 long, a curled cricket 60. The drawing scales about the spot the animal rests on.
pub fn home_scale(sp: Species) -> f32 {
    match sp { Species::Frog => 1.7, Species::Cricket => 1.45, Species::Lizard => 1.5, Species::Penguin => 1.3 }
}

/// An overlay pixel rectangle (left, top, right, bottom).
pub type Rect4 = (i32, i32, i32, i32);

pub fn union(a: Option<Rect4>, b: Option<Rect4>) -> Option<Rect4> {
    match (a, b) { (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))), (a, None) => a, (None, b) => b }
}

/// Where a pose can put paint: the animal, its marks, its tongue and its bubble. Generous but bounded (a bubble is at most about 260 units wide).
pub fn pose_bbox(p: &Pose, k: f32, size: (f32, f32)) -> Rect4 {
    let kp = k * p.scale;
    let talk = p.bubble.is_some() || p.eat.is_some() || p.face != crate::pet::brain::Face::Plain;
    let reach = (p.species.body().top + p.species.max_lift()) * kp;
    // an animal seen from above can stretch its legs to the edge of its sprite, whichever way it is turned
    let a = super::art(p.species);
    let low = if a.stand { 50.0 } else { a.size * 0.5 + 6.0 };
    let (hw, up, down) = if talk { (160.0 * kp, reach + 50.0 * k, low.max(70.0) * kp) } else { (90.0 * kp, reach + 24.0 * k, low * kp) };
    let body = clip_to(((p.x - hw).floor() as i32, (p.y - up).floor() as i32, (p.x + hw).ceil() as i32, (p.y + down).ceil() as i32), size);
    let Some(t) = &p.bubble else { return body };
    // The bubble is as wide as its text (up to 240 units, then it wraps), about 17 units per line (rounded up here), and sits 12 units above
    // the head. The painter keeps it inside the screen, so a pet at the edge has its bubble shifted: the box is placed the same way.
    let n = t.chars().count() as f32;
    let (bw, bh) = ((n * 9.0 + 20.0).min(258.0) * k, ((n * 9.0 / 240.0).ceil().max(1.0) * 19.0 + 24.0) * k);
    let left = (p.x - bw / 2.0).clamp(4.0 * k, (size.0 - bw - 4.0 * k).max(0.0));
    let head = p.y - p.lift - p.species.body().top * kp;
    let top = (head - 12.0 * k - bh).max(4.0 * k);
    let bubble = clip_to(((left - 6.0 * k).floor() as i32, (top - 6.0 * k).floor() as i32, (left + bw + 6.0 * k).ceil() as i32, (head + 14.0 * k).ceil() as i32), size);
    union(Some(body), Some(bubble)).unwrap_or(body)
}

pub fn clip_to(r: Rect4, size: (f32, f32)) -> Rect4 { (r.0.max(0), r.1.max(0), r.2.min(size.0 as i32), r.3.min(size.1 as i32)) }

/// The homes' one sheet: 2 x 2 cells of 280 x 224 px (frog, cricket / lizard, penguin), each 140 x 112 units, and a third row of "front"
/// cells (what is painted over the sleeper, now only the cricket's leaf blanket), drawn from `assets/pets/nests.html`.
const NEST_PNG: &[u8] = include_bytes!("../../../assets/pets/nests.png");
const NEST_CELL: (f32, f32) = (280.0, 224.0);

/// The animal's home has a front layer: painted over the animal asleep in it, so it lies tucked in.
fn has_front(sp: Species) -> bool { sp == Species::Cricket }
/// The cell of the sheet a species' home is painted in, as (column, row); its front layer is in the third row, first column.
fn cell_of(sp: Species) -> (f32, f32) { (match sp { Species::Frog | Species::Lizard => 0.0, _ => 1.0 }, match sp { Species::Frog | Species::Cricket => 0.0, _ => 1.0 }) }
const FRONT_CELL: (f32, f32) = (0.0, 2.0);

/// The nest's box: its cell scaled by `home_scale` about the resting spot (6 units below the nest's position): 70 units left and right,
/// 68 above and 44 below at scale 1, with 8 units more above for a carried home that lifts and sways.
pub fn nest_bbox(n: &NestDraw, k: f32, size: (f32, f32)) -> Rect4 {
    let f = home_scale(n.species);
    clip_to(((n.x - 70.0 * f * k) as i32, (n.y + (6.0 - 76.0 * f) * k) as i32, (n.x + 70.0 * f * k) as i32 + 1, (n.y + (6.0 + 44.0 * f) * k) as i32 + 1), size)
}

pub fn disc_bbox(x: f32, y: f32, r: f32, size: (f32, f32)) -> Rect4 { clip_to(((x - r) as i32, (y - r) as i32, (x + r) as i32 + 1, (y + r) as i32 + 1), size) }

/// One pose with what it holds or plays with: its own box (food dropped by a double click is drawn where it landed, however far away).
pub fn pose_extent(p: &Pose, k: f32, size: (f32, f32)) -> Rect4 {
    let mut r = Some(pose_bbox(p, k, size));
    if let Some(t) = p.prop { r = union(r, Some(disc_bbox(t.x, t.y, 30.0 * k, size))); }
    if let Some((fx, fy)) = p.fly { r = union(r, Some(disc_bbox(fx, fy, 26.0 * k * p.scale, size))); }
    if let Some(l) = p.lure { r = union(r, Some(disc_bbox(l.x, l.y - 20.0 * k, 70.0 * k, size))); }
    match p.gear {
        Some(Gear::Marker { tip, .. }) => r = union(r, Some(disc_bbox(tip.0, tip.1, 60.0 * k, size))),
        Some(Gear::Net { at, .. }) => r = union(r, Some(disc_bbox(at.0, at.1, 80.0 * k, size))),
        None => {}
    }
    r.unwrap()
}

/// Now and then a home does something by itself: ripples round the pad, a dew drop down the tent, warm air over the rock, a puff of the igloo.
/// How far through it the home of slot `slot` is (0..1), or None: between two moments a home costs nothing.
pub fn home_moment(slot: u8, clock: f32) -> Option<f32> {
    const EVERY: f32 = 45.0;
    const LASTS: f32 = 2.8;
    let t = clock - 20.0 - slot as f32 * 14.0;
    (t >= 0.0).then(|| t % EVERY / LASTS).filter(|&u| u < 1.0)
}

/// The boxes of everything that moves in `s` by itself: each pet with its things, a pushed nest, and the strokes and costumes still animating.
pub fn dynamic_boxes(s: &Scene, k: f32, size: (f32, f32)) -> Vec<Rect4> {
    let mut v: Vec<Rect4> = s.poses.iter().map(|p| pose_extent(p, k, size)).collect();
    for (_, n) in nests_of(s).filter(|(slot, n)| n.moving || home_moment(*slot, s.tools.clock).is_some()) { v.push(nest_bbox(&n, k, size)); }
    for st in &s.tools.strokes {
        if s.tools.clock - st.born < st.spec.delay + st.spec.dur + 0.1 {
            if let Some(pts) = s.tools.stroke_now(st, s.items) {
                let mut r = None;
                for q in pts.iter().step_by(4).chain(pts.last()) { r = union(r, Some(disc_bbox(q.0, q.1, 14.0 * k, size))); }
                v.extend(r);
            }
        }
    }
    // a toy that is held or still rolling (one at rest is still paint on the layer, repainted only when it goes)
    for t in s.tools.toys.iter().filter(|t| crate::pet::toybox::moving(t)) { v.push(disc_bbox(t.x, t.y - 10.0 * k, 34.0 * k, size)); }
    for c in &s.tools.costumes {
        if s.tools.clock - c.born < 0.5 { if let Some(it) = s.items.iter().find(|i| i.name == c.spec.anchor) { v.push(clip_to(((it.l - 20.0 * k) as i32, (it.t - 60.0 * k) as i32, (it.r + 20.0 * k) as i32, (it.b + 20.0 * k) as i32), size)); } }
    }
    if s.tools.wipe.is_some() { v.push((0, 0, size.0 as i32, size.1 as i32)); }
    v.retain(|r| r.2 > r.0 && r.3 > r.1);
    v
}

/// The union of `dynamic_boxes` (None when nothing moves).
pub fn dynamic_bbox(s: &Scene, k: f32, size: (f32, f32)) -> Option<Rect4> { dynamic_boxes(s, k, size).into_iter().fold(None, |a, b| union(a, Some(b))) }

/// Boxes that overlap, or that are cheaper painted as one, become one; the rest stay apart (three pets far from each other are three small
/// areas, not one box across the screen).
pub fn merge_boxes(mut v: Vec<Rect4>) -> Vec<Rect4> {
    let area = |r: Rect4| ((r.2 - r.0).max(0) as i64) * ((r.3 - r.1).max(0) as i64);
    loop {
        let mut hit = None;
        'find: for i in 0..v.len() { for j in i + 1..v.len() {
            let (a, b) = (v[i], v[j]);
            let apart = a.2 + 8 < b.0 || b.2 + 8 < a.0 || a.3 + 8 < b.1 || b.3 + 8 < a.1;
            let u = union(Some(a), Some(b)).unwrap();
            if !apart || area(u) * 4 <= (area(a) + area(b)) * 5 { hit = Some((i, j, u)); break 'find; }
        } }
        match hit { Some((i, j, u)) => { v[i] = u; v.remove(j); } None => return v }
    }
}

/// The nest picture's pivot is its middle; these are unit shapes made once.
pub struct Geo { leaf: ID2D1PathGeometry1, star: ID2D1PathGeometry1, crown: ID2D1PathGeometry1, cone: ID2D1PathGeometry1, dome: ID2D1PathGeometry1 }

fn poly(f: &ID2D1Factory1, pts: &[(f32, f32)]) -> Result<ID2D1PathGeometry1> {
    unsafe {
        let g = f.CreatePathGeometry()?;
        let s = g.Open()?;
        s.BeginFigure(pt(pts[0].0, pts[0].1), D2D1_FIGURE_BEGIN_FILLED);
        for p in &pts[1..] { s.AddLine(pt(p.0, p.1)); }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        Ok(g)
    }
}

pub fn make_geo(f: &ID2D1Factory1) -> Result<Geo> {
    unsafe {
        let leaf = f.CreatePathGeometry()?;
        let s = leaf.Open()?;
        s.BeginFigure(pt(-1.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-0.5, -0.75), point2: pt(0.5, -0.75), point3: pt(1.0, 0.0) });
        s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(0.5, 0.75), point2: pt(-0.5, 0.75), point3: pt(-1.0, 0.0) });
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        let star: Vec<(f32, f32)> = (0..10).map(|i| { let a = -FRAC_PI_2 + i as f32 * PI / 5.0; let r = if i % 2 == 0 { 1.0 } else { 0.45 }; (a.cos() * r, a.sin() * r) }).collect();
        let dome = f.CreatePathGeometry()?;
        let s = dome.Open()?;
        s.BeginFigure(pt(-1.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(-1.0, -1.15), point2: pt(1.0, -1.15), point3: pt(1.0, 0.0) });
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        Ok(Geo { leaf, star: poly(f, &star)?, crown: poly(f, &[(-1.0, 0.6), (-1.0, -0.4), (-0.5, 0.1), (0.0, -0.7), (0.5, 0.1), (1.0, -0.4), (1.0, 0.6)])?,
            cone: poly(f, &[(-0.7, 0.6), (0.0, -1.0), (0.7, 0.6)])?, dome })
    }
}

fn tf(sx: f32, sy: f32, rot: f32, x: f32, y: f32) -> Matrix3x2 { let (s, c) = rot.sin_cos(); Matrix3x2 { M11: c * sx, M12: s * sx, M21: -s * sy, M22: c * sy, M31: x, M32: y } }
fn rr(l: f32, t: f32, r: f32, b: f32, rad: f32) -> D2D1_ROUNDED_RECT { D2D1_ROUNDED_RECT { rect: rf(l, t, r, b), radiusX: rad, radiusY: rad } }

impl Painter {
    fn geo(&self) -> Result<Rc<Geo>> {
        if let Some(g) = &*self.geo.borrow() { return Ok(g.clone()); }
        let g = Rc::new(make_geo(&self.factory)?);
        *self.geo.borrow_mut() = Some(g.clone());
        Ok(g)
    }

    /// Paint one overlay frame inside `clip` (everything outside it is left alone). `k` = pixels per unit.
    pub fn draw_scene(&self, target: &ID3D11Texture2D, s: &Scene, k: f32, size: (f32, f32), ar: bool, clip: Option<Rect4>) -> Result<()> {
        unsafe {
            // the overlay's texture never changes, so its Direct2D target is made once (it keeps the texture alive, so its address is unique)
            let key = target.as_raw() as usize;
            let have = self.tgt.borrow().as_ref().filter(|t| t.0 == key).map(|t| t.1.clone());
            let bmp = match have {
                Some(b) => b,
                None => {
                    let props = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
                    let b = self.dc.CreateBitmapFromDxgiSurface(&target.cast::<IDXGISurface>()?, Some(&props))?;
                    *self.tgt.borrow_mut() = Some((key, b.clone()));
                    b
                }
            };
            self.dc.SetTarget(&bmp);
            self.dc.BeginDraw();
            self.dc.SetTransform(&Matrix3x2::identity());
            let c = clip.unwrap_or((0, 0, size.0 as i32, size.1 as i32));
            self.dc.PushAxisAlignedClip(&rf(c.0 as f32, c.1 as f32, c.2 as f32, c.3 as f32), D2D1_ANTIALIAS_MODE_ALIASED);
            self.dc.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            let mut r = Ok(());
            let touches = |b: Rect4| b.0 < c.2 && b.2 > c.0 && b.1 < c.3 && b.3 > c.1;
            for (slot, n) in nests_of(s).filter(|(_, n)| touches(nest_bbox(n, k, size))) { r = r.and(self.nest(slot, &n, k, s.tools.clock, false)); }
            r = r.and(self.strokes_and_costumes(s, k, &touches, size));
            for t in &s.tools.toys {
                if touches(disc_bbox(t.x, t.y - 10.0 * k, 34.0 * k, size)) { self.toy(&PropPose { kind: t.kind, x: t.x, y: t.y - if t.held { 8.0 * k } else { 0.0 }, spin: t.spin }, k); }
            }
            for p in s.poses {
                if let Some(l) = p.lure { match p.species { Species::Frog => self.frog_lure(&l, p, k), Species::Lizard => self.lizard_lure(&l, p, k), _ => self.lure(&l, k, p.fx) } }
                if p.species == Species::Lizard { self.lizard_arm_under(p, k); } // its right arm, under the body like the painted limbs
                if let Some(t) = p.prop { self.toy(&t, k); }
            }
            // a home with a front layer is painted over its sleeper: after every pose that is not lower on the screen than where the sleeper lies
            let mut fronts: Vec<(f32, u8, NestDraw)> = nests_of(s).filter(|(_, n)| has_front(n.species) && touches(nest_bbox(n, k, size))).map(|(slot, n)| (n.y + 12.0 * k, slot, n)).collect();
            fronts.sort_by(|a, b| a.0.total_cmp(&b.0));
            for p in s.poses {
                while fronts.first().is_some_and(|f| f.0 < p.y) { let (_, slot, n) = fronts.remove(0); r = r.and(self.nest(slot, &n, k, s.tools.clock, true)); }
                match p.cut { Some(rc) => r = r.and(self.paint_cut(p, k, rc, size)), None => r = r.and(self.paint(p, k)) }
            }
            for (_, slot, n) in fronts { r = r.and(self.nest(slot, &n, k, s.tools.clock, true)); }
            for p in s.poses { r = r.and(self.overlay(p, k, size, ar)); }
            for p in s.poses {
                if let Some(g) = p.gear { self.gear(&g, p, k); }
                else if let (Species::Frog, Some(_)) = (p.species, p.lure) { self.frog_hold_hand(p, k); }
                else if p.species == Species::Lizard && p.lure.is_some() { self.lizard_marker(0, p, k); } // the foot on the thread
            }
            if let Some(w) = s.tools.wipe { self.wipe(w, size, k); }
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.PopAxisAlignedClip();
            let end = self.dc.EndDraw(None, None);
            r.and(end)
        }
    }

    /// The animal drawn with the part inside an icon's rect cut away (it is hiding behind the icon, or peeking out of it).
    unsafe fn paint_cut(&self, p: &Pose, k: f32, rc: [f32; 4], size: (f32, f32)) -> Result<()> {
        let Ok(f) = self.dc.GetFactory() else { return self.paint(p, k) };
        let g = f.CreatePathGeometry()?;
        let sink = g.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        for (l, t, r, b) in [(-1.0e4, -1.0e4, size.0 + 1.0e4, size.1 + 1.0e4), (rc[0], rc[1], rc[2], rc[3])] {
            sink.BeginFigure(pt(l, t), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(pt(r, t)); sink.AddLine(pt(r, b)); sink.AddLine(pt(l, b));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        sink.Close()?;
        let params = D2D1_LAYER_PARAMETERS1 { contentBounds: rf(-1.0e5, -1.0e5, 1.0e5, 1.0e5), geometricMask: std::mem::ManuallyDrop::new(Some(g.cast()?)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        self.dc.PushLayer(&params, None::<&ID2D1Layer>);
        let r = self.paint(p, k);
        self.dc.PopLayer();
        std::mem::ManuallyDrop::into_inner(params.geometricMask);
        r
    }

    // ---------------------------------------------------------------- nests

    /// The homes' sheet as a bitmap: decoded on first use and kept (about 1.2 MB, whichever animal is on screen).
    unsafe fn nest_sheet(&self) -> Result<ID2D1Bitmap1> {
        if let Some(b) = &*self.nests.borrow() { return Ok(b.clone()); }
        let b = self.dc.CreateBitmapFromWicBitmap(&self.decode(NEST_PNG)?, None)?;
        *self.nests.borrow_mut() = Some(b.clone());
        Ok(b)
    }

    /// The home of species `sp` as the pet of slot `slot` has it: the main pet's is its cell of the shared sheet; the others get their own
    /// copy of the cell (the front cell under it) in the same colour change as their pet (`colony::tint_bgra`), made on first use.
    /// Returns the bitmap and where the back cell and the front cell start in it.
    unsafe fn nest_bitmap(&self, sp: Species, slot: u8) -> Result<(ID2D1Bitmap1, (f32, f32), (f32, f32))> {
        let (c, r) = cell_of(sp);
        if slot == 0 { return Ok((self.nest_sheet()?, (c * NEST_CELL.0, r * NEST_CELL.1), (FRONT_CELL.0 * NEST_CELL.0, FRONT_CELL.1 * NEST_CELL.1))); }
        let own = (0.0, 0.0);
        let front = (0.0, NEST_CELL.1);
        if let Some(e) = self.nest_tint.borrow().iter().find(|e| e.0 == sp && e.1 == slot) { return Ok((e.2.clone(), own, front)); }
        let conv = self.decode(NEST_PNG)?;
        let (w, h) = (NEST_CELL.0 as u32, NEST_CELL.1 as u32);
        let rows = if has_front(sp) { 2 } else { 1 };
        let mut buf = vec![0u8; (w * h * 4 * rows) as usize];
        let stride = w * 4;
        for part in 0..rows {
            let (x, y) = if part == 0 { (c * NEST_CELL.0, r * NEST_CELL.1) } else { (FRONT_CELL.0 * NEST_CELL.0, FRONT_CELL.1 * NEST_CELL.1) };
            let at = (part * h * stride) as usize;
            conv.CopyPixels(&WICRect { X: x as i32, Y: y as i32, Width: w as i32, Height: h as i32 }, stride, &mut buf[at..at + (h * stride) as usize])?;
        }
        crate::pet::colony::tint_bgra(&mut buf, slot);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bmp = self.dc.CreateBitmapFromWicBitmap(&wic.CreateBitmapFromMemory(w, h * rows, &GUID_WICPixelFormat32bppPBGRA, stride, &buf)?, None)?;
        self.nest_tint.borrow_mut().push((sp, slot, bmp.clone()));
        Ok((bmp, own, front))
    }

    /// One home: a soft ground shadow (live, so it stays on the ground while a carried home lifts) and the painted cell of
    /// `nests.png` for the species (`front`: the layer painted over the sleeper instead). The art is made in `assets/pets/nests.html`.
    unsafe fn nest(&self, slot: u8, n: &NestDraw, k: f32, clock: f32, front: bool) -> Result<()> {
        let dc = &self.dc;
        let (bmp, back_at, front_at) = self.nest_bitmap(n.species, self.tone(n.species, slot))?;
        let f = home_scale(n.species);
        let (lift, sway) = if n.moving { (6.0 * k + 1.5 * k * (clock * 9.0).sin(), 0.035 * (clock * 7.0).sin()) } else { (0.0, 0.0) };
        // the cell is 2 art px per unit (times the home's scale); the animal rests on its point (140, 136), 6 units below the nest's position,
        // so a bigger home grows round the animal. A carried home sways a little about its base.
        let s = k * 0.5 * f;
        let (ox, oy) = (n.x - 140.0 * s, n.y + 6.0 * k - 136.0 * s - lift);
        if !front {
            // the ground shadow: centre and half sizes (units) under each home at scale 1, two soft layers; it grows with the home about the resting spot
            let (sx, sy, sw, sh) = match n.species { Species::Frog => (2.0, 19.0, 61.0, 27.0), Species::Cricket => (2.0, 25.0, 56.0, 13.0), Species::Lizard => (3.0, 22.0, 58.0, 24.0), Species::Penguin => (2.0, 23.0, 66.0, 14.0) };
            dc.SetTransform(&Matrix3x2::identity());
            for (grow, a) in [(1.0f32, 0.10f32), (0.86, 0.14)] { dc.FillEllipse(&el(n.x + sx * f * k, n.y + (6.0 + (sy - 6.0) * f) * k + lift * 0.4, sw * f * k * grow, sh * f * k * grow), self.c(0, a)); }
        }
        let at = |x: f32, y: f32| (ox + x * s, oy + y * s);
        let moment = if front || n.moving { None } else { home_moment(slot, clock) };
        if let (Species::Frog, Some(u)) = (n.species, moment) { self.pad_ripples(at(140.0, 114.0), s, u); }
        let (px, py) = (n.x, oy + 200.0 * s);
        let (sn, cs) = sway.sin_cos();
        dc.SetTransform(&Matrix3x2 { M11: cs, M12: sn, M21: -sn, M22: cs, M31: px - px * cs + py * sn, M32: py - px * sn - py * cs });
        // (anisotropic, not cubic: a paint clipped to a dirty rectangle must equal the whole paint to the last level, and cubic resampling of a
        // bitmap drawn near 1:1 differs by one level at a few edge pixels depending on the clip)
        let (col, row) = if front { front_at } else { back_at };
        let src = rf(col, row, col + NEST_CELL.0, row + NEST_CELL.1);
        dc.DrawBitmap(&bmp, Some(&rf(ox, oy, ox + NEST_CELL.0 * s, oy + NEST_CELL.1 * s)), 1.0, D2D1_INTERPOLATION_MODE_ANISOTROPIC, Some(&src), None);
        dc.SetTransform(&Matrix3x2::identity());
        if let Some(u) = moment { self.home_moment_over(n.species, &at, s, u); }
        Ok(())
    }

    /// Two rings that run out from under the pad.
    unsafe fn pad_ripples(&self, c: (f32, f32), s: f32, u: f32) {
        self.dc.SetTransform(&Matrix3x2::identity());
        for d in [0.0f32, 0.25] {
            let v = ((u - d) / 0.75).clamp(0.0, 1.0);
            let g = 0.96 + 0.12 * v;
            self.dc.DrawEllipse(&el(c.0, c.1, 124.0 * s * g, 86.0 * s * g), self.c(0xBFE9E2, 0.55 * (v * PI).sin()), 2.4 * s, None);
        }
    }

    /// The part of a home's moment that lies over it, in the pixels of its cell (`at`), `u` = 0..1.
    unsafe fn home_moment_over(&self, sp: Species, at: &dyn Fn(f32, f32) -> (f32, f32), s: f32, u: f32) {
        let dc = &self.dc;
        let fade = (u * PI).sin();
        match sp {
            // the lotus lights up and lets a petal go
            Species::Frog => {
                let c = at(46.0, 52.0);
                for g in [1.0f32, 0.7, 0.4] { dc.FillEllipse(&el(c.0, c.1, 30.0 * s * g, 24.0 * s * g), self.c(0xFFD27A, 0.13 * fade)); }
                let p = at(52.0 + 60.0 * u + 7.0 * (u * 11.0).sin(), 62.0 + 74.0 * u);
                dc.FillEllipse(&el(p.0, p.1, 6.5 * s, (2.2 + 1.8 * (u * 9.0).cos().abs()) * s), self.c(0xF58AB8, (1.0 - u).min(0.25) * 4.0));
            }
            // a dew drop runs down the leaf, faster and faster
            Species::Cricket => {
                let v = (u / 0.8).min(1.0).powi(2);
                let p = at(140.0 - 62.0 * v, 34.0 + 128.0 * v);
                if u < 0.8 {
                    dc.FillEllipse(&el(p.0, p.1, 5.0 * s, 6.4 * s), self.c(0xD8F6FF, 0.85));
                    dc.FillEllipse(&el(p.0 - 1.6 * s, p.1 - 2.2 * s, 1.7 * s, 1.7 * s), self.c(0xFFFFFF, 0.95));
                } else {
                    let w = (u - 0.8) / 0.2;
                    dc.DrawEllipse(&el(p.0, p.1, (5.0 + 13.0 * w) * s, (2.5 + 5.0 * w) * s), self.c(0xD8F6FF, 0.8 * (1.0 - w)), 1.8 * s, None);
                }
            }
            // warm air trembles over the stone
            Species::Lizard => for i in 0..4 {
                let x0 = 78.0 + 42.0 * i as f32;
                let mut prev = at(x0, 70.0);
                for j in 1..=12 {
                    let y = 70.0 - 5.0 * j as f32;
                    let q = at(x0 + 4.5 * (j as f32 * 0.9 - u * 16.0 + i as f32).sin(), y);
                    dc.DrawLine(pt(prev.0, prev.1), pt(q.0, q.1), self.c(0xFFE7B8, 0.30 * fade * (1.0 - j as f32 / 13.0)), 3.2 * s, None);
                    prev = q;
                }
            },
            // a warm breath leaves the igloo
            Species::Penguin => for i in 0..4 {
                let v = ((u - 0.12 * i as f32) / 0.64).clamp(0.0, 1.0);
                let p = at(140.0 + 9.0 * (v * 5.0 + i as f32).sin(), 44.0 - 32.0 * v);
                dc.FillEllipse(&el(p.0, p.1, (5.0 + 8.0 * v) * s, (4.0 + 6.0 * v) * s), self.c(0xFFFFFF, 0.5 * (v * PI).sin()));
            },
        }
    }

    // ---------------------------------------------------------------- toys, prey, gear

    unsafe fn toy(&self, t: &PropPose, k: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        dc.FillEllipse(&el(t.x + 2.0 * k, t.y + 9.0 * k, 10.0 * k, 3.5 * k), self.c(0, 0.2));
        match t.kind {
            PropKind::Ball => {
                // a rubber ball: warm yellow with two seams that turn as it rolls
                dc.FillEllipse(&el(t.x, t.y, 11.0 * k, 11.0 * k), self.c(0xF2B632, 1.0));
                dc.FillEllipse(&el(t.x + 2.0 * k, t.y + 3.0 * k, 8.0 * k, 7.0 * k), self.c(0xD9892A, 0.55));
                for (a, b) in [(t.spin.cos().abs().max(0.12), 1.0f32), (1.0, t.spin.sin().abs().max(0.12))] { dc.DrawEllipse(&el(t.x, t.y, 11.0 * k * a, 11.0 * k * b), self.c(0x8A4A10, 0.85), 1.4 * k, None); }
                dc.DrawEllipse(&el(t.x, t.y, 11.0 * k, 11.0 * k), self.c(0x7A4A10, 1.0), 1.0 * k, None);
                dc.FillEllipse(&el(t.x - 4.0 * k, t.y - 4.0 * k, 2.6 * k, 2.0 * k), self.c(0xFFFFFF, 0.75));
            }
            PropKind::Leaf => {
                if let Ok(g) = self.geo() {
                    dc.SetTransform(&tf(13.0 * k, 7.0 * k, t.spin, t.x, t.y));
                    dc.FillGeometry(&g.leaf, self.c(0x6FC25A, 1.0), None);
                    dc.DrawGeometry(&g.leaf, self.c(0x22330D, 1.0), 0.09, None);
                    dc.DrawLine(pt(-0.9, 0.0), pt(0.9, 0.0), self.c(0x22330D, 0.8), 0.07, None);
                    dc.SetTransform(&Matrix3x2::identity());
                }
            }
            PropKind::Snowball => {
                dc.FillEllipse(&el(t.x, t.y, 11.0 * k, 11.0 * k), self.c(0xF4FAFF, 1.0));
                dc.FillEllipse(&el(t.x + 3.0 * k, t.y + 4.0 * k, 7.0 * k, 6.0 * k), self.c(0xBBD3E8, 0.8));
                dc.DrawEllipse(&el(t.x, t.y, 11.0 * k, 11.0 * k), self.c(0x8FB0CC, 1.0), 1.0 * k, None);
            }
        }
    }

    /// The bug on its thread: it twitches and its wings buzz.
    unsafe fn lure(&self, l: &Lure, k: f32, fx: f32) {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let (jx, jy) = ((fx * 23.0).sin() * 2.0 * k, (fx * 31.0).cos() * 1.6 * k);
        let (x, y) = (l.x + jx, l.y + jy);
        dc.DrawLine(pt(x, y - 6.0 * k), pt(x + 4.0 * k, y - 58.0 * k), self.c(0x6A5A48, 0.8), 1.0 * k, None);
        dc.FillEllipse(&el(x + 4.0 * k, y - 58.0 * k, 2.0 * k, 2.0 * k), self.c(0x6A5A48, 0.9));
        let flap = 0.55 + 0.45 * (fx * 50.0).sin().abs();
        for s in [-1.0f32, 1.0] { dc.FillEllipse(&el(x + s * 6.0 * k, y - 3.0 * k, 6.0 * k * flap, 3.4 * k), self.c(0xDCEBFF, 0.82)); }
        dc.FillEllipse(&el(x, y, 3.2 * k, 5.2 * k), self.c(0x2A1F18, 1.0));
        dc.FillEllipse(&el(x, y - 5.0 * k, 2.0 * k, 2.0 * k), self.c(0x2A1F18, 1.0));
    }

    /// The marker in the pet's hand or the net it swings.
    unsafe fn gear(&self, g: &Gear, p: &Pose, k: f32) {
        if p.species == Species::Penguin { return self.penguin_gear(g, p, k); }
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        let kp = k * p.scale;
        match *g {
            Gear::Marker { tip, color } if p.species == Species::Cricket => self.cricket_marker(p, tip, color, k), // held in its own front leg
            Gear::Net { at, swing } if p.species == Species::Cricket => self.cricket_net(p, at, swing, k), // held in its own front leg too
            Gear::Marker { tip, color } => {
                if p.species == Species::Frog { self.frog_marker(tip, color, p, k); return; }
                if p.species == Species::Lizard { let _ = tip; self.lizard_marker(color, p, k); return; } // its own front foot holds it
                // the marker sits in the animal's front limb (a paw, or the flipper): the limb comes from its shoulder, bends at an elbow and
                // grips the marker near its tip; the hand shakes a little with the pen (the tip itself is where the stroke is)
                let (dx, dy) = (p.x - tip.0, p.y - 12.0 * kp - tip.1);
                let d = dx.hypot(dy).max(1.0);
                // the shoulder: on the side of the body nearer the pen (the penguin: its flipper)
                let (sn, cs) = p.heading.sin_cos();
                let r = p.species.body().r * kp;
                let side = if p.species == Species::Penguin { (if tip.0 >= p.x { 1.0 } else { -1.0 }, 0.0) } else { (-sn, cs) };
                let side = if side.0 * (tip.0 - p.x) + side.1 * (tip.1 - p.y) < 0.0 && p.species != Species::Penguin { (-side.0, -side.1) } else { side };
                // the marker is held slanted towards the hand's side (about 35 degrees), not pointing at the animal's own face
                let (c, sa) = (0.82f32, 0.57f32);
                let (ux, uy) = ((dx / d) * c + side.0 * sa, (dy / d) * c + side.1 * sa);
                let ul = ux.hypot(uy).max(1e-3);
                let (ux, uy) = (ux / ul, uy / ul); // from the tip towards the hand
                let (nx, ny) = (-uy, ux); // across the marker
                let wob = (p.fx * 17.0).sin();
                let hand = (tip.0 + ux * 13.0 * kp + nx * wob * 1.3 * kp, tip.1 + uy * 13.0 * kp + ny * wob * 1.3 * kp);
                let back = (tip.0 + ux * 34.0 * kp + nx * wob * 2.2 * kp, tip.1 + uy * 34.0 * kp + ny * wob * 2.2 * kp);
                let shoulder = if p.species == Species::Penguin { (p.x + side.0 * r * 0.85, p.y - 36.0 * kp) } else { (p.x + cs * r * 0.35 + side.0 * r * 0.6, p.y + sn * r * 0.35 + side.1 * r * 0.6) };
                let mid = ((shoulder.0 + hand.0) / 2.0, (shoulder.1 + hand.1) / 2.0);
                let (ax, ay) = (hand.0 - shoulder.0, hand.1 - shoulder.1);
                let al = ax.hypot(ay).max(1.0);
                let bend = 3.5 * kp * (1.0 + 0.4 * wob);
                let perp = (-ay / al, ax / al);
                let out = if perp.0 * (mid.0 - p.x) + perp.1 * (mid.1 - p.y) >= 0.0 { 1.0 } else { -1.0 }; // the elbow bends away from the body
                let elbow = (mid.0 + perp.0 * bend * out, mid.1 + perp.1 * bend * out);
                let (limb, edge) = match p.species { Species::Frog => (0xF59A2C, 0x8A4A10), Species::Lizard => (0xE5752F, 0x7A3A12), Species::Cricket => (0xA2CC4A, 0x4C6A1C), Species::Penguin => (0x2B3A55, 0x141C2C) };
                for (w, c) in [(8.6 * kp, edge), (6.4 * kp, limb)] {
                    dc.DrawLine(pt(shoulder.0, shoulder.1), pt(elbow.0, elbow.1), self.c(c, 1.0), w, None);
                    dc.DrawLine(pt(elbow.0, elbow.1), pt(hand.0, hand.1), self.c(c, 1.0), w, None);
                    dc.FillEllipse(&el(elbow.0, elbow.1, w * 0.5, w * 0.5), self.c(c, 1.0));
                }
                dc.DrawLine(pt(back.0, back.1), pt(tip.0, tip.1), self.c(0x30343C, 1.0), 6.0 * k, None); // the barrel
                dc.DrawLine(pt(back.0, back.1), pt(tip.0 + ux * 9.0 * k, tip.1 + uy * 9.0 * k), self.c(color, 1.0), 6.2 * k, None); // the cap, in the ink's colour
                dc.FillEllipse(&el(tip.0, tip.1, 2.6 * k, 2.6 * k), self.c(color, 1.0));
                // the hand over the marker: a fist with the thumb across
                dc.FillEllipse(&el(hand.0, hand.1, 5.2 * kp, 4.8 * kp), self.c(edge, 1.0));
                dc.FillEllipse(&el(hand.0, hand.1, 4.2 * kp, 3.8 * kp), self.c(limb, 1.0));
                dc.DrawLine(pt(hand.0 - nx * 3.2 * kp - ux * 1.6 * kp, hand.1 - ny * 3.2 * kp - uy * 1.6 * kp), pt(hand.0 + nx * 3.2 * kp - ux * 1.6 * kp, hand.1 + ny * 3.2 * kp - uy * 1.6 * kp), self.c(edge, 0.8), 0.9 * kp, None);
            }
            Gear::Net { at, swing } => {
                // the hoop sweeps over the prey from one side to the other
                let u = swing.clamp(0.0, 1.0);
                let (hx, hy) = (at.0 + (u - 0.5) * 70.0 * k, at.1 - (1.0 - (2.0 * u - 1.0).powi(2)) * 26.0 * k - 6.0 * k);
                let (hx0, hy0) = (p.x + (p.heading.cos()) * 20.0 * kp, p.y - 14.0 * kp);
                dc.DrawLine(pt(hx0, hy0), pt(hx, hy), self.c(0x7A5A32, 1.0), 3.2 * k, None); // the handle
                let (rx, ry) = (24.0 * k, 17.0 * k);
                dc.FillEllipse(&el(hx, hy, rx, ry), self.c(0xFFFFFF, 0.22));
                for i in -2..=2 { let o = i as f32 * 0.4; dc.DrawLine(pt(hx + o * rx, hy - ry * (1.0 - o * o).max(0.0).sqrt()), pt(hx + o * rx, hy + ry * (1.0 - o * o).max(0.0).sqrt()), self.c(0xFFFFFF, 0.5), 0.9 * k, None); }
                for i in -1..=1 { let o = i as f32 * 0.5; dc.DrawLine(pt(hx - rx * (1.0 - o * o).sqrt(), hy + o * ry), pt(hx + rx * (1.0 - o * o).sqrt(), hy + o * ry), self.c(0xFFFFFF, 0.5), 0.9 * k, None); }
                dc.DrawEllipse(&el(hx, hy, rx, ry), self.c(0x7A5A32, 1.0), 2.6 * k, None);
            }
        }
    }

    // ---------------------------------------------------------------- strokes, costumes, wipe

    unsafe fn strokes_and_costumes(&self, s: &Scene, k: f32, touches: &dyn Fn(Rect4) -> bool, size: (f32, f32)) -> Result<()> {
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        for st in &s.tools.strokes {
            let Some(o) = s.tools.origin(st, s.items) else { continue };
            if s.tools.local_t(st) <= 0.0 { continue; }
            if st.spec.kind.is_text() {
                let (l, t, r, b) = tools::words_box(&st.spec);
                let pad = tools::words_pad(&st.spec);
                if !touches(clip_to(((o.0 + l - pad) as i32, (o.1 + t - pad) as i32, (o.0 + r + pad) as i32 + 1, (o.1 + b + pad) as i32 + 1), size)) { continue; }
                self.words(st, o, s.tools.wipe_u(st))?;
                continue;
            }
            let Some(paths) = s.tools.paths_now(st, s.items) else { continue };
            let pts: Vec<(f32, f32)> = paths.iter().flatten().copied().collect();
            if pts.is_empty() { continue; }
            let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for q in &pts { l = l.min(q.0); t = t.min(q.1); r = r.max(q.0); b = b.max(q.1); }
            if !touches(clip_to(((l - 14.0 * k) as i32, (t - 14.0 * k) as i32, (r + 14.0 * k) as i32, (b + 14.0 * k) as i32), size)) { continue; }
            let col = st.spec.color;
            if st.spec.kind == Ink::Foot {
                for (i, q) in pts.iter().enumerate() {
                    let next = pts.get(i + 1).or(pts.get(i.wrapping_sub(1))).copied().unwrap_or(*q);
                    let a = (next.1 - q.1).atan2(next.0 - q.0) + if i + 1 < pts.len() { 0.0 } else { PI };
                    dc.SetTransform(&tf(k, k, a, q.0, q.1));
                    dc.FillEllipse(&el(0.0, 0.0, 6.0, 4.6), self.c(col, 0.95)); // the pad
                    for (tx, ty) in [(7.0f32, -4.5f32), (9.5, 0.0), (7.0, 4.5)] { dc.FillEllipse(&el(tx, ty, 2.4, 2.4), self.c(col, 0.95)); }
                }
                dc.SetTransform(&Matrix3x2::identity());
            } else {
                self.pen(&paths, col, 3.4 * k);
            }
        }
        for c in &s.tools.costumes {
            let Some(it) = s.items.iter().find(|i| i.name == c.spec.anchor) else { continue };
            if !touches(clip_to(((it.l - 20.0 * k) as i32, (it.t - 60.0 * k) as i32, (it.r + 20.0 * k) as i32, (it.b + 20.0 * k) as i32), size)) { continue; }
            self.costume(c.spec.kind, c.spec.color, it, k, ease_out(((s.tools.clock - c.born) / 0.3).clamp(0.0, 1.0)))?;
        }
        dc.SetTransform(&Matrix3x2::identity());
        Ok(())
    }

    /// Pen paths as marker lines (round dots at the joints).
    unsafe fn pen(&self, paths: &[Vec<(f32, f32)>], col: u32, w: f32) {
        let dc = &self.dc;
        for p in paths {
            for seg in p.windows(2) { dc.DrawLine(pt(seg[0].0, seg[0].1), pt(seg[1].0, seg[1].1), self.c(col, 0.92), w, None); }
            for q in p.iter().step_by(2) { dc.FillEllipse(&el(q.0, q.1, w * 0.5, w * 0.5), self.c(col, 0.92)); }
        }
    }

    /// A line of words written with the marker: it appears by a wipe that follows the pen, from the side the text starts on (right to
    /// left for Arabic, left to right for English), never letter by letter (that would break Arabic's joined letters). A signature
    /// ends with its mark, drawn stroke by stroke once the name is written. `u` is how far the pen has got, 0..1.
    unsafe fn words(&self, st: &Stroke, o: (f32, f32), u: f32) -> Result<()> {
        let sp = &st.spec;
        let k = (sp.size / 22.0).max(0.5); // the marker's thickness follows the line's own size
        let rtl = scrawl::is_rtl(&sp.text);
        let (weight, slant, tilt) = match sp.kind { Ink::Sign(a) => scrawl::hand(a), _ => (2, false, ((sp.seed % 100) as f32 / 100.0 - 0.5) * 0.12) };
        let sign = matches!(sp.kind, Ink::Sign(_));
        let uw = if sign { (u / 0.8).min(1.0) } else { u };
        let w = [DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_BOLD][(weight as usize).clamp(1, 3) - 1];
        let f = self.dw.CreateTextFormat(FONT, self.fonts.as_ref(), w, if slant { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL }, DWRITE_FONT_STRETCH_NORMAL, sp.size,
            if rtl { w!("ar-jo") } else { w!("en-us") })?;
        if rtl { f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?; }
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let (bl, _, br, bb) = tools::words_box(sp);
        let layout = self.dw.CreateTextLayout(&w16(&sp.text), &f, (br - bl).max(10.0), bb * 1.2)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        // the text's own edges on the screen (the layout box's left edge is `o.0 + bl`)
        let (tl, tr) = (o.0 + bl + m.left, o.0 + bl + m.left + m.width);
        let pad = 3.0 * k;
        let wipe = if rtl { rf(tr - (m.width + pad) * uw, o.1 - sp.size * 2.0, tr + pad, o.1 + sp.size * 3.0) } else { rf(tl - pad, o.1 - sp.size * 2.0, tl + (m.width + pad) * uw, o.1 + sp.size * 3.0) };
        let dc = &self.dc;
        dc.SetTransform(&Matrix3x2::identity());
        if uw > 0.0 {
            dc.PushAxisAlignedClip(&wipe, D2D1_ANTIALIAS_MODE_ALIASED);
            dc.SetTransform(&tf(1.0, 1.0, tilt, o.0, o.1));
            dc.DrawTextLayout(pt(bl, 0.0), &layout, self.c(sp.color, 0.93), D2D1_DRAW_TEXT_OPTIONS_NONE);
            dc.SetTransform(&Matrix3x2::identity());
            dc.PopAxisAlignedClip();
        }
        if let (Ink::Sign(who), true) = (sp.kind, u > 0.8) {
            // the mark follows the name's trailing end, in the same hand
            let z = sp.size * 1.1;
            let x = if rtl { tl - sp.size * 0.45 - z / 2.0 } else { tr + sp.size * 0.45 + z / 2.0 };
            let paths = tools::reveal(&scrawl::mark_paths(who, z), (u - 0.8) / 0.2, 1.0, true);
            dc.SetTransform(&tf(1.0, 1.0, tilt, o.0, o.1));
            let p: Vec<Vec<(f32, f32)>> = paths.into_iter().map(|p| p.into_iter().map(|q| (x - o.0 + q.0, sp.size * 0.7 + q.1)).collect()).collect();
            self.pen(&p, sp.color, 2.4 * k);
            dc.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// A costume on one icon: hats sit on its top edge, stickers on its corner, a tint over all of it. `pop` runs 0..1 as it appears.
    unsafe fn costume(&self, kind: Cost, color: u32, it: &Item, k: f32, pop: f32) -> Result<()> {
        let dc = &self.dc;
        let g = self.geo()?;
        let (cx, w) = ((it.l + it.r) / 2.0, it.r - it.l);
        let s = (0.4 + 0.6 * pop).min(1.0);
        match kind {
            Cost::Party => {
                dc.SetTransform(&tf(26.0 * k * s, 34.0 * k * s, 0.22, cx - w * 0.12, it.t + 8.0 * k - 12.0 * k * s));
                dc.FillGeometry(&g.cone, self.c(color, 1.0), None);
                dc.DrawGeometry(&g.cone, self.c(0x4A1C0A, 1.0), 0.05, None);
                for (u, v) in [(-0.25f32, 0.15f32), (0.2, 0.35), (0.0, -0.4)] { dc.FillEllipse(&el(u, v, 0.1, 0.1), self.c(0xFFF3DF, 1.0)); }
                dc.SetTransform(&tf(5.0 * k * s, 5.0 * k * s, 0.0, cx - w * 0.12 + 5.0 * k, it.t - 26.0 * k * s));
                dc.FillEllipse(&el(0.0, 0.0, 1.0, 1.0), self.c(0xFFF3DF, 1.0));
            }
            Cost::Crown => {
                dc.SetTransform(&tf(24.0 * k * s, 17.0 * k * s, -0.08, cx, it.t + 4.0 * k - 8.0 * k * s));
                dc.FillGeometry(&g.crown, self.c(0xF2B632, 1.0), None);
                dc.DrawGeometry(&g.crown, self.c(0x7A4A0A, 1.0), 0.06, None);
                for u in [-0.6f32, 0.0, 0.6] { dc.FillEllipse(&el(u, 0.25, 0.14, 0.14), self.c(color, 1.0)); }
            }
            Cost::Cap => {
                dc.SetTransform(&tf(22.0 * k * s, 18.0 * k * s, 0.0, cx, it.t + 6.0 * k));
                dc.FillGeometry(&g.dome, self.c(color, 1.0), None);
                dc.DrawGeometry(&g.dome, self.c(0x1A1A2A, 1.0), 0.06, None);
                dc.SetTransform(&Matrix3x2::identity());
                dc.FillRoundedRectangle(&rr(cx + 2.0 * k, it.t + 2.0 * k, cx + 30.0 * k * s, it.t + 8.0 * k, 3.0 * k), self.c(color, 1.0));
                dc.DrawRoundedRectangle(&rr(cx + 2.0 * k, it.t + 2.0 * k, cx + 30.0 * k * s, it.t + 8.0 * k, 3.0 * k), self.c(0x1A1A2A, 1.0), 1.0 * k, None);
            }
            Cost::Star => {
                dc.SetTransform(&tf(13.0 * k * s, 13.0 * k * s, 0.2, it.r - 6.0 * k, it.t + 12.0 * k));
                dc.FillGeometry(&g.star, self.c(color, 1.0), None);
                dc.DrawGeometry(&g.star, self.c(0x7A4A0A, 1.0), 0.09, None);
            }
            Cost::Heart => {
                dc.SetTransform(&Matrix3x2 { M11: 12.0 * k * s, M12: 0.0, M21: 0.0, M22: 12.0 * k * s, M31: it.r - 6.0 * k, M32: it.t + 12.0 * k });
                dc.FillGeometry(&self.heart, self.c(color, 1.0), None);
                dc.DrawGeometry(&self.heart, self.c(0x8A1F3C, 1.0), 0.09, None);
            }
            Cost::Tint => {
                dc.SetTransform(&Matrix3x2::identity());
                dc.FillRoundedRectangle(&rr(it.l + 4.0 * k, it.t + 2.0 * k, it.r - 4.0 * k, it.b - 2.0 * k, 10.0 * k), self.c(color, 0.30 * pop));
                dc.DrawRoundedRectangle(&rr(it.l + 4.0 * k, it.t + 2.0 * k, it.r - 4.0 * k, it.b - 2.0 * k, 10.0 * k), self.c(color, 0.8 * pop), 1.6 * k, None);
            }
            Cost::Tag => {
                dc.SetTransform(&Matrix3x2::identity());
                let (l, t, r, b) = (cx - 24.0 * k, it.b - 14.0 * k, cx + 24.0 * k, it.b + 5.0 * k);
                dc.FillRoundedRectangle(&rr(l, t, r, b, 5.0 * k), self.c(0xFFFFFF, 0.95 * pop));
                dc.DrawRoundedRectangle(&rr(l, t, r, b, 5.0 * k), self.c(color, pop), 1.6 * k, None);
                for seg in [[(-9.0f32, 0.0f32), (-4.0, 4.0)], [(-4.0, 4.0), (8.0, -4.0)]] {
                    dc.DrawLine(pt(cx + seg[0].0 * k, (t + b) / 2.0 + seg[0].1 * k), pt(cx + seg[1].0 * k, (t + b) / 2.0 + seg[1].1 * k), self.c(0x3FA34D, pop), 2.4 * k, None);
                }
            }
        }
        dc.SetTransform(&Matrix3x2::identity());
        Ok(())
    }

    /// "Back to normal": a soft light band sweeps across the screen with a few sparkles.
    unsafe fn wipe(&self, t: f32, size: (f32, f32), k: f32) {
        let dc = &self.dc;
        let u = (t / WIPE_S).clamp(0.0, 1.0);
        let x = -size.0 * 0.2 + u * size.0 * 1.4;
        let fade = 1.0 - u * 0.5;
        dc.SetTransform(&Matrix3x2::identity());
        // a slanted band made of a few wide strokes of decreasing light
        for (i, a) in [0.05f32, 0.10, 0.16, 0.10, 0.05].into_iter().enumerate() {
            let o = (i as f32 - 2.0) * 30.0 * k;
            dc.DrawLine(pt(x + o, 0.0), pt(x + o - size.1 * 0.25, size.1), self.c(0xFFFFFF, a * fade), 34.0 * k, None);
        }
        for i in 0..14u32 {
            let (fx, fy) = (((i * 7919) % 100) as f32 / 100.0, ((i * 104729) % 100) as f32 / 100.0);
            let near = 1.0 - ((fx * size.0 - x).abs() / (260.0 * k)).min(1.0);
            if near > 0.0 {
                let r = (2.0 + 5.0 * near) * k * (1.0 - u * 0.4);
                let (px, py) = (fx * size.0, fy * size.1);
                dc.DrawLine(pt(px - r, py), pt(px + r, py), self.c(0xFFF3C0, near), 1.6 * k, None);
                dc.DrawLine(pt(px, py - r), pt(px, py + r), self.c(0xFFF3C0, near), 1.6 * k, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::Face;
    const SIZE: (f32, f32) = (1920.0, 1200.0);

    #[test]
    fn a_pose_box_holds_its_bubble_and_stays_on_the_screen() {
        let mut p = Pose { x: 100.0, y: 60.0, bubble: Some("Comfy, this Holiday folder!".into()), ..Pose::at_rest(Species::Frog) };
        let b = pose_bbox(&p, 1.25, SIZE);
        assert!(b.0 == 0 && b.1 == 0 && b.2 > 100 && b.3 > 60, "clipped to the screen: {b:?}");
        p.x = 900.0; p.y = 700.0;
        let wide = pose_bbox(&p, 1.25, SIZE);
        p.bubble = None; p.face = Face::Plain;
        let tight = pose_bbox(&p, 1.25, SIZE);
        assert!(wide.0 < tight.0 && wide.2 > tight.2 && wide.1 < tight.1, "a bubble needs more room: {wide:?} vs {tight:?}");
        assert!(tight.0 < 900 && tight.2 > 900 && tight.1 < 700 && tight.3 > 700);
    }

    /// Boxes that touch are one; far-apart ones stay apart; a pet and its nearby toy become one box.
    #[test]
    fn far_apart_boxes_stay_apart() {
        let far = vec![(0, 0, 300, 300), (900, 100, 1200, 400), (1500, 800, 1800, 1100)];
        assert_eq!(merge_boxes(far.clone()), far, "three pets far apart: three areas");
        assert_eq!(merge_boxes(vec![(0, 0, 300, 300), (250, 250, 500, 500)]), vec![(0, 0, 500, 500)], "overlapping: one");
        assert_eq!(merge_boxes(vec![(0, 0, 300, 300), (305, 0, 600, 300)]), vec![(0, 0, 600, 300)], "side by side: one");
        assert_eq!(merge_boxes(vec![(0, 0, 100, 100), (400, 400, 500, 500)]).len(), 2, "a union eight times the area stays two");
        assert_eq!(merge_boxes(vec![]), vec![]);
        // the total area painted for three far-apart pets is far less than the box across them
        let u = far.iter().fold(None, |a, &b| union(a, Some(b))).unwrap();
        let (sum, whole): (i64, i64) = (far.iter().map(|r| ((r.2 - r.0) * (r.3 - r.1)) as i64).sum(), ((u.2 - u.0) * (u.3 - u.1)) as i64);
        assert!(sum * 5 < whole, "{sum} against {whole}");
    }

    #[test]
    fn union_grows_and_ignores_none() {
        assert_eq!(union(None, None), None);
        assert_eq!(union(Some((1, 2, 3, 4)), None), Some((1, 2, 3, 4)));
        assert_eq!(union(Some((1, 2, 3, 4)), Some((0, 5, 9, 6))), Some((0, 2, 9, 6)));
    }

    /// The dirty box of a quiet scene is empty (nothing to send); a pet or an animating stroke adds its own box; the wipe is the whole screen.
    #[test]
    fn only_moving_things_make_the_dynamic_box() {
        let tools = Tools::default();
        let quiet = Scene { poses: &[], nest: Some(NestDraw { species: Species::Frog, x: 500.0, y: 500.0, moving: false }), colony: &[], tools: &tools, items: &[] };
        assert_eq!(dynamic_bbox(&quiet, 1.25, SIZE), None, "a resting nest is static");
        // its own little moment: a few seconds, rarely, inside its own box; never two homes at once
        let on: Vec<Vec<f32>> = (0..3u8).map(|s| (0..6000).map(|i| i as f32 * 0.1).filter(|&c| home_moment(s, c).is_some()).collect()).collect();
        assert!(on.iter().all(|v| (30.0..45.0).contains(&(v.len() as f32 * 0.1))), "about 2.8 s in 45: {:?}", on.iter().map(Vec::len).collect::<Vec<_>>());
        assert!(on[0].iter().all(|c| !on[1].contains(c) && !on[2].contains(c)));
        let live = Tools { clock: 21.0, ..Tools::default() };
        assert_eq!(dynamic_bbox(&Scene { tools: &live, ..quiet }, 1.25, SIZE), Some(nest_bbox(&quiet.nest.unwrap(), 1.25, SIZE)));
        let carried = Scene { nest: Some(NestDraw { moving: true, ..quiet.nest.unwrap() }), ..quiet };
        assert!(dynamic_bbox(&carried, 1.25, SIZE).is_some());
        let mut t = Tools::default();
        t.add_stroke(crate::pet::tools::StrokeSpec { kind: Ink::Squiggle, anchor: None, at: (700.0, 300.0), size: 40.0, color: 1, seed: 3, dur: 2.0, text: String::new(), delay: 0.0 });
        t.tick(1.0);
        let s = Scene { poses: &[], nest: None, colony: &[], tools: &t, items: &[] };
        let b = dynamic_bbox(&s, 1.25, SIZE).expect("a stroke being drawn is dynamic");
        assert!(b.0 >= 600 && b.2 <= 1000 && b.1 >= 200 && b.3 <= 450, "{b:?}");
        let mut t2 = Tools::default();
        t2.add_costume(crate::pet::tools::CostumeSpec { anchor: "x".into(), kind: Cost::Tag, color: 1 });
        t2.normal();
        assert_eq!(dynamic_bbox(&Scene { poses: &[], nest: None, colony: &[], tools: &t2, items: &[] }, 1.25, SIZE), Some((0, 0, 1920, 1200)));
    }
}
