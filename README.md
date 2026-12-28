# NJ-Wallpaper

<p align="center"><img src="assets/hero.gif" width="960" alt="I live behind your icons: a frog lands on the back of the screen, seen from underneath, behind the desktop icons; then the app's real pet, seen from above on the wallpaper, jumps to the Holiday folder and calls it HolidayFrog while the folder keeps its name."></p>

<p align="center"><a href="https://nj-burrito.github.io/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/nj-signature-dark.gif">
  <img src="assets/nj-signature-light.gif" alt="Nader Alzghoul's signature" width="360">
</picture></a></p>

<p align="center"><img src="assets/logo-256.png" width="72" alt="NJ-Wallpaper logo"><br><b>A light live wallpaper for Windows, with a small pet that lives on it and only pretends.</b><br>
Free and open source (MIT) · by Nader Alzghoul (NJ-Burrito) · <a href="https://nj-burrito.github.io/NJ-Wallpaper/">website</a></p>

<p align="center">
  <a href="https://nj-burrito.github.io/NJ-Wallpaper/"><img src="https://img.shields.io/badge/website-nj--burrito.github.io%2FNJ--Wallpaper-FF7A5C?labelColor=08161C" alt="website: nj-burrito.github.io/NJ-Wallpaper"></a>
  <a href="https://github.com/NJ-Burrito/NJ-Wallpaper/releases/latest"><img src="https://img.shields.io/github/v/release/NJ-Burrito/NJ-Wallpaper?label=release&color=FF7A5C&labelColor=08161C" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-FF7A5C?labelColor=08161C" alt="license: MIT"></a>
  <img src="https://img.shields.io/badge/pets-4-FF7A5C?labelColor=08161C" alt="pets: 4">
</p>

<details>
<summary>🏷️ More badges</summary>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-FF7A5C?labelColor=08161C" alt="Windows: 10 | 11">
  <img src="https://img.shields.io/badge/Rust-Direct3D%2011-FF7A5C?labelColor=08161C" alt="Rust: Direct3D 11">
  <a href="https://github.com/NJ-Burrito/NJ-Wallpaper/stargazers"><img src="https://img.shields.io/github/stars/NJ-Burrito/NJ-Wallpaper?style=social" alt="Stars"></a>
</p>

</details>

## ⚡ Install in one line

```powershell
irm https://github.com/NJ-Burrito/NJ-Wallpaper/releases/latest/download/NJ-Wallpaper.exe -OutFile NJ-Wallpaper.exe; Start-Process .\NJ-Wallpaper.exe
```

