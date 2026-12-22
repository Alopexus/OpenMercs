//! **Prediction and reconciliation** (ADR 0112, *Prediction and
//! reconciliation*), measured in one process with no network: the match as
//! the server steps it (every AI actor, the pilot's input on its tick) and
//! a [`Predictor`] over the match as a client assembles it, its own Mech
//! alone, stepped with the same input a lead ahead and reconciled with the
//! match's state every snapshot's worth of ticks.
//!
//! Then **through the loopback**: a host and a bot that predicts its own
//! Mech, clear and at 75 ms, 10 ms of jitter and 2 % loss each way, each
//! correction it makes put to its cause from the host's truth.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test predict -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{Event, HandshakeTerms, Tick};
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing, motion_of};
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::{self, HostConfig};
use mercs_session::flight_record::{Flight, SimInput};
use mercs_sim::mission_runtime::Solid;
use mercs_sim::slope_pull::SlopePull;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn flight_named(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// The actions in force at flight tick `t`.
fn actions_at(flight: &Flight, t: i32) -> ActionState {
    match flight.actions.partition_point(|(at, _)| *at <= t) {
        0 => ActionState::default(),
        n => flight.actions[n - 1].1.into(),
    }
}

fn orders_at(flight: &Flight, t: i32) -> Vec<SimInput> {
    flight
        .inputs
        .iter()
        .filter(|r| r.tick == t && r.pilot == 0 && !matches!(r.input, SimInput::Viewer(_)))
        .map(|r| r.input)
        .collect()
}

/// What touched the server's pilot on a tick, which the client does not
/// simulate: shots that struck it, contacts with another actor.
#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code, reason = "printed with the correction it explains")]
struct Touched {
    hits: usize,
    actor_contacts: usize,
}

struct Alone {
    compared: u64,
    agreed: u64,
    corrections: Vec<(mercs_netclient::predict::Correction, Option<i32>)>,
    unexplained: usize,
    step_ms: f64,
    replay_ms: f64,
    steps: u64,
    /// How far the server's Mech walked, in metres, along its path.
    travelled_m: f64,
    /// Each predicted tick's step, in microseconds, sorted.
    step_us: Vec<f64>,
    relief_tiles: u64,
    /// The server's ticks on which the slope pull shifted the pilot's
    /// drive (`RULE` 99, ADR 0174): how much of the flight the prediction
    /// had to agree with it on.
    pulled_ticks: u64,
    /// The match's tick the flight started on.
    start: u32,
}

/// The match and a predictor of its pilot 0 flying `flight` for `ticks`,
/// the prediction `lead` ticks ahead, reconciled every `every` ticks. Each
/// correction is printed with the nearest tick before it at which
/// something the client does not simulate touched the server's Mech.
/// `wrong`: flight ticks on which the prediction is given another turn
/// than the server (the control). `pull`: the slope pull both the match and
/// the prediction fly, over the ruleset's (`RULE` 99, ADR 0174).
#[allow(clippy::too_many_arguments, reason = "a measurement's settings")]
fn fly_alone(
    bytes: &[u8],
    scene: &str,
    mech: &str,
    ruleset: Ruleset,
    flight: &Flight,
    ticks: u32,
    lead: u32,
    every: u32,
    wrong: std::ops::Range<i32>,
    pull: Option<SlopePull>,
) -> Alone {
    let settings =
        mercs_server::match_settings(bytes, scene, mech, ruleset).expect("the configuration");
    let mut server = mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
        .session;
    let mut client = mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
        .session;
    if let Some(pull) = pull {
        server.runtime.slope_pull = pull;
        client.runtime.slope_pull = pull;
    }
    let mut predictor = Predictor::new(client, 0, Smoothing::default());
    // As the bot does: the relief built ahead on a thread, which must
    // change no answer.
    predictor.build_relief_ahead(mercs_server::bot::RELIEF_AHEAD_METRES);
    let mut touched: BTreeMap<i32, Touched> = BTreeMap::new();
    let start = server.runtime.tick.max(0) as u32;
    predictor.start(start, &motion_of(&server.runtime.pilots[0].mech));
    let mut corrections = Vec::new();
    let mut unexplained = 0;
    let mut last_reconciled = start;
    let mut at = server.runtime.pilots[0].mech.position;
    let mut travelled_m = 0.0;
    let mut step_us = Vec::with_capacity(ticks as usize);
    let mut pulled_ticks = 0;
    for t in start..start + ticks {
        // The prediction runs `lead` ticks ahead with the pilot's input.
        while predictor.next_tick().expect("started") <= t + lead {
            let p = predictor.next_tick().expect("started");
            let ft = (p - start) as i32;
            let mut actions = actions_at(flight, ft);
            if wrong.contains(&ft) {
                actions.turn = if actions.turn == 1.0 { -1.0 } else { 1.0 };
            }
            let started = Instant::now();
            predictor.step(p, &actions, &orders_at(flight, ft));
            step_us.push(started.elapsed().as_secs_f64() * 1e6);
        }
        // The server's step of tick `t`, the orders given on it first.
        let ft = (t - start) as i32;
        for order in orders_at(flight, ft) {
            server.apply_input_for(0, order);
        }
        server.step(&actions_at(flight, ft));
        let pilot = &server.runtime.pilots[0];
        pulled_ticks += u64::from(pilot.mech.slope_shift != 0.0);
        let now_at = pilot.mech.position;
        travelled_m += f64::from((now_at.x - at.x).hypot(now_at.z - at.z)) / 100.0;
        at = now_at;
        let actor_contacts = pilot
            .contacts
            .iter()
            .filter(|c| c.met == Solid::Actor)
            .count();
        if !pilot.hits.is_empty() || actor_contacts > 0 {
            touched.insert(
                t as i32,
                Touched {
                    hits: pilot.hits.len(),
                    actor_contacts,
                },
            );
        }
        let now_tick = t + 1;
        if (now_tick - start) % every == 0 {
            let motion = motion_of(&server.runtime.pilots[0].mech);
            if let Reconciled::Corrected(c) =
                predictor.reconcile(now_tick, &motion, None, Instant::now())
            {
                let cause = touched
                    .range(last_reconciled as i32 - 1..now_tick as i32)
                    .next_back()
                    .map(|(t, _)| *t);
                if cause.is_none() {
                    unexplained += 1;
                }
                println!(
                    "  correction at {} (flight {:.2} s): {:.2} cm {:.3} deg at the tick, drawn {:.2} cm {:.3} deg, {} replayed, fields {:?}, touched {:?}",
                    c.tick,
                    f64::from(c.tick - start) / 182.0,
                    c.at_tick_cm,
                    c.at_tick_deg,
                    c.size_cm,
                    c.size_deg,
                    c.replayed,
                    c.fields,
                    cause.map(|t| (t, touched[&t]))
                );
                corrections.push((c, cause));
            }
            last_reconciled = now_tick;
        }
    }
    let stats = predictor.stats();
    step_us.sort_by(f64::total_cmp);
    Alone {
        travelled_m,
        step_us,
        relief_tiles: stats.relief_tiles,
        pulled_ticks,
        start,
        compared: stats.compared,
        agreed: stats.agreed,
        corrections,
        unexplained,
        step_ms: stats.step_time.as_secs_f64() * 1000.0,
        replay_ms: stats.replay_time.as_secs_f64() * 1000.0,
        steps: stats.steps,
    }
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_prediction_alone_agrees_with_the_match() {
    let bytes = archive();
    for (scene, mech, ruleset, name) in [
        (
            "bet1scn1",
            "cat00std",
            Ruleset::ENHANCED,
            "bet1scn1-enhanced",
        ),
        (
            "bet1scn1",
            "cat00std",
            Ruleset::CLASSIC,
            "bet1scn1-classic-rules",
        ),
    ] {
        let flight = flight_named(name);
        let ticks = flight.end_tick.max(1) as u32;
        println!("{scene} {mech} {name}: {ticks} ticks, 30 ticks ahead, every 6");
        let a = fly_alone(
            &bytes,
            scene,
            mech,
            ruleset,
            &flight,
            ticks,
            30,
            6,
            0..0,
            None,
        );
        let q = |f: f64| a.step_us[((a.step_us.len() - 1) as f64 * f).round() as usize];
        println!(
            "{name}: a step of the prediction p50 {:.1} us p99 {:.1} us max {:.1} ms; {} relief tiles built meanwhile",
            q(0.5),
            q(0.99),
            q(1.0) / 1000.0,
            a.relief_tiles
        );
        println!(
            "{name}: walked {:.0} m, the slope pull acting on {} ticks; compared {} agreed {} corrections {} ({} unexplained); {} steps {:.1} ms ({:.3} ms a step), replays {:.1} ms",
            a.travelled_m,
            a.pulled_ticks,
            a.compared,
            a.agreed,
            a.corrections.len(),
            a.unexplained,
            a.steps,
            a.step_ms,
            a.step_ms / a.steps.max(1) as f64,
            a.replay_ms
        );
        assert!(
            a.travelled_m > 100.0,
            "the Mech walked: {} m",
            a.travelled_m
        );
        assert!(a.compared >= 2_000, "compared {}", a.compared);
        assert_eq!(
            a.agreed, a.compared,
            "the prediction is the match's, bit for bit"
        );
        assert!(a.corrections.is_empty());
    }
}

/// **The slope pull is predicted as the match steps it** (`RULE` 99, ADR
/// 0174): the match and the prediction both pulled, on lut4scn1 (its
/// ravine) under both columns and on bet1scn1 under Enhanced, against the
/// same flights unpulled. Every server state the prediction is compared
/// with agrees bit for bit but where something it does not simulate touched
/// the server's Mech, or in the start's first second (the spawn's landing,
/// lut4scn1's control's too): no unexplained correction past it. And the
/// pull acted on the flights' ticks (a run where it never acted would prove
/// nothing).
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_slope_pull_is_predicted_as_the_match_steps_it() {
    let bytes = archive();
    let mut pulled_ticks = 0;
    for (scene, ruleset, name) in [
        ("lut4scn1", Ruleset::ENHANCED, "lut4scn1-enhanced"),
        ("lut4scn1", Ruleset::CLASSIC, "lut4scn1-classic-rules"),
        ("bet1scn1", Ruleset::ENHANCED, "bet1scn1-enhanced"),
    ] {
        let flight = flight_named(name);
        let ticks = flight.end_tick.max(1) as u32;
        for pull in [SlopePull::Level, SlopePull::Pulled] {
            let a = fly_alone(
                &bytes,
                scene,
                "cat00std",
                ruleset,
                &flight,
                ticks,
                30,
                6,
                0..0,
                Some(pull),
            );
            println!(
                "{name} {pull:?}: walked {:.0} m, the pull acting on {} of {ticks} ticks; compared {} agreed {} corrections {} ({} unexplained)",
                a.travelled_m,
                a.pulled_ticks,
                a.compared,
                a.agreed,
                a.corrections.len(),
                a.unexplained
            );
            assert!(a.compared >= 2_000, "{name}: compared {}", a.compared);
            let past_the_start = a
                .corrections
                .iter()
                .filter(|(c, cause)| cause.is_none() && c.tick >= a.start + 182)
                .count();
            assert_eq!(past_the_start, 0, "{name} {pull:?}");
            if pull == SlopePull::Level {
                assert_eq!(a.pulled_ticks, 0, "{name}: the control pulled");
            } else {
                pulled_ticks += a.pulled_ticks;
            }
        }
    }
    assert!(pulled_ticks > 500, "the pull acted on {pulled_ticks} ticks");
}

/// **The control**: the prediction given the wrong turn for four ticks is
/// corrected once, at the first snapshot's tick after them, and from that
/// state and the right inputs it is the match's again, bit for bit.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_wrong_input_is_corrected_once_and_then_agrees() {
    let bytes = archive();
    let flight = flight_named("bet1scn1-enhanced");
    let ticks = flight.end_tick.max(1) as u32;
    let a = fly_alone(
        &bytes,
        "bet1scn1",
        "cat00std",
        Ruleset::ENHANCED,
        &flight,
        ticks,
        30,
        6,
        2_000..2_004,
        None,
    );
    println!(
        "control: compared {} agreed {} corrections {}",
        a.compared,
        a.agreed,
        a.corrections.len()
    );
    assert_eq!(a.corrections.len(), 1, "one correction");
    let (c, _) = &a.corrections[0];
    assert_eq!(
        c.tick, 2_004,
        "at the first snapshot's tick after the wrong ticks"
    );
    assert!(!c.fields.is_empty(), "what differed is named");
    assert!(c.replayed >= 30, "the lead replayed: {}", c.replayed);
    assert_eq!(a.agreed + 1, a.compared, "every other state agreed");
}

/// **An order inside the replayed window is replayed once** (the `net3`
/// lane): the control's wrong turn on flight ticks 2,000 to 2,003 forces a
/// correction at tick 2,004, when the prediction, 30 ticks ahead, has
/// already given an order on tick 2,010; the replay gives it again on its
/// tick, over the pilot as he stood. Each of two toggles: the power key
/// (its effect lands in the Mech's lifecycle, which the rewind puts back)
/// and the autopilot (its effect is the pilot's own flag, which a rewind of
/// the Mech alone keeps). Either way one correction, the control's, and
/// every other state the match's bit for bit: the toggle neither flips back
/// nor toggles twice. (Measured before the change, the power toggle cost a
/// second correction: the rewound Mech never shut down.)
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn an_order_in_the_replayed_window_is_replayed_once() {
    use mercs_session::flight_record::RecordedInput;
    let bytes = archive();
    for order in [SimInput::PowerToggle, SimInput::Autopilot] {
        let mut flight = flight_named("bet1scn1-enhanced");
        flight.inputs.push(RecordedInput {
            tick: 2_010,
            input: order,
            pilot: 0,
        });
        flight.inputs.sort_by_key(|r| r.tick);
        let a = fly_alone(
            &bytes,
            "bet1scn1",
            "cat00std",
            Ruleset::ENHANCED,
            &flight,
            3_600,
            30,
            6,
            2_000..2_004,
            None,
        );
        println!(
            "{order:?} at 2,010 in the replayed window: compared {} agreed {} corrections {:?}",
            a.compared,
            a.agreed,
            a.corrections
                .iter()
                .map(|(c, _)| (c.tick, c.replayed, c.fields.clone()))
                .collect::<Vec<_>>()
        );
        assert_eq!(a.corrections.len(), 1, "{order:?}: the control's alone");
        let (c, _) = &a.corrections[0];
        assert_eq!(c.tick, 2_004, "{order:?}");
        assert!(c.replayed >= 30, "{order:?}: the window replayed");
        assert_eq!(a.agreed + 1, a.compared, "{order:?}: every other agreed");
    }
}

// ---------------------------------------------------------------- loopback

const SCENE: &str = "bet1scn1";
const MECH: &str = "cat00std";
const CONDITIONED: &str = "latency=75ms,jitter=10ms,loss=2%";

/// A host on the loopback over a net game on bet1scn1 under Enhanced's
/// rules, one pilot slot, recording.
fn host(bytes: &[u8]) -> host::HostHandle {
    let settings = mercs_server::match_settings(bytes, SCENE, MECH, Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble(bytes, &settings)
        .expect("the match assembles")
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
    host::start(config, session).expect("the host starts")
}

/// What one flight through the loopback with prediction measured.
struct Through {
    corrections: usize,
    /// Corrections with no repeated tick and no hit on the Mech in their
    /// window: a fault of the prediction's.
    unexplained: usize,
    by_repeat: usize,
    by_hit: usize,
    /// Corrections the control's wrong ticks explain.
    by_control: usize,
    compared: u64,
    agreed: u64,
    max_cm: f32,
    max_deg: f32,
    max_settle_ms: f64,
}

/// A bot predicting its own Mech through the loopback on `link` for
/// `seconds`, flying the standard run's Catapult; each correction
/// attributed from the host's truth: a tick its window holds that the
/// server stepped with the bot's last input repeated, or a shot that
/// struck the bot's Mech.
fn fly_through(
    bytes: &[u8],
    case: &str,
    link: &str,
    seconds: f64,
    wrong: std::ops::Range<i64>,
) -> Through {
    let h = host(bytes);
    let mut c = BotConfig::new(
        h.local_addr(),
        "Predictor",
        mercs_server::archive_hash(bytes),
    );
    c.fingerprint = Some(h.fingerprint());
    c.link = link.parse().expect("a link");
    c.log = true;
    c.flight = Some(flight_named("bet1scn1-enhanced"));
    c.seconds = seconds;
    c.predict = Some(Arc::new(bytes.to_vec()));
    c.record = true;
    c.predict_wrong = wrong.clone();
    let b = bot::run(&c).expect("the bot flies");
    std::thread::sleep(Duration::from_millis(300));
    h.stop();
    let report = h.join();
    let truth = report.truth.as_ref().expect("recorded");
    let own = truth.pilot_mechs[0];
    let repeated: BTreeSet<Tick> = truth
        .stepped
        .get(&0)
        .map(|v| {
            v.iter()
                .filter(|(_, _, r)| *r)
                .map(|(t, _, _)| *t)
                .collect()
        })
        .unwrap_or_default();
    let hits: BTreeSet<Tick> = truth
        .events
        .iter()
        .filter_map(|e| match e {
            Event::Impact(i) if i.target == Some(own) => Some(i.tick),
            _ => None,
        })
        .collect();
    let p = b.prediction.as_ref().expect("the bot predicted");
    // What the movement state costs: its bits in each snapshot, and the
    // pilot's snapshots as sent.
    let motion_bytes: Vec<f64> = b
        .decoded
        .iter()
        .filter_map(|s| s.own.as_ref().and_then(|o| o.motion))
        .map(|m| {
            let mut w = mercs_net::bits::BitWriter::new();
            m.write(&mut w);
            w.bit_len() as f64 / 8.0
        })
        .collect();
    let sent: Vec<f64> = truth
        .sent
        .iter()
        .filter(|s| s.own_of.is_some())
        .map(|s| s.bytes as f64)
        .collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    println!(
        "{case}: the movement state in full {:.1} bytes a snapshot (max {:.1}; protocol 6 sends it against the baseline's); snapshots {:.1} bytes as sent; {:.2} KB/s down, {:.2} up",
        mean(&motion_bytes),
        motion_bytes.iter().copied().fold(0.0, f64::max),
        mean(&sent),
        b.bytes_down as f64 / b.flown.as_secs_f64() / 1000.0,
        b.bytes_up as f64 / b.flown.as_secs_f64() / 1000.0,
    );
    println!("{case}: {}", bot::prediction_summary(p, b.flown));
    let mut t = Through {
        corrections: p.corrections.len(),
        unexplained: 0,
        by_repeat: 0,
        by_hit: 0,
        by_control: 0,
        compared: p.stats.compared,
        agreed: p.stats.agreed,
        max_cm: 0.0,
        max_deg: 0.0,
        max_settle_ms: p
            .stats
            .settles
            .iter()
            .map(|d| d.as_secs_f64() * 1000.0)
            .fold(0.0, f64::max),
    };
    let first = i64::from(b.first_input_tick.unwrap_or_default());
    let wrong_ticks = (first + wrong.start)..(first + wrong.end);
    for c in &p.corrections {
        let window = c.since..c.correction.tick;
        let control = wrong_ticks
            .clone()
            .any(|t| (i64::from(c.since)..i64::from(c.correction.tick)).contains(&t));
        let repeat = repeated.range(window.clone()).next().is_some();
        // A hit's tick is the step it was made in, which ends at the tick
        // after.
        let hit = hits
            .range(c.since.saturating_sub(1)..c.correction.tick)
            .next()
            .is_some();
        if control {
            t.by_control += 1;
        } else if repeat {
            t.by_repeat += 1;
        } else if hit {
            t.by_hit += 1;
        } else {
            t.unexplained += 1;
            println!("{case}: UNEXPLAINED {c:?}");
        }
        t.max_cm = t.max_cm.max(c.correction.size_cm);
        t.max_deg = t.max_deg.max(c.correction.size_deg);
    }
    println!(
        "{case}: {} corrections ({} by the control, {} by a repeated input, {} by a hit, {} unexplained) of {} compared ({} agreed); largest drawn {:.2} cm {:.3} deg; eased corrections agree again within {:.0} ms; the server repeated {} ticks, the Mech was hit on {} ticks",
        t.corrections,
        t.by_control,
        t.by_repeat,
        t.by_hit,
        t.unexplained,
        t.compared,
        t.agreed,
        t.max_cm,
        t.max_deg,
        t.max_settle_ms,
        repeated.len(),
        hits.len()
    );
    t
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn a_clear_loopback_needs_no_correction() {
    let bytes = archive();
    let t = fly_through(&bytes, "clear", "", 45.0, 0..0);
    assert!(
        t.compared > 1_000,
        "the prediction was compared: {}",
        t.compared
    );
    assert_eq!(t.unexplained, 0, "every correction has a cause");
    assert_eq!(t.by_repeat, 0, "a clear link repeats no input");
    assert_eq!(
        t.corrections, t.by_hit,
        "on a clear link only a hit corrects the prediction"
    );
}

#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn at_150_ms_with_loss_the_corrections_stay_small() {
    let bytes = archive();
    let t = fly_through(&bytes, "150 ms, 2 %", CONDITIONED, 45.0, 0..0);
    assert!(
        t.compared > 1_000,
        "the prediction was compared: {}",
        t.compared
    );
    assert_eq!(t.unexplained, 0, "every correction has a cause");
    assert!(
        t.max_cm < 50.0,
        "the largest correction drawn: {} cm",
        t.max_cm
    );
    assert!(
        t.max_deg < 5.0,
        "the largest correction drawn: {} deg",
        t.max_deg
    );
}

/// **The control through the loopback**: the bot's prediction given the
/// wrong turn for twelve ticks (66 ms) while the server steps the right
/// input, at 150 ms with 2 % loss so the prediction runs about twenty ticks
/// ahead. It is corrected at each snapshot whose tick follows wrong ones
/// (one to three: twelve ticks straddle two or three snapshots), the
/// correction is large enough to be eased out, and the drawn pose agrees
/// again.
#[test]
#[ignore = "needs the archive (MERCS_PRJ); run in release"]
fn a_wrong_prediction_is_corrected_through_the_loopback() {
    let bytes = archive();
    let t = fly_through(&bytes, "control", CONDITIONED, 20.0, 2_000..2_012);
    assert_eq!(t.unexplained, 0, "every correction has a cause");
    assert!(
        (1..=3).contains(&t.by_control),
        "the wrong ticks are corrected: {}",
        t.by_control
    );
    assert_eq!(
        t.corrections,
        t.by_control + t.by_repeat + t.by_hit,
        "and nothing else is"
    );
    assert!(
        t.max_cm < 50.0 && t.max_deg < 5.0,
        "a few ticks' turn is small"
    );
    assert!(t.max_settle_ms > 0.0, "a correction was eased out");
    assert!(
        t.max_settle_ms < 500.0,
        "it agrees again: {} ms",
        t.max_settle_ms
    );
}
