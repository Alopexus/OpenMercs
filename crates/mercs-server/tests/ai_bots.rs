//! **AI bots seated by the server** (ADR 0269): `mercs-server --ai-bots N`
//! seats N AI bots after the pilots of a free-for-all match, each named,
//! scoring, regenerating under the match's option and fighting as ADR 0113's
//! D11 and `RULE` 136 have it; without the option a server seats as before.
//!
//! Archive test: `MERCS_PRJ` names the archive. Run it in release, alone
//! (it holds a 182 Hz match and a 60 Hz pilot to the clock):
//!
//! ```text
//! cargo test --release -p mercs-server --test ai_bots -- --ignored --nocapture
//! ```

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::Event;
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::Admin;
use mercs_server::launch;
use mercs_session::flight_record::state_hash;

/// The control's first hundred ticks' hash, with no bot: three pilots on
/// FRE2, each a Catapult, standing still (measured 2026-12-10, lane
/// serverbots, with the option built; the same assembly as before it, which
/// `assemble_map` still is).
const NO_BOTS_HASH: u64 = 0x969e_c8cf_3af5_7cb1;

/// One bot as the status's `bots:` line gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BotSeen {
    whole: bool,
    on: u32,
    kills: i32,
}

/// The status's `bots:` line, read: its tick and each bot in order.
fn read_bots_line(line: &str) -> Option<(u32, Vec<BotSeen>)> {
    let rest = line.strip_prefix("bots: ")?;
    let (bots, tick) = rest.rsplit_once(" (tick ")?;
    let tick = tick.trim_end_matches(')').parse().ok()?;
    let seen = bots
        .split("; ")
        .map(|bot| {
            let words: Vec<&str> = bot.split(' ').collect();
            let after = |word: &str| {
                words
                    .iter()
                    .position(|w| *w == word)
                    .and_then(|i| words.get(i + 1))
                    .copied()
            };
            Some(BotSeen {
                whole: words.contains(&"whole"),
                on: after("on")?.parse().ok()?,
                kills: after("kills")?.parse().ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((tick, seen))
}

/// **A server's AI bots, whole in a served match**: the control first
/// (without `--ai-bots` the seats and the first hundred ticks are as
/// before), then a server started through `launch` with `--ai-bots 2`,
/// `--pilots 1` and `--regeneration` on FRE2, and one pilot on the loopback
/// who hunts Bot 1 while it fights Bot 2: he is welcomed to the only pilot
/// slot with the bots' seats named, draws both bots, and once his fire lands
/// on Bot 1 it turns on him (`RULE` 136); the board names both bots and
/// counts a bot's kill (the pilot is weakened late, so the next shot kills
/// him), and Bot 2, downed by the server's lever, is seated again under the
/// option.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_server_s_ai_bots_fight_score_regenerate_and_turn_on_the_pilot_who_hits_them() {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&prj).expect("the archive");
    let (map, _) = mercs_server::find_map(Path::new(&prj), "FRE2").expect("FRE2");
    let mechs = vec!["cat00std".to_owned()];

    // The control: no `--ai-bots`, the seats and the steps as before.
    let before = mercs_server::map_seats(&bytes, &map, 3, &mechs).expect("the seats");
    let seated = launch::map_seats(&bytes, &map, Some("3"), 0, &mechs, false).expect("seats");
    assert_eq!((seated.pilots, seated.bots.len()), (3, 0));
    assert_eq!(seated.seats, before, "no bot: the seats as before");
    let settings =
        mercs_server::match_settings(&bytes, &map.scene(), "cat00std", Ruleset::ENHANCED)
            .expect("the configuration");
    let hashes = |mut built: mercs_session::assembly::Assembled| {
        (0..100)
            .map(|_| {
                built.session.step_pilots(&[ActionState::default(); 3]);
                state_hash(&built.session.runtime)
            })
            .collect::<Vec<u64>>()
    };
    let with_option = hashes(
        mercs_session::net_game::assemble_match(
            &bytes,
            &settings,
            &map,
            &seated.seats,
            &seated.bots,
        )
        .expect("FRE2 seats three"),
    );
    let as_before = hashes(
        mercs_session::net_game::assemble_map(&bytes, &settings, &map, &before)
            .expect("FRE2 seats three"),
    );
    println!("no bots: tick 100's hash {:#018x}", with_option[99]);
    assert_eq!(with_option, as_before, "no bot: every tick as before");
    assert_eq!(
        with_option[99], NO_BOTS_HASH,
        "no bot: tick 100 as measured"
    );

    // The seats with two bots: the pilot's slot first, the bots last, named.
    let seated = launch::map_seats(&bytes, &map, Some("1"), 2, &mechs, false).expect("seats");
    assert_eq!((seated.pilots, seated.bots.clone()), (1, vec![1, 2]));
    let labels: Vec<&str> = seated.seats.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["Pilot 0", "Bot 1", "Bot 2"]);
    assert!(
        launch::map_seats(&bytes, &map, Some("15"), 2, &mechs, false).is_err(),
        "a match seats sixteen"
    );
    // The wire ids, from the same assembly the server makes.
    let built = mercs_session::net_game::assemble_match(
        &bytes,
        &settings,
        &map,
        &seated.seats,
        &seated.bots,
    )
    .expect("FRE2 seats a pilot and two bots");
    let runtime = &built.session.runtime;
    let pilot = runtime.shot_source(0);
    let bot_ids: Vec<u32> = runtime
        .bots
        .iter()
        .map(|b| runtime.ai_shot_source(b.ai))
        .collect();
    println!("pilot {pilot}, bots {bot_ids:?}");
    let (bot1, bot2) = (bot_ids[0], bot_ids[1]);

    let args = launch::options(
        [
            "--map",
            "FRE2",
            "--ai-bots",
            "2",
            "--pilots",
            "1",
            "--mech",
            "cat00std",
            "--regeneration",
            "--name",
            "AI bots test",
            "--bind",
            "127.0.0.1",
            "--port",
            "0",
            "--discovery-port",
            "0",
            "--relief-warm",
            "0",
            "--fresh-cert",
            "--no-bans",
            "--seconds",
            "90",
            "--kill",
            &format!("{bot2}@60"),
            "--weaken",
            &format!("{pilot}@70"),
        ]
        .map(str::to_owned),
    )
    .unwrap();
    let started = launch::start(&args).expect("the server starts");
    let handle = Arc::new(started.handle);
    // The bots as the console's status gives them, ten times a second.
    let done = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (handle, done) = (Arc::clone(&handle), Arc::clone(&done));
        std::thread::spawn(move || {
            let mut seen = Vec::new();
            while !done.load(Ordering::Relaxed) && !handle.is_finished() {
                for line in handle.admin(Admin::Status) {
                    if let Some(bots) = read_bots_line(&line) {
                        seen.push(bots);
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            seen
        })
    };
    let mut config = BotConfig::new(
        handle.local_addr(),
        "Hunter",
        mercs_server::archive_hash(&bytes),
    );
    config.fingerprint = Some(handle.fingerprint());
    config.predict = Some(Arc::new(bytes.clone()));
    config.archive_path = Some(prj.clone().into());
    config.seconds = 80.0;
    config.record = true;
    config.regenerate = true;
    config.seek = Some(1.0);
    config.hunt = Some(bot1);
    let report = bot::run(&config).expect("the pilot flies");
    done.store(true, Ordering::Relaxed);
    let seen = watcher.join().expect("the status");
    handle.stop();
    let host = Arc::into_inner(handle).expect("the host's handle").join();

    // Welcomed to the only pilot slot, every seat named.
    let welcome = report.welcome.as_ref().expect("welcomed");
    assert_eq!((welcome.slot, welcome.pilot_slots), (0, 1));
    let labels: Vec<&str> = welcome.seats.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["Pilot 0", "Bot 1", "Bot 2"]);
    // He draws both bots.
    for id in [bot1, bot2] {
        assert!(
            report
                .drawn
                .iter()
                .any(|(_, drawn)| drawn.iter().any(|d| d.id == id)),
            "the pilot draws actor {id}"
        );
    }
    // What he was told was fired and struck, by shooter (and target).
    let mut fired = std::collections::BTreeMap::<u32, usize>::new();
    let mut struck = std::collections::BTreeMap::<(u32, Option<u32>), usize>::new();
    for event in &report.delivered {
        match event {
            Event::Fire(f) => *fired.entry(f.shooter).or_default() += 1,
            Event::Impact(i) => *struck.entry((i.shooter, i.target)).or_default() += 1,
            _ => {}
        }
    }
    println!("fired by shooter {fired:?}; impacts by (shooter, target) {struck:?}");
    // Where his first misses fell, against Bot 1 and himself drawn then.
    let at = |tick: f64, id: u32| {
        report
            .drawn
            .iter()
            .min_by(|a, b| (a.0 - tick).abs().total_cmp(&(b.0 - tick).abs()))
            .and_then(|(_, drawn)| drawn.iter().find(|d| d.id == id))
            .map(|d| d.pose.position)
    };
    for i in report
        .delivered
        .iter()
        .filter_map(|e| match e {
            Event::Impact(i) if i.shooter == pilot && i.target.is_none() => Some(i),
            _ => None,
        })
        .step_by(15)
        .take(10)
    {
        let p = i.position.map(|c| mercs_net::quant::POSITION.dequantise(c));
        println!(
            "his miss at tick {} at {p:?}; Bot 1 {:?}",
            i.tick,
            at(f64::from(i.tick), bot1)
        );
    }
    // His first fire that lands on Bot 1, and Bot 1 on him from then.
    let hits: Vec<u32> = report
        .delivered
        .iter()
        .filter_map(|e| match e {
            Event::Impact(i) if i.shooter == pilot && i.target == Some(bot1) => Some(i.tick),
            _ => None,
        })
        .collect();
    println!(
        "his hits on Bot 1: {} from tick {:?}; {} status lines",
        hits.len(),
        hits.first(),
        seen.len()
    );
    let first_hit = *hits.first().expect("his fire lands on Bot 1");
    let before_hit: Vec<&BotSeen> = seen
        .iter()
        .filter(|(tick, _)| *tick < first_hit)
        .map(|(_, bots)| &bots[0])
        .collect();
    println!("Bot 1 before his first hit: {:?}", before_hit.last());
    assert!(
        before_hit.last().is_some_and(|b| b.whole && b.on == bot2),
        "Bot 1 fights Bot 2 when his first hit lands"
    );
    let turned = seen
        .iter()
        .find(|(tick, bots)| *tick >= first_hit && bots[0].on == pilot)
        .map(|(tick, _)| *tick);
    println!("Bot 1 on him at tick {turned:?}");
    assert!(
        turned.is_some_and(|t| t - first_hit <= 182 + 40),
        "Bot 1 turns on him within a second of his first hit"
    );
    // Bot 2 downed, then seated again under the match's option.
    let down = seen
        .iter()
        .find(|(_, bots)| !bots[1].whole)
        .map(|(tick, _)| *tick)
        .expect("Bot 2 goes down");
    let again = seen
        .iter()
        .find(|(tick, bots)| *tick > down && bots[1].whole)
        .map(|(tick, _)| *tick);
    println!("Bot 2 down at tick {down}, whole again at {again:?}");
    let again = again.expect("Bot 2 is seated again");
    let wait = i64::from(again) - i64::from(down);
    let after = i64::from(mercs_sim::mission_runtime::BOT_REGENERATE_TICKS);
    assert!(
        (after - 40..=after + 40).contains(&wait),
        "Bot 2 stands again at the regeneration's time ({wait} ticks)"
    );
    // The board: both bots named, and a bot's kill counted.
    let board = &host.scores;
    println!("the board: {:?}", board.players);
    for (slot, name) in [(1, "Bot 1"), (2, "Bot 2")] {
        assert!(
            board
                .players
                .iter()
                .any(|l| l.slot == slot && l.name == name),
            "the board names {name}"
        );
    }
    assert!(
        board
            .players
            .iter()
            .any(|l| l.slot >= 1 && l.kills >= 1 && l.score >= 1),
        "a bot's kill is on the board"
    );
}
