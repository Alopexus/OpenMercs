"""A butte made anew: a caprock on broken cliffs over talus, with a way up.

The mesa kind (`mesa.py`) reads the original's massing and builds a wall
from each plateau's rim by one profile all the way round: a sheer cap, level
beds, flutes at one spacing. On a table a kilometre across that reads as a
cliff. On a butte 280 m across and 47 m high (mcc3scn1's TL1MCCHB) it reads
as a cake: the owner, of the mesa kind's draft, "still quite crude", and of
the carve before it, "too similar to the original geometry. They need to be
a bit more organic still".

What a butte of rock is, and what this makes of the original's massing:

- **the top**: the original's high gentle ground, at its height, and held
  exactly where a marker or a spawn stands. Its edge is not the original's:
  the rim is drawn back everywhere a little and in coves a long way, never
  toward a marker, and broken along joints into blocks of unequal size, so
  the plan is a butte's and no facet's edge. The last metres before the edge
  are weathered round.
- **the cliffs**: from the rim down, a caprock and two lower bands, each
  sheer, with ledges between them that slope, wander in height, widen and
  pinch out (no level terrace runs round the butte). Each band is stepped in
  and out block by block on joints of its own.
- **the talus**: rises from the outline at the angle of repose until it
  meets the cliff: a low skirt under a buttress that stands near the
  outline, a cone that climbs most of the height in a cove. Rain cuts it,
  and what it leaves is never a closed pit.
- **the ramp**: the original's gentle way up, as a bank of sand and scree
  laid against the cliffs: its heights the original's (so a Mech walks it as
  it did), smoothed past the facets, its sides falling away as talus does.

Still one height over each point.
"""
import numpy as np
from scipy import ndimage

from . import field as F
from .mesa import _fill

DEFAULTS = {
    # the outline: the original's, rounded, drawn in by `outline_inset`
    # metres and in lobes by up to `outline_lobe` more at this size
    'outline_sigma': 6.0,
    'outline_inset': 2.5,
    'outline_lobe': 5.0,
    'outline_lobe_wavelength': 55.0,
    # what of the original is gentle ground (degrees), read on its faces
    # smoothed by this (metres); a top smaller than this is no top
    'gentle_slope': 28.0,
    'class_sigma': 5.0,
    'plateau_least': 900.0,
    # the top: gentle ground at or above this share of the height
    'plateau_above': 0.85,
    'plateau_sigma': 4.0,
    'plateau_mass_sigma': 8.0,
    'plateau_relief': 0.3,
    'plateau_relief_wavelength': 40.0,
    # the rim. Drawn back by `rim_retreat` metres everywhere, by up to
    # `cove_depth` more in coves of this size, moved either way by
    # `rim_wander`, and stepped block by block on joints (`joint_size` metres
    # a block, `joint_step` metres either way; `joint_turn` degrees the
    # joints' bearing). Nothing of this within `rim_clear` metres of a
    # marker's level ground, easing in over `rim_ease` beyond
    'rim_retreat': 4.0,
    'cove_depth': 22.0,
    'cove_wavelength': 95.0,
    'cove_share': 0.4,
    'rim_wander': 3.5,
    'rim_wavelength': 50.0,
    'joint_size': 15.0,
    'joint_step': 3.2,
    'joint_turn': 24.0,
    'rim_clear': 9.0,
    'rim_ease': 22.0,
    'rim_hold': 30.0,
    # and the rim never nearer the outline than this (metres)
    'rim_margin': 7.0,
    # a block of the top standing free of the rim smaller than this (square
    # metres) is taken away; a larger one is a pinnacle and stays
    'pinnacle_least': 60.0,
    'blade_least': 4.0,
    # the rim weathered: the top falls by this (metres) over this (metres)
    'rim_round': 1.2,
    'rim_round_width': 5.0,
    # the cliffs: the caprock, then two bands, each this high (metres, by
    # +-`band_wander` of itself from place to place) and this steep, with a
    # ledge under the first two: up to `ledge_width` metres wide (it pinches
    # out where `ledge_share` says), sloping `ledge_slope` degrees
    # (the beds, from the rim down: thickness in metres, the face's slope in
    # degrees, its ledge's width against `ledge_width`; unequal on purpose)
    'beds': [[8.0, 85.0, 0.5], [5.0, 80.0, 1.0], [10.0, 83.0, 0.7], [4.0, 78.0, 1.2], [7.0, 80.0, 0.8]],
    'low_slope': 76.0,
    'band_wander': 0.3,
    'band_wavelength': 70.0,
    'ledge_width': 4.0,
    'ledge_share': 0.6,
    'ledge_wavelength': 45.0,
    'ledge_slope': 24.0,
    # the lower bands' own blocks: their size against the rim's, their step
    'band_joint_scale': 1.6,
    'band_joint_step': 2.0,
    # the talus: degrees, +-`talus_wander`; cones `talus_cones` of its height
    # at this size
    'talus_slope': 35.0,
    'talus_wander': 3.5,
    'talus_cones': 0.22,
    'talus_cone_wavelength': 34.0,
    'talus_most': 0.58,
    # the ramp: the original's gentle ground joined to the floor, its gaps
    # under `ramp_close` metres closed, its heights blurred by `ramp_sigma`,
    # a swell of `ramp_relief` metres at this size, its sides falling at
    # `ramp_side_slope` degrees, nothing on it steeper than `ramp_cap`
    'ramp_close': 14.0,
    'ramp_reach': 25.0,
    'ramp_sigma': 12.0,
    'ramp_relief': 0.4,
    'ramp_relief_wavelength': 45.0,
    'ramp_side_slope': 36.0,
    'ramp_bed_share': 0.4,
    'ramp_bed_wander': 7.0,
    'ramp_edge': 0.3,
    'ramp_bed_spacing': 5.0,
    'ramp_cap': 30.0,
    # how far in from the outline the foot rises (metres), and its wander
    'foot': 6.0,
    'foot_wander': 0.4,
    # rain on the talus
    'drops_per_node': 2.0,
    'rain_lifetime': 80,
    'rain_radius': 2.0,
    'rain_capacity': 5.0,
    'rain_erode': 0.3,
    'rain_deposit': 0.3,
    'rain_unit': 75.0,
    'scree_limit': 39.0,
    'scree_rounds': 60,
    'scree_rate': 0.5,
    'walk_limit': 40.0,
    # fine roughness on the cliffs (metres)
    'rough_amp': 0.3,
    'rough_wavelength': 5.0,
    # a last blur (metres)
    'soften': 0.4,
}


