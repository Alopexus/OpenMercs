//! **mcc1scn1's ending without the optional meeting** (wave 5's G12; the
//! owner's note on stage 9: "If you don't complete the optional objective of
//! meeting with the rebel mech at nav alpha and then proceed to complete the
//! mission, it isn't ending upon completion of both primary objectives").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration mcc1_ending:: -- --ignored --nocapture
//! ```
//!
//! `mcc1scn1` flown by a script that does what the mission asks, in two
//! ways: **without the meeting** (the owner's flight: the two enemy Mechs
//! of records 8 and 9 destroyed, then on to Nav Delta once the rebel
//! command has made its way there) and **with it** (the player first at
//! Nav Alpha, then at Nav Beta, then the same). The player is set on each
//! place he must reach (a script, not a pilot), and his sections are kept
//! whole so the script finishes. Every record of the player's star is
//! traced as it moves, with what each mandatory one asks and how far the
//! group's anchor is from its target; the end is the tick the star stops
//! running. Then [`the_optional_objectives_census`] over every mission
//! scene: each one with an optional objective, and whether the repair
//! changes its end.

use mercs_app::hud::identify_groups;
use mercs_assets::mission_runtime::{bwd_resources, closure_of, mission_tables};
use mercs_sim::mech::MechInput;
use mercs_sim::mission::{Requirement, Status, kind};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::objective_repairs::{self, DependencyRepairs, ObjectiveRepairs};
use mercs_sim::unbound_targets::UnboundTargets;

use crate::common::{archive, stand_ins};
use crate::helicopters::{flight, scenes};

/// The scene.
const SCENE: &str = "mcc1scn1";

/// The player's group's records the script reads, as authored.
const NAV_ALPHA: usize = 4;
const NAV_BETA: usize = 5;
const ENEMY_A: usize = 8;
const ENEMY_B: usize = 9;
const NAV_DELTA: usize = 15;
/// The optional record that binds group 9's Jenner, which hunts the rebel
/// command once records 8 and 9 are done (group 9's record 1).
const HUNTER: usize = 21;

/// mcc1's `VIEW` far, the distance the client hands the fly-on.
const VIEW_FAR: f32 = 256_000.0;

/// What one flight of the script saw.
#[derive(Debug, Default)]
struct Seen {
    /// The tick the player's star stopped running, and how.
    ended: Option<(i32, Status)>,
    /// The mandatory records still not succeeded at the run's end.
    holding: Vec<usize>,
    /// The tick each of Nav Alpha and Nav Beta succeeded, if it did.
    alpha: Option<i32>,
    beta: Option<i32>,
    /// The tick each of the two primaries succeeded (10, 15).
    primaries: [Option<i32>; 2],
}

/// The first bound target's position of a record of the player's star.
fn target_of(runtime: &MissionRuntime, star: usize, record: usize) -> Option<Vector3> {
    let handle = *runtime.bound.get(star)?.get(record)?.handles().first()?;
    runtime.world.position(handle)
}

/// Set the player down at `at`, on the support under it.
fn set_player_at(runtime: &mut MissionRuntime, at: Vector3) {
    let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
    runtime.pilots[0].mech.position = Vector3 {
        x: at.x,
        y,
        z: at.z,
    };
    runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
    runtime.pilots[0].mech.motion_x.velocity = 0.0;
    runtime.pilots[0].mech.motion_z.velocity = 0.0;
}

/// Destroy every AI actor bound to a record of the player's star: its centre
/// torso emptied, which the next step's settle takes as a death.
fn destroy_bound(runtime: &mut MissionRuntime, star: usize, record: usize) {
    let handles: Vec<_> = runtime.bound[star][record].handles().to_vec();
    let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
    for slot in 0..runtime.ai.len() {
        let index = runtime.ai[slot].actor_index;
        let own = runtime.actor_handles.get(index).copied().flatten();
        if own.is_some_and(|h| handles.contains(&h)) {
            runtime.ai[slot].mech.sections[centre].internal = 0.0;
        }
    }
}

