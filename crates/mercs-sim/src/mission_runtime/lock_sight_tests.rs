// Included inside mission_runtime's tests: the missile lock's sight line
// (`mission_runtime::lock_sight`, ADR 0051's sight-line section).

/// A made-up relief: a ridge thirty metres high across the line from the
/// player to a hostile two hundred metres ahead, its
/// crest at `z = 10_000`, flat everywhere else.
struct LockRidge;

impl crate::relief::ReliefSource for LockRidge {
    fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
        use crate::relief::{TILE_SIZE, TILE_STEP, TILE_VERTICES};
        let mut heights = Vec::new();
        for j in 0..TILE_VERTICES as i64 {
            for i in 0..TILE_VERTICES as i64 {
                let x = tx * TILE_SIZE + i * TILE_STEP;
                let z = tz * TILE_SIZE + j * TILE_STEP;
                let across = (-40_000..=40_000).contains(&x);
                #[allow(clippy::cast_precision_loss)]
                let rise = (4_000.0 - (z - 10_000).abs() as f64).max(0.0) * 0.75;
                heights.push(if across { rise } else { 0.0 });
            }
        }
        heights
    }

    fn bound(&self) -> f64 {
        3_000.0
    }
}

/// The player with an LRM selected and a hostile two hundred metres ahead,
/// held as `TARGET_AT_RETICLE` holds it; the eye six metres up. `sight`
/// turns the rule on.
fn lock_sight_fixture(sight: bool) -> MissionRuntime {
    let mut runtime = engagement(&[(0.0, 20_000.0)]);
    let lrm =
        crate::weapon_catalog::class(crate::weapon_catalog::index_of("cLRM20").expect("cLRM20"))
            .expect("the class");
    runtime.pilots[0].mech.spec.weapons = vec![WeaponMount::ungrouped(lrm)];
    runtime.stand_ins.lock_needs_sight = sight;
    runtime.stand_ins.muzzle_height = 600.0;
    runtime.target_nearest_enemy(0);
    assert!(runtime.pilots[0].lock.is_some(), "a hostile to lock");
    runtime.pilots[0].restriction_bypass = true;
    runtime
}

fn lock_input() -> MechInput {
    MechInput {
        selected_weapon: Some(0),
        ..MechInput::default()
    }
}

/// Step until the lock is made or the dwell has had its time twice over.
fn locks(runtime: &mut MissionRuntime) -> bool {
    use crate::target_lock::LOCK_DWELL_TICKS;
    for _ in 0..2 * LOCK_DWELL_TICKS {
        runtime.step(&lock_input());
        if runtime.pilots[0].missile_lock.locked {
            return true;
        }
    }
    false
}

/// **Behind a ridge, no lock under the rule; the original locks through
/// it.** The relief is the simulation's own (`StandIns::ground_relief`),
/// its tiles built along the line by the rule before it is cast.
#[test]
fn the_sight_rule_refuses_a_lock_behind_a_ridge() {
    let run = |sight: bool| {
        let mut runtime = lock_sight_fixture(sight);
        runtime.stand_ins.ground_relief = true;
        assert!(runtime.install_relief(std::sync::Arc::new(LockRidge)));
        let made = locks(&mut runtime);
        let handle = runtime.pilots[0].lock.expect("still held");
        let cost = runtime.lock_sight_cost(handle);
        (made, runtime.pilots[0].lock_sight, cost)
    };
    let (made, sight, _) = run(false);
    assert!(made, "the original locks through the ridge");
    assert_eq!(sight, lock_sight::LockSight::default(), "and asks nothing");
    let (made, sight, cost) = run(true);
    assert!(!made, "no lock behind the ridge: {sight:?}");
    assert!(
        matches!(sight.blocked, Some(lock_sight::SightBlock::Scenery(_))),
        "the ridge's tile blocks it: {sight:?}"
    );
    assert_eq!(sight.asked, sight.refused, "every update it asked");
    let (candidates, admitted, triangles) = cost.expect("the line has ends");
    eprintln!(
        "lock sight, ridge at 100 m of 200 m: {} updates asked, {candidates} candidates, \
         {admitted} admitted, {triangles} triangles",
        sight.asked
    );
}

