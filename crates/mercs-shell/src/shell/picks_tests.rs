//! **Nothing is acted on that the player did not pick**: the contracts
//! board after a load, a new board and a changed one, the saves list once
//! its order has changed, and the lists whose picked row a deal takes away.
use super::deployment_tests::fixture;
use super::tests::{NoSource, bay};
use super::*;
use mercs_formats::campaign::{Definition, Header};

/// An archive whose every definition leads back to a board of three.
struct Source;
impl ResourceSource for Source {
    fn definition(&self, name: &str) -> Option<Definition> {
        let list = || vec!["FIRST".to_owned(), "SECOND".into(), "THIRD".into()];
        let mut presentation_names: [String; 6] = Default::default();
        presentation_names[5] = "BACK".into();
        Some(Definition {
            header: Some(Header {
                campaign_type_selector: 2,
                campaign_year: 3050,
                scalar_126: 0,
                scenario: format!("{name}scn"),
                presentation_names,
                award_a: 500,
                award_b: 0,
                expense_period_multiplier: 1,
                objective_rates: [0; 3],
            }),
            success_successors: list(),
            failure_successors: list(),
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

fn offer(definition: &str) -> Offer {
    Offer {
        generated: None,
        generation_error: None,
        definition: definition.into(),
        faction: String::new(),
        random: false,
        launchable: true,
    }
}

/// A company at Starport with a board of three contracts.
fn starport() -> Shell {
    let mut shell = fixture();
    let contract = shell.contract.as_mut().unwrap();
    contract.board_open = true;
    contract.offers = ["FIRST", "SECOND", "THIRD"].map(offer).into();
    shell.screen = Screen::Contracts;
    shell
}

/// What the departure screen would sign, if REVIEW DEPARTURE opens it.
fn reviewed(shell: &mut Shell) -> Option<String> {
    shell.notice = None;
    shell.accept_offer(&Source);
    let definition = shell.departure.clone();
    if shell.screen == Screen::Departure {
        shell.stand_down();
    }
    definition
}

/// Saved as `name` and loaded again from the saves list.
fn reload(shell: &mut Shell, name: &str) {
    shell.write_slot(name).unwrap();
    shell.open_saves();
    let at = shell.slots.iter().position(|s| s.slot == name).unwrap();
    shell.select_slot(at);
    assert!(matches!(shell.load_selected(), Effect::Loaded(_)));
}

fn hangar(shell: &Shell) -> HangarView {
    match shell.view(&NoSource) {
        View::Hangar(view) => view,
        other => panic!("not the hangar: {other:?}"),
    }
}

/// The report: a contract picked, the career saved and loaded, and the
/// departure opened on another one.
#[test]
fn a_loaded_career_has_no_contract_picked_for_it() {
    let mut shell = starport();
    shell.select_offer(2);
    assert_eq!(reviewed(&mut shell).as_deref(), Some("THIRD"));
    reload(&mut shell, "camp");
    assert_eq!(reviewed(&mut shell), None);
    assert_eq!(shell.notice.as_deref(), Some("Choose a contract."));
    shell.select_offer(2);
    assert_eq!(reviewed(&mut shell).as_deref(), Some("THIRD"));
}

/// SAVE HERE puts its save at the list's head, so the row picked before it
/// is another career's: LOAD and DELETE keep to the save that was picked.
#[test]
fn a_new_save_does_not_move_the_pick_to_another_save() {
    let mut shell = starport();
    for name in ["one", "two", "three"] {
        shell.write_slot(name).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    shell.open_saves();
    let at = |shell: &Shell, name: &str| shell.slots.iter().position(|s| s.slot == name);
    shell.select_slot(at(&shell, "two").unwrap());
    shell.set_slot_name("four");
    assert!(matches!(shell.save_here(), Effect::Saved(_)));
    shell.delete_selected();
    let left: Vec<_> = shell.slots.iter().map(|s| s.slot.as_str()).collect();
    assert_eq!(left, ["four", "three", "one"]);
    // Pressed again, it deletes nothing he did not pick.
    shell.delete_selected();
    assert_eq!(shell.slots.len(), 3, "{:?}", shell.slots);
    // With no save picked the mark is the newest's, so the new one's.
    shell.open_saves();
    std::thread::sleep(std::time::Duration::from_millis(30));
    shell.set_slot_name("five");
    assert!(matches!(shell.save_here(), Effect::Saved(_)));
    assert_eq!(shell.load_selected(), Effect::Loaded("five".into()));
}

/// SELL and BUY pressed twice: the second press has nothing picked.
#[test]
fn a_second_press_on_sell_or_buy_deals_in_no_other_mech() {
    let mut shell = bay(400_000_000, 5);
    for _ in 0..3 {
        shell.buy_mech(0);
    }
    shell.select_mech(1);
    let sold = hangar(&shell).selected.unwrap().mech.identity.unwrap();
    shell.sell_mech(sold);
    assert_eq!(hangar(&shell).selected.map(|row| row.index), None);
    assert!(!hangar(&shell).can_sell);
    shell.select_for_sale(1);
    assert!(hangar(&shell).can_buy);
    shell.buy_mech(1);
    assert_eq!(hangar(&shell).selected.map(|row| row.index), None);
    assert!(!hangar(&shell).can_buy);
}

/// HIRE and RELEASE pressed twice: the second hires nobody and names the
/// commander, who cannot be released.
#[test]
fn a_second_press_on_hire_or_release_reaches_nobody_else() {
    let person = |name: &str| Person {
        resource: None,
        name: name.into(),
        identity: None,
        assigned_mech: None,
        attributes: [0; 8],
        salary: 1,
        text_a: String::new(),
        text_b: String::new(),
        biography: String::new(),
        is_player: false,
    };
    let mut shell = bay(1_000_000, 0);
    let offered = &mut shell.contract.as_mut().unwrap().offered.crew;
    offered.extend(["Ada", "Bo", "Cy", "Di"].map(person));
    shell.screen = Screen::Personnel;
    let roster = |shell: &Shell| match shell.view(&NoSource) {
        View::Personnel(view) => view,
        other => panic!("not the roster: {other:?}"),
    };
    for (at, name) in [(1, "Bo"), (0, "Ada")] {
        shell.select_offered_person(at);
        assert_eq!(roster(&shell).selected_offered, Some(at));
        shell.hire_crew(at);
        assert_eq!(roster(&shell).crew.last().unwrap().name, name);
        assert_eq!(roster(&shell).selected_offered, None);
    }
    shell.select_person(1);
    let view = roster(&shell);
    let released = view.crew[view.selected_person].identity.unwrap();
    shell.release_crew(released);
    let view = roster(&shell);
    assert_eq!(view.crew.len(), 2);
    assert!(view.crew[view.selected_person].is_player);
}

/// The board as it stands keeps the pick; an offer moved, changed or gone
/// takes it away, though another stands in its place.
#[test]
fn a_pick_stands_only_on_the_contract_picked() {
    let mut shell = starport();
    assert_eq!(shell.picked_offer(), None, "a new board");
    assert!(shell.contract_to_choose());
    let View::Contracts(view) = shell.view(&Source) else {
        panic!("not the board");
    };
    assert_eq!((view.selected, view.detail), (None, None));
    assert!(view.calendar.lines.is_empty());
    shell.select_offer(1);
    shell.select_tab(Tab::Hangar);
    shell.select_tab(Tab::Contracts);
    assert_eq!(shell.picked_offer(), Some(1), "the same board");
    assert!(!shell.contract_to_choose());
    shell.contract.as_mut().unwrap().offers.swap(1, 2);
    assert_eq!(shell.picked_offer(), None, "another order");
    assert_eq!(reviewed(&mut shell), None);
    shell.select_offer(2);
    assert_eq!(reviewed(&mut shell).as_deref(), Some("SECOND"));
    shell.contract.as_mut().unwrap().offers.pop();
    assert_eq!(shell.picked_offer(), None, "the offer gone");
    // A press on a row the board does not have picks nothing.
    shell.select_offer(7);
    assert_eq!(shell.picked_offer(), None);
    // A board of one has nothing to choose.
    shell.contract.as_mut().unwrap().offers.pop();
    assert_eq!(reviewed(&mut shell).as_deref(), Some("FIRST"));
}

/// A contract cancelled, and one flown to its end, come back to a board of
/// the same names with nothing picked on it.
#[test]
fn a_board_made_again_has_nothing_picked() {
    let mut shell = starport();
    shell.select_offer(2);
    assert_eq!(reviewed(&mut shell).as_deref(), Some("THIRD"));
    shell.accept_offer(&Source);
    assert!(matches!(shell.depart(&Source), Effect::Saved(_)));
    shell.finish_takeoff();
    shell.review_cancellation();
    assert!(matches!(shell.cancel_contract(&Source), Effect::Saved(_)));
    shell.finish_cinematic();
    assert_eq!(shell.contract.as_ref().unwrap().offers.len(), 3);
    assert_eq!(reviewed(&mut shell), None);
    shell.select_offer(2);
    shell.accept_offer(&Source);
    assert!(matches!(shell.depart(&Source), Effect::Saved(_)));
    shell.finish_takeoff();
    shell.career.as_mut().unwrap().deployment.result = Some(true);
    shell.screen = Screen::Debrief;
    assert!(matches!(
        shell.continue_from_debrief(&Source),
        Effect::Saved(_)
    ));
    shell.finish_cinematic();
    assert_eq!(shell.contract.as_ref().unwrap().offers.len(), 3);
    assert_eq!(reviewed(&mut shell), None);
}

/// A contract departed on loads as itself and goes to its briefing, from a
/// board and in the linear mode, which has no board.
#[test]
fn a_contract_departed_on_loads_as_itself() {
    for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
        let mut shell = starport();
        shell.career.as_mut().unwrap().mode = mode;
        shell.career.as_mut().unwrap().hangar[0].lab_committed = true;
        if mode == Mode::Mercenary {
            let contract = shell.contract.as_mut().unwrap();
            contract.board_open = false;
            contract.offers.clear();
            contract.last_mission_success = true;
            contract.success_successors = vec!["THIRD".into()];
        } else {
            shell.select_offer(2);
        }
        shell.accept_offer(&Source);
        assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
        assert!(matches!(shell.depart(&Source), Effect::Saved(_)));
        shell.finish_takeoff();
        reload(&mut shell, "aboard");
        assert!(shell.deployed());
        assert!(!shell.contract_to_choose());
        let contract = shell.contract.as_ref().unwrap();
        assert_eq!(contract.definition, "THIRD", "{mode:?}");
        shell.accept_offer(&Source);
        assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
    }
}
