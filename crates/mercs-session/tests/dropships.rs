//! **What a Mech, a shot and an AI pilot meet at a sealed box drawn as it is**
//! (`RULE` 120, ADR 0242): the DropShips of `tra1scn1` and `gra3scn1`
//! (`V_BDROPC`, a closed dome on nine legs), and, shorter, the other families
//! the threshold selects (`S_BWOLBA` in `wol2scn1`, `S_1CRIER` in
//! `rec1scn1`).
//!
//! The mission is assembled as a flight assembles it (`assembly::start`).
//! Under `RULE` 120 (both columns) a selected piece collides as its drawn
//! triangles; a Custom ruleset whose sealed boxes are `Boxed` keeps both
//! builds' box, the control here.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test dropships -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::HashMap;

use mercs_app::sealed_boxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset, SealedBoxes};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::segment_hit;

/// Updates a second.
const SECOND: usize = 182;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// Both builds' world box round a sealed box: Enhanced's rules but for
/// `RULE` 120's column, a Custom ruleset (the control).
fn boxed() -> Ruleset {
    Ruleset {
        rules: Rules {
            sealed_boxes: SealedBoxes::Boxed,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

fn rulesets() -> [(&'static str, Ruleset); 3] {
    [
        ("Boxed", boxed()),
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ]
}

/// **The ground under the piece's box**: the support's top over a 2 m grid
/// on its footprint, under its floor plus 30 m with the piece's own upward
/// faces out of the question (the lowest and highest, over the floor).
fn ground_under(runtime: &MissionRuntime, index: usize) -> (f32, f32) {
    let t = runtime.scenery[index];
    let faces = mercs_app::slender_boxes::upward(&polygons(runtime, index));
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let mut x = t.min.x;
    while x <= t.max.x {
        let mut z = t.min.z;
        while z <= t.max.z {
            let mut y = runtime.support.height_below(x, z, t.min.y + 3_000.0);
            // A face of the piece's own is not the ground: ask under it.
            while face_at(&faces, x, z, y - 1.0, y + 1.0, true).is_some() {
                y = runtime.support.height_below(x, z, y - 1.0);
            }
            lo = lo.min(y - t.min.y);
            hi = hi.max(y - t.min.y);
            z += 200.0;
        }
        x += 200.0;
    }
    (lo, hi)
}

/// `scene` as a flight under `ruleset` starts it, the player in `chassis`,
/// powered up, collision damage off: the runtime, the world it was built
/// from, and the piece of `poly` (its scenery index and key).
fn mission(
    bytes: &[u8],
    scene: &str,
    ruleset: Ruleset,
    chassis: &str,
    poly: &str,
) -> (MissionRuntime, MissionWorld, usize) {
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
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("the scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &Some(chassis.to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    runtime.match_options.collision_damage = false;
    runtime.pilots[0].mech.power.state = mercs_sim::movement::power::RUNNING;
    let names = placements(bytes, &closure);
    let index = (0..world.scenery_keys.len())
        .find(|&i| {
            names
                .get(&world.scenery_keys[i])
                .is_some_and(|(name, _)| name == poly)
                && world.path_tasks.iter().all(|task| {
                    !(task.resource.eq_ignore_ascii_case(&world.scenery_keys[i].0)
                        && task.subtree.contains(&world.scenery_keys[i].1))
                })
        })
        .unwrap_or_else(|| panic!("{scene} has a standing {poly}"));
    (runtime, world, index)
}

/// Each placement's `POLY` name and node kind.
fn placements(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> HashMap<(String, i16), (String, i16)> {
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
                (name, placement.node_kind),
            );
        }
    }
    out
}

/// A placement's drawn faces as triangles.
fn drawn(world: &MissionWorld, index: usize) -> Vec<[Vector3; 3]> {
    let Some(range) = world.placement_faces.get(&world.scenery_keys[index]) else {
        return Vec::new();
    };
    let v = |p: &mercs_render::math::Vec3| Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let mut out = Vec::new();
    for face in &world.faces[range.clone()] {
        let corners = &face.positions[..face.corners];
        for i in 1..corners.len().saturating_sub(1) {
            out.push([v(&corners[0]), v(&corners[i]), v(&corners[i + 1])]);
        }
    }
    out
}

/// The polygons of scenery piece `index`, if it carries any.
fn polygons(runtime: &MissionRuntime, index: usize) -> Vec<[Vector3; 3]> {
    runtime.scenery[index]
        .polygons
        .map(|range| {
            let start = range.start as usize;
            runtime.scenery_polygons[start..start + range.count as usize].to_vec()
        })
        .unwrap_or_default()
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

/// The height of the highest (`highest`) or lowest of `faces` straight
/// over or under `(x, z)` within `y0..y1`.
fn face_at(faces: &[[Vector3; 3]], x: f32, z: f32, y0: f32, y1: f32, highest: bool) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in faces {
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
        let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
        let w = 1.0 - u - v;
        if u < -1e-4 || v < -1e-4 || w < -1e-4 {
            continue;
        }
        let y = u * a.y + v * b.y + w * c.y;
        if y < y0 || y > y1 {
            continue;
        }
        best = Some(match best {
            None => y,
            Some(b) if highest => b.max(y),
            Some(b) => b.min(y),
        });
    }
    best
}

/// Pilot 0 put at `at`, standing still, heading `heading` degrees.
fn place(runtime: &mut MissionRuntime, at: Vector3, heading: f32) {
    {
        let pilot = &mut runtime.pilots[0];
        pilot.mech.position = at;
        pilot.mech.integrated_position = at;
        pilot.mech.heading_degrees = heading;
        pilot.mech.motion_x.velocity = 0.0;
        pilot.mech.motion_y.velocity = 0.0;
        pilot.mech.motion_z.velocity = 0.0;
        pilot.previous_position = at;
    }
    let index = runtime.pilots[0].actor_index.expect("a placed pilot");
    place_actor(runtime, index, at);
}

/// Actor `index`'s placement and world position moved to `at`.
fn place_actor(runtime: &mut MissionRuntime, index: usize, at: Vector3) {
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, at);
    }
}

/// The ground under `(x, z)` (the support's top under a point high over it,
/// the piece itself left out by asking under its floor).
fn ground(runtime: &MissionRuntime, x: f32, z: f32, under: f32) -> f32 {
    runtime.support.height_below(x, z, under)
}

/// The piece's legs and dome (a `V_BDROPC`): each shell's box, the largest
/// shell the dome.
fn shells(world: &MissionWorld, index: usize) -> (Vec<(Vector3, Vector3)>, (Vector3, Vector3)) {
    let triangles = drawn(world, index);
    let seal = sealed_boxes::seal_measured(&triangles).expect("drawn");
    let boxes: Vec<(Vector3, Vector3)> = seal
        .shells
        .iter()
        .map(|shell| {
            let mut lo = point(f32::MAX, f32::MAX, f32::MAX);
            let mut hi = point(f32::MIN, f32::MIN, f32::MIN);
            for &t in &shell.triangles {
                for c in triangles[t] {
                    lo = point(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z));
                    hi = point(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
                }
            }
            (lo, hi)
        })
        .collect();
    let dome = (0..seal.shells.len())
        .max_by_key(|&s| seal.shells[s].triangles.len())
        .expect("a shell");
    let legs = boxes
        .iter()
        .enumerate()
        .filter(|(s, _)| *s != dome)
        .map(|(_, b)| *b)
        .collect();
    (legs, boxes[dome])
}

/// A line along `x` across the box that no leg comes within 2 m of, the
/// nearest the middle.
fn clear_z(box_lo: Vector3, box_hi: Vector3, legs: &[(Vector3, Vector3)]) -> f32 {
    let mut best = (f32::MIN, box_lo.z);
    let mut z = box_lo.z + 100.0;
    while z < box_hi.z - 100.0 {
        let gap = legs
            .iter()
            .map(|(lo, hi)| (lo.z - z).max(z - hi.z))
            .fold(f32::MAX, f32::min);
        let middle = -(z - (box_lo.z + box_hi.z) / 2.0).abs();
        if gap > 200.0 && middle > best.0 {
            best = (middle, z);
        }
        z += 50.0;
    }
    best.1
}

/// What a walk did: the farthest it came along its heading's axis, its
/// world collisions, where it ended.
struct Walk {
    farthest: f32,
    collisions: u64,
    end: Vector3,
}

/// Pilot 0 walked from `start` at full throttle heading east (90) or west
/// (270) for `seconds`.
fn walk(runtime: &mut MissionRuntime, start: Vector3, east: bool, seconds: usize) -> Walk {
    place(runtime, start, if east { 90.0 } else { 270.0 });
    let input = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let mut out = Walk {
        farthest: start.x,
        collisions: 0,
        end: start,
    };
    for _ in 0..seconds * SECOND {
        out.collisions += runtime.step(&input).world_collisions;
        let x = runtime.pilots[0].mech.position.x;
        out.farthest = if east {
            out.farthest.max(x)
        } else {
            out.farthest.min(x)
        };
    }
    out.end = runtime.pilots[0].mech.position;
    out
}

const DROPSHIPS: [&str; 2] = ["tra1scn1", "gra3scn1"];

/// **A Mech walks under the dome between the legs, both ways, where the box
/// stopped it; a leg stops it; a Mech taller than the dome's underside is
/// stopped by the underside.** The Catapult (sweep 6.54 m over its feet)
/// along the line clear of the legs nearest the box's middle, west to east
/// and east to west, 12 s at full throttle from 15 m outside the box; the
/// Cicada (6.30 m, inside the 13 cm slit between a leg's top and the dome
/// over it, which the collider seats) and the Catapult at the westernmost
/// leg; the Atlas (8.18 m) under the dome.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mech_walks_under_a_dropship_and_is_stopped_by_a_leg() {
    let bytes = archive();
    for scene in DROPSHIPS {
        for (label, ruleset) in rulesets() {
            let drawn_rule = label != "Boxed";
            let (mut runtime, world, index) =
                mission(&bytes, scene, ruleset, "catapult", "V_BDROPC");
            let target = runtime.scenery[index];
            assert_eq!(target.polygons.is_some(), drawn_rule, "{scene} {label}");
            assert_eq!(world.sealed_boxes.contains(&index), drawn_rule);
            let (legs, _) = shells(&world, index);
            let z = clear_z(target.min, target.max, &legs);
            let floor = target.min.y;
            let (west, east) = (target.min.x - 1_500.0, target.max.x + 1_500.0);
            let g = ground(&runtime, west, z, floor + 3_000.0);
            let collider = polygons(&runtime, index);
            let (low, high) = ground_under(&runtime, index);
            // The ground under the box at the floor (no relief): the walk
            // is asserted; over relief it is reported.
            let flat = high < 100.0;
            println!(
                "{scene} {label}: the ground under the box {:.2} to {:.2} m over its floor",
                low / 100.0,
                high / 100.0
            );
            // The least clear height over the line under the dome.
            let mut least = f32::MAX;
            let mut x = target.min.x;
            while x <= target.max.x {
                if let Some(y) = face_at(&collider, x, z, floor + 100.0, target.max.y, false) {
                    least = least.min(y - floor);
                }
                x += 25.0;
            }
            for east_bound in [true, false] {
                let from = if east_bound { west } else { east };
                let start = point(from, ground(&runtime, from, z, floor + 3_000.0), z);
                let w = walk(&mut runtime, start, east_bound, 12);
                let through = if east_bound {
                    w.farthest > target.max.x + 500.0
                } else {
                    w.farthest < target.min.x - 500.0
                };
                println!(
                    "{scene} {label} catapult {}: from x {:.2} m at z {:.2} m (ground {:.2} m, box x {:.2}..{:.2} m): farthest x {:.2} m, end ({:.2}, {:.2}, {:.2}) m, {} world collisions, through {through}; the least clear height over the line {:.2} m",
                    if east_bound { "east" } else { "west" },
                    start.x / 100.0,
                    z / 100.0,
                    g / 100.0,
                    target.min.x / 100.0,
                    target.max.x / 100.0,
                    w.farthest / 100.0,
                    w.end.x / 100.0,
                    w.end.y / 100.0,
                    w.end.z / 100.0,
                    w.collisions,
                    least / 100.0
                );
                if flat || !drawn_rule {
                    assert_eq!(through, drawn_rule, "{scene} {label}: under the dome");
                }
                if !drawn_rule {
                    // Stopped by the box: not through, in contact.
                    assert!(w.collisions > 0, "{scene} {label}: stopped by the box");
                }
            }
            // A leg: the westernmost, from the west along its middle.
            let leg = *legs
                .iter()
                .min_by(|a, b| a.0.x.total_cmp(&b.0.x))
                .expect("a leg");
            let lz = (leg.0.z + leg.1.z) / 2.0;
            for chassis in ["catapult", "cicada"] {
                let (mut runtime, _, _) = mission(&bytes, scene, ruleset, chassis, "V_BDROPC");
                let g = ground(&runtime, west, lz, floor + 3_000.0);
                let w = walk(&mut runtime, point(west, g, lz), true, 8);
                let sweep = runtime.pilots[0].mech.spec.vertical_extent;
                let radius = runtime.pilots[0].mech.spec.collision_radius;
                println!(
                    "{scene} {label} {chassis} (sweep {:.2} m, radius {:.2} m) at the westernmost leg (x {:.2}..{:.2} m, z {:.2} m): farthest x {:.2} m, {} world collisions",
                    sweep / 100.0,
                    radius / 100.0,
                    leg.0.x / 100.0,
                    leg.1.x / 100.0,
                    lz / 100.0,
                    w.farthest / 100.0,
                    w.collisions
                );
                if drawn_rule && flat {
                    assert!(
                        w.farthest > target.min.x && w.farthest < leg.0.x,
                        "{scene} {label} {chassis}: past the box face and stopped by the leg"
                    );
                }
                assert!(w.collisions > 0, "{scene} {label} {chassis}: stopped");
            }
            // The dome's underside over the line, every 5 m.
            if drawn_rule {
                let mut profile = Vec::new();
                let mut x = target.min.x;
                while x <= target.max.x {
                    profile.push(format!(
                        "{:.0}:{}",
                        x / 100.0,
                        face_at(&collider, x, z, floor + 100.0, target.max.y, false).map_or_else(
                            || "-".to_owned(),
                            |y| format!("{:.1}", (y - floor) / 100.0)
                        )
                    ));
                    x += 500.0;
                }
                println!(
                    "    the dome's underside over the line (x m: height over the floor m): {}",
                    profile.join(" ")
                );
            }
            // The Atlas under the dome.
            let (mut runtime, _, _) = mission(&bytes, scene, ruleset, "atlas", "V_BDROPC");
            let w = walk(&mut runtime, point(west, g, z), true, 12);
            println!(
                "{scene} {label} atlas (sweep {:.2} m) along the clear line: farthest x {:.2} m, {} world collisions; the dome's underside over where it stopped {:?} m",
                runtime.pilots[0].mech.spec.vertical_extent / 100.0,
                w.farthest / 100.0,
                w.collisions,
                face_at(
                    &collider,
                    w.farthest + 900.0,
                    z,
                    floor + 100.0,
                    target.max.y,
                    false
                )
                .map(|y| (y - floor) / 100.0)
            );
        }
    }
}

