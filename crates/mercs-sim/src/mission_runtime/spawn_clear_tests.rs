// Included inside mission_runtime's tests: R12's start clear of any
// geometry (`crate::spawn_clear`, `RULE` version 60's placeholder).

/// AI actor 0 at (0, 500 m), facing 30 degrees, under a flat roof of two
/// upward triangles `height` over the floor, spanning x -40..+10 m and
/// z 480..540 m: its nearest edge 10 m to its east. The roof is a polygon
/// collider and a support candidate, as a terrain sheet's or a solid's top.
fn under_a_roof(height: f32) -> MissionRuntime {
    let mut runtime = engagement(&[(0.0, 50_000.0)]);
    runtime.ai[0].mech.heading_degrees = 30.0;
    let (x0, x1, z0, z1) = (-4_000.0, 1_000.0, 48_000.0, 54_000.0);
    let corner = |x: f32, z: f32| Vector3 { x, y: height, z };
    // Wound so the support's facing test (`area < 0`) reads them as up.
    let roof = vec![
        [corner(x0, z0), corner(x0, z1), corner(x1, z1)],
        [corner(x0, z0), corner(x1, z1), corner(x1, z0)],
    ];
    let start = runtime.scenery_polygons.len() as u32;
    runtime.scenery_polygons.extend(roof.iter().copied());
    let index = runtime.scenery.len();
    runtime.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: x0,
            y: height - 1.0,
            z: z0,
        },
        max: Vector3 {
            x: x1,
            y: height + 1.0,
            z: z1,
        },
        sphere_centre: Vector3 {
            x: (x0 + x1) / 2.0,
            y: height,
            z: (z0 + z1) / 2.0,
        },
        sphere_radius: 10_000.0,
        polygons: Some(crate::projectiles::PolygonRange { start, count: 2 }),
        contributes_support: true,
    });
    runtime.scenery_statics.push(None);
    runtime.support = crate::support::SupportSurface::new(Vec::new(), roof);
    runtime
}

/// **A start more than the band under a surface it is behind** is found
/// under `Geometry` alone and put at the nearest spot clear of it (the
/// first ring past the roof's east edge), on the floor there, its heading as
/// authored; under `Buildings` (R11's) and under `Authored` it is left.
#[test]
fn a_start_deep_under_a_surface_is_put_clear_of_it_under_geometry_only() {
    use crate::spawn_beside::SpawnPlacement;
    use crate::spawn_clear::{self, SpawnClear};
    let runtime = under_a_roof(2_000.0);
    assert!(spawn_clear::enclosures(&runtime, SpawnClear::Buildings).is_empty());
    let found = spawn_clear::enclosures(&runtime, SpawnClear::Geometry);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].slot, Who::Ai(0));
    assert!((found[0].depth - 2_000.0).abs() < 1e-3, "{found:?}");

    let mut clear = under_a_roof(2_000.0);
    clear.spawn_placement = SpawnPlacement::Beside;
    clear.spawn_clear = SpawnClear::Geometry;
    clear.step(&crate::mech::MechInput::default());
    let moved = &clear.spawns_moved_beside;
    assert_eq!(moved.len(), 1, "{moved:?}");
    let to = moved[0].to.expect("a clear spot");
    // The first ring clear of the roof: 11 m out, past its east edge.
    assert!(to.x > 1_000.0, "past the east edge: {to:?}");
    let out = to.x.hypot(to.z - 50_000.0);
    assert!((out - 1_100.0).abs() < 1.0, "the nearest ring: {to:?}");
    let rest = clear.ai[0].mech.resting_height();
    assert!((to.y - rest).abs() < 1e-3, "on the floor: {to:?}");
    assert_eq!(clear.ai[0].mech.heading_degrees, 30.0, "as authored");
    assert!(spawn_clear::enclosures(&clear, SpawnClear::Geometry).is_empty());

    for (placement, rule) in [
        (SpawnPlacement::Beside, SpawnClear::Buildings),
        (SpawnPlacement::Authored, SpawnClear::Geometry),
    ] {
        let mut left = under_a_roof(2_000.0);
        left.spawn_placement = placement;
        left.spawn_clear = rule;
        left.step(&crate::mech::MechInput::default());
        assert!(
            left.spawns_moved_beside.is_empty(),
            "{placement:?} {rule:?}"
        );
        assert!((left.ai[0].mech.position.x - 0.0).abs() < 1e-3);
    }
}

