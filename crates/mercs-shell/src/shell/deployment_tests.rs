use super::tests::{NoSource, bay};
use super::*;
use mercs_formats::campaign::{Definition, Header};
use std::cell::Cell;

pub(super) fn fixture() -> Shell {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut s = bay(100_000_000, 2);
    s.buy_mech(0);
    let id = s.career.as_ref().unwrap().hangar[0].identity.unwrap();
    s.assign(0, id);
    s.contract.as_mut().unwrap().definition = "ROOT".into();
    let root = std::env::temp_dir().join(format!(
        "mercs-deployment-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    // A run whose process id an earlier run had (they repeat, after a
    // reboot most of all) finds that run's folder still there; a test that
    // writes a file in the store's place then meets a directory and Windows
    // refuses it ("Access is denied"). Start from nothing.
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(&root);
    s.store = SaveStore::new(root);
    s
}
struct Source {
    reads: Cell<usize>,
}
impl ResourceSource for Source {
    fn definition(&self, name: &str) -> Option<Definition> {
        if name == "MISSING" {
            return None;
        }
        self.reads.set(self.reads.get() + 1);
        Some(Definition {
            header: Some(Header {
                campaign_type_selector: 2,
                campaign_year: 3050,
                scalar_126: 0,
                scenario: "test".into(),
                presentation_names: Default::default(),
                award_a: 500,
                award_b: 0,
                expense_period_multiplier: 1,
                objective_rates: [0; 3],
            }),
            ..Default::default()
        })
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
}
fn depart(s: &mut Shell) {
    s.accept_offer(&NoSource);
    assert_eq!(s.screen, Screen::Departure);
    assert!(
        matches!(s.depart(&NoSource), Effect::Saved(_)),
        "{:?}",
        s.notice
    );
    assert_eq!(s.screen, Screen::Takeoff);
}
#[test]
fn departure_saves_once_and_interrupted_video_resumes_committed() {
    let mut s = fixture();
    let before = s.career.clone();
    s.accept_offer(&NoSource);
    assert_eq!(s.career, before, "review does not commit");
    assert!(!s.store.path_of(AUTOSAVE).exists());
    assert!(matches!(s.depart(&NoSource), Effect::Saved(_)));
    let committed = s.career.clone();
    s.depart(&NoSource);
    s.finish_takeoff();
    s.finish_takeoff();
    assert_eq!(s.career, committed);
    assert_eq!(s.screen, Screen::Bridge);
    let file = s.store.load(AUTOSAVE).unwrap();
    let mut resumed = Shell::new(s.store.clone());
    resumed.install(file);
    resumed.screen = Screen::Bridge;
    assert!(resumed.deployed());
    resumed.accept_offer(&NoSource);
    assert_eq!(resumed.screen, Screen::Briefing);
    resumed.stand_down();
    assert!(resumed.deployed());
    assert_eq!(
        resumed.career.as_ref().unwrap().balance,
        before.unwrap().balance
    );
}
#[test]
fn failed_save_and_stale_departure_leave_port_records_untouched() {
    let mut s = fixture();
    let blocker = s.store.root().to_path_buf();
    std::fs::write(&blocker, b"not a directory").unwrap();
    let before = (s.career.clone(), s.contract.clone());
    s.accept_offer(&NoSource);
    s.depart(&NoSource);
    assert_eq!((s.career.clone(), s.contract.clone()), before);
    assert_eq!(s.screen, Screen::Departure);
    assert!(s.notice.as_ref().unwrap().contains("save failed"));
    std::fs::remove_file(blocker).unwrap();
    s.contract.as_mut().unwrap().definition = "CHANGED".into();
    s.depart(&NoSource);
    assert!(!s.deployed());
}
#[test]
fn selected_offer_does_not_replace_market_until_departure() {
    let mut s = fixture();
    let c = s.contract.as_mut().unwrap();
    c.board_open = true;
    c.offers = vec![Offer {
        generated: None,
        generation_error: None,
        definition: "NEXT".into(),
        faction: String::new(),
        random: false,
        launchable: true,
    }];
    let source = Source {
        reads: Cell::new(0),
    };
    let old = s.contract.clone();
    s.select_offer(0);
    s.accept_offer(&source);
    assert_eq!(s.contract, old);
    assert_eq!(source.reads.get(), 0);
    assert!(matches!(s.depart(&source), Effect::Saved(_)));
    assert_eq!(source.reads.get(), 1);
    s.depart(&source);
    assert_eq!(source.reads.get(), 1);
    assert_eq!(
        s.career.as_ref().unwrap().deployment.root.as_deref(),
        Some("NEXT")
    );
}
#[test]
fn stale_market_hiring_release_and_lab_events_are_atomic() {
    let mut s = fixture();
    let item = mercs_campaign::career::Item {
        class: mercs_campaign::career::ItemClass::Equipment,
        catalog_index: 8,
        value: 1,
        installed: None,
        damaged: false,
    };
    s.contract
        .as_mut()
        .unwrap()
        .offered
        .items
        .push(item.clone());
    s.career.as_mut().unwrap().inventory.push(item.clone());
    let key = StockKey { index: 0, item };
    depart(&mut s);
    s.finish_takeoff();
    s.select_tab(Tab::MechLab);
    let before = (s.career.clone(), s.contract.clone());
    for a in [StockAction::Buy, StockAction::Sell, StockAction::Repair] {
        s.transact_stock(a, &key);
    }
    s.buy_mech(0);
    s.sell_mech(1);
    s.hire_crew(0);
    s.hire_support(0);
    s.release_crew(0);
    s.release_support(0);
    s.buy_lab_refit(0);
    s.lab_armour(0, lab::ArmourSide::Front, 1);
    s.lab_armour_allowance(1);
    s.lab_movement(5);
    s.lab_engine_type(true);
    s.lab_place(0, 0);
    s.lab_remove(0, 0);
    s.lab_assign_refit(0);
    s.accept_mechlab();
    assert_eq!((s.career.clone(), s.contract.clone()), before);
    let view = s.mechlab_view(&NoSource);
    assert!(view.accept_refusal.is_some() && view.refit_offers.is_empty());
    assert!(view.inventory.iter().all(|i| !i.draggable));
    let inventory = s.store_view();
    assert!(inventory.read_only && inventory.offered.is_empty() && inventory.quotes.is_empty());
    let roster = s.personnel_view(&NoSource);
    assert!(!roster.can_hire && !roster.can_release && roster.offered_crew.is_empty());
    let hangar = s.hangar_view(&NoSource);
    assert!(!hangar.market_available && !hangar.can_sell && hangar.for_sale.is_empty());
    assert_eq!(s.tab_label(Tab::Store), "INVENTORY");
    let mech = s.career.as_ref().unwrap().hangar[0].identity.unwrap();
    s.unassign(0);
    s.assign(0, mech);
    assert_eq!(
        s.career.as_ref().unwrap().player().unwrap().assigned_mech,
        Some(mech)
    );
    assert!(s.service_refusal(Service::Repair).is_none());
    s.career.as_mut().unwrap().mode = Mode::Mercenary;
    assert!(
        s.service_refusal(Service::Customise).is_none(),
        "linear MechLab remains available"
    );
}
#[test]
fn success_and_failure_successors_preserve_deployment_until_terminal_result() {
    for success in [false, true] {
        let mut s = fixture();
        depart(&mut s);
        s.finish_takeoff();
        let identity = s.career.as_ref().unwrap().deployment.clone();
        let c = s.contract.as_mut().unwrap();
        c.campaign_type_selector = 1;
        c.success_successors = vec!["SUCCESS".into()];
        c.failure_successors = vec!["FAILURE".into()];
        c.last_mission_success = success;
        s.career.as_mut().unwrap().deployment.result = Some(success);
        let balance = s.career.as_ref().unwrap().balance;
        let source = Source {
            reads: Cell::new(0),
        };
        assert!(matches!(s.continue_from_debrief(&source), Effect::Saved(_)));
        assert!(s.deployed());
        assert_eq!(s.career.as_ref().unwrap().deployment.root, identity.root);
        assert_eq!(
            s.career.as_ref().unwrap().deployment.serial,
            identity.serial
        );
        assert_eq!(
            s.contract.as_ref().unwrap().definition,
            if success { "SUCCESS" } else { "FAILURE" }
        );
        let file = s.store.load(AUTOSAVE).unwrap();
        s.install(file);
        assert!(!s.progression_pending());
        s.career.as_mut().unwrap().deployment.result = Some(success);
        assert!(matches!(s.continue_from_debrief(&source), Effect::Saved(_)));
        assert!(!s.deployed());
        assert_eq!(s.tab_label(Tab::Bridge), "STARPORT");
        assert_eq!(
            s.career.as_ref().unwrap().balance,
            balance,
            "progression does not settle twice"
        );
        assert!(
            !s.store
                .load(AUTOSAVE)
                .unwrap()
                .career
                .deployment
                .is_deployed()
        );
    }
}
#[test]
fn failed_successor_load_preserves_pending_result_and_contract_lock() {
    let mut s = fixture();
    depart(&mut s);
    s.contract.as_mut().unwrap().success_successors = vec!["MISSING".into()];
    s.career.as_mut().unwrap().deployment.result = Some(true);
    let before = (s.career.clone(), s.contract.clone());
    s.continue_from_debrief(&NoSource);
    assert_eq!((s.career.clone(), s.contract.clone()), before);
    assert!(s.deployed() && s.progression_pending());
}

#[test]
fn settled_result_is_not_reapplied_after_reload_and_salvage_keeps_the_lock() {
    let mut s = fixture();
    depart(&mut s);
    s.finish_takeoff();
    s.contract.as_mut().unwrap().campaign_type_selector = 2;
    assert!(matches!(s.launch(), Effect::Launch(_)));
    let result = || MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![],
        },
        handoff: CareerHandoff {
            status: 1,
            kills_first: 0,
            kills_second: 0,
        },
        damage: vec![],
        recovery: vec![],
    };
    assert!(matches!(s.mission_returned(result()), Effect::Saved(_)));
    let file = s.store.load(AUTOSAVE).unwrap();
    let before = file.career.clone();
    s.install(file);
    s.screen = Screen::Bridge;
    s.mission_returned(result());
    assert_eq!(s.career.as_ref().unwrap(), &before);
    assert_eq!(s.launch(), Effect::None);
    s.career
        .as_mut()
        .unwrap()
        .pending_salvage
        .push(salvage::Recovery {
            chassis: "MISSING".into(),
            label: String::new(),
            sections: [[1; 3]; 8],
            rolls: [99; 96],
            gift: false,
            company: None,
            name: None,
        });
    s.continue_from_debrief(&NoSource);
    assert!(s.deployed() && s.progression_pending());
}

/// **The ruleset a mission launched under moves no pay and no score**
/// (the client's X1): the owner's rule is that the launch's preset drives
/// them, and a restart as the other preset carries the launch's into the
/// return; no settlement formula reads a preset today, so the same result
/// launched under Classic or Enhanced settles the same career.
#[test]
fn the_launch_ruleset_moves_no_pay_or_score() {
    let settle = |launched_under: Ruleset| {
        let mut s = fixture();
        depart(&mut s);
        s.finish_takeoff();
        s.contract.as_mut().unwrap().campaign_type_selector = 2;
        assert!(matches!(s.launch(), Effect::Launch(_)));
        let returned = MissionReturn {
            aerotech_lost: None,
            launched_under,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status: 1,
                kills_first: 2,
                kills_second: 1,
            },
            damage: vec![],
            recovery: vec![],
        };
        let before = s.career.as_ref().unwrap().balance;
        assert!(matches!(s.mission_returned(returned), Effect::Saved(_)));
        let career = s.career.clone().unwrap();
        assert_eq!(career.records.missions_flown, 1);
        (career, before)
    };
    let (enhanced, paid_from) = settle(Ruleset::ENHANCED);
    let (classic, _) = settle(Ruleset::CLASSIC);
    assert_eq!(classic.balance, enhanced.balance);
    assert_eq!(classic.records, enhanced.records);
    assert_eq!(classic.hangar, enhanced.hangar);
    assert_ne!(enhanced.balance, paid_from, "the result is paid at all");
}

