//! **Free play's 23 named scenarios, each walked through the shell**: the
//! table at `0x100AB918`, the definition name the offer builder makes of
//! each entry (`SCN` replaced by `cam`), whether the archive or the install
//! tree holds that definition, the scene it would fly, and every shipped
//! definition that flies the same scene. Then each entry is put on a
//! free-play board as the builder draws it (the other 22 marked done), and
//! taken through the shell's own steps: the offer line, the departure
//! review, the departure, the briefing, the launch and a settled result,
//! and its contract is followed to its end. Since ADR 0297 the thirteen
//! entries the archive lacks are offered as the contracts that fly their
//! scenes (`named_scenarios::STAND_INS`, held to the archive here) and an
//! entry is marked done as the original's debrief marks it.
//! The tables are `docs/behavior/free-play-named-scenarios.md`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test free_play_named -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::{Mode, NAMED_SCENARIOS, Offer};
use mercs_campaign::named_scenarios::{self, MARK_EXCEPTIONS, STAND_INS};
use mercs_campaign::progression::{self, NAMED_SCENARIOS_TABLE, ResourceSource};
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

/// The definition name the builder makes of a table entry.
fn definition_name(scene: &str) -> String {
    let mut name = scene.as_bytes()[..4].to_vec();
    name.extend_from_slice(b"cam");
    name.extend_from_slice(&scene.as_bytes()[7..]);
    String::from_utf8_lossy(&name).into_owned()
}

/// Every file of the install tree whose stem is `stem`.
fn loose(install: &Path, stem: &str) -> Vec<String> {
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
    files
}

/// One definition of the archive: its name, the scene its header names, its
/// selector, and both successor lists.
struct Def {
    name: String,
    scene: String,
    selector: i32,
    successors: Vec<String>,
}

/// Every definition of the archive (a `BWD` resource with a campaign
/// header).
fn definitions(source: &Archive) -> Vec<Def> {
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut names: Vec<String> = group
        .symbols
        .iter()
        .map(|s| s.name.to_ascii_lowercase())
        .collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter_map(|name| {
            let definition = source.definition(&name)?;
            let header = definition.header?;
            Some(Def {
                scene: header.scenario.clone(),
                selector: header.campaign_type_selector,
                successors: definition
                    .success_successors
                    .iter()
                    .chain(&definition.failure_successors)
                    .map(|s| s.to_ascii_lowercase())
                    .collect(),
                name,
            })
        })
        .collect()
}

