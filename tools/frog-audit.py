"""Audit of the frog sprite sheets (frog.png, frogcheeks.png): gutter alpha, body registration, overlay anchors.
Run: PYTHONUTF8=1 python tools/frog-audit.py [--json]   (needs Pillow + numpy; used by the frog tests' numbers and the fix table)
CELL = 160 px; the art maps 280 units onto a cell, viewBox -40..240, so art (x, y) lands at ((x + 40) * 160 / 280)."""
import sys, json
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
CELL, PX = 160, 160 / 280
ROWS = ["idle", "crouch", "launch", "air", "land", "mouth"]
EYES = [(71, 57), (129, 57)]          # art units, head up (draw.rs art() eyes)
SNOUT = 66                            # art units from the centre (draw.rs art() snout)
THRESH = 8                            # alpha above this counts as paint in a gutter check


def load(name):
    return np.asarray(Image.open(ROOT / "assets" / "pets" / name).convert("RGBA"))


def cell(a, col, row):
    return a[row * CELL:(row + 1) * CELL, col * CELL:(col + 1) * CELL]


def gutter(c, n):
    al = c[:, :, 3]
    return int(max(al[:n].max(), al[-n:].max(), al[:, :n].max(), al[:, -n:].max()))


def body_centre(c, r=38):
    """Alpha-weighted centroid of the paint inside a disc of radius r around the cell centre (the body, not the limbs)."""
    al = c[:, :, 3].astype(float)
    yy, xx = np.mgrid[0:CELL, 0:CELL]
    m = ((xx - 79.5) ** 2 + (yy - 79.5) ** 2) <= r * r
    w = al * m
    return float((w * xx).sum() / w.sum()), float((w * yy).sum() / w.sum())


def audit():
    f, ch = load("frog.png"), load("frogcheeks.png")
    out = {"gutter": {}, "drift": {}, "cheek_gutter": {}, "anchors": {}}
    for row, name in enumerate(ROWS):
        for col in range(8):
            out["gutter"][f"{name}/{col}"] = gutter(cell(f, col, row), 4)
    for row in range(2):
        for col in range(8):
            out["cheek_gutter"][f"{'LR'[row]}/{col}"] = gutter(cell(ch, col, row), 4)
    for col in range(8):
        base = body_centre(cell(f, col, 0))
        for row, name in enumerate(ROWS[1:], 1):
            c = body_centre(cell(f, col, row))
            out["drift"][f"{name}/{col}"] = round(float(np.hypot(c[0] - base[0], c[1] - base[1])), 2)
    # anchors: eyes and snout of the head-up frame must sit on paint; the cheeks must cover the rump
    import math
    for col in range(8):
        ang = col * math.pi / 4
        def rot(x, y):
            x, y = (x - 100) * PX, (y - 100) * PX
            return 79.5 + x * math.cos(ang) - y * math.sin(ang), 79.5 + x * math.sin(ang) + y * math.cos(ang)
        c0, c1 = cell(f, col, 0), cell(f, col, 5)
        for i, (ex, ey) in enumerate(EYES):
            x, y = rot(ex, ey)
            out["anchors"][f"eye{i}/{col}"] = int(c0[int(round(y)), int(round(x)), 3])
        x, y = rot(100, 100 - SNOUT)
        out["anchors"][f"snout/{col}"] = int(c0[int(round(y)), int(round(x)), 3])
        for i, cx in enumerate((71, 129)):
            x, y = rot(cx, 158)
            out["anchors"][f"cheek{i}-on-body/{col}"] = int(c0[int(round(y)), int(round(x)), 3])
            out["anchors"][f"cheek{i}-own/{col}"] = int(cell(ch, col, i)[int(round(y)), int(round(x)), 3])
    return out


