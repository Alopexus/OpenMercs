//! **Joining and leaving, second half** (ADR 0114, *group 3b*): a stalled
//! pilot's input neutral and the pilot marked silent after the original's
//! 910 units, his slot kept for his identity for a grace period. And
//! (ADR 0127) a leaver's Mech standing through the grace, his again if he
//! rejoins, destroyed with no attacker when it runs out, his entry closed
//! and kept for the report, and the slot's next pilot seated afresh.
//! Loopback only; the archive is `MERCS_PRJ`.

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{HandshakeTerms, InputState, PilotEnding, Presence, RefuseReason, Tick};
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::{self, HostConfig, SILENT_AFTER, STALL_HOLD};
use mercs_session::flight_record::Flight;

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// The standard run's Catapult on bet1scn1: full throttle from 9 s.
fn flight() -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    Flight::load(&path).expect("the standard run's flight")
}

/// A host on the loopback over a net game on bet1scn1 with `pilots` pilot
/// slots, recording, changed by `with`.
fn host_with(bytes: &[u8], pilots: usize, with: impl FnOnce(&mut HostConfig)) -> host::HostHandle {
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED)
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
    config.map = SCENE.to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    config.record = true;
    config.log = true;
    with(&mut config);
    host::start(config, session).expect("the host starts")
}

fn bot_config(host: &host::HostHandle, bytes: &[u8], name: &str) -> BotConfig {
    let mut c = BotConfig::new(host.local_addr(), name, mercs_server::archive_hash(bytes));
    c.fingerprint = Some(host.fingerprint());
    c.log = true;
    c.record = true;
    c
}

/// The longest run of ticks the server stepped with a pilot's input
/// repeated (none of his own arrived in time): its first tick and length.
/// (The bot's own record has no gap: it stamps every tick it skipped once
/// it sends again.)
fn longest_repeat(stepped: &[(Tick, InputState, bool)]) -> (Tick, Tick) {
    let mut best = (0, 0);
    let mut run: Option<(Tick, Tick)> = None;
    for &(tick, _, repeated) in stepped {
        run = match (repeated, run) {
            (false, _) => None,
            (true, None) => Some((tick, 1)),
            (true, Some((from, n))) => Some((from, n + 1)),
        };
        if let Some(r) = run
            && r.1 > best.1
        {
            best = r;
        }
    }
    best
}

