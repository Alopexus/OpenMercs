"""A canyon wall made anew: the canyon's side of a tableland.

The mcc maps' canyon walls (mcc2scn1's TL1MCCIW, mcc3scn1 and mcc6scn1's
TL1MCRVA and TL1MCRVB) are leaning ribbons in the archive: a face 142 or
239 m high, kilometres long, with nothing behind it. The owner chose what
stands behind: "A tableland". This kind makes of such a ribbon

- **the face**: a cliff of rock on the original's foot line. The talus toe
  lies on that line and nothing comes forward of it (the ground in front
  is not flat). From the toe the talus rises at the angle of repose to the
  cliff; the cliff is the butte kind's (`butte.py`): beds of unequal
  thickness, each sheer, ledges between them that slope, widen and pinch
  out, each band stepped in and out on joint blocks. How much of that
  fits depends on how far the original leaned: its footprint is a band
  10 to 120 m wide behind the foot line, so where the band is narrow the
  ledges are narrow and the rim stands behind the original's top line, and
  where it is wide the ledges are benches;
- **the lower cliff keeps the face's line**: it stands where the lean puts
  it, a few metres behind the foot line, with a talus a few metres high
  (more in patches, where the cliff is drawn back for it). The coves and
  the rim's wander act only over a height that varies along the wall, so a
  cove hangs: its floor is a bench part of the way up, and a Mech on the
  canyon's floor meets the wall where the original stood;
- **the rim**: coved, wandering, broken on joints, weathered round;
- **the tableland**: level rock at the original's height, running `back`
  metres behind the original's top line;
- **the back**: a plain cliff that leans a little and faces outward. The
  relief behind the wall is not flat and differs from scene to scene and
  with the relief's strength, so its foot does not sit on the ground: it
  lies `depth` metres under the floor plane, deeper than any ground the
  strongest relief makes there;
- **the two ends**: each a plain cliff of one plane, rising from the end's
  cut at the floor's level. In the original's band, on flat ground, its
  border is on the floor; past the band the border under it dives to the
  back's depth. A cut is square to the foot line at its tip; where the
  original's own end edge leans in over the wall (RVA's north) the band
  narrows to nothing at the tip, and the cut is set in until it crosses
  the whole band;
- **a cave**, where a group asks for one (`cave`: IW's, with one of
  mcc2scn1's spawns in it): a natural cave in bedded rock, from a mouth on
  the foot line through the spawn to a closed end. It is chambers, each
  the rock fallen out under one bed (`_cave_chambers`): none square to
  another, their walls leaning in, their roofs on four beds and each
  falling its own way, so the brow steps and the roof hangs lower in
  places; fallen blocks and scree lie at the mouth's sides and along the
  walls, never round the spawn. No cutting stands before the mouth: the
  first chambers leave the cliff's own face. The wall's own surface is
  first held high over the hall (`_cave_hold`), then the chambers are
  taken out of the wall and the fallen rock put back by Blender's exact
  boolean, as a bore is cut (`bore.py`, whose reasons for the rock over a
  roof and the leaning walls are this cave's too). Only the part of the
  wall round the hall goes to the cut.

One height over each point, but in a cave.

**A foot in two lines** (`join_foot`): IW's tall face carries on over its
cave's mouth with no edge on the floor, so its foot is two lines; the group
names the points through which they are one.

**The mesh is this kind's own** (`triangulate`). A wall is kilometres long
and 142 m of it stand in 10 to 70 m of plan, so the group's grid cannot
hold its face (a face of 85 degrees moves 17 m of height in a 1.5 m cell)
and corners cannot be spent as a butte's are. The face is meshed along
**rays**: from each point of the toe a line runs back across the face, the
cliff's profile is read along it from the same formulas at a quarter of a
metre (not from the grid), reduced to its corners (the toe, the talus's
top, each bed's two edges, the rim), and each ray is joined to the next.
So a triangle follows a bed from ray to ray and a bed's edge lies where
the formula puts it. Rays stand close near the play (the scenes' markers
and spawns) and wide far from it. Behind the rays' ends the level top and
the back cliff are a plain triangulation in plan. Two options are for
walls the plain way does not fit, and are off unless a group asks, so a
wall built without them keeps its bytes: `ray_uncross` eases the rays'
bearings behind a corner the wall turns round, where neighbours would
cross within their lengths; `ray_end` ends a ray the first time it stands
on the top, where a tableland is narrower than a ray is long.

A package names the plan of its back to the check (`remake.json`'s
`beyond`, the region where a corner may lie deep under the ground:
`world-sheet-check`, ADR 0049) and says it wants no props (`dressing`).
"""
import json
import math
import subprocess
import sys
from pathlib import Path

import contourpy
import numpy as np
from matplotlib.path import Path as Outline
from numba import njit
from PIL import Image, ImageDraw
from scipy import ndimage
from scipy.spatial import Delaunay

from . import bore as Bore
from . import field as F
from .butte import _blocks, _fall, _no_pits

DEFAULTS = {
    # the toe: this far behind the original's foot line (metres), so the
    # border lies inside the original's footprint
    'toe_inset': 0.3,
    # the tableland: how far its level top runs behind the original's top
    # line (metres), the back cliff's lean (degrees from level) and how far
    # under the floor plane its foot lies
    'back': 365.0,
    'back_slope': 80.0,
    'depth': 175.0,
    # how fast the border dives where an end leaves the original's band
    # (metres down a metre out)
    'dive': 5.67,
    # the rim: this far behind the original's top line, and never nearer
    # the foot line than `run_floor`; coves, a wander and joint blocks as
    # the butte's, at a wall's size
    'rim_retreat': 3.0,
    'run_floor': 24.0,
    'band_sigma': 30.0,
    'cove_depth': 20.0,
    'cove_wavelength': 150.0,
    'cove_share': 0.3,
    'rim_wander': 4.0,
    'rim_wavelength': 60.0,
    'joint_size': 30.0,
    'joint_step': 6.0,
    'joint_turn': 24.0,
    'blade_least': 6.0,
    'pinnacle_least': 150.0,
    'rim_round': 2.0,
    'rim_round_width': 9.0,
    # the beds, from the rim down: the share of the height, the face's
    # slope in degrees, the ledge's width against `ledge_width`. What is
    # left under the last falls at `low_slope`. Few and thick: a wall is
    # seen from a hundred metres and more
    'beds': [[0.10, 86.0, 0.6], [0.07, 80.0, 1.1], [0.17, 85.0, 0.8], [0.08, 78.0, 1.2], [0.15, 84.0, 0.9],
             [0.11, 81.0, 1.0], [0.17, 85.0, 0.7]],
    'low_slope': 80.0,
    'band_wander': 0.3,
    'band_wavelength': 110.0,
    'ledge_width': 7.0,
    'ledge_share': 0.6,
    'ledge_wavelength': 70.0,
    'ledge_slope': 24.0,
    # the ledges take this share of the room the lean leaves behind the
    # sheer faces, between these limits of their full width; the talus
    # takes the rest
    'ledge_part': 0.85,
    'ledge_least': 0.2,
    'ledge_most': 2.4,
    # the lower cliff keeps the face's line: it stands where the lean puts
    # it, by +-`low_wander` metres and its own joint steps, drawn back
    # `apron` metres more in patches (`apron_share` of the wall) where the
    # talus then climbs. The coves and the rim's wander act only over
    # `low_share` of the height, by +-`low_height_wander` of it and stepped
    # `low_joint_step` metres block by block: a cove's floor hangs there
    'low_wander': 2.0,
    'low_joint_step': 2.5,
    'apron': 10.0,
    'apron_share': 0.3,
    'apron_wavelength': 220.0,
    'low_share': 0.4,
    'low_height_wander': 0.35,
    'low_height_wavelength': 120.0,
    'band_joint_scale': 1.6,
    'band_joint_step': 3.0,
    # behind the original's top line the ground is the relief's, which
    # stands up to 20 m over the floor at the strength the game flies: no
    # ground of the sheet lies lower than this there (a cove's floor
    # hangs), by +-`out_wander` of itself from place to place and stepped
    # block by block, so no one bench runs along the wall; never under
    # `out_least`
    'out_floor': 26.0,
    'out_wander': 0.3,
    'out_wavelength': 90.0,
    'out_joint_step': 9.0,
    'out_least': 22.0,
    'out_rise': 4.0,
    # the talus
    'talus_slope': 35.0,
    'talus_wander': 3.5,
    'talus_cones': 0.22,
    'talus_cone_wavelength': 45.0,
    'talus_most': 0.42,
    'foot': 4.0,
    # rain on the talus, and scree
    'drops_per_node': 1.0,
    'rain_lifetime': 60,
    'rain_radius': 2.0,
    'rain_capacity': 5.0,
    'rain_erode': 0.3,
    'rain_deposit': 0.3,
    'rain_unit': 75.0,
    'scree_limit': 39.0,
    'scree_rounds': 40,
    'scree_rate': 0.5,
    'walk_limit': 40.0,
    'rough_amp': 0.4,
    'rough_wavelength': 7.0,
}

MESH = {
    # the toe's spacing, which is the rays' (metres): near the play and far
    # from it; the ends where they stand on the floor and where they dive;
    # the buried back
    'spacing': 3.5,
    'spacing_far': 8.0,
    'spacing_end': 5.0,
    'spacing_dive': 4.0,
    'spacing_back': 40.0,
    # near the play: within `near` metres of a marker or a spawn; far: past
    # `far`. A corner far off is worth `far_weight` of one near, a corner on
    # the buried back `back_weight`
    'near': 450.0,
    'far': 900.0,
    'far_weight': 0.3,
    'back_weight': 0.08,
    # a ray: read every `ray_step` metres, its bearing the foot line's own
    # smoothed over `ray_sigma` metres of it (so rays do not cross behind a
    # corner) and eased onto an end's cut over `ray_ease`; reduced to the
    # corners that stand more than `profile_tolerance` metres off the
    # straight line between their neighbours (near the play; more far off),
    # at most `ray_corners`
    'ray_step': 0.25,
    'ray_sigma': 30.0,
    'ray_ease': 40.0,
    'profile_tolerance': 0.6,
    'ray_corners': 24,
    # where the smoothing is not enough (a deep face behind a sharp corner
    # the wall turns round): ease the bearings until no two neighbours cross
    # within their lengths. Off unless a group asks: it moves rays, and a
    # wall built without it keeps its bytes
    'ray_uncross': False,
    # where a ray ends: the last time it is near a rim (None), or the first
    # time it stands well inside the main plateau ('first': a wall with a
    # tableland narrower than its rays are long)
    'ray_end': None,
    # the top and the back: the plain mesh's tolerance (metres, square to
    # the triangle) and its seeds' spacing
    'tolerance': 1.0,
    'coarse': 90.0,
    'max_points': 3000,
}


def room(params, top):
    """How far past the original's box the grid must reach (metres): the
    tableland, its back cliff's run and a margin."""
    p = dict(DEFAULTS)
    p.update(params or {})
    return p['back'] + (top + p['depth']) / np.tan(np.radians(p['back_slope'])) + 40.0


def manifest(aux, offset=(0.0, 0.0)):
    """What a wall's `remake.json` says besides a sheet's fields: `beyond`,
    the plan behind the original's top line (polygons of [x, z] metres in
    the sheet's model frame) where `world-sheet-check` lets the back lie
    deep under the ground, and `dressing`: no prop stands on a tableland."""
    return {'beyond': [[[round(float(q[0] - offset[0]), 2), round(float(q[1] - offset[1]), 2)] for q in poly]
                       for poly in aux['beyond']],
            'dressing': 'bare'}


