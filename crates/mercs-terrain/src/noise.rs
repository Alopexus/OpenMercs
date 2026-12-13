//! Seeded value noise in octaves, and the bound on its slope.
//!
//! **Only `+`, `-`, `*`, `/` and `floor` in `f64`**, each of which IEEE 754
//! defines exactly, in a fixed order, on values from the integer hash. No
//! `sin`, `exp`, `pow` or `powi`: those come from a platform's maths library
//! or an LLVM intrinsic and may differ in the last bit between machines,
//! which a shared multiplayer ground cannot afford. Rust never fuses a
//! multiply and an add on its own, so the order written is the order run.
//!
//! The coordinates arrive in `f64` and are divided by the wavelength before
//! anything else, so a point 640,000 units from the origin keeps its
//! position to a nanometre. Nothing here subtracts two world points in `f32`.

use crate::hash;

/// One octave: its wavelength in world units (centimetres) and its weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Octave {
    pub wavelength: f64,
    pub weight: f64,
}

/// The octaves of version 1 of the rule: 1,024 m down to 32 m, each half the
/// last in wavelength and in weight.
///
/// Every octave contributes the same share of the slope bound, because its
/// weight and wavelength halve together. The long ones give the rolling
/// ground room for heights of tens of metres under the cap; the short ones
/// break it up. Rocky detail finer than 32 m is left to the materials: at a
/// few centimetres of height it would cost slope budget and could not be
/// seen at walking scale.
pub const OCTAVES: [Octave; 6] = [
    Octave {
        wavelength: 102_400.0,
        weight: 1.0,
    },
    Octave {
        wavelength: 51_200.0,
        weight: 0.5,
    },
    Octave {
        wavelength: 25_600.0,
        weight: 0.25,
    },
    Octave {
        wavelength: 12_800.0,
        weight: 0.125,
    },
    Octave {
        wavelength: 6_400.0,
        weight: 0.0625,
    },
    Octave {
        wavelength: 3_200.0,
        weight: 0.031_25,
    },
];

/// The greatest slope of the quintic fade, `30 t²(1 - t)²` at `t = ½`.
pub const FADE_SLOPE_MAX: f64 = 1.875;

/// The greatest gradient of one octave times its wavelength, for lattice
/// values in `[-1, 1]`: `3.75`.
///
/// Along `x` the derivative is `fade'(tx) / L` times a blend of two lattice
/// differences, each at most 2, so at most `1.875 × 2 / L`, and the same
/// along `z`. The two cannot both be at their greatest: the gradient is
/// linear in the four corner values, so its length is greatest at one of the
/// sixteen sign patterns, and over all sixteen on a 4,001² grid of cell
/// positions the greatest length is exactly `3.75`, on a cell edge where the
/// cross component vanishes (`octave_gradient_bound_is_the_cell_maximum`
/// repeats the search). The looser `3.75 × √2` would cost the cap a third
/// of its amplitude.
pub const OCTAVE_GRADIENT_BOUND: f64 = FADE_SLOPE_MAX * 2.0;

/// The quintic fade `6t⁵ - 15t⁴ + 10t³`, whose first and second derivatives
/// vanish at both ends, so the surface has no creases at lattice lines.
#[must_use]
pub fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// One octave of value noise at `(x, z)`, in `[-1, 1]`.
#[must_use]
pub fn value_noise(seed: u64, octave: u32, wavelength: f64, x: f64, z: f64) -> f64 {
    lattice_noise(seed, octave, x / wavelength, z / wavelength)
}

/// **A rotation of one octave's lattice** (recipe 3, N16): `cos` and `sin`
/// of its angle as the legs of a Pythagorean triple over its hypotenuse, so
/// no `sin` or `cos` is called, and its offset in lattice cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    pub cos: f64,
    pub sin: f64,
    pub offset: [f64; 2],
}

