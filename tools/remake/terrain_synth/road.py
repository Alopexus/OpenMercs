"""A road that is part of a sheet's own mesh (a group's `road`, off unless it names one: iva3scn1 and iva5scn1's
TL1IVAME and TL1IVAMF carry theirs in a second image, ASPHALTI, 33 and 34 of the original's triangles).

The original's faces of the named image are the road: their plan is the band, their planes its ground. Inside
the band the field is the original's own plane (level on a plateau, a straight descent down a ramp, flat on the
floor), and outside it the ground eases from the original's back into the kind's over `shoulder` metres (no step
at the band's edge, none of the kind's relief inside it; where a kind's wall or rim meets the band, the band
wins). Every edge of the road's triangles is held as an edge of the mesh (`kept`: `mesh.triangulate`), so no
triangle straddles the road's edge and each lies in one of the original's road triangles. The package then
writes the faces inside the band in a second primitive on the road's own material, with the original's mapping
carried over (`package.write`'s `road`): the carve's form (one node, a primitive a material).
"""
import numpy as np
from scipy import ndimage

from . import blocks as B
from . import field as F

DEFAULTS = {'shoulder': 8.0, 'slope': 34.0}


def faces_of(export, poly, image):
    """The original's faces of `image` (a material whose extras' `cel` is that name) in the sheet's model frame:
    (triangles (n, 3, 3) metres x, y, z; their corners' UVs (n, 3, 2), as the export writes them; the material's
    extras). No face: (empty, empty, None)."""
    doc, blob = B.read_glb(export.path(poly))
    tris, uvs, extras = [], [], None
    for node in doc['nodes']:
        if 'mesh' not in node or node.get('extras', {}).get('drawn') is not True:
            continue
        for prim in doc['meshes'][node['mesh']]['primitives']:
            if prim.get('material') is None:
                continue
            mat = doc['materials'][prim['material']]
            if mat.get('extras', {}).get('cel') != image:
                continue
            p = B.accessor(doc, blob, prim['attributes']['POSITION']).astype(np.float64) * B.UNITS
            uv = B.accessor(doc, blob, prim['attributes']['TEXCOORD_0']).astype(np.float64)
            ix = B.accessor(doc, blob, prim['indices']).reshape(-1, 3)
            tris.append(p[ix])
            uvs.append(uv[ix])
            extras = mat['extras']
    if not tris:
        return np.zeros((0, 3, 3)), np.zeros((0, 3, 2)), None
    return np.concatenate(tris), np.concatenate(uvs), extras


def edges_of(tris):
    """Every edge of `tris` once, as (k, 2, 3) rows of (x, z, height), in a fixed order (sorted by their ends
    rounded to the centimetre)."""
    e = tris[:, [[0, 1], [1, 2], [2, 0]]].reshape(-1, 2, 3)[:, :, [0, 2, 1]]
    key = np.round(e * 100.0).astype(np.int64)
    # each edge's ends in order (the lower end first, by x then z), then the unique rows
    first = (key[:, 0, 0] < key[:, 1, 0]) | ((key[:, 0, 0] == key[:, 1, 0]) & (key[:, 0, 1] <= key[:, 1, 1]))
    e = np.where(first[:, None, None], e, e[:, ::-1])
    key = np.round(e * 100.0).astype(np.int64).reshape(len(e), -1)
    _, keep = np.unique(key, axis=0, return_index=True)
    return e[np.sort(keep)]


def creases(tris, edges, side=0.05, tolerance=1e-6):
    """Which of `edges` (k, 2, 3: x, z, height) the mesh must keep: the band's edge (no road triangle on one
    side, `side` metres off its middle) and every crease (the road triangles on its two sides in different
    planes: where the plateau's level meets a descent, the descent the floor). An edge between two triangles of
    one plane (a quad's diagonal; two quads end to end) divides nothing, and is left to the mesh."""
    a, b = edges[:, 0, :2], edges[:, 1, :2]
    mid = (a + b) / 2.0
    across = np.stack([a[:, 1] - b[:, 1], b[:, 0] - a[:, 0]], axis=1)
    across /= np.maximum(np.hypot(*across.T), 1e-12)[:, None]
    one, _ = owner_of(tris, mid + side * across)
    two, _ = owner_of(tris, mid - side * across)
    n = np.cross(tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0])
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    n *= np.sign(n[:, 1:2])
    off = np.einsum('ij,ij->i', n, tris[:, 0])
    same = (one >= 0) & (two >= 0)
    same[same] = ((np.abs(n[one[same]] - n[two[same]]).max(axis=1) < tolerance)
                  & (np.abs(off[one[same]] - off[two[same]]) < 1e-4))
    return ~same


