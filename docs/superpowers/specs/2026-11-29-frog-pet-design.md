# Frog pet on the desktop layer — design

Author: Nader Alzghoul · 2026-11-29 · status: decided in conversation (answers below), build next.

## What Nader asked (verbatim intent)
"No widget… only on desktop layer back layer a frog pet that can interact with your files on
screen and trash bin and other types of folders, funny thing."

## Decisions (Nader, 2026-11-29)
| Question | Answer |
|---|---|
| Real file changes? | **Pretend only.** The frog never writes, moves, renames or deletes anything. |
| Antics | Recycle Bin antics · tongue-snatch files · folder visits · reacts to you · **tries to eat your cursor when hungry** |
| Frognaming ("This PC" → "ThisFrog") | **Speech bubbles only** (the label stays as it is) |
| Mood | Follows the time of day (sleepy morning, active midday, tired night); sleeps when the wallpaper is paused |
| Look (revised 2026-11-29, evening) | **Angled god view** (camera above, looking down), not a front view. The frog is **fat, big and orange, with cute rump cheeks**. This replaces "same character as the app icon" and "never a penguin". |
| Seasons (2026-11-29, evening) | One animal per season: **frog = spring** (Mar–May), **cricket = summer** (Jun–Aug), **lizard = autumn** (Sep–Nov), **penguin = winter** (Dec–Feb). `pet.kind = Auto` follows the month; the tray and the settings window can pick any of them. |
| Movement (2026-11-29, evening) | **Real frog physics**: sit, crouch, leap at 45° on a ballistic arc (range d: apex d/4, air time √(2d/g), g = 900 units/s²), land with a squash, pause. The cricket leaps the same way but further; the lizard runs in bursts and freezes; the penguin waddles. |
| HUD widget | Removed; the frog on the wallpaper layer is the only on-screen presence |

## Where it lives
Drawn into the wallpaper surface (behind the icons). Icons and their labels always draw over it:
it peeks out from under files, sits beside them and hops between them.

## Behaviours (each a state in a small state machine; one at a time)
- **Idle / wander:** blinks, looks around, short hops between free spots on the primary screen.
- **Recycle Bin:** hops to the bin; when it is **empty** it naps in it; when it is **full** it digs
  (bubbles: "So much junk!"); when the bin becomes empty while watching, it pops out surprised.
  Fullness via `SHQueryRecycleBinW`.
- **Tongue-snatch:** flicks its tongue at a file icon, "gulp" and a burp bubble with the type
  ("crunchy .pdf", "spicy .exe"); the icon is untouched.
- **Folder visit:** hops to a folder, peeks behind it, comes out with a bubble about its name
  (Downloads: "So messy!", Desktop folder: "Turtles all the way down").
- **Frognaming bubble:** stands under an icon: "I'll call you **ThisFrog**" (This PC), "Frog Pond"
  (Recycle Bin), generic rule for others (replace or append "Frog", e.g. "Reports" → "Repfrogs").
- **Reacts to you:** eyes follow the cursor when it is on the desktop; click = jump + croak;
  double-click = drop a fly, the frog eats it (hunger resets).
- **Hungry → cursor hunt:** hunger rises over ~20 min; when hungry and the cursor rests on the
  desktop, it creeps toward it and flicks its tongue at it ("Missed!" / "Gulp… not a fly").
  The real cursor is never hidden or moved.
- **Mood by time:** 06–10 sleepy (slow, yawns), 10–18 active (hops more), 18–23 tired (nightcap),
  23–06 asleep with "z z" (wakes on a click, grumbles, sleeps again).
- **Sleeps** whenever the wallpaper is auto-paused (window covers the desktop, locked, battery
  option): no frames are drawn, 0 % CPU.

## How (builder decisions, correctable)
- **Icon map:** desktop `IFolderView` via `IShellWindows::FindWindowSW(CSIDL_DESKTOP)` →
  `IShellBrowser` → `QueryActiveShellView`; `Items(SVGIO_ALLVIEW)` + `GetItemPosition`;
  item kind from `SFGAO_FOLDER`, extension, and the known CLSIDs (Recycle Bin
  `{645FF040-5081-101B-9F08-00AA002F954E}`, This PC `{20D04FE0-3AEA-1069-A2D8-08002B30309D}`).
  Refreshed every 5 s and after explorer restarts. Read-only COM calls.
- **Drawing:** Direct2D device context on the same D3D11 device, drawn into the backbuffer after
  the wallpaper frame (video) or after a cached copy of the still. Frog drawn as vector shapes
  (as in the icon), so it is sharp at any DPI; bubbles via DirectWrite, Thmanyah Sans, AR/EN by
  the language setting.
