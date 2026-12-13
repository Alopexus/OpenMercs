"""A mesa made anew from the original's massing: flat ground over a cliff.

A mountain is one mass that rain shapes (`mountain.py`). A mesa is three
kinds of ground, and the original (69 to 183 flat triangles) says where each
lies:

- **plateaus**: its gentle ground that a wall holds up off the floor (a
  table's top, a butte's shelf or terrace). Kept where they are and at their
  height: markers and spawns stand on them, and a Mech that jumps up lands
  there.
- **walls**: its steep ground. Made again from each plateau's rim outward: a
  sheer cap, then beds with benches between them, the rim itself drawn into
  buttresses and alcoves and the face fluted, so the cliff has a skyline and
  a foot of its own and no facet's edge.
- **the apron**: its gentle ground joined to the floor, the talus under the
  wall. Its heights are the original's, smoothed; it runs on under the wall
  (the wall's foot is wherever the two meet), and rain cuts it into fans.

Still one height over each point: a wall leans back a little and has no
overhang.
"""
import numpy as np
from scipy import ndimage

from . import field as F

DEFAULTS = {
    # the outline, as a mountain's
    'outline_sigma': 12.0,
    'outline_outside': 0.0,
    'outline_inset': 6.0,
    # what of the original is gentle ground (degrees), read on its faces
    # smoothed by this (metres)
    'gentle_slope': 28.0,
    'class_sigma': 5.0,
    # a plateau smaller than this (square metres) is part of the wall
    'plateau_least': 900.0,
    # a plateau's outline rounded by this blur (metres)
    'plateau_sigma': 7.0,
    # its heights: the original's over it, blurred by this, and a swell
    'plateau_mass_sigma': 16.0,
    'plateau_relief': 0.6,
    'plateau_relief_wavelength': 90.0,
    # the rim moved out and in by this (metres) at this size: buttresses
    # and alcoves; and never in under a marker. (The owner, shown a finer
    # and a bolder first shape of TLBMESAR: "somewhere between A and B would
    # be ideal, perhaps some of each would be the right choice for variety":
    # these are the middle, and a recipe's styles `fine` and `bold` the two)
    'rim_wander': 25.0,
    'rim_wavelength': 145.0,
    'rim_hold': 45.0,
    # the face fluted: ribs this deep (metres) at this spacing
    'flute_amp': 8.0,
    'flute_wavelength': 36.0,
    # the cap: this much of the fall is sheer (degrees from level)
    'cap_height': 28.0,
    'cap_slope': 84.0,
    # under it the beds: the wall's mean slope, a bed's thickness, and the
    # share of a bed's run that is its bench
    'wall_slope': 74.0,
    'bed_spacing': 29.0,
    'bed_wander': 5.0,
    'bench_share': 0.5,
    # the apron: the original's gentle ground joined to the floor, blurred
    # by this; where there is none (a butte) a fringe of scree this steep
    # and no higher than this share of the height
    'apron_sigma': 14.0,
    'talus_slope': 33.0,
    'talus_share': 0.12,
    # a crag: steep ground of the original that stands higher than every
    # plateau by this share of the sheet's height (a butte's peaks over its
    # shelf). Its mass is the original's blurred by this (metres), bedded
    # as the walls are, its ribs this many times the flutes' depth, its
    # summit brought back to the original's
    'crag_over': 0.1,
    'crag_sigma': 7.0,
    'crag_ribs': 2.0,
    # how far in from the outline the foot rises (metres), and its wander
    'foot': 14.0,
    'foot_wander': 0.4,
    # rain on the apron
    'drops_per_node': 2.5,
    'rain_lifetime': 80,
    'rain_radius': 2.0,
    'rain_capacity': 5.0,
    'rain_erode': 0.35,
    'rain_deposit': 0.3,
    'rain_unit': 75.0,
    # the apron's slopes: the scree's limit and the cap nothing passes
    # where a Mech could walk the original (as a mountain's)
    'walk_limit': 40.0,
    'walk_slope': 35.0,
    'walk_cap': 37.3,
    'scree_rounds': 60,
    'scree_rate': 0.5,
    # fine roughness on the wall (metres)
    'rough_amp': 0.8,
    'rough_wavelength': 6.0,
    # a last blur (metres)
    'soften': 0.6,
}


