"""The city maps' street props, modelled in Blender (docs/PLAN_CITY_UPLIFT.md, stage 2).

Run headless:

    blender -b --factory-startup -P tools/blender_city/build_props.py -- <new-output-dir> [prop ...]

Builds each prop from primitives (bevelled boxes, extruded profiles, tubes),
renders each beside a 1.8 m figure, and writes `<prop>.png`, `props.json`
(each prop's triangles and size) and `props.blend` into the output folder,
which must not exist yet. Real-world metres, +Z up, each prop's front along
+X, standing on Z = 0.

Art direction (the owner, 2026-10-28): contemporary and grounded, as
MechWarrior 5's cities are, read through BattleTech's 3060s Inner Sphere:
utilitarian, boxy, built to last; muted paint; heavy concrete.
"""

import json
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Vector

sys.stdout.reconfigure(line_buffering=True)

# A paint the game tints per copy (`mercs_dressing::urban`): light and
# neutral, so a copy's tint is its colour.
NEUTRAL = ("neutral", (0.62, 0.62, 0.61))


# ---------------------------------------------------------------- materials

MATERIALS = {}


def material(name, colour, rough=0.6, metal=0.0, emit=None, grime=0.15, alpha=None):
    """A Principled material, lightly dirtied by noise unless `grime` is 0."""
    if name in MATERIALS:
        return MATERIALS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    base = (*colour, 1.0)
    if grime > 0:
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 6.0
        noise.inputs["Detail"].default_value = 6.0
        ramp = nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.45
        ramp.color_ramp.elements[1].position = 0.75
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.inputs["A"].default_value = base
        dirt = [c * 0.55 + 0.04 for c in colour]
        mix.inputs["B"].default_value = (*dirt, 1.0)
        links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
        links.new(ramp.outputs["Color"], mix.inputs["Factor"])
        mix.inputs["Factor"].default_value = grime
        # Scale the ramp's reach by the grime amount.
        scale = nodes.new("ShaderNodeMath")
        scale.operation = "MULTIPLY"
        scale.inputs[1].default_value = grime * 2.0
        links.new(ramp.outputs["Color"], scale.inputs[0])
        links.new(scale.outputs[0], mix.inputs["Factor"])
        links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    else:
        bsdf.inputs["Base Color"].default_value = base
    if emit is not None:
        bsdf.inputs["Emission Color"].default_value = (*emit[0], 1.0)
        bsdf.inputs["Emission Strength"].default_value = emit[1]
    if alpha is not None:
        links.new(alpha, bsdf.inputs["Alpha"])
    MATERIALS[name] = m
    return m


CHAIN_CELLS = 16  # diamonds across one repeat of the image; a repeat is 1 m


def chain_link():
    """Chain-link mesh: an image whose alpha is the wire, a diamond lattice
    of galvanised wire, repeating each metre. An image, so it travels into
    the game's package as a cut-out texture."""
    if "chain link" in MATERIALS:
        return MATERIALS["chain link"]
    size = 256
    image = bpy.data.images.new("chain link", size, size, alpha=True)
    pixels = []
    wire = 0.13
    for j in range(size):
        for i in range(size):
            u = (i + 0.5) / size * CHAIN_CELLS
            v = (j + 0.5) / size * CHAIN_CELLS
            a = (u + v) % 1.0
            b = (u - v) % 1.0
            on = min(a, 1 - a) < wire / 2 or min(b, 1 - b) < wire / 2
            shade = 0.5 + 0.1 * ((i * 7 + j * 13) % 5) / 5
            pixels += [shade, shade, shade * 1.02, 1.0 if on else 0.0]
    image.pixels = pixels
    image.pack()
    m = bpy.data.materials.new("chain link")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Metallic"].default_value = 0.8
    bsdf.inputs["Roughness"].default_value = 0.5
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    tex.interpolation = "Closest"
    links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
    if hasattr(m, "surface_render_method"):
        m.surface_render_method = "DITHERED"
    if hasattr(m, "blend_method"):
        m.blend_method = "CLIP"
    MATERIALS["chain link"] = m
    return m


def palette():
    return {
        "concrete": material("concrete", (0.52, 0.51, 0.48), rough=0.9, grime=0.35),
        "dark concrete": material("dark concrete", (0.33, 0.32, 0.30), rough=0.95, grime=0.3),
        "soil": material("soil", (0.12, 0.09, 0.06), rough=1.0, grime=0.2),
        "gunmetal": material("gunmetal", (0.18, 0.19, 0.20), rough=0.45, metal=0.7, grime=0.25),
        "galvanised": material("galvanised", (0.45, 0.46, 0.46), rough=0.5, metal=0.8, grime=0.2),
        "rubber": material("rubber", (0.03, 0.03, 0.03), rough=0.85, grime=0.1),
        "plastic": material("plastic", (0.06, 0.06, 0.065), rough=0.6, grime=0.15),
        "glass": material("glass", (0.03, 0.04, 0.05), rough=0.08, metal=0.2, grime=0.05),
        "chrome": material("rim", (0.55, 0.56, 0.57), rough=0.3, metal=1.0, grime=0.15),
        "head lamp": material("head lamp", (0.9, 0.88, 0.8), rough=0.2, emit=((1.0, 0.95, 0.85), 2.0), grime=0),
        "tail lamp": material("tail lamp", (0.5, 0.02, 0.02), rough=0.3, emit=((1.0, 0.05, 0.02), 1.0), grime=0),
        "lamp glow": material("lamp glow", (1.0, 0.9, 0.7), rough=0.3, emit=((1.0, 0.82, 0.55), 6.0), grime=0),
        "safety yellow": material("safety yellow", (0.75, 0.55, 0.05), rough=0.7, grime=0.35),
        "bark": material("bark", (0.16, 0.12, 0.09), rough=0.95, grime=0.2),
        "leaves": material("leaves", (0.13, 0.22, 0.07), rough=0.8, grime=0.25),
        "figure": material("figure", (0.7, 0.7, 0.72), rough=0.7, grime=0),
        "ground": material("ground", (0.36, 0.36, 0.35), rough=0.95, grime=0.3),
    }


# Muted paints for vehicles and containers.
CAR_PAINTS = [
    ("off-white", (0.62, 0.62, 0.60)),
    ("gunmetal", (0.17, 0.18, 0.19)),
    ("navy", (0.05, 0.08, 0.16)),
    ("maroon", (0.25, 0.04, 0.05)),
    ("olive", (0.20, 0.22, 0.12)),
    ("sand", (0.48, 0.42, 0.30)),
]
CONTAINER_PAINTS = [
    ("rust", (0.38, 0.12, 0.06)),
    ("blue", (0.07, 0.17, 0.33)),
    ("green", (0.10, 0.24, 0.15)),
    ("grey", (0.38, 0.39, 0.38)),
]


def paint(name, colour, metal=0.3, rough=0.45):
    return material("paint " + name, colour, rough=rough, metal=metal, grime=0.2)


# ---------------------------------------------------------------- geometry


UV = "UVMap"


def new_bm():
    """A bmesh with the one UV map every prop's parts share by name."""
    bm = bmesh.new()
    bm.loops.layers.uv.new(UV)
    return bm


def link(obj):
    bpy.context.scene.collection.objects.link(obj)
    return obj


def mesh_object(name, bm, mats):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for m in mats:
        me.materials.append(m)
    return link(bpy.data.objects.new(name, me))


def box(name, size, at, mat, bevel=0.0, segments=2):
    bm = new_bm()
    bmesh.ops.create_cube(bm, size=1.0, calc_uvs=True)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(at), verts=bm.verts)
    obj = mesh_object(name, bm, [mat])
    if bevel > 0:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segments
        mod.limit_method = "ANGLE"
    return obj


