//! Quiet sound effects for the pets: short real recordings (see `assets/pets/sfx/CREDITS.md`), mono
//! 16-bit WAV, embedded in the exe and played with `PlaySoundW` from memory. `PlaySoundW` has no volume
//! control and plays one sound at a time, so the volume is applied to a copy of the samples (rebuilt
//! only when the volume changes) and a new sound simply cuts the old one. The brain only asks for
//! sounds (`Sfx`); this module is the one place that makes noise.
use super::brain::{EatKind, Sfx, Species};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_PURGE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip { FrogCroak, FrogSnap, CricketChirp, LizardScuttle, LizardHiss, PenguinSquawk, PenguinFlap, EatCrunch, EatNibble, EatGulp, Pickup, Drop }

pub const CLIPS: [(Clip, &str, &[u8]); 12] = [
    (Clip::FrogCroak, "frog_croak", include_bytes!("../../assets/pets/sfx/frog_croak.wav")),
    (Clip::FrogSnap, "frog_snap", include_bytes!("../../assets/pets/sfx/frog_snap.wav")),
    (Clip::CricketChirp, "cricket_chirp", include_bytes!("../../assets/pets/sfx/cricket_chirp.wav")),
    (Clip::LizardScuttle, "lizard_scuttle", include_bytes!("../../assets/pets/sfx/lizard_scuttle.wav")),
    (Clip::LizardHiss, "lizard_hiss", include_bytes!("../../assets/pets/sfx/lizard_hiss.wav")),
    (Clip::PenguinSquawk, "penguin_squawk", include_bytes!("../../assets/pets/sfx/penguin_squawk.wav")),
    (Clip::PenguinFlap, "penguin_flap", include_bytes!("../../assets/pets/sfx/penguin_flap.wav")),
    (Clip::EatCrunch, "eat_crunch", include_bytes!("../../assets/pets/sfx/eat_crunch.wav")),
    (Clip::EatNibble, "eat_nibble", include_bytes!("../../assets/pets/sfx/eat_nibble.wav")),
    (Clip::EatGulp, "eat_gulp", include_bytes!("../../assets/pets/sfx/eat_gulp.wav")),
    (Clip::Pickup, "pickup", include_bytes!("../../assets/pets/sfx/pickup.wav")),
    (Clip::Drop, "drop", include_bytes!("../../assets/pets/sfx/drop.wav")),
];

/// Which recording a sound request means for this animal (None = this animal is silent for it).
pub fn clip_for(sfx: Sfx, sp: Species) -> Option<Clip> {
    Some(match (sfx, sp) {
        (Sfx::Voice, Species::Frog) => Clip::FrogCroak,
        (Sfx::Voice, Species::Cricket) => Clip::CricketChirp,
        (Sfx::Voice, Species::Lizard) => Clip::LizardHiss,
        (Sfx::Voice, Species::Penguin) => Clip::PenguinSquawk,
        (Sfx::Step, Species::Lizard) => Clip::LizardScuttle,
        (Sfx::Step, Species::Penguin) => Clip::PenguinFlap,
        (Sfx::Step, _) => return None,
        (Sfx::Eat(EatKind::Tongue), _) => Clip::FrogSnap,
        (Sfx::Eat(EatKind::Bite), _) => Clip::EatCrunch,
        (Sfx::Eat(EatKind::Nibble), _) => Clip::EatNibble,
        (Sfx::Eat(EatKind::Swallow), _) => Clip::EatGulp,
        (Sfx::Pickup, _) => Clip::Pickup,
        (Sfx::Drop, _) => Clip::Drop,
    })
}

/// Where the 16-bit samples of a PCM mono WAV are: walks the RIFF chunks (ffmpeg writes a `LIST` chunk
/// before `data`, so the data does not start at byte 44).
pub fn pcm16_samples(wav: &[u8]) -> Option<std::ops::Range<usize>> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" { return None; }
    let (mut at, mut fmt_ok) = (12usize, false);
    while at + 8 <= wav.len() {
        let id = &wav[at..at + 4];
        let size = u32::from_le_bytes(wav[at + 4..at + 8].try_into().ok()?) as usize;
        let body = at + 8;
        if id == b"fmt " && body + 16 <= wav.len() {
            let tag = u16::from_le_bytes(wav[body..body + 2].try_into().ok()?);
            let ch = u16::from_le_bytes(wav[body + 2..body + 4].try_into().ok()?);
            let bits = u16::from_le_bytes(wav[body + 14..body + 16].try_into().ok()?);
            fmt_ok = tag == 1 && ch == 1 && bits == 16;
        }
        if id == b"data" { return fmt_ok.then(|| body..(body + size).min(wav.len()) & !1usize); }
        at = body + size + (size & 1);
    }
    None
}

