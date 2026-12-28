use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality { Low, #[default] Balanced, High }

impl Quality {
    pub fn fps(&self) -> u32 { match self { Quality::High => 60, _ => 30 } }
    pub fn scale(&self) -> f32 { match self { Quality::Low => 2.0 / 3.0, _ => 1.0 } }
}

/// How a picture or video meets the screen. Old files only hold the first four; they load unchanged.
/// Fill = cover and crop, Fit = contain with a letterbox, Stretch = ignore the aspect, Center = actual size,
/// Tile = repeat at actual size, Span = one picture across all screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Fit { #[default] Fill, Fit, Stretch, Center, Tile, Span }

/// Where the picture sits when it does not fill the screen exactly (the 9-point anchor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Anchor { TopLeft, Top, TopRight, Left, #[default] Center, Right, BottomLeft, Bottom, BottomRight }

impl Anchor {
    /// (horizontal, vertical) position as 0.0 = start, 0.5 = middle, 1.0 = end.
    pub fn xy(self) -> (f64, f64) {
        let i = self as usize;
        ((i % 3) as f64 / 2.0, (i / 3) as f64 / 2.0)
    }
}

/// How the library grid is ordered (kept between runs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortKey { #[default] Name, Added, Modified, Size, Type, Random }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LibSort { pub key: SortKey, pub desc: bool }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang { #[default] Auto, En, Ar }

impl Lang {
    /// Auto follows the Windows display language (like NJ-Sort / NJ-Flush).
    pub fn is_arabic(&self) -> bool {
        match self {
            Lang::Ar => true,
            Lang::En => false,
            Lang::Auto => unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3FF == 0x01 },
        }
    }
}

/// Settings-window look (Auto follows the Windows app mode, like `Lang::Auto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme { #[default] Auto, Light, Dark }

impl Theme {
    /// Windows "Choose your default app mode": HKCU ...\Themes\Personalize AppsUseLightTheme (1 = light); light when unreadable.
    pub fn system_light() -> bool {
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let mut v = 1u32; let mut len = 4u32;
        unsafe {
            let ok = RegGetValueW(HKEY_CURRENT_USER, windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), windows::core::w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut len)).is_ok();
            !ok || v != 0
        }
    }
    pub fn is_light(&self) -> bool { Self::resolve(*self, Self::system_light()) }
    /// The pure part of `is_light`, so the mapping is testable without the registry.
    pub fn resolve(t: Theme, system_light: bool) -> bool { match t { Theme::Light => true, Theme::Dark => false, Theme::Auto => system_light } }
}

/// One screen: its wallpaper and how it is fitted. `zoom` is a percent (100..300, Fill only); `bg` is the
/// letterbox colour `#rrggbb` and `blur` swaps it for a blurred copy of the picture (Fit and Center).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenCfg {
    pub file: Option<PathBuf>, pub fit: Fit, pub anchor: Anchor, pub zoom: u32, pub bg: String, pub blur: bool,
    /// This screen's own sound; `volume` None follows the global volume.
    pub muted: bool, pub volume: Option<u8>,
}

impl Default for ScreenCfg {
    fn default() -> Self { ScreenCfg { file: None, fit: Fit::default(), anchor: Anchor::default(), zoom: 100, bg: "#000000".into(), blur: false, muted: false, volume: None } }
}

/// What a playback rule does while its condition holds. Ordered by strength: the strongest rule wins.
/// Pause keeps the last frame and resumes where it stopped; Stop also releases the video and starts over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Default)]
pub enum Act { #[default] Keep, Mute, Pause, Stop }

impl<'de> Deserialize<'de> for Act {
    /// Old configs held `true`/`false` per rule: true = Pause, false = Keep.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Name { Keep, Mute, Pause, Stop }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum In { Flag(bool), Name(Name) }
        Ok(match In::deserialize(d)? {
            In::Flag(true) | In::Name(Name::Pause) => Act::Pause,
            In::Flag(false) | In::Name(Name::Keep) => Act::Keep,
            In::Name(Name::Mute) => Act::Mute,
            In::Name(Name::Stop) => Act::Stop,
        })
    }
}

/// The playback rules (each: Keep / Mute / Pause / Stop). The first three keep their old auto-pause names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoPause {
    pub fullscreen: Act, pub covered: Act, pub battery: Act,
    /// Another app plays sound.
    pub audio: Act,
    /// Another app has the focus.
    pub focus: Act,
    pub saver: Act,
    /// Screen locked or a remote session.
    pub locked: Act,
}

