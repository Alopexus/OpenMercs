// Included inside mission_runtime's tests: R10's steering round an obstacle
// at speed (`mission_runtime::steer_round`, ADR 0068's placeholder).

/// One AI actor 500 m out from the player, facing +z at `speed` units a tick
/// under full throttle, and a wall (a box no static names) from `x0` to `x1`
/// across its path at `z_near` metres ahead, a metre deep. `rule` is the
/// steering it runs.
fn wall_ahead(
    rule: steer_round::AiSteering,
    speed: f32,
    x0: f32,
    x1: f32,
    z_near: f32,
) -> MissionRuntime {
    let mut runtime = engagement(&[(0.0, 50_000.0)]);
    runtime.relief_ai.steering = rule;
    let actor = &mut runtime.ai[0];
    actor.mech.heading_degrees = 0.0;
    actor.mech.motion_z.velocity = speed;
    actor.input.throttle = 1.0;
    let near = 50_000.0 + z_near * 100.0;
    let index = runtime.scenery.len();
    runtime.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: x0 * 100.0,
            y: -1_000.0,
            z: near,
        },
        max: Vector3 {
            x: x1 * 100.0,
            y: 4_000.0,
            z: near + 100.0,
        },
        sphere_centre: Vector3 {
            x: (x0 + x1) * 50.0,
            y: 1_500.0,
            z: near + 50.0,
        },
        sphere_radius: 100_000.0,
        polygons: None,
        contributes_support: false,
    });
    runtime.scenery_statics.push(None);
    runtime
}

/// The pass for AI actor 0 at the runtime's tick, with its goal straight
/// ahead past the wall.
fn pass_once(runtime: &mut MissionRuntime, bearing_error: f32) -> steering::Avoidance {
    let mut actor = runtime.pursuit_actor(0);
    actor.bearing_error_degrees = bearing_error;
    let mut avoidance = runtime.ai[0].avoidance;
    let tick = runtime.tick;
    let goal = steer_round::Goal {
        handle: TargetHandle::new(TargetFamily::Actor, 0),
        distance: 100_000.0,
        straight_throttle: ai::AI_FULL_THROTTLE,
    };
    let result = {
        let mut obstacles = runtime.obstacle_world(0);
        steer_round::avoidance_pass(&actor, &mut avoidance, tick, &mut obstacles, goal)
    };
    runtime.ai[0].avoidance = avoidance;
    result
}

/// **A wall 30 m ahead**, wider to the left of the actor's line (its centre
/// 20 m left): the recovered pass crawls and turns toward the centre's side;
/// the round one turns right, the side its diagonal finds clear, and keeps
/// its throttle (30 m is past the turn it makes at 12 m/s). The control: the
/// same wall 5 m ahead keeps the crawl.
#[test]
fn a_wall_ahead_is_turned_from_at_speed_toward_the_clear_side() {
    use steer_round::AiSteering;
    // About 12 m/s: Dead-Eye's cruise on tra3.
    let speed = 6.6;
    let mut recovered = wall_ahead(AiSteering::Recovered, speed, -50.0, 10.0, 30.0);
    let commands = pass_once(&mut recovered, 0.0)
        .commands
        .expect("the recovered pass writes");
    assert_eq!(
        commands.throttle,
        steering::AVOIDANCE_CRAWL_THROTTLE,
        "it crawls"
    );
    assert!(
        commands.yaw < 0.0,
        "toward the centre's side, the left: {commands:?}"
    );

    let mut round = wall_ahead(AiSteering::Round, speed, -50.0, 10.0, 30.0);
    let result = pass_once(&mut round, 0.0);
    let commands = result.commands.expect("the round pass writes");
    assert!(result.overrides_pursuit);
    assert_eq!(
        commands.throttle,
        ai::AI_FULL_THROTTLE,
        "it keeps its speed"
    );
    assert!(
        commands.yaw > 0.0,
        "toward the clear side, the right: {commands:?}"
    );
    let counts = &round.relief_ai.steer_counts;
    assert_eq!(counts.crawls_lifted.get(), 1);
    assert_eq!(counts.sides_by_clear.get(), 1);
    assert_eq!(counts.sides_changed.get(), 1);

    // The control: 5 m ahead the turn cannot be made at speed.
    let mut close = wall_ahead(AiSteering::Round, speed, -50.0, 10.0, 5.0);
    let commands = pass_once(&mut close, 0.0).commands.expect("it writes");
    assert_eq!(
        commands.throttle,
        steering::AVOIDANCE_CRAWL_THROTTLE,
        "kept"
    );
    assert_eq!(close.relief_ai.steer_counts.crawls_kept.get(), 1);
}

