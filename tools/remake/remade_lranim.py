# sol1's billboard redrawn sharp (wave 5, P11; the owner's Q22 of stage 8:
# "yes, with the next texture lane"): writes Enhanced's remade recipes for
# the 32 frames LRANIM01-32 ("Death or Glory" written on and off in red
# script), crates/mercs-texgen/remade/signage/LRANIM<nn>.json.
#
# Measured from the player's archive, as P10's '07' was; nothing of the
# original is written. What the frames are (measured, P11's report):
# - every frame is a subset of one lettering, the union of the 32 frames'
#   painted texels (3,201 texels; no frame paints a texel outside it);
# - every painted column of a frame holds one palette entry (sol1's
#   SOL10NDA: 47 (252,12,12), 10 (196,0,0), 9 (100,0,0), 8 (36,0,0)), so
#   the fade from bright to dark red runs across the board by column.
#
# The remake:
# - the lettering is followed along its outline (the union's signed
#   distance, interpolated to 8 times the size, as the remade textures carry
#   a keyed mask, ADR 0047 decision 5), thinned to its centre lines and laid
#   as round-ended strokes whose width is the outline's measured there;
# - each frame's cutout paints the strokes the frame paints (half or more of
#   the original texels a stroke covers painted in that frame);
# - each frame's colour is laid by column, as the frame's own runs: a band
#   per run, its entry's colour, every unpainted column taking its nearer
#   painted neighbour's.
#
#   python -I remade_lranim.py <MW2.PRJ> <out-dir> [<review-dir>]
#
# The review dir gets lettering.npz (the union, its outline at 8x, the
# strokes rasterised) and fidelity.txt.
import hashlib
import json
import os
import struct
import sys

import numpy as np
from scipy import ndimage

SCALE = 8
FRAMES = 32
# Longest stroke piece, in the original's texels: the reveal's step.
PIECE = 6.0
# Douglas-Peucker tolerance on the smoothed centre lines, in texels.
TOLERANCE = 0.15
# The outline's smoothing (a Gaussian over its signed distance at 8x, in
# pixels), the shortest centre line kept (pixels at 8x), and the centre
# lines' smoothing along their length (their course, their width; texels).
SMOOTH = 1.5
SPUR = 12
ALONG = 1.2
WIDE = 2.0
# The share a stroke's width may change by before it is cut.
WIDTH_STEP = 0.3
SOFT = 0.0006
ENTRIES = (8, 9, 10, 47)
KEY_DOMAIN = b"OpenMercs restored image key v1\0"


class Prj:
    """Read-only PRJ reader (docs/formats/prj.md), P10's."""

    def __init__(self, path):
        self.buf = open(path, 'rb').read()
        b = self.buf
        assert b[:4] == b'PROJ'
        d = 12
        assert b[d:d + 4] == b'DDIT'
        n = struct.unpack_from('<H', b, d + 0x0C)[0]
        self.groups = {}
        for i in range(n):
            o = d + 0x0E + i * 24
            tag = b[o:o + 4].rstrip(b'\0').decode('latin1')
            io, isz, so, ssz, coff, bias = struct.unpack_from('<IIIIHH', b, o + 4)
            cap = struct.unpack_from('<H', b, io + 0x10)[0]
            entries = {}
            for rid in range(1, cap):
                eo, es = struct.unpack_from('<II', b, io + 22 + rid * 8)
                if eo and es:
                    entries[rid] = (eo + coff, es - coff)
            scap = struct.unpack_from('<H', b, so + 0x10)[0]
            names = {}
            for s in range(scap):
                so2 = so + 22 + s * 18
                nm = b[so2:so2 + 16].split(b'\0')[0].decode('latin1')
                rid = struct.unpack_from('<H', b, so2 + 16)[0]
                if nm and rid:
                    names[rid] = nm
            self.groups[tag] = (entries, names)

    def content(self, tag, rid):
        e = self.groups[tag][0].get(rid)
        return None if not e else self.buf[e[0]:e[0] + e[1]]

    def byname(self, tag):
        return {v.upper(): k for k, v in self.groups[tag][1].items()}


def frames_and_colours(prj_path):
    p = Prj(prj_path)
    cels = p.byname('CEL')
    frames = []
    for n in range(1, FRAMES + 1):
        c = p.content('CEL', cels[f'LRANIM{n:02}'])
        w, h = struct.unpack_from('<HH', c, 0)
        assert (w, h) == (128, 128)
        frames.append(np.frombuffer(c[4:4 + w * h], np.uint8).reshape(h, w))
    pc = p.content('PAL', p.byname('PAL')['SOL10NDA'])
    colours = {e: (pc[3 * e] << 2, pc[3 * e + 1] << 2, pc[3 * e + 2] << 2) for e in ENTRIES}
    return np.stack(frames), colours


