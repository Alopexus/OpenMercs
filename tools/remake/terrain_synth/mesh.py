"""A height field turned into triangles: the outline followed as a smooth
closed line, the inside filled where the surface needs it.

The mesh is a Delaunay triangulation in plan. Its border is the footprint's
outline, sampled evenly; inside, points are added where a flat triangle
would stand furthest from the field, until none stands further than the
tolerance (or the budget is spent). One mesh is made for a whole group of
abutting sheets and each triangle is then given to one sheet, so two sheets
share the very corners along their seam.
"""
import contourpy
import numpy as np
from matplotlib.path import Path as Outline
from scipy import ndimage
from scipy.interpolate import LinearNDInterpolator
from scipy.spatial import Delaunay, cKDTree

from . import field as F


def outlines(mask, grid, spacing, smooth=1.2):
    """The footprint's border as closed lines of points `spacing` apart
    (metres, x z), and the smooth indicator they were cut from (0.5 on the
    line)."""
    soft = F.blur(mask.astype(np.float64), smooth)
    x = grid.x0 + np.arange(grid.nx) * grid.cell
    z = grid.z0 + np.arange(grid.nz) * grid.cell
    lines = contourpy.contour_generator(x=x, y=z, z=soft, name='serial').lines(0.5)
    out = []
    for line in lines:
        if len(line) < 8 or np.linalg.norm(line[0] - line[-1]) > 1e-6:
            continue
        seg = np.linalg.norm(np.diff(line, axis=0), axis=1)
        total = float(seg.sum())
        if total < 6 * spacing:
            continue
        n = max(8, int(round(total / spacing)))
        along = np.concatenate([[0.0], np.cumsum(seg)])
        at = np.arange(n) * (total / n)
        out.append(np.stack([np.interp(at, along, line[:, 0]), np.interp(at, along, line[:, 1])], axis=1))
    return out, soft


def inside_outlines(points, lines):
    """Which points lie inside the closed lines, by the even-odd rule (a
    crater's open middle is inside its inner line and so outside)."""
    inside = np.zeros(len(points), dtype=bool)
    for line in lines:
        inside ^= Outline(np.vstack([line, line[:1]])).contains_points(points)
    return inside


def inside_rings(rings, grid):
    """The nodes inside any of `rings` (closed lines, rows of x, z, ...; a node on a ring may fall either
    way)."""
    out = np.zeros((grid.nz, grid.nx), dtype=bool)
    x, z = grid.xz()
    for ring in rings:
        xz = np.asarray(ring, dtype=np.float64)[:, :2]
        i0 = max(int(np.floor((xz[:, 0].min() - grid.x0) / grid.cell)), 0)
        i1 = min(int(np.ceil((xz[:, 0].max() - grid.x0) / grid.cell)) + 1, grid.nx)
        j0 = max(int(np.floor((xz[:, 1].min() - grid.z0) / grid.cell)), 0)
        j1 = min(int(np.ceil((xz[:, 1].max() - grid.z0) / grid.cell)) + 1, grid.nz)
        if i1 <= i0 or j1 <= j0:
            continue
        q = np.stack([x[j0:j1, i0:i1].ravel(), z[j0:j1, i0:i1].ravel()], axis=1)
        hit = Outline(np.vstack([xz, xz[:1]])).contains_points(q)
        out[j0:j1, i0:i1] |= hit.reshape(j1 - j0, i1 - i0)
    return out


