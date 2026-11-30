# goals

NJ-Wallpaper: a very light Rust live wallpaper for Windows, built for Nader's laptop
(i5-1334U, Iris Xe, 1920×1200 @125 %, Windows 26H2).
- One self-installing `NJ-Wallpaper.exe`, a tray icon, Arabic and English.
- On screen: the wallpaper layer behind the icons, plus a desktop pet (pretend-only).
- Wallpapers are **never generated**: online sources or Nader's own files.
- Pets by season: frog = spring, cricket = summer, lizard = autumn, penguin = winter.
- Public on GitHub for updates only (Nader 2026-11-30): repo `NJ-Burrito/NJ-Wallpaper`, releases carry
  `NJ-Wallpaper.exe`; the app checks `releases/latest`. **Website: later**, not started.

Specs: `docs/superpowers/specs/*`, `docs/design/settings-redesign.md` (Dusk Horizon), `docs/research/2026-11-29-wallpaper-sources.md`.

## current state

- **v0.2.1 released** 2026-11-30 (0.2.0 + fix: zoom/anchor/bg/blur changes now rebuild the wallpaper; a merge had lost it): https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.1. Same file at `Desktop\NJ-Wallpaper.exe`. Updater verified live: check = UpToDate, real asset downloaded in dev mode.
- `main` pushed to `origin`. 115 tests pass, 7 ignored (network/live). Anti-sabotage: PASS, 2 accepted
  (`online.rs` `.skip(1)` over feed preamble; README prose line).
- Done in the 18-item session of 2026-11-30 (crew of 6 Sonnet agents in worktrees, merged by hand):
  per-species pet diets/lines, new pet poses and gaits, 12 licensed SFX (`assets/pets/sfx/CREDITS.md`),
  pet settings, pick-up/drag; library remove (Recycle Bin), folders, sort, search, context menu; fit
  modes Fill/Fit/Stretch/Center/Tile/Span + anchor/zoom/bg/blur; NASA fixed (public feed), Wikimedia,
  NASA Image Library, Cleveland CC0; video sound + volume/mute + fade; playback rules (other audio,
  focus, maximised, full-screen, battery, saver, lock/remote) Keep/Mute/Pause/Stop; tray right-click
  menu; update check; new logo/icon (`assets/logo.svg`, `app.ico`); settings redesign; footer fix
  (webview resized with the window).
- Dev runs now use their own mutex and window class (`install::host_class`), so they never meet the
  installed copy.
- **Nader's installed copy stopped** during the session (PID 25976, not by this session's own commands;
  probably an agent's dev settings window "Quit" before the dev class split). The installed exe is still
  the old 0.1.0 build.

## files in flight

None.

## changed

This session: nearly all of `src/` (new: `media/fit.rs`, `media/gpu.rs`, `settings/library.rs`,
`pet/sound.rs`, `update.rs`, `settings/fixtures/`), `assets/` (logo, app.ico, pet sheets, sfx),
`docs/design/`, `tools/make-logo.py`, `tools/make-design-shots.ps1`, README, LICENSE (MIT), Cargo 0.2.0.

## failed attempts

- A shared `CARGO_TARGET_DIR` across worktrees runs the wrong worktree's `build.rs` and reuses
  fingerprints: give each worktree its own target dir.
- `pet_checks::render_preview` used to need `<repo>\target\` to exist (now writes to `measurements/ui/`).
- Bash heredoc with Python and backslashes breaks: write the script with the Write tool, then run it.
- APOD keyed API now returns a placeholder for every date; use `science.nasa.gov/feed/apod-basic/`.
- Art Institute of Chicago image server refuses non-browser clients (403); Unsplash/Pexels terms forbid
  wallpaper apps.
- Earlier notes still valid: `NJW_DEV=1` + `NJW_CONFIG=<scratch>` for every dev run; headless Edge needs
  `--default-background-color=00000000`; D3D11 WARP + VIDEO_SUPPORT fails.

## next step

1. **Nader installs v0.2.0 and looks at it live:** double-click `Desktop\NJ-Wallpaper.exe`. Then check by
   eye and ear: each pet walking, eating, picked up and dropped, its sounds; a video wallpaper's sound and
   the rules (play music → mute, maximise a window → pause); tray right-click menu; settings pages;
   Tray → Check for updates should say up to date.
2. Not verified live and worth a look: video Tile/blur cost and whether the Media Engine accepts the
   helper texture (falls back after 3 s and logs it), multi-monitor Span, real battery/lock rules, the
   Explorer selection rectangle while dragging a pet, Thmanyah Sans inside WebView2.
3. Proofread every new Arabic string (`nj-proofread`): `src/settings/ui/i18n.json`, pet lines in
   `src/pet/brain.rs`, tray strings.
4. RAM: pet layer +25 MB working set (frog) against the +10 MB budget; release host idle measured at
   70 MB WS / 63 MB private in a 20 s dev run. Decide whether to trim the sprite sheets.
5. Website (GitHub Pages like NJ-Sort): later, when Nader says go. For the next release: bump
   `Cargo.toml` version, `cargo build --release`, `gh release create vX.Y.Z target\release\NJ-Wallpaper.exe`
   (the tag must equal the exe's version or every check re-offers it).
