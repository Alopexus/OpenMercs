//! Pictures of a relief, for looking at before anything walks on it.
//!
//! Three images over one square of ground, north (`+z`) up:
//!
//! - **height**: grey, mid-grey at zero, white at `+amplitude`, black at
//!   `-amplitude`;
//! - **mask**: white where the relief is free, black where a mask holds the
//!   ground flat;
//! - **shade**: the relief lit from the north-west with its height
//!   exaggerated [`SHADE_EXAGGERATION`] times, tinted blue where the mask is
//!   below one, so a few metres of rolling ground can be seen at map scale.
//!
//! Pixels only; encoding them is the caller's business, so this crate needs
//! no image dependency.

use crate::relief::Relief;

/// How much the shaded image exaggerates height. Gentle relief over a few
/// kilometres is invisible at true scale.
pub const SHADE_EXAGGERATION: f64 = 8.0;

/// A square of ground to picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// The world `[x, z]` at the image's centre.
    pub centre: [f64; 2],
    /// Half the square's side, in world units.
    pub half: f64,
    /// Pixels along each side.
    pub size: u32,
}

impl Region {
    /// World units per pixel.
    #[must_use]
    pub fn pixel(&self) -> f64 {
        2.0 * self.half / f64::from(self.size)
    }

    /// **This square moved by less than a pixel so its pixels' centres stand
    /// on the relief's own lattice** (R9): where a pixel is a whole number of
    /// the simulation's 4 m steps ([`crate::relief::TILE_STEP`]), every
    /// centre is then a vertex the simulation's triangles join, and a slope
    /// measured between pixels is one a Mech walks on. `relief-preview` read
    /// `buz1scn1`'s steepest as 35.04° between points 2 m off the lattice,
    /// where the simulation's own triangles meet 34.93°. Unchanged where a
    /// pixel is not a whole number of steps.
    #[must_use]
    pub fn on_lattice(self) -> Region {
        let step = crate::relief::TILE_STEP as f64;
        let pixel = self.pixel();
        let steps = pixel / step;
        if steps < 1.0 || steps.fract() != 0.0 {
            return self;
        }
        // The first pixel's centre, `centre - half + pixel / 2`, onto the
        // nearest multiple of the pixel.
        let snap = |centre: f64, sign: f64| {
            let first = centre - sign * (self.half - 0.5 * pixel);
            centre + ((first / pixel).round() * pixel - first)
        };
        Region {
            centre: [snap(self.centre[0], 1.0), snap(self.centre[1], -1.0)],
            ..self
        }
    }

    /// The world point at the centre of pixel `(column, row)`; row 0 is the
    /// top, which is `+z`.
    #[must_use]
    pub fn world(&self, column: u32, row: u32) -> [f64; 2] {
        let pixel = self.pixel();
        [
            self.centre[0] - self.half + (f64::from(column) + 0.5) * pixel,
            self.centre[1] + self.half - (f64::from(row) + 0.5) * pixel,
        ]
    }
}

/// The three images and what was measured making them.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub size: u32,
    pub height: Vec<[u8; 4]>,
    pub mask: Vec<[u8; 4]>,
    pub shade: Vec<[u8; 4]>,
    /// Lowest and highest height sampled.
    pub height_range: [f64; 2],
    /// The steepest slope between neighbouring pixels, as a tangent: both
    /// halves of each cell of four pixels, split as the simulation splits
    /// its cells.
    pub steepest: f64,
    /// Share of pixels held flat (mask zero), in the falloff (between), and
    /// free (mask one).
    pub mask_shares: [f64; 3],
    /// Each pixel's height and its slope to its east and north neighbours
    /// (a tangent), row by row from the top: what an instrument censuses
    /// (N09's realised heights and steepness).
    pub heights: Vec<f64>,
    pub slopes: Vec<f64>,
    /// Each pixel's mask, as `heights` (T5): what the rise's census reads,
    /// the pixels strictly between held flat and free.
    pub masks: Vec<f64>,
    /// **Recipe 3's regions** (N16): each pixel's dominant landform
    /// (`0` plains, `1` rolling, `2` hills; [`NO_LANDFORM`] under recipes 1
    /// and 2), and the shaded picture coloured by the three weights
    /// ([`LANDFORM_COLOURS`]; the plain shade under recipes 1 and 2).
    pub landform: Vec<u8>,
    pub regions: Vec<[u8; 4]>,
}

