//! **Recipe 3's regions** (N16, ADR 0048): where a map's ground is plains,
//! rolling ground or hills.
//!
//! The owner asked (2026-10-05) for "steeper hills in some spaces, flatter
//! plains elsewhere ... almost a sort of biome-like separation (perhaps not
//! that extreme a divide)". This is the field that says which, everywhere
//! on a map, as three weights that sum to one and change smoothly:
//!
//! 1. **Cells.** The ground is cut into cells [`CELL`] (1.6 km) square. Each
//!    cell has one site, jittered within its middle 70% by the hash.
//! 2. **A landform per cell, balanced.** Cells are grouped in blocks of three
//!    by three, and each block's nine are dealt three plains, three rolling
//!    and three hills, shuffled by the block's hash. So every 4.8 km block
//!    holds all three, as a play area should, and neighbouring cells of one
//!    landform merge into larger regions.
//! 3. **Soft borders.** A landform's weight at a point is the sum of a smooth
//!    bump `(1 - r²)³` round each of its sites within [`REACH`] (1.4 cells),
//!    over the sum for all three. That is smooth everywhere, so a border has
//!    no crease, and every point has a site within reach. Each weight is
//!    then squared twice and the three normalised again ([`SHARPEN`]), so
//!    the middle of a region is all one landform and the border between two
//!    is a few hundred metres wide.
//! 4. **Wandering borders.** The point is first moved by a gentle warp
//!    ([`WARP`], 300 m over 2.4 km waves), so no border runs straight.
//!
//! **Bit-identical on every machine**, as the rest of the crate: integer
//! hashing, `+ - * /` and `floor` in `f64`, a fixed order of operations.
//! The sites come from [`hash::lattice`] under octave numbers no other part
//! of the relief uses ([`JITTER_OCTAVE`], [`BLOCK_OCTAVE`] and
//! [`WARP_OCTAVES`]).

use crate::hash;
use crate::noise::{self, Turn};

/// What the ground is like in a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Landform {
    /// Flat open ground: the broad forms at [`crate::relief::PLAINS_SHARE`]
    /// of their height.
    Plains,
    /// Recipe 2's broad forms at full height.
    Rolling,
    /// The broad forms with steeper, narrower hills on top.
    Hills,
}

impl Landform {
    /// The three, in the order of [`weights`].
    pub const ALL: [Landform; 3] = [Landform::Plains, Landform::Rolling, Landform::Hills];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Landform::Plains => "plains",
            Landform::Rolling => "rolling",
            Landform::Hills => "hills",
        }
    }

    /// The landform with the greatest weight.
    #[must_use]
    pub fn dominant(weights: [f64; 3]) -> Landform {
        let mut best = 0;
        for i in 1..3 {
            if weights[i] > weights[best] {
                best = i;
            }
        }
        Landform::ALL[best]
    }
}

/// A region cell's side: 1.6 km.
pub const CELL: f64 = 160_000.0;

/// How far a site's weight reaches, in cells: 1.4. A cell's site sits within
/// its middle 70%, so every point has its own cell's site within
/// `0.85 √2 = 1.2` cells, inside the reach; and every site within reach lies
/// in the four by four cells round the point that [`weights`] visits.
pub const REACH: f64 = 1.4;

/// How many times each weight is squared before the three are normalised
/// again: twice, so the weights go as the fourth power of the sums.
pub const SHARPEN: u32 = 2;

/// The warp: how far a point is moved before its region is looked up, and
/// the wavelength of the two value-noise octaves that move it, in world
/// units: 300 m over 2.4 km.
pub const WARP: f64 = 30_000.0;
/// See [`WARP`].
pub const WARP_WAVELENGTH: f64 = 240_000.0;

/// The octave numbers the region field hashes under: the sites' jitter,
/// the blocks' shuffle, and the warp's two directions.
pub const JITTER_OCTAVE: u32 = 48;
/// See [`JITTER_OCTAVE`].
pub const BLOCK_OCTAVE: u32 = 49;
/// See [`JITTER_OCTAVE`].
pub const WARP_OCTAVES: [u32; 2] = [40, 41];

