//! **A co-op mission's return** (ADR 0222 §9): the career's
//! [`MissionReturn`] made from the match host's finished session, as single
//! player's flight makes one from its client (`mercs-client`'s
//! `campaign::returned_from`, which reads the client's own state and stays
//! where it is). The same parts: the result block from the player's star,
//! every launched Mech's returned configuration, the pilots' reports, the
//! salvage records and the handoff; and each person's place and kills.

use mercs_assets::mission_runtime::{self as assembly, AssemblyReport};
use mercs_campaign::career::{Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_campaign::salvage::Recovery;
use mercs_session::coop::{CoopSeating, SeatCraft};
use mercs_shell::shell::{MechDamage, MissionReturn, PilotReport, SectionReport};
use mercs_sim::ai::ActorAllegiance;
use mercs_sim::mech::MechState;
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::power::EJECTED;
use mercs_sim::result::{CareerHandoff, MissionResult};

/// What a co-op mission hands the commander's shell: the return, and each
/// person's lance place beside their kills.
#[derive(Debug, Clone, PartialEq)]
pub struct CoopReturn {
    pub returned: MissionReturn,
    pub people: Vec<(usize, u32)>,
}

/// The result block from the player's star, as single player's
/// (`campaign::mission_result`): the outcome the mission's sequencer
/// latched, each objective's kind and text from the star's table.
#[must_use]
pub fn mission_result(
    runtime: &MissionRuntime,
    abandoned: bool,
    closure: &[(String, Vec<u8>)],
) -> MissionResult {
    let star = runtime.mission.player_star().unwrap_or(0);
    let outcome = if abandoned {
        0
    } else {
        match runtime.mission.outcome() {
            Some(Status::Succeeded) => mercs_sim::result::OUTCOME_SUCCESS,
            Some(Status::Failed) => 3,
            Some(Status::TimedOut) => 4,
            _ => 0,
        }
    };
    let tables = assembly::mission_tables(closure);
    let table = tables.get(star);
    MissionResult::from_star(&runtime.mission, star, outcome, *b"MRES", |index| {
        let record = table.and_then(|t| t.records.get(index));
        let kind = record.map_or(0, |r| r.result_kind);
        let text = record.map_or_else(
            || format!("Objective {}", index + 1),
            |r| r.description.clone(),
        );
        (kind, text)
    })
}

fn sections_of(state: &MechState) -> [SectionReport; 8] {
    let mut out = [SectionReport::default(); 8];
    for (report, section) in out.iter_mut().zip(&state.sections) {
        *report = SectionReport {
            front_armor: section.front_armor.round() as i32,
            rear_armor: section.rear_armor.round() as i32,
            internal: section.internal.round() as i32,
        };
    }
    out
}

/// A salvage record's sections as the Mech died, as single player's
/// (`campaign::recovery_sections`).
fn recovery_sections(mech: &MechState) -> [[i32; 3]; 8] {
    let at_death = mech.sections_at_death.unwrap_or(mech.sections);
    let armour = mech.spec.armour_scale();
    let structure = mech.spec.structure_scale();
    std::array::from_fn(|i| {
        let s = at_death[i];
        if s.internal <= 0.0 && (s.front_armor <= 0.0 || s.rear_armor <= 0.0) {
            [0; 3]
        } else {
            [
                (s.front_armor / armour) as i32,
                (s.rear_armor / armour) as i32,
                (s.internal / structure) as i32,
            ]
        }
    })
}

/// **The return of a finished co-op mission**: `runtime` the match host's,
/// `fallen` each pilot's Mech as it was destroyed (the host's latch; a
/// player's Mech comes home in that state, ADR 0222 §9), `report` and
/// `closure` the assembly's, `launch` and `seating` what the mission was
/// launched with.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn coop_return(
    runtime: &MissionRuntime,
    fallen: &std::collections::BTreeMap<usize, MechState>,
    report: &AssemblyReport,
    closure: &[(String, Vec<u8>)],
    launch: &Launch,
    seating: &CoopSeating,
    launched_under: Ruleset,
    abandoned: bool,
) -> CoopReturn {
    // **Whether the career's Mechs fly this scene** (the commander's and the
    // AI lance's): not on the four that author their own player, where the
    // commander flies the scene's own Mech and nothing of his comes home, as
    // in single player. A person there flies their career Mech (mcc4, out3)
    // or a craft of the scene's (sig2, sig4; ADR 0222 §12), and only a
    // career Mech comes home.
    let flies = mercs_session::launch::career_lance_reaches(closure);
    let group = runtime.pilots[0].group;
    let mut damage = Vec::new();
    let mut pilots = Vec::new();
    let mut people = Vec::new();
    use mercs_campaign::combat::returned_config as returned;
    // A pilot's Mech as it fell, else as the mission left it.
    let state = |p: usize| {
        fallen
            .get(&p)
            .or_else(|| runtime.pilots.get(p).map(|x| &x.mech))
    };
    // The weapon groups pilot `p` left the Mech he launched in with.
    let grouping = |p: usize, launched: &Mech, mech: &MechState| {
        let modes = runtime.pilots.get(p)?.group_fire_by_group;
        let keys = runtime.group_keys;
        Some(mercs_campaign::combat::flown_grouping(
            launched, mech, modes, keys,
        ))
    };
    // The commander, pilot 0.
    if flies && let Some(identity) = launch.player.mech.identity {
        let mech = state(0).unwrap_or(&runtime.pilots[0].mech);
        damage.push(MechDamage {
            grouping: grouping(0, &launch.player.mech, mech),
            configuration: Some(returned(&launch.player.mech.config, mech)),
            identity,
            sections: sections_of(mech),
        });
    }
    // Each person, a pilot after him: their kills and report always, their
    // Mech's damage when they flew their career's.
    for &(p, place) in &seating.pilots {
        let (Some(seat), Some(pilot)) = (launch.lance.get(place), runtime.pilots.get(p)) else {
            continue;
        };
        if *seating.craft_of(p) == SeatCraft::Career
            && let Some(identity) = seat.mech.identity
        {
            let mech = state(p).unwrap_or(&pilot.mech);
            damage.push(MechDamage {
                grouping: grouping(p, &seat.mech, mech),
                configuration: Some(returned(&seat.mech.config, mech)),
                identity,
                sections: sections_of(mech),
            });
        }
        let kills = runtime.confirmed_kills_of(p);
        if let Some(identity) = seat.person {
            pilots.push(PilotReport {
                identity,
                kills: Some(kills),
                ejected: Some(pilot.mech.power.state == EJECTED),
            });
        }
        people.push((place, kills));
    }
    if flies {
        // The career's AI lance mates, as single player reads them.
        for actor in runtime.ai.iter().filter(|a| a.group == group) {
            let slot = usize::try_from(actor.formation_slot).unwrap_or(0);
            if slot == 0 {
                continue;
            }
            let Some(seat) = launch.lance.get(slot - 1) else {
                continue;
            };
            if seating.pilot_of(slot - 1).is_some() {
                continue;
            }
            if let Some(identity) = seat.mech.identity {
                damage.push(MechDamage {
                    grouping: None,
                    configuration: Some(returned(&seat.mech.config, &actor.mech)),
                    identity,
                    sections: sections_of(&actor.mech),
                });
            }
            if let Some(identity) = seat.person {
                pilots.push(PilotReport {
                    identity,
                    kills: None,
                    ejected: Some(actor.mech.power.state == EJECTED),
                });
            }
        }
    }
    if let Some(identity) = launch.player.person {
        pilots.insert(
            0,
            PilotReport {
                identity,
                kills: Some(runtime.confirmed_kills()),
                ejected: Some(runtime.player_ejected()),
            },
        );
    }
    let (mechs, others) = runtime.handoff_kills();
    let returned = MissionReturn {
        aerotech_lost: None,
        launched_under,
        pilots,
        recovery: recovery(runtime, report, launch, seating, flies),
        result: mission_result(runtime, abandoned, closure),
        handoff: CareerHandoff {
            status: if runtime.player_ejected() {
                mercs_shell::shell::PILOT_EJECTED
            } else if runtime.pilots[0].mech.destroyed {
                mercs_shell::shell::PILOT_DEAD
            } else {
                mercs_shell::shell::PILOT_ALIVE
            },
            kills_first: u16::try_from(mechs).unwrap_or(u16::MAX),
            kills_second: u16::try_from(others).unwrap_or(u16::MAX),
        },
        damage,
    };
    CoopReturn { returned, people }
}

