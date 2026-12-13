//! B5's dash glance: the edge measured from triangles, the Catapult's from
//! its committed package, and the gaze read in the cockpit's axes.

use super::*;
use crate::views::{Lens, Tangents};
use mercs_render::overlay::Rect;
use mercs_xr::session::frame_loop::{product, quaternion_roll, quaternion_yaw_pitch, rotate};

/// A line of sight's yaw and pitch, degrees, to a point about the eye in
/// model axes.
fn angles(p: [f32; 3]) -> (f32, f32) {
    let h = p[0].hypot(p[2]);
    ((-p[0]).atan2(p[2]).to_degrees(), p[1].atan2(h).to_degrees())
}

/// **A long bar across the window, with no corner inside it**: the edge
/// ahead is the bar's top, though its corners stand 40 degrees out either
/// side; the walls either side close those yaws, which take their
/// neighbours' edge.
#[test]
fn a_bar_across_the_window_is_found_between_its_corners() {
    // A bar 80 ahead, its top 10 under the eye, from 70 left to 70 right.
    let (z, top, bottom, half) = (80.0, -10.0, -14.0, 70.0);
    let mut triangles = vec![
        [[half, top, z], [-half, top, z], [-half, bottom, z]],
        [[half, top, z], [-half, bottom, z], [half, bottom, z]],
    ];
    // Walls 85 to either side, floor to ceiling, from the eye to 40 ahead.
    for x in [85.0_f32, -85.0] {
        triangles.push([[x, -100.0, -10.0], [x, 100.0, -10.0], [x, 100.0, 40.0]]);
        triangles.push([[x, -100.0, -10.0], [x, 100.0, 40.0], [x, -100.0, 40.0]]);
    }
    let edge = DashEdge::measure(&triangles).expect("an edge");
    let ahead = angles([0.0, top, z]).1;
    assert!((edge.at(0.0) + ahead).abs() < 1e-3, "{}", edge.at(0.0));
    // Off the bar's middle its top is farther, so less far below.
    let at30 = angles([-z * 30.0_f32.to_radians().tan(), top, z]);
    assert!((at30.0 - 30.0).abs() < 1e-3);
    assert!(
        (edge.at(30.0) + at30.1).abs() < 0.2,
        "{} {:?}",
        edge.at(30.0),
        at30
    );
    // Past 64.5 degrees (the walls at 85 meet 40 ahead) the walls close the
    // window: those yaws take the last windowed yaw's edge.
    let k = |yaw: f32| ((yaw + YAW_REACH) / YAW_STEP).round() as usize;
    assert!(edge.windowed[k(0.0)] && edge.windowed[k(60.0)]);
    assert!(!edge.windowed[k(80.0)] && !edge.windowed[k(-80.0)]);
    assert!((edge.at(80.0) - edge.at(62.5)).abs() < 0.3, "{edge:?}");
    // The thresholds where the gaze looks: N15's margins on the edge.
    let rule = Rule::Package(edge.clone());
    let t = rule.at(0.0);
    assert!((t.hide_below - (edge.at(0.0) + HIDE_PAST_EDGE)).abs() < 1e-5);
    assert!((t.show_above - (edge.at(0.0) - SHOW_ABOVE_EDGE)).abs() < 1e-5);
    // Nothing at all: no edge.
    assert!(DashEdge::measure(&[]).is_none());
}

