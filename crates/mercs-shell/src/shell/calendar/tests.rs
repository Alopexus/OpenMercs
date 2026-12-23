//! Item 17's acceptance on synthetic boards: the date shown, the projected
//! return, the conflicts, the one month a flown generated mission takes,
//! authored dates over a multi-mission deployment, saves, reloads, failed
//! writes and a career from before the calendar.
use super::*;
use crate::shell::deployment_tests::fixture;
use mercs_campaign::calendar::{Calendar, Date, Signed};
use mercs_campaign::random_contract::Generated;
use mercs_formats::campaign::{Definition, Header};
use std::collections::BTreeMap;

#[derive(Default)]
struct Source {
    definitions: BTreeMap<String, Definition>,
}

impl ResourceSource for Source {
    fn definition(&self, name: &str) -> Option<Definition> {
        self.definitions.get(&name.to_ascii_lowercase()).cloned()
    }
    fn mek(&self, _: &str) -> Option<MekConfig> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
}

fn dated_body(title: &str, begin: &str, end: &str) -> Vec<u8> {
    format!(
        "\\l\\c{title}\\n\n\\n\n\\tA contract for the ideal candidate.\\n\n\\n\nCOMSTAR CONTRACT EVALUATION\\n\n\\tWorld:\\t\\t\\tGaledon V\\n\n\\tBegin Date:\\t\\t{begin}\\n\n\\tEnd Date:\\t\\t{end}\\n\n"
    )
    .into_bytes()
}

impl Source {
    fn add(
        &mut self,
        name: &str,
        selector: i32,
        scene: &str,
        success: &[&str],
        failure: &[&str],
        body: Vec<u8>,
    ) {
        let list = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        let mut presentation_names: [String; 6] = Default::default();
        presentation_names[4] = "KURITA".into();
        presentation_names[5] = "back1cam".into();
        self.definitions.insert(
            name.to_ascii_lowercase(),
            Definition {
                header: Some(Header {
                    campaign_type_selector: selector,
                    campaign_year: 3044,
                    scalar_126: 0,
                    scenario: scene.into(),
                    presentation_names,
                    award_a: 300_000,
                    award_b: 0,
                    expense_period_multiplier: 1,
                    objective_rates: [0; 3],
                }),
                success_successors: list(success),
                failure_successors: list(failure),
                body,
                ..Default::default()
            },
        );
    }

    /// The opening stretch of the career as the archive lays it out, with
    /// the generated job's lists changed so it keeps the dated offer on the
    /// board (as `RAN1CAM1` keeps `BET1CAM1`).
    fn story() -> Self {
        let mut source = Self::default();
        let both = ["betvcam1", "ran3cam1"];
        source.add(
            "ran3cam1",
            2,
            "ran0scn1",
            &both,
            &both,
            b"\\cPlace Holder\\n".to_vec(),
        );
        source.add(
            "betvcam1",
            1,
            "bet1scn1",
            &["betwcam1"],
            &["betycam1"],
            dated_body(
                "COUNTER-INSURGENCY CAMPAIGN",
                "August 1, 3044",
                "December 15, 3044",
            ),
        );
        source.add(
            "betwcam1",
            2,
            "bet2scn1",
            &["mcc1cam1"],
            &["mcc1cam1"],
            Vec::new(),
        );
        source.add(
            "betycam1",
            2,
            "bet4scn1",
            &["mcc1cam1"],
            &["DEATH"],
            Vec::new(),
        );
        source.add(
            "mcc1cam1",
            2,
            "mcc1scn1",
            &["ran3cam1"],
            &["ran3cam1"],
            dated_body("CAMPAIGN CONTRACT", "June 1, 3045", "October 15, 3045"),
        );
        source.add(
            "trawcam1",
            2,
            "tra1scn1",
            &["ran3cam1"],
            &["ran3cam1"],
            dated_body("TRAINING CAMPAIGN", "December 1, 3044", "January 15, 3045"),
        );
        source.add("back1cam", 2, "bet5scn1", &both, &both, Vec::new());
        source
    }
}

