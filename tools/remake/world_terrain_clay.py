"""Clay renders of the terrain synthesis' concept meshes (out1-world).

    blender -b --factory-startup --python tools/remake/world_terrain_clay.py -- <concept folder> <new output folder>

The concept folder is what `world_terrain_synth.py concept` wrote: `jobs.json`
and one .npz a column (vertices in the export's basis, metres: x, y up, z).
Every column of a job is drawn in one grey clay on a flat floor, lit by a
raking sun, from the same two cameras: one at a Mech's eye height (12 m)
looking across the floor, one from above. A 12 m post stands at the foot for
scale. Cycles, a fixed seed.

Blender exits 0 when a script raises, so this prints a closing line,
`world_terrain_clay: N renders`, and leaves through os._exit(1) on failure.
"""
import json
import math
import os
import sys
import traceback
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(line_buffering=True)


def settings():
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        on = False
        for d in prefs.devices:
            d.use = d.type == "OPTIX"
            on = on or d.use
        if on:
            sc.cycles.device = "GPU"
    except Exception as e:
        print("world_terrain_clay: the CPU renders (", e, ")")
    sc.cycles.samples = 48
    sc.cycles.seed = 0
    sc.cycles.use_animated_seed = False
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_denoising = True
    sc.cycles.max_bounces = 2
    sc.render.resolution_x = 1280
    sc.render.resolution_y = 600
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    world = bpy.data.worlds.new("review")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.62, 0.66, 0.72, 1.0)
    bg.inputs[1].default_value = 0.55
    sc.world = world
    sun = bpy.data.objects.new("review.sun", bpy.data.lights.new("review.sun", "SUN"))
    sun.data.energy = 3.6
    sun.data.angle = math.radians(1.5)
    sc.collection.objects.link(sun)
    return sun


def material(name, colour):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*colour, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.9
    return m


def mesh_object(name, verts, faces, mat, smooth):
    me = bpy.data.meshes.new(name)
    # the export's (x, y up, z) to Blender's (x, -z, z up)
    co = np.stack([verts[:, 0], -verts[:, 2], verts[:, 1]], axis=1).astype(np.float32)
    me.vertices.add(len(co))
    me.vertices.foreach_set("co", co.reshape(-1))
    me.loops.add(faces.size)
    me.loops.foreach_set("vertex_index", faces.reshape(-1).astype(np.int32))
    me.polygons.add(len(faces))
    me.polygons.foreach_set("loop_start", np.arange(0, faces.size, 3, dtype=np.int32))
    me.polygons.foreach_set("loop_total", np.full(len(faces), 3, dtype=np.int32))
    me.update(calc_edges=True)
    me.validate()
    me.materials.append(mat)
    if smooth:
        me.polygons.foreach_set("use_smooth", np.ones(len(faces), dtype=bool))
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def weld(o):
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=0.005)
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    o.select_set(False)
    for p in o.data.polygons:
        p.use_smooth = True


def camera(name, eye, target, lens):
    cam = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    cam.data.lens = lens
    cam.data.clip_start = 0.5
    cam.data.clip_end = 30000.0
    cam.location = eye
    cam.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(cam)
    return cam


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    src, out = Path(argv[0]).resolve(), Path(argv[1]).resolve()
    if out.exists():
        print(f"{out} exists; this writes into a new folder")
        os._exit(2)
    out.mkdir(parents=True)
    jobs = json.loads((src / "jobs.json").read_text(encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sun = settings()
    clay = material("clay", (0.52, 0.50, 0.46))
    floor_mat = material("floor", (0.36, 0.38, 0.34))
    post_mat = material("post", (0.75, 0.25, 0.15))
    floor = mesh_object("floor", np.array([[-6000, 0, -6000], [6000, 0, -6000], [6000, 0, 6000], [-6000, 0, 6000]], dtype=float),
                        np.array([[0, 2, 1], [0, 3, 2]]), floor_mat, False)
    floor.location.z = -0.02
    done = 0
    rows = []
    for job, spec in jobs.items():
        mid = Vector((spec["middle"][0], -spec["middle"][1], 0.0))
        span, top = spec["span"], spec["top"]
        views = []
        for name, az, elev, dist, lens, aim in spec.get("views") or [
                ["ground", 215.0, None, 1.05, 32.0, 0.35], ["above", 215.0, 30.0, 1.25, 35.0, 0.2]]:
            a = math.radians(az)
            if elev is None:
                eye = mid + Vector((math.cos(a), math.sin(a), 0.0)) * span * dist
                eye.z = 12.0
            else:
                e = math.radians(elev)
                eye = mid + Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) * span * dist
            views.append((name, camera(f"{job}-{name}", eye, mid + Vector((0, 0, top * aim)), lens)))
        # the sun from the camera's left, low
        sun.rotation_euler = (math.radians(62.0), 0.0, math.radians(215.0 + 90.0 + 75.0))
        # a 12 m post at the foot, toward the camera
        a = math.radians(215.0 + 16.0)
        at = mid + Vector((math.cos(a), math.sin(a), 0.0)) * span * 0.56
        post_v = np.array([[x, y, z] for y in (0.0, 12.0) for x, z in ((-2, -2), (2, -2), (2, 2), (-2, 2))], dtype=float)
        post_v[:, 0] += at.x
        post_v[:, 2] += -at.y
        post_f = np.array([[0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7], [4, 5, 6], [4, 6, 7]])
        post = mesh_object(f"{job}-post", post_v, post_f, post_mat, False)
        objs = []
        for label, file in spec["columns"]:
            data = np.load(src / file)
            o = mesh_object(f"{job}-{file}", data["verts"], data["faces"], clay, False)
            if "original" not in file:
                weld(o)
            o.hide_render = True
            objs.append((label, file, o))
        for label, file, o in objs:
            o.hide_render = False
            for name, cam in views:
                path = out / f"{job}-{Path(file).stem.split('-', 1)[1]}-{name}.png"
                sc = bpy.context.scene
                sc.camera = cam
                sc.render.filepath = str(path)
                bpy.ops.render.render(write_still=True)
                rows.append({"job": job, "label": label, "view": name, "file": path.name})
                done += 1
            o.hide_render = True
        post.hide_render = True
        for _, _, o in objs:
            bpy.data.objects.remove(o)
    (out / "renders.json").write_text(json.dumps(rows, indent=1), encoding="utf-8")
    print(f"world_terrain_clay: {done} renders")
    sys.stdout.flush()


if __name__ == "__main__":
    try:
        main()
    except Exception:
        traceback.print_exc()
        print("world_terrain_clay: FAILED")
        sys.stdout.flush()
        os._exit(1)
