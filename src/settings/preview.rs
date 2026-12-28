//! The pet preview gallery on the "Desktop pet" page: what each animal sounds like, how it moves, what its face does and
//! which toys it plays with. Nothing here is a copy of the pet's art or audio: the tiles are the real painter's frames
//! (`Painter::draw_scene` into an offscreen atlas, one PNG per animal), and a sound is the real `sound::Audio`.
//!
//! Data-driven: the sounds come from `sound::clip_for` over every `Sfx`, the actions from `row_of` (an action is listed when
//! it changes the sprite row), the faces from `Face`, the toys from `toy_of` / `nets`. A new clip, clip use, animation, face or
//! toy appears with no page edit; the match statements below have no wildcard arm, so a new enum variant stops the build until
//! it has a tile, and the tests check every variant is drawn by some tile.
//!
//! RAM: nothing is kept. The page asks for one animal when the pet page opens, the worker makes the device, painter and atlas,
//! sends one PNG and drops all of it; the page drops its copy when it leaves the pet page.
use super::{push, Proxy};
use crate::pet::brain::{self, eat_len, toy_of, Anim, EatKind, Eating, Face, Feel, Gear, Lure, Pose, PropKind, PropPose, Sfx, Species, HELD_LIFT};
use crate::pet::colony;
use crate::pet::draw::{art, home_scale, row_of, NestDraw, Painter, Scene};
use crate::pet::sound::{clip_for, Audio, CLIPS};
use crate::pet::tools::Tools;
use serde_json::{json, Value};
use std::f32::consts::{FRAC_PI_2, TAU};
use windows::core::*;
use windows::Win32::Foundation::{E_FAIL, HGLOBAL};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

/// A tile is this many CSS pixels square on the page; the atlas is made `dpr` times larger so it stays sharp.
pub const CELL: u32 = 128;
/// Painter units (logical pixels) to atlas pixels at `CELL`: a 166-unit frog cell is 133 px, its paint 120, in a 128 px tile.
const K: f32 = 0.8;
/// Where the animal stands in a tile, CSS px from its top-left: the middle of a sprite seen from above (it spans about 120 px, with
/// room above for a leap), the feet of the standing penguin. A leap and a mark above the head still fit.
fn stand(sp: Species) -> (f32, f32) { (64.0, if art(sp).stand { 100.0 } else { 76.0 }) }
/// The atlas has this many columns (a tile's frames lie in one row); a tile never has more frames.
const COLS: usize = 8;

/// Where one frame is drawn: the animal's stand point and the tile's top-left in atlas pixels, and atlas pixels per CSS pixel.
#[derive(Clone, Copy)]
struct At { o: (f32, f32), cell: (f32, f32), s: f32 }
impl At {
    fn k(&self) -> f32 { K * self.s }
    /// A point `dx`, `dy` painter units from the stand point.
    fn off(&self, dx: f32, dy: f32) -> (f32, f32) { (self.o.0 + dx * self.k(), self.o.1 + dy * self.k()) }
}

/// The nest tile is drawn smaller than the other tiles when the home is bigger than the tile (a lily pad is 217 units across): by the
/// factor that keeps the whole home inside the 128 px tile.
fn nest_zoom(sp: Species) -> f32 { (120.0 / (140.0 * K * home_scale(sp))).min(1.0) }

/// One frame: the animals to paint and, for the nest tile, the nest.
pub struct Frame { pub poses: Vec<Pose>, pub nest: Option<NestDraw> }

/// One tile of the gallery: `n` frames played at `fps`, `make(i, at)` builds frame `i`.
pub struct Tile { pub group: &'static str, pub id: String, pub n: usize, pub fps: f32, make: Box<dyn Fn(usize, At) -> Frame>,
    /// A caption of its own (English, Arabic) instead of the page's label for the tile: the colony's pets are shown by name.
    pub label: Option<(String, String)> }

fn tile(group: &'static str, id: impl Into<String>, n: usize, fps: f32, make: impl Fn(usize, At) -> Frame + 'static) -> Tile {
    assert!(n >= 1 && n <= COLS, "a tile has 1..={COLS} frames");
    Tile { group, id: id.into(), n, fps, make: Box::new(make), label: None }
}

fn solo(p: Pose) -> Frame { Frame { poses: vec![p], nest: None } }

