//! **What every contract a board can offer shows on its briefing**, field by
//! field, after a tester found `MASCCAM1` with no JOURNAL tab and no briefing
//! transmission. `MASCCAM1` is walked through the shell's own screens (the
//! board's offer line, the contract page, the MercNet dispatch, the departure
//! review, the briefing and the debrief on both outcomes), as
//! `sigurd_fields.rs` walks Sigurd's. Then every mission of every contract a
//! board can offer, from the Commander's and the Mercenary's first boards and
//! the free play's named scenarios, is opened at its briefing, and each one
//! without a journal or a transmission is listed with what the original's
//! files hold for it. The tables are `docs/behavior/contract-briefing-fields.md`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test contract_fields -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::Mode;
use mercs_campaign::progression::{self, Next, ResourceSource};
use mercs_campaign::{authored, records};
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{MissionReturn, View};
use mercs_shell::{Archive, Effect, Screen, Shell, Tab};
use mercs_sim::result::{CareerHandoff, MissionResult, OUTCOME_SUCCESS};
use std::collections::BTreeSet;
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
    let root = std::env::temp_dir().join(format!("mercs-fields-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Field Walk".into();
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

fn plain_len(blocks: &[authored::Block]) -> usize {
    authored::plain(blocks).len()
}

/// Every group of the archive that names `stem`, and every file of the
/// install tree beside it whose stem is `stem`.
fn resolve(bytes: &[u8], install: &Path, stem: &str) -> (Vec<String>, Vec<String>) {
    let stem = stem.trim();
    let mut groups = Vec::new();
    if stem.is_empty() {
        return (groups, Vec::new());
    }
    let directory = mercs_formats::prj_directory::parse_directory(bytes).unwrap();
    for group in &directory.groups {
        if let Ok(index) = mercs_formats::prj_directory::parse_group(bytes, &group.tag)
            && index
                .symbols
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(stem))
        {
            groups.push(group.tag.clone());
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
            } else if path
                .file_stem()
                .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(stem))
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

/// The briefing movie's file, as the client's player finds it: `<name>.smk`
/// in the install tree's `SMK` folder.
fn movie(install: &Path, name: &str) -> Option<String> {
    let wanted = format!("{}.smk", name.trim());
    std::fs::read_dir(install.join("SMK"))
        .ok()?
        .flatten()
        .find(|e| {
            e.file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(&wanted)
        })
        .map(|e| format!("SMK\\{}", e.file_name().to_string_lossy()))
}

/// One mission's briefing, as the shell's view holds it.
struct Briefing {
    scene: String,
    scene_orders: String,
    scene_orders_in_archive: bool,
    movie_name: String,
    movie_file: Option<String>,
    orders_shown: usize,
    objectives: usize,
    journal: Option<usize>,
}

fn briefing(shell: &mut Shell, source: &Archive, install: &Path, name: &str) -> Option<Briefing> {
    let header = source.definition(name)?.header?;
    let contract = progression::load_definition(name, source).ok()?;
    let career = shell.career.as_mut().unwrap();
    career.deployment = Default::default();
    career.deployment.depart(name.to_owned()).unwrap();
    shell.contract = Some(contract);
    shell.screen = Screen::Briefing;
    shell.briefing_page(false);
    let View::Briefing(view) = shell.view(source) else {
        panic!("{name}: not the briefing");
    };
    let scene_orders = header
        .scenario
        .get(..4)
        .map(|p| format!("{p}brf1").to_ascii_lowercase())
        .unwrap_or_default();
    Some(Briefing {
        scene: header.scenario.clone(),
        scene_orders_in_archive: source.briefing_orders(&scene_orders).is_some(),
        scene_orders,
        movie_name: view.video.clone(),
        movie_file: movie(install, &view.video),
        orders_shown: plain_len(&view.orders_page),
        objectives: view
            .orders_page
            .iter()
            .filter(|b| matches!(b, authored::Block::Objective { .. }))
            .count(),
        journal: view.journal.as_deref().map(plain_len),
    })
}

/// Every definition a mission of the contract `root` can load, over both
/// outcomes, in the order met, with `root` first; and the boards it ends on.
fn missions(root: &str, source: &Archive) -> (Vec<String>, Vec<Vec<String>>) {
    let (mut order, mut boards) = (Vec::new(), Vec::new());
    let mut seen = BTreeSet::new();
    let mut queue = vec![root.to_ascii_lowercase()];
    while !queue.is_empty() {
        let name = queue.remove(0);
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        order.push(name.clone());
        if header.campaign_type_selector == 4 {
            continue;
        }
        for success in [true, false] {
            match progression::selected(
                Mode::MercenaryCommander,
                header.campaign_type_selector,
                success,
                &definition.success_successors,
                &definition.failure_successors,
            ) {
                Ok(Next::Load(next)) => queue.push(next.to_ascii_lowercase()),
                Ok(Next::Board) => boards.push(if success {
                    definition.success_successors.clone()
                } else {
                    definition.failure_successors.clone()
                }),
                _ => {}
            }
        }
    }
    (order, boards)
}

/// Every contract a board can offer, with the missions each can fly: the
/// two careers' first boards, every board those contracts end on, and the
/// free play's named scenarios. Random contracts are generated, not read.
fn offerable(source: &Archive) -> Vec<(String, Vec<String>)> {
    let mut contracts = Vec::new();
    let mut seen = BTreeSet::new();
    let mut queue: Vec<String> = Vec::new();
    for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
        let start = progression::start_definition(mode).to_ascii_lowercase();
        let definition = source.definition(&start).unwrap();
        queue.extend(definition.success_successors.iter().cloned());
        queue.extend(definition.failure_successors.iter().cloned());
    }
    for scene in progression::NAMED_SCENARIOS_TABLE {
        let mut name = scene.as_bytes()[..4].to_vec();
        name.extend_from_slice(b"cam");
        name.extend_from_slice(&scene.as_bytes()[7..]);
        queue.push(String::from_utf8_lossy(&name).into_owned());
    }
    while !queue.is_empty() {
        let name = queue.remove(0).to_ascii_lowercase();
        if progression::is_random(&name)
            || name.eq_ignore_ascii_case(progression::DEATH)
            || !seen.insert(name.clone())
        {
            continue;
        }
        if source.definition(&name).and_then(|d| d.header).is_none() {
            println!("offered but not defined: {name}");
            continue;
        }
        let (flown, boards) = missions(&name, source);
        for board in boards {
            queue.extend(board);
        }
        contracts.push((name, flown));
    }
    contracts
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn masccam1_shows_what_the_archive_holds() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let name = "masccam1";
    let mut rows = Vec::new();
    for outcome in [true, false] {
        let mut shell = company(&source, name, &format!("masc-{outcome}"));
        shell.select_tab(Tab::Contracts);
        shell.select_offer(0);
        let View::Contracts(board) = shell.view(&source) else {
            panic!("not the board");
        };
        let offer = &board.offers[0];
        let line = format!(
            "{} · {} · {} · pays {} · scene {}",
            offer.definition, offer.faction, offer.dates, offer.award_a, offer.scenario
        );
        shell.accept_offer(&source);
        assert_eq!(shell.screen, Screen::Departure, "{:?}", shell.notice);
        let View::Departure(departure) = shell.view(&source) else {
            panic!("not the departure");
        };
        let departure = format!(
            "{} · {}",
            departure.definition,
            departure
                .calendar
                .lines
                .first()
                .map_or("", |l| l.text.as_str())
        );
        assert!(matches!(shell.depart(&source), Effect::Saved(_)));
        shell.finish_takeoff();
        let contract = shell.contract.clone().unwrap();
        let definition = source.definition(name).unwrap();
        shell.select_tab(Tab::Contracts);
        let View::Contracts(board) = shell.view(&source) else {
            panic!("not the contract page");
        };
        let detail = board.detail.expect("the contract page's detail");
        shell.select_tab(Tab::MercNet);
        let View::MercNet(news) = shell.view(&source) else {
            panic!("not MercNet");
        };
        let at = news
            .dispatches
            .iter()
            .position(|d| d.definition.eq_ignore_ascii_case(name));
        let (mut news_shown, mut body_shown) = (0, 0);
        if let Some(at) = at {
            shell.select_dispatch(at);
            let View::MercNet(news) = shell.view(&source) else {
                panic!("not MercNet");
            };
            news_shown = plain_len(&news.news);
            body_shown = plain_len(&news.body);
        }
        seat(&mut shell);
        shell.select_tab(Tab::Bridge);
        shell.accept_offer(&source);
        assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
        let View::Briefing(view) = shell.view(&source) else {
            panic!("not the briefing");
        };
        let orders = plain_len(&view.orders_page);
        let objectives = view
            .orders_page
            .iter()
            .filter(|b| matches!(b, authored::Block::Objective { .. }))
            .count();
        let journal = view.journal.as_deref().map(plain_len);
        let video = view.video.clone();
        let Effect::Launch(_) = shell.launch() else {
            panic!("the launch was refused: {:?}", shell.notice);
        };
        shell.mission_returned(result(outcome));
        while shell.cinematic().is_some() {
            shell.finish_cinematic();
        }
        let View::Debrief(debrief) = shell.view(&source) else {
            panic!("not the debrief: {:?}", shell.screen);
        };
        let text = debrief.text.expect("the debrief's text");
        let debrief = format!(
            "{} on file {}; report {} chars; news {} chars",
            text.name,
            text.on_file,
            plain_len(&text.report),
            text.news.as_deref().map_or(0, plain_len)
        );
        if outcome {
            let news_raw = authored::decode(&definition.news);
            let body_raw = authored::decode(&definition.body);
            rows.push(format!(
                "== {} ({})",
                name.to_uppercase(),
                contract.scenario
            ));
            rows.push(format!("  board line      {line}"));
            rows.push(format!(
                "  contract page   {} blocks; pay {}; salvage {}",
                detail.body_blocks.len(),
                detail.award_a,
                if detail.salvage_allowed {
                    "allowed"
                } else {
                    "none"
                }
            ));
            rows.push(format!(
                "  dispatch        delivered {}; news archive {} chars (placeholder {}), shown {}; body archive {} chars (placeholder {}), shown {}",
                at.is_some(),
                news_raw.len(),
                records::dispatch_placeholder(&records::authored_text(&news_raw, "")),
                news_shown,
                body_raw.len(),
                records::dispatch_placeholder(&records::authored_text(&body_raw, "")),
                body_shown
            ));
            rows.push(format!("  departure       {departure}"));
            rows.push(format!(
                "  briefing        orders {orders} chars, {objectives} objective lines; journal {journal:?}; movie {video:?} -> {:?}",
                movie(&install, &video)
            ));
            for (index, stem) in contract.presentation_names.iter().enumerate() {
                let (groups, files) = resolve(source.bytes(), &install, stem);
                rows.push(format!(
                    "  presentation {index} {:<10} PRJ {groups:?} install {files:?}",
                    format!("{stem:?}")
                ));
            }
            let prefix = &contract.scenario[..4];
            for stem in [
                contract.scenario.clone(),
                format!("{prefix}brf1"),
                format!("{prefix}dbfs"),
                format!("{prefix}dbff"),
            ] {
                let (groups, files) = resolve(source.bytes(), &install, &stem);
                rows.push(format!(
                    "  scene resource {:<10} PRJ {groups:?} install {files:?}",
                    format!("{stem:?}")
                ));
            }
        }
        rows.push(format!(
            "  debrief {:<5}   {debrief}",
            if outcome { "won" } else { "lost" }
        ));
    }
    for row in &rows {
        println!("{row}");
    }
}

/// `MASCCAM1`'s briefing, at the screen: the scene's orders with their
/// objectives, a journal (so a JOURNAL tab, on the desktop and on touch, both
/// of which draw the tab when the view holds one), and the transmission the
/// original plays, `NODATA.SMK`, because the definition names no other.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn masccam1_briefing_has_its_journal_and_the_originals_transmission() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let mut shell = company(&source, "bet1cam1", "masc-briefing");
    let b = briefing(&mut shell, &source, &install, "masccam1").expect("MASCCAM1 is defined");
    assert_eq!(b.scene_orders, "myb1brf1");
    assert!(b.scene_orders_in_archive);
    assert!(
        b.orders_shown > 0 && b.objectives > 0,
        "MASCCAM1 shows {} chars of orders and {} objectives",
        b.orders_shown,
        b.objectives
    );
    assert!(
        b.journal.is_some_and(|j| j > 0),
        "MASCCAM1 has no journal: {:?}",
        b.journal
    );
    assert!(b.movie_name.eq_ignore_ascii_case("nodata"));
    assert_eq!(b.movie_file.as_deref(), Some("SMK\\NODATA.SMK"));
    // The original has no clip of this scene's briefing anywhere.
    let (groups, files) = resolve(source.bytes(), &install, "myb1brf1");
    assert_eq!(groups, ["BWD"], "only the text");
    assert!(files.is_empty(), "{files:?}");
}

