//! Item 20: leaving salvage is confirmed, the confirmation can be backed
//! out of with the draft untouched, and the recovery is saved before it
//! replaces the live career.
use super::deployment_tests::fixture;
use super::*;
use mercs_campaign::calendar::{Calendar, Date};
use mercs_campaign::career::{Item, ItemClass};
use mercs_campaign::salvage::{Recovery, SalvageCategory};
use mercs_formats::mek::{MekAmmunition, MekPiece, MekWeapon};

/// Every wreck is the same Mech: a laser in two cells, its ammunition, a
/// heat sink and a jump jet, all in one arm.
pub(super) struct Wrecks;
impl ResourceSource for Wrecks {
    fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
        None
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        let mut pieces = vec![
            MekPiece {
                armor: 10,
                rear_armor: 0,
                internal: 5,
                critical_slots: [0; 12],
                critical_slot_count: 12,
                location_metadata: 3
            };
            8
        ];
        pieces[4].critical_slots[..5].copy_from_slice(&[2101, 2101, 12101, 8001, 8501]);
        Some(MekConfig {
            tonnage: 50,
            movement: 5,
            jump: 1,
            base_cooling: 11,
            weapon_count: 1,
            ammunition_count: 1,
            pieces,
            weapons: vec![MekWeapon {
                equipment_code: 2101,
                weapon_class: 21,
                instance: 1,
                mount_metadata: 0,
            }],
            ammunition: vec![MekAmmunition {
                ammunition_code: 12101,
                weapon_code: 2101,
            }],
            display_name: "Wreck".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        })
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
}

pub(super) fn wreck(label: &str) -> Recovery {
    Recovery {
        chassis: "tbr00".into(),
        label: label.into(),
        sections: [[10, 0, 5]; 8],
        rolls: [99; 96],
        gift: false,
        company: None,
        name: None,
    }
}

/// A wreck with its centre torso gone: parts only.
fn hulk(label: &str) -> Recovery {
    let mut record = wreck(label);
    record.sections[2] = [0, 0, 0];
    record
}

/// A company back from a mission with `pile` to recover, on a known day.
pub(super) fn returned(pile: Vec<Recovery>) -> Shell {
    let mut shell = fixture();
    let career = shell.career.as_mut().unwrap();
    career.pending_salvage = pile;
    career.calendar = Some(Calendar::known(Date::new(3044, 8, 15).unwrap()));
    shell.screen = Screen::Bridge;
    shell
}

fn open(shell: &mut Shell) -> SalvageView {
    assert_eq!(
        shell.open_salvage(&Wrecks),
        Effect::None,
        "{:?}",
        shell.notice
    );
    view(shell)
}

fn view(shell: &Shell) -> SalvageView {
    match shell.view(&Wrecks) {
        View::Salvage(view) => view,
        other => panic!("not salvage: {other:?}"),
    }
}

const PARTS: [i32; 4] = [2101, 12101, 8001, 8501];

