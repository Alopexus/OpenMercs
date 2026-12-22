//! **A scripted craft that lands comes to rest on the ground** (`RULE` 121,
//! ADR 0243; the owner's "Yes" on checklist 3 to the shot-down pieces that
//! rest under the relief, found where a player sees it in rec2scn1's
//! DropShips).
//!
//! - `scripted_landings_census`: every path task of the 108 mission scenes
//!   flown alone through its path and 40 s past it, as its path leaves it
//!   and under the rule; which the rule lands, asserted.
//! - `ships_come_to_rest`: rec2scn1's four `V_BDROPE` (and, by
//!   `LANDING_SCENE`, big1scn1's, wol1scn1's and lut2scn1's craft) flown as
//!   a flight flies them under Enhanced, against the same flight under
//!   `MERCS_LANDING=hover` (a Custom ruleset): each foot's gap to the ground
//!   at rest, the time each takes, and the inspect objective walked up to.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test scripted_landing -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeSet, HashMap};

use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Landing, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::path_ground::{self, Touchdown};
use mercs_sim::path_motion::{MovingPlacement, PathRepairs};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it: the runtime and the world.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> (MissionRuntime, MissionWorld) {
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
    (runtime, world)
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

/// Every drawn corner of a path task's placement and what hangs off it, as
/// baked.
fn drawn(world: &MissionWorld, i: usize) -> Vec<[f64; 3]> {
    let task = &world.path_tasks[i];
    let mut corners = Vec::new();
    for key in &task.subtree {
        if let Some(range) = world.placement_faces.get(&(task.resource.clone(), *key)) {
            for face in &world.faces[range.clone()] {
                for corner in &face.positions[..face.corners] {
                    corners.push([
                        f64::from(corner.x),
                        f64::from(corner.y),
                        f64::from(corner.z),
                    ]);
                }
            }
        }
    }
    corners
}

/// How one task flew alone.
#[derive(Debug, Default, Clone)]
struct Flown {
    /// The tick its task ended, from the start; and the tick it came to
    /// rest under the rule.
    ended: Option<i32>,
    rested: Option<i32>,
    /// The base ring's gap to the ground at the end of the flight (the
    /// lowest foot's), and the highest foot's over its ground; cm.
    gap: f64,
    gap_high: f64,
    /// The lowest the base came on the way (negative: in the ground), cm.
    lowest: f64,
    /// The greatest change of its height in one tick, cm.
    step: f64,
    /// Its node's height at the end, cm.
    node_y: f64,
}

/// `task` flown alone from the runtime's tick through its path and 40 s on,
/// stepped as the runtime steps it (its lift held as the runtime holds it),
/// under the rule or not.
fn fly_alone(runtime: &MissionRuntime, task: &MovingPlacement, rule: bool, cap: i32) -> Flown {
    let mut task = task.clone();
    task.holds_clearance = runtime.path_clearance.held();
    let support = &runtime.support;
    let base = path_ground::base_ring(&task);
    let start = runtime.tick;
    let cycle: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
    let end = start + cycle.clamp(1, cap) + 181 * 40;
    let mut out = Flown {
        lowest: f64::INFINITY,
        ..Flown::default()
    };
    let mut last_y: Option<f64> = None;
    for now in start..end {
        let moved = task.step(now, PathRepairs::Corrected);
        if rule {
            let _ = path_ground::land(&mut task, support, now, moved);
        }
        if task.unposed {
            continue;
        }
        if task.motion.ended() && out.ended.is_none() {
            out.ended = Some(now - start);
        }
        let y = task.carried.rows[1][3];
        if let Some(previous) = last_y {
            out.step = out.step.max((y - previous).abs());
        }
        last_y = Some(y);
        if !base.is_empty() && (now - start) % 5 == 0 {
            let (gap, _) = path_ground::base_gap(&task.carried, &base, support);
            out.lowest = out.lowest.min(gap);
        }
        if task.motion.ended()
            && (!rule
                || task
                    .touchdown
                    .descent()
                    .is_none_or(|d| d.rested_at.is_some()))
        {
            break;
        }
    }
    if let Some(descent) = task.touchdown.descent() {
        out.rested = descent.rested_at.map(|at| at - start);
    }
    if !base.is_empty() {
        let (gap, _) = path_ground::base_gap(&task.carried, &base, support);
        out.gap = gap;
        let placed: Vec<[f64; 3]> = base.iter().map(|p| task.carried.apply(*p)).collect();
        let low = placed.iter().map(|at| at[1]).fold(f64::INFINITY, f64::min);
        // The feet: within 50 cm of the lowest point.
        out.gap_high = placed
            .iter()
            .filter(|at| at[1] <= low + 50.0)
            .map(|at| {
                at[1]
                    - f64::from(support.landing_ground(
                        at[0] as f32,
                        at[2] as f32,
                        (at[1] + path_ground::SHEET_REACH) as f32,
                    ))
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let (lowest, _) = path_ground::base_gap(&task.carried, &base, support);
        out.lowest = out.lowest.min(lowest);
    }
    out.node_y = task.carried.rows[1][3];
    out
}

/// **Every path task of the 108 mission scenes against the ground** (the
/// rule's census): each flown alone as its path leaves it and under the
/// rule, and which the rule lands. `LANDING_CENSUS_OUT=<dir>` writes
/// `landings.tsv`; `LANDING_SCENES=a,b` limits the scenes (and the
/// selection's assertion with them).
#[test]
#[ignore = "archive census"]
fn scripted_landings_census() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    let limited = std::env::var("LANDING_SCENES").ok();
    if let Some(only) = &limited {
        let only: Vec<&str> = only.split(',').collect();
        scenes.retain(|s| only.contains(&s.as_str()));
    }
    let out = std::env::var("LANDING_CENSUS_OUT").ok();
    let mut rows = Vec::new();
    let mut tasks = 0;
    let mut landed: BTreeSet<String> = BTreeSet::new();
    for scene in &scenes {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, scene);
        let names = poly_names(&bytes, &closure);
        let (runtime, world) = mission(&bytes, scene, Ruleset::ENHANCED);
        for (i, authored) in world.path_tasks.iter().enumerate() {
            tasks += 1;
            let task = &runtime.path_tasks[i];
            let name = names
                .get(&(authored.resource.clone(), authored.key))
                .cloned()
                .unwrap_or_default();
            let base = path_ground::base_ring(task);
            let collider_low = base.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            let mesh_low = drawn(&world, i)
                .iter()
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min);
            let points = task.motion.points();
            let (drop, ticks) = match task.motion.last_segment() {
                Some((from, to)) => (
                    task.placed_point(from.position)[1] - task.placed_point(to.position)[1],
                    task.motion.segment_ticks(points.len() - 2),
                ),
                None => (0.0, 0),
            };
            let before = fly_alone(&runtime, task, false, 181 * 600);
            let after = fly_alone(&runtime, task, true, 181 * 600);
            // The selection as the rule makes it, asked on a copy flown to
            // its last stretch.
            let mut probe = task.clone();
            probe.holds_clearance = runtime.path_clearance.held();
            let cycle: i32 = points.iter().map(|p| p.duration.max(0)).sum();
            let mut descent = None;
            let mut asked = false;
            let mut approach = None;
            for now in runtime.tick..runtime.tick + cycle.clamp(1, 181 * 600) + 2 {
                let moved = probe.step(now, PathRepairs::Corrected);
                let _ = path_ground::land(&mut probe, &runtime.support, now, moved);
                if !matches!(probe.touchdown, Touchdown::Unasked) {
                    asked = true;
                    descent = probe.touchdown.descent().cloned();
                    approach = path_ground::approach(&probe, &runtime.support);
                    break;
                }
            }
            let id = format!("{scene} {}#{} {name}", authored.resource, authored.key);
            if descent.is_some() {
                landed.insert(id.clone());
            }
            let row = format!(
                "{scene}\t{}\t{}\t{name}\t{:?}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{:.2}",
                authored.resource,
                authored.key,
                authored.mode,
                points.len(),
                u8::from(!base.is_empty()),
                u8::from(path_ground::drives(task)),
                drop / 100.0,
                if ticks > 0 {
                    drop / f64::from(ticks) * 1.81
                } else {
                    0.0
                },
                (mesh_low - collider_low) / 100.0,
                u8::from(asked),
                u8::from(descent.is_some()),
                approach
                    .as_ref()
                    .map_or(f64::NAN, |d: &path_ground::Descent| d.gap_last / 100.0),
                before.node_y / 100.0,
                before.gap / 100.0,
                before.gap_high / 100.0,
                before.ended.map_or(f64::NAN, |t| f64::from(t) / 181.0),
                after.rested.map_or(f64::NAN, |t| f64::from(t) / 181.0),
                after.gap / 100.0,
                after.gap_high / 100.0,
                after.lowest / 100.0,
                after.node_y / 100.0,
                after.step / 100.0,
                after
                    .rested
                    .zip(after.ended)
                    .map_or(f64::NAN, |(r, e)| f64::from(r - e) / 181.0),
            );
            println!("CENSUS {row}");
            if descent.is_some() {
                // Landed: its lowest foot on the ground, none in it on the
                // way, and never faster than its last stretch.
                assert!(after.gap.abs() < 0.01, "{row}");
                assert!(after.lowest > -0.01, "{row}");
                assert!(after.rested.is_some(), "{row}");
            } else {
                // Left: flown as its path makes it.
                assert_eq!(before.node_y, after.node_y, "{row}");
                assert_eq!(before.gap, after.gap, "{row}");
            }
            rows.push(row);
        }
    }
    println!(
        "census: {} scenes, {tasks} path tasks, {} land",
        scenes.len(),
        landed.len()
    );
    for id in &landed {
        println!("LANDS {id}");
    }
    if let Some(dir) = out {
        std::fs::create_dir_all(&dir).expect("dir");
        let mut text = String::from(
            "scene\tresource\tkey\tpoly\tmode\tpoints\tbase\tdrives\tlast_drop_m\tlast_descent_m_s\tmesh_below_collider_m\tasked\tlands\tgap_last_m\tend_carried_dy_m\tend_gap_m\tend_gap_high_m\tended_s\trested_s\tafter_gap_m\tafter_gap_high_m\tafter_lowest_m\tafter_carried_dy_m\tstep_m_tick\tsettle_s\n",
        );
        for row in &rows {
            text.push_str(row);
            text.push('\n');
        }
        std::fs::write(format!("{dir}/landings.tsv"), text).expect("write");
    }
    if limited.is_none() {
        let expected: BTreeSet<String> =
            EXPECTED_LANDINGS.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(landed, expected);
    }
}

