"""A rock pinnacle made anew from the original's massing: a trunk standing
out of a skirt, with shelves.

rog1scn1's T_1SPIRA is neither a mountain nor a field of pillars: one
leaning four-sided trunk 112 m high and some 20 m through, a spike for a
crown, standing on a root flare 88 by 69 m that reaches 28 m up it; and
five ledges (T_1LDGA to E, upside-down pyramids 9 to 13 m across, flat on
top) stuck to the trunk between 44 and 82 m, which a Mech with jump jets
can stand on. The owner, of the original (checklist 30): "large geometric
tree-like structures"; and his choice for the remake (checklist 31): natural
rock pinnacles from the pillar kind, the five ledges rebuilt as rock shelves
at their heights.

The pillar kind (`pillar.py`) reads the whole footprint as one column and
shapes only its rim, so of a spire it makes a smooth blurred copy on a low
wall. Here the original is taken in two parts:

- **the trunk**: where the original stands over `skirt_under`, shaped as a
  pillar is: its outline rounded and drawn in by a wander and by flutes,
  its wall all but sheer in beds with a bench between, its top the
  original's heights blurred with a broken crown, the summit the
  original's;
- **the skirt**: the original's flare under that height, blurred, roughened
  and brought down to the floor at the footprint's edge, so the rock rises
  from the ground as scree and broken footing and the trunk stands out of
  it.

**A shelf** is a bench of the trunk: the ledge's own footprint, widened by
`shelf_grow` (the rim's wander and flutes take about that much back) and
joined to the trunk's outline, standing level at the ledge's own height
with the trunk's kind of wall under it. One height over each point, so a
shelf is a buttress that reaches down to the skirt, not a bracket: a
shoulder of the pinnacle. Its level top is exactly the ledge's height, for
the feet that land on it.

**The ledge's own sheet** (the archive places each ledge by itself, so each
wants a package or its pyramid is still drawn) is a cap: a slab of the
bench's level top, drawn in a little from its rim, its upper face at the
ledge's own height and its edge bevelled down into the rock (`build.py`,
the recipe's `cap`). The spire's sheet is whole under it. The two are
placed apart: `RULE` 108 sets a spire down 27 cm and leaves its ledges, so
a cap may stand that much proud of its bench, which is why it is a slab
with sides and not a cut-out of the one surface.
"""
import numpy as np
from scipy import ndimage

from . import field as F

DEFAULTS = {
    # the original under this height (metres) is the skirt, over it the trunk
    'skirt_under': 30.0,
    # the trunk's outline: as the pillar kind's
    'outline_sigma': 1.2,
    'outline_inset': 0.3,
    'rim_wander': 2.0,
    'rim_wavelength': 11.0,
    'flute_amp': 1.2,
    'flute_wavelength': 4.0,
    # the trunk's wall
    'wall_slope': 86.0,
    'bed_spacing': 13.0,
    'bench': 0.8,
    # the trunk's top
    'top_sigma': 1.5,
    'crown_amp': 0.05,
    'crown_wavelength': 5.0,
    # a shelf: its footprint widened by this (metres); one that hangs under
    # a higher shelf is stepped out from the trunk by no more than this
    'shelf_grow': 3.0,
    'shelf_step_most': 30.0,
    # the skirt: the flare blurred by this (metres), roughened by this much
    # at this size, and brought to the floor over this much at the outline
    'skirt_sigma': 2.5,
    'skirt_rough': 1.4,
    'skirt_wavelength': 9.0,
    'skirt_edge': 5.0,
    # the footprint drawn in from the original's by this (metres), so the
    # new outline lies inside it
    'skirt_inset': 0.6,
    # what the AI walks (degrees), for the report
    'walk_limit': 40.0,
}