/// Every animation the brain can ask for, for `sp`: the ones that change the animal's sprite row (an `Anim` the sheet draws as the idle
/// row has nothing to show).
fn anims(sp: Species) -> Vec<Anim> {
    let all = [Anim::Idle, Anim::Walk, Anim::Crouch, Anim::Launch, Anim::Air, Anim::Land, Anim::Eat(sp.eat_kind()), Anim::Slide, Anim::Held, Anim::Chirp, Anim::Tug, Anim::Ears];
    let idle = Pose::at_rest(sp);
    all.into_iter().filter(|&a| {
        let mut p = Pose::at_rest(sp);
        p.anim = a;
        // the pose that makes each animation show its own frame (the eat rows depend on the clock and the target)
        if let Anim::Eat(k) = a { p.eat = Some(Eating { kind: k, t: 0.2, target: (0.0, 0.0) }); }
        a == Anim::Idle || row_of(&p) != row_of(&idle)
    }).collect()
}

/// The heading that shows the animal best: the penguin from the front, the others in profile.
fn front(sp: Species) -> f32 { if sp == Species::Penguin { FRAC_PI_2 } else { 0.0 } }

fn base(sp: Species, at: At, heading: f32) -> Pose { Pose { x: at.o.0, y: at.o.1, heading, ..Pose::at_rest(sp) } }

/// The action tiles of `sp`: what it does, from the list of animations that show.
fn actions(sp: Species) -> Vec<Tile> {
    let list = anims(sp);
    let mut out = Vec::new();
    let mut jumped = false;
    for a in list.iter().copied() {
        match a {
            Anim::Idle => out.push(tile("actions", "idle", 6, 3.0, move |i, at| {
                let u = i as f32 / 6.0;
                // it looks about, and blinks once (no pupils)
                let look = [Some((0.6, 0.3)), Some((0.2, 0.6)), Some((-0.5, 0.3)), None, Some((-0.2, -0.4)), Some((0.5, -0.3))][i];
                solo(Pose { look, squash: 0.03 * (u * TAU).sin(), ..base(sp, at, front(sp)) })
            })),
            Anim::Walk => out.push(tile("actions", "walk", 8, 10.0, move |i, at| solo(Pose { anim: Anim::Walk, cycle: i as f32 / 8.0 * TAU, look: Some((0.9, 0.0)), ..base(sp, at, 0.0) }))),
            // the four parts of a hop are one tile, each part only where this animal draws it differently from standing
            Anim::Crouch | Anim::Launch | Anim::Air | Anim::Land => if !jumped {
                jumped = true;
                let stages: Vec<(Anim, usize)> = [(Anim::Crouch, 2), (Anim::Launch, 1), (Anim::Air, 3), (Anim::Land, 1), (Anim::Idle, 1)].into_iter()
                    .filter(|(s, _)| *s == Anim::Idle || list.contains(s)).flat_map(|(s, n)| (0..n).map(move |j| (s, j))).collect();
                let n = stages.len().min(COLS);
                out.push(tile("actions", "jump", n, 7.0, move |i, at| {
                    let (stage, j) = stages[i];
                    let h = sp.max_lift().min(32.0);
                    let (squash, lift) = match stage {
                        Anim::Crouch => (-0.2, 0.0), Anim::Launch => (0.2, 0.3 * h), Anim::Land => (-0.25, 0.0),
                        Anim::Air => (0.12, h * [0.8, 1.0, 0.8][j.min(2)]),
                        _ => (0.0, 0.0),
                    };
                    solo(Pose { anim: stage, squash, lift: lift * at.k(), ..base(sp, at, 0.0) })
                }));
            },
            Anim::Eat(kind) => out.push(tile("actions", "eat", 8, (8.0 / eat_len(kind)).clamp(4.0, 14.0), move |i, at| {
                let target = at.off(sp.food_gap(), 0.0);
                let t = i as f32 / 8.0 * eat_len(kind);
                solo(Pose { anim: Anim::Eat(kind), eat: Some(Eating { kind, t, target }), t, fly: Some(target), look: Some((1.0, 0.0)), ..base(sp, at, 0.0) })
            })),
            Anim::Slide => out.push(tile("actions", "slide", 6, 6.0, move |i, at| {
                let u = i as f32 / 6.0 * TAU;
                solo(Pose { anim: Anim::Slide, x: at.o.0 + 8.0 * at.s * u.sin(), squash: 0.03 * u.cos(), ..base(sp, at, 0.0) })
            })),
            Anim::Held => out.push(tile("actions", "held", 8, 9.0, move |i, at| {
                // the face has settled to "resigned" (held longer than a second); the legs kick two frames
                solo(Pose { anim: Anim::Held, lift: HELD_LIFT * at.k(), t: 2.0 + i as f32 * 0.1, face: Face::Resigned, look: Some((0.0, 0.75)), ..base(sp, at, front(sp)) })
            })),
            Anim::Chirp => out.push(tile("actions", "chirp", 6, 8.0, move |i, at| solo(Pose { anim: Anim::Chirp, t: i as f32 * 0.08, fx: i as f32 * 0.15, ..base(sp, at, 0.0) }))),
            Anim::Ears => out.push(tile("actions", "ears", 4, 6.0, move |i, at| solo(Pose { anim: Anim::Ears, squash: -0.06 - 0.03 * (i % 2) as f32, ..base(sp, at, 0.0) }))),
            Anim::Tug => out.push(tile("actions", "tug", 8, 3.5, move |i, at| solo(Pose { anim: Anim::Tug, t: i as f32 * 0.42, look: Some((1.0, 0.0)), ..base(sp, at, 0.0) }))),
        }
    }
    // asleep is not an animation of its own: eyes shut, "zz", the night cap
    out.push(tile("actions", "sleep", 6, 3.0, move |i, at| {
        solo(Pose { zz: true, cap: true, look: None, fx: i as f32 * 0.4, ..base(sp, at, if sp == Species::Penguin { FRAC_PI_2 } else { -2.4 }) })
    }));
    out
}

