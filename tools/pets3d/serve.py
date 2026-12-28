# Runs inside the visible Blender on the PC: executes every .py dropped into inbox, in order, in one namespace.
import bpy, os, glob, traceback, io, contextlib, time
ROOT = r'O:\Burrito\projects\NJ-Wallpaper-pets'; BOX = os.path.join(ROOT, 'inbox'); NS = {'__name__': 'njpets', 'ROOT': ROOT}
def poll():
    for f in sorted(glob.glob(os.path.join(BOX, '*.py'))):
        try: open(f, 'rb+').close()
        except OSError: return .4   # still being copied
        out = io.StringIO(); t = time.time()
        try:
            with contextlib.redirect_stdout(out): exec(compile(open(f, encoding='utf8').read(), f, 'exec'), NS)
            ok = 'OK'
        except Exception: out.write(traceback.format_exc()); ok = 'ERROR'
        open(f[:-3]+'.log', 'w', encoding='utf8').write(out.getvalue()+f'\n{ok} {time.time()-t:.1f}s'); os.replace(f, f[:-3]+'.ran')
    return .4
bpy.app.timers.register(poll, persistent=True)