def _chain(tris, floor, top, join=None):
    """The wall's foot as one ordered line: its corners (n, 2: x z), each
    segment's front normal in plan (the side its face looks to) and how far
    the face's top stands behind the segment (the band's width there).

    `join`: points (x z) through which a foot in two lines is one (IW's
    tall face carries on over its cave's mouth with no edge on the floor:
    the first line's end, these points, the second line's start). A joining
    segment looks the way its neighbours do and takes the mean of their
    bands."""
    key = lambda q: (round(float(q[0]), 3), round(float(q[2]), 3))
    nxt, seg = {}, {}
    for t in tris:
        normal = np.cross(t[1] - t[0], t[2] - t[0])
        for i in range(3):
            a, b, c = t[i], t[(i + 1) % 3], t[(i + 2) % 3]
            if abs(a[1] - floor) < 0.01 and abs(b[1] - floor) < 0.01 and c[1] - floor > 0.5 * top:
                nxt.setdefault(key(a), []).append(key(b))
                nxt.setdefault(key(b), []).append(key(a))
                seg[(key(a), key(b))] = seg[(key(b), key(a))] = (normal, c)
    ends = sorted(k for k, v in nxt.items() if len(v) == 1)
    if join is not None and len(ends) == 4 and not any(len(v) > 2 for v in nxt.values()):
        return _joined(nxt, seg, ends, [tuple(float(c) for c in q) for q in join])
    if len(ends) != 2 or any(len(v) > 2 for v in nxt.values()):
        raise ValueError(f'the foot is not one line ({len(ends)} ends): this kind makes a wall of one chain')
    line = [ends[0]]
    prev = None
    while True:
        step = [k for k in nxt[line[-1]] if k != prev]
        if not step:
            break
        prev = line[-1]
        line.append(step[0])
    if len(line) != len(nxt):
        raise ValueError('the foot is not one line: a part of it stands apart')
    pts = np.array(line, dtype=np.float64)
    front, band = [], []
    for a, b in zip(line[:-1], line[1:]):
        normal, apex = seg[(a, b)]
        n = np.array([normal[0], normal[2]])
        n /= np.linalg.norm(n)
        mid = (np.array(a) + np.array(b)) / 2.0
        front.append(n)
        band.append(-float((np.array([apex[0], apex[2]]) - mid) @ n))
    return pts, np.array(front), np.array(band)


def _joined(nxt, seg, ends, join):
    """`_chain` for a foot in two lines and the points that join them."""
    def walk(start):
        line, prev = [start], None
        while True:
            step = [k for k in nxt[line[-1]] if k != prev]
            if not step:
                return line
            prev = line[-1]
            line.append(step[0])

    lines = []
    for e in ends:
        if not any(e in line for line in lines):
            lines.append(walk(e))
    if len(lines) != 2 or len(lines[0]) + len(lines[1]) != len(nxt):
        raise ValueError('the foot is not two lines')
    near = lambda p, q: float(np.hypot(p[0] - q[0], p[1] - q[1]))
    # the first line ends nearest the first joining point, the second starts nearest the last
    first = min(range(2), key=lambda k: min(near(lines[k][0], join[0]), near(lines[k][-1], join[0])))
    a, b = lines[first], lines[1 - first]
    if near(a[0], join[0]) < near(a[-1], join[0]):
        a = a[::-1]
    if near(b[-1], join[-1]) < near(b[0], join[-1]):
        b = b[::-1]
    line = a + join + b
    pts = np.array(line, dtype=np.float64)
    front, band, made = [], [], []
    for p, q in zip(line[:-1], line[1:]):
        if (p, q) in seg:
            normal, apex = seg[(p, q)]
            n = np.array([normal[0], normal[2]])
            n /= np.linalg.norm(n)
            mid = (np.array(p) + np.array(q)) / 2.0
            front.append(n)
            band.append(-float((np.array([apex[0], apex[2]]) - mid) @ n))
            made.append(False)
        else:
            front.append(None)
            band.append(None)
            made.append(True)
    real = [k for k, m in enumerate(made) if not m]
    for k, m in enumerate(made):
        if not m:
            continue
        before = max(q for q in real if q < k)
        after = min(q for q in real if q > k)
        d = pts[k + 1] - pts[k]
        n = np.array([d[1], -d[0]]) / np.linalg.norm(d)
        if float(n @ (front[before] + front[after])) < 0.0:
            n = -n
        front[k] = n
        band[k] = 0.5 * (band[before] + band[after])
    return pts, np.array(front), np.array(band)


def _corner_normals(front):
    """Each foot corner's own front normal: the mean of its two segments'."""
    n = np.concatenate([front[:1], front[:-1] + front[1:], front[-1:]])
    return n / np.linalg.norm(n, axis=1, keepdims=True)


def _nearest(x, z, foot, front):
    """For points (any shape): metres to the foot line, + behind it and -
    before; and the nearest segment."""
    corner = _corner_normals(front)
    best = np.full(x.shape, np.inf)
    side = np.zeros(x.shape)
    seg = np.zeros(x.shape, dtype=np.int32)
    for k in range(len(foot) - 1):
        a, b = foot[k], foot[k + 1]
        ab = b - a
        t = ((x - a[0]) * ab[0] + (z - a[1]) * ab[1]) / float(ab @ ab)
        tc = np.clip(t, 0.0, 1.0)
        dx, dz = x - (a[0] + tc * ab[0]), z - (a[1] + tc * ab[1])
        d = np.hypot(dx, dz)
        # past a segment's end the nearest point is a corner two segments
        # share: there the side is read against the corner's own normal
        nx = np.where(t < 0.0, corner[k, 0], np.where(t > 1.0, corner[k + 1, 0], front[k, 0]))
        nz = np.where(t < 0.0, corner[k, 1], np.where(t > 1.0, corner[k + 1, 1], front[k, 1]))
        better = d < best - 1e-9
        best = np.where(better, d, best)
        side = np.where(better, -(dx * nx + dz * nz), side)
        seg = np.where(better, k, seg)
    return np.where(side >= 0.0, best, -best), seg


def _band_distance(points, tris):
    """Metres from each point (n, 2) to the original's footprint in plan
    (the union of its triangles): 0 inside it."""
    p = np.asarray(points, dtype=np.float64)
    best = np.full(len(p), np.inf)
    inside = np.zeros(len(p), dtype=bool)
    for t in tris:
        q = t[:, [0, 2]]
        sign = []
        for i in range(3):
            a, b = q[i], q[(i + 1) % 3]
            ab = b - a
            L2 = float(ab @ ab)
            if L2 < 1e-12:
                continue
            w = p - a
            sign.append(ab[0] * w[:, 1] - ab[1] * w[:, 0])
            tc = np.clip((w @ ab) / L2, 0.0, 1.0)
            best = np.minimum(best, np.hypot(w[:, 0] - tc * ab[0], w[:, 1] - tc * ab[1]))
        if len(sign) == 3:
            s = np.stack(sign)
            inside |= (s >= -1e-9).all(axis=0) | (s <= 1e-9).all(axis=0)
    return np.where(inside, 0.0, best)


def _resample(line, spacing_at, piece=40.0):
    """An open line's points again, no two further apart than the spacing
    at the place (`spacing_at(points) -> metres`, read every `piece` metres
    along a long segment); the line's own corners stay."""
    out = [line[0]]
    for a, b in zip(line[:-1], line[1:]):
        length = float(np.linalg.norm(b - a))
        if length < 1e-6:
            continue
        pieces = max(1, int(np.ceil(length / piece)))
        for q in range(pieces):
            p0, p1 = a + (b - a) * (q / pieces), a + (b - a) * ((q + 1) / pieces)
            sp = float(spacing_at(((p0 + p1) / 2.0)[None])[0])
            n = max(1, int(np.ceil(length / pieces / sp)))
            for k in range(1, n + 1):
                out.append(p0 + (p1 - p0) * (k / n))
    return np.array(out)


def _tips(tris, floor, top, foot, front, inset, band):
    """The wall's two ends as cuts: where each starts (a little inside the
    band at the foot line's tip), the bearing it runs back along and the
    bearing out of the wall across it. A cut runs square to the foot line.
    Where the original's own end edge leans in over the wall the band
    narrows to nothing at the tip, and the cut is set in along the foot
    line until it crosses the whole band (`band`: each segment's)."""
    edges = {}
    for t in tris:
        for i in range(3):
            a, b = t[i], t[(i + 1) % 3]
            key = tuple(sorted((tuple(np.round(a, 3)), tuple(np.round(b, 3)))))
            edges[key] = edges.get(key, 0) + 1
    out = []
    for tip, other, n, wide in ((foot[0], foot[1], front[0], band[0]), (foot[-1], foot[-2], front[-1], band[-1])):
        along = (tip - other) / np.linalg.norm(tip - other)
        back = -n
        set_in = False
        for (a, b), count in edges.items():
            if count != 1:
                continue
            lo, hi = (a, b) if a[1] < b[1] else (b, a)
            if abs(lo[1] - floor) < 0.01 and hi[1] - floor > 0.5 * top and abs(lo[0] - tip[0]) < 0.01 and abs(lo[2] - tip[1]) < 0.01:
                e = np.array([hi[0] - lo[0], hi[2] - lo[2]])
                e /= np.linalg.norm(e)
                if float(e @ along) < -0.02:
                    # a square cut this far in from the tip meets the leaning edge past the band's whole width
                    tip = tip - along * ((wide + 2.0) * float(-(e @ along)) / max(float(e @ -n), 0.2))
                    set_in = True
        across = along - float(along @ back) * back
        across /= np.linalg.norm(across)
        start = tip + back * (inset / max(float(back @ -n), 0.2)) - across * inset
        out.append({'start': start, 'out': across, 'back': back, 'set_in': set_in})
    return out


def _by_arc(line, spacing):
    """An open line's points again `spacing` apart by its length, its two
    ends kept."""
    seg = np.linalg.norm(np.diff(line, axis=0), axis=1)
    total = float(seg.sum())
    n = max(1, int(round(total / spacing)))
    along = np.concatenate([[0.0], np.cumsum(seg)])
    at = np.linspace(0.0, total, n + 1)
    return np.stack([np.interp(at, along, line[:, 0]), np.interp(at, along, line[:, 1])], axis=1)


def _top_line(tris, floor, top, foot):
    """The original's top corners in the foot line's order (n, 2)."""
    v = tris.reshape(-1, 3)
    high = np.unique(np.round(v[v[:, 1] - floor > 0.5 * top][:, [0, 2]], 3), axis=0)
    seg = np.linalg.norm(np.diff(foot, axis=0), axis=1)
    along = np.concatenate([[0.0], np.cumsum(seg)])
    at = []
    for q in high:
        best = (np.inf, 0.0)
        for k in range(len(foot) - 1):
            a, b = foot[k], foot[k + 1]
            ab = b - a
            t = float(np.clip(((q - a) @ ab) / (ab @ ab), 0.0, 1.0))
            dq = float(np.linalg.norm(q - (a + t * ab)))
            if dq < best[0]:
                best = (dq, along[k] + t * seg[k])
        at.append(best[1])
    return high[np.argsort(at, kind='stable')]