def cylinder(name, radius, depth, at, mat, axis="Z", segments=16, radius2=None, cap=True):
    bm = new_bm()
    bmesh.ops.create_cone(
        bm,
        calc_uvs=True,
        cap_ends=cap,
        segments=segments,
        radius1=radius,
        radius2=radius if radius2 is None else radius2,
        depth=depth,
    )
    if axis == "X":
        bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=_rot("Y", 90))
    elif axis == "Y":
        bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=_rot("X", 90))
    bmesh.ops.translate(bm, vec=Vector(at), verts=bm.verts)
    return mesh_object(name, bm, [mat])


def _rot(axis, degrees):
    from mathutils import Matrix

    return Matrix.Rotation(math.radians(degrees), 3, axis)


def prism(name, profile, width, mats, y=0.0, bevel=0.0, segments=2, inset=None):
    """A side profile (`[(x, z), ...]`, anticlockwise seen from -Y) extruded
    `width` across Y about `y`. `inset` insets the two sides and the faces
    listed by profile edge index, giving the inner faces material 1 (glass)."""
    bm = new_bm()
    near = [bm.verts.new((x, y - width / 2, z)) for x, z in profile]
    far = [bm.verts.new((x, y + width / 2, z)) for x, z in profile]
    n = len(profile)
    side_a = bm.faces.new(near[::-1])
    side_b = bm.faces.new(far)
    ring = []
    for i in range(n):
        j = (i + 1) % n
        ring.append(bm.faces.new((near[i], near[j], far[j], far[i])))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if inset is not None:
        thickness, edges = inset
        targets = [side_a, side_b] + [ring[i] for i in edges]
        bmesh.ops.inset_individual(bm, faces=targets, thickness=thickness, depth=-0.012)
        for f in targets:
            f.material_index = 1
    obj = mesh_object(name, bm, mats)
    if bevel > 0:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segments
        mod.limit_method = "ANGLE"
    return obj


def subtract(target, cutters):
    for c in cutters:
        mod = target.modifiers.new("cut", "BOOLEAN")
        mod.operation = "DIFFERENCE"
        mod.object = c
        mod.solver = "EXACT"
    apply_all(target)
    for c in cutters:
        bpy.data.objects.remove(c)


def apply_all(obj):
    bpy.context.view_layer.objects.active = obj
    for mod in list(obj.modifiers):
        bpy.ops.object.modifier_apply(modifier=mod.name)


def join(parts, name):
    """Apply every part's modifiers and join them into one object."""
    for p in parts:
        apply_all(p)
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name
    obj.data.name = name
    return obj


def wheel(name, at, radius, width, mats):
    """A tyre and a flat turbine hub: a dark disc, a bright cap."""
    tyre = cylinder(name + " tyre", radius, width, at, mats["rubber"], axis="Y", segments=16)
    bev = tyre.modifiers.new("bevel", "BEVEL")
    bev.width = radius * 0.15
    bev.segments = 1
    out = 1 if at[1] > 0 else -1
    face = at[1] + out * (width / 2 + 0.004)
    hub = cylinder(name + " hub", radius * 0.7, 0.02, (at[0], face, at[2]), mats["gunmetal"], axis="Y", segments=8)
    cap = cylinder(name + " cap", radius * 0.28, 0.03, (at[0], face + out * 0.01, at[2]), mats["chrome"], axis="Y", segments=8)
    return [tyre, hub, cap]


def pinch(obj, x0, x1, factor):
    """Narrow `obj` toward +X: past `x0` its width falls linearly to
    `factor` of itself at `x1`, the faceted nose of a wedge."""
    for v in obj.data.vertices:
        t = min(max((v.co.x - x0) / (x1 - x0), 0.0), 1.0)
        v.co.y *= 1.0 - (1.0 - factor) * t


def light_bar(name, at, length, mat, height=0.045):
    return box(name, (0.03, length, height), at, mat)


# ---------------------------------------------------------------- the props


# The wedge car's side profile: a low pointed nose rising to a high
# chopped tail, and its canopy.
WEDGE = [(-2.30, 0.30), (2.10, 0.30), (2.42, 0.42), (2.36, 0.55), (1.00, 0.86),
         (-1.90, 0.96), (-2.30, 0.92)]
CANOPY = [(1.00, 0.86), (-0.15, 1.30), (-1.35, 1.33), (-2.00, 0.96)]


def wedge_body(mats, body_paint, trim, width, front_bar, rear_bar):
    """The wedge cars' shared body: faceted (chamfered, not rounded), the
    nose pinched in plan, a two-tone sill, a side crease, quarter vents,
    full-width light bars, a canopy of narrow pillars."""
    body = prism("body", WEDGE, width, [body_paint], bevel=0.09, segments=1)
    pinch(body, 1.2, 2.42, 0.78)
    apply_all(body)
    canopy = prism(
        "canopy",
        CANOPY,
        width - 0.28,
        [body_paint, mats["glass"]],
        bevel=0.04,
        segments=1,
        inset=(0.06, [0, 2]),
    )
    pinch(canopy, 0.0, 1.0, 0.86)
    parts = [
        body,
        canopy,
        box("sill", (4.1, width + 0.02, 0.15), (-0.1, 0, 0.375), trim, bevel=0.03, segments=1),
        light_bar("front bar", (2.39, 0, 0.49), 1.25, front_bar),
        light_bar("rear bar", (-2.315, 0, 0.80), width - 0.25, rear_bar, height=0.06),
        cylinder("antenna", 0.008, 0.45, (-1.25, 0, 1.55), mats["gunmetal"], segments=6),
    ]
    for side in (-1, 1):
        parts.append(box("crease", (3.4, 0.03, 0.035), (-0.3, side * (width / 2 + 0.005), 0.72), body_paint))
        for k in range(3):
            parts.append(box("vent", (0.26, 0.03, 0.035), (-1.72, side * (width / 2 + 0.006), 0.62 + k * 0.07), mats["plastic"]))
        parts.append(box("mirror", (0.14, 0.12, 0.07), (0.85, side * (width / 2 - 0.16), 0.95), trim, bevel=0.02, segments=1))
    return parts


def car(mats, colour):
    """A wedge-bodied ground car, 4.7 m, as the Inner Sphere's 3060s build
    them: faceted, low, its rear wheels skirted by the body, light bars for
    lamps. The front is +X."""
    width = 1.9
    body_paint = paint(colour[0], colour[1])
    parts = wedge_body(mats, body_paint, mats["gunmetal"], width, mats["head lamp"], mats["tail lamp"])
    body = parts[0]
    # Only the front wheels show their arches; the rear are skirted.
    subtract(body, [cylinder("arch", 0.38, width + 0.2, (1.45, 0, 0.34), mats["rubber"], axis="Y", segments=16)])
    for side in (-1, 1):
        for x in (1.45, -1.45):
            parts += wheel("wheel", (x, side * (width / 2 - 0.13), 0.34), 0.34, 0.24, mats)
    return join(parts, "car")


def hover_car(mats, colour):
    """A parked hovercar, the wedge body on a lift skirt, resting on it with
    its fans off: two rear fan pods, cyan light bars."""
    width = 1.9
    body_paint = paint(colour[0], colour[1])
    hover_bar = material("hover bar", (0.6, 0.9, 1.0), rough=0.2, emit=((0.4, 0.85, 1.0), 2.5), grime=0)
    parts = wedge_body(mats, body_paint, mats["gunmetal"], width, hover_bar, mats["tail lamp"])
    parts.append(box("skirt", (4.55, width + 0.12, 0.30), (0.0, 0, 0.15), mats["rubber"], bevel=0.08, segments=1))
    for side in (-1, 1):
        y = side * (width / 2 - 0.2)
        parts.append(box("fan pod", (0.7, 0.42, 0.34), (-1.95, y, 1.12), mats["gunmetal"], bevel=0.05, segments=1))
        parts.append(cylinder("fan", 0.14, 0.04, (-2.31, y, 1.12), mats["plastic"], axis="X", segments=10))
    return join(parts, "hovercar")


