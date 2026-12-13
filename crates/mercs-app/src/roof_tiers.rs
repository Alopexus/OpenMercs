//! **The city roofs' raised tiers in the simulation** (Enhanced, ADR 0108,
//! `RULE` version 82; layer 3 of `docs/PLAN_CITY_UPLIFT.md`).
//!
//! The owner, 2026-10-28: raised blocks on the city's roofs, "the
//! simulation will need to be aware of these also as the player needs to
//! be able to stand on top of the blocks as well. It shouldn't impact the
//! AI, the one exception being the building that the rescue helicopter
//! lands on top of"; solid like a building, the AI's cover kept, Enhanced
//! only, switched by the rule (his picks).
//!
//! [`layout`] finds the roofs among the world's drawn triangles and raises
//! the tiers (`mercs_terrain::roofs`), the same for the client, which draws
//! them, and for [`install_into`], which makes each one solid as a
//! building is: a support box at its top (a Mech stands on it) and a boxed
//! scenery target of the same box (its walls stop a Mech's sweep and a
//! shot), joined to the building it stands on, so a hit on it is a hit on
//! the building and the building's destruction takes it away. Every Mech's
//! sweep stands higher than a plinth or a machine room, so it steps up;
//! a setback storey stops all but the tallest. Nothing in `classic_*` and
//! nothing of `mercs-sim` changes: the tiers are scenery like any other.
//!
//! **No tier where a craft comes down**: a point of a path task (bet4's
//! rescue helicopter, `S_1AHUEY` in `BET4ARE2`) within [`PAD_REACH`] over
//! a roof makes that roof a pad, which takes no tier, and the dressing
//! keeps its clutter off the pad.
//!
//! **No tier where the original holds no roof**: a roof whose support, the
//! box or polygon a Mech stands on, lies more than [`SUPPORT_SLACK`] off
//! its drawn height anywhere ([`bare_roofs`]) takes none, or its tier would
//! stand clear of the roof a Mech stands on. On bet2, 76 of 205 roofs (to
//! 9.7 m below what is drawn); bet4 5 of 123; bet1 none.
//!
//! **No tier off the city's blocks**, from layout 4 (ADR 0180): a roof
//! mostly off the city's slab ([`slab`]; `mercs_terrain::roofs::off_the_blocks`)
//! is bare, so it takes no tier and the dressing no clutter. mcc4's base
//! stands in a hole of the slab, and a 62 m structure west of the city
//! inside the region searched; they took 11 tiers on mcc4 and 12 on mcc7
//! before this rule. bet1 to bet5 lose none.

use std::collections::BTreeSet;

use mercs_sim::mission_runtime::SCENERY_TARGET_BASE;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::Target;
use mercs_sim::support::{SupportBox, SupportSurface};
use mercs_terrain::roofs::{LEAST_HEIGHT, RoofMap, Tier, blocks_only, off_the_blocks, place_tiers};
use mercs_terrain::streets::{StreetFace, StreetKind};

use crate::sheet_collision::Collision;
use crate::world::MissionWorld;

/// The scenes whose roofs took tiers by layouts 1 and 2: the street
/// props' first cities.
pub const FIRST_SCENES: [&str; 3] = ["bet1scn1", "bet2scn1", "bet4scn1"];

/// The scenes whose roofs took tiers by layout 3 (ADR 0173): bet3 and bet5
/// joined, which stand on bet2's city (`docs/CITY_DETAILING_CENSUS.md`,
/// step 1).
pub const BET_SCENES: [&str; 5] = ["bet1scn1", "bet2scn1", "bet4scn1", "bet3scn1", "bet5scn1"];

/// **The scenes whose roofs take tiers** at the layout in force
/// (`mercs_terrain::roofs::TIER_VERSION` 4, ADR 0180): mcc4 and mcc7 join,
/// the desert city on Proserpina (`docs/CITY_DETAILING_CENSUS.md`, step 2).
pub const SCENES: [&str; 7] = [
    "bet1scn1", "bet2scn1", "bet4scn1", "bet3scn1", "bet5scn1", "mcc4scn1", "mcc7scn1",
];

/// **The scenes whose roofs take tiers at layout `version`**: a recording
/// replays with the scenes its layout raised tiers on, so an Enhanced
/// flight of bet3 made before layout 3 (which names layout 2, or none)
/// replays with none (the census's finding 1), and one of mcc4 made before
/// layout 4 likewise. None for a layout this build does not know.
#[must_use]
pub fn scenes(version: u64) -> &'static [&'static str] {
    match version {
        1 | 2 => &FIRST_SCENES,
        3 => &BET_SCENES,
        4 => &SCENES,
        _ => &[],
    }
}

/// A path task's point this far over a roof, or less, makes it a pad: 30 m.
pub const PAD_REACH: f64 = 3_000.0;

/// A roof's support within this of its drawn height holds a tier: 10 cm.
pub const SUPPORT_SLACK: f64 = 10.0;

