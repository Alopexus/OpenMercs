//! Item 28: **what the shell shows for Sigurd's contract**, field by field
//! beside a contract known to be whole (`BET1CAM1`). Each mission of the two
//! chains is walked through every screen that shows a contract or a
//! mission (the board's offer line, the contract page, the MercNet dispatch,
//! the departure review, the briefing's orders and journal, the debrief on
//! both outcomes), and each field is printed as *in the archive*, *read*
//! and *shown*. The table it prints is `docs/behavior/sigurd-contract-fields.md`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test sigurd_fields -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::Mode;
use mercs_campaign::progression::{self, ResourceSource};
use mercs_campaign::{authored, records};
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{MissionReturn, View};
use mercs_shell::{Archive, Effect, Screen, Shell, Tab};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS};
use std::path::{Path, PathBuf};

fn prj() -> PathBuf {
    PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"))
}

fn archive() -> Archive {
    Archive::open(std::fs::read(prj()).expect("the archive should be readable"))
        .expect("the archive should index")
}

fn result(success: bool) -> MissionReturn {
    MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        result: MissionResult {
            tag: *b"MRES",
            outcome_code: if success { OUTCOME_SUCCESS } else { 0 },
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

/// A new Commander company with `first` as its board's one offer.
fn company(source: &Archive, first: &str, tag: &str) -> Shell {
    let root = std::env::temp_dir().join(format!("mercs-sigurd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Sigurd Walk".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(source), Effect::Saved(_)));
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let mut board = shell.contract.clone().unwrap();
    board.board_open = true;
    board.last_mission_success = true;
    board.success_successors = vec![first.to_owned()];
    board.offers = progression::offers(shell.career.as_ref().unwrap(), &board, source);
    shell.contract = Some(board);
    shell
}

/// Seat the player in the company's first Mech, if unseated.
fn seat(shell: &mut Shell) {
    let career = shell.career.as_ref().unwrap();
    let player = career.player().unwrap();
    if player.assigned_mech.is_none() {
        let (person, mech) = (
            player.identity.unwrap(),
            career.hangar.first().and_then(|m| m.identity).unwrap(),
        );
        shell.assign(person, mech);
    }
}

/// One mission's fields as the screens hold them.
#[derive(Debug, Default)]
struct Seen {
    definition: String,
    scene: String,
    presentation: [String; 6],
    board_line: Option<String>,
    page_lines: usize,
    page_pay: i32,
    page_salvage: bool,
    news_in_archive: String,
    news_shown: usize,
    body_in_archive: String,
    body_shown: usize,
    dispatched: bool,
    departure: Option<String>,
    orders_resource: String,
    orders_in_archive: bool,
    original_orders_resource: String,
    original_orders_in_archive: bool,
    orders_shown: usize,
    journal_shown: usize,
    objectives_in_orders: usize,
    debrief: [(String, bool, usize, usize); 2],
}

fn plain_len(blocks: &[authored::Block]) -> usize {
    authored::plain(blocks).len()
}

/// Walk the contract `first` from its board offer, winning each mission
/// before mission `stop` (counted from 0), and read that mission's screens;
/// `outcome` is how it is flown. `None` when the deployment is over before
/// it.
fn walk(source: &Archive, first: &str, stop: usize, outcome: bool) -> Option<Seen> {
    let mut shell = company(source, first, &format!("{first}-{stop}-{outcome}"));
    let mut seen = Seen::default();
    for index in 0..=stop {
        let here = index == stop;
        if index > 0 && !shell.deployed() {
            return None;
        }
        if index == 0 {
            shell.select_tab(Tab::Contracts);
            shell.select_offer(0);
            let View::Contracts(board) = shell.view(source) else {
                panic!("not the board: {:?}", shell.screen);
            };
            if here {
                let offer = &board.offers[0];
                seen.board_line = Some(format!(
                    "{} · {} · {} · pays {} · scene {}",
                    offer.definition, offer.faction, offer.dates, offer.award_a, offer.scenario
                ));
            }
            shell.accept_offer(source);
            assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
            let View::Departure(departure) = shell.view(source) else {
                panic!("not the departure");
            };
            if here {
                seen.departure = Some(format!(
                    "{} · {}",
                    departure.definition,
                    departure
                        .calendar
                        .lines
                        .first()
                        .map_or("", |l| l.text.as_str())
                ));
            }
            assert!(
                matches!(shell.depart(source), Effect::Saved(_)),
                "{:?}",
                shell.notice
            );
            shell.finish_takeoff();
        }
        let contract = shell.contract.clone().unwrap();
        let name = contract.definition.to_ascii_lowercase();
        let name = name.as_str();
        if here {
            let definition = source.definition(name).unwrap();
            seen.definition = name.to_string();
            seen.scene = contract.scenario.clone();
            seen.presentation = contract.presentation_names.clone();
            seen.news_in_archive = authored::decode(&definition.news);
            seen.body_in_archive = authored::decode(&definition.body);
            // The contract page.
            shell.select_tab(Tab::Contracts);
            let View::Contracts(board) = shell.view(source) else {
                panic!("not the contract page");
            };
            let detail = board.detail.expect("the contract page's detail");
            seen.page_lines = detail.body_blocks.len();
            seen.page_pay = detail.award_a;
            seen.page_salvage = detail.salvage_allowed;
            // The dispatch.
            shell.select_tab(Tab::MercNet);
            let View::MercNet(news) = shell.view(source) else {
                panic!("not MercNet");
            };
            let at = news
                .dispatches
                .iter()
                .position(|d| d.definition.eq_ignore_ascii_case(name));
            seen.dispatched = at.is_some();
            if let Some(at) = at {
                shell.select_dispatch(at);
                let View::MercNet(news) = shell.view(source) else {
                    panic!("not MercNet");
                };
                seen.news_shown = plain_len(&news.news);
                seen.body_shown = plain_len(&news.body);
            }
            // The briefing.
            seen.orders_resource = contract.presentation_names[0].to_ascii_lowercase();
            seen.orders_in_archive = source.briefing_orders(&seen.orders_resource).is_some();
            seen.original_orders_resource =
                format!("{}brf1", &contract.scenario[..4]).to_ascii_lowercase();
            seen.original_orders_in_archive = source
                .briefing_orders(&seen.original_orders_resource)
                .is_some();
        }
        seat(&mut shell);
        shell.select_tab(Tab::Bridge);
        shell.accept_offer(source);
        assert_eq!(shell.screen, Screen::Briefing, "{name}: {:?}", shell.notice);
        if here {
            let View::Briefing(briefing) = shell.view(source) else {
                panic!("not the briefing");
            };
            seen.orders_shown = plain_len(&briefing.orders_page);
            seen.journal_shown = briefing.journal.as_deref().map_or(0, plain_len);
            seen.objectives_in_orders = briefing
                .orders_page
                .iter()
                .filter(|b| matches!(b, authored::Block::Objective { .. }))
                .count();
        }
        let Effect::Launch(_) = shell.launch() else {
            panic!("{name}: the launch was refused: {:?}", shell.notice);
        };
        let success = !here || outcome;
        shell.mission_returned(result(success));
        while shell.cinematic().is_some() {
            shell.finish_cinematic();
        }
        if here {
            let View::Debrief(debrief) = shell.view(source) else {
                panic!("{name}: not the debrief: {:?}", shell.screen);
            };
            let text = debrief.text.expect("the debrief's text");
            seen.debrief[usize::from(!outcome)] = (
                text.name.clone(),
                text.on_file,
                plain_len(&text.report),
                text.news.as_deref().map_or(0, plain_len),
            );
            return Some(seen);
        }
        // On to the next mission: leave any salvage, continue the contract.
        for _ in 0..8 {
            while shell.cinematic().is_some() {
                shell.finish_cinematic();
            }
            if shell.has_salvage() {
                shell.open_salvage(source);
                shell.accept_salvage_leaving_the_rest();
            } else if shell.progression_pending() {
                shell.continue_from_debrief(source);
            } else {
                break;
            }
        }
    }
    None
}

/// Every group of the archive that names `stem`, and every file of the
/// install tree beside it whose stem is `stem`.
fn resolve(bytes: &[u8], install: &Path, stem: &str) -> (Vec<String>, Vec<String>) {
    let mut groups = Vec::new();
    if !stem.trim().is_empty() {
        let directory = mercs_formats::prj_directory::parse_directory(bytes).unwrap();
        for group in &directory.groups {
            if let Ok(index) = mercs_formats::prj_directory::parse_group(bytes, &group.tag)
                && index
                    .symbols
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(stem.trim()))
            {
                groups.push(group.tag.clone());
            }
        }
    }
    let mut files = Vec::new();
    let mut stack = vec![install.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if !stem.trim().is_empty()
                && path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(stem.trim()))
            {
                files.push(
                    path.strip_prefix(install)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                );
            }
        }
    }
    (groups, files)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sigurd_and_bet1_show_what_the_archive_holds() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let mut walked = Vec::new();
    // Sigurd is two contracts: SIG1 runs to SIG3 and ends on a board, which
    // offers SIG4.
    for first in ["bet1cam1", "sig1cam1", "sig4cam1"] {
        for stop in 0..12 {
            let Some(won) = walk(&source, first, stop, true) else {
                break;
            };
            let lost = walk(&source, first, stop, false).expect("the same mission lost");
            walked.push(won.definition.clone());
            let mut seen = won;
            seen.debrief[1] = lost.debrief[1].clone();
            println!("== {} ({})", seen.definition.to_uppercase(), seen.scene);
            if let Some(line) = &seen.board_line {
                println!("  board line      {line}");
            } else {
                println!("  board line      (a mission inside the contract: no offer)");
            }
            println!(
                "  contract page   {} blocks of the body; pay {}; salvage {}",
                seen.page_lines,
                seen.page_pay,
                if seen.page_salvage { "allowed" } else { "none" }
            );
            let placeholder =
                records::dispatch_placeholder(&records::authored_text(&seen.news_in_archive, ""));
            println!(
                "  dispatch news   archive {} chars{}; shown {} chars",
                seen.news_in_archive.len(),
                if placeholder {
                    " (the developers' placeholder)"
                } else {
                    ""
                },
                seen.news_shown
            );
            let body_placeholder =
                records::dispatch_placeholder(&records::authored_text(&seen.body_in_archive, ""));
            println!(
                "  dispatch body   archive {} chars{}; dispatch delivered {}; shown {} chars",
                seen.body_in_archive.len(),
                if body_placeholder {
                    " (the developers' placeholder)"
                } else {
                    ""
                },
                seen.dispatched,
                seen.body_shown
            );
            println!(
                "  departure       {}",
                seen.departure
                    .as_deref()
                    .unwrap_or("(none: no departure inside a contract)")
            );
            println!(
                "  orders          presentation 0 {} in archive {}; the scene's {} in archive {}; shown {} chars, {} objective lines; journal {} chars",
                seen.orders_resource,
                seen.orders_in_archive,
                seen.original_orders_resource,
                seen.original_orders_in_archive,
                seen.orders_shown,
                seen.objectives_in_orders,
                seen.journal_shown
            );
            for (label, (name, on_file, report, news)) in ["won", "lost"].iter().zip(&seen.debrief)
            {
                println!(
                    "  debrief {label:<5}   {name} on file {on_file}; report {report} chars; news {news} chars"
                );
            }
            for (index, name) in seen.presentation.iter().enumerate() {
                let (groups, files) = resolve(source.bytes(), &install, name);
                println!(
                    "  presentation {index} {:<10} PRJ {groups:?} install {files:?}",
                    format!("{name:?}")
                );
            }
            // What the archive holds is read and shown.
            assert!(
                seen.page_lines > 0,
                "{}: the contract page",
                seen.definition
            );
            if !body_placeholder && !seen.body_in_archive.trim().is_empty() {
                assert!(
                    seen.body_shown > 0,
                    "{}: the dispatch's body",
                    seen.definition
                );
            }
            if !placeholder && !seen.news_in_archive.trim().is_empty() {
                assert!(
                    seen.news_shown > 0,
                    "{}: the dispatch's news",
                    seen.definition
                );
            }
            // The briefing is the scene's own (`0x100076EB`: the scene's
            // first four characters and `BRF1`), whatever presentation
            // name 0 says: its orders, their objectives and its journal.
            assert!(
                seen.original_orders_in_archive,
                "{}: the scene's briefing",
                seen.definition
            );
            assert!(
                seen.orders_shown > 0 && seen.objectives_in_orders > 0 && seen.journal_shown > 0,
                "{}: the briefing shows {} chars, {} objectives, a journal of {} chars",
                seen.definition,
                seen.orders_shown,
                seen.objectives_in_orders,
                seen.journal_shown
            );
            for (name, on_file, report, _) in &seen.debrief {
                assert!(*on_file && *report > 0, "{}: {name}", seen.definition);
            }
        }
    }
    println!("walked: {walked:?}");
    assert_eq!(
        walked,
        [
            "bet1cam1", "bet2cam1", "bet3cam1", "sig1cam1", "sig2cam1", "sig3cam1", "sig4cam1"
        ]
    );
}

