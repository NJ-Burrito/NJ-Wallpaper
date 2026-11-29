# Settings window + tray menu — UX brief (phase 1)

Mode: **Operate** (the visitor completes a task: set a wallpaper, tune quality).
Decided by Nader 2026-11-29: library grid · Arabic + English switch · **NJ family look and
packaging, like NJ-Flush and NJ-Sort** (his later request "make an exe file with hud to it like
in nj-flush and nj-sort" supersedes the earlier "native Windows 11 feel" answer).

## 1. Job and audience
Nader (and anyone he shares it with) on a laptop, usually mid-work, wanting to change what
is behind the icons in a few seconds and get back to work. Calm, not a toy.

## 2. Outcome and proof
Primary task: **pick a wallpaper for a screen in ≤ 2 clicks** from the tray (tray →
Settings → click a thumbnail). Secondary: set quality, pause, fit. Success = the wallpaper
changes within 1 s of the click, and the window can close with nothing left to "save"
(every change applies at once; no Save button).

## 3. Selected direction
- **NJ family design** (NJ-Sort 1.1 window, NJ-Flush widget): dark navy window, rounded
  cards with a thin lighter border, title block = logo + one-line subtitle, a green "Running in
  the hidden icons" pill top-right, toggles each with a one-line explanation, footer
  `Quit NJ-Wallpaper` (red text) · version · `Close (keeps running)`.
  **Accent: frog green `#6EBE5A`** (amber is NJ-Sort's, cyan is NJ-Flush's).
- Font: **Thmanyah Sans** (installed per-user; not bundled).
- Language: **Auto / English / العربية** (Auto follows the Windows display language); Arabic
  mirrors the whole window right to left, as NJ-Sort does.
- **Technology consequence:** egui cannot shape Arabic, so the settings window is a WebView2
  page in its own process (`/settings`, `wry`), opened on demand; closing it frees its memory.
  The HUD and the wallpaper stay native (Direct2D/DirectWrite), so the always-on parts stay light.

### 3b. Packaging (like NJ-Flush / NJ-Sort)
- One `NJ-Wallpaper.exe` with the frog icon and version info. Run from anywhere: it copies
  itself to `%LOCALAPPDATA%\NJ-Wallpaper\NJ-Wallpaper.exe` (no admin), starts from there, and
  the downloaded copy exits. Double-clicking it while running opens the settings window.
- Switches: `/settings`, `/uninstall` (stops it, removes autostart, restores the Windows
  wallpaper, keeps `config.toml`); an unknown switch does nothing.

### 3c. HUD widget (above the taskbar clock, like NJ-Flush's)
```
+---------------------------------------+
| [frog] Fractal.mp4          [⏸][⏭][⚙] |
|        Playing · Balanced · 30 fps    |
+---------------------------------------+
```
- ~280×64 px at 100 % scaling, dark card, 40 % opacity when idle, full on hover.
- ⏸ pause/resume · ⏭ next wallpaper in the library (primary screen) · ⚙ settings;
  double-click opens settings. The status line says why it is paused
  ("Paused · a window covers the desktop").
- Native layered window, Direct2D/DirectWrite (Arabic shaped by Windows); setting
  "Show the widget" (on by default).

## 4. Layout

```
+-----------------------------------------------------------+
| NJ-Wallpaper                         [EN | ع]    [— □ ×]  |
+-----------------------------------------------------------+
| [ Screen 1 · 1920×1200 ✓ ] [ Screen 2 · USB ]             |  screen tabs (only real screens)
+-----------------------------------------------------------+
| Library  (C:\…\Wallpapers)  [Change folder] [+ Add files] |
| +-------+ +-------+ +-------+ +-------+                   |
| | thumb | | thumb | | thumb | | thumb |   hover video = live preview (muted)
| +-------+ +-------+ +-------+ +-------+   current = accent ring + ✓
| Rain.mp4  Lake.jpg  Neon.webm Forest.mp4                   |
+-----------------------------------------------------------+
| Now on Screen 1: Rain.mp4                                  |
| Fit [Fill ▾]   Quality ( Low | Balanced | High )  [⏸ Pause]|
+-----------------------------------------------------------+
| Auto-pause: [✓] full-screen app  [✓] covered  [ ] battery  |
| [ ] Start with Windows                                     |
+-----------------------------------------------------------+
```

Tray menu (right-click; left-click opens Settings):
```
  Pause wallpaper            (toggles to "Resume")
  Quality              >     Low / Balanced / High (radio)
  Settings…
  ─────────
  Quit NJ-Wallpaper
```
Tray tooltip: `NJ-Wallpaper — Rain.mp4 · Balanced` (or `— Paused`).

## 5. States and ranges
- **First run / empty library:** a calm empty state: "Your wallpapers folder is empty" +
  [Choose folder] [Add files]; the default folder is `%USERPROFILE%\Pictures\NJ-Wallpaper`
  (created on first run).
- Library size: 0 → ~500 files; thumbnails load lazily, cached in `%LOCALAPPDATA%`.
- Unsupported / broken file: its card shows "Can't play this file" and is not applied; the
  current wallpaper stays.
- Second screen unplugged: its tab disappears; its choice is remembered for when it returns.
- Paused: the "Now on" bar shows "Paused" and the Pause button reads "Resume".
- No hardware video (WARP fallback): a quiet note under Quality: "Software mode: video
  limited to Low".

## 6. Interaction and feedback
- Every control applies immediately (writes `config.toml`; the wallpaper reloads in < 1 s).
- Keyboard: Tab order header → screens → grid (arrow keys move, Enter applies) → controls;
  visible focus ring; Esc closes.
- Motion: 150 ms ease-out on hover/selection only; nothing animates on its own
  (`prefers-reduced-motion` respected).
- Window: 960×680 default, min 720×520, remembers size; grid reflows by width.

## 7. Constraints and open decisions
- All strings in an AR/EN table; no hard-coded text. Arabic wording proofread before ship.
- Thumbnails: Windows shell thumbnails (`IShellItemImageFactory`) so video thumbnails need
  no decoder code.
- Out of scope for phase 1: widgets, frog, scenes, GIF (later phases add tabs here).