/// What a face needs around it: the feeling that drives it, the hunger, and whether the animal is in the hand.
fn mood_of(face: Face) -> (Feel, f32, bool) {
    match face {
        Face::Plain => (Feel::Content, 0.4, false), Face::Sated => (Feel::Content, 0.05, false), Face::Happy => (Feel::Happy, 0.4, false),
        Face::Annoyed => (Feel::Annoyed, 0.4, false), Face::Angry => (Feel::Angry, 0.4, false), Face::Dizzy => (Feel::Dizzy, 0.4, false),
        Face::Surprised => (Feel::Content, 0.4, true), Face::Resigned => (Feel::Content, 0.4, true), Face::Hungry => (Feel::Content, 1.0, false),
        Face::Focus => (Feel::Content, 0.4, false),
    }
}

const FACES: [(Face, &str); 10] = [(Face::Plain, "plain"), (Face::Sated, "sated"), (Face::Happy, "happy"), (Face::Annoyed, "annoyed"), (Face::Angry, "angry"),
    (Face::Dizzy, "dizzy"), (Face::Surprised, "surprised"), (Face::Resigned, "resigned"), (Face::Hungry, "hungry"), (Face::Focus, "focus")];

fn moods(sp: Species) -> Vec<Tile> {
    FACES.iter().map(|&(face, id)| tile("moods", id, 8, 6.0, move |i, at| {
        let (feel, hunger, held) = mood_of(face);
        let fx = i as f32 * 0.3;
        let look = match face { Face::Dizzy => Some(((fx * 9.0).cos(), (fx * 9.0).sin())), Face::Resigned => Some((0.0, 0.75)), _ => Some((0.6, 0.3)) };
        let (anim, lift, t) = if held { (Anim::Held, HELD_LIFT * at.k(), if face == Face::Surprised { 0.3 } else { 2.0 }) } else { (Anim::Idle, 0.0, 0.0) };
        solo(Pose { feel, face, hunger, fx, look, anim, lift, t, squash: 0.03 * (fx * 2.0).sin(), ..base(sp, at, front(sp)) })
    })).collect()
}

fn prop_id(k: PropKind) -> &'static str { match k { PropKind::Ball => "ball", PropKind::Leaf => "leaf", PropKind::Snowball => "snowball" } }
fn marker_color(sp: Species) -> u32 { match sp { Species::Frog => 0x3FA34D, Species::Lizard => 0xE5752F, Species::Cricket => 0x8A63D2, Species::Penguin => 0x2F7BD9 } }

