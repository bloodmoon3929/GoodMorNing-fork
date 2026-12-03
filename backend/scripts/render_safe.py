"""Procedural 3D safe ("금고") renderer for the Flutter app.

Builds the whole scene in Blender (no .blend file) and renders:
  safe_body.webp            static body + 2-tier interior (door hidden)
  door_paint_XX.webp        paintable door surfaces (neutral white, tint via multiply)
  door_metal_XX.webp        dial / handle / rivets / hinges / bolts (paint = holdout)
  safe.json                 layout metadata for the Flutter overlay

Usage:
  blender --background --python scripts/render_safe.py -- --out app/assets/safe
Options:
  --samples N      Cycles samples (default 96)
  --frames 0,7,23  only render these frames (default: all 24)
  --no-body        skip the body render

Coordinates (Blender units, Z up): door front face is the plane y=0,
door spans x 0..1, z 0..1.15, thickness 0.11 (y 0..0.11). Hinge axis x=0,y=0.
Orthographic camera looks along +Y; 400 px per unit; image 584x568;
frame covers x -0.36..1.10, z -0.16..1.26.
"""
import argparse
import json
import math
import os
import sys
import time

import bmesh
import bpy
from mathutils import Matrix, Vector

# --------------------------------------------------------------------------
# arguments
# --------------------------------------------------------------------------
argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ap = argparse.ArgumentParser()
ap.add_argument("--out", default="app/assets/safe")
ap.add_argument("--samples", type=int, default=96)
ap.add_argument("--frames", default="all")
ap.add_argument("--no-body", action="store_true")
args = ap.parse_args(argv)

try:
    REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
except NameError:
    REPO = os.getcwd()
OUT = args.out if os.path.isabs(args.out) else os.path.join(REPO, args.out)
os.makedirs(OUT, exist_ok=True)

# --------------------------------------------------------------------------
# constants (keep in sync with safe.json)
# --------------------------------------------------------------------------
PPU = 400
VIEW_X0, VIEW_X1 = -0.36, 1.10
VIEW_Z0, VIEW_Z1 = -0.16, 1.26
RES_X = round((VIEW_X1 - VIEW_X0) * PPU)  # 584
RES_Y = round((VIEW_Z1 - VIEW_Z0) * PPU)  # 568
DOOR_W, DOOR_H, DOOR_T = 1.0, 1.15, 0.11
PANEL = (0.08, 0.08, 0.70, 1.07)  # x0, z0, x1, z1
DIAL_C = (0.84, 0.66)
HANDLE_C = (0.84, 0.40)
FRAMES = 24
DIAL_FRAMES = 8
OPEN_DEG = 105.0


def frame_state(f):
    """(door angle deg, dial deg, handle deg, bolt extension)."""
    if f < DIAL_FRAMES:
        k = f / (DIAL_FRAMES - 1)
        return 0.0, 300.0 * k, 90.0 * k, 0.055 - 0.02 * k
    j = f - (DIAL_FRAMES - 1)
    return OPEN_DEG * j / 16.0, 300.0, 90.0, 0.035


# --------------------------------------------------------------------------
# scene reset
# --------------------------------------------------------------------------
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
COLL = scene.collection


# --------------------------------------------------------------------------
# materials
# --------------------------------------------------------------------------
def _principled(mat):
    try:
        mat.use_nodes = True
    except Exception:
        pass
    nt = mat.node_tree
    for n in nt.nodes:
        if n.type == "BSDF_PRINCIPLED":
            return nt, n
    out = next((n for n in nt.nodes if n.type == "OUTPUT_MATERIAL"), None)
    if out is None:
        out = nt.nodes.new("ShaderNodeOutputMaterial")
    b = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(b.outputs[0], out.inputs["Surface"])
    return nt, b


def _set(node, name, value):
    if name in node.inputs:
        node.inputs[name].default_value = value


