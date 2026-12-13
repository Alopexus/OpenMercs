//! **A sealed box's floor lowered** (`RULE` 122, ADR 0244; the owner, of
//! `RULE` 120's next step on checklist 4: "Go on.").
//!
//! `RULE` 120 draws a boxed piece whose drawn shells are sealed when its box
//! holds 5,000 m2 of floor with nothing drawn over it (`SEALED_FLOOR`);
//! `RULE` 122 lowers that to `LOWERED_FLOOR`. Here: the census of the 108
//! scenes and the 13 MercNet maps that placed the new value (every piece it
//! adds, what the next one down would add and why it is not taken), and what
//! a Mech and a shot meet at each piece it adds.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test sealed_floor -- --ignored --nocapture
//! ```

use std::collections::{BTreeSet, HashMap};

use mercs_app::open_boxes::OpenBoxes;
use mercs_app::sealed_boxes::{self, SealedBoxes, SealedFloor};
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::{Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::segment_hit;

/// Updates a second.
const SECOND: usize = 182;

type Closure = Vec<(String, Vec<u8>)>;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The world as a flight under `ruleset` assembles it, its sealed boxes and
/// its open boxes as given (`None`: the flight's own).
fn world(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    ruleset: Ruleset,
    sealed: Option<(SealedBoxes, SealedFloor)>,
) -> MissionWorld {
    let rules = FlightRules::of(ruleset);
    let flight = mercs_session::world_repair::options(&rules);
    let (sealed_boxes, sealed_floor) = sealed.unwrap_or((flight.sealed_boxes, flight.sealed_floor));
    let options = mercs_app::world_repairs::AssembleOptions {
        sealed_boxes,
        sealed_floor,
        open_boxes: OpenBoxes::Boxed,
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

/// **What `RULE` 122 selects, piece by piece, and why its floor is where it
/// is.** In every scene and map: both presets select the same pieces; at
/// `RULE` 120's floor the twelve `RULE` 120 selected; at the lowered floor
/// those and three more ([`EXPECTED`]). Of every sealed, standing, unturned
/// piece `RULE` 113 does not take with at least 600 m2 of free floor: what
/// lies over its free floor (`sealed_boxes::overhead` with its collider).
/// Every piece the lowered floor selects has no free floor under a face a
/// Mech walking under it is lifted onto; the greatest left out, `S_1BOATA`
/// (955 m2), has.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_lowered_floor_selects() {
    let bytes = archive();
    let worlds = every_world(&bytes);
    let keys = |w: &MissionWorld| -> Vec<(String, i16)> {
        w.sealed_boxes
            .iter()
            .map(|&i| w.scenery_keys[i].clone())
            .collect()
    };
    let (mut wide, mut lowered) = (BTreeSet::new(), BTreeSet::new());
    // (free floor, label, lift floor, jump floor, least clear)
    let mut below: Vec<(f64, String, f64, f64, f64)> = Vec::new();
    for (scene, closure) in &worlds {
        let enhanced = world(&bytes, closure, Ruleset::ENHANCED, None);
        let classic = world(&bytes, closure, Ruleset::CLASSIC, None);
        let at_wide = world(
            &bytes,
            closure,
            Ruleset::ENHANCED,
            Some((SealedBoxes::Drawn, SealedFloor::Wide)),
        );
        let boxed = world(
            &bytes,
            closure,
            Ruleset::ENHANCED,
            Some((SealedBoxes::Boxed, SealedFloor::Lowered)),
        );
        assert_eq!(keys(&enhanced), keys(&classic), "{scene}: both presets");
        assert!(boxed.sealed_boxes.is_empty(), "{scene}: boxed selects none");
        let names = placements(&bytes, closure);
        let label = |pair: &(String, i16)| {
            format!(
                "{scene}:{}:{}:{}",
                pair.0,
                pair.1,
                names.get(pair).map_or("?", |(n, _)| n.as_str())
            )
        };
        for pair in keys(&at_wide) {
            wide.insert(label(&pair));
        }
        for pair in keys(&enhanced) {
            lowered.insert(label(&pair));
        }
        // Every eligible sealed piece over 600 m2 of free floor: what lies
        // over that floor.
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
            let Some(seal) = sealed_boxes::seal(&triangles) else {
                continue;
            };
            if !seal.sealed || seal.free_floor < 600.0 {
                continue;
            }
            let faces = sealed_boxes::collider(&triangles, &seal);
            let over = sealed_boxes::overhead(
                &triangles,
                &faces,
                &mercs_app::slender_boxes::upward(&faces),
            )
            .expect("drawn");
            below.push((
                seal.free_floor,
                label(pair),
                over.lift_floor,
                over.jump_floor,
                over.least_clear,
            ));
        }
    }
    below.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    println!(
        "sealed, standing pieces with at least 600 m2 of free floor ({}):",
        below.len()
    );
    for (free, label, lift, jump, clear) in &below {
        println!(
            "  {label}: free floor {free:.0} m2, lifted walking under a roof {lift:.0} m2, stood on jumping under one {jump:.0} m2, least clear {clear:.2} m{}",
            if *free >= sealed_boxes::LOWERED_FLOOR {
                "  (selected)"
            } else {
                ""
            }
        );
    }
    let wide: Vec<String> = wide.into_iter().collect();
    let lowered: Vec<String> = lowered.into_iter().collect();
    println!("at RULE 120's floor ({}): {wide:?}", wide.len());
    println!("at the lowered floor ({}): {lowered:?}", lowered.len());
    assert_eq!(wide, RULE_120, "RULE 120's twelve at its floor");
    assert_eq!(lowered, EXPECTED, "the selection, piece by piece");
    // Every piece the lowered floor adds (`RULE` 120's own are its).
    for (free, label, lift, _, _) in &below {
        if *free >= sealed_boxes::LOWERED_FLOOR && *free < sealed_boxes::SEALED_FLOOR {
            assert!(
                *lift == 0.0,
                "{label}: lifts a Mech walking under it ({lift} m2)"
            );
        }
    }
    let next = below
        .iter()
        .find(|p| p.0 < sealed_boxes::LOWERED_FLOOR)
        .expect("a piece under the floor");
    assert!(next.1.ends_with(":S_1BOATA"), "{next:?}");
    assert!(next.2 > 0.0, "the next one down lifts a Mech: {next:?}");
    assert_eq!(sealed_boxes::LOWERED_FLOOR, 1_000.0);
}

/// **`RULE` 120's selection** (scene, resource, key, `POLY`).
const RULE_120: &[&str] = &[
    "gra3scn1:GRA3ARE2:1:V_BDROPC",
    "gra4scn1:GRA4ARE2:1:V_BDROPC",
    "gra5scn1:GRA5ARE2:1:V_BDROPC",
    "rec1scn1:REC1ARE3:1:S_1CRIER",
    "sig1scn1:SIG1ARE3:1:V_BDROPC",
    "sur1scn1:SUR1ARE2:1:S_1CRIER",
    "tra1scn1:TRA1ARE2:1:V_BDROPC",
    "tra2scn1:TRA2ARE2:1:V_BDROPC",
    "tra3scn1:TRA3ARE2:1:V_BDROPC",
    "tra4scn1:TRA4ARE2:1:V_BDROPC",
    "wol2scn1:WOL2ARE1:71:S_BWOLBA",
    "wol4scn1:WOL4ARE1:71:S_BWOLBA",
];

/// **`RULE` 122's selection**: `RULE` 120's and three more.
const EXPECTED: &[&str] = &[
    "gra1scn1:GRA1ARE1:13:S_1BOATB",
    "gra3scn1:GRA3ARE2:1:V_BDROPC",
    "gra4scn1:GRA4ARE2:1:V_BDROPC",
    "gra5scn1:GRA5ARE2:1:V_BDROPC",
    "iva1scn1:IVA1ARE1:31:S_BWNDPR",
    "out1scn1:OUT1ARE4:0:S_BCNTR",
    "rec1scn1:REC1ARE3:1:S_1CRIER",
    "sig1scn1:SIG1ARE3:1:V_BDROPC",
    "sur1scn1:SUR1ARE2:1:S_1CRIER",
    "tra1scn1:TRA1ARE2:1:V_BDROPC",
    "tra2scn1:TRA2ARE2:1:V_BDROPC",
    "tra3scn1:TRA3ARE2:1:V_BDROPC",
    "tra4scn1:TRA4ARE2:1:V_BDROPC",
    "wol2scn1:WOL2ARE1:71:S_BWOLBA",
    "wol4scn1:WOL4ARE1:71:S_BWOLBA",
];

/// `scene` as a flight under `ruleset` starts it, the player a Catapult,
/// powered up, collision damage off: the runtime and the scenery index of
/// the standing piece of `poly`.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset, poly: &str) -> (MissionRuntime, usize) {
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
        &Some("catapult".to_owned()),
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
    (runtime, index)
}

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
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
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, at);
    }
}

