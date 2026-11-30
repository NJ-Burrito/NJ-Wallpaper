# NJ-Wallpaper

A very light live wallpaper for Windows by Nader Alzghoul. It plays a video or shows a still
behind the desktop icons, and a pet lives on it: a frog in spring, a cricket in summer, a lizard
in autumn and a penguin in winter (or the one you pick). It hops around your icons, naps in
the Recycle Bin, "eats" your files with its tongue and hunts your cursor when it is hungry.
It is **pretend-only**: it never changes, moves or deletes a file.

## Run it

1. Double-click `NJ-Wallpaper.exe`. It installs itself to `%LOCALAPPDATA%\NJ-Wallpaper` and starts.
2. The frog icon in the tray holds the controls:
   - **Right-click:** Pause, Quality (Low / Balanced / High), Desktop pet (on/off and which animal), Settings, Quit.
   - **Left-click:** Settings: pick a wallpaper per screen from your library, add your own files,
     browse Wallhaven and NASA pictures online, list the video wallpapers of your own Wallpaper Engine
     (Steam) subscriptions, open sites with animated wallpapers, and set the pet.
3. Double-clicking the exe while it is running opens Settings.
4. Run `NJ-Wallpaper.exe /uninstall` to stop it and remove autostart. Files stay in
   `%LOCALAPPDATA%\NJ-Wallpaper`.

Settings live in `%APPDATA%\NJ-Wallpaper\config.toml`. The app picks up edits to that file
within half a second.

```toml
quality = "Balanced"          # Low | Balanced | High (60 fps)
paused = false
lang = "Auto"                 # Auto | En | Ar (frog speech bubbles)
[auto_pause]
fullscreen = true             # a full-screen app is on that screen
covered = true                # a maximised window is in front
battery = false
[pet]
enabled = true                # the pet
kind = "Auto"                 # Auto (by season) | Frog | Cricket | Lizard | Penguin
bubbles = true                # speech bubbles
hunt = true                   # tries to eat the cursor when hungry
[screens.'\\.\DISPLAY1']
file = 'C:\Users\you\Pictures\NJ-Wallpaper\Meadow.jpg'
fit = "Fill"                  # Fill | Fit | Stretch | Center
```

## Playing with the frog

The frog only reacts while the desktop itself is in front (click an empty spot on it).

| You do | The frog does |
|---|---|
| Click the frog | Jumps and croaks. At night it grumbles and goes back to sleep. |
| Double-click an empty spot | Drops a fly. The frog hops over, eats it and is no longer hungry. |
| Rest the cursor on the desktop while it is hungry (about every 20 min) | Creeps up and flicks its tongue at the cursor. |
| Leave it alone | Hops between icons, renames them in a bubble («ThisFrog»), digs in a full Recycle Bin and naps in an empty one. |
| Look at the time | 06–10 sleepy, 10–18 lively, 18–23 wears a nightcap, 23–06 asleep. |
| Press and drag the pet | Picks it up: it dangles under the cursor and kicks its legs; let go and it falls, lands with a squash and goes on. Only the pet's own pixels grab it; the desktop still receives the click, so Explorer may also start its selection rectangle. |

When the wallpaper pauses, the frog goes to sleep and the app uses no CPU.

Each animal eats its own way and has its own words: the frog flicks its tongue at flies, the lizard lunges and bites beetles, the cricket nibbles leaves, the penguin dips its beak for fish and tosses its head to swallow. Gaits: frog crouch-leap-land, lizard diagonal-limb run with a bending body, cricket six-legged tripod walk and hind-leg jump, penguin waddle (and sometimes a belly slide).

Settings (Desktop pet tab): which animal, size, energy, how many pets (1-3), how often it eats and talks, sleep at night, stay on the taskbar line, ignore the mouse, sound effects and volume.

Sound credits: the pet sounds are short real recordings (CC0 from BigSoundBank and Freesound; the penguin call is CC BY 4.0, Favaro et al. 2015, Scientific Reports, via Wikimedia Commons). Sources and licences per file: `assets/pets/sfx/CREDITS.md`.


## Build and test

```
powershell tools\make-sprites.ps1                  # only after editing assets\pets\pets.html: re-renders the pet sprites
cargo build --release          # target\release\NJ-Wallpaper.exe
cargo test                     # unit tests, the "frog never writes" gate, frog preview PNG
cargo test live_desktop -- --ignored --nocapture   # prints your real desktop icon map
powershell tools\bench-frog.ps1                     # CPU / RAM with and without the frog
```

## Technology

- **Rust**, using the `windows` crate for Win32 and COM.
- **Desktop layer:** a child window inside the desktop's WorkerW. It works on 26H2 and the
  classic layout, and re-attaches when explorer restarts.
- **Graphics:** one Direct3D 11 device for all screens: the GPU when there is one, WARP when not.
- **Video:** hardware decode through Media Foundation's Media Engine. Without a GPU it falls back
  to the Source Reader.
- **Stills:** decoded by WIC.
- **Settings window:** a WebView2 page (`wry`) in its own short-lived process, `NJ-Wallpaper.exe /settings`.
  Online pictures come from Wallhaven (safe-for-work only) and NASA; no wallpaper is generated.
- **Pet art:** painted sprites rendered from one source, `assets/pets/pets.html` (open it to preview the animals).
  Frog, cricket and lizard are seen from above in 8 headings; the penguin stands upright and wiggles.
- **Pet:** drawn with Direct2D on the same device. Speech bubbles use DirectWrite in Thmanyah
  Sans, Arabic or English.
- **Icon map:** the desktop's own shell view (`IFolderView`), read-only, refreshed every 5 s on a
  background thread.

Specs and measurements: `docs/superpowers/` and `measurements/`.
