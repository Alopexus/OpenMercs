"""A group's road a bit curvier, and charted by its own measure (a group's `road` names `curve`; off unless it
does: iva3scn1 and iva5scn1's TL1IVAME and TL1IVAMF, the owner's checklist 6, 2026-12-08: "perhaps we could make
it a bit curvier").

The field stays as `road.held` makes it from the original's band: nothing here moves a height. What changes is the
road's outline in plan where the ground round it is level, so the lines the mesh keeps and which faces are the
road's:

- the original's road faces in pieces that share an edge, their corners welded within `weld` metres first (the
  1 cm join and the 0.69 m crack between TL1IVAMF's strips): the outline of each piece, one loop;
- each corner near one of the recipe's `bends` ({'at': [x, z], 'inner': metres, 'outer': metres}) filleted: an
  arc of radius `inner` at a reflex corner (the bend's inside), `outer` at a convex one;
- the outline moved along its outward normal by a low-frequency wander (two sines of `wavelengths` metres, their
  phases the group's own, at most `amplitude` metres), faded to nothing within `hold` metres of any ground off the
  road's level (a ramp, a rim, a hill's foot, the crack's slot in the field), of a cap (`open`: the edges at the
  road's ends, the bridge's and the floor's) or of a held point (`holds`: a marker beside an edge), over `ease`
  metres more. A piece with no cap (an island: ME's wedge, the original's second strip) keeps its outline;
- inside the road, more lines the mesh keeps: the ridge (the midline between the two sides) and rows `rows`
  metres in from each side, every `along` metres; an island's bisectors to its incentre; the ramps' creases
  (`road.band_of`'s edges with road on both sides), each split where one of these crosses it.

The road's faces are then those whose middle lies inside the new outline (`inside`), and their UV is
(s / 16, d / 16) (`chart`): s the metres along the ridge, d the metres to the nearest side (a cap is no side): the
contract with the client's road cover (the road's `uv` word `along-edge-16m`). d is linear on each face to the
error `check` measures: the ridge is an edge of the mesh, the sides are."""
import hashlib

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

from . import field as F
from . import road as R

UV = 'along-edge-16m'
TILE = 16.0
DEFAULTS = {'weld': 0.75, 'bends': [], 'open': [], 'holds': [], 'amplitude': 0.0, 'wavelengths': [170.0, 260.0],
            'hold': 40.0, 'ease': 60.0, 'rows': [1.5, 4.0], 'along': 8.0, 'level': 0.005, 'seed': 'road',
            'keep_ends': 40.0, 'keep_ramps': 30.0, 'keep_clear': 12.0}


def pieces(tris, weld):
    """The road faces' corners in plan welded within `weld` metres, and the faces in pieces that share an edge:
    (points (m, 2), faces (n, 3) of point ids, each turning counter-clockwise in x, z; piece of each face)."""
    p = tris[:, :, [0, 2]].reshape(-1, 2)
    ids = np.full(len(p), -1)
    pts = []
    tree = cKDTree(p)
    for i in range(len(p)):
        if ids[i] >= 0:
            continue
        for k in tree.query_ball_point(p[i], weld):
            if ids[k] < 0:
                ids[k] = len(pts)
        pts.append(p[i])
    pts = np.array(pts)
    faces = ids.reshape(-1, 3)
    a, b, c = pts[faces[:, 0]], pts[faces[:, 1]], pts[faces[:, 2]]
    turn = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    faces = np.where((turn < 0)[:, None], faces[:, [0, 2, 1]], faces)
    faces = faces[np.abs(turn) > 1e-9]
    owner = {}
    for f, t in enumerate(faces):
        for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            owner.setdefault(tuple(sorted(e)), []).append(f)
    label = np.arange(len(faces))

    def root(k):
        while label[k] != k:
            label[k] = label[label[k]]
            k = label[k]
        return k
    for fs in owner.values():
        for f in fs[1:]:
            label[root(f)] = root(fs[0])
    piece = np.array([root(f) for f in range(len(faces))])
    _, piece = np.unique(piece, return_inverse=True)
    return pts, faces, piece


def loops_of(pts, faces):
    """The outline of faces turning counter-clockwise: loops of points (each (n, 2), the road on its left)."""
    count = {}
    for t in faces:
        for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            k = tuple(sorted(e))
            count[k] = count.get(k, 0) + 1
    nxt = {}
    for t in faces:
        for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            if count[tuple(sorted((a, b)))] == 1:
                nxt[a] = b
    loops, seen = [], set()
    for start in sorted(nxt):
        if start in seen:
            continue
        loop, k = [], start
        while k not in seen:
            seen.add(k)
            loop.append(k)
            k = nxt[k]
        loops.append(pts[loop])
    return loops


def _turns(loop):
    u = loop - np.roll(loop, 1, axis=0)
    v = np.roll(loop, -1, axis=0) - loop
    return np.degrees(np.arctan2(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0], np.einsum('ij,ij->i', u, v)))


