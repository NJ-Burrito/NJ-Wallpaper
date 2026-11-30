# NJ-Wallpaper settings window: redesign direction ("Dusk Horizon")

Brand crew, 2026-11-30. For the agent that applies it after the merge. Files beside this one:
`tokens.css` (drop-in tokens), `settings-mock.html` (static mock; `?lang=ar&theme=light&tab=playback&bare=1`),
`mock-en-dark.png`, `mock-ar-dark.png`, `mock-en-light.png`, `mock-ar-light-pet.png`, `mock-en-dark-states.png`, `logo-sheet.png`.
Not to edit here: `src/settings/ui/*` (the mock is the spec; the apply step rewrites those files).

## 1. Decisions in short

1. **Theme:** teal-ink surfaces + one coral accent (the sun in the logo). Replaces green-on-navy pills.
2. **Navigation:** a **side rail** with five destinations, not top tabs. Reasons in section 3.
3. **Footer:** `Quit` and `Close` are the last row of a fixed-to-viewport grid; only the content pane scrolls. Section 4.
4. **Tabs are re-cut:** Library · Online · Playback · Desktop pet · About & updates. The per-screen switcher is a toolbar under the title, shown only where a screen matters (Library, Playback).
5. **Type:** Thmanyah Sans for everything (it carries Arabic and Latin), Segoe UI Variable/Segoe UI fallback. Never Cairo. No font file is bundled or linked.
6. **Controls:** selected = raised chip with a coral underline (not a filled coral pill). Solid coral is for ONE primary action per view.
7. **Motion:** 120 ms hover/press, 180 ms select/toggle, 240 ms pane change (fade + 8 px rise); all ease-out, nothing linear, reduced-motion zeroes it. `motion_lint.py`: PASS.
8. **Icons:** 24-grid Lucide-style strokes (1.75, round), hand-placed in the mock's `<symbol>` sprite. No emoji, no icon font.
9. **RTL:** logical properties only (`inline-start/end`, `margin-inline`); the rail sits on the start side, so it flips right in Arabic.
10. **Both themes:** dark default, light via `prefers-color-scheme` or `[data-theme=light]`; contrast measured, section 6.

## 2. Theme "Dusk Horizon"

Source: the new logo (`assets/logo.svg`). Family frame is shared (rounded tile, top-left light, glossy ice tiles);
the accent is the tool's own, as amber is NJ-Sort's, cyan NJ-Flush's and lime NJ-Kit's.

| Role | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#08161C` | `#E9F0EE` | window canvas |
| `--rail` | `#0B1D24` | `#F4F8F6` | rail and footer bar |
| `--surface` | `#0F2630` | `#FBFDFC` | cards |
| `--raise` | `#143340` | `#EEF4F2` | hover, inputs, selected chip |
| `--sunk` | `#07131A` | `#DDE8E5` | tracks, wells |
| `--text` / `--mute` / `--faint` | `#E8F2F3` / `#9CB4B8` / `#86A0A5` | `#0B1D24` / `#46606A` / `#566E77` | faint = captions only |
| `--acc` | `#FF7A5C` | `#FF7A5C` | fills, ring, selection |
| `--acc-text` | `#FF8E74` | `#B63A22` | accent as text or icon |
| `--on-acc` | `#1D0C08` | `#1D0C08` | text on a coral fill |
| `--live` | `#5ED6B8` | `#0B7A60` | running / playing (mint) |
| `--danger` | `#F0627A` | `#B8243F` | Quit, errors (rose-red, kept apart from coral) |

Coral is never used for status; mint says "running", rose-red says "stop". Colour is never the only signal:
the current thumbnail also gets a check badge, errors also get hatching and text.

## 3. Navigation: why a side rail

Today three tab rows stack (sections, screens, Online sources) and eat 140 px of a 680 px window before any content.

- **Rail (chosen).** Five peer destinations with an icon and a label read at a glance (Hick: 5 is fine) and use the width the
  window has plenty of. It frees the horizontal axis for the two things that really are horizontal: the screen switcher and
  the Online source switcher. It mirrors for Arabic with no extra work (start side). Below 820 px it collapses to a 64 px icon rail
  with tooltips; the window minimum (720) still works.
- **Top segmented control (rejected).** Fine for three tabs, but five labels incl. "Desktop pet" and Arabic "حول والتحديثات" overflow at 720 px,
  and it would still need a second row for screens and a third for Online sources.
- Selected item: `--acc-wash` background, `--acc` bar on the start edge, icon in `--acc-text`. Keyboard: Up/Down moves, Enter selects,
  `role=tablist aria-orientation=vertical`.

Content map: **Library** (now-on hero, grid, folder, add files) · **Online** (source switcher: Wallhaven, NASA, Animated, Wallpaper Engine) ·
**Playback** (Fit, Quality, auto-pause toggles, Start with Windows, software-mode note; moved out of Library so Library is just "pick") ·
**Desktop pet** (unchanged controls) · **About & updates** (version, check now, auto-check, the NJ family, credits).
Language (Auto / English / العربية) lives at the rail foot, always reachable, never in the way.

## 4. Pinned footer: what prevents the jump

