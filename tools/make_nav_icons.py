#!/usr/bin/env python3
"""Generate SSD Cloner UI icons (original artwork, same glossy tile style as the app logo).

Each icon: a rounded glossy tile with its own gradient colour and a white
glyph, drawn from shapes (no third-party artwork). Output: app/public/icons/*.png
(256x256, transparent background), consumed by the React UI.

Usage: python tools/make_nav_icons.py
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "public" / "icons"
SS = 4
S = 256 * SS
WHITE = (255, 255, 255, 255)
DARK = (30, 24, 10, 255)

ICONS = {
    "home":           ((250, 215, 110), (184, 134, 11)),
    "backup":         ((96, 172, 247), (27, 95, 201)),
    "restore":        ((96, 205, 124), (25, 138, 66)),
    "clone":          ((186, 138, 240), (123, 63, 196)),
    "reports":        ((248, 176, 84), (221, 116, 20)),
    "recovery":       ((243, 113, 96), (207, 52, 36)),
    "tools":          ((78, 199, 208), (14, 138, 150)),
    "about":          ((128, 140, 238), (68, 80, 199)),
    "settings":       ((205, 184, 145), (138, 118, 84)),
    "backup-pc":      ((104, 194, 225), (38, 120, 184)),
    "backup-drives":  ((130, 160, 245), (65, 84, 207)),
    "clone-migrate":  ((240, 138, 184), (199, 55, 122)),
    "recovery-media": ((242, 116, 132), (194, 44, 62)),
    "folder":         ((250, 201, 76), (224, 148, 0)),
    "lock":           ((176, 140, 240), (112, 62, 186)),
    "clock":          ((94, 205, 170), (18, 148, 104)),
    "archive":        ((238, 160, 92), (190, 110, 28)),
    "split":          ((244, 141, 190), (214, 79, 140)),
}


def lerp(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def tile(c1, c2):
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    m = int(0.055 * S)
    r = int(0.20 * S)
    # gradient clipped to rounded rect
    grad = Image.new("RGB", (S, S))
    px = grad.load()
    for y in range(S):
        t = y / S
        c = lerp(c1, c2, t)
        for x in range(S):
            px[x, y] = c
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([m, m, S - m, S - m], radius=r, fill=255)
    img.paste(grad.convert("RGBA"), (0, 0), mask)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([m, m, S - m, S - m], radius=r, outline=(255, 255, 255, 120), width=max(2, S // 220))
    # gloss
    gloss = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(gloss)
    gd.ellipse([m, m - int(0.18 * S), S - m, m + int(0.42 * S)], fill=(255, 255, 255, 52))
    gloss = gloss.filter(ImageFilter.GaussianBlur(S // 55))
    ga = gloss.split()[3]
    gloss.putalpha(Image.composite(ga, Image.new("L", (S, S), 0), mask))
    img.alpha_composite(gloss)
    return img


def rr(d, box, rad, **kw):
    d.rounded_rectangle(box, radius=rad, **kw)


def glyph_home(d):
    cx, cy = S // 2, S // 2
    w = int(0.30 * S)
    d.polygon([(cx - w, cy - int(0.02 * S)), (cx, cy - int(0.30 * S)), (cx + w, cy - int(0.02 * S))], fill=WHITE)
    rr(d, [cx - int(0.20 * S), cy - int(0.02 * S), cx + int(0.20 * S), cy + int(0.28 * S)], int(0.03 * S), fill=WHITE)
    rr(d, [cx - int(0.07 * S), cy + int(0.10 * S), cx + int(0.07 * S), cy + int(0.28 * S)], int(0.02 * S), fill=(184, 134, 11, 255))


def glyph_backup(d):
    cx, cy = S // 2, S // 2
    d.line([cx, cy - int(0.28 * S), cx, cy + int(0.10 * S)], fill=WHITE, width=int(0.085 * S))
    d.polygon([(cx - int(0.16 * S), cy - int(0.02 * S)), (cx + int(0.16 * S), cy - int(0.02 * S)), (cx, cy + int(0.18 * S))], fill=WHITE)
    rr(d, [cx - int(0.30 * S), cy + int(0.16 * S), cx + int(0.30 * S), cy + int(0.30 * S)], int(0.03 * S), outline=WHITE, width=int(0.06 * S))


def glyph_restore(d):
    cx, cy = S // 2, S // 2
    d.line([cx, cy + int(0.28 * S), cx, cy - int(0.10 * S)], fill=WHITE, width=int(0.085 * S))
    d.polygon([(cx - int(0.16 * S), cy + int(0.02 * S)), (cx + int(0.16 * S), cy + int(0.02 * S)), (cx, cy - int(0.18 * S))], fill=WHITE)
    rr(d, [cx - int(0.30 * S), cy - int(0.30 * S), cx + int(0.30 * S), cy - int(0.16 * S)], int(0.03 * S), outline=WHITE, width=int(0.06 * S))


def glyph_clone(d):
    def drive(x, y, w, h, fill):
        rr(d, [x, y, x + w, y + h], int(0.05 * S), fill=fill)
        d.ellipse([x + int(0.72 * w), y + int(0.36 * h), x + int(0.86 * w), y + int(0.64 * h)], fill=(60, 40, 90, 160))
    drive(int(0.16 * S), int(0.38 * S), int(0.42 * S), int(0.28 * S), WHITE)
    drive(int(0.42 * S), int(0.24 * S), int(0.42 * S), int(0.28 * S), (255, 255, 255, 165))


def glyph_reports(d):
    x0, y0 = int(0.28 * S), int(0.16 * S)
    x1, y1 = int(0.72 * S), int(0.78 * S)
    rr(d, [x0, y0, x1, y1], int(0.04 * S), fill=WHITE)
    d.polygon([(x1 - int(0.18 * S), y0), (x1, y0 + int(0.18 * S)), (x1 - int(0.18 * S), y0 + int(0.18 * S))], fill=(221, 116, 20, 255))
    for i, hgt in enumerate((0.16, 0.26, 0.36)):
        bx = x0 + int(0.10 * S) + i * int(0.13 * S)
        d.rectangle([bx, y1 - int(0.08 * S) - int(hgt * S), bx + int(0.08 * S), y1 - int(0.08 * S)], fill=(221, 116, 20, 255))


def glyph_recovery(d):
    cx, cy = S // 2, S // 2
    # shield
    d.polygon([(cx, cy - int(0.32 * S)), (cx + int(0.26 * S), cy - int(0.24 * S)), (cx + int(0.26 * S), cy + int(0.05 * S)),
               (cx, cy + int(0.34 * S)), (cx - int(0.26 * S), cy + int(0.05 * S)), (cx - int(0.26 * S), cy - int(0.24 * S))], fill=WHITE)
    d.rectangle([cx - int(0.055 * S), cy - int(0.17 * S), cx + int(0.055 * S), cy + int(0.17 * S)], fill=(207, 52, 36, 255))
    d.rectangle([cx - int(0.17 * S), cy - int(0.055 * S), cx + int(0.17 * S), cy + int(0.055 * S)], fill=(207, 52, 36, 255))


def glyph_tools(d):
    # wrench: diagonal handle + open crescent head (drawn, then wedge cut with tile-transparent erase via drawing on mask layer)
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ld = ImageDraw.Draw(layer)
    ld.line([int(0.36 * S), int(0.64 * S), int(0.60 * S), int(0.40 * S)], fill=WHITE, width=int(0.13 * S))
    hx, hy, hr = int(0.70 * S), int(0.32 * S), int(0.16 * S)
    ld.ellipse([hx - hr, hy - hr, hx + hr, hy + hr], outline=WHITE, width=int(0.12 * S))
    # erase a wedge from the crescent (destination-out on the alpha channel)
    wedge = Image.new("L", (S, S), 0)
    ImageDraw.Draw(wedge).polygon([(hx, hy), (hx + int(1.5 * hr), hy - int(1.5 * hr)), (hx + int(1.7 * hr), hy - int(0.1 * hr)), (hx + int(0.6 * hr), hy - int(0.9 * hr))], fill=255)
    alpha = layer.split()[3]
    alpha.paste(Image.new("L", (S, S), 0), (0, 0), wedge)
    layer.putalpha(alpha)
    d._image.alpha_composite(layer)  # type: ignore[attr-defined]


def glyph_gear(d, cx, cy, r, color=WHITE):
    for k in range(8):
        a = math.radians(k * 45)
        tooth = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        td = ImageDraw.Draw(tooth)
        td.rounded_rectangle([cx - int(0.055 * S), cy - r - int(0.10 * S), cx + int(0.055 * S), cy - r + int(0.03 * S)], radius=int(0.03 * S), fill=color)
        tooth = tooth.rotate(-k * 45, center=(cx, cy))
        d._image.alpha_composite(tooth)  # type: ignore[attr-defined]
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)


def glyph_settings(d):
    cx, cy = S // 2, S // 2
    glyph_gear(d, cx, cy, int(0.20 * S))
    r = int(0.09 * S)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(138, 118, 84, 255))


def glyph_about(d):
    cx, cy = S // 2, S // 2
    font = None
    for cand in ("segoeuib.ttf", "DejaVuSans-Bold.ttf", "arialbd.ttf"):
        try:
            font = ImageFont.truetype(cand, int(0.52 * S))
            break
        except OSError:
            pass
    if font is None:
        font = ImageFont.load_default()
    d.text((cx, cy + int(0.03 * S)), "i", fill=WHITE, font=font, anchor="mm")


def glyph_backup_pc(d):
    x0, y0, x1, y1 = int(0.16 * S), int(0.20 * S), int(0.84 * S), int(0.68 * S)
    rr(d, [x0, y0, x1, y1], int(0.05 * S), outline=WHITE, width=int(0.055 * S))
    cx = S // 2
    d.line([cx, y0 + int(0.08 * S), cx, y0 + int(0.28 * S)], fill=WHITE, width=int(0.055 * S))
    d.polygon([(cx - int(0.10 * S), y0 + int(0.22 * S)), (cx + int(0.10 * S), y0 + int(0.22 * S)), (cx, y0 + int(0.38 * S))], fill=WHITE)
    d.line([cx, y1 + int(0.06 * S), cx, y1 + int(0.16 * S)], fill=WHITE, width=int(0.055 * S))
    d.line([cx - int(0.16 * S), y1 + int(0.16 * S), cx + int(0.16 * S), y1 + int(0.16 * S)], fill=WHITE, width=int(0.055 * S))


def glyph_backup_drives(d):
    for i in range(3):
        y = int(0.24 * S) + i * int(0.19 * S)
        rr(d, [int(0.18 * S), y, int(0.82 * S), y + int(0.14 * S)], int(0.04 * S), fill=WHITE if i < 2 else (255, 255, 255, 180))
        d.ellipse([int(0.70 * S), y + int(0.045 * S), int(0.78 * S), y + int(0.095 * S)], fill=(65, 84, 207, 255))


def glyph_clone_migrate(d):
    def drive(x, y, w, h):
        rr(d, [x, y, x + w, y + h], int(0.04 * S), outline=WHITE, width=int(0.05 * S))
        d.ellipse([x + int(0.68 * w), y + int(0.34 * h), x + int(0.84 * w), y + int(0.66 * h)], fill=WHITE)
    drive(int(0.13 * S), int(0.30 * S), int(0.30 * S), int(0.38 * S))
    drive(int(0.57 * S), int(0.30 * S), int(0.30 * S), int(0.38 * S))
    cy = S // 2
    d.line([int(0.43 * S), cy, int(0.57 * S), cy], fill=WHITE, width=int(0.045 * S))
    d.polygon([(int(0.54 * S), cy - int(0.055 * S)), (int(0.54 * S), cy + int(0.055 * S)), (int(0.66 * S), cy)], fill=WHITE)


def glyph_recovery_media(d):
    # USB stick + plus badge
    rr(d, [int(0.20 * S), int(0.36 * S), int(0.56 * S), int(0.62 * S)], int(0.05 * S), fill=WHITE)
    d.rectangle([int(0.56 * S), int(0.43 * S), int(0.71 * S), int(0.55 * S)], fill=WHITE)
    d.rectangle([int(0.62 * S), int(0.455 * S), int(0.68 * S), int(0.535 * S)], fill=(194, 44, 62, 255))
    cx, cy, r = int(0.72 * S), int(0.70 * S), int(0.16 * S)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=WHITE, outline=(194, 44, 62, 255), width=int(0.02 * S))
    d.rectangle([cx - int(0.035 * S), cy - int(0.11 * S), cx + int(0.035 * S), cy + int(0.11 * S)], fill=(194, 44, 62, 255))
    d.rectangle([cx - int(0.11 * S), cy - int(0.035 * S), cx + int(0.11 * S), cy + int(0.035 * S)], fill=(194, 44, 62, 255))


def glyph_folder(d):
    x0, y0 = int(0.16 * S), int(0.30 * S)
    x1, y1 = int(0.84 * S), int(0.74 * S)
    d.polygon([(x0, y0), (x0 + int(0.30 * S), y0), (x0 + int(0.40 * S), y0 + int(0.12 * S)), (x1, y0 + int(0.12 * S)), (x1, y1), (x0, y1)], fill=WHITE)


def glyph_lock(d):
    cx, cy = S // 2, S // 2
    d.arc([cx - int(0.17 * S), cy - int(0.26 * S), cx + int(0.17 * S), cy + int(0.08 * S)], start=180, end=360, fill=WHITE, width=int(0.07 * S))
    rr(d, [cx - int(0.26 * S), cy - int(0.06 * S), cx + int(0.26 * S), cy + int(0.30 * S)], int(0.06 * S), fill=WHITE)
    d.ellipse([cx - int(0.055 * S), cy + int(0.06 * S), cx + int(0.055 * S), cy + int(0.17 * S)], fill=(112, 62, 186, 255))
    d.rectangle([cx - int(0.03 * S), cy + int(0.14 * S), cx + int(0.03 * S), cy + int(0.24 * S)], fill=(112, 62, 186, 255))


def glyph_clock(d):
    cx, cy = S // 2, S // 2
    r = int(0.30 * S)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], outline=WHITE, width=int(0.07 * S))
    d.line([cx, cy, cx, cy - int(0.18 * S)], fill=WHITE, width=int(0.055 * S))
    d.line([cx, cy, cx + int(0.15 * S), cy + int(0.05 * S)], fill=WHITE, width=int(0.055 * S))
    d.ellipse([cx - int(0.035 * S), cy - int(0.035 * S), cx + int(0.035 * S), cy + int(0.035 * S)], fill=WHITE)


def glyph_archive(d):
    x0, y0 = int(0.18 * S), int(0.24 * S)
    x1, y1 = int(0.82 * S), int(0.76 * S)
    rr(d, [x0, y0, x1, y1], int(0.05 * S), outline=WHITE, width=int(0.055 * S))
    d.rectangle([x0, y0 + int(0.10 * S), x1, y0 + int(0.22 * S)], fill=WHITE)
    rr(d, [int(0.42 * S), y0 + int(0.30 * S), int(0.58 * S), y0 + int(0.42 * S)], int(0.03 * S), fill=WHITE)


def glyph_split(d):
    # three stacked layers (diamonds), clearly separated
    cx = S // 2
    for i, cy in enumerate((int(0.30 * S), int(0.51 * S), int(0.72 * S))):
        w = int(0.24 * S)
        pts = [(cx - w, cy), (cx, cy - int(0.10 * S)), (cx + w, cy), (cx, cy + int(0.10 * S))]
        d.polygon(pts, fill=WHITE if i == 2 else (255, 255, 255, 185))


GLYPHS = {
    "home": glyph_home, "backup": glyph_backup, "restore": glyph_restore, "clone": glyph_clone,
    "reports": glyph_reports, "recovery": glyph_recovery, "tools": glyph_tools, "about": glyph_about,
    "settings": glyph_settings, "backup-pc": glyph_backup_pc, "backup-drives": glyph_backup_drives,
    "clone-migrate": glyph_clone_migrate, "recovery-media": glyph_recovery_media, "folder": glyph_folder,
    "lock": glyph_lock, "clock": glyph_clock, "archive": glyph_archive, "split": glyph_split,
}


class DrawProxy:
    """ImageDraw wrapper so glyph helpers can composite extra layers (gear teeth, wrench)."""
    def __init__(self, img):
        self._image = img
        self._d = ImageDraw.Draw(img)

    def __getattr__(self, name):
        return getattr(self._d, name)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (c1, c2) in ICONS.items():
        img = tile(c1, c2)
        d = DrawProxy(img)
        GLYPHS[name](d)
        img = img.resize((256, 256), Image.LANCZOS)
        img.save(OUT / f"{name}.png")
        print(f"wrote {name}.png")
    # contact sheet for visual QA (temp only, not shipped)
    names = list(ICONS.keys())
    cols = 6
    rows = (len(names) + cols - 1) // cols
    sheet = Image.new("RGBA", (cols * 256, rows * 256), (250, 248, 240, 255))
    for i, name in enumerate(names):
        icon = Image.open(OUT / f"{name}.png")
        sheet.paste(icon, ((i % cols) * 256, (i // cols) * 256), icon)
    sheet.save(ROOT / "tools" / "_icons-contact.png")
    print("contact sheet: tools/_icons-contact.png")


if __name__ == "__main__":
    main()
