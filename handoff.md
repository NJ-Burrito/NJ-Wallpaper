# goals

NJ-Wallpaper: a very light Rust live wallpaper for Windows, built for Nader's laptop
(i5-1334U, Iris Xe, 1920×1200 @125 %, Windows 26H2).
- One self-installing `NJ-Wallpaper.exe`, a tray icon, the NJ family look, Arabic and English.
- On screen: only the wallpaper layer behind the icons, plus a desktop pet (pretend-only).
- Wallpapers are **never generated**: they come from online sources or Nader's own files (Nader 2026-11-29).
- Pets by season: frog = spring, cricket = summer, lizard = autumn, penguin = winter; `pet.kind = Auto` follows the month.

Specs, in order: `docs/superpowers/specs/2026-11-29-nj-wallpaper-design.md`, `…-frog-pet-design.md`
(decisions table revised this session), `…-settings-ux-brief.md`, `docs/research/2026-11-29-wallpaper-sources.md`,
`measurements/2026-11-29-phase1.md`.

## current state

- **Repo:** branch `main`. 39 tests pass, release build clean, anti-sabotage `PASS: 0 open, 1 accepted`.
- ✅ **Settings window built and merged** (`src/settings/`, WebView2 via `wry`): screen tabs, library grid with
  thumbnails, Add files, Change folder, Fit, Quality, Pause, auto-pause, autostart, language, pet section
  (on/off, species, bubbles, hunt). Online tab: Wallhaven (SFW, verified with a real download), NASA APOD,
  link cards for animated sites. Screenshots: `measurements/ui/`.
- ✅ **Four pets in the app**, drawn as stacked ellipses in a top-down view, with real leap physics
  (`src/pet/brain.rs`: 45° ballistic leap, crouch, landing squash; lizard scurries; penguin waddles).
- 🟡 **Pet artwork is being replaced.** Nader rejected the in-app look (2/10) and a glossy kawaii redraw (2/10),
  then **approved the painted style** ("i love it", after his Abi Toads example) and asked for more refinement:
  shadows, outlines, contrast, strokes on shapes.
  The direction lives in `docs/art/painted-pets-preview.html` (also on the Desktop as
  `NJ-Wallpaper-pet-styles.html`): lumpy gumdrop bodies, tiny wide-set eyes, glowing belly, wobbly two-weight
  ink line, form shadow + rim light + grain on every shape, front / side / back views per animal.
  The refined version was shown; **his verdict on it is not in yet**.
- **Not verified:** NASA tab with real images (NASA's API returned a placeholder), the folder dialog, real
  drag-and-drop, the Quit button, the pets and the settings window on the live desktop.
- **Exe copies:** `Desktop\NJ-Wallpaper.exe` is this session's build (settings + four pets, old pet art).
  The installed copy in `%LOCALAPPDATA%\NJ-Wallpaper` is still the earlier frog build.
- **Running:** one `NJ-Wallpaper.exe` (installed copy, PID 43648 at 20:00), not started by any session here.
  Leave it alone.
- Not registered with nj-rank: not client work.

## files in flight

None mid-edit.

## changed

This session: `src/config.rs` (`PetKind`, `NJW_CONFIG`, `online`, `window`), `src/main.rs` (`NJW_DEV`, settings
branch), `src/pet/{brain,draw,host}.rs` (species, gaits, new drawing), `src/pet_checks.rs`, `src/tray.rs`
(Desktop pet submenu), `src/app.rs`, `src/settings/**` (new), `Cargo.toml` (`wry`, `tao`, `serde_json`),
`README.md`, the pet spec, `docs/art/painted-pets-preview.html`, `measurements/ui/*.png`.

## failed attempts

- **Pet art:** (1) flat ellipse stacks in a top-down view: 2/10. (2) Glossy kawaii vector with big eyes and
  thick outlines: 2/10. What worked: painterly, lumpy, tiny eyes, muted colours. Do not go back to clean
  geometric vector shapes.
- Never copy a specific existing character or wallpaper; mimic the concept only (Nader agreed).
- A bash heredoc holding Python with quotes breaks quoting, twice this session: write the script or the file
  with the Write tool, then run or copy it.
- `ID2D1Factory1::CreatePathGeometry` returns `ID2D1PathGeometry1` in windows 0.58.
- Running a build from outside the install folder self-installs and stops the running copy: always set
  `NJW_DEV=1` and `NJW_CONFIG=<scratch file>` for dev runs.
- NASA APOD list requests returned one placeholder logo for every item on 2026-11-29.
- Earlier notes still valid: `FindWindowW(string, IntPtr.Zero)` from PowerShell; D3D11 WARP + VIDEO_SUPPORT
  fails; Media Engine needs a DXGI manager; per-monitor DPI awareness or the swapchain is blurry.

## next step

1. **Get Nader's verdict on the refined painted pets** (`Desktop\NJ-Wallpaper-pet-styles.html`), then build
   that art into the app. Plan: render each animal's front / side / back views from the SVG to transparent
   PNG sprites at build time (headless Edge or resvg), embed them, and draw them with Direct2D bitmaps in
   `src/pet/draw.rs` (pick the view from the heading, mirror the side view, keep squash, lift and shadow from
   the brain). The ellipse tables in `draw.rs` go away. Update `render_preview` and its pixel check.
2. **Install and watch it live:** Nader double-clicks `Desktop\NJ-Wallpaper.exe` (it replaces the running
   copy), opens Settings from the tray, and tries: pick a wallpaper, Add files, Wallhaven "Use", the pet picker.
3. **RAM budget** (still open from before): the frog costs +24 MB against a +10 MB budget. The bench
   (`tools/bench-frog.ps1`) could not run because Nader's own instance was up. Once it is closed: bisect
   (still copy, icon thread, Painter), fix, re-run, update `measurements/2026-11-29-phase1.md`.
4. Re-check the NASA tab when the API serves real items; make the remaining pet lines less frog-only
   ("Cosy pond…", "not a fly").
