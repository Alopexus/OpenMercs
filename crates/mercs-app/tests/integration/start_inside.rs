#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Starts inside geometry other than a building's box** (wave 5, R12;
//! the owner's Q4 of stage 10, "on sig3, the player actually spawns inside
//! authored terrain geometry. We'll want to fix that.", and of Classic,
//! "it has the same spawn geometry issue as enhanced").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration start_inside:: -- --ignored --nocapture
//! ```
//!
//! R11's census (`spawn_beside`) names the starts whose swept query begins
//! inside a **box** collider (`Target::polygons` `None`). This one asks the
//! same of the **polygon** colliders (kind 5: terrain sheets, hills,
//! ramps), where the box is only the root of a descent and says nothing:
//! a point is inside a polygon collider when a ray from it meets the
//! collider's faces from behind first (the face's winding normal, the one
//! the swept query culls by and the support's facing test reads, points
//! away from the point).

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::spawn_beside::{self, SpawnPlacement};
use mercs_sim::spawn_clear::{self, SpawnClear};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The client's stand-ins as far as a start needs (as `spawn_beside`'s).
fn stand_ins() -> StandIns {
    StandIns {
        spawn_fall_is_harmless: true,
        // R18d: the relief's rule on with `MERCS_R18D_RELIEF=1`, for
        // `with_relief`.
        ground_relief: std::env::var("MERCS_R18D_RELIEF").is_ok_and(|v| v == "1"),
        ..crate::common::stand_ins()
    }
}

struct Assembled {
    runtime: MissionRuntime,
    labels: Vec<String>,
    keys: Vec<(String, i16)>,
}

fn assemble(bytes: &[u8], scene: &str, rule: SpawnPlacement) -> Option<Assembled> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.spawn_placement = rule;
    let labels = runtime
        .ai
        .iter()
        .map(|actor| {
            let label = report
                .actor_labels
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            let chassis = report
                .actor_chassis
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            if label.trim().is_empty() {
                chassis.to_owned()
            } else {
                format!("{label} ({chassis})")
            }
        })
        .collect();
    Some(Assembled {
        runtime,
        labels,
        keys: scene_world.scenery_keys.clone(),
    })
}

