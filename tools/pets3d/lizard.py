# The lizard: a leopard gecko seen from above, and its home, the warm rock. A pose is a few numbers, so any in-between frame can be made.
# One art unit of the app (head up, the pivot at (100, 100)) is a hundredth of the model: art = (100 + 100 x, 100 - 100 (y + DY)).
# The numbers below are read by src/pet/draw/lizard_checks.rs: the app's stride, eyes and jaw must agree with them.
LA = 24        # half the sweep of a planted foot, in art units: one stride is 4 x LA of ground
EYE_X = .29
EYE_Y = .56
JAW_Y = .837   # the middle of the open mouth
DY = .037      # the whole animal, moved along its axis so its mass sits on the pivot

# the head and body along the axis: (y, half width, half height, centre height); the tail carries on from the last row
BODY = [(.93, .235, .11, .22), (.85, .345, .14, .23), (.74, .43, .17, .25), (.60, .455, .19, .26), (.48, .41, .19, .26), (.37, .27, .17, .24),
        (.24, .265, .19, .23), (.08, .31, .21, .23), (-.10, .33, .22, .23), (-.27, .285, .20, .22), (-.40, .215, .17, .20)]
TAIL = [(0, -.40), (-.07, -.62), (-.05, -.86), (.11, -1.02), (.33, -1.03), (.47, -.89)]        # a soft curl
TAIL_R = [.175, .20, .19, .14, .09, .05]
CURL = [(0, -.40), (.01, -.66), (.16, -.87), (.41, -.91), (.60, -.77), (.63, -.55)]             # asleep: round to the side
IDLE = dict(ph=None, f=(0, 0), sway=(0, 0), bite=0, noarm=0, sleep=0)

def walk(j):
    """Look j of 8: a planted foot (first half of its cycle) sweeps back evenly from +LA to -LA, then returns lifted; the diagonals pair up."""
    ph = (j+.5)/8; a = 2*math.pi*ph-math.pi/4
    return dict(IDLE, ph=ph, sway=(math.cos(a), math.sin(a)))

def leg(u):
    u %= 1
    if u < .5: return (LA/100)*(1-4*u), 0.0
    return -(LA/100)+4*(LA/100)*(u-.5), math.sin(2*math.pi*(u-.5))

def _win(y, c, r): return math.cos(math.pi/2*(y-c)/r)**2 if abs(y-c) < r else 0.0
def sway(P, y):
    """The sideways bend of the spine: hips and shoulders swing to opposite sides, the tail beats a quarter cycle later; the head stays."""
    B, T = P['sway']; t = min(1.0, max(0.0, (-y-.3)/.8))
    return B*(.065*_win(y, -.36, .36)-.030*_win(y, .12, .34))+T*(.088*t**1.2-.080*_win(y, -.36, .36))

def _smooth(p, r, n):
    """Catmull-Rom through the points, n steps a span."""
    q = [p[0]]+list(p)+[p[-1]]; R = [r[0]]+list(r)+[r[-1]]; out, rad = [], []
    for i in range(1, len(q)-2):
        for t in (j/n for j in range(n)):
            f = lambda A: .5*(2*A[1]+(A[2]-A[0])*t+(2*A[0]-5*A[1]+4*A[2]-A[3])*t*t+(3*A[1]-A[0]-3*A[2]+A[3])*t**3)
            out.append(tuple(f([q[i+d][c] for d in (-1, 0, 1, 2)]) for c in range(len(p[0])))); rad.append(f([R[i+d] for d in (-1, 0, 1, 2)]))
    return out+[p[-1]], rad+[r[-1]]

def _toes(k, w, ang, sx, back):
    """Four thick toes with round pink pads, fanned away from the other foot on that side."""
    y = -1 if back else 1; c = math.radians(ang); P = lambda p: (p[0]*sx, p[1], p[2])
    k.ball(P((w[0]+math.sin(c)*.04, w[1]+y*math.cos(c)*.04, w[2])), (.105, .105, .066), 'limb')
    for i in range(4):
        a = math.radians(ang+(i-1.5)*44); l = .205*(1-.07*abs(i-1.5)); e = (w[0]+math.sin(a)*l, w[1]+y*math.cos(a)*l, .05)
        k.limb([P(w), P(e)], [.05, .03], 'limb', .8); k.ball(P(e), (.062, .062, .04), 'pad')