/// **In the open the rule changes nothing**: the lock is made, on the same
/// tick as the original's.
#[test]
fn the_sight_rule_locks_in_the_open_as_the_original_does() {
    let tick_of_lock = |sight: bool| {
        let mut runtime = lock_sight_fixture(sight);
        assert!(locks(&mut runtime), "the lock is made");
        (runtime.tick, runtime.pilots[0].lock_sight)
    };
    let (original, _) = tick_of_lock(false);
    let (ruled, sight) = tick_of_lock(true);
    assert_eq!(ruled, original, "on the same tick");
    assert_eq!(sight.blocked, None, "the line is clear");
    assert!(sight.asked > 0, "and it was asked");
    assert_eq!(sight.refused, 0);
}

/// **Behind a building, no lock under the rule.** A box collider, a
/// structure's, across the line halfway.
#[test]
fn the_sight_rule_refuses_a_lock_behind_a_building() {
    let run = |sight: bool| {
        let mut runtime = lock_sight_fixture(sight);
        runtime.scenery = vec![wall_box(0, (-3_000.0, 3_000.0), (9_000.0, 11_000.0))];
        runtime.scenery_statics = vec![None];
        (locks(&mut runtime), runtime.pilots[0].lock_sight)
    };
    assert!(run(false).0, "the original locks through the building");
    let (made, sight) = run(true);
    assert!(!made, "no lock behind the building");
    assert_eq!(sight.blocked, Some(lock_sight::SightBlock::Scenery(0)));
}

/// **A building that is the target does not block its own lock**, nor does
/// the unregistered twin box that shares its footprint; a wall in front of
/// it does.
#[test]
fn a_building_target_does_not_block_its_own_lock() {
    let run = |wall: bool| {
        let mut runtime = lock_sight_fixture(true);
        let building = runtime
            .world
            .push_static(crate::world::StaticObject {
                position: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 20_000.0,
                },
                flags: ContactFlags::LOCAL_PLAYER_CONTACT,
                extent: 0,
                hit_points: 100,
                present: true,
                discovered_by: 0,
                allegiance: None,
            })
            .expect("the static fits");
        let footprint = ((-3_000.0, 3_000.0), (18_000.0, 22_000.0));
        runtime.scenery = vec![
            wall_box(0, footprint.0, footprint.1),
            wall_box(1, footprint.0, footprint.1),
        ];
        runtime.scenery_statics = vec![
            None,
            Some(SceneryStatic {
                handle: building,
                category: 0,
            }),
        ];
        if wall {
            runtime
                .scenery
                .push(wall_box(2, (-50_000.0, 50_000.0), (9_900.0, 10_100.0)));
            runtime.scenery_statics.push(None);
        }
        runtime.pilots[0].lock = Some(building);
        (locks(&mut runtime), runtime.pilots[0].lock_sight)
    };
    let (made, sight) = run(false);
    assert!(
        made,
        "the building and its twin are the target, not cover: {sight:?}"
    );
    let (made, sight) = run(true);
    assert!(!made, "a wall in front of the building blocks it");
    assert_eq!(sight.blocked, Some(lock_sight::SightBlock::Scenery(2)));
}

/// **A target that goes behind cover loses its lock as one that leaves the
/// cone does**: the lock at once, the cone bit with it, the dwell climbing
/// back a tick an update; out again before it has climbed all the way, the
/// lock comes back after as many updates as it was hidden.
#[test]
fn a_lock_lost_behind_cover_comes_back_as_after_the_cone() {
    let mut runtime = lock_sight_fixture(true);
    assert!(locks(&mut runtime), "locked in the open");
    // Hold it a while, so the dwell is at zero.
    for _ in 0..10 {
        runtime.step(&lock_input());
    }
    assert!(runtime.pilots[0].missile_lock.locked);
    assert_eq!(runtime.pilots[0].missile_lock.dwell_ticks, 0);
    runtime.scenery = vec![wall_box(0, (-50_000.0, 50_000.0), (9_900.0, 10_100.0))];
    runtime.scenery_statics = vec![None];
    let hidden = 40;
    for k in 1..=hidden {
        runtime.step(&lock_input());
        let lock = runtime.pilots[0].missile_lock;
        assert!(!lock.locked, "the lock goes on the first update hidden");
        assert!(!lock.in_cone, "and the cone bit with it");
        assert!(lock.acquiring, "the dwell is still live");
        assert_eq!(lock.dwell_ticks, k, "climbing a tick an update");
    }
    runtime.scenery.clear();
    runtime.scenery_statics.clear();
    let mut back = None;
    for k in 1..=2 * hidden {
        runtime.step(&lock_input());
        if runtime.pilots[0].missile_lock.locked {
            back = Some(k);
            break;
        }
    }
    // The cone's own path: the dwell counts down from where it climbed to,
    // and the lock is made on the update after it reaches zero.
    assert_eq!(back, Some(hidden + 1), "back after the dwell it lost");
}