/// **The Catapult's dash, from its committed package**: ahead, the
/// windscreen's lower frame 10.4 degrees down; 11 to 12 down at 30 either
/// side; the side consoles 17.5 to 20 down at 60; the canopy's pillars near
/// 70 windowless; symmetric either side. Printed as the run's evidence.
/// (Ahead 7 and 9 to 10 at 30 until the owner's Blender pass of
/// 2026-11-30 lowered the dash's displays and its glare shield.)
#[test]
fn the_catapults_dash_edge_is_measured_from_its_package() {
    let dir = crate::remake::root().join("catapult");
    let interior = crate::remake_cockpit::load(&dir)
        .expect("it validates")
        .expect("it has one");
    let started = std::time::Instant::now();
    let edge = DashEdge::of_interior(&interior).expect("an edge");
    let took = started.elapsed();
    for k in 0..columns() {
        let yaw = yaw_of(k);
        let rule = Rule::Package(edge.clone());
        let t = rule.at(yaw);
        println!(
            "b5 dash edge: yaw {yaw:+6.1} windowed {} edge {:5.2} down, hide below {:5.2}, show above {:5.2}",
            u8::from(edge.windowed[k]),
            edge.below[k],
            t.hide_below,
            t.show_above
        );
    }
    println!("b5 dash edge: measured in {took:?}");
    assert!((edge.at(0.0) - 10.4).abs() < 0.5, "{}", edge.at(0.0));
    for yaw in [-30.0, 30.0] {
        let e = edge.at(yaw);
        assert!((11.0..=12.5).contains(&e), "{yaw}: {e}");
    }
    for yaw in [-60.0, 60.0] {
        let e = edge.at(yaw);
        assert!((17.0..=21.0).contains(&e), "{yaw}: {e}");
    }
    for yaw in [-90.0_f32, -60.0, -30.0, -10.0, 10.0, 30.0, 60.0, 90.0] {
        assert!(
            (edge.at(yaw) - edge.at(-yaw)).abs() < 1.0,
            "{yaw}: {} {}",
            edge.at(yaw),
            edge.at(-yaw)
        );
    }
    let k = |yaw: f32| ((yaw + YAW_REACH) / YAW_STEP).round() as usize;
    assert!(edge.windowed[k(0.0)] && edge.windowed[k(30.0)] && edge.windowed[k(60.0)]);
    assert!(!edge.windowed[k(70.0)] && !edge.windowed[k(-70.0)]);
    // A pillar never hides the HUD sooner than the dash beside it: its yaw
    // takes the side consoles' edge, not the pillar's level.
    assert!(edge.at(70.0) > 15.0 && edge.at(-70.0) > 15.0, "{edge:?}");
    // The thresholds ahead: 15.4 and 9.4 (12 and 6 before the owner's pass
    // lowered the dash), against N15's 20 and 14.
    let t = Rule::Package(edge).at(0.0);
    assert!(
        (t.hide_below - 15.4).abs() < 0.5 && (t.show_above - 9.4).abs() < 0.5,
        "{t:?}"
    );
}

/// **The Catapult's windscreen top frame over the reticle's rest** (B6, the
/// owner's "Compass needs to be pushed further up in VR"): from its
/// committed package, the lowest pitch above the eye's level a line of
/// sight meets at each yaw the compass's strip spans (21.6 either side at
/// the default 55 degrees), printed as the run's evidence. The control: a
/// bar standing 20 degrees over the eye is found at 20.
#[test]
fn the_catapults_windscreen_top_frame_is_measured_from_its_package() {
    let (z, bottom) = (80.0_f32, 80.0 * 20.0_f32.to_radians().tan());
    let bar = [
        [
            [60.0, bottom, z],
            [-60.0, bottom, z],
            [-60.0, bottom + 10.0, z],
        ],
        [
            [60.0, bottom, z],
            [-60.0, bottom + 10.0, z],
            [60.0, bottom + 10.0, z],
        ],
    ];
    let found = frame_above(&bar, 0.0).expect("the bar");
    assert!((found - 20.0).abs() < 1e-3, "{found}");
    assert!(frame_above(&bar, 80.0).is_none());
    let dir = crate::remake::root().join("catapult");
    let interior = crate::remake_cockpit::load(&dir)
        .expect("it validates")
        .expect("it has one");
    let triangles = opaque_triangles(&interior);
    let mut lowest = f32::INFINITY;
    for k in -12..=12 {
        #[allow(clippy::cast_precision_loss)]
        let yaw = k as f32 * 2.5;
        let above = frame_above(&triangles, yaw);
        println!(
            "b6 windscreen top: yaw {yaw:+6.1} frame {}",
            above.map_or_else(|| "none".to_owned(), |a| format!("{a:5.2} up"))
        );
        if yaw.abs() <= 22.5
            && let Some(a) = above
        {
            lowest = lowest.min(a);
        }
    }
    println!("b6 windscreen top: lowest over the compass's span {lowest:.2} degrees up");
    // Ahead, the frame stands well over the compass's old strip (9 to 13).
    let ahead = frame_above(&triangles, 0.0).expect("a frame over the eye");
    assert!(ahead > 13.0, "{ahead}");
    assert!(lowest.is_finite());
}