/// [`Preview::landform`] for a relief with no regions.
pub const NO_LANDFORM: u8 = 3;

/// The region picture's colours: plains sand, rolling green, hills brown.
pub const LANDFORM_COLOURS: [[f64; 3]; 3] =
    [[0.92, 0.82, 0.55], [0.55, 0.78, 0.45], [0.62, 0.48, 0.38]];

/// Picture `relief` over `region`.
#[must_use]
pub fn render(relief: &Relief, region: &Region) -> Preview {
    let size = region.size.max(2);
    let n = size as usize;
    let mut heights = vec![0.0_f64; n * n];
    let mut masks = vec![0.0_f64; n * n];
    let mut weights: Vec<Option<[f64; 3]>> = vec![None; n * n];
    for row in 0..size {
        for column in 0..size {
            let [x, z] = region.world(column, row);
            let at = row as usize * n + column as usize;
            heights[at] = relief.height(x, z);
            masks[at] = relief.mask(x, z);
            weights[at] = relief.landforms(x, z);
        }
    }

    let amplitude = relief.peak_amplitude().max(1.0);
    let mut landform = Vec::with_capacity(n * n);
    let mut regions = Vec::with_capacity(n * n);
    let pixel = region.pixel();
    let mut height = Vec::with_capacity(n * n);
    let mut mask = Vec::with_capacity(n * n);
    let mut shade = Vec::with_capacity(n * n);
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    let mut steepest: f64 = 0.0;
    let mut counts = [0_usize; 3];
    let mut slopes = Vec::with_capacity(n * n);
    // The light, from the north-west and 45° up, as a unit vector in
    // (x, y, z) with y up.
    let light = [-0.5, std::f64::consts::FRAC_1_SQRT_2, 0.5];
    for row in 0..n {
        for column in 0..n {
            let at = row * n + column;
            let h = heights[at];
            low = low.min(h);
            high = high.max(h);
            let grey = (((h / amplitude) * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            height.push([grey, grey, grey, 255]);

            let m = masks[at];
            counts[if m == 0.0 {
                0
            } else if m < 1.0 {
                1
            } else {
                2
            }] += 1;
            let level = (m.clamp(0.0, 1.0) * 255.0).round() as u8;
            mask.push([level, level, level, 255]);

            // Slopes to the east and the north neighbours (row - 1 is north).
            let east = if column + 1 < n {
                (heights[at + 1] - h) / pixel
            } else {
                (h - heights[at - 1]) / pixel
            };
            let north = if row > 0 {
                (heights[at - n] - h) / pixel
            } else {
                (h - heights[at + n]) / pixel
            };
            let slope = (east * east + north * north).sqrt();
            // The steepest takes both halves of the cell to the north-east,
            // split from its `+x` corner to its `+z` corner as the
            // simulation splits it (R9): the pixel's own half above, and
            // the half across the diagonal.
            let across = if column + 1 < n && row > 0 {
                let (b, c, d) = (heights[at + 1], heights[at - n], heights[at - n + 1]);
                ((d - c) / pixel).hypot((d - b) / pixel)
            } else {
                0.0
            };
            steepest = steepest.max(slope).max(across);
            slopes.push(slope);
            let (sx, sz) = (east * SHADE_EXAGGERATION, north * SHADE_EXAGGERATION);
            // The surface normal of y = h(x, z): (-sx, 1, -sz), normalised.
            let length = (sx * sx + 1.0 + sz * sz).sqrt();
            let lit = ((-sx * light[0] + light[1] - sz * light[2]) / length).clamp(0.0, 1.0);
            let base = 0.25 + 0.75 * lit;
            // Tint towards blue where the mask holds the ground down.
            let free = m.clamp(0.0, 1.0);
            let tint = [0.55 + 0.45 * free, 0.7 + 0.3 * free, 1.0];
            shade.push([
                (base * tint[0] * 255.0).round() as u8,
                (base * tint[1] * 255.0).round() as u8,
                (base * tint[2] * 255.0).round() as u8,
                255,
            ]);
            match weights[at] {
                None => {
                    landform.push(NO_LANDFORM);
                    regions.push(shade[at]);
                }
                Some(w) => {
                    landform.push(
                        crate::region::Landform::ALL
                            .iter()
                            .position(|l| *l == crate::region::Landform::dominant(w))
                            .unwrap_or(1) as u8,
                    );
                    let mut colour = [0.0; 3];
                    for (k, weight) in w.iter().enumerate() {
                        for (channel, value) in colour.iter_mut().enumerate() {
                            *value += weight * LANDFORM_COLOURS[k][channel];
                        }
                    }
                    // Darker where a mask holds the ground, as the shade's tint.
                    let held = 0.6 + 0.4 * free;
                    regions.push([
                        (base * held * colour[0] * 255.0).round() as u8,
                        (base * held * colour[1] * 255.0).round() as u8,
                        (base * held * colour[2] * 255.0).round() as u8,
                        255,
                    ]);
                }
            }
        }
    }
    let total = (n * n) as f64;
    Preview {
        size,
        height,
        mask,
        shade,
        height_range: [low, high],
        steepest,
        mask_shares: [
            counts[0] as f64 / total,
            counts[1] as f64 / total,
            counts[2] as f64 / total,
        ],
        heights,
        slopes,
        masks,
        landform,
        regions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mask::MaskInputs;
    use crate::relief::ReliefParams;

    #[test]
    fn a_preview_counts_its_mask_and_stays_under_the_cap() {
        let inputs = MaskInputs {
            markers: vec![[0.0, 0.0]],
            ..MaskInputs::default()
        };
        let relief = Relief::new("sig2scn1", &ReliefParams::default(), &inputs);
        // 1 km either way: recipe 4's rise reaches 430 m from the marker.
        let region = Region {
            centre: [0.0, 0.0],
            half: 100_000.0,
            size: 64,
        };
        let preview = render(&relief, &region);
        assert_eq!(preview.height.len(), 64 * 64);
        assert!(preview.mask_shares[0] > 0.0, "the marker's flat");
        assert!(preview.mask_shares[2] > 0.5, "open ground");
        assert!((preview.mask_shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(preview.steepest <= crate::relief::SLOPE_CAP_TAN);
        // The marker sits at the centre, which is held flat.
        let centre = 32 * 64 + 32;
        assert_eq!(preview.mask[centre][0], 0);
    }

    /// A square of 4 m pixels round an arbitrary centre moves under half a
    /// pixel and puts every pixel's centre on the relief's lattice; one whose
    /// pixel is not whole steps stays as it was.
    #[test]
    fn a_region_snaps_onto_the_lattice() {
        let region = Region {
            centre: [41_450.0, 4_900.0],
            half: 300_000.0,
            size: 1_500,
        }
        .on_lattice();
        for (column, row) in [(0, 0), (1, 0), (749, 750), (1_499, 1_499)] {
            let [x, z] = region.world(column, row);
            assert_eq!(x % 400.0, 0.0, "{x}");
            assert_eq!(z % 400.0, 0.0, "{z}");
        }
        assert!((region.centre[0] - 41_450.0).abs() <= 200.0);
        assert!((region.centre[1] - 4_900.0).abs() <= 200.0);
        let odd = Region {
            centre: [41_450.0, 4_900.0],
            half: 300_000.0,
            size: 1_000,
        };
        assert_eq!(odd.on_lattice(), odd);
    }

    #[test]
    fn row_zero_is_north() {
        let region = Region {
            centre: [100.0, 200.0],
            half: 10.0,
            size: 10,
        };
        let top = region.world(0, 0);
        let bottom = region.world(0, 9);
        assert!(top[1] > bottom[1]);
        assert_eq!(top, [91.0, 209.0]);
    }
}
