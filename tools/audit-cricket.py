"""Audit of the cricket sprite sheet (assets/pets/cricket.png): registration, gutter, connectivity, overlay anchors.
Usage: PYTHONUTF8=1 uv run --with pillow --with numpy python tools/audit-cricket.py <sheet.png> [<contact-sheet-out.png>]
Geometry follows pets.html / src/pet/draw.rs: cell 160 px = 280 art units (viewBox -40..240), the animal's centre is the cell's centre
(art 100,100), headings are columns turned clockwise by 45 deg each, one pose per row."""
import sys
import numpy as np
from PIL import Image, ImageDraw

CELL, K = 160, 160 / 280.0
ROWS = ["idle", "tripA", "tripB", "crouch", "air", "nibble", "chirp", "nibble2"]
EYES = [(82.0, 43.0), (118.0, 43.0)]; EYE_S = 0.85       # draw.rs art(): eyes / eye_s
SNOUT = 75.0                                              # draw.rs art(): snout, distance from the centre to the mouth
BODY_C = (100.0, 100.0)                                   # body path spans y 30..180 (+dy -5 after the fix)
GUTTER = 4


def load(path):
    return np.array(Image.open(path).convert("RGBA")).astype(np.float32)


def cell(a, r, c):
    return a[r * CELL:(r + 1) * CELL, c * CELL:(c + 1) * CELL]


def to_px(p, col):
    """art point (head up) -> pixel in the cell after the heading `col` (clockwise on screen)."""
    x, y = (p[0] - 100.0) * K, (p[1] - 100.0) * K
    t = np.radians(col * 45.0)
    return (CELL / 2 + x * np.cos(t) - y * np.sin(t), CELL / 2 + x * np.sin(t) + y * np.cos(t))


def components(alpha, thr=20):
    from collections import deque
    m = alpha > thr
    seen = np.zeros_like(m)
    out = []
    for y, x in zip(*np.nonzero(m)):
        if seen[y, x]:
            continue
        q = deque([(y, x)]); seen[y, x] = True; n = 0
        while q:
            cy, cx = q.popleft(); n += 1
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    ny, nx = cy + dy, cx + dx
                    if 0 <= ny < alpha.shape[0] and 0 <= nx < alpha.shape[1] and m[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True; q.append((ny, nx))
        out.append(n)
    return sorted(out, reverse=True)


def body_window(col):
    """rotated ellipse (px) inside the body: x semi-axis 26 units, y 66 units, centred on the body."""
    yy, xx = np.mgrid[0:CELL, 0:CELL].astype(np.float32)
    cx, cy = to_px(BODY_C, col)
    t = np.radians(col * 45.0)
    dx, dy = xx - cx, yy - cy
    u = dx * np.cos(t) + dy * np.sin(t)         # across the body
    v = -dx * np.sin(t) + dy * np.cos(t)        # along the body
    return ((u / (26 * K)) ** 2 + (v / (66 * K)) ** 2) <= 1.0


def lum(cl):
    return (cl[..., 0] * 0.3 + cl[..., 1] * 0.59 + cl[..., 2] * 0.11) * cl[..., 3] / 255.0


def shift(ref, cur, win):
    """sub-pixel (dx, dy) that moves `cur` onto `ref` over the window (SSD search +-3 px, parabola refined)."""
    R, C = lum(ref), lum(cur)
    best = {}
    for dy in range(-3, 4):
        for dx in range(-3, 4):
            Cs = np.roll(np.roll(C, dy, 0), dx, 1)
            best[(dx, dy)] = float(((R - Cs) ** 2)[win].mean())
    (bx, by) = min(best, key=best.get)

    def par(f_m, f_0, f_p):
        d = f_m - 2 * f_0 + f_p
        return 0.0 if d <= 1e-9 else 0.5 * (f_m - f_p) / d
    sx = by_ = 0.0
    if abs(bx) < 3: sx = par(best[(bx - 1, by)], best[(bx, by)], best[(bx + 1, by)])
    if abs(by) < 3: by_ = par(best[(bx, by - 1)], best[(bx, by)], best[(bx, by + 1)])
    return -(bx + sx), -(by + by_)    # roll moved cur by (bx, by) to match; the cur's own offset is the negative


def audit(a):
    cols = a.shape[1] // CELL
    rows = a.shape[0] // CELL
    res = []
    for r in range(rows):
        for c in range(cols):
            cl = cell(a, r, c)
            al = cl[..., 3]
            ys, xs = np.nonzero(al > 0)
            margin = min(xs.min(), ys.min(), CELL - 1 - xs.max(), CELL - 1 - ys.max()) if len(xs) else 99
            band = np.zeros_like(al, bool); band[:GUTTER] = band[-GUTTER:] = True; band[:, :GUTTER] = band[:, -GUTTER:] = True
            band2 = np.zeros_like(al, bool); band2[:2] = band2[-2:] = True; band2[:, :2] = band2[:, -2:] = True
            comp = components(al)
            drift = shift(cell(a, 0, c), cl, body_window(c)) if r in (1, 2, 3, 5) else (0.0, 0.0)
            eye = []
            for e in EYES:
                px, py = to_px(e, c)
                ix, iy = int(round(px)), int(round(py))
                eye.append((cl[iy, ix, 3], tuple(cl[iy, ix, :3].astype(int))))
            res.append(dict(r=r, c=c, margin=int(margin), band4=float(al[band].max()), band2=float(al[band2].max()), comps=comp,
                            drift=drift, eye=eye, bbox=(int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max()))))
    return res


