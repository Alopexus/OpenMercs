#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **The flying craft, measured** (wave 5, R13; the owner's Q4 and Q5 of
//! stage 10: the aerotech fighters "sometimes zip up or down vertically 50+
//! meters in a single frame", they float "motionless in space until they
//! move to engage the player", and sig3's and sig4's pirate DropShip "flies
//! towards nav alpha weaving back and forth like it's drunk").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration flying_craft:: -- --ignored --nocapture
//! ```
//!
//! Every mission scene (or `MERCS_R13_SCENES=a,b`) flown `MERCS_R13_TICKS`
//! ticks (36,200, 200 s) with the player standing at his spawn, every
//! flying craft (a shared-family vehicle drawn off the ground,
//! `MechState::flies`, or raw class 2 or 8) and every path task traced tick
//! by tick:
//!
//! - **the jumps**: the largest height change in one tick (an update here),
//!   in three ticks (a frame at 60 frames a second, which steps about three)
//!   and in eighteen (a tenth of a second); every change of 20 m or more
//!   inside a tenth of a second, with what made it (the class 8 controller
//!   and the throttle before and after, class 2's replacement, the support
//!   under it, a collision, a wreck);
//! - **the wait**: how long each craft stands in the air at its placement
//!   before it first moves (100 units in plan), its AI state over the wait;
//! - path tasks' largest height change in a tick and in a frame.
//!
//! `MERCS_R13_RELIEF=1` flies over recipe 6's ground at 20, as a flight
//! does under Enhanced; `MERCS_R13_CLIMB=update|rate` sets the climb rule
//! (`mercs_sim::craft_climb`) and `MERCS_R13_PATROL=held|fighters|circle|clear`
//! the wait (`mercs_sim::craft_patrol`), each the runtime's default unset.
//!
//! **The fighters' ring** (R18): each waiting craft's patrol, when it is
//! first looked at, names its ring's floor (the highest ground or scenery
//! top under its circle, `craft_patrol::ring_floor`) and what tops it there
//! (a box, a terrain sheet's surface or the floor plane, with the
//! collider's box), its own height and size; then how long it climbed
//! straight up, from what height to what, the tick it began to circle,
//! the heights it circled between and its lowest over the scenery, and the
//! tick it was sent.
//!
//! **The climb out** (R18b, `MERCS_R13_PATROL=climb`): the ring line names a
//! craft held over the ring (a path task's collider, `craft_patrol::held_top`)
//! and where the climb out from its field would first meet something
//! (`craft_patrol::climb_meets`); then how long it climbed out along its
//! circle, from what height to what, and the tick it reached its floor;
//! while it climbs (straight up or out), read every tick, its lowest height
//! over the scenery under it, the ticks it stood short of its own size over
//! it once it had climbed that much and the ticks it stood inside
//! something; and the tick it reached its cruise. `MERCS_R13_KEYS=scene:i,j`
//! names those scenery colliders.
//!
//! **The body** (R18d): every tick a craft climbs or circles while it
//! waits, its root's nearest approach to anything above the ground it
//! lifted from (`fighter_start::body_nearest`, exact against every box and
//! face), and the ticks it stood within its own size of something.
//! `MERCS_R13_SPAWN=geometry|fighters` starts every actor beside under
//! R12's clear rule (the fighters as authored) or the columns' (a fighter
//! inside scenery on ground it takes off from cleanly).

use std::collections::BTreeMap;

use mercs_app::relief_install::{Features, Recipe, install_sharing_shaped};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};

/// A tenth of a second, in ticks.
const TENTH: usize = 18;
/// One frame at 60 frames a second, in ticks.
const FRAME: usize = 3;
/// What counts as a zip: 20 m inside a tenth of a second.
const ZIP: f32 = 2_000.0;
/// Moved off its placement: a metre in plan.
const MOVED: f32 = 100.0;