/// The lines naming every mandatory record not succeeded, what it asks and
/// the anchor's distance to its first target.
fn holds(runtime: &MissionRuntime, star: usize) -> (Vec<usize>, Vec<String>) {
    let spec = &runtime.mission.spec.stars[star];
    let states = &runtime.mission.objectives[star];
    let anchor = runtime
        .observers
        .get(star)
        .and_then(|o| o.anchor)
        .and_then(|a| runtime.world.position(a));
    let mut records = Vec::new();
    let mut lines = Vec::new();
    for (record, objective) in spec.objectives.iter().enumerate() {
        if objective.requirement != Requirement::Mandatory
            || states[record].status == Status::Succeeded
        {
            continue;
        }
        records.push(record);
        let distance = match (anchor, target_of(runtime, star, record)) {
            (Some(a), Some(t)) => format!(
                "{:.0}",
                ((a.x - t.x).powi(2) + (a.y - t.y).powi(2) + (a.z - t.z).powi(2)).sqrt()
            ),
            _ => "-".to_owned(),
        };
        lines.push(format!(
            "record {record} kind {:#x} {} {:?}, its target {distance} from the anchor",
            objective.kind_mask,
            if states[record].visible {
                "shown"
            } else {
                "hidden"
            },
            states[record].status
        ));
    }
    (records, lines)
}