/// A copy of `wav` with every sample multiplied by `gain` (clamped, no wrap-around).
pub fn scaled(wav: &[u8], gain: f32) -> Vec<u8> {
    let mut out = wav.to_vec();
    if let Some(r) = pcm16_samples(wav) {
        for s in out[r].chunks_exact_mut(2) {
            let v = (i16::from_le_bytes([s[0], s[1]]) as f32 * gain).round().clamp(-32768.0, 32767.0) as i16;
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Volume 0..=100 to a gain: the clips are already quiet (-16 dBFS), so 100 doubles them and 35 stays soft.
pub fn gain(volume: u8) -> f32 { 2.0 * (volume.min(100) as f32 / 100.0).powf(1.6) }

pub struct Audio { vol: u8, cache: Vec<Option<Vec<u8>>>, last: Option<Instant>, last_step: Option<Instant> }

/// May this sound play now? Pick-up and drop always; voices and eating sounds a second after the last of them; a step
/// sound only when nothing else sounded for 2.5 s and no step for 4 s, so it never swallows a bite or a croak.
pub fn allowed(sfx: Sfx, now: Instant, last: Option<Instant>, last_step: Option<Instant>) -> bool {
    let since = |t: Option<Instant>| t.map_or(Duration::from_secs(3600), |t| now.duration_since(t));
    match sfx {
        Sfx::Pickup | Sfx::Drop => true,
        Sfx::Step => since(last) >= Duration::from_millis(2500) && since(last_step) >= Duration::from_secs(4),
        _ => since(last) >= Duration::from_millis(1000),
    }
}

impl Audio {
    pub fn new() -> Audio { Audio { vol: u8::MAX, cache: vec![None; CLIPS.len()], last: None, last_step: None } }

    /// Play the sound `sfx` of animal `sp` at `volume`. Pick-up and drop always play; the rest wait at least
    /// a second apart so a busy pet never chatters.
    pub fn play(&mut self, sfx: Sfx, sp: Species, volume: u8, now: Instant) {
        let Some(clip) = clip_for(sfx, sp) else { return };
        if volume == 0 { return; }
        if !allowed(sfx, now, self.last, self.last_step) { return; }
        if volume != self.vol { self.stop(); self.cache.iter_mut().for_each(|c| *c = None); self.vol = volume; }
        let i = CLIPS.iter().position(|c| c.0 == clip).unwrap_or(0);
        let buf = self.cache[i].get_or_insert_with(|| scaled(CLIPS[i].2, gain(volume)));
        // SND_MEMORY|SND_ASYNC: the buffer must outlive the sound, so it stays in the cache until the volume changes or we stop
        unsafe { let _ = PlaySoundW(PCWSTR(buf.as_ptr() as *const u16), HMODULE::default(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
        if sfx == Sfx::Step { self.last_step = Some(now); } else { self.last = Some(now); }
    }

    /// Cut whatever is playing (before the buffers go away).
    pub fn stop(&mut self) { unsafe { let _ = PlaySoundW(PCWSTR::null(), HMODULE::default(), SND_PURGE); } }
}

impl Drop for Audio { fn drop(&mut self) { self.stop(); } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_clip_is_short_mono_pcm16() {
        let mut total = 0;
        for (_, name, wav) in CLIPS {
            let r = pcm16_samples(wav).unwrap_or_else(|| panic!("{name}: not a mono 16-bit PCM WAV"));
            let samples = (r.end - r.start) / 2;
            let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap());
            let secs = samples as f32 / rate as f32;
            assert!((0.1..=1.3).contains(&secs), "{name} is {secs:.2} s");
            total += wav.len();
            // quiet already: the loudest sample stays under -12 dBFS
            let peak = wav[r].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap_or(0);
            assert!(peak < 8200 && peak > 500, "{name} peak {peak}");
        }
        assert!(total < 450_000, "sounds weigh {total} bytes");
    }

    #[test]
    fn volume_scales_the_samples_and_never_wraps() {
        let (_, _, wav) = CLIPS[0];
        let r = pcm16_samples(wav).unwrap();
        let peak = |b: &[u8]| b[r.clone()].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap();
        let half = scaled(wav, 0.5);
        assert_eq!(half.len(), wav.len());
        assert_eq!(&half[..r.start], &wav[..r.start], "header untouched");
        assert!((peak(&half) as i32 - peak(wav) as i32 / 2).abs() <= 1);
        assert_eq!(peak(&scaled(wav, 0.0)), 0);
        assert!(peak(&scaled(wav, 1000.0)) == 32767 || peak(&scaled(wav, 1000.0)) == 32768, "clamped, not wrapped");
        assert!(gain(0) == 0.0 && gain(35) < gain(70) && gain(100) <= 2.0);
        // a RIFF with a LIST chunk before the data still finds the samples
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend_from_slice(&[16, 0, 0, 0, 1, 0, 1, 0, 0x22, 0x56, 0, 0, 0x44, 0xAC, 0, 0, 2, 0, 16, 0]);
        w.extend_from_slice(b"LIST\x05\0\0\0abcde\0data\x04\0\0\0\x01\0\x02\0");
        assert_eq!(pcm16_samples(&w).map(|r| r.len()), Some(4));
        assert!(pcm16_samples(b"not a wav at all").is_none());
    }

    #[test]
    fn each_animal_has_its_own_voice_and_eating_sound() {
        use Species::*;
        let voices: Vec<_> = [Frog, Cricket, Lizard, Penguin].iter().map(|&s| clip_for(Sfx::Voice, s)).collect();
        assert!(voices.iter().all(Option::is_some));
        for i in 0..4 { for j in i + 1..4 { assert_ne!(voices[i], voices[j]); } }
        let eats: Vec<_> = [EatKind::Tongue, EatKind::Bite, EatKind::Nibble, EatKind::Swallow].iter().map(|&k| clip_for(Sfx::Eat(k), Frog)).collect();
        for i in 0..4 { for j in i + 1..4 { assert_ne!(eats[i], eats[j]); } }
        assert!(clip_for(Sfx::Step, Frog).is_none() && clip_for(Sfx::Step, Lizard).is_some());
        // every clip is used by some request
        let used: Vec<Clip> = [Frog, Cricket, Lizard, Penguin].iter().flat_map(|&s| [Sfx::Voice, Sfx::Step, Sfx::Pickup, Sfx::Drop,
            Sfx::Eat(EatKind::Tongue), Sfx::Eat(EatKind::Bite), Sfx::Eat(EatKind::Nibble), Sfx::Eat(EatKind::Swallow)].into_iter().filter_map(move |f| clip_for(f, s))).collect();
        for (c, name, _) in CLIPS { assert!(used.contains(&c), "{name} is never played"); }
    }

    /// Playing at volume 0 is a no-op; at the lowest audible volume the call goes through without a crash
    /// (silent buffers would still be a real PlaySoundW call, so the buffers are valid or this would fault).
    #[test]
    fn step_sounds_never_block_voices_or_eating() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let eat = Sfx::Eat(EatKind::Bite);
        // a scuttle just played: a bite 300 ms later still plays, a second scuttle does not
        assert!(allowed(eat, at(300), None, Some(at(0))));
        assert!(!allowed(Sfx::Step, at(300), None, Some(at(0))));
        // a scuttle never follows a sound within 2.5 s, and a voice is not held back by a scuttle
        assert!(!allowed(Sfx::Step, at(2000), Some(at(1000)), None));
        assert!(allowed(Sfx::Voice, at(1100), None, Some(at(1000))));
        // two voices within a second: the second is dropped; pick-up and drop always play
        assert!(!allowed(Sfx::Voice, at(500), Some(at(0)), None) && allowed(Sfx::Drop, at(500), Some(at(0)), None) && allowed(Sfx::Pickup, at(10), Some(at(0)), None));
        assert!(allowed(Sfx::Step, at(6000), Some(at(1000)), Some(at(1500))));
    }

    #[test]
    fn playing_does_not_crash() {
        let mut a = Audio::new();
        let t = Instant::now();
        a.play(Sfx::Voice, Species::Frog, 0, t);
        assert!(a.cache.iter().all(Option::is_none), "volume 0 builds nothing");
        a.play(Sfx::Drop, Species::Frog, 1, t);
        assert!(a.cache.iter().any(Option::is_some));
        a.stop();
    }
}
