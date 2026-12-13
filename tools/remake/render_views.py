"""Render a model in the turnaround's six-view layout, optionally posed.

    blender -b --factory-startup --python tools/remake/render_views.py -- \
        <model.glb|fitted.blend> <output-dir> [--panel 768] [--tag name] \
        [--pose node_4:x:-30,node_14:z:25] [--grey | --materials | --texture map.png]
        [--hide CM1R,CM1_HEAD]

Writes `<tag>-view-<name>.png` for each view and `<tag>-sheet.png`, three
across and two down in `mercs-remake turnaround`'s order: front, left, back /
right, top, three-quarter. The orthographic views frame the model's box
exactly as the turnaround frames the original's, so a sheet can be compared
with the turnaround and the concept pixel for pixel.

Each part is drawn in its own colour, so the cuts show; `--grey` draws every
part one neutral grey instead, to judge the model as a model; `--materials`
renders with the objects' own materials in EEVEE, under a sun and a grey sky,
which is how a bake's normal and occlusion maps are judged; `--texture` draws
one atlas map (zones, a mask) flat and unlit on every atlas part, which is how
a map that is not a colour is checked where it lands. `--hide` leaves out every
part whose name contains one of the listed strings, so the inside of a leg or
an arm can be seen from the side.

A `.blend` is `fit_parts.py`'s output: only its `low` collection is drawn, and
`--pose` rotates its node empties, in degrees, about their own x (pitch) or
z (yaw) in Blender axes, which is the archive's x and y. Pose from the
`.blend`, not from a re-imported GLB: the glTF importer puts objects in
quaternion mode with an axis-conversion rotation that an Euler write discards.

Front is the archive's +z, which is Blender's -y, and the Mech's left is +x.
"""
import colorsys
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

MARGIN = 1.12  # as mercs-remake's turnaround
GREY = (0.62, 0.62, 0.64, 1.0)


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    parsed = {"panel": 768, "tag": "render", "pose": "", "grey": False, "materials": False,
              "texture": "", "hide": ""}
    positional = []
    it = iter(args)
    for arg in it:
        if arg == "--grey":
            parsed["grey"] = True
        elif arg == "--materials":
            parsed["materials"] = True
        elif arg in ("--panel", "--tag", "--pose", "--texture", "--hide"):
            parsed[arg[2:]] = next(it)
        else:
            positional.append(arg)
    parsed["panel"] = int(parsed["panel"])
    parsed["path"], out = positional
    parsed["out"] = str(Path(out).resolve())
    return parsed