/// The salvage candidates as single player's (`campaign::mission_recovery`):
/// own-side wrecks (the commander's, each person's, the AI's) and enemy
/// Mechs the commander killed; rolls from the mission's tick. On a scene
/// the career's Mechs do not fly (`flies` false) single player recovers
/// nothing, and co-op only a person's career Mech (mcc4, out3). A wreck that
/// was a company Mech carries its identity (ADR 0290), by the seat alone, as
/// [`coop_return`] ties each Mech's damage.
fn recovery(
    runtime: &MissionRuntime,
    report: &AssemblyReport,
    launch: &Launch,
    seating: &CoopSeating,
    flies: bool,
) -> Vec<Recovery> {
    let mut records = Vec::new();
    let mut seed = runtime.tick as u32;
    let mut record = |key: String, label: String, mech: &MechState, company: Option<i32>| {
        let sections = recovery_sections(mech);
        let rolls = std::array::from_fn(|_| {
            seed = seed.wrapping_mul(214013).wrapping_add(2531011);
            ((seed >> 16) & 0x7fff) as u16
        });
        Recovery {
            chassis: format!("{key}00"),
            label,
            sections,
            rolls,
            gift: false,
            company,
            name: None,
        }
    };
    if flies && runtime.pilots[0].mech.destroyed {
        records.push(record(
            launch.player.mech.chassis_key.clone(),
            launch.player.mech.config.display_name.clone(),
            &runtime.pilots[0].mech,
            launch.player.mech.identity,
        ));
    }
    for &(p, place) in &seating.pilots {
        if *seating.craft_of(p) == SeatCraft::Career
            && let (Some(seat), Some(pilot)) = (launch.lance.get(place), runtime.pilots.get(p))
            && pilot.mech.destroyed
        {
            records.push(record(
                seat.mech.chassis_key.clone(),
                seat.mech.config.display_name.clone(),
                &pilot.mech,
                seat.mech.identity,
            ));
        }
    }
    if !flies {
        return records;
    }
    for actor in &runtime.ai {
        if !actor.mech.destroyed || actor.mech.spec.actor_class != 1 {
            continue;
        }
        let own = actor.group == runtime.pilots[0].group;
        let (hostile, killed_by_player) = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
            .map(|handle| {
                let enemy = runtime
                    .world
                    .actors
                    .get(i32::from(handle.slot()))
                    .is_some_and(|o| o.allegiance == Some(ActorAllegiance::Opposing));
                (
                    enemy,
                    runtime.killer_of(handle) == Some(Some(runtime.player_shot_source())),
                )
            })
            .unwrap_or((false, false));
        // A Mech a player may own, by its configuration (ADR 0308).
        let configuration = report
            .actor_configurations
            .get(actor.actor_index)
            .map_or("", String::as_str);
        if !mercs_campaign::salvage::candidate_allowed(
            actor.mech.destroyed,
            actor.mech.spec.actor_class == 1,
            configuration,
            own,
            hostile,
            killed_by_player,
        ) {
            continue;
        }
        let Some(chassis) = report.actor_chassis.get(actor.actor_index) else {
            continue;
        };
        let Some(row) = mercs_campaign::catalog::CHASSIS.iter().find(|row| {
            row.stem
                .chars()
                .take(8)
                .collect::<String>()
                .eq_ignore_ascii_case(chassis)
        }) else {
            continue;
        };
        let label = report
            .actor_labels
            .get(actor.actor_index)
            .cloned()
            .unwrap_or_else(|| chassis.clone());
        // An AI lance mate's seat, as the return reports its damage: not one
        // a person sits in.
        let company = usize::try_from(actor.formation_slot)
            .ok()
            .filter(|&slot| own && slot > 0 && seating.pilot_of(slot - 1).is_none())
            .and_then(|slot| launch.lance.get(slot - 1))
            .and_then(|seat| seat.mech.identity);
        records.push(record(row.key.into(), label, &actor.mech, company));
    }
    records
}
