//! The campaign walk: every definition reachable from the career's start,
//! loaded through the archive, filled as a contract, and followed over
//! both successor edges to termination.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-campaign --test campaign_walk -- --ignored --nocapture
//! ```
//!
//! This is milestone 2's instrument, the campaign plan's section 7: the
//! proof that the graph walks, that every story scene a reachable
//! definition names is a resource the mission assembler can be asked for,
//! that every offered Mech resolves to a `MEK`, and that a career started
//! on `CAMP` reaches an ending through the selector. The assembler itself
//! lives above this crate; the client's self-test takes the scenes from
//! here in milestone 3.

use mercs_campaign::career::Mode;
use mercs_campaign::progression::{
    self, AuthoredPerson, Family, Next, ResourceSource, contract_from_definition, start_career,
};
use mercs_formats::campaign::{self, Definition};
use mercs_formats::mek::{self, MekConfig};
use mercs_formats::personnel::{self, PersonnelFamily};
use mercs_formats::prj_directory;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn refit_items_are_counted_before_their_actions_are_trusted() {
    use mercs_campaign::career::ItemClass;
    let archive = Archive::open();
    let mut offered = BTreeMap::<i32, usize>::new();
    let mut starting = BTreeMap::<i32, usize>::new();
    for name in archive.bwd.keys() {
        let Some(definition) = archive.definition(name) else {
            continue;
        };
        let Ok((contract, initial)) = contract_from_definition(name, &definition, &archive) else {
            continue;
        };
        for item in contract
            .offered
            .items
            .iter()
            .filter(|i| i.class == ItemClass::Equipment)
        {
            *offered.entry(item.catalog_index).or_default() += 1;
        }
        for item in initial
            .items
            .iter()
            .filter(|i| i.class == ItemClass::Equipment)
        {
            *starting.entry(item.catalog_index).or_default() += 1;
        }
    }
    println!("refit source census: offered {offered:?}; starting {starting:?}");
    for action in [3, 4, 7, 8] {
        assert!(
            offered.get(&action).copied().unwrap_or(0) > 0,
            "action {action} must actually be offered"
        );
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn shipped_refits_keep_cooling_stock_and_distributed_slots_together() {
    use mercs_campaign::career::{ItemClass, Mech};
    use mercs_campaign::lab::{self, WorkingCopy};
    let archive = Archive::open();
    let mut kits = BTreeMap::new();
    for name in archive.bwd.keys() {
        let Some(def) = archive.definition(name) else {
            continue;
        };
        let Ok((contract, _)) = contract_from_definition(name, &def, &archive) else {
            continue;
        };
        for item in contract.offered.items {
            if item.class == ItemClass::Equipment && [3, 4, 7, 8].contains(&item.catalog_index) {
                kits.entry(item.catalog_index).or_insert(item);
            }
        }
    }
    assert_eq!(kits.len(), 4);
    let mut stock: Vec<_> = kits.values().cloned().collect();
    // One double the player bought: a kit makes none (ADR 0285).
    stock.push(mercs_campaign::career::Item {
        class: ItemClass::Equipment,
        catalog_index: 2,
        value: 10_000,
        installed: None,
        damaged: false,
    });
    let mut cooling = 0;
    let mut refitted_sinks = 0;
    let mut loose_sink_cases = 0;
    let mut sink_kinds = [0; 2];
    let mut engines = 0;
    let mut electronic_removals = 0;
    let mut distributions = [0; 2];
    let mut engine_refused = Vec::new();
    let mut engines_by_making_way = 0;
    for name in archive.mek.keys() {
        let Some(config) = archive.mek(name) else {
            continue;
        };
        let Some(chassis) = mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())])
        else {
            continue;
        };
        if chassis.tonnage < 20 || config.tonnage <= 0 {
            continue;
        }
        let owned = Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: chassis.key.into(),
            designation: name.clone(),
            era_year: 3050,
            technology_base: chassis.technology_base,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: config.clone(),
        };
        let mut draft = WorkingCopy::new(&owned, &stock, Mode::MercenaryCommander);
        let was_double = lab::has_double_heat_sinks(&draft.mech.config);
        sink_kinds[usize::from(was_double)] += 1;
        let fitted = |draft: &WorkingCopy| {
            draft
                .mech
                .config
                .pieces
                .iter()
                .flat_map(|p| p.active_critical_slots())
                .filter(|c| **c / 100 == 80)
                .count()
        };
        let owned_sinks = |draft: &WorkingCopy, index| {
            draft
                .inventory
                .iter()
                .filter(|i| i.catalog_index == index)
                .count()
        };
        // The sinks fitted as shipped: a double's cells by the chassis.
        let sinks = fitted(&draft)
            / match (was_double, owned.technology_base) {
                (false, _) => 1,
                (true, 0) => 2,
                (true, _) => 3,
            };
        if was_double {
            let index = draft
                .inventory
                .iter()
                .position(|i| i.catalog_index == 4)
                .unwrap();
            draft.place_critical(index, 0).unwrap();
            assert_eq!(fitted(&draft), 0, "{name}: the downgrade takes them off");
            assert_eq!(
                owned_sinks(&draft, 2),
                1 + sinks,
                "{name}: each double comes back as one double"
            );
            assert_eq!(draft.mech.config.base_cooling, 10);
        }
        assert!(!lab::has_double_heat_sinks(&draft.mech.config));
        let doubles = owned_sinks(&draft, 2);
        let index = draft
            .inventory
            .iter()
            .position(|i| i.catalog_index == 3)
            .unwrap();
        draft.place_critical(index, 0).unwrap();
        assert!(lab::has_double_heat_sinks(&draft.mech.config));
        assert_eq!(fitted(&draft), 0);
        assert_eq!(
            draft.mech.config.base_cooling, 20,
            "{name}: the upgrade takes the singles off"
        );
        assert_eq!(
            owned_sinks(&draft, 1),
            if was_double { 0 } else { sinks },
            "{name}: each single comes back as a single"
        );
        assert_eq!(
            owned_sinks(&draft, 2),
            doubles,
            "{name}: the upgrade makes no double"
        );
        assert_eq!(
            draft
                .inventory
                .iter()
                .filter(|i| [3, 4].contains(&i.catalog_index))
                .count(),
            2,
            "action kits remain owned"
        );
        assert_eq!(
            lab::tonnage(&draft.mech.config, owned.technology_base).heat_sinks,
            0
        );
        cooling += 1;
        // A Mech that shipped with a sink fitted has room for a double.
        if let Some(index) = draft
            .inventory
            .iter()
            .position(|i| i.catalog_index == 2)
            .filter(|_| sinks > 0)
        {
            loose_sink_cases += 1;
            if let Some(section) = (0..8).find(|s| draft.clone().place_critical(index, *s).is_ok())
            {
                draft.place_critical(index, section).unwrap();
                assert_eq!(draft.mech.config.base_cooling, 22);
                assert_eq!(
                    lab::tonnage(&draft.mech.config, owned.technology_base).heat_sinks,
                    100
                );
                let slot = draft.mech.config.pieces[section]
                    .active_critical_slots()
                    .iter()
                    .position(|c| *c / 50 == 160)
                    .unwrap();
                draft.remove_critical(section, slot).unwrap();
                assert_eq!(draft.mech.config.base_cooling, 20);
                refitted_sinks += 1;
            }
        }

        if let Some((section, slot)) = config.pieces.iter().enumerate().find_map(|(s, p)| {
            p.active_critical_slots()
                .iter()
                .position(|c| matches!(*c / 50 * 50, 7050 | 7100 | 7150 | 7200 | 7250))
                .map(|i| (s, i))
        }) {
            let code = config.pieces[section].critical_slots[slot];
            let mut removed = WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
            removed.remove_critical(section, slot).unwrap();
            assert!(
                removed.inventory.is_empty(),
                "the original returns no item for this equipment branch"
            );
            assert!(
                !removed
                    .mech
                    .config
                    .pieces
                    .iter()
                    .flat_map(|p| p.active_critical_slots())
                    .any(|c| *c == code)
            );
            electronic_removals += 1;
        }
        let mut engine = WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
        if lab::has_alternate_engine(&engine.mech.config) {
            engine.set_alternate_engine(false).unwrap();
        }
        let standard = engine.clone();
        match engine.set_alternate_engine(true) {
            Ok(()) => {
                assert!(lab::has_alternate_engine(&engine.mech.config));
                let count = if chassis.technology_base == 1 { 3 } else { 2 };
                for section in [1, 3] {
                    assert_eq!(
                        engine.mech.config.pieces[section]
                            .active_critical_slots()
                            .iter()
                            .filter(|&&c| c == 7850)
                            .count(),
                        count
                    );
                }
                assert_eq!(
                    lab::engine_rating(&engine.mech.config),
                    lab::engine_rating(&config)
                );
                engine.set_alternate_engine(false).unwrap();
                assert!(!lab::has_alternate_engine(&engine.mech.config));
                // A stock Mech's ferro-fibrous or endo steel slots made way
                // for the engine where it had no room otherwise (ADR 0295)
                // and stay where they went: every other slot is as it was.
                let masked = |config: &MekConfig| {
                    config
                        .pieces
                        .iter()
                        .map(|p| {
                            p.critical_slots
                                .map(|c| if lab::switch_reserved(c) { 0 } else { c })
                        })
                        .collect::<Vec<_>>()
                };
                let reserved = |config: &MekConfig| {
                    config
                        .pieces
                        .iter()
                        .flat_map(|p| p.active_critical_slots())
                        .filter(|c| lab::switch_reserved(**c))
                        .count()
                };
                assert_eq!(masked(&engine.mech.config), masked(&standard.mech.config));
                assert_eq!(
                    reserved(&engine.mech.config),
                    reserved(&standard.mech.config)
                );
                if engine.mech.config != standard.mech.config {
                    engines_by_making_way += 1;
                }
                assert_eq!(engine.inventory, standard.inventory);
                engines += 1;
            }
            Err(why) => {
                assert!(matches!(why, lab::EditRefusal::EngineSpace { .. }));
                assert_eq!(engine, standard);
                engine_refused.push(format!("{name}: {why:?}"));
            }
        }
        for (action, code) in [(7, 9500u16), (8, 9000u16)] {
            // A career's kit today (ADR 0295): RETURN KIT where the Mech
            // ships with the kind, then the kit's one edit reserves every
            // critical and takes the kit.
            let mut today = WorkingCopy::new(&owned, &stock, Mode::MercenaryCommander);
            let had = today.mech.config.pieces.iter().any(|p| {
                p.active_critical_slots()
                    .iter()
                    .any(|c| *c / 10 == code / 10)
            });
            if had {
                if code == 9500 {
                    today.set_ferro_fibrous(false).unwrap();
                } else {
                    today.set_endo_steel(false).unwrap();
                }
            }
            let index = today
                .inventory
                .iter()
                .position(|i| i.catalog_index == action)
                .unwrap();
            let kits = today.inventory.len();
            if today.place_critical(index, 0).is_ok() {
                assert!(today.distribution.is_none(), "{name}: nothing by hand");
                assert_eq!(today.inventory.len(), kits - 1, "{name}: the kit used");
                let placed = today
                    .mech
                    .config
                    .pieces
                    .iter()
                    .map(|p| {
                        p.active_critical_slots()
                            .iter()
                            .filter(|c| **c == code)
                            .count()
                    })
                    .collect::<Vec<_>>();
                let expected = if chassis.technology_base == 0 { 7 } else { 14 };
                assert_eq!(placed.iter().sum::<usize>(), expected, "{name}");
                assert_eq!(placed[0], 0, "{name}: never the head");
            }
            // Edits recorded before it are done again as they were made:
            // the kit assigned by hand, a slot taken out by hand.
            let mut draft = WorkingCopy::new(&owned, &stock, Mode::MercenaryCommander)
                .refits_assigned_by_hand()
                .kind_cleared_by_hand();
            if let Some((section, slot)) =
                draft
                    .mech
                    .config
                    .pieces
                    .iter()
                    .enumerate()
                    .find_map(|(s, p)| {
                        p.active_critical_slots()
                            .iter()
                            .position(|c| *c / 10 == code / 10)
                            .map(|i| (s, i))
                    })
            {
                draft.remove_critical(section, slot).unwrap();
            }
            let index = draft
                .inventory
                .iter()
                .position(|i| i.catalog_index == action)
                .unwrap();
            if draft.place_critical(index, 0).is_err() {
                continue;
            }
            let expected = if chassis.technology_base == 0 { 7 } else { 14 };
            let stock_before = draft.inventory.len();
            let mut assigned = 0;
            while draft.distribution.is_some() {
                let section = draft
                    .mech
                    .config
                    .pieces
                    .iter()
                    .position(|p| p.active_critical_slots().contains(&0))
                    .unwrap();
                draft.assign_refit(section).unwrap();
                assigned += 1;
                if assigned == 1 {
                    let slot = draft.mech.config.pieces[section]
                        .critical_slots
                        .iter()
                        .position(|c| *c == code)
                        .unwrap();
                    draft.remove_critical(section, slot).unwrap();
                    assert_eq!(draft.distribution.unwrap().remaining, expected);
                    draft.assign_refit(section).unwrap();
                }
            }
            assert_eq!(assigned, expected);
            assert_eq!(draft.inventory.len(), stock_before - 1);
            let visible = draft
                .mech
                .config
                .pieces
                .iter()
                .flat_map(|p| p.active_critical_slots())
                .filter(|c| **c == code)
                .count();
            assert_eq!(
                visible, expected,
                "{name}: every assigned critical must be visible in the MEK"
            );
            distributions[usize::from(chassis.technology_base != 0)] += 1;
        }
    }
    println!(
        "refit mutation census: cooling {cooling} (single/double {sink_kinds:?}), sinks refitted {refitted_sinks}/{loose_sink_cases}, engines {engines} ({engines_by_making_way} by reserved slots making way), electronic removals {electronic_removals}, distribution Clan/IS {distributions:?}, engine refusals {engine_refused:?}"
    );
    assert!(cooling >= 200 && engines >= 190);
    assert!(sink_kinds[0] >= 60 && sink_kinds[1] >= 60);
    assert!(loose_sink_cases >= 60);
    assert_eq!(
        refitted_sinks, loose_sink_cases,
        "every shipped configuration that returns a sink must be able to refit one"
    );
    assert!(distributions[0] >= 20 && distributions[1] >= 100);
}

