//! **The grassland's low cover, generated** (ADR 0209; first the carpet's,
//! ADR 0206): its kinds ([`KINDS`], the meadow's recipes fanned), its mask
//! ([`rules`], [`Carpet::mask`]) and the foliage's cells of plants
//! ([`Carpet::foliage_cell`]), each from a hash of its cell and its place
//! in it, so a cell is the same whenever it is made.
//!
//! The carpet itself (ADR 0206: the same kinds drawn by rank round the eye,
//! thinned plant by plant with distance) was removed on 2026-11-16, when
//! the owner had flown the foliage in its place: its cells of ranked
//! candidates and its thinning law are gone. The generator keeps its name.

use super::{
    Mask, MaskInputs, MaskRules, Meadow, Scatter, UNITS_PER_METRE, fnv1a64, lattice, meadow_tone,
    mix64, widened,
};

/// The tallest any carpet plant is drawn, metres: under the top of a
/// Catapult's foot (1.68 m, its front toe's crest over its sole).
pub const TALLEST: f64 = 1.6;

/// The most a plant reaches from its foot at its largest, metres: the
/// carpet's mask is widened by it.
pub const REACH: f64 = 1.5;

/// **One kind of the carpet**: a meadow recipe, the range of its drawn
/// height in metres, how much wider than tall it is drawn over its
/// library shape (1 a uniform scale; more, a bush squashed low and spread
/// out), and its prominence (its rank's top: the smaller, the farther the
/// kind stands).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarpetKind {
    pub recipe: &'static str,
    pub height: [f64; 2],
    pub spread: f64,
    pub prominence: f64,
}

const fn kind(recipe: &'static str, height: [f64; 2], spread: f64, prominence: f64) -> CarpetKind {
    CarpetKind {
        recipe,
        height,
        spread,
        prominence,
    }
}

/// **The carpet's kinds**, in [`GRASSLAND_KINDS`]' order (a meadow kind's
/// index is its carpet kind's): low and spread out (the owner: "larger
/// ferns, plants and bushes can be low and spread out (generally not
/// taller than the top of a catapult's foot)"), nothing over [`TALLEST`].
/// The fanned kinds' heights (generator version 8, ADR 0206 section 6)
/// are version 7's times their meshes' new height over their old, so each
/// is drawn at the scale it was, lower and wider.
pub const KINDS: [CarpetKind; 18] = [
    kind("grass_rust", [0.37, 0.7], 1.0, 0.9),
    kind("grass_dry", [0.38, 0.76], 1.0, 0.9),
    kind("thistle", [0.7, 1.22], 1.0, 0.8),
    kind("grass_seed", [0.58, 0.97], 1.0, 0.8),
    kind("flowers", [0.46, 0.79], 1.0, 0.9),
    kind("grass_short", [0.31, 0.54], 1.0, 1.0),
    kind("grass_lush", [0.24, 0.43], 1.0, 1.0),
    kind("rosette", [0.2, 0.4], 1.0, 1.0),
    kind("weed", [0.4, 0.7], 1.0, 1.0),
    kind("flowers_spike", [0.55, 1.0], 1.0, 0.8),
    kind("grass_tall", [0.63, 1.05], 1.0, 0.7),
    kind("dock", [0.5, 0.94], 1.0, 0.8),
    kind("fern", [0.58, 1.02], 1.0, 0.7),
    kind("fern_large", [0.73, 1.06], 1.0, 0.5),
    kind("shrub_leafy", [0.9, 1.5], 1.4, 0.35),
    kind("bush_round", [1.1, 1.6], 1.4, 0.35),
    kind("bush_spread", [1.0, 1.5], 1.0, 0.35),
    kind("bush_upright", [1.2, 1.6], 2.2, 0.35),
];

/// **A map's carpet**: the meadow's fields from its scatter's seed, its
/// variants, and the mask that keeps it off roads, sheets and structures.
#[derive(Debug, Clone)]
pub struct Carpet {
    seed: u64,
    meadow: &'static Meadow,
    variants: u32,
    mask: Mask,
}

/// The octave of the carpet's cells' lattice, and of its size field.
const CARPET_OCTAVE: u32 = 140;

/// The carpet's mask: the scatter's version 1 clearances but none round the
/// spawns and markers (a Mech starts in the carpet), narrower verges, and a
/// rise over 4 m rather than 100 m, widened by [`REACH`].
#[must_use]
pub fn rules() -> MaskRules {
    widened(
        &MaskRules {
            structure_clearance: 500.0,
            road_clearance: 300.0,
            route_clearance: 800.0,
            marker_clearance: 0.0,
            spawn_clearance: 0.0,
            sheet_clearance: 0.0,
            falloff: 400.0,
        },
        REACH * UNITS_PER_METRE,
    )
}

