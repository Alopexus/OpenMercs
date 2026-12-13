//! **How four more missions end, flown by a script** (wave 5's G12; the
//! owner's answer after stage 9: "We should repair the objective issues
//! present in sig3, sig4, spa1 and spa2 as well").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration objective_endings:: -- --ignored --nocapture
//! ```
//!
//! Each scene is flown by a script that sets the player on the targets of
//! the player's records it names, in order (each once that record is active,
//! staying on the last one reached until the next is), and destroys the AI
//! actors bound to the records it names to kill; his sections are kept whole.
//! Every status change of the player's star, and of the groups that act on
//! it, is printed, with the tick the star stops running and the mandatory
//! records still holding it, under the table as authored and as repaired.

use mercs_sim::mech::MechInput;
use mercs_sim::mission::{Requirement, Status};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::objective_repairs::{self, ObjectiveRepairs};
use mercs_sim::unbound_targets::UnboundTargets;

use crate::common::{archive, stand_ins};
use crate::helicopters::flight;

/// What one scripted flight saw.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Ended {
    /// The tick the player's star stopped running, and how.
    pub(crate) ended: Option<(i32, Status)>,
    /// The mandatory records not succeeded at the run's end.
    pub(crate) holding: Vec<usize>,
    /// The tick each record of `watch` succeeded, if it did.
    pub(crate) reached: Vec<Option<i32>>,
    /// The tick each record of `watch` was first shown, if it was (tick 0
    /// for one shown from the start).
    pub(crate) shown: Vec<Option<i32>>,
}

/// One scripted flight.
pub(crate) struct Script<'a> {
    pub(crate) scene: &'a str,
    /// The player's records to stand on, in order.
    pub(crate) goto: &'a [usize],
    /// The player's records whose bound AI actors are destroyed, once each
    /// is active and `kill_from` has passed.
    pub(crate) kill: &'a [usize],
    pub(crate) kill_from: i32,
    /// The player's records whose success ticks are reported.
    pub(crate) watch: &'a [usize],
    pub(crate) ticks: i32,
    pub(crate) label: &'a str,
}

fn target_of(runtime: &MissionRuntime, star: usize, record: usize) -> Option<Vector3> {
    let handle = *runtime.bound.get(star)?.get(record)?.handles().first()?;
    runtime.world.position(handle)
}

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

fn destroy_bound(runtime: &mut MissionRuntime, star: usize, record: usize) -> usize {
    let handles: Vec<_> = runtime.bound[star][record].handles().to_vec();
    let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
    let mut destroyed = 0;
    for slot in 0..runtime.ai.len() {
        let index = runtime.ai[slot].actor_index;
        let own = runtime.actor_handles.get(index).copied().flatten();
        if own.is_some_and(|h| handles.contains(&h)) && !runtime.ai[slot].mech.destroyed {
            runtime.ai[slot].mech.sections[centre].internal = 0.0;
            destroyed += 1;
        }
    }
    destroyed
}

fn holding(runtime: &MissionRuntime, star: usize) -> Vec<usize> {
    let spec = &runtime.mission.spec.stars[star];
    let states = &runtime.mission.objectives[star];
    spec.objectives
        .iter()
        .enumerate()
        .filter(|(r, o)| {
            o.requirement == Requirement::Mandatory && states[*r].status != Status::Succeeded
        })
        .map(|(r, _)| r)
        .collect()
}

/// Fly `script` under `rule`, printing what moves.
pub(crate) fn fly(bytes: &[u8], script: &Script<'_>, rule: ObjectiveRepairs) -> Ended {
    fly_with(bytes, script, rule, UnboundTargets::Corrected)
}