/// **A start within the band under a surface** is the support's: it lifts
/// it on the first update, as both builds' support does, so the start
/// leaves it alone.
#[test]
fn a_start_within_the_band_under_a_surface_is_left_to_the_support() {
    use crate::spawn_beside::SpawnPlacement;
    use crate::spawn_clear::{self, SpawnClear};
    let mut runtime = under_a_roof(800.0);
    assert!(spawn_clear::enclosures(&runtime, SpawnClear::Geometry).is_empty());
    runtime.spawn_placement = SpawnPlacement::Beside;
    runtime.spawn_clear = SpawnClear::Geometry;
    runtime.step(&crate::mech::MechInput::default());
    assert!(runtime.spawns_moved_beside.is_empty());
}

/// **A start inside a building's box under `Geometry`** leaves by R11's
/// nearest face (the west) straight out, but into the road: with nothing
/// in front, [`crate::spawn_clear::ROAD_MIDDLE_LIMIT`] from the face; with
/// another building 22 m across the street, the street's middle.
#[test]
fn a_start_inside_a_building_stands_out_in_the_road_under_geometry() {
    use crate::spawn_beside::SpawnPlacement;
    use crate::spawn_clear::{ROAD_MIDDLE_LIMIT, SpawnClear};
    let mut r11 = inside_a_building();
    r11.spawn_placement = SpawnPlacement::Beside;
    r11.step(&crate::mech::MechInput::default());
    let a = r11.spawns_moved_beside[0].to.expect("R11's spot");
    let radius = r11.ai[0].mech.spec.collision_radius.max(0.0);
    assert!((a.x - (-800.0 - radius - crate::spawn_beside::CLEARANCE_MARGIN)).abs() < 1e-3);

    let mut open = inside_a_building();
    open.spawn_placement = SpawnPlacement::Beside;
    open.spawn_clear = SpawnClear::Geometry;
    open.step(&crate::mech::MechInput::default());
    let b = open.spawns_moved_beside[0].to.expect("R12's spot");
    assert!((b.x - (-800.0 - ROAD_MIDDLE_LIMIT)).abs() < 1e-3, "{b:?}");
    assert!((b.z - 50_000.0).abs() < 1e-3, "straight out: {b:?}");
    assert_eq!(open.ai[0].mech.heading_degrees, 30.0, "as authored");

    let mut street = inside_a_building();
    let index = street.scenery.len();
    street.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: -6_000.0,
            y: -1_000.0,
            z: 45_000.0,
        },
        max: Vector3 {
            x: -3_000.0,
            y: 100_000.0,
            z: 55_000.0,
        },
        sphere_centre: Vector3 {
            x: -4_500.0,
            y: 49_500.0,
            z: 50_000.0,
        },
        sphere_radius: 100_000.0,
        polygons: None,
        contributes_support: true,
    });
    street.scenery_statics.push(None);
    street.spawn_placement = SpawnPlacement::Beside;
    street.spawn_clear = SpawnClear::Geometry;
    street.step(&crate::mech::MechInput::default());
    let c = street.spawns_moved_beside[0]
        .to
        .expect("the street's middle");
    assert!((c.x - (-1_900.0)).abs() < 1e-3, "{c:?}");
}

