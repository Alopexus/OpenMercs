//! **People seated in the commander's lance** (ADR 0222 §7, step C5): on a
//! campaign scene, a launch with three lance mates and some of them flown by
//! people. Needs the archive (`MERCS_PRJ`).

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_session::coop::assemble_coop;
use mercs_session::flight_record::state_hash;
use mercs_session::net_game::{self, MatchSettings};

const SCENE: &str = "bet1scn1";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|e| panic!("MERCS_PRJ {path:?} could not be read: {e}"))
}

fn slot(bytes: &[u8], identity: i32, configuration: &str, name: &str) -> LanceSlot {
    let config = mercs_assets::mission_runtime::authored_config(bytes, configuration)
        .unwrap_or_else(|| panic!("the archive has {configuration}"));
    LanceSlot {
        mech: Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(identity),
            chassis_key: configuration[..3].to_owned(),
            designation: configuration.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: Some(identity),
            pending_change: false,
            lab_committed: false,
            config,
        },
        person: Some(identity),
        person_name: name.to_owned(),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

/// The commander in a Thunderbolt, a Catapult, an Atlas and another
/// Thunderbolt behind him.
fn settings(bytes: &[u8]) -> MatchSettings {
    MatchSettings::new(Launch {
        generated: None,
        crest: None,
        scene: SCENE.to_owned(),
        player: slot(bytes, 0, "tbr00std", "Commander"),
        lance: vec![
            slot(bytes, 1, "cat00std", "Natasha"),
            slot(bytes, 2, "atl00std", "Hired"),
            slot(bytes, 3, "tbr00std", "Kurt"),
        ],
        aerotech: None,
        star_index: 0,
        ruleset: Ruleset::ENHANCED,
    })
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn people_fly_their_lance_places_beside_the_commander_and_the_ai_keeps_the_rest() {
    let bytes = archive();
    let settings = settings(&bytes);
    // Single player's lance, as the one-pilot net game spawns it: where each
    // place's AI actor stands.
    let alone = net_game::assemble(&bytes, &settings).expect("bet1scn1 assembles");
    let alone_rt = &alone.session.runtime;
    assert_eq!(alone_rt.pilots.len(), 1);
    let group = alone_rt.pilots[0].group;
    let lance_ais: Vec<_> = alone_rt.ai.iter().filter(|a| a.group == group).collect();
    assert!(
        lance_ais.len() >= 3,
        "the lance spawns: {}",
        lance_ais.len()
    );

    let (coop, seating) = assemble_coop(&bytes, &settings, &[2, 0]).expect("co-op assembles");
    assert_eq!(seating.pilots, vec![(1, 0), (2, 2)], "lance order");
    assert!(seating.unseated.is_empty());
    let rt = &coop.session.runtime;
    assert_eq!(rt.pilots.len(), 3);
    assert_eq!(rt.ai.len(), alone_rt.ai.len() - 2, "two places left the AI");
    for (pilot, place) in &seating.pilots {
        let p = &rt.pilots[*pilot];
        assert_eq!(p.group, group, "in the commander's group");
        let actor = p.actor_index.expect("on an actor");
        // On the actor the AI stood on in single player's lance, there.
        let ai = alone_rt
            .ai
            .iter()
            .find(|a| a.actor_index == actor)
            .expect("the place's actor was an AI's");
        assert_eq!(ai.group, group);
        assert!((p.mech.position.x - ai.mech.position.x).abs() < 1e-3);
        assert!((p.mech.position.z - ai.mech.position.z).abs() < 1e-3);
        assert_eq!(
            p.mech.spec.sections.len(),
            ai.mech.spec.sections.len(),
            "lance place {place}"
        );
        // Marked a player on the world, friendly to the commander.
        let handle = rt.actor_handles[actor].expect("placed");
        let object = rt
            .world
            .actors
            .get(i32::from(handle.slot()))
            .expect("object");
        assert!(object.is_player);
        let relations = rt.world.relations.as_ref().expect("a net game's sides");
        assert_ne!(
            relations.of(u32::from(group), u32::from(group)),
            Some(mercs_sim::ai::ActorAllegiance::Opposing)
        );
    }
    // The place nobody flies is still an AI actor in the group.
    let hired = alone_rt
        .ai
        .iter()
        .filter(|a| a.group == group)
        .map(|a| a.actor_index)
        .find(|i| {
            !seating
                .pilots
                .iter()
                .any(|(p, _)| rt.pilots[*p].actor_index == Some(*i))
        })
        .expect("the third place's actor");
    assert!(rt.ai.iter().any(|a| a.actor_index == hired));
    assert!(rt.world.multiplayer);
}

/// With nobody seated, a scene is the one-pilot net game. A row is (the
/// scene, the ticks compared): `sig2scn1` (was
/// `on_sig2_with_no_people_the_coop_mission_is_the_one_pilot_net_game`) is a
/// scene that authors its own player.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn with_no_people_the_coop_mission_is_the_one_pilot_net_game() {
    let bytes = archive();
    for (scene, ticks) in [("bet1scn1", 600), ("sig2scn1", 300)] {
        let settings = settings_on(&bytes, scene);
        let mut alone = net_game::assemble(&bytes, &settings).expect("the scene assembles");
        let (mut coop, seating) = assemble_coop(&bytes, &settings, &[]).expect("co-op assembles");
        assert!(seating.pilots.is_empty(), "{scene}");
        let actions = mercs_app::input::ActionState::default();
        for tick in 0..ticks {
            assert_eq!(
                state_hash(&alone.session.runtime),
                state_hash(&coop.session.runtime),
                "{scene}: tick {tick}"
            );
            alone.session.step(&actions);
            coop.session.step(&actions);
        }
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn people_step_as_pilots_and_a_place_out_of_the_lance_is_unseated() {
    let bytes = archive();
    let settings = settings(&bytes);
    let (mut coop, seating) = assemble_coop(&bytes, &settings, &[1, 7]).expect("co-op assembles");
    assert_eq!(seating.pilots, vec![(1, 1)]);
    assert_eq!(seating.unseated, vec![7]);
    let actions = vec![mercs_app::input::ActionState::default(); 2];
    for _ in 0..300 {
        coop.session.step_pilots(&actions);
    }
    let rt = &coop.session.runtime;
    assert!(!rt.pilots[1].mech.destroyed, "standing after five seconds");
}

/// **Every co-op pilot is seated with the fire modes saved on his Mech**
/// (item 32): the commander and each person from their lance place, through
/// the launch's codec as a co-op mission's settings cross the wire; a person
/// whose Mech has none set starts every group in chain fire. On bet1scn1
/// (the lance handed over) and on mcc4scn1 (a scene that authors its own
/// player, where a guest flies his career Mech and the commander the
/// scene's). Under Enhanced a guest's `\` then flips his own selected
/// weapon's group.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_coop_pilot_is_seated_with_his_mechs_fire_modes() {
    let bytes = archive();
    for scene in ["bet1scn1", "mcc4scn1"] {
        let mut settings = settings_on(&bytes, scene);
        settings.launch.player.mech.group_fire = [true, false, false, false, false];
        settings.launch.lance[0].mech.group_fire = [false, true, false, true, false];
        settings.launch.lance[2].mech.group_fire = [false, false, false, false, true];
        let settings = MatchSettings::decode(&settings.with_coop_people(vec![0, 1, 2]).encode())
            .expect("the settings cross the wire");
        let (mut coop, seating) =
            assemble_coop(&bytes, &settings, &settings.coop_people).expect("co-op assembles");
        println!("{scene}: {seating:?}");
        let rt = &coop.session.runtime;
        // On a scene that authors its own player the commander flies the
        // scene's Mech, so nothing of his career Mech applies (item 23);
        // his guests fly their career Mechs there.
        let commanders = if scene == "bet1scn1" {
            [true, false, false, false, false]
        } else {
            [false; 5]
        };
        assert_eq!(
            rt.pilots[0].group_fire_by_group, commanders,
            "{scene}: the commander's"
        );
        let modes = |place: usize| {
            let (pilot, _) = seating
                .pilots
                .iter()
                .find(|(_, p)| *p == place)
                .copied()
                .expect("seated");
            (pilot, rt.pilots[pilot].group_fire_by_group)
        };
        assert_eq!(
            modes(0).1,
            [false, true, false, true, false],
            "{scene}: Natasha's"
        );
        assert_eq!(modes(1).1, [false; 5], "{scene}: none set, chain fire");
        assert_eq!(
            modes(2).1,
            [false, false, false, false, true],
            "{scene}: Kurt's"
        );
        assert!(rt.group_keys.per_group(), "{scene}: Enhanced's column");
        // Natasha's `\` flips her selected weapon's group, and hers alone.
        let natasha = modes(0).0;
        let pilots = rt.pilots.len();
        let idle = vec![mercs_app::input::ActionState::default(); pilots];
        while !coop.session.runtime.pilots[natasha].mech.power.running() {
            coop.session.step_pilots(&idle);
        }
        coop.session.sim_input_for(
            natasha,
            mercs_session::flight_record::SimInput::SelectWeapon(Some(0)),
        );
        let group = usize::from(
            coop.session.runtime.pilots[natasha].mech.slots[0]
                .mount
                .group,
        )
        .min(4);
        let before: Vec<_> = coop
            .session
            .runtime
            .pilots
            .iter()
            .map(|p| p.group_fire_by_group)
            .collect();
        let mut press = idle.clone();
        press[natasha].toggle_group_fire = true;
        coop.session.step_pilots(&press);
        coop.session.step_pilots(&idle);
        for (p, was) in before.iter().enumerate() {
            let mut expected = *was;
            if p == natasha {
                expected[group] = !expected[group];
            }
            assert_eq!(
                coop.session.runtime.pilots[p].group_fire_by_group,
                expected,
                "{scene}: pilot {p} after Natasha's toggle of group {}",
                group + 1
            );
        }
    }
}

/// A scene's settings with the commander and three people behind him, the
/// people in a Catapult, an Atlas and a Timber Wolf (their career Mechs).
fn settings_on(bytes: &[u8], scene: &str) -> MatchSettings {
    let mut settings = settings(bytes);
    settings.launch.scene = scene.to_owned();
    settings
}

/// The commander's world handle.
fn commander(rt: &mercs_sim::mission_runtime::MissionRuntime) -> mercs_sim::targets::Handle {
    rt.actor_handles[rt.pilots[0].actor_index.expect("on an actor")].expect("placed")
}

/// **The walls round `(x, z)`, as points on the ground's plane** (cm):
/// every point of the world's solid triangles 2 to 8 m above `ground` (what
/// a Mech's body meets; a roof or a door's lintel higher is not a wall),
/// the triangles sampled at most 1 m apart, within 120 m.
fn wall_points(
    world: &mercs_app::world::MissionWorld,
    ground: f32,
    x: f32,
    z: f32,
) -> Vec<(f32, f32)> {
    let mut points = Vec::new();
    for t in &world.triangles {
        let [a, b, c] = t.positions;
        if [a, b, c]
            .iter()
            .all(|v| (v.x - x).abs() > 12000.0 || (v.z - z).abs() > 12000.0)
        {
            continue;
        }
        let edge = |p: mercs_render::math::Vec3, q: mercs_render::math::Vec3| {
            ((p.x - q.x).powi(2) + (p.y - q.y).powi(2) + (p.z - q.z).powi(2)).sqrt()
        };
        let k =
            ((edge(a, b).max(edge(b, c)).max(edge(c, a)) / 100.0).ceil() as usize).clamp(1, 400);
        for s in 0..=k {
            for r in 0..=(k - s) {
                let (u, v) = (s as f32 / k as f32, r as f32 / k as f32);
                let w = 1.0 - u - v;
                let height = a.y * w + b.y * u + c.y * v - ground;
                if !(200.0..=800.0).contains(&height) {
                    continue;
                }
                points.push((a.x * w + b.x * u + c.x * v, a.z * w + b.z * u + c.z * v));
            }
        }
    }
    points
}

/// How far (m) the nearest wall point is from `(x, z)`.
fn wall_clearance(walls: &[(f32, f32)], x: f32, z: f32) -> f32 {
    walls
        .iter()
        .map(|&(px, pz)| ((px - x).powi(2) + (pz - z).powi(2)).sqrt())
        .fold(f32::MAX, f32::min)
        / 100.0
}

/// **The wall points within 1.5 m of the straight path from `a` to `b`**
/// (cm on the ground's plane): none, and `b` is reached from `a` without
/// passing a wall, so it stands in the same enclosure.
fn walls_across(walls: &[(f32, f32)], a: (f32, f32), b: (f32, f32)) -> usize {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let length = (dx * dx + dz * dz).max(1.0);
    walls
        .iter()
        .filter(|&&(px, pz)| {
            let t = (((px - a.0) * dx + (pz - a.1) * dz) / length).clamp(0.0, 1.0);
            let (cx, cz) = (a.0 + t * dx, a.1 + t * dz);
            ((px - cx).powi(2) + (pz - cz).powi(2)).sqrt() < 150.0
        })
        .count()
}

/// **coop Q1 on a scene that authors its own player** (ADR 0222 §12):
/// each person a pilot of their own in the commander's group holding the
/// formation's next slots, flying `crafts` (chassis in seat order), on the
/// world as a player, **standing beside the commander** (the owner's pass
/// 8: on sig2 the guest stood 200 m off, outside the compound's fence):
/// 16.5 to 32 m from him (a clear path to each; two Atlases are 16.2 m wide), facing his heading, 7 m or more from a wall, 15 m or
/// more from each other and from his group's AI; the scene's own actors
/// and the commander as single player's; the attack records naming the
/// commander naming the people after him, every other record as authored;
/// two assemblies alike, and stepping alike.
fn own_roster(scene: &str, people: &[usize], first_slot: i32, crafts: &[&str]) {
    let bytes = archive();
    let mut settings = settings_on(&bytes, scene);
    if matches!(scene, "sig2scn1" | "sig4scn1") {
        // The shell can admit guests without a career Mech on these two.
        settings.launch.lance[0].mech.identity = None;
        settings.launch.lance[0].mech.assigned_crew = None;
        settings = MatchSettings::decode(&settings.encode()).expect("identity-free seat");
    }
    let rules = settings.rules();
    let (started, seats) = mercs_session::coop::start_coop(
        &bytes,
        &settings.launch,
        people,
        &rules,
        mercs_session::world_repair::options(&rules),
        &mut (),
    )
    .expect("the client's co-op assembly");
    for &(pilot, place) in &seats.pilots {
        let actor = started.runtime.pilots[pilot].actor_index.unwrap();
        assert!(
            started.lance_actors.contains(&(actor, place)),
            "{scene} livery"
        );
    }
    drop(started);
    let alone = net_game::assemble(&bytes, &settings).expect("the scene assembles");
    let alone_rt = &alone.session.runtime;
    let (mut coop, seating) = assemble_coop(&bytes, &settings, people).expect("co-op assembles");
    let rt = &coop.session.runtime;
    println!("{scene}: {seating:?}");
    assert!(seating.unseated.is_empty(), "{:?}", seating.unseated);
    assert_eq!(rt.pilots.len(), 1 + people.len());
    assert_eq!(rt.ai.len(), alone_rt.ai.len(), "no AI actor handed over");
    let group = rt.pilots[0].group;
    // The commander and the scene's own actors as single player's.
    assert_eq!(rt.pilots[0].mech.sections, alone_rt.pilots[0].mech.sections);
    assert_eq!(
        rt.pilots[0].mech.destroyed_marks,
        alone_rt.pilots[0].mech.destroyed_marks
    );
    for (a, b) in rt.ai.iter().zip(&alone_rt.ai) {
        assert_eq!(a.actor_index, b.actor_index);
        assert_eq!(a.mech.sections, b.mech.sections, "actor {}", a.actor_index);
        assert_eq!(a.mech.destroyed_marks, b.mech.destroyed_marks);
    }
    let mut added = Vec::new();
    for (n, &(pilot, place)) in seating.pilots.iter().enumerate() {
        assert_eq!(place, people[n], "lance order");
        let p = &rt.pilots[pilot];
        assert_eq!(p.group, group, "in the commander's group");
        let actor = p.actor_index.expect("on an actor");
        assert!(
            actor >= alone_rt.actors.len(),
            "a new actor, not the scene's"
        );
        assert_eq!(
            coop.report.actor_chassis[actor], crafts[n],
            "pilot {pilot}'s craft"
        );
        assert_eq!(coop.report.pilot_chassis[pilot], crafts[n]);
        let slot = seating.slots.iter().find(|(q, _)| *q == pilot).unwrap().1;
        assert_eq!(slot, first_slot + n as i32, "the formation's next slot");
        let handle = rt.actor_handles[actor].expect("placed");
        let object = rt
            .world
            .actors
            .get(i32::from(handle.slot()))
            .expect("object");
        assert!(object.is_player);
        assert_eq!(object.group, u32::from(group));
        // Beside the commander, clear of the walls.
        let me = &rt.pilots[0].mech;
        let apart = |a: &mercs_sim::movement::Vector3, b: &mercs_sim::movement::Vector3| {
            ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt() / 100.0
        };
        let from_him = apart(&p.mech.position, &me.position);
        let walls = wall_points(&coop.world, me.position.y, me.position.x, me.position.z);
        let wall = wall_clearance(&walls, p.mech.position.x, p.mech.position.z);
        // **Inside, with him** (the owner's pass 8: outside sig2's fence):
        // no wall on the straight path from him to them.
        let across = walls_across(
            &walls,
            (me.position.x, me.position.z),
            (p.mech.position.x, p.mech.position.z),
        );
        println!(
            "{scene}: pilot {pilot} {from_him:.1} m from the commander, a wall {wall:.1} m off, \
             {across} wall points on the path from him"
        );
        assert_eq!(
            across, 0,
            "pilot {pilot} reached from the commander without a wall"
        );
        assert!(
            (16.5..=32.0).contains(&from_him),
            "pilot {pilot} beside the commander: {from_him:.1} m"
        );
        assert_eq!(p.mech.heading_degrees, me.heading_degrees, "facing his way");
        assert!(wall >= 7.0, "pilot {pilot} clear of the walls: {wall:.1} m");
        for other in &rt.pilots[1..pilot] {
            let between = apart(&p.mech.position, &other.mech.position);
            assert!(
                between >= 16.5,
                "pilot {pilot}: {between:.1} m from another"
            );
        }
        for other in rt.pilots[1..pilot].iter().map(|q| &q.mech.position).chain(
            rt.ai
                .iter()
                .filter(|a| a.group == group)
                .map(|a| &a.mech.position),
        ) {
            assert!(
                apart(&p.mech.position, other) >= 15.0,
                "pilot {pilot} 15 m from the others"
            );
        }
        added.push(handle);
    }
    // Attack records naming the commander name the people after him; the
    // rest as authored (protect lists among them).
    let me = commander(alone_rt);
    let mut extended = 0;
    let mut protect = 0;
    for (star, records) in alone_rt.bound.iter().enumerate() {
        for (record, before) in records.iter().enumerate() {
            let kind = alone_rt.kinds[star][record];
            let after = &rt.bound[star][record];
            let attack = matches!(kind, 1 | 2 | 8) && before.handles().contains(&me);
            if attack {
                let mut want = before.handles().to_vec();
                want.extend(&added);
                assert_eq!(
                    after.handles(),
                    want.as_slice(),
                    "star {star} record {record}"
                );
                extended += 1;
            } else {
                assert_eq!(after, before, "star {star} record {record} kind {kind:#x}");
                if kind & 4 != 0 && before.handles().contains(&me) {
                    protect += 1;
                }
            }
        }
    }
    println!("{scene}: {extended} attack records extended, {protect} protect records as authored");
    assert!(extended > 0, "the scene's attack orders name the commander");
    // Two assemblies alike (the host's and a client's copy), stepping alike.
    let (mut again, _) = assemble_coop(&bytes, &settings, people).expect("again");
    let actions = vec![mercs_app::input::ActionState::default(); 1 + people.len()];
    for tick in 0..300 {
        assert_eq!(
            state_hash(&coop.session.runtime),
            state_hash(&again.session.runtime),
            "tick {tick}"
        );
        coop.session.step_pilots(&actions);
        again.session.step_pilots(&actions);
    }
    for p in 1..coop.session.runtime.pilots.len() {
        assert!(
            !coop.session.runtime.pilots[p].mech.destroyed,
            "pilot {p} standing after five seconds"
        );
    }
}

/// **Guests fly the places of a scene's own lance** on the scenes that
/// author their own player. A row is (the scene, the seats of the people, the
/// first slot they take, their Mechs by seat order); `own_roster` asserts
/// each.
///
/// - `sig2scn1` (was `sig2s_guests_fly_more_pegasuses_beside_the_commander_and_the_truck`):
///   more Pegasuses at the line's slots 2 to 4; the Hover Truck (slot 1)
///   stays the AI's and the protect target alone with the commander (asserted
///   after the rows).
/// - `sig4scn1` (was `sig4s_guests_fly_three_inner_sphere_mediums`): a
///   Vindicator, a Trebuchet and a Hunchback, by seat order.
/// - `mcc4scn1` and `out3scn1` (were `mcc4s_and_out3s_guests_fly_their_career_mechs`):
///   their own career Mechs.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn guests_fly_the_places_of_the_scenes_that_author_their_own_player() {
    let rosters: [(&str, &[usize], i32, &[&str]); 5] = [
        (
            "sig2scn1",
            &[0, 1, 2],
            2,
            &["pegasus", "pegasus", "pegasus"],
        ),
        (
            "sig4scn1",
            &[0, 1, 2],
            1,
            &["vindicat", "trebuche", "hnchback"],
        ),
        ("mcc4scn1", &[0], 1, &["catapult"]),
        (
            "mcc4scn1",
            &[0, 1, 2],
            1,
            &["catapult", "atlas", "timbrwlf"],
        ),
        (
            "out3scn1",
            &[0, 1, 2],
            1,
            &["catapult", "atlas", "timbrwlf"],
        ),
    ];
    for (scene, people, first_slot, crafts) in rosters {
        own_roster(scene, people, first_slot, crafts);
    }
    let bytes = archive();
    let settings = settings_on(&bytes, "sig2scn1");
    let (coop, _) = assemble_coop(&bytes, &settings, &[0, 1, 2]).expect("co-op assembles");
    let rt = &coop.session.runtime;
    let group = rt.pilots[0].group;
    let truck: Vec<_> = rt.ai.iter().filter(|a| a.group == group).collect();
    assert_eq!(
        truck.len(),
        1,
        "sig2scn1: the truck alone is the AI's in the group"
    );
    assert_eq!(truck[0].formation_slot, 1, "sig2scn1: the truck's slot");
}

/// **A person's section lost before is lost from the start** (found while
/// coop Q1 was read, 2026-11-30): the seating builds their Mech again after
/// the launch's settle, so it is settled again; without it the first step
/// destroyed the section as if a shot had.
///
/// **A career Mech's lost section is lost from the start on a scene that
/// authors its own player** too (`mcc4scn1`, was
/// `on_mcc4_a_persons_section_lost_before_is_lost_from_the_start`), and the
/// scene's own actors are not settled (single player never settles them).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_persons_section_lost_before_is_lost_from_the_start() {
    let bytes = archive();
    for scene in ["bet1scn1", "mcc4scn1"] {
        let mut settings = settings_on(&bytes, scene);
        const SECTION: usize = 5;
        let piece = &mut settings.launch.lance[0].mech.config.pieces[SECTION];
        piece.internal = 0;
        piece.armor = 0;
        piece.rear_armor = 0;
        let (coop, seating) = assemble_coop(&bytes, &settings, &[0]).expect("co-op assembles");
        assert_eq!(seating.pilots, vec![(1, 0)], "{scene}");
        let mech = &coop.session.runtime.pilots[1].mech;
        assert!(
            mech.sections[SECTION].internal <= 0.0,
            "{scene}: launched with it zeroed"
        );
        assert!(
            mech.destroyed_marks[SECTION],
            "{scene}: settled at the start, not by the first step"
        );
        assert!(
            !mech.destroyed,
            "{scene}: a lost section is not a lost Mech"
        );
    }
}

