// **Whole careers through the shell**, milestone 3 and 6's acceptance gate
// run headless: the story played contract by contract to its finale, saved
// and reloaded along the way, forked into free play and into retirement, and
// a second career founded after the first has ended. Linear mode is walked
// to its own end.
//
// The flights are not flown. Each result is built from the scene's own
// mission tables: the player group's visible records with their authored
// result kinds, succeeded on a planned success and with the mandatory ones
// failed on a planned failure. What the walk checks is the career: that pay
// follows the kinds and rates, that nothing settles or counts twice across a
// reload, and that every route the shell offers leads somewhere playable.
//
// ```text
// MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-client --release career_tests -- --ignored --nocapture
// ```

use super::*;
use crate::checklist_saves::scene_result;
use mercs_shell::saves::AUTOSAVE;
use mercs_shell::shell::View;
use mercs_shell::{Screen, Tab};
use std::collections::BTreeMap;

fn archive() -> Archive {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").unwrap());
    Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap()
}

fn store(name: &str) -> SaveStore {
    let root = std::env::temp_dir().join(format!("mercs-career-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    SaveStore::new(root)
}

/// What the career should be paid for `result`: each succeeded objective at
/// its kind's rate, and in Commander mode the kill bonus at the kind-4 rate.
fn expected_gross(result: &MissionResult, rates: [i32; 3], kills: u16, commander: bool) -> i32 {
    let objectives: i32 = result
        .objectives
        .iter()
        .filter(|o| o.succeeded)
        .map(|o| match o.kind {
            1 => rates[0],
            2 => rates[1],
            4 => rates[2],
            _ => 0,
        })
        .sum();
    objectives + if commander { i32::from(kills) * rates[2] } else { 0 }
}

fn to_briefing(shell: &mut Shell, source: &Archive) {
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

fn finish_cinematics(shell: &mut Shell) {
    for _ in 0..8 {
        if shell.cinematic().is_none() {
            return;
        }
        shell.finish_cinematic();
    }
    panic!("a cinematic that never finishes: {:?}", shell.cinematic());
}

/// A fresh shell on the same store, standing where `slot` left the career.
fn reload(store: &SaveStore, slot: &str) -> Shell {
    let mut shell = Shell::new(store.clone());
    shell.install(store.load(slot).unwrap());
    shell
}

/// One walk's running account, checked against the career at every step.
#[derive(Default)]
struct Ledger {
    missions: u32,
    reloads: u32,
    failures: u32,
    cancellations: u32,
    salvage: u32,
    path: Vec<String>,
}

/// Fly one mission of whatever the shell is holding, from the briefing to
/// the next Bridge, and check the settlement. Returns the screen it ends on.
fn fly(
    shell: &mut Shell,
    store: &SaveStore,
    source: &Archive,
    resources: &BTreeMap<String, Vec<u8>>,
    ledger: &mut Ledger,
    succeed: bool,
    reload_at_debrief: bool,
) {
    assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
    let commander = shell.career.as_ref().unwrap().mode == mercs_campaign::career::Mode::MercenaryCommander;
    let Effect::Launch(launch) = shell.launch() else {
        panic!("a launch: {:?}", shell.take_notice());
    };
    let contract = shell.contract.clone().unwrap();
    ledger.path.push(contract.definition.clone());
    let result = scene_result(resources, &launch.scene, succeed);
    let kills: u16 = if succeed { 2 } else { 0 };
    let before = shell.career.clone().unwrap();
    let returned = MissionReturn {
        aerotech_lost: None,
        launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
        pilots: Vec::new(),
        recovery: Vec::new(),
        result: result.clone(),
        handoff: CareerHandoff {
            status: mercs_shell::shell::PILOT_ALIVE,
            kills_first: kills,
            kills_second: 0,
        },
        damage: Vec::new(),
    };
    let effect = shell.mission_returned(returned.clone());
    assert!(matches!(effect, Effect::Saved(_)), "{:?}", shell.notice);
    assert_eq!(shell.screen, Screen::Debrief, "{:?}", shell.notice);
    ledger.missions += 1;
    let after = shell.career.clone().unwrap();
    assert_eq!(
        after.records.missions_flown,
        before.records.missions_flown + 1,
        "{}: a mission is recorded once",
        contract.definition
    );

    let View::Debrief(debrief) = shell.view(source) else {
        panic!("the debrief view");
    };
    let record = debrief.record.unwrap();
    if commander {
        assert!(record.settlement.applied);
        assert_eq!(
            record.settlement.gross_payment,
            expected_gross(&result, contract.objective_rates, kills, true),
            "{}: pay follows the kinds and rates of {:?}",
            contract.definition,
            result
                .objectives
                .iter()
                .map(|o| (o.kind, o.succeeded))
                .collect::<Vec<_>>()
        );
        // The board offers `award_a` as the contract's pay; the debrief
        // pays it on success and `award_b` on failure (0x1001E89A).
        assert_eq!(
            record.settlement.compensation,
            if succeed { contract.award_a } else { contract.award_b },
            "{}: the compensation the board shows",
            contract.definition
        );
        assert_eq!(
            after.balance,
            before
                .balance
                .wrapping_add(record.settlement.gross_payment)
                .wrapping_add(record.settlement.compensation)
                .wrapping_sub(record.settlement.expenses),
            "{}: income less expenses",
            contract.definition
        );
        assert_eq!(after.balance, record.settlement.balance_after);
    }

    // A second return of the same flight is refused and pays nothing.
    let settled = shell.career.clone();
    assert!(matches!(shell.mission_returned(returned), Effect::None));
    assert_eq!(shell.career, settled, "a repeated return settles nothing");

    // Across a reload, the settled debrief is where the career stands.
    if reload_at_debrief {
        let resumed = reload(store, AUTOSAVE);
        assert_eq!(resumed.career, shell.career, "the settled autosave");
        *shell = resumed;
        ledger.reloads += 1;
    }

    let balance = shell.career.as_ref().unwrap().balance;
    shell.continue_from_debrief(source);
    finish_cinematics(shell);
    while shell.screen == Screen::Salvage {
        shell.accept_salvage_leaving_the_rest();
        ledger.salvage += 1;
        shell.continue_from_debrief(source);
        finish_cinematics(shell);
    }
    if !matches!(shell.screen, Screen::Ending | Screen::Title) {
        assert_eq!(
            shell.career.as_ref().unwrap().balance,
            balance,
            "{}: continuing moves no money",
            contract.definition
        );
    }
    if !succeed {
        ledger.failures += 1;
    }
}

/// Choose the story offer on an open board and go to its briefing, or go to
/// the briefing of the contract already held.
fn next_briefing(shell: &mut Shell, source: &Archive) {
    if shell.contract.as_ref().is_some_and(|c| c.board_open) && !shell.deployed() {
        shell.select_tab(Tab::Contracts);
        let View::Contracts(board) = shell.view(source) else {
            panic!("the contracts view");
        };
        let story = board
            .offers
            .iter()
            .position(|o| !o.random && o.launchable)
            .expect("a launchable story offer");
        shell.select_offer(story);
    } else {
        shell.select_tab(Tab::Contracts);
    }
    to_briefing(shell, source);
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_commander_career_plays_its_story_to_the_finale_forks_and_founds_a_second() {
    use mercs_campaign::career::Mode;
    let source = archive();
    let resources = assembly::bwd_resources(source.bytes());
    let store = store("commander");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Long March".into();
    shell.form.player_name = "Kell".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);

    let mut ledger = Ledger::default();
    let mut read_marks_checked = false;
    for hop in 0..200 {
        if shell.screen == Screen::StoryComplete {
            break;
        }
        assert_ne!(
            shell.screen,
            Screen::Ending,
            "the story ended early: {}",
            ledger.path.join(" > ")
        );
        assert!(
            hop < 199,
            "no finale after 200 hops: {}",
            ledger.path.join(" > ")
        );

        // Every fifth hop: a full save and load into a fresh shell, which
        // must stand exactly where the old one stood.
        if hop % 5 == 4 && shell.can_save() {
            shell.set_slot_name("march");
            assert!(matches!(shell.save_here(), Effect::Saved(_)));
            let mut resumed = Shell::new(store.clone());
            resumed.install(store.load("march").unwrap());
            assert_eq!(resumed.career, shell.career, "hop {hop}: the career");
            assert_eq!(resumed.contract, shell.contract, "hop {hop}: the contract");
            shell = resumed;
            ledger.reloads += 1;
        }

        // Once: read every dispatch, and the marks survive a reload.
        if !read_marks_checked && hop == 6 {
            shell.mark_all_read();
            assert_eq!(shell.unread_dispatches(), 0);
            shell.set_slot_name("marks");
            assert!(matches!(shell.save_here(), Effect::Saved(_)));
            let resumed = reload(&store, "marks");
            assert_eq!(resumed.unread_dispatches(), 0, "read marks persist");
            assert_eq!(resumed.dispatches(), shell.dispatches());
            read_marks_checked = true;
        }

        next_briefing(&mut shell, &source);

        // Once, early: cancel the contract rather than fly it.
        if ledger.cancellations == 0 && hop >= 2 && shell.can_cancel_contract() {
            let balance = shell.career.as_ref().unwrap().balance;
            let definition = shell.contract.as_ref().unwrap().definition.clone();
            shell.review_cancellation();
            shell.cancel_contract(&source);
            finish_cinematics(&mut shell);
            assert_eq!(shell.screen, Screen::Bridge, "{:?}", shell.notice);
            assert_eq!(shell.career.as_ref().unwrap().balance, balance);
            ledger.path.push(format!("({definition} cancelled)"));
            ledger.cancellations += 1;
            continue;
        }

        // Every seventh hop: fail, where failing does not end the career,
        // and retry whatever the failure leads to.
        let contract = shell.contract.as_ref().unwrap();
        let fatal = contract
            .failure_successors
            .first()
            .is_none_or(|n| n.eq_ignore_ascii_case("DEATH"));
        let succeed = fatal || hop % 7 != 3;
        fly(
            &mut shell,
            &store,
            &source,
            &resources,
            &mut ledger,
            succeed,
            hop % 3 == 1,
        );
    }

    let career = shell.career.clone().unwrap();
    println!(
        "commander story: {} missions, {} contracts completed, {} failures, {} cancelled, \
         {} salvage, {} reloads, balance {}",
        ledger.missions,
        career.records.contracts_completed,
        ledger.failures,
        ledger.cancellations,
        ledger.salvage,
        ledger.reloads,
        career.balance
    );
    println!("path: {}", ledger.path.join(" > "));
    assert_eq!(career.records.missions_flown, ledger.missions);
    assert!(ledger.failures > 0, "the walk failed and retried somewhere");
    assert_eq!(ledger.cancellations, 1, "the walk cancelled once");

    // The finale forks from a copy of where it stands.
    let finale = store.load(AUTOSAVE).unwrap();
    store.save("finale", &finale).unwrap();

    // Branch one: continue into free play, and fly it.
    shell.finish_story(true, &source);
    finish_cinematics(&mut shell);
    assert_eq!(shell.screen, Screen::Bridge, "{:?}", shell.notice);
    assert!(shell.career.as_ref().unwrap().free_play_unlocked);
    assert!(!shell.career.as_ref().unwrap().terminated);
    let completed = shell.career.as_ref().unwrap().records.contracts_completed;
    // A named scenario replayed in free play is its whole chain again, so
    // fly until one completes.
    let mut free = Vec::new();
    for hop in 0..30 {
        if shell.career.as_ref().unwrap().records.contracts_completed > completed {
            break;
        }
        assert!(hop < 29, "free play completes nothing: {}", free.join(" > "));
        next_briefing(&mut shell, &source);
        free.push(shell.contract.as_ref().unwrap().definition.clone());
        fly(
            &mut shell,
            &store,
            &source,
            &resources,
            &mut ledger,
            true,
            true,
        );
        finish_cinematics(&mut shell);
    }
    println!("free play: {}", free.join(" > "));
    // A second finish_story does nothing now.
    let held = shell.career.clone();
    shell.finish_story(true, &source);
    assert_eq!(shell.career, held);

    // Branch two: from the saved finale, retire.
    // A player who quit at the choice and reloads lands on the Bridge; the
    // board routes the pending progression back through the story movie to
    // the same choice, settling nothing on the way.
    let mut shell = reload(&store, "finale");
    let before = shell.career.as_ref().unwrap().records.contracts_completed;
    let balance = shell.career.as_ref().unwrap().balance;
    shell.select_tab(Tab::Contracts);
    shell.accept_offer(&source);
    finish_cinematics(&mut shell);
    assert_eq!(shell.screen, Screen::StoryComplete, "{:?}", shell.notice);
    assert_eq!(shell.career.as_ref().unwrap().balance, balance);
    shell.finish_story(false, &source);
    finish_cinematics(&mut shell);
    assert_eq!(shell.screen, Screen::Ending, "{:?}", shell.notice);
    let retired = shell.career.clone().unwrap();
    assert!(retired.terminated);
    assert!(retired.records.contracts_completed >= before);
    let View::Ending(ending) = shell.view(&source) else {
        panic!("the ending view");
    };
    println!(
        "retired: net worth {} against {}, {}",
        ending.net_worth, ending.threshold, ending.resource
    );
    // The retired career reloads as ended.
    let resumed = reload(&store, AUTOSAVE);
    assert!(resumed.career.as_ref().unwrap().terminated);

    // And a second career begins from the title, fresh.
    // By way of the credits: the story is over (ADR 0339).
    shell.ending_to_title();
    assert_eq!(
        shell.cinematic(),
        Some(mercs_shell::shell::Cinematic::Credits)
    );
    finish_cinematics(&mut shell);
    assert_eq!(shell.screen, Screen::Title);
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Second Wind".into();
    shell.form.player_name = "Kell".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);
    let second = shell.career.clone().unwrap();
    assert_eq!(second.unit_name, "Second Wind");
    assert!(!second.terminated && !second.free_play_unlocked);
    assert_eq!(second.records.missions_flown, 0);
    assert_eq!(second.records.contracts_completed, 0);
    assert_eq!(second.balance, 1_000_000);
    let mut second_ledger = Ledger::default();
    next_briefing(&mut shell, &source);
    fly(
        &mut shell,
        &store,
        &source,
        &resources,
        &mut second_ledger,
        true,
        true,
    );
    assert_eq!(shell.career.as_ref().unwrap().records.missions_flown, 1);
    // The first career's finale is still there, untouched by the second.
    assert_eq!(store.load("finale").unwrap(), finale);
    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_linear_career_plays_from_novice_to_its_end() {
    use mercs_campaign::career::Mode;
    let source = archive();
    let resources = assembly::bwd_resources(source.bytes());
    let store = store("linear");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.mode = Mode::Mercenary;
    shell.form.unit_name = "Novice".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);
    // Registration issues NOVICE's offered lists whole (`0x10049411`,
    // `0x10049399`, `0x100495AF`) and seats nobody.
    let novice = mercs_campaign::progression::load_definition("NOVICE", &source).unwrap();
    {
        let career = shell.career.as_ref().unwrap();
        let contract = shell.contract.as_ref().unwrap();
        assert_eq!(career.hangar.len(), novice.offered.mechs.len());
        assert_eq!(career.hangar.len(), 18);
        assert_eq!(career.inventory.len(), novice.offered.items.len());
        assert!(contract.offered.mechs.is_empty() && contract.offered.items.is_empty());
        assert_eq!(career.player().unwrap().assigned_mech, None);
        assert_eq!(career.balance, 0);
    }

    let mut ledger = Ledger::default();
    let mut seatings = 0;
    for hop in 0..200 {
        if shell.screen == Screen::Title && shell.career.is_none() {
            break;
        }
        assert_ne!(
            shell.screen,
            Screen::Ending,
            "the linear career ended in failure: {}",
            ledger.path.join(" > ")
        );
        assert!(hop < 199, "no end after 200 hops: {}", ledger.path.join(" > "));
        if hop % 5 == 4 && shell.can_save() {
            shell.set_slot_name("novice");
            assert!(matches!(shell.save_here(), Effect::Saved(_)));
            let resumed = reload(&store, "novice");
            assert_eq!(resumed.career, shell.career);
            shell = resumed;
            ledger.reloads += 1;
        }
        let balance = shell.career.as_ref().unwrap().balance;
        next_briefing(&mut shell, &source);
        if hop == 0 {
            // The first dropship entry loads Novice1 and issues its lists
            // in place of NOVICE's, none of which the lab committed.
            let novice1 = mercs_campaign::progression::load_definition("Novice1", &source).unwrap();
            let career = shell.career.as_ref().unwrap();
            assert_eq!(shell.contract.as_ref().unwrap().definition, "Novice1");
            let issued: Vec<_> = career.hangar.iter().map(|m| &m.designation).collect();
            let offered: Vec<_> = novice1.offered.mechs.iter().map(|m| &m.designation).collect();
            assert_eq!(issued, offered);
            let founding: Vec<_> = novice.offered.mechs.iter().map(|m| &m.designation).collect();
            println!("linear issue: NOVICE {founding:?}; Novice1 {issued:?}");
            assert_eq!(
                career.inventory.len(),
                novice.offered.items.len() + novice1.offered.items.len(),
                "the issue appends items"
            );
        }
        if seat_the_player(&mut shell) {
            seatings += 1;
        }
        fly(
            &mut shell,
            &store,
            &source,
            &resources,
            &mut ledger,
            true,
            hop % 3 == 1,
        );
        if let Some(career) = shell.career.as_ref() {
            assert_eq!(career.balance, balance, "linear mode has no money");
        }
    }
    println!(
        "linear: {} missions, {} reloads, {} seatings, path {}",
        ledger.missions,
        ledger.reloads,
        seatings,
        ledger.path.join(" > ")
    );
    // The pilot takes a Mech at the first departure and after each of the
    // ten selector-2 resets, which unseat the player and replace every Mech
    // the lab has not committed; a case-1 load keeps the seat.
    assert_eq!(seatings, 11);
    let expected: Vec<String> = (1..=36).map(|n| format!("Novice{n}")).collect();
    let flown: Vec<String> = ledger.path.iter().map(|d| d.to_ascii_lowercase()).collect();
    let expected: Vec<String> = expected.iter().map(|d| d.to_ascii_lowercase()).collect();
    assert_eq!(flown, expected, "NOVICE itself is never flown");
    let _ = std::fs::remove_dir_all(store.root());
}

/// The duty roster, as a linear pilot uses it: when the player has no Mech
/// the launch refuses, and the player takes the first one nobody sits in.
/// Returns whether it had to.
fn seat_the_player(shell: &mut Shell) -> bool {
    let career = shell.career.as_ref().unwrap();
    let player = career.player().unwrap();
    if player.assigned_mech.is_some() {
        return false;
    }
    let person = player.identity.unwrap();
    let mech = career
        .hangar
        .iter()
        .find(|m| m.assigned_crew.is_none())
        .and_then(|m| m.identity)
        .expect("an issued Mech to take");
    assert!(matches!(shell.launch(), Effect::None));
    assert!(
        shell.take_notice().is_some_and(|n| n.contains("no Mech")),
        "the launch refuses an unseated pilot"
    );
    assert_eq!(shell.screen, Screen::Briefing);
    assert!(matches!(shell.assign(person, mech), Effect::None));
    assert_eq!(
        shell.career.as_ref().unwrap().player().unwrap().assigned_mech,
        Some(mech)
    );
    true
}



/// Every AI actor that, at some tick of `seconds`, was in `target` or
/// `attack` against `victim`'s handle, as `(ai index, group)`.
fn hunters_of(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    seconds: u32,
    victim: impl Fn(&mercs_sim::mission_runtime::MissionRuntime, u16) -> bool,
) -> std::collections::BTreeSet<(usize, u8)> {
    let mut found = std::collections::BTreeSet::new();
    for _ in 0..(181 * seconds) {
        runtime.step(&mercs_sim::mech::MechInput::default());
        for (i, a) in runtime.ai.iter().enumerate() {
            let engaged = a.rules.state == mercs_sim::ai::AiState::Target as i16
                || a.rules.state == mercs_sim::ai::AiState::Attack as i16;
            if engaged && victim(runtime, a.rules.targets.working) {
                found.insert((i, a.group));
            }
        }
    }
    found
}

/// **The owner's report, 2026-09-23**: on a new linear career's first
/// flight, `Novice1` on `tra1scn1`, the drill instructor and the three other
/// Mechs attacked the player within seconds, on a mission whose briefing is
/// a patrol with the instructor. All four groups there are neutral, and the
/// hostile selector lets a neutral acquire the player's side; what the
/// original does instead is keep them on their mission records' errands
/// (`a_records_assignment_mode_keeps_the_neutrals_on_their_errand`). This
/// flies the owner's own launch.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn the_first_training_mission_leaves_the_player_to_the_patrol() {
    use mercs_campaign::career::Mode;
    let source = archive();
    let resources = assembly::bwd_resources(source.bytes());
    let store = store("linear-neutrals");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.mode = Mode::Mercenary;
    shell.form.unit_name = "Novice".into();
    shell.form.player_name = "Pilot".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);
    next_briefing(&mut shell, &source);
    seat_the_player(&mut shell);
    let Effect::Launch(launch) = shell.launch() else {
        panic!("a launch: {:?}", shell.notice);
    };
    assert_eq!(launch.scene.to_ascii_lowercase(), "tra1scn1");
    let rules = flight_rules(Some(&launch));
    let closure = assembly::closure_of(&resources, &launch.scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, mut report) = assembly::assemble(
        source.bytes(),
        &closure,
        &groups,
        &catalog,
        crate::stand_ins(&rules),
    )
    .unwrap();
    assert!(career_lance_reaches(&closure));
    apply_launch(&mut runtime, &mut report, source.bytes(), &launch, rules.durability);
    let player = runtime.actor_handles[0].unwrap().0;
    let hunters = hunters_of(&mut runtime, 60, |_, target| target == player);
    assert!(hunters.is_empty(), "nobody on the patrol hunts the player: {hunters:?}");
    let _ = std::fs::remove_dir_all(store.root());
}

