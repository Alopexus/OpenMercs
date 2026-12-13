"""Standing rock made anew from the original's massing: a field of pillars.

A mountain is one mass (`mountain.py`) and a mesa one table (`mesa.py`, which
leaves out any part under 400 square metres). iva2scn1's TL1IVAIA and
TL1IVAIC are neither: a dozen and more separate prisms of ice, each a few
tens of metres across and a hundred high, nine tenths of their faces
vertical. The original says where each stands, how wide, how high, and how
its top is cut.

Each part of the footprint is one pillar:

- **the outline**: the original's, its corners rounded, then drawn in by a
  wander (buttresses and bays a few metres deep) and by flutes (ribs a
  metre deep, a few metres apart). Never outside the original's.
- **the wall**: all but sheer from the outline, in beds: a short bench
  every bed, each pillar's beds at their own heights, so a face is a stack
  of leaning blocks and no single plane. The run a wall takes is the
  pillar's taper.
- **the top**: the original's own heights, blurred, with a broken crown;
  the pillar's summit brought back to the original's.

Still one height over each point: a wall leans back by a few degrees and
has no overhang.
"""
import numpy as np
from scipy import ndimage

from . import field as F

DEFAULTS = {
    # the outline: the footprint's corners rounded by this blur (metres)
    # and drawn in by this
    'outline_sigma': 1.5,
    'outline_inset': 0.5,
    # a part of the footprint smaller than this (square metres) is left out
    'least': 60.0,
    # the rim drawn in by up to this (metres) at this size: buttresses, bays
    'rim_wander': 2.5,
    'rim_wavelength': 13.0,
    # the face fluted: ribs this deep (metres) at this spacing
    'flute_amp': 1.1,
    'flute_wavelength': 4.5,
    # the wall: its slope (degrees from level), a bed's thickness and its
    # wander from pillar to pillar (a share), the bench between two beds
    'wall_slope': 87.0,
    'bed_spacing': 17.0,
    'bed_wander': 0.35,
    'bench': 0.7,
    # the top: the original's heights blurred by this (metres), a crown
    # broken by this share of the pillar's height at this size
    'top_sigma': 2.0,
    'crown_amp': 0.06,
    'crown_wavelength': 6.0,
    # what the AI walks (degrees), for the report
    'walk_limit': 40.0,
}


def _unit(k, salt, seed):
    """A number in [0, 1) for part `k`: the same on every run."""
    return float(F._hash(np.array([k]), np.array([salt]), seed)[0]) / 4294967296.0


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None):
    """As `mountain.synthesise`: `h0`, `m0` the original's heights and
    footprint on `grid`; `clear` an optional mask the new sheet leaves bare
    (`keep` and `gentle` are taken and not used: nothing stands on a
    pillar's wall). Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'pillar')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())

    # 1. the outline, part by part
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    base = (soft > 0.5) & foot0
    if p['outline_inset'] > 0:
        base = F.distance_inside(base, cell) > p['outline_inset']
    d = F.distance_inside(base, cell)
    wander = 0.5 + 0.5 * F.fbm(x, z, seed + 1, p['rim_wavelength'], octaves=3)
    flutes = 0.5 + 0.5 * F.fbm(x, z, seed + 2, p['flute_wavelength'], octaves=2)
    run = d - p['rim_wander'] * np.clip(wander, 0.0, 1.0) - p['flute_amp'] * np.clip(flutes, 0.0, 1.0)
    m1 = base & (run > 0.0)
    labels, n = ndimage.label(m1)
    if n == 0:
        raise ValueError('no pillar found: the footprint is drawn in to nothing')
    sizes = np.asarray(ndimage.sum(m1, labels, range(1, n + 1))) * cell * cell
    for k, size in enumerate(sizes, start=1):
        if size < p['least']:
            m1[labels == k] = False
    labels, n = ndimage.label(m1)
    if n == 0:
        raise ValueError(f"no pillar found: every part is under {p['least']} square metres")

    # 2. the top: the original's heights over each part, blurred, the crown
    # broken, the part's summit the original's
    weight = F.blur(m0.astype(np.float64), p['top_sigma'] / cell)
    top = F.blur(h0, p['top_sigma'] / cell) / np.maximum(weight, 1e-6)
    crown = F.ridged(x, z, seed + 3, p['crown_wavelength'], octaves=3) - 0.5
    h = np.zeros_like(h0)
    rows = []
    tan = np.tan(np.radians(p['wall_slope']))
    for k in range(1, n + 1):
        part = labels == k
        # the original's part this one stands in
        summit0 = float(h0[part].max())
        t = top * (1.0 + p['crown_amp'] * crown)
        peak = float(t[part].max())
        t = t * (summit0 / max(peak, 1e-6))
        # 3. the wall: the height a run of `e` metres from the outline has
        # climbed to, in beds of this pillar's own thickness with a bench
        # between them (a table of height against run, read backwards)
        bed = p['bed_spacing'] * (1.0 + p['bed_wander'] * (2.0 * _unit(k, 7, seed + 4) - 1.0))
        start = bed * _unit(k, 11, seed + 5)
        y = np.arange(0.0, summit0 + 1.0, 0.25)
        r = y / tan + p['bench'] * np.floor((y + start) / bed)
        r -= r[0]
        wall = np.interp(np.maximum(run, 0.0), r, y)
        h = np.where(part, np.minimum(t, wall), h)
        ys, xs = np.nonzero(part)
        rows.append({'part': k, 'area_m2': float(part.sum() * cell * cell), 'summit_original_m': summit0,
                     'summit_m': float(h[part].max()), 'bed_m': float(bed),
                     'at': [float(x[ys, xs].mean()), float(z[ys, xs].mean())]})
    h = np.where(m1, np.maximum(h, 0.0), 0.0)

    slope0 = F.slope_degrees(h0, cell)
    slope = F.slope_degrees(h, cell)
    walk0 = (slope0 <= p['walk_limit']) & m0
    reached = F.reach((slope < p['walk_limit']) & m1, m1)
    reached0 = F.reach(walk0, m0)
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
        'pillars': rows,
        'walkable_original_share': float(walk0.sum() / max(m0.sum(), 1)),
        'walkable_share': float(((slope <= p['walk_limit']) & m1).sum() / max(m1.sum(), 1)),
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': walk0,
        'params': p,
    }
    return h, m1, report
