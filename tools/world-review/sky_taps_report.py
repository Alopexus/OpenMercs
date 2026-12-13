"""Count the modern sky's texture samples from MERCS_SKY_DEBUG=taps frames.

Under the diagnostic each sky pixel's grey level is its count of texture
samples. A pixel is taken as sky where the taps frame is grey and differs
from the same run drawn normally (the HUD and the world are the same in
both, so they drop out; sky under the HUD is not counted). Reports, per
frame: the sky pixels, their mean and largest count, and the samples the
whole sky takes, scaled to the owner's headset eye (2364 x 2364, two eyes)
by the sky's share of the frame.

  python tools/world-review/sky_taps_report.py --pair <taps run> <normal run> [--pair ...] --json out.json
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image

EYE = 2364 * 2364


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--pair', nargs=2, type=Path, action='append', required=True)
    p.add_argument('--frame', default='client-Chase-hardware.png')
    p.add_argument('--json', type=Path)
    a = p.parse_args()
    rows = []
    for taps_run, normal_run in a.pair:
        t = np.asarray(Image.open(taps_run / a.frame).convert('RGB')).astype(int)
        n = np.asarray(Image.open(normal_run / a.frame).convert('RGB')).astype(int)
        grey = (t[..., 0] == t[..., 1]) & (t[..., 1] == t[..., 2])
        sky = grey & (np.abs(t - n).max(axis=2) > 0)
        counts = t[..., 0][sky]
        share = float(sky.mean())
        mean = float(counts.mean()) if counts.size else 0.0
        hist = np.bincount(counts, minlength=1)
        row = dict(taps=str(taps_run), normal=str(normal_run), frame=a.frame,
                   sky_pixels=int(sky.sum()), sky_share=round(share, 4),
                   mean_samples=round(mean, 2), most_samples=int(counts.max()) if counts.size else 0,
                   p95_samples=int(np.percentile(counts, 95)) if counts.size else 0,
                   samples_frame=int(counts.sum()),
                   samples_two_headset_eyes=int(round(mean * share * EYE * 2)),
                   histogram={int(k): int(v) for k, v in enumerate(hist) if v})
        rows.append(row)
        print(f"{taps_run.name}: sky {share:.1%} of the frame, mean {mean:.1f} samples, p95 "
              f"{row['p95_samples']}, most {row['most_samples']}; "
              f"{row['samples_two_headset_eyes'] / 1e6:.1f} M samples for two 2364-square eyes")
    if a.json:
        a.json.write_text(json.dumps(rows, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