def ground_car(mats, colour, name, body_profile, canopy_profile, width, wheels, radius,
               cut=(True, False), nose=(1.0, 0.85), tail_bar_z=0.80, front_bar_z=0.49):
    """A faceted ground car from its two side profiles: the body (pinched
    toward its nose in plan), the canopy (its windscreen and rear window
    the profile's edges 0 and 2), a two-tone sill, light bars, front and
    rear wheels at `wheels` (x), their arches cut where `cut` says."""
    body_paint = paint(colour[0], colour[1])
    nose_x = max(x for x, _ in body_profile)
    tail_x = min(x for x, _ in body_profile)
    body = prism("body", body_profile, width, [body_paint], bevel=0.08, segments=1)
    pinch(body, nose[0], nose_x, nose[1])
    apply_all(body)
    cutters = [
        cylinder("arch", radius + 0.04, width + 0.2, (x, 0, radius), mats["rubber"], axis="Y", segments=16)
        for x, keep in zip(wheels, cut)
        if keep
    ]
    if cutters:
        subtract(body, cutters)
    canopy = prism(
        "canopy",
        canopy_profile,
        width - 0.26,
        [body_paint, mats["glass"]],
        bevel=0.04,
        segments=1,
        inset=(0.06, [0, 2]),
    )
    sill_z = min(z for _, z in body_profile)
    parts = [
        body,
        canopy,
        box("sill", (nose_x - tail_x - 0.5, width + 0.02, 0.14), ((nose_x + tail_x) / 2 - 0.1, 0, sill_z + 0.07), mats["gunmetal"], bevel=0.03, segments=1),
        light_bar("front bar", (nose_x - 0.03, 0, front_bar_z), width * 0.62, mats["head lamp"]),
        light_bar("rear bar", (tail_x - 0.015, 0, tail_bar_z), width - 0.3, mats["tail lamp"], height=0.06),
    ]
    for side in (-1, 1):
        for x in wheels:
            parts += wheel("wheel", (x, side * (width / 2 - 0.13), radius), radius, 0.24, mats)
    return parts, body_paint


def compact(mats, colour):
    """A compact city car, 3.6 m: short and tall, its tail a near-upright
    hatch, the glasshouse one box."""
    parts, paint_ = ground_car(
        mats, colour, "compact",
        [(-1.78, 0.30), (1.62, 0.30), (1.84, 0.44), (1.80, 0.60), (1.10, 0.82), (-1.78, 0.90)],
        [(1.10, 0.82), (0.42, 1.45), (-1.52, 1.48), (-1.76, 0.90)],
        1.7, (1.2, -1.2), 0.3, cut=(True, True), nose=(1.0, 0.86), tail_bar_z=0.78, front_bar_z=0.52,
    )
    for side in (-1, 1):
        parts.append(box("mirror", (0.12, 0.1, 0.07), (0.95, side * 0.72, 0.9), mats["gunmetal"], bevel=0.02, segments=1))
    return join(parts, "compact")


def pickup(mats, colour):
    """A high-stance utility, 5.2 m: a faceted cab and an open bed behind
    it, a roll bar carrying a light bar over the cab's back, big wheels."""
    width = 2.0
    parts, paint_ = ground_car(
        mats, colour, "pickup",
        [(-2.60, 0.48), (2.22, 0.48), (2.55, 0.64), (2.50, 0.86), (1.30, 1.06), (-2.60, 1.08)],
        [(1.30, 1.06), (0.55, 1.72), (-0.55, 1.74), (-0.72, 1.07)],
        width, (1.62, -1.72), 0.42, cut=(True, True), nose=(1.4, 0.88), tail_bar_z=0.95, front_bar_z=0.70,
    )
    body = parts[0]
    subtract(body, [box("bed", (1.9, width - 0.2, 0.6), (-1.68, 0, 1.2), mats["rubber"])])
    parts.append(box("bed floor", (1.9, width - 0.2, 0.04), (-1.68, 0, 0.9), mats["gunmetal"]))
    for y in (-0.82, 0.82):
        parts.append(box("roll bar leg", (0.08, 0.08, 0.7), (-0.82, y, 1.42), mats["gunmetal"]))
    parts.append(box("roll bar", (0.08, 1.72, 0.08), (-0.82, 0, 1.78), mats["gunmetal"]))
    parts.append(light_bar("roll bar lamps", (-0.77, 0, 1.78), 1.2, mats["head lamp"], height=0.06))
    return join(parts, "pickup")


def executive(mats, colour):
    """An executive saloon, 5.2 m: long and low, a long hood, a notchback
    canopy, tail fins rising at the rear corners."""
    width = 1.95
    parts, paint_ = ground_car(
        mats, colour, "executive",
        [(-2.62, 0.30), (2.30, 0.30), (2.62, 0.42), (2.56, 0.56), (1.25, 0.80), (-1.60, 0.84), (-2.40, 0.96), (-2.62, 0.94)],
        [(0.95, 0.82), (0.05, 1.26), (-1.05, 1.28), (-1.62, 0.86)],
        width, (1.62, -1.62), 0.34, cut=(True, False), nose=(1.3, 0.8), tail_bar_z=0.82, front_bar_z=0.49,
    )
    for side in (-1, 1):
        fin = prism("fin", [(-2.6, 0.9), (-1.7, 0.86), (-2.55, 1.1)], 0.08, [paint_], y=side * (width / 2 - 0.06), bevel=0.01)
        parts.append(fin)
        parts.append(box("chrome strip", (3.6, 0.02, 0.03), (0.0, side * (width / 2 + 0.01), 0.62), mats["chrome"]))
    return join(parts, "executive")


def mpv(mats, colour):
    """A one-box people carrier, 4.7 m: a short nose into a long upright
    glasshouse, a sliding door's track, a roof rack."""
    width = 1.95
    parts, paint_ = ground_car(
        mats, colour, "mpv",
        [(-2.32, 0.32), (2.10, 0.32), (2.36, 0.50), (2.28, 0.74), (1.55, 0.95), (-2.32, 1.00)],
        [(1.55, 0.95), (0.65, 1.74), (-2.08, 1.80), (-2.30, 1.00)],
        width, (1.5, -1.5), 0.34, cut=(True, True), nose=(1.4, 0.9), tail_bar_z=0.92, front_bar_z=0.55,
    )
    for side in (-1, 1):
        parts.append(box("door track", (1.4, 0.02, 0.03), (-0.6, side * (width / 2 + 0.005), 0.98), mats["gunmetal"]))
        parts.append(box("rail", (2.2, 0.05, 0.05), (-0.75, side * 0.7, 1.86), mats["gunmetal"]))
    for x in (-1.5, 0.0):
        parts.append(box("cross bar", (0.05, 1.45, 0.04), (x, 0, 1.9), mats["gunmetal"]))
    return join(parts, "mpv")


