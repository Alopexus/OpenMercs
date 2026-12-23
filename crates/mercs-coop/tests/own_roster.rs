//! **The return of a co-op mission on a scene that authors its own player**
//! (ADR 0222 §12, coop Q1): on `sig2scn1` the guests fly the contract's
//! Pegasuses and nothing of their career Mechs comes home; on `mcc4scn1`
//! they fly their career Mechs, which come home as they were flown. The
//! commander flies the scene's own Mech on both, as in single player.
//! Needs the archive (`MERCS_PRJ`).

use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_coop::mission_return::coop_return;
use mercs_session::coop::{SeatCraft, assemble_coop};
use mercs_session::net_game::MatchSettings;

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
        person: Some(100 + identity),
        person_name: name.to_owned(),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

fn settings(bytes: &[u8], scene: &str) -> MatchSettings {
    MatchSettings::new(Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, 0, "cmd00std", "Commander"),
        lance: vec![
            slot(bytes, 1, "cic00std", "Natasha"),
            slot(bytes, 2, "sen00std", "Kurt"),
        ],
        aerotech: None,
        star_index: 0,
        ruleset: Ruleset::ENHANCED,
    })
}

/// Assemble `scene` with both people and return at once (the session's
/// stepping is the archive tests' of `mercs-session`).
fn returned(scene: &str) -> (mercs_coop::mission_return::CoopReturn, Vec<SeatCraft>) {
    let bytes = archive();
    let settings = settings(&bytes, scene);
    let (assembled, seating) = assemble_coop(&bytes, &settings, &[0, 1]).expect("co-op assembles");
    assert_eq!(seating.pilots, vec![(1, 0), (2, 1)]);
    let back = coop_return(
        &assembled.session.runtime,
        &std::collections::BTreeMap::new(),
        &assembled.report,
        &assembled.closure,
        &settings.launch,
        &seating,
        Ruleset::ENHANCED,
        false,
    );
    let crafts = seating
        .pilots
        .iter()
        .map(|&(p, _)| seating.craft_of(p).clone())
        .collect();
    (back, crafts)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn on_sig2_the_guests_kills_and_reports_return_and_none_of_their_mechs() {
    let (back, crafts) = returned("sig2scn1");
    assert!(crafts.iter().all(
        |c| matches!(c, SeatCraft::Configuration { designation, .. } if designation == "peg00std")
    ));
    assert!(
        back.returned.damage.is_empty(),
        "nothing of the career flew"
    );
    assert!(back.returned.recovery.is_empty());
    assert_eq!(
        back.people
            .iter()
            .map(|(place, _)| *place)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    let reported: Vec<i32> = back.returned.pilots.iter().map(|p| p.identity).collect();
    assert_eq!(
        reported,
        vec![100, 101, 102],
        "the commander and both people"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn on_mcc4_the_guests_career_mechs_come_home_and_the_commanders_does_not() {
    let (back, crafts) = returned("mcc4scn1");
    assert_eq!(crafts, vec![SeatCraft::Career, SeatCraft::Career]);
    let home: Vec<i32> = back.returned.damage.iter().map(|d| d.identity).collect();
    assert_eq!(home, vec![1, 2], "the people's Mechs, not the commander's");
    for d in &back.returned.damage {
        assert!(d.configuration.is_some());
    }
    let reported: Vec<i32> = back.returned.pilots.iter().map(|p| p.identity).collect();
    assert_eq!(reported, vec![100, 101, 102]);
}

/// **A person's weapon groups come home with his own career Mech**: set in
/// flight by the second guest, they are on his Mech's record and nobody
/// else's. Under Classic's rules the one group a weapon does.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn on_mcc4_a_guests_weapon_groups_come_home_with_his_mech() {
    let bytes = archive();
    let settings = settings(&bytes, "mcc4scn1");
    let (mut assembled, seating) =
        assemble_coop(&bytes, &settings, &[0, 1]).expect("co-op assembles");
    let runtime = &mut assembled.session.runtime;
    assert!(runtime.group_keys.shared(), "Enhanced's column");
    runtime.pilots[2].mech.toggle_weapon_group(0, 3);
    runtime.pilots[2].group_fire_by_group[3] = true;
    let home = |assembled: &mercs_session::assembly::Assembled| {
        coop_return(
            &assembled.session.runtime,
            &std::collections::BTreeMap::new(),
            &assembled.report,
            &assembled.closure,
            &settings.launch,
            &seating,
            Ruleset::ENHANCED,
            false,
        )
        .returned
        .damage
    };
    let damage = home(&assembled);
    let groupings: Vec<_> = damage.iter().map(|d| d.grouping.clone().unwrap()).collect();
    assert_eq!(groupings[0].group_fire, [false; 5], "the first guest's");
    assert!(groupings[0].weapons.iter().all(|w| w.set & 0b1000 == 0));
    assert_eq!(groupings[1].group_fire, [false, false, false, true, false]);
    let mut mech = settings.launch.lance[1].mech.clone();
    mech.regroup(&groupings[1]);
    assert_eq!(mech.weapon_set(0), 0b1001, "the second's, on his Mech");
    assembled.session.runtime.group_keys = mercs_sim::group_keys::GroupKeys::Toggle;
    let classic = home(&assembled)[1].grouping.clone().unwrap();
    assert_eq!(classic.group_fire, [false; 5], "Classic reads no mode");
    assert!(classic.weapons.iter().all(|w| w.set == 0b1), "nor a set");
}

/// **A person's career Mech destroyed on `mcc4scn1` comes home as a wreck
/// that carries the Mech's identity** (ADR 0290), by the seat the person
/// flew it in, so its given name follows it onto the pile. The commander
/// flies the scene's own Mech there, so nothing of his is tied.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn on_mcc4_a_guests_destroyed_career_mech_is_a_wreck_tied_to_it() {
    let bytes = archive();
    let settings = settings(&bytes, "mcc4scn1");
    let (mut assembled, seating) =
        assemble_coop(&bytes, &settings, &[0, 1]).expect("co-op assembles");
    let mech = &mut assembled.session.runtime.pilots[2].mech;
    mech.sections[2].internal = 0.0;
    mech.sections[2].front_armor = 0.0;
    mech.sections_at_death = Some(mech.sections);
    mech.destroyed = true;
    let back = coop_return(
        &assembled.session.runtime,
        &std::collections::BTreeMap::new(),
        &assembled.report,
        &assembled.closure,
        &settings.launch,
        &seating,
        Ruleset::ENHANCED,
        false,
    );
    let tied: Vec<_> = back.returned.recovery.iter().map(|r| r.company).collect();
    assert_eq!(tied, vec![Some(2)], "Kurt's Sentinel, by his seat");
}