/// The rules and the steering `MERCS_R13_*` name, on `runtime`.
pub(crate) fn levers(runtime: &mut MissionRuntime) {
    use mercs_sim::mission_runtime::relief_ai::AiProbe;
    use mercs_sim::mission_runtime::steer_round::{AiHold, AiReach, AiSteering, ObstacleSide};
    // `MERCS_R13_STEERING=classic|enhanced`: the AI's steering as each
    // preset's column flies it (the runtime's default is both builds' pass).
    match std::env::var("MERCS_R13_STEERING").as_deref() {
        Ok("classic") => {
            runtime.relief_ai.steering = AiSteering::Recovered;
            runtime.relief_ai.obstacle_side = ObstacleSide::Clear;
            runtime.relief_ai.hold = AiHold::Held;
            runtime.relief_ai.reach = AiReach::PastSizeWhereShort;
        }
        Ok("enhanced") => {
            runtime.relief_ai.steering = AiSteering::Round;
            runtime.relief_ai.obstacle_side = ObstacleSide::Clear;
            runtime.relief_ai.hold = AiHold::Held;
            runtime.relief_ai.reach = AiReach::PastSizeWhereShort;
            runtime.relief_ai.probe = AiProbe::Ground;
        }
        _ => {}
    }
    if let Ok(climb) = std::env::var("MERCS_R13_CLIMB") {
        runtime.craft_climb = mercs_sim::craft_climb::CraftClimb::from_lever(&climb)
            .unwrap_or_else(|| panic!("MERCS_R13_CLIMB={climb}"));
    }
    if let Ok(course) = std::env::var("MERCS_R13_COURSE") {
        runtime.craft_course = mercs_sim::craft_course::CraftCourse::from_lever(&course)
            .unwrap_or_else(|| panic!("MERCS_R13_COURSE={course}"));
    }
    if let Ok(patrol) = std::env::var("MERCS_R13_PATROL") {
        runtime.craft_patrol = mercs_sim::craft_patrol::CraftPatrol::from_lever(&patrol)
            .unwrap_or_else(|| panic!("MERCS_R13_PATROL={patrol}"));
    }
    // `MERCS_R13_SPAWN=geometry|fighters` (R18d): the start beside, with
    // R12's clear rule (the fighters as authored) or the columns' (and a
    // fighter inside scenery on ground it takes off from cleanly); unset,
    // the runtime's default (every start as authored).
    if let Ok(spawn) = std::env::var("MERCS_R13_SPAWN") {
        use mercs_sim::spawn_clear::SpawnClear;
        runtime.spawn_placement = mercs_sim::spawn_beside::SpawnPlacement::Beside;
        runtime.spawn_clear = match spawn.as_str() {
            "geometry" => SpawnClear::Geometry,
            "fighters" => SpawnClear::Fighters,
            _ => panic!("MERCS_R13_SPAWN={spawn}"),
        };
    }
}

/// One craft's trace.
#[derive(Default)]
struct Craft {
    label: String,
    y: Vec<f32>,
    xz: Vec<(f32, f32)>,
    throttle: Vec<f32>,
    state: Vec<i16>,
    destroyed: Vec<bool>,
    collided: Vec<bool>,
    supported: Vec<bool>,
    turn: Vec<f32>,
    heading: Vec<f32>,
    /// Ticks it flew a waiting circle, and the ticks of those it met
    /// something.
    circling: usize,
    circling_contacts: usize,
    /// The circle's radius, and its lowest height over the highest
    /// scenery top under it while it circled (sampled every tenth; the
    /// scenery whose foot is no higher than the craft, R18).
    circle_radius: f32,
    circling_clearance: Option<f32>,
    /// The ring, as first looked at (R18).
    ring: Option<String>,
    /// Ticks it climbed straight up first, and the heights it climbed from
    /// and to.
    climbing: usize,
    climbed: Option<(f32, f32)>,
    /// The tick it began to circle, and the heights it circled between.
    circling_from: Option<usize>,
    circled_between: Option<(f32, f32)>,
    /// Ticks it climbed out along its circle (R18b, below its floor), the
    /// heights it climbed from and to, and the tick it reached its floor.
    climbing_out: usize,
    climbed_out: Option<(f32, f32)>,
    floor_at: Option<usize>,
    /// While it climbed (straight up or out along its circle), read every
    /// tick: its lowest height over the scenery under it (whose foot is no
    /// higher than it), the height it was at then, and the ticks it stood
    /// lower than its own size over it once it had climbed its own size, or
    /// under anything at all.
    climb_clearance: Option<(f32, f32)>,
    climb_short: usize,
    climb_inside: usize,
    /// While it climbed or circled waiting (R18d), read every tick: the
    /// ticks, those its root stood within its own size of anything above
    /// the ground it lifted from, and the nearest it came (within three
    /// sizes): the distance, the collider and the tick.
    body_ticks: usize,
    body_near: usize,
    body_least: Option<(f32, usize, usize)>,
    /// Each avoidance episode: its first tick, what it caches (an actor, a
    /// box or a surface), the craft's height and the highest ground within
    /// 200 m of it.
    episodes: Vec<(usize, String, f32, f32)>,
    blocking: Option<u32>,
}

/// The highest scenery top over `(x, z)`: a ray cast straight down onto
/// every collider (a terrain sheet's polygons, a box's top), the floor plane
/// where nothing is.
fn ground_top(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    use mercs_sim::movement::Vector3;
    let top = 60_000.0;
    let from = Vector3 { x, y: top, z };
    let to = Vector3 { x, y: -20_000.0, z };
    runtime
        .scenery
        .iter()
        .filter_map(|t| mercs_sim::projectiles::segment_hit(from, to, t, &runtime.scenery_polygons))
        .map(|hit| top - hit.distance)
        .fold(0.0f32, f32::max)
}

/// **What tops a waiting craft's ring** (R18): the ring's floor
/// (`craft_patrol::ring_floor`), and at the point that sets it the
/// collider whose top it is.
fn ring_report(runtime: &MissionRuntime, circle: &mercs_sim::craft_patrol::Circle) -> String {
    use mercs_sim::movement::Vector3;
    let ground = |x: f32, z: f32| ground_top(runtime, x, z);
    let floor = mercs_sim::craft_patrol::ring_floor(circle, &ground);
    let (x, z) = mercs_sim::craft_patrol::ring_points(circle)
        .find(|&(x, z)| ground(x, z) == floor)
        .unwrap_or(circle.placed);
    let top = 60_000.0;
    let from = Vector3 { x, y: top, z };
    let to = Vector3 { x, y: -20_000.0, z };
    let what = runtime
        .scenery
        .iter()
        .enumerate()
        .filter_map(|(index, t)| {
            mercs_sim::projectiles::segment_hit(from, to, t, &runtime.scenery_polygons)
                .map(|hit| (index, t, top - hit.distance))
        })
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map_or_else(
            || "the floor plane".to_owned(),
            |(index, t, _)| {
                format!(
                    "{} {index} ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0})",
                    if t.polygons.is_some() {
                        "surface"
                    } else {
                        "box"
                    },
                    t.min.x,
                    t.min.y,
                    t.min.z,
                    t.max.x,
                    t.max.y,
                    t.max.z
                )
            },
        );
    format!(
        "ring floor {:.1} m at ({x:.0}, {z:.0}) on {what}",
        floor / 100.0
    )
}

