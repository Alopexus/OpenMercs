"""A mountain or a range made anew from the original's massing.

The original (63 to 158 flat triangles a piece) is read only as a blocking
guide: where the ground rises, how high, and where a Mech could walk. From
that a new surface is grown: the outline rounded, the mass smoothed, ridges
and spurs added along it, then rain and scree, which cut gullies, pile fans
at the foot and ease the foot into the floor.
"""
import numpy as np
from scipy import ndimage

from . import field as F

DEFAULTS = {
    # the outline: the original's footprint blurred by this (metres) and cut
    # at half, kept inside the original's (plus `outline_outside` metres)
    'outline_sigma': 9.0,
    'outline_outside': 0.0,
    # the outline then drawn in by this (metres), which rounds the notches
    # the blur cannot (it may not fill them: outside the original's
    # footprint the floor's relief is not flat)
    'outline_inset': 8.0,
    # the mass: the original's heights blurred by this
    'mass_sigma': 13.0,
    # each peak is lifted back to the original's height near it: within this
    # radius (metres; 0: off), by at most this factor, and only near the top
    # (the power: higher keeps the lift nearer the peak)
    'peak_radius': 30.0,
    'peak_most': 2.2,
    'peak_power': 2.5,
    # the peaks and cols back: this share of the difference between a finer
    # blur (metres) and the mass's
    'mass_contrast': 0.0,
    'mass_fine': 6.0,
    # above this share of the nearest peak's height (the highest ground
    # within the radius) the ground is crag, not walked (1: off)
    'crag_above': 1.0,
    'crag_radius': 70.0,
    # how far in from the outline the foot rises to the mass (metres)
    'foot': 34.0,
    'foot_power': 1.0,
    # and the least the foot is, whatever `foot` and its wander say (a ridge
    # 2 m high and 6 m across, lut2scn1's skid scar, has no 8 m to rise in)
    'foot_least': 8.0,
    # the foot's width wanders by this share either way
    'foot_wander': 0.45,
    # ridges: share of the local height, and their size
    'ridge_amp': 0.30,
    'ridge_wavelength': 150.0,
    'ridge_octaves': 5,
    'ridge_sharp': 2.0,
    'warp': 40.0,
    # a second, smaller set of spurs on the first
    'ridge2_amp': 0.0,
    'ridge2_wavelength': 55.0,
    # broad swells
    'swell_amp': 0.10,
    'swell_wavelength': 260.0,
    # rain
    'drops_per_node': 1.6,
    'rain_lifetime': 70,
    'rain_radius': 2.5,
    'rain_capacity': 4.0,
    'rain_erode': 0.3,
    'rain_deposit': 0.3,
    'rain_unit': 75.0,
    # the least load a drop carries (in the rain's own height unit): on
    # gentle ground, where a drop barely falls, it is all the drop takes and
    # leaves in the next hollow
    'rain_least': 0.01,
    # scree: the steepest slope left where a Mech could walk the original
    # and where it could not
    'walk_limit': 40.0,
    # the blur (metres) of the map of where a Mech could walk the original:
    # a face past the limit narrower than about twice this is read as walked
    # and capped as walked ground (lut4scn1's east bank: a lip of 44
    # degrees, 8 to 13 m across, eased under 40 at 6)
    'walk_blur': 6.0,
    'walk_slope': 36.0,
    'cliff_slope': 52.0,
    # the scree is brief: it eases the steepest ground and leaves the rest
    'scree_rounds': 120,
    'scree_rate': 0.5,
    # the slopes nothing passes after it (degrees): where the AI could walk
    # the original (it takes a face past 40 degrees for an obstacle; a
    # Mech's own body is stopped at 44.6), and elsewhere
    'walk_cap': 37.3,
    # the spur kept for the AI: its half width and the fall of its edge
    # (metres; 0 width: none), the scree's limit on it and its cap. A cap is
    # kept between neighbours in eight bearings, so 37.3 leaves no gradient
    # past 39.5 degrees
    'spur_width': 9.0,
    'spur_top': 0.85,
    'spur_fall': 12.0,
    'spur_slope': 35.0,
    'spur_cap': 37.3,
    'cliff_cap': 62.0,
    # a last blur (metres) that rounds crests and gully floors
    'soften': 1.2,
    # strata: benches on the steep ground (metres between beds, depth)
    'strata_amp': 0.0,
    'strata_spacing': 9.0,
    # fine roughness (metres) on steep ground
    'rough_amp': 0.35,
    'rough_wavelength': 7.0,
    # the summit against the original's (1 keeps it)
    'summit': 1.0,
    # (a group may name `held_capped`: the caps once more after the held ground is put back;
    # not a default here, so the params other recipes record are as before)
}


