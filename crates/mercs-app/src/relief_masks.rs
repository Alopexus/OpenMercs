//! The relief's masks, from a mission's own world (ADR 0048).
//!
//! `mercs_terrain` takes its masks as neutral shapes on the ground plane and
//! knows nothing of placements or markers. This is where a mission's world
//! becomes those shapes, beside [`crate::world`] for the same reason that
//! module gives: it is the one place that sees both the assembled world and
//! the simulation's types.
//!
//! What each shape comes from:
//!
//! - **boxes**: every piece of [`MissionWorld::scenery`] that is not a
//!   kind-5 sheet, by its axis-aligned box (kinds 0 and 1, and the face sets
//!   of kinds 2 and 7);
//! - **spheres**: every other placement's bounding sphere
//!   ([`MissionWorld::bodies`]) that reaches the floor's band, so a placed
//!   object with no collider still stands on level ground. Backdrop
//!   resources are left out;
//! - **roads**: every drawn world triangle lying in the floor's plane, all
//!   three corners at exactly `y = 0` (`docs/formats/environment-parameters.md`,
//!   *The floor and the road are in the same plane*);
//! - **routes**: every path task's points, in the world, in order: as
//!   authored, z as authored, under every recipe to 11 (the mirror of where
//!   the simulation drives a node); under recipe 12 a task that drives at
//!   the points the simulation drives ([`mask_inputs_under`]);
//! - **markers**: every navigation marker in use;
//! - **spawns**: where each actor of each group was placed;
//! - **sheets**: every kind-5 sheet's polygons ([`MissionWorld::scenery_polygons`]).
//!
//! Anything a path task moves is left out of the boxes and spheres: its
//! route covers it.
//!
//! Used by `mercs-tool relief-preview` today. G3 builds the relief into the
//! simulation from the same function.

use std::collections::{BTreeMap, HashSet};

use mercs_sim::mission_runtime::MissionRuntime;
use mercs_terrain::Recipe;
use mercs_terrain::mask::{Circle, Footprint, MaskInputs, Point};
use mercs_terrain::streets::{StreetFace, StreetKind};

use crate::world::MissionWorld;

/// How far below the floor plane a body's sphere may start, and still be
/// counted: a sphere whose lowest point is more than this above `y = 0`, or
/// whose highest is more than this below it, does not stand on the floor.
/// Ten metres, a Mech's height.
pub const FLOOR_BAND: f32 = 1_000.0;

/// What a mission's world and runtime give the mask, and what was left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaskCensus {
    pub inputs: MaskInputs,
    /// Bodies left out because their sphere does not reach the floor's band.
    pub spheres_off_the_floor: usize,
    /// Scenery and bodies left out because a path task moves them.
    pub moving: usize,
    /// **The spheres of bodies lying level on the floor**
    /// ([`MissionWorld::level_bodies`]), by their index in `inputs.spheres`,
    /// where each still stands, and their triangles in plan: a strip whose
    /// sphere holds a disc as wide as the strip is long round it
    /// (`tra1scn1`'s and `tra2scn1`'s road, 1.86 km). The relief keeps the
    /// spheres; the training maps' dressing alone masks those bodies by
    /// their triangles instead ([`MaskCensus::level_bodies_as_roads`]).
    pub level_spheres: Vec<usize>,
    pub level_faces: Vec<[Point; 3]>,
    /// **The routes laid at the points the simulation drives** (relief
    /// recipe 12, [`mask_inputs_under`]), by their index in
    /// `inputs.routes`; none under any earlier recipe.
    pub driven_routes: Vec<usize>,
}

impl MaskCensus {
    /// The inputs with each level body's sphere ([`MaskCensus::level_spheres`])
    /// taken out and its triangles added to the roads (lane wr3-dress): what
    /// the training maps' dressing is masked by under its lever, so their
    /// play space round the road takes it and the road itself stays clear,
    /// by the road's clearance.
    #[must_use]
    pub fn level_bodies_as_roads(&self) -> MaskInputs {
        let mut inputs = self.inputs.clone();
        let mut index = 0;
        inputs.spheres.retain(|_| {
            let keep = !self.level_spheres.contains(&index);
            index += 1;
            keep
        });
        inputs.roads.extend(self.level_faces.iter().copied());
        inputs
    }
}

