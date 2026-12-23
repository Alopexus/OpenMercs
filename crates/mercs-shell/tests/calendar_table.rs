//! Item 17 against the archive: the audited dates are the archive's, and
//! whole careers run through the story with a date that never goes back and
//! never holds a contract up.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test calendar_table -- --ignored --nocapture
//! ```
//!
//! The archive's `MW2SHELL.DLL` must sit beside it: the generated jobs come
//! from its catalogue.

use mercs_campaign::calendar::{self, Date, Precision};
use mercs_campaign::career::Mode;
use mercs_campaign::progression::ResourceSource;
use mercs_campaign::{authored, progression};
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{MissionReturn, View};
use mercs_shell::{Archive, Effect, Screen, Shell};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS};
use std::collections::BTreeSet;

fn archive() -> Archive {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    Archive::open(std::fs::read(&path).expect("the archive should be readable"))
        .expect("the archive should index")
        .with_random_catalog(
            &std::fs::read(path.with_file_name("MW2SHELL.DLL")).expect("MW2SHELL.DLL beside it"),
        )
        .expect("the catalogue should bind")
}

/// Every definition the archive carries whose body states a work period is
/// in the audited table with the same scene and dates, and the table names
/// nothing else.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_audited_dates_are_the_archives() {
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut found = BTreeSet::new();
    let mut definitions = 0;
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        definitions += 1;
        if let Some(window) = calendar::window(&authored::decode(&definition.body)) {
            found.insert((
                name,
                header.scenario.to_ascii_lowercase(),
                (window.begin.year, window.begin.month, window.begin.day),
                (window.end.year, window.end.month, window.end.day),
            ));
        }
    }
    let audited: BTreeSet<_> = calendar::AUDITED
        .iter()
        .map(|row| (row.0.to_owned(), row.1.to_owned(), row.2, row.3))
        .collect();
    assert_eq!(found, audited);
    assert_eq!(definitions, 173, "the archive's definitions");
    assert_eq!(audited.len(), 29);
    // A random contract's template is never read as dated, though one of
    // them (RANVCAM1) carries the fields.
    assert!(progression::window_of("ranvcam1", &source).is_none());
    assert!(progression::window_of("bet1cam1", &source).is_some());
    // Every dated definition the career can reach opens a deployment: none
    // is a mission inside another contract's chain.
    println!("{} dated definitions of {definitions}", audited.len());
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Policy {
    /// The first authored offer, every mission won.
    Story,
    /// Up to two generated jobs before each authored contract.
    Jobs,
    /// The first authored offer, every mission lost the first time it is
    /// flown and won on a repeat (the training missions fly again on a
    /// failure, so a walk that only loses never leaves them).
    Losing,
}

fn result(success: bool) -> MissionReturn {
    MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code: if success { OUTCOME_SUCCESS } else { 3 },
            unknown_08: -1,
            unknown_0c: -1,
            objectives: Vec::new(),
        },
        handoff: CareerHandoff {
            status: 1,
            kills_first: 0,
            kills_second: 0,
        },
        damage: Vec::new(),
        recovery: Vec::new(),
    }
}

struct Walk {
    /// One line a docking: where, and the date.
    log: Vec<String>,
    missions: usize,
    generated: usize,
    ended: &'static str,
    last: Option<(Date, Precision)>,
}

fn stamp(shell: &Shell) -> Option<(Date, Precision)> {
    shell
        .career
        .as_ref()
        .and_then(|career| career.calendar)
        .map(|calendar| (calendar.stamp().date, calendar.stamp().precision))
}

