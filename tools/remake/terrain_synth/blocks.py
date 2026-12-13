"""The original sheets as the synthesis reads them: an export's triangles, a
scene's placements, and which sheets abut (out1-world: the world geometry
remade anew; docs/world-assets/terrain-anew.md).

Everything here is in the export's glTF model space: x right, y up, z the
authored z negated, in **metres** (the export's archive units times 0.01).

    python -I tools/remake/terrain_synth/blocks.py <export dir> <markers dir> <scene>[,<scene>...]

prints every placement's transform in each scene and the groups of sheets
whose open borders coincide (a range of mountains, a crater's rim and bowl).
"""
import json
import struct
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

COMP = {5121: '<u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}
WIDTH = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}
UNITS = 0.01
# A corner within this of the model's y = 0 is on the floor (the detail
# pass's `on_floor` band; sheets authored a little over the floor are named
# by their own floor level).
FLOOR_BAND = 0.006


def read_glb(path):
    raw = Path(path).read_bytes()
    size, _ = struct.unpack_from('<I4s', raw, 12)
    doc = json.loads(raw[20:20 + size])
    size2, _ = struct.unpack_from('<I4s', raw, 20 + size)
    return doc, raw[28 + size:28 + size + size2]


def accessor(doc, blob, i):
    a = doc['accessors'][i]
    v = doc['bufferViews'][a['bufferView']]
    dt = np.dtype(COMP[a['componentType']])
    w = WIDTH[a['type']]
    return np.ndarray((a['count'], w), dtype=dt, buffer=blob,
                      offset=v.get('byteOffset', 0) + a.get('byteOffset', 0),
                      strides=(v.get('byteStride', dt.itemsize * w), dt.itemsize)).copy()


class Export:
    """`mercs-remake world-export`'s folder: one .glb a block."""

    def __init__(self, root):
        self.root = Path(root)
        manifest = json.loads((self.root / 'export.json').read_text(encoding='utf-8'))
        self.blocks = {b['poly'].upper(): b for b in manifest['blocks']}

    def path(self, poly):
        return self.root / self.blocks[poly.upper()]['file']

    def triangles(self, poly):
        """The drawn blocks' triangles, (n, 3, 3) float64 metres."""
        doc, blob = read_glb(self.path(poly))
        out = []
        for node in doc['nodes']:
            if 'mesh' not in node or node.get('extras', {}).get('drawn') is not True:
                continue
            for prim in doc['meshes'][node['mesh']]['primitives']:
                p = accessor(doc, blob, prim['attributes']['POSITION']).astype(np.float64)
                ix = accessor(doc, blob, prim['indices']).reshape(-1, 3)
                out.append(p[ix])
        return np.concatenate(out) * UNITS

    def uv_scale(self, poly):
        """Median metres a texture tile of the original's mapping."""
        doc, blob = read_glb(self.path(poly))
        out = []
        for node in doc['nodes']:
            if 'mesh' not in node or node.get('extras', {}).get('drawn') is not True:
                continue
            for prim in doc['meshes'][node['mesh']]['primitives']:
                p = accessor(doc, blob, prim['attributes']['POSITION']).astype(np.float64) * UNITS
                uv = accessor(doc, blob, prim['attributes']['TEXCOORD_0']).astype(np.float64)
                ix = accessor(doc, blob, prim['indices']).reshape(-1, 3)
                for a, b in ((0, 1), (1, 2), (2, 0)):
                    d3 = np.linalg.norm(p[ix[:, a]] - p[ix[:, b]], axis=1)
                    d2 = np.linalg.norm(uv[ix[:, a]] - uv[ix[:, b]], axis=1)
                    ok = d2 > 1e-9
                    out.append(d3[ok] / d2[ok])
        return float(np.median(np.concatenate(out)))


def border_edges(tris, quantum=0.001):
    """Edges used by one triangle: (m, 2, 3). Corners are matched after
    rounding to `quantum` metres (the archive's corners are whole
    centimetres)."""
    count = defaultdict(int)
    where = {}
    q = np.round(tris / quantum).astype(np.int64)
    for t, tq in zip(tris, q):
        for i in range(3):
            a, b = tuple(tq[i]), tuple(tq[(i + 1) % 3])
            key = (a, b) if a <= b else (b, a)
            count[key] += 1
            where[key] = (t[i], t[(i + 1) % 3])
    return np.array([where[k] for k, c in count.items() if c == 1]).reshape(-1, 2, 3)


def split_border(edges, floor=0.0):
    """A border's edges as (on the floor, open): an edge is on the floor
    when both ends are within the band of `floor`."""
    on = (np.abs(edges[:, :, 1] - floor) < FLOOR_BAND + 0.6).all(axis=1)
    return edges[on], edges[~on]


