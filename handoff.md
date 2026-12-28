# goals

NJ-Wallpaper: a very light Rust live wallpaper for Windows, built for Nader's laptop
(i5-1334U, Iris Xe, 1920×1200 @125 %, Windows 26H2).
- One self-installing `NJ-Wallpaper.exe`, a tray icon, Arabic and English.
- On screen: the wallpaper layer behind the icons, plus a desktop pet (pretend-only).
- Wallpapers are **never generated**: online sources or Nader's own files.
- Pets by season: frog = spring, cricket = summer, lizard = autumn, penguin = winter.
- Public on GitHub for updates only (Nader 2026-11-30): repo `NJ-Burrito/NJ-Wallpaper`, releases carry
  `NJ-Wallpaper.exe`; the app checks `releases/latest`. Website live: https://nj-burrito.github.io/NJ-Wallpaper/.

Specs: `docs/superpowers/specs/*`, `docs/design/settings-redesign.md` (Dusk Horizon), `docs/research/2026-11-29-wallpaper-sources.md`.

## current state

- **v0.3.0 released** 2026-12-28 (current): https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.3.0, PR #6. Mixed friends on by default is
  his decision. His installed copy was left at 0.2.10; it offers the update itself. Pets round 7: the four pets and their homes are 3D models (`tools/pets3d/PLAN.md` has the story, the
  method and the commands). New: friends of different kinds (`pet.mixed`, on by default), six interactions (`src/pet/brain/friends.rs`), a moment per
  home (`home_moment` in `draw/props.rs`), block-compressed sheets (`src/pet/bc3.rs`), smooth in-between frames, website and hero GIF redone.
  297 tests pass; painter checks also pass without a graphics card (`NJW_FORCE_WARP=1`). Live runs of 40 s: no crash, 139 MB, CPU as before
  between home moments. The app's private memory is level with 0.2.10. The exe grew from 7.5 to 12.7 MB (the sheets).
  Known small faults: the penguin sits a little lower from behind and its live flipper looks flatter; the lizard's rear foot covers the end of its
  text when it writes head down; the frog's cheeks show a faint double edge at a hard bounce. Nobody has heard or watched it on a desktop for long.
  Hero build on the PC: run it in the signed-in session (`desk.ps1 -Screen -AsUser`); over SSH Chrome drops the pressed frog (now asserted).
