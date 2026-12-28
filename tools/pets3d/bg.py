# blender -b --factory-startup -P bg.py -- <work folder> a.py b.py ... : runs the files in order in one namespace, without a window.
# A file may leave a function `one` behind (one step of a long job): it is called until it returns None.
import bpy, os, sys, time
A = sys.argv[sys.argv.index('--')+1:]; ROOT = A[0]; NS = {'__name__': 'njpets', 'ROOT': ROOT}; t = time.time()
for f in A[1:]:
    exec(compile(open(os.path.join(ROOT, 'up', f), encoding='utf8').read(), f, 'exec'), NS)
    while NS.get('one') and NS['one']() is not None: pass
    NS.pop('one', None); print('RAN', f, '%.1fs' % (time.time()-t), flush=True)
