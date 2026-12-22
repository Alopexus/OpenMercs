"""A laid-out cockpit made light, its surface described per face, baked and written.

    blender -b --factory-startup --python tools/remake/cockpit_bake.py -- \\
        <layout dir> <out dir> [--size 2048] [--samples 64] [--no-render]

`<layout dir>` holds `cockpit_layout.py`'s `cockpit.blend`. ADR 0044 and
`docs/PLAN_COCKPIT_INTERIOR.md`, *The kit and the fitting*: **the surface is
painted by the interior's shader, not by an atlas** (the owner's decision,
2026-09-28): one 2048² atlas gives a cockpit 2.6 texels a unit where the
screen shows 16 pixels a unit, and the kit's chamfers fall inside a texel.
So what this stage keeps and writes:

- **The geometry, made light**: every chamfer in one segment, every
  subdivided solid once, curves coarser, the designed grips decimated to
  half (LIGHT). The machined edges and the hardware stay geometry.
- **Per face, in the mesh** (glTF attributes on every corner): `_SURFACE`,
  which surface it is (SURFACES, the kit's paints then the lit kinds, then
  the clean finishes of the Clan family, `kit.FINISHES`, those this cockpit
  uses alone, so a cockpit using none lists what it always did);
  `_EDGE`, 1 on a chamfer (a face narrower than CHAMFER_WIDTH along an edge,
  turning CHAMFER_TURN from both sides, where the shader wears the paint to
  bare metal); `_CHANNEL`, the instrument it belongs to (`cockpit.json`'s
  `channels`, 0 for none); and `_GLOW`, a glow's colour times its strength
  at full power, or on a decal or screen its strength alone (the colour is
  the decal's).
- **The atlas** (`cockpit-ao.png`, UV 0), laid out by `atlas.unwrap`: in red the
  occlusion over AO_DISTANCE, for the grime; in green how much sky a texel
  sees over SKY_DISTANCE, out through the canopy, which the shader lights
  the sun by (the plan's "the sun only through the glass"). Both are baked
  from the light geometry itself; coarse is enough for either.
- **The decals** (`cockpit-decals.png`, UV 1): every legend, lens, placard and
  screen's placeholder image, packed; `cockpit.json` gives each screen's
  rectangle, which the runtime writes its displays into.
- **Four meshes** (`cockpit.glb`, in the archive's model axes like the
  package's `model.glb`, **about the eye**, no node moved; the package
  carries no archive numbers, so the runtime puts the eye where the
  player's archive has it):
  the fixed interior; the throttle's lever and the stick's grip
  (`THROTTLE_lever`, `STICK_grip`), which the runtime turns about the pivot
  and axis `cockpit.json` gives each; and the glass.
- **The layout's own lights** (`cockpit.json`'s `lights`, the footwell's
  emergency light): lights with no face of their own, which the runtime
  adds to those it gathers from the lit faces.

**The preview** is the shader's recipe in Cycles, a material per surface:
the kit's paint, mottled and scratched by object-space noise, bare metal on
the `_EDGE` faces broken up by noise, grime from the baked occlusion, glow
from `_GLOW` and the decals. Rendered from the eye as the layout's are,
beside them, so the light build is judged against the full one.
"""
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.stdout.reconfigure(line_buffering=True)
sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas  # noqa: E402
import cockpit_kit as kit  # noqa: E402
import cockpit_layout as layout_tool  # noqa: E402

SURFACES = sorted(kit.SURFACES) + ["glow", "decal", "print", "screen"]
LIGHT = {"subsurf": 1, "bevel_segments": 1, "curve_resolution": 2, "designed_ratio": 0.5}
CHAMFER_WIDTH = 1.2    # a face narrower than this, three times as long,
CHAMFER_TURN = 35.0    # and turning at least this from the faces along both its long edges, is a chamfer
# (a one-segment chamfer on a square edge turns 45 degrees from each side; a
# 12-sided cylinder's facets 30, which read as chamfers and wore the conduit
# and the hoses speckled bare)
EDGE_WEAR = 0.7        # a chamfer's wear against the review's, whose edge fades in across it
SKY_DISTANCE = 400.0   # how far the sky's visibility looks: out through the canopy, past the whole tub
AO_DISTANCE = 3.0      # how far the occlusion looks: the kit's grime recipe was tuned against a live
                       # occlusion of 3 (`cockpit_kit.worn`); baked at 12, the ribs and neighbouring pieces
                       # darkened nearly everything (the hull's mean 0.48, a third of faces under 0.1)