/// The `POLY` a placement draws, by its resource and authored instance key.
fn poly_name(bytes: &[u8], scene: &str, resource: &str, key: i16) -> String {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let resolved = mercs_assets::scene::resolve_closure(&closure);
    let Some(id) = resolved
        .iter()
        .filter(|r| r.name.eq_ignore_ascii_case(resource))
        .filter_map(|r| r.resolution.as_ref())
        .flat_map(|r| r.placements.iter())
        .find(|p| p.record.authored_instance_key == key)
        .map(|p| p.record.geometry_id)
    else {
        return "?".to_owned();
    };
    mercs_formats::prj_directory::parse_group(bytes, "POLY")
        .ok()
        .and_then(|group| {
            group
                .symbols
                .iter()
                .find(|s| i32::from(s.resource_id) == i32::from(id))
                .map(|s| s.name.clone())
        })
        .unwrap_or_else(|| format!("geometry {id}"))
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

fn cross(a: Vector3, b: Vector3) -> Vector3 {
    Vector3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}

fn dot(a: Vector3, b: Vector3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// A ray from `origin` along `dir` against one triangle: the distance and
/// whether it meets the face from behind (its winding normal
/// `(b - a) x (c - a)` points along the ray). Möller-Trumbore, in f64 off
/// the triangle's first corner (memory: never subtract world points in f32).
fn hit(origin: Vector3, dir: Vector3, tri: &[Vector3; 3]) -> Option<(f32, bool, Vector3)> {
    let [a, b, c] = *tri;
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let normal = cross(e1, e2);
    let p = cross(dir, e2);
    let det = f64::from(dot(e1, p));
    if det.abs() < 1e-6 {
        return None;
    }
    let t0 = sub(origin, a);
    let u = f64::from(dot(t0, p)) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(t0, e1);
    let v = f64::from(dot(dir, q)) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f64::from(dot(e2, q)) / det;
    if t <= 0.0 {
        return None;
    }
    let length = dot(normal, normal).sqrt().max(f32::MIN_POSITIVE);
    let unit = Vector3 {
        x: normal.x / length,
        y: normal.y / length,
        z: normal.z / length,
    };
    Some((t as f32, dot(normal, dir) > 0.0, unit))
}

/// The first face of scenery `index` a ray meets, if any.
fn first_hit(
    runtime: &MissionRuntime,
    index: usize,
    origin: Vector3,
    dir: Vector3,
) -> Option<(f32, bool, Vector3, usize)> {
    let range = runtime.scenery[index].polygons?;
    let start = range.start as usize;
    (start..start + range.count as usize)
        .filter_map(|n| {
            hit(origin, dir, &runtime.scenery_polygons[n]).map(|(t, b, u)| (t, b, u, n - start))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

const UP: Vector3 = Vector3 {
    x: 0.0,
    y: 1.0,
    z: 0.0,
};

/// The point a start is judged at: the swept query's start, the actor's
/// position lifted by its clearance (as `spawn_beside`).
fn query_point(mech: &MechState) -> Vector3 {
    Vector3 {
        x: mech.position.x,
        y: mech.position.y + (mech.spec.vertical_extent - mech.spec.rest_height),
        z: mech.position.z,
    }
}

/// Bearings for the horizontal rays: every 45 degrees.
fn bearings() -> Vec<Vector3> {
    (0..8)
        .map(|n| {
            let a = (n as f32) * std::f32::consts::FRAC_PI_4;
            Vector3 {
                x: a.sin(),
                y: 0.0,
                z: a.cos(),
            }
        })
        .collect()
}

fn mech_of(runtime: &MissionRuntime, slot: Option<usize>) -> &MechState {
    match slot {
        None => &runtime.pilots[0].mech,
        Some(slot) => &runtime.ai[slot].mech,
    }
}

/// **sig3's start, measured**: the player's spawn and every collider whose
/// box holds it, what lies over and round it, and where the first steps
/// put him; idle, then walking straight ahead at full throttle.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig3s_start_measured() {
    let bytes = archive();
    let scene = std::env::var("MERCS_R12_SCENE").unwrap_or_else(|_| "sig3scn1".to_owned());
    let run = assemble(&bytes, &scene, SpawnPlacement::Authored).expect("assembles");
    let runtime = &run.runtime;
    // MERCS_R12_SLOT=<AI slot> measures that actor's start instead.
    let mech = match std::env::var("MERCS_R12_SLOT") {
        Ok(slot) => &runtime.ai[slot.parse::<usize>().expect("an AI slot")].mech,
        Err(_) => &runtime.pilots[0].mech,
    };
    let mut q = query_point(mech);
    // MERCS_R12_AT=x,z (metres) probes another point at the same height.
    if let Ok(at) = std::env::var("MERCS_R12_AT") {
        let v: Vec<f32> = at
            .split(',')
            .map(|s| s.trim().parse().expect("x,z"))
            .collect();
        q.x = v[0] * 100.0;
        q.z = v[1] * 100.0;
        println!("probing ({}, {}) m instead of the start", v[0], v[1]);
    }
    println!(
        "{scene} player at ({:.1}, {:.1}, {:.1}) m heading {:.1}, class {}, radius {:.2} m, vertical extent {:.2} m, rest height {:.2} m, query point y {:.1} m",
        mech.position.x / 100.0,
        mech.position.y / 100.0,
        mech.position.z / 100.0,
        mech.heading_degrees,
        mech.spec.actor_class,
        mech.spec.collision_radius / 100.0,
        mech.spec.vertical_extent / 100.0,
        mech.spec.rest_height / 100.0,
        q.y / 100.0,
    );
    let at = mech.support_query();
    println!(
        "support at the start: height_at {:.1} m, height_below {:.1} m, settling {:.1} m, below 200 m {:.1} m",
        runtime.support.height_at(at.x, at.z, at.y) / 100.0,
        runtime.support.height_below(at.x, at.z, at.y) / 100.0,
        runtime.support.settling_height(at.x, at.z, at.y) / 100.0,
        runtime.support.height_below(at.x, at.z, 20_000.0) / 100.0,
    );
    let r = mech.spec.collision_radius.max(0.0) + 2_000.0;
    for (index, target) in runtime.scenery.iter().enumerate() {
        if q.x < target.min.x - r
            || q.x > target.max.x + r
            || q.z < target.min.z - r
            || q.z > target.max.z + r
        {
            continue;
        }
        let (resource, key) = run
            .keys
            .get(index)
            .cloned()
            .unwrap_or_else(|| ("?".into(), -1));
        println!(
            "scenery {index} {resource} #{key} ({}): {} box x {:.1}..{:.1} y {:.1}..{:.1} z {:.1}..{:.1} m, support {}",
            poly_name(&bytes, &scene, &resource, key),
            target
                .polygons
                .map_or("box".to_owned(), |p| format!("{} polygons", p.count)),
            target.min.x / 100.0,
            target.max.x / 100.0,
            target.min.y / 100.0,
            target.max.y / 100.0,
            target.min.z / 100.0,
            target.max.z / 100.0,
            target.contributes_support,
        );
        if target.polygons.is_none() {
            continue;
        }
        let mut rays = vec![
            ("up", UP),
            (
                "down",
                Vector3 {
                    x: 0.0,
                    y: -1.0,
                    z: 0.0,
                },
            ),
        ];
        let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
        for (n, d) in bearings().into_iter().enumerate() {
            rays.push((names[n], d));
        }
        for (name, dir) in rays {
            match first_hit(runtime, index, q, dir) {
                Some((t, behind, normal, face)) => println!(
                    "    ray {name}: face {face} at {:.1} m, {} (normal {:.2}, {:.2}, {:.2})",
                    t / 100.0,
                    if behind {
                        "from behind"
                    } else {
                        "from its front"
                    },
                    normal.x,
                    normal.y,
                    normal.z
                ),
                None => println!("    ray {name}: no face"),
            }
        }
    }
    // Where the first steps put him: idle 10 s, and walking ahead 20 s.
    for (label, throttle) in [("idle", 0.0_f32), ("ahead", 1.0)] {
        let mut walk = assemble(&bytes, &scene, SpawnPlacement::Authored).expect("assembles");
        let input = MechInput {
            throttle,
            ..MechInput::default()
        };
        for tick in 1..=3_620 {
            walk.runtime.step(&input);
            if tick == 1 || tick % 181 == 0 {
                let m = &walk.runtime.pilots[0].mech;
                println!(
                    "  {label} tick {tick}: ({:.1}, {:.1}, {:.1}) m heading {:.1}",
                    m.position.x / 100.0,
                    m.position.y / 100.0,
                    m.position.z / 100.0,
                    m.heading_degrees
                );
            }
        }
    }
    let _ = mech_of(runtime, None);
}

/// How far a ray in plan from `(x, z)` along `dir` runs before it meets a
/// box collider that stands round `mech`'s body (one wholly under its feet
/// is ground), and which: the room a start has to drive away in.
fn box_ray(
    runtime: &MissionRuntime,
    mech: &MechState,
    x: f32,
    z: f32,
    dir: Vector3,
) -> Option<(f32, usize)> {
    let feet = mech.position.y;
    let top = feet + mech.spec.vertical_extent;
    let mut best: Option<(f32, usize)> = None;
    for (index, t) in runtime.scenery.iter().enumerate() {
        if t.polygons.is_some() || t.max.y <= feet + 50.0 || t.min.y >= top {
            continue;
        }
        // Slab test in plan.
        let (mut t0, mut t1) = (0.0_f32, f32::INFINITY);
        for (o, d, lo, hi) in [(x, dir.x, t.min.x, t.max.x), (z, dir.z, t.min.z, t.max.z)] {
            if d.abs() < 1e-6 {
                if o < lo || o > hi {
                    t0 = f32::INFINITY;
                }
                continue;
            }
            let (a, b) = ((lo - o) / d, (hi - o) / d);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
        if t0 <= t1 && t0.is_finite() && best.is_none_or(|(b, _)| t0 < b) {
            best = Some((t0, index));
        }
    }
    best
}

/// **bet3's Rebel Panther, measured** (the owner's Q15 of stage 10: "the
/// bet3 panther does still seem to wedge itself between two close
/// buildings"): its authored start, the building it starts in, the spot
/// R11's rule puts it at, every building within 80 m of that spot and the
/// room in plan round it (a ray every 45 degrees to the nearest box).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn bet3s_panther_measured() {
    let bytes = archive();
    let scene = std::env::var("MERCS_R12_SCENE").unwrap_or_else(|_| "bet3scn1".to_owned());
    let mut run = assemble(&bytes, &scene, SpawnPlacement::Beside).expect("assembles");
    // MERCS_R12_BOXES=<file> writes every box collider in plan (metres),
    // for a map.
    if let Ok(path) = std::env::var("MERCS_R12_BOXES") {
        let mut out =
            String::from("index\tresource\tkey\tmin_x\tmax_x\tmin_z\tmax_z\tmin_y\tmax_y\n");
        for (index, t) in run.runtime.scenery.iter().enumerate() {
            if t.polygons.is_some() {
                continue;
            }
            let (resource, key) = run
                .keys
                .get(index)
                .cloned()
                .unwrap_or_else(|| ("?".into(), -1));
            out.push_str(&format!(
                "{index}\t{resource}\t{key}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\n",
                t.min.x / 100.0,
                t.max.x / 100.0,
                t.min.z / 100.0,
                t.max.z / 100.0,
                t.min.y / 100.0,
                t.max.y / 100.0
            ));
        }
        std::fs::write(&path, out).expect("boxes written");
    }
    let found = spawn_beside::enclosures(&run.runtime);
    let from: Vec<Vector3> = run.runtime.ai.iter().map(|a| a.mech.position).collect();
    run.runtime.step(&MechInput::default());
    let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    for enclosed in &found {
        let Some(slot) = enclosed.slot.ai() else {
            continue;
        };
        let mech = &run.runtime.ai[slot].mech;
        let p = mech.position;
        println!(
            "{scene} actor {slot} {}: class {}, radius {:.2} m, height {:.2} m, heading {:.1}; authored ({:.1}, {:.1}) m in {:?} {:.1} m deep; now ({:.1}, {:.1}, {:.1}) m",
            run.labels[slot],
            mech.spec.actor_class,
            mech.spec.collision_radius / 100.0,
            mech.spec.vertical_extent / 100.0,
            mech.heading_degrees,
            from[slot].x / 100.0,
            from[slot].z / 100.0,
            run.keys.get(enclosed.collider),
            enclosed.depth / 100.0,
            p.x / 100.0,
            p.y / 100.0,
            p.z / 100.0,
        );
        for (n, d) in bearings().into_iter().enumerate() {
            match box_ray(&run.runtime, mech, p.x, p.z, d) {
                Some((t, index)) => println!(
                    "    room {}: {:.1} m to {:?}",
                    names[n],
                    t / 100.0,
                    run.keys.get(index)
                ),
                None => println!("    room {}: open", names[n]),
            }
        }
        for (index, t) in run.runtime.scenery.iter().enumerate() {
            if t.polygons.is_some() {
                continue;
            }
            let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
            let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
            if dx.hypot(dz) > 15_000.0 {
                continue;
            }
            println!(
                "    box {index} {:?}: x {:.1}..{:.1} z {:.1}..{:.1} y {:.1}..{:.1} m, {:.1} m off",
                run.keys.get(index),
                t.min.x / 100.0,
                t.max.x / 100.0,
                t.min.z / 100.0,
                t.max.z / 100.0,
                t.min.y / 100.0,
                t.max.y / 100.0,
                dx.hypot(dz) / 100.0
            );
        }
    }
}

/// **Whether a point lies inside polygon scenery `index`**: within its box,
/// and the first face a ray straight up from it meets is met from behind
/// (an upward face over it: under a sheet's or a solid's surface). The
/// distance to that face, and how many of the eight level rays also meet a
/// face from behind first, from its front first, or none.
fn polygon_inside(runtime: &MissionRuntime, index: usize, q: Vector3) -> Option<(f32, [usize; 3])> {
    let t = &runtime.scenery[index];
    t.polygons?;
    if q.x <= t.min.x
        || q.x >= t.max.x
        || q.y <= t.min.y
        || q.y >= t.max.y
        || q.z <= t.min.z
        || q.z >= t.max.z
    {
        return None;
    }
    let (up, behind, _, _) = first_hit(runtime, index, q, UP)?;
    if !behind {
        return None;
    }
    let mut level = [0_usize; 3];
    for d in bearings() {
        match first_hit(runtime, index, q, d) {
            Some((_, true, _, _)) => level[0] += 1,
            Some((_, false, _, _)) => level[1] += 1,
            None => level[2] += 1,
        }
    }
    Some((up, level))
}

/// **Every start inside polygon geometry, the census** (R12's step 2):
/// every scene with a `STAR`, assembled as the client assembles it (the
/// relief off), every ground actor and the player whose swept query's start
/// lies inside a polygon collider (above): the scene, the actor, the
/// placement and its `POLY`, how far under the surface over it, and whether
/// that is beyond the support's band (the runtime's own support lifts a
/// start within ten metres on its first update; one deeper stays inside),
/// then where it stands after 30 s idle. **The first reading, by rays per
/// collider**: it also counts spa3's cave, which lies inside the ice slab
/// (a collider's own faces alone, not the cave's ceiling met first); the
/// runtime's test, [`spawn_clear::enclosures`], takes the lowest face over
/// the point among every collider (the census below).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_start_inside_polygon_geometry() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let only = std::env::var("MERCS_R12_SCENES").ok();
    println!(
        "scene\tslot\twho\tclass\tradius_m\tplacement\tpoly\tunder_surface_m\tfeet_to_surface_m\tlevel rays behind/front/none\tbeyond the band\tafter 30 s idle (x, y, z) m"
    );
    let mut rows = 0;
    let mut deep = 0;
    let mut scenes_with = std::collections::BTreeSet::new();
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(run) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            continue;
        };
        let actors: Vec<(Option<usize>, MechState)> =
            std::iter::once((None, run.runtime.pilots[0].mech.clone()))
                .chain(
                    run.runtime
                        .ai
                        .iter()
                        .enumerate()
                        .map(|(s, a)| (Some(s), a.mech.clone())),
                )
                .collect();
        let mut found = Vec::new();
        for (slot, mech) in &actors {
            if !mercs_sim::spawn_drop::is_ground_actor(mech) || mech.destroyed {
                continue;
            }
            let q = query_point(mech);
            let deepest = (0..run.runtime.scenery.len())
                .filter_map(|i| polygon_inside(&run.runtime, i, q).map(|(d, l)| (i, d, l)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some(hit) = deepest {
                found.push((*slot, mech.clone(), hit));
            }
        }
        if found.is_empty() {
            continue;
        }
        scenes_with.insert(scene.clone());
        let mut idle = assemble(&bytes, scene, SpawnPlacement::Authored).expect("assembles twice");
        for _ in 0..5_430 {
            idle.runtime.step(&MechInput::default());
        }
        for (slot, mech, (index, up, level)) in found {
            rows += 1;
            let q = query_point(&mech);
            let surface = q.y + up;
            let feet_to = surface - mech.position.y;
            let beyond = feet_to > mercs_sim::support::SUPPORT_BAND;
            if beyond {
                deep += 1;
            }
            let (resource, key) = run
                .keys
                .get(index)
                .cloned()
                .unwrap_or_else(|| ("?".into(), -1));
            let who = slot.map_or_else(|| "player".to_owned(), |s| run.labels[s].clone());
            let after = mech_of(&idle.runtime, slot).position;
            println!(
                "{scene}\t{}\t{who}\t{}\t{:.1}\t{resource} #{key}\t{}\t{:.1}\t{:.1}\t{}/{}/{}\t{}\t({:.1}, {:.1}, {:.1})",
                slot.map_or_else(|| "player".to_owned(), |s| s.to_string()),
                mech.spec.actor_class,
                mech.spec.collision_radius / 100.0,
                poly_name(&bytes, scene, &resource, key),
                up / 100.0,
                feet_to / 100.0,
                level[0],
                level[1],
                level[2],
                if beyond { "yes" } else { "no" },
                after.x / 100.0,
                after.y / 100.0,
                after.z / 100.0,
            );
        }
    }
    println!(
        "starts inside polygon geometry: {rows} in {} scenes, {deep} beyond the support's band",
        scenes_with.len()
    );
}

fn assemble_clear(bytes: &[u8], scene: &str, clear: SpawnClear) -> Option<Assembled> {
    let mut run = assemble(bytes, scene, SpawnPlacement::Beside)?;
    run.runtime.spawn_clear = clear;
    Some(run)
}

/// Whether `slot` starts inside geometry now, by the runtime's own test
/// under `Geometry`, and in what.
fn inside_now(runtime: &MissionRuntime, slot: Option<usize>) -> Option<usize> {
    spawn_clear::enclosures(runtime, SpawnClear::Geometry)
        .iter()
        .find(|found| found.slot.ai() == slot)
        .map(|found| found.collider)
}

/// **Every start inside geometry, found and moved clear** (R12's step 2
/// and its rule's reach): every scene with a `STAR`, assembled as the
/// client assembles it (the relief off); the runtime's own test,
/// [`spawn_clear::enclosures`] under [`SpawnClear::Geometry`], names each
/// ground actor and the player that starts inside a box (R11's) or under a
/// polygon surface more than the support's band over its feet. Each such
/// scene is flown idle for 30 s three ways: as authored (when each leaves
/// what it is in, if it does), under R11's rule ([`SpawnClear::Buildings`])
/// and under R12's ([`SpawnClear::Geometry`]): where each was put, how far,
/// on what height, and that none is inside anything at any tick after.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_start_inside_geometry_is_found_and_moved_clear() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every scene with a STAR");
    let only = std::env::var("MERCS_R12_SCENES").ok();
    let input = MechInput::default();
    let ticks = 5_430;
    let mut rows = 0;
    let mut scenes_with = 0;
    let mut failures: Vec<String> = Vec::new();
    println!(
        "scene\tslot\twho\tclass\tradius_m\tin\tplacement\tpoly\tdepth_m\tauthored: out at tick\tR11: moved_m to (x, y, z) m\tR12: moved_m to (x, y, z) m\tR12: inside at any tick"
    );
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(authored) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            continue;
        };
        let found = spawn_clear::enclosures(&authored.runtime, SpawnClear::Geometry);
        if found.is_empty() {
            continue;
        }
        scenes_with += 1;
        let mut run = authored;
        let mut left: Vec<Option<i32>> = vec![None; found.len()];
        let start = run.runtime.tick;
        for _ in 0..ticks {
            run.runtime.step(&input);
            for (n, enclosed) in found.iter().enumerate() {
                if left[n].is_none()
                    && inside_now(&run.runtime, enclosed.slot.ai()) != Some(enclosed.collider)
                {
                    left[n] = Some(run.runtime.tick - start);
                }
            }
        }
        let mut r11 = assemble_clear(&bytes, scene, SpawnClear::Buildings).expect("assembles");
        r11.runtime.step(&input);
        let mut r12 = assemble_clear(&bytes, scene, SpawnClear::Geometry).expect("assembles");
        r12.runtime.step(&input);
        let moved11 = r11.runtime.spawns_moved_beside.clone();
        let moved12 = r12.runtime.spawns_moved_beside.clone();
        let mut ever: Vec<Option<(i32, usize)>> = vec![None; found.len()];
        for tick in 1..ticks {
            if tick > 1 {
                r12.runtime.step(&input);
            }
            for (n, enclosed) in found.iter().enumerate() {
                if ever[n].is_none()
                    && let Some(collider) = inside_now(&r12.runtime, enclosed.slot.ai())
                {
                    ever[n] = Some((r12.runtime.tick - start, collider));
                }
            }
        }
        let show = |moved: &[spawn_beside::MovedBeside], slot: Option<usize>| {
            moved
                .iter()
                .find(|m| m.slot.ai() == slot)
                .map_or("-".to_owned(), |m| {
                    m.to.map_or("none clear".to_owned(), |to| {
                        format!(
                            "{:.1} to ({:.1}, {:.1}, {:.1})",
                            m.distance() / 100.0,
                            to.x / 100.0,
                            to.y / 100.0,
                            to.z / 100.0
                        )
                    })
                })
        };
        for (n, enclosed) in found.iter().enumerate() {
            rows += 1;
            let mech = mech_of(&run.runtime, enclosed.slot.ai());
            let (resource, key) = run
                .keys
                .get(enclosed.collider)
                .cloned()
                .unwrap_or_else(|| ("?".to_owned(), -1));
            let kind = if run.runtime.scenery[enclosed.collider].polygons.is_some() {
                "surface"
            } else {
                "box"
            };
            let who = enclosed
                .slot
                .ai()
                .map_or_else(|| "player".to_owned(), |slot| run.labels[slot].clone());
            println!(
                "{scene}\t{}\t{who}\t{}\t{:.1}\t{kind}\t{resource} #{key}\t{}\t{:.1}\t{}\t{}\t{}\t{}",
                enclosed
                    .slot
                    .ai()
                    .map_or_else(|| "player".to_owned(), |s| s.to_string()),
                mech.spec.actor_class,
                mech.spec.collision_radius / 100.0,
                poly_name(&bytes, scene, &resource, key),
                enclosed.depth / 100.0,
                left[n].map_or("stays inside".to_owned(), |t| t.to_string()),
                show(&moved11, enclosed.slot.ai()),
                show(&moved12, enclosed.slot.ai()),
                ever[n].map_or("never".to_owned(), |(t, c)| format!(
                    "tick {t} in {:?}",
                    r12.keys.get(c)
                )),
            );
            match moved12.iter().find(|m| m.slot == enclosed.slot) {
                None => failures.push(format!(
                    "{scene} {:?}: not moved under Geometry",
                    enclosed.slot
                )),
                Some(m) if m.to.is_none() => {
                    failures.push(format!("{scene} {:?}: no clear spot", enclosed.slot))
                }
                Some(_) => {}
            }
            if let Some((tick, collider)) = ever[n] {
                failures.push(format!(
                    "{scene} {:?}: inside {:?} at tick {tick} under Geometry",
                    enclosed.slot,
                    r12.keys.get(collider)
                ));
            }
        }
        for m in &moved12 {
            if !found.iter().any(|f| f.slot == m.slot) {
                failures.push(format!("{scene} {:?}: moved but not inside", m.slot));
            }
        }
    }
    println!("starts inside geometry: {rows} in {scenes_with} scenes");
    for failure in &failures {
        println!("FAILED {failure}");
    }
    assert!(failures.is_empty(), "{} failures", failures.len());
    assert!(rows >= 6, "R11's five and sig3's player among them");
}