def outline(union):
    """The union's inside at SCALE times the size: its signed distance to
    the edge (half a texel short of the nearest texel across it, as
    mercs_texgen::alpha measures a keyed mask) interpolated bilinearly."""
    inside = ndimage.distance_transform_edt(union) - 0.5
    outside = ndimage.distance_transform_edt(~union) - 0.5
    sd = np.where(union, inside, -outside)
    n = union.shape[0] * SCALE
    at = (np.arange(n) + 0.5) / SCALE - 0.5
    ys, xs = np.meshgrid(at, at, indexing='ij')
    hi = ndimage.map_coordinates(sd, [ys, xs], order=1, mode='nearest')
    return ndimage.gaussian_filter(hi, SMOOTH) > 0.0


def thin(mask):
    """Zhang-Suen thinning to one-pixel centre lines."""
    img = np.pad(mask.astype(np.uint8), 1)
    changed = True
    while changed:
        changed = False
        for step in (0, 1):
            p2 = img[:-2, 1:-1]
            p3 = img[:-2, 2:]
            p4 = img[1:-1, 2:]
            p5 = img[2:, 2:]
            p6 = img[2:, 1:-1]
            p7 = img[2:, :-2]
            p8 = img[1:-1, :-2]
            p9 = img[:-2, :-2]
            ring = [p2, p3, p4, p5, p6, p7, p8, p9, p2]
            b = sum(ring[:8])
            a = sum(((ring[i] == 0) & (ring[i + 1] == 1)).astype(np.uint8) for i in range(8))
            if step == 0:
                c = p2 * p4 * p6
                d = p4 * p6 * p8
            else:
                c = p2 * p4 * p8
                d = p2 * p6 * p8
            core = img[1:-1, 1:-1]
            drop = (core == 1) & (b >= 2) & (b <= 6) & (a == 1) & (c == 0) & (d == 0)
            if drop.any():
                core[drop] = 0
                changed = True
    return img[1:-1, 1:-1].astype(bool)


NEIGHBOURS = [(-1, 0), (0, 1), (1, 0), (0, -1), (-1, -1), (-1, 1), (1, 1), (1, -1)]


def polylines(skeleton, shortest):
    """The centre lines as pixel chains: walked from each line's end (then
    from any pixel left), each step to an unwalked neighbour, the straightest
    first; a chain shorter than `shortest` pixels is a spur of the outline's
    texel steps, which its neighbours' round ends cover, and is dropped."""
    pixels = set(zip(*np.nonzero(skeleton)))

    def around(p):
        return [(p[0] + dy, p[1] + dx) for dy, dx in NEIGHBOURS if (p[0] + dy, p[1] + dx) in pixels]

    walked = set()
    chains = []
    ends = sorted(p for p in pixels if len(around(p)) == 1)
    for start in ends + sorted(pixels):
        if start in walked:
            continue
        chain = [start]
        walked.add(start)
        while True:
            step = [q for q in around(chain[-1]) if q not in walked]
            if not step:
                break
            if len(chain) >= 2:
                d = (chain[-1][0] - chain[-2][0], chain[-1][1] - chain[-2][1])
                step.sort(key=lambda q: -((q[0] - chain[-1][0]) * d[0] + (q[1] - chain[-1][1]) * d[1]))
            walked.add(step[0])
            chain.append(step[0])
        if len(chain) >= shortest:
            chains.append(chain)
    return chains


def simplify(points, tolerance):
    """Douglas-Peucker: the indices kept."""
    keep = {0, len(points) - 1}
    stack = [(0, len(points) - 1)]
    while stack:
        i, j = stack.pop()
        if j <= i + 1:
            continue
        a, b = points[i], points[j]
        ab = b - a
        length = np.hypot(*ab)
        seg = points[i + 1:j] - a
        if length < 1e-9:
            dist = np.hypot(seg[:, 0], seg[:, 1])
        else:
            dist = np.abs(ab[0] * seg[:, 1] - ab[1] * seg[:, 0]) / length
        k = int(np.argmax(dist))
        if dist[k] > tolerance:
            keep.add(i + 1 + k)
            stack += [(i, i + 1 + k), (i + 1 + k, j)]
    return sorted(keep)


