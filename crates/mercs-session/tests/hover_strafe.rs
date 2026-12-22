//! **Strafing in the Pegasus on `sig2scn1`** (tester feedback item 30,
//! `RULE` 143, ADR 0283): the scene's own seat, flown through the session as
//! a flight steps it.
//!
//! - Under Enhanced the seat is armed, a held strafe builds a sideways speed
//!   with the heading unchanged, the throttle drives as before and the two
//!   together keep within the stated total; under Classic, and under a
//!   recording's ruleset from before 143, nothing strafes and a held strafe
//!   steps bit for bit as none.
//! - Strafing into the canyon's wall stops where driving into it stops.
//! - The same strafing flight steps the same twice (what a recording's
//!   replay needs).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test hover_strafe -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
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

/// `sig2scn1` under `ruleset` in the scene's own seat, nothing shooting it,
/// stepped until the reactor runs.
fn seated(bytes: &[u8], ruleset: Ruleset) -> Session {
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
    assert!(
        report.player_chassis.eq_ignore_ascii_case("pegasus"),
        "the scene's seat"
    );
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
    assert!(session.runtime.pilots[0].mech.power.running());
    session
}

/// The velocity along the heading and across it (left positive), units a
/// tick.
fn along_and_across(session: &Session) -> (f32, f32) {
    let mech = &session.runtime.pilots[0].mech;
    let forward = mech.forward();
    let left = mercs_sim::hover_strafe::left_of(forward);
    let (vx, vz) = (mech.motion_x.velocity, mech.motion_z.velocity);
    (vx * forward.x + vz * forward.z, vx * left.x + vz * left.z)
}

fn hold(session: &mut Session, actions: ActionState, ticks: i32) {
    for _ in 0..ticks {
        session.step(&actions);
    }
}

const FULL: ActionState = ActionState {
    throttle: 1.0,
    reverse: false,
    turn: 0.0,
    torso_pan: 0.0,
    torso_tilt: 0.0,
    strafe: 0.0,
    jump: false,
    fire: false,
    fire_group: None,
    fire_groups: 0,
    group_grid: 0,
    fire_all: false,
    fire_current_group: false,
    next_weapon_group: false,
    toggle_group_fire: false,
    assign_weapon_group: None,
    jump_left: false,
    jump_right: false,
    jump_forward: false,
    jump_backward: false,
    feet_to_torso: false,
    toggle_masc: false,
};

fn strafe(by: f32) -> ActionState {
    ActionState {
        strafe: by,
        ..ActionState::default()
    }
}

/// The full-throttle forward speed the seat runs at, units a tick, read off
/// a fresh seat's straight run.
fn full_speed(bytes: &[u8]) -> f32 {
    let mut session = seated(bytes, Ruleset::ENHANCED);
    hold(&mut session, FULL, 6 * SECOND);
    session.runtime.pilots[0].mech.commanded_speed()
}

/// A seat facing `heading`.
fn facing(bytes: &[u8], ruleset: Ruleset, heading: f32) -> Session {
    let mut session = seated(bytes, ruleset);
    let mech = &mut session.runtime.pilots[0].mech;
    mech.heading_degrees = heading.rem_euclid(360.0);
    mech.previous_heading_degrees = mech.heading_degrees;
    session
}

/// **A heading the spawn has a clear run toward**: the first of a twelfth
/// of a turn apart whose straight run at full throttle is still at nine
/// tenths of full after six seconds.
fn open_heading(bytes: &[u8], full: f32) -> f32 {
    (0..12)
        .map(|step| step as f32 * 30.0)
        .find(|&heading| {
            let mut session = facing(bytes, Ruleset::ENHANCED, heading);
            hold(&mut session, FULL, 6 * SECOND);
            along_and_across(&session).0 > 0.9 * full
        })
        .expect("a clear run from the spawn")
}