fn generated_offer(definition: &str) -> Offer {
    Offer {
        generated: Some(Generated {
            seed: 7,
            year: 3044,
            faction: "KURITA".into(),
            briefing: "Search and destroy — Galedon V\n\nEmployer: Kurita".into(),
            // The smallest resource the save accepts: an empty `BWD`.
            resources: BTreeMap::from([(
                progression::random_scene(definition),
                vec![b'B', b'W', b'D', 0, 12, 0, 0, 0, 0, 0, 0, 0],
            )]),
        }),
        generation_error: None,
        definition: definition.into(),
        faction: "KURITA".into(),
        random: true,
        launchable: true,
    }
}

fn authored_offer(definition: &str) -> Offer {
    Offer {
        generated: None,
        generation_error: None,
        definition: definition.into(),
        faction: "KURITA".into(),
        random: false,
        launchable: true,
    }
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

/// A company at Starport on `today`, its board showing `offers`.
fn board(today: Calendar, offers: Vec<Offer>) -> Shell {
    let mut shell = fixture();
    open_board(&mut shell, offers);
    shell.career.as_mut().unwrap().calendar = Some(today);
    shell
}

fn open_board(shell: &mut Shell, offers: Vec<Offer>) {
    let contract = shell.contract.as_mut().unwrap();
    contract.board_open = true;
    contract.campaign_year = 3044;
    contract.offers = offers;
    shell.select_offer(0);
    shell.screen = Screen::Contracts;
}

fn label(shell: &Shell) -> String {
    shell.date_label()
}

fn lines(view: &CalendarView) -> Vec<&str> {
    view.lines.iter().map(|line| line.text.as_str()).collect()
}

fn warnings(view: &CalendarView) -> Vec<&str> {
    view.lines
        .iter()
        .filter(|line| line.warning)
        .map(|line| line.text.as_str())
        .collect()
}

fn board_view(shell: &Shell, source: &Source) -> ContractsView {
    match shell.view(source) {
        View::Contracts(view) => view,
        other => panic!("not the board: {other:?}"),
    }
}

fn result(outcome_code: i32) -> MissionReturn {
    MissionReturn {
        aerotech_lost: None,
        launched_under: Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code,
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
    }
}

const SUCCESS: i32 = mercs_sim::result::OUTCOME_SUCCESS;
const FAILURE: i32 = mercs_sim::result::OUTCOME_FAILURES[0];

fn sign_and_depart(shell: &mut Shell, source: &Source) {
    shell.accept_offer(source);
    assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
    assert!(
        matches!(shell.depart(source), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    shell.finish_takeoff();
}

/// Continue from the debrief, through the landing where one plays.
fn proceed(shell: &mut Shell, source: &Source) -> Effect {
    let effect = shell.continue_from_debrief(source);
    shell.finish_cinematic();
    effect
}

fn fly(shell: &mut Shell, outcome: i32) -> Effect {
    assert!(
        matches!(shell.launch(), Effect::Launch(_)),
        "{:?}",
        shell.notice
    );
    shell.mission_returned(result(outcome))
}

/// The plan's first acceptance, start to finish: 15 July 3044, a generated
/// job and a contract that starts on 1 August.
#[test]
fn a_generated_job_shows_its_return_and_the_start_it_would_miss() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3044, 7, 15)),
        vec![generated_offer("ran3cam1"), authored_offer("betvcam1")],
    );
    let view = board_view(&shell, &source);
    assert_eq!(view.calendar.date, "15 July 3044");
    assert_eq!(shell.top_bar().date, "15 July 3044");
    assert_eq!(view.offers[0].dates, "One calendar month");
    assert_eq!(view.offers[1].dates, "1 August 3044 to 15 December 3044");
    let shown = lines(&view.calendar);
    assert!(
        shown.contains(&"A generated mission takes one calendar month."),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"Projected return: 15 August 3044."),
        "{shown:?}"
    );
    assert_eq!(
        warnings(&view.calendar),
        [
            "COUNTER-INSURGENCY CAMPAIGN is offered again afterwards, but the company would be back 15 August 3044, after its listed start of 1 August 3044."
        ]
    );
    assert!(
        shown.contains(
            &"A listed start is a planning date. The contract data names no application deadline."
        ),
        "{shown:?}"
    );
    // The other way round: the dated contract, seen from the same day.
    shell.select_offer(1);
    let view = board_view(&shell, &source);
    let shown = lines(&view.calendar);
    assert!(
        shown.contains(&"Runs 1 August 3044 to 15 December 3044."),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"The company waits 17 days for the start."),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"Projected return: 15 December 3044."),
        "{shown:?}"
    );
    assert!(
        warnings(&view.calendar).contains(&"One outcome of this contract ends the career."),
        "its failure branch reaches DEATH"
    );

    // The departure review says what is this job's own before the
    // signature, and nothing of the other offer.
    shell.select_offer(0);
    let before = (shell.career.clone(), shell.contract.clone());
    shell.accept_offer(&source);
    let View::Departure(departure) = shell.view(&source) else {
        panic!("not the departure review");
    };
    assert_eq!(departure.calendar.date, "15 July 3044");
    assert_eq!(
        lines(&departure.calendar),
        [
            "A generated mission takes one calendar month.",
            "Projected return: 15 August 3044.",
        ]
    );
    // Declined: the board, the funds and the date are as they were.
    shell.stand_down();
    assert_eq!((shell.career.clone(), shell.contract.clone()), before);

    // Signed and flown: one month, with the settlement's money, saved.
    let balance = shell.career.as_ref().unwrap().balance;
    sign_and_depart(&mut shell, &source);
    assert_eq!(label(&shell), "15 July 3044", "signing takes no time");
    assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert_eq!(label(&shell), "15 August 3044");
    let settled = shell.career.as_ref().unwrap().balance;
    assert_ne!(settled, balance, "the settlement moved the money");
    let file = shell.store.load(AUTOSAVE).unwrap();
    assert_eq!(
        file.career.calendar,
        shell.career.as_ref().unwrap().calendar
    );
    assert_eq!(file.career.balance, settled);
    // A second result for the same mission is refused and charges nothing.
    shell.mission_returned(result(SUCCESS));
    assert_eq!(label(&shell), "15 August 3044");
    // Reopened between settlement and debrief, then continued to the board.
    let mut resumed = Shell::new(shell.store.clone());
    resumed.install(file);
    resumed.screen = Screen::Bridge;
    resumed.prepare_calendar(&source);
    assert_eq!(label(&resumed), "15 August 3044");
    assert!(matches!(proceed(&mut resumed, &source), Effect::Saved(_)));
    assert!(!resumed.deployed());
    assert_eq!(
        label(&resumed),
        "15 August 3044",
        "the debrief adds nothing"
    );
    assert_eq!(resumed.career.as_ref().unwrap().balance, settled);
    let reloaded = resumed.store.load(AUTOSAVE).unwrap();
    assert_eq!(
        reloaded.career.calendar,
        resumed.career.as_ref().unwrap().calendar
    );
    assert_eq!(reloaded.career.balance, settled);
}

