# Frames of the proof loop: every pose once, turned to each heading it is needed at (the light does not turn).
import time; t0 = time.time()
def pose_at(u):   # one hop: crouch, launch, air, land, rest
    K = [(0, IDLE), (.18, CROUCH), (.34, LAUNCH), (.55, AIR), (.74, LAND), (1, IDLE)]; e = lambda t: t*t*(3-2*t)
    for (a, A), (b, B) in zip(K, K[1:]):
        if u <= b: return between(A, B, e((u-a)/(b-a)))
def series(P, names, **kw):
    studio(320, 24); frog(P, **kw); h = bpy.data.objects.new('turn', None); S.collection.objects.link(h); bpy.context.view_layer.update()
    for o in S.objects:
        if o.type in ('MESH', 'CURVE'): o.parent = h
    for n, deg in names: h.rotation_euler.z = math.radians(-deg); shoot(n)
def run(jobs):
    for P, names, kw in jobs: series(P, names, **kw)
OUT_, BACK, REST = -62, 118, 20
JOBS = [(pose_at(i/11), [(f'h_out_{i:02d}', OUT_), (f'h_back_{i:02d}', BACK)], {}) for i in range(1, 11)]
JOBS += [(dict(IDLE, breath=.5-.5*math.cos(2*math.pi*i/8)), [(f'zz_{i}', REST)], dict(lids=1)) for i in range(5)]
JOBS += [(IDLE, [(f'turn_{d}', d) for d in range(-62, 119, 20)]+[('i_out', OUT_), ('i_back', BACK), ('i_rest', REST)], {})]
def step():
    if JOBS: run([JOBS.pop(0)]); return .05
    open(os.path.join(ROOT, 'out', 'loop.done'), 'w').write(f'{time.time()-t0:.0f}s')
bpy.app.timers.register(step); print(len(JOBS), 'poses')