/// **Enhanced strafes, Classic and an older recording do not** (item 30's
/// acceptance): A and D's demand builds a signed sideways speed with the
/// heading unchanged, the throttle drives as before, and both together keep
/// within the stated total.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn the_pegasus_strafes_under_enhanced_and_not_under_classic() {
    let bytes = archive();
    let full = full_speed(&bytes);
    println!("sig2scn1: the Pegasus's full-throttle command {full:.3} units a tick");
    assert!(full > 10.0);

    let open = open_heading(&bytes, full);
    println!("sig2scn1: a clear run from the spawn toward heading {open}");
    // A, facing a quarter turn to the right of the clear run: to the left.
    let mut session = facing(&bytes, Ruleset::ENHANCED, open - 90.0);
    assert_eq!(
        session.runtime.pilots[0].mech.hover_strafe,
        Some(mercs_sim::hover_strafe::StrafeTuning::STAND_IN),
        "Enhanced arms the seat with the stand-ins"
    );
    let heading = session.runtime.pilots[0].mech.heading_degrees;
    let mut built = None;
    for tick in 0..3 * SECOND {
        session.step(&strafe(1.0));
        let (_, across) = along_and_across(&session);
        if built.is_none() && across >= 0.9 * 0.5 * full {
            built = Some(tick + 1);
        }
        assert_eq!(
            session.runtime.pilots[0].mech.heading_degrees, heading,
            "the heading holds"
        );
    }
    let (along, across) = along_and_across(&session);
    println!(
        "Enhanced, A held 3 s: across {across:.3} (left), along {along:.4} units a tick; 90 % of the sideways top at tick {built:?}"
    );
    assert!((across - 0.5 * full).abs() < 0.02 * full, "{across}");
    assert!(along.abs() < 0.02 * full, "{along}");
    // Let go: it decays.
    hold(&mut session, ActionState::default(), 3 * SECOND);
    let (_, across) = along_and_across(&session);
    println!("Enhanced, let go 3 s: across {across:.4}");
    assert!(across.abs() < 0.01 * full, "decayed: {across}");
    // D, facing a quarter turn to the left of it: to the right.
    let mut session = facing(&bytes, Ruleset::ENHANCED, open + 90.0);
    hold(&mut session, strafe(-1.0), 3 * SECOND);
    let (_, across) = along_and_across(&session);
    println!("Enhanced, D held 3 s: across {across:.3}");
    assert!(across < -0.45 * full, "{across}");
    // W with D: both, the total held to a straight run's.
    let mut session = facing(&bytes, Ruleset::ENHANCED, open + 25.0);
    let heading = session.runtime.pilots[0].mech.heading_degrees;
    let both = ActionState {
        strafe: -1.0,
        ..FULL
    };
    let mut fastest: f32 = 0.0;
    for _ in 0..4 * SECOND {
        session.step(&both);
        let (along, across) = along_and_across(&session);
        fastest = fastest.max(along.hypot(across));
    }
    let (along, across) = along_and_across(&session);
    println!(
        "Enhanced, W and D held 4 s: along {along:.3}, across {across:.3}, fastest {fastest:.3} against the total {full:.3}"
    );
    assert!(fastest <= full * 1.01, "{fastest}");
    assert!(along > 0.7 * full && across < -0.3 * full);
    assert_eq!(session.runtime.pilots[0].mech.heading_degrees, heading);
    // W alone drives as before.
    let mut w = facing(&bytes, Ruleset::ENHANCED, open);
    hold(&mut w, FULL, 6 * SECOND);
    let (along, across) = along_and_across(&w);
    assert!((along - full).abs() < 0.01 * full && across.abs() < 1e-3);

    // Classic, and Enhanced as a recording from before 143 replays it:
    // unarmed, and a held strafe steps as none, bit for bit.
    let mut cut = mercs_campaign::save::encode_ruleset(&Ruleset::ENHANCED);
    cut.pop();
    cut[..2].copy_from_slice(&142u16.to_le_bytes());
    let before_143 = mercs_campaign::save::decode_ruleset(&cut).expect("a 142 recording");
    for (label, ruleset) in [
        ("Classic", Ruleset::CLASSIC),
        ("a 142 recording", before_143),
    ] {
        let mut held = seated(&bytes, ruleset);
        let mut plain = seated(&bytes, ruleset);
        assert_eq!(held.runtime.pilots[0].mech.hover_strafe, None, "{label}");
        let drive = ActionState { turn: 0.3, ..FULL };
        for tick in 0..4 * SECOND {
            held.step(&ActionState {
                strafe: 1.0,
                ..drive
            });
            plain.step(&drive);
            if tick % SECOND == 0 {
                assert_eq!(
                    state_hash(&held.runtime),
                    state_hash(&plain.runtime),
                    "{label}: tick {tick}"
                );
            }
        }
        assert_eq!(
            state_hash(&held.runtime),
            state_hash(&plain.runtime),
            "{label}"
        );
        println!("{label}: a held strafe stepped as none for 4 s");
    }
}

