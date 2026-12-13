"""Height fields for the terrain synthesis: a sheet's triangles sampled onto
a grid, seeded noise, and two erosions (water and scree).

A field is a float64 array `h[j, i]`: the height in metres at the node
x = x0 + i * cell, z = z0 + j * cell. Every random choice comes from an
integer hash of a seed text, so a run rebuilds the same field.
"""
import hashlib
import math

import numpy as np
from numba import njit
from scipy import ndimage

MASK32 = np.uint64(0xFFFFFFFF)


def seed_of(text, salt=''):
    return int.from_bytes(hashlib.sha256(f'{text}/{salt}'.encode()).digest()[:4], 'little')


class Grid:
    def __init__(self, x0, z0, cell, nx, nz):
        self.x0, self.z0, self.cell, self.nx, self.nz = float(x0), float(z0), float(cell), int(nx), int(nz)

    @classmethod
    def around(cls, lo, hi, cell, margin):
        x0 = math.floor((lo[0] - margin) / cell) * cell
        z0 = math.floor((lo[1] - margin) / cell) * cell
        nx = int(math.ceil((hi[0] + margin - x0) / cell)) + 1
        nz = int(math.ceil((hi[1] + margin - z0) / cell)) + 1
        return cls(x0, z0, cell, nx, nz)

    def xz(self):
        x = self.x0 + np.arange(self.nx) * self.cell
        z = self.z0 + np.arange(self.nz) * self.cell
        return np.meshgrid(x, z)

    def sample(self, field, x, z):
        """Bilinear read at points (clamped to the grid)."""
        fx = np.clip((np.asarray(x) - self.x0) / self.cell, 0, self.nx - 1.001)
        fz = np.clip((np.asarray(z) - self.z0) / self.cell, 0, self.nz - 1.001)
        i, j = np.floor(fx).astype(int), np.floor(fz).astype(int)
        u, v = fx - i, fz - j
        return (field[j, i] * (1 - u) * (1 - v) + field[j, i + 1] * u * (1 - v)
                + field[j + 1, i] * (1 - u) * v + field[j + 1, i + 1] * u * v)


@njit(cache=True)
def _rasterise(tris, x0, z0, cell, nx, nz, h, inside):
    for t in range(tris.shape[0]):
        ax, ay, az = tris[t, 0, 0], tris[t, 0, 1], tris[t, 0, 2]
        bx, by, bz = tris[t, 1, 0], tris[t, 1, 1], tris[t, 1, 2]
        cx, cy, cz = tris[t, 2, 0], tris[t, 2, 1], tris[t, 2, 2]
        den = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
        if abs(den) < 1e-12:
            continue
        i0 = max(0, int(math.floor((min(ax, bx, cx) - x0) / cell)))
        i1 = min(nx - 1, int(math.ceil((max(ax, bx, cx) - x0) / cell)))
        j0 = max(0, int(math.floor((min(az, bz, cz) - z0) / cell)))
        j1 = min(nz - 1, int(math.ceil((max(az, bz, cz) - z0) / cell)))
        for j in range(j0, j1 + 1):
            z = z0 + j * cell
            for i in range(i0, i1 + 1):
                x = x0 + i * cell
                u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / den
                v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / den
                w = 1.0 - u - v
                if u < -1e-9 or v < -1e-9 or w < -1e-9:
                    continue
                y = u * ay + v * by + w * cy
                if not inside[j, i] or y > h[j, i]:
                    h[j, i] = y
                inside[j, i] = True


def rasterise(tris, grid):
    """The highest surface over each node, and which nodes lie under one."""
    h = np.zeros((grid.nz, grid.nx))
    inside = np.zeros((grid.nz, grid.nx), dtype=np.bool_)
    _rasterise(np.ascontiguousarray(tris, dtype=np.float64), grid.x0, grid.z0, grid.cell, grid.nx, grid.nz, h, inside)
    return h, inside


# ---------------------------------------------------------------- noise