/// **Every start in one scene, listed** (R12's follow-up: gra3's DL
/// Centurion, Crab and Flashman about the shipwreck, bet3's Panther's side):
/// each AI actor's slot, label, class, group and allegiance, where its
/// marker puts it, the surface under it (the support from its feet and from
/// 300 m up), whether the runtime's test finds it inside geometry, where
/// the first step puts it under R11's rule and under R12's, and where it
/// stands after 30 s idle under each; then each group's mission records.
/// `MERCS_R12_SCENE` names the scene (gra3scn1).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_scene_s_starts_listed() {
    let bytes = archive();
    let scene = std::env::var("MERCS_R12_SCENE").unwrap_or_else(|_| "gra3scn1".to_owned());
    let input = MechInput::default();
    let authored = assemble(&bytes, &scene, SpawnPlacement::Authored).expect("assembles");
    let inside = spawn_clear::enclosures(&authored.runtime, SpawnClear::Geometry);
    println!(
        "{scene}: the player's group {:?}, the player at ({:.1}, {:.1}, {:.1}) m",
        authored.runtime.mission.player_group,
        authored.runtime.pilots[0].mech.position.x / 100.0,
        authored.runtime.pilots[0].mech.position.y / 100.0,
        authored.runtime.pilots[0].mech.position.z / 100.0
    );
    let mut runs: Vec<(&str, Assembled)> = Vec::new();
    for (name, placement, clear) in [
        ("authored", SpawnPlacement::Authored, SpawnClear::Buildings),
        ("R11", SpawnPlacement::Beside, SpawnClear::Buildings),
        ("R12", SpawnPlacement::Beside, SpawnClear::Geometry),
    ] {
        let mut run = assemble(&bytes, &scene, placement).expect("assembles");
        run.runtime.spawn_clear = clear;
        run.runtime.step(&input);
        runs.push((name, run));
    }
    let at_one: Vec<Vec<Vector3>> = runs
        .iter()
        .map(|(_, run)| run.runtime.ai.iter().map(|a| a.mech.position).collect())
        .collect();
    for (_, run) in &mut runs {
        for _ in 1..5_430 {
            run.runtime.step(&input);
        }
    }
    let m = |v: Vector3| {
        format!(
            "({:.1}, {:.1}, {:.1})",
            v.x / 100.0,
            v.y / 100.0,
            v.z / 100.0
        )
    };
    for (slot, actor) in authored.runtime.ai.iter().enumerate() {
        let mech = &actor.mech;
        let allegiance = authored
            .runtime
            .world
            .actors
            .get(actor.actor_index as i32)
            .and_then(|o| o.allegiance);
        let at = mech.support_query();
        println!(
            "slot {slot} {} class {} group {} actor {} allegiance {allegiance:?} heading {:.1}: authored {} support at its feet {:.1} m, from 300 m {:.1} m; inside {:?}",
            authored.labels[slot],
            mech.spec.actor_class,
            actor.group,
            actor.actor_index,
            mech.heading_degrees,
            m(mech.position),
            authored.runtime.support.height_at(at.x, at.z, at.y) / 100.0,
            authored.runtime.support.height_below(at.x, at.z, 30_000.0) / 100.0,
            inside
                .iter()
                .find(|f| f.slot.ai() == Some(slot))
                .map(|f| (authored.keys.get(f.collider), f.depth / 100.0)),
        );
        for (n, (name, run)) in runs.iter().enumerate() {
            println!(
                "    {name}: tick 1 {}, after 30 s {} destroyed {}",
                m(at_one[n][slot]),
                m(run.runtime.ai[slot].mech.position),
                run.runtime.ai[slot].mech.destroyed
            );
        }
    }
    // What each star's objectives bound at assembly (an actor's handle names
    // its actor index).
    for (s, star) in authored.runtime.mission.spec.stars.iter().enumerate() {
        for (o, objective) in star.objectives.iter().enumerate() {
            println!(
                "  star {s} group {} objective {o}: kind {:#x} bound {:?}",
                star.group_index,
                objective.kind_mask,
                authored.runtime.bound.get(s).and_then(|b| b.get(o))
            );
        }
    }
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene);
    for n in 0..authored.runtime.world.markers.len() as i32 {
        if let Some(marker) = authored.runtime.world.markers.get(n) {
            println!(
                "  marker {n}: {} radius {:.1} m",
                m(marker.position),
                marker.radius / 100.0
            );
        }
    }
    // Each group's formation and members: the placement puts a member at
    // the anchor plus its slot's offset.
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    for group in groups.groups.iter().filter(|g| !g.members.is_empty()) {
        println!(
            "  group {}: formation {:?} anchor {:?} leader {:?} slots {:?}",
            group.index,
            group.formation_name,
            group.anchor,
            group.leader,
            group.formation.as_ref().map(|f| f
                .slots
                .iter()
                .take(f.authored_slots.max(1))
                .copied()
                .collect::<Vec<_>>())
        );
        for member in &group.members {
            let m = &groups.members[*member];
            println!(
                "    member actor {} {} slot {:?} anchor {} leader {} chunk {}",
                m.actor_index, m.resource, m.slot, m.is_anchor, m.is_leader, m.chunk_offset
            );
        }
    }
    for table in assembly::mission_tables(&closure) {
        for (record, objective) in table.records.iter().enumerate() {
            println!(
                "  group {} record {record}: kind {:#x} {:?} {:?} key {:?} target ({}, {}) {:?}",
                table.group_index,
                objective.kind_mask,
                objective.requirement,
                objective.visibility,
                objective.key,
                objective.target_group,
                objective.target_record,
                objective.description
            );
        }
    }
}

