"""Two runs' stills compared in RGB (alpha ignored): for each PNG both
folders hold, the pixels that differ, the largest step in any channel, and
the box they fall in.
    python -I still_diff.py <folder a> <folder b> [--map <out folder>]
With --map, a still's differing pixels are written white on black."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def main():
    a, b = Path(sys.argv[1]), Path(sys.argv[2])
    out = Path(sys.argv[sys.argv.index("--map") + 1]) if "--map" in sys.argv else None
    names = sorted(p.name for p in a.glob("*.png") if (b / p.name).exists())
    if not names:
        print("no stills in common")
        return 1
    total = 0
    for name in names:
        x = np.asarray(Image.open(a / name).convert("RGB"), dtype=np.int16)
        y = np.asarray(Image.open(b / name).convert("RGB"), dtype=np.int16)
        if x.shape != y.shape:
            print(f"{name}: sizes differ {x.shape} {y.shape}")
            continue
        d = np.abs(x - y).max(axis=2)
        n = int((d > 0).sum())
        total += n
        if n == 0:
            print(f"{name}: identical ({x.shape[1]}x{x.shape[0]})")
            continue
        ys, xs = np.nonzero(d)
        print(f"{name}: {n} pixels differ of {d.size}, largest step {int(d.max())}, "
              f"box x {xs.min()}-{xs.max()} y {ys.min()}-{ys.max()}, "
              f"steps >8: {int((d > 8).sum())}")
        if out:
            out.mkdir(parents=True, exist_ok=True)
            Image.fromarray(((d > 0) * 255).astype(np.uint8)).save(out / name)
    print(f"{len(names)} stills, {total} pixels differ in all")
    return 0


if __name__ == "__main__":
    sys.exit(main())