def _outward(line, mask, grid):
    """Unit vectors off an open line's points, away from the footprint."""
    d = np.gradient(line, axis=0)
    n = np.stack([d[:, 1], -d[:, 0]], axis=1)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    probe = line + n * 3.0 * grid.cell
    i = np.clip(np.round((probe[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
    j = np.clip(np.round((probe[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
    flip = mask[j, i]
    n[flip] *= -1.0
    return n


@njit(cache=True)
def _reduce(t, h, tolerance, most):
    """A profile's corners: the points of the line (t, h) that stand more
    than `tolerance` off the straight line between the corners already
    kept, the furthest first, until none does or `most` are kept. The two
    ends are kept. Returns which points stay."""
    n = t.shape[0]
    keep = np.zeros(n, dtype=np.bool_)
    keep[0] = True
    keep[n - 1] = True
    count = 2
    while count < most:
        worst, at = tolerance, -1
        a = 0
        for b in range(1, n):
            if not keep[b]:
                continue
            dt, dh = t[b] - t[a], h[b] - h[a]
            length = math.sqrt(dt * dt + dh * dh)
            if length > 1e-9:
                for k in range(a + 1, b):
                    d = abs((t[k] - t[a]) * dh - (h[k] - h[a]) * dt) / length
                    if d > worst:
                        worst, at = d, k
            a = b
        if at < 0:
            break
        keep[at] = True
        count += 1
    return keep


# ---------------------------------------------------------------- a cave

CAVE = {
    # what the wall's own surface is held over (`_cave_hold`): a hall of
    # this half width at the mouth and inside (metres), widening between
    # `taper` metres in, its roof no higher than `crown`, running
    # `beyond_spawn` past the spawn. The chambers stay inside it.
    'half_mouth': 13.0,
    'half_hall': 16.0,
    'taper': [6.0, 18.0],
    'crown': 22.0,
    'beyond_spawn': 20.0,
    # the least rock over the roof and the least height of the wall's own
    # surface over the cave's floor (`bore.py` says why), and how much more
    # the wall is held to over the hall; the field is held to both from
    # `portal` + 1 m behind the foot line
    'rock': 8.0,
    'band': 12.0,
    'spare': 6.0,
    'portal': 3.0,
    # the part of the wall handed to the cut: within this of the hall
    'patch': 80.0,
    # the rock the cave opens in (`_cave_hold`): a buttress of the cliff
    # brought forward to the foot line, not a slab. Its face leans back at
    # `face` degrees from level, starting up to `face_wander` metres behind
    # the foot line (from `face_start` on: the original's footprint at the
    # mouth lies a little behind the joined foot line), each strip `column`
    # metres wide its own; its sides stand at `side` degrees, each block
    # `block` metres along the axis reaching its own `reach` metres wide of
    # the hall and standing its own `top` metres high, so its sides and its
    # top step on joints; each step eased over `ramp` metres (a sheer step
    # between two strips left fins of rock standing)
    'buttress': {'face': 84.0, 'face_start': 1.0, 'face_wander': 1.5, 'column': 8.0, 'side': 80.0,
                 'block': 9.0, 'reach': [5.0, 15.0], 'top': [42.0, 96.0], 'ramp': 1.5},
    # the cave is chambers, each a block of rock fallen out under one bed:
    # the beds' heights over the floor, how far a chamber's roof lies off
    # its bed, the beds' fall a metre along the axis and across it, and the
    # least height of a roof where a chamber opens out of the cliff
    'beds': [13.2, 15.8, 19.4, 20.8],
    'bed_wander': 0.5,
    'dip': [0.004, -0.022],
    'brow': 12.4,
    # a chamber's outline walked at this many corners and wavering by up to
    # this much (metres; the mouth's chambers, the hall's: none, its narrow
    # chambers lean too far for their rings to walk alike), and its roof's
    # edge lifted by up to `roof_rough` metres corner by corner
    'outline_points': 28,
    'waver': [0.7, 0.0],
    'roof_rough': 0.8,
    # the mouth's chambers share one roof: an arch across the mouth, not
    # centred (its crown `peak` metres off the axis), from `low` metres at
    # `span` metres either side of its crown to `high` at it, broken by up to
    # `jag` metres corner by corner where beds fell away; never under the
    # brow nor over the crown. (Their beds made the mouth a flat-topped box.)
    'arch': {'span': 15.5, 'peak': -2.5, 'low': 12.6, 'high': 19.8, 'jag': 1.4},
    # a chamber: where its numbers are counted from along the axis ('mouth':
    # the foot line, 'spawn'), from and to along the axis, from and to across
    # it, its bed, its turn (degrees), the least and the most its walls lean
    # in a metre up (each corner its own), how much of a side a corner may
    # lose, and its roof's own fall a metre across (cross-bedding)
    'chambers': [
        # the mouth's chambers stand all but upright (0.03 to 0.04 a metre: less and a
        # wall's triangles have no area in plan): a wall leaning in more puts
        # the cliff's own ground over the mouth's floor, within reach of a
        # Mech's feet there (the support takes the highest face within 10 m)
        ['mouth', -4.0, 8.0, -14.0, -1.0, 0, -8.0, 0.03, 0.04, 0.44, -0.14],
        ['mouth', -4.0, 10.0, -6.5, 7.5, 1, 6.0, 0.03, 0.04, 0.40, 0.05],
        ['mouth', -3.5, 7.0, 1.0, 11.5, 1, 12.0, 0.03, 0.04, 0.42, 0.20],
        ['mouth', -2.5, 5.0, 7.0, 14.0, 0, -10.0, 0.03, 0.04, 0.44, 0.10],
        # an alcove across the mouth under a higher bed: the brow a shallow
        # overhang, the lower chambers opening behind it, and the lintel
        # meeting the cliff behind the original's own (whose footprint at
        # the mouth lies behind the joined foot line); shallow, so its roof
        # lies only where the cliff over it is thick
        ['mouth', -4.0, 2.0, -14.5, 14.5, 2, 0.0, 0.03, 0.04, 0.42, 0.03],
        ['spawn', -14.2, 14.2, -14.2, 14.2, 2, 0.0, 0.03, 0.03, 0.28, 0.0],
        ['spawn', -9.0, 7.0, -8.0, 11.0, 3, 14.0, 0.05, 0.20, 0.30, -0.05],
        ['spawn', -2.0, 9.0, -17.8, -12.5, 0, -5.0, 0.04, 0.22, 0.30, -0.12],
        ['spawn', 2.0, 12.0, 12.0, 17.4, 1, 8.0, 0.04, 0.22, 0.30, 0.14],
        ['spawn', 12.0, 21.5, -9.0, 4.0, 1, 11.0, 0.05, 0.22, 0.30, 0.08],
        ['spawn', 17.0, 22.4, 1.0, 9.0, 0, -12.0, 0.05, 0.22, 0.34, -0.10],
    ],
    # fallen rock: where counted from, the heap's middle along and across,
    # how far its blocks lie off it, how many, a block's greatest side and
    # greatest height, and the least share of its foot its top keeps (a low
    # share is a mound of scree, a high one a block). None within `clear`
    # of the spawn, none in the lane `lane` either side of the axis from
    # the mouth to past the spawn, none within 2 m of the foot line (it is skewed a little at the mouth's ends).
    'rubble': [
        ['mouth', 5.6, -12.4, 0.6, 1, 9.6, 4.2, 0.22],
        ['mouth', 3.2, -10.6, 2.0, 4, 3.8, 4.4, 0.62],
        ['mouth', 4.6, 12.0, 0.5, 1, 7.6, 3.2, 0.22],
        ['mouth', 2.6, 11.0, 1.5, 3, 3.0, 3.2, 0.62],
        ['mouth', 8.5, -10.4, 1.8, 3, 3.4, 2.6, 0.62],
        ['spawn', 4.0, -15.5, 2.0, 4, 3.2, 2.6, 0.55],
        ['spawn', 7.0, 14.5, 2.0, 4, 3.4, 2.8, 0.55],
        ['spawn', 15.5, -4.0, 2.5, 4, 3.6, 2.6, 0.55],
    ],
    'clear': 13.0,
    'lane': 7.0,
}


def _cave_frame(cave):
    m, a = np.array(cave['mouth']), np.array(cave['axis'])
    return m, a, np.array([-a[1], a[0]])


def _cave_half(cave, u):
    """The held hall's half width `u` metres in from the mouth's line."""
    t0, t1 = cave['taper']
    return cave['half_mouth'] + (cave['half_hall'] - cave['half_mouth']) * F.smoothstep(t0, t1, u)


def _cave_rand(cave, i, j):
    """A number in [0, 1) from the cave's seed and two whole numbers."""
    return float(F._hash(np.array([int(i)]), np.array([int(j)]), int(cave.get('seed', 0)) + 4099)[0]) / 4294967296.0


def _cave_chambers(cave):
    """The chambers as the cut takes them, each (its outline on the floor,
    n by 2 along and across the axis and walked one way round; how far the
    wall at each corner leans in a metre up, most on the side away from the
    axis; its roof's plane: the height
    at the outline's middle, the fall a metre along and across, the
    middle). A chamber is a box with its corners broken off unevenly,
    turned, each corner a little out of place and leaning by its own
    amount, under a roof that falls its own way: none is square to
    another, and no two roofs lie in one plane."""
    out = []
    for k, (start, u0, u1, w0, w1, bed, turn, lean0, lean1, corner, fall) in enumerate(cave['chambers']):
        r = lambda j: _cave_rand(cave, k, j)
        box = np.array([[u0, w0], [u1, w0], [u1, w1], [u0, w1]], dtype=np.float64)
        ring = []
        for c in range(4):
            here, before, after = box[c], box[c - 1], box[(c + 1) % 4]
            for other, j in ((before, 0), (after, 1)):
                side = other - here
                ring.append(here + side * corner * (0.35 + 0.65 * r(10 + 2 * c + j)))
        ring = np.array(ring)
        middle = box.mean(axis=0)
        t = np.radians(turn)
        turn_by = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]])
        ring = (ring - middle) @ turn_by.T + middle
        ring += np.array([[(r(30 + 2 * c) - 0.5) * 0.6, (r(31 + 2 * c) - 0.5) * 0.6] for c in range(8)])
        ring[:, 0] += cave['spawn_in'] if start == 'spawn' else 0.0
        mid = ring.mean(axis=0)
        # the side away from the axis leans most: a chamber's own wall, not the one it shares
        outer = (np.abs(ring[:, 1]) > abs(mid[1])).astype(np.float64)
        leans = lean0 + (lean1 - lean0) * (0.6 * outer + 0.4 * np.array([r(50 + c) for c in range(len(ring))]))
        du, dw = cave['dip'][0], cave['dip'][1] + fall
        level = cave['beds'][int(bed)] + (r(1) - 0.5) * cave['bed_wander']
        if start == 'mouth':
            # where a chamber opens out of the cliff its roof is nowhere under the brow's least height
            level += max(0.0, cave['brow'] - float((level + (ring - mid) @ np.array([du, dw])).min()))
        out.append((ring, leans, (float(level), float(du), float(dw), float(mid[0]), float(mid[1]))))
    return out


def _cave_walk(ring, count):
    """`ring` walked again at `count` corners evenly along it."""
    closed = np.concatenate([ring, ring[:1]])
    run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(closed, axis=0), axis=1))])
    at = np.linspace(0.0, run[-1], int(count), endpoint=False)
    return np.stack([np.interp(at, run, closed[:, 0]), np.interp(at, run, closed[:, 1])], axis=1)


def _cave_waver(low, high, count, amount, r):
    """The foot's ring and the roof's walked again at `count` corners and
    both moved by one offset a corner: along the foot's normal, `amount`
    metres times two waves (three and seven to the round) of their own
    phase (`r`: the chamber's numbers). One offset for both keeps each
    wall's lean as it was."""
    low, high = _cave_walk(low, count), _cave_walk(high, count)
    side = np.roll(low, -1, axis=0) - np.roll(low, 1, axis=0)
    normal = np.stack([side[:, 1], -side[:, 0]], axis=1)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
    if float(((low - low.mean(axis=0)) * normal).sum()) < 0.0:
        normal = -normal
    t = np.arange(int(count)) / float(count)
    wave = (0.6 * np.sin(2.0 * np.pi * (3.0 * t + r(70))) + 0.4 * np.sin(2.0 * np.pi * (7.0 * t + r(71))))
    offset = normal * (amount * wave)[:, None]
    return low + offset, high + offset


def _cave_in(ring, u, w):
    """Whether (u, w) lies inside an outline (crossings counted)."""
    inside = np.zeros(np.broadcast(u, w).shape, dtype=bool)
    for (ua, wa), (ub, wb) in zip(ring, np.roll(ring, -1, axis=0)):
        if wa == wb:
            continue
        cross = ((wa > w) != (wb > w)) & (u < ua + (w - wa) * (ub - ua) / (wb - wa))
        inside ^= cross
    return inside


def _cave_roof(cave, u, w):
    """The cave's inner height over the floor (0 outside it): the highest
    roof of the chambers a point stands in. Read on the floor's outlines,
    which the leaning walls only narrow higher up."""
    u, w = np.asarray(u, dtype=np.float64), np.asarray(w, dtype=np.float64)
    out = np.zeros(np.broadcast(u, w).shape)
    for ring, _, (level, du, dw, mu, mw) in _cave_chambers(cave):
        out = np.where(_cave_in(ring, u, w), np.maximum(out, level + du * (u - mu) + dw * (w - mw)), out)
    return out


def _cave_hold(cave, px, pz):
    """The least height the wall's own surface keeps over the hall (0 away
    from it): the roof's crown, the rock over it and a little to spare, from
    just behind the foot line to past the hall's end and a few metres wide of
    its walls. So the cliff over the mouth is a face, not rock thinning to
    nothing, and nothing a Mech could stand on lies within reach of its
    feet in the cave."""
    m, a, s = _cave_frame(cave)
    u = (px - m[0]) * a[0] + (pz - m[1]) * a[1]
    across = (px - m[0]) * s[0] + (pz - m[1]) * s[1]
    w = np.abs(across)
    half = _cave_half(cave, u)
    full = cave['crown'] + cave['rock'] + cave['spare']
    b = cave.get('buttress')
    front = b['face_start'] if b else 0.5
    # the hall's held height from just behind the foot line, as before the buttress (the alcove takes
    # the lintel's corner out; starting it later left 11 m of rock over the mouth's chambers)
    held = full * F.smoothstep(0.5, 2.5, u) * (1.0 - F.smoothstep(half + 3.0, half + 9.0, w))
    if b:
        seed = int(cave.get('seed', 0)) + 7717

        def stepped(coord, size, j, salt):
            """A number in [0, 1) for each `size` metres of `coord` (and
            each `j`), eased into the next over the step's last `ramp`
            metres, so a step is a steep face, never a sheer one."""
            i = np.floor(coord / size)
            t = F.smoothstep(size - b['ramp'], size, coord - i * size)
            here = F._hash(i.astype(np.int64), np.asarray(j), seed + salt).astype(np.float64) / 4294967296.0
            after = F._hash((i + 1).astype(np.int64), np.asarray(j), seed + salt).astype(np.float64) / 4294967296.0
            return here + (after - here) * t

        side_of = (across >= 0.0).astype(np.int64)
        reach = half + b['reach'][0] + (b['reach'][1] - b['reach'][0]) * stepped(u, b['block'], side_of, 1)
        top = b['top'][0] + (b['top'][1] - b['top'][0]) * stepped(u, b['block'], side_of, 2)
        # its face goes on up from the held slab's top edge (`full` at 2.5 m
        # in), each strip setting back its own way: a face started at the
        # foot line rose past the chambers' roofs in one coarse triangle
        start = 2.5 + b['face_wander'] * stepped(across, b['column'], 0, 3)
        face = full + (u - start) * np.tan(np.radians(b['face']))
        # the buttress keeps the hall's held height to 2 m short of its side,
        # so the held slab's own straight sides never show past it
        sides = full + (reach - 2.0 - w) * np.tan(np.radians(b['side']))
        held = np.maximum(held, np.clip(np.minimum(np.minimum(face, sides), top), 0.0, None))
    return held * (1.0 - F.smoothstep(cave['end'] + 4.0, cave['end'] + 12.0, u))


def _cave_prism(low, high, side, top):
    """A solid between two rings of as many points (x y z), the lower under
    the floor: its sides, a fan over the top and one under the bottom, each
    triangle wound to look out. Returns (points, triangles, part a
    triangle); the bottom is the cut floor's part, which is dropped."""
    n = len(low)
    pts = np.concatenate([low, high, [low.mean(axis=0)], [high.mean(axis=0)]])
    middle = pts.mean(axis=0)
    tris, tags = [], []

    def face(a, b, c, part):
        nrm = np.cross(pts[b] - pts[a], pts[c] - pts[a])
        tris.append((a, b, c) if nrm @ ((pts[a] + pts[b] + pts[c]) / 3.0 - middle) >= 0 else (a, c, b))
        tags.append(part)

    for k in range(n):
        k1 = (k + 1) % n
        face(k, k1, n + k1, side)
        face(k, n + k1, n + k, side)
        face(2 * n, k, k1, Bore.CUT_FLOOR)
        face(2 * n + 1, n + k, n + k1, top)
    return pts, np.array(tris), np.array(tags)


def _cave_cutters(cave, depth=3.0):
    """The solids taken out of the wall, one a chamber, each (points x y z,
    triangles, part a triangle). A chamber stands on the floor (it reaches
    `depth` under it), its walls lean in all the way up and its roof lies
    on its bed, so in the rock every face of it looks down and holds
    nothing: where a low chamber opens off a high one the step is a
    hanging lip, never a ledge. The first chambers reach out before the
    foot line: the mouth is where they leave the cliff's own face, and no
    cutting stands before it."""
    m, a, s = _cave_frame(cave)
    solids = []
    for k, (ring, leans, (level, du, dw, mu, mw)) in enumerate(_cave_chambers(cave)):
        # each corner moves half straight away from the middle, half along
        # the bisector of its two sides' outward normals: the outline shrinks
        # as a whole (a bisector alone flips a short side under a big lean)
        # and every side tilts by at least half its lean (a corner moved
        # straight away from the middle alone could slide along a short side
        # and leave it upright, which the client draws collapsed)
        edge = np.roll(ring, -1, axis=0) - ring
        normal = np.stack([edge[:, 1], -edge[:, 0]], axis=1)
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
        if float(((ring - np.array([mu, mw])) * normal).sum()) < 0.0:
            normal = -normal
        both = normal + np.roll(normal, 1, axis=0)
        both /= np.maximum(np.linalg.norm(both, axis=1, keepdims=True), 1e-12)
        radial = ring - np.array([mu, mw])
        radial /= np.linalg.norm(radial, axis=1, keepdims=True)
        away = radial + both
        away /= np.maximum(np.linalg.norm(away, axis=1, keepdims=True), 1e-12)
        low2 = ring + away * leans[:, None] * depth
        high2 = ring - away * leans[:, None] * level
        # the outline wavers: the foot's ring and the roof's walked again at
        # `outline_points` corners and moved alike along their normals by two
        # waves of the chamber's own phase, so no wall runs straight (a box's
        # straight walls read as built) and each still leans in as it did
        r = lambda j, k=k: _cave_rand(cave, k, j)
        amount = cave['waver'][0 if cave['chambers'][k][0] == 'mouth' else 1]
        if amount > 0.0:
            low2, high2 = _cave_waver(low2, high2, cave['outline_points'], amount, r)
        high_y = level + du * (high2[:, 0] - mu) + dw * (high2[:, 1] - mw)
        # the roof's edge lifted corner by corner (never lowered: the brow and
        # the roof's least height stand), and never over the crown
        lift = cave['roof_rough'] * np.array([_cave_rand(cave, 900 + k, c) for c in range(len(high2))])
        high_y = np.minimum(high_y + lift, cave['crown'] - 0.05)
        arch = cave.get('arch')
        if arch and cave['chambers'][k][0] == 'mouth':
            off = np.clip(np.abs(high2[:, 1] - arch['peak']) / arch['span'], 0.0, 1.0)
            jag = arch['jag'] * (2.0 * np.array([_cave_rand(cave, 950 + k, c) for c in range(len(high2))]) - 1.0)
            high_y = arch['low'] + (arch['high'] - arch['low']) * np.sqrt(1.0 - off * off) + jag
            high_y = np.clip(high_y, cave['brow'], cave['crown'] - 0.05)
        if float(high_y.max()) > cave['crown']:
            raise ValueError('a chamber of the cave is higher than the crown the wall is held over')
        at = lambda q, y: np.stack([m[0] + a[0] * q[:, 0] + s[0] * q[:, 1], y, m[1] + a[1] * q[:, 0] + s[1] * q[:, 1]], axis=1)
        solids.append(_cave_prism(at(low2, np.full(len(low2), -depth)), at(high2, high_y), Bore.BORE, Bore.BORE))
    return solids


def _cave_rubble(cave, depth=1.0):
    """The fallen blocks, solids put back into the cut wall, each (points,
    triangles, part): a four-sided block narrowing upward under a tilted
    top, standing through the floor. Every face of one looks up: it is
    ground, the cutting's sides' part."""
    m, a, s = _cave_frame(cave)
    solids = []
    for k, (start, cu, cw, spread, count, size, height, keeps) in enumerate(cave['rubble']):
        cu = cu + (cave['spawn_in'] if start == 'spawn' else 0.0)
        for b in range(int(count)):
            r = lambda j: _cave_rand(cave, 500 + 40 * k + b, j)
            mid = np.array([cu + (r(1) - 0.5) * 2.0 * spread, cw + (r(2) - 0.5) * 2.0 * spread])
            half = np.array([0.5 * size * (0.45 + 0.55 * r(3)), 0.5 * size * (0.45 + 0.55 * r(4))])
            t = r(5) * np.pi
            turn_by = np.array([[np.cos(t), -np.sin(t)], [np.sin(t), np.cos(t)]])
            box = np.array([[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]) * half
            box += np.array([[(r(10 + 2 * c) - 0.5) * 0.3 * half[0], (r(11 + 2 * c) - 0.5) * 0.3 * half[1]] for c in range(4)])
            low2 = box @ turn_by.T + mid
            narrow = keeps + 0.2 * r(6)
            high2 = (box * narrow) @ turn_by.T + mid + np.array([(r(7) - 0.5), (r(8) - 0.5)]) * 0.3 * half
            reach = float(np.linalg.norm(low2 - np.array([cave['spawn_in'], 0.0]), axis=1).min())
            in_lane = bool((np.abs(low2[:, 1]).min() < cave['lane']) and low2[:, 0].min() < cave['spawn_in'] + cave['clear'])
            if reach < cave["clear"] or in_lane or low2[:, 0].min() < 2.0:
                continue
            tall = height * (0.35 + 0.65 * r(9))
            high_y = tall * (1.0 - 0.45 * np.array([r(20), r(21), r(22), r(23)]))
            at = lambda q, y: np.stack([m[0] + a[0] * q[:, 0] + s[0] * q[:, 1], y, m[1] + a[1] * q[:, 0] + s[1] * q[:, 1]], axis=1)
            solids.append(_cave_prism(at(low2, np.full(4, -depth)), at(high2, high_y), Bore.CUT_SIDE, Bore.CUT_SIDE))
    return solids


def _cave_shaded(v, f, p):
    """The cut's mesh as it is shaded: the wall's own surface keeps one
    vertex a corner (its normals are the surface's, set later); every
    triangle of the cave has its own three corners and its own normal, so
    the rock breaks on every edge as a block does. Returns (vertices,
    normals, triangles, part a vertex)."""
    top = p == Bore.TOP
    used = np.unique(f[top])
    remap = np.full(len(v), -1, dtype=np.int64)
    remap[used] = np.arange(len(used))
    # a triangle the cut leaves exactly upright (a sliver where two chambers'
    # cuts meet, or a needle on the lintel) the client takes for a wall and
    # may fold up: its highest corner moves 1 cm square to it in plan (the
    # export puts every corner on whole centimetres: less would be rounded
    # away), in every triangle that uses it, so no seam opens. A corner on
    # the patch's open edges (its seam with the rest of the wall, its border
    # on the floor) never moves.
    v = v.copy()
    edges = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), axis=1)
    once, counts = np.unique(edges, axis=0, return_counts=True)
    fixed = set(int(i) for i in once[counts == 1].reshape(-1))
    d1, d2 = v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]]
    plan = np.abs(d1[:, 0] * d2[:, 2] - d1[:, 2] * d2[:, 0])
    for t in np.nonzero(plan < 1e-5)[0]:
        for k in np.argsort(-v[f[t], 1]):
            i = int(f[t, k])
            if i in fixed:
                continue
            line = v[f[t, (k + 2) % 3]][[0, 2]] - v[f[t, (k + 1) % 3]][[0, 2]]
            step = np.array([-line[1], line[0]]) if float(np.linalg.norm(line)) >= 1e-3 else np.array([1.0, 1.0])
            v[i, [0, 2]] += 0.01 * step / np.linalg.norm(step)
            break
    rest = v[f[~top]].copy()
    nrm = np.cross(rest[:, 1] - rest[:, 0], rest[:, 2] - rest[:, 0])
    nrm /= np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-12)
    v2 = np.concatenate([v[used], rest.reshape(-1, 3)])
    n2 = np.concatenate([np.tile([0.0, 1.0, 0.0], (len(used), 1)), np.repeat(nrm, 3, axis=0)])
    f2 = np.concatenate([remap[f[top]], len(used) + np.arange(3 * len(rest)).reshape(-1, 3)])
    part = np.concatenate([np.full(len(used), Bore.TOP), np.repeat(p[~top], 3)])
    return v2, n2, f2, part