def mat_pbr(name, base, rough, metal=0.0, coat=0.0, coat_rough=0.05, aniso=0.0):
    m = bpy.data.materials.new(name)
    nt, b = _principled(m)
    _set(b, "Base Color", (*base, 1.0))
    _set(b, "Roughness", rough)
    _set(b, "Metallic", metal)
    _set(b, "Coat Weight", coat)
    _set(b, "Coat Roughness", coat_rough)
    _set(b, "Anisotropic", aniso)
    return m


def mat_interior(name, base, rough, y_front=0.13, y_back=0.86, back_mult=0.4):
    """Dark steel with baked-in AO and a depth gradient (darker to the back)."""
    m = bpy.data.materials.new(name)
    nt, b = _principled(m)
    _set(b, "Roughness", rough)
    _set(b, "Metallic", 0.0)
    N = nt.nodes
    L = nt.links
    ao = N.new("ShaderNodeAmbientOcclusion")
    ao.samples = 16
    ao.inputs["Distance"].default_value = 0.35
    powr = N.new("ShaderNodeMath")
    powr.operation = "POWER"
    powr.inputs[1].default_value = 1.6
    L.new(ao.outputs["AO"], powr.inputs[0])
    tc = N.new("ShaderNodeTexCoord")
    sep = N.new("ShaderNodeSeparateXYZ")
    L.new(tc.outputs["Object"], sep.inputs[0])
    mr = N.new("ShaderNodeMapRange")
    mr.inputs["From Min"].default_value = y_front
    mr.inputs["From Max"].default_value = y_back
    mr.inputs["To Min"].default_value = 1.0
    mr.inputs["To Max"].default_value = back_mult
    L.new(sep.outputs["Y"], mr.inputs["Value"])
    m1 = N.new("ShaderNodeMath")
    m1.operation = "MULTIPLY"
    L.new(powr.outputs[0], m1.inputs[0])
    L.new(mr.outputs["Result"], m1.inputs[1])
    vm = N.new("ShaderNodeVectorMath")
    vm.operation = "SCALE"
    vm.inputs[0].default_value = base
    L.new(m1.outputs[0], vm.inputs["Scale"])
    L.new(vm.outputs[0], b.inputs["Base Color"])
    return m


def srgb(h):
    h = h.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(h[i:i + 2], 16) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


M_PAINT = mat_pbr("door_paint", (0.85, 0.85, 0.85), 0.36, coat=0.3, coat_rough=0.08)
M_STEEL = mat_pbr("brushed_steel", (0.72, 0.73, 0.75), 0.27, metal=1.0, aniso=0.4)
M_CHROME = mat_pbr("chrome", (0.90, 0.91, 0.93), 0.10, metal=1.0)
M_DIALFACE = mat_pbr("dial_face", (0.030, 0.034, 0.040), 0.30, coat=0.6, coat_rough=0.06)
M_TICK = mat_pbr("dial_ticks", (0.93, 0.93, 0.92), 0.18, metal=1.0)
M_KNURL = mat_pbr("knurl", (0.86, 0.87, 0.89), 0.16, metal=1.0)
M_SATIN = mat_pbr("satin_steel", (0.52, 0.53, 0.55), 0.42, metal=1.0)
# stand-in for the paint as seen in metal reflections (app tint is unknown;
# mid grey avoids white fringes on chrome over a coloured door)
M_PAINT_REFL = mat_pbr("door_paint_reflection", (0.40, 0.40, 0.40), 0.36, coat=0.3, coat_rough=0.08)
M_BRASS = mat_pbr("brass", (0.88, 0.64, 0.30), 0.22, metal=1.0)
M_ENAMEL = mat_pbr("engraving", (0.035, 0.038, 0.045), 0.45)
M_BODY = mat_pbr("gunmetal", srgb("#3a4952"), 0.42, metal=0.0, coat=0.25, coat_rough=0.12)
M_FEET = mat_pbr("feet", srgb("#2a343b"), 0.5)
M_INTERIOR = mat_interior("interior", (0.060, 0.068, 0.078), 0.55)
M_LIP = mat_pbr("shelf_lip", (0.62, 0.64, 0.67), 0.3, metal=1.0)


