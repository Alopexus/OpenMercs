//! **A flamer's fire on another pilot's Mech rides it** (ADR 0122, part
//! three's third amendment; the flamer-place lane's finding of 2026-11-05).
//!
//! The simulation's `step_effects` moves a tracking effect (effect 10, a
//! flamer's or an inferno's fire, set on the Mech it struck:
//! `EffectPool::follow`) to that Mech's place each step, as the original's
//! pool update reads the effect's node, parented to the struck actor
//! (`0x10012881`). Until this test's fix it found only pilot 0's Mech and
//! the AI actors' by their shot-source handles, so on a server a fire on
//! pilot 1 or later stayed where it struck, and its pulse burnt there.
//!
//! The match as `mercs-server --map FRE2 --pilots 4` assembles it
//! (`find_map`, `map_seats`, `assemble_match`; ADR 0129's `hit_sections`),
//! stepped as the server steps it, under each preset's ruleset. A shooter
//! stands 25 m behind a target, both facing the same way, the others 5 km
//! off; the shooter's first mount is made a `FLAMER` and pulled once. Once
//! the target carries a fire, he walks away at full throttle. Each second:
//! the fire's place and the target's (the first fire set on him), the
//! distance between them, the fires on him, and the heat his fires' pulse
//! gave him in that second. **The pulse's heat is delivered here**
//! (`SplashHeat::Delivered`): under the recovery's `Unread`, both presets',
//! it reaches no Mech's heat (`mercs_sim::splash_heat`), so the shipped
//! rule would show the pulse as nothing wherever it is. Two cases: pilot 1
//! set alight by pilot 0 (the finding), and pilot 0 by pilot 1 (the
//! control: pilot 0's fire rode before the fix).
//!
//! Then the same through **a client's copy** of the match, posed and given
//! the impacts as `net_play` gives them, with and without the copy's own
//! follow; and **on a loopback server** (`127.0.0.1:0`), two bots walking
//! their flights with a fire set on each by the host (`HostConfig::flames`),
//! the host's truth held to their Mechs' places.
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test fires -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mercs_campaign::ruleset::Ruleset;
use mercs_net::delta::ActorId;
use mercs_net::msg::{HandshakeTerms, Tick};
use mercs_server::bot::{self, BotConfig};
use mercs_server::host::{self, HostConfig};
use mercs_session::Session;
use mercs_session::flight_record::Flight;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::random::ClassicRandom;
use mercs_sim::weapons::WeaponMount;

const MAP: &str = "FRE2";
const MECH: &str = "cat00std";
const SEATS: usize = 4;
/// The persistent fire's effect index (a flamer's and both infernos').
const FIRE: usize = 10;
/// Ticks a second (181, the original's legacy second).
const SECOND: u32 = 181;
/// How long the target walks once alight, seconds: past the fire's 905
/// ticks.
const WALKING: u32 = 6;

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match as `mercs-server --map FRE2 --pilots 4` assembles it under
/// `rules`, every seat a pilot's.
fn assembled(path: &str, bytes: &[u8], rules: Ruleset) -> Session {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), MAP).expect("the map");
    let settings =
        mercs_server::match_settings(bytes, &map.scene(), MECH, rules).expect("the configuration");
    let seats = mercs_server::map_seats(bytes, &map, SEATS, &[MECH.to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, &[])
        .expect("the match assembles")
        .session
}

/// Stand a Mech at `at` on the ground, at rest, whole and cool, facing
/// `heading`.
fn stand(mech: &mut MechState, at: Vector3, heading: f32) {
    mech.sections = mech.undamaged;
    mech.position = at;
    mech.integrated_position = at;
    mech.heading_degrees = heading;
    mech.motion_x.velocity = 0.0;
    mech.motion_y.velocity = 0.0;
    mech.motion_z.velocity = 0.0;
    mech.heat.current = 0.0;
    mech.heat.input = 0.0;
}

fn ground(runtime: &MissionRuntime, x: f32, z: f32, above: f32) -> Vector3 {
    let y = runtime.support.height_below(x, z, above + 1.0e5);
    Vector3 { x, y, z }
}