def main():
    o = options()
    path, out, panel = o["path"], o["out"], o["panel"]
    if path.endswith(".blend"):
        bpy.ops.wm.open_mainfile(filepath=path)
        bpy.data.collections["high"].hide_render = True
        meshes = list(bpy.data.collections["low"].objects)
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=path)
        meshes = [ob for ob in bpy.context.scene.objects if ob.type == "MESH"]

    hidden = [h for h in o["hide"].split(",") if h]
    for ob in list(meshes):
        if any(h in ob.name for h in hidden):
            ob.hide_render = True
            meshes.remove(ob)

    for item in filter(None, o["pose"].split(",")):
        name, axis, degrees = item.split(":")
        empty = bpy.data.objects[name]
        empty.rotation_mode = "XYZ"
        empty.rotation_euler["xyz".index(axis)] = math.radians(float(degrees))
    bpy.context.view_layer.update()

    lo = Vector((math.inf,) * 3)
    hi = Vector((-math.inf,) * 3)
    for ob in meshes:
        for v in ob.data.vertices:
            w = ob.matrix_world @ v.co
            for i in range(3):
                lo[i] = min(lo[i], w[i])
                hi[i] = max(hi[i], w[i])
    centre = (lo + hi) / 2
    extent = max(hi - lo)

    for index, ob in enumerate(sorted(meshes, key=lambda ob: ob.name)):
        if o["grey"]:
            ob.color = GREY
        else:
            r, g, b = colorsys.hsv_to_rgb((index * 0.618) % 1.0, 0.6, 0.92)
            ob.color = (r, g, b, 1.0)

    scene = bpy.context.scene
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = panel
    scene.render.resolution_y = panel
    world = bpy.data.worlds.new("background")
    world.color = (0.77, 0.77, 0.77)
    scene.world = world
    if o["texture"]:
        # Absolute: Blender resolves a relative path against the open .blend.
        img = bpy.data.images.load(str(Path(o["texture"]).resolve()))
        img.colorspace_settings.name = "Non-Color"
        flat = bpy.data.materials.new("atlas-map")
        flat.use_nodes = True
        node = flat.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = img
        node.interpolation = "Closest"
        flat.node_tree.nodes.active = node
        for ob in meshes:
            if ob.type == "MESH" and ob.data.uv_layers:
                ob.data.materials.clear()
                ob.data.materials.append(flat)
        scene.render.engine = "BLENDER_WORKBENCH"
        scene.display.shading.light = "FLAT"
        scene.display.shading.color_type = "TEXTURE"
    elif o["materials"]:
        # The objects' own materials, lit: what a bake looks like. A sun
        # from over the viewer's left shoulder and a soft grey sky.
        engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
        scene.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in engines else "BLENDER_EEVEE"
        world.use_nodes = True
        world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.55, 0.57, 0.6, 1)
        world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.8
        sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
        sun.data.energy = 3.0
        sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
        scene.collection.objects.link(sun)
    else:
        scene.render.engine = "BLENDER_WORKBENCH"
        scene.display.shading.light = "STUDIO"
        scene.display.shading.color_type = "OBJECT"
        scene.display.shading.show_cavity = o["grey"]
    camera_data = bpy.data.cameras.new("camera")
    camera = bpy.data.objects.new("camera", camera_data)
    scene.collection.objects.link(camera)
    scene.camera = camera

    distance = extent * 3
    views = [
        ("front", (0, -distance, 0), (90, 0, 0)),
        ("left", (distance, 0, 0), (90, 0, 90)),
        ("back", (0, distance, 0), (90, 0, 180)),
        ("right", (-distance, 0, 0), (90, 0, -90)),
        ("top", (0, 0, distance), (0, 0, 0)),
        ("three-quarter", (0.62, -0.69, 0.38), None),
    ]
    files = []
    for name, offset, euler in views:
        if euler is not None:
            camera_data.type = "ORTHO"
            camera_data.ortho_scale = extent * MARGIN
            camera.location = centre + Vector(offset)
            camera.rotation_euler = [math.radians(a) for a in euler]
        else:
            camera_data.type = "PERSP"
            far = extent * 2.4
            camera_data.sensor_fit = "VERTICAL"
            camera_data.angle = 2 * math.atan((extent * MARGIN * 0.5) / far)
            direction = Vector(offset).normalized()
            camera.location = centre + direction * far
            camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        camera_data.clip_start = extent * 0.01
        camera_data.clip_end = extent * 10
        file = f"{out}/{o['tag']}-view-{name}.png"
        scene.render.filepath = file
        bpy.ops.render.render(write_still=True)
        files.append(file)

    sheet = bpy.data.images.new("sheet", panel * 3, panel * 2)
    pixels = [0.0] * (panel * 3 * panel * 2 * 4)
    for index, file in enumerate(files):
        source = list(bpy.data.images.load(file).pixels)
        column, row = index % 3, index // 3
        base = (1 - row) * panel  # images are stored bottom-up
        for y in range(panel):
            start = y * panel * 4
            target = ((base + y) * panel * 3 + column * panel) * 4
            pixels[target:target + panel * 4] = source[start:start + panel * 4]
    sheet.pixels = pixels
    sheet.filepath_raw = f"{out}/{o['tag']}-sheet.png"
    sheet.file_format = "PNG"
    sheet.save()
    print("wrote", sheet.filepath_raw)


main()