# --------------------------------------------------------------------------
# geometry helpers
# --------------------------------------------------------------------------
def link(name, bm, mat, parent=None, smooth=False, sharp_angle=None):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    COLL.objects.link(ob)
    if mat is not None:
        me.materials.append(mat)
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
        if sharp_angle is not None:
            try:
                me.set_sharp_from_angle(angle=math.radians(sharp_angle))
            except Exception:
                pass
    if parent is not None:
        ob.parent = parent
    return ob


def add_box(bm, x0, y0, z0, x1, y1, z1):
    m = Matrix.Translation(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)) @ \
        Matrix.Diagonal((x1 - x0, y1 - y0, z1 - z0, 1.0))
    bmesh.ops.create_cube(bm, size=1.0, matrix=m)
    return bm


def box(*a):
    return add_box(bmesh.new(), *a)


def add_cyl(bm, center, axis, r, length, seg=48, r2=None):
    axis = Vector(axis).normalized()
    rot = Vector((0, 0, 1)).rotation_difference(axis).to_matrix().to_4x4()
    m = Matrix.Translation(center) @ rot
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=seg,
                          radius1=r, radius2=(r if r2 is None else r2),
                          depth=length, matrix=m)
    return bm


def cyl(*a, **k):
    return add_cyl(bmesh.new(), *a, **k)


def add_sphere(bm, center, r, scale=(1, 1, 1), seg=32, rings=16):
    m = Matrix.Translation(center) @ Matrix.Diagonal((*scale, 1.0))
    bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=rings, radius=r, matrix=m)
    return bm


def add_prism_y(bm, pts, y0, y1, center):
    """Extrude an XZ profile (star-shaped around center) along Y."""
    cx, cz = center
    f = [bm.verts.new((x, y0, z)) for x, z in pts]
    b = [bm.verts.new((x, y1, z)) for x, z in pts]
    cf = bm.verts.new((cx, y0, cz))
    cb = bm.verts.new((cx, y1, cz))
    n = len(pts)
    faces = []
    for i in range(n):
        j = (i + 1) % n
        faces.append(bm.faces.new((f[i], f[j], b[j], b[i])))
        faces.append(bm.faces.new((cf, f[j], f[i])))
        faces.append(bm.faces.new((cb, b[i], b[j])))
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    return bm