/// **A start in a hollow it can stand in is left** (R12's follow-up, gra3's
/// shipwreck): the same roof 50 m up, and a wall (a vertical face) 10 m to
/// the east standing under it: the faces round the actor are walls, not the
/// ground's slopes, and the roof is far over its head, so it is not inside
/// solid ground and the start leaves it. With the wall gone it is moved, as
/// under the bare roof.
#[test]
fn a_start_in_a_hollow_it_can_stand_in_is_left_where_it_is() {
    use crate::spawn_beside::SpawnPlacement;
    use crate::spawn_clear::{self, SpawnClear};
    let walled = |wall: bool| {
        let mut runtime = under_a_roof(5_000.0);
        if wall {
            let corner = |y: f32, z: f32| Vector3 { x: 1_000.0, y, z };
            let face = [
                [
                    corner(0.0, 48_000.0),
                    corner(5_000.0, 48_000.0),
                    corner(5_000.0, 54_000.0),
                ],
                [
                    corner(0.0, 48_000.0),
                    corner(5_000.0, 54_000.0),
                    corner(0.0, 54_000.0),
                ],
            ];
            let start = runtime.scenery_polygons.len() as u32;
            runtime.scenery_polygons.extend(face.iter().copied());
            let index = runtime.scenery.len();
            runtime.scenery.push(Target {
                actor: SCENERY_TARGET_BASE + index as u32,
                min: Vector3 {
                    x: 999.0,
                    y: 0.0,
                    z: 48_000.0,
                },
                max: Vector3 {
                    x: 1_001.0,
                    y: 5_000.0,
                    z: 54_000.0,
                },
                sphere_centre: Vector3 {
                    x: 1_000.0,
                    y: 2_500.0,
                    z: 51_000.0,
                },
                sphere_radius: 10_000.0,
                polygons: Some(crate::projectiles::PolygonRange { start, count: 2 }),
                contributes_support: true,
            });
            runtime.scenery_statics.push(None);
        }
        runtime
    };
    assert!(spawn_clear::enclosures(&walled(true), SpawnClear::Geometry).is_empty());
    assert_eq!(
        spawn_clear::enclosures(&walled(false), SpawnClear::Geometry).len(),
        1
    );
    let mut left = walled(true);
    left.spawn_placement = SpawnPlacement::Beside;
    left.spawn_clear = SpawnClear::Geometry;
    left.step(&crate::mech::MechInput::default());
    assert!(left.spawns_moved_beside.is_empty());
}

/// A tall box from `x0` to `x1`, `z0` to `z1` (world units), 90 m high.
fn tall_box(runtime: &mut MissionRuntime, (x0, x1): (f32, f32), (z0, z1): (f32, f32)) {
    let index = runtime.scenery.len();
    runtime.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: x0,
            y: 0.0,
            z: z0,
        },
        max: Vector3 {
            x: x1,
            y: 9_000.0,
            z: z1,
        },
        sphere_centre: Vector3 {
            x: (x0 + x1) / 2.0,
            y: 4_500.0,
            z: (z0 + z1) / 2.0,
        },
        sphere_radius: 100_000.0,
        polygons: None,
        contributes_support: true,
    });
    runtime.scenery_statics.push(None);
}