def _straight(loop, tolerance=1e-3):
    """The loop without its points in a straight line."""
    keep = np.abs(np.radians(_turns(loop))) > tolerance
    return loop[keep]


def filleted(loop, bends, step):
    """`loop` with each corner (a turn over 30 degrees) within 60 m of a bend's `at` turned along an arc: `inner`
    metres at a reflex corner (a right turn, the road on the left), `outer` at a convex one; the arc's points no
    more than `step` apart, the loop's points on its legs within the arc's reach left out (they lie on the legs'
    lines). Returns (points, which bend each point's arc is: -1 for none)."""
    turns = _turns(loop)
    n = len(loop)
    arcs, gone = {}, np.zeros(n, dtype=bool)
    for i in range(n):
        p = loop[i]
        bend = None
        for k, b in enumerate(bends):
            if np.hypot(*(p - np.asarray(b['at'], dtype=np.float64))) < 60.0 and abs(turns[i]) > 30.0:
                bend = k
        if bend is None:
            continue
        radius = float(bends[bend]['outer'] if turns[i] > 0 else bends[bend]['inner'])
        theta = np.radians(abs(turns[i]))
        reach = radius * np.tan(theta / 2.0)
        # the legs' corners within the reach (on the legs' lines) left out; the next corner beyond it
        legs = []
        for way in (-1, 1):
            j, walked = i, 0.0
            while True:
                q = (j + way) % n
                walked += np.hypot(*(loop[q] - loop[j]))
                if walked > reach + 1e-6:
                    break
                if abs(turns[q]) > 1.0:
                    raise ValueError(f'road curve: a bend of {radius} m at {p.round(2).tolist()} reaches past its legs')
                gone[q] = True
                j = q
            legs.append(loop[(j + way) % n] - p)
        u = -legs[0] / np.hypot(*legs[0])
        v = legs[1] / np.hypot(*legs[1])
        a = p - u * reach
        side = np.array([-u[1], u[0]]) if turns[i] > 0 else np.array([u[1], -u[0]])
        centre = a + side * radius
        start = np.arctan2(*(a - centre)[::-1])
        sweep = np.radians(turns[i])
        k = max(2, int(np.ceil(radius * theta / step)))
        arcs[i] = (bend, [centre + radius * np.array([np.cos(start + sweep * t), np.sin(start + sweep * t)])
                          for t in np.linspace(0.0, 1.0, k + 1)])
    out, arc = [], []
    for i in range(n):
        if i in arcs:
            out.extend(arcs[i][1])
            arc.extend([arcs[i][0]] * len(arcs[i][1]))
        elif not gone[i]:
            out.append(loop[i])
            arc.append(-1)
    return np.array(out), np.array(arc)


def densified(loop, flags, step):
    """Each segment of a closed `loop` cut into pieces no longer than `step`; `flags` (n,), a segment's own (from
    its start point), carried to each of its pieces."""
    pts, fl = [], []
    n = len(loop)
    for i in range(n):
        a, b = loop[i], loop[(i + 1) % n]
        k = max(1, int(np.ceil(np.hypot(*(b - a)) / step)))
        for t in np.arange(k) / k:
            pts.append(a + t * (b - a))
            fl.append(flags[i])
    return np.array(pts), np.array(fl)


def _seg_distance(p, a, b):
    """Distance of points p (m, 2) to segments (a, b) (k, 2): (m,) the least, and which segment, and where on it."""
    best = np.full(len(p), np.inf)
    which = np.zeros(len(p), dtype=int)
    where = np.zeros(len(p))
    ab = b - a
    ll = np.maximum(np.einsum('ij,ij->i', ab, ab), 1e-12)
    for s in range(0, len(p), 256):
        q = p[s:s + 256]
        t = np.clip(((q[:, None, 0] - a[None, :, 0]) * ab[None, :, 0] + (q[:, None, 1] - a[None, :, 1]) * ab[None, :, 1])
                    / ll[None, :], 0.0, 1.0)
        dx = a[None, :, 0] + t * ab[None, :, 0] - q[:, None, 0]
        dz = a[None, :, 1] + t * ab[None, :, 1] - q[:, None, 1]
        d = np.hypot(dx, dz)
        k = np.argmin(d, axis=1)
        best[s:s + 256] = d[np.arange(len(q)), k]
        which[s:s + 256] = k
        where[s:s + 256] = t[np.arange(len(q)), k]
    return best, which, where


def inside(p, loops):
    """Which points p (m, 2) lie inside the loops (even-odd)."""
    p = np.asarray(p, dtype=np.float64)
    hit = np.zeros(len(p), dtype=bool)
    for loop in loops:
        a, b = loop, np.roll(loop, -1, axis=0)
        for s in range(0, len(p), 512):
            q = p[s:s + 512]
            za, zb = a[None, :, 1], b[None, :, 1]
            cross = (za > q[:, None, 1]) != (zb > q[:, None, 1])
            x = a[None, :, 0] + (q[:, None, 1] - za) * (b[None, :, 0] - a[None, :, 0]) / np.where(zb == za, 1.0, zb - za)
            hit[s:s + 512] ^= (np.count_nonzero(cross & (q[:, None, 0] < x), axis=1) % 2).astype(bool)
    return hit