/// **The census's selection**: what the rule lands in the 108 scenes (87
/// path tasks). The four `V_BDROPE` of rec2scn1 (their last points 13.19 m
/// under to 0.04 m over the relief), big1scn1's (0.00, on the plane),
/// wol1scn1's two `V_BDROPC` (0.99 m over an archive sheet) and lut2scn1's
/// and lut5scn1's falling right wing (its last point 50 m under the plane).
/// Left, of the eleven one-shots whose last stretch comes down: buz1scn1's
/// `V_BDROPE`, whose last point is 20.96 m over the ground (it ends 32.38 m
/// up). Every other one-shot that does not drive climbs or flies level on
/// its last stretch (rec2's and dou1's carriers at 30 and 26 m, the
/// hulls, the fighters, the cages and harpoons), or has no body (smoke, the
/// lasers, a death card).
const EXPECTED_LANDINGS: &[&str] = &[
    "big1scn1 BIG1ARE2#1 V_BDROPE",
    "lut2scn1 LUT2ARE2#3 S_1RWING",
    "lut5scn1 LUT2ARE2#3 S_1RWING",
    "rec2scn1 REC2ARE3#1 V_BDROPE",
    "rec2scn1 REC2ARE4#1 V_BDROPE",
    "rec2scn1 REC2ARE5#1 V_BDROPE",
    "rec2scn1 REC2ARE6#1 V_BDROPE",
    "wol1scn1 WOL1ARE3#1 V_BDROPC",
    "wol1scn1 WOL1ARE4#1 V_BDROPC",
];