def summits_held(h, h0, m0, fixed, cell, spec, cap):
    """Each of the original's summits back at its own height (tra's 29 sand
    hills in one field: the blur, the ridges and the caps leave each a few
    metres to a sixth low or high, and `summit` answers only the highest).
    A summit is a top of the original blurred by `blur` metres, the highest
    within `radius` metres and at least `least` metres up; its height the
    original's highest within `blur` metres of it. The ground round each is
    lifted (or lowered) by a smooth bump centred on it, as wide as the
    difference asks for so it steepens no face by more than `lift_slope`
    degrees, and at least `round` metres; then the caps again (`cap`,
    degrees: ground only taken away, so no face passes them); `rounds`
    times, each from what the last left. Returns (heights, the summits as
    rows of x index, z index, height)."""
    ground = np.where(m0, h0, 0.0)
    soft = F.blur(ground, spec['blur'] / cell)
    size = int(2 * round(spec['radius'] / cell) + 1)
    top = (soft >= ndimage.maximum_filter(soft, size=size) - 1e-9) & (soft >= spec['least']) & m0
    lab, n = ndimage.label(top)
    if n == 0:
        return h, []
    near = ndimage.maximum_filter(ground, size=int(2 * round(spec['blur'] / cell) + 1))
    centres = ndimage.center_of_mass(top, lab, range(1, n + 1))
    heights = ndimage.maximum(near, lab, range(1, n + 1))
    steep = np.tan(np.radians(spec['lift_slope']))
    # (its height now: the highest within three quarters of `radius`, where the original has no higher top)
    look = max(1, int(round(0.75 * spec['radius'] / cell)))
    out = h.copy()
    for _ in range(int(spec.get('rounds', 3))):
        lift = np.zeros_like(out)
        for (cj, ci), top_m in zip(centres, heights):
            j, i = int(round(cj)), int(round(ci))
            diff = top_m - float(out[max(j - look, 0):j + look + 1, max(i - look, 0):i + look + 1].max())
            # (a smootherstep is at its steepest 15/8 of its height over its width)
            width = max(spec['round'], 1.875 * abs(diff) / steep)
            r = int(np.ceil(width / cell)) + 1
            j0, j1 = max(j - r, 0), min(j + r + 1, out.shape[0])
            i0, i1 = max(i - r, 0), min(i + r + 1, out.shape[1])
            jj, ii = np.mgrid[j0:j1, i0:i1]
            lift[j0:j1, i0:i1] += diff * (1.0 - F.smootherstep(0.0, width, np.hypot(jj - cj, ii - ci) * cell))
        out = np.where(fixed, out, np.maximum(out + lift, 0.0))
        out = F.slope_cap(out, fixed, cap, cell)
    return out, [[float(ci), float(cj), float(top_m)] for (cj, ci), top_m in zip(centres, heights)]


def notch_ground(m0, cell, width):
    """The ground outside the footprint `m0` in a narrow notch of its outline:
    what a closing of the footprint by `width`/2 metres fills, kept only where
    it reaches more than `width`/8 in from the closed outline (a notch, or a
    bay's sharp apex as TLAMNTNB's, not the sliver a closing leaves in any
    blunt re-entrant corner)."""
    r = 0.5 * width
    pad = int(np.ceil(r / cell)) + 2
    m = np.pad(m0, pad)
    grown = ndimage.distance_transform_edt(~m) * cell <= r
    closed = ndimage.distance_transform_edt(grown) * cell > r
    closed |= m
    fill = closed & ~m
    depth = ndimage.distance_transform_edt(closed) * cell
    lab, n = ndimage.label(fill)
    if n == 0:
        return np.zeros_like(m0)
    deep = ndimage.maximum(depth, lab, range(1, n + 1))
    keep = np.zeros(n + 1, dtype=bool)
    keep[1:] = np.asarray(deep) > 0.25 * r
    return keep[lab][pad:-pad, pad:-pad]


def notch_eased(cap, m0, grid, seed, spec, walk_cap):
    """A group's `notch` (TLAMNTNB's north face: its outline's narrow notch
    has its tip deep in the mountain, and the caps, which only take ground
    away, climbed from the floor there at the cliff's cap: a dead-straight
    slot with sheer walls). Within `reach` metres of the notch's ground
    (`notch_ground`, `width` metres), easing out over the far half, the cap
    is the walk's, wandering by `wander` degrees: the caps cut a flared,
    shallow re-entrant instead. Only ever lowers the cap. Returns (the cap,
    the notch's ground)."""
    cell = grid.cell
    reach = float(spec.get('reach', 60.0))
    notch = notch_ground(m0, cell, float(spec.get('width', 40.0)))
    if not notch.any():
        return cap, notch
    x, z = grid.xz()
    near = 1.0 - F.smootherstep(0.5 * reach, reach, F.distance_outside(notch, cell))
    eased = walk_cap + float(spec.get('wander', 3.0)) * F.fbm(x, z, seed + 9, 25.0, 3)
    return np.minimum(cap, cap * (1.0 - near) + eased * near), notch


def way_sector(grid, spec):
    """The weight in [0, 1] of a group's `way` (off unless it names one): the ground whose bearing from
    `centre` (x, z on the grid; 0 degrees toward +z, 90 toward +x) lies between `from` and `to` degrees, clockwise,
    easing to nothing over `fall` degrees outside them."""
    x, z = grid.xz()
    cx, cz = (float(v) for v in spec['centre'])
    bearing = np.degrees(np.arctan2(x - cx, z - cz)) % 360.0
    lo = float(spec['from']) % 360.0
    width = (float(spec['to']) - lo) % 360.0
    mid = (lo + 0.5 * width) % 360.0
    off = np.abs((bearing - mid + 180.0) % 360.0 - 180.0) - 0.5 * width
    return 1.0 - F.smootherstep(0.0, float(spec.get('fall', 8.0)), off)


