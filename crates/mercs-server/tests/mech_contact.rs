//! **Mech against Mech on the predicted Mech** (ADR 0136; the multiplayer
//! gaps' group 4), measured through the loopback: two pilots on FRE2, each
//! a bot predicting its own Mech, clear and at a 100 ms round trip (50 ms
//! each way). Each case is one run:
//!
//! - **contact**: pilot 0 walks into pilot 1's standing Mech at full
//!   throttle and keeps pushing (`BotConfig::seek`); pilot 0's corrections
//!   are *walking into one*, pilot 1's *being pushed by one*;
//! - **rammed**: the same with the roles changed (pilot 1 walks into pilot
//!   0), since the collision pass pushes whichever of the two the actor
//!   table asks first;
//! - **hits**: pilot 0 walks the standard run's flight and is struck by the
//!   host (`HostConfig::strikes`): his right torso's armour emptied (a heavy
//!   hit), then his right leg twice (hobbled, then lost: a knockdown).
//!
//! A run's seconds are the server's: the spawns are 1,000 m apart and the
//! Catapult's walk takes about 73 of rammed's 80, so each bot flies on for
//! whatever time a stalled host drops (`BotConfig::make_up_drops`; round
//! five's miss was 14 s of 80 dropped on a loaded machine).
//!
//! Each correction is put to its case by its window (the ticks since the
//! snapshot reconciled before it): the two Mechs within a metre of their
//! spheres' touching (the server's exact positions), a strike, the server
//! repeating the input, or none of these. And the drawn pose, frame by
//! frame, against the server's exact position at the same tick: the error
//! drawn, and the drawn pose's jump from one frame to the next beyond the
//! server's own motion over those ticks (a snap as the player sees it).
//!
//! ```text
//! MERCS_PRJ=... cargo test --release -p mercs-server --test mech_contact -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::delta::ActorId;
use mercs_net::msg::{HandshakeTerms, Tick};
use mercs_net::quant;
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_server::host::{self, HostConfig, HostReport};
use mercs_session::flight_record::Flight;

const MECHS: [&str; 2] = ["tbr00std", "cat00std"];

/// 100 ms round trip.
const DELAYED: &str = "latency=50ms";

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