/// **The salvage gate reads the scene a contract launches**, career
/// `+0x166`, not the definition's name: `BETVCAM1` flies `BET1SCN1`, whose
/// row allows salvage, and `MAS1CAM1` flies `BIG1SCN1`, a prefix allowed
/// on every mission. The gate runs in the career mode only (`+0x23BB` 1),
/// so the linear mode's `NOVICE5`, which flies the same scene, offers
/// none.
#[test]
fn the_salvage_gate_reads_the_scene_in_the_career_mode() {
    let settle = |definition: &str, scenario: &str, mode: Mode| {
        let mut s = fixture();
        depart(&mut s);
        s.finish_takeoff();
        let contract = s.contract.as_mut().unwrap();
        contract.campaign_type_selector = 2;
        contract.definition = definition.into();
        contract.scenario = scenario.into();
        assert!(matches!(s.launch(), Effect::Launch(_)));
        // The mode is read when the result settles.
        s.career.as_mut().unwrap().mode = mode;
        let wreck = |chassis: &str| salvage::Recovery {
            chassis: chassis.into(),
            label: String::new(),
            sections: [[10, 0, 5]; 8],
            rolls: [99; 96],
            gift: false,
            company: None,
            name: None,
        };
        let returned = MissionReturn {
            aerotech_lost: None,
            launched_under: Ruleset::ENHANCED,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status: 1,
                kills_first: 1,
                kills_second: 0,
            },
            damage: vec![],
            recovery: vec![wreck("tbr00")],
        };
        assert!(matches!(s.mission_returned(returned), Effect::Saved(_)));
        let pile = s.career.as_ref().unwrap().pending_salvage.len();
        (s.debrief.as_ref().unwrap().salvage_allowed, pile)
    };
    let career = Mode::MercenaryCommander;
    assert_eq!(settle("betvcam1", "bet1scn1", career), (true, 1));
    assert_eq!(settle("betwcam1", "bet2scn1", career), (false, 0));
    assert_eq!(settle("mas1cam1", "big1scn1", career), (true, 1));
    assert_eq!(settle("bet1cam1", "bet1scn1", career), (true, 1));
    assert_eq!(settle("novice5", "bet1scn1", Mode::Mercenary), (false, 0));
    // The Kodiak keys on the scene too, and only in the career mode.
    let kodiak = |definition: &str, mode: Mode| settle(definition, "out3scn1", mode).1;
    assert_eq!(kodiak("out3cam1", career), 2);
    assert_eq!(kodiak("novice32", career), 2);
    assert_eq!(kodiak("novice32", Mode::Mercenary), 0);
}

