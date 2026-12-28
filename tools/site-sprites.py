"""Writes the website's sprite sheets (docs/site/pets/*.webp) from assets/pets/*.png: 128 px cells (the app's are 160),
the frog's cheek layer and the homes sheet (half size). Run after tools/pets3d/build_sheet.py: PYTHONUTF8=1 uv run --with pillow tools/site-sprites.py"""
import pathlib
from PIL import Image
root = pathlib.Path(__file__).resolve().parent.parent
src, out = root / 'assets/pets', root / 'docs/site/pets'
out.mkdir(parents=True, exist_ok=True)
for name, k in [('frog', .8), ('cricket', .8), ('lizard', .8), ('penguin', .8), ('frogcheeks', .8), ('nests', .5)]:
    im = Image.open(src / f'{name}.png').convert('RGBA')
    im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    im.save(out / f'{name}.webp', 'WEBP', quality=74, alpha_quality=100, method=4)
    print(name, im.size, (out / f'{name}.webp').stat().st_size // 1024, 'KB')