def van(mats, colour):
    """A cab-forward cargo hauler, 6.5 m: a faceted cab with a raked split
    windscreen under a visor brow and its light bar, a ribbed cargo box
    with a hazard stripe, tandem rear axles under skirts, amber roof
    markers. The front is +X."""
    cab_paint = paint(colour[0], colour[1])
    box_paint = paint("hauler box", (0.55, 0.55, 0.53), metal=0.2, rough=0.55)
    hazard = material("hazard", (0.7, 0.28, 0.03), rough=0.6, grime=0.3)
    amber = material("amber lamp", (0.9, 0.5, 0.05), rough=0.3, emit=((1.0, 0.55, 0.05), 2.0), grime=0)
    width = 2.3
    cab = prism(
        "cab",
        [(1.5, 0.6), (3.2, 0.6), (3.32, 1.2), (3.05, 1.35), (2.70, 2.35), (2.55, 2.62), (1.5, 2.62)],
        width,
        [cab_paint, mats["glass"]],
        bevel=0.07,
        segments=1,
        inset=(0.08, [3]),
    )
    pinch(cab, 2.6, 3.32, 0.88)
    parts = [
        box("chassis", (6.0, 1.0, 0.25), (0.1, 0, 0.62), mats["gunmetal"]),
        cab,
        tilted(box("windscreen pillar", (0.05, 0.08, 1.04), (2.894, 0, 1.857), cab_paint), -19.3),
        box("brow", (0.5, width + 0.04, 0.12), (2.62, 0, 2.66), mats["gunmetal"], bevel=0.03, segments=1),
        light_bar("brow bar", (2.885, 0, 2.565), 1.9, mats["head lamp"], height=0.05),
        box("cargo", (4.5, width + 0.1, 2.6), (-0.85, 0, 2.0), box_paint, bevel=0.06, segments=1),
        box("stripe", (4.52, width + 0.12, 0.18), (-0.85, 0, 1.05), hazard),
        box("roll door", (0.04, width - 0.1, 2.3), (-3.11, 0, 1.95), mats["galvanised"]),
        light_bar("rear bar", (-3.115, 0, 0.95), width - 0.3, mats["tail lamp"], height=0.06),
        box("bumper", (0.2, width + 0.04, 0.3), (3.3, 0, 0.62), mats["gunmetal"], bevel=0.04, segments=1),
    ]
    for side in (-1, 1):
        y = side * (width / 2 + 0.07)
        for k in range(8):
            parts.append(box("rib", (0.07, 0.03, 2.45), (-2.85 + k * 0.57, y, 2.0), mats["galvanised"]))
        parts.append(box("head slit", (0.03, 0.42, 0.07), (3.33, side * 0.72, 0.95), mats["head lamp"]))
        parts.append(box("marker", (0.1, 0.1, 0.06), (-3.0, side * (width / 2 - 0.05), 3.33), amber))
        parts.append(box("marker", (0.1, 0.1, 0.06), (1.5, side * (width / 2 - 0.05), 3.33), amber))
        parts.append(box("skirt", (2.1, 0.05, 0.42), (-1.65, side * (width / 2 + 0.03), 0.78), mats["gunmetal"], bevel=0.02, segments=1))
        parts.append(box("mirror arm", (0.05, 0.28, 0.05), (2.75, side * (width / 2 + 0.14), 2.15), mats["gunmetal"]))
        parts.append(box("mirror", (0.07, 0.07, 0.34), (2.75, side * (width / 2 + 0.28), 2.08), mats["plastic"]))
        parts += wheel("front wheel", (2.35, side * (width / 2 - 0.22), 0.43), 0.43, 0.28, mats)
        for x in (-1.2, -2.1):
            parts += wheel("rear wheel", (x, side * (width / 2 - 0.22), 0.43), 0.43, 0.28, mats)
    return join(parts, "van")


def lamp(mats):
    """A single-arm street lamp, 9 m: a square concrete footing, a tapered
    galvanised pole, a long arm out over the road, a slim head whose lens
    glows (its own material, for the night)."""
    parts = [
        box("footing", (0.5, 0.5, 0.25), (0, 0, 0.125), mats["concrete"], bevel=0.02),
        cylinder("base", 0.13, 0.6, (0, 0, 0.55), mats["galvanised"], segments=12),
        cylinder("pole", 0.10, 8.4, (0, 0, 4.45), mats["galvanised"], segments=12, radius2=0.06),
    ]
    # The arm: up and out toward +X, slightly rising.
    arm_length = 2.3
    arm = cylinder("arm", 0.045, arm_length, (0, 0, 0), mats["galvanised"], axis="X", segments=8)
    arm.rotation_euler = (0, math.radians(-6), 0)
    arm.location = (arm_length / 2 - 0.05, 0, 8.45)
    bpy.context.view_layer.update()
    arm.data.transform(arm.matrix_world)
    arm.matrix_world.identity()
    parts.append(arm)
    head_x = arm_length - 0.1
    parts.append(box("head", (0.75, 0.32, 0.14), (head_x, 0, 8.62), mats["gunmetal"], bevel=0.04))
    parts.append(box("lens", (0.6, 0.24, 0.02), (head_x, 0, 8.54), mats["lamp glow"]))
    return join(parts, "lamp")


def tree(mats, seed=3):
    """A street tree in a square concrete planter: a 1.6 m planter, soil, a
    trunk with a fork, a broadleaf crown of displaced blobs."""
    rng = random.Random(seed)
    parts = [
        box("planter", (1.6, 1.6, 0.5), (0, 0, 0.25), mats["concrete"], bevel=0.03),
        box("soil", (1.42, 1.42, 0.04), (0, 0, 0.49), mats["soil"]),
        cylinder("trunk", 0.12, 3.2, (0, 0, 2.0), mats["bark"], segments=10, radius2=0.08),
    ]
    for k in range(3):
        a = k * 2.1 + rng.uniform(-0.3, 0.3)
        limb = cylinder("limb", 0.06, 1.6, (0, 0, 0), mats["bark"], segments=8, radius2=0.03)
        limb.rotation_euler = (math.radians(30) * math.cos(a), math.radians(30) * math.sin(a), 0)
        limb.location = (0.3 * math.sin(a), -0.3 * math.cos(a), 3.9)
        bpy.context.view_layer.update()
        limb.data.transform(limb.matrix_world)
        limb.matrix_world.identity()
        parts.append(limb)
    tex = bpy.data.textures.get("crown") or bpy.data.textures.new("crown", "CLOUDS")
    tex.noise_scale = 0.6
    for k in range(7):
        bm = new_bm()
        r = rng.uniform(0.9, 1.4)
        bmesh.ops.create_icosphere(bm, subdivisions=2, radius=r, calc_uvs=True)
        a = rng.uniform(0, math.tau)
        d = rng.uniform(0.2, 1.0) if k else 0.0
        z = rng.uniform(4.4, 5.6) if k else 5.0
        bmesh.ops.translate(bm, vec=Vector((d * math.cos(a), d * math.sin(a), z)), verts=bm.verts)
        blob = mesh_object("crown", bm, [mats["leaves"]])
        disp = blob.modifiers.new("lumpy", "DISPLACE")
        disp.texture = tex
        disp.strength = 0.35
        disp.mid_level = 0.5
        for poly in blob.data.polygons:
            poly.use_smooth = True
        parts.append(blob)
    return join(parts, "tree")


def fence(mats):
    """A 3 m panel of a compound's chain-link fence, 2.4 m: two posts, a
    top rail, the mesh as a cut-out sheet. The run is along +X."""
    parts = []
    for x in (-1.5, 1.5):
        parts.append(cylinder("post", 0.04, 2.5, (x, 0, 1.25), mats["galvanised"], segments=8))
    parts.append(cylinder("top rail", 0.025, 3.0, (0, 0, 2.38), mats["galvanised"], axis="X", segments=8))
    parts.append(cylinder("bottom wire", 0.008, 3.0, (0, 0, 0.06), mats["galvanised"], axis="X", segments=6))
    bm = new_bm()
    vs = [bm.verts.new(v) for v in [(-1.5, 0, 0.05), (1.5, 0, 0.05), (1.5, 0, 2.36), (-1.5, 0, 2.36)]]
    face = bm.faces.new(vs)
    uv = bm.loops.layers.uv[UV]
    for loop, coord in zip(face.loops, [(0, 0), (3.0, 0), (3.0, 2.31), (0, 2.31)]):
        loop[uv].uv = coord
    sheet = mesh_object("mesh", bm, [chain_link()])
    parts.append(sheet)
    return join(parts, "fence")