/// Every tenth cell along a roof is sampled against the support: 5 m.
const SAMPLE_STRIDE: usize = 10;

/// The region about the tall scenery searched for roofs: 30 m.
const MARGIN: f64 = 3_000.0;

/// **The roofs and their tiers**, as the client draws them and the
/// simulation stands on them: the roof map with the tiers raised into it,
/// the tiers, and the pads.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub map: RoofMap,
    pub tiers: Vec<Tier>,
    pub pads: Vec<[f64; 2]>,
    /// The roofs left bare ([`bare_roofs`], the pads' roofs and, from
    /// layout 4, those off the city's blocks): no tier, and the dressing
    /// puts no clutter on them.
    pub bare: Vec<usize>,
}

/// Whether `scene` takes tiers at layout `version` ([`scenes`]).
#[must_use]
pub fn scene_takes_tiers(scene: &str, version: u64) -> bool {
    scenes(version)
        .iter()
        .any(|s| s.eq_ignore_ascii_case(scene))
}

/// **The layout of `scene`'s tiers** at layout `version`
/// (`mercs_terrain::roofs::TIER_VERSION` for a flight now; a replay its
/// recording's), or `None` for a scene that takes none or has nothing
/// standing 3 m up.
#[must_use]
pub fn layout(scene: &str, world: &MissionWorld, version: u64) -> Option<Layout> {
    if !scene_takes_tiers(scene, version) {
        return None;
    }
    let (low, high) = region(world)?;
    let triangles: Vec<[[f64; 3]; 3]> = world
        .triangles
        .iter()
        .map(|t| {
            t.positions
                .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)])
        })
        .filter(|t| t.iter().any(|p| p[1] >= LEAST_HEIGHT))
        .collect();
    let mut map = RoofMap::find(&triangles, low, high);
    let pads = pads(world, &map);
    let mut bare = bare_roofs(world, &map);
    bare.extend(pads.iter().filter_map(|p| map.roof_at(*p)));
    if blocks_only(version) {
        bare.extend(off_the_blocks(&map, &slab(world)));
    }
    bare.sort_unstable();
    bare.dedup();
    let tiers = place_tiers(scene, &mut map, &bare, version);
    Some(Layout {
        map,
        tiers,
        pads,
        bare,
    })
}

/// **The city's slab**: the world's faces in the floor's plane bound to
/// `STREET00`, `STREET01` or `SIDEWAL0` by their archived names
/// ([`MissionWorld::image_names`]), as the client finds them by their
/// pixels. Empty for a scene with none, or a world not assembled.
#[must_use]
pub fn slab(world: &MissionWorld) -> Vec<StreetFace> {
    crate::relief_masks::street_faces(world, |image| {
        StreetKind::of_name(world.image_names.get(image)?.as_deref()?)
    })
}

/// The roofs of `map` whose support lies more than [`SUPPORT_SLACK`] off
/// the drawn height at any cell sampled (every [`SAMPLE_STRIDE`]th).
#[must_use]
pub fn bare_roofs(world: &MissionWorld, map: &RoofMap) -> Vec<usize> {
    map.roofs
        .iter()
        .enumerate()
        .filter(|(_, roof)| {
            roof.cells.iter().step_by(SAMPLE_STRIDE).any(|&cell| {
                let [x, z] = map.centre(cell);
                #[allow(clippy::cast_possible_truncation)]
                let stands =
                    world
                        .support
                        .height_below(x as f32, z as f32, (roof.height + 200.0) as f32);
                (f64::from(stands) - roof.height).abs() > SUPPORT_SLACK
            })
        })
        .map(|(index, _)| index)
        .collect()
}

/// The box about the standing scenery 3 m tall or more (none of a path
/// task's), and [`MARGIN`] round it.
fn region(world: &MissionWorld) -> Option<([f64; 2], [f64; 2])> {
    let moving: BTreeSet<usize> = world
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|c| c.scenery))
        .collect();
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for (index, target) in world.scenery.iter().enumerate() {
        if moving.contains(&index) || f64::from(target.max.y) < LEAST_HEIGHT {
            continue;
        }
        low = [
            low[0].min(f64::from(target.min.x)),
            low[1].min(f64::from(target.min.z)),
        ];
        high = [
            high[0].max(f64::from(target.max.x)),
            high[1].max(f64::from(target.max.z)),
        ];
    }
    low[0].is_finite().then_some((
        [low[0] - MARGIN, low[1] - MARGIN],
        [high[0] + MARGIN, high[1] + MARGIN],
    ))
}

/// Every path task's point within [`PAD_REACH`] over a roof of `map`, in
/// the runtime's frame (the corrected path frame, `RULE` 38).
#[must_use]
pub fn pads(world: &MissionWorld, map: &RoofMap) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for task in &world.path_tasks {
        for point in &task.points {
            let [x, y, z] = point.position.map(f64::from);
            let at = task.space.apply([x, y, -z]);
            let Some(roof) = map.roof_at([at[0], at[2]]) else {
                continue;
            };
            let over = at[1] - map.roofs[roof].height;
            if (0.0..=PAD_REACH).contains(&over) {
                out.push([at[0], at[2]]);
            }
        }
    }
    out
}

