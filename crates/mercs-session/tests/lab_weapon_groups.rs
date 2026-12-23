//! **A career Mech flies with the weapon groups and fire modes set for it
//! in the Mechlab** (tester feedback item 23): an Atlas whose later weapons
//! the lab put in group 2 and whose group 1 it put in group fire is
//! accepted, launched (through the launch's own codec, as a recording holds
//! it) and flown on bet1scn1. With no toggle pressed in flight, one tap of
//! group key 1 opens every weapon of group 1 and one tap of group key 2
//! opens one. The same Mech with no mode set opens one weapon a tap (the control),
//! and under Classic, whose toggle is the whole Mech's, the modes are
//! unread and the groups still hold.
//!
//! Archive test: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test lab_weapon_groups -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::career::{LanceSlot, Launch, Mech, Mode};
use mercs_campaign::coop::LabEdit;
use mercs_campaign::lab;
use mercs_campaign::ruleset::Ruleset;
use mercs_campaign::save;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::SimInput;
use mercs_session::rules::FlightRules;

/// Ticks a second.
const SECOND: i32 = 181;
const SCENE: &str = "bet1scn1";
const ATLAS: &str = "atl01std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The archive's Atlas as the career owns it, nothing set.
fn owned_atlas(bytes: &[u8]) -> Mech {
    Mech {
        identity: Some(1),
        chassis_key: "atl".to_owned(),
        designation: ATLAS.to_owned(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: Some(0),
        pending_change: false,
        lab_committed: false,
        config: mercs_assets::mission_runtime::authored_config(bytes, ATLAS)
            .expect("the Atlas is in the archive"),
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
    }
}

/// The Mech after these edits are made in the lab and accepted.
fn accepted(owned: &Mech, edits: &[LabEdit]) -> Mech {
    let mut owned = owned.clone();
    let mut working = lab::WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
    for edit in edits {
        edit.apply(&mut working).expect("the lab makes the edit");
    }
    let mut balance = 0;
    let decision = lab::commit(
        &mut owned,
        &working.mech,
        &mut balance,
        Mode::MercenaryCommander,
    );
    assert_eq!(decision, lab::Accept::Committed { cost: 0 }, "free");
    owned
}

/// The mission started with `mech` as the career's, its launch read back
/// from its codec first, weapon 1 selected as the client's first input
/// does, nothing shooting at the player, and thirty seconds settled.
fn flown(bytes: &[u8], mech: &Mech, ruleset: Ruleset) -> Session {
    let launch = Launch {
        generated: None,
        crest: None,
        scene: SCENE.to_owned(),
        player: LanceSlot {
            mech: mech.clone(),
            person: Some(0),
            person_name: "Pilot".to_owned(),
            attributes: [1, 500, 300, 400, 1, 0, 0, 0],
            livery: None,
        },
        lance: Vec::new(),
        aerotech: None,
        star_index: 0,
        ruleset,
    };
    let restored = save::decode_launch(&save::encode_launch(&launch)).expect("the launch reads");
    // What the mission reads of the Mech: its configuration, the groups in
    // it, and the modes. (The lab's own gate flag does not cross.)
    assert_eq!(restored.player.mech.config, mech.config);
    assert_eq!(restored.player.mech.group_fire, mech.group_fire);
    let rules = FlightRules::of(restored.ruleset);
    let mut session = assembly::assemble(
        bytes,
        &[],
        None,
        Some(&restored),
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the mission assembles")
    .session;
    for actor in &mut session.runtime.ai {
        actor.mech.slots.clear();
    }
    session.sim_input(SimInput::SelectWeapon(Some(0)));
    for _ in 0..30 * SECOND {
        session.step(&ActionState::default());
    }
    session
}

/// One tap of a group key and half a second after it: the weapons opened.
fn tap(session: &mut Session, group: u8) -> Vec<usize> {
    let mut opened = Vec::new();
    for tick in 0..SECOND / 2 + 2 {
        let actions = if tick == 0 {
            ActionState {
                fire_group: Some(group),
                ..ActionState::default()
            }
        } else {
            ActionState::default()
        };
        session.step(&actions);
        for shot in &session.runtime.pilots[0].mech.last_shots {
            if shot.first_of_cycle {
                opened.push(shot.slot);
            }
        }
    }
    opened
}

fn groups(session: &Session) -> Vec<u8> {
    session.runtime.pilots[0]
        .mech
        .slots
        .iter()
        .map(|slot| slot.mount.group)
        .collect()
}

#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_career_mech_flies_the_groups_and_modes_its_lab_set() {
    let bytes = archive();
    let stock = owned_atlas(&bytes);
    let weapons = stock.config.weapons.len();
    assert!(weapons >= 6, "the Atlas's weapons: {weapons}");
    // The first group keeps these, the second takes the rest.
    let kept = weapons - 3;
    println!("{ATLAS}: {weapons} weapons, {kept} kept in group 1, 3 put in group 2");

    // In the lab: the last three weapons to group 2, group 1 to group fire.
    let regroup: Vec<LabEdit> = (kept..weapons)
        .map(|weapon| LabEdit::WeaponGroup { weapon, group: 1 })
        .collect();
    let mut set = regroup.clone();
    set.push(LabEdit::GroupFire {
        group: 0,
        group_fire: true,
    });
    let grouped = accepted(&stock, &regroup);
    let moded = accepted(&stock, &set);
    assert_eq!(grouped.group_fire, [false; 5]);
    assert_eq!(moded.group_fire, [true, false, false, false, false]);
    let wanted: Vec<u8> = (0..weapons).map(|w| u8::from(w >= kept)).collect();

    // Enhanced: a mode a group. Group 1 in group fire from the launch.
    let mut session = flown(&bytes, &moded, Ruleset::ENHANCED);
    assert!(session.runtime.group_keys.per_group(), "Enhanced's column");
    assert_eq!(groups(&session), wanted, "the groups the lab set");
    assert_eq!(
        session.runtime.pilots[0].group_fire_by_group,
        [true, false, false, false, false],
        "the modes the lab set, before any toggle"
    );
    let mut first = tap(&mut session, 0);
    println!("Enhanced, set in the lab: group key 1 opened {first:?}");
    first.sort_unstable();
    assert_eq!(
        first,
        (0..kept).collect::<Vec<_>>(),
        "group 1 in group fire: every weapon of it"
    );
    let second = tap(&mut session, 1);
    println!("Enhanced, set in the lab: group key 2 opened {second:?}");
    assert_eq!(second.len(), 1, "group 2 in chain fire");
    assert!(second[0] >= kept, "a weapon of group 2: {second:?}");

    // The control: the same groups with no mode set open one a tap.
    let mut control = flown(&bytes, &grouped, Ruleset::ENHANCED);
    assert_eq!(groups(&control), wanted);
    assert_eq!(control.runtime.pilots[0].group_fire_by_group, [false; 5]);
    let one = tap(&mut control, 0);
    println!("Enhanced, no mode set: group key 1 opened {one:?}");
    assert_eq!(one.len(), 1, "chain fire, as every Mech starts");

    // And the stock Atlas: every weapon in group 1, as the archive has it.
    let plain = flown(&bytes, &stock, Ruleset::ENHANCED);
    assert_eq!(groups(&plain), vec![0; weapons]);

    // Classic: one toggle for the whole Mech, in chain fire at the start.
    // The modes are unread; the groups hold.
    let mut classic = flown(&bytes, &moded, Ruleset::CLASSIC);
    assert!(!classic.runtime.group_keys.per_group(), "Classic's column");
    assert_eq!(groups(&classic), wanted);
    assert!(classic.runtime.pilots[0].chain_fire, "the original's start");
    let one = tap(&mut classic, 0);
    println!("Classic, set in the lab: group key 1 opened {one:?}");
    assert_eq!(one.len(), 1, "Classic's toggle is not the lab's to set");
    assert!(one[0] < kept, "a weapon of group 1: {one:?}");
}

/// **A career Mech flies the shared groups its lab set** (tester feedback
/// item 29, `RULE` 142): the Atlas's first weapon put in groups 1 and 3, its
/// second in none, group 1 in group fire, accepted, launched through the
/// codec (version 3) and flown under Enhanced. Group key 3 opens the first
/// weapon alone; group key 1 opens every weapon of group 1 and never the
/// second; the trigger on the second fires it alone. Under Classic the sets
/// are unread: the second weapon is still in its one group, group 1.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_career_mech_flies_the_shared_groups_its_lab_set() {
    let bytes = archive();
    let stock = owned_atlas(&bytes);
    let weapons = stock.config.weapons.len();
    let shared = accepted(
        &stock,
        &[
            LabEdit::WeaponGroups {
                weapon: 0,
                set: 0b101,
            },
            LabEdit::WeaponGroups { weapon: 1, set: 0 },
            LabEdit::GroupFire {
                group: 0,
                group_fire: true,
            },
        ],
    );
    assert_eq!(shared.weapon_set(0), 0b101);
    assert_eq!(shared.weapon_set(1), 0);
    let launch_version = |mech: &Mech| {
        let launch = Launch {
            generated: None,
            crest: None,
            scene: SCENE.to_owned(),
            player: LanceSlot {
                mech: mech.clone(),
                person: Some(0),
                person_name: "Pilot".to_owned(),
                attributes: [1, 500, 300, 400, 1, 0, 0, 0],
                livery: None,
            },
            lance: Vec::new(),
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        };
        u16::from_le_bytes(save::encode_launch(&launch)[..2].try_into().unwrap())
    };
    assert_eq!(launch_version(&shared), 3, "the launch carries the sets");

    let mut session = flown(&bytes, &shared, Ruleset::ENHANCED);
    assert!(session.runtime.group_keys.shared(), "Enhanced's column");
    let sets: Vec<u8> = session.runtime.pilots[0]
        .mech
        .slots
        .iter()
        .map(|slot| slot.groups)
        .collect();
    println!("{ATLAS}, shared groups launched: sets {sets:?}");
    let mut wanted = vec![0b1; weapons];
    wanted[0] = 0b101;
    wanted[1] = 0;
    assert_eq!(sets, wanted, "the sets the lab set");
    let third = tap(&mut session, 2);
    println!("Enhanced, shared: group key 3 opened {third:?}");
    assert_eq!(third, vec![0], "group 3: the shared weapon alone");
    for _ in 0..10 * SECOND {
        session.step(&ActionState::default());
    }
    let mut first = tap(&mut session, 0);
    first.sort_unstable();
    println!("Enhanced, shared: group key 1 opened {first:?}");
    // Every member that fires a shot of its own (an anti-missile system
    // is the runtime's, and opens no shot here), never weapon 2.
    assert!(
        first.contains(&0) && first.len() >= 4,
        "group 1 together: {first:?}"
    );
    assert!(!first.contains(&1), "weapon 2 is in no group: {first:?}");
    for _ in 0..10 * SECOND {
        session.step(&ActionState::default());
    }
    session.sim_input(SimInput::SelectWeapon(Some(1)));
    let mut alone = Vec::new();
    for tick in 0..SECOND / 2 {
        session.step(&ActionState {
            fire: tick < 3,
            ..ActionState::default()
        });
        alone.extend(
            session.runtime.pilots[0]
                .mech
                .last_shots
                .iter()
                .filter(|shot| shot.first_of_cycle)
                .map(|shot| shot.slot),
        );
    }
    println!("Enhanced, shared: the trigger on weapon 2 opened {alone:?}");
    assert_eq!(alone, vec![1], "in no group: the trigger fires it alone");

    // Classic: the sets are unread, the one group holds.
    let classic = flown(&bytes, &shared, Ruleset::CLASSIC);
    assert!(!classic.runtime.group_keys.shared(), "Classic's column");
    assert_eq!(groups(&classic), vec![0; weapons], "one group a weapon");
}