def fall_noise(grid, m0, d, seed, across, down, wander):
    """Noise drawn out down the fall line of a mountain whose walls face out from its middle (the footprint's
    centroid): `across` metres its wavelength round the mountain, `down` metres down the walls (`d`: the
    distance in from the outline), the bearing wandering by `wander` degrees, so its crests and troughs run as
    ribs and gullies from the top to the foot. Read on a circle, so it has no seam. About -1 to 1."""
    x, z = grid.xz()
    jj, ii = np.nonzero(m0)
    cx, cz = float(x[jj, ii].mean()), float(z[jj, ii].mean())
    th = np.arctan2(x - cx, z - cz) + np.radians(wander) * F.fbm(x, z, seed + 21, 300.0, 3)
    ref = float(np.median(np.hypot(x[jj, ii] - cx, z[jj, ii] - cz)))
    r = ref + d * (across / down)
    return F.fbm(r * np.sin(th), r * np.cos(th), seed + 20, across, 3)


def ribs_of(walk0, m0, d, grid, seed, spec):
    """A group's `ribs` (off unless it names them): the cliffs' caps (and the scree's limits) raised and
    lowered by up to `amp` degrees in ribs and gullies down the fall line (`fall_noise`), fading in over `fade`
    metres from ground walked on the original. A cap is a cone from the outline wherever the mass stands over
    it, and one cap all round leaves a wall as plain as the original's planes (mou1scn1's T_1DSHLD, the
    owner's "relatively flat sides"); a cap that varies across the wall cuts gullies where it is low and stands
    buttresses where it is high. With `depth` (metres) the gullies are also cut into the ground that far, none
    at the foot (easing in over `foot` metres from the outline) or near walked ground. Returns (the degrees to
    add on the cliffs, the depth to take away)."""
    n = fall_noise(grid, m0, d, seed, float(spec.get('across', 70.0)), float(spec.get('down', 400.0)),
                   float(spec.get('wander', 8.0)))
    cliff = walk0 <= 0.5
    fade = F.smoothstep(0.0, float(spec.get('fade', 40.0)), F.distance_outside(~cliff, grid.cell))
    carve = (float(spec.get('depth', 0.0)) * F.smoothstep(0.0, 0.6, n) * fade * cliff
             * F.smoothstep(0.0, float(spec.get('foot', 60.0)), d))
    return float(spec.get('amp', 10.0)) * n * fade * cliff, carve


def way_held(g, fixed, grid, spec, base=None, ease=None, ribs=None):
    """A group's `way` (mou1scn1's T_1DSHLD: one sector of its north wall, 700 to 900 m of foot at 34 to 39
    degrees, is the only way up to its table; the kind's one way kept is a spur 20 m wide). In the sector
    (`way_sector`) the mass the detail is laid on is held under `slope` degrees (a slope cap from the outline,
    which only takes ground away), so the ridges and gullies ride on a surface a Mech walks and the caps after
    them, at the walk's (and under `cap` there), trim their crests and not the whole face; the ridges there are
    `detail` of their size. With `blur` (metres) the mass there is the original's heights (`base`) blurred by
    it and eased at the foot (`ease`), not the kind's wider blur, which rounds the table's edge down tens of
    metres; with `ribs` (metres) low ribs and gullies run down it (`ribs`: `fall_noise`). Returns (the mass,
    the sector's weight)."""
    w = way_sector(grid, spec)
    mass = g
    if spec.get('blur') and base is not None:
        mass = F.blur(base, float(spec['blur']) / grid.cell) * ease
    if spec.get('ribs') and ribs is not None:
        mass = mass + float(spec['ribs']) * ribs * ease
    capped = F.slope_cap(np.where(fixed, 0.0, np.maximum(mass, 0.0)), fixed, float(spec.get('slope', 33.0)), grid.cell)
    return g * (1.0 - w) + capped * w, w


def table_held(h, fixed, cap, cell, held):
    """A held table (a group's `table`, built by `build.table_of`; off unless a group names it): nothing of
    the kind's ground stands over the table's plane carried out past its edge (`ceiling`), the table's own
    heights (`target`) are put back by the weight `w`, and the caps then run once more with the held ground
    (`hard`) fixed: the table's edge rounds down into the wall band, never a lip over it. Ground is only ever
    taken away by the caps."""
    h = np.minimum(h, held['ceiling'])
    h = h * (1.0 - held['w']) + held['target'] * held['w']
    capped = F.slope_cap(h, fixed | held['hard'], F.blur(cap, 3.0 / cell), cell)
    if held.get('keep') is None:
        return capped
    # (`keep`: where the caps may not round the edge (near what stands on the table, and past the roll's reach) the
    # held table eased back over the rounded one, so the roll ends in a slope and not in a step)
    return capped * (1.0 - held['keep']) + h * held['keep']


def held_capped(h, fixed, cap, cell, ceiling):
    """The caps over again once the held ground is put back: a level top held whole (`hold_above`) meets
    the kind's ground at whatever height the ridges and rain left it, and the step at its rim may pass the
    walk (iva1scn1's table mountains: a rim 5 to 100 m over the skirt beside it, no way onto the top). So
    nothing stands over the held top (`ceiling`, its height: the kind's ground over it beside the rim is
    cut level with it) and the caps run again. Ground is only taken away, so the rim rounds down into the
    skirt and the top inside it stays level."""
    return F.slope_cap(np.minimum(h, ceiling), fixed, F.blur(cap, 3.0 / cell), cell)


# the slope (degrees) nothing on an `air` band is held to: none
AIR_FREE = 89.0


