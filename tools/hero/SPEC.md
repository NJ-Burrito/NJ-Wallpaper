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
| 0.3 | The frog comes out of the depth. |
| 1.1 | It lands flat on the pane, eyes down on the folder; the icons do not move. |
| 1.9 | The bubble over the folder: the app's own rename, «HolidayFrog». Breath fogs the glass. |
| 3.5 | It slides down; the toe pads wipe trails. |
| 6.6 | It lets go. |
| 6.9 | One short beat, «On your desktop»: the app's sprite jumps to the folder and renames it. |
| 8.7 | It fades; frame 9.0 is frame 0. |

The videos, posters, gif and cards start at 2.4 s, so the first picture anyone sees is the pressed frog, and it stays
pressed for about 60 % of the loop.
The words are live NJ-Font type; the art holds none. Budgets and the loop seam are asserted by the build.
