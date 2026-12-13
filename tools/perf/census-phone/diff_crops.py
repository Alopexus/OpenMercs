"""The differing pixels of one still, in crops: the densest few places, each
a 48-pixel square from a, from b and the difference (red where they
differ), enlarged 8 times, side by side, one row a place.
    python -I diff_crops.py <a.png> <b.png> <out.png> [places]"""
import sys

import numpy as np
from PIL import Image

a = np.asarray(Image.open(sys.argv[1]).convert("RGB"))
b = np.asarray(Image.open(sys.argv[2]).convert("RGB"))
out = sys.argv[3]
places = int(sys.argv[4]) if len(sys.argv) > 4 else 4
d = np.abs(a.astype(int) - b.astype(int)).max(axis=2)
mask = d > 0
H, W = mask.shape
S, Z = 48, 8
rows, taken = [], np.zeros_like(mask)
for _ in range(places):
    left = mask & ~taken
    if not left.any():
        break
    ys, xs = np.nonzero(left)
    # The place with most differing pixels within a square about it.
    best, at = -1, (0, 0)
    for y, x in zip(ys[::max(1, len(ys) // 400)], xs[::max(1, len(xs) // 400)]):
        y0, x0 = max(0, min(H - S, y - S // 2)), max(0, min(W - S, x - S // 2))
        n = int(left[y0:y0 + S, x0:x0 + S].sum())
        if n > best:
            best, at = n, (y0, x0)
    y0, x0 = at
    taken[y0:y0 + S, x0:x0 + S] = True
    ca, cb = a[y0:y0 + S, x0:x0 + S], b[y0:y0 + S, x0:x0 + S]
    cd = (ca // 3).copy()
    cd[mask[y0:y0 + S, x0:x0 + S]] = [255, 0, 0]
    row = np.concatenate([ca, np.full((S, 2, 3), 255, np.uint8), cb, np.full((S, 2, 3), 255, np.uint8), cd], axis=1)
    rows.append(np.asarray(Image.fromarray(row).resize((row.shape[1] * Z, S * Z), Image.NEAREST)))
    print(f"place x {x0}-{x0 + S} y {y0}-{y0 + S}: {best} pixels")
sheet = np.concatenate([np.concatenate([r, np.full((6, r.shape[1], 3), 255, np.uint8)]) for r in rows])
Image.fromarray(sheet).save(out)
