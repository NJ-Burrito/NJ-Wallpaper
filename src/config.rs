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
pub struct ScreenCfg { pub file: Option<PathBuf>, pub fit: Fit }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoPause { pub fullscreen: bool, pub covered: bool, pub battery: bool }

impl Default for AutoPause {
    // battery off by default (Nader 2026-11-29)
    fn default() -> Self { AutoPause { fullscreen: true, covered: true, battery: false } }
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
    /// How many pets (1-3, all the same animal).
    pub count: u8,
}

impl Default for PetCfg {
    fn default() -> Self {
        PetCfg { enabled: true, bubbles: true, hunt: true, kind: PetKind::Auto, sound: true, volume: 35, size: 100, energy: 100,
            eat: Freq::Normal, talk: Freq::Normal, night_sleep: true, floor: false, click_through: false, count: 1 }
    }
}

impl PetCfg {
    pub fn scale(&self) -> f32 { self.size.clamp(60, 160) as f32 / 100.0 }
    pub fn energy(&self) -> f32 { self.energy.clamp(50, 150) as f32 / 100.0 }
    pub fn pets(&self) -> usize { self.count.clamp(1, 3) as usize }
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
    pub screens: BTreeMap<String, ScreenCfg>,
}

impl Default for Config {
    fn default() -> Self {
        let pics = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Pictures");
        Config {
            quality: Quality::default(), paused: false, auto_pause: AutoPause::default(),
            library: pics.join("NJ-Wallpaper"), lang: Lang::default(), start_with_windows: false, pet: PetCfg::default(),
            online: OnlineCfg::default(), window: WindowCfg::default(),
            screens: BTreeMap::new(),
        }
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
        assert_eq!(c.auto_pause, AutoPause { fullscreen: true, covered: true, battery: false });
        assert!(!c.paused);
        assert_eq!(c.lang, Lang::Auto);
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
        // out-of-range numbers are clamped where they are used
        let wild = PetCfg { size: 250, energy: 3, count: 9, ..PetCfg::default() };
        assert_eq!((wild.scale(), wild.energy(), wild.pets()), (1.6, 0.5, 3));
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
        c.screens.insert(r"\\.\DISPLAY1".into(), ScreenCfg { file: Some("C:\\w\\rain.mp4".into()), fit: Fit::Fit });
        save_at(&p, &c).unwrap();
        assert_eq!(load_or_keep_at(&p, None), c);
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
