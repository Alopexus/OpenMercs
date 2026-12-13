"""Concept variants of one mountain group and one crater, as meshes for the
clay review (`world_terrain_clay.py`) and as quick shaded plans.

    python tools/remake/world_terrain_synth.py concept <export dir> <markers dir> <terrain-1 packages dir> <new out dir>
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from . import blocks as B
from . import crater as C
from . import field as F
from . import mountain as M

MOUNTAIN_VARIANTS = {
    'A weathered hills': {'outline_sigma': 16.0, 'mass_sigma': 28.0, 'ridge_amp': 0.22,
                          'ridge_wavelength': 190.0, 'drops_per_node': 1.2, 'walk_slope': 33.0, 'cliff_slope': 40.0,
                          'rough_amp': 0.15, 'foot': 44.0},
    'B eroded ridges': {'outline_sigma': 16.0, 'mass_sigma': 22.0, 'ridge_amp': 0.42,
                        'drops_per_node': 2.4, 'cliff_slope': 50.0, 'foot': 38.0},
    'C crags': {'outline_sigma': 16.0, 'mass_sigma': 18.0, 'ridge_amp': 0.46,
                'ridge_sharp': 2.6, 'drops_per_node': 1.8, 'cliff_slope': 60.0, 'strata_amp': 0.5, 'rough_amp': 0.6,
                'foot': 30.0},
}
CRATER_VARIANTS = {
    'A soft ring': {'rough_amp': 0.05, 'height_wander': 0.10, 'crest_wander': 0.03},
    'B worn rim': {'rough_amp': 0.08, 'height_wander': 0.22, 'crest_wander': 0.07, 'drops_per_node': 0.12,
                   'wall_run': 2.2},
    'C pronounced': {'height': 1.3, 'wall_power': 0.85, 'apron_power': 1.5, 'rough_amp': 0.11,
                     'height_wander': 0.22, 'crest_wander': 0.07, 'terraces': 3, 'terrace_strength': 0.5,
                     'breach': (0.55, 16.0), 'drops_per_node': 0.6, 'scree_slope': 40.0, 'wall_run': 1.5},
}


def members(export, place, polys):
    """The group's sheets in the first one's model frame: [(poly,
    triangles moved into the frame, offset x z)]."""
    first = place[polys[0]][0]
    inv = np.linalg.inv(first['m'])
    out = []
    for poly in polys:
        row = place[poly][0]
        if not np.allclose(row['m'], first['m'], atol=1e-9):
            raise ValueError(f'{poly} is turned against {polys[0]}')
        off = inv @ (row['t'] - first['t'])
        tris = export.triangles(poly).copy()
        tris[:, :, 0] += off[0]
        tris[:, :, 2] += off[1]
        out.append((poly, tris, off))
    return out


def package_triangles(packages, poly):
    """A built package's triangles, metres (terrain-1's, for the review)."""
    folder = sorted(Path(packages).glob(f'{poly.lower()}-*'))[0]
    doc, blob = B.read_glb(folder / 'model.glb')
    out = []
    for node in doc['nodes']:
        if 'mesh' not in node:
            continue
        for prim in doc['meshes'][node['mesh']]['primitives']:
            pos = B.accessor(doc, blob, prim['attributes']['POSITION']).astype(np.float64)
            ix = B.accessor(doc, blob, prim['indices']).reshape(-1, 3)
            out.append(pos[ix])
    return np.concatenate(out) * B.UNITS


def soup(tris):
    return tris.reshape(-1, 3), np.arange(len(tris) * 3).reshape(-1, 3)


def grid_mesh(h, mask, grid):
    """Two triangles a grid square with a corner inside the footprint."""
    x, z = grid.xz()
    verts = np.stack([x, h, z], axis=-1).reshape(-1, 3)
    idx = np.arange(grid.nx * grid.nz).reshape(grid.nz, grid.nx)
    any_in = mask[:-1, :-1] | mask[1:, :-1] | mask[:-1, 1:] | mask[1:, 1:]
    a, b, c, d = idx[:-1, :-1][any_in], idx[:-1, 1:][any_in], idx[1:, :-1][any_in], idx[1:, 1:][any_in]
    # wound to face up (y) in the export's basis
    tris = np.concatenate([np.stack([a, c, b], axis=1), np.stack([b, c, d], axis=1)])
    used = np.unique(tris)
    remap = np.full(len(verts), -1)
    remap[used] = np.arange(len(used))
    return verts[used], remap[tris]


def shade(h, mask, cell, path, azimuth=315.0, elevation=32.0):
    """A plan lit from the north-west, to judge a field in a second."""
    gz, gx = np.gradient(h, cell)
    a, e = np.radians(azimuth), np.radians(elevation)
    light = np.array([np.cos(e) * np.cos(a), np.sin(e), np.cos(e) * np.sin(a)])
    n = np.stack([-gx, np.ones_like(h), -gz], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    lit = np.clip(n @ light, 0.0, 1.0) * 0.85 + 0.15
    img = (np.where(mask, lit, 0.35) * 255).astype(np.uint8)
    Image.fromarray(img[::-1]).save(path)


def main(argv):
    export = B.Export(argv[0])
    markers = Path(argv[1])
    packages = Path(argv[2])
    out = Path(argv[3])
    out.mkdir(parents=True, exist_ok=False)
    place = B.placements(markers / 'markers-out1scn1.json')
    cell = 1.0
    jobs = {}

    # the mountain: the J range (three pieces)
    polys = ['TLAMTNJA', 'TLAMTNJB', 'TLAMTNJC']
    parts = members(export, place, polys)
    tris = np.concatenate([t for _, t, _ in parts])
    lo, hi = tris.reshape(-1, 3).min(0), tris.reshape(-1, 3).max(0)
    grid = F.Grid.around((lo[0], lo[2]), (hi[0], hi[2]), cell, 6.0)
    h0, m0 = F.rasterise(tris, grid)
    h0 = np.where(m0, np.maximum(h0, 0.0), 0.0)
    cols = []
    v, f = soup(tris)
    np.savez(out / 'mountain-original.npz', verts=v, faces=f)
    cols.append(('the original', 'mountain-original.npz'))
    t1 = np.concatenate([package_triangles(packages, p) + np.array([o[0], 0.0, o[1]]) for p, _, o in parts])
    v, f = soup(t1)
    np.savez(out / 'mountain-terrain-1.npz', verts=v, faces=f)
    cols.append(('as flown (checklist 23)', 'mountain-terrain-1.npz'))
    shade(h0, m0, cell, out / 'plan-mountain-original.png')
    reports = {}
    for name, params in MOUNTAIN_VARIANTS.items():
        h, m1, report = M.synthesise(h0, m0, grid, 'out1 J range', params)
        key = name.split()[0]
        v, f = grid_mesh(h, m1, grid)
        np.savez(out / f'mountain-{key}.npz', verts=v, faces=f)
        shade(h, m1, cell, out / f'plan-mountain-{key}.png')
        cols.append((name, f'mountain-{key}.npz'))
        reports[f'mountain {name}'] = report
        print(f"mountain {name}: summit {report['summit_m']:.1f} m (original {report['summit_original_m']:.1f}), "
              f"volume {report['volume_m3'] / report['volume_original_m3']:.2f}x, walkable "
              f"{report['walkable_share']:.2f} (original {report['walkable_original_share']:.2f}), walkable ground "
              f"lost {report['walk_lost_share']:.3f}, steepest {report['slope_max_deg']:.1f} deg")
    jobs['mountain'] = {'title': 'out1: the J range (three pieces, 99 m tall). Left: from a Mech, 12 m up. '
                                 'Right: from above. The red post is 12 m.',
                        'views': [['ground', 215.0, None, 0.72, 35.0, 0.4], ['above', 215.0, 32.0, 1.55, 35.0, 0.2]],
                        'columns': cols, 'middle': [float((lo[0] + hi[0]) / 2), float((lo[2] + hi[2]) / 2)],
                        'span': float(max(hi[0] - lo[0], hi[2] - lo[2])), 'top': float(hi[1])}

    # the crater: T_ACRTRI and its bowl T_ACRTZI
    polys = ['T_ACRTRI', 'T_ACRTZI']
    parts = members(export, place, polys)
    tris = np.concatenate([t for _, t, _ in parts])
    lo, hi = tris.reshape(-1, 3).min(0), tris.reshape(-1, 3).max(0)
    grid = F.Grid.around((lo[0], lo[2]), (hi[0], hi[2]), cell, 6.0)
    h0, m0 = F.rasterise(tris, grid)
    h0 = np.where(m0, np.maximum(h0, 0.0), 0.0)
    crest = B.split_border(B.border_edges(parts[1][1]))[1].reshape(-1, 3)
    centre = (float(crest[:, 0].mean()), float(crest[:, 2].mean()))
    cols = []
    v, f = soup(tris)
    np.savez(out / 'crater-original.npz', verts=v, faces=f)
    cols.append(('the original', 'crater-original.npz'))
    t1 = np.concatenate([package_triangles(packages, p) + np.array([o[0], 0.0, o[1]]) for p, _, o in parts])
    v, f = soup(t1)
    np.savez(out / 'crater-terrain-1.npz', verts=v, faces=f)
    cols.append(('as flown (checklist 23)', 'crater-terrain-1.npz'))
    shade(h0, m0, cell, out / 'plan-crater-original.png')
    for name, params in CRATER_VARIANTS.items():
        h, m1, report = C.synthesise(h0, m0, grid, centre, 'out1 crater I', params)
        key = name.split()[0]
        v, f = grid_mesh(h, m1, grid)
        np.savez(out / f'crater-{key}.npz', verts=v, faces=f)
        shade(h, m1, cell, out / f'plan-crater-{key}.png')
        cols.append((name, f'crater-{key}.npz'))
        reports[f'crater {name}'] = report
        print(f"crater {name}: across {report['across_m']:.0f} m (original {report['across_original_m']:.0f}), crest "
              f"{report['crest_m']:.1f} m (original mean {report['crest_original_m']:.1f}, max "
              f"{report['crest_original_max_m']:.1f}), steepest {report['slope_max_deg']:.1f} deg, outside the "
              f"original's outline {report['outside_original_m']:.1f} m")
    jobs['crater'] = {'title': 'out1: crater I (203 m across, 8 to 11 m tall, placed nine times). Left: from a '
                               'Mech, 12 m up. Right: from above. The red post is 12 m.',
                      'views': [['ground', 215.0, None, 1.0, 32.0, 0.35], ['above', 215.0, 30.0, 1.3, 35.0, 0.2]],
                      'columns': cols, 'middle': [centre[0], centre[1]],
                      'span': float(max(hi[0] - lo[0], hi[2] - lo[2])), 'top': float(hi[1])}

    (out / 'jobs.json').write_text(json.dumps(jobs, indent=1), encoding='utf-8')
    (out / 'reports.json').write_text(json.dumps(reports, indent=1, default=str), encoding='utf-8')
    print('concept: written', out)


if __name__ == '__main__':
    main(sys.argv[1:])
