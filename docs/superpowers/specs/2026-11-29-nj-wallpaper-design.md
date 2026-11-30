# NJ-Wallpaper — design

Author: Nader Alzghoul · 2026-11-29 · status: approved by Nader 2026-11-29

## Intent and the why

A Windows live-wallpaper tool in the spirit of Wallpaper Engine, built in Rust, that stays
very light on a laptop with no discrete GPU (target machine: i5-1334U, Intel Iris Xe,
1920×1200 @ 60 Hz, 23.7 GB RAM, plus a USB second monitor). Smooth animated wallpapers at
good quality, interaction, and desktop widgets, all optional.

## Goals

- Still images (jpg/png) and animated wallpapers: video (mp4/webm), GIF / animated WebP,
  generated scenes.
- Quality presets the user picks: **Low** (30 fps, 720p render), **Balanced** (30 fps,
  native), **High** (60 fps, native); plus "pause animation" (still frame).
- Per-monitor wallpaper (each screen its own).
- Interactions, each with its own on/off: mouse parallax, click/hover effects,
  audio-reactive (system output audio and volume level).
- Widgets, each optional: clock + date (Arabic and English digits), weather, CPU / RAM /
  battery, time-of-day wallpaper switching, break reminder (start time + duration),
  normal timer, digital pet.
- Pet: **a cute frog** (Nader 2026-11-29: frog, never a penguin). Hops along screen edges,
  has needs (hunger/mood), and its mood changes through the day
  (confirmed: e.g. sleepy morning, active midday, tired night).
- **UX is a first-class deliverable** (Nader 2026-11-29: "work hard on its UX design"):
  the settings window, tray menu, widgets and the frog each get a designed spec
  (layout sketch, states, motion timings, empty/error states) before their code, and a
  UX review against `nj-ui-motion-laws` / `nj-interface-polish` at the end of each phase.
- Pause on battery: an option, **off by default** (Nader 2026-11-29).

## Non-goals (v1)

- No Steam Workshop / online wallpaper store, no wallpaper editor.
- No HTML/web wallpapers (rejected approach B).
- No macOS/Linux.

## Anti-goals (a failure even if it works)

- Noticeable battery drain or fan noise at idle.
- Stutter in front-most apps because the wallpaper competes for the GPU/CPU.
- Breaking the desktop: icons hidden, explorer crash, wallpaper left black after exit.

## Budgets (measured on the target machine, 1080p class, every phase)

| Content              | CPU (app + dwm over idle) | RAM (working set) |
|----------------------|---------------------------|-------------------|
| Still image / paused | ~0 %                      | ≤ 45 MB           |
| Video, Low/Balanced  | ≤ 2 %                     | ≤ 170 MB          |
| Video, High (60 fps) | ≤ 3 %                     | ≤ 170 MB          |

Revised 2026-11-29 from the spike (`measurements/2026-11-29-spike.md`): hardware video
costs ~157 MB (decoder surfaces live in shared RAM on an iGPU); Nader accepted ~160 MB for
video in exchange for < 1 % CPU. Original 60 MB budget superseded.

No-GPU fallback (WARP + software decode): runs, Low preset, measured and reported, not promised.

## Approaches

| | A. Fully native (**picked**) | B. Built-in web page (WebView2) | C. Native + web widgets |
|---|---|---|---|
| RAM | ~30–60 MB | ~120–200 MB | ~100–150 MB |
| CPU | ~1–3 % | ~3–8 % | ~2–5 % |
| No-GPU machine | WARP fallback | heavy | mixed |
| Widget speed of build | slower | fastest | fast |

Nader picked **A** (2026-11-29): only it meets "very light" and "runs without a GPU".

## How (decided)

- **Language:** Rust (toolchain on machine: rustc/cargo 1.100.0).
- **Rendering:** Direct3D 11 via the `windows` crate (Nader 2026-11-29, replaces wgpu: same
  device as the video path, no interop). Fallback device = WARP when no hardware adapter.
- **Desktop layer:** after Progman `0x052C`, Windows 26H2 puts a `WorkerW` **inside
  Progman** (spike-verified); older builds use a top-level WorkerW after the one holding
  `SHELLDLL_DefView`. Support both. One child window per monitor, per-monitor DPI aware;
  restore the normal wallpaper on exit/crash.
- **Video:** Media Foundation **Media Engine** in frame-server mode with a DXGI device
  manager (hardware decode + colour conversion on the Iris Xe), `TransferVideoFrame` into
  the swapchain. Fallback (WARP): Source Reader software decode to RGB32 → texture upload.
- **GIF/WebP:** `image` crate, frames decoded once and cached at render resolution.
- **Scenes:** small HLSL shaders + CPU-light particle systems (built-in set: particles,
  rain, gradient drift).
- **Auto-pause:** full-screen app in foreground, wallpaper fully covered, on battery
  (option), session locked.
- **Audio-reactive:** WASAPI loopback capture of the default output, FFT bands + volume.
- **Widgets/pet:** drawn with Direct2D + DirectWrite on the same D3D11 surface (Arabic
  shaping and Thmanyah handled by Windows), so no extra windows. A window behind the icons
  gets no mouse input: interaction uses Raw Input (`RIDEV_INPUTSINK`) for cursor position
  and clicks.
- **Settings UI:** tray icon in the wallpaper process; the settings window is a separate
  process (`nj-wallpaper.exe --settings`) showing a **WebView2** page (`wry`), because Nader
  chose an Arabic + English switch (2026-11-29) and egui cannot shape Arabic. It costs memory
  only while open. The two processes talk through `config.toml` (the wallpaper watches it).
  UX brief: `docs/superpowers/specs/2026-11-29-settings-ux-brief.md`.
- **Config:** one `config.toml` in `%APPDATA%\NJ-Wallpaper\`.
- **Weather:** Open-Meteo (free, no key), city chosen by the user, refresh 30 min.

## Phases (Nader approved this order)

1. Core: desktop layer, per-monitor, still + video, presets, auto-pause, tray + settings.
2. GIF/WebP, generated scenes, mouse parallax, click/hover effects.
3. Widgets: clock/date, CPU/RAM/battery, break reminder, timer, time-of-day switching.
4. Audio-reactive (system sound + volume), weather.
5. Digital pet (edges walk, needs, daily mood).

Each phase ends with: build, unit tests, a measured CPU/RAM run per preset (script
`tools/measure.ps1`, output saved as a file under `measurements/`), item-by-item review.

## Left to the builder (Claude's calls, correctable)

- Crate choices beyond those named; module layout.
- Exact effect visuals for click/hover and scenes.
- Pet art: simple vector/pixel sprite drawn in code for v1.
- Font for widgets: **Thmanyah** (house rule), loaded from the local font install, never
  bundled in a public release.
- Project location `Desktop\NJ-Wallpaper`, own git repo; a personal project, so no work-tracker task.