#[test]
fn accepting_with_nothing_picked_asks_first_and_review_changes_nothing() {
    let mut shell = returned(vec![wreck("Atlas"), hulk("Hulk")]);
    open(&mut shell);
    shell.salvage_filter(Some(SalvageCategory::Energy));
    shell.select_salvage(1);
    shell.select_salvage_part(1, 2101);
    let before = (shell.career.clone(), view(&shell));
    assert!(before.1.confirm.is_none());
    assert!(!shell.store.path_of(AUTOSAVE).exists());

    // ACCEPT asks. Nothing is committed and nothing is saved.
    assert_eq!(shell.accept_salvage(), Effect::None);
    assert!(shell.salvage_confirming());
    assert_eq!(shell.screen, Screen::Salvage);
    let asking = view(&shell);
    let confirm = asking.confirm.clone().expect("the confirmation");
    assert!(confirm.everything);
    assert_eq!(confirm.kept, ["Nothing from this recovery"]);
    assert_eq!(
        confirm.lost,
        [
            "Atlas, a wreck that could be stored, with 4 parts on it",
            "4 recoverable parts on Hulk"
        ],
        "counted over every category, whatever the filter shows"
    );
    assert_eq!(shell.career, before.0);
    assert!(shell.has_salvage());
    assert!(!shell.store.path_of(AUTOSAVE).exists());
    // The press that opened it, repeated, is not an answer.
    assert_eq!(shell.accept_salvage(), Effect::None);
    assert!(shell.salvage_confirming() && shell.has_salvage());

    // REVIEW, Escape and a pad's Back all return to the same draft: the
    // filter, the wreck and the part selected are where they were.
    for back in 0..3 {
        match back {
            0 => shell.review_salvage(),
            1 => shell.back(),
            _ => shell.cancel_salvage(),
        };
        assert!(!shell.salvage_confirming(), "{back}");
        assert_eq!(shell.screen, Screen::Salvage, "{back}");
        assert_eq!(view(&shell), before.1, "{back}");
        assert_eq!(shell.accept_salvage(), Effect::None);
    }
    shell.review_salvage();
    // BACK with no question up is still the separate discard of the draft.
    assert_eq!(shell.cancel_salvage(), Effect::None);
    assert_eq!(shell.screen, Screen::Bridge);
    assert!(shell.has_salvage(), "the recovery is still pending");
    assert_eq!(shell.career, before.0);
    // An answer with no question is refused.
    shell.confirm_leaving_salvage();
    assert!(shell.take_notice().is_some());
    assert!(shell.has_salvage());
}

#[test]
fn a_partial_take_lists_what_is_kept_and_lost_and_settles_once() {
    let mut shell = returned(vec![wreck("Atlas"), hulk("Hulk")]);
    let funds = shell.career.as_ref().unwrap().balance;
    let hangar = shell.career.as_ref().unwrap().hangar.len();
    let stores = shell.career.as_ref().unwrap().inventory.len();
    open(&mut shell);
    assert_eq!(shell.take_salvage(1, 2101), Effect::None);
    assert_eq!(shell.take_salvage(1, 8001), Effect::None);
    shell.select_salvage(0);
    assert_eq!(shell.store_salvage(), Effect::None, "{:?}", shell.notice);
    shell.accept_salvage();
    let confirm = view(&shell).confirm.expect("the confirmation");
    assert!(!confirm.everything);
    assert_eq!(
        confirm.kept,
        ["2 parts taken into stores", "Atlas, stored as a Mech"]
    );
    assert_eq!(confirm.lost, ["2 recoverable parts on Hulk"]);
    // Changing the draft withdraws the question: what it listed is stale.
    assert_eq!(shell.take_salvage(0, 12101), Effect::None);
    assert!(!shell.salvage_confirming());
    shell.accept_salvage();
    assert_eq!(
        view(&shell).confirm.unwrap().lost,
        ["1 recoverable part on Hulk"]
    );

    // The answer settles it, saved; a second answer finds nothing to settle.
    let saved = shell.confirm_leaving_salvage();
    assert!(matches!(saved, Effect::Saved(_)), "{:?}", shell.notice);
    assert_eq!(shell.screen, Screen::Bridge);
    assert!(!shell.has_salvage() && !shell.salvage_confirming());
    let settled = shell.career.clone().unwrap();
    assert_eq!(settled.hangar.len(), hangar + 1);
    assert_eq!(settled.inventory.len(), stores + 3);
    assert_eq!(settled.balance, funds, "salvage is not a settlement");
    assert_eq!(settled.calendar.unwrap().stamp().label(), "15 August 3044");
    shell.confirm_leaving_salvage();
    shell.accept_salvage();
    assert_eq!(
        shell.career.as_ref(),
        Some(&settled),
        "twice changes nothing"
    );
    assert_eq!(shell.open_salvage(&Wrecks), Effect::None);
    assert_eq!(
        shell.take_notice().as_deref(),
        Some("There is no pending salvage.")
    );

    // Reloaded: the inventory, the hangar and the pending state are the
    // settled ones.
    let file = shell.store.load(AUTOSAVE).unwrap();
    assert_eq!(file.career, settled);
    assert!(file.career.pending_salvage.is_empty());
}