def contact(a, out):
    """8 headings x (7 poses + one onion row idle/tripA/tripB tinted red/green/blue); gutter box, pivot, eyes, mouth, body centre."""
    cols = a.shape[1] // CELL
    rows = a.shape[0] // CELL
    W, H = cols * CELL, (rows + 1) * CELL
    img = Image.new("RGBA", (W, H), (30, 44, 66, 255))
    d = ImageDraw.Draw(img)
    for r in range(rows):
        for c in range(cols):
            cl = Image.fromarray(cell(a, r, c).astype(np.uint8), "RGBA")
            img.alpha_composite(cl, (c * CELL, r * CELL))
    for c in range(cols):
        acc = np.zeros((CELL, CELL, 3), np.float32)
        for r, tint in ((0, (255, 70, 70)), (1, (70, 255, 70)), (2, (90, 130, 255))):
            al = cell(a, r, c)[..., 3] / 255.0
            for k in range(3):
                acc[..., k] += al * tint[k]
        on = np.clip(acc, 0, 255).astype(np.uint8)
        alpha = (np.clip(acc.max(2), 0, 255)).astype(np.uint8)
        img.alpha_composite(Image.fromarray(np.dstack([on, alpha]), "RGBA"), (c * CELL, rows * CELL))
    for r in range(rows + 1):
        for c in range(cols):
            ox, oy = c * CELL, r * CELL
            d.rectangle([ox + GUTTER, oy + GUTTER, ox + CELL - 1 - GUTTER, oy + CELL - 1 - GUTTER], outline=(255, 255, 255, 70))
            d.line([ox + 80 - 4, oy + 80, ox + 80 + 4, oy + 80], fill=(0, 255, 255, 255)); d.line([ox + 80, oy + 80 - 4, ox + 80, oy + 80 + 4], fill=(0, 255, 255, 255))
            for e in EYES:
                px, py = to_px(e, c); d.ellipse([ox + px - 1.5, oy + py - 1.5, ox + px + 1.5, oy + py + 1.5], fill=(255, 40, 40, 255))
            px, py = to_px((100.0, 100.0 - SNOUT), c); d.ellipse([ox + px - 2, oy + py - 2, ox + px + 2, oy + py + 2], fill=(255, 0, 255, 255))
            if r in (5, 7) and rows == 8:    # the bite point (BITE in draw.rs): the app starts the crumbs here
                px, py = to_px((110.0, -3.0), c); d.ellipse([ox + px - 2, oy + py - 2, ox + px + 2, oy + py + 2], fill=(255, 150, 0, 255))
            px, py = to_px(BODY_C, c); d.rectangle([ox + px - 1, oy + py - 1, ox + px + 1, oy + py + 1], fill=(255, 255, 0, 255))
    img.convert("RGB").save(out)


if __name__ == "__main__":
    a = load(sys.argv[1])
    if a.shape[0] // CELL == 7:      # the sheet before the fix: body centre 5 units behind the pivot, eyes y 48, snout 70
        BODY_C = (100.0, 105.0); EYES = [(82.0, 48.0), (118.0, 48.0)]; SNOUT = 70.0
    else:                            # after: the art is shifted up 5 units, so the body centre is the pivot
        BODY_C = (100.0, 100.0); EYES = [(82.0, 43.0), (118.0, 43.0)]; SNOUT = 75.0
    res = audit(a)
    print("pose   col  margin  band4a  comps            drift(dx,dy)      eyeL  eyeR")
    for x in res:
        print(f"{ROWS[x['r']]:7s}{x['c']:3d}  {x['margin']:5d}  {x['band4']:6.0f}  {str(x['comps'][:4]):16s} {x['drift'][0]:+5.2f},{x['drift'][1]:+5.2f}   {x['eye'][0][0]:3.0f}{x['eye'][0][1]}  {x['eye'][1][0]:3.0f}{x['eye'][1][1]}")
    print("min margin", min(x["margin"] for x in res), " max band4 alpha", max(x["band4"] for x in res),
          " max |drift|", max(max(abs(x["drift"][0]), abs(x["drift"][1])) for x in res))
    if len(sys.argv) > 2:
        contact(a, sys.argv[2])