/// **Sigurd's first Commander mission plays its scene's own clip.** The
/// definition `SIG1CAM1` names `NODATA`, while the Mercenary mode's
/// `NOVICE24`, which flies the same scene, plays `SIG1BRF1.SMK`, the only
/// clip shipped for it (eight seconds, no sound). The owner took the
/// Commander's `NODATA` for the developers' oversight; the briefing's
/// transmission now plays `SIG1BRF1`, in both presets.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig1cam1_briefing_plays_its_scenes_own_clip() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let definition = progression::load_definition("sig1cam1", &source).expect("SIG1CAM1 loads");
    assert!(
        definition.presentation_names[0].eq_ignore_ascii_case("nodata"),
        "the definition itself still names NODATA: {:?}",
        definition.presentation_names[0]
    );
    let novice = progression::load_definition("novice24", &source).expect("NOVICE24 loads");
    assert!(novice.scenario.eq_ignore_ascii_case(&definition.scenario));
    assert!(novice.presentation_names[0].eq_ignore_ascii_case("sig1brf1"));
    let mut shell = company(&source, "bet1cam1", "sig1-briefing");
    let b = briefing(&mut shell, &source, &install, "sig1cam1").expect("SIG1CAM1 is defined");
    assert!(
        b.movie_name.eq_ignore_ascii_case("sig1brf1"),
        "SIG1CAM1's briefing plays {:?}",
        b.movie_name
    );
    assert_eq!(b.movie_file.as_deref(), Some("SMK\\SIG1BRF1.SMK"));
    assert!(b.journal.is_some_and(|j| j > 0) && b.objectives > 0);
}

