//! Does the damage appearance's level actually reach a non-zero value on a
//! real chassis, at the durability the client ships?
//!
//! **Ignored by default.** It needs an original archive:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration damage_appearance_reaches_the_draw:: -- --ignored --nocapture
//! ```
//!
//! The owner flew the damage appearance on 2026-09-10 and reported that a
//! Mech's limbs still do not darken. Every part of the chain has a test of its
//! own and each passes, so what is measured here is the **join**: a real
//! chassis, assembled the way the client assembles it, damaged the way a
//! weapon damages it, asked for the number the draw reads.

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::damage::{ArmorFacing, BodyLocation, apply_classic_damage};

fn catalog(class: u32) -> Option<mercs_sim::weapons::WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_shot_up_section_reports_a_level_the_draw_can_use() {
    let bytes = archive();
    let roster = assembly::spawnable_mechs(&bytes);
    assert!(
        !roster.is_empty(),
        "the archive should hold spawnable Mechs"
    );

    // The client's shipped durability, because that is what the owner flew.
    for scale in [1.0f32, 2.0] {
        let mut reported = 0usize;
        let mut silent: Vec<String> = Vec::new();
        for entry in roster.iter().take(40) {
            let Some(mut mech) = assembly::mech_from_pair(
                &bytes,
                &entry.chassis,
                &entry.configuration,
                &catalog,
                scale,
            ) else {
                continue;
            };

            // Every section starts undamaged and must draw undamaged.
            for section in 0..8 {
                assert_eq!(
                    mech.damage_appearance_level(section),
                    0,
                    "{} section {section} is drawn damaged at full",
                    entry.chassis
                );
            }

            // Strip the centre torso's front armour, which is what a burst
            // into the chest does.
            let index = BodyLocation::CenterTorso.section_index();
            let armour = mech.sections[index].front_armor;
            apply_classic_damage(&mut mech.sections[index], ArmorFacing::Front, armour);
            let level = mech.damage_appearance_level(index);
            if level > 0 {
                reported += 1;
            } else if mech.spec.sections[index].front_armor + mech.spec.sections[index].internal
                >= 5.0 * scale
            {
                // A section under five authored points has no reference and is
                // skipped by the mechanism; anything larger must report.
                silent.push(format!(
                    "{} centre torso: armour {armour} gone, structure {} left, metadata {:#06x}, level 0",
                    entry.chassis, mech.sections[index].internal, mech.spec.section_metadata[index]
                ));
            }
            if reported <= 3 && level > 0 {
                println!(
                    "durability {scale}: {} centre torso stripped of {armour} armour -> level {level}",
                    entry.chassis
                );
            }
        }
        println!("durability {scale}: {reported} of the sampled chassis report a level");
        assert!(
            silent.is_empty(),
            "a section stripped of its armour must be drawn damaged; {} were not:\n{}",
            silent.len(),
            silent.join("\n")
        );
    }
}

/// **The other half of the join**: the level is looked up by the part's own
/// `OBJL` tag, so a model whose drawn parts carry no tag takes none of it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_drawn_parts_carry_the_section_tags_the_level_is_looked_up_by() {
    let bytes = archive();
    let roster = assembly::spawnable_mechs(&bytes);
    let mut examined = 0usize;
    let mut untagged_models: Vec<String> = Vec::new();
    let mut codes: std::collections::BTreeMap<u8, usize> = std::collections::BTreeMap::new();
    for entry in roster.iter().take(20) {
        let model = mercs_assets::chassis_model::geometry(
            &bytes,
            &entry.chassis,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        );
        if model.is_empty() {
            continue;
        }
        examined += 1;
        let parts = model.part_nodes.len();
        let tagged = model.part_sections.iter().filter(|s| s.is_some()).count();
        let with_faces = model
            .part_nodes
            .iter()
            .enumerate()
            .filter(|(_, part)| !part.faces.is_empty())
            .count();
        let tagged_with_faces = model
            .part_nodes
            .iter()
            .enumerate()
            .filter(|(index, part)| {
                !part.faces.is_empty()
                    && model.part_sections.get(*index).copied().flatten().is_some()
            })
            .count();
        if examined <= 8 {
            println!(
                "{}: {parts} parts, {with_faces} with faces, {tagged} tagged,                  {tagged_with_faces} tagged and drawn; part_sections len {}",
                entry.chassis,
                model.part_sections.len()
            );
        }
        if tagged_with_faces == 0 {
            untagged_models.push(entry.chassis.clone());
        }
        // **The codes themselves**, because the lookup is `damage[code]` over
        // an eight-entry array and a one-based code would fall off the end.
        for code in model.part_sections.iter().flatten() {
            *codes.entry(*code).or_insert(0usize) += 1;
        }
    }
    println!(
        "examined {examined} chassis; {} with no tagged drawn part",
        untagged_models.len()
    );
    println!("part_sections codes: {codes:?}");
    assert!(
        codes
            .keys()
            .all(|code| usize::from(*code) < mercs_render::hud::SECTIONS),
        "a code at or above {} indexes past the eight-entry damage array and reads as undamaged",
        mercs_render::hud::SECTIONS
    );
    assert!(examined > 0, "the roster should yield models");
    assert!(
        untagged_models.is_empty(),
        "a Mech whose drawn parts carry no section tag can never darken: {untagged_models:?}"
    );
}

/// **The runtime's own actors**, assembled the way the client assembles them:
/// the level has to work on those and not only on a Mech built from a pair.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_assembled_missions_actors_report_a_level_when_they_are_hurt() {
    let bytes = archive();
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "bet3scn1".to_string());
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    // The client's shipped balance lever, which is what the owner flew.
    let stand_ins = mercs_sim::mission_runtime::StandIns {
        durability_scale: 2.0,
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    };
    let (mut runtime, _report) = assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins)
        .expect("the scene should assemble");

    println!(
        "player durability_scale {}",
        runtime.pilots[0].mech.spec.durability_scale
    );
    for actor in runtime.ai.iter().take(4) {
        println!(
            "ai actor {} durability_scale {} centre torso armour {} of {} structure {} of {}",
            actor.actor_index,
            actor.mech.spec.durability_scale,
            actor.mech.sections[2].front_armor,
            actor.mech.spec.sections[2].front_armor,
            actor.mech.sections[2].internal,
            actor.mech.spec.sections[2].internal,
        );
    }

    // Strip an AI actor's centre torso and ask for the number the draw reads.
    let Some(actor) = runtime.ai.first_mut() else {
        panic!("the scene should field AI actors");
    };
    let index = BodyLocation::CenterTorso.section_index();
    let armour = actor.mech.sections[index].front_armor;
    apply_classic_damage(&mut actor.mech.sections[index], ArmorFacing::Front, armour);
    let levels: Vec<u8> = (0..8)
        .map(|s| actor.mech.damage_appearance_level(s))
        .collect();
    println!("after stripping the centre torso's armour, levels {levels:?}");
    assert!(
        levels[index] > 0,
        "an assembled actor stripped of its centre torso armour reports level 0,          so nothing the draw does can darken it"
    );
}
