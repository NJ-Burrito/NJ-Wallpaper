# Pets round 3: over the icons, file play, nests, tools (Nader 2026-11-30)

Nader's words: the pets usually go behind the folders and files on the desktop; make them have custom
interaction with each type of file, per pet, based on their personality; they (and their text bubbles)
go over the files. Each pet has a nest/home icon it can relocate in free desktop space whenever it wants,
that matches its behaviour (its home and bed). They have tools to play, hunt, scribble with markers on the
desktop, or change files' appearance; all of it goes back to default as soon as he switches them back to normal.

## Hard limit (unchanged): pretend-only

Nothing touches a real file, icon, icon position or the registry. Scribbles, costumes, the nest and
"changed appearance" are drawn on a transparent overlay above the icons. The existing "never writes" gate
in `pet_checks.rs` must still pass and is extended to the new modules.

## 1. Over the icons, under the apps

- **Current state:** the pet is drawn on the wallpaper surface, behind the icons.
- **New layer:** a per-pixel-alpha layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`)
  sits above the desktop icon view (SHELLDLL_DefView) but below every normal app window. It is owned by or
  parented under the desktop so that Win+D, Show desktop and maximised apps cover it.
- **What it draws:** the pets, their bubbles, nests, scribbles and costumes.
- **Clicks:** they pass through everywhere except the pet's own pixels, where the existing poll logic still picks it up.
- **Fallback:** if the overlay cannot be created, behind-the-icons drawing stays.
- **Setting:** "Walk over icons" (default on).
- **Cost:** keep it light. Redraw only dirty rects, and update the layered window only when something moved.

## 2. Per-file-type play, per personality

Use `icons.rs` kinds (folder, image, video, audio, document, archive, exe/shortcut, recycle bin, …).
Each species gets its own verb per kind, matching its personality:

| Species | Personality | Example verbs |
|---|---|---|
| Frog | playful, sleepy | hops on folders, sits on images like lily pads, croaks at audio files |
| Lizard | curious, sunbather | basks on images, sniffs documents, hides behind archives |
| Cricket | musical, jumpy | chirps along on audio, jumps between shortcuts |
| Penguin | tidy, social | stacks or "sorts" (visually only) a pile, slides across videos, peeks into folders |

Bubbles name the file ("Comfy, this Holiday folder").

## 3. Nest / home

- One nest per species, drawn: lily-pad bed, warm rock, leaf hut, snow igloo.
- It sits in free desktop space (not on an icon), and the pet relocates it sometimes by carrying or pushing it, animated.
- The pet sleeps there at night and goes home when tired or angry.
- The nest position persists in the pet state file, not as a desktop file.

## 4. Tools

Per species:
- **Play:** ball, leaf, snowball.
- **Hunt:** net, tongue lure.
- **Markers:** scribble doodles, hearts, footprints and squiggles on the overlay. Strokes are animated, and the pet holds the marker.
- **Costumes / "change file appearance":** hats, stickers and tint over an icon's rect, on the overlay only.

Rules for the tools:
- Every scribble and costume is tracked.
- **"Back to normal":** a tray item and a settings button, plus turning the pet off. It clears everything at
  once (animated wipe), and the pets stop using tools.
- **Setting:** "Tools and mischief" on/off and a "Mischief level" slider.

## 5. Status

Mood and hunger already come from round 2. The tools and play change mood and hunger: play makes it happy,
a hunt makes it hungry and then fed.

## Gates

- `cargo test` passes.
- The "never writes" gate covers the new files.
- The overlay is created and destroyed cleanly (no leftover window after quit).
- Measure RAM and CPU for the overlay layer.
- Captures are window-only.
- Dev runs use `NJW_DEV=1` with their own `NJW_CONFIG`.
