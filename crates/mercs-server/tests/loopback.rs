//! **The server and a bot in one process, on the loopback** (ADR 0112, *The
//! server and its bots*): a match on bet1scn1 hosted at the original's tick,
//! a bot flying the standard run's recorded Catapult through the link
//! conditioner, clear and at 75 ms, 10 ms of jitter and 2 % loss each way;
//! then **several pilots**, each a bot flying a recorded flight of its own
//! in its own slot, held to the same checks one by one.
//!
//! Archive tests: `MERCS_PRJ` names the archive. Run them in release, one
//! at a time (each holds a 182 Hz match and a 60 Hz bot to the clock):
//!
//! ```text
//! cargo test --release -p mercs-server --test loopback -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::delta::ActorId;
use mercs_net::interp::Sampled;
use mercs_net::msg::{
    Event, HandshakeTerms, InputState, MatchEnd, PilotEnding, RefuseReason, Tick,
};
use mercs_net::quant;
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::host::{self, HostConfig, HostReport};
use mercs_session::flight_record::{Flight, RecordedInput, SimInput};

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";
const CONDITIONED: &str = "latency=75ms,jitter=10ms,loss=2%";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// The standard run's Catapult on bet1scn1, with a `TargetNext` added at
/// 5 s: its own `TargetNearest` at 9 s finds no enemy in reach yet, and its
/// `TargetNext` comes at 45 s, so the pane would go untried.
fn flight() -> Flight {
    flight_named(FLIGHTS[0])
}

/// The flights the pilots of a several-pilot match fly, pilot `n` the
/// `n`th (looping): each a standard run recorded on its own, its actions
/// and orders its own.
const FLIGHTS: [&str; 4] = [
    "bet1scn1-enhanced",
    "classic-rules",
    "lut4scn1-classic-rules",
    "enhanced",
];

/// The standard run's flight `name`, with a `TargetNext` added at 5 s.
fn flight_named(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    let mut flight = Flight::load(&path).expect("the standard run's flight");
    flight.inputs.push(RecordedInput {
        tick: 910,
        input: SimInput::TargetNext,
        pilot: 0,
    });
    flight.inputs.sort_by_key(|r| r.tick);
    flight
}

/// A host on the loopback over a net game on bet1scn1, recording.
fn host(bytes: &[u8], watchers: usize) -> host::HostHandle {
    host_on(bytes, SCENE, 1, watchers)
}

/// A host on the loopback over a net game on `scene` with `pilots` pilot
/// slots, recording.
fn host_on(bytes: &[u8], scene: &str, pilots: usize, watchers: usize) -> host::HostHandle {
    let settings = mercs_server::match_settings(bytes, scene, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("the match assembles with its pilots")
        .session;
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
    config.watchers = watchers;
    config.record = true;
    config.log = true;
    host::start(config, session).expect("the host starts")
}

/// A host on the loopback over a net game on MercNet map `id` with
/// `pilots` seats (`mercs_server::map_seats`, the Timber Wolf and the
/// Catapult in turn), recording; and the map's `.MWM` hash.
fn host_on_map(bytes: &[u8], id: &str, pilots: usize) -> (host::HostHandle, [u8; 32]) {
    host_on_map_with(bytes, id, pilots, false, None)
}

/// [`host_on_map`] with the host's regeneration option and its end of the
/// match after `end_after`.
fn host_on_map_with(
    bytes: &[u8],
    id: &str,
    pilots: usize,
    regeneration: bool,
    end_after: Option<Duration>,
) -> (host::HostHandle, [u8; 32]) {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let (map, mwm_hash) =
        mercs_server::find_map(Path::new(&prj), id).expect("the map beside the archive");
    let mechs = ["tbr00std".to_owned(), MECH.to_owned()];
    let seats = mercs_server::map_seats(bytes, &map, pilots, &mechs).expect("the seats");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "tbr00std", Ruleset::ENHANCED)
        .expect("the configuration is in the archive")
        .with_options(mercs_sim::match_options::MatchOptions {
            regeneration,
            ..Default::default()
        });
    let session = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the map assembles with its seats")
        .session;
    let warm = mercs_server::world_view::warm_relief(
        &session,
        mercs_server::world_view::RELIEF_WARM_RADIUS,
        2,
    );
    println!("{id}: relief warm-up {warm:?}");
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash,
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = map.id.clone();
    config.map_title = map.display_name().unwrap_or_default();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.seats = mercs_server::welcome_seats(&seats);
    config.watchers = 0;
    config.record = true;
    config.log = true;
    config.end_after = end_after;
    (
        host::start(config, session).expect("the host starts"),
        mwm_hash,
    )
}