def owner_of(tris, xz, eps=1e-6):
    """Which of `tris` (n, 3, 3: x, y, z) holds each point `xz` (m, 2) in plan, by its barycentric weights
    (within `eps`), and those weights: (index, -1 for none; weights (m, 3))."""
    out = np.full(len(xz), -1)
    bary = np.zeros((len(xz), 3))
    for k, t in enumerate(tris):
        a, b, c = t[0, [0, 2]], t[1, [0, 2]], t[2, [0, 2]]
        lo, hi = np.minimum(np.minimum(a, b), c) - 0.01, np.maximum(np.maximum(a, b), c) + 0.01
        near = np.nonzero((out < 0) & (xz[:, 0] >= lo[0]) & (xz[:, 0] <= hi[0])
                          & (xz[:, 1] >= lo[1]) & (xz[:, 1] <= hi[1]))[0]
        if not len(near):
            continue
        v0, v1, q = b - a, c - a, xz[near] - a
        det = v0[0] * v1[1] - v0[1] * v1[0]
        if abs(det) < 1e-12:
            continue
        w1 = (q[:, 0] * v1[1] - q[:, 1] * v1[0]) / det
        w2 = (v0[0] * q[:, 1] - v0[1] * q[:, 0]) / det
        w0 = 1.0 - w1 - w2
        hit = (w0 >= -eps) & (w1 >= -eps) & (w2 >= -eps)
        out[near[hit]] = k
        bary[near[hit]] = np.stack([w0[hit], w1[hit], w2[hit]], axis=1)
    return out, bary


def band_of(spec, group, offs, export, floor_ref, height_scale=None):
    """The group's road band in its own frame: the original's faces of `spec['image']` over every sheet of the
    group that has them, moved by each sheet's offset, heights over `floor_ref`. Returns {'tris': (n, 3, 3),
    'edges': (k, 2, 3) x, z, height, 'image', 'per_sheet': faces a sheet}."""
    image = spec['image']
    pieces, per = [], {}
    for poly, off in zip(group, offs):
        t, _, _ = faces_of(export, poly, image)
        per[poly] = int(len(t))
        if not len(t):
            continue
        t = t.copy()
        if height_scale:
            raise ValueError(f'{group[0]}: a road on a sheet built at a scale is not made')
        t[:, :, 0] += off[0]
        t[:, :, 2] += off[1]
        t[:, :, 1] -= floor_ref
        pieces.append(t)
    if not pieces:
        raise ValueError(f'{group[0]}: road: no sheet of the group has a face of {image}')
    tris = np.concatenate(pieces)
    edges = edges_of(tris)
    return {'tris': tris, 'edges': edges[creases(tris, edges)], 'image': image, 'per_sheet': per}


