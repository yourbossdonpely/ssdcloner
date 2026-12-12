# Design System — macOS frosted glass (SSD Cloner formulation)

The complete visual language behind SSD Cloner by Don PELY, distilled
from its v1.x implementation (itself adapted from the owner's
NetMonitor theme-design system). Everything an agent needs to rebuild
any app in this exact look lives in this file plus `tokens.css` and
`screenshots/`.

## 1. Principles

1. **Glass, not chrome.** One translucent panel *is* the window shape;
   content sits on opaque-ish white cards. No retro top bar, no separate
   header strip — the glass connects sidebar through content seamlessly.
2. **Everything visible at once.** Single-screen apps: the window never
   scrolls and no scrollbar is ever drawn. Size content to fit (compact
   density, two-column grids); long lists may scroll *invisibly* only.
3. **Corners are sacred.** Outer radius (24px) > card radius (18px) >
   control radius (9–15px), concentric. Nothing touches or crosses a
   card/window edge; charts, pills and text live inside padded bounds.
   Bottom corners as finished as top corners (use the inset-4px panel
   technique in §3 so window clipping can't square them off).
4. **Color is meaning.** Blue `#0A84FF` = down/primary/enabled. Pink
   `#F04E8B` = up. Green `#34C759` = on/success. Red = danger. Gold is
   reserved for the *brand mark only* (logo artwork), never UI chrome.
   Icons are saturated; surfaces are not.
5. **Type is system type.** Native OS stack per platform (SF Pro on
   macOS, Segoe UI on Windows, Inter/Noto on Linux), compact desktop
   sizes, tabular numerals for every number, sentence-case labels.
6. **GUI, not web.** Real picker cards, segmented controls, path rows
   and native dialogs. Never `<select>` dropdowns, never long stacked
   web forms, never parenthetical label text in brackets.
7. **Legibility floors.** Smallest text 10.5px; secondary text no
   lighter than `#55555C` on light cards. If it squints, it's wrong.

## 2. Tokens

Exact values live in `tokens.css` (`--td-*`). The ones that matter most:

| Token | Value | Use |
|---|---|---|
| `--td-down` | `#0A84FF` | primary buttons, down bars, selection |
| `--td-down-deep` | `#0066CC` | down text on tint fills |
| `--td-up` | `#F04E8B` | up bars, up accents |
| `--td-up-deep` | `#C2255C` | up text on tint fills |
| `--td-green` | `#34C759` | switch ON, success |
| `--td-red` | `#D70015` | danger text |
| `--td-text` / `--td-secondary` / `--td-muted` | `#1D1D1F` / `#55555C` / `#6E6E73` | text hierarchy |
| panel material | `rgb(242 242 245 / .82)` | window background |
| card fill | `rgb(255 255 255 / .68)` | cards/tiles |
| hairlines | `rgb(0 0 0 / .05–.1)` | borders/dividers |

Semantic gradients (icon tiles, bars): blue `#3DA9FF → #0A6CFF`,
pink `#FF7EB0 → #F04E8B`, violet `#BF8FFF → #8A5CF6`, grey `#E9E9EE → #D9D9E0`.

### Typography

Stack: `-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif`;
`font-variant-numeric: tabular-nums` on all figures.

| Role | Size / weight |
|---|---|
| App/page title | 22–24px / 700–800 |
| Card headings | 15–17px / 700 |
| Tile value | 16px / 700 |
| Body / rows | 13–13.5px / 400–600 |
| Labels | 11–12.5px muted |
| Micro (axis, pills) | 10.5px / 600–700 |
| Summary section headings | 10.5px / 700 uppercase, tracking .07em, `#6E6E73` |

### Geometry

- Window panel: **inset 4px** (`position:absolute; inset:4px`), radius
  **24px**, panel shadow. Never `height:100vh` + margins.
- Radii: window 24px, cards/tiles **18px**, inline pills 14–15px,
  status pills 999px, icon tiles 8–16px squircles, round buttons 50%.
- Spacing: panel padding 16–22px; card padding 14–20px; gaps 8–16px;
  list-row padding ~10px vertical. Compact density beats airy web spacing.
- Shadows: panel `0 18px 44px rgb(0 0 0/.28)` + inset top highlight;
  cards `0 1px 3px rgb(0 0 0/.05)` + `inset 0 1px 0 rgb(255 255 255/.8)`.

## 3. Layout

One window, three zones (dashboard mode):

```
┌─────────────────────────────────────────────────────────┐
│ [logo] App name        (no top bar — glass is continuous)│
│ ┌────────┬──────────────────────────────┬─────────────┐ │
│ │ side-  │  chart card (first, on top)  │  Summary    │ │
│ │ bar    │  action cards 2x2            │  rail       │ │
│ │ nav    │                              │  stats      │ │
│ │ icons  │                              │  storage    │ │
│ └────────┴──────────────────────────────┴─────────────┘ │
│  version · status (sidebar footer, small, muted)        │
└─────────────────────────────────────────────────────────┘
```

- **Sidebar**: frosted, transparent over panel material, hairline right
  border. Rows = colored PNG icon tile (36px) + label. Active row =
  white pill with soft shadow sliding to the item (the *only* moving
  indicator; transform transition, no decorative looping animation).
  Permanent — never collapsible. Footer holds version + status notes.
- **Main**: page title, then content. Dashboard Home = activity chart
  card first, action cards below, Summary rail right (sticky).
- **Other pages**: two-column grids (source/destination, options) so
  everything fits one screen; sticky bottom action bar is *static*
  (in-flow) — never overlay content.
- Window default 1440×900 (min 1080×680). Content must fit without
  scrolling at that size; below ~1120px rails stack under main.

## 4. Components (recipes)

- **Cards**: white 68% fill, 18px radius, hairline border, soft shadow,
  `overflow:hidden` so nothing escapes the rounded bounds.
- **Icon tiles**: 34–64px saturated gradient squircle PNG with white
  glyph (generated artwork, distinct hue per destination: home gold,
  backup blue, restore green, clone violet, reports orange, recovery
  red, tools teal…). Never emoji, never grey boxes.
- **Segmented controls** (macOS): track `rgb(0 0 0/.08)`, radius 11px,
  padding 2.5px; active segment white + `0 1px 4px rgb(0 0 0/.14)`;
  12.5px/600 centered labels. Use for scope, mode, method, tabs.
- **Switches** (iOS): 46×27 capsule, grey `#E3E3E8` off / `#34C759` on,
  23px white knob, 19px travel, `.18s` ease. Use `role="switch"` buttons.
- **Buttons**: primary = blue gradient, white bold text, **centered**;
  ghost = white 72% fill, hairline border, bold centered text. Press
  feedback `scale(.985)`. Never left-ragged button text.
- **Picker cards** (the dropdown replacement): full-width rows with
  icon tile + two-line text (strong name, muted detail) + circular
  check that fills blue when selected; selected card gets blue ring +
  tint shadow. Use for disk/partition/history/source selection.
- **Path rows**: text input + small `Browse…` ghost button (native
  dialog in desktop builds); add/remove row buttons for source lists.
- **Pills**: direction totals — pink tint `rgb(240 78 139/.16)` +
  deep-pink text (up), blue tint `rgb(10 132 255/.15)` + deep-blue
  text (down), 999px radius, tabular numerals, never wrap.
- **Peak pills**: tiny translucent pills *inside* chart corners
  (up top-right below the totals row, down bottom-right above axis
  labels) — position them clear of every other element; verify by
  screenshot (overlap is the classic regression here).
- **List rows / summary stats**: icon chip + label + muted detail +
  bold right-aligned value, hairline dividers, uppercase tracked
  section headings in rails.
- **Modals**: blurred dark backdrop, white 92% card, 22–24px radius,
  scale-in `.28s`; destructive actions always get a warning modal with
  typed confirmation, never a bare button.
- **Inputs**: white 85% fill, 12px radius, hairline border, blue focus
  ring `0 0 0 4px rgb(10 132 255/.18)`.

## 5. Charts — mirrored bars (signature element)

- Center hairline; **up bars rise pink, down bars fall blue**, on light
  full-height track columns (`rgb(0 0 0/.05)`), bar ≈62% of column
  width, fully rounded ends, shared scale both sides.
- Header: pink/blue total pills. Footer: weekday labels + "N days ago
  … Today" axis. Peak value pills pinned inside top-right/bottom-right
  of the plot (clear of totals row and axis labels — screenshot-check).
- Bars animate height on data change (`transition: height .5s`).
  Empty state is honest: zero tracks + one muted line inviting the
  first action. Never fabricate sample data in the product.
- Chart lives in a card with ≥8px padding on all sides; the card clips
  (`overflow:hidden`) as a safety net.

## 6. Iconography

- App/feature icons: white glyphs on saturated gradient squircles,
  generated PNGs (256px, transparent). One hue per destination.
- Direction chips: ↑ pink / ↓ blue glyphs in pills.
- Chrome glyphs: text arrows/symbols only where no tile exists.
- Every icon button must *do* something — no decorative fake controls
  (no fake traffic lights on OS-framed windows).

## 7. Interaction & motion

- Preferred motion: functional transitions only — nav indicator slide,
  switch knob, page fade/slide `.32s`, press scale, card hover lift.
  No decorative looping animation, no entrance choreography beyond the
  page transition. Honor `prefers-reduced-motion` (kill animations).
- Focus visible everywhere: 2px blue outline offset 2px on
  `:focus-visible`. Keyboard operable: real `<button>`s, aria-pressed
  on segmented/pickers, `role="switch"` on toggles.
- Nothing scrolls visibly: global `scrollbar-width:none` +
  `::-webkit-scrollbar{display:none}`; internal areas may scroll
  invisibly as a safety net only.

## 8. Platform notes (Tauri/desktop)

- Panel-inset technique (§2) gives the rounded-window illusion on
  OS-framed windows; body behind is a soft neutral field.
- `backdrop-filter` doesn't blur the desktop behind a transparent
  WebView2 window — fake glass with translucent fills + shadows.
- Native `<select>` popups and OS scrollbars clash with the material —
  custom pickers only, scrollbars always hidden.
- Elevated tools (disk access) launch via a `requireAdministrator`
  manifest in release builds; debug/test builds keep the default
  manifest so test binaries stay runnable unelevated. (App-specific,
  not visual — but it changes how the first launch feels: UAC prompt
  is the designed path.)

## 9. Copy rules

- Sentence case everywhere. Name controls by what users understand.
- **No bracketed text in GUI labels** — no "(images)", "(faster)",
  "(off = skip existing)" suffixes. Put explanations in muted helper
  lines underneath, in plain sentences.
- Buttons: bold, centered, active voice ("Check for updates now",
  "Start backup", "Erase & clone").
- Empty states invite action. Errors state problem + remedy in one line.
- Numbers always tabular; units auto-scale (B→KiB→MiB→GiB).

## 10. Build procedure (how this design was produced, repeatably)

1. Audit the target app's IA; list every screen/control to preserve.
2. Write failing tests for any new logic first (red), then implement.
3. Apply tokens globally (CSS variables), then per-component classes.
4. Rebuild screens in order: shell/panel → sidebar → dashboard home
   (chart first) → feature pages as two-column GUI grids.
5. Replace every `<select>` with picker cards/segmented controls;
   replace checkboxes with iOS switches; center all button text.
6. Screenshot every touched screen at the shipping window size
   (1440×900); fix overlaps (peak pills, sticky bars, clipped corners).
7. Run full test suites + verify ledger (`100x verify status` when the
   100x harness is present); log decisions the same day.
8. Bump version, tag, multi-OS CI, attach assets, verify on the release.

## 11. Pre-flight checklist (every screen)

- [ ] All outer corners fully rounded and inside the window
- [ ] No scrollbar visible; nothing clipped at any edge
- [ ] No top bar; glass is continuous sidebar→content
- [ ] Charts/pills/text inside cards with ≥8px breathing room;
      peak pills clear of totals row and axis labels
- [ ] No `<select>`, no bracketed labels, buttons bold + centered
- [ ] Smallest text ≥10.5px; secondary text ≥ `#55555C`
- [ ] Every icon button/toggle works and persists
- [ ] Long labels ellipsis-truncate instead of overflowing
- [ ] Screenshot inspected at 100% (not just code-reviewed)