/// **A design's armour and structure switches reserve the kit's slots**
/// (ADR 0286, tester feedback item 62), on every shipped Mech: thrown off,
/// no critical of the kind is left and the term's mass is the standard one;
/// thrown on, the kit's 7 or 14 criticals sit in slots that were empty,
/// never the head, nothing else moved, by the reserved slots' order (no
/// rank takes one while a rank before it has a free slot, and a rank's two
/// sections fill evenly), and a career's lab that fits the kit and assigns
/// the same sections makes the same configuration; thrown back, the Mech it
/// was. Refused only where the sections but the head hold fewer empty slots
/// than the kit asks for, and then nothing changes. Then both switches
/// thrown, the XL engine: its slots made by the reserved ones moving.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn shipped_mechs_switch_armour_and_structure_into_reserved_slots() {
    use mercs_campaign::career::{Item, ItemClass, Mech};
    use mercs_campaign::lab::{self, EditRefusal, WorkingCopy};
    let archive = Archive::open();
    let mut shipped = [0; 2];
    let mut switched = [[0; 2]; 2];
    let mut refused = [[0; 2]; 2];
    // Both switches on, then the XL engine by base: taken, refused for the
    // whole Mech's room, refused for the side torsos' own.
    let mut xl = [[0; 3]; 2];
    // The reserved slots' order: centre torso, side torsos, legs, arms.
    let ranks: [&[usize]; 4] = [&[2], &[1, 3], &[6, 7], &[4, 5]];
    let empty = |draft: &WorkingCopy, section: usize| {
        draft.mech.config.pieces[section]
            .active_critical_slots()
            .iter()
            .filter(|c| **c == 0)
            .count()
    };
    for name in archive.mek.keys() {
        let Some(config) = archive.mek(name) else {
            continue;
        };
        let Some(chassis) = mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())])
        else {
            continue;
        };
        if chassis.tonnage < 20 || config.tonnage <= 0 || config.pieces.len() != 8 {
            continue;
        }
        let owned = Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: None,
            chassis_key: chassis.key.into(),
            designation: name.clone(),
            era_year: 3050,
            technology_base: chassis.technology_base,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: config.clone(),
        };
        let base = usize::from(chassis.technology_base != 0);
        let required = if chassis.technology_base == 0 { 7 } else { 14 };
        for (kind, (code, action)) in [(9500u16, 7), (9000u16, 8)].into_iter().enumerate() {
            let set = |draft: &mut WorkingCopy, on| {
                if code == 9500 {
                    draft.set_ferro_fibrous(on)
                } else {
                    draft.set_endo_steel(on)
                }
            };
            let has = |draft: &WorkingCopy| {
                if code == 9500 {
                    lab::has_ferro_fibrous(&draft.mech.config)
                } else {
                    lab::has_endo_steel(&draft.mech.config)
                }
            };
            let codes = |draft: &WorkingCopy| -> Vec<usize> {
                draft
                    .mech
                    .config
                    .pieces
                    .iter()
                    .map(|p| {
                        p.active_critical_slots()
                            .iter()
                            .filter(|c| **c / 50 == code / 50)
                            .count()
                    })
                    .collect()
            };
            let mut draft = WorkingCopy::new(&owned, &[], Mode::Mercenary).for_a_design();
            if has(&draft) {
                shipped[kind] += 1;
                set(&mut draft, false).unwrap();
                assert!(!has(&draft), "{name}: thrown off");
                assert_eq!(codes(&draft).iter().sum::<usize>(), 0);
            }
            let tons = lab::tonnage(&draft.mech.config, owned.technology_base);
            if code == 9000 {
                assert_eq!(
                    tons.structure,
                    config.tonnage * 10,
                    "{name}: standard structure"
                );
            }
            let standard = draft.clone();
            // Never the head.
            let free: usize = (1..8).map(|s| empty(&draft, s)).sum();
            match set(&mut draft, true) {
                Ok(()) => {
                    assert!(free >= required, "{name}");
                    let placed = codes(&draft);
                    assert_eq!(placed.iter().sum::<usize>(), required, "{name}");
                    assert_eq!(placed[0], 0, "{name}: never the head");
                    for (rank, sections) in ranks.iter().enumerate() {
                        if sections.iter().any(|&s| placed[s] > 0) {
                            for before in &ranks[..rank] {
                                for &s in *before {
                                    assert_eq!(
                                        empty(&draft, s),
                                        0,
                                        "{name}: {s} before {sections:?}"
                                    );
                                }
                            }
                        }
                        if let [a, b] = **sections {
                            let (fa, fb) = (empty(&draft, a), empty(&draft, b));
                            match (placed[a] > 0, placed[b] > 0) {
                                (true, true) => {
                                    assert!(fa.abs_diff(fb) <= 1, "{name}: {sections:?} evenly")
                                }
                                (true, false) => assert!(fa + 1 >= fb, "{name}: {a} had more room"),
                                (false, true) => assert!(fb + 1 > fa, "{name}: {b} had more room"),
                                (false, false) => {}
                            }
                        }
                    }
                    for (after, before) in draft
                        .mech
                        .config
                        .pieces
                        .iter()
                        .zip(&standard.mech.config.pieces)
                    {
                        for (a, b) in after.critical_slots.iter().zip(&before.critical_slots) {
                            assert!(a == b || (*b == 0 && *a == code), "{name}: {b} became {a}");
                        }
                    }
                    let after = lab::tonnage(&draft.mech.config, owned.technology_base);
                    if code == 9000 {
                        assert_eq!(after.structure, config.tonnage * 5, "{name}: a twentieth");
                    } else {
                        assert!(after.armour <= tons.armour, "{name}: lighter armour");
                    }
                    // A career's lab: the kit fitted reserves the same
                    // slots in its one edit (ADR 0295), as the kit assigned
                    // by hand to the same sections did before it.
                    let kit = Item {
                        class: ItemClass::Equipment,
                        catalog_index: action,
                        value: 10_000,
                        installed: None,
                        damaged: false,
                    };
                    let mut career = WorkingCopy::new(
                        &standard.mech,
                        std::slice::from_ref(&kit),
                        Mode::Mercenary,
                    );
                    career.place_critical(0, 0).unwrap();
                    assert!(career.distribution.is_none(), "{name}");
                    let mut by_hand = WorkingCopy::new(&standard.mech, &[kit], Mode::Mercenary)
                        .refits_assigned_by_hand();
                    by_hand.place_critical(0, 0).unwrap();
                    for (section, count) in placed.iter().enumerate() {
                        for _ in 0..*count {
                            by_hand.assign_refit(section).unwrap();
                        }
                    }
                    assert_eq!(by_hand.mech.config, career.mech.config, "{name}: by hand");
                    assert_eq!(
                        career.mech.config, draft.mech.config,
                        "{name}: as the kit leaves it"
                    );
                    assert_eq!(
                        career.armour_points_allowed(),
                        draft.armour_points_allowed()
                    );
                    set(&mut draft, false).unwrap();
                    assert_eq!(
                        draft.mech.config, standard.mech.config,
                        "{name}: thrown back"
                    );
                    switched[base][kind] += 1;
                }
                Err(why) => {
                    assert_eq!(
                        why,
                        EditRefusal::RefitSpace {
                            structure: code == 9000,
                            required,
                            free,
                        },
                        "{name}"
                    );
                    assert!(free < required);
                    assert_eq!(draft, standard, "{name}: nothing changed");
                    refused[base][kind] += 1;
                }
            }
        }
        // Both kinds reserved, then the XL engine where the Mech has none.
        let mut draft = WorkingCopy::new(&owned, &[], Mode::Mercenary).for_a_design();
        if lab::has_alternate_engine(&draft.mech.config) {
            continue;
        }
        if !lab::has_ferro_fibrous(&draft.mech.config) && draft.set_ferro_fibrous(true).is_err()
            || !lab::has_endo_steel(&draft.mech.config) && draft.set_endo_steel(true).is_err()
        {
            continue;
        }
        let reserved = |draft: &WorkingCopy| {
            draft
                .mech
                .config
                .pieces
                .iter()
                .flat_map(|p| p.active_critical_slots())
                .filter(|c| lab::switch_reserved(**c))
                .count()
        };
        let before = (reserved(&draft), draft.clone());
        match draft.set_alternate_engine(true) {
            Ok(()) => {
                assert_eq!(
                    reserved(&draft),
                    before.0,
                    "{name}: every reserved slot kept"
                );
                xl[base][0] += 1;
            }
            Err(why) => {
                assert_eq!(draft, before.1, "{name}: nothing changed");
                match why {
                    EditRefusal::ReservedSpace { .. } => xl[base][1] += 1,
                    EditRefusal::EngineSpace { .. } => xl[base][2] += 1,
                    _ => panic!("{name}: {why:?}"),
                }
            }
        }
        if name.starts_with("cmd") {
            println!(
                "{name}: XL after both switches {}",
                lab::has_alternate_engine(&draft.mech.config)
            );
        }
    }
    println!(
        "design switch census: shipped with ferro/endo {shipped:?}, switched Clan/IS [ferro, endo] {switched:?}, refused for room {refused:?}, XL after both Clan/IS [taken, refused for the Mech, refused for the side torsos] {xl:?}"
    );
    // 2026-12-19, ADR 0286 (the head counted, the most room first):
    // shipped [73, 63], switched [[91, 91], [111, 109]], refused [[2, 2],
    // [8, 10]]. Item 62 (never the head): switched [[89, 91], [111, 109]],
    // refused [[4, 2], [8, 10]].
    assert!(switched[0][0] >= 88 && switched[0][1] >= 90);
    assert!(switched[1][0] >= 110 && switched[1][1] >= 105);
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn shipped_weapon_edits_keep_slots_records_stock_and_mass_together() {
    use mercs_campaign::career::Mech;
    use mercs_campaign::lab::{self, WorkingCopy};
    let archive = Archive::open();
    let mut eligible = 0;
    let mut exercised = 0;
    let mut alternate = 0;
    let mut ammo_exercised = 0;
    let mut jet_trimmed = 0;
    let mut highest_jet_present = 0;
    for name in archive.mek.keys() {
        let Some(config) = archive.mek(name) else {
            continue;
        };
        let Some(chassis) = mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())])
        else {
            continue;
        };
        if chassis.tonnage < 20 {
            continue;
        }
        eligible += 1;
        alternate += usize::from(lab::has_alternate_engine(&config));
        let Some(weapon) = config.weapons.first() else {
            continue;
        };
        let Some((section, slot)) = config.pieces.iter().enumerate().find_map(|(section, p)| {
            p.active_critical_slots()
                .iter()
                .position(|c| u32::from(*c) == weapon.equipment_code)
                .map(|slot| (section, slot))
        }) else {
            continue;
        };
        let owned = Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            config: config.clone(),
            identity: Some(1),
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            chassis_key: chassis.key.into(),
            designation: name.clone(),
            era_year: chassis.year,
            technology_base: chassis.technology_base,
        };
        let mut draft = WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
        if config.jump > 1 && (10..=400).contains(&(config.tonnage * (config.jump - 1))) {
            let highest = 8500 + config.jump;
            highest_jet_present += usize::from(
                config
                    .pieces
                    .iter()
                    .flat_map(|p| p.active_critical_slots())
                    .any(|c| i32::from(*c) == highest),
            );
            let mut trimmed = draft.clone();
            trimmed
                .set_movement(config.jump - 1)
                .unwrap_or_else(|why| panic!("{name} engine trim: {why:?}"));
            assert_eq!(trimmed.mech.config.jump, config.jump - 1);
            assert!(
                trimmed.inventory.is_empty(),
                "automatic trim must not create stock: {name}"
            );
            assert!(
                !trimmed
                    .mech
                    .config
                    .pieces
                    .iter()
                    .flat_map(|p| p.active_critical_slots())
                    .any(|c| i32::from(*c) == highest)
            );
            for code in 8501..highest {
                let count = |config: &MekConfig| {
                    config
                        .pieces
                        .iter()
                        .flat_map(|p| p.active_critical_slots())
                        .filter(|c| i32::from(**c) == code)
                        .count()
                };
                assert_eq!(
                    count(&trimmed.mech.config),
                    count(&config),
                    "lower jet {code} must survive: {name}"
                );
            }
            jet_trimmed += 1;
        }
        let before_mass = lab::consumed_tonnage(&config, chassis.technology_base);
        draft
            .remove_critical(section, slot)
            .unwrap_or_else(|why| panic!("{name}: {why:?}"));
        assert!(draft.mech.pending_change);
        assert_eq!(
            draft.mech.config.weapons.len() + 1,
            config.weapons.len(),
            "{name}"
        );
        assert_eq!(draft.inventory.len(), 1, "{name}");
        let row = mercs_campaign::catalog::SHELL_WEAPONS[(weapon.equipment_code / 100) as usize];
        assert_eq!(
            lab::consumed_tonnage(&draft.mech.config, chassis.technology_base),
            before_mass - row.mass,
            "{name}"
        );
        draft
            .place_critical(0, section)
            .unwrap_or_else(|why| panic!("{name}: replacing {}: {why:?}", weapon.equipment_code));
        assert!(draft.inventory.is_empty(), "{name}");
        assert_eq!(
            draft.mech.config.weapons.len(),
            config.weapons.len(),
            "{name}"
        );
        assert_eq!(
            lab::consumed_tonnage(&draft.mech.config, chassis.technology_base),
            before_mass,
            "{name}"
        );
        let mut rejected = draft.clone();
        assert!(rejected.place_critical(999, section).is_err());
        assert_eq!(rejected, draft, "a refused mutation must be atomic: {name}");
        exercised += 1;
        if let Some(ammo) = config.ammunition.first()
            && let Some((section, slot)) =
                config.pieces.iter().enumerate().find_map(|(section, p)| {
                    p.active_critical_slots()
                        .iter()
                        .position(|c| u32::from(*c) == ammo.ammunition_code)
                        .map(|slot| (section, slot))
                })
        {
            let mut draft = WorkingCopy::new(&owned, &[], Mode::MercenaryCommander);
            draft
                .remove_critical(section, slot)
                .unwrap_or_else(|why| panic!("{name} ammo remove: {why:?}"));
            assert_eq!(draft.inventory.len(), 1);
            assert_eq!(
                lab::consumed_tonnage(&draft.mech.config, chassis.technology_base),
                before_mass - 100
            );
            draft
                .place_critical(0, section)
                .unwrap_or_else(|why| panic!("{name} ammo replace: {why:?}"));
            assert_eq!(draft.mech.config.ammunition.len(), config.ammunition.len());
            assert_eq!(
                lab::consumed_tonnage(&draft.mech.config, chassis.technology_base),
                before_mass
            );
            assert!(draft.inventory.is_empty());
            ammo_exercised += 1;
        }
    }
    println!(
        "weapon edit census: {exercised} exercised / {eligible} eligible; alternate engine true on {alternate}"
    );
    assert!(eligible >= 200 && exercised >= 190);
    println!("ammunition edit census: {ammo_exercised} exercised");
    assert!(ammo_exercised >= 100);
    println!(
        "jet trim census: {jet_trimmed} exercised, highest instance present on {highest_jet_present}"
    );
    assert!(jet_trimmed >= 20 && highest_jet_present >= 20);
    assert!(
        alternate > 0 && alternate < eligible,
        "the engine predicate must exercise both paths"
    );
}

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The archive as the campaign asks for it: definitions and people from the
/// `BWD` group, configurations from the `MEK` group, all by lower-cased
/// name, each parsed on demand.
struct Archive {
    bytes: Vec<u8>,
    bwd: BTreeMap<String, prj_directory::PrjResourceEntry>,
    mek: BTreeMap<String, prj_directory::PrjResourceEntry>,
}

