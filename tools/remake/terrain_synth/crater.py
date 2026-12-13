"""A crater made anew from the original's measures.

The original is a rim (an octagonal ring from the floor up to a crest) and a
bowl (from the crest back down to the floor, or to a point). Read round its
middle it gives four curves of the bearing: where the outer slope meets the
floor, where the crest stands and how high, and where the bowl meets the
floor again. The new crater keeps those as loose measures and draws a round
one: a soft apron rising to a rounded crest, a bowl inside, the rim's height
and line wandering a little so it is no lathe's work.
"""
import numpy as np

from . import field as F

DEFAULTS = {
    # how many harmonics of the original's curves are kept (0: a circle)
    'keep_harmonics': 2,
    # the outline may leave the original's by this (metres)
    'outline_outside': -1.0,
    # wander of the outline, the crest line and the crest height (shares)
    'outline_wander': 0.025,
    'crest_wander': 0.05,
    'height_wander': 0.16,
    # the crest's height against the original's mean
    'height': 1.0,
    # the profile: outer apron and inner wall exponents (1: a plain ease)
    'apron_power': 1.25,
    'wall_power': 1.0,
    # the inner wall's least width, in crest heights (2: about 27 degrees
    # on average, 40 at its steepest)
    'wall_run': 2.2,
    # a notch in the rim: (depth share, width degrees) or None
    'breach': None,
    # terraces on the inner wall (count, strength)
    'terraces': 0,
    'terrace_strength': 0.0,
    # surface unevenness as a share of the crest height, and its size
    'rough_amp': 0.07,
    'rough_wavelength': 45.0,
    # rain and scree
    'drops_per_node': 0.0,
    'scree_slope': 34.0,
    # a low mound in the middle of a bowl (share of the crest height)
    'central_peak': 0.0,
    # a bowl that goes down to a point may go under the floor, as deep as the
    # original's own lowest ground and no deeper (lut1scn1's big rings, 4 m
    # under their floor, Mechs standing in them); False: the bowl's point
    # lies on the floor
    'pit': False,
}

BEARINGS = 1440


def measure(h0, m0, grid, centre):
    """The original's four curves round `centre`: (outer, crest radius,
    crest height, inner), each BEARINGS long, metres."""
    cell = grid.cell
    reach = float(np.hypot(grid.nx, grid.nz) * cell)
    radii = np.arange(0.0, reach, cell * 0.5)
    theta = np.arange(BEARINGS) * (2 * np.pi / BEARINGS)
    x = centre[0] + np.outer(np.cos(theta), radii)
    z = centre[1] + np.outer(np.sin(theta), radii)
    inside = grid.sample(m0.astype(np.float64), x, z) > 0.5
    height = np.where(inside, grid.sample(np.where(m0, h0, 0.0), x, z), 0.0)
    outer = np.array([radii[np.nonzero(row)[0][-1]] if row.any() else 0.0 for row in inside])
    inner = np.array([radii[np.nonzero(row)[0][0]] if row.any() else 0.0 for row in inside])
    top = height.argmax(axis=1)
    return outer, radii[top], height.max(axis=1), inner


def _low(curve, harmonics):
    spec = np.fft.rfft(curve)
    spec[harmonics + 1:] = 0
    return np.fft.irfft(spec, len(curve))


def _ring_noise(theta, seed, lobes, octaves=3):
    """Noise round a ring, periodic, in about [-1, 1]."""
    return F.fbm(np.cos(theta) * lobes, np.sin(theta) * lobes, seed, 1.0, octaves)


