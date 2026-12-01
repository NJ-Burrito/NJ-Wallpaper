//! Quiet sound effects for the pets: short real recordings (see `assets/pets/sfx/CREDITS.md`), mono
//! 16-bit WAV, embedded in the exe and played with `PlaySoundW` from memory. `PlaySoundW` has no volume
//! control and plays one sound at a time, so the volume is applied to a copy of the samples (rebuilt
//! only when the volume changes) and a new sound simply cuts the old one. The brain only asks for
//! sounds (`Sfx`); this module is the one place that makes noise.
use super::brain::{EatKind, Feel, Sfx, Species};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_PURGE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    FrogCroak, FrogSnap, CricketChirp, LizardScuttle, LizardHiss, PenguinNoot, PenguinFlap, EatCrunch, EatNibble, EatGulp, Pickup, Drop, MarkerScribble, FrogJump, FrogLand, CricketJump, CricketLand,
}

macro_rules! wav { ($n:literal) => { include_bytes!(concat!("../../assets/pets/sfx/", $n, ".wav")) as &[u8] }; }

pub const CLIPS: [(Clip, &str, &[u8]); 17] = [
    (Clip::FrogCroak, "frog_croak", wav!("frog_croak")),
    (Clip::FrogSnap, "frog_snap", wav!("frog_snap")),
    (Clip::CricketChirp, "cricket_chirp", wav!("cricket_chirp")),
    (Clip::LizardScuttle, "lizard_scuttle", wav!("lizard_scuttle")),
    (Clip::LizardHiss, "lizard_hiss", wav!("lizard_hiss")),
    (Clip::PenguinNoot, "penguin_noot", wav!("penguin_noot")),
    (Clip::PenguinFlap, "penguin_flap", wav!("penguin_flap")),
    (Clip::EatCrunch, "eat_crunch", wav!("eat_crunch")),
    (Clip::EatNibble, "eat_nibble", wav!("eat_nibble")),
    (Clip::EatGulp, "eat_gulp", wav!("eat_gulp")),
    (Clip::Pickup, "pickup", wav!("pickup")),
    (Clip::Drop, "drop", wav!("drop")),
    (Clip::MarkerScribble, "marker_scribble", wav!("marker_scribble")),
    (Clip::FrogJump, "frog_jump", wav!("frog_jump")),
    (Clip::FrogLand, "frog_land", wav!("frog_land")),
    (Clip::CricketJump, "cricket_jump", wav!("cricket_jump")),
    (Clip::CricketLand, "cricket_land", wav!("cricket_land")),
];

/// The animal's plain voice (also its content sound).
fn voice(sp: Species) -> Clip {
    match sp { Species::Frog => Clip::FrogCroak, Species::Cricket => Clip::CricketChirp, Species::Lizard => Clip::LizardHiss, Species::Penguin => Clip::PenguinNoot }
}

