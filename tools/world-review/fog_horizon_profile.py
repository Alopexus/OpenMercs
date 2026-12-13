"""How a frame meets its fog colour at the horizon: a row profile.

For each run folder given, reads the fog colour from its client.log
("fog: towards [r, g, b]"), takes one frame, and in a band of columns
(default the middle fifth, clear of the Mech and the HUD's centre) measures
each row's mean RGB distance to the fog colour. Reports the row nearest the
fog colour (the horizon under a fogged world), that distance, and the
largest step between adjacent rows within a window about it: a seam where
the far ground and the sky part shows as a large step, a sky that meets the
fog as a small one.

  python tools/world-review/fog_horizon_profile.py <run> [<run>...] \
      [--frame client-Chase-hardware.png] [--columns 0.05,0.25] [--window 60] [--json out.json]
"""
import argparse
import json
import re
from pathlib import Path

import numpy as np
from PIL import Image


def fog_colour(run):
    for log in run.glob('*.log'):
        m = re.search(r'fog: towards \[(\d+), (\d+), (\d+)\]', log.read_text(encoding='utf-8-sig', errors='replace'))
        if m:
            return np.array([int(x) for x in m.groups()], dtype=float)
    return None


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('runs', type=Path, nargs='+')
    p.add_argument('--frame', default='client-Chase-hardware.png')
    p.add_argument('--columns', default='0.05,0.25')
    p.add_argument('--window', type=int, default=60)
    p.add_argument('--json', type=Path)
    a = p.parse_args()
    c0, c1 = (float(x) for x in a.columns.split(','))
    out = {}
    for run in a.runs:
        fog = fog_colour(run)
        if fog is None:
            print(f'{run.name}: no fog line')
            continue
        image = np.asarray(Image.open(run / a.frame).convert('RGB'), dtype=float)
        h, w, _ = image.shape
        band = image[:, int(w * c0):int(w * c1), :]
        distance = np.sqrt(((band - fog) ** 2).sum(axis=2)).mean(axis=1)
        nearest = int(np.argmin(distance[:int(h * 0.8)]))
        lo, hi = max(1, nearest - a.window), min(h - 1, nearest + a.window)
        steps = np.abs(np.diff(distance[lo - 1:hi + 1]))
        worst = int(np.argmax(steps)) + lo - 1
        record = dict(fog=fog.tolist(), horizon_row=nearest, distance_at_horizon=round(float(distance[nearest]), 2),
                      largest_step=round(float(steps.max()), 2), largest_step_row=worst,
                      profile=[round(float(x), 2) for x in distance[lo:hi]])
        out[run.name] = record
        print(f'{run.name}: horizon row {nearest}, distance to fog {record["distance_at_horizon"]}, '
              f'largest adjacent-row step {record["largest_step"]} at row {worst}')
    if a.json:
        a.json.write_text(json.dumps(out, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