/// **A contract whose own evaluation promises salvage the original's table
/// keeps on none of its missions offers it** (ADR 0294, the owner's
/// decisions of 2026-12-19, both presets). `SIG1CAM1` declares "Salvage
/// Rights: Excellent" and flies `SIG1SCN1`; the table names no `sig`
/// mission. The promise is the audited one only: the same name with another
/// evaluation, or none, is the table's. The career mode only, as the gate
/// is; a mission the table refuses whose definition declares nothing
/// (`BETWCAM1`) is unchanged. `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1` declare
/// rights too, and the table keeps them on later missions of their
/// contracts (`MCC3`, `TRA4`), so their first missions keep the table's
/// answer.
#[test]
fn a_contract_whose_evaluation_promises_salvage_offers_it() {
    const SIG1: &str = "COMSTAR CONTRACT EVALUATION\\n\\tMaximum Pay:\\t3,000,000 C-Bills plus bounty and bonus.\\n\\tMinimum Pay:\\t\\tBounty\\n\\tSalvage Rights:\\t\\tExcellent\\n";
    let settle = |definition: &str, scenario: &str, body: &str, mode: Mode, ruleset: Ruleset| {
        let mut s = fixture();
        s.ruleset = ruleset;
        depart(&mut s);
        s.finish_takeoff();
        let contract = s.contract.as_mut().unwrap();
        contract.campaign_type_selector = 2;
        contract.definition = definition.into();
        contract.scenario = scenario.into();
        contract.body_text = body.into();
        assert!(matches!(s.launch(), Effect::Launch(_)));
        s.career.as_mut().unwrap().mode = mode;
        // The contract page's flag, read as the page draws it.
        let screen = s.screen;
        s.screen = Screen::Contracts;
        let View::Contracts(page) = s.view(&NoSource) else {
            panic!("not the contract page");
        };
        let page_salvage = page.detail.expect("the contract's page").salvage_allowed;
        s.screen = screen;
        let returned = MissionReturn {
            aerotech_lost: None,
            launched_under: ruleset,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status: 1,
                kills_first: 1,
                kills_second: 0,
            },
            damage: vec![],
            recovery: vec![salvage::Recovery {
                chassis: "tbr00".into(),
                label: String::new(),
                sections: [[10, 0, 5]; 8],
                rolls: [99; 96],
                gift: false,
                company: None,
                name: None,
            }],
        };
        assert!(matches!(s.mission_returned(returned), Effect::Saved(_)));
        let pile = s.career.as_ref().unwrap().pending_salvage.len();
        (
            page_salvage,
            s.debrief.as_ref().unwrap().salvage_allowed,
            pile,
        )
    };
    let career = Mode::MercenaryCommander;
    for (preset, ruleset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        assert_eq!(
            settle("sig1cam1", "sig1scn1", SIG1, career, ruleset),
            (true, true, 1),
            "{preset}"
        );
        // Another evaluation under the name, or none: the table's answer.
        let other = SIG1.replace("Excellent", "Good");
        assert_eq!(
            settle("sig1cam1", "sig1scn1", &other, career, ruleset),
            (false, false, 0)
        );
        assert_eq!(
            settle("sig1cam1", "sig1scn1", "", career, ruleset),
            (false, false, 0)
        );
        // The linear mode offers none.
        assert!(!settle("sig1cam1", "sig1scn1", SIG1, Mode::Mercenary, ruleset).1);
        assert_eq!(
            settle("betwcam1", "bet2scn1", "", career, ruleset),
            (false, false, 0)
        );
        // The table keeps these contracts' promises on later missions.
        let poor = SIG1.replace("Excellent", "Poor");
        for (definition, scenario) in [
            ("mcc1cam1", "mcc1scn1"),
            ("tra1cam1", "tra1scn1"),
            ("trawcam1", "tra1scn1"),
        ] {
            assert_eq!(
                settle(definition, scenario, &poor, career, ruleset),
                (false, false, 0),
                "{definition} {preset}"
            );
        }
    }
}