fn departure_lines(shell: &mut Shell, source: &Source, index: usize) -> Vec<String> {
    shell.screen = Screen::Contracts;
    shell.select_offer(index);
    shell.accept_offer(source);
    let View::Departure(view) = shell.view(source) else {
        panic!("not the departure review: {:?}", shell.notice);
    };
    lines(&view.calendar)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// **The departure speaks of the contract being signed alone**: its dates,
/// the wait, the return, and whether it ends the career or the story. The
/// board, for the same offer, still says what becomes of the others.
#[test]
fn the_departure_says_nothing_of_the_other_offers() {
    let mut source = Source::story();
    source.add(
        "lut1cam1",
        4,
        "lut1scn1",
        &[],
        &[],
        dated_body("LUTHIEN", "January 15, 3052", "June 15, 3052"),
    );
    let offers = || {
        vec![
            authored_offer("betvcam1"),
            authored_offer("mcc1cam1"),
            generated_offer("ran3cam1"),
            authored_offer("lut1cam1"),
        ]
    };
    let mut shell = board(Calendar::known(date(3044, 7, 15)), offers());
    shell.select_offer(0);
    let view = board_view(&shell, &source);
    let beside = lines(&view.calendar).join("\n");
    assert!(beside.contains("CAMPAIGN CONTRACT "), "{beside}");
    assert_eq!(
        departure_lines(&mut shell, &source, 0),
        [
            "Runs 1 August 3044 to 15 December 3044.",
            "The company waits 17 days for the start.",
            "Projected return: 15 December 3044.",
            "One outcome of this contract ends the career.",
        ]
    );
    // A job that would miss another's start: the warning and the note on
    // planning dates are the board's.
    assert_eq!(
        departure_lines(&mut shell, &source, 2),
        [
            "A generated mission takes one calendar month.",
            "Projected return: 15 August 3044.",
        ]
    );
    let last = departure_lines(&mut shell, &source, 3);
    assert_eq!(last.len(), 4, "{last:?}");
    assert_eq!(last[0], "Runs 15 January 3052 to 15 June 3052.");
    assert_eq!(
        last[3],
        "This contract leads on to the story's last mission."
    );
    // Free play, and a period already behind the company.
    let mut free = board(Calendar::known(date(3052, 7, 1)), offers());
    free.career.as_mut().unwrap().free_play_unlocked = true;
    assert_eq!(
        departure_lines(&mut free, &source, 0),
        [
            "Runs 1 August 3044 to 15 December 3044.",
            "Its listed start, 1 August 3044, has passed.",
            "Its listed period is behind the current date. The date would not move.",
        ]
    );
}

/// **The board speaks of its offers, not of how boards work**: with a
/// generated job beside a story contract that leaves on taking either, the
/// lines are the picked offer's own and one for each authored offer.
#[test]
fn the_board_says_nothing_of_how_boards_work() {
    let mut source = Source::story();
    source.add(
        "ran3cam1",
        2,
        "ran0scn1",
        &["mcc1cam1", "ran4cam1"],
        &["mcc1cam1", "ran4cam1"],
        Vec::new(),
    );
    let mut shell = board(
        Calendar::known(date(3044, 3, 1)),
        vec![generated_offer("ran3cam1"), authored_offer("betvcam1")],
    );
    shell.select_offer(0);
    assert_eq!(
        lines(&board_view(&shell, &source).calendar),
        [
            "A generated mission takes one calendar month.",
            "Projected return: 1 April 3044.",
            "COUNTER-INSURGENCY CAMPAIGN leaves the board when this job is taken.",
        ]
    );
    // The generated job goes unspoken of beside the story's contract.
    shell.select_offer(1);
    for line in lines(&board_view(&shell, &source).calendar) {
        for general in ["replaces this board", "drawn afresh"] {
            assert!(!line.contains(general), "{line}");
        }
    }
}

/// **An estimated month is written plainly wherever the date is shown**
/// (2026-12-21): `August 3044`, not `August 3044 (estimated)`, on the top
/// line (its date and after the employer), the board's current date and
/// its projected return. The date is still an estimate underneath. A known
/// day and a year alone read as before.
#[test]
fn an_estimated_month_is_written_without_the_word() {
    let source = Source::story();
    let mut shell = board(
        Calendar::estimated(3044, 8),
        vec![generated_offer("ran3cam1")],
    );
    let faction = shell.contract.as_ref().unwrap().faction_name().to_owned();
    let bar = shell.top_bar();
    assert_eq!(bar.date, "August 3044");
    assert_eq!(bar.place, format!("{faction} · August 3044"));
    assert_eq!(label(&shell), "August 3044");
    let view = board_view(&shell, &source);
    assert_eq!(view.calendar.date, "August 3044");
    let shown = lines(&view.calendar);
    assert!(
        shown.contains(&"Projected return: September 3044."),
        "{shown:?}"
    );
    assert!(
        shown.iter().all(|line| !line.contains("(estimated)")),
        "{shown:?}"
    );
    let calendar = shell.career.as_ref().unwrap().calendar.unwrap();
    assert_eq!(calendar.stamp().precision, Precision::Month);
    shell.career.as_mut().unwrap().calendar = Some(Calendar::known(date(3044, 8, 15)));
    assert_eq!(shell.top_bar().date, "15 August 3044");
    shell.career.as_mut().unwrap().calendar = Some(Calendar::year_only(3039));
    assert_eq!(shell.top_bar().date, "3039 (month not on record)");
    assert_eq!(label(&shell), "3039 (month not on record)");
}

#[test]
fn a_safe_gap_an_equal_boundary_and_a_later_start_read_differently() {
    let source = Source::story();
    let offers = || vec![generated_offer("ran3cam1"), authored_offer("betvcam1")];
    // Back on 30 June: a month to spare.
    let safe = board(Calendar::known(date(3044, 5, 30)), offers());
    let view = board_view(&safe, &source);
    assert!(
        warnings(&view.calendar).is_empty(),
        "{:?}",
        lines(&view.calendar)
    );
    assert!(lines(&view.calendar).contains(
        &"COUNTER-INSURGENCY CAMPAIGN is offered again afterwards; the company would be back by its listed start of 1 August 3044."
    ));
    // Back on the day it starts: in time.
    let equal = board(Calendar::known(date(3044, 7, 1)), offers());
    let view = board_view(&equal, &source);
    assert!(lines(&view.calendar).contains(&"Projected return: 1 August 3044."));
    assert!(
        warnings(&view.calendar).is_empty(),
        "{:?}",
        lines(&view.calendar)
    );
    // An estimated month that lands in the start's own month cannot tell.
    let estimate = board(Calendar::estimated(3044, 7), offers());
    let view = board_view(&estimate, &source);
    assert_eq!(view.calendar.date, "July 3044");
    assert_eq!(
        warnings(&view.calendar),
        [
            "COUNTER-INSURGENCY CAMPAIGN is offered again afterwards, but the company may be back after its listed start of 1 August 3044."
        ]
    );
}

/// The story's own branch, told apart from the dates: on the archive's
/// board after the training campaign, the generated job's successors do not
/// carry the dated contract at all.
#[test]
fn an_offer_the_job_takes_away_is_named_whatever_the_dates() {
    let mut source = Source::story();
    source.add(
        "ran3cam1",
        2,
        "ran0scn1",
        &["mcc1cam1", "ran4cam1"],
        &["mcc1cam1", "ran4cam1"],
        Vec::new(),
    );
    // Months before the start: the dates fit, and the offer still goes.
    let shell = board(
        Calendar::known(date(3044, 3, 1)),
        vec![generated_offer("ran3cam1"), authored_offer("betvcam1")],
    );
    let view = board_view(&shell, &source);
    assert_eq!(
        warnings(&view.calendar),
        ["COUNTER-INSURGENCY CAMPAIGN leaves the board when this job is taken."]
    );
    // An offer kept on one outcome only is said to depend on the outcome.
    source.add(
        "ran3cam1",
        2,
        "ran0scn1",
        &["betvcam1"],
        &["mcc1cam1"],
        Vec::new(),
    );
    let view = board_view(&shell, &source);
    assert_eq!(
        warnings(&view.calendar),
        ["COUNTER-INSURGENCY CAMPAIGN is offered again only on some outcomes of this job."]
    );
    // The same contract under its other name counts as kept.
    source.add(
        "bet1cam1",
        1,
        "bet1scn1",
        &["betwcam1"],
        &["betycam1"],
        dated_body(
            "COUNTER-INSURGENCY CAMPAIGN",
            "August 1, 3044",
            "December 15, 3044",
        ),
    );
    source.add(
        "ran3cam1",
        2,
        "ran0scn1",
        &["bet1cam1"],
        &["bet1cam1"],
        Vec::new(),
    );
    let view = board_view(&shell, &source);
    assert!(
        warnings(&view.calendar).is_empty(),
        "{:?}",
        lines(&view.calendar)
    );
}

#[test]
fn two_generated_missions_in_succession_are_two_months_and_a_failure_counts() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3044, 12, 31)),
        vec![generated_offer("ran3cam1")],
    );
    sign_and_depart(&mut shell, &source);
    assert!(matches!(fly(&mut shell, FAILURE), Effect::Saved(_)));
    assert_eq!(
        label(&shell),
        "31 January 3045",
        "a flown failure is a month"
    );
    assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
    assert!(!shell.deployed(), "the generated job returns to the board");
    assert_eq!(label(&shell), "31 January 3045");
    // The board's own offers came back ungenerated (no catalogue here);
    // looking at them, refreshing and declining take no time.
    shell.screen = Screen::Contracts;
    let _ = board_view(&shell, &source);
    shell.prepare_random_offers(&source);
    shell.prepare_calendar(&source);
    assert_eq!(label(&shell), "31 January 3045");
    open_board(&mut shell, vec![generated_offer("ran3cam1")]);
    sign_and_depart(&mut shell, &source);
    assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert_eq!(label(&shell), "28 February 3045");
    assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
    open_board(&mut shell, vec![generated_offer("ran3cam1")]);
    sign_and_depart(&mut shell, &source);
    assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert_eq!(
        label(&shell),
        "31 March 3045",
        "the day is kept past February"
    );
    // The year that prices the market and seeds the generator has not moved.
    assert_eq!(shell.contract.as_ref().unwrap().campaign_year, 3044);
    // A leap year's February.
    let mut leap = board(
        Calendar::known(date(3048, 1, 31)),
        vec![generated_offer("ran3cam1")],
    );
    sign_and_depart(&mut leap, &source);
    fly(&mut leap, SUCCESS);
    assert_eq!(label(&leap), "29 February 3048");
}

