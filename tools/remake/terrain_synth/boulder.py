"""A boulder made anew in the original's footprint: a block of jointed rock.

mcc2scn1's TL1MCCRA (13 m across, 7 m high) and TL1MCCRB (9 m across,
11.8 m high) are faceted lumps of 30 and 22 triangles. The mountain kind
melts a lump this small to a mound (its blurs are tens of metres), and the
pillar kind drapes it: a rock this size reads as rock by its planes, flat
faces where it split along joints meeting at edges the weather has rounded.
So a boulder is built of planes, not blurred from the original:

- **the flanks**: planes round the footprint, one every so many degrees,
  each leaving the floor at the footprint's furthest reach in its own
  direction and leaning in at its own dip; their meeting lines are the
  boulder's edges;
- **the crown**: planes through the original's summit, each falling gently
  away from it in its own direction, so the top is a few broad facets and
  the summit the original's;
- **the edges rounded**: the planes joined by a smooth minimum, an edge's
  radius `edge_round`; the outline kept inside the original's footprint by
  a last steep plane along it;
- **joints**: one or two straight cracks across the block, a groove that
  widens and deepens towards the top, as a boulder that has begun to split;
  and a slab gone from a flank (`spall`), its scar a step;
- **the skin**: a little roughness and shallow scallops where flakes came
  off; rubble at the foot, inside the footprint.

The original gives the footprint, the summit's height and where it stands.
Still one height over each point: no overhang.
"""
import numpy as np

from . import field as F

DEFAULTS = {
    # the outline: the original's footprint blurred by this (metres), cut at
    # half and drawn in by this
    'outline_sigma': 0.6,
    'outline_inset': 0.2,
    # the summit's place: this share of the way from the footprint's middle
    # to the original's summit, and its height a share of the original's
    'summit_pull': 0.7,
    'summit': 1.0,
    # the flanks: this many planes (each turned by up to `flank_jitter` of
    # its share of the circle), their dips (degrees) between these, and each
    # drawn in from the footprint's reach by up to `flank_inset` metres
    'flanks': 7,
    'flank_jitter': 0.35,
    'dip_low': 52.0,
    'dip_high': 74.0,
    'flank_inset': 0.6,
    # shoulders: a second ring of this many planes, turned half a step from
    # the flanks, set back to `shoulder_reach` (a share) of the flank's
    # reach and standing on a step `shoulder_at` (a share of the height,
    # low and high) up, leaning at these dips (degrees): they cut the upper
    # corners into bevels, so faces of different slope meet at an edge
    'shoulders': 0,
    'shoulder_reach': (0.45, 0.75),
    'shoulder_at': (0.3, 0.6),
    'shoulder_dip': (30.0, 50.0),
    # the crown: this many planes through the summit, falling away at these
    # angles (degrees)
    'crowns': 4,
    'crown_low': 12.0,
    'crown_high': 32.0,
    # the outline's own plane, so nothing stands past the footprint
    'outline_dip': 80.0,
    # an edge's radius (metres): the smooth minimum's width
    'edge_round': 0.35,
    # joints: this many cracks, this deep at the top (metres) and this wide
    # (metres, the groove's half-width at the top), none in the lowest
    # `joint_low` share of the height
    'joints': 1,
    'joint_depth': 0.9,
    'joint_width': 0.45,
    'joint_low': 0.25,
    # a slab gone from one flank: its depth (metres) and the share of the
    # height its scar's step stands at
    'spall': 0.7,
    'spall_at': 0.45,
    # the skin: roughness (metres, wavelength) and flake scallops
    'rough_amp': 0.06,
    'rough_wavelength': 0.9,
    'flake_amp': 0.12,
    'flake_wavelength': 2.2,
    # rubble at the foot: lumps this high (metres) in a band this wide
    'rubble_amp': 0.45,
    'rubble_band': 1.4,
    'rubble_wavelength': 1.1,
    # what the AI walks (degrees), for the report
    'walk_limit': 40.0,
}


def _unit(seed, k, salt):
    """A number in [0, 1) from the seed, the plane's index and a salt."""
    return (F.seed_of(f'{seed}/{k}', salt) % 1_000_000) / 1_000_000.0


