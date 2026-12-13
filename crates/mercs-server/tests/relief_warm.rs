//! **The relief built before a match opens changes nothing** (ADR 0112,
//! *The long steps*): a net game stepped with and without the server's
//! warm-up ([`mercs_server::world_view::warm_relief`]) hashes the same at
//! every checkpoint, and the warm-up takes the building out of the steps.
//!
//! Archive tests: `MERCS_PRJ` names the archive. Run them in release:
//!
//! ```text
//! cargo test --release -p mercs-server --test relief_warm -- --ignored --nocapture
//! ```

use std::path::Path;

use mercs_campaign::ruleset::Ruleset;
use mercs_server::world_view::{self, RELIEF_WARM_RADIUS};
use mercs_session::flight_record::{self, Flight, Playback};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// The flights the pilots fly, pilot `n` the `n`th (looping): standard
/// runs, each its own actions and orders.
const FLIGHTS: [&str; 4] = [
    "bet1scn1-enhanced",
    "classic-rules",
    "lut4scn1-classic-rules",
    "enhanced",
];

fn flight_named(name: &str) -> Flight {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// What one run gave: the hash at every checkpoint, the relief tiles the
/// steps built, and the warm-up's.
struct Run {
    hashes: Vec<u64>,
    built_in_steps: usize,
    warm: world_view::ReliefWarm,
}

/// How the relief is built.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    /// By the steps alone.
    Cold,
    /// Round every Mech before the first step.
    Warm,
    /// Warm, and on a thread building more while the steps run (twice the
    /// radius round every Mech's start), as the host's relief-ahead thread
    /// does.
    Ahead,
}

/// `pilots` pilots on `scene`, each flying his flight for `seconds`, the
/// relief built as `mode` says.
fn fly(bytes: &[u8], scene: &str, pilots: usize, seconds: i32, mode: Mode) -> Run {
    let settings = mercs_server::match_settings(bytes, scene, "cat00std", Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let mut built = mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
        .expect("the match assembles with its pilots");
    let session = &mut built.session;
    let warm = if mode == Mode::Cold {
        world_view::ReliefWarm::default()
    } else {
        world_view::warm_relief(session, RELIEF_WARM_RADIUS, 4)
    };
    let field = world_view::relief_field(session).expect("the relief is on");
    let far: Vec<(i64, i64)> =
        world_view::tiles_round(&world_view::mech_centres(session), 2.0 * RELIEF_WARM_RADIUS)
            .into_iter()
            .collect();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        if mode == Mode::Ahead {
            scope.spawn(|| {
                field.build_ahead(far.iter().copied(), &|| {
                    done.load(std::sync::atomic::Ordering::Relaxed)
                })
            });
        }
        let run = step(session, pilots, seconds);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        Run { warm, ..run }
    })
}

/// Each pilot flies his flight for `seconds`.
fn step(session: &mut mercs_session::Session, pilots: usize, seconds: i32) -> Run {
    let mut playbacks: Vec<Playback> = (0..pilots)
        .map(|p| Playback::new(flight_named(FLIGHTS[p % FLIGHTS.len()])))
        .collect();
    let mut hashes = vec![flight_record::state_hash(&session.runtime)];
    let mut built_in_steps = 0;
    for _ in 0..seconds * flight_record::CHECKPOINT_TICKS {
        let tick = session.runtime.tick;
        let mut actions = Vec::with_capacity(pilots);
        for (p, playback) in playbacks.iter_mut().enumerate() {
            for recorded in playback.inputs_at(tick) {
                if recorded.pilot == 0 {
                    session.apply_input_for(p, recorded.input);
                }
            }
            actions.push(playback.actions_at(tick));
        }
        built_in_steps += session.step_pilots(&actions).relief_tiles_built;
        if session.runtime.tick % flight_record::CHECKPOINT_TICKS == 0 {
            hashes.push(flight_record::state_hash(&session.runtime));
        }
    }
    Run {
        hashes,
        built_in_steps,
        warm: world_view::ReliefWarm::default(),
    }
}

/// **The warm-up changes no checkpoint**: four pilots on bet1scn1 (the
/// scene whose long steps the server2 lane measured) and sixteen on
/// lut1scn1 (the soak's), each flying a standard run for 40 s, hash the
/// same at every checkpoint with the relief built before the first step,
/// and with it built on another thread as well while the steps run, as
/// without; the control: without it the steps build tiles (the relief is on
/// and reached), with it they build fewer.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn relief_warm_up_changes_no_checkpoint() {
    let bytes = archive();
    for (scene, pilots) in [("bet1scn1", 4), ("lut1scn1", 16)] {
        let cold = fly(&bytes, scene, pilots, 40, Mode::Cold);
        let warm = fly(&bytes, scene, pilots, 40, Mode::Warm);
        let ahead = fly(&bytes, scene, pilots, 40, Mode::Ahead);
        println!(
            "{scene}, {pilots} pilots: {} checkpoints; tiles built in the steps {} cold, {} warm, {} with a thread ahead; warm-up {:?}",
            cold.hashes.len(),
            cold.built_in_steps,
            warm.built_in_steps,
            ahead.built_in_steps,
            warm.warm
        );
        assert_eq!(cold.hashes.len(), 41);
        assert!(
            cold.built_in_steps > 0,
            "{scene}: the steps built no relief"
        );
        assert!(warm.warm.built > 0, "{scene}: the warm-up built nothing");
        assert!(
            warm.built_in_steps < cold.built_in_steps,
            "{scene}: the warm-up took no building out of the steps"
        );
        for (k, c) in cold.hashes.iter().enumerate() {
            assert_eq!(
                Some(c),
                warm.hashes.get(k),
                "{scene}: checkpoint {k} differs with the warm-up"
            );
            assert_eq!(
                Some(c),
                ahead.hashes.get(k),
                "{scene}: checkpoint {k} differs with a thread building ahead"
            );
        }
    }
}