/// Build the mask's inputs for one mission.
#[must_use]
pub fn mask_inputs(world: &MissionWorld, runtime: &MissionRuntime) -> MaskCensus {
    let mut census = from_world(world);
    census.inputs.markers = runtime
        .world
        .markers
        .iter()
        .filter(|marker| marker.in_use)
        .map(|marker| point(marker.position.x, marker.position.z))
        .collect();
    census.inputs.spawns = runtime
        .actors
        .iter()
        .map(|placement| point(placement.x, placement.z))
        .collect();
    census
}

/// **The mask's inputs as `recipe` lays them**: [`mask_inputs`], and under
/// a recipe that [lays the driven corridors](Recipe::lays_driven_corridors)
/// (12) each route of a path task that drives
/// ([`mercs_sim::path_ground::drives`]) and whose route has length laid at
/// the points the simulation drives the node through
/// ([`MovingPlacement::placed_point`]: z negated), where recipe 11 lays it
/// at the authored points, its mirror. A flying route's strip and a
/// stationary task's stay where recipe 11 lays them. Everything that reads
/// the routes for a scene whose relief was built under `recipe` (the
/// dressing's keep-clear strip, the previews, the sheet check) reads them
/// from here, so the ground and what stands on it agree.
///
/// [`MovingPlacement::placed_point`]: mercs_sim::path_motion::MovingPlacement::placed_point
#[must_use]
pub fn mask_inputs_under(
    world: &MissionWorld,
    runtime: &MissionRuntime,
    recipe: Recipe,
) -> MaskCensus {
    let mut census = mask_inputs(world, runtime);
    if recipe.lays_driven_corridors() {
        // The simulation's own placements, built from the world (not the
        // runtime's, which a tool's runtime may not hold, and which move).
        for (index, task) in world.path_placements(&[], 0).iter().enumerate() {
            if !mercs_sim::path_ground::drives(task) {
                continue;
            }
            let driven: Vec<Point> = task
                .motion
                .points()
                .iter()
                .map(|p| {
                    let [x, _, z] = task.placed_point(p.position);
                    [x, z]
                })
                .collect();
            let has_length = driven.windows(2).any(|pair| pair[0] != pair[1]);
            if let (true, Some(route)) = (has_length, census.inputs.routes.get_mut(index)) {
                *route = driven;
                census.driven_routes.push(index);
            }
        }
    }
    census
}