#[test]
fn taking_everything_needs_no_confirmation() {
    // Duplicate parts across two wrecks, a gift, and one wreck stored whole.
    let mut gift = wreck("Kodiak");
    gift.gift = true;
    let mut shell = returned(vec![hulk("Hulk one"), hulk("Hulk two"), gift]);
    open(&mut shell);
    for candidate in [0, 1] {
        for code in PARTS {
            assert_eq!(
                shell.take_salvage(candidate, code),
                Effect::None,
                "{:?}",
                shell.notice
            );
        }
    }
    // The gift still on the pile is something left.
    shell.accept_salvage();
    assert_eq!(
        view(&shell).confirm.unwrap().lost,
        ["Kodiak, a wreck that could be stored, with 4 parts on it"]
    );
    shell.review_salvage();
    shell.select_salvage(2);
    assert_eq!(shell.store_salvage(), Effect::None, "{:?}", shell.notice);
    let ready = view(&shell);
    assert_eq!(ready.available, 0);
    assert!(ready.wrecks.iter().all(|w| !w.storable && w.parts == 0));
    // Nothing left: ACCEPT settles at once.
    assert!(
        matches!(shell.accept_salvage(), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    assert!(!shell.has_salvage());
    let career = shell.career.as_ref().unwrap();
    assert!(
        career
            .hangar
            .iter()
            .any(|m| m.config.display_name == "Kodiak")
    );
}

#[test]
fn a_full_hold_and_company_property_left_are_both_named() {
    let mut shell = returned(vec![hulk("Hulk")]);
    let career = shell.career.as_mut().unwrap();
    let round = Item {
        class: ItemClass::Ammunition,
        catalog_index: 40,
        value: 100,
        installed: None,
        damaged: false,
    };
    career.inventory = vec![round; salvage::HOLD_CAPACITY as usize];
    let second = career.hangar[0].clone();
    let identity = career.allocate_identity();
    career.hangar.push(Mech {
        identity: Some(identity),
        assigned_crew: None,
        ..second
    });
    open(&mut shell);
    // The hold is full: the take is refused and the part is still left.
    shell.take_salvage(0, 2101);
    assert!(shell.take_notice().is_some());
    // A previously owned item marked to leave, and a company Mech.
    assert_eq!(shell.leave_salvage_item(0), Effect::None);
    assert_eq!(
        shell.leave_salvage_mech(1),
        Effect::None,
        "{:?}",
        shell.notice
    );
    shell.accept_salvage();
    let confirm = view(&shell).confirm.expect("the confirmation");
    assert!(confirm.everything);
    assert_eq!(
        confirm.lost,
        [
            "4 recoverable parts on Hulk",
            "Test, the company's own Mech, with everything on it",
            "1 item from the company's stores"
        ]
    );
    assert!(matches!(shell.confirm_leaving_salvage(), Effect::Saved(_)));
    let career = shell.career.as_ref().unwrap();
    assert_eq!(career.hangar.len(), 1);
    assert_eq!(career.inventory.len(), salvage::HOLD_CAPACITY as usize - 1);
}

/// **The company's stores list copies as one line with their count.** Two
/// lasers and a damaged one are two lines: LEAVE on the intact line leaves
/// the damaged one first, as the original does, then one intact at a time,
/// the line in its place throughout; the discards count them too, and TAKE
/// BACK returns them all.
#[test]
fn the_stores_copies_are_one_line() {
    let mut shell = returned(vec![hulk("Hulk")]);
    let laser = |value, damaged| Item {
        class: ItemClass::Weapon,
        catalog_index: 56,
        value,
        installed: None,
        damaged,
    };
    let bin = Item {
        class: ItemClass::Ammunition,
        catalog_index: 40,
        ..laser(100, false)
    };
    shell.career.as_mut().unwrap().inventory = vec![
        laser(40_000, false),
        bin.clone(),
        laser(40_000, true),
        bin,
        laser(9_000, false),
    ];
    open(&mut shell);
    let titles = |shell: &Shell| -> (Vec<String>, Vec<String>) {
        let view = view(shell);
        let of = |lines: &[SalvageStoreLine]| lines.iter().map(SalvageStoreLine::title).collect();
        (of(&view.inventory), of(&view.discarded))
    };
    let (all, _) = titles(&shell);
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[0], "Medium laser / INTACT  × 2");
    assert_eq!(all[1], "Medium laser / DAMAGED");
    assert!(all[2].ends_with("ammo / INTACT  × 2"), "{all:?}");
    for kept in ["Medium laser / INTACT  × 2", "Medium laser / INTACT"] {
        let first = view(&shell).inventory[0].index;
        assert_eq!(shell.leave_salvage_item(first), Effect::None);
        assert_eq!(titles(&shell).0[0], kept);
    }
    let first = view(&shell).inventory[0].index;
    shell.leave_salvage_item(first);
    let (left, gone) = titles(&shell);
    assert_eq!(left, all[2..]);
    assert_eq!(
        gone,
        ["Medium laser / DAMAGED", "Medium laser / INTACT  × 2"]
    );
    for _ in 0..3 {
        let first = view(&shell).discarded[0].index;
        assert_eq!(shell.return_salvage_item(first), Effect::None);
    }
    assert_eq!(titles(&shell), (all, vec![]));
}

/// A write that fails leaves the draft, the pending recovery and the live
/// career as they were; accepted again once the disk answers, it settles.
#[test]
fn a_failed_save_keeps_the_draft_and_the_pending_recovery_for_a_retry() {
    let mut shell = returned(vec![wreck("Atlas"), hulk("Hulk")]);
    open(&mut shell);
    shell.take_salvage(1, 2101);
    shell.select_salvage(0);
    shell.store_salvage();
    let live = shell.career.clone();
    let draft = view(&shell);
    // Put a file where the save folder goes.
    let root = shell.store.root().to_path_buf();
    let _ = std::fs::remove_dir_all(&root);
    std::fs::write(&root, b"not a directory").unwrap();
    shell.accept_salvage();
    let refused = shell.confirm_leaving_salvage();
    assert!(!matches!(refused, Effect::Saved(_)));
    let notice = shell.take_notice().expect("the failure is said");
    assert!(
        notice.contains("Salvage was not saved") && notice.contains("retry"),
        "{notice}"
    );
    assert_eq!(shell.career, live, "the live career is untouched");
    assert!(shell.has_salvage(), "the recovery is still pending");
    assert_eq!(shell.screen, Screen::Salvage);
    assert!(!shell.salvage_confirming());
    assert_eq!(view(&shell), draft, "the draft is kept whole");
    // The disk comes back: the same draft, accepted and confirmed again.
    std::fs::remove_file(&root).unwrap();
    shell.accept_salvage();
    assert!(
        matches!(shell.confirm_leaving_salvage(), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    let career = shell.career.as_ref().unwrap();
    assert!(career.pending_salvage.is_empty());
    assert!(
        career
            .hangar
            .iter()
            .any(|m| m.config.display_name == "Atlas")
    );
    assert_eq!(shell.store.load(AUTOSAVE).unwrap().career, *career);
}

/// The recovery after a flown mission: reviewed before the debrief goes on,
/// settled once, and the calendar's month is not charged again.
#[test]
fn salvage_after_a_mission_does_not_settle_or_advance_the_date_twice() {
    let mut shell = returned(vec![hulk("Hulk")]);
    let career = shell.career.as_mut().unwrap();
    career.deployment.depart("ROOT".into()).unwrap();
    career.deployment.result = Some(true);
    let serial = career.deployment.serial;
    let calendar = career.calendar.as_mut().unwrap();
    calendar.sign(serial, mercs_campaign::calendar::Job::Generated);
    calendar.settle_flown(serial);
    let funds = career.balance;
    let contract = shell.contract.as_mut().unwrap();
    contract.campaign_type_selector = 2;
    // Continuing is held until the recovery is reviewed.
    shell.continue_from_debrief(&Wrecks);
    assert_eq!(shell.screen, Screen::Salvage);
    shell.accept_salvage();
    assert!(shell.salvage_confirming());
    shell.confirm_leaving_salvage();
    let career = shell.career.as_ref().unwrap();
    assert_eq!(career.balance, funds);
    assert_eq!(
        career.calendar.unwrap().stamp().label(),
        "15 September 3044"
    );
    assert!(
        career.deployment.result.is_some(),
        "the debrief is still to continue"
    );
}

/// **A named Mech lost in a mission is salvaged back under its name** (ADR
/// 0290): the settlement carries each name onto the wreck the flight tied
/// to that Mech, the autosave keeps it with the pending pile, the pile calls
/// the wreck by it with the model beside it, and the Mech stored from it
/// takes it, through a reload. Two named Mechs of one model each keep their
/// own; an enemy wreck of that model takes neither.
#[test]
fn a_named_mech_lost_in_a_mission_is_salvaged_back_under_its_name() {
    let mut shell = fixture();
    let career = shell.career.as_mut().unwrap();
    let mut lost = Vec::new();
    for name in ["Lucky Strike", "Second Wind"] {
        let mut twin = career.hangar[0].clone();
        twin.assigned_crew = None;
        let id = career.allocate_identity();
        twin.identity = Some(id);
        career.hangar.push(twin);
        career.rename_mech(id, name).unwrap();
        lost.push(id);
    }
    shell.accept_offer(&super::tests::NoSource);
    assert!(matches!(
        shell.depart(&super::tests::NoSource),
        Effect::Saved(_)
    ));
    shell.finish_takeoff();
    let contract = shell.contract.as_mut().unwrap();
    contract.campaign_type_selector = 2;
    contract.definition = "betvcam1".into();
    contract.scenario = "bet1scn1".into();
    assert!(matches!(shell.launch(), Effect::Launch(_)));
    let career = shell.career.as_mut().unwrap();
    career.mode = Mode::MercenaryCommander;
    // Both are destroyed in the mission (the settlement's cleanup takes a
    // lost Mech out of the hangar; here they go before it).
    career
        .hangar
        .retain(|m| !lost.contains(&m.identity.unwrap()));
    let tied = |company: Option<i32>, roll: u16| Recovery {
        rolls: [roll; 96],
        company,
        ..wreck("Wreck")
    };
    let returned = MissionReturn {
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
            status: PILOT_ALIVE,
            kills_first: 1,
            kills_second: 0,
        },
        damage: vec![],
        recovery: vec![
            tied(Some(lost[0]), 99),
            tied(None, 98),
            tied(Some(lost[1]), 97),
        ],
    };
    assert!(matches!(shell.mission_returned(returned), Effect::Saved(_)));
    let pile = shell.career.as_ref().unwrap().pending_salvage.clone();
    assert_eq!(
        pile.iter().map(|r| r.name.as_deref()).collect::<Vec<_>>(),
        [Some("Lucky Strike"), None, Some("Second Wind")]
    );
    // The autosave the return wrote, loaded into a fresh shell.
    let mut shell = {
        let saved = shell.store.load(AUTOSAVE).unwrap();
        let mut loaded = Shell::new(shell.store.clone());
        loaded.install(saved);
        loaded
    };
    assert_eq!(shell.career.as_ref().unwrap().pending_salvage, pile);
    shell.screen = Screen::Bridge;
    let opened = open(&mut shell);
    assert_eq!(
        opened
            .wrecks
            .iter()
            .map(|w| w.name.as_str())
            .collect::<Vec<_>>(),
        [
            "Lucky Strike \u{b7} Wreck",
            "Wreck",
            "Second Wind \u{b7} Wreck"
        ]
    );
    assert!(
        opened
            .parts
            .iter()
            .any(|p| p.candidate == 0 && p.wreck == "Lucky Strike \u{b7} Wreck")
    );
    for _ in 0..3 {
        shell.select_salvage(0);
        assert_eq!(shell.store_salvage(), Effect::None, "{:?}", shell.notice);
    }
    assert!(matches!(shell.accept_salvage(), Effect::Saved(_)));
    let names = |shell: &Shell| {
        let career = shell.career.as_ref().unwrap();
        career
            .hangar
            .iter()
            .map(|m| career.given_name(m.identity).map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let stored = names(&shell);
    assert_eq!(
        stored[stored.len() - 3..],
        [
            Some("Lucky Strike".into()),
            None,
            Some("Second Wind".into())
        ]
    );
    let saved = shell.store.load(AUTOSAVE).unwrap();
    let mut loaded = Shell::new(shell.store.clone());
    loaded.install(saved);
    assert_eq!(names(&loaded), stored, "and through a reload");
}
