#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Sections a loadout authors empty**, and what becomes of them (wave 5,
//! A7; the owner's Q24 of stage 2b).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration empty_sections:: -- --ignored --nocapture
//! ```
//!
//! sig2scn1's two Clan turrets fly a `MEK` that authors no armour and no
//! structure in both side torsos and both legs. This project's catch-all
//! settle destroyed every such section on the first tick, the two legs
//! took the centre torso with them, and the turrets were wrecks before the
//! player saw them. Neither original build has such a sweep: the section
//! handler is entered from a hit that leaves the section's structure at or
//! below zero, a critical's draw of 12, an ammunition explosion, and the
//! start-of-mission sweep of the shared family, which takes the player's
//! side alone (`docs/behavior/damage-resolution.md`, *Sections a loadout
//! authors empty*). So such a section stands until something strikes it.
//!
//! The census lists every spawn of the 108 mission scenes whose
//! configuration authors a section with no armour, no rear armour and no
//! structure.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::{chassis, mission_runtime as assembly};
use mercs_formats::star::StarAllegiance;
use mercs_formats::{mek, prj_directory};
use mercs_sim::empty_sections::EmptySections;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;
use std::collections::BTreeMap;

/// `scene` assembled as a flight is, its actors measured and given the
/// client's part boxes, under `rule`.
fn flight(bytes: &[u8], scene: &str, rule: EmptySections) -> MissionRuntime {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .unwrap_or_else(|| panic!("{scene} assembles"));
    let models = measure_actors(bytes, &mut runtime, &report);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = crate::hitbox_diagnostic::section_throws_of(model);
        }
    }
    if let Some(model) = models.get(&report.player_chassis) {
        runtime.pilots[0].section_throws = crate::hitbox_diagnostic::section_throws_of(model);
    }
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    runtime.empty_sections = rule;
    runtime
}

fn turrets(runtime: &MissionRuntime) -> Vec<usize> {
    (0..runtime.ai.len())
        .filter(|index| runtime.ai[*index].mech.is_emplacement())
        .collect()
}

fn wrecked(runtime: &MissionRuntime, index: usize) -> bool {
    let actor = &runtime.ai[index];
    let flagged = runtime.actor_handles[actor.actor_index]
        .and_then(|handle| runtime.world.flags(handle))
        .is_some_and(|flags| flags.contains(ContactFlags::DESTRUCTION_B));
    actor.mech.destroyed || flagged
}

fn content<'a>(
    archive: &'a [u8],
    group: &prj_directory::PrjGroupIndex,
    name: &str,
) -> Option<&'a [u8]> {
    let id = group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))?
        .resource_id;
    let entry = group.resources.iter().find(|e| e.id == id)?;
    prj_directory::resource_content(archive, entry).ok()
}

/// The section names, in the `MEK`'s order.
const SECTIONS: [&str; 8] = ["HD", "LT", "CT", "RT", "LA", "RA", "LL", "RL"];

/// One spawn whose loadout authors an empty section.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Row {
    scene: String,
    chassis: String,
    configuration: String,
    class: i32,
    side: String,
    empty: Vec<&'static str>,
    /// Whether any empty section's metadata word carries the destruction
    /// mark `0x2000`, which the handler reads as already destroyed.
    marked: bool,
}

/// What the census scanned: spawns, spawns whose `MEK` parsed, and the
/// built actors with a section at or below zero structure (any armour).
#[derive(Debug, Default)]
struct Scanned {
    spawns: usize,
    parsed: usize,
    built: usize,
    built_at_zero: Vec<String>,
}