/// **The fallback is N15's pair**, wherever the head looks.
#[test]
fn a_cockpit_without_a_package_keeps_n15s_pair() {
    for yaw in [-120.0, -60.0, 0.0, 45.0, 90.0] {
        let t = Rule::Fallback.at(yaw);
        assert_eq!(
            (t.edge, t.hide_below, t.show_above),
            (None, FALLBACK_HIDE_BELOW, FALLBACK_SHOW_ABOVE)
        );
    }
    assert_eq!((FALLBACK_HIDE_BELOW, FALLBACK_SHOW_ABOVE), (20.0, 14.0));
}

fn eyes(yaw: f32, pitch: f32, roll: f32) -> [View; 2] {
    let q = product(
        quaternion_yaw_pitch(yaw.to_radians(), pitch.to_radians()),
        quaternion_roll(roll.to_radians()),
    );
    let v = |a: [f32; 3]| Vec3::new(a[0], a[1], a[2]);
    [-3.2_f32, 3.2].map(|x| View {
        rect: Rect::new(0, 0, 100, 100),
        lens: Lens::OffAxis(Tangents {
            left: -1.0,
            right: 1.0,
            down: -1.0,
            up: 1.0,
        }),
        forward: v(rotate(q, [0.0, 0.0, -1.0])),
        up: v(rotate(q, [0.0, 1.0, 0.0])),
        offset: v(rotate(q, [x, 0.0, 0.0])),
        cockpit: None,
    })
}

/// **The gaze is read in the cockpit's axes**: a head turned 30 left and
/// pitched 20 down, rolled or not, looks 30 left and 20 down; in a cockpit
/// model turned 90 degrees and pitched 10 up, the same head looks against
/// the model's own ahead and level.
#[test]
fn the_gaze_reads_against_the_cockpit() {
    let frame = Frame::looking(Vec3::new(0.0, 0.0, -1.0));
    for roll in [0.0, 20.0] {
        let g = gaze(frame, None, &eyes(30.0, -20.0, roll)).expect("eyes");
        // The stand-in's yaw turns left; the gaze's yaw is positive right.
        assert!(
            (g.yaw + 30.0).abs() < 0.01 && (g.below - 20.0).abs() < 0.01,
            "{g:?}"
        );
    }
    // The model's axes in the world's: ahead -Z, up +Y, its +X (the pilot's
    // left) the world's -X, as a cockpit facing -Z has them.
    let facing = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
    let g = gaze(frame, Some(facing), &eyes(30.0, -20.0, 0.0)).expect("eyes");
    assert!(
        (g.yaw + 30.0).abs() < 0.01 && (g.below - 20.0).abs() < 0.01,
        "{g:?}"
    );
    // The model pitched 10 up about its right: its ahead tilts up, so the
    // same head looks 30 down against it.
    let (s, c) = 10.0_f32.to_radians().sin_cos();
    let ahead = [0.0, s, -c];
    let up = [0.0, c, s];
    let pitched = std::array::from_fn(|r| [[-1.0, 0.0, 0.0][r], up[r], ahead[r]]);
    let g = gaze(frame, Some(pitched), &eyes(0.0, -20.0, 0.0)).expect("eyes");
    assert!(g.yaw.abs() < 0.01 && (g.below - 30.0).abs() < 0.01, "{g:?}");
    assert!(gaze(frame, None, &[]).is_none());
}
