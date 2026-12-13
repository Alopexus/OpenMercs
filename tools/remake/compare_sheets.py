"""Compare two six-view sheets panel by panel: silhouettes, overlap, mirroring.

    python tools/remake/compare_sheets.py <candidate.png> <reference.png> [<overlay.png>]

Both sheets are in `mercs-remake turnaround`'s layout (three across, two down:
front, left, back / right, top, three-quarter) and are compared at the
candidate's size. For each panel it prints both silhouettes' boxes and their
overlap (intersection over union), and at eight heights in the four upright
views, the silhouette's left and right edge in each. Then it checks the
candidate against itself: an orthographic back view is the mirror of the front
and the two side views mirror each other, so a view drawn unmirrored shows up.

This is how the Commando's concepts were judged: 0.86 to 0.90 against the
original for the first, and a right side view that gave the launcher arm the
barrel's cap caught in the second. Silhouettes are found against each panel's
own background, estimated from its border.

The overlay, if asked for, draws each panel's silhouettes in three colours:
red where only the reference has one, blue where only the candidate has, grey
where both do.
"""
import sys

import numpy as np
from PIL import Image

NAMES = ["front", "left", "back", "right", "top", "three-quarter"]
THRESHOLD = 40  # summed RGB distance from the background that counts as model


def panels(image):
    width, height = image.size
    size = width // 3
    pixels = np.asarray(image.convert("RGB")).astype(np.int32)
    out = {}
    for index, name in enumerate(NAMES):
        column, row = index % 3, index // 3
        panel = pixels[row * size:(row + 1) * size, column * size:(column + 1) * size]
        border = np.concatenate([panel[0], panel[-1], panel[:, 0], panel[:, -1]])
        out[name] = np.abs(panel - np.median(border, axis=0)).sum(axis=2) > THRESHOLD
    return out, size


def box(mask):
    ys, xs = np.nonzero(mask)
    return xs.min(), ys.min(), xs.max(), ys.max()


def iou(a, b):
    return (a & b).sum() / max((a | b).sum(), 1)


def main():
    candidate_path, reference_path = sys.argv[1:3]
    overlay_path = sys.argv[3] if len(sys.argv) > 3 else None
    candidate = Image.open(candidate_path)
    reference = Image.open(reference_path).convert("RGB").resize(candidate.size, Image.LANCZOS)
    mine, size = panels(candidate)
    theirs, _ = panels(reference)

    for name in NAMES:
        m, t = mine[name], theirs[name]
        bm, bt = box(m), box(t)
        print(f"{name:14s} reference x{bt[0]}-{bt[2]} y{bt[1]}-{bt[3]}  candidate x{bm[0]}-{bm[2]} y{bm[1]}-{bm[3]}  "
              f"IoU {iou(m, t):.2f}  area ratio {m.sum() / max(t.sum(), 1):.2f}")
        if name in ("front", "left", "back", "right"):
            rows = []
            for fraction in (0.05, 0.2, 0.3, 0.45, 0.6, 0.75, 0.9, 0.98):
                y = int(bt[1] + fraction * (bt[3] - bt[1]))
                spans = []
                for mask in (t, m):
                    xs = np.nonzero(mask[y])[0]
                    spans.append(f"{xs.min()}-{xs.max()}" if len(xs) else "-")
                rows.append(f"{fraction:.2f}: {spans[0]} | {spans[1]}")
            print("    " + "   ".join(rows))

    for a, b in (("front", "back"), ("left", "right")):
        print(f"candidate {a} vs {b}: mirrored IoU {iou(mine[a], mine[b][:, ::-1]):.2f}, "
              f"unmirrored {iou(mine[a], mine[b]):.2f} (mirrored should win; a near-symmetric "
              f"Mech makes front and back ambiguous)")

    if overlay_path:
        sheet = Image.new("RGB", (size * 3, size * 2), (255, 255, 255))
        for index, name in enumerate(NAMES):
            m, t = mine[name], theirs[name]
            panel = np.full((size, size, 3), 255, np.uint8)
            panel[t & ~m] = (220, 60, 60)
            panel[m & ~t] = (60, 90, 220)
            panel[m & t] = (150, 150, 150)
            sheet.paste(Image.fromarray(panel), ((index % 3) * size, (index // 3) * size))
        sheet.save(overlay_path)
        print("wrote", overlay_path)


main()
