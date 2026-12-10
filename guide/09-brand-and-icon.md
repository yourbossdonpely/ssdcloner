# 09 — Brand, theme and app icon

## Theme: gold on black

- Background near-black `#0a0a0a`, panels `#141310`/`#1b1a16`.
- Accent gold `#d4af37`, light gold `#f0d16e`, dim gold `#8a7327`.
- Text warm off-white `#f5efe0`, muted `#b3a98f`.
- Applied in `app/src/App.css` (single theme file — change colours there).

## App icon (the gold clock-drive)

Reference: the owner supplied `photo1.png` locally (a screenshot showing a
black external drive with a clock face). Legal note: that file is a
proprietary product screenshot — it is **git-ignored and never committed**
(see root `.gitignore`). The icon is an original interpretation of the
*concept* (drive + clock = "your drive, on time"), drawn entirely with
code shapes in `tools/make_icon.py`:

- Rounded gold SSD slab (vertical gold gradient #fad76e → #d4af37 → #926d18)
  with a darker-gold thickness edge, rotated -24° for a product-shot feel.
- Black clock dial with pink outer ring, gold rim, 60 tick marks
  (cream majors / tan minors), gold hour hand, cream minute hand
  (time ≈ 3:26), and a **pink second hand** — the pink/gold multi-colour accent.
- Corner screws, ventilation slots, pink/gold status LEDs, soft macOS-style gloss.
- **Transparent background**, 1024×1024 RGBA master at `app/app-icon.png`.

Generation:

```powershell
python tools/make_icon.py          # redraws app/app-icon.png from shapes
cd app && npx tauri icon app-icon.png
```

Outputs in `app/src-tauri/icons/`: `icon.ico` (Windows), `icon.icns`
(macOS), `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png` and
Windows store logos (Linux uses the PNG set / AppImage scaling). All are
referenced by `bundle.icon` in `app/src-tauri/tauri.conf.json`.

To change the icon: edit colours/geometry in `tools/make_icon.py`, rerun
both commands, and view `app-icon.png` before committing. Never add the
reference screenshot itself to git.