def _cave_cut(pts, heights, simplices, cave):
    """The wall's mesh with the cave taken out of it by Blender's exact
    boolean (`bore.py`'s way: `bore_blender.py`). Only the part of the wall
    round the hall goes to the cut, closed underneath into a solid; what
    comes back is welded onto the rest on the whole centimetre. Returns
    (points, heights, triangles, the cave's own corners, their normals, a
    report). The surface is no longer one height over each point there."""
    pts = np.round(pts * 100.0) / 100.0
    heights = np.round(heights * 100.0) / 100.0
    m, a, s = _cave_frame(cave)
    mid = pts[simplices].mean(axis=1)
    u = (mid - m) @ a
    w = (mid - m) @ s
    near = (np.abs(w) < cave['patch']) & (u > -cave['patch']) & (u < cave['end'] + cave['patch'])
    patch = simplices[near]
    used, inverse = np.unique(patch, return_inverse=True)
    if float(heights[used].min()) < 0.0:
        raise ValueError('the part of the wall round the cave reaches under the floor')
    mountain = Bore.solid(pts[used], heights[used], inverse.reshape(-1, 3))
    tools = _cave_cutters(cave)
    blocks = _cave_rubble(cave)
    work = Path(cave['work'])
    work.mkdir(parents=True, exist_ok=True)
    arrays = {'mountain_v': mountain[0], 'mountain_f': mountain[1], 'mountain_p': mountain[2], 'cutters': len(tools),
              'adds': len(blocks)}
    for k, (v, f, p) in enumerate(tools):
        arrays[f'cut{k}_v'], arrays[f'cut{k}_f'], arrays[f'cut{k}_p'] = v, f, p
    for k, (v, f, p) in enumerate(blocks):
        arrays[f'add{k}_v'], arrays[f'add{k}_f'], arrays[f'add{k}_p'] = v, f, p
    np.savez(work / 'in.npz', **arrays)
    script = Path(__file__).resolve().parent / 'bore_blender.py'
    log = work / 'blender.log'
    with log.open('w', encoding='utf-8') as out:
        subprocess.run([Bore.BLENDER, '-b', '--factory-startup', '-t', '2', '--python', str(script), '--',
                        str(work / 'in.npz'), str(work / 'out.npz')], stdout=out, stderr=subprocess.STDOUT,
                       timeout=3600, check=False)
    text = log.read_text(encoding='utf-8', errors='replace')
    if 'Traceback' in text or not (work / 'out.npz').exists() or 'bore_blender: done' not in text:
        sys.stdout.write(text[-3000:])
        raise RuntimeError(f'the cave\'s cut failed in Blender; its log is {log}')
    z = np.load(work / 'out.npz')
    report = json.loads(str(z['report']))
    if report['open_edges_off_the_floor'] or report['edges_of_three_faces']:
        raise RuntimeError(f'the cave\'s cut is not closed over the floor: {report}')
    v, f, p, tidied = Bore.tidy(z['v'].astype(np.float64), z['f'].astype(np.int64), z['p'].astype(np.int64))
    report.update(tidied)
    v2, n2, f2, part = _cave_shaded(v, f, p)
    # the surface's corners the cut left where they were keep their numbers
    key = lambda xyz: tuple(np.round(np.asarray(xyz) * 100.0).astype(np.int64))
    known = {key((pts[i, 0], heights[i], pts[i, 1])): int(i) for i in used}
    number = np.full(len(v2), -1, dtype=np.int64)
    fresh = []
    for k in range(len(v2)):
        hit = known.get(key(v2[k])) if part[k] == Bore.TOP else None
        if hit is None:
            number[k] = len(pts) + len(fresh)
            fresh.append(k)
        else:
            number[k] = hit
    fresh = np.array(fresh, dtype=np.int64)
    own = fresh[part[fresh] != Bore.TOP]
    pts = np.concatenate([pts, v2[fresh][:, [0, 2]]])
    heights = np.concatenate([heights, v2[fresh][:, 1]])
    simplices = np.concatenate([simplices[~near], number[f2]])
    report.update({'chambers': len(tools), 'fallen_blocks': len(blocks), 'patch_triangles': int(near.sum()), 'surface_corners_kept': int((number < len(pts) - len(fresh)).sum()),
                   'corners_new': int(len(fresh)), 'corners_of_the_cave': int(len(own))})
    return pts, heights, simplices, number[own], n2[own], report