/// **A shot under the dome passes; one at the dome or a leg stops on the
/// drawn face; a Mech let down on the dome rests on its drawn top; the ship
/// is still struck and destroyed.** Against the ship's own collider in the
/// runtime, the same function a shot is tested by; the let-down in the
/// simulation.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn shots_the_drawn_top_and_the_ship_as_a_target() {
    let bytes = archive();
    for scene in DROPSHIPS {
        for (label, ruleset) in rulesets() {
            let drawn_rule = label != "Boxed";
            let (mut runtime, world, index) =
                mission(&bytes, scene, ruleset, "catapult", "V_BDROPC");
            let target = runtime.scenery[index];
            let (legs, dome) = shells(&world, index);
            let z = clear_z(target.min, target.max, &legs);
            let floor = target.min.y;
            let (west, east) = (target.min.x - 1_000.0, target.max.x + 1_000.0);
            let faces = polygons(&runtime, index);
            let shot = |from: Vector3, to: Vector3| {
                segment_hit(from, to, &target, &runtime.scenery_polygons).map(|h| {
                    let d = h.distance / (to.x - from.x).hypot(to.z - from.z).max(1.0);
                    (from.x + (to.x - from.x) * d, h.normal)
                })
            };
            let under = shot(point(west, floor + 300.0, z), point(east, floor + 300.0, z));
            let leg = *legs
                .iter()
                .min_by(|a, b| a.0.x.total_cmp(&b.0.x))
                .expect("a leg");
            let lz = (leg.0.z + leg.1.z) / 2.0;
            let at_leg = shot(
                point(west, floor + 300.0, lz),
                point((leg.0.x + leg.1.x) / 2.0, floor + 300.0, lz),
            );
            let (cx, cz) = ((dome.0.x + dome.1.x) / 2.0, (dome.0.z + dome.1.z) / 2.0);
            let mid = floor + 6_000.0;
            let at_dome = shot(point(west, mid, cz), point(cx, mid, cz));
            println!(
                "{scene} {label}: a shot 3 m up under the dome {:?}; at the westernmost leg (x {:.2}..{:.2} m) stops at x {:?}; at the dome 60 m up stops at x {:?} (box face {:.2} m)",
                under.map(|(x, _)| x / 100.0),
                leg.0.x / 100.0,
                leg.1.x / 100.0,
                at_leg.map(|(x, _)| x / 100.0),
                at_dome.map(|(x, _)| x / 100.0),
                target.min.x / 100.0
            );
            if drawn_rule {
                assert!(
                    under.is_none(),
                    "{scene} {label}: under the dome a shot passes"
                );
                let (x, _) = at_leg.expect("the leg stops it");
                assert!(
                    x > leg.0.x - 100.0 && x < leg.1.x,
                    "{scene} {label}: on the leg"
                );
                let (x, n) = at_dome.expect("the dome stops it");
                let drawn_x = (target.min.x..cx).step_by_f32(10.0).find(|&x| {
                    face_at(&faces, x, cz, mid - 1.0, target.max.y + 1.0, true).is_some()
                });
                assert!(
                    x > target.min.x + 100.0,
                    "{scene} {label}: not the box face"
                );
                assert!(n.x < 0.0, "{scene} {label}: the dome's west face");
                println!(
                    "    the dome's surface over the line first from x {:?} m",
                    drawn_x.map(|x| x / 100.0)
                );
            } else {
                assert!(under.is_some() && at_leg.is_some() && at_dome.is_some());
            }
            // Let down on the dome's shoulder, 25 m east of its middle.
            let (sx, sz) = (cx + 2_500.0, cz);
            let up = mercs_app::slender_boxes::upward(&faces);
            let top = if drawn_rule {
                face_at(&up, sx, sz, floor, target.max.y + 1.0, true).expect("the dome's top")
            } else {
                target.max.y
            };
            let held = runtime.support.height_at(sx, sz, top + 100.0);
            place(&mut runtime, point(sx, top + 300.0, sz), 0.0);
            let idle = MechInput::default();
            for _ in 0..SECOND {
                let _ = runtime.step(&idle);
            }
            let end = runtime.pilots[0].mech.position;
            println!(
                "{scene} {label}: let go 3 m over the dome at ({:.2}, {:.2}) m: rests at {:.2} m; the drawn top {:.2} m, the box's top {:.2} m, the support holds at {:.2} m",
                sx / 100.0,
                sz / 100.0,
                end.y / 100.0,
                top / 100.0,
                target.max.y / 100.0,
                held / 100.0
            );
            assert!((end.y - top).abs() < 150.0, "{scene} {label}: on the top");
            if drawn_rule {
                assert!(
                    target.max.y - top > 500.0,
                    "the shoulder lies under the box's top"
                );
            }
            // The ship as a target: its static, its objectives, destroyed.
            let link = runtime.scenery_statics.get(index).copied().flatten();
            let objectives: Vec<(usize, usize)> = link.map_or_else(Vec::new, |link| {
                runtime
                    .bound
                    .iter()
                    .enumerate()
                    .flat_map(|(star, per)| {
                        per.iter()
                            .enumerate()
                            .filter(|(_, b)| b.handles().contains(&link.handle))
                            .map(move |(record, _)| (star, record))
                    })
                    .collect()
            });
            let destroyed = runtime.destroy_static_for_review(index);
            let after = runtime.support.height_at(sx, sz, top + 100.0);
            println!(
                "{scene} {label}: a static behind it {}; bound to objectives (star, record) {objectives:?}; destroyed {destroyed}; its top holds at {:.2} m after",
                link.is_some(),
                after / 100.0
            );
            if destroyed {
                assert!(runtime.scenery_removed.contains(&index));
                assert!(
                    (after - top).abs() > 100.0,
                    "{scene} {label}: its top is gone"
                );
            }
        }
    }
}

