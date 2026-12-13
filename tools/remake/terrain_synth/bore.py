"""A way through a mountain: a bore along a road the range stands over.

The synthesis is one height over each point, and a tunnel is not. So the
mountain is meshed as it always is, closed underneath into a solid, and
three solids are taken out of it (`bore_blender.py`, Blender's exact
boolean):

- **the bore**: an arch as wide as the road, extruded along it from portal
  to portal;
- **a cutting at each end**: a trough with sloped sides from outside the
  range to the portal, ended by a **headwall** with the bore's mouth in
  it.

Where the portals stand is measured, not chosen: the bore runs where the
mountain's own surface stands at least `rock` metres over its roof across
its whole width, and the cuttings take the ends where it does not.

**Why a headwall and not rock thinning to nothing.** The simulation holds
an actor up on the highest face that looks up within ten metres of its
feet (`mercs_sim::support`, `RULE` 55's facing). A roof looks down and
holds nothing, so a Mech in the bore stands on the floor as long as the
mountain's surface over it is out of that band: over ten metres above
any height its feet can reach under the roof. `rock` at 8 m keeps that
for the smallest thing that jumps (battle armour, 2.6 m tall).

**Why nothing in it stands straight up.** The client takes a vertex "that
no triangle with area in plan uses and that stands exactly under another
corner of its own triangle" for the lower corner of the wall under an
outline, and draws it collapsed when the sheet is seated
(`world_assets::wall_tops`). So the bore's walls lean in a little, the
headwall leans out a degree and the cutting's sides slope: no corner of
them stands exactly under another.

**Why the walls and the headwall lean over the road and not back.** A
face that looks up is one an actor can be put on. The walls lean in as
they rise and the headwall leans out over the cutting, so both look down
a little and hold nothing; the only faces that look up over the bore are
the mountain's own, `rock` over the roof and never less than `band` over
the floor.

Everything here is in the group's frame: x, y up, z, metres, heights over
the reference floor. `u` runs along the road, `w` across it.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

BLENDER = 'C:/Program Files/Blender Foundation/Blender 5.2/blender.exe'

# what each face of the result came from
TOP, UNDER, CUT_SIDE, HEADWALL, BORE, CUT_FLOOR, CUT_OTHER = 0, 1, 2, 3, 4, 5, 6
NAMES = {TOP: 'top', CUT_SIDE: 'cutting', HEADWALL: 'headwall', BORE: 'bore'}

DEFAULTS = {
    'half_width': 16.0,      # the bore's half width at the floor, metres
    'spring_half_width': 15.6,  # at the springing: the walls lean in
    'spring': 13.0,          # the walls' height, where the arch begins
    'crown': 22.0,           # the roof's height at the middle
    'arch_segments': 24,
    'ring': 8.0,             # the bore's rings along the road, metres apart
    'rock': 8.0,             # the least rock over the roof
    'band': 12.0,            # the least height of the mountain's surface over the bore's floor
    'shoulder': 2.0,         # the cutting's floor beyond the bore's wall, each side
    'cut_slope': 72.0,       # the cutting's sides, degrees from level
    'headwall_slope': 91.0,  # the headwall, degrees from level: past 90 it leans out over the cutting
    'least_length': 40.0,    # a bore shorter than this is refused
}


def roof(w, spec):
    """The bore's inner height over the floor at `w` across it (0 outside)."""
    w = np.abs(np.asarray(w, dtype=np.float64))
    b, bs, ys, yc = spec['half_width'], spec['spring_half_width'], spec['spring'], spec['crown']
    arch = ys + (yc - ys) * np.sqrt(np.clip(1.0 - (w / bs) ** 2, 0.0, 1.0))
    # under the leaning wall the roof is the wall itself
    wall = (b - w) / max(b - bs, 1e-9) * ys
    return np.where(w <= bs, arch, np.where(w <= b, np.clip(wall, 0.0, ys), 0.0))