/// An authored contract over several missions: the start is reached at the
/// first flown result, nothing moves between its missions, and the end is
/// applied once when the deployment is over. Success and failure branches.
#[test]
fn an_authored_deployment_reaches_its_start_and_ends_on_its_end_once() {
    let source = Source::story();
    for first in [SUCCESS, FAILURE] {
        let mut shell = board(
            Calendar::known(date(3044, 7, 15)),
            vec![generated_offer("ran3cam1"), authored_offer("betvcam1")],
        );
        shell.select_offer(1);
        sign_and_depart(&mut shell, &source);
        assert_eq!(label(&shell), "15 July 3044", "signing takes no time");
        let View::Bridge(bridge) = shell.view(&source) else {
            panic!("not the bridge");
        };
        assert_eq!(
            lines(&bridge.calendar),
            [
                "Contract dates: 1 August 3044 to 15 December 3044. The date moves to its end when the contract is resolved, never backwards."
            ]
        );
        assert!(matches!(fly(&mut shell, first), Effect::Saved(_)));
        assert_eq!(label(&shell), "1 August 3044", "the start is reached");
        assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
        assert!(shell.deployed(), "the story's next mission, still deployed");
        assert_eq!(label(&shell), "1 August 3044");
        // The second mission's result moves nothing; resolving the
        // deployment applies the end date.
        assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
        assert_eq!(label(&shell), "1 August 3044");
        // Reload before the debrief, then finish: once.
        let file = shell.store.load(AUTOSAVE).unwrap();
        shell.install(file);
        shell.screen = Screen::Bridge;
        shell.prepare_calendar(&source);
        assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
        assert!(!shell.deployed());
        assert_eq!(label(&shell), "15 December 3044");
        let saved = shell.store.load(AUTOSAVE).unwrap().career.calendar;
        assert_eq!(saved, shell.career.as_ref().unwrap().calendar);
        // The board that opens is the story's, and a generated job from it
        // keeps the end date's day.
        assert_eq!(
            shell.contract.as_ref().unwrap().offers[0].definition,
            "mcc1cam1"
        );
        shell.screen = Screen::Contracts;
        let view = board_view(&shell, &source);
        assert_eq!(view.offers[0].dates, "1 June 3045 to 15 October 3045");
        open_board(&mut shell, vec![generated_offer("ran3cam1")]);
        sign_and_depart(&mut shell, &source);
        fly(&mut shell, SUCCESS);
        assert_eq!(label(&shell), "15 January 3045", "December into January");
    }
}

