"""The clay review's jobs for a build: every group's original beside its
new mesh.

    python tools/remake/world_terrain_synth.py clay-jobs <build dir> <new out dir> [--only <first poly>,...]
        [--beside <other build dir>=<label>]

Writes `jobs.json` and the meshes `world_terrain_clay.py` renders (two
views a column: from a Mech's eye and from above), then
`world_terrain_clay_sheet.py` makes a sheet a group.
"""
import json
import sys
from pathlib import Path

import numpy as np


def main(argv):
    only = None
    beside = []
    if '--only' in argv:
        i = argv.index('--only')
        only = {p.strip().upper() for p in argv[i + 1].split(',')}
        del argv[i:i + 2]
    while '--beside' in argv:
        i = argv.index('--beside')
        path, label = argv[i + 1].split('=', 1)
        beside.append((Path(path), label))
        del argv[i:i + 2]
    build, out = Path(argv[0]), Path(argv[1])
    out.mkdir(parents=True, exist_ok=False)
    summary = json.loads((build / 'summary.json').read_text(encoding='utf-8'))
    jobs = {}
    for row in summary['groups']:
        first = row['group'][0]
        if only is not None and first not in only:
            continue
        data = np.load(build / 'fields' / f'{first.lower()}.npz')
        tris = data['original']
        np.savez(out / f'{first.lower()}-original.npz', verts=tris.reshape(-1, 3),
                 faces=np.arange(len(tris) * 3).reshape(-1, 3))
        cols = [('the original', f'{first.lower()}-original.npz')]
        for other, label in beside:
            f = other / 'fields' / f'{first.lower()}.npz'
            if f.exists():
                o = np.load(f)
                np.savez(out / f'{first.lower()}-{label}.npz', verts=o['verts'], faces=o['faces'])
                cols.append((label, f'{first.lower()}-{label}.npz'))
        np.savez(out / f'{first.lower()}-anew.npz', verts=data['verts'], faces=data['faces'])
        cols.append((f"made anew ({row['style']})", f'{first.lower()}-anew.npz'))
        lo, hi = tris.reshape(-1, 3).min(0), tris.reshape(-1, 3).max(0)
        span = float(max(hi[0] - lo[0], hi[2] - lo[2]))
        crater = row['kind'] == 'crater'
        r = row['report']
        if crater:
            title = (f"{' + '.join(row['group'])}: {r['across_original_m']:.0f} m across, crest "
                     f"{r['crest_original_m']:.1f} m; anew {r['across_m']:.0f} m, {r['crest_m']:.1f} m. "
                     'Left: from a Mech, 12 m up. Right: from above. The red post is 12 m.')
            views = [['ground', 215.0, None, 1.0, 32.0, 0.35], ['above', 215.0, 30.0, 1.3, 35.0, 0.2]]
        else:
            title = (f"{' + '.join(row['group'])}: summit {r['summit_original_m']:.0f} m; anew "
                     f"{r['summit_m']:.0f} m. Left: from a Mech, 12 m up. Right: from above. The red post is 12 m.")
            views = [['ground', 215.0, None, 0.8, 35.0, 0.4], ['above', 215.0, 32.0, 1.5, 35.0, 0.2]]
        jobs[first.lower()] = {'title': title, 'views': views, 'columns': cols,
                               'middle': [float((lo[0] + hi[0]) / 2), float((lo[2] + hi[2]) / 2)],
                               'span': span, 'top': float(hi[1])}
    (out / 'jobs.json').write_text(json.dumps(jobs, indent=1), encoding='utf-8')
    print(f'clay jobs: {len(jobs)} groups in {out}')
    return 0
