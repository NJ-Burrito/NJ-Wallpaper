# The frog. frog(pose) builds one pose from numbers, so any in-between frame can be made; mirrored parts are written once.
IDLE = dict(sq=1, hip=(.32, -.34, .2), knee=(.72, -.12, .24), ankle=(.52, -.50, .11), foot=(.74, -.66, .05), hang=52,
            sho=(.32, .16, .2), elb=(.62, .06, .17), wri=(.70, .36, .06), hand=20, pupil=(0, .30))
AIR = dict(sq=.94, hip=(.28, -.38, .24), knee=(.52, -.62, .25), ankle=(.40, -.76, .22), foot=(.50, -.86, .2), hang=20,
           sho=(.32, .20, .24), elb=(.62, .34, .24), wri=(.66, .66, .22), hand=16, pupil=(0, .55))
def curve(p, r, n=3):
    """Catmull-Rom through the joints: knees and elbows bend, they do not fold."""
    q = [p[0]]+list(p)+[p[-1]]; R = [r[0]]+list(r)+[r[-1]]; out, rad = [], []
    for i in range(1, len(q)-2):
        for t in (j/n for j in range(n)):
            f = lambda A: .5*(2*A[1]+(A[2]-A[0])*t+(2*A[0]-5*A[1]+4*A[2]-A[3])*t*t+(3*A[1]-A[0]-3*A[2]+A[3])*t**3)
            out.append(tuple(f([q[i+d][c] for d in (-1, 0, 1, 2)]) for c in range(3))); rad.append(f([R[i+d] for d in (-1, 0, 1, 2)]))
    return out+[p[-1]], rad+[r[-1]]
def hand(k, w, ang, n, L, r, pad, sx, spread, back=False):
    """Splayed toes with round pads; ang turns the hand outwards from straight ahead (from straight back for a hind foot)."""
    P = lambda p: (p[0]*sx, p[1], p[2]); y = -1 if back else 1; c = math.radians(ang)
    k.ball(P((w[0]+math.sin(c)*.05, w[1]+y*math.cos(c)*.05, w[2])), (r*2.7, r*2.7, r*1.3), 'limb')
    for i in range(n):
        a = math.radians(ang+(i-(n-1)/2)*spread); l = L*(1-.09*abs(i-(n-1)/2)); e = (w[0]+math.sin(a)*l, w[1]+y*math.cos(a)*l, max(.05, w[2]-.01))
        k.limb([P(w), P(e)], [r*1.9, r], 'limb', .75); k.ball(P(e), (pad, pad, pad*.5), 'pad')