Or download `NJ-Wallpaper.exe` from the [latest release](https://github.com/NJ-Burrito/NJ-Wallpaper/releases/latest) and double-click it.

- It installs itself to `%LOCALAPPDATA%\NJ-Wallpaper` and starts.
- A newer copy run the same way replaces the installed one.
- To remove it: `NJ-Wallpaper.exe /uninstall` stops it and removes autostart.

## ✨ What it does

| | |
|---|---|
| 🎬 **Wallpaper** | Your video (with its sound, if you want it) or a picture, behind the desktop icons. |
| 🖥️ **Every screen** | Each screen has its own wallpaper, fit (Fill, Fit, Stretch, Center, Tile, Span), zoom, background and sound. |
| 🌍 **Online pictures** | Wallhaven (safe for work), NASA picture of the day, Wikimedia Commons, NASA Image Library, Cleveland Museum of Art (CC0), animated-wallpaper sites, your Wallpaper Engine video subscriptions. Every picture shows its credit and licence. |
| ⏸️ **Playback rules** | When another app plays sound, is focused, maximised or full-screen, on battery, battery saver, or a locked or remote session: keep running, mute, pause or stop. |
| 🐸 **A pet** | Frog in spring, cricket in summer, lizard in autumn, penguin in winter, or the one you pick. Up to three at once. |
| 🛡️ **Pretend-only** | The pet never changes, moves or deletes a file. A test checks this on every release. |

## 🪶 Light on your PC

Measured on an i5-1334U laptop, 29 Nov 2026, with the frog on (`measurements/2026-11-29-phase1.md`):

| Wallpaper | App CPU |
|---|---|
| Video playing | 1.22 % |
| Picture | 0.26 % |
| Paused | 0.00 % |

- Written in **Rust**, talking to Windows directly.
- Hardware video decoding. Falls back to the CPU (WARP) when there is no GPU.
- A paused wallpaper puts the pet to sleep and the app does no work at all.

## 🎛️ The controls

**Tray icon** (in hidden icons):

- **Right-click:** Pause/Resume, Mute, Volume, Next wallpaper, Desktop pet, Playback rules, Quality, Settings, Check for updates, Quit.
- **Left-click:** Settings.

**Settings** has five pages:

| Page | What is in it |
|---|---|
| Library | Your pictures and videos per screen, folders, sort, search, multi-select. Right-click to rename, move, show in Explorer or remove (to the Recycle Bin). |
| Online | The sources above, each with its credit and licence. |
| Playback | Fit, position, zoom, colour or blurred background, sound per screen, the playback rules. |
| Desktop pet | Animal, size, energy, how many (1–3), how often it eats and talks, sound, sleep at night, moods on or off. |
| About & updates | Version, check for updates (also once a day on start, if you want). |

Settings live in `%APPDATA%\NJ-Wallpaper\config.toml`. The app picks up edits within half a second.

## 🐸 Playing with the pet

The pet reacts while the desktop itself is in front (click an empty spot on it).

| You do | The pet does |
|---|---|
| Click it | Jumps and croaks. Three clicks annoy it, five make it angry: it turns its back and keeps away. |
| Double-click an empty spot | Drops food. The pet goes over and eats it. |
| Drag it | It dangles and kicks; let go and it falls and lands with a squash. |
| Shake it | Dizzy, with stars, for a few seconds. |
| Rest the cursor while it is hungry | It creeps up and flicks its tongue at the cursor. |
| Leave it alone | It visits your icons and renames them out loud, in a bubble («ThisFrog»). The real names stay. |

Its day follows your clock:

| Hours | Mood |
|---|---|
| 06–10 | Sleepy |
| 10–18 | Lively |
| 18–23 | Wears a nightcap |
| 23–06 | Goes home and sleeps |

## 🏡 The colony, toys, scribbles and homes

- **Colony:** two or three pets, each with its own name, temper and opinions: friends of different kinds, or a family of one kind. They greet, follow and shoo each other.
- **Games:** the frog tries to pull a folder away and falls on its bottom; the cricket plays and the frog covers its ears; one look from the lizard clears its rock; the penguin misses the ball, chases the cursor and slides home; the cricket jumps at the clock and is always late.
- **Toys:** a ball, a leaf or a snowball, from the tray or Settings. Drag and throw it. Right-click or throw it off-screen to delete it.
- **Scribbles:** a pet takes out a marker and writes on the wallpaper: your file names, the pets it likes or can't stand, its signature. Arabic is written right to left. Nothing is written to a file.
- **Homes:** each pet has one (the penguin an igloo, the frog a lily pad, the lizard a warm rock, the cricket a leaf tent with a quilt) and goes there to sleep.
- **Back to normal** wipes every scribble and toy at once.

Each animal has its own gait, food and words:

| Pet | Moves | Eats |
|---|---|---|
| 🐸 Frog | Crouch, leap, land | Flies, with its tongue |
| 🦗 Cricket | Six-legged walk, hind-leg jump | Leaves, nibbled |
| 🦎 Lizard | Quick runs with freezes | Beetles, in one lunge |
| 🐧 Penguin | Waddle, sometimes a belly slide | Fish, tossed and swallowed |

## 👤 Made by

**Nader Alzghoul** ([NJ-Burrito](https://github.com/NJ-Burrito)), owner and author. QA Automation Engineer in Amman.

[Portfolio](https://nj-burrito.github.io/) · other free tools:
[NJ-Kit](https://github.com/NJ-Burrito/NJ-Kit) ·
[NJ-Sort](https://github.com/NJ-Burrito/NJ-Sort) ·
[QA-Wrap](https://github.com/NJ-Burrito/QA-Wrap) ·
[Business-Wrap](https://github.com/NJ-Burrito/Business-Wrap) ·
[NJ-Flush](https://github.com/NJ-Burrito/NJ-Flush) ·
[Profile-Wrap](https://github.com/NJ-Burrito/Profile-Wrap) ·
[Story-Wrap](https://github.com/NJ-Burrito/Story-Wrap) ·
[NJ-Whip](https://github.com/NJ-Burrito/NJ-Whip) ·
[NJ-Camera](https://github.com/NJ-Burrito/NJ-Camera) ·
[NJ-Font](https://github.com/NJ-Burrito/NJ-Font)

<details>
<summary><b>🔧 Build and test</b></summary>

```
# the pets are 3D models: tools\pets3d\PLAN.md says how to render them again (Blender and Sculta)
cargo build --release                              # target\release\NJ-Wallpaper.exe
cargo test                                         # unit tests, the "frog never writes" gate, frog preview PNG
cargo test live_desktop -- --ignored --nocapture   # prints your real desktop icon map
powershell tools\bench-frog.ps1                    # CPU / RAM with and without the frog
```

The website lives in `docs/` (GitHub Pages). After changing the sprites or the pets' lines, run
`tools/site-sprites.py` and `tools/site-verbs.py` so the site matches the app.

</details>

<details>
<summary><b>⚙️ How it is built</b></summary>

- **Rust**, with the `windows` crate for Win32 and COM.
- **Desktop layer:** a child window inside the desktop's WorkerW; it re-attaches when Explorer restarts.
- **Graphics:** one Direct3D 11 device for all screens: the GPU when there is one, WARP when not.
- **Video:** hardware decoding through Media Foundation's Media Engine; the Source Reader without a GPU.
- **Stills:** decoded by WIC.
- **Pet:** 3D models (`tools/pets3d`), shaped with Sculta, painted and lit in Blender, kept block-compressed on the graphics card and drawn with Direct2D; eyes, cheeks and shadows are drawn live.
- **Speech bubbles:** DirectWrite in NJ Sans (built into the program), Arabic or English.
- **Icon map:** the desktop's own shell view (`IFolderView`), read-only, refreshed every 5 s.
- **Settings:** a WebView2 page in its own short-lived process (`NJ-Wallpaper.exe /settings`).
- **Updates:** the app reads `releases/latest`; when the tag is newer it downloads the release's `NJ-Wallpaper.exe` and runs it.

Specs and measurements: `docs/superpowers/` and `measurements/`.

</details>

<details>
<summary><b>🎵 Credits</b></summary>

- **Sounds:** short real recordings, CC0, from BigSoundBank and Freesound. The penguin's voice, `penguin_noot.wav`, was recorded by Nader Alzghoul and is released with the project. Sources and licences per file: `assets/pets/sfx/CREDITS.md`.
- **The website's pencil:** BigSoundBank "Pencil #1" (CC0).
- **Fonts:** [NJ-Font](https://nj-burrito.github.io/NJ-Font/) (NJ Sans, NJ Serif Display), SIL Open Font License: `assets/fonts/OFL-NJ-Font.txt`.

</details>