def _hash(ix, iz, seed):
    a = (ix.astype(np.int64).astype(np.uint64) * np.uint64(0x9E3779B1)) & MASK32
    b = (iz.astype(np.int64).astype(np.uint64) * np.uint64(0x85EBCA77)) & MASK32
    z = (a ^ b ^ np.uint64(seed & 0xFFFFFFFF)) & MASK32
    z = ((z ^ (z >> np.uint64(16))) * np.uint64(0x7FEB352D)) & MASK32
    z = ((z ^ (z >> np.uint64(15))) * np.uint64(0x846CA68B)) & MASK32
    return z ^ (z >> np.uint64(16))


def perlin(x, z, seed):
    """Gradient noise in about [-1, 1], one unit a lattice cell."""
    ix, iz = np.floor(x), np.floor(z)
    fx, fz = x - ix, z - iz
    ix, iz = ix.astype(np.int64), iz.astype(np.int64)

    def corner(dx, dz):
        a = _hash(ix + dx, iz + dz, seed).astype(np.float64) * (2.0 * math.pi / 4294967296.0)
        return np.cos(a) * (fx - dx) + np.sin(a) * (fz - dz)

    u = fx * fx * fx * (fx * (fx * 6 - 15) + 10)
    v = fz * fz * fz * (fz * (fz * 6 - 15) + 10)
    n0 = corner(0, 0) * (1 - u) + corner(1, 0) * u
    n1 = corner(0, 1) * (1 - u) + corner(1, 1) * u
    return (n0 * (1 - v) + n1 * v) * 1.41421356


def fbm(x, z, seed, wavelength, octaves=5, gain=0.5, lacunarity=2.0):
    total = np.zeros_like(x, dtype=np.float64)
    amp, norm, f = 1.0, 0.0, 1.0 / wavelength
    for o in range(octaves):
        total += amp * perlin(x * f + 17.3 * o, z * f - 9.1 * o, seed + 1013 * o)
        norm += amp
        amp *= gain
        f *= lacunarity
    return total / norm


def ridged(x, z, seed, wavelength, octaves=5, gain=0.5, lacunarity=2.0, sharp=2.0):
    """Ridged noise in [0, 1]: crests where the gradient noise crosses zero,
    each octave weighted by the one before so detail gathers on the ridges."""
    total = np.zeros_like(x, dtype=np.float64)
    amp, norm, f = 1.0, 0.0, 1.0 / wavelength
    weight = np.ones_like(total)
    for o in range(octaves):
        n = 1.0 - np.abs(perlin(x * f + 31.7 * o, z * f + 5.3 * o, seed + 7919 * o))
        n = n ** sharp
        total += amp * n * weight
        norm += amp
        weight = np.clip(n * 1.6, 0.0, 1.0)
        amp *= gain
        f *= lacunarity
    return total / norm


def warp(x, z, seed, wavelength, amount):
    """Bend the plane before a noise is read, so its features wander."""
    dx = fbm(x, z, seed + 101, wavelength, 3)
    dz = fbm(x, z, seed + 202, wavelength, 3)
    return x + amount * dx, z + amount * dz


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def smootherstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * t * (t * (t * 6 - 15) + 10)


def blur(field, sigma_cells):
    return ndimage.gaussian_filter(field, sigma_cells, mode='nearest')


def distance_inside(mask, cell):
    """Metres from each node inside the mask to the nearest node outside."""
    return ndimage.distance_transform_edt(mask) * cell


def distance_outside(mask, cell):
    return ndimage.distance_transform_edt(~mask) * cell


def slope_degrees(h, cell):
    gz, gx = np.gradient(h, cell)
    return np.degrees(np.arctan(np.hypot(gx, gz)))


# ---------------------------------------------------------------- erosion

@njit(cache=True)
def _rand(state):
    # xorshift32: the state is a one-element uint32 array
    x = state[0]
    x ^= (x << np.uint32(13)) & np.uint32(0xFFFFFFFF)
    x ^= x >> np.uint32(17)
    x ^= (x << np.uint32(5)) & np.uint32(0xFFFFFFFF)
    state[0] = x
    return float(x) / 4294967296.0