# a group's `base` (off unless a group names it): the kind's detail grown on
# the relief over a smooth base, not on the height over the floor
BASE = {
    # the base: the original's heights blurred by this (metres)
    'length': 150.0,
    # the detail's size: the relief over the base (where the ground stands
    # over its base, and `below` of it where under: a bench's foot under a
    # crest is no form, and noise there leaves closed hollows the rain fills
    # level), blurred by `spread` metres, plus `least` metres everywhere (a
    # bench's breath of roughness)
    'spread': 20.0,
    'below': 0.25,
    'least': 2.0,
    # the crags' rule reads the relief: no ground is crag where the relief's
    # top near it is under this (metres)
    'crag_least': 20.0,
    # the original's summit held: the highest ground of the footprint within
    # `summit_radius` metres of the original's top lifted back to its height
    # (0: off), the lift kept near the top by `summit_power`
    'summit_radius': 90.0,
    'summit_power': 3.0,
    # each kept form (`forms`) softened by this blur (metres) and eased into
    # the new ground over `form_fall` metres outside its disc
    'form_soften': 2.0,
    'form_fall': 20.0,
    # the least on level ground (metres; None: off, `least` everywhere): where
    # the original lies within `level_slope` degrees of level (lut4scn1's east
    # plateau, 841 ha dead level at 97.24 m) the breath of roughness is this,
    # eased in over `level_inset` metres from the level ground's edge
    # (`least_of`)
    'level_least': None,
    'level_slope': 0.5,
    'level_inset': 40.0,
    # the base blurred over the footprint alone (False: the ground outside
    # it read as the floor, as before): a border in the air (`air`) leaves
    # level ground standing 97 m over the floor at the border, and a blur that
    # reads the floor past it stands the base 25 m under the ground there, so
    # 300 m of a plateau were sized as relief (`masked_blur`)
    'masked': False,
}


def masked_blur(field, mask, sigma_cells):
    """`field` blurred over `mask` alone (the mean of its own nodes near
    each); outside the mask as near it."""
    weight = F.blur(mask.astype(np.float64), sigma_cells)
    return F.blur(np.where(mask, field, 0.0), sigma_cells) / np.maximum(weight, 1e-6)


def least_of(h0, m0, cell, spec):
    """The base's least roughness a node (a group's `base` with
    `level_least`): `least` where the original slopes, `level_least` on its
    level ground, eased over `level_inset` metres in from that ground's
    edge."""
    level = m0 & (F.slope_degrees(np.where(m0, h0, 0.0), cell) < spec['level_slope'])
    inset = F.smoothstep(0.0, spec['level_inset'], F.distance_inside(level, cell))
    return spec['least'] + (spec['level_least'] - spec['least']) * inset


def based(g, h0, m0, d, shape, swell, cell, p, spec):
    """The ridges, spurs and swell sized by the relief over a smooth base
    (a group's `base`): a bench far up stays a bench with a breath of
    roughness, a pyramid, a peak or a bank's lip carries the detail. Returns
    (heights, the original's base)."""
    if spec.get('masked'):
        base0 = masked_blur(h0, m0, spec['length'] / cell)
        relief = g - masked_blur(g, m0, spec['length'] / cell)
    else:
        base0 = F.blur(np.where(m0, h0, 0.0), spec['length'] / cell)
        relief = g - F.blur(g, spec['length'] / cell)
    least = spec['least'] if spec.get('level_least') is None else least_of(h0, m0, cell, spec)
    size = F.blur(np.maximum(relief, 0.0) + spec['below'] * np.maximum(-relief, 0.0), spec['spread'] / cell) + least
    foot = F.smoothstep(0.0, p['foot'], d)
    return g + size * (shape + p['swell_amp'] * swell) * foot, base0


def crags_on_base(walk0, h0, m0, base0, cell, p, spec):
    """The crags' rule on the relief over the base (a group's `base`): above
    `crag_above` of the relief's top near it the ground need not be walked,
    where that top is `crag_least` metres or more."""
    rel0 = np.where(m0, h0 - base0, 0.0)
    size = int(2 * round(p['crag_radius'] / cell) + 1)
    peak = F.blur(ndimage.maximum_filter(rel0, size=size), p['crag_radius'] * 0.3 / cell)
    crag = F.smoothstep(p['crag_above'] - 0.08, p['crag_above'] + 0.08, rel0 / np.maximum(peak, 1e-3))
    tall = F.smoothstep(0.5 * spec['crag_least'], spec['crag_least'], peak)
    return walk0 * (1.0 - crag * tall)


def forms_kept(h, h0, m0, grid, forms, spec):
    """Small forms of the original kept (a group's `keep_forms`: lut3scn1's
    three ring walls, 1 to 9 m high on the west ramp): inside each disc (x,
    z, radius on `grid`) the original less its base, softened, stands on the
    new ground's own base, eased out over `form_fall` metres."""
    cell = grid.cell
    x, z = grid.xz()
    ground0 = np.where(m0, h0, 0.0)
    form = F.blur(ground0 - F.blur(ground0, spec['length'] / cell), spec['form_soften'] / cell)
    for f in forms:
        if len(f) > 3 and f[3]:
            # a disc's `round`: the kept form smoothed round its middle
            form = form_rounded(form, grid, f[0], f[1], f[2], f[2] + spec['form_fall'], f[3])
    target = F.blur(h, spec['length'] / cell) + form
    w = np.zeros_like(h)
    for fx, fz, radius, *_ in forms:
        r = np.hypot(x - fx, z - fz)
        w = np.maximum(w, 1.0 - F.smootherstep(radius, radius + spec['form_fall'], r))
    w = np.where(m0, w, 0.0)
    return h * (1.0 - w) + target * w, w


