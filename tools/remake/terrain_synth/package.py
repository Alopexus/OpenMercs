"""A sheet made anew written as a world-assets package (ADR 0049): the
`model.glb` and `remake.json` the client loads under
`MERCS_WORLD_ASSETS=remade`, in the layout the detail pass writes
(`world_sheet_detail.py`, `export_package`), without Blender.

The original is named, never copied: the root carries the archive sheet's
POLY and geometry key, the one drawn block its index and name, the one
material its image's pixel key. The geometry is wholly new.
"""
import hashlib
import json
import struct
from pathlib import Path

import numpy as np

from . import blocks as B

REMAKE_FORMAT = 'openmercs-world-remake'
REMAKE_VERSION = 1
LIMIT = ('made anew: the outline inside the original sheet\'s footprint, the heights the synthesis\'s own; '
         'a seam shared corner for corner with the sheets beside it')


def original(export, poly, material=None, road=None):
    """What a package must name of the original: (root extras, the drawn
    node's extras, the material's extras, archive triangles). A sheet of
    more than one material is refused, unless `material` is `'most'`: then
    the material that draws the most triangles is the package's (a mesa's
    walls, where its top carries the floor's image beside them). `road`: an
    image whose material is the road's (a group's `road`), left out here."""
    doc, _ = B.read_glb(export.path(poly))
    root = next(n for n in doc['nodes'] if 'children' in n)['extras']
    drawn = [n for n in doc['nodes'] if 'mesh' in n and n.get('extras', {}).get('drawn') is True]
    if len(drawn) != 1:
        raise ValueError(f'{poly}: {len(drawn)} drawn blocks; the synthesis writes one')
    mats = {doc['meshes'][drawn[0]['mesh']]['primitives'][k].get('material')
            for k in range(len(doc['meshes'][drawn[0]['mesh']]['primitives']))}
    if road is not None:
        mats = {m for m in mats if doc['materials'][m].get('extras', {}).get('cel') != road}
    if len(mats) != 1 and material == 'most':
        count = {}
        for prim in doc['meshes'][drawn[0]['mesh']]['primitives']:
            count[prim.get('material')] = count.get(prim.get('material'), 0) + doc['accessors'][prim['indices']]['count']
        # the most triangles; a tie goes to the lower index, the same on every run
        mats = {min(count, key=lambda k: (-count[k], k))}
    if len(mats) != 1:
        raise ValueError(f'{poly}: {len(mats)} materials; the synthesis writes one')
    mat = doc['materials'][mats.pop()]
    return root, drawn[0], mat


def _pad(blob, fill=b'\x00'):
    return blob + fill * ((4 - len(blob) % 4) % 4)


def _material(extras):
    """A package's material slot from the export's material extras."""
    return {
        'surface_words': [extras['surface_word']],
        'pixel_key': extras['pixel_key'],
        'image': extras.get('cel'),
        'placeholder': 'the original image as albedo until stream T fills this slot',
    }


def road_primitive(export, poly, positions_cm, normals, triangles, road, fill=None, flat_words=None, curve=None):
    """A group's `road` (off unless it names one: `road.py`): the sheet's triangles split into the ground's and
    the road's, by the original's faces of the image `road`, and the road's own vertices (each corner with the
    original's mapping; a corner where two of the original's road triangles map differently is two vertices).
    None where the sheet has no face of that image. Returns (ground triangles, (positions, normals, uvs,
    triangles, material, report)) for the road's primitive. `fill`: the road's gaps taken in (`road.split`). `flat_words`: a mesh's `flat_normals` words
    (`mesh.flat_normals`), applied to the road's own faces: a road vertex whose road faces are level takes their
    normal, whatever the sheet's faces beside it do (a bridge's end on the rim, the field's normal lit toward the cliff).
    `curve`: a road's `curve` in the sheet's frame (`road_curve.make`; off unless a group's road names it): the
    road's faces those whose middle lies inside its new outline, one vertex a corner, each mapped by the road's own
    measure (`road_curve.chart`: u the metres along it, v the metres to its nearest side, both over 16)."""
    from . import road as R
    tris, uvs, extras = R.faces_of(export, poly, road)
    if not len(tris):
        return None
    t = np.asarray(triangles).reshape(-1, 3)
    if curve is not None:
        return _curve_primitive(positions_cm, normals, t, tris, extras, road, curve, flat_words)
    ground, rows, corner_uv = R.split(positions_cm, t, tris, uvs, fill)
    corner_uv = np.asarray(corner_uv, dtype='<f4')
    flat = t[rows].reshape(-1)
    keys = np.concatenate([flat.astype(np.uint64)[:, None],
                           corner_uv.reshape(-1, 2).view(np.uint32).astype(np.uint64)], axis=1)
    _, first, inverse = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    order = np.argsort(first, kind='stable')
    rank = np.empty_like(order)
    rank[order] = np.arange(len(order))
    vertex = flat[first[order]]
    report = {'image': road, 'triangles': int(len(rows)), 'vertices': int(len(vertex)),
              'original_triangles': int(len(tris)),
              'mapping': "the original's road UVs, each corner by its place in the original's road triangle"}
    road_pos, road_nrm = np.asarray(positions_cm)[vertex], np.asarray(normals)[vertex]
    road_tris = rank[inverse.reshape(-1)].reshape(-1, 3)
    if flat_words is not None:
        from . import mesh as Mesh
        road_nrm, taken = Mesh.flat_normals(road_nrm, road_pos[:, [0, 2]] / 100.0, road_pos[:, 1] / 100.0, road_tris, *flat_words)
        report['flat_normals_taken'] = taken
    return t[ground], (road_pos, road_nrm,
                       corner_uv.reshape(-1, 2)[first[order]], road_tris,
                       _material(extras), report)


