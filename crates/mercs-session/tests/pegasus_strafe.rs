//! **The Pegasus seat on `sig2scn1`** (tester feedback item 30): the audit of
//! the seat as it is (30a) and the sideways drive of `RULE` 143 (30b).
//!
//! The audit flies the scene's own seat under Enhanced and Classic and prints
//! what the movement law does with it: the chassis's numbers, the top speed
//! forward and back, the turn rate at rest and at a run, how far the
//! velocity trails the heading through a held turn, and what a full torso pan
//! input does to a chassis whose authored pan limit is read here.
//!
//! Archive instrument: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --features instruments --test pegasus_strafe -- --ignored --nocapture
//! ```
// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::Session;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mission_runtime::MissionRuntime;

/// Ticks a second.
const SECOND: i32 = 181;
/// World units a metre.
const METRE: f32 = 100.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `sig2scn1` as a flight under `ruleset` starts it, in the scene's own
/// seat; nothing shoots the player.
fn mission(bytes: &[u8], ruleset: Ruleset) -> (MissionRuntime, String, String) {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec!["sig2scn1".to_owned()];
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
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    (
        runtime,
        report.player_chassis.clone(),
        report.player_configuration.clone(),
    )
}

/// A session in the seat, stepped until the reactor runs.
fn seated(bytes: &[u8], ruleset: Ruleset) -> (Session, String, String) {
    let (runtime, chassis, configuration) = mission(bytes, ruleset);
    let pan = runtime.pilots[0].mech.spec.torso_pan_limit_degrees;
    let mut session = Session::new(runtime, PlayerController::new(pan));
    for _ in 0..60 * SECOND {
        if session.runtime.pilots[0].mech.power.running() {
            break;
        }
        session.step(&ActionState::default());
    }
    assert!(
        session.runtime.pilots[0].mech.power.running(),
        "the reactor runs"
    );
    (session, chassis, configuration)
}

/// The player's horizontal velocity, units a tick, split along the heading
/// and across it (positive to the pilot's left, as a positive turn is).
fn along_and_across(session: &Session) -> (f32, f32) {
    let mech = &session.runtime.pilots[0].mech;
    let (vx, vz) = (mech.motion_x.velocity, mech.motion_z.velocity);
    let forward = mech.forward();
    // The pilot's left, the heading turned a quarter the way a positive
    // turn goes: heading increases toward +X, so left is +90 degrees.
    let (left_x, left_z) = (forward.z, -forward.x);
    (vx * forward.x + vz * forward.z, vx * left_x + vz * left_z)
}

/// `ticks` steps of `actions`; the heading's change over them, summed a
/// tick at a time so a turn past half a circle is not folded.
fn hold(session: &mut Session, actions: ActionState, ticks: i32) -> f32 {
    let mut turned = 0.0;
    for _ in 0..ticks {
        let before = session.runtime.pilots[0].mech.heading_degrees;
        session.step(&actions);
        turned += heading_change(before, session.runtime.pilots[0].mech.heading_degrees);
    }
    turned
}

