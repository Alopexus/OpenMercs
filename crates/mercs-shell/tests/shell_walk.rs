//! A career driven through every screen with no window: milestone 3's
//! headless proof, section 7 of the campaign plan line by line.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test shell_walk -- --ignored --nocapture
//! ```

use mercs_campaign::career::Mode;
use mercs_campaign::ruleset::Preset;
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{MechDamage, MissionReturn, SectionReport, View};
use mercs_shell::{Archive, Effect, Screen, Shell, Tab};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS, ObjectiveResult};

fn archive() -> Archive {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    let bytes = std::fs::read(&path).expect("the archive should be readable");
    Archive::open(bytes).expect("the archive should index")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn authored_cancellation_return_and_story_completion_reach_playable_boards() {
    use mercs_campaign::progression::{self, ResourceSource};
    use mercs_shell::shell::Cinematic;
    let source = archive();
    let definitions = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut shell = Shell::new(scratch_store("event-routes"));
    shell.form.unit_name = "Event routes".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    assert_eq!(shell.cinematic(), Some(Cinematic::Arrival));
    shell.finish_cinematic();
    let (name, return_name) = definitions
        .symbols
        .iter()
        .find_map(|symbol| {
            let d = source.definition(&symbol.name)?;
            let h = d.header?;
            let return_name = h.presentation_names[5].clone();
            let contract = progression::load_definition(&symbol.name, &source).ok()?;
            (!return_name.is_empty()
                && !return_name.eq_ignore_ascii_case("DEATH")
                && !contract
                    .failure_successors
                    .first()
                    .is_some_and(|s| s.eq_ignore_ascii_case("DEATH"))
                && source.definition(&return_name).is_some())
            .then(|| (symbol.name.clone(), return_name))
        })
        .expect("an authored cancellable contract");
    shell.contract = Some(progression::load_definition(&name, &source).unwrap());
    shell
        .career
        .as_mut()
        .unwrap()
        .deployment
        .depart(name.clone())
        .unwrap();
    let balance = shell.career.as_ref().unwrap().balance;
    shell.review_cancellation();
    assert_eq!(shell.screen, Screen::CancelContract);
    assert!(matches!(shell.cancel_contract(&source), Effect::Saved(_)));
    assert_eq!(shell.cinematic(), Some(Cinematic::Landing));
    shell.finish_cinematic();
    assert_eq!(shell.screen, Screen::Bridge);
    assert_eq!(shell.career.as_ref().unwrap().balance, balance);
    assert_eq!(shell.contract.as_ref().unwrap().definition, return_name);

    let story = definitions
        .symbols
        .iter()
        .find_map(|symbol| {
            let contract = progression::load_definition(&symbol.name, &source).ok()?;
            (contract.campaign_type_selector == 4).then_some(contract)
        })
        .expect("an authored story finale");
    shell
        .career
        .as_mut()
        .unwrap()
        .deployment
        .depart(story.definition.clone())
        .unwrap();
    shell.contract = Some(story);
    shell.career.as_mut().unwrap().deployment.result = Some(true);
    shell.continue_from_debrief(&source);
    assert_eq!(shell.cinematic(), Some(Cinematic::StoryComplete));
    shell.finish_cinematic();
    assert!(matches!(
        shell.finish_story(true, &source),
        Effect::Saved(_)
    ));
    assert_eq!(shell.cinematic(), Some(Cinematic::Credits));
    shell.finish_cinematic();
    let offer = shell
        .contract
        .as_ref()
        .unwrap()
        .offers
        .iter()
        .position(|o| o.launchable)
        .unwrap();
    shell.select_offer(offer);
    shell.accept_offer(&source);
    assert!(matches!(shell.depart(&source), Effect::Saved(_)));
    shell.finish_takeoff();
    assert!(matches!(shell.launch(), Effect::Launch(_)));
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn refit_kits_purchase_assign_commit_and_reload_through_the_shell() {
    use mercs_campaign::career::ItemClass;
    use mercs_campaign::{
        lab,
        progression::{self, ResourceSource},
    };
    let source = archive();
    let mut shell = Shell::new(scratch_store("refit"));
    shell.new_career();
    shell.form.unit_name = "Refit walk".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&source);
    shell.finish_cinematic();
    // Use an authored later contract's actual offers; reaching that point in
    // the story is covered by the separate campaign walk.
    let names = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD")
        .unwrap()
        .symbols;
    let (name, definition) = names
        .iter()
        .find_map(|s| {
            let d = source.definition(&s.name)?;
            ([3, 4, 7, 8]
                .iter()
                .all(|a| d.equipment_for_sale.iter().any(|i| i.refit_action == *a)))
            .then_some((s.name.clone(), d))
        })
        .expect("a real contract with all four refit kits");
    shell.contract = Some(
        progression::contract_from_definition(&name, &definition, &source)
            .unwrap()
            .0,
    );
    shell.career.as_mut().unwrap().balance = 20_000_000;
    shell.select_tab(Tab::Store);
    assert_eq!(shell.screen, Screen::Store);
    let offer = shell
        .store_view()
        .offered
        .into_iter()
        .find(|r| r.key.item.class == ItemClass::Equipment && r.key.item.catalog_index == 8)
        .unwrap();
    shell.career.as_mut().unwrap().balance = offer.value - 1;
    let before = shell.career.as_ref().unwrap().clone();
    shell.transact_stock(mercs_shell::shell::StockAction::Buy, &offer.key);
    assert_eq!(shell.career.as_ref().unwrap(), &before);
    shell.career.as_mut().unwrap().balance = 20_000_000;
    shell.transact_stock(mercs_shell::shell::StockAction::Buy, &offer.key);
    assert_eq!(
        shell.career.as_ref().unwrap().balance,
        20_000_000 - offer.value
    );
    shell.select_tab(Tab::MechLab);
    let purchased = shell.career.as_ref().unwrap().clone();
    // Before distributing the kit, the two sides have space. Undo must
    // leave the owned design and the kit untouched.
    shell.lab_engine_type(true);
    assert!(shell.mechlab_view(&source).alternate_engine);
    shell.discard_mechlab();
    assert_eq!(shell.career.as_ref().unwrap(), &purchased);
    shell.select_tab(Tab::MechLab);
    let kit = purchased
        .inventory
        .iter()
        .position(|i| i.class == ItemClass::Equipment && i.catalog_index == 8)
        .unwrap();
    // The kit reserves its fourteen slots in the one edit (ADR 0295):
    // nothing to assign by hand; discarding the work keeps the kit.
    shell.lab_place(kit, 0);
    let view = shell.mechlab_view(&source);
    assert!(view.distribution.is_none(), "{:?}", shell.notice);
    assert_eq!(
        view.sections
            .iter()
            .flat_map(|s| &s.criticals)
            .filter(|c| c.reserved && c.code == 9000)
            .count(),
        14
    );
    assert!(!shell.can_save());
    shell.discard_mechlab();
    assert_eq!(
        shell.career.as_ref().unwrap(),
        &purchased,
        "discarding the fitted kit keeps the purchased kit"
    );
    shell.select_tab(Tab::MechLab);
    shell.lab_place(kit, 0);
    let another = shell.mechlab_view(&source).refit_offers[0].index;
    shell.buy_lab_refit(another);
    assert_eq!(shell.career.as_ref().unwrap(), &purchased);
    shell.select_tab(Tab::Hangar);
    assert_eq!(shell.screen, Screen::MechLab);
    let view = shell.mechlab_view(&source);
    assert!(view.accept_refusal.is_none(), "{:?}", view.accept_refusal);
    assert!(view.consumed < lab::consumed_tonnage(&purchased.hangar[0].config, 1));
    let cost = view.charge;
    shell.accept_mechlab();
    assert_eq!(shell.screen, Screen::Bridge);
    assert_eq!(
        shell.career.as_ref().unwrap().balance,
        purchased.balance - cost
    );
    assert!(
        !shell
            .career
            .as_ref()
            .unwrap()
            .inventory
            .iter()
            .any(|i| i.class == ItemClass::Equipment && i.catalog_index == 8)
    );
    let committed = shell.career.as_ref().unwrap().hangar[0].config.clone();
    shell.open_saves();
    shell.set_slot_name("refit-review");
    assert!(matches!(shell.save_here(), Effect::Saved(_)));
    shell.load_selected();
    assert_eq!(shell.career.as_ref().unwrap().hangar[0].config, committed);
    shell.select_tab(Tab::MechLab);
    // The kit's reserved slots make way for the XL engine (ADR 0295),
    // after saving and reopening the lab too, and keep every slot.
    assert_eq!(shell.mechlab_view(&source).engine_refusal, None);
    shell.lab_engine_type(true);
    let view = shell.mechlab_view(&source);
    assert!(view.alternate_engine, "{:?}", shell.notice);
    assert_eq!(
        view.sections
            .iter()
            .flat_map(|s| &s.criticals)
            .filter(|c| c.reserved && c.code == 9000)
            .count(),
        14
    );
    shell.discard_mechlab();
    assert_eq!(shell.career.as_ref().unwrap().hangar[0].config, committed);
    to_briefing(&mut shell, &source);
    let Effect::Launch(launch) = shell.launch() else {
        panic!("refitted Mech must launch");
    };
    assert_eq!(launch.player.mech.config, committed);
    println!(
        "shell refit walk: {name}, kit {} + fitting {cost}, 14 reserved, XL fits after reload",
        offer.value
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_customised_mech_leaves_the_lab_launches_saves_and_sells_at_its_live_value() {
    use mercs_campaign::lab::{self, ArmourSide};
    let source = archive();
    let store = scratch_store("mechlab");
    let mut shell = Shell::new(store);
    shell.new_career();
    shell.form.unit_name = "Lab walk".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&source);
    shell.finish_cinematic();
    let original = shell.career.as_ref().unwrap().clone();
    shell.select_tab(Tab::MechLab);
    assert_eq!(shell.screen, Screen::MechLab);
    let view = shell.mechlab_view(&source);
    assert_eq!(view.sections[1].name, "Left torso");
    assert_eq!(view.sections[2].name, "Centre torso");
    shell.lab_armour(0, ArmourSide::Front, -1);
    assert!(shell.mechlab_view(&source).pending);
    assert_eq!(
        shell.career.as_ref().unwrap(),
        &original,
        "a working edit must not touch the career"
    );
    assert!(!shell.can_save());
    shell.select_tab(Tab::Hangar);
    assert_eq!(
        shell.screen,
        Screen::MechLab,
        "navigation must not drop the draft"
    );
    shell.discard_mechlab();
    assert_eq!(shell.career.as_ref().unwrap(), &original);

    // The real configuration must reach both vetoes, with the draft retained.
    shell.select_tab(Tab::MechLab);
    shell.lab_armour(0, ArmourSide::Front, -1);
    shell.career.as_mut().unwrap().balance = 624;
    shell.accept_mechlab();
    assert_eq!(shell.screen, Screen::MechLab);
    assert!(matches!(
        shell.mechlab_view(&source).accept,
        lab::Accept::Unaffordable { cost: 625 }
    ));
    assert_eq!(shell.career.as_ref().unwrap().hangar[0], original.hangar[0]);
    shell.career.as_mut().unwrap().balance = original.balance;
    let movement = shell.mechlab_view(&source).movement;
    shell.lab_movement(movement + 1);
    assert!(
        shell.mechlab_view(&source).remaining < 0,
        "the authored loadout must actually cross its capacity"
    );
    shell.accept_mechlab();
    assert_eq!(shell.screen, Screen::MechLab);
    assert_eq!(shell.mechlab_view(&source).accept, lab::Accept::OverTonnage);
    assert_eq!(shell.career.as_ref().unwrap(), &original);
    shell.discard_mechlab();

    shell.select_tab(Tab::MechLab);
    shell.lab_armour(0, ArmourSide::Front, -1);
    let view = shell.mechlab_view(&source);
    assert_eq!(view.charge, 625);
    let value_before = view.focus.as_ref().unwrap().value;
    shell.accept_mechlab();
    assert_eq!(shell.screen, Screen::Bridge, "{:?}", shell.notice);
    let accepted = shell.career.as_ref().unwrap().hangar[0].clone();
    assert!(!accepted.pending_change);
    assert_eq!(
        accepted.config.pieces[0].armor,
        original.hangar[0].config.pieces[0].armor - 1
    );
    assert_eq!(
        shell.career.as_ref().unwrap().balance,
        original.balance - 625
    );
    shell.select_tab(Tab::Contracts);
    let View::Contracts(board) = shell.view(&source) else {
        panic!("contracts")
    };
    shell.select_offer(
        board
            .offers
            .iter()
            .position(|o| !o.random && o.launchable)
            .unwrap(),
    );
    to_briefing(&mut shell, &source);
    let Effect::Launch(launch) = shell.launch() else {
        panic!("{:?}", shell.notice)
    };
    assert_eq!(
        launch.player.mech.config, accepted.config,
        "the launch must carry the accepted config"
    );
    shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        recovery: Vec::new(),
        result: success(3),
        handoff: CareerHandoff {
            status: 1,
            kills_first: 0,
            kills_second: 0,
        },
        damage: Vec::new(),
    });
    shell.continue_from_debrief(&source);
    shell.finish_cinematic();
    assert!(shell.can_save());
    shell.open_saves();
    shell.load_selected();
    assert_eq!(
        shell.career.as_ref().unwrap().hangar[0].config,
        accepted.config
    );
    while shell.deployed() {
        to_briefing(&mut shell, &source);
        assert!(matches!(shell.launch(), Effect::Launch(_)));
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result: success(3),
            handoff: CareerHandoff {
                status: 1,
                kills_first: 0,
                kills_second: 0,
            },
            damage: Vec::new(),
        });
        shell.continue_from_debrief(&source);
        shell.finish_cinematic();
        assert!(!shell.career.as_ref().unwrap().terminated);
    }
    shell.select_tab(Tab::Hangar);
    shell.select_mech(0);
    let View::Hangar(view) = shell.view(&source) else {
        panic!("hangar")
    };
    assert_eq!(view.selected.as_ref().unwrap().mech.value, value_before);
    let before = shell.career.as_ref().unwrap().balance;
    let year = shell.contract.as_ref().unwrap().campaign_year;
    let credit = (lab::bay_price(&accepted, year) as f32 * lab::SALE_FACTOR) as i32;
    assert_eq!(view.price, credit);
    shell.sell_mech(accepted.identity.unwrap());
    assert_eq!(shell.career.as_ref().unwrap().balance, before + credit);
    // What is left came with the contracts won on the way (ADR 0326).
    assert!(
        !shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .any(|mech| mech.identity == accepted.identity)
    );
}