def held_lines(mask, grid, spacing, rings):
    """The border with held rings (a group's `seam` or `pit`, off unless it names one: mou1scn1's T_1DSHLD,
    whose table meets the archive's dish along its 12-gon rim and the station's pit along its rim). Each ring
    (rows of x, z, height: closed, its points where the mesh must have its corners) is an inner border of the
    mesh as it stands, at its own heights; the footprint's own outline is drawn round the rings' insides filled.
    Returns (lines, the smooth indicator of the filled footprint, the rings' heights in the lines' order after
    the outline's, the nodes far enough from every ring that each ring's segment stays a border edge)."""
    filled = mask | inside_rings(rings, grid)
    lines, soft = outlines(filled, grid, spacing)
    # (each ring's own: no node within 0.8 of its longest segment, and a cell, so each segment's circle on it is
    # empty and the segment an edge of the triangulation)
    far = np.ones(mask.shape, dtype=bool)
    for ring in rings:
        marks = np.zeros(mask.shape, dtype=bool)
        a = np.asarray(ring, dtype=np.float64)[:, :2]
        b = np.roll(a, -1, axis=0)
        seg = np.hypot(*(b - a).T)
        n = np.maximum(1, np.ceil(seg / (0.25 * grid.cell)).astype(int))
        t = np.concatenate([np.arange(k) / k for k in n])
        start = np.repeat(np.arange(len(a)), n)
        q = a[start] + t[:, None] * (b[start] - a[start])
        i = np.clip(np.round((q[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((q[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
        marks[j, i] = True
        far &= ndimage.distance_transform_edt(~marks) * grid.cell > 0.8 * float(seg.max()) + grid.cell
    lines = list(lines) + [np.asarray(r, dtype=np.float64)[:, :2] for r in rings]
    return lines, soft, np.concatenate([np.asarray(r, dtype=np.float64)[:, 2] for r in rings]), far


def held_edges_missing(simplices, starts):
    """How many of the held rings' segments (each ring's points from `starts`' (first, count)) are not an
    edge of the triangulation."""
    edges = np.sort(np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]]), axis=1)
    have = set(map(tuple, edges.tolist()))
    missing = 0
    for first, count in starts:
        idx = np.arange(first, first + count)
        for a, b in zip(idx, np.roll(idx, -1)):
            missing += (min(a, b), max(a, b)) not in have
    return missing


def kept_points(edges, step, steps=None):
    """Points along each kept edge ((k, 2, 3) rows of x, z, height) no more than `step` apart, its ends
    included, heights linear along it: (points (n, 3) x, z, height; for each edge the rows of its points in
    order). `steps` (k,): each edge's own (a road's `curve`, its lines already cut as it wants them: inf), off
    unless given."""
    rows, pts = [], []
    n = 0
    for e, (a, b) in enumerate(edges):
        k = max(1, int(np.ceil(np.hypot(*(b[:2] - a[:2])) / (step if steps is None else steps[e]))))
        t = np.arange(k + 1) / k
        pts.append(a[None, :] + t[:, None] * (b - a)[None, :])
        rows.append(np.arange(n, n + k + 1))
        n += k + 1
    return np.concatenate(pts), rows


def kept_lines(kept, grid, depth, spacing):
    """A group's kept lines (`triangulate`'s `kept`: a road's edges, `road.py`), off unless it names some.
    Their points no more than `kept['step']` apart, those well inside the outline (`depth`, the distance inside
    it, over 0.8 `spacing`: where the outline is near, it is the edge), each once; the nodes far enough from
    every line that each of its pieces stays an edge (as `held_lines`' rings); and the pieces `crossings` must
    find uncrossed, plan (k, 2, 2): those between two points both kept that no other kept point stands in the
    circle on (where two lines meet at a needle's angle, the sliver between them thinner than a step, no
    triangulation of these points can hold both). Returns (points (n, 3) x, z, height, far, pieces, the pieces
    left out as pinched)."""
    step = float(kept['step'])
    pts, rows = kept_points(np.asarray(kept['edges'], dtype=np.float64), step, kept.get('steps'))
    on = grid.sample(depth, pts[:, 0], pts[:, 1]) > 0.8 * spacing
    pairs = np.array([(r[i], r[i + 1]) for r in rows for i in range(len(r) - 1) if on[r[i]] and on[r[i + 1]]],
                     dtype=int).reshape(-1, 2)
    a, b = pts[pairs[:, 0], :2], pts[pairs[:, 1], :2]
    mid, half = (a + b) / 2.0, np.hypot(*(b - a).T) / 2.0
    near = cKDTree(pts[on, :2]).query_ball_point(mid, half * 0.999)
    others = np.array([any(np.hypot(*(pts[on, :2][k] - a[n])) > 1e-3 and np.hypot(*(pts[on, :2][k] - b[n])) > 1e-3
                           for k in near[n]) for n in range(len(pairs))], dtype=bool)
    pieces = np.stack([a, b], axis=1)[~others]
    pinched = np.stack([a, b], axis=1)[others]
    marks = np.zeros((grid.nz, grid.nx), dtype=bool)
    q = np.concatenate([np.linspace(a, b, max(2, int(np.ceil(np.hypot(*(b[:2] - a[:2])) / (0.25 * grid.cell))) + 1))
                        for a, b in np.asarray(kept['edges'], dtype=np.float64)])
    i = np.clip(np.round((q[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
    j = np.clip(np.round((q[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
    marks[j, i] = True
    far = ndimage.distance_transform_edt(~marks) * grid.cell > 0.8 * step + grid.cell
    # each point once (two edges meeting, or one edge lying along another, share points to the centimetre)
    kept_pts = pts[on]
    _, first = np.unique(np.round(kept_pts[:, :2] * 100.0).astype(np.int64), axis=0, return_index=True)
    return kept_pts[np.sort(first)], far, pieces.reshape(-1, 2, 2), pinched.reshape(-1, 2, 2)


def crossings(pts, simplices, segments, eps=1e-6, detail=False):
    """How many edges of the triangulation cross one of `segments` ((k, 2, 2) plan) properly (not at an end,
    not along it): a kept line is crossed by none."""
    e = np.unique(np.sort(np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]]),
                          axis=1), axis=0)
    p, q = pts[e[:, 0]], pts[e[:, 1]]
    lo, hi = np.minimum(p, q), np.maximum(p, q)

    def orient(a, b, c):
        return (b[..., 0] - a[..., 0]) * (c[..., 1] - a[..., 1]) - (b[..., 1] - a[..., 1]) * (c[..., 0] - a[..., 0])

    count, where = 0, []
    for a, b in segments:
        s_lo, s_hi = np.minimum(a, b), np.maximum(a, b)
        near = np.nonzero((hi[:, 0] >= s_lo[0]) & (lo[:, 0] <= s_hi[0]) & (hi[:, 1] >= s_lo[1]) & (lo[:, 1] <= s_hi[1]))[0]
        if not len(near):
            continue
        pp, qq = p[near], q[near]
        cross = ((orient(a, b, pp) * orient(a, b, qq) < -eps) & (orient(pp, qq, a) * orient(pp, qq, b) < -eps))
        count += int(cross.sum())
        where += [(a.round(2).tolist(), b.round(2).tolist(), pp[k].round(2).tolist(), qq[k].round(2).tolist())
                  for k in np.nonzero(cross)[0][:2]]
    return (count, where) if detail else count


def stitched(pts, simplices, pts1, simp1, report=None, rings=12):
    """A second pass's triangles (`triangulate`'s `base`) with the first pass's kept wherever no point changed:
    the first's triangles that lose a corner or whose circle holds a point the first had not (the cavity, grown by
    rings of neighbours until the second's triangles fill it exactly, edge for edge on its rim) are replaced by the
    second's lying in it; every other triangle is the first's as it was. (Nodes on the grid stand four to a circle
    often: a fresh triangulation of the same points may turn such a square's diagonal anywhere, a metre on a wall.)
    Returns the triangles (rows of `pts`)."""
    from matplotlib.tri import Triangulation
    key2 = {tuple(v): n for n, v in enumerate(np.round(pts * 1000.0).astype(np.int64).tolist())}
    map1 = np.array([key2.get(tuple(v), -1) for v in np.round(pts1 * 1000.0).astype(np.int64).tolist()], dtype=int)
    new2 = np.ones(len(pts), dtype=bool)
    new2[map1[map1 >= 0]] = False
    a, b, c = pts1[simp1[:, 0]], pts1[simp1[:, 1]], pts1[simp1[:, 2]]
    d = 2.0 * (a[:, 0] * (b[:, 1] - c[:, 1]) + b[:, 0] * (c[:, 1] - a[:, 1]) + c[:, 0] * (a[:, 1] - b[:, 1]))
    sa, sb, sc = (a * a).sum(axis=1), (b * b).sum(axis=1), (c * c).sum(axis=1)
    cx = (sa * (b[:, 1] - c[:, 1]) + sb * (c[:, 1] - a[:, 1]) + sc * (a[:, 1] - b[:, 1])) / d
    cz = (sa * (c[:, 0] - b[:, 0]) + sb * (a[:, 0] - c[:, 0]) + sc * (b[:, 0] - a[:, 0])) / d
    centre = np.stack([cx, cz], axis=1)
    radius = np.hypot(*(a - centre).T)
    cavity = (map1[simp1] < 0).any(axis=1)
    if new2.any():
        cavity |= cKDTree(pts[new2]).query_ball_point(centre, radius * (1.0 + 1e-9) + 1e-6, return_length=True) > 0
    finder = Triangulation(pts1[:, 0], pts1[:, 1], simp1).get_trifinder()
    middle = pts[simplices].mean(axis=1)
    owner = finder(middle[:, 0], middle[:, 1])
    def area(p, t):
        u, v = p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]
        return np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]).sum() / 2.0

    def edge_set(t):
        e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1)
        return set(map(tuple, e.tolist()))
    for ring in range(rings + 1):
        take = (owner >= 0) & cavity[np.maximum(owner, 0)]
        held = map1[simp1[~cavity]]
        rim = edge_set(held) & edge_set(map1[simp1[cavity]]) if cavity.any() else set()
        fills = abs(area(pts, simplices[take]) - area(pts1, simp1[cavity])) < 1e-6 * max(1.0, area(pts1, simp1[cavity]))
        if fills and rim <= edge_set(simplices[take]):
            if report is not None:
                report.update({'stitch_rings': ring, 'stitch_first_kept': int((~cavity).sum()),
                               'stitch_replaced': int(cavity.sum()), 'stitch_new': int(take.sum())})
            return np.concatenate([held, simplices[take]])
        corners = np.zeros(len(pts1), dtype=bool)
        corners[simp1[cavity].reshape(-1)] = True
        cavity = corners[simp1].any(axis=1)
    raise ValueError(f'mesh: the second pass does not fill the first\'s cavity after {rings} rings')


def _pick(error, candidates, grid, tolerance, separation, limit):
    """The worst nodes first, none within `separation` of another."""
    jj, ii = np.nonzero(candidates & (error > tolerance))
    if len(jj) == 0:
        return np.zeros((0, 2), dtype=int)
    order = np.argsort(-error[jj, ii], kind='stable')
    step = max(1, int(round(separation / grid.cell)))
    taken = np.zeros((grid.nz // step + 3, grid.nx // step + 3), dtype=bool)
    out = []
    for k in order:
        j, i = jj[k], ii[k]
        a, b = j // step + 1, i // step + 1
        if taken[a - 1:a + 2, b - 1:b + 2].any():
            continue
        taken[a, b] = True
        out.append((j, i))
        if len(out) >= limit:
            break
    return np.array(out, dtype=int)


def triangulate(h, mask, grid, spacing, tolerance, max_points, coarse=24.0, separation=None, report=None,
                fine=None, fine_tolerance=None, fine_separation=None, extra=None, border_field=None, held=None,
                kept=None, base=None):
    """(points x z, heights, triangles) for the field inside the footprint.
    Border points carry height 0. `fine`, where given: a mask of ground the
    mesh must follow to `fine_tolerance`, its nodes no nearer each other than
    `fine_separation` (a group's held ground under a structure standing on a
    slope: the check allows the ground under one to rise 0.01 m, and the
    sheet's own tolerance would cut across the original's creases there).
    `extra`: points (x, z, height) the mesh holds as they are, off the grid
    (the original's creases in that ground: a node snapped to the grid
    leaves the facet across a crease standing proud of it).
    `border_field`: a field the border points take their heights from where
    it lies under the floor (a tableland's back, whose foot dives under the
    ground: `build.dive`); without it every border point is on the floor.
    `held`: rings held as inner borders (`held_lines`; a group's `seam` or
    `pit`, off unless it names one), each segment an edge of the mesh.
    `kept`: lines held as edges inside the mesh, the ground on both sides (a group's `road`, off unless it
    names one: {'edges': (k, 2, 3) x, z, height, 'step': metres}; `kept_lines`); a line crossed is refused.
    `base`: a second pass over a first one's nodes (a road's `curve`, off unless given: {'nodes': the first pass's
    report's `_nodes`, 'near': (nz, nx) bool}). The first pass's nodes are kept wherever they may still stand, no
    seed is laid, and new nodes are taken only in `near`, round after round until the ground there is followed to
    the tolerances (no budget): away from `near` the mesh is the first pass's. (The rounds are a quarter of the
    points each and the budget ends them, so ground held to `fine_tolerance` far from the road is followed only if
    the budget lasts the round it needs: a road's lines, moved, moved the round the budget ran out on and left
    iva3scn1's TL1IVAMF 0.904 m off the structures' ground on its bridge-end wall, wr8-roadgeo2.)"""
    ring_h = None
    if held:
        lines, soft, ring_h, ring_far = held_lines(mask, grid, spacing, held)
    else:
        lines, soft = outlines(mask, grid, spacing)
    border = np.concatenate(lines)
    n_border = len(border)
    border_h = np.zeros(n_border)
    if border_field is not None:
        border_h = np.minimum(grid.sample(border_field, border[:, 0], border[:, 1]), 0.0)
    if ring_h is not None:
        border_h[n_border - len(ring_h):] = ring_h
    separation = separation or max(2.0 * grid.cell, 0.75 * spacing)
    d = F.distance_inside(soft > 0.5, grid.cell)
    # nodes far enough from the border that a border edge stays an edge
    candidates = mask & (d > 0.8 * spacing)
    if ring_h is not None:
        candidates &= ring_far
    kept_pieces = None
    if kept is not None:
        kept_pts, kept_far, kept_pieces, kept_pinched = kept_lines(kept, grid, d, spacing)
        candidates &= kept_far
        if kept.get('clear') is not None:
            # nodes the lines' owner keeps clear (a road's `curve`: inside the road; off unless given)
            candidates &= ~kept['clear']
        # (the lines' own points are over the budget: the rest of the sheet is meshed as it would be without)
        max_points += len(kept_pts)
        extra = kept_pts[:, [0, 1, 2]] if extra is None else np.concatenate(
            [np.asarray(extra, dtype=np.float64).reshape(-1, 3), kept_pts])
    x, z = grid.xz()
    if base is None:
        step = max(1, int(round(coarse / grid.cell)))
        seed = np.zeros_like(mask)
        seed[step // 2::step, step // 2::step] = True
        seed &= candidates
        jj, ii = np.nonzero(seed)
        nodes = [(j, i) for j, i in zip(jj, ii)]
    else:
        # the first pass's nodes where they may still stand (in order), new ones only near
        first_nodes = np.asarray(base['nodes'], dtype=int).reshape(-1, 2)
        stand = candidates[first_nodes[:, 0], first_nodes[:, 1]]
        nodes = [(int(j), int(i)) for j, i in first_nodes[stand]]
        candidates = candidates & np.asarray(base['near'], dtype=bool)
        near_j, near_i = np.nonzero(candidates)
    extra = np.zeros((0, 3)) if extra is None else np.asarray(extra, dtype=np.float64).reshape(-1, 3)
    inside = soft > 0.5
    rounds = 0
    worst = 0.0
    worst_fine = 0.0
    if fine is not None:
        fine = fine & candidates
        rest = candidates & ~fine
    while True:
        rounds += 1
        nj = np.array([n[0] for n in nodes], dtype=int)
        ni = np.array([n[1] for n in nodes], dtype=int)
        pts = np.concatenate([border, np.stack([x[nj, ni], z[nj, ni]], axis=1)]) if len(nodes) else border
        heights = np.concatenate([border_h, h[nj, ni]]) if len(nodes) else border_h.copy()
        if len(extra):
            pts = np.concatenate([pts, extra[:, :2]])
            heights = np.concatenate([heights, extra[:, 2]])
        tri = Delaunay(pts)
        if base is None:
            est = LinearNDInterpolator(tri, heights)(x, z)
        else:
            # (only the nodes new ones may be taken at are read)
            est = np.full(h.shape, np.nan)
            est[near_j, near_i] = LinearNDInterpolator(tri, heights)(x[near_j, near_i], z[near_j, near_i])
        error = np.where(inside & np.isfinite(est), np.abs(h - est), 0.0)
        if base is not None and base.get('error') is not None:
            # a node no further off than the first pass left it (half a centimetre) is the first pass's: the
            # second only mends what its own lines broke, it does not follow the ground closer than the first
            error = np.where(error > base['error'] + 0.005, error, 0.0)
        worst = float(error[candidates].max()) if candidates.any() else 0.0
        if fine is None:
            done = worst <= tolerance
        else:
            worst_fine = float(error[fine].max()) if fine.any() else 0.0
            done = (float(error[rest].max()) if rest.any() else 0.0) <= tolerance and worst_fine <= fine_tolerance
        if base is not None:
            if done or rounds > 60:
                break
            room = max(150, len(pts) // 4)
        elif done or len(pts) >= max_points:
            break
        else:
            room = max_points - len(pts)
        limit = min(room, max(150, len(pts) // 4))
        if fine is None:
            more = _pick(error, candidates, grid, tolerance, separation, limit)
        else:
            first = _pick(error, fine, grid, fine_tolerance, fine_separation, limit)
            more = np.concatenate([first, _pick(error, rest, grid, tolerance, separation, limit - len(first))])
        if len(more) == 0:
            break
        known = set(nodes)
        fresh = [(int(j), int(i)) for j, i in more if (int(j), int(i)) not in known]
        if not fresh:
            break
        nodes.extend(fresh)
    simplices = tri.simplices
    centroid = pts[simplices].mean(axis=1)
    # a triangle is the footprint's when its middle lies inside the outline
    # itself (the smooth indicator the outline was cut from is read between
    # nodes, and a sliver beside the line could fall either way by it)
    keep = inside_outlines(centroid, lines)
    simplices = simplices[keep]
    # every triangle faces up: the export's basis is x right, y up, z, and
    # the original's faces have (b - a) x (c - a) pointing up
    a, b, c = pts[simplices[:, 0]], pts[simplices[:, 1]], pts[simplices[:, 2]]
    up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
    flip = up < 0
    simplices[flip] = simplices[flip][:, [0, 2, 1]]
    simplices = simplices[np.abs(up) > 1e-9]
    if base is not None and base.get('pts') is not None:
        simplices = stitched(pts, simplices, np.asarray(base['pts'], dtype=np.float64),
                             np.asarray(base['simplices'], dtype=int), report)
    if kept_pieces is not None:
        crossed, where = crossings(pts, simplices, kept_pieces, detail=True)
        if crossed:
            raise ValueError(f'{crossed} edges of the mesh cross a kept line (the line, the edge: {where[:4]})')
        if report is not None:
            report.update({'kept_points': int(len(extra)) if extra is not None else 0,
                           'kept_pieces': int(len(kept_pieces)), 'kept_crossed': crossed,
                           'kept_pinched': int(len(kept_pinched)),
                           'kept_pinched_m': float(np.hypot(*(kept_pinched[:, 1] - kept_pinched[:, 0]).T).sum())})
    if report is not None and '_nodes' in report:
        # the nodes, for a second pass's `base` (asked for by the key; off unless asked)
        report['_nodes'] = np.array(nodes, dtype=int).reshape(-1, 2)
        report['_error'] = error
    if report is not None and base is not None:
        report.update({'base_nodes_kept': int(stand.sum()), 'base_nodes_dropped': int((~stand).sum()),
                       'base_nodes_added': int(len(nodes) - stand.sum())})
    if report is not None:
        edges = np.sort(np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]]), axis=1)
        uniq, counts = np.unique(edges, axis=0, return_counts=True)
        open_edges = uniq[counts == 1]
        report.update({
            '_lines': lines,
            'border_points': int(n_border), 'points': int(len(pts)), 'triangles': int(len(simplices)),
            'rounds': rounds, 'worst_error_m': worst, 'tolerance_m': tolerance,
            **({'fine_worst_error_m': worst_fine, 'fine_tolerance_m': fine_tolerance,
                'fine_nodes': int(fine.sum())} if fine is not None else {}),
            'border_edges': int(len(open_edges)),
            'border_edges_off_the_outline': int((open_edges.max(axis=1) >= n_border).sum()),
            'outline_m': float(sum(np.linalg.norm(np.diff(np.vstack([l, l[:1]]), axis=0), axis=1).sum() for l in lines)),
        })
        if ring_h is not None:
            first = n_border - len(ring_h)
            starts = []
            for ring in held:
                starts.append((int(first), int(len(ring))))
                first += len(ring)
            report.update({'held_starts': starts, 'held_edges_missing': held_edges_missing(simplices, starts)})
    return pts, heights, simplices


def normals(h, grid, pts, smooth=1.0):
    """The field's own normals at the points (x, y up, z)."""
    soft = F.blur(h, smooth)
    gz, gx = np.gradient(soft, grid.cell)
    nx = -grid.sample(gx, pts[:, 0], pts[:, 1])
    nz = -grid.sample(gz, pts[:, 0], pts[:, 1])
    n = np.stack([nx, np.ones_like(nx), nz], axis=1)
    return n / np.linalg.norm(n, axis=1, keepdims=True)


def outline_normals(nrm, pts, heights, simplices, gentle=15.0, steep=30.0):
    """The normals of the corners on the plane (the outline's).

    A corner the ground leaves gently takes the plane's normal, straight up,
    so the foot is lit as the floor it meets. A corner with a steep face at
    it takes the mean of its faces' own normals (by area): a normal lifted
    to straight up there lights a face its own plane turns from the light,
    and a shadow map then darkens that whole face among lit ones (range L's
    black triangle, a 46 degree face under a sun 45 degrees up). The weight
    goes from the plane's to the faces' between `gentle` and `steep` degrees
    of the steepest face at the corner; a face under the sun's height cannot
    turn from it, so `steep` is the lowest sun this holds for.
    """
    out = nrm.copy()
    low = heights <= 0.0
    if not low.any():
        return out
    corners = np.stack([pts[simplices][:, :, 0], heights[simplices], pts[simplices][:, :, 1]], axis=-1)
    face = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    face[face[:, 1] < 0.0] *= -1.0
    size = np.linalg.norm(face, axis=1)
    slope = np.degrees(np.arccos(np.clip(face[:, 1] / np.maximum(size, 1e-12), 0.0, 1.0)))
    mean = np.zeros_like(nrm, dtype=np.float64)
    steepest = np.zeros(len(nrm))
    for k in range(3):
        np.add.at(mean, simplices[:, k], face)
        np.maximum.at(steepest, simplices[:, k], slope)
    length = np.linalg.norm(mean, axis=1)
    up = np.array([0.0, 1.0, 0.0])
    mean = np.where((length > 1e-12)[:, None], mean / np.maximum(length, 1e-12)[:, None], up)
    t = np.clip((steepest - gentle) / max(steep - gentle, 1e-9), 0.0, 1.0)
    w = (t * t * (3.0 - 2.0 * t))[:, None]
    mixed = (1.0 - w) * up + w * mean
    mixed /= np.linalg.norm(mixed, axis=1, keepdims=True)
    out[low] = mixed[low]
    return out


def flat_normals(nrm, pts, heights, simplices, parallel=15.0, off=20.0, flat=10.0):
    """The faces' own normal at a corner whose faces lie flat and together, where the field's gives another.

    `normals` takes the gradient of the field, and the field is not always
    the mesh: iva3scn1's TL1IVAMF has the original's 0.69 m crack across its
    road as a 1.5 m slot 246 m deep in the field (the seat's `close` fills it
    in the mesh, not in the field), so the corners at the crack, on faces
    that are exactly level, took normals 70 to 87 degrees off upright and drew
    a dark wedge of rock across the road. A corner takes the mean of its
    faces' own normals (by area) where every face at it lies within
    `parallel` degrees of that mean, the mean is within `flat` degrees of
    upright and the field's normal is more than `off` degrees from it. The
    outline's corners (`outline_normals`: heights at or under zero) keep the
    outline's rule. Off unless a recipe's mesh names `flat_normals`.
    Returns the normals and the number of corners taken."""
    corners = np.stack([pts[simplices][:, :, 0], heights[simplices], pts[simplices][:, :, 1]], axis=-1)
    face = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    face[face[:, 1] < 0.0] *= -1.0
    size = np.maximum(np.linalg.norm(face, axis=1), 1e-12)
    unit = face / size[:, None]
    mean = np.zeros((len(nrm), 3))
    for k in range(3):
        np.add.at(mean, simplices[:, k], face)
    length = np.linalg.norm(mean, axis=1)
    held = length > 1e-12
    mean[held] /= length[held, None]
    spread = np.zeros(len(nrm))
    for k in range(3):
        cos = np.clip((unit * mean[simplices[:, k]]).sum(axis=1), -1.0, 1.0)
        np.maximum.at(spread, simplices[:, k], np.degrees(np.arccos(cos)))
    used = np.zeros(len(nrm), dtype=bool)
    used[simplices.reshape(-1)] = True
    gone = np.degrees(np.arccos(np.clip((nrm * mean).sum(axis=1), -1.0, 1.0)))
    tilt = np.degrees(np.arccos(np.clip(mean[:, 1], -1.0, 1.0)))
    take = used & held & (heights > 0.0) & (spread <= parallel) & (tilt <= flat) & (gone > off)
    out = nrm.copy()
    out[take] = mean[take]
    return out, int(take.sum())


def foot_normals(nrm, heights, metres):
    """The foot's corners eased toward straight up over the first `metres` above the floor.

    spa's four ice crags stand on the deck, a sheet drawn with the same ice
    (the owner's checklist 4: "the feet of the crags could blend into the
    platform that they sit on a bit better"). The client chooses a remade
    sheet's steep material, and lights it, by the corner's normal: a crag whose
    border leans 15 to 30 degrees and more took the cliff from its first
    centimetre over the deck, in another light, a hard line round each foot.
    A corner at height h over the floor (`heights`, the group's own) takes
    `(1 - w) * up + w * normal`, w the smoothstep of h / `metres`: the border
    straight up (the deck's own normal, so its ice and its light), the corners
    `metres` up and over their own. No position moves. The outline's rule
    (`outline_normals`) is the case h = 0. Off unless a recipe's mesh names
    `foot_normals` (metres). Returns the normals and the number of corners
    eased (under `metres`, over the floor)."""
    if not metres > 0.0:
        raise ValueError(f'foot_normals {metres!r}: a height in metres over 0')
    t = np.clip(heights / metres, 0.0, 1.0)
    w = (t * t * (3.0 - 2.0 * t))[:, None]
    up = np.array([0.0, 1.0, 0.0])
    mixed = (1.0 - w) * up + w * nrm
    length = np.linalg.norm(mixed, axis=1, keepdims=True)
    mixed = np.where(length > 1e-12, mixed / np.maximum(length, 1e-12), up)
    eased = heights < metres
    out = nrm.copy()
    out[eased] = mixed[eased]
    return out, int((eased & (heights > 0.0)).sum())


def labels_of(member_masks, mask):
    """Which sheet each node belongs to: the smallest original footprint
    that holds it (a bowl lying inside its rim's is the bowl's), else the
    nearest such node's."""
    label = np.full(mask.shape, -1, dtype=int)
    for k in sorted(range(len(member_masks)), key=lambda k: int(member_masks[k].sum())):
        label[(label < 0) & member_masks[k]] = k
    if (label < 0).any():
        _, (jj, ii) = ndimage.distance_transform_edt(label < 0, return_indices=True)
        label = label[jj, ii]
    return label


def split(pts, simplices, label, grid, member_masks=None):
    """Each triangle's sheet, by where its middle lies. A sheet no triangle
    fell to (its footprint lies in the new crater's open middle) takes the
    two triangles nearest its own middle, so every sheet has a package."""
    c = pts[simplices].mean(axis=1)
    i = np.clip(np.round((c[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
    j = np.clip(np.round((c[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
    owner = label[j, i].copy()
    if member_masks is not None:
        for k, m in enumerate(member_masks):
            if (owner == k).any() or not m.any():
                continue
            jj, ii = np.nonzero(m)
            middle = np.array([grid.x0 + ii.mean() * grid.cell, grid.z0 + jj.mean() * grid.cell])
            near = np.argsort(np.linalg.norm(c - middle, axis=1), kind='stable')[:2]
            owner[near] = k
    return owner
