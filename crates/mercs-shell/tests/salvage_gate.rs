//! **The salvage gate keys on the scene a contract launches**, as the
//! original's does: the debrief constructor reads career `+0x166`, which the
//! campaign loader fills from the definition header's scene name (or
//! `ran%dscn1` for a random contract), not from the definition's own name.
//! The two differ on every definition that flies another's scene, the
//! Draconis Combine counter-insurgency contract's second run (`BETVCAM1` to
//! `BETZCAM1`, flying `BET1SCN1` to `BET5SCN1`) most of all.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test salvage_gate -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::Mode;
use mercs_campaign::progression::{self, ResourceSource};
use mercs_campaign::ruleset::Preset;
use mercs_campaign::{authored, salvage};
use mercs_shell::shell::MissionReturn;
use mercs_shell::{Archive, Effect, Screen, Shell, View};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS, ObjectiveResult};

fn archive() -> Archive {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    Archive::open(std::fs::read(path).expect("the archive should be readable"))
        .expect("the archive should index")
}

fn scratch_store(name: &str) -> mercs_shell::saves::SaveStore {
    // A folder of its own for each company: these tests run side by side,
    // and each clears its folder before it founds one.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "mercs-salvage-gate-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    mercs_shell::saves::SaveStore::new(root)
}

fn won() -> MissionResult {
    MissionResult {
        tag: *b"MRES",
        outcome_code: OUTCOME_SUCCESS,
        unknown_08: -1,
        unknown_0c: -1,
        objectives: vec![ObjectiveResult {
            succeeded: true,
            kind: 1,
            unknown_08: -1,
            elapsed_seconds: 60,
            mandatory: true,
            description: "Objective 1".into(),
        }],
    }
}

/// A company of `preset` deployed on its first story contract, ready to fly
/// any definition put in its place.
fn deployed(source: &Archive, preset: Preset) -> Shell {
    let mut shell = Shell::new(scratch_store("bet"));
    shell.form.preset = preset;
    shell.form.unit_name = "Gate".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(source), Effect::Saved(_)));
    shell.finish_cinematic();
    let story = shell
        .contract
        .as_ref()
        .unwrap()
        .offers
        .iter()
        .position(|o| o.launchable && !o.random)
        .expect("a story offer");
    shell.select_offer(story);
    shell.accept_offer(source);
    assert!(
        matches!(shell.depart(source), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
    shell
}

/// What a won mission of `definition` with one enemy wreck on the field
/// offers: the debrief's salvage button, and the wrecks the salvage screen
/// opens on.
fn won_with_a_wreck(source: &Archive, definition: &str) -> (bool, usize) {
    won_with_a_wreck_under(source, definition, Preset::Enhanced).1
}

/// [`won_with_a_wreck`] under `preset`, with the contract page's salvage
/// flag read before launch: `(page, (button, wrecks))`.
fn won_with_a_wreck_under(
    source: &Archive,
    definition: &str,
    preset: Preset,
) -> (bool, (bool, usize)) {
    let mut shell = deployed(source, preset);
    shell.contract = Some(progression::load_definition(definition, source).unwrap());
    let launched_under = shell.ruleset;
    let screen = shell.screen;
    shell.screen = Screen::Contracts;
    let View::Contracts(page) = shell.view(source) else {
        panic!("{definition}: not the contract page");
    };
    let page = page.detail.expect("the contract's page").salvage_allowed;
    shell.screen = screen;
    let Effect::Launch(_) = shell.launch() else {
        panic!("{definition}: no launch: {:?}", shell.take_notice());
    };
    let effect = shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under,
        pilots: Vec::new(),
        recovery: vec![salvage::Recovery {
            chassis: "tbr00".into(),
            label: String::new(),
            sections: [[10, 0, 5]; 8],
            rolls: [99; 96],
            gift: false,
            company: None,
            name: None,
        }],
        result: won(),
        handoff: CareerHandoff {
            status: 1,
            kills_first: 1,
            kills_second: 0,
        },
        damage: Vec::new(),
    });
    assert!(
        matches!(effect, Effect::Saved(_)),
        "{definition}: {effect:?}"
    );
    assert_eq!(shell.screen, Screen::Debrief);
    let button = shell.debrief.as_ref().unwrap().salvage_allowed;
    if !shell.has_salvage() {
        return (page, (button, 0));
    }
    assert_eq!(
        shell.open_salvage(source),
        Effect::None,
        "{:?}",
        shell.notice
    );
    let View::Salvage(view) = shell.view(source) else {
        panic!("{definition}: not the salvage screen");
    };
    (page, (button, view.wrecks.len()))
}