def container(mats, colour):
    """A 20 ft ISO shipping container, 6.06 m by 2.44 by 2.59: corrugated
    long sides, corner posts and castings, top and bottom rails, the doors at
    -X with their locking bars."""
    l, w, h = 6.06, 2.44, 2.59
    steel = paint("container " + colour[0], colour[1], metal=0.4, rough=0.6)
    parts = []
    # The corrugated long sides: a trapezoid wave along X, extruded in Z.
    pitch, depth = 0.278, 0.035
    for side in (-1, 1):
        bm = new_bm()
        xs = []
        x = -l / 2 + 0.12
        while x < l / 2 - 0.12 - 1e-6:
            xs += [(x, 0.0), (x + pitch * 0.2, depth), (x + pitch * 0.5, depth), (x + pitch * 0.7, 0.0)]
            x += pitch
        xs.append((l / 2 - 0.12, 0.0))
        low = [bm.verts.new((px, side * (w / 2 - 0.04 + side * py * 0 + py * side), 0.12)) for px, py in xs]
        high = [bm.verts.new((v.co.x, v.co.y, h - 0.12)) for v in low]
        for i in range(len(low) - 1):
            bm.faces.new((low[i], low[i + 1], high[i + 1], high[i]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        parts.append(mesh_object("side", bm, [steel]))
    parts.append(box("roof", (l - 0.1, w - 0.1, 0.04), (0, 0, h - 0.06), steel))
    parts.append(box("front wall", (0.06, w - 0.1, h - 0.2), (l / 2 - 0.08, 0, h / 2), steel))
    parts.append(box("doors", (0.05, w - 0.12, h - 0.24), (-l / 2 + 0.06, 0, h / 2), steel))
    parts.append(box("door seam", (0.06, 0.02, h - 0.3), (-l / 2 + 0.05, 0, h / 2), mats["gunmetal"]))
    for dy in (-0.85, -0.35, 0.35, 0.85):
        parts.append(cylinder("lock bar", 0.018, h - 0.4, (-l / 2 + 0.02, dy, h / 2), mats["galvanised"], segments=6))
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(box("post", (0.16, 0.16, h), (sx * (l / 2 - 0.08), sy * (w / 2 - 0.08), h / 2), steel))
            for z in (0.06, h - 0.06):
                parts.append(box("casting", (0.18, 0.18, 0.12), (sx * (l / 2 - 0.09), sy * (w / 2 - 0.09), z), mats["gunmetal"]))
    for sy in (-1, 1):
        for z in (0.08, h - 0.08):
            parts.append(box("rail", (l - 0.3, 0.12, 0.16), (0, sy * (w / 2 - 0.06), z), steel))
    return join(parts, "container")


def wheel_stop(mats):
    """A parking bay's concrete wheel stop, 1.8 m: a chamfered bar, its ends
    painted safety yellow."""
    bar = prism(
        "bar",
        [(-0.09, 0.0), (0.09, 0.0), (0.06, 0.11), (-0.06, 0.11)],
        1.8,
        [mats["concrete"]],
        bevel=0.01,
    )
    parts = [bar]
    for y in (-0.82, 0.82):
        parts.append(box("paint", (0.19, 0.16, 0.115), (0, y, 0.057), mats["safety yellow"]))
    return join(parts, "wheel stop")


def tilted(obj, degrees_about_y):
    """Turn `obj` round Y about its geometry's centre (a part's origin is
    the world's, its vertices placed) and bake it into the mesh."""
    from mathutils import Matrix

    vs = [v.co for v in obj.data.vertices]
    centre = sum(vs, Vector()) / len(vs)
    obj.data.transform(Matrix.Translation(-centre))
    obj.data.transform(Matrix.Rotation(math.radians(degrees_about_y), 4, "Y"))
    obj.data.transform(Matrix.Translation(centre))
    return obj


def more_materials():
    return {
        "cast red": material("cast red", (0.36, 0.06, 0.04), rough=0.6, metal=0.3, grime=0.35),
        "municipal green": material("municipal green", (0.07, 0.13, 0.10), rough=0.5, metal=0.4, grime=0.3),
        "olive": material("olive drab", (0.16, 0.17, 0.09), rough=0.7, metal=0.2, grime=0.35),
        "canvas": material("canvas", (0.22, 0.22, 0.13), rough=0.95, grime=0.3),
        "wood": material("wood", (0.33, 0.22, 0.12), rough=0.85, grime=0.3),
        "water": material("water", (0.04, 0.07, 0.08), rough=0.05, metal=0.1, grime=0),
        "sign blue": material("sign blue", (0.04, 0.12, 0.30), rough=0.4, grime=0.15),
        "sign white": material("sign white", (0.75, 0.75, 0.72), rough=0.4, grime=0.15),
        "pipe yellow": material("pipe yellow", (0.62, 0.45, 0.06), rough=0.5, metal=0.3, grime=0.3),
        "sandbag": material("sandbag", (0.36, 0.31, 0.20), rough=1.0, grime=0.35),
        "tank white": material("tank white", (0.6, 0.6, 0.58), rough=0.5, metal=0.3, grime=0.35),
        "cabin": material("cabin", (0.42, 0.44, 0.40), rough=0.6, metal=0.3, grime=0.3),
        "shrub": material("shrub", (0.10, 0.17, 0.06), rough=0.85, grime=0.2),
    }


# ---- street furniture


def hydrant(mats, more):
    """A squat cast-iron hydrant, 0.75 m: a flanged foot, a barrel, a domed
    bonnet with its operating nut, two hose outlets and a pumper outlet."""
    red = more["cast red"]
    parts = [
        cylinder("flange", 0.2, 0.06, (0, 0, 0.03), mats["gunmetal"], segments=12),
        cylinder("barrel", 0.14, 0.52, (0, 0, 0.32), red, segments=12),
        cylinder("collar", 0.17, 0.05, (0, 0, 0.6), red, segments=12),
        cylinder("bonnet", 0.15, 0.1, (0, 0, 0.67), red, segments=12, radius2=0.07),
        cylinder("nut", 0.035, 0.06, (0, 0, 0.75), mats["gunmetal"], segments=5),
        cylinder("pumper", 0.07, 0.14, (0.17, 0, 0.42), red, axis="X", segments=10),
    ]
    for side in (-1, 1):
        parts.append(cylinder("outlet", 0.045, 0.12, (0, side * 0.17, 0.45), red, axis="Y", segments=8))
    return join(parts, "hydrant")


def bin_(mats, more):
    """A municipal waste bin, 1.0 m: a faceted steel body on a concrete
    pad, a hooded mouth on its front, a pitched lid."""
    green = more["municipal green"]
    parts = [
        box("pad", (0.7, 0.7, 0.08), (0, 0, 0.04), mats["concrete"], bevel=0.01),
        box("body", (0.55, 0.55, 0.8), (0, 0, 0.48), green, bevel=0.06, segments=1),
        box("mouth", (0.03, 0.36, 0.16), (0.28, 0, 0.75), mats["plastic"]),
        box("hood", (0.1, 0.44, 0.04), (0.3, 0, 0.85), green, bevel=0.01),
    ]
    lid = prism("lid", [(-0.3, 0.88), (0.3, 0.88), (0.0, 1.0)], 0.6, [green], bevel=0.01)
    parts.append(lid)
    return join(parts, "bin")


def bench(mats, more):
    """A heavy bench, 2.0 m: two concrete cheeks, a slatted steel seat and
    back. It faces +X."""
    parts = []
    for y in (-0.85, 0.85):
        parts.append(prism("cheek", [(-0.3, 0.0), (0.28, 0.0), (0.24, 0.42), (-0.28, 0.42), (-0.32, 0.85)], 0.14, [mats["concrete"]], y=y, bevel=0.015))
    for k in range(4):
        parts.append(box("slat", (0.1, 1.95, 0.035), (0.2 - k * 0.13, 0, 0.44), mats["gunmetal"], bevel=0.008))
    for k in range(3):
        slat = box("back slat", (0.035, 1.95, 0.09), (-0.28, 0, 0.56 + k * 0.11), mats["gunmetal"], bevel=0.008)
        parts.append(tilted(slat, -12))
    return join(parts, "bench")


def planter(mats, more, seed=5):
    """A low concrete planter, 1.4 m square, of shrubs."""
    rng = random.Random(seed)
    parts = [
        box("planter", (1.4, 1.4, 0.55), (0, 0, 0.275), mats["concrete"], bevel=0.03),
        box("soil", (1.24, 1.24, 0.03), (0, 0, 0.54), mats["soil"]),
    ]
    for k in range(5):
        bm = new_bm()
        bmesh.ops.create_icosphere(bm, subdivisions=2, radius=rng.uniform(0.25, 0.38), calc_uvs=True)
        at = Vector((rng.uniform(-0.38, 0.38), rng.uniform(-0.38, 0.38), 0.72))
        bmesh.ops.translate(bm, vec=at, verts=bm.verts)
        shrub = mesh_object("shrub", bm, [more["shrub"]])
        disp = shrub.modifiers.new("lumpy", "DISPLACE")
        disp.texture = bpy.data.textures.get("crown") or bpy.data.textures.new("crown", "CLOUDS")
        disp.strength = 0.12
        for poly in shrub.data.polygons:
            poly.use_smooth = True
        parts.append(shrub)
    return join(parts, "planter")


def bollard(mats, more):
    """A steel bollard, 1.0 m: a capped post with a reflective band."""
    parts = [
        cylinder("post", 0.1, 0.92, (0, 0, 0.46), mats["gunmetal"], segments=10),
        cylinder("cap", 0.1, 0.08, (0, 0, 0.96), mats["gunmetal"], segments=10, radius2=0.06),
        cylinder("band", 0.103, 0.08, (0, 0, 0.78), mats["safety yellow"], segments=10),
    ]
    return join(parts, "bollard")


def sign(mats, more):
    """A junction's sign post, 3.4 m: a square post, a blue directional
    panel facing +X, a street-name blade on top."""
    parts = [
        box("post", (0.08, 0.08, 3.3), (0, 0, 1.65), mats["galvanised"]),
        box("panel", (0.03, 0.9, 0.6), (0.06, 0, 2.5), more["sign blue"], bevel=0.01),
        box("panel face", (0.005, 0.8, 0.12), (0.077, 0, 2.6), more["sign white"]),
        box("panel face", (0.005, 0.6, 0.08), (0.077, 0, 2.38), more["sign white"]),
        box("blade", (0.9, 0.025, 0.16), (0.3, 0, 3.22), more["sign white"], bevel=0.005),
    ]
    return join(parts, "sign")


# ---- compounds


def tank(mats, more):
    """A storage tank, 4.4 m across and 5 m tall: a faceted shell on a
    ring footing, a shallow cone roof, a caged ladder, an outlet pipe."""
    shell = more["tank white"]
    parts = [
        cylinder("footing", 2.35, 0.3, (0, 0, 0.15), mats["concrete"], segments=16),
        cylinder("shell", 2.2, 4.4, (0, 0, 2.5), shell, segments=16),
        cylinder("roof", 2.25, 0.5, (0, 0, 4.95), shell, segments=16, radius2=0.3),
        cylinder("band", 2.21, 0.12, (0, 0, 1.6), mats["gunmetal"], segments=16),
        cylinder("band", 2.21, 0.12, (0, 0, 3.4), mats["gunmetal"], segments=16),
        cylinder("outlet", 0.15, 1.4, (2.7, 0, 0.6), more["pipe yellow"], axis="X", segments=10),
    ]
    for y in (-0.25, 0.25):
        parts.append(box("ladder rail", (0.05, 0.05, 4.8), (2.32, y, 2.7), mats["galvanised"]))
    for k in range(15):
        parts.append(box("rung", (0.03, 0.5, 0.03), (2.32, 0, 0.5 + k * 0.3), mats["galvanised"]))
    for k in range(6):
        parts.append(box("cage", (0.03, 0.03, 3.0), (2.62, -0.3 + k * 0.12, 3.4), mats["galvanised"]))
    return join(parts, "tank")


def pipe_rack(mats, more):
    """A pipe rack, 6 m long and 3.2 m tall: two steel H-frames carrying
    four pipes along +X, two yellow, two grey."""
    parts = []
    for x in (-2.6, 2.6):
        for y in (-0.9, 0.9):
            parts.append(box("leg", (0.18, 0.18, 3.2), (x, y, 1.6), mats["gunmetal"]))
        for z in (1.9, 3.1):
            parts.append(box("beam", (0.18, 2.0, 0.18), (x, 0, z), mats["gunmetal"]))
    for k, (y, z, r, mat) in enumerate([
        (-0.55, 2.2, 0.22, more["pipe yellow"]),
        (0.0, 2.15, 0.17, mats["galvanised"]),
        (0.5, 2.2, 0.22, more["pipe yellow"]),
        (0.0, 3.35, 0.14, mats["galvanised"]),
    ]):
        parts.append(cylinder("pipe", r, 6.2, (0, y, z), mat, axis="X", segments=12))
    return join(parts, "pipe-rack")


def crate(mats, more):
    """A stack of shipping crates, 2.4 m: two slatted wooden crates side by
    side and one on top."""
    wood = more["wood"]
    parts = []
    for at in [(-0.62, 0, 0.6), (0.62, 0, 0.6), (0.0, 0.05, 1.8)]:
        x, y, z = at
        parts.append(box("crate", (1.2, 1.1, 1.18), (x, y, z), wood, bevel=0.02, segments=1))
        for dz in (-0.45, 0.0, 0.45):
            parts.append(box("slat", (1.23, 1.13, 0.1), (x, y, z + dz), more["wood"]))
        for dx in (-0.55, 0.55):
            parts.append(box("post", (0.1, 1.14, 1.2), (x + dx, y, z), wood))
    return join(parts, "crate")


def cabin(mats, more):
    """A prefab site cabin, 6 m by 2.4 by 2.7: ribbed steel walls, a door
    and a window on its front (+X), an air conditioner, steps."""
    steel = more["cabin"]
    parts = [
        box("skids", (6.0, 2.3, 0.15), (0, 0, 0.075), mats["gunmetal"]),
        box("body", (5.9, 2.4, 2.5), (0, 0, 1.4), steel, bevel=0.04, segments=1),
        box("roof", (6.05, 2.55, 0.12), (0, 0, 2.71), mats["gunmetal"], bevel=0.02),
        # Its front is the long side at -Y, which the quarter turn below
        # brings round to +X.
        box("door", (0.9, 0.04, 2.0), (1.6, -1.21, 1.15), mats["gunmetal"]),
        box("window", (1.4, 0.04, 0.9), (-0.6, -1.21, 1.6), mats["glass"]),
        box("ac", (0.7, 0.45, 0.5), (-1.9, -1.42, 2.2), mats["galvanised"], bevel=0.02),
        box("step", (1.0, 0.6, 0.18), (1.6, -1.55, 0.25), mats["galvanised"]),
        box("step", (1.0, 0.35, 0.18), (1.6, -1.42, 0.43), mats["galvanised"]),
    ]
    for k in range(9):
        parts.append(box("rib", (0.05, 2.42, 2.4), (-2.6 + k * 0.65, 0, 1.4), steel))
    whole = join(parts, "cabin")
    from mathutils import Matrix

    whole.data.transform(Matrix.Rotation(math.radians(90), 4, "Z"))
    return whole


# ---- checkpoints


JERSEY = [(-0.30, 0.0), (0.30, 0.0), (0.30, 0.08), (0.16, 0.33), (0.08, 0.81), (-0.08, 0.81), (-0.16, 0.33), (-0.30, 0.08)]


def barrier(mats, more):
    """A 4 m concrete jersey barrier, 0.81 m tall, running along +X: its
    profile extruded, lifting slots near its ends."""
    bar = prism("barrier", JERSEY, 4.0, [mats["concrete"]], bevel=0.01)
    from mathutils import Matrix

    bar.data.transform(Matrix.Rotation(math.radians(90), 4, "Z"))
    parts = [bar]
    for x in (-1.4, 1.4):
        parts.append(box("slot", (0.3, 0.62, 0.1), (x, 0, 0.05), mats["dark concrete"]))
    return join(parts, "barrier")


def sandbags(mats, more, seed=9):
    """A sandbag wall, 3 m along +X and 0.85 m tall: five courses of plump
    bags, staggered, the wall stepping in as it rises."""
    rng = random.Random(seed)
    parts = []
    for course in range(5):
        offset = 0.3 if course % 2 else 0.0
        for k in range(5):
            x = -1.2 + k * 0.6 + offset
            if x > 1.3:
                continue
            bag = box(
                "bag",
                (0.6, 0.42 - course * 0.02, 0.19),
                (x + rng.uniform(-0.03, 0.03), rng.uniform(-0.02, 0.02) - course * 0.02, 0.1 + course * 0.17),
                more["sandbag"],
                bevel=0.07,
                segments=1,
            )
            parts.append(bag)
    return join(parts, "sandbags")


def truck(mats, more):
    """A Federated Commonwealth army truck, 7.6 m: an armoured faceted cab
    with slit windows, a canvas-covered bed on hoops, six wheels, olive
    drab. The front is +X."""
    olive = more["olive"]
    width = 2.5
    cab = prism(
        "cab",
        [(1.9, 0.9), (3.6, 0.9), (3.75, 1.5), (3.35, 1.75), (3.1, 2.7), (1.9, 2.75)],
        width,
        [olive, mats["glass"]],
        bevel=0.08,
        segments=1,
        inset=(0.18, [3]),
    )
    pinch(cab, 3.0, 3.75, 0.86)
    parts = [
        box("chassis", (7.2, 1.1, 0.35), (0.1, 0, 0.85), mats["gunmetal"]),
        cab,
        box("bumper", (0.3, width + 0.1, 0.35), (3.8, 0, 0.8), mats["gunmetal"], bevel=0.04, segments=1),
        box("bed", (4.9, width, 0.5), (-1.25, 0, 1.25), olive, bevel=0.04, segments=1),
        prism("cover", [(-3.65, 1.5), (1.1, 1.5), (1.1, 2.9), (0.9, 3.2), (-3.45, 3.2), (-3.65, 2.9)], width - 0.04, [more["canvas"]], bevel=0.05, segments=2),
        light_bar("head bar", (3.955, 0, 1.2), 1.4, mats["head lamp"], height=0.05),
        box("spare", (0.3, 0.9, 0.9), (1.7, 0, 2.2), mats["rubber"], bevel=0.1, segments=2),
    ]
    for side in (-1, 1):
        parts.append(box("armour plate", (1.2, 0.05, 0.6), (2.6, side * (width / 2 + 0.03), 1.4), mats["gunmetal"], bevel=0.02, segments=1))
        for k in range(4):
            parts.append(box("hoop", (0.06, 0.04, 1.6), (-3.2 + k * 1.4, side * (width / 2 - 0.0), 2.4), mats["gunmetal"]))
        for x in (2.7, -1.3, -2.6):
            parts += wheel("wheel", (x, side * (width / 2 - 0.28), 0.55), 0.55, 0.42, mats)
    return join(parts, "truck")


def tent(mats, more):
    """A military field tent, 5 m by 4 by 2.7: a ridge tent's five-sided
    section along +X, door flap at its front."""
    canvas = more["canvas"]
    body = prism("tent", [(-2.0, 0.0), (2.0, 0.0), (2.0, 1.5), (0.0, 2.7), (-2.0, 1.5)], 5.0, [canvas], bevel=0.04, segments=2)
    from mathutils import Matrix

    body.data.transform(Matrix.Rotation(math.radians(90), 4, "Z"))
    parts = [
        body,
        box("door", (0.03, 1.3, 1.8), (2.51, 0, 0.9), more["olive"]),
    ]
    for y in (-2.3, 2.3):
        for x in (-2.6, 2.6):
            parts.append(cylinder("stake", 0.02, 0.4, (x, y, 0.2), mats["gunmetal"], segments=6))
    return join(parts, "tent")


# ---- plazas


def fountain(mats, more):
    """An octagonal plaza fountain, 6 m across: a low stone basin of still
    water (the city is evacuated), a two-tier pedestal in its middle."""
    basin = cylinder("basin", 3.0, 0.55, (0, 0, 0.275), mats["concrete"], segments=8)
    subtract(basin, [cylinder("hollow", 2.75, 0.4, (0, 0, 0.55), mats["concrete"], segments=8)])
    parts = [
        basin,
        cylinder("water", 2.74, 0.04, (0, 0, 0.42), more["water"], segments=8),
        cylinder("coping", 3.1, 0.1, (0, 0, 0.6), mats["dark concrete"], segments=8),
        cylinder("pedestal", 0.45, 1.5, (0, 0, 1.0), mats["concrete"], segments=8),
        cylinder("tier", 1.1, 0.18, (0, 0, 1.6), mats["concrete"], segments=8),
        cylinder("tier water", 0.95, 0.03, (0, 0, 1.69), more["water"], segments=8),
        cylinder("spire", 0.18, 0.9, (0, 0, 2.15), mats["concrete"], segments=8, radius2=0.08),
    ]
    return join(parts, "fountain")


# ---------------------------------------------------------------- wrecks

# What each crushable prop's wreck is: how much of its height a crush takes
# off its top (more from the higher parts), and how hard its panels buckle.
WRECK = {
    "car": (0.42, 0.10),
    "hovercar": (0.42, 0.10),
    "compact": (0.45, 0.10),
    "pickup": (0.40, 0.11),
    "executive": (0.42, 0.10),
    "mpv": (0.48, 0.11),
    "van": (0.40, 0.14),
    "truck": (0.35, 0.14),
    "container": (0.38, 0.12),
    "tank": (0.45, 0.18),
    "cabin": (0.55, 0.14),
    "tent": (0.85, 0.08),
}


def battered(m):
    """`m`'s wrecked version: dirtier and duller, matte, any light it gave
    out gone. Crushed, not burnt: a wreck a Mech has trodden on keeps its
    paint. A burnt one is darkened further in the game by its copy's tint,
    with item 13's fire and smoke."""
    name = m.name + " battered"
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    w = m.copy()
    w.name = name
    nodes = w.node_tree.nodes
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Roughness"].default_value = 0.92
    bsdf.inputs["Metallic"].default_value = min(bsdf.inputs["Metallic"].default_value, 0.3)
    bsdf.inputs["Emission Strength"].default_value = 0.0
    char = (0.02, 0.018, 0.016, 1.0)
    for node in nodes:
        if node.type == "MIX" and node.data_type == "RGBA":
            for key in ("A", "B"):
                c = node.inputs[key].default_value
                node.inputs[key].default_value = (c[0] * 0.62 + char[0], c[1] * 0.6 + char[1], c[2] * 0.58 + char[2], 1)
    if not bsdf.inputs["Base Color"].is_linked:
        c = bsdf.inputs["Base Color"].default_value
        bsdf.inputs["Base Color"].default_value = (c[0] * 0.62 + char[0], c[1] * 0.6 + char[1], c[2] * 0.58 + char[2], 1)
    return w


def wreck(obj, name, seed=1):
    """**A prop's wreck**, from the intact one: its glass knocked out, its
    top crushed down (more the higher a part stands, unevenly along it),
    its panels buckled, its sides bulged, every material battered (dirtier,
    matte, unlit), the whole settled at a slight tilt."""
    from mathutils import Matrix, noise

    crush, buckle = WRECK[name]
    rng = random.Random(seed)
    w = obj.copy()
    w.data = obj.data.copy()
    w.name = obj.name + " wreck"
    link(w)
    w.location = obj.location.copy()
    me = w.data
    glass = {i for i, slot in enumerate(me.materials) if slot is not None and slot.name.startswith("glass")}
    bm = bmesh.new()
    bm.from_mesh(me)
    if glass:
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index in glass], context="FACES")
    top = max(v.co.z for v in bm.verts)
    half = max(abs(v.co.y) for v in bm.verts) or 1.0
    offset = Vector((rng.uniform(0, 50), rng.uniform(0, 50), rng.uniform(0, 50)))
    for v in bm.verts:
        h = max(v.co.z, 0.0) / top
        p = v.co * 0.9 + offset
        local = crush * (0.65 + 0.7 * (noise.noise(p * 0.5) * 0.5 + 0.5))
        z = v.co.z * (1.0 - local * h ** 1.4)
        bump = noise.noise_vector(p * 1.7)
        v.co.x += bump.x * buckle * h
        v.co.y = v.co.y * (1.0 + 0.10 * crush * (1.0 - h)) + bump.y * buckle * h
        v.co.z = max(z + bump.z * buckle * h * 0.5, min(v.co.z, 0.02))
    bm.to_mesh(me)
    bm.free()
    for i, m in enumerate(me.materials):
        if m is not None:
            me.materials[i] = battered(m)
    tilt = Matrix.Rotation(math.radians(rng.uniform(-3, 3)), 4, "X") @ Matrix.Rotation(math.radians(rng.uniform(-2, 2)), 4, "Y")
    me.transform(tilt)
    return w