/// The toys and tools: its own toy, the hunt (net or prey on a thread), the marker, and the nest.
fn toys(sp: Species) -> Vec<Tile> {
    // beside the toy the animal stands a little to the left, facing it
    let near = move |at: At| Pose { look: Some((1.0, 0.1)), ..base(sp, At { o: at.off(-16.0, 0.0), ..at }, 0.0) };
    let kind = toy_of(sp);
    let mut v = vec![tile("toys", prop_id(kind), 8, 8.0, move |i, at| {
        let u = i as f32 / 8.0 * TAU;
        let (x, y) = at.off(46.0 + 7.0 * u.sin(), 6.0);
        Frame { poses: vec![Pose { prop: Some(PropPose { kind, x, y, spin: u * 2.0 }), ..near(at) }], nest: None }
    })];
    if brain::nets(sp) {
        v.push(tile("toys", "net", 8, 8.0, move |i, at| {
            let (x, y) = at.off(50.0, 10.0);
            Frame { poses: vec![Pose { gear: Some(Gear::Net { at: (x, y), swing: i as f32 / 7.0 }), lure: Some(Lure { x, y }), fx: i as f32 * 0.1, ..near(at) }], nest: None }
        }));
    } else {
        v.push(tile("toys", "prey", 6, 8.0, move |i, at| {
            let (x, y) = at.off(50.0, 10.0);
            Frame { poses: vec![Pose { lure: Some(Lure { x, y }), fx: i as f32 * 0.1, ..near(at) }], nest: None }
        }));
    }
    v.push(tile("toys", "marker", 8, 8.0, move |i, at| {
        let u = i as f32 / 8.0 * TAU;
        let tip = at.off(40.0 + 12.0 * u.sin(), 14.0 + 5.0 * u.cos());
        if sp == Species::Frog {
            // the frog holds the pen in its own right hand, facing the paper, and the hand scribbles in small loops
            let p = Pose { heading: -FRAC_PI_2, ..near(at) };
            let tip = brain::frog_pen_tip((p.x, p.y), p.heading, at.k() * p.scale, i as f32 * 0.07);
            return Frame { poses: vec![Pose { gear: Some(Gear::Marker { tip, color: marker_color(sp) }), ..p }], nest: None };
        }
        Frame { poses: vec![Pose { gear: Some(Gear::Marker { tip, color: marker_color(sp) }), ..near(at) }], nest: None }
    }));
    v.push(tile("toys", "nest", 6, 3.0, move |i, at| {
        // the nest and the animal in it sit in the middle of the tile, whatever the animal's own stand point
        let c = (at.cell.0 + 64.0 * at.s, at.cell.1 + 84.0 * at.s);
        let nest = NestDraw { species: sp, x: c.0, y: c.1, moving: false };
        // asleep as the brain puts it to bed: on the home's resting spot, 6 units below its position, lying the way the home was made for
        Frame { poses: vec![Pose { x: c.0, y: c.1 + 6.0 * at.k() * nest_zoom(sp), zz: true, cap: true, look: None, fx: i as f32 * 0.4, heading: sp.home_heading().unwrap_or(FRAC_PI_2), ..Pose::at_rest(sp) }], nest: Some(nest) }
    }));
    v
}

/// The colony (round 5): the main pet, the kinder one in brighter colours and the grumpier one in darker colours, each as it feels and under its own name.
fn colony_tiles(sp: Species) -> Vec<Tile> {
    [(0u8, "main", Face::Plain, Feel::Content), (1, "kinder", Face::Happy, Feel::Happy), (2, "grumpier", Face::Annoyed, Feel::Annoyed)].into_iter().map(|(slot, id, face, feel)| {
        let mut t = tile("colony", id, 8, 6.0, move |i, at| {
            let fx = i as f32 * 0.3;
            solo(Pose { slot, feel, face, fx, look: Some((0.6, 0.3)), squash: 0.03 * (fx * 2.0).sin(), ..base(sp, at, front(sp)) })
        });
        t.label = Some((colony::name(sp, slot, false), colony::name(sp, slot, true)));
        t
    }).collect()
}

/// Every tile of one animal, in page order (groups: actions, moods, toys, colony).
pub fn tiles(sp: Species) -> Vec<Tile> { actions(sp).into_iter().chain(moods(sp)).chain(toys(sp)).chain(colony_tiles(sp)).collect() }

// ---------------------------------------------------------------- sounds

/// A short key for what asks for a sound (the page labels it `pv_use_<key>`). No wildcard: a new `Sfx` must be named here.
fn use_key(s: Sfx) -> &'static str {
    match s {
        Sfx::Voice => "voice", Sfx::Step => "step", Sfx::Pickup => "pickup", Sfx::Drop => "drop", Sfx::Jump => "jump", Sfx::Land => "land", Sfx::React(_) => "react", Sfx::Bubble(_) => "bubble", Sfx::Scribble => "scribble",
        Sfx::Eat(EatKind::Tongue) => "eat_tongue", Sfx::Eat(EatKind::Bite) => "eat_bite", Sfx::Eat(EatKind::Nibble) => "eat_nibble", Sfx::Eat(EatKind::Swallow) => "eat_swallow",
    }
}