def plan(h, grid, road, spec):
    """Where the bore and its cuttings lie. `road`: the structure's
    footprint samples (n, 2: x z). Returns the axis, the centre line and the
    portals' feet along it."""
    lo = np.array([grid.x0, grid.z0])
    hi = lo + np.array([grid.nx - 1, grid.nz - 1]) * grid.cell
    near = road[np.all((road >= lo - 60.0) & (road <= hi + 60.0), axis=1)]
    if len(near) < 50:
        raise ValueError('the bore\'s structure has no footprint under the group')
    centre = near.mean(axis=0)
    _, _, vt = np.linalg.svd(near - centre, full_matrices=False)
    axis = vt[0]
    # the same way round every run: along +x, or +z for a road due north
    if axis[0] < -1e-9 or (abs(axis[0]) <= 1e-9 and axis[1] < 0):
        axis = -axis
    axis = np.round(axis, 6)
    axis /= np.linalg.norm(axis)
    side = np.array([-axis[1], axis[0]])
    u = (near - centre) @ axis
    w = (near - centre) @ side
    # a straight road: its edges at the same place across it all the way
    edges = []
    for a in np.arange(u.min(), u.max(), 20.0):
        m = (u >= a) & (u < a + 20.0)
        if m.sum() >= 20:
            edges.append((w[m].min(), w[m].max()))
    edges = np.array(edges)
    if np.ptp(edges[:, 0]) > 1.5 or np.ptp(edges[:, 1]) > 1.5:
        raise ValueError(f'the bore\'s structure is not straight under the group: its edges wander '
                         f'{np.ptp(edges[:, 0]):.1f} and {np.ptp(edges[:, 1]):.1f} m')
    mid_w = float(np.round((np.median(edges[:, 0]) + np.median(edges[:, 1])) / 2.0, 2))
    road_half = float((np.median(edges[:, 1]) - np.median(edges[:, 0])) / 2.0)
    origin = np.round(centre + side * mid_w, 2)
    u = (near - origin) @ axis
    # the mountain over the roof, along the road
    step = grid.cell / 2.0
    us = np.arange(np.floor(u.min()), np.ceil(u.max()) + step, step)
    reach = spec['half_width'] + 1.0
    ws = np.arange(-reach, reach + 1e-9, step)
    uu, ww = np.meshgrid(us, ws, indexing='ij')
    px = origin[0] + axis[0] * uu + side[0] * ww
    pz = origin[1] + axis[1] * uu + side[1] * ww
    inside = (px >= lo[0]) & (px <= hi[0]) & (pz >= lo[1]) & (pz <= hi[1])
    over = np.where(inside, grid.sample(h, np.clip(px, lo[0], hi[0]), np.clip(pz, lo[1], hi[1])), 0.0)
    margin = (over - roof(ww, spec)).min(axis=1)
    good = (margin >= spec['rock']) & (over.min(axis=1) >= spec['band'])
    # the longest run with rock enough over it
    best, start = (0, 0), None
    for k, g in enumerate(np.append(good, False)):
        if g and start is None:
            start = k
        elif not g and start is not None:
            if k - start > best[1] - best[0]:
                best = (start, k)
            start = None
    if (best[1] - best[0]) * step < spec['least_length']:
        raise ValueError(f'no {spec["least_length"]:.0f} m of the road has {spec["rock"]:.0f} m of rock over a bore\'s roof')
    u_west, u_east = float(us[best[0]]), float(us[best[1] - 1])
    covered = np.nonzero((over > 0.0).any(axis=1))[0]
    run = slice(best[0], best[1])
    return {
        'axis': axis.tolist(), 'side': side.tolist(), 'origin': origin.tolist(),
        'road_half_width': road_half,
        'portal_west': u_west, 'portal_east': u_east, 'length': u_east - u_west,
        'mountain_from': float(us[covered[0]]), 'mountain_to': float(us[covered[-1]]),
        'rock_least': float(margin[run].min()),
        'rock_most': float((over[run] - roof(ww[run], spec)).max()),
        'surface_least_over_floor': float(over[run].min()),
        'summit': float(h.max()),
    }


def _hull(points, quads, parts):
    """A convex solid from its corner points and quads: triangles wound to
    look outward, each with its quad's part."""
    points = np.asarray(points, dtype=np.float64)
    middle = points.mean(axis=0)
    tris, tags = [], []
    for quad, part in zip(quads, parts):
        a, b, c, d = quad
        n = np.cross(points[b] - points[a], points[c] - points[a])
        if n @ (points[a] - middle) < 0:
            a, b, c, d = d, c, b, a
        tris += [(a, b, c), (a, c, d)]
        tags += [part, part]
    return points, np.array(tris), np.array(tags)