/// The table entry the original's debrief marks done after a mission of a
/// definition flying `scene`: characters 3 to 7 of the scene overwritten by
/// `1scn1`, then looked up without regard to case
/// (`docs/behavior/campaign-mission-result.md`, the scenario-specific
/// branch). The lookup runs only in the Commander's mode on a definition
/// whose selector is 2, 3 or 4, before the outcome is tested.
fn marked_by_debrief(scene: &str) -> Option<usize> {
    named_scenarios::debrief_entry(scene)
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

/// A Commander company past the story, in free play, its board drawn by the
/// builder with every named scenario but `index` already done.
/// A new Commander company, its player seated in its first Mech, on the
/// story's first board.
fn founded(source: &Archive, tag: &str) -> Shell {
    let root = std::env::temp_dir().join(format!("mercs-free-play-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Free Play".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(source), Effect::Saved(_)));
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let career = shell.career.as_ref().unwrap();
    let player = career.player().unwrap().identity.unwrap();
    let mech = career.hangar.first().and_then(|m| m.identity).unwrap();
    shell.assign(player, mech);
    shell
}

/// Draw the board again, as the builder does.
fn redraw(shell: &mut Shell, source: &Archive) {
    let mut board = shell.contract.clone().unwrap();
    board.board_open = true;
    board.chosen_offer = None;
    board.offers = progression::offers(shell.career.as_ref().unwrap(), &board, source);
    shell.contract = Some(board);
}

/// A Commander company past the story, in free play, its board drawn by the
/// builder with every named scenario but `index` already done.
fn free_play_board(source: &Archive, index: usize) -> Shell {
    let mut shell = founded(source, &index.to_string());
    let career = shell.career.as_mut().unwrap();
    career.free_play_unlocked = true;
    career.named_scenario_completion = [true; NAMED_SCENARIOS];
    career.named_scenario_completion[index] = false;
    redraw(&mut shell, source);
    shell
}

/// What the shell did with one named scenario at each step.
#[derive(Debug, Default)]
struct Walk {
    offered: String,
    departure: String,
    departed: String,
    briefing: String,
    launch: String,
    settled: String,
    /// The contract's later missions, each won, until it ends on a board or
    /// the story's end: the definitions flown and the state it ends in.
    chain: String,
}

/// The entries a career has not marked done.
fn open_entries(shell: &Shell) -> Vec<usize> {
    shell
        .career
        .as_ref()
        .unwrap()
        .named_scenario_completion
        .iter()
        .enumerate()
        .filter(|(_, d)| !**d)
        .map(|(i, _)| i)
        .collect()
}

/// Finish every movie, and the salvage screen if a mission left one (the
/// recovery accepted as drafted, the rest left).
fn settle_screens(shell: &mut Shell, source: &Archive) -> Effect {
    let movies = |shell: &mut Shell| {
        while shell.cinematic().is_some() {
            shell.finish_cinematic();
        }
    };
    movies(shell);
    let mut effect = shell.continue_from_debrief(source);
    movies(shell);
    if shell.screen == Screen::Salvage || shell.has_salvage() {
        if shell.screen != Screen::Salvage {
            shell.open_salvage(source);
        }
        shell.accept_salvage_leaving_the_rest();
        movies(shell);
        effect = shell.continue_from_debrief(source);
        movies(shell);
    }
    effect
}

/// Fly the loaded contract's next mission, won: the definition and its
/// scene, or why it could not be flown.
fn fly_next(shell: &mut Shell, source: &Archive) -> Result<String, String> {
    shell.accept_offer(source);
    if shell.screen != Screen::Briefing {
        return Err(format!(
            "not the briefing: {:?} {:?}",
            shell.screen, shell.notice
        ));
    }
    let flown = format!(
        "{} ({})",
        shell.contract.as_ref().unwrap().definition,
        shell.contract.as_ref().unwrap().scenario
    );
    let Effect::Launch(_) = shell.launch() else {
        return Err(format!("{flown}: refused: {:?}", shell.take_notice()));
    };
    shell.mission_returned(result(true));
    settle_screens(shell, source);
    Ok(flown)
}

fn walk(source: &Archive, index: usize, offered: &str) -> Walk {
    let mut shell = free_play_board(source, index);
    let name = definition_name(NAMED_SCENARIOS_TABLE[index]);
    let mut w = Walk::default();
    shell.select_tab(Tab::Contracts);
    let View::Contracts(board) = shell.view(source) else {
        panic!("{name}: not the contracts board");
    };
    let line = &board.offers[0];
    assert!(
        line.definition.eq_ignore_ascii_case(offered),
        "{name}: {line:?}"
    );
    w.offered = format!(
        "{} faction {:?} pays {} year {} scene {:?} launchable {}",
        line.definition,
        line.faction,
        line.award_a,
        line.campaign_year,
        line.scenario,
        line.launchable
    );
    shell.select_offer(0);
    shell.accept_offer(source);
    if shell.screen != Screen::Departure {
        w.departure = format!("refused: {:?}", shell.take_notice());
        return w;
    }
    let View::Departure(departure) = shell.view(source) else {
        panic!("{name}: not the departure");
    };
    w.departure = format!(
        "{} can depart {} terms {:?}",
        departure.definition,
        departure.can_depart,
        departure.terms.declared_lines()
    );
    if !matches!(shell.depart(source), Effect::Saved(_)) {
        w.departed = format!("refused: {:?}", shell.take_notice());
        return w;
    }
    w.departed = format!("contract {}", shell.contract.as_ref().unwrap().definition);
    shell.finish_takeoff();
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    shell.accept_offer(source);
    let View::Briefing(briefing) = shell.view(source) else {
        w.briefing = format!("not the briefing: {:?} {:?}", shell.screen, shell.notice);
        return w;
    };
    w.briefing = format!(
        "scene {} faction {:?} pays {} orders {} video {:?} can launch {}",
        briefing.detail.scenario,
        briefing.detail.faction,
        briefing.detail.award_a,
        briefing.orders.as_deref().map_or(0, str::len),
        briefing.video,
        briefing.can_launch
    );
    let Effect::Launch(launch) = shell.launch() else {
        w.launch = format!("refused: {:?}", shell.take_notice());
        return w;
    };
    w.launch = format!(
        "scene {} in archive {}",
        launch.scene,
        source.has_scene(&launch.scene)
    );
    shell.mission_returned(result(true));
    let balance = shell.career.as_ref().unwrap().balance;
    let effect = settle_screens(&mut shell, source);
    let contract = shell.contract.as_ref().unwrap();
    w.settled = format!(
        "{} screen {:?} balance {balance} next {} board {} offers {:?} flags {:?}",
        if matches!(effect, Effect::Saved(_)) {
            "saved"
        } else {
            "not saved"
        },
        shell.screen,
        contract.definition,
        contract.board_open,
        contract
            .offers
            .iter()
            .map(|o| o.definition.as_str())
            .collect::<Vec<_>>(),
        open_entries(&shell)
    );
    let mut flown = Vec::new();
    while !shell.contract.as_ref().unwrap().board_open
        && shell.screen != Screen::StoryComplete
        && shell.screen != Screen::Ending
        && flown.len() < 20
    {
        match fly_next(&mut shell, source) {
            Ok(definition) => flown.push(definition),
            Err(e) => {
                flown.push(e);
                break;
            }
        }
    }
    let story_complete = shell.screen == Screen::StoryComplete;
    if story_complete {
        shell.finish_story(true, source);
        // The credits, then the Bridge.
        shell.finish_cinematic();
    }
    let contract = shell.contract.as_ref().unwrap();
    w.chain = format!(
        "{flown:?} story complete {story_complete} board {} offers {:?} flags {:?}",
        contract.board_open,
        contract
            .offers
            .iter()
            .map(|o| o.definition.as_str())
            .collect::<Vec<_>>(),
        open_entries(&shell)
    );
    w
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_named_scenario_table_and_each_entry_walked() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let all = definitions(&source);
    println!("{} definitions in the archive", all.len());
    let mut undefined = Vec::new();
    for (index, scene) in NAMED_SCENARIOS_TABLE.iter().enumerate() {
        let name = definition_name(scene);
        let defined = source.definition(&name).and_then(|d| d.header);
        let files = loose(&install, &name);
        assert!(
            source.has_scene(scene),
            "{scene}: the scene is not in the archive"
        );
        // Every definition flying the scene, and who offers each.
        let flying: Vec<&Def> = all
            .iter()
            .filter(|d| d.scene.eq_ignore_ascii_case(scene))
            .collect();
        let story: Vec<String> = flying
            .iter()
            .filter(|d| !d.name.starts_with("novice") && !["camp", "demo"].contains(&&*d.name))
            .map(|d| {
                let offered_by: Vec<&str> = all
                    .iter()
                    .filter(|o| o.successors.contains(&d.name))
                    .map(|o| o.name.as_str())
                    .collect();
                format!(
                    "{} (selector {}, offered by {offered_by:?})",
                    d.name, d.selector
                )
            })
            .collect();
        // The definitions whose last mission the original's debrief would
        // count against this entry.
        let marking: Vec<&str> = all
            .iter()
            .filter(|d| (2..=4).contains(&d.selector) && marked_by_debrief(&d.scene) == Some(index))
            .map(|d| d.name.as_str())
            .collect();
        println!(
            "{index:>2} {scene:<9} -> {name:<9} archive {:<5} install {files:?}\n     \
             flown by {story:?}\n     marked done by {marking:?}",
            defined.is_some(),
        );
        assert!(files.is_empty(), "{name}: a loose definition {files:?}");
        if let Some(header) = defined {
            assert!(
                header.scenario.eq_ignore_ascii_case(scene),
                "{name}: {header:?}"
            );
        } else {
            undefined.push(name.to_ascii_lowercase());
            // One shipped contract flies the scene: a single-mission `MAS`
            // contract that ends on the board.
            assert_eq!(story.len(), 1, "{scene}: {story:?}");
            let only = flying
                .iter()
                .find(|d| d.name.starts_with("mas"))
                .unwrap_or_else(|| panic!("{scene}: no MAS contract flies it"));
            assert_eq!(only.selector, 2, "{}", only.name);
        }
    }
    assert_eq!(
        undefined,
        [
            "big1cam1", "buz1cam1", "dom1cam1", "dou1cam1", "dow2cam1", "myb1cam1", "rec1cam1",
            "rev1cam1", "rog1cam1", "sur1cam1", "wou1cam1", "med1cam1", "mou1cam1"
        ],
        "the first ten are defined, the last thirteen are not"
    );
    // `dow2scn1` reads as `dow1scn1` to the debrief's rule, which the table
    // does not hold: nothing the original flies marks that entry done.
    assert_eq!(marked_by_debrief("dow2scn1"), None);

    // Each of the thirteen is offered as the one-mission story contract that
    // flies its scene (ADR 0297).
    let offered_for = |index: usize| -> String {
        STAND_INS.iter().find(|row| row.entry == index).map_or_else(
            || definition_name(NAMED_SCENARIOS_TABLE[index]),
            |row| row.offers.to_owned(),
        )
    };
    for (index, scene) in NAMED_SCENARIOS_TABLE.iter().enumerate() {
        let offered = offered_for(index);
        let w = walk(&source, index, &offered);
        println!("== {index} {scene} offered as {offered}");
        println!("   offered   {}", w.offered);
        println!("   departure {}", w.departure);
        println!("   departed  {}", w.departed);
        println!("   briefing  {}", w.briefing);
        println!("   launch    {}", w.launch);
        println!("   settled   {}", w.settled);
        println!("   chain     {}", w.chain);
        let scene = scene.to_ascii_lowercase();
        // Every entry flies its own scene, briefed, and settles.
        assert!(w.offered.ends_with("launchable true"), "{}", w.offered);
        assert!(w.departure.contains("can depart true"), "{}", w.departure);
        assert!(
            w.departed
                .eq_ignore_ascii_case(&format!("contract {offered}")),
            "{}",
            w.departed
        );
        assert!(
            w.briefing
                .to_ascii_lowercase()
                .starts_with(&format!("scene {scene} ")),
            "{}",
            w.briefing
        );
        assert!(w.briefing.ends_with("can launch true"), "{}", w.briefing);
        assert!(
            w.launch
                .to_ascii_lowercase()
                .starts_with(&format!("scene {scene} in archive true")),
            "{}",
            w.launch
        );
        assert!(w.settled.starts_with("saved"), "{}", w.settled);
        if undefined.contains(&definition_name(&scene).to_ascii_lowercase()) {
            // One mission, its entry marked, and the board it ends on holds
            // only the random contracts.
            assert!(
                w.settled.ends_with(
                    "board true offers [\"RAN1cam1\", \"RAN1cam1\", \"RAN1cam1\"] flags []"
                ),
                "{}",
                w.settled
            );
        } else {
            // A story contract's first mission goes on to its next; the
            // entry is marked by the mission that ends the contract.
            assert!(
                w.settled
                    .ends_with(&format!("board false offers [] flags [{index}]")),
                "{}",
                w.settled
            );
        }
        assert!(
            w.chain
                .ends_with("board true offers [\"RAN1cam1\", \"RAN1cam1\", \"RAN1cam1\"] flags []"),
            "{}",
            w.chain
        );
    }

    // With every entry done the board is the three random contracts alone.
    let shell = free_play_board(&source, 0);
    let mut career = shell.career.clone().unwrap();
    career.named_scenario_completion[0] = true;
    let offers = progression::offers(&career, shell.contract.as_ref().unwrap(), &source);
    let names: Vec<&str> = offers.iter().map(|o| o.definition.as_str()).collect();
    println!("every entry done: {names:?}");
    assert_eq!(names, ["RAN1cam1"; 3]);
}

/// Take offer `index` from the board and fly its contract to its end, each
/// mission won: the definitions flown, or why one could not be.
fn take_and_fly(shell: &mut Shell, source: &Archive, index: usize) -> Result<Vec<String>, String> {
    shell.select_offer(index);
    shell.accept_offer(source);
    if shell.screen != Screen::Departure {
        return Err(format!("not the departure: {:?}", shell.take_notice()));
    }
    if !matches!(shell.depart(source), Effect::Saved(_)) {
        return Err(format!("refused: {:?}", shell.take_notice()));
    }
    shell.finish_takeoff();
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let mut flown = Vec::new();
    while flown.is_empty()
        || (!shell.contract.as_ref().unwrap().board_open
            && shell.screen != Screen::StoryComplete
            && shell.screen != Screen::Ending)
    {
        if flown.len() > 20 {
            return Err(format!("{flown:?}: no end"));
        }
        flown.push(fly_next(shell, source)?);
    }
    if shell.screen == Screen::StoryComplete {
        shell.finish_story(true, source);
        // The credits, then the Bridge.
        shell.finish_cinematic();
    }
    Ok(flown)
}

/// A company at the story's end or in free play, its board offering
/// `lut1cam1` alone, flown through `lut2` and `lut3` (each won) to the
/// briefing of `LUT4CAM1`, the story's last contract.
fn at_lut4(source: &Archive, tag: &str, free_play: bool) -> Shell {
    let mut shell = founded(source, tag);
    let career = shell.career.as_mut().unwrap();
    career.free_play_unlocked = free_play;
    career.named_scenario_completion = [true; NAMED_SCENARIOS];
    career.named_scenario_completion[9] = false;
    let mut board = shell.contract.clone().unwrap();
    board.board_open = true;
    board.chosen_offer = None;
    board.offers = vec![Offer {
        generated: None,
        generation_error: None,
        definition: "lut1cam1".into(),
        faction: String::new(),
        random: false,
        launchable: true,
    }];
    shell.contract = Some(board);
    shell.select_offer(0);
    shell.accept_offer(source);
    let screen = shell.screen;
    assert_eq!(screen, Screen::Departure, "{:?}", shell.take_notice());
    assert!(matches!(shell.depart(source), Effect::Saved(_)));
    shell.finish_takeoff();
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let mut flown = Vec::new();
    while shell.contract.as_ref().unwrap().campaign_type_selector != 4 {
        assert!(flown.len() < 6, "{flown:?}: LUT4 not reached");
        flown.push(fly_next(&mut shell, source).unwrap());
    }
    println!("{tag}: flew {flown:?}");
    assert!(
        shell
            .contract
            .as_ref()
            .unwrap()
            .definition
            .eq_ignore_ascii_case("lut4cam1")
    );
    shell
}

/// **A free-play `LUT4CAM1` settles like any contract** (the owner, 20
/// December: "No ending in free play"). Won and lost: the debrief pays what
/// the story's `LUT4` pays, once; no `MEND` and no continued-play choice;
/// the Landing, then the board of the three random contracts with entry 9
/// marked, the career not ended; the autosave reads back as the career, and
/// a save taken at the debrief continues the same way when loaded.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_free_play_lut4_settles_like_any_contract_won_or_lost() {
    let source = archive();
    for success in [true, false] {
        // The story's own LUT4, for its pay.
        let mut story = at_lut4(&source, &format!("lut4-story-{success}"), false);
        story.accept_offer(&source);
        let before = story.career.as_ref().unwrap().balance;
        assert!(matches!(story.launch(), Effect::Launch(_)));
        story.mission_returned(result(success));
        let story_pay = story.career.as_ref().unwrap().balance - before;

        let mut shell = at_lut4(&source, &format!("lut4-free-{success}"), true);
        shell.accept_offer(&source);
        let before = shell.career.as_ref().unwrap().balance;
        let completed = shell.career.as_ref().unwrap().records.contracts_completed;
        assert!(matches!(shell.launch(), Effect::Launch(_)));
        shell.mission_returned(result(success));
        assert_eq!(shell.screen, Screen::Debrief);
        let settled = shell.career.as_ref().unwrap().balance;
        println!(
            "won {success}: the story's LUT4 pays {story_pay}, free play's {}",
            settled - before
        );
        assert_eq!(
            settled - before,
            story_pay,
            "the debrief pays as the story's does"
        );
        // A save taken at the debrief, before the continuation.
        let at_debrief = shell.store().load("autosave").unwrap();
        let mut movies = Vec::new();
        let mut finish = |shell: &mut Shell| {
            while let Some(movie) = shell.cinematic() {
                movies.push(movie);
                shell.finish_cinematic();
            }
        };
        finish(&mut shell);
        let effect = shell.continue_from_debrief(&source);
        finish(&mut shell);
        if shell.screen == Screen::Salvage || shell.has_salvage() {
            if shell.screen != Screen::Salvage {
                shell.open_salvage(&source);
            }
            shell.accept_salvage_leaving_the_rest();
            finish(&mut shell);
            shell.continue_from_debrief(&source);
            finish(&mut shell);
        }
        let contract = shell.contract.as_ref().unwrap();
        let career = shell.career.as_ref().unwrap();
        let offers: Vec<&str> = contract
            .offers
            .iter()
            .map(|o| o.definition.as_str())
            .collect();
        println!(
            "won {success}: {effect:?} movies {movies:?} screen {:?} board {} offers {offers:?} \
             open {:?} terminated {} balance {}",
            shell.screen,
            contract.board_open,
            open_entries(&shell),
            career.terminated,
            career.balance
        );
        assert!(
            !movies.contains(&mercs_shell::shell::Cinematic::StoryComplete),
            "won {success}: the story's ending played in free play: {movies:?}"
        );
        assert_ne!(shell.screen, Screen::StoryComplete, "won {success}");
        assert_eq!(movies, [mercs_shell::shell::Cinematic::Landing]);
        assert_eq!(shell.screen, Screen::Bridge);
        assert!(matches!(effect, Effect::Saved(_)));
        assert!(contract.board_open && !shell.deployed() && !shell.progression_pending());
        assert_eq!(offers, ["RAN1cam1"; 3]);
        assert!(open_entries(&shell).is_empty(), "entry 9 marked");
        assert!(career.free_play_unlocked && !career.terminated);
        assert_eq!(career.balance, settled, "paid once, at the debrief");
        assert_eq!(
            career.records.contracts_completed,
            completed + u32::from(success)
        );
        assert_eq!(shell.store().load("autosave").unwrap().career, *career);
        // The choice is not offered after the board is back.
        assert!(!matches!(
            shell.finish_story(false, &source),
            Effect::Saved(_)
        ));
        assert!(!shell.career.as_ref().unwrap().terminated);

        // The save taken at the debrief, loaded, continues to the board.
        let mut loaded = founded(&source, &format!("lut4-loaded-{success}"));
        loaded.install(at_debrief);
        loaded.screen = Screen::Bridge;
        loaded.back();
        assert_ne!(loaded.screen, Screen::StoryComplete, "won {success}");
        loaded.continue_from_debrief(&source);
        let mut movies = Vec::new();
        while let Some(movie) = loaded.cinematic() {
            movies.push(movie);
            loaded.finish_cinematic();
        }
        if loaded.has_salvage() {
            loaded.open_salvage(&source);
            loaded.accept_salvage_leaving_the_rest();
            loaded.continue_from_debrief(&source);
            while let Some(movie) = loaded.cinematic() {
                movies.push(movie);
                loaded.finish_cinematic();
            }
        }
        assert_eq!(
            movies,
            [mercs_shell::shell::Cinematic::Landing],
            "won {success}"
        );
        assert_eq!(loaded.screen, Screen::Bridge);
        assert!(loaded.contract.as_ref().unwrap().board_open);
        assert!(!loaded.career.as_ref().unwrap().terminated);
    }
}

