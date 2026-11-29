# goals

NJ-Wallpaper: a very light Rust live wallpaper for Windows, built for Nader's laptop
(i5-1334U, Iris Xe, 1920×1200 @125 %, Windows 26H2).
- One self-installing `NJ-Wallpaper.exe`, a tray icon, the NJ family look, Arabic and English.
- On screen: only the wallpaper layer behind the icons, plus a desktop pet (pretend-only).
- Wallpapers are **never generated**: they come from online sources or Nader's own files (Nader 2026-11-29).
- Pets by season: frog = spring, cricket = summer, lizard = autumn, penguin = winter; `pet.kind = Auto` follows the month.

Specs, in order: `docs/superpowers/specs/2026-11-29-nj-wallpaper-design.md`, `…-frog-pet-design.md`
(read its "Artwork" section first), `…-settings-ux-brief.md`, `docs/research/2026-11-29-wallpaper-sources.md`,
`measurements/2026-11-29-phase1.md`.

## current state

- **Repo:** branch `main`, no remote. 42 tests pass, release build clean. Anti-sabotage: PASS with accepted
  items (two iterator `.skip`, and the deletion of two superseded preview pages).
- ✅ **Settings window** (`src/settings/`, WebView2 via `wry`): screen tabs, library grid, Add files, Change
  folder, Fit, Quality, Pause, auto-pause, autostart, language, pet section. Online tab: Wallhaven (SFW,
  verified with a real download), NASA APOD, Wallpaper Engine (read-only list of his subscribed video
  wallpapers, played in place), link cards for animated sites. Screenshots: `measurements/ui/`.
- ✅ **Pets are painted sprites now.** One art source, `assets/pets/pets.html`; `tools/make-sprites.ps1` renders
  `assets/pets/{frog,cricket,lizard,penguin}.png`; `src/pet/draw.rs` draws them. Frog, cricket and lizard are
  seen from above (8 headings × rest / moving / eyes closed); the penguin stands upright (front / side / back)
  and wiggles as it walks. Movement physics unchanged (`src/pet/brain.rs`).
- **Nader's art decisions (2026-11-29):** painted look approved ("i love it"); less grain and cleaner; camera
  from above; frog rump cheeks barely hinted; penguin stands and wiggles. He has **not yet seen** the last
  version (cheeks toned down, standing penguin) nor any pet moving on the real desktop.
- **Not verified:** everything live on the desktop (pets, settings window, wallpaper switching); the NASA tab
  with real images (NASA's API returned a placeholder); the folder dialog; real drag-and-drop; the Quit button;
  Wallpaper Engine against a real Steam install (**Steam was not found on this machine**; only a fake folder
  was tested).
- **Exe copies:** `Desktop\NJ-Wallpaper.exe` is the current build (2.4 MB). The installed copy in
  `%LOCALAPPDATA%\NJ-Wallpaper` is still the old frog build.
- **Preview for Nader:** `Desktop\NJ-Wallpaper-pet-styles.html` = a copy of `assets/pets/pets.html`.
- **Running:** one `NJ-Wallpaper.exe` (installed copy, PID 43648 at 21:00), not started by any session here.
  Leave it alone.
- Not registered with nj-rank: not client work.

## files in flight

None mid-edit.

## changed

This session: `src/config.rs`, `src/main.rs`, `src/app.rs`, `src/tray.rs`, `src/pet/{brain,draw,host}.rs`,
`src/pet_checks.rs`, `src/settings/**` (new, incl. `we.rs`), `Cargo.toml`, `assets/pets/**` (new),
`tools/make-sprites.ps1` (new), `README.md`, the pet spec, `measurements/ui/*.png`.

## failed attempts

- **Pet art:** (1) flat ellipse stacks: 2/10. (2) Glossy kawaii vector, big eyes, thick outlines: 2/10.
  (3) Painted but heavy speckle grain: "less grain, cleaner". What worked: painted, lumpy, tiny eyes, firm ink
  line, soft form shadow and rim light, bright clean colour. Do not go back to clean geometric vector shapes.
- Seen from above, the penguin read as a hat with a target on it; Nader asked for it standing.
- Never copy a specific existing character or wallpaper; mimic the idea only.
- A bash heredoc holding Python with quotes breaks quoting: write the script or the file with the Write tool,
  then run or copy it. The Write tool also refuses a file changed on disk since it was read: write a new file
  and copy it over.
- windows 0.58: `CreatePathGeometry` returns `ID2D1PathGeometry1`; `ID2D1DeviceContext::DrawBitmap` takes 6
  arguments with `D2D1_INTERPOLATION_MODE`.
- Running a build from outside the install folder self-installs and stops the running copy: always set
  `NJW_DEV=1` and `NJW_CONFIG=<scratch file>` for dev runs (`NJW_STEAM=<folder>` fakes a Steam library).
- Headless Edge needs `--default-background-color=00000000` for transparent sprite sheets.
- Earlier notes still valid: `FindWindowW(string, IntPtr.Zero)` from PowerShell; D3D11 WARP + VIDEO_SUPPORT
  fails; Media Engine needs a DXGI manager; per-monitor DPI awareness or the swapchain is blurry.

## next step

1. **Nader installs and watches it live:** double-click `Desktop\NJ-Wallpaper.exe` (it replaces the running
   copy), then: tray → «Desktop pet» → pick each animal and watch it walk; click it; double-click empty desktop
   for a fly; tray → Settings → pick a wallpaper, Add files, Wallhaven "Use", Wallpaper Engine tab.
   His notes on the art go into `assets/pets/pets.html`, then `powershell tools\make-sprites.ps1`, then rebuild.
2. **Known rough edges to fix after he has seen it:** the round ground shadow under the long lizard and
   cricket; pupils no longer follow the cursor; no night cap; the eyes-closed row is only used for sleep and
   blinks; pet lines still frog-flavoured for the other animals ("Cosy pond…", "not a fly").
3. **RAM budget** (still open): the pet cost +24 MB against a +10 MB budget before the sprites; not measured
   since. `tools/bench-frog.ps1` needs Nader's own instance closed. Then bisect (still copy, icon thread,
   Painter + sprite sheet), fix, update `measurements/2026-11-29-phase1.md`.
4. Wallpaper Engine: Steam is not on this machine. Ask Nader where his Wallpaper Engine lives (other PC, or a
   portable Steam folder) and test the scan against the real thing. Re-check the NASA tab when its API serves
   real items. Proofread the Arabic strings of the settings window and the new pet bubbles (`nj-proofread`).