/// **Every definition's briefing is its scene's** (item 28): the shell
/// shows the orders of the scene's first four characters and `BRF1`, as
/// the original's `0x100076EB` loads them, and not of presentation name 0
/// (the briefing movie), which is `NODATA` on Sigurd's and four Jandex-era
/// contracts and names `IVA2BRF1` on `IVA4CAM1`. A definition whose scene
/// has no briefing (a random contract's template) keeps the old reading.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_briefing_reads_its_scenes_orders() {
    use mercs_formats::proofread::{self, Field};
    let source = archive();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut shell = company(&source, "bet1cam1", "census");
    let (mut checked, mut differ) = (0, Vec::new());
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if progression::is_random(&name) {
            continue;
        }
        let Some(header) = source.definition(&name).and_then(|d| d.header) else {
            continue;
        };
        let Some(prefix) = header.scenario.get(..4) else {
            continue;
        };
        let scene_orders = format!("{prefix}brf1").to_ascii_lowercase();
        let Some(raw) = source.briefing_orders(&scene_orders) else {
            continue;
        };
        checked += 1;
        if !header.presentation_names[0].eq_ignore_ascii_case(&scene_orders) {
            differ.push(format!("{name}:{}", header.presentation_names[0]));
        }
        let contract = progression::load_definition(&name, &source).unwrap();
        let career = shell.career.as_mut().unwrap();
        career.deployment = Default::default();
        career.deployment.depart(name.clone()).unwrap();
        shell.contract = Some(contract);
        shell.screen = Screen::Briefing;
        let View::Briefing(briefing) = shell.view(&source) else {
            panic!("{name}: not the briefing");
        };
        let want = records::authored_text(
            &proofread::correct(&scene_orders, Field::Orders, &raw),
            "Pilot",
        );
        assert_eq!(
            briefing.orders.as_deref(),
            Some(want.as_str()),
            "{name} (scene {}, presentation 0 {:?}) shows another briefing",
            header.scenario,
            header.presentation_names[0]
        );
        assert!(briefing.journal.is_some(), "{name}: the journal");
    }
    println!(
        "{checked} definitions with a scene briefing; {} name another in presentation 0: {}",
        differ.len(),
        differ.join(" ")
    );
}
