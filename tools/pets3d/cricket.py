# The cricket (run after a_lib.py). cricket(pose) builds one pose from numbers. The body is the same balls in every pose (the app moves and
# squashes it); only legs, wings and feelers differ. Coordinates: head towards +Y, one model unit = 100 art units of the app (WIDE_CELL = 2.8).
# Pairs are (left, right) with x written positive; the left one is mirrored.
FH, MH, HH = (.27, .26, .20), (.27, -.08, .20), (.20, -.36, .24)   # front, middle and hind hips
both = lambda a: (a, a)
def pose(F=((.66, .58),)*2, M=((.64, .17),)*2, H=(((.88, -.24, .36), (.66, -.68, .12), (.79, -.86, .08)),)*2,
         ant=((.34, 1.12, .62), (.70, .98, .46)), wing=(0, 0), extra=None):
    return dict(F=F, M=M, H=H, ant=ant, wing=wing, extra=extra)
def between(A, B, t):
    f = lambda a, b: tuple(f(x, y) for x, y in zip(a, b)) if isinstance(a, tuple) else a+(b-a)*t
    return {k: A[k] if k == 'extra' else f(A[k], B[k]) for k in A}
def _mats():
    m = Mat('cri skin'); rim = m.rim(); geo = m.n('NewGeometry'); up = m.n('SeparateXYZ'); m.l(geo.outputs['Normal'], up.inputs[0])
    pos = m.n('SeparateXYZ'); m.l(m.n('TexCoord').outputs['Object'], pos.inputs[0]); side = m.ramp(m.math('ABSOLUTE', pos.outputs['X'], 0), .12, .40)
    mott = m.ramp(m.tex('TexNoise', 3.4), .4, .66)
    body = m.mix(side, '63c42a', '2c8a1e'); body = m.mix(m.math('MULTIPLY', mott, .45), body, '3f9c1c')
    head = m.mix(mott, 'a2e240', '7ccc2a'); col = m.mix(m.attr('head'), body, head)
    col = m.mix(m.attr('limb'), col, m.mix(mott, '7cca2c', '4ea81e')); col = m.mix(m.ramp(m.attr('thigh'), .2, .7), col, m.mix(mott, 'b8dc34', '86c224'))
    col = m.mix(m.ramp(m.attr('joint'), .15, .7), col, 'd8901c'); col = m.mix(m.ramp(m.attr('foot'), .3, .8), col, 'f2d466')
    col = m.mix(m.ramp(m.attr('cheek'), .25, .9, 0, .75), col, 'ffc44e')
    col = m.mix(m.ramp(up.outputs['Z'], .42, -.05), col, 'e4f29a')                      # the light belly edge
    col = m.mix(m.ramp(rim, .66, .97, 0, .9), col, '1d4a08')                            # the painted dark edge
    m.l(col, m.b.inputs['Base Color']); b = m.n('Bump'); b.inputs['Strength'].default_value = .07; b.inputs['Distance'].default_value = .02; m.l(m.tex('TexVoronoi', 30), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    for k, v in dict(Roughness=.42, Coat_Weight=.6, Coat_Roughness=.16, Subsurface_Weight=.14, Subsurface_Scale=.06).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    def plain(name, col, rough=.35, coat=.6, alpha=1, glow=0):
        q = Mat(name); q.b.inputs['Base Color'].default_value = srgb(col); q.b.inputs['Roughness'].default_value = rough; q.b.inputs['Coat Weight'].default_value = coat
        q.b.inputs['Alpha'].default_value = alpha
        if glow: q.b.inputs['Emission Color'].default_value = srgb(col); q.b.inputs['Emission Strength'].default_value = glow
        return q.m
    e = Mat('cri eye'); g = e.mix(e.ramp(e.tex('TexNoise', 7), .35, .7), 'fff2bc', 'ffe494'); g = e.mix(e.ramp(e.rim(), .62, .97), g, '8a4c06'); e.l(g, e.b.inputs['Base Color'])
    e.l(g, e.b.inputs['Emission Color']); e.b.inputs['Emission Strength'].default_value = .22
    for k, v in dict(Roughness=.1, Coat_Weight=1, Coat_Roughness=.03).items(): e.b.inputs[k.replace('_', ' ')].default_value = v
    w = Mat('cri wing'); at = w.attr('t'); au = w.attr('u'); c = w.mix(w.ramp(at, .1, .95), 'd6f57e', 'ffcf62'); c = w.mix(w.ramp(au, .0, .8), 'f4ffb8', c); c = w.mix(w.ramp(au, .74, 1), c, 'b8a828'); w.l(c, w.b.inputs['Emission Color']); w.b.inputs['Emission Strength'].default_value = .2
    w.l(c, w.b.inputs['Base Color']); w.b.inputs['Alpha'].default_value = .80
    for k, v in dict(Roughness=.2, Coat_Weight=1, Coat_Roughness=.06).items(): w.b.inputs[k.replace('_', ' ')].default_value = v
    return dict(skin=m.m, eye=e.m, wing=w.m, pupil=plain('cri pupil', '140a04', .06, 1), glint=plain('cri glint', 'ffffff', .4, 0, 1, 1.3),
                vein=plain('cri vein', '8c7a1c'), ant=plain('cri ant', 'b8740f', .3, .8), ink=plain('cri ink', '2a3c06', .5, .2),
                jaw=plain('cri jaw', '7a3a08'), leaf=plain('cri leaf', '3fae3a', .4, .5, 1, .08), leafv=plain('cri leafv', 'c8ee80'))
def _fresh(name):
    for o in [o for o in bpy.data.objects if o.name == name]: bpy.data.objects.remove(o, do_unlink=True)
def tube(name, pts, rad, mat):
    """A round line through `pts`, `rad` thick at each (a number: the same all along)."""
    _fresh(name); c = bpy.data.curves.new(name, 'CURVE'); c.dimensions = '3D'; c.bevel_depth = 1; c.bevel_resolution = 3; c.use_fill_caps = True
    s = c.splines.new('POLY'); s.points.add(len(pts)-1)
    for i, p in enumerate(pts): s.points[i].co = (*p, 1); s.points[i].radius = rad[i] if hasattr(rad, '__len__') else rad
    o = bpy.data.objects.new(name, c); S.collection.objects.link(o); c.materials.append(mat); return o
def sheet_mesh(name, P, n, m, mat, thick=0):
    """A surface from P(t, u), t 0..1 along it and u -1..1 across; `t` and `u` (absolute) are kept for the material."""
    _fresh(name); v = [P(i/n, -1+2*j/m) for i in range(n+1) for j in range(m+1)]
    f = [(i*(m+1)+j, (i+1)*(m+1)+j, (i+1)*(m+1)+j+1, i*(m+1)+j+1) for i in range(n) for j in range(m)]
    me = bpy.data.meshes.new(name); me.from_pydata(v, [], f); me.update()
    for k, val in (('t', [i/n for i in range(n+1) for j in range(m+1)]), ('u', [abs(-1+2*j/m) for i in range(n+1) for j in range(m+1)])):
        me.attributes.new(k, 'FLOAT', 'POINT').data.foreach_set('value', np.array(val, 'f4'))
    o = bpy.data.objects.new(name, me); S.collection.objects.link(o); me.shade_smooth(); me.materials.append(mat)
    if thick: q = o.modifiers.new('thick', 'SOLIDIFY'); q.thickness = thick; q.offset = 0
    return o
def quad(a, b, c, t): return tuple((1-t)**2*x+2*t*(1-t)*y+t*t*z for x, y, z in zip(a, b, c))
# the hind body: half width, half height, centre height along y
TAIL = ([-.62, -.48, -.30, -.10, .10], [.17, .29, .35, .345, .28], [.14, .22, .26, .27, .25], [.21, .25, .27, .28, .29])
def top_of_back(x, y):
    y = max(-.66, min(.10, y)); w, h, z = (float(np.interp(y, TAIL[0], TAIL[i])) for i in (1, 2, 3))
    head = .36+.30*math.sqrt(max(0, 1-(x/.425)**2-((y-.38)/.37)**2))
    return max(z+h*math.sqrt(max(.12, 1-(x/(w*1.04))**2)), head+.01)
def wing(side, spread, lift, mt):
    """One veined wing lying on the back; `spread` (degrees) and `lift` open it about its root, for the song."""
    a = math.radians(spread)*side; rx, ry = .13*side, .08
    def P(t, u):
        w = .205*math.sin(math.pi*min(1, .004+.976*t))**.55; cx = side*(.13+.035*math.sin(math.pi*t)-.19*t*t); y = .075-.80*t
        x = cx+u*w*side; z = top_of_back(x, y)+.035+.012*side*(side > 0)+.02*(1-u*u)
        dx, dy = x-rx, y-ry
        return (rx+dx*math.cos(a)-dy*math.sin(a), ry+dx*math.sin(a)+dy*math.cos(a), z+lift*t)
    sheet_mesh(f'wing{side}', P, 24, 10, mt['wing'])
    lift_ = lambda p: (p[0], p[1], p[2]+.012)
    for i, us in enumerate((-.08, .50)):
        tube(f'vein{side}{i}', [lift_(P(t, us*math.sin(math.pi*min(1, t*.8+.1)))) for t in [.04+k*(.86 if i == 0 else .78)/12 for k in range(13)]], .010 if i == 0 else .0075, mt['vein'])
    for i, t0 in enumerate((.30, .55)):
        tube(f'cross{side}{i}', [lift_(P(t0+.20*s, -.12+.95*s)) for s in (0, .25, .5, .75, 1)], .006, mt['vein'])
    tube(f'wrim{side}', [P(k/30, 1) for k in range(31)]+[P(1-k/30, -1) for k in range(31)], .009, mt['vein'])
def cricket(P, pupils=False, name='cricket'):
    mt = _mats(); k = Skin()
    for i in range(20):   # one plump tail from rump to neck
        y = -.62+.72*i/19; w, h, z = (float(np.interp(y, TAIL[0], TAIL[j])) for j in (1, 2, 3)); k.ball((0, y, z), (w, .13, h), 'body')
    k.ball((0, .38, .36), (.425, .37, .30), 'head')
    for x in (-1, 1):
        M = lambda p: (p[0]*x, p[1], p[2]); j = (x+1)//2
        k.ball(M((.22, .49, .38)), (.22, .21, .22), 'head')               # the eye mounds
        k.ball(M((.31, .28, .50)), (.095, .08, .035), 'cheek')
        if P['F'][j]:   # the front leg (the app draws its own while the cricket writes)
            f = (*P['F'][j], .09); e = lerp(FH, f, .5); e = (e[0]+.10, e[1], .24)
            k.limb([M(FH), M(e), M((f[0], f[1], f[2]))], [.11, .088, .066], 'limb', .55); k.ball(M(e), (.092,)*3, 'joint'); k.ball(M((f[0], f[1], .085)), (.108, .108, .072), 'foot')
        f = (*P['M'][j], .09); e = lerp(MH, f, .5); e = (e[0], e[1]+.06, .25)
        k.limb([M(MH), M(e), M(f)], [.11, .086, .064], 'limb', .55); k.ball(M(e), (.09,)*3, 'joint'); k.ball(M((f[0], f[1], .085)), (.104, .104, .07), 'foot')
        knee, ankle, foot = P['H'][j]
        mid = lerp(HH, knee, .42)
        k.limb([M(HH), M((mid[0], mid[1], mid[2]+.02)), M(knee)], [.135, .19, .095], 'thigh', .5)   # the thick jumping thigh
        k.ball(M(knee), (.108,)*3, 'joint')
        k.limb([M(knee), M(ankle)], [.082, .060], 'limb', .55); k.ball(M(ankle), (.072,)*3, 'joint')
        k.limb([M(ankle), M(foot)], [.060, .058], 'limb', .55); k.ball(M((foot[0], foot[1], .075)), (.098, .098, .062), 'foot')
    far = max(math.hypot(c[0], c[1])+max(r[0], r[1]) for c, r, _ in k.b); assert far < 1.29, f'the pose leaves its cell: {far:.3f}'
    o = k.mesh(name, .0125, 14); k.paint(o, ['body', 'head', 'limb', 'thigh', 'joint', 'foot', 'cheek']); obj(o, mt['skin'])
    for x in (-1, 1):
        c = Vector((.228*x, .50, .56)); ball(f'eye{x}', c, .187, mt['eye'])
        if pupils:
            d = Vector((.02, .30, 1)).normalized(); ball(f'pupil{x}', c+d*.075, (.158, .158, .123), mt['pupil']); ball(f'glint{x}', c+d*.192+Vector((-.055, .055, -.006)), .041, mt['glint']); ball(f'glintb{x}', c+d*.192+Vector((.055, -.052, -.006)), .019, mt['glint'])
        ctrl, tip = P['ant']; pts = [quad((.17*x, .66, .52), (ctrl[0]*x, ctrl[1], ctrl[2]), (tip[0]*x, tip[1], tip[2]), i/20) for i in range(21)]
        assert math.hypot(tip[0], tip[1])+.05 < 1.29, 'a feeler leaves the cell'
        tube(f'feeler{x}', pts, [.036-.016*i/20 for i in range(21)], mt['ant']); ball(f'knob{x}', pts[-1], .046, mt['ant'], seg=16)
    dg = bpy.context.evaluated_depsgraph_get(); skin = o.evaluated_get(dg)
    def on_skin(x, y): hit = skin.ray_cast(Vector((x, y, 3)), Vector((0, 0, -1))); return (x, y, hit[1].z+.006)
    tube('smile', [on_skin(.09*u, .728-.036*(1-u*u)) for u in [-1+i/6 for i in range(13)]], [.006+.008*math.sin(math.pi*i/12) for i in range(13)], mt['ink'])
    for x in (-1, 1): wing(x, P['wing'][0], P['wing'][1], mt)
    if P['extra']:   # a leaf in the jaws, bitten on its right side at the app's bite point
        def leaf(t, u):
            w = .135*math.sin(math.pi*min(1, .05+.93*t))**.6
            if u > 0: w *= 1-.30*math.exp(-((t-.73)/.09)**2)
            return (.02+u*w, .68+.48*t, .40+.05*u*u)
        sheet_mesh('leaf', leaf, 36, 8, mt['leaf'], .03)
        tube('midrib', [(.02, .70+.42*i/8, .428) for i in range(9)], [.014-.001*i for i in range(9)], mt['leafv'])
        for i in range(3):
            for x in (-1, 1): tube(f'lv{i}{x}', [(.02, .80+.10*i, .428), (.02+x*.075, .85+.10*i, .44)], .006, mt['leafv'])
        gap = .105 if P['extra'] == 'open' else .045
        for x in (-1, 1): ball(f'jaw{x}', (x*gap, .735, .46), (.052, .072, .045), mt['jaw'], seg=20)
    return o

# ---- the app's sheet: one row per pose, in the order of `row` in src/pet/draw/cricket.rs
IDLE = pose()
# tripods: front left, middle right and hind left step forward in A, the other three in B
STEP = dict(F=((.62, .82), (.70, .36)), M=((.63, -.02), (.62, .34)), H=(((.84, -.10, .36), (.66, -.54, .12), (.82, -.70, .08)), ((.90, -.36, .36), (.62, -.76, .12), (.70, -.94, .08))))
TRIPA = pose(**STEP, ant=((.28, 1.16, .62), (.62, 1.05, .46)))
TRIPB = pose(**{k: (v[1], v[0]) for k, v in STEP.items()}, ant=((.40, 1.08, .62), (.76, .90, .46)))
TRIPAB, TRIPBA = between(IDLE, TRIPA, .30), between(IDLE, TRIPB, .30)
CROUCH = pose(F=both((.72, .52)), M=both((.70, .14)), H=both(((.88, .02, .36), (.68, -.52, .12), (.90, -.76, .08))), ant=((.42, 1.05, .62), (.82, .82, .44)))
LAUNCH = pose(F=both((.52, .74)), M=both((.60, .22)), H=both(((.46, -.72, .30), (.42, -.98, .20), (.45, -1.09, .14))), ant=((.34, .98, .66), (.86, .66, .50)))
AIR = pose(F=both((.66, .72)), M=both((.68, .22)), H=both(((.68, -.44, .36), (.54, -.90, .20), (.68, -.96, .14))), ant=((.40, 1.06, .66), (.88, .72, .50)))
LAND = pose(F=both((.76, .66)), M=both((.74, .10)), H=both(((.90, -.08, .34), (.74, -.60, .12), (.90, -.74, .08))), ant=((.30, 1.18, .60), (.60, 1.08, .42)))
NIBBLE = pose(F=both((.20, .82)), ant=((.40, 1.02, .66), (.80, .90, .48)), extra='open')
NIBBLE2 = dict(NIBBLE, F=both((.17, .80)), extra='shut')
SING = pose(F=both((.70, .62)), M=both((.68, .14)), ant=((.46, 1.10, .70), (.90, .84, .56)))
CHIRP, CHIRP2, CHIRP3 = (dict(SING, wing=w) for w in ((24, .16), (40, .24), (11, .09)))
SLEEP = pose(F=both((.34, .70)), M=both((.50, .02)), H=both(((.58, -.14, .30), (.44, -.62, .10), (.50, -.76, .08))), ant=((.76, .92, .46), (.66, .10, .30)))
INK = dict(IDLE, F=(None, None))
SHEET = [('idle', IDLE), ('tripA', TRIPA), ('tripB', TRIPB), ('crouch', CROUCH), ('air', AIR), ('nibble', NIBBLE), ('chirp', CHIRP), ('nibble2', NIBBLE2),
         ('chirp2', CHIRP2), ('chirp3', CHIRP3), ('sleep', SLEEP), ('ink', INK), ('tripAB', TRIPAB), ('tripBA', TRIPBA), ('launch', LAUNCH), ('land', LAND)]
PET, WIDE_CELL = 'cricket', 2.8
def draw(n, P): cricket(P)

# ---- the home: a tent of curled leaves on moss, seen at the angle of the other homes. The sleeper lies at (0, -.22), its head to the right.
def _leaf_mat(name, low, mid, tip, glow=.16):
    m = Mat(name); t = m.attr('t'); u = m.attr('u')
    c = m.mix(m.ramp(t, .0, .6), low, mid); c = m.mix(m.ramp(t, .55, 1), c, tip); c = m.mix(m.math('MULTIPLY', m.ramp(m.tex('TexNoise', 2.6), .42, .68), .4), c, low)
    side = m.math('ABSOLUTE', m.math('SINE', m.math('SUBTRACT', m.math('MULTIPLY', t, 28), m.math('MULTIPLY', u, 6.5)), 0), 0)
    c = m.mix(m.math('MULTIPLY', m.ramp(side, .0, .22, 1, 0), m.ramp(u, .80, .94, .75, 0)), c, 'd2f282')
    c = m.mix(m.ramp(u, .035, .085, 1, 0), c, 'e4fa9c'); c = m.mix(m.ramp(u, .88, 1), c, '1c4c0a'); c = m.mix(m.ramp(m.rim(), .68, .97, 0, .8), c, '123806')
    m.l(c, m.b.inputs['Base Color']); m.l(c, m.b.inputs['Emission Color']); m.b.inputs['Emission Strength'].default_value = glow   # light through the leaf
    for k, v in dict(Roughness=.55, Coat_Weight=.22, Coat_Roughness=.3).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    return m.m
def _leaf(name, pts, width, mat, cup=.22, core=(0, .72, -.15), thick=.035):
    """A curled leaf along the cubic `pts` (stem to tip), its edges folding in towards `core`."""
    p0, p1, p2, p3 = (Vector(p) for p in pts)
    def at(t): return p0*(1-t)**3+p1*3*(1-t)**2*t+p2*3*(1-t)*t*t+p3*t**3
    def P(t, u):
        c = at(t); d = (at(min(1, t+.01))-at(max(0, t-.01))).normalized(); n = (c-Vector(core)); n = (n-d*n.dot(d)).normalized(); s = d.cross(n)
        w = width*math.sin(math.pi*min(1, .08+.92*t))**.7*(1-.25*t)*(1+(.16*((t*9) % 1)-.05)*(abs(u) > .99))
        q = c+s*u*w-n*cup*u*u*w
        return (q.x, q.y, max(.02, q.z*.73))
    sheet_mesh(name, P, 40, 16, mat, thick)
    tube(name+'rib', [(q.x, q.y, q.z*.73) for q in (at(i/20)+(at(i/20)-Vector(core)).normalized()*.012 for i in range(20))], [.020-.015*i/19 for i in range(20)], _plain('rib', 'b8e86a'))
    return P
def _plain(name, col, rough=.4, glow=0, coat=.4):
    q = bpy.data.materials.get('h '+name)
    if q: return q
    q = Mat('h '+name); q.b.inputs['Base Color'].default_value = srgb(col); q.b.inputs['Roughness'].default_value = rough; q.b.inputs['Coat Weight'].default_value = coat
    if glow: q.b.inputs['Emission Color'].default_value = srgb(col); q.b.inputs['Emission Strength'].default_value = glow
    return q.m
def tent():
    g = _leaf_mat('h leaf', '1e7a22', '4cae2a', 'b4e040'); g2 = _leaf_mat('h leaf2', '2c8a1c', '6cc22e', 'd8e84a'); back = _leaf_mat('h back', '0c3a12', '1c5c1a', '3c8424', .05)
    wall = _plain('wall', '123a12', .8, .12, 0)   # the closed inside of the tent
    def W(t, u):
        a = math.pi*t; r = (u+1)/2
        return (.96*r*math.cos(a), .42+.10*(1-r*r), -.14+1.02*r*math.sin(a))
    sheet_mesh('wall', W, 40, 12, wall)
    _leaf('back', [(0, .74, .04), (-.05, .92, .62), (.02, .72, 1.10), (.08, .24, .84)], .74, back, .30)
    left = _leaf('left', [(-1.00, -.04, .05), (-1.18, .32, .84), (-.44, .44, 1.14), (.50, .26, .92)], .50, g, .24)
    right = _leaf('right', [(1.00, -.02, .05), (1.18, .34, .80), (.40, .34, 1.22), (-.46, .10, 1.06)], .47, g2, .24)
    for x, tip in ((-1, (.50, .26, .92)), (1, (-.46, .10, 1.06))):   # each leaf's tip curls into a tendril
        tube(f'curl{x}', [(tip[0]+x*-.07*math.sin(a)*(1-a/9), tip[1], tip[2]*.73+.07*(1-math.cos(a))*(1-a/11)) for a in [i*.5 for i in range(11)]], [.022-.0017*i for i in range(11)], _plain('curl', '8cd034'))
    light('glow', (0, .20, .55), .35, 5, 'ffc25a')
    import random; R = random.Random(7); k = Skin()
    k.ball((0, -.18, 0), (.90, .66, .055), 'body')
    for i in range(330):   # the moss floor
        a, r = R.uniform(0, 2*math.pi), math.sqrt(R.random()); x, y = 1.02*r*math.cos(a), -.02+.66*r*math.copysign(abs(math.sin(a))**.6, math.sin(a))*(1.32 if math.sin(a) < 0 else .76); q = R.uniform(.06, .115)
        k.ball((x, y, R.uniform(-.012, .012)), (q, q*.92, q*.42), 'body')
    o = k.mesh('moss', .016, 3); m = Mat('h moss'); c = m.mix(m.ramp(m.tex('TexNoise', 5), .38, .64), '2e7a1a', '86c434'); c = m.mix(m.ramp(m.tex('TexVoronoi', 24), .1, .5, .55, 0), c, 'c6e860'); c = m.mix(m.ramp(m.rim(), .6, .97, 0, .85), c, '163c08')
    m.l(c, m.b.inputs['Base Color']); b = m.n('Bump'); b.inputs['Strength'].default_value = .5; b.inputs['Distance'].default_value = .035; m.l(m.tex('TexVoronoi', 22), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal']); m.b.inputs['Roughness'].default_value = .7; obj(o, m.m)
    bed = _leaf_mat('h bed', '7a4a10', 'bc8028', 'e4b450', .02)   # a golden fallen leaf to sleep on: the green sleeper stands out on it
    def B(t, u):
        w = .33*math.sin(math.pi*min(1, .07+.90*t))**.65
        return (-.52+1.04*t, -.27+u*w, .085+.075*u*u+.05*(2*t-1)**4)
    sheet_mesh('bed', B, 40, 16, bed, .03); tube('bedrib', [(-.60+1.10*i/16, -.27, .108+.05*(2*i/16-1)**4) for i in range(17)], .014, _plain('bedrib', 'ffe08a'))
    dew = Mat('h dew'); dew.b.inputs['Transmission Weight'].default_value = 1; dew.b.inputs['Roughness'].default_value = .02; dew.b.inputs['IOR'].default_value = 1.33; dew.b.inputs['Base Color'].default_value = srgb('e6fbff'); dew.b.inputs['Emission Color'].default_value = srgb('9adcff'); dew.b.inputs['Emission Strength'].default_value = .12
    for i, (P, t, u, r) in enumerate(((left, .30, .35, .095), (right, .36, -.45, .06), (right, .24, .25, .038))):
        c = Vector(P(t, u)); p = c+(Vector((0, -4.4, 4.6))-c).normalized()*(r*.9+.03)
        ball(f'dew{i}', p, (r, r, r*.92), dew.m); ball(f'spark{i}', p+Vector((-r*.4, -r*.75, r*.55)), r*.24, _plain('spark', 'ffffff', .3, 1.6), seg=12)
    fx, fy = -.90, -.68   # a daisy
    tube('dstem', [(fx+.04, fy+.06, 0), (fx+.01, fy+.02, .14), (fx, fy, .26)], .022, _plain('stem', '4c9a22'))
    for i in range(13):
        a = 2*math.pi*i/13; o = ball(f'petal{i}', (fx+.13*math.cos(a), fy+.13*math.sin(a), .27+.015*math.cos(2*a)), (.105, .040, .020), _plain('petal', 'fffdf2', .35, .12), seg=20); o.rotation_euler.z = a
    ball('dheart', (fx, fy, .29), (.078, .078, .052), _plain('heart', 'ffb41e', .45, .1))
    mx, my = .92, -.64   # a mushroom
    tube('mstem', [(mx, my, 0), (mx-.01, my, .12), (mx-.015, my, .24)], [.085, .06, .055], _plain('mstem', 'fff0cc'))
    cap = ball('cap', (mx-.02, my, .27), (.20, .20, .15), _plain('cap', 'e83a22', .25, .04, .8)); me = cap.data
    for v in me.vertices:
        if v.co.z < -.05: v.co.z = -.05+(v.co.z+.05)*.12
    for i, (a, e, r) in enumerate(((3.6, .75, .040), (5.0, .55, .034), (4.4, 1.25, .030), (1.8, .9, .030), (.2, .8, .026), (5.9, 1.05, .022))):
        ball(f'spot{i}', (mx-.02+.195*math.cos(a)*math.cos(e), my+.195*math.sin(a)*math.cos(e), .27+.146*math.sin(e)), (r, r, r*.55), _plain('spot', 'fff6dc'), seg=16)
    for i, (x, y, h) in enumerate(((-.66, -.82, .30), (-1.10, -.34, .26), (.64, -.80, .24), (1.12, -.32, .30), (.34, -.90, .18), (-.28, -.90, .15))):
        for j, d in enumerate((-.09, 0, .08)):
            tube(f'grass{i}{j}', [(x+d*.3, y, 0), (x+d*.7, y, h*.6*(1-abs(d))), (x+d*1.5, y-.02, h*(1-2*abs(d)))], [.030, .020, .004], _plain('grass', '5cb026'))
def quilt():
    """A folded leaf over the sleeper's back half, from the same camera (its own cell, painted over the sleeper)."""
    top = _leaf_mat('h quilt', '0a6a50', '17906a', '46c488', .10); fold = _leaf_mat('h fold', 'a8d850', 'd4f27a', 'f4ffb0', .1)
    half = lambda t: .37*math.sin(math.pi*min(1, .03+.72*t))**.75
    def Q(t, u):
        w = half(t); y = -.33+u*w
        return (-.55+.57*t, y+.02*math.sin(9*t)*u, .09+.19*math.sqrt(max(0, 1-.82*u*u))*min(1, .35+t*1.4)+.008*math.sin(13*t+5*u))
    sheet_mesh('quilt', Q, 40, 18, top, .035)
    def F(t, u):   # the turned-back edge along the sleeper's shoulders
        x, y, z = Q(.80+.20*t, u); return (x+.012*math.sin(8*u), y*1.0, z+.03+.012*math.sin(math.pi*t))
    sheet_mesh('fold', F, 8, 24, fold, .045)
    lift = lambda p, d=.028: (p[0], p[1], p[2]+d)
    tube('qrib', [lift(Q(.02+.76*i/16, 0)) for i in range(17)], [.022-.010*i/16 for i in range(17)], _plain('qrib', '9ae08c'))
    for i, t0 in enumerate((.14, .34, .54)):
        for x in (-1, 1): tube(f'qv{i}{x}', [lift(Q(t0+.16*s, x*.78*s), .022) for s in (0, .25, .5, .75, 1)], .010, _plain('qv', '74d090'))
    for i in range(9):   # stitches along the fold
        u = -.8+.2*i; tube(f'st{i}', [lift(F(.45, u-.045), .032), lift(F(.45, u+.045), .032)], .011, _plain('stitch', 'fff6cc', .5, .25))
    tube('qstem', [Q(0, 0), (-.60, -.34, .10), (-.64, -.38, .12)], [.026, .02, .014], _plain('qstem', '8a9a2a'))
def home(name, make):
    studio(560, 64); make(); S.render.resolution_y = 448; c = S.camera; c.location = (0, -4.4, 4.6); c.rotation_euler = (Vector((0, 0, .1))-c.location).to_track_quat('-Z', 'Y').to_euler(); c.data.ortho_scale = 2.62; shoot(name)
