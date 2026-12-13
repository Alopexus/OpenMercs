"""A way up made for a sheet that has none.

wol1scn1's four slabs (`TLAWOLMA` to `MD`) are level tops 19 m up with a
wall of 85 degrees all round: nothing on feet reaches a top, and markers and
spawns stand on three of them. The owner chose "a rock table with one made
ramp, so a Mech can walk up and down".

The butte kind (`butte.py`) makes its ramp of the original's own gentle
ground joined to the floor, and these originals have none. So the way up is
cut into the original's heights before the kind reads them: a draw from the
outline into the slab, its floor rising at a walked slope from the floor to
the top, its sides steep. The kind then finds gentle ground joined to the
floor, lays its ramp on it and stands its cliffs and talus round it, as it
does for a ramp the original had.

The draw lies wholly inside the footprint (a sheet made anew never leaves
it), so it takes ground from the top; it keeps clear of every marker, spawn
and held structure, turning its bearing a step at a time until it is.
"""
import numpy as np

DEFAULTS = {
    # where the mouth lies: the bearing from the footprint's middle, degrees
    # in the model's plan (0 along +x, 90 along +z)
    'bearing': 0.0,
    # the floor's slope (degrees) and where it starts in from the outline
    'slope': 15.0,
    'start': 3.0,
    # the floor's width at its head (metres), wider at the mouth by `flare`
    # of itself
    'width': 34.0,
    'flare': 0.5,
    # the draw's line bows sideways by this (metres) at its middle
    'bend': 9.0,
    # the sides' slope in the heights handed on (degrees): steep, so the kind
    # reads them as wall
    'side': 72.0,
    # how near the floor's edge a marker, spawn or held structure may stand
    # (metres), and the bearing's step and reach when one is nearer (degrees)
    'clear': 16.0,
    'turn_step': 5.0,
    'turn_most': 90.0,
}


def _frame(m0, grid, bearing):
    """The mouth on the outline along the bearing from the footprint's
    middle, and the unit vectors along the bearing and across it."""
    x, z = grid.xz()
    mid = np.array([float(x[m0].mean()), float(z[m0].mean())])
    a = np.radians(bearing)
    u = np.array([np.cos(a), np.sin(a)])
    v = np.array([-u[1], u[0]])
    along = (x - mid[0]) * u[0] + (z - mid[1]) * u[1]
    across = (x - mid[0]) * v[0] + (z - mid[1]) * v[1]
    on_line = m0 & (np.abs(across) <= grid.cell)
    if not on_line.any():
        raise ValueError('the ramp: the bearing leaves the footprint at once')
    reach = float(along[on_line].max())
    return mid + u * reach, u, v


def _field(x, z, mouth, u, v, p, top):
    """The draw's floor and sides over the plan: its height, and how far in
    from the mouth (s) and off its bowed line (t) each node lies."""
    s = (mouth[0] - x) * u[0] + (mouth[1] - z) * u[1]
    t = (x - mouth[0]) * v[0] + (z - mouth[1]) * v[1]
    length = top / np.tan(np.radians(p['slope'])) + p['start']
    f = np.clip(s / length, 0.0, 1.0)
    t = t - p['bend'] * np.sin(np.pi * f)
    floor = np.clip((s - p['start']) * np.tan(np.radians(p['slope'])), 0.0, top)
    half = 0.5 * p['width'] * (1.0 + p['flare'] * (1.0 - f))
    draw = floor + np.maximum(np.abs(t) - half, 0.0) * np.tan(np.radians(p['side']))
    return draw, s, t, half, length


def cut(h0, m0, grid, spec, avoid=None):
    """`h0`, `m0`: the original's heights and footprint on `grid`. `spec`: the
    group's `ramp` (see DEFAULTS). `avoid`: (n, 2) model points (x, z) the
    draw keeps `clear` metres from. Returns (heights with the draw cut,
    report)."""
    p = dict(DEFAULTS)
    p.update(spec or {})
    x, z = grid.xz()
    top = float(h0[m0].max())
    pts = np.zeros((0, 2)) if avoid is None or not len(avoid) else np.asarray(avoid, dtype=np.float64)[:, :2]
    turns = [0.0]
    k = 1
    while k * p['turn_step'] <= p['turn_most'] + 1e-9:
        turns += [k * p['turn_step'], -k * p['turn_step']]
        k += 1
    for turn in turns:
        bearing = p['bearing'] + turn
        mouth, u, v = _frame(m0, grid, bearing)
        draw, s, t, half, length = _field(x, z, mouth, u, v, p, top)
        if len(pts):
            _, ps, pt, phalf, _ = _field(pts[:, 0], pts[:, 1], mouth, u, v, p, top)
            near = (ps > -p['clear']) & (ps < length + p['clear']) & (np.abs(pt) < phalf + p['clear'])
            if near.any():
                continue
        out = np.where(m0, np.minimum(h0, draw), h0)
        floor = m0 & (np.abs(t) <= half) & (s >= 0.0) & (s <= length)
        report = {
            'bearing_deg': float(bearing),
            'turned_deg': float(turn),
            'mouth_m': [float(mouth[0]), float(mouth[1])],
            'length_m': float(length),
            'slope_deg': float(p['slope']),
            'floor_m2': float(floor.sum() * grid.cell * grid.cell),
            'cut_m3': float((h0 - out)[m0].sum() * grid.cell * grid.cell),
        }
        return out, report
    raise ValueError(f"the ramp: no bearing within {p['turn_most']} degrees of {p['bearing']} keeps "
                     f"{p['clear']} m clear of every marker and structure")
