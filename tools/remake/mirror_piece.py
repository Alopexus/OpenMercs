"""Replace one piece of a generated model with the mirror of another, before the fit.

    blender -b --factory-startup --python tools/remake/mirror_piece.py -- \
        <generated.glb> <out.glb> --replace <piece> --with <piece>

Meshy's auto-split gives a symmetric Mech its two sides as separate pieces,
generated apart, and one can come out worse than the other: the Catapult's
right launcher pod had one row of tubes off its grid, where the left pod's was
clean (the owner's note, 2026-09-27). The concept draws the two pods as mirror
images, so the good one mirrored across the model's centre plane is the
concept's other pod.

The centre plane is the middle of the whole model's box across `x` (glTF's
and Blender's `x` are both across the Mech). The mirror is a scale of -1 on
`x` applied to the mesh, with the faces' winding reversed so they still face
out. Everything else is written as it was read, positions only, so a watertight
piece stays watertight; the pieces keep their names,
the new one taking the replaced piece's, so a note naming it still holds.
"""
import sys

import bmesh
import bpy
from mathutils import Matrix


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    source, out = args[0], args[1]
    replace = args[args.index("--replace") + 1]
    keep = args[args.index("--with") + 1]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=source)
    bpy.context.view_layer.update()
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    names = {o.name: o for o in meshes}
    if replace not in names or keep not in names:
        raise SystemExit(f"no piece {replace!r} or {keep!r}; the pieces are {sorted(names)}")
    xs = [(o.matrix_world @ v.co).x for o in meshes for v in o.data.vertices]
    centre = (min(xs) + max(xs)) / 2

    old = names[replace]
    old_faces = len(old.data.polygons)
    bpy.data.objects.remove(old, do_unlink=True)

    good = names[keep]
    mirrored = good.copy()
    mirrored.data = good.data.copy()
    mirrored.name = replace
    mirrored.data.name = replace
    for collection in good.users_collection:
        collection.objects.link(mirrored)
    # Into world space, mirrored about x = centre, then the winding reversed.
    world = (Matrix.Translation((centre, 0, 0)) @ Matrix.Scale(-1, 4, (1, 0, 0))
             @ Matrix.Translation((-centre, 0, 0)) @ good.matrix_world)
    mirrored.parent = None
    mirrored.matrix_world = Matrix.Identity(4)
    mirrored.data.transform(world)
    mesh = bmesh.new()
    mesh.from_mesh(mirrored.data)
    bmesh.ops.reverse_faces(mesh, faces=mesh.faces)
    mesh.to_mesh(mirrored.data)
    mesh.free()
    mirrored.data.update()

    # Positions only: the exporter writes a vertex per corner wherever the
    # normals or the texture coordinates differ, and with them the first
    # Catapult export had every edge open (680,266 on a pod that read none),
    # which the fit's capping cannot fill. The fit works on the shape alone.
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_materials="NONE",
                              export_normals=False, export_texcoords=False)
    print(f"mirror_piece: {replace} ({old_faces} faces) replaced by {keep} mirrored "
          f"about x = {centre:.5f} ({len(mirrored.data.polygons)} faces); wrote {out}")


main()