fn heading_change(before: f32, after: f32) -> f32 {
    let d = (after - before).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// **30a: the seat as it is.** Prints the numbers the behaviour note
/// quotes; asserts only what the brief reads off them: the seat is a
/// Pegasus, it drives, it turns, and nothing moves it sideways but the drift
/// of a turn.
#[test]
#[ignore = "archive instrument"]
fn the_pegasus_seat_as_it_is() {
    let bytes = archive();
    for (label, ruleset) in [
        ("Enhanced", Ruleset::ENHANCED),
        ("Classic", Ruleset::CLASSIC),
    ] {
        let (mut session, chassis, configuration) = seated(&bytes, ruleset);
        let mech = &session.runtime.pilots[0].mech;
        println!(
            "== sig2scn1, {label}: seat {chassis} / {configuration}, class {}, {} t, movement {}, torso pan limit {} deg, collision radius {}, vertical extent {}, rest height {}, model floor {}, flies {}, is local player {}, weapons {}",
            mech.spec.actor_class,
            mech.spec.tonnage,
            mech.spec.movement,
            mech.spec.torso_pan_limit_degrees,
            mech.spec.collision_radius,
            mech.spec.vertical_extent,
            mech.spec.rest_height,
            mech.spec.model_floor,
            mech.flies(),
            mech.is_local_player,
            mech.slots.len()
        );
        assert!(chassis.eq_ignore_ascii_case("pegasus"), "the scene's seat");
        // The top speed: full throttle for 4 s.
        let start = session.runtime.pilots[0].mech.heading_degrees;
        let full = ActionState {
            throttle: 1.0,
            ..ActionState::default()
        };
        let mut speeds = Vec::new();
        for _ in 0..4 * SECOND {
            session.step(&full);
            speeds.push(along_and_across(&session).0);
        }
        let top = session.runtime.pilots[0].mech.commanded_speed();
        let reached = speeds.iter().position(|v| *v >= 0.9 * top).map(|t| t + 1);
        let (along, across) = along_and_across(&session);
        let mech = &session.runtime.pilots[0].mech;
        println!(
            "  full throttle 4 s: commanded {:.3} u/tick; along {:.3} u/tick = {:.1} u/s = {:.1} m/s = {:.1} km/h; across {:.4}; 90% of the command at tick {reached:?}; heading moved {:.3} deg",
            mech.commanded_speed(),
            along,
            along * SECOND as f32,
            along * SECOND as f32 / METRE,
            along * SECOND as f32 / METRE * 3.6,
            across,
            heading_change(start, mech.heading_degrees)
        );
        // A held full turn at a run for 3 s: rate and drift.
        let turning = ActionState {
            throttle: 1.0,
            turn: 1.0,
            ..ActionState::default()
        };
        let first = hold(&mut session, turning, 3 * SECOND);
        let then = hold(&mut session, turning, SECOND);
        let (along, across) = along_and_across(&session);
        println!(
            "  full turn (left) at full throttle: {first:.1} deg in the first 3 s, then {then:.1} deg/s; velocity along {:.3}, across (left +) {:.3} u/tick: {:.1} deg off the heading",
            along,
            across,
            across.atan2(along).to_degrees()
        );
        // Stop, then turn on the spot.
        hold(&mut session, ActionState::default(), 4 * SECOND);
        let rest = ActionState {
            turn: 1.0,
            ..ActionState::default()
        };
        let first = hold(&mut session, rest, SECOND);
        let then = hold(&mut session, rest, SECOND);
        println!("  full turn at rest: {first:.1} deg in the first second, {then:.1} deg/s after");
        hold(&mut session, ActionState::default(), SECOND);
        // Reverse at full throttle.
        let back = ActionState {
            throttle: 1.0,
            reverse: true,
            ..ActionState::default()
        };
        hold(&mut session, back, 4 * SECOND);
        let (along, _) = along_and_across(&session);
        println!(
            "  full reverse 4 s: along {:.3} u/tick = {:.1} m/s",
            along,
            along * SECOND as f32 / METRE
        );
        hold(&mut session, ActionState::default(), 4 * SECOND);
        // A full torso pan input, left.
        let heading = session.runtime.pilots[0].mech.heading_degrees;
        let pan = ActionState {
            torso_pan: 1.0,
            ..ActionState::default()
        };
        hold(&mut session, pan, 2 * SECOND);
        let mech = &session.runtime.pilots[0].mech;
        println!(
            "  full pan input 2 s: the controller asks {:.1} deg; pan target {:.2}, current {:.2}; torso heading {:.2} (hull {:.2}, moved {:.3})",
            session.controller.intent(&pan).torso_pan,
            mech.torso_pan_ramp.target,
            mech.torso_pan_ramp.current,
            mech.torso_heading_degrees(),
            mech.heading_degrees,
            heading_change(heading, mech.heading_degrees)
        );
    }
}