/// **Two places 25 m apart along +z on level ground**, the nearest to
/// `start` on a 10 m grid whose ground from the one to the other stays
/// within half a metre of the first.
fn level_pair(runtime: &MissionRuntime, start: Vector3) -> (Vector3, Vector3) {
    let mut best: Option<(f32, Vector3, Vector3)> = None;
    for i in -30..=30 {
        for j in -30..=30 {
            let (x, z) = (start.x + i as f32 * 1_000.0, start.z + j as f32 * 1_000.0);
            let a = ground(runtime, x, z, start.y);
            let level = (0..=5).all(|k| {
                let b = ground(runtime, x, z + k as f32 * 500.0, start.y);
                (b.y - a.y).abs() < 50.0
            });
            let d = (i * i + j * j) as f32;
            if level && best.is_none_or(|(e, _, _)| d < e) {
                best = Some((d, a, ground(runtime, x, z + 2_500.0, start.y)));
            }
        }
    }
    let (_, a, b) = best.expect("level ground near the start");
    (a, b)
}

fn metres(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt() / 100.0
}

/// One second's row.
#[derive(Debug, Clone, Copy)]
struct Row {
    second: u32,
    fire: Option<Vector3>,
    mech: Vector3,
    fires_on: usize,
    heat: f32,
}

/// What one case measured.
#[derive(Debug, Default)]
struct Case {
    /// Ticks from the trigger to the target's first fire.
    alight_after: Option<u32>,
    rows: Vec<Row>,
    /// The farthest the first fire was from the target's place while it
    /// lived, metres.
    farthest: f32,
    /// The pulse's heat on the target from his second second of walking.
    heat_walking: f32,
    /// What the shooter's stream met before the target was alight: the
    /// impacts by what they struck.
    struck: std::collections::BTreeMap<u32, u32>,
    /// The client's copy: ticks its first fire on the target burnt, and
    /// the farthest that fire's place stood from his posed Mech, metres.
    copy_fires: u32,
    copy_farthest: f32,
}

/// **One step of a net game's client copy** (`net_play`'s order): every
/// pilot posed where the server has him, the step's impacts presented
/// (`present_impact`, set on the Mech each struck), the fires moved with
/// their Mechs when `follows` (`follow_tracking_effects`, the fix; without
/// it, the copy as it was), and the pool aged a tick.
fn present(
    copy: &mut MissionRuntime,
    server: &MissionRuntime,
    follows: bool,
    random: &mut ClassicRandom,
) {
    for (to, from) in copy.pilots.iter_mut().zip(&server.pilots) {
        to.mech.position = from.mech.position;
        to.mech.heading_degrees = from.mech.heading_degrees;
    }
    for impact in &server.step_impacts {
        let _ = copy.present_impact(
            impact.impact_effect,
            impact.position,
            Some(impact.source),
            Some(impact.target),
            random,
        );
    }
    if follows {
        copy.follow_tracking_effects();
    }
    let support = &copy.support;
    let _ = copy
        .effects
        .advance(1, &|at| support.height_at(at.x, at.z, at.y), random);
}