def cutters(where, spec, depth=3.0):
    """The three solids taken out of the mountain, each (points x y z,
    triangles, part a triangle): the west cutting, the east cutting, the
    bore. They reach `depth` under the floor, deeper than the mountain's
    own solid, so none of their undersides lies in its."""
    axis, side, origin = (np.array(where[k]) for k in ('axis', 'side', 'origin'))

    def at(u, y, w):
        p = origin + axis * u + side * w
        return [p[0], y, p[1]]

    top = where['summit'] + 20.0
    tan_cut = np.tan(np.radians(spec['cut_slope']))
    lean = 1.0 / np.tan(np.radians(spec['headwall_slope']))
    floor_half = spec['half_width'] + spec['shoulder']
    low_half, high_half = floor_half - depth / tan_cut, floor_half + top / tan_cut
    out = []
    for foot, inward, outer in ((where['portal_west'], 1.0, where['mountain_from'] - 30.0),
                                (where['portal_east'], -1.0, where['mountain_to'] + 30.0)):
        ring = [(-low_half, -depth), (low_half, -depth), (high_half, top), (-high_half, top)]
        pts = [at(outer, y, w) for w, y in ring] + [at(foot + inward * y * lean, y, w) for w, y in ring]
        quads = [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 1, 2, 3), (4, 5, 6, 7)]
        parts = [CUT_FLOOR, CUT_SIDE, CUT_OTHER, CUT_SIDE, CUT_OTHER, HEADWALL]
        out.append(_hull(pts, quads, parts))
    # the bore: its section, the walls' lean carried on under the floor
    b, bs, ys, yc = spec['half_width'], spec['spring_half_width'], spec['spring'], spec['crown']
    low = b + (b - bs) / ys * depth
    n = int(spec['arch_segments'])
    section = [(low, -depth)] + [(bs * np.cos(np.pi * k / n), ys + (yc - ys) * np.sin(np.pi * k / n))
                                 for k in range(n + 1)] + [(-low, -depth)]
    m = len(section)
    u0, u1 = where['portal_west'] - 4.0, where['portal_east'] + 4.0
    rings = max(1, int(round((u1 - u0) / spec['ring'])))
    stations = np.linspace(u0, u1, rings + 1)
    pts = np.array([at(u, y, w) for u in stations for w, y in section])
    middle = pts.mean(axis=0)
    tris, tags = [], []
    for r in range(rings):
        here = pts[r * m:(r + 2) * m].mean(axis=0)
        for k in range(m):
            a, b2, c, d = r * m + k, r * m + (k + 1) % m, (r + 1) * m + (k + 1) % m, (r + 1) * m + k
            nrm = np.cross(pts[b2] - pts[a], pts[c] - pts[a])
            part = CUT_FLOOR if k == m - 1 else BORE
            quad = (a, b2, c, d) if nrm @ (pts[a] - here) >= 0 else (d, c, b2, a)
            tris += [(quad[0], quad[1], quad[2]), (quad[0], quad[2], quad[3])]
            tags += [part, part]
    for base in (0, rings * m):
        for k in range(1, m - 1):
            a, b2, c = base, base + k, base + k + 1
            nrm = np.cross(pts[b2] - pts[a], pts[c] - pts[a])
            tri = (a, b2, c) if nrm @ (pts[a] - middle) >= 0 else (a, c, b2)
            tris.append(tri)
            tags.append(CUT_OTHER)
    out.append((pts, np.array(tris), np.array(tags)))
    return out