def form_rounded(form, grid, fx, fz, radius, reach, bearing):
    """A kept form smoothed round its disc's middle (a `keep_forms` disc's
    `round`, degrees; off unless a disc names it): the original's rings are
    polygons (an octagon stays an octagon), so each bearing's profile out
    from the middle is set with its wall's crest (the middle of the ground
    standing over half the bearing's highest, within `radius`) on that
    crest's line smoothed along the bearing, and the profiles are then
    averaged along the bearing, both by a Gaussian of `bearing`/2 degrees: a
    hexagon's corners go and its wall stays a wall at its height. Nodes
    within `reach` of the middle change; the middle itself does not move.
    Returns the form."""
    cell = grid.cell
    nr = int(np.ceil(reach / cell)) + 3
    rs = np.arange(nr) * cell
    nt = max(64, int(np.ceil(2.0 * np.pi * reach / cell)))
    th = np.arange(nt) * (2.0 * np.pi / nt)
    rr, tt = np.meshgrid(rs, th)

    def at(field, qx, qz):
        return ndimage.map_coordinates(field, [(qz - grid.z0) / cell, (qx - grid.x0) / cell], order=1, mode='nearest')

    polar = at(form, fx + rr * np.cos(tt), fz + rr * np.sin(tt))
    inner = rs <= radius
    prof = polar[:, inner]
    w = np.maximum(prof - 0.5 * prof.max(axis=1, keepdims=True), 0.0)
    has = w.sum(axis=1) > 1e-9
    if not has.any():
        return form
    crest = np.where(has, (w * rs[inner]).sum(axis=1) / np.maximum(w.sum(axis=1), 1e-9), 0.0)
    crest = np.where(has, crest, float(crest[has].mean()))
    sigma = np.radians(0.5 * bearing) / (2.0 * np.pi / nt)
    line = ndimage.gaussian_filter1d(crest, sigma, mode='wrap')
    # each profile moved out or in to the smooth line (the middle kept still)
    shift = (crest - line)[:, None] * np.clip(rr / np.maximum(0.5 * line[:, None], cell), 0.0, 1.0)
    aligned = ndimage.map_coordinates(polar, [np.repeat(np.arange(nt, dtype=np.float64)[:, None], nr, axis=1),
                                              np.clip((rr + shift) / cell, 0.0, nr - 1.0)], order=1, mode='nearest')
    smooth = ndimage.gaussian_filter1d(aligned, sigma, axis=0, mode='wrap')
    smooth = np.vstack([smooth, smooth[:1]])
    # back on the grid
    i0 = max(int(np.floor((fx - reach - grid.x0) / cell)), 0)
    i1 = min(int(np.ceil((fx + reach - grid.x0) / cell)) + 1, grid.nx)
    j0 = max(int(np.floor((fz - reach - grid.z0) / cell)), 0)
    j1 = min(int(np.ceil((fz + reach - grid.z0) / cell)) + 1, grid.nz)
    if i1 <= i0 or j1 <= j0:
        return form
    gx = grid.x0 + np.arange(i0, i1) * cell
    gz = grid.z0 + np.arange(j0, j1) * cell
    bx, bz = np.meshgrid(gx - fx, gz - fz)
    br = np.hypot(bx, bz)
    bt = np.mod(np.arctan2(bz, bx), 2.0 * np.pi) / (2.0 * np.pi / nt)
    new = ndimage.map_coordinates(smooth, [bt, br / cell], order=1, mode='nearest')
    out = form.copy()
    box = out[j0:j1, i0:i1]
    out[j0:j1, i0:i1] = np.where(br <= reach, new, box)
    return out


def summit_held(h, h0, m0, grid, spec):
    """The original's summit kept (a group's `base`): the highest new ground
    of the original's footprint (and a node past its edge, where a
    border in the air takes its height) within `summit_radius` of the
    original's top is brought to its height, lifted or lowered, the change
    falling off with the distance and gathered at the top (a share of the
    height to `summit_power`), so the crags under it keep their shape.
    Returns (heights, the factor at the top)."""
    ground0 = np.where(m0, h0, 0.0)
    top0 = float(ground0.max())
    j, i = np.unravel_index(int(np.argmax(ground0)), ground0.shape)
    x, z = grid.xz()
    r = np.hypot(x - x[j, i], z - z[j, i])
    near = ndimage.binary_dilation(m0) & (r <= spec["summit_radius"])
    top = float(h[near].max()) if near.any() else 0.0
    if top <= 0.0 or top == top0:
        return h, 1.0
    k = top0 / top
    fall = 1.0 - F.smoothstep(0.5 * spec['summit_radius'], 2.0 * spec['summit_radius'], r)
    share = np.clip(h / top, 0.0, 1.0) ** spec['summit_power']
    return h * (1.0 + (k - 1.0) * share * fall), k