/// **Each mission of the Draconis Combine counter-insurgency contract**,
/// both of its runs, won with a wreck on the field: the salvage the
/// original's gate allows for the scene it flies (missions 1, 3, 4 and 5;
/// not 2), whichever definition names it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_counter_insurgency_missions_offer_the_salvage_their_scene_allows() {
    let source = archive();
    // (definition, scene, allowed): the scene's digit read by the compiled
    // table's `bet` row.
    let expected = [
        ("bet1cam1", "bet1scn1", true),
        ("bet2cam1", "bet2scn1", false),
        ("bet3cam1", "bet3scn1", true),
        ("bet4cam1", "bet4scn1", true),
        ("bet5cam1", "bet5scn1", true),
        ("betvcam1", "bet1scn1", true),
        ("betwcam1", "bet2scn1", false),
        ("betxcam1", "bet3scn1", true),
        ("betycam1", "bet4scn1", true),
        ("betzcam1", "bet5scn1", true),
    ];
    let mut wrong = Vec::new();
    for (definition, scene, allowed) in expected {
        let d = source.definition(definition).expect(definition);
        let header = d.header.as_ref().expect(definition);
        assert!(header.scenario.eq_ignore_ascii_case(scene), "{definition}");
        let declared = mercs_campaign::terms::declared(&authored::decode(&d.body));
        let (button, wrecks) = won_with_a_wreck(&source, definition);
        println!(
            "{definition} scene {scene} declared {:?} gate(definition) {} gate(scene) {} button {button} wrecks {wrecks} success {:?} failure {:?}",
            declared.salvage_rights,
            salvage::allowed(definition),
            salvage::allowed(scene),
            d.success_successors,
            d.failure_successors,
        );
        if button != allowed || (wrecks == 1) != allowed {
            wrong.push(definition);
        }
    }
    assert!(
        wrong.is_empty(),
        "offer salvage against their scene's row: {wrong:?}"
    );
}

