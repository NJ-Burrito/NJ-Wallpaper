//! What each animal does with each kind of desktop item, by its personality (pretend-only: it only walks, hops and talks).
//! Pure tables: the brain asks for a `Script` and the line for the bubble. The icon is only ever read.
use super::brain::Species;
use super::icons::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class { Folder, Image, Video, Audio, Doc, Archive, Program, Shortcut, Other }

/// The file kinds a verb exists for (the bin and This PC keep their own behaviour).
#[cfg(test)]
pub const CLASSES: [Class; 8] = [Class::Folder, Class::Image, Class::Video, Class::Audio, Class::Doc, Class::Archive, Class::Program, Class::Shortcut];

pub fn class_of(k: &Kind) -> Class {
    match k {
        Kind::Folder => Class::Folder,
        Kind::Bin | Kind::ThisPc => Class::Other,
        Kind::File(e) => match e.as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "tif" | "tiff" => Class::Image,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" => Class::Video,
            "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" => Class::Audio,
            "pdf" | "doc" | "docx" | "txt" | "md" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "odt" | "rtf" | "html" | "htm" => Class::Doc,
            "zip" | "7z" | "rar" | "cab" | "tar" | "gz" | "iso" => Class::Archive,
            "exe" | "msi" | "bat" | "cmd" | "ps1" | "jar" => Class::Program,
            "lnk" | "url" => Class::Shortcut,
            _ => Class::Other,
        },
    }
}

/// Where the animal stands for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// On the icon itself.
    Top,
    /// Next to it.
    Beside,
    /// Tucked behind it: the half of the animal inside the icon's rect is hidden.
    Behind,
    /// Its head over the icon's top edge, the rest of it hidden in the icon.
    Peek,
    /// Across it, left to right.
    Across,
    /// At arm's length beside it, both hands on it.
    Grab,
}

/// One verb: where it stands, how long it takes and what the body does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Script {
    pub stand: Stand,
    pub dur: f32,
    /// Bounce height in logical units (0 = calm).
    pub hop: f32,
    /// Chirps or croaks along.
    pub voice: bool,
    /// Belly slide (the penguin across a video).
    pub slide: bool,
    /// Dozes (eyes closed, "z z").
    pub doze: bool,
    /// Leaves a tidy tag on the icon (a costume on the overlay, cleared with everything else).
    pub tag: bool,
    /// Pulls at the icon, slips and lands on its bottom. The icon stays where it is.
    pub tug: bool,
}

const fn s(stand: Stand, dur: f32, hop: f32) -> Script { Script { stand, dur, hop, voice: false, slide: false, doze: false, tag: false, tug: false } }

pub fn script(sp: Species, c: Class) -> Option<Script> {
    use Class::*; use Species::*; use Stand::*;
    Some(match (sp, c) {
        // frog: playful and sleepy
        (Frog, Folder) => Script { tug: true, ..s(Grab, 5.2, 0.0) },
        (Frog, Image) => s(Top, 5.0, 0.0),
        (Frog, Video) => s(Beside, 4.0, 0.0),
        (Frog, Audio) => Script { voice: true, ..s(Beside, 4.5, 6.0) },
        (Frog, Doc) => Script { doze: true, ..s(Top, 6.0, 0.0) },
        (Frog, Archive) => s(Top, 4.0, 9.0),
        (Frog, Program) => s(Top, 4.0, 22.0),
        (Frog, Shortcut) => s(Top, 3.5, 14.0),
        // lizard: curious, a sunbather
        (Lizard, Folder) => s(Beside, 4.0, 0.0),
        (Lizard, Image) => Script { doze: true, ..s(Top, 6.0, 0.0) },
        (Lizard, Video) => s(Top, 5.0, 0.0),
        (Lizard, Audio) => s(Beside, 4.0, 0.0),
        (Lizard, Doc) => s(Beside, 3.5, 5.0),
        (Lizard, Archive) => s(Behind, 5.0, 0.0),
        (Lizard, Program) => s(Top, 4.0, 0.0),
        (Lizard, Shortcut) => s(Behind, 4.0, 0.0),
        // cricket: musical and jumpy
        (Cricket, Folder) => s(Top, 3.5, 20.0),
        (Cricket, Image) => s(Top, 4.0, 0.0),
        (Cricket, Video) => Script { voice: true, ..s(Beside, 3.5, 0.0) },
        (Cricket, Audio) => Script { voice: true, ..s(Beside, 5.0, 8.0) },
        (Cricket, Doc) => s(Top, 4.0, 10.0),
        (Cricket, Archive) => s(Top, 3.5, 12.0),
        (Cricket, Program) => s(Top, 3.5, 26.0),
        (Cricket, Shortcut) => s(Top, 3.0, 24.0),
        // penguin: tidy and sociable
        (Penguin, Folder) => s(Peek, 4.5, 0.0),
        (Penguin, Image) => s(Beside, 4.0, 0.0),
        (Penguin, Video) => Script { slide: true, ..s(Across, 2.6, 0.0) },
        (Penguin, Audio) => s(Beside, 4.5, 7.0),
        (Penguin, Doc) => Script { tag: true, ..s(Beside, 3.5, 0.0) },
        (Penguin, Archive) => Script { tag: true, ..s(Beside, 3.5, 5.0) },
        (Penguin, Program) => s(Beside, 3.5, 0.0),
        (Penguin, Shortcut) => Script { tag: true, ..s(Beside, 3.0, 0.0) },
        (_, Other) => return None,
    })
}

