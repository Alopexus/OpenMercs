//! **Free play's 23 named scenarios, each walked through the shell**: the
//! table at `0x100AB918`, the definition name the offer builder makes of
//! each entry (`SCN` replaced by `cam`), whether the archive or the install
//! tree holds that definition, the scene it would fly, and every shipped
//! definition that flies the same scene. Then each entry is put on a
//! free-play board as the builder draws it (the other 22 marked done), and
//! taken through the shell's own steps: the offer line, the departure
//! review, the departure, the briefing, the launch and a settled result.
//! The tables are `docs/behavior/free-play-named-scenarios.md`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test free_play_named -- --ignored --nocapture --test-threads=1
//! ```

use mercs_campaign::career::Mode;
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
/// whose selector is 2, 3 or 4; whether it runs before the outcome test is
/// not recorded.
fn marked_by_debrief(scene: &str) -> Option<usize> {
    let stem = scene.get(..3)?;
    let normalised = format!("{stem}1scn1");
    NAMED_SCENARIOS_TABLE
        .iter()
        .position(|s| s.eq_ignore_ascii_case(&normalised))
}

fn result(success: bool) -> MissionReturn {
    MissionReturn {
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

/// A Commander company past the story, in free play, its board drawn by the
/// builder with every named scenario but `index` already done.
fn free_play_board(source: &Archive, index: usize) -> Shell {
    let root = std::env::temp_dir().join(format!("mercs-free-play-{index}-{}", std::process::id()));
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
    let career = shell.career.as_mut().unwrap();
    career.free_play_unlocked = true;
    career.named_scenario_completion = [true; mercs_campaign::career::NAMED_SCENARIOS];
    career.named_scenario_completion[index] = false;
    let player = career.player().unwrap().identity.unwrap();
    let mech = career.hangar.first().and_then(|m| m.identity).unwrap();
    shell.assign(player, mech);
    let mut board = shell.contract.clone().unwrap();
    board.board_open = true;
    board.chosen_offer = None;
    board.offers = progression::offers(shell.career.as_ref().unwrap(), &board, source);
    shell.contract = Some(board);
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
}

fn walk(source: &Archive, index: usize) -> Walk {
    let mut shell = free_play_board(source, index);
    let name = definition_name(NAMED_SCENARIOS_TABLE[index]);
    let mut w = Walk::default();
    shell.select_tab(Tab::Contracts);
    let View::Contracts(board) = shell.view(source) else {
        panic!("{name}: not the contracts board");
    };
    let line = &board.offers[0];
    assert!(
        line.definition.eq_ignore_ascii_case(&name),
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
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    let balance = shell.career.as_ref().unwrap().balance;
    let effect = shell.continue_from_debrief(source);
    while shell.cinematic().is_some() {
        shell.finish_cinematic();
    }
    if shell.has_salvage() {
        shell.continue_from_debrief(source);
    }
    let career = shell.career.as_ref().unwrap();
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
        career
            .named_scenario_completion
            .iter()
            .enumerate()
            .filter(|(_, d)| !**d)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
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

    for (index, scene) in NAMED_SCENARIOS_TABLE.iter().enumerate() {
        let w = walk(&source, index);
        println!("== {index} {scene}");
        println!("   offered   {}", w.offered);
        println!("   departure {}", w.departure);
        println!("   departed  {}", w.departed);
        println!("   briefing  {}", w.briefing);
        println!("   launch    {}", w.launch);
        println!("   settled   {}", w.settled);
        let name = definition_name(scene).to_ascii_lowercase();
        if undefined.contains(&name) {
            // Ours offers it as launchable and refuses it at the departure.
            assert!(w.offered.ends_with("launchable true"), "{}", w.offered);
            assert!(
                w.departed.contains(&format!("{name} is not on file")),
                "{}",
                w.departed
            );
        } else {
            assert!(
                w.launch.to_ascii_lowercase().starts_with(&format!(
                    "scene {} in archive true",
                    scene.to_ascii_lowercase()
                )),
                "{}",
                w.launch
            );
            assert!(w.settled.starts_with("saved"), "{}", w.settled);
            // Nothing of ours marks the entry done after its mission.
            assert!(
                w.settled.ends_with(&format!("flags [{index}]")),
                "{}",
                w.settled
            );
        }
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