def _fill(values, known, sigmas, cell):
    """`values` where `known`, carried outward into the rest by blurs of
    growing size (a normalised convolution a size): the apron run on under
    the wall, a plateau's height carried past its rim."""
    out = np.where(known, values, 0.0)
    have = known.copy()
    for sigma in sigmas:
        w = F.blur(have.astype(np.float64), sigma / cell)
        v = F.blur(np.where(have, out, 0.0), sigma / cell)
        take = ~have & (w > 0.02)
        out = np.where(take, v / np.maximum(w, 1e-9), out)
        have |= take
    return out, have


def _fall(e, bed, p):
    """How far the wall has fallen `e` metres out from the rim: the cap
    sheer, then beds whose benches lie level. `bed` shifts the beds a little
    from place to place."""
    cap_run = p['cap_height'] / np.tan(np.radians(p['cap_slope']))
    run = np.maximum(e - cap_run, 0.0)
    mean = run * np.tan(np.radians(p['wall_slope']))
    k = (mean + bed) / p['bed_spacing']
    whole = np.floor(k)
    part = k - whole
    if p.get('face_ease') is not None:
        # (`face_ease`: off unless a recipe names it; `eased_face`)
        stepped = (whole + eased_face(part, p['bench_share'], float(p['face_ease']))) * p['bed_spacing'] - bed
    else:
        stepped = (whole + F.smootherstep(p['bench_share'], 1.0, part)) * p['bed_spacing'] - bed
    return np.where(e <= cap_run, np.maximum(e, 0.0) * np.tan(np.radians(p['cap_slope'])),
                    p['cap_height'] + np.maximum(stepped, 0.0))


def eased_face(part, bench, ease):
    """A bed's fall (0 to 1 over `part` in [0, 1)) as a face of one steepness: level on the bench (`part` under
    `bench`), then a straight face eased in at its shoulder and out at its toe over `ease` of its run each (a
    quadratic, so the slope is continuous). Off unless a recipe names `face_ease` (iva3scn1 and iva5scn1's rim wall,
    258 m: a smootherstep face is gentle over a third of its run at its shoulder and toe, and with any bench the
    wall stayed under 70% past 55 degrees where the original's is 89% and 98%)."""
    r = min(max(ease, 1e-3), 0.5)
    t = np.clip((part - bench) / np.maximum(1.0 - bench, 1e-9), 0.0, 1.0)
    v = 1.0 / (1.0 - r)
    return np.where(t < r, v * t * t / (2.0 * r),
                    np.where(t > 1.0 - r, 1.0 - v * (1.0 - t) ** 2 / (2.0 * r), v * (t - 0.5 * r)))


def wall_fit_reach(m0, m1, slope0, plateaus, cell, p):
    """A `wall_fit`'s reach: metres from each node in to the outline or to the original's ground under
    `wall_fit_gentle` degrees (default 46) that is joined to the outside and is no plateau's (a ramp down the
    wall: the run beside it is its flank's, a sliver of 5 to 14 m on iva3scn1, not the ramp's length)."""
    low = m0 & (slope0 < float(p.get('wall_fit_gentle', 46.0))) & ~np.logical_or.reduce(plateaus)
    lab, _ = ndimage.label(low)
    outside = ndimage.binary_dilation(~m0, iterations=max(2, int(round(6.0 / cell))))
    touching = sorted(set(np.unique(lab[outside & low])) - {0})
    ramp = np.isin(lab, touching) if touching else np.zeros_like(m0)
    return F.distance_inside(m1 & ~ramp, cell)