/// **The six octaves' turns** (recipe 3), longest first: 36.9°, 81.2°,
/// 22.6°, 67.4°, 8.8° and 53.1°, from the triples 3-4-5, 13-84-85 and
/// 5-12-13. A square lattice turned a quarter is itself, so what matters is
/// the angle modulo 90°: the six sit 13.8° to 17.6° apart, and each octave
/// is 31° to 45° off the next. Each lattice is also shifted off the origin
/// by a different fraction of a cell, so no lattice point of one octave sits
/// on another's.
///
/// A rotation keeps a gradient's length (to the rounding of the two
/// constants), so each octave keeps [`OCTAVE_GRADIENT_BOUND`] and
/// [`gradient_bound`] holds for [`fbm_turned`] as for [`fbm`].
pub const TURNS: [Turn; 6] = [
    Turn {
        cos: 4.0 / 5.0,
        sin: 3.0 / 5.0,
        offset: [0.618_034, 0.381_966],
    },
    Turn {
        cos: 13.0 / 85.0,
        sin: 84.0 / 85.0,
        offset: [0.236_068, 0.854_102],
    },
    Turn {
        cos: 12.0 / 13.0,
        sin: 5.0 / 13.0,
        offset: [0.472_136, 0.090_170],
    },
    Turn {
        cos: 5.0 / 13.0,
        sin: 12.0 / 13.0,
        offset: [0.708_204, 0.326_238],
    },
    Turn {
        cos: 84.0 / 85.0,
        sin: 13.0 / 85.0,
        offset: [0.944_272, 0.562_306],
    },
    Turn {
        cos: 3.0 / 5.0,
        sin: 4.0 / 5.0,
        offset: [0.180_340, 0.798_374],
    },
];

/// One octave of value noise on a turned lattice (recipe 3), in `[-1, 1]`.
///
/// The lattice coordinates are `((c x - s z) / L + ox, (s x + c z) / L + oz)`,
/// in that order of operations: each product of a world coordinate is taken
/// before the two are combined, and the division comes before the offset,
/// so a point 640,000 units out keeps its position to a nanometre.
#[must_use]
pub fn turned_noise(seed: u64, octave: u32, wavelength: f64, turn: &Turn, x: f64, z: f64) -> f64 {
    let gx = (turn.cos * x - turn.sin * z) / wavelength + turn.offset[0];
    let gz = (turn.sin * x + turn.cos * z) / wavelength + turn.offset[1];
    lattice_noise(seed, octave, gx, gz)
}

/// **[`turned_noise`] and its gradient** (recipe 6's cliffs, R9):
/// `[value, ∂/∂x, ∂/∂z]`, the gradient in value per world unit. The value is
/// [`turned_noise`]'s to the bit (the same operations in the same order); the
/// gradient is the formula's own derivative, the fade's `30 t²(1 - t)²`
/// through the blend, turned back by the lattice's rotation and divided by
/// the wavelength, so it costs no further hash.
#[must_use]
pub fn turned_noise_gradient(
    seed: u64,
    octave: u32,
    wavelength: f64,
    turn: &Turn,
    x: f64,
    z: f64,
) -> [f64; 3] {
    let gx = (turn.cos * x - turn.sin * z) / wavelength + turn.offset[0];
    let gz = (turn.sin * x + turn.cos * z) / wavelength + turn.offset[1];
    let fx = gx.floor();
    let fz = gz.floor();
    let tx = gx - fx;
    let tz = gz - fz;
    let ix = fx as i64;
    let iz = fz as i64;
    let a = hash::unit_value(hash::lattice(seed, octave, ix, iz));
    let b = hash::unit_value(hash::lattice(seed, octave, ix.wrapping_add(1), iz));
    let c = hash::unit_value(hash::lattice(seed, octave, ix, iz.wrapping_add(1)));
    let d = hash::unit_value(hash::lattice(
        seed,
        octave,
        ix.wrapping_add(1),
        iz.wrapping_add(1),
    ));
    let u = fade(tx);
    let w = fade(tz);
    let near = a + (b - a) * u;
    let far = c + (d - c) * u;
    let value = near + (far - near) * w;
    // The derivatives along the lattice's own axes, per cell.
    let du = fade_slope(tx);
    let dw = fade_slope(tz);
    let along_x = ((b - a) + ((d - c) - (b - a)) * w) * du;
    let along_z = (far - near) * dw;
    // Back to the world's axes: the lattice coordinate is `(c x - s z) / L`
    // along its first axis and `(s x + c z) / L` along its second.
    [
        value,
        (turn.cos * along_x + turn.sin * along_z) / wavelength,
        (turn.cos * along_z - turn.sin * along_x) / wavelength,
    ]
}