/// **Every correction of a briefing's clip is held to the archive**: its
/// definition loads and names what the row expects, the clip is in the
/// install tree's `SMK` folder, it is the clip of the definition's own scene
/// (the scene's four characters and `BRF1`), and the definition the row
/// cites flies that scene and plays it. The briefing's view plays it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_briefing_clip_correction_is_held_to_the_archive() {
    use mercs_shell::shell::{BRIEFING_CLIP_CORRECTIONS, briefing_clip};
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let mut shell = company(&source, "bet1cam1", "clip-audit");
    for row in BRIEFING_CLIP_CORRECTIONS {
        let contract = progression::load_definition(row.definition, &source)
            .unwrap_or_else(|e| panic!("{}: {e:?}", row.definition));
        assert!(
            contract.presentation_names[0].eq_ignore_ascii_case(row.names),
            "{} names {:?}, not {}",
            row.definition,
            contract.presentation_names[0],
            row.names
        );
        assert_eq!(briefing_clip(&contract), row.plays);
        assert_eq!(
            format!("{}brf1", &contract.scenario[..4]).to_ascii_lowercase(),
            row.plays,
            "{}: the clip is the scene's own",
            row.definition
        );
        let file = movie(&install, row.plays);
        assert!(
            file.is_some(),
            "{}: no SMK\\{}.SMK",
            row.definition,
            row.plays
        );
        let other = progression::load_definition(row.played_by, &source).unwrap();
        assert!(other.scenario.eq_ignore_ascii_case(&contract.scenario));
        assert!(other.presentation_names[0].eq_ignore_ascii_case(row.plays));
        let b = briefing(&mut shell, &source, &install, row.definition).unwrap();
        assert_eq!(b.movie_file, file);
        println!(
            "{} names {:?}; plays {:?} ({}), as {} does",
            row.definition,
            contract.presentation_names[0],
            b.movie_name,
            b.movie_file.as_deref().unwrap_or("NO FILE"),
            row.played_by
        );
    }
}

