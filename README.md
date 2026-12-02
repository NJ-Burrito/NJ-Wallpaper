# NJ-Wallpaper

<p align="center"><img src="assets/logo-256.png" width="128" alt="NJ-Wallpaper logo"></p>

A very light live wallpaper for Windows by Nader Alzghoul (NJ-Burrito). It plays a video (with its
sound, if you want it) or shows a picture behind the desktop icons, and a small pet lives on it: a frog
in spring, a cricket in summer, a lizard in autumn and a penguin in winter (or the one you pick).
The pet is **pretend-only**: it never changes, moves or deletes a file. Free and open source (MIT).

**Install (PowerShell, one line):**

```powershell
irm https://github.com/NJ-Burrito/NJ-Wallpaper/releases/latest/download/NJ-Wallpaper.exe -OutFile NJ-Wallpaper.exe; Start-Process .\NJ-Wallpaper.exe
```

Or download `NJ-Wallpaper.exe` from the [latest release](https://github.com/NJ-Burrito/NJ-Wallpaper/releases/latest).
Website: <https://nj-burrito.github.io/NJ-Wallpaper/> (the site's fonts are Thmanyah by شركة ثمانية, served for this site only).

## Run it

1. Double-click `NJ-Wallpaper.exe`. It installs itself to `%LOCALAPPDATA%\NJ-Wallpaper` and starts.
   A newer copy run the same way replaces the installed one.
2. The icon in the tray (hidden icons) holds the controls:
   - **Right-click:** Pause/Resume, Mute, Volume, Next wallpaper, Desktop pet, Playback rules,
     Quality, Settings, Check for updates, Quit.
   - **Left-click:** Settings.
3. **Settings** has five pages:
   - **Library:** your pictures and videos per screen, folders, sort, search, multi-select,
     right-click to rename, move, show in Explorer or remove (to the Recycle Bin).
   - **Online:** Wallhaven (safe-for-work), NASA picture of the day, Wikimedia Commons featured
     pictures, NASA Image Library, Cleveland Museum of Art (CC0), animated-wallpaper sites, and the
     video wallpapers of your own Wallpaper Engine subscriptions. Every picture shows its credit and
     licence. No wallpaper is ever generated.
   - **Playback:** fit (Fill, Fit, Stretch, Center, Tile, Span) with position, zoom and a colour or
     blurred background; sound (global and per screen, muted on first run); rules for when another
     app plays sound, is focused, is maximised or full-screen, on battery or battery saver, and on a
     locked or remote session: keep running, mute, pause or stop.
   - **Desktop pet:** animal, size, energy, how many, how often it eats and talks, sound, sleep at night.
   - **About & updates:** version and a check for updates (also once a day on start, if you want).
4. Run `NJ-Wallpaper.exe /uninstall` to stop it and remove autostart.

Settings live in `%APPDATA%\NJ-Wallpaper\config.toml`; the app picks up edits within half a second.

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
| Click it once, a few times, many times | One click makes it happy; three clicks in a few seconds annoy it; five make it angry (it stomps, turns its back and keeps away from the cursor). The mood fades back to content in a minute or two. |
| Pick it up gently, or shake it | Grabbed: a surprised face, then a resigned dangle; put down gently it is happy. Shaken (the mouse going back and forth fast): dizzy, with a swirl and stars, and it staggers for a few seconds. |
| Feed it (double-click) | Happy again; its hunger bar (Settings, Desktop pet tab) drops. Hungry pets droop their eyes and their tummy rumbles. |

When the wallpaper pauses, the frog goes to sleep and the app uses no CPU.

### More than one pet, toys, scribbles and homes

- **Two or three pets** (Settings, Desktop pet, how many): they form a small colony. Each has its own
  name, signature and temper: one kinder (brighter tint), one grumpier (darker tint). They greet,
  follow and shoo each other, share meals and pass moods along. Settings shows who is who. One pet
  alone behaves as before.
- **Toys:** summon a ball, a leaf or a snowball from the tray or from Settings. Drag and throw it;
  right-click deletes it, and so does throwing it off the screen. **Back to normal** clears them all.
  Toys can't be grabbed while click-through is on.
- **Scribbles:** a pet takes out a pen and writes on the wallpaper: your file names, its own name,
  the pets it likes or dislikes, its signature. Arabic is written right to left. Scribbles stay until
  newer ones push the oldest out, or until **Back to normal** wipes them. They are drawn on the
  wallpaper only; no file is touched.
- **Homes:** each pet has its own home, sized to it and tinted to match (the penguin has an igloo,
  the cricket a hut with a quilt). At night it goes home to sleep.

Each animal eats its own way and has its own words: the frog flicks its tongue at flies, the lizard lunges and bites beetles, the cricket nibbles leaves, the penguin dips its beak for fish and tosses its head to swallow. Gaits: frog crouch-leap-land, lizard diagonal-limb run with a bending body, cricket six-legged tripod walk and hind-leg jump, penguin waddle (and sometimes a belly slide).

The frog's two rump cheeks jiggle after hops, landings and drops. Every pet shows its mood and hunger live on the Desktop pet tab. Settings (Desktop pet tab): which animal, moods and reactions on or off, size, energy, how many pets (1-3), how often it eats and talks, sleep at night, stay on the taskbar line, ignore the mouse, sound effects and volume.

Sound credits: the pet sounds are short real recordings (CC0 from BigSoundBank and Freesound); the penguin's voice, `penguin_noot.wav`, was recorded by Nader Alzghoul (the owner) and is released with the project. Every speech bubble also plays a short call of the animal (at most one every three seconds; it follows the sound on/off and volume settings). Sources and licences per file: `assets/pets/sfx/CREDITS.md`.


## Build and test

```
powershell tools\make-sprites.ps1                  # only after editing assets\pets\pets.html: re-renders the pet sprites
cargo build --release          # target\release\NJ-Wallpaper.exe
cargo test                     # unit tests, the "frog never writes" gate, frog preview PNG
cargo test live_desktop -- --ignored --nocapture   # prints your real desktop icon map
powershell tools\bench-frog.ps1                     # CPU / RAM with and without the frog
```

## Updates

Releases are published here on GitHub. The app reads `releases/latest`, and when the tag is newer than
its own version it downloads `NJ-Wallpaper.exe` from the release and runs it; that copy replaces the
installed one.

## Technology

- **Rust**, using the `windows` crate for Win32 and COM.
- **Desktop layer:** a child window inside the desktop's WorkerW. It works on 26H2 and the
  classic layout, and re-attaches when explorer restarts.
- **Graphics:** one Direct3D 11 device for all screens: the GPU when there is one, WARP when not.
- **Video:** hardware decode through Media Foundation's Media Engine. Without a GPU it falls back
  to the Source Reader.
- **Stills:** decoded by WIC.
- **Settings window:** a WebView2 page (`wry`) in its own short-lived process, `NJ-Wallpaper.exe /settings`.
  Online pictures come from the sources above; no wallpaper is generated.
- **Pet art:** painted sprites rendered from one source, `assets/pets/pets.html` (open it to preview the animals).
  Frog, cricket and lizard are seen from above in 8 headings; the penguin stands upright and wiggles.
- **Pet:** drawn with Direct2D on the same device. Speech bubbles use DirectWrite in Thmanyah
  Sans, Arabic or English.
- **Icon map:** the desktop's own shell view (`IFolderView`), read-only, refreshed every 5 s on a
  background thread.

Specs and measurements: `docs/superpowers/` and `measurements/`.
