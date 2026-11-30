# Sound effects: sources and credits

Real recordings only, none synthesized. Every clip is trimmed, mono, 16-bit PCM WAV, 22050 Hz, 8 ms fade-in, 10 ms fade-out, peak normalised to -16 dBFS. Sources were the sites' MP3/OGG previews (BigSoundBank, Freesound HQ preview) or the original OGA (Wikimedia Commons). The licence was read on each item's own page.

No clip needs a credit line any more (every source is CC0 or public domain; the CC BY 4.0 penguin squawk was replaced by the owner's own recording).

| file | what it is | source page | author / uploader | licence | ffmpeg command (trim start-end s, then normalise) |
|---|---|---|---|---|---|
| frog_croak.wav | 0.670 | -16.0 | 5223 | yes |
| frog_snap.wav | A single tongue click/smack ("15 clicks of the tongue") | https://bigsoundbank.com/tongue-clicks-s1038.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/1038.mp3 -af "atrim=start=0.82:end=0.97,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.14:d=0.010,volume=-16.0dB" -ac 1 -ar 22050 -sample_fmt s16 frog_snap.wav` (trim 0.82-0.97 s of the source) |
| cricket_chirp.wav | Three chirps of a field cricket | https://bigsoundbank.com/field-cricket-s1020.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/1020.mp3 -af "atrim=start=0.17:end=1.12,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.94:d=0.010,volume=-13.1dB" -ac 1 -ar 22050 -sample_fmt s16 cricket_chirp.wav` (trim 0.17-1.12 s of the source) |
| lizard_scuttle.wav | Small animal (rat/bandicoot/toad) scurrying through dry leaves, used for the lizard scuttle | https://freesound.org/people/Yin_Yang_Jake007/sounds/415203/ | Yin_Yang_Jake007 (Freesound) | CC0 1.0 - https://creativecommons.org/publicdomain/zero/1.0/ | `ffmpeg -i fs/415203.mp3 -af "atrim=start=0.58:end=1.20,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.61:d=0.010,volume=-10.4dB" -ac 1 -ar 22050 -sample_fmt s16 lizard_scuttle.wav` (trim 0.58-1.20 s of the source) |
| lizard_hiss.wav | Short hiss of a real snake (Mexican black kingsnake), used for the small-reptile hiss; no gecko hiss was found under an acceptable licence | https://freesound.org/people/TheKingOfGeeks360/sounds/846337/ | TheKingOfGeeks360 (Freesound) | CC0 1.0 - https://creativecommons.org/publicdomain/zero/1.0/ | `ffmpeg -i fs/846337.mp3 -af "atrim=start=0.05:end=0.34,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.28:d=0.010,volume=14.1dB" -ac 1 -ar 22050 -sample_fmt s16 lizard_hiss.wav` (trim 0.05-0.34 s of the source) |
| penguin_flap.wav | Bird wings taking flight, wing-flutter foley, used for the flipper flap | https://bigsoundbank.com/flight-bird-2-s2892.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/2892.mp3 -af "atrim=start=0.30:end=0.98,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.67:d=0.010,volume=-15.9dB" -ac 1 -ar 22050 -sample_fmt s16 penguin_flap.wav` (trim 0.30-0.98 s of the source) |
| eat_crunch.wav | One crisp bite of a rusk ("Eat a rusk") | https://bigsoundbank.com/eat-a-rusk-s0407.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/0407.mp3 -af "atrim=start=0.25:end=0.58,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.32:d=0.010,volume=-12.7dB" -ac 1 -ar 22050 -sample_fmt s16 eat_crunch.wav` (trim 0.25-0.58 s of the source) |
| eat_nibble.wav | A pet rat nibbling cereal, two small bites (real recording) | https://bigsoundbank.com/rat-nibbling-s0185.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/0185.mp3 -af "atrim=start=7.43:end=7.90,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.46:d=0.010,volume=-12.9dB" -ac 1 -ar 22050 -sample_fmt s16 eat_nibble.wav` (trim 7.43-7.90 s of the source) |
| eat_gulp.wav | A low throat/mouth swallow noise from "Mouth noises" (chosen from the spectrum, not confirmed by ear) | https://bigsoundbank.com/mouth-noises-1-s0352.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/0352.mp3 -af "atrim=start=3.40:end=3.88,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.47:d=0.010,volume=-1.4dB" -ac 1 -ar 22050 -sample_fmt s16 eat_gulp.wav` (trim 3.40-3.88 s of the source) |
| pickup.wav | Soft synthetic-fabric rub (a coat), used as the lift rustle | https://bigsoundbank.com/synthetic-coat-rubbed-s1104.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/1104.mp3 -af "atrim=start=5.82:end=6.26,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.43:d=0.010,volume=-8.8dB" -ac 1 -ar 22050 -sample_fmt s16 pickup.wav` (trim 5.82-6.26 s of the source) |
| drop.wav | Soft landing of a human jump on grass, used as the soft thud | https://bigsoundbank.com/jumping-on-grass-1-s1839.html | Joseph SARDIN (BigSoundBank) | CC0 1.0 (public domain) - https://bigsoundbank.com/licenses.html | `ffmpeg -i bsb/1839.mp3 -af "atrim=start=0.84:end=1.20,asetpts=PTS-STARTPTS,afade=t=in:d=0.008,afade=t=out:st=0.35:d=0.010,volume=-16.0dB" -ac 1 -ar 22050 -sample_fmt s16 drop.wav` (trim 0.84-1.20 s of the source) |
| penguin_noot.wav | The penguin's voice: the owner's own 'noot' recording, converted only (not heard, judged or analysed by the build crew); only silence at the two ends was cut | (not published; the source mp3 is kept out of the repo) | Nader Alzghoul (the owner) | recorded by Nader Alzghoul (the owner); released with the project | `ffmpeg -i noot.mp3 -af "silenceremove=start_periods=1:start_threshold=-50dB,areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse" -ac 1 -ar 22050 -sample_fmt s16 t.wav`, then `-af "afade=t=in:d=0.008,afade=t=out:st=0.7525:d=0.010,volume=-6.4dB"` (peak -16 dBFS) |
| frog_happy.wav | 0.809 | -16.0 | 5199 | yes |
| frog_annoyed.wav | 0.341 | -16.0 | 5174 | yes |
| frog_angry.wav | 0.622 | -16.0 | 5179 | yes |
| frog_dizzy.wav | 0.946 | -16.0 | 5180 | yes |
| lizard_happy.wav | 0.690 | -16.0 | 5207 | yes |
| lizard_annoyed.wav | 0.612 | -16.0 | 5216 | yes |
| lizard_angry.wav | 0.770 | -16.0 | 5223 | yes |
| lizard_dizzy.wav | 0.920 | -16.0 | 5185 | yes |
| penguin_happy.wav | 0.310 | -16.0 | 5221 | yes |
| penguin_annoyed.wav | 0.847 | -16.0 | 5216 | yes |
| penguin_angry.wav | 0.580 | -16.0 | 5192 | yes |
| penguin_dizzy.wav | 0.660 | -16.0 | 5211 | yes |
| cricket_happy.wav | 0.870 | -16.0 | 5165 | yes |
| cricket_annoyed.wav | 0.800 | -16.0 | 5164 | yes |
| cricket_angry.wav | 0.706 | -16.0 | 5203 | yes |
| cricket_dizzy.wav | 0.740 | -16.0 | 5187 | yes |


Not sourced: none missing. Caveats: nothing here was heard by the build crew (no listening tool): clips were chosen by envelope, duration and spectrum, so Nader's ear decides. The four penguin reaction clips are all trims of one noisy Humboldt colony recording (wind, people talking in the background); cleaner CC BY 4.0 alternatives exist (Freesound 753153, 545415) and need a credit line if adopted. lizard_hiss is a snake (it stays the lizard's plain click voice); lizard_scuttle and eat_gulp were picked from envelopes and spectrograms. frog_snap is a human tongue click (no better CC0 frog tongue sound found). The four *_dizzy clips carry a mild ffmpeg vibrato; reaction clips marked 'played x% faster/slower' were resampled (pitch by resampling).
