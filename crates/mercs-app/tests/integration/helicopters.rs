#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Helicopters: the pair test's frame, the flyer class and the head kill**
//! (wave 5, V9; the owner's flight notes of 2026-10-18).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration helicopters:: -- --ignored --nocapture
//! ```
//!
//! "It's also possible to collide with a helicopter (bump into) when walking
//! on the ground well beneath it." Both original builds compare two actors'
//! origins in the actor sweep, each `MGEO` field 0 over its support; this
//! project compared a Mech's feet against a vehicle's model frame, and
//! `AIRCRFTA` authors its root 10,000 up, so its frame, and the sphere the
//! sweep tested, sat on the ground under a helicopter drawn 100 m up
//! (`mercs_sim::actor_pair_frame`). ADR 0041's give-way did not cover it
//! either: its flyer class read the rest height alone, which is 0 for
//! `AIRCRFTA` (`MechState::flies`).
//!
//! And a head kill throws the head in both builds, which this project did
//! not (`mercs_sim::head_throw`).

use std::collections::{BTreeMap, BTreeSet};

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::actor_pair_frame::{PairFrame, PairFrameCensus};
use mercs_sim::damage::BodyLocation;
use mercs_sim::head_throw::HeadThrow;
use mercs_sim::mech::{FLYER_CLEARANCE, FlyerClass, MechInput};
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;

/// `scene` assembled as a flight is: its actors measured, given the
/// client's throw lists, and its world installed.
pub(crate) struct Flight {
    pub(crate) runtime: MissionRuntime,
    pub(crate) chassis: Vec<String>,
    pub(crate) player_chassis: String,
    pub(crate) models: std::collections::HashMap<String, ChassisModel>,
    /// Every handle the closure registered, by key (G13's rebind).
    pub(crate) registrations: BTreeMap<String, Vec<(mercs_sim::ai::TargetHandle, u32)>>,
    /// Each placed actor's label and pilot, by actor index, and the statics.
    pub(crate) labels: Vec<String>,
    pub(crate) pilots: Vec<String>,
    pub(crate) statics: Vec<assembly::PlacedStatic>,
}

pub(crate) fn flight(bytes: &[u8], scene: &str, stand_ins: StandIns) -> Option<Flight> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted: the control.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins)?;
    let models = measure_actors(bytes, &mut runtime, &report);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = crate::hitbox_diagnostic::section_throws_of(model);
        }
    }
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    Some(Flight {
        runtime,
        chassis: report.actor_chassis.clone(),
        player_chassis: report.player_chassis.clone(),
        models,
        registrations: report.registrations.clone(),
        labels: report.actor_labels.clone(),
        pilots: report.actor_pilots.clone(),
        statics: report.statics.clone(),
    })
}

pub(crate) fn scenes(bytes: &[u8]) -> Vec<String> {
    assembly::mission_scenes(&assembly::bwd_resources(bytes))
}