impl Archive {
    fn open() -> Self {
        let bytes = archive();
        let index = |tag: &str| {
            let group = prj_directory::parse_group(&bytes, tag).expect("group should parse");
            let names: BTreeMap<u16, String> = group
                .symbols
                .iter()
                .map(|s| (s.resource_id, s.name.to_ascii_lowercase()))
                .collect();
            group
                .resources
                .iter()
                .filter_map(|entry| names.get(&entry.id).map(|n| (n.clone(), entry.clone())))
                .collect::<BTreeMap<_, _>>()
        };
        let bwd = index("BWD");
        let mek = index("MEK");
        Self { bytes, bwd, mek }
    }

    fn bwd_content(&self, name: &str) -> Option<&[u8]> {
        let entry = self.bwd.get(&name.to_ascii_lowercase())?;
        prj_directory::resource_content(&self.bytes, entry).ok()
    }

    fn has_scene(&self, name: &str) -> bool {
        self.bwd.contains_key(&name.to_ascii_lowercase())
    }
}

fn text(bytes: &[u8]) -> String {
    mercs_campaign::authored::decode(bytes)
}

impl ResourceSource for Archive {
    fn definition(&self, name: &str) -> Option<Definition> {
        campaign::parse(self.bwd_content(name)?).ok()
    }