/// The missions whose definition names `NODATA` as its briefing movie and
/// that play it: the original's "NO DATA AVAILABLE" clip, as the original
/// does. `SIG1CAM1` names it too and plays its scene's own clip instead.
const NO_DATA: [&str; 9] = [
    "sig2cam1", "sig5cam1", "sig3cam1", "sig4cam1", "masbcam1", "masccam1", "masgcam1", "masdcam1",
    "mas2cam1",
];

/// The missions whose definition names `NODATA` and whose briefing plays a
/// clip of the scene's own, with that clip.
const CORRECTED: [(&str, &str); 1] = [("sig1cam1", "SMK\\SIG1BRF1.SMK")];

/// Every clip of the install tree whose stem begins with `prefix` (a
/// scene's first four characters), and every symbol of the archive that
/// names `<prefix>brf` outside the briefings' text (`BWD`).
fn clips_of_scene(bytes: &[u8], install: &Path, prefix: &str) -> Vec<String> {
    let prefix = prefix.to_ascii_lowercase();
    let mut found = Vec::new();
    let directory = mercs_formats::prj_directory::parse_directory(bytes).unwrap();
    for group in directory.groups.iter().filter(|g| g.tag != "BWD") {
        if let Ok(index) = mercs_formats::prj_directory::parse_group(bytes, &group.tag) {
            for symbol in &index.symbols {
                if symbol
                    .name
                    .to_ascii_lowercase()
                    .starts_with(&format!("{prefix}brf"))
                {
                    found.push(format!("{}:{}", group.tag, symbol.name));
                }
            }
        }
    }
    let mut stack = vec![install.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("smk"))
                && path.file_stem().is_some_and(|s| {
                    s.to_string_lossy()
                        .to_ascii_lowercase()
                        .starts_with(&prefix)
                })
            {
                found.push(
                    path.strip_prefix(install)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                );
            }
        }
    }
    found
}