fn census(bytes: &[u8]) -> (Vec<Row>, Scanned) {
    let mut scanned = Scanned::default();
    let resources = assembly::bwd_resources(bytes);
    let bwd_group = prj_directory::parse_group(bytes, "BWD").expect("BWD group");
    let mek_group = prj_directory::parse_group(bytes, "MEK").expect("MEK group");
    let mgeo_group = prj_directory::parse_group(bytes, "MGEO").expect("MGEO group");
    let mut definitions = BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        if let Some(bytes) = content(bytes, &mgeo_group, &symbol.name)
            && let Some(record) = chassis::model_definition(bytes)
        {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();
    let mut rows = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        // **What the runtime builds**, the census of record: every built
        // actor whose sections carry one at or below zero structure.
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        for spawned in assembly::actor_mechs(bytes, &groups, &catalog, 1.0) {
            scanned.built += 1;
            let at_zero: Vec<&str> = spawned
                .mech
                .spec
                .sections
                .iter()
                .zip(SECTIONS)
                .filter(|(s, _)| s.internal <= 0.0)
                .map(|(_, name)| name)
                .collect();
            if !at_zero.is_empty() {
                scanned.built_at_zero.push(format!(
                    "{scene} {} {} {at_zero:?}",
                    spawned.chassis_resource.to_ascii_lowercase(),
                    spawned.configuration.to_ascii_lowercase()
                ));
            }
        }
        for member in &groups.members {
            scanned.spawns += 1;
            let Some(config) =
                content(bytes, &mek_group, &member.configuration).and_then(|c| mek::parse(c).ok())
            else {
                println!(
                    "{scene:<9} {:<9} {:<9} no parsed MEK",
                    member.chassis_resource, member.configuration
                );
                continue;
            };
            scanned.parsed += 1;
            let empty: Vec<&'static str> = config
                .pieces
                .iter()
                .zip(SECTIONS)
                .filter(|(p, _)| p.armor == 0 && p.rear_armor == 0 && p.internal <= 0)
                .map(|(_, name)| name)
                .collect();
            if empty.is_empty() {
                continue;
            }
            let marked = config
                .pieces
                .iter()
                .filter(|p| p.armor == 0 && p.rear_armor == 0 && p.internal <= 0)
                .any(|p| p.location_metadata & 0x2000 != 0);
            let class = content(bytes, &bwd_group, &member.chassis_resource)
                .and_then(|c| chassis::actor_data_from_bwd(c, &lookup).ok())
                .map_or(-1, |a| a.actor_class);
            let side = match groups
                .groups
                .iter()
                .find(|g| g.index == member.group_index)
                .and_then(|g| g.allegiance)
            {
                Some(StarAllegiance::PlayerAligned) => "player".to_owned(),
                Some(StarAllegiance::Opposing) => "opposing".to_owned(),
                Some(StarAllegiance::Neutral) => "neutral".to_owned(),
                other => format!("{other:?}"),
            };
            rows.push(Row {
                scene: scene.clone(),
                chassis: member.chassis_resource.to_ascii_lowercase(),
                configuration: member.configuration.to_ascii_lowercase(),
                class,
                side,
                empty,
                marked,
            });
        }
    }
    rows.sort();
    scanned.built_at_zero.sort();
    (rows, scanned)
}

/// **The census.** Every spawn whose loadout authors an empty section.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_spawn_whose_loadout_authors_an_empty_section() {
    let bytes = archive();
    let (rows, scanned) = census(&bytes);
    for row in &rows {
        println!(
            "{:<9} {:<9} {:<9} class {} {:<8} empty {:?} marked {}",
            row.scene, row.chassis, row.configuration, row.class, row.side, row.empty, row.marked
        );
    }
    for built in &scanned.built_at_zero {
        println!("built with a section at zero: {built}");
    }
    println!(
        "{} spawns scanned, {} with a parsed MEK, {} actors built; {} spawns author an empty section, {} built actors carry one",
        scanned.spawns,
        scanned.parsed,
        scanned.built,
        rows.len(),
        scanned.built_at_zero.len()
    );
}

