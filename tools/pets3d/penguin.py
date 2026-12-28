# The penguin and its igloo. It stands: Z is up, it faces -Y, the camera looks from the front, 15 degrees from above.
# One art unit of the app is .01 of the model (WIDE_CELL 2.8). A pose is a few numbers; `draw` builds it standing and then bends it.
TURNS = (0, 68, 180)
ZT, TILT = .725, math.radians(15)   # the camera's aim height and tilt: toes on the ground land on art y 183 (FEET)

def art(c, p):
    """Where model point p lands in column c (front, side, back), in the app's art units."""
    a = math.radians(TURNS[c]); x = p[0]*math.cos(a)-p[1]*math.sin(a); y = p[0]*math.sin(a)+p[1]*math.cos(a)
    return (round(100+100*x, 1), round(100-100*((p[2]-ZT)*math.cos(TILT)+y*math.sin(TILT)), 1))

def sm(a, b, x):
    t = np.clip((x-a)/(b-a), 0, 1); return t*t*(3-2*t)

def make(name, verts, faces, mat, attrs={}):
    for o in [o for o in bpy.data.objects if o.name == name]: bpy.data.objects.remove(o, do_unlink=True)
    me = bpy.data.meshes.new(name); me.from_pydata([tuple(v) for v in verts], [], faces); me.update(); o = bpy.data.objects.new(name, me); S.collection.objects.link(o)
    for k, v in attrs.items(): me.attributes.new(k, 'FLOAT', 'POINT').data.foreach_set('value', np.asarray(v, 'f4'))
    me.shade_smooth(); return obj(o, mat)

def grid(rows, n, closed):
    f = [(i*n+j, i*n+(j+1) % n, (i+1) % rows*n+(j+1) % n, (i+1) % rows*n+j) for i in range(rows if closed else rows-1) for j in range(n)]
    return f if closed else f+[tuple(range(n))[::-1], tuple(range((rows-1)*n, rows*n))]

def tube(name, path, ra, rb, mat, closed=False, ribs=0, depth=.16, n=16, side=(0, 0, 1)):
    """An elliptical section swept along a path; `ribs` swellings along it read as knitted ribs."""
    P = np.array(path, float); N = len(P); V = []; rib = []
    for i in range(N):
        t = P[(i+1) % N]-P[i-1] if closed else P[min(i+1, N-1)]-P[max(i-1, 0)]; t /= np.linalg.norm(t)
        u = np.cross(t, side); u /= np.linalg.norm(u); w = np.cross(u, t)
        r = .5+.5*math.cos(2*math.pi*ribs*i/N) if ribs else 1; k = 1-depth*(1-r**.5) if ribs else 1
        a_, b_ = (ra(i/(N-1)) if callable(ra) else ra), (rb(i/(N-1)) if callable(rb) else rb)
        for j in range(n):
            q = 2*math.pi*j/n; V.append(P[i]+u*a_*k*math.cos(q)+w*b_*k*math.sin(q)); rib.append(r)
    return make(name, V, grid(N, n, closed), mat, {'rib': rib})

def plush(name, col, edge, rough=.6, groove=None, glow=0, sheen=.5):
    m = Mat(name); c = m.mix(0, col, col)
    if groove: c = m.mix(m.attr('rib'), groove, col)
    c = m.mix(m.ramp(m.rim(), .55, .97, 0, .95), c, edge); m.l(c, m.b.inputs['Base Color'])
    if glow: m.l(c, m.b.inputs['Emission Color']); m.b.inputs['Emission Strength'].default_value = glow
    for k, v in dict(Roughness=rough, Sheen_Weight=sheen, Sheen_Roughness=.4).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    return m.m

