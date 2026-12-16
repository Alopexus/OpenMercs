//! Item 21 in a built mission: one press of Align legs to torso, flown the
//! way the window flies (one input a frame, several steps of the simulation
//! under it, the aim's pan held by the client and zeroed when the legs
//! arrive), recorded, and replayed to the same headings.
use crate::flight_record::{Flight, Header, Recording};
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;

fn header(bytes: &[u8], mech: &str) -> Header {
    Header {
        version: crate::flight_record::FORMAT_VERSION,
        archive_bytes: bytes.len() as u64,
        arguments: vec!["mcc1scn1".to_owned(), "--mech".to_owned(), mech.to_owned()],
        requested_mech: Some(mech.to_owned()),
        launch: None,
        ruleset: crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(
            &mercs_campaign::ruleset::Ruleset::ENHANCED,
        )),
        speech: false,
        path_fly_on: Some(80_000.0),
        autopilot_throttles_up: true,
        remade_sheets: Vec::new(),
        relief_recipe: None,
        relief_features: None,
        follow_relief: false,
        roof_tiers: None,
        addons: None,
    }
}

/// The angle from `a` to `b`, signed, the short way round.
fn turned(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

/// One tick as flown: the legs' heading, the torso's pan and where the
/// torso faces.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tick {
    heading: f32,
    pan: f32,
    facing: f32,
}

fn tick(client: &crate::Client) -> Tick {
    let mech = &client.runtime.pilots[0].mech;
    Tick {
        heading: mech.heading_degrees,
        pan: mech.torso_pan_ramp.current,
        facing: mech.torso_heading_degrees(),
    }
}

/// Sit through the reactor's start-up, during which a Mech takes no
/// command.
fn warm_up(client: &mut crate::Client) {
    for _ in 0..181 * 60 {
        if client.runtime.pilots[0].mech.power.running() {
            return;
        }
        Simulation::step(client, &ActionState::default());
    }
    panic!("the reactor never came up");
}

/// **Fly it as the window does**: `steps` steps of the simulation a frame
/// under one input. The aim's pan is the client's own number: wound out to
/// `pan` of the limit, left alone while the legs turn, and zeroed on the
/// frame after the runtime says they have arrived, before anything else is
/// added. The press is one frame long. Returns every tick and the tick the
/// press was first stepped on.
fn fly(client: &mut crate::Client, steps: usize, pan: f32, throttle: f32) -> (Vec<Tick>, usize) {
    warm_up(client);
    let limit = client.sim.controller.torso_pan_limit_degrees();
    let frames = 181 * 14 / steps;
    let press_frame = 181 * 4 / steps;
    let mut aim_pan = 0.0f32;
    let mut log = Vec::new();
    let mut pressed_at = 0;
    for frame in 0..frames {
        let pilot = &client.runtime.pilots[0];
        if pilot.leg_align.holds_pan() || pilot.mech.torso_pan_reset_requested {
            aim_pan = 0.0;
        } else if frame < press_frame {
            aim_pan = pan * limit;
        }
        let actions = ActionState {
            throttle,
            torso_pan: aim_pan / limit,
            feet_to_torso: frame == press_frame,
            ..ActionState::default()
        };
        if frame == press_frame {
            pressed_at = log.len();
        }
        for _ in 0..steps {
            Simulation::step(client, &actions);
            log.push(tick(client));
        }
    }
    (log, pressed_at)
}

