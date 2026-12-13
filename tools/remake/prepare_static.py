"""Make a static model (a vehicle or structure with no moving parts) ready for the bake.

    blender -b --factory-startup --python tools/remake/prepare_static.py -- \
        <meshy.glb> <reference parts.json> <output-dir> [--yaw DEG] [--triangles N] [--name HULL]

The Mech chain's bake (`bake.py`), zones (`zones.py`) and paint
(`material.py`) read `finalise.py`'s `final.blend`: game parts in a `low`
collection, each with its full detail as `<name>_high` in `high`, in archive
units with Blender's -y the archive's front (+z) and z up. A static model is
one part, so this writes that file directly:

- The Meshy model's meshes are joined and turned `--yaw` degrees about z
  (Meshy faces its own way; 0 keeps the GLB's front, which the review
  renders' front view shows).
- It is scaled so its height is the original's, stood on the ground (z = 0)
  and centred on the original's box in plan. One scale for all three axes:
  the footprint is reported against the original's, not forced to it.
- `high/<name>_high` is the full detail; `low/<name>` the same reduced by
  Blender's collapse decimation to `--triangles` (default 30,000),
  triangulated, every edge longer than `--max-edge` of the largest extent
  (default 0.03) split and the new vertices pulled onto the detail (see the comment
  where it is done: on a round hull, long edges leave texels unbaked).

`<reference parts.json>` is `block_reference.py`'s (bounds in metres, a
world block's) or a chassis turnaround's (archive units); `--units m|cm`
says which (default: a bounds height under 1,000 is metres).

Writes `final.blend` and `parts.json` (the original's bounds in archive
units, and the turnaround sheet's scale, which `zones.py` registers the
concept's views by: the world turnaround frames the five flat views on the
model's largest extent times MARGIN over a 768-pixel panel).
"""
import json
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

MARGIN = 1.12   # mercs-remake's orthographic margin (main.rs MARGIN)
PANEL = 768     # mercs-remake's panel side

args = sys.argv[sys.argv.index("--") + 1:]
opts = {"--yaw": "0", "--triangles": "30000", "--name": "HULL", "--units": None, "--max-edge": "0.03"}
positional = []
it = iter(args)
for a in it:
    if a in opts:
        opts[a] = next(it)
    else:
        positional.append(a)
src, ref_path, out = Path(positional[0]), Path(positional[1]), Path(positional[2])
assert not out.exists(), "give a fresh output folder"
yaw, target, name = float(opts["--yaw"]), int(opts["--triangles"]), opts["--name"]
max_edge = float(opts["--max-edge"])

ref = json.loads(ref_path.read_text())
lo, hi = ref["bounds"]["min"], ref["bounds"]["max"]
units = opts["--units"] or ("m" if hi[1] - lo[1] < 1000 else "cm")
k = 100.0 if units == "m" else 1.0
lo, hi = [v * k for v in lo], [v * k for v in hi]
height = hi[1] - lo[1]
print(f"original: {hi[0]-lo[0]:.0f} x {height:.0f} x {hi[2]-lo[2]:.0f} archive units (x, up, z)")

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(src))
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
for o in meshes:
    o.data.transform(o.matrix_world)
    o.matrix_world = Matrix.Identity(4)
bpy.ops.object.select_all(action="DESELECT")
for o in meshes:
    o.select_set(True)
bpy.context.view_layer.objects.active = meshes[0]
if len(meshes) > 1:
    bpy.ops.object.join()
model = bpy.context.view_layer.objects.active
for o in list(bpy.context.scene.objects):
    if o is not model:
        bpy.data.objects.remove(o)