/// The records that keep a neutral instructor off the player do not stop him
/// fighting: on `tra4scn1` he still engages the opposing Mechs, and they him,
/// while nobody engages the player.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_neutral_instructor_still_fights_the_opposing_side() {
    let source = archive();
    let resources = assembly::bwd_resources(source.bytes());
    let closure = assembly::closure_of(&resources, "tra4scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let stand = crate::stand_ins(&flight_rules(None));
    let (mut runtime, _) =
        assembly::assemble(source.bytes(), &closure, &groups, &catalog, stand).unwrap();
    let player = runtime.actor_handles[0].unwrap().0;
    let side_of = |runtime: &mercs_sim::mission_runtime::MissionRuntime, target: u16| {
        runtime
            .world
            .actors
            .get(i32::from(target & 0x00ff))
            .and_then(|actor| actor.allegiance)
    };
    let mut on_player = std::collections::BTreeSet::new();
    let mut neutral_on_enemy = false;
    for _ in 0..(181 * 600) {
        runtime.step(&mercs_sim::mech::MechInput::default());
        for (i, a) in runtime.ai.iter().enumerate() {
            let engaged = a.rules.state == mercs_sim::ai::AiState::Target as i16
                || a.rules.state == mercs_sim::ai::AiState::Attack as i16;
            if !engaged {
                continue;
            }
            let target = a.rules.targets.working;
            if target == player {
                on_player.insert((i, a.group));
            }
            if a.group == 1 && side_of(&runtime, target) == Some(mercs_sim::ai::ActorAllegiance::Opposing) {
                neutral_on_enemy = true;
            }
        }
    }
    assert!(on_player.is_empty(), "nobody hunts the player: {on_player:?}");
    assert!(neutral_on_enemy, "the instructor (group 1, neutral) engages an opposing Mech");
}


