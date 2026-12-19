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

use mercs_campaign::progression::{self, ResourceSource};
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
    let root =
        std::env::temp_dir().join(format!("mercs-salvage-gate-{name}-{}", std::process::id()));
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

/// A company deployed on its first story contract, ready to fly any
/// definition put in its place.
fn deployed(source: &Archive) -> Shell {
    let mut shell = Shell::new(scratch_store("bet"));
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
    let mut shell = deployed(source);
    shell.contract = Some(progression::load_definition(definition, source).unwrap());
    let Effect::Launch(_) = shell.launch() else {
        panic!("{definition}: no launch: {:?}", shell.take_notice());
    };
    let effect = shell.mission_returned(MissionReturn {
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        recovery: vec![salvage::Recovery {
            chassis: "tbr00".into(),
            label: String::new(),
            sections: [[10, 0, 5]; 8],
            rolls: [99; 96],
            gift: false,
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
        return (button, 0);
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
    (button, view.wrecks.len())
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