def wall_fitted(ee, d, height, cell, p):
    """The wall's mean slope (degrees) at each node, fitted to the run the original gives it there: from the rim
    (`ee`, metres out from it) to `wall_fit` metres short of the outline or a ramp (`d`, metres in from it,
    `wall_fit_reach`), the two summed
    and averaged over the wall's band by a blur of `wall_fit_sigma` metres, less the cap's own run; the fall the
    plateau's height (`height`) less the cap; held within `wall_fit_range`. With `wall_fit_bench` (metres) the
    benches are that wide in plan and every face, the cap's with them, of the one steepness the run leaves (a
    bench's share of a bed's run, the beds' mean slope and the cap's slope set node by node; the range holds the
    faces). Off
    unless a recipe names `wall_fit` (iva3scn1 and iva5scn1's rim wall: its run is 40 to 165 m round one plateau;
    one slope left a talus of 33 degrees up to 50 m wide in front of it where the run is long, a third of the
    wall's plan). Returns the parameters `_fall` takes in place of the recipe's."""
    band = (ee > 0.0) & (d > 0.0)
    sigma = float(p.get('wall_fit_sigma', 20.0)) / cell
    weight = F.blur(band.astype(np.float64), sigma)
    run = F.blur(np.where(band, ee + d, 0.0), sigma) / np.maximum(weight, 1e-9)
    cap_run = p['cap_height'] / np.tan(np.radians(p['cap_slope']))
    room = np.maximum(run - float(p['wall_fit']) - cap_run, 1.0)
    slope = np.degrees(np.arctan(np.maximum(height - p['cap_height'], 1.0) / room))
    lo, hi = p.get('wall_fit_range', (40.0, 85.0))
    if p.get('wall_fit_bench') is None:
        return {'wall_slope': np.where(weight > 1e-6, np.clip(slope, float(lo), float(hi)), float(p['wall_slope']))}
    # benches `wall_fit_bench` metres wide and every face, the cap's too, of one steepness: the run less the benches
    # (one under each bed below the cap) is the faces' (a sheer cap over a long run left the beds under 55 degrees)
    bench = float(p['wall_fit_bench'])
    beds = np.maximum(height - p['cap_height'], 0.0) / p['bed_spacing']
    face = np.degrees(np.arctan(np.maximum(height, 1.0) / np.maximum(run - float(p['wall_fit']) - beds * bench, 1.0)))
    face = np.where(weight > 1e-6, np.clip(face, float(lo), float(hi)), float(p['wall_slope']))
    bed_run = bench + p['bed_spacing'] / np.tan(np.radians(face))
    return {'wall_slope': np.degrees(np.arctan(p['bed_spacing'] / bed_run)), 'bench_share': bench / bed_run,
            'cap_slope': face}


