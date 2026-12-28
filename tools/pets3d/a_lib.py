# Shared by every pet: Sculta (Rust) turns round shapes into one watertight skin, Blender paints, lights and renders it.
# Units: 1 = 100 art units of pets.html, the pet lies on z = 0 with its head towards +Y; one cell is 2.8 wide.
import bpy, math, os, subprocess, numpy as np
from mathutils import Vector
S = bpy.context.scene; SCULTA = r'O:\Apps\Sculta\sculta\sculta.exe'; CELL = 2.8
def srgb(h, a=1):
    f = lambda c: c/12.92 if c <= .04045 else ((c+.055)/1.055)**2.4
    return tuple(f(int(h[i:i+2], 16)/255) for i in (0, 2, 4))+(a,)
def lerp(a, b, t): return tuple(x+(y-x)*t for x, y in zip(a, b))
class Skin:
    """Balls (centre, radii, region). Limbs are chains of balls; regions carry the colour."""
    def __init__(s): s.b = []
    def ball(s, c, r, reg): s.b.append((tuple(c), tuple(r) if hasattr(r, '__len__') else (r,)*3, reg)); return s
    def limb(s, pts, rad, reg, step=.45):
        for (p, q), (a, b) in zip(zip(pts, pts[1:]), zip(rad, rad[1:])):   # each joint is one ball, never two: Sculta's time grows with the count
            n = max(1, round(math.dist(p, q)/(min(a, b)*step)))
            for i in range(n): s.ball(lerp(p, q, i/n), a+(b-a)*i/n, reg)
        s.ball(pts[-1], rad[-1], reg)
        return s
    def mesh(s, name, voxel=.02, smooth=6):
        f = os.path.join(ROOT, 'out', name)
        parts = [f'sphere(1,segs=16)|scale({r[0]:.4f},{r[1]:.4f},{r[2]:.4f})|move({c[0]:.4f},{c[1]:.4f},{c[2]:.4f})' for c, r, _ in s.b]
        open(f+'.sculta', 'w').write('\n'.join(f'_b{i} = {p}' for i, p in enumerate(parts))+f'\n{name} = add([{", ".join(f"_b{i}" for i in range(len(parts)))}]) | remesh({voxel})\n')
        r = subprocess.run([SCULTA, 'eval', '--no-strict', '--out', f+'.obj', f+'.sculta'], capture_output=True, text=True, creationflags=0x08000000)
        if r.returncode: raise RuntimeError(r.stdout[-800:]+r.stderr[-800:])
        for o in [o for o in bpy.data.objects if o.name == name]: bpy.data.objects.remove(o, do_unlink=True)
        bpy.ops.wm.obj_import(filepath=f+'.obj', forward_axis='Y', up_axis='Z'); o = bpy.context.selected_objects[0]; o.name = name
        m = o.modifiers.new('soft', 'SMOOTH'); m.factor = .5; m.iterations = smooth
        bpy.context.view_layer.objects.active = o; bpy.ops.object.modifier_apply(modifier='soft'); o.data.shade_smooth(); return o
    def paint(s, o, regs):
        """One colour attribute per region: how much each vertex belongs to it (soft, by distance to the balls)."""
        me = o.data; v = np.empty(len(me.vertices)*3); me.vertices.foreach_get('co', v); v = v.reshape(-1, 3); d = {}
        for c, r, g in s.b:
            q = np.linalg.norm((v-np.array(c))/np.array(r), axis=1)*min(r)-min(r); d[g] = np.minimum(d.get(g, 9e9), q)
        k = 60; w = {g: np.exp(-k*np.clip(x, -.05, 2)) for g, x in d.items()}; tot = sum(w.values())+1e-12
        for g in regs:
            a = me.attributes.get(g) or me.attributes.new(g, 'FLOAT', 'POINT'); a.data.foreach_set('value', (w.get(g, 0*tot)/tot).astype('f4'))
        me.update()
