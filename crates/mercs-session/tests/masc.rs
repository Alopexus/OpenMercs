//! **A pilot's MASC on the archive's own Mechs** (`RULE` 147, ADR 0319;
//! `docs/behavior/masc-timing.md`).
//!
//! - Which of the archive's configurations carry it, by the original's own
//!   test, and what one of a stride's keys pushes on each of their chassis.
//! - A MASC Mech on `bet1scn1` with it on against off: the ground covered,
//!   the time to nine tenths of full speed, the heat and the jets' charge.
//! - The controls: a Mech without it, Classic, and a recording's ruleset
//!   from before 147 step a pressed key bit for bit as none.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test masc -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_formats::{mek, prj_directory};
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::flight_record::state_hash;
use mercs_session::rules::FlightRules;

/// Ticks a second.
const SECOND: i32 = 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `bet1scn1` under `ruleset` in `mech`, nothing shooting it, stepped until
/// the reactor runs.
fn seated(bytes: &[u8], ruleset: Ruleset, mech: &str) -> Session {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = ["bet1scn1", "--mech", mech].map(str::to_owned).to_vec();
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &Some(mech.to_owned()),
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
    let mut session = Session::new(runtime, PlayerController::new(pan));
    for _ in 0..60 * SECOND {
        if session.runtime.pilots[0].mech.power.running() {
            break;
        }
        session.step(&ActionState::default());
    }
    let flown = &session.runtime.pilots[0].mech;
    assert!(flown.power.running(), "{mech}");
    println!(
        "seated {mech}: {} t, movement {}, jump {}",
        flown.spec.tonnage, flown.spec.movement, flown.spec.jump
    );
    session
}

fn drive(throttle: f32, toggle_masc: bool) -> ActionState {
    ActionState {
        throttle,
        toggle_masc,
        ..ActionState::default()
    }
}

/// Every configuration of the archive whose construction would set the MASC
/// flag, by its resource name.
fn carriers(bytes: &[u8]) -> (usize, Vec<(String, mek::MekConfig)>) {
    let group = prj_directory::parse_group(bytes, "MEK").expect("the MEK group");
    let mut read = 0;
    let mut found = Vec::new();
    for entry in &group.resources {
        let Some(name) = group
            .symbols
            .iter()
            .find(|symbol| symbol.resource_id == entry.id)
            .map(|symbol| symbol.name.to_ascii_lowercase())
        else {
            continue;
        };
        let Ok(config) = prj_directory::resource_content(bytes, entry)
            .map_err(|_| ())
            .and_then(|content| mek::parse(content).map_err(|_| ()))
        else {
            continue;
        };
        read += 1;
        let active: Vec<Vec<u16>> = config
            .pieces
            .iter()
            .map(|piece| piece.active_critical_slots().to_vec())
            .collect();
        // Construction walks all twelve words of a section; this project
        // holds the counted ones.
        let whole: Vec<Vec<u16>> = config
            .pieces
            .iter()
            .map(|piece| piece.critical_slots.to_vec())
            .collect();
        assert_eq!(
            mercs_sim::masc::fitted(&active),
            mercs_sim::masc::fitted(&whole),
            "{name}: a MASC past its section's count"
        );
        if mercs_sim::masc::fitted(&active) {
            found.push((name, config));
        }
    }
    (read, found)
}

/// Whether `bet1scn1` seats `name`: the pilot's Mech is that
/// configuration's, MASC and all, and not the scene's own.
fn seats(session: &Session) -> bool {
    mercs_sim::masc::fitted(&session.runtime.pilots[0].mech.spec.critical_slots)
}

/// The first configuration of each chassis among the archive's MASC Mechs
/// that the scene seats, with a session on it.
fn mechs(bytes: &[u8]) -> Vec<(String, Session)> {
    let (read, found) = carriers(bytes);
    println!("{} of {read} configurations carry MASC:", found.len());
    for (name, config) in &found {
        println!(
            "  {name}: movement {}, jump {}",
            config.movement, config.jump
        );
    }
    let mut chassis = std::collections::BTreeSet::new();
    found
        .into_iter()
        .filter(|(name, _)| name.len() == 8 && chassis.insert(name[..3].to_owned()))
        // The Elemental's battle armour does not walk from this seat, with
        // its MASC or without.
        .filter(|(name, _)| !name.starts_with("ele"))
        .map(|(name, _)| {
            let session = seated(bytes, Ruleset::ENHANCED, &name);
            (name, session)
        })
        .filter(|(name, session)| {
            let seated = seats(session);
            if !seated {
                println!("  {name}: no Mech of the scene's, not flown");
            }
            seated
        })
        .collect()
}

/// The archive's MASC Mechs, and the original's push on each chassis: the
/// share of a full-throttle run its drive is pushed for, read off the flight.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_archives_masc_mechs_are_pushed_a_third_of_the_time() {
    let bytes = archive();
    let mechs = mechs(&bytes);
    assert!(!mechs.is_empty());
    for (name, mut session) in mechs {
        session.runtime.masc_malfunctions = false;
        assert!(session.runtime.pilots[0].mech.masc.is_some(), "{name}");
        session.step(&drive(1.0, true));
        for _ in 0..8 * SECOND {
            session.step(&drive(1.0, false));
        }
        let cycle = |session: &Session| {
            let phase = session.runtime.pilots[0].mech.gait_cycle.as_ref();
            phase.expect("a Mech's walk cycle").phase()
        };
        // Ten whole strides at the run's tempo.
        let key_ticks = cycle(&session).key_ticks;
        let ticks = key_ticks * 60;
        let pushed = (0..ticks)
            .filter(|_| {
                session.step(&drive(1.0, false));
                session.runtime.pilots[0].mech.masc.unwrap().pushing
            })
            .count();
        let share = pushed as f32 / ticks as f32;
        println!(
            "{name}: pushed {:.1} % of {ticks} ticks, a key {key_ticks}",
            share * 100.0
        );
        assert!((share - 1.0 / 3.0).abs() < 0.01, "{name}: {share}");
    }
}

