//! The generator's structure: integer hashes and periodic noise.
//!
//! **Deterministic on any machine.** Every random choice is an integer hash
//! of integer lattice coordinates, and every float is made with `+`, `-`,
//! `*`, `/`, `sqrt`, `floor`, `abs`, `min` and `max`, which IEEE 754 rounds
//! the same way everywhere. Nothing here calls a platform transcendental
//! (`sin`, `cos`, `exp`, `ln`, `powf`, `powi`): their last bits differ by
//! library and by GPU, and a threshold on one picks differently on another
//! machine (memory note *shader-hash-integer*). A test reads this crate's
//! sources and refuses one.
//!
//! **Periodic.** Every pattern takes a point in tile units, where one tile is
//! `[0, 1)` square, and repeats exactly once per tile: each lattice is a whole
//! number of cells across and its indices wrap, so a texture made from them
//! tiles without a seam at any resolution.

/// A 32-bit integer mix (Chris Wellons' `lowbias32`): every input bit moves
/// every output bit.
#[must_use]
pub const fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// The hash of a lattice point under a seed.
#[must_use]
pub const fn hash3(a: u32, b: u32, seed: u32) -> u32 {
    mix(a ^ mix(b ^ mix(seed)))
}

/// A seed derived from another and a salt, so two uses of one seed differ.
#[must_use]
pub const fn salt(seed: u32, salt: u32) -> u32 {
    mix(seed ^ mix(salt.wrapping_add(0x9e37_79b9)))
}

