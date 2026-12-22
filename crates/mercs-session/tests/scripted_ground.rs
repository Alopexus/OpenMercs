//! **A scripted ground vehicle rests on the relief** (`RULE` 114, ADR 0235;
//! the owner's checklist of 2026-12-06, of `bet2scn1`: "the armoured cars
//! are under the terrain relief, similar to other scripted vehicle paths in
//! other missions, we need to override this so that they always sit on top
//! of the terrain relief, not on the original ground-plane layer").
//!
//! - `bet2_cars_rest_on_the_relief`: bet2scn1's two armoured cars
//!   (`V_BCOP`, `BET2ARE2`/`BET2ARE3` key 1, path tasks) flown as a flight
//!   flies them under Enhanced, against the same flight with the path as
//!   authored (a Custom ruleset, the control) and under Classic.
//! - `scripted_paths_against_the_relief`: the census, every path task of the
//!   108 mission scenes flown alone as authored and under the rule.
//! - `bet2_cars_diagnostic`: one scene's actors and path tasks, stepped.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test scripted_ground -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::HashMap;

use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{PathGround, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::path_motion::PathRepairs;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it: the runtime, the world
/// and the report's actor chassis.
fn mission(
    bytes: &[u8],
    scene: &str,
    ruleset: Ruleset,
) -> (MissionRuntime, MissionWorld, Vec<String>) {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    let chassis = report.actor_chassis.clone();
    (runtime, world, chassis)
}

fn relief_at(runtime: &MissionRuntime, x: f64, z: f64) -> f32 {
    runtime
        .support
        .relief()
        .and_then(|relief| relief.height_at(x as f32, z as f32))
        .unwrap_or(0.0)
}

/// The node's place in the world now: the carried transform applied to the
/// node's baked origin.
fn node(runtime: &MissionRuntime, world: &MissionWorld, i: usize) -> [f64; 3] {
    let load = world.path_tasks[i].load;
    let origin = [load.rows[0][3], load.rows[1][3], load.rows[2][3]];
    runtime.path_tasks[i].carried.apply(origin)
}

/// Each placement's `POLY` name, by its resource (upper-cased) and its
/// authored instance key.
fn poly_names(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> HashMap<(String, i16), String> {
    let group = mercs_formats::prj_directory::parse_group(bytes, "POLY").expect("POLY");
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let mut out = HashMap::new();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolution) = &resource.resolution else {
            continue;
        };
        for placement in &resolution.placements {
            let record = &placement.record;
            let name = u16::try_from(record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
                .map_or_else(|| format!("#{}", record.geometry_id), |n| (*n).to_owned());
            out.insert(
                (
                    resource.name.to_ascii_uppercase(),
                    record.authored_instance_key,
                ),
                name,
            );
        }
    }
    out
}

/// One path task flown alone, as authored, against the relief.
#[derive(Debug, Default, Clone)]
struct Ride {
    samples: usize,
    /// Samples whose node is within the band of the floor plane.
    on_plane: usize,
    /// Of those, samples over a relief cell (not flat).
    over_relief: usize,
    /// Of those, samples where a surface other than the plane is in band
    /// under the node (a box's top, a sheet, a deck).
    on_structure: usize,
    /// Of those, samples with an archive surface over the node (a sheet's
    /// tunnel, a box): under cover.
    covered: usize,
    /// The deepest under the relief on the plane on a structure or under
    /// cover, cm.
    under_closed: f64,
    /// The deepest water over the relief under the node on the plane, cm.
    water: f64,
    /// The deepest the node is under the relief while on the plane, cm.
    under: f64,
    under_at: [f64; 3],
    under_tick: i32,
    /// The highest the node is over a relief basin while on the plane, cm.
    over: f64,
    over_at: [f64; 3],
    /// The deepest under the relief whatever its height, cm.
    under_any: f64,
    /// The node's lowest and highest authored height, cm.
    low: f64,
    high: f64,
    ticks: i32,
}

/// The band about the floor plane a node rides in, cm (1 m).
const PLANE_BAND: f64 = 100.0;

fn fly_alone(runtime: &MissionRuntime, world: &MissionWorld, i: usize, cap: i32) -> Ride {
    let mut task = runtime.path_tasks[i].clone();
    task.holds_clearance = false;
    let load = world.path_tasks[i].load;
    let origin = [load.rows[0][3], load.rows[1][3], load.rows[2][3]];
    let relief = runtime.support.relief();
    let start = runtime.tick;
    let mut ride = Ride {
        low: f64::INFINITY,
        high: f64::NEG_INFINITY,
        ..Ride::default()
    };
    let cycle: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
    let end = start + cycle.clamp(1, cap) + 181;
    for now in start..end {
        let _ = task.step(now, PathRepairs::Corrected);
        if task.unposed || (now - start) % 5 != 0 {
            if task.motion.ended() {
                ride.ticks = now - start;
                break;
            }
            continue;
        }
        let at = task.carried.apply(origin);
        ride.samples += 1;
        ride.low = ride.low.min(at[1]);
        ride.high = ride.high.max(at[1]);
        let r = relief.and_then(|r| r.height_at(at[0] as f32, at[2] as f32));
        let under = r.map_or(0.0, |r| f64::from(r) - at[1]);
        if under > ride.under_any {
            ride.under_any = under;
        }
        if at[1].abs() <= PLANE_BAND {
            ride.on_plane += 1;
            // The archive's own surfaces (no relief): one within the band
            // of the node is a deck it rides; one over it is cover.
            let mut open = true;
            let (x, z) = (at[0] as f32, at[2] as f32);
            let below = f64::from(
                world
                    .support
                    .height_below(x, z, (at[1] + PLANE_BAND) as f32),
            );
            if below != 0.0 && (below - at[1]).abs() <= PLANE_BAND {
                ride.on_structure += 1;
                open = false;
            }
            let top = f64::from(world.support.height_below(x, z, f32::MAX));
            if top > at[1] + PLANE_BAND {
                ride.covered += 1;
                open = false;
            }
            if r.is_some() {
                ride.over_relief += 1;
            }
            if !open {
                ride.under_closed = ride.under_closed.max(under);
            }
            if open && under > ride.under {
                ride.under = under;
                ride.under_at = at;
                ride.under_tick = now - start;
            }
            if open && -under > ride.over {
                ride.over = -under;
                ride.over_at = at;
            }
            if let Some(level) = relief.and_then(|r| r.water(x, z)) {
                let depth = f64::from(level - r.unwrap_or(0.0));
                ride.water = ride.water.max(depth);
            }
        }
        ride.ticks = now - start;
        if task.motion.ended() {
            break;
        }
    }
    ride
}

/// One path task flown alone under `RULE` 114 (`path_ground::settle`
/// after each step, as the runtime does).
#[derive(Debug, Default, Clone)]
struct Rested {
    samples: usize,
    /// Samples the rule rested.
    rested: usize,
    /// The greatest rise and the deepest descent, cm.
    lift_up: f64,
    lift_down: f64,
    /// The steepest tilt, degrees.
    tilt: f64,
    /// The greatest change of the node's height in one tick, cm.
    step: f64,
    /// Where, how far it went across the ground that tick, and whether the
    /// rule took or let go of it that tick.
    step_at: [f64; 3],
    step_run: f64,
    step_toggled: bool,
    /// Rested samples: the deepest the node is under the relief at it, and
    /// the highest over it, cm.
    under: f64,
    over: f64,
    /// Samples the rule did not rest whose node is not where the path put
    /// it (must be none).
    strays: usize,
}

fn fly_rested(runtime: &MissionRuntime, world: &MissionWorld, i: usize, cap: i32) -> Rested {
    let mut task = runtime.path_tasks[i].clone();
    task.holds_clearance = false;
    let load = world.path_tasks[i].load;
    let origin = [load.rows[0][3], load.rows[1][3], load.rows[2][3]];
    let relief = runtime.support.relief();
    let start = runtime.tick;
    let mut out = Rested::default();
    let cycle: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
    let end = start + cycle.clamp(1, cap) + 181;
    let mut last: Option<[f64; 3]> = None;
    let mut was_rested = false;
    for now in start..end {
        let moved = task.step(now, PathRepairs::Corrected);
        if moved {
            mercs_sim::path_ground::settle(&mut task, &runtime.support);
        }
        if task.unposed {
            continue;
        }
        let at = task.carried.apply(origin);
        if let Some(previous) = last {
            let rise = (at[1] - previous[1]).abs();
            if rise > out.step {
                out.step = rise;
                out.step_at = at;
                out.step_run = (at[0] - previous[0]).hypot(at[2] - previous[2]);
                out.step_toggled = was_rested != task.rest.is_some();
            }
        }
        last = Some(at);
        was_rested = task.rest.is_some();
        if (now - start) % 5 == 0 {
            out.samples += 1;
            let authored = task
                .motion
                .pose()
                .map(|pose| task.placed_point(pose.position));
            match task.rest {
                Some(rest) => {
                    out.rested += 1;
                    out.lift_up = out.lift_up.max(rest.lift);
                    out.lift_down = out.lift_down.min(rest.lift);
                    out.tilt = out
                        .tilt
                        .max(rest.normal[1].clamp(-1.0, 1.0).acos().to_degrees());
                    let r = relief
                        .and_then(|r| r.height_at(at[0] as f32, at[2] as f32))
                        .map_or(0.0, f64::from);
                    out.under = out.under.max(r - at[1]);
                    out.over = out.over.max(at[1] - r);
                }
                None => {
                    if authored.is_some_and(|p| (0..3).any(|k| (p[k] - at[k]).abs() > 0.01)) {
                        out.strays += 1;
                    }
                }
            }
        }
        if task.motion.ended() {
            break;
        }
    }
    out
}

/// **Every scripted path of the 108 mission scenes against the relief**
/// (the census before the rule): each path task flown alone as authored
/// from its start through one cycle (ten minutes at most), its node
/// measured against the relief under it. `CARS_CENSUS_OUT=<dir>` writes
/// `paths.tsv`; `CARS_SCENES=a,b` limits the scenes.
#[test]
#[ignore = "archive census"]
fn scripted_paths_against_the_relief() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    if let Ok(only) = std::env::var("CARS_SCENES") {
        let only: Vec<&str> = only.split(',').collect();
        scenes.retain(|s| only.contains(&s.as_str()));
    }
    let out = std::env::var("CARS_CENSUS_OUT").ok();
    let mut rows = Vec::new();
    let mut relief_scenes = 0;
    let mut tasks = 0;
    for scene in &scenes {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, scene);
        let names = poly_names(&bytes, &closure);
        let (runtime, world, _) = mission(&bytes, scene, Ruleset::ENHANCED);
        let has_relief = runtime.support.relief().is_some();
        relief_scenes += usize::from(has_relief);
        for (i, authored) in world.path_tasks.iter().enumerate() {
            tasks += 1;
            let task = &runtime.path_tasks[i];
            let flight = task
                .clearance
                .as_ref()
                .map_or_else(|| "?".to_owned(), |p| format!("{:?}", p.flight));
            let solid = task.colliders.iter().any(|c| !c.grounded);
            let load = authored.load;
            let node_y = load.rows[1][3];
            let floor = task
                .colliders
                .iter()
                .flat_map(|c| c.points.iter())
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min);
            let ride = fly_alone(&runtime, &world, i, 181 * 600);
            let held = fly_rested(&runtime, &world, i, 181 * 600);
            let name = names
                .get(&(authored.resource.clone(), authored.key))
                .cloned()
                .unwrap_or_default();
            let row = format!(
                "{scene}\t{}\t{}\t{name}\t{:?}\t{}\t{flight}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t({:.0},{:.2},{:.0})\t{}\t{:.2}\t({:.0},{:.0})\t{:.2}\t{:.2}\t{:.1}\t{}\t{}\t{:.2}\t{:.2}\t{:.1}\t{:.3}\t{:.2}\t{:.2}\t{}\t({:.0},{:.2},{:.0})\t{:.3}\t{}",
                authored.resource,
                authored.key,
                authored.mode,
                authored.points.len(),
                u8::from(solid),
                u8::from(has_relief),
                ride.low / 100.0,
                ride.high / 100.0,
                (floor - node_y) / 100.0,
                ride.samples,
                ride.on_plane,
                ride.over_relief,
                ride.on_structure,
                ride.covered,
                ride.under_closed / 100.0,
                ride.under / 100.0,
                ride.under_at[0] / 100.0,
                ride.under_at[1] / 100.0,
                ride.under_at[2] / 100.0,
                ride.under_tick,
                ride.over / 100.0,
                ride.over_at[0] / 100.0,
                ride.over_at[2] / 100.0,
                ride.under_any / 100.0,
                ride.water / 100.0,
                f64::from(ride.ticks) / 181.0,
                u8::from(mercs_sim::path_ground::drives(task)),
                held.rested,
                held.lift_up / 100.0,
                held.lift_down / 100.0,
                held.tilt,
                held.step / 100.0,
                held.under / 100.0,
                held.over / 100.0,
                held.strays,
                held.step_at[0] / 100.0,
                held.step_at[1] / 100.0,
                held.step_at[2] / 100.0,
                held.step_run / 100.0,
                held.step_toggled,
            );
            if !mercs_sim::path_ground::drives(task) || !has_relief {
                assert_eq!(held.rested, 0, "{row}");
            }
            assert_eq!(held.strays, 0, "{row}");
            // Rested, never under the relief, and no more than 5 m over it
            // (the mean of the slope's samples in a hollow).
            assert!(held.under <= 1.0 && held.over <= 500.0, "{row}");
            println!("CENSUS {row}");
            rows.push((ride.under, row));
        }
    }
    println!(
        "census: {} scenes, {relief_scenes} with relief, {tasks} path tasks",
        scenes.len()
    );
    // The MercNet maps beside the archive, laid under it as a net game lays
    // them: their path tasks, and how many drive.
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let rules = FlightRules::of(Ruleset::ENHANCED);
    let options = mercs_session::world_repair::options(&rules);
    for map_path in mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path)) {
        let map = mercs_assets::mwm::MercNetMap::read(&map_path).expect("the map");
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let closure = mercs_assets::mission_runtime::closure_of(&layered, &map.scene());
        let built = mercs_app::world::assemble_with(&bytes, &closure, options);
        let low = built
            .path_tasks
            .iter()
            .filter(|task| {
                task.colliders.iter().any(|c| !c.grounded)
                    && task.points.iter().all(|p| p.position[1] < 1_000.0)
            })
            .count();
        println!(
            "census: MercNet map {}: {} path tasks, {low} that would drive",
            map.scene(),
            built.path_tasks.len()
        );
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some(dir) = out {
        std::fs::create_dir_all(&dir).expect("dir");
        let mut text = String::from(
            "scene\tresource\tkey\tpoly\tmode\tpoints\tflight\tsolid\trelief\tlow_m\thigh_m\tfloor_below_node_m\tsamples\ton_plane\tover_relief\ton_structure\tcovered\tunder_closed_m\tunder_m\tunder_at\tunder_tick\tover_basin_m\tover_at\tunder_any_m\twater_m\tflown_s\tdrives\trested\tlift_up_m\tlift_down_m\ttilt_deg\tstep_m_per_tick\tunder_after_m\tover_after_m\tstrays\tstep_at\tstep_run_m\tstep_toggled\n",
        );
        for (_, row) in &rows {
            text.push_str(row);
            text.push('\n');
        }
        std::fs::write(format!("{dir}/paths.tsv"), text).expect("write");
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "archive diagnostic"]
fn bet2_cars_diagnostic() {
    let bytes = archive();
    let scene = std::env::var("CARS_SCENE").unwrap_or_else(|_| "bet2scn1".to_owned());
    let seconds: i32 = std::env::var("CARS_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let (mut runtime, world, chassis) = mission(&bytes, &scene, Ruleset::ENHANCED);
    println!(
        "{scene}: relief {}, {} actors, {} path tasks, actor_rest {:?}, actor_ground {:?}",
        runtime.support.relief().is_some(),
        runtime.ai.len(),
        runtime.path_tasks.len(),
        runtime.actor_rest,
        runtime.actor_ground,
    );
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let m = &actor.mech;
        let name = chassis.get(actor.actor_index).cloned().unwrap_or_default();
        let p = m.position;
        println!(
            "actor {slot} #{} {name} class {} group {} at ({:.1}, {:.2}, {:.1}) m, relief {:.2} m",
            actor.actor_index,
            m.spec.actor_class,
            actor.group,
            p.x / 100.0,
            p.y / 100.0,
            p.z / 100.0,
            relief_at(&runtime, f64::from(p.x), f64::from(p.z)) / 100.0,
        );
    }
    for (i, task) in world.path_tasks.iter().enumerate() {
        let moving = &runtime.path_tasks[i];
        let points: Vec<String> = moving
            .motion
            .points()
            .iter()
            .map(|p| {
                let w = moving.placed_point(p.position);
                format!(
                    "({:.0},{:.2},{:.0} r{:.2})",
                    w[0] / 100.0,
                    w[1] / 100.0,
                    w[2] / 100.0,
                    relief_at(&runtime, w[0], w[2]) / 100.0
                )
            })
            .collect();
        println!(
            "task {i} {}#{} {:?} rotate {} colliders {} points {}: {}",
            task.resource,
            task.key,
            task.mode,
            task.rotate,
            task.colliders.len(),
            task.points.len(),
            points.join(" ")
        );
    }
    // Step idle, and keep each task's node and each actor's height against
    // the relief under it.
    let ticks = 181 * seconds;
    let mut worst_task = vec![(0.0f64, 0i32, [0.0f64; 3]); world.path_tasks.len()];
    let mut worst_actor = vec![(0.0f64, 0i32, [0.0f32; 3]); runtime.ai.len()];
    for tick in 0..ticks {
        let _ = runtime.step(&MechInput::default());
        for (i, worst) in worst_task.iter_mut().enumerate() {
            let at = node(&runtime, &world, i);
            let under = f64::from(relief_at(&runtime, at[0], at[2])) - at[1];
            if under > worst.0 {
                *worst = (under, tick, at);
            }
            if tick % (181 * 10) == 0 {
                println!(
                    "t{tick} task {i} node ({:.1}, {:.2}, {:.1}) m relief {:.2} m lift {:.2}",
                    at[0] / 100.0,
                    at[1] / 100.0,
                    at[2] / 100.0,
                    relief_at(&runtime, at[0], at[2]) / 100.0,
                    runtime.path_tasks[i].lift / 100.0
                );
            }
        }
        for (slot, actor) in runtime.ai.iter().enumerate() {
            let p = actor.mech.position;
            let under = f64::from(relief_at(&runtime, f64::from(p.x), f64::from(p.z)) - p.y);
            if under > worst_actor[slot].0 {
                worst_actor[slot] = (under, tick, [p.x, p.y, p.z]);
            }
        }
    }
    for (i, (under, tick, at)) in worst_task.iter().enumerate() {
        println!(
            "WORST task {i} {}#{}: {:.2} m under the relief at tick {tick} ({:.0}, {:.2}, {:.0})",
            world.path_tasks[i].resource,
            world.path_tasks[i].key,
            under / 100.0,
            at[0] / 100.0,
            at[1] / 100.0,
            at[2] / 100.0
        );
    }
    for (slot, (under, tick, at)) in worst_actor.iter().enumerate() {
        let actor = &runtime.ai[slot];
        let name = chassis.get(actor.actor_index).cloned().unwrap_or_default();
        println!(
            "WORST actor {slot} {name} class {}: {:.2} m under the relief at tick {tick} ({:.0}, {:.2}, {:.0}), destroyed {}",
            actor.mech.spec.actor_class,
            under / 100.0,
            at[0] / 100.0,
            at[1] / 100.0,
            at[2] / 100.0,
            actor.mech.destroyed
        );
    }
}

/// Enhanced's rules but for `RULE` 114's column: the path as authored (a
/// Custom ruleset, the control).
fn authored() -> Ruleset {
    Ruleset {
        rules: Rules {
            path_ground: PathGround::Authored,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// How one car rode, sampled every 10 ticks.
#[derive(Debug, Default)]
struct Track {
    /// Samples over relief that is not flat.
    over_relief: usize,
    /// The deepest under the relief and the highest over it, cm.
    under: f64,
    over: f64,
    /// The steepest tilt of its up, degrees, and the largest gap between
    /// its up and the rule's normal.
    tilt: f64,
    misalign: f64,
    /// Where it was at each sample.
    plan: Vec<[f64; 3]>,
}

/// bet2scn1 flown idle for `seconds` under `ruleset`: each car's track.
///
/// **The AI's trigger is at the cursor here** (the rule before `RULE` 119, ADR
/// 0241). This test is about where a car rides (`RULE` 114): it compares each
/// car's course sample by sample between a flight on the relief and one on
/// the authored plane. The scene's AI attacks the cars; under `RULE` 119 its
/// pilot with a mode fires its whole group, a car is destroyed in the test's
/// 200 seconds, and it is destroyed a sample apart in the two flights (the
/// cars stand at different heights, so the shots land differently), where its
/// course then differs by the 0.25 m it travels in a sample (2026-12-07, the
/// session's archive suites on `b91c98351`; seen: the test passes with this
/// rule put back and fails with each of rules 118, 120 and 121 put back in
/// its place). The ride is what is tested, so the fight is held to what it
/// was, as the server's lock and shot-sounds tests hold it.
fn fly_bet2(bytes: &[u8], mut ruleset: Ruleset, seconds: i32) -> Vec<Track> {
    ruleset.rules.ai_group_fire = mercs_campaign::ruleset::AiGroupFire::Cursor;
    let (mut runtime, world, _) = mission(bytes, "bet2scn1", ruleset);
    let cars: Vec<usize> = (0..world.path_tasks.len())
        .filter(|&i| {
            let task = &world.path_tasks[i];
            (task.resource == "BET2ARE2" || task.resource == "BET2ARE3") && task.key == 1
        })
        .collect();
    assert_eq!(cars.len(), 2, "bet2's two cars");
    let mut tracks: Vec<Track> = cars.iter().map(|_| Track::default()).collect();
    for tick in 0..181 * seconds {
        let _ = runtime.step(&MechInput::default());
        if tick % 10 != 0 {
            continue;
        }
        for (track, &i) in tracks.iter_mut().zip(&cars) {
            let at = node(&runtime, &world, i);
            track.plan.push(at);
            let relief = runtime
                .support
                .relief()
                .and_then(|r| r.height_at(at[0] as f32, at[2] as f32));
            let Some(relief) = relief.map(f64::from) else {
                continue;
            };
            track.over_relief += 1;
            track.under = track.under.max(relief - at[1]);
            track.over = track.over.max(at[1] - relief);
            // The hull's up: its carried transform's second column.
            let task = &runtime.path_tasks[i];
            let up = [
                task.carried.rows[0][1],
                task.carried.rows[1][1],
                task.carried.rows[2][1],
            ];
            track.tilt = track.tilt.max(up[1].clamp(-1.0, 1.0).acos().to_degrees());
            if let Some(rest) = task.rest {
                let gap = (0..3)
                    .map(|k| (up[k] - rest.normal[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                track.misalign = track.misalign.max(gap);
            }
        }
    }
    tracks
}

/// **bet2scn1's armoured cars rest on the relief** under Enhanced (`RULE`
/// 114): flown idle for its first 200 s, which take them from their start
/// on the plane (relief flat) over the hill north of z 600 m, where the
/// path as authored runs them up to 19.35 m under it (131 s in). Under the
/// rule each car stands on the relief at every sample over it (never under
/// it, never more than 1 m over it), turned to its slope; its course
/// across the ground and its timing are the authored path's to the
/// millimetre. Under Classic there is no relief, and the rule turned on
/// there changes nothing.
#[test]
#[ignore = "archive test"]
fn bet2_cars_rest_on_the_relief() {
    let bytes = archive();
    let seconds = 200;
    let rested = fly_bet2(&bytes, Ruleset::ENHANCED, seconds);
    let control = fly_bet2(&bytes, authored(), seconds);
    let classic = fly_bet2(&bytes, Ruleset::CLASSIC, seconds);
    let classic_on = fly_bet2(
        &bytes,
        Ruleset {
            rules: Rules {
                path_ground: PathGround::OnRelief,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        },
        seconds,
    );
    for (car, (((on, off), classic), classic_on)) in rested
        .iter()
        .zip(&control)
        .zip(&classic)
        .zip(&classic_on)
        .enumerate()
    {
        println!(
            "car {car}: AUTHORED {} samples over the relief, {:.2} m under it at worst, {:.2} m over; \
             RESTED {} samples, {:.2} m under at worst, {:.2} m over, tilt up to {:.1} deg, \
             up against the rule's normal within {:.6}; CLASSIC {} samples over a relief",
            off.over_relief,
            off.under / 100.0,
            off.over / 100.0,
            on.over_relief,
            on.under / 100.0,
            on.over / 100.0,
            on.tilt,
            on.misalign,
            classic.over_relief,
        );
        // Before: under the hill, and over the start's flat ground first.
        assert!(off.over_relief > 100, "{off:?}");
        assert!(
            off.under > 1_500.0,
            "authored under the relief: {}",
            off.under
        );
        // After: on it.
        assert_eq!(on.over_relief, off.over_relief);
        assert!(on.under <= 1.0, "rested under the relief: {}", on.under);
        assert!(on.over <= 100.0, "rested over the relief: {}", on.over);
        assert!(on.tilt > 2.0, "turned to the slope: {}", on.tilt);
        assert!(on.misalign < 1e-6, "{}", on.misalign);
        assert!(off.tilt < 1e-6, "the authored path is level: {}", off.tilt);
        // The course across the ground is the path's.
        assert_eq!(on.plan.len(), off.plan.len());
        for (a, b) in on.plan.iter().zip(&off.plan) {
            assert!(
                (a[0] - b[0]).abs() < 0.1 && (a[2] - b[2]).abs() < 0.1,
                "{a:?} {b:?}"
            );
        }
        // Classic: no relief, so the rule, turned on there, moves nothing.
        assert_eq!(classic.over_relief, 0);
        assert_eq!(classic.plan, classic_on.plan);
        assert!(classic.plan.iter().all(|p| p[1] == 0.0));
    }
}

/// **Relief recipe 12 lays a driving route's corridor where the trucks
/// drive** (the owner's "Yes" to the mirrored corridor, checklists 3 and 4;
/// a lever, `MERCS_RELIEF_RECIPE=12`, never the current recipe). Recipe 11
/// lays every path task's corridor at its authored points, z as authored,
/// the mirror of the driven points (`MovingPlacement::placed_point`); under
/// recipe 12 each task that drives (`path_ground::drives`) and whose route
/// has length is laid at the driven points, a flying route and a
/// stationary task as recipe 11 lays them.
///
/// - `med1scn1`'s six trucks: under 11 the masks' routes are recipe 11's
///   as they were and stand off the driven points, and the trucks ride the
///   cliffs (the diagnosis: 55.3 degrees at worst); under 12 every route is
///   at the driven points and every truck rides level ground, tilt and lift
///   near 0.
/// - `lut2scn1` (flying routes) and `tra2scn1` (driving tasks with no
///   length): recipe 12 lays nothing differently.
#[test]
#[ignore = "archive test"]
fn recipe_12_lays_the_corridor_where_the_trucks_drive() {
    use mercs_app::relief_install::Recipe;
    use mercs_app::relief_masks::{mask_inputs, mask_inputs_under};
    let bytes = archive();
    let cap = 181 * 600;
    let driven = |runtime: &MissionRuntime, i: usize| -> Vec<[f64; 2]> {
        let task = &runtime.path_tasks[i];
        task.motion
            .points()
            .iter()
            .map(|p| {
                let [x, _, z] = task.placed_point(p.position);
                [x, z]
            })
            .collect()
    };
    // The worst of each truck's ride: tilt (deg), |lift| and the node off
    // the relief under it (cm), every fifth tick of one cycle.
    let ride = |runtime: &MissionRuntime, world: &MissionWorld, i: usize| -> (f64, f64, f64) {
        let rested = fly_rested(runtime, world, i, cap);
        let mut task = runtime.path_tasks[i].clone();
        task.holds_clearance = false;
        let load = world.path_tasks[i].load;
        let origin = [load.rows[0][3], load.rows[1][3], load.rows[2][3]];
        let cycle: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
        let mut off = 0.0f64;
        for now in runtime.tick..runtime.tick + cycle.clamp(1, cap) + 181 {
            if task.step(now, PathRepairs::Corrected) {
                mercs_sim::path_ground::settle(&mut task, &runtime.support);
            }
            if !task.unposed && (now - runtime.tick) % 5 == 0 {
                let at = task.carried.apply(origin);
                off = off.max((f64::from(relief_at(runtime, at[0], at[2])) - at[1]).abs());
            }
            if task.motion.ended() {
                break;
            }
        }
        (rested.tilt, rested.lift_up.max(-rested.lift_down), off)
    };
    let flown = |recipe: Recipe, scene: &str| {
        mercs_session::relief_recipe::pin(Some(recipe));
        let flown = mission(&bytes, scene, Ruleset::ENHANCED);
        mercs_session::relief_recipe::pin(None);
        flown
    };

    // med1scn1 under recipe 11, as it flies today.
    let (runtime, world, _) = flown(Recipe::V11, "med1scn1");
    let driving: Vec<usize> = (0..runtime.path_tasks.len())
        .filter(|&i| mercs_sim::path_ground::drives(&runtime.path_tasks[i]))
        .collect();
    assert_eq!(driving.len(), 6, "med1scn1's six trucks drive");
    let eleven = mask_inputs_under(&world, &runtime, Recipe::V11);
    assert_eq!(
        eleven,
        mask_inputs(&world, &runtime),
        "recipe 11 lays as it lay"
    );
    assert!(eleven.driven_routes.is_empty());
    let mut worst = 0.0f64;
    for &i in &driving {
        let points = driven(&runtime, i);
        let apart = eleven.inputs.routes[i]
            .iter()
            .zip(&points)
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .fold(0.0, f64::max);
        let (tilt, lift, off) = ride(&runtime, &world, i);
        println!(
            "med1scn1 recipe 11: task {i}: laid up to {:.0} m off the driven points; tilt {tilt:.1} deg, lift {:.2} m, node off the relief {:.2} m",
            apart / 100.0,
            lift / 100.0,
            off / 100.0
        );
        assert!(
            apart > 10_000.0,
            "laid mirrored, 100 m and more off: {apart}"
        );
        worst = worst.max(tilt);
    }
    assert!(
        worst > 30.0,
        "the trucks ride the cliffs under recipe 11: {worst}"
    );

    // med1scn1 under recipe 12: the corridor at the driven points, level.
    let (runtime, world, _) = flown(Recipe::V12, "med1scn1");
    let twelve = mask_inputs_under(&world, &runtime, Recipe::V12);
    assert_eq!(twelve.driven_routes, driving);
    for &i in &driving {
        assert_eq!(twelve.inputs.routes[i], driven(&runtime, i));
        let (tilt, lift, off) = ride(&runtime, &world, i);
        println!(
            "med1scn1 recipe 12: task {i}: tilt {tilt:.2} deg, lift {:.3} m, node off the relief {:.3} m",
            lift / 100.0,
            off / 100.0
        );
        assert!(tilt < 0.5, "level: {tilt}");
        assert!(lift < 5.0, "no lift: {lift}");
        assert!(off < 5.0, "on the ground: {off}");
    }
    // Everything but the routes as recipe 11 lays it.
    assert_eq!(
        mercs_terrain::MaskInputs {
            routes: Vec::new(),
            ..twelve.inputs
        },
        mercs_terrain::MaskInputs {
            routes: Vec::new(),
            ..eleven.inputs
        }
    );

    // A flying route's strip and a stationary driver's stay as laid.
    for scene in ["lut2scn1", "tra2scn1"] {
        let (runtime, world, _) = flown(Recipe::V12, scene);
        let twelve = mask_inputs_under(&world, &runtime, Recipe::V12);
        println!(
            "{scene} recipe 12: {} task(s), {} drive, {} laid at the driven points",
            runtime.path_tasks.len(),
            (0..runtime.path_tasks.len())
                .filter(|&i| mercs_sim::path_ground::drives(&runtime.path_tasks[i]))
                .count(),
            twelve.driven_routes.len()
        );
        assert!(twelve.driven_routes.is_empty(), "{scene}");
        assert_eq!(twelve, mask_inputs(&world, &runtime), "{scene}");
    }
}