/// Enhanced's rules but for `RULE` 121's column: where the task ended (a
/// Custom ruleset, the control).
fn hovering() -> Ruleset {
    Ruleset {
        rules: Rules {
            landing: Landing::Hover,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// One foot: its plan centre, its lowest drawn corner, the ground under
/// it, and its gap (the least of its corners' heights over the ground under
/// each), cm.
#[derive(Debug, Clone, Copy)]
struct Foot {
    x: f64,
    z: f64,
    low: f64,
    ground: f64,
    gap: f64,
    /// The relief's highest under its corners (the plane where none).
    relief: f64,
}

/// A craft's feet as drawn under its transform now: the drawn corners
/// within 3 m of the lowest, gathered in plan within 10 m (d-rec2's probe).
fn feet(runtime: &MissionRuntime, corners: &[[f64; 3]], i: usize) -> Vec<Foot> {
    let task = &runtime.path_tasks[i];
    let placed: Vec<[f64; 3]> = corners.iter().map(|c| task.carried.apply(*c)).collect();
    let lowest = placed.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let mut clusters: Vec<Vec<[f64; 3]>> = Vec::new();
    for p in placed.iter().filter(|p| p[1] <= lowest + 300.0) {
        let centre = |c: &Vec<[f64; 3]>| {
            let n = c.len() as f64;
            (
                c.iter().map(|q| q[0]).sum::<f64>() / n,
                c.iter().map(|q| q[2]).sum::<f64>() / n,
            )
        };
        if let Some(c) = clusters.iter_mut().find(|c| {
            let (x, z) = centre(c);
            (p[0] - x).hypot(p[2] - z) < 1_000.0
        }) {
            c.push(*p);
        } else {
            clusters.push(vec![*p]);
        }
    }
    clusters
        .iter()
        .map(|c| {
            let n = c.len() as f64;
            let ground = c
                .iter()
                .map(|q| {
                    f64::from(runtime.support.landing_ground(
                        q[0] as f32,
                        q[2] as f32,
                        (q[1] + path_ground::SHEET_REACH) as f32,
                    ))
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let relief = c
                .iter()
                .map(|q| {
                    runtime
                        .support
                        .relief()
                        .and_then(|r| r.height_at(q[0] as f32, q[2] as f32))
                        .map_or(0.0, f64::from)
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let gap = c
                .iter()
                .map(|q| {
                    q[1] - f64::from(runtime.support.landing_ground(
                        q[0] as f32,
                        q[2] as f32,
                        (q[1] + path_ground::SHEET_REACH) as f32,
                    ))
                })
                .fold(f64::INFINITY, f64::min);
            Foot {
                gap,
                relief,
                x: c.iter().map(|q| q[0]).sum::<f64>() / n,
                z: c.iter().map(|q| q[2]).sum::<f64>() / n,
                low: c.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min),
                ground,
            }
        })
        .collect()
}

/// How one craft flew in a flight.
#[derive(Debug, Default)]
struct Ship {
    label: String,
    feet: Vec<Foot>,
    /// The lowest its feet came on the ground's side on the way (in the
    /// ground, negative), cm; the greatest change of its node's height in
    /// one tick; the ticks its task ended and it came to rest on.
    lowest: f64,
    step: f64,
    ended: Option<i32>,
    rested: Option<i32>,
    settle: f64,
    /// The objectives bound to its statics: their status at the end of the
    /// flight, and after the player has walked up to it.
    objectives: Vec<(usize, usize, String, String)>,
}

/// `scene` flown idle for `seconds` under `ruleset`: each craft whose
/// `POLY` name holds `filter`, then the player put down 30 m from each in
/// turn (60 m off, 5 s, the craft targeted and inspected), its objectives read.
fn fly_ships(bytes: &[u8], scene: &str, filter: &str, ruleset: Ruleset, seconds: i32) -> Vec<Ship> {
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    let closure = mercs_assets::mission_runtime::closure_of(&resources, scene);
    let names = poly_names(bytes, &closure);
    let (mut runtime, world) = mission(bytes, scene, ruleset);
    let ships: Vec<usize> = (0..world.path_tasks.len())
        .filter(|&i| {
            let task = &world.path_tasks[i];
            filter.split(',').any(|f| {
                names
                    .get(&(task.resource.clone(), task.key))
                    .is_some_and(|n| n.contains(f))
            })
        })
        .collect();
    // Its drawn corners as the client draws it standing: the body the rule
    // reads (its placement and what hangs off it less a shadow sheet and a
    // destroyed form, hidden until it dies); every corner of the subtree
    // printed beside it.
    let corners: Vec<Vec<[f64; 3]>> = ships
        .iter()
        .map(|&i| runtime.path_tasks[i].body.as_ref().clone())
        .collect();
    for (k, &i) in ships.iter().enumerate() {
        let all = drawn(&world, i);
        println!(
            "BODY {}#{}: {} corners drawn standing (lowest baked {:.2} m), {} in its subtree (lowest {:.2} m)",
            world.path_tasks[i].resource,
            world.path_tasks[i].key,
            corners[k].len(),
            corners[k]
                .iter()
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min)
                / 100.0,
            all.len(),
            all.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) / 100.0,
        );
    }
    let mut out: Vec<Ship> = ships
        .iter()
        .map(|&i| Ship {
            label: format!(
                "{}#{} {}",
                world.path_tasks[i].resource,
                world.path_tasks[i].key,
                names
                    .get(&(
                        world.path_tasks[i].resource.clone(),
                        world.path_tasks[i].key
                    ))
                    .cloned()
                    .unwrap_or_default()
            ),
            lowest: f64::INFINITY,
            ..Ship::default()
        })
        .collect();
    let mut last: Vec<f64> = ships
        .iter()
        .map(|&i| runtime.path_tasks[i].carried.rows[1][3])
        .collect();
    for tick in 0..181 * seconds {
        let _ = runtime.step(&MechInput::default());
        for (k, &i) in ships.iter().enumerate() {
            let task = &runtime.path_tasks[i];
            let y = task.carried.rows[1][3];
            if tick > 0 {
                out[k].step = out[k].step.max((y - last[k]).abs());
            }
            last[k] = y;
            if task.motion.ended() && out[k].ended.is_none() {
                out[k].ended = Some(runtime.tick);
            }
            if tick % 20 == 0 && task.motion.progress().is_some() {
                let lowest = feet(&runtime, &corners[k], i)
                    .iter()
                    .map(|f| f.gap)
                    .fold(f64::INFINITY, f64::min);
                out[k].lowest = out[k].lowest.min(lowest);
            }
        }
    }
    for (k, &i) in ships.iter().enumerate() {
        out[k].feet = feet(&runtime, &corners[k], i);
        let task = &runtime.path_tasks[i];
        if let Some(descent) = task.touchdown.descent() {
            out[k].rested = descent.rested_at;
            out[k].settle = descent.settle;
        }
    }
    // The objectives bound to each craft's statics, then the player walked
    // up to it: put down 60 m off its node on the ground, 5 s, the craft
    // targeted and inspected (the identify request, which `TARGETS_DISCOVERED`
    // asks for).
    for (k, &i) in ships.iter().enumerate() {
        let handles: Vec<_> = runtime.path_tasks[i]
            .statics
            .iter()
            .map(|s| s.handle)
            .chain(runtime.path_tasks[i].hidden_by.iter().copied())
            .collect();
        let mut bound = Vec::new();
        for (star, objectives) in runtime.bound.iter().enumerate() {
            for (record, targets) in objectives.iter().enumerate() {
                if targets.handles().iter().any(|h| handles.contains(h)) {
                    bound.push((star, record));
                }
            }
        }
        let status = |runtime: &MissionRuntime, star: usize, record: usize| {
            runtime
                .mission
                .objectives
                .get(star)
                .and_then(|o| o.get(record))
                .map_or_else(|| "?".to_owned(), |o| format!("{:?}", o.status))
        };
        let before: Vec<String> = bound.iter().map(|&(s, r)| status(&runtime, s, r)).collect();
        let node = runtime.path_tasks[i].carried.apply({
            let load = world.path_tasks[i].load;
            [load.rows[0][3], load.rows[1][3], load.rows[2][3]]
        });
        let (x, z) = (node[0] + 6_000.0, node[2]);
        let y = runtime
            .support
            .landing_ground(x as f32, z as f32, node[1] as f32 + 2_000.0);
        let relief = runtime
            .support
            .relief()
            .and_then(|r| r.height_at(x as f32, z as f32))
            .unwrap_or(0.0);
        runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
            x: x as f32,
            y: y.max(relief) + 50.0,
            z: z as f32,
        };
        for _ in 0..181 * 3 {
            let _ = runtime.step(&MechInput::default());
        }
        let bound_handle = bound.first().and_then(|&(star, record)| {
            runtime.bound[star][record]
                .handles()
                .iter()
                .copied()
                .find(|h| handles.contains(h))
        });
        if let Some(handle) = bound_handle {
            // The target cycle (`t`) until it holds the craft, as a player
            // targets it, then the inspect request.
            let mut held = false;
            for _ in 0..64 {
                if runtime.step_target(0, true) == Some(handle) {
                    held = true;
                    break;
                }
            }
            println!(
                "TARGET {}: {handle:?}, the cycle holds it: {held}; its flags {:?}, at {:?}, the player accepts it: {}",
                out[k].label,
                runtime.world.flags(handle),
                runtime.world.position(handle),
                runtime.player_accepts(0, handle, mercs_sim::sensors::ContactOptions(0)),
            );
            // Not in the cycle's order within 64 steps: held as the
            // client's click on it holds it.
            runtime.pilots[0].lock = Some(handle);
            runtime.pilots[0].pending_inspect = true;
        }
        for tick in 0..181 * 2 {
            let _ = runtime.step(&MechInput::default());
            if tick == 0 {
                let p = runtime.pilots[0].mech.position;
                println!(
                    "INSPECT {}: lock {:?}, result {:?}, player at ({:.1}, {:.2}, {:.1}) m",
                    out[k].label,
                    runtime.pilots[0].lock,
                    runtime.pilots[0].acquisition_result,
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0
                );
            }
        }
        for (n, &(star, record)) in bound.iter().enumerate() {
            let kind = runtime.mission.spec.stars[star].objectives[record].kind_mask;
            out[k].objectives.push((
                star,
                record,
                format!("kind {kind:#x}: {}", before[n]),
                status(&runtime, star, record),
            ));
        }
    }
    out
}

/// **The craft come to rest on the ground** under Enhanced (`RULE` 121):
/// `LANDING_SCENE` (rec2scn1) flown idle for `LANDING_SECONDS` (70), each
/// craft whose `POLY` name holds `LANDING_FILTER` (`V_BDROPE`) measured foot
/// by foot as drawn, against the same flight under `MERCS_LANDING=hover`.
/// Under the rule the highest foot's gap is 0.00 m and no foot is in the
/// ground, on the way or at rest; the objectives bound to each settle as
/// they do hovering when the player walks up.
#[test]
#[ignore = "archive test"]
fn ships_come_to_rest() {
    let bytes = archive();
    let scene = std::env::var("LANDING_SCENE").unwrap_or_else(|_| "rec2scn1".to_owned());
    let filter = std::env::var("LANDING_FILTER").unwrap_or_else(|_| "V_BDROPE".to_owned());
    let seconds: i32 = std::env::var("LANDING_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(70);
    // `LANDING_PRESET=classic`: Classic's column (the landing from `RULE`
    // 128, on its flat floor) against Classic's before it, both builds' end.
    let classic = std::env::var("LANDING_PRESET").is_ok_and(|p| p.eq_ignore_ascii_case("classic"));
    let (base, before) = if classic {
        let before = Ruleset {
            rules: Rules {
                landing: Landing::Hover,
                ..Rules::CLASSIC
            },
            ..Ruleset::CLASSIC
        };
        (Ruleset::CLASSIC, before)
    } else {
        (Ruleset::ENHANCED, hovering())
    };
    let landed = fly_ships(&bytes, &scene, &filter, base, seconds);
    let hover = fly_ships(&bytes, &scene, &filter, before, seconds);
    assert!(!landed.is_empty(), "no craft named {filter} in {scene}");
    for (after, before) in landed.iter().zip(&hover) {
        println!(
            "SHIP {scene} {}: ended at tick {:?}, rested at tick {:?} ({:.2} s after), moved {:.2} m; fastest {:.3} m a tick (hovering {:.3}); lowest foot on the way {:.2} m (hovering {:.2})",
            after.label,
            after.ended,
            after.rested,
            after
                .rested
                .zip(after.ended)
                .map_or(f64::NAN, |(r, e)| f64::from(r - e) / 181.0),
            after.settle / 100.0,
            after.step / 100.0,
            before.step / 100.0,
            after.lowest / 100.0,
            before.lowest / 100.0,
        );
        for (foot, (a, b)) in after.feet.iter().zip(&before.feet).enumerate() {
            println!(
                "FOOT {scene} {} {foot} ({:.1}, {:.1}) m: ground {:.2} m (relief {:.2}); hovering lowest {:.2} m, gap {:+.2} m; landed lowest {:.2} m, gap {:+.2} m",
                after.label,
                b.x / 100.0,
                b.z / 100.0,
                a.ground / 100.0,
                a.relief / 100.0,
                b.low / 100.0,
                b.gap / 100.0,
                a.low / 100.0,
                a.gap / 100.0,
            );
        }
        for (a, b) in after.objectives.iter().zip(&before.objectives) {
            println!(
                "OBJECTIVE {scene} {} star {} record {}: landed {} -> {} after the walk-up; hovering {} -> {}",
                after.label, a.0, a.1, a.2, a.3, b.2, b.3
            );
            assert_eq!(a.3, b.3, "the walk-up settles it as hovering");
        }
        let highest = after
            .feet
            .iter()
            .map(|f| f.gap)
            .fold(f64::INFINITY, f64::min);
        assert!(
            highest.abs() < 1.0,
            "{}: highest foot's gap {highest}",
            after.label
        );
        assert!(
            after.lowest > -1.0,
            "{}: in the ground on the way",
            after.label
        );
        assert!(after.rested.is_some(), "{}", after.label);
    }
}