def held(h, m1, grid, spec, every, band):
    """The field with the road's band held (a group's `road`): inside the band the original's road planes, and
    over `shoulder` metres outside it the original's ground easing into the kind's `h`, and no side off the band
    steeper than `slope` degrees but where the original's own is. `every`: the group's
    original triangles, heights over the floor. Returns (field, footprint, report): the footprint the kind's
    `m1` with the band and its shoulder added where the original's is."""
    shoulder = float(spec.get('shoulder', DEFAULTS['shoulder']))
    hb, mb = F.rasterise(band['tris'], grid)
    h0, m0 = F.rasterise(every, grid)
    ground0 = np.where(m0, np.maximum(h0, 0.0), 0.0)
    d = ndimage.distance_transform_edt(~mb) * grid.cell
    w = 1.0 - F.smootherstep(0.0, shoulder, d)
    out = np.where(mb, hb, h * (1.0 - w) + ground0 * w)
    # and no side steeper than `slope` degrees off the band's edge (a kind's ground metres under the road beside
    # a descent across a ramp's face, iva3's E ramp 2: the road would stand on a causeway): the kind's ground
    # raised toward the band no higher than the original's, cut toward it no lower than the original's
    slope = spec.get('slope', DEFAULTS['slope'])
    if slope:
        _, (jj, ii) = ndimage.distance_transform_edt(~mb, return_indices=True)
        edge = hb[jj, ii]
        rise = d * np.tan(np.radians(float(slope)))
        out = np.where(mb, hb, np.clip(out, np.minimum(edge - rise, ground0), np.maximum(edge + rise, ground0)))
    # the band and its shoulder are the sheet's wherever the original's footprint is (a kind's outline drawn in
    # off the floor, iva3's E ramp 2 at the descent's foot, would cut the road's lowest metres to the floor)
    # (a cell in from the original's edge: the outline is drawn half a cell round the nodes it holds; `inside`
    # metres in where a group names it, iva5scn1's TL1IVAMF at a 1.5 m cell: the road's tail on the floor, a strip
    # of the original's 26.6 m wide, drew its outline's corner 0.55 m past the original's edge from a cell in)
    inside = float(spec['inside']) if spec.get('inside') is not None else grid.cell
    m_out = m1 | ((F.distance_inside(m0, grid.cell) > inside) & (d < shoulder))
    out = np.where(m_out, out, h)
    inside = mb & m_out
    return out, m_out, {'image': band['image'], 'faces_a_sheet': band['per_sheet'], 'shoulder_m': shoulder,
                 'band_nodes': int(inside.sum()), 'band_m2': float(inside.sum() * grid.cell ** 2),
                 'kind_moved_in_band_most_m': float(np.abs(hb - h)[inside].max()) if inside.any() else 0.0,
                 'edges_kept': int(len(band['edges'])), 'footprint_added_m2': float((m_out & ~m1).sum() * grid.cell ** 2)}


def faces_in(tris, xz):
    """Which triangles (by their middles' plan `xz`) lie in the road: the original's road triangle holding the
    middle, -1 for none."""
    owner, _ = owner_of(tris, xz)
    return owner


def corner_uvs(tris, uvs, owner, corners_xz):
    """The original's mapping at each corner of the road's faces: (m, 3, 2) for faces whose `owner` is the
    original's road triangle holding them, corners (m, 3, 2) plan x, z: the owner's corner UVs by the corner's
    barycentric weights in it (a corner on its edge or end takes that edge's or end's)."""
    out = np.zeros(corners_xz.shape[:2] + (2,))
    for c in range(3):
        q = corners_xz[:, c]
        t = tris[owner]
        a, b, cc = t[:, 0, [0, 2]], t[:, 1, [0, 2]], t[:, 2, [0, 2]]
        v0, v1, r = b - a, cc - a, q - a
        det = v0[:, 0] * v1[:, 1] - v0[:, 1] * v1[:, 0]
        w1 = (r[:, 0] * v1[:, 1] - r[:, 1] * v1[:, 0]) / det
        w2 = (v0[:, 0] * r[:, 1] - v0[:, 1] * r[:, 0]) / det
        w0 = 1.0 - w1 - w2
        u = uvs[owner]
        out[:, c] = w0[:, None] * u[:, 0] + w1[:, None] * u[:, 1] + w2[:, None] * u[:, 2]
    return out


def split(positions_cm, triangles, tris, uvs, fill=None):
    """A sheet's triangles split into the ground's and the road's (`package.write`'s `road`): the road's are those
    with area in plan whose middle lies in one of the original's road triangles `tris` (the sheet's own model
    frame, metres), their corners mapped by the original's UVs `uvs`. Returns (ground rows, road rows, the road
    faces' corner UVs (m, 3, 2)).

    `fill` (metres; off unless a group's `road` names it): the road's own gaps. A triangle no road triangle holds
    that is thin (its height over its longest edge at most `fill`) and has every corner on a road triangle is the
    road too, its corners mapped from the nearest road triangle's plane of UVs (iva3scn1's TL1IVAMF, the
    original's 0.69 m crack between two road strips: the seat's `close` fills it in the mesh, and as ground it
    drew the floor's image in a stripe across the asphalt)."""
    p = np.asarray(positions_cm, dtype=np.float64)[:, [0, 2]] / 100.0
    t = np.asarray(triangles).reshape(-1, 3)
    corners = p[t]
    plan = np.abs((corners[:, 1, 0] - corners[:, 0, 0]) * (corners[:, 2, 1] - corners[:, 0, 1])
                  - (corners[:, 1, 1] - corners[:, 0, 1]) * (corners[:, 2, 0] - corners[:, 0, 0])) / 2.0
    owner = np.full(len(t), -1)
    has = plan > 1e-4
    owner[has] = faces_in(tris, corners[has].mean(axis=1))
    if fill:
        owner = filled(owner, corners, plan, tris, float(fill))
    road = np.nonzero(owner >= 0)[0]
    ground = np.nonzero(owner < 0)[0]
    return ground, road, corner_uvs(tris, uvs, owner[road], corners[road])