/// The narrowest corridor a point stands in, in plan, against the boxes that
/// stand round `mech`'s body: the least, over four axes (every 45 degrees),
/// of the room one way plus the room the other; `None` when every axis is
/// open one way at least.
fn corridor(runtime: &MissionRuntime, mech: &MechState, x: f32, z: f32) -> Option<f32> {
    (0..4)
        .filter_map(|n| {
            let a = (n as f32) * std::f32::consts::FRAC_PI_4;
            let d = Vector3 {
                x: a.sin(),
                y: 0.0,
                z: a.cos(),
            };
            let back = Vector3 {
                x: -d.x,
                y: 0.0,
                z: -d.z,
            };
            let one = box_ray(runtime, mech, x, z, d)?.0;
            let other = box_ray(runtime, mech, x, z, back)?.0;
            Some(one + other)
        })
        .min_by(f32::total_cmp)
}

/// Whether `mech` touches a box's side in plan (within its radius and half a
/// metre) that stands round its body where it is now.
fn touches_a_wall(runtime: &MissionRuntime, mech: &MechState) -> bool {
    let p = mech.position;
    let reach = mech.spec.collision_radius.max(0.0) + 50.0;
    let top = p.y + mech.spec.vertical_extent;
    runtime.scenery.iter().any(|t| {
        t.polygons.is_none() && t.max.y > p.y + 50.0 && t.min.y < top && {
            let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
            let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
            dx.hypot(dz) <= reach
        }
    })
}

/// One AI jump, from leaving the ground to standing again.
#[derive(Debug, Clone)]
struct Flight {
    slot: usize,
    manoeuvres: Vec<i16>,
    from: Vector3,
    takeoff: i32,
    peak: f32,
    wall_in_flight: Option<(i32, f32)>,
}