/// Drive a career to its end by `policy`, checking at every step that the
/// date has not gone back and that the step changed something.
fn walk(source: &Archive, mode: Mode, policy: Policy, name: &str) -> Walk {
    let root =
        std::env::temp_dir().join(format!("mercs-calendar-walk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = mode;
    shell.form.unit_name = format!("Walk {name}");
    shell.form.player_name = "Pilot".into();
    assert!(
        matches!(shell.found_company(source), Effect::Saved(_)),
        "{:?}",
        shell.notice
    );
    let mut walk = Walk {
        log: Vec::new(),
        missions: 0,
        generated: 0,
        ended: "the step limit",
        last: stamp(&shell),
    };
    assert!(walk.last.is_some(), "a new career has a date");
    let mut jobs_in_a_row = 0;
    let mut flown = BTreeSet::new();
    let mut state = String::new();
    for _ in 0..2000 {
        shell.prepare_random_offers(source);
        shell.prepare_calendar(source);
        if shell.career.is_none() {
            walk.ended = "the session's end";
            break;
        }
        let now = stamp(&shell);
        assert!(
            now.map(|s| s.0) >= walk.last.map(|s| s.0),
            "the date went back: {:?} after {:?}\n{}",
            now,
            walk.last,
            walk.log.join("\n")
        );
        walk.last = now;
        let seen = format!(
            "{:?} {} {:?} {} {} {:?} {}",
            shell.screen,
            shell.has_salvage(),
            shell.contract.as_ref().map(|c| c.definition.clone()),
            shell.deployed(),
            shell.progression_pending(),
            shell.cinematic(),
            walk.missions,
        );
        assert_ne!(
            seen,
            state,
            "stuck: {:?}\n{}",
            shell.notice,
            walk.log.join("\n")
        );
        state = seen;
        if shell.cinematic().is_some() {
            shell.finish_cinematic();
            continue;
        }
        match shell.screen {
            Screen::StoryComplete => {
                walk.ended = "the story's completion";
                assert!(matches!(shell.finish_story(true, source), Effect::Saved(_)));
                // The credits, then the Bridge.
                shell.finish_cinematic();
                assert!(shell.career.as_ref().unwrap().free_play_unlocked);
                walk.log
                    .push(format!("story complete  {}", shell.date_label()));
                walk.last = stamp(&shell);
                break;
            }
            Screen::Ending => {
                walk.ended = "the career's ending";
                break;
            }
            _ => {}
        }
        if shell.has_salvage() {
            assert!(
                !matches!(shell.open_salvage(source), Effect::None)
                    || shell.screen == Screen::Salvage
            );
            // Leave whatever the pile holds, with the player's word (item 20).
            shell.accept_salvage_leaving_the_rest();
            continue;
        }
        if shell.progression_pending() {
            let from = shell.contract.as_ref().unwrap().definition.clone();
            let effect = shell.continue_from_debrief(source);
            if shell.cinematic().is_none() && shell.screen != Screen::StoryComplete {
                assert!(
                    matches!(effect, Effect::Saved(_)),
                    "{from}: {:?}",
                    shell.notice
                );
            }
            if !shell.deployed() {
                walk.log
                    .push(format!("{from:<9} docked  {}", shell.date_label()));
            }
            continue;
        }
        if !shell.deployed() {
            let contract = shell.contract.as_ref().unwrap();
            if contract.board_open {
                let authored = contract
                    .offers
                    .iter()
                    .position(|o| !o.random && o.launchable);
                let random = contract
                    .offers
                    .iter()
                    .position(|o| o.random && o.launchable);
                let pick = match (policy, authored, random) {
                    (Policy::Jobs, _, Some(random)) if jobs_in_a_row < 2 => random,
                    (_, Some(authored), _) => authored,
                    (_, None, Some(random)) => random,
                    (_, None, None) => panic!("a board with nothing to fly: {:?}", contract.offers),
                };
                jobs_in_a_row = if contract.offers[pick].random {
                    jobs_in_a_row + 1
                } else {
                    0
                };
                shell.select_tab(mercs_shell::Tab::Contracts);
                shell.select_offer(pick);
                let View::Contracts(board) = shell.view(source) else {
                    panic!("not the board: {:?}", shell.screen);
                };
                assert!(!board.calendar.date.is_empty());
                assert!(
                    !board.calendar.lines.is_empty(),
                    "the board says what the job means"
                );
                walk.log.push(format!(
                    "  {} takes {} ({}): {}",
                    board.calendar.date,
                    board.offers[pick].definition,
                    board.offers[pick].dates,
                    board
                        .calendar
                        .lines
                        .iter()
                        .map(|l| format!("{}{}", if l.warning { "! " } else { "" }, l.text))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ));
            }
            shell.accept_offer(source);
            assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
            assert!(
                matches!(shell.depart(source), Effect::Saved(_)),
                "{:?}",
                shell.notice
            );
            shell.finish_takeoff();
            continue;
        }
        // Deployed with nothing pending: fly the mission.
        if shell
            .career
            .as_ref()
            .unwrap()
            .player()
            .unwrap()
            .assigned_mech
            .is_none()
        {
            let mech = shell
                .career
                .as_ref()
                .unwrap()
                .hangar
                .first()
                .and_then(|m| m.identity);
            let Some(mech) = mech else {
                walk.ended = "a company with no Mech";
                break;
            };
            let player = shell
                .career
                .as_ref()
                .unwrap()
                .player()
                .unwrap()
                .identity
                .unwrap();
            shell.assign(player, mech);
        }
        let generated = shell.contract.as_ref().unwrap().generated.is_some();
        let before = stamp(&shell).unwrap();
        let Effect::Launch(_) = shell.launch() else {
            panic!("the launch was refused: {:?}", shell.notice);
        };
        let first_time = flown.insert(
            shell
                .contract
                .as_ref()
                .unwrap()
                .definition
                .to_ascii_lowercase(),
        );
        shell.mission_returned(result(policy != Policy::Losing || !first_time));
        walk.missions += 1;
        if generated {
            walk.generated += 1;
            // Exactly one calendar month, whatever the outcome.
            let after = stamp(&shell).unwrap();
            let months = (after.0.year - before.0.year) * 12 + i32::from(after.0.month)
                - i32::from(before.0.month);
            assert_eq!(months, 1, "{before:?} to {after:?}");
            assert_eq!(after.1, before.1);
        }
    }
    walk
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn careers_walk_the_story_with_a_date_that_never_goes_back() {
    let source = archive();
    for (policy, name) in [
        (Policy::Story, "story"),
        (Policy::Jobs, "jobs"),
        (Policy::Losing, "losing"),
    ] {
        let walk = walk(&source, Mode::MercenaryCommander, policy, name);
        println!(
            "== {name}: {} missions ({} generated), ended at {}, date {:?}",
            walk.missions, walk.generated, walk.ended, walk.last
        );
        for line in &walk.log {
            println!("{line}");
        }
        assert_ne!(walk.ended, "the step limit", "{name}");
        if policy != Policy::Losing {
            assert_eq!(walk.ended, "the story's completion", "{name}");
            let (date, precision) = walk.last.unwrap();
            assert_eq!(precision, Precision::Day);
            // LUT1CAM1's verified end is the last date on the story's road.
            assert!(date >= Date::new(3052, 6, 15).unwrap(), "{name}: {date:?}");
        }
        if policy == Policy::Jobs {
            assert!(walk.generated >= 10, "{name}: {}", walk.generated);
        }
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_linear_campaign_walks_to_its_end_on_estimates() {
    let source = archive();
    let walk = walk(&source, Mode::Mercenary, Policy::Story, "linear");
    println!(
        "== linear: {} missions, ended at {}, date {:?}",
        walk.missions, walk.ended, walk.last
    );
    assert_ne!(walk.ended, "the step limit");
    assert_eq!(walk.generated, 0);
    let (date, precision) = walk.last.unwrap();
    assert_eq!(precision, Precision::Month, "an estimate throughout");
    assert_eq!((date.year, date.month), (3052, 1), "LUT1's listed start");
}