/// **What keeps the original's neutrals off the player**, recovered
/// 2026-09-23: a mission record's assignment mode (`MTBL` `+0x31`) becomes
/// the actor's order flags on the record change and the work assignment
/// (`0x1000BD7E`), and mode 1's `0x2` switches the reactive search off. Every
/// record of the training instructors and `tra1scn1`'s trainees is mode 1.
/// No neutral in the seven scenes that field one hunts the player; the
/// control zeroes `tra1scn1`'s modes and all four do.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn a_records_assignment_mode_keeps_the_neutrals_on_their_errand() {
    let source = archive();
    let resources = assembly::bwd_resources(source.bytes());
    for (scene, zero_modes) in [
        ("tra1scn1", false),
        ("tra2scn1", false),
        ("tra3scn1", false),
        ("tra4scn1", false),
        ("gra1scn1", false),
        ("out3scn1", false),
        ("sig3scn1", false),
        ("tra1scn1", true),
    ] {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let neutral: Vec<u8> = groups
            .groups
            .iter()
            .filter(|g| matches!(g.allegiance, Some(mercs_formats::star::StarAllegiance::Neutral)))
            .map(|g| g.index)
            .collect();
        let stand = crate::stand_ins(&flight_rules(None));
        let (mut runtime, _) =
            assembly::assemble(source.bytes(), &closure, &groups, &catalog, stand).unwrap();
        if zero_modes {
            for star in &mut runtime.mission.spec.stars {
                for objective in &mut star.objectives {
                    objective.assignment_mode = 0;
                }
            }
        }
        let player = runtime.actor_handles[0].unwrap().0;
        let neutral_hunters: std::collections::BTreeSet<(usize, u8)> =
            hunters_of(&mut runtime, 60, |_, target| target == player)
                .into_iter()
                .filter(|(_, group)| neutral.contains(group))
                .collect();
        println!("{scene} (modes zeroed {zero_modes}): neutral groups {neutral:?} hunting the player {neutral_hunters:?}");
        if zero_modes {
            assert_eq!(neutral_hunters.len(), 4, "the control: without the modes all four hunt");
        } else {
            assert!(neutral_hunters.is_empty(), "{scene}: a neutral on its errand leaves the player alone");
        }
    }
}

/// What a scripted mission writes into its runtime before the return is
/// read from it.
#[derive(Debug, Clone, Copy, Default)]
struct Script {
    /// Front armour off three of the player's sections.
    wear: bool,
    /// A weapon of the player's lost in a section that survives.
    critical: bool,
    /// The player's first bin of ammunition spent to its last round.
    spend: bool,
    /// A lance mate's centre torso destroyed: the Mech and its pilot lost.
    lose_lance_mate: bool,
    /// The player ejects, through the simulation's own eject.
    eject: bool,
    /// An opposing Mech killed by the player, a salvage candidate.
    kill_for_salvage: bool,
}

/// The scripted career's running account.
#[derive(Default, Debug)]
struct Account {
    missions: u32,
    failures: u32,
    debrief_reloads: u32,
    round_trips: u32,
    relaunches_checked: u32,
    worn: u32,
    critical_losses: u32,
    /// Sections with a part missing (a weapon or a spent bin) that a repair
    /// made whole.
    parts_restored: u32,
    /// Launches whose player's Mech still lacked a part it lost.
    flown_with_loss: u32,
    spent_bins: u32,
    lance_flights: u32,
    lance_lost: u32,
    ejections: u32,
    salvage_parts: u32,
    salvage_stored: u32,
    mechs_bought: u32,
    stock_bought: u32,
    hired: u32,
    kills: u32,
    repair_charges: i64,
    path: Vec<String>,
}