def sheet(out):
    """Contact sheet: every cell on grey (red frame = alpha in the 4 px gutter), the overlay anchors as dots (eyes blue, snout green,
    cheek centres magenta), the cheek layer composited over the idle row, then an onion-skin strip: the 6 poses of each heading overlaid."""
    import math
    from PIL import ImageDraw
    f, ch = load("frog.png"), load("frogcheeks.png")
    W = 8 * CELL
    img = Image.new("RGBA", (W, 6 * CELL + CELL + 40), (74, 84, 100, 255))
    d = ImageDraw.Draw(img)
    for row in range(6):
        for col in range(8):
            c = Image.fromarray(cell(f, col, row))
            img.alpha_composite(c, (col * CELL, row * CELL))
            if row == 0:  # the cheeks over the idle body, as the app draws them at rest
                for i in range(2):
                    img.alpha_composite(Image.fromarray(cell(ch, col, i)), (col * CELL, row * CELL))
            x0, y0 = col * CELL, row * CELL
            bad = gutter(cell(f, col, row), 4) > 0
            d.rectangle([x0, y0, x0 + CELL - 1, y0 + CELL - 1], outline=(255, 40, 40, 255) if bad else (40, 48, 62, 255))
            d.rectangle([x0 + 4, y0 + 4, x0 + CELL - 5, y0 + CELL - 5], outline=(255, 255, 255, 40))
            ang = col * math.pi / 4
            def at(ax, ay):
                x, y = (ax - 100) * PX, (ay - 100) * PX
                return x0 + 80 + x * math.cos(ang) - y * math.sin(ang), y0 + 80 + x * math.sin(ang) + y * math.cos(ang)
            for (ax, ay), colr in [(EYES[0], (40, 120, 255)), (EYES[1], (40, 120, 255)), ((100, 100 - SNOUT), (40, 220, 90)), ((71, 158), (255, 40, 220)), ((129, 158), (255, 40, 220))]:
                x, y = at(ax, ay)
                d.ellipse([x - 2.5, y - 2.5, x + 2.5, y + 2.5], fill=colr + (255,), outline=(255, 255, 255, 255))
    tints = [(255, 255, 255), (255, 80, 80), (80, 255, 80), (80, 140, 255), (255, 255, 60), (255, 80, 255)]
    base_y = 6 * CELL + 20
    for col in range(8):
        layer = Image.new("RGBA", (CELL, CELL), (0, 0, 0, 0))
        for row in range(6):
            c = cell(f, col, row).copy()
            c[:, :, :3] = tints[row]
            c[:, :, 3] = (c[:, :, 3] * 0.45).astype(np.uint8)
            layer.alpha_composite(Image.fromarray(c))
        img.alpha_composite(layer, (col * CELL, base_y))
        d.rectangle([col * CELL, base_y, col * CELL + CELL - 1, base_y + CELL - 1], outline=(40, 48, 62, 255))
    d.text((4, 6 * CELL + 4), "onion skin: idle white, crouch red, launch green, air blue, land yellow, mouth magenta | red frame = alpha in the 4 px gutter", fill=(255, 255, 255, 255))
    img.convert("RGB").save(out)


def main(argv):
    if "--sheet" in argv:
        sheet(argv[argv.index("--sheet") + 1])
        return
    r = audit()
    if "--json" in argv:
        print(json.dumps(r))
        return
    bad = {k: v for k, v in r["gutter"].items() if v > 0}
    print(f"frog gutter (4 px band) with alpha: {len(bad)} / {len(r['gutter'])}", bad)
    badc = {k: v for k, v in r["cheek_gutter"].items() if v > 0}
    print(f"cheek gutter with alpha: {len(badc)} / {len(r['cheek_gutter'])}", badc)
    print("max drift px (body centre vs idle):", max(r["drift"].values()), {k: v for k, v in r["drift"].items() if v > 1})
    print("anchors on transparent px:", {k: v for k, v in r["anchors"].items() if v < 200 and not k.startswith("cheek")})
    print("cheek on-body alpha / own alpha min:", min(v for k, v in r["anchors"].items() if "on-body" in k), min(v for k, v in r["anchors"].items() if "own" in k))


if __name__ == "__main__":
    main(sys.argv)