def solid(points, heights, simplices, depth=2.0):
    """The mountain's mesh closed underneath: its surface, a wall from its
    border down to `depth` under the floor, and a flat underside. Returns
    (points x y z, triangles, part a triangle)."""
    n = len(points)
    top = np.stack([points[:, 0], heights, points[:, 1]], axis=1)
    under = np.stack([points[:, 0], np.full(n, -depth), points[:, 1]], axis=1)
    edges = np.concatenate([simplices[:, [0, 1]], simplices[:, [1, 2]], simplices[:, [2, 0]]])
    key = np.sort(edges, axis=1)
    _, first, counts = np.unique(key, axis=0, return_index=True, return_counts=True)
    border = edges[first[counts == 1]]  # as its one triangle walks it
    a, b = border[:, 0], border[:, 1]
    # the surface looks up; walked a to b the inside is on the one side, and
    # the wall (b, a, a under) looks out to the other
    wall = np.concatenate([np.stack([b, a, a + n], axis=1), np.stack([b, a + n, b + n], axis=1)])
    below = simplices[:, [0, 2, 1]] + n
    tris = np.concatenate([simplices, wall, below])
    tags = np.concatenate([np.full(len(simplices), TOP), np.full(len(wall) + len(below), UNDER)])
    return np.concatenate([top, under]), tris, tags


def cut(points, heights, simplices, where, spec, keep=None):
    """The mountain's mesh with the bore and its cuttings taken out of it:
    (vertices x y z, triangles, part a triangle, a report), nothing under
    the floor, on the whole centimetre and in `tidy`'s order. `keep`: a
    folder for the files handed to Blender and its log."""
    work = Path(keep) if keep else Path(tempfile.mkdtemp(prefix='bore-'))
    work.mkdir(parents=True, exist_ok=True)
    mountain = solid(points, heights, simplices)
    tools = cutters(where, spec)
    arrays = {'mountain_v': mountain[0], 'mountain_f': mountain[1], 'mountain_p': mountain[2], 'cutters': len(tools)}
    for k, (v, f, p) in enumerate(tools):
        arrays[f'cut{k}_v'], arrays[f'cut{k}_f'], arrays[f'cut{k}_p'] = v, f, p
    np.savez(work / 'in.npz', **arrays)
    script = Path(__file__).resolve().parent / 'bore_blender.py'
    log = work / 'blender.log'
    with log.open('w', encoding='utf-8') as out:
        subprocess.run([BLENDER, '-b', '--factory-startup', '-t', '2', '--python', str(script), '--',
                        str(work / 'in.npz'), str(work / 'out.npz')], stdout=out, stderr=subprocess.STDOUT,
                       timeout=3600, check=False)
    text = log.read_text(encoding='utf-8', errors='replace')
    # Blender exits 0 when a script raises
    if 'Traceback' in text or not (work / 'out.npz').exists() or 'bore_blender: done' not in text:
        sys.stdout.write(text[-3000:])
        raise RuntimeError(f'the bore\'s cut failed in Blender; its log is {log}')
    z = np.load(work / 'out.npz')
    report = json.loads(str(z['report']))
    if report['open_edges_off_the_floor'] or report['edges_of_three_faces']:
        raise RuntimeError(f'the bore\'s cut is not closed over the floor: {report}')
    v, f, p, tidied = tidy(z['v'].astype(np.float64), z['f'].astype(np.int64), z['p'].astype(np.int64))
    report.update(tidied)
    return v, f, p, report


def tidy(v, f, p):
    """The cut's mesh on the whole centimetre and in one order whatever
    order Blender wrote it in: the vertices welded where they round to one
    place and sorted, the triangles without area dropped, each begun at
    its lowest index and sorted by part and corners. Only the mountain's
    surface, the cuttings' sides, the headwalls and the bore are kept."""
    cm = np.round(v * 100.0).astype(np.int64)
    uniq, inverse = np.unique(cm, axis=0, return_inverse=True)
    f = inverse.reshape(-1)[f]
    wanted = np.isin(p, list(NAMES))
    c = uniq[f].astype(np.float64)
    area = np.linalg.norm(np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]), axis=1)
    whole = (f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2]) & (area > 0.0)
    report = {'triangles_of_other_parts_dropped': int((~wanted).sum()),
              'triangles_without_area_dropped': int((wanted & ~whole).sum())}
    f, p = f[wanted & whole], p[wanted & whole]
    used = np.unique(f)
    remap = np.full(len(uniq), -1)
    remap[used] = np.arange(len(used))
    f = remap[f]
    first = np.argmin(f, axis=1)
    f = np.stack([f[np.arange(len(f)), (first + k) % 3] for k in range(3)], axis=1)
    order = np.lexsort((f[:, 2], f[:, 1], f[:, 0], p))
    f, p = f[order], p[order]
    report.update({'vertices': int(len(used)), 'triangles': int(len(f)),
                   'triangles_by_part': {NAMES[k]: int((p == k).sum()) for k in NAMES}})
    return uniq[used] / 100.0, f, p, report