/// `MERCS_R13_ROUTE=scene:x0:z0:x1:z1`: the ground's profile along a route
/// and 50, 100 and 150 m either side of it, every 20 m.
fn route_profile(scene: &str, runtime: &MissionRuntime) {
    let Ok(route) = std::env::var("MERCS_R13_ROUTE") else {
        return;
    };
    let parts: Vec<&str> = route.split(':').collect();
    if parts.len() != 5 || parts[0] != scene {
        return;
    }
    let v: Vec<f32> = parts[1..]
        .iter()
        .map(|p| p.parse().unwrap_or(0.0))
        .collect();
    let (dx, dz) = (v[2] - v[0], v[3] - v[1]);
    let length = dx.hypot(dz);
    let (ux, uz) = (dx / length, dz / length);
    let steps = (length / 2_000.0) as usize;
    let mut highest = [f32::NEG_INFINITY; 7];
    for step in 0..=steps {
        let along = step as f32 * 2_000.0;
        let mut row = Vec::new();
        for (n, side) in [
            -15_000.0f32,
            -10_000.0,
            -5_000.0,
            0.0,
            5_000.0,
            10_000.0,
            15_000.0,
        ]
        .iter()
        .enumerate()
        {
            let (x, z) = (v[0] + ux * along + uz * side, v[1] + uz * along - ux * side);
            let g = ground_top(runtime, x, z);
            highest[n] = highest[n].max(g);
            row.push(format!("{g:.0}"));
        }
        println!("route {scene} {:.0} m: {}", along / 100.0, row.join(" "));
    }
    println!("route {scene} highest by offset (-150..150 m): {highest:?}");
}