/// Every sound request there is, for `sp` (an animal asks only for its own way of eating).
fn requests(sp: Species) -> Vec<Sfx> {
    let feels = [Feel::Content, Feel::Happy, Feel::Annoyed, Feel::Angry, Feel::Dizzy];
    let mut v = vec![Sfx::Voice, Sfx::Step, Sfx::Eat(sp.eat_kind()), Sfx::Pickup, Sfx::Drop, Sfx::Scribble, Sfx::Jump, Sfx::Land];
    v.extend(feels.iter().map(|&f| Sfx::React(f)));
    v.extend(feels.iter().map(|&f| Sfx::Bubble(f)));
    v
}

/// The recordings `sp` makes: (file name, the sound request that plays it, what asks for it), one row per recording.
pub fn sounds(sp: Species) -> Vec<(&'static str, Sfx, Vec<&'static str>)> {
    let mut out: Vec<(&'static str, Sfx, Vec<&'static str>)> = Vec::new();
    for s in requests(sp) {
        let Some(clip) = clip_for(s, sp) else { continue };
        let name = CLIPS.iter().find(|c| c.0 == clip).map_or("", |c| c.1);
        match out.iter_mut().find(|r| r.0 == name) {
            Some(r) => if !r.2.contains(&use_key(s)) { r.2.push(use_key(s)) },
            None => out.push((name, s, vec![use_key(s)])),
        }
    }
    out
}

pub fn species_of(name: &str) -> Option<Species> { brain::SPECIES.into_iter().find(|s| format!("{s:?}") == name) }

/// Play recording `clip` of `sp` through the real sound player. A fresh player every time: the pet's own rate limits (a call at
/// most every second) must not make a second press silent. The old one is dropped first, because dropping a player cuts the sound.
pub fn play(slot: &std::sync::Mutex<Option<Audio>>, sp: Species, clip: &str, volume: u8) {
    let Some((_, sfx, _)) = sounds(sp).into_iter().find(|r| r.0 == clip) else { return };
    let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
    drop(g.take());
    let mut a = Audio::new();
    // the preview is for listening: never silent because the pet's sound is off or its volume is at nothing
    a.play(sfx, sp, volume.max(25), std::time::Instant::now());
    *g = Some(a);
}

// ---------------------------------------------------------------- the page's messages

/// The page asks for one animal: its list at once (so the sounds are there while the pictures are made), then the atlas.
pub fn open(p: &Proxy, species: &str, dpr: f32) {
    let (p, species, dpr) = (p.clone(), species.to_string(), dpr.clamp(1.0, 2.0));
    std::thread::spawn(move || {
        let Some(sp) = species_of(&species) else { return };
        let tl = tiles(sp);
        let mut groups: Vec<Value> = Vec::new();
        for (row, t) in tl.iter().enumerate() {
            let mut item = json!({"id": t.id, "row": row, "frames": t.n, "fps": t.fps});
            if let Some((en, ar)) = &t.label { item["label"] = json!({"en": en, "ar": ar}); }
            match groups.iter_mut().find(|g| g["id"] == t.group) {
                Some(g) => g["items"].as_array_mut().unwrap().push(item),
                None => groups.push(json!({"id": t.group, "items": [item]})),
            }
        }
        let snd: Vec<Value> = sounds(sp).iter().map(|(clip, _, uses)| json!({"clip": clip, "uses": uses})).collect();
        let cell = (CELL as f32 * dpr).round() as u32;
        push(&p, json!({"type": "petview", "species": species, "css": CELL, "cell": cell, "groups": groups, "sounds": snd}));
        let atlas = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); render(sp, &tl, cell) };
        push(&p, match atlas {
            Ok(png) => json!({"type": "petatlas", "species": species, "url": format!("data:image/png;base64,{}", super::thumbs::base64(&png))}),
            Err(e) => { crate::app::log(&format!("pet preview: {e}")); json!({"type": "petatlas", "species": species, "error": true}) }
        });
    });
}

// ---------------------------------------------------------------- drawing

