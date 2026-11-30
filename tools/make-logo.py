"""Builds the NJ-Wallpaper logo exports from the three hand-written vector masters in assets/.

  assets/logo.svg        full mark   (48 px and up)
  assets/logo-small.svg  simplified  (20, 24, 32, 40 px)
  assets/logo-tiny.svg   pixel-grid  (16 px)

Writes assets/logo-1024.png, assets/logo-256.png, assets/app.ico (16 20 24 32 40 48 64 128 256) and the
check sheet docs/design/logo-sheet.png. Each master is rendered once at 1024 px by headless Edge on a transparent
page, then reduced with Lanczos (the tiny master is a 16-unit grid, so its 16 px frame lands on whole pixels).
Run:  uv run --with pillow python tools/make-logo.py
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
MASTER = {"full": "logo.svg", "small": "logo-small.svg", "tiny": "logo-tiny.svg"}


def variant(px: int) -> str:
    return "tiny" if px <= 16 else "small" if px <= 40 else "full"


def edge() -> str:
    for base in (os.environ.get("ProgramFiles(x86)"), os.environ.get("ProgramFiles")):
        if base:
            p = Path(base) / "Microsoft/Edge/Application/msedge.exe"
            if p.exists():
                return str(p)
    sys.exit("msedge.exe not found")


def render_master(name: str, work: Path) -> Image.Image:
    svg = (ASSETS / MASTER[name]).read_text(encoding="utf-8").split("?>", 1)[-1]
    page = work / f"{name}.html"
    page.write_text(f'<!doctype html><html><body style="margin:0;background:transparent">{svg}</body></html>', encoding="utf-8")
    out = work / f"{name}.png"
    prof = work / f"profile-{name}"
    subprocess.run(
        [edge(), "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
         "--default-background-color=00000000", f"--user-data-dir={prof}", "--window-size=1024,1024",
         "--virtual-time-budget=1500", f"--screenshot={out}", page.as_uri()],
        check=True, timeout=120, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not out.exists():
        sys.exit(f"edge wrote no screenshot for {name}")
    return Image.open(out).convert("RGBA").crop((0, 0, 1024, 1024))


def font(size: int, bold=False):
    home = Path(os.environ.get("USERPROFILE", ""))
    for p in (home / "AppData/Local/Microsoft/Windows/Fonts" / f"thmanyahsans-{'Bold' if bold else 'Regular'}.otf",
              Path("C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf")):
        if p.exists():
            return ImageFont.truetype(str(p), size)
    return ImageFont.load_default()


def sheet(frames: dict, big: Image.Image, dest: Path):
    W, H = 1600, 860
    s = Image.new("RGB", (W, H), "#0B1F26")
    d = ImageDraw.Draw(s)
    d.rectangle((1080, 0, W, H), fill="#EEF2EF")

    def put(img, xy):
        s.paste(img, xy, img)

    d.text((40, 28), "NJ-Wallpaper logo  -  full master", font=font(24, True), fill="#E8F1F1")
    put(big.resize((420, 420), Image.LANCZOS), (40, 80))
    small = (16, 20, 24, 32, 40, 48, 64, 128)
    d.text((500, 80), "ico frames at real size (256 is the big one)", font=font(18), fill="#8FB0B5")
    x = 500
    for px in small:
        put(frames[px], (x, 120))
        x += px + 16
    d.text((500, 330), "pixel zoom x8 (nearest): 16 20 24", font=font(18), fill="#8FB0B5")
    zx = 500
    for px in (16, 20, 24):
        z = frames[px].resize((px * 8, px * 8), Image.NEAREST)
        put(z, (zx, 370))
        zx += z.width + 20
    for i, (bg, fg) in enumerate((("#14232A", "#E8F1F1"), ("#F3F6F4", "#10202A"))):
        y = 640 + i * 100
        d.rounded_rectangle((500, y, 1060, y + 84), 10, fill=bg)
        d.text((516, y + 6), "tray / taskbar sizes", font=font(14), fill=fg)
        tx = 516
        for px in (16, 20, 24, 32, 40):
            put(frames[px], (tx, y + 40))
            tx += px + 24
    d.text((1110, 80), "on light", font=font(18), fill="#4E5A54")
    put(big.resize((220, 220), Image.LANCZOS), (1110, 120))
    x = 1110
    for px in (128, 64, 48, 32, 24, 16):
        put(frames[px], (x, 380))
        x += px + 16
    s.save(dest)


def main():
    work = Path(tempfile.mkdtemp(prefix="njw-logo-"))
    try:
        masters = {n: render_master(n, work) for n in MASTER}
    finally:
        shutil.rmtree(work, ignore_errors=True)
    frames = {px: masters[variant(px)].resize((px, px), Image.LANCZOS) for px in SIZES}
    masters["full"].save(ASSETS / "logo-1024.png")
    masters["full"].resize((256, 256), Image.LANCZOS).save(ASSETS / "logo-256.png")
    frames[256].save(ASSETS / "app.ico", format="ICO", sizes=[(s, s) for s in SIZES],
                     append_images=[frames[s] for s in SIZES if s != 256])
    got = sorted(Image.open(ASSETS / "app.ico").info.get("sizes", []))
    print("app.ico frames:", got)
    dest = ROOT / "docs" / "design"
    dest.mkdir(parents=True, exist_ok=True)
    sheet(frames, masters["full"], dest / "logo-sheet.png")
    print("wrote", dest / "logo-sheet.png")


if __name__ == "__main__":
    main()