- **Input (as built):** clicks are polled with `GetAsyncKeyState` once per pet frame, cursor with
  `GetCursorPos`; the frog reacts only while the desktop itself is the foreground window. Raw Input
  was dropped: `RIDEV_INPUTSINK` wakes the loop on every mouse move system-wide, which breaks the
  "asleep = 0 % CPU" budget. Cost: a tap shorter than one pet frame (100 ms when calm) can be missed.
- **Icon map (as built):** refreshed on a background thread every 5 s (one refresh ≈ 50 ms of
  cross-process calls, measured), and only while the frog is awake.
- **Frame rate:** pet frames at the quality fps (30 / 60); when only a still wallpaper and the
  frog is asleep or idle-still, drop to 10 fps; 0 fps when paused.
- **Settings:** "Frog pet" on/off, "Speech bubbles" on/off, "Hunts the cursor" on/off.

## Artwork (Nader, 2026-11-29 late evening; replaces the ellipse drawing described below)
- Nader rated the ellipse drawing and a glossy kawaii redraw 2/10, then approved a **painted** look after his
  own example (lumpy bodies, tiny wide-set eyes, firm wobbly ink line, soft form shadow and rim light), asked
  for **less grain and cleaner colour**, the camera **from above**, the frog's rump cheeks **barely hinted**,
  and the **penguin standing upright and wiggling as it walks**.
- One art source: `assets/pets/pets.html`. `tools/make-sprites.ps1` renders it with headless Edge into
  `assets/pets/<animal>.png`: animals seen from above = 8 headings (lit from the top left) by 3 rows (rest,
  moving, eyes closed); penguin = front / side / back by 2 rows (eyes open, closed).
- `src/pet/draw.rs` picks the nearest heading, turns the sprite the last few degrees, and keeps the brain's
  squash, lift and shadow. Only the animal on screen is decoded.
- Given up with sprites: pupils no longer follow the cursor, and the night cap is not drawn.
- Never copy an existing character or wallpaper; mimic the idea only.

## The four animals (first version, 2026-11-29 evening; the drawing part is superseded above)
- **One table of parts per animal** in `src/pet/draw.rs`: flat ellipses at a forward, sideways and height
  position. Each frame they are turned to the heading, flattened by the camera tilt, pushed up the
  screen by their height and drawn back to front. So any heading comes from one table, and the rump
  cheeks show from behind while the pupils only show from the front and the sides.
- **Sizes live in one place**, `Species::body` in `src/pet/brain.rs` (half-width, head height, gait). The
  screen clamp, the click hit box, the bubble anchor and the tests all read it.
- **Words:** each animal has its own sound and its own names for This PC and the Recycle Bin. Still
  frog-flavoured for every animal: "Cosy pond…", "Nice pond!", "Gulp… not a fly", and the fly it eats.

## Gates
- `pet` module has **no filesystem or registry writes** (unit test greps its own source for
  `fs::write|remove|rename|create|Reg` and fails on a hit).
- Budgets (measured with `tools/measure.ps1`): still wallpaper + active frog ≤ 3 % CPU, +≤ 10 MB
  RAM over the still baseline; asleep/paused = the paused baseline.
- Pure tests: mood by hour, Frognaming rule, behaviour picker (bin empty/full, hunger threshold),
  hop path stays inside the monitor.

## Pets v2 (Nader, 2026-11-30): own diets, real gaits, sound, hand-held
- **Diets:** frog = tongue-flick (a fly), lizard = lunge-bite (a beetle), cricket = nibbles a leaf (crumbs, no tongue), penguin = beak dip, head toss and swallow (a fish). `Species::eat_kind`, `eat_len`; every line is per animal (`line(l, ar, species)`); a test fails if a non-frog line mentions pond, fly, frog or tongue.
- **Gaits** (one pose per sheet row, `LAYOUT` in `pets.html` = `art()` in `draw.rs`, checked by a size test): frog crouch (eased anticipation), launch, air, land (reaching forelegs, damped squash); lizard four-phase diagonal gait, S-curve body, tail a beat late, bursts that start fast and stop soft; cricket tripod walk for short trips, hind-leg jump for long; penguin waddle (roll, flippers swap), flap, dip/toss, belly slide, dangle.
- **Eyes** are empty sockets in the art; pupils and closed lids are drawn live (they follow the cursor). The night cap is drawn live. The ground shadow is a body-shaped ellipse turned with the animal.
- **Sound:** 12 real recordings (`assets/pets/sfx/`, credits in `CREDITS.md`), `PlaySoundW` from memory, volume applied to a copy of the samples. The brain only emits `Sfx`; the host plays them.
- **Mouse:** polled; a press on the pet's own pixels (mask of the sprite alpha) and not on an icon is held back: quick release = click (jump), move or hold = pick-up (dangles, falls, lands, resumes). Explorer still gets the press, so its selection rectangle may show while dragging (known limit).
- **Settings:** size, energy, count (1-3), eat and talk frequency, sleep at night, taskbar line, ignore the mouse, sound, volume (`PetCfg`, all with serde defaults).