/// **sig2scn1's turrets stand until fired on**: under the original's rule
/// both live through two minutes of the mission with their empty sections
/// unstruck and their four authored sections whole; the control, the rule
/// before RULE version 27, has them wrecked on the first tick.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_turrets_stand_until_fired_on() {
    let bytes = archive();
    for rule in [EmptySections::Standing, EmptySections::Lost] {
        let mut runtime = flight(&bytes, "sig2scn1", rule);
        let posts = turrets(&runtime);
        assert_eq!(posts.len(), 2, "sig2scn1 authors two turrets");
        let mut lost_at = vec![None; posts.len()];
        let mut fired = 0;
        for tick in 1..=7_200u32 {
            fired += runtime.step(&MechInput::default()).ai_fired;
            for (n, index) in posts.iter().enumerate() {
                if lost_at[n].is_none() && wrecked(&runtime, *index) {
                    lost_at[n] = Some(tick);
                }
            }
            if rule == EmptySections::Lost && tick == 2 {
                break;
            }
        }
        for (n, index) in posts.iter().enumerate() {
            let mech = &runtime.ai[*index].mech;
            println!(
                "{rule:?}: turret {index} lost at {:?}, sections {:?}, unstruck {:?}",
                lost_at[n],
                mech.sections
                    .iter()
                    .map(|s| (s.front_armor, s.rear_armor, s.internal))
                    .collect::<Vec<_>>(),
                mech.unstruck_empty
            );
        }
        println!("{rule:?}: the AI fired {fired}");
        match rule {
            EmptySections::Standing => {
                for (n, index) in posts.iter().enumerate() {
                    let mech = &runtime.ai[*index].mech;
                    assert_eq!(lost_at[n], None, "turret {index} stands");
                    assert_eq!(
                        mech.unstruck_empty,
                        [false, true, false, true, false, false, true, true],
                        "both side torsos and both legs are empty and unstruck"
                    );
                    assert_eq!(mech.destroyed_marks, [false; 8]);
                }
            }
            EmptySections::Lost => {
                assert_eq!(lost_at, vec![Some(1); 2], "the control: wrecks on tick 1");
            }
        }
    }
}

/// **A turret dies when fired on**, the original's way: shots from the
/// player into each turret's body, through the ordinary impact path and the
/// client's part boxes, until it is destroyed; the death is the player's.
/// Prints which sections went, in order.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_turrets_die_when_fired_on() {
    let bytes = archive();
    let mut runtime = flight(&bytes, "sig2scn1", EmptySections::Standing);
    let posts = turrets(&runtime);
    let first = runtime.ai[posts[0]].mech.position;
    runtime.pilots[0].mech.position = Vector3 {
        x: first.x + 6_000.0,
        y: first.y,
        z: first.z + 3_000.0,
    };
    runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;
    let source = runtime.player_shot_source();
    let mut died = vec![None; posts.len()];
    let mut seen: Vec<[bool; 8]> = vec![[false; 8]; posts.len()];
    for tick in 0..12_000u32 {
        if tick % 7 == 0 {
            let from = Vector3 {
                x: runtime.pilots[0].mech.position.x,
                y: runtime.pilots[0].mech.position.y + 800.0,
                z: runtime.pilots[0].mech.position.z,
            };
            for index in &posts {
                if runtime.ai[*index].mech.destroyed {
                    continue;
                }
                let post = runtime.ai[*index].mech.position;
                let d = [post.x - from.x, post.y + 250.0 - from.y, post.z - from.z];
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let _ = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
                    position: from,
                    velocity: Vector3 {
                        x: d[0] / length * 200.0,
                        y: d[1] / length * 200.0,
                        z: d[2] / length * 200.0,
                    },
                    acceleration: Vector3::default(),
                    damage: 10.0,
                    heat_payload: 0.0,
                    source,
                    impact_effect: 1,
                    lifetime_ticks: 1_000,
                    cadence_remainder: 0,
                    weapon_type: 0,
                    streak: false,
                    carries_light: false,
                    target: None,
                });
            }
        }
        runtime.step(&MechInput::default());
        for (n, index) in posts.iter().enumerate() {
            let mech = &runtime.ai[*index].mech;
            for (section, seen) in seen[n].iter_mut().enumerate() {
                if mech.destroyed_marks[section] && !*seen {
                    *seen = true;
                    println!("tick {tick}: turret {index} section {section} handled");
                }
            }
            if died[n].is_none() && mech.destroyed {
                died[n] = Some(tick);
                let handle = runtime.actor_handles[runtime.ai[*index].actor_index];
                let by = handle.and_then(|h| runtime.killed_by.get(&h.0).copied().flatten());
                println!("tick {tick}: turret {index} destroyed, credited to {by:?}");
                assert_eq!(by, Some(source), "the player's kill");
            }
        }
        if died.iter().all(Option::is_some) {
            break;
        }
    }
    assert!(
        died.iter().all(|d| d.is_some_and(|t| t > 7)),
        "both turrets die, and not before the first shot lands: {died:?}"
    );
}