def nodes_inside(loops, grid):
    """The grid's nodes inside the loops (even-odd), row by row: (nz, nx) bool. The mesh takes none of them (the
    road's own lines are its points there: a node of the field's between two of them, a piece of 8 m kept by its
    empty circle, would cut it)."""
    out = np.zeros((grid.nz, grid.nx), dtype=bool)
    a = np.concatenate(loops)
    b = np.concatenate([np.roll(l, -1, axis=0) for l in loops])
    for j in range(grid.nz):
        z = grid.z0 + j * grid.cell
        cross = (a[:, 1] > z) != (b[:, 1] > z)
        if not cross.any():
            continue
        x = np.sort(a[cross, 0] + (z - a[cross, 1]) * (b[cross, 0] - a[cross, 0]) / (b[cross, 1] - a[cross, 1]))
        for x1, x2 in zip(x[0::2], x[1::2]):
            i1 = max(0, int(np.ceil((x1 - grid.x0) / grid.cell)))
            i2 = min(grid.nx - 1, int(np.floor((x2 - grid.x0) / grid.cell)))
            if i2 >= i1:
                out[j, i1:i2 + 1] = True
    return out


def planes(tris):
    """Each road face's plane: (n, 3) a, b, c of height = a x + b z + c."""
    m = np.stack([tris[:, :, 0], tris[:, :, 2], np.ones(tris.shape[:2])], axis=2)
    return np.linalg.solve(m, tris[:, :, 1][:, :, None])[:, :, 0]


def heights(p, tris, plane):
    """The road's height at plan points p: the plane of the original's road face holding each, or of the nearest."""
    own, _ = R.owner_of(tris, p)
    out = own.copy()
    miss = np.nonzero(own < 0)[0]
    if len(miss):
        e = tris[:, [[0, 1], [1, 2], [2, 0]]][:, :, :, [0, 2]]
        a, b = e[:, :, 0].reshape(-1, 2), e[:, :, 1].reshape(-1, 2)
        _, k, _ = _seg_distance(p[miss], a, b)
        out[miss] = k // 3
    pl = plane[out]
    return pl[:, 0] * p[:, 0] + pl[:, 1] * p[:, 1] + pl[:, 2]


def _noise(sigma, wavelengths, phases):
    w = 0.6 * np.sin(2.0 * np.pi * sigma / wavelengths[0] + phases[0])
    return w + 0.4 * np.sin(2.0 * np.pi * sigma / wavelengths[1] + phases[1])


def _polyline_cut(line, every):
    """Points along an open polyline every `every` metres (its ends included)."""
    seg = np.hypot(*np.diff(line, axis=0).T)
    sig = np.concatenate([[0.0], np.cumsum(seg)])
    n = max(1, int(np.ceil(sig[-1] / every)))
    at = np.linspace(0.0, sig[-1], n + 1)
    return np.stack([np.interp(at, sig, line[:, 0]), np.interp(at, sig, line[:, 1])], axis=1)


def _across(chain, other, along, bends, bend_reach=90.0, bend_along=3.0):
    """Samples along an open `chain` (a side), every `along` metres but `bend_along` within `bend_reach` of a bend,
    its ends left out, and each sample's unit normal into the road (toward `other`): (points, normals)."""
    seg = np.hypot(*np.diff(chain, axis=0).T)
    sig = np.concatenate([[0.0], np.cumsum(seg)])
    at, s = [], along
    while s < sig[-1] - 0.5 * along:
        at.append(s)
        p = np.array([np.interp(s, sig, chain[:, 0]), np.interp(s, sig, chain[:, 1])])
        close = len(bends) and np.hypot(*(bends - p).T).min() < bend_reach
        s += bend_along if close else along
    at = np.array(at)
    pts = np.stack([np.interp(at, sig, chain[:, 0]), np.interp(at, sig, chain[:, 1])], axis=1)
    k = np.clip(np.searchsorted(sig, at) - 1, 0, len(chain) - 2)
    lo, hi = np.maximum(k - 1, 0), np.minimum(k + 2, len(chain) - 1)
    t = chain[hi] - chain[lo]
    t /= np.maximum(np.hypot(*t.T), 1e-12)[:, None]
    n = np.stack([-t[:, 1], t[:, 0]], axis=1)
    _, w, u = _seg_distance(pts, other[:-1], other[1:])
    q = other[:-1][w] + u[:, None] * (other[1:][w] - other[:-1][w])
    n *= np.sign(np.einsum('ij,ij->i', n, q - pts))[:, None]
    return pts, n