/// **Every definition whose own name and scene the gate reads differently**,
/// pinned: what keying on the scene changed, the whole archive over.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_definitions_whose_scene_the_gate_reads_otherwise() {
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut changed = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        if progression::is_random(&name) {
            continue;
        }
        let scene = header.scenario.to_ascii_lowercase();
        let by_name = (salvage::allowed(&name), salvage::awards_kodiak(&name));
        let by_scene = (salvage::allowed(&scene), salvage::awards_kodiak(&scene));
        if by_name != by_scene {
            println!("{name:<9} scene {scene:<9} by name {by_name:?} by scene {by_scene:?}");
            changed.push(format!("{name}:{scene}:{}", u8::from(by_scene.0)));
        }
    }
    println!("{} definitions: {}", changed.len(), changed.join(" "));
    // Each is allowed by its scene and was refused by its name: the
    // counter-insurgency contract's second run, the Mercenary contracts
    // (whose prefixes the table names only as scenes), the linear mode's
    // definitions (which the career-mode check refuses) and two stand-ins.
    let pinned = [
        "betvcam1:bet1scn1",
        "betxcam1:bet3scn1",
        "betycam1:bet4scn1",
        "betzcam1:bet5scn1",
        "mas1cam1:big1scn1",
        "mas2cam1:sur1scn1",
        "mas4cam1:rog1scn1",
        "mas5cam1:rev1scn1",
        "masbcam1:dou1scn1",
        "masccam1:myb1scn1",
        "masdcam1:med1scn1",
        "masecam1:mou1scn1",
        "masgcam1:dow2scn1",
        "novice10:mcc3scn1",
        "novice11:mcc4scn1",
        "novice12:iva1scn1",
        "novice15:spa1scn1",
        "novice16:spa2scn1",
        "novice17:spa3scn1",
        "novice18:gra1scn1",
        "novice19:gra2scn1",
        "novice20:gra3scn1",
        "novice21:sol1scn1",
        "novice22:sol2scn1",
        "novice23:sol3scn1",
        "novice27:wol1scn1",
        "novice28:wol2scn1",
        "novice29:wol3scn1",
        "novice30:out1scn1",
        "novice31:out2scn1",
        "novice32:out3scn1",
        "novice33:lut1scn1",
        "novice34:lut2scn1",
        "novice36:lut4scn1",
        "novice4:tra4scn1",
        "novice5:bet1scn1",
        "novice7:bet3scn1",
        "spl1cam1:spa3scn1",
        "trazcam1:tra4scn1",
    ];
    let pinned: Vec<String> = pinned.iter().map(|row| format!("{row}:1")).collect();
    assert_eq!(changed, pinned);
}

/// The four contracts whose own evaluation declares salvage rights while the
/// original's table refuses the scene their first mission flies, as the
/// archive holds them: (definition, scene, declared rights, offered). Only
/// `SIG1CAM1` offers it: the table keeps no `sig` mission, while it keeps
/// the MCC contract's promise on `MCC3`, 4, 6 and 7 and the TRA contract's
/// on `TRA4` (ADR 0294, the owner's decisions of 2026-12-19).
const PROMISED_AND_REFUSED: [(&str, &str, &str, bool); 4] = [
    ("mcc1cam1", "mcc1scn1", "Poor", false),
    ("sig1cam1", "sig1scn1", "Excellent", true),
    ("tra1cam1", "tra1scn1", "Poor", false),
    ("trawcam1", "tra1scn1", "Poor", false),
];

