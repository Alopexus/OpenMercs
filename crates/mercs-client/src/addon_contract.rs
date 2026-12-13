//! On an Enhanced board with an existing random contract, offer the
//! scenario as an additional mission on those terms. The stock generator
//! produces all resources, using only the player's original installation.
//! The normal save and departure machinery owns the resulting snapshot.
use mercs_campaign::{
    career::{Contract, Offer},
    random_contract::{Generated, Inputs},
    ruleset::Ruleset,
};
use mercs_shell::{Archive, Shell};

pub(crate) fn prepare(shell: &mut Shell, archive: &Archive) {
    let Ok(addons) = mercs_addons::active() else {
        return;
    };
    let Some(scenario) = addons.scenario() else {
        return;
    };
    if !scenario.career_offer
        || addons.durability_scale().is_some()
        || shell.ruleset.rules != Ruleset::ENHANCED.rules
    {
        return;
    }
    if let Some(board) = &mut shell.contract {
        append(board, scenario, |name, inputs, seed| {
            mercs_campaign::random_contract::generate_with(name, inputs, seed, archive)
        });
    }
}

fn append(
    board: &mut Contract,
    scenario: &mercs_addons::Scenario,
    generate: impl FnOnce(&str, &Inputs, u32) -> Result<Generated, String>,
) {
    if !board.board_open || board.mission_pending || board.offers.len() >= 10 {
        return;
    }
    let title = format!("[ADDONS] {}", scenario.title);
    if board.offers.iter().any(|o| {
        o.generated
            .as_ref()
            .is_some_and(|g| g.briefing.lines().next() == Some(title.as_str()))
            || o.generation_error
                .as_ref()
                .is_some_and(|s| s.starts_with(&title))
    }) {
        return;
    }
    let Some(base) = board
        .offers
        .iter()
        .find(|o| o.random && o.launchable && o.generated.is_some())
    else {
        return;
    };
    let definition = base.definition.clone();
    let inputs = Inputs {
        year: board.campaign_year,
        mission: scenario.mission,
        difficulty: scenario.difficulty,
        planet: None,
    };
    let (generated, generation_error) = match generate(&definition, &inputs, scenario.seed) {
        Ok(mut g) => {
            g.briefing.insert_str(0, &format!("{title}\n"));
            (Some(g), None)
        }
        Err(e) => (None, Some(format!("{title}: {e}"))),
    };
    board.offers.push(Offer {
        faction: generated
            .as_ref()
            .map_or_else(|| base.faction.clone(), |g| g.faction.clone()),
        definition,
        random: true,
        launchable: generated.is_some(),
        generated,
        generation_error,
    });
}

#[cfg(test)]
#[test]
fn addons_offer_survives_reload_then_settles_under_the_board_terms() {
    use mercs_campaign::{
        career::{Career, Mode},
        save::{SaveFile, decode, encode},
        settlement::settle,
    };
    use mercs_shell::saves::SaveStore;
    use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS};
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/ridge");
    let addons =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&sample).unwrap()])
            .unwrap();
    let scenario = addons.scenario().unwrap();
    let stock = Generated {
        seed: 1,
        year: 3050,
        faction: "Example".into(),
        briefing: "Scout the ridge.".into(),
        // A minimal synthetic BWD container, as required by the save reader.
        resources: std::collections::BTreeMap::from([(
            "ran1scn1".into(),
            vec![b'B', b'W', b'D', 0, 12, 0, 0, 0, 0, 0, 0, 0],
        )]),
    };
    let mut board = Contract {
        generated: None,
        definition: "example".into(),
        campaign_year: 3050,
        header_scalar: 0,
        award_a: 10000,
        award_b: 5000,
        objective_rates: [100; 3],
        expense_period_multiplier: 1,
        campaign_type_selector: 1,
        scenario: "ran1scn1".into(),
        presentation_names: Default::default(),
        success_successors: vec![],
        failure_successors: vec![],
        news_text: String::new(),
        body_text: String::new(),
        offered: Default::default(),
        offers: vec![Offer {
            generated: Some(stock.clone()),
            generation_error: None,
            definition: "RAN1cam1".into(),
            faction: stock.faction.clone(),
            random: true,
            launchable: true,
        }],
        chosen_offer: None,
        board_open: true,
        mission_pending: false,
        last_mission_success: false,
    };
    append(&mut board, scenario, |name, inputs, seed| {
        assert_eq!(name, "RAN1cam1");
        assert_eq!(
            (inputs.mission, inputs.difficulty, inputs.year, seed),
            (3, 2, 3050, 271828)
        );
        Ok(Generated {
            seed,
            ..stock.clone()
        })
    });
    assert_eq!(board.offers.len(), 2);
    assert_eq!(board.offers[0].generated.as_ref(), Some(&stock));
    let career = Career::new(Mode::MercenaryCommander, "demo", "sample", "pilot", 50000);
    let saved = SaveFile::new(career, Ruleset::ENHANCED, Some(board));
    let root = std::env::temp_dir().join(format!(
        "addons-offer-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let store = SaveStore::new(root.clone()).with_addons(addons.pin());
    let path = store.save("demo", &saved).unwrap();
    let vanilla = SaveStore::new(root.clone());
    assert!(vanilla.load("demo").is_err());
    assert!(vanilla.save("demo", &saved).is_err());
    assert_eq!(vanilla.unreadable().len(), 1);
    let mut loaded = store.load("demo").unwrap();
    let board = loaded.contract.as_mut().unwrap();
    append(board, scenario, |_, _, _| panic!("never reroll on load"));
    board.generated = board.offers[1].generated.clone();
    assert!(
        board
            .generated
            .as_ref()
            .unwrap()
            .briefing
            .starts_with("[ADDONS] Ridge Relay")
    );
    board.board_open = false;
    board.mission_pending = true;
    let result = MissionResult {
        tag: *b"MRES",
        outcome_code: OUTCOME_SUCCESS,
        unknown_08: -1,
        unknown_0c: -1,
        objectives: vec![],
    };
    let outcome = settle(
        &mut loaded.career,
        board,
        &result,
        CareerHandoff {
            status: 4,
            kills_first: 0,
            kills_second: 0,
        },
    );
    assert!(outcome.applied && board.last_mission_success && !board.mission_pending);
    store.save("demo", &loaded).unwrap();
    assert_eq!(
        store.load("demo").unwrap().career.balance,
        outcome.balance_after
    );
    assert_eq!(decode(&encode(&loaded)).unwrap().unknown, loaded.unknown);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
