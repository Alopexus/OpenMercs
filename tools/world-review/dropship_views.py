"""Draw DropShip models side-on and from above, every one at one scale.

Wave 5's R13 (the owner on DropShips that circle: "The large ovaloid type
dropships typically land vertically and should not circle. However the
dropships that are capable of atmospheric flight (these look more like very
large aerotech craft) can run a patrol circle when idle also"): the contact
sheet he confirms the classification on. Headless only:

    blender -b --factory-startup --python tools/world-review/dropship_views.py -- <manifest.json> <out dir>

The manifest names the models: {"ortho_m": <metres across every frame>,
"pixels": <frame size>, "models": [{"label": ..., "path": <.obj | .glb>}]}.
An `.obj` is `mercs-remake turnaround`'s `original.obj` (archive units, y
up, the craft facing +z); a `.glb` is `mercs-remake world-export`'s (metres
through its root's scale, y up). Both arrive y up, so the craft's +z (its
nose, for an actor) lies along Blender's -y. Each is centred on its box and
drawn orthographically in flat grey with the studio light and outlines:
`<label>-side.png` from its right side (archive -x), nose to the right, and
`<label>-top.png` from above, nose up. `views.json` records each model's box
in metres. Nothing of the archive's is written but these pictures; they go
to the share, never to git.
"""

import json
import math
import sys

import bpy
from mathutils import Vector

sys.stdout.reconfigure(line_buffering=True)

args = sys.argv[sys.argv.index("--") + 1:]
manifest = json.load(open(args[0], encoding="utf-8"))
out = args[1].rstrip("/\\")
ortho = float(manifest["ortho_m"])
pixels = int(manifest.get("pixels", 640))

scene = bpy.context.scene
scene.render.engine = "BLENDER_WORKBENCH"
scene.display.shading.light = "STUDIO"
scene.display.shading.color_type = "SINGLE"
scene.display.shading.single_color = (0.62, 0.62, 0.64)
scene.display.shading.show_object_outline = True
scene.display.shading.show_cavity = True
scene.display.shading.show_shadows = False
scene.render.film_transparent = False
scene.render.resolution_x = pixels
scene.render.resolution_y = pixels
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
world = bpy.data.worlds.new("plain") if scene.world is None else scene.world
scene.world = world
world.color = (0.93, 0.93, 0.93)
scene.display.shading.background_type = "WORLD"

camera_data = bpy.data.cameras.new("eye")
camera_data.type = "ORTHO"
camera_data.ortho_scale = ortho
camera_data.clip_start = 0.1
camera_data.clip_end = 10_000.0
camera = bpy.data.objects.new("eye", camera_data)
scene.collection.objects.link(camera)
scene.camera = camera

records = []
for model in manifest["models"]:
    for o in list(bpy.data.objects):
        if o is not camera:
            bpy.data.objects.remove(o, do_unlink=True)
    path = model["path"]
    if path.lower().endswith(".obj"):
        bpy.ops.wm.obj_import(filepath=path, forward_axis="NEGATIVE_Z", up_axis="Y")
        scale = 0.01
    else:
        bpy.ops.import_scene.gltf(filepath=path)
        scale = 1.0
        # The nearest detail level alone ("b00."): the farther levels and
        # the colliders ("collision.box", "collision.triangles") would hide it.
        for o in list(bpy.data.objects):
            if o.type == "MESH" and not o.name.startswith("b00."):
                bpy.data.objects.remove(o, do_unlink=True)
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    roots = [o for o in bpy.data.objects if o.parent is None and o is not camera]
    for o in roots:
        if scale != 1.0:
            o.scale = (o.scale[0] * scale, o.scale[1] * scale, o.scale[2] * scale)
            o.location = o.location * scale
    bpy.context.view_layer.update()
    corners = [o.matrix_world @ Vector(v.co) for o in meshes for v in o.data.vertices]
    if not corners:
        raise SystemExit(f"{model['label']}: no vertices in {path}")
    low = Vector((min(c.x for c in corners), min(c.y for c in corners), min(c.z for c in corners)))
    high = Vector((max(c.x for c in corners), max(c.y for c in corners), max(c.z for c in corners)))
    centre = (low + high) / 2
    size = high - low
    # Side: from -x (the craft's right), looking along +x, up +z: the
    # image's right is -y, the nose.
    camera.location = centre - Vector((1_000.0, 0.0, 0.0))
    camera.rotation_euler = (math.radians(90), 0.0, math.radians(-90))
    scene.render.filepath = f"{out}/{model['label']}-side.png"
    bpy.ops.render.render(write_still=True)
    # Top: from +z, looking down, the image's up is -y, the nose.
    camera.location = centre + Vector((0.0, 0.0, 1_000.0))
    camera.rotation_euler = (0.0, 0.0, math.radians(180))
    scene.render.filepath = f"{out}/{model['label']}-top.png"
    bpy.ops.render.render(write_still=True)
    # Box in the archive's terms: x across, y up, z along (nose +z).
    records.append({
        "label": model["label"],
        "path": path,
        "across_m": round(size.x, 2),
        "up_m": round(size.z, 2),
        "along_m": round(size.y, 2),
        "triangles": sum(len(o.data.polygons) for o in meshes),
    })
    print(f"drawn {model['label']}: {records[-1]}")

json.dump({"ortho_m": ortho, "pixels": pixels, "models": records},
          open(f"{out}/views.json", "w", encoding="utf-8"), indent=1)
print("views done")