The bug (footer floating mid-window with a blank area below) comes from the page height depending on `html/body {height:100%}` while
content sections hide and show. The mock removes the dependency:

```css
.app   { position: fixed; inset: 0;                 /* the viewport, whatever html/body measure */
         display: grid; grid-template-columns: var(--rail-w) minmax(0,1fr); }
.stage { display: grid; grid-template-rows: auto minmax(0,1fr) auto;   /* header / pane / footer */
         min-width: 0; min-height: 0; }
.pane  { min-height: 0; overflow-y: auto; }          /* the ONLY scroller */
```

Rules: no `height:100%` chain, no `flex:1` guesses; `minmax(0,1fr)` + `min-height:0` is what lets the pane shrink and scroll instead of
pushing the footer; the footer is a grid row, so a short page (see `mock-ar-light-pet.png`) still has it at the bottom.
Cause not reproduced in this crew (the window was not run live); the layout above is correct by construction and the
apply step must re-check it at 720×520 and 960×680 with a short and a long page.

## 5. Type, spacing, states

- Scale (px): 11 caption · 12.5 helper · 14 body · 16 card title · 20 page title · 26 About hero. Arabic line-height 1.7, Latin 1.5.
- Spacing 4-px base (`--s-1`..`--s-10`); card padding 16×20, pane padding 24, card gap 16; radii 8 / 12 / 16 / pill.
- Paths, sizes and the version use `Cascadia Mono` (tiny, LTR-isolated with `<bdi>`/`.ltr`).
- States (all in `mock-en-dark-states.png`): **hover** raises one surface step; **press** sinks one step + `scale(.97)` (L1);
  **focus** is a 2 px gap + 2 px coral ring (`--focus`), keyboard only (`:focus-visible`); **disabled** is 45 % opacity, no pointer;
  **selected** = chip + coral underline / check badge. Every target is at least 44×44 CSS px via padding (L14).
- Thumbnails: rest, hover (lift 2 px), current (coral ring + check), error (hatched + "Can't play this file").
- Motion laws checked: L3 one primary motion at a time, L6 ease-out, L9 all under 300 ms, L14 hit areas, L20 rail and toggles are used often so they only fade 120-180 ms, L25 one solid-coral primary per view.

## 6. Contrast (measured, WCAG)

Dark: text/surface 13.7, mute 7.2, faint 5.7, acc-text 7.0, danger on rail 5.5. Light: text 16.9, mute 6.5, faint 5.3, acc-text 5.7, live 5.2 (`#0B7A60`), danger 5.8.
On-accent text on coral 7.4. Coral against a dark surface (ring, toggle track) 6.1, above the 3:1 non-text floor.

## 7. Generic defaults avoided (and what replaces them)

| Avoided | Instead |
|---|---|
| Inter / Roboto / system-ui as the face | Thmanyah Sans (installed per user, not bundled), Segoe UI Variable fallback |
| Green-on-navy accent pills; purple-blue "AI" gradients; neon glow | One coral on teal-ink; mint only for "running" |
| Filled accent pill for every selected tab | Raised chip + coral underline; one solid-coral primary per view |
| Three stacked tab rows | Side rail + one contextual toolbar |
| Identical card-in-card boxes with heavy borders | Hairline borders at 10 % + one surface step, 16 px radius |
| Emoji or checkmark glyph as icons (`✓`) | Inline SVG strokes; check is a drawn path |
| Stock photo / AI imagery for thumbnails in the mock | CSS-only scenes; the product shows the user's real files |
| Pure black or pure white surfaces | Tinted ink (`#08161C`) and tinted paper (`#E9F0EE`) |
| Bouncy easing, 400-600 ms transitions | `cubic-bezier(.22,1,.36,1)`, 120-240 ms |

## 8. Apply notes (for the agent after the merge)

- Replace the `:root` block of `src/settings/ui/style.css` with `tokens.css`; rename the old vars (`--card`→`--surface`, `--card2`→`--raise`, `--mut`→`--mute`, `--acc-d`→`--acc-press`, `--bad`→`--danger`).
- Header becomes the rail brand + the content header (title, one-line sub, status dot); the fake CSS `.mark` becomes the logo (`assets/logo-small.svg`, inlined; the exe icon is already `assets/app.ico`).
- `sec_*` stays; add `sec_playback`, `sec_about`, `upd_*`, `startup`, `family`, `credit` strings (EN + AR drafted in the mock's `T` table; run `nj-proofread` on the Arabic).
- "About & updates" has no backend yet (no updater in `src/`); ship the pane with version and credits, hide the update rows until an updater exists.
- Move Fit, Quality, auto-pause and autostart out of the Library section into Playback; the "Now on Screen N" bar becomes the Library hero.
- Keep `bdi`/`.ltr` for paths and numbers; keep `data-i` hooks; the mock's `data-t` is only its own demo i18n.
- Re-check: the pinned footer at 720×520, Arabic mirroring of the rail indicator, `prefers-reduced-motion`, the 820 px compact rail.

## 9. Not verified

Run live in the WebView2 window; real scrolling with 200+ thumbnails; Thmanyah Sans rendering inside WebView2 (the mock renders it from the installed fonts in headless Edge); the Arabic strings by a proofreader.
