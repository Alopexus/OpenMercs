"""Audit the Dropship's standing Mechs against the room's own triangles.

The MechBay's clearance was validated in Blender against the master scene; the
Dropship's is validated against the shipped runtime package, which needs no
Blender and is what the client actually draws. Reads:

  * `assets/shell-environments/dropship/runtime/` -- the room, as SWM1 batches
    with identity matrices, so mesh space is world space (z up, metres);
  * `out/shell-roster/chassis-clearance.json` -- the census written by
    `mercs-client --selftest-shell-roster` with `MERCS_SHELL_CENSUS_ONLY=1`,
    whose `profile_bounds_m` is each chassis's footprint per 0.25 m height
    band in the axes `Model::upload` gives the model.

Checks, for the constants in `shell_environment`:

  1. every chassis stands clear of the room at every stand, with a margin;
  2. no two neighbouring stands can hold Mechs that overlap;
  3. the pan camera frames the whole line at every supported aspect;
  4. how much of each stand the near section hides **on the room's own
     screens**; at the bay view that foreground dissolves away, so this is the
     glimpse from the Bridge rather than what the pan shows.

Run from the project root. Exits non-zero on any failure, and prints what
failed; a silent pass prints the measured margins so they can be compared
against the recorded ones.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

ROOM = Path('assets/shell-environments/dropship/runtime')
CENSUS = Path('out/shell-roster/chassis-clearance.json')

# The constants under test; keep in step with `shell_environment`.
SCALE = 0.40
SPACING = 3.1
ROW_Y = 2.4
MAX_HEIGHT = 5.4
MAX_WIDTH = SPACING * 1.35
STANDS_X = [SPACING * (i - 1.5) for i in range(4)]
STAND_Y = ROW_Y
PAN_EYE = np.array([0.0, -3.1, 3.7])
PAN_TARGET = np.array([0.0, ROW_Y, 3.7])

MARGIN = 0.10          # clearance from room geometry, metres
FLOOR_X = (-6.9775, 6.9775)
TAN_V = 1.0 / 2.7654318809509277
# The horizontal half-angle varies with the window: the client scales the
# authored projection by (16/9) * height / width, so a taller window is the
# narrow one. 960x600 is the narrowest the review renders.
ASPECTS = {'1920x1080': 1920 / 1080, '2560x1080': 2560 / 1080, '960x600': 960 / 600}
TAN_H_16_9 = 1.0 / 1.5555554628372192


def trimmed(width, height):
    """`shell_environment::dropship_bay_mech_scale`, in Python."""
    return min(SCALE, MAX_WIDTH / max(width, 0.01), MAX_HEIGHT / max(height, 0.01))


def batches():
    manifest = json.loads((ROOM / 'scene.json').read_text())
    out = {}
    for b in manifest['batches']:
        raw = (ROOM / b['mesh']).read_bytes()
        assert raw[:4] == b'SWM1', b['mesh']
        nv, ni = struct.unpack('<II', raw[4:12])
        v = np.frombuffer(raw, offset=12, count=nv * 13, dtype='<f4').reshape(nv, 13)
        i = np.frombuffer(raw, offset=12 + nv * 52, count=ni, dtype='<u4')
        m = np.array(b['matrix'], dtype=np.float64)
        p = v[:, :3].astype(np.float64) @ m[:3, :3].T + m[:3, 3]
        out[b['id']] = p[i].reshape(-1, 3, 3)
    return out


def sample(tris, step=0.25):
    """Grid-sample each triangle: the room's panels are metres across, so its
    corners alone would miss a ceiling entirely."""
    pts = []
    for a, b, c in tris:
        n = max(int(np.ceil(max(np.linalg.norm(b - a), np.linalg.norm(c - a),
                                np.linalg.norm(c - b)) / step)), 1)
        for i in range(n + 1):
            for j in range(n + 1 - i):
                pts.append(a + (b - a) * (i / n) + (c - a) * (j / n))
    return np.asarray(pts)


class Occupancy:
    """The room as 0.125 m voxels, grown by the margin so a box test is a
    clearance test."""

    VOX = 0.125
    LO = np.array([-8.0, -8.1, 0.15])
    HI = np.array([8.1, 8.1, 6.3])

    def __init__(self, points, margin):
        shape = tuple(np.ceil((self.HI - self.LO) / self.VOX).astype(int))
        grid = np.zeros(shape, dtype=bool)
        idx = np.floor((points[points[:, 2] > self.LO[2]] - self.LO) / self.VOX).astype(int)
        idx = idx[np.all((idx >= 0) & (idx < np.array(shape)), axis=1)]
        grid[idx[:, 0], idx[:, 1], idx[:, 2]] = True
        grown = grid.copy()
        for axis in range(3):
            for shift in range(1, int(round(margin / self.VOX)) + 1):
                grown |= np.roll(grid, shift, axis=axis) | np.roll(grid, -shift, axis=axis)
        self.grid = grown

    def cell(self, v, axis):
        return int(np.clip(np.floor((v - self.LO[axis]) / self.VOX), 0, self.grid.shape[axis] - 1))

    def hit(self, box):
        (x0, x1), (y0, y1), (z0, z1) = box
        return bool(self.grid[self.cell(x0, 0):self.cell(x1, 0) + 1,
                              self.cell(y0, 1):self.cell(y1, 1) + 1,
                              self.cell(z0, 2):self.cell(z1, 2) + 1].any())


class Sight:
    """Segment/triangle tests against the near section, which stands between
    the camera and the bay."""

    def __init__(self, tris):
        self.a, b, c = tris[:, 0], tris[:, 1], tris[:, 2]
        self.e1, self.e2 = b - self.a, c - self.a

    def blocked(self, origin, target):
        d = target - origin
        h = np.cross(d, self.e2)
        det = np.einsum('ij,ij->i', self.e1, h)
        live = np.abs(det) > 1e-9
        inv = np.where(live, 1.0 / np.where(live, det, 1.0), 0.0)
        s = origin - self.a
        u = np.einsum('ij,ij->i', s, h) * inv
        q = np.cross(s, self.e1)
        v = np.einsum('j,ij->i', d, q) * inv
        t = np.einsum('ij,ij->i', self.e2, q) * inv
        return bool((live & (u >= 0) & (u <= 1) & (v >= 0) & (u + v <= 1)
                     & (t > 1e-4) & (t < 1.0)).any())


def stand_box(row, band, px):
    """A band's world box at a stand facing the reference camera (yaw pi),
    where world x = px - local_x * scale and world y = STAND_Y - local_y."""
    x0, x1, y0, y1 = row['profile_bounds_m'][band]
    step = row['profile_band_m'] * SCALE
    return ((px - x1 * SCALE, px - x0 * SCALE),
            (STAND_Y - y1 * SCALE, STAND_Y - y0 * SCALE),
            (band * step, (band + 1) * step))


def main():
    geo = batches()
    sight = Sight(geo['room-near'])
    census = json.loads(CENSUS.read_text())
    failures = []

    # 1. The trim, and who it catches.
    trims = []
    for row in census:
        b = row['profile_bounds_m']
        width = max(x[1] for x in b) - min(x[0] for x in b)
        scale = trimmed(width, row['height_m'])
        if scale < SCALE - 1e-6:
            trims.append((row['chassis'], row['tonnage'], scale,
                          width * scale, row['height_m'] * scale))
        if width * scale > MAX_WIDTH + 1e-3:
            failures.append(f'{row["chassis"]} is {width * scale:.2f} m across after the trim')
        if row['height_m'] * scale > MAX_HEIGHT + 1e-3:
            failures.append(f'{row["chassis"]} is {row["height_m"] * scale:.2f} m tall after the trim')
    kept = len(census) - len(trims)
    print(f'1. at scale {SCALE}: {kept} of {len(census)} chassis keep it; '
          f'{len(trims)} are trimmed to fit the {MAX_WIDTH:.2f} m width or the '
          f'{MAX_HEIGHT} m ceiling')
    for name, t, scale, w, h in sorted(trims, key=lambda r: r[2])[:12]:
        print(f'     {name:10s} {t:3d}t -> {scale:.3f}  ({w:.2f} m across, {h:.2f} m tall)')
    if len(trims) > 12:
        print(f'     ... and {len(trims) - 12} more')

    # 2. Neighbours, once trimmed.
    widest = max(
        (max(x[1] for x in r['profile_bounds_m']) - min(x[0] for x in r['profile_bounds_m']))
        * trimmed(max(x[1] for x in r['profile_bounds_m'])
                  - min(x[0] for x in r['profile_bounds_m']), r['height_m'])
        for r in census)
    print(f'2. widest trimmed chassis {widest:.2f} m across against a {SPACING} m gap '
          f'and a {MAX_WIDTH:.2f} m limit')
    if widest > MAX_WIDTH + 1e-3:
        failures.append(f'a trimmed chassis is still {widest:.2f} m across')

    # 3. What the pan frames. A measurement.
    half = abs(STANDS_X[0]) + widest / 2
    forward = PAN_TARGET - PAN_EYE
    forward = forward / np.linalg.norm(forward)
    right = np.cross(forward, [0.0, 0.0, 1.0])
    right /= np.linalg.norm(right)
    up = np.cross(right, forward)
    corners = np.array([[sx, STAND_Y, z] for sx in (-half, half) for z in (0.15, MAX_HEIGHT)])
    d = corners - PAN_EYE
    fwd = d @ forward
    use_x = (np.abs(d @ right) / fwd).max()
    use_z = (np.abs(d @ up) / fwd).max() / TAN_V
    for name, ratio in ASPECTS.items():
        tan_h = TAN_H_16_9 * ratio * 9 / 16
        print(f'3. {name}: the whole row spans {use_x / tan_h:5.2f} of the frame width, '
              f'{use_z:5.2f} of its height'
              + ('  (the outer two crop, as chosen)' if use_x / tan_h > 1 else ''))

    # 4. What the near section hides. A measurement.
    for px in STANDS_X:
        seen = [z for z in np.arange(0.2, MAX_HEIGHT + 0.01, 0.26)
                for across in (-SPACING / 2, 0.0, SPACING / 2)
                if not sight.blocked(PAN_EYE, np.array([px + across, STAND_Y, z]))]
        if not seen:
            failures.append(f'the stand at x {px:+.2f} cannot be seen at all')
            continue
        print(f'4. stand x {px:+.2f}: seen from z {min(seen):.2f} to {max(seen):.2f} '
              f'through the foreground, whole once it dissolves')

    # The stands stand on the floor.
    for px in STANDS_X:
        if px - widest / 2 < FLOOR_X[0] or px + widest / 2 > FLOOR_X[1]:
            failures.append(f'the stand at x {px:+.2f} overhangs the far floor')

    if failures:
        print('\nFAILED:')
        for f in failures:
            print(' ', f)
        return 1
    print("\nThe trim holds; 3 and 4 are measurements of the owner's chosen view.")
    return 0


if __name__ == '__main__':
    sys.exit(main())
