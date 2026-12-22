//! **The ground relief put under a mission** (ADR 0048, task G3).
//!
//! `mercs_terrain` holds the function and `mercs_sim::relief` the polygons;
//! this is the one place that sees both, beside [`crate::relief_masks`] and
//! for the same reason. A mission flown under the rule
//! (`mercs_sim::mission_runtime::StandIns::ground_relief`) gets:
//!
//! - **its class** from G1's table: the scene's floor row, or a random
//!   contract's planet's (`random:<env>plt1`, G1b), found in the mission's
//!   closure ([`mercs_terrain::world_floor`]). A scene with neither draws no
//!   floor, and gets no relief;
//! - **its strength** from the mission's `Rules` (the owner's answer 7 to
//!   wave 1, so every player of a mission stands on the same ground), times
//!   the scene's own factor, which no scene has yet
//!   ([`mercs_terrain::scene_strength`]);
//! - **its masks** from its own world and spawns
//!   ([`crate::relief_masks::mask_inputs`]), so the relief is held flat
//!   under and round everything the mission placed;
//! - and the seed from the scene's name and the relief's `RULE_VERSION`
//!   alone;
//! - **its recipe** (N09, [`mercs_terrain::Recipe`]): how a strength past
//!   the slope cap is shaped, the current one unless a replay names the one
//!   its recording was built by ([`install_sharing_under`]).
//!
//! Every input is the mission's own data or the flight's `Rules`, never the
//! client's state, so a replay rebuilds the same ground.

use mercs_maths::Maths;
use std::sync::Arc;

use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::relief::ReliefSource;
/// Recipe 6's cliffs' levers (R9), for the client, as [`Recipe`] is.
pub use mercs_terrain::Cliffs;
/// Recipe 5's levers (R8), for the client, as [`Recipe`] is.
pub use mercs_terrain::Features;
/// The relief's recipe (N09), for the client, which reaches the terrain
/// crate only through this module.
pub use mercs_terrain::Recipe;
/// Recipe 7's river (item 11), for the client's river review and its water.
pub use mercs_terrain::RiverField;
use mercs_terrain::{ClassTable, GroundClass, Relief, ReliefParams};

use crate::world::MissionWorld;

/// `mercs_terrain`'s relief, as the simulation asks for it.
#[derive(Debug)]
pub struct TerrainRelief {
    pub relief: Relief,
}

impl ReliefSource for TerrainRelief {
    fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
        self.relief.tile(tx, tz)
    }

    /// The highest the ground can reach: under recipe 3 the hills' field on
    /// top of the broad forms (N16).
    fn bound(&self) -> f64 {
        self.relief.peak_amplitude()
    }

    /// Recipe 7's river and lakes (item 11).
    fn water(&self, x: f64, z: f64) -> Option<f64> {
        self.relief.rivers()?.water(x, z)
    }

    /// Recipe 7's river and lakes (item 11).
    fn water_near(&self, x: f64, z: f64, reach: f64) -> Option<[f64; 2]> {
        self.relief.rivers()?.water_near(x, z, reach)
    }
}

/// What was put under a mission, for the flight's log.
#[derive(Debug, Clone, PartialEq)]
pub struct ReliefReport {
    pub scene: String,
    /// The table's row the class came from: the scene's own, or a random
    /// contract's planet's (`random:<env>plt1`).
    pub floor: String,
    pub class: GroundClass,
    /// The `Rules` strength and the scene's own factor.
    pub strength: f64,
    pub scene_factor: f64,
    /// The amplitude asked for and the one in force, after the cap, in world
    /// units.
    pub requested: f64,
    pub amplitude: f64,
    /// **The cap's amplitude** (1,930 units): past it recipe 1 holds the
    /// amplitude and recipe 2 broadens the forms.
    pub cap: f64,
    /// How many times broader than recipe 1's the forms are, `1.0` within
    /// the cap, and the masks' rise from flat to full, in world units.
    pub breadth: f64,
    pub falloff: f64,
    /// The recipe the ground was built by.
    pub recipe: Recipe,
    /// The proven bound on the slope, in degrees (under recipe 3, with the
    /// regions held still: [`Relief::slope_bound`]).
    pub slope_bound_degrees: f64,
    /// Recipe 3's hills (N16), and the slope it is measured to hold.
    pub hills: Option<mercs_terrain::Hills>,
    pub measured_cap_degrees: Option<f64>,
    /// Recipe 5's play-area features (R8): their levers, height and breadth
    /// and the clearings' envelope reach, in world units.
    pub features: Option<FeaturesReport>,
    /// Recipe 6's cliffs (R9): their levers, height and riser width, in
    /// world units, and the steepest a full riser stands, in degrees.
    pub cliffs: Option<CliffsReport>,
    pub seed: u64,
    /// The mask's shapes, by kind.
    pub shapes: [(&'static str, usize); 7],
}

/// Recipe 5's features as a flight's log names them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeaturesReport {
    pub levers: Features,
    pub height: f64,
    pub breadth: f64,
    pub reach: f64,
}

/// Recipe 6's cliffs as a flight's log names them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CliffsReport {
    pub levers: Cliffs,
    pub height: f64,
    pub width: f64,
    pub riser_degrees: f64,
}