/// One flight of the script, a record that bound nothing answered under
/// `unbound` (G13).
fn run(
    bytes: &[u8],
    meet: bool,
    rule: ObjectiveRepairs,
    unbound: UnboundTargets,
    ticks: i32,
) -> Seen {
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut flight = flight(bytes, SCENE, shipped).expect("mcc1scn1 assembles");
    let runtime = &mut flight.runtime;
    runtime.path_fly_on = Some(VIEW_FAR);
    runtime.unbound_targets = unbound;
    // `MERCS_MCC1_TRACE=<ticks>`: every AI actor's place, quarry and health
    // on each multiple (G13's diagnostic of the race).
    let trace: Option<i32> = std::env::var("MERCS_MCC1_TRACE")
        .ok()
        .and_then(|v| v.parse().ok());
    let repaired = objective_repairs::apply(&mut runtime.mission, SCENE, rule);
    let star = runtime.mission.player_star().expect("a player's star");
    let label = format!(
        "{} {rule:?} {unbound:?}",
        if meet { "meeting" } else { "no meeting" }
    );
    println!("{label}: repaired {repaired:?}");
    for (record, objective) in runtime.mission.spec.stars[star]
        .objectives
        .iter()
        .enumerate()
    {
        println!(
            "{label}: record {record} kind {:#x} {:?} {} deps {:?} {:?} acts on {:?}, target at {:?}",
            objective.kind_mask,
            objective.requirement,
            if objective.visible { "shown" } else { "hidden" },
            objective.dependency_mode,
            objective
                .dependencies
                .iter()
                .map(|d| (d.relation, d.reference.group, d.reference.record))
                .collect::<Vec<_>>(),
            objective.control_target.map(|t| (t.group, t.record)),
            target_of(runtime, star, record).map(|p| (p.x as i32, p.y as i32, p.z as i32)),
        );
    }
    let whole = runtime.pilots[0].mech.sections;
    let input = MechInput::default();
    let start = runtime.tick;
    let mut statuses: Vec<Vec<Status>> = runtime
        .mission
        .objectives
        .iter()
        .map(|g| g.iter().map(|o| o.status).collect())
        .collect();
    let mut seen = Seen::default();
    let mut destroyed = false;
    let mut raiders = false;
    let mut hunter = false;
    let group9 = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == 9)
        .expect("group 9");
    while runtime.tick - start < ticks {
        let tick = runtime.tick - start;
        let state = |runtime: &MissionRuntime, record: usize| {
            runtime.mission.objectives[star][record].status
        };
        // The script: the meeting first if it is made, then the two enemy
        // Mechs, then Nav Delta once it is asked for.
        let place = if meet && seen.alpha.is_none() {
            Some(NAV_ALPHA)
        } else if meet && seen.beta.is_none() {
            Some(NAV_BETA)
        } else if state(runtime, NAV_DELTA) == Status::Active {
            Some(NAV_DELTA)
        } else {
            None
        };
        if let Some(record) = place
            && tick % 60 == 0
            && let Some(at) = target_of(runtime, star, record)
        {
            set_player_at(runtime, at);
        }
        if !destroyed && (!meet || seen.beta.is_some()) && tick > 400 {
            destroy_bound(runtime, star, ENEMY_A);
            destroy_bound(runtime, star, ENEMY_B);
            destroyed = true;
        }
        // **And as the owner flew it** (G13): the two raiders beside the
        // start (groups 4 and 5) destroyed at 400 ticks, as he killed them
        // at 10 s and 26 s, and the Jenner hunting the rebel command
        // destroyed as its hunt begins, as he killed it at 141 s and 199 s.
        // Under `RULE` 61 the raiders attack from the first tick (their first
        // order binds nothing and succeeds at once, as both builds), and a
        // script that leaves the Jenner alone loses the command at 10,250
        // in the race to Nav Delta: the table leaves that race to the pilot.
        if !raiders && tick > 400 {
            let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
            for actor in runtime.ai.iter_mut() {
                if actor.group == 4 || actor.group == 5 {
                    actor.mech.sections[centre].internal = 0.0;
                }
            }
            raiders = true;
        }
        if !hunter && runtime.mission.objectives[group9][1].status == Status::Active {
            destroy_bound(runtime, star, HUNTER);
            hunter = true;
        }
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        let tick = runtime.tick - start;
        if let Some(period) = trace
            && tick % period == 0
        {
            for (slot, actor) in runtime.ai.iter().enumerate() {
                let p = actor.mech.position;
                let health: f32 = actor
                    .mech
                    .sections
                    .iter()
                    .map(|s| s.front_armor + s.rear_armor + s.internal)
                    .sum();
                println!(
                    "{label}: tick {tick:>6} AI {slot} group {} at ({:.0}, {:.0}) quarry {:?} destroyed {} health {health:.0} last damaged by {:?}",
                    actor.group,
                    p.x,
                    p.z,
                    actor.manoeuvre.target,
                    actor.mech.destroyed,
                    actor.mech.last_damaged_by,
                );
            }
        }
        for (g, group) in runtime.mission.objectives.iter().enumerate() {
            for (r, objective) in group.iter().enumerate() {
                if statuses[g][r] != objective.status {
                    println!(
                        "{label}: tick {tick:>6} group {} record {r}: {:?} -> {:?}",
                        runtime.mission.spec.stars[g].group_index, statuses[g][r], objective.status
                    );
                    statuses[g][r] = objective.status;
                }
            }
        }
        if seen.alpha.is_none() && state(runtime, NAV_ALPHA) == Status::Succeeded {
            seen.alpha = Some(tick);
        }
        if seen.beta.is_none() && state(runtime, NAV_BETA) == Status::Succeeded {
            seen.beta = Some(tick);
        }
        for (n, record) in [10usize, NAV_DELTA].into_iter().enumerate() {
            if seen.primaries[n].is_none() && state(runtime, record) == Status::Succeeded {
                seen.primaries[n] = Some(tick);
                let (_, lines) = holds(runtime, star);
                for line in lines {
                    println!("{label}: tick {tick:>6} primary {record} done; holding: {line}");
                }
            }
        }
        if seen.ended.is_none() && runtime.mission.stars[star].status.is_terminal() {
            seen.ended = Some((tick, runtime.mission.stars[star].status));
            println!(
                "{label}: tick {tick:>6} the player's star {:?}: the mission ends",
                runtime.mission.stars[star].status
            );
        }
        if tick % 6_000 == 0 {
            let (_, lines) = holds(runtime, star);
            for line in lines {
                println!("{label}: tick {tick:>6} holding: {line}");
            }
        }
        if seen.ended.is_some() && runtime.mission_over() {
            break;
        }
    }
    let (holding, lines) = holds(runtime, star);
    for line in lines {
        println!("{label}: at the end, holding: {line}");
    }
    seen.holding = holding;
    println!("{label}: {seen:?}");
    seen
}

