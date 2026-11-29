"""Draws the cute frog tray/app icon (16/24/32/48/256 px) into assets/frog.ico.
Run: uv run --with pillow python tools/make-icon.py
"""
from pathlib import Path
from PIL import Image, ImageDraw

S = 1024  # draw large, downscale for clean edges
GREEN, DARK, CHEEK = (110, 190, 90), (40, 95, 45), (245, 150, 150)

img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
# eye bumps, then the head over them
for cx in (300, 724):
    d.ellipse((cx - 190, 110, cx + 190, 490), fill=GREEN, outline=DARK, width=36)
d.ellipse((90, 300, 934, 900), fill=GREEN, outline=DARK, width=40)
for cx in (300, 724):
    d.ellipse((cx - 150, 150, cx + 150, 450), fill=(255, 255, 255))
    d.ellipse((cx - 75, 230, cx + 75, 400), fill=(25, 30, 25))
    d.ellipse((cx - 45, 245, cx + 5, 300), fill=(255, 255, 255))  # eye shine
d.arc((330, 520, 694, 780), start=20, end=160, fill=DARK, width=40)  # smile
for cx in (230, 794):
    d.ellipse((cx - 70, 600, cx + 70, 690), fill=CHEEK)

out = Path(__file__).resolve().parent.parent / "assets" / "frog.ico"
out.parent.mkdir(exist_ok=True)
img.save(out, sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (256, 256)])
img.resize((256, 256), Image.LANCZOS).save(out.with_suffix(".png"))
print(out, out.stat().st_size, "bytes")
