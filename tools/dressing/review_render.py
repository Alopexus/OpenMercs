"""Render a dressing package's props for review, headless.

    blender -b --factory-startup --python tools/dressing/review_render.py -- \
        <package folder> <tiles out folder> <ground colour as r,g,b in 0-255>

<package folder> is one biome's folder as `mercs-dressing build` writes it
(props.glb, the nine maps, dressing.json). For each recipe it renders:

- variant 0 at level 0 from three sides (front-left, back-right, above);
- variants 1 and 2 at level 0, front-left;
- variant 0 at levels 1 and 2, front-left;

each framed to its own size, plus `lineup.png`: every recipe's variant 0
side by side beside an 11 m pole, the Catapult's height. Tiles are written
as `<prop>.lod<level>.<view>.png`. The materials follow the package's
convention (albedo sRGB, normal +Y tangent space, ORM red occlusion, green
roughness, blue metal; foliage cut out at alpha one half and two-sided).

EEVEE, under a sun and a pale sky, on a plane of the biome's floor colour.
Blender exits 0 when a script raises, so the caller greps the log for
"Traceback" (memory: headless Blender transform traps).
"""

import json
import math
import os
import sys

import bpy
from mathutils import Vector

sys.stdout.reconfigure(line_buffering=True)

argv = sys.argv[sys.argv.index("--") + 1:]
# Absolute, and a share's `//server/...` turned into `\\server\...`: Blender
# reads a path starting `//` as relative to the open .blend file.
package, out = os.path.abspath(argv[0]), os.path.abspath(argv[1])
ground = [int(c) / 255.0 for c in argv[2].split(",")]
os.makedirs(out, exist_ok=True)
manifest = json.load(open(os.path.join(package, "dressing.json"), encoding="utf-8"))

scene = bpy.context.scene
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o, do_unlink=True)

bpy.ops.import_scene.gltf(filepath=os.path.join(package, "props.glb"))
props = {o.name: o for o in bpy.data.objects if o.type == "MESH"}
print(f"imported {len(props)} parts")
for o in props.values():
    # The package is in centimetres; Blender's unit here is the metre.
    o.scale = (o.scale[0] * 0.01, o.scale[1] * 0.01, o.scale[2] * 0.01)
bpy.context.view_layer.update()


def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def material(name, cutout):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    bsdf = nodes["Principled BSDF"]

    def image(kind, colour):
        t = nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(package, f"{name}_{kind}.png"))
        t.image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
        t.interpolation = "Smart"
        return t

    albedo, normal, orm = image("albedo", True), image("normal", False), image("orm", False)
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(orm.outputs["Color"], split.inputs["Color"])
    occluded = nodes.new("ShaderNodeMix")
    occluded.data_type = "RGBA"
    occluded.blend_type = "MULTIPLY"
    occluded.inputs["Factor"].default_value = 1.0
    links.new(albedo.outputs["Color"], occluded.inputs["A"])
    links.new(split.outputs["Red"], occluded.inputs["B"])
    links.new(occluded.outputs["Result"], bsdf.inputs["Base Color"])
    links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    nmap = nodes.new("ShaderNodeNormalMap")
    links.new(normal.outputs["Color"], nmap.inputs["Color"])
    links.new(nmap.outputs["Normal"], bsdf.inputs["Normal"])
    if cutout:
        cut = nodes.new("ShaderNodeMath")
        cut.operation = "GREATER_THAN"
        cut.inputs[1].default_value = 0.5
        links.new(albedo.outputs["Alpha"], cut.inputs[0])
        links.new(cut.outputs["Value"], bsdf.inputs["Alpha"])
        if hasattr(m, "surface_render_method"):
            m.surface_render_method = "DITHERED"
        else:
            m.blend_method = "CLIP"
    m.use_backface_culling = False
    return m


materials = {name: material(name, info["two_sided"]) for name, info in manifest["materials"].items()}
for name, o in props.items():
    kind = name.rsplit(".", 1)[-1]
    o.data.materials.clear()
    o.data.materials.append(materials[kind])

# The ground, the sky and the sun.
bpy.ops.mesh.primitive_plane_add(size=400.0, location=(0, 0, 0))
floor = bpy.context.active_object
floor.name = "review_ground"
fm = bpy.data.materials.new("review_ground")
fm.use_nodes = True
fm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (
    srgb_to_linear(ground[0]), srgb_to_linear(ground[1]), srgb_to_linear(ground[2]), 1.0)
fm.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
floor.data.materials.append(fm)