    fn mek(&self, name: &str) -> Option<MekConfig> {
        let entry = self.mek.get(&name.to_ascii_lowercase())?;
        let content = prj_directory::resource_content(&self.bytes, entry).ok()?;
        mek::parse(content).ok()
    }

    fn person(&self, name: &str) -> Option<AuthoredPerson> {
        let content = self.bwd_content(name)?;
        if content.len() < 12 {
            return None;
        }
        let total = u32::from_le_bytes([content[4], content[5], content[6], content[7]]) as usize;
        let chunks = content.get(12..total.min(content.len()))?;
        let resource = personnel::parse_authored(chunks).ok()?;
        let record = resource.records.first()?;
        let span = |s: personnel::ContentSpan| text(&chunks[s.offset..s.end()]);
        Some(AuthoredPerson {
            family: match record.family {
                PersonnelFamily::A => Family::Crew,
                PersonnelFamily::B => Family::Support,
            },
            name: span(record.name),
            attributes: record.attributes.0,
            salary: record.salary_rate,
            text_a: span(record.text_3c),
            text_b: span(record.text_4c),
            biography: record.description.map(|d| span(d.body)).unwrap_or_default(),
        })
    }
}

/// Walk every definition reachable from a start over both edges. Returns
/// the reached names, the story scenes named, and what each definition's
/// contract offered, so a wrong reader shows as a number rather than a
/// panic.
fn walk(source: &Archive, start: &str) -> (BTreeSet<String>, Vec<String>, BTreeSet<String>) {
    let mut seen = BTreeSet::new();
    let mut missing = BTreeSet::new();
    let mut queue = VecDeque::from([start.to_ascii_lowercase()]);
    let mut lines = Vec::new();
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(definition) = source.definition(&name) else {
            assert!(
                name.eq_ignore_ascii_case(progression::DEATH),
                "{name} is named and does not exist"
            );
            continue;
        };
        let (contract, starting) = contract_from_definition(&name, &definition, source)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let random = progression::is_random(&name);
        if !random {
            assert!(
                source.has_scene(&contract.scenario),
                "{name} names scene {} which the archive lacks",
                contract.scenario
            );
        }
        // A sale whose MEK the archive lacks is skipped, as the loader
        // skips it; the walk names each so the count is a measurement.
        for sale in &definition.mechs_for_sale {
            if source.mek(&sale.mek_name).is_none() {
                missing.insert(format!("{name}: MEK {}", sale.mek_name));
            }
        }
        for person in definition
            .crew_offered
            .iter()
            .chain(&definition.support_offered)
        {
            if source.person(person).is_none() {
                missing.insert(format!("{name}: person {person}"));
            }
        }
        lines.push(format!(
            "{name:<10} year {} sel {} scene {:<10} award {:>8}/{:<7} sells {:>2} Mechs {:>3} items, offers {:>2} people; starts {} Mechs {} items; success {:?} failure {:?}",
            contract.campaign_year,
            contract.campaign_type_selector,
            contract.scenario,
            contract.award_a,
            contract.award_b,
            contract.offered.mechs.len(),
            contract.offered.items.len(),
            contract.offered.crew.len() + contract.offered.support.len(),
            starting.mechs.len(),
            starting.items.len(),
            contract.success_successors,
            contract.failure_successors,
        ));
        for next in contract
            .success_successors
            .iter()
            .chain(&contract.failure_successors)
        {
            queue.push_back(next.to_ascii_lowercase());
        }
    }
    (seen, lines, missing)
}