/// **The loan flies on any scene, and is nobody's Mech** (ADR 0332): the
/// Savannah Master in a player's lance place on the scenes that spawn the
/// lance and the two that author their own player, under both presets. It
/// stands on the ground clear of everybody else, steps, drives, turns, and
/// strafes under Enhanced; it is a craft of the archive's to the seating, so
/// nothing of it comes home.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_player_without_a_mech_flies_the_loan() {
    use mercs_campaign::coop::{LOAN, LOAN_NAME, loan};
    use mercs_session::coop::SeatCraft;
    let bytes = archive();
    let config = mercs_assets::mission_runtime::authored_config(&bytes, LOAN).expect("the loan");
    for (scene, ruleset) in [
        ("bet1scn1", Ruleset::ENHANCED),
        ("bet1scn1", Ruleset::CLASSIC),
        ("lut1scn1", Ruleset::ENHANCED),
        ("gra1scn1", Ruleset::CLASSIC),
        ("mcc4scn1", Ruleset::ENHANCED),
        ("out3scn1", Ruleset::CLASSIC),
    ] {
        let at = format!("{scene} {:?}", ruleset.rules.preset());
        let mut settings = settings_on(&bytes, scene);
        settings.launch.ruleset = ruleset;
        settings.launch.lance[1].mech = loan(config.clone());
        // As the settings cross the wire.
        let settings = MatchSettings::decode(&settings.with_coop_people(vec![0, 1]).encode())
            .expect("the launch's codec");
        let (mut coop, seating) =
            assemble_coop(&bytes, &settings, &[0, 1]).expect("co-op assembles");
        assert_eq!(seating.pilots, vec![(1, 0), (2, 1)], "{at}");
        assert_eq!(*seating.craft_of(1), SeatCraft::Career, "{at}");
        assert_eq!(
            *seating.craft_of(2),
            SeatCraft::Configuration {
                chassis: "savanna".into(),
                designation: LOAN.into()
            },
            "{at}"
        );
        assert_eq!(coop.report.pilot_chassis[2], "savanna", "{at}");
        assert_eq!(settings.launch.lance[1].mech.config.display_name, LOAN_NAME);
        let rt = &coop.session.runtime;
        let enhanced = ruleset == Ruleset::ENHANCED;
        assert_eq!(rt.pilots[2].mech.hover_strafe.is_some(), enhanced, "{at}");
        assert!(!rt.pilots[2].mech.slots.is_empty(), "{at}: it is armed");
        // Clear of every other Mech on the field.
        let me = rt.pilots[2].mech.position;
        let radius = |m: &mercs_sim::mech::MechState| m.spec.collision_radius;
        let mine = radius(&rt.pilots[2].mech);
        let others = rt.pilots[..2]
            .iter()
            .map(|p| &p.mech)
            .chain(rt.ai.iter().map(|a| &a.mech));
        for other in others {
            let gap = (other.position.x - me.x).hypot(other.position.z - me.z);
            assert!(gap >= mine + radius(other), "{at}: {gap} from another");
        }
        // Nothing shoots; it settles, drives, and holds its ground's height.
        for actor in &mut coop.session.runtime.ai {
            actor.mech.slots.clear();
        }
        let idle = mercs_app::input::ActionState::default();
        let mut hands = vec![idle; 3];
        for _ in 0..60 * 181 {
            if coop.session.runtime.pilots[2].mech.power.running() {
                break;
            }
            coop.session.step_pilots(&hands);
        }
        let start = coop.session.runtime.pilots[2].mech.position;
        assert!(
            (start.y - coop.session.runtime.pilots[1].mech.position.y).abs() < 2_000.0,
            "{at}: beside the lance, not under it: {start:?}"
        );
        hands[2].turn = 1.0;
        for _ in 0..181 {
            coop.session.step_pilots(&hands);
        }
        let turned = coop.session.runtime.pilots[2].mech.heading_degrees;
        hands[2].turn = 0.0;
        hands[2].throttle = 1.0;
        for _ in 0..181 * 4 {
            coop.session.step_pilots(&hands);
        }
        let mech = &coop.session.runtime.pilots[2].mech;
        let went = (mech.position.x - start.x).hypot(mech.position.z - start.z);
        println!(
            "{at}: turned to {turned}, went {went:.0} units, y {:.0} from {:.0}",
            mech.position.y, start.y
        );
        assert!(!mech.destroyed, "{at}");
        assert!(went > 1_000.0, "{at}: it went {went}");
    }
}
