//! **`mercs-bot`**: headless clients that fly a recorded flight through a
//! server (ADR 0112, *The server and its bots*).
//!
//! ```text
//! mercs-bot (--server <host[:port]> | --find <seconds>) [--fingerprint <hex>]
//!           [--prj <MW2.PRJ>] [--flight <flight.json>] [--seconds 30]
//!           [--count 1] [--name Bot] [--link latency=75ms,jitter=10ms,loss=2%]
//!           [--predict] [--regenerate] [--eject <seconds>[,<seconds>...]]
//!           [--quiet <from>-<to>] [--identity <file>] [--seek <throttle>]
//!           [--mech <configuration>] [--password <the server's>]
//!           [--packages <folder>[;<folder>...]]
//! ```
//!
//! `--seek 1`: with `--predict`, each bot walks into the nearest other
//! actor drawn at that throttle and keeps pushing (a self-test's lever:
//! a Mech that rams, ADR 0136).
//!
//! `--mech tbr00std`: the Mech each bot asks for in its hello (ADR 0141);
//! the server seats it in a free slot that flies it, else its own choice.
//!
//! `--quiet 20-27`: a stalled client: from 20 s to 27 s into its flight the
//! bot sends nothing, its connection kept (the server marks it silent
//! after 910 ticks). `--identity <file>`: its identity is kept in that
//! file, so a second run is the same player rejoining (one bot only).
//!
//! `--find` looks for a server with LAN discovery for that many seconds
//! and connects to the first found, pinning its fingerprint. Each bot
//! prints a line a second (bytes up and down, snapshots, events, the
//! inputs the server repeated, the interpolation's gaps) and a summary.
//! Several bots (`--count`) start a second apart, named `Bot1`, `Bot2`...
//!
//! `--predict`: each bot predicts its own Mech from the archive and
//! reconciles with the server's movement state (ADR 0112, *Prediction and
//! reconciliation*), printing each correction and a summary of them.
//! `--packages`: with `--predict`, its own folders of remade packages; the
//! terrain sheets a welcome names are read from them and installed in its
//! copy of the match, and its ready names what was installed (ADR 0251).
//!
//! `--regenerate`: a bot whose server offers it regeneration after its death
//! asks to be seated again. `--eject`: each bot ejects that many seconds
//! into its flight (an `Eject` order added to the flight at that tick, on
//! every loop of it), the way to a death that does not wait for a fight.

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_net::book::parse_address;
use mercs_net::discovery::{BrowserOptions, LanBrowser};
use mercs_net::identity::hex;
use mercs_server::bot::{self, BotConfig};
use mercs_server::cli::{self, Args};
use mercs_session::flight_record::{Flight, RecordedInput, SimInput};

/// Every option the bot takes (the module's usage): an argument it does
/// not name stops the bot (ADR 0143).
const USAGE: &str = "mercs-bot (--server <host[:port]> | --find <seconds>) [--fingerprint <hex>] [--prj <MW2.PRJ>] [--flight <flight.json>] [--seconds 30] [--count 1] [--name Bot] [--link latency=75ms,jitter=10ms,loss=2%] [--predict] [--regenerate] [--eject <seconds>[,<seconds>...]] [--quiet <from>-<to>] [--identity <file>] [--seek <throttle>] [--mech <configuration>] [--password <the server's>] [--packages <folder>[;<folder>...]]";

fn main() -> ExitCode {
    let args = match Args::from_env(&cli::options_from_usage(USAGE)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("mercs-bot: {e}");
            return ExitCode::from(2);
        }
    };
    if args.has("help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("mercs-bot: {e}");
            ExitCode::from(2)
        }
    }
}