/// **An AI jump is kept from a gap it cannot turn in** (R12's follow-up,
/// `crate::jump_landing`): actor 0 at (0, 430 m), 20 m up, jets burning
/// (bet3's Panther's thrust and charge), flying north at 16 m/s, facing
/// north, with a building whose south face stands 40 m ahead and an alley
/// at its foot between two more. Where the alley is narrower than the
/// actor's turn width, its forward jet and no jet both bring it down in the
/// alley, so Open latches the backward one (it comes down short, in the
/// open); Anywhere latches the forward one; over a wide alley Open keeps the
/// forward one too.
#[test]
fn an_ai_jump_is_not_pushed_into_a_gap_it_cannot_turn_in() {
    use crate::jump_landing::{self, JumpLanding};
    use crate::movement::JumpDirection;
    let alley = |width: f32| {
        let mut runtime = engagement(&[(0.0, 43_000.0)]);
        let mech = &mut runtime.ai[0].mech;
        mech.heading_degrees = 0.0;
        mech.position.y = 2_000.0;
        mech.supported = false;
        mech.motion_z.velocity = 1_600.0 / 181.0;
        mech.jump_acceleration = 0.1184;
        mech.jump_fuel = 1_810;
        mech.power = crate::movement::PowerState::default();
        runtime.ai[0].input.jump = true;
        // The building ahead: its south face 40 m north, spanning x -30..30 m.
        tall_box(&mut runtime, (-3_000.0, 3_000.0), (47_000.0, 53_000.0));
        // The alley at its foot: a building west of x = 0 and one east of
        // it, `width` apart.
        tall_box(&mut runtime, (-8_000.0, -width / 2.0), (44_500.0, 46_900.0));
        tall_box(&mut runtime, (width / 2.0, 8_000.0), (44_500.0, 46_900.0));
        runtime
    };
    let need = jump_landing::turn_width(&alley(1_000.0).ai[0].mech);
    let narrow = alley(need - 100.0);
    assert_ne!(
        jump_landing::steer(&narrow, JumpLanding::Open, 0, JumpDirection::Forward),
        Some(JumpDirection::Forward),
        "not into the narrow alley"
    );
    assert_eq!(
        jump_landing::steer(&narrow, JumpLanding::Anywhere, 0, JumpDirection::Forward),
        Some(JumpDirection::Forward),
        "both builds' push"
    );
    let wide = alley(need + 2_000.0);
    assert_eq!(
        jump_landing::steer(&wide, JumpLanding::Open, 0, JumpDirection::Forward),
        Some(JumpDirection::Forward),
        "a gap it can turn in"
    );
    // R15's cheap test answers the same: its line meets the building's face
    // 40 m ahead and comes down at its foot, in the alley.
    assert_ne!(
        jump_landing::steer(&narrow, JumpLanding::Probed, 0, JumpDirection::Forward),
        Some(JumpDirection::Forward),
        "the probe: not into the narrow alley"
    );
    assert_eq!(
        jump_landing::steer(&wide, JumpLanding::Probed, 0, JumpDirection::Forward),
        Some(JumpDirection::Forward),
        "the probe: a gap it can turn in"
    );
    let (x, z) = jump_landing::probed_landing(
        &narrow,
        &jump_landing::near_boxes(&narrow, 0.0, 43_000.0, 100_000.0),
        &narrow.ai[0].mech,
        Some(JumpDirection::Forward),
    );
    assert!(x.abs() < 1.0 && z > 45_000.0 && z < 47_000.0, "({x}, {z})");
}