/// **The floor plane blocks where the line goes down through it** short of
/// the target, and not a line that only meets it at the target's own
/// ground.
#[test]
fn the_floor_plane_blocks_a_line_into_a_pit() {
    let runtime = lock_sight_fixture(true);
    let eye = Vector3 {
        x: 0.0,
        y: 600.0,
        z: 0.0,
    };
    let pit = Vector3 {
        x: 0.0,
        y: -3_000.0,
        z: 20_000.0,
    };
    assert!(runtime.floor_crossing(eye, pit).is_some(), "into a pit");
    let shallow = Vector3 { y: -20.0, ..pit };
    assert!(
        runtime.floor_crossing(eye, shallow).is_none(),
        "the target's own ground"
    );
    let level = Vector3 { y: 600.0, ..pit };
    assert!(runtime.floor_crossing(eye, level).is_none(), "above it");
}

/// **A beacon's lock holds behind the ridge** (the owner's Q15): with the
/// hostile beaconed, the lock is made on the first update under the rule,
/// as under the original's, and the line is never asked; without the
/// beacon the same spot is refused (the control).
#[test]
fn a_beacon_locks_through_the_ridge() {
    let run = |beacon: bool| {
        let mut runtime = lock_sight_fixture(true);
        runtime.stand_ins.ground_relief = true;
        assert!(runtime.install_relief(std::sync::Arc::new(LockRidge)));
        runtime.ai[0].mech.beacon = beacon;
        runtime.step(&lock_input());
        let first = runtime.pilots[0].missile_lock.locked;
        (first, locks(&mut runtime), runtime.pilots[0].lock_sight)
    };
    let (first, made, sight) = run(true);
    assert!(first && made, "the beacon locks at once: {sight:?}");
    assert_eq!(sight.asked, 0, "and the line is not asked");
    let (first, made, sight) = run(false);
    assert!(!first && !made, "no beacon, no lock behind the ridge");
    assert!(sight.refused > 0);
}

/// **A NARC hit plants its beacon** on the Mech it strikes, and the
/// computer tells the player who fired it; the next update locks it. A
/// recording made before the rule (`narc_plants_beacon` off) plants
/// nothing.
#[test]
fn a_narc_hit_plants_its_beacon() {
    let run = |plants: bool| {
        let mut runtime = engagement(&[(0.0, 5_000.0)]);
        let narc =
            crate::weapon_catalog::class(crate::weapon_catalog::index_of("NARC").expect("NARC"))
                .expect("the class");
        runtime.pilots[0].mech.spec.weapons = vec![WeaponMount::ungrouped(narc)];
        runtime.pilots[0].mech.slots =
            vec![WeaponSlot::new(runtime.pilots[0].mech.spec.weapons[0])];
        runtime.stand_ins.stand_in_actor = None;
        // A muzzle off the floor: the NARC falls under gravity.
        runtime.stand_ins.muzzle_height = 600.0;
        runtime.stand_ins.narc_plants_beacon = plants;
        runtime.ai[0].mech.slots.clear();
        runtime.target_nearest_enemy(0);
        runtime.pilots[0].restriction_bypass = true;
        let mut posted = false;
        let (mut fired, mut struck) = (0, 0);
        // Short of the dwell, so only the beacon can have locked it.
        for tick in 0..300 {
            let report = runtime.step(&MechInput {
                fire: tick == 0,
                ..lock_input()
            });
            fired += report.fired;
            struck += report.impacts - report.ground_impacts - report.scenery_impacts;
            posted |= runtime
                .messages
                .iter()
                .any(|m| m.line == crate::messages::computer::NARC_LOCK_ACQUIRED);
            if runtime.ai[0].mech.beacon {
                break;
            }
        }
        assert_eq!((fired, struck), (1, 1), "one NARC, and it struck");
        runtime.step(&lock_input());
        (
            runtime.ai[0].mech.beacon,
            posted,
            runtime.pilots[0].missile_lock.locked,
        )
    };
    assert_eq!(run(true), (true, true, true), "planted, said, locked");
    assert_eq!(
        run(false),
        (false, false, false),
        "nothing planted before it"
    );
}