/// [`fly`] with a record that bound nothing answered under `unbound` (G13).
pub(crate) fn fly_with(
    bytes: &[u8],
    script: &Script<'_>,
    rule: ObjectiveRepairs,
    unbound: UnboundTargets,
) -> Ended {
    let shipped = mercs_sim::mission_runtime::StandIns {
        difficulty: Some(mercs_sim::difficulty::Difficulty::Medium),
        ..stand_ins()
    };
    let mut flight = flight(bytes, script.scene, shipped).expect("the scene assembles");
    let runtime = &mut flight.runtime;
    runtime.path_fly_on = Some(256_000.0);
    runtime.unbound_targets = unbound;
    mercs_sim::unbound_targets::rebind(runtime, script.scene, &flight.registrations);
    mercs_sim::unbound_targets::correct(
        runtime,
        script.scene,
        &flight.registrations,
        mercs_sim::unbound_targets::BindingCorrections::Corrected,
    );

    // R13: the flying craft's rules and the steering's column, when
    // `MERCS_R13_*` names them (`flying_craft`).
    crate::flying_craft::levers(runtime);
    let repaired = objective_repairs::apply(&mut runtime.mission, script.scene, rule);
    let star = runtime.mission.player_star().expect("a player's star");
    let label = format!("{} {} {rule:?} {unbound:?}", script.scene, script.label);
    println!(
        "{label}: repaired {repaired:?}; the player at {:?}",
        runtime.pilots[0].mech.position
    );
    for (record, objective) in runtime.mission.spec.stars[star]
        .objectives
        .iter()
        .enumerate()
    {
        println!(
            "{label}: record {record} kind {:#x} {:?} {} target at {:?}",
            objective.kind_mask,
            objective.requirement,
            if objective.visible { "shown" } else { "hidden" },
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
    let mut visible: Vec<bool> = runtime.mission.objectives[star]
        .iter()
        .map(|o| o.visible)
        .collect();
    let mut seen = Ended {
        reached: vec![None; script.watch.len()],
        shown: script
            .watch
            .iter()
            .map(|&r| runtime.mission.objectives[star][r].visible.then_some(0))
            .collect(),
        ..Ended::default()
    };
    let mut killed = vec![false; script.kill.len()];
    while runtime.tick - start < script.ticks {
        let tick = runtime.tick - start;
        let state = |runtime: &MissionRuntime, r: usize| runtime.mission.objectives[star][r].status;
        // The first record of `goto` not succeeded: stand on it once it is
        // active and shown to the player; until then stay on the last one
        // reached (a pilot who goes where he is told).
        if tick % 60 == 0
            && let Some(&next) = script
                .goto
                .iter()
                .find(|&&r| state(runtime, r) != Status::Succeeded)
            && state(runtime, next) == Status::Active
            && runtime.mission.objectives[star][next].visible
            && let Some(at) = target_of(runtime, star, next)
        {
            set_player_at(runtime, at);
        }
        if tick >= script.kill_from {
            for (n, &record) in script.kill.iter().enumerate() {
                if !killed[n] && state(runtime, record) == Status::Active {
                    let count = destroy_bound(runtime, star, record);
                    println!("{label}: tick {tick:>6} destroyed {count} bound to record {record}");
                    killed[n] = true;
                }
            }
        }
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        let tick = runtime.tick - start;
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
        for (r, objective) in runtime.mission.objectives[star].iter().enumerate() {
            if visible[r] != objective.visible {
                println!(
                    "{label}: tick {tick:>6} record {r} {}",
                    if objective.visible { "shown" } else { "hidden" }
                );
                visible[r] = objective.visible;
            }
        }
        for (n, &record) in script.watch.iter().enumerate() {
            if seen.reached[n].is_none() && state(runtime, record) == Status::Succeeded {
                seen.reached[n] = Some(tick);
            }
            if seen.shown[n].is_none() && runtime.mission.objectives[star][record].visible {
                seen.shown[n] = Some(tick);
            }
        }
        if seen.ended.is_none() && runtime.mission.stars[star].status.is_terminal() {
            seen.ended = Some((tick, runtime.mission.stars[star].status));
            println!(
                "{label}: tick {tick:>6} the player's star {:?}: the mission ends; the player at {:?}",
                runtime.mission.stars[star].status, runtime.pilots[0].mech.position
            );
        }
        if tick % 6_000 == 0 {
            println!(
                "{label}: tick {tick:>6} holding {:?}, the player at ({:.0}, {:.0}, {:.0})",
                holding(runtime, star),
                runtime.pilots[0].mech.position.x,
                runtime.pilots[0].mech.position.y,
                runtime.pilots[0].mech.position.z
            );
        }
        if seen.ended.is_some() && runtime.mission_over() {
            break;
        }
    }
    seen.holding = holding(runtime, star);
    println!("{label}: {seen:?}");
    seen
}

/// **The diagnostic**: `MERCS_ENDING_SCENE` flown by the scripts given as
/// `MERCS_ENDING_GOTO` and `MERCS_ENDING_KILL` (comma-separated records),
/// `MERCS_ENDING_KILL_FROM` (ticks) and `MERCS_TICKS`, under both rules.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ; a diagnostic"]
fn an_ending_flown_by_a_script_diagnostic() {
    let bytes = archive();
    let list = |name: &str| -> Vec<usize> {
        std::env::var(name)
            .ok()
            .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
            .unwrap_or_default()
    };
    let scene = std::env::var("MERCS_ENDING_SCENE").unwrap_or_else(|_| "sig3scn1".to_owned());
    let goto = list("MERCS_ENDING_GOTO");
    let kill = list("MERCS_ENDING_KILL");
    let watch = list("MERCS_ENDING_WATCH");
    let kill_from = std::env::var("MERCS_ENDING_KILL_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let ticks = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000);
    for rule in [ObjectiveRepairs::Authored, ObjectiveRepairs::Corrected] {
        fly(
            &bytes,
            &Script {
                scene: &scene,
                goto: &goto,
                kill: &kill,
                kill_from,
                watch: &watch,
                ticks,
                label: "diagnostic",
            },
            rule,
        );
    }
}

/// **Each of the four is shown what holds its end when it holds it, and
/// ends when it is done**, under the tables as authored (the repair leaves
/// all four as authored):
///
/// - sig3: "New Dust-Off: Nav Beta" (record 5) is shown when the pirate
///   DropShip has waited 20 s at Nav Alpha (its group's control grants the
///   unreachable `sig3gou8`, record 11, which hides Alpha and shows Beta);
///   the pilot at Nav Alpha goes to Beta, its guard (`sig3ens4`, record 6,
///   220 m from it) destroyed, and the mission ends as the DropShip reaches
///   Nav B (control 9 grants "Defend Pirate Drop-Ship").
/// - sig4: the same table but Beta active from the hidden reach at Alpha;
///   the pilot at Alpha, the mission ends when the DropShip reaches Nav A
///   with `sig4ens2` destroyed (its group's control sets the player's star
///   succeeded), as authored.
/// - spa1: "Defend Engines" (record 11) is shown at 251 s by a timer (record
///   10, 250 s) and is granted with "Defend Command Center" when all four
///   enemy groups die (records 2 and 13): the end never waits on it.
/// - spa2: "Destroy Boarding Harpoons" (record 2, 300 s from the start) is
///   shown at 41 s by a timer (record 9, 40 s).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_four_show_what_holds_their_end_and_end_when_it_is_done() {
    let bytes = archive();
    let rule = ObjectiveRepairs::Corrected;
    let sig3 = fly(
        &bytes,
        &Script {
            scene: "sig3scn1",
            goto: &[1, 5],
            kill: &[6],
            kill_from: 115_200,
            watch: &[5, 8],
            ticks: 200_000,
            label: "as shown, Beta's guard destroyed",
        },
        rule,
    );
    assert!(
        sig3.shown[0].is_some_and(|t| t > 100_000),
        "Beta shown: {sig3:?}"
    );
    assert!(sig3.reached[0].is_some(), "Beta reached");
    assert!(
        matches!(sig3.ended, Some((_, Status::Succeeded))),
        "{sig3:?}"
    );
    let sig4 = fly(
        &bytes,
        &Script {
            scene: "sig4scn1",
            goto: &[1, 5],
            // `sig4ens2` (record 10's group 4 at Nav A: the Ryoken and the
            // Black Hawk) destroyed by the script at the tick the AI's
            // fight destroyed it under the formation misread (59,207):
            // with every member in its authored seat (R14, `RULE` 64) the
            // Black Hawk starts 170 m from where the misread put it and the
            // fight about Nav A runs otherwise, and this test is about the
            // end the table holds, not that fight.
            kill: &[10],
            kill_from: 59_200,
            watch: &[1, 5],
            ticks: 150_000,
            label: "as shown",
        },
        rule,
    );
    assert!(sig4.reached[0].is_some(), "Alpha reached");
    assert!(
        matches!(sig4.ended, Some((_, Status::Succeeded))),
        "{sig4:?}"
    );
    let spa1 = fly(
        &bytes,
        &Script {
            scene: "spa1scn1",
            goto: &[],
            kill: &[3, 4, 5, 6],
            kill_from: 400,
            watch: &[1, 11],
            ticks: 60_000,
            label: "the enemy destroyed",
        },
        rule,
    );
    assert!(
        matches!(spa1.ended, Some((_, Status::Succeeded))),
        "{spa1:?}"
    );
    assert_eq!(spa1.reached[0], spa1.reached[1], "granted together");
    let spa1_idle = fly(
        &bytes,
        &Script {
            scene: "spa1scn1",
            goto: &[],
            kill: &[],
            kill_from: 0,
            watch: &[11],
            ticks: 50_000,
            label: "idle",
        },
        rule,
    );
    assert!(
        spa1_idle.shown[0].is_some_and(|t| (45_000..46_000).contains(&t)),
        "Defend Engines shown at 251 s: {spa1_idle:?}"
    );
    let spa2 = fly(
        &bytes,
        &Script {
            scene: "spa2scn1",
            goto: &[],
            kill: &[],
            kill_from: 0,
            watch: &[2],
            ticks: 10_000,
            label: "idle",
        },
        rule,
    );
    assert!(
        spa2.shown[0].is_some_and(|t| (7_300..7_500).contains(&t)),
        "the harpoons shown at 41 s: {spa2:?}"
    );
}