def _curve_primitive(positions_cm, normals, t, tris, extras, road, curve, flat_words):
    """`road_primitive` for a road's `curve` (see there)."""
    from . import road_curve as RC
    p = np.asarray(positions_cm, dtype=np.float64)[:, [0, 2]] / 100.0
    corners = p[t]
    plan = np.abs((corners[:, 1, 0] - corners[:, 0, 0]) * (corners[:, 2, 1] - corners[:, 0, 1])
                  - (corners[:, 1, 1] - corners[:, 0, 1]) * (corners[:, 2, 0] - corners[:, 0, 0])) / 2.0
    is_road = plan > 1e-4
    is_road[is_road] = RC.inside(corners[is_road].mean(axis=1), curve['loops'])
    rows, ground = np.nonzero(is_road)[0], np.nonzero(~is_road)[0]
    vertex = np.unique(t[rows])
    remap = np.full(len(p), -1)
    remap[vertex] = np.arange(len(vertex))
    road_tris = remap[t[rows]]
    # d to the sides the faces draw (on the floor the sheet's outline stands in from the original's edge)
    uv, d = RC.chart(p[vertex], curve, RC.drawn_sides(corners[rows], curve['caps']))
    road_pos, road_nrm = np.asarray(positions_cm)[vertex], np.asarray(normals)[vertex]
    report = {'image': road, 'triangles': int(len(rows)), 'vertices': int(len(vertex)),
              'original_triangles': int(len(tris)), 'uv': RC.UV,
              'mapping': "the road's own measure (`along-edge-16m`): u the metres along its ridge over 16, v the "
                         "metres to its nearest side over 16 (0 on both sides, the most on the ridge; a cap, the "
                         "road's end at the bridge or on the floor, is no side)",
              'd_most_m': float(d.max()), 'area_m2': float(plan[rows].sum())}
    if flat_words is not None:
        from . import mesh as Mesh
        road_nrm, taken = Mesh.flat_normals(road_nrm, road_pos[:, [0, 2]] / 100.0, road_pos[:, 1] / 100.0, road_tris, *flat_words)
        report['flat_normals_taken'] = taken
    return t[ground], (road_pos, road_nrm, uv, road_tris, _material(extras), report)