fn bot_config(host: &host::HostHandle, bytes: &[u8], name: &str, link: &str) -> BotConfig {
    let mut c = BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(host.fingerprint());
    c.link = link.parse().expect("a link");
    c.log = true;
    c.record = true;
    c
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// `i` with its one-shot presses cleared: what the late rule repeats.
fn held(i: &InputState) -> InputState {
    InputState {
        fire_all: false,
        next_weapon_group: false,
        toggle_group_fire: false,
        assign_weapon_group: None,
        ..*i
    }
}

/// The checks every flight through the loopback must pass, for the bot
/// named `name` in whichever pilot slot it was given; what they measured,
/// printed. Its measures, returned.
fn check_flight(case: &str, h: &HostReport, b: &BotReport, name: &str) -> Measured {
    let truth = h.truth.as_ref().expect("recorded");
    let client = h
        .clients
        .iter()
        .find(|c| c.name == name)
        .expect("the bot's client");
    let pilot = client.pilot.expect("the bot flew a pilot");
    let case = &format!("{case} (pilot {pilot})");
    assert!(
        b.welcome.is_some() && b.refusal.is_none(),
        "{case}: welcomed"
    );
    assert!(!b.watching, "{case}: the bot had a Mech");
    assert_eq!(b.decode_errors, 0, "{case}: every datagram decoded");
    assert!(b.snapshots > 100, "{case}: {} snapshots", b.snapshots);

    // 1. Every snapshot the bot decoded is the one the server sent, and
    //    the server's quantised picture is within half a step of its truth.
    let sent: BTreeMap<u32, &host::SentSnapshot> = truth
        .sent
        .iter()
        .filter(|s| s.conn == client.conn)
        .map(|s| (s.seq, s))
        .collect();
    let mut worst_quantisation = 0.0f64;
    for s in &b.decoded {
        let server = sent.get(&s.seq).expect("the server sent it");
        assert_eq!(server.tick, s.tick, "{case}: seq {}", s.seq);
        assert_eq!(server.view, s.view, "{case}: seq {} decoded as sent", s.seq);
        let raw = &truth.ticks[&s.tick].raw;
        for (id, state) in &s.view {
            for (code, truth) in state.position.iter().zip(raw[id]) {
                let e = (quant::POSITION.dequantise(*code) - truth).abs();
                worst_quantisation = worst_quantisation.max(e);
            }
        }
    }
    assert!(
        worst_quantisation <= quant::POSITION.max_error() + 1e-6,
        "{case}: a decoded position {worst_quantisation} from the server's"
    );

    // 2. The bot's interpolated picture against the server's truth at the
    //    tick it drew.
    let mut errors = Vec::new();
    let mut frames = 0u64;
    let mut interpolated = 0u64;
    for (r, drawn) in &b.drawn {
        frames += 1;
        let t0 = r.floor() as Tick;
        let f = r - r.floor();
        let (Some(a), Some(c)) = (truth.positions.get(&t0), truth.positions.get(&(t0 + 1))) else {
            continue;
        };
        for d in drawn {
            if d.how != Sampled::Interpolated {
                continue;
            }
            interpolated += 1;
            let (Some(pa), Some(pc)) = (a.get(&d.id), c.get(&d.id)) else {
                continue;
            };
            let e = (0..3)
                .map(|k| (d.pose.position[k] - (pa[k] + (pc[k] - pa[k]) * f)).powi(2))
                .sum::<f64>()
                .sqrt();
            errors.push(e);
        }
    }
    let p50 = quantile(&mut errors, 0.5);
    let p99 = quantile(&mut errors, 0.99);
    let max = errors.iter().copied().fold(0.0, f64::max);
    println!(
        "{case}: picture: {} snapshots decoded exactly as sent, positions within {worst_quantisation:.3} of the truth; {frames} frames, {interpolated} actor draws interpolated, error against the truth p50 {p50:.2} p99 {p99:.2} max {max:.2} world units (cm); interpolation {:?}",
        b.decoded.len(),
        b.interp
    );
    assert!(p99 < 50.0, "{case}: interpolated p99 {p99} cm");

    // 3. The server stepped the bot's inputs on the ticks they were
    //    stamped for, or repeated the last per the late rule.
    let stepped = &truth.stepped[&pilot];
    let mut on_time = 0u64;
    let mut repeated = BTreeSet::new();
    let mut previous: Option<InputState> = None;
    for (tick, input, was_repeated) in stepped {
        if *was_repeated {
            repeated.insert(*tick);
            if let Some(p) = previous {
                let h = held(&p);
                assert!(
                    input.bits_eq(&h)
                        && InputState {
                            fire_all: false,
                            next_weapon_group: false,
                            toggle_group_fire: false,
                            assign_weapon_group: None,
                            ..*input
                        } == h,
                    "{case}: tick {tick} repeated the last input"
                );
            }
        } else {
            on_time += 1;
            let sent = b.sent.get(tick).expect("the bot stamped this tick");
            assert!(
                sent.bits_eq(input) && sent == input,
                "{case}: tick {tick} stepped what the bot stamped for it"
            );
        }
        previous = Some(*input);
    }
    let share = repeated.len() as f64 / stepped.len().max(1) as f64;
    println!(
        "{case}: inputs: {} ticks stepped with the pilot's, {} on time, {} repeated ({:.2} %), {} late; the bot heard of {} repeated",
        stepped.len(),
        on_time,
        repeated.len(),
        share * 100.0,
        client.inputs.late,
        b.repeated_at_server,
    );
    assert!(
        share <= 0.02,
        "{case}: {:.2} % of ticks repeated",
        share * 100.0
    );
    assert!(
        b.repeated_at_server <= repeated.len() as u64
            && b.repeated_at_server + 2 >= client.inputs.repeated.min(repeated.len() as u64),
        "{case}: the bot hears the server's count ({} of {})",
        b.repeated_at_server,
        repeated.len()
    );

    // 4. Its private state, its own; another Mech's never.
    let own_mech = truth.pilot_mechs.get(pilot).copied();
    for s in truth.sent.iter().filter(|s| s.conn == client.conn) {
        assert_eq!(
            s.own_of, own_mech,
            "{case}: seq {} carried its own Mech's status",
            s.seq
        );
    }
    assert!(
        b.decoded.iter().all(|s| s.own.is_some()),
        "{case}: own status in each"
    );

    // 5. Events: every shot of the pilot's own Mech reaches it once (the
    //    last second's may still be in flight when the bot stops).
    let delivered: BTreeSet<u32> = b.delivered.iter().map(Event::id).collect();
    assert_eq!(
        delivered.len(),
        b.delivered.len(),
        "{case}: each event once"
    );
    let last = truth.positions.keys().next_back().copied().unwrap_or(0);
    let own_fire: Vec<&Event> = truth
        .events
        .iter()
        .filter(
            |e| matches!(e, Event::Fire(f) if Some(f.shooter) == own_mech && f.tick + 182 < last),
        )
        .collect();
    let missing = own_fire
        .iter()
        .filter(|e| !delivered.contains(&e.id()))
        .count();
    let panes = truth
        .sent
        .iter()
        .filter(|s| s.conn == client.conn && s.target_of.is_some())
        .count();
    println!(
        "{case}: events: the server made {} ({} the pilot's shots), the bot was delivered {}; {} of the pilot's shots missing; {panes} snapshots carried its locked target's pane",
        truth.events.len(),
        own_fire.len(),
        b.delivered.len(),
        missing
    );
    assert!(!own_fire.is_empty(), "{case}: the flight fired");
    assert_eq!(missing, 0, "{case}: every shot of its own delivered");
    let mut locked = 0;
    for s in truth.sent.iter().filter(|s| s.conn == client.conn) {
        let lock = truth.ticks[&s.tick].locks.get(pilot).copied().flatten();
        if lock.is_some_and(|t| s.view.contains_key(&t)) {
            locked += 1;
        }
        if let Some(t) = s.target_of {
            assert!(
                s.view.contains_key(&t),
                "{case}: a pane only for a target in view"
            );
            assert_eq!(Some(t), lock, "{case}: the pane is the locked target's");
        }
    }
    println!("{case}: locked on a target in view in {locked} snapshots, a pane in {panes}");
    // The first pilot's flight was recorded on this scene and locks; a
    // pilot in another of its Mechs may find no enemy to lock (who is whose
    // enemy between pilots is the per-pilot laws' question).
    assert!(
        panes > 0 || (pilot > 0 && locked == 0),
        "{case}: the locked target's pane was sent"
    );
    assert_eq!(
        panes, locked,
        "{case}: a pane in every snapshot locked on a target in view"
    );

    // 6. Bandwidth against the plan's estimate (5 to 7 KB/s down, 3 to 4 up).
    let steady: Vec<_> = b.seconds.iter().skip(2).collect();
    let down = mean(steady.iter().map(|s| s.bytes_down as f64 / 1000.0));
    let up = mean(steady.iter().map(|s| s.bytes_up as f64 / 1000.0));
    let actors = mean(b.decoded.iter().map(|s| s.view.len() as f64));
    let snapshot_bytes = mean(
        truth
            .sent
            .iter()
            .filter(|s| s.conn == client.conn)
            .map(|s| s.bytes as f64),
    );
    println!(
        "{case}: bandwidth: down {down:.2} KB/s, up {up:.2} KB/s (UDP payload at the bot); {actors:.1} actors a snapshot, {snapshot_bytes:.0} bytes a snapshot; {} events delivered",
        b.events
    );
    assert!(
        down < 30.0 && up < 10.0,
        "{case}: bandwidth down {down} up {up}"
    );
    Measured {
        pilot,
        repeated: repeated.len(),
        stepped: stepped.len(),
        heard: b.repeated_at_server,
        down,
        up,
        actors,
        snapshot_bytes,
        p99,
    }
}

/// What [`check_flight`] measured of one pilot.
#[derive(Debug, Clone, Copy)]
struct Measured {
    pilot: usize,
    stepped: usize,
    repeated: usize,
    heard: u64,
    down: f64,
    up: f64,
    actors: f64,
    snapshot_bytes: f64,
    p99: f64,
}

fn fly(link: &str, seconds: f64) -> (HostReport, BotReport) {
    let bytes = archive();
    let host = host(&bytes, 1);
    let mut config = bot_config(&host, &bytes, "Bot", link);
    config.flight = Some(flight());
    config.seconds = seconds;
    let report = bot::run(&config).expect("the bot flies");
    std::thread::sleep(Duration::from_millis(200));
    (host.join(), report)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_bot_flies_through_a_clear_loopback() {
    let (h, b) = fly("", 45.0);
    check_flight("clear", &h, &b, "Bot");
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_bot_flies_through_a_150_ms_lossy_loopback() {
    let (h, b) = fly(CONDITIONED, 45.0);
    check_flight("conditioned", &h, &b, "Bot");
}

/// **One pilot slot, a watcher, and refusals**: the second client watches
/// the first pilot's picture and is never sent its Mech's heat,
/// ammunition, armour or internal damage, nor a target pane; a third is
/// refused as full and one with another archive is refused as such, each
/// with the plain reason.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_watcher_sees_the_pilot_and_never_its_private_state() {
    let bytes = archive();
    let host = host(&bytes, 1);
    let mut pilot = bot_config(&host, &bytes, "Pilot", "");
    pilot.flight = Some(flight());
    pilot.seconds = 12.0;
    let pilot = std::thread::spawn(move || bot::run(&pilot).expect("the pilot flies"));
    std::thread::sleep(Duration::from_secs(1));
    let mut watcher = bot_config(&host, &bytes, "Watcher", "");
    watcher.seconds = 8.0;
    // Predicting, as the windowed client does: a watcher has no Mech to
    // predict, and the predictor asserted one (the gaps' watcher crash).
    watcher.predict = Some(std::sync::Arc::new(bytes.to_vec()));
    let watcher = std::thread::spawn(move || bot::run(&watcher).expect("the watcher watches"));
    std::thread::sleep(Duration::from_secs(1));
    let mut full = bot_config(&host, &bytes, "Third", "");
    full.seconds = 2.0;
    let full = bot::run(&full).expect("the third connects");
    let mut other = bot_config(&host, &bytes, "Other", "");
    other.prj_hash = [7; 32];
    let other = bot::run(&other).expect("the other connects");
    let pilot = pilot.join().expect("the pilot's thread");
    let watcher = watcher.join().expect("the watcher's thread");
    std::thread::sleep(Duration::from_millis(200));
    let h = host.join();

    let refusal = full.refusal.expect("the third is refused");
    assert_eq!(refusal.reason, RefuseReason::Full);
    println!("third: {} ({})", refusal.reason.explain(), refusal.detail);
    let refusal = other.refusal.expect("another archive is refused");
    assert_eq!(refusal.reason, RefuseReason::Archive);
    println!("other archive: {}", refusal.reason.explain());

    assert!(!pilot.watching && pilot.welcome.as_ref().is_some_and(|w| w.slot == 0));
    assert!(watcher.watching, "the second client watches");
    // The welcome says so (protocol 11): one pilot slot, his past it.
    let welcomed = |r: &bot::BotReport| r.welcome.as_ref().expect("welcomed").clone();
    assert!(!welcomed(&pilot).watching() && welcomed(&pilot).pilot_slots == 1);
    assert!(welcomed(&watcher).watching() && welcomed(&watcher).slot == 1);
    assert!(watcher.prediction.is_none(), "no Mech to predict");
    let truth = h.truth.as_ref().expect("recorded");
    let pilot_mech: ActorId = truth.pilot_mechs[0];
    let watcher_conn = h
        .clients
        .iter()
        .find(|c| c.name == "Watcher")
        .expect("the watcher")
        .conn;
    let mut saw_pilot = 0;
    for s in &watcher.decoded {
        assert!(s.own.is_none(), "a watcher is sent no Mech's private state");
        assert!(s.target.is_none(), "a watcher is sent no target pane");
        if s.view.contains_key(&pilot_mech) {
            saw_pilot += 1;
        }
    }
    for s in truth.sent.iter().filter(|s| s.conn == watcher_conn) {
        assert_eq!(s.own_of, None);
        assert_eq!(s.target_of, None);
    }
    assert!(
        saw_pilot * 10 >= watcher.decoded.len() * 9,
        "the watcher sees the pilot's Mech ({saw_pilot} of {})",
        watcher.decoded.len()
    );
    // The pilot's target pane, only for its own lock.
    for s in truth.sent.iter().filter(|s| s.own_of == Some(pilot_mech)) {
        if let Some(t) = s.target_of {
            assert!(s.view.contains_key(&t), "a pane only for a target in view");
        }
    }
    println!(
        "watcher: {} snapshots, the pilot's Mech in {saw_pilot}, no private state; pilot: {} snapshots",
        watcher.decoded.len(),
        pilot.decoded.len()
    );
}

/// **Several pilots at once**: a match on `scene` with `pilots` pilot slots
/// and a bot in each (half a second apart), each flying a recorded flight
/// of its own through `link` for `seconds`. Each is held to
/// [`check_flight`] in its own slot; then what passes between them is
/// printed: whether each saw the others, and every impact one pilot's Mech
/// made on another's (the laws between pilots are another lane's).
fn fly_pilots(case: &str, scene: &str, pilots: usize, link: &str, seconds: f64) {
    let bytes = archive();
    let host = host_on(&bytes, scene, pilots, 0);
    fly_pilots_on(case, &bytes, host, pilots, link, seconds);
}

/// [`fly_pilots`] through `host`; each bot's report.
fn fly_pilots_on(
    case: &str,
    bytes: &[u8],
    host: host::HostHandle,
    pilots: usize,
    link: &str,
    seconds: f64,
) -> Vec<BotReport> {
    let mut bots = Vec::new();
    for n in 0..pilots {
        let mut config = bot_config(&host, bytes, &format!("Pilot{n}"), link);
        config.flight = Some(flight_named(FLIGHTS[n % FLIGHTS.len()]));
        config.seconds = seconds;
        bots.push(std::thread::spawn(move || {
            bot::run(&config).expect("the pilot flies")
        }));
        std::thread::sleep(Duration::from_millis(500));
    }
    let reports: Vec<BotReport> = bots
        .into_iter()
        .map(|t| t.join().expect("a pilot's thread"))
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    let h = host.join();
    let truth = h.truth.as_ref().expect("recorded");
    assert_eq!(truth.pilot_mechs.len(), pilots, "{case}: every slot's Mech");
    let distinct: BTreeSet<ActorId> = truth.pilot_mechs.iter().copied().collect();
    assert_eq!(distinct.len(), pilots, "{case}: a Mech of its own each");

    let mut rows = Vec::new();
    for (n, b) in reports.iter().enumerate() {
        rows.push(check_flight(case, &h, b, &format!("Pilot{n}")));
    }
    let slots: BTreeSet<usize> = rows.iter().map(|m| m.pilot).collect();
    assert_eq!(slots.len(), pilots, "{case}: each bot in a slot of its own");

    // What each pilot saw of the others, and how far apart they stood.
    let first = truth.positions.values().next().expect("a tick");
    for (n, b) in reports.iter().enumerate() {
        let own = truth.pilot_mechs[rows[n].pilot];
        for &other in truth.pilot_mechs.iter().filter(|&&m| m != own) {
            let seen = b
                .decoded
                .iter()
                .filter(|s| s.view.contains_key(&other))
                .count();
            let apart = first
                .get(&own)
                .zip(first.get(&other))
                .map_or(f64::NAN, |(a, c)| {
                    ((a[0] - c[0]).powi(2) + (a[2] - c[2]).powi(2)).sqrt() / 100.0
                });
            println!(
                "{case}: pilot {} saw Mech {other} in {seen} of {} snapshots ({apart:.0} m apart at the start)",
                rows[n].pilot,
                b.decoded.len()
            );
        }
    }
    let mut between: BTreeMap<(ActorId, ActorId), usize> = BTreeMap::new();
    for e in &truth.events {
        if let Event::Impact(i) = e
            && let Some(t) = i.target
            && t != i.shooter
            && truth.pilot_mechs.contains(&t)
            && truth.pilot_mechs.contains(&i.shooter)
        {
            *between.entry((i.shooter, t)).or_default() += 1;
        }
    }
    println!("{case}: impacts of one pilot's Mech on another's (shooter, target): {between:?}");
    println!(
        "{case}: pilot | ticks stepped | repeated | the bot heard | down KB/s | up KB/s | actors | bytes a snapshot | interpolated p99 cm"
    );
    for m in &rows {
        println!(
            "{case}: {} | {} | {} | {} | {:.2} | {:.2} | {:.1} | {:.0} | {:.2}",
            m.pilot,
            m.stepped,
            m.repeated,
            m.heard,
            m.down,
            m.up,
            m.actors,
            m.snapshot_bytes,
            m.p99
        );
    }
    reports
}

/// **A MercNet map in the server** (phase 3): two pilots on FRE2, each at
/// his group's start, fly through a clear loopback and a lossy one, held to the several-pilot checks; the welcome
/// names the map and carries its `.MWM`'s hash.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
fn two_pilots_fly_on_a_mercnet_map() {
    let bytes = archive();
    for link in ["", CONDITIONED] {
        let (host, mwm_hash) = host_on_map(&bytes, "FRE2", 2);
        assert_ne!(mwm_hash, [0; 32]);
        let reports = fly_pilots_on(&format!("FRE2 '{link}'"), &bytes, host, 2, link, 45.0);
        for b in &reports {
            let w = b.welcome.as_ref().expect("welcomed");
            assert_eq!(w.map, "FRE2");
            assert_eq!(w.mwm_hash, mwm_hash, "the welcome carries the map's hash");
        }
    }
}

/// **Which scenes seat how many pilots**: every mission scene's Mech
/// spawns (`mercs_server::seats`), the most first; the most-seating scene
/// assembles with that many pilots and not one more, and bet1scn1 seats
/// four (2026-10-31: 108 scenes, from 17 on lut1scn1 to 1 on 42, the
/// 40 `mis*` scenes among them).
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn which_scenes_seat_how_many_pilots() {
    use mercs_assets::mission_runtime as assets;
    let bytes = archive();
    let resources = assets::bwd_resources(&bytes);
    let mut seats: Vec<(usize, String)> = Vec::new();
    let mut failed = Vec::new();
    for scene in assets::mission_scenes(&resources) {
        let name = scene.trim_end_matches(".bwd").to_ascii_lowercase();
        let settings = mercs_server::match_settings(&bytes, &name, MECH, Ruleset::ENHANCED)
            .expect("the configuration is in the archive");
        match mercs_server::seats(&bytes, &settings) {
            Some(n) => seats.push((n, name)),
            None => failed.push(name),
        }
    }
    seats.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    println!(
        "seats: {} scenes assembled, {} did not: {failed:?}",
        seats.len(),
        failed.len()
    );
    for (n, name) in &seats {
        println!("seats: {name} {n}");
    }
    let bet1 = seats.iter().find(|(_, s)| s == SCENE).expect("bet1scn1");
    assert_eq!(bet1.0, 4, "bet1scn1 seats {}", bet1.0);
    let (most, scene) = &seats[0];
    let settings = mercs_server::match_settings(&bytes, scene, MECH, Ruleset::ENHANCED).unwrap();
    let full = mercs_session::net_game::assemble_pilots(&bytes, &settings, *most)
        .unwrap_or_else(|| panic!("{scene} seats {most}"));
    println!(
        "seats: {scene} with {most} pilots flies {:?}",
        full.report.pilot_chassis
    );
    assert!(
        mercs_session::net_game::assemble_pilots(&bytes, &settings, most + 1).is_none(),
        "{scene} seats no more than {most}"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn two_pilots_fly_through_a_clear_loopback() {
    fly_pilots("two clear", SCENE, 2, "", 45.0);
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn two_pilots_fly_through_a_150_ms_lossy_loopback() {
    fly_pilots("two conditioned", SCENE, 2, CONDITIONED, 45.0);
}

/// **Every seat bet1scn1 has**: four pilots, each its own flight.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn four_pilots_fly_through_a_clear_loopback() {
    fly_pilots("four clear", SCENE, 4, "", 45.0);
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn four_pilots_fly_through_a_150_ms_lossy_loopback() {
    fly_pilots("four conditioned", SCENE, 4, CONDITIONED, 45.0);
}

/// **A pilot's death, his watch and his regeneration through the protocol,
/// and the host's end of the match** (ADR 0113 section 7; protocol 4): two
/// pilots on FRE2, the host's regeneration option on. Pilot 0 ejects two
/// seconds into his flight (an `Eject` order); his snapshots say he is down
/// once the ejection's hold has run, then offered regeneration once the
/// networked timer has, and his bot asks for it (`Order::Regenerate`): he
/// flies again, his Mech whole at his start. Every ending his snapshots
/// said is the host's own, in its order, heard within a second of it;
/// pilot 1's never changes. The host ends the match at 28 s; the sequencer
/// ends it two seconds later and both bots hear `MatchEnded(Host)` before
/// their flights would end. Without the option (the control) pilot 0 is
/// down and watches, is never offered regeneration, and asks for nothing.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
fn a_pilot_dies_watches_and_regenerates_and_the_host_ends_the_match() {
    use mercs_server::world_view::FLAG_DESTROYED;
    use mercs_session::net_game::MatchSettings;
    let bytes = archive();
    for (regeneration, link) in [(true, ""), (true, CONDITIONED), (false, "")] {
        let case = format!("regeneration {regeneration} '{link}'");
        let (host, _) = host_on_map_with(
            &bytes,
            "FRE2",
            2,
            regeneration,
            Some(Duration::from_secs(28)),
        );
        let mut bots = Vec::new();
        for (n, name) in FLIGHTS.iter().take(2).enumerate() {
            let mut config = bot_config(&host, &bytes, &format!("Pilot{n}"), link);
            let mut flight = flight_named(name);
            if n == 0 {
                flight.inputs.push(RecordedInput {
                    tick: 364,
                    input: SimInput::Eject,
                    pilot: 0,
                });
                flight.inputs.sort_by_key(|r| r.tick);
            }
            config.flight = Some(flight);
            config.seconds = 45.0;
            config.regenerate = true;
            bots.push(std::thread::spawn(move || {
                bot::run(&config).expect("the pilot flies")
            }));
            std::thread::sleep(Duration::from_millis(500));
        }
        let reports: Vec<BotReport> = bots
            .into_iter()
            .map(|t| t.join().expect("a pilot's thread"))
            .collect();
        let h = host.join();
        let truth = h.truth.as_ref().expect("recorded");
        println!(
            "{case}: host endings {:?}, ended {:?}",
            truth.endings, h.ended
        );
        for (n, b) in reports.iter().enumerate() {
            println!(
                "{case}: Pilot{n} heard {:?}, asked {:?}, match ended {:?}, flew {:.1} s",
                b.endings,
                b.regenerations_asked,
                b.match_ended,
                b.flown.as_secs_f64()
            );
            let w = b.welcome.as_ref().expect("welcomed");
            let settings = MatchSettings::decode(&w.launch).expect("the settings");
            assert_eq!(
                settings.options.regeneration, regeneration,
                "{case}: the welcome carries the option"
            );
            assert_eq!(b.match_ended, Some(MatchEnd::Host), "{case}: Pilot{n} told");
            // **The scores** (protocol 10): a board on joining, and the
            // last before the end names both pilots as the host's last.
            let last = b.scores.last().expect("a board");
            println!(
                "{case}: Pilot{n} got {} boards, the last {last:?}",
                b.scores.len()
            );
            assert_eq!(
                last, &h.scores,
                "{case}: Pilot{n}'s last board is the host's"
            );
            let names: Vec<(u8, &str)> = last
                .players
                .iter()
                .map(|l| (l.slot, l.name.as_str()))
                .collect();
            assert_eq!(names, [(0, "Pilot0"), (1, "Pilot1")], "{case}: both named");
            assert!(
                b.flown.as_secs_f64() < 40.0,
                "{case}: Pilot{n}'s flight ended with the match"
            );
        }
        let (reason, end_tick) = h.ended.expect("the match ended");
        assert_eq!(reason, MatchEnd::Host);
        let expected: Vec<PilotEnding> = if regeneration {
            vec![
                PilotEnding::Down,
                PilotEnding::RegenerationOffered,
                PilotEnding::Flying,
            ]
        } else {
            vec![PilotEnding::Down, PilotEnding::Watching]
        };
        let host_endings: Vec<(Tick, PilotEnding)> =
            truth.endings.get(&0).cloned().unwrap_or_default();
        assert_eq!(
            host_endings.iter().map(|e| e.1).collect::<Vec<_>>(),
            expected,
            "{case}: pilot 0's ending at the host"
        );
        assert!(!truth.endings.contains_key(&1), "{case}: pilot 1 flew on");
        let heard: Vec<PilotEnding> = reports[0].endings.iter().map(|e| e.2).collect();
        assert_eq!(heard, expected, "{case}: pilot 0 heard each, in order");
        for (at, tick, ending) in &reports[0].endings {
            let changed = host_endings
                .iter()
                .find(|(_, e)| e == ending)
                .map(|(t, _)| *t)
                .expect("the host's change");
            assert!(
                *tick >= changed && *tick < changed + 182,
                "{case}: {ending:?} heard at tick {tick} ({at:.2} s), the host's at {changed}"
            );
        }
        assert!(reports[1].endings.is_empty(), "{case}: pilot 1 heard none");
        let ticks: Vec<Tick> = host_endings.iter().map(|e| e.0).collect();
        // Down, then the networked timer (0x43E ticks) to the watch.
        let watch_after_down = ticks[1] - ticks[0];
        println!("{case}: watching {watch_after_down} ticks after down");
        assert!(
            (1086..1100).contains(&watch_after_down),
            "{case}: watching {watch_after_down} ticks after down"
        );
        if regeneration {
            assert_eq!(reports[0].regenerations_asked.len(), 1, "{case}: one ask");
            let flying = ticks[2];
            let asked = reports[0].regenerations_asked[0];
            assert!(
                flying > ticks[1] && flying <= asked.max(ticks[1]) + 182,
                "{case}: seated again at tick {flying} (asked for {asked})"
            );
            let own = truth.pilot_mechs[0];
            let start = truth.positions.values().next().expect("a tick")[&own];
            let at = truth.positions[&flying][&own];
            let off = ((at[0] - start[0]).powi(2) + (at[2] - start[2]).powi(2)).sqrt();
            println!(
                "{case}: seated again at tick {flying} (asked for tick {asked}), {off:.2} units from his start"
            );
            assert!(off < 100.0, "{case}: at his start ({off:.1} units off)");
            let after: Vec<_> = reports[0]
                .decoded
                .iter()
                .filter(|s| s.tick > flying + 30)
                .collect();
            assert!(!after.is_empty(), "{case}: snapshots after");
            assert!(
                after.iter().all(|s| s
                    .view
                    .get(&own)
                    .is_some_and(|a| a.flags & FLAG_DESTROYED == 0)),
                "{case}: his Mech stands whole after"
            );
        } else {
            assert!(
                reports[0].regenerations_asked.is_empty(),
                "{case}: nothing to ask"
            );
        }
        assert!(end_tick > ticks[ticks.len() - 1], "{case}: the end after");
    }
}

/// **Prediction on a MercNet map** (the `net3` lane; protocol 5): two
/// pilots on FRE2, each bot predicting its own Mech over the match it
/// assembles as the server did, from the welcome alone (the map it names,
/// found beside the archive by its hash, and every seat the welcome
/// lists), clear and at 75 ms, 10 ms of jitter and 2 % loss. Every server
/// state compared agreed with the prediction bit for bit but where the
/// server repeated the pilot's input in the window, or a shot struck his
/// Mech, before it.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
fn two_pilots_predict_on_a_mercnet_map() {
    let bytes = archive();
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let archive = std::sync::Arc::new(bytes.clone());
    for link in ["", CONDITIONED] {
        let case = format!("FRE2 predicted '{link}'");
        let (host, mwm_hash) = host_on_map(&bytes, "FRE2", 2);
        let mut bots = Vec::new();
        for (n, name) in FLIGHTS.iter().take(2).enumerate() {
            let mut config = bot_config(&host, &bytes, &format!("Pilot{n}"), link);
            config.flight = Some(flight_named(name));
            config.seconds = 45.0;
            config.predict = Some(archive.clone());
            config.archive_path = Some(PathBuf::from(&prj));
            bots.push(std::thread::spawn(move || {
                bot::run(&config).expect("the pilot flies")
            }));
            std::thread::sleep(Duration::from_millis(500));
        }
        let reports: Vec<BotReport> = bots
            .into_iter()
            .map(|t| t.join().expect("a pilot's thread"))
            .collect();
        let h = host.join();
        let truth = h.truth.as_ref().expect("recorded");
        for (n, b) in reports.iter().enumerate() {
            let w = b.welcome.as_ref().expect("welcomed");
            assert_eq!(w.map, "FRE2");
            assert_eq!(w.mwm_hash, mwm_hash);
            assert_eq!(w.seats.len(), 2, "{case}: the welcome lists the seats");
            let p = b
                .prediction
                .as_ref()
                .unwrap_or_else(|| panic!("{case}: Pilot{n} predicted"));
            println!(
                "{case}: Pilot{n} slot {}: {}",
                w.slot,
                bot::prediction_summary(p, b.flown)
            );
            let own = truth.pilot_mechs[usize::from(w.slot)];
            let hits: BTreeSet<Tick> = truth
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Impact(i) if i.target == Some(own) => Some(i.tick),
                    _ => None,
                })
                .collect();
            let unexplained: Vec<_> = p
                .corrections
                .iter()
                .filter(|c| {
                    c.repeats == 0
                        && hits
                            .range(c.since.saturating_sub(1)..c.correction.tick)
                            .next()
                            .is_none()
                })
                .collect();
            assert!(
                p.stats.compared > 1_000,
                "{case}: Pilot{n} compared {}",
                p.stats.compared
            );
            assert!(
                unexplained.is_empty(),
                "{case}: Pilot{n}'s corrections with no cause: {unexplained:?}"
            );
        }
    }
}

/// A flight made for the alignment: the torso wound out to `pan` of its
/// limit from the start, **Align legs to torso** pressed at 20 s for a
/// frame's three ticks, the pan left where it was for ten seconds more (a
/// client that has not heard yet, at its worst), then centred, then wound
/// the other way.
fn alignment_flight(pan: f32, throttle: f32) -> Flight {
    use mercs_app::input::ActionState;
    let mut flight = flight_named(FLIGHTS[0]);
    let at = |seconds: f64| (seconds * 181.0) as i32;
    let held = ActionState {
        throttle,
        torso_pan: pan,
        ..ActionState::default()
    };
    flight.actions = vec![
        (0, held.into()),
        (
            at(20.0),
            ActionState {
                feet_to_torso: true,
                ..held
            }
            .into(),
        ),
        (at(20.0) + 3, held.into()),
        (
            at(30.0),
            ActionState {
                torso_pan: 0.0,
                ..held
            }
            .into(),
        ),
        (
            at(32.0),
            ActionState {
                torso_pan: -pan / 3.0,
                ..held
            }
            .into(),
        ),
    ];
    flight.inputs.clear();
    flight.checkpoints.clear();
    flight.end_tick = at(40.0);
    flight
}

/// **Two pilots align their legs, and the server and each prediction
/// agree** (item 21, protocol 29): on a clear loopback and a lossy one,
/// each pilot's press reaches the server once, the server's Mech turns its
/// legs under a torso that keeps its facing and ends with the pan at zero,
/// the stale pan the client goes on sending for ten seconds does not twist
/// it back, the pan is the pilot's again afterwards, and the client's
/// prediction of all of it needs no correction the link or a hit does not
/// explain.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
fn two_pilots_align_their_legs_and_the_prediction_agrees() {
    let bytes = archive();
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let archive = std::sync::Arc::new(bytes.clone());
    let degrees = |radians: f64| (radians.to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
    let turned = |a: f64, b: f64| (b - a + 540.0).rem_euclid(360.0) - 180.0;
    let band = f64::from(mercs_sim::movement::FEET_TO_TORSO_DEAD_BAND);
    for link in ["", CONDITIONED] {
        let case = format!("FRE2 aligned '{link}'");
        let (host, _) = host_on_map(&bytes, "FRE2", 2);
        let mut bots = Vec::new();
        for (n, (pan, throttle)) in [(0.6f32, 0.0f32), (-0.5, 0.5)].into_iter().enumerate() {
            let mut config = bot_config(&host, &bytes, &format!("Pilot{n}"), link);
            config.flight = Some(alignment_flight(pan, throttle));
            config.seconds = 38.0;
            config.predict = Some(archive.clone());
            config.archive_path = Some(PathBuf::from(&prj));
            bots.push(std::thread::spawn(move || {
                bot::run(&config).expect("the pilot flies")
            }));
            std::thread::sleep(Duration::from_millis(500));
        }
        let reports: Vec<BotReport> = bots
            .into_iter()
            .map(|t| t.join().expect("a pilot's thread"))
            .collect();
        let h = host.join();
        let truth = h.truth.as_ref().expect("recorded");
        for (n, b) in reports.iter().enumerate() {
            let w = b.welcome.as_ref().expect("welcomed");
            let slot = usize::from(w.slot);
            let own = truth.pilot_mechs[slot];
            // The press as the server stepped it.
            let stepped = &truth.stepped[&slot];
            let presses: Vec<Tick> = stepped
                .iter()
                .filter(|(_, input, _)| input.feet_to_torso)
                .map(|(tick, _, _)| *tick)
                .collect();
            assert!(
                !presses.is_empty() && presses.len() <= 6,
                "{case}: Pilot{n}'s press reached the server: {presses:?}"
            );
            let press = presses[0];
            // The Mech as the server had it at each tick: the legs'
            // heading and the torso's yaw against them, in degrees.
            // (The host records a tick each snapshot: the first at or
            // after the one asked for.)
            let pose = |tick: Tick| {
                let (_, recorded) = truth.ticks.range(tick..tick + 12).next()?;
                let state = recorded.actors.get(&own)?;
                Some((
                    degrees(quant::HEADING.dequantise(u32::from(state.heading))),
                    degrees(quant::TORSO_ANGLE.dequantise(u32::from(state.torso_yaw))),
                ))
            };
            let (heading0, yaw0) = pose(press).expect("the Mech at the press");
            assert!(yaw0.abs() > 20.0, "{case}: Pilot{n}'s torso is out: {yaw0}");
            let arrived = (press..press + 181 * 9)
                .find(|t| pose(*t).is_some_and(|(_, yaw)| yaw.abs() < 0.1))
                .unwrap_or_else(|| panic!("{case}: Pilot{n}'s legs never arrived"));
            let (heading1, _) = pose(arrived).unwrap();
            let legs = turned(heading0, heading1);
            assert!(
                (legs.abs() - yaw0.abs()).abs() < band + 1.0,
                "{case}: Pilot{n}'s legs turned {legs} under a torso {yaw0} out"
            );
            // The torso's facing through the turn, whichever way the wire
            // counts the yaw against the heading: one of the two holds.
            let drift = |sign: f64| {
                (press..=arrived)
                    .filter_map(pose)
                    .map(|(heading, yaw)| {
                        turned(heading0 + sign * yaw0, heading + sign * yaw).abs()
                    })
                    .fold(0.0f64, f64::max)
            };
            let swung = drift(1.0).min(drift(-1.0));
            assert!(
                swung <= band + 1.0,
                "{case}: Pilot{n}'s torso swung {swung} during the turn"
            );
            // The client goes on sending its old pan for ten seconds: the
            // torso stays over the legs until it centres, then answers.
            let stale_until = press + 181 * 9;
            for tick in arrived..stale_until {
                if let Some((_, yaw)) = pose(tick) {
                    assert!(
                        yaw.abs() < 0.1,
                        "{case}: Pilot{n}'s torso twisted back to {yaw} at tick {tick}"
                    );
                }
            }
            let last = (press + 181 * 15..press + 181 * 16)
                .rev()
                .find_map(pose)
                .expect("the Mech near the end");
            assert!(
                last.1.abs() > 5.0 && last.1.signum() != yaw0.signum(),
                "{case}: Pilot{n}'s pan is his again: {} after {yaw0}",
                last.1
            );
            // The prediction through all of it.
            let p = b
                .prediction
                .as_ref()
                .unwrap_or_else(|| panic!("{case}: Pilot{n} predicted"));
            let hits: BTreeSet<Tick> = truth
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Impact(i) if i.target == Some(own) => Some(i.tick),
                    _ => None,
                })
                .collect();
            let unexplained: Vec<_> = p
                .corrections
                .iter()
                .filter(|c| {
                    c.repeats == 0
                        && hits
                            .range(c.since.saturating_sub(1)..c.correction.tick)
                            .next()
                            .is_none()
                })
                .collect();
            println!(
                "{case}: Pilot{n} slot {slot}: press at {press} ({} ticks stepped with it), legs turned {legs:.1} in {} ticks, torso swung {swung:.2}; {}",
                presses.len(),
                arrived - press,
                bot::prediction_summary(p, b.flown)
            );
            assert!(
                p.stats.compared > 1_000,
                "{case}: Pilot{n} compared {}",
                p.stats.compared
            );
            assert!(
                unexplained.is_empty(),
                "{case}: Pilot{n}'s corrections with no cause: {unexplained:?}"
            );
        }
    }
}