/// The player's lance mates in the runtime, as `mission_return` finds them:
/// the player group's actors after its first slot, by their launch slot.
fn lance_actors(runtime: &mercs_sim::mission_runtime::MissionRuntime) -> Vec<(usize, usize)> {
    runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(_, a)| a.group == runtime.pilots[0].group)
        .filter_map(|(i, a)| {
            let slot = usize::try_from(a.formation_slot).ok()?;
            (slot > 0).then_some((i, slot - 1))
        })
        .collect()
}

/// Write `script` into the flight's runtime, as a flight would have left it.
/// Returns the weapon code lost, if one was, whether a lance mate's Mech was
/// destroyed, and whether an opposing Mech was killed: a scene may field none.
fn script_outcome(
    client: &mut crate::Client,
    script: Script,
    account: &mut Account,
) -> (Option<u16>, bool, bool) {
    // A Mech a player may own (ADR 0308): an Elemental's wreck, the first
    // hostile of wol5scn1, is no salvage record, so it is not the kill.
    let configurations = client.actor_configurations.clone();
    let runtime = &mut client.runtime;
    let mut lost = None;
    let mut lance_lost = false;
    let mut killed = false;
    {
        let mech = &mut runtime.pilots[0].mech;
        let armour = mech.spec.armour_scale();
        if script.wear {
            for section in [2, 3, 4] {
                let s = &mut mech.sections[section];
                s.front_armor = (s.front_armor - 9.0 * armour).max(0.0);
            }
            account.worn += 1;
        }
        if script.critical {
            let code = mech.critical_slots.iter().enumerate().find_map(|(i, slots)| {
                (mech.sections[i].internal > 0.0)
                    .then(|| slots.iter().copied().find(|&c| c > 0 && c < 10_000))
                    .flatten()
            });
            if let Some(code) = code {
                for slots in &mut mech.critical_slots {
                    slots.retain(|&c| c != code);
                }
                lost = Some(code);
                account.critical_losses += 1;
            }
        }
        if script.spend
            && let Some(code) = mech.ammunition_loads.first().map(|l| l.code)
        {
            mech.empty_ammunition(code);
            account.spent_bins += 1;
        }
    }
    if script.lose_lance_mate
        && let Some(&(index, _)) = lance_actors(runtime).first()
    {
        let mech = &mut runtime.ai[index].mech;
        mech.sections[2] = mercs_sim::damage::SectionDurability {
            front_armor: 0.0,
            rear_armor: 0.0,
            internal: 0.0,
        };
        mech.sections_at_death = Some(mech.sections);
        mech.destroyed = true;
        account.lance_lost += 1;
        lance_lost = true;
    }
    if script.kill_for_salvage {
        let by = runtime.player_shot_source();
        let victim = runtime.ai.iter().position(|a| {
            a.mech.spec.actor_class == 1
                && !a.mech.destroyed
                && configurations
                    .get(a.actor_index)
                    .is_some_and(|c| mercs_campaign::catalog::a_players_mech(c))
                && runtime
                    .actor_handles
                    .get(a.actor_index)
                    .copied()
                    .flatten()
                    .and_then(|h| runtime.world.actors.get(i32::from(h.slot())))
                    .is_some_and(|o| {
                        o.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                    })
        });
        if let Some(victim) = victim {
            let handle = runtime.actor_handles[runtime.ai[victim].actor_index].unwrap();
            let mech = &mut runtime.ai[victim].mech;
            mech.sections[2].front_armor = 0.0;
            mech.sections[2].internal = 0.0;
            mech.sections_at_death = Some(mech.sections);
            mech.destroyed = true;
            runtime.killed_by.insert(handle.0, Some(by));
            killed = true;
        }
    }
    if script.eject {
        runtime.request_eject(0);
        runtime.step(&mercs_sim::mech::MechInput::default());
        assert!(runtime.player_ejected(), "the eject was spent");
        account.ejections += 1;
    }
    (lost, lance_lost, killed)
}

/// A Mech as the runtime built it returns its own configuration untouched:
/// what a relaunch of a damaged, part-lost career Mech carries in.
fn assert_relaunched(launch: &Launch, runtime: &mercs_sim::mission_runtime::MissionRuntime, account: &mut Account) {
    assert_eq!(
        mercs_campaign::combat::returned_config(&launch.player.mech.config, &runtime.pilots[0].mech),
        launch.player.mech.config,
        "{}: the player's Mech relaunches as the career holds it",
        launch.player.mech.config.display_name
    );
    account.relaunches_checked += 1;
    for (index, slot) in lance_actors(runtime) {
        let Some(seat) = launch.lance.get(slot) else {
            continue;
        };
        assert_eq!(
            mercs_campaign::combat::returned_config(&seat.mech.config, &runtime.ai[index].mech),
            seat.mech.config,
            "{}: a lance mate's Mech relaunches as the career holds it",
            seat.mech.config.display_name
        );
        account.relaunches_checked += 1;
    }
}

/// The player in a Mech: the first nobody sits in, or a lance mate's, whose
/// pilot stands down. Returns whether anything moved.
fn seat_the_commander(shell: &mut Shell) -> bool {
    let career = shell.career.as_ref().unwrap();
    let player = career.player().unwrap();
    if player.assigned_mech.is_some() {
        return false;
    }
    let person = player.identity.unwrap();
    let free = career
        .hangar
        .iter()
        .find(|m| m.assigned_crew.is_none())
        .and_then(|m| m.identity);
    let mech = match free {
        Some(mech) => mech,
        None => {
            let (pilot, mech) = career
                .hangar
                .iter()
                .find_map(|m| Some((m.assigned_crew?, m.identity?)))
                .expect("a Mech for the commander");
            assert!(matches!(shell.unassign(pilot), Effect::None));
            mech
        }
    };
    assert!(matches!(shell.assign(person, mech), Effect::None), "{:?}", shell.notice);
    true
}

/// At a Starport, between contracts: a pilot hired and a Mech bought for the
/// lance when the balance allows, the stock a lost part needs bought, and
/// the hangar repaired (unless `repair` is false). Aboard, the repair alone.
fn maintain(shell: &mut Shell, source: &Archive, account: &mut Account, repair: bool) {
    let docked = !shell.deployed();
    if docked {
        // A lance mate when there is none: a Mech for them first, the one
        // nobody sits in or the cheapest on sale while it costs no more than
        // half the balance, then the first pilot on offer.
        let career = shell.career.as_ref().unwrap();
        let contract = shell.contract.as_ref().unwrap();
        let crew = career.crew.iter().filter(|p| !p.is_player).count();
        let spare = career.hangar.iter().any(|m| m.assigned_crew.is_none());
        let owned = career.hangar.len();
        let buy = contract
            .offered
            .mechs
            .iter()
            .enumerate()
            .map(|(i, m)| (mercs_campaign::lab::valuation(m, contract.campaign_year), i))
            .min()
            .filter(|&(price, _)| price <= career.balance / 2)
            .map(|(_, index)| index);
        let wanted = crew == 0 && !contract.offered.crew.is_empty();
        if wanted && !spare && let Some(index) = buy {
            shell.select_tab(Tab::Hangar);
            shell.buy_mech(index);
            assert_eq!(
                shell.career.as_ref().unwrap().hangar.len(),
                owned + 1,
                "{:?}",
                shell.notice
            );
            account.mechs_bought += 1;
        }
        let spare = shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .any(|m| m.assigned_crew.is_none());
        if wanted && spare {
            shell.select_tab(Tab::Personnel);
            let before = shell.career.as_ref().unwrap().crew.len();
            shell.hire_crew(0);
            assert_eq!(
                shell.career.as_ref().unwrap().crew.len(),
                before + 1,
                "{:?}",
                shell.notice
            );
            account.hired += 1;
        }
        // The stock a lost part needs, where the market offers it.
        let career = shell.career.as_ref().unwrap();
        let contract = shell.contract.as_ref().unwrap();
        let mut wanted = Vec::new();
        for mech in &career.hangar {
            let Some(reference) = mech.repair_config.clone() else {
                continue;
            };
            let plan = mercs_campaign::lab::repair_plan(career, mech, &reference, [true; 8]);
            for need in plan.needs.iter().filter(|n| n.missing) {
                if let Some(index) = contract.offered.items.iter().position(|item| {
                    item.class == need.class && item.catalog_index == need.catalog_index
                }) {
                    wanted.push(index);
                }
            }
        }
        wanted.sort_unstable();
        wanted.dedup();
        for index in wanted.into_iter().rev() {
            let item = shell.contract.as_ref().unwrap().offered.items[index].clone();
            let before = shell.career.as_ref().unwrap().inventory.len();
            shell.select_tab(Tab::Store);
            shell.transact_stock(
                mercs_shell::shell::StockAction::Buy,
                &mercs_shell::shell::StockKey { index, item },
            );
            if shell.career.as_ref().unwrap().inventory.len() > before {
                account.stock_bought += 1;
            }
            shell.take_notice();
        }
    }
    if seat_the_commander(shell) {
        assert!(shell.career.as_ref().unwrap().player().unwrap().assigned_mech.is_some());
    }
    // Seat whoever stands in the hall in what nobody sits in.
    loop {
        let career = shell.career.as_ref().unwrap();
        let Some(person) = career
            .crew
            .iter()
            .find(|p| !p.is_player && p.assigned_mech.is_none())
            .and_then(|p| p.identity)
        else {
            break;
        };
        let Some(mech) = career
            .hangar
            .iter()
            .find(|m| m.assigned_crew.is_none())
            .and_then(|m| m.identity)
        else {
            break;
        };
        assert!(matches!(shell.assign(person, mech), Effect::None));
    }
    if !repair {
        return;
    }
    let lost_before: usize = shell
        .career
        .as_ref()
        .unwrap()
        .hangar
        .iter()
        .filter_map(|m| m.repair_config.as_ref().map(|r| (m, r)))
        .map(|(m, r)| (0..8).filter(|&s| mercs_campaign::combat::section_missing(&m.config, r, s)).count())
        .sum();
    let balance = shell.career.as_ref().unwrap().balance;
    shell.select_tab(Tab::Repair);
    shell.repair_scope(mercs_shell::shell::RepairScope::All, source);
    shell.take_notice();
    let career = shell.career.as_ref().unwrap();
    account.repair_charges += i64::from(balance) - i64::from(career.balance);
    let lost_after: usize = career
        .hangar
        .iter()
        .filter_map(|m| m.repair_config.as_ref().map(|r| (m, r)))
        .map(|(m, r)| (0..8).filter(|&s| mercs_campaign::combat::section_missing(&m.config, r, s)).count())
        .sum();
    account.parts_restored += u32::try_from(lost_before.saturating_sub(lost_after)).unwrap();
}

