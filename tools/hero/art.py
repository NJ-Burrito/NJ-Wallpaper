"""Prepares the painted art: crops, resizes and compresses it into tools/hero/art (film) and docs/site/art (page).
Run once per new painting: PYTHONUTF8=1 uv run --with pillow --with scipy python tools/hero/art.py <folder with wp-*.png>
A file that is not in the folder keeps the copy already in the repo."""
import pathlib, sys
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

root = pathlib.Path(__file__).resolve().parents[2]
src, film, site = pathlib.Path(sys.argv[1]), root / 'tools/hero/art', root / 'docs/site/art'
film.mkdir(parents=True, exist_ok=True)
site.mkdir(parents=True, exist_ok=True)


def clean(alpha):
    """The paintings arrive with faint coloured specks round the outline: keep the largest solid shape, feathered one pixel."""
    a = np.array(alpha)
    lab, n = ndimage.label(a >= 200)
    body = ndimage.binary_fill_holes(lab == 1 + np.argmax(np.bincount(lab.ravel())[1:]))
    return Image.fromarray(np.where(body, a, 0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1))


def save(im, path, q):
    im.save(path, 'WEBP', quality=q, alpha_quality=92, method=6)
    print(path.relative_to(root), im.size, path.stat().st_size // 1024, 'KB')


for name in ('frog', 'penguin', 'lizard'):
    f = src / f'wp-{name}.png'
    if not f.exists():
        continue
    im = Image.open(f).convert('RGBA')
    a = clean(im.getchannel('A'))
    im.putalpha(a)
    im = im.crop(a.getbbox())
    for folder, side, q in ((film, 1100, 90), (site, 640, 82)):
        c = im.copy()
        c.thumbnail((side, side), Image.LANCZOS)
        save(c, folder / f'{name}.webp', q)

f = src / 'wp-pond.png'
if f.exists():
    im = Image.open(f).convert('RGB')
    w, h = im.size
    cw, ch = min(w, round(h * 16 / 9)), min(h, round(w * 9 / 16))
    im = im.crop(((w - cw) // 2, (h - ch) // 2, (w - cw) // 2 + cw, (h - ch) // 2 + ch))
    save(im.resize((1600, 900), Image.LANCZOS), film / 'pond.webp', 86)
    save(im.resize((1280, 720), Image.LANCZOS), site / 'pond.webp', 62)