/// **A won mission of a contract that declares salvage rights, refused by
/// the table, says why on its debrief** (the owner's decision of
/// 2026-12-19, both presets). The reason is the audited one for the scene
/// the contract flies (`salvage::AUDITED_WITHHELD`), so a second run or a
/// failure branch on the same scene carries it too. None where salvage is
/// offered (`TRA4`, Sigurd's first mission), for a lost mission, in the
/// other mode, or where the table refuses a contract that declares nothing
/// (`MAS3CAM1` on `REC1SCN1`).
#[test]
fn a_won_mission_the_table_refuses_says_why() {
    use salvage::Withheld;
    const POOR: &str = "COMSTAR CONTRACT EVALUATION\\n\\tSalvage Rights:\\t\\tPoor\\n";
    const SIG1: &str = "COMSTAR CONTRACT EVALUATION\\n\\tSalvage Rights:\\t\\tExcellent\\n";
    let settle = |definition: &str,
                  scenario: &str,
                  body: &str,
                  success: bool,
                  mode: Mode,
                  ruleset: Ruleset| {
        let mut s = fixture();
        s.ruleset = ruleset;
        depart(&mut s);
        s.finish_takeoff();
        let contract = s.contract.as_mut().unwrap();
        contract.campaign_type_selector = 2;
        contract.definition = definition.into();
        contract.scenario = scenario.into();
        contract.body_text = body.into();
        assert!(matches!(s.launch(), Effect::Launch(_)));
        s.career.as_mut().unwrap().mode = mode;
        let returned = MissionReturn {
            aerotech_lost: None,
            launched_under: ruleset,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: if success {
                    mercs_sim::result::OUTCOME_SUCCESS
                } else {
                    0
                },
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status: 1,
                kills_first: 1,
                kills_second: 0,
            },
            damage: vec![],
            recovery: vec![],
        };
        assert!(matches!(s.mission_returned(returned), Effect::Saved(_)));
        let record = s.debrief.as_ref().unwrap();
        (record.salvage_allowed, record.salvage_withheld)
    };
    let career = Mode::MercenaryCommander;
    for ruleset in [Ruleset::CLASSIC, Ruleset::ENHANCED] {
        let won = |definition: &str, scenario: &str, body: &str| {
            settle(definition, scenario, body, true, career, ruleset)
        };
        assert_eq!(
            won("tra1cam1", "tra1scn1", POOR),
            (false, Some(Withheld::Training))
        );
        assert_eq!(
            won("trawcam1", "tra1scn1", POOR),
            (false, Some(Withheld::Training))
        );
        assert_eq!(
            won("mcc1cam1", "mcc1scn1", POOR),
            (false, Some(Withheld::Covert))
        );
        // Later missions and other branches, by their scene.
        assert_eq!(
            won("traxcam1", "tra2scn1", ""),
            (false, Some(Withheld::Training))
        );
        assert_eq!(
            won("sig5cam1", "sig2scn1", ""),
            (false, Some(Withheld::Escape))
        );
        assert_eq!(
            won("iva5cam1", "iva3scn1", ""),
            (false, Some(Withheld::Withdrew))
        );
        assert_eq!(
            won("iva4cam1", "iva4scn1", ""),
            (false, Some(Withheld::Raid))
        );
        // Offered: no reason.
        assert_eq!(won("tra4cam1", "tra4scn1", ""), (true, None));
        assert_eq!(won("sig1cam1", "sig1scn1", SIG1), (true, None));
        // Refused for a contract that declares nothing: no reason.
        assert_eq!(won("mas3cam1", "rec1scn1", ""), (false, None));
        // Lost, or the other mode: no reason.
        assert_eq!(
            settle("tra1cam1", "tra1scn1", POOR, false, career, ruleset),
            (false, None)
        );
        assert_eq!(
            settle("tra1cam1", "tra1scn1", POOR, true, Mode::Mercenary, ruleset),
            (false, None)
        );
    }
    // The line each reason shows, from the one table.
    assert_eq!(
        Withheld::Training.line(),
        "Salvage: none. Nothing is recovered from a training exercise."
    );
}

