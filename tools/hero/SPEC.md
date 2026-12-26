# Hero loop: "Against the glass"

One idea: the pet lives behind your icons. First the hook (the frog's belly against the back of the screen), then a cut to
what the app really draws (its own top-down sprite on the wallpaper, under the icons).

## Rebuild

```
node tools/hero/build.mjs            # loop (site mp4 + webm, en + ar), README gif, banner, posters, share cards
node tools/hero/build.mjs stills     # only the pictures
```

Needs Chrome, ffmpeg and Playwright (`PLAYWRIGHT=<folder of the package>` when it is not installed beside the repo).
New paintings: `uv run --with pillow --with scipy python tools/hero/art.py <folder with wp-frog/penguin/lizard/pond.png>`, then retune
`PADS` (the toe pads, used by the slide trails) in `film/index.html`.

## The loop (9 s, `render(t, layout, lang)` in film/index.html)

| Time | Beat |
|---|---|
| 0.0 | Desktop icons over the pond. |
| 0.5 | The frog comes out of the depth. |
| 1.35 | It lands flat on the pane; the icons do not move. |
| 2.3 | The bubble over the folder: the app's own rename, «HolidayFrog». Breath fogs the glass. |
| 3.25 | It slides down; the toe pads wipe trails. |
| 4.6 | Cut: «On your desktop», the app's sprite jumps to the folder and renames it. |
| 8.35 | It fades; frame 9.0 is frame 0. |

The videos, posters, gif and cards start at 2.8 s, so the first picture anyone sees is the pressed frog.
The words are live NJ-Font type; the art holds none. Budgets and the loop seam are asserted by the build.