#[test]
fn a_contract_cancelled_unflown_takes_no_time() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3044, 7, 15)),
        vec![authored_offer("betvcam1")],
    );
    sign_and_depart(&mut shell, &source);
    assert!(shell.can_cancel_contract());
    shell.review_cancellation();
    assert!(matches!(shell.cancel_contract(&source), Effect::Saved(_)));
    shell.finish_cinematic();
    assert!(!shell.deployed());
    assert_eq!(label(&shell), "15 July 3044");
    assert_eq!(
        shell
            .store
            .load(AUTOSAVE)
            .unwrap()
            .career
            .calendar
            .unwrap()
            .stamp()
            .label(),
        "15 July 3044"
    );
}

/// A write that fails at the settlement leaves the disk on the departure's
/// save; the mission flown again from that save is charged once.
#[test]
fn a_failed_write_at_settlement_does_not_charge_the_month_twice() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3044, 7, 15)),
        vec![generated_offer("ran3cam1")],
    );
    sign_and_depart(&mut shell, &source);
    let departed = std::fs::read(shell.store.path_of(AUTOSAVE)).unwrap();
    // Put a directory where the autosave's temporary and final files go.
    let root = shell.store.root().to_path_buf();
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::write(&root, b"not a directory").unwrap();
    assert!(!matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert!(shell.notice.is_some());
    assert_eq!(label(&shell), "15 August 3044", "settled in memory, once");
    shell.mission_returned(result(SUCCESS));
    assert_eq!(label(&shell), "15 August 3044");
    // The disk still holds the departure: restore it and fly again.
    std::fs::remove_file(&root).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(shell.store.path_of(AUTOSAVE), departed).unwrap();
    let mut again = Shell::new(shell.store.clone());
    again.install(again.store.load(AUTOSAVE).unwrap());
    again.screen = Screen::Bridge;
    assert_eq!(label(&again), "15 July 3044");
    assert!(matches!(fly(&mut again, SUCCESS), Effect::Saved(_)));
    assert_eq!(label(&again), "15 August 3044");
}