#[test]
fn ending_and_linear_reset_do_not_open_commander_markets() {
    let mut s = fixture();
    depart(&mut s);
    s.contract.as_mut().unwrap().failure_successors = vec![progression::DEATH.into()];
    s.career.as_mut().unwrap().deployment.result = Some(false);
    assert!(matches!(
        s.continue_from_debrief(&NoSource),
        Effect::Saved(_)
    ));
    assert_eq!(s.screen, Screen::Ending);
    assert!(s.career.as_ref().unwrap().terminated);
    s.open_saves();
    assert!(matches!(s.load_selected(), Effect::Loaded(_)));
    assert_eq!(s.screen, Screen::Ending);
    assert_eq!(s.launch(), Effect::None);
    // The linear reset keeps what the lab committed (`+0x994`), not what
    // flew: both Mechs launched, one of them committed.
    let mut s = fixture();
    depart(&mut s);
    s.career.as_mut().unwrap().mode = Mode::Mercenary;
    s.contract.as_mut().unwrap().campaign_type_selector = 2;
    s.contract.as_mut().unwrap().success_successors = vec!["NEXT".into()];
    let c = s.career.as_mut().unwrap();
    c.deployment.result = Some(true);
    c.hangar[0].lab_committed = true;
    let committed = c.hangar[0].identity;
    let mut flown = c.hangar[0].clone();
    flown.identity = Some(c.allocate_identity());
    flown.assigned_crew = None;
    flown.lab_committed = false;
    c.hangar.push(flown);
    c.deployment.launched = c.hangar.iter().filter_map(|m| m.identity).collect();
    let file = SaveFile::new(c.clone(), s.ruleset, s.contract.clone());
    s.install(file);
    let source = Source {
        reads: Cell::new(0),
    };
    assert!(matches!(s.continue_from_debrief(&source), Effect::Saved(_)));
    assert!(s.deployed());
    let career = s.career.as_ref().unwrap();
    assert_eq!(career.hangar.len(), 1);
    assert_eq!(career.hangar[0].identity, committed);
    assert_eq!(career.player().unwrap().assigned_mech, None);
    assert_eq!(s.contract.as_ref().unwrap().definition, "NEXT");
}