/// **bet2's friendly tank** (R15, `crate::bet2_tank`): its armour multiplied
/// (twenty times, both presets since R15r; twice in R15's first build) in
/// bet2scn1's group 4 alone, a class 4 actor's front and rear, never its
/// structure; the drive's group named only under `TankDrive::Ordered`.
#[test]
fn bet2_s_tank_alone_has_its_armour_multiplied_and_its_drive_named() {
    use crate::bet2_tank::{self, ARMOUR_QUARTERS, TankArmour, TankDrive};
    let tank = || {
        let mut runtime = engagement(&[(0.0, 43_000.0)]);
        runtime.ai[0].group = 4;
        runtime.ai[0].mech.spec.actor_class = crate::mech::REVERSE_COUPLED_CLASS;
        runtime
    };
    let before = tank().ai[0].mech.sections;
    for k in [2, 20] {
        let mut scaled = tank();
        assert_eq!(
            bet2_tank::apply(
                &mut scaled,
                "bet2scn1",
                TankArmour::Times(k),
                TankDrive::Ordered
            ),
            vec![0]
        );
        assert_eq!(scaled.tank_drive_group, Some(4));
        for (a, b) in scaled.ai[0].mech.sections.iter().zip(before.iter()) {
            assert_eq!(a.front_armor, f32::from(k) * b.front_armor);
            assert_eq!(a.rear_armor, f32::from(k) * b.rear_armor);
            assert_eq!(a.internal, b.internal);
        }
    }
    let mut elsewhere = tank();
    assert!(
        bet2_tank::apply(
            &mut elsewhere,
            "bet3scn1",
            TankArmour::Times(20),
            TankDrive::Ordered
        )
        .is_empty()
    );
    assert_eq!(elsewhere.tank_drive_group, None);
    let mut authored = tank();
    assert!(
        bet2_tank::apply(
            &mut authored,
            "bet2scn1",
            TankArmour::AsAuthored,
            TankDrive::Held
        )
        .is_empty()
    );
    assert_eq!(authored.tank_drive_group, None);
    assert_eq!(authored.ai[0].mech.sections, before);
    assert!(!authored.tank_fights_on_its_way);
    // R15s: its rear as its front, then both the factor; its turret all the
    // way round and on its way fighting, under `TankDrive::Fighting` alone.
    let mut fighting = tank();
    assert_eq!(
        bet2_tank::apply(
            &mut fighting,
            "bet2scn1",
            TankArmour::RearAsFront(ARMOUR_QUARTERS),
            TankDrive::Fighting
        ),
        vec![0]
    );
    assert_eq!(fighting.tank_drive_group, Some(4));
    assert!(fighting.tank_fights_on_its_way);
    assert_eq!(
        fighting.ai[0].mech.spec.torso_pan_limit_degrees,
        bet2_tank::TURRET_LIMIT_DEGREES
    );
    for (a, b) in fighting.ai[0].mech.sections.iter().zip(before.iter()) {
        let factor = f32::from(ARMOUR_QUARTERS) / 4.0;
        assert_eq!(a.front_armor, factor * b.front_armor);
        assert_eq!(a.rear_armor, factor * b.front_armor);
        assert_eq!(a.internal, b.internal);
    }
    let mut ordered = tank();
    let _ = bet2_tank::apply(
        &mut ordered,
        "bet2scn1",
        TankArmour::AsAuthored,
        TankDrive::Ordered,
    );
    assert!(
        !ordered.tank_fights_on_its_way,
        "R15's ordered drive holds fire"
    );
    assert_eq!(
        ordered.ai[0].mech.spec.torso_pan_limit_degrees,
        tank().ai[0].mech.spec.torso_pan_limit_degrees
    );
}