/// **A new career played from its first contract to its end through the
/// code a player's career runs** (item 3 of the next ten, step 2;
/// `docs/CAMPAIGN_GATE_AUDIT.md`).
///
/// The whole-career walks above return every Mech untouched. This one
/// launches each mission with the client's own `build_mission`, writes a
/// scripted outcome into that mission's runtime (armour off, a weapon lost
/// in a section that survives, a bin spent, a lance mate's Mech destroyed,
/// an ejection through the simulation's own eject, an opposing Mech killed
/// by the player), and turns the runtime into the shell's return with the
/// client's own code ([`returned_from`], which `mission_return` calls). The
/// objectives come from the scene's tables, as the walks above take them,
/// since only a flight completes them. Between missions it takes salvage,
/// hires and buys at a Starport where the lance needs it, buys the stock a
/// lost part needs, and repairs. Every mission's settled autosave is
/// reloaded into a fresh shell, and between every two missions the career
/// is saved to a slot and loaded through the save page, each standing where
/// it stood. The player's Mech and the lance's are checked to relaunch as
/// the career holds them, lost parts and all; once, the repair is left for a
/// mission so a Mech flies without the weapon it lost.
///
/// What it does not drive: the flight (the client's window), and so the
/// objectives' own completion and the kills' and pay's own counts, which the
/// fight suites and the random-contract sweep cover. The handoff's kill
/// counts stay zero here, as nothing fired.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_scripted_career_carries_its_damage_losses_and_salvage_to_the_end() {
    use mercs_campaign::career::Mode;
    let source = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let resources = assembly::bwd_resources(&bytes);
    let store = store("scripted");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.unit_name = "Scripted Lance".into();
    shell.form.player_name = "Kell".into();
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);

    let mut account = Account::default();
    let started = Instant::now();
    for hop in 0..200 {
        if shell.screen == Screen::StoryComplete {
            break;
        }
        assert_ne!(
            shell.screen,
            Screen::Ending,
            "the career ended early: {}",
            account.path.join(" > ")
        );
        assert!(shell.career.is_some(), "the session ended: {:?}", shell.notice);
        assert!(hop < 199, "no finale after 200 hops: {}", account.path.join(" > "));

        // Once, the Mech that lost a part flies again without it.
        let repair = !(account.critical_losses == 1 && account.flown_with_loss == 0);
        maintain(&mut shell, &source, &mut account, repair);

        // Between every two missions: saved to a slot and loaded through the
        // save page, into a fresh shell that stands where this one stood.
        assert!(shell.can_save(), "hop {hop}: a save between missions");
        shell.set_slot_name("scripted");
        assert!(matches!(shell.save_here(), Effect::Saved(_)), "{:?}", shell.notice);
        let mut resumed = Shell::new(store.clone());
        resumed.open_saves();
        let View::SaveLoad(slots) = resumed.view(&source) else {
            panic!("the slots view");
        };
        let at = slots.slots.iter().position(|s| s.slot == "scripted").unwrap();
        resumed.select_slot(at);
        assert!(matches!(resumed.load_selected(), Effect::Loaded(_)), "{:?}", resumed.notice);
        assert_eq!(resumed.career, shell.career, "hop {hop}: the career");
        assert_eq!(resumed.contract, shell.contract, "hop {hop}: the contract");
        assert_eq!(resumed.ruleset, shell.ruleset, "hop {hop}: the ruleset");
        assert_eq!(resumed.deployed(), shell.deployed(), "hop {hop}: the deployment");
        shell = resumed;
        account.round_trips += 1;

        next_briefing(&mut shell, &source);
        assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
        let contract = shell.contract.clone().unwrap();
        let fatal = contract
            .failure_successors
            .first()
            .is_none_or(|n| n.eq_ignore_ascii_case("DEATH"));
        let succeed = fatal || hop % 7 != 3;
        let Effect::Launch(launch) = shell.launch() else {
            panic!("hop {hop}: a launch: {:?}", shell.take_notice());
        };
        let launch = *launch;
        if launch.player.mech.repair_config.as_ref().is_some_and(|reference| {
            (0..8).any(|s| {
                mercs_campaign::combat::section_missing(&launch.player.mech.config, reference, s)
            })
        }) {
            account.flown_with_loss += 1;
        }
        account.path.push(contract.definition.clone());

        // The launch as the client's campaign loop builds it.
        let sound = crate::audio::SoundHost::null(&bytes);
        let Some(MissionBuild {
            mut client, closure, ..
        }) = build_mission(&bytes, &path, &[], None, Some(&launch), sound)
        else {
            panic!("{}: the mission should build", launch.scene);
        };
        let flight = Flight {
            launch: launch.clone(),
            career_flies: career_lance_reaches(&closure),
            abandoned: false,
            flies_again: false,
            over_since: None,
        };
        let others = shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .filter(|m| m.identity != launch.player.mech.identity)
            .count();
        let lose_lance_mate =
            account.lance_lost == 0 && hop >= 4 && !lance_actors(&client.runtime).is_empty();
        let script = if flight.career_flies {
            assert_relaunched(&launch, &client.runtime, &mut account);
            if !launch.lance.is_empty() {
                account.lance_flights += 1;
            }
            Script {
                wear: true,
                critical: hop % 4 == 1,
                spend: hop % 3 == 0,
                lose_lance_mate,
                eject: account.ejections == 0
                    && hop >= 10
                    && succeed
                    && others > 0
                    && !lose_lance_mate,
                kill_for_salvage: succeed
                    && mercs_campaign::salvage::contract_allowed(
                        &contract,
                        shell.career.as_ref().unwrap().mode,
                    ),
            }
        } else {
            Script::default()
        };
        let (lost, lance_lost, killed) = script_outcome(&mut client, script, &mut account);
        let result = scene_result(&resources, &launch.scene, succeed);
        let returned = returned_from(&client, &flight, result.clone(), launch.ruleset);
        drop(client);

        // What the client hands the shell carries the script.
        if flight.career_flies {
            let player = returned
                .damage
                .iter()
                .find(|d| Some(d.identity) == launch.player.mech.identity)
                .expect("the player's Mech reports");
            let config = player.configuration.as_ref().unwrap();
            if let Some(code) = lost {
                assert!(
                    !config
                        .pieces
                        .iter()
                        .any(|p| p.active_critical_slots().contains(&code)),
                    "the lost weapon's cells are zero"
                );
                assert!(!config.weapons.iter().any(|w| w.equipment_code == u32::from(code)));
            }
            if killed {
                assert!(!returned.recovery.is_empty(), "the kill is a salvage record");
                account.kills += 1;
            }
            assert_eq!(
                returned.handoff.status,
                if script.eject {
                    mercs_shell::shell::PILOT_EJECTED
                } else {
                    mercs_shell::shell::PILOT_ALIVE
                }
            );
        }

        let before = shell.career.clone().unwrap();
        let effect = shell.mission_returned(returned.clone());
        if script.eject {
            assert_eq!(shell.cinematic(), Some(mercs_shell::shell::Cinematic::Ejection));
            assert!(matches!(shell.finish_cinematic(), Effect::Saved(_)), "{:?}", shell.notice);
        } else {
            assert!(matches!(effect, Effect::Saved(_)), "{:?}", shell.notice);
        }
        assert_eq!(shell.screen, Screen::Debrief, "{:?}", shell.notice);
        account.missions += 1;
        if !succeed {
            account.failures += 1;
        }
        let after = shell.career.clone().unwrap();
        let View::Debrief(debrief) = shell.view(&source) else {
            panic!("the debrief view");
        };
        let record = debrief.record.unwrap();
        assert!(record.settlement.applied);
        // The salvage line's reason: a won mission the gate refuses, of a
        // contract that declares salvage rights, by its scene.
        assert_eq!(
            record.salvage_withheld,
            if succeed {
                mercs_campaign::salvage::contract_withheld(
                    &contract,
                    shell.career.as_ref().unwrap().mode,
                )
            } else {
                None
            },
            "{}: the salvage line's reason",
            contract.definition
        );
        assert_eq!(
            record.settlement.compensation,
            if succeed { contract.award_a } else { contract.award_b },
            "{}: the compensation the board shows",
            contract.definition
        );
        assert_eq!(
            after.balance,
            before
                .balance
                .wrapping_add(record.settlement.gross_payment)
                .wrapping_add(record.settlement.compensation)
                .wrapping_sub(record.settlement.expenses),
            "{}: income less expenses",
            contract.definition
        );
        assert_eq!(after.records.missions_flown, before.records.missions_flown + 1);
        println!(
            "scripted hop {hop}: {} on {} {}, balance {} -> {}, lost part {lost:?}, lance lost {lance_lost},              kill {killed}, eject {}, {} salvage records, {} Mechs, {} crew, lance of {}",
            contract.definition,
            launch.scene,
            if succeed { "won" } else { "failed" },
            before.balance,
            after.balance,
            script.eject,
            returned.recovery.len(),
            after.hangar.len(),
            after.crew.len(),
            launch.lance.len()
        );
        if lance_lost {
            assert_eq!(record.mechs_lost.len(), 1 + usize::from(script.eject), "{record:?}");
            assert_eq!(record.crew_lost.len(), 1, "the pilot is lost with the Mech");
        }
        if script.eject {
            assert!(
                !after.hangar.iter().any(|m| m.identity == launch.player.mech.identity),
                "the ejected Mech is gone"
            );
            assert_eq!(after.player().unwrap().assigned_mech, None);
        }
        // Every surviving Mech that flew holds what the return carried, and
        // keeps its accepted layout to repair to.
        for damage in &returned.damage {
            if let Some(mech) = after.hangar.iter().find(|m| m.identity == Some(damage.identity)) {
                assert_eq!(Some(&mech.config), damage.configuration.as_ref());
                assert!(mech.repair_config.is_some());
            }
        }
        // A repeated return settles nothing.
        assert!(matches!(shell.mission_returned(returned), Effect::None));
        assert_eq!(shell.career.as_ref(), Some(&after));

        // Quit at the debrief and come back: the autosave stands where the
        // settlement left the career, the lost part still lost.
        let resumed = reload(&store, AUTOSAVE);
        assert_eq!(resumed.career, shell.career, "hop {hop}: the settled autosave");
        assert_eq!(resumed.contract, shell.contract, "hop {hop}: the settled contract");
        shell = resumed;
        account.debrief_reloads += 1;

        let balance = shell.career.as_ref().unwrap().balance;
        shell.continue_from_debrief(&source);
        finish_cinematics(&mut shell);
        while shell.screen == Screen::Salvage {
            let owned = shell.career.as_ref().unwrap().inventory.len();
            shell.take_all_salvage();
            shell.take_notice();
            if account.salvage_stored == 0
                && shell.career.as_ref().unwrap().hangar.len() < mercs_campaign::career::HANGAR_CAPACITY
                && matches!(shell.store_salvage(), Effect::None)
                && shell.take_notice().is_none()
            {
                account.salvage_stored += 1;
            }
            assert!(
                matches!(shell.accept_salvage_leaving_the_rest(), Effect::Saved(_)),
                "{:?}",
                shell.notice
            );
            account.salvage_parts += u32::try_from(
                shell.career.as_ref().unwrap().inventory.len().saturating_sub(owned),
            )
            .unwrap();
            shell.continue_from_debrief(&source);
            finish_cinematics(&mut shell);
        }
        if !matches!(shell.screen, Screen::Ending | Screen::Title | Screen::StoryComplete) {
            assert_eq!(
                shell.career.as_ref().unwrap().balance,
                balance,
                "{}: continuing moves no money",
                contract.definition
            );
        }
    }

    let career = shell.career.clone().unwrap();
    println!(
        "scripted career, {:.0} s: {account:?}",
        started.elapsed().as_secs_f64()
    );
    println!(
        "balance {}, {} Mechs, {} crew, {} items",
        career.balance,
        career.hangar.len(),
        career.crew.len(),
        career.inventory.len()
    );
    assert_eq!(career.records.missions_flown, account.missions);
    assert_eq!(account.round_trips, account.missions);
    assert_eq!(account.debrief_reloads, account.missions);
    // What the script was for, each at least once: a reader of this walk
    // who sees it pass should know the cases were met, not skipped.
    assert!(account.failures > 0, "a failure, retried");
    assert!(account.critical_losses > 1, "parts lost in surviving sections");
    assert!(account.flown_with_loss > 0, "a Mech relaunched without its lost part");
    assert!(account.parts_restored > 0, "lost parts repaired");
    assert!(account.stock_bought > 0, "a lost part bought at a Starport");
    assert!(account.spent_bins > 0, "bins spent");
    assert_eq!(account.lance_lost, 1, "a lance mate lost with the Mech");
    assert_eq!(account.ejections, 1, "an ejection");
    assert!(account.kills > 0 && account.salvage_parts > 0, "salvage taken");
    assert_eq!(account.salvage_stored, 1, "a wreck stored as a Mech");
    assert!(account.mechs_bought > 0 && account.hired > 0, "the lance bought and hired");
    assert!(account.repair_charges > 0, "repairs paid for");
    assert!(
        account.relaunches_checked > account.missions,
        "the lance's Mechs relaunch-checked as well as the player's"
    );
    let last = account.path.last().unwrap();
    let finale = mercs_campaign::progression::load_definition(last, &source).unwrap();
    assert_eq!(finale.campaign_type_selector, 4, "{last} is the story's last contract");

    // The end: retire from the finale, and the ended career reloads as ended.
    assert!(matches!(shell.finish_story(false, &source), Effect::Saved(_)));
    finish_cinematics(&mut shell);
    assert_eq!(shell.screen, Screen::Ending, "{:?}", shell.notice);
    assert!(shell.career.as_ref().unwrap().terminated);
    let resumed = reload(&store, AUTOSAVE);
    assert!(resumed.career.as_ref().unwrap().terminated);
    assert_eq!(resumed.career, shell.career);
    let _ = std::fs::remove_dir_all(store.root());
}

