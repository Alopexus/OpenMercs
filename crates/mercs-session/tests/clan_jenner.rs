//! **The Clans' Jenner is the Jenner IIC** (`RULE` 155, ADR 0329,
//! `mercs_sim::clan_jenner`; a player's report: "MAS6CAM1 has the enemy
//! lance using an inner sphere jenner instead of a Jenner IIC").
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test clan_jenner -- --ignored --nocapture
//! ```

use mercs_assets::mission_runtime as archive;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::clan_jenner::ClanJenner;

const PRESETS: [(&str, Ruleset); 2] = [
    ("Classic", Ruleset::CLASSIC),
    ("Enhanced", Ruleset::ENHANCED),
];

fn bytes() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], scene: &str, rules: &FlightRules) -> Assembled {
    assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        rules,
        mercs_session::world_repair::options(rules),
    )
    .unwrap_or_else(|| panic!("{scene} assembles"))
}

/// Every actor on either Jenner's chassis: its chassis, configuration and
/// label.
fn jenners(flight: &Assembled) -> Vec<(String, String, String)> {
    let report = &flight.report;
    (0..report.actor_chassis.len())
        .map(|i| {
            (
                report.actor_chassis[i].to_ascii_lowercase(),
                report.actor_configurations[i].to_ascii_lowercase(),
                report.actor_labels[i].clone(),
            )
        })
        .filter(|(chassis, ..)| chassis.contains("jenner"))
        .collect()
}

/// **`MAS6CAM1`'s unknown Mech stands on the Jenner IIC's chassis**, in both
/// presets, with the weapons and the label it had.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn dom1s_unknown_mech_is_a_jenner_iic_in_both_presets() {
    let bytes = bytes();
    for (name, preset) in PRESETS {
        let flight = start(&bytes, "dom1scn1", &FlightRules::of(preset));
        let found = jenners(&flight);
        println!("{name}: {found:?}");
        assert_eq!(
            found,
            [(
                "jenner".to_owned(),
                "jnr00std".to_owned(),
                "Unknown Mech".to_owned()
            )],
            "{name}"
        );
    }
}

/// **The rule before** (`MERCS_CLAN_JENNER=isjenner`, and every recording
/// made before 155): the chassis its record names. What the rule changes in
/// the Mech and what it leaves: the weapons, the armour and the weight stay.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn the_rule_before_keeps_the_inner_sphere_chassis_and_the_weapons_are_the_same() {
    let bytes = bytes();
    let mut rules = FlightRules::of(Ruleset::ENHANCED);
    let after = start(&bytes, "dom1scn1", &rules);
    rules.clan_jenner = ClanJenner::InnerSphere;
    let before = start(&bytes, "dom1scn1", &rules);
    assert_eq!(jenners(&before)[0].0, "isjenner");
    let mech = |flight: &Assembled| {
        let at = (0..flight.report.actor_chassis.len())
            .find(|&i| flight.report.actor_configurations[i].eq_ignore_ascii_case("jnr00std"))
            .expect("the Mech");
        flight
            .session
            .runtime
            .ai
            .iter()
            .find(|a| a.actor_index == at)
            .expect("its actor")
            .mech
            .clone()
    };
    let (before, after) = (mech(&before), mech(&after));
    for (name, m) in [("before", &before), ("after", &after)] {
        println!(
            "{name}: {} t, collision radius {:.0}, {} weapons, sections {:?}",
            m.spec.tonnage,
            m.spec.collision_radius,
            m.spec.weapons.len(),
            m.sections
        );
    }
    assert_eq!(before.spec.tonnage, after.spec.tonnage);
    assert_eq!(before.sections, after.sections);
    let weapons = |m: &mercs_sim::mech::MechState| {
        m.spec
            .weapons
            .iter()
            .map(|w| w.catalog_index)
            .collect::<Vec<_>>()
    };
    assert_eq!(weapons(&before), weapons(&after));
}

/// **No other spawn of the archive changes**: every scene's roster, each
/// Jenner of the Inner Sphere's configuration on its own chassis, and the
/// one Clan configuration on it `dom1scn1`'s.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn every_other_jenner_of_the_archive_keeps_its_chassis() {
    let bytes = bytes();
    let resources = archive::bwd_resources(&bytes);
    let mut inner_sphere = 0;
    let mut clan = Vec::new();
    for scene in archive::mission_scenes(&resources) {
        let closure = archive::closure_of(&resources, &scene);
        for member in &mercs_assets::groups::assemble(&closure, |_| None).members {
            if !member.chassis_resource.eq_ignore_ascii_case("isjenner") {
                continue;
            }
            if member.configuration.eq_ignore_ascii_case("jen00std") {
                inner_sphere += 1;
            } else {
                clan.push(format!("{scene} {}", member.configuration));
            }
        }
    }
    println!("{inner_sphere} of the Inner Sphere's, and {clan:?}");
    assert_eq!(inner_sphere, 13);
    assert_eq!(clan, ["dom1scn1 jnr00std"]);
    // One of them, assembled as a flight is.
    for (name, preset) in PRESETS {
        let found = jenners(&start(&bytes, "bet2scn1", &FlightRules::of(preset)));
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(
            (found[0].0.as_str(), found[0].1.as_str()),
            ("isjenner", "jen00std")
        );
    }
}
