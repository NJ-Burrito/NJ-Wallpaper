# goals

NJ-Wallpaper: a very light Rust live-wallpaper for Windows (Nader's laptop: i5-1334U, Iris Xe, no
discrete GPU, 1920×1200 @125 %, Windows 26H2), packaged like NJ-Flush / NJ-Sort (one self-installing
`NJ-Wallpaper.exe`, tray icon, NJ family look, AR/EN). On screen: **only the wallpaper layer behind the
icons plus a cute frog pet** that does pretend-only antics with desktop files, folders and the Recycle
Bin. No HUD widget (built, then removed at Nader's request).

Specs (read first, in this order):
- `docs/superpowers/specs/2026-11-29-nj-wallpaper-design.md` — whole product, budgets, stack, phases
- `docs/superpowers/specs/2026-11-29-frog-pet-design.md` — the frog (Nader's decisions table)
- `docs/superpowers/specs/2026-11-29-settings-ux-brief.md` — settings window + tray, NJ look, packaging
- `docs/superpowers/plans/2026-11-29-phase1-core.md` — phase 1 plan (Tasks 1–8)
- `docs/research/2026-11-29-wallpaper-sources.md` — online sources: in-app = NASA APOD, Wallhaven
  (SFW), Alpha Coders (user's own key); Pexels/Unsplash forbid wallpaper apps → link only; Wallpaper
  Engine Workshop → link only (local import only after the WE developer's OK)
- `measurements/2026-11-29-spike.md` — spike facts

# current state

- Repo `C:\Users\ACER\Desktop\NJ-Wallpaper`, branch `main`, all committed. 18 unit tests pass
  (`cargo test`). Anti-sabotage gate over the full history: `PASS: 0 open, 1 accepted` (argv `skip(1)`).
- Phase 1 plan status: Tasks 1–6 ✅ (config, desktop parent 26H2+classic, monitors, D3D11 hw/WARP,
  stills via WIC, video via Media Engine + Source Reader fallback, render loop, auto-pause, config
  watch, re-attach, tray + frog icon) · packaging ✅ (self-install to `%LOCALAPPDATA%\NJ-Wallpaper`,
  icon/version/manifest via `build.rs`, double-click while running → `/settings`, `/uninstall`) ·
  **Task 7 settings window ❌ not built** (`/settings` only logs "settings window not built yet") ·
  Task 8 partly (bench done, README missing, Review Focus 1–2 manual checks not run).
- Measured (`tools/bench-phase1.ps1`, raw `measurements/phase1-raw.json`): video Low/Bal/High
  0.4–0.7 % CPU, 154–161 MB ✅; paused/auto-paused 0 % CPU, **46.6 MB** after releasing the decoder
  (budget 45 MB → 1.6 MB over, not yet reported as accepted); still 50.6 MB (budget 45 → over);
  WARP Low 12 % CPU, 188 MB (reported only). `measurements/2026-11-29-phase1.md` table not written yet.
- Visual "video behind the icons" never confirmed by eye (Nader didn't look during the spike).
- `C:\Users\ACER\Desktop\NJ-Wallpaper.exe` = latest build (no HUD). Library seeded:
  `%USERPROFILE%\Pictures\NJ-Wallpaper\{Fractal.mp4, Meadow.jpg}` (test media).
- Not done under house rules: nj-rank registration of this work (not client → no Jira Task).

# files in flight

None mid-edit. Next to create: `src/pet/` (frog), then `src/settings/` (WebView2 via `wry`).

# changed

Whole repo this session: `Cargo.toml`, `build.rs`, `assets/{frog.ico,frog.png,app.manifest}`,
`src/{main,app,config,desktop,monitors,gfx,surface,pause,tray,install}.rs`,
`src/media/{mod,still,video_hw,video_sw}.rs`, `tools/{measure.ps1,bench-phase1.ps1,make-icon.py}`,
docs and measurements listed above. HUD (`src/hud.rs`) is in commit `15d45f1`, removed in `ddda311`.

# failed attempts

- `FindWindow("Progman", $null)` from PowerShell returns 0: PowerShell passes "" not NULL. Use
  `FindWindowW(string, IntPtr.Zero)`. The real tree on 26H2 is fine (WorkerW is a child of Progman).
- D3D11 WARP with `D3D11_CREATE_DEVICE_VIDEO_SUPPORT` → `0x887A0004`: WARP has no video support.
- Media Engine without a DXGI manager can't `TransferVideoFrame` into a D3D texture (`0xC00D4E26`
  forever) → WARP path must use Source Reader (done in `video_sw.rs`).
- Without per-monitor DPI awareness the swapchain is 1536×960 and upscaled (blurry); fixed via
  `SetProcessDpiAwarenessContext` + manifest.
- `dwm.exe` TotalProcessorTime is access-denied without admin → use the `\Process(dwm)\% Processor Time` counter.
- windows 0.58: `CreateSolidColorBrush` needs the `Foundation_Numerics` feature; `WM_MOUSELEAVE` is
  not in the imported modules (it became a catch-all binding) → use `0x02A3`.
- Python heredocs with `'\G…'`/`'\N…'` in normal strings fail (unicode escapes) → use the Edit tool.
- Media Engine keeps aspect: `Fit::Stretch` shows as Fit for video (documented shortcut in `video_hw.rs`).

# next step

Build the frog pet, starting with its read-only icon map: create `src/pet/icons.rs` with
`fn desktop_items() -> Result<Vec<DesktopItem>>` (`DesktopItem { name, kind: Bin|ThisPc|Folder|File(ext), rect }`)
via `IShellWindows::FindWindowSW(CSIDL_DESKTOP)` → `IShellBrowser::QueryActiveShellView` → `IFolderView`
(`Items` + `GetItemPosition`), add the test that the `pet` module source contains no
`fs::write|remove|rename|create|Reg` calls, then the state machine and Direct2D drawing per
`docs/superpowers/specs/2026-11-29-frog-pet-design.md`. After the frog: settings window (Task 7, NJ look,
library grid + "Online" tab with the three in-app sources), README, `measurements/2026-11-29-phase1.md`.
