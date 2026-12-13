"""Turn a world-export block GLB into the reference compare_models.py reads.

Usage: blender -b --factory-startup --python block_reference.py -- <block.glb> <fresh out dir>

Writes <out>/original.obj (v/f lines in the archive's axes, y up, as the
chassis turnaround writes them) and <out>/parts.json ({"bounds": {min, max}}
in the same axes, plus the drawn objects' names). Collision objects are left
out. Blender exits 0 when a script raises: the log ends with DONE.
"""
import json
import sys
from pathlib import Path

import bpy

args = sys.argv[sys.argv.index("--") + 1:]
src, out = Path(args[0]), Path(args[1])
assert not out.exists(), "give a fresh output folder"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(src))
objects = [o for o in bpy.context.scene.objects if o.type == "MESH"]
print("objects:", [(o.name, len(o.data.polygons)) for o in objects])
# world-export writes every alternative of the block's chain (b00 the nearest,
# b01, b02 the farther detail levels) and its collision; a mission draws b00 up close.
drawn = [o for o in objects if o.name.startswith("b00.")]
assert drawn, "no b00 object in %s" % src
lines, base, lo, hi = [], 1, [1e30] * 3, [-1e30] * 3
for obj in drawn:
    m = obj.matrix_world
    verts = []
    for v in obj.data.vertices:
        w = m @ v.co
        a = (w.x, w.z, -w.y)  # Blender z up -> archive y up
        verts.append(a)
        lo = [min(lo[i], a[i]) for i in range(3)]
        hi = [max(hi[i], a[i]) for i in range(3)]
    lines += ["v %.4f %.4f %.4f" % a for a in verts]
    lines += ["f " + " ".join(str(base + i) for i in p.vertices) for p in obj.data.polygons]
    base += len(verts)
out.mkdir(parents=True)
(out / "original.obj").write_text("# %s\n" % src.name + "\n".join(lines) + "\n")
(out / "parts.json").write_text(json.dumps(dict(source=str(src), objects=[o.name for o in drawn],
                                                bounds=dict(min=lo, max=hi)), indent=1))
print("drawn", [o.name for o in drawn], "bounds", lo, hi)
print("DONE", out)
