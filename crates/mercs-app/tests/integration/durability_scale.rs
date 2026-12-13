//! Whether the balance lever reaches every Mech in a mission, the player's
//! included.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration durability_scale:: -- --ignored --nocapture
//! ```
//!
//! **The player is the one worth asserting.** He is built by the same call
//! that builds the AI — the first spawn of `actor_mechs` — but he is also the
//! one a `--mech` substitution replaces, and a lever that stopped at the
//! opposition would double every fight's difficulty while reading as
//! "doubled durability" in the console. See ADR 0014.

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::SECTION_COUNT;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins(durability_scale: f32) -> StandIns {
    StandIns {
        durability_scale,
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// The eight sections' front armour, rear armour and structure, summed.
fn durability(sections: &[mercs_sim::damage::SectionDurability; SECTION_COUNT]) -> (f32, f32, f32) {
    sections.iter().fold((0.0, 0.0, 0.0), |total, section| {
        (
            total.0 + section.front_armor,
            total.1 + section.rear_armor,
            total.2 + section.internal,
        )
    })
}

/// **The lever reaches the player and the AI by the same factor.**
///
/// Assembled twice from one scene, once at the archive's own numbers and once
/// at the shipped double, and every section of every Mech is compared between
/// the two runs. A factor that reached only the opposition would show up here
/// as the player's ratio staying at one.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_durability_scale_reaches_the_player_and_the_ai_alike() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);

    let build = |scale: f32| {
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins(scale))
            .expect("assembles")
    };
    let (authored, report) = build(1.0);
    let (doubled, _) = build(2.0);

    let player = (
        durability(&authored.pilots[0].mech.spec.sections),
        durability(&doubled.pilots[0].mech.spec.sections),
    );
    println!(
        "player {} ({}): armour {:.0} -> {:.0}, rear {:.0} -> {:.0}, structure {:.0} -> {:.0}",
        report.player_chassis,
        scene,
        player.0.0,
        player.1.0,
        player.0.1,
        player.1.1,
        player.0.2,
        player.1.2,
    );
    for (index, section) in authored.pilots[0].mech.spec.sections.iter().enumerate() {
        println!(
            "  location {}  front {:>5.0}  rear {:>5.0}  structure {:>5.0}",
            index + 1,
            section.front_armor,
            section.rear_armor,
            section.internal
        );
    }
    assert!(player.0.0 > 0.0, "the player's Mech authored no armour");
    for (name, at_one, at_two) in [
        ("front armour", player.0.0, player.1.0),
        ("rear armour", player.0.1, player.1.1),
        ("structure", player.0.2, player.1.2),
    ] {
        assert!(
            (at_two - at_one * 2.0).abs() < 1e-3,
            "the player's {name} did not double: {at_one} then {at_two}"
        );
    }

    assert_eq!(
        authored.ai.len(),
        doubled.ai.len(),
        "the two assemblies disagree about the opposition"
    );
    assert!(!authored.ai.is_empty(), "no AI to compare the player with");
    for index in 0..authored.ai.len() {
        let one = durability(&authored.ai[index].mech.spec.sections);
        let two = durability(&doubled.ai[index].mech.spec.sections);
        assert!(
            (two.0 - one.0 * 2.0).abs() < 1e-3
                && (two.1 - one.1 * 2.0).abs() < 1e-3
                && (two.2 - one.2 * 2.0).abs() < 1e-3,
            "AI {index} did not double: {one:?} then {two:?}"
        );
    }
    println!("{} AI Mechs double with him", authored.ai.len());

    // **The live sections, not only the spec.** A Mech starts undamaged, so
    // what a shot meets is the scaled figure and not the authored one; a
    // runtime that scaled the spec and then filled its state from the `MEK`
    // would pass everything above and still fight at the archive's numbers.
    let live = durability(&doubled.pilots[0].mech.sections);
    assert!(
        (live.0 - player.1.0).abs() < 1e-3,
        "the player starts on his spec's armour: {live:?} against {:?}",
        player.1
    );
}

/// **A `--mech` substitution is scaled too**, which is its own code path:
/// the client rebuilds the player from a chosen pair rather than from the
/// mission's own spawn.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_substituted_mech_is_scaled_by_the_same_lever() {
    let bytes = archive();
    let roster = assembly::spawnable_mechs(&bytes);
    let wanted = std::env::var("MERCS_TARGET").unwrap_or_else(|_| "TIMBRWLF".to_string());
    let entry = roster
        .iter()
        .filter(|m| {
            m.chassis.eq_ignore_ascii_case(&wanted) || m.configuration.eq_ignore_ascii_case(&wanted)
        })
        .max_by_key(|m| m.spawns)
        .unwrap_or_else(|| panic!("no {wanted} in the roster"));

    let at = |scale: f32| {
        assembly::mech_from_pair(
            &bytes,
            &entry.chassis,
            &entry.configuration,
            &catalog,
            scale,
        )
        .expect("the pair builds")
    };
    let one = durability(&at(1.0).spec.sections);
    let two = durability(&at(2.0).spec.sections);
    println!(
        "--mech {} ({}): armour {:.0} -> {:.0}, structure {:.0} -> {:.0}",
        entry.configuration, entry.chassis, one.0, two.0, one.2, two.2
    );
    assert!(one.0 > 0.0);
    assert!(
        (two.0 - one.0 * 2.0).abs() < 1e-3
            && (two.1 - one.1 * 2.0).abs() < 1e-3
            && (two.2 - one.2 * 2.0).abs() < 1e-3,
        "a substituted Mech did not double: {one:?} then {two:?}"
    );
}