/// **The ending, both ways, under the table as authored and repaired**:
/// without the meeting, the two primaries succeed and the authored table
/// runs on with Nav Beta (record 5, mandatory and hidden) alone holding the
/// end; repaired, it ends as the second primary succeeds. With the meeting
/// it ends under both, at the same tick.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc1_ends_with_both_primaries_whether_or_not_the_meeting_was_made() {
    let bytes = archive();
    let ticks = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(60_000);
    let authored = run(
        &bytes,
        false,
        ObjectiveRepairs::Authored,
        UnboundTargets::Corrected,
        ticks,
    );
    assert!(
        authored.primaries.iter().all(Option::is_some),
        "the script makes both primaries: {authored:?}"
    );
    assert_eq!(authored.ended, None, "authored, the mission runs on");
    assert_eq!(authored.holding, vec![NAV_BETA], "Nav Beta alone holds it");
    let repaired = run(
        &bytes,
        false,
        ObjectiveRepairs::Corrected,
        UnboundTargets::Corrected,
        ticks,
    );
    let last = repaired.primaries.iter().flatten().max().copied();
    assert_eq!(
        repaired.ended.map(|(t, s)| (Some(t), s)),
        Some((last, Status::Succeeded)),
        "repaired, it ends as the second primary succeeds"
    );
    let met_authored = run(
        &bytes,
        true,
        ObjectiveRepairs::Authored,
        UnboundTargets::Corrected,
        ticks,
    );
    let met_repaired = run(
        &bytes,
        true,
        ObjectiveRepairs::Corrected,
        UnboundTargets::Corrected,
        ticks,
    );
    assert!(met_authored.beta.is_some(), "the meeting is made");
    assert!(
        matches!(met_authored.ended, Some((_, Status::Succeeded))),
        "with the meeting the authored table ends: {met_authored:?}"
    );
    assert_eq!(
        met_authored.ended, met_repaired.ended,
        "with the meeting the repair changes nothing"
    );
}

/// **The diagnostic** (G13): `MERCS_MCC1_MEET=1` for the meeting,
/// `MERCS_MCC1_TRACE=<ticks>` for the actors, both unbound rules, the
/// table as repaired.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn mcc1_under_both_unbound_rules_diagnostic() {
    let bytes = archive();
    let meet = std::env::var("MERCS_MCC1_MEET").is_ok_and(|v| v == "1");
    let ticks = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(60_000);
    for unbound in [
        UnboundTargets::Pending,
        UnboundTargets::Recovered,
        UnboundTargets::Corrected,
    ] {
        run(&bytes, meet, ObjectiveRepairs::Corrected, unbound, ticks);
    }
}