def filled(owner, corners, plan, tris, fill, eps=2e-3):
    """`owner` with the thin gaps between road triangles given the road triangle at their first corner (see
    `split`): thin, every corner on a road triangle, and road on both sides of the triangle, its height and 0.1 m
    off its middle across its longest edge (a gap, not a wedge at a road's end or a sliver along its edge)."""
    out = owner.copy()
    edge = corners - np.roll(corners, 1, axis=1)
    length = np.linalg.norm(edge, axis=2)
    which = np.argmax(length, axis=1)
    longest = length[np.arange(len(length)), which]
    thin = (owner < 0) & (plan > 1e-4) & (2.0 * plan / np.maximum(longest, 1e-9) <= fill)
    rows = np.nonzero(thin)[0]
    if not len(rows):
        return out
    held = np.ones(len(rows), dtype=bool)
    first = None
    for c in range(3):
        near = owner_of(tris, corners[rows, c], eps)[0]
        held &= near >= 0
        first = near if first is None else first
    rows, first = rows[held], first[held]
    if not len(rows):
        return out
    along = edge[rows, which[rows]]
    across = np.stack([-along[:, 1], along[:, 0]], axis=1) / np.maximum(np.hypot(*along.T), 1e-9)[:, None]
    middle = corners[rows].mean(axis=1)
    reach = (2.0 * plan[rows] / np.maximum(longest[rows], 1e-9) + 0.1)[:, None]
    both = np.ones(len(rows), dtype=bool)
    for sign in (1.0, -1.0):
        both &= owner_of(tris, middle + sign * reach * across)[0] >= 0
    out[rows[both]] = first[both]
    return out


def hold(h, m1, grid, spec, group, offs, export, floor_ref, every, height_scale=None, spacing=None):
    """`build_group`'s one call for a group's `road` (off unless it names one): the band read from the original
    (`band_of`), the field held (`held`), and the lines the mesh keeps. Returns {'h': the field, 'kept':
    `mesh.triangulate`'s `kept`, 'm1': the footprint, 'report'}."""
    band = band_of(spec, group, offs, export, floor_ref, height_scale)
    out, m_out, report = held(h, m1, grid, spec, every - np.array([0.0, floor_ref, 0.0]), band)
    kept = {'edges': band['edges'], 'step': float(spec.get('step', grid.cell))}
    if spec.get('curve') is None:
        return {'h': out, 'm1': m_out, 'kept': kept, 'report': report}
    # a road's `curve` (off unless it names one: `road_curve.py`): the outline a bit curvier where the ground is
    # level, lines inside it the mesh keeps, the field as held above (no height moves)
    from . import road_curve as RC
    # (the sheet's outline as the mesh will draw it, where the mesh's `spacing` is given: the ridge on the crest of
    # the road as drawn where the outline cuts it)
    from . import mesh as Mesh
    outline = Mesh.outlines(m_out, grid, float(spacing))[0] if spacing is not None else None
    made = RC.make(band, spec['curve'], out, grid, group, outline=outline)
    report['curve'] = made['report']
    # (`first`: the lines without the curve, the mesh's first pass: away from the road the mesh is that one's)
    # (`keep`: the places kept exactly as flown, the bridge's ends and the ramps: `road_curve.kept_places`)
    return {'h': out, 'm1': m_out, 'kept': made['kept'], 'report': report, 'curve': made['curve'], 'first': kept,
            'keep': made['keep']}
