"""Clay renders of remade ground sheets beside their originals (L8: lut4's
valley; docs/world-assets/lut4-valley.md).

    blender -b --factory-startup --python tools/remake/world_ground_review.py -- \
        <detail output folder> <new output folder> [--focus <x,z>] [--only <poly>,...]
        [--build-scale <x,y,z>]

    python tools/remake/world_ground_review_sheet.py <new output folder>

The detail folder is what `world_sheet_detail.py` wrote: its
`blend/<poly>.blend` holds the original (`original <poly>`) and the remake
(`remade <poly>`). Every sheet is drawn in clay (one grey material, so the
geometry reads apart from any image), lit by a raking sun, from **three
sides** twice: the whole sheet from 35 degrees up at azimuths 30, 150 and
270, and a close view 650 m out and 18 degrees up at the same azimuths,
looking at `--focus` (the play area's middle, in the sheet's glTF model
space, metres: `x,z`; by default the sheet's steepest original face nearest
its middle). Each view is rendered for the original and the remake from the
same camera, and the original's first view once more as `anchor`, which
must match its first render to the pixel. Cycles on the CPU, a fixed seed.
`--build-scale` (L9a; glTF axes, tra1's dunes `1,5,1`) draws both as every
scene places them, so a block authored flatter than it stands reads as it
does in the game.

Blender exits 0 when a script raises, so this prints a closing line,
`world_ground_review: N sheets rendered`, and leaves through os._exit(1) on
any failure.
"""
import json
import math
import os
import sys
import traceback
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(line_buffering=True)

AZIMUTHS = (30.0, 150.0, 270.0)


def settings(sun_azimuth):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 16
    sc.cycles.seed = 0
    sc.cycles.use_animated_seed = False
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
    sc.cycles.max_bounces = 2
    sc.render.resolution_x = 960
    sc.render.resolution_y = 540
    sc.render.film_transparent = False
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    world = bpy.data.worlds.new("review")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.62, 0.66, 0.72, 1.0)
    bg.inputs[1].default_value = 0.6
    sc.world = world
    sun = bpy.data.objects.new("review.sun", bpy.data.lights.new("review.sun", "SUN"))
    sun.data.energy = 3.5
    sun.data.angle = math.radians(1.0)
    sun.rotation_euler = (math.radians(62.0), 0.0, math.radians(sun_azimuth))
    sc.collection.objects.link(sun)
    clay = bpy.data.materials.new("review.clay")
    clay.use_nodes = True
    bsdf = clay.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.5, 0.48, 0.45, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.9
    return clay


def meshes(collection):
    out = []
    for o in collection.all_objects:
        if o.type == "MESH" and not o.hide_render:
            out.append(o)
    return out


def bounds(objs):
    lo = Vector((math.inf,) * 3)
    hi = Vector((-math.inf,) * 3)
    for o in objs:
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    return lo, hi


def steepest_near_middle(objs):
    """The middle of the steepest face nearest the sheet's middle, world."""
    lo, hi = bounds(objs)
    middle = (lo + hi) * 0.5
    best = None
    for o in objs:
        m = o.matrix_world
        for p in o.data.polygons:
            n = (m.to_3x3() @ p.normal).normalized()
            slope = math.degrees(math.acos(min(1.0, abs(n.z))))
            if slope < 30.0:
                continue
            c = m @ p.center
            d = (Vector((c.x, c.y)) - Vector((middle.x, middle.y))).length
            if best is None or d < best[0]:
                best = (d, c)
    return best[1] if best else middle


def camera(name, eye, target, lens=35.0):
    cam = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    cam.data.lens = lens
    cam.data.clip_start = 1.0
    cam.data.clip_end = 30000.0
    cam.location = eye
    direction = target - eye
    cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(cam)
    return cam