/// **A pilot who stops sending** (the bot quiet from 12 s to 19 s, its
/// connection kept; its flight walks from 9 s): the server repeats his held input for
/// [`STALL_HOLD`] ticks, then steps him neutral; after [`SILENT_AFTER`]
/// ticks with nothing heard he is marked silent (the simulation's bits
/// written), and his first input after the quiet clears it. The control:
/// before the quiet his input is his own and nobody is silent.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_stalled_pilot_goes_neutral_then_silent_and_is_heard_again() {
    let bytes = archive();
    let host = host_with(&bytes, 1, |_| {});
    let mut config = bot_config(&host, &bytes, "Stall");
    config.flight = Some(flight());
    config.seconds = 22.0;
    config.quiet = 12.0..19.0;
    let b = bot::run(&config).expect("the bot flies");
    std::thread::sleep(Duration::from_millis(200));
    host.stop();
    let h = host.join();

    let truth = h.truth.expect("the truth");
    let stepped = &truth.stepped[&0];
    let (gap_from, gap) = longest_repeat(stepped);
    println!(
        "the bot's quiet at the server: ticks {gap_from}.. ({gap} ticks); {} inputs sent",
        b.sent.len()
    );
    assert!(
        (1_100..1_500).contains(&gap),
        "a quiet of about seven seconds, not {gap} ticks"
    );
    println!("silences: {:?}", h.silences);
    let [on, off] = h.silences[..] else {
        panic!("one silence and one hearing again: {:?}", h.silences);
    };
    assert!(on.silent && on.written && on.pilot == 0, "{on:?}");
    assert!(!off.silent && off.written && off.pilot == 0, "{off:?}");
    // His last packet arrived before the first tick it did not cover (his
    // input clock leads the server by the link and the margin): 910 ticks
    // after the packet, within some slack for that lead.
    let after = on.tick as i64 - gap_from as i64;
    assert!(
        (SILENT_AFTER as i64 - 120..=SILENT_AFTER as i64 + 30).contains(&after),
        "silent {after} ticks after his last input's tick, not about {SILENT_AFTER}"
    );
    assert!(
        off.tick >= gap_from + gap - 120 && off.tick <= gap_from + gap + 120,
        "heard again at {} near the quiet's end {}",
        off.tick,
        gap_from + gap
    );

    // Before the quiet: his own input, none of it neutral for a stall.
    let before: Vec<_> = stepped.iter().filter(|s| s.0 + 60 < gap_from).collect();
    assert!(
        before.iter().any(|s| s.1.throttle != 0.0),
        "he walked before the quiet"
    );
    // In the quiet, past the hold: neutral, repeated.
    let held_to = gap_from + STALL_HOLD + 120;
    let quiet: Vec<_> = stepped
        .iter()
        .filter(|s| s.0 > held_to && s.0 + 120 < gap_from + gap)
        .collect();
    assert!(
        quiet.len() > 800,
        "the quiet's ticks were stepped: {}",
        quiet.len()
    );
    for (tick, input, repeated) in &quiet {
        assert!(*repeated, "tick {tick} stepped his own input in the quiet");
        assert_eq!(*input, InputState::default(), "tick {tick} not neutral");
    }
    // The hold before it: his last input repeated, not yet neutral.
    let held: Vec<_> = stepped
        .iter()
        .filter(|s| s.0 > gap_from + 30 && s.0 + 30 < gap_from + STALL_HOLD)
        .collect();
    assert!(
        held.iter().all(|s| s.2) && held.iter().any(|s| s.1.throttle != 0.0),
        "the hold repeats his held throttle"
    );
}

/// A bot named `name` for `seconds`, its identity `identity`'s file (or a
/// fresh one), run on its own thread after `delay`.
fn bot_after(
    host: &host::HostHandle,
    bytes: &[u8],
    name: &str,
    seconds: f64,
    identity: Option<&Path>,
    delay: f64,
) -> std::thread::JoinHandle<bot::BotReport> {
    let mut config = bot_config(host, bytes, name);
    config.seconds = seconds;
    config.identity = identity.map(Path::to_path_buf);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(delay));
        bot::run(&config).expect("the bot runs")
    })
}

fn slot_of(b: &bot::BotReport) -> Option<u8> {
    b.welcome.as_ref().map(|w| w.slot)
}

