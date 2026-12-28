# Renders every cell of a pet's sheet: out\sheet\<PET>_RR_C.png, 320 px (after a_lib.py and the pet's own file, which sets PET, SHEET, WIDE_CELL and draw(name, pose)).
# A cell is WIDE_CELL model units wide. VIEWS are the turns about the vertical, one per column (8 headings by default). ONLY = {'idle'} renders some rows.
import time; t0 = time.time(); OUT = os.path.join(ROOT, 'out', 'sheet'); os.makedirs(OUT, exist_ok=True); WANT = [i for i in range(len(SHEET)) if not globals().get('ONLY') or SHEET[i][0] in ONLY]
VIEWS = globals().get('VIEWS') or [-45*c for c in range(8)]
def one():
    if not WANT: print('sheet', PET, f'{time.time()-t0:.0f}s'); return
    r = WANT.pop(0); n, P = SHEET[r]; studio(320, 24); S.camera.data.ortho_scale = WIDE_CELL; draw(n, P); h = bpy.data.objects.new('turn', None); S.collection.objects.link(h); bpy.context.view_layer.update()
    for o in S.objects:
        if o.type in ('MESH', 'CURVE') and not o.parent: o.parent = h
    for c, a in enumerate(VIEWS): h.rotation_euler.z = math.radians(a); S.render.filepath = os.path.join(OUT, f'{PET}_{r:02d}_{c}.png'); bpy.ops.render.render(write_still=True)
    return .05
