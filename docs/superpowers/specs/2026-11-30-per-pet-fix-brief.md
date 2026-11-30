# Per-pet fix crews (Nader 2026-11-30)

"Run a crew on each pet to fix the imperfections and misalignments in each one independently."
There is one crew per species (frog, cricket, lizard, penguin), and each crew touches only its own species.

## Audit, then fix

Audit every pose and frame of your species, then fix what you find.

1. **Frame registration:** the body's anchor and centre must not jump between consecutive frames of a gait, or between rest, moving and eyes-closed.
   - Overlay the frames as onion skin and measure the offsets in px.
   - The target is ≤ 1 px drift of the body centre in place-holding frames.
2. **Live overlays line up with the painted sprite in every pose and heading:**
   - pupils and lids (`eyes` table in `draw.rs` `art()`);
   - mouth, tongue and beak origin (`snout`);
   - food position;
   - night cap;
   - mood and shake marks;
   - bubble anchor.
3. **Ground shadow:** sits under the body, has the body's shape, and turns with the heading. There are no floating or offset shadows.
4. **Edge bleed and clipping:** no pose touches or is cut by its cell edge.
   - Keep at least a 4 px transparent gutter inside every cell.
   - Shrink or re-pose the art if needed.
   - Sample the sprite with the source rect inset by 0.5 px, so linear filtering never reads the neighbouring cell.
   - Measure with `bleed.py`-style checks: alpha in a 2 px band at the cell edges must be 0.
5. **Rotation pivot and scale:** these must be consistent, so turning in place does not swing the body around.
6. **Hit mask matches the drawn sprite.**
7. **Art imperfections:**
   - stray pixels, halos and dark fringes from premultiplied alpha;
   - uneven line weight;
   - asymmetric eyes;
   - limbs detached or overlapping wrongly.

   Keep the approved painted look. Use no AI image model. The art source stays `assets/pets/pets.html`, rendered by `tools/make-sprites.ps1`. Render only your species, one headless Edge run at a time.

## Deliverables per crew

- `measurements/ui/<species>-fix-before.png` and `<species>-fix-after.png`: contact sheets with onion-skin overlays and the overlay anchors drawn as dots.
- A table of every issue found: pose, what was wrong, the measurement before and after.
- Tests:
  - registration drift per gait is ≤ 1 px;
  - gutter alpha is 0;
  - overlay anchors fall inside the eye and mouth regions of the sprite alpha.

## Rules

- **Your files only:**
  - your species' block in `pets.html`;
  - your rows in the `draw.rs` art table and layout;
  - your sheet `assets/pets/<species>.png`;
  - your tests.

  Never touch another species. Shared code changes, such as the 0.5 px inset, go in only one crew: the FROG crew does the shared ones. The other crews do not repeat them.
- **Worktree:** your own, with your own `CARGO_TARGET_DIR` in Temp. Debug builds only. Dev runs use `NJW_DEV=1` and their own `NJW_CONFIG`.
- **Captures:** window-only, or offscreen renders.
- **Gates:** `cargo test` passes; anti-sabotage is run before each commit; deletions go to the recycle bin.
- **Commits:** the trailer is `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never merge or push.
