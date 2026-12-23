//! **A co-op mission's match host** (ADR 0222 §7 and §8, step C7), on the
//! loopback: the commander and a player in the lance, each seated by their
//! key in their own place, a stranger refused, a leaver's Mech standing to
//! the end, the mission ending when every pilot in play is down, and the
//! finished session given back. Needs the archive (`MERCS_PRJ`); run alone,
//! after the other suites (timing).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use mercs_campaign::career::{LanceSlot, Launch, Mech};
use mercs_campaign::ruleset::Ruleset;
use mercs_net::identity::Identity;
use mercs_net::msg::{HandshakeTerms, MatchEnd, PilotEnding, RefuseReason};
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::host::{self, CoopMatch, HostConfig};
use mercs_session::flight_record::{Flight, RecordedInput, SimInput};
use mercs_session::net_game::MatchSettings;

const SCENE: &str = "bet1scn1";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn slot(bytes: &[u8], identity: i32, configuration: &str, name: &str) -> LanceSlot {
    let config = mercs_assets::mission_runtime::authored_config(bytes, configuration)
        .expect("the configuration is in the archive");
    LanceSlot {
        mech: Mech {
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
            assigned_crew: Some(identity),
            pending_change: false,
            lab_committed: false,
            config,
        },
        person: Some(identity),
        person_name: name.to_owned(),
        attributes: [1, 500, 300, 400, 1, 0, 0, 0],
        livery: None,
    }
}

/// The commander in a Thunderbolt; Natasha flies the lance's first place, a
/// Catapult; the career's AI flies an Atlas.
/// With `people` flying these places (Kurt in the second), on `scene`.
fn settings_on(bytes: &[u8], scene: &str, people: Vec<usize>) -> MatchSettings {
    MatchSettings::new(Launch {
        generated: None,
        crest: None,
        scene: scene.to_owned(),
        player: slot(bytes, 0, "tbr00std", "Commander"),
        lance: vec![
            slot(bytes, 1, "cat00std", "Natasha"),
            slot(bytes, 2, "atl00std", "Hired"),
        ],
        aerotech: None,
        star_index: 0,
        ruleset: Ruleset::ENHANCED,
    })
    .with_coop_people(people)
}

/// An identity file of this test's own, made afresh: in a folder of the
/// call's own, since the tests run side by side in one process and two of
/// them name a "commander" and a "natasha" (one test rewrote the other's
/// files between starting its host and its pilots, who were then refused
/// as strangers; the archive suites' parallel run, 2026-11-30).
fn key_file(name: &str) -> (PathBuf, [u8; 32]) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mercs-coop-keys-{}-{call}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the keys' folder");
    let path = dir.join(format!("{name}.key"));
    let _ = std::fs::remove_file(&path);
    let key = Identity::load_or_create(&path)
        .expect("an identity")
        .public_key();
    (path, key)
}

fn host_coop(bytes: &[u8], keys: Vec<[u8; 32]>, end_after: Option<Duration>) -> host::HostHandle {
    host_coop_with(bytes, keys, vec![0], end_after).0
}

/// A pilot's actor and the people's formation slots (pilot, slot).
type Seats = (Vec<mercs_net::delta::ActorId>, Vec<(usize, i32)>);

/// [`host_coop`] with `people` in the lance, and each pilot's actor.
fn host_coop_with(
    bytes: &[u8],
    keys: Vec<[u8; 32]>,
    people: Vec<usize>,
    end_after: Option<Duration>,
) -> (host::HostHandle, Seats) {
    host_coop_on(bytes, SCENE, keys, people, end_after)
}

/// [`host_coop_with`] on `scene`.
fn host_coop_on(
    bytes: &[u8],
    scene: &str,
    keys: Vec<[u8; 32]>,
    people: Vec<usize>,
    end_after: Option<Duration>,
) -> (host::HostHandle, Seats) {
    let settings = settings_on(bytes, scene, people.clone());
    let (assembled, seating) =
        mercs_session::coop::assemble_coop(bytes, &settings, &settings.coop_people)
            .expect("the co-op mission assembles");
    assert_eq!(seating.pilots.len(), people.len());
    let view = mercs_server::world_view::WorldView::new();
    let actors = (0..=people.len())
        .map(|p| view.pilot_actor(&assembled.session, p))
        .collect();
    let slots = seating.slots.clone();
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = scene.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.record = true;
    config.log = true;
    config.end_after = end_after;
    // A short grace: a co-op leaver's Mech stands past it all the same.
    config.rejoin_grace = Duration::from_secs(1);
    config.coop = Some(CoopMatch {
        keys,
        order_slots: seating.slots.iter().map(|&(p, slot)| (slot, p)).collect(),
    });
    (
        host::start(config, assembled.session).expect("the host starts"),
        (actors, slots),
    )
}