/// The graph from CAMP: 110 definitions and DEATH, every story scene
/// present, every offered person a record, and every Mech for sale a `MEK`
/// but the five pinned below, printed as one line each.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_career_graph_walks_from_camp_to_death() {
    let source = Archive::open();
    let (seen, lines, missing) = walk(&source, "CAMP");
    for line in &lines {
        println!("{line}");
    }
    for miss in &missing {
        println!("unresolved: {miss}");
    }
    let definitions = seen
        .iter()
        .filter(|n| !n.eq_ignore_ascii_case(progression::DEATH))
        .count();
    assert_eq!(definitions, 110);
    assert!(seen.contains("death"));
    // Pinned from the first run: what the shipped definitions name and the
    // archive does not carry.
    let pinned = |list: &[&str]| list.iter().map(|m| m.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(missing, pinned(MISSING));

    let (novice, _, novice_missing) = walk(&source, "NOVICE");
    for miss in &novice_missing {
        println!("unresolved from NOVICE: {miss}");
    }
    assert_eq!(novice.len(), 37);
    assert_eq!(novice_missing, pinned(NOVICE_MISSING));
}

/// What a definition reachable from CAMP offers that the archive cannot
/// supply: five sales naming three `MEK` resources under chassis prefixes
/// (`ALT`, `CMD`) that the `MEK` group does not carry at all. The loader's
/// `MHLT` branch skips a sale whose record builder returns null, so each of
/// these is a Mech the original never offered either. No offered person is
/// missing on this graph.
const MISSING: &[&str] = &[
    "gra4cam1: MEK alt00std",
    "ranlcam1: MEK cmd01std",
    "ranocam1: MEK alt01std",
    "ranvcam1: MEK alt01std",
    "sig3cam1: MEK alt01std",
];

/// The same from NOVICE: `novice9` offers eight people under names the
/// `BWD` group does not carry, whose 33 `PILOT` and 10 `AEROTEC` resources
/// are the only personnel shipped. The loader's `PTLT` and `THLT` branches
/// skip a name whose lookup returns null, so novice mode's ninth contract
/// offered nobody in the original either. Every sale on this graph
/// resolves.
const NOVICE_MISSING: &[&str] = &[
    "novice9: person mcc1pil1",
    "novice9: person mcc1pil2",
    "novice9: person mcc1pil3",
    "novice9: person mcc1pil4",
    "novice9: person mcc1tec1",
    "novice9: person mcc1tec2",
    "novice9: person mcc1tec3",
    "novice9: person mcc1tec4",
];