def strokes(mask_hi):
    """Round-ended strokes in the original's texels: (x0, y0, x1, y1,
    width). Each centre line is smoothed along its length (its course over
    ALONG texels, its width over WIDE), so the original's texel steps leave
    no wobble; then cut where it bends past TOLERANCE, its width changes by
    more than a fifth, or a piece would pass PIECE."""
    radius = ndimage.distance_transform_edt(mask_hi)
    out = []
    for path in polylines(thin(mask_hi), SPUR):
        pts = np.array([((x + 0.5) / SCALE, (y + 0.5) / SCALE) for y, x in path])
        rad = np.array([radius[y, x] / SCALE for y, x in path])
        closed = len(path) > 2 and path[0] == path[-1]
        mode = 'wrap' if closed else 'nearest'
        step = np.hypot(*np.diff(pts, axis=0).T).mean()
        pts = np.stack([ndimage.gaussian_filter1d(pts[:, k], ALONG / step, mode=mode) for k in (0, 1)], 1)
        rad = ndimage.gaussian_filter1d(rad, WIDE / step, mode=mode)
        keep = simplify(pts, TOLERANCE)
        cuts = [keep[0]]
        for b in keep[1:]:
            a = cuts[-1]
            for i in range(a + 1, b + 1):
                span = np.hypot(*(pts[i] - pts[a]))
                width_moved = abs(rad[i] - rad[a]) > WIDTH_STEP * max(rad[a], 1.0 / SCALE)
                if i < b and (span >= PIECE or width_moved):
                    cuts.append(i)
                    a = i
            cuts.append(b)
        for a, b in zip(cuts[:-1], cuts[1:]):
            if b <= a:
                continue
            r = float(rad[a:b + 1].mean())
            out.append((pts[a][0], pts[a][1], pts[b][0], pts[b][1], 2.0 * r + 1.0 / SCALE))
    return out


def rasterise(segments, n):
    """The strokes' union on an n by n grid over the 128-texel frame."""
    texel = 128.0 / n
    at = (np.arange(n) + 0.5) * texel
    ys, xs = np.meshgrid(at, at, indexing='ij')
    out = np.zeros((n, n), bool)
    for x0, y0, x1, y1, w in segments:
        lo_x, hi_x = min(x0, x1) - w, max(x0, x1) + w
        lo_y, hi_y = min(y0, y1) - w, max(y0, y1) + w
        cx = slice(max(0, int(lo_x / texel)), min(n, int(hi_x / texel) + 2))
        cy = slice(max(0, int(lo_y / texel)), min(n, int(hi_y / texel) + 2))
        px, py = xs[cy, cx], ys[cy, cx]
        dx, dy = x1 - x0, y1 - y0
        ll = dx * dx + dy * dy
        t = np.clip(((px - x0) * dx + (py - y0) * dy) / ll, 0, 1) if ll > 0 else 0.0
        d = np.hypot(px - (x0 + t * dx), py - (y0 + t * dy))
        out[cy, cx] |= d <= w / 2
    return out


def covered(segment, union):
    """The original texels inside the lettering a stroke runs over."""
    x0, y0, x1, y1, _ = segment
    steps = max(2, int(np.hypot(x1 - x0, y1 - y0) / 0.25) + 1)
    found = set()
    for t in np.linspace(0, 1, steps):
        x, y = int(x0 + (x1 - x0) * t), int(y0 + (y1 - y0) * t)
        if 0 <= x < 128 and 0 <= y < 128 and union[y, x]:
            found.add((y, x))
    return found


def bands(frame):
    """The frame's colour by column: (x0, x1, entry) runs over the whole
    width, each unpainted column taking its nearer painted neighbour's."""
    painted = frame != 255
    by_column = {}
    for x in range(128):
        values = frame[:, x][painted[:, x]]
        if len(values):
            by_column[x] = int(np.bincount(values).argmax())
    if not by_column:
        return []
    known = sorted(by_column)
    entries = []
    for x in range(128):
        nearest = min(known, key=lambda k: (abs(k - x), k))
        entries.append(by_column[nearest])
    runs = []
    for x, e in enumerate(entries):
        if runs and runs[-1][2] == e:
            runs[-1][1] = x + 1
        else:
            runs.append([x, x + 1, e])
    return runs


def hexa(rgb):
    return '#%02x%02x%02x' % rgb


def t(v):
    return round(float(v) / 128.0, 5)


