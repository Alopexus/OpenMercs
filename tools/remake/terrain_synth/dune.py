"""A dune made anew in the original's footprint: a barchan of sand.

The mcc maps' rock dunes (`T_ASDUNA` to `T_ASDUNC`, mcc1scn1, mcc5scn1 and
the random area `dunes`) are low mounds of 58 facets, 26 to 45 m high: A a
slab with a steep rim all round, B a rimmed bowl, C a ridge with a hollow
behind it. A mountain made of them (`mountain.py`) rounds each into a hill.
The owner, of the kinds shown him: "A dune kind". The originals have no one
slip face to trace, so a dune is fitted to the original instead:

- **its frame**: the original's footprint as an ellipse (its second
  moments); the wind blows along the short axis, towards the side the
  original's summit lies on;
- **the crest**: a curve across the wind, bowed upwind in the middle and
  running downwind into two horns, as high as the original's summit in the
  middle and falling to nothing at the horns' tips; it wanders a little;
- **the back**: from the upwind edge of the footprint up to the crest,
  convex, rippled by the wind;
- **the slip face**: from the crest down at the angle dry sand rests at, to
  the floor. Behind it, between the horns, the floor inside the footprint.

The crest is placed so its slip face reaches the floor inside the footprint.
Still one height over each point, inside the original's footprint; the
outline drawn in a little and the foot eased onto the floor.
"""
import numpy as np
from scipy import ndimage

from . import field as F

DEFAULTS = {
    # the outline: the original's footprint blurred by this (metres) and cut
    # at half, then drawn in by `outline_inset`
    'outline_sigma': 5.0,
    'outline_inset': 2.0,
    # the foot: the surface eased onto the floor over this (metres) from
    # the outline
    'foot': 8.0,
    # the crest: in the middle this share of the short half-axis downwind
    # of the centre at most (it is moved upwind until its slip face ends
    # `lee_margin` metres inside the footprint), its horns this share of the
    # short half-axis further downwind at the tips, its height across the
    # long axis (1 - s^2)^`crest_power`, its line wandering by this share of
    # the short half-axis
    'crest_at': 0.2,
    'lee_margin': 6.0,
    'horn': 0.9,
    'crest_power': 0.55,
    'crest_wander': 0.08,
    # the back's rise to the crest: convex by this power (1 a straight
    # ramp, less is fuller)
    'back_power': 0.75,
    # the slip face at rest (degrees: dry sand's angle of repose)
    'slip_angle': 33.0,
    # a slow swell on the back (share of the height; metres)
    'swell_amp': 0.05,
    'swell_wavelength': 110.0,
    # wind ripples across the back, crests square to the wind: this high
    # (metres) and this far apart, their lines bent by `ripple_warp`
    # (metres); none within `ripple_fade` (metres) of the crest or the foot
    'ripple_amp': 0.35,
    'ripple_wavelength': 13.0,
    'ripple_warp': 9.0,
    'ripple_fade': 6.0,
    # what a Mech walks (as a mountain's)
    'walk_limit': 40.0,
    'walk_cap': 37.3,
    # a last blur (metres)
    'soften': 0.6,
    # the summit against the original's (1 keeps it)
    'summit': 1.0,
}