fn bot(host: &host::HostHandle, bytes: &Arc<Vec<u8>>, name: &str, key: &Path) -> BotConfig {
    let mut c = BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(host.fingerprint());
    c.log = true;
    c.record = true;
    c.identity = Some(key.to_path_buf());
    c.predict = Some(bytes.clone());
    c
}

fn standard_flight() -> Flight {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    Flight::load(&path).expect("the standard run's flight")
}

fn ejecting_at(tick: i32) -> Flight {
    let mut flight = standard_flight();
    flight.inputs.push(RecordedInput {
        tick,
        input: SimInput::Eject,
        pilot: 0,
    });
    flight.inputs.sort_by_key(|r| r.tick);
    flight
}

fn fly(config: BotConfig) -> std::thread::JoinHandle<BotReport> {
    std::thread::spawn(move || bot::run(&config).expect("the pilot flies"))
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn each_key_takes_its_own_place_a_stranger_is_refused_and_a_leaver_stands() {
    let bytes = Arc::new(archive());
    let (commander_file, commander) = key_file("commander");
    let (natasha_file, natasha) = key_file("natasha");
    let (stranger_file, _) = key_file("stranger");
    let host = host_coop(
        &bytes,
        vec![commander, natasha],
        Some(Duration::from_secs(14)),
    );
    // Natasha first, to show the place is the key's and not the first free.
    let mut n = bot(&host, &bytes, "Natasha", &natasha_file);
    n.seconds = 4.0;
    let natasha_flies = fly(n);
    std::thread::sleep(Duration::from_millis(500));
    let mut c = bot(&host, &bytes, "Commander", &commander_file);
    c.seconds = 10.0;
    let commander_flies = fly(c);
    std::thread::sleep(Duration::from_millis(500));
    let mut s = bot(&host, &bytes, "Stranger", &stranger_file);
    s.seconds = 2.0;
    let stranger = fly(s).join().expect("the stranger's thread");
    let natasha_report = natasha_flies.join().expect("Natasha's thread");
    let commander_report = commander_flies.join().expect("the commander's thread");
    let (report, session) = host.join_coop();

    assert_eq!(
        stranger.refusal.as_ref().map(|r| r.reason),
        Some(RefuseReason::Full),
        "a key not in the mission is refused"
    );
    assert_eq!(natasha_report.welcome.as_ref().map(|w| w.slot), Some(1));
    assert_eq!(commander_report.welcome.as_ref().map(|w| w.slot), Some(0));
    // Her client assembled the co-op mission and predicted in it.
    let predicted = natasha_report.prediction.as_ref().expect("she predicted");
    println!("Natasha's prediction: {predicted:?}");
    // She left after four seconds; past her one-second grace her Mech still
    // stands, never destroyed for leaving.
    println!(
        "departures {:?} expiries {:?} ended {:?}",
        report.departures, report.expiries, report.ended
    );
    assert!(
        report
            .departures
            .iter()
            .any(|&(p, _, destroyed)| p == 1 && !destroyed)
    );
    assert!(
        report
            .departures
            .iter()
            .all(|&(_, _, destroyed)| !destroyed)
    );
    assert!(
        report.expiries.is_empty(),
        "a co-op seat is kept to the end"
    );
    let finished = session.expect("the co-op session is given back");
    assert!(finished.fallen.is_empty(), "nobody fell");
    let session = finished.session;
    assert_eq!(session.runtime.pilots.len(), 2);
    assert!(!session.runtime.pilots[1].mech.destroyed, "her Mech stands");
    assert_eq!(report.ended.map(|(e, _)| e), Some(MatchEnd::Host));
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_mission_ends_when_every_pilot_in_play_is_down() {
    let bytes = Arc::new(archive());
    let (commander_file, commander) = key_file("commander-down");
    let (natasha_file, natasha) = key_file("natasha-down");
    // No end of the host's own: only the pilots' fall can end it.
    let host = host_coop(&bytes, vec![commander, natasha], None);
    let mut c = bot(&host, &bytes, "Commander", &commander_file);
    c.flight = Some(ejecting_at(546));
    c.seconds = 30.0;
    let commander_flies = fly(c);
    std::thread::sleep(Duration::from_millis(500));
    let mut n = bot(&host, &bytes, "Natasha", &natasha_file);
    n.flight = Some(ejecting_at(1092));
    n.seconds = 30.0;
    let natasha_flies = fly(n);
    let commander_report = commander_flies.join().expect("the commander's thread");
    let natasha_report = natasha_flies.join().expect("Natasha's thread");
    let (report, session) = host.join_coop();
    println!(
        "ended {:?}; commander heard {:?}; Natasha heard {:?}",
        report.ended, commander_report.endings, natasha_report.endings
    );
    assert!(report.ended.is_some(), "the mission ended");
    for b in [&commander_report, &natasha_report] {
        assert!(b.match_ended.is_some(), "every player told");
        assert!(
            b.endings.iter().any(|(_, _, e)| *e != PilotEnding::Flying),
            "each went down"
        );
    }
    let finished = session.expect("the session");
    // Each pilot's Mech latched as he ejected.
    assert_eq!(
        finished.fallen.keys().copied().collect::<Vec<_>>(),
        vec![0, 1]
    );
    let session = finished.session;
    assert!(session.runtime.pilots.iter().all(|p| {
        p.mech.destroyed || p.mech.power.state == mercs_sim::movement::power::EJECTED
    }));
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_downed_player_watches_the_commander_then_the_next_player_he_asks_for() {
    let bytes = Arc::new(archive());
    let (commander_file, commander) = key_file("commander-watch");
    let (natasha_file, natasha) = key_file("natasha-watch");
    let (kurt_file, kurt) = key_file("kurt-watch");
    let (host, (actors, _)) = host_coop_with(
        &bytes,
        vec![commander, natasha, kurt],
        vec![0, 1],
        Some(Duration::from_secs(24)),
    );
    let mut c = bot(&host, &bytes, "Commander", &commander_file);
    c.flight = Some(standard_flight());
    c.seconds = 30.0;
    let mut k = bot(&host, &bytes, "Kurt", &kurt_file);
    k.flight = Some(standard_flight());
    k.seconds = 30.0;
    // Natasha ejects three seconds in, and five seconds later asks for the
    // next player.
    let mut n = bot(&host, &bytes, "Natasha", &natasha_file);
    n.flight = Some(ejecting_at(546));
    n.watch_at = vec![9.0];
    n.seconds = 30.0;
    let commander_flies = fly(c);
    std::thread::sleep(Duration::from_millis(300));
    let kurt_flies = fly(k);
    std::thread::sleep(Duration::from_millis(300));
    let natasha_report = fly(n).join().expect("Natasha's thread");
    let _ = commander_flies.join().expect("the commander's thread");
    let kurt_report = kurt_flies.join().expect("Kurt's thread");
    let _ = host.join_coop();
    println!(
        "pilots' actors {actors:?}; Natasha watched {:?}",
        natasha_report.watched
    );
    let watched: Vec<_> = natasha_report.watched.iter().map(|(_, a)| *a).collect();
    assert_eq!(
        watched,
        vec![actors[0], actors[2]],
        "the commander first, then Kurt as she asked"
    );
    // While she watched him, the commander's Mech was in her picture.
    let (from, _) = natasha_report.watched[0];
    assert!(
        natasha_report
            .decoded
            .iter()
            .filter(|s| s.tick >= from)
            .take(10)
            .all(|s| s.view.contains_key(&actors[0])),
        "the watched pilot is in her view"
    );
    assert!(
        kurt_report.watched.is_empty(),
        "a flying pilot watches nobody"
    );
}

/// A flight with these lance orders given at these flight ticks.
fn ordering(orders: &[(i32, i32, usize)]) -> Flight {
    let mut flight = standard_flight();
    for &(tick, addressee, command) in orders {
        flight.inputs.push(RecordedInput {
            tick,
            input: SimInput::IssueOrder { addressee, command },
            pilot: 0,
        });
    }
    flight.inputs.sort_by_key(|r| r.tick);
    flight
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_commanders_lance_orders_are_told_to_the_people_they_name() {
    let bytes = Arc::new(archive());
    let (commander_file, commander) = key_file("commander-orders");
    let (natasha_file, natasha) = key_file("natasha-orders");
    let (kurt_file, kurt) = key_file("kurt-orders");
    let (host, (_, slots)) = host_coop_with(
        &bytes,
        vec![commander, natasha, kurt],
        vec![0, 1],
        Some(Duration::from_secs(20)),
    );
    let natasha_slot = slots.iter().find(|(p, _)| *p == 1).expect("her slot").1;
    println!("formation slots {slots:?}");
    // The whole lance told to Attack (2), then Natasha alone to Join
    // Formation (3).
    let mut c = bot(&host, &bytes, "Commander", &commander_file);
    c.flight = Some(ordering(&[(900, 0, 2), (1500, natasha_slot, 3)]));
    c.seconds = 24.0;
    let mut n = bot(&host, &bytes, "Natasha", &natasha_file);
    n.seconds = 24.0;
    let mut k = bot(&host, &bytes, "Kurt", &kurt_file);
    k.seconds = 24.0;
    let commander_flies = fly(c);
    std::thread::sleep(Duration::from_millis(300));
    let natasha_flies = fly(n);
    let kurt_flies = fly(k);
    let commander_report = commander_flies.join().expect("the commander's thread");
    let natasha_report = natasha_flies.join().expect("Natasha's thread");
    let kurt_report = kurt_flies.join().expect("Kurt's thread");
    let _ = host.join_coop();
    let commands = |r: &BotReport| r.lance_orders.iter().map(|o| o.command).collect::<Vec<_>>();
    println!(
        "Natasha told {:?}; Kurt told {:?}",
        natasha_report.lance_orders, kurt_report.lance_orders
    );
    assert_eq!(
        commands(&natasha_report),
        vec![2, 3],
        "both orders reach her"
    );
    assert_eq!(
        commands(&kurt_report),
        vec![2],
        "only the whole lance's reaches him"
    );
    assert!(natasha_report.lance_orders.iter().all(|o| o.from == 0));
    assert!(
        commander_report.lance_orders.is_empty(),
        "the commander is told nothing"
    );
}

/// **coop Q1 on the loopback** (ADR 0222 §12): sig2scn1 authors its own
/// player, so the guests fly more of the commander's Pegasuses at the
/// line's slots 2 and 3, each taking their place by key; each guest's
/// client assembles the same mission (their seat spawned there too) and
/// predicts in it; the session given back holds three pilots on Pegasuses.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn on_sig2_the_guests_fly_pegasuses_and_predict_in_the_hosts_mission() {
    let bytes = Arc::new(archive());
    let (commander_file, commander) = key_file("commander");
    let (natasha_file, natasha) = key_file("natasha");
    let (hired_file, hired) = key_file("hired");
    let (host, (_, slots)) = host_coop_on(
        &bytes,
        "sig2scn1",
        vec![commander, natasha, hired],
        vec![0, 1],
        Some(Duration::from_secs(16)),
    );
    assert_eq!(
        slots,
        vec![(1, 2), (2, 3)],
        "the line's slots after the truck"
    );
    let mut c = bot(&host, &bytes, "Commander", &commander_file);
    c.seconds = 12.0;
    let commander_flies = fly(c);
    std::thread::sleep(Duration::from_millis(500));
    let mut n = bot(&host, &bytes, "Natasha", &natasha_file);
    n.seconds = 10.0;
    let natasha_flies = fly(n);
    let mut h = bot(&host, &bytes, "Hired", &hired_file);
    h.seconds = 10.0;
    let hired_flies = fly(h);
    let natasha_report = natasha_flies.join().expect("Natasha's thread");
    let hired_report = hired_flies.join().expect("Hired's thread");
    let commander_report = commander_flies.join().expect("the commander's thread");
    let (report, session) = host.join_coop();
    println!("ended {:?}", report.ended);
    assert_eq!(commander_report.welcome.as_ref().map(|w| w.slot), Some(0));
    assert_eq!(natasha_report.welcome.as_ref().map(|w| w.slot), Some(1));
    assert_eq!(hired_report.welcome.as_ref().map(|w| w.slot), Some(2));
    for (name, r) in [("Natasha", &natasha_report), ("Hired", &hired_report)] {
        let predicted = r.prediction.as_ref().expect("predicted");
        println!(
            "{name}'s prediction: {:?}, {} corrections",
            predicted.stats,
            predicted.corrections.len()
        );
        assert!(
            predicted.corrections.len() <= 2,
            "{name}'s copy is the host's mission: {} corrections",
            predicted.corrections.len()
        );
    }
    let finished = session.expect("the co-op session is given back");
    let rt = &finished.session.runtime;
    assert_eq!(rt.pilots.len(), 3);
    for p in 1..3 {
        assert_eq!(rt.pilots[p].group, rt.pilots[0].group);
        // The commander's Pegasus, built the same under the same standing.
        assert_eq!(
            rt.pilots[p].mech.undamaged, rt.pilots[0].mech.undamaged,
            "pilot {p} flies a Pegasus"
        );
        assert!(!rt.pilots[p].mech.destroyed, "pilot {p} stands");
    }
}