/// A linear departure is the dropship's `C016`: it loads the first success
/// successor rather than the held definition, and issues that definition's
/// lists, replacing every Mech the lab has not committed.
#[test]
fn a_linear_departure_loads_the_successor_and_issues_it() {
    let mut s = fixture();
    let c = s.career.as_mut().unwrap();
    c.mode = Mode::Mercenary;
    let dropped = c.hangar[0].identity;
    let contract = s.contract.as_mut().unwrap();
    contract.definition = "NOVICE".into();
    contract.board_open = false;
    contract.last_mission_success = true;
    contract.success_successors = vec!["Novice1".into()];
    let source = Source {
        reads: Cell::new(0),
    };
    s.accept_offer(&source);
    assert_eq!(s.screen, Screen::Departure);
    assert_eq!(s.departure_view(&source).definition, "Novice1");
    // The review reads the definition for its terms (item 25); the
    // departure itself loads it once.
    let reviewed = source.reads.get();
    assert!(
        matches!(s.depart(&source), Effect::Saved(_)),
        "{:?}",
        s.notice
    );
    assert_eq!(source.reads.get() - reviewed, 1);
    let career = s.career.as_ref().unwrap();
    assert_eq!(s.contract.as_ref().unwrap().definition, "Novice1");
    assert!(s.contract.as_ref().unwrap().last_mission_success);
    assert!(career.hangar.iter().all(|m| m.identity != dropped));
    assert_eq!(career.player().unwrap().assigned_mech, None);
    assert_eq!(career.deployment.root.as_deref(), Some("Novice1"));

    // With nothing to load, the linear mode refuses rather than flying the
    // held definition.
    let mut s = fixture();
    s.career.as_mut().unwrap().mode = Mode::Mercenary;
    s.contract.as_mut().unwrap().success_successors.clear();
    s.contract.as_mut().unwrap().last_mission_success = true;
    s.accept_offer(&source);
    assert_ne!(s.screen, Screen::Departure);
    assert!(s.notice.is_some());
}

