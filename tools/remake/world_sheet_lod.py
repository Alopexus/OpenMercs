"""Visual-only sheet LoDs. Original model.glb is copied byte for byte.
Endpoint edge collapses preserve chart/material/border vertices; each level
stores its map into the next level for a continuous, single-draw geomorph.
Run in headless Blender (two threads); no live scene or original images.

L12: the client draws a sheet cell by cell (an 8x8 grid over the block's
ground plan in model space, by each triangle's middle), each cell at the level
its own distance calls for. So every vertex of a triangle in one cell that also
belongs to a triangle in another is pinned too (shared border vertices): a
cell's border is then the same edges at every level and never moves in a
morph, and neighbouring cells at any two levels meet edge for edge. The rule
for the cells is the client's `world_assets::sheet_lod::model_cells`, computed
the same way in f64 here; triangles within `CELL_BAND` of a cell line have all
their corners pinned as well, so a rounding difference cannot open a crack.
"""
import argparse
import hashlib
import heapq
import json
import math
from pathlib import Path
import shutil
import struct
import sys
import traceback
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parent))
from world_uv_unwrap import read_glb, array, collision_digest

# The client's cells (resident_world::sheet_parts::GRID) and the band, in
# cell widths, within which a triangle's middle counts as on a cell line.
CELL_GRID = 8
CELL_BAND = 1e-6


def has_area(positions, triangles):
    """L11: the client's `world_assets::has_area` per triangle: the cross
    product of two edges, in f64 over the f32 corners, has a component not
    exactly zero."""
    c = positions.astype(np.float64)[triangles.astype(np.int64)]
    n = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
    return np.any(n != 0.0, axis=1)


def model_cells(blocks):
    """The cell of every triangle of one block, a list per primitive.
    `blocks` is [(positions float32 [n,3], triangles [m,3])] in primitive
    order. Middles in f64 of the model's x and z, the grid over their extent,
    exactly as the client computes it. Also returns, per primitive, whether
    each triangle lies within CELL_BAND of a cell line (its corners pinned)."""
    middles = []
    for p, t in blocks:
        q = p.astype(np.float64)
        middles.append((q[t[:, 0]] + q[t[:, 1]] + q[t[:, 2]]) / 3.0)
    every = np.concatenate(middles)
    low = every[:, [0, 2]].min(axis=0)
    high = every[:, [0, 2]].max(axis=0)
    cells, bands = [], []
    for m in middles:
        index = np.zeros((len(m), 2), dtype=np.int64)
        band = np.zeros(len(m), dtype=bool)
        for k, axis in enumerate((0, 2)):
            span = high[k] - low[k]
            if span > 0:
                s = (m[:, axis] - low[k]) / span * CELL_GRID
                index[:, k] = np.minimum(np.floor(s).astype(np.int64), CELL_GRID - 1)
                inner = (s > CELL_BAND) & (s < CELL_GRID - CELL_BAND)
                band |= inner & (np.abs(s - np.round(s)) <= CELL_BAND)
        cells.append((index[:, 1] * CELL_GRID + index[:, 0]).astype(np.int64))
        bands.append(band)
    return cells, bands


def cell_pins(n, triangles, cells, band):
    """Vertices on a cell border: in triangles of two or more cells, or a
    corner of a triangle in the band."""
    pinned = np.zeros(n, dtype=bool)
    pairs = np.unique(np.stack((triangles.ravel().astype(np.int64), np.repeat(cells, 3)), axis=1), axis=0)
    vertices, counts = np.unique(pairs[:, 0], return_counts=True)
    pinned[vertices[counts > 1]] = True
    pinned[triangles[band].ravel()] = True
    return pinned