DECAL_SIZE = 2048
MOVERS = ("THROTTLE_lever", "STICK_grip")


def archive(v):
    """A Blender-axes vector in the archive's model axes, as the glTF's y-up
    export writes the mesh: (x, z, -y)."""
    return [round(v[0], 4), round(v[2], 4), round(-v[1], 4)]


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    source, out = (Path(a).resolve() for a in args[:2])
    get = lambda flag, default: int(args[args.index(flag) + 1]) if flag in args else default
    return source, out, get("--size", 2048), get("--samples", 64), "--no-render" in args


# ------------------------------------------------------------ what a face is

def kind_of(material):
    """A kit material's surface: its paint's name, or what lights it."""
    if material is None:
        return "hull", None
    nodes = material.node_tree.nodes if material.use_nodes else []
    if any(n.type == "BSDF_TRANSPARENT" for n in nodes):
        return "glass", None
    image = next((n.image for n in nodes if n.type == "TEX_IMAGE" and n.image), None)
    bsdf = next((n for n in nodes if n.type == "BSDF_PRINCIPLED"), None)
    if image is not None and bsdf is not None:
        emits = bsdf.inputs["Emission Color"].is_linked
        return ("decal" if emits else "print"), image
    name = material.name.split("::", 1)[-1].split(".")[0]
    if name.startswith("glow "):
        return "glow", None
    return (name if name in kit.SURFACES or name in kit.FINISHES else "hull"), None