/// **Census: every mission scene with an optional objective** (a record of
/// the player's star shown to him and authored optional), and every
/// mandatory record that starts hidden with what shows it; and whether the
/// repair changes the scene's end (it changes a scene's table only where
/// [`objective_repairs::REPAIRS`] names it). A diagnostic over the archive.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_optional_objectives_census() {
    let bytes = archive();
    let mut with_optional = 0usize;
    let mut changed = Vec::new();
    // the_dependency_repairs_census
    let mut scenes_seen = 0usize;
    let mut dep_changed = Vec::new();
    let mut unbound_tail = Vec::new();
    let resources = bwd_resources(&bytes);
    for scene in scenes(&bytes) {
        let Some(mut flight) = flight(&bytes, &scene, stand_ins()) else {
            continue;
        };
        scenes_seen += 1;
        let runtime = &mut flight.runtime;
        // the_optional_objectives_census
        'optional: {
            let Some(star) = runtime.mission.player_star() else {
                println!("census {scene}: no player's star");
                break 'optional;
            };
            let spec = runtime.mission.spec.stars[star].clone();
            let group = spec.group_index;
            let control = |mask: u32| mask & kind::CONTROL_MASK != 0;
            let optional: Vec<usize> = spec
                .objectives
                .iter()
                .enumerate()
                .filter(|(_, o)| o.requirement == Requirement::Optional && o.visible)
                .filter(|(_, o)| !control(o.kind_mask) && o.kind_mask & kind::BOOTSTRAP == 0)
                .map(|(r, _)| r)
                .collect();
            // Every mandatory non-control record that starts hidden, and the
            // visibility toggles (0x40000) naming it with their dependencies.
            let mut hidden = Vec::new();
            for (record, objective) in spec.objectives.iter().enumerate() {
                if objective.requirement != Requirement::Mandatory
                    || objective.visible
                    || control(objective.kind_mask)
                    || objective.kind_mask & kind::BOOTSTRAP != 0
                {
                    continue;
                }
                let shown_by: Vec<String> = runtime
                    .mission
                    .spec
                    .stars
                    .iter()
                    .flat_map(|s| s.objectives.iter().enumerate().map(move |(r, o)| (s, r, o)))
                    .filter(|(_, _, o)| {
                        o.kind_mask & 0x0004_0000 != 0
                            && o.control_target.is_some_and(|t| {
                                i32::from(t.group) == group && usize::from(t.record) == record
                            })
                    })
                    .map(|(s, r, o)| {
                        let deps: Vec<String> = o
                            .dependencies
                            .iter()
                            .map(|d| {
                                let requirement = runtime
                                    .mission
                                    .spec
                                    .stars
                                    .iter()
                                    .find(|s| s.group_index == i32::from(d.reference.group))
                                    .and_then(|s| s.objectives.get(usize::from(d.reference.record)))
                                    .map_or('?', |o| match o.requirement {
                                        Requirement::Mandatory => 'M',
                                        Requirement::Optional => 'O',
                                        Requirement::Neither => 'N',
                                    });
                                format!(
                                    "{:?} {}.{} ({requirement})",
                                    d.relation, d.reference.group, d.reference.record
                                )
                            })
                            .collect();
                        format!(
                            "{}.{r} {:?}({})",
                            s.group_index,
                            o.dependency_mode,
                            deps.join(", ")
                        )
                    })
                    .collect();
                hidden.push(format!(
                    "record {record} kind {:#x} shown by [{}]",
                    objective.kind_mask,
                    shown_by.join("; ")
                ));
            }
            let repaired =
                objective_repairs::apply(&mut runtime.mission, &scene, ObjectiveRepairs::Corrected);
            if !optional.is_empty() {
                with_optional += 1;
                println!(
                    "census {scene}: group {group}, optional shown {optional:?}; hidden mandatory: {}; the repair: {}",
                    if hidden.is_empty() {
                        "none".to_owned()
                    } else {
                        hidden.join(" | ")
                    },
                    if repaired.is_empty() {
                        "none, the end unchanged".to_owned()
                    } else {
                        format!("{repaired:?} no longer hold the end")
                    }
                );
            } else if !hidden.is_empty() {
                println!(
                    "census {scene}: group {group}, no optional objective shown; hidden mandatory: {}",
                    hidden.join(" | ")
                );
            }
            if !repaired.is_empty() {
                changed.push((scene.clone(), repaired));
            }
        }
        // the_dependency_repairs_census: the scene's mission as the repair above
        // left it (it changes mcc1scn1's requirement only; the dependency repair
        // names gra3scn1's records), compared with itself before the repair it
        // applies.
        let before = runtime.mission.spec.clone();
        let tables = mission_tables(&closure_of(&resources, &scene));
        let identified = format!("{:?}", identify_groups(runtime, &scene, &tables));
        let touched = objective_repairs::apply_dependencies(
            &mut runtime.mission,
            &scene,
            DependencyRepairs::Corrected,
        );
        let unchanged = runtime.mission.spec == before;
        // The bindings stop at the records as authored: every star whose
        // records outnumber them, and the HUD's identification read over the
        // repaired mission (it panicked on gra3scn1's appended record 20,
        // 2026-12-12) naming what it named before the repair.
        for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
            let bindings = runtime.bound.get(star).map_or(0, Vec::len);
            if spec.objectives.len() > bindings {
                unbound_tail.push((scene.clone(), star, spec.objectives.len(), bindings));
            }
        }
        assert_eq!(
            format!("{:?}", identify_groups(runtime, &scene, &tables)),
            identified,
            "the_dependency_repairs_census: {scene}: the identification after the repair"
        );
        assert_eq!(
            touched.is_empty(),
            unchanged,
            "the_dependency_repairs_census: {scene}: touched {touched:?}"
        );
        if !touched.is_empty() {
            // The rewired group's star (group 0), whichever the player's is.
            let star = before
                .stars
                .iter()
                .position(|s| s.group_index == 0)
                .expect("group 0");
            println!(
                "census {scene}: the player's star {:?}, group 0 at star {star}",
                runtime.mission.player_star()
            );
            let group = &before.stars[star];
            let record = &group.objectives[10];
            println!(
                "census {scene}: group {} had {} records; record 10 kind {:#x} {:?} {:?} -> {:?} {:?}; appended {:?}",
                group.group_index,
                group.objectives.len(),
                record.kind_mask,
                record.dependency_mode,
                record.dependencies,
                runtime.mission.spec.stars[star].objectives[10].dependency_mode,
                runtime.mission.spec.stars[star].objectives[10].dependencies,
                runtime.mission.spec.stars[star].objectives.get(20),
            );
            dep_changed.push((scene.clone(), touched));
        }
    }
    println!(
        "census: {with_optional} scenes with an optional objective shown; the repair changes {changed:?}"
    );
    assert_eq!(
        changed.len(),
        1,
        "the_optional_objectives_census: one scene repaired"
    );
    assert_eq!(changed[0].0, SCENE, "the_optional_objectives_census");
    assert_eq!(
        changed[0].1,
        vec![mercs_sim::mission::Reference {
            group: 0,
            record: 5
        }],
        "the_optional_objectives_census"
    );
    println!("census: {scenes_seen} scenes built; the dependency repairs change {dep_changed:?}");
    println!(
        "census: stars with records past their bindings (scene, star, records, bindings): {unbound_tail:?}"
    );
    assert_eq!(
        unbound_tail.len(),
        1,
        "the_dependency_repairs_census: only the appended closer outruns the bindings"
    );
    assert!(unbound_tail[0].0.eq_ignore_ascii_case("gra3scn1"));
    assert_eq!(
        (unbound_tail[0].2, unbound_tail[0].3),
        (21, 20),
        "the_dependency_repairs_census: gra3scn1's twenty-one records and twenty bindings"
    );
    // The 16-bit build's archive builds its 108 mission scenes here, the
    // 8-bit build's 66 (G15r's runs).
    assert!(
        scenes_seen >= 66,
        "the_dependency_repairs_census: the archive's scenes"
    );
    assert_eq!(
        dep_changed.len(),
        1,
        "the_dependency_repairs_census: one scene rewired"
    );
    assert!(
        dep_changed[0].0.eq_ignore_ascii_case("gra3scn1"),
        "the_dependency_repairs_census"
    );
    assert_eq!(
        dep_changed[0].1,
        vec![
            mercs_sim::mission::Reference {
                group: 0,
                record: 10
            },
            mercs_sim::mission::Reference {
                group: 0,
                record: 20
            }
        ],
        "the_dependency_repairs_census"
    );
}