/// The shapes that come from the world alone: boxes, spheres, roads, routes
/// and sheets.
#[must_use]
pub fn from_world(world: &MissionWorld) -> MaskCensus {
    let mut census = MaskCensus::default();
    let inputs = &mut census.inputs;

    let moving_scenery: HashSet<usize> = world
        .path_tasks
        .iter()
        .flat_map(|task| task.colliders.iter().map(|collider| collider.scenery))
        .collect();
    let moving_keys: HashSet<(String, i16)> = world
        .path_tasks
        .iter()
        .flat_map(|task| task.subtree.iter().map(|key| (task.resource.clone(), *key)))
        .collect();

    for (index, target) in world.scenery.iter().enumerate() {
        if moving_scenery.contains(&index) {
            census.moving += 1;
            continue;
        }
        // **A turned box measured in its own frame** (ADR 0203) masks the
        // relief as its world box did: its faces are its collider, not a
        // sheet, and the ground under it stays the ground it was.
        // A slender box drawn as it is (`RULE` 113) likewise, and a sealed
        // box drawn as it is (`RULE` 120).
        let turned = world.turned_boxes.contains(&index)
            || world.slender_boxes.contains(&index)
            || world.sealed_boxes.contains(&index)
            || world.open_boxes.contains(&index);
        match target.polygons {
            Some(range) if target.contributes_support && !turned => {
                let start = range.start as usize;
                let end = start + range.count as usize;
                for polygon in world.scenery_polygons.get(start..end).unwrap_or(&[]) {
                    inputs
                        .sheets
                        .push(polygon.map(|corner| point(corner.x, corner.z)));
                }
            }
            _ => inputs.boxes.push(Footprint {
                min: point(target.min.x, target.min.z),
                max: point(target.max.x, target.max.z),
            }),
        }
    }

    // Bodies, in key order so the inputs come out the same every run.
    let with_scenery: HashSet<&(String, i16)> = world.scenery_keys.iter().collect();
    let backdrop: HashSet<String> = world
        .resources
        .iter()
        .filter(|resource| resource.backdrop)
        .map(|resource| resource.name.to_ascii_uppercase())
        .collect();
    let bodies: BTreeMap<_, _> = world.bodies.iter().collect();
    for (key, body) in bodies {
        if with_scenery.contains(key) || backdrop.contains(&key.0.to_ascii_uppercase()) {
            continue;
        }
        if moving_keys.contains(key) {
            census.moving += 1;
            continue;
        }
        let low = body.centre.y - body.radius;
        let high = body.centre.y + body.radius;
        if low > FLOOR_BAND || high < -FLOOR_BAND {
            census.spheres_off_the_floor += 1;
            continue;
        }
        if let Some(plan) = world.level_bodies.get(key) {
            census.level_spheres.push(inputs.spheres.len());
            census
                .level_faces
                .extend(plan.iter().map(|t| t.map(|[x, z]| point(x, z))));
        }
        inputs.spheres.push(Circle {
            centre: point(body.centre.x, body.centre.z),
            radius: f64::from(body.radius),
        });
    }

    for drawn in &world.triangles {
        let [a, b, c] = drawn.positions;
        if a.y == 0.0 && b.y == 0.0 && c.y == 0.0 {
            inputs
                .roads
                .push([point(a.x, a.z), point(b.x, b.z), point(c.x, c.z)]);
        }
    }

    for task in &world.path_tasks {
        let space = task.space;
        inputs.routes.push(
            task.points
                .iter()
                .map(|p| {
                    let [x, _, z] = space.apply([
                        f64::from(p.position[0]),
                        f64::from(p.position[1]),
                        f64::from(p.position[2]),
                    ]);
                    [x, z]
                })
                .collect(),
        );
    }
    census
}

fn point(x: f32, z: f32) -> Point {
    [f64::from(x), f64::from(z)]
}