/// **A leaver** (Ann, slot 0, leaving after 4 s): his Mech stands where
/// he left it through his grace (ADR 0127), never down, and nobody
/// scores; the other pilot's board says he is gone; his slot is kept for
/// his identity: a newcomer (Cid) is seated in slot 2, not his, another
/// identity under his name is refused, and his own identity rejoining
/// (under his name) is seated in slot 0 again, in his standing Mech.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_leavers_mech_stands_and_his_slot_is_kept_for_him() {
    let bytes = archive();
    let host = host_with(&bytes, 3, |_| {});
    let key = std::env::temp_dir().join(format!("mercs-leaving-{}.key", std::process::id()));
    let _ = std::fs::remove_file(&key);
    let ann = bot_after(&host, &bytes, "Ann", 4.0, Some(&key), 0.0);
    let bob = bot_after(&host, &bytes, "Bob", 20.0, None, 1.0);
    let cid = bot_after(&host, &bytes, "Cid", 3.0, None, 8.0);
    let fake = bot_after(&host, &bytes, "Ann", 2.0, None, 9.0);
    let again = bot_after(&host, &bytes, "Ann", 4.0, Some(&key), 12.0);
    let (ann, bob, cid, fake, again) = (
        ann.join().unwrap(),
        bob.join().unwrap(),
        cid.join().unwrap(),
        fake.join().unwrap(),
        again.join().unwrap(),
    );
    std::thread::sleep(Duration::from_millis(300));
    host.stop();
    let h = host.join();
    let _ = std::fs::remove_file(&key);

    assert_eq!(slot_of(&ann), Some(0), "Ann first");
    assert_eq!(slot_of(&bob), Some(1));
    assert_eq!(slot_of(&cid), Some(2), "not the slot kept for Ann");
    let refusal = fake.refusal.as_ref().expect("another identity as Ann");
    assert_eq!(refusal.reason, RefuseReason::BadName, "{refusal:?}");
    assert_eq!(slot_of(&again), Some(0), "Ann's identity rejoins her slot");

    println!("departures {:?}, rejoins {:?}", h.departures, h.rejoins);
    let (p, left, destroyed) = h.departures[0];
    assert_eq!((p, destroyed), (0, false), "her Mech stands");
    assert_eq!(h.rejoins.len(), 1);
    let (p, back) = h.rejoins[0];
    assert_eq!(p, 0);
    assert!(h.expiries.is_empty(), "{:?}", h.expiries);
    assert!(h.fresh_seats.is_empty(), "{:?}", h.fresh_seats);
    // Her Mech never down, and where she left it when she came back.
    let truth = h.truth.expect("the truth");
    let endings = truth.endings.get(&0).cloned().unwrap_or_default();
    println!("pilot 0's endings: {endings:?}");
    assert!(
        endings.iter().all(|&(_, e)| e == PilotEnding::Flying),
        "pilot 0 stands: {endings:?}"
    );
    let mech = truth.pilot_mechs[0];
    let at = |t: Tick| truth.positions.range(t..).next().map(|(_, p)| p[&mech]);
    let (gone, again) = (at(left).unwrap(), at(back).unwrap());
    let moved = ((gone[0] - again[0]).powi(2) + (gone[2] - again[2]).powi(2)).sqrt();
    println!("her Mech at {gone:?} as she left, {again:?} as she came back: {moved:.2} apart");
    assert!(moved < 1.0, "it stood where she left it: {moved}");
    // Nobody scored for it.
    for line in &h.scores.players {
        assert_eq!(line.score, 0, "{line:?}");
    }
    // Bob's boards: Ann here, gone, here again.
    let seen: Vec<Presence> = bob
        .scores
        .iter()
        .filter_map(|b| b.line(0).map(|l| l.presence))
        .fold(Vec::new(), |mut v, p| {
            if v.last() != Some(&p) {
                v.push(p);
            }
            v
        });
    println!("Bob saw Ann: {seen:?}");
    assert!(
        seen.windows(3)
            .any(|w| w == [Presence::Here, Presence::Gone, Presence::Here]),
        "{seen:?}"
    );
}