/// **Census: every placed shared-family vehicle of the 108 mission scenes,
/// by chassis**: its class, `MGEO` field 0, its root's authored height, its
/// rest height, its model's lowest vertex, the two together, and how each
/// flyer class sorts it. `AIRCRFTA` is a flyer by where it is drawn and not
/// by its rest height; every craft the rest height called a flyer still is
/// one; and the drawn clearances fall on either side of
/// [`FLYER_CLEARANCE`] by a wide margin.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_flyers_are_the_craft_drawn_off_the_ground() {
    let bytes = archive();
    // chassis -> (class, field 0, rest, floor, scenes)
    let mut rows: BTreeMap<String, (i32, f32, f32, f32, BTreeSet<String>)> = BTreeMap::new();
    for scene in scenes(&bytes) {
        let Some(flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        for actor in &flight.runtime.ai {
            let mech = &actor.mech;
            if !mech.is_shared_family_vehicle() {
                continue;
            }
            let name = flight
                .chassis
                .get(actor.actor_index)
                .cloned()
                .unwrap_or_default()
                .to_ascii_uppercase();
            let row = rows.entry(name).or_insert((
                mech.spec.actor_class,
                mech.spec.vertical_extent,
                mech.spec.rest_height,
                mech.spec.model_floor,
                BTreeSet::new(),
            ));
            row.4.insert(scene.clone());
        }
    }
    let (mut lowest_flyer, mut highest_ground) = (f32::INFINITY, f32::NEG_INFINITY);
    println!(
        "chassis   class  field0    root    rest   floor   drawn  rest>0  drawn>clear  scenes"
    );
    for (name, (class, field0, rest, floor, scenes)) in &rows {
        let drawn = rest + floor;
        let by_rest = *rest > 0.0;
        let by_drawn = drawn > FLYER_CLEARANCE;
        println!(
            "{name:9} {class:5} {field0:7.0} {:7.0} {rest:7.0} {floor:7.0} {drawn:7.0}  {by_rest:6}  {by_drawn:11}  {}",
            field0 - rest,
            scenes.len()
        );
        if by_rest {
            assert!(by_drawn, "{name}: the rest height's flyer must stay one");
        }
        if by_drawn {
            lowest_flyer = lowest_flyer.min(drawn);
        } else {
            highest_ground = highest_ground.max(drawn);
        }
    }
    println!(
        "lowest flyer drawn {lowest_flyer:.0}, highest ground vehicle drawn {highest_ground:.0}"
    );
    let aircrfta = rows.get("AIRCRFTA").expect("AIRCRFTA is placed");
    assert_eq!(aircrfta.2, 0.0, "AIRCRFTA's frame rests on its support");
    assert!(aircrfta.2 + aircrfta.3 > 10_000.0, "and is drawn 100 m up");
    assert!(lowest_flyer > 10.0 * FLYER_CLEARANCE, "{lowest_flyer}");
    assert!(highest_ground < FLYER_CLEARANCE / 2.0, "{highest_ground}");
}

/// The first `AIRCRFTA` of `flight` by AI slot.
fn aircrfta(flight: &Flight) -> usize {
    (0..flight.runtime.ai.len())
        .find(|slot| {
            flight
                .chassis
                .get(flight.runtime.ai[*slot].actor_index)
                .is_some_and(|name| name.eq_ignore_ascii_case("AIRCRFTA"))
        })
        .expect("an AIRCRFTA")
}

/// Stand the player on the ground at `(x, z)`, at rest, kept whole.
fn stand(runtime: &mut MissionRuntime, x: f32, z: f32) {
    let y = runtime.support.height_below(x, z, 1.0e6);
    let at = Vector3 { x, y, z };
    runtime.pilots[0].mech.sections = runtime.pilots[0].mech.undamaged;
    runtime.pilots[0].mech.position = at;
    runtime.pilots[0].mech.integrated_position = at;
    runtime.pilots[0].previous_position = at;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
}

/// What a walk under a craft met: ticks the player's sweep resolved against
/// it, ticks its sweep resolved against the player, and whether its wreck
/// came apart.
#[derive(Debug, Default, PartialEq, Eq)]
struct Walk {
    player_met_craft: u32,
    craft_met_player: u32,
    scattered: bool,
}

/// The player walked under the craft at `slot`, 40 m either side of the
/// point below it, 400 ticks, the craft held on its post.
fn walk_under(runtime: &mut MissionRuntime, slot: usize) -> Walk {
    let craft = runtime.ai[slot].actor_index;
    let player = runtime.pilots[0].actor_index.expect("a player");
    let post = runtime.ai[slot].mech.position;
    let mut walk = Walk::default();
    for tick in 0..400 {
        let along = -4_000.0 + 20.0 * tick as f32;
        stand(runtime, post.x + along, post.z);
        runtime.step(&MechInput::default());
        walk.player_met_craft += u32::from(runtime.pilots[0].collision.partner == Some(craft));
        walk.craft_met_player += u32::from(runtime.ai[slot].collision.partner == Some(player));
        walk.scattered |= runtime.ai[slot].mech.scattered;
    }
    walk
}