/// `shooter` sets `target` alight with one flamer pull from 25 m behind
/// him; then `target` walks away for [`WALKING`] seconds. With `copy`, a
/// client's copy of the match is given each step as the client is
/// ([`present`]).
fn burn(
    session: &mut Session,
    shooter: usize,
    target: usize,
    mut copy: Option<(&mut Session, bool)>,
) -> Case {
    let mut random = ClassicRandom::new();
    let runtime = &mut session.runtime;
    let pilots = runtime.pilots.len();
    let idle = vec![MechInput::default(); pilots];
    for _ in 0..4_000 {
        if runtime.pilots.iter().all(|p| p.mech.power.running()) && runtime.damage_live() {
            break;
        }
        let _ = runtime.step_pilots(&idle);
    }
    assert!(runtime.damage_live(), "the match never went live");
    runtime.splash_heat = mercs_sim::splash_heat::SplashHeat::Delivered;
    // The pair, 25 m apart, facing +z, on level ground near pilot 0's
    // start (the stream flies level from the shooter's torso); the others
    // 5 km off.
    let start = runtime.pilots[0].mech.position;
    let (behind, ahead) = level_pair(runtime, start);
    for p in 0..pilots {
        let at = if p == shooter {
            behind
        } else if p == target {
            ahead
        } else {
            let angle = p as f32 * 1.3;
            ground(
                runtime,
                start.x + 500_000.0 * angle.sin(),
                start.z + 500_000.0 * angle.cos(),
                start.y,
            )
        };
        stand(&mut runtime.pilots[p].mech, at, 0.0);
    }
    for slot in &mut runtime.pilots[target].mech.slots {
        slot.destroyed = true;
    }
    let flamer = mercs_sim::weapon_catalog::index_of("FLAMER").expect("FLAMER");
    let class = mercs_sim::weapon_catalog::class(flamer).expect("its class");
    let mech = &mut runtime.pilots[shooter].mech;
    mech.slots[0].mount = WeaponMount {
        catalog_index: Some(flamer),
        ..WeaponMount::ungrouped(class)
    };
    mech.spec.weapons[0] = mech.slots[0].mount;
    let id = runtime.shot_source(target);
    println!("  shooter pilot {shooter} at {behind:?}, target pilot {target} ({id}) at {ahead:?}");

    let mut case = Case::default();
    let mut first: Option<u32> = None;
    let mut heat = 0.0f32;
    let mut walked = 0u32;
    for tick in 0..(SECOND * (WALKING + 3)) {
        let mut inputs = idle.clone();
        inputs[shooter] = MechInput {
            selected_weapon: Some(0),
            fire: tick == 0,
            ..MechInput::default()
        };
        if case.alight_after.is_some() {
            inputs[target].throttle = 1.0;
        }
        let _ = runtime.step_pilots(&inputs);
        if case.alight_after.is_none() {
            for impact in &runtime.step_impacts {
                *case.struck.entry(impact.target).or_default() += 1;
            }
        }
        if let Some((copy, follows)) = copy.as_mut() {
            present(&mut copy.runtime, runtime, *follows, &mut random);
            let mech = copy.runtime.pilots[target].mech.position;
            let on = copy
                .runtime
                .effects
                .live()
                .filter(|e| e.index == FIRE && e.anchor == Some(id))
                .min_by_key(|e| e.generation);
            if let Some(fire) = on {
                case.copy_fires += 1;
                case.copy_farthest = case.copy_farthest.max(metres(fire.position, mech));
            }
        }
        heat += runtime.pilots[target]
            .hits
            .iter()
            .filter(|h| h.heat > 0.0 && h.heat < 0.1)
            .map(|h| h.heat)
            .sum::<f32>();
        let on: Vec<_> = runtime
            .effects
            .live()
            .filter(|e| e.index == FIRE && e.anchor == Some(id))
            .copied()
            .collect();
        if case.alight_after.is_none() && !on.is_empty() {
            case.alight_after = Some(tick);
            first = Some(on[0].generation);
            heat = 0.0;
        }
        let Some(since) = case.alight_after else {
            continue;
        };
        let mech = runtime.pilots[target].mech.position;
        let fire = on
            .iter()
            .find(|e| Some(e.generation) == first)
            .map(|e| e.position);
        if let Some(at) = fire {
            case.farthest = case.farthest.max(metres(at, mech));
        }
        if (tick - since) % SECOND == 0 {
            case.rows.push(Row {
                second: (tick - since) / SECOND,
                fire,
                mech,
                fires_on: on.len(),
                heat,
            });
            // From the second second on: by then he has walked out of the
            // place the fire struck.
            if (tick - since) >= 2 * SECOND {
                case.heat_walking += heat;
            }
            heat = 0.0;
            walked += 1;
        }
        if walked > WALKING {
            break;
        }
    }
    case
}

fn print(label: &str, case: &Case) {
    println!(
        "{label}: alight {} ticks after the pull; the first fire at most {:.1} m from his Mech; \
         the pulse's heat on him while he walked {:.3}",
        case.alight_after
            .map_or_else(|| "never".to_owned(), |t| t.to_string()),
        case.farthest,
        case.heat_walking
    );
    println!(
        "  impacts before he was alight, by what they struck: {:?}",
        case.struck
    );
    for row in &case.rows {
        let fire = row.fire.map_or_else(
            || "out".to_owned(),
            |f| {
                format!(
                    "[{:.1}, {:.1}, {:.1}] m, {:.1} m off",
                    f.x / 100.0,
                    f.y / 100.0,
                    f.z / 100.0,
                    metres(f, row.mech)
                )
            },
        );
        println!(
            "  {} s: fire {fire}; his Mech [{:.1}, {:.1}, {:.1}] m; {} fires on him; \
             their pulse's heat that second {:.3}",
            row.second,
            row.mech.x / 100.0,
            row.mech.y / 100.0,
            row.mech.z / 100.0,
            row.fires_on,
            row.heat
        );
    }
}