impl ReliefReport {
    /// The report of `relief`, built for `scene` on `floor`'s `class` at
    /// `strength`, over masks of `shapes`.
    fn of(
        relief: &Relief,
        scene: &str,
        floor: String,
        class: GroundClass,
        strength: f64,
        shapes: [(&'static str, usize); 7],
    ) -> ReliefReport {
        ReliefReport {
            scene: scene.to_ascii_lowercase(),
            floor,
            class,
            strength,
            scene_factor: mercs_terrain::scene_strength(scene),
            requested: relief.requested_amplitude(),
            amplitude: relief.amplitude(),
            cap: relief.cap_amplitude(),
            breadth: relief.breadth(),
            falloff: relief.falloff(),
            recipe: relief.recipe(),
            slope_bound_degrees: relief.slope_bound().arctangent().to_degrees(),
            hills: relief.hills(),
            measured_cap_degrees: relief.measured_cap_degrees(),
            features: relief.features().map(|features| FeaturesReport {
                levers: features.levers(),
                height: features.height(),
                breadth: features.breadth(),
                reach: features.reach(),
            }),
            cliffs: relief.cliffs().map(|cliffs| CliffsReport {
                levers: cliffs.levers(),
                height: cliffs.height(),
                width: cliffs.width(),
                riser_degrees: cliffs.riser_tan().arctangent().to_degrees(),
            }),
            seed: relief.seed(),
            shapes,
        }
    }
}

impl std::fmt::Display for ReliefReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "relief: {} is {}{}, strength {} x {} (scene), amplitude {:.0} of {:.0} asked{}, \
             cap {:.0}{}{}{}{}, seed {:#018x}, version {}, recipe {}; masks",
            self.scene,
            self.class.name(),
            if self.floor == self.scene {
                String::new()
            } else {
                format!(" ({}'s floor)", self.floor)
            },
            self.strength,
            self.scene_factor,
            self.amplitude,
            self.requested,
            match (self.amplitude < self.requested, self.recipe) {
                (false, _) => "",
                (true, Recipe::V1) => " (held to the 30° cap)",
                // Recipe 2's broad forms, and every later recipe's.
                (true, _) => " (held to the broadest forms)",
            },
            self.cap,
            if self.recipe >= Recipe::V4 {
                // T5: the rise keeps its width whatever the breadth.
                format!(
                    "{} (masks' rise {:.0} m at every strength)",
                    if self.breadth > 1.0 {
                        format!(
                            " (forms {:.2}x broader: longest wave {:.1} km)",
                            self.breadth,
                            mercs_terrain::noise::OCTAVES[0].wavelength * self.breadth / 100_000.0
                        )
                    } else {
                        String::new()
                    },
                    self.falloff / 100.0
                )
            } else if self.breadth > 1.0 {
                format!(
                    " (forms {:.2}x broader: masks' rise {:.0} m, longest wave {:.1} km)",
                    self.breadth,
                    self.falloff / 100.0,
                    mercs_terrain::noise::OCTAVES[0].wavelength * self.breadth / 100_000.0
                )
            } else {
                String::new()
            },
            match (self.hills, self.measured_cap_degrees) {
                (Some(hills), Some(cap)) => format!(
                    ", regions of plains ({:.0}% of the rolling), rolling and hills \
                     ({:.0} more, forms {:.2}x broader; peak {:.0}), slopes measured at most \
                     {cap:.1}° (proven {:.1}° with the regions still)",
                    mercs_terrain::relief::PLAINS_SHARE * 100.0,
                    hills.detail,
                    hills.breadth,
                    self.amplitude + hills.detail,
                    self.slope_bound_degrees,
                ),
                _ => format!(", slopes at most {:.1}°", self.slope_bound_degrees),
            },
            match self.features {
                Some(features) => format!(
                    ", ridges, troughs and hills in the play area {:.1} m tall (levers {}: \
                     size, sharpness, density; {:.2}x their base breadth), flat in the \
                     clearings and rising from them at most 25° over {:.0} m",
                    features.height / 100.0,
                    features.levers,
                    features.breadth,
                    features.reach / 100.0,
                ),
                None => String::new(),
            },
            match self.cliffs {
                Some(cliffs) => format!(
                    ", cliffs {:.1} m tall on {:.1} m risers (up to {:.0}°; levers {}: height, \
                     frequency, steepness), none within the clearings' reach",
                    cliffs.height / 100.0,
                    cliffs.width / 100.0,
                    cliffs.riser_degrees,
                    cliffs.levers,
                ),
                None => String::new(),
            },
            self.seed,
            mercs_terrain::RULE_VERSION,
            self.recipe.version(),
        )?;
        for (kind, count) in self.shapes {
            write!(f, " {kind} {count}")?;
        }
        Ok(())
    }
}