/// **Every AI jump over the corpus, where it lands** (R12's follow-up, the
/// owner's "Yes, I think that makes sense also" to keeping the AI's jumps out
/// of a gap narrower than it can turn in). Every `STAR` scene assembled as
/// the client does (the relief off), flown idle three minutes; each AI actor
/// traced per tick: a flight is from leaving its support to standing on it
/// again, with the manoeuvres it flew under, whether it met a box's side in
/// the air (and how high), where it landed, the corridor it landed in (the
/// narrowest room across it, four axes) against the width it needs to turn
/// (its diameter and a metre each side, `2 x (radius + 1 m)`), and how long
/// it then pressed at a crawl (speed under 0.5 m/s, throttle over half) in
/// the 15 s after. `MERCS_R12_SCENES` limits the scenes;
/// `MERCS_R12_JUMP_LANDING=open` runs the rule.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_ai_jump_s_landing() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let only = std::env::var("MERCS_R12_SCENES").ok();
    let input = MechInput::default();
    let ticks = 32_580;
    let after = 2_715;
    println!(
        "scene\tslot\twho\tradius_m\tmanoeuvres\ttakeoff_s\tfrom (x, z) m\tpeak_m\twall in flight (s, height m)\tlanded_s\tat (x, y, z) m\tcorridor_m\tneeds_m\tnarrow\tpressing_s in 15 s"
    );
    let (mut flights_all, mut narrow_all, mut walled_all, mut narrow_walled) = (0, 0, 0, 0);
    let mut pressing_narrow = 0.0_f32;
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(mut run) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            continue;
        };
        if std::env::var("MERCS_R12_JUMP_LANDING").is_ok_and(|v| v == "open") {
            run.runtime.jump_landing = mercs_sim::jump_landing::JumpLanding::Open;
        }
        // R15: `probe` runs the cheap test; `MERCS_R15_JUMP_SHADOW=1` asks
        // the forecast of every write too and counts where they differ.
        if std::env::var("MERCS_R12_JUMP_LANDING").is_ok_and(|v| v == "probe") {
            run.runtime.jump_landing = mercs_sim::jump_landing::JumpLanding::Probed;
        }
        mercs_sim::jump_landing::stats::set_shadow(
            std::env::var("MERCS_R15_JUMP_SHADOW").is_ok_and(|v| v == "1"),
        );
        let rt = &mut run.runtime;
        let n = rt.ai.len();
        let mut flying: Vec<Option<Flight>> = vec![None; n];
        // Landings waiting out their 15 s: (row text, slot, until tick, pressing ticks, narrow).
        let mut watching: Vec<(String, usize, i32, i32, bool)> = Vec::new();
        let mut last: Vec<Vector3> = rt.ai.iter().map(|a| a.mech.position).collect();
        // R12's second follow-up: what the rule costs here (counts, then
        // time: the scene's steps and the rule's share of them).
        let _ = mercs_sim::jump_landing::stats::take();
        let mut step_nanos = 0_u128;
        let mut jet_ticks = 0_u64;
        for _ in 0..ticks {
            let started = std::time::Instant::now();
            rt.step(&input);
            step_nanos += started.elapsed().as_nanos();
            let tick = rt.tick;
            for slot in 0..n {
                let a = &rt.ai[slot];
                if a.input.jump && !a.mech.destroyed {
                    jet_ticks += 1;
                }
                let p = a.mech.position;
                let speed = (p.x - last[slot].x).hypot(p.z - last[slot].z) * 181.0 / 100.0;
                last[slot] = p;
                for w in watching.iter_mut().filter(|w| w.1 == slot && w.2 >= tick) {
                    if speed < 0.5 && a.input.throttle > 0.5 {
                        w.3 += 1;
                    }
                }
                if a.mech.destroyed {
                    flying[slot] = None;
                    continue;
                }
                match (&mut flying[slot], a.mech.supported) {
                    (None, false) => {
                        flying[slot] = Some(Flight {
                            slot,
                            manoeuvres: vec![a.manoeuvre.current],
                            from: p,
                            takeoff: tick,
                            peak: p.y,
                            wall_in_flight: None,
                        });
                    }
                    (Some(f), false) => {
                        if f.manoeuvres.last() != Some(&a.manoeuvre.current) {
                            f.manoeuvres.push(a.manoeuvre.current);
                        }
                        f.peak = f.peak.max(p.y);
                        if f.wall_in_flight.is_none()
                            && p.y > f.from.y + 200.0
                            && touches_a_wall(rt, &a.mech)
                        {
                            f.wall_in_flight = Some((tick, p.y - f.from.y));
                        }
                    }
                    (Some(f), true) => {
                        let f = f.clone();
                        flying[slot] = None;
                        // A step down or a hop under two metres is not a jump.
                        if f.peak - f.from.y < 200.0
                            && !f.manoeuvres.iter().any(|m| matches!(m, 4 | 5 | 9 | 11))
                        {
                            continue;
                        }
                        let radius = a.mech.spec.collision_radius.max(0.0);
                        let needs = 2.0 * (radius + 100.0);
                        let width = corridor(rt, &a.mech, p.x, p.z);
                        let narrow = width.is_some_and(|w| w < needs);
                        flights_all += 1;
                        if narrow {
                            narrow_all += 1;
                        }
                        if f.wall_in_flight.is_some() {
                            walled_all += 1;
                            if narrow {
                                narrow_walled += 1;
                            }
                        }
                        let row = format!(
                            "{scene}\t{}\t{}\t{:.1}\t{:?}\t{:.1}\t({:.1}, {:.1})\t{:.1}\t{}\t{:.1}\t({:.1}, {:.1}, {:.1})\t{}\t{:.1}\t{}",
                            f.slot,
                            run.labels[f.slot],
                            radius / 100.0,
                            f.manoeuvres,
                            f.takeoff as f32 / 181.0,
                            f.from.x / 100.0,
                            f.from.z / 100.0,
                            (f.peak - f.from.y) / 100.0,
                            f.wall_in_flight.map_or("-".to_owned(), |(t, h)| format!(
                                "{:.1} s, {:.1} m",
                                t as f32 / 181.0,
                                h / 100.0
                            )),
                            tick as f32 / 181.0,
                            p.x / 100.0,
                            p.y / 100.0,
                            p.z / 100.0,
                            width.map_or("open".to_owned(), |w| format!("{:.1}", w / 100.0)),
                            needs / 100.0,
                            if narrow { "NARROW" } else { "-" },
                        );
                        watching.push((row, slot, tick + after, 0, narrow));
                    }
                    (None, true) => {}
                }
            }
        }
        let cost = mercs_sim::jump_landing::stats::take();
        println!(
            "#cost\t{scene}\t{:?}\tAI-ticks with the jets held {jet_ticks}\tsteer calls {}\tunforecast {}\tforecasts {}\tforecast steps {}\tboxes listed {}\tboxes near {}\tsteer ms {:.1}\tstep ms {:.1}\tverdicts {:#018x}\tturned {:?}",
            rt.jump_landing,
            cost.calls,
            cost.unforecast,
            cost.forecasts,
            cost.steps,
            cost.boxes,
            cost.near,
            cost.nanos as f64 / 1e6,
            step_nanos as f64 / 1e6,
            cost.verdict_hash,
            cost.turned,
        );
        println!(
            "#probe\t{scene}\t{:?}\trays {}\tray boxes {}\tshadowed {}\tdiffered {}\t{:?}",
            rt.jump_landing,
            cost.rays,
            cost.ray_boxes,
            cost.shadowed,
            cost.differed.len(),
            cost.differed,
        );
        for (row, _, _, pressing, narrow) in watching {
            let s = pressing as f32 / 181.0;
            if narrow {
                pressing_narrow += s;
            }
            println!("{row}\t{s:.1}");
        }
    }
    println!(
        "jumps: {flights_all} landed, {narrow_all} in a corridor narrower than 2 x (radius + 1 m), {walled_all} met a box's side in flight ({narrow_walled} of them landing narrow); pressing after a narrow landing {pressing_narrow:.1} s"
    );
}

/// **Standing and walking inside gra3's shipwreck** (R12's follow-up; the
/// owner: "They are meant to be inside the shipwreck there, yes."; and R14,
/// of the DL Flashman: "the flashman is supposed to be placed inside of the
/// other half of the shipwreck"): the runtime's test leaves the DL
/// Centurion and Crab (in `TL1WREKB`) and, with every formation slot in the
/// scene's frame, the Flashman (in `TL1WREKA`, the other half) where their
/// markers and slots put them; each is then flown idle 60 s (where it
/// stands, its lowest and highest), and the player's Mech, put at each
/// one's spot facing its way, walks ahead 15 s and turns 15 s at full
/// throttle: that the support holds it on the floor inside the hull (never
/// lifted, never under it) and where it gets to.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn gra3s_two_stand_and_walk_inside_the_wreck() {
    let bytes = archive();
    let mut run = assemble(&bytes, "gra3scn1", SpawnPlacement::Beside).expect("assembles");
    run.runtime.spawn_clear = SpawnClear::Geometry;
    let found = spawn_clear::enclosures(&run.runtime, SpawnClear::Geometry);
    println!("gra3scn1: inside geometry under the rule: {found:?}");
    assert!(
        found.iter().all(|f| f.slot.ai().is_none_or(|s| s > 2)),
        "none of the three is inside solid geometry"
    );
    // The Flashman in the wreck's other half, where both builds put it
    // (`TL1WREKA`'s box x -1,023..-16 m, z -147..160 m), facing east.
    if std::env::var("MERCS_R14_FRAME").is_err() {
        let flashman = run.runtime.ai[2].mech.position;
        assert!(
            (flashman.x - -21_300.0).abs() < 1.0 && (flashman.z - -8_000.0).abs() < 1.0,
            "the Flashman at {flashman:?}"
        );
        assert_eq!(run.runtime.ai[2].mech.heading_degrees, 90.0);
    }
    let starts: Vec<(usize, Vector3, f32)> = [0_usize, 1, 2]
        .iter()
        .map(|s| {
            (
                *s,
                run.runtime.ai[*s].mech.position,
                run.runtime.ai[*s].mech.heading_degrees,
            )
        })
        .collect();
    let input = MechInput::default();
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for _ in 0..10_860 {
        run.runtime.step(&input);
        for (n, (slot, _, _)) in starts.iter().enumerate() {
            let y = run.runtime.ai[*slot].mech.position.y;
            low[n] = low[n].min(y);
            high[n] = high[n].max(y);
        }
    }
    for (n, (slot, from, _)) in starts.iter().enumerate() {
        let p = run.runtime.ai[*slot].mech.position;
        println!(
            "slot {slot} {}: from ({:.1}, {:.1}, {:.1}) m, after 60 s idle ({:.1}, {:.1}, {:.1}) m, height {:.1}..{:.1} m, moved {}",
            run.labels[*slot],
            from.x / 100.0,
            from.y / 100.0,
            from.z / 100.0,
            p.x / 100.0,
            p.y / 100.0,
            p.z / 100.0,
            low[n] / 100.0,
            high[n] / 100.0,
            run.runtime
                .spawns_moved_beside
                .iter()
                .any(|m| m.slot.ai() == Some(*slot))
        );
        assert!(
            !run.runtime
                .spawns_moved_beside
                .iter()
                .any(|m| m.slot.ai() == Some(*slot)),
            "slot {slot} never moved"
        );
        // The control (`MERCS_R14_FRAME=before`) has the Flashman 600 m
        // further east, outside the wreck, where nothing holds it.
        if std::env::var("MERCS_R14_FRAME").is_err() {
            assert!(
                low[n] > -1.0 && high[n] < 1_000.0,
                "slot {slot} on the floor"
            );
        }
    }
    for (slot, from, heading) in &starts {
        let mut walk = assemble(&bytes, "gra3scn1", SpawnPlacement::Authored).expect("assembles");
        walk.runtime.pilots[0].mech.position = *from;
        walk.runtime.pilots[0].mech.heading_degrees = *heading;
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for tick in 1..=5_430 {
            let input = MechInput {
                throttle: 1.0,
                turn: if tick > 2_715 { 1.0 } else { 0.0 },
                ..MechInput::default()
            };
            walk.runtime.step(&input);
            let p = walk.runtime.pilots[0].mech.position;
            lo = lo.min(p.y);
            hi = hi.max(p.y);
            if tick % 905 == 0 {
                println!(
                    "  the player at slot {slot}'s spot, tick {tick}: ({:.1}, {:.1}, {:.1}) m heading {:.1}",
                    p.x / 100.0,
                    p.y / 100.0,
                    p.z / 100.0,
                    walk.runtime.pilots[0].mech.heading_degrees
                );
            }
        }
        println!(
            "  the player at slot {slot}'s spot: height {:.1}..{:.1} m over 30 s",
            lo / 100.0,
            hi / 100.0
        );
    }
}

