//! **`mou1scn1`'s dish arms collide as they are drawn** (`RULE` 113, ADR
//! 0234; the owner's flight of 2026-12-06, his Catapult stopped by arm B's
//! box at tick 9848, "a static object at speed 17.07, normal y 0.00", 2 m
//! short of its north face at z -447.59 m and 40 m from the drawn arm).
//!
//! Each of the dish's four arms (`S_1FOCLA` to `D`, `MOU1ARE1` keys 14, 16,
//! 18 and 12) is drawn as one thin sloped slab and, as both original builds
//! box it, collides as the whole box round its slope. Under `RULE` 113 (both
//! columns) it collides as its drawn triangles; a Custom ruleset whose
//! slender boxes are `Boxed` keeps both builds' box, the control here. The
//! mission is assembled as a flight assembles it (`assembly::start`), the
//! player in the Catapult he flew; the world is the archive's (his flight
//! stood on the remade dish's sheet, which `sheet-stand` proved equal to
//! the drawn surface here).
//!
//! Archive tests: `MERCS_PRJ` names the archive. `DISH_ARMS_DUMP=<dir>`
//! writes the plan grid the picture is drawn from (`grid.tsv`).
//!
//! ```text
//! cargo test --release -p mercs-session --test dish_arms -- --ignored --nocapture
//! ```

#[cfg(feature = "instruments")]
use std::fmt::Write as _;

use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset, SlenderBoxes};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The arms' and the mount's and the station's placements: `MOU1ARE1`'s
/// authored keys.
const ARM_A: i16 = 14;
const ARM_B: i16 = 16;
const ARM_C: i16 = 18;
const ARM_D: i16 = 12;
const MOUNT: i16 = 7;
const STATION: i16 = 9;