/// A career started on CAMP takes its starting Mech and items, is offered
/// three contracts of which the random one is not launchable, and follows
/// its success edges through the selector until the story ends in DEATH's
/// contract, whose success edge continues and whose failure edge ends the
/// career.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_career_follows_its_success_edges_to_the_last_contract() {
    let source = Archive::open();
    let (career, mut contract) = start_career(
        Mode::MercenaryCommander,
        "walk",
        "Grey Wolves",
        "Pilot",
        &source,
    )
    .unwrap();
    assert_eq!(career.balance, 1_000_000, "CAMP's award seeds the balance");
    assert_eq!(career.hangar.len(), 1, "CAMP starts one Mech");
    assert!(!career.inventory.is_empty(), "CAMP starts an inventory");
    assert!(contract.board_open);
    contract.last_mission_success = true;
    let offers = progression::offers(&career, &contract, &source);
    assert_eq!(offers.len(), 3);
    assert_eq!(offers.iter().filter(|o| !o.launchable).count(), 1);

    // Follow success from the first story offer: case 3 loads the first
    // success successor, and so on, until a contract whose failure edge is
    // DEATH; count the hops and check every hop is a definition.
    let mut name = offers[0].definition.clone();
    let mut hops = 0;
    let mut path = vec![name.clone()];
    loop {
        let contract = progression::load_definition(&name, &source)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        if contract
            .failure_successors
            .first()
            .is_some_and(|n| n.eq_ignore_ascii_case(progression::DEATH))
        {
            assert_eq!(
                progression::after_debrief(&career, &contract, false),
                Ok(Next::Ending)
            );
            println!(
                "the story ends at {name} after {hops} hops: {}",
                path.join(" > ")
            );
            break;
        }
        match progression::after_debrief(&career, &contract, true).unwrap() {
            Next::Load(next) => name = next,
            Next::Board => {
                // A contract that ends on the board: take its first story
                // successor, which is what a player would pick.
                name = contract
                    .success_successors
                    .iter()
                    .find(|n| !progression::is_random(n))
                    .cloned()
                    .unwrap_or_else(|| panic!("{name} offers only random contracts"));
            }
            other => panic!("{name}: {other:?}"),
        }
        hops += 1;
        path.push(name.clone());
        assert!(
            hops < 200,
            "the walk does not terminate: {}",
            path.join(" > ")
        );
    }
    assert!(
        hops > 5,
        "a story of {hops} hops is too short to be the campaign"
    );
}

/// **The consumed tonnage against every shipped `MEK`**, which is the
/// check the arithmetic cannot give itself.
///
/// [The lab transactions specification](../../../docs/behavior/campaign-lab-transactions.md),
/// *The derived-value recompute chain*, recovered 2026-09-13. Six of its
/// eleven terms were read from the disassembly and five from tables this
/// repository already carried; a unit test over a hand-built fixture only
/// proves the sum adds up the way its author expected it to.
///
/// The corpus supplies the independent claim: **an authored Mech fits
/// inside its own chassis.** Nothing in this project produced that
/// invariant, so a term with the wrong divisor, the wrong rounding helper
/// or the wrong table shows up here as Mechs that cannot exist.
///
/// The census prints the distribution either way, because a rule that
/// passes by leaving every Mech far under its tonnage is not evidence
/// either — the shipped configurations should sit close to full.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn every_shipped_mech_fits_inside_its_own_chassis() {
    let archive = Archive::open();
    let mut names: Vec<String> = archive.mek.keys().cloned().collect();
    names.sort();
    assert!(
        names.len() > 100,
        "only {} MEK resources; the archive is not the full one",
        names.len()
    );

    let mut over: Vec<(String, i32, i32)> = Vec::new();
    let mut used: Vec<i32> = Vec::new();
    let mut parsed = 0usize;
    let mut exact = 0usize;
    for name in &names {
        let Some(config) = archive.mek(name) else {
            continue;
        };
        if config.tonnage <= 0 {
            continue;
        }
        // **The record builder's own gate, and the census must share it.**
        // `0x10047700` copies the designation's first three characters to
        // `+0x099C`, looks the chassis up, and **returns null when the key
        // is not a row**. So a `MEK` whose key does not resolve is not a
        // configuration the shell ever builds a record for: the aerospace
        // fighters, the dropships and the tanks in this group are parsed by
        // the simulation and refused here. A census that counts them is
        // asking whether a dropship fits inside a Mech's chassis.
        let Some(chassis) = mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())])
        else {
            continue;
        };
        // One row of the 71 carries a tonnage of -1 and is the table's own
        // non-Mech; a chassis with no tonnage has no capacity to fit into.
        //
        // The battle-armour rows resolve a key and are not BattleMechs: a
        // one-ton chassis cannot carry the three-ton cockpit every record
        // is given, so the sum is meaningless for them and the lab never
        // edits one. The lightest BattleMech is twenty tons.
        if chassis.tonnage < 20 {
            continue;
        }
        parsed += 1;
        let base = chassis.technology_base;
        let consumed = mercs_campaign::lab::consumed_tonnage(&config, base);
        let capacity = config.tonnage * 100;
        exact += usize::from(consumed == capacity);
        used.push(consumed * 100 / capacity);
        if consumed > capacity {
            over.push((name.clone(), consumed, capacity));
        }
    }

    used.sort_unstable();
    let median = used[used.len() / 2];
    println!(
        "consumed tonnage over {parsed} shipped MEKs: \
         min {}%, median {median}%, max {}% of the chassis",
        used[0],
        used[used.len() - 1]
    );
    for (name, consumed, capacity) in over.iter().take(12) {
        let config = archive.mek(name).expect("it parsed a moment ago");
        let base = mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())])
            .map_or(1, |row| row.technology_base);
        let terms = mercs_campaign::lab::tonnage(&config, base);
        let listed: Vec<String> = terms
            .terms()
            .iter()
            .filter(|(_, mass)| *mass != 0)
            .map(|(label, mass)| format!("{label} {mass}"))
            .collect();
        println!(
            "  over: {name} {consumed} of {capacity} = {}",
            listed.join(", ")
        );
    }
    // The recovered sum now arms the accept gate. Keep the small set of
    // corpus exceptions visible above, while gating both exact chassis
    // occupancy and the overweight share below. Integer percentages are
    // only presentation: an exact fit compares the hundredth-ton values.
    assert!(
        parsed > 200,
        "only {parsed} MEKs resolve a chassis row; the archive is short"
    );
    assert!(
        used[0] > 0,
        "a Mech that consumes nothing means the sum is not running at all"
    );
    // **The positive claim, and only a correct sum can satisfy it.** An
    // authored design spends its chassis almost exactly, so a sum that is
    // right lands a large share of the corpus on precisely 100% — a wrong
    // one scatters. This number was 56 of 220 before the alternate engine
    // was read correctly and the heat-sink kind was found in the `MEK`'s
    // own trailer.
    assert!(
        exact >= 60,
        "only {exact} of {parsed} land on exactly 100%; the sum has drifted"
    );
    assert!(
        over.len() * 20 < parsed,
        "{} of {parsed} are overweight, over the one-in-twenty this has been \
         reconciled to; a term has regressed",
        over.len()
    );
    // The distribution says more than the count. An authored design sits
    // at its tonnage almost exactly, so a correct sum puts nearly every
    // Mech at 100% and a small error splits them either side of it. A
    // handful of wild outliers is a different fault from a broad drift.
    let bucket = |low: i32, high: i32| used.iter().filter(|u| **u >= low && **u < high).count();
    println!(
        "distribution (integer %): under 95% {}, 95-99% {}, 100% {}, 101-105% {}, \
         106-120% {}, over 120% {}",
        bucket(0, 95),
        bucket(95, 100),
        used.iter().filter(|u| **u == 100).count(),
        bucket(101, 106),
        bucket(106, 121),
        used.iter().filter(|u| **u > 120).count(),
    );
    println!("exact chassis fits: {exact} of {parsed}");
    println!(
        "NOT YET AGREEING: {} of {parsed} shipped Mechs consume more than their \
         chassis carries, median {median}%. The terms above name which. The open \
         item is the MEK-to-record mapping, not the chain.",
        over.len()
    );
}

