//! Lattice noise for shapes and maps, hashed with integers.
//!
//! The lattice values come from [`crate::rng::mix`] over the cell's integer
//! coordinates and a seed, never from `sin` (memory: a `sin` hash at a large
//! argument differs by implementation). Interpolation is the quintic fade,
//! so the noise and its first two derivatives are continuous.
//!
//! The 2D functions take a **period** in cells and wrap the lattice, so a map
//! built from them tiles exactly: the texel at `u = 1` is the texel at `u = 0`.

use crate::rng::mix;

fn lattice(seed: u64, x: i64, y: i64, z: i64) -> f32 {
    let h = mix(seed ^ mix(x as u64 ^ mix(y as u64 ^ mix(z as u64))));
    (h >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Value noise in 3D, in `[-1, 1]`.
#[must_use]
pub fn value3(seed: u64, p: [f32; 3]) -> f32 {
    let fx = p[0].floor();
    let fy = p[1].floor();
    let fz = p[2].floor();
    let (x, y, z) = (fx as i64, fy as i64, fz as i64);
    let (tx, ty, tz) = (fade(p[0] - fx), fade(p[1] - fy), fade(p[2] - fz));
    let c = |dx: i64, dy: i64, dz: i64| lattice(seed, x + dx, y + dy, z + dz);
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), tx);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), tx);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), tx);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), tx);
    lerp(lerp(x00, x10, ty), lerp(x01, x11, ty), tz)
}

/// Fractal sum of [`value3`], normalised back into about `[-1, 1]`.
#[must_use]
pub fn fbm3(seed: u64, p: [f32; 3], octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 1.0;
    let mut total = 0.0;
    let mut f = 1.0;
    for octave in 0..octaves {
        let s = mix(seed ^ u64::from(octave));
        sum += amplitude * value3(s, [p[0] * f, p[1] * f, p[2] * f]);
        total += amplitude;
        amplitude *= 0.5;
        f *= 2.0;
    }
    sum / total
}

/// Periodic value noise in 2D: `u` and `v` in cells, wrapping every
/// `period` cells on both axes.
#[must_use]
pub fn tile2(seed: u64, u: f32, v: f32, period: [i64; 2]) -> f32 {
    let fx = u.floor();
    let fy = v.floor();
    let (x, y) = (fx as i64, fy as i64);
    let (tx, ty) = (fade(u - fx), fade(v - fy));
    let c = |dx: i64, dy: i64| {
        lattice(
            seed,
            (x + dx).rem_euclid(period[0]),
            (y + dy).rem_euclid(period[1]),
            0,
        )
    };
    lerp(lerp(c(0, 0), c(1, 0), tx), lerp(c(0, 1), c(1, 1), tx), ty)
}

/// Fractal [`tile2`] over the unit square, tiling exactly: `base` is the
/// first octave's cell count on each axis, doubled per octave.
#[must_use]
pub fn fbm_tile2(seed: u64, u: f32, v: f32, base: [i64; 2], octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 1.0;
    let mut total = 0.0;
    let mut period = base;
    for octave in 0..octaves {
        let s = mix(seed ^ u64::from(octave));
        sum += amplitude * tile2(s, u * period[0] as f32, v * period[1] as f32, period);
        total += amplitude;
        amplitude *= 0.5;
        period = [period[0] * 2, period[1] * 2];
    }
    sum / total
}

/// Periodic cellular noise over the unit square: the distances, in cells, to
/// the nearest and second-nearest feature point. One point per cell.
#[must_use]
pub fn cells_tile2(seed: u64, u: f32, v: f32, period: [i64; 2]) -> (f32, f32) {
    let px = u * period[0] as f32;
    let py = v * period[1] as f32;
    let cx = px.floor() as i64;
    let cy = py.floor() as i64;
    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let gx = cx + dx;
            let gy = cy + dy;
            let wx = gx.rem_euclid(period[0]);
            let wy = gy.rem_euclid(period[1]);
            let h = mix(seed ^ mix(wx as u64 ^ mix(wy as u64)));
            let ox = (h & 0xFFFF) as f32 / 65_536.0;
            let oy = ((h >> 16) & 0xFFFF) as f32 / 65_536.0;
            let fx = gx as f32 + ox - px;
            let fy = gy as f32 + oy - py;
            let d = (fx * fx + fy * fy).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiled_noise_tiles() {
        for i in 0..32 {
            let t = i as f32 / 32.0;
            let a = fbm_tile2(9, 0.0, t, [4, 3], 4);
            let b = fbm_tile2(9, 1.0, t, [4, 3], 4);
            assert!((a - b).abs() < 1e-5, "u wraps at {t}: {a} against {b}");
            let a = fbm_tile2(9, t, 0.0, [4, 3], 4);
            let b = fbm_tile2(9, t, 1.0, [4, 3], 4);
            assert!((a - b).abs() < 1e-5, "v wraps at {t}: {a} against {b}");
            let (a1, a2) = cells_tile2(3, 0.0, t, [5, 5]);
            let (b1, b2) = cells_tile2(3, 1.0, t, [5, 5]);
            assert!((a1 - b1).abs() < 1e-4 && (a2 - b2).abs() < 1e-4);
        }
    }

    #[test]
    fn the_noise_stays_in_range_and_moves() {
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        for i in 0..2_000 {
            let p = [i as f32 * 0.137, i as f32 * 0.071, i as f32 * 0.029];
            let n = value3(5, p);
            assert!((-1.0..=1.0).contains(&n));
            low = low.min(n);
            high = high.max(n);
        }
        assert!(high - low > 1.0, "the noise barely varies: {low}..{high}");
    }
}
