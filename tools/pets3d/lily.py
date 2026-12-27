# The frog's home: a lily pad with a lotus that closes over a warm light, seen at an angle like the other homes.
def lily():
    pad = Mat('pad'); v = pad.n('SeparateXYZ'); pad.l(pad.n('TexCoord').outputs['Object'], v.inputs[0]); an = pad.math('ARCTAN2', v.outputs['Y'], v.outputs['X'])
    vein = pad.math('ABSOLUTE', pad.math('SINE', pad.math('MULTIPLY', an, 7), 0), 0); vein = pad.ramp(vein, .0, .10, 1, 0)
    c = pad.mix(pad.ramp(pad.tex('TexNoise', 2.4), .35, .7), '3a8440', '17502f'); c = pad.mix(pad.math('MULTIPLY', vein, .5), c, '9fd86a'); c = pad.mix(pad.ramp(pad.rim(), .55, .95, 0, .9), c, '0c3320'); pad.l(c, pad.b.inputs['Base Color'])
    for k, q in dict(Roughness=.38, Coat_Weight=.5, Coat_Roughness=.15, Subsurface_Weight=.1).items(): pad.b.inputs[k.replace('_', ' ')].default_value = q
    pts = lambda R: [(R*math.cos(a)*(1+.02*math.sin(5*a)), R*.92*math.sin(a)*(1+.02*math.cos(4*a))) for a in [math.radians(64+q*332/60) for q in range(61)]]+[(.10, .16)]
    f = lambda q: '['+','.join(f'({x:.4f},{y:.4f})' for x, y in q)+']'
    src = '\n'.join(f'_r{i} = extrude2d({f(pts(R))},{z0},{z1})' for i, (R, z0, z1) in enumerate([(1.10, 0, .07), (1.18, .03, .13)]))+f'\n_in = extrude2d({f(pts(1.07))},.075,.4)\nlily = _r0 | add(_r1) | cut(_in) | remesh(.016)\n'
    p = os.path.join(ROOT, 'out', 'lily'); open(p+'.sculta', 'w').write(src)
    r = subprocess.run([SCULTA, 'eval', '--no-strict', '--out', p+'.obj', p+'.sculta'], capture_output=True, text=True, creationflags=0x08000000)
    if r.returncode: raise RuntimeError(r.stdout[-600:]+r.stderr[-600:])
    bpy.ops.wm.obj_import(filepath=p+'.obj', forward_axis='Y', up_axis='Z'); o = bpy.context.selected_objects[0]; o.name = 'lily'; m = o.modifiers.new('s', 'SMOOTH'); m.iterations = 14; o.data.shade_smooth(); obj(o, pad.m)
    pet = Mat('petal'); w = pet.n('SeparateXYZ'); pet.l(pet.n('TexCoord').outputs['Generated'], w.inputs[0]); q = pet.mix(pet.ramp(w.outputs['Z'], .1, .95), 'ffe3ee', 'f0569a'); pet.l(q, pet.b.inputs['Base Color']); pet.b.inputs['Roughness'].default_value = .4; pet.b.inputs['Subsurface Weight'].default_value = .35; pet.b.inputs['Subsurface Scale'].default_value = .08
    core = Mat('core'); core.b.inputs['Emission Color'].default_value = srgb('ffb63a'); core.b.inputs['Emission Strength'].default_value = 2.2
    dew = Mat('dew'); dew.b.inputs['Transmission Weight'].default_value = 1; dew.b.inputs['Roughness'].default_value = .02; dew.b.inputs['IOR'].default_value = 1.33
    for fx, fy, sc in ((-.86, .62, .34), (-.50, .86, .22)):
        for ring, (n, tilt, L) in enumerate(((9, 66, 1), (7, 42, .9), (5, 18, .78))):
            for i in range(n):
                a = 2*math.pi*(i+.5*(ring % 2))/n; o = ball(f'pt{fx}{ring}{i}', (0, 0, 0), (1, 1, 1), pet.m, seg=20); me = o.data
                for vv in me.vertices: z = (vv.co.z+1)/2; ww = math.sin(math.pi*min(1, z*.86+.10))**.8; vv.co = (vv.co.x*.30*ww, vv.co.y*.07*ww-.18*math.sin(math.pi*z)*.8, z)
                o.scale = (sc*L,)*3; o.rotation_euler = (math.radians(-tilt), 0, a); o.location = (fx, fy, .12)
        ball(f'core{fx}', (fx, fy, .12+sc*.32), sc*.17, core.m)
    for i, (x, y, r) in enumerate(((.62, .30, .055), (.74, .12, .035), (-.7, -.2, .05), (-.55, -.42, .03), (.3, -.7, .045), (.86, -.3, .03))): ball(f'dew{i}', (x, y, .085+r*.3), (r, r, r*.7), dew.m)
