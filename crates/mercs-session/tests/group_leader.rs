//! **A rule that names the leader's selector goes to the group's leader**
//! (`RULE` 151, ADR 0323; the owner, 23 December 2026, on the second of two
//! wingmen, who after a kill walked to the wrong place).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test group_leader -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::{LeaderSelector, Ruleset};
use mercs_maths::Maths;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::SimInput;
use mercs_session::rules::FlightRules;
use mercs_sim::ai::GROUP_LEADER_SELECTOR;

/// Ticks a second.
const SECOND: i32 = 181;
/// *Attack My Target* in the command table.
const ATTACK: usize = 2;
/// *In Formation*, and *attack*.
const FOLLOW: i16 = 5;
const ATTACKING: i16 = 3;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn slot(bytes: &[u8], designation: &str, person: i32) -> LanceSlot {
    LanceSlot {
        mech: Mech {
            identity: None,
            chassis_key: designation[..3].to_owned(),
            designation: designation.to_owned(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: mercs_assets::mission_runtime::authored_config(bytes, designation)
                .expect("the configuration is in the archive"),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        },
        person: Some(person),
        person_name: format!("Pilot {person}"),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

/// `scene` with two wingmen beside the player.
fn start(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Option<Session> {
    let launch = Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, "atl00std", 0),
        lance: (1..=2).map(|n| slot(bytes, "cmd00std", n)).collect(),
        aerotech: None,
        star_index: 0,
        ruleset,
    };
    let rules = FlightRules::of(ruleset);
    let options = mercs_session::world_repair::options(&rules);
    assembly::assemble(bytes, &[], None, Some(&launch), &rules, options).map(|built| built.session)
}

/// The AI slot of the player's lancemate at formation slot `slot`.
fn mate(session: &Session, slot: i32) -> usize {
    let runtime = &session.runtime;
    let group = runtime.pilots[0].group;
    let mut ai = runtime.ai.iter();
    ai.position(|a| a.group == group && a.formation_slot == slot)
        .expect("he flies")
}

/// The nearest living hostile Mech to the player: its AI slot.
fn nearest_hostile(session: &Session) -> Option<usize> {
    let runtime = &session.runtime;
    let player = runtime.pilots[0].mech.position;
    (0..runtime.ai.len())
        .filter(|&slot| {
            let actor = &runtime.ai[slot];
            let hostile = runtime.actor_handles[actor.actor_index]
                .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
                .is_some_and(|object| {
                    object.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                });
            hostile && !actor.mech.destroyed && actor.mech.spec.actor_class == 1
        })
        .min_by_key(|slot| {
            let at = runtime.ai[*slot].mech.position;
            (at.x - player.x).hypotenuse(at.z - player.z) as i64
        })
}

/// **After a kill both wingmen come back to the player**, sent at the same
/// Mech, which is brought down once both are attacking it: each follows the
/// player himself, and three minutes later stands within 200 m of him.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn after_a_kill_both_wingmen_come_back_to_the_player() {
    let bytes = archive();
    for preset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        let mut session = start(&bytes, "bet1scn1", preset).expect("bet1scn1");
        for actor in &mut session.runtime.ai {
            actor.mech.slots.clear();
        }
        let idle = ActionState::default();
        for _ in 0..10 * SECOND {
            session.step(&idle);
        }
        let index = session.runtime.pilots[0].actor_index.expect("an actor");
        let player = session.runtime.actor_handles[index].expect("in the world");
        let target = nearest_hostile(&session).expect("a hostile");
        let handle = session.runtime.actor_handles[session.runtime.ai[target].actor_index];
        session.runtime.pilots[0].lock = handle;
        for addressee in [1, 2] {
            session.sim_input(SimInput::IssueOrder {
                addressee,
                command: ATTACK,
            });
        }
        let mates = [1, 2].map(|slot| mate(&session, slot));
        let mut wrong = Vec::new();
        let mut down = None;
        for second in 0..480 {
            for _ in 0..SECOND {
                session.step(&idle);
            }
            let attacking = |mate: &usize| session.runtime.ai[*mate].rules.state == ATTACKING;
            if down.is_none() && mates.iter().all(attacking) {
                down = Some(second);
                let head = &mut session.runtime.ai[target].mech.sections[0];
                (head.internal, head.front_armor, head.rear_armor) = (0.0, 0.0, 0.0);
            }
            let at = session.runtime.pilots[0].mech.position;
            for (n, mate) in mates.iter().enumerate() {
                let him = &session.runtime.ai[*mate];
                let apart = (him.mech.position.x - at.x).hypotenuse(him.mech.position.z - at.z);
                let (state, working) = (him.rules.state, him.rules.targets.working);
                if second % 10 == 9 {
                    println!(
                        "{:?}\t{second}\tmate {}\tstate {state}\tat {working:#06x}\t{:.0} m",
                        preset.rules.preset(),
                        n + 1,
                        apart / 100.0
                    );
                }
                let there = (state, working) == (FOLLOW, player.0) && apart < 20_000.0;
                if down == Some(second - 180) && !there {
                    wrong.push((n + 1, state, working, apart / 100.0));
                }
            }
        }
        assert!(
            down.is_some_and(|down| down < 300),
            "both attack it: {down:?}"
        );
        assert!(wrong.is_empty(), "not with the player: {wrong:?}");
    }
}

