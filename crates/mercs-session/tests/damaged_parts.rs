//! **A damaged part does nothing in flight and comes home as it left** (ADR
//! 0336): a Catapult whose first weapon, a heat sink and a jump jet are
//! damaged is launched through the launch's own codec, as the player's and as
//! a lance mate's. The weapon is out of action from the first tick and never
//! opens, the cooling and the lift are a part's less, and what the mission
//! returns is the configuration that launched. The same Mech whole is the
//! control.
//!
//! Archive test: `MERCS_PRJ` names the archive.

use mercs_app::input::ActionState;
use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::combat::returned_mech;
use mercs_campaign::ruleset::Ruleset;
use mercs_campaign::save;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::SimInput;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechState;

const SECOND: i32 = 181;
const CATAPULT: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn catapult(bytes: &[u8], identity: i32) -> Mech {
    Mech {
        identity: Some(identity),
        chassis_key: "cat".to_owned(),
        designation: CATAPULT.to_owned(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: Some(identity),
        pending_change: false,
        lab_committed: false,
        config: mercs_assets::mission_runtime::authored_config(bytes, CATAPULT)
            .expect("the Catapult is in the archive"),
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
    }
}

/// `weapon`, its first heat sink and its first jump jet damaged.
fn hurt(mut mech: Mech, weapon: u16) -> Mech {
    let fitted = |family: u16| {
        let pieces = mech.config.pieces.iter();
        let mut codes = pieces.flat_map(|p| p.active_critical_slots()).copied();
        codes.find(|code| code / 50 * 50 == family)
    };
    let (sink, jet) = (fitted(8000).expect("a sink"), fitted(8500).expect("a jet"));
    mech.damaged_parts = [weapon, sink, jet].into();
    mech
}

fn mission(bytes: &[u8], player: &Mech, mate: &Mech) -> Session {
    let slot = |mech: &Mech| LanceSlot {
        mech: mech.clone(),
        person: mech.identity,
        person_name: "Pilot".to_owned(),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    };
    let launch = Launch {
        generated: None,
        crest: None,
        scene: "bet1scn1".to_owned(),
        player: slot(player),
        lance: vec![slot(mate)],
        aerotech: None,
        star_index: 0,
        ruleset: Ruleset::ENHANCED,
    };
    let launch = save::decode_launch(&save::encode_launch(&launch)).expect("the launch reads");
    let rules = FlightRules::of(launch.ruleset);
    let options = mercs_session::world_repair::options(&rules);
    assembly::assemble(bytes, &[], None, Some(&launch), &rules, options)
        .expect("the mission assembles")
        .session
}

fn mate(session: &Session) -> &MechState {
    let runtime = &session.runtime;
    let group = runtime.pilots[0].group;
    let mut lance = runtime.ai.iter().filter(|a| a.group == group);
    &lance
        .find(|a| a.formation_slot > 0)
        .expect("the lance mate")
        .mech
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_damaged_part_does_nothing_in_flight_and_comes_home() {
    let bytes = archive();
    let whole = [catapult(&bytes, 1), catapult(&bytes, 2)];
    // Started up, nobody shooting, each group's key tapped in turn.
    let opened = |session: &mut Session| {
        for actor in &mut session.runtime.ai {
            actor.mech.slots.clear();
        }
        session.sim_input(SimInput::SelectWeapon(Some(0)));
        for _ in 0..30 * SECOND {
            session.step(&ActionState::default());
        }
        let mut opened = Vec::new();
        for tick in 0..10 * SECOND {
            let group = u8::try_from(tick / SECOND % 5).unwrap();
            session.step(&ActionState {
                fire_group: (tick % SECOND < 2).then_some(group),
                ..ActionState::default()
            });
            let shots = &session.runtime.pilots[0].mech.last_shots;
            opened.extend(shots.iter().map(|s| s.slot));
        }
        opened
    };
    // The weapon the whole Mech opens first is the one damaged.
    let mut flown = mission(&bytes, &whole[0], &whole[1]);
    let fired = opened(&mut flown);
    let first = *fired.first().expect("whole, it fires");
    let weapon = flown.runtime.pilots[0].mech.slots[first]
        .mount
        .equipment_code;
    let hurt = whole.clone().map(|mech| hurt(mech, weapon));
    let control = mission(&bytes, &whole[0], &whole[1]);
    let mut session = mission(&bytes, &hurt[0], &hurt[1]);
    let of = |s: &Session| [s.runtime.pilots[0].mech.clone(), mate(s).clone()];
    for (n, (ours, whole)) in of(&session).iter().zip(&of(&control)).enumerate() {
        for (at, slot) in ours.slots.iter().enumerate() {
            assert_eq!(slot.destroyed, at == first, "{n}: weapon {at}");
        }
        assert!(whole.slots.iter().all(|slot| !slot.destroyed));
        assert_eq!(ours.slots.len(), whole.slots.len(), "listed still");
        assert_eq!(ours.jump_jets, whole.jump_jets - 1, "{n}");
        assert!(ours.heat.dissipation_per_tick < whole.heat.dissipation_per_tick);
        assert_eq!(returned_mech(&hurt[n], ours), hurt[n].config, "{n}: home");
    }
    let fired = opened(&mut session);
    assert!(!fired.is_empty() && !fired.contains(&first), "{fired:?}");
    assert!(session.runtime.pilots[0].mech.slots[first].destroyed);

    // A section lost takes its damaged parts with it.
    let mut fallen = session.runtime.pilots[0].mech.clone();
    let jet = hurt[0].damaged_parts.iter().copied().max().unwrap();
    let pieces = &hurt[0].config.pieces;
    let at = pieces
        .iter()
        .position(|p| p.active_critical_slots().contains(&jet));
    fallen.sections[at.unwrap()].internal = 0.0;
    let home = returned_mech(&hurt[0], &fallen);
    let kept = home
        .pieces
        .iter()
        .any(|p| p.active_critical_slots().contains(&jet));
    assert!(!kept);
}