/// Why a mission under the rule got no relief.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoRelief {
    /// The rule is off in the runtime's stand-ins.
    RuleOff,
    /// G1's table has no floor row for the scene, nor for the one planet its
    /// closure includes: it draws no floor.
    NoFloor,
    /// **The recipe holds the scene flat** (T5, recipe 4: the Solaris arenas
    /// and the space stations, [`mercs_terrain::relief::held_flat`]), and
    /// why. The flight still names the recipe, so its replay holds it flat
    /// too.
    HeldFlat {
        recipe: Recipe,
        reason: &'static str,
    },
}

impl NoRelief {
    /// The recipe that decided there is none, where one did: what a
    /// recording names so a replay decides the same.
    #[must_use]
    pub fn recipe(self) -> Option<Recipe> {
        match self {
            NoRelief::HeldFlat { recipe, .. } => Some(recipe),
            NoRelief::RuleOff | NoRelief::NoFloor => None,
        }
    }
}

impl std::fmt::Display for NoRelief {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoRelief::RuleOff => write!(f, "the rule is off (RuleOff)"),
            NoRelief::NoFloor => write!(f, "the scene draws no floor (NoFloor)"),
            NoRelief::HeldFlat { recipe, reason } => write!(
                f,
                "recipe {} holds it flat by rule: {reason}",
                recipe.version()
            ),
        }
    }
}

/// **Put the relief under `runtime`**, which must have its world installed
/// ([`MissionWorld::install`]) and its actors placed. `strength` is the
/// mission's `Rules` strength. The class is the scene's own floor row's;
/// [`install_in`] also finds a random contract's planet.
///
/// # Errors
///
/// [`NoRelief`] when the rule is off in the runtime's stand-ins, or the scene
/// has no floor.
pub fn install(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    scene: &str,
    strength: f32,
) -> Result<ReliefReport, NoRelief> {
    install_in(world, runtime, scene, [], strength)
}

/// [`install`], with the class from the scene's floor row or, for a random
/// contract, from the one planet `closure` (the mission's resource names)
/// includes ([`mercs_terrain::world_floor`]). The seed and the scene's
/// strength factor still come from the scene's own name.
///
/// # Errors
///
/// [`NoRelief`] when the rule is off in the runtime's stand-ins, or neither
/// the scene nor a planet in its closure has a floor row.
pub fn install_in<'a>(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    scene: &str,
    closure: impl IntoIterator<Item = &'a str>,
    strength: f32,
) -> Result<ReliefReport, NoRelief> {
    install_sharing(world, runtime, scene, closure, strength).map(|(report, _)| report)
}

/// [`install_in`], and the relief the simulation reads, shared: what draws
/// the simulation's own ground (the client's relief view, F6, and G4)
/// takes its heights from the very function the support and the scenery
/// are built from.
///
/// # Errors
///
/// As [`install_in`].
pub fn install_sharing<'a>(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    scene: &str,
    closure: impl IntoIterator<Item = &'a str>,
    strength: f32,
) -> Result<(ReliefReport, Arc<TerrainRelief>), NoRelief> {
    install_sharing_under(world, runtime, scene, closure, strength, Recipe::CURRENT)
}

