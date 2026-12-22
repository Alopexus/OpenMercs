//! **A boxed piece with an opening in the air collides as it is drawn, its
//! open shells from both sides** (`RULE` 123, ADR 0245; the owner, of `RULE`
//! 120's next step on checklist 4: "Go on.").
//!
//! Here: the census of the 108 scenes and the 13 MercNet maps that placed
//! the rule's floor and its classes (every piece with an opening and a free
//! floor, why each is taken or left boxed, what a lower floor would add, the
//! openings of the selected pieces against the Mechs' widths), and what a
//! Mech, a shot and an AI pilot meet at the selected tanks on legs.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test open_boxes -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mercs_app::open_boxes::{self, OpenBoxes};
use mercs_app::sealed_boxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{PolygonRange, Target, segment_hit};

/// Updates a second.
const SECOND: usize = 182;

type Closure = Vec<(String, Vec<u8>)>;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The world as a flight under `ruleset` assembles it, its open boxes as
/// `open` says (`None`: the flight's own), at `RULE` 123's floor (`RULE`
/// 131's lowered one is its own census, `open_floor.rs`).
fn world(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    ruleset: Ruleset,
    open: Option<OpenBoxes>,
) -> MissionWorld {
    let rules = FlightRules::of(ruleset);
    let flight = mercs_session::world_repair::options(&rules);
    let options = mercs_app::world_repairs::AssembleOptions {
        open_boxes: open.unwrap_or(flight.open_boxes),
        open_floor: mercs_app::open_boxes::OpenFloor::Wide,
        ..flight
    };
    mercs_app::world::assemble_with(bytes, closure, options)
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
fn drawn(world: &MissionWorld, pair: &(String, i16)) -> Vec<[Vector3; 3]> {
    let Some(range) = world.placement_faces.get(pair) else {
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

fn every_world(bytes: &[u8]) -> Vec<(String, Closure)> {
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    let mut worlds: Vec<(String, Closure)> =
        mercs_assets::mission_runtime::mission_scenes(&resources)
            .into_iter()
            .map(|scene| {
                let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
                (scene, closure)
            })
            .collect();
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    for map_path in mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path)) {
        let map = mercs_assets::mwm::MercNetMap::read(&map_path).expect("the map");
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let closure = mercs_assets::mission_runtime::closure_of(&layered, &map.scene());
        worlds.push((map.scene(), closure));
    }
    worlds
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

/// Each shell's box (its triangles' corners).
fn shell_boxes(triangles: &[[Vector3; 3]], seal: &sealed_boxes::Seal) -> Vec<(Vector3, Vector3)> {
    seal.shells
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
        .collect()
}

/// **What `RULE` 123 selects, piece by piece; the classes it leaves boxed;
/// what a lower floor would add; the openings against the Mechs.** In
/// every scene and map: both presets select the same pieces, the box
/// selects none, and `RULE` 113's and `RULE` 120's selections are as they
/// were. Every standing kind-0 or kind-1 piece with a shell that is not
/// sealed and at least 250 m2 of free floor is classed (the first that
/// holds): an exposed loop at the floor (a doorway, a foot on a slope); a
/// box no taller than the least sweep; free floor under a roof a Mech
/// walking under is lifted onto; free floor under a thin roof a jump under
/// stands a Mech on; under the floor; selected. The selection is
/// [`EXPECTED`]. For each selected piece, the least gap in plan between two
/// of its shells that come down below the least sweep (its openings at the
/// floor) against the narrowest and widest Mech's collision diameter.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_open_boxes_selected() {
    let bytes = archive();
    let worlds = every_world(&bytes);
    let keys = |w: &MissionWorld, list: &[usize]| -> Vec<(String, i16)> {
        list.iter().map(|&i| w.scenery_keys[i].clone()).collect()
    };
    let mut chosen = BTreeSet::new();
    // (free floor, label, class)
    let mut census: Vec<(f64, String, &str)> = Vec::new();
    let mut gaps: Vec<(String, Vec<f32>)> = Vec::new();
    let mut narrow: BTreeSet<String> = BTreeSet::new();
    for (scene, closure) in &worlds {
        let enhanced = world(&bytes, closure, Ruleset::ENHANCED, None);
        let classic = world(&bytes, closure, Ruleset::CLASSIC, None);
        let boxed = world(&bytes, closure, Ruleset::ENHANCED, Some(OpenBoxes::Boxed));
        assert_eq!(
            keys(&enhanced, &enhanced.open_boxes),
            keys(&classic, &classic.open_boxes),
            "{scene}: both presets"
        );
        assert!(boxed.open_boxes.is_empty(), "{scene}: boxed selects none");
        assert_eq!(
            keys(&enhanced, &enhanced.slender_boxes),
            keys(&boxed, &boxed.slender_boxes),
            "{scene}: RULE 113's as it was"
        );
        assert_eq!(
            keys(&enhanced, &enhanced.sealed_boxes),
            keys(&boxed, &boxed.sealed_boxes),
            "{scene}: RULE 120's as it was"
        );
        let names = placements(&bytes, closure);
        let label = |pair: &(String, i16)| {
            format!(
                "{scene}:{}:{}:{}",
                pair.0,
                pair.1,
                names.get(pair).map_or("?", |(n, _)| n.as_str())
            )
        };
        for pair in keys(&enhanced, &enhanced.open_boxes) {
            chosen.insert(label(&pair));
        }
        for (i, target) in boxed.scenery.iter().enumerate() {
            let pair = &boxed.scenery_keys[i];
            if target.polygons.is_some()
                || !names.get(pair).is_some_and(|(_, k)| matches!(k, 0 | 1))
            {
                continue;
            }
            let moved = boxed.path_tasks.iter().any(|task| {
                task.resource.eq_ignore_ascii_case(&pair.0) && task.subtree.contains(&pair.1)
            });
            let triangles = drawn(&boxed, pair);
            if moved
                || mercs_app::slender_boxes::measure(&triangles)
                    .is_some_and(|s| mercs_app::slender_boxes::selects(&s))
            {
                continue;
            }
            let Some(seal) = sealed_boxes::seal_measured(&triangles) else {
                continue;
            };
            if seal.sealed || seal.free_floor < 250.0 {
                continue;
            }
            let form = sealed_boxes::open_form(&triangles, &seal);
            let over =
                sealed_boxes::overhead(&triangles, &form.faces, &form.support).expect("drawn");
            let class = if seal.shells.iter().any(|s| s.exposed_at_floor > 0) {
                "an exposed loop at the floor"
            } else if f64::from(seal.max.y - seal.min.y) <= sealed_boxes::ROOF {
                "no taller than the least sweep"
            } else if over.lift_floor > 0.0 {
                "lifts a Mech walking under a roof"
            } else if over.jump_floor > 0.0 {
                "stands a Mech jumping under a thin roof"
            } else if seal.free_floor < open_boxes::OPEN_FLOOR {
                "under the floor"
            } else {
                "selected"
            };
            assert_eq!(
                class == "selected",
                open_boxes::select(&triangles).is_some(),
                "{}",
                label(pair)
            );
            if class == "selected" {
                // The openings at the floor: the shells that come down below
                // the least sweep, the least gap between two in plan.
                let boxes: Vec<(Vector3, Vector3)> = shell_boxes(&triangles, &seal)
                    .into_iter()
                    .filter(|(lo, _)| f64::from(lo.y - seal.min.y) < sealed_boxes::ROOF)
                    .collect();
                // Each such shell's gap to its nearest such shell: the
                // openings a Mech meets at the floor.
                let mut nearest: Vec<f32> = (0..boxes.len())
                    .map(|a| {
                        (0..boxes.len())
                            .filter(|&b| b != a)
                            .map(|b| {
                                let dx =
                                    (boxes[b].0.x - boxes[a].1.x).max(boxes[a].0.x - boxes[b].1.x);
                                let dz =
                                    (boxes[b].0.z - boxes[a].1.z).max(boxes[a].0.z - boxes[b].1.z);
                                dx.max(0.0).hypot(dz.max(0.0))
                            })
                            .fold(f32::MAX, f32::min)
                    })
                    .collect();
                nearest.sort_by(f32::total_cmp);
                nearest.dedup_by(|a, b| (*a - *b).abs() < 1.0);
                gaps.push((label(pair), nearest));
            }
            census.push((seal.free_floor, label(pair), class));
        }
    }
    census.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    println!(
        "pieces with an opening and at least 250 m2 of free floor ({}):",
        census.len()
    );
    for (free, label, class) in &census {
        println!("  {label}: {free:.0} m2, {class}");
    }
    for floor in [open_boxes::OPEN_FLOOR, 1_000.0, 500.0, 250.0] {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for (free, _, class) in &census {
            if *free >= floor {
                *by.entry(class).or_default() += 1;
            }
        }
        let would: Vec<&str> = census
            .iter()
            .filter(|(free, _, class)| {
                *free >= floor && (*class == "selected" || *class == "under the floor")
            })
            .map(|(_, label, _)| label.as_str())
            .collect();
        println!(
            "at {floor:.0} m2: {by:?}; would select ({}): {would:?}",
            would.len()
        );
    }
    let mut widths: Vec<(f32, String)> = mercs_assets::mission_runtime::spawnable_mechs(&bytes)
        .into_iter()
        .filter_map(|m| {
            mercs_assets::mission_runtime::chassis_actor_data(&bytes, &m.chassis)
                .map(|d| (2.0 * d.collision_radius, m.chassis))
        })
        .collect();
    widths.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (narrowest, widest) = (widths[0].clone(), widths[widths.len() - 1].clone());
    println!(
        "collision diameters: narrowest {} {:.2} m, widest {} {:.2} m",
        narrowest.1,
        narrowest.0 / 100.0,
        widest.1,
        widest.0 / 100.0
    );
    for (label, nearest) in &gaps {
        let between: Vec<f32> = nearest
            .iter()
            .copied()
            .filter(|g| *g > narrowest.0 && *g < widest.0)
            .collect();
        println!(
            "  {label}: each shell at the floor to its nearest, the distinct gaps {:?} m{}",
            nearest
                .iter()
                .map(|g| (g / 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            if between.is_empty() {
                String::new()
            } else {
                format!("  <- {between:?} between the narrowest and the widest Mech")
            }
        );
        // Check 1's pieces: the behaviour test walks the widest Mech
        // through them.
        if !between.is_empty() {
            narrow.insert(label.clone());
        }
    }
    let chosen: Vec<String> = chosen.into_iter().collect();
    println!("selected under RULE 123 ({}): {chosen:?}", chosen.len());
    let classed: BTreeSet<&str> = census
        .iter()
        .filter(|(_, _, class)| *class == "selected")
        .map(|(_, label, _)| label.as_str())
        .collect();
    assert_eq!(
        chosen.iter().map(String::as_str).collect::<BTreeSet<_>>(),
        classed,
        "the world selects what the census does"
    );
    assert_eq!(chosen, EXPECTED, "the selection, piece by piece");
    println!(
        "selected pieces with an opening at the floor between the narrowest and the widest Mech ({}): {narrow:?}",
        narrow.len()
    );
}

/// **`RULE` 123's selection** (scene, resource, key, `POLY`): the two
/// families of tank on legs.
const EXPECTED: &[&str] = &[
    "iva2scn1:IVA2ARE2:2:S_BLPGTA",
    "iva2scn1:IVA2ARE2:5:S_BLPGTA",
    "iva2scn1:IVA2ARE2:8:S_BLPGTA",
    "iva4scn1:IVA4ARE2:2:S_BLPGTA",
    "iva4scn1:IVA4ARE2:5:S_BLPGTA",
    "iva4scn1:IVA4ARE2:8:S_BLPGTA",
    "mcc4scn1:MCC4ARE2:4:S_BLPGTB",
    "mcc4scn1:MCC4ARE2:7:S_BLPGTB",
    "mcc7scn1:MCC4ARE2:4:S_BLPGTB",
    "mcc7scn1:MCC4ARE2:7:S_BLPGTB",
];

/// Both builds' world box round a piece with an opening: Enhanced's rules
/// but for `RULE` 123's column, a Custom ruleset (the control).
fn boxed() -> Ruleset {
    Ruleset {
        rules: Rules {
            open_boxes: mercs_campaign::ruleset::OpenBoxes::Boxed,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    }
}

/// `scene` as a flight under `ruleset` starts it, the player in `chassis`,
/// powered up, collision damage off: the runtime, its world, and the
/// scenery index of the first standing piece of `poly`.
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
        })
        .unwrap_or_else(|| panic!("{scene} has a {poly}"));
    (runtime, world, index)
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

/// The ground under `(x, z)`: the highest surface 10 m over the box's
/// floor and under (the tank's own faces all stand higher).
fn ground(runtime: &MissionRuntime, x: f32, z: f32, floor: f32) -> f32 {
    runtime.support.height_below(x, z, floor + 1_000.0)
}

/// The highest of `faces` over `(x, z)`, if any.
fn top_over(faces: &[[Vector3; 3]], x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in faces {
        let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
        if area.abs() <= f32::EPSILON {
            continue;
        }
        let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
        let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
        let w = 1.0 - u - v;
        if u < 0.0 || v < 0.0 || w < 0.0 {
            continue;
        }
        let y = u * a.y + v * b.y + w * c.y;
        best = Some(best.map_or(y, |b| b.max(y)));
    }
    best
}

/// What a walk did: the farthest it came along `x`, its world collisions,
/// how far it was ever stood over the ground under it inside the box.
struct Walk {
    farthest: f32,
    collisions: u64,
    lifted: f32,
    drift: f32,
}

/// Pilot 0 walked along `x` from `start` at full throttle, east or west,
/// for `seconds`.
fn walk(
    runtime: &mut MissionRuntime,
    target: &Target,
    start: Vector3,
    east: bool,
    seconds: usize,
) -> Walk {
    place(runtime, start, if east { 90.0 } else { 270.0 });
    let input = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let mut out = Walk {
        farthest: start.x,
        collisions: 0,
        lifted: 0.0,
        drift: 0.0,
    };
    for _ in 0..seconds * SECOND {
        out.collisions += runtime.step(&input).world_collisions;
        let p = runtime.pilots[0].mech.position;
        out.drift = out.drift.max((p.z - start.z).abs());
        out.farthest = if east {
            out.farthest.max(p.x)
        } else {
            out.farthest.min(p.x)
        };
        if p.x > target.min.x && p.x < target.max.x && p.z > target.min.z && p.z < target.max.z {
            out.lifted = out
                .lifted
                .max(p.y - ground(runtime, p.x, p.z, target.min.y));
        }
    }
    out
}

#[derive(Default)]
struct Pass {
    near_unstick: usize,
    world_contacts: usize,
    under: usize,
}

/// **The four ways the form can go wrong, at the two tanks on legs**
/// (`S_BLPGTA`, open underneath 21.8 m up, in `iva2scn1` and `iva4scn1`;
/// `S_BLPGTB`, 14.1 m up, in `mcc4scn1` and `mcc7scn1`), under the box (a
/// Custom ruleset), Enhanced and Classic:
///
/// 1. **Not held, thrown or sunk**: the Catapult and the Atlas walk under the
///    tank between its legs along the line clear of them nearest the
///    middle, west to east and east to west, 15 m outside to through, with
///    no world collision and never stood more than 1 m over the ground; a
///    leg stops the Catapult walking at it.
/// 2. **Support**: under the tank no Mech is stood on it (as 1); a Catapult
///    let down 3 m over the tank's top at the middle rests on its drawn top.
/// 3. **A shot from inside**: up from 3 m over the floor at the middle,
///    through the opening, it stops on the tank's inner face (one-sided, as
///    `RULE` 120's form, it would pass out of the top); level from the
///    tank's middle, it stops on the inner face of its wall (one-sided, it
///    passes). A shot 3 m up along the clear line passes; at a leg it stops.
/// 4. **The AI**: the scene's first enemy AI Mech put 25 m west of the box
///    on the clear line, the player 15 m east of it, 40 s: no more seconds of
///    unstick within 15 m of the box, nor of contact with the world there,
///    than under the box (1 s of slack). In all four scenes that pilot stands
///    where it is put (it travels 0 m in 40 s, boxed and drawn, as
///    `tra1scn1`'s did for `RULE` 120), so this part measures nothing yet;
///    the avoidance probe is the same `segment_hit` the shots here test.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_a_mech_a_shot_and_an_ai_meet_at_a_tank_on_legs() {
    let bytes = archive();
    for (scene, poly) in [
        ("iva2scn1", "S_BLPGTA"),
        ("iva4scn1", "S_BLPGTA"),
        ("mcc4scn1", "S_BLPGTB"),
        ("mcc7scn1", "S_BLPGTB"),
    ] {
        let mut control: Option<(f32, f32)> = None;
        for (label, ruleset) in [
            ("Boxed", boxed()),
            ("Enhanced", Ruleset::ENHANCED),
            ("Classic", Ruleset::CLASSIC),
        ] {
            let drawn_rule = label != "Boxed";
            let (mut runtime, world, index) = mission(&bytes, scene, ruleset, "catapult", poly);
            let target = runtime.scenery[index];
            assert_eq!(target.polygons.is_some(), drawn_rule, "{scene} {label}");
            assert_eq!(world.open_boxes.contains(&index), drawn_rule);
            let floor = target.min.y;
            let triangles = drawn(&world, &world.scenery_keys[index]);
            let seal = sealed_boxes::seal_measured(&triangles).expect("drawn");
            let shells = shell_boxes(&triangles, &seal);
            // The legs: the shells that come down to the floor.
            let legs: Vec<(Vector3, Vector3)> = shells
                .iter()
                .copied()
                .filter(|(lo, _)| lo.y - floor < 100.0)
                .collect();
            let tank = shells
                .iter()
                .copied()
                .max_by(|a, b| (a.1.x - a.0.x).total_cmp(&(b.1.x - b.0.x)))
                .expect("a shell");
            // The line along x clear of the legs by 3 m, nearest the middle.
            let mut best = (f32::MIN, target.min.z);
            let mut z = target.min.z + 300.0;
            while z < target.max.z - 300.0 {
                let gap = legs
                    .iter()
                    .map(|(lo, hi)| (lo.z - z).max(z - hi.z))
                    .fold(f32::MAX, f32::min);
                let middle = -(z - (target.min.z + target.max.z) / 2.0).abs();
                if gap > 300.0 && middle > best.0 {
                    best = (middle, z);
                }
                z += 50.0;
            }
            let z = best.1;
            let (west, east) = (target.min.x - 1_500.0, target.max.x + 1_500.0);
            // 1 and 2: walks under, both ways, the Catapult and the Atlas.
            for chassis in ["catapult", "atlas", "mauler"] {
                let (mut runtime, _, _) = mission(&bytes, scene, ruleset, chassis, poly);
                for east_bound in [true, false] {
                    let from = if east_bound { west } else { east };
                    let start = point(from, ground(&runtime, from, z, floor), z);
                    let w = walk(&mut runtime, &target, start, east_bound, 14);
                    let through = if east_bound {
                        w.farthest > target.max.x + 500.0
                    } else {
                        w.farthest < target.min.x - 500.0
                    };
                    println!(
                        "{scene} {poly} {label} {chassis} {}: at z {:.2} m (box x {:.2}..{:.2} m): farthest x {:.2} m, {} world collisions, stood at most {:.2} m over the ground inside the box, through {through}",
                        if east_bound { "east" } else { "west" },
                        z / 100.0,
                        target.min.x / 100.0,
                        target.max.x / 100.0,
                        w.farthest / 100.0,
                        w.collisions,
                        w.lifted / 100.0
                    );
                    if drawn_rule {
                        assert!(through, "{scene} {label} {chassis}: walks under the tank");
                        assert_eq!(w.collisions, 0, "{scene} {label} {chassis}");
                        assert!(w.lifted <= 100.0, "{scene} {label} {chassis}: lifted");
                        assert!(w.drift <= 100.0, "{scene} {label} {chassis}: pushed aside");
                    } else {
                        assert!(!through, "{scene} {label} {chassis}: the box stops it");
                    }
                }
            }
            // A leg stops the Catapult walking at it (the first leg, from
            // the side it is nearest).
            let leg = legs[0];
            let lz = (leg.0.z + leg.1.z) / 2.0;
            let lx = (leg.0.x + leg.1.x) / 2.0;
            let from_east = lx > (target.min.x + target.max.x) / 2.0;
            let start_x = if from_east { east } else { west };
            let start = point(start_x, ground(&runtime, start_x, lz, floor), lz);
            let w = walk(&mut runtime, &target, start, !from_east, 12);
            let past = if from_east {
                w.farthest < leg.0.x
            } else {
                w.farthest > leg.1.x
            };
            println!(
                "{scene} {poly} {label}: at the leg x {:.2}..{:.2} z {:.2}..{:.2} m: farthest x {:.2} m, {} world collisions, past it {past}, pushed aside at most {:.2} m, stood at most {:.2} m over the ground",
                leg.0.x / 100.0,
                leg.1.x / 100.0,
                leg.0.z / 100.0,
                leg.1.z / 100.0,
                w.farthest / 100.0,
                w.collisions,
                w.drift / 100.0,
                w.lifted / 100.0
            );
            assert!(!past, "{scene} {label}: a leg stops the Catapult");
            assert!(
                w.drift <= 100.0 && w.lifted <= 100.0,
                "{scene} {label}: thrown at the leg"
            );
            // 2: let down onto the top at the middle.
            let collider: Vec<[Vector3; 3]> = target
                .polygons
                .map(|r| {
                    runtime.scenery_polygons[r.start as usize..r.start as usize + r.count as usize]
                        .to_vec()
                })
                .unwrap_or_default();
            let (cx, cz) = ((tank.0.x + tank.1.x) / 2.0, (tank.0.z + tank.1.z) / 2.0);
            let support = sealed_boxes::open_form(&triangles, &seal).support;
            let top = if drawn_rule {
                top_over(&support, cx, cz).expect("a top")
            } else {
                target.max.y
            };
            place(&mut runtime, point(cx, top + 300.0, cz), 0.0);
            runtime.pilots[0].mech.supported = false;
            for _ in 0..3 * SECOND {
                let _ = runtime.step(&MechInput::default());
            }
            let rest = runtime.pilots[0].mech.position.y;
            println!(
                "{scene} {poly} {label}: let down 3 m over the top ({:.2} m): rests at {:.2} m (box top {:.2} m)",
                top / 100.0,
                rest / 100.0,
                target.max.y / 100.0
            );
            assert!(
                (rest - top).abs() <= 50.0,
                "{scene} {label}: rests on the top"
            );
            // 3: shots.
            let with = |faces: &[[Vector3; 3]]| Target {
                polygons: Some(PolygonRange {
                    start: 0,
                    count: faces.len() as u32,
                }),
                ..target
            };
            let one_sided = sealed_boxes::collider(&triangles, &seal);
            let shoot = |from: Vector3, to: Vector3| {
                (
                    segment_hit(from, to, &target, &runtime.scenery_polygons),
                    segment_hit(from, to, &with(&one_sided), &one_sided),
                )
            };
            let mid_y = (tank.0.y + tank.1.y) / 2.0;
            let cases = [
                (
                    "up through the opening",
                    point(cx, floor + 300.0, cz),
                    point(cx, target.max.y + 2_000.0, cz),
                ),
                (
                    "level from the tank's middle",
                    point(cx, mid_y, cz),
                    point(target.max.x + 2_000.0, mid_y, cz),
                ),
                (
                    "3 m up along the clear line",
                    point(west, floor + 300.0, z),
                    point(east, floor + 300.0, z),
                ),
                (
                    "3 m up at the leg",
                    point(if from_east { east } else { west }, floor + 300.0, lz),
                    point(lx, floor + 300.0, lz),
                ),
            ];
            let mut hits = Vec::new();
            for (what, from, to) in cases {
                let (hit, one) = shoot(from, to);
                let show = |h: Option<mercs_sim::projectiles::SegmentHit>| {
                    h.map_or_else(
                        || "passes".to_owned(),
                        |h| format!("stops after {:.2} m", h.distance / 100.0),
                    )
                };
                println!(
                    "{scene} {poly} {label}: a shot {what}: {}; one-sided {}",
                    show(hit),
                    show(one)
                );
                hits.push((hit, one));
            }
            if drawn_rule {
                let up = hits[0].0.expect("up through the opening: the inner face");
                assert!(
                    up.distance > tank.0.y - floor,
                    "{scene} {label}: past the opening"
                );
                assert!(hits[0].1.is_none(), "one-sided, it passes");
                assert!(
                    hits[1].0.is_some(),
                    "{scene} {label}: the wall's inner face"
                );
                assert!(hits[1].1.is_none(), "one-sided, it passes");
                assert!(hits[2].0.is_none(), "{scene} {label}: the clear line");
            } else {
                assert!(hits[2].0.is_some(), "{scene} {label}: the box stops it");
            }
            assert!(hits[3].0.is_some(), "{scene} {label}: the leg stops it");
            let _ = collider;
            // 4: the AI.
            let (mut runtime, _, _) = mission(&bytes, scene, ruleset, "catapult", poly);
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
            let ai_at = point(
                west - 1_000.0,
                ground(&runtime, west - 1_000.0, z, floor),
                z,
            );
            let player_at = point(east, ground(&runtime, east, z, floor), z);
            place(&mut runtime, player_at, 270.0);
            {
                let ai = &mut runtime.ai[slot];
                ai.mech.position = ai_at;
                ai.mech.integrated_position = ai_at;
                ai.mech.heading_degrees = 90.0;
                ai.previous_position = ai_at;
            }
            let actor = runtime.ai[slot].actor_index;
            place_actor(&mut runtime, actor, ai_at);
            let handles = [
                runtime.actor_handles[runtime.pilots[0].actor_index.expect("the player")],
                runtime.actor_handles[actor],
            ];
            let groups = [player_group.unwrap_or(0), runtime.ai[slot].group];
            for (h, g) in handles.iter().zip([groups[1], groups[0]]) {
                if let Some(h) = h {
                    runtime.world.mark_discovered(*h, g);
                    if let Some(flags) = runtime.world.flags(*h) {
                        runtime
                            .world
                            .set_flags(*h, flags | mercs_sim::sensors::ContactFlags::IDENTIFIED);
                    }
                }
            }
            let mut pass = Pass::default();
            let mut travelled = 0.0f32;
            let mut last = ai_at;
            for _ in 0..40 * SECOND {
                let _ = runtime.step(&MechInput::default());
                let ai = &runtime.ai[slot];
                let here = ai.mech.position;
                travelled += (here.x - last.x).hypot(here.z - last.z);
                last = here;
                let near = here.x > target.min.x - 1_500.0
                    && here.x < target.max.x + 1_500.0
                    && here.z > target.min.z - 1_500.0
                    && here.z < target.max.z + 1_500.0;
                if near && ai.manoeuvre.current == mercs_sim::manoeuvre::UNSTICK {
                    pass.near_unstick += 1;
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
            }
            let s = |n: usize| n as f32 / SECOND as f32;
            let end = runtime.ai[slot].mech.position;
            println!(
                "{scene} {poly} {label}: AI {slot}: unstick within 15 m of the box {:.2} s, world contact there {:.2} s, inside the box's footprint {:.2} s, travelled {:.1} m, ends at ({:.2}, {:.2}, {:.2}) m",
                s(pass.near_unstick),
                s(pass.world_contacts),
                s(pass.under),
                travelled / 100.0,
                end.x / 100.0,
                end.y / 100.0,
                end.z / 100.0
            );
            let here = (s(pass.near_unstick), s(pass.world_contacts));
            match control {
                None => control = Some(here),
                Some((unstick, contact)) => assert!(
                    here.0 <= unstick + 1.0 && here.1 <= contact + 1.0,
                    "{scene} {label}: the AI sticks at the tank ({here:?} against the box's ({unstick}, {contact}))"
                ),
            }
        }
    }
}