/// **The hand-back holds the course while the goal's line is blocked**: an
/// actor already avoiding (its side cached), the way ahead clear and its goal
/// 90 degrees to its left behind the wall that lies along its left side, 30 m
/// off. The
/// recovered pass hands the steering back to the pursuit, which would turn it
/// into the wall; the round one holds it straight at the goal's throttle. The
/// control: with the wall gone it hands back too.
#[test]
fn a_hand_back_holds_the_course_while_the_goal_is_behind_the_obstacle() {
    use steer_round::AiSteering;
    for (rule, wall, holds) in [
        (AiSteering::Recovered, true, false),
        (AiSteering::Round, true, true),
        (AiSteering::Round, false, false),
    ] {
        // The wall runs along the actor's left, 30 m off its line (past the
        // recovered fan's mirrored probe, within the goal's), from 20 m
        // behind to 60 m ahead.
        let mut runtime = engagement(&[(0.0, 50_000.0)]);
        runtime.relief_ai.steering = rule;
        let actor = &mut runtime.ai[0];
        actor.mech.heading_degrees = 0.0;
        actor.mech.motion_z.velocity = 6.6;
        actor.input.throttle = 1.0;
        actor.avoidance = steering::AvoidanceState {
            next_refresh_tick: 0,
            blocking: Some(SCENERY_TARGET_BASE + runtime.scenery.len() as u32),
            side: 1,
            lookahead: 6.6 / steering::LOOKAHEAD_SPEED_DIVISOR,
        };
        if wall {
            let index = runtime.scenery.len();
            runtime.scenery.push(Target {
                actor: SCENERY_TARGET_BASE + index as u32,
                min: Vector3 {
                    x: -3_100.0,
                    y: -1_000.0,
                    z: 48_000.0,
                },
                max: Vector3 {
                    x: -3_000.0,
                    y: 4_000.0,
                    z: 56_000.0,
                },
                sphere_centre: Vector3 {
                    x: -3_050.0,
                    y: 1_500.0,
                    z: 52_000.0,
                },
                sphere_radius: 100_000.0,
                polygons: None,
                contributes_support: false,
            });
            runtime.scenery_statics.push(None);
        }
        let result = pass_once(&mut runtime, -90.0);
        if holds {
            assert!(result.overrides_pursuit, "{rule:?}: held");
            assert_eq!(
                result.commands,
                Some(steering::DriveCommands {
                    yaw: 0.0,
                    throttle: ai::AI_FULL_THROTTLE
                }),
                "{rule:?}: straight on"
            );
            assert_eq!(runtime.relief_ai.steer_counts.holds.get(), 1);
        } else {
            assert!(!result.overrides_pursuit, "{rule:?} {wall}: handed back");
        }
    }
}

/// **The probes reach the actor's own size further**: a vehicle at a
/// standstill (class 4, its lookahead halved and floored at 15 m) with a
/// collision radius of 14.8 m, bet4's Armored Scout's, and a wall 15.5 m
/// ahead. The recovered probe stops short of the wall and the pass finds
/// nothing; the round one meets it.
#[test]
fn a_probe_reaches_past_the_actor_s_own_size() {
    use steer_round::AiSteering;
    for (rule, sees) in [(AiSteering::Recovered, false), (AiSteering::Round, true)] {
        let mut runtime = wall_ahead(rule, 0.0, -10.0, 10.0, 15.5);
        runtime.ai[0].mech.spec.actor_class = 4;
        runtime.ai[0].mech.spec.collision_radius = 1_480.0;
        let result = pass_once(&mut runtime, 0.0);
        assert_eq!(result.overrides_pursuit, sees, "{rule:?}");
    }
}