/// The warp's two turns: the lattices of the `x` and the `z` displacement,
/// turned 28.1° and 61.9° (8-15-17) so neither runs along an axis.
const WARP_TURNS: [Turn; 2] = [
    Turn {
        cos: 15.0 / 17.0,
        sin: 8.0 / 17.0,
        offset: [0.381_966, 0.145_898],
    },
    Turn {
        cos: 8.0 / 17.0,
        sin: 15.0 / 17.0,
        offset: [0.763_932, 0.527_864],
    },
];

/// `2^-21`, for the sites' jitter from 21 bits of a hash.
const TWO_TO_MINUS_21: f64 = 1.0 / 2_097_152.0;

/// **The three landforms' weights at `(x, z)`**, `[plains, rolling, hills]`:
/// each in `[0, 1]`, summing to one (to rounding).
#[must_use]
pub fn weights(seed: u64, x: f64, z: f64) -> [f64; 3] {
    let wx = noise::turned_noise(seed, WARP_OCTAVES[0], WARP_WAVELENGTH, &WARP_TURNS[0], x, z);
    let wz = noise::turned_noise(seed, WARP_OCTAVES[1], WARP_WAVELENGTH, &WARP_TURNS[1], x, z);
    let px = x + WARP * wx;
    let pz = z + WARP * wz;
    let gx = px / CELL;
    let gz = pz / CELL;
    let fx = gx.floor();
    let fz = gz.floor();
    // The four cells along each axis that can hold a site within reach:
    // two before and one after on the cell's near half, one before and two
    // after on its far half.
    let first_x = fx as i64 - if gx - fx < 0.5 { 2 } else { 1 };
    let first_z = fz as i64 - if gz - fz < 0.5 { 2 } else { 1 };
    let reach = REACH * CELL;
    let reach_squared = reach * reach;
    let mut sums = [0.0_f64; 3];
    for dz in 0..4 {
        let iz = first_z + dz;
        for dx in 0..4 {
            let ix = first_x + dx;
            let (sx, sz) = site(seed, ix, iz);
            let ex = px - sx;
            let ez = pz - sz;
            let r2 = (ex * ex + ez * ez) / reach_squared;
            if r2 < 1.0 {
                let t = 1.0 - r2;
                sums[landform_index(seed, ix, iz)] += t * t * t;
            }
        }
    }
    let mut w = normalised(sums);
    for _ in 0..SHARPEN {
        w = normalised([w[0] * w[0], w[1] * w[1], w[2] * w[2]]);
    }
    w
}

/// Three non-negative values over their sum, in order.
fn normalised(values: [f64; 3]) -> [f64; 3] {
    let total = values[0] + values[1] + values[2];
    [values[0] / total, values[1] / total, values[2] / total]
}

/// **Cell `(ix, iz)`'s site**, in world units: the cell's corner plus 15% to
/// 85% of a cell along each axis, from the top 21 bits and the next 21 bits
/// of the cell's hash under [`JITTER_OCTAVE`].
#[must_use]
pub fn site(seed: u64, ix: i64, iz: i64) -> (f64, f64) {
    let h = hash::lattice(seed, JITTER_OCTAVE, ix, iz);
    let jx = ((h >> 43) as f64) * TWO_TO_MINUS_21;
    let jz = (((h >> 22) & 0x1F_FFFF) as f64) * TWO_TO_MINUS_21;
    (
        (ix as f64 + (0.15 + 0.7 * jx)) * CELL,
        (iz as f64 + (0.15 + 0.7 * jz)) * CELL,
    )
}

/// **Cell `(ix, iz)`'s landform.** Its block of three by three cells
/// (`ix.div_euclid(3)`, `iz.div_euclid(3)`) deals its nine positions three
/// plains, three rolling and three hills: positions `0..9` (`x` first) are
/// shuffled by Fisher-Yates from the block's hash under [`BLOCK_OCTAVE`],
/// drawing `h % (i + 1)` and then dividing `h` by `i + 1`, for `i` from 8
/// down to 1. The landform of the position the shuffle puts `k`th is
/// `k / 3`.
#[must_use]
pub fn landform(seed: u64, ix: i64, iz: i64) -> Landform {
    Landform::ALL[landform_index(seed, ix, iz)]
}