/// **Walking well beneath a hovering `AIRCRFTA` on bet1scn1**, alive and
/// dead, under each pair frame and with ADR 0041's give-way off and on (and
/// its flyer class both ways). At the positions the player meets it from
/// the ground and its wreck comes apart 100 m up; at the origins, both
/// builds' frame, nothing meets it in either preset; and under the drawn
/// flyer class Enhanced's give-way leaves it out even at the positions.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn walking_under_a_hovering_helicopter_meets_it_only_at_the_positions() {
    let bytes = archive();
    for (frame, give_way, class) in [
        (PairFrame::Positions, false, FlyerClass::RestHeight),
        (PairFrame::Positions, true, FlyerClass::RestHeight),
        (PairFrame::Positions, true, FlyerClass::Drawn),
        (PairFrame::Vehicles, false, FlyerClass::Drawn),
        (PairFrame::Origins, false, FlyerClass::Drawn),
        (PairFrame::Origins, true, FlyerClass::Drawn),
    ] {
        let mut flight = flight(
            &bytes,
            "bet1scn1",
            StandIns {
                flyers_give_way: give_way,
                ..stand_ins()
            },
        )
        .expect("bet1scn1 assembles");
        let slot = aircrfta(&flight);
        let runtime = &mut flight.runtime;
        runtime.pair_frame = frame;
        runtime.flyer_class = class;
        // **The wreck held where it hovers**, both builds' rule: the walk is
        // under a dead craft at its post (V10's falling wreck, a solver mover
        // while it falls, meets a Mech under it as it arrives, which
        // `flyer_wrecks::` measures).
        runtime.flyer_wrecks = mercs_sim::flyer_wrecks::FlyerWrecks::Hover;
        let craft = &runtime.ai[slot].mech;
        println!(
            "{frame:?}, give-way {give_way}, {class:?}: AIRCRFTA slot {slot} at ({:.0}, {:.0}, {:.0}), rest {}, floor {}, radius {}; the player's radius {}",
            craft.position.x,
            craft.position.y,
            craft.position.z,
            craft.spec.rest_height,
            craft.spec.model_floor,
            craft.spec.collision_radius,
            runtime.pilots[0].mech.spec.collision_radius
        );
        let alive = walk_under(runtime, slot);
        runtime.ai[slot].mech.destroyed = true;
        let dead = walk_under(runtime, slot);
        println!("  alive {alive:?}; dead {dead:?}");
        let passes = give_way && class == FlyerClass::Drawn;
        match frame {
            PairFrame::Positions if !passes => {
                assert!(alive.player_met_craft > 0, "the bump the owner reported");
                assert!(dead.scattered, "the wreck comes apart 100 m up");
            }
            _ => {
                assert_eq!(alive.player_met_craft, 0, "nothing met from below");
                assert!(!dead.scattered, "and the wreck stays whole");
            }
        }
        if frame != PairFrame::Positions {
            assert_eq!(alive.craft_met_player, 0, "nor the craft the player");
            assert_eq!(dead.player_met_craft, 0);
        }
    }
}

/// **Census: the chassis with parts tagged head, over the 108 mission
/// scenes**: how many of each chassis's nodes the head's tag throws, and
/// how many placements fly it. `AIRCRFTA` has none.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_head_tagged_parts_census() {
    let bytes = archive();
    let head = BodyLocation::Head as u8;
    // chassis -> (thrown head nodes, placements, scenes)
    let mut rows: BTreeMap<String, (usize, usize, BTreeSet<String>)> = BTreeMap::new();
    let mut without: BTreeSet<String> = BTreeSet::new();
    for scene in scenes(&bytes) {
        let Some(flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        let placed = flight
            .runtime
            .ai
            .iter()
            .map(|actor| {
                flight
                    .chassis
                    .get(actor.actor_index)
                    .cloned()
                    .unwrap_or_default()
            })
            .chain(std::iter::once(flight.player_chassis.clone()));
        for name in placed {
            let Some(model) = flight.models.get(&name) else {
                continue;
            };
            let thrown = model
                .section_part_throws(head)
                .iter()
                .filter(|t| t.flies)
                .count();
            let name = name.to_ascii_uppercase();
            if thrown == 0 {
                without.insert(name);
                continue;
            }
            let row = rows.entry(name).or_insert((thrown, 0, BTreeSet::new()));
            row.1 += 1;
            row.2.insert(scene.clone());
        }
    }
    println!("chassis    head nodes thrown  placements  scenes");
    for (name, (thrown, placements, scenes)) in &rows {
        println!("{name:10} {thrown:17}  {placements:10}  {}", scenes.len());
    }
    println!(
        "{} chassis throw a head; {} placed chassis tag nothing head: {:?}",
        rows.len(),
        without.len(),
        without
    );
    assert!(without.contains("AIRCRFTA"), "AIRCRFTA tags nothing head");
    assert!(!rows.is_empty(), "the Mechs tag their heads");
}