/// **The weapon groups set in flight come home with the Mech**: under
/// Enhanced, missions won, lost and aborted each change the groups through
/// the grid's own inputs, one of them with a weapon destroyed; the career's
/// Mech (by its identity, a twin of the same design beside it) holds them in
/// the autosave, the next launch flies them, the Mechlab shows them, and the
/// weapon a repair brings back is in its groups. Under Classic the one group
/// a weapon is kept the same way, and what an Enhanced flight left stays.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn the_groups_set_in_flight_come_home_with_the_mech() {
    use mercs_campaign::ruleset::Ruleset;
    use mercs_sim::group_keys::{GRID_RIGHT, GRID_TOGGLE};
    use mercs_sim::mech::MechInput;
    let source = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let resources = assembly::bwd_resources(&bytes);
    let found = |name: &str, ruleset: Ruleset| {
        let store = store(name);
        let mut shell = Shell::new(store.clone());
        shell.new_career();
        shell.form.unit_name = "Grouped".into();
        shell.form.player_name = "Kell".into();
        shell.ruleset = ruleset;
        assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
        finish_cinematics(&mut shell);
        shell.ruleset = ruleset;
        let career = shell.career.as_mut().unwrap();
        career.balance = 50_000_000;
        let mut twin = career.hangar[0].clone();
        twin.identity = Some(career.allocate_identity());
        twin.assigned_crew = None;
        career.hangar.push(twin);
        (shell, store)
    };
    let sets = |mech: &mercs_campaign::career::Mech| -> Vec<u8> {
        (0..mech.config.weapons.len())
            .map(|w| mech.weapon_set(w))
            .collect()
    };
    let launched = |shell: &mut Shell| {
        next_briefing(shell, &source);
        let Effect::Launch(launch) = shell.launch() else {
            panic!("a launch: {:?}", shell.take_notice());
        };
        let sound = crate::audio::SoundHost::null(&bytes);
        let Some(MissionBuild {
            client, closure, ..
        }) = build_mission(&bytes, &path, &[], None, Some(&launch), sound)
        else {
            panic!("{}: the mission should build", launch.scene);
        };
        let flight = Flight {
            launch: *launch,
            career_flies: career_lance_reaches(&closure),
            abandoned: false,
            flies_again: false,
            over_since: None,
        };
        assert!(
            flight.career_flies,
            "{}: the career's Mech",
            flight.launch.scene
        );
        (client, flight)
    };

    let (mut shell, store) = found("grouped", Ruleset::ENHANCED);
    let mine = shell
        .career
        .as_ref()
        .unwrap()
        .player()
        .unwrap()
        .assigned_mech
        .unwrap();
    let of = |shell: &Shell, id| {
        let career = shell.career.as_ref().unwrap();
        career
            .hangar
            .iter()
            .find(|m| m.identity == Some(id))
            .unwrap()
            .clone()
    };
    let twin = shell.career.as_ref().unwrap().hangar[1].clone();
    let mut kept = (sets(&of(&shell, mine)), [false; 5]);
    let mut account = Account::default();
    for (hop, how) in ["won", "lost", "aborted", "won"].into_iter().enumerate() {
        let (mut client, mut flight) = launched(&mut shell);
        let runtime = &mut client.runtime;
        assert_eq!(
            runtime.pilots[0]
                .mech
                .slots
                .iter()
                .map(|s| s.groups)
                .collect::<Vec<_>>(),
            kept.0,
            "{how}: the last flight's groups fly"
        );
        assert_eq!(runtime.pilots[0].group_fire_by_group, kept.1);
        // Weapon `hop % 2`: the cursor a group right, and the toggle there;
        // then that group's mode.
        let weapon = hop % 2;
        let press = |grid: u8, mode: bool| MechInput {
            selected_weapon: Some(weapon),
            group_grid: grid,
            toggle_group_fire: mode,
            ..MechInput::default()
        };
        for input in [
            press(0, false),
            press(GRID_RIGHT, false),
            press(0, false),
            press(GRID_TOGGLE, false),
            press(0, false),
            press(0, true),
            press(0, false),
        ] {
            runtime.step(&input);
        }
        let flown = (
            runtime.pilots[0]
                .mech
                .slots
                .iter()
                .map(|s| s.groups)
                .collect::<Vec<_>>(),
            runtime.pilots[0].group_fire_by_group,
        );
        assert_ne!(flown, kept, "{how}: the presses changed the groups");
        let mut lost = None;
        if how == "lost" {
            // The weapon just set, shot off.
            let mech = &mut runtime.pilots[0].mech;
            let code = mech.slots[weapon].mount.equipment_code;
            mech.slots[weapon].destroyed = true;
            for slots in &mut mech.critical_slots {
                slots.retain(|&c| c != code);
            }
            lost = Some(u32::from(code));
        }
        flight.abandoned = how == "aborted";
        let result = scene_result(&resources, &flight.launch.scene, how == "won");
        let returned = returned_from(&client, &flight, result, flight.launch.ruleset);
        drop(client);
        assert!(
            matches!(shell.mission_returned(returned), Effect::Saved(_)),
            "{:?}",
            shell.notice
        );

        let saved = reload(&store, AUTOSAVE);
        for (at, shell) in [("the career", &shell), ("the autosave", &saved)] {
            let mech = of(shell, mine);
            assert_eq!(mech.group_fire, flown.1, "{how}, {at}: the modes");
            for (slot, weapon) in flown
                .0
                .iter()
                .zip(&flight.launch.player.mech.config.weapons)
            {
                let at_home = mech
                    .config
                    .weapons
                    .iter()
                    .position(|w| w.equipment_code == weapon.equipment_code);
                match at_home {
                    Some(index) => assert_eq!(mech.weapon_set(index), *slot, "{how}, {at}"),
                    None => assert_eq!(Some(weapon.equipment_code), lost, "{how}, {at}"),
                }
            }
            let other = of(shell, twin.identity.unwrap());
            assert_eq!(
                (&other.config.weapons, &other.weapon_sets, other.group_fire),
                (&twin.config.weapons, &twin.weapon_sets, twin.group_fire),
                "{how}, {at}: the twin is another Mech"
            );
        }
        assert_eq!(
            saved.career, shell.career,
            "{how}: nothing is lost by the save"
        );
        shell = saved;
        shell.continue_from_debrief(&source);
        finish_cinematics(&mut shell);
        while shell.screen == Screen::Salvage {
            shell.accept_salvage_leaving_the_rest();
            shell.continue_from_debrief(&source);
            finish_cinematics(&mut shell);
        }
        // Repaired: the weapon shot off is back, in its groups. Its
        // replacement is in the stock.
        let career = shell.career.as_mut().unwrap();
        let wreck = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(mine))
            .unwrap();
        if let Some(reference) = wreck.repair_config.clone() {
            let plan = mercs_campaign::lab::repair_plan(career, wreck, &reference, [true; 8]);
            for need in plan.needs.iter().filter(|n| n.missing) {
                career.inventory.push(mercs_campaign::career::Item {
                    class: need.class,
                    catalog_index: need.catalog_index,
                    value: 1,
                    installed: None,
                    damaged: false,
                });
            }
        }
        maintain(&mut shell, &source, &mut account, true);
        assert_eq!(sets(&of(&shell, mine)), flown.0, "{how}: after the repair");
        kept = flown;
        println!("{how}: sets {:?}, modes {:?}", kept.0, kept.1);
    }
    shell.select_tab(Tab::MechLab);
    let at = shell
        .career
        .as_ref()
        .unwrap()
        .hangar
        .iter()
        .position(|m| m.identity == Some(mine))
        .unwrap();
    shell.choose_lab_mech(at);
    let view = shell.mechlab_view(&source);
    assert_eq!(
        view.weapons.iter().map(|w| w.groups).collect::<Vec<_>>(),
        kept.0,
        "the Mechlab"
    );
    assert_eq!(view.group_fire, kept.1);

    // Classic: the one group a weapon comes home too. The sets and the modes
    // an Enhanced flight left on the Mech, which Classic never reads, stay.
    let (mut classic, store) = found("classic", Ruleset::CLASSIC);
    let mine = classic
        .career
        .as_ref()
        .unwrap()
        .player()
        .unwrap()
        .assigned_mech
        .unwrap();
    let mech = &mut classic.career.as_mut().unwrap().hangar[0];
    assert_eq!(mech.identity, Some(mine));
    let shared = mech.config.weapons[1].equipment_code;
    mech.weapon_sets.insert(shared, 0b101);
    mech.group_fire = [false, false, true, false, false];
    let left = (mech.weapon_sets.clone(), mech.group_fire);
    let groups = |mech: &mercs_sim::mech::MechState| -> Vec<u8> {
        mech.slots.iter().map(|s| s.mount.group).collect()
    };
    let mut kept = vec![0; mech.config.weapons.len()];
    for (hop, how) in ["won", "lost"].into_iter().enumerate() {
        let (mut client, flight) = launched(&mut classic);
        let runtime = &mut client.runtime;
        assert!(!runtime.group_keys.per_group(), "Classic's column");
        assert_eq!(
            groups(&runtime.pilots[0].mech),
            kept,
            "{how}: the last flight's groups fly"
        );
        assert!(runtime.pilots[0].chain_fire, "the original's start");
        // The key's own work (`Shift+4` on the selected weapon), which the
        // Mech takes once it is powered up.
        runtime.pilots[0].mech.assign_weapon_group(Some(hop), 3);
        kept[hop] = 3;
        assert_eq!(groups(&runtime.pilots[0].mech), kept, "{how}: the press");
        let result = scene_result(&resources, &flight.launch.scene, how == "won");
        let returned = returned_from(&client, &flight, result, flight.launch.ruleset);
        drop(client);
        assert!(matches!(
            classic.mission_returned(returned),
            Effect::Saved(_)
        ));
        classic = reload(&store, AUTOSAVE);
        let mech = of(&classic, mine);
        let home: Vec<u8> = mech
            .config
            .weapons
            .iter()
            .map(|w| w.constructor_selector() as u8)
            .collect();
        assert_eq!(home, kept, "{how}: kept with the Mech, and saved");
        assert_eq!(
            (&mech.weapon_sets, mech.group_fire),
            (&left.0, left.1),
            "{how}"
        );
        classic.continue_from_debrief(&source);
        finish_cinematics(&mut classic);
        while classic.screen == Screen::Salvage {
            classic.accept_salvage_leaving_the_rest();
            classic.continue_from_debrief(&source);
            finish_cinematics(&mut classic);
        }
    }
}