/// `f32` ranges stepped (for the dome's surface search).
trait StepF32 {
    fn step_by_f32(self, step: f32) -> Box<dyn Iterator<Item = f32>>;
}

impl StepF32 for std::ops::Range<f32> {
    fn step_by_f32(self, step: f32) -> Box<dyn Iterator<Item = f32>> {
        let (start, end) = (self.start, self.end);
        let n = ((end - start) / step).max(0.0) as usize;
        Box::new((0..n).map(move |i| start + i as f32 * step))
    }
}

/// What an AI pilot did near a piece.
#[derive(Default)]
struct Pass {
    unstick: usize,
    near_unstick: usize,
    world_contacts: usize,
    under: usize,
    travelled: f32,
    nearest_player: f32,
    states: HashMap<i16, usize>,
}

/// **An AI pilot near or under a selected piece does not stick.** For each
/// family the threshold selects (one scene each), twice: across, the
/// scene's first enemy AI Mech put 25 m west of the piece's box on its
/// middle line and the player 60 m east of it; and at a corner, the AI 20 m
/// west of the box's south-west corner and 15 m in, the player 60 m south of
/// it and 15 m in, so the AI's way to the player cuts the corner. The player
/// stands; both are made known to each other; 40 s. Counted: the AI's
/// seconds in the unstick (manoeuvre 10) in all and within 15 m of the box,
/// its updates in contact with the world (not an actor) within 15 m of the
/// box, its updates inside the box's footprint, how far it went, how near
/// it came to the player; under the box and as drawn.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_ai_pilot_does_not_stick_at_a_selected_piece() {
    let bytes = archive();
    for (scene, poly) in [
        ("tra1scn1", "V_BDROPC"),
        ("gra3scn1", "V_BDROPC"),
        ("wol2scn1", "S_BWOLBA"),
        ("rec1scn1", "S_1CRIER"),
    ] {
        for way in ["across", "corner"] {
            let mut control: Option<(f32, f32)> = None;
            for (label, ruleset) in [("Boxed", boxed()), ("Enhanced", Ruleset::ENHANCED)] {
                let (mut runtime, _world, index) =
                    mission(&bytes, scene, ruleset, "catapult", poly);
                let target = runtime.scenery[index];
                let cz = (target.min.z + target.max.z) / 2.0;
                let floor = target.min.y;
                let player_group = runtime
                    .actor_handles
                    .get(runtime.pilots[0].actor_index.expect("the player"))
                    .copied()
                    .flatten()
                    .and_then(|h| runtime.world.actors.get(i32::from(h.slot())))
                    .map(|a| a.group as u8);
                let Some(slot) = (0..runtime.ai.len()).find(|&k| {
                    let ai = &runtime.ai[k];
                    Some(ai.group) != player_group && ai.mech.spec.vertical_extent > 300.0
                }) else {
                    println!("{scene}: no enemy AI Mech");
                    continue;
                };
                let on_ground = |runtime: &MissionRuntime, x: f32, z: f32| {
                    point(x, ground(runtime, x, z, floor + 3_000.0), z)
                };
                let (ai_at, player_at, ai_heading, player_heading) = if way == "across" {
                    (
                        on_ground(&runtime, target.min.x - 2_500.0, cz),
                        on_ground(&runtime, target.max.x + 6_000.0, cz),
                        90.0,
                        270.0,
                    )
                } else {
                    (
                        on_ground(&runtime, target.min.x - 2_000.0, target.min.z + 1_500.0),
                        on_ground(&runtime, target.min.x + 1_500.0, target.min.z - 6_000.0),
                        135.0,
                        315.0,
                    )
                };
                place(&mut runtime, player_at, player_heading);
                {
                    let ai = &mut runtime.ai[slot];
                    ai.mech.position = ai_at;
                    ai.mech.integrated_position = ai_at;
                    ai.mech.heading_degrees = ai_heading;
                    ai.previous_position = ai_at;
                }
                let actor = runtime.ai[slot].actor_index;
                place_actor(&mut runtime, actor, ai_at);
                // Each known to the other.
                let handles = [
                    runtime.actor_handles[runtime.pilots[0].actor_index.expect("the player")],
                    runtime.actor_handles[actor],
                ];
                let groups = [player_group.unwrap_or(0), runtime.ai[slot].group];
                for (h, g) in handles.iter().zip([groups[1], groups[0]]) {
                    if let Some(h) = h {
                        runtime.world.mark_discovered(*h, g);
                        if let Some(flags) = runtime.world.flags(*h) {
                            runtime.world.set_flags(
                                *h,
                                flags | mercs_sim::sensors::ContactFlags::IDENTIFIED,
                            );
                        }
                    }
                }
                let mut pass = Pass {
                    nearest_player: f32::MAX,
                    ..Pass::default()
                };
                let mut last = ai_at;
                let idle = MechInput::default();
                let trace = std::env::var("AI_TRACE").is_ok_and(|v| v == scene);
                let mut was = (i16::MIN, false);
                for tick in 0..40 * SECOND {
                    let _ = runtime.step(&idle);
                    let ai = &runtime.ai[slot];
                    let here = ai.mech.position;
                    let now = (ai.manoeuvre.current, ai.collision.collided());
                    if trace && (now != was || tick % (2 * SECOND) == 0) {
                        let p = runtime.pilots[0].mech.position;
                        println!(
                            "  {way} {label} t {:.2} s AI at ({:.2}, {:.2}, {:.2}) m heading {:.1}, manoeuvre {}, collided {} with {:?}, state {}, player at ({:.2}, {:.2}) m",
                            tick as f32 / SECOND as f32,
                            here.x / 100.0,
                            here.y / 100.0,
                            here.z / 100.0,
                            ai.mech.heading_degrees,
                            now.0,
                            now.1,
                            ai.collision.partner,
                            ai.rules.state,
                            p.x / 100.0,
                            p.z / 100.0
                        );
                    }
                    was = now;
                    pass.travelled += (here.x - last.x).hypot(here.z - last.z);
                    last = here;
                    let near = here.x > target.min.x - 1_500.0
                        && here.x < target.max.x + 1_500.0
                        && here.z > target.min.z - 1_500.0
                        && here.z < target.max.z + 1_500.0;
                    if ai.manoeuvre.current == mercs_sim::manoeuvre::UNSTICK {
                        pass.unstick += 1;
                        if near {
                            pass.near_unstick += 1;
                        }
                    }
                    if near && ai.collision.collided() && ai.collision.partner.is_none() {
                        pass.world_contacts += 1;
                    }
                    if here.x > target.min.x
                        && here.x < target.max.x
                        && here.z > target.min.z
                        && here.z < target.max.z
                    {
                        pass.under += 1;
                    }
                    let p = runtime.pilots[0].mech.position;
                    pass.nearest_player =
                        pass.nearest_player.min((here.x - p.x).hypot(here.z - p.z));
                    *pass.states.entry(ai.rules.state).or_default() += 1;
                }
                let mut states: Vec<(i16, usize)> = pass.states.into_iter().collect();
                states.sort_unstable();
                let s = |n: usize| n as f32 / SECOND as f32;
                println!(
                    "{scene} {poly} {way} {label}: AI {slot} ({:.2} m sweep): unstick {:.2} s ({:.2} s within 15 m of the box), world contact within 15 m {:.2} s, inside the box's footprint {:.2} s, travelled {:.1} m, nearest the player {:.1} m, ends at ({:.2}, {:.2}, {:.2}) m (box x {:.2}..{:.2} y {:.2}..{:.2} z {:.2}..{:.2}); states (state, s) {:?}",
                    runtime.ai[slot].mech.spec.vertical_extent / 100.0,
                    s(pass.unstick),
                    s(pass.near_unstick),
                    s(pass.world_contacts),
                    s(pass.under),
                    pass.travelled / 100.0,
                    pass.nearest_player / 100.0,
                    last.x / 100.0,
                    last.y / 100.0,
                    last.z / 100.0,
                    target.min.x / 100.0,
                    target.max.x / 100.0,
                    target.min.y / 100.0,
                    target.max.y / 100.0,
                    target.min.z / 100.0,
                    target.max.z / 100.0,
                    states
                        .iter()
                        .map(|(st, n)| (*st, (s(*n) * 10.0).round() / 10.0))
                        .collect::<Vec<_>>()
                );
                // The rule adds no unstick near the piece and no contact
                // with the world there beyond the box's (the control).
                let here = (s(pass.near_unstick), s(pass.world_contacts));
                match control {
                    None => control = Some(here),
                    Some((unstick, contact)) => {
                        assert!(
                            here.0 <= unstick + 1.0 && here.1 <= contact + 1.0,
                            "{scene} {poly} {way}: the AI sticks at the piece ({here:?} against the box's ({unstick}, {contact}))"
                        );
                    }
                }
            }
        }
    }
}

