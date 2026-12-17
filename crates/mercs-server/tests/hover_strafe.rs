//! **A strafing Pegasus in a net game** (tester feedback item 30, `RULE`
//! 143, ADR 0283, on protocol 30): two pilots seated in Pegasuses on
//! `sig2scn1`, the second a guest; each strafes, and with it drives and
//! turns, by a script whose input crosses the wire's codec. The server
//! steps the sideways drive and each pilot's prediction agrees with it.
//!
//! In one process first (the server's session and a [`Predictor`] each, as
//! `group_modes.rs` flies them), under Enhanced and, as the control, under
//! Classic, where nobody strafes; then **through the loopback**, clear and
//! at 75 ms with 2 % loss, a host and two predicting bots.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test hover_strafe -- --ignored --test-threads=1 --nocapture
//! ```

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::HandshakeTerms;
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing, damage_of, motion_of};
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::convert;
use mercs_server::host::{self, HostConfig};
use mercs_session::flight_record::Flight;

const SCENE: &str = "sig2scn1";
const PEGASUS: &str = "peg00std";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// Ticks from the match's start to the scripts' (the reactors run well
/// before).
const FROM: u32 = 1_300;
/// How far ahead of the match each prediction steps, ticks.
const LEAD: u32 = 30;
/// The scripts' length, ticks.
const LENGTH: i64 = 8 * 182;

/// **Pilot `p`'s script** at `ft` ticks from its start: two seconds
/// strafing left (pilot 0) or right (pilot 1, the guest), two the other
/// way, then two driving with the strafe held and the hull turning, then
/// two at rest.
fn script(p: usize, ft: i64) -> ActionState {
    let first = if p == 0 { 1.0 } else { -1.0 };
    match ft {
        0..364 => ActionState {
            strafe: first,
            ..ActionState::default()
        },
        364..728 => ActionState {
            strafe: -first,
            ..ActionState::default()
        },
        728..1092 => ActionState {
            throttle: 1.0,
            strafe: first * 0.6,
            turn: -first * 0.5,
            ..ActionState::default()
        },
        _ => ActionState::default(),
    }
}

/// What one pilot's run showed.
#[derive(Debug, Default)]
struct Seen {
    armed: bool,
    compared: u64,
    agreed: u64,
    corrections: Vec<Vec<&'static str>>,
    /// The fastest sideways speed the server's Mech reached in the first
    /// four seconds, left positive, and the heading's largest change then.
    widest: (f32, f32),
    turned: f32,
}

