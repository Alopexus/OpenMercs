//! **A team game over the wire** (ADR 0142, the gaps brief's group 8): on
//! a team map four pilots fly in two squads; the server's `--fell` lever
//! destroys the statics one squad's goal binds (the other's base), and
//! every client is told the statics that fell, the winning squad's success
//! (the original's `SU`) and the match's end with that squad the winner.
//!
//! Archive tests: `MERCS_PRJ` names the archive, with `Missions\` beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test team -- --ignored --test-threads=1 --nocapture
//! ```

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{HandshakeTerms, MatchEnd};
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::host::{self, HostConfig};
use mercs_session::flight_record::Flight;
use mercs_session::net_game::MatchSettings;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn flight(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// A host on map `id` with `pilots` seats, the mode the map's, its team
/// game `team_game`, and `fell` squad's goal felled 8 s in.
fn host_on(bytes: &[u8], id: &str, pilots: usize, team_game: bool, fell: u8) -> host::HostHandle {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let (map, mwm_hash) = mercs_server::find_map(Path::new(&prj), id).expect("the map");
    let mechs = ["tbr00std".to_owned()];
    let seats = mercs_server::map_seats(bytes, &map, pilots, &mechs).expect("the seats");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "tbr00std", Ruleset::ENHANCED)
        .expect("the configuration")
        .with_options(mercs_sim::match_options::MatchOptions {
            team_game,
            ..Default::default()
        });
    let session = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the map assembles")
        .session;
    let terms = HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash,
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = map.id.clone();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.seats = mercs_server::welcome_seats(&seats);
    config.watchers = 0;
    config.log = true;
    config.fells = vec![(fell, Duration::from_secs(8))];
    // The control's end: the host's, should the goals not end it.
    config.end_after = Some(Duration::from_secs(30));
    host::start(config, session).expect("the host starts")
}

/// **On BAS1, squad B's goal felled**: each of four pilots is welcomed in
/// his squad (groups 0, 0, 1, 1) with the team game in his settings, hears
/// the statics that fell, squad B's first pilot's success (slot 2) and the
/// match's end with squad B the winner, long before the host's own end.
/// The control: the same match outside a team game ends by pilot 0's
/// group's star alone, with no success and no winner.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ"]
fn on_a_team_map_a_fallen_base_ends_the_match_with_its_winner() {
    let bytes = archive();
    for team_game in [true, false] {
        let host = host_on(&bytes, "BAS1", 4, team_game, 1);
        let mut bots = Vec::new();
        for n in 0..4 {
            let mut config = BotConfig::new(
                host.local_addr(),
                &format!("Pilot{n}"),
                mercs_server::archive_hash(&bytes),
            );
            config.fingerprint = Some(host.fingerprint());
            config.log = true;
            config.flight = Some(flight("enhanced"));
            config.seconds = 40.0;
            bots.push(std::thread::spawn(move || {
                bot::run(&config).expect("the pilot flies")
            }));
            std::thread::sleep(Duration::from_millis(300));
        }
        let reports: Vec<BotReport> = bots
            .into_iter()
            .map(|t| t.join().expect("a pilot's thread"))
            .collect();
        let h = host.join();
        println!("team game {team_game}: ended {:?}", h.ended);
        let (reason, tick) = h.ended.expect("the match ended");
        assert!(
            f64::from(tick) / mercs_server::world_view::TICKS_PER_SECOND < 25.0,
            "ended by the goals, not the host: tick {tick}"
        );
        let mut slots = Vec::new();
        for (n, b) in reports.iter().enumerate() {
            let w = b.welcome.as_ref().expect("welcomed");
            let settings = MatchSettings::decode(&w.launch).expect("the settings");
            println!(
                "team game {team_game}: Pilot{n} slot {} team {}, scenery {:?}, successes {:?}, ended {:?}",
                w.slot, w.team, b.scenery, b.successes, b.match_ended
            );
            slots.push((w.slot, w.team));
            assert_eq!(settings.options.team_game, team_game, "Pilot{n}'s settings");
            assert!(!b.scenery.is_empty(), "Pilot{n} told the statics that fell");
            if team_game {
                assert_eq!(
                    b.successes,
                    [2],
                    "Pilot{n}: squad B's first pilot succeeded"
                );
                assert_eq!(
                    b.match_ended,
                    Some(MatchEnd::Won(1)),
                    "Pilot{n} told the winner"
                );
            } else {
                assert!(
                    b.successes.is_empty(),
                    "Pilot{n}: no success outside a team game"
                );
                assert_eq!(b.match_ended, Some(MatchEnd::Objectives), "Pilot{n}");
            }
        }
        slots.sort_unstable();
        assert_eq!(
            slots,
            [(0, 0), (1, 0), (2, 1), (3, 1)],
            "each pilot's squad"
        );
        assert_eq!(
            reason,
            if team_game {
                MatchEnd::Won(1)
            } else {
                MatchEnd::Objectives
            }
        );
    }
}