impl Scatter {
    /// **This map's carpet**, if its biome has a meadow (the grassland's),
    /// masked by `inputs`.
    #[must_use]
    pub fn carpet(&self, inputs: &MaskInputs) -> Option<Carpet> {
        let meadow = self.meadow.as_ref()?.meadow;
        Some(Carpet {
            seed: self.seed,
            meadow,
            variants: self.variants.max(1),
            mask: Mask::new(inputs, &rules()),
        })
    }
}

/// Uniform in `[0, 1)` from a hash's top 53 bits.
fn unit(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

impl Carpet {
    /// The library variants a kind is drawn from.
    #[must_use]
    pub fn variants(&self) -> u32 {
        self.variants
    }

    /// **The mask at `(x, z)`**: 0 where nothing stands, 1 clear of every
    /// road, sheet and structure; a candidate stands where its `gate` is
    /// under it.
    #[must_use]
    pub fn mask(&self, x: f64, z: f64) -> f64 {
        self.mask.value(x, z)
    }
}

/// **One class of the foliage's plants** (ADR 0209 sections 2 and 3): the
/// side of its cells (world units), the candidates along a cell's side (a
/// jittered grid), the carpet kinds it draws from ([`KINDS`]' indices), how
/// much taller than the carpet's it stands them, the tallest it stands any
/// (metres: what the class's reach is taken from), its share of the reach
/// a plant's height gives it (the small kinds leave sooner: far off they
/// are specks on ground of their own colour, and they are most of the
/// plants) and how much wider than tall, at most, over their library
/// shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoliageClass {
    pub cell: f64,
    pub grid: u32,
    pub kinds: &'static [u8],
    pub taller: f64,
    pub tallest: f64,
    pub far: f64,
    pub wider: [f64; 2],
}

/// **The foliage's classes**: many small tufts and rosettes, fewer
/// knee-high kinds, few large ferns (low, and about twice as wide as
/// tall) and fewer bushes; a candidate to 1.1, 4.6, 24 and 34 m² of
/// covered ground. The ferns and the bushes are classes apart because a
/// class's kinds are drawn with its largest kind's corners
/// (`dressing::foliage`'s `Library`), and a bush has four times a fern's;
/// and no class's cell is wider than 64 m, because a cell near the eye
/// draws all its plants at the fine level. Looks, not derivations.
pub const FOLIAGE_CLASSES: [FoliageClass; 4] = [
    FoliageClass {
        cell: 3_200.0,
        grid: 31,
        kinds: &[0, 1, 4, 5, 6, 7, 8],
        taller: 1.5,
        tallest: 0.9,
        far: 0.65,
        wider: [1.0, 1.3],
    },
    FoliageClass {
        cell: 3_200.0,
        grid: 15,
        kinds: &[2, 3, 9, 10, 11, 12],
        taller: 1.4,
        tallest: 1.3,
        far: 0.85,
        wider: [1.0, 1.3],
    },
    FoliageClass {
        cell: 6_400.0,
        grid: 13,
        kinds: &[13],
        taller: 1.3,
        tallest: 1.4,
        far: 1.0,
        wider: [1.5, 2.2],
    },
    FoliageClass {
        cell: 6_400.0,
        grid: 11,
        kinds: &[14, 15, 16, 17],
        taller: 1.15,
        tallest: TALLEST,
        far: 1.0,
        wider: [1.3, 1.9],
    },
];

/// The salt of the foliage's candidates.
const FOLIAGE_SALT: &[u8] = b"foliage";

/// **One plant of a foliage cell**: its foot's `x` and `z` (world units),
/// its kind (an index into [`KINDS`]) and the library variant, its drawn
/// height (metres), its width over its height over its library shape, its
/// turn about `y` and its sway's phase (radians), its colour over its
/// prop's, a draw in `[0, 1)` for the mask's gate at its place, and how dry
/// it is, 0 green to 1 tan (the ground's moisture where it stands, a little
/// its own).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoliagePlant {
    pub at: [f64; 2],
    pub kind: u8,
    pub variant: u8,
    pub height: f32,
    pub wider: f32,
    pub yaw: f32,
    pub phase: f32,
    pub tone: [f32; 3],
    pub gate: f32,
    pub dry: f32,
}