/// Both builds' world box round a slender box: Enhanced's rules but for
/// `RULE` 113's column, a Custom ruleset (the control).
fn boxed() -> Ruleset {
    Ruleset {
        rules: Rules {
            slender_boxes: SlenderBoxes::Boxed,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// `mou1scn1` as a flight under `ruleset` starts it, the player in the
/// Catapult, powered up: the runtime and the world it was built from.
fn mission(bytes: &[u8], ruleset: Ruleset) -> (MissionRuntime, MissionWorld) {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec!["mou1scn1".to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("mou1scn1");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &Some("catapult".to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    runtime.match_options.collision_damage = false;
    runtime.pilots[0].mech.power.state = mercs_sim::movement::power::RUNNING;
    (runtime, world)
}

/// The scenery index of `MOU1ARE1`'s placement `key`.
fn piece(world: &MissionWorld, key: i16) -> usize {
    let found: Vec<usize> = (0..world.scenery_keys.len())
        .filter(|&i| world.scenery_keys[i] == ("MOU1ARE1".to_owned(), key))
        .collect();
    assert_eq!(found.len(), 1, "MOU1ARE1:{key}");
    found[0]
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

/// The height of the highest of `faces` straight over `(x, z)`.
fn top_of(faces: &[[Vector3; 3]], x: f32, z: f32) -> Option<f32> {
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
        best = Some(best.map_or(y, |b| b.max(y)));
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
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(handle) = runtime.actor_handles[index] {
        runtime.world.set_position(handle, at);
    }
}

/// His ground where the box stopped him, the remade dish's sheet: 407.7 m
/// (the flight's log and s-dish's model).
const HIS_GROUND: f32 = 40_770.0;

/// **His walk**: the Catapult stood on the ground 20 m north of arm B's box
/// face, at his track's `x` (128.65 m), heading south (180 degrees, the
/// jolt's normal `+z` met head on), and walked at full throttle for six
/// seconds. Under the world box (the control) it is stopped at the face, as
/// he was; under Enhanced's and Classic's rules it walks on under the arm,
/// past the old face by more than 8 m, and meets nothing.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn his_walk_is_stopped_by_the_box_and_passes_under_the_drawn_arm() {
    let bytes = archive();
    let face_z = -44_759.0f32;
    let x_line = 12_865.0f32;
    for (label, ruleset, stopped) in [
        ("Boxed", boxed(), true),
        ("Enhanced", Ruleset::ENHANCED, false),
        ("Classic", Ruleset::CLASSIC, false),
    ] {
        let (mut runtime, world) = mission(&bytes, ruleset);
        let arm_b = piece(&world, ARM_B);
        let target = runtime.scenery[arm_b];
        assert!(
            (target.max.z - face_z).abs() < 2.0,
            "arm B's box face at {}",
            target.max.z
        );
        // His ground there: the remade dish's sheet, 407.7 m up, which
        // the archive's world (its own dish, 35 m and more lower here) lacks;
        // laid as a floor along his line, from 20 m north of the face to 22
        // m south of it.
        let floor = mercs_sim::support::SupportBox {
            min_x: x_line - 1_000.0,
            max_x: x_line + 1_000.0,
            min_z: face_z - 2_200.0,
            max_z: face_z + 3_000.0,
            top: HIS_GROUND,
        };
        let mut boxes = runtime.support.boxes().to_vec();
        boxes.push(floor);
        let polygons = runtime.support.polygons().to_vec();
        let relief = runtime.support.relief().cloned();
        runtime.support = mercs_sim::support::SupportSurface::new(boxes, polygons);
        runtime.support.set_relief(relief);
        let (x, z) = (x_line, face_z + 2_000.0);
        let start = Vector3 {
            x,
            y: HIS_GROUND,
            z,
        };
        place(&mut runtime, start, 180.0);
        let walk = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        let (mut collisions, mut farthest) = (0u64, start.z);
        for _ in 0..(6 * 182) {
            collisions += runtime.step(&walk).world_collisions;
            farthest = farthest.min(runtime.pilots[0].mech.position.z);
        }
        let end = runtime.pilots[0].mech.position;
        let spec = &runtime.pilots[0].mech.spec;
        println!(
            "{label}: from ({:.2}, {:.2}, {:.2}) m south 6 s: at ({:.2}, {:.2}, {:.2}) m, farthest z {:.2} m, \
             {collisions} world collisions (the Catapult: sweep height {:.2} m over its feet, radius {:.2} m, \
             rest {:.2} m)",
            start.x / 100.0,
            start.y / 100.0,
            start.z / 100.0,
            end.x / 100.0,
            end.y / 100.0,
            end.z / 100.0,
            farthest / 100.0,
            (spec.vertical_extent - spec.rest_height) / 100.0,
            spec.collision_radius / 100.0,
            spec.rest_height / 100.0,
        );
        if stopped {
            assert!(collisions > 0, "{label}: stopped by something");
            assert!(
                farthest > face_z,
                "{label}: stopped short of the box face, farthest {farthest}"
            );
        } else {
            assert!(
                farthest < face_z - 800.0,
                "{label}: walked on under the arm past the old face, farthest {farthest}"
            );
        }
    }
}

/// **A shot through the empty box passes; one at the slab hits.** Against
/// arm B's own collider: a level shot at the Catapult's sweep height over
/// the ground along his line, through the box's empty north part, is
/// stopped under the world box and passes under the rule; a shot dropped
/// through the middle of the drawn slab is stopped under both, and one
/// fired up at its underside too.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_shot_passes_the_empty_box_and_meets_the_slab() {
    let bytes = archive();
    let (control, control_world) = mission(&bytes, boxed());
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let (drawn, world) = mission(&bytes, ruleset);
        assert_eq!(world.scenery_keys, control_world.scenery_keys);
        for key in [ARM_A, ARM_B, ARM_C, ARM_D] {
            let index = piece(&world, key);
            let faces = polygons(&drawn, index);
            assert!(!faces.is_empty(), "{label} {key}: drawn");
            assert!(polygons(&control, index).is_empty(), "{key}: boxed");
            let target = drawn.scenery[index];
            let boxed_target = control.scenery[index];
            assert_eq!(
                (
                    target.min,
                    target.max,
                    target.sphere_centre,
                    target.sphere_radius
                ),
                (
                    boxed_target.min,
                    boxed_target.max,
                    boxed_target.sphere_centre,
                    boxed_target.sphere_radius
                ),
                "{label} {key}: the same box and sphere"
            );
            // The middle of its drawn top.
            let up = mercs_app::slender_boxes::upward(&faces);
            let n = (up.len() * 3) as f32;
            let (cx, cz) = up
                .iter()
                .flatten()
                .fold((0.0, 0.0), |(x, z), p| (x + p.x / n, z + p.z / n));
            let top = top_of(&up, cx, cz).expect("the drawn top over its middle");
            let hits = |runtime: &MissionRuntime, from: Vector3, to: Vector3| {
                mercs_sim::projectiles::segment_hit(
                    from,
                    to,
                    &runtime.scenery[index],
                    &runtime.scenery_polygons,
                )
                .map(|hit| hit.distance)
            };
            let down = (
                Vector3 {
                    x: cx,
                    y: target.max.y + 1_000.0,
                    z: cz,
                },
                Vector3 {
                    x: cx,
                    y: target.min.y - 1_000.0,
                    z: cz,
                },
            );
            let rise = (
                Vector3 {
                    x: cx,
                    y: target.min.y - 1_000.0,
                    z: cz,
                },
                Vector3 {
                    x: cx,
                    y: target.max.y + 1_000.0,
                    z: cz,
                },
            );
            for (name, (from, to)) in [("dropped", down), ("fired up", rise)] {
                assert!(hits(&control, from, to).is_some(), "{key} {name}: the box");
                let hit = hits(&drawn, from, to).expect("the slab");
                // The hit's distance is along the segment, in world units.
                let y = from.y + (to.y - from.y).signum() * hit;
                println!(
                    "{label} arm {key}: a shot {name} at ({:.1}, {:.1}) m meets the slab at {:.2} m (drawn top {:.2} m; the box {:.2} to {:.2} m)",
                    cx / 100.0,
                    cz / 100.0,
                    y / 100.0,
                    top / 100.0,
                    target.min.y / 100.0,
                    target.max.y / 100.0
                );
                if name == "dropped" {
                    assert!(
                        (y - top).abs() < 5.0,
                        "{key}: met at the drawn top, {y} for {top}"
                    );
                } else {
                    assert!(
                        y < top && y > top - 1_000.0,
                        "{key}: met at the underside, {y}"
                    );
                }
            }
        }
        // His line through arm B's empty north part.
        let arm_b = piece(&world, ARM_B);
        let (x, z0, z1) = (12_865.0f32, -43_000.0f32, -47_000.0f32);
        let y = HIS_GROUND + 654.0;
        let from = Vector3 { x, y, z: z0 };
        let to = Vector3 { x, y, z: z1 };
        let through = |runtime: &MissionRuntime| {
            mercs_sim::projectiles::segment_hit(
                from,
                to,
                &runtime.scenery[arm_b],
                &runtime.scenery_polygons,
            )
        };
        println!(
            "{label}: a level shot at {:.2} m along x {:.2} m from z {:.0} to {:.0} m: boxed {:?}, drawn {:?}",
            y / 100.0,
            x / 100.0,
            z0 / 100.0,
            z1 / 100.0,
            through(&control).map(|h| h.distance),
            through(&drawn).map(|h| h.distance)
        );
        assert!(through(&control).is_some(), "the box stops it");
        assert!(
            through(&drawn).is_none(),
            "{label}: it passes under the arm"
        );
    }
}

/// **A body let down onto arm A lands on its drawn top.** Over the middle
/// of arm A's drawn top the world box's top holds a Mech up 100 m and more
/// above the slab (the control); under the rule the support there is the
/// drawn top, and the Catapult let go 3 m over it comes to rest on the
/// slab, far under the box's top and far over the dish below. The station
/// holds a Mech up as it did, and every piece of scenery but the four arms
/// and the mount they carry is the same collider under both.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_body_lands_on_the_drawn_arm_and_the_rest_is_unchanged() {
    let bytes = archive();
    let (control, control_world) = mission(&bytes, boxed());
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let (mut drawn, world) = mission(&bytes, ruleset);
        // The four arms and the mount they carry (`RULE` 113's second
        // step).
        let arms: Vec<usize> = [ARM_A, ARM_B, ARM_C, ARM_D, MOUNT]
            .iter()
            .map(|&k| piece(&world, k))
            .collect();
        let mut selected = world.slender_boxes.clone();
        selected.sort_unstable();
        let mut expected = arms.clone();
        expected.sort_unstable();
        assert_eq!(
            selected, expected,
            "{label}: the four arms and the mount, and nothing else"
        );
        assert!(control_world.slender_boxes.is_empty());
        assert_eq!(drawn.scenery.len(), control.scenery.len());
        for i in 0..drawn.scenery.len() {
            if arms.contains(&i) {
                continue;
            }
            // Its polygons' place in the shared array moves past the arms'.
            let bare = |t: mercs_sim::projectiles::Target| mercs_sim::projectiles::Target {
                polygons: None,
                ..t
            };
            assert_eq!(
                bare(drawn.scenery[i]),
                bare(control.scenery[i]),
                "{label}: piece {i} unchanged"
            );
            assert_eq!(
                polygons(&drawn, i),
                polygons(&control, i),
                "{label}: piece {i}'s polygons"
            );
        }
        // A flying path's lift (`RULE` 109) reads the support's polygons:
        // the same profiles under both.
        assert_eq!(drawn.path_tasks.len(), control.path_tasks.len());
        for (a, b) in drawn.path_tasks.iter().zip(&control.path_tasks) {
            assert_eq!(a.clearance, b.clearance, "{label}: a path's lift");
        }
        println!(
            "{label}: {} path tasks, their lifts unchanged",
            drawn.path_tasks.len()
        );
        {
            let index = piece(&world, STATION);
            let t = drawn.scenery[index];
            assert!(t.polygons.is_none(), "the station: still a box");
            let (x, z) = ((t.min.x + t.max.x) / 2.0, (t.min.z + t.max.z) / 2.0);
            assert_eq!(
                drawn.support.height_at(x, z, t.max.y + 100.0),
                control.support.height_at(x, z, t.max.y + 100.0),
                "the station: held up as before"
            );
        }
        let arm_a = piece(&world, ARM_A);
        let faces = polygons(&drawn, arm_a);
        let up = mercs_app::slender_boxes::upward(&faces);
        let target = drawn.scenery[arm_a];
        let (x, z) = (
            (target.min.x + target.max.x) / 2.0,
            (target.min.z + target.max.z) / 2.0,
        );
        let top = top_of(&up, x, z).expect("arm A's top over its middle");
        let held_box = control.support.height_at(x, z, target.max.y + 100.0);
        let held_drawn = drawn.support.height_at(x, z, top + 100.0);
        println!(
            "{label} arm A at ({:.1}, {:.1}) m: the box holds a Mech at {:.2} m, the drawn arm at {:.2} m (its top {:.2} m)",
            x / 100.0,
            z / 100.0,
            held_box / 100.0,
            held_drawn / 100.0,
            top / 100.0
        );
        assert!((held_box - target.max.y).abs() < 1.0, "the box's top");
        assert!((held_drawn - top).abs() < 1.0, "{label}: the drawn top");
        assert!(
            target.max.y - top > 5_000.0,
            "the box stands 50 m and more over it"
        );
        place(
            &mut drawn,
            Vector3 {
                x,
                y: top + 300.0,
                z,
            },
            0.0,
        );
        let idle = MechInput::default();
        let mut lowest = f32::MAX;
        for _ in 0..182 {
            let _ = drawn.step(&idle);
            lowest = lowest.min(drawn.pilots[0].mech.position.y);
        }
        let end = drawn.pilots[0].mech.position;
        let under = top_of(&up, end.x, end.z);
        println!(
            "{label}: let go 3 m over arm A's top, after 1 s at ({:.2}, {:.2}, {:.2}) m, lowest {:.2} m; the drawn top under it {:?} m; the dish under it {:.2} m",
            end.x / 100.0,
            end.y / 100.0,
            end.z / 100.0,
            lowest / 100.0,
            under.map(|y| y / 100.0),
            drawn.support.height_below(end.x, end.z, end.y - 100.0) / 100.0
        );
        let on = under.expect("still over the arm");
        assert!(
            (end.y - on).abs() < 150.0,
            "{label}: on the drawn top, {} for {on}",
            end.y
        );
        assert!(
            target.max.y - end.y > 5_000.0,
            "{label}: far under the box's top"
        );
    }
}

/// **Whether an arm can be destroyed, and what it leaves.** Each arm's
/// static (its `GT` record), if it has one: destroyed under the rule, its
/// drawn top stops holding a Mech up and its collider is gone, as a box's
/// is.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_destroyed_arm_holds_nothing_up() {
    let bytes = archive();
    let (mut drawn, world) = mission(&bytes, Ruleset::ENHANCED);
    for key in [ARM_A, ARM_B, ARM_C, ARM_D] {
        let index = piece(&world, key);
        let has_static = drawn
            .scenery_statics
            .get(index)
            .copied()
            .flatten()
            .is_some();
        let faces = polygons(&drawn, index);
        let up = mercs_app::slender_boxes::upward(&faces);
        let n = (up.len() * 3) as f32;
        let (cx, cz) = up
            .iter()
            .flatten()
            .fold((0.0, 0.0), |(x, z), p| (x + p.x / n, z + p.z / n));
        let top = top_of(&up, cx, cz).expect("the top");
        let before = drawn.support.height_at(cx, cz, top + 50.0);
        let destroyed = drawn.destroy_static_for_review(index);
        let after = drawn.support.height_at(cx, cz, top + 50.0);
        println!(
            "arm {key}: a static behind it {has_static}; destroyed {destroyed}; held at {:.2} m before, {:.2} m after (top {:.2} m)",
            before / 100.0,
            after / 100.0,
            top / 100.0
        );
        assert!((before - top).abs() < 1.0);
        if destroyed {
            assert!((after - top).abs() > 100.0, "arm {key}: its top is gone");
            assert!(drawn.scenery_removed.contains(&index));
        } else {
            assert_eq!(before, after);
        }
    }
}