/// **Of the four contracts whose evaluation promises salvage the table
/// refuses on their first mission, only Sigurd's offers it**, won with a
/// wreck on the field, in Classic and in Enhanced: the contract page's flag,
/// the debrief's button and one wreck on the salvage screen for `SIG1CAM1`;
/// none of them for `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1`, the table's
/// answer.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_promise_the_table_keeps_nowhere_offers_salvage_in_both_presets() {
    let source = archive();
    let mut wrong = Vec::new();
    for (definition, scene, rights, offered) in PROMISED_AND_REFUSED {
        let d = source.definition(definition).expect(definition);
        let header = d.header.as_ref().expect(definition);
        assert!(header.scenario.eq_ignore_ascii_case(scene), "{definition}");
        let declared = mercs_campaign::terms::declared(&authored::decode(&d.body));
        assert_eq!(declared.salvage_rights.as_deref(), Some(rights));
        assert!(!salvage::allowed(scene), "{definition}: the table refuses");
        for preset in [Preset::Classic, Preset::Enhanced] {
            let (page, (button, wrecks)) = won_with_a_wreck_under(&source, definition, preset);
            println!(
                "{definition} scene {scene} declared {rights} {preset:?}: page {page} button {button} wrecks {wrecks}"
            );
            if (page, button, wrecks) != (offered, offered, usize::from(offered)) {
                wrong.push(format!("{definition} {preset:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "settle against the rule: {wrong:?}");
}

/// **Exactly one definition is opened by its evaluation's promise**: every
/// definition of the archive, loaded as a contract, whose gate in the
/// career mode answers otherwise than the original's table for its scene.
/// A second would be named here.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_promise_opens_exactly_one_definition() {
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut opened = Vec::new();
    let mut loaded = 0;
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if progression::is_random(&name) {
            continue;
        }
        let Ok(contract) = progression::load_definition(&name, &source) else {
            continue;
        };
        loaded += 1;
        let gate = salvage::contract_allowed(&contract, Mode::MercenaryCommander);
        let table = salvage::allowed(&contract.scenario);
        if gate != table {
            println!(
                "{name:<9} scene {:<9} table {table} gate {gate} declared {:?}",
                contract.scenario,
                mercs_campaign::terms::declared(&contract.body_text).salvage_rights
            );
            opened.push(format!("{name}:{gate}"));
        }
        // The other mode offers none, promise or not.
        assert!(
            !salvage::contract_allowed(&contract, Mode::Mercenary),
            "{name}"
        );
    }
    println!(
        "{loaded} definitions loaded; {} opened: {opened:?}",
        opened.len()
    );
    assert!(loaded > 100, "the archive's definitions load");
    let pinned: Vec<String> = PROMISED_AND_REFUSED
        .iter()
        .filter(|row| row.3)
        .map(|row| format!("{}:true", row.0))
        .collect();
    assert_eq!(pinned, ["sig1cam1:true"]);
    assert_eq!(opened, pinned);
}

/// A contract's missions: every definition its success and failure
/// successors reach from its first, in the order met. A definition whose
/// selector is 0, 1 or 3 goes on to its successors; any other (2, the
/// contract's end and the board; 4) ends the contract, and so does
/// `DEATH`.
fn contract_missions(source: &Archive, first: &str) -> Vec<String> {
    let mut missions: Vec<String> = Vec::new();
    let mut next = vec![first.to_ascii_lowercase()];
    while let Some(name) = next.pop() {
        if missions.contains(&name) {
            continue;
        }
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        if matches!(header.campaign_type_selector, 0 | 1 | 3) {
            for successor in definition
                .failure_successors
                .iter()
                .chain(&definition.success_successors)
                .rev()
            {
                next.push(successor.to_ascii_lowercase());
            }
        }
        missions.push(name);
    }
    missions
}

/// **Where the original's table keeps each salvage promise**: every
/// evaluation that declares salvage rights, its contract's missions and how
/// many of them the table allows, is `terms::AUDITED_SALVAGE_KEPT`. The
/// promise ADR 0294 keeps is the one the table keeps on no mission.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn where_the_table_keeps_each_salvage_promise() {
    let source = archive();
    let mut found = Vec::new();
    for row in mercs_campaign::terms::AUDITED {
        if !mercs_campaign::terms::promises_salvage(row.0, row.3) {
            continue;
        }
        let missions = contract_missions(&source, row.0);
        let allowed: Vec<&String> = missions
            .iter()
            .filter(|name| {
                let header = source.definition(name).unwrap().header.unwrap();
                salvage::allowed(&header.scenario)
            })
            .collect();
        println!(
            "{:<9} {:<9} {} missions, the table allows {}: {} (allowed {allowed:?})",
            row.0,
            row.3.unwrap_or_default(),
            missions.len(),
            allowed.len(),
            missions.join(" ")
        );
        found.push((row.0, missions.len(), allowed.len()));
    }
    assert_eq!(found, mercs_campaign::terms::AUDITED_SALVAGE_KEPT.to_vec());
}

/// **Every refused mission of a contract that declares salvage rights has
/// its reason, and nothing else does.** For each such contract's missions
/// (`contract_missions`), loaded as contracts in the career mode: the gate
/// refuses exactly where `salvage::contract_withheld` gives a reason, and
/// the reasons table names exactly the scenes those refused missions fly.
/// Over every definition of the archive: none the gate allows has a reason,
/// and the other mode has none. The definitions outside those contracts
/// that fly a scene with a reason (second runs and failure branches) are
/// listed.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_refused_mission_of_a_promising_contract_says_why() {
    let source = archive();
    let mut wrong = Vec::new();
    let mut refused = std::collections::BTreeSet::new();
    let mut members = std::collections::BTreeSet::new();
    for row in mercs_campaign::terms::AUDITED_SALVAGE_KEPT {
        for name in contract_missions(&source, row.0) {
            let contract = progression::load_definition(&name, &source).expect(&name);
            let gate = salvage::contract_allowed(&contract, Mode::MercenaryCommander);
            let reason = salvage::contract_withheld(&contract, Mode::MercenaryCommander);
            println!(
                "{:<9} {name:<9} scene {:<9} gate {gate} reason {reason:?}",
                row.0, contract.scenario
            );
            if gate == reason.is_some() {
                wrong.push(name.clone());
            }
            if !gate {
                refused.insert(contract.scenario.to_ascii_lowercase());
            }
            members.insert(name);
        }
    }
    assert!(wrong.is_empty(), "gate and reason disagree: {wrong:?}");
    let table: std::collections::BTreeSet<String> = salvage::AUDITED_WITHHELD
        .iter()
        .map(|row| row.0.to_owned())
        .collect();
    assert_eq!(table, refused, "the reasons table names the refused scenes");
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut outside = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Ok(contract) = progression::load_definition(&name, &source) else {
            continue;
        };
        let reason = salvage::contract_withheld(&contract, Mode::MercenaryCommander);
        if salvage::contract_allowed(&contract, Mode::MercenaryCommander) {
            assert_eq!(reason, None, "{name}: offered, and a reason");
        }
        assert_eq!(
            salvage::contract_withheld(&contract, Mode::Mercenary),
            None,
            "{name}: the other mode"
        );
        if reason.is_some() && !members.contains(&name) {
            outside.push(format!("{name}:{}", contract.scenario.to_ascii_lowercase()));
        }
    }
    println!(
        "{} refused scenes; outside the contracts, by scene: {}",
        refused.len(),
        outside.join(" ")
    );
}