#[test]
fn saved_random_offer_survives_departure_failure_reload_and_launch() {
    let mut s = fixture();
    let generated = mercs_campaign::random_contract::Generated {
        seed: 123,
        year: 3048,
        faction: "TEST".into(),
        briefing: "Synthetic mission".into(),
        resources: std::collections::BTreeMap::from([(
            "ran1scn1".into(),
            vec![b'B', b'W', b'D', 0, 12, 0, 0, 0, 0, 0, 0, 0],
        )]),
    };
    let c = s.contract.as_mut().unwrap();
    c.board_open = true;
    c.offers = vec![Offer {
        definition: "RAN1CAM1".into(),
        faction: "TEST".into(),
        random: true,
        launchable: true,
        generated: Some(generated.clone()),
        generation_error: None,
    }];
    let mut other = c.offers[0].clone();
    other.generated.as_mut().unwrap().seed = 456;
    c.offers.push(other);
    let source = Source {
        reads: Cell::new(0),
    };
    let bytes = mercs_campaign::save::encode(&SaveFile::new(
        s.career.clone().unwrap(),
        s.ruleset,
        s.contract.clone(),
    ));
    let saved = mercs_campaign::save::decode(&bytes).unwrap();
    assert_eq!(saved.contract, s.contract);
    s.install(saved);
    s.select_offer(0);
    s.accept_offer(&source);
    // Same definition name, different reviewed generated mission.
    s.select_offer(1);
    s.depart(&source);
    assert!(!s.deployed());
    assert!(s.notice.as_ref().unwrap().contains("changed"));
    s.select_offer(0);
    let blocker = s.store.root().to_path_buf();
    std::fs::write(&blocker, b"blocked").unwrap();
    let before = (s.career.clone(), s.contract.clone());
    s.depart(&source);
    assert_eq!((s.career.clone(), s.contract.clone()), before);
    std::fs::remove_file(blocker).unwrap();
    assert!(
        matches!(s.depart(&source), Effect::Saved(_)),
        "{:?}",
        s.notice
    );
    assert_eq!(
        s.contract.as_ref().unwrap().generated,
        Some(generated.clone())
    );
    assert_eq!(s.contract.as_ref().unwrap().campaign_year, 3048);
    assert_eq!(s.contract.as_ref().unwrap().award_a, 500);
    let file = s.store.load(AUTOSAVE).unwrap();
    s.install(file);
    s.accept_offer(&source);
    let View::Briefing(view) = s.view(&source) else {
        panic!("briefing")
    };
    assert_eq!(view.orders.as_deref(), Some("Synthetic mission"));
    let Effect::Launch(launch) = s.launch() else {
        panic!("{:?}", s.notice)
    };
    assert_eq!(launch.generated, Some(generated));
    assert_eq!(launch.scene, "ran1scn1");
}