/// **Classic's clear side alone** (R11, `ObstacleSide::Clear` under the
/// recovered pass): the same wall as the round rule's test turns the actor
/// right, the clear side, where the centre's rule turns it left; the crawl
/// stands (the recovered throttle), the probe is the recovered length (the
/// 15.5 m wall a vehicle's 15 m probe misses is still missed) and a hand-back
/// is still handed back.
#[test]
fn classic_takes_the_clear_side_and_nothing_else() {
    use steer_round::{AiSteering, ObstacleSide};
    let speed = 6.6;
    for (side, right) in [(ObstacleSide::Centre, false), (ObstacleSide::Clear, true)] {
        let mut runtime = wall_ahead(AiSteering::Recovered, speed, -50.0, 10.0, 30.0);
        runtime.relief_ai.obstacle_side = side;
        let result = pass_once(&mut runtime, 0.0);
        let commands = result.commands.expect("the pass writes");
        assert!(result.overrides_pursuit);
        assert_eq!(
            commands.throttle,
            steering::AVOIDANCE_CRAWL_THROTTLE,
            "{side:?}: the recovered crawl"
        );
        assert_eq!(commands.yaw > 0.0, right, "{side:?}: {commands:?}");
        let counts = &runtime.relief_ai.steer_counts;
        let decided = u64::from(side == ObstacleSide::Clear);
        assert_eq!(counts.sides_by_clear.get(), decided, "{side:?}");
        assert_eq!(counts.sides_changed.get(), decided, "{side:?}");
        assert_eq!(counts.crawls_kept.get() + counts.crawls_lifted.get(), 0);
    }
    // The probe's length: the recovered one's.
    let mut runtime = wall_ahead(AiSteering::Recovered, 0.0, -10.0, 10.0, 15.5);
    runtime.relief_ai.obstacle_side = ObstacleSide::Clear;
    runtime.ai[0].mech.spec.actor_class = 4;
    runtime.ai[0].mech.spec.collision_radius = 1_480.0;
    assert!(!pass_once(&mut runtime, 0.0).overrides_pursuit, "not seen");
    // A side already cached: the recovered pass exactly.
    let cached = steering::AvoidanceState {
        next_refresh_tick: 0,
        blocking: Some(SCENERY_TARGET_BASE),
        side: -1,
        lookahead: speed / steering::LOOKAHEAD_SPEED_DIVISOR,
    };
    let mut wrapped = wall_ahead(AiSteering::Recovered, speed, -50.0, 10.0, 30.0);
    wrapped.relief_ai.obstacle_side = ObstacleSide::Clear;
    wrapped.ai[0].avoidance = cached;
    let mut direct = wall_ahead(AiSteering::Recovered, speed, -50.0, 10.0, 30.0);
    direct.ai[0].avoidance = cached;
    let through = pass_once(&mut wrapped, 3.0);
    let classic = pass_once(&mut direct, 3.0);
    assert_eq!(through, classic, "a cached side is the recovered pass's");
    assert_eq!(wrapped.ai[0].avoidance, direct.ai[0].avoidance);
    assert_eq!(wrapped.relief_ai.steer_counts.sides_by_clear.get(), 0);
}

/// **The probe past a short actor's size** (R11's second follow-up,
/// `AiReach::PastSizeWhereShort` under the recovered pass): a vehicle at a
/// standstill whose collision radius (15 m, bet4's Armored Scout's) reaches
/// its recovered probe's 15 m floor sees a wall 15.5 m ahead; a Mech with the
/// fixture's radius, whose probe outreaches its size, keeps the recovered
/// probe and does not; the recovered pass sees neither.
#[test]
fn a_short_actor_s_probe_reaches_past_its_size_and_no_other() {
    use steer_round::{AiReach, AiSteering};
    for (reach, class, radius, sees) in [
        (AiReach::FromCentre, 4, 1_500.0, false),
        (AiReach::PastSizeWhereShort, 4, 1_500.0, true),
        (AiReach::PastSizeWhereShort, 1, 750.0, false),
    ] {
        let mut runtime = wall_ahead(AiSteering::Recovered, 0.0, -10.0, 10.0, 15.5);
        runtime.relief_ai.reach = reach;
        runtime.ai[0].mech.spec.actor_class = class;
        runtime.ai[0].mech.spec.collision_radius = radius;
        let result = pass_once(&mut runtime, 0.0);
        assert_eq!(result.overrides_pursuit, sees, "{reach:?} class {class}");
        assert_eq!(
            runtime.relief_ai.steer_counts.reaches_where_short.get(),
            u64::from(sees),
            "{reach:?} class {class}"
        );
    }
}