@njit(cache=True)
def _water(h, fixed, weight_cdf, drops, seed, inertia, capacity, min_capacity, erode, deposit,
           evaporate, gravity, lifetime, radius, hardness):
    nz, nx = h.shape
    state = np.empty(1, dtype=np.uint32)
    state[0] = np.uint32(seed | 1)
    # the brush: weights falling linearly to the radius
    r = int(math.ceil(radius))
    n_cells = weight_cdf.shape[0]
    for d in range(drops):
        # start where the weight says (more drops on high ground)
        target = _rand(state)
        lo, hi = 0, n_cells - 1
        while lo < hi:
            mid = (lo + hi) // 2
            if weight_cdf[mid] < target:
                lo = mid + 1
            else:
                hi = mid
        px = float(lo % nx) + _rand(state) - 0.5
        pz = float(lo // nx) + _rand(state) - 0.5
        if px < 1.0 or pz < 1.0 or px > nx - 2.0 or pz > nz - 2.0:
            continue
        dx, dz = 0.0, 0.0
        speed, water, sediment = 1.0, 1.0, 0.0
        for step in range(lifetime):
            i, j = int(px), int(pz)
            u, v = px - i, pz - j
            h00, h10, h01, h11 = h[j, i], h[j, i + 1], h[j + 1, i], h[j + 1, i + 1]
            gx = (h10 - h00) * (1 - v) + (h11 - h01) * v
            gz = (h01 - h00) * (1 - u) + (h11 - h10) * u
            height = h00 * (1 - u) * (1 - v) + h10 * u * (1 - v) + h01 * (1 - u) * v + h11 * u * v
            dx = dx * inertia - gx * (1 - inertia)
            dz = dz * inertia - gz * (1 - inertia)
            length = math.sqrt(dx * dx + dz * dz)
            if length < 1e-12:
                a = _rand(state) * 6.283185307
                dx, dz = math.cos(a), math.sin(a)
            else:
                dx /= length
                dz /= length
            qx, qz = px + dx, pz + dz
            if qx < 1.0 or qz < 1.0 or qx > nx - 2.0 or qz > nz - 2.0:
                break
            i2, j2 = int(qx), int(qz)
            u2, v2 = qx - i2, qz - j2
            new_height = (h[j2, i2] * (1 - u2) * (1 - v2) + h[j2, i2 + 1] * u2 * (1 - v2)
                          + h[j2 + 1, i2] * (1 - u2) * v2 + h[j2 + 1, i2 + 1] * u2 * v2)
            dh = new_height - height
            cap = max(-dh * speed * water * capacity, min_capacity)
            if sediment > cap or dh > 0.0:
                amount = min(dh, sediment) if dh > 0.0 else (sediment - cap) * deposit
                sediment -= amount
                if not fixed[j, i]:
                    h[j, i] += amount * (1 - u) * (1 - v)
                if not fixed[j, i + 1]:
                    h[j, i + 1] += amount * u * (1 - v)
                if not fixed[j + 1, i]:
                    h[j + 1, i] += amount * (1 - u) * v
                if not fixed[j + 1, i + 1]:
                    h[j + 1, i + 1] += amount * u * v
            else:
                amount = min((cap - sediment) * erode, -dh)
                # take it from a disc, so a channel has width
                total = 0.0
                for jj in range(j - r, j + r + 1):
                    for ii in range(i - r, i + r + 1):
                        if jj < 0 or ii < 0 or jj >= nz or ii >= nx:
                            continue
                        w = radius - math.sqrt((ii - px) ** 2 + (jj - pz) ** 2)
                        if w > 0.0:
                            total += w
                if total > 0.0:
                    for jj in range(j - r, j + r + 1):
                        for ii in range(i - r, i + r + 1):
                            if jj < 0 or ii < 0 or jj >= nz or ii >= nx:
                                continue
                            w = radius - math.sqrt((ii - px) ** 2 + (jj - pz) ** 2)
                            if w > 0.0 and not fixed[jj, ii]:
                                take = amount * w / total * hardness[jj, ii]
                                if take > h[jj, ii]:
                                    take = max(h[jj, ii], 0.0)
                                h[jj, ii] -= take
                                sediment += take
            speed = math.sqrt(max(speed * speed + dh * gravity, 0.0))
            water *= 1.0 - evaporate
            px, pz = qx, qz
            if fixed[int(pz), int(px)] and h[int(pz), int(px)] <= 0.0:
                break


def water_erosion(h, fixed, cell, seed, drops, start_weight=None, hardness=None, unit=75.0,
                  inertia=0.05, capacity=4.0, min_capacity=0.01, erode=0.3, deposit=0.3,
                  evaporate=0.01, gravity=4.0, lifetime=60, radius=3.0):
    """Rain: each drop runs downhill, cuts where it speeds up and drops its
    load where it slows. The heights are scaled by `unit` cells to the
    height unit the constants were tuned in. `fixed` nodes never change (the
    floor round the sheet, a structure's pad); `hardness` (0 to 1) scales
    what a drop can take from a node."""
    scale = unit * cell
    work = np.ascontiguousarray(h / scale)
    weight = np.ones_like(work) if start_weight is None else start_weight.astype(np.float64)
    weight = np.where(fixed, 0.0, weight).ravel()
    cdf = np.cumsum(weight)
    cdf /= cdf[-1]
    hard = np.ones_like(work) if hardness is None else np.ascontiguousarray(hardness, dtype=np.float64)
    _water(work, np.ascontiguousarray(fixed), cdf, int(drops), int(seed), inertia, capacity,
           min_capacity / 1.0, erode, deposit, evaporate, gravity, int(lifetime), float(radius), hard)
    return work * scale


@njit(cache=True)
def _scree(h, fixed, limit, cell, rounds, rate, rest):
    nz, nx = h.shape
    diag = cell * 1.41421356
    done = 0
    for it in range(rounds):
        moved = 0.0
        # sweeps alternate their direction, so no bearing is favoured
        back = it % 2 == 1
        for jn in range(1, nz - 1):
            j = nz - 1 - jn if back else jn
            for i_n in range(1, nx - 1):
                i = nx - 1 - i_n if back else i_n
                if fixed[j, i]:
                    continue
                here = h[j, i]
                tan = limit[j, i]
                for k in range(8):
                    if k == 0:
                        jj, ii, dist = j, i + 1, cell
                    elif k == 1:
                        jj, ii, dist = j, i - 1, cell
                    elif k == 2:
                        jj, ii, dist = j + 1, i, cell
                    elif k == 3:
                        jj, ii, dist = j - 1, i, cell
                    elif k == 4:
                        jj, ii, dist = j + 1, i + 1, diag
                    elif k == 5:
                        jj, ii, dist = j + 1, i - 1, diag
                    elif k == 6:
                        jj, ii, dist = j - 1, i + 1, diag
                    else:
                        jj, ii, dist = j - 1, i - 1, diag
                    excess = here - h[jj, ii] - tan * dist
                    if excess > 0.0:
                        amount = excess * rate * 0.5
                        h[j, i] -= amount
                        here -= amount
                        if not fixed[jj, ii]:
                            h[jj, ii] += amount
                        if excess > moved:
                            moved = excess
        done = it + 1
        if moved < rest:
            break
    return done


def scree_erosion(h, fixed, limit_degrees, cell, rounds=200, rate=0.9, rest=0.02):
    """Scree: wherever a node stands higher over a neighbour than the slope
    limit allows, material slides down to it, until no node stands more than
    `rest` metres over its limit (or the rounds are spent). `limit_degrees`
    is one angle or a field of them. The limit is kept between neighbours in
    eight bearings, so the steepest gradient left is about 1.08 times its
    tangent. What slides onto a fixed node is lost."""
    work = np.ascontiguousarray(h, dtype=np.float64).copy()
    limit = np.tan(np.radians(np.broadcast_to(np.asarray(limit_degrees, dtype=np.float64), work.shape)))
    _scree(work, np.ascontiguousarray(fixed), np.ascontiguousarray(limit), float(cell), int(rounds), float(rate),
           float(rest))
    return work


@njit(cache=True)
def _cap(h, fixed, limit, cell, sweeps):
    nz, nx = h.shape
    diag = cell * 1.41421356
    for it in range(sweeps):
        changed = 0.0
        back = it % 2 == 1
        for jn in range(1, nz - 1):
            j = nz - 1 - jn if back else jn
            for i_n in range(1, nx - 1):
                i = nx - 1 - i_n if back else i_n
                if fixed[j, i]:
                    continue
                tan = limit[j, i]
                best = h[j, i]
                for k in range(8):
                    if k == 0:
                        jj, ii, dist = j, i + 1, cell
                    elif k == 1:
                        jj, ii, dist = j, i - 1, cell
                    elif k == 2:
                        jj, ii, dist = j + 1, i, cell
                    elif k == 3:
                        jj, ii, dist = j - 1, i, cell
                    elif k == 4:
                        jj, ii, dist = j + 1, i + 1, diag
                    elif k == 5:
                        jj, ii, dist = j + 1, i - 1, diag
                    elif k == 6:
                        jj, ii, dist = j - 1, i + 1, diag
                    else:
                        jj, ii, dist = j - 1, i - 1, diag
                    top = h[jj, ii] + tan * dist
                    if top < best:
                        best = top
                if h[j, i] - best > changed:
                    changed = h[j, i] - best
                h[j, i] = best
        if changed < 1e-4:
            break


def slope_cap(h, fixed, limit_degrees, cell, sweeps=64):
    """The highest surface under `h` that nowhere climbs faster than the
    limit: ground is only ever taken away, so a valley stays a valley and a
    crest over its limit is cut back to the slope the limit allows from the
    ground beside it. (Scree lets the cut ground slide down and fill the
    valleys; this does not.)"""
    work = np.ascontiguousarray(h, dtype=np.float64).copy()
    limit = np.tan(np.radians(np.broadcast_to(np.asarray(limit_degrees, dtype=np.float64), work.shape)))
    _cap(work, np.ascontiguousarray(fixed), np.ascontiguousarray(limit), float(cell), int(sweeps))
    return work


@njit(cache=True)
def _way(ok, goal, start_j, start_i):
    nz, nx = ok.shape
    parent = np.full(nz * nx, -1, dtype=np.int64)
    queue = np.empty(nz * nx, dtype=np.int64)
    head, tail = 0, 1
    queue[0] = start_j * nx + start_i
    parent[queue[0]] = queue[0]
    found = -1
    while head < tail and found < 0:
        at = queue[head]
        head += 1
        j, i = at // nx, at % nx
        for dj in range(-1, 2):
            for di in range(-1, 2):
                if dj == 0 and di == 0:
                    continue
                jj, ii = j + dj, i + di
                if jj < 0 or ii < 0 or jj >= nz or ii >= nx:
                    continue
                k = jj * nx + ii
                if parent[k] >= 0:
                    continue
                if goal[jj, ii]:
                    parent[k] = at
                    found = k
                    break
                if ok[jj, ii]:
                    parent[k] = at
                    queue[tail] = k
                    tail += 1
            if found >= 0:
                break
    path = np.zeros((nz, nx), dtype=np.bool_)
    if found < 0:
        return path
    k = found
    while parent[k] != k:
        path[k // nx, k % nx] = True
        k = parent[k]
    path[k // nx, k % nx] = True
    return path


def reach(ok, mask):
    """The nodes of `ok` (inside `mask`) joined to the ground outside the
    mask through `ok` nodes, by eight neighbours: what can be walked to from
    the floor."""
    labels, _ = ndimage.label(ok | ~mask, structure=np.ones((3, 3)))
    return (labels == labels[0, 0]) & mask


def way_down(ok, mask, heights, share=1.0):
    """The shortest way (by nodes, eight neighbours) down to the floor,
    through `ok` nodes, from the highest node that can be walked to from the
    floor and stands no higher than `share` of the highest such: (the way as
    a mask, the height of its top, the height of the highest node walked
    to). Empty when nothing inside can be reached."""
    reached = reach(ok, mask)
    if not reached.any():
        return np.zeros_like(mask), 0.0, 0.0
    highest = float(heights[reached].max())
    top = int(np.argmax(np.where(reached & (heights <= share * highest), heights, -1.0)))
    j, i = divmod(top, mask.shape[1])
    return (_way(np.ascontiguousarray(reached), np.ascontiguousarray(~mask), j, i), float(heights[j, i]),
            highest)