/// A hash as a float in `[0, 1)`, from its top 24 bits (exact in `f32`).
#[must_use]
pub fn unit(hash: u32) -> f32 {
    (hash >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// `t` clamped to `[0, 1]`.
#[must_use]
pub fn saturate(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Hermite step from `edge0` to `edge1`; reversed edges give a falling step.
#[must_use]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge0 == edge1 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = saturate((x - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

#[must_use]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Quintic fade, `6t^5 - 15t^4 + 10t^3`: continuous to the second derivative,
/// so the normal map shows no lattice.
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Sixteen unit gradients, every 22.5 degrees, as literals.
const GRADIENTS: [[f32; 2]; 16] = [
    [1.0, 0.0],
    [0.923_879_5, 0.382_683_43],
    [0.707_106_77, 0.707_106_77],
    [0.382_683_43, 0.923_879_5],
    [0.0, 1.0],
    [-0.382_683_43, 0.923_879_5],
    [-0.707_106_77, 0.707_106_77],
    [-0.923_879_5, 0.382_683_43],
    [-1.0, 0.0],
    [-0.923_879_5, -0.382_683_43],
    [-0.707_106_77, -0.707_106_77],
    [-0.382_683_43, -0.923_879_5],
    [0.0, -1.0],
    [0.382_683_43, -0.923_879_5],
    [0.707_106_77, -0.707_106_77],
    [0.923_879_5, -0.382_683_43],
];

/// A lattice coordinate wrapped into `[0, period)`.
fn wrap(i: i64, period: u32) -> u32 {
    i.rem_euclid(i64::from(period)) as u32
}

/// The integer cell and the fraction within it of `t` cells.
fn split(t: f32) -> (i64, f32) {
    let floor = t.floor();
    (floor as i64, t - floor)
}

/// Gradient noise on a `period` by `period` lattice over one tile, about
/// `[-1, 1]`, repeating once per tile.
#[must_use]
pub fn gradient(u: f32, v: f32, period: u32, seed: u32) -> f32 {
    let period = period.max(1);
    let (ix, fx) = split(u * period as f32);
    let (iy, fy) = split(v * period as f32);
    let corner = |dx: i64, dy: i64| {
        let g =
            GRADIENTS[(hash3(wrap(ix + dx, period), wrap(iy + dy, period), seed) & 15) as usize];
        g[0] * (fx - dx as f32) + g[1] * (fy - dy as f32)
    };
    let (sx, sy) = (fade(fx), fade(fy));
    let bottom = lerp(corner(0, 0), corner(1, 0), sx);
    let top = lerp(corner(0, 1), corner(1, 1), sx);
    // A 2D gradient noise peaks at sqrt(1/2); scale it out to about one.
    lerp(bottom, top, sy) * std::f32::consts::SQRT_2
}

/// Fractal sum of `octaves` gradient noises, the first `scale` cells across,
/// each next twice as fine and `gain` as strong; about `[-1, 1]`.
#[must_use]
pub fn fbm(u: f32, v: f32, scale: u32, octaves: u32, gain: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 1.0;
    let mut total = 0.0;
    for octave in 0..octaves.max(1) {
        let period = scale.max(1).saturating_mul(1 << octave.min(16));
        sum += amplitude * gradient(u, v, period, salt(seed, octave));
        total += amplitude;
        amplitude *= gain;
    }
    sum / total
}

/// Ridged fractal noise, `[0, 1]`: sharp crests where the noise crosses
/// zero, for strata and wind-cut rock.
#[must_use]
pub fn ridged(u: f32, v: f32, scale: u32, octaves: u32, gain: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 1.0;
    let mut total = 0.0;
    for octave in 0..octaves.max(1) {
        let period = scale.max(1).saturating_mul(1 << octave.min(16));
        let ridge = 1.0 - gradient(u, v, period, salt(seed, octave)).abs().min(1.0);
        sum += amplitude * ridge * ridge;
        total += amplitude;
        amplitude *= gain;
    }
    sum / total
}

/// The nearest feature points of a periodic Voronoi diagram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cells {
    /// Distance to the nearest feature point, in cells.
    pub f1: f32,
    /// Distance to the second nearest.
    pub f2: f32,
    /// Distance to the nearest cell border, in cells.
    pub border: f32,
    /// The nearest cell's hash, its identity for colour and height.
    pub id: u32,
}

/// The feature point of lattice cell `(cx, cy)`, relative to that cell's
/// corner, `jitter` from its centre.
fn feature(cx: u32, cy: u32, jitter: f32, seed: u32) -> (f32, f32, u32) {
    let h = hash3(cx, cy, seed);
    let jx = unit(mix(h ^ 0x68e3_1da4)) - 0.5;
    let jy = unit(mix(h ^ 0xb529_7a4d)) - 0.5;
    (0.5 + jitter * jx, 0.5 + jitter * jy, h)
}

/// A periodic Voronoi diagram `scale` cells across, with the exact distance
/// to the border (Quilez's two passes), so cracks and plate bevels keep one
/// width everywhere.
#[must_use]
pub fn cells(u: f32, v: f32, scale: u32, jitter: f32, seed: u32) -> Cells {
    let scale = scale.max(1);
    let (ix, fx) = split(u * scale as f32);
    let (iy, fy) = split(v * scale as f32);
    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    let mut nearest = (0.0, 0.0);
    let mut nearest_cell = (0i64, 0i64);
    let mut id = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (px, py, h) = feature(wrap(ix + dx, scale), wrap(iy + dy, scale), jitter, seed);
            let rx = dx as f32 + px - fx;
            let ry = dy as f32 + py - fy;
            let d = rx * rx + ry * ry;
            if d < f1 {
                f2 = f1;
                f1 = d;
                nearest = (rx, ry);
                nearest_cell = (dx, dy);
                id = h;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    let mut border = f32::MAX;
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (cx, cy) = (nearest_cell.0 + dx, nearest_cell.1 + dy);
            if (cx, cy) == nearest_cell {
                continue;
            }
            let (px, py, _) = feature(wrap(ix + cx, scale), wrap(iy + cy, scale), jitter, seed);
            let rx = cx as f32 + px - fx;
            let ry = cy as f32 + py - fy;
            let (ex, ey) = (rx - nearest.0, ry - nearest.1);
            let length = (ex * ex + ey * ey).sqrt();
            if length > 1e-6 {
                let mx = 0.5 * (nearest.0 + rx);
                let my = 0.5 * (nearest.1 + ry);
                border = border.min((mx * ex + my * ey) / length);
            }
        }
    }
    Cells {
        f1: f1.sqrt(),
        f2: f2.sqrt(),
        border: border.max(0.0),
        id,
    }
}

/// A direction from a hash: a point in the unit square's disc, normalised.
/// Not uniform in angle, and does not need to be.
#[must_use]
pub fn direction(hash: u32) -> (f32, f32) {
    let mut h = hash;
    for _ in 0..8 {
        let x = unit(mix(h ^ 0x1b87_3593)) * 2.0 - 1.0;
        let y = unit(mix(h ^ 0xcc9e_2d51)) * 2.0 - 1.0;
        let length = x * x + y * y;
        if length > 0.01 && length <= 1.0 {
            let length = length.sqrt();
            return (x / length, y / length);
        }
        h = mix(h.wrapping_add(0x85eb_ca6b));
    }
    (1.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pattern repeats once per tile: the value one tile over is the
    /// value here, to rounding.
    #[test]
    fn every_pattern_repeats_once_per_tile() {
        for i in 0..200u32 {
            let u = unit(mix(i)) * 0.999;
            let v = unit(mix(i + 1000)) * 0.999;
            for (du, dv) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (1.0, -1.0)] {
                let near = |a: f32, b: f32| (a - b).abs() < 2e-3;
                assert!(near(gradient(u, v, 7, 3), gradient(u + du, v + dv, 7, 3)));
                assert!(near(
                    fbm(u, v, 3, 5, 0.5, 9),
                    fbm(u + du, v + dv, 3, 5, 0.5, 9)
                ));
                assert!(near(
                    ridged(u, v, 2, 4, 0.5, 9),
                    ridged(u + du, v + dv, 2, 4, 0.5, 9)
                ));
                let (a, b) = (cells(u, v, 5, 0.9, 4), cells(u + du, v + dv, 5, 0.9, 4));
                assert_eq!(a.id, b.id);
                assert!(near(a.border, b.border) && near(a.f1, b.f1));
            }
        }
    }

    #[test]
    fn gradient_noise_stays_near_its_range_and_is_zero_on_the_lattice() {
        let mut most: f32 = 0.0;
        for i in 0..4096u32 {
            let u = unit(mix(i));
            let v = unit(mix(i ^ 0xffff));
            most = most.max(gradient(u, v, 8, 1).abs());
        }
        assert!(most > 0.5 && most <= 1.05, "{most}");
        assert_eq!(gradient(0.25, 0.5, 8, 1), 0.0);
    }

    #[test]
    fn the_border_distance_is_zero_between_two_features_and_positive_inside() {
        // On a regular lattice (no jitter) the features are the cell centres
        // and the borders are the cell edges.
        let at_edge = cells(0.2, 0.25, 5, 0.0, 1);
        assert!(at_edge.border < 1e-4, "{at_edge:?}");
        let centre = cells(0.1, 0.1, 5, 0.0, 1);
        assert!((centre.border - 0.5).abs() < 1e-4, "{centre:?}");
        assert!(centre.f1 < 1e-4);
    }

    #[test]
    fn directions_are_unit_length() {
        for i in 0..1000 {
            let (x, y) = direction(mix(i));
            assert!(((x * x + y * y) - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn steps_and_hashes_behave() {
        assert_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
        assert_eq!(smoothstep(1.0, 0.0, 2.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 0.5), 0.5);
        assert!((0..1000).all(|i| (0.0..1.0).contains(&unit(mix(i)))));
        assert_ne!(salt(1, 0), salt(1, 1));
    }
}