/// **bet3's Panther at its jump, forecast** (R12's follow-up): the Panther
/// put where the owner's flight had it at tick 15,700 (170.0, 21.3, 106.1) m,
/// heading 144.9, flying 6.0 and -6.1 units a tick, its jets on; where
/// [`mercs_sim::jump_landing::landing_point`] says its forward jet brings it down, the
/// corridor there, and what [`mercs_sim::jump_landing::steer`] latches.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn bet3s_panther_jump_forecast() {
    use mercs_sim::jump_landing::{self, JumpLanding};
    use mercs_sim::movement::JumpDirection;
    let bytes = archive();
    let mut run = assemble(&bytes, "bet3scn1", SpawnPlacement::Beside).expect("assembles");
    run.runtime.step(&MechInput::default());
    let rt = &mut run.runtime;
    let mech = &mut rt.ai[0].mech;
    mech.position = Vector3 {
        x: 16_997.0,
        y: 2_129.0,
        z: 10_609.0,
    };
    mech.heading_degrees = 144.9;
    // MERCS_R12_SUPPORTED=1: as held at the jump's ceiling, which reads as
    // supported while the jets burn.
    mech.supported = std::env::var("MERCS_R12_SUPPORTED").is_ok();
    mech.motion_x.velocity = 6.0;
    mech.motion_z.velocity = -6.1;
    mech.motion_y.velocity = 0.0;
    // Running, its jets burning, as in the flight at 87 s.
    mech.power = mercs_sim::movement::PowerState::default();
    rt.ai[0].input.jump = true;
    let mech = &mut rt.ai[0].mech;
    // MERCS_R12_STATE=x,y,z,vx,vz (metres, units a tick) puts it elsewhere.
    if let Ok(state) = std::env::var("MERCS_R12_STATE") {
        let v: Vec<f32> = state
            .split(',')
            .map(|s| s.trim().parse().expect("x,y,z,vx,vz"))
            .collect();
        mech.position = Vector3 {
            x: v[0] * 100.0,
            y: v[1] * 100.0,
            z: v[2] * 100.0,
        };
        mech.motion_x.velocity = v[3];
        mech.motion_z.velocity = v[4];
    }
    println!(
        "jump fuel {}, acceleration {}, radius {:.2} m, vertical extent {:.2} m, turn width {:.2} m",
        mech.jump_fuel,
        mech.jump_acceleration,
        mech.spec.collision_radius / 100.0,
        mech.spec.vertical_extent / 100.0,
        jump_landing::turn_width(mech) / 100.0
    );
    let boxes: Vec<usize> = (0..rt.scenery.len())
        .filter(|i| rt.scenery[*i].polygons.is_none())
        .collect();
    let r = rt.ai[0].mech.spec.collision_radius;
    for jets in [
        Some(JumpDirection::Forward),
        None,
        Some(JumpDirection::Backward),
    ] {
        let drop = jump_landing::landing_point(rt, &boxes, 0, jets);
        println!("{jets:?}: comes down at {drop:?}");
        if let Some((x, z)) = drop {
            for (ox, oz) in [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
                println!(
                    "    corridor at ({:.1}, {:.1}) {:?}",
                    (x + ox) / 100.0,
                    (z + oz) / 100.0,
                    jump_landing::corridor(
                        rt,
                        &boxes,
                        x + ox,
                        z + oz,
                        50.0,
                        2.0 * rt.ai[0].mech.spec.vertical_extent
                    )
                );
            }
        }
    }
    println!(
        "steer Open {:?}, Anywhere {:?}",
        jump_landing::steer(rt, JumpLanding::Open, 0, JumpDirection::Forward),
        jump_landing::steer(rt, JumpLanding::Anywhere, 0, JumpDirection::Forward)
    );
}

/// **Every flying craft's start against the scenery** (R18c; the owner on
/// R18b's clips, "The one aerotech fighter that takes off from inside the
/// power supply is almost certainly incorrect"): R11's and R12's censuses
/// read ground actors and the player alone, so a fighter's or a DropShip's
/// start was never looked at. Every scene with a `STAR`, assembled as the
/// client assembles it (the relief off), every AI actor of raw class 2 or 8
/// (fighters and DropShip actors) or drawn off the ground
/// (`MechState::flies`), before its first step: whether its root lies
/// inside a static box (by how much in plan), whether its collision sphere
/// about its root reaches into one, and whether its root lies inside polygon
/// geometry (under a surface met from behind); each named by its placement,
/// its `POLY` and its box. `MERCS_R18C_MARKERS=1` prints the closure's
/// navigation markers as stored; `MERCS_R18C_PLACEMENT=resource:key` prints
/// that `OBJ\0` record as stored (scale, rotation, translation, its block).
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_flying_craft_start_against_the_scenery() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let only = std::env::var("MERCS_R12_SCENES").ok();
    let mut starts = 0;
    let mut inside = 0;
    let mut touching = 0;
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(run) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            continue;
        };
        let rt = &run.runtime;
        let boxes = spawn_beside::boxes(rt);
        let mut found_inside = Vec::new();
        for (slot, actor) in rt.ai.iter().enumerate() {
            let mech = &actor.mech;
            if !(matches!(mech.spec.actor_class, 2 | 8) || mech.flies()) || mech.destroyed {
                continue;
            }
            starts += 1;
            let p = mech.position;
            let radius = mech.spec.collision_radius.max(0.0);
            let mut notes = Vec::new();
            for &index in &boxes {
                let t = &rt.scenery[index];
                let (resource, key) = run
                    .keys
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| ("?".into(), -1));
                let root_in = p.x > t.min.x
                    && p.x < t.max.x
                    && p.y + 1.0 > t.min.y
                    && p.y + 1.0 < t.max.y
                    && p.z > t.min.z
                    && p.z < t.max.z;
                let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
                let dy = (t.min.y - p.y).max(p.y - t.max.y).max(0.0);
                let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
                let reaches = t.max.y > p.y + 1.0 && dx * dx + dy * dy + dz * dz < radius * radius;
                if !root_in && !reaches {
                    continue;
                }
                let name = format!(
                    "{resource} #{key} {} box ({:.1}, {:.1}, {:.1})..({:.1}, {:.1}, {:.1}) m",
                    poly_name(&bytes, scene, &resource, key),
                    t.min.x / 100.0,
                    t.min.y / 100.0,
                    t.min.z / 100.0,
                    t.max.x / 100.0,
                    t.max.y / 100.0,
                    t.max.z / 100.0
                );
                if root_in {
                    let depth = (p.x - t.min.x)
                        .min(t.max.x - p.x)
                        .min(p.z - t.min.z)
                        .min(t.max.z - p.z);
                    notes.push(format!(
                        "ROOT INSIDE {name}, {:.1} m in from its nearest side, its top {:.1} m over the root",
                        depth / 100.0,
                        (t.max.y - p.y) / 100.0
                    ));
                } else {
                    notes.push(format!(
                        "its body reaches into {name}, {:.1} m from its root",
                        (dx * dx + dy * dy + dz * dz).sqrt() / 100.0
                    ));
                }
            }
            let q = Vector3 {
                x: p.x,
                y: p.y + 1.0,
                z: p.z,
            };
            for index in 0..rt.scenery.len() {
                if let Some((up, level)) = polygon_inside(rt, index, q) {
                    let (resource, key) = run
                        .keys
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| ("?".into(), -1));
                    notes.push(format!(
                        "ROOT INSIDE polygon {resource} #{key} {}, its surface {:.1} m over the root, level rays behind/front/none {}/{}/{}",
                        poly_name(&bytes, scene, &resource, key),
                        up / 100.0,
                        level[0],
                        level[1],
                        level[2]
                    ));
                }
            }
            let root_inside = notes.iter().any(|n| n.starts_with("ROOT INSIDE"));
            if root_inside {
                found_inside.push(slot);
            }
            inside += usize::from(root_inside);
            touching += usize::from(!root_inside && !notes.is_empty());
            println!(
                "{scene}\tslot {slot}\t{}\tclass {}\tradius {:.1} m\tgroup {}\tat ({:.1}, {:.1}, {:.1}) m heading {:.1}\t{}",
                run.labels[slot],
                mech.spec.actor_class,
                radius / 100.0,
                actor.group,
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                mech.heading_degrees,
                if notes.is_empty() {
                    "clear".to_owned()
                } else {
                    notes.join("; ")
                }
            );
        }
        // Each found inside, after its first update and after a second, both
        // builds' wait (the runtime's default rules): where its class's rule
        // has taken it, and whether its root is still inside anything.
        // The smallest moves clear (R18c's question): onto the top of what it
        // stands in, and the nearest spot in plan (rings a metre apart, 64
        // bearings) where nothing standing above the ground there reaches
        // within its size and a metre and no polygon surface lies over it.
        for &slot in &found_inside {
            let mech = &rt.ai[slot].mech;
            let p = mech.position;
            let reach = mech.spec.collision_radius.max(0.0) + 100.0;
            let top = mercs_sim::craft_patrol::scenery_top_under(
                &rt.scenery,
                &rt.scenery_polygons,
                p.x,
                p.z,
                1.0e9,
            );
            let clear = |x: f32, z: f32| {
                let ground =
                    mercs_sim::craft_patrol::scenery_top(&rt.scenery, &rt.scenery_polygons, x, z);
                let boxes_clear = boxes.iter().all(|&i| {
                    let t = &rt.scenery[i];
                    if t.max.y <= ground + 100.0 {
                        return true;
                    }
                    let dx = (t.min.x - x).max(x - t.max.x).max(0.0);
                    let dz = (t.min.z - z).max(z - t.max.z).max(0.0);
                    dx * dx + dz * dz >= reach * reach
                });
                let q = Vector3 {
                    x,
                    y: ground + 1.0,
                    z,
                };
                boxes_clear
                    && (0..rt.scenery.len()).all(|i| polygon_inside(rt, i, q).is_none())
                    && (ground - p.y).abs() <= 300.0
            };
            let mut nearest = None;
            'rings: for ring in 1..=150 {
                let r = ring as f32 * 100.0;
                for k in 0..64 {
                    let a = k as f32 * std::f32::consts::TAU / 64.0;
                    let (x, z) = (p.x + r * a.sin(), p.z + r * a.cos());
                    if clear(x, z) {
                        nearest = Some((x, z, r, a.to_degrees()));
                        break 'rings;
                    }
                }
            }
            println!(
                "{scene}\tslot {slot} the smallest moves: onto the top over it, {:.1} m up (to {:.1} m); the nearest clear ground {}",
                (top - p.y) / 100.0,
                top / 100.0,
                nearest.map_or_else(
                    || "none within 150 m".to_owned(),
                    |(x, z, r, a)| format!(
                        "{:.1} m away at bearing {a:.0} degrees (+x is 90), ({:.1}, {:.1}) m",
                        r / 100.0,
                        x / 100.0,
                        z / 100.0
                    )
                )
            );
            // Every collider within 80 m in plan, for a plan of the spot.
            for (i, t) in rt.scenery.iter().enumerate() {
                let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
                let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
                if dx.hypot(dz) > 8_000.0 || t.max.x - t.min.x > 50_000.0 {
                    continue;
                }
                let (resource, key) = run.keys.get(i).cloned().unwrap_or_else(|| ("?".into(), -1));
                println!(
                    "{scene}\tslot {slot} near\t{}\t{resource} #{key}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                    if t.polygons.is_some() {
                        "surface"
                    } else {
                        "box"
                    },
                    poly_name(&bytes, scene, &resource, key),
                    t.min.x,
                    t.min.y,
                    t.min.z,
                    t.max.x,
                    t.max.y,
                    t.max.z
                );
            }
        }
        if !found_inside.is_empty() {
            let mut later =
                assemble(&bytes, scene, SpawnPlacement::Authored).expect("assembles twice");
            let input = MechInput::default();
            let mut tick = 0;
            for until in [1, 3, 181] {
                while tick < until {
                    later.runtime.step(&input);
                    tick += 1;
                }
                for &slot in &found_inside {
                    let p = later.runtime.ai[slot].mech.position;
                    let q = Vector3 {
                        x: p.x,
                        y: p.y + 1.0,
                        z: p.z,
                    };
                    let in_box = boxes.iter().copied().find(|&i| {
                        let t = &later.runtime.scenery[i];
                        q.x > t.min.x
                            && q.x < t.max.x
                            && q.y > t.min.y
                            && q.y < t.max.y
                            && q.z > t.min.z
                            && q.z < t.max.z
                    });
                    let in_polygon = (0..later.runtime.scenery.len())
                        .find(|&i| polygon_inside(&later.runtime, i, q).is_some());
                    println!(
                        "{scene}\tslot {slot} after {tick} ticks at ({:.1}, {:.1}, {:.1}) m: inside box {:?}, inside polygon {:?}",
                        p.x / 100.0,
                        p.y / 100.0,
                        p.z / 100.0,
                        in_box.and_then(|i| later.keys.get(i)),
                        in_polygon.and_then(|i| later.keys.get(i))
                    );
                }
            }
        }
        // The closure's navigation markers, as stored.
        if std::env::var("MERCS_R18C_MARKERS").is_ok() {
            let closure = assembly::closure_of(&resources, scene);
            for (name, data) in &closure {
                let Ok(file) = mercs_formats::bwd::parse(data) else {
                    continue;
                };
                for marker in
                    mercs_formats::bwd::navigation_markers(data, &file).unwrap_or_default()
                {
                    println!(
                        "{scene}\tmarker in {name}: {:?} ({}, {}, {}) heading16.16 {} group {} kind {}",
                        marker.name,
                        marker.position_x,
                        marker.position_y,
                        marker.position_z,
                        marker.scalar_16_16,
                        marker.owning_group_index,
                        marker.slot_kind
                    );
                }
            }
        }
        if let Ok(wanted) = std::env::var("MERCS_R18C_PLACEMENT")
            && let Some((resource, key)) = wanted.split_once(':')
            && let Ok(key) = key.parse::<i16>()
        {
            let closure = assembly::closure_of(&resources, scene);
            let resolved = mercs_assets::scene::resolve_closure(&closure);
            for r in resolved
                .iter()
                .filter(|r| r.name.eq_ignore_ascii_case(resource))
            {
                let Some(resolution) = r.resolution.as_ref() else {
                    continue;
                };
                for p in resolution
                    .placements
                    .iter()
                    .filter(|p| p.record.authored_instance_key == key)
                {
                    println!(
                        "{scene}\t{resource} #{key}: geometry {} scale {:?} rotation {:?} degrees {:?} translation {:?} node kind {} block {:?} space {:?} flags {:#x}",
                        p.record.geometry_id,
                        p.record.build_scale,
                        p.record.rotation,
                        p.record.rotation_degrees(),
                        p.record.translation,
                        p.node_kind,
                        p.block.map(|b| &resolution.blocks[b]),
                        p.space,
                        p.record.flags
                    );
                }
            }
        }
    }
    println!(
        "flying craft starts: {starts}; root inside scenery {inside}; body reaching into a box (root clear) {touching}"
    );
}

