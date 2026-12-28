# Pets, round 7: from flat sprites to 3D

The bar: the hero GIF (`assets/hero.gif`), the orange frog against the glass. The app's own pets, homes, interactions and
story come up to it, and every loop ends on the frame it started from.

## Story

The four live on the other side of your desktop's glass, and each season reaches them through it: spring as fog, summer as
heat, autumn as falling leaves, winter as frost. They take your icons for landmarks and are sure they run the place; when the
show is over, each one goes home.

| Pet | Flaw | Signature loop | Its home, by itself |
|---|---|---|---|
| Frog, spring | Nosy | Presses its belly to the glass, one slow blink, leaves a fog mark | The lotus closes over a warm light at night, opens in the morning |
| Cricket, summer | Show-off | Plays, strikes a pose, sees nobody is watching, starts again | The leaf tent breathes in the wind, a dew drop rolls off |
| Lizard, autumn | Possessive | Basks, turns its head to you, closes one eye | The rock shimmers with heat, a leaf slides off it |
| Penguin, winter | Clumsy and proud | Stands tall, wobbles, ends on its belly, checks who saw | The igloo puffs, an icicle grows and drops |

## Interactions, in build order

1. Frog and an icon: pulls it with both hands, slides back, sits down. The icon never moves.
2. Cricket plays, the frog covers its ears, then bobs along.
3. Cricket lands on the lizard's rock; one look and it leaves.
4. Penguin follows the cursor, overshoots, slides into its igloo.
5. Frog and penguin: the ball goes the wrong way.
6. Cricket jumps at the clock and always misses the second.

Scribbles, food sharing and renaming stay as they are; renaming becomes rarer.

## What must read at 150 px

- Big dark eyes, thick limbs, wide flat pads. Broad highlights, no fine detail: it turns to noise at this size.
- Each picture is judged beside `tools/hero/art/*.webp`, never beside the old sprite.
- A loop has a reason to start and an end: the pet chose something, did it and went home.

## How it is made

- One file per pet (`frog.py`, `penguin.py`, `cricket.py`, `lizard.py`): its poses as numbers, its skin, its home, and `SHEET`, the rows in the
  order `row_of` in `src/pet/draw.rs` reads them. The frog's home is `lily.py`.
- Sculta (Rust, no window) joins the shapes into one skin. Blender paints, lights and renders it. The light stays at the top left for every heading.
- About 5 seconds a pose on an RTX 2060. The number of shapes sets the time: keep a pet under 300 balls.

Render again, from the repository's folder:

```
bash tools/pets3d/bg.sh frog a_lib.py frog.py sheet.py       # every cell, on the render PC (a small file with ONLY = {'idle'} before sheet.py: some rows)
scp "deskb:O:/Burrito/projects/NJ-Wallpaper-pets/frog/out/sheet/*.png" <folder>/
uv run --with pillow --with numpy python tools/pets3d/build_sheet.py <folder> frog
uv run --with pillow python tools/pets3d/build_nest.py tools/pets3d/nest_penguin.png penguin    # a home into nests.png
uv run --with pillow python tools/site-sprites.py            # the website's copies
bash tools/pets3d/film.sh friends.mp4                        # the six scenes, from the app's own minds and painter
```

`serve.py` and `go.sh` do the same in an open Blender window, to watch a pet being built.

## In the app

- Cells are 160 px, 8 headings (penguin: front, side, back). Eyes, lids, cheeks, pen arms and the night cap are drawn live on the anchors in `Art`.
- Sheets are block-compressed when loaded (`src/pet/bc3.rs`): the four animals together take about a third of the memory they did
  (test `ram_of_the_pet_layer`, private: 60 MB before, 22 MB now).
- A home's moment repaints 20 times a second for 2.8 s in every 90.