/// What a run of `ticks` at full throttle from a standstill did.
struct Run {
    metres: f32,
    /// The mean speed over the last ten seconds, and the fastest of them,
    /// kph as the HUD has it.
    mean_kph: f32,
    top_kph: f32,
    /// The tick nine tenths of the unpushed command was reached.
    up_to_speed: i32,
    heat: f32,
    jump_fuel: i32,
}

fn run(session: &mut Session, engage: bool, seconds: i32) -> Run {
    let full = {
        let mech = &session.runtime.pilots[0].mech;
        mercs_sim::movement::classic_commanded_speed(
            1.0,
            mercs_sim::movement::classic_movement_capacity(mech.spec.movement, mech.pace_gravity()),
        )
    };
    let kph = |units: f32| units * SECOND as f32 / 100.0 * 3.6;
    let mut out = Run {
        metres: 0.0,
        mean_kph: 0.0,
        top_kph: 0.0,
        up_to_speed: 0,
        heat: 0.0,
        jump_fuel: 0,
    };
    let last = 10 * SECOND;
    for tick in 0..seconds * SECOND {
        session.step(&drive(1.0, engage && tick == 0));
        let mech = &session.runtime.pilots[0].mech;
        let speed = mech.motion_x.velocity.hypot(mech.motion_z.velocity);
        out.metres += speed / 100.0;
        if out.up_to_speed == 0 && speed >= 0.9 * full {
            out.up_to_speed = tick + 1;
        }
        if tick >= seconds * SECOND - last {
            out.mean_kph += kph(speed) / last as f32;
            out.top_kph = out.top_kph.max(kph(speed));
        }
    }
    let mech = &session.runtime.pilots[0].mech;
    out.heat = mech.heat.current;
    out.jump_fuel = mech.jump_fuel;
    out
}

/// **MASC on against off, on the ground of `bet1scn1`**, for the first MASC
/// Mech of the archive with jump jets and the first without.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_masc_mech_covers_more_of_bet1scn1_and_keeps_its_jets() {
    let bytes = archive();
    let found = mechs(&bytes);
    let jump = |session: &Session| session.runtime.pilots[0].mech.spec.jump;
    let jets = found.iter().find(|(_, session)| jump(session) > 0);
    let none = found.iter().find(|(_, session)| jump(session) <= 0);
    for (name, session) in [jets, none].into_iter().flatten() {
        let has_jets = jump(session) > 0;
        let mut off = seated(&bytes, Ruleset::ENHANCED, name);
        let mut on = seated(&bytes, Ruleset::ENHANCED, name);
        on.runtime.masc_malfunctions = false;
        let fuel = off.runtime.pilots[0].mech.jump_fuel;
        let (a, b) = (run(&mut off, false, 25), run(&mut on, true, 25));
        println!("{name}, 25 s at full throttle from a standstill, off then on:");
        for r in [&a, &b] {
            println!(
                "  {:.0} m, last 10 s mean {:.1} kph, fastest {:.1}; 0.9 of full after {} ticks; heat {:.2}; charge {}",
                r.metres, r.mean_kph, r.top_kph, r.up_to_speed, r.heat, r.jump_fuel
            );
        }
        let ratio = b.mean_kph / a.mean_kph;
        println!("  on against off: {ratio:.3}");
        assert!((1.12..1.22).contains(&ratio), "{name}: {ratio}");
        assert!(b.up_to_speed < a.up_to_speed, "{name}: quicker away");
        assert!((b.heat - a.heat).abs() < 0.5, "{name}: no heat of its own");
        // Past the 9.94 s the jets' charge would have lasted.
        assert_eq!(b.jump_fuel, fuel, "{name}: the jets' charge is theirs");
        assert_eq!(has_jets, fuel > 0);
        assert!(on.runtime.pilots[0].mech.masc.unwrap().engaged);
    }
}

/// **The controls**: a Mech without MASC under Enhanced, and a MASC Mech
/// under Classic and under a recording's ruleset from before 147, step a
/// pressed key bit for bit as none.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_masc_key_changes_nothing_without_the_rule_or_the_equipment() {
    let bytes = archive();
    let masc = mechs(&bytes).remove(0).0;
    let mut cut = mercs_campaign::save::encode_ruleset(&Ruleset::ENHANCED);
    cut.pop();
    cut[..2].copy_from_slice(&146u16.to_le_bytes());
    let before = mercs_campaign::save::decode_ruleset(&cut).expect("a 146 recording");
    for (label, ruleset, mech) in [
        ("no MASC, Enhanced", Ruleset::ENHANCED, "catapult"),
        ("Classic", Ruleset::CLASSIC, masc.as_str()),
        ("a 146 recording", before, masc.as_str()),
    ] {
        let mut pressed = seated(&bytes, ruleset, mech);
        let mut plain = seated(&bytes, ruleset, mech);
        assert_eq!(seats(&pressed), mech != "catapult", "{label}: {mech}");
        for tick in 0..8 * SECOND {
            pressed.step(&drive(1.0, tick % 60 == 0));
            plain.step(&drive(1.0, false));
            assert!(pressed.runtime.pilots[0].mech.masc.is_none(), "{label}");
            assert_eq!(
                state_hash(&pressed.runtime),
                state_hash(&plain.runtime),
                "{label} at {tick}"
            );
        }
        println!("{label} ({mech}): the key steps as none for 8 s");
    }
}