/// Which recording a sound request means for this animal (None = this animal is silent for it).
pub fn clip_for(sfx: Sfx, sp: Species) -> Option<Clip> {
    Some(match (sfx, sp) {
        (Sfx::Voice, _) => voice(sp),
        (Sfx::Scribble, _) => Clip::MarkerScribble,
        // one voice per animal (Nader 2026-11-30): every mood and every bubble uses it; moods show on the face only
        (Sfx::React(_) | Sfx::Bubble(_), _) => voice(sp),
        (Sfx::Step, Species::Lizard) => Clip::LizardScuttle,
        (Sfx::Step, Species::Penguin) => Clip::PenguinFlap,
        (Sfx::Step, _) => return None,
        (Sfx::Eat(EatKind::Tongue), _) => Clip::FrogSnap,
        (Sfx::Eat(EatKind::Bite), _) => Clip::EatCrunch,
        (Sfx::Eat(EatKind::Nibble), _) => Clip::EatNibble,
        (Sfx::Eat(EatKind::Swallow), _) => Clip::EatGulp,
        // the two animals that leap: a push-off and a touch-down, like steps; the others do not leap, so they are silent for it
        (Sfx::Jump, Species::Frog) => Clip::FrogJump,
        (Sfx::Land, Species::Frog) => Clip::FrogLand,
        (Sfx::Jump, Species::Cricket) => Clip::CricketJump,
        (Sfx::Land, Species::Cricket) => Clip::CricketLand,
        (Sfx::Jump | Sfx::Land, _) => return None,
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

/// `last` = the last voice, call or bite; `last_foley` = the last pick-up rustle or thud (those never hold a call back, but a bubble's own call waits for them).
pub struct Audio { vol: u8, cache: Vec<Option<Vec<u8>>>, last: Option<Instant>, last_step: Option<Instant>, last_bubble: Option<Instant>, last_foley: Option<Instant> }

/// May this sound play now? Pick-up and drop always; voices and eating sounds a second after the last of them; a step
/// sound only when nothing else sounded for 2.5 s and no step for 4 s, so it never swallows a bite or a croak.
pub fn allowed(sfx: Sfx, now: Instant, last: Option<Instant>, last_step: Option<Instant>) -> bool {
    let since = |t: Option<Instant>| t.map_or(Duration::from_secs(3600), |t| now.duration_since(t));
    match sfx {
        Sfx::Pickup | Sfx::Drop => true,
        // the marker squeaks over a call that has just ended, never over one that is still sounding
        Sfx::Scribble => since(last) >= Duration::from_millis(600),
        Sfx::Step => since(last) >= Duration::from_millis(2500) && since(last_step) >= Duration::from_secs(4),
        // a hop's push-off and touch-down: never over a call that is still sounding (a new sound cuts the old one), and not twice within 150 ms
        Sfx::Jump | Sfx::Land => since(last) >= Duration::from_millis(700) && since(last_step) >= Duration::from_millis(150),
        _ => since(last) >= Duration::from_millis(1000),
    }
}

/// A bubble's own call is a little extra: at most one every three seconds (and never inside the one-second gap of `allowed`).
pub fn bubble_gap_ok(now: Instant, last_bubble: Option<Instant>, last_foley: Option<Instant>) -> bool {
    last_bubble.map_or(true, |t| now.duration_since(t) >= Duration::from_secs(3)) && last_foley.map_or(true, |t| now.duration_since(t) >= Duration::from_secs(1))
}

impl Audio {
    pub fn new() -> Audio { Audio { vol: u8::MAX, cache: vec![None; CLIPS.len()], last: None, last_step: None, last_bubble: None, last_foley: None } }

    /// Play the sound `sfx` of animal `sp` at `volume`. Pick-up and drop always play; the rest wait at least
    /// a second apart so a busy pet never chatters.
    pub fn play(&mut self, sfx: Sfx, sp: Species, volume: u8, now: Instant) {
        let Some(clip) = clip_for(sfx, sp) else { return };
        if volume == 0 { return; }
        if !self.may_play(sfx, now) { return; }
        if volume != self.vol { self.stop(); self.cache.iter_mut().for_each(|c| *c = None); self.vol = volume; }
        let i = CLIPS.iter().position(|c| c.0 == clip).unwrap_or(0);
        let buf = self.cache[i].get_or_insert_with(|| scaled(CLIPS[i].2, gain(volume)));
        // SND_MEMORY|SND_ASYNC: the buffer must outlive the sound, so it stays in the cache until the volume changes or we stop
        unsafe { let _ = PlaySoundW(PCWSTR(buf.as_ptr() as *const u16), HMODULE::default(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
        self.note(sfx, now);
    }

    /// The rate limits: see `allowed` and `bubble_gap_ok`.
    fn may_play(&self, sfx: Sfx, now: Instant) -> bool {
        allowed(sfx, now, self.last, self.last_step) && (!matches!(sfx, Sfx::Bubble(_)) || bubble_gap_ok(now, self.last_bubble, self.last_foley))
    }

    /// Remember that `sfx` played at `now`.
    fn note(&mut self, sfx: Sfx, now: Instant) {
        match sfx {
            Sfx::Step | Sfx::Jump | Sfx::Land => self.last_step = Some(now),
            Sfx::Pickup | Sfx::Drop | Sfx::Scribble => self.last_foley = Some(now),
            Sfx::Bubble(_) => { self.last_bubble = Some(now); self.last = Some(now); }
            _ => self.last = Some(now),
        }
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
            // quiet already: the loudest sample stays under -12 dBFS (the owner's noot ships exactly as he recorded it, Nader 2026-11-30)
            let peak = wav[r].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 500 && (peak < 8200 || name == "penguin_noot"), "{name} peak {peak}");
        }
        assert!(total < 900_000, "sounds weigh {total} bytes");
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
        let used: Vec<Clip> = [Frog, Cricket, Lizard, Penguin].iter().flat_map(|&s| [Sfx::Voice, Sfx::Step, Sfx::Pickup, Sfx::Drop, Sfx::Scribble, Sfx::Jump, Sfx::Land,
            Sfx::Eat(EatKind::Tongue), Sfx::Eat(EatKind::Bite), Sfx::Eat(EatKind::Nibble), Sfx::Eat(EatKind::Swallow),
            Sfx::React(Feel::Happy), Sfx::React(Feel::Annoyed), Sfx::React(Feel::Angry), Sfx::React(Feel::Dizzy)].into_iter().filter_map(move |f| clip_for(f, s))).collect();
        for (c, name, _) in CLIPS { assert!(used.contains(&c), "{name} is never played"); }
    }

    /// Only the two leaping animals make a push-off and a touch-down sound, each its own; a hop sound never cuts a call that is still sounding.
    #[test]
    fn only_the_frog_and_the_cricket_jump_and_land_with_a_sound() {
        use Species::*;
        for (sp, j, l) in [(Frog, Clip::FrogJump, Clip::FrogLand), (Cricket, Clip::CricketJump, Clip::CricketLand)] {
            assert_eq!((clip_for(Sfx::Jump, sp), clip_for(Sfx::Land, sp)), (Some(j), Some(l)));
        }
        for sp in [Lizard, Penguin] { assert!(clip_for(Sfx::Jump, sp).is_none() && clip_for(Sfx::Land, sp).is_none(), "{sp:?} does not leap"); }
        let at = |ms: u64| { static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new(); *T0.get_or_init(Instant::now) + Duration::from_millis(ms) };
        assert!(allowed(Sfx::Jump, at(5000), None, None));
        assert!(!allowed(Sfx::Jump, at(5300), Some(at(5000)), None), "a call (or a bite) is still sounding: the hop waits");
        assert!(allowed(Sfx::Land, at(5800), Some(at(5000)), Some(at(5400))), "a landing 400 ms after the jump plays");
        assert!(!allowed(Sfx::Land, at(5500), None, Some(at(5400))), "never twice within 150 ms");
    }

    /// One voice per animal (Nader 2026-11-30): every feeling and every bubble plays the animal's own plain call.
    #[test]
    fn every_mood_and_bubble_uses_the_animals_one_voice() {
        use Species::*;
        for sp in [Frog, Cricket, Lizard, Penguin] {
            for f in [Feel::Content, Feel::Happy, Feel::Annoyed, Feel::Angry, Feel::Dizzy] {
                assert_eq!(clip_for(Sfx::React(f), sp), clip_for(Sfx::Voice, sp), "{sp:?} {f:?}");
                assert_eq!(clip_for(Sfx::Bubble(f), sp), clip_for(Sfx::Voice, sp), "{sp:?} bubble {f:?}");
            }
        }
        // the penguin's voice is the owner's own "noot"
        assert_eq!(clip_for(Sfx::Voice, Penguin), Some(Clip::PenguinNoot));
        assert!(CLIPS.iter().any(|c| c.1 == "penguin_noot") && !CLIPS.iter().any(|c| c.1.contains("squawk")));
    }

    /// The marker's squeak is the same real recording for every animal, never talks over a call that is sounding, and holds a bubble's call back.
    #[test]
    fn the_marker_squeak_waits_for_calls_and_holds_bubbles_back() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        for sp in [Species::Frog, Species::Cricket, Species::Lizard, Species::Penguin] { assert_eq!(clip_for(Sfx::Scribble, sp), Some(Clip::MarkerScribble)); }
        assert!(!allowed(Sfx::Scribble, at(300), Some(at(0)), None), "a call 0.3 s ago is still sounding");
        assert!(allowed(Sfx::Scribble, at(700), Some(at(0)), None) && allowed(Sfx::Scribble, at(10), None, None));
        let mut a = Audio::new();
        assert!(a.may_play(Sfx::Scribble, at(0)));
        a.note(Sfx::Scribble, at(0));
        assert!(!a.may_play(Sfx::Bubble(Feel::Content), at(500)), "a bubble's call would cut the squeak: it waits");
        assert!(a.may_play(Sfx::Voice, at(500)) && a.may_play(Sfx::Scribble, at(1100)), "a scribble does not silence the voice, and goes on");
    }

    /// A bubble's call waits three seconds after the last one, and a reaction call 1 s after any call (so it wins over the bubble that follows it).
    #[test]
    fn bubble_sounds_are_rate_limited() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert!(bubble_gap_ok(at(0), None, None));
        assert!(!bubble_gap_ok(at(2900), Some(at(0)), None) && bubble_gap_ok(at(3000), Some(at(0)), None));
        let b = Sfx::Bubble(Feel::Content);
        assert!(!allowed(b, at(400), Some(at(0)), None), "a bubble right after a reaction call is dropped");
        assert!(allowed(b, at(1200), Some(at(0)), None));
        // sound off / volume 0 plays nothing and builds nothing
        let mut a = Audio::new();
        a.play(b, Species::Frog, 0, t0);
        assert!(a.cache.iter().all(Option::is_none) && a.last_bubble.is_none());
    }

    /// A shake is seen under a second after the pick-up rustle: the dizzy call must still be heard (foley never holds a call back),
    /// while the bubble's own call waits for the rustle and for the call before it.
    #[test]
    fn the_dizzy_call_is_heard_right_after_the_pickup_rustle() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut a = Audio::new();
        assert!(a.may_play(Sfx::Pickup, at(0)));
        a.note(Sfx::Pickup, at(0));
        assert!(a.may_play(Sfx::React(Feel::Dizzy), at(800)), "the dizzy call was dropped after the rustle");
        assert!(!a.may_play(Sfx::Bubble(Feel::Content), at(800)), "a bubble call must not cut the rustle");
        a.note(Sfx::React(Feel::Dizzy), at(800));
        assert!(!a.may_play(Sfx::Bubble(Feel::Dizzy), at(1000)), "the bubble that comes with the call is dropped, the call wins");
        assert!(a.may_play(Sfx::Bubble(Feel::Dizzy), at(3900)) && a.may_play(Sfx::Pickup, at(1000)) && a.may_play(Sfx::Drop, at(1000)));
        // two calls less than a second apart: the second is dropped
        assert!(!a.may_play(Sfx::React(Feel::Angry), at(1300)) && a.may_play(Sfx::React(Feel::Angry), at(1900)));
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