# ---------------------------------------------------------------- scene


def figure(mats, at):
    """A 1.8 m figure for scale."""
    parts = [
        cylinder("legs", 0.16, 0.9, (at[0], at[1], 0.45), mats["figure"], segments=10),
        cylinder("body", 0.2, 0.62, (at[0], at[1], 1.21), mats["figure"], segments=10),
    ]
    bm = new_bm()
    bmesh.ops.create_uvsphere(bm, u_segments=12, v_segments=8, radius=0.12, calc_uvs=True)
    bmesh.ops.translate(bm, vec=Vector((at[0], at[1], 1.66)), verts=bm.verts)
    parts.append(mesh_object("head", bm, [mats["figure"]]))
    return join(parts, "figure")


def triangles(obj):
    deps = bpy.context.evaluated_depsgraph_get()
    ev = obj.evaluated_get(deps)
    me = ev.to_mesh()
    me.calc_loop_triangles()
    n = len(me.loop_triangles)
    ev.to_mesh_clear()
    return n


def setup_scene():
    scene = bpy.context.scene
    for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
        try:
            scene.render.engine = engine
            break
        except TypeError:
            continue
    scene.render.resolution_x = 900
    scene.render.resolution_y = 640
    scene.render.film_transparent = False
    scene.view_settings.view_transform = "AgX"
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.55, 0.62, 0.72, 1)
    bg.inputs["Strength"].default_value = 0.9
    scene.world = world
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 3.2
    sun.angle = math.radians(3)
    sun_obj = link(bpy.data.objects.new("sun", sun))
    sun_obj.rotation_euler = (math.radians(50), math.radians(10), math.radians(140))
    cam = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera")))
    cam.data.lens = 50
    scene.camera = cam
    return cam