fn largest(y: &[f32], span: usize, from: usize) -> (f32, usize) {
    let mut best = (0.0f32, 0usize);
    for t in (from + span).max(span)..y.len() {
        let d = y[t] - y[t - span];
        if d.abs() > best.0.abs() {
            best = (d, t);
        }
    }
    best
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_flying_craft_census() {
    let bytes = archive();
    let ticks: usize = std::env::var("MERCS_R13_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(36_200);
    let relief = std::env::var("MERCS_R13_RELIEF").is_ok_and(|v| v == "1");
    let wanted: Option<Vec<String>> = std::env::var("MERCS_R13_SCENES")
        .ok()
        .map(|s| s.split(',').map(str::to_owned).collect());
    let mut totals: BTreeMap<&str, u32> = BTreeMap::new();
    for scene in scenes(&bytes) {
        if wanted.as_ref().is_some_and(|w| !w.contains(&scene)) {
            continue;
        }
        // The relief's rule on with `MERCS_R13_RELIEF=1` (R18d): without it
        // the install below declined (`RuleOff`) and the census flew the
        // floor plane.
        let mut ins = stand_ins();
        ins.ground_relief = relief;
        let Some(mut built) = flight(&bytes, &scene, ins) else {
            continue;
        };
        let craft: Vec<usize> = (0..built.runtime.ai.len())
            .filter(|&slot| {
                let mech = &built.runtime.ai[slot].mech;
                mech.flies() || matches!(mech.spec.actor_class, 2 | 8)
            })
            .collect();
        let tasks = built.runtime.path_tasks.len();
        if craft.is_empty() && tasks == 0 {
            continue;
        }
        if relief {
            let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
            let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
            let scene_world = mercs_app::world::assemble(&bytes, &closure);
            let names = closure.iter().map(|(name, _)| name.as_str());
            if let Err(why) = install_sharing_shaped(
                &scene_world,
                &mut built.runtime,
                &scene,
                names,
                20.0,
                Recipe::V6,
                Features::DEFAULT,
            ) {
                println!("{scene}: no relief: {why:?}");
            }
        }
        // `MERCS_R13_KEYS=scene:i,j`: the names of those scenery colliders
        // (R18b; what tops a ring).
        if let Ok(keys) = std::env::var("MERCS_R13_KEYS")
            && let Some((name, list)) = keys.split_once(':')
            && name == scene
        {
            let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
            let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
            let scene_world = mercs_app::world::assemble(&bytes, &closure);
            for index in list.split(',').filter_map(|i| i.parse::<usize>().ok()) {
                println!(
                    "{scene} scenery {index}: {:?}, box {:?}..{:?}",
                    scene_world.scenery_keys.get(index),
                    scene_world.scenery.get(index).map(|t| t.min),
                    scene_world.scenery.get(index).map(|t| t.max)
                );
            }
        }
        let runtime = &mut built.runtime;
        levers(runtime);
        route_profile(&scene, runtime);
        let mut traces: Vec<Craft> = craft
            .iter()
            .map(|&slot| Craft {
                label: format!(
                    "{scene} slot {slot} {} class {} radius {:.0} movement {} group {}",
                    built
                        .chassis
                        .get(runtime.ai[slot].actor_index)
                        .map_or("?", String::as_str),
                    runtime.ai[slot].mech.spec.actor_class,
                    runtime.ai[slot].mech.spec.collision_radius,
                    runtime.ai[slot].mech.spec.movement,
                    runtime.ai[slot].group
                ),
                ..Craft::default()
            })
            .collect();
        let mut task_y: Vec<Vec<f32>> = vec![Vec::new(); tasks];
        // Where each craft stands before the first tick, and its heading.
        let starts: Vec<(f32, f32, f32, f32)> = craft
            .iter()
            .map(|&slot| {
                let mech = &runtime.ai[slot].mech;
                (
                    mech.position.x,
                    mech.position.y,
                    mech.position.z,
                    mech.heading_degrees,
                )
            })
            .collect();
        let input = MechInput::default();
        // `MERCS_R13_WATCH=scene:slot:from:to` prints one craft tick by tick.
        let watch: Option<(usize, usize, usize)> =
            std::env::var("MERCS_R13_WATCH").ok().and_then(|w| {
                let parts: Vec<&str> = w.split(':').collect();
                (parts.len() == 4 && parts[0] == scene).then(|| {
                    (
                        parts[1].parse().unwrap_or(0),
                        parts[2].parse().unwrap_or(0),
                        parts[3].parse().unwrap_or(0),
                    )
                })
            });
        for tick in 0..ticks {
            runtime.step(&input);
            if let Some((slot, from, to)) = watch
                && (from..=to).contains(&tick)
            {
                let actor = &runtime.ai[slot];
                let p = actor.mech.position;
                let partner = actor.collision.partner;
                let partner_at = partner.map(|other| {
                    if other == runtime.pilots[0].actor_index.unwrap_or(usize::MAX) {
                        runtime.pilots[0].mech.position
                    } else {
                        runtime
                            .ai
                            .iter()
                            .find(|a| a.actor_index == other)
                            .map_or(p, |a| a.mech.position)
                    }
                });
                let near: Vec<String> = runtime
                    .scenery
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        let m = 1_000.0;
                        p.x > t.min.x - m
                            && p.x < t.max.x + m
                            && p.y > t.min.y - m
                            && p.y < t.max.y + m
                            && p.z > t.min.z - m
                            && p.z < t.max.z + m
                    })
                    .map(|(i, t)| {
                        format!(
                            "{i}{} ({:.0},{:.0},{:.0})..({:.0},{:.0},{:.0})",
                            if t.polygons.is_some() { "s" } else { "b" },
                            t.min.x,
                            t.min.y,
                            t.min.z,
                            t.max.x,
                            t.max.y,
                            t.max.z
                        )
                    })
                    .collect();
                if std::env::var("MERCS_R13_NEAR").is_ok() {
                    println!("watch near {near:?}");
                }
                println!(
                    "watch {scene} slot {slot} tick {tick}: ({:.0}, {:.0}, {:.0}) vy {:.1} supported {} throttle {:.3} turn {:.3} heading {:.1} pitch {:.1} state {} collided {} partner {partner:?} at {partner_at:?} support {:.0}",
                    p.x,
                    p.y,
                    p.z,
                    actor.mech.motion_y.velocity,
                    actor.mech.supported,
                    actor.input.throttle,
                    actor.input.turn,
                    actor.mech.heading_degrees,
                    actor.mech.pitch_degrees,
                    actor.rules.state,
                    actor.collision.consecutive,
                    runtime.support.height_at(p.x, p.z, p.y),
                );
            }
            for (n, &slot) in craft.iter().enumerate() {
                let actor = &runtime.ai[slot];
                let trace = &mut traces[n];
                trace.y.push(actor.mech.position.y);
                trace
                    .xz
                    .push((actor.mech.position.x, actor.mech.position.z));
                trace.throttle.push(actor.input.throttle);
                trace.state.push(actor.rules.state);
                trace.destroyed.push(actor.mech.destroyed);
                trace.collided.push(actor.collision.consecutive > 0);
                trace.supported.push(actor.mech.supported);
                trace.turn.push(actor.input.turn);
                trace.heading.push(actor.mech.heading_degrees);
                let y = actor.mech.position.y;
                match runtime.craft_patrols.get(slot) {
                    Some(
                        mercs_sim::craft_patrol::Patrol::Flying(circle)
                        | mercs_sim::craft_patrol::Patrol::Climbing(circle, _),
                    ) if trace.ring.is_none() => {
                        let spec = &actor.mech.spec;
                        let band = mercs_sim::craft_patrol::band_floor(
                            circle,
                            trace.y.first().copied().unwrap_or(y) + spec.rest_height.max(0.0),
                            spec.collision_radius,
                            &|x, z, ceiling| {
                                mercs_sim::craft_patrol::scenery_top_under(
                                    &runtime.scenery,
                                    &runtime.scenery_polygons,
                                    x,
                                    z,
                                    ceiling,
                                )
                            },
                        );
                        // A craft a path task holds over the ring (R18b).
                        let tasks = mercs_sim::craft_patrol::Scenery {
                            targets: &runtime.scenery,
                            polygons: &runtime.scenery_polygons,
                            tasks: &runtime.path_tasks,
                        };
                        let held = mercs_sim::craft_patrol::ring_points(circle)
                            .map(|(x, z)| mercs_sim::craft_patrol::held_top(&tasks, x, z))
                            .fold(f32::NEG_INFINITY, f32::max);
                        // Climbing out (R18b): where the climb from its field
                        // would first meet something, from the circle as it
                        // was before its first tick.
                        let met = if circle.rise > 0.0 {
                            // Where it stood when its patrol was first
                            // looked at: its start, or where the first step
                            // put it (R18d's fighters' start).
                            let (_, y0, _, h0) = starts[n];
                            let (x0, z0) = circle.placed;
                            let mut start = mercs_sim::craft_patrol::Circle::through(
                                x0,
                                z0,
                                h0,
                                circle.speed,
                                circle.full,
                            );
                            start.floor = circle.floor;
                            start.rise = circle.rise;
                            let size = spec.collision_radius;
                            let candidates =
                                mercs_sim::craft_patrol::climb_candidates(&start, y0, size, &tasks);
                            match mercs_sim::craft_patrol::climb_meets(
                                &start, y0, y0, size, &tasks, &candidates,
                            ) {
                                None => "; its climb out from its field passes clear".to_owned(),
                                Some(mercs_sim::craft_patrol::Meeting {
                                    tick,
                                    at: (x, z),
                                    height,
                                    collider: what,
                                }) => format!(
                                    "; its climb out from its field would meet {} at tick {tick}, ({x:.0}, {z:.0}) at {:.1} m",
                                    what.map_or_else(
                                        || "the floor plane".to_owned(),
                                        |i| {
                                            let t = &runtime.scenery[i];
                                            format!(
                                                "{} {i} ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0})",
                                                if t.polygons.is_some() { "surface" } else { "box" },
                                                t.min.x,
                                                t.min.y,
                                                t.min.z,
                                                t.max.x,
                                                t.max.y,
                                                t.max.z
                                            )
                                        }
                                    ),
                                    height / 100.0
                                ),
                            }
                        } else {
                            String::new()
                        };
                        trace.ring = Some(format!(
                            "{}; its band's floor {:.1} m{}{met}; it stands at {:.1} m, its size {:.1} m, its floor {}",
                            ring_report(runtime, circle),
                            band / 100.0,
                            if held.is_finite() {
                                format!("; a held craft over it, its top {:.1} m", held / 100.0)
                            } else {
                                String::new()
                            },
                            trace.y.first().copied().unwrap_or(y) / 100.0,
                            spec.collision_radius / 100.0,
                            if circle.floor.is_finite() {
                                format!("{:.1} m", circle.floor / 100.0)
                            } else {
                                "none".to_owned()
                            }
                        ));
                    }
                    _ => {}
                }
                if let Some(mercs_sim::craft_patrol::Patrol::Climbing(..)) =
                    runtime.craft_patrols.get(slot)
                {
                    trace.climbing += 1;
                    trace.climbed = Some(trace.climbed.map_or((y, y), |(a, _)| (a, y)));
                }
                // Climbing, straight up or out along its circle (R18b): how
                // far it stands over what is under it, every tick.
                let climbing = match runtime.craft_patrols.get(slot) {
                    Some(mercs_sim::craft_patrol::Patrol::Climbing(..)) => true,
                    Some(mercs_sim::craft_patrol::Patrol::Flying(circle))
                        if circle.floor.is_finite() =>
                    {
                        let below = y < circle.floor;
                        if below {
                            trace.climbing_out += 1;
                            trace.climbed_out =
                                Some(trace.climbed_out.map_or((y, y), |(a, _)| (a, y)));
                        } else {
                            trace.floor_at.get_or_insert(tick);
                        }
                        below
                    }
                    _ => false,
                };
                if climbing {
                    let p = actor.mech.position;
                    let under = mercs_sim::craft_patrol::scenery_top_under(
                        &runtime.scenery,
                        &runtime.scenery_polygons,
                        p.x,
                        p.z,
                        p.y,
                    );
                    let over = p.y - under;
                    if trace.climb_clearance.is_none_or(|(c, _)| over < c) {
                        trace.climb_clearance = Some((over, p.y));
                    }
                    let field = trace.y.first().copied().unwrap_or(p.y);
                    let size = actor.mech.spec.collision_radius;
                    if p.y - field >= size && over < size {
                        trace.climb_short += 1;
                    }
                    if over < 0.0 {
                        trace.climb_inside += 1;
                    }
                }
                // Climbing or circling while it waits (R18d): its root's
                // nearest approach to anything above the ground it lifted
                // from, every tick.
                if matches!(
                    runtime.craft_patrols.get(slot),
                    Some(
                        mercs_sim::craft_patrol::Patrol::Climbing(..)
                            | mercs_sim::craft_patrol::Patrol::Flying(_)
                    )
                ) && !actor.mech.destroyed
                {
                    let size = actor.mech.spec.collision_radius;
                    let field = trace.y.first().copied().unwrap_or(y);
                    trace.body_ticks += 1;
                    if let Some((collider, d)) = mercs_sim::fighter_start::body_nearest(
                        runtime,
                        actor.mech.position,
                        field + mercs_sim::fighter_start::UNDERFOOT,
                        3.0 * size,
                    ) {
                        if d < size {
                            trace.body_near += 1;
                        }
                        if trace.body_least.is_none_or(|(l, ..)| d < l) {
                            trace.body_least = Some((d, collider, tick));
                        }
                    }
                }
                if let Some(mercs_sim::craft_patrol::Patrol::Flying(circle)) =
                    runtime.craft_patrols.get(slot)
                {
                    trace.circling_from.get_or_insert(tick);
                    trace.circled_between = Some(
                        trace
                            .circled_between
                            .map_or((y, y), |(lo, hi)| (lo.min(y), hi.max(y))),
                    );
                    trace.circling += 1;
                    trace.circling_contacts += usize::from(actor.collision.consecutive > 0);
                    trace.circle_radius = circle.full;
                    if tick % TENTH == 0 {
                        // Over what lies under it: the scenery whose foot
                        // is no higher than the craft (R18; a cast from
                        // 600 m read big1's DropShip, held 500 m up, as a
                        // top over fighter 5).
                        let p = actor.mech.position;
                        let clear = p.y
                            - mercs_sim::craft_patrol::scenery_top_under(
                                &runtime.scenery,
                                &runtime.scenery_polygons,
                                p.x,
                                p.z,
                                p.y,
                            );
                        trace.circling_clearance =
                            Some(trace.circling_clearance.map_or(clear, |c| c.min(clear)));
                    }
                }
                let blocking = actor.avoidance.blocking;
                if blocking != trace.blocking {
                    if let Some(id) = blocking {
                        let kind = if id < mercs_sim::mission_runtime::SCENERY_TARGET_BASE {
                            "actor".to_owned()
                        } else {
                            let index =
                                (id - mercs_sim::mission_runtime::SCENERY_TARGET_BASE) as usize;
                            match runtime.scenery.get(index) {
                                Some(t)
                                    if runtime
                                        .relief
                                        .as_ref()
                                        .is_some_and(|r| r.is_relief(index)) =>
                                {
                                    format!("relief {index} top {:.0}", t.max.y)
                                }
                                Some(t) if t.polygons.is_some() => {
                                    format!("surface {index} top {:.0}", t.max.y)
                                }
                                Some(t) => format!("box {index} top {:.0}", t.max.y),
                                None => "unknown".to_owned(),
                            }
                        };
                        let p = actor.mech.position;
                        let mut ground = f32::NEG_INFINITY;
                        for i in -4..=4 {
                            for j in -4..=4 {
                                let (x, z) = (p.x + i as f32 * 5_000.0, p.z + j as f32 * 5_000.0);
                                ground = ground.max(runtime.support.height_below(x, z, 1.0e6));
                            }
                        }
                        trace.episodes.push((trace.y.len(), kind, p.y, ground));
                    }
                    trace.blocking = blocking;
                }
            }
            for (index, task) in runtime.path_tasks.iter().enumerate() {
                if let Some(pose) = task.motion.pose() {
                    task_y[index].push(pose.position[1]);
                }
            }
        }
        for trace in &traces {
            let alive = trace
                .destroyed
                .iter()
                .position(|d| *d)
                .unwrap_or(trace.y.len());
            let y = &trace.y[..alive];
            let (one, at1) = largest(y, 1, 0);
            let (frame, atf) = largest(y, FRAME, 0);
            let (tenth, att) = largest(y, TENTH, 0);
            let (later, atl) = largest(y, TENTH, 362);
            // Zips: changes of ZIP or more inside a tenth of a second, one
            // per run, with their cause.
            let mut zips = Vec::new();
            let mut t = TENTH;
            while t < y.len() {
                let d = y[t] - y[t - TENTH];
                if d.abs() >= ZIP {
                    let start = t - TENTH;
                    let cause = if trace.collided[start..=t].iter().any(|c| *c) {
                        "collision"
                    } else if trace.label.contains("class 8") {
                        "class 8 controller"
                    } else if trace.label.contains("class 2") {
                        "class 2 replacement"
                    } else {
                        "support"
                    };
                    zips.push(format!(
                        "{start}..{t} {d:+.0} ({cause}; throttle {:.3} -> {:.3}; state {} -> {})",
                        trace.throttle[start.saturating_sub(1)],
                        trace.throttle[t],
                        trace.state[start],
                        trace.state[t]
                    ));
                    *totals.entry(cause).or_default() += 1;
                    t += TENTH;
                } else {
                    t += 1;
                }
            }
            // The wait.
            let first = trace.xz[0];
            let moved = trace
                .xz
                .iter()
                .position(|(x, z)| (x - first.0).hypot(z - first.1) > MOVED);
            let mut states: BTreeMap<i16, usize> = BTreeMap::new();
            for s in &trace.state[..moved.unwrap_or(trace.state.len())] {
                *states.entry(*s).or_default() += 1;
            }
            println!(
                "{}: y {:.0}..{:.0}; one tick {one:+.0} at {at1}, one frame {frame:+.0} at {atf}, a tenth {tenth:+.0} at {att} (after 2 s {later:+.0} at {atl}); zips {}; waits {} ticks at ({:.0}, {:.0}, {:.0}) in states {states:?}{}",
                trace.label,
                y.iter().copied().fold(f32::INFINITY, f32::min),
                y.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                zips.len(),
                moved.map_or_else(|| format!("all {}", trace.xz.len()), |m| m.to_string()),
                first.0,
                y.get(moved.unwrap_or(0).min(y.len().saturating_sub(1)))
                    .copied()
                    .unwrap_or(0.0),
                first.1,
                if alive < trace.y.len() {
                    format!("; destroyed at {alive}")
                } else {
                    String::new()
                }
            );
            for zip in zips.iter().take(12) {
                println!("    zip {zip}");
            }
            // The weave: turn commands that change sign, a minute, while it
            // pursues (states 2 and 4 to 8), and its avoidance episodes.
            let pursuing: Vec<usize> = (1..trace.turn.len().min(alive))
                .filter(|&t| matches!(trace.state[t], 2 | 4..=8))
                .collect();
            let flips = pursuing
                .iter()
                .filter(|&&t| trace.turn[t] * trace.turn[t - 1] < 0.0)
                .count();
            if !pursuing.is_empty() {
                // How far its heading swings, a minute: every degree it turns
                // either way, against the net turn over the pursuit.
                let swing: f64 = pursuing
                    .iter()
                    .map(|&t| {
                        let d = (trace.heading[t] - trace.heading[t - 1] + 540.0).rem_euclid(360.0)
                            - 180.0;
                        f64::from(d.abs())
                    })
                    .sum();
                println!(
                    "    weave: {flips} turn reversals in {} pursuing ticks ({:.1} a minute); heading swung {:.0} degrees a minute; {} avoidance episodes; pursuing from {} to {}",
                    pursuing.len(),
                    flips as f64 * 10_860.0 / pursuing.len() as f64,
                    swing * 10_860.0 / pursuing.len() as f64,
                    trace.episodes.len(),
                    pursuing.first().copied().unwrap_or(0),
                    pursuing.last().copied().unwrap_or(0)
                );
            }
            let sent = trace
                .state
                .iter()
                .position(|s| !mercs_sim::craft_patrol::WAITING_STATES.contains(s));
            println!("    sent at {sent:?}");
            if let Some(ring) = &trace.ring {
                println!("    ring: {ring}");
            }
            if let Some((from, to)) = trace.climbed {
                println!(
                    "    climbed straight up {} ticks ({:.1} s), {:.1} m to {:.1} m",
                    trace.climbing,
                    trace.climbing as f64 / 181.0,
                    from / 100.0,
                    to / 100.0
                );
            }
            if let Some((from, to)) = trace.climbed_out {
                println!(
                    "    climbed out along its circle {} ticks ({:.1} s), {:.1} m to {:.1} m; at its floor from {}",
                    trace.climbing_out,
                    trace.climbing_out as f64 / 181.0,
                    from / 100.0,
                    to / 100.0,
                    trace.floor_at.map_or_else(
                        || "never".to_owned(),
                        |t| format!("tick {t} ({:.1} s)", t as f64 / 181.0)
                    )
                );
            }
            if let Some((over, at)) = trace.climb_clearance {
                println!(
                    "    climbing: lowest {:.1} m over the scenery under it (at {:.1} m); short of its size once it had climbed it on {}, inside something on {}",
                    over / 100.0,
                    at / 100.0,
                    trace.climb_short,
                    trace.climb_inside
                );
            }
            if trace.body_ticks > 0 {
                println!(
                    "    body: within its size of something above its field on {} of {} ticks climbing or circling; nearest {}",
                    trace.body_near,
                    trace.body_ticks,
                    trace.body_least.map_or_else(
                        || "nothing within three sizes".to_owned(),
                        |(d, i, t)| {
                            let Some(c) = runtime.scenery.get(i) else {
                                return format!(
                                    "{:.2} m from the relief ground at tick {t}",
                                    d / 100.0
                                );
                            };
                            format!(
                                "{:.2} m from {} {i} ({:.0}, {:.0}, {:.0})..({:.0}, {:.0}, {:.0}) at tick {t}",
                                d / 100.0,
                                if c.polygons.is_some() { "surface" } else { "box" },
                                c.min.x,
                                c.min.y,
                                c.min.z,
                                c.max.x,
                                c.max.y,
                                c.max.z
                            )
                        }
                    )
                );
            }
            if let Some((_, hi)) = trace.circled_between {
                // Its cruise: the first tick it stood within a metre of the
                // highest it circled at.
                if let Some(t) = trace.y.iter().position(|y| *y >= hi - 100.0) {
                    println!(
                        "    at its cruise ({:.1} m) from tick {t} ({:.1} s)",
                        hi / 100.0,
                        t as f64 / 181.0
                    );
                }
            }
            if let (Some(from), Some((lo, hi))) = (trace.circling_from, trace.circled_between) {
                println!(
                    "    circled from tick {from} ({:.1} s) between {:.1} m and {:.1} m",
                    from as f64 / 181.0,
                    lo / 100.0,
                    hi / 100.0
                );
            }
            if trace.circling > 0 {
                println!(
                    "    patrol: circled {} ticks ({:.0} s), meeting something on {}; radius {:.0} m, lowest {:.0} m over the scenery under it",
                    trace.circling,
                    trace.circling as f64 / 181.0,
                    trace.circling_contacts,
                    trace.circle_radius / 100.0,
                    trace.circling_clearance.unwrap_or(f32::NAN) / 100.0
                );
            }
            for (tick, kind, y, ground) in trace.episodes.iter().take(8) {
                println!(
                    "    avoid at {tick}: {kind}; the craft at {y:.0}, the highest ground within 200 m {ground:.0}"
                );
            }
        }
        for (index, y) in task_y.iter().enumerate() {
            let (one, at1) = largest(y, 1, 0);
            let (frame, atf) = largest(y, FRAME, 0);
            if frame.abs() >= ZIP {
                println!(
                    "{scene} path {index}: one tick {one:+.0} at {at1}, one frame {frame:+.0} at {atf}"
                );
                *totals.entry("path task").or_default() += 1;
            }
        }
    }
    println!("zips by cause: {totals:?}");
}