/// The file's name without its extension (a folder keeps its whole name).
pub fn stem(name: &str, kind: &Kind) -> String {
    match kind { Kind::File(e) if !e.is_empty() => name.strip_suffix(&format!(".{e}")).unwrap_or(name).to_string(), _ => name.to_string() }
}

/// What the frog says on its bottom, the icon still in its place.
pub fn gave_up(ar: bool) -> String { (if ar { "حسنًا… مكانه هنا أفضل" } else { "Fine. It looks better there." }).into() }

/// The bubble: it names the file ("Come here, Holiday… mine!").
pub fn line(sp: Species, c: Class, name: &str, ar: bool) -> String {
    use Class::*; use Species::*;
    let (en, a) = match (sp, c) {
        (Frog, Folder) => ("Come here, {n}… mine!", "تعالَ يا «{n}»… أنت لي!"),
        (Frog, Image) => ("{n}: a lily pad just for me", "«{n}»: ورقة نيلوفر لي وحدي"),
        (Frog, Video) => ("{n}… a pond cinema?", "«{n}»… سينما البركة؟"),
        (Frog, Audio) => ("Croak along with {n}!", "أنقّ مع «{n}»!"),
        (Frog, Doc) => ("{n}: a cosy page for a nap", "«{n}»: صفحة دافئة لقيلولة"),
        (Frog, Archive) => ("{n} is a lumpy stone", "«{n}» حجر متكتّل"),
        (Frog, Program) => ("Boing! {n} is a trampoline", "بوينغ! «{n}» نطّاطة"),
        (Frog, Shortcut) => ("{n}: a stepping stone!", "«{n}»: حجر عبور!"),
        (Lizard, Folder) => ("Sniff… what is in {n}?", "شمشم… ماذا في «{n}»؟"),
        (Lizard, Image) => ("Warm and bright, {n}", "دافئة ومشرقة، «{n}»"),
        (Lizard, Video) => ("{n}: a sunny screen", "«{n}»: شاشة مشمسة"),
        (Lizard, Audio) => ("{n} hums softly", "«{n}» يدندن بهدوء"),
        (Lizard, Doc) => ("Sniff sniff… {n}", "شمشم… «{n}»"),
        (Lizard, Archive) => ("Hiding behind {n}", "أختبئ خلف «{n}»"),
        (Lizard, Program) => ("{n}: warm like a rock", "«{n}»: دافئ كالصخرة"),
        (Lizard, Shortcut) => ("A tiny hide-out: {n}", "مخبأ صغير: «{n}»"),
        (Cricket, Folder) => ("Hop! The {n} folder", "هوب! مجلد «{n}»"),
        (Cricket, Image) => ("{n}: a bright leaf", "«{n}»: ورقة لامعة"),
        (Cricket, Video) => ("Chirp! {n} is loud", "صرّ! «{n}» صاخب"),
        (Cricket, Audio) => ("Chirp along with {n}!", "أصرّ مع «{n}»!"),
        (Cricket, Doc) => ("{n}: crunchy leaves", "«{n}»: أوراق مقرمشة"),
        (Cricket, Archive) => ("{n}: a pile of seeds", "«{n}»: كومة بذور"),
        (Cricket, Program) => ("Jump! {n}", "اقفز! «{n}»"),
        (Cricket, Shortcut) => ("{n}: next stone!", "«{n}»: الحجر التالي!"),
        (Penguin, Folder) => ("Peeking into {n}", "أتطلّع داخل «{n}»"),
        (Penguin, Image) => ("{n}: nicely framed", "«{n}»: إطار جميل"),
        (Penguin, Video) => ("Wheee! Sliding over {n}", "ييي! أنزلق فوق «{n}»"),
        (Penguin, Audio) => ("{n}: waddle to the beat", "«{n}»: أتمايل مع الإيقاع"),
        (Penguin, Doc) => ("Tidying up {n}", "أرتّب «{n}»"),
        (Penguin, Archive) => ("Stacking {n} neatly", "أكدّس «{n}» بترتيب"),
        (Penguin, Program) => ("{n} looks important", "«{n}» يبدو مهمًّا"),
        (Penguin, Shortcut) => ("{n}: a neat link", "«{n}»: رابط مرتّب"),
        (_, Other) => ("{n}", "«{n}»"),
    };
    (if ar { a } else { en }).replace("{n}", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::brain::SPECIES;

    #[test]
    fn kinds_become_classes() {
        let f = |e: &str| class_of(&Kind::File(e.into()));
        assert_eq!((f("png"), f("mp4"), f("mp3"), f("pdf"), f("zip"), f("exe"), f("lnk"), f("xyz")),
            (Class::Image, Class::Video, Class::Audio, Class::Doc, Class::Archive, Class::Program, Class::Shortcut, Class::Other));
        assert_eq!((class_of(&Kind::Folder), class_of(&Kind::Bin), class_of(&Kind::ThisPc)), (Class::Folder, Class::Other, Class::Other));
    }

    /// Every animal has a verb for every kind and a line in both languages that names the file; the personalities from the brief hold.
    #[test]
    fn every_animal_has_a_verb_for_every_kind() {
        for sp in SPECIES { for c in CLASSES {
            let sc = script(sp, c).unwrap_or_else(|| panic!("{sp:?} has no verb for {c:?}"));
            assert!(sc.dur >= 2.0 && sc.dur <= 7.0 && sc.hop >= 0.0, "{sp:?} {c:?}: {sc:?}");
            for ar in [false, true] {
                let l = line(sp, c, "Holiday", ar);
                assert!(l.contains("Holiday") && !l.contains("{n}"), "{sp:?} {c:?} {ar}: {l}");
            }
        } }
        assert!(script(Species::Frog, Class::Other).is_none() && script(Species::Frog, Class::Folder).is_some());
        // the table from the brief
        assert!(script(Species::Frog, Class::Folder).unwrap().tug, "the frog tries to pull a folder away");
        assert_eq!(script(Species::Frog, Class::Image).unwrap().stand, Stand::Top, "the frog sits on images like a lily pad");
        assert!(script(Species::Frog, Class::Audio).unwrap().voice, "the frog croaks at audio");
        assert!(script(Species::Lizard, Class::Image).unwrap().doze, "the lizard basks on images");
        assert_eq!(script(Species::Lizard, Class::Archive).unwrap().stand, Stand::Behind, "the lizard hides behind archives");
        assert!(script(Species::Cricket, Class::Audio).unwrap().voice, "the cricket chirps along on audio");
        assert!(script(Species::Cricket, Class::Shortcut).unwrap().hop >= 20.0, "the cricket jumps on shortcuts");
        assert!(script(Species::Penguin, Class::Video).unwrap().slide, "the penguin slides across videos");
        assert_eq!(script(Species::Penguin, Class::Folder).unwrap().stand, Stand::Peek, "the penguin peeks into folders");
        assert!(script(Species::Penguin, Class::Doc).unwrap().tag, "the penguin tidies documents");
        assert_eq!(line(Species::Frog, Class::Folder, "Holiday", false), "Come here, Holiday… mine!");
    }

    #[test]
    fn the_stem_drops_a_files_extension_only() {
        assert_eq!(stem("report.final.pdf", &Kind::File("pdf".into())), "report.final");
        assert_eq!(stem("Holiday", &Kind::Folder), "Holiday");
        assert_eq!(stem("README", &Kind::File(String::new())), "README");
    }
}
