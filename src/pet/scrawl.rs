//! What the pets scribble (pretend-only: pictures on the overlay, nothing on the desktop is changed): the names of the desktop's items,
//! drawings of themselves and of the other animals with who they like and who they cannot stand, the public NJ tools, and each animal's
//! signature. Pure tables and geometry: the brain asks for a `plan`, the host turns its strokes into overlay pictures.
use super::brain::{Item, Species};
use super::icons::Kind;
use super::tools::{Ink, StrokeSpec};
use std::f32::consts::{PI, TAU};

type Path = Vec<(f32, f32)>;

// ---------------------------------------------------------------- who likes whom

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feeling { Like, Hate }

/// What each animal thinks of each other one, from the personalities in the round 3 brief (frog: playful and sleepy, lizard: curious
/// sunbather, cricket: musical and jumpy, penguin: tidy and social). One row per ordered pair; the reason is in the comment.
pub const OPINIONS: [(Species, Species, Feeling); 12] = {
    use Feeling::*; use Species::*;
    [
        (Frog, Cricket, Hate),    // its chirping keeps a sleepy frog up
        (Frog, Penguin, Like),    // a calm, cool friend to play with
        (Frog, Lizard, Like),     // another one who loves the sun
        (Lizard, Frog, Like),     // curious about the frog's hops
        (Lizard, Cricket, Like),  // curious about the song (and a snack)
        (Lizard, Penguin, Hate),  // a sunbather cannot stand the cold it brings
        (Cricket, Penguin, Like), // a social audience for its music
        (Cricket, Frog, Hate),    // frogs eat crickets
        (Cricket, Lizard, Hate),  // and so do lizards
        (Penguin, Frog, Like),    // social: plays along
        (Penguin, Cricket, Like), // tidy ears love a tune
        (Penguin, Lizard, Hate),  // scurries through the tidy snow
    ]
};

/// What `me` feels about `other` (an animal has no opinion of itself: None).
pub fn opinion(me: Species, other: Species) -> Option<Feeling> { OPINIONS.iter().find(|o| o.0 == me && o.1 == other).map(|o| o.2) }

/// The other animals, in a fixed order.
pub fn others(me: Species) -> Vec<Species> { [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin].into_iter().filter(|&s| s != me).collect() }

// ---------------------------------------------------------------- signatures and phrases

/// The name each animal signs with (its persona), in the language of the interface.
pub fn signature(sp: Species, ar: bool) -> &'static str {
    match (sp, ar) {
        (Species::Frog, false) => "Froggo", (Species::Frog, true) => "ضفدوع",
        (Species::Lizard, false) => "Zizo", (Species::Lizard, true) => "زيزو",
        (Species::Cricket, false) => "Chirpy", (Species::Cricket, true) => "صرّار",
        (Species::Penguin, false) => "Noot", (Species::Penguin, true) => "نوت",
    }
}

/// How an animal writes: (weight 1 light .. 3 bold, slanted, tilt of the line in radians). Its own hand, so the four never look alike.
pub fn hand(sp: Species) -> (u8, bool, f32) {
    match sp { Species::Frog => (3, false, 0.05), Species::Lizard => (2, true, -0.06), Species::Cricket => (1, false, -0.11), Species::Penguin => (3, false, 0.0) }
}

/// The public NJ tools they write about, as (name, English phrase, Arabic phrase). Only tools that are published; never an internal one.
pub const NJ_TOOLS: [(&str, &str, &str); 5] = [
    ("NJ-Wallpaper", "I live in NJ-Wallpaper", "أعيش في NJ-Wallpaper"),
    ("NJ-Sort", "NJ-Sort tidies files", "NJ-Sort يرتّب الملفات"),
    ("NJ-Kit", "NJ-Kit has the tools", "NJ-Kit فيه الأدوات"),
    ("QA-Wrap", "QA-Wrap hunts bugs", "QA-Wrap يصطاد الأخطاء"),
    ("Business-Wrap", "Business-Wrap writes the specs", "Business-Wrap يكتب المتطلبات"),
];