impl Default for AutoPause {
    // battery off by default (Nader 2026-11-29); a locked screen always paused before it became a rule
    fn default() -> Self {
        AutoPause { fullscreen: Act::Pause, covered: Act::Pause, battery: Act::Keep, audio: Act::Mute, focus: Act::Keep, saver: Act::Keep, locked: Act::Pause }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule { Audio, Focus, Covered, Fullscreen, Battery, Saver, Locked }

impl Rule {
    pub const ALL: [Rule; 7] = [Rule::Audio, Rule::Focus, Rule::Covered, Rule::Fullscreen, Rule::Battery, Rule::Saver, Rule::Locked];
}

impl AutoPause {
    pub fn get(&self, r: Rule) -> Act {
        match r { Rule::Audio => self.audio, Rule::Focus => self.focus, Rule::Covered => self.covered, Rule::Fullscreen => self.fullscreen,
            Rule::Battery => self.battery, Rule::Saver => self.saver, Rule::Locked => self.locked }
    }
    /// Quick on/off from the tray: Keep <-> the usual action (Mute for sound, Pause for the rest).
    pub fn toggle(&mut self, r: Rule) {
        let on = if r == Rule::Audio { Act::Mute } else { Act::Pause };
        let new = if self.get(r) == Act::Keep { on } else { Act::Keep };
        match r { Rule::Audio => self.audio = new, Rule::Focus => self.focus = new, Rule::Covered => self.covered = new, Rule::Fullscreen => self.fullscreen = new,
            Rule::Battery => self.battery = new, Rule::Saver => self.saver = new, Rule::Locked => self.locked = new }
    }
}

/// Sound of the video wallpapers. Silent on first run; the volume is remembered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioCfg {
    pub volume: u8, pub muted: bool,
    /// Programs whose sound never counts as "another app plays sound" (part of the exe path, any case):
    /// audio processors like FxSound play back everything they hear, ours included, which would make the rule chase its own tail.
    pub ignore: Vec<String>,
}

impl Default for AudioCfg {
    fn default() -> Self { AudioCfg { volume: 50, muted: true, ignore: vec!["fxsound".into(), "voicemeeter".into()] } }
}

/// Update checks: once a day when the wallpaper starts (silent unless a newer release exists).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateCfg { pub check_on_start: bool }

impl Default for UpdateCfg {
    fn default() -> Self { UpdateCfg { check_on_start: true } }
}

/// Which pet walks the desktop. Auto follows the season (Jordan): Dec–Feb penguin, Mar–May frog,
/// Jun–Aug cricket, Sep–Nov lizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PetKind { #[default] Auto, Frog, Penguin, Lizard, Cricket }

impl PetKind {
    /// The concrete animal for `month` (1–12); never returns Auto.
    pub fn resolve(self, month: u32) -> PetKind {
        match self {
            PetKind::Auto => match month { 12 | 1 | 2 => PetKind::Penguin, 3..=5 => PetKind::Frog, 6..=8 => PetKind::Cricket, _ => PetKind::Lizard },
            k => k,
        }
    }
}

/// How often the pet does something optional (eats, chats).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Freq { Rare, #[default] Normal, Often }

/// The pet on the wallpaper (pretend-only; it never changes a file). Percent fields are clamped where
/// they are used, so a hand-edited file can never break the pet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetCfg {
    pub enabled: bool, pub bubbles: bool, pub hunt: bool, pub kind: PetKind,
    /// Sound effects on or off, and their volume (0-100, quiet by default).
    pub sound: bool, pub volume: u8,
    /// Size in percent of the normal size (60-160) and energy in percent (50-150: how fast it moves and how little it rests).
    pub size: u8, pub energy: u8,
    pub eat: Freq, pub talk: Freq,
    /// Sleeps from 23:00 to 06:00 (otherwise it stays up, tired).
    pub night_sleep: bool,
    /// Stays on the line above the taskbar instead of roaming the whole desktop.
    pub floor: bool,
    /// Ignores the mouse: no click, no picking up (the cursor chase and the eyes still work).
    pub click_through: bool,
    /// How many pets (1-3), and whether the others are different animals (friends) or the same one (a family).
    pub count: u8, pub mixed: bool,
    /// Moods and reactions: it gets happy, annoyed, angry or dizzy by how it is treated, and shows hunger.
    pub moods: bool,
    /// Walks over the desktop icons (on a layer above them) instead of behind them.
    pub over_icons: bool,
    /// Tools and mischief: play, hunt, markers and costumes drawn on the overlay. Off = "back to normal" (everything is cleared).
    pub tools: bool,
    /// How often the pet reaches for a tool (0-100, 50 = normal).
    pub mischief: u8,
    /// The last toy button pressed (tray or settings): a counter in the high bits and what to do in the low four (see `pet::toybox::command`).
    /// It is a command, not a setting: the wallpaper process acts on a new press and ignores the number at start.
    pub toy: u32,
}

