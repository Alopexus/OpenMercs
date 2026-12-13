//! The skeleton a fire origin hangs off, on the archive's own Timber Wolf.
//!
//! The combat analysis, *The skeleton a fire origin hangs off*, walked
//! the eight origins up their parent chains and printed the tree; this pins
//! that tree, and checks that the runtime's composition of an origin through
//! it — the torso's pan and tilt about the torso pivot — puts a point where
//! the drawn pose puts the same point.

use crate::common::archive;
use mercs_app::geometry;
use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::pose;
use mercs_sim::movement::Vector3;

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.5)
}

/// The Timber Wolf's eight origins hang off the tree the handover printed:
/// the head and the three torsos off the torso pivot, the arms off a
/// shoulder line under it, the legs off the root.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_timber_wolfs_eight_origins_hang_off_the_authored_skeleton() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "timbrwlf", chassis_model::NEAREST_DETAIL_LEVEL);
    assert!(!model.is_empty(), "the Timber Wolf should decode");
    let base = model.node_namespace_base;

    // The handover printed the tree in the authored frame; the model's
    // frame is world axes, which negate X and Z (`to_world_axes`), so the
    // numbers here are its with those two signs flipped.
    const ROOT: (i32, [f32; 3]) = (1, [10.0, 603.0, 20.0]);
    const PIVOT: (i32, [f32; 3]) = (12, [7.0, 650.0, 8.0]);
    const SHOULDER: (i32, [f32; 3]) = (21, [10.0, 852.0, -91.0]);
    let expected: [Vec<(i32, [f32; 3])>; 8] = [
        vec![(18, [10.0, 944.0, 146.0]), PIVOT, ROOT],
        vec![(17, [-227.0, 1030.0, 135.0]), PIVOT, ROOT],
        vec![(19, [10.0, 642.0, 262.0]), PIVOT, ROOT],
        vec![(16, [246.0, 1030.0, 135.0]), PIVOT, ROOT],
        vec![
            (23, [-368.0, 535.0, 470.0]),
            (22, [-197.0, 874.0, -91.0]),
            SHOULDER,
            PIVOT,
            ROOT,
        ],
        vec![
            (25, [392.0, 535.0, 470.0]),
            (24, [220.0, 874.0, -91.0]),
            SHOULDER,
            PIVOT,
            ROOT,
        ],
        vec![(3, [-78.0, 485.0, 76.0]), ROOT],
        vec![(2, [98.0, 485.0, 76.0]), ROOT],
    ];
    for (location, want) in expected.iter().enumerate() {
        let chain = model.fire_origin_chain(location);
        println!("location {location}: {chain:?}");
        assert_eq!(chain.len(), want.len(), "location {location}: {chain:?}");
        for ((key, at), (want_key, want_at)) in chain.iter().zip(want) {
            assert_eq!(*key - base, *want_key, "location {location}: {chain:?}");
            assert!(
                close(*at, *want_at),
                "location {location}: node {want_key} at {at:?}, expected {want_at:?}"
            );
        }
        let origin = model.fire_origins[location].expect("authored");
        assert!(
            close(origin, chain[0].1),
            "the origin is its own node's position"
        );
    }
    assert_eq!(model.torso_node(), Some(12));
    assert!(close(model.torso_pivot().expect("a torso"), PIVOT.1));
    let hung: Vec<bool> = (0..8)
        .map(|l| model.fire_origin_hangs_off_torso(l))
        .collect();
    assert_eq!(
        hung,
        [true, true, true, true, true, true, false, false],
        "six hang off the torso, the legs off the root"
    );
}

/// Where a point on the torso ends up under the drawn pose, for a torso
/// pitch and yaw.
fn posed(model: &ChassisModel, part: usize, point: [f32; 3], pitch: f32, yaw: f32) -> [f32; 3] {
    let pose = pose::compose(model, &pose::torso_channels(model, pitch, yaw));
    let moved = pose.transforms[part].transform_point([
        f64::from(point[0]),
        f64::from(point[1]),
        f64::from(point[2]),
    ]);
    [moved[0] as f32, moved[1] as f32, moved[2] as f32]
}

/// **The runtime's composition puts a muzzle where the pose puts the
/// barrel.** A point on the head part, taken as an origin that hangs off
/// the torso, is composed through the torso pivot by the runtime's own
/// `FireOrigins::offset` and lands where `pose::compose` moves the same
/// point for the same pitch and yaw — which pins the tilt's sign and the
/// pan's, and that both turn about the pivot and not the feet.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_torso_hung_origin_composes_where_the_pose_draws_it() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "timbrwlf", chassis_model::NEAREST_DETAIL_LEVEL);
    let head = model
        .part_names
        .iter()
        .position(|name| name.to_ascii_uppercase().ends_with("_HEAD"))
        .expect("a head part");
    let centre = model.part_bounds[head].centre();
    let point = [centre[0] + 50.0, centre[1] + 100.0, centre[2] + 200.0];
    let mut origins = geometry::fire_origins(&model).expect("authored origins");
    assert!(origins.torso_pivot.is_some() && origins.torso_hung[0]);
    origins.locations[0] = Some(Vector3 {
        x: point[0],
        y: point[1],
        z: point[2],
    });
    for (pitch, yaw) in [
        (20.0, 0.0),
        (-15.0, 0.0),
        (0.0, 30.0),
        (0.0, -50.0),
        (12.0, 40.0),
    ] {
        let drawn = posed(&model, head, point, pitch, yaw);
        let composed = origins.offset(Some(0), yaw, 0.0, pitch).expect("composed");
        let composed = [composed.x, composed.y, composed.z];
        println!("pitch {pitch} yaw {yaw}: drawn {drawn:?}, composed {composed:?}");
        assert!(
            close(drawn, composed),
            "pitch {pitch} yaw {yaw}: the pose draws the point at {drawn:?} and the runtime puts the muzzle at {composed:?}"
        );
    }
    // And a point moved by the feet alone, for contrast: the head lifted
    // about the feet by the same pitch is not where the pose draws it.
    let about_the_feet = {
        let (s, c) = 20f32.to_radians().sin_cos();
        [
            point[0],
            point[1] * c + point[2] * s,
            -point[1] * s + point[2] * c,
        ]
    };
    assert!(
        !close(posed(&model, head, point, 20.0, 0.0), about_the_feet),
        "turning about the feet is measurably wrong here"
    );
}