/// The 13-row table of `named_scenarios::STAND_INS` held to the Titanium
/// archive: each row's built name is absent from the archive and the install
/// tree, its contract exists, names the entry's scene, is the only story
/// contract that flies it, and has selector 2; the rows are exactly the
/// entries the archive lacks. Entry 14's exception names that scene's one
/// contract.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_stand_in_is_held_to_the_archive() {
    let source = archive();
    let install = prj().parent().unwrap().to_path_buf();
    let all = definitions(&source);
    let lacking: Vec<usize> = NAMED_SCENARIOS_TABLE
        .iter()
        .enumerate()
        .filter(|(_, scene)| {
            source
                .definition(&definition_name(scene))
                .and_then(|d| d.header)
                .is_none()
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        lacking,
        STAND_INS.iter().map(|row| row.entry).collect::<Vec<_>>(),
        "a row for each entry the archive lacks, and no other"
    );
    let story = |scene: &str| -> Vec<String> {
        all.iter()
            .filter(|d| d.scene.eq_ignore_ascii_case(scene))
            .filter(|d| !d.name.starts_with("novice") && !["camp", "demo"].contains(&&*d.name))
            .map(|d| d.name.clone())
            .collect()
    };
    for row in &STAND_INS {
        assert!(NAMED_SCENARIOS_TABLE[row.entry].eq_ignore_ascii_case(row.scene));
        assert_eq!(row.builds, definition_name(row.scene).to_ascii_lowercase());
        assert!(
            source
                .definition(row.builds)
                .and_then(|d| d.header)
                .is_none()
        );
        assert!(loose(&install, row.builds).is_empty(), "{row:?}");
        let definition = source
            .definition(row.offers)
            .unwrap_or_else(|| panic!("{row:?}: not in the archive"));
        let header = definition.header.unwrap();
        assert!(
            header.scenario.eq_ignore_ascii_case(row.scene),
            "{row:?}: {header:?}"
        );
        assert_eq!(header.campaign_type_selector, 2, "{row:?}");
        assert_eq!(story(row.scene), [row.offers], "{row:?}");
        assert_eq!(
            named_scenarios::offered_name(row.entry, &source),
            row.offers
        );
        assert_eq!(
            named_scenarios::marked_entry(&header.scenario),
            Some(row.entry)
        );
        let contract = progression::load_definition(row.offers, &source).unwrap();
        println!(
            "{:>2} {} builds {} (absent) offers {} selector {} faction {:?} pays {}",
            row.entry,
            row.scene,
            row.builds,
            row.offers,
            header.campaign_type_selector,
            contract.presentation_names[4],
            contract.award_a
        );
    }
    for row in MARK_EXCEPTIONS {
        assert_eq!(story(row.scene), [row.flown_by], "{row:?}");
        assert_eq!(named_scenarios::debrief_entry(row.scene), None);
    }
}