def synthesise(tris, floor, h0, m0, grid, seed_text, params=None, mesh=None, play=None, extra=None):
    """`tris`: the original's triangles (model metres); `floor`: the floor's
    height in that frame; `h0`, `m0`: its heights over the floor and its
    footprint on the grid; `play`: the scenes' markers and spawns (n, 2:
    model x z). Returns (heights over the floor, footprint, report); the
    report's `_mesh` is what `triangulate` needs."""
    p = dict(DEFAULTS)
    p.update(params or {})
    ms = dict(MESH)
    ms.update(mesh or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'canyon')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())
    tan = lambda degrees: np.tan(np.radians(degrees))
    play = np.zeros((0, 2)) if play is None else np.unique(np.round(np.asarray(play, dtype=np.float64), 2), axis=0)

    # 1. the foot line, the side the face looks to, the band behind it
    extra = extra or {}
    foot, front, band = _chain(tris, floor, top0, join=extra.get('join_foot'))
    cave = None
    if extra.get('cave'):
        # the mouth is the foot segment at the last joining point that the
        # spawn stands behind; the hall runs from its middle through the spawn
        cave = dict(CAVE)
        cave.update({k: v for k, v in extra['cave'].items() if k != 'spawn'})
        spawn = np.array(extra['cave']['spawn'], dtype=np.float64)
        joint = int(np.argmin(np.linalg.norm(foot - np.array(extra['join_foot'][-1]), axis=1)))
        at_join = None
        for k in (joint - 1, joint):
            along = foot[k + 1] - foot[k]
            t = float((spawn - foot[k]) @ along / (along @ along))
            if 0.0 < t < 1.0 and float((spawn - foot[k]) @ -front[k]) > 0.0:
                at_join = k
        if at_join is None:
            raise ValueError('the cave\'s spawn does not stand behind a foot segment at the joining point')
        mouth = (foot[at_join] + foot[at_join + 1]) / 2.0
        axis = (spawn - mouth) / np.linalg.norm(spawn - mouth)
        if float(axis @ -front[at_join]) < 0.5:
            raise ValueError('the cave\'s spawn does not stand behind its mouth')
        cave.update({'mouth': [float(mouth[0]), float(mouth[1])], 'axis': [float(axis[0]), float(axis[1])],
                     'spawn_in': float(np.linalg.norm(spawn - mouth)), 'seed': int(seed),
                     'end': float(np.linalg.norm(spawn - mouth) + cave['beyond_spawn']),
                     'mouth_m': float(np.linalg.norm(foot[at_join + 1] - foot[at_join]))})
    if len(play):
        s_play, _ = _nearest(play[:, 0], play[:, 1], foot, front)
        if (s_play < 0).mean() < 0.5:
            raise ValueError('the play stands behind the face: the faces\' winding does not say which side is the front')
    u, seg = _nearest(x, z, foot, front)
    behind = u >= 0.0
    # the two ends, cut a little inside the foot line's tips
    tips = _tips(tris, floor, top0, foot, front, p['toe_inset'], band)
    for tip in tips:
        s_tip, _ = _nearest(tip['start'][:1], tip['start'][1:], foot, front)
        if float(_band_distance(tip['start'][None], tris)[0]) > 0.0 or float(s_tip[0]) < 0.5 * p['toe_inset']:
            raise ValueError('an end\'s cut does not start inside the original\'s band')
    back_run = (top0 + p['depth']) / tan(p['back_slope'])
    w_total = p['back'] + back_run
    reach = float(band.max()) + w_total + 60.0

    def cut_distance(px, pz):
        """Metres inside the nearer end's cut (+ inside), for points near an end."""
        d = np.full(np.shape(px), np.inf)
        for tip in tips:
            inside = -((px - tip['start'][0]) * tip['out'][0] + (pz - tip['start'][1]) * tip['out'][1])
            near = np.hypot(px - tip['start'][0], pz - tip['start'][1]) < 1.5 * reach
            d = np.where(near, np.minimum(d, inside), d)
        return d

    d_cut = cut_distance(x, z)
    within = d_cut > 0.0

    # 2. the tableland's plan: the band and what lies behind it out to the
    # back cliff's foot
    dist_band = F.distance_outside(m0, cell)
    lines = contourpy.contour_generator(x=grid.x0 + np.arange(grid.nx) * cell, y=grid.z0 + np.arange(grid.nz) * cell,
                                        z=dist_band, name='serial').lines(w_total)
    if not lines:
        raise ValueError('the grid does not hold the tableland: no line lies `back` metres behind the band')
    loop = max(lines, key=len)
    su, _ = _nearest(loop[:, 0], loop[:, 1], foot, front)
    ok = (su > 0.0) & (cut_distance(loop[:, 0], loop[:, 1]) > 0.0)
    idx = np.nonzero(ok)[0]
    if len(idx) < 8:
        raise ValueError('no back line found behind the face')
    # the longest run of the loop behind the face and between the ends
    closed = np.linalg.norm(loop[0] - loop[-1]) < 1e-6
    runs, start = [], idx[0]
    for a, b in zip(idx[:-1], idx[1:]):
        if b != a + 1:
            runs.append((start, a))
            start = b
    runs.append((start, idx[-1]))
    arcs = [loop[a:b + 1] for a, b in runs]
    if closed and len(runs) > 1 and runs[0][0] == 0 and runs[-1][1] >= len(loop) - 2:
        arcs = [np.concatenate([arcs[-1], arcs[0][1:]])] + arcs[1:-1]
    arc = max(arcs, key=len)
    # from the last tip's cut round to the first's
    if np.linalg.norm(arc[0] - tips[1]['start']) > np.linalg.norm(arc[-1] - tips[1]['start']):
        arc = arc[::-1]
    arc = _by_arc(arc, ms['spacing_back'])
    corners = [tip['start'] + tip['back'] * float((q - tip['start']) @ tip['back']) for tip, q in ((tips[1], arc[0]), (tips[0], arc[-1]))]
    arc = arc[1:-1]

    # the toe: the foot line drawn `toe_inset` back, corner for corner
    corner_n = _corner_normals(front)
    mitre = 1.0 / np.maximum(np.einsum('ij,ij->i', corner_n, np.concatenate([front[:1], front])), 0.5)
    toe = foot - corner_n * (p['toe_inset'] * mitre)[:, None]
    toe[0], toe[-1] = tips[0]['start'], tips[1]['start']

    def play_weight(points):
        if len(play) == 0:
            return np.ones(len(points))
        d = np.full(len(points), np.inf)
        for q in play:
            d = np.minimum(d, np.hypot(points[:, 0] - q[0], points[:, 1] - q[1]))
        return 1.0 - (1.0 - ms['far_weight']) * F.smoothstep(ms['near'], ms['far'], d)

    def toe_spacing(points):
        w = (play_weight(points) - ms['far_weight']) / max(1.0 - ms['far_weight'], 1e-9)
        return ms['spacing_far'] + (ms['spacing'] - ms['spacing_far']) * w

    toe_line = _resample(toe, toe_spacing)

    # an end's cut from the toe out to the back corner: close where it
    # stands in the band and where it dives, wide where it is deep
    def cut_line(tip, corner):
        length = float((corner - tip['start']) @ tip['back'])
        fine = np.arange(0.0, length, 0.25)
        t = _band_distance(tip['start'] + tip['back'] * fine[:, None], tris)
        inside = fine[t <= 1e-6]
        leave = float(inside.max()) if len(inside) else 0.0
        deep = leave + p['depth'] / p['dive'] + 12.0
        s = list(np.arange(ms['spacing_end'], leave - 0.5, ms['spacing_end'])) + [leave]
        s += list(np.arange(leave + ms['spacing_dive'], min(deep, length - 2.0), ms['spacing_dive']))
        s += list(np.arange(min(deep, length) + ms['spacing_back'], length - 0.5 * ms['spacing_back'], ms['spacing_back']))
        s = np.array(sorted(set(round(float(v), 3) for v in s if 0.5 < v < length - 0.5)))
        return tip['start'] + tip['back'] * s[:, None], leave

    cut_b, leave_b = cut_line(tips[1], corners[0])
    cut_a, leave_a = cut_line(tips[0], corners[1])
    border = np.concatenate([toe_line, cut_b, corners[0][None], arc, corners[1][None], cut_a[::-1]])
    n_toe = len(toe_line)
    border_h = -np.minimum(p['depth'], p['dive'] * _band_distance(border, tris))
    border_h[:n_toe] = 0.0
    if float(np.linalg.norm(np.roll(border, -1, axis=0) - border, axis=1).min()) < 0.02:
        raise ValueError('two border points fall together')

    # the footprint on the grid (a pixel is a node: its middle stands half a pixel in)
    im = Image.new('L', (grid.nx, grid.nz), 0)
    ImageDraw.Draw(im).polygon([((q[0] - grid.x0) / cell + 0.5, (q[1] - grid.z0) / cell + 0.5) for q in border], fill=1)
    m1 = np.asarray(im, dtype=bool)
    reg = behind & within
    # the back cliff's crest: over each point of the buried border, where
    # the cliff that rises from it reaches the top
    behind_border = np.concatenate([cut_b, corners[0][None], arc, corners[1][None], cut_a[::-1]])
    inward = np.concatenate([np.tile(-tips[1]['out'], (len(cut_b), 1)), (-tips[1]['out'] - tips[1]['back'])[None],
                             -_outward(arc, m1, grid), (-tips[0]['out'] - tips[0]['back'])[None],
                             np.tile(-tips[0]['out'], (len(cut_a), 1))])
    crest = behind_border + inward * back_run
    crest_inner = behind_border + inward * (back_run + 4.0)
    # and a row of corners a little in from each end's cut, on that end's plane
    end_row = np.concatenate([cut_b - tips[1]['out'] * 4.0, cut_a - tips[0]['out'] * 4.0])

    # 3. how much room the lean leaves: the band at each place, smoothed
    b_field = F.blur(band[seg], p['band_sigma'] / cell)
    rim_base = F.blur(np.maximum(b_field + p['rim_retreat'], p['run_floor']), 0.5 * p['band_sigma'] / cell)
    del b_field
    beds = p['beds']
    rest = 1.0 - sum(b[0] for b in beds)
    sheer = top0 * (sum(b[0] / tan(b[1]) for b in beds) + rest / tan(p['low_slope']))
    ledge_full = sum(b[2] for b in beds) * p['ledge_width'] * 0.55
    ledge_scale = np.clip(p['ledge_part'] * np.maximum(rim_base - sheer, 0.0) / ledge_full, p['ledge_least'], p['ledge_most'])

    # the rays: from each toe point back across the face, past the rim
    stations = toe_line[1:-1]
    s_arc = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(toe_line, axis=0), axis=1))])[1:-1]
    total_arc = float(np.linalg.norm(np.diff(toe_line, axis=0), axis=1).sum())
    _, s_seg = _nearest(stations[:, 0] + 0.0, stations[:, 1] + 0.0, foot, front)
    raw_dir = -front[s_seg]
    blend = np.exp(-0.5 * ((s_arc[:, None] - s_arc[None, :]) / ms['ray_sigma']) ** 2)
    dirs = blend @ raw_dir
    dirs /= np.linalg.norm(dirs, axis=1, keepdims=True)
    for tip, from_tip in ((tips[0], s_arc), (tips[1], total_arc - s_arc)):
        w = (1.0 - F.smoothstep(0.0, ms['ray_ease'], from_tip))[:, None]
        dirs = dirs * (1.0 - w) + tip['back'] * w
        dirs /= np.linalg.norm(dirs, axis=1, keepdims=True)
    del blend
    if ms.get('ray_uncross'):
        past_base = (p['apron'] + 1.6 * p['low_wander'] + p['cove_depth'] + 1.6 * p['rim_wander'] + p['joint_step']
                     + 1.5 * p['rim_round_width'] + 10.0)
        # behind a corner the wall turns round, two neighbours may cross within
        # their lengths: their bearings are eased toward each other, and so on
        # along the wall, until none does
        reach_r = grid.sample(rim_base, stations[:, 0] + 20.0 * dirs[:, 0], stations[:, 1] + 20.0 * dirs[:, 1]) + past_base
        for _ in range(20000):
            gap = stations[1:] - stations[:-1]
            det = dirs[:-1, 0] * (-dirs[1:, 1]) - dirs[:-1, 1] * (-dirs[1:, 0])
            safe = np.where(np.abs(det) > 1e-9, det, 1.0)
            ta = (gap[:, 0] * (-dirs[1:, 1]) - gap[:, 1] * (-dirs[1:, 0])) / safe
            tb = (dirs[:-1, 0] * gap[:, 1] - dirs[:-1, 1] * gap[:, 0]) / safe
            clear = reach_r
            if ms['ray_uncross'] == 'lean':
                # a ray eased off square to the wall is longer to the rim by its lean
                clear = reach_r / np.maximum(np.einsum('ij,ij->i', dirs, raw_dir), 0.35)
            cross = (np.abs(det) > 1e-9) & (ta > 0.0) & (tb > 0.0) & (ta < 1.15 * clear[:-1]) & (tb < 1.15 * clear[1:])
            if not cross.any():
                break
            mean = dirs[:-1] + dirs[1:]
            mean /= np.linalg.norm(mean, axis=1, keepdims=True)
            turn = np.zeros_like(dirs)
            count = np.zeros(len(dirs))
            for side in (slice(None, -1), slice(1, None)):
                turn[side][cross] += mean[cross] - dirs[side][cross]
                count[side][cross] += 1.0
            moved = count > 0
            dirs[moved] += 0.5 * turn[moved] / count[moved][:, None]
            dirs /= np.linalg.norm(dirs, axis=1, keepdims=True)
        else:
            raise ValueError('the rays still cross behind a corner: the wall turns too sharply for its depth')
    longest = (float(rim_base.max()) + p['apron'] + 1.6 * p['low_wander'] + p['cove_depth'] + 1.6 * p['rim_wander'] + p['joint_step']
               + 1.5 * p['rim_round_width'] + 10.0)
    ray_t = np.arange(0.0, longest + ms['ray_step'], ms['ray_step'])
    rx = stations[:, 0][:, None] + dirs[:, 0][:, None] * ray_t[None, :]
    rz = stations[:, 1][:, None] + dirs[:, 1][:, None] * ray_t[None, :]
    at = lambda field: grid.sample(field, rx, rz)
    ray = {}
    ray_u, _ = _nearest(rx, rz, foot, front)

    # 4. the rim
    xw, zw = F.warp(x, z, seed + 2, 110.0, 25.0)
    cove = F.smoothstep(0.85 - p['cove_share'], 1.15 - p['cove_share'], 0.5 + 0.9 * F.fbm(xw, zw, seed + 1, p['cove_wavelength'], 3))
    wander = F.fbm(x, z, seed + 3, p['rim_wavelength'], 3)
    xj, zj = F.warp(x, z, seed + 4, 80.0, 3.0)
    joint = _blocks(xj, zj, seed + 9, p['joint_size'], p['joint_turn'])
    # the lower cliff's own line, and the rim's behind it
    patch = F.smoothstep(0.85 - p['apron_share'], 1.15 - p['apron_share'], 0.5 + 0.9 * F.fbm(x, z, seed + 13, p['apron_wavelength'], 3))
    low_line = (rim_base + p['low_wander'] * 1.6 * F.fbm(x, z, seed + 14, p['rim_wavelength'], 3) + p['low_joint_step'] * joint
                + p['apron'] * patch)
    raw = (low_line - p['low_joint_step'] * joint + p['cove_depth'] * cove + p['rim_wander'] * 1.6 * wander
           + p['joint_step'] * joint) - u
    ray_low_e = at(low_line) - ray_u
    low_e = low_line - u
    del xw, zw, xj, zj, cove, wander, joint, patch, low_line
    inside = (raw <= 0.0) & reg
    thin = max(1, int(round(p['blade_least'] / 2.0 / cell)))
    inside = ndimage.binary_opening(inside, iterations=thin)
    inside = ndimage.binary_fill_holes(inside) & reg
    il, n_in = ndimage.label(inside)
    pinnacles = 0
    crumbs = np.zeros_like(m0)
    if n_in > 1:
        sizes = np.asarray(ndimage.sum(inside, il, range(1, n_in + 1)))
        main = 1 + int(np.argmax(sizes))
        for k in range(1, n_in + 1):
            if k == main:
                continue
            if sizes[k - 1] * cell * cell < p['pinnacle_least']:
                inside[il == k] = False
                crumbs |= il == k
            else:
                pinnacles += 1
    if ms.get('ray_end') == 'first':
        # how far inside the main plateau (a pinnacle is not it) each place is
        ray['main'] = at(F.distance_inside(il == main if n_in > 1 else inside, cell))
    del il
    true = F.distance_outside(inside, cell) - F.distance_inside(inside, cell)
    ee = np.where(inside == (raw <= 0.0), np.where(inside, np.maximum(raw, true), np.minimum(raw, 3.0 * true)), true)
    size = 2 * thin + 1
    ee = np.where(inside, ee, np.maximum(ee, ndimage.grey_closing(ee, size=(2 * size + 1, 2 * size + 1), mode='nearest')))
    if crumbs.any():
        around = ndimage.maximum_filter(np.where(crumbs, -1e9, ee), size=2 * int(round(10.0 / cell)) + 1, mode='nearest')
        ee = np.where(crumbs, np.maximum(ee, around), ee)
    del raw, true, crumbs
    ray['ee'] = at(ee)

    # 5. the top weathered at its rim, and the cliffs under it. Each field
    # is read along the rays as it is made, so a ray's profile is the same
    # formula as the grid's, at a quarter of a metre
    def rounded(e, width):
        return p['rim_round'] * np.clip(1.0 + e / np.maximum(width, 1.0), 0.0, 1.0) ** 2

    def outward(e, roughness):
        return np.maximum(e + roughness * F.smoothstep(0.0, 3.0, e), 0.0)

    round_w = p['rim_round_width'] * (1.0 + 0.5 * F.fbm(x, z, seed + 50, 45.0, 2))
    rounding = rounded(ee, round_w)
    ray['rounding'] = rounded(ray['ee'], at(round_w))
    del round_w
    xb, zb = F.warp(x, z, seed + 60, 80.0, 8.0)
    joints = (_blocks(xb, zb, seed + 61, p['joint_size'] * p['band_joint_scale'], p['joint_turn'] + 9.0),
              _blocks(xb, zb, seed + 62, p['joint_size'] * p['band_joint_scale'] * 1.3, p['joint_turn'] - 13.0))
    del xb, zb
    rough = p['rough_amp'] * F.fbm(x, z, seed + 8, p['rough_wavelength'], 3)
    eo = outward(ee, rough)
    ray_eo = outward(ray['ee'], at(rough))
    low_e = outward(low_e, rough)
    ray_low_e = outward(ray_low_e, at(rough))
    del rough
    parts, ray_parts = [], []
    for k, (share, steep, wide) in enumerate(beds):
        run = share * top0 * (1.0 + p['band_wander'] * 1.6 * F.fbm(x, z, seed + 30 + k, p['band_wavelength'], 3)) / tan(steep)
        ledge = p['ledge_width'] * ledge_scale * F.smoothstep(
            -0.15, 0.35, F.fbm(x, z, seed + 40 + k, p['ledge_wavelength'], 3) + (p['ledge_share'] - 0.5))
        ledge = np.maximum(wide * ledge + p['band_joint_step'] * ledge_scale * joints[k % 2] * (1.0 if k % 4 < 2 else -1.0), 0.0)
        parts += [(run, tan(steep)), (ledge, tan(p['ledge_slope']))]
        ray_parts += [(at(run), tan(steep)), (at(ledge), tan(p['ledge_slope']))]
    fall = _fall(eo, parts, tan(p['low_slope']))
    ray_fall = _fall(ray_eo, ray_parts, tan(p['low_slope']))
    low_fall = _fall(low_e, parts, tan(p['low_slope']))
    ray_low_fall = _fall(ray_low_e, ray_parts, tan(p['low_slope']))
    del parts, ray_parts, eo, ray_eo, low_e, ray_low_e
    rock = np.where(ee > 0.0, top0 - rounding - fall, top0 - rounding)
    ray_rock = np.where(ray['ee'] > 0.0, top0 - ray['rounding'] - ray_fall, top0 - ray['rounding'])
    # under `low_height` the cliff is the lower line's, whatever the rim does over it
    low_height = np.clip(top0 * p['low_share'] * (1.0 + p['low_height_wander'] * 1.6 * F.fbm(x, z, seed + 15, p['low_height_wavelength'], 3))
                         + p['out_joint_step'] * joints[1], p['out_least'], 0.8 * top0)
    rock = np.maximum(rock, np.minimum(top0 - low_fall, low_height))
    ray_rock = np.maximum(ray_rock, np.minimum(top0 - ray_low_fall, at(low_height)))
    if cave is not None:
        # over the hall the wall's own surface stands clear of the roof
        rock = np.maximum(rock, _cave_hold(cave, x, z))
        ray_rock = np.maximum(ray_rock, _cave_hold(cave, rx, rz))
    del fall, ray_fall, low_fall, ray_low_fall, low_height
    # behind the band the sheet's ground never lies under `out_floor`
    beyond = ~m0 & reg
    past = np.where(beyond, dist_band, -F.distance_outside(beyond, cell))
    out_floor = np.maximum(p['out_floor'] * (1.0 + p['out_wander'] * 1.6 * F.fbm(x, z, seed + 12, p['out_wavelength'], 3))
                           + p['out_joint_step'] * joints[0], p['out_least'])
    lift = out_floor * F.smoothstep(-p['out_rise'], 0.0, past)
    rock = np.maximum(rock, lift)
    ray_rock = np.maximum(ray_rock, at(out_floor) * F.smoothstep(-p['out_rise'], 0.0, at(past)))
    del past, out_floor, lift, beyond, joints

    # 6. the talus, from the toe to the cliff
    d = np.maximum(u - p['toe_inset'], 0.0)
    angle = p['talus_slope'] + p['talus_wander'] * 1.6 * F.fbm(x, z, seed + 6, 110.0, 3)
    cones = 1.0 + p['talus_cones'] * 1.6 * F.fbm(x, z, seed + 7, p['talus_cone_wavelength'], 3)
    talus = d * tan(angle) * cones
    most_t = top0 * p['talus_most'] * (1.0 + 0.25 * 1.6 * F.fbm(x, z, seed + 11, 160.0, 2))
    talus = -4.0 * np.log(np.exp(-np.minimum(talus, 400.0) / 4.0) + np.exp(-most_t / 4.0))
    del angle, cones, most_t
    foot_rise = F.smootherstep(0.0, p['foot'], d)
    h = np.where(inside, rock, np.maximum(rock, talus))
    cliff = ~inside & (rock > talus) & reg
    loose = reg & ~inside & ~cliff
    h = np.where(reg, np.maximum(h, 0.0), 0.0) * foot_rise
    del rock, talus

    # 7. rain on the talus, its pits filled, its slopes at rest
    before_volume = float(h[loose].sum())
    hard = ~loose
    drops = int(p['drops_per_node'] * loose.sum())
    if drops > 0:
        start = np.where(loose, 0.15 + h / max(top0, 1e-6), 0.0)
        h = F.water_erosion(h, hard, cell, seed + 7, drops, start_weight=start, unit=p['rain_unit'],
                            capacity=p['rain_capacity'], erode=p['rain_erode'], deposit=p['rain_deposit'],
                            lifetime=p['rain_lifetime'], radius=p['rain_radius'])
        h = _no_pits(h, loose, cell)
        h = F.scree_erosion(h, hard, np.where(loose, p['scree_limit'], 89.9), cell, rounds=p['scree_rounds'],
                            rate=p['scree_rate'], rest=0.0)
        h = np.where(reg, np.maximum(h, 0.0), 0.0)
    rain_moved = float(abs(float(h[loose].sum()) - before_volume) * cell * cell)
    # the talus's own surface, carried on under the cliff beside it, for the rays
    if loose.any():
        _, (nj, ni) = ndimage.distance_transform_edt(~loose, return_indices=True)
        ray_talus = at(np.where(loose, h, h[nj, ni]))
        del nj, ni
    else:
        ray_talus = np.zeros(rx.shape)

    # 8. the back and the ends: plain cliffs, the crest `back_run` metres in
    # from the border everywhere. The back's rises from its foot `depth`
    # under the floor (80 degrees). An end's rises from its cut at the
    # floor's own level all along (68 degrees), in the band and past it, so
    # it meets the ground on the cut's line; only the border under it dives
    def back_cliff(t_band, in_band, cut):
        run = np.minimum(np.where(in_band, np.inf, w_total - t_band), 2.0 * back_run)
        behind_it = top0 - (back_run - run) * (top0 + p['depth']) / back_run
        return np.minimum(behind_it, top0 * np.minimum(cut, 2.0 * back_run) / back_run)

    h_back = back_cliff(dist_band, m0, d_cut)
    h = np.where(behind, np.maximum(np.minimum(h, h_back), -p['depth']), 0.0)
    on_back = reg & (h_back < h + 1e-9) & ~m0
    d_back = np.minimum(np.where(m0, np.inf, w_total - dist_band), d_cut)

    # the rays' own heights
    ray_band = _band_distance(np.stack([rx.ravel(), rz.ravel()], axis=1), tris).reshape(rx.shape)
    ray_h = np.where(ray['ee'] <= 0.0, ray_rock,
                     np.maximum(np.maximum(ray_rock, 0.0) * F.smootherstep(0.0, p['foot'], np.maximum(ray_u - p['toe_inset'], 0.0)), ray_talus))
    ray_h = np.maximum(ray_h, 0.0)
    ray_h = np.maximum(np.minimum(ray_h, back_cliff(ray_band, ray_band <= 0.0, cut_distance(rx, rz))), -p['depth'])
    ray_h[:, 0] = 0.0
    # each ray ends on the level top, a little past the rim's rounding; the
    # ends are evened along the wall so they make a quiet line
    past_rim = ray['ee'] > -(1.2 * p['rim_round_width'] + 1.0)
    last = np.where(past_rim.any(axis=1), past_rim.shape[1] - 1 - np.argmax(past_rim[:, ::-1], axis=1), 0)
    end_t = ray_t[last] + 4.0
    if ms.get('ray_end') == 'first':
        # the first time the ray stands well inside the main plateau: across a
        # narrow tableland the last time it is near a rim is the other side's
        safe = ray['main'] >= 1.2 * p['rim_round_width'] + 1.0
        end_t = ray_t[np.where(safe.any(axis=1), np.argmax(safe, axis=1), safe.shape[1] - 1)] + 4.0
    width = max(1, int(round(25.0 / max(float(np.median(np.diff(s_arc))), 0.5))))
    end_t = np.maximum(end_t, ndimage.gaussian_filter1d(ndimage.maximum_filter1d(end_t, 2 * width + 1, mode='nearest'),
                                                        width, mode='nearest'))
    end_k = np.minimum(np.ceil(end_t / ms['ray_step']).astype(int), len(ray_t) - 1)
    crossed = int(((ray_u < -0.01) & (np.arange(len(ray_t))[None, :] <= end_k[:, None])).sum())
    if crossed:
        raise ValueError(f'{crossed} points of the rays stand before the foot line: a ray crosses the wall')

    slope = F.slope_degrees(h, cell)
    face = m1 & ~inside & reg
    edge = loose & m1 & ndimage.binary_dilation(cliff)
    rim = face & (ee < 2.0) & (ee > 0.0)
    report = {
        'summit_original_m': top0,
        'summit_m': float(h[m1].max()),
        'reach_top_original_m': 0.0,
        'reach_top_m': float(h[loose & m1].max()) if (loose & m1).any() else 0.0,
        'footprint_original_m2': float(m0.sum() * cell * cell),
        'footprint_m2': float(m1.sum() * cell * cell),
        'outside_original_m': float(dist_band[m1].max()),
        'volume_original_m3': float(h0.sum() * cell * cell),
        'volume_m3': float(np.maximum(h, 0.0)[m1].sum() * cell * cell),
        'top_m2': float((inside & m1 & ~on_back).sum() * cell * cell),
        'pinnacles': int(pinnacles),
        'cliff_m2': float((cliff & m1).sum() * cell * cell),
        'cliff_slope_median_deg': float(np.median(slope[cliff & m1])),
        'talus_m2': float((loose & m1).sum() * cell * cell),
        'talus_reach_behind_foot_m': float(u[loose & m1].max()) if (loose & m1).any() else 0.0,
        'talus_top_m': [float(v) for v in np.percentile(h[edge], [10, 50, 90, 100])] if edge.any() else [0.0] * 4,
        'rim_behind_foot_m': [float(v) for v in np.percentile(u[rim], [0, 10, 50, 90, 100])],
        'rim_behind_top_line_m': [float(v) for v in np.percentile(dist_band[rim & ~m0], [0, 10, 50, 90, 100])] if (rim & ~m0).any() else [0.0] * 5,
        'rim_inside_band_share': float((rim & m0).sum() / max(rim.sum(), 1)),
        'band_m': [float(band.min()), float(band.max())],
        'sheer_run_m': float(sheer),
        'ledge_scale': [float(ledge_scale[face].min()), float(np.median(ledge_scale[face])), float(ledge_scale[face].max())],
        'back_m': float(p['back']),
        'back_run_m': float(back_run),
        'depth_m': float(p['depth']),
        'ends_leave_band_m': [float(leave_a), float(leave_b)],
        'walkable_original_share': float(((F.slope_degrees(h0, cell) <= p['walk_limit']) & m0).sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'slope_max_deg': float(slope[m1].max()),
        'rain_moved_m3': rain_moved,
        'parts': {'top': inside & m1 & ~on_back, 'cliff': cliff & m1, 'talus': loose & m1, 'back': on_back & m1},
        'params': p,
    }
    if extra.get('join_foot'):
        report['join_foot'] = [[float(c) for c in q] for q in extra['join_foot']]
    if cave is not None:
        # the hall under the wall as the field has it: the rock over its roof, the surface over its floor
        cm, ca, cs = _cave_frame(cave)
        cu = (x - cm[0]) * ca[0] + (z - cm[1]) * ca[1]
        cw = (x - cm[0]) * cs[0] + (z - cm[1]) * cs[1]
        roof = _cave_roof(cave, cu, cw)
        under = (roof > 0.0) & (cu >= cave['portal'] + 1.0) & m1
        if not under.any() or float((h - roof)[under].min()) < cave['rock'] or float(h[under].min()) < cave['band']:
            raise ValueError('the wall does not stand high enough over the cave\'s hall')
        report['cave'] = {**{k: v for k, v in cave.items()}, 'spawn': [float(c) for c in extra['cave']['spawn']],
                          'roof_over_the_spawn_m': float(_cave_roof(cave, np.array(cave['spawn_in']), np.array(0.0))),
                          'rock_over_the_roof_least_m': float((h - roof)[under].min()),
                          'surface_over_the_floor_least_m': float(h[under].min())}

    # the mesh's needs
    cells = np.stack([x.ravel(), z.ravel()], axis=1)
    weight = play_weight(cells).reshape(x.shape)
    weight = np.where(on_back | (d_back < 0.8 * back_run), np.minimum(weight, ms['back_weight']), weight)
    del cells
    # the region the check lets dive: everything behind the original's top
    # line, drawn a little wide of the outline so no border point lies on
    # its edge, and from half a metre inside the band's back
    wide = 6.0
    outer = []
    for tip, corner, leave in ((tips[1], corners[0], leave_b), (tips[0], corners[1], leave_a)):
        outer.append((tip['start'] + tip['back'] * max(leave - 0.5, 0.0) + tip['out'] * wide,
                      corner + tip['out'] * wide + tip['back'] * wide))
    far_arc = arc + wide * _outward(arc, m1, grid)
    tops = _top_line(tris, floor, top0, foot)
    tops = tops[cut_distance(tops[:, 0], tops[:, 1]) > 0.5]
    _, tseg = _nearest(tops[:, 0] + 0.0, tops[:, 1] + 0.0, foot, front)
    tops = tops + front[tseg] * 0.5
    # (an end set in from the tip leaves the band through the leaning end
    # edge, short of the top line: the region's front follows that edge from
    # a point on the cut just before it leaves the band)
    first = [outer[1][0][None]] + ([(tips[0]['start'] + tips[0]['back'] * max(leave_a - 0.5, 0.0))[None]] if tips[0]['set_in'] else [])
    last = ([(tips[1]['start'] + tips[1]['back'] * max(leave_b - 0.5, 0.0))[None]] if tips[1]['set_in'] else []) + [outer[0][0][None]]
    region = np.concatenate(first + [tops] + last + [outer[0][1][None], far_arc, outer[1][1][None]])
    report['_mesh'] = {
        'border': border, 'border_heights': border_h, 'toe_points': n_toe, 'cut_b_points': len(cut_b),
        'arc_points': len(arc), 'cut_a_points': len(cut_a),
        'ray_x': rx, 'ray_z': rz, 'ray_t': ray_t, 'ray_h': ray_h, 'ray_end': end_k,
        'ray_weight': play_weight(stations), 'weight': weight, 'beyond': [region],
        'cave': cave,
        'crest': crest, 'crest_inner': crest_inner, 'crest_height': top0, 'clear_of_back': d_back >= back_run + 10.0,
        'end_row': end_row, 'end_row_height': top0 * 4.0 / back_run,
    }
    return h, m1, report


def _zip(a, b, xyz):
    """The strip between two lines of corners (index lists, each from the
    toe up): triangles (n, 3), each step taking the shorter way across."""
    out = []
    i = j = 0
    while i < len(a) - 1 or j < len(b) - 1:
        if j == len(b) - 1:
            take_a = True
        elif i == len(a) - 1:
            take_a = False
        else:
            take_a = (np.linalg.norm(xyz[a[i + 1]] - xyz[b[j]]) <= np.linalg.norm(xyz[a[i]] - xyz[b[j + 1]]))
        if take_a:
            out.append((a[i], a[i + 1], b[j]))
            i += 1
        else:
            out.append((a[i], b[j + 1], b[j]))
            j += 1
    return out


@njit(cache=True)
def _pick(order_j, order_i, apart, node, limit, cell):
    """The worst nodes first (the order given), none nearer a node already
    there than the spacing at the place."""
    nz, nx = node.shape
    out = 0
    for k in range(order_j.shape[0]):
        j, i = order_j[k], order_i[k]
        r = int(math.ceil(apart[j, i] / cell))
        free = True
        for jj in range(max(j - r, 0), min(j + r + 1, nz)):
            for ii in range(max(i - r, 0), min(i + r + 1, nx)):
                if node[jj, ii] and (ii - i) * (ii - i) + (jj - j) * (jj - j) < r * r:
                    free = False
                    break
            if not free:
                break
        if free:
            node[j, i] = True
            out += 1
            if out >= limit:
                break
    return out


def triangulate(h, mask, grid, spec, aux, report=None):
    """(points x z, heights, triangles). The face: each ray's profile
    reduced to its corners and each ray joined to the next. The top and the
    back: the plan behind the rays' ends, its border theirs and the
    outline's, with corners added where a flat triangle stands furthest
    (square to itself) from the field."""
    ms = dict(MESH)
    ms.update(spec)
    cell = grid.cell
    border, border_h = aux['border'], aux['border_heights']
    n_border, n_toe = len(border), aux['toe_points']
    corner_b = n_toe + aux['cut_b_points']
    corner_a = corner_b + 1 + aux['arc_points']
    pts = [border]
    heights = [border_h]
    count = n_border

    # the rays' corners
    lines = []
    ray_nodes = 0
    for r in range(len(aux['ray_end'])):
        k = int(aux['ray_end'][r]) + 1
        t = np.ascontiguousarray(aux['ray_t'][:k])
        hr = np.ascontiguousarray(aux['ray_h'][r, :k])
        tolerance = ms['profile_tolerance'] / math.sqrt(max(float(aux['ray_weight'][r]), 1e-3))
        keep = np.nonzero(_reduce(t, hr, tolerance, int(ms['ray_corners'])))[0][1:]
        pts.append(np.stack([aux['ray_x'][r, keep], aux['ray_z'][r, keep]], axis=1))
        heights.append(hr[keep])
        lines.append([r + 1] + list(range(count, count + len(keep))))
        count += len(keep)
        ray_nodes += len(keep)
    pts = np.concatenate(pts)
    heights = np.concatenate(heights)
    xyz = np.stack([pts[:, 0], heights, pts[:, 1]], axis=1)
    # the two ends' cuts as lines from the toe out, as far as the first and
    # the last ray reach
    cut_a = [0] + list(range(n_border - 1, corner_a, -1)) + [corner_a]
    cut_b = [n_toe - 1] + list(range(n_toe, corner_b)) + [corner_b]

    def reach(cut, end):
        d = np.linalg.norm(pts[cut[1:]] - pts[end], axis=1)
        return 1 + int(np.argmin(d))

    ja, jb = reach(cut_a, lines[0][-1]), reach(cut_b, lines[-1][-1])
    strips = [_zip(cut_a[:ja + 1], lines[0], xyz)]
    strips += [_zip(lines[r], lines[r + 1], xyz) for r in range(len(lines) - 1)]
    strips.append(_zip(lines[-1], cut_b[:jb + 1], xyz))
    face = np.array([t for s in strips for t in s], dtype=np.int64)
    a, b, c = pts[face[:, 0]], pts[face[:, 1]], pts[face[:, 2]]
    up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
    # every strip turns one way in plan; a triangle that turns the other
    # way is a fold (two rays crossed)
    turn = 1.0 if np.sum(up) > 0 else -1.0
    folded = (up * turn < -1e-9)
    if turn < 0:
        face = face[:, [0, 2, 1]]
    flat = np.abs(up) <= 1e-9
    face = face[~flat & ~folded]

    # the top and the back: the plan behind the rays' ends
    ring = [line[-1] for line in lines] + cut_b[jb:] + list(range(corner_b + 1, corner_a)) + cut_a[:ja - 1:-1]
    ring_xy = pts[ring]
    im = Image.new('L', (grid.nx, grid.nz), 0)
    ImageDraw.Draw(im).polygon([((q[0] - grid.x0) / cell + 0.5, (q[1] - grid.z0) / cell + 0.5) for q in ring_xy], fill=1)
    behind = np.asarray(im, dtype=bool)
    jj, ii = np.nonzero(behind)
    j0, j1, i0, i1 = jj.min(), jj.max() + 1, ii.min(), ii.max() + 1
    sub = (slice(j0, j1), slice(i0, i1))
    m = behind[sub]
    hh = np.ascontiguousarray(h[sub])
    weight = aux['weight'][sub]
    x = grid.x0 + (i0 + np.arange(i1 - i0)) * cell
    z = grid.z0 + (j0 + np.arange(j1 - j0)) * cell
    gx, gz = np.meshgrid(x, z)
    # each node's clearance from the ring: its nearest ring point's own
    # spacing, so a ring edge stays an edge
    gap = np.maximum(np.linalg.norm(np.roll(ring_xy, -1, axis=0) - ring_xy, axis=1),
                     np.linalg.norm(np.roll(ring_xy, 1, axis=0) - ring_xy, axis=1))
    marked = np.zeros(m.shape, dtype=bool)
    near_gap = np.zeros(m.shape)
    bi = np.clip(np.round((ring_xy[:, 0] - x[0]) / cell).astype(int), 0, m.shape[1] - 1)
    bj = np.clip(np.round((ring_xy[:, 1] - z[0]) / cell).astype(int), 0, m.shape[0] - 1)
    marked[bj, bi] = True
    np.maximum.at(near_gap, (bj, bi), gap)
    _, (nj, ni) = ndimage.distance_transform_edt(~marked, return_indices=True)
    near_gap = near_gap[nj, ni]
    d_in = F.distance_inside(np.pad(m, 1), cell)[1:-1, 1:-1]
    # the back cliff is plain: its crest's own corners (those behind the
    # rays, clear of the ring) and none on its face
    candidates = m & (d_in > np.maximum(0.8 * near_gap, 2.0 * ms['spacing'])) & aux['clear_of_back'][sub]
    def row_of(points):
        # which of them stand behind the rays and clear of the ring, none crowding the one before
        ok = Outline(np.vstack([ring_xy, ring_xy[:1]])).contains_points(points)
        ok &= np.min(np.linalg.norm(points[:, None, :] - ring_xy[None, :, :], axis=2), axis=1) > 2.0 * ms['spacing']
        kept = []
        for k in np.nonzero(ok)[0]:
            if all(np.linalg.norm(points[k] - points[q]) > 0.4 * ms['spacing_back'] for q in kept[-3:]):
                kept.append(int(k))
        return np.array(kept, dtype=int)

    # (the crest's corners take the cliff's lean into their normals: each
    # has a partner 4 m in, which keeps that lean off the top's long triangles)
    on_crest = row_of(aux['crest'])
    inner = aux['crest_inner'][on_crest]
    inner = inner[Outline(np.vstack([ring_xy, ring_xy[:1]])).contains_points(inner)]
    if len(inner):
        inner = inner[np.min(np.linalg.norm(inner[:, None, :] - ring_xy[None, :, :], axis=2), axis=1) > 3.0]
    crest = np.concatenate([aux['crest'][on_crest], inner])
    crest_h = np.full(len(crest), aux['crest_height'])
    row = aux['end_row']
    row = row[Outline(np.vstack([ring_xy, ring_xy[:1]])).contains_points(row)]
    if len(row):
        row = row[np.min(np.linalg.norm(row[:, None, :] - ring_xy[None, :, :], axis=2), axis=1) > 3.0]
    crest = np.concatenate([crest, row])
    crest_h = np.concatenate([crest_h, np.full(len(row), aux['end_row_height'])])
    apart = np.clip(4.0 * ms['spacing'] / np.sqrt(np.maximum(weight, 1e-3)), 4.0 * cell, ms['spacing_back'])
    coarse = max(1, int(round(ms['coarse'] / cell)))
    node = np.zeros(m.shape, dtype=np.bool_)
    node[coarse // 2::coarse, coarse // 2::coarse] = True
    node &= candidates
    cj, ci = np.nonzero(m)
    cells = np.stack([gx[cj, ci], gz[cj, ci]], axis=1)
    tolerance, most = ms['tolerance'], ms['max_points']
    rounds, worst = 0, 0.0
    while True:
        rounds += 1
        nj_, ni_ = np.nonzero(node)
        local = np.concatenate([ring_xy, crest, np.stack([gx[nj_, ni_], gz[nj_, ni_]], axis=1)])
        local_h = np.concatenate([heights[ring], crest_h, hh[nj_, ni_]])
        tri = Delaunay(local)
        s = tri.find_simplex(cells)
        found = s >= 0
        tr = tri.transform[s]
        b2 = np.einsum('nij,nj->ni', tr[:, :2, :], cells - tr[:, 2, :])
        bary = np.concatenate([b2, 1.0 - b2.sum(axis=1, keepdims=True)], axis=1)
        est = (local_h[tri.simplices[s]] * bary).sum(axis=1)
        tri3 = np.stack([local[tri.simplices][:, :, 0], local_h[tri.simplices], local[tri.simplices][:, :, 1]], axis=-1)
        normal = np.cross(tri3[:, 1] - tri3[:, 0], tri3[:, 2] - tri3[:, 0])
        level = np.abs(normal[:, 1]) / np.maximum(np.linalg.norm(normal, axis=1), 1e-12)
        error = np.zeros(m.shape)
        error[cj, ci] = np.where(found, np.abs(hh[cj, ci] - est) * level[s], 0.0) * weight[cj, ci]
        error[~candidates] = 0.0
        worst = float(error.max())
        if worst <= tolerance or len(local) - len(ring) >= most:
            break
        limit = min(most - (len(local) - len(ring)), max(60, (len(local) - len(ring)) // 3))
        ej, ei = np.nonzero(error > tolerance)
        order = np.argsort(-error[ej, ei], kind='stable')
        if _pick(ej[order].astype(np.int64), ei[order].astype(np.int64), apart, node, int(limit), float(cell)) == 0:
            break
    simplices = tri.simplices
    keep = Outline(np.vstack([ring_xy, ring_xy[:1]])).contains_points(local[simplices].mean(axis=1))
    simplices = simplices[keep]
    a, b, c = local[simplices[:, 0]], local[simplices[:, 1]], local[simplices[:, 2]]
    up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
    simplices[up < 0] = simplices[up < 0][:, [0, 2, 1]]
    simplices = simplices[np.abs(up) > 1e-9]
    # the plain mesh's corners in the whole's numbering
    to_whole = np.concatenate([np.array(ring, dtype=np.int64), count + np.arange(len(local) - len(ring))])
    pts = np.concatenate([pts, local[len(ring):]])
    heights = np.concatenate([heights, local_h[len(ring):]])
    # the face's triangles face up as the plain mesh's do
    a, b, c = pts[face[:, 0]], pts[face[:, 1]], pts[face[:, 2]]
    up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
    face[up < 0] = face[up < 0][:, [0, 2, 1]]
    simplices = np.concatenate([face, to_whole[simplices]])
    before_cave = len(pts)
    cave_report = None
    if aux.get('cave') is not None:
        pts, heights, simplices, own, own_normals, cave_report = _cave_cut(pts, heights, simplices, aux['cave'])
        aux['normals'] = (own, own_normals)
    if report is not None:
        edges = np.sort(np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]]), axis=1)
        uniq, counts = np.unique(edges, axis=0, return_counts=True)
        open_edges = uniq[counts == 1]
        step = (open_edges[:, 1] - open_edges[:, 0]) % n_border
        off = (open_edges.max(axis=1) >= n_border) | ~((step == 1) | (step == n_border - 1))
        if cave_report is not None:
            # each side of a cave's crease has its own corner: weld by place,
            # then the open edges are the outline's and the cave's floor's
            # (its walls' feet, the toe's ends at the mouth)
            place = np.round(np.stack([pts[:, 0], heights, pts[:, 1]], axis=1) * 100.0).astype(np.int64)
            _, welded = np.unique(place, axis=0, return_inverse=True)
            welded = welded.reshape(-1)
            w_edges = np.sort(welded[np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]])], axis=1)
            w_uniq, w_counts = np.unique(w_edges, axis=0, return_counts=True)
            w_open = w_uniq[w_counts == 1]
            outline = set()
            for k in range(n_border):
                a, b = int(welded[k]), int(welded[(k + 1) % n_border])
                outline.add((min(a, b), max(a, b)))
            height_of = np.zeros(int(welded.max()) + 1)
            height_of[welded] = heights
            on_floor = (height_of[w_open] == 0.0).all(axis=1)
            is_outline = np.array([(int(a), int(b)) in outline for a, b in w_open], dtype=bool)
            cave_report['open_edges_on_its_floor'] = int((on_floor & ~is_outline).sum())
            off = ~is_outline & ~on_floor
            report['cave'] = cave_report
        used = np.zeros(len(pts), dtype=bool)
        used[simplices.ravel()] = True
        report.update({
            '_lines': [border],
            'border_points': int(n_border), 'points': int(len(pts)), 'triangles': int(len(simplices)),
            'face_triangles': int(len(face)), 'ray_corners': int(ray_nodes), 'rays': int(len(lines)),
            'ray_corners_most': int(max(len(line) for line in lines)),
            'folded_triangles': int(folded.sum()), 'edges_shared_by_more_than_two': int((counts > 2).sum()),
            'top_and_back_triangles': int(len(simplices) - len(face)), 'top_and_back_points': int(len(local) - len(ring)),
            'rounds': rounds, 'worst_error_m': worst, 'tolerance_m': tolerance,
            'border_edges': int(len(open_edges)),
            'border_edges_off_the_outline': int(off.sum()),
            'points_unused': int((~used).sum()),
            'outline_m': float(np.linalg.norm(np.diff(np.vstack([border, border[:1]]), axis=0), axis=1).sum()),
            'toe_points': int(n_toe),
        })
    return pts, heights, simplices
