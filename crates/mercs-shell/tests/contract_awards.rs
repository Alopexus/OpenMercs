//! **What a won contract's definition hands over** (`mercs_campaign::awards`,
//! ADR 0326), against the archive: the `SWNL` and `SMHL` lists the DOS
//! release's shell pays from on every win.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test contract_awards -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::{Career, Item, ItemClass, Mode};
use mercs_campaign::progression::{self, ResourceSource};
use mercs_campaign::ruleset::Preset;
use mercs_shell::shell::MissionReturn;
use mercs_shell::{Archive, Effect, Shell, View};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS, ObjectiveResult};

fn archive() -> Archive {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    Archive::open(std::fs::read(path).expect("the archive should be readable"))
        .expect("the archive should index")
}

fn scratch_store(name: &str) -> mercs_shell::saves::SaveStore {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "mercs-contract-awards-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    mercs_shell::saves::SaveStore::new(root)
}

fn result(outcome_code: i32) -> MissionResult {
    MissionResult {
        tag: *b"MRES",
        outcome_code,
        unknown_08: -1,
        unknown_0c: -1,
        objectives: vec![ObjectiveResult {
            succeeded: outcome_code == OUTCOME_SUCCESS,
            kind: 1,
            unknown_08: -1,
            elapsed_seconds: 60,
            mandatory: true,
            description: "Objective 1".into(),
        }],
    }
}

/// A company of `preset` back from `definition` with `outcome`, its debrief
/// open and settled.
fn debriefed(source: &Archive, preset: Preset, definition: &str, outcome: i32) -> Shell {
    debriefed_in(
        scratch_store(definition),
        source,
        preset,
        definition,
        outcome,
    )
}

fn debriefed_in(
    store: mercs_shell::saves::SaveStore,
    source: &Archive,
    preset: Preset,
    definition: &str,
    outcome: i32,
) -> Shell {
    let mut shell = Shell::new(store.clone());
    shell.form.preset = preset;
    shell.form.unit_name = "Awards".into();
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
    shell.contract = Some(progression::load_definition(definition, source).unwrap());
    let launched_under = shell.ruleset;
    let Effect::Launch(_) = shell.launch() else {
        panic!("{definition}: no launch: {:?}", shell.take_notice());
    };
    let effect = shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under,
        pilots: Vec::new(),
        recovery: Vec::new(),
        result: result(outcome),
        handoff: CareerHandoff {
            status: 1,
            kills_first: 1,
            kills_second: 0,
        },
        damage: Vec::new(),
    });
    assert!(matches!(effect, Effect::Saved(_)), "{:?}", shell.notice);
    // The debrief opens with the autosave written, read back and equal: no
    // line on it says a save failed.
    assert_eq!(shell.notice, None);
    let saved = store.load(mercs_shell::saves::AUTOSAVE).unwrap();
    assert_eq!(Some(&saved.career), shell.career.as_ref());
    assert!(saved.career.deployment.is_deployed());
    assert_eq!(
        saved.career.deployment.result,
        Some(outcome == OUTCOME_SUCCESS)
    );
    shell
}

/// The weapons `shell` owns, by their row in the shell's weapon table.
fn weapons(shell: &Shell) -> Vec<i32> {
    let mut rows: Vec<i32> = shell
        .career
        .as_ref()
        .unwrap()
        .inventory
        .iter()
        .filter(|i: &&Item| i.class == ItemClass::Weapon)
        .map(|i| i.catalog_index)
        .collect();
    rows.sort_unstable();
    rows
}

/// **`GRA5CAM1`, won, hands over its list**: four Clan ER medium lasers
/// (row 23), an ER large laser (54), an ER PPC (52) and a large pulse laser
/// (58), each at a chance of 100.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn gra5_hands_over_its_seven_weapons() {
    let source = archive();
    let mut shell = debriefed(&source, Preset::Enhanced, "gra5cam1", OUTCOME_SUCCESS);
    assert_eq!(
        shell.career.as_ref().unwrap().mode,
        Mode::MercenaryCommander
    );
    let before = weapons(&shell);
    let effect = shell.continue_from_debrief(&source);
    assert!(matches!(effect, Effect::Saved(_)), "{:?}", shell.notice);
    let mut after = weapons(&shell);
    for row in before {
        let at = after.iter().position(|r| *r == row).expect("kept");
        after.remove(at);
    }
    assert_eq!(after, [23, 23, 23, 23, 52, 54, 58]);
    assert!(source.definition("gra5cam1").is_some());
}