/// **The turrets that author their armour are unchanged**: mcc2scn1's six
/// and iva1scn1's two (and everything else in those missions) step to the
/// same state under either rule.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn armoured_turrets_are_unchanged() {
    let bytes = archive();
    for scene in ["mcc2scn1", "iva1scn1"] {
        let digest = |rule| {
            let mut runtime = flight(&bytes, scene, rule);
            assert!(!turrets(&runtime).is_empty(), "{scene} authors turrets");
            for _ in 0..3_000 {
                runtime.step(&MechInput::default());
            }
            let actors: Vec<String> = runtime
                .ai
                .iter()
                .map(|a| {
                    format!(
                        "{:?} {:?} {} {:?}",
                        a.mech.position,
                        a.mech
                            .sections
                            .iter()
                            .map(|s| (s.front_armor, s.rear_armor, s.internal))
                            .collect::<Vec<_>>(),
                        a.mech.destroyed,
                        a.mech.destroyed_marks
                    )
                })
                .collect();
            (format!("{:?}", runtime.pilots[0].mech.position), actors)
        };
        let standing = digest(EmptySections::Standing);
        let lost = digest(EmptySections::Lost);
        assert_eq!(standing, lost, "{scene}: the rule changes nothing");
        println!(
            "{scene}: {} actors, the same under either rule",
            standing.1.len()
        );
    }
}

/// **A standing turret can be held as the target once its orders wake it**:
/// sig2scn1's are authored into `shutdown` (state 10, dormant, which the
/// player's validator refuses) and released about 21 s in; from then the
/// player 250 m from each, holding it, keeps it 60 ticks of 60. iva1scn1's
/// armoured turrets are awake from the start and held alike (the control
/// the rule cannot touch); under the old rule sig2scn1's never stand to be
/// held.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_standing_turret_can_be_held_once_awake() {
    let bytes = archive();
    for (scene, rule) in [
        ("sig2scn1", EmptySections::Standing),
        ("iva1scn1", EmptySections::Standing),
        ("sig2scn1", EmptySections::Lost),
    ] {
        let mut runtime = flight(&bytes, scene, rule);
        let posts = turrets(&runtime);
        let dormant = |runtime: &MissionRuntime, index: usize| {
            let handle = runtime.actor_handles[runtime.ai[index].actor_index].expect("a handle");
            runtime
                .world
                .flags(handle)
                .is_some_and(|f| f.contains(ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED))
        };
        let mut woke = vec![None; posts.len()];
        for tick in 0..9_000u32 {
            for (n, index) in posts.iter().enumerate() {
                if woke[n].is_none() && !dormant(&runtime, *index) {
                    woke[n] = Some(tick);
                }
            }
            if woke.iter().all(Option::is_some) {
                break;
            }
            runtime.step(&MechInput::default());
        }
        for (n, index) in posts.iter().enumerate() {
            let handle = runtime.actor_handles[runtime.ai[*index].actor_index].expect("a handle");
            let post = runtime.ai[*index].mech.position;
            let at = Vector3 {
                x: post.x + 25_000.0,
                y: post.y,
                z: post.z,
            };
            let mut held = 0;
            for _ in 0..60 {
                runtime.pilots[0].mech.position = at;
                runtime.pilots[0].previous_position = at;
                runtime.pilots[0].lock = Some(handle);
                runtime.step(&MechInput::default());
                held += usize::from(runtime.pilots[0].lock == Some(handle));
            }
            println!(
                "{scene} {rule:?}: turret {index} awake from tick {:?}, flags {:#06x}, held {held} of 60, destroyed {}",
                woke[n],
                runtime.world.flags(handle).map_or(0, |f| f.0),
                runtime.ai[*index].mech.destroyed
            );
            match rule {
                EmptySections::Standing => {
                    assert!(woke[n].is_some(), "{scene}: turret {index} wakes");
                    assert_eq!(held, 60, "{scene}: turret {index} is held");
                }
                EmptySections::Lost => assert_eq!(held, 0, "the control: a wreck is not held"),
            }
        }
    }
}