/// **bet2's tank goes with its rounds** (R15u, `RULE` version 75,
/// `TankDrive::Armed`): when its go-direct order breaks it off, every bin of
/// its that its fight emptied is filled back to the rounds it was built
/// with; under R15s's `TankDrive::Fighting` (the control) and every other
/// drive nothing is filled, so its turret has nothing to fire on its way
/// once the fight has spent its AC10. A bin that feeds no ammunition is
/// left alone, and so is another group.
#[test]
fn bet2_s_armed_tank_goes_with_the_rounds_it_was_built_with() {
    use crate::ammunition::{Bin, UNLIMITED};
    use crate::bet2_tank::{self, ARMOUR_QUARTERS, TankArmour, TankDrive};
    let spent = |drive: TankDrive| {
        let mut runtime = engagement(&[(0.0, 43_000.0)]);
        runtime.ai[0].group = 4;
        runtime.ai[0].mech.spec.actor_class = crate::mech::REVERSE_COUPLED_CLASS;
        let built = vec![
            Bin {
                class_index: 47,
                rounds: 20,
            },
            Bin {
                class_index: 57,
                rounds: UNLIMITED,
            },
        ];
        runtime.ai[0].mech.spec.ammunition = built.clone();
        runtime.ai[0].mech.ammunition = built;
        let _ = bet2_tank::apply(
            &mut runtime,
            "bet2scn1",
            TankArmour::RearAsFront(ARMOUR_QUARTERS),
            drive,
        );
        // Its fight spent every AC10 round.
        runtime.ai[0].mech.ammunition[0].rounds = 0;
        runtime
    };
    let mut armed = spent(TankDrive::Armed);
    assert!(armed.tank_fights_on_its_way && armed.tank_rearms == 4);
    assert_eq!(bet2_tank::rearm(&mut armed, 3), 0, "another group");
    assert_eq!(bet2_tank::rearm(&mut armed, 4), 1);
    assert_eq!(armed.ai[0].mech.ammunition[0].rounds, 20, "its AC10 filled");
    assert_eq!(armed.ai[0].mech.ammunition[1].rounds, UNLIMITED);
    assert_eq!(armed.tank_rearmed, 1);
    assert_eq!(bet2_tank::rearm(&mut armed, 4), 0, "already full");
    for drive in [TankDrive::Fighting, TankDrive::Ordered, TankDrive::Held] {
        let mut dry = spent(drive);
        assert_eq!(dry.tank_rearms, 0, "{drive:?}");
        assert_eq!(bet2_tank::rearm(&mut dry, 4), 0, "{drive:?}");
        assert_eq!(
            dry.ai[0].mech.ammunition[0].rounds, 0,
            "{drive:?} stays dry"
        );
    }
    assert!(spent(TankDrive::Fighting).tank_fights_on_its_way);
    // R15u's ration (a lever value): half its built rounds, never fewer
    // than it has.
    let mut half = spent(TankDrive::Rationed(2));
    assert!(half.tank_fights_on_its_way);
    assert_eq!(bet2_tank::rearm(&mut half, 4), 1);
    assert_eq!(half.ai[0].mech.ammunition[0].rounds, 10, "half its AC10");
    half.ai[0].mech.ammunition[0].rounds = 15;
    assert_eq!(bet2_tank::rearm(&mut half, 4), 0, "15 kept");
    let mut quarter = spent(TankDrive::Rationed(1));
    assert_eq!(bet2_tank::rearm(&mut quarter, 4), 1);
    assert_eq!(quarter.ai[0].mech.ammunition[0].rounds, 5, "a quarter");
    let mut dead = spent(TankDrive::Armed);
    dead.ai[0].mech.destroyed = true;
    assert_eq!(bet2_tank::rearm(&mut dead, 4), 0, "a wreck is not filled");
}