/// The quintic fade's slope, `30 t²(1 - t)²`.
#[must_use]
pub fn fade_slope(t: f64) -> f64 {
    let s = t * (1.0 - t);
    30.0 * s * s
}

/// The octaves of [`OCTAVES`] on the turned lattices of [`TURNS`], every
/// wavelength times `breadth`, the octaves hashed as `first`, `first + 1`,
/// and so on: in `[-1, 1]`. Recipe 3's broad field takes `first = 0` and its
/// hills' detail `first = 8`, so the two are independent.
#[must_use]
pub fn fbm_turned(seed: u64, x: f64, z: f64, breadth: f64, first: u32) -> f64 {
    let mut sum = 0.0;
    for (index, octave) in OCTAVES.iter().enumerate() {
        sum += octave.weight
            * turned_noise(
                seed,
                first + index as u32,
                octave.wavelength * breadth,
                &TURNS[index],
                x,
                z,
            );
    }
    sum / total_weight()
}

/// How many of the longest octaves recipe 3's plains keep whole: two (the
/// 1,024 m and 512 m waves, times the breadth).
pub const LONG_OCTAVES: usize = 2;

/// [`fbm_turned`] in two parts, `[long, short]`: the [`LONG_OCTAVES`]
/// longest octaves and the rest, each summed in octave order and divided by
/// the total weight. `long` lies within `±0.762` and `short` within
/// `±0.238`. Recipe 3's plains keep the long part and soften the short.
#[must_use]
pub fn fbm_turned_parts(seed: u64, x: f64, z: f64, breadth: f64, first: u32) -> [f64; 2] {
    let mut parts = [0.0, 0.0];
    for (index, octave) in OCTAVES.iter().enumerate() {
        let value = octave.weight
            * turned_noise(
                seed,
                first + index as u32,
                octave.wavelength * breadth,
                &TURNS[index],
                x,
                z,
            );
        parts[usize::from(index >= LONG_OCTAVES)] += value;
    }
    let total = total_weight();
    [parts[0] / total, parts[1] / total]
}

/// Value noise at lattice coordinates `(gx, gz)`.
fn lattice_noise(seed: u64, octave: u32, gx: f64, gz: f64) -> f64 {
    let fx = gx.floor();
    let fz = gz.floor();
    let tx = gx - fx;
    let tz = gz - fz;
    let ix = fx as i64;
    let iz = fz as i64;
    let a = hash::unit_value(hash::lattice(seed, octave, ix, iz));
    let b = hash::unit_value(hash::lattice(seed, octave, ix.wrapping_add(1), iz));
    let c = hash::unit_value(hash::lattice(seed, octave, ix, iz.wrapping_add(1)));
    let d = hash::unit_value(hash::lattice(
        seed,
        octave,
        ix.wrapping_add(1),
        iz.wrapping_add(1),
    ));
    let u = fade(tx);
    let w = fade(tz);
    let near = a + (b - a) * u;
    let far = c + (d - c) * u;
    near + (far - near) * w
}

/// **The eight directions a gradient-noise corner may take** (recipe 5,
/// R8): the axes and the diagonals, unit length, the diagonals' legs the
/// literal `1/√2`, so no `sqrt` is taken at run time.
pub const GRADIENTS: [[f64; 2]; 8] = [
    [1.0, 0.0],
    [
        std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ],
    [0.0, 1.0],
    [
        -std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ],
    [-1.0, 0.0],
    [
        -std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ],
    [0.0, -1.0],
    [
        std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ],
];