/// **The fire rides whichever pilot it struck**, pilot 1's as pilot 0's,
/// under both presets: it stays within a metre of his Mech while it lives,
/// and its pulse heats him while he walks (with the heat delivered).
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn a_flamer_s_fire_rides_another_pilot_s_mech() {
    let (path, bytes) = archive();
    let mut failures = Vec::new();
    for (preset, rules) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        for (shooter, target) in [(0, 1), (1, 0)] {
            let mut session = assembled(&path, &bytes, rules);
            let case = burn(&mut session, shooter, target, None);
            let label = format!("{preset}, pilot {target} set alight by pilot {shooter}");
            print(&label, &case);
            if case.alight_after.is_none() {
                failures.push(format!("{label}: never alight"));
                continue;
            }
            if case.farthest > 1.0 {
                failures.push(format!(
                    "{label}: the fire was {:.1} m from his Mech",
                    case.farthest
                ));
            }
            if case.heat_walking <= 0.0 {
                failures.push(format!("{label}: no heat from the pulse while he walked"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// **A client's copy moves another pilot's fire with him** (part three's
/// third amendment, its second point): pilot 1 set alight by pilot 0 as
/// above, and a copy of the match (assembled as the server's, as the
/// client's is) given each step as `net_play` gives it ([`present`]). The
/// fire's own place in the copy (its card's under Classic and
/// `MERCS_FLAMER_AT=feet`) against pilot 1's posed Mech: without the
/// copy's follow (the control, the client as it was) and with it.
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn the_client_s_copy_moves_another_pilot_s_fire_with_him() {
    let (path, bytes) = archive();
    let mut failures = Vec::new();
    for (preset, rules) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        for follows in [false, true] {
            let mut session = assembled(&path, &bytes, rules);
            let mut copy = assembled(&path, &bytes, rules);
            let case = burn(&mut session, 0, 1, Some((&mut copy, follows)));
            let label = format!(
                "{preset}, the copy {}",
                if follows { "following" } else { "as it was" }
            );
            println!(
                "{label}: its first fire on pilot 1 burnt {} ticks, at most {:.1} m from his posed Mech \
                 (the server's: at most {:.1} m)",
                case.copy_fires, case.copy_farthest, case.farthest
            );
            if case.copy_fires < 800 {
                failures.push(format!(
                    "{label}: the copy's fire burnt {} ticks",
                    case.copy_fires
                ));
            }
            if follows && case.copy_farthest > 1.0 {
                failures.push(format!("{label}: {:.1} m off", case.copy_farthest));
            }
            if !follows && case.copy_farthest < 10.0 {
                failures.push(format!(
                    "{label}: the control stayed within {:.1} m: the case tells nothing",
                    case.copy_farthest
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ------------------------------------------------------------ the loopback

/// When the host sets the fires, seconds after it starts: both Mechs up
/// and walking their flights.
const FLAME_AT: f64 = 12.0;
/// How long the pilots fly, seconds: the fire's 905 ticks after it.
const FLYING: f64 = 20.0;

fn flight_named(name: &str) -> Flight {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../tools/perf/standard-run/{name}.flight.json"));
    Flight::load(&path).expect("the standard run's flight")
}

/// **A host on the loopback over FRE2 with two seats under `rules`**,
/// recording, the pulse's heat delivered (as [`burn`]), and a fire set on
/// both pilots' Mechs at [`FLAME_AT`] (`HostConfig::flames`); two bots
/// fly the standard run's flight. The truth, and each slot's Mech's id.
fn fly_burning(bytes: &[u8], rules: Ruleset) -> (host::Truth, Vec<ActorId>) {
    let prj = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let (map, mwm_hash) =
        mercs_server::find_map(Path::new(&prj), MAP).expect("the map beside the archive");
    let seats = mercs_server::map_seats(bytes, &map, 2, &[MECH.to_owned()]).expect("the seats");
    let settings = mercs_server::match_settings(bytes, &map.scene(), MECH, rules)
        .expect("the configuration is in the archive");
    let mut session = mercs_session::net_game::assemble_map(bytes, &settings, &map, &seats)
        .expect("the map assembles with its seats")
        .session;
    session.runtime.splash_heat = mercs_sim::splash_heat::SplashHeat::Delivered;
    let mechs: Vec<ActorId> = (0..session.runtime.pilots.len())
        .map(|p| session.runtime.shot_source(p))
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
    config.flames = mechs
        .iter()
        .map(|&id| (id, Duration::from_secs_f64(FLAME_AT)))
        .collect();
    let h = host::start(config, session).expect("the host starts");
    let mut bots = Vec::new();
    for n in 0..2 {
        let mut c = BotConfig::new(
            h.local_addr(),
            &format!("Pilot{n}"),
            mercs_server::archive_hash(bytes),
        );
        c.fingerprint = Some(h.fingerprint());
        c.seconds = FLYING;
        c.flight = Some(flight_named("bet1scn1-enhanced"));
        bots.push(std::thread::spawn(move || {
            bot::run(&c).expect("the pilot flies")
        }));
        std::thread::sleep(Duration::from_millis(500));
    }
    for b in bots {
        let _ = b.join().expect("a pilot's thread");
    }
    std::thread::sleep(Duration::from_millis(200));
    h.stop();
    let report = h.join();
    (report.truth.expect("recorded"), mechs)
}

/// What the truth says of the fires on one pilot's Mech.
#[derive(Debug, Default)]
struct Ridden {
    /// Ticks a fire burnt on him, and the first and last.
    ticks: u32,
    first: Option<Tick>,
    last: Option<Tick>,
    /// The farthest a fire on him was from his Mech, metres.
    farthest: f64,
    /// How far his Mech went while it burnt, metres.
    walked: f64,
    /// The heat his blows carried from two seconds after the fire was set
    /// to its end: its pulse's, once he has left the place it was set.
    heat_after_two: f32,
}

fn ridden(truth: &host::Truth, mechs: &[ActorId], p: usize) -> Ridden {
    let id = mechs[p];
    let mut r = Ridden::default();
    let mut from: Option<[f64; 3]> = None;
    for (&tick, fires) in &truth.fires {
        let Some(mech) = truth.positions.get(&tick).and_then(|m| m.get(&id)) else {
            continue;
        };
        for fire in fires.iter().filter(|f| f.on == id) {
            let d = (0..3)
                .map(|k| (fire.at[k] - mech[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            r.farthest = r.farthest.max(d / 100.0);
        }
        if fires.iter().any(|f| f.on == id) {
            r.ticks += 1;
            r.first.get_or_insert(tick);
            r.last = Some(tick);
            let start = *from.get_or_insert(*mech);
            r.walked = r
                .walked
                .max(((mech[0] - start[0]).powi(2) + (mech[2] - start[2]).powi(2)).sqrt() / 100.0);
        }
    }
    if let (Some(first), Some(last)) = (r.first, r.last) {
        r.heat_after_two = truth
            .heat_taken
            .range(first + Tick::from(2 * SECOND)..=last)
            .map(|(_, heat)| heat.get(p).copied().unwrap_or(0.0))
            .sum();
    }
    r
}

/// **On a loopback server the fire rides pilot 1 and burns him as it
/// rides and burns pilot 0**, under both presets: a fire set on each
/// walking pilot's Mech by the host (`HostConfig::flames`), the truth's
/// fires against his Mech's place each tick. Each pilot must have walked
/// while it burnt (else riding proves nothing).
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn on_a_loopback_server_the_fire_rides_every_pilot() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("the archive");
    let mut failures = Vec::new();
    for (preset, rules) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let (truth, mechs) = fly_burning(&bytes, rules);
        for p in 0..2 {
            let r = ridden(&truth, &mechs, p);
            println!(
                "{preset}, pilot {p} ({}): a fire on him {} ticks (ticks {:?} to {:?}), at most \
                 {:.2} m from his Mech; he walked {:.1} m meanwhile; its pulse's heat from 2 s on {:.3}",
                mechs[p], r.ticks, r.first, r.last, r.farthest, r.walked, r.heat_after_two
            );
            let label = format!("{preset}, pilot {p}");
            if r.ticks < 800 {
                failures.push(format!("{label}: a fire burnt on him {} ticks", r.ticks));
            }
            if r.walked < 10.0 {
                failures.push(format!(
                    "{label}: walked {:.1} m, too little to tell",
                    r.walked
                ));
            }
            if r.farthest > 1.0 {
                failures.push(format!("{label}: the fire was {:.1} m off", r.farthest));
            }
            if r.heat_after_two <= 0.0 {
                failures.push(format!("{label}: no pulse's heat after two seconds"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
