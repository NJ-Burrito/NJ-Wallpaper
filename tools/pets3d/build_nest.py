"""Puts a rendered home (560 x 448) into its cell of nests.png. uv run --with pillow python tools/pets3d/build_nest.py <render.png> frog|cricket|lizard|penguin|quilt"""
import pathlib, sys
from PIL import Image
f = pathlib.Path(__file__).resolve().parents[2]/'assets/pets/nests.png'; sheet = Image.open(f).convert('RGBA')
x, y = {'frog': (0, 0), 'cricket': (280, 0), 'lizard': (0, 224), 'penguin': (280, 224), 'quilt': (0, 448)}[sys.argv[2]]
im = Image.open(sys.argv[1]).convert('RGBA').convert('RGBa').resize((280, 224), Image.LANCZOS).convert('RGBA')
b = im.getchannel('A').point(lambda v: 255*(v > 5)).getbbox(); print(sys.argv[2], 'paint', b); assert b[0] >= 2 and b[1] >= 2 and b[2] <= 278 and b[3] <= 222, 'too close to the edge of its cell'
sheet.paste(im, (x, y)); sheet.save(f, optimize=True)
