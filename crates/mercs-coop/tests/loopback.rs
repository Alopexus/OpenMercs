//! **A co-op mission on the loopback** (ADR 0222, steps C8 and C9): a
//! career founded on the archive, two headless players admitted into it,
//! one refitting their Mech and one asking for another, a contract launched
//! with both in the lance and the commander's own client a bot beside them;
//! in the mission one player's Mech is struck in the head and the other's in
//! the centre torso; the mission settled: the first Mech home with its head
//! at zero, the second lost, both players kept, the debrief told to both.
//! Needs the archive (`MERCS_PRJ`); a server suite: run it alone.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_campaign::career::{Mech, Mode};
use mercs_campaign::coop::{self as rules, Allowance, LabEdit};
use mercs_campaign::lab::ArmourSide;
use mercs_campaign::ruleset::Preset;
use mercs_coop::lobby::{CoopDebrief, CoopLobby, LobbyConfig};
use mercs_coop::player::{self, PlayerConfig, PlayerReport};
use mercs_net::coop::MechHome;
use mercs_net::identity::Identity;
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_server::bot::{self, BotConfig};
use mercs_shell::saves::SaveStore;
use mercs_shell::{Archive, Effect, Screen, Shell, Tab};

const SCRATCH: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/coop-loopback");

fn archive_bytes() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(SCRATCH).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    dir
}

fn key_file(dir: &Path, name: &str) -> (PathBuf, [u8; 32]) {
    let path = dir.join(format!("{name}.key"));
    let key = Identity::load_or_create(&path)
        .expect("an identity")
        .public_key();
    (path, key)
}

/// A Mech of the archive's own configuration put in the bay.
fn bay_mech(shell: &mut Shell, bytes: &[u8], configuration: &str) -> i32 {
    let career = shell.career.as_mut().expect("a career");
    let config = mercs_assets::mission_runtime::authored_config(bytes, configuration)
        .expect("the configuration is in the archive");
    let identity = career.allocate_identity();
    career.hangar.push(Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity: Some(identity),
        chassis_key: configuration[..3].to_owned(),
        designation: configuration.to_owned(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: None,
        pending_change: false,
        lab_committed: false,
        config,
    });
    identity
}

/// A Commander-mode career at the starport, the first story contract
/// offered.
fn career(source: &Archive, store: SaveStore) -> Shell {
    let mut shell = Shell::new(store);
    shell.new_career();
    shell.form.unit_name = "Co-op Company".into();
    shell.form.player_name = "Commander".into();
    shell.form.mode = Mode::MercenaryCommander;
    shell.form.preset = Preset::Enhanced;
    assert!(matches!(shell.found_company(source), Effect::Saved(_)));
    shell.finish_cinematic();
    assert_eq!(shell.screen, Screen::Bridge);
    shell
}

/// The story contract taken to its briefing, departed from the starport.
fn to_briefing(shell: &mut Shell, source: &Archive) {
    shell.select_tab(Tab::Contracts);
    let mercs_shell::View::Contracts(board) = shell.view(source) else {
        panic!("the contracts view");
    };
    let story = board
        .offers
        .iter()
        .position(|o| !o.random && o.launchable)
        .expect("a story contract");
    shell.select_offer(story);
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
    assert_eq!(shell.screen, Screen::Briefing, "{:?}", shell.notice);
}