/// **A trace of the Catapult's walk east under the dome** (a diagnostic):
/// every tenth of a second, where it is, its world collisions, the support
/// under it and the drawn faces over and under its feet.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn trace_the_walk_under_the_dome() {
    let bytes = archive();
    let scene = std::env::var("TRACE_SCENE").unwrap_or_else(|_| "tra1scn1".to_owned());
    let (mut runtime, world, index) =
        mission(&bytes, &scene, Ruleset::ENHANCED, "catapult", "V_BDROPC");
    let target = runtime.scenery[index];
    let (legs, _) = shells(&world, index);
    let z = std::env::var("TRACE_Z")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or_else(|| clear_z(target.min, target.max, &legs));
    let floor = target.min.y;
    let west = target.min.x - 1_500.0;
    let faces = polygons(&runtime, index);
    let g = ground(&runtime, west, z, floor + 100.0);
    if std::env::var("TRACE_RELEASE").is_ok() {
        runtime.released_scenery.insert(index);
    }
    println!(
        "relief {}, the ship's box y {:.2}..{:.2} m, the support at the start {:.2} m",
        runtime.relief.is_some(),
        target.min.y / 100.0,
        target.max.y / 100.0,
        runtime.support.height_below(west, z, target.max.y) / 100.0
    );
    place(&mut runtime, point(west, g, z), 90.0);
    let input = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    for tick in 0..12 * SECOND {
        let report = runtime.step(&input);
        let p = runtime.pilots[0].mech.position;
        if tick % 18 == 0 || report.world_collisions > 0 {
            println!(
                "t {:.2} s ({:.2}, {:.2}, {:.2}) m, heading {:.1}, collisions {}, support {:.2} m, drawn over {:?} under {:?}",
                tick as f32 / SECOND as f32,
                p.x / 100.0,
                p.y / 100.0,
                p.z / 100.0,
                runtime.pilots[0].mech.heading_degrees,
                report.world_collisions,
                runtime.support.height_below(p.x, p.z, p.y + 200.0) / 100.0,
                face_at(&faces, p.x, p.z, p.y + 10.0, target.max.y + 1.0, false).map(|y| y / 100.0),
                face_at(&faces, p.x, p.z, floor - 1.0, p.y + 10.0, true).map(|y| y / 100.0),
            );
        }
    }
}