/// Where a straight push along `direction` (degrees, as a heading) ends,
/// as the distance moved along it, and the speed left: facing `facing` and
/// holding `actions` for `ticks`.
fn push(
    bytes: &[u8],
    facing: f32,
    direction: f32,
    actions: ActionState,
    ticks: i32,
) -> (f32, f32, f32) {
    let mut session = seated(bytes, Ruleset::ENHANCED);
    {
        let mech = &mut session.runtime.pilots[0].mech;
        mech.heading_degrees = facing;
        mech.previous_heading_degrees = facing;
    }
    let start = session.runtime.pilots[0].mech.position;
    let (sin, cos) = direction.to_radians().sin_cos();
    let mut furthest = f32::MIN;
    for _ in 0..ticks {
        session.step(&actions);
        let at = session.runtime.pilots[0].mech.position;
        // Distance from the start along the direction, as a measure of
        // how far it went (never a direction derived from positions).
        furthest = furthest.max((at.x - start.x) * sin + (at.z - start.z) * cos);
    }
    let mech = &session.runtime.pilots[0].mech;
    let speed = mech.motion_x.velocity.hypot(mech.motion_z.velocity);
    let turned = (mech.heading_degrees - facing).abs();
    (furthest, speed, turned)
}

/// **Strafing into a wall stops where driving into it stops** (item 30's
/// acceptance, "strafing into a wall ... behaves as forward motion does"):
/// from the seat's spawn the headings are tried a twelfth of a turn apart
/// until a straight run stops short (the canyon's wall or a slope too steep
/// to climb); then the seat faces a quarter turn from it and strafes left
/// into the same place. Both stop, within a few metres of each other along
/// the push, and the strafing hull never turns.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn strafing_into_a_wall_stops_where_driving_into_it_stops() {
    let bytes = archive();
    let full = full_speed(&bytes);
    let run = 30 * SECOND;
    let mut wall = None;
    for step in 0..12 {
        let heading = step as f32 * 30.0;
        let (went, speed, _) = push(&bytes, heading, heading, FULL, run);
        println!(
            "heading {heading:>5.1}: went {:.1} m, speed at the end {speed:.3} units a tick",
            went / 100.0
        );
        if speed < 0.1 * full && went < 0.9 * full * run as f32 {
            wall = Some((heading, went));
            break;
        }
    }
    let (heading, driven) = wall.expect("a wall or a climb too steep within 30 s of the spawn");
    // Facing a quarter turn to the right of it, the pilot's left is it.
    let facing = (heading - 90.0).rem_euclid(360.0);
    let (strafed, speed, turned) = push(&bytes, facing, heading, strafe(1.0), 2 * run);
    println!(
        "into heading {heading}: driven {:.1} m, strafed {:.1} m; the strafing hull's speed at the end {speed:.3}, turned {turned}",
        driven / 100.0,
        strafed / 100.0
    );
    assert!(speed < 0.1 * full, "the strafe stopped too: {speed}");
    assert!(
        (strafed - driven).abs() < 500.0,
        "both stop at the same place: driven {driven}, strafed {strafed}"
    );
    assert_eq!(turned, 0.0, "the strafing hull kept its heading");
}

/// **The same strafing flight steps the same twice** (what a recording's
/// replay needs): two seats given the same strafes, turns and throttle
/// agree on the whole state every second.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_strafing_flight_steps_the_same_twice() {
    let bytes = archive();
    let mut a = seated(&bytes, Ruleset::ENHANCED);
    let mut b = seated(&bytes, Ruleset::ENHANCED);
    let script = |tick: i32| ActionState {
        throttle: if tick % 900 < 400 { 1.0 } else { 0.0 },
        turn: ((tick as f32) / 300.0).sin() * 0.5,
        strafe: ((tick as f32) / 170.0).cos(),
        ..ActionState::default()
    };
    let mut moved = 0.0f32;
    for tick in 0..20 * SECOND {
        let actions = script(tick);
        a.step(&actions);
        b.step(&actions);
        moved = moved.max(along_and_across(&a).1.abs());
        if tick % SECOND == 0 {
            assert_eq!(
                state_hash(&a.runtime),
                state_hash(&b.runtime),
                "tick {tick}"
            );
        }
    }
    assert!(moved > 1.0, "it strafed: {moved}");
}
