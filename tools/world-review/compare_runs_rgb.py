"""Compare every PNG two capture runs share, in RGB (alpha ignored).

  python tools/world-review/compare_runs_rgb.py <run A> <run B> [--expect same|differ] [--json out.json]

Prints each frame's count of RGB pixel positions that differ and the total;
exits 1 when --expect same finds a difference or --expect differ finds none.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('a', type=Path)
    p.add_argument('b', type=Path)
    p.add_argument('--expect', choices=['same', 'differ'])
    p.add_argument('--json', type=Path)
    args = p.parse_args()
    names = sorted({x.name for x in args.a.glob('*.png')} & {x.name for x in args.b.glob('*.png')})
    rows = {}
    for name in names:
        a = np.asarray(Image.open(args.a / name).convert('RGB'))
        b = np.asarray(Image.open(args.b / name).convert('RGB'))
        rows[name] = -1 if a.shape != b.shape else int(np.count_nonzero(np.abs(a.astype(int) - b.astype(int)).max(axis=2)))
    total = sum(v for v in rows.values() if v > 0)
    for name, count in rows.items():
        print(f'{count:>9}  {name}')
    print(f'{len(names)} frames, {total} differing RGB pixel positions')
    if args.json:
        args.json.write_text(json.dumps(dict(a=str(args.a), b=str(args.b), frames=rows, total=total), indent=2), encoding='utf-8')
    if not names:
        raise SystemExit('no shared frames')
    if args.expect == 'same' and total:
        raise SystemExit(1)
    if args.expect == 'differ' and not total:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