def strength_of(material):
    bsdf = next((n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    return bsdf.inputs["Emission Strength"].default_value if bsdf is not None else 0.0


def glow_of(material):
    bsdf = next((n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return (0.0, 0.0, 0.0)
    c = bsdf.inputs["Emission Color"].default_value
    s = bsdf.inputs["Emission Strength"].default_value
    return (c[0] * s, c[1] * s, c[2] * s)


def lighten(interior):
    """The light build (LIGHT), in place on the layout's objects."""
    for o in interior.all_objects:
        for m in getattr(o, "modifiers", []):
            if m.type == "SUBSURF":
                m.levels = m.render_levels = min(m.levels, LIGHT["subsurf"])
            elif m.type == "BEVEL":
                m.segments = min(m.segments, LIGHT["bevel_segments"])
        if o.type == "CURVE":
            o.data.resolution_u = max(2, o.data.resolution_u // 2)
            o.data.bevel_resolution = min(o.data.bevel_resolution, LIGHT["curve_resolution"])
        if o.get("designed"):
            o.modifiers.new("light", "DECIMATE").ratio = LIGHT["designed_ratio"]


def mover_of(o):
    while o is not None:
        if o.get("mover") in MOVERS:
            return o["mover"]
        o = o.parent
    return None


def channel_of(o, channels):
    while o is not None:
        if "instrument" in o:
            name = o["instrument"]
            if name not in channels:
                channels.append(name)
            return channels.index(name) + 1
        o = o.parent
    return 0


# ------------------------------------------------------------- the meshes

def world_mesh(o, depsgraph):
    """The object's evaluated mesh, in world space, its own materials kept."""
    ev = o.evaluated_get(depsgraph)
    mesh = bpy.data.meshes.new_from_object(ev, preserve_all_data_layers=True, depsgraph=depsgraph)
    mesh.transform(o.matrix_world)
    if o.matrix_world.determinant() < 0:
        mesh.flip_normals()
    return mesh


def describe(mesh, o, channels, names, screens, legends):
    """The per-face attributes and the two UV maps, before joining; and
    which decal image each screen and each driven lamp's legend shows."""
    kinds = [kind_of(m) for m in mesh.materials]
    if not mesh.polygons:
        return
    channel = channel_of(o, channels)
    screen = o.name.startswith("SCREEN_")
    faces = mesh.polygons
    surface = np.zeros(len(faces), dtype=np.float32)
    glow = np.zeros((len(faces), 4), dtype=np.float32)
    edge = np.zeros(len(faces), dtype=np.float32)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.faces.ensure_lookup_table()
    for f in bm.faces:
        kind, image = kinds[f.material_index] if f.material_index < len(kinds) else ("hull", None)
        if screen:
            kind = "screen"
        surface[f.index] = SURFACES.index(kind) if kind in SURFACES else -1
        if kind == "glow":
            glow[f.index, :3] = glow_of(mesh.materials[f.material_index])
            glow[f.index, 3] = 1
        elif kind in ("decal", "screen"):
            # Its image's colour is in the decals; how strongly it glows at
            # full power (a lit lens 2.2, an unlit one 0.15) is here.
            strength = strength_of(mesh.materials[f.material_index])
            glow[f.index] = (strength, strength, strength, 1)
        lengths = [e.calc_length() for e in f.edges]
        width = 2 * f.calc_area() / max(max(lengths), 1e-6)  # across the face, for a long thin one
        if width < CHAMFER_WIDTH and max(lengths) > 3 * width:
            longest = sorted(f.edges, key=lambda e: -e.calc_length())[:2]
            turns = [max((f.normal.angle(g.normal, 0.0) for g in e.link_faces if g is not f), default=0.0)
                     for e in longest]
            if min(turns) >= math.radians(CHAMFER_TURN):
                edge[f.index] = 1.0
    bm.free()
    for name, values, kind in (("_SURFACE", surface, "FLOAT"), ("_EDGE", edge, "FLOAT")):
        attr = mesh.attributes.new(name, kind, "FACE")
        attr.data.foreach_set("value", values)
    ch = mesh.attributes.new("_CHANNEL", "FLOAT", "FACE")
    ch.data.foreach_set("value", np.full(len(faces), float(channel), dtype=np.float32))
    g = mesh.attributes.new("_GLOW", "FLOAT_COLOR", "FACE")
    g.data.foreach_set("color", glow.ravel())
    # Two UV maps, the same on every mesh: the atlas (laid out later) and
    # the decals (the quad's own 0..1 into its image's rectangle, later).
    source = mesh.uv_layers.get("screen")
    old = {layer.name for layer in mesh.uv_layers}
    decal_uv = np.zeros(len(mesh.loops) * 2, dtype=np.float32)
    if source is not None:
        source.data.foreach_get("uv", decal_uv)
    for name in old:
        mesh.uv_layers.remove(mesh.uv_layers[name])
    mesh.uv_layers.new(name="atlas")
    decal = mesh.uv_layers.new(name="decal")
    decal.data.foreach_set("uv", decal_uv)
    # Which image each face's decal UV points into, to be placed once packed.
    img = mesh.attributes.new("decal_image", "INT", "FACE")
    ids = np.array([names.index(kinds[p.material_index][1].name) if p.material_index < len(kinds)
                    and kinds[p.material_index][1] is not None else -1 for p in faces], dtype=np.int32)
    img.data.foreach_set("value", ids)
    if screen:
        screens.setdefault(o.name, set()).update(set(ids.tolist()) - {-1})
    elif channel and (ids >= 0).any():
        legends.setdefault(channels[channel - 1], set()).update(set(ids.tolist()) - {-1})


def join(meshes, name, collection):
    """One object from world-space meshes, materials pooled."""
    pool = []
    target = bpy.data.meshes.new(name)
    bm = bmesh.new()
    for mesh in meshes:
        remap = []
        for m in mesh.materials:
            if m not in pool:
                pool.append(m)
            remap.append(pool.index(m))
        if remap:
            idx = np.zeros(len(mesh.polygons), dtype=np.int32)
            mesh.polygons.foreach_get("material_index", idx)
            mesh.polygons.foreach_set("material_index", np.array(remap, dtype=np.int32)[idx] if len(idx) else idx)
        bm.from_mesh(mesh)
    bm.to_mesh(target)
    bm.free()
    for m in pool:
        target.materials.append(m)
    o = bpy.data.objects.new(name, target)
    collection.objects.link(o)
    return o


def to_corners(mesh):
    """The per-face attributes on every corner, as glTF carries them."""
    loops = np.zeros(len(mesh.loops), dtype=np.int32)
    for p in mesh.polygons:
        loops[p.loop_start:p.loop_start + p.loop_total] = p.index
    for name, size, kind, prop in (("_SURFACE", 1, "FLOAT", "value"), ("_EDGE", 1, "FLOAT", "value"),
                                   ("_CHANNEL", 1, "FLOAT", "value"), ("_GLOW", 4, "FLOAT_COLOR", "color")):
        face = np.zeros(len(mesh.polygons) * size, dtype=np.float32)
        mesh.attributes[name].data.foreach_get(prop, face)
        mesh.attributes.remove(mesh.attributes[name])
        corner = mesh.attributes.new(name, kind, "CORNER")
        corner.data.foreach_set(prop, face.reshape(-1, size)[loops].ravel())


# ------------------------------------------------------------ the decals

def pack_decals(images, size):
    """Every decal image into one texture, rows of rectangles, each image at
    its own resolution. Returns the texture and each image's rectangle
    (u0, v0, u1, v1)."""
    order = sorted(images, key=lambda n: -images[n].size[1])
    x = y = row = 0
    rects = {}
    for name in order:
        w, h = images[name].size
        if x + w > size:
            x, y, row = 0, y + row + 2, 0
        rects[name] = (x, y, w, h)
        x += w + 2
        row = max(row, h)
    if y + row > size:
        raise SystemExit(f"cockpit: the decals need {y + row} rows of {size}")
    pixels = np.zeros((size, size, 4), dtype=np.float32)
    for name, (px, py, w, h) in rects.items():
        src = np.array(images[name].pixels[:], dtype=np.float32).reshape(h, w, 4)
        pixels[py:py + h, px:px + w] = src
    texture = bpy.data.images.new("decals", size, size, alpha=True)
    texture.pixels.foreach_set(pixels.ravel())
    return texture, {n: (px / size, py / size, (px + w) / size, (py + h) / size) for n, (px, py, w, h) in rects.items()}


def place_decal_uvs(o, names, rects):
    mesh = o.data
    ids = np.zeros(len(mesh.polygons), dtype=np.int32)
    mesh.attributes["decal_image"].data.foreach_get("value", ids)
    uv = mesh.uv_layers["decal"]
    for p in mesh.polygons:
        if ids[p.index] < 0:
            for li in p.loop_indices:
                uv.data[li].uv = (0.0, 0.0)
            continue
        u0, v0, u1, v1 = rects[names[ids[p.index]]]
        for li in p.loop_indices:
            s, t = uv.data[li].uv
            uv.data[li].uv = (u0 + s * (u1 - u0), v0 + t * (v1 - v0))


# ------------------------------------------------------------ the preview

def preview_material(kind, ao, decals):
    """The shader's recipe for one surface, in Cycles: see the module's
    head. The same noise as the kit's review (`cockpit_kit.worn`), its edge
    from `_EDGE` and its grime from the baked occlusion."""
    m = bpy.data.materials.new(f"cockpit::{kind}")
    m.use_nodes = True
    nt = m.node_tree
    n, link = nt.nodes, nt.links
    bsdf = n["Principled BSDF"]
    uv = n.new("ShaderNodeUVMap")
    uv.uv_map = "atlas"
    occlusion = n.new("ShaderNodeTexImage")
    occlusion.image = ao
    occlusion.name = "ao"
    link.new(uv.outputs["UV"], occlusion.inputs["Vector"])
    if kind in ("glow", "decal", "screen", "print"):
        dark = (0.005, 0.006, 0.006, 1)
        bsdf.inputs["Base Color"].default_value = dark
        bsdf.inputs["Roughness"].default_value = 0.3
        if kind == "glow":
            attr = n.new("ShaderNodeAttribute")
            attr.attribute_name, attr.attribute_type = "_GLOW", "GEOMETRY"
            link.new(attr.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = 1.0
        else:
            duv = n.new("ShaderNodeUVMap")
            duv.uv_map = "decal"
            tex = n.new("ShaderNodeTexImage")
            tex.image = decals
            link.new(duv.outputs["UV"], tex.inputs["Vector"])
            if kind == "print":
                link.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
                bsdf.inputs["Roughness"].default_value = 0.55
            else:
                attr = n.new("ShaderNodeAttribute")
                attr.attribute_name, attr.attribute_type = "_GLOW", "GEOMETRY"
                lit = n.new("ShaderNodeMix")
                lit.data_type, lit.blend_type = "RGBA", "MULTIPLY"
                lit.inputs[0].default_value = 1.0
                link.new(tex.outputs["Color"], lit.inputs[6])
                link.new(attr.outputs["Color"], lit.inputs[7])
                link.new(lit.outputs[2], bsdf.inputs["Emission Color"])
                bsdf.inputs["Emission Strength"].default_value = 1.0
        return m
    if kind in kit.FINISHES:
        # A clean finish: its colour over itself, no wear, no grime.
        paint, rough, metallic = kit.FINISHES[kind][:3]
        metal, wear, grime = paint, 0.0, 0.0
    else:
        paint, metal, rough, metallic, wear, grime = kit.SURFACES.get(kind, kit.SURFACES["hull"])
    coords = n.new("ShaderNodeTexCoord")
    edge_attr = n.new("ShaderNodeAttribute")
    edge_attr.attribute_name, edge_attr.attribute_type = "_EDGE", "GEOMETRY"
    chip = n.new("ShaderNodeTexNoise")
    chip.inputs["Scale"].default_value = 0.9
    chip.inputs["Detail"].default_value = 8
    link.new(coords.outputs["Object"], chip.inputs["Vector"])
    chip_ramp = n.new("ShaderNodeMapRange")
    chip_ramp.inputs["From Min"].default_value = 0.5
    chip_ramp.inputs["From Max"].default_value = 0.65
    link.new(chip.outputs["Fac"], chip_ramp.inputs["Value"])
    worn_edge = n.new("ShaderNodeMath")
    worn_edge.operation = "MULTIPLY"
    link.new(edge_attr.outputs["Fac"], worn_edge.inputs[0])
    link.new(chip_ramp.outputs["Result"], worn_edge.inputs[1])
    wear_mask = n.new("ShaderNodeMath")
    wear_mask.operation = "MULTIPLY"
    wear_mask.use_clamp = True
    wear_mask.inputs[1].default_value = wear * EDGE_WEAR
    link.new(worn_edge.outputs["Value"], wear_mask.inputs[0])
    mapping = n.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (0.4, 7.0, 0.4)
    mapping.inputs["Rotation"].default_value = (0.3, 0.9, 0.2)
    link.new(coords.outputs["Object"], mapping.inputs["Vector"])
    scratch = n.new("ShaderNodeTexNoise")
    scratch.inputs["Scale"].default_value = 1.6
    scratch.inputs["Detail"].default_value = 2
    link.new(mapping.outputs["Vector"], scratch.inputs["Vector"])
    scratch_cut = n.new("ShaderNodeMapRange")
    scratch_cut.inputs["From Min"].default_value = 0.72
    scratch_cut.inputs["From Max"].default_value = 0.78
    scratch_cut.inputs["To Max"].default_value = 0.35 * wear
    link.new(scratch.outputs["Fac"], scratch_cut.inputs["Value"])
    bare = n.new("ShaderNodeMath")
    bare.operation = "MAXIMUM"
    link.new(wear_mask.outputs["Value"], bare.inputs[0])
    link.new(scratch_cut.outputs["Result"], bare.inputs[1])
    grime_mask = n.new("ShaderNodeMapRange")
    grime_mask.inputs["From Min"].default_value = 1.0
    grime_mask.inputs["From Max"].default_value = 0.3
    grime_mask.inputs["To Max"].default_value = grime
    near = n.new("ShaderNodeSeparateColor")  # red: the near occlusion (green is the sky's)
    link.new(occlusion.outputs["Color"], near.inputs["Color"])
    link.new(near.outputs["Red"], grime_mask.inputs["Value"])
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 0.12
    mottle.inputs["Detail"].default_value = 5
    link.new(coords.outputs["Object"], mottle.inputs["Vector"])
    mottled = n.new("ShaderNodeMix")
    mottled.data_type = "RGBA"
    link.new(mottle.outputs["Fac"], mottled.inputs[0])
    mottled.inputs[6].default_value = (*(c * 0.78 for c in paint), 1)
    mottled.inputs[7].default_value = (*(min(1.0, c * 1.2) for c in paint), 1)
    base = n.new("ShaderNodeMix")
    base.data_type = "RGBA"
    link.new(bare.outputs["Value"], base.inputs[0])
    link.new(mottled.outputs[2], base.inputs[6])
    base.inputs[7].default_value = (*metal, 1)
    dirty = n.new("ShaderNodeMix")
    dirty.data_type = "RGBA"
    link.new(grime_mask.outputs["Result"], dirty.inputs[0])
    link.new(base.outputs[2], dirty.inputs[6])
    dirty.inputs[7].default_value = (0.012, 0.011, 0.009, 1)
    link.new(dirty.outputs[2], bsdf.inputs["Base Color"])
    metal_mix = n.new("ShaderNodeMapRange")
    metal_mix.inputs["To Min"].default_value = metallic
    metal_mix.inputs["To Max"].default_value = 1.0
    link.new(bare.outputs["Value"], metal_mix.inputs["Value"])
    link.new(metal_mix.outputs["Result"], bsdf.inputs["Metallic"])
    rough_mix = n.new("ShaderNodeMapRange")
    rough_mix.inputs["To Min"].default_value = rough
    rough_mix.inputs["To Max"].default_value = 0.3
    link.new(bare.outputs["Value"], rough_mix.inputs["Value"])
    rough_grime = n.new("ShaderNodeMath")
    rough_grime.operation = "ADD"
    rough_grime.use_clamp = True
    link.new(rough_mix.outputs["Result"], rough_grime.inputs[0])
    link.new(grime_mask.outputs["Result"], rough_grime.inputs[1])
    link.new(rough_grime.outputs["Value"], bsdf.inputs["Roughness"])
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.15
    bump.inputs["Distance"].default_value = 0.05
    link.new(mottle.outputs["Fac"], bump.inputs["Height"])
    link.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return m


def assign_preview(o, materials):
    """Each face's material by its `_SURFACE`."""
    mesh = o.data
    mesh.materials.clear()
    for kind in SURFACES:
        mesh.materials.append(materials[kind])
    corners = np.zeros(len(mesh.loops), dtype=np.float32)
    mesh.attributes["_SURFACE"].data.foreach_get("value", corners)
    starts = np.zeros(len(mesh.polygons), dtype=np.int32)
    mesh.polygons.foreach_get("loop_start", starts)
    mesh.polygons.foreach_set("material_index", np.clip(corners[starts], 0, len(SURFACES) - 1).astype(np.int32))


# ------------------------------------------------------------------ main

def main():
    source, out, size, samples, no_render = options()
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=str(source / "cockpit.blend"))
    interior = bpy.data.collections["interior"]
    eye = bpy.data.objects["EYE camera"].location.copy()
    lights = json.loads(bpy.context.scene.get("cockpit_lights", "[]"))
    eye_raise = float(bpy.context.scene.get("cockpit_eye_raise", 0.0))
    eye_offset = bpy.context.scene.get("cockpit_eye_offset")
    target_on_hud = bool(bpy.context.scene.get("cockpit_target_on_hud", False))
    weapons_low_left = bool(bpy.context.scene.get("cockpit_weapons_low_left", False))
    comms_level = bpy.context.scene.get("cockpit_comms_level")
    hidden_from_seat = json.loads(bpy.context.scene.get("cockpit_hidden_from_seat", "[]"))
    display = bpy.context.scene.get("cockpit_display")
    overhead = bpy.context.scene.get("cockpit_overhead")
    drop_no_area = bool(bpy.context.scene.get("cockpit_drop_no_area", False))
    style = str(bpy.context.scene.get("cockpit_style", ""))
    pivots = {name: bpy.data.objects[name].matrix_world.copy() for name in MOVERS if name in bpy.data.objects}
    for name in pivots:
        bpy.data.objects[name]["mover"] = name
        bpy.data.objects[name].name = f"{name} (layout)"  # the joined mover takes the plain name
    lighten(interior)
    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()

    # Every decal image first, so a face's image id is fixed before any is
    # written.
    decal_images = {}
    for o in interior.all_objects:
        for slot in getattr(o, "material_slots", []):
            kind, image = kind_of(slot.material)
            if image is not None:
                decal_images.setdefault(image.name, image)
    names = sorted(decal_images)
    # The clean finishes this cockpit uses, numbered after the lit kinds in
    # their names' order (the runtime reads a package's surfaces by name).
    used = {kind_of(slot.material)[0] for o in interior.all_objects for slot in getattr(o, "material_slots", [])}
    SURFACES.extend(sorted(used & set(kit.FINISHES)))
    channels, screens, legends = [], {}, {}
    groups = {"interior": [], "glass": [], **{m: [] for m in MOVERS}}
    for o in interior.all_objects:
        if o.type not in {"MESH", "CURVE"} or o.hide_render:
            continue
        mesh = world_mesh(o, depsgraph)
        if not mesh.polygons:
            continue
        if o.get("inner_glass") or (mesh.materials and kind_of(mesh.materials[0])[0] == "glass"):
            # The canopy's inner glass, and the glass over the instruments.
            groups["glass"].append(mesh)
            continue
        describe(mesh, o, channels, names, screens, legends)
        groups[mover_of(o) or "interior"].append(mesh)

    cockpit = bpy.data.collections.new("cockpit")
    bpy.context.scene.collection.children.link(cockpit)
    for lc in bpy.context.view_layer.layer_collection.children:
        if lc.collection is interior:
            lc.exclude = True
    made = {name: join(meshes, name, cockpit) for name, meshes in groups.items() if meshes}
    # **Faces of no area are left out where the layout says so**
    # (`drop_no_area`; the Panther's: its window, cut far through a room
    # whose glass stands close to the eye, left slivers of no area in the
    # walls; the unwrap could not solve their islands and one of no size
    # divided by zero in the atlas). Only where it is named: the cockpits
    # before it have such faces too (the Catapult 15, the Commando 611) and
    # their packages were baked with them, so left out everywhere their
    # rebakes differed from their packages.
    for name, o in (made.items() if drop_no_area else ()):
        bm = bmesh.new()
        bm.from_mesh(o.data)
        dead = [f for f in bm.faces if f.calc_area() < 1e-6]
        if dead:
            bmesh.ops.delete(bm, geom=dead, context="FACES")
            bm.to_mesh(o.data)
            print(f"cockpit: {len(dead)} faces of no area left out of {name}")
        bm.free()
    for name, o in made.items():
        if name != "glass":
            to_corners(o.data)
    triangles = {name: sum(len(p.vertices) - 2 for p in o.data.polygons) for name, o in made.items()}
    print(f"cockpit: light, {sum(triangles.values())} triangles: {triangles}")

    # The atlas: the opaque meshes, one layout, the occlusion baked into it.
    opaque = [made[n] for n in ("interior", *MOVERS) if n in made]
    for o in opaque:
        o.data.uv_layers.active = o.data.uv_layers["atlas"]
    stats = atlas.unwrap(opaque, size)
    print(f"cockpit: the atlas, {stats}")
    decals, rects = pack_decals(decal_images, DECAL_SIZE)
    for o in opaque:
        place_decal_uvs(o, names, rects)
    ao = bpy.data.images.new("ao", size, size, alpha=False)
    ao.colorspace_settings.name = "Non-Color"
    materials = {kind: preview_material(kind, ao, decals) for kind in SURFACES}
    for o in opaque:
        assign_preview(o, materials)
        o.data.uv_layers["atlas"].active_render = True
    scene = bpy.context.scene
    kit.cycles(scene, samples)
    scene.world = scene.world or bpy.data.worlds.new("bake")
    scene.world.light_settings.distance = AO_DISTANCE
    scene.render.bake.margin = 4
    for kind, m in materials.items():
        m.node_tree.nodes.active = m.node_tree.nodes["ao"]
    if "glass" in made:
        made["glass"].hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    for o in opaque:
        o.select_set(True)
    bpy.context.view_layer.objects.active = opaque[0]
    bpy.ops.object.bake(type="AO")
    near = np.array(ao.pixels[:], dtype=np.float32).reshape(size, size, 4)[..., 0].copy()
    # Then how much of the sky each texel sees, out through the canopy (its
    # glass hidden): the sun lights a surface only as far as it does, so the
    # underside of the dash stays dark in the open cockpit.
    scene.world.light_settings.distance = SKY_DISTANCE
    bpy.ops.object.bake(type="AO")
    far = np.array(ao.pixels[:], dtype=np.float32).reshape(size, size, 4)[..., 0].copy()
    packed = np.zeros((size, size, 4), dtype=np.float32)
    packed[..., 0], packed[..., 1], packed[..., 3] = near, far, 1.0
    ao.pixels.foreach_set(packed.ravel())
    scene.world.light_settings.distance = AO_DISTANCE
    ao.filepath_raw = str(out / "cockpit-ao.png")
    ao.file_format = "PNG"
    ao.save()
    decals.filepath_raw = str(out / "cockpit-decals.png")
    decals.file_format = "PNG"
    decals.save()
    if "glass" in made:
        made["glass"].hide_render = False
        made["glass"].data.materials.clear()
        made["glass"].data.materials.append(kit.glass())

    bpy.ops.wm.save_as_mainfile(filepath=str(out / "baked.blend"))

    # The package's files, about the eye: the package carries no archive
    # numbers (ADR 0043, section 3), so the runtime puts the eye where the
    # player's archive has it, as it does the shell's.
    for o in made.values():
        o.data.transform(Matrix.Translation(-eye))
    bpy.ops.object.select_all(action="DESELECT")
    for o in made.values():
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out / "cockpit.glb"), use_selection=True, export_materials="NONE",
                              export_attributes=True, export_texcoords=True, export_normals=True,
                              export_yup=True)
    screen_rects = {name: [round(c, 6) for c in rects[names[next(iter(ids))]]] for name, ids in screens.items() if ids}
    # A driven lamp's legend, one image to a channel, which the runtime
    # writes its words into (the plan's step 5).
    legend_rects = {name: [round(c, 6) for c in rects[names[next(iter(ids))]]]
                    for name, ids in legends.items() if len(ids) == 1}
    (out / "cockpit.json").write_text(json.dumps({
        "format": "mercs-remake-cockpit/1",
        "axes": "the archive's model axes: y up, the Mech faces +z, its own left is +x; archive units",
        "triangles": triangles,
        "surfaces": SURFACES,
        "channels": channels,
        "screens": screen_rects,
        # Each rectangle is Blender's (u0, v0, u1, v1), v up from the
        # decals' foot.
        "legends": legend_rects,
        # Each mover's mesh is in the model's frame at rest; the runtime
        # turns it about its pivot, about its axis (the lever's hinge, the
        # grip's first gimbal axis).
        "movers": {name: {"pivot": archive(pivots[name].translation - eye),
                          "axis": archive(pivots[name].to_3x3() @ Vector((1, 0, 0)))}
                   for name in pivots if name in made},
        # The layout's own lights, in the archive's axes about the eye: where,
        # which way it faces, its colour (linear), strength and area; the
        # runtime lights the interior by them as by its lit faces.
        **({"lights": [{**light, "at": archive(Vector(light["at"])),
                        "toward": archive(Vector(light["toward"]).normalized())}
                       for light in lights]} if lights else {}),
        # **The pilot raised** (the layout's `eye_raise`): the package is
        # about an eye this far over the archive's, archive units up, and
        # the runtime's camera stands there. Written only where it is not
        # nought, so the other packages stay as they were.
        **({"eye_raise": eye_raise} if eye_raise else {}),
        # **The eye placed** (the layout's `eye_offset`: to the Mech's left,
        # up, ahead, archive units): in place of a raise, where the cabin is
        # fitted about an eye moved any way from the archive's. Written only
        # where the layout names it.
        **({"eye_offset": [float(c) for c in eye_offset]} if eye_offset is not None else {}),
        # **The target stays on the HUD** (the layout's `target_on_hud`): its
        # target display stands aside. Written only where the layout says so.
        **({"target_on_hud": True} if target_on_hud else {}),
        # **The weapons table at the HUD's bottom left** (the layout's
        # `weapons_low_left`): its displays stand in the view's top right.
        # Written only where the layout says so.
        **({"weapons_low_left": True} if weapons_low_left else {}),
        # **The radio's readout dimmed** (the layout's `comms_level`): the
        # runtime draws that screen at the level. Written only where the layout
        # names it.
        **({"comms_level": round(float(comms_level), 4)} if comms_level is not None else {}),
        # **Parts of the own Mech hidden from the seat** (the layout's
        # `hidden_from_seat`): parts the torso's twist carries through the
        # cabin. Written only where the layout names any.
        **({"hidden_from_seat": hidden_from_seat} if hidden_from_seat else {}),
        # **A Clan cockpit's display** (the layout's `display`, the Kit Fox's
        # `"brow"`). Written only where the layout names it.
        **({"display": display} if display else {}),
        # **The displays over the window** (the layout's `overhead`, one of
        # `cockpit_kit.OVERHEAD`'s designs; the Warhawk's `"keystone"`), by
        # which the runtime lays their pages out. Written only where the
        # layout names it.
        **({"overhead": overhead} if overhead else {}),
        # **The cockpit's family** (the layout's `style`, the Timber Wolf's
        # `"clan"`): the runtime's pages chosen by it. Written only where
        # the layout names one, so the Inner Sphere packages stay as they
        # were.
        **({"style": style} if style else {}),
        "maps": {"cockpit-ao.png": [size, size], "cockpit-decals.png": [DECAL_SIZE, DECAL_SIZE]},
        "atlas": stats,
    }, indent=1))
    print(f"cockpit: {len(channels)} channels, {len(screen_rects)} screens, {len(legend_rects)} legends, "
          f"{len(names)} decal images")
    if not no_render:
        # The preview from the eye, the meshes put back where they were baked
        # (moved about the eye for the package above, the views saw none of
        # the interior).
        for o in made.values():
            o.data.transform(Matrix.Translation(eye))
        layout_tool.render_views(eye, out, samples)
    print(f"cockpit: done to {out}")


if __name__ == "__main__":
    main()