def placements(markers_path):
    """A scene's placements from `world-sheet-check --markers`' file:
    {poly: [{placement, to_world: (2x2 matrix M, offset t)}]} with
    world (x, z) metres = M @ model (x, z) + t. The file gives every marker
    and spawn in both spaces, which fixes the map."""
    doc = json.loads(Path(markers_path).read_text(encoding='utf-8'))
    out = {}
    for poly, entry in doc.items():
        by = defaultdict(list)
        for p in entry['points']:
            by[p['placement']].append(p)
        rows = []
        for placement, pts in sorted(by.items()):
            model = np.array([[p['model'][0], p['model'][2]] for p in pts]) * UNITS
            world = np.array([p['world'] for p in pts], dtype=np.float64) * UNITS
            a = np.concatenate([model, np.ones((len(model), 1))], axis=1)
            sol, *_ = np.linalg.lstsq(a, world, rcond=None)
            m, t = sol[:2].T, sol[2]
            err = float(np.abs(a @ sol - world).max())
            rows.append({'placement': placement, 'm': m, 't': t, 'error_m': err,
                         'resource': pts[0].get('resource')})
        out[poly.upper()] = rows
    return out


def to_world(row, xz):
    return xz @ row['m'].T + row['t']


def describe(m):
    """A placement's 2x2 as text: the turn in degrees and whether it mirrors."""
    det = float(np.linalg.det(m))
    angle = float(np.degrees(np.arctan2(m[1, 0], m[0, 0])))
    return f"turn {angle:7.2f} deg, det {det:+.4f}"


def adjacency(export, place, polys, tolerance=0.02):
    """Which placements' open borders coincide in the world: a list of
    ((poly, placement), (poly, placement), shared metres)."""
    segs = {}
    for poly in polys:
        _, opened = split_border(border_edges(export.triangles(poly)))
        for row in place.get(poly, []):
            w = np.stack([to_world(row, opened[:, 0, [0, 2]]), to_world(row, opened[:, 1, [0, 2]])], axis=1)
            segs[(poly, row['placement'])] = (w, opened[:, :, 1])
    index = defaultdict(list)
    for key, (w, y) in segs.items():
        for i in range(len(w)):
            a = tuple(np.round(np.append(w[i, 0], y[i, 0]) / tolerance).astype(np.int64))
            b = tuple(np.round(np.append(w[i, 1], y[i, 1]) / tolerance).astype(np.int64))
            index[(a, b) if a <= b else (b, a)].append((key, float(np.linalg.norm(w[i, 0] - w[i, 1]))))
    shared = defaultdict(float)
    unshared = defaultdict(float)
    for users in index.values():
        if len(users) >= 2:
            for i in range(len(users)):
                for j in range(i + 1, len(users)):
                    pair = tuple(sorted((users[i][0], users[j][0])))
                    shared[pair] += users[i][1]
        else:
            unshared[users[0][0]] += users[0][1]
    return shared, unshared


def groups_of(shared):
    parent = {}

    def find(a):
        parent.setdefault(a, a)
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b in shared:
        parent[find(a)] = find(b)
    out = defaultdict(list)
    for a in parent:
        out[find(a)].append(a)
    return sorted(sorted(v) for v in out.values())


def main():
    export = Export(sys.argv[1])
    markers = Path(sys.argv[2])
    for scene in sys.argv[3].split(','):
        place = placements(markers / f'markers-{scene}.json')
        polys = sorted(p for p in place if p in export.blocks)
        print(f'== {scene}: {sum(len(place[p]) for p in polys)} placements of {len(polys)} sheets')
        worst = max(r['error_m'] for p in polys for r in place[p])
        turns = sorted({describe(r['m']) for p in polys for r in place[p]})
        print(f'   the fit of world = M model + t: worst {worst:.4f} m; turns: {turns[:8]}{" ..." if len(turns) > 8 else ""}')
        shared, unshared = adjacency(export, place, polys)
        for group in groups_of(shared):
            names = ' '.join(f'{p}#{n}' for p, n in group)
            print(f'   group: {names}')
            for (a, b), metres in sorted(shared.items()):
                if a in group:
                    print(f'      {a[0]}#{a[1]} - {b[0]}#{b[1]}: {metres:7.1f} m shared')
        for key, metres in sorted(unshared.items()):
            if metres > 0.5:
                print(f'   open to nothing: {key[0]}#{key[1]} {metres:7.1f} m')


if __name__ == '__main__':
    main()
