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

- `frog.py`: a pose is a few numbers (hips, knees, wrists), so any in-between frame can be made.
- Sculta (Rust, no window) joins the shapes into one skin. Blender paints, lights and renders it. The light stays at the top left
  for every heading.
- About 5 seconds a pose on the RTX 2060. The shapes' count sets the time: keep a pet under 300 balls.
- `go.sh a.py b.py` runs files in the open Blender on the PC. `loop.py` renders the proof loop.

## Contract with the app (not started)

- Cells stay 160 px, 8 headings (penguin: 3 views). Rows and anchors: `Art` and `row_of` in `src/pet/draw.rs`.
- Eyes, lids, the frog's cheeks, pen arms and the night cap are drawn live today. They are restyled in the same change, or a flat eye
  sits on a painted body.
- Memory: a cell is 100 KB decoded. The frog has 48 today (4.9 MB); smooth hops need about 170 (17 MB). Try block-compressed
  textures first (about a quarter of that). The proof loop uses 42 frames, 20-degree turns and
  ten frames a hop, and its outline and shadow are added by `compose.py`; the app has none of that yet. Measure before release: the README publishes the app's numbers.
