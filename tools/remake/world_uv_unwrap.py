"""UV-only W3 packages. Run with Blender 5.2 -b --factory-startup --python
this.py -- SOURCE_PACKAGES NEW_OUTPUT [--only POLY,...] [--tile-metres 16].
No glTF export: preserve ordered triangle position bits and all node transforms.
Only existing W3 packages are accepted; sources and the live Blender stay untouched.
"""
import argparse
import copy
import hashlib
import json
import math
from pathlib import Path
import struct
import sys
import traceback

import numpy as np

COMP = {5123: '<u2', 5125: '<u4', 5126: '<f4'}
WIDTH = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def read_glb(path):
    raw = Path(path).read_bytes()
    magic, version, length = struct.unpack_from('<4sII', raw)
    assert magic == b'glTF' and version == 2 and length == len(raw)
    size, tag = struct.unpack_from('<I4s', raw, 12)
    assert tag == b'JSON'
    doc = json.loads(raw[20:20 + size])
    size2, tag2 = struct.unpack_from('<I4s', raw, 20 + size)
    assert tag2 == b'BIN\0'
    return doc, bytearray(raw[28 + size:28 + size + size2])


def array(doc, blob, accessor):
    a = doc['accessors'][accessor]
    assert 'sparse' not in a and not a.get('normalized', False)
    v = doc['bufferViews'][a['bufferView']]
    dt = np.dtype(COMP[a['componentType']])
    width = WIDTH[a['type']]
    return np.ndarray((a['count'], width), dtype=dt, buffer=blob,
                      offset=v.get('byteOffset', 0) + a.get('byteOffset', 0),
                      strides=(v.get('byteStride', dt.itemsize * width), dt.itemsize)).copy()


def append_array(doc, blob, values, kind, component=5126):
    values = np.asarray(values, dtype=COMP[component])
    blob.extend(b'\0' * (-len(blob) % 4))
    doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': values.nbytes})
    blob.extend(values.tobytes())
    doc['accessors'].append({'bufferView': len(doc['bufferViews']) - 1,
                             'componentType': component, 'count': len(values), 'type': kind})
    return len(doc['accessors']) - 1


def write_glb(path, doc, blob):
    doc['buffers'][0]['byteLength'] = len(blob)
    js = json.dumps(doc, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    blob += b'\0' * (-len(blob) % 4)
    Path(path).write_bytes(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(blob)) +
                          struct.pack('<I4s', len(js), b'JSON') + js +
                          struct.pack('<I4s', len(blob), b'BIN\0') + blob)


def triangles(doc, blob):
    blocks = []
    for node in doc['nodes']:
        if 'mesh' not in node:
            continue
        parts = []
        for prim in doc['meshes'][node['mesh']]['primitives']:
            p = array(doc, blob, prim['attributes']['POSITION'])
            ix = array(doc, blob, prim['indices']).reshape(-1, 3)
            parts.append(p[ix])
        blocks.append((node['extras']['block_index'], np.concatenate(parts)))
    return sorted(blocks, key=lambda b: b[0])


def collision_digest(doc, blob):
    blocks = triangles(doc, blob)
    h = hashlib.sha256(b'OpenMercs sheet collision v1\0')
    h.update(struct.pack('<I', len(blocks)))
    for index, t in blocks:
        # Client loader drops exactly zero-area triangles before collision.
        precise = t.astype(np.float64)
        cross = np.cross(precise[:, 1] - precise[:, 0], precise[:, 2] - precise[:, 0])
        t = t[np.any(cross != 0, axis=1)]
        h.update(struct.pack('<II', index, len(t)))
        h.update(t.astype('<f4').tobytes())
    return h.hexdigest()