/// [`install_sharing`] under a named recipe: a replay's, so a flight
/// recorded under recipe 1 keeps its ground (N09).
///
/// # Errors
///
/// As [`install_in`].
pub fn install_sharing_under<'a>(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    scene: &str,
    closure: impl IntoIterator<Item = &'a str>,
    strength: f32,
    recipe: Recipe,
) -> Result<(ReliefReport, Arc<TerrainRelief>), NoRelief> {
    install_sharing_shaped(
        world,
        runtime,
        scene,
        closure,
        strength,
        recipe,
        Features::DEFAULT,
    )
}

/// [`install_sharing_under`] with recipe 5's levers (R8): a live flight's
/// (`MERCS_RELIEF_FEATURES`) or a replay's, as its recording names them.
/// No other recipe reads them.
///
/// # Errors
///
/// As [`install_in`].
pub fn install_sharing_shaped<'a>(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    scene: &str,
    closure: impl IntoIterator<Item = &'a str>,
    strength: f32,
    recipe: Recipe,
    features: Features,
) -> Result<(ReliefReport, Arc<TerrainRelief>), NoRelief> {
    if !runtime.stand_ins().ground_relief {
        return Err(NoRelief::RuleOff);
    }
    let (floor, class) = mercs_terrain::world_floor(scene, closure).ok_or(NoRelief::NoFloor)?;
    if let Some(reason) = mercs_terrain::relief::held_flat(recipe, scene) {
        return Err(NoRelief::HeldFlat { recipe, reason });
    }
    let census = crate::relief_masks::mask_inputs_under(world, runtime, recipe);
    if !census.driven_routes.is_empty() {
        println!(
            "relief: recipe {}: {} driving route(s) laid where the simulation drives them (tasks {:?})",
            recipe.version(),
            census.driven_routes.len(),
            census.driven_routes
        );
    }
    let inputs = census.inputs;
    let relief = build_over(&inputs, scene, class, f64::from(strength), recipe, features);
    let report = ReliefReport::of(
        &relief,
        scene,
        floor,
        class,
        f64::from(strength),
        inputs.counts(),
    );
    let shared = Arc::new(TerrainRelief { relief });
    let installed = runtime.install_relief(shared.clone());
    debug_assert!(installed, "the rule was checked above");
    Ok((report, shared))
}

/// The relief a mission flies over, as [`install`] builds it.
#[must_use]
pub fn build(
    world: &MissionWorld,
    runtime: &MissionRuntime,
    scene: &str,
    class: GroundClass,
    strength: f64,
) -> Relief {
    build_over(
        &crate::relief_masks::mask_inputs_under(world, runtime, Recipe::CURRENT).inputs,
        scene,
        class,
        strength,
        Recipe::CURRENT,
        Features::DEFAULT,
    )
}

fn build_over(
    inputs: &mercs_terrain::MaskInputs,
    scene: &str,
    class: GroundClass,
    strength: f64,
    recipe: Recipe,
    features: Features,
) -> Relief {
    let params = ReliefParams {
        class,
        classes: ClassTable::STARTING,
        scale: strength * mercs_terrain::scene_strength(scene),
        recipe,
        features,
    };
    Relief::new(&scene.to_ascii_lowercase(), &params, inputs)
}

/// **The rock images G1's table files under a floor row** (a scene's, or a
/// random contract's planet's: [`ReliefReport::floor`]), as `(pixel key in
/// hexadecimal, name)` in table order: what the drawn ground (G4) blends in
/// on the steep.
#[must_use]
pub fn rock_images(row: &str) -> Vec<(String, String)> {
    mercs_terrain::classes::row_images(row)
        .into_iter()
        .filter(|(_, _, class)| *class == GroundClass::Rock)
        .map(|(key, name, _)| (key, name))
        .collect()
}