fn scratch_store(name: &str) -> SaveStore {
    let root = std::env::temp_dir().join(format!("mercs-shell-walk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    SaveStore::new(root)
}

fn success(objectives: usize) -> MissionResult {
    MissionResult {
        tag: *b"MRES",
        outcome_code: OUTCOME_SUCCESS,
        unknown_08: -1,
        unknown_0c: -1,
        objectives: (0..objectives)
            .map(|i| ObjectiveResult {
                succeeded: true,
                kind: 1,
                unknown_08: -1,
                elapsed_seconds: 60 * (i as i32 + 1),
                mandatory: i == 0,
                description: format!("Objective {}", i + 1),
            })
            .collect(),
    }
}

/// Line 1: a new career in the career mode, named, with the first
/// definition's award as its balance; line 2: the first contract's offers
/// and one accepted; line 3: a briefing that names the scene; line 4: a
/// launch value with the player in an owned Mech; line 6: a debrief with
/// the settlement; line 7: the next definition by the success flag; line 8:
/// a save and a load that resumes; line 9: the ruleset recorded; line 10:
/// a terminal state.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_career_runs_through_every_screen_headless() {
    let source = archive();
    let store = scratch_store("career");
    let mut shell = Shell::new(store.clone());
    assert_eq!(shell.screen, Screen::Title);

    // Line 1.
    shell.new_career();
    assert_eq!(shell.screen, Screen::NewCareer);
    shell.form.unit_name = "Grey Wolves".into();
    shell.form.player_name = "Kell".into();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.preset = Preset::Classic;
    let effect = shell.found_company(&source);
    assert_eq!(
        shell.cinematic(),
        Some(mercs_shell::shell::Cinematic::Arrival)
    );
    shell.finish_cinematic();
    assert!(
        matches!(effect, Effect::Saved(_)),
        "{effect:?} {:?}",
        shell.take_notice()
    );
    assert_eq!(shell.screen, Screen::Bridge);
    let career = shell.career.as_ref().unwrap();
    assert_eq!(career.balance, 1_000_000);
    assert_eq!(career.unit_name, "Grey Wolves");
    assert_eq!(shell.ruleset.rules.preset(), Preset::Classic);
    assert!(
        career.player().unwrap().assigned_mech.is_some(),
        "the commander sits in the starting Mech"
    );
    let View::Bridge(bridge) = shell.view(&source) else {
        panic!("the bridge view");
    };
    assert_eq!(bridge.mechs.len(), 1);
    assert!(bridge.board_open);
    assert!(bridge.attention.iter().any(|a| a.tab == Tab::Contracts));
    println!(
        "bridge: {} attention lines, {:?}",
        bridge.attention.len(),
        bridge.latest.map(|l| l.headline)
    );

    // The news page carries the first definition's text.
    shell.select_tab(Tab::MercNet);
    let View::MercNet(news) = shell.view(&source) else {
        panic!("the news view");
    };
    assert_eq!(news.dispatches.len(), 1);
    assert_eq!(
        news.unread, 0,
        "opening the page reads the selected dispatch"
    );

    // Line 2.
    shell.select_tab(Tab::Contracts);
    let View::Contracts(board) = shell.view(&source) else {
        panic!("the contracts view");
    };
    assert!(board.board_open);
    assert_eq!(board.offers.len(), 3);
    assert_eq!(board.offers.iter().filter(|o| !o.launchable).count(), 1);
    let random = board.offers.iter().position(|o| o.random).unwrap();
    shell.select_offer(random);
    to_briefing(&mut shell, &source);
    assert!(shell.take_notice().unwrap().contains("Random"));
    let story = board.offers.iter().position(|o| !o.random).unwrap();
    shell.select_offer(story);
    to_briefing(&mut shell, &source);
    assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
    let first_contract = shell.contract.as_ref().unwrap().definition.clone();
    assert_eq!(first_contract, board.offers[story].definition);

    // Line 3.
    let View::Briefing(briefing) = shell.view(&source) else {
        panic!("the briefing view");
    };
    assert!(source.has_scene(&briefing.detail.scenario));
    assert!(briefing.can_launch, "{:?}", briefing.refusal);
    assert_eq!(briefing.lance.len(), 1, "the commander alone");

    // Line 4.
    let Effect::Launch(launch) = shell.launch() else {
        panic!("a launch: {:?}", shell.take_notice());
    };
    assert_eq!(launch.scene, briefing.detail.scenario);
    assert_eq!(launch.ruleset.rules.preset(), Preset::Classic);
    assert_eq!(shell.screen, Screen::Mission);
    assert!(!shell.can_save(), "no save with a result pending");

    // Line 5 is flown by the client. Line 6: the return, damaged.
    let identity = launch.player.mech.identity.unwrap();
    // Half of everything authored: the deficiency sum has no absolute
    // value, so damage must stay below the authored figures to count.
    let mut sections = [SectionReport::default(); 8];
    for (section, piece) in sections.iter_mut().zip(&launch.player.mech.config.pieces) {
        *section = SectionReport {
            front_armor: piece.armor / 2,
            rear_armor: piece.rear_armor / 2,
            internal: piece.internal / 2,
        };
    }
    let effect = shell.mission_returned(MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        recovery: Vec::new(),
        result: success(3),
        handoff: CareerHandoff {
            status: 1,
            kills_first: 2,
            kills_second: 1,
        },
        damage: vec![MechDamage {
            grouping: None,
            configuration: None,
            identity,
            sections,
        }],
    });
    assert!(
        matches!(effect, Effect::Saved(_)),
        "the settlement autosaves: {effect:?}"
    );
    assert_eq!(shell.screen, Screen::Debrief);
    let View::Debrief(debrief) = shell.view(&source) else {
        panic!("the debrief view");
    };
    let record = debrief.record.unwrap();
    assert!(record.success);
    assert_eq!(record.objectives.len(), 3);
    assert_eq!(record.settlement.confirmed_kills, 3);
    assert!(record.settlement.applied);
    assert_eq!(debrief.balance, record.settlement.balance_after);
    println!(
        "debrief {}: pay {} expenses {} balance {} -> {}, salvage {}",
        record.definition,
        record.settlement.gross_payment,
        record.settlement.expenses,
        record.settlement.balance_before,
        record.settlement.balance_after,
        record.salvage_allowed
    );

    // Line 7.
    shell.continue_from_debrief(&source);
    shell.finish_cinematic();
    assert!(
        matches!(shell.screen, Screen::Bridge | Screen::Contracts),
        "{:?} {:?}",
        shell.screen,
        shell.notice
    );
    let second_contract = shell.contract.as_ref().unwrap().definition.clone();
    assert_ne!(second_contract, first_contract);
    assert_eq!(
        shell.dispatches().len(),
        3,
        "CAMP, the first contract, the second"
    );

    // The repair screen sees the damage and repairs it at a cost.
    shell.select_tab(Tab::Repair);
    let View::Repair(repair) = shell.view(&source) else {
        panic!("the repair view");
    };
    assert!(repair.mechs[0].damaged);
    let cost = repair.mechs[0].repair_cost;
    assert!(cost > 0);
    let before = shell.career.as_ref().unwrap().balance;
    shell.select_mech(0);
    shell.repair_selected(&source);
    assert!(
        shell
            .take_notice()
            .is_some_and(|n| n.starts_with("Repairs complete:"))
    );
    assert_eq!(shell.career.as_ref().unwrap().balance, before - cost);
    let View::Repair(repaired) = shell.view(&source) else {
        panic!("the repair view");
    };
    assert!(!repaired.mechs[0].damaged);

    // The roster: the offered people can be hired and seated.
    shell.select_tab(Tab::Personnel);
    let View::Personnel(roster) = shell.view(&source) else {
        panic!("the personnel view");
    };
    println!(
        "roster: {} crew, {} offered crew, {} offered support",
        roster.crew.len(),
        roster.offered_crew.len(),
        roster.offered_support.len()
    );
    if !roster.offered_crew.is_empty() {
        shell.hire_crew(0);
        assert_eq!(shell.take_notice(), None);
        assert_eq!(
            shell.career.as_ref().unwrap().crew.len(),
            roster.crew.len() + 1
        );
    }

    // Line 8: a save, then a fresh shell loads it and stands where it stood.
    shell.set_slot_name("walk slot");
    let Effect::Saved(path) = shell.save_here() else {
        panic!("a save: {:?}", shell.take_notice());
    };
    assert!(path.exists());
    let mut resumed = Shell::new(store.clone());
    resumed.open_saves();
    let View::SaveLoad(slots) = resumed.view(&source) else {
        panic!("the slots view");
    };
    assert!(slots.slots.iter().any(|s| s.slot == "walk_slot"));
    if !slots.slots.iter().any(|s| s.slot == "autosave") {
        let names: Vec<String> = std::fs::read_dir(store.root())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        panic!(
            "no autosave among {:?}; loading it says {:?}",
            names,
            store.load("autosave").err().map(|e| e.to_string())
        );
    }
    let at = slots
        .slots
        .iter()
        .position(|s| s.slot == "walk_slot")
        .unwrap();
    resumed.select_slot(at);
    let Effect::Loaded(_) = resumed.load_selected() else {
        panic!("a load: {:?}", resumed.take_notice());
    };
    assert_eq!(resumed.screen, Screen::Bridge);
    assert_eq!(resumed.career, shell.career);
    assert_eq!(resumed.contract, shell.contract);
    // Line 9.
    assert_eq!(resumed.ruleset, shell.ruleset);
    assert_eq!(resumed.ruleset.rules.preset(), Preset::Classic);

    // Line 10: follow success edges to the last contract, whose failure
    // edge is DEATH, and fail it: that is how the original posts the
    // ending, milestone 2's walk found, since success on the last story
    // contract opens free play.
    let mut hops = 0;
    let mut path = vec![second_contract.clone()];
    loop {
        if shell.contract.as_ref().is_some_and(|c| c.board_open) && !shell.deployed() {
            shell.select_tab(Tab::Contracts);
            let View::Contracts(board) = shell.view(&source) else {
                panic!("the contracts view");
            };
            let story = board
                .offers
                .iter()
                .position(|o| !o.random)
                .expect("a story offer");
            shell.select_offer(story);
            to_briefing(&mut shell, &source);
        } else {
            shell.select_tab(Tab::Contracts);
            to_briefing(&mut shell, &source);
        }
        assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
        let last = shell
            .contract
            .as_ref()
            .unwrap()
            .failure_successors
            .first()
            .is_some_and(|n| n.eq_ignore_ascii_case("DEATH"));
        let Effect::Launch(launch) = shell.launch() else {
            panic!("a launch: {:?}", shell.take_notice());
        };
        let identity = launch.player.mech.identity.unwrap();
        let mut result = success(1);
        if last {
            result.outcome_code = 0;
        }
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result,
            handoff: CareerHandoff {
                status: 1,
                kills_first: 0,
                kills_second: 0,
            },
            damage: vec![MechDamage {
                grouping: None,
                configuration: None,
                identity,
                sections: [SectionReport::default(); 8],
            }],
        });
        assert_eq!(shell.screen, Screen::Debrief);
        shell.continue_from_debrief(&source);
        shell.finish_cinematic();
        hops += 1;
        if last {
            assert_eq!(shell.screen, Screen::Ending, "{:?}", shell.notice);
            break;
        }
        path.push(shell.contract.as_ref().unwrap().definition.clone());
        assert!(
            hops < 60,
            "the story does not reach DEATH: {}",
            path.join(" > ")
        );
    }
    println!("the story: {}", path.join(" > "));
    let View::Ending(ending) = shell.view(&source) else {
        panic!("the ending view");
    };
    println!(
        "ending after {hops} contracts: net worth {} against {}, {}",
        ending.net_worth, ending.threshold, ending.resource
    );
    assert!(shell.career.as_ref().unwrap().terminated);
    assert!(matches!(ending.resource, "mrich" | "mpoorw"));
    let _ = std::fs::remove_dir_all(store.root());
}