/// **The kept slot is freed after its grace** (two seconds here; ADR
/// 0127): Ann's Mech stands through it and is destroyed with no attacker
/// as it runs out, her entry is closed and kept on the board as left
/// early; a newcomer after it is seated in her slot, under her name, in a
/// Mech of his own (flying, at the slot's start), with a line of his own.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_kept_slot_is_freed_after_its_grace() {
    let bytes = archive();
    let host = host_with(&bytes, 2, |c| c.rejoin_grace = Duration::from_secs(2));
    let ann = bot_after(&host, &bytes, "Ann", 3.0, None, 0.0);
    let bob = bot_after(&host, &bytes, "Ann", 2.0, None, 7.0);
    let (ann, bob) = (ann.join().unwrap(), bob.join().unwrap());
    std::thread::sleep(Duration::from_millis(300));
    host.stop();
    let h = host.join();
    assert_eq!(slot_of(&ann), Some(0));
    assert_eq!(slot_of(&bob), Some(0), "the slot free again, and the name");
    assert!(h.rejoins.is_empty());
    println!(
        "departures {:?}, expiries {:?}, fresh seats {:?}",
        h.departures, h.expiries, h.fresh_seats
    );
    let (_, left, destroyed) = h.departures[0];
    assert!(!destroyed, "her Mech stands through the grace");
    let (p, expired, destroyed) = h.expiries[0];
    assert_eq!((p, destroyed), (0, true));
    let grace = (2.0 * mercs_server::world_view::TICKS_PER_SECOND).round() as Tick;
    assert!(
        expired > left + grace && expired <= left + grace + 2,
        "{left} {expired}"
    );
    let (p, seated) = h.fresh_seats[0];
    assert!(p == 0 && seated > expired);
    let truth = h.truth.expect("the truth");
    let endings = truth.endings.get(&0).cloned().unwrap_or_default();
    println!("pilot 0's endings: {endings:?}");
    let down = endings
        .iter()
        .find(|&&(_, e)| e != PilotEnding::Flying)
        .expect("her Mech destroyed")
        .0;
    assert!(down >= expired, "standing until the grace ran out: {down}");
    assert!(
        endings
            .iter()
            .any(|&(t, e)| t >= seated && e == PilotEnding::Flying),
        "the newcomer flies: {endings:?}"
    );
    let mech = truth.pilot_mechs[0];
    let start = truth.positions.values().next().unwrap()[&mech];
    let fresh = truth.positions.range(seated + 1..).next().unwrap().1[&mech];
    assert!(
        (start[0] - fresh[0]).abs() < 1.0 && (start[2] - fresh[2]).abs() < 1.0,
        "at the slot's start: {start:?} {fresh:?}"
    );
    // The board: the newcomer's live line and Ann's closed one, nobody
    // scoring.
    let board = &h.scores;
    println!("the last board: {board:?}");
    let closed: Vec<_> = board
        .players
        .iter()
        .filter(|l| l.presence == Presence::Left)
        .collect();
    assert_eq!(closed.len(), 1, "{board:?}");
    assert_eq!((closed[0].slot, closed[0].name.as_str()), (0, "Ann"));
    assert_eq!(board.line(0).map(|l| l.presence), Some(Presence::Gone));
}

/// **The end inside a leaver's grace** (the owner's flight of 2026-11-03:
/// `end` typed while Bot1's slot was still kept, and the result read
/// "Bot1", not "Bot1 (left early)"): Ann leaves at 3 s with her 60 s
/// grace before her, the host ends the match at 8 s, and the board the
/// other pilot (Bob) last had before the end, the host's last and the
/// final line all have her closed line, `Left`, his live one here.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_end_inside_a_leavers_grace_says_she_left_early() {
    let bytes = archive();
    let host = host_with(&bytes, 2, |c| c.end_after = Some(Duration::from_secs(8)));
    let ann = bot_after(&host, &bytes, "Ann", 3.0, None, 0.0);
    let bob = bot_after(&host, &bytes, "Bob", 20.0, None, 0.5);
    let (ann, bob) = (ann.join().unwrap(), bob.join().unwrap());
    let h = host.join();
    assert_eq!(slot_of(&ann), Some(0));
    assert_eq!(slot_of(&bob), Some(1));
    assert!(h.ended.is_some(), "the host ended the match");
    let (_, left, destroyed) = h.departures[0];
    assert!(!destroyed, "inside her grace");
    let (_, ended) = h.ended.unwrap();
    assert!(
        left < ended && h.expiries.is_empty(),
        "the end inside her grace"
    );
    assert!(bob.match_ended.is_some(), "Bob was told of the end");
    let bob_last = bob.scores.last().expect("Bob's boards");
    println!("Bob's last board: {bob_last:?}; the host's: {:?}", h.scores);
    assert_eq!(bob_last, &h.scores, "the end's board reached Bob");
    let lines: Vec<_> = bob_last
        .players
        .iter()
        .map(|l| (l.slot, l.name.as_str(), l.presence))
        .collect();
    assert_eq!(
        lines,
        vec![(1, "Bob", Presence::Here), (0, "Ann", Presence::Left)]
    );
}