def synthesise(h0, m0, grid, seed_text, params=None, keep=None, gentle=None, clear=None):
    """As `mountain.synthesise`: `h0`, `m0` the original's heights and
    footprint on `grid`; `keep` a weight field holding the original's
    surface; `gentle` slope limits (degrees) where a marker stands; `clear`
    a mask the sheet leaves bare. Returns (heights, footprint, report)."""
    p = dict(DEFAULTS)
    p.update(params or {})
    cell = grid.cell
    x, z = grid.xz()
    seed = F.seed_of(seed_text, 'dune')
    h0 = np.where(m0, h0, 0.0)
    top0 = float(h0.max())
    H = top0 * p['summit']

    # 1. the outline
    foot0 = m0 if clear is None else m0 & ~clear
    soft = F.blur(foot0.astype(np.float64), p['outline_sigma'] / cell)
    m1 = (soft > 0.5) & m0 & foot0
    if p['outline_inset'] > 0:
        m1 = F.distance_inside(m1, cell) > p['outline_inset']
    if keep is not None:
        m1 |= (keep > 0) & m0
    labels, n = ndimage.label(m1)
    if n > 1:
        sizes = ndimage.sum(m1, labels, range(1, n + 1))
        for k, size in enumerate(sizes, start=1):
            if size * cell * cell < 400.0:
                m1[labels == k] = False
    m1 &= F.distance_inside(m0, cell) >= max(1.0, 2.0 * cell)
    d = F.distance_inside(m1, cell)
    fixed = ~m1

    # 2. the frame: the footprint's ellipse, the wind along its short axis
    # towards the original's summit
    cx, cz = float(x[m1].mean()), float(z[m1].mean())
    cov = np.cov(np.stack([x[m1] - cx, z[m1] - cz]))
    vals, vecs = np.linalg.eigh(cov)
    a = 2.0 * float(np.sqrt(max(vals[0], 1e-9)))     # the short half-axis
    b = 2.0 * float(np.sqrt(max(vals[1], 1e-9)))     # the long
    wind = vecs[:, 0].copy()
    j, i = np.unravel_index(int(np.argmax(np.where(m0, h0, -1.0))), h0.shape)
    if (x[j, i] - cx) * wind[0] + (z[j, i] - cz) * wind[1] < 0.0:
        wind = -wind
    u = (x - cx) * wind[0] + (z - cz) * wind[1]
    v = -(x - cx) * wind[1] + (z - cz) * wind[0]
    s = np.clip(v / b, -1.0, 1.0)
    across = np.sqrt(np.clip(1.0 - s * s, 0.0, 1.0))

    # the ellipse's upwind edge along each line of the wind (the outline
    # itself eases the foot: step 6)
    up_edge = -a * across

    # 3. the crest
    run = H / np.tan(np.radians(p['slip_angle']))
    centre = min(p['crest_at'] * a, a - run - p['lee_margin'])
    centre = max(centre, -0.5 * a)
    wander = p['crest_wander'] * a * F.fbm(v, np.zeros_like(v), seed + 1, 0.6 * b, 3)
    crest_u = centre + p['horn'] * a * s * s + wander
    crest_h = H * np.clip(1.0 - s * s, 0.0, 1.0) ** p['crest_power']

    # 4. the back and the slip face
    t = np.clip((u - up_edge) / np.maximum(crest_u - up_edge, 1e-3), 0.0, 1.0)
    back = crest_h * t ** p['back_power']
    face = crest_h - np.tan(np.radians(p['slip_angle'])) * (u - crest_u)
    h = np.where(u <= crest_u, back, np.maximum(face, 0.0))
    h = h * (1.0 + p['swell_amp'] * F.fbm(x, z, seed + 2, p['swell_wavelength'], 3) * (u <= crest_u))
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))

    # 5. ripples on the back
    if p['ripple_amp'] > 0:
        xw, zw = F.warp(x, z, seed + 5, 60.0, p['ripple_warp'])
        phase = (xw * wind[0] + zw * wind[1]) / p['ripple_wavelength']
        tt = phase - np.floor(phase)
        # a ripple's gentle stoss and steep lee, as the dune's own
        wave = np.where(tt < 0.75, tt / 0.75, (1.0 - tt) / 0.25) - 0.5
        fade = (F.smoothstep(0.0, p['ripple_fade'], d)
                * F.smoothstep(0.0, p['ripple_fade'], crest_u - u)
                * F.smoothstep(0.0, 0.3, t))
        amp = p['ripple_amp'] * (0.6 + 0.4 * F.fbm(x, z, seed + 6, 50.0, 2))
        h = h + amp * wave * fade
        h = np.where(fixed, 0.0, np.maximum(h, 0.0))

    # 6. the foot eased onto the floor, the caps, a breath of smoothing
    h = h * F.smootherstep(0.0, p['foot'], d)
    lee = (u > crest_u) & m1
    cap = np.where(lee, max(p['slip_angle'] + 3.0, p['walk_cap']), p['walk_cap'])
    if gentle is not None:
        cap = np.minimum(cap, gentle)
    h = F.slope_cap(h, fixed, cap, cell)
    if p['soften'] > 0:
        h = np.where(fixed, 0.0, F.blur(h, p['soften'] / cell))

    # 7. what is held as the original's
    if keep is not None:
        h = h * (1.0 - keep) + h0 * keep
    h = np.where(fixed, 0.0, np.maximum(h, 0.0))
    edge = F.smoothstep(0.0, 2.0, d)
    h *= edge if keep is None else np.maximum(edge, keep)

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
        'axes_m': [a, b],
        'crest_u_m': centre,
        'lee_m2': float(lee.sum() * cell * cell),
        'bare_m2': float(((h < 0.05) & m1).sum() * cell * cell),
        'wind': [float(wind[0]), float(wind[1])],
        'slope_max_deg': float(slope[m1].max()) if m1.any() else 0.0,
        'walk0': walk0,
        'params': p,
    }
    return h, m1, report