/// The first AI Mech of `runtime` whose head's list throws something.
fn mech_with_a_head(runtime: &MissionRuntime) -> Option<usize> {
    let head = BodyLocation::Head as usize;
    (0..runtime.ai.len()).find(|slot| {
        runtime.ai[*slot].mech.is_mech()
            && runtime
                .section_throws
                .get(runtime.ai[*slot].actor_index)
                .is_some_and(|lists| !lists[head].is_empty())
    })
}

/// **A head kill on an archive Mech throws its head** under the recovery
/// and not under the old rule: the first AI Mech with a head to throw of
/// bet1scn1 (`MERCS_HEAD_KILL_SCENE`), its head taken to zero each tick
/// until the head arm's draw kills it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_head_kill_on_an_archive_mech_throws_its_head() {
    let bytes = archive();
    let head = BodyLocation::Head as usize;
    let scene = std::env::var("MERCS_HEAD_KILL_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
    for rule in [HeadThrow::Thrown, HeadThrow::Kept] {
        let mut flight = flight(&bytes, &scene, stand_ins()).expect("assembles");
        let runtime = &mut flight.runtime;
        runtime.head_throw = rule;
        runtime.open_damage_gate();
        let slot = mech_with_a_head(runtime).expect("a Mech with a head to throw");
        let actor = runtime.ai[slot].actor_index;
        let listed: Vec<i32> = runtime.section_throws[actor][head]
            .iter()
            .map(|t| t.node)
            .collect();
        // **Until the head arm's own draw kills**: the head left at zero
        // with its mark set. A restoring draw puts it back at one point and
        // clears the mark, and the cockpit's critical in the component sweep
        // may have killed the Mech before the arm drew at all, as in both
        // builds; so the head is taken back to zero until it stays there.
        let mut ticks = 0;
        while !(runtime.ai[slot].mech.destroyed
            && runtime.ai[slot].mech.destroyed_marks[head]
            && runtime.ai[slot].mech.sections[head].internal <= 0.0)
        {
            ticks += 1;
            assert!(ticks < 2_000, "no head kill in {ticks} ticks");
            if !runtime.ai[slot].mech.destroyed_marks[head] {
                runtime.ai[slot].mech.sections[head].internal = 0.0;
                runtime.ai[slot].mech.sections[head].front_armor = 0.0;
            }
            runtime.step(&MechInput::default());
        }
        let thrown = runtime.thrown_nodes_of_actor(actor).clone();
        let flying: Vec<i32> = runtime
            .effects
            .parts()
            .iter()
            .filter(|p| listed.contains(&p.node))
            .map(|p| p.node)
            .collect();
        println!(
            "{rule:?}: slot {slot} ({}) killed by the head after {ticks} ticks; head list {listed:?}, thrown {thrown:?}, flying {flying:?}, centre torso {:.1}",
            flight.chassis[actor],
            flight.runtime.ai[slot].mech.sections[BodyLocation::CenterTorso as usize].internal
        );
        match rule {
            HeadThrow::Thrown => {
                assert!(listed.iter().all(|node| thrown.contains(node)));
                assert!(!flying.is_empty(), "the head flies");
            }
            HeadThrow::Kept => {
                assert!(listed.iter().all(|node| !thrown.contains(node)));
            }
        }
    }
}