/// Paint every frame of every tile into one atlas (tile = row, frame = column, `cell` pixels square) and return it as a PNG with
/// transparency. The device and painter live only inside this call.
pub fn render(sp: Species, tl: &[Tile], cell: u32) -> Result<Vec<u8>> {
    use crate::gfx::Gfx;
    unsafe {
        let gfx = Gfx::new()?;
        let (w, h) = (cell * COLS as u32, cell * tl.len() as u32);
        let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let mut tex = None;
        gfx.device.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let tex = tex.ok_or_else(|| Error::from(E_FAIL))?;
        let painter = Painter::new(&gfx)?;
        let s = cell as f32 / CELL as f32;
        let tools = Tools::default();
        for (row, t) in tl.iter().enumerate() {
            for i in 0..t.n {
                let (x0, y0) = ((i as u32 * cell) as f32, (row as u32 * cell) as f32);
                let at = At { o: (x0 + stand(sp).0 * s, y0 + stand(sp).1 * s), cell: (x0, y0), s };
                let f = (t.make)(i, at);
                let sc = Scene { poses: &f.poses, nest: f.nest, colony: &[], tools: &tools, items: &[] };
                painter.draw_scene(&tex, &sc, at.k() * f.nest.map_or(1.0, |n| nest_zoom(n.species)), (w as f32, h as f32), false, Some((x0 as i32, y0 as i32, (x0 as u32 + cell) as i32, (y0 as u32 + cell) as i32)))?;
            }
        }
        drop(painter);
        let sd = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
        let mut st = None;
        gfx.device.CreateTexture2D(&sd, None, Some(&mut st))?;
        let st = st.ok_or_else(|| Error::from(E_FAIL))?;
        gfx.ctx.CopyResource(&st, &tex);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gfx.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        // the painter's target is premultiplied; a PNG is straight alpha (premultiplied colour would show a dark fringe)
        let (stride, row_bytes) = (map.RowPitch as usize, w as usize * 4);
        let src = std::slice::from_raw_parts(map.pData as *const u8, stride * h as usize);
        let mut px = vec![0u8; row_bytes * h as usize];
        for y in 0..h as usize {
            for (d, s) in px[y * row_bytes..(y + 1) * row_bytes].chunks_exact_mut(4).zip(src[y * stride..y * stride + row_bytes].chunks_exact(4)) {
                let a = s[3] as u32;
                if a == 0 { continue }
                for c in 0..3 { d[c] = ((s[c] as u32 * 255 + a / 2) / a).min(255) as u8; }
                d[3] = s[3];
            }
        }
        gfx.ctx.Unmap(&st, 0);
        png(&px, w, h)
    }
}