impl Carpet {
    /// **A foliage cell's plants** (ADR 0209): class `class`'s cell `(i,
    /// j)`, the same every time it is made. A candidate stands by the
    /// foliage's cover field ([`crate::foliage::stand`]) times `density`
    /// (the Options' share); its kind is its patch's (a slow field picks
    /// one of the class's kinds, a third of the candidates any of them), so
    /// a species grows in drifts. Tallest first, so a view draws a cell's
    /// first so many. Not masked, and not stood on the ground: the client
    /// does both.
    #[must_use]
    pub fn foliage_cell(&self, class: usize, i: i64, j: i64, density: f64) -> Vec<FoliagePlant> {
        let Some(c) = FOLIAGE_CLASSES.get(class) else {
            return Vec::new();
        };
        let m = self.meadow;
        let step = c.cell / f64::from(c.grid);
        #[allow(clippy::cast_possible_truncation)]
        let octave = CARPET_OCTAVE + 2 + class as u32;
        let base = lattice(self.seed ^ fnv1a64(FOLIAGE_SALT), octave, i, j);
        let mut out = Vec::new();
        for k in 0..c.grid * c.grid {
            let mut h = mix64(base ^ u64::from(k).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let mut draw = || {
                h = mix64(h.wrapping_add(0x6a09_e667_f3bc_c909));
                unit(h)
            };
            let (gx, gz) = (f64::from(k % c.grid), f64::from(k / c.grid));
            let x = (i as f64) * c.cell + (gx + draw()) * step;
            let z = (j as f64) * c.cell + (gz + draw()) * step;
            if draw() >= crate::foliage::stand(x, z) * density {
                continue;
            }
            // Its patch's kind, or any of the class's.
            #[allow(clippy::cast_possible_truncation)]
            let drift = crate::foliage::patch(x, z, 16.0, 11 + class as u32);
            let pick = if draw() < 0.35 { draw() } else { drift };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let slot = ((pick * c.kinds.len() as f64) as usize).min(c.kinds.len() - 1);
            let index = usize::from(c.kinds[slot]);
            let kind = &KINDS[index];
            // More small than large, in patches of taller and shorter.
            let vigour = 0.85 + 0.3 * crate::foliage::patch(x, z, 8.0, 21);
            let [low, high] = kind.height;
            let height =
                ((low + (high - low) * draw().powf(1.4)) * vigour * c.taller).min(c.tallest);
            let wider = kind.spread * (c.wider[0] + (c.wider[1] - c.wider[0]) * draw());
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let variant = (draw() * f64::from(self.variants)) as u32 % self.variants;
            let yaw = draw() * std::f64::consts::TAU;
            let phase = draw() * std::f64::consts::TAU;
            let gate = draw();
            // As dry as the ground it stands on, give or take: tan only in
            // the dry half of the moisture, so the plants of the average
            // ground are as green as the lush ground's.
            let dry =
                crate::foliage::dryness(crate::foliage::moisture(x, z)) + (draw() - 0.5) * 0.3;
            let dry = dry.clamp(0.0, 1.0);
            #[allow(clippy::cast_possible_truncation)]
            out.push(FoliagePlant {
                at: [x, z],
                kind: index as u8,
                variant: variant as u8,
                height: height as f32,
                wider: wider as f32,
                yaw: yaw as f32,
                phase: phase as f32,
                tone: meadow_tone(m, self.seed, kind.recipe, x, z),
                gate: gate as f32,
                dry: dry as f32,
            });
        }
        out.sort_by(|a, b| b.height.total_cmp(&a.height));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biome::Biome;
    use crate::scatter::{DENSITIES, GRASSLAND_KINDS, Settings};

    fn carpet() -> Carpet {
        let scatter = Scatter::new(
            42,
            Biome::Grassland,
            &DENSITIES[0],
            &MaskInputs::default(),
            Settings::default(),
        );
        scatter.carpet(&MaskInputs::default()).expect("a meadow")
    }

    #[test]
    fn the_kinds_are_the_meadows_and_none_stands_over_a_catapults_foot() {
        assert_eq!(KINDS.len(), GRASSLAND_KINDS.len());
        for (c, m) in KINDS.iter().zip(&GRASSLAND_KINDS) {
            assert_eq!(c.recipe, m.recipe);
            assert!(c.height[0] < c.height[1] && c.height[1] <= TALLEST);
            assert!(c.prominence > 0.0 && c.prominence <= 1.0);
        }
    }

    #[test]
    fn a_foliage_cell_is_the_same_each_time_tallest_first_and_within_its_class() {
        let carpet = carpet();
        let mut stood = 0;
        for (class, c) in FOLIAGE_CLASSES.iter().enumerate() {
            for (i, j) in [(0, 0), (3, -2), (-7, 5), (11, 11)] {
                let cell = carpet.foliage_cell(class, i, j, 1.0);
                assert_eq!(cell, carpet.foliage_cell(class, i, j, 1.0));
                assert!(cell.windows(2).all(|w| w[0].height >= w[1].height));
                for plant in &cell {
                    assert!(f64::from(plant.height) <= c.tallest + 1e-6);
                    assert!(c.kinds.contains(&plant.kind));
                    let (x, z) = (plant.at[0], plant.at[1]);
                    assert!(x >= i as f64 * c.cell && x < (i + 1) as f64 * c.cell);
                    assert!(z >= j as f64 * c.cell && z < (j + 1) as f64 * c.cell);
                    // No plant on the bare earth.
                    assert!(crate::foliage::stand(x, z) > 0.0);
                }
                stood += cell.len();
                // The Options' density thins it.
                assert!(carpet.foliage_cell(class, i, j, 0.25).len() <= cell.len());
            }
        }
        assert!(stood > 500, "{stood}");
        assert!(
            carpet
                .foliage_cell(FOLIAGE_CLASSES.len(), 0, 0, 1.0)
                .is_empty()
        );
    }
}