/// What became of one LRM salvo the player fired, counted from the
/// step's report with no other weapon in the mission.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Salvo {
    fired: u64,
    struck: u64,
    ridge: u64,
    /// On the flat floor past the ridge.
    floor: u64,
    expired: u64,
    /// Whether every missile of the cycle carried the latched target.
    latched: bool,
    /// Whether the lock was held on the tick the cycle opened, and after
    /// the tick the last missile left.
    locked_at_launch: bool,
    locked_at_end: bool,
}

/// **One LRM salvo at the hostile on the ridge's map**: the hostile pinned
/// at `at` (and at `after_trigger` from the tick the cycle opens, when one
/// is given), the torso tilted to `tilt` (the ramp's target, as the
/// controller sends it) from `tilt_from` ticks after the trigger (negative:
/// before it), the trigger pulled once, every missile followed to its end.
fn ridge_salvo(
    beacon: bool,
    at: Vector3,
    tilt: f32,
    tilt_from: i32,
    after_trigger: Option<Vector3>,
) -> Salvo {
    let mut runtime = lock_sight_fixture(true);
    runtime.pilots[0].mech.slots = vec![WeaponSlot::new(runtime.pilots[0].mech.spec.weapons[0])];
    runtime.stand_ins.stand_in_actor = None;
    // A Mech-sized box rather than the thirty-metre fallback cube.
    runtime.stand_ins.target_radius = 500.0;
    // **The sphere's centre, F6's seeker.** The stand-in cube is centred on
    // the hostile's feet, as an unmeasured actor's box is; the original's
    // point, the body origin, stands a chassis's clearance above them, so
    // under it these salvos would steer at a point the stand-in box does
    // not hold. The original's rule is counted on a real map with measured
    // boxes (`mercs-app`'s `lofted_shot`).
    runtime.missile_aim = crate::projectiles::MissileAim::SphereCentre;
    runtime.stand_ins.ground_relief = true;
    assert!(runtime.install_relief(std::sync::Arc::new(LockRidge)));
    runtime.ai[0].mech.slots.clear();
    runtime.ai[0].mech.beacon = beacon;
    let handle = runtime.pilots[0].lock.expect("held");
    // Earn the lock where it can be earned, the torso already where the
    // pilot holds it before the trigger.
    for tick in -2 * crate::target_lock::LOCK_DWELL_TICKS..0 {
        runtime.place_actor(handle, at);
        runtime.step(&MechInput {
            torso_tilt: if tick >= tilt_from { tilt } else { 0.0 },
            ..lock_input()
        });
        if runtime.pilots[0].missile_lock.locked && tick >= tilt_from.min(0) - 1 {
            break;
        }
    }
    let source = runtime.player_shot_source();
    let mut salvo = Salvo {
        latched: true,
        locked_at_launch: runtime.pilots[0].missile_lock.locked,
        ..Salvo::default()
    };
    let mut pinned = at;
    for tick in 0..3_000 {
        let input = MechInput {
            fire: tick == 0,
            torso_tilt: if tick >= tilt_from { tilt } else { 0.0 },
            ..lock_input()
        };
        runtime.place_actor(handle, pinned);
        let report = runtime.step(&input);
        if tick == 0
            && let Some(moved) = after_trigger
        {
            pinned = moved;
        }
        salvo.fired += report.fired;
        salvo.struck +=
            report.impacts - report.ground_impacts - report.scenery_impacts - report.parts_shot;
        salvo.ridge += report.relief_impacts;
        salvo.floor += report.ground_impacts + report.scenery_impacts - report.relief_impacts;
        let mut live = 0;
        for shot in runtime.projectiles.iter().filter(|s| s.source == source) {
            live += 1;
            salvo.latched &= shot.target.is_some();
        }
        if report.fired > 0 {
            salvo.locked_at_end = runtime.pilots[0].missile_lock.locked;
        }
        if tick > 300 && live == 0 {
            break;
        }
    }
    salvo.expired = salvo.fired - salvo.struck - salvo.ridge - salvo.floor;
    salvo
}