def _blocks(x, z, seed, size, turn_degrees):
    """Joint blocks: the plane cut into cells about `size` metres across
    with straight sides (the nearest of a jittered lattice's points), the
    lattice turned by `turn_degrees`. Returns a value in [-1, 1] a block."""
    a = np.radians(turn_degrees)
    u = (x * np.cos(a) + z * np.sin(a)) / size
    v = (-x * np.sin(a) + z * np.cos(a)) / size
    iu, iv = np.floor(u).astype(np.int64), np.floor(v).astype(np.int64)
    best = np.full(u.shape, np.inf)
    value = np.zeros(u.shape)
    for du in (-1, 0, 1):
        for dv in (-1, 0, 1):
            cu, cv = iu + du, iv + dv
            ju = F._hash(cu, cv, seed).astype(np.float64) / 4294967296.0
            jv = F._hash(cu, cv, seed + 7717).astype(np.float64) / 4294967296.0
            val = F._hash(cu, cv, seed + 15401).astype(np.float64) / 2147483648.0 - 1.0
            dist = (cu + 0.15 + 0.7 * ju - u) ** 2 + (cv + 0.15 + 0.7 * jv - v) ** 2
            near = dist < best
            best = np.where(near, dist, best)
            value = np.where(near, val, value)
    return value


def _fall(e, parts, last):
    """How far a cliff has fallen `e` metres out from the rim: `parts` are
    (run in metres, tangent) one after another, `last` the tangent of what
    is left."""
    rest = np.maximum(e, 0.0)
    fall = np.zeros_like(rest)
    for run, tangent in parts:
        take = np.minimum(rest, run)
        fall += take * tangent
        rest = rest - take
    return fall + rest * last