/// **Classic's held course** (R11's follow-up, `AiHold::Held` under the
/// recovered pass): the hand-back test's wall along the actor's left, its
/// goal behind it; handed back under the recovered pass, held straight on
/// with the hold; with the wall gone, handed back either way. The crawl is
/// untouched (the pass's own).
#[test]
fn classic_holds_its_course_while_the_goal_is_behind_the_obstacle() {
    use steer_round::{AiHold, AiSteering};
    for (hold, wall, holds) in [
        (AiHold::HandedBack, true, false),
        (AiHold::Held, true, true),
        (AiHold::Held, false, false),
    ] {
        let mut runtime = engagement(&[(0.0, 50_000.0)]);
        runtime.relief_ai.steering = AiSteering::Recovered;
        runtime.relief_ai.hold = hold;
        let actor = &mut runtime.ai[0];
        actor.mech.heading_degrees = 0.0;
        actor.mech.motion_z.velocity = 6.6;
        actor.input.throttle = 1.0;
        actor.avoidance = steering::AvoidanceState {
            next_refresh_tick: 0,
            blocking: Some(SCENERY_TARGET_BASE + runtime.scenery.len() as u32),
            side: 1,
            lookahead: 6.6 / steering::LOOKAHEAD_SPEED_DIVISOR,
        };
        if wall {
            let index = runtime.scenery.len();
            runtime.scenery.push(Target {
                actor: SCENERY_TARGET_BASE + index as u32,
                min: Vector3 {
                    x: -3_100.0,
                    y: -1_000.0,
                    z: 48_000.0,
                },
                max: Vector3 {
                    x: -3_000.0,
                    y: 4_000.0,
                    z: 56_000.0,
                },
                sphere_centre: Vector3 {
                    x: -3_050.0,
                    y: 1_500.0,
                    z: 52_000.0,
                },
                sphere_radius: 100_000.0,
                polygons: None,
                contributes_support: false,
            });
            runtime.scenery_statics.push(None);
        }
        let result = pass_once(&mut runtime, -90.0);
        assert_eq!(result.overrides_pursuit, holds, "{hold:?} {wall}");
        if holds {
            assert_eq!(
                result.commands,
                Some(steering::DriveCommands {
                    yaw: 0.0,
                    throttle: ai::AI_FULL_THROTTLE
                })
            );
        }
        let counts = &runtime.relief_ai.steer_counts;
        assert_eq!(counts.holds.get(), u64::from(holds), "{hold:?} {wall}");
        assert_eq!(counts.crawls_kept.get() + counts.crawls_lifted.get(), 0);
    }
}

/// **Under the recovered rule nothing differs**: the same pass, state and
/// answer as `steering::classic_avoidance_pass` over the same world.
#[test]
fn the_recovered_steering_is_the_recovered_pass() {
    use steer_round::AiSteering;
    let mut wrapped = wall_ahead(AiSteering::Recovered, 6.6, -50.0, 10.0, 30.0);
    let direct = wall_ahead(AiSteering::Recovered, 6.6, -50.0, 10.0, 30.0);
    let through = pass_once(&mut wrapped, 3.0);
    let mut actor = direct.pursuit_actor(0);
    actor.bearing_error_degrees = 3.0;
    let mut avoidance = direct.ai[0].avoidance;
    let tick = direct.tick;
    let classic = {
        let mut obstacles = direct.obstacle_world(0);
        steering::classic_avoidance_pass(&actor, &mut avoidance, tick, &mut obstacles)
    };
    assert_eq!(through, classic);
    assert_eq!(wrapped.ai[0].avoidance, avoidance);
    assert_eq!(wrapped.relief_ai.steer_counts.passes.get(), 0);
}