/// The first server LAN discovery finds within `seconds`, at the first
/// address it plays at (`LanServer::join_addresses`: the IPv4 address that
/// answered, else the one its reply names): a server answers on IPv4
/// broadcast and on the IPv6 group, and the IPv6 group's reply (a
/// link-local address with its zone) may come first. Waits up to a second
/// more for an IPv4 address.
fn find(seconds: f64) -> Result<(SocketAddr, [u8; 32]), String> {
    let mut browser =
        LanBrowser::new(BrowserOptions::default()).map_err(|e| format!("discovery: {e}"))?;
    let started = Instant::now();
    let mut first_seen: Option<Instant> = None;
    while started.elapsed().as_secs_f64() < seconds {
        browser.tick(Instant::now());
        // A co-op lobby (ADR 0299) is no game a bot joins.
        if let Some(s) = browser.servers().into_iter().find(|s| !s.is_lobby()) {
            let seen = *first_seen.get_or_insert_with(Instant::now);
            let join = s.join_addresses();
            let game_addr = join[0];
            if !game_addr.is_ipv4() && seen.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            println!(
                "mercs-bot: found {:?} at {} in {:.0} ms (answered from {}, ping {:.2} ms; {} address(es): {:?}; plays on families {} at {:?}; joins at {:?}): map {}, {} of {} pilots, rules {}, protocol {}, build {}, fingerprint {}",
                s.info.name,
                game_addr,
                started.elapsed().as_secs_f64() * 1000.0,
                s.answered_from,
                s.ping.as_secs_f64() * 1000.0,
                s.addresses.len(),
                s.addresses,
                s.info.game_families,
                s.info.game_ips,
                join,
                s.info.map,
                s.info.players,
                s.info.slots,
                s.info.rules,
                s.info.protocol,
                s.info.build,
                hex(&s.info.fingerprint)
            );
            return Ok((game_addr, s.info.fingerprint));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("no server answered within {seconds} s"))
}

fn run(args: &Args) -> Result<bool, String> {
    let (archive_path, bytes) = cli::archive(args)?;
    let prj_hash = mercs_server::archive_hash(&bytes);
    let predict = args.has("predict").then(|| Arc::new(bytes));
    let (server, found_fingerprint) = match (args.get("server"), args.get("find")) {
        (Some(address), _) => (
            parse_address(address).map_err(|e| format!("--server {address}: {e}"))?,
            None,
        ),
        (None, Some(seconds)) => {
            let seconds: f64 = seconds.parse().map_err(|_| "--find <seconds>".to_owned())?;
            let (addr, fingerprint) = find(seconds)?;
            (addr, Some(fingerprint))
        }
        (None, None) => return Err("--server <host[:port]> or --find <seconds>".to_owned()),
    };
    let fingerprint = match args.get("fingerprint") {
        Some(text) => Some(cli::hash_from_hex(text)?),
        None => found_fingerprint,
    };
    let mut flight = match args.get("flight") {
        Some(path) => Some(Flight::load(std::path::Path::new(path))?),
        None => None,
    };
    if let Some(list) = args.get("eject") {
        let f = flight
            .as_mut()
            .ok_or_else(|| "--eject: with a --flight to add it to".to_owned())?;
        for at in list.split(',') {
            let seconds: f64 = at
                .parse()
                .map_err(|_| format!("--eject {list}: seconds, comma separated"))?;
            let tick = (seconds * 1e6 / mercs_app::SIMULATION_STEP_MICROSECONDS as f64) as i32;
            f.inputs.push(RecordedInput {
                tick,
                input: SimInput::Eject,
                pilot: 0,
            });
            f.end_tick = f.end_tick.max(tick + 1);
        }
        f.inputs.sort_by_key(|r| r.tick);
    }
    let link = args
        .get("link")
        .unwrap_or("")
        .parse()
        .map_err(|e| format!("--link: {e:?}"))?;
    let count: usize = args.num("count", 1)?;
    let name = args.get("name").unwrap_or("Bot");
    let mut config = BotConfig::new(server, name, prj_hash);
    config.fingerprint = fingerprint;
    config.link = link;
    config.flight = flight;
    config.seconds = args.num("seconds", 30.0)?;
    config.log = true;
    config.predict = predict;
    config.archive_path = Some(std::path::PathBuf::from(archive_path));
    // Its own remade packages, for the sheets a welcome names (ADR 0251).
    config.packages = args
        .get("packages")
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    if !config.packages.is_empty() && config.predict.is_none() {
        return Err("--packages: with --predict, which installs them".to_owned());
    }
    config.regenerate = args.has("regenerate");
    if let Some(range) = args.get("quiet") {
        let bad = || format!("--quiet {range}: <from>-<to> in seconds");
        let (from, to) = range.split_once('-').ok_or_else(bad)?;
        config.quiet =
            from.parse::<f64>().map_err(|_| bad())?..to.parse::<f64>().map_err(|_| bad())?;
    }
    config.identity = args.get("identity").map(std::path::PathBuf::from);
    config.password = args.get("password").map(str::to_owned);
    if args.get("seek").is_some() {
        config.seek = Some(args.num("seek", 1.0)? as f32);
    }
    config.mech = args.get("mech").unwrap_or_default().to_owned();
    let bots: Vec<_> = (0..count.max(1))
        .map(|i| {
            let mut c = config.clone();
            if count > 1 {
                c.name = format!("{name}{}", i + 1);
            }
            std::thread::sleep(Duration::from_secs(u64::from(i > 0)));
            std::thread::spawn(move || (c.name.clone(), bot::run(&c)))
        })
        .collect();
    let mut ok = true;
    for b in bots {
        let (name, result) = b.join().map_err(|_| "a bot's thread panicked".to_owned())?;
        match result {
            Ok(r) => {
                let steady: Vec<_> = r.seconds.iter().skip(2).collect();
                let n = steady.len().max(1) as f64;
                let down = steady.iter().map(|s| s.bytes_down).sum::<u64>() as f64 / n / 1000.0;
                let up = steady.iter().map(|s| s.bytes_up).sum::<u64>() as f64 / n / 1000.0;
                match (&r.refusal, &r.welcome) {
                    (Some(refusal), _) => println!(
                        "mercs-bot: {name} refused: {} {}",
                        refusal.reason.explain(),
                        refusal.detail
                    ),
                    (None, Some(w)) => println!(
                        "mercs-bot: {name} {} slot {} for {:.1} s: connect {:.2} ms, {} snapshots ({} missed, {} undecodable), {} events, server repeated {} of its inputs, down {down:.2} KB/s up {up:.2} KB/s (steady), interpolation {:?}{}",
                        if r.watching { "watched as" } else { "flew" },
                        w.slot,
                        r.flown.as_secs_f64(),
                        r.connect_time.as_secs_f64() * 1000.0,
                        r.snapshots,
                        r.snapshots_missed,
                        r.decode_errors,
                        r.events,
                        r.repeated_at_server,
                        r.interp,
                        r.ended
                            .as_deref()
                            .map(|e| format!("; ended early: {e}"))
                            .unwrap_or_default()
                    ),
                    (None, None) => {
                        ok = false;
                        println!("mercs-bot: {name} ended before a welcome: {:?}", r.ended);
                    }
                }
                if let Some(p) = &r.prediction {
                    println!("mercs-bot: {name} {}", bot::prediction_summary(p, r.flown));
                }
                if !r.endings.is_empty() || r.match_ended.is_some() {
                    println!(
                        "mercs-bot: {name} endings {:?}; regenerations asked at ticks {:?}; match ended {:?}",
                        r.endings
                            .iter()
                            .map(|(at, tick, e)| format!("{e:?} at tick {tick} ({at:.1} s)"))
                            .collect::<Vec<_>>(),
                        r.regenerations_asked,
                        r.match_ended
                    );
                }
            }
            Err(e) => {
                ok = false;
                println!("mercs-bot: {name}: {e}");
            }
        }
    }
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bot_knows_the_options_it_reads() {
        let known = cli::options_from_usage(USAGE);
        let takes = |name: &str| known.iter().find(|o| o.name == name).map(|o| o.takes_value);
        for o in [
            "server",
            "find",
            "fingerprint",
            "prj",
            "flight",
            "seconds",
            "count",
            "name",
            "link",
            "eject",
            "quiet",
            "identity",
            "seek",
            "mech",
            "password",
            "packages",
        ] {
            assert_eq!(takes(o), Some(true), "--{o} takes a value: {known:?}");
        }
        for o in ["predict", "regenerate", "help"] {
            assert_eq!(takes(o), Some(false), "--{o} is a flag: {known:?}");
        }
        assert_eq!(known.len(), 19, "{known:?}");
        let e = Args::parse_known(
            ["--server", "127.0.0.1:47100", "--net-password", "mercs"].map(str::to_owned),
            &known,
        )
        .unwrap_err();
        assert!(e.contains("--net-password: no such option"), "{e}");
    }
}
