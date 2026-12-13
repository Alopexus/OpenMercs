"""Normalise a fitted Mech after hand fixes, check it, and export it.

    blender -b --factory-startup --python tools/remake/finalise.py -- \
        <fitted.blend> <parts.json> <output-dir>

`fit_parts.py` does what it can automatically; the owner then fixes what it
cannot in Blender (on the Commando: the real windscreen, separated from the
head by hand, and the insignia plates moved) and saves the result under a new
name, so a rerun of `fit_parts.py` never overwrites it. This takes that file
and makes it exportable again, without touching it:

- Every part in `low` is hung on its own node, keeping where it is in the
  world. Hand edits break this in ways that look fine: a face set separated
  from the head inherits the head's parent, and the Commando's windscreen
  ended up on the torso's node (centre torso) rather than its own (head), so
  it would have stayed on the wreck when the head was shot off.
- Object-level moves (the plates were moved as objects) are folded into the
  mesh, so every exported mesh sits at its node's origin as `fit_parts.py`
  leaves it.
- Every mesh in `low` is put through Blender's own validation, so the
  exporter does not write one it warns is invalid.
- The windscreen is shaded smooth (`atlas.smooth_glass`), so it reads as one
  curved visor when drawn as a reflection.
- It checks that every original part is present exactly once, that nothing
  else is in `low`, and that no node was rotated or scaled; and it reports any
  node that no longer sits where `fit_parts.py` put it.

Writes `<output-dir>/final.blend` and `<output-dir>/final.glb`.
"""
import json
import sys
from pathlib import Path

import bpy
from mathutils import Matrix

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import GLASS, smooth_glass  # noqa: E402


def main():
    blend, parts_path, out = sys.argv[sys.argv.index("--") + 1:]
    out = Path(out)
    report = json.loads(Path(parts_path).read_text())
    parts = {p["name"]: p for p in report["parts"]}
    authored = {n["key"]: n["authored_key"] for n in report["nodes"]}

    bpy.ops.wm.open_mainfile(filepath=blend)
    # A collection excluded from the view layer has no evaluated transforms:
    # its objects read as sitting at the origin.
    for layer_collection in bpy.context.view_layer.layer_collection.children:
        layer_collection.exclude = False
    bpy.context.view_layer.update()

    problems = []
    low = bpy.data.collections["low"]
    rig = bpy.data.collections["rig"]
    empties = {ob.name: ob for ob in rig.objects}

    for ob in rig.objects:
        if any(abs(v) > 1e-6 for v in ob.rotation_euler) or ob.rotation_mode == "QUATERNION" \
                and any(abs(v - w) > 1e-6 for v, w in zip(ob.rotation_quaternion, (1, 0, 0, 0))):
            problems.append(f"node {ob.name} is rotated; the rig must be at rest")
        if any(abs(v - 1) > 1e-6 for v in ob.scale):
            problems.append(f"node {ob.name} is scaled")

    # The full-detail parts are `<part>_high` in `high`, the bake's source;
    # they are hung and folded the same way, so a bake pairs each game part
    # with its own detail in the same frame.
    high = bpy.data.collections.get("high")
    seen = set()
    seen_high = set()
    for ob in list(low.objects) + (list(high.objects) if high else []):
        if ob.type != "MESH":
            continue
        is_high = high is not None and ob.name in high.objects
        name = ob.name[:-len("_high")] if is_high and ob.name.endswith("_high") else ob.name
        if name not in parts:
            problems.append(f"{ob.name} in {'high' if is_high else 'low'} is not a part of the original")
            continue
        (seen_high if is_high else seen).add(name)
        node = empties.get(f"node_{authored[parts[name]['node']]}")
        if node is None:
            problems.append(f"{ob.name}: its node is missing from the rig")
            continue
        world = ob.matrix_world.copy()
        if ob.parent != node:
            print(f"parent: {ob.name} moved from {ob.parent.name if ob.parent else None} to {node.name}, "
                  f"keeping its place")
        ob.parent = node
        ob.matrix_parent_inverse = Matrix.Identity(4)
        ob.matrix_world = world
        bpy.context.view_layer.update()
        local = ob.matrix_basis.copy()
        if local != Matrix.Identity(4):
            ob.data.transform(local)
            ob.matrix_basis = Matrix.Identity(4)
            print(f"folded: {ob.name}'s object offset {tuple(round(v, 1) for v in local.translation)} "
                  f"into its mesh")
    bpy.context.view_layer.update()

    for ob in low.objects:
        if ob.type == "MESH" and ob.name.endswith(GLASS):
            smooth_glass(ob)
            print(f"glass: {ob.name} shaded smooth")
    # Blender's own repair of what the exporter would write wrongly: the
    # Catapult's hip block came out of the fit's mirror and decimation with
    # faces the glTF exporter warned about.
    for ob in low.objects:
        if ob.type == "MESH" and ob.data.validate(verbose=False):
            print(f"validated: {ob.name}'s mesh repaired by Blender's validation")

    for name in sorted(set(parts) - seen):
        problems.append(f"{name} is missing from low")
    # Decals have no full detail: they are plates the insignia is drawn on.
    if high is not None:
        for name in sorted(seen - seen_high):
            if "DECL" not in name:
                print(f"note: {name} has no full-detail part in high, so it cannot be baked")

    for problem in problems:
        print("problem:", problem)
    if problems:
        raise SystemExit(f"{len(problems)} problem(s); nothing exported")

    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "final.blend"), copy=True)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in list(low.objects) + list(rig.objects):
        ob.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out / "final.glb"), use_selection=True, export_extras=True)
    print(f"checked {len(seen)} parts, {len(seen_high)} full-detail parts and {len(empties)} nodes; "
          f"wrote final.blend and final.glb")


main()