def mats():
    m = Mat('pg skin'); g = m.n('SeparateXYZ'); m.l(m.n('NewGeometry').outputs['Normal'], g.inputs[0])
    back = m.mix(m.ramp(g.outputs['Z'], -.4, .8), '36456a', '6b83b4'); back = m.mix(m.ramp(m.rim(), .6, .97, 0, .95), back, '161d33')
    face = m.mix(m.ramp(g.outputs['Z'], -.7, .3), 'f1e6da', 'fffaf0'); face = m.mix(m.ramp(m.rim(), .6, .97, 0, .8), face, '6d6a7c')
    face = m.mix(m.math('MULTIPLY', m.attr('blush'), .75), face, 'ff8f86')
    c = m.mix(m.attr('white'), back, face); m.l(c, m.b.inputs['Base Color'])
    b = m.n('Bump'); b.inputs['Strength'].default_value = .12; b.inputs['Distance'].default_value = .02; m.l(m.tex('TexNoise', 28), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    for k, v in dict(Roughness=.62, Sheen_Weight=.55, Sheen_Roughness=.4, Subsurface_Weight=.08, Subsurface_Scale=.04).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    f = Mat('pg flipper'); c = f.mix(0, '3a4a72', '3a4a72'); c = f.mix(f.ramp(f.rim(), .55, .97, 0, .95), c, '0d1120'); c = f.mix(f.attr('pad'), c, 'c79aa6'); f.l(c, f.b.inputs['Base Color'])
    for k, v in dict(Roughness=.45, Coat_Weight=.25, Sheen_Weight=.35).items(): f.b.inputs[k.replace('_', ' ')].default_value = v
    foot = Mat('pg foot'); c = foot.mix(0, 'ff8a12', 'ff8a12'); c = foot.mix(foot.ramp(foot.rim(), .55, .97, 0, .9), c, '8a2f02'); foot.l(c, foot.b.inputs['Base Color'])
    for k, v in dict(Roughness=.34, Coat_Weight=.5, Coat_Roughness=.2, Subsurface_Weight=.1, Subsurface_Scale=.04).items(): foot.b.inputs[k.replace('_', ' ')].default_value = v
    return dict(skin=m.m, flipper=f.m, foot=foot.m,
                beak=plush('pg beak', 'ff9410', 'a8380a', .32, glow=.12, sheen=0),
                hat=plush('pg hat', 'e02a2a', '5c070c', .75, groove='8c0d14'), scarf=plush('pg scarf', '17a9a4', '063f43', .75, groove='08605f'),
                eye=plush('pg eye', 'e2eeff', '39415e', .2, glow=.38, sheen=0), lash=plush('pg lash', '171b2c', '171b2c', .5),
                pupil=plush('pg pupil', '120c0a', '120c0a', .15, sheen=0), glint=plush('pg glint', 'ffffff', 'ffffff', .3, glow=1.3, sheen=0),
                lid=plush('pg lid', 'f6e9d8', '7a7488', .6), mouth=plush('pg mouth', '9c2440', '4a0a1c', .4), fish=plush('pg fish', '9fd0ee', '2a5578', .25))

# ---- the body: one chain of flat balls up the spine, (height, half width, half depth)
PROFILE = [(1.17, .36, .33), (1.03, .49, .44), (.86, .545, .48), (.68, .56, .50), (.51, .62, .545), (.38, .645, .56), (.28, .59, .515), (.21, .46, .41)]

def body_parts(P, M, out):
    k = Skin(); z = [p[0] for p in PROFILE][::-1]; w = [p[1] for p in PROFILE][::-1]; d = [p[2] for p in PROFILE][::-1]
    for i in range(44):
        h = z[0]+(z[-1]-z[0])*i/43; k.ball((0, 0, h), (np.interp(h, z, w), np.interp(h, z, d), .16), 'body')
    o = k.mesh('body', .016, 45); obj(o, M['skin']); v = np.empty(len(o.data.vertices)*3); o.data.vertices.foreach_get('co', v); v = v.reshape(-1, 3); x, y, h = v.T
    face = np.minimum(np.minimum(np.hypot((np.abs(x)-.215)/.25, (h-.935)/.27), np.hypot(x/.45, (h-.72)/.24)), np.hypot(x/.53, (h-.37)/.42))
    white = sm(1.07, .93, face)*sm(.14, .02, y)
    blush = sm(1.25, .5, np.hypot((np.abs(x)-.36)/.10, (h-.74)/.065))*(y < 0)
    for n, a in (('white', white), ('blush', blush)): o.data.attributes.new(n, 'FLOAT', 'POINT').data.foreach_set('value', a.astype('f4'))
    out.append(o)

def eyes(P, M, out):
    for sx in (-1, 1):
        c = Vector((.222*sx, -.335, .928))
        if P.get('shut'):   # the lid is the face's own skin, closed with one dark curve
            out.append(ball(f'lid{sx}', c, .168, M['lid'], seg=32))
            path = [(c.x+.12*u, c.y-math.sqrt(.172**2-(.12*u)**2-(.02+.05*(1-u*u))**2), c.z-.02-.05*(1-u*u)) for u in (-1+i/8 for i in range(17))]
            out.append(tube(f'lash{sx}', path, .022, .022, M['lash'], n=8))
        else:
            out.append(ball(f'eye{sx}', c, .178, M['eye'], seg=40))
            if P.get('pupils'):
                out.append(ball(f'pupil{sx}', c, .108, M['pupil'], seg=32)); out.append(ball(f'glint{sx}', c, .032, M['glint'], seg=12))
                for o in out[-2:]: o['eye'] = sx
            out.append(tube(f'ring{sx}', [c+Vector((.170*math.cos(a), -.062, .170*math.sin(a))) for a in (2*math.pi*i/64 for i in range(64))], .014, .014, M['lash'], closed=True, n=8, side=(0, 1, 0)))

def beak(P, M, out):
    open_ = P.get('mouth', 0)
    def cone(name, z0, z1, y1, wide, high):
        path = [(0, -.40+(y1+.40)*t, z0+(z1-z0)*t*t) for t in (i/12 for i in range(13))]
        out.append(tube(name, path, lambda t: wide*(1-t**2.4*.86), lambda t: high*(1-t**1.6*.8), M['beak'], n=24))
        out.append(ball(name+'tip', path[-1], (wide*.16, high*.24, high*.24), M['beak'], seg=16))
    cone('beak up', .80, .775+open_*.05, -.70, .15, .075)
    cone('beak low', .725, .715-open_*.13, -.62, .11, .045)
    if open_: out.append(ball('gape', (0, -.47, .735), (.09, .09, .06), M['mouth'], seg=24))
    if P.get('fish'):
        a, b = Vector((-.10, -.63, .73)), Vector((.20, -.86, 1.02)); d = b-a
        out.append(tube('fish', [a+d*t for t in (i/10 for i in range(11))], lambda t: .10*math.sin(math.pi*(.12+.8*t))+.012, lambda t: .055*math.sin(math.pi*(.12+.8*t))+.008, M['fish'], n=14, side=(1, 0, 0)))
        for s in (-1, 1): out.append(tube(f'fin{s}', [b-d*.08, b+Vector((0, -.02+.05*s, .06+.05*s))], .012, lambda t: .03+.04*t, M['fish'], side=(1, 0, 0), n=8))
        out.append(ball('fish eye', a+d*.22+Vector((-.085, 0, .02)), .022, M['lash'], seg=12))
        for o in out:
            if o.name.startswith('fi'): o['fish'] = 1

def hat(P, M, out):
    drop = P.get('hat', 0); z0 = 1.12-drop; y0 = .0; rx, ry = .478*(1+drop*1.3), .438*(1+drop*1.3)
    ring = lambda a, z, k=1: (rx*k*math.cos(a), y0+ry*k*math.sin(a), z-.02*math.sin(a))
    n, m = 108, 14; V = []; rib = []
    for i in range(m):   # the dome, ribbed from the brim to the crown
        t = i/(m-1); k = math.cos(t*1.45)**(1-drop*4.5); z = z0+.02+(.29+drop)*math.sin(t*1.45)
        for j in range(n):
            a = 2*math.pi*j/n; r = .5+.5*math.cos(16*a); g = 1-.075*(1-r**.5)*(1-t*.6)
            V.append(ring(a, z, k*g*(1.0-.03*t))); rib.append(r)
    out.append(make('hat', V, grid(m, n, False), M['hat'], {'rib': rib}))
    out.append(tube('brim', [ring(2*math.pi*i/200, z0, 1.0) for i in range(200)], .078, .112, M['hat'], closed=True, ribs=18, depth=.10, n=24))
    o = ball('pompom', (.0, y0+.02, z0+.34+drop), .14, M['hat'], seg=48); me = o.data
    for v in me.vertices:
        p = v.co; k = 1+.11*math.sin(9*p.x+1)*math.sin(9*p.y+2)*math.sin(9*p.z)+.05*math.sin(17*p.x)*math.sin(17*p.z+1); v.co = p*k
    me.attributes.new('rib', 'FLOAT', 'POINT').data.foreach_set('value', np.ones(len(me.vertices), 'f4')); out.append(o)

def scarf(P, M, out):
    z = .56; sw = P.get('swing', 0)
    out.append(tube('scarf', [(.575*math.cos(a), .52*math.sin(a), z+.035*math.sin(a)) for a in (2*math.pi*i/200 for i in range(200))], .088, .115, M['scarf'], closed=True, ribs=24, depth=.10, n=24))
    path = [(.23+.07*t+sw*t*t, -.59-.075*math.sin(math.pi*t*.8), z-.02-.29*t) for t in (i/36 for i in range(37))]
    out.append(tube('tail', path, lambda t: .115+.02*t, .045, M['scarf'], ribs=5, depth=.15, side=(0, 1, 0), n=24))
    e = Vector(path[-1])
    for i in (-1.5, -.5, .5, 1.5): out.append(tube(f'fringe{i}', [e+Vector((.055*i, 0, .02)), e+Vector((.064*i+sw*.15, -.005, -.085))], .024, .024, M['scarf'], n=10, side=(0, 1, 0)))

def bender(P):
    """Bends the standing figure: `a(z)` degrees of forward pitch up the spine, about `z0`. Then squashes and stretches it."""
    B = P.get('bend'); sx, sz = P.get('sq', (1, 1))
    def f(v):
        v = np.array(v, float).reshape(-1, 3)
        if B:
            low, high, z_a, z_b, z0, long = B; zs = np.linspace(-.4, 2.2, 521); a = np.radians(low+(high-low)*sm(z_a, z_b, zs))
            step = np.where(zs < z0, long, 1)*(zs[1]-zs[0]); py = np.cumsum(-np.sin(a)*step); pz = np.cumsum(np.cos(a)*step); i0 = np.searchsorted(zs, z0); py -= py[i0]; pz += z0-pz[i0]
            y, z = v[:, 1].copy(), v[:, 2].copy(); q = np.interp(z, zs, a)
            v[:, 1] = np.interp(z, zs, py)+y*np.cos(q); v[:, 2] = np.interp(z, zs, pz)+y*np.sin(q)
        v[:, 1] -= P.get('lean', 0)*sm(.1, .8, v[:, 2])
        return v*(sx, sx, sz)
    return f

def flippers(P, M, f):
    """sx is the model's side. The shoulder rides the bend; the flipper hangs `ang` degrees out from straight down."""
    for sx, ang in zip((-1, 1), P['fl']):
        sho = f((.45*sx, P.get('fly', 0), .66))[0]; a = math.radians(ang); L = .50; back = P.get('trail', 0)
        tip = sho+np.array((sx*math.sin(a)*L, -.04+back, -math.cos(a)*L)); tip[2] = max(tip[2], .09)
        mid = (sho+tip)/2+np.array((sx*math.cos(a)*.05, 0, math.sin(a)*.05))
        k = Skin()
        for p, q, ra, rb in ((sho, mid, .13, .17), (mid, tip, .17, .09)):
            for i in range(6): t = i/6; r = ra+(rb-ra)*t; k.ball(lerp(p, q, t), (r, r*.66, r), 'fl')
        k.ball(tuple(tip), (.09, .062, .09), 'fl')
        o = k.mesh('flip_l' if sx < 0 else 'flip_r', .011, 8); obj(o, M['flipper']); v = np.empty(len(o.data.vertices)*3); o.data.vertices.foreach_get('co', v); v = v.reshape(-1, 3)
        c = sho+(tip-sho)*.64; u = (tip-sho)/np.linalg.norm(tip-sho); rel = v-c; along = rel@u; across = np.linalg.norm(rel-np.outer(along, u)*1.0, axis=1)
        flat = np.hypot(rel[:, 0]-along*u[0], rel[:, 2]-along*u[2]); pad = sm(1.1, .85, np.hypot(along/.16, flat/.10))*sm(c[1]-.03, c[1]-.065, v[:, 1])
        o.data.attributes.new('pad', 'FLOAT', 'POINT').data.foreach_set('value', pad.astype('f4'))
        o['flip'] = sx

def feet(P, M):
    for sx in (-1, 1):
        k = Skin(); c = np.array((.27*sx, -.20, .085))
        k.ball(tuple(c+(0, .04, .02)), (.16, .17, .09), 'f')
        for j, L in ((-1, .23), (0, .28), (1, .23)):
            a = math.radians(j*37+sx*9); e = c+(math.sin(a)*L, -math.cos(a)*L, -.02)
            for i in range(7): t = i/6; k.ball(lerp(c, e, t), (.092-.012*t, .092-.012*t, .064-.006*t), 'f')
            k.ball(tuple(e), (.084, .084, .06), 'f')
        k.limb([(.25*sx, -.08, .11), (.22*sx, 0, .30)], [.09, .10], 'f', .5)
        o = k.mesh('foot_l' if sx < 0 else 'foot_r', .009, 5); obj(o, M['foot']); o['foot'] = sx

def penguin(P):
    M = mats(); parts = []
    for part in (body_parts, eyes, beak, hat, scarf): part(P, M, parts)
    f = bender(P); bpy.context.view_layer.update()
    for o in parts:
        mw = np.array(o.matrix_world)
        if not o.get('eye'): o.matrix_world.identity()
        v = np.empty(len(o.data.vertices)*3); o.data.vertices.foreach_get('co', v); v = v.reshape(-1, 3)@mw[:3, :3].T+mw[:3, 3]
        if o.get('eye'):
            mid = f(mw[:3, 3])[0]; o['mid'] = mid.tolist(); o.location = mid; o.scale = (.108 if o.name.startswith('pupil') else .032,)*3
            continue
        o.data.vertices.foreach_set('co', f(v).astype('f4').ravel()); o.data.update()
    flippers(P, M, f); feet(P, M)
    bpy.context.view_layer.update()
    return f

# ---- the poses. `lift` and `fl` are (model -x, model +x): the viewer's left and right from the front
IDLE = dict(fl=(36, 36))
def step(side, k):   # side -1: the viewer's left foot comes up
    return dict(fl=(36+(26 if side > 0 else -10)*k, 36+(26 if side < 0 else -10)*k), lift=(k if side < 0 else 0, k if side > 0 else 0), swing=.075*side*k)
SLEEP = dict(fl=(2, 2), sq=(.725, .62), hat=.10, shut=1, fly=-.03)
SLIDE = dict(pupils=1, bend=(86, 12, .36, .52, .45, 1.3), sq=(1.05, .74), fl=(84, 84), trail=.22, ground=1, lie=1)
SHEET = [('idle', IDLE), ('stepL', step(-1, 1)), ('stepR', step(1, 1)), ('flap', dict(fl=(98, 98))),
         ('dip', dict(bend=(0, 13, .10, .50, .06, 1), lean=.17, pupils=1, fl=(62, 62))), ('toss', dict(bend=(0, -20, .3, .7, .4, 1), pupils=1, fl=(55, 55), mouth=1, fish=1)),
         ('slide', SLIDE), ('dangle', dict(fl=(128, 118), sq=(.97, 1.08), dangle=1)), ('arm', dict(IDLE, arm=1)), ('sleep', SLEEP),
         ('stepL-half', step(-1, .5)), ('stepR-half', step(1, .5))]
PET, WIDE_CELL = 'penguin', 2.8
NOW = {}

def front_light():
    """The studio's lights, turned for a camera that looks from the front: the key stays at the top left."""
    at = dict(key=(-2.7, -3.6, 3.6), fill=(4.2, -3.0, .6), rim=(2.0, 2.2, 3.4), low=(-3.2, -2.0, -.4))
    for n, p in at.items():
        o = S.objects[n]; o.location = p; o.rotation_euler = (Vector((0, 0, .7))-Vector(p)).to_track_quat('-Z', 'Y').to_euler()

def draw(n, P):
    NOW.clear(); NOW.update(P, name=n); penguin(P); front_light()
    c = S.camera; c.location = (0, -6*math.cos(TILT), ZT+6*math.sin(TILT)); c.rotation_euler = (math.radians(90)-TILT, 0, 0)

def view(c):
    """Set what differs between columns before column c is rendered (sheet.py turns one mesh, so this is done per turn)."""
    # seen from the back the feet are the far side and the bird would float: the camera rises a little. Lying, the lowest paint
    # of each turn comes to the ground line
    up = .11 if c == 2 else 0
    if NOW.get('ground'):
        low = 9e9; a = math.radians(TURNS[c])
        for o in S.objects:
            if o.type != 'MESH' or o.get('foot') or o.get('eye') or o.hide_render: continue   # a pupil is inside its eye
            v = np.empty(len(o.data.vertices)*3); o.data.vertices.foreach_get('co', v); v = v.reshape(-1, 3)
            low = min(low, ((v[:, 2]-ZT)*math.cos(TILT)+(v[:, 0]*math.sin(a)+v[:, 1]*math.cos(a))*math.sin(TILT)).min())
        up = (low+.825)/math.cos(TILT)
    S.camera.location.z = ZT+6*math.sin(TILT)+up
    for o in S.objects:
        if o.get('eye'):   # towards the camera, half way, so the pupil stays in the eye from the side too
            a = math.radians(TURNS[c]); d = Vector((-math.sin(a)*.6, -math.cos(a)*.6-.4, 0)).normalized(); mid = Vector(o['mid'])
            o.location = d*.10+(Vector((-.035, -.02, .045)) if o.name.startswith('glint') else Vector((0, 0, 0)))+(d*.035 if o.name.startswith('glint') else Vector((0, 0, 0)))+mid
        if o.get('fish'): o.hide_render = c == 2   # behind the head from the back
        side = o.get('flip') or o.get('foot')
        if not side: continue
        seen = -side if c == 2 else side   # -1: on the viewer's left (side view: the near one)
        if o.get('flip') and NOW.get('arm'): o.hide_render = seen == (-1 if c == 1 else 1)   # the app draws this one, holding the gear
        if o.get('foot'):
            lift = NOW.get('lift', (0, 0))[0 if seen < 0 else 1]
            o.location = (0, -.07*lift, .13*lift); o.rotation_euler = (0, 0, 0)
            if c == 1:   # in profile the near foot strides along the ground and the far one is the one that lifts
                l, r = NOW.get('lift', (0, 0)); k = l-r
                o.location = (0, -.13*k, 0) if seen < 0 else (0, .13*k, .11*abs(k))
            if NOW.get('dangle'): o.location = (0, 0, -.02+.07*(seen > 0))
            if NOW.get('lie'): o.location = (.03*side, .62, .02)

class Views(list):
    """sheet.py's columns: front, side facing right, back. Asleep it is the front picture in all three."""
    def __iter__(s):
        for c, a in enumerate(TURNS):
            asleep = NOW.get('name') == 'sleep'; view(0 if asleep else c); yield 0 if asleep else a
VIEWS = Views(TURNS)

# ---- the igloo: rounded snow blocks round a warm light, seen at the angle of the other homes
def block(name, pts, mat, bevel=.035):
    """A rounded snow block from its 8 corners (inner 4, then outer 4)."""
    o = make(name, pts, [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], mat)
    for p in o.data.polygons: p.use_smooth = True
    m = o.modifiers.new('b', 'BEVEL'); m.width = bevel; m.segments = 4; return o

def igloo():
    snow = Mat('snow'); g = snow.n('SeparateXYZ'); snow.l(snow.n('NewGeometry').outputs['Normal'], g.inputs[0])
    c = snow.mix(snow.ramp(snow.tex('TexNoise', 4), .35, .7), 'f6fbff', 'dcecff'); c = snow.mix(snow.ramp(g.outputs['Z'], .75, -.1), c, '93bdf0'); c = snow.mix(snow.ramp(snow.rim(), .6, .97, 0, .85), c, '2f5585'); snow.l(c, snow.b.inputs['Base Color']); snow.l(c, snow.b.inputs['Emission Color']); snow.b.inputs['Emission Strength'].default_value = .09
    b = snow.n('Bump'); b.inputs['Strength'].default_value = .25; b.inputs['Distance'].default_value = .03; snow.l(snow.tex('TexNoise', 16), b.inputs['Height']); snow.l(b.outputs[0], snow.b.inputs['Normal'])
    for k, v in dict(Roughness=.55, Subsurface_Weight=.15, Subsurface_Scale=.08).items(): snow.b.inputs[k.replace('_', ' ')].default_value = v
    mortar = plush('mortar', '5d86bd', '2f5585', .8, sheen=0)
    ice = plush('ice', 'b6e4ff', '2a6aa8', .05, glow=.45, sheen=0)
    R, C = .86, Vector((0, .17, 0))
    ball('core', C, (R-.075, R-.075, R-.075), mortar, seg=64)
    def dome(a, e, r): return C+Vector((r*math.cos(e)*math.sin(a), -r*math.cos(e)*math.cos(a), r*math.sin(e)))
    rows = [0, 19, 38, 56, 72]
    for i, (e0, e1) in enumerate(zip(rows, rows[1:])):
        e0, e1 = math.radians(e0+.7), math.radians(e1-.7); n = (11, 10, 8, 6)[i]
        for j in range(n):
            a0, a1 = 2*math.pi*(j+.5*(i % 2))/n+.02, 2*math.pi*(j+1+.5*(i % 2))/n-.02
            block(f'bk{i}{j}', [dome(a, e, r) for r in (R-.14, R) for a, e in ((a0, e0), (a1, e0), (a1, e1), (a0, e1))], snow.m)
    block('cap', [dome(math.pi/4+math.pi/2*j, math.radians(72), r) for r in (R-.14, R+.01) for j in range(4)], snow.m, .08)
    # the doorway: a short tunnel of arch blocks, the warm room behind it
    z0, ri, ro, yf, yb = .22, .52, .70, -.90, -.52
    def arc(a, r, y): return Vector((r*math.cos(a), y, z0+r*math.sin(a)))
    for j in range(7):
        a0, a1 = math.pi*j/7+.012, math.pi*(j+1)/7-.012
        block(f'arch{j}', [arc(a, r, y) for y in (yb, yf) for a, r in ((a0, ri), (a1, ri), (a1, ro), (a0, ro))], snow.m)
    for s in (-1, 1): block(f'jamb{s}', [Vector((s*x, y, z)) for y in (yb, yf) for x, z in ((ri, .0), (ro, .0), (ro, z0-.012), (ri, z0-.012))], snow.m)
    glow = Mat('glow'); w = glow.n('SeparateXYZ'); glow.l(glow.n('TexCoord').outputs['Generated'], w.inputs[0])
    col = glow.mix(glow.ramp(glow.math('ABSOLUTE', glow.math('SUBTRACT', w.outputs['X'], .5), 0), .0, .5), 'ffd27a', '8a3808')
    col = glow.mix(glow.ramp(w.outputs['Z'], .15, .95), col, '5a2406'); glow.l(col, glow.b.inputs['Emission Color']); glow.b.inputs['Emission Strength'].default_value = 1.15; glow.b.inputs['Base Color'].default_value = (0, 0, 0, 1)
    door = [Vector((-ri-.02, -.73, .02))]+[arc(math.pi-math.pi*i/20, ri+.02, -.73) for i in range(21)]+[Vector((ri+.02, -.73, .02))]
    make('door', door, [tuple(range(len(door)))[::-1]], glow.m)
    light('hearth', (0, -.92, .32), .3, 5, 'ffa43a')
    for i, (a, L, r) in enumerate(((137, .11, .028), (125, .18, .033), (115, .08, .024), (66, .09, .024), (55, .16, .032), (43, .10, .026))):
        p = arc(math.radians(a), ri+.02, yf-.01)
        tube(f'icicle{i}', [p+Vector((0, 0, -L*t)) for t in (q/8 for q in range(9))], lambda t: r*(1-t)**.8+.006, lambda t: r*(1-t)**.8+.006, ice, n=12, side=(0, 1, 0))
    # the drift it all sits in, and the doorstep where the penguin sleeps
    k = Skin()
    for x, y, r, h in ((-.82, -.42, .25, .09), (-.63, -.64, .21, .075), (-.99, -.14, .17, .065), (.82, -.45, .24, .09), (.65, -.68, .18, .07), (.98, -.16, .18, .065), (-.55, .10, .5, .06), (.55, .10, .5, .06), (0, .35, .75, .06)): k.ball((x, y, .02), (r, r*.85, h), 's')
    obj(k.mesh('drift', .018, 45), snow.m)
    k = Skin()
    for x, y, rx, ry in ((0, -.96, .38, .17), (-.17, -.94, .25, .17), (.17, -.94, .25, .17), (0, -.83, .40, .15)): k.ball((x, y, .0), (rx, ry, .05), 's')
    obj(k.mesh('step', .014, 8), snow.m)
    for i, (x, z, r) in enumerate(((-.98, .62, .05), (.99, .74, .038), (.82, 1.02, .03))):
        for a in (0, math.pi/2): tube(f'spark{i}{a}', [Vector((x, -.2, z))+Vector((math.cos(a)*r*t, 0, math.sin(a)*r*t)) for t in (-1, -.5, 0, .5, 1)], lambda t: .014*(1-abs(2*t-1))+.001, lambda t: .014*(1-abs(2*t-1))+.001, ice, n=8, side=(0, 1, 0))

def anchors():
    """The overlay points of the standing bird, for draw.rs (front: eyes, beak; side: near eye, beak)."""
    print('front eyes', art(0, (-.222, -.51, .928)), art(0, (.222, -.51, .928)), 'beak', art(0, (0, -.68, .785)))
    print('side eye', art(1, (-.40, -.335, .928)), 'beak', art(1, (0, -.57, .775)), 'tip', art(1, (0, -.70, .775)))
    f = bender(SHEET[4][1]); print('dip side tip', art(1, f((0, -.70, .775))[0]))
    f = bender(SLEEP); print('sleep lids', art(0, f((-.222, -.50, .878))[0]), art(0, f((.222, -.50, .878))[0]))
