"""Proof loop: real 1:1 desktop size (a 960x540 piece of the screen), today's sprite never shown here. Last frame = first frame."""
import math, os, sys, glob, subprocess
from PIL import Image, ImageDraw, ImageFont, ImageFilter
L = sys.argv[1];  # work folder: frames/ goes in, proof.mp4 comes out
F = os.path.join(L, 'frames'); N = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
W, H, FPS, SS = 960, 540, 25, 1; SIZE = 150
bg = Image.open(f'{N}/tools/hero/art/pond.webp').convert('RGB').resize((W, H), Image.LANCZOS).convert('RGBA')
font = ImageFont.truetype(f'{N}/assets/fonts/NJSans-Medium.ttf', 15); fb = ImageFont.truetype(f'{N}/assets/fonts/NJSans-Bold.ttf', 17)
def load(n, size):
    im = Image.open(f'{F}/{n}.png').convert('RGBA')
    # the painted dark edge of the hero picture: a thin line round the silhouette
    a = im.getchannel('A'); big = a.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(.8)); e = Image.new('RGBA', im.size, (58, 14, 4, 255)); e.putalpha(big.point(lambda v: int(v*.9))); e.alpha_composite(im)
    return e.resize((size, round(size*im.height/im.width)), Image.LANCZOS)
C = {}
def sp(n, size=SIZE): return C.setdefault((n, size), None) or C.__setitem__((n, size), load(n, size)) or C[(n, size)]
HOME, FOLD = (690, 380), (230, 135)
pad = Image.open(f'{F}/lily.png').convert('RGBA').resize((280, 224), Image.LANCZOS)
def icon(d, x, y, name):
    d.rounded_rectangle((x-24, y-22, x-2, y-8), 4, fill=(214, 158, 46)); d.rounded_rectangle((x-24, y-17, x+24, y+18), 5, fill=(246, 193, 79)); tw = d.textlength(name, font=font)
    d.text((x-tw/2+1, y+25), name, font=font, fill=(0, 0, 0, 200)); d.text((x-tw/2, y+24), name, font=font, fill='white')
ease = lambda t: t*t*(3-2*t)
def hop(u, a, b, tag):   # u 0..1 over one hop: on the ground until launch and after landing
    i = min(10, max(1, round(u*11))); f = min(1, max(0, (u-.28)/.46)); x = a[0]+(b[0]-a[0])*f; y = a[1]+(b[1]-a[1])*f; return f'h_{tag}_{i:02d}', x, y, math.sin(math.pi*f)
mid = tuple((p+q)/2 for p, q in zip(HOME, FOLD)); stop = (FOLD[0]+62, FOLD[1]+48); mid = tuple((p+q)/2 for p, q in zip(HOME, stop))
def turn(a, b, t):
    v = a+(b-a)*ease(t); s = -62+20*round((v+62)/20); return f'turn_{max(-62, min(118, s))}'
def state(t):   # seconds -> sprite, x, y, lift, bubble 0..1
    z = lambda t: f'zz_{[0, 1, 2, 3, 4, 3, 2, 1][int(t/2.4*8) % 8]}'
    if t < 1.2: return z(t), *HOME, 0, 0
    if t < 1.6: return 'i_rest', *HOME, 0, 0
    if t < 1.9: return turn(20, -62, (t-1.6)/.3), *HOME, 0, 0
    if t < 2.55: return *hop((t-1.9)/.65, HOME, mid, 'out'), 0
    if t < 3.2: return *hop((t-2.55)/.65, mid, stop, 'out'), 0
    if t < 5.0: k = min(1, (t-3.3)/.18, (5.0-t)/.15); return 'i_out', *stop, 0, max(0, k)
    if t < 5.5: return turn(-62, 118, (t-5)/.5), *stop, 0, 0
    if t < 6.15: return *hop((t-5.5)/.65, stop, mid, 'back'), 0
    if t < 6.8: return *hop((t-6.15)/.65, mid, HOME, 'back'), 0
    if t < 7.2: return turn(118, 20, (t-6.8)/.4), *HOME, 0, 0
    if t < 7.6: return 'i_rest', *HOME, 0, 0
    return z(t-8.4+2.4*4), *HOME, 0, 0   # 1.2 s of sleep left: the breath runs straight into frame 0
D = 8.4+0.4
def frame(t):
    t = t if t < 7.6 else t
    n, x, y, up, bub = state(t); im = bg.copy(); im.alpha_composite(pad, (HOME[0]-140, HOME[1]-118)); d = ImageDraw.Draw(im); icon(d, *FOLD, 'Holiday'); icon(d, 860, 90, 'Work')
    s = round(SIZE*(1+.16*up)); p = sp(n, s); sh = Image.new('RGBA', im.size, 0); m = Image.new('L', im.size, 0); m.paste(p.getchannel('A').point(lambda v: int(v*(.55-.25*up))), (round(x-s/2+5+14*up), round(y-s/2+7+30*up))); sh.putalpha(m.filter(ImageFilter.GaussianBlur(4+5*up))); im = Image.alpha_composite(im, sh)
    im.alpha_composite(p, (round(x-s/2), round(y-s/2-16*up)))
    if bub > 0:
        txt = 'HolidayFrog'; b = Image.new('RGBA', (150, 52), 0); q = ImageDraw.Draw(b); w = q.textlength(txt, font=fb); q.rounded_rectangle((75-w/2-12, 2, 75+w/2+12, 36), 12, fill=(243, 250, 246, 255)); q.polygon([(68, 35), (82, 35), (75, 45)], fill=(243, 250, 246, 255)); q.text((75-w/2, 8), txt, font=fb, fill=(8, 22, 28)); k = max(.05, bub); b = b.resize((max(1, int(150*k)), max(1, int(52*k))), Image.LANCZOS); im.alpha_composite(b, (int(FOLD[0]-b.width/2), int(FOLD[1]-26-b.height)))
    return im.convert('RGB')
if __name__ == '__main__':
    D = 8.8; n = round(D*FPS); out = os.path.join(L, 'proof'); p = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', str(FPS), '-i', '-', '-c:v', 'libx264', '-crf', '14', '-pix_fmt', 'yuv420p', out+'.mp4'], stdin=subprocess.PIPE)
    fr = [frame(i/FPS) for i in range(n)]
    for f in fr: p.stdin.write(f.tobytes())
    p.stdin.close(); p.wait()
    import numpy as np
    seam = np.abs(np.asarray(fr[0], int)-np.asarray(fr[-1], int)).mean(); step = np.abs(np.asarray(fr[0], int)-np.asarray(fr[1], int)).mean(); print(f'frames {n}, seam {seam:.3f}, normal step {step:.3f}')
    sheet = Image.new('RGB', (W*2, H*3)); [sheet.paste(fr[int(t*FPS)], (W*(i % 2), H*(i//2))) for i, t in enumerate((0.4, 1.75, 2.2, 3.9, 5.85, 7.4))]; sheet.save(out+'.png')