fn pump_until(
    lobby: &mut CoopLobby,
    shell: &mut Shell,
    seconds: u64,
    mut done: impl FnMut(&CoopLobby, &Shell) -> bool,
) -> bool {
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        lobby.pump(shell);
        if done(lobby, shell) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn two_players_fly_the_commanders_contract_and_come_home_by_the_engine_rule() {
    let bytes = Arc::new(archive_bytes());
    let source = Archive::open(bytes.to_vec()).expect("the archive indexes");
    let dir = scratch("two-players");
    let store = SaveStore::new(dir.join("saves"));
    let mut shell = career(&source, store.clone());
    let catapult = bay_mech(&mut shell, &bytes, "cat00std");
    let atlas = bay_mech(&mut shell, &bytes, "atl00std");
    let thunderbolt = bay_mech(&mut shell, &bytes, "tbr00std");

    let (commander_file, commander) = key_file(&dir, "commander");
    let (natasha_file, natasha) = key_file(&dir, "natasha");
    let (kurt_file, kurt) = key_file(&dir, "kurt");
    let terms = HandshakeTerms {
        build: mercs_server::host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(&bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let loopback = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut lobby = CoopLobby::start(LobbyConfig {
        bind: loopback,
        match_bind: loopback,
        terms: terms.clone(),
        password: None,
        commander,
        auto_admit: false,
        archive: bytes.clone(),
        transport: TransportOptions::default(),
        log: true,
        // Natasha (pilot 1) struck through her head, Kurt (pilot 2) through
        // his centre torso, well past each section.
        strikes: vec![
            (1, Duration::from_secs(12), 0, Some(500.0)),
            (2, Duration::from_secs(13), 2, Some(500.0)),
        ],
        end_after: Some(Duration::from_secs(22)),
        enemies_fall: None,
    })
    .expect("the lobby starts");

    let player = |name: &str, file: &PathBuf| PlayerConfig {
        lobby: lobby.local_addr(),
        fingerprint: Some(lobby.fingerprint()),
        name: name.to_owned(),
        identity: file.clone(),
        prj_hash: terms.prj_hash,
        build: terms.build.clone(),
        password: None,
        archive: bytes.clone(),
        flight: None,
        seconds: 40.0,
        refit: Vec::new(),
        ask_for: None,
        missions: 1,
        patience: Duration::from_secs(150),
        log: true,
    };
    // Natasha strips two points of armour off her left torso; Kurt asks for
    // the Atlas.
    let mut n = player("Natasha", &natasha_file);
    n.refit = [-1, -1]
        .map(|delta| {
            mercs_coop::edits::to_wire(LabEdit::Armour {
                section: 1,
                side: ArmourSide::Front,
                delta,
            })
        })
        .to_vec();
    let mut k = player("Kurt", &kurt_file);
    k.ask_for = Some(atlas);
    let natasha_plays = std::thread::spawn(move || player::run(&n).expect("Natasha plays"));
    let kurt_plays = std::thread::spawn(move || player::run(&k).expect("Kurt plays"));

    // The commander admits them as they arrive, with allowances.
    assert!(
        pump_until(&mut lobby, &mut shell, 30, |l, _| l.admissions().count()
            == 2),
        "both players wait to be admitted"
    );
    let page = lobby.page(&shell);
    assert_eq!(page.waiting.len(), 2, "the page lists both waiting");
    assert!(
        page.lance.iter().all(|r| r.key.is_none()),
        "nobody admitted yet"
    );
    for key in [natasha, kurt] {
        assert!(lobby.admit(&mut shell, &key));
        // The page's + steps, from nothing to unlimited.
        let mut allowance = Allowance::Limit(0);
        while allowance != Allowance::Unlimited {
            allowance = mercs_coop::page::step_allowance(allowance, true);
            assert!(lobby.set_allowance(&mut shell, &key, allowance));
        }
    }
    let page = lobby.page(&shell);
    assert!(page.waiting.is_empty());
    for key in [natasha, kurt] {
        let row = page.lance.iter().find(|r| r.key == Some(key));
        let row = row.expect("each player in the page's lance");
        assert_eq!(row.allowance, Some(Allowance::Unlimited));
        assert!(row.row.player && row.row.connected);
    }
    assert!(
        page.lance.iter().any(|r| r.row.commander),
        "the commander's row"
    );
    lobby.say(&shell, "  form on me  ");
    assert!(lobby.assign(&mut shell, &natasha, catapult));
    assert!(lobby.assign(&mut shell, &kurt, thunderbolt));
    let before = shell.career.as_ref().unwrap().clone();
    // Natasha's refit, judged on the commander's career; Kurt's request.
    assert!(
        pump_until(&mut lobby, &mut shell, 30, |l, s| {
            let career = s.career.as_ref().unwrap();
            let refitted = career
                .hangar
                .iter()
                .find(|m| m.identity == Some(catapult))
                .is_some_and(|m| m.lab_committed);
            refitted && !l.requests().is_empty()
        }),
        "the refit committed and the request arrived"
    );
    let refitted = shell.career.as_ref().unwrap();
    assert!(refitted.balance < before.balance, "the company paid");
    let cat = refitted
        .hangar
        .iter()
        .find(|m| m.identity == Some(catapult))
        .unwrap();
    let was = before
        .hangar
        .iter()
        .find(|m| m.identity == Some(catapult))
        .unwrap();
    assert_eq!(cat.config.pieces[1].armor, was.config.pieces[1].armor - 2);
    assert_eq!(lobby.requests()[0].mech, atlas);
    let page = lobby.page(&shell);
    assert_eq!(page.requests.len(), 1);
    assert_eq!(page.requests[0].name, "Kurt");
    assert_eq!(page.requests[0].mech, atlas);
    assert!(!page.requests[0].designation.is_empty(), "the Atlas named");
    assert!(
        lobby.assign(&mut shell, &kurt, atlas),
        "the commander grants it"
    );
    // The company as the grant published it: Kurt's lab opens from this.
    let granted = shell.career.as_ref().unwrap().clone();
    // A Mech changed under a ready player makes them not ready (the owner's
    // flight, 2026-11-29).
    let kurts_row = lobby
        .page(&shell)
        .lance
        .into_iter()
        .find(|r| r.key == Some(kurt));
    assert!(
        kurts_row.is_some_and(|r| !r.row.ready),
        "Kurt, ready before, is not ready once his Mech is changed"
    );
    assert_eq!(
        rules::mech_of(shell.career.as_ref().unwrap(), &kurt),
        Some(atlas)
    );

    // The contract, and the launch.
    to_briefing(&mut shell, &source);
    lobby.pump(&mut shell);
    let (match_addr, match_fp) = {
        let mission = lobby.launch(&mut shell).expect("the co-op launch");
        assert_eq!(mission.seating().pilots.len(), 2, "both players seated");
        (mission.local_addr(), mission.fingerprint())
    };
    // The commander's own client, a bot in pilot 0's seat.
    let mut c = BotConfig::new(match_addr, "Commander", terms.prj_hash);
    c.fingerprint = Some(match_fp);
    c.identity = Some(commander_file.clone());
    c.predict = Some(bytes.clone());
    c.seconds = 40.0;
    let commander_flies = std::thread::spawn(move || bot::run(&c).expect("the commander flies"));
    assert!(
        pump_until(&mut lobby, &mut shell, 90, |l, _| l.mission_over()),
        "the mission ends"
    );
    let debrief = lobby
        .settle(&mut shell)
        .expect("the mission settles")
        .expect("a debrief");
    println!("debrief {debrief:?}");
    let commander_report = commander_flies.join().expect("the commander's thread");
    assert_eq!(commander_report.welcome.as_ref().map(|w| w.slot), Some(0));
    // Keep pumping until both players have their debrief and leave.
    let _ = pump_until(&mut lobby, &mut shell, 10, |l, _| l.connected().is_empty());
    let natasha_report: PlayerReport = natasha_plays.join().expect("Natasha's thread");
    let kurt_report: PlayerReport = kurt_plays.join().expect("Kurt's thread");

    // **A player granted another Mech is sent that Mech as it stands and the
    // company's inventory** (the owner's question, 2026-12-17: does he "see
    // the current loadout of the selected mech if they open it in the
    // mechlab (along with the available parts in the host's company)"): the
    // two records his client builds the lab from are the Atlas's own and the
    // commander's stores at the grant, after the Thunderbolt's.
    let heard: Vec<_> = kurt_report
        .own_mechs
        .iter()
        .map(|(mech, inventory)| {
            mercs_campaign::save::decode_coop_mech(mech, inventory).expect("a record he was sent")
        })
        .collect();
    let atlas_then = granted
        .hangar
        .iter()
        .find(|m| m.identity == Some(atlas))
        .expect("the Atlas in the bay at the grant");
    let sent = mercs_campaign::save::encode_coop_mech(atlas_then, &granted.inventory);
    let at = kurt_report.own_mechs.iter().position(|pair| *pair == sent);
    let at = at.unwrap_or_else(|| {
        panic!(
            "Kurt was sent the Atlas's record and the company's inventory as they stood at the grant; he heard {:?}",
            heard.iter().map(|(m, i)| (m.identity, i.len())).collect::<Vec<_>>()
        )
    });
    assert_eq!(heard[at].0.identity, Some(atlas));
    assert_eq!(
        heard[at].0.config, atlas_then.config,
        "its loadout as it stood"
    );
    assert_eq!(
        heard[at].1.len(),
        granted.inventory.len(),
        "every part in the stores"
    );
    assert!(
        heard[..at]
            .iter()
            .any(|(m, _)| m.identity == Some(thunderbolt)),
        "the Thunderbolt's record before it"
    );

    // The engine rule: Natasha's Mech home with its head at zero, Kurt's lost.
    let career = shell.career.as_ref().unwrap();
    let home = career.hangar.iter().find(|m| m.identity == Some(catapult));
    let home = home.expect("Natasha's Catapult comes home");
    assert!(rules::section_zeroed(&home.config, 0), "its head at zero");
    assert!(
        career.hangar.iter().all(|m| m.identity != Some(atlas)),
        "Kurt's Atlas is lost"
    );
    for key in [natasha, kurt] {
        assert!(rules::crew_of(career, &key).is_some(), "the player is kept");
        assert_eq!(career.coop.by_key(&key).unwrap().missions, 1);
    }
    let line = |name: &str| debrief.lines.iter().find(|l| l.name == name).unwrap().mech;
    assert_eq!(line("Natasha"), MechHome::Destroyed);
    assert_eq!(line("Kurt"), MechHome::Lost);
    for (who, report) in [("Natasha", &natasha_report), ("Kurt", &kurt_report)] {
        assert_eq!(report.flights.len(), 1, "{who} flew the mission");
        assert_eq!(report.debriefs.len(), 1, "{who} was told the debrief");
        assert_eq!(
            report.debriefs[0].1, debrief.lines,
            "{who}'s debrief is the commander's"
        );
    }
    assert!(natasha_report.refits.first().is_some_and(Result::is_ok));
    // The commander's line reached both, under his name, and his page kept it.
    let commander_name = career
        .crew
        .iter()
        .find(|p| p.is_player)
        .unwrap()
        .name
        .clone();
    let said = (commander_name, "form on me".to_owned());
    for (who, report) in [("Natasha", &natasha_report), ("Kurt", &kurt_report)] {
        assert!(report.chat.contains(&said), "{who} heard the commander");
    }
    assert!(lobby.chat().contains(&said));
    // The autosave holds the settled career.
    let saved = store
        .load(mercs_shell::saves::AUTOSAVE)
        .expect("the autosave");
    assert_eq!(&saved.career, career);
}

/// **A player the commander gave no Mech flies the loan** (ADR 0332), on
/// the loopback: two players join a company whose one Mech is the
/// commander's, and each is shown the Savannah Master at once. With a Mech
/// bought for the bay and not yet given, both still fly it, and the
/// commander is told one stands free. Natasha gets it, Kurt flies the loan and is struck through the centre
/// torso. The company settles without a line about it: the same bay, no
/// wreck, no name in the save; Kurt keeps his place and his record.
/// **The lobby's contract is the one departed on**, after a save and a load
/// too: the board's pick is not asked for again.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_loaded_commanders_lobby_names_the_contract_he_departed_on() {
    let bytes = Arc::new(archive_bytes());
    let source = Archive::open(bytes.to_vec()).expect("the archive indexes");
    let dir = scratch("loaded-contract");
    let store = SaveStore::new(dir.join("saves"));
    let mut shell = career(&source, store.clone());
    to_briefing(&mut shell, &source);
    shell.stand_down();
    shell.set_slot_name("aboard");
    assert!(matches!(shell.save_here(), Effect::Saved(_)));
    let (_, commander) = key_file(&dir, "commander");
    let loopback = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut lobby = CoopLobby::start(LobbyConfig {
        bind: loopback,
        match_bind: loopback,
        terms: HandshakeTerms {
            build: mercs_server::host::BUILD.to_owned(),
            prj_hash: mercs_server::archive_hash(&bytes),
            mwm_hash: [0; 32],
            packages: Vec::new(),
        },
        password: None,
        commander,
        auto_admit: false,
        archive: bytes.clone(),
        transport: TransportOptions::default(),
        log: true,
        strikes: Vec::new(),
        end_after: None,
        enemies_fall: None,
    })
    .expect("the lobby starts");
    lobby.pump(&mut shell);
    let before = lobby.page(&shell).contract;
    let mut loaded = Shell::new(store.clone());
    loaded.open_saves();
    let slots = store.slots();
    loaded.select_slot(slots.iter().position(|s| s.slot == "aboard").unwrap());
    assert!(matches!(loaded.load_selected(), Effect::Loaded(_)));
    lobby.pump(&mut loaded);
    assert!(loaded.deployed() && !loaded.contract_to_choose());
    assert_eq!(lobby.page(&loaded).contract, before);
    assert!(before.is_some());
    loaded.accept_offer(&source);
    assert_eq!(loaded.screen, Screen::Briefing, "{:?}", loaded.notice);
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_player_without_a_mech_is_lent_one_for_the_mission() {
    let bytes = Arc::new(archive_bytes());
    let source = Archive::open(bytes.to_vec()).expect("the archive indexes");
    let dir = scratch("loan");
    let store = SaveStore::new(dir.join("saves"));
    let mut shell = career(&source, store.clone());
    let (commander_file, commander) = key_file(&dir, "commander");
    let (natasha_file, natasha) = key_file(&dir, "natasha");
    let (kurt_file, kurt) = key_file(&dir, "kurt");
    let terms = HandshakeTerms {
        build: mercs_server::host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(&bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let loopback = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut lobby = CoopLobby::start(LobbyConfig {
        bind: loopback,
        match_bind: loopback,
        terms: terms.clone(),
        password: None,
        commander,
        auto_admit: true,
        archive: bytes.clone(),
        transport: TransportOptions::default(),
        log: true,
        strikes: vec![(2, Duration::from_secs(12), 2, Some(500.0))],
        end_after: Some(Duration::from_secs(18)),
        enemies_fall: None,
    })
    .expect("the lobby starts");
    let (at, fingerprint) = (lobby.local_addr(), lobby.fingerprint());
    let player = |name: &str, file: &PathBuf| PlayerConfig {
        lobby: at,
        fingerprint: Some(fingerprint),
        name: name.to_owned(),
        identity: file.clone(),
        prj_hash: terms.prj_hash,
        build: terms.build.clone(),
        password: None,
        archive: bytes.clone(),
        flight: None,
        seconds: 40.0,
        refit: Vec::new(),
        ask_for: None,
        missions: 1,
        patience: Duration::from_secs(150),
        log: true,
    };
    // One after the other, so that the roster's order is known.
    let mut players = Vec::new();
    for (count, (name, file)) in [("Natasha", &natasha_file), ("Kurt", &kurt_file)]
        .into_iter()
        .enumerate()
    {
        let config = player(name, file);
        players.push(std::thread::spawn(move || player::run(&config)));
        assert!(pump_until(&mut lobby, &mut shell, 30, |l, _| {
            l.connected().len() == count + 1
        }));
    }
    let shown = |lobby: &CoopLobby, shell: &Shell, key| {
        let page = lobby.page(shell);
        let row = page.lance.iter().find(|r| r.key == Some(key)).unwrap();
        (mercs_coop::page::mech_words(&row.row), row.note)
    };
    use mercs_coop::page::{FREE_MECH_NOTE, LOAN_NOTE};
    let lent = ("Savannah Master (on loan)".to_owned(), Some(LOAN_NOTE));
    assert_eq!(shown(&lobby, &shell, natasha), lent);
    assert_eq!(shown(&lobby, &shell, kurt), lent);
    // A Mech in the bay is the commander's to give, and leaves nobody behind
    // while he has not.
    let catapult = bay_mech(&mut shell, &bytes, "cat00std");
    lobby.pump(&mut shell);
    for key in [natasha, kurt] {
        assert_eq!(
            shown(&lobby, &shell, key),
            (lent.0.clone(), Some(FREE_MECH_NOTE))
        );
    }
    assert!(lobby.assign(&mut shell, &natasha, catapult));
    assert_eq!(shown(&lobby, &shell, natasha).1, None);
    assert_eq!(shown(&lobby, &shell, kurt), lent);

    to_briefing(&mut shell, &source);
    lobby.pump(&mut shell);
    let bay = |shell: &Shell| -> Vec<_> {
        let career = shell.career.as_ref().unwrap();
        career.hangar.iter().map(|m| m.identity).collect()
    };
    let before = bay(&shell);
    let (match_addr, match_fp) = {
        let mission = lobby.launch(&mut shell).expect("the co-op launch");
        assert_eq!(mission.seating().pilots, [(1, 0), (2, 1)]);
        assert!(rules::is_loan(&mission.launch().lance[1].mech));
        (mission.local_addr(), mission.fingerprint())
    };
    let mut c = BotConfig::new(match_addr, "Commander", terms.prj_hash);
    c.fingerprint = Some(match_fp);
    c.identity = Some(commander_file.clone());
    c.predict = Some(bytes.clone());
    c.seconds = 40.0;
    let commander_flies = std::thread::spawn(move || bot::run(&c).expect("the commander flies"));
    assert!(
        pump_until(&mut lobby, &mut shell, 90, |l, _| l.mission_over()),
        "the mission ends"
    );
    let debrief = lobby
        .settle(&mut shell)
        .expect("the mission settles")
        .expect("a debrief");
    println!("debrief {debrief:?}");
    commander_flies.join().expect("the commander's thread");
    let _ = pump_until(&mut lobby, &mut shell, 10, |l, _| l.connected().is_empty());
    let reports: Vec<PlayerReport> = players
        .into_iter()
        .map(|p| p.join().unwrap().expect("the player plays"))
        .collect();

    let line = |name: &str| debrief.lines.iter().find(|l| l.name == name).unwrap().mech;
    assert_eq!(line("Natasha"), MechHome::Whole);
    assert_eq!(line("Kurt"), MechHome::Loan);
    let career = shell.career.as_ref().unwrap();
    assert_eq!(bay(&shell), before, "the bay is as it was");
    assert!(
        career
            .pending_salvage
            .iter()
            .all(|w| !w.chassis.to_ascii_lowercase().starts_with("sva")),
        "no wreck of it: {:?}",
        career.pending_salvage
    );
    let told = shell.debrief.as_ref().unwrap();
    assert!(told.mechs_lost.is_empty(), "{:?}", told.mechs_lost);
    assert!(told.crew_lost.is_empty(), "{:?}", told.crew_lost);
    assert!(rules::crew_of(career, &kurt).is_some());
    assert_eq!(rules::mech_of(career, &kurt), None);
    assert_eq!(career.coop.by_key(&kurt).unwrap().missions, 1);
    let kurts = &reports[1];
    assert_eq!(kurts.flights.len(), 1, "Kurt flew the mission");
    assert_eq!(kurts.debriefs[0].1, debrief.lines);
    assert!(kurts.own_mechs.is_empty(), "nothing for him to refit");
    // His copy steps his craft as the host does, up to the strike.
    let predicted = kurts.flights[0].prediction.as_ref().expect("predicted");
    let before = predicted.corrections.iter().filter(|c| c.at < 11.0).count();
    println!("Kurt's prediction: {:?}, {before} before", predicted.stats);
    assert!(before <= 2, "his copy is the host's mission: {before}");
    let row = kurts.last_state.as_ref().unwrap();
    let row = row.roster.iter().find(|r| r.name == "Kurt").unwrap();
    assert!(
        row.loan,
        "the next mission has none for him either: {row:?}"
    );
    let saved = store
        .load(mercs_shell::saves::AUTOSAVE)
        .expect("the autosave");
    assert_eq!(&saved.career, career);
    for file in std::fs::read_dir(dir.join("saves")).unwrap() {
        let save = std::fs::read(file.unwrap().path()).unwrap();
        let has = |words: &[u8]| save.windows(words.len()).any(|w| w == words);
        assert!(!has(b"sva00std") && !has(b"Savannah"), "no save names it");
    }
}

/// A company with one Catapult free, both friends in its lobby and the
/// story's last battle open: a contract whose failure ends the career, won
/// by felling every enemy Mech.
struct LastBattle {
    shell: Shell,
    store: SaveStore,
    lobby: CoopLobby,
    commander_file: PathBuf,
    terms: HandshakeTerms,
    bytes: Arc<Vec<u8>>,
    natasha: rules::PlayerKey,
    kurt: rules::PlayerKey,
    players: Vec<std::thread::JoinHandle<std::io::Result<PlayerReport>>>,
}

impl LastBattle {
    fn new(
        name: &str,
        strikes: Vec<(usize, Duration, usize, Option<f32>)>,
        enemies_fall: Option<Duration>,
    ) -> Self {
        let bytes = Arc::new(archive_bytes());
        let source = Archive::open(bytes.to_vec()).expect("the archive indexes");
        let dir = scratch(name);
        let store = SaveStore::new(dir.join("saves"));
        let mut shell = career(&source, store.clone());
        let catapult = bay_mech(&mut shell, &bytes, "cat00std");
        let (commander_file, commander) = key_file(&dir, "commander");
        let (natasha_file, natasha) = key_file(&dir, "natasha");
        let (kurt_file, kurt) = key_file(&dir, "kurt");
        let terms = HandshakeTerms {
            build: mercs_server::host::BUILD.to_owned(),
            prj_hash: mercs_server::archive_hash(&bytes),
            mwm_hash: [0; 32],
            packages: Vec::new(),
        };
        let loopback = SocketAddr::from(([127, 0, 0, 1], 0));
        let mut lobby = CoopLobby::start(LobbyConfig {
            bind: loopback,
            match_bind: loopback,
            terms: terms.clone(),
            password: None,
            commander,
            auto_admit: true,
            archive: bytes.clone(),
            transport: TransportOptions::default(),
            log: true,
            strikes,
            end_after: None,
            enemies_fall,
        })
        .expect("the lobby starts");
        let mut players = Vec::new();
        // Kurt leaves each flight by himself after a few seconds.
        for (count, (name, file, seconds)) in
            [("Natasha", &natasha_file, 60.0), ("Kurt", &kurt_file, 6.0)]
                .into_iter()
                .enumerate()
        {
            let config = PlayerConfig {
                lobby: lobby.local_addr(),
                fingerprint: Some(lobby.fingerprint()),
                name: name.to_owned(),
                identity: file.clone(),
                prj_hash: terms.prj_hash,
                build: terms.build.clone(),
                password: None,
                archive: bytes.clone(),
                flight: None,
                seconds,
                refit: Vec::new(),
                ask_for: None,
                missions: 1,
                patience: Duration::from_secs(200),
                log: true,
            };
            players.push(std::thread::spawn(move || player::run(&config)));
            assert!(pump_until(&mut lobby, &mut shell, 30, |l, _| {
                l.connected().len() == count + 1
            }));
        }
        assert!(lobby.assign(&mut shell, &natasha, catapult));
        let last = mercs_campaign::progression::load_definition("lut4cam1", &source)
            .expect("the story's last battle");
        let career = shell.career.as_mut().unwrap();
        career.deployment.depart(last.definition.clone()).unwrap();
        shell.contract = Some(last);
        lobby.pump(&mut shell);
        Self {
            shell,
            store,
            lobby,
            commander_file,
            terms,
            bytes,
            natasha,
            kurt,
            players,
        }
    }

    /// Launch, the commander flying for `seconds` and then leaving; the
    /// mission settled as his client settles it.
    fn fly(&mut self, seconds: f64) -> Option<CoopDebrief> {
        let (at, fingerprint) = {
            let mission = self.lobby.launch(&mut self.shell).expect("the launch");
            assert_eq!(mission.seating().pilots, [(1, 0), (2, 1)]);
            assert!(mission.flies_again());
            assert!(rules::is_loan(&mission.launch().lance[1].mech), "lent");
            (mission.local_addr(), mission.fingerprint())
        };
        let mut c = BotConfig::new(at, "Commander", self.terms.prj_hash);
        c.fingerprint = Some(fingerprint);
        c.identity = Some(self.commander_file.clone());
        c.predict = Some(self.bytes.clone());
        c.seconds = seconds;
        let flies = std::thread::spawn(move || bot::run(&c).expect("the commander flies"));
        assert!(pump_until(&mut self.lobby, &mut self.shell, 120, |_, _| {
            flies.is_finished()
        }));
        flies.join().unwrap();
        if !self.lobby.mission_over() {
            self.lobby.end_mission();
        }
        assert!(pump_until(&mut self.lobby, &mut self.shell, 30, |l, _| {
            l.mission_over()
        }));
        self.lobby.settle(&mut self.shell).expect("it settles")
    }

    fn reports(self) -> Vec<PlayerReport> {
        let Self {
            mut shell,
            mut lobby,
            players,
            ..
        } = self;
        let _ = pump_until(&mut lobby, &mut shell, 20, |l, _| l.connected().is_empty());
        players
            .into_iter()
            .map(|p| p.join().unwrap().expect("the player plays"))
            .collect()
    }
}

/// **The commander calls his mission off, and all three fly it again** (ADR
/// 0327): after the abort the career, the contract and the autosave are what
/// they were before the launch, both friends are still in the lobby and were
/// told, and Kurt is lent his hovercraft again. Won, it pays once; and Kurt,
/// who leaves each flight by himself, ends nothing for the others.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_commanders_abort_goes_back_before_the_mission_for_everyone() {
    let mut battle = LastBattle::new("called-off", Vec::new(), Some(Duration::from_secs(25)));
    let before = battle.shell.career.clone().unwrap();
    let contract = battle.shell.contract.clone();
    assert_eq!(battle.fly(8.0), None, "called off");
    assert_eq!(battle.shell.career.as_ref(), Some(&before));
    assert_eq!(battle.shell.contract, contract);
    assert!(battle.shell.deployed() && battle.shell.debrief.is_none());
    let saved = battle.store.load(mercs_shell::saves::AUTOSAVE).unwrap();
    assert_eq!(saved.career, before);
    assert_eq!(battle.lobby.connected().len(), 2, "the lobby stays open");

    let debrief = battle.fly(60.0).expect("a debrief");
    assert!(debrief.success, "won: {debrief:?}");
    let career = battle.shell.career.as_ref().unwrap();
    let paid = &battle.shell.debrief.as_ref().unwrap().settlement;
    println!(
        "before {}, now {}, {paid:?}",
        before.balance, career.balance
    );
    let award = contract.unwrap().award_a;
    let gained = career.balance - before.balance;
    assert!(
        gained > award / 2 && gained < award * 2,
        "paid once: {gained}"
    );
    assert_eq!(career.records.missions_flown, 1);
    for key in [battle.natasha, battle.kurt] {
        assert_eq!(career.coop.by_key(&key).unwrap().missions, 1);
    }
    let saved = battle.store.load(mercs_shell::saves::AUTOSAVE).unwrap();
    assert_eq!(&saved.career, career);
    for report in battle.reports() {
        assert_eq!(report.called_off, 1, "told of the abort");
        assert_eq!(report.flights.len(), 2);
        assert_eq!(report.debriefs, [(true, debrief.lines.clone())]);
    }
}

/// **A mission lost with everyone down is a defeat**, not an abort: it ends
/// the career, on the ending that fits it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_last_battle_lost_with_everyone_down_ends_the_career() {
    let strikes = (0..3)
        .map(|p| (p, Duration::from_secs(20), 2, Some(500.0)))
        .collect();
    let mut battle = LastBattle::new("all-down", strikes, None);
    let debrief = battle.fly(60.0).expect("a debrief");
    assert!(!debrief.success);
    let source = Archive::open(battle.bytes.to_vec()).unwrap();
    battle.shell.continue_from_debrief(&source);
    assert_eq!(battle.shell.screen, Screen::Ending);
    assert_eq!(battle.shell.ending_film(), Some("mpoorw"));
    assert!(battle.shell.career.as_ref().unwrap().terminated);
    battle.reports();
}
