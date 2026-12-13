"""Bring exported world blocks into Blender, check their axes and scale, and
hand them back (stream W, task W2: docs/PLAN_ENHANCED_WORLD_AND_VR.md).

    blender -b --factory-startup --python tools/remake/world_block_roundtrip.py -- \
        <exported .glb or folder> <new output folder> [--blend]

    mercs-remake world-compare <exported .glb or folder> <output folder> --csv <file>

The input is what `mercs-remake world-export` writes (or `world-roundtrip`'s
`glb/` folder): one world block per file, in the archive's own placement axes
(x right, y up, z the authored z negated), its mesh data in archive units
under a root node scaled 0.01, so a viewer sees metres. See
`crates/mercs-remake/src/world_export.rs` for the layout.

For every .glb under the input, in one Blender process, one file at a time:

1. Import it into an empty scene. Blender's importer turns glTF's y-up into
   its own z-up: Blender (x, y, z) is metres (x, -z, y) of the export, so the
   authored front (+z as the archive stores it) is Blender's +y.
2. Check the axes and the scale against the file itself, read from its JSON
   rather than from what Blender imported: the root object carries scale
   0.01, and the world-space box over the drawn blocks' vertices, in metres,
   is the root's `drawn_extent` (archive units) mapped as above. A block
   placed at a build scale other than one is drawn that much larger in the
   game; the file holds the block's own geometry.
3. With `--blend`, save `<name>.blend` beside the output, the scene a detail
   pass starts from.
4. Export it back as .glb under the same relative path: y-up, positions only
   (no normals, which would split vertices further:
   headless-blender-transform-traps), extras and the `_VERTEX`, `_FACE` and
   `_TEXEL` attributes kept, loose vertices kept (the collision box is
   measured over every vertex), materials and images exported.

Then `mercs-remake world-compare` checks per face, not by vertex count
(Blender's exporter splits vertices wherever a corner's attributes differ),
that every triangle came back where it was, wound as it was, with its
material.

Blender exits 0 when a script raises, so this one prints a closing line,
`world_block_roundtrip: N files, all checked`, and leaves through os._exit(1)
on any failure. Check the exit status and look for `Traceback` in the log.
"""
import json
import os
import struct
import sys
import traceback
from pathlib import Path

import bpy

sys.stdout.reconfigure(line_buffering=True)

FORMAT = "openmercs-world-block"
UNIT_SCALE = 0.01
# The box is compared within four float steps of the coordinate (Blender
# holds and transforms vertices in 32-bit floats: the skydome's rim is
# 14 km out, where a step is a millimetre), and never tighter than 0.1 mm.
RELATIVE = 2.0 ** -21
FLOOR = 1e-4


def glb_json(path):
    """The JSON chunk of a .glb."""
    data = path.read_bytes()
    if data[:4] != b"glTF":
        raise ValueError(f"{path} is not a binary glTF")
    length, kind = struct.unpack_from("<I4s", data, 12)
    if kind != b"JSON":
        raise ValueError(f"{path}: the first chunk is not JSON")
    return json.loads(data[20:20 + length])


def to_blender(p):
    """Archive units in the export's axes to Blender metres."""
    return (p[0] * UNIT_SCALE, -p[2] * UNIT_SCALE, p[1] * UNIT_SCALE)


def expected(document):
    """The root's name, its drawn blocks' node names and their box in Blender
    metres, from the file."""
    nodes = document["nodes"]
    root = nodes[document["scenes"][document.get("scene", 0)]["nodes"][0]]
    extras = root.get("extras", {})
    if extras.get("format") != FORMAT:
        raise ValueError("the root node does not name the world-block format")
    drawn = [nodes[c]["name"] for c in root.get("children", [])
             if nodes[c].get("extras", {}).get("drawn")]
    extent = extras.get("drawn_extent")
    box = None
    if extent:
        a, b = to_blender(extent["min"]), to_blender(extent["max"])
        box = ([min(a[i], b[i]) for i in range(3)], [max(a[i], b[i]) for i in range(3)])
    return root["name"], drawn, box


def check(path, document):
    name, drawn, box = expected(document)
    bpy.context.view_layer.update()
    roots = [o for o in bpy.data.objects if o.parent is None]
    root = next((o for o in roots if o.name == name), None)
    if root is None:
        raise ValueError(f"no root object named {name}; roots: {[o.name for o in roots]}")
    scale = root.matrix_world.to_scale()
    if any(abs(s - UNIT_SCALE) > 1e-9 for s in scale):
        raise ValueError(f"the root's scale is {tuple(scale)}, not {UNIT_SCALE}")
    low = [float("inf")] * 3
    high = [float("-inf")] * 3
    found = 0
    for object_name in drawn:
        o = bpy.data.objects.get(object_name)
        if o is None:
            raise ValueError(f"the drawn block {object_name} did not import")
        found += 1
        if o.type != "MESH":
            continue
        m = o.matrix_world
        for v in o.data.vertices:
            w = m @ v.co
            for i in range(3):
                low[i] = min(low[i], w[i])
                high[i] = max(high[i], w[i])
    if box is None:
        if low[0] != float("inf"):
            raise ValueError("an empty block imported with vertices")
        return f"{found} drawn blocks, empty"
    worst = max(max(abs(low[i] - box[0][i]), abs(high[i] - box[1][i])) for i in range(3))
    reach = max(max(abs(c) for c in box[0]), max(abs(c) for c in box[1]))
    if worst > max(FLOOR, reach * RELATIVE):
        raise ValueError(f"the drawn box in Blender is {low}..{high}, expected {box[0]}..{box[1]}")
    size = [box[1][i] - box[0][i] for i in range(3)]
    return (f"{found} drawn blocks, box {size[0]:.2f} x {size[1]:.2f} x {size[2]:.2f} m "
            f"(Blender x, y, z), within {worst:.2e} m")


def roundtrip(source, out, blend):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    document = glb_json(source)
    report = check(source, document)
    out.parent.mkdir(parents=True, exist_ok=True)
    if blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(out.with_suffix(".blend")))
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", export_yup=True, export_apply=False,
        export_normals=False, export_texcoords=True, export_attributes=True,
        export_extras=True, export_materials="EXPORT", export_image_format="AUTO",
        use_mesh_vertices=True, use_selection=False, check_existing=False)
    return report


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    blend = "--blend" in argv
    paths = [a for a in argv if not a.startswith("--")]
    if len(paths) != 2:
        print(__doc__)
        os._exit(2)
    source, output = Path(paths[0]).resolve(), Path(paths[1]).resolve()
    if output.exists():
        print(f"{output} exists; this writes into a new folder")
        os._exit(2)
    if source.is_dir():
        files = sorted(source.rglob("*.glb"))
        pairs = [(f, output / f.relative_to(source)) for f in files]
    else:
        pairs = [(source, output / source.name)]
    if not pairs:
        print(f"no .glb under {source}")
        os._exit(2)
    failed = 0
    for src, out in pairs:
        try:
            print(f"{src.relative_to(source) if source.is_dir() else src.name}: {roundtrip(src, out, blend)}")
        except Exception:
            failed += 1
            print(f"{src}: FAILED")
            traceback.print_exc()
    if failed:
        print(f"world_block_roundtrip: {failed} of {len(pairs)} files FAILED")
        sys.stdout.flush()
        os._exit(1)
    print(f"world_block_roundtrip: {len(pairs)} files, all checked")


main()