/// **bet2's tank splits its fight** (`RULE` 79, `TankDrive::Split`, the
/// owner: "dispense half of it's AC10 payload into one of the LBT's and the
/// other half into a second"): it turns at half its built rounds on the
/// nearest other LBT, holds it against a retarget while it stands, lets go
/// when it falls, and never turns twice; under every other drive it never
/// turns.
#[test]
fn bet2_s_split_tank_turns_on_a_second_lbt_at_half_its_rounds() {
    use crate::ammunition::Bin;
    use crate::bet2_tank::{self, TankArmour, TankDrive};
    // The tank, then three LBTs 200 m, 150 m and 300 m off.
    let built = |drive: TankDrive| {
        let mut runtime = engagement(&[
            (0.0, 0.0),
            (20_000.0, 0.0),
            (0.0, 15_000.0),
            (-30_000.0, 0.0),
        ]);
        runtime.ai[0].group = 4;
        runtime.ai[0].mech.spec.actor_class = crate::mech::REVERSE_COUPLED_CLASS;
        for lbt in 1..4 {
            runtime.ai[lbt].group = 2;
        }
        let bins = vec![Bin {
            class_index: 47,
            rounds: 20,
        }];
        runtime.ai[0].mech.spec.ammunition = bins.clone();
        runtime.ai[0].mech.ammunition = bins;
        let _ = bet2_tank::apply(&mut runtime, "bet2scn1", TankArmour::AsAuthored, drive);
        runtime
    };
    let handle = |runtime: &MissionRuntime, slot: usize| {
        runtime.actor_handles[runtime.ai[slot].actor_index]
            .expect("a handle")
            .0
    };
    let mut runtime = built(TankDrive::Split);
    assert_eq!(runtime.tank_split_at, Some((4, 10)), "half its 20 rounds");
    let (first, nearest, farthest) = (
        handle(&runtime, 1),
        handle(&runtime, 2),
        handle(&runtime, 3),
    );
    runtime.ai[0].rules.targets.working = first;
    runtime.ai[0].mech.ammunition[0].rounds = 11;
    bet2_tank::split_fire(&mut runtime, 0);
    assert_eq!(runtime.ai[0].rules.targets.working, first, "11 rounds left");
    runtime.ai[0].mech.ammunition[0].rounds = 10;
    bet2_tank::split_fire(&mut runtime, 0);
    assert_eq!(
        runtime.ai[0].rules.targets.working, nearest,
        "the nearest other"
    );
    // The first LBT hits it and its rules turn it back: the split holds.
    runtime.ai[0].rules.targets.working = first;
    runtime.ai[0].mech.ammunition[0].rounds = 4;
    bet2_tank::split_fire(&mut runtime, 0);
    assert_eq!(runtime.ai[0].rules.targets.working, nearest, "held");
    assert_eq!(runtime.ai[0].rules.targets.persistent, nearest);
    // Another actor is never touched.
    runtime.ai[1].rules.targets.working = farthest;
    bet2_tank::split_fire(&mut runtime, 1);
    assert_eq!(runtime.ai[1].rules.targets.working, farthest);
    // The held one falls: it lets go and never turns again.
    runtime.ai[2].mech.destroyed = true;
    runtime.ai[0].rules.targets.working = first;
    bet2_tank::split_fire(&mut runtime, 0);
    assert_eq!(runtime.tank_split_held, None);
    bet2_tank::split_fire(&mut runtime, 0);
    assert_eq!(runtime.ai[0].rules.targets.working, first, "turned once");
    for drive in [
        TankDrive::Armed,
        TankDrive::Rationed(2),
        TankDrive::Fighting,
        TankDrive::Held,
    ] {
        let mut runtime = built(drive);
        assert_eq!(runtime.tank_split_at, None, "{drive:?}");
        runtime.ai[0].rules.targets.working = first;
        runtime.ai[0].mech.ammunition[0].rounds = 0;
        bet2_tank::split_fire(&mut runtime, 0);
        assert_eq!(runtime.ai[0].rules.targets.working, first, "{drive:?}");
    }
    let split = built(TankDrive::Split);
    assert!(
        split.tank_fights_on_its_way && split.tank_rearms == 0,
        "no rounds back"
    );
}

/// A box collider from `x0` to `x1`, `y0` to `y1`, `z0` to `z1` (world
/// units); its scenery index.
fn scenery_box(
    runtime: &mut MissionRuntime,
    (x0, x1): (f32, f32),
    (y0, y1): (f32, f32),
    (z0, z1): (f32, f32),
) -> usize {
    let index = runtime.scenery.len();
    runtime.scenery.push(Target::boxed(
        SCENERY_TARGET_BASE + index as u32,
        Vector3 {
            x: (x0 + x1) / 2.0,
            y: (y0 + y1) / 2.0,
            z: (z0 + z1) / 2.0,
        },
        Vector3 {
            x: (x1 - x0) / 2.0,
            y: (y1 - y0) / 2.0,
            z: (z1 - z0) / 2.0,
        },
    ));
    runtime.scenery_statics.push(None);
    index
}

