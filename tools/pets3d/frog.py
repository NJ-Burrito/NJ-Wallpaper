# The frog. frog(pose) builds one pose from numbers, so any in-between frame can be made; mirrored parts are written once.
IDLE = dict(sq=1, hip=(.32, -.34, .2), knee=(.72, -.12, .24), ankle=(.52, -.50, .11), foot=(.74, -.66, .05), hang=52,
            sho=(.32, .16, .2), elb=(.62, .06, .17), wri=(.70, .36, .06), hand=20, pupil=(0, .30))
AIR = dict(sq=.94, hip=(.28, -.38, .24), knee=(.52, -.62, .25), ankle=(.40, -.76, .22), foot=(.50, -.86, .2), hang=20,
           sho=(.32, .20, .24), elb=(.62, .34, .24), wri=(.66, .66, .22), hand=16, pupil=(0, .55))
def curve(p, r, n=7):
    """Catmull-Rom through the joints: knees and elbows bend, they do not fold."""
    q = [p[0]]+list(p)+[p[-1]]; R = [r[0]]+list(r)+[r[-1]]; out, rad = [], []
    for i in range(1, len(q)-2):
        for t in (j/n for j in range(n)):
            f = lambda A: .5*(2*A[1]+(A[2]-A[0])*t+(2*A[0]-5*A[1]+4*A[2]-A[3])*t*t+(3*A[1]-A[0]-3*A[2]+A[3])*t**3)
            out.append(tuple(f([q[i+d][c] for d in (-1, 0, 1, 2)]) for c in range(3))); rad.append(f([R[i+d] for d in (-1, 0, 1, 2)]))
    return out+[p[-1]], rad+[r[-1]]
def hand(k, w, ang, n, L, r, pad, sx, spread, back=False):
    """Splayed toes with round pads; ang turns the hand outwards from straight ahead (from straight back for a hind foot)."""
    for i in range(n):
        a = math.radians(ang+(i-(n-1)/2)*spread); l = L*(1-.09*abs(i-(n-1)/2)); y = -1 if back else 1
        e = (w[0]+math.sin(a)*l, w[1]+y*math.cos(a)*l, max(.05, w[2]-.01)); P = lambda p: (p[0]*sx, p[1], p[2])
        k.limb([P(w), P(e)], [r*1.5, r], 'limb', .6); k.ball(P(e), (pad, pad, pad*.7), 'pad')
