# Round 6: fixes after Nader looked at v0.2.7 (Nader 2026-12-01)

Base: v0.2.7 (`main`). Four crews, each in its own worktree and branch, each with its own `CARGO_TARGET_DIR`.
Read `handoff.md` first. The method, gates and rules of `2026-12-01-round5-brief.md` still hold: ownership, offscreen before/after renders you look at, never loosen a gate, `git -C` commits, no push or merge, Recycle Bin, no leftovers. Nader judges by eye: make each fix visible in the after-render at real size (k = 1.25), not only in numbers.

## Nader's words, per crew

### homes crew (owns `assets/pets/nests.html`, `nests.png`, `tools/make-nests.ps1`, the nest code in `props.rs`, and nest placement)
- The frog's nest is too small for him. Size each home to its animal: the sleeping animal must fit on or in it, with margin.
- Add a nest for each pet in the colony. With 2 or 3 pets, every pet has its own home, placed apart in free desktop space. Each pet sleeps in its own home. Tint each home with the same slot tint as its pet (`colony.rs`). Persist the extra nest positions in the pet state file.
- The cricket sleeping in its home looks weird. The home must match the cricket's style and the way it sleeps in it.
  - Redesign the leaf hut, or the way the cricket lies in or at it, so the sleeping pose reads as tucked in.
  - Use the cricket's existing sleep row. Do not edit `cricket.png`.

### penguin crew
- The penguin's sleeping is bad. Redo it so it reads clearly as a penguin asleep: tucked, head down or beak in the scarf, eyes shut, calm breathing.
- It must sit right at or in the igloo, at real size. The igloo art belongs to the homes crew; coordinate only through `Species::home_dy` and the penguin sprite.

### lizard crew
- The lizard's fingers are too much. Simplify the feet: fewer, cleaner toes that read at real size.
- The lizard's doodling is not right. The best one is the penguin's: copy that approach for the lizard. Study `src/pet/draw/penguin_gear.rs` and `src/pet/brain/penguin.rs`:
  - it stands beside the page, on the side the writing starts from;
  - it holds the pen at the page's near edge;
  - it scribbles a few units around that edge while the ink reveals.
- The lizard holds the pen weirdly. Give it a natural grip in its own front foot.
- In "catch the fly", the lizard does not hold the fly. It must hold the bait (fly on a thread) in its own front foot, the way the frog does now (`brain/frog.rs`, `draw/frog.rs`), and catch it with the tongue.

### cricket crew
- The cricket's pen gets taller (the drawn leg stretches). Keep the pen and leg the same length at all times; do not make them extendable. The cricket moves its body to reach instead.
- The cricket's net to catch the fly is extendable too. Fix it the same way: a fixed-length net held in its own leg.
- Do not touch the homes (the homes crew owns the cricket's sleep-in-home look).

## Gates (every crew)

Same as round 5:
- `cargo test` passes.
- The never-writes gate covers any new pet file.
- After-renders go to `measurements/ui/r6-<crew>-before.png` / `-after.png`.
- Any dev run uses `NJW_DEV=1` with a scratch `NJW_CONFIG`.
- If `cargo test` re-renders other crews' tracked images, restore them before you commit.
