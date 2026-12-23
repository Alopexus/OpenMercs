//! Original-data verification, opt in with MERCS_PRJ pointing at MW2.PRJ.
use mercs_campaign::{progression, random_contract};
use mercs_shell::archive::Archive;

#[test]
#[ignore = "requires the original Titanium archive and sibling MW2SHELL.DLL"]
fn random_contract_corpus() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let archive = Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    for year in [3044, 3046, 3048, 3050, 3054] {
        for seed in [1, 179, 10000, 20000, 30000, 65000, 7654321] {
            let generated = random_contract::generate("RAN1CAM1", year, seed, &archive)
                .unwrap_or_else(|e| panic!("year {year}, seed {seed}: {e}"));
            let graph = mercs_formats::bwd_graph::build("ran1scn1", |key| {
                generated
                    .resources
                    .get(key)
                    .cloned()
                    .or_else(|| progression::ResourceSource::random_bwd(&archive, key))
            });
            assert!(graph.unresolved.is_empty(), "{:?}", graph.unresolved);
            println!(
                "{year}/{seed}: resources={} visits={} {}",
                generated.resources.len(),
                graph.visits.len(),
                generated.briefing.lines().next().unwrap()
            );
        }
    }
}

#[test]
#[ignore = "requires the original Titanium archive and sibling MW2SHELL.DLL"]
fn random_contract_board_settlement_and_free_play_keep_saved_offers() {
    use mercs_campaign::{career::Mode, save};
    use mercs_shell::saves::SaveStore;
    use mercs_shell::shell::MissionReturn;
    use mercs_shell::{Effect, Screen, Shell};
    use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS};
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    let source = Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    // Archive equivalents supply exactly the shipped RMG template bodies.
    for name in ["AIRPORT", "BASE1", "MIS0SCN1", "MIS3SCN2"] {
        let loose = std::fs::read(
            path.parent()
                .unwrap()
                .join("RMG")
                .join(format!("{name}.BWD")),
        )
        .unwrap();
        assert_eq!(
            progression::ResourceSource::random_bwd(&source, name).unwrap(),
            loose,
            "{name}"
        );
    }
    for success in [false, true] {
        let root = std::env::temp_dir().join(format!(
            "mercs-random-test-{}-{success}",
            std::process::id()
        ));
        let mut shell = Shell::new(SaveStore::new(root));
        shell.new_career();
        shell.form.mode = Mode::MercenaryCommander;
        shell.form.player_name = "Pilot".into();
        shell.form.unit_name = "Random test".into();
        assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
        shell.finish_cinematic();
        let mut old = save::SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        for offer in &mut old.contract.as_mut().unwrap().offers {
            if offer.random {
                offer.generated = None;
                offer.generation_error = None;
                offer.launchable = false;
            }
        }
        let mut migrated = Shell::new(shell.store().clone());
        migrated.install(old.clone());
        migrated.prepare_random_offers(&source);
        let first = migrated.contract.clone();
        migrated.install(old);
        migrated.prepare_random_offers(&source);
        assert_eq!(
            migrated.contract, first,
            "an unsaved old board must not reroll on reload"
        );
        let index = shell
            .contract
            .as_ref()
            .unwrap()
            .offers
            .iter()
            .position(|o| o.random)
            .unwrap();
        let snapshot = shell.contract.as_ref().unwrap().offers[index]
            .generated
            .clone()
            .unwrap();
        let file = save::SaveFile::new(
            shell.career.clone().unwrap(),
            shell.ruleset,
            shell.contract.clone(),
        );
        let loaded = save::decode(&save::encode(&file)).unwrap();
        assert_eq!(loaded, file);
        shell.install(loaded);
        shell.prepare_random_offers(&source);
        assert_eq!(
            shell.contract.as_ref().unwrap().offers[index].generated,
            Some(snapshot.clone())
        );
        shell.select_offer(index);
        shell.accept_offer(&source);
        assert!(
            matches!(shell.depart(&source), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
        shell.finish_takeoff();
        let Effect::Launch(launch) = shell.launch() else {
            panic!("{:?}", shell.notice)
        };
        assert_eq!(launch.generated, Some(snapshot.clone()));
        let result = MissionResult {
            tag: *b"MRES",
            outcome_code: if success { OUTCOME_SUCCESS } else { 0 },
            unknown_08: -1,
            unknown_0c: -1,
            objectives: Vec::new(),
        };
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            result,
            handoff: CareerHandoff {
                status: 1,
                kills_first: 0,
                kills_second: 0,
            },
            damage: Vec::new(),
            recovery: Vec::new(),
            pilots: Vec::new(),
        });
        assert_eq!(shell.screen, Screen::Debrief, "{:?}", shell.notice);
        assert!(
            matches!(shell.continue_from_debrief(&source), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
        assert_eq!(
            shell.career.as_ref().unwrap().records.contracts_completed,
            u32::from(success)
        );
        let balance = shell.career.as_ref().unwrap().balance;
        shell.continue_from_debrief(&source);
        assert_eq!(shell.career.as_ref().unwrap().balance, balance);
        // Continuing after the story keeps three distinct RAN1 values.
        shell.career.as_mut().unwrap().free_play_unlocked = true;
        let offers = progression::offers(
            shell.career.as_ref().unwrap(),
            shell.contract.as_ref().unwrap(),
            &source,
        );
        let random: Vec<_> = offers.iter().filter(|o| o.random).collect();
        assert_eq!(random.len(), 3);
        assert!(random.iter().all(|o| o.launchable));
        assert!(
            random
                .iter()
                .all(|o| o.generated.is_some() && o.definition.eq_ignore_ascii_case("RAN1CAM1"))
        );
        let mut free = shell.contract.clone().unwrap();
        free.offers = offers;
        let file = save::SaveFile::new(shell.career.clone().unwrap(), shell.ruleset, Some(free));
        assert_eq!(save::decode(&save::encode(&file)).unwrap(), file);
    }
}