/// The briefing's two pages: the orders first, the journal on the toggle,
/// the names filled in, and the orders again on the next briefing.
#[test]
fn the_briefing_carries_its_orders_and_its_journal() {
    struct Briefed;
    impl ResourceSource for Briefed {
        fn briefing_orders(&self, _: &str) -> Option<String> {
            Some(
                concat!(
                    r"\cTO \m DROPSHIP\nTarget:\t\tGOTO NAV ALPHA\n\s\n",
                    r"\cMechWarrior's Campaign Journal\n\tMay 3, 3045\n\tSigned, \p.\n"
                )
                .into(),
            )
        }
        fn definition(&self, name: &str) -> Option<Definition> {
            Source {
                reads: Cell::new(0),
            }
            .definition(name)
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }
    let mut s = fixture();
    depart(&mut s);
    s.finish_takeoff();
    s.accept_offer(&Briefed);
    assert_eq!(s.screen, Screen::Briefing);
    let company = s.career.as_ref().unwrap().unit_name.clone();
    let player = s.career.as_ref().unwrap().player().unwrap().name.clone();
    let View::Briefing(view) = s.view(&Briefed) else {
        panic!("briefing")
    };
    assert!(!view.journal_open);
    assert_eq!(
        view.orders_page,
        vec![
            Block::Heading(format!("TO {company} DROPSHIP")),
            Block::Objective {
                kind: ObjectiveKind::Target,
                text: "GOTO NAV ALPHA".into()
            },
        ]
    );
    assert_eq!(
        view.journal.as_deref().unwrap()[2],
        Block::Paragraph(format!("Signed, {player}."))
    );
    s.briefing_page(true);
    let View::Briefing(view) = s.view(&Briefed) else {
        panic!("briefing")
    };
    assert!(view.journal_open);
    s.stand_down();
    s.accept_offer(&Briefed);
    let View::Briefing(view) = s.view(&Briefed) else {
        panic!("briefing")
    };
    assert!(!view.journal_open, "a briefing opens on its orders");
}