/// **One octave of gradient noise on a turned lattice** (recipe 5's ridges
/// and troughs, R8), in `[-1, 1]`: zero at every lattice point, each
/// corner's direction one of [`GRADIENTS`] from the top three bits of its
/// lattice hash, the corners' dot products blended by the quintic fade and
/// scaled by `√2` (the most a two-dimensional unit-gradient blend reaches
/// is `1/√2`). Its zero lines are long winding curves crossing the lattice,
/// not the value noise's blocky contours: what a ridge or a trough is drawn
/// along. Coordinates as [`turned_noise`] takes them.
#[must_use]
pub fn turned_gradient_noise(
    seed: u64,
    octave: u32,
    wavelength: f64,
    turn: &Turn,
    x: f64,
    z: f64,
) -> f64 {
    let gx = (turn.cos * x - turn.sin * z) / wavelength + turn.offset[0];
    let gz = (turn.sin * x + turn.cos * z) / wavelength + turn.offset[1];
    let fx = gx.floor();
    let fz = gz.floor();
    let tx = gx - fx;
    let tz = gz - fz;
    let ix = fx as i64;
    let iz = fz as i64;
    let corner = |cx: i64, cz: i64, dx: f64, dz: f64| {
        let g = GRADIENTS[(hash::lattice(seed, octave, cx, cz) >> 61) as usize];
        g[0] * dx + g[1] * dz
    };
    let a = corner(ix, iz, tx, tz);
    let b = corner(ix.wrapping_add(1), iz, tx - 1.0, tz);
    let c = corner(ix, iz.wrapping_add(1), tx, tz - 1.0);
    let d = corner(ix.wrapping_add(1), iz.wrapping_add(1), tx - 1.0, tz - 1.0);
    let u = fade(tx);
    let w = fade(tz);
    let near = a + (b - a) * u;
    let far = c + (d - c) * u;
    let value = (near + (far - near) * w) * std::f64::consts::SQRT_2;
    value.clamp(-1.0, 1.0)
}

/// **[`turned_gradient_noise`] and its gradient** (recipe 6's cliffs, R9):
/// `[value, ∂/∂x, ∂/∂z]`, the gradient in value per world unit. The value is
/// [`turned_gradient_noise`]'s to the bit; the gradient is the formula's own
/// derivative (each corner's dot product is linear in the cell position,
/// blended by the fade), zero where the value is held to `±1`, turned back
/// by the lattice's rotation and divided by the wavelength. No further hash.
#[must_use]
pub fn turned_gradient_noise_gradient(
    seed: u64,
    octave: u32,
    wavelength: f64,
    turn: &Turn,
    x: f64,
    z: f64,
) -> [f64; 3] {
    let gx = (turn.cos * x - turn.sin * z) / wavelength + turn.offset[0];
    let gz = (turn.sin * x + turn.cos * z) / wavelength + turn.offset[1];
    let fx = gx.floor();
    let fz = gz.floor();
    let tx = gx - fx;
    let tz = gz - fz;
    let ix = fx as i64;
    let iz = fz as i64;
    let direction =
        |cx: i64, cz: i64| GRADIENTS[(hash::lattice(seed, octave, cx, cz) >> 61) as usize];
    let (ga, gb, gc, gd) = (
        direction(ix, iz),
        direction(ix.wrapping_add(1), iz),
        direction(ix, iz.wrapping_add(1)),
        direction(ix.wrapping_add(1), iz.wrapping_add(1)),
    );
    let a = ga[0] * tx + ga[1] * tz;
    let b = gb[0] * (tx - 1.0) + gb[1] * tz;
    let c = gc[0] * tx + gc[1] * (tz - 1.0);
    let d = gd[0] * (tx - 1.0) + gd[1] * (tz - 1.0);
    let u = fade(tx);
    let w = fade(tz);
    let near = a + (b - a) * u;
    let far = c + (d - c) * u;
    let raw = (near + (far - near) * w) * std::f64::consts::SQRT_2;
    let value = raw.clamp(-1.0, 1.0);
    if value != raw {
        return [value, 0.0, 0.0];
    }
    let (du, dw) = (fade_slope(tx), fade_slope(tz));
    // Along the lattice's first axis, then its second.
    let near_x = ga[0] + (gb[0] - ga[0]) * u + (b - a) * du;
    let far_x = gc[0] + (gd[0] - gc[0]) * u + (d - c) * du;
    let near_z = ga[1] + (gb[1] - ga[1]) * u;
    let far_z = gc[1] + (gd[1] - gc[1]) * u;
    let along_x = (near_x + (far_x - near_x) * w) * std::f64::consts::SQRT_2;
    let along_z = (near_z + (far_z - near_z) * w + (far - near) * dw) * std::f64::consts::SQRT_2;
    [
        value,
        (turn.cos * along_x + turn.sin * along_z) / wavelength,
        (turn.cos * along_z - turn.sin * along_x) / wavelength,
    ]
}