/// A straight-alpha BGRA picture as PNG bytes, encoded in memory.
unsafe fn png(px: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let stream: IStream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
    let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let (mut frame, mut props) = (None, None);
    enc.CreateNewFrame(&mut frame, &mut props)?;
    let frame = frame.ok_or_else(|| Error::from(E_FAIL))?;
    frame.Initialize(props.as_ref())?;
    frame.SetSize(w, h)?;
    let mut fmt = GUID_WICPixelFormat32bppBGRA;
    frame.SetPixelFormat(&mut fmt)?;
    frame.WritePixels(h, w * 4, px)?;
    frame.Commit()?;
    enc.Commit()?;
    let mut stat = STATSTG::default();
    stream.Stat(&mut stat, STATFLAG_NONAME)?;
    stream.Seek(0, STREAM_SEEK_SET, None)?;
    let mut out = vec![0u8; stat.cbSize as usize];
    let mut got = 0u32;
    stream.Read(out.as_mut_ptr() as *mut _, out.len() as u32, Some(&mut got)).ok()?;
    out.truncate(got as usize);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const SPECIES: [Species; 4] = brain::SPECIES;

    /// Every variant of each enum the pet is drawn or heard by. The `match`es have no wildcard arm: add a variant and this stops compiling
    /// until it is listed here (and so is drawn, or played, by some tile).
    fn all_anims() -> Vec<Anim> {
        let v = vec![Anim::Idle, Anim::Walk, Anim::Crouch, Anim::Launch, Anim::Air, Anim::Land, Anim::Eat(EatKind::Tongue), Anim::Eat(EatKind::Bite), Anim::Eat(EatKind::Nibble),
            Anim::Eat(EatKind::Swallow), Anim::Slide, Anim::Held, Anim::Chirp, Anim::Tug, Anim::Ears];
        for a in &v { match a { Anim::Idle | Anim::Walk | Anim::Crouch | Anim::Launch | Anim::Air | Anim::Land | Anim::Eat(_) | Anim::Slide | Anim::Held | Anim::Chirp | Anim::Tug | Anim::Ears => {} } }
        v
    }
    fn all_faces() -> Vec<Face> {
        let v: Vec<Face> = FACES.iter().map(|f| f.0).collect();
        for f in &v { match f { Face::Plain | Face::Sated | Face::Happy | Face::Annoyed | Face::Angry | Face::Dizzy | Face::Surprised | Face::Resigned | Face::Hungry | Face::Focus => {} } }
        assert_eq!(v.len(), 10);
        v
    }
    fn all_props() -> Vec<PropKind> {
        let v = vec![PropKind::Ball, PropKind::Leaf, PropKind::Snowball];
        for k in &v { match k { PropKind::Ball | PropKind::Leaf | PropKind::Snowball => {} } }
        v
    }
    fn all_sfx() -> Vec<Sfx> {
        let mut v = vec![Sfx::Voice, Sfx::Step, Sfx::Pickup, Sfx::Drop, Sfx::Scribble, Sfx::Jump, Sfx::Land];
        for k in [EatKind::Tongue, EatKind::Bite, EatKind::Nibble, EatKind::Swallow] { v.push(Sfx::Eat(k)); }
        for f in [Feel::Happy, Feel::Content, Feel::Annoyed, Feel::Angry, Feel::Dizzy] { v.push(Sfx::React(f)); v.push(Sfx::Bubble(f)); }
        for s in &v { match s { Sfx::Voice | Sfx::Step | Sfx::Eat(_) | Sfx::Pickup | Sfx::Drop | Sfx::Jump | Sfx::Land | Sfx::React(_) | Sfx::Bubble(_) | Sfx::Scribble => {} } }
        for f in [Feel::Happy, Feel::Content, Feel::Annoyed, Feel::Angry, Feel::Dizzy] { match f { Feel::Happy | Feel::Content | Feel::Annoyed | Feel::Angry | Feel::Dizzy => {} } }
        v
    }

    /// Every frame of every tile of every animal, built at a plain stand point.
    fn frames() -> Vec<(Species, &'static str, String, Frame)> {
        let mut out = Vec::new();
        for sp in SPECIES { let at = At { o: stand(sp), cell: (0.0, 0.0), s: 1.0 }; for t in tiles(sp) { for i in 0..t.n { out.push((sp, t.group, t.id.clone(), (t.make)(i, at))); } } }
        out
    }

    /// The preview shows every animation, every face, every toy and tool that the brain and painter know: each variant is drawn by some tile.
    #[test]
    fn the_gallery_draws_every_anim_face_and_toy() {
        let f = frames();
        let poses: Vec<&Pose> = f.iter().flat_map(|x| x.3.poses.iter()).collect();
        for a in all_anims() { assert!(poses.iter().any(|p| p.anim == a), "no tile draws {a:?}"); }
        for face in all_faces() { assert!(poses.iter().any(|p| p.face == face), "no tile draws the face {face:?}"); }
        for k in all_props() { assert!(poses.iter().any(|p| p.prop.is_some_and(|t| t.kind == k)), "no tile shows the toy {k:?}"); }
        assert!(poses.iter().any(|p| matches!(p.gear, Some(Gear::Net { .. }))) && poses.iter().any(|p| matches!(p.gear, Some(Gear::Marker { .. }))), "net and marker");
        assert!(poses.iter().any(|p| p.lure.is_some()), "the prey on its thread");
        assert!(poses.iter().any(|p| p.zz && p.cap), "asleep");
        for sp in SPECIES { assert!(f.iter().any(|x| x.0 == sp && x.3.nest.is_some()), "{sp:?} nest"); }
        // each animal lists its own animations only: no frog walk, no cricket belly slide
        let ids = |sp: Species| -> Vec<String> { tiles(sp).into_iter().filter(|t| t.group == "actions").map(|t| t.id).collect() };
        assert!(ids(Species::Penguin).contains(&"slide".to_string()) && !ids(Species::Frog).contains(&"slide".to_string()));
        assert!(ids(Species::Cricket).contains(&"chirp".to_string()) && !ids(Species::Frog).contains(&"walk".to_string()));
        for sp in SPECIES { let t = tiles(sp); assert!(t.iter().all(|t| t.n <= COLS) && t.len() < 40, "{sp:?}: {} tiles", t.len()); }
    }

    /// Every recording plays from some animal's list, every sound request has a key, and each list is without duplicates.
    #[test]
    fn the_gallery_lists_every_recording_and_use() {
        let mut seen = Vec::new();
        for sp in SPECIES {
            let list = sounds(sp);
            assert!(!list.is_empty(), "{sp:?} has no sounds");
            let names: Vec<_> = list.iter().map(|r| r.0).collect();
            for (i, n) in names.iter().enumerate() { assert!(!names[..i].contains(n), "{sp:?}: {n} twice"); }
            // the one voice is shared by voice, reactions and bubbles: one button, three uses
            let voice = clip_for(Sfx::Voice, sp).and_then(|c| CLIPS.iter().find(|x| x.0 == c)).unwrap().1;
            let r = list.iter().find(|r| r.0 == voice).unwrap();
            assert!(r.2.contains(&"voice") && r.2.contains(&"react") && r.2.contains(&"bubble"), "{sp:?}: {:?}", r.2);
            seen.extend(names);
        }
        for (_, name, _) in CLIPS { assert!(seen.contains(&name), "{name} is on no animal's list"); }
        for s in all_sfx() { assert!(!use_key(s).is_empty()); }
        // every other animal's way of eating is not offered (the frog's snap is not the cricket's)
        assert!(!sounds(Species::Cricket).iter().any(|r| r.0 == "frog_snap") && sounds(Species::Frog).iter().any(|r| r.0 == "frog_snap"));
        assert!(species_of("Frog") == Some(Species::Frog) && species_of("Dragon").is_none());
    }

    /// Arabic and English ship together: every label the lists above can ask for exists in both languages.
    #[test]
    fn every_gallery_label_has_both_languages() {
        let t: Value = serde_json::from_str(super::super::I18N).unwrap();
        let has = |k: &str| ["en", "ar"].iter().all(|l| t[k][l].as_str().is_some_and(|s| !s.trim().is_empty()));
        for sp in SPECIES {
            for tl in tiles(sp) { let k = format!("pv_{}_{}", tl.group, tl.id); assert!(has(&k), "missing label {k}"); }
            for (clip, _, uses) in sounds(sp) {
                assert!(has(&format!("pv_snd_{clip}")), "missing label pv_snd_{clip}");
                for u in uses { assert!(has(&format!("pv_use_{u}")), "missing label pv_use_{u}"); }
            }
        }
        for g in ["actions", "moods", "toys", "sounds", "colony"] { assert!(has(&format!("pv_group_{g}")), "missing group label {g}"); }
    }

    /// Drawn for real: each tile holds animal pixels (not an empty cell), nothing crosses into the next tile's frame, and the
    /// PNG is transparent and light on memory. Frog only (every animal goes through the same path).
    #[test]
    fn the_atlas_paints_every_tile_and_stays_small() {
        let cell = CELL;
        let tl = tiles(Species::Frog);
        let png = render(Species::Frog, &tl, cell).expect("atlas");
        assert!(png.starts_with(b"\x89PNG"), "not a PNG");
        assert!(png.len() < 2_200_000, "the atlas PNG is {} bytes", png.len());
        // decode it back (straight alpha BGRA) and count painted pixels per frame
        unsafe {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = wic.CreateStream().unwrap();
            stream.InitializeFromMemory(&png).unwrap();
            let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad).unwrap().GetFrame(0).unwrap();
            let conv = wic.CreateFormatConverter().unwrap();
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).unwrap();
            let (w, h) = (cell as usize * COLS, cell as usize * tl.len());
            let mut px = vec![0u8; w * h * 4];
            conv.CopyPixels(std::ptr::null(), (w * 4) as u32, &mut px).unwrap();
            for (row, t) in tl.iter().enumerate() {
                for i in 0..COLS {
                    let n = (0..cell as usize).flat_map(|y| (0..cell as usize).map(move |x| (x, y)))
                        .filter(|&(x, y)| px[((row * cell as usize + y) * w + i * cell as usize + x) * 4 + 3] > 40).count();
                    if i < t.n { assert!(n > 250, "{}/{} frame {i}: only {n} painted pixels", t.group, t.id); } else { assert_eq!(n, 0, "{} frame {i} is past its last frame", t.id); }
                }
            }
        }
    }

    #[test]
    fn a_wrong_clip_or_animal_plays_nothing() {
        let slot = std::sync::Mutex::new(None);
        play(&slot, Species::Frog, "not_a_clip", 50);
        play(&slot, Species::Cricket, "frog_snap", 50);
        assert!(slot.lock().unwrap().is_none());
    }
}