/// **The fighters' smoke leaves from behind their engines** (R18; the
/// owner's Q8 of stage 11). Both builds carry the model-local
/// `(0, 0, -1000)` through the model node's matrix (16-bit `0x10009214`,
/// 8-bit `0x10005D40`); this measures where that point lies on the model a
/// client draws, `AIRCRFTC` in world axes (its authored `X` negated,
/// `chassis_model::to_world_axes`), forward `+Z`: a profile along its
/// length (its span and its highest point in each tenth), its nose and its
/// tail, and where the rule before (`+1000` along the heading) and both
/// builds' (`-1000`) put the smoke.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_fighters_smoke_leaves_from_behind_their_engines() {
    let bytes = archive();
    let built = flight(&bytes, "big1scn1", stand_ins()).expect("big1scn1 assembles");
    let model = built
        .models
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("AIRCRFTC"))
        .map(|(_, model)| model)
        .expect("big1scn1 places AIRCRFTC");
    let corners: Vec<[f32; 3]> = model
        .triangles
        .iter()
        .flatten()
        .map(|v| [v.x, v.y, v.z])
        .collect();
    let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
        (lo.min(c[2]), hi.max(c[2]))
    });
    // `MERCS_R18_OBJ=<file>` writes the triangles as drawn (world axes,
    // forward +Z) for a picture.
    if let Ok(path) = std::env::var("MERCS_R18_OBJ") {
        let mut text = String::new();
        for c in &corners {
            text.push_str(&format!("v {} {} {}\n", c[0], c[1], c[2]));
        }
        for k in 0..model.triangles.len() {
            text.push_str(&format!("f {} {} {}\n", 3 * k + 1, 3 * k + 2, 3 * k + 3));
        }
        std::fs::write(&path, text).expect("the OBJ is written");
    }
    println!(
        "AIRCRFTC: {} triangles, {} parts {:?}; z {lo:.0} .. {hi:.0}",
        model.triangles.len(),
        model.parts,
        model.part_names
    );
    // Its span (x) and its highest and lowest point (y) in each tenth of
    // its length, nose (+Z) first.
    let tenth = (hi - lo) / 10.0;
    let mut slices = Vec::new();
    for k in (0..10).rev() {
        let (a, b) = (lo + k as f32 * tenth, lo + (k + 1) as f32 * tenth);
        let inside: Vec<&[f32; 3]> = corners.iter().filter(|c| c[2] >= a && c[2] <= b).collect();
        let span = inside.iter().map(|c| c[0].abs()).fold(0.0f32, f32::max);
        let top = inside.iter().map(|c| c[1]).fold(f32::MIN, f32::max);
        let bottom = inside.iter().map(|c| c[1]).fold(f32::MAX, f32::min);
        println!(
            "  z {a:6.0} .. {b:6.0}: {:4} corners, half-span {span:5.0}, y {bottom:5.0} .. {top:5.0}",
            inside.len()
        );
        slices.push((a, b, span, top));
    }
    // Its fins and its wings: the widest and the highest tenths.
    let widest = slices
        .iter()
        .max_by(|p, q| p.2.total_cmp(&q.2))
        .copied()
        .unwrap();
    let highest = slices
        .iter()
        .max_by(|p, q| p.3.total_cmp(&q.3))
        .copied()
        .unwrap();
    let middle = (lo + hi) / 2.0;
    println!(
        "  widest tenth z {:.0} .. {:.0}, highest tenth z {:.0} .. {:.0}; middle {middle:.0}",
        widest.0, widest.1, highest.0, highest.1
    );
    let (before, after) = (
        mercs_sim::craft_trail::CraftTrail::Nose.points().0,
        mercs_sim::craft_trail::CraftTrail::Engines.points().0,
    );
    println!(
        "  the smoke before at z {before:.0} (the model {:.0} to {:.0}), both builds' at z {after:.0}",
        lo, hi
    );
    // The model's tail (its fins, its highest tenth) is its -Z half, and
    // both builds' point lies there or behind it; the rule before put it in
    // the +Z half, at the nose or ahead of it.
    assert!(highest.1 <= middle + tenth, "the fins aft: {highest:?}");
    assert!(
        after < middle - tenth,
        "both builds' smoke aft of the middle"
    );
    assert!(before > middle + tenth, "the rule before's at the nose");
}
