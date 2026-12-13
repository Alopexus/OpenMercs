"""The terrain sheets' review renders (stream W, W3s; docs/world-assets/sheets.md).

    blender -b --factory-startup --python tools/remake/world_sheet_review.py -- \
        <detail output folder> <views folder> <new output folder> [--only <poly>,...]

    python tools/remake/world_sheet_review_sheet.py <new output folder>

The detail folder is what `world_sheet_detail.py` wrote (its `blend/<poly>.blend`
holds the original and the remake); the views folder is what
`mercs-remake world-sheet-check --views` wrote: per sheet, `views.json` (two
cameras looking at the sheet's floor border nearest the play area, in the
sheet's own model space) and, under each camera, a patch of the floor's
relief, flat, at strength 1 and at the slope cap, carrying the map's floor
image as the game repeats it.

Each sheet is rendered from both cameras, the same camera for every column:

- `original-flat`: the original over the flat floor, as the game draws it;
- `original-cap`: the original over the relief at the cap;
- `remade-cap`: the remake over the relief at the cap;
- `remade-1`: the remake over the relief at strength 1 (the gentle start).

and each of the four again in clay (`<column>-clay-<view>`: one grey
material on everything, so the carving reads apart from the busy original
image), and `anchor-original-flat-close` once more, which must match its
first render to the pixel. Cycles on the CPU, a fixed seed, in RGB.

Blender exits 0 when a script raises, so this prints a closing line,
`world_sheet_review: N sheets rendered`, and leaves through os._exit(1) on
any failure.
"""
import json
import math
import os
import sys
import traceback
from pathlib import Path

import bpy
from mathutils import Vector

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(line_buffering=True)

UNIT = 0.01
COLUMNS = [("original-flat", "original", "flat"), ("original-cap", "original", "cap"),
           ("remade-cap", "remade", "cap"), ("remade-1", "remade", "1")]


def blender_metres(p):
    """A glTF-axes point in archive units, in Blender metres (x, -z, y)."""
    return Vector((p[0] * UNIT, -p[2] * UNIT, p[1] * UNIT))


def settings():
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 32
    sc.cycles.seed = 0
    sc.cycles.use_animated_seed = False
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
    sc.cycles.max_bounces = 4
    sc.render.resolution_x = 960
    sc.render.resolution_y = 600
    sc.render.film_transparent = False
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    world = bpy.data.worlds.new("review")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.55, 0.6, 0.68, 1.0)
    bg.inputs[1].default_value = 0.8
    sc.world = world
    sun = bpy.data.objects.new("review.sun", bpy.data.lights.new("review.sun", "SUN"))
    sun.data.energy = 3.0
    sun.data.angle = math.radians(1.5)
    sc.collection.objects.link(sun)
    clay = bpy.data.materials.new("review.clay")
    clay.use_nodes = True
    bsdf = clay.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.36, 0.34, 0.32, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.95
    cam = bpy.data.objects.new("review.camera", bpy.data.cameras.new("review.camera"))
    cam.data.lens = 24.0
    cam.data.clip_start = 0.5
    cam.data.clip_end = 30000.0
    sc.collection.objects.link(cam)
    sc.camera = cam
    return cam, sun


def import_patch(path, name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    col = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(col)
    for o in new:
        for c in o.users_collection:
            c.objects.unlink(o)
        col.objects.link(o)
    return col


def one_sheet(blend, views_dir, out):
    bpy.ops.wm.open_mainfile(filepath=str(blend))
    cam, sun = settings()
    views = json.loads((views_dir / "views.json").read_text(encoding="utf-8"))
    poly = views["poly"]
    hands = {}
    for col in bpy.data.collections:
        if col.name.startswith("original "):
            hands["original"] = col
        elif col.name.startswith("remade "):
            hands["remade"] = col
    if set(hands) != {"original", "remade"}:
        raise ValueError(f"{blend}: no original and remade collections")
    folder = out / "renders" / poly.lower()
    folder.mkdir(parents=True, exist_ok=False)
    written = []
    for camera in views["cameras"]:
        floors = {k: import_patch(views_dir / v, f"floor {camera['name']} {k}")
                  for k, v in camera["patches"].items()}
        eye = blender_metres(camera["from"])
        target = blender_metres(camera["to"])
        cam.location = eye
        cam.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
        # A raking sun from the camera's left, low and across the wall, so
        # carving and relief cast shadows: it travels mostly to the right,
        # a little away from the camera, and down.
        forward = Vector(((target - eye).x, (target - eye).y, 0.0)).normalized()
        right = Vector((forward.y, -forward.x, 0.0))
        travel = (right * 0.85 + forward * 0.35 + Vector((0.0, 0.0, -0.45))).normalized()
        sun.rotation_euler = travel.to_track_quat("-Z", "Y").to_euler()
        shots = [(f"{name}-{camera['name']}", hand, floor, False) for name, hand, floor in COLUMNS]
        shots += [(f"{name}-clay-{camera['name']}", hand, floor, True)
                  for name, hand, floor in COLUMNS]
        if camera["name"] == "close":
            shots.append(("anchor-original-flat-close", "original", "flat", False))
        layer = bpy.context.scene.view_layers[0]
        for label, hand, floor, grey in shots:
            layer.material_override = bpy.data.materials["review.clay"] if grey else None
            for k, col in hands.items():
                col.hide_render = k != hand
            for k, col in floors.items():
                col.hide_render = k != floor
            path = folder / f"{label}.png"
            bpy.context.scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            written.append(path.relative_to(out).as_posix())
        for col in floors.values():
            for o in list(col.objects):
                bpy.data.objects.remove(o, do_unlink=True)
            bpy.data.collections.remove(col)
    return {"poly": poly, "renders": written, "views": [c["name"] for c in views["cameras"]],
            "relief_amplitude_m": views.get("relief_amplitude_m"),
            "floor_image": views.get("floor_image")}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = None
    if "--only" in argv:
        i = argv.index("--only")
        only = {p.strip().upper() for p in argv[i + 1].split(",")}
        del argv[i:i + 2]
    if len(argv) != 3:
        print(__doc__)
        os._exit(2)
    detail, views, out = (Path(a).resolve() for a in argv)
    if out.exists():
        print(f"{out} exists; this writes into a new folder")
        os._exit(2)
    out.mkdir(parents=True)
    summary = {"detail": str(detail), "views": str(views), "columns": [c[0] for c in COLUMNS],
               "sheets": []}
    failed = 0
    blends = sorted((detail / "blend").glob("*.blend"))
    blends = [b for b in blends if only is None or b.stem.upper() in only]
    for blend in blends:
        try:
            summary["sheets"].append(one_sheet(blend, views / blend.stem, out))
        except Exception:
            failed += 1
            print(f"{blend.stem}: FAILED")
            traceback.print_exc()
    (out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    if failed or not blends:
        print(f"world_sheet_review: {failed} of {len(blends)} sheets FAILED")
        sys.stdout.flush()
        os._exit(1)
    print(f"world_sheet_review: {len(blends)} sheets rendered")
    sys.stdout.flush()


if __name__ == "__main__":
    main()
