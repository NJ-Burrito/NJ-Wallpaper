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

- **v0.2.2 released** 2026-11-30 (later the same day): https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.2,
  same exe at `Desktop\NJ-Wallpaper.exe`. 172 tests pass, 8 ignored. Anti-sabotage v0.2.1..HEAD: PASS, 1 accepted
  (penguin_squawk.wav replaced by Nader's own `penguin_noot.wav`, at his request).
  - Icon: tray + settings window load exe resource 1 (the tray parsed the .ico as a resource directory).
  - Frame pacing: `SetMaximumFrameLatency(1)` + Present(1/2) on the display refresh; pet stepped and drawn on the
    video's clock (`App::pet_on_video`). Measured p50 16.6 ms, p95 < 18 ms (`NJW_FRAMESTATS=1` logs it).
  - Merged crews: light theme + logo intro + Apple-style polish (ui2); frog sound, noot, frog cheeks, moods,
    hunger + status in settings, bubble sounds, grab/shake faces (pets2); per-pet fix crews frog/cricket/lizard/penguin.
  - RAM with Nader's own video at High: 0.2.1 286 MB vs 0.2.2 208 MB (video decoder dominates; not a regression).
- **Anti-sabotage audit** 2026-11-30: `docs/audits/2026-11-30-anti-sabotage.md`. Gate over `ecc3107..HEAD`
  PASS with 12 accepted (reasons in the audit); the skill was improved from it (NJ-Kit 3.6.1/3.6.2: Rust
  tests, `#[ignore]`, condition widened, `--transcript`). A client name was removed from every commit
  (Nader approved the rewrite 2026-11-30): `git filter-repo --replace-text`, force-pushed `main` + tags
  v0.2.0..v0.2.4; HEAD tree unchanged, releases and their exes intact. Pre-rewrite backup:
  `njw-before-rewrite.bundle` in that session's scratchpad.
- **v0.2.4 released** 2026-11-30: https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.4 (Desktop exe). Nader: mood sounds were bad -> one voice per pet, 16 mood clips removed; penguin = his noot, unaltered, for every call (the old conversion had trimmed and lowered it); frog cheeks now in the body outline, cheek sheet = outline-free sheen. 201 tests pass; anti-sabotage v0.2.3..HEAD PASS, 16 accepted (the requested clip removals).
- **v0.2.3 released** 2026-11-30: https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.3, same exe at
  `Desktop\NJ-Wallpaper.exe`. Pets round 3 merged (brief `docs/superpowers/specs/2026-11-30-pets-round3-brief.md`):
  click-through overlay above icons/below apps (`src/overlay.rs`, `src/layer.rs`, setting "Walk over icons"),
  file verbs per species (`src/pet/verbs.rs`), nests (`pet/draw/props.rs`, `pet/brain/play.rs`), tools + "Back to
  normal" (`pet/tools.rs`, tray + settings). 201 tests pass, 11 ignored; anti-sabotage v0.2.2..HEAD PASS 0 accepted.
  Live 25 s release run on a copy of Nader's config (High, his video): pet frames p50 16.6 / p95 17.7 ms,
  282 MB WS / 258 MB private (0.2.2 was 208 MB WS; the overlay layer adds the rest).
  Not verified live: Win+D, Explorer restart, real click/drag on a pet over an icon, settings page render,
  second monitor.
- Open: Arabic strings unproofread; sounds never heard by anyone; lizard foot slide ±7 px with 4 walk frames
  (8 frames = +3 MB); pet RAM above the 10 MB target.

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

**Branch `crew/pets3` (worktree `Desktop\NJW-wt\pets3`, from v0.2.2): pets round 3, not merged, not pushed.**
Brief: `docs/superpowers/specs/2026-11-30-pets-round3-brief.md`.
- Overlay: `src/overlay.rs` (click-through layered popup owned by the icon host, stacking rule as pure functions, live z-order and click-through test),
  `src/layer.rs` (paints with the pet painter, sends dirty rects), `src/app.rs` (`make_layer`, `pet_tick_overlay`, pacing with `DwmFlush`; fallback = behind the icons).
- Pets: `src/pet/verbs.rs` (a verb per animal per file kind), `src/pet/tools.rs` (strokes, costumes, nest spot, "back to normal"), `src/pet/brain/play.rs`
  (the new jobs and their simulations), `src/pet/draw/props.rs` (nests, toys, net, marker, costumes, wipe), `src/pet/host.rs` (events to tools, scene).
- Gates: `src/pet_checks.rs` (`pet_module_has_no_writes` covers the new pet files; `overlay_files_have_no_writes` has its own list because `RegisterClassW`
  and `CopySubresourceRegion` contain the bare text `Reg`; `render_round_three_sheets` writes `measurements/ui/pets3-sheet.png`).
- Live checks: `cargo test live_overlay -- --ignored --nocapture` (z-order, click-through, capture, teardown), `cargo test live_layer_cost -- --ignored --nocapture [--release]`.
- Found on the way: `UpdateLayeredWindowIndirect` with a dirty rect but no position/size is silently ignored (the layer froze); always pass both.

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