/// **A wreck the flight ties to a company Mech carries that Mech's
/// identity** (ADR 0290), by the seat the launch put it in, as the return
/// reports its damage: the player's, and each lance mate's by its formation
/// slot, so two Mechs of one model are told apart. An enemy's carries none,
/// and nor does an ally of a scene that authors its own player, whose slots
/// are not the career's lance.
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_company_wreck_carries_the_identity_of_the_mech_it_was() {
    use mercs_campaign::progression::ResourceSource;
    let source = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let slot = |identity: i32| mercs_campaign::career::LanceSlot {
        mech: mercs_campaign::career::Mech {
            identity: Some(identity),
            chassis_key: "tbr".into(),
            designation: "tbr00std".into(),
            era_year: 3050,
            technology_base: 0,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: source.mek("tbr00std").unwrap(),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        },
        person: None,
        person_name: "Test pilot".into(),
        attributes: [0; 8],
        livery: None,
    };
    let flown = |scene: &str| {
        let launch = Launch {
            generated: None,
            crest: None,
            scene: scene.into(),
            player: slot(10),
            lance: vec![slot(11), slot(12), slot(13)],
            aerotech: None,
            star_index: 0,
            ruleset: mercs_campaign::ruleset::Ruleset::ENHANCED,
        };
        let sound = crate::audio::SoundHost::null(&bytes);
        let Some(MissionBuild {
            mut client,
            closure,
            ..
        }) = build_mission(&bytes, &path, &[], None, Some(&launch), sound)
        else {
            panic!("{scene}: the mission should build");
        };
        let flight = Flight {
            launch,
            career_flies: career_lance_reaches(&closure),
            abandoned: false,
            flies_again: false,
            over_since: None,
        };
        // The player's Mech, the first two of the player group's slots and
        // an opposing Mech the player killed, all destroyed.
        let runtime = &mut client.runtime;
        let wreck = |mech: &mut mercs_sim::mech::MechState| {
            mech.sections[2] = mercs_sim::damage::SectionDurability {
                front_armor: 0.0,
                rear_armor: 0.0,
                internal: 0.0,
            };
            mech.sections_at_death = Some(mech.sections);
            mech.destroyed = true;
        };
        if flight.career_flies {
            wreck(&mut runtime.pilots[0].mech);
        }
        let mates = lance_actors(runtime);
        let mut lost = Vec::new();
        for &(index, seat) in mates.iter().take(2) {
            wreck(&mut runtime.ai[index].mech);
            lost.push(seat);
        }
        let (_, _, killed) = script_outcome(
            &mut client,
            Script {
                kill_for_salvage: true,
                ..Script::default()
            },
            &mut Account::default(),
        );
        let records = mission_recovery(&client, &flight);
        (flight.career_flies, lost, killed, records)
    };

    let (flies, lost, killed, records) = flown("wou1scn1");
    assert!(
        flies && killed && lost.len() == 2,
        "{flies} {killed} {lost:?}"
    );
    assert_eq!(records.len(), 4, "the player, two lance mates, the enemy");
    assert_eq!(records[0].company, Some(10), "the player's comes first");
    let mut tied: Vec<_> = records.iter().filter_map(|r| r.company).collect();
    tied.sort_unstable();
    let mut expected: Vec<i32> = lost.iter().map(|&seat| 11 + seat as i32).collect();
    expected.push(10);
    expected.sort_unstable();
    assert_eq!(tied, expected, "each lance mate's by its own seat");
    assert_eq!(
        records.iter().filter(|r| r.company.is_none()).count(),
        1,
        "the enemy's carries none"
    );
    assert!(
        records.iter().all(|r| r.name.is_none()),
        "named at the settlement"
    );

    // The four scenes that author their own player: the player group's
    // slots are the scene's allies.
    let mut allies = 0;
    for scene in ["mcc4scn1", "out3scn1", "sig2scn1", "sig4scn1"] {
        let (flies, _, _, records) = flown(scene);
        assert!(!flies, "{scene}");
        allies += records.len();
        assert!(
            records.iter().all(|r| r.company.is_none()),
            "{scene}: a scene's own allies are not the career's lance"
        );
    }
    println!("own-roster scenes: {allies} wrecks, none tied");
}