def _crossing(p1, p2, q1, q2):
    """Where segment p1-p2 crosses q1-q2 properly: (t on p, point) or None."""
    r, s = p2 - p1, q2 - q1
    den = r[0] * s[1] - r[1] * s[0]
    if abs(den) < 1e-12:
        return None
    w = q1 - p1
    t = (w[0] * s[1] - w[1] * s[0]) / den
    u = (w[0] * r[1] - w[1] * r[0]) / den
    if 1e-6 < t < 1 - 1e-6 and 1e-6 < u < 1 - 1e-6:
        return t, p1 + t * r
    return None


def _effective(p, own, other, outline, a, b):
    """The distance from p (m, 2) to the road's nearest side as its faces will draw it: its two sides (open
    polylines `own`, `other`) or the sheet's outline (segments `a`, `b`, those along a cap left out), negative
    outside the outline (closed lines)."""
    d1, _, _ = _seg_distance(p, own[:-1], own[1:])
    d2, _, _ = _seg_distance(p, other[:-1], other[1:])
    d3, _, _ = _seg_distance(p, a, b)
    return np.where(inside(p, outline), np.minimum(np.minimum(d1, d2), d3), -d3)


def _crest(sa, across, half, own, other, outline, reach, caps):
    """The ridge's samples (`sa + half * across`) moved to the crest of `_effective` along their lines across the
    road where the sheet's outline stands nearer the sample than its sides do (iva5scn1's TL1IVAMF: the floor's
    tail drawn 1.7 m in from the original's edge on one side, 0.9 m on the other, the ridge 0.4 m off the crest
    and d 0.8 m off along 600 m). The outline along a cap (both ends within 3 m of one: the road's end, no side) is
    left out. Elsewhere the samples as they are. Returns (points, which moved)."""
    p = sa + half[:, None] * across
    a = np.concatenate(outline)
    b = np.concatenate([np.roll(l, -1, axis=0) for l in outline])
    if len(caps):
        ca, _, _ = _seg_distance(a, caps[:, 0], caps[:, 1])
        cb, _, _ = _seg_distance(b, caps[:, 0], caps[:, 1])
        side = ~((ca < 3.0) & (cb < 3.0))
        a, b = a[side], b[side]
    d3, _, _ = _seg_distance(p, a, b)
    redo = (d3 < half + 0.5) | ~inside(p, outline)
    if not redo.any():
        return p, redo
    s, ac = sa[redo], across[redo]
    lo, hi = np.zeros(len(s)), np.minimum(2.0 * half[redo] + 2.0, reach)
    for _ in range(48):
        m1, m2 = lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0
        f1 = _effective(s + m1[:, None] * ac, own, other, outline, a, b)
        f2 = _effective(s + m2[:, None] * ac, own, other, outline, a, b)
        lo, hi = np.where(f1 < f2, m1, lo), np.where(f1 < f2, hi, m2)
    p = p.copy()
    p[redo] = s + ((lo + hi) / 2.0)[:, None] * ac
    return p, redo