def carried(h0, m0, air):
    """The original's ground carried out over `air` (nodes outside the
    footprint, past its borders that end in the air): each such node takes
    the height of the footprint's node nearest it. Returns (heights,
    footprint with the band)."""
    _, (jj, ii) = ndimage.distance_transform_edt(~m0, return_indices=True)
    return np.where(air, h0[jj, ii], h0), m0 | air


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None, air=None, base=None,
               forms=None, table_hold=None):
    """`h0`, `m0`: the original's heights and footprint on `grid`. `keep`:
    an optional (weight field in [0, 1]) where 1 holds the original's
    surface (a structure's pad). `gentle`: an optional field of slope limits
    in degrees (a marker or a spawn stands there), taken where lower than
    the walk's. `clear`: an optional mask the new sheet leaves bare (a
    structure standing on the floor against the mountain: it gets flat
    ground round it). `air`: an optional band of nodes outside the
    footprint past its borders that end in the air (`build.air_of`, off
    unless a group names `air`): the original's ground is carried out over
    it (`carried`), so the outline, the mass and the foot are grown as if
    the ground went on, and nothing eases down at those borders; the band
    is no floor a way up may end on. The footprint handed back holds the
    band: the caller cuts it at the original's edge (`build.air_cliff`).
    `base`: an optional spec (`BASE`'s keys; off unless a group names
    `base`): the ridges, spurs, swell and the crags' rule sized by the relief
    over a smooth base (`based`, `crags_on_base`) and the original's summit
    held (`summit_held`). `forms`: optional discs (x, z, radius on `grid`,
    and optionally a `round` in degrees: `form_rounded`) where the
    original's own small form is kept (`forms_kept`; a group's
    `keep_forms`). `table_hold`: an optional held table (`table_held`; a
    group's `table`, off unless it names one).
    Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    bp = None if base is None and forms is None else {**BASE, **(base or {})}
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'mountain')
    # the original's own footprint and heights, for what is walked and reported
    own_h0, own_m0 = h0, m0
    if air is not None:
        h0, m0 = carried(h0, m0, air)

    # 1. the outline
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    allowed = m0 if p['outline_outside'] <= 0 else F.distance_outside(m0, cell) <= p['outline_outside']
    m1 = (soft > 0.5) & allowed & foot0
    if p['outline_inset'] > 0:
        m1 = F.distance_inside(m1, cell) > p['outline_inset']
    if keep is not None:
        m1 |= (keep > 0) & m0
    # islands smaller than a hillock are dropped
    labels, n = ndimage.label(m1)
    if n > 1:
        sizes = ndimage.sum(m1, labels, range(1, n + 1))
        for k, size in enumerate(sizes, start=1):
            if size * cell * cell < 400.0:
                m1[labels == k] = False
    # never nearer the original's own edge than a metre: the border is cut
    # between nodes, and outside the footprint the floor is not flat
    m1 &= F.distance_inside(m0, cell) >= max(1.0, 2.0 * cell)
    d = F.distance_inside(m1, cell)
    fixed = ~m1

    # 2. the mass
    g = F.blur(np.where(m0, h0, 0.0), p['mass_sigma'] / cell)
    if p['mass_contrast'] > 0:
        # the peaks and cols the blur wore away, put back at a smaller blur:
        # a range keeps its skyline, without the facets' edges
        fine = F.blur(np.where(m0, h0, 0.0), p['mass_fine'] / cell)
        g = np.maximum(g + p['mass_contrast'] * (fine - g), 0.0)
    top0 = float(h0.max())
    lift = top0 * p['summit'] / max(float(g.max()), 1e-6)
    rel = g / max(float(g.max()), 1e-6)
    g = g * (1.0 + (lift - 1.0) * rel ** 1.5)
    foot = p['foot'] * (1.0 + p['foot_wander'] * 1.6 * F.fbm(x, z, seed + 6, 170.0, 3))
    # each peak back to its own height: the blur that takes the facets away
    # also flattens a range's separate tops into one dome
    if p['peak_radius'] > 0:
        size = int(2 * round(p['peak_radius'] / cell) + 1)
        top_was = F.blur(ndimage.maximum_filter(np.where(m0, h0, 0.0), size=size), p['peak_radius'] * 0.4 / cell)
        top_is = F.blur(ndimage.maximum_filter(g, size=size), p['peak_radius'] * 0.4 / cell)
        ratio = np.clip(top_was / np.maximum(top_is, 1e-3), 1.0, p['peak_most'])
        near_top = np.clip(g / np.maximum(top_is, 1e-3), 0.0, 1.0) ** p['peak_power']
        g = g * (1.0 + (ratio - 1.0) * near_top)
    ease = F.smootherstep(0.0, np.maximum(foot, p['foot_least']), d) ** p['foot_power']
    g *= ease
    way_w = None
    if p.get('way'):
        # a group's `way` (off unless it names one): a sector kept a way up across its width
        w_spec = p['way']
        g, way_w = way_held(g, fixed, grid, w_spec, base=np.where(m0, h0, 0.0), ease=ease,
                            ribs=fall_noise(grid, m0, d, seed + 30, float(w_spec.get('ribs_across', 80.0)),
                                            float(w_spec.get('ribs_down', 400.0)), 8.0) if w_spec.get('ribs') else None)
    rel = g / max(float(g.max()), 1e-6)

    # 3. ridges and swells, as a share of the height so the foot stays down
    xw, zw = F.warp(x, z, seed, 230.0, p['warp'])
    r = F.ridged(xw, zw, seed + 1, p['ridge_wavelength'], p['ridge_octaves'], sharp=p['ridge_sharp'])
    swell = F.fbm(x, z, seed + 2, p['swell_wavelength'], 3)
    body = F.smoothstep(0.03, 0.45, rel)
    shape = p['ridge_amp'] * (r - 0.55) * 2.0
    if p['ridge2_amp'] > 0:
        r2 = F.ridged(xw, zw, seed + 7, p['ridge2_wavelength'], 4, sharp=2.2)
        shape = shape + p['ridge2_amp'] * (r2 - 0.5) * 2.0
    if way_w is not None:
        shape = shape * (1.0 - way_w * (1.0 - float(p['way'].get('detail', 1.0))))
    if table_hold is not None and table_hold.get('calm') is not None:
        # (a group's `table` with `calm`: no ridge cut into the wall's top where it meets the held table, or the
        # table stood tens of metres over it)
        shape = shape * (1.0 - table_hold['calm'])
    if base is None:
        h = g * (1.0 + shape * body + p['swell_amp'] * swell)
    else:
        h, base0 = based(g, h0, m0, d, shape, swell, cell, p, bp)
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))

    # where a Mech could walk the original, by its own faces
    slope0 = F.slope_degrees(np.where(m0, h0, 0.0), cell)
    walk0 = F.blur((slope0 <= p['walk_limit']).astype(np.float64), p['walk_blur'] / cell)
    if p['crag_above'] < 1.0 and base is not None:
        walk0 = crags_on_base(walk0, h0, m0, base0, cell, p, bp)
    elif p['crag_above'] < 1.0:
        # the tops of a range are its crags whatever the original's faces
        # there: above this share of the height of the peak nearest, the
        # ground need not be walked
        size = int(2 * round(p['crag_radius'] / cell) + 1)
        peak = F.blur(ndimage.maximum_filter(np.where(m0, h0, 0.0), size=size), p['crag_radius'] * 0.3 / cell)
        walk0 = walk0 * (1.0 - F.smoothstep(p['crag_above'] - 0.08, p['crag_above'] + 0.08,
                                            np.where(m0, h0, 0.0) / np.maximum(peak, 1e-3)))
    # one way up kept: the shortest way from the shoulder of the ground the
    # AI could walk to on the original (faces under its 40 degrees, joined
    # to the floor; the shoulder a share of that ground's height, so the
    # summit over it can stay a crag at its own height) down to the floor
    # stays a spur it can walk, crags or no
    spur = np.zeros_like(h0)
    reach_top0 = 0.0
    if p['spur_width'] > 0:
        # (with an `air` band the way runs on the original's own footprint and
        # ends on the floor, never on the band, which stands in the air)
        way, _, reach_top0 = F.way_down((slope0 < p['walk_limit']) & own_m0,
                                        own_m0 if air is None else own_m0 | air,
                                        np.where(own_m0, own_h0, 0.0), p['spur_top'])
        if way.any():
            off = ndimage.distance_transform_edt(~way) * cell
            spur = 1.0 - F.smootherstep(p['spur_width'], p['spur_width'] + p['spur_fall'], off)
            walk0 = np.maximum(walk0, spur)
    if way_w is not None:
        # (the sector is walked ground whatever the crags' rule says)
        walk0 = np.maximum(walk0, way_w)
    limit = np.where(walk0 > 0.5, p['walk_slope'], p['cliff_slope'])
    limit = limit * (1.0 - spur) + np.minimum(limit, p['spur_slope']) * spur
    rib = None
    if p.get('ribs'):
        # a group's `ribs` (off unless it names them): the cliffs' limits and caps vary down the fall line
        rib, carve = ribs_of(walk0, m0, d, grid, seed, p['ribs'])
        limit = limit + rib
        if p['ribs'].get('above_original') is not None:
            limit = np.where(walk0 <= 0.5, np.maximum(limit, F.blur(slope0, 4.0 / cell) + float(p['ribs']['above_original'])), limit)
        h = np.where(fixed, 0.0, np.maximum(h - carve, 0.0))
    limit = F.blur(limit, 4.0 / cell)
    if gentle is not None:
        limit = np.minimum(limit, gentle)
    if air is not None:
        # nothing slides or is capped over the band: it is cut away, and its
        # own foot on the floor would pull the ground at the edge down
        limit = np.where(air, AIR_FREE, limit)

    # 4. strata on the steep ground: beds a few metres apart, the soft ones
    # recessed, so a cliff reads as rock
    if p['strata_amp'] > 0:
        bed = (h + 3.0 * F.fbm(x, z, seed + 5, 120.0, 3)) / p['strata_spacing']
        step = bed - np.floor(bed)
        bench = F.smoothstep(0.55, 0.95, step) - step
        steep = F.smoothstep(30.0, 45.0, F.slope_degrees(h, cell))
        h = h + p['strata_amp'] * p['strata_spacing'] * bench * steep * body
        h = np.where(fixed, 0.0, np.maximum(h, 0.0))

    # 5. rain first: it cuts the gullies and spurs a mountain is read by
    # and piles fans at the foot
    before = h.copy()
    drops = int(p['drops_per_node'] * m1.sum())
    start = rel + 0.15
    if way_w is not None:
        # (a group's `way`: `rain` of the drops start there, so few gullies cut its walked ground)
        start = start * (1.0 - way_w * (1.0 - float(p['way'].get('rain', 1.0))))
    if drops > 0:
        h = F.water_erosion(h, fixed, cell, seed + 3, drops, start_weight=start,
                            unit=p['rain_unit'], capacity=p['rain_capacity'], erode=p['rain_erode'],
                            deposit=p['rain_deposit'], lifetime=p['rain_lifetime'], radius=p['rain_radius'],
                            min_capacity=p['rain_least'])
    # the summit back to its height (rain wears the tops down). With a
    # `base` the whole field is not scaled for it (the bench far up would
    # rise with the summit's share): `summit_held` lifts the top alone
    if h.max() > 0 and base is None:
        k = top0 * p['summit'] / float(h.max())
        h = h * (1.0 + (k - 1.0) * (h / float(h.max())))
    # a little scree: the steepest ground slides, the gullies keep their shape
    h = F.scree_erosion(h, fixed, limit, cell, rounds=p['scree_rounds'], rate=p['scree_rate'], rest=0.0)
    form_w = None
    if forms:
        # the original's small forms kept (a group's `keep_forms`), the
        # markers' rule and the caps over them as everywhere
        h, form_w = forms_kept(h, own_h0, own_m0, grid, forms, bp)
        h = np.where(fixed, 0.0, np.maximum(h, 0.0))

    # 6. fine roughness where it is steep
    if p['rough_amp'] > 0:
        steep = F.smoothstep(18.0, 40.0, F.slope_degrees(h, cell))
        rough = p['rough_amp'] * steep * (1.0 - spur) * F.fbm(x, z, seed + 4, p['rough_wavelength'], 3) * F.smoothstep(0.0, 12.0, d)
        if way_w is not None:
            # (a group's `way`: its roughness `rough` of the kind's, so a coarse mesh does not stand faces past
            # the walk on it)
            rough = rough * (1.0 - way_w * (1.0 - float(p['way'].get('rough', 1.0))))
        h = h + rough

    # the caps nothing passes: where a Mech could walk the original its feet
    # still hold; elsewhere a cliff is a cliff but not a wall. Ground is only
    # taken away, so the gullies stay
    cap = np.where(walk0 > 0.5, p['walk_cap'], p['cliff_cap'])
    cap = cap * (1.0 - spur) + np.minimum(cap, p['spur_cap']) * spur
    if rib is not None:
        cap = cap + rib
        if p['ribs'].get('above_original') is not None:
            # (a cap nowhere under the original's own face there, and a margin: a cliff steeper than every cap
            # was cut back from its foot, and its top stood tens of metres under the table it meets)
            cap = np.where(walk0 <= 0.5, np.maximum(cap, F.blur(slope0, 4.0 / cell) + float(p['ribs']['above_original'])), cap)
    if way_w is not None and p['way'].get('cap'):
        cap = np.where(way_w > 0.5, np.minimum(cap, float(p['way']['cap'])), cap)
    notch = None
    if p.get('notch'):
        # a group's `notch` (off unless it names one): the walk's cap round an outline's narrow notch
        cap, notch = notch_eased(cap, own_m0, grid, seed, p['notch'], p['walk_cap'])
    if gentle is not None:
        cap = np.minimum(cap, gentle)
    cap_raw = cap
    cap = F.blur(cap, 3.0 / cell)
    if air is not None:
        cap = np.where(air, AIR_FREE, cap)
    h = F.slope_cap(h, fixed, cap, cell)
    # a group's `summits` (off unless it names them): each summit at its own height
    held = None
    if p.get('summits'):
        h, held = summits_held(h, h0, m0, fixed, cell, p['summits'], cap)
    # a breath of smoothing, so no crest or gully floor is a knife's edge
    if p['soften'] > 0:
        h = np.where(fixed, 0.0, F.blur(h, p['soften'] / cell))
    if way_w is not None and p['way'].get('soften'):
        # (a group's `way`: its walked ground softened by `soften` metres more, so no small saddle of the mesh
        # stands a face past the walk)
        h = np.where(fixed, 0.0, h * (1.0 - way_w) + F.blur(h, float(p['way']['soften']) / cell) * way_w)
    summit_lift = None
    if base is not None and bp['summit_radius'] > 0:
        h, summit_lift = summit_held(h, own_h0, own_m0, grid, bp)

    # 7. what is held as the original's
    if keep is not None:
        h = h * (1.0 - keep) + np.where(m0, h0, 0.0) * keep
        if p.get('held_capped'):
            h = held_capped(h, fixed, cap_raw, cell, float(np.where(m0, h0, 0.0)[keep >= 0.999].max(initial=0.0)))
    if table_hold is not None:
        # a group's `table` (off unless it names one): the tilted table held, its edge rounding down
        h = table_held(h, fixed, cap_raw, cell, table_hold)
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))
    edge = F.smoothstep(0.0, 2.0, d)
    h *= edge if keep is None else np.maximum(edge, keep)

    slope = F.slope_degrees(h, cell)
    reached = F.reach((slope < p['walk_limit']) & m1, m1 if air is None else m1 | air)
    report = {
        'reach_top_original_m': reach_top0,
        'reach_top_m': float(h[reached].max()) if reached.any() else 0.0,
        'summit_original_m': top0,
        'summit_m': float(h.max()),
        'footprint_original_m2': float(own_m0.sum() * cell * cell),
        'footprint_m2': float(m1.sum() * cell * cell),
        'outside_original_m': float(F.distance_outside(own_m0, cell)[m1].max()) if m1.any() else 0.0,
        'volume_original_m3': float(np.where(own_m0, own_h0, 0.0).sum() * cell * cell),
        'volume_m3': float(h.sum() * cell * cell),
        'walkable_original_share': float(((slope0 <= p['walk_limit']) & own_m0).sum() / max(own_m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'walk_lost_share': float(((walk0 > 0.5) & m1 & (slope > p['walk_limit'])).sum() / max(((walk0 > 0.5) & m1).sum(), 1)),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': (walk0 > 0.5) & own_m0,
        'rain_moved_m3': float(np.abs(h - before).sum() * cell * cell),
        'params': p,
        **({'summits_held': held} if held is not None else {}),
        **({'notch_m2': float(notch.sum() * cell * cell)} if notch is not None else {}),
        **({'way_m2': float(((way_w > 0.5) & m1).sum() * cell * cell)} if way_w is not None else {}),
    }
    if bp is not None:
        report['base'] = {**bp, **({'summit_lift': float(summit_lift)} if summit_lift is not None else {}),
                          **({'form_nodes': int((form_w > 0.999).sum())} if form_w is not None else {})}
    return h, m1, report