/// The sum of the octaves' weights, in octave order.
#[must_use]
pub fn total_weight() -> f64 {
    let mut total = 0.0;
    for octave in &OCTAVES {
        total += octave.weight;
    }
    total
}

/// The octaves summed and normalised by their total weight: in `[-1, 1]`.
///
/// Summed in octave order, then divided once.
#[must_use]
pub fn fbm(seed: u64, x: f64, z: f64) -> f64 {
    fbm_broad(seed, x, z, 1.0)
}

/// [`fbm`] with every octave's wavelength multiplied by `breadth` (recipe
/// 2's broader forms, [`crate::relief::Recipe`]): the same hills, `breadth`
/// times wider, and their gradient divided by it.
///
/// At a breadth of exactly `1.0` each wavelength is multiplied by one,
/// which IEEE 754 leaves exact, so this is [`fbm`] to the bit.
#[must_use]
pub fn fbm_broad(seed: u64, x: f64, z: f64, breadth: f64) -> f64 {
    let mut sum = 0.0;
    for (index, octave) in OCTAVES.iter().enumerate() {
        sum += octave.weight * value_noise(seed, index as u32, octave.wavelength * breadth, x, z);
    }
    sum / total_weight()
}

/// An upper bound on the gradient of [`fbm`], in height units per world unit
/// per unit of amplitude.
///
/// The sum over octaves of `weight / total * OCTAVE_GRADIENT_BOUND /
/// wavelength`. It is a bound, not the maximum: the octaves' steepest points
/// rarely coincide, and one octave's steepest `x` and `z` slopes cannot
/// coincide at all, so the measured slope sits well below it.
#[must_use]
pub fn gradient_bound() -> f64 {
    let total = total_weight();
    let mut bound = 0.0;
    for octave in &OCTAVES {
        bound += octave.weight / total * OCTAVE_GRADIENT_BOUND / octave.wavelength;
    }
    bound
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_meets_its_ends_flat() {
        assert_eq!(fade(0.0), 0.0);
        assert_eq!(fade(1.0), 1.0);
        assert_eq!(fade(0.5), 0.5);
        // Its slope at the middle is the bound the slope cap uses.
        let h = 1e-6;
        let slope = (fade(0.5 + h) - fade(0.5 - h)) / (2.0 * h);
        assert!((slope - FADE_SLOPE_MAX).abs() < 1e-6, "{slope}");
    }

    /// The cell search behind [`OCTAVE_GRADIENT_BOUND`], at 801² positions.
    #[test]
    fn octave_gradient_bound_is_the_cell_maximum() {
        let slope = |t: f64| 30.0 * t * t * (1.0 - t) * (1.0 - t);
        let n = 800;
        let mut greatest: f64 = 0.0;
        for pattern in 0..16_u32 {
            let corner = |bit: u32| if pattern & (1 << bit) == 0 { -1.0 } else { 1.0 };
            let (a, b, c, d) = (corner(0), corner(1), corner(2), corner(3));
            for i in 0..=n {
                let tx = f64::from(i) / f64::from(n);
                let (u, du) = (fade(tx), slope(tx));
                for j in 0..=n {
                    let tz = f64::from(j) / f64::from(n);
                    let (w, dw) = (fade(tz), slope(tz));
                    let gx = du * ((b - a) * (1.0 - w) + (d - c) * w);
                    let gz = dw * ((c - a) * (1.0 - u) + (d - b) * u);
                    greatest = greatest.max((gx * gx + gz * gz).sqrt());
                }
            }
        }
        assert!(greatest <= OCTAVE_GRADIENT_BOUND + 1e-12, "{greatest}");
        assert!(greatest > OCTAVE_GRADIENT_BOUND - 1e-9, "{greatest}");
    }

    #[test]
    fn noise_takes_its_lattice_values_at_lattice_points() {
        let seed = hash::seed("sig2scn1", 1);
        for (ix, iz) in [(0_i64, 0_i64), (3, -2), (-5, 7)] {
            let x = ix as f64 * 6_400.0;
            let z = iz as f64 * 6_400.0;
            let expected = hash::unit_value(hash::lattice(seed, 3, ix, iz));
            assert_eq!(value_noise(seed, 3, 6_400.0, x, z), expected);
        }
    }

    /// A breadth of one is the plain noise to the bit, and a breadth of `k`
    /// is the plain noise at the point `k` times nearer the origin, up to
    /// the rounding of a division.
    #[test]
    fn a_broad_noise_is_the_noise_stretched() {
        let seed = hash::seed("sig2scn1", 1);
        for i in -50..50 {
            let x = f64::from(i) * 3_217.75 + 164_677.0;
            let z = f64::from(i) * -1_999.5;
            assert_eq!(
                fbm_broad(seed, x, z, 1.0).to_bits(),
                fbm(seed, x, z).to_bits()
            );
            let broad = fbm_broad(seed, x * 4.0, z * 4.0, 4.0);
            assert!((broad - fbm(seed, x, z)).abs() < 1e-12, "{x},{z}");
        }
    }

    /// The turns are rotations: unit length to the rounding of their two
    /// constants, all different, and no turn a quarter-turn of another (the
    /// lattice is square, so a quarter-turn would be the same lattice).
    #[test]
    fn the_turns_are_rotations_and_all_different() {
        for (i, turn) in TURNS.iter().enumerate() {
            let length = turn.cos * turn.cos + turn.sin * turn.sin;
            assert!((length - 1.0).abs() < 1e-15, "turn {i}: {length}");
            let angle = turn.sin.atan2(turn.cos).to_degrees();
            for (j, other) in TURNS.iter().enumerate().skip(i + 1) {
                let between = (angle - other.sin.atan2(other.cos).to_degrees()).rem_euclid(90.0);
                assert!(
                    between > 13.0 && between < 77.0,
                    "turns {i} and {j} are {between:.1}° apart, modulo a quarter"
                );
            }
        }
    }

    /// A turned octave keeps the value noise's gradient bound: its steepest
    /// central difference over a dense sweep stays under `3.75 / L`.
    #[test]
    fn a_turned_octave_keeps_the_gradient_bound() {
        let seed = hash::seed("lut4scn1", 1);
        let wavelength = 6_400.0;
        let h = 0.5;
        let mut steepest: f64 = 0.0;
        for i in 0..400 {
            for j in 0..400 {
                let x = 100_000.0 + f64::from(i) * 47.0;
                let z = -50_000.0 + f64::from(j) * 53.0;
                for turn in &TURNS {
                    let at = |x, z| turned_noise(seed, 2, wavelength, turn, x, z);
                    let gx = (at(x + h, z) - at(x - h, z)) / (2.0 * h);
                    let gz = (at(x, z + h) - at(x, z - h)) / (2.0 * h);
                    steepest = steepest.max((gx * gx + gz * gz).sqrt());
                }
            }
        }
        let bound = OCTAVE_GRADIENT_BOUND / wavelength;
        assert!(steepest <= bound * 1.001, "{steepest} > {bound}");
        assert!(
            steepest > bound * 0.5,
            "the sweep found too little: {steepest}"
        );
    }

    #[test]
    fn turned_fbm_stays_in_range() {
        let seed = hash::seed("mcc1scn1", 1);
        for i in -200..200 {
            let x = f64::from(i) * 1_237.5;
            let z = f64::from(i) * -611.25 - 640_000.0;
            for (breadth, first) in [(1.0, 0), (4.0, 0), (1.5, 8)] {
                let n = fbm_turned(seed, x, z, breadth, first);
                assert!((-1.0..=1.0).contains(&n), "{n} at {x},{z}");
            }
        }
    }

    #[test]
    fn fbm_stays_in_range() {
        let seed = hash::seed("bet1scn1", 1);
        for i in -200..200 {
            let x = f64::from(i) * 1_237.5;
            let z = f64::from(i) * -611.25 + 640_000.0;
            let n = fbm(seed, x, z);
            assert!((-1.0..=1.0).contains(&n), "{n} at {x},{z}");
        }
    }

    /// **The turned gradient noise's gradient** (R9): its value is the
    /// noise's to the bit, and its gradient the noise's own slope, against
    /// central differences 1 mm apart on every turn.
    #[test]
    fn the_turned_gradient_noise_gradient_is_the_noise_s_slope() {
        let seed = hash::seed("bet1scn1", 1);
        let h = 0.1;
        let mut steep = 0;
        for (k, turn) in TURNS.iter().enumerate() {
            for i in 0..400 {
                let x = -164_677.0 + f64::from(i) * 377.3;
                let z = 12_000.0 + f64::from(i) * 211.9;
                let [value, gx, gz] =
                    turned_gradient_noise_gradient(seed, 25, 75_000.0, turn, x, z);
                let at = |x, z| turned_gradient_noise(seed, 25, 75_000.0, turn, x, z);
                assert_eq!(
                    value.to_bits(),
                    at(x, z).to_bits(),
                    "turn {k} at ({x}, {z})"
                );
                let dx = (at(x + h, z) - at(x - h, z)) / (2.0 * h);
                let dz = (at(x, z + h) - at(x, z - h)) / (2.0 * h);
                let scale = 3.0 / 75_000.0;
                assert!(
                    (gx - dx).abs() < 1e-6 * scale,
                    "turn {k}: {gx} against {dx}"
                );
                assert!(
                    (gz - dz).abs() < 1e-6 * scale,
                    "turn {k}: {gz} against {dz}"
                );
                steep += usize::from(gx.hypot(gz) > 0.5 / 75_000.0);
            }
        }
        assert!(steep > 1_000, "the sweep met slopes: {steep}");
    }

    /// **The turned noise's gradient** (R9): its value is the noise's to the
    /// bit, and its gradient the noise's own slope, against central
    /// differences 1 mm apart on every turn.
    #[test]
    fn the_turned_noise_gradient_is_the_noise_s_slope() {
        let seed = hash::seed("buz1scn1", 1);
        let h = 0.1;
        for (k, turn) in TURNS.iter().enumerate() {
            for i in 0..400 {
                let x = 164_677.0 + f64::from(i) * 377.3;
                let z = -12_000.0 + f64::from(i) * 211.9;
                let [value, gx, gz] = turned_noise_gradient(seed, 19, 56_400.0, turn, x, z);
                let at = |x, z| turned_noise(seed, 19, 56_400.0, turn, x, z);
                assert_eq!(
                    value.to_bits(),
                    at(x, z).to_bits(),
                    "turn {k} at ({x}, {z})"
                );
                let dx = (at(x + h, z) - at(x - h, z)) / (2.0 * h);
                let dz = (at(x, z + h) - at(x, z - h)) / (2.0 * h);
                let scale = OCTAVE_GRADIENT_BOUND / 56_400.0;
                assert!(
                    (gx - dx).abs() < 1e-6 * scale,
                    "turn {k}: {gx} against {dx}"
                );
                assert!(
                    (gz - dz).abs() < 1e-6 * scale,
                    "turn {k}: {gz} against {dz}"
                );
            }
        }
    }
}