def render(path, cam):
    sc = bpy.context.scene
    sc.camera = cam
    sc.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def one(blend, out, focus, rows, build_scale=None):
    bpy.ops.wm.open_mainfile(filepath=str(blend))
    poly = blend.stem.upper()
    original = bpy.data.collections[f"original {poly}"]
    remade = bpy.data.collections[f"remade {poly}"]
    clay = settings(225.0)
    o_objs, r_objs = meshes(original), meshes(remade)
    if build_scale is not None:
        # glTF (x, y up, z) to Blender (x, -z, y up): scale the world z by y.
        bpy.context.view_layer.update()
        s = Matrix.Diagonal((build_scale[0], build_scale[2], build_scale[1], 1.0))
        worlds = [(o, s @ o.matrix_world) for o in o_objs + r_objs]
        for o, w in worlds:
            o.matrix_world = w
        bpy.context.view_layer.update()
    for o in o_objs + r_objs:
        o.data.materials.clear()
        o.data.materials.append(clay)
    lo, hi = bounds(o_objs)
    middle = (lo + hi) * 0.5
    span = max(hi.x - lo.x, hi.y - lo.y)
    if focus is not None:
        # glTF model space (x, z) metres to Blender world: (x, -z), the
        # import's own 0.01 scale already in the objects' matrices.
        target = Vector((focus[0], -focus[1], 0.0))
        target.z = middle.z * 0.3
    else:
        target = steepest_near_middle(o_objs)
    views = []
    for az in AZIMUTHS:
        a = math.radians(az)
        e = math.radians(35.0)
        dist = span * 0.95
        eye = middle + Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) * dist
        views.append((f"whole-{int(az):03d}", camera(f"whole-{az}", eye, middle, 35.0)))
    for az in AZIMUTHS:
        a = math.radians(az)
        e = math.radians(18.0)
        eye = target + Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) * 650.0
        views.append((f"close-{int(az):03d}", camera(f"close-{az}", eye, target, 35.0)))
    folder = out / poly.lower()
    folder.mkdir(parents=True, exist_ok=False)
    for which, objs, others in (("original", o_objs, r_objs), ("remade", r_objs, o_objs)):
        for o in objs:
            o.hide_render = False
        for o in others:
            o.hide_render = True
        for name, cam in views:
            render(folder / f"{which}-{name}.png", cam)
            rows.append({"poly": poly, "which": which, "view": name})
        if which == "original":
            render(folder / "anchor.png", views[0][1])
    meta = {"poly": poly, "target_world_m": list(target), "middle_world_m": list(middle),
            "span_m": span, "views": [n for n, _ in views]}
    (folder / "views.json").write_text(json.dumps(meta, indent=2), encoding="utf-8")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = None
    focus = None
    if "--only" in argv:
        i = argv.index("--only")
        only = {p.strip().upper() for p in argv[i + 1].split(",")}
        del argv[i:i + 2]
    if "--focus" in argv:
        i = argv.index("--focus")
        focus = [float(v) for v in argv[i + 1].split(",")]
        del argv[i:i + 2]
    build_scale = None
    if "--build-scale" in argv:
        i = argv.index("--build-scale")
        build_scale = [float(v) for v in argv[i + 1].split(",")]
        del argv[i:i + 2]
    if len(argv) != 2:
        print(__doc__)
        os._exit(2)
    detail, out = (Path(a).resolve() for a in argv)
    if out.exists():
        print(f"{out} exists; this writes into a new folder")
        os._exit(2)
    out.mkdir(parents=True)
    rows = []
    blends = sorted((detail / "blend").glob("*.blend"))
    done = 0
    try:
        for blend in blends:
            if only is not None and blend.stem.upper() not in only:
                continue
            one(blend, out, focus, rows, build_scale)
            done += 1
    except Exception:
        traceback.print_exc()
        print("world_ground_review: FAILED")
        sys.stdout.flush()
        os._exit(1)
    (out / "renders.json").write_text(json.dumps(rows, indent=1), encoding="utf-8")
    print(f"world_ground_review: {done} sheets rendered")
    sys.stdout.flush()


if __name__ == "__main__":
    main()