/// **Every Mech a definition puts in a career's hands is a Mech a player may
/// own** (ADR 0308's other places): a store's Mechs for sale and a start
/// definition's starting Mechs (`contract_from_definition`), and the Kodiak
/// the loader awards on `out` mission 3, all through
/// `catalog::a_players_mech`, the test a debrief's salvage and multiplayer's
/// lists ask. Each list is authored by name in the definitions, not drawn
/// from the spawns, so none of the spawns' non-Mechs reaches them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mech_a_definition_puts_in_a_careers_hands_is_a_players_mech() {
    use mercs_formats::campaign::Definition;
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let (mut definitions, mut for_sale, mut starting) = (0, 0, 0);
    let mut not_mechs = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition): Option<Definition> = source.definition(&name) else {
            continue;
        };
        let Ok((contract, lists)) =
            progression::contract_from_definition(&name, &definition, &source)
        else {
            continue;
        };
        definitions += 1;
        for (list, mechs) in [
            ("for sale", &contract.offered.mechs),
            ("starting", &lists.mechs),
        ] {
            for mech in mechs {
                if list == "for sale" {
                    for_sale += 1;
                } else {
                    starting += 1;
                }
                if !mercs_campaign::catalog::a_players_mech(&mech.designation) {
                    not_mechs.push(format!("{name} {list}: {}", mech.designation));
                }
            }
        }
    }
    println!(
        "{definitions} definitions: {for_sale} Mechs for sale, {starting} starting Mechs; not a Mech a player may own: {not_mechs:?}"
    );
    assert!(
        definitions > 100 && for_sale > 100,
        "too few to mean anything"
    );
    assert!(not_mechs.is_empty(), "{not_mechs:?}");
    assert!(
        mercs_campaign::catalog::a_players_mech("kdk00std"),
        "the Kodiak award"
    );
}
