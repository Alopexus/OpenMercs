// Included inside mission_runtime's tests: R11's start beside a building
// (`crate::spawn_beside`, `RULE` version 54's placeholder).

/// AI actor 0 at (0, 500 m), facing 30 degrees, inside a box 8 m deep to its
/// west, 10 m to its south and 30 m to its east and north; the box is tall
/// enough to hold the point its swept query starts from.
fn inside_a_building() -> MissionRuntime {
    let mut runtime = engagement(&[(0.0, 50_000.0)]);
    runtime.ai[0].mech.heading_degrees = 30.0;
    let index = runtime.scenery.len();
    runtime.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: -800.0,
            y: -1_000.0,
            z: 49_000.0,
        },
        max: Vector3 {
            x: 3_000.0,
            y: 100_000.0,
            z: 53_000.0,
        },
        sphere_centre: Vector3 {
            x: 1_100.0,
            y: 49_500.0,
            z: 51_000.0,
        },
        sphere_radius: 100_000.0,
        polygons: None,
        contributes_support: true,
    });
    runtime.scenery_statics.push(None);
    runtime
}

/// **Beside, Enhanced's**: the actor found inside, 8 m deep, and put on the
/// nearest face's far side (the west, by its radius and a metre), its heading
/// as authored, on the first step; **authored, Classic's**: found and left.
#[test]
fn a_start_inside_a_building_is_put_beside_its_nearest_face_under_beside_only() {
    use crate::spawn_beside::{self, SpawnPlacement};
    let runtime = inside_a_building();
    let found = spawn_beside::enclosures(&runtime);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].slot, Who::Ai(0));
    assert!((found[0].depth - 800.0).abs() < 1e-3, "{found:?}");

    let mut beside = inside_a_building();
    beside.spawn_placement = SpawnPlacement::Beside;
    let radius = beside.ai[0].mech.spec.collision_radius.max(0.0);
    beside.step(&crate::mech::MechInput::default());
    let moved = &beside.spawns_moved_beside;
    assert_eq!(moved.len(), 1, "{moved:?}");
    let to = moved[0].to.expect("a clear spot");
    assert!(
        (to.x - (-800.0 - radius - spawn_beside::CLEARANCE_MARGIN)).abs() < 1e-3,
        "the west face: {to:?}"
    );
    assert!((to.z - 50_000.0).abs() < 1e-3, "straight out: {to:?}");
    assert_eq!(beside.ai[0].mech.heading_degrees, 30.0, "as authored");
    assert!(spawn_beside::enclosures(&beside).is_empty(), "out");

    let mut authored = inside_a_building();
    authored.step(&crate::mech::MechInput::default());
    assert!(authored.spawns_moved_beside.is_empty());
    assert_eq!(spawn_beside::enclosures(&authored).len(), 1, "left inside");
}

/// **A face that is blocked is passed over**: another box against the west
/// face sends the actor out of the next nearest, the south.
#[test]
fn a_blocked_face_sends_the_start_to_the_next_nearest() {
    use crate::spawn_beside::{self, SpawnPlacement};
    let mut runtime = inside_a_building();
    let index = runtime.scenery.len();
    runtime.scenery.push(Target {
        actor: SCENERY_TARGET_BASE + index as u32,
        min: Vector3 {
            x: -5_000.0,
            y: -1_000.0,
            z: 49_000.0,
        },
        max: Vector3 {
            x: -800.0,
            y: 100_000.0,
            z: 55_000.0,
        },
        sphere_centre: Vector3 {
            x: -2_900.0,
            y: 49_500.0,
            z: 52_000.0,
        },
        sphere_radius: 100_000.0,
        polygons: None,
        contributes_support: true,
    });
    runtime.scenery_statics.push(None);
    runtime.spawn_placement = SpawnPlacement::Beside;
    let radius = runtime.ai[0].mech.spec.collision_radius.max(0.0);
    let moved = spawn_beside::place(&mut runtime, SpawnPlacement::Beside);
    let to = moved[0].to.expect("a clear spot");
    assert!((to.x - 0.0).abs() < 1e-3, "{to:?}");
    assert!(
        (to.z - (49_000.0 - radius - spawn_beside::CLEARANCE_MARGIN)).abs() < 1e-3,
        "the south face: {to:?}"
    );
}
