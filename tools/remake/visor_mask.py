"""Find the cockpit glass in a concept's front view and write it as a mask.

    python tools/remake/visor_mask.py <concept-front.png> <parts.json> <mask.png> [--search 0.25] [--dark 95] [--hull]

`--dark` sets another limit than DARK: the Timber Wolf's pane is painted at
about 81, its darker side facet at 76, so at 80 only the facet was found.

`--hull` fills the found region's convex hull: a faceted canopy shades its
facets differently, and the one facing the viewer can be lighter than DARK
(the Catapult's, whose darker side facets are all the fill finds).

The concept is the authority for where the glass is: a reimagining may raise,
widen or reshape the windscreen, and the generated model is built from the
concept, not from the original. The original windscreen only says where to
look. The glass is the largest dark region in the front view within that
search area, the original windscreen's box grown by `SEARCH` on every side.

`mask.png` is the front view's size, white where the glass is. It is a plain
image so that a wrong pick can be painted over by hand; `fit_parts.py` reads it
with `--visor-mask`.
"""
import json
import sys
from collections import deque

import numpy as np
from PIL import Image

# How far past the original windscreen's box to search, as a fraction of its
# size. The Commando's second concept raised its visor by about half its height.
# `--search` sets another: the Catapult's windscreen wraps round its nose, so
# its box is wide, and grown by its own size it reached the missile boxes'
# dark tube faces, which were the largest dark region; 0.25 found the pane.
SEARCH = 1.0
# Darker than this is glass. The concepts paint the pane matte dark grey
# (luminance about 65) against armour at about 110.
DARK = 80
WINDSCREEN = "WINSH"
# Pixels shaved off the dark area before the fill, so the plates' ink outlines
# (one or two pixels wide at 512) do not connect the pane to every seam.
ERODE = 2


def shift_all(mask, combine):
    """Combine a mask with its four one-pixel shifts: `and` erodes, `or` dilates."""
    out = mask.copy()
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        out = combine(out, np.roll(np.roll(mask, dy, axis=0), dx, axis=1))
    return out


def convex_fill(region):
    """The region's convex hull, filled (Andrew's monotone chain)."""
    from PIL import ImageDraw
    ys, xs = np.nonzero(region)
    points = sorted(set(zip(xs.tolist(), ys.tolist())))

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in points:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(points):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    image = Image.new("L", (region.shape[1], region.shape[0]), 0)
    ImageDraw.Draw(image).polygon(lower[:-1] + upper[:-1], fill=255, outline=255)
    return np.asarray(image) > 127


def main():
    args = sys.argv[1:]
    search = SEARCH
    hull = "--hull" in args
    if hull:
        args.remove("--hull")
    if "--search" in args:
        at = args.index("--search")
        search = float(args[at + 1])
        del args[at:at + 2]
    dark_below = DARK
    if "--dark" in args:
        at = args.index("--dark")
        dark_below = float(args[at + 1])
        del args[at:at + 2]
    front_path, parts_path, out = args[:3]
    report = json.load(open(parts_path))
    image = np.asarray(Image.open(front_path).convert("RGB")).astype(np.float32)
    size = image.shape[0]
    units = report["sheet"]["orthographic_units_per_pixel"] * report["sheet"]["panel_pixels"] / size
    lo, hi = report["bounds"]["min"], report["bounds"]["max"]
    cx, cy = (lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2

    def pixel(x, y):
        return size / 2 + (x - cx) / units, size / 2 - (y - cy) / units

    windscreen = next(p for p in report["parts"] if p["name"].upper().endswith(WINDSCREEN))
    (x0, y0), (x1, y1) = pixel(windscreen["bounds"]["min"][0], windscreen["bounds"]["max"][1]), \
        pixel(windscreen["bounds"]["max"][0], windscreen["bounds"]["min"][1])
    grow_x, grow_y = (x1 - x0) * search, (y1 - y0) * search
    x0, x1 = int(max(0, x0 - grow_x)), int(min(size, x1 + grow_x))
    y0, y1 = int(max(0, y0 - grow_y)), int(min(size, y1 + grow_y))

    dark = image.mean(axis=2) < dark_below
    # The concepts outline every plate in a dark ink line, and a flood fill
    # through the pane follows those lines into every seam on the head.
    # Shrinking the dark area by `ERODE` pixels cuts the lines, which are
    # thinner than that, and leaves the pane; it is grown back afterwards,
    # within the dark pixels.
    core = dark.copy()
    for _ in range(ERODE):
        core = shift_all(core, np.logical_and)
    seen = np.zeros_like(core)
    best = []
    for sy in range(y0, y1):
        for sx in range(x0, x1):
            if not core[sy, sx] or seen[sy, sx]:
                continue
            region, queue = [], deque([(sy, sx)])
            seen[sy, sx] = True
            while queue:
                y, x = queue.popleft()
                region.append((y, x))
                for ny, nx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                    if y0 <= ny < y1 and x0 <= nx < x1 and core[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        queue.append((ny, nx))
            if len(region) > len(best):
                best = region
    if not best:
        raise SystemExit("no dark region near the original windscreen; paint the mask by hand")

    region = np.zeros((size, size), bool)
    for y, x in best:
        region[y, x] = True
    for _ in range(ERODE):
        region = np.logical_and(shift_all(region, np.logical_or), dark)
    if hull:
        region = convex_fill(region)
    Image.fromarray(region.astype(np.uint8) * 255).save(out)
    ys, xs = np.nonzero(region)
    best = list(zip(ys, xs))
    print(f"visor: {len(best)} pixels, x {min(xs)}-{max(xs)}, y {min(ys)}-{max(ys)} "
          f"(searched x {x0}-{x1}, y {y0}-{y1})")


main()