def metrics(p, uv):
    e, f = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
    length = np.linalg.norm(e, axis=1)
    x = np.sum(e * f, axis=1) / np.maximum(length, 1e-30)
    y = np.linalg.norm(np.cross(e, f), axis=1) / np.maximum(length, 1e-30)
    a, b = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    j = np.stack((a / np.maximum(length[:, None], 1e-30),
                  (b - a * (x / np.maximum(length, 1e-30))[:, None]) /
                  np.maximum(y[:, None], 1e-30)), axis=2)
    singular = np.linalg.svd(j, compute_uv=False)
    valid = y * length > 1e-12
    collapsed = valid & (singular[:, 1] < 1e-10)
    ratio = singular[:, 0] / np.maximum(singular[:, 1], 1e-30)
    good = valid & ~collapsed
    density = np.sqrt(singular[:, 0] * singular[:, 1])
    return {'triangles': len(p), 'collapsed': int(collapsed.sum()),
            'anisotropy_p50': float(np.median(ratio[good])) if good.any() else None,
            'anisotropy_p95': float(np.percentile(ratio[good], 95)) if good.any() else None,
            'uv_area': float(np.abs(a[:, 0]*b[:, 1]-a[:, 1]*b[:, 0]).sum()/2),
            'metres_per_tile_p05': float(np.percentile(1/density[good], 5)) if good.any() else None,
            'metres_per_tile_p50': float(np.median(1/density[good])) if good.any() else None,
            'metres_per_tile_p95': float(np.percentile(1/density[good], 95)) if good.any() else None}, ratio, collapsed


def unwrap_sheet(pos, indices, old_uv, tile, build_scale=(1.0, 1.0, 1.0)):
    import bpy
    import bmesh
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mesh = bpy.data.meshes.new('uv-calculation-only')
    # glTF y-up -> Blender z-up. Work in metres, with no object transform.
    p = pos[:, [0, 2, 1]].astype(np.float64) * [0.01, -0.01, 0.01]
    if tuple(build_scale) != (1.0, 1.0, 1.0):
        # L9a: as placed (tra1's dunes stand five times as high as authored).
        p = p * np.array([build_scale[0], build_scale[2], build_scale[1]], dtype=np.float64)
    mesh.from_pydata(p.tolist(), [], indices.tolist())
    mesh.update()
    obj = bpy.data.objects.new('uv-calculation-only', mesh)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    layer = mesh.uv_layers.new(name='UVMap')
    layer.data.foreach_set('uv', old_uv[indices].reshape(-1))
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.faces.ensure_lookup_table()
    parent = list(range(len(bm.faces)))
    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for edge in bm.edges:
        edge.seam = len(edge.link_faces) != 2 or edge.calc_face_angle(0) > math.radians(55)
        if not edge.seam:
            # Bound charts spatially: conformal unwrapping a kilometre ribbon
            # can preserve angles while crushing local texel density.
            cells = [tuple(math.floor(v / 64) for v in f.calc_center_median())
                     for f in edge.link_faces]
            edge.seam = cells[0] != cells[1]
        if not edge.seam:
            a, b = (root(f.index) for f in edge.link_faces)
            parent[b] = a
    groups = {}
    for f in bm.faces:
        groups.setdefault(root(f.index), []).append(f.index)
    bm.to_mesh(mesh)
    bm.free()
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.unwrap(method='ANGLE_BASED', margin=0.001)
    bpy.ops.object.mode_set(mode='OBJECT')
    result = np.empty(len(mesh.loops)*2, dtype=np.float32)
    mesh.uv_layers.active.data.foreach_get('uv', result)
    result = result.reshape(-1, 3, 2).astype(np.float64)
    pt = p[indices]
    area = np.linalg.norm(np.cross(pt[:, 1]-pt[:, 0], pt[:, 2]-pt[:, 0]), axis=1)/2
    for faces in groups.values():
        faces = np.asarray(faces)
        q = result[faces].reshape(-1, 2)
        xyz = pt[faces].reshape(-1, 3)
        centre = q.mean(axis=0)
        q -= centre
        # Rotate the chart so increasing elevation points up. Horizontal islands
        # instead orient +Y in Blender up. No arbitrary per-triangle rotation.
        axis = 2 if np.ptp(xyz[:, 2]) > 0.1 else 1
        gradient = np.linalg.lstsq(q, xyz[:, axis]-xyz[:, axis].mean(), rcond=None)[0]
        if np.linalg.norm(gradient) > 1e-10:
            up = gradient / np.linalg.norm(gradient)
            q = q @ np.array([[up[1], up[0]], [-up[0], up[1]]])
        tr = q.reshape(-1, 3, 2)
        a, b = tr[:, 1]-tr[:, 0], tr[:, 2]-tr[:, 0]
        uv_area = np.abs(a[:, 0]*b[:, 1]-a[:, 1]*b[:, 0]).sum()/2
        if uv_area > 1e-20:
            q *= math.sqrt(area[faces].sum()/uv_area)/tile
        # Tileable rock intentionally repeats outside 0..1; do not pack a
        # kilometre-long cliff into one texture. Shared chart retains continuity.
        result[faces] = q.reshape(-1, 3, 2)
    result[:, :, 1] *= -1  # glTF V grows down; elevation stays upright.
    return result.astype('<f4'), len(groups)