/// A career saved before the calendar: an estimate from what its board
/// shows, the same on every load, and every offer still there.
#[test]
fn a_career_from_before_the_calendar_gets_an_estimate_and_keeps_its_offers() {
    let source = Source::story();
    let mut shell = fixture();
    open_board(
        &mut shell,
        vec![
            authored_offer("mcc1cam1"),
            authored_offer("trawcam1"),
            generated_offer("ran3cam1"),
        ],
    );
    assert!(shell.career.as_ref().unwrap().calendar.is_none());
    let old = shell.write_slot("old").unwrap();
    let bytes = std::fs::read(&old).unwrap();
    assert!(
        !bytes
            .windows(4)
            .any(|w| w == mercs_campaign::save::TAG_CALENDAR),
        "a save from before the calendar carries no chunk"
    );
    let offers = shell.contract.as_ref().unwrap().offers.clone();
    for _ in 0..2 {
        let mut loaded = Shell::new(shell.store.clone());
        loaded.install(loaded.store.load("old").unwrap());
        loaded.screen = Screen::Contracts;
        assert_eq!(
            label(&loaded),
            "",
            "no date is shown before it is estimated"
        );
        loaded.prepare_calendar(&source);
        loaded.prepare_calendar(&source);
        assert_eq!(label(&loaded), "December 3044");
        assert_eq!(loaded.contract.as_ref().unwrap().offers, offers);
        assert_eq!(loaded.picked_offer(), None);
        let view = board_view(&loaded, &source);
        assert!(view.offers.iter().all(|offer| offer.launchable));
    }
    assert_eq!(
        std::fs::read(&old).unwrap(),
        bytes,
        "the old file is untouched"
    );

    // A career saved mid-deployment, its last mission already settled: the
    // deployment is signed from its root and the end still applies; the
    // generated mission settled before the calendar is not charged now.
    for (root, expected) in [
        ("betvcam1", "15 December 3044"),
        ("ran3cam1", "3044 (month not on record)"),
    ] {
        let mut shell = fixture();
        let contract = shell.contract.as_mut().unwrap();
        contract.campaign_year = 3044;
        contract.campaign_type_selector = 2;
        contract.definition = "betwcam1".into();
        contract.success_successors = vec!["mcc1cam1".into()];
        if root == "ran3cam1" {
            contract.generated = generated_offer(root).generated;
            contract.scenario = progression::random_scene(root);
            contract.definition = root.into();
        }
        let career = shell.career.as_mut().unwrap();
        career.deployment.depart(root.into()).unwrap();
        career.deployment.result = Some(true);
        shell.prepare_calendar(&source);
        assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
        assert_eq!(label(&shell), expected, "{root}");
    }
}