/// **A hired aerotech, from the hiring to the debrief** (`RULE` 149): the
/// archive's own pilot flies the company's first mission in the client's own
/// build of it, a flight at the rule before leaves him behind and loses
/// nobody, and the return the client makes settles him: home, he flies again
/// after a save and a reload; shot down, he is gone from the company and the
/// save. Under Enhanced, and under Classic (`RULE` 150).
#[test]
#[ignore = "needs original MW2.PRJ and sibling MW2SHELL.DLL"]
fn a_hired_aerotech_flies_comes_home_and_is_lost() {
    for preset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
        a_hired_aerotech_s_career(preset);
    }
}

fn a_hired_aerotech_s_career(preset: Ruleset) {
    use mercs_campaign::hired_aerotech::FORMATION_SLOT;
    use mercs_campaign::progression::ResourceSource;
    let source = archive();
    let path = std::env::var("MERCS_PRJ").unwrap();
    let bytes = source.bytes().to_vec();
    let resources = assembly::bwd_resources(&bytes);
    let store = store("aerotech");
    let mut shell = Shell::new(store.clone());
    shell.new_career();
    shell.form.unit_name = "Roughriders".into();
    shell.form.player_name = "Kell".into();
    shell.ruleset = preset;
    assert!(matches!(shell.found_company(&source), Effect::Saved(_)));
    finish_cinematics(&mut shell);
    shell.ruleset = preset;
    let career = shell.career.as_mut().unwrap();
    career.balance = 50_000_000;
    let pilot = source.person("aerotec5").expect("the archive's pilot");
    let identity = career.allocate_identity();
    career.support.push(mercs_campaign::career::Support {
        resource: Some("aerotec5".into()),
        name: pilot.name.clone(),
        identity: Some(identity),
        salary: pilot.salary,
        selected: true,
        attributes: pilot.attributes,
        text: pilot.text_a,
        chassis_key: pilot.text_b,
        removal: false,
        biography: pilot.biography,
    });
    let build = |launch: &Launch| {
        let sound = crate::audio::SoundHost::null(&bytes);
        let Some(MissionBuild {
            client, closure, ..
        }) = build_mission(&bytes, &path, &[], None, Some(launch), sound)
        else {
            panic!("{}: the mission should build", launch.scene);
        };
        let flight = Flight {
            launch: launch.clone(),
            career_flies: career_lance_reaches(&closure),
            abandoned: false,
            flies_again: false,
            over_since: None,
        };
        (client, flight)
    };
    let fighter = |client: &crate::Client| {
        let runtime = &client.runtime;
        runtime
            .ai
            .iter()
            .position(|a| a.group == runtime.pilots[0].group && a.formation_slot == FORMATION_SLOT)
    };
    for (down, aborted) in [(false, false), (false, true), (true, false)] {
        next_briefing(&mut shell, &source);
        let Effect::Launch(launch) = shell.launch_from(&source) else {
            panic!("a launch: {:?}", shell.take_notice());
        };
        println!(
            "{}: {} beside {}",
            launch.scene,
            pilot.name,
            launch.lance.len()
        );
        assert_eq!(launch.aerotech.as_ref().unwrap().person, Some(identity));
        assert!(
            launch
                .lance
                .iter()
                .all(|seat| seat.person != Some(identity))
        );

        assert_eq!(launch.ruleset.rules, preset.rules);
        let mut before = preset;
        before.rules.hired_fighter = mercs_campaign::ruleset::HiredFighter::Absent;
        pin_ruleset(Some(before));
        let (without, flight) = build(&launch);
        pin_ruleset(None);
        assert_eq!(fighter(&without), None);
        assert_eq!(aerotech_lost(&without.runtime, &flight), None);

        // The attempt before a restart settles nothing: shot down in it, he
        // flies the one that counts.
        let (mut first, _) = build(&launch);
        let slot = fighter(&first).expect("he flies");
        first.runtime.ai[slot].mech.sections[0].internal = 0.0;
        first.runtime.step(&mercs_sim::mech::MechInput::default());
        assert!(first.runtime.ai[slot].mech.destroyed);

        let (mut client, mut flight) = build(&launch);
        flight.abandoned = aborted;
        assert_eq!(aerotech_lost(&client.runtime, &flight), None);
        let slot = fighter(&client).expect("he flies");
        let index = client.runtime.ai[slot].actor_index;
        assert_eq!(client.actor_chassis[index], "stingray");
        assert_eq!(client.actor_labels[index], "Stingray");
        for _ in 0..181 {
            client.runtime.step(&mercs_sim::mech::MechInput::default());
        }
        if down {
            let mech = &mut client.runtime.ai[slot].mech;
            let head = &mut mech.sections[0];
            (head.internal, head.front_armor, head.rear_armor) = (0.0, 0.0, 0.0);
            client.runtime.step(&mercs_sim::mech::MechInput::default());
        }
        let result = scene_result(&resources, &flight.launch.scene, !aborted);
        let returned = returned_from(&client, &flight, result, flight.launch.ruleset);
        assert_eq!(returned.aerotech_lost, down.then_some(identity));
        assert!(returned.damage.iter().all(|d| d.identity != identity));
        assert!(matches!(shell.mission_returned(returned), Effect::Saved(_)));
        let record = shell.debrief.as_ref().unwrap();
        assert_eq!(record.aerotech_lost, down.then(|| pilot.name.clone()));
        let periods = shell.contract.as_ref().unwrap().expense_period_multiplier;
        assert_eq!(record.expense_breakdown.support, pilot.salary * periods);
        shell = reload(&store, AUTOSAVE);
        assert_eq!(shell.ruleset.rules, preset.rules, "the save's own rules");
        let support = &shell.career.as_ref().unwrap().support;
        assert_eq!(support.len(), usize::from(!down));
        if !down {
            shell.continue_from_debrief(&source);
            finish_cinematics(&mut shell);
            while shell.screen == Screen::Salvage {
                shell.accept_salvage_leaving_the_rest();
                shell.continue_from_debrief(&source);
                finish_cinematics(&mut shell);
            }
        }
    }
    let _ = std::fs::remove_dir_all(store.root());
}