def shaded(v, f, p, top_normals):
    """The cut's mesh with a vertex for each side of a crease: the
    mountain's surface keeps one vertex a corner and the normal
    `top_normals(points x z)` gives it; each other part (the cuttings'
    sides, the headwalls, the bore) has its own copies, with the mean of
    its own faces' normals by area. Returns (vertices, normals, triangles,
    part a vertex)."""
    key = f * 8 + p[:, None]
    uniq, inverse = np.unique(key.reshape(-1), return_inverse=True)
    f2 = inverse.reshape(-1, 3)
    v2 = v[uniq // 8]
    part = uniq % 8
    nrm = np.zeros_like(v2)
    c = v2[f2]
    face = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
    for k in range(3):
        np.add.at(nrm, f2[:, k], face)
    length = np.linalg.norm(nrm, axis=1, keepdims=True)
    nrm = np.where(length > 1e-12, nrm / np.maximum(length, 1e-12), [0.0, 1.0, 0.0])
    top = part == TOP
    nrm[top] = top_normals(v2[top][:, [0, 2]])
    return v2, nrm, f2, part


def skirt(v, nrm, f, plinth):
    """A wall straight down from every open edge on the floor to `plinth`
    under it, looking the way the face over it looks: the outline's, as
    the synthesis always closes a foot, and the same under the bore's
    walls and the cuttings' sides. Returns (vertices, normals, the wall's
    triangles, for each the triangle over it)."""
    edges = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    owner = np.tile(np.arange(len(f)), 3)
    third = np.concatenate([f[:, 2], f[:, 0], f[:, 1]])
    key = np.sort(edges, axis=1)
    _, first, counts = np.unique(key, axis=0, return_index=True, return_counts=True)
    loose = first[counts == 1]
    loose = loose[(v[edges[loose]][:, :, 1] == 0.0).all(axis=1)]
    a, b, over = edges[loose, 0], edges[loose, 1], owner[loose]
    c = v[f[over]]
    face = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
    out = face[:, [0, 2]].copy()
    flat = np.linalg.norm(out, axis=1) < 1e-6 * np.maximum(np.linalg.norm(face, axis=1), 1e-12)
    # a level face says nothing of its side: away from its third corner then
    mid = (v[a] + v[b])[:, [0, 2]] / 2.0
    out[flat] = (mid - v[third[loose]][:, [0, 2]])[flat]
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)
    border = np.unique(np.concatenate([a, b]))
    low_of = np.full(len(v), -1)
    low_of[border] = len(v) + np.arange(len(border))
    point_out = np.zeros((len(v), 2))
    np.add.at(point_out, a, out)
    np.add.at(point_out, b, out)
    point_out = point_out[border]
    point_out /= np.maximum(np.linalg.norm(point_out, axis=1, keepdims=True), 1e-12)
    low = v[border] - np.array([0.0, plinth, 0.0])
    low_n = np.stack([point_out[:, 0], np.zeros(len(border)), point_out[:, 1]], axis=1)
    along = (v[b] - v[a])[:, [0, 2]]
    # (a, b, low b) looks along (along z, -along x); turned where outward is the other way
    looks = np.stack([along[:, 1], -along[:, 0]], axis=1)
    t1 = np.stack([a, b, low_of[b]], axis=1)
    t2 = np.stack([a, low_of[b], low_of[a]], axis=1)
    flip = (looks * out).sum(axis=1) < 0
    t1[flip] = t1[flip][:, [0, 2, 1]]
    t2[flip] = t2[flip][:, [0, 2, 1]]
    return (np.concatenate([v, low]), np.concatenate([nrm, low_n]), np.concatenate([t1, t2]),
            np.concatenate([over, over]))