/// What [`install_into`] did: the tiers made solid, and how many stand on
/// a building with a static behind it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Installed {
    pub tiers: usize,
    /// Those standing on a scenery piece found under them.
    pub on_a_building: usize,
    /// Those whose building has a static behind it (one a hit can destroy).
    pub on_a_static: usize,
}

impl std::fmt::Display for Installed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "roof tiers: {} made solid (support and walls), {} on the building found under them, {} of those a static's",
            self.tiers, self.on_a_building, self.on_a_static
        )
    }
}

/// **Make each tier of `layout` solid** in a runtime's collision: a support
/// box at its top and a boxed target of the same box, joined to the scenery
/// piece it stands on (the highest whose box holds its middle with its top
/// within a metre of the tier's base): that piece's static link, so a hit
/// on the tier is a hit on the building, and every subtree that holds the
/// piece, so the building's destruction takes the tier out of the support
/// and the sweep. After the world's install, the relief and the sheets.
pub fn install_into(into: Collision<'_>, layout: &Layout) -> Installed {
    let mut report = Installed::default();
    if layout.tiers.is_empty() {
        return report;
    }
    let parallel = into.statics.len() == into.scenery.len();
    let mut boxes = into.support.boxes().to_vec();
    for tier in &layout.tiers {
        let (low, high, base, top) = tier.bounds();
        #[allow(clippy::cast_possible_truncation)]
        let (low, high, base, top) = (
            low.map(|v| v as f32),
            high.map(|v| v as f32),
            base as f32,
            top as f32,
        );
        boxes.push(SupportBox {
            min_x: low[0],
            max_x: high[0],
            min_z: low[1],
            max_z: high[1],
            top,
        });
        let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
        let under = into
            .scenery
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                !into.removed.contains(i)
                    && t.min.x <= middle[0]
                    && t.max.x >= middle[0]
                    && t.min.z <= middle[1]
                    && t.max.z >= middle[1]
                    && (t.max.y - base).abs() <= 100.0
            })
            .max_by(|a, b| a.1.max.y.total_cmp(&b.1.max.y))
            .map(|(i, _)| i);
        let index = into.scenery.len();
        #[allow(clippy::cast_possible_truncation)]
        let mut target = Target::boxed(
            SCENERY_TARGET_BASE + index as u32,
            Vector3 {
                x: middle[0],
                y: (base + top) * 0.5,
                z: middle[1],
            },
            Vector3 {
                x: (high[0] - low[0]) * 0.5,
                y: (top - base) * 0.5,
                z: (high[1] - low[1]) * 0.5,
            },
        );
        target.contributes_support = true;
        into.scenery.push(target);
        report.on_a_building += usize::from(under.is_some());
        if parallel {
            let link = under.and_then(|u| into.statics.get(u).copied().flatten());
            report.on_a_static += usize::from(link.is_some());
            into.statics.push(link);
        }
        if let Some(under) = under {
            for subtree in into.subtrees.iter_mut() {
                if subtree.colliders.contains(&under) {
                    subtree.colliders.push(index);
                }
            }
        }
        report.tiers += 1;
    }
    let relief = into.support.relief().cloned();
    let polygons = into.support.polygons().to_vec();
    let mut support = SupportSurface::new(boxes, polygons);
    support.set_relief(relief);
    *into.support = support;
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A layout raises tiers on the scenes it was made with** (the
    /// census's finding 1): layouts 1 and 2 on bet1, bet2 and bet4 alone,
    /// so an older recording of bet3 or bet5 replays bare; layout 3 on bet3
    /// and bet5 as well; an unknown layout on none.
    #[test]
    fn a_layout_raises_tiers_on_the_scenes_it_was_made_with() {
        for version in [1, 2] {
            assert!(scene_takes_tiers("bet1scn1", version));
            assert!(scene_takes_tiers("BET4SCN1", version));
            assert!(!scene_takes_tiers("bet3scn1", version));
            assert!(!scene_takes_tiers("bet5scn1", version));
            assert!(!scene_takes_tiers("mcc4scn1", version));
        }
        assert!(scene_takes_tiers("bet5scn1", 3));
        assert!(!scene_takes_tiers("mcc4scn1", 3));
        assert!(!scene_takes_tiers("mcc7scn1", 3));
        let now = mercs_terrain::roofs::TIER_VERSION;
        assert_eq!(now, 4);
        assert_eq!(scenes(now), &SCENES[..]);
        for scene in SCENES {
            assert!(scene_takes_tiers(scene, now), "{scene}");
        }
        assert!(scene_takes_tiers("MCC4SCN1", now));
        assert!(!scene_takes_tiers("mcc5scn1", now));
        assert!(scenes(now + 1).is_empty());
    }
}