/// **The match and a predictor of each pilot** in one process, the
/// pilots' input crossing the wire; each prediction reconciled with the
/// match's state every six ticks.
fn fly_in_process(bytes: &[u8], ruleset: Ruleset) -> Vec<Seen> {
    let settings =
        mercs_server::match_settings(bytes, SCENE, PEGASUS, ruleset).expect("the configuration");
    let pilots = 2;
    let assemble = || {
        mercs_session::net_game::assemble_pilots(bytes, &settings, pilots)
            .expect("sig2scn1 seats two")
            .session
    };
    let mut server = assemble();
    let mut predictors: Vec<Predictor> = (0..pilots)
        .map(|p| Predictor::new(assemble(), p, Smoothing::default()))
        .collect();
    let start = server.runtime.tick.max(0) as u32;
    for (p, predictor) in predictors.iter_mut().enumerate() {
        predictor.start(start, &motion_of(&server.runtime.pilots[p].mech));
    }
    let from = start + FROM;
    let given = |p: usize, t: u32| {
        let a = if t >= from {
            script(p, i64::from(t - from))
        } else {
            ActionState::default()
        };
        convert::actions_of(&convert::input_of(&a))
    };
    let mut seen: Vec<Seen> = (0..pilots)
        .map(|p| Seen {
            armed: server.runtime.pilots[p].mech.hover_strafe.is_some(),
            ..Seen::default()
        })
        .collect();
    let headings: Vec<f32> = (0..pilots)
        .map(|p| server.runtime.pilots[p].mech.heading_degrees)
        .collect();
    let end = from + LENGTH as u32;
    for t in start..end {
        for (p, predictor) in predictors.iter_mut().enumerate() {
            while predictor.next_tick().expect("started") <= t + LEAD {
                let at = predictor.next_tick().expect("started");
                predictor.step(at, &given(p, at), &[]);
            }
        }
        let actions: Vec<ActionState> = (0..pilots).map(|p| given(p, t)).collect();
        server.step_pilots(&actions);
        if (from..from + 728).contains(&t) {
            for (p, s) in seen.iter_mut().enumerate() {
                let mech = &server.runtime.pilots[p].mech;
                let left = mercs_sim::hover_strafe::left_of(mech.forward());
                let across = mech.motion_x.velocity * left.x + mech.motion_z.velocity * left.z;
                if across.abs() > s.widest.0.abs() {
                    s.widest.0 = across;
                }
                s.turned = s.turned.max((mech.heading_degrees - headings[p]).abs());
            }
        }
        let now_tick = t + 1;
        if (now_tick - start) % 6 == 0 {
            for (p, predictor) in predictors.iter_mut().enumerate() {
                let pilot = &server.runtime.pilots[p];
                let counted = now_tick >= from;
                match predictor.reconcile(
                    now_tick,
                    &motion_of(&pilot.mech),
                    Some(&damage_of(&pilot.mech)),
                    Instant::now(),
                ) {
                    Reconciled::Agreed => {
                        seen[p].compared += u64::from(counted);
                        seen[p].agreed += u64::from(counted);
                    }
                    Reconciled::Corrected(c) => {
                        seen[p].compared += u64::from(counted);
                        println!("pilot {p}: correction at {}: {:?}", c.tick, c.fields);
                        if counted {
                            seen[p].corrections.push(c.fields);
                        }
                    }
                    other => println!("pilot {p}: {other:?} at {now_tick}"),
                }
            }
        }
    }
    for (p, s) in seen.iter().enumerate() {
        println!(
            "{SCENE}, {} pilot {p}: armed {}, widest sideways {:.3} units a tick, heading moved {:.4} deg while strafing; compared {} agreed {}",
            if ruleset == Ruleset::CLASSIC {
                "Classic"
            } else {
                "Enhanced"
            },
            s.armed,
            s.widest.0,
            s.turned,
            s.compared,
            s.agreed
        );
    }
    seen
}

/// **Both Pegasuses strafe on the server and each prediction agrees**
/// (item 30's acceptance for co-op): under Enhanced both pilots are armed,
/// the guest (pilot 1) as the host; each reaches a sideways speed with the
/// heading unchanged, and every compared state agrees with the server's.
/// Under Classic, the control, neither is armed and neither moves sideways,
/// and the predictions agree as well.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_guest_s_pegasus_strafes_and_the_prediction_agrees() {
    let bytes = archive();
    for s in fly_in_process(&bytes, Ruleset::ENHANCED) {
        assert!(s.armed, "Enhanced arms each Pegasus");
        assert!(s.widest.0.abs() > 5.0, "it strafed: {:?}", s.widest);
        assert_eq!(s.turned, 0.0, "the heading held while it strafed");
        assert!(s.compared >= 200, "compared {}", s.compared);
        assert_eq!(s.agreed, s.compared, "corrections {:?}", s.corrections);
    }
    for s in fly_in_process(&bytes, Ruleset::CLASSIC) {
        assert!(!s.armed, "Classic arms nobody");
        assert!(s.widest.0.abs() < 0.01, "nothing sideways: {:?}", s.widest);
        assert_eq!(s.agreed, s.compared, "corrections {:?}", s.corrections);
    }
}

// ------------------------------------------------------------- loopback

/// The conditioned link: a round trip of about 150 ms and 2 % loss.
const CONDITIONED: &str = "latency=75ms,jitter=10ms,loss=2%";

/// Ticks from a bot's first input to its script's start.
const BOT_FROM: i32 = 12 * 182;