def synthesise(h0, m0, grid, centre, seed_text, params=None, keep=None):
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    seed = F.seed_of(seed_text, 'crater')
    outer0, crest0, height0, inner0 = measure(h0, m0, grid, centre)
    # the pit: how far under the floor the original's bowl goes (0: none)
    low = min(float(np.where(m0, h0, 0.0).min()), 0.0) if p['pit'] else 0.0
    theta = np.arange(BEARINGS) * (2 * np.pi / BEARINGS)
    k = p['keep_harmonics']

    # the new curves
    outer = _low(outer0, k)
    crest = _low(crest0, k)
    inner = _low(inner0, k)
    cone = float(inner0.mean()) < 2.0 * cell
    scale = float(outer0.mean())
    outer = outer * (1.0 + p['outline_wander'] * _ring_noise(theta, seed + 1, 1.3))
    # the outline stays inside the original's (plus what it may leave by)
    slack = (outer0 + p['outline_outside']) - outer
    outer = outer + min(0.0, float(slack.min()))
    crest = crest * (1.0 + p['crest_wander'] * _ring_noise(theta, seed + 2, 1.6))
    if cone:
        inner = np.zeros_like(inner)
    else:
        inner = inner * (1.0 + p['outline_wander'] * _ring_noise(theta, seed + 3, 1.3))
        slack = inner - (inner0 - p['outline_outside'])
        inner = inner - min(0.0, float(slack.min()))
    # the wall between the crest and the bowl's floor is at least
    # `wall_run` times the crest's height wide, the crest moved outward to
    # make the room (the original's is often a wall a Mech cannot walk)
    width = np.maximum(crest - inner, p['wall_run'] * float(height0.mean()) * p['height'])
    crest = inner + width
    crest = np.clip(crest, inner + 0.15 * (outer - inner), outer - 0.30 * (outer - inner))
    top = float(height0.mean()) * p['height'] * (1.0 + p['height_wander'] * _ring_noise(theta, seed + 4, 1.1))
    if p['breach']:
        depth, width = p['breach']
        at = 2 * np.pi * (F.seed_of(seed_text, 'breach') / 4294967296.0)
        gap = np.angle(np.exp(1j * (theta - at)))
        top = top * (1.0 - depth * np.exp(-(gap / np.radians(width)) ** 2))

    # each node by bearing and distance
    x, z = grid.xz()
    dx, dz = x - centre[0], z - centre[1]
    r = np.hypot(dx, dz)
    b = (np.arctan2(dz, dx) % (2 * np.pi)) * (BEARINGS / (2 * np.pi))
    b0 = np.floor(b).astype(int) % BEARINGS
    b1 = (b0 + 1) % BEARINGS
    w = b - np.floor(b)

    def at_bearing(curve):
        return curve[b0] * (1 - w) + curve[b1] * w

    ro, rc, ri, hc = at_bearing(outer), at_bearing(crest), at_bearing(inner), at_bearing(top)
    apron = np.clip((ro - r) / np.maximum(ro - rc, 1e-6), 0.0, 1.0)
    wall = np.clip((r - ri) / np.maximum(rc - ri, 1e-6), 0.0, 1.0)
    f_apron = F.smootherstep(0.0, 1.0, apron) ** p['apron_power']
    s = wall
    if p['terraces']:
        n = p['terraces']
        stepped = (np.floor(s * n) + F.smoothstep(0.35, 0.95, s * n - np.floor(s * n))) / n
        s = s + p['terrace_strength'] * (stepped - s)
    f_wall = F.smoothstep(0.0, 1.0, s) ** p['wall_power']
    h = hc * np.where(r >= rc, f_apron, f_wall)
    if low < 0.0 and cone:
        # the wall runs on down past the floor to the pit's point
        h = np.where(r >= rc, h, low + (hc - low) * f_wall)
    if p['central_peak'] > 0 and cone:
        h = h + hc * p['central_peak'] * np.exp(-(r / np.maximum(0.22 * rc, 1e-6)) ** 2)
    m1 = (r < ro) & (r > ri) if not cone else (r < ro)
    fixed = ~m1

    # unevenness, strongest on the rim
    rough = F.fbm(x, z, seed + 5, p['rough_wavelength'], 4)
    h = h * (1.0 + p['rough_amp'] * 2.2 * rough * F.smoothstep(0.0, 0.5, h / np.maximum(hc, 1e-6)))
    h = np.where(fixed, 0.0, np.maximum(h, low))
    if p['drops_per_node'] > 0:
        rel = h / max(float(h.max()), 1e-6)
        h = F.water_erosion(h, fixed, cell, seed + 6, int(p['drops_per_node'] * m1.sum()),
                            start_weight=rel + 0.1, lifetime=50, radius=2.0)
    h = F.scree_erosion(h, fixed, p['scree_slope'], cell, rounds=60)
    if keep is not None:
        # a structure's pad: the original's surface under it
        m1 = m1 | ((keep > 0) & m0)
        fixed = ~m1
        h = h * (1.0 - keep) + np.where(m0, h0, 0.0) * keep
    m1 = m1 & (F.distance_inside(m0, cell) >= max(1.0, 2.0 * cell))
    fixed = ~m1
    d = F.distance_inside(m1, cell)
    edge = F.smoothstep(0.0, min(2.0, 4.0 * cell), d)
    h = np.where(fixed, 0.0, np.maximum(h, low)) * (edge if keep is None else np.maximum(edge, keep))

    slope = F.slope_degrees(h, cell)
    report = {
        'cone': cone,
        'across_original_m': float(2 * outer0.mean()),
        'across_m': float(2 * outer.mean()),
        'outside_original_m': float(F.distance_outside(m0, cell)[m1].max()) if m1.any() else 0.0,
        'crest_original_m': float(height0.mean()),
        'crest_original_max_m': float(height0.max()),
        'crest_m': float(h.max()),
        'crest_radius_m': float(crest.mean()),
        **({'pit_original_m': low, 'pit_m': float(h.min())} if p['pit'] else {}),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'params': p,
    }
    return h, m1, report