def _no_pits(h, loose, cell, rounds=400):
    """`h` with every closed hollow of the `loose` ground filled to its
    lip: the lowest surface over `h` from which water runs off the loose
    ground. (Rain against a cliff's foot digs a row of pits; a talus has
    none.)"""
    top = float(h.max()) + 1.0
    w = np.where(loose, top, h)
    for _ in range(rounds):
        low = ndimage.minimum_filter(w, size=3, mode='nearest')
        new = np.where(loose, np.maximum(h, low), h)
        if np.array_equal(new, w):
            break
        w = new
    return w


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None):
    """As `mesa.synthesise`. Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'butte')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())
    tan = lambda degrees: np.tan(np.radians(degrees))

    # 1. the outline: the original's rounded, drawn in, more in lobes
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    m1 = (soft > 0.5) & foot0
    lobe = np.clip(0.5 + 1.2 * F.fbm(x, z, seed + 20, p['outline_lobe_wavelength'], 3), 0.0, 1.0)
    m1 = F.distance_inside(m1, cell) > p['outline_inset'] + p['outline_lobe'] * lobe
    m1 = ndimage.binary_opening(m1, iterations=max(1, int(round(1.5 / cell))))
    labels, n = ndimage.label(m1)
    if n > 1:
        sizes = ndimage.sum(m1, labels, range(1, n + 1))
        m1 = labels == 1 + int(np.argmax(sizes))
    m1 = ndimage.binary_fill_holes(m1)
    m1 &= F.distance_inside(m0, cell) >= max(1.0, 2.0 * cell)
    d = F.distance_inside(m1, cell)
    fixed = ~m1

    # 2. the original's ground by kind
    slope0 = F.slope_degrees(h0, cell)
    gentle0 = (F.blur((slope0 < p['gentle_slope']).astype(np.float64), p['class_sigma'] / cell) > 0.5) & m0
    lab, n = ndimage.label(gentle0)
    outside = ndimage.binary_dilation(~m0, iterations=max(2, int(round(6.0 / cell))))
    touching = set(np.unique(lab[outside & gentle0])) - {0}
    tops = np.zeros_like(m0)
    ramps = np.zeros_like(m0)
    for k in range(1, n + 1):
        region = lab == k
        high = region & (h0 >= p['plateau_above'] * top0)
        hl, hn = ndimage.label(high)
        found = False
        for j in range(1, hn + 1):
            if (hl == j).sum() * cell * cell >= p['plateau_least']:
                tops |= hl == j
                found = True
        if found and k in touching:
            ramps |= region
    if not tops.any():
        raise ValueError('no top found: the sheet is not a butte (no high gentle ground)')

    # the ramp's ground under the top, and the top's own where it arrives
    under = ramps & ~tops
    arrives = ramps & tops & (F.distance_outside(under, cell) <= p['ramp_reach']) if under.any() else np.zeros_like(m0)

    # what a marker holds: 1 on its level ground, 0 where the limit is a wall's
    held = np.zeros_like(h0)
    if gentle is not None and float(gentle.min()) < 90.0:
        held = np.clip((90.0 - gentle) / (90.0 - float(gentle.min())), 0.0, 1.0)
    if keep is not None:
        held = np.maximum(held, keep)
    low = float(h0[tops].min())
    held_p = held * F.smoothstep(low - 3.0, low - 0.5, h0)

    # 3. the top's heights: the original's, blurred, a swell; a marker's own
    height, _ = _fill(F.blur(np.where(tops, h0, 0.0), 1.5 / cell) / np.maximum(F.blur(tops.astype(np.float64), 1.5 / cell), 1e-6),
                      tops, (p['plateau_mass_sigma'], 3.0 * p['plateau_mass_sigma'], 9.0 * p['plateau_mass_sigma'],
                             30.0 * p['plateau_mass_sigma']), cell)
    relief = p['plateau_relief'] * F.fbm(x, z, seed + 5, p['plateau_relief_wavelength'], 3)
    height = F.blur(height, p['plateau_mass_sigma'] / cell) + relief
    height = np.minimum(height, top0 + 0.25)
    height = np.where(tops, height * (1.0 - held_p) + h0 * held_p, height)

    # 4. the rim
    body = F.blur(tops.astype(np.float64), p['plateau_sigma'] / cell) > 0.5
    e = F.distance_outside(body, cell) - F.distance_inside(body, cell)
    xw, zw = F.warp(x, z, seed + 2, 70.0, 18.0)
    cove = F.smoothstep(p['cove_share'] - 0.35, p['cove_share'] + 0.2, 0.5 + 0.9 * F.fbm(xw, zw, seed + 1, p['cove_wavelength'], 3))
    wander = F.fbm(x, z, seed + 3, p['rim_wavelength'], 3)
    xj, zj = F.warp(x, z, seed + 4, 60.0, 2.0)
    joint = _blocks(xj, zj, seed + 9, p['joint_size'], p['joint_turn'])
    if held_p.max() > 0.999:
        from_level = ndimage.distance_transform_edt(held_p < 0.999) * cell
        free = F.smoothstep(p['rim_clear'], p['rim_clear'] + p['rim_ease'], from_level)
    else:
        free = np.ones_like(h0)
    if arrives.any():
        # the way up arrives on the top's own ground: the rim stays there
        free = np.minimum(free, F.smoothstep(0.0, p['rim_ease'], F.distance_outside(arrives, cell)))
    back = (p['rim_retreat'] + p['cove_depth'] * cove + p['rim_wander'] * 1.6 * wander) * free \
        + p['joint_step'] * joint * np.minimum(1.0, 0.35 + free)
    most = p['rim_retreat'] + p['cove_depth'] + p['rim_wander'] + p['joint_step']
    near = F.smoothstep(-2.0 * most, 0.0, e)
    raw = e + back * near - p['rim_hold'] * held_p
    inside = (raw <= 0.0) & (d >= p['rim_margin'])
    # no blade of the top thinner than `blade_least` metres, no hole in it,
    # and no crumb standing off it
    thin = max(1, int(round(p['blade_least'] / 2.0 / cell)))
    inside = ndimage.binary_opening(inside, iterations=thin) | (inside & (held_p > 0.0))
    inside = ndimage.binary_fill_holes(inside)
    il, n_in = ndimage.label(inside)
    pinnacles = 0
    crumbs = np.zeros_like(m0)
    if n_in > 1:
        sizes = np.asarray(ndimage.sum(inside, il, range(1, n_in + 1)))
        main = 1 + int(np.argmax(sizes))
        for k in range(1, n_in + 1):
            if k == main:
                continue
            if sizes[k - 1] * cell * cell < p['pinnacle_least'] or held_p[il == k].max() > 0:
                inside[il == k] = False
                crumbs |= il == k
            else:
                pinnacles += 1
    # out from the rim: the blocks' own steps where they stand (a true
    # distance would round every corner under the rim), a true distance
    # where a hole was closed or a crumb taken away
    true = F.distance_outside(inside, cell) - F.distance_inside(inside, cell)
    ee = np.where(inside == (raw <= 0.0), np.where(inside, np.maximum(raw, true), np.minimum(raw, 3.0 * true)), true)
    # nor a fin on the cliff under it: a strip that has fallen less than the
    # ground on both its sides, thinner than that, falls as they do
    size = 2 * thin + 1
    ee = np.where(inside, ee, np.maximum(ee, ndimage.grey_closing(ee, size=(2 * size + 1, 2 * size + 1), mode='nearest')))
    if crumbs.any():
        # a crumb taken away leaves no fang: it lies as far out as the ground round it
        around = ndimage.maximum_filter(np.where(crumbs, -1e9, ee), size=2 * int(round(8.0 / cell)) + 1, mode='nearest')
        ee = np.where(crumbs, np.maximum(ee, around), ee)

    # 5. the top weathered at its rim, and the cliffs under it
    band = lambda k: 1.0 + p['band_wander'] * 1.6 * F.fbm(x, z, seed + 30 + k, p['band_wavelength'], 3)
    ledge = lambda k: p['ledge_width'] * F.smoothstep(
        -0.15, 0.35, F.fbm(x, z, seed + 40 + k, p['ledge_wavelength'], 3) + (p['ledge_share'] - 0.5))
    round_w = p['rim_round_width'] * (1.0 + 0.5 * F.fbm(x, z, seed + 50, 30.0, 2))
    rounding = p['rim_round'] * np.clip(1.0 + ee / np.maximum(round_w, 1.0), 0.0, 1.0) ** 2 * (1.0 - np.minimum(1.0, 2.0 * held_p))
    xb, zb = F.warp(x, z, seed + 60, 60.0, 6.0)
    joint2 = _blocks(xb, zb, seed + 61, p['joint_size'] * p['band_joint_scale'], p['joint_turn'] + 9.0)
    joint3 = _blocks(xb, zb, seed + 62, p['joint_size'] * p['band_joint_scale'] * 1.3, p['joint_turn'] - 13.0)
    rough = p['rough_amp'] * F.fbm(x, z, seed + 8, p['rough_wavelength'], 3)
    eo = np.maximum(ee + rough * F.smoothstep(0.0, 3.0, ee), 0.0)
    joints = (joint2, joint3)
    parts = []
    for k, (thick, steep, wide) in enumerate(p['beds']):
        parts.append((thick * band(k) / tan(steep), tan(steep)))
        parts.append((np.maximum(wide * ledge(k) + p['band_joint_step'] * joints[k % 2] * (1.0 if k % 4 < 2 else -1.0), 0.0),
                      tan(p['ledge_slope'])))
    fall = _fall(eo, parts, tan(p['low_slope']))
    rock = np.where(ee > 0.0, height - rounding - fall, height - rounding)
    on_top = inside & m1

    # 6. the talus, rising from the outline until it meets the cliff; it
    # never climbs past `talus_most` of the height (the caprock stands clear)
    angle = p['talus_slope'] + p['talus_wander'] * 1.6 * F.fbm(x, z, seed + 6, 80.0, 3)
    cones = 1.0 + p['talus_cones'] * 1.6 * F.fbm(x, z, seed + 7, p['talus_cone_wavelength'], 3)
    talus = d * tan(angle) * cones
    most_t = top0 * p['talus_most'] * (1.0 + 0.25 * 1.6 * F.fbm(x, z, seed + 11, 110.0, 2))
    talus = -4.0 * np.log(np.exp(-np.minimum(talus, 200.0) / 4.0) + np.exp(-most_t / 4.0))

    # 7. the ramp: the original's way up, whole, smoothed, its sides falling
    on_ramp = np.zeros_like(m0)
    ramp_h = np.zeros_like(h0)
    if ramps.any():
        steps = max(1, int(round(p['ramp_close'] / 2.0 / cell)))
        whole = ndimage.binary_closing(np.pad(under, steps), iterations=steps)[steps:-steps, steps:-steps] & m0
        # and the top's own ground where the ramp arrives: the way goes on up it
        whole |= arrives
        spread = F.blur(whole.astype(np.float64), p['ramp_sigma'] / cell)
        ramp_h = F.blur(np.where(whole, h0, 0.0), p['ramp_sigma'] / cell) / np.maximum(spread, 1e-6)
        # its edge the original's facets no longer: it wanders
        known = whole & (spread > 0.5 + p['ramp_edge'] * 1.6 * F.fbm(x, z, seed + 73, 32.0, 3) * (1.0 - arrives))
        side, (nj, ni) = ndimage.distance_transform_edt(~known, return_indices=True)
        side = side * cell
        ramp_h = F.blur(ramp_h[nj, ni], 2.0 / cell)
        ramp_h = ramp_h + p['ramp_relief'] * 1.6 * F.fbm(x, z, seed + 70, p['ramp_relief_wavelength'], 3) * (1.0 - held)
        # beds showing through it: low risers that wander and pinch out
        if p['ramp_bed_share'] > 0:
            bedw = p['ramp_bed_wander'] * 1.6 * F.fbm(x, z, seed + 71, 38.0, 3)
            k = (ramp_h + bedw) / p['ramp_bed_spacing']
            stepped = (np.floor(k) + F.smoothstep(0.3, 0.8, k - np.floor(k))) * p['ramp_bed_spacing'] - bedw
            show = p['ramp_bed_share'] * F.smoothstep(-0.2, 0.3, F.fbm(x, z, seed + 72, 50.0, 3))
            ramp_h = ramp_h + (stepped - ramp_h) * show * (1.0 - held)
        # its sides fall as talus does
        base = ramp_h
        ramp_h = np.minimum(ramp_h, top0) - side * tan(p['ramp_side_slope'])
        # where it arrives the top is the way's own ground: no step at the rim
        a = 1.0 - F.smoothstep(0.0, 12.0, F.distance_outside(arrives, cell))
        rock = np.where(inside, rock + (np.minimum(rock, base) - rock) * a * (1.0 - held_p), rock)
        # the talus beside the ramp is the ramp's sides, not a bank over it
        beside = F.smoothstep(0.0, 25.0, side)
        talus = np.minimum(talus, np.maximum(ramp_h, 0.0) + (talus - np.maximum(ramp_h, 0.0)) * beside)
    lower = np.maximum(talus, ramp_h)
    h = np.where(on_top, rock, np.maximum(rock, lower))
    on_ramp = ~on_top & (ramp_h >= rock) & (ramp_h >= talus) & m1 & (ramp_h > 0.0)
    if ramps.any():
        on_ramp &= side <= 0.0
    cliff = ~on_top & ~on_ramp & (rock > talus) & m1

    # 8. the foot at the outline
    foot = p['foot'] * (1.0 + p['foot_wander'] * 1.6 * F.fbm(x, z, seed + 6, 140.0, 3))
    h = np.where(fixed, 0.0, np.maximum(h, 0.0)) * F.smootherstep(0.0, np.maximum(foot, 3.0), d)

    # 9. rain on the talus alone, its pits filled, its slopes at rest
    before = h.copy()
    hard = fixed | on_top | cliff | on_ramp
    loose = m1 & ~hard
    drops = int(p['drops_per_node'] * loose.sum())
    if drops > 0:
        start = np.where(loose, 0.15 + h / max(top0, 1e-6), 0.0)
        h = F.water_erosion(h, hard, cell, seed + 7, drops, start_weight=start, unit=p['rain_unit'],
                            capacity=p['rain_capacity'], erode=p['rain_erode'], deposit=p['rain_deposit'],
                            lifetime=p['rain_lifetime'], radius=p['rain_radius'])
        h = _no_pits(h, loose, cell)
    limit = np.where(loose, p['scree_limit'], 89.0)
    h = F.scree_erosion(h, hard, limit, cell, rounds=p['scree_rounds'], rate=p['scree_rate'], rest=0.0)

    # 10. the ramp's cap, a marker's, a breath of smoothing
    cap = np.where(on_ramp, p['ramp_cap'], 89.0)
    if gentle is not None:
        cap = np.minimum(cap, np.where(on_top & (F.distance_outside(cliff, cell) > 3.0), gentle, 89.0))
    h = F.slope_cap(h, fixed | cliff, cap, cell)
    if p['soften'] > 0:
        h = np.where(fixed, 0.0, F.blur(h, p['soften'] / cell))
    # the marker's own ground again, after the blur
    h = np.where(on_top, h * (1.0 - held_p) + np.minimum(h0, top0) * held_p, h)
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))
    h *= F.smoothstep(0.0, 2.0, d)

    slope = F.slope_degrees(h, cell)
    reached = F.reach((slope < p['walk_limit']) & m1, m1)
    walk0 = F.blur(((slope0 <= p['walk_limit']) & (ramps | tops)).astype(np.float64), 6.0 / cell)
    was = (walk0 > 0.5) & m1
    report = {
        'summit_original_m': top0,
        'summit_m': float(h.max()),
        'reach_top_original_m': 0.0,
        'reach_top_m': float(h[reached].max()) if reached.any() else 0.0,
        'footprint_original_m2': float(m0.sum() * cell * cell),
        'footprint_m2': float(m1.sum() * cell * cell),
        'outside_original_m': float(F.distance_outside(m0, cell)[m1].max()) if m1.any() else 0.0,
        'volume_original_m3': float(h0.sum() * cell * cell),
        'volume_m3': float(h.sum() * cell * cell),
        'top_original_m2': float(tops.sum() * cell * cell),
        'top_m2': float(on_top.sum() * cell * cell),
        'top_slope_p95_deg': float(np.percentile(slope[on_top], 95)) if on_top.any() else 0.0,
        'top_lowest_m': float(h[on_top].min()) if on_top.any() else 0.0,
        'pinnacles': int(pinnacles),
        'cliff_m2': float(cliff.sum() * cell * cell),
        'cliff_slope_median_deg': float(np.median(slope[cliff])) if cliff.any() else 0.0,
        'ramp_original_m2': float((ramps & ~tops).sum() * cell * cell),
        'ramp_m2': float(on_ramp.sum() * cell * cell),
        'ramp_slope_max_deg': float(slope[on_ramp & (d > 8.0)].max()) if (on_ramp & (d > 8.0)).any() else 0.0,
        'ramp_slope_p95_deg': float(np.percentile(slope[on_ramp], 95)) if on_ramp.any() else 0.0,
        'talus_m2': float(loose.sum() * cell * cell),
        'walkable_original_share': float(((slope0 <= p['walk_limit']) & m0).sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'walk_lost_share': float((was & (slope > p['walk_limit'])).sum() / max(was.sum(), 1)),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': (walk0 > 0.5) & m0,
        'rain_moved_m3': float(np.abs(h - before).sum() * cell * cell),
        'parts': {'top': on_top, 'cliff': cliff, 'ramp': on_ramp, 'talus': loose},
        'params': p,
    }
    return h, m1, report