#[test]
#[ignore = "needs original MW2.PRJ; set MERCS_PRJ"]
fn a_recorded_alignment_holds_the_torsos_facing_and_replays_to_the_same_headings() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("the archive should be readable");
    let band = mercs_sim::movement::FEET_TO_TORSO_DEAD_BAND;
    // 60 and 20 frames a second, left and right, standing and walking.
    for (steps, pan, throttle) in [(3, 0.7, 0.0), (3, -0.7, 0.6), (9, 0.5, 0.6)] {
        let case = format!("{steps} steps a frame, pan {pan}, throttle {throttle}");
        let header = header(&bytes, "catapult");
        let sound = crate::audio::SoundHost::null(&bytes);
        let mut built = crate::replay_mission(&bytes, &path, Flight::new(header.clone()), sound)
            .expect("mcc1scn1 builds");
        built.client.flight_playback = None;
        let file = std::env::temp_dir().join(format!(
            "openmercs-align-{}-{steps}-{}.flight.json",
            std::process::id(),
            (pan * 10.0) as i32
        ));
        built.client.flight_recording = Some(Recording::new(file.clone(), header));
        let (flown, pressed) = fly(&mut built.client, steps, pan, throttle);
        let warm = built.client.runtime.tick as usize - flown.len();

        // Before the press the torso is out, by the pan asked for.
        let before = flown[pressed - 1];
        let limit = built.client.sim.controller.torso_pan_limit_degrees();
        assert!(
            (before.pan - pan * limit).abs() < 1.0,
            "{case}: the torso is out {} of {}",
            before.pan,
            pan * limit
        );
        // From the press the torso's facing holds while the legs turn, and
        // the legs end under it with the pan at zero.
        let arrived = flown[pressed..]
            .iter()
            .position(|t| t.pan == 0.0)
            .unwrap_or_else(|| panic!("{case}: the legs never arrived"))
            + pressed;
        // Walking, the legs carry the whole Mech round a little as they
        // turn; the torso's own facing is what must hold.
        for (index, t) in flown[pressed..=arrived].iter().enumerate() {
            let drift = turned(before.facing, t.facing);
            assert!(
                drift.abs() <= band + 0.5,
                "{case}: the torso swung {drift} at tick {} of the turn",
                index
            );
        }
        let legs = turned(before.facing, flown[arrived].heading);
        assert!(
            legs.abs() <= band + 0.5,
            "{case}: the legs are {legs} off the torso"
        );
        assert!(
            turned(before.heading, flown[arrived].heading).abs() > (pan * limit).abs() - band - 1.0,
            "{case}: it was the legs that turned"
        );
        // And nothing twists the torso back afterwards.
        for t in &flown[arrived..] {
            assert_eq!(t.pan, 0.0, "{case}: the torso moved again");
        }
        assert!(
            arrived - pressed > 30,
            "{case}: a turn takes time: {}",
            arrived - pressed
        );

        // The recording holds the press once, and replays to the same
        // headings at every tick, with every checkpoint matched.
        let flight = built
            .client
            .flight_recording
            .take()
            .expect("recorded")
            .flight
            .clone();
        let presses = flight
            .actions
            .iter()
            .filter(|(_, a)| ActionState::from(*a).feet_to_torso)
            .count();
        assert_eq!(presses, 1, "{case}: one press in the recording");
        let text = serde_json::to_string(&flight).unwrap();
        let reread: Flight = serde_json::from_str(&text).unwrap();
        let sound = crate::audio::SoundHost::null(&bytes);
        let mut replay =
            crate::replay_mission(&bytes, &path, reread, sound).expect("the replay builds");
        assert!(replay.client.flight_playback.is_some());
        let mut replayed = Vec::new();
        for step in 0..warm + flown.len() {
            Simulation::step(&mut replay.client, &ActionState::default());
            if step >= warm {
                replayed.push(tick(&replay.client));
            }
        }
        assert_eq!(replayed, flown, "{case}: the replay's headings");
        let playback = replay.client.flight_playback.as_ref().unwrap();
        assert_eq!(playback.diverged_at, None, "{case}");
        assert!(
            playback.matched >= 10,
            "{case}: {} checkpoints",
            playback.matched
        );
        let _ = std::fs::remove_file(file);
        println!(
            "{case}: turned {:.1} degrees in {} ticks, {} checkpoints matched",
            turned(before.heading, flown[arrived].heading),
            arrived - pressed,
            playback.matched
        );
    }
}

/// **A recording made before the action has no press and flies as it did**:
/// the standard run's flights carry no `feet_to_torso`, and a pilot who
/// never presses it is never followed or held.
#[test]
#[ignore = "needs original MW2.PRJ; set MERCS_PRJ"]
fn a_flight_that_never_presses_it_is_never_followed_or_held() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("the archive should be readable");
    let sound = crate::audio::SoundHost::null(&bytes);
    let mut built = crate::replay_mission(
        &bytes,
        &path,
        Flight::new(header(&bytes, "commando")),
        sound,
    )
    .expect("mcc1scn1 builds");
    built.client.flight_playback = None;
    warm_up(&mut built.client);
    let limit = built.client.sim.controller.torso_pan_limit_degrees();
    let actions = ActionState {
        throttle: 0.5,
        torso_pan: 0.4,
        turn: 0.3,
        ..ActionState::default()
    };
    for _ in 0..900 {
        Simulation::step(&mut built.client, &actions);
        let pilot = &built.client.runtime.pilots[0];
        assert!(!pilot.leg_align.holds_pan() && !pilot.leg_align.following());
        assert!(!pilot.mech.feet_to_torso_active);
    }
    let pan = built.client.runtime.pilots[0].mech.torso_pan_ramp.target;
    assert!(
        (pan - 0.4 * limit).abs() < 1e-3,
        "the pan is the pilot's: {pan}"
    );
}
