# theme-design — the SSD Cloner macOS glass design system

This folder is the **complete, self-contained design language** behind
SSD Cloner by Don PELY's UI (light, frosted-glass, macOS/iOS inspired).
It exists so that any AI or human designer can be pointed at this folder
and asked to *"redesign this app to look exactly like this"* — and
succeed without guessing.

## How to use this folder

Read in this order:

1. **`DESIGN-SYSTEM.md`** — the full knowledge base: principles, tokens,
   layout, components (cards, tiles, segmented controls, switches,
   buttons, pickers, modals), the mirrored pink/blue chart, motion,
   platform notes, copy rules, and the pre-flight checklist.
2. **`tokens.css`** — copy-paste CSS custom properties + the core
   component classes (panel, cards, tiles, segmented control, switches,
   pills, peak pills, pickers). Start from this file; override only the
   `--td-*` variables for a new app's brand tint.
3. **`screenshots/`** — pixel targets from the real app: dashboard home,
   backup, clone & migrate, settings. If your output doesn't look like
   these at a glance, you're not done.

Then apply the system to the target app:

- Keep the target app's **information architecture** (its features/data);
  replace only its **visual language** with this system.
- Preserve every existing functional control and behavior; restyle,
  don't remove. Replace web `<select>` dropdowns with picker cards —
  never ship native selects in this design language.
- **Process rule (from the project that produced this):** do the work
  through the 100x system — small verified steps, screenshot QA every
  screen, log decisions as you go. See "Build procedure" in
  `DESIGN-SYSTEM.md` §10.
- Verify visually (screenshot every screen) before declaring done.
  Corners, peak-pill overlaps, and bottom edges are where regressions
  hide.

## The one-sentence version

Light translucent frosted panels with generously rounded white cards,
colored PNG icon tiles, iOS switches, macOS segmented controls,
tabular numerals, and mirrored pink-up / blue-down bar charts —
everything visible at once, no scrollbars, no top bar, nothing clipped,
every corner rounded, buttons bold and centered, no bracketed label text.

## Provenance

Distilled from SSD Cloner v1.x (Tauri 2 desktop app, Windows/macOS/Linux),
which itself adapted the owner's NetMonitor `theme-design` system
(same author, same GPL-3.0-or-later license as this repo). Treat the
CSS/tokens as reusable boilerplate for any app.