def cell_borders(positions, triangles, cells):
    """Each cell's border by position: the edges (as position pairs) one of
    its triangles uses an odd number of times."""
    keys = [p.tobytes() for p in positions]
    out = {}
    for tri, cell in zip(triangles.tolist(), cells.tolist()):
        edges = out.setdefault(cell, {})
        for a, b in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])):
            key = (keys[a], keys[b]) if keys[a] <= keys[b] else (keys[b], keys[a])
            edges[key] = edges.get(key, 0) + 1
    return {cell: {e for e, c in edges.items() if c % 2} for cell, edges in out.items()}


def simplify(positions, uvs, triangles, ratio, tolerance, extra_pins=None):
    """Endpoint QEM with topology, normal, UV orientation and seam guards.
    Units are metres here. Returns retained indices and fine->coarse map.
    No optimum-position relocation: surviving coordinates are exact source bits.
    `extra_pins` (L12): vertices that must not move either (the cells' borders).
    """
    p = positions.astype(np.float64) * .01
    uv = uvs.astype(np.float64)
    t = triangles.copy().astype(np.int64)
    n = len(p)
    active = np.ones(len(t), dtype=bool)
    alive = np.ones(n, dtype=bool)
    parent = np.arange(n, dtype=np.uint32)
    members = [{i} for i in range(n)]
    adjacent = [set() for _ in range(n)]
    edges = {}
    cross = np.cross(p[t[:, 1]]-p[t[:, 0]], p[t[:, 2]]-p[t[:, 0]])
    lengths = np.linalg.norm(cross, axis=1)
    normals = cross / np.maximum(lengths[:, None], 1e-30)
    planes = np.column_stack((normals, -np.sum(normals*p[t[:, 0]], axis=1)))
    quadrics = np.zeros((n, 4, 4))
    for fi, tri in enumerate(t):
        q = np.outer(planes[fi], planes[fi])
        for v in tri:
            adjacent[v].add(fi)
            quadrics[v] += q
        for a, b in zip(tri, np.roll(tri, -1)):
            edges.setdefault(tuple(sorted((int(a), int(b)))), []).append(fi)
    original_adjacent = [set(fs) for fs in adjacent]
    pinned = np.zeros(n, dtype=bool)
    for (a, b), fs in edges.items():
        if len(fs) != 2 or normals[fs[0]] @ normals[fs[1]] < math.cos(math.radians(55)):
            pinned[a] = pinned[b] = True
    # Different UV copies of a position are chart seams, even if their indices
    # happen to have two neighbours. Pin all copies, and never weld across them.
    positions_seen = {}
    for i, v in enumerate(positions):
        positions_seen.setdefault(v.tobytes(), []).append(i)
    for ids in positions_seen.values():
        if len(ids) > 1:
            pinned[ids] = True
    if extra_pins is not None:
        pinned |= extra_pins
    version = np.zeros(n, dtype=np.uint32)
    heap = []
    def push(a, b):
        if a == b or not alive[a] or not alive[b] or pinned[a] or pinned[b]:
            return
        q = quadrics[a]+quadrics[b]
        costs = []
        for to, src in ((a, b), (b, a)):
            h = np.append(p[to], 1.)
            costs.append((max(0., float(h@q@h)), to, src))
        cost, to, src = min(costs)
        heapq.heappush(heap, (cost, to, src, int(version[to]), int(version[src])))
    for a, b in edges:
        push(a, b)
    wanted = max(1, int(len(t)*ratio))
    count = len(t)
    collapsed = 0
    max_plane = 0.
    while heap and count > wanted:
        cost, to, src, vt, vs = heapq.heappop(heap)
        if not alive[to] or not alive[src] or version[to] != vt or version[src] != vs:
            continue
        common = adjacent[to] & adjacent[src]
        if len(common) != 2:
            continue
        neighbours_to = {int(v) for f in adjacent[to] for v in t[f]}-{to}
        neighbours_src = {int(v) for f in adjacent[src] for v in t[f]}-{src}
        opposite = {int(v) for f in common for v in t[f]}-{to, src}
        if neighbours_to & neighbours_src != opposite:
            continue
        fs = sorted(adjacent[src]-common)
        if not fs:
            continue
        old = t[fs]
        new = np.where(old == src, to, old)
        old_cross = np.cross(p[old[:, 1]]-p[old[:, 0]], p[old[:, 2]]-p[old[:, 0]])
        new_cross = np.cross(p[new[:, 1]]-p[new[:, 0]], p[new[:, 2]]-p[new[:, 0]])
        dots = np.sum(old_cross*new_cross, axis=1)
        norms = np.linalg.norm(old_cross, axis=1)*np.linalg.norm(new_cross, axis=1)
        if np.any(dots < .25*norms) or np.any(norms < 1e-16):
            continue
        old_uv = uv[old[:, 1]]-uv[old[:, 0]]
        old_v = uv[old[:, 2]]-uv[old[:, 0]]
        new_uv = uv[new[:, 1]]-uv[new[:, 0]]
        new_v = uv[new[:, 2]]-uv[new[:, 0]]
        old_det = old_uv[:, 0]*old_v[:, 1]-old_uv[:, 1]*old_v[:, 0]
        new_det = new_uv[:, 0]*new_v[:, 1]-new_uv[:, 1]*new_v[:, 0]
        if np.any(old_det*new_det <= 0):
            continue
        # Bound error to every original face plane affected by the cluster.
        cluster = members[to] | members[src]
        # Quadratic aggregate is an intentionally conservative plane bound:
        # sqrt(sum(e_i^2)) <= tolerance => every contributing |e_i| <= tolerance.
        error = math.sqrt(cost)
        if error > tolerance:
            continue
        # Prevent a long chain turning into an abrupt several-metre morph.
        if np.max(np.linalg.norm(p[list(cluster)]-p[to], axis=1)) > 6.:
            continue
        # Sequential collapses can be safe while their simultaneous geomorph
        # folds over. Check its exact quadratic signed area over ALL t in [0,1].
        original_faces = sorted({f for v in cluster for f in original_adjacent[v]})
        original = triangles[original_faces]
        mapped = parent[original].copy()
        mapped[np.isin(original, list(cluster))] = to
        q0 = p[original]
        delta = p[mapped]-q0
        e1, e2 = q0[:, 1]-q0[:, 0], q0[:, 2]-q0[:, 0]
        d1, d2 = delta[:, 1]-delta[:, 0], delta[:, 2]-delta[:, 0]
        normal0 = np.cross(e1, e2)
        aa = np.sum(np.cross(d1, d2)*normal0, axis=1)
        bb = np.sum((np.cross(d1, e2)+np.cross(e1, d2))*normal0, axis=1)
        cc = np.sum(normal0*normal0, axis=1)
        extremum = np.clip(np.divide(-bb, 2*aa, out=np.zeros_like(bb), where=aa>0), 0, 1)
        minimum = np.minimum(cc, aa+bb+cc)
        minimum = np.minimum(minimum, aa*extremum**2+bb*extremum+cc)
        if np.any(minimum < -1e-10*np.maximum(cc, 1e-12)):
            continue
        uq = uv[original]
        ud = uv[mapped]-uq
        ue1,ue2 = uq[:,1]-uq[:,0],uq[:,2]-uq[:,0]
        ud1,ud2 = ud[:,1]-ud[:,0],ud[:,2]-ud[:,0]
        cross2 = lambda a,b: a[:,0]*b[:,1]-a[:,1]*b[:,0]
        base_uv = cross2(ue1,ue2)
        ua = cross2(ud1,ud2)*base_uv
        ub = (cross2(ud1,ue2)+cross2(ue1,ud2))*base_uv
        uc = base_uv*base_uv
        ut = np.clip(np.divide(-ub,2*ua,out=np.zeros_like(ub),where=ua>0),0,1)
        umin = np.minimum(np.minimum(uc,ua+ub+uc),ua*ut**2+ub*ut+uc)
        if np.any(umin < -1e-10*np.maximum(uc,1e-20)):
            continue
        for f in common:
            active[f] = False
            for v in t[f]:
                adjacent[v].discard(f)
        for f in fs:
            adjacent[src].discard(f)
            adjacent[to].add(f)
            t[f][t[f] == src] = to
        quadrics[to] += quadrics[src]
        members[to] = cluster
        members[src] = set()
        parent[list(cluster)] = to
        alive[src] = False
        adjacent[src].clear()
        version[to] += 1
        version[src] += 1
        for v in neighbours_to | neighbours_src:
            push(to, v)
        count -= len(common)
        collapsed += 1
        max_plane = max(max_plane, error)
    for i in range(n):
        v = i
        while parent[v] != v:
            v = int(parent[v])
        parent[i] = v
    assert np.array_equal(parent[pinned], np.flatnonzero(pinned))
    remapped = parent[triangles]
    keep = np.all(remapped != np.roll(remapped, 1, axis=1), axis=1)
    assert np.array_equal(remapped[keep], t[active])
    return t[active].astype('<u4'), parent, {
        'triangles_before': len(triangles), 'triangles_after': count,
        'pinned_vertices': int(pinned.sum()), 'collapses': collapsed,
        'plane_error_bound_metres': max_plane,
        'max_morph_displacement_metres': float(np.linalg.norm(p-p[parent], axis=1).max()),
    }


