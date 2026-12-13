"""The bore's cut, in headless Blender (`bore.py`'s `cut` runs this):

    blender -b --factory-startup -t 2 --python bore_blender.py -- in.npz out.npz

`in.npz`: the mountain closed into a solid and the solids to take out of
it, each as points (x, y up, z; metres), triangles and a part number a
triangle. The exact boolean takes each cutter out in turn, then puts back
each solid a job names to put back (`adds`: a cave's fallen blocks); everything
under the floor (y < 0) is then cut away, which removes the mountain's own
underside and the cutters' with it and leaves the walls' feet on the
floor. `out.npz`: the vertices, the triangles and each triangle's part,
with a report.

A face's part rides through the boolean as its material's index: every
object carries the same slots in the same order, and the modifier's
index-based material mode keeps a face's index.
"""
import json
import sys

import bmesh
import bpy
import numpy as np

sys.stdout.reconfigure(line_buffering=True)
PARTS = 7


def to_blender(v):
    # x, y up, z  ->  x, -z, y: a turn, so every winding keeps its side
    return np.stack([v[:, 0], -v[:, 2], v[:, 1]], axis=1)


def from_blender(v):
    return np.stack([v[:, 0], v[:, 2], -v[:, 1]], axis=1)


def make(name, v, f, parts, materials):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(to_blender(np.asarray(v, dtype=np.float64)).tolist(), [], np.asarray(f).tolist())
    mesh.update()
    for m in materials:
        mesh.materials.append(m)
    mesh.polygons.foreach_set('material_index', np.asarray(parts, dtype=np.int32))
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def open_edges(f):
    e = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), axis=1)
    uniq, counts = np.unique(e, axis=0, return_counts=True)
    return uniq[counts == 1], int((counts > 2).sum())


def main():
    argv = sys.argv[sys.argv.index('--') + 1:]
    z = np.load(argv[0])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    materials = [bpy.data.materials.new(f'part{k}') for k in range(PARTS)]
    mountain = make('mountain', z['mountain_v'], z['mountain_f'], z['mountain_p'], materials)
    before, many = open_edges(z['mountain_f'])
    print(f'bore_blender: the mountain {len(z["mountain_v"])} points, {len(z["mountain_f"])} triangles, '
          f'{len(before)} open edges, {many} edges of three faces or more')
    if len(before) or many:
        raise RuntimeError('the mountain is not a closed solid')
    for k in range(int(z['cutters'])):
        f = z[f'cut{k}_f']
        loose, many = open_edges(f)
        if len(loose) or many:
            raise RuntimeError(f'cutter {k} is not a closed solid: {len(loose)} open edges')
        cutter = make(f'cut{k}', z[f'cut{k}_v'], f, z[f'cut{k}_p'], materials)
        mod = mountain.modifiers.new(f'cut{k}', 'BOOLEAN')
        mod.operation = 'DIFFERENCE'
        mod.solver = 'EXACT'
        mod.object = cutter
        mod.material_mode = 'INDEX'
        cutter.hide_render = True
    # solids put back after the cuts (a cave's fallen blocks), where a job names any
    for k in range(int(z['adds']) if 'adds' in z.files else 0):
        f = z[f'add{k}_f']
        loose, many = open_edges(f)
        if len(loose) or many:
            raise RuntimeError(f'the solid {k} to put back is not closed: {len(loose)} open edges')
        block = make(f'add{k}', z[f'add{k}_v'], f, z[f'add{k}_p'], materials)
        mod = mountain.modifiers.new(f'add{k}', 'BOOLEAN')
        mod.operation = 'UNION'
        mod.solver = 'EXACT'
        mod.object = block
        mod.material_mode = 'INDEX'
        block.hide_render = True
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    result = bpy.data.meshes.new_from_object(mountain.evaluated_get(graph))
    print(f'bore_blender: after the cuts {len(result.vertices)} vertices, {len(result.polygons)} faces')

    bm = bmesh.new()
    bm.from_mesh(result)
    # everything under the floor goes: plane z = 0 in Blender, its normal up,
    # the inner side the one behind it
    geom = list(bm.verts) + list(bm.edges) + list(bm.faces)
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=(0.0, 0.0, 0.0), plane_no=(0.0, 0.0, 1.0),
                           clear_inner=True, clear_outer=False)
    bmesh.ops.triangulate(bm, faces=list(bm.faces), quad_method='BEAUTY', ngon_method='BEAUTY')
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    v = np.array([vert.co[:] for vert in bm.verts], dtype=np.float64).reshape(-1, 3)
    f = np.array([[c.index for c in face.verts] for face in bm.faces], dtype=np.int64).reshape(-1, 3)
    p = np.array([face.material_index for face in bm.faces], dtype=np.int64)
    bm.free()
    v = from_blender(v)
    loose, many = open_edges(f)
    off_floor = int((np.abs(v[loose][:, :, 1]).max(axis=1) > 1e-4).sum()) if len(loose) else 0
    report = {
        'blender': bpy.app.version_string,
        'vertices': int(len(v)), 'triangles': int(len(f)),
        'triangles_by_part': {str(k): int((p == k).sum()) for k in range(PARTS)},
        'open_edges': int(len(loose)), 'open_edges_off_the_floor': off_floor, 'edges_of_three_faces': many,
        'lowest_m': float(v[:, 1].min()) if len(v) else 0.0,
    }
    print('bore_blender: ' + json.dumps(report))
    np.savez(argv[1], v=v, f=f, p=p, report=json.dumps(report))
    print('bore_blender: done')


main()