/// How the groups of one flight stood, a line a map: the actor-seconds each
/// spent following the raw selector, in the player's group and in the others.
struct Held {
    ours: i32,
    theirs: i32,
    /// `(second, group, formation slot, their leader's world slot)` of each
    /// other group's actor that first held it.
    who: Vec<(i32, u8, i32, u8)>,
    /// What stands at the end, for a comparison: the destroyed, the statuses.
    end: String,
}

/// Five minutes of `scene`, everybody armed: the player, kept whole, walks at
/// the nearest hostile Mech, and his two wingmen are sent at it.
fn fight(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Option<Held> {
    let mut session = start(bytes, scene, ruleset)?;
    let whole = session.runtime.pilots[0].mech.sections;
    let mut held = Held {
        ours: 0,
        theirs: 0,
        who: Vec::new(),
        end: String::new(),
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut drive = ActionState::default();
    for second in 0..480 {
        let target = nearest_hostile(&session);
        if let Some(target) = target {
            let handle = session.runtime.actor_handles[session.runtime.ai[target].actor_index];
            session.runtime.pilots[0].lock = handle;
            if second % 30 == 10 {
                for addressee in [1, 2] {
                    session.sim_input(SimInput::IssueOrder {
                        addressee,
                        command: ATTACK,
                    });
                }
            }
            let mech = &session.runtime.pilots[0].mech;
            let to = session.runtime.ai[target].mech.position;
            let bearing = (to.x - mech.position.x).arctangent2(to.z - mech.position.z);
            let off =
                (bearing.to_degrees() - mech.heading_degrees + 540.0).rem_euclid(360.0) - 180.0;
            drive = ActionState {
                throttle: 1.0,
                turn: (off / 30.0).clamp(-1.0, 1.0),
                ..ActionState::default()
            };
        }
        for _ in 0..SECOND {
            session.step(&drive);
            session.runtime.pilots[0].mech.sections = whole;
        }
        let ours = session.runtime.pilots[0].group;
        for (slot, actor) in session.runtime.ai.iter().enumerate() {
            let raw = actor.rules.targets.working == GROUP_LEADER_SELECTOR;
            if actor.mech.destroyed || !raw {
                continue;
            }
            if actor.group == ours {
                held.ours += 1;
                continue;
            }
            held.theirs += 1;
            if seen.insert(slot) {
                let leader = session.runtime.world.group_leader(u32::from(actor.group));
                held.who.push((
                    second,
                    actor.group,
                    actor.formation_slot,
                    leader.unwrap_or(u8::MAX),
                ));
            }
        }
    }
    let down: Vec<usize> = (0..session.runtime.ai.len())
        .filter(|slot| session.runtime.ai[*slot].mech.destroyed)
        .collect();
    let records = session.runtime.mission.objectives.iter();
    let statuses: Vec<Vec<_>> = records
        .map(|star| star.iter().map(|o| o.status as i32).collect())
        .collect();
    held.end = format!("down {down:?} statuses {statuses:?}");
    Some(held)
}

/// **Who holds the raw selector**, on every scene: a census, a line a map.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); a census"]
fn who_follows_the_raw_selector() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
    let part: usize = std::env::var("MERCS_LEADER_PART")
        .ok()
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.leader_selector = match std::env::var("MERCS_LEADER_RULE").as_deref() {
        Ok("slot") => LeaderSelector::WorldSlot,
        Ok("every") => LeaderSelector::EveryGroup,
        _ => LeaderSelector::PlayersGroup,
    };
    let (mut maps, mut theirs) = (0, 0);
    for scene in scenes
        .iter()
        .skip(part % 4)
        .step_by(if part < 4 { 4 } else { 1 })
    {
        let Some(held) = fight(&bytes, scene, ruleset) else {
            println!("RAW\t{scene}\tdoes not assemble");
            continue;
        };
        maps += 1;
        theirs += i32::from(held.theirs > 0);
        println!(
            "RAW\t{scene}\tours {}\ttheirs {}\t{:?}",
            held.ours, held.theirs, held.who
        );
        println!("END\t{scene}\t{}", held.end);
    }
    println!("{maps} maps, {theirs} with another group's actor on it");
}