#[test]
fn the_linear_campaign_follows_its_scenes_as_an_estimate() {
    let mut source = Source::story();
    source.add("novice", 3, "mcc1scn1", &["Novice1"], &[], Vec::new());
    source.add("novice1", 1, "tra1scn1", &["Novice2"], &[], Vec::new());
    source.add("novice2", 1, "tra2scn1", &["Novice5"], &[], Vec::new());
    source.add("novice5", 2, "bet1scn1", &["Novice8"], &[], Vec::new());
    let mut shell = fixture();
    let career = shell.career.as_mut().unwrap();
    career.mode = Mode::Mercenary;
    // The linear issue keeps only what the lab has committed.
    career.hangar[0].lab_committed = true;
    let contract = shell.contract.as_mut().unwrap();
    *contract = progression::load_definition("novice", &source).unwrap();
    contract.campaign_year = 3039;
    contract.last_mission_success = true;
    shell.prepare_calendar(&source);
    assert_eq!(label(&shell), "June 3044", "the first flight's scene");
    assert_eq!(
        lines(&shell.departure_calendar(&source)),
        ["This campaign's contracts carry no dates."]
    );
    sign_and_depart(&mut shell, &source);
    assert_eq!(shell.contract.as_ref().unwrap().definition, "Novice1");
    assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
    assert_eq!(shell.contract.as_ref().unwrap().definition, "Novice2");
    assert_eq!(label(&shell), "June 3044", "an undated scene");
    assert!(matches!(fly(&mut shell, SUCCESS), Effect::Saved(_)));
    assert!(matches!(proceed(&mut shell, &source), Effect::Saved(_)));
    assert_eq!(shell.contract.as_ref().unwrap().definition, "Novice5");
    assert_eq!(label(&shell), "August 3044");
    assert_eq!(
        shell
            .career
            .as_ref()
            .unwrap()
            .calendar
            .unwrap()
            .signed()
            .map(|s| s.job),
        Some(Job::Undated)
    );
}

