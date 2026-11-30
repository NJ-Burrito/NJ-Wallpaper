use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality { Low, #[default] Balanced, High }

impl Quality {
    pub fn fps(&self) -> u32 { match self { Quality::High => 60, _ => 30 } }
    pub fn scale(&self) -> f32 { match self { Quality::Low => 2.0 / 3.0, _ => 1.0 } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Fit { #[default] Fill, Fit, Stretch, Center }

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ScreenCfg {
    pub file: Option<PathBuf>, pub fit: Fit,
    /// This screen's own sound; `volume` None follows the global volume.
    pub muted: bool, pub volume: Option<u8>,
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

/// The pet on the wallpaper (pretend-only; it never changes a file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetCfg { pub enabled: bool, pub bubbles: bool, pub hunt: bool, pub kind: PetKind }

impl Default for PetCfg {
    fn default() -> Self { PetCfg { enabled: true, bubbles: true, hunt: true, kind: PetKind::Auto } }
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
    pub lang: Lang,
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
            library: pics.join("NJ-Wallpaper"), lang: Lang::default(), start_with_windows: false, pet: PetCfg::default(),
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
        assert_eq!(c.pet, PetCfg { enabled: true, bubbles: true, hunt: true, kind: PetKind::Auto });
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
        c.screens.insert(r"\\.\DISPLAY1".into(), ScreenCfg { file: Some("C:\\w\\rain.mp4".into()), fit: Fit::Fit, muted: true, volume: Some(30) });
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
