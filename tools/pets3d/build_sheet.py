"""Builds a pet's sheet for the app from the rendered cells: the dark painted edge, 160 px cells, the frog's cheeks.
PYTHONUTF8=1 uv run --with pillow --with numpy python tools/pets3d/build_sheet.py <folder of cells> <pet> [edge colour, hex]"""
import math, pathlib, sys
import numpy as np
from PIL import Image, ImageFilter
src, pet = pathlib.Path(sys.argv[1]), sys.argv[2]
out = pathlib.Path(__file__).resolve().parents[2]/'assets/pets'
CELL = 160
EDGE = tuple(int(sys.argv[3][i:i+2], 16) for i in (0, 2, 4)) if len(sys.argv) > 3 else (58, 14, 4)   # the dark painted edge
files = sorted(src.glob(f'{pet}_[0-9][0-9]_[0-9].png'))
rows, cols = 1+max(int(f.stem.split('_')[1]) for f in files), 1+max(int(f.stem.split('_')[2]) for f in files)
assert len(files) == rows*cols, f'{len(files)} cells for {rows} x {cols}'


def cell(f):
    im = Image.open(f).convert('RGBA')
    a = im.getchannel('A'); line = a.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(.8))
    e = Image.new('RGBA', im.size, EDGE+(255,)); e.putalpha(line.point(lambda v: int(v*.92))); e.alpha_composite(im)
    p = np.asarray(e, float)/255; p[..., :3] *= p[..., 3:]                      # premultiplied, or the edge picks up the hidden colour
    n = im.width//CELL; p = p.reshape(CELL, n, CELL, n, 4).mean((1, 3)); a = p[..., 3:]
    p[..., :3] = np.where(a > 0, p[..., :3]/np.maximum(a, 1e-6), 0); p[a[..., 0] < 6/255] = 0
    return (p*255).round().astype(np.uint8)


sheet = np.zeros((rows*CELL, cols*CELL, 4), np.uint8)
for f in files:
    _, r, c = f.stem.split('_'); r, c = int(r)*CELL, int(c)*CELL
    sheet[r:r+CELL, c:c+CELL] = cell(f)
bad = [(r, c) for r in range(rows) for c in range(cols) for e in [sheet[r*CELL:(r+1)*CELL, c*CELL:(c+1)*CELL, 3]] if max(e[:4].max(), e[-4:].max(), e[:, :4].max(), e[:, -4:].max())]
assert not bad, f'poses touch the edge of their cell (row, heading): {bad}'
Image.fromarray(sheet).save(out/f'{pet}.png', optimize=True); print(pet, rows, 'rows')
if pet == 'frog':   # each rump cheek is a soft round piece of the idle picture, so it can be stretched over the body
    U = CELL/280; ch = np.zeros((2*CELL, 8*CELL, 4), np.uint8); yy, xx = np.mgrid[0:CELL, 0:CELL]+.5
    for c in range(8):
        t = math.radians(45*c)
        for i, ax in enumerate((-15.4, 15.4)):
            x, y = ax*U, 37*U; cx, cy = CELL/2+x*math.cos(t)-y*math.sin(t), CELL/2+x*math.sin(t)+y*math.cos(t)
            m = np.clip((20.8*U-np.hypot(xx-cx, yy-cy))/(8*U), 0, 1); m = m*m*(3-2*m)
            p = sheet[:CELL, c*CELL:(c+1)*CELL].copy(); p[..., 3] = (p[..., 3]*m).round(); p[p[..., 3] == 0] = 0; ch[i*CELL:(i+1)*CELL, c*CELL:(c+1)*CELL] = p
    Image.fromarray(ch).save(out/'frogcheeks.png', optimize=True)
    for i in (0, 1):
        w = ch[i*CELL:(i+1)*CELL, :CELL, 3].astype(float); print('cheek', i, 'centre in art units', (w*xx).sum()/w.sum()/U-140+100, (w*yy).sum()/w.sum()/U-140+100)
i = sheet[:CELL, :CELL, 3]; mid = np.where(i[:, CELL//2-1] > 128)[0]; print('snout', (CELL/2-mid[0])/U, 'tail', (mid[-1]+1-CELL/2)/U)