/// **The debrief lists them before they come, and a debrief loaded from its
/// save pays once**: the settled autosave opened again hands over the same
/// weapons when it goes on, and the career it saves then holds them once.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_debrief_lists_them_and_a_loaded_one_pays_once() {
    let source = archive();
    let store = scratch_store("once");
    let mut shell = debriefed_in(
        store.clone(),
        &source,
        Preset::Enhanced,
        "gra5cam1",
        OUTCOME_SUCCESS,
    );
    let View::Debrief(view) = shell.view(&source) else {
        panic!("not the debrief");
    };
    println!("{:#?}", view.awards);
    assert_eq!(
        view.awards[0],
        "Salvaged weapons: 4 x Clan ER medium laser, 1 x ER large laser, 1 x ER PPC, 1 x Large pulse laser."
    );
    let before = weapons(&shell).len();
    let saved = store.load("autosave").expect("the settled autosave");
    assert_eq!(saved.career.deployment.result, Some(true));

    assert!(matches!(
        shell.continue_from_debrief(&source),
        Effect::Saved(_)
    ));
    assert_eq!(weapons(&shell).len(), before + 7);
    // Asked again, there is no settled mission left to pay for.
    shell.continue_from_debrief(&source);
    assert_eq!(weapons(&shell).len(), before + 7);
    let hangar = shell.career.as_ref().unwrap().hangar.len();
    let after = store.load("autosave").unwrap();
    assert_eq!(after.career, *shell.career.as_ref().unwrap());

    // The save from before it went on, loaded: the same, and it says so.
    let mut again = Shell::new(store.clone());
    store.save("autosave", &saved).unwrap();
    again.open_saves();
    again.selection.slot = 0;
    assert!(matches!(again.load_selected(), Effect::Loaded(_)));
    assert!(again.progression_pending() && again.debrief.is_none());
    assert!(matches!(
        again.continue_from_debrief(&source),
        Effect::Saved(_)
    ));
    assert_eq!(weapons(&again), weapons(&shell));
    assert_eq!(again.career.as_ref().unwrap().hangar.len(), hangar);
    let notice = again.notice.clone().unwrap_or_default();
    assert!(notice.contains("4 x Clan ER medium laser"), "{notice}");
}

/// Won, both presets hand it over; lost, neither does.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn both_presets_pay_a_win_and_neither_a_loss() {
    let source = archive();
    for preset in [Preset::Classic, Preset::Enhanced] {
        for (outcome, paid) in [(OUTCOME_SUCCESS, 7), (3, 0)] {
            let mut shell = debriefed(&source, preset, "gra5cam1", outcome);
            let View::Debrief(view) = shell.view(&source) else {
                panic!("not the debrief");
            };
            assert_eq!(view.awards.is_empty(), paid == 0, "{:?}", view.awards);
            let before = weapons(&shell).len();
            assert!(matches!(
                shell.continue_from_debrief(&source),
                Effect::Saved(_)
            ));
            assert_eq!(weapons(&shell).len(), before + paid, "{preset:?} {outcome}");
        }
    }
}

/// **Every definition a win pays**: 44, 26 with items and 32 with Mechs, as
/// `docs/behavior/campaign-contract-progression.md` lists them; every Mech
/// is one a player may own, with a stock configuration to be repaired to;
/// and everything a contract lists comes at some roll of its career.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_contracts_that_hand_something_over() {
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let (mut paying, mut with_items, mut with_mechs) = (0, 0, 0);
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        if definition.starting_items.is_empty() && definition.starting_mechs.is_empty()
            || !matches!(header.campaign_type_selector, 1..=3)
            || ["camp", "novice"].contains(&name.as_str())
        {
            continue;
        }
        paying += 1;
        with_items += usize::from(!definition.starting_items.is_empty());
        with_mechs += usize::from(!definition.starting_mechs.is_empty());
        let contract = progression::load_definition(&name, &source).unwrap();
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        let kodiak = usize::from(name == "out3cam1");
        let (mut most_items, mut most_mechs) = (0, 0);
        for missions in 0..2_000 {
            career.records.missions_flown = missions;
            let awards = mercs_campaign::awards::of(&career, &contract, true, &source);
            for mech in &awards.mechs {
                assert!(
                    mercs_campaign::catalog::a_players_mech(&mech.designation),
                    "{name}: {}",
                    mech.designation
                );
                assert!(mech.config.tonnage >= 20, "{name}: {}", mech.designation);
                assert!(mech.designation.ends_with("00std"), "{}", mech.designation);
            }
            most_items = most_items.max(awards.items.len());
            most_mechs = most_mechs.max(awards.mechs.len());
        }
        println!("{name}: up to {most_items} items and {most_mechs} Mechs");
        assert_eq!(
            most_mechs > 0,
            definition.starting_mechs.len() > kodiak,
            "{name}"
        );
        assert_eq!(
            most_items > 0,
            !definition.starting_items.is_empty(),
            "{name}"
        );
        assert!(most_items <= definition.starting_items.len());
    }
    assert_eq!((paying, with_items, with_mechs), (44, 26, 32));
}