- **2026-12-03 website and search:** own 404 page (`docs/404.html`), English text prerendered into the raw HTML
  (`tools/site-prerender.py`, re-run after editing the page's lines), sitemap, llms.txt, og.png, JSON-LD, 14 repo topics.
  Website Arabic proofread. SEO/AEO audit: hard gates pass; local-only report `docs/superpowers/aeo-geo-audit-2026-12-03.md`
  (kept out of git: `docs/` is served publicly; written before the fixes in `9b3ba1b`).
  The site was checked in a desktop browser only; no sound heard by anyone.
- **2026-12-02 website concepts + GitHub tidy:** three local site concepts (not published, not in the repo) at
  `Desktop\NJ-Wallpaper site concepts\index.html` (recycled 2026-12-03, the site is live): A the page is a live desktop (recommended), B the clock picks the pet,
  C written by the pets. All animate the app's real sprite sheets; no GIF hero (Nader: not yet). README gained a section
  for colony, toys, scribbles and homes; repo description and topics set. Arabic strings in the concepts are not proofread.
- **v0.2.8 released** 2026-12-01 (current): https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.8. Desktop exe and the installed copy are
  0.2.8, installed copy running. 286 tests pass, 12 ignored. Anti-sabotage `v0.2.7..HEAD --per-commit`: PASS, 6 accepted (lizard easing constant
  and hunt-test length; social shared-nest check dropped because each colony pet now has its own home; nest sheet 2->3 rows and wider render spacing).
  Round 6 brief: `docs/superpowers/specs/2026-12-01-round6-brief.md`. Four Sonnet crews:
  - homes: homes scaled to their animal (frog 1.55x, lizard 1.5x, cricket 1.3x), one tinted home per colony pet (state key `nests_more`, slot 0 stays `nests`),
    cricket hut redrawn with a quilt front layer over the sleeper; frog/lizard/cricket lie across their home at night (`Species::home_heading`).
  - penguin: new tucked sleep row (`penguinAsleep()` in pets.html), visible sleep breathing (repaints ~1-2/s while asleep), stays on the igloo doorstep (`home_dy` 36).
  - lizard: three-toed feet; new "hold" sprite row (7 rows) with a live-drawn right arm; doodling copied from the penguin; fly on a thread held in the foot, tongue strike.
  - cricket: leg, pen and net pole keep fixed lengths (`NET_STAND`); the body walks to reach.
  Live dev run with 3 pets: no panic, 97 MB WS. Not seen live by anyone yet.
  Open: lizard holds the thread only while standing still; the night caps on frog/lizard sit oddly at the snout in top-down sleep (pre-existing);
  the settings nest preview tile was shrunk and not looked at.
- **v0.2.7 released** 2026-12-01: https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.7. Desktop exe and the installed
  copy (`%LOCALAPPDATA%\NJ-Wallpaper`) are 0.2.7; the installed copy was started after the update. 276 tests pass, 12 ignored.
  Anti-sabotage `v0.2.6..HEAD --per-commit`: PASS, 5 accepted (penguin sheet 8->10 rows; old-placement ink check 0.4->0.2 because the
  penguin left that sum; frog pen test tightened 14->12; CLIPS 13->17 for four CC0 hop clips). Round 5 brief:
  `docs/superpowers/specs/2026-12-01-round5-brief.md`. Five Sonnet crews, merged by hand:
  - frog: pen and bug thread in its own right hand (`brain/frog.rs`, `draw/frog.rs`), webbed feet, chunkier limbs, hop/land sounds for frog and cricket (stand-ins: water plop, leaf taps; no CC0 real hop found).
  - cricket: V-parting shivering chirp wings, eyes 1.35x, marks at the head 1.5x, folded sleep row, pen in a live-drawn front leg (`draw/cricket.rs`, `brain/play/cricket_pen.rs`); sheet 8->12 rows (+~3 MB decoded).
  - lizard: five-toed feet, pen in its own painted front foot (`draw/lizard_r5.rs`, `brain/lizard_hand.rs`), marks at the head 1.5x.
  - penguin: live flipper holds pen and net (`draw/penguin_gear.rs`, `brain/penguin.rs`), sleeps on the igloo doorstep (`Species::home_dy`).
  - colony (`src/pet/colony.rs`, `brain/social.rs`): one personality table for all species (main / kinder brighter / grumpier darker), greet, follow, shoo, share meals, mood spread, beds; runtime tint; names + signatures AR/EN; settings show who is who. A lone pet behaves as before.
  Live dev run with 3 pets: no panic, 96 MB WS. Not seen live by anyone: the new poses, tints, colony behaviour, hop sounds.
  Open: cricket sleep "z z"/bubble anchors still high; lizard ink can run ~40 px past the pen on long words; frog hunt arm reads as a straight tube;
  penguin scarf end flips with the mirrored sprite; colony mate portraits in scribbles are untinted; full test runs flaked twice under heavy parallel load (GPU repaint check, Recycle Bin test), green when quiet.
- **v0.2.6 released** 2026-12-01: https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.6, Desktop exe = 0.2.6.
  Scribble tool names fixed to the real public ones (QA-Wrap, Business-Wrap; "NJ-QA-Wrap" was wrong). The dice-based test
  `every_animal_does_every_job_and_never_gets_stuck` now unions three seeded afternoons (one afternoon missed Home/Play for ~half of seeds
  once scribbles wrote whole words); the play crew had earlier moved its seed 0xBEEF->0xBEF0 to pass, now reverted.
  Live dev run of the merged release build (copy of Nader's config, sound off): no panic, ball + leaf summoned and kept, settings window up,
  173 MB WS / 128 MB private. Nader's installed copy was not running at 2026-12-01 ~13:00 (previews crew saw PID 13124 earlier; it stopped, cause unknown).
  Open from Nader's asks: the focus tongue reads as a small dot at real size; the art crew says frog forearms could use another pass.
- **v0.2.5 released** 2026-12-01: https://github.com/NJ-Burrito/NJ-Wallpaper/releases/tag/v0.2.5, same exe at
  `Desktop\NJ-Wallpaper.exe`. 235 tests pass, 12 ignored. Anti-sabotage `v0.2.4..HEAD --per-commit`: PASS, 5 accepted
  (new ignored live layer test; CLIPS 12->13 for marker_scribble.wav; MAX_STROKES 24->60; preview FACES 9->10 for Face::Focus).
  Made by 4 Sonnet crews in worktrees (all merged, worktrees and branches removed):
  - Food bug: a pet carried on its way to food now goes back and eats it (`Act::Rest` checks `self.fly`; test `food_is_not_forgotten_after_a_carry`).
  - Art: frog croak = real CC0 ribbit (Freesound 643666, centroid 2752->562 Hz); penguin hat follows the head, scarf one piece; frog limbs jointed (`pets.html`).
  - Scribbles (`src/pet/scrawl.rs`): file names, self + liked/hated pets (12-row table), public NJ tools only, signatures; clip-wipe text (RTL for Arabic);
    pen held in paw + focus face (`Face::Focus`, tongue/lip-bite) drawn at runtime; marker SFX (CC0, BigSoundBank). Instant-scribble root cause: the pet stood on its own ink.
  - Toys (`src/pet/toybox.rs`): summon ball/leaf/snowball from tray or settings, drag/throw, right-click deletes, off-screen deletes, "Back to normal" clears.
  - Homes: raster sheet `assets/pets/nests.png` from `assets/pets/nests.html` (`tools/make-nests.ps1`), blitted in `props.rs`.
  - Settings previews (`src/settings/preview.rs`): per-pet sounds (played by `sound::Audio` over IPC), actions, moods, toys; exhaustive matches break the build when a new Anim/Face/Sfx/PropKind lacks a tile.
- Not verified live (nobody heard or saw it in the real app): every new sound, scribbles in the running app, toy dragging, previews in the light theme, Arabic strings (unproofread).
- Known: the penguin sleeps standing in front of its igloo (pose placement, not the art); homes have no idle animation (a test keeps a resting nest cost-free); toys can't be grabbed when click-through is on.
- Older state (v0.2.4 and before) below.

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

None. All crew branches merged into `main` and pushed; worktrees under `Desktop\NJW-wt` recycled.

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

- **Pets round 7:** his notes after living with 0.3.0; then the known faults above. Film: `bash tools/pets3d/film.sh <out.mp4>`.

0. **Nader tries v0.2.8 live (installed and running):** set Pets to 2 or 3 to see the colony; run `Desktop\NJ-Wallpaper.exe`; listen to the frog ribbit and the marker sound; watch a scribble being drawn; summon a toy from the tray and throw it off-screen; open Settings -> Pet and play the previews. Then proofread the new Arabic strings (`nj-proofread`).

1. **Nader installs v0.2.0 and looks at it live:** double-click `Desktop\NJ-Wallpaper.exe`. Then check by
   eye and ear: each pet walking, eating, picked up and dropped, its sounds; a video wallpaper's sound and
   the rules (play music → mute, maximise a window → pause); tray right-click menu; settings pages;
   Tray → Check for updates should say up to date.
2. Not verified live and worth a look: video Tile/blur cost and whether the Media Engine accepts the
   helper texture (falls back after 3 s and logs it), multi-monitor Span, real battery/lock rules, the
   Explorer selection rectangle while dragging a pet, NJ Sans inside WebView2.
3. Proofread every new Arabic string (`nj-proofread`): `src/settings/ui/i18n.json`, pet lines in
   `src/pet/brain.rs`, tray strings.
4. RAM: pet layer +25 MB working set (frog) against the +10 MB budget; release host idle measured at
   70 MB WS / 63 MB private in a 20 s dev run. Decide whether to trim the sprite sheets.
5. Website: **live** at https://nj-burrito.github.io/NJ-Wallpaper/ (Pages from `main` `/docs`, like NJ-Sort). Concept C
   "written by the pets" (Nader 2026-12-02: "C is perfect"); source `docs/index.html` + `docs/site/` (pet.js, sprites at
   96 px cells, 3 woff2 fonts, since replaced by NJ-Font: Nader chose 2026-12-02 to self-host them like NJ-Kit, licence risk raised).
   2026-12-02 enrichment (`7b31739`): season pet writes first, 3 new lines (online sources, colony scene, homes/hours),
   "type a file name" playground on `docs/site/verbs.js` (re-run `tools/site-verbs.py` after editing verbs.rs), click and
   feed the pets, sound toggle (off by default, `docs/site/sfx`), live version footer. Checked at 1440 and 390, EN and AR,
   reduced motion, 0 console errors; heard by nobody.
   2026-12-02 round 2 (`28f5bf1`): `docs/site/pet.js` now mirrors draw.rs/brain.rs (live eyes, frog cheeks, sizes, penguin on its
   feet, shadows; gaits: frog long high leaps, cricket small hops, lizard runs+freezes, penguin waddle; each fits the line's time).
   Reveal = diagonal wipe past the text; sound = BigSoundBank "Pencil #1" (CC0, outside the app; trimmed 11.9–14.4 s), no marker.
   Colony line: the lizard draws itself + the penguin, crosses it out, signs. Background: hour-tinted sky + stars, faint icons,
   hut/igloo (cricket goes home), signatures. Download desk with the four pets; tools + portfolio section. Sheets: `tools/site-sprites.py`.
   Round 3 (`96b40f4`): body-trace signatures (no names), lizard writes with the marker in its foot (row 6 + live arm/pen/paw),
   ring + cross round the penguin and its reaction, master volume 0.6, lines for per-screen, drag (pick up), ball toy, Rust + CPU
   (measurements/2026-11-29-phase1.md, frog rows), Arabic line-heights. `?hour=23` checks the night by day.
   Hero GIF done (`688034d`): assets/hero.gif from tools/hero (HyperFrames film + designed wallpapers; SPEC.md has the commands).
   README rewritten ADHD-friendly (`f4f7b59`). Open: not seen on a real phone; no sound heard by anyone. For the next release: bump
   `Cargo.toml` version, `cargo build --release`, `gh release create vX.Y.Z target\release\NJ-Wallpaper.exe`
   (the tag must equal the exe's version or every check re-offers it).