def rrect(x0, z0, x1, z1, r, seg=10):
    pts = []
    for cx, cz, a0 in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90),
                       (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        for k in range(seg + 1):
            a = math.radians(a0 + 90.0 * k / seg)
            pts.append((cx + r * math.cos(a), cz + r * math.sin(a)))
    return pts


def add_radial_bar(bm, c, ang, r0, r1, half_w, y0, y1):
    """Thin box in the XZ plane pointing radially from c (angle from +X, CCW)."""
    u = Vector((math.cos(ang), 0, math.sin(ang)))
    t = Vector((-math.sin(ang), 0, math.cos(ang)))
    C = Vector((c[0], 0, c[1]))
    vs = []
    for y in (y0, y1):
        for rr, s in ((r0, -1), (r1, -1), (r1, 1), (r0, 1)):
            p = C + u * rr + t * (s * half_w)
            vs.append(bm.verts.new((p.x, y, p.z)))
    q = [vs[0:4], vs[4:8]]
    faces = [bm.faces.new(q[0]), bm.faces.new(q[1][::-1])]
    for i in range(4):
        j = (i + 1) % 4
        faces.append(bm.faces.new((q[0][i], q[1][i], q[1][j], q[0][j])))
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    return bm


def bevel(ob, width, seg=3, angle=35.0, harden=True, name="Bevel"):
    md = ob.modifiers.new(name, "BEVEL")
    md.width = width
    md.segments = seg
    md.limit_method = "ANGLE"
    md.angle_limit = math.radians(angle)
    md.harden_normals = harden
    md.profile = 0.5
    for p in ob.data.polygons:
        p.use_smooth = True
    return md


def boolean_diff(ob, cutter):
    md = ob.modifiers.new("Bool", "BOOLEAN")
    md.operation = "DIFFERENCE"
    md.object = cutter
    try:
        md.solver = "EXACT"
    except TypeError:
        pass
    cutter.hide_render = True
    cutter.hide_viewport = True
    return md


def empty(name, loc, parent=None):
    e = bpy.data.objects.new(name, None)
    COLL.objects.link(e)
    e.location = loc
    if parent is not None:
        e.parent = parent
    return e


# --------------------------------------------------------------------------
# body (static)
# --------------------------------------------------------------------------
BODY = []

shell = link("body_shell", box(-0.07, 0.0, -0.02, 1.07, 0.90, 1.22), M_BODY)
bevel(shell, 0.032, seg=5, angle=30, harden=False, name="BevelOuter")
cav = link("body_cavity_cutter", box(0.0, -0.3, 0.0, 1.0, 0.86, 1.15), None)
boolean_diff(shell, cav)
bevel(shell, 0.006, seg=2, angle=40, harden=True, name="BevelHole")
BODY.append(shell)

feet_bm = bmesh.new()
add_box(feet_bm, -0.035, 0.03, -0.10, 0.22, 0.80, 0.0)
add_box(feet_bm, 0.78, 0.03, -0.10, 1.035, 0.80, 0.0)
feet = link("body_feet", feet_bm, M_FEET)
bevel(feet, 0.014, seg=3, angle=30)
BODY.append(feet)

Y_IN_F, Y_IN_B = 0.13, 0.86


def tier_mesh(bm, zf0, zf1, xb0, xb1, zb0, zb1):
    """Tapered open box: front rect x0..1, zf0..zf1 at Y_IN_F, back rect at Y_IN_B."""
    F = [bm.verts.new(p) for p in ((0, Y_IN_F, zf0), (1, Y_IN_F, zf0),
                                    (1, Y_IN_F, zf1), (0, Y_IN_F, zf1))]
    B = [bm.verts.new(p) for p in ((xb0, Y_IN_B, zb0), (xb1, Y_IN_B, zb0),
                                    (xb1, Y_IN_B, zb1), (xb0, Y_IN_B, zb1))]
    faces = [bm.faces.new(B)]
    for i in range(4):
        j = (i + 1) % 4
        faces.append(bm.faces.new((F[i], F[j], B[j], B[i])))
    inside = Vector((0.5, (Y_IN_F + Y_IN_B) / 2, (zf0 + zf1) / 2))
    for fc in faces:
        fc.normal_update()
        if fc.normal.dot(inside - fc.calc_center_median()) < 0:
            fc.normal_flip()
    # subdivide a little so AO/shading has more samples along edges
    return faces


int_bm = bmesh.new()
tier_mesh(int_bm, 0.03, 0.575, 0.07, 0.93, 0.085, 0.545)
tier_mesh(int_bm, 0.60, 1.15, 0.07, 0.93, 0.655, 1.105)
bmesh.ops.subdivide_edges(int_bm, edges=int_bm.edges[:], cuts=6, use_grid_fill=True)
interior = link("body_interior", int_bm, M_INTERIOR)
BODY.append(interior)

lip_bm = bmesh.new()
add_box(lip_bm, 0.0, 0.115, 0.575, 1.0, 0.16, 0.60)   # middle shelf lip
add_box(lip_bm, 0.0, 0.115, 0.0, 1.0, 0.16, 0.03)     # floor lip
lips = link("body_shelf_lips", lip_bm, M_LIP)
bevel(lips, 0.004, seg=2, angle=30)
BODY.append(lips)

# shelf plates hidden behind the lips (fill the gap between tiers / under floor)
plate_bm = bmesh.new()
add_box(plate_bm, 0.0, 0.16, 0.545, 1.0, 0.86, 0.60)
add_box(plate_bm, 0.0, 0.16, 0.0, 1.0, 0.86, 0.03)
plates = link("body_shelf_plates", plate_bm, M_INTERIOR)
BODY.append(plates)

# --------------------------------------------------------------------------
# door (rotates about x=0,y=0)
# --------------------------------------------------------------------------
PIVOT = empty("door_pivot", (0, 0, 0))
PAINT, METAL = [], []

slab = link("door_slab", box(0.0, 0.0, 0.0, DOOR_W, DOOR_T, DOOR_H), M_PAINT, PIVOT)
bevel(slab, 0.03, seg=6, angle=30, harden=False, name="BevelSlab")
rec_bm = add_prism_y(bmesh.new(), rrect(*PANEL, r=0.035), -0.2, 0.012,
                     ((PANEL[0] + PANEL[2]) / 2, (PANEL[1] + PANEL[3]) / 2))
recess = link("door_panel_cutter", rec_bm, None, PIVOT)
boolean_diff(slab, recess)
bevel(slab, 0.005, seg=3, angle=40, harden=True, name="BevelRecess")
PAINT.append(slab)

# inner face cover plate
cover = link("door_cover_plate", box(0.12, DOOR_T - 0.002, 0.12, 0.88, DOOR_T + 0.014, 1.03),
             M_PAINT, PIVOT)
bevel(cover, 0.008, seg=3, angle=30)
PAINT.append(cover)

screw_bm = bmesh.new()
for sx in (0.16, 0.84):
    for sz in (0.16, 0.99):
        add_sphere(screw_bm, (sx, DOOR_T + 0.014, sz), 0.012, scale=(1, 0.45, 1), seg=24, rings=12)
screws = link("door_cover_screws", screw_bm, M_STEEL, PIVOT, smooth=True)
METAL.append(screws)

# rivets in the corners of the front face
riv_bm = bmesh.new()
for rx in (0.046, 0.954):
    for rz in (0.046, 1.104):
        add_sphere(riv_bm, (rx, 0.0, rz), 0.017, scale=(1, 0.5, 1), seg=32, rings=16)
rivets = link("door_rivets", riv_bm, M_CHROME, PIVOT, smooth=True)
METAL.append(rivets)

# hinges: barrels on the hinge axis + leaves on the front face
hin_bm = bmesh.new()
leaf_bm = bmesh.new()
for z0, z1 in ((0.12, 0.30), (0.85, 1.03)):
    add_cyl(hin_bm, (0, 0, (z0 + z1) / 2), (0, 0, 1), 0.031, z1 - z0, seg=48)
    add_sphere(hin_bm, (0, 0, z1), 0.02, scale=(1, 1, 0.8), seg=32, rings=12)
    add_sphere(hin_bm, (0, 0, z0), 0.02, scale=(1, 1, 0.8), seg=32, rings=12)
    add_box(leaf_bm, 0.0, -0.007, z0 + 0.018, 0.068, 0.002, z1 - 0.018)
hinges = link("door_hinge_barrels", hin_bm, M_STEEL, PIVOT, smooth=True, sharp_angle=40)
leaves = link("door_hinge_leaves", leaf_bm, M_STEEL, PIVOT)
bevel(leaves, 0.004, seg=2, angle=30)
METAL += [hinges, leaves]

# locking bolts on the free edge (slide along local X)
BOLTS = empty("door_bolts", (0, 0, 0), PIVOT)
bolt_bm = bmesh.new()
for bz in (0.22, 0.575, 0.93):
    add_cyl(bolt_bm, (0.93 + 0.0725, DOOR_T / 2, bz), (1, 0, 0), 0.026, 0.145, seg=40)
bolts = link("door_lock_bolts", bolt_bm, M_CHROME, BOLTS)
bevel(bolts, 0.009, seg=4, angle=30)
METAL.append(bolts)

# --- dial -----------------------------------------------------------------
dcx, dcz = DIAL_C
esc = link("dial_escutcheon", cyl((dcx, -0.004, dcz), (0, 1, 0), 0.104, 0.012, seg=96),
           M_SATIN, PIVOT)
bevel(esc, 0.004, seg=3, angle=30)
METAL.append(esc)

tri_bm = bmesh.new()
tz = dcz + 0.104 + 0.022
tri = [(dcx - 0.017, tz + 0.012), (dcx + 0.017, tz + 0.012), (dcx, tz - 0.014)]
add_prism_y(tri_bm, tri, -0.008, 0.002, (dcx, tz + 0.003))
index_mark = link("dial_index", tri_bm, M_BRASS, PIVOT)
bevel(index_mark, 0.0025, seg=2, angle=30)
METAL.append(index_mark)

DIAL = empty("dial_rot", (dcx, 0, dcz), PIVOT)
R_D = 0.085
kn = []
NT = 64
for i in range(NT * 2):
    a = 2 * math.pi * i / (NT * 2)
    r = R_D if i % 2 == 0 else R_D - 0.005
    kn.append((r * math.cos(a), r * math.sin(a)))
dial_body = link("dial_body", add_prism_y(bmesh.new(), kn, -0.036, -0.006, (0, 0)), M_KNURL, DIAL)
METAL.append(dial_body)
face = link("dial_face", cyl((0, -0.037, 0), (0, 1, 0), 0.075, 0.004, seg=96), M_DIALFACE, DIAL)
bevel(face, 0.0015, seg=2, angle=30)
METAL.append(face)

tick_bm = bmesh.new()
NTICK = 50
for i in range(NTICK):
    a = math.pi / 2 - 2 * math.pi * i / NTICK
    if i == 0:
        continue
    major = i % 5 == 0
    add_radial_bar(tick_bm, (0, 0), a, 0.054 if major else 0.061, 0.071,
                   0.0022 if major else 0.0012, -0.0398, -0.0385)
    if major:  # "numbers-ish" glyphs: 1-2 short bars
        n = 1 + (i // 5) % 2
        t = Vector((-math.sin(a), 0, math.cos(a)))
        for g in range(n):
            off = (g - (n - 1) / 2) * 0.0055
            c = (t.x * off, t.z * off)
            add_radial_bar(tick_bm, c, a, 0.040, 0.0485, 0.0013, -0.0398, -0.0385)
ticks = link("dial_ticks", tick_bm, M_TICK, DIAL)
METAL.append(ticks)
zero_bm = add_radial_bar(bmesh.new(), (0, 0), math.pi / 2, 0.050, 0.072, 0.0035, -0.0402, -0.0385)
zero = link("dial_zero", zero_bm, M_BRASS, DIAL)
METAL.append(zero)

knob = link("dial_knob", cyl((0, -0.042, 0), (0, 1, 0), 0.031, 0.016, seg=64), M_CHROME, DIAL)
bevel(knob, 0.007, seg=5, angle=30)
METAL.append(knob)
grip = link("dial_knob_grip", box(-0.0045, -0.056, -0.024, 0.0045, -0.046, 0.024), M_STEEL, DIAL)
bevel(grip, 0.003, seg=3, angle=30)
METAL.append(grip)

# --- handle (3-spoke wheel) -----------------------------------------------
hcx, hcz = HANDLE_C
HANDLE = empty("handle_rot", (hcx, 0, hcz), PIVOT)
hb = bmesh.new()
add_cyl(hb, (0, -0.005, 0), (0, 1, 0), 0.036, 0.012, seg=64)
base = link("handle_base", hb, M_STEEL, HANDLE)
bevel(base, 0.004, seg=3, angle=30)
METAL.append(base)
hub = link("handle_hub", cyl((0, -0.036, 0), (0, 1, 0), 0.024, 0.052, seg=64), M_STEEL, HANDLE)
bevel(hub, 0.005, seg=4, angle=30)
METAL.append(hub)
sp_bm = bmesh.new()
ball_bm = bmesh.new()
for k in range(3):
    a = math.pi / 2 + k * 2 * math.pi / 3
    d = Vector((math.cos(a), 0, math.sin(a)))
    mid = d * 0.038 + Vector((0, -0.05, 0))
    add_cyl(sp_bm, mid, d, 0.0095, 0.040, seg=32)
    add_sphere(ball_bm, d * 0.057 + Vector((0, -0.05, 0)), 0.0165, seg=32, rings=16)
spokes = link("handle_spokes", sp_bm, M_STEEL, HANDLE, smooth=True, sharp_angle=50)
balls = link("handle_balls", ball_bm, M_CHROME, HANDLE, smooth=True)
cap = link("handle_cap", add_sphere(bmesh.new(), (0, -0.062, 0), 0.024, scale=(1, 0.6, 1)),
           M_CHROME, HANDLE, smooth=True)
METAL += [spokes, balls, cap]

# --------------------------------------------------------------------------
# camera, lights, world
# --------------------------------------------------------------------------
cam_data = bpy.data.cameras.new("cam")
cam_data.type = "ORTHO"
cam_data.sensor_fit = "HORIZONTAL"
cam_data.ortho_scale = VIEW_X1 - VIEW_X0
cam_data.clip_start = 0.1
cam_data.clip_end = 40.0
cam = bpy.data.objects.new("cam", cam_data)
COLL.objects.link(cam)
cam.location = ((VIEW_X0 + VIEW_X1) / 2, -15.0, (VIEW_Z0 + VIEW_Z1) / 2)
cam.rotation_euler = (math.radians(90), 0, 0)
scene.camera = cam


def aim(ob, target):
    d = Vector(target) - ob.location
    ob.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def sun(name, direction_from, strength, angle):
    ld = bpy.data.lights.new(name, "SUN")
    ld.energy = strength
    ld.angle = math.radians(angle)
    ob = bpy.data.objects.new(name, ld)
    COLL.objects.link(ob)
    ob.location = Vector(direction_from).normalized() * 10
    aim(ob, (0, 0, 0))
    return ob


def area(name, loc, target, power, size):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy = power
    ld.shape = "DISK"
    ld.size = size
    ob = bpy.data.objects.new(name, ld)
    COLL.objects.link(ob)
    ob.location = loc
    aim(ob, target)
    return ob


sun("key", (-1.0, -1.25, 1.3), 1.55, 28)
sun("fill", (1.3, -1.0, -0.15), 0.5, 45)
sun("rim", (1.0, 1.2, 1.4), 1.2, 20)
# soft box for nice highlights on chrome / coat
area("softbox", (-1.6, -3.0, 2.6), (0.5, 0, 0.55), 260, 2.2)

world = bpy.data.worlds.new("studio")
scene.world = world
try:
    world.use_nodes = True
except Exception:
    pass
wn = world.node_tree.nodes
wl = world.node_tree.links
bg = next(n for n in wn if n.type == "BACKGROUND")
tc = wn.new("ShaderNodeTexCoord")
sep = wn.new("ShaderNodeSeparateXYZ")
wl.new(tc.outputs["Generated"], sep.inputs[0])
ramp = wn.new("ShaderNodeValToRGB")
ramp.color_ramp.elements[0].position = 0.35
ramp.color_ramp.elements[0].color = (0.05, 0.05, 0.055, 1)
ramp.color_ramp.elements[1].position = 0.85
ramp.color_ramp.elements[1].color = (0.85, 0.86, 0.9, 1)
mr = wn.new("ShaderNodeMapRange")
mr.inputs["From Min"].default_value = -1.0
mr.inputs["From Max"].default_value = 1.0
wl.new(sep.outputs["Z"], mr.inputs["Value"])
wl.new(mr.outputs["Result"], ramp.inputs["Fac"])
wl.new(ramp.outputs["Color"], bg.inputs["Color"])
bg.inputs["Strength"].default_value = 0.45

# --------------------------------------------------------------------------
# render settings
# --------------------------------------------------------------------------
scene.render.engine = "CYCLES"
scene.render.resolution_x = RES_X
scene.render.resolution_y = RES_Y
scene.render.resolution_percentage = 100
scene.render.pixel_aspect_x = scene.render.pixel_aspect_y = 1.0
scene.render.film_transparent = True
scene.cycles.samples = args.samples
scene.cycles.use_adaptive_sampling = True
scene.cycles.use_denoising = True
try:
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
except Exception:
    pass
scene.cycles.max_bounces = 8
scene.view_settings.view_transform = "Standard"
scene.view_settings.look = "None"
scene.view_settings.exposure = 0.0
scene.view_settings.gamma = 1.0


def setup_device():
    try:
        cp = bpy.context.preferences.addons["cycles"].preferences
    except Exception:
        return "CPU"
    for t in ("OPTIX", "CUDA", "HIP", "ONEAPI", "METAL"):
        try:
            cp.compute_device_type = t
        except Exception:
            continue
        cp.get_devices()
        devs = [d for d in cp.devices if d.type == t]
        if devs:
            for d in cp.devices:
                d.use = d.type == t
            scene.cycles.device = "GPU"
            return t
    return "CPU"


DEVICE = setup_device()
print("[safe] device:", DEVICE)

img = scene.render.image_settings
img.file_format = "WEBP"
img.color_mode = "RGBA"
img.quality = 88

DOOR_ALL = PAINT + METAL


def configure(mode):
    """mode: 'body' | 'paint' | 'metal'."""
    for ob in BODY:
        ob.hide_render = False
        ob.is_holdout = mode != "body"
    for ob in DOOR_ALL:
        ob.hide_render = mode == "body"
        ob.is_holdout = False
        ob.visible_camera = True
    if mode == "paint":
        # metal parts not seen directly (still cast shadows / reflect);
        # they are composited on top in the app, so no holdout seams.
        for ob in METAL:
            ob.visible_camera = False
    for ob in PAINT:
        ob.material_slots[0].material = M_PAINT_REFL if mode == "metal" else M_PAINT
    if mode == "metal":
        for ob in PAINT:
            ob.is_holdout = True


def render_to(path):
    scene.render.filepath = path
    t = time.time()
    bpy.ops.render.render(write_still=True)
    print(f"[safe] wrote {os.path.basename(path)} in {time.time() - t:.1f}s")


def set_frame(f):
    door, dial, handle, ext = frame_state(f)
    PIVOT.rotation_euler = (0, 0, -math.radians(door))
    DIAL.rotation_euler = (0, math.radians(dial), 0)
    HANDLE.rotation_euler = (0, math.radians(handle), 0)
    BOLTS.location = (ext - 0.075, 0, 0)
    bpy.context.view_layer.update()


frames = list(range(FRAMES)) if args.frames == "all" else [int(x) for x in args.frames.split(",")]

if not args.no_body:
    set_frame(0)
    configure("body")
    render_to(os.path.join(OUT, "safe_body.webp"))

for f in frames:
    set_frame(f)
    configure("paint")
    render_to(os.path.join(OUT, f"door_paint_{f:02d}.webp"))
    configure("metal")
    render_to(os.path.join(OUT, f"door_metal_{f:02d}.webp"))

meta = {
    "frames": FRAMES,
    "dialFrames": DIAL_FRAMES,
    "openDegrees": OPEN_DEG,
    "pixelsPerUnit": PPU,
    "image": {"width": RES_X, "height": RES_Y},
    "originPx": {"x": int(round(-VIEW_X0 * PPU)), "y": int(round(VIEW_Z1 * PPU))},
    "door": {"width": DOOR_W, "height": DOOR_H},
    "stickerPanel": {"x0": PANEL[0], "z0": PANEL[1], "x1": PANEL[2], "z1": PANEL[3]},
    "dial": {"x": DIAL_C[0], "z": DIAL_C[1]},
    "handle": {"x": HANDLE_C[0], "z": HANDLE_C[1]},
    "shelves": [{"floor": 0.03, "ceiling": 0.575}, {"floor": 0.625, "ceiling": 1.15}],
    "angles": [round(frame_state(f)[0], 4) for f in range(FRAMES)],
}
with open(os.path.join(OUT, "safe.json"), "w", encoding="utf-8") as fh:
    json.dump(meta, fh, indent=2)
print("[safe] done ->", OUT)