def frog_mats():
    m = Mat('frog skin'); rim = m.rim(); geo = m.n('NewGeometry'); up = m.n('SeparateXYZ'); m.l(geo.outputs['Normal'], up.inputs[0])
    spots = m.ramp(m.tex('TexVoronoi', 5.2), .20, .27, 1, 0); fine = m.ramp(m.tex('TexVoronoi', 17), .20, .34, 1, 0); mott = m.ramp(m.tex('TexNoise', 3.2), .4, .65)
    back = m.mix(mott, 'ff9a26', 'fb6a12'); back = m.mix(m.math('MULTIPLY', spots, .85), back, '9c2406'); back = m.mix(m.math('MULTIPLY', fine, .3), back, 'd9430c')
    limb = m.mix(mott, 'ff7a20', 'ee520f'); limb = m.mix(m.math('MULTIPLY', fine, .55), limb, 'b8300a')
    col = m.mix(m.attr('limb'), back, limb); col = m.mix(m.ramp(m.attr('pad'), .25, .7), col, 'ffc3a0')
    belly = m.mix(m.ramp(m.tex('TexNoise', 9), .4, .7), 'fbd3a0', 'f3b27c'); col = m.mix(m.ramp(up.outputs['Z'], -.15, -.55), col, belly)
    col = m.mix(m.ramp(rim, .5, .9, 0, .95), col, '5a1404')   # the painted dark edge
    m.l(col, m.b.inputs['Base Color']); b = m.n('Bump'); b.inputs['Strength'].default_value = .09; b.inputs['Distance'].default_value = .02; m.l(m.tex('TexVoronoi', 34), b.inputs['Height']); m.l(b.outputs[0], m.b.inputs['Normal'])
    for k, v in dict(Roughness=.42, Coat_Weight=.55, Coat_Roughness=.16, Subsurface_Weight=.22, Subsurface_Scale=.06).items(): m.b.inputs[k.replace('_', ' ')].default_value = v
    e = Mat('frog eye'); c = e.n('SeparateXYZ'); e.l(e.n('TexCoord').outputs['Object'], c.inputs[0]); r = e.tex('TexNoise', 7)
    g = e.mix(e.ramp(r, .35, .7), 'ffd23f', 'e08a12'); g = e.mix(e.ramp(e.rim(), .45, .95), g, '5a2204'); e.l(g, e.b.inputs['Base Color'])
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
        k.ball(M((.29, .43, .40)), (.195, .195, .17), 'body')
        k.limb(*curve([M(P['hip']), M(P['knee']), M(P['ankle']), M(P['foot'])], [.21, .145, .085, .075]), 'limb'); hand(k, P['foot'], P['hang'], 4, .30, .030, .066, x, 34, True)
        k.limb(*curve([M(P['sho']), M(P['elb']), M(P['wri'])], [.14, .10, .072]), 'limb'); hand(k, P['wri'], P['hand'], 4, .27, .028, .062, x, 38)
    o = k.mesh(name, .0125, 9); k.paint(o, ['body', 'limb', 'pad']); obj(o, sk)
    for x in (-1, 1):
        c = Vector((.30*x, .45, .47)); ball(f'eye{x}', c, .155, ey)
        if lids:   # the lid is the frog's own skin, closed with one dark curve
            ball(f'lid{x}', c+Vector((0, 0, .004)), .160, sk); q = bpy.data.curves.new(f'lash{x}', 'CURVE'); q.dimensions = '3D'; q.bevel_depth = .013; z = q.splines.new('POLY'); z.points.add(14)
            for i in range(15): u = -1+i/7; px, py = .115*u, -.035-.045*(1-u*u); z.points[i].co = (c.x+px, c.y+py, c.z+.004+math.sqrt(.160**2-px*px-py*py), 1)
            j = bpy.data.objects.new(f'lash{x}', q); S.collection.objects.link(j); q.materials.append(pu); continue
        if pupils:
            d = Vector((P['pupil'][0], P['pupil'][1], 1)).normalized(); ball(f'pupil{x}', c+d*.075, (.112, .112, .088), pu); ball(f'glint{x}', c+d*.155+Vector((-.038, .040, .004)), .027, gl); ball(f'glintb{x}', c+d*.155+Vector((.036, -.036, 0)), .013, gl)
    return o

def between(A, B, t): return {k: (lerp(A[k], B[k], t) if hasattr(A[k], '__len__') else A[k]+(B.get(k, 0)-A[k])*t) for k in A}
CROUCH = dict(IDLE, sq=.90, hip=(.34, -.30, .2), knee=(.76, .0, .22), ankle=(.56, -.40, .11), foot=(.74, -.62, .05), sho=(.34, .14, .18), elb=(.66, .10, .16), wri=(.72, .32, .06), pupil=(0, .5), breath=0)
LAUNCH = dict(AIR, sq=1.06, hip=(.26, -.44, .24), knee=(.40, -.74, .25), ankle=(.32, -.82, .2), foot=(.42, -.92, .12), sho=(.32, .22, .24), elb=(.52, .44, .24), wri=(.50, .74, .22), hand=8, breath=0)
LAND = dict(IDLE, sq=.92, elb=(.68, .16, .16), wri=(.78, .44, .06), knee=(.78, -.10, .22), foot=(.80, -.62, .05), pupil=(0, .3), breath=.6)
IDLE['breath'] = 0; AIR['breath'] = 0; IN = dict(IDLE, breath=1)