/// **The relief under `run`** as an Enhanced flight has it (recipe 6 at
/// strength 20), with `MERCS_R18D_RELIEF=1` (R18d); nothing otherwise.
fn with_relief(bytes: &[u8], scene: &str, run: &mut Assembled) {
    use mercs_app::relief_install::{Features, Recipe, install_sharing_shaped};
    if !run.runtime.stand_ins().ground_relief {
        return;
    }
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let scene_world = world::assemble(bytes, &closure);
    let names = closure.iter().map(|(name, _)| name.as_str());
    match install_sharing_shaped(
        &scene_world,
        &mut run.runtime,
        scene,
        names,
        20.0,
        Recipe::V6,
        Features::DEFAULT,
    ) {
        Ok(_) => println!("{scene}: the relief installed (recipe 6, strength 20)"),
        Err(why) => println!("{scene}: no relief: {why:?}"),
    }
}

/// A collider's name for a line: its placement, its `POLY`, box or surface,
/// and its box in metres.
fn collider_name(bytes: &[u8], scene: &str, run: &Assembled, index: usize) -> String {
    if index == mercs_sim::fighter_start::RELIEF {
        return "the relief ground".to_owned();
    }
    let Some(t) = run.runtime.scenery.get(index) else {
        return format!("scenery {index}");
    };
    let (resource, key) = run
        .keys
        .get(index)
        .cloned()
        .unwrap_or_else(|| ("?".into(), -1));
    format!(
        "{} {resource} #{key} {} ({:.1}, {:.1}, {:.1})..({:.1}, {:.1}, {:.1}) m",
        if t.polygons.is_some() {
            "surface"
        } else {
            "box"
        },
        poly_name(bytes, scene, &resource, key),
        t.min.x / 100.0,
        t.min.y / 100.0,
        t.min.z / 100.0,
        t.max.x / 100.0,
        t.max.y / 100.0,
        t.max.z / 100.0
    )
}

/// One spot's take-off, judged, as a line.
fn take_off_line(
    bytes: &[u8],
    scene: &str,
    run: &Assembled,
    slot: usize,
    at: Vector3,
) -> (String, bool) {
    use mercs_sim::fighter_start::{self, Fault};
    let rt = &run.runtime;
    let mech = &rt.ai[slot].mech;
    let size = mech.spec.collision_radius;
    let flight = fighter_start::take_off(rt, mech, at.x, at.z, at.y);
    let fault = fighter_start::fault(rt, &flight, size);
    let least = fighter_start::least(rt, &flight, 3.0 * size);
    let ring_ticks = flight.path.len() - 1 - flight.straight;
    let mut line = format!(
        "at ({:.1}, {:.1}, {:.1}) m heading {:.1}: field {:.1} m, floor {:.1} m; straight up {} ticks ({:.1} s) to {:.1} m, then out along its ring and once round {} ticks; R18b's check from there: {}",
        at.x / 100.0,
        at.y / 100.0,
        at.z / 100.0,
        mech.heading_degrees,
        flight.field / 100.0,
        flight.floor / 100.0,
        flight.straight,
        flight.straight as f64 / 181.0,
        flight.lift / 100.0,
        ring_ticks,
        flight.meets.map_or_else(
            || "clear".to_owned(),
            |m| format!(
                "meets {} at tick {}, ({:.1}, {:.1}) at {:.1} m",
                m.collider.map_or_else(
                    || "the floor plane".to_owned(),
                    |i| collider_name(bytes, scene, run, i)
                ),
                m.tick,
                m.at.0 / 100.0,
                m.at.1 / 100.0,
                m.height / 100.0
            )
        )
    );
    let near = |n: &fighter_start::Nearest| {
        format!(
            "{:.2} m from {} at tick {} ({:.1}, {:.1}, {:.1}) m",
            n.distance / 100.0,
            collider_name(bytes, scene, run, n.collider),
            n.tick,
            n.at.x / 100.0,
            n.at.y / 100.0,
            n.at.z / 100.0
        )
    };
    line.push_str(&format!(
        "; nearest above its ground within three sizes: {}",
        least.as_ref().map_or_else(|| "nothing".to_owned(), near)
    ));
    line.push_str(&match fault {
        None => format!(
            "; CLEAN (nothing within its size, {:.1} m, on any tick)",
            size / 100.0
        ),
        Some(Fault::Meets(_)) => "; FAILS R18b's check".to_owned(),
        Some(Fault::Body(n)) => format!(
            "; FAILS: first within its size ({:.1} m) {}",
            size / 100.0,
            near(&n)
        ),
    });
    (line, fault.is_none())
}