/// What the Mech and the stock of `working` sell for, less what the lab
/// charged. `original` values an equipment part as the original's lab does:
/// a single heat sink 50,000, anything else 10,000.
fn proceeds(
    working: &mercs_campaign::lab::WorkingCopy,
    owned: &mercs_campaign::career::Mech,
    year: i32,
    original: bool,
) -> i64 {
    use mercs_campaign::{career::ItemClass, lab};
    let sixty = |value: i32| i64::from((value as f32 * 0.6).trunc() as i32);
    let parts: i64 = working
        .inventory
        .iter()
        .map(|item| match (item.class, item.catalog_index) {
            (ItemClass::Equipment, 1) if original => sixty(50_000),
            (ItemClass::Equipment, _) if original => sixty(10_000),
            _ if item.damaged => i64::from(lab::damaged_price(item.value)),
            _ => sixty(item.value),
        })
        .sum();
    sixty(lab::valuation(&working.mech, year)) + parts
        - i64::from(lab::customisation_cost(&working.mech.config, &owned.config))
}

/// `owned` with every part off that the lab lets go, or the `only`th alone;
/// and how many different codes it holds.
fn strip(
    owned: &mercs_campaign::career::Mech,
    only: Option<usize>,
) -> (mercs_campaign::lab::WorkingCopy, usize) {
    let mut working = mercs_campaign::lab::WorkingCopy::new(owned, &[], Mode::MercenaryCommander);
    let mut codes = Vec::new();
    for (section, piece) in owned.config.pieces.iter().enumerate().take(8) {
        for (slot, &code) in piece.active_critical_slots().iter().enumerate() {
            if code == 0 || codes.contains(&code) {
                continue;
            }
            codes.push(code);
            if only.is_some_and(|n| n + 1 != codes.len()) {
                continue;
            }
            // A part that stays (the engine, the gyro) is refused.
            let _ = match code / 50 * 50 {
                9000 => working.set_endo_steel(false),
                9500 => working.set_ferro_fibrous(false),
                _ => working.remove_critical(section, slot),
            };
        }
    }
    let count = codes.len();
    (working, count)
}

/// What the best choice of parts to strip adds to a plain sale of `owned`,
/// at today's values and at the original's.
fn best_strip(owned: &mercs_campaign::career::Mech, year: i32) -> [i64; 2] {
    let (_, parts) = strip(owned, None);
    [false, true].map(|original| {
        let plain = proceeds(
            &mercs_campaign::lab::WorkingCopy::new(owned, &[], Mode::MercenaryCommander),
            owned,
            year,
            original,
        );
        // Each part's charge, value and price stand alone.
        (0..parts)
            .map(|n| (proceeds(&strip(owned, Some(n)).0, owned, year, original) - plain).max(0))
            .sum()
    })
}

/// **No Mech is bought, stripped and sold at a profit** (ADR 0336): every
/// Mech a definition offers or gives, in its year, stripped whole or of the
/// parts that pay best. And one had for nothing, a wreck, is worth little
/// more in parts than whole: only a MASC of few slots, the Fire Moth's or
/// the Executioner's, sells for more than the lab charges to take it off.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn no_mech_is_bought_stripped_and_sold_at_a_profit() {
    use mercs_campaign::{career::Mech, lab};
    let archive = Archive::open();
    let mut rows = Vec::new();
    for name in archive.bwd.keys() {
        let Some(definition) = archive.definition(name) else {
            continue;
        };
        let Ok((contract, given)) = contract_from_definition(name, &definition, &archive) else {
            continue;
        };
        let year = contract.campaign_year;
        for owned in contract.offered.mechs.iter().chain(&given.mechs) {
            let price = i64::from(lab::bay_price(owned, year));
            let net = |working: &lab::WorkingCopy, original| {
                proceeds(working, owned, year, original) - price
            };
            let whole = strip(owned, None).0;
            let plain = net(
                &lab::WorkingCopy::new(owned, &[], Mode::MercenaryCommander),
                false,
            );
            let best = best_strip(owned, year);
            rows.push((
                plain + best[0],
                [net(&whole, false), net(&whole, true)],
                best,
                price,
                format!("{} in {name}, {year}", owned.designation),
            ));
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    println!(
        "{} Mechs offered or given; the ten nearest a profit:",
        rows.len()
    );
    println!(
        "net of the best strip | whole strip now, at the original's values | best strip's gain | price"
    );
    for row in rows.iter().take(10) {
        println!("{row:?}");
    }
    assert!(rows.len() > 500);
    for (best, whole, _, price, name) in &rows {
        assert!(*best < 0 && whole[0] < 0, "{name} pays {best} at {price}");
    }

    let mut wrecks = Vec::new();
    for name in archive.mek.keys() {
        let (Some(config), Some(chassis)) = (
            archive.mek(name),
            mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())]),
        ) else {
            continue;
        };
        // Two unfinished records with no movement (`01afu`), eight MASCs on
        // each, stand in no mission and no market (ADR 0274).
        if chassis.tonnage < 20 || config.tonnage <= 0 || config.movement == 0 {
            continue;
        }
        let owned = Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(1),
            chassis_key: chassis.key.into(),
            designation: name.clone(),
            era_year: 3050,
            technology_base: chassis.technology_base,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config,
        };
        let worth = i64::from(lab::valuation(&owned, 3050)) * 3 / 5;
        // The same Mech with every part damaged that a wreck may have so:
        // sold whole, stripped of the best or of all, and each part then
        // repaired in the store, it pays no more than mended on the Mech.
        let codes = owned
            .config
            .pieces
            .iter()
            .flat_map(|p| p.active_critical_slots());
        let hurt = Mech {
            damaged_parts: codes
                .copied()
                .filter(|&c| (1..7000).contains(&c) || matches!(c / 50 * 50, 8000 | 8500 | 9550))
                .collect(),
            ..owned.clone()
        };
        let value = |code: u16| {
            let (class, index) = lab::part_of(&hurt.config, code).unwrap();
            i64::from(lab::damaged_part_value(class, index))
        };
        let parts: i64 = hurt.damaged_parts.iter().map(|&code| value(code)).sum();
        // (Mended, it may be stripped like any other.)
        let whole = best_strip(&owned, 3050);
        let mended = worth - parts * 15 / 100;
        let plain = i64::from(lab::valuation(&hurt, 3050)) * 3 / 5;
        let stripped = proceeds(&strip(&hurt, None).0, &hurt, 3050, false);
        let round = [
            plain + best_strip(&hurt, 3050)[0],
            stripped + parts * 3 / 10,
        ];
        assert!(
            round.iter().all(|way| *way <= mended + whole[0] + 100),
            "{name}: {round:?} against {mended} mended, {whole:?} more stripped"
        );
        wrecks.push((whole, worth, name.clone()));
    }
    wrecks.sort_by_key(|row| std::cmp::Reverse(row.0[0] - row.0[1]));
    println!(
        "{} wrecks; what stripping adds now, at the original's values | sold whole:",
        wrecks.len()
    );
    for row in wrecks.iter().take(10) {
        println!("{row:?}");
    }
    for ([now, before], worth, name) in &wrecks {
        assert!(
            now - before <= worth / 10,
            "{name}: {now}, {before} of {worth}"
        );
    }
}