def recipe(n, frame, union, segments, colours):
    name = f'LRANIM{n:02}'
    painted = frame != 255
    shown = []
    for s in segments:
        cover = covered(s, union)
        if cover and sum(painted[y, x] for y, x in cover) * 2 >= len(cover):
            shown.append(s)
    runs = bands(frame)
    tone = {e: round(k / (len(ENTRIES) - 1), 5) for k, e in enumerate(ENTRIES)}
    values = frame[painted]
    dominant = int(np.bincount(values).argmax()) if len(values) else ENTRIES[0]
    # **The broad colour** the generator holds the remake's mean to
    # (mercs_texgen's match_colour, ADR 0047 decision 4): the mean of what
    # these strokes paint in their bands' colours, so the fade is kept.
    broad = colours[dominant]
    if shown:
        cover = rasterise(shown, 256)
        by_column = np.zeros((256, 3))
        for x0, x1, e in runs:
            by_column[x0 * 2:x1 * 2] = colours[e]
        mean = (cover[:, :, None] * by_column[None, :, :]).sum((0, 1)) / cover.sum()
        broad = tuple(int(round(c)) for c in mean)
    lines =[{"line": [t(x0), t(y0), t(x1), t(y1)], "width": t(w), "round": t(w / 2)}
             for x0, y0, x1, y1, w in shown]
    rects = []
    for x0, x1, e in runs:
        # A hair past each edge, so neighbouring bands leave no seam.
        lo = max(0.0, t(x0) - 0.0005)
        hi = min(1.0, t(x1) + 0.0005)
        rects.append({"rect": [round(lo, 5), 0.0, round(hi, 5), 1.0], "tone": tone[e]})
    layers = []
    if rects:
        layers.append({
            "name": "the frame's red by column, as the original's runs",
            "mode": "blend",
            "pattern": {"shapes": {"shapes": rects, "soft": 0.0002}},
            "colours": [hexa(colours[e]) for e in ENTRIES],
            "opacity": 1.0,
            "roughness": 0.45,
        })
    layers.append({
        "name": "paint grain",
        "mode": "blend",
        "pattern": {"fbm": {"scale": 192, "octaves": 2, "contrast": 1.4}},
        "colours": ["#000000", "#ffffff"],
        "opacity": 0.03,
    })
    return name, {
        "format": 1,
        "key": hashlib.sha256(KEY_DOMAIN + name.encode()).hexdigest(),
        "names": [name],
        "family": "signage",
        "kind": "",
        "material": f"sol1's billboard, frame {n} of 32: 'Death or Glory' in red script, its strokes laid sharp along the original lettering's outline, written on and off and faded by column as the original frame is",
        "seed": 1100 + n,
        "tiles": False,
        "alpha": "keyed",
        "colour": hexa(broad),
        "relief": 0.0004,
        "occlusion": {"radius": 0.004, "strength": 1.0, "tint": 0.1},
        "base": {
            "pattern": {"flat": {"value": 0.0}},
            "colours": [hexa(colours[dominant])],
            "roughness": 0.45,
        },
        "layers": layers,
        "cutout": {
            "paint": ({"shapes": {"shapes": lines, "soft": SOFT}} if lines else {"flat": {"value": 0.0}}),
        },
    }, len(lines)


def main():
    prj, out = sys.argv[1], sys.argv[2]
    review = sys.argv[3] if len(sys.argv) > 3 else None
    frames, colours = frames_and_colours(prj)
    painted = frames != 255
    union = painted.any(0)
    mask_hi = outline(union)
    segments = strokes(mask_hi)
    drawn_hi = rasterise(segments, 128 * SCALE)
    iou = (drawn_hi & mask_hi).sum() / (drawn_hi | mask_hi).sum()
    drawn_lo = rasterise(segments, 128)
    report = [
        f"union texels {int(union.sum())}; outline at {SCALE}x {int(mask_hi.sum())} px",
        f"strokes {len(segments)}; their union against the outline: IoU {iou:.4f}",
        f"at the original's 128: texels drawn not in the union {int((drawn_lo & ~union).sum())}, in the union not drawn {int((union & ~drawn_lo).sum())}",
    ]
    os.makedirs(out, exist_ok=True)
    for n in range(1, FRAMES + 1):
        name, body, count = recipe(n, frames[n - 1], union, segments, colours)
        assert count <= 512, f"{name}: {count} strokes"
        with open(os.path.join(out, name + '.json'), 'w', newline='\n') as f:
            f.write(json.dumps(body, indent=1) + '\n')
        report.append(f"{name}: {count} strokes, {int(painted[n - 1].sum())} texels painted")
    print('\n'.join(report))
    if review:
        os.makedirs(review, exist_ok=True)
        np.savez_compressed(os.path.join(review, 'lettering.npz'), union=union, outline=mask_hi, drawn=drawn_hi,
                            segments=np.array(segments))
        with open(os.path.join(review, 'fidelity.txt'), 'w', newline='\n') as f:
            f.write('\n'.join(report) + '\n')


if __name__ == '__main__':
    main()