/// **A fighter that starts inside scenery takes off from clear ground**
/// (R18d; the owner on R18c's moves: "option B is fine as long as the craft
/// has enough clearance between the buildings to take off cleanly without
/// hitting anything. If furhter repositioning is required to achieve that
/// outcome, do it."). Every scene with a `STAR` (or `MERCS_R12_SCENES`),
/// every AI slot `fighter_start::inside` names:
///
/// - **R18c's move B** (`MERCS_R18D_SPOT=x,z` in metres, else the search's
///   first spot standing clear): its take-off flown by
///   `fighter_start::take_off` (the climb out along its ring as `ClimbOut`
///   flies it, then once round the ring) and judged by
///   `fighter_start::fault` (R18b's check, then every tick nothing above its
///   ground within its own size), with its nearest approach;
/// - **the search's choice** (`fighter_start::search`) and how many spots
///   standing clear failed before it;
/// - **the runtime itself**, under the columns' patrol, climb and course,
///   spawn placement beside and the clear rule `Fighters` against
///   `Geometry` (the authored start, the control), flown
///   `MERCS_R18D_TICKS` ticks (9,000): where its first step put it, and
///   every tick it climbs or circles while it waits, its root's nearest
///   approach to anything above the ground it lifted from, the ticks within
///   its size of something and the ticks inside a box or behind a surface.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_fighter_inside_scenery_takes_off_clean() {
    use mercs_sim::craft_patrol::{CraftPatrol, Patrol};
    use mercs_sim::fighter_start;
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let only = std::env::var("MERCS_R12_SCENES").ok();
    let spot: Option<(f32, f32)> = std::env::var("MERCS_R18D_SPOT").ok().map(|s| {
        let v: Vec<f32> = s
            .split(',')
            .map(|p| p.trim().parse().expect("x,z in metres"))
            .collect();
        (v[0] * 100.0, v[1] * 100.0)
    });
    let ticks: usize = std::env::var("MERCS_R18D_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(9_000);
    let mut fighters = 0;
    let mut inside = 0;
    let mut clean = 0;
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(mut run) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            continue;
        };
        let rt = &run.runtime;
        if (0..rt.ai.len()).any(|slot| fighter_start::inside(rt, slot).is_some()) {
            with_relief(&bytes, scene, &mut run);
        }
        let rt = &run.runtime;
        let found: Vec<(usize, usize)> = (0..rt.ai.len())
            .filter_map(|slot| fighter_start::inside(rt, slot).map(|c| (slot, c)))
            .collect();
        fighters += rt
            .ai
            .iter()
            .filter(|a| {
                mercs_sim::craft_patrol::is_fighter(
                    a.mech.spec.actor_class,
                    a.mech.spec.collision_radius,
                )
            })
            .count();
        for &(slot, collider) in &found {
            inside += 1;
            let mech = &rt.ai[slot].mech;
            let p = mech.position;
            println!(
                "{scene}\tslot {slot}\t{}\tradius {:.1} m\tat ({:.1}, {:.1}, {:.1}) m heading {:.1}\tstarts inside {}",
                run.labels[slot],
                mech.spec.collision_radius / 100.0,
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                mech.heading_degrees,
                collider_name(&bytes, scene, &run, collider)
            );
            let search = fighter_start::search(rt, slot);
            let b = spot.map_or_else(
                || search.first_clear.as_ref().map(|c| c.at),
                |(x, z)| {
                    Some(Vector3 {
                        x,
                        y: mercs_sim::craft_patrol::scenery_top_under(
                            &rt.scenery,
                            &rt.scenery_polygons,
                            x,
                            z,
                            p.y + mercs_sim::support::SUPPORT_BAND,
                        ),
                        z,
                    })
                },
            );
            if let Some(first) = &search.first_clear {
                println!(
                    "{scene}\tslot {slot} the first spot standing clear (R18c's move B): {:.1} m at bearing {:.1} degrees (+x is 90), ({:.1}, {:.1}) m",
                    first.ring / 100.0,
                    first.bearing_degrees,
                    first.at.x / 100.0,
                    first.at.z / 100.0
                );
            }
            if let Some(b) = b {
                let (line, _) = take_off_line(&bytes, scene, &run, slot, b);
                println!("{scene}\tslot {slot} move B {line}");
            }
            match &search.chosen {
                Some(chosen) => {
                    clean += 1;
                    let (line, ok) = take_off_line(&bytes, scene, &run, slot, chosen.at);
                    assert!(ok, "the chosen spot's take-off is clean");
                    println!(
                        "{scene}\tslot {slot} the search's choice, {:.1} m at bearing {:.1} degrees, after {} spots standing clear whose take-off was not: {line}",
                        chosen.ring / 100.0,
                        chosen.bearing_degrees,
                        search.flown
                    );
                    // The nearest other actor's start to it, in plan.
                    let others = std::iter::once(("player".to_owned(), rt.pilots[0].mech.position))
                        .chain(rt.ai.iter().enumerate().filter(|(s, _)| *s != slot).map(
                            |(s, a)| (format!("slot {s} {}", run.labels[s]), a.mech.position),
                        ));
                    if let Some((who, d)) = others
                        .map(|(who, q)| (who, (q.x - chosen.at.x).hypot(q.z - chosen.at.z)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                    {
                        println!(
                            "{scene}\tslot {slot} the nearest other actor's start to it: {who}, {:.1} m",
                            d / 100.0
                        );
                    }
                }
                None => println!(
                    "{scene}\tslot {slot} no spot within 300 m takes off cleanly ({} standing clear flown)",
                    search.flown
                ),
            }
            // The runtime itself, before (Geometry: the authored start)
            // and after (Fighters).
            for clear in [SpawnClear::Geometry, SpawnClear::Fighters] {
                let mut flown = assemble_clear(&bytes, scene, clear).expect("assembles again");
                with_relief(&bytes, scene, &mut flown);
                let rt = &mut flown.runtime;
                rt.craft_patrol = CraftPatrol::ClimbOut;
                rt.craft_climb = mercs_sim::craft_climb::CraftClimb::AtItsRate;
                rt.craft_course = mercs_sim::craft_course::CraftCourse::Prompt;
                let input = MechInput::default();
                let size = rt.ai[slot].mech.spec.collision_radius;
                let boxes = spawn_beside::boxes(rt);
                let mut field = None;
                let mut least: Option<(f32, usize, usize, Vector3)> = None;
                let (mut near, mut in_box, mut watched) = (0, 0, 0);
                let mut first = None;
                for tick in 0..ticks {
                    rt.step(&input);
                    let mech = &rt.ai[slot].mech;
                    let q = mech.position;
                    if tick == 0 {
                        first = Some(q);
                    }
                    let field = *field.get_or_insert(q.y);
                    let waiting = matches!(
                        rt.craft_patrols.get(slot),
                        Some(Patrol::Climbing(..) | Patrol::Flying(_))
                    );
                    if !waiting || mech.destroyed {
                        continue;
                    }
                    watched += 1;
                    if let Some((collider, d)) = fighter_start::body_nearest(
                        rt,
                        q,
                        field + fighter_start::UNDERFOOT,
                        3.0 * size,
                    ) {
                        if d < size {
                            near += 1;
                        }
                        if least.is_none_or(|(l, ..)| d < l) {
                            least = Some((d, collider, tick, q));
                        }
                    }
                    let lifted = q.y + 1.0;
                    if boxes.iter().any(|&i| {
                        let t = &rt.scenery[i];
                        q.x > t.min.x
                            && q.x < t.max.x
                            && lifted > t.min.y
                            && lifted < t.max.y
                            && q.z > t.min.z
                            && q.z < t.max.z
                    }) {
                        in_box += 1;
                    }
                }
                let moved = flown
                    .runtime
                    .spawns_moved_beside
                    .iter()
                    .find(|m| m.slot.ai() == Some(slot))
                    .and_then(|m| m.to);
                let p0 = first.unwrap_or(p);
                println!(
                    "{scene}\tslot {slot} flown under {clear:?}: {}; after its first step at ({:.1}, {:.1}, {:.1}) m; {watched} ticks climbing or circling of {ticks}: within its size of something on {near}, inside a box on {in_box}; nearest {}",
                    moved.map_or_else(
                        || "not moved".to_owned(),
                        |to| format!(
                            "moved to ({:.1}, {:.1}, {:.1}) m",
                            to.x / 100.0,
                            to.y / 100.0,
                            to.z / 100.0
                        )
                    ),
                    p0.x / 100.0,
                    p0.y / 100.0,
                    p0.z / 100.0,
                    least.map_or_else(
                        || "nothing within three sizes".to_owned(),
                        |(d, c, t, q)| format!(
                            "{:.2} m from {} at tick {t} ({:.1}, {:.1}, {:.1}) m",
                            d / 100.0,
                            collider_name(&bytes, scene, &flown, c),
                            q.x / 100.0,
                            q.y / 100.0,
                            q.z / 100.0
                        )
                    )
                );
                if clear == SpawnClear::Fighters {
                    assert!(
                        search.chosen.is_none() || (near == 0 && in_box == 0),
                        "{scene} slot {slot}: the moved fighter's flown take-off is clean"
                    );
                }
            }
        }
    }
    println!(
        "fighters: {fighters}; starting inside scenery {inside}; a clean take-off found for {clean}"
    );
}