def make(band, spec, h, grid, group, outline=None):
    """The road's new outline and the lines the mesh keeps (see the module): {'kept': `mesh.triangulate`'s kept,
    'curve': {'loops', 'sides', 'ridge'} in the group's frame (plan metres), 'report'}. `h`: the held field.
    `outline`: the sheet's outline as the mesh will draw it (`mesh.outlines`; off unless given): the ridge on the
    crest of the road as drawn where the outline cuts it (`_crest`)."""
    spec = {**DEFAULTS, **spec}
    tris = band['tris']
    plane = planes(tris)
    step = grid.cell
    level = float(tris[:, :, 1].max())
    pts, faces, piece = pieces(tris, float(spec['weld']))
    # ground off the road's level: the wander is held off it
    off_level = np.abs(h - level) > float(spec['level'])
    far_off = ndimage.distance_transform_edt(~off_level) * grid.cell
    seed = int.from_bytes(hashlib.sha256(f"{spec['seed']}|{group[0]}".encode()).digest()[:8], 'little')
    rng = np.random.default_rng(seed)
    holds = np.asarray(spec['holds'], dtype=np.float64).reshape(-1, 2)
    opens = np.asarray(spec['open'], dtype=np.float64).reshape(-1, 2)
    loops, sides, ridges, lines, report = [], [], [], [], {'pieces': [], 'uv': UV}
    caps_out, moved_pts = [], []
    for k in range(piece.max() + 1):
        for loop in loops_of(pts, faces[piece == k]):
            # a cap: the loop's segments on the line through an `open` point (the cap's middle), within 16 m
            # of it (the road's end at the bridge's deck, on the floor)
            a, b = loop, np.roll(loop, -1, axis=0)
            ab = b - a
            ln = np.maximum(np.hypot(*ab.T), 1e-9)
            cap = np.zeros(len(loop), dtype=bool)
            caps = 0
            for o in opens:
                line = np.abs(ab[:, 0] * (o[1] - a[:, 1]) - ab[:, 1] * (o[0] - a[:, 0])) / ln
                hit = (line < 1.0) & (np.hypot(*((a + b) / 2.0 - o).T) < 16.0)
                caps += int(hit.any())
                cap |= hit
            if caps not in (0, 2):
                raise ValueError(f'road curve: a piece of the road with {caps} caps (0 or 2)')
            # the cap ends' positions (the wander's hold)
            ends = np.concatenate([loop[cap], b[cap]]) if caps else np.zeros((0, 2))
            if caps:
                shaped, arc = filleted(loop, spec['bends'], step)
            else:
                shaped, arc = loop, np.full(len(loop), -1)
            # which of the shaped points start a cap segment (a cap is no bend's: its points are the loop's)
            capflag = np.zeros(len(shaped), dtype=int)
            if caps:
                for i in np.nonzero(cap)[0]:
                    j = int(np.argmin(np.hypot(*(shaped - loop[i]).T)))
                    capflag[j] = 1
            dense, fl = densified(shaped, capflag, step)
            capseg = fl == 1
            n = len(dense)
            if caps:
                t = np.roll(dense, -1, axis=0) - np.roll(dense, 1, axis=0)
                t /= np.maximum(np.hypot(*t.T), 1e-12)[:, None]
                outward = np.stack([t[:, 1], -t[:, 0]], axis=1)
                seg = np.hypot(*(np.roll(dense, -1, axis=0) - dense).T)
                sigma = np.concatenate([[0.0], np.cumsum(seg)[:-1]])
                phases = rng.uniform(0.0, 2.0 * np.pi, 2)
                dist = grid.sample(far_off, dense[:, 0], dense[:, 1])
                for q in np.concatenate([ends, holds]):
                    dist = np.minimum(dist, np.hypot(*(dense - q).T))
                fade = F.smootherstep(float(spec['hold']), float(spec['hold']) + float(spec['ease']), dist)
                onc = capseg | np.roll(capseg, 1)
                fade[onc] = 0.0
                wander = float(spec['amplitude']) * fade * _noise(sigma, spec['wavelengths'], phases)
                dense = dense + wander[:, None] * outward
                report['pieces'].append({'points': int(n), 'caps': caps, 'wander_most_m': float(np.abs(wander).max()),
                                         'wandering_share': float((fade > 0.999).mean()),
                                         'held_share': float((fade < 1e-6).mean()),
                                         'bends': int(len(set(arc[arc >= 0].tolist())))})
            else:
                report['pieces'].append({'points': int(n), 'caps': 0, 'island': True})
            loops.append(dense)
            # (the outline's points off the original's, filleted or wandering: no place is kept as flown near them)
            moved_pts.append(dense[_seg_distance(dense, loop, np.roll(loop, -1, axis=0))[0] > 1e-6])
            nxt = np.roll(dense, -1, axis=0)
            side = ~capseg
            sides.append(np.stack([dense[side], nxt[side]], axis=1))
            caps_out.append(np.stack([dense[capseg], nxt[capseg]], axis=1))
            lines.append(np.concatenate([dense, dense[:1]]))
            if caps:
                # the two sides between the caps, and the ridge and rows between them
                # (rolled so that the first cap's run starts the loop)
                first = int(np.nonzero(capseg & ~np.roll(capseg, 1))[0][0])
                ring, run = np.roll(dense, -first, axis=0), np.roll(capseg, -first)
                e1 = int(np.argmin(run))
                s2 = e1 + int(np.argmax(run[e1:]))
                e2 = s2 + int(np.argmin(run[s2:])) if not run[s2:].all() else len(run)
                chain_a = ring[e1:s2 + 1]
                chain_b = np.concatenate([ring[e2:], ring[:1]])
                ridge, rows = [], {}
                bends = np.asarray([b['at'] for b in spec['bends']], dtype=np.float64).reshape(-1, 2)
                for chain, other, tag in ((chain_a, chain_b, 'a'), (chain_b, chain_a, 'b')):
                    sa, across = _across(chain, other, float(spec['along']), bends)
                    # each sample's point the same distance from both sides (the ridge: d's crest, so an edge
                    # of the mesh), along the normal into the road, by halving
                    near, _, _ = _seg_distance(sa, other[:-1], other[1:])
                    lo, hi = np.zeros(len(sa)), near.copy()
                    for _ in range(30):
                        mid = (lo + hi) / 2.0
                        d, _, _ = _seg_distance(sa + mid[:, None] * across, other[:-1], other[1:])
                        over = d > mid
                        lo, hi = np.where(over, mid, lo), np.where(over, hi, mid)
                    half = (lo + hi) / 2.0
                    ok = near < 90.0
                    if tag == 'a' and outline is not None:
                        crest, moved = _crest(sa, across, half, chain, other, outline, 90.0, caps_out[-1])
                        shift = np.hypot(*(crest - (sa + half[:, None] * across)).T)
                        report.setdefault('crest', []).append({'samples_moved': int((moved & ok).sum()),
                                                               'most_m': float(shift[ok].max()) if ok.any() else 0.0})
                        ridge = crest[ok]
                    elif tag == 'a':
                        ridge = (sa + half[:, None] * across)[ok]
                    for r in spec['rows']:
                        keep = ok & (half > float(r) + 1.0)
                        rows[(tag, r)] = (sa + float(r) * across)[keep]
                ridges.append(ridge)
                lines.append(ridge)
                lines.extend(v for v in rows.values() if len(v) > 1)
            else:
                # an island's bisectors: its corners to its incentre
                c = _straight(dense)
                ln = np.hypot(*(np.roll(c, -1, axis=0) - np.roll(c, 1, axis=0)).T)
                if len(c) == 3:
                    centre = (c * ln[:, None]).sum(axis=0) / ln.sum()
                    for q in c:
                        # (a step apart: a needle's bisector runs a few metres from both its sides)
                        lines.append(_polyline_cut(np.stack([q, centre]), step))
    # the ramps' creases: the band's edges with road on both sides
    e = band['edges']
    mid = (e[:, 0, :2] + e[:, 1, :2]) / 2.0
    across = np.stack([e[:, 0, 1] - e[:, 1, 1], e[:, 1, 0] - e[:, 0, 0]], axis=1)
    across /= np.maximum(np.hypot(*across.T), 1e-12)[:, None]
    one, _ = R.owner_of(tris, mid + 0.05 * across)
    two, _ = R.owner_of(tris, mid - 0.05 * across)
    creases = [np.asarray(c[:, :2]) for c in e[(one >= 0) & (two >= 0)]]
    # each crease split where a line crosses it, the line given the crossing as a point of its own
    split_lines = []
    for line in lines:
        out = [line[0]]
        for i in range(len(line) - 1):
            p1, p2 = line[i], line[i + 1]
            cuts = []
            for c in creases:
                x = _crossing(p1, p2, c[0], c[1])
                if x is not None:
                    cuts.append(x)
            for t, q in sorted(cuts, key=lambda v: v[0]):
                out.append(q)
            out.append(p2)
        split_lines.append(np.array(out))
    for c in creases:
        cuts = [c[0], c[1]]
        for line in split_lines:
            for i in range(len(line) - 1):
                x = _crossing(c[0], c[1], line[i], line[i + 1])
                if x is not None:
                    cuts.append(x[1])
            # a line's point on the crease (its crossing put there above)
            on = np.abs((line[:, 0] - c[0][0]) * (c[1][1] - c[0][1]) - (line[:, 1] - c[0][1]) * (c[1][0] - c[0][0]))
            on = on / max(np.hypot(*(c[1] - c[0])), 1e-9) < 1e-6
            tt = np.einsum('ij,j->i', line - c[0], c[1] - c[0]) / max(np.dot(c[1] - c[0], c[1] - c[0]), 1e-12)
            cuts.extend(line[on & (tt > 1e-6) & (tt < 1 - 1e-6)])
        cuts = np.array(cuts)
        tt = np.einsum('ij,j->i', cuts - c[0], c[1] - c[0])
        split_lines.append(cuts[np.argsort(tt)])
    edges = []
    for line in split_lines:
        if len(line) < 2:
            continue
        hh = heights(line, tris, plane)
        p3 = np.concatenate([line, hh[:, None]], axis=1)
        edges.append(np.stack([p3[:-1], p3[1:]], axis=1))
    edges = np.concatenate(edges)
    edges = edges[np.hypot(*(edges[:, 1, :2] - edges[:, 0, :2]).T) > 1e-3]
    # the new outline's and rows' heights against the held field: the same where the road moved (level ground)
    all_pts = edges.reshape(-1, 3)
    report.update({'kept_edges': int(len(edges)), 'creases': int(len(creases)),
                   'field_against_road_most_m': float(np.abs(grid.sample(h, all_pts[:, 0], all_pts[:, 1])
                                                             - all_pts[:, 2]).max()),
                   'area_m2_before': float(np.abs((tris[:, 1, 0] - tris[:, 0, 0]) * (tris[:, 2, 2] - tris[:, 0, 2])
                                                  - (tris[:, 1, 2] - tris[:, 0, 2]) * (tris[:, 2, 0] - tris[:, 0, 0])).sum() / 2.0),
                   'area_m2_after': float(sum(abs(0.5 * np.sum(l[:, 0] * np.roll(l[:, 1], -1) - np.roll(l[:, 0], -1) * l[:, 1]))
                                              for l in loops))})
    keep = kept_places(tris, opens, grid, float(spec['keep_ends']), float(spec['keep_ramps']))
    moved_pts = np.concatenate(moved_pts) if moved_pts else np.zeros((0, 2))
    if len(moved_pts):
        marks = np.zeros(keep.shape, dtype=bool)
        marks[np.clip(np.round((moved_pts[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1),
              np.clip(np.round((moved_pts[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)] = True
        keep &= ndimage.distance_transform_edt(~marks) * grid.cell > float(spec['keep_clear'])
    report['keep_m2'] = float(keep.sum() * grid.cell * grid.cell)
    return {'kept': {'edges': edges, 'step': float(step), 'steps': np.full(len(edges), np.inf),
                     'clear': ndimage.binary_dilation(nodes_inside(loops, grid))},
            'curve': {'loops': loops, 'sides': np.concatenate(sides), 'ridge': ridges,
                      'caps': np.concatenate(caps_out).reshape(-1, 2, 2)},
            'keep': keep, 'report': report}


def kept_places(tris, opens, grid, ends, ramps):
    """The places kept exactly as flown (the first brief's keep-outs, wr8-roadgeo3), a grid mask: within `ends` m
    of a cap's middle (the road's ends at the bridge's deck and on the floor) and within `ramps` m of a road face
    off level (the ramps, their feet and tops). The wander is held there (`hold` 40 m from a cap's end and from
    ground off level) and no bend is near, so the road's outline there is the original's."""
    marks = np.zeros((grid.nz, grid.nx), dtype=bool)
    slope = np.ptp(tris[:, :, 1], axis=1) > 0.01
    for t in tris[slope][:, :, [0, 2]]:
        a, b, c = t
        n = max(2, int(np.ceil(max(np.hypot(*(b - a)), np.hypot(*(c - a)), np.hypot(*(c - b))) / (0.5 * grid.cell))))
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1))
        ok = i + j <= n
        p = a + (i[ok] / n)[:, None] * (b - a) + (j[ok] / n)[:, None] * (c - a)
        ii = np.clip(np.round((p[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
        jj = np.clip(np.round((p[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
        marks[jj, ii] = True
    keep = (ndimage.distance_transform_edt(~marks) * grid.cell <= ramps) if marks.any() else marks.copy()
    x, z = grid.xz()
    for o in np.asarray(opens, dtype=np.float64).reshape(-1, 2):
        keep |= np.hypot(x - o[0], z - o[1]) <= ends
    return keep


def as_flown(kept, first, keep, grid, surface, dips=None, clear=25.0):
    """The second pass's lines where the places are kept as flown (`keep`, `kept_places`; wr8-roadgeo3). There
    the curve's own outline and creases (its edges lying on the first pass's lines, within a millimetre) give way
    to the first pass's points along those lines, exactly as that pass laid them (`mesh.kept_points`), as short
    lines of their own, so the ground beside the road there is the first pass's triangles; the rows and the ridge
    stay (the chart needs them), each of their points there at the height of the first pass's surface
    (`surface(x, z)`, the flown package's: where the sheet's outline cuts a ramp's foot the flown surface is not
    the ramp's plane, and a Mech stands on the flown). Returns (the second pass's kept, a report)."""
    from . import mesh as Mesh

    def in_keep(p):
        i = np.clip(np.round((p[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((p[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
        return keep[j, i]
    e = np.asarray(kept['edges'], dtype=np.float64)
    fe = np.asarray(first['edges'], dtype=np.float64)
    da, _, _ = _seg_distance(e[:, 0, :2], fe[:, 0, :2], fe[:, 1, :2])
    db, _, _ = _seg_distance(e[:, 1, :2], fe[:, 0, :2], fe[:, 1, :2])
    give = in_keep((e[:, 0, :2] + e[:, 1, :2]) / 2.0) & (da < 1e-3) & (db < 1e-3)
    # where the sheet's outline cuts the road (`dips`: the first pass's border points off the road's planes beside
    # it, at a ramp's foot: the flown surface folds down to them), no row nor ridge within `clear` metres: a row's
    # triangles there span the fold (ME's foot 1.95 m off the flown in the build before this, wr8-roadgeo3)
    dropped = np.zeros(len(e), dtype=bool)
    if dips is not None and len(dips):
        from scipy.spatial import cKDTree
        tree = cKDTree(np.asarray(dips, dtype=np.float64)[:, :2])
        near_a = np.isfinite(tree.query(e[:, 0, :2], distance_upper_bound=clear)[0])
        near_b = np.isfinite(tree.query(e[:, 1, :2], distance_upper_bound=clear)[0])
        dropped = ~give & (near_a | near_b) & in_keep(e[:, 0, :2]) & in_keep(e[:, 1, :2])
    e = e[~give & ~dropped].copy()
    steps = np.asarray(kept['steps'], dtype=np.float64)[~give & ~dropped]
    moved = 0.0
    for k in (0, 1):
        at = in_keep(e[:, k, :2])
        if at.any():
            v = surface(e[at, k, 0], e[at, k, 1])
            hh = np.where(np.ma.getmaskarray(v), e[at, k, 2], np.ma.getdata(v))
            moved = max(moved, float(np.abs(hh - e[at, k, 2]).max()))
            e[at, k, 2] = hh
    fp, rows = Mesh.kept_points(fe, float(first['step']), first.get('steps'))
    gone = np.asarray(kept['edges'], dtype=np.float64)[give]
    # (only where a line given way lies: there the curve's line is the first's)
    inside_keep = in_keep(fp[:, :2])
    if len(gone):
        inside_keep &= _seg_distance(fp[:, :2], gone[:, 0, :2], gone[:, 1, :2])[0] < 1e-3
    else:
        inside_keep[:] = False
    take = np.array([(fp[r[i]], fp[r[i + 1]]) for r in rows for i in range(len(r) - 1)
                     if inside_keep[r[i]] and inside_keep[r[i + 1]]], dtype=np.float64).reshape(-1, 2, 3)
    out = {**kept, 'edges': np.concatenate([e, take]), 'steps': np.concatenate([steps, np.full(len(take), np.inf)])}
    return out, {'gave_way': int(give.sum()), 'first_pieces': int(len(take)), 'rows_moved_most_m': moved,
                 'dips': int(0 if dips is None else len(dips)), 'rows_left_out_at_dips': int(dropped.sum())}


def drawn_sides(rows_xz, caps, reach=2.0, end=16.0):
    """The road's sides as its faces draw them: the edges of the faces `rows_xz` ((n, 3, 2) plan corners) on one
    face only, but those lying along a cap (both ends within `reach` metres of one: a road's end at the bridge or on
    the floor, where the sheet's own outline may stand a little in from the original's). (k, 2, 2)."""
    e = np.concatenate([rows_xz[:, [0, 1]], rows_xz[:, [1, 2]], rows_xz[:, [2, 0]]])
    key = np.round(e * 100.0).astype(np.int64)
    swap = (key[:, 0, 0] > key[:, 1, 0]) | ((key[:, 0, 0] == key[:, 1, 0]) & (key[:, 0, 1] > key[:, 1, 1]))
    key[swap] = key[swap][:, ::-1]
    _, first, count = np.unique(key.reshape(-1, 4), axis=0, return_index=True, return_counts=True)
    edge = e[first[count == 1]]
    if len(caps):
        da, ca, _ = _seg_distance(edge[:, 0], caps[:, 0], caps[:, 1])
        db, _, _ = _seg_distance(edge[:, 1], caps[:, 0], caps[:, 1])
        # the road's end is no side (wr8-roadgeo3: d the distance to the side edges only, the end no edge the snow
        # creeps in from): an edge within `end` metres of a cap running more along it than across the road, where
        # the sheet's outline cuts the road short of the cap (TL1IVAMF's floor end 2.9 m in: d fell to 0 there)
        u = caps[ca, 1] - caps[ca, 0]
        v = edge[:, 1] - edge[:, 0]
        along = np.abs(u[:, 0] * v[:, 0] + u[:, 1] * v[:, 1]) > np.sqrt(0.5) * np.hypot(*u.T) * np.hypot(*v.T)
        edge = edge[~(((da < reach) & (db < reach)) | ((da < end) & (db < end) & along))]
    return edge


def chart(p, curve, sides=None):
    """The road's UV at plan points p (m, 2), the contract `along-edge-16m`: (s / 16, d / 16), s the metres along
    the ridge (its nearest piece), d the metres to the nearest side (`sides` (k, 2, 2), the curve's own unless
    given: `drawn_sides`)."""
    p = np.asarray(p, dtype=np.float64)
    sides = curve['sides'] if sides is None else sides
    d, _, _ = _seg_distance(p, sides[:, 0], sides[:, 1])
    best = np.full(len(p), np.inf)
    s = np.zeros(len(p))
    for ridge in curve['ridge']:
        if len(ridge) < 2:
            continue
        # the ridge's corners cut four times (a point beyond a polyline's corner, on its outer side, projects onto
        # the corner itself: a fan of one s, the image streaked on a bend's outer side), its two ends run on by
        # 60 m (the last metres before a cap took the ridge's end: the same streak)
        ridge = _rounded(ridge, 4)
        ridge = np.concatenate([ridge[:1] - 60.0 * _unit(ridge[1] - ridge[0]), ridge,
                                ridge[-1:] + 60.0 * _unit(ridge[-1] - ridge[-2])])
        seg = np.hypot(*np.diff(ridge, axis=0).T)
        sig = np.concatenate([[0.0], np.cumsum(seg)]) - 60.0
        dr, k, t = _seg_distance(p, ridge[:-1], ridge[1:])
        take = dr < best
        best[take] = dr[take]
        s[take] = sig[k[take]] + t[take] * seg[k[take]]
    return np.stack([s / TILE, d / TILE], axis=1), d


def _unit(v):
    return v / max(float(np.hypot(*v)), 1e-12)


def _rounded(line, rounds):
    """An open polyline's corners cut `rounds` times (Chaikin's quarter points), its ends kept."""
    for _ in range(rounds):
        a, b = line[:-1], line[1:]
        q, r = 0.75 * a + 0.25 * b, 0.25 * a + 0.75 * b
        line = np.concatenate([line[:1], np.stack([q, r], axis=1).reshape(-1, 2)[1:-1], line[-1:]])
    return line


def shifted(curve, off):
    """`curve` moved from the group's frame into a sheet's own (its offset `off`, x and z)."""
    o = np.asarray(off, dtype=np.float64)[:2]
    return {'loops': [l - o for l in curve['loops']], 'sides': curve['sides'] - o,
            'ridge': [r - o for r in curve['ridge']], 'caps': curve['caps'] - o}