/// **The city slab's faces** (the city maps' uplift): every world face with
/// all its corners in the floor's plane, as the mask's `roads` are, in an
/// image `kind_of` names one of the slab's ([`StreetKind`]), its image
/// coordinates normalised as the renderer normalises them
/// (`mercs_render::texture::normalise_face`), so the image's rows stand where
/// they are drawn. `kind_of` takes an index into [`MissionWorld::images`];
/// the caller names images, as this crate knows no recipe.
#[must_use]
pub fn street_faces(
    world: &MissionWorld,
    kind_of: impl Fn(usize) -> Option<StreetKind>,
) -> Vec<StreetFace> {
    world
        .faces
        .iter()
        .filter_map(|face| {
            let image = face.image?;
            let kind = kind_of(image)?;
            let corners = &face.positions[..face.corners];
            if corners.len() < 3 || corners.iter().any(|p| p.y != 0.0) {
                return None;
            }
            let mut texels = face.texels[..face.corners].to_vec();
            if !face.texels_normalised {
                mercs_render::texture::normalise_face(
                    world.images.get(image)?,
                    face.channel,
                    mercs_render::texture::SkyAnimation::STILL,
                    &mut texels,
                );
            }
            Some(StreetFace {
                kind,
                corners: corners.iter().map(|p| point(p.x, p.z)).collect(),
                uv: texels
                    .iter()
                    .map(|t| [f64::from(t[0]), f64::from(t[1])])
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;
    use mercs_render::raster::Triangle as Drawn;
    use mercs_sim::movement::Vector3;
    use mercs_sim::projectiles::{PolygonRange, Target};

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    #[test]
    fn a_world_becomes_shapes() {
        let mut world = MissionWorld::default();
        // A building: a box target.
        world.scenery.push(Target {
            polygons: None,
            contributes_support: true,
            ..Target::boxed(1, v(1_000.0, 500.0, 2_000.0), v(300.0, 500.0, 400.0))
        });
        world.scenery_keys.push(("AREA1".into(), 1));
        // A sheet: one polygon, kind 5.
        world.scenery_polygons.push([
            v(0.0, 50.0, 0.0),
            v(9_000.0, 80.0, 0.0),
            v(0.0, 60.0, 9_000.0),
        ]);
        world.scenery.push(Target {
            polygons: Some(PolygonRange { start: 0, count: 1 }),
            contributes_support: true,
            ..Target::boxed(2, v(3_000.0, 60.0, 3_000.0), v(4_500.0, 20.0, 4_500.0))
        });
        world.scenery_keys.push(("AREA1".into(), 2));
        // A body with a collider (skipped), one without (kept), one in the
        // sky (skipped).
        for (key, y) in [(1_i16, 500.0), (3, 300.0), (4, 9_000.0)] {
            world.bodies.insert(
                ("AREA1".into(), key),
                crate::world::BodySphere {
                    centre: v(5_000.0, y, 5_000.0),
                    radius: 600.0,
                },
            );
        }
        // A road triangle and a raised one.
        let flat = Vec3::new(0.0, 0.0, 0.0);
        world.triangles.push(Drawn {
            positions: [flat, Vec3::new(100.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 100.0)],
            albedo: [0; 3],
        });
        world.triangles.push(Drawn {
            positions: [flat, Vec3::new(100.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 100.0)],
            albedo: [0; 3],
        });

        let census = from_world(&world);
        let inputs = &census.inputs;
        assert_eq!(inputs.boxes.len(), 1);
        assert_eq!(inputs.boxes[0].min, [700.0, 1_600.0]);
        assert_eq!(inputs.boxes[0].max, [1_300.0, 2_400.0]);
        assert_eq!(inputs.sheets.len(), 1);
        assert_eq!(inputs.sheets[0][1], [9_000.0, 0.0]);
        assert_eq!(inputs.spheres.len(), 1);
        assert_eq!(census.spheres_off_the_floor, 1);
        assert_eq!(inputs.roads.len(), 1);
        assert!(census.level_spheres.is_empty() && census.level_faces.is_empty());
        assert_eq!(census.level_bodies_as_roads(), census.inputs);
    }

    /// **A body lying level on the floor** (lane wr3-dress, `tra1scn1`'s
    /// road): the relief keeps its sphere; the training maps' dressing masks
    /// it by its own triangles, as a road, and the other spheres stand.
    #[test]
    fn a_level_body_is_a_road_for_the_dressing_alone() {
        let mut world = MissionWorld::default();
        for (key, x, radius) in [(1_i16, 0.0, 186_000.0), (2, 400_000.0, 600.0)] {
            world.bodies.insert(
                ("TRA1ARE1".into(), key),
                crate::world::BodySphere {
                    centre: v(x, 115.0, 0.0),
                    radius,
                },
            );
        }
        let strip = vec![
            [
                [-186_000.0, -400.0],
                [186_000.0, -400.0],
                [186_000.0, 400.0],
            ],
            [
                [-186_000.0, -400.0],
                [186_000.0, 400.0],
                [-186_000.0, 400.0],
            ],
        ];
        world.level_bodies.insert(("TRA1ARE1".into(), 1), strip);
        let census = from_world(&world);
        assert_eq!(census.inputs.spheres.len(), 2, "the relief keeps both");
        assert_eq!(census.level_spheres, vec![0]);
        let dressed = census.level_bodies_as_roads();
        assert_eq!(dressed.spheres.len(), 1);
        assert_eq!(dressed.spheres[0].centre, [400_000.0, 0.0]);
        assert_eq!(dressed.roads.len(), 2);
        assert_eq!(dressed.roads[0][1], [186_000.0, -400.0]);
        assert_eq!(dressed.boxes, census.inputs.boxes);
    }
}