/// The missions whose definition names a briefing movie that is in neither
/// the archive nor the install tree: the Mercenary mode's second and third
/// Sigurd missions name `sig2brf1` and `sig3brf1`, and only `SIG1BRF1.SMK`
/// was shipped.
const NO_FILE: [&str; 2] = ["novice25", "novice26"];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_offerable_mission_shows_its_journal_and_its_transmission() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let mut shell = company(&source, "bet1cam1", "census");
    let contracts = offerable(&source);
    let (mut flown, mut no_data, mut no_file, mut faults) =
        (BTreeSet::new(), Vec::new(), Vec::new(), Vec::new());
    let mut corrected = Vec::new();
    for (contract, missions) in &contracts {
        println!(
            "contract {} flies {}",
            contract.to_uppercase(),
            missions.join(" ")
        );
        for name in missions {
            if !flown.insert(name.clone()) {
                continue;
            }
            let Some(b) = briefing(&mut shell, &source, &install, name) else {
                faults.push(format!("{name}: no definition header"));
                continue;
            };
            println!(
                "  {:<9} scene {:<9} {} in archive {:<5} orders {:>5} chars {:>2} objectives journal {:>5}  movie {:<9} {}",
                name,
                b.scene,
                b.scene_orders,
                b.scene_orders_in_archive,
                b.orders_shown,
                b.objectives,
                b.journal.map_or("none".to_owned(), |j| j.to_string()),
                b.movie_name,
                b.movie_file.as_deref().unwrap_or("NO FILE")
            );
            if !b.scene_orders_in_archive
                || b.orders_shown == 0
                || b.objectives == 0
                || b.journal.is_none_or(|j| j == 0)
            {
                faults.push(format!(
                    "{name} (scene {}): orders {} chars, {} objectives, journal {:?}",
                    b.scene, b.orders_shown, b.objectives, b.journal
                ));
            }
            let named = progression::load_definition(name, &source)
                .map(|c| c.presentation_names[0].clone())
                .unwrap_or_default();
            if b.movie_name.eq_ignore_ascii_case("nodata") {
                no_data.push(name.clone());
                // No clip of the scene's own, anywhere: the original has
                // nothing else to play here.
                let found = clips_of_scene(source.bytes(), &install, &b.scene[..4]);
                assert!(found.is_empty(), "{name}: the scene has {found:?}");
            } else if named.eq_ignore_ascii_case("nodata") {
                corrected.push((
                    name.clone(),
                    b.movie_file.clone().unwrap_or_else(|| "NO FILE".into()),
                ));
            }
            if b.movie_file.is_none() {
                // Nowhere in the install tree, and in the archive only as
                // the briefing's text (`BWD`), which is not a movie.
                let (groups, files) = resolve(source.bytes(), &install, &b.movie_name);
                assert!(
                    groups.iter().all(|g| g == "BWD") && files.is_empty(),
                    "{name}: {} is at {groups:?} {files:?}",
                    b.movie_name
                );
                no_file.push(name.clone());
            }
        }
    }
    println!(
        "{} contracts a board can offer, {} missions; NODATA on {}: {}; NODATA named, the scene's clip played on {}: {:?}; no movie file on {}: {}",
        contracts.len(),
        flown.len(),
        no_data.len(),
        no_data.join(" "),
        corrected.len(),
        corrected,
        no_file.len(),
        no_file.join(" ")
    );
    assert!(
        faults.is_empty(),
        "briefings without their orders or journal:\n{}",
        faults.join("\n")
    );
    assert_eq!(no_data, NO_DATA);
    let corrected: Vec<(&str, &str)> = corrected
        .iter()
        .map(|(n, f)| (n.as_str(), f.as_str()))
        .collect();
    assert_eq!(corrected, CORRECTED);
    assert_eq!(no_file, NO_FILE);
    assert_eq!((contracts.len(), flown.len()), (36, 112));
}