/// A company that flew two `MAS*` contracts in the story starts free play
/// with their entries marked, and each named scenario flown leaves the board
/// until the board is the three random contracts.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_career_plays_free_play_until_the_board_is_random_contracts() {
    let source = archive();
    let mut shell = founded(&source, "career");
    // In the story, two `MAS*` contracts taken from boards.
    for definition in ["MAS1CAM1", "MAS6CAM1"] {
        let mut board = shell.contract.clone().unwrap();
        board.board_open = true;
        board.chosen_offer = None;
        board.offers = vec![Offer {
            generated: None,
            generation_error: None,
            definition: definition.into(),
            faction: String::new(),
            random: false,
            launchable: true,
        }];
        shell.contract = Some(board);
        let flown = take_and_fly(&mut shell, &source, 0).unwrap();
        println!("story: {flown:?} open {:?}", open_entries(&shell));
    }
    assert!(!shell.career.as_ref().unwrap().free_play_unlocked);
    let open = open_entries(&shell);
    assert!(!open.contains(&10) && !open.contains(&12), "{open:?}");
    assert_eq!(open.len(), NAMED_SCENARIOS - 2);
    // The story's own contracts mark the first ten at their ends (the walk
    // shows each); the story's end opens free play.
    let career = shell.career.as_mut().unwrap();
    for entry in 0..10 {
        career.named_scenario_completion[entry] = true;
    }
    career.free_play_unlocked = true;
    redraw(&mut shell, &source);
    let mut boards = Vec::new();
    loop {
        let offers: Vec<String> = shell
            .contract
            .as_ref()
            .unwrap()
            .offers
            .iter()
            .map(|o| o.definition.to_ascii_lowercase())
            .collect();
        let open = open_entries(&shell);
        println!("board {offers:?} open {open:?}");
        let expected: Vec<String> = open
            .iter()
            .take(3)
            .map(|entry| named_scenarios::offered_name(*entry, &source).to_ascii_lowercase())
            .chain(std::iter::repeat_n("ran1cam1".to_owned(), 3))
            .collect();
        assert_eq!(offers, expected);
        boards.push(offers.clone());
        if open.is_empty() {
            break;
        }
        assert!(boards.len() <= 12, "{boards:?}");
        let flown = take_and_fly(&mut shell, &source, 0).unwrap();
        println!("  flew {flown:?}");
        assert_eq!(flown.len(), 1);
        let after = open_entries(&shell);
        assert_eq!(after, open[1..], "entry {} left the board", open[0]);
    }
    assert_eq!(boards[0][..3], ["mas8cam1", "masbcam1", "masgcam1"]);
    assert_eq!(boards.len(), 12);
    assert_eq!(boards.last().unwrap(), &["ran1cam1"; 3]);
}