impl Default for PetCfg {
    fn default() -> Self {
        PetCfg { enabled: true, bubbles: true, hunt: true, kind: PetKind::Auto, sound: true, volume: 35, size: 100, energy: 100,
            eat: Freq::Normal, talk: Freq::Normal, night_sleep: true, floor: false, click_through: false, count: 1, mixed: true, moods: true,
            over_icons: true, tools: true, mischief: 50, toy: 0 }
    }
}

impl PetCfg {
    pub fn scale(&self) -> f32 { self.size.clamp(60, 160) as f32 / 100.0 }
    pub fn energy(&self) -> f32 { self.energy.clamp(50, 150) as f32 / 100.0 }
    pub fn pets(&self) -> usize { self.count.clamp(1, 3) as usize }
    /// Mischief as a factor (1.0 = normal, 0 = never, 2.0 = twice as often).
    pub fn mischief(&self) -> f32 { self.mischief.min(100) as f32 / 50.0 }
}

/// Online sources: the user's own NASA key (empty = the public DEMO_KEY).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OnlineCfg { pub nasa_key: String }

/// Settings window size (logical px), remembered between runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowCfg { pub w: u32, pub h: u32 }

impl Default for WindowCfg {
    fn default() -> Self { WindowCfg { w: 960, h: 680 } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub quality: Quality,
    pub paused: bool,
    pub auto_pause: AutoPause,
    pub library: PathBuf,
    pub lib_sort: LibSort,
    pub lang: Lang,
    pub theme: Theme,
    pub start_with_windows: bool,
    pub pet: PetCfg,
    pub online: OnlineCfg,
    pub window: WindowCfg,
    pub audio: AudioCfg,
    pub update: UpdateCfg,
    pub screens: BTreeMap<String, ScreenCfg>,
}

impl Default for Config {
    fn default() -> Self {
        let pics = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Pictures");
        Config {
            quality: Quality::default(), paused: false, auto_pause: AutoPause::default(),
            library: pics.join("NJ-Wallpaper"), lib_sort: LibSort::default(), lang: Lang::default(), theme: Theme::default(), start_with_windows: false, pet: PetCfg::default(),
            online: OnlineCfg::default(), window: WindowCfg::default(), audio: AudioCfg::default(), update: UpdateCfg::default(),
            screens: BTreeMap::new(),
        }
    }
}

impl Config {
    /// Volume (0..1) screen `id` plays at when no rule mutes it; 0 when it or everything is muted.
    pub fn volume_for(&self, id: &str) -> f32 {
        let sc = self.screens.get(id);
        if self.audio.muted || sc.is_some_and(|s| s.muted) { return 0.0; }
        sc.and_then(|s| s.volume).unwrap_or(self.audio.volume).min(100) as f32 / 100.0
    }
}

pub fn path() -> PathBuf {
    // NJW_CONFIG: a dev or bench run uses its own file and leaves the user's settings alone
    if let Some(p) = std::env::var_os("NJW_CONFIG") { return PathBuf::from(p); }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("NJ-Wallpaper").join("config.toml")
}

/// Load from `p`; on a missing or invalid file keep `prev` (a half-written file must not reset settings).
pub fn load_or_keep_at(p: &Path, prev: Option<&Config>) -> Config {
    match std::fs::read_to_string(p).ok().and_then(|s| toml::from_str::<Config>(&s).ok()) {
        Some(c) => c,
        None => prev.cloned().unwrap_or_default(),
    }
}

pub fn load_or_keep(prev: Option<&Config>) -> Config { load_or_keep_at(&path(), prev) }

/// Atomic save: write a temp file next to the target, then rename over it.
pub fn save_at(p: &Path, c: &Config) -> std::io::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    let tmp = p.with_extension("toml.tmp");
    std::fs::write(&tmp, toml::to_string_pretty(c).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, p)
}