/// **A Mech and a shot pass beside each piece the lowered floor adds, where
/// `RULE` 120's floor boxed it.** For `out1scn1`'s `S_BCNTR`, `iva1scn1`'s
/// `S_BWNDPR` and `gra1scn1`'s `S_1BOATB`, a line along `x` 5 m inside the
/// box's south side: the Catapult walks it west from 15 m east of the box
/// for 12 s at full throttle, and a shot 3 m over the box's floor runs it
/// from outside to 20 m in. At `RULE` 120's floor (a Custom ruleset) the box
/// stops the shot at its side, and the Mech there or (`S_BWNDPR`'s, 7.58 m,
/// within the support's band) stands it on the box's top; lowered (Enhanced and Classic) the Mech goes at
/// least 20 m into the box, meets nothing before 20 m in (beyond, `S_1BOATB`'s
/// hull stops it) and is never stood within a metre of the box's top (`S_BWNDPR`'s low arms
/// are climbed as a box is), and the shot passes.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mech_and_a_shot_pass_beside_the_pieces_it_adds() {
    let bytes = archive();
    let wide = Ruleset {
        rules: Rules {
            sealed_floor: mercs_campaign::ruleset::SealedFloor::Wide,
            ..Rules::ENHANCED
        },
        ..Ruleset::ENHANCED
    };
    for (scene, poly) in [
        ("out1scn1", "S_BCNTR"),
        ("iva1scn1", "S_BWNDPR"),
        ("gra1scn1", "S_1BOATB"),
    ] {
        for (label, ruleset) in [
            ("RULE 120's floor", wide),
            ("Enhanced", Ruleset::ENHANCED),
            ("Classic", Ruleset::CLASSIC),
        ] {
            let lowered = label != "RULE 120's floor";
            let (mut runtime, index) = mission(&bytes, scene, ruleset, poly);
            let target = runtime.scenery[index];
            assert_eq!(target.polygons.is_some(), lowered, "{scene} {label}");
            let floor = target.min.y;
            let z = target.min.z + 500.0;
            let from = target.max.x + 1_500.0;
            let ground = runtime.support.height_below(from, z, floor + 3_000.0);
            place(&mut runtime, point(from, ground, z), 270.0);
            let input = MechInput {
                throttle: 1.0,
                ..MechInput::default()
            };
            let (mut farthest, mut collisions, mut highest) = (from, 0, f32::MIN);
            // How far into the box the first world collision there came.
            let mut first: Option<f32> = None;
            for _ in 0..12 * SECOND {
                let hit = runtime.step(&input).world_collisions;
                let p = runtime.pilots[0].mech.position;
                // At the piece: within 10 m of its box along the line.
                if p.x < target.max.x + 1_000.0 && p.x > target.min.x - 1_000.0 {
                    collisions += hit;
                    if hit > 0 && first.is_none() {
                        first = Some(target.max.x - p.x);
                    }
                }
                farthest = farthest.min(p.x);
                if p.x < target.max.x && p.x > target.min.x {
                    highest = highest.max(p.y - floor);
                }
            }
            let depth = target.max.x - farthest;
            let shot = segment_hit(
                point(from, floor + 300.0, z),
                point(target.max.x - 2_000.0, floor + 300.0, z),
                &target,
                &runtime.scenery_polygons,
            );
            println!(
                "{scene} {poly} {label}: box x {:.2}..{:.2} y {:.2}..{:.2} z {:.2}..{:.2} m; walk west at z {:.2} m: {:.2} m into the box, {collisions} world collisions (the first {} m into the box), stood at most {:.2} m over the box's floor; shot 3 m up: {}",
                target.min.x / 100.0,
                target.max.x / 100.0,
                floor / 100.0,
                target.max.y / 100.0,
                target.min.z / 100.0,
                target.max.z / 100.0,
                z / 100.0,
                depth / 100.0,
                first.map_or_else(|| "-".to_owned(), |d| format!("{:.2}", d / 100.0)),
                highest / 100.0,
                shot.map_or_else(
                    || "passes".to_owned(),
                    |h| format!("stops after {:.2} m", h.distance / 100.0)
                )
            );
            if lowered {
                assert!(depth >= 2_000.0, "{scene} {label}: into the box");
                // Nothing at the box's side: met, if at all, on the drawn
                // piece (`S_1BOATB`'s hull) beyond 20 m in.
                assert!(
                    first.is_none_or(|d| d >= 2_000.0),
                    "{scene} {label}: met at the box's side"
                );
                // Over its drawn faces (`S_BWNDPR`'s arms, climbed as a
                // box is), never onto the box's top.
                assert!(
                    highest < target.max.y - floor - 100.0,
                    "{scene} {label}: lifted"
                );
                assert!(shot.is_none(), "{scene} {label}: the shot passes");
            } else {
                // The box stops it at its side, or (lower than the support's
                // 10 m band) stands it on its top.
                assert!(
                    depth < 0.0 || highest > 400.0,
                    "{scene} {label}: the box stops it or stands it on its top"
                );
                assert!(shot.is_some(), "{scene} {label}: the box stops the shot");
            }
        }
    }
}
