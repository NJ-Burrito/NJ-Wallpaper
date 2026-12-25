# Hero GIF: "Try to catch it", on a live wallpaper

Concept B (chosen by Nader, 2026-12-02), with the wallpaper itself as the lead feature.
Rendered with HyperFrames (deterministic: every frame is a function of time), then turned into a GIF.
Source: `film/` (render: `node <hyperframes skill>/scripts/plugin-cli.mjs render --quality delivery --output ../hero.mp4` in `film/`), GIF commands below.

## Numbers

| | |
|---|---|
| Render | 1920×1080, 30 fps, 9.6 s, one seamless loop |
| GIF | 960×540, 15 fps, 256-colour palette from the whole clip, target ≤ 8 MB, `assets/hero.gif` |
| Pets | the app's own sprites, eyes, cheeks, shadows and gaits (`docs/site/pet.js`, made time-pure for the render) |
| Wallpaper | two designed animated wallpapers, `assets/wallpapers.js` (Nader 2026-12-02: a designed mock, not footage): A a night pond, B a noon field; pure functions of time, 9.6 s loop |
| Type | NJ Sans (labels), NJ Serif Display (end label); copy the two variable woff2 from `docs/site/fonts/` into `film/assets/fonts/` |

## Shots (seconds)

| # | Time | What happens |
|---|---|---|
| 1 | 0.0–1.2 | Windows desktop. Wallpaper A plays (the night pond, moving slowly). Icons in the left column: Holiday, Report.pdf, Recycle Bin. A plain taskbar with the NJ-Wallpaper tray icon. The frog sits on the wallpaper, eyes on the cursor. |
| 2 | 1.2–2.6 | The cursor glides in. The frog crouches and makes a long, high leap away. Cheeks jiggle on landing. |
| 3 | 2.6–3.8 | The cursor follows. A second leap, landing beside the Recycle Bin. |
| 4 | 3.8–5.6 | Caught: the frog dangles under the cursor and kicks while it is lifted. Let go: it falls and lands with a squash. |
| 5 | 5.6–6.6 | It turns its back. Bubble «#@!». |
| 6 | 6.6–8.2 | The cursor right-clicks the tray icon. The real tray menu opens; «Next wallpaper» is hovered and clicked. Wallpaper A crossfades to wallpaper B. The frog turns round to look. |
| 7 | 8.2–9.6 | A small label fades in at the bottom left: «NJ-Wallpaper · live wallpaper for Windows». The frog walks back to its start spot; wallpaper B crossfades back to A so the loop joins. |

## Defaults banned

- No logo slam, no zoom-in on the logo, no "Download now" card.
- No glowing aurora blobs or smooth gradients: flat tones that survive a 256-colour GIF.
- No made-up tray items: the menu is the README's (Pause/Resume, Mute, Volume, Next wallpaper, Desktop pet, Playback rules, Quality, Settings, Check for updates, Quit).

## Gates

- `npx hyperframes check --json` clean.
- Snapshot review at 0.6, 2.0, 4.6, 6.0, 7.4 and 9.0 s before the full render.
- The GIF's first and last frames match (seamless loop), and its size is ≤ 8 MB.

## GIF commands (in tools/hero)

```
ffmpeg -i hero.mp4 -vf "fps=15,scale=960:540:flags=lanczos,palettegen=max_colors=256:stats_mode=full" palette.png
ffmpeg -i hero.mp4 -i palette.png -lavfi "fps=15,scale=960:540:flags=lanczos[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" -loop 0 ../../assets/hero.gif
```

Result 2026-12-02: 4.6 MB, 144 frames, loop seam 0.9 against a normal step of 0.38 (mean pixel difference).