pub fn save(c: &Config) -> std::io::Result<()> { save_at(&path(), c) }

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("njw-test-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn defaults() {
        let c = Config::default();
        assert_eq!(c.quality, Quality::Balanced);
        assert_eq!(c.auto_pause, AutoPause { fullscreen: Act::Pause, covered: Act::Pause, battery: Act::Keep, audio: Act::Mute, focus: Act::Keep, saver: Act::Keep, locked: Act::Pause });
        assert_eq!((c.audio.volume, c.audio.muted), (50, true), "silent on first run");
        assert!(c.update.check_on_start);
        assert!(!c.paused);
        assert_eq!(c.lang, Lang::Auto);
        assert_eq!(c.theme, Theme::Auto);
        assert_eq!(c.pet, PetCfg::default());
        assert_eq!((c.pet.sound, c.pet.volume, c.pet.size, c.pet.energy, c.pet.count), (true, 35, 100, 100, 1));
    }

    #[test]
    fn pet_follows_the_season() {
        let by = |m| PetKind::Auto.resolve(m);
        assert_eq!([by(12), by(1), by(2)], [PetKind::Penguin; 3]);
        assert_eq!([by(3), by(5)], [PetKind::Frog; 2]);
        assert_eq!([by(6), by(8)], [PetKind::Cricket; 2]);
        assert_eq!([by(9), by(11)], [PetKind::Lizard; 2]);
        assert_eq!(PetKind::Frog.resolve(12), PetKind::Frog);
    }

    /// An old config file (before sound, size, energy ...) still loads, with the new fields at their defaults.
    #[test]
    fn old_pet_section_still_loads() {
        let c: Config = toml::from_str("[pet]
enabled = false
kind = \"Lizard\"
").unwrap();
        assert!(!c.pet.enabled);
        assert_eq!(c.pet.kind, PetKind::Lizard);
        assert_eq!(PetCfg { enabled: false, kind: PetKind::Lizard, ..PetCfg::default() }, c.pet);
        assert!(c.pet.moods, "an old file without `moods` gets moods on");
        // out-of-range numbers are clamped where they are used
        let wild = PetCfg { size: 250, energy: 3, count: 9, ..PetCfg::default() };
        assert_eq!((wild.scale(), wild.energy(), wild.pets()), (1.6, 0.5, 3));
    }

    /// Auto follows Windows' app mode; an explicit choice ignores it; a config from before `theme` existed loads as Auto.
    #[test]
    fn theme_mapping_and_old_config() {
        for (t, sys, light) in [(Theme::Auto, true, true), (Theme::Auto, false, false), (Theme::Light, false, true), (Theme::Dark, true, false)] {
            assert_eq!(Theme::resolve(t, sys), light, "{t:?} with system_light={sys}");
        }
        assert_eq!(toml::from_str::<Config>("lang = \"Ar\"").unwrap().theme, Theme::Auto);
        assert_eq!(toml::from_str::<Config>("theme = \"Light\"").unwrap().theme, Theme::Light);
    }

    #[test]
    fn presets() {
        assert_eq!((Quality::Low.fps(), Quality::Low.scale()), (30, 2.0 / 3.0));
        assert_eq!((Quality::Balanced.fps(), Quality::Balanced.scale()), (30, 1.0));
        assert_eq!((Quality::High.fps(), Quality::High.scale()), (60, 1.0));
    }

    #[test]
    fn roundtrip() {
        let p = tmpdir("rt").join("config.toml");
        let mut c = Config::default();
        c.quality = Quality::High;
        c.lang = Lang::Ar;
        c.screens.insert(r"\\.\DISPLAY1".into(), ScreenCfg { file: Some("C:\\w\\rain.mp4".into()), fit: Fit::Tile, anchor: Anchor::TopLeft, zoom: 140, bg: "#112233".into(), blur: true, muted: true, volume: Some(30) });
        save_at(&p, &c).unwrap();
        assert_eq!(load_or_keep_at(&p, None), c);
    }

    /// A config written before the playback rules existed: bools become actions, nothing else is lost.
    #[test]
    fn old_config_still_loads() {
        let p = tmpdir("old").join("config.toml");
        std::fs::write(&p, r#"quality = "High"
paused = true
[auto_pause]
fullscreen = false
covered = true
battery = true

[screens.'\\.\DISPLAY1']
file = 'C:\w\rain.mp4'
fit = "Fit"
"#).unwrap();
        let c = load_or_keep_at(&p, None);
        assert_eq!((c.quality, c.paused), (Quality::High, true));
        assert_eq!((c.auto_pause.fullscreen, c.auto_pause.covered, c.auto_pause.battery), (Act::Keep, Act::Pause, Act::Pause));
        assert_eq!((c.auto_pause.audio, c.auto_pause.locked), (Act::Mute, Act::Pause), "new rules take their defaults");
        let s = &c.screens[r"\\.\DISPLAY1"];
        assert_eq!((s.file.as_deref(), s.fit, s.muted, s.volume), (Some(Path::new(r"C:\w\rain.mp4")), Fit::Fit, false, None));
        assert_eq!(c.audio, AudioCfg::default());
    }

    #[test]
    fn volume_follows_global_screen_and_mute() {
        let mut c = Config::default();
        assert_eq!(c.volume_for("A"), 0.0, "muted on first run");
        c.audio.muted = false;
        assert_eq!(c.volume_for("A"), 0.5);
        c.screens.insert("A".into(), ScreenCfg { volume: Some(20), ..Default::default() });
        assert_eq!((c.volume_for("A"), c.volume_for("B")), (0.2, 0.5));
        c.screens.get_mut("A").unwrap().muted = true;
        assert_eq!((c.volume_for("A"), c.volume_for("B")), (0.0, 0.5));
        c.audio.volume = 250;
        assert_eq!(c.volume_for("B"), 1.0);
    }

    #[test]
    fn rule_toggle_flips_between_keep_and_the_usual_action() {
        let mut a = AutoPause::default();
        a.toggle(Rule::Audio);
        a.toggle(Rule::Battery);
        a.toggle(Rule::Fullscreen);
        assert_eq!((a.audio, a.battery, a.fullscreen), (Act::Keep, Act::Pause, Act::Keep));
        assert!(Act::Keep < Act::Mute && Act::Mute < Act::Pause && Act::Pause < Act::Stop);
    }

    /// A config from before round 3 has no over_icons, tools or mischief: it loads, the pet keeps what it had and the new settings take
    /// their defaults (walk over the icons, tools on, normal mischief). A config written now reads back the same.
    #[test]
    fn a_config_from_before_round_three_loads() {
        let p = tmpdir("r3").join("config.toml");
        std::fs::write(&p, "[pet]
enabled = true
kind = \"Lizard\"
size = 120
moods = false
").unwrap();
        let c = load_or_keep_at(&p, None);
        assert_eq!((c.pet.kind, c.pet.size, c.pet.moods), (PetKind::Lizard, 120, false), "what it had is kept");
        assert_eq!((c.pet.over_icons, c.pet.tools, c.pet.mischief), (true, true, 50), "the new settings take their defaults");
        assert_eq!(c.pet.mischief(), 1.0);
        assert_eq!(PetCfg { mischief: 0, ..PetCfg::default() }.mischief(), 0.0, "0 = never");
        assert_eq!(PetCfg { mischief: 250, ..PetCfg::default() }.mischief(), 2.0, "a hand-edited value cannot go past twice normal");
        let q = tmpdir("r3b").join("config.toml");
        let mut n = Config::default();
        n.pet.over_icons = false; n.pet.tools = false; n.pet.mischief = 80;
        save_at(&q, &n).unwrap();
        assert_eq!(load_or_keep_at(&q, None).pet, n.pet);
    }

    #[test]
    fn old_config_without_lib_sort_loads() {
        let c: Config = toml::from_str("quality = 'High'\n[screens.A]\nfit = 'Fit'\n").unwrap();
        assert_eq!(c.lib_sort, LibSort { key: SortKey::Name, desc: false });
        assert_eq!(c.screens["A"].fit, Fit::Fit);
        assert_eq!((c.screens["A"].anchor, c.screens["A"].zoom, c.screens["A"].bg.as_str(), c.screens["A"].blur), (Anchor::Center, 100, "#000000", false));
        let c: Config = toml::from_str("[lib_sort]\nkey = 'Size'\ndesc = true\n").unwrap();
        assert_eq!(c.lib_sort, LibSort { key: SortKey::Size, desc: true });
    }

    #[test]
    fn anchor_points() {
        assert_eq!(Anchor::TopLeft.xy(), (0.0, 0.0));
        assert_eq!(Anchor::Center.xy(), (0.5, 0.5));
        assert_eq!(Anchor::Right.xy(), (1.0, 0.5));
        assert_eq!(Anchor::BottomRight.xy(), (1.0, 1.0));
        assert_eq!(Anchor::Top.xy(), (0.5, 0.0));
    }

    #[test]
    fn invalid_keeps_previous() {
        let p = tmpdir("bad").join("config.toml");
        std::fs::write(&p, "quality = [[[ half written").unwrap();
        let mut prev = Config::default();
        prev.paused = true;
        assert_eq!(load_or_keep_at(&p, Some(&prev)), prev);
        assert_eq!(load_or_keep_at(&p, None), Config::default());
    }
}