fn landform_index(seed: u64, ix: i64, iz: i64) -> usize {
    let bx = ix.div_euclid(3);
    let bz = iz.div_euclid(3);
    let position = ((ix - bx * 3) + (iz - bz * 3) * 3) as usize;
    let mut h = hash::lattice(seed, BLOCK_OCTAVE, bx, bz);
    let mut order: [usize; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    for i in (1..9_u64).rev() {
        let j = (h % (i + 1)) as usize;
        h /= i + 1;
        order.swap(i as usize, j);
    }
    let mut k = 0;
    while order[k] != position {
        k += 1;
    }
    k / 3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> u64 {
        hash::seed("sig2scn1", crate::RULE_VERSION)
    }

    #[test]
    fn every_block_deals_three_of_each() {
        for scene in ["sig2scn1", "bet1scn1", "lut4scn1", "mcc1scn1"] {
            let seed = hash::seed(scene, 1);
            for bx in -6..6_i64 {
                for bz in -6..6_i64 {
                    let mut counts = [0; 3];
                    for i in 0..3 {
                        for j in 0..3 {
                            counts[landform_index(seed, bx * 3 + i, bz * 3 + j)] += 1;
                        }
                    }
                    assert_eq!(counts, [3, 3, 3], "{scene} block {bx},{bz}");
                }
            }
        }
    }

    #[test]
    fn the_weights_sum_to_one_and_every_landform_appears() {
        let seed = seed();
        let mut seen = [0_usize; 3];
        for i in -60..60 {
            for j in -60..60 {
                let (x, z) = (f64::from(i) * 5_310.0, f64::from(j) * 4_870.0);
                let w = weights(seed, x, z);
                let total = w[0] + w[1] + w[2];
                assert!((total - 1.0).abs() < 1e-12, "{w:?} at {x},{z}");
                assert!(w.iter().all(|v| (0.0..=1.0).contains(v)), "{w:?}");
                seen[Landform::ALL
                    .iter()
                    .position(|l| *l == Landform::dominant(w))
                    .unwrap()] += 1;
            }
        }
        for (count, landform) in seen.iter().zip(Landform::ALL) {
            assert!(*count > 1_000, "{} took only {count}", landform.name());
        }
    }

    /// Every site a point's weights need lies in the four by four cells it
    /// visits: checked against a search of nine by nine cells.
    #[test]
    fn the_four_by_four_cells_hold_every_site_within_reach() {
        let seed = seed();
        let reach = REACH * CELL;
        for i in 0..2_000 {
            let px = -300_000.0 + f64::from(i) * 311.7;
            let pz = 200_000.0 - f64::from(i) * 173.3;
            let gx = px / CELL;
            let gz = pz / CELL;
            let (fx, fz) = (gx.floor(), gz.floor());
            let first_x = fx as i64 - if gx - fx < 0.5 { 2 } else { 1 };
            let first_z = fz as i64 - if gz - fz < 0.5 { 2 } else { 1 };
            let mut own = false;
            for ix in fx as i64 - 4..=fx as i64 + 4 {
                for iz in fz as i64 - 4..=fz as i64 + 4 {
                    let (sx, sz) = site(seed, ix, iz);
                    let d = ((px - sx) * (px - sx) + (pz - sz) * (pz - sz)).sqrt();
                    let inside = (first_x..first_x + 4).contains(&ix)
                        && (first_z..first_z + 4).contains(&iz);
                    if d < reach {
                        assert!(inside, "site {ix},{iz} at {d:.0} from {px},{pz}");
                        own = true;
                    }
                }
            }
            assert!(own, "no site within reach of {px},{pz}");
        }
    }

    /// The weights are smooth: no step between points 25 cm apart anywhere
    /// over a 20 km line, and the steepest change per metre is bounded.
    #[test]
    fn the_weights_change_smoothly() {
        let seed = seed();
        let step = 25.0;
        let mut previous = weights(seed, -1_000_000.0, 12_345.0);
        let mut steepest: f64 = 0.0;
        for i in 1..80_000 {
            let x = -1_000_000.0 + f64::from(i) * step;
            let w = weights(seed, x, 12_345.0 + f64::from(i) * 3.0);
            for k in 0..3 {
                steepest = steepest.max((w[k] - previous[k]).abs() / step);
            }
            previous = w;
        }
        // A border of a few hundred metres: no weight moves faster than one
        // over 100 m.
        assert!(steepest < 1.0 / 10_000.0, "{steepest} per unit");
        assert!(steepest > 1.0 / 200_000.0, "{steepest}: no border crossed");
    }
}