def lizard_mats():
    m = Mat('gecko skin'); rim = m.rim(); geo = m.n('NewGeometry'); up = m.n('SeparateXYZ'); m.l(geo.outputs['Normal'], up.inputs[0])
    col = m.mix(m.attr('side'), 'ffbe2e', 'f58a0c'); col = m.mix(m.math('MULTIPLY', m.ramp(m.tex('TexNoise', 3.4), .42, .68), .45), col, 'ffa416')
    col = m.mix(m.attr('cream'), col, 'ffe8b8'); col = m.mix(m.ramp(up.outputs['Z'], .42, .02), col, 'ffe3ac')
    col = m.mix(m.ramp(m.attr('halo'), .1, .9), col, 'e06a06'); col = m.mix(m.ramp(m.attr('spot'), .35, .65), col, '4a1e06')
    col = m.mix(m.ramp(m.attr('pad'), .2, .6), col, 'ffb0a0'); col = m.mix(m.ramp(m.attr('pad'), .72, .97), col, 'ffd6cc')
    col = m.mix(m.ramp(rim, .64, .96, 0, .9), col, '6e2c02'); m.l(col, m.b.inputs['Base Color'])   # the painted dark edge
    b = m.n('Bump'); b.inputs['Strength'].default_value = .10; b.inputs['Distance'].default_value = .02; m.l(m.tex('TexVoronoi', 30), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    for k, v in dict(Roughness=.46, Coat_Weight=.55, Coat_Roughness=.18, Subsurface_Weight=.14, Subsurface_Scale=.05).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    e = Mat('gecko eye'); g = e.mix(e.ramp(e.tex('TexNoise', 8), .35, .7), 'ffe39a', 'f2bc48'); g = e.mix(e.ramp(e.rim(), .40, .92), g, '6a3404'); e.l(g, e.b.inputs['Base Color'])
    for k, v in dict(Roughness=.14, Coat_Weight=1, Coat_Roughness=.03).items(): e.b.inputs[k.replace('_', ' ')].default_value = v
    p = Mat('gecko pupil'); p.b.inputs['Base Color'].default_value = srgb('160a04'); p.b.inputs['Roughness'].default_value = .06; p.b.inputs['Coat Weight'].default_value = 1
    w = Mat('gecko glint'); w.b.inputs['Emission Color'].default_value = (1, 1, 1, 1); w.b.inputs['Emission Strength'].default_value = 1.3
    return m.m, e.m, p.m, w.m

def _paint(o, spots, tail):
    """Spots, their orange halo, the cream lips and the darker flanks: placed on the skeleton, so they ride along with the body."""
    me = o.data; v = np.empty(len(me.vertices)*3); me.vertices.foreach_get('co', v); v = v.reshape(-1, 3); x, y = v[:, 0], v[:, 1]
    spot = np.zeros(len(v)); halo = np.zeros(len(v))
    for sx, sy, r in spots:
        d = np.hypot(x-sx, y-sy)*(1+.13*np.sin(2*np.arctan2(y-sy, x-sx)+37*sx+23*sy)+.06*np.sin(5*np.arctan2(y-sy, x-sx)+11*sx)); spot = np.maximum(spot, np.clip((r-d)/.022+.5, 0, 1)); halo = np.maximum(halo, np.clip((r*1.38-d)/.03+.5, 0, 1))
    # the tail's rings: how far along it each vertex is
    T = np.array(tail); seg = np.hypot(*np.diff(T, axis=0).T); at = np.concatenate([[0], np.cumsum(seg)])
    near = np.argmin((x[:, None]-T[:, 0])**2+(y[:, None]-T[:, 1])**2, axis=1); u = at[near]
    on_tail = np.clip((-.47-y)/.06, 0, 1)*(np.hypot(x-T[near, 0], y-T[near, 1]) < .26)
    u = u+.018*np.sin(23*x+17*y)   # the rings' edges are soft waves, not cuts
    ring = lambda c, h: np.clip((h-np.abs(u-c))/.022+.5, 0, 1)*on_tail
    band = np.maximum.reduce([ring(c, .036) for c in (.36, .60, .84, 1.06)])
    pale = np.maximum.reduce([ring(c, .050) for c in (.24, .48, .72, .95)])
    spot = np.maximum(spot, band); halo = np.maximum(halo, band)
    for c, off, r in ((.24, .06, .03), (.48, -.05, .034), (.72, .03, .03), (.95, -.02, .022)):   # a leopard spot on each pale ring
        i = int(np.argmin(np.abs(at-c))); d = np.hypot(x-T[i, 0]-off, y-T[i, 1]); spot = np.maximum(spot, np.clip((r-d)/.022+.5, 0, 1)*on_tail)
    W = np.interp(y, [r[0] for r in BODY][::-1], [r[1] for r in BODY][::-1]); side = np.clip((np.abs(x)/W-.35)/.55, 0, 1)*(np.abs(x) < .5)*(y > -.47)
    cream = np.clip((np.hypot(x/.455, (y-.62)/.39)-.84)/.09, 0, 1)*np.clip((y-.70)/.07, 0, 1)
    for n, a in (('spot', spot), ('halo', halo), ('side', np.maximum(side, on_tail*.25)), ('cream', np.maximum(cream, pale*.6))):
        (me.attributes.get(n) or me.attributes.new(n, 'FLOAT', 'POINT')).data.foreach_set('value', a.astype('f4'))
    me.update()

def lizard(P, name='lizard', pupils=True, lids=0):
    sk, ey, pu, gl = lizard_mats(); k = Skin(); slp = P['sleep']
    for y, w, h, z in zip(*[np.interp(np.linspace(0, 1, 30), np.linspace(0, 1, len(BODY)), [r[i] for r in BODY]) for i in range(4)]):
        k.ball((sway(P, y)+(.035*_win(y, -.2, .5) if slp else 0), y, z), (w, .085, h), 'body')
    tail = [(x+(0 if slp else sway(P, y)), y) for x, y in (CURL if slp else TAIL)]
    pts, rad = _smooth(tail, TAIL_R, 8)
    for i, ((x, y), r) in enumerate(zip(pts, rad)):
        k.ball((x, y, .18-.1*i/40), r, 'body')   # the points lie closer than a radius: one ball each is a smooth tail
    spots = []   # (x, y, radius): head, back, then the legs below
    for x, y, r in [(.0, .72, .042), (-.10, .65, .032), (.11, .66, .034), (.0, .50, .05), (-.13, .41, .032), (.14, .43, .03), (-.075, .80, .022), (.075, .80, .022),
                    (-.12, .22, .055), (.12, .14, .06), (-.02, .03, .045), (-.17, -.02, .05), (.20, -.07, .042), (.03, -.15, .065), (-.14, -.23, .055), (.15, -.29, .05), (-.02, -.37, .042)]:
        spots.append((x+sway(P, y), y, r))
    ph = P['ph']
    for name_, sx, front in (('fl', -1, True), ('fr', 1, True), ('rl', -1, False), ('rr', 1, False)):
        if ph is None: f, lift = P['f'][0 if front else 1]/100, 0.0
        else: f, lift = leg(ph if name_ in ('fl', 'rr') else ph+.5)
        base = .15 if front else -.32; y0 = .30 if front else -.50
        sw = sway(P, base)*sx   # the root rides the spine; the foot keeps its place on the ground
        root = (.20+sw, base, .20); foot = ((.68 if front else .76)-.06*lift, y0+f, .06+.10*lift); ang = 34 if front else 40
        if slp: foot = (.56, .33, .05) if front else (.60, -.28, .05); ang = 20 if front else 50
        mid = ((root[0]+foot[0])/2+.02, (root[1]+foot[1])/2+(-.08 if front else .08), .19+.08*lift)   # elbow back, knee forward
        M = lambda p: (p[0]*sx, p[1], p[2])
        if front and sx == 1 and P['noarm']:
            k.ball(M((.24, base, .20)), (.11, .11, .11), 'limb'); continue   # the app draws this arm live
        cp, cr = _smooth([root, mid, foot], [.175 if not front else .155, .118, .085], 4)
        k.limb([M(p) for p in cp], cr, 'limb', .55); _toes(k, foot, ang, sx, not front)
        for t, off, r in ((3, .035, .042), (6, -.02, .034), (1, -.06, .03)):
            spots.append((cp[t][0]*sx+off*sx*.4, cp[t][1]+off, r))
    o = k.mesh(name, .0125, 14); k.paint(o, ['body', 'limb', 'pad']); _paint(o, spots, pts); obj(o, sk)
    for x in (-1, 1):
        c = Vector((EYE_X*x, EYE_Y, .385)); ball(f'eye{x}', c, .165, ey)
        if lids or slp:   # the lid is the gecko's own skin, closed with one dark curve
            ball(f'lid{x}', c+Vector((0, 0, .004)), .171, sk); q = bpy.data.curves.new(f'lash{x}', 'CURVE'); q.dimensions = '3D'; q.bevel_depth = .016; z = q.splines.new('POLY'); z.points.add(14)
            for i in range(15): u = -1+i/7; px, py = .125*u, -.03-.05*(1-u*u); z.points[i].co = (c.x+px, c.y+py, c.z+.004+math.sqrt(max(0, .171**2-px*px-py*py)), 1)
            j = bpy.data.objects.new(f'lash{x}', q); S.collection.objects.link(j); q.materials.append(pu); continue
        if pupils:
            d = Vector((0, .12, 1)).normalized(); ball(f'pupil{x}', c+d*.075, (.114, .114, .100), pu); ball(f'glint{x}', c+d*.176+Vector((-.040, .042, -.004)), .032, gl); ball(f'glintb{x}', c+d*.176+Vector((.040, -.040, -.004)), .014, gl)
    bpy.context.view_layer.update()
    def top(x, y):   # the skin's own height there
        _, hit, *_ = o.ray_cast(Vector((x, y, 3)), Vector((0, 0, -1))); return hit.z
    if P['bite']:   # open wide
        def m(n, c):
            q = Mat(n); q.b.inputs['Base Color'].default_value = srgb(c); q.b.inputs['Roughness'].default_value = .4; return q.m
        z = top(0, JAW_Y)
        ball('gape', (0, JAW_Y+.02, z-.02), (.215, .10, .07), m('gape', 'b8305a')); ball('gape in', (0, JAW_Y+.02, z+.035), (.17, .068, .025), m('gape in', '7a1434'))
        ball('tongue', (0, JAW_Y+.005, z+.05), (.085, .058, .022), m('tongue', 'e8647e'))
    else:
        for x in (-1, 1): ball(f'nose{x}', (.075*x, .91, top(.075*x, .91)), (.016, .022, .009), pu, seg=16)
    for o in S.objects:
        if o.type in ('MESH', 'CURVE') and not o.parent: o.location.y += DY-.035*slp; o.location.x -= .0075+.022*slp+.0155*(.93*P['sway'][1]-.37*P['sway'][0])   # (the curled or swinging tail: back onto the pivot)

# ---- the app's sheet: one row per pose, in the order of `row_of` in src/pet/draw.rs
_w = [walk(j) for j in range(8)]
BITE = dict(IDLE, f=(15, -13), bite=1)
SHEET = [('idle', IDLE), ('walkA', _w[0]), ('walkB', _w[2]), ('walkC', _w[4]), ('walkD', _w[6]), ('bite', BITE), ('hold', dict(IDLE, noarm=1)),
         ('walkAB', _w[1]), ('walkBC', _w[3]), ('walkCD', _w[5]), ('walkDA', _w[7]), ('sleep', dict(IDLE, sleep=1))]
PET, WIDE_CELL = 'lizard', 2.8
def draw(n, P): lizard(P, pupils=False)

# ---- the home: a sun-warmed flat boulder with a smooth hollow to lie in, moss, two dry leaves, a warm glow
def _stone(name, top_col, side_col, glow=0.0):
    m = Mat(name); geo = m.n('NewGeometry'); up = m.n('SeparateXYZ'); m.l(geo.outputs['Normal'], up.inputs[0])
    c = m.mix(m.ramp(up.outputs['Z'], .1, .8), side_col, top_col); c = m.mix(m.math('MULTIPLY', m.ramp(m.tex('TexNoise', 2.2), .4, .68), .5), c, 'a8663a')
    c = m.mix(m.math('MULTIPLY', m.ramp(m.tex('TexVoronoi', 9), .10, .24, 1, 0), .45), c, '6e4428')
    zz = m.n('SeparateXYZ'); m.l(m.n('TexCoord').outputs['Object'], zz.inputs[0])
    band = m.math('SINE', m.math('ADD', m.math('MULTIPLY', zz.outputs['Z'], 58), m.math('MULTIPLY', m.tex('TexNoise', 1.7), 9)), 0)
    c = m.mix(m.math('MULTIPLY', m.ramp(band, .55, .95), m.ramp(up.outputs['Z'], .85, .4, 0, .75)), c, '4e2c18')
    crack = m.ramp(m.tex('TexVoronoi', 1.6, feature='DISTANCE_TO_EDGE'), .006, .024, 1, 0)
    c = m.mix(m.math('MULTIPLY', crack, m.ramp(up.outputs['Z'], .9, .5, 0, .7)), c, '4a2814')
    pos = m.n('SeparateXYZ'); m.l(m.n('TexCoord').outputs['Object'], pos.inputs[0])
    d = m.math('ADD', m.math('POWER', m.math('DIVIDE', pos.outputs['X'], .66), 2), m.math('POWER', m.math('DIVIDE', m.math('ADD', pos.outputs['Y'], .14), .50), 2))
    warm = m.ramp(d, .25, 1.0, 1, 0); c = m.mix(m.math('MULTIPLY', m.math('MULTIPLY', m.ramp(d, .65, .95), m.ramp(d, 1.05, 1.5, 1, 0)), .6), c, '7a4420'); c = m.mix(m.math('MULTIPLY', warm, .58), c, 'e8902e'); c = m.mix(m.math('MULTIPLY', m.ramp(m.tex('TexVoronoi', 7), .12, .28, 1, 0), m.math('MULTIPLY', warm, .5)), c, '8a5026'); c = m.mix(m.ramp(m.rim(), .6, .96, 0, .85), c, '43210f'); m.l(c, m.b.inputs['Base Color'])
    b = m.n('Bump'); b.inputs['Strength'].default_value = .25; b.inputs['Distance'].default_value = .03; m.l(m.tex('TexNoise', 9), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    m.b.inputs['Roughness'].default_value = .55; m.b.inputs['Coat Weight'].default_value = .25; m.b.inputs['Coat Roughness'].default_value = .3
    m.b.inputs['Emission Color'].default_value = srgb('ff8a1e'); m.l(m.math('MULTIPLY', warm, glow), m.b.inputs['Emission Strength'])
    return m.m

def _sculpt(name, src, mat, smooth):
    p = os.path.join(ROOT, 'out', name); open(p+'.sculta', 'w').write(src)
    r = subprocess.run([SCULTA, 'eval', '--no-strict', '--out', p+'.obj', p+'.sculta'], capture_output=True, text=True, creationflags=0x08000000)
    if r.returncode: raise RuntimeError(r.stdout[-600:]+r.stderr[-600:])
    bpy.ops.wm.obj_import(filepath=p+'.obj', forward_axis='Y', up_axis='Z'); o = bpy.context.selected_objects[0]; o.name = name
    m = o.modifiers.new('s', 'SMOOTH'); m.factor = .5; m.iterations = smooth; o.data.shade_smooth(); return obj(o, mat)

def rock():
    ell = lambda c, r: f'sphere(1,segs=48)|scale({r[0]},{r[1]},{r[2]})|move({c[0]},{c[1]},{c[2]})'
    stones = [((0, -.08, .10), (.98, .70, .34)), ((-.55, .08, .08), (.52, .52, .30)), ((.58, .02, .08), (.50, .48, .32)), ((.22, -.45, .05), (.58, .36, .28)),
              ((-.42, -.40, .05), (.50, .36, .26)), ((-.1, .34, .10), (.66, .40, .30))]
    flat = '[(-2,-2),(2,-2),(2,2),(-2,2)]'
    src = '\n'.join(f'_s{i} = {ell(c, r)}' for i, (c, r) in enumerate(stones))
    src += f'\n_top = extrude2d({flat},.34,1)\n_low = extrude2d({flat},-1,0)\n_bowl = {ell((0, -.14, .44), (.66, .50, .23))}\n'
    src += f'rock = add([{", ".join(f"_s{i}" for i in range(len(stones)))}]) | cut(_top) | cut(_low) | cut(_bowl) | remesh(.018)\n'
    _sculpt('rock', src, _stone('sandstone', 'dcae74', '80492a', .10), 7)
    for i, (c, r) in enumerate([((-.93, -.46, .09), (.20, .15, .13)), ((.90, -.42, .07), (.13, .11, .10)), ((.72, -.66, .05), (.08, .07, .06))]):
        ball(f'pebble{i}', c, r, _stone(f'pebble{i}', 'cf9a62', '6e432a'))
    moss = Mat('moss'); c = moss.mix(moss.ramp(moss.tex('TexNoise', 11), .35, .7), '7cb52c', '3c7a1c'); c = moss.mix(moss.ramp(moss.rim(), .5, .95, 0, .8), c, '1c3a08')
    moss.l(c, moss.b.inputs['Base Color']); moss.b.inputs['Roughness'].default_value = .75
    bm = moss.n('Bump'); bm.inputs['Strength'].default_value = .8; bm.inputs['Distance'].default_value = .03; moss.l(moss.tex('TexVoronoi', 28), bm.inputs['Height']); moss.l(bm.outputs[0], moss.b.inputs['Normal'])
    k = Skin()
    for cx, cy, cz, s in ((-.74, .24, .33, 1.0), (.70, -.40, .25, .9), (-.50, -.66, .17, .75)):
        for dx, dy, r in ((0, 0, .12), (.11, .02, .085), (-.10, -.04, .08), (.03, .10, .075), (-.02, -.10, .07), (.17, -.05, .055), (-.16, .05, .05)):
            k.ball((cx+dx*s, cy+dy*s, cz-(dx*dx+dy*dy)*1.1), (r*s, r*s, r*s*.66), 'm')
    obj(k.mesh('mossy', .014, 2), moss.m)
    for n, (x, y, z, turn, size, col, edge) in enumerate(((.68, .26, .37, -68, .32, 'f08a1c', '9a3406'), (.30, -.72, .24, 62, .30, 'd8541c', '7a1e04'))):
        leaf = Mat(f'leaf{n}'); g = leaf.n('SeparateXYZ'); leaf.l(leaf.n('TexCoord').outputs['Object'], g.inputs[0])
        q = leaf.mix(leaf.ramp(leaf.tex('TexNoise', 3), .35, .7), col, 'f7b23a'); q = leaf.mix(leaf.ramp(leaf.math('ABSOLUTE', g.outputs['X'], 0), .012, .04, 1, 0), q, edge)
        vein = leaf.math('ABSOLUTE', leaf.math('SINE', leaf.math('MULTIPLY', leaf.math('SUBTRACT', g.outputs['Y'], leaf.math('MULTIPLY', leaf.math('ABSOLUTE', g.outputs['X'], 0), .8)), 16), 0), 0)
        q = leaf.mix(leaf.math('MULTIPLY', leaf.ramp(vein, .0, .22, 1, 0), .5), q, edge); q = leaf.mix(leaf.ramp(leaf.rim(), .5, .95, 0, .8), q, edge)
        leaf.l(q, leaf.b.inputs['Base Color']); leaf.b.inputs['Roughness'].default_value = .5
        steps = [i/10 for i in range(11)]; half = [.52*math.sin(math.pi*min(1, t*.93+.02))**.85*(1-.25*t) for t in steps]
        V = [(s*w, 2*t-1, .22*(s*w)**2+.10*(2*t-1)**2) for t, w in zip(steps, half) for s in (-1, -.5, 0, .5, 1)]
        F = [(r*5+i, r*5+i+1, r*5+i+6, r*5+i+5) for r in range(10) for i in range(4)]
        me = bpy.data.meshes.new(f'leaf{n}'); me.from_pydata(V, [], F); me.update(); me.shade_smooth(); o = bpy.data.objects.new(f'leaf{n}', me); S.collection.objects.link(o)
        o.location = (x, y, z); o.scale = (size,)*3; o.rotation_euler = (math.radians(4), math.radians(-4), math.radians(turn)); obj(o, leaf.m)
        th = o.modifiers.new('t', 'SOLIDIFY'); th.thickness = .05
    # the glow: a soft warm pool under the rock, gone well before the picture's edge
    h = Mat('halo'); g = h.n('SeparateXYZ'); h.l(h.n('TexCoord').outputs['Object'], g.inputs[0])
    d = h.math('SQRT', h.math('ADD', h.math('POWER', g.outputs['X'], 2), h.math('POWER', g.outputs['Y'], 2)), 0)
    e = h.n('Emission'); e.inputs['Color'].default_value = srgb('ffb04a'); t = h.n('BsdfTransparent'); mx = h.n('MixShader')
    out = next(n for n in h.t.nodes if n.type == 'OUTPUT_MATERIAL'); h.l(h.ramp(d, .55, 1.0, .42, 0), mx.inputs[0]); h.l(t.outputs[0], mx.inputs[1]); h.l(e.outputs[0], mx.inputs[2]); h.l(mx.outputs[0], out.inputs['Surface'])
    bpy.ops.mesh.primitive_circle_add(vertices=64, radius=1, fill_type='NGON'); o = bpy.context.object; o.name = 'glow'; o.scale = (1.24, .98, 1); o.location = (0, -.08, .004); obj(o, h.m)
    light('warm', (0, -.14, .75), .5, 6, 'ffa340')
    for o in S.objects:   # the hollow goes where the app lays its sleeper, low in the cell
        if o.type == 'MESH' or o.name == 'warm': o.location.y -= .26