def rim_held(shift, near, p):
    """The rim's wander (`shift`, metres added to the distance out from the
    plateau's edge: more is drawn in) held inside the plateau: drawn in by
    `rim_bias` metres more where it wanders (`near`), and with `rim_inside`
    never out past the original's edge (iva3scn1 and iva5scn1's plateaus
    258 m up: a rim wandered out stood level ground over the original's
    wall, and the wall's foot outside its footprint). Off unless a recipe
    names `rim_inside` or `rim_bias`."""
    shift = shift + float(p.get('rim_bias', 0.0)) * near
    return np.maximum(shift, 0.0) if p.get('rim_inside') else shift


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None, plateau=None, calm=None):
    """As `mountain.synthesise`: `h0`, `m0` the original's heights and
    footprint on `grid`; `gentle` an optional field of slope limits in
    degrees (a marker or a spawn stands there); `clear` an optional mask the
    new sheet leaves bare; `plateau` an optional mask of ground that is a
    plateau whatever its neighbours say (a tableland behind a ring of walls,
    `build.tableland_of`: one gentle patch of the walls that runs from the
    floor to the rim would join 6,000 ha of it to the floor, and the whole
    would be read as apron). `calm`: an optional weight in [0, 1] (a group's
    `under` with `calm`, `build.under_calm_of`; off unless given) where the
    rim neither wanders nor is drawn in and the face carries no flute and
    no roughness (iva3scn1's bridge: its deck ends on the rim and its
    trusses stand in the wall). Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'mesa')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())

    # 1. the outline
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    allowed = m0 if p['outline_outside'] <= 0 else F.distance_outside(m0, cell) <= p['outline_outside']
    m1 = (soft > 0.5) & allowed & foot0
    if p['outline_inset'] > 0:
        m1 = F.distance_inside(m1, cell) > p['outline_inset']
    labels, n = ndimage.label(m1)
    if n > 1:
        sizes = ndimage.sum(m1, labels, range(1, n + 1))
        for k, size in enumerate(sizes, start=1):
            if size * cell * cell < 400.0:
                m1[labels == k] = False
    m1 &= F.distance_inside(m0, cell) >= max(1.0, 2.0 * cell)
    d = F.distance_inside(m1, cell)
    fixed = ~m1

    # 2. the original's ground by kind: gentle or steep, and of the gentle
    # the apron (joined to the floor) and the plateaus (held up by a wall)
    slope0 = F.slope_degrees(h0, cell)
    gentle0 = (F.blur((slope0 < p['gentle_slope']).astype(np.float64), p['class_sigma'] / cell) > 0.5) & m0
    if plateau is not None:
        gentle0 &= ~plateau
    lab, n = ndimage.label(gentle0)
    outside = ndimage.binary_dilation(~m0, iterations=max(2, int(round(6.0 / cell))))
    touching = set(np.unique(lab[outside & gentle0])) - {0}
    apron0 = np.isin(lab, list(touching)) if touching else np.zeros_like(m0)
    plateaus = []
    for k in range(1, n + 1):
        if k in touching:
            continue
        part = lab == k
        if part.sum() * cell * cell < p['plateau_least']:
            continue
        plateaus.append(part)
    if plateau is not None and (plateau & m0).any():
        plateaus.append(plateau & m0)
    if not plateaus:
        raise ValueError('no plateau found: the sheet is not a mesa (no gentle ground a wall holds up)')

    # 3. the apron: the original's, smoothed and run on under the wall; a
    # fringe of scree where the wall stands on the floor
    apron, _ = _fill(F.blur(np.where(apron0, h0, 0.0), 2.0 / cell), apron0,
                     (p['apron_sigma'], 2.5 * p['apron_sigma'], 6.0 * p['apron_sigma'], 15.0 * p['apron_sigma']), cell)
    apron = F.blur(apron, p['apron_sigma'] / cell)
    wander = F.fbm(x, z, seed + 6, 140.0, 3)
    talus = np.minimum(d * np.tan(np.radians(p['talus_slope'])), p['talus_share'] * top0 * (1.0 + 0.6 * wander))
    lower = np.maximum(apron, talus)

    # 4. each plateau and the wall that falls from its rim
    rim_noise = F.fbm(x, z, seed + 1, p['rim_wavelength'], 4)
    xw, zw = F.warp(x, z, seed + 2, 90.0, 12.0)
    flute = F.ridged(xw, zw, seed + 3, p['flute_wavelength'], 4, sharp=2.0) - 0.5
    bed = p['bed_wander'] * F.fbm(x, z, seed + 4, 160.0, 3)
    relief = p['plateau_relief'] * F.fbm(x, z, seed + 5, p['plateau_relief_wavelength'], 3)
    held = np.zeros_like(h0)
    if gentle is not None and float(gentle.min()) < 90.0:
        # a marker's disc: 1 at the point, 0 where the limit is a wall's
        held = np.clip((90.0 - gentle) / (90.0 - float(gentle.min())), 0.0, 1.0)
    h = lower.copy()
    on_plateau = np.zeros_like(m0)
    wall = np.zeros_like(m0)

    # 3b. crags: the original's steep ground that stands over every plateau
    # (TLBMESAM's two peaks over its shelf) is no wall of theirs: a wall
    # falls from a rim, and this rises. It keeps the original's mass, in
    # the walls' own beds and ribs
    highest = max(float(h0[part].max()) for part in plateaus)
    steep_lab, steep_n = ndimage.label(m0 & ~gentle0)
    crag = np.zeros_like(m0)
    for k in range(1, steep_n + 1):
        piece = steep_lab == k
        if float(h0[piece].max()) > highest + p['crag_over'] * top0:
            crag |= piece
    crag_top = 0.0
    if crag.any():
        mass = F.blur(h0, p['crag_sigma'] / cell)
        crag_top = float(h0[crag].max())
        if mass[crag].max() > 0:
            rel = np.clip(mass / float(mass[crag].max()), 0.0, 1.0)
            mass = mass * (1.0 + (crag_top / float(mass[crag].max()) - 1.0) * rel ** 1.5)
        steepness = F.smoothstep(25.0, 50.0, F.slope_degrees(mass, cell))
        mass = mass + p['crag_ribs'] * p['flute_amp'] * flute * steepness
        k = (mass + bed) / p['bed_spacing']
        whole = np.floor(k)
        bedded = (whole + F.smootherstep(p['bench_share'], 1.0, k - whole)) * p['bed_spacing'] - bed
        # the beds on the steep ground alone, easing in from the crag's edge
        inside = F.smoothstep(0.0, 20.0, F.distance_inside(crag, cell))
        surface = mass + (bedded - mass) * steepness
        take = crag & (surface * inside > h)
        h = np.where(take, surface * inside + h * (1.0 - inside), h)
        wall |= take
    rows = []
    fit_d = wall_fit_reach(m0, m1, slope0, plateaus, cell, p) if p.get('wall_fit') is not None else None
    for part in plateaus:
        body = F.blur(part.astype(np.float64), p['plateau_sigma'] / cell) > 0.5
        if not body.any():
            continue
        # signed distance from the rim: negative on the plateau
        e = F.distance_outside(body, cell) - F.distance_inside(body, cell)
        height, _ = _fill(F.blur(np.where(part, h0, 0.0), 1.5 / cell) / np.maximum(F.blur(part.astype(np.float64), 1.5 / cell), 1e-6),
                          part, (p['plateau_mass_sigma'], 3.0 * p['plateau_mass_sigma'], 9.0 * p['plateau_mass_sigma'],
                                 30.0 * p['plateau_mass_sigma']), cell)
        height = F.blur(height, p['plateau_mass_sigma'] / cell) + relief
        # under a marker or a spawn the ground is the original's own: it
        # is placed at that height, and anything else is a drop or a burial
        height = np.where(part, height * (1.0 - held) + h0 * held, height)
        near = F.smoothstep(-2.0 * p['rim_wander'], 0.0, e)
        shift = p['rim_wander'] * 2.0 * rim_noise * near
        if p.get('rim_inside') or p.get('rim_bias'):
            # (`rim_inside`, `rim_bias`: off unless a recipe names them; `rim_held`)
            shift = rim_held(shift, near, p)
        if calm is not None:
            shift = shift * (1.0 - calm)
        ee = e + shift - p['rim_hold'] * held
        pw = p
        if p.get('wall_fit') is not None:
            # (`wall_fit`: off unless a recipe names it; `wall_fitted`)
            pw = {**p, **wall_fitted(ee, fit_d, height, cell, p)}
        face = F.smoothstep(0.0, 12.0, ee)
        ee = ee + p['flute_amp'] * (flute if calm is None else flute * (1.0 - calm)) * face
        fall = _fall(ee, bed, pw)
        surface = height - np.where(ee > 0.0, fall, 0.0)
        # a plateau is its own ground whatever stands over it (a crag's
        # blurred foot would bury a shelf's edge); its wall is where it is
        # the highest thing
        mine = (surface > h) | ((ee <= 0.0) & body)
        h = np.where(mine, surface, h)
        on_plateau |= mine & (ee <= 0.0)
        wall |= mine & (ee > 0.0)
        rows.append({'original_m2': float(part.sum() * cell * cell),
                     'height_m': [float(h0[part].min()), float(h0[part].max())]})
    # a wall is the wall only where the last plateau to claim it stands
    wall &= ~on_plateau

    # 5. the foot at the outline
    foot = p['foot'] * (1.0 + p['foot_wander'] * 1.6 * wander)
    h = np.where(fixed, 0.0, np.maximum(h, 0.0)) * F.smootherstep(0.0, np.maximum(foot, 6.0), d)

    # 6. rain on the apron alone: the plateaus and the walls hold
    before = h.copy()
    hard = fixed | on_plateau | wall
    loose = m1 & ~hard
    drops = int(p['drops_per_node'] * loose.sum())
    if drops > 0:
        start = np.where(loose, 0.15 + h / max(top0, 1e-6), 0.0)
        h = F.water_erosion(h, hard, cell, seed + 7, drops, start_weight=start, unit=p['rain_unit'],
                            capacity=p['rain_capacity'], erode=p['rain_erode'], deposit=p['rain_deposit'],
                            lifetime=p['rain_lifetime'], radius=p['rain_radius'])
    walk0 = F.blur(((slope0 <= p['walk_limit']) & apron0).astype(np.float64), 6.0 / cell)
    limit = np.where(loose, np.where(walk0 > 0.5, p['walk_slope'], 50.0), 89.0)
    if gentle is not None:
        limit = np.minimum(limit, gentle)
    limit = np.where(hard & ~on_plateau, 89.0, F.blur(limit, 3.0 / cell))
    h = F.scree_erosion(h, hard, limit, cell, rounds=p['scree_rounds'], rate=p['scree_rate'], rest=0.0)

    # 7. roughness on the wall, the caps, a breath of smoothing
    if p['rough_amp'] > 0:
        rough = p['rough_amp'] * wall * F.fbm(x, z, seed + 8, p['rough_wavelength'], 3)
        h = h + (rough if calm is None else rough * (1.0 - calm))
    cap = np.where(loose & (walk0 > 0.5), p['walk_cap'], 89.0)
    if gentle is not None:
        cap = np.minimum(cap, np.where(on_plateau, gentle, 89.0))
    h = F.slope_cap(h, fixed | wall, cap, cell)
    if p['soften'] > 0:
        h = np.where(fixed, 0.0, F.blur(h, p['soften'] / cell))
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))
    h *= F.smoothstep(0.0, 2.0, d)

    slope = F.slope_degrees(h, cell)
    flat = on_plateau & m1
    reached = F.reach((slope < p['walk_limit']) & m1, m1)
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
        'plateaus': rows,
        'plateau_original_m2': float(sum(part.sum() for part in plateaus) * cell * cell),
        'plateau_m2': float(flat.sum() * cell * cell),
        'plateau_slope_p95_deg': float(np.percentile(slope[flat], 95)) if flat.any() else 0.0,
        'wall_m2': float((wall & m1).sum() * cell * cell),
        'wall_slope_median_deg': float(np.median(slope[wall & m1])) if (wall & m1).any() else 0.0,
        'apron_original_m2': float(apron0.sum() * cell * cell),
        'crag_original_m2': float(crag.sum() * cell * cell),
        'crag_top_original_m': crag_top,
        'walkable_original_share': float(((slope0 <= p['walk_limit']) & m0).sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'walk_lost_share': float(((walk0 > 0.5) & loose & (slope > p['walk_limit'])).sum() / max(((walk0 > 0.5) & loose).sum(), 1)),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': (walk0 > 0.5) & m0,
        'rain_moved_m3': float(np.abs(h - before).sum() * cell * cell),
        'parts': {'plateau': on_plateau & m1, 'wall': wall & m1},
        'params': p,
    }
    return h, m1, report