/// **A fighter inside a building takes off from the nearest clear ground
/// whose whole take-off is clean** (R18d, `crate::fighter_start`): AI actor
/// 0 made a fighter (raw class 8, 7.5 m, movement 10) at (0, 500 m),
/// heading +z, inside a 40 m by 40 m building 8 m tall. The first spot
/// standing clear lies 29 m out at +z; a pole 2 m wide and 100 m tall stands
/// on the ring it would circle from there, between two of the points R18's
/// floor is read at, so R18b's check passes it and the body test does not:
/// that spot fails, and the one chosen is another whose take-off comes
/// nowhere within its size of anything. Under `Fighters` the first step puts
/// it there, on the ground, at its heading; under `Geometry` (R12's, the
/// fighters as authored) it is left inside; a ground actor is never the
/// fighters' rule's.
#[test]
fn a_fighter_inside_a_building_takes_off_from_ground_clear_all_the_way() {
    use crate::fighter_start::{self, Fault};
    use crate::spawn_beside::SpawnPlacement;
    use crate::spawn_clear::SpawnClear;
    let fighter = || {
        let mut runtime = engagement(&[(0.0, 50_000.0)]);
        let mech = &mut runtime.ai[0].mech;
        mech.spec.actor_class = 8;
        mech.spec.collision_radius = 750.0;
        mech.spec.movement = 10;
        mech.heading_degrees = 0.0;
        let building = scenery_box(
            &mut runtime,
            (-2_000.0, 2_000.0),
            (0.0, 800.0),
            (48_000.0, 52_000.0),
        );
        (runtime, building)
    };
    let (open, building) = fighter();
    assert_eq!(fighter_start::inside(&open, 0), Some(building));
    let first = fighter_start::search(&open, 0)
        .first_clear
        .expect("a spot standing clear");
    assert!((first.at.x).abs() < 1.0, "{:?}", first.at);
    assert!((first.at.z - 52_900.0).abs() < 1.0, "{:?}", first.at);
    // The ring it would circle from there (200 m about it): a pole midway
    // between two of its points on the side away from its half turn out.
    let a = std::f32::consts::PI + std::f32::consts::TAU / 128.0;
    let (px, pz) = (
        first.at.x + 20_000.0 * a.cos(),
        first.at.z + 20_000.0 * a.sin(),
    );
    let with_pole = || {
        let (mut runtime, _) = fighter();
        let pole = scenery_box(
            &mut runtime,
            (px - 100.0, px + 100.0),
            (0.0, 10_000.0),
            (pz - 100.0, pz + 100.0),
        );
        (runtime, pole)
    };
    let (runtime, pole) = with_pole();
    let search = fighter_start::search(&runtime, 0);
    let failed = search.first_clear.expect("the same first spot");
    assert_eq!(failed.at, first.at);
    assert!(failed.take_off.meets.is_none(), "R18b's check passes it");
    match failed.fault {
        Some(Fault::Body(near)) => assert_eq!(near.collider, pole, "{near:?}"),
        other => panic!("{other:?}"),
    }
    let chosen = search.chosen.expect("a clean spot within 300 m");
    assert!(chosen.fault.is_none());
    assert_ne!(chosen.at, first.at);
    assert!(fighter_start::least(&runtime, &chosen.take_off, 750.0).is_none());

    // The first step: under Fighters it is put there; under Geometry left.
    for (rule, moved) in [(SpawnClear::Fighters, true), (SpawnClear::Geometry, false)] {
        let (mut flown, _) = with_pole();
        flown.spawn_placement = SpawnPlacement::Beside;
        flown.spawn_clear = rule;
        flown.step(&crate::mech::MechInput::default());
        let p = flown.ai[0].mech.position;
        if moved {
            let to = flown.spawns_moved_beside[0];
            assert_eq!(to.slot, Who::Ai(0));
            assert_eq!(to.collider, building);
            assert!((to.depth - 2_000.0).abs() < 1.0, "{to:?}");
            assert_eq!(to.to, Some(chosen.at));
            // Within a tick's travel of it.
            assert!(
                (p.x - chosen.at.x).hypot(p.z - chosen.at.z) < 100.0,
                "{p:?}"
            );
        } else {
            assert!(flown.spawns_moved_beside.is_empty());
            assert!(p.x.hypot(p.z - 50_000.0) < 100.0, "{p:?}");
        }
    }

    // A ground actor inside the building is R12's, never the fighters'.
    let (mut ground, _) = fighter();
    ground.ai[0].mech.spec.actor_class = 0;
    assert_eq!(fighter_start::inside(&ground, 0), None);
}