def frame(cam, obj, figure_obj):
    """Aim the camera at `obj` and the figure from the front three-quarters."""
    bpy.context.view_layer.update()
    pts = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    pts += [figure_obj.matrix_world @ Vector(c) for c in figure_obj.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    centre = (lo + hi) / 2
    radius = (hi - lo).length / 2
    scene = bpy.context.scene
    aspect = scene.render.resolution_y / scene.render.resolution_x
    half = math.atan(cam.data.sensor_width * aspect / 2 / cam.data.lens)
    distance = radius / math.sin(half) * 1.02
    direction = Vector((math.cos(math.radians(35)), -math.sin(math.radians(35)), 0.42)).normalized()
    cam.location = centre + direction * distance
    cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.view_layer.update()
    coords = [c for p in pts for c in p]
    fitted, _ = cam.camera_fit_coords(bpy.context.evaluated_depsgraph_get(), coords)
    back = (fitted - centre).normalized()
    cam.location = fitted + back * (fitted - centre).length * 0.08


def catalogue(mats, more, neutral=False):
    """Every prop's builder by name. `neutral` paints the props the game
    tints per copy (the vehicles' bodies, the containers) a light neutral,
    for the package; otherwise each takes a paint of its own, for review."""

    def car_paint(k):
        return NEUTRAL if neutral else CAR_PAINTS[k]

    return {
        "car": lambda: car(mats, car_paint(2)),
        "hovercar": lambda: hover_car(mats, car_paint(5)),
        "compact": lambda: compact(mats, car_paint(3)),
        "pickup": lambda: pickup(mats, car_paint(4)),
        "executive": lambda: executive(mats, car_paint(1)),
        "mpv": lambda: mpv(mats, car_paint(0)),
        "van": lambda: van(mats, car_paint(0)),
        "lamp": lambda: lamp(mats),
        "tree": lambda: tree(mats),
        "fence": lambda: fence(mats),
        "container": lambda: container(mats, (NEUTRAL if neutral else CONTAINER_PAINTS[0])),
        "wheel-stop": lambda: wheel_stop(mats),
        "hydrant": lambda: hydrant(mats, more),
        "bin": lambda: bin_(mats, more),
        "bench": lambda: bench(mats, more),
        "planter": lambda: planter(mats, more),
        "bollard": lambda: bollard(mats, more),
        "sign": lambda: sign(mats, more),
        "tank": lambda: tank(mats, more),
        "pipe-rack": lambda: pipe_rack(mats, more),
        "crate": lambda: crate(mats, more),
        "cabin": lambda: cabin(mats, more),
        "barrier": lambda: barrier(mats, more),
        "sandbags": lambda: sandbags(mats, more),
        "truck": lambda: truck(mats, more),
        "tent": lambda: tent(mats, more),
        "fountain": lambda: fountain(mats, more),
    }


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if not args:
        raise SystemExit("usage: blender -b -P build_props.py -- <new-output-dir> [prop ...]")
    OUT = os.path.abspath(args[0])
    ONLY = set(args[1:])
    if os.path.exists(OUT):
        raise SystemExit(f"{OUT} exists; renders go into a new folder")
    os.makedirs(OUT)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mats = palette()
    more = more_materials()
    cam = setup_scene()
    ground = box("ground", (400, 400, 0.02), (0, 0, -0.01), mats["ground"])
    builders = catalogue(mats, more)
    report = {}
    built = []
    for i, (name, build) in enumerate(builders.items()):
        if ONLY and name not in ONLY:
            continue
        obj = build()
        obj.location.x += i * 40.0
        fig = figure(mats, (i * 40.0, -(obj.dimensions.y / 2 + 0.9), 0))
        built.append((name, obj, fig))
        dims = obj.dimensions
        report[name] = {
            "triangles": triangles(obj),
            "size_m": [round(dims.x, 2), round(dims.y, 2), round(dims.z, 2)],
        }
        print(f"built {name}: {report[name]}")
    # Each crushable prop's wreck, in a slot of its own.
    slot = len(builders)
    for name, obj, fig in list(built):
        if name not in WRECK:
            continue
        w = wreck(obj, name)
        w.location.x = slot * 40.0
        wfig = figure(mats, (slot * 40.0, -(obj.dimensions.y / 2 + 0.9), 0))
        built.append((name + "-wreck", w, wfig))
        dims = w.dimensions
        report[name + "-wreck"] = {
            "triangles": triangles(w),
            "size_m": [round(dims.x, 2), round(dims.y, 2), round(dims.z, 2)],
        }
        print(f"built {name}-wreck: {report[name + '-wreck']}")
        slot += 1
    for name, obj, fig in built:
        for other_name, other, other_fig in built:
            hidden = other is not obj
            other.hide_render = hidden
            other_fig.hide_render = hidden
        ground.location.x = obj.location.x
        frame(cam, obj, fig)
        bpy.context.scene.render.filepath = os.path.join(OUT, f"{name}.png")
        bpy.ops.render.render(write_still=True)
        print(f"rendered {name}")
    with open(os.path.join(OUT, "props.json"), "w", encoding="utf-8") as f:
        json.dump(report, f, indent=1)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "props.blend"))
    print("done")


if __name__ == "__main__":
    main()