def repair_structure(pos, indices, old_uv):
    p = pos[indices].astype(np.float64)*0.01
    uv = old_uv[indices].copy()
    _, ratio, collapsed = metrics(p, uv)
    area = np.linalg.norm(np.cross(p[:, 1]-p[:, 0], p[:, 2]-p[:, 0]), axis=1)/2
    bad = collapsed | ((ratio > 20) & (area < 1.0))
    # Keep meaningful facade/window/door mapping exactly; only collapsed or
    # severely stretched reveal/trim triangles receive their own metric chart.
    for i in np.flatnonzero(bad):
        a, b = p[i, 1]-p[i, 0], p[i, 2]-p[i, 0]
        length = np.linalg.norm(a)
        normal = np.cross(a, b)
        if length < 1e-12 or np.linalg.norm(normal) < 1e-12:
            continue
        e = a/length
        f = np.cross(normal/np.linalg.norm(normal), e)
        q = np.array([[0, 0], [length, 0], [b@e, b@f]])
        # Match the longest surviving original UV edge's texel scale, bounded
        # to avoid a collapsed strip restoring the same huge stretch.
        edges = np.roll(p[i], -1, axis=0)-p[i]
        duv = np.roll(uv[i], -1, axis=0)-uv[i]
        edge = int(np.argmax(np.linalg.norm(duv, axis=1)))
        scale = np.linalg.norm(duv[edge])/max(np.linalg.norm(edges[edge]), 1e-12)
        scale = np.clip(scale, 1/64, 1)
        q = q*scale
        centre = uv[i].mean(axis=0)
        uv[i] = q-q.mean(axis=0)+(centre-np.floor(centre))
    # Tiny sliver faces can quantize a new chart to a line in float32.
    # Never trade a valid source mapping for that: preserve its exact bytes.
    _, new_ratio, new_collapsed = metrics(p, uv)
    reject = (~collapsed & new_collapsed) | (bad & ~collapsed & (new_ratio > ratio))
    uv[reject] = old_uv[indices][reject]
    return uv.astype('<f4'), int(np.any(uv != old_uv[indices], axis=(1, 2)).sum())


def rewrite_primitive(doc, blob, prim, corner_uv):
    # Deduplicate by original index AND UV bits. Every original corner keeps
    # its original non-UV attributes; only UV seam vertices may be duplicated.
    old_indices = array(doc, blob, prim['indices']).reshape(-1)
    remap, source, uvs, new_indices = {}, [], [], []
    for index, uv in zip(old_indices, corner_uv.reshape(-1, 2)):
        key = (int(index), uv.tobytes())
        if key not in remap:
            remap[key] = len(source)
            source.append(index)
            uvs.append(uv)
        new_indices.append(remap[key])
    for name, accessor in list(prim['attributes'].items()):
        a = doc['accessors'][accessor]
        values = np.asarray(uvs) if name == 'TEXCOORD_0' else array(doc, blob, accessor)[source]
        prim['attributes'][name] = append_array(doc, blob, values, a['type'], a['componentType'])
        if name == 'POSITION':
            doc['accessors'][-1]['min'] = values.min(axis=0).tolist()
            doc['accessors'][-1]['max'] = values.max(axis=0).tolist()
    prim['indices'] = append_array(doc, blob, np.asarray(new_indices).reshape(-1, 1), 'SCALAR', 5125)