/// **The other families, shorter**: `wol2scn1`'s `S_BWOLBA` (a 21 m mound
/// turned 45 degrees in its box) and `rec1scn1`'s `S_1CRIER` (a DropShip
/// lying on the ground). Along a line 5 m inside the box's south face:
/// the ground under the box, a level shot 3 m over the floor from the west,
/// and the Catapult walked east 12 s; under the box and as drawn.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_other_families_at_a_corner() {
    let bytes = archive();
    for (scene, poly) in [("wol2scn1", "S_BWOLBA"), ("rec1scn1", "S_1CRIER")] {
        for (label, ruleset) in rulesets() {
            let drawn_rule = label != "Boxed";
            let (mut runtime, world, index) = mission(&bytes, scene, ruleset, "catapult", poly);
            let target = runtime.scenery[index];
            assert_eq!(
                world.sealed_boxes.contains(&index),
                drawn_rule,
                "{scene} {label}"
            );
            let (low, high) = ground_under(&runtime, index);
            let z = target.min.z + 500.0;
            let floor = target.min.y;
            let west = target.min.x - 1_500.0;
            let hit = segment_hit(
                point(west, floor + 300.0, z),
                point(target.max.x + 1_500.0, floor + 300.0, z),
                &target,
                &runtime.scenery_polygons,
            )
            .map(|h| (west + h.distance) / 100.0);
            let start = point(west, ground(&runtime, west, z, floor + 3_000.0), z);
            let w = walk(&mut runtime, start, true, 12);
            println!(
                "{scene} {poly} {label}: box x {:.2}..{:.2} y {:.2}..{:.2} m; the ground under it {:.2} to {:.2} m over its floor; along z {:.2} m a shot 3 m up stops at x {hit:?}; the Catapult from x {:.2} m: farthest x {:.2} m, end y {:.2} m, {} world collisions",
                target.min.x / 100.0,
                target.max.x / 100.0,
                target.min.y / 100.0,
                target.max.y / 100.0,
                low / 100.0,
                high / 100.0,
                z / 100.0,
                start.x / 100.0,
                w.farthest / 100.0,
                w.end.y / 100.0,
                w.collisions
            );
        }
    }
}