def frog_mats():
    m = Mat('frog skin'); rim = m.rim(); geo = m.n('NewGeometry'); up = m.n('SeparateXYZ'); m.l(geo.outputs['Normal'], up.inputs[0])
    pos = m.n('SeparateXYZ'); m.l(m.n('TexCoord').outputs['Object'], pos.inputs[0]); side = m.ramp(m.math('ABSOLUTE', pos.outputs['X'], 0), .14, .50)
    speck = m.math('MULTIPLY', m.ramp(m.tex('TexVoronoi', 13), .16, .36, 1, 0), m.ramp(m.tex('TexNoise', 5), .36, .6)); mott = m.ramp(m.tex('TexNoise', 3.2), .4, .65)
    back = m.mix(side, 'ff951f', 'e0430a'); back = m.mix(m.math('MULTIPLY', mott, .35), back, 'f2620c'); back = m.mix(m.math('MULTIPLY', speck, m.math('ADD', m.math('MULTIPLY', side, .5), .32)), back, '8a1f04')
    limb = m.mix(mott, 'ff7414', 'dc3f08'); limb = m.mix(m.math('MULTIPLY', speck, .7), limb, '8a1f04')
    col = m.mix(m.attr('limb'), back, limb); col = m.mix(m.ramp(m.attr('pad'), .2, .6), col, 'ffb79c'); col = m.mix(m.ramp(m.attr('pad'), .75, .97), col, 'ffdccb')
    belly = m.mix(m.ramp(m.tex('TexNoise', 9), .4, .7), 'fbd3a0', 'f3b27c'); col = m.mix(m.ramp(up.outputs['Z'], .30, -.15), col, belly)
    col = m.mix(m.ramp(rim, .62, .95, 0, .95), col, '6a1a05')   # the painted dark edge
    m.l(col, m.b.inputs['Base Color']); b = m.n('Bump'); b.inputs['Strength'].default_value = .09; b.inputs['Distance'].default_value = .02; m.l(m.tex('TexVoronoi', 34), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    for k, v in dict(Roughness=.45, Coat_Weight=.6, Coat_Roughness=.17, Subsurface_Weight=.14, Subsurface_Scale=.06).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    e = Mat('frog eye'); c = e.n('SeparateXYZ'); e.l(e.n('TexCoord').outputs['Object'], c.inputs[0]); r = e.tex('TexNoise', 7)
    g = e.mix(e.ramp(r, .35, .7), 'ffb52e', 'd8740c'); g = e.mix(e.ramp(e.rim(), .45, .95), g, '5a2204'); e.l(g, e.b.inputs['Base Color'])
    for k, v in dict(Roughness=.12, Coat_Weight=1, Coat_Roughness=.03).items(): e.b.inputs[k.replace('_', ' ')].default_value = v
    p = Mat('pupil'); p.b.inputs['Base Color'].default_value = srgb('120805'); p.b.inputs['Roughness'].default_value = .06; p.b.inputs['Coat Weight'].default_value = 1
    w = Mat('glint'); w.b.inputs['Emission Color'].default_value = (1, 1, 1, 1); w.b.inputs['Emission Strength'].default_value = 1.3
    return m.m, e.m, p.m, w.m
# body profile along the spine (smooth curves: half width, half height, centre height)
WIDE = np.polyfit([0, .12, .3, .5, .68, .84, .94, 1], [.24, .42, .535, .50, .43, .42, .36, .24], 6); HIGH = np.polyfit([0, .3, .7, 1], [.20, .31, .26, .15], 3); MIDZ = np.polyfit([0, .3, 1], [.24, .30, .24], 2)
def frog(P, name='frog', pupils=True, lids=0):
    sk, ey, pu, gl = frog_mats(); k = Skin(); s = P['sq']
    br = P.get('breath', 0)
    for i in range(21):   # one pear from rump to snout: no creases where parts meet
        t = i/20; y = -.46+.98*t; w = float(np.polyval(WIDE, t))*(1+.05*br); h = float(np.polyval(HIGH, t))*(1+.05*br)
        k.ball((0, y*s, float(np.polyval(MIDZ, t))), (w/s, .13, h), 'body')
    for x in (-1, 1):
        M = lambda p: (p[0]*x, p[1], p[2])
        k.ball(M((.17, -.42, .25)), (.21, .17, .21), 'body')   # the rump cheeks: the app makes them jiggle
        k.ball(M((.29, .43, .40)), (.195, .195, .17), 'body')
        k.limb(*curve([M(P['hip']), M(P['knee']), M(P['ankle']), M(P['foot'])], [.25, .185, .105, .09]), 'limb'); hand(k, P['foot'], P['hang'], 4, .31, .036, .080, x, 42, P.get('hback', True))
        if x == 1 and P.get('noarm'): k.limb([M(P['sho']), M(P['elb'])], [.17, .125], 'limb'); continue   # the app draws this forearm, holding the pen
        k.limb(*curve([M(P['sho']), M(P['elb']), M(P['wri'])], [.17, .125, .085]), 'limb'); hand(k, P['wri'], P['hand'], 4, .28, .034, .076, x, 45)
    o = k.mesh(name, .0125, 16); k.paint(o, ['body', 'limb', 'pad']); obj(o, sk)
    for x in (-1, 1):
        c = Vector((.30*x, .45, .47)); ball(f'eye{x}', c, .155, ey)
        if lids:   # the lid is the frog's own skin, closed with one dark curve
            ball(f'lid{x}', c+Vector((0, 0, .004)), .160, sk); q = bpy.data.curves.new(f'lash{x}', 'CURVE'); q.dimensions = '3D'; q.bevel_depth = .013; z = q.splines.new('POLY'); z.points.add(14)
            for i in range(15): u = -1+i/7; px, py = .115*u, -.035-.045*(1-u*u); z.points[i].co = (c.x+px, c.y+py, c.z+.004+math.sqrt(.160**2-px*px-py*py), 1)
            j = bpy.data.objects.new(f'lash{x}', q); S.collection.objects.link(j); q.materials.append(pu); continue
        if pupils:
            d = Vector((P['pupil'][0], P['pupil'][1], 1)).normalized(); ball(f'pupil{x}', c+d*.062, (.138, .138, .108), pu); ball(f'glint{x}', c+d*.166+Vector((-.045, .046, -.006)), .034, gl); ball(f'glintb{x}', c+d*.166+Vector((.045, -.045, -.006)), .015, gl)
    if P.get('mouth'):   # open wide: a red mouth at the snout, where the tongue starts
        m = Mat('gape'); m.b.inputs['Base Color'].default_value = srgb('d2324a'); m.b.inputs['Roughness'].default_value = .35; e = Mat('gape in'); e.b.inputs['Base Color'].default_value = srgb('b0284a')
        ball('gape', (0, .60, .40), (.17, .12, .08), m.m); ball('gape in', (0, .635, .455), (.105, .055, .04), e.m)
    for x in (-1, 1):   # nostrils
        hit = S.ray_cast(bpy.context.evaluated_depsgraph_get(), Vector((.055*x, .53, 3)), Vector((0, 0, -1))); ball(f'nose{x}', hit[1], (.014, .02, .008), pu, seg=16)
    return o

def between(A, B, t): return {k: (lerp(A[k], B[k], t) if hasattr(A[k], '__len__') else A[k]+(B.get(k, 0)-A[k])*t) for k in A}
CROUCH = dict(IDLE, sq=.90, hip=(.34, -.30, .2), knee=(.76, .0, .22), ankle=(.56, -.40, .11), foot=(.74, -.62, .05), sho=(.34, .14, .18), elb=(.66, .10, .16), wri=(.72, .32, .06), pupil=(0, .5), breath=0)
LAUNCH = dict(AIR, sq=1.06, hip=(.26, -.44, .24), knee=(.40, -.74, .25), ankle=(.32, -.82, .2), foot=(.42, -.92, .12), sho=(.32, .22, .24), elb=(.52, .44, .24), wri=(.50, .74, .22), hand=8, breath=0)
LAND = dict(IDLE, sq=.92, elb=(.68, .16, .16), wri=(.78, .44, .06), knee=(.78, -.10, .22), foot=(.80, -.62, .05), pupil=(0, .3), breath=.6)
IDLE['breath'] = 0; AIR['breath'] = 0; IN = dict(IDLE, breath=1)

# ---- the app's sheet: one row per pose, in the order of `row_of` in src/pet/draw.rs. The body stays put (no `sq`): the app squashes it live.
def flat(P, **kw): return dict(P, sq=1, breath=0, **kw)
_i, _c, _l, _a, _d = (flat(P) for P in (IDLE, CROUCH, LAUNCH, AIR, LAND))
SLEEP = dict(_i, knee=(.66, -.10, .22), foot=(.66, -.60, .05), elb=(.56, .16, .15), wri=(.46, .46, .06), hand=-8)
GRAB = dict(_c, sho=(.30, .24, .22), elb=(.52, .48, .22), wri=(.24, .80, .16), hand=-6)
PULL = dict(_l, hip=(.32, -.32, .2), knee=(.70, -.24, .24), ankle=(.62, -.56, .12), foot=(.80, -.72, .05), hang=40, sho=(.28, .28, .22), elb=(.36, .58, .22), wri=(.20, .88, .18), hand=-4)
SIT = dict(_i, hip=(.34, -.30, .22), knee=(.70, -.06, .26), ankle=(.78, .22, .14), foot=(.86, .44, .07), hang=24, hback=False, sho=(.34, .10, .2), elb=(.66, -.10, .16), wri=(.70, -.42, .06), hand=150)
EARS = dict(_c, sho=(.34, .14, .22), elb=(.74, .10, .24), wri=(.56, .36, .40), hand=-62)   # hands over the ears, behind the eyes
SHEET = [('idle', _i), ('crouch', _c), ('launch', _l), ('air', _a), ('land', _d), ('mouth', dict(_i, mouth=1)), ('idle-crouch', between(_i, _c, .5)), ('crouch-launch', between(_c, _l, .5)),
         ('launch-air', between(_l, _a, .5)), ('air-land', between(_a, _d, .5)), ('land-idle', between(_d, _i, .5)), ('sleep', SLEEP), ('grab', GRAB), ('pull', PULL), ('sit', SIT), ('hold', dict(_i, noarm=1)), ('ears', EARS)]
PET, WIDE_CELL = 'frog', 3.1   # an art unit of the app is 0.903 of a hundredth of the model
def draw(n, P): frog(P, pupils=False, lids=n == 'sleep')