/// The hostile behind the ridge, two hundred metres out.
const BEHIND_RIDGE: Vector3 = Vector3 {
    x: 0.0,
    y: 0.0,
    z: 20_000.0,
};

/// **A beaconed hostile behind the ridge: fired level, the salvo strikes
/// the ridge; fired with the torso pitched up hard, it climbs, comes down
/// over the crest and strikes the hostile** (the owner's Q15). Counted per
/// missile over the whole salvo, the beacon's lock held throughout.
#[test]
fn a_lofted_salvo_clears_the_ridge_and_a_level_one_strikes_it() {
    let level = ridge_salvo(true, BEHIND_RIDGE, 0.0, 0, None);
    let lofted = ridge_salvo(true, BEHIND_RIDGE, 90.0, -400, None);
    eprintln!("ridge, beacon, level:  {level:?}");
    eprintln!("ridge, beacon, lofted: {lofted:?}");
    for salvo in [level, lofted] {
        assert_eq!(salvo.fired, 20, "the whole cycle: {salvo:?}");
        assert!(salvo.latched, "every missile carries the target");
        assert!(salvo.locked_at_launch && salvo.locked_at_end, "{salvo:?}");
    }
    assert!(
        level.ridge > level.struck,
        "level: into the ridge {level:?}"
    );
    assert!(lofted.struck > lofted.ridge, "lofted: over it {lofted:?}");
}

/// **Without a beacon there is no lock behind the ridge, so no latch**: the
/// salvo flies unguided whatever the torso does.
#[test]
fn without_a_beacon_a_salvo_behind_the_ridge_is_unguided() {
    let salvo = ridge_salvo(false, BEHIND_RIDGE, 90.0, -400, None);
    eprintln!("ridge, no beacon, lofted: {salvo:?}");
    assert!(!salvo.locked_at_launch, "no lock");
    assert!(!salvo.latched, "nothing latched");
    assert_eq!(salvo.struck, 0, "and nothing guided onto it");
}

/// **A lock earned in the open still guides the missiles its cycle
/// latched** once the hostile steps behind the ridge (F5's "missiles
/// already in flight keep their latched seeker"): the lock drops, every
/// missile of the cycle still steers at the hostile, and the pilot who
/// pitches the torso up as the salvo leaves brings most of them over the
/// crest, where a level salvo puts them into it.
#[test]
fn a_lock_lost_behind_the_ridge_still_guides_its_salvo() {
    let open = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 4_000.0,
    };
    let level = ridge_salvo(false, open, 0.0, 0, Some(BEHIND_RIDGE));
    let lofted = ridge_salvo(false, open, 90.0, 1, Some(BEHIND_RIDGE));
    eprintln!("open then ridge, level:  {level:?}");
    eprintln!("open then ridge, lofted: {lofted:?}");
    for salvo in [level, lofted] {
        assert!(salvo.locked_at_launch, "locked in the open: {salvo:?}");
        assert!(!salvo.locked_at_end, "lost behind the ridge: {salvo:?}");
        assert!(salvo.latched, "every missile still steers: {salvo:?}");
        assert_eq!(salvo.fired, 20);
    }
    assert!(
        level.ridge > level.struck,
        "level: into the ridge {level:?}"
    );
    assert!(lofted.struck > lofted.ridge, "lofted: over it {lofted:?}");
}

/// **The ground's triangles are given their room with the first tile**: the
/// scenery's list grew by doubling, which copied every triangle it held
/// inside one step.
#[test]
fn the_ground_grows_without_moving_the_scenerys_list() {
    let mut runtime = lock_sight_fixture(true);
    runtime.stand_ins.ground_relief = true;
    assert!(runtime.install_relief(std::sync::Arc::new(LockRidge)));
    let at = runtime.pilots[0].mech.position;
    runtime.build_relief_ahead(at, 12_800.0);
    let (held, room, list) = (
        runtime.scenery_polygons.len(),
        runtime.scenery_polygons.capacity(),
        runtime.scenery_polygons.as_ptr(),
    );
    assert!(room - held > 1_000_000, "{held} of {room}");
    runtime.build_relief_ahead(at, 128_000.0);
    assert!(runtime.scenery_polygons.len() > held, "more ground was built");
    assert_eq!(runtime.scenery_polygons.as_ptr(), list, "and none of it moved");
}