/// **The pair frame's census over the corpus, per opportunity**: every
/// mission scene stepped `MERCS_PAIR_CENSUS_TICKS` (3,000) ticks with the
/// player idle, driven under one frame (`MERCS_PAIR_CENSUS_FRAME`:
/// `positions`, `origins`, or the default, the runtime's own, `vehicles`),
/// and at every pair test all three frames asked of the same state. Pairs
/// pressed together settle on the driving frame's sphere, so the census is
/// read driven both ways (V9's report: 72 of 612,080 tests differ between
/// the positions and the full form driven at the positions). A diagnostic:
/// it prints and asserts only that the census ran.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn the_pair_frame_census_per_opportunity() {
    let bytes = archive();
    let ticks: u32 = std::env::var("MERCS_PAIR_CENSUS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000);
    let frame = match std::env::var("MERCS_PAIR_CENSUS_FRAME").as_deref() {
        Ok("positions") => PairFrame::Positions,
        Ok("origins") => PairFrame::Origins,
        _ => PairFrame::Vehicles,
    };
    let mut total = PairFrameCensus::default();
    let mut scenes_with_difference = Vec::new();
    for scene in scenes(&bytes) {
        let Some(mut flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        let runtime = &mut flight.runtime;
        runtime.pair_frame = frame;
        runtime.pair_frame_census = Some(PairFrameCensus::default());
        for _ in 0..ticks {
            runtime.step(&MechInput::default());
        }
        let census = runtime.pair_frame_census.take().unwrap_or_default();
        let narrow: u64 = census.narrow_and_full_differ.iter().sum();
        let built: u64 = census.positions_and_full_differ.iter().sum();
        if narrow + built > 0 {
            scenes_with_difference.push(format!(
                "{scene}: contacts {:?}, narrow/full {:?}, positions/full {:?}, positions/narrow {:?}",
                census.contacts,
                census.narrow_and_full_differ,
                census.positions_and_full_differ,
                census.positions_and_narrow_differ
            ));
            // Who: each pair whose contacts differ between the frames, by
            // chassis, class, field 0, rest height and where each stood.
            let describe = |index: usize| {
                let mech = if Some(index) == runtime.pilots[0].actor_index {
                    Some(&runtime.pilots[0].mech)
                } else {
                    runtime
                        .ai
                        .iter()
                        .find(|a| a.actor_index == index)
                        .map(|a| &a.mech)
                };
                let name = flight.chassis.get(index).cloned().unwrap_or_default();
                mech.map_or(format!("{index} {name}"), |m| {
                    format!(
                        "{index} {name} class {} field0 {:.0} rest {:.0} radius {:.0} at y {:.0}{}",
                        m.spec.actor_class,
                        m.spec.vertical_extent,
                        m.spec.rest_height,
                        m.spec.collision_radius,
                        m.position.y,
                        if m.destroyed { " (wreck)" } else { "" }
                    )
                })
            };
            for ((mover, other), counts) in &census.pairs {
                if counts[0] != counts[2] || counts[1] != counts[2] {
                    scenes_with_difference.push(format!(
                        "    {counts:?}: [{}] met [{}]",
                        describe(*mover),
                        describe(*other)
                    ));
                    for [own, theirs, apart] in
                        census.samples.get(&(*mover, *other)).into_iter().flatten()
                    {
                        scenes_with_difference.push(format!(
                            "      offsets ({:.0}, {:.0}, {:.0}) and ({:.0}, {:.0}, {:.0}); apart at the positions ({:.0}, {:.0}, {:.0})",
                            own.x, own.y, own.z, theirs.x, theirs.y, theirs.z, apart.x, apart.y, apart.z
                        ));
                    }
                }
            }
        }
        total.add(&census);
    }
    for line in &scenes_with_difference {
        println!("{line}");
    }
    println!(
        "driven under {frame:?}, {ticks} ticks a scene: {} pair tests; contacts [positions, vehicles, origins] {:?}; \
         differences by pair [Mech-Mech, Mech-vehicle, vehicle-vehicle]: narrow/full {:?}, positions/full {:?}, positions/narrow {:?}",
        total.opportunities,
        total.contacts,
        total.narrow_and_full_differ,
        total.positions_and_full_differ,
        total.positions_and_narrow_differ
    );
    assert!(total.opportunities > 0);
}