/// The linear Mercenary mode: no balance, the bulk hire, the fixed
/// contract, and its own ending.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_linear_mode_starts_with_its_bulk_hire_and_no_money() {
    let source = archive();
    let store = scratch_store("linear");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.unit_name = "Novice".into();
    shell.form.player_name = "Pilot".into();
    shell.form.mode = Mode::Mercenary;
    let effect = shell.found_company(&source);
    assert!(
        matches!(effect, Effect::Saved(_)),
        "{effect:?} {:?}",
        shell.take_notice()
    );
    let career = shell.career.as_ref().unwrap();
    assert_eq!(career.balance, 0);
    println!(
        "novice: {} crew after the bulk hire, {} Mechs, board open {}",
        career.crew.len(),
        career.hangar.len(),
        shell.contract.as_ref().unwrap().board_open
    );
    let bar = shell.top_bar();
    assert!(!bar.shows_balance);
    let hangar = bar.tabs.iter().find(|t| t.tab == Tab::Hangar).unwrap();
    assert!(matches!(
        hangar.availability,
        mercs_shell::shell::Availability::Locked(_)
    ));
    let _ = std::fs::remove_dir_all(store.root());
}

fn to_briefing(shell: &mut Shell, source: &Archive) {
    if shell.contract_to_choose() {
        shell.select_offer(0);
    }
    shell.accept_offer(source);
    if shell.screen == Screen::Departure {
        assert!(
            matches!(shell.depart(source), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );
        shell.finish_takeoff();
        shell.accept_offer(source);
    }
}

/// **Instant Action's setup page** (ADR 0274, lane wr12-iapage): the record
/// a set of presses builds, LAUNCH handing that record's launch to the
/// mission, a refusal kept on the page, and BACK to the title with the
/// record kept. Needs `MW2SHELL.DLL` beside the archive.
#[test]
#[ignore = "needs an original MW2.PRJ with MW2SHELL.DLL beside it; set MERCS_PRJ"]
fn the_instant_action_setup_page_builds_launches_and_goes_back() {
    use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
    use mercs_campaign::ruleset::Difficulty;
    use mercs_shell::instant_action::{
        DEFAULT_MECH, Point, opens_page_for, original_difficulty_for,
    };
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let shell_dll = std::fs::read(path.with_file_name("MW2SHELL.DLL")).expect("MW2SHELL.DLL");
    let source = archive().with_random_catalog(&shell_dll).unwrap();
    let mut shell = Shell::new(scratch_store("instant-action"));
    // Unopened, the title's INSTANT ACTION is what it was.
    assert!(!shell.instant_action_open());
    assert!(matches!(shell.instant_action(), Effect::InstantAction));
    assert!(matches!(shell.launch_instant_action(&source), Effect::None));

    assert!(matches!(
        shell.open_instant_action_setup(&source, 7),
        Effect::None
    ));
    assert!(shell.instant_action_open());
    assert_eq!(shell.screen, Screen::Title);
    let page = shell.instant_action.as_mut().unwrap();
    assert_eq!(page.planets.len(), 15);
    assert!(
        (40..=62).contains(&page.roster.len()),
        "{}",
        page.roster.len()
    );
    assert!(page.roster.iter().all(|c| c.variants[0].ends_with("00std")));
    // The defaults: the Timber Wolf alone, three random enemies, the
    // parameters at the original's, the seed given.
    assert_eq!(
        page.setup(),
        Setup {
            player: vec![DEFAULT_MECH.to_owned()],
            enemy: vec![EnemyPick::Random; 3],
            mission: 0,
            difficulty: 2,
            planet: None,
            seed: 7,
        }
    );
    // The presses.
    let last = page.roster.len() - 1;
    page.cycle_chassis(1, 1); // NONE -> the first chassis
    page.cycle_chassis(2, -1); // NONE -> the last
    page.cycle_variant(2, 1);
    page.cycle_chassis(3, 1); // RANDOM -> the first chassis
    page.cycle_chassis(4, 1);
    page.cycle_chassis(4, -1); // and back to RANDOM
    assert_eq!(page.point(4), Point::Random);
    assert_eq!(page.selected, 4);
    page.set_mission(2);
    page.set_mission(9); // refused: no such type
    page.set_difficulty(3);
    page.cycle_planet(1);
    page.type_seed("12x");
    assert!(page.refusal.is_some());
    assert_eq!(page.seed, 7);
    page.type_seed("32202");
    assert!(page.refusal.is_none());
    let first = page.roster[0].variants[0].clone();
    let other = &page.roster[last].variants;
    let setup = page.setup();
    assert_eq!(
        setup,
        Setup {
            player: vec![
                DEFAULT_MECH.to_owned(),
                first.clone(),
                other[1 % other.len()].clone(),
            ],
            enemy: vec![EnemyPick::Mech(first), EnemyPick::Random, EnemyPick::Random],
            mission: 2,
            difficulty: 3,
            planet: Some(0),
            seed: 32202,
        }
    );

    // LAUNCH hands that record's launch to the mission, the enemy's pilots
    // on the page's difficulty (HARD here; the game's is MEDIUM) and the
    // shell's ruleset; the page says it. The title's button opens the page
    // by default, `MERCS_INSTANT_ACTION=bet1scn1` flying the old mission
    // and `MERCS_INSTANT_ACTION_DIFFICULTY=original` the game's difficulty.
    assert_eq!(shell.ruleset.rules.difficulty, Difficulty::Medium);
    let Effect::InstantActionMission(launch) = shell.launch_instant_action(&source) else {
        panic!(
            "no launch: {:?}",
            shell.instant_action.as_ref().unwrap().refusal
        );
    };
    let mission = instant_action::build(&setup, EnemySkill::Page, &source, shell.ruleset).unwrap();
    assert_ne!(
        mission,
        instant_action::build(&setup, EnemySkill::Game(1), &source, shell.ruleset).unwrap()
    );
    for value in [None, Some("setup"), Some(""), Some("on")] {
        assert!(opens_page_for(value), "{value:?}");
    }
    assert!(!opens_page_for(Some(" BET1SCN1 ")));
    assert!(original_difficulty_for(Some("original")));
    assert!(!original_difficulty_for(None) && !original_difficulty_for(Some("page")));
    assert_eq!(*launch, mission.launch);
    assert_eq!(launch.scene, "ran0scn1");
    let built = shell
        .instant_action
        .as_ref()
        .unwrap()
        .built
        .clone()
        .unwrap();
    assert_eq!((built.seed, built.enemy), (32202, mission.enemy));

    // A refusal stays on the page and launches nothing.
    shell.instant_action.as_mut().unwrap().type_seed("-1");
    assert!(matches!(shell.launch_instant_action(&source), Effect::None));
    assert!(shell.instant_action.as_ref().unwrap().refusal.is_some());
    shell.instant_action.as_mut().unwrap().type_seed("32202");

    // Flown, and back on the page: the seed just flown, to fly again. The
    // button of a page already open changes nothing either.
    assert!(shell.instant_action_open());
    shell.open_instant_action_setup(&source, 98);
    assert_eq!(shell.instant_action.as_ref().unwrap().setup(), setup);
    // BACK returns to the title. Opened again: a fresh seed, and every
    // other choice as it was.
    assert!(matches!(shell.back(), Effect::None));
    assert!(!shell.instant_action_open());
    assert_eq!(shell.screen, Screen::Title);
    shell.open_instant_action_setup(&source, 99);
    let page = shell.instant_action.as_ref().unwrap();
    assert_eq!(page.setup(), Setup { seed: 99, ..setup });
    assert_eq!(page.seed_text, "99");
    // ROLL alone changes the seed.
    shell.instant_action.as_mut().unwrap().roll(5);
    assert_eq!(shell.instant_action.as_ref().unwrap().setup().seed, 5);
    // NONE for the enemy's points two and three, not its first.
    let page = shell.instant_action.as_mut().unwrap();
    page.set_point(4, Point::Random);
    page.cycle_chassis(4, 1);
    assert_eq!(page.point(4), Point::Empty);
    assert_eq!(page.setup().enemy[1], EnemyPick::Empty);
    page.set_point(3, Point::Empty);
    assert_ne!(page.point(3), Point::Empty);
    // **Classic's page** (the owner, checklist 10 E5, "Classic too"): the
    // same page, the shell's preset set to Classic (Options), launches the
    // same record under Classic's ruleset.
    shell.set_rules_preset(Preset::Classic);
    shell.set_presentation_preset(Preset::Classic);
    let record = shell.instant_action.as_ref().unwrap().setup();
    let Effect::InstantActionMission(classic) = shell.launch_instant_action(&source) else {
        panic!("no Classic launch");
    };
    assert_eq!(classic.ruleset, shell.ruleset);
    assert_eq!(classic.ruleset.rules.preset(), Preset::Classic);
    assert_eq!(
        *classic,
        instant_action::build(&record, EnemySkill::Page, &source, shell.ruleset)
            .unwrap()
            .launch
    );
}

/// **Every market asks one price for an item of equipment**, the one
/// `catalog::market_equipment_value` holds (ADR 0336).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_market_asks_one_price_for_an_item_of_equipment() {
    use mercs_campaign::progression::ResourceSource;
    let source = archive();
    let names = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD")
        .unwrap()
        .symbols;
    let mut sold = 0;
    for definition in names.iter().filter_map(|s| source.definition(&s.name)) {
        for item in definition.equipment_for_sale {
            let wanted = mercs_campaign::catalog::market_equipment_value(item.refit_action);
            assert_eq!(wanted, Some(item.value), "{item:?}");
            sold += 1;
        }
    }
    assert!(sold > 1_000, "{sold}");
}