def _grown(mask, metres, cell):
    """`mask` and every node within `metres` of it."""
    return mask | (F.distance_outside(mask, cell) <= metres)


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None, shelves=()):
    """As `pillar.synthesise`; `shelves` a list of (name, footprint mask,
    height in metres over the floor). Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'spire')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())

    # the trunk's massing: the original over the skirt, and the shelves
    trunk0 = m0 & (h0 > p['skirt_under'])
    if not trunk0.any():
        raise ValueError(f"no trunk found: nothing of the sheet stands over {p['skirt_under']} m")
    core0 = trunk0.copy()
    hc = np.where(trunk0, h0, 0.0)
    lobes = []
    axis = (float(x[trunk0].mean()), float(z[trunk0].mean()))
    # which way the grid's rows and columns run
    along_x = np.array([x[1, 0] - x[0, 0], x[0, 1] - x[0, 0]])
    along_z = np.array([z[1, 0] - z[0, 0], z[0, 1] - z[0, 0]])
    taken = np.zeros_like(m0)
    stepped = {}
    # the highest first: a lower ledge gives way to a higher one's bench
    for name, mask, top in sorted(shelves, key=lambda s: -s[2]):
        # **A ledge that hangs under another** (T_1LDGB, 40 m up, lies under
        # T_1LDGD at 76 m): one height over each point cannot hold both, so
        # the lower is stepped out from the trunk's axis until it stands
        # clear, a step at the foot of the higher one's buttress
        foot, moved = mask, 0.0
        away = np.array([float(x[mask].mean()) - axis[0], float(z[mask].mean()) - axis[1]])
        away /= max(float(np.hypot(*away)), 1e-9)
        # (one that only brushes a neighbour's bench stays where it is and
        # gives up the corner)
        under = (mask & taken).sum() > 0.4 * mask.sum()
        while under and (foot & taken).sum() > 0.1 * mask.sum() and moved < p['shelf_step_most']:
            moved += cell
            by = moved * away
            shift = (by[0] * along_x + by[1] * along_z) / (cell * cell)
            foot = ndimage.shift(mask.astype(np.float64), shift, order=0, mode='constant', cval=0.0) > 0.5
        stepped[name] = moved
        # the bench: the ledge's footprint, widened, wherever the original
        # does not already stand over the ledge's height (the trunk behind
        # it; a low ledge sits where the trunk's foot is wide)
        lobe = _grown(foot, p['shelf_grow'], cell) & ~(m0 & (h0 > top)) & ~taken & m0
        hc = np.where(lobe, top, hc)
        core0 |= lobe
        taken |= lobe
        lobes.append((name, lobe, foot, float(top)))

    # 1. the outline of the trunk and its shelves together
    soft = F.blur(core0.astype(np.float64), p['outline_sigma'] / cell)
    base = (soft > 0.5) & core0
    if p['outline_inset'] > 0:
        base = F.distance_inside(base, cell) > p['outline_inset']
    d = F.distance_inside(base, cell)
    wander = 0.5 + 0.5 * F.fbm(x, z, seed + 1, p['rim_wavelength'], octaves=3)
    flutes = 0.5 + 0.5 * F.fbm(x, z, seed + 2, p['flute_wavelength'], octaves=2)
    run = d - p['rim_wander'] * np.clip(wander, 0.0, 1.0) - p['flute_amp'] * np.clip(flutes, 0.0, 1.0)
    core = base & (run > 0.0)
    labels, n = ndimage.label(core)
    if n == 0:
        raise ValueError('no trunk found: its outline is drawn in to nothing')
    # one rock: the part the summit stands in
    sizes = np.asarray(ndimage.sum(core, labels, range(1, n + 1)))
    core = labels == 1 + int(np.argmax(sizes))

    # 2. the top: the original's heights blurred, the crown broken, the
    # summit the original's; a shelf's top is level at its own height
    weight = F.blur(core0.astype(np.float64), p['top_sigma'] / cell)
    top = F.blur(hc, p['top_sigma'] / cell) / np.maximum(weight, 1e-6)
    crown = F.ridged(x, z, seed + 3, p['crown_wavelength'], octaves=3) - 0.5
    t = top * (1.0 + p['crown_amp'] * crown)
    peak = float(t[core & trunk0].max())
    t = t * (top0 / max(peak, 1e-6))
    for _, lobe, _, height in lobes:
        t = np.where(lobe, height, t)

    # 3. the wall, in beds
    tan = np.tan(np.radians(p['wall_slope']))
    start = p['bed_spacing'] * (float(F._hash(np.array([1]), np.array([11]), seed + 5)[0]) / 4294967296.0)
    y = np.arange(0.0, top0 + 1.0, 0.25)
    r = y / tan + p['bench'] * np.floor((y + start) / p['bed_spacing'])
    r -= r[0]
    wall = np.interp(np.maximum(run, 0.0), r, y)
    trunk = np.where(core, np.minimum(t, wall), 0.0)

    # 4. the skirt: the flare under the trunk's foot, blurred, roughened,
    # brought to the floor at the outline
    flare = np.minimum(h0, p['skirt_under'])
    w0 = F.blur(m0.astype(np.float64), p['skirt_sigma'] / cell)
    skirt = F.blur(flare, p['skirt_sigma'] / cell) / np.maximum(w0, 1e-6)
    inside = np.maximum(F.distance_inside(m0, cell) - p['skirt_inset'], 0.0)
    edge = np.clip(inside / max(p['skirt_edge'], 1e-6), 0.0, 1.0)
    rough = F.fbm(x, z, seed + 6, p['skirt_wavelength'], octaves=4)
    skirt = np.maximum(skirt + p['skirt_rough'] * rough * edge, 0.0) * edge
    foot = m0 if clear is None else m0 & ~clear
    m1 = foot & (inside > 0.0)
    h = np.where(m1, np.maximum(trunk, skirt), 0.0)

    slope0 = F.slope_degrees(h0, cell)
    slope = F.slope_degrees(h, cell)
    walk0 = (slope0 <= p['walk_limit']) & m0
    reached = F.reach((slope < p['walk_limit']) & m1, m1)
    reached0 = F.reach(walk0, m0)
    rows = []
    levels = []
    for name, lobe, mask, height in lobes:
        level = lobe & core & (np.abs(h - height) < 0.01)
        levels.append((name, level, height))
        rows.append({'shelf': name, 'height_m': height, 'stepped_out_m': float(stepped[name]),
                     'original_top_m2': float(mask.sum() * cell * cell),
                     'level_m2': float(level.sum() * cell * cell),
                     'level_inside_original_m2': float((level & mask).sum() * cell * cell)})
    report = {
        'summit_original_m': top0,
        'summit_m': float(h.max()),
        'reach_top_original_m': float(h0[reached0].max()) if reached0.any() else 0.0,
        'reach_top_m': float(h[reached].max()) if reached.any() else 0.0,
        'footprint_original_m2': float(m0.sum() * cell * cell),
        'footprint_m2': float(m1.sum() * cell * cell),
        'outside_original_m': float(F.distance_outside(m0, cell)[m1].max()) if m1.any() else 0.0,
        'volume_original_m3': float(h0.sum() * cell * cell),
        'volume_m3': float(h.sum() * cell * cell),
        'trunk_m2': float(core.sum() * cell * cell),
        'trunk_original_m2': float(trunk0.sum() * cell * cell),
        'shelves': rows,
        # each shelf's level top, for the ledge's own sheet (`build.py` takes
        # it out of the report)
        'shelf_levels': levels,
        'walkable_original_share': float(walk0.sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': walk0,
        'params': p,
    }
    return h, m1, report