fn flight_named(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// What a case's host is told, and what is known of its Mechs.
struct Match {
    host: host::HostHandle,
    /// Each slot's Mech's wire id and collision radius (world units).
    mechs: Vec<(ActorId, f32)>,
}

/// A host on the loopback over FRE2 with two seats under Enhanced's rules,
/// recording, and the strikes given (pilot, seconds after the start,
/// section, past the armour).
fn host_on_fre2(bytes: &[u8], strikes: &[(usize, f64, usize, Option<f32>)]) -> Match {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let (map, mwm_hash) =
        mercs_server::find_map(Path::new(&prj), "FRE2").expect("the map beside the archive");
    let mechs: Vec<String> = MECHS.iter().map(|m| (*m).to_owned()).collect();
    let seats = mercs_server::map_seats(bytes, &map, 2, &mechs).expect("the seats");
    let settings = mercs_server::match_settings(bytes, &map.scene(), MECHS[0], Ruleset::ENHANCED)
        .expect("the configuration is in the archive");
    let session = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the map assembles with its seats")
        .session;
    let known: Vec<(ActorId, f32)> = (0..session.runtime.pilots.len())
        .map(|p| {
            (
                session.runtime.shot_source(p),
                session.runtime.pilots[p].mech.spec.collision_radius,
            )
        })
        .collect();
    let _ = mercs_server::world_view::warm_relief(
        &session,
        mercs_server::world_view::RELIEF_WARM_RADIUS,
        2,
    );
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
    config.log = false;
    config.strikes = strikes
        .iter()
        .map(|&(p, at, section, past)| (known[p].0, Duration::from_secs_f64(at), section, past))
        .collect();
    Match {
        host: host::start(config, session).expect("the host starts"),
        mechs: known,
    }
}

/// How each slot flies: a flight, or walking into the other at full
/// throttle.
#[derive(Clone)]
enum Fly {
    Idle,
    Seek,
    Flight(&'static str),
}

/// The two pilots flown on `link` for `seconds`, slot 0 connecting first.
fn fly(
    bytes: &[u8],
    link: &str,
    seconds: f64,
    roles: [Fly; 2],
    strikes: &[(usize, f64, usize, Option<f32>)],
    told: bool,
) -> (Vec<BotReport>, HostReport, Vec<(ActorId, f32)>) {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let m = host_on_fre2(bytes, strikes);
    let archive = Arc::new(bytes.to_vec());
    let mut bots = Vec::new();
    for (n, role) in roles.iter().enumerate() {
        let mut c = BotConfig::new(
            m.host.local_addr(),
            &format!("Pilot{n}"),
            mercs_server::archive_hash(bytes),
        );
        c.fingerprint = Some(m.host.fingerprint());
        c.link = link.parse().expect("a link");
        c.record = true;
        c.seconds = seconds;
        c.predict = Some(archive.clone());
        c.archive_path = Some(PathBuf::from(&prj));
        c.tell_others = told;
        // The flight is the server's time, not the machine's: a stalled
        // host drops time (round five's miss: 14 s of 80 dropped, the
        // Catapult 104 m short), and each bot flies on for it.
        c.make_up_drops = true;
        match role {
            Fly::Idle => {}
            Fly::Seek => c.seek = Some(1.0),
            Fly::Flight(name) => c.flight = Some(flight_named(name)),
        }
        bots.push(std::thread::spawn(move || {
            bot::run(&c).expect("the pilot flies")
        }));
        std::thread::sleep(Duration::from_millis(500));
    }
    let reports: Vec<BotReport> = bots
        .into_iter()
        .map(|t| t.join().expect("a pilot's thread"))
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    m.host.stop();
    (reports, m.host.join(), m.mechs)
}

/// What a correction is put to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    /// After the first pilot left: his Mech stands, silent, and the
    /// server's sweeps pass through it.
    Departed,
    Contact,
    Strike,
    Repeat,
    None,
}

/// One case's figures for one pilot.
#[derive(Debug, Default, Clone)]
struct Figures {
    corrections: usize,
    snapped: usize,
    max_cm: f32,
    max_deg: f32,
    max_pitch_deg: f32,
    max_at_tick_cm: f32,
    sum_cm: f32,
}

impl Figures {
    fn add(&mut self, c: &mercs_netclient::predict::Correction) {
        self.corrections += 1;
        self.snapped += usize::from(c.snapped);
        self.max_cm = self.max_cm.max(c.size_cm);
        self.max_deg = self.max_deg.max(c.size_deg);
        self.max_pitch_deg = self.max_pitch_deg.max(c.size_pitch_deg);
        self.max_at_tick_cm = self.max_at_tick_cm.max(c.at_tick_cm);
        self.sum_cm += c.size_cm;
    }
}

/// The drawn pose against the server's, over a set of ticks.
#[derive(Debug, Default, Clone, Copy)]
struct DrawnFigures {
    frames: usize,
    /// The largest distance drawn from the server's position at the tick.
    max_error_cm: f32,
    /// The largest jump of the drawn pose between two frames beyond the
    /// server's own motion over their ticks.
    max_jump_cm: f32,
    /// The largest heading difference from the server's at a snapshot's
    /// tick.
    max_heading_deg: f32,
    /// The largest jump of the body's pitch between two frames.
    max_pitch_jump_deg: f32,
}

fn wrap(d: f32) -> f32 {
    let d = d.rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// What one pilot's run measured, by cause, and drawn.
struct Measured {
    by: BTreeMap<Cause, Figures>,
    compared: u64,
    agreed: u64,
    contact_ticks: usize,
    drawn_contact: DrawnFigures,
    drawn_other: DrawnFigures,
}

/// One pilot's corrections and drawn frames, put to their causes.
fn measure(
    report: &BotReport,
    truth: &host::Truth,
    mechs: &[(ActorId, f32)],
    strikes: &[(Tick, usize)],
    departed: Tick,
) -> Measured {
    let slot = usize::from(report.welcome.as_ref().expect("welcomed").slot);
    let own = mechs[slot].0;
    let other = mechs[1 - slot].0;
    let touching = mechs[0].1 + mechs[1].1 + 100.0;
    // The ticks the two stood within a metre of touching.
    let contact: std::collections::BTreeSet<Tick> = truth
        .positions
        .iter()
        .filter_map(|(t, at)| {
            let (a, b) = (at.get(&own)?, at.get(&other)?);
            let d = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            (d < f64::from(touching) && *t < departed).then_some(*t)
        })
        .collect();
    let repeated: std::collections::BTreeSet<Tick> = truth
        .stepped
        .get(&slot)
        .map(|v| v.iter().filter(|s| s.2).map(|s| s.0).collect())
        .unwrap_or_default();
    // A strike's tick is the host's clock at its time, give or take a
    // step's wait: its window runs from a little before to well after.
    let struck: std::collections::BTreeSet<Tick> = strikes
        .iter()
        .filter(|(_, p)| *p == slot)
        .flat_map(|(t, _)| t.saturating_sub(40)..t + 120)
        .collect();
    let p = report.prediction.as_ref().expect("predicted");
    let mut by: BTreeMap<Cause, Figures> = BTreeMap::new();
    for c in &p.corrections {
        let window = c.since.saturating_sub(2)..c.correction.tick;
        let cause = if c.correction.tick >= departed {
            Cause::Departed
        } else if contact.range(window.clone()).next().is_some() {
            Cause::Contact
        } else if struck.range(window.clone()).next().is_some() {
            Cause::Strike
        } else if repeated.range(window).next().is_some() {
            Cause::Repeat
        } else {
            Cause::None
        };
        by.entry(cause).or_default().add(&c.correction);
    }
    // The drawn frames: each against the server's position at its tick.
    let mut drawn_contact = DrawnFigures::default();
    let mut drawn_other = DrawnFigures::default();
    let server_at = |t: Tick| truth.positions.get(&t).and_then(|m| m.get(&own)).copied();
    let near_contact = |t: Tick| contact.range(t.saturating_sub(60)..t + 60).next().is_some();
    let mut last: Option<(Tick, [f32; 3], f32, [f64; 3])> = None;
    for (t, pose, pitch) in &p.drawn {
        let Some(server) = server_at(*t).filter(|_| *t < departed) else {
            continue;
        };
        let f = if near_contact(*t) {
            &mut drawn_contact
        } else {
            &mut drawn_other
        };
        f.frames += 1;
        let d = |k: usize| f64::from(pose.position[k]) - server[k];
        let error = (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt() as f32;
        f.max_error_cm = f.max_error_cm.max(error);
        if let Some(state) = truth.ticks.get(t).and_then(|s| s.actors.get(&own)) {
            let heading = quant::HEADING
                .dequantise(u32::from(state.heading))
                .to_degrees() as f32;
            f.max_heading_deg = f.max_heading_deg.max(wrap(pose.heading - heading).abs());
        }
        if let Some((lt, lp, lpitch, ls)) = last
            && lt < *t
            && *t - lt < 30
        {
            let jump = |k: usize| f64::from(pose.position[k] - lp[k]) - (server[k] - ls[k]);
            let j = (jump(0) * jump(0) + jump(1) * jump(1) + jump(2) * jump(2)).sqrt() as f32;
            f.max_jump_cm = f.max_jump_cm.max(j);
            f.max_pitch_jump_deg = f.max_pitch_jump_deg.max((pitch - lpitch).abs());
        }
        last = Some((*t, pose.position, *pitch, server));
    }
    Measured {
        by,
        compared: p.stats.compared,
        agreed: p.stats.agreed,
        contact_ticks: contact.len(),
        drawn_contact,
        drawn_other,
    }
}

fn say(case: &str, n: usize, m: &Measured) {
    println!(
        "{case}: Pilot{n}: compared {} agreed {}; the two within a metre of touching on {} ticks",
        m.compared, m.agreed, m.contact_ticks
    );
    for (cause, f) in &m.by {
        println!(
            "{case}: Pilot{n}:   {cause:?}: {} corrections ({} at once, {} eased), drawn max {:.1} cm {:.2} deg (body pitch {:.2} deg), sum {:.0} cm, at the tick max {:.1} cm",
            f.corrections,
            f.snapped,
            f.corrections - f.snapped,
            f.max_cm,
            f.max_deg,
            f.max_pitch_deg,
            f.sum_cm,
            f.max_at_tick_cm
        );
    }
    for (what, d) in [
        ("near contact", m.drawn_contact),
        ("elsewhere", m.drawn_other),
    ] {
        println!(
            "{case}: Pilot{n}:   drawn {what}: {} frames, error max {:.1} cm, jump beyond the server's max {:.1} cm, heading max {:.2} deg, pitch jump max {:.2} deg",
            d.frames, d.max_error_cm, d.max_jump_cm, d.max_heading_deg, d.max_pitch_jump_deg
        );
    }
}

/// The ticks the host struck at, by pilot: its strikes' seconds on its
/// clock (tick 0 at its start).
fn strike_ticks(strikes: &[(usize, f64, usize, Option<f32>)]) -> Vec<(Tick, usize)> {
    strikes
        .iter()
        .map(|&(p, at, _, _)| ((at * 182.0) as Tick, p))
        .collect()
}

fn run_case(
    bytes: &[u8],
    case: &str,
    link: &str,
    seconds: f64,
    roles: [Fly; 2],
    strikes: &[(usize, f64, usize, Option<f32>)],
    told: bool,
) -> Vec<Measured> {
    let case = &format!("{case} {}", if told { "told" } else { "control" });
    let (reports, h, mechs) = fly(bytes, link, seconds, roles, strikes, told);
    let truth = h.truth.as_ref().expect("recorded");
    let ticks = strike_ticks(strikes);
    let departed = h.departures.iter().map(|d| d.1).min().unwrap_or(Tick::MAX);
    println!("{case} '{link}': the first pilot left at tick {departed}");
    // The host's own health: a loaded machine stalls it, and past
    // `host::MAX_BEHIND` it drops the time rather than catch up.
    println!(
        "{case} '{link}': the host stepped {} ticks, {} more than a tick late, {:.0} ms dropped",
        h.ticks,
        h.overruns,
        h.seconds.iter().map(|s| s.dropped_ms).sum::<f64>()
    );
    // Where the two stood: their distance first, nearest and last, and how
    // far each walked (the server's exact positions).
    let both: Vec<(Tick, [f64; 3], [f64; 3])> = truth
        .positions
        .iter()
        .filter_map(|(t, at)| Some((*t, *at.get(&mechs[0].0)?, *at.get(&mechs[1].0)?)))
        .collect();
    let apart =
        |a: &[f64; 3], b: &[f64; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() / 100.0;
    if let (Some(first), Some(last)) = (both.first(), both.last()) {
        let nearest = both
            .iter()
            .min_by(|x, y| apart(&x.1, &x.2).total_cmp(&apart(&y.1, &y.2)))
            .expect("one");
        let walked = |k: usize| {
            both.windows(2)
                .map(|w| {
                    if k == 0 {
                        apart(&w[0].1, &w[1].1)
                    } else {
                        apart(&w[0].2, &w[1].2)
                    }
                })
                .sum::<f64>()
        };
        println!(
            "{case} '{link}': apart {:.1} m at tick {}, nearest {:.2} m at tick {}, {:.1} m at tick {}; walked {:.0} m and {:.0} m; touching at {:.2} m",
            apart(&first.1, &first.2),
            first.0,
            apart(&nearest.1, &nearest.2),
            nearest.0,
            apart(&last.1, &last.2),
            last.0,
            walked(0),
            walked(1),
            f64::from(mechs[0].1 + mechs[1].1) / 100.0
        );
    }
    // When the host dropped time, as the first pilot's snapshots told it:
    // a stall while the two touch is in that case's contact figures.
    let met = both
        .iter()
        .find(|(t, a, b)| {
            *t < departed && apart(a, b) < f64::from(mechs[0].1 + mechs[1].1 + 100.0) / 100.0
        })
        .map(|x| x.0);
    let drops: Vec<Tick> = reports[0]
        .decoded
        .windows(2)
        .filter(|w| w[1].dropped > w[0].dropped)
        .map(|w| w[1].tick)
        .collect();
    println!(
        "{case} '{link}': within a metre of touching first at tick {met:?}; the host dropped time {} times, {} of them while the two touched",
        drops.len(),
        met.map_or(0, |m| drops
            .iter()
            .filter(|&&d| d + 60 >= m && d < departed)
            .count())
    );
    for (n, r) in reports.iter().enumerate() {
        println!(
            "{case} '{link}': Pilot{n}: flown {:.1} s on its own clock",
            r.flown.as_secs_f64()
        );
        let mut said = (None, None, None);
        for s in &r.decoded {
            let Some(own) = &s.own else { continue };
            let now = (
                Some(own.damage.destroyed),
                Some(own.damage.hobbled),
                own.motion.map(|m| m.fall.is_some()),
            );
            if now != said {
                println!(
                    "{case} '{link}': Pilot{n}: at tick {} destroyed {:#04x} hobbled {:#04x} fallen {:?}",
                    s.tick, own.damage.destroyed, own.damage.hobbled, now.2
                );
                said = now;
            }
        }
    }
    reports
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let m = measure(r, truth, &mechs, &ticks, departed);
            say(&format!("{case} '{link}'"), n, &m);
            if let Some(p) = &r.prediction {
                for c in &p.corrections {
                    let big = c.correction.size_cm > 5.0
                        || c.correction.size_deg > 0.5
                        || c.correction.size_pitch_deg > 0.5;
                    if big || !strikes.is_empty() {
                        println!(
                            "{case} '{link}': Pilot{n}:     tick {} ({:.2} s): drawn {:.1} cm {:.2} deg, pitch {:.2} deg ({}), at the tick {:.1} cm, {} replayed, fields {:?}",
                            c.correction.tick,
                            c.at,
                            c.correction.size_cm,
                            c.correction.size_deg,
                            c.correction.size_pitch_deg,
                            if c.correction.snapped { "at once" } else { "eased" },
                            c.correction.at_tick_cm,
                            c.correction.replayed,
                            c.correction.fields
                        );
                    }
                }
            }
            m
        })
        .collect()
}

/// **The instrument** (ADR 0136, *Measured first*): every case at both
/// delays, printed, with the others untold (the control, as before) and
/// told. `MECH_CONTACT_CASES` (comma-separated: `contact`, `rammed`,
/// `hits`) and `MECH_CONTACT_TOLD` (`0`, `1`) choose fewer.
///
/// **`rammed` is not in the default** (the tests' audit, decision 7: it is
/// the slow case, four runs of 80 s, and the collision pass's ordering it
/// repeats is, by the audit's reading, pinned in `mercs-sim`'s collision tests). It runs when
/// `MERCS_TEST_RAMMED=1`, when `MECH_CONTACT_CASES` names it, or with the
/// `instruments` feature on.
#[test]
#[ignore = "needs an original MW2.PRJ with Missions beside it; set MERCS_PRJ; run in release"]
fn mech_against_mech_on_the_predicted_mech() {
    let bytes = archive();
    let cases = std::env::var("MECH_CONTACT_CASES").ok();
    let rammed_by_default =
        cfg!(feature = "instruments") || std::env::var("MERCS_TEST_RAMMED").is_ok_and(|v| v == "1");
    let wanted = |name: &str| match cases.as_deref() {
        Some(c) => c.split(',').any(|c| c == name),
        None => name != "rammed" || rammed_by_default,
    };
    let told_only = std::env::var("MECH_CONTACT_TOLD").ok();
    // The largest correction drawn in contact, by (case, link, slot, told).
    let mut largest: BTreeMap<(&str, &str, usize, bool), f32> = BTreeMap::new();
    let contact = |m: &Measured| m.by.get(&Cause::Contact).map_or(0.0, |f| f.max_cm);
    for told in [false, true] {
        if told_only
            .as_deref()
            .is_some_and(|t| t != if told { "1" } else { "0" })
        {
            continue;
        }
        for link in ["", DELAYED] {
            for (case, roles) in [
                ("contact", [Fly::Seek, Fly::Idle]),
                ("rammed", [Fly::Idle, Fly::Seek]),
            ] {
                if wanted(case) {
                    let measured = run_case(&bytes, case, link, 80.0, roles, &[], told);
                    for (slot, m) in measured.iter().enumerate() {
                        assert!(m.contact_ticks > 0, "{case} '{link}': the two met");
                        largest.insert((case, link, slot, told), contact(m));
                    }
                }
            }
            if wanted("hits") {
                let measured = run_case(
                    &bytes,
                    "hits",
                    link,
                    24.0,
                    [Fly::Flight("bet1scn1-enhanced"), Fly::Idle],
                    &[
                        (0, 8.0, 3, Some(0.0)),
                        (0, 12.0, 7, None),
                        (0, 16.0, 7, None),
                    ],
                    told,
                );
                // **Too small to matter**: the heavy hit, the hobble and
                // the knockdown, each a round trip late (at 100 ms the
                // hobble up to 8.7 cm, eased; the fall's tip under a
                // degree).
                let struck = measured[0]
                    .by
                    .get(&Cause::Strike)
                    .cloned()
                    .unwrap_or_default();
                assert!(
                    struck.corrections >= 2,
                    "hits '{link}': the hobble and the fall corrected"
                );
                assert!(
                    struck.max_cm < 15.0 && struck.max_pitch_deg < 1.5,
                    "hits '{link}': {struck:?}"
                );
            }
        }
    }
    // **Walking into a standing Mech, his own prediction's** (contact's
    // slot 0, rammed's slot 1): told, its largest correction drawn is under
    // half the control's.
    for ((case, link, slot, told), told_cm) in &largest {
        let walker = (*case == "contact" && *slot == 0) || (*case == "rammed" && *slot == 1);
        if !*told || !walker {
            continue;
        }
        if let Some(control_cm) = largest.get(&(*case, *link, *slot, false)) {
            println!(
                "{case} '{link}': slot {slot}: largest drawn {control_cm:.1} cm untold, {told_cm:.1} cm told"
            );
            assert!(
                told_cm * 2.0 < *control_cm,
                "{case} '{link}': slot {slot}: told {told_cm:.1} cm, control {control_cm:.1} cm"
            );
        }
    }
}