/// **A part put in the place of its like gains nothing**, nor one fitted in
/// one visit and taken off in the next, on every Mech the markets offer: a
/// single heat sink bought for 2,000 came off worth 50,000 (ADR 0336).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn swapping_a_part_for_its_like_gains_nothing() {
    use mercs_campaign::career::{Item, ItemClass, Mech};
    use mercs_campaign::lab::{self, WorkingCopy};
    let archive = Archive::open();
    let mut price = BTreeMap::<i32, i32>::new();
    let mut mechs = BTreeMap::<String, Mech>::new();
    for name in archive.bwd.keys() {
        let Some(definition) = archive.definition(name) else {
            continue;
        };
        let Ok((contract, given)) = contract_from_definition(name, &definition, &archive) else {
            continue;
        };
        for item in contract.offered.items {
            if item.class == ItemClass::Equipment {
                let least = price.entry(item.catalog_index).or_insert(item.value);
                *least = (*least).min(item.value);
            }
        }
        for mech in contract.offered.mechs.into_iter().chain(given.mechs) {
            mechs.insert(mech.designation.clone(), mech);
        }
    }
    let part = |index: i32| Item {
        class: ItemClass::Equipment,
        catalog_index: index,
        value: price[&index],
        installed: None,
        damaged: false,
    };
    let off = |draft: &mut WorkingCopy, index, section, slot| match index {
        7 => draft.set_ferro_fibrous(false),
        8 => draft.set_endo_steel(false),
        _ => draft.remove_critical(section, slot),
    };
    let sale = |draft: &WorkingCopy| i64::from((draft.inventory[0].value as f32 * 0.6) as i32);
    let charge = |after: &Mech, before: &Mech| {
        i64::from(lab::customisation_cost(&after.config, &before.config))
    };
    let mut worst = BTreeMap::<(&str, i32), i64>::new();
    let mut note = |what, index, gain: i64| {
        let most = worst.entry((what, index)).or_insert(i64::MIN);
        *most = (*most).max(gain);
    };
    for owned in mechs.values() {
        for (section, piece) in owned.config.pieces.iter().enumerate().take(8) {
            // In the place of its like, in one visit.
            for (slot, &code) in piece.active_critical_slots().iter().enumerate() {
                let index = match code / 50 * 50 {
                    8000 if lab::has_double_heat_sinks(&owned.config) => 2,
                    8000 => 1,
                    8500 => 6,
                    9550 => 5,
                    7000 => 10,
                    9000 => 8,
                    9500 => 7,
                    _ => continue,
                };
                let bought = part(index);
                let mut draft = WorkingCopy::new(
                    owned,
                    std::slice::from_ref(&bought),
                    Mode::MercenaryCommander,
                );
                if off(&mut draft, index, section, slot).is_ok()
                    && draft.place_critical(0, section).is_ok()
                {
                    let paid = i64::from(bought.value) + charge(&draft.mech, owned);
                    note("swapped", index, sale(&draft) - paid);
                }
            }
            // On in one visit, off in the next.
            for &index in price.keys().filter(|i| !matches!(i, 3 | 4)) {
                let bought = part(index);
                let mut on = WorkingCopy::new(
                    owned,
                    std::slice::from_ref(&bought),
                    Mode::MercenaryCommander,
                );
                if on.place_critical(0, section).is_err() {
                    continue;
                }
                let fitted = on.mech.clone();
                let Some((at, slot)) = (0..8).find_map(|s| {
                    let old = &owned.config.pieces[s].critical_slots;
                    let new = fitted.config.pieces[s].active_critical_slots();
                    Some((s, (0..new.len()).find(|&c| new[c] != old[c])?))
                }) else {
                    continue;
                };
                let mut draft = WorkingCopy::new(&fitted, &[], Mode::MercenaryCommander);
                if off(&mut draft, index, at, slot).is_ok() {
                    let paid = i64::from(bought.value)
                        + charge(&fitted, owned)
                        + charge(&draft.mech, &fitted);
                    note("on and off", index, sale(&draft) - paid);
                }
            }
        }
    }
    for (what, gain) in &worst {
        println!("{what:?}: {gain}");
    }
    assert!(worst.len() >= 12, "{worst:?}");
    assert!(worst.values().all(|gain| *gain <= 0), "{worst:?}");
}

/// **ALLOCATE REMAINING on every shipped Mech**, as it is, with its front
/// stripped and with two tons of armour off: within every maximum and the
/// tonnage, the rear as it was, equal sides still equal, and nothing left
/// that a second press could place.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_shipped_mech_takes_its_remaining_armour() {
    use mercs_campaign::{career::Mech, lab};
    let archive = Archive::open();
    let (mut pressed, mut full, mut refused) = (0, 0, 0);
    for name in archive.mek.keys() {
        let (Some(config), Some(chassis)) = (
            archive.mek(name),
            mercs_campaign::catalog::chassis_by_key(&name[..3.min(name.len())]),
        ) else {
            continue;
        };
        if chassis.tonnage < 20 || config.tonnage <= 0 {
            continue;
        }
        for off in [0, 4, i32::MAX] {
            let mut mech = Mech {
                repair_levels: None,
                repair_config: None,
                group_fire: Default::default(),
                weapon_sets: Default::default(),
                damaged_parts: Default::default(),
                identity: Some(1),
                chassis_key: chassis.key.into(),
                designation: name.clone(),
                era_year: 3050,
                technology_base: chassis.technology_base,
                assigned_crew: None,
                pending_change: false,
                lab_committed: false,
                config: config.clone(),
            };
            for piece in mech.config.pieces.iter_mut().filter(|p| p.armor > 0) {
                piece.armor = (piece.armor - off).max(0);
            }
            let before = lab::WorkingCopy::new(&mech, &[], Mode::MercenaryCommander);
            let edits = match before.fill_armour() {
                Ok(edits) => edits,
                Err(why) => {
                    full += usize::from(why == lab::EditRefusal::ArmourFull);
                    refused += 1;
                    continue;
                }
            };
            assert!(edits.len() < 400, "{name}: {} edits", edits.len());
            let mut after = before.clone();
            for edit in edits {
                edit.apply(&mut after).unwrap();
            }
            pressed += 1;
            let (was, now) = (&before.mech.config, &after.mech.config);
            assert!(after.armour_points() > before.armour_points(), "{name}");
            assert!(
                lab::remaining_tonnage(now, chassis.technology_base) >= 0,
                "{name}"
            );
            for (section, piece) in now.pieces.iter().enumerate().take(8) {
                let most = lab::armour_ceiling(now.tonnage, section).unwrap();
                let before = &was.pieces[section];
                assert_eq!(piece.rear_armor, before.rear_armor, "{name} {section}");
                assert!(piece.armor >= before.armor, "{name} {section}");
                assert!(
                    piece.armor == before.armor || piece.armor + piece.rear_armor.max(0) <= most,
                    "{name} {section}"
                );
            }
            for (a, b) in [(1, 3), (4, 5), (6, 7)] {
                let same = |p: &MekConfig| {
                    (
                        p.pieces[a].armor,
                        p.pieces[a].rear_armor,
                        p.pieces[a].internal > 0,
                    ) == (
                        p.pieces[b].armor,
                        p.pieces[b].rear_armor,
                        p.pieces[b].internal > 0,
                    )
                };
                assert!(!same(was) || same(now), "{name}: {a} and {b} parted");
            }
            assert!(after.fill_armour().is_err(), "{name}: a second press");
        }
    }
    println!("{pressed} pressed; {refused} refused, {full} of them full");
    assert!(pressed > 300 && refused > 0);
}