/// Does the text read right to left (it has Arabic letters)?
pub fn is_rtl(s: &str) -> bool { s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{0750}'..='\u{077F}').contains(&c)) }

/// The size a line of `text` takes at font size `size` (px): a safe over-estimate by letter widths (capitals and digits are wide, small letters
/// and spaces narrow; the painter measures the real width for the reveal, this one decides where it goes and which area is repainted).
pub fn text_extent(text: &str, size: f32) -> (f32, f32) {
    let w: f32 = text.chars().map(|c| match c {
        ' ' | 'i' | 'l' | 'j' | 't' | 'f' | 'r' | '.' | ',' | '\'' | ':' | '!' | '|' | '-' => 0.42,
        'A'..='Z' | '0'..='9' | 'm' | 'w' => 0.74,
        '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' => 0.56,
        _ => 0.6,
    }).sum();
    (w * size + size * 0.4, size * 1.5)
}

/// The words an item's name is written as: no extension, at most 18 characters; None for the bin and This PC (they have no file name).
pub fn name_words(it: &Item) -> Option<String> {
    let stem = match &it.kind {
        Kind::Bin | Kind::ThisPc => return None,
        Kind::File(e) if !e.is_empty() => it.name.strip_suffix(&format!(".{e}")).unwrap_or(&it.name),
        _ => &it.name,
    };
    let s = stem.trim();
    if s.is_empty() { return None; }
    let n = s.chars().count();
    Some(if n > 18 { format!("{}…", s.chars().take(17).collect::<String>()) } else { s.to_string() })
}

// ---------------------------------------------------------------- the drawings (unit shapes, fitted in a box of side 1 around (0, 0))

fn arc(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Path { (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f32 / n as f32; (cx + a.cos() * rx, cy + a.sin() * ry) }).collect() }
fn ring(cx: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Path { arc(cx, cy, rx, ry, 0.0, TAU, n) }
fn scale(paths: Vec<Path>, z: f32) -> Vec<Path> { paths.into_iter().map(|p| p.into_iter().map(|(x, y)| (x * z, y * z)).collect()).collect() }

/// An animal as a child draws it, `z` px across.
pub fn portrait_paths(sp: Species, z: f32) -> Vec<Path> {
    let p = match sp {
        // front view: a wide head with two round eyes on top and a smile
        Species::Frog => vec![ring(0.0, 0.1, 0.5, 0.34, 28), ring(-0.24, -0.28, 0.1, 0.1, 10), ring(0.24, -0.28, 0.1, 0.1, 10), arc(0.0, 0.1, 0.28, 0.14, 0.15 * PI, 0.85 * PI, 10)],
        // side view: head, a long wavy body that thins into the tail, four legs
        Species::Lizard => {
            let top = |x: f32| 0.1 * (x * 9.0).sin();
            let line = |w: &dyn Fn(f32) -> f32| (0..=14).map(|i| { let x = 0.26 - 0.78 * i as f32 / 14.0; (x, top(x) + w(x)) }).collect::<Path>();
            vec![ring(0.38, -0.02, 0.13, 0.1, 12), line(&|_| 0.0), line(&|x| 0.2 * ((x + 0.52) / 0.78).clamp(0.05, 1.0)),
                vec![(0.14, 0.12), (0.2, 0.3)], vec![(-0.12, 0.1), (-0.06, 0.28)], vec![(0.12, -0.02), (0.22, -0.14)], vec![(-0.14, -0.08), (-0.2, -0.2)], ring(0.41, -0.04, 0.02, 0.02, 6)]
        }
        // side view: a body, a head, two long feelers and three legs
        Species::Cricket => vec![ring(-0.05, 0.05, 0.32, 0.17, 24), ring(0.34, 0.0, 0.1, 0.1, 12), vec![(0.4, -0.08), (0.46, -0.25), (0.5, -0.4)], vec![(0.38, -0.08), (0.3, -0.25), (0.15, -0.38)],
            vec![(-0.2, 0.18), (-0.38, 0.0), (-0.5, 0.3)], vec![(0.0, 0.2), (0.05, 0.42)], vec![(0.18, 0.18), (0.26, 0.4)]],
        // front view: an upright egg, a pale belly, eyes, a beak, flippers and feet
        Species::Penguin => vec![ring(0.0, 0.05, 0.28, 0.44, 28), ring(0.0, 0.12, 0.17, 0.3, 20), ring(-0.09, -0.22, 0.03, 0.03, 8), ring(0.09, -0.22, 0.03, 0.03, 8),
            vec![(-0.05, -0.15), (0.05, -0.15), (0.0, -0.08), (-0.05, -0.15)], vec![(-0.28, -0.05), (-0.42, 0.15)], vec![(0.28, -0.05), (0.42, 0.15)], vec![(-0.12, 0.48), (-0.2, 0.5)], vec![(0.12, 0.48), (0.2, 0.5)]],
    };
    scale(p, z)
}

/// The mark each animal signs with, `z` px across: a lily pad, a sun, a note, a snowflake.
pub fn mark_paths(sp: Species, z: f32) -> Vec<Path> {
    let p = match sp {
        Species::Frog => vec![arc(0.0, 0.0, 0.5, 0.5, 0.52, TAU - 0.52, 18), vec![(0.0, 0.0), (0.5 * 0.52f32.cos(), 0.5 * 0.52f32.sin())]],
        Species::Lizard => { let mut v = vec![ring(0.0, 0.0, 0.22, 0.22, 14)]; for i in 0..8 { let a = i as f32 * TAU / 8.0; v.push(vec![(a.cos() * 0.34, a.sin() * 0.34), (a.cos() * 0.5, a.sin() * 0.5)]); } v }
        Species::Cricket => vec![vec![(0.15, 0.35), (0.15, -0.45)], vec![(0.15, -0.45), (0.35, -0.3), (0.3, -0.1)], ring(0.0, 0.38, 0.17, 0.12, 10)],
        Species::Penguin => (0..3).map(|i| { let a = i as f32 * PI / 3.0; vec![(a.cos() * 0.5, a.sin() * 0.5), (-a.cos() * 0.5, -a.sin() * 0.5)] }).collect(),
    };
    scale(p, z)
}

/// A big X across a box of side `z` (crossed out).
pub fn cross_paths(z: f32) -> Vec<Path> { scale(vec![vec![(-0.5, -0.5), (-0.17, -0.18), (0.17, 0.2), (0.5, 0.5)], vec![(0.5, -0.5), (0.17, -0.17), (-0.18, 0.18), (-0.5, 0.5)]], z) }

/// The angry mark: four arcs round a point.
pub fn anger_paths(z: f32) -> Vec<Path> { scale((0..4).map(|i| { let a = PI / 4.0 + i as f32 * PI / 2.0; arc(0.0, 0.0, 0.4, 0.4, a - 0.6, a + 0.6, 6) }).collect(), z) }

// ---------------------------------------------------------------- the plan of one scribble

/// One scribble as a group of strokes in the group's own coordinates (top-left at 0, 0), the group's size and when it is done.
#[derive(Debug, Clone, PartialEq)]
pub struct Group { pub specs: Vec<StrokeSpec>, pub w: f32, pub h: f32, pub total: f32 }

/// What the pet decided to write or draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Topic { Plain, Name(String), Opinion(Species), Tool(usize), Myself,
    /// Round 5: about another pet of the colony (its own slot, the other's): the same animal twice, with a heart or a cross.
    Pal(u8, u8) }

/// Choose the topic from a die roll (0..100): the file's name when there is one, else its own pictures.
pub fn topic(sp: Species, name: Option<String>, roll: u32) -> Topic {
    let r = roll % 100;
    match r {
        0..=19 => Topic::Plain,
        20..=44 if name.is_some() => Topic::Name(name.unwrap_or_default()),
        20..=54 => { let o = others(sp); Topic::Opinion(o[(roll / 100) as usize % o.len()]) }
        55..=69 => Topic::Tool((roll / 100) as usize % NJ_TOOLS.len()),
        70..=84 => Topic::Myself,
        _ => if name.is_some() { Topic::Name(name.unwrap_or_default()) } else { Topic::Plain },
    }
}

fn words(text: &str, size: f32, color: u32, seed: u32, delay: f32, at: (f32, f32), kind: Ink) -> StrokeSpec {
    let n = text.chars().count() as f32;
    StrokeSpec { kind, anchor: None, at, size, color, seed, dur: (0.35 + n * 0.13).clamp(0.9, 3.0), text: text.to_string(), delay }
}

/// The group for `topic`: `k` pixels per unit, `ink` the pet's marker colour, `ar` the interface language (the signature's), `seed` varies the doodles.
/// The pen paths of a plain scribble, a heart and so on are the ones `tools` draws.
pub fn group(sp: Species, topic: &Topic, k: f32, ink: u32, ar: bool, seed: u32) -> Group { group_as(sp, topic, k, ink, ar, seed, signature(sp, ar)) }

/// `group` signed with `sig` (a colony pet signs with its own name, see `colony::name`).
pub fn group_as(sp: Species, topic: &Topic, k: f32, ink: u32, ar: bool, seed: u32, sig: &str) -> Group {
    let z = 38.0 * k;
    let fs = 22.0 * k; // font size of the words
    let mut specs: Vec<StrokeSpec> = vec![];
    let (mut gw, mut gh, mut t) = (0.0f32, 0.0f32, 0.0f32);
    let add = |specs: &mut Vec<StrokeSpec>, s: StrokeSpec, w: f32, h: f32, gw: &mut f32, gh: &mut f32, t: &mut f32| {
        *t = (*t).max(s.delay + s.dur); *gw = gw.max(w); *gh = gh.max(h); specs.push(s);
    };
    let plain = |kind: Ink, at: (f32, f32), size: f32, color: u32, delay: f32, dur: f32| StrokeSpec { kind, anchor: None, at, size, color, seed, dur, text: String::new(), delay };
    match topic {
        Topic::Plain => {
            let kind = [Ink::Doodle, Ink::Heart, Ink::Foot, Ink::Squiggle][(seed % 4) as usize];
            let color = if kind == Ink::Heart { 0xE8506E } else { ink };
            // each kind's own extent: (width, height) of its drawing
            let (w, h, at) = match kind { Ink::Heart => (2.0 * z, 1.9 * z, (z, 0.8 * z)), Ink::Squiggle => (3.0 * z, 0.4 * z, (0.0, 0.2 * z)), Ink::Foot => (4.4 * z, 0.4 * z, (0.0, 0.2 * z)), _ => (1.3 * z, 1.1 * z, (0.65 * z, 0.55 * z)) };
            add(&mut specs, plain(kind, at, z, color, 0.0, 2.6), w, h, &mut gw, &mut gh, &mut t);
        }
        Topic::Name(n) => { let (w, h) = text_extent(n, fs); let rtl = is_rtl(n); add(&mut specs, words(n, fs, ink, seed, 0.0, (if rtl { w } else { 0.0 }, 0.0), Ink::Words), w, h, &mut gw, &mut gh, &mut t); }
        Topic::Tool(i) => {
            let (_, en, a) = NJ_TOOLS[*i % NJ_TOOLS.len()];
            let s = if ar { a } else { en };
            let (w, h) = text_extent(s, fs); let rtl = is_rtl(s);
            add(&mut specs, words(s, fs, ink, seed, 0.0, (if rtl { w } else { 0.0 }, 0.0), Ink::Words), w, h, &mut gw, &mut gh, &mut t);
        }
        Topic::Myself => {
            add(&mut specs, plain(Ink::Portrait(sp), (0.55 * z * 1.3, 0.55 * z * 1.3), z * 1.3, ink, 0.0, 2.2), 1.4 * z * 1.3, 1.1 * z * 1.3, &mut gw, &mut gh, &mut t);
        }
        Topic::Opinion(_) | Topic::Pal(..) => {
            let (other, love) = match topic { Topic::Pal(a, b) => (&sp, super::colony::opinion(*a, *b) == Feeling::Like), Topic::Opinion(o) => (o, opinion(sp, *o) == Some(Feeling::Like)), _ => unreachable!() };
            let (zz, gap) = (z * 1.25, 1.5 * z * 1.25);
            let (me, you) = ((0.6 * zz, 0.8 * zz), (0.6 * zz + gap, 0.8 * zz));
            add(&mut specs, plain(Ink::Portrait(sp), me, zz, ink, 0.0, 2.0), 0.0, 0.0, &mut gw, &mut gh, &mut t);
            add(&mut specs, plain(Ink::Portrait(*other), you, zz, ink, 2.0, 2.0), you.0 + 0.9 * zz, 1.5 * zz, &mut gw, &mut gh, &mut t);
            if love {
                add(&mut specs, plain(Ink::Heart, (0.6 * zz + gap / 2.0, 0.25 * zz), zz * 0.3, 0xE8506E, 4.0, 0.9), 0.0, 0.0, &mut gw, &mut gh, &mut t);
            } else {
                add(&mut specs, plain(Ink::Cross, you, zz * 1.15, 0xD93636, 4.0, 0.8), 0.0, 0.0, &mut gw, &mut gh, &mut t);
                add(&mut specs, plain(Ink::Anger, (you.0 + 0.5 * zz, you.1 - 0.55 * zz), zz * 0.5, 0xD93636, 4.8, 0.6), 0.0, 0.0, &mut gw, &mut gh, &mut t);
            }
        }
    }
    // every scribble is signed: the animal's name in its own hand, then its mark
    let (sw, sh) = text_extent(sig, fs * 0.8);
    let (sw, sh) = (sw + z * 0.9, sh);
    let rtl = is_rtl(sig);
    let sy = gh + 6.0 * k;
    let at = if rtl { (sw, sy) } else { (gw.max(sw) - sw, sy) };
    let mut s = words(sig, fs * 0.8, ink, seed ^ 0x5151, t + 0.25, at, Ink::Sign(sp));
    s.dur = 1.2;
    t = s.delay + s.dur;
    specs.push(s);
    Group { specs, w: gw.max(sw), h: sy + sh, total: t }
}

/// Where a group goes: beside an icon (on the side with room, anchored to the icon by its name, so it follows the icon), or at `free` on
/// the screen (kept inside it).
pub fn place(g: &Group, item: Option<&Item>, free: (f32, f32), screen: (f32, f32), k: f32) -> Vec<StrokeSpec> {
    let m = 8.0 * k;
    match item {
        Some(it) => {
            let right = it.r + m + g.w < screen.0 - m;
            let base = if right { (it.r - it.l + m, (it.b - it.t) * 0.2) } else { (-(g.w + m), (it.b - it.t) * 0.2) };
            // the icon's top-left is the anchor; a group that would leave the bottom of the screen is lifted
            let lift = (it.t + base.1 + g.h - (screen.1 - m)).max(0.0);
            g.specs.iter().map(|s| StrokeSpec { anchor: Some(it.name.clone()), at: (s.at.0 + base.0, s.at.1 + base.1 - lift), ..s.clone() }).collect()
        }
        None => {
            let x = free.0.clamp(m, (screen.0 - g.w - m).max(m));
            let y = free.1.clamp(m, (screen.1 - g.h - m).max(m));
            g.specs.iter().map(|s| StrokeSpec { anchor: None, at: (s.at.0 + x, s.at.1 + y), ..s.clone() }).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::SPECIES;

    fn item(name: &str, kind: Kind, l: f32, t: f32) -> Item { Item { name: name.into(), kind, l, t, r: l + 95.0, b: t + 120.0 } }

    /// The like/hate table: one row per ordered pair, nobody rates itself, every animal likes someone and cannot stand someone, and the
    /// pairs the personalities call for hold (the frog's sleep against the cricket's song, the sunbather against the cold, the social penguin).
    #[test]
    fn the_like_and_hate_table_is_complete_and_has_personality() {
        assert_eq!(OPINIONS.len(), 12);
        for me in SPECIES {
            assert_eq!(opinion(me, me), None);
            let rows: Vec<_> = OPINIONS.iter().filter(|o| o.0 == me).collect();
            assert_eq!(rows.len(), 3, "{me:?} has an opinion of each of the others, once");
            assert!(rows.iter().any(|o| o.2 == Feeling::Like) && rows.iter().any(|o| o.2 == Feeling::Hate), "{me:?} has a friend and an enemy");
            let mut seen: Vec<Species> = others(me);
            for o in rows { seen.retain(|s| *s != o.1); }
            assert!(seen.is_empty(), "{me:?} left out {seen:?}");
        }
        assert_eq!(opinion(Species::Frog, Species::Cricket), Some(Feeling::Hate));
        assert_eq!(opinion(Species::Lizard, Species::Penguin), Some(Feeling::Hate));
        assert_eq!(opinion(Species::Cricket, Species::Frog), Some(Feeling::Hate));
        assert_eq!(opinion(Species::Penguin, Species::Frog), Some(Feeling::Like));
        assert_eq!(opinion(Species::Cricket, Species::Penguin), Some(Feeling::Like));
    }

    /// Each animal signs in its own name and hand, in both languages, and the NJ phrases name only public tools.
    #[test]
    fn signatures_are_personal_and_the_tools_are_public() {
        let names: Vec<_> = SPECIES.iter().map(|&s| signature(s, false)).collect();
        let ar: Vec<_> = SPECIES.iter().map(|&s| signature(s, true)).collect();
        for i in 0..4 { for j in i + 1..4 { assert_ne!(names[i], names[j]); assert_ne!(ar[i], ar[j]); } }
        assert!(ar.iter().all(|s| is_rtl(s)) && names.iter().all(|s| !is_rtl(s)));
        let hands: Vec<_> = SPECIES.iter().map(|&s| hand(s)).collect();
        for i in 0..4 { for j in i + 1..4 { assert_ne!(hands[i], hands[j], "the animals do not write alike"); } }
        let public = ["NJ-Wallpaper", "NJ-Sort", "NJ-Kit", "QA-Wrap", "Business-Wrap"];
        for (name, en, a) in NJ_TOOLS {
            assert!(public.contains(&name) && en.contains(name) && a.contains(name), "{name}");
            // no internal tool is ever named: no nj-qa, nj-jira or nj-rank
            for text in [en, a] {
                let low = text.to_lowercase();
                for private in ["nj-qa", "nj-jira", "nj-rank", "nj-method", "nj-roles"] { assert!(!low.contains(private), "{text} names {private}"); }
            }
        }
    }

    #[test]
    fn names_come_from_the_items_without_the_extension_and_never_for_the_bin() {
        assert_eq!(name_words(&item("Report 2026.pdf", Kind::File("pdf".into()), 0.0, 0.0)).as_deref(), Some("Report 2026"));
        assert_eq!(name_words(&item("Holiday", Kind::Folder, 0.0, 0.0)).as_deref(), Some("Holiday"));
        assert_eq!(name_words(&item("تقرير الشهر.docx", Kind::File("docx".into()), 0.0, 0.0)).as_deref(), Some("تقرير الشهر"));
        assert_eq!(name_words(&item("A very long file name indeed.txt", Kind::File("txt".into()), 0.0, 0.0)).as_deref(), Some("A very long file …"));
        assert_eq!(name_words(&item("Recycle Bin", Kind::Bin, 0.0, 0.0)), None);
        assert_eq!(name_words(&item("This PC", Kind::ThisPc, 0.0, 0.0)), None);
        assert_eq!(name_words(&item(".pdf", Kind::File("pdf".into()), 0.0, 0.0)), None);
        assert!(is_rtl("تقرير") && !is_rtl("Report") && is_rtl("NJ-Sort يرتّب"));
    }

    /// Every topic comes up; a file's name only when there is one; every group is signed last, after the picture is done, and stays inside
    /// its own size; the drawings are finite and fit their box.
    #[test]
    fn every_topic_is_signed_after_the_picture_and_fits_its_group() {
        let mut seen = std::collections::BTreeSet::new();
        for r in 0..400u32 {
            let t = topic(Species::Frog, Some("Holiday".into()), r * 7);
            seen.insert(match t { Topic::Plain => 0, Topic::Name(_) => 1, Topic::Opinion(_) => 2, Topic::Tool(_) => 3, Topic::Myself => 4, Topic::Pal(..) => 5 }); // (`topic` never picks Pal: the brain does, for a pet with mates)
            assert!(!matches!(topic(Species::Frog, None, r), Topic::Name(_)), "no file, no name");
        }
        assert_eq!(seen.len(), 5, "all five kinds of scribble happen");
        for sp in SPECIES { for ar in [false, true] {
            for t in [Topic::Plain, Topic::Name("Holiday".into()), Topic::Name("تقرير".into()), Topic::Tool(3), Topic::Myself, Topic::Opinion(others(sp)[0]), Topic::Opinion(others(sp)[2]), Topic::Pal(0, 1), Topic::Pal(2, 1)] {
                let g = group(sp, &t, 1.25, 0x3FA34D, ar, 7);
                let sign = g.specs.last().unwrap();
                assert!(matches!(sign.kind, Ink::Sign(s) if s == sp) && sign.text == signature(sp, ar), "{sp:?} {t:?} not signed");
                assert!(g.specs[..g.specs.len() - 1].iter().all(|s| s.delay + s.dur <= sign.delay + 1e-3), "the signature comes last");
                assert!((g.total - (sign.delay + sign.dur)).abs() < 1e-3 && g.total < 9.0);
                for s in &g.specs {
                    let (sw, sh) = if matches!(s.kind, Ink::Words | Ink::Sign(_)) { text_extent(&s.text, s.size) } else { (0.0, 0.0) };
                    let (l, r) = if is_rtl(&s.text) { (s.at.0 - sw, s.at.0) } else { (s.at.0, s.at.0 + sw) };
                    assert!(l >= -1.0 && r <= g.w + 1.0 && s.at.1 + sh <= g.h + 1.0, "{sp:?} {t:?}: {:?} sticks out of {}x{}", s.kind, g.w, g.h);
                }
            }
        } }
        for sp in SPECIES {
            for (name, paths) in [("portrait", portrait_paths(sp, 100.0)), ("mark", mark_paths(sp, 30.0))] {
                assert!(paths.len() >= if name == "mark" { 2 } else { 3 } && paths.iter().all(|p| p.len() >= 2 && p.iter().all(|q| q.0.is_finite() && q.1.is_finite())), "{sp:?} {name}");
                let lim = if name == "mark" { 15.1 } else { 60.0 };
                assert!(paths.iter().flatten().all(|q| q.0.abs() <= lim && q.1.abs() <= lim), "{sp:?} {name} leaves its box");
            }
        }
        assert!(cross_paths(50.0).len() == 2 && anger_paths(50.0).len() == 4);
    }

    /// The like/hate scene draws the right thing: a heart between two animals for a like, a cross over the other and an angry mark for a hate.
    #[test]
    fn a_like_draws_a_heart_and_a_hate_crosses_the_other_out() {
        let kinds = |sp, other| group(sp, &Topic::Opinion(other), 1.25, 1, false, 3).specs.iter().map(|s| s.kind).collect::<Vec<_>>();
        let like = kinds(Species::Penguin, Species::Frog);
        assert_eq!(like[..3], [Ink::Portrait(Species::Penguin), Ink::Portrait(Species::Frog), Ink::Heart]);
        assert!(!like.contains(&Ink::Cross));
        let hate = kinds(Species::Frog, Species::Cricket);
        assert_eq!(hate[..4], [Ink::Portrait(Species::Frog), Ink::Portrait(Species::Cricket), Ink::Cross, Ink::Anger]);
        assert!(!hate.contains(&Ink::Heart));
    }

    /// A group is placed beside an icon on the side with room (anchored to it by name) or on the screen, and never off the screen.
    #[test]
    fn a_group_is_placed_with_room_and_follows_its_icon() {
        let g = group(Species::Lizard, &Topic::Name("Holiday".into()), 1.25, 1, false, 5);
        let screen = (1920.0, 1200.0);
        let left = item("Holiday", Kind::Folder, 20.0, 40.0);
        let on_right = place(&g, Some(&left), (0.0, 0.0), screen, 1.25);
        assert!(on_right.iter().all(|s| s.anchor.as_deref() == Some("Holiday") && s.at.0 >= left.r - left.l), "to the right of an icon on the left");
        let right = item("Holiday", Kind::Folder, 1800.0, 40.0);
        let on_left = place(&g, Some(&right), (0.0, 0.0), screen, 1.25);
        assert!(on_left.iter().all(|s| s.at.0 + right.l >= 0.0 && s.at.0 < 0.0), "an icon at the right edge gets it on its left");
        let low = item("Holiday", Kind::Folder, 20.0, 1150.0);
        assert!(place(&g, Some(&low), (0.0, 0.0), screen, 1.25).iter().all(|s| s.at.1 + low.t <= screen.1), "lifted off the bottom edge");
        let free = place(&g, None, (1900.0, 1195.0), screen, 1.25);
        assert!(free.iter().all(|s| s.anchor.is_none() && s.at.0 <= screen.0 && s.at.1 <= screen.1), "kept on the screen");
        assert!(free.iter().filter(|s| s.kind.is_text()).all(|s| s.at.0 + text_extent(&s.text, s.size).0 <= screen.0 + 1.0), "and every line of words fits across");
    }
}