def process(source, out, tile):
    meta = json.loads((source/'remake.json').read_text())
    assert meta['format'] == 'openmercs-world-remake'
    doc, blob = read_glb(source/'model.glb')
    before_doc, before_blob = copy.deepcopy(doc), bytes(blob)
    before = collision_digest(doc, blob)
    records = []
    sheet = meta.get('role') == 'terrain-sheet'
    # L9a: the detail pass's recipe names a block's build scale (glTF axes):
    # charted and measured as placed. At scale one nothing changes.
    scale = [float(v) for v in (meta.get('recipe') or {}).get('build_scale', [1, 1, 1])]
    metric = 0.01 * np.array(scale, dtype=np.float64)
    # A sheet's primitives on the materials `uv_kept` names (pixel keys; a terrain synthesis group's `road`: the
    # road's faces with the original's mapping, 16 m along and a thin slice across) keep their UVs. Off unless
    # the package names one.
    kept_keys = set(meta.get('uv_kept') or ())
    for mesh in doc['meshes']:
        for prim in mesh['primitives']:
            assert prim.get('mode', 4) == 4
            p = array(doc, blob, prim['attributes']['POSITION'])
            ix = array(doc, blob, prim['indices']).reshape(-1, 3)
            uv = array(doc, blob, prim['attributes']['TEXCOORD_0'])
            prior, _, _ = metrics(p[ix].astype(np.float64)*metric, uv[ix])
            keep_uv = sheet and prim.get('material') is not None and doc['materials'][prim['material']].get('name') in kept_keys
            if keep_uv:
                changed, charts = uv[ix].copy(), 0
            else:
                changed, charts = (unwrap_sheet(p, ix, uv, tile, scale) if sheet else repair_structure(p, ix, uv))
            kept = 0
            if sheet:
                # L8: a sliver the refinement left (a ground sheet's, under
                # 0.01 m2) can quantize to a line in its new chart. Keep its
                # source mapping then, as repair_structure does; where no
                # triangle collapses anew (every W3s sheet) nothing changes.
                _, _, was = metrics(p[ix].astype(np.float64)*metric, uv[ix])
                _, _, now = metrics(p[ix].astype(np.float64)*metric, changed)
                anew = now & ~was
                changed[anew] = uv[ix][anew]
                kept = int(anew.sum())
            after, _, _ = metrics(p[ix].astype(np.float64)*metric, changed)
            assert np.isfinite(changed).all()
            assert after['collapsed'] <= prior['collapsed']
            rewrite_primitive(doc, blob, prim, changed)
            record = {'before': prior, 'after': after, 'charts_or_repaired_faces': charts,
                      **({'uv_kept': True} if keep_uv else {})}
            if kept:
                record['source_mapping_kept_on_slivers'] = kept
            records.append(record)
    assert doc['nodes'] == before_doc['nodes']
    assert doc.get('materials') == before_doc.get('materials')
    for (i, a), (j, b) in zip(triangles(before_doc, before_blob), triangles(doc, blob)):
        assert i == j and a.tobytes() == b.tobytes(), 'triangle order/position/winding changed'
    after = collision_digest(doc, blob)
    assert before == after
    dest = out/'packages'/source.name
    dest.mkdir(parents=True, exist_ok=False)
    write_glb(dest/'model.glb', doc, blob)
    loaded_doc, loaded_blob = read_glb(dest/'model.glb')
    assert collision_digest(loaded_doc, loaded_blob) == before
    report = {'poly': meta['poly'], 'source': str(source.resolve()), 'package': str(dest.resolve()),
              'source_glb_sha256': hashlib.sha256((source/'model.glb').read_bytes()).hexdigest(),
              'glb_sha256': hashlib.sha256((dest/'model.glb').read_bytes()).hexdigest(),
              'collision_digest_before': before, 'collision_digest_after': after,
              'ordered_triangle_positions_bit_exact': True, 'node_transforms_unchanged': True,
              'tile_metres': tile if sheet else None, 'primitives': records}
    meta['uv_pass'] = {'tool': 'tools/remake/world_uv_unwrap.py',
                       'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                       'report': report}
    (dest/'remake.json').write_text(json.dumps(meta, indent=2)+'\n', encoding='utf-8')
    print(json.dumps({'poly':meta['poly'], 'primitives':records}), flush=True)
    return report


def main():
    argv = sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else sys.argv[1:]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--only')
    parser.add_argument('--tile-metres', type=float, default=16)
    args = parser.parse_args(argv)
    assert args.tile_metres > 0
    args.out.mkdir(parents=True, exist_ok=False)
    selected = set(args.only.upper().split(',')) if args.only else None
    reports = []
    for source in sorted(args.source.iterdir()):
        if not (source/'remake.json').is_file():
            continue
        poly = json.loads((source/'remake.json').read_text())['poly']
        if selected is None or poly.upper() in selected:
            reports.append(process(source, args.out, args.tile_metres))
    assert reports
    (args.out/'manifest.json').write_text(json.dumps(reports, indent=2)+'\n', encoding='utf-8')
    print(f'world_uv_unwrap: {len(reports)} packages, all checked', flush=True)


if __name__ == '__main__':
    try:
        main()
    except Exception:
        traceback.print_exc()
        sys.stdout.flush()
        import os
        os._exit(1)
