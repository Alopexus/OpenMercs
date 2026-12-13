"""Package a painted static model (a DropShip, a structure) for the game.

    blender -b --factory-startup --python tools/remake/export_static.py -- \
        <baked-dir> <export.glb> <out-dir> <palette>=<painted-dir> [<palette>=<painted-dir> ...]

`<baked-dir>` is `bake.py`'s (its `baked.blend`'s `low` collection holds the
one game mesh, `HULL`, in the block's own frame: `prepare_static.py` placed
it on the world export's file of the same block); `<export.glb>` is
`mercs-remake world-export`'s file of the block, whose root node carries
the `POLY` name and the geometry key the client pairs by
(`mercs_assets::geometry_key`); each `<palette>=<painted-dir>` is
`material.py --recipe ... --palette <palette>`'s output.

Writes `<out-dir>/`: `model.glb` (the game mesh as `export.py` writes a
Mech's: positions, normals and UVs, no materials, the node unmoved, so its
glTF positions are the block's own archive units in the export's basis),
`normal.png`, `orm.png` and `paint_mask.png` (one set: the palettes differ
in colour alone, which `material.py` keeps so), `albedo-<palette>.png` per
palette, and `remake.json`. The client (`crate::remade_statics`) draws the
model at every placement of the block, a placement's palette by its order
among the scene's placements of it.
"""
import hashlib
import json
import shutil
import struct
import sys
from pathlib import Path

import bpy

FORMAT = "openmercs-remade-static-1"
SHARED = ("normal.png",)                       # from the bake
SAME_ACROSS = ("orm.png", "paint_mask.png")    # from the paint, identical across palettes

args = sys.argv[sys.argv.index("--") + 1:]
baked, export_glb, out = Path(args[0]), Path(args[1]), Path(args[2])
palettes = [a.split("=", 1) for a in args[3:]]
assert palettes, "give at least one <palette>=<painted-dir>"
assert not out.exists(), "give a fresh output folder"

# The block's name and key, from the world export's root node.
data = export_glb.read_bytes()
length = struct.unpack("<I", data[12:16])[0]
gltf = json.loads(data[20:20 + length])
roots = [n for n in gltf["nodes"] if "geometry_key" in (n.get("extras") or {})]
assert len(roots) == 1, f"{export_glb}: {len(roots)} nodes carry a geometry key"
key = roots[0]["extras"]["geometry_key"]
poly = (roots[0]["extras"].get("poly") or roots[0].get("name") or "").upper()
assert len(key) == 64 and poly, f"{export_glb}: no poly or key"

# Every palette's ORM and paint mask must be the same: one set is shipped.
first = Path(palettes[0][1])
for name in SAME_ACROSS:
    want = hashlib.sha256((first / name).read_bytes()).hexdigest()
    for palette, folder in palettes[1:]:
        got = hashlib.sha256((Path(folder) / name).read_bytes()).hexdigest()
        assert got == want, f"{name} differs between {palettes[0][0]} and {palette}"

bpy.ops.wm.open_mainfile(filepath=str(baked / "baked.blend"))
low = [o for o in bpy.data.collections["low"].objects if o.type == "MESH"]
assert len(low) == 1, f"expected one game mesh in low, found {[o.name for o in low]}"
hull = low[0]
assert hull.matrix_world.is_identity, f"{hull.name} is moved: its frame must be the block's"
hull.data.materials.clear()
for o in list(bpy.data.objects):
    if o is not hull:
        bpy.data.objects.remove(o)
triangles = sum(len(p.vertices) - 2 for p in hull.data.polygons)

out.mkdir(parents=True)
bpy.ops.object.select_all(action="DESELECT")
hull.select_set(True)
bpy.ops.export_scene.gltf(filepath=str(out / "model.glb"), use_selection=True, export_materials="NONE",
                          export_normals=True, export_texcoords=True, export_extras=False)
maps = {}
for name in SHARED:
    shutil.copyfile(baked / name, out / name)
for name in SAME_ACROSS:
    shutil.copyfile(first / name, out / name)
for palette, folder in palettes:
    shutil.copyfile(Path(folder) / "albedo.png", out / f"albedo-{palette}.png")
for path in sorted(out.glob("*.png")):
    image = bpy.data.images.load(str(path))
    maps[path.name] = list(image.size)
sizes = {tuple(v) for v in maps.values()}
assert len(sizes) == 1, f"the maps are not one size: {maps}"
(out / "remake.json").write_text(json.dumps({
    "format": FORMAT,
    "poly": poly,
    "geometry_key": key,
    "node": hull.name,
    "palettes": [p for p, _ in palettes],
    "triangles": triangles,
    "maps": maps,
}, indent=1) + "\n")
print(f"export_static: {poly} {triangles} triangles, palettes {[p for p, _ in palettes]}, maps {sorted(maps)}")
print("DONE", out)