/// **Recipe 3's landform weights at `(x, z)` for `scene`**, `[plains,
/// rolling, hills]`, whatever ground detail is in force (N12): the region
/// field ([`mercs_terrain::region::weights`]) under the scene's own seed.
/// Under recipe 3 this is [`Relief::landforms`]; with the ground detail off
/// or under recipes 1 and 2 it is the same field, so a material blend that
/// reads it stays put when the ground detail changes.
#[must_use]
pub fn landform_weights(scene: &str, x: f64, z: f64) -> [f64; 3] {
    let seed = mercs_terrain::hash::seed(&scene.to_ascii_lowercase(), mercs_terrain::RULE_VERSION);
    mercs_terrain::region::weights(seed, x, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::relief::ReliefField;

    /// **The flight's log says the cap and the breadth** (N09): strength 20
    /// on dirt asks 8,000 units; recipe 1 holds it to the cap, recipe 2
    /// gives it with forms 4.14 times broader.
    #[test]
    fn the_report_names_the_cap_and_the_breadth() {
        let inputs = mercs_terrain::MaskInputs::default();
        let line = |recipe| {
            let relief = build_over(
                &inputs,
                "sig2scn1",
                GroundClass::Dirt,
                20.0,
                recipe,
                Features::DEFAULT,
            );
            ReliefReport::of(
                &relief,
                "sig2scn1",
                "sig2scn1".to_owned(),
                GroundClass::Dirt,
                20.0,
                inputs.counts(),
            )
            .to_string()
        };
        let one = line(Recipe::V1);
        assert!(
            one.contains("amplitude 1930 of 8000 asked (held to the 30° cap), cap 1930,"),
            "{one}"
        );
        assert!(one.contains("recipe 1;"), "{one}");
        let two = line(Recipe::V2);
        assert!(two.contains("amplitude 8000 of 8000 asked, cap 1930 (forms 4.14x broader: masks' rise 414 m, longest wave 4.2 km)"), "{two}");
        assert!(two.contains("slopes at most 30.0°"), "{two}");
        assert!(two.contains("recipe 2;"), "{two}");
        // Recipe 3 (N16) names its regions, its hills and its measured cap.
        let three = line(Recipe::V3);
        assert!(three.contains("amplitude 8000 of 8000 asked, cap 1930 (forms 4.14x broader: masks' rise 414 m, longest wave 4.2 km), regions of plains (15% of the rolling), rolling and hills (8000 more, forms "), "{three}");
        assert!(three.contains("slopes measured at most 35.0°"), "{three}");
        assert!(three.contains("recipe 3;"), "{three}");
        assert!(!three.contains("slopes at most"), "{three}");
        // Recipe 4 (T5) keeps the rise at its one width.
        let four = line(Recipe::V4);
        assert!(four.contains("amplitude 8000 of 8000 asked, cap 1930 (forms 4.14x broader: longest wave 4.2 km) (masks' rise 500 m at every strength), regions of plains"), "{four}");
        assert!(four.contains("recipe 4;"), "{four}");
        // Recipe 6 (R9) names its cliffs, the features before them.
        let six = line(Recipe::V6);
        assert!(six.contains("ridges, troughs and hills in the play area 20.0 m tall (levers 1,0.5,0.6: size, sharpness, density;"), "{six}");
        assert!(six.contains(", cliffs 15.0 m tall on 8.0 m risers (up to 74°; levers 1,0.5,0.5: height, frequency, steepness), none within the clearings' reach, seed "), "{six}");
        assert!(six.contains("recipe 6;"), "{six}");
        assert!(!line(Recipe::V5).contains("cliffs"));
    }

    /// **Recipe 4 holds the arenas and the stations flat** (T5): the
    /// install refuses them with the census's reason and names the recipe,
    /// so a recording keeps it; under recipe 3 they are as they were.
    #[test]
    fn recipe_4_names_why_an_arena_has_no_relief() {
        for scene in ["sol5scn1", "SOL6SCN1", "spa1scn1"] {
            let reason = mercs_terrain::relief::held_flat(Recipe::V4, scene).expect(scene);
            let why = NoRelief::HeldFlat {
                recipe: Recipe::V4,
                reason,
            };
            assert_eq!(why.recipe(), Some(Recipe::V4));
            let text = why.to_string();
            assert!(text.contains("recipe 4 holds it flat by rule"), "{text}");
            assert_eq!(mercs_terrain::relief::held_flat(Recipe::V3, scene), None);
        }
        assert!(
            mercs_terrain::relief::held_flat(Recipe::V4, "sol5scn1")
                .unwrap()
                .contains("Solaris")
        );
        assert!(
            mercs_terrain::relief::held_flat(Recipe::V4, "spa1scn1")
                .unwrap()
                .contains("space station")
        );
        assert_eq!(NoRelief::NoFloor.recipe(), None);
        assert_eq!(NoRelief::RuleOff.recipe(), None);
    }

    /// **The simulation bands its rays by the highest the ground reaches**:
    /// under recipe 3 the hills' field on top of the broad forms (N16).
    #[test]
    fn the_bound_is_the_peak() {
        let inputs = mercs_terrain::MaskInputs::default();
        for (recipe, peak) in [
            (Recipe::V1, 1_930.1),
            (Recipe::V2, 8_000.0),
            (Recipe::V3, 16_000.0),
            (Recipe::V4, 16_000.0),
            (Recipe::V5, 18_000.0),
            (Recipe::V6, 19_500.0),
        ] {
            let relief = build_over(
                &inputs,
                "sig2scn1",
                GroundClass::Dirt,
                20.0,
                recipe,
                Features::DEFAULT,
            );
            let bound = TerrainRelief { relief }.bound();
            assert!((bound - peak).abs() < 1.0, "recipe {recipe:?}: {bound}");
        }
    }

    /// **The landform weights are recipe 3's** (N12): the same field and
    /// seed `Relief::landforms` reads, at any strength, for a scene named in
    /// either case.
    #[test]
    fn the_landform_weights_are_recipe_3_s() {
        let inputs = mercs_terrain::MaskInputs::default();
        let relief = build_over(
            &inputs,
            "sig2scn1",
            GroundClass::Dirt,
            20.0,
            Recipe::V3,
            Features::DEFAULT,
        );
        let mut hills = 0;
        for i in -6..=6 {
            for j in -6..=6 {
                let (x, z) = (f64::from(i) * 97_531.0, f64::from(j) * 123_457.0);
                let ours = landform_weights("SIG2SCN1", x, z);
                assert_eq!(Some(ours), relief.landforms(x, z), "({x}, {z})");
                assert!((ours.iter().sum::<f64>() - 1.0).abs() < 1e-9);
                hills += usize::from(ours[2] > 0.5);
            }
        }
        assert!(hills > 0, "the window holds some hills");
        let other = build_over(
            &inputs,
            "sig2scn1",
            GroundClass::Dirt,
            20.0,
            Recipe::V2,
            Features::DEFAULT,
        );
        assert_eq!(other.landforms(0.0, 0.0), None, "recipe 2 has no regions");
    }

    /// The simulation's tiles are the function's: the same size and spacing,
    /// so a tile the simulation builds is `Relief::tile` exactly, and G4's
    /// finest level can be the simulation's tile.
    #[test]
    fn the_simulation_s_tiles_are_the_function_s() {
        assert_eq!(
            mercs_sim::relief::TILE_SIZE,
            mercs_terrain::relief::TILE_SIZE
        );
        assert_eq!(
            mercs_sim::relief::TILE_STEP,
            mercs_terrain::relief::TILE_STEP
        );
        assert_eq!(
            mercs_sim::relief::TILE_VERTICES,
            mercs_terrain::relief::TILE_VERTICES
        );
    }

    /// **The support stands on the function**: at a tile's vertices exactly
    /// (as `f32`), and between them on the triangle the point lies in, within
    /// the cell's own rise.
    #[test]
    fn the_support_reads_the_function() {
        let relief = Relief::new(
            "sig2scn1",
            &ReliefParams {
                class: GroundClass::Rock,
                scale: 3.0,
                ..ReliefParams::default()
            },
            &mercs_terrain::MaskInputs::default(),
        );
        let field = ReliefField::new(Arc::new(TerrainRelief {
            relief: relief.clone(),
        }));
        let mut checked = 0;
        for (i, j) in [(0, 0), (3, 7), (16, 16), (9, 0)] {
            let (x, z) = mercs_terrain::relief::tile_vertex(25, -4, i, j);
            #[allow(clippy::cast_possible_truncation)]
            let (xf, zf) = (x as f32, z as f32);
            if let Some(h) = field.height_at(xf, zf) {
                #[allow(clippy::cast_possible_truncation)]
                let expected = relief.height(x, z) as f32;
                assert!(
                    (h - expected).abs() < 1e-2,
                    "{x},{z}: {h} against {expected}"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 4, "open ground has no flat cell");
        // Between vertices, never past the cell's corners.
        let (x, z) = (25.0 * 6_400.0 + 1_234.5, -4.0 * 6_400.0 + 777.25);
        let h = f64::from(field.height_at(x as f32, z as f32).unwrap());
        let corners: Vec<f64> = [
            (1_200.0, 400.0),
            (1_600.0, 400.0),
            (1_200.0, 800.0),
            (1_600.0, 800.0),
        ]
        .iter()
        .map(|(dx, dz)| relief.height(25.0 * 6_400.0 + dx, -4.0 * 6_400.0 + dz))
        .collect();
        let low = corners.iter().copied().fold(f64::INFINITY, f64::min);
        let high = corners.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            h >= low - 0.01 && h <= high + 0.01,
            "{h} outside {low}..{high}"
        );
    }
}