class Mat:
    def __init__(s, name):
        old = bpy.data.materials.get(name)
        if old: bpy.data.materials.remove(old)
        s.m = bpy.data.materials.new(name); s.m.use_nodes = True; s.t = s.m.node_tree; s.b = next(n for n in s.t.nodes if n.type == 'BSDF_PRINCIPLED')
    def n(s, k, **kw):
        n = s.t.nodes.new('ShaderNode'+k)
        for a, v in kw.items(): setattr(n, a, v)
        return n
    def l(s, a, b): s.t.links.new(a, b)
    def attr(s, g): return s.n('Attribute', attribute_name=g).outputs['Fac']
    def ramp(s, src, a, b, lo=0, hi=1):
        r = s.n('MapRange', interpolation_type='SMOOTHSTEP'); s.l(src, r.inputs[0])
        for i, v in enumerate((a, b, lo, hi)): r.inputs[i+1].default_value = v
        return r.outputs[0]
    def math(s, op, a, b):
        m = s.n('Math', operation=op)
        for i, x in enumerate((a, b)): (s.l(x, m.inputs[i]) if hasattr(x, 'links') else setattr(m.inputs[i], 'default_value', x))
        return m.outputs[0]
    def mix(s, fac, a, b, mode='MIX'):
        m = s.n('Mix', data_type='RGBA', blend_type=mode); c = [x for x in m.inputs if x.type == 'RGBA']
        for q, x in ((m.inputs[0], fac), (c[0], a), (c[1], b)): (s.l(x, q) if hasattr(x, 'links') else setattr(q, 'default_value', srgb(x) if isinstance(x, str) else x))
        return [x for x in m.outputs if x.type == 'RGBA'][0]
    def tex(s, kind, scale, out=0, **kw):
        t = s.n(kind, **kw); t.inputs['Scale'].default_value = scale; s.l(s.n('TexCoord').outputs['Object'], t.inputs['Vector']); return t.outputs[out]
    def rim(s): return s.n('LayerWeight').outputs['Facing']
def obj(o, mat, par=None):
    o.data.materials.clear(); o.data.materials.append(mat)
    if par: o.parent = par
    return o
def ball(name, c, r, mat, par=None, seg=48):
    for o in [o for o in bpy.data.objects if o.name == name]: bpy.data.objects.remove(o, do_unlink=True)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=seg//2, location=c); o = bpy.context.object; o.name = name; o.scale = r if hasattr(r, '__len__') else (r,)*3; o.data.shade_smooth(); return obj(o, mat, par)
def light(name, loc, size, power, col='ffffff'):
    for o in [o for o in bpy.data.objects if o.name == name]: bpy.data.objects.remove(o, do_unlink=True)
    d = bpy.data.lights.new(name, 'AREA'); d.size = size; d.energy = power; d.color = srgb(col)[:3]; o = bpy.data.objects.new(name, d); S.collection.objects.link(o); o.location = loc; o.rotation_euler = (Vector((0, 0, .1))-Vector(loc)).to_track_quat('-Z', 'Y').to_euler()
def studio(px=640, samples=64):
    for o in list(bpy.data.objects): bpy.data.objects.remove(o, do_unlink=True)
    c = bpy.data.cameras.new('cam'); c.type = 'ORTHO'; c.ortho_scale = CELL; o = bpy.data.objects.new('cam', c); S.collection.objects.link(o); o.location = (0, 0, 6); S.camera = o
    # the light stays at the top left whatever way the pet turns
    light('key', (-2.6, 2.8, 4.2), .9, 230, 'fff1dc'); light('fill', (4.5, -1.5, 2.2), 3, 60, 'ffd9c0'); light('rim', (1.5, 4, 1.2), 1, 120, 'ffe2b8'); light('low', (-3, -3, 1.4), 1.5, 40, 'ff9a70')
    W = S.world or bpy.data.worlds.new('w'); S.world = W; W.use_nodes = True; b = W.node_tree.nodes['Background']; b.inputs[0].default_value = srgb('5b6f86'); b.inputs[1].default_value = .55
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    S.render.engine = 'CYCLES'; S.cycles.device = 'GPU'; S.cycles.samples = samples; S.cycles.use_denoising = True; S.render.film_transparent = True
    S.view_settings.view_transform = 'Standard'; S.render.resolution_x = S.render.resolution_y = px; S.render.resolution_percentage = 100; S.render.image_settings.file_format = 'PNG'; S.render.image_settings.color_mode = 'RGBA'
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type == 'VIEW_3D': r = a.spaces[0]; r.region_3d.view_perspective = 'CAMERA'; r.shading.type = 'MATERIAL'; r.overlay.show_overlays = False
def shoot(name): S.render.filepath = os.path.join(ROOT, 'out', name+'.png'); bpy.ops.render.render(write_still=True); print('shot', name)
print('lib ready')