world = bpy.data.worlds.new("review_sky")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.55, 0.65, 0.8, 1.0)
world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.9
scene.world = world
bpy.ops.object.light_add(type="SUN", rotation=(math.radians(50), 0, math.radians(35)))
sun = bpy.context.active_object
sun.data.energy = 3.5
sun.data.angle = math.radians(2)

bpy.ops.mesh.primitive_cylinder_add(radius=0.15, depth=11.0, location=(0, 0, 5.5))
pole = bpy.context.active_object
pole.name = "review_pole"
pm = bpy.data.materials.new("review_pole")
pm.use_nodes = True
pm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.8, 0.05, 0.03, 1.0)
pole.data.materials.append(pm)
pole.hide_render = True

bpy.ops.object.camera_add()
camera = bpy.context.active_object
camera.data.lens = 50
scene.camera = camera

engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
scene.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in engines else "BLENDER_EEVEE"
scene.render.resolution_x = scene.render.resolution_y = 320
scene.render.film_transparent = False
scene.view_settings.view_transform = "Standard"
scene.render.image_settings.file_format = "PNG"


def bounds(objects):
    lo = Vector((1e9, 1e9, 1e9))
    hi = Vector((-1e9, -1e9, -1e9))
    for o in objects:
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    return lo, hi


def show_only(names):
    for name, o in props.items():
        o.hide_render = name not in names


def aim(lo, hi, azimuth, elevation, aspect=1.0):
    """Frame the box: every corner inside the view, both axes."""
    centre = (lo + hi) / 2
    a, e = math.radians(azimuth), math.radians(elevation)
    back = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    rotation = (-back).to_track_quat("-Z", "Y")
    right = rotation @ Vector((1, 0, 0))
    up = rotation @ Vector((0, 1, 0))
    tan_h = 36 / 2 / camera.data.lens if aspect >= 1 else 36 / 2 / camera.data.lens * aspect
    tan_v = tan_h / aspect
    distance = 0.1
    for corner in [Vector((x, y, z)) for x in (lo.x, hi.x) for y in (lo.y, hi.y) for z in (lo.z, hi.z)]:
        d = corner - centre
        depth = d.dot(back)
        distance = max(distance, abs(d.dot(right)) / tan_h + depth, abs(d.dot(up)) / tan_v + depth)
    distance *= 1.08
    camera.location = centre + back * distance
    camera.rotation_euler = rotation.to_euler()
    camera.data.clip_start = distance * 0.01
    camera.data.clip_end = distance * 10 + 400


def render(path):
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


VIEWS = {"front": (30, 12), "back": (210, 12), "above": (30, 55)}
recipes = []
for p in manifest["props"]:
    if p["recipe"] not in recipes:
        recipes.append(p["recipe"])
by_name = {p["name"]: p for p in manifest["props"]}
count = 0
for recipe in recipes:
    for variant in range(3):
        prop = by_name.get(f"{recipe}_{variant}")
        if prop is None:
            continue
        shots = [(0, v) for v in (VIEWS if variant == 0 else ["front"])]
        if variant == 0:
            shots += [(1, "front"), (2, "front")]
        for level, view in shots:
            names = {n["node"] for n in prop["levels"][level]["nodes"]}
            show_only(names)
            lo, hi = bounds([props[n] for n in names])
            # Frame level 0's box at every level, so the levels compare.
            lo0, hi0 = bounds([props[n["node"]] for n in prop["levels"][0]["nodes"]])
            aim(lo0, hi0, *VIEWS[view])
            render(os.path.join(out, f"{prop['name']}.lod{level}.{view}.png"))
            count += 1

# The lineup: variant 0 of each recipe in a row, beside the pole.
scene.render.resolution_x, scene.render.resolution_y = 1600, 520
shown, x = set(), 0.0
moved = []
for recipe in recipes:
    prop = by_name[f"{recipe}_0"]
    names = [n["node"] for n in prop["levels"][0]["nodes"]]
    lo, hi = bounds([props[n] for n in names])
    width = max(hi.x - lo.x, 0.5)
    for n in names:
        moved.append((props[n], props[n].location.copy()))
        props[n].location.x += x - lo.x
    shown.update(names)
    x += width + 1.5
pole.location.x = x + 0.5
pole.hide_render = False
show_only(shown)
bpy.context.view_layer.update()
lo, hi = bounds([props[n] for n in shown] + [pole])
aim(lo, hi, 0, 6, aspect=1600 / 520)
render(os.path.join(out, "lineup.png"))
for o, place in moved:
    o.location = place
print(f"rendered {count} tiles and the lineup into {out}")
