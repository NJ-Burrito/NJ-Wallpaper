# Round 5: per-pet polish and the colony (Nader 2026-12-01)

Base: v0.2.6 (`main`). Five crews, each in its own worktree and branch, each with its own `CARGO_TARGET_DIR`.
Read `handoff.md` first. The per-pet audit method of `2026-11-30-per-pet-fix-brief.md` still applies: overlay the frames, measure the offsets in px, and render before/after images offscreen and look at them.

## Nader's words, per crew

### frog crew
- The frog's doodling and hunting are off.
- The frog's feet are off.
- The frog's limbs are too small: make them bigger and chunkier.
- Add jumping sounds, like steps, to the frog AND the cricket. This crew owns all jump/land sounds for both animals, in `sound.rs`.

### cricket crew
- Improve the chirping animation. The wings look off.
- Its moods and faces sit too far from the model and are too small.
- The marker doodle is off: the hand it uses is not its hand.
- Its sleeping pose is off.

### lizard crew
- Improve the lizard's feet.
- Its mood and face marks are too far from the model and too small, as for the cricket.
- Its marker doodle has the same problem: wrong hand, and off the hand.

### penguin crew
- The net (hunting gear) is off from his hand. The doodle marker is off from his hand.
- His sleeping pose is off.

### colony crew (AI, interactions, social life)
When Nader has more than one pet (`pet.count` 2 or 3), each pet needs its own personality, social behaviour and identity.
- Design it once and reuse it across species, copied between pet types, to cut the workload. The second and third pet of any species get the same personality and social algorithm across types, so the colony is richer.
- Personalities change how the pets meet, greet, play together, follow, avoid, share food, sleep near each other, and scribble about each other.
- Colour variants: the main pet keeps its colours. The second is a **brighter** variant (the kinder one). The third is a **dimmer, darker** variant (the grumpier one).
  - Tint at runtime, a hue-preserving lightness/saturation shift in the painter. Do not add new sprite sheets.
  - Faces, marks and gear stay readable.
- Names: each pet gets its own name and signature, from the existing per-species name plus a variant (e.g. "Froggo", "Froggo Jr", "Old Froggo"; Arabic too).
- The settings page and previews show which pet is which.

## Rule for every marker and gear (Nader)

The marker must NOT follow the line of the doodle. It is enough that the pet scribbles in the area it is doodling around, with its own hand.
- The pen sits in the pet's actual front hand/paw/flipper in every heading.
- The hand makes small scribble motions around the area of the stroke while the stroke reveals.
- The stroke is drawn at a reachable spot in front of the hand.
- The same rule applies to hunting gear (net, lure): attached to the hand that holds it.

## Ownership, to keep the merges clean

- `assets/pets/pets.html`: each species crew edits only its own species' drawing function(s) and helpers it alone uses. A shared helper is copied, not changed.
- `src/pet/draw.rs` and `src/pet/draw/props.rs`: per-species tables and branches only. If a crew needs a shared change, it adds a new per-species function and calls it from its own branch.
- Sheets: re-render only your own (`tools/make-sprites.ps1 -Only <name>`). Keep the ROWS/layout; never loosen `pet_checks`, `penguin_checks`, `lizard_checks`, `pet_cricket_checks`.
- The colony crew owns `brain.rs` social logic, a new `src/pet/colony.rs`, config/settings for colony display and the tint in the painter. It does not touch species art.

## Gates (every crew)

- `cargo test` passes.
- The never-writes gate in `pet_checks.rs` covers any new pet file.
- Before/after renders go to `measurements/ui/r5-<crew>-before.png` / `-after.png`, made offscreen with the real painter, and you look at them.
- Sounds: real recordings, licence-clean (CC0 preferred), matched to the format of the other sfx, credited in `assets/pets/sfx/CREDITS.md`. Use the `nj-real-sound` skill. Compare by spectrum; nobody can hear them.
- Any dev run uses `NJW_DEV=1` and `NJW_CONFIG=<scratch file>`, and is closed afterwards. Leave no processes running.
- Deletions go to the Recycle Bin, never `rm -rf`.
- Commit with `git -C <abs path> commit` (a hook requires `-C`). Do not push or merge.
- If the anti-sabotage hook flags a legitimate change, accept it in the message with `-m "sabotage-accept: RULE:path=<reason>"`, one `-m` per finding.
- End commits with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Public repo: no real desktop file names and no client names in fixtures or images.