def _smin(terms, k):
    """The smooth minimum of the fields in `terms` (log-sum-exp, width `k`)."""
    stack = np.stack(terms)
    low = stack.min(axis=0)
    return low - k * np.log(np.exp(-(stack - low) / k).sum(axis=0))


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None):
    """As `mountain.synthesise`: `h0`, `m0` the original's heights and
    footprint on `grid`; `keep` a weight field holding the original's
    surface; `gentle` slope limits (degrees) where a marker stands (a
    boulder keeps none: a marker on one is reported, not met); `clear` a
    mask the sheet leaves bare. Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'boulder')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())
    H = top0 * p['summit']

    # 1. the outline
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    m1 = (soft > 0.5) & m0 & foot0
    if p['outline_inset'] > 0:
        m1 = F.distance_inside(m1, cell) > p['outline_inset']
    d = F.distance_inside(m1, cell)
    fixed = ~m1

    # 2. the summit's place
    cx, cz = float(x[m1].mean()), float(z[m1].mean())
    j, i = np.unravel_index(int(np.argmax(h0)), h0.shape)
    sx = cx + p['summit_pull'] * (float(x[j, i]) - cx)
    sz = cz + p['summit_pull'] * (float(z[j, i]) - cz)
    px, pz = x - sx, z - sz
    inside_x, inside_z = x[m1] - sx, z[m1] - sz

    # 3. the planes
    terms = []
    n = int(p['flanks'])
    spall_k = int(_unit(seed, 0, 'spall-flank') * n)
    for k in range(n):
        theta = 2.0 * np.pi * (k + p['flank_jitter'] * (2.0 * _unit(seed, k, 'turn') - 1.0)) / n
        nx_, nz_ = np.cos(theta), np.sin(theta)
        reach = float((inside_x * nx_ + inside_z * nz_).max())
        reach -= p['flank_inset'] * _unit(seed, k, 'inset')
        dip = np.radians(p['dip_low'] + (p['dip_high'] - p['dip_low']) * _unit(seed, k, 'dip'))
        along = px * nx_ + pz * nz_
        plane = (reach - along) * np.tan(dip)
        if p['spall'] > 0 and k == spall_k:
            # the scar of a slab gone: over its step the face stands further in
            step = p['spall_at'] * H
            plane = np.minimum(plane, np.maximum((reach - p['spall'] - along) * np.tan(dip), 0.0) + step)
        terms.append(plane)
    s_n = int(p['shoulders'])
    for k in range(s_n):
        theta = 2.0 * np.pi * (k + 0.5 + p['flank_jitter'] * (2.0 * _unit(seed, k, 's-turn') - 1.0)) / s_n
        nx_, nz_ = np.cos(theta), np.sin(theta)
        reach = float((inside_x * nx_ + inside_z * nz_).max())
        lo, hi = p['shoulder_reach']
        reach *= lo + (hi - lo) * _unit(seed, k, 's-reach')
        lo, hi = p['shoulder_at']
        base = H * (lo + (hi - lo) * _unit(seed, k, 's-at'))
        lo, hi = p['shoulder_dip']
        dip = np.radians(lo + (hi - lo) * _unit(seed, k, 's-dip'))
        terms.append(base + (reach - (px * nx_ + pz * nz_)) * np.tan(dip))
    c = int(p['crowns'])
    for k in range(c):
        theta = 2.0 * np.pi * (k + 0.5 * _unit(seed, k, 'crown-turn')) / c
        tilt = np.radians(p['crown_low'] + (p['crown_high'] - p['crown_low']) * _unit(seed, k, 'crown'))
        terms.append(H - (px * np.cos(theta) + pz * np.sin(theta)) * np.tan(tilt))
    terms.append(d * np.tan(np.radians(p['outline_dip'])))
    h = _smin(terms, p['edge_round'])
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))
    # the smooth minimum rounds the summit down: bring it back
    if h.max() > 0:
        h *= H / float(h.max())

    # 4. joints
    for k in range(int(p['joints'])):
        theta = np.pi * _unit(seed, k, 'joint-turn')
        off = (2.0 * _unit(seed, k, 'joint-off') - 1.0) * 0.25 * float(np.sqrt(m1.sum()) * cell)
        wander = 0.3 * F.fbm(x, z, seed + 11 + k, 4.0, 2)
        dist = np.abs(px * np.cos(theta) + pz * np.sin(theta) - off + wander)
        rise = F.smoothstep(p['joint_low'] * H, H, h)
        width = p['joint_width'] * (0.4 + 0.6 * rise)
        groove = np.clip(1.0 - dist / np.maximum(width, 1e-3), 0.0, 1.0)
        h = h - p['joint_depth'] * rise * groove ** 1.5

    # 5. the skin, and rubble at the foot
    h = h + p['rough_amp'] * F.ridged(x, z, seed + 21, p['rough_wavelength'], 3) * F.smoothstep(0.0, 1.0, h)
    h = h - p['flake_amp'] * np.clip(F.fbm(x, z, seed + 22, p['flake_wavelength'], 3), 0.0, None) * F.smoothstep(0.5, 2.0, h)
    if p['rubble_amp'] > 0:
        lumps = np.clip(F.fbm(x, z, seed + 31, p['rubble_wavelength'], 2), 0.0, None) * 2.0 * p['rubble_amp']
        band = 1.0 - F.smoothstep(0.0, p['rubble_band'], np.abs(d - 0.5 * p['rubble_band']))
        h = np.maximum(h, lumps * band)
    edge = F.smoothstep(0.0, 2.0 * cell, d)
    h = np.where(fixed, 0.0, np.maximum(h, 0.0)) * edge

    # 6. what is held as the original's
    if keep is not None:
        h = h * (1.0 - keep) + h0 * keep
        h = np.where(fixed, 0.0, h)

    slope0 = F.slope_degrees(h0, cell)
    walk0 = (slope0 <= p['walk_limit']) & m0
    slope = F.slope_degrees(h, cell)
    reached = F.reach((slope < p['walk_limit']) & m1, m1)
    reached0 = F.reach((slope0 < p['walk_limit']) & m0, m0)
    report = {
        'reach_top_original_m': float(h0[reached0].max()) if reached0.any() else 0.0,
        'reach_top_m': float(h[reached].max()) if reached.any() else 0.0,
        'summit_original_m': top0,
        'summit_m': float(h.max()),
        'footprint_original_m2': float(m0.sum() * cell * cell),
        'footprint_m2': float(m1.sum() * cell * cell),
        'volume_original_m3': float(h0.sum() * cell * cell),
        'volume_m3': float(h.sum() * cell * cell),
        'walkable_original_share': float(walk0.sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'summit_at': [sx, sz],
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': walk0,
        'params': p,
    }
    return h, m1, report