mesh = model.data
mesh.transform(Matrix.Rotation(yaw * 3.141592653589793 / 180.0, 4, "Z"))
xs = [v.co.x for v in mesh.vertices]; ys = [v.co.y for v in mesh.vertices]; zs = [v.co.z for v in mesh.vertices]
scale = height / (max(zs) - min(zs))
# The original's box in Blender: x = archive x, y = -archive z, z = archive y.
cx, cy = (lo[0] + hi[0]) / 2, -(lo[2] + hi[2]) / 2
mesh.transform(Matrix.Translation((cx, cy, 0)) @ Matrix.Scale(scale, 4) @
               Matrix.Translation((-(min(xs) + max(xs)) / 2, -(min(ys) + max(ys)) / 2, -min(zs))))
xs = [v.co.x for v in mesh.vertices]; ys = [v.co.y for v in mesh.vertices]
fit = {"width_x": [round(max(xs) - min(xs)), round(hi[0] - lo[0])],
       "depth_z": [round(max(ys) - min(ys)), round(hi[2] - lo[2])], "height": round(height)}
print("fit (remade, original):", fit)

for coll_name in ("low", "high"):
    bpy.context.scene.collection.children.link(bpy.data.collections.new(coll_name))
high = model
high.name = high.data.name = name + "_high"
bpy.context.scene.collection.objects.unlink(high)
bpy.data.collections["high"].objects.link(high)
high_tris = sum(len(p.vertices) - 2 for p in high.data.polygons)

low = high.copy()
low.data = high.data.copy()
low.name = low.data.name = name
bpy.data.collections["low"].objects.link(low)
bpy.context.view_layer.objects.active = low
mod = low.modifiers.new("reduce", "DECIMATE")
mod.decimate_type = "COLLAPSE"
mod.ratio = min(1.0, target / max(high_tris, 1))
mod.use_collapse_triangulate = True
bpy.ops.object.modifier_apply(modifier=mod.name)
bm = bmesh.new(); bm.from_mesh(low.data)
bmesh.ops.triangulate(bm, faces=bm.faces[:])
# No long edges: collapse leaves its largest triangles on smooth curved areas,
# and a triangle's middle sags inside a curved hull by about L^2 / 8R (a
# 2,000-unit triangle on the 139 m DropShip's 50 m radius: 100 units), past
# the bake's cage, which bake.py measures at the vertices; those texels never
# baked (18% of v_bdrope's first bake), and the facet shows on the silhouette.
# So split every edge over MAX_EDGE of the height, then pull the new
# vertices onto the detail's surface.
# Of the largest extent, not the height: a flat hull (the 23 m tall, 87 m long
# shuttle) took 69-unit edges and 297,000 triangles by its height.
longest = max_edge * max(height, fit["width_x"][0], fit["depth_z"][0])
splits = 0
for _ in range(12):
    long_edges = [e for e in bm.edges if e.calc_length() > longest]
    if not long_edges:
        break
    splits += len(long_edges)
    bmesh.ops.subdivide_edges(bm, edges=long_edges, cuts=1, use_grid_fill=False)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
bm.to_mesh(low.data); bm.free()
wrap = low.modifiers.new("onto-detail", "SHRINKWRAP")
wrap.target = high
wrap.wrap_method = "NEAREST_SURFACEPOINT"
bpy.ops.object.modifier_apply(modifier=wrap.name)
print(f"split {splits} edges longer than {longest:.0f} units, and wrapped onto the detail")
low.data.validate()
for poly in low.data.polygons:
    poly.use_smooth = False
low.data.materials.clear(); high.data.materials.clear()
low_tris = len(low.data.polygons)
print(f"high {high_tris} triangles, low {low_tris}")

out.mkdir(parents=True)
extent = max(hi[i] - lo[i] for i in range(3))
(out / "parts.json").write_text(json.dumps({
    "source": str(src), "reference": str(ref_path), "yaw": yaw, "scale": scale, "fit": fit,
    "bounds": {"min": lo, "max": hi},
    "sheet": {"orthographic_units_per_pixel": extent * MARGIN / PANEL, "panel_pixels": PANEL},
    "triangles": {"high": high_tris, "low": low_tris},
}, indent=1))
bpy.ops.wm.save_as_mainfile(filepath=str(out / "final.blend"))
print("DONE", out)