def fingerprint(raw):
    value = 0xcbf29ce484222325
    for byte in raw:
        value = ((value ^ byte)*0x100000001b3) & 0xffffffffffffffff
    return f'{value:016x}'


def process(source, dest):
    meta = json.loads((source/'remake.json').read_text())
    dest.mkdir(parents=True)
    shutil.copy2(source/'model.glb', dest/'model.glb')
    shutil.copy2(source/'remake.json', dest/'remake.json')
    if meta.get('role') != 'terrain-sheet':
        return {'package': source.name, 'sheet': False}
    doc, blob = read_glb(source/'model.glb')
    seam_held = {np.array(q, dtype='<f4').tobytes()
                 for q in (meta.get('stats') or {}).get('seam_held_positions', [])}
    payload = bytearray(b'OMLOD001')
    records = []
    nodes = sorted((n for n in doc['nodes'] if 'mesh' in n), key=lambda n:n['extras']['block_index'])
    payload.extend(struct.pack('<I', len(nodes)))
    cell_checks = []
    for node in nodes:
        parts = doc['meshes'][node['mesh']]['primitives']
        payload.extend(struct.pack('<II', node['extras']['block_index'], len(parts)))
        sources = [(array(doc, blob, prim['attributes']['POSITION']),
                    array(doc, blob, prim['attributes']['TEXCOORD_0']),
                    array(doc, blob, prim['indices']).reshape(-1, 3).astype('<u4')) for prim in parts]
        # L11: the triangles the client reads (`world_assets::has_area`, f64
        # over the f32 corners): one with no area at all draws nothing and
        # the client drops it, so the levels, the cells and the full level's
        # count are taken over the rest (spa's deck holds one, three corners
        # in a line; counted, its full level read one triangle too many and
        # the client refused the sidecar). A package with none is as before.
        sources = [(p, uv, t[has_area(p, t)]) for p, uv, t in sources]
        cells, bands = model_cells([(p, t) for p, _, t in sources])
        # Each level's triangles and cells over the whole block, for the check.
        block_levels = [[], [], []]
        offset = 0
        for (p, uv, t), cell, band in zip(sources, cells, bands):
            pins = cell_pins(len(p), t, cell, band)
            # L11b: the corners the detail pass held under a neighbour's
            # border resting on this sheet (`keep_seams`; remake.json's
            # `stats.seam_held_positions`, glTF axes) keep their place at
            # every level too: collapsed, the seam they close reopens in the
            # far levels (spa3's cave ramps, seen from the start). A package
            # with none is as before.
            if seam_held:
                pins = pins | np.array([v.tobytes() in seam_held for v in p.astype('<f4')], dtype=bool)
            levels = []
            for ratio, tolerance in ((.55, .35), (.55, 1.25)):
                reduced, remap, report = simplify(p, uv, t, ratio, tolerance, pins)
                assert np.array_equal(remap[pins], np.flatnonzero(pins)), 'a cell border moved'
                mapped = remap[t]
                live = np.all(mapped != np.roll(mapped, 1, axis=1), axis=1)
                assert np.array_equal(mapped[live], reduced)
                block_levels[len(levels)].append((t.astype(np.int64) + offset, cell))
                levels.append((t, remap))
                report['cell_pinned_vertices'] = int(pins.sum())
                if seam_held:
                    report['seam_held_vertices'] = int(sum(v.tobytes() in seam_held for v in p.astype('<f4')))
                records.append(report)
                print(source.name, report, flush=True)
                t = reduced
                cell = cell[live]
            block_levels[2].append((t.astype(np.int64) + offset, cell))
            levels.append((t, np.arange(len(p), dtype='<u4')))
            offset += len(p)
            payload.extend(struct.pack('<II', len(p), len(levels)))
            for triangles, remap in levels:
                payload.extend(struct.pack('<I', len(triangles)))
                payload.extend(triangles.astype('<u4').tobytes())
                payload.extend(remap.astype('<u4').tobytes())
        # **The seam check at build**: every cell's border, by position, is
        # the same edges at every level.
        positions = np.concatenate([p for p, _, _ in sources])
        borders = []
        for level in block_levels:
            t = np.concatenate([x for x, _ in level])
            c = np.concatenate([x for _, x in level])
            borders.append(cell_borders(positions, t, c))
        for level, b in enumerate(borders[1:], 1):
            assert b == borders[0], f'block {node["extras"]["block_index"]}: a cell border differs at level {level}'
        cell_checks.append({'block': node['extras']['block_index'], 'cells': len(borders[0]),
                            'border_edges': sum(len(e) for e in borders[0].values()),
                            'borders_equal_at_every_level': True})
    (dest/'sheet-lod.bin').write_bytes(payload)
    report = {'format': 'openmercs-sheet-lod', 'version': 2,
              'cells': {'grid': CELL_GRID, 'space': 'model x and z', 'by': 'triangle middle',
                        'band': CELL_BAND, 'borders_pinned': True, 'blocks': cell_checks},
              'package': source.name, 'sheet': True,
              'source_sha256': hashlib.sha256((source/'model.glb').read_bytes()).hexdigest(),
              'source_fingerprint': fingerprint((source/'model.glb').read_bytes()),
              'sidecar_fingerprint': fingerprint(payload),
              'collision_digest': collision_digest(doc, blob),
              'sidecar_sha256': hashlib.sha256(payload).hexdigest(), 'primitives': records}
    (dest/'sheet-lod.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    return report


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('source', type=Path)
    ap.add_argument('output', type=Path)
    ap.add_argument('--only')
    args = ap.parse_args(sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else None)
    assert not args.output.exists(), 'Use a fresh output directory'
    args.output.mkdir(parents=True)
    reports = []
    for source in sorted(args.source.iterdir()):
        if (source/'model.glb').exists() and (not args.only or source.name.upper().startswith(args.only.upper()+'-')):
            reports.append(process(source, args.output/'packages'/source.name))
    assert reports
    (args.output/'manifest.json').write_text(json.dumps(reports, indent=2)+'\n', encoding='utf-8')
    print('world_sheet_lod: all packages built', flush=True)

if __name__ == '__main__':
    try:
        main()
    except Exception:
        traceback.print_exc()
        import os
        os._exit(1)