def write(folder, export, poly, positions_cm, normals, uvs, triangles, recipe, stats, provenance, slope_band=None,
          only_scenes=None, material=None, more=None, road=None, road_uv=None, road_fill=None,
          road_flat=None, road_curve=None):
    """`positions_cm`: (n, 3) whole archive units in the sheet's model frame
    (x, y up, z). `slope_band`: the sheet's own steep band in degrees, [from,
    to] (ADR 0211's `slope_band_degrees`; a client that knows the field takes
    it in place of its table's row, one that does not ignores it).
    `only_scenes`: the scenes the package is for, where it is some scenes'
    own variant of its sheet (the client's `world_assets::ONLY_SCENES_FIELD`).
    `more`: fields of `remake.json` a kind adds of its own (a canyon wall's
    `beyond` and `dressing`: `canyon.manifest`). `road_uv`: a group's
    `road`'s `uv` word, `kept` (the default: the UV pass keeps the original's
    road mapping, `uv_kept`) or `pass` (the UV pass charts the road as it
    charts the ground, 16 m a repeat both ways: the October carve's road,
    which the owner flies; iva3scn1 and iva5scn1). `road_fill`: the road's `fill`
    (metres: `road.split` takes the road's own thin gaps into the road). `road_flat`: the mesh's
    `flat_normals` words, applied to the road's own faces (`road_primitive`). `road_curve`: a road's `curve` in
    the sheet's frame (`road_curve.make`, with the `uv` `along-edge-16m`; off unless a group's road names it).
    Returns the package folder."""
    if road_uv not in (None, 'kept', 'pass', 'along-edge-16m'):
        raise ValueError(f"{poly}: a road's `uv` is `kept`, `pass` or `along-edge-16m`, not {road_uv!r}")
    if (road_uv == 'along-edge-16m') != (road_curve is not None):
        raise ValueError(f"{poly}: a road's `uv` `along-edge-16m` goes with its `curve`, and only with it")
    root, node, mat = original(export, poly, material, road)
    key = root['geometry_key']
    folder = Path(folder) / 'packages' / f'{poly.lower()}-{key[:16]}'
    folder.mkdir(parents=True, exist_ok=False)
    # a group's `road` (off unless it names one): the road's faces a second primitive on its own material
    second = road_primitive(export, poly, positions_cm, normals, triangles, road, road_fill, road_flat,
                            road_curve) if road is not None else None
    if second is not None:
        ground, second = second
        used = np.unique(ground)
        remap = np.full(len(positions_cm), -1)
        remap[used] = np.arange(len(used))
        positions_cm, normals, uvs = (np.asarray(a)[used] for a in (positions_cm, normals, uvs))
        triangles = remap[ground]
    pos = np.ascontiguousarray(positions_cm, dtype='<f4')
    if not np.array_equal(pos, np.round(pos)):
        raise ValueError(f'{poly}: a corner off the whole centimetre')
    nrm = np.ascontiguousarray(normals, dtype='<f4')
    uv = np.ascontiguousarray(uvs, dtype='<f4')
    idx = np.ascontiguousarray(triangles, dtype='<u4').reshape(-1)
    prims = [(pos, nrm, uv, idx)]
    if second is not None:
        prims.append((np.ascontiguousarray(second[0], dtype='<f4'), np.ascontiguousarray(second[1], dtype='<f4'),
                      np.ascontiguousarray(second[2], dtype='<f4'),
                      np.ascontiguousarray(second[3], dtype='<u4').reshape(-1)))
    views, blob = [], b''
    for data, target in ((d, t) for prim in prims for d, t in zip(prim, (34962, 34962, 34962, 34963))):
        raw = _pad(data.tobytes())
        views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(data.tobytes()), 'target': target})
        blob += raw
    extras = mat['extras']
    pixel_key = extras['pixel_key']
    material = {
        'surface_words': [extras['surface_word']],
        'pixel_key': pixel_key,
        'image': extras.get('cel'),
        'placeholder': 'the original image as albedo until stream T fills this slot',
    }
    name = f"b{node['extras']['block_index']:02d}.{node['extras']['name']}"
    doc = {
        'asset': {'generator': 'OpenMercs terrain synthesis (tools/remake/world_terrain_synth.py)', 'version': '2.0'},
        'scene': 0,
        'scenes': [{'name': 'Scene', 'nodes': [1]}],
        'nodes': [
            {'name': name, 'mesh': 0,
             'extras': {'block_index': node['extras']['block_index'],
                        'chain_threshold': node['extras']['chain_threshold'], 'name': node['extras']['name']}},
            {'name': poly, 'children': [0], 'scale': [0.009999999776482582] * 3,
             'extras': {'format': REMAKE_FORMAT, 'version': REMAKE_VERSION, 'poly': poly, 'geometry_key': key,
                        'units_per_metre': 100,
                        'basis': "the archive's placement basis, as the export: x right, y up, z the authored z "
                                 "negated. Mesh data in archive units; this node's scale makes metres",
                        'source': 'the terrain synthesis, tools/remake/world_terrain_synth.py', 'limit': LIMIT}},
        ],
        'materials': [{'name': pixel_key, 'extras': material,
                       'pbrMetallicRoughness': {'baseColorFactor': [0.8, 0.8, 0.8, 1.0], 'metallicFactor': 0.0}}],
        'meshes': [{'name': name, 'primitives': [{'attributes': {'POSITION': 0, 'NORMAL': 1, 'TEXCOORD_0': 2},
                                                  'indices': 3, 'material': 0, 'mode': 4}]}],
        'accessors': [
            {'bufferView': 0, 'componentType': 5126, 'count': len(pos), 'type': 'VEC3',
             'min': [float(v) for v in pos.min(0)], 'max': [float(v) for v in pos.max(0)]},
            {'bufferView': 1, 'componentType': 5126, 'count': len(nrm), 'type': 'VEC3'},
            {'bufferView': 2, 'componentType': 5126, 'count': len(uv), 'type': 'VEC2'},
            {'bufferView': 3, 'componentType': 5125, 'count': len(idx), 'type': 'SCALAR'},
        ],
        'bufferViews': views,
        'buffers': [{'byteLength': len(blob)}],
    }
    if second is not None:
        rp, rn, ru, ri = prims[1]
        doc['accessors'] += [
            {'bufferView': 4, 'componentType': 5126, 'count': len(rp), 'type': 'VEC3',
             'min': [float(v) for v in rp.min(0)], 'max': [float(v) for v in rp.max(0)]},
            {'bufferView': 5, 'componentType': 5126, 'count': len(rn), 'type': 'VEC3'},
            {'bufferView': 6, 'componentType': 5126, 'count': len(ru), 'type': 'VEC2'},
            {'bufferView': 7, 'componentType': 5125, 'count': len(ri), 'type': 'SCALAR'}]
        doc['materials'].append({'name': second[4]['pixel_key'], 'extras': second[4],
                                 'pbrMetallicRoughness': {'baseColorFactor': [0.8, 0.8, 0.8, 1.0], 'metallicFactor': 0.0}})
        doc['meshes'][0]['primitives'].append({'attributes': {'POSITION': 4, 'NORMAL': 5, 'TEXCOORD_0': 6},
                                               'indices': 7, 'material': 1, 'mode': 4})
    text = _pad(json.dumps(doc, separators=(',', ':')).encode('utf-8'), b' ')
    total = 12 + 8 + len(text) + 8 + len(blob)
    glb = (struct.pack('<4sII', b'glTF', 2, total) + struct.pack('<I4s', len(text), b'JSON') + text
           + struct.pack('<I4s', len(blob), b'BIN\x00') + blob)
    (folder / 'model.glb').write_bytes(glb)
    count = int(sum(len(prim[3]) for prim in prims) // 3)
    corners = np.concatenate([prim[0][prim[3]] for prim in prims])
    archive = int(len(export.triangles(poly)))
    manifest = {
        'format': REMAKE_FORMAT,
        'version': REMAKE_VERSION,
        'poly': poly,
        'geometry_key': key,
        'role': root.get('role'),
        **({'only_scenes': list(only_scenes)} if only_scenes else {}),
        **({'slope_band_degrees': list(slope_band)} if slope_band else {}),
        **(more or {}),
        'colliders': root.get('colliders', []),
        'kinds': root.get('kinds'),
        'limit': LIMIT,
        'blocks': [name],
        'far_alternatives': "not remade: the world's far levels of detail stay the original's",
        'triangles': count,
        'archive_triangles': archive,
        'collision': {
            'relief_rule_off': f"the original's: the sheet's own archive triangles ({archive}), as today; "
                               'only the drawing changes',
            'relief_rule_on_w5': {
                'what': "the remade sheet's own triangles: every triangle of model.glb's drawn blocks, in "
                        'archive units under the root, placed as the original is',
                'triangles': count,
                'positions_sha256': hashlib.sha256(corners.tobytes()).hexdigest(),
            },
        },
        'materials': {pixel_key: material, **({second[4]['pixel_key']: second[4]} if second is not None else {})},
        **({'road': second[5] if road_uv != 'pass' else
            {**second[5], 'mapping': "the UV pass's own chart, as the ground's (the road's `uv` pass); the "
                                     "original's road UVs until that pass"}} if second is not None else {}),
        **({'uv_kept': [second[4]['pixel_key']]} if second is not None and road_uv != 'pass' else {}),
        'recipe': recipe,
        'stats': stats,
        'source_export': export.path(poly).name,
        'provenance': provenance,
        'images': "none: each material slot is named by its image's pixel key, and the client binds the "
                  "player's own image (or stream T's remake) by that key",
    }
    (folder / 'remake.json').write_text(json.dumps(manifest, indent=2, default=str), encoding='utf-8')
    return folder