#[test]
fn free_play_says_the_board_is_drawn_again_and_names_no_loss() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3052, 7, 1)),
        vec![authored_offer("betvcam1"), generated_offer("ran3cam1")],
    );
    shell.career.as_mut().unwrap().free_play_unlocked = true;
    shell.select_offer(1);
    let view = board_view(&shell, &source);
    assert!(
        warnings(&view.calendar).is_empty(),
        "{:?}",
        lines(&view.calendar)
    );
    let shown = lines(&view.calendar);
    assert!(
        shown.contains(&"COUNTER-INSURGENCY CAMPAIGN stays on the free-play board."),
        "{shown:?}"
    );
    assert!(shown.contains(&"Free play: the board is drawn again after every job."));
    // Its listed period is years behind: taking it moves nothing back.
    shell.select_offer(0);
    let view = board_view(&shell, &source);
    let shown = lines(&view.calendar);
    assert!(
        shown.contains(&"Its listed start, 1 August 3044, has passed."),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"Its listed period is behind the current date. The date would not move.")
    );
    sign_and_depart(&mut shell, &source);
    fly(&mut shell, SUCCESS);
    assert_eq!(label(&shell), "1 July 3052");
}

/// Instant Action is generated too, and has no career to charge.
#[test]
fn instant_action_and_browsing_never_move_the_career_clock() {
    let source = Source::story();
    let mut shell = board(
        Calendar::known(date(3044, 7, 15)),
        vec![generated_offer("ran3cam1"), authored_offer("betvcam1")],
    );
    let before = shell.career.clone();
    for index in [0, 1, 0, 1] {
        shell.select_offer(index);
        let _ = board_view(&shell, &source);
        shell.prepare_calendar(&source);
        shell.prepare_random_offers(&source);
    }
    shell.select_offer(0);
    shell.accept_offer(&source);
    shell.stand_down();
    shell.instant_action();
    shell.close_instant_action();
    assert_eq!(shell.career, before);
    // A result with no mission pending is refused and charges nothing.
    shell.mission_returned(result(SUCCESS));
    assert_eq!(shell.career, before);
    // What was signed is kept: a result for it charges that deployment only.
    let signed = Signed {
        serial: 99,
        job: Job::Generated,
        on_station: false,
        charged: false,
    };
    let mut calendar = before.as_ref().unwrap().calendar.unwrap();
    calendar.sign(signed.serial, signed.job);
    assert_eq!(calendar.signed(), Some(signed));
    assert!(!calendar.settle_flown(98));
}