/// **Pilot `p`'s script as a recorded flight** a bot flies from its first
/// input: idle for [`BOT_FROM`] ticks, then [`script`].
fn flight_of(p: usize) -> Flight {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
    let mut flight = Flight::load(&path).expect("a standard run's header");
    flight.actions.clear();
    flight.inputs.clear();
    flight.checkpoints.clear();
    let mut last = None;
    for t in 0..BOT_FROM + LENGTH as i32 + 10 {
        let a = if t >= BOT_FROM {
            script(p, i64::from(t - BOT_FROM))
        } else {
            ActionState::default()
        };
        let a: mercs_session::flight_record::Actions = a.into();
        if last != Some(a) {
            flight.actions.push((t, a));
            last = Some(a);
        }
    }
    flight.end_tick = 1_000_000;
    flight
}

/// **Two bots on a loopback host** on `link`, each predicting its own
/// Pegasus and flying its pilot's script.
fn fly_loopback(bytes: &[u8], link: &str) -> (host::HostReport, Vec<BotReport>) {
    let settings = mercs_server::match_settings(bytes, SCENE, PEGASUS, Ruleset::ENHANCED)
        .expect("the configuration");
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 2)
        .expect("sig2scn1 seats two")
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
    let h = host::start(config, session).expect("the host starts");
    let archive = Arc::new(bytes.to_vec());
    let mut bots = Vec::new();
    for n in 0..2 {
        let mut c = BotConfig::new(
            h.local_addr(),
            &format!("Pilot{n}"),
            mercs_server::archive_hash(bytes),
        );
        c.fingerprint = Some(h.fingerprint());
        c.link = link.parse().expect("a link");
        c.flight = Some(flight_of(n));
        c.seconds = f64::from(BOT_FROM) / 182.0 + LENGTH as f64 / 182.0 + 2.0;
        c.predict = Some(archive.clone());
        c.record = true;
        bots.push(std::thread::spawn(move || {
            bot::run(&c).expect("the pilot flies")
        }));
        // The first to connect takes slot 0, and flies pilot 0's script.
        std::thread::sleep(Duration::from_millis(500));
    }
    let reports: Vec<BotReport> = bots
        .into_iter()
        .map(|b| b.join().expect("a pilot's thread"))
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    h.stop();
    (h.join(), reports)
}

/// **Through the loopback, clear and lossy**: the server steps each bot's
/// strafe as it sent it (the fifth axis on the wire), each bot's prediction
/// compares hundreds of the server's states, and on the clear link none of
/// them differs once the scripts start.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn through_the_loopback_the_guest_strafes_and_the_prediction_agrees() {
    let bytes = archive();
    for (case, link) in [("clear", ""), ("75 ms, 2 %", CONDITIONED)] {
        let (h, bots) = fly_loopback(&bytes, link);
        let truth = h.truth.as_ref().expect("recorded");
        for (n, b) in bots.iter().enumerate() {
            let slot = usize::from(b.welcome.as_ref().expect("welcomed").slot);
            assert_eq!(slot, n, "{case}: bot {n}'s slot");
            let p = b.prediction.as_ref().expect("it predicted");
            let first = b.first_input_tick.expect("it gave input");
            let script_from = first + BOT_FROM as u32;
            let strafed: Vec<f32> = truth
                .stepped
                .get(&slot)
                .into_iter()
                .flatten()
                .filter(|(t, _, _)| *t >= script_from)
                .map(|(_, i, _)| i.strafe)
                .filter(|s| *s != 0.0)
                .collect();
            let late: Vec<_> = p
                .corrections
                .iter()
                .filter(|c| c.correction.tick >= script_from)
                .map(|c| (c.correction.tick - script_from, c.correction.fields.clone()))
                .collect();
            println!(
                "{case}: bot {n}: the server stepped {} ticks of its strafe (first {:?}); compared {} agreed {}; corrections {} in all, from the script's start {late:?}",
                strafed.len(),
                strafed.first(),
                p.stats.compared,
                p.stats.agreed,
                p.corrections.len()
            );
            assert!(
                strafed.len() > 900,
                "{case}: bot {n}'s strafe reached the server: {}",
                strafed.len()
            );
            assert!(
                p.stats.compared > 500,
                "{case}: compared {}",
                p.stats.compared
            );
            if link.is_empty() {
                assert!(
                    late.is_empty(),
                    "{case}: bot {n}'s prediction agreed while strafing: {late:?}"
                );
            }
        }
    }
}
