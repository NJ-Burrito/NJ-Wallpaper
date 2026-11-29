# goals

NJ-Wallpaper: a very light Rust live wallpaper for Windows, built for Nader's laptop
(i5-1334U, Iris Xe, no discrete GPU, 1920×1200 @125 %, Windows 26H2).
- Packaged like NJ-Flush / NJ-Sort: one self-installing `NJ-Wallpaper.exe`, a tray icon, the NJ
  family look, Arabic and English.
- On screen: **only the wallpaper layer behind the icons, plus a cute frog pet.** The frog plays
  pretend-only tricks with desktop files, folders and the Recycle Bin.
- No HUD widget: it was built, then removed at Nader's request.

Specs, read first in this order:
1. `docs/superpowers/specs/2026-11-29-nj-wallpaper-design.md`: the whole product, budgets, stack and phases.
2. `docs/superpowers/specs/2026-11-29-frog-pet-design.md`: the frog. Nader's decisions are in its
   table; the input and icon-map sections describe what was built.
3. `docs/superpowers/specs/2026-11-29-settings-ux-brief.md`: the settings window and tray.
4. `docs/superpowers/plans/2026-11-29-phase1-core.md`: phase 1 plan (Tasks 1–8).
5. `docs/research/2026-11-29-wallpaper-sources.md`: where wallpapers can come from online.
6. `measurements/2026-11-29-phase1.md`: every measured run with a verdict. Raw files:
   `phase1-raw.json`, `frog-raw.json`.

## current state

- **Repo:** branch `main`, all committed. Last code commit `6adf904` (frog pet).
- **Tests:** 26 unit tests pass with `cargo test`. One live test is ignored by design
  (`live_desktop`).
- **Anti-sabotage gate:** `PASS: 0 open, 1 accepted`. The accepted one is an iterator `.skip(2)`,
  not a test; it is marked `sabotage-ok`.
- ✅ **Frog pet built:** `src/pet/{icons,brain,draw,host}.rs` and `src/pet_checks.rs`.
  - Icon map: read-only, about 50 ms per refresh, on a background thread every 5 s, only while
    the frog is awake.
  - Brain: pure. Mood by hour, hunger, behaviour picker, Frognaming and bubbles in English and Arabic.
  - Drawing: Direct2D on the wallpaper's own device.
  - Clicks are polled, not read through Raw Input; the frog spec says why.
  - Config `[pet]` and a tray item «Frog pet».
  - The gate test fails on any write, registry call or icon move inside `src/pet/`.
  - The preview `target/frog-preview.png` was looked at and looks right.
- **Not seen live by eye:** nobody has watched the frog on the real desktop.
- **RAM over budget**, from `tools/bench-frog.ps1`. CPU is within budget.

  | Run | CPU | Private MB | Budget | Verdict |
  |---|---|---|---|---|
  | still, no frog (baseline) | 0.01 % | 52.6 | — | — |
  | still + frog | 0.26 % | 76.5 | ≤ 3 % CPU, ≤ +10 MB | ❌ +24 MB |
  | still paused + frog | 0.00 % | 71.4 | paused baseline | ❌ |
  | video + frog | 1.22 % | 181.6 | ≤ 2 %, ≤ 170 MB working set | ❌ 175.8 MB working set |

- ✅ README and the phase-1 measurements table are done.
- ❌ The settings window (Task 7) is not built.
- **Exe copies:** both `C:\Users\ACER\Desktop\NJ-Wallpaper.exe` and
  `%LOCALAPPDATA%\NJ-Wallpaper\NJ-Wallpaper.exe` are the frog build.
- **Running:** one `NJ-Wallpaper.exe` (installed copy), started 2026-11-29 19:19 outside the session
  (not by the bench, which closed its own). Leave it alone. The user config was restored, with `paused = true`.
- **Not registered with nj-rank:** this is not client work, so it has no Jira Task.

## files in flight

None mid-edit.

## changed

This session:
- `Cargo.toml`: new `windows` features.
- `src/pet/*` and `src/pet_checks.rs`: new.
- `src/{app,config,main,pause,surface,tray}.rs`: the frog wired in.
- `src/media/still.rs`: the caller now presents.
- `tools/bench-frog.ps1`, `README.md`, `measurements/2026-11-29-phase1.md`, `measurements/frog-raw.json`: new.
- The frog spec: input and icon map rewritten to match what was built.

Earlier sessions: phase 1 core, packaging, and the HUD (added in `15d45f1`, removed in `ddda311`).

## failed attempts

**Shell and tooling**
- Python heredocs with Windows paths (`\U…`, `\N…`) fail on unicode escapes. Use the Edit or
  Write tool, or put the script in a file.
- A long heredoc with many triple-quoted blocks broke bash quoting. Write the script to the
  scratchpad and run that file.
- From PowerShell, `FindWindow("Progman", $null)` returns 0, because PowerShell passes "" instead
  of NULL. Use `FindWindowW(string, IntPtr.Zero)`.
- `dwm.exe` TotalProcessorTime is access-denied without admin. Read the
  `\Process(dwm)\% Processor Time` counter instead.

**windows 0.58 features**
- `IShellBrowser` needs `Win32_System_Ole`.
- WIC `CreateNewFrame` needs `Win32_System_Com_StructuredStorage`.
- `CreateSolidColorBrush` needs `Foundation_Numerics`.
- `WM_MOUSELEAVE` is not in the imported modules; use `0x02A3`.

**Graphics and video**
- D3D11 WARP with `VIDEO_SUPPORT` fails with `0x887A0004`.
- Media Engine without a DXGI manager cannot `TransferVideoFrame`, so the WARP path uses the
  Source Reader.
- Without per-monitor DPI awareness the swapchain renders at 1536×960 and looks blurry.
- Media Engine keeps the aspect ratio, so Stretch shows as Fit for video.

**Frog**
- A 60 px top margin let a jump push the frog's head off-screen; a test caught it. It is now 85 px.

## next step

1. **Bring the frog's RAM down to budget:** at most +10 MB over the still, and the paused run
   equal to the paused baseline.
   - First, find what costs the memory. Run `tools/bench-frog.ps1` three more times, each with
     one piece removed: (a) the still copy (`Screen.cache`), (b) the icon thread, (c) the `Painter`.
   - Likely fixes:
     - On pause, drop the Painter and the still copy and call `EmptyWorkingSet`; re-make them on resume.
     - If the still copy is the bulk, redraw only the frog's rectangle (FLIP_SEQUENTIAL +
       `Present1` with dirty rects) instead of keeping a full copy.
   - Re-run the bench and update the table in `measurements/2026-11-29-phase1.md`.
2. **Ask Nader to watch the frog once on the real desktop:** click it, and double-click an empty
   spot for a fly.
3. **Build the settings window** (Task 7 in the plan), with the three frog switches. Then run the
   Review Focus 1–2 manual checks (Task 8).