/// The height of the lowest of `faces` straight under or over `(x, z)`.
fn bottom_of(faces: &[[Vector3; 3]], x: f32, z: f32) -> Option<f32> {
    faces
        .iter()
        .filter_map(|f| top_of(std::slice::from_ref(f), x, z))
        .reduce(f32::min)
}

/// The cells of a `n`-square grid on the target's footprint, at their
/// centres.
fn cells(t: &mercs_sim::projectiles::Target, n: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for i in 0..n {
        for j in 0..n {
            out.push((
                t.min.x + (i as f32 + 0.5) * (t.max.x - t.min.x) / n as f32,
                t.min.z + (j as f32 + 0.5) * (t.max.z - t.min.z) / n as f32,
            ));
        }
    }
    out
}

/// **The mount the arms carry collides as it is drawn** (`RULE` 113's
/// second step; the owner, 2026-12-06, of the mount: "Change it too").
/// Its collider is its own closed mesh, wound out, under the same box and
/// sphere; the arms' colliders are what the first step gave them.
/// - **Landing**: over the place on its drawn top where the box's top
///   stands highest over it, the box holds a Mech up at its top (the
///   control); under the rule the Catapult let go 3 m over the drawn top
///   rests on it.
/// - **Shots**: a shot dropped through a corner of the box over which
///   nothing is drawn is stopped by the box and passes under the rule; one
///   dropped at the middle of the drawn top meets it.
/// - **Rising under it**: a body rising (as a jump jet lifts it) under the
///   place where the drawn underside stands highest over the box's floor is
///   stopped at the box's floor, or lower, by the boxes (the control), and
///   at the drawn underside under the rule.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_mount_collides_as_it_is_drawn() {
    let bytes = archive();
    let (mut control, control_world) = mission(&bytes, boxed());
    let mount = piece(&control_world, MOUNT);
    assert!(polygons(&control, mount).is_empty(), "boxed");
    // A second of the mission run, as the drawn one runs its landing
    // before its body rises (a body placed in the mission's first ticks
    // does not move).
    for _ in 0..182 {
        let _ = control.step(&MechInput::default());
    }
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let (mut drawn, world) = mission(&bytes, ruleset);
        assert_eq!(piece(&world, MOUNT), mount);
        let faces = polygons(&drawn, mount);
        let shape = mercs_app::slender_boxes::measure(&faces).expect("drawn");
        println!(
            "{label} the mount: {} triangles, closed {}, hull share {:.4}, encloses {:.0} m3",
            faces.len(),
            shape.closed,
            shape.hull_share(),
            shape.enclosed_volume / 1e6
        );
        assert!(
            shape.closed && shape.enclosed_volume > 0.0,
            "closed, wound out"
        );
        let t = drawn.scenery[mount];
        let c = control.scenery[mount];
        assert_eq!(
            (
                t.min,
                t.max,
                t.sphere_centre,
                t.sphere_radius,
                t.contributes_support
            ),
            (
                c.min,
                c.max,
                c.sphere_centre,
                c.sphere_radius,
                c.contributes_support
            ),
            "{label}: the same box and sphere"
        );
        // The arms: their colliders the first step's.
        for key in [ARM_A, ARM_B, ARM_C, ARM_D] {
            let index = piece(&world, key);
            let faces = polygons(&drawn, index);
            let shape = mercs_app::slender_boxes::measure(&faces).expect("an arm");
            assert!(mercs_app::slender_boxes::selects(&shape), "{key}");
            assert_eq!(faces.len(), 12, "{label} {key}: its slab");
        }
        let up = mercs_app::slender_boxes::upward(&faces);
        // **Landing**: the place where the box's top stands highest over
        // the drawn top, with the drawn top under the Catapult's radius
        // all round it.
        let radius = drawn.pilots[0].mech.spec.collision_radius;
        let (x, z, top) = cells(&t, 24)
            .into_iter()
            .filter_map(|(x, z)| {
                let top = top_of(&up, x, z)?;
                let round = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
                round
                    .iter()
                    .all(|(dx, dz)| top_of(&up, x + dx * radius, z + dz * radius).is_some())
                    .then_some((x, z, top))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .expect("a place on the drawn top");
        // What a Mech coming down from over the box meets first.
        let held_box = control.support.height_below(x, z, t.max.y + 100.0);
        let held_drawn = drawn.support.height_below(x, z, t.max.y + 100.0);
        println!(
            "{label} the mount at ({:.1}, {:.1}) m: the box holds a Mech at {:.2} m, the drawn top at {:.2} m (its top {:.2} m)",
            x / 100.0,
            z / 100.0,
            held_box / 100.0,
            held_drawn / 100.0,
            top / 100.0
        );
        assert!((held_box - t.max.y).abs() < 1.0, "the box's top");
        assert!((held_drawn - top).abs() < 1.0, "{label}: the drawn top");
        assert!(
            t.max.y - top > 1_000.0,
            "the box stands 10 m and more over it"
        );
        place(
            &mut drawn,
            Vector3 {
                x,
                y: top + 300.0,
                z,
            },
            0.0,
        );
        let idle = MechInput::default();
        for _ in 0..182 {
            let _ = drawn.step(&idle);
        }
        let end = drawn.pilots[0].mech.position;
        let under = top_of(&up, end.x, end.z);
        println!(
            "{label}: let go 3 m over the mount's drawn top, after 1 s at ({:.2}, {:.2}, {:.2}) m; the drawn top under it {:?} m",
            end.x / 100.0,
            end.y / 100.0,
            end.z / 100.0,
            under.map(|y| y / 100.0)
        );
        let on = under.expect("still over the mount");
        assert!(
            (end.y - on).abs() < 150.0,
            "{label}: on the drawn top, {} for {on}",
            end.y
        );
        assert!(t.max.y - end.y > 1_000.0, "{label}: under the box's top");
        // **Shots**: through an empty corner of the box, and at the middle
        // of the drawn top.
        let hits = |runtime: &MissionRuntime, x: f32, z: f32| {
            mercs_sim::projectiles::segment_hit(
                Vector3 {
                    x,
                    y: t.max.y + 1_000.0,
                    z,
                },
                Vector3 {
                    x,
                    y: t.min.y - 1_000.0,
                    z,
                },
                &runtime.scenery[mount],
                &runtime.scenery_polygons,
            )
            .map(|hit| t.max.y + 1_000.0 - hit.distance)
        };
        let corners: Vec<(f32, f32)> = cells(&t, 24)
            .into_iter()
            .filter(|&(x, z)| top_of(&faces, x, z).is_none())
            .collect();
        assert!(!corners.is_empty(), "the box has empty corners");
        let (ex, ez) = corners[0];
        println!(
            "{label}: {} of 576 cells of the box's footprint have nothing drawn over them; a shot dropped at ({:.1}, {:.1}) m: boxed {:?}, drawn {:?}",
            corners.len(),
            ex / 100.0,
            ez / 100.0,
            hits(&control, ex, ez).map(|y| y / 100.0),
            hits(&drawn, ex, ez).map(|y| y / 100.0)
        );
        for &(ex, ez) in &corners {
            assert!(hits(&control, ex, ez).is_some(), "the box stops it");
            assert!(
                hits(&drawn, ex, ez).is_none(),
                "{label}: it passes the empty corner"
            );
        }
        // At the drawn shape: where the body landed.
        let met = hits(&drawn, x, z).expect("the drawn top");
        let boxed_met = hits(&control, x, z).expect("the box's top");
        println!(
            "{label}: a shot dropped at ({:.1}, {:.1}) m meets the mount at {:.2} m (drawn top {:.2} m; boxed {:.2} m)",
            x / 100.0,
            z / 100.0,
            met / 100.0,
            top / 100.0,
            boxed_met / 100.0
        );
        assert!((met - top).abs() < 5.0, "{label}: met at the drawn top");
        assert!((boxed_met - t.max.y).abs() < 5.0, "the box's top");
        // **Rising under it**: where the drawn underside stands highest
        // over the box's floor, with the underside over the Catapult's
        // radius all round it.
        let (ux, uz, underside) = cells(&t, 24)
            .into_iter()
            .filter_map(|(x, z)| {
                let under = bottom_of(&faces, x, z)?;
                let round = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
                round
                    .iter()
                    .all(|(dx, dz)| bottom_of(&faces, x + dx * radius, z + dz * radius).is_some())
                    .then_some((x, z, under))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .expect("an underside");
        let clearance =
            drawn.pilots[0].mech.spec.vertical_extent - drawn.pilots[0].mech.spec.rest_height;
        let rise = |runtime: &mut MissionRuntime| -> (f32, u64) {
            // The body's sweep point 20 m under the box's floor, rising at
            // 30 world units a tick (55 m/s, enough for 130 m).
            let at = Vector3 {
                x: ux,
                y: t.min.y - 2_000.0 - clearance,
                z: uz,
            };
            place(runtime, at, 0.0);
            runtime.pilots[0].mech.motion_y.velocity = 30.0;
            let (mut highest, mut collisions) = (at.y, 0u64);
            for _ in 0..(2 * 182) {
                collisions += runtime.step(&idle).world_collisions;
                highest = highest.max(runtime.pilots[0].mech.position.y);
            }
            (highest + clearance, collisions)
        };
        let (boxed_top, boxed_hits) = rise(&mut control);
        let (drawn_top, drawn_hits) = rise(&mut drawn);
        let start = t.min.y - 2_000.0;
        let in_boxes: Vec<i16> = [ARM_A, ARM_B, ARM_C, ARM_D]
            .into_iter()
            .filter(|&k| {
                let b = control.scenery[piece(&world, k)];
                (b.min.x..=b.max.x).contains(&ux)
                    && (b.min.z..=b.max.z).contains(&uz)
                    && (b.min.y..=b.max.y).contains(&start)
            })
            .collect();
        println!(
            "{label}: the start (sweep point {:.2} m) inside arms' boxes {in_boxes:?}",
            start / 100.0
        );
        println!(
            "{label}: a body rising under ({:.1}, {:.1}) m (the drawn underside {:.2} m, the box's floor {:.2} m): its sweep point rose to {:.2} m boxed ({boxed_hits} collisions), {:.2} m drawn ({drawn_hits} collisions); the Catapult's radius {:.2} m",
            ux / 100.0,
            uz / 100.0,
            underside / 100.0,
            t.min.y / 100.0,
            boxed_top / 100.0,
            drawn_top / 100.0,
            radius / 100.0
        );
        assert!(
            underside - t.min.y > 500.0,
            "the underside 5 m and more over the floor"
        );
        assert!(
            boxed_top <= t.min.y + 50.0,
            "the boxes stop it at the floor or lower"
        );
        assert!(
            drawn_top <= underside + 50.0 && drawn_top > underside - radius - 300.0,
            "{label}: stopped at the drawn underside, {drawn_top} for {underside}"
        );
        assert!(drawn_top > t.min.y + 200.0, "{label}: past the box's floor");
        assert!(drawn_hits > 0, "{label}: it met the underside");
        assert!(
            boxed_hits > 0 && boxed_top > t.min.y - 1_000.0,
            "the box's floor stops it"
        );
    }
}

/// **A destroyed mount holds nothing up; a mount whose arms are destroyed
/// hangs where it was**, as a box did (scenery does not fall).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_destroyed_mount_and_the_mount_without_its_arms() {
    let bytes = archive();
    let (mut drawn, world) = mission(&bytes, Ruleset::ENHANCED);
    let mount = piece(&world, MOUNT);
    let faces = polygons(&drawn, mount);
    let up = mercs_app::slender_boxes::upward(&faces);
    // The highest place on its drawn top.
    let (cx, cz, top) = cells(&drawn.scenery[mount], 24)
        .into_iter()
        .filter_map(|(x, z)| Some((x, z, top_of(&up, x, z)?)))
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .expect("the top");
    let held = |r: &MissionRuntime| r.support.height_at(cx, cz, top + 50.0);
    let before = held(&drawn);
    assert!((before - top).abs() < 1.0);
    let mut arms_destroyed = Vec::new();
    for key in [ARM_A, ARM_B, ARM_C, ARM_D] {
        arms_destroyed.push(drawn.destroy_static_for_review(piece(&world, key)));
    }
    let without_arms = held(&drawn);
    let mount_removed = drawn.scenery_removed.contains(&mount);
    println!(
        "the arms destroyed {arms_destroyed:?}: the mount removed with them {mount_removed}; held at {:.2} m before, {:.2} m after (top {:.2} m)",
        before / 100.0,
        without_arms / 100.0,
        top / 100.0
    );
    if !mount_removed {
        assert_eq!(before, without_arms, "it hangs where it was");
    }
    let has_static = drawn
        .scenery_statics
        .get(mount)
        .copied()
        .flatten()
        .is_some();
    let destroyed = drawn.destroy_static_for_review(mount);
    let after = held(&drawn);
    println!(
        "the mount: a static behind it {has_static}; destroyed {destroyed}; held at {:.2} m after (top {:.2} m)",
        after / 100.0,
        top / 100.0
    );
    if destroyed || mount_removed {
        assert!((after - top).abs() > 100.0, "its top is gone");
    } else {
        assert_eq!(before, after);
    }
}

/// **The picture's grid**: over the dish, every metre, the ground and
/// whether a body standing on it (its sweep point 14 m, and the Catapult's
/// 6.54 m, over the ground) is inside an arm's or the mount's collider,
/// boxed and drawn. Written with `DISH_ARMS_DUMP`.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_plan_grid() {
    let Ok(dir) = std::env::var("DISH_ARMS_DUMP") else {
        return;
    };
    let bytes = archive();
    let (control, world) = mission(&bytes, boxed());
    let (drawn, _) = mission(&bytes, Ruleset::ENHANCED);
    let body = drawn.pilots[0].mech.spec.vertical_extent - drawn.pilots[0].mech.spec.rest_height;
    let pieces: Vec<(i16, usize)> = [ARM_A, ARM_B, ARM_C, ARM_D, MOUNT, STATION]
        .iter()
        .map(|&k| (k, piece(&world, k)))
        .collect();
    let hulls: Vec<Option<mercs_app::slender_boxes::Hull>> = pieces
        .iter()
        .map(|&(_, i)| mercs_app::slender_boxes::Hull::of(&polygons(&drawn, i)))
        .collect();
    let inside_box = |t: &mercs_sim::projectiles::Target, p: Vector3| {
        p.x >= t.min.x
            && p.x <= t.max.x
            && p.y >= t.min.y
            && p.y <= t.max.y
            && p.z >= t.min.z
            && p.z <= t.max.z
    };
    let mut out = String::from("x\tz\tground\tboxed14\tboxed_body\tdrawn14\tdrawn_body\n");
    let mut z = -88_000.0f32;
    while z <= -20_000.0 {
        let mut x = 4_000.0f32;
        while x <= 64_000.0 {
            if let Some(g) = control.support.terrain_top(x, z) {
                let mut flags = [false; 4];
                for (h, height) in [1_400.0f32, body].into_iter().enumerate() {
                    let p = Vector3 {
                        x,
                        y: g + height,
                        z,
                    };
                    for (j, &(_, i)) in pieces.iter().enumerate() {
                        if inside_box(&control.scenery[i], p) {
                            flags[h] = true;
                        }
                        let in_drawn = match &hulls[j] {
                            Some(hull) => hull.contains(p),
                            None => inside_box(&drawn.scenery[i], p),
                        };
                        if in_drawn {
                            flags[2 + h] = true;
                        }
                    }
                }
                let _ = writeln!(
                    out,
                    "{:.0}\t{:.0}\t{:.2}\t{}\t{}\t{}\t{}",
                    x / 100.0,
                    z / 100.0,
                    g / 100.0,
                    u8::from(flags[0]),
                    u8::from(flags[1]),
                    u8::from(flags[2]),
                    u8::from(flags[3])
                );
            }
            x += 100.0;
        }
        z += 100.0;
    }
    std::fs::write(format!("{dir}/grid.tsv"), out).expect("the grid");
    let mut boxes = String::from("key\tminx\tmaxx\tminz\tmaxz\tminy\tmaxy\n");
    for &(k, i) in &pieces {
        let t = control.scenery[i];
        let _ = writeln!(
            boxes,
            "{k}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            t.min.x / 100.0,
            t.max.x / 100.0,
            t.min.z / 100.0,
            t.max.z / 100.0,
            t.min.y / 100.0,
            t.max.y / 100.0
        );
    }
    std::fs::write(format!("{dir}/boxes.tsv"), boxes).expect("the boxes");
    println!("the body's sweep height {:.2} m", body / 100.0);
}
