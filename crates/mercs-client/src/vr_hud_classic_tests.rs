//! Classic's HUD in a headset (B9), on the CPU: the lock's words and lever,
//! the plane where each lock puts it as the head turns, the plane as a
//! screen, and why the marks are drawn per eye (the two eyes against a
//! plane 10 m out and a target 400 m away).

use super::*;
use crate::views::{Lens, Tangents};
use mercs_render::hud::{LockOnRing, TargetScreen};
use mercs_xr::session::frame_loop::{quaternion_yaw_pitch, rotate};

/// The stand-in's eye: square, 2364 a side, 100 degrees across.
const SIDE: i32 = 2364;

/// **Both eyes for a head turned `yaw` left and `pitch` up**, degrees, 64
/// mm apart about the head, as the stand-in turns them.
fn eyes(yaw: f32, pitch: f32) -> [View; 2] {
    let q = quaternion_yaw_pitch(yaw.to_radians(), pitch.to_radians());
    let v = |a: [f32; 3]| Vec3::new(a[0], a[1], a[2]);
    let t = 50f32.to_radians().tan();
    [-3.2_f32, 3.2].map(|x| View {
        rect: Rect::new(if x < 0.0 { 0 } else { SIDE }, 0, SIDE, SIDE),
        lens: Lens::OffAxis(Tangents {
            left: -t,
            right: t,
            down: -t,
            up: t,
        }),
        forward: v(rotate(q, [0.0, 0.0, -1.0])),
        up: v(rotate(q, [0.0, 1.0, 0.0])),
        offset: v(rotate(q, [x, 0.0, 0.0])),
        cockpit: None,
    })
}

fn cockpit() -> Frame {
    Frame::looking(Vec3::new(0.0, 0.0, -1.0))
}

fn frames(eyes: &[View]) -> Frames {
    Frames {
        head: crate::vr_hud_place::head_frame(eyes).expect("eyes"),
        cockpit: cockpit(),
    }
}

/// The plane's middle, world units from the frame's eye.
fn middle(plane: &Plane) -> Vec3 {
    let (w, h) = (CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5);
    Vec3::new(
        plane.origin.x + plane.right.x * w + plane.down.x * h,
        plane.origin.y + plane.right.y * w + plane.down.y * h,
        plane.origin.z + plane.right.z * w + plane.down.z * h,
    )
}

/// Where a canvas point of `plane` falls, seen from the head: yaw right and
/// pitch up of it against the cockpit's level forward, degrees.
fn seen(plane: &Plane, at: [f32; 2]) -> [f32; 2] {
    let p = Vec3::new(
        plane.origin.x + plane.right.x * at[0] + plane.down.x * at[1],
        plane.origin.y + plane.right.y * at[0] + plane.down.y * at[1],
        plane.origin.z + plane.right.z * at[0] + plane.down.z * at[1],
    )
    .normalised();
    [
        p.x.atan2(-p.z).to_degrees(),
        p.y.clamp(-1.0, 1.0).asin().to_degrees(),
    ]
}

/// **The words and the lever**: the lock reads back from its word, steps
/// between the two, is kept by its word; the default is fixed in the
/// cockpit; the lever wins (`off` draws none) and a word that does not read
/// leaves the setting and says so.
#[test]
fn the_locks_read_step_and_keep_their_words() {
    assert_eq!(Lock::default(), Lock::Cockpit);
    for lock in Lock::ALL {
        let json = serde_json::to_string(&lock).unwrap();
        assert_eq!(json, format!("\"{}\"", lock.word()));
        assert_eq!(serde_json::from_str::<Lock>(&json).unwrap(), lock);
    }
    let (r, w) = read(None, Lock::Horizon);
    assert_eq!((r.lock, r.lever, w), (Some(Lock::Horizon), false, None));
    let (r, w) = read(Some(" Horizon "), Lock::Cockpit);
    assert_eq!((r.lock, r.lever, w), (Some(Lock::Horizon), true, None));
    let (r, _) = read(Some("off"), Lock::Cockpit);
    assert_eq!((r.lock, r.lever), (None, true));
    let (r, w) = read(Some("visor"), Lock::Cockpit);
    assert_eq!((r.lock, r.lever), (Some(Lock::Cockpit), false));
    assert!(w.unwrap().contains("not cockpit, horizon or off"));
    // A settings file from before B9 takes the default.
    let old: crate::vr_hud_place::Placement =
        serde_json::from_str(r#"{"distance_cm":1000,"size_degrees":55}"#).unwrap();
    assert_eq!(old.classic, Lock::Cockpit);
    let saved = crate::vr_hud_place::Placement {
        classic: Lock::Horizon,
        ..crate::vr_hud_place::Placement::default()
    };
    let text = serde_json::to_string(&saved).unwrap();
    assert!(text.contains("\"classic\":\"horizon\""), "{text}");
}

/// **Where each lock puts the plane** (10 m, 55 degrees): fixed in the
/// cockpit, its middle stays on the cockpit's forward however the head
/// turns or pitches; held to the horizon, it turns with the head's heading
/// (30 left: its middle 30 left) and stays level and at the eye's height
/// whatever the pitch; neither ever rolls (its top edge level).
#[test]
fn each_lock_holds_the_plane_where_it_says() {
    let distance = 1000.0;
    let degrees = 55.0;
    for (yaw, pitch) in [
        (0.0, 0.0),
        (30.0, 0.0),
        (-30.0, 0.0),
        (0.0, 20.0),
        (0.0, -20.0),
    ] {
        let looking = eyes(yaw, pitch);
        let f = frames(&looking);
        let fixed = plane(plane_frame(Lock::Cockpit, &f), distance, degrees);
        let held = plane(plane_frame(Lock::Horizon, &f), distance, degrees);
        let centre = [CANVAS.0 as f32 * 0.5, CANVAS.1 as f32 * 0.5];
        let at_fixed = seen(&fixed, centre);
        let at_held = seen(&held, centre);
        println!(
            "b9 plane: head {yaw:+.0} left {pitch:+.0} up: fixed at {:+.2} yaw {:+.2} pitch, held at {:+.2} {:+.2}",
            at_fixed[0], at_fixed[1], at_held[0], at_held[1]
        );
        assert!(
            at_fixed[0].abs() < 0.01 && at_fixed[1].abs() < 0.01,
            "{at_fixed:?}"
        );
        // The head turned `yaw` left is `-yaw` to the right.
        assert!((at_held[0] + yaw).abs() < 0.01, "{yaw}: {at_held:?}");
        assert!(at_held[1].abs() < 0.01, "{pitch}: {at_held:?}");
        for p in [&fixed, &held] {
            assert!(p.right.y.abs() < 1e-4, "the plane rolled: {:?}", p.right);
        }
        // Its width is what was asked: the canvas's ends 27.5 either side.
        let left = seen(&fixed, [0.0, centre[1]]);
        let right = seen(&fixed, [CANVAS.0 as f32, centre[1]]);
        assert!(
            (right[0] - left[0] - degrees).abs() < 0.01,
            "{left:?} {right:?}"
        );
        let _ = middle(&fixed);
    }
}

/// **The plane as a screen**: a point of the plane projects through
/// [`screen_view`] onto the canvas pixel it is drawn at, so the target's
/// edge marker lands on the plane's edge where the desktop's lands on its
/// frame's.
#[test]
fn the_plane_as_a_screen_lands_on_its_own_pixels() {
    let f = frames(&eyes(20.0, 10.0));
    for lock in Lock::ALL {
        let on = plane_frame(lock, &f);
        let p = plane(on, 1000.0, 55.0);
        let screen = screen_view(on, 55.0);
        for at in [[512.0, 384.0], [10.0, 20.0], [1000.0, 700.0]] {
            let world = Vec3::new(
                p.origin.x + p.right.x * at[0] + p.down.x * at[1],
                p.origin.y + p.right.y * at[0] + p.down.y * at[1],
                p.origin.z + p.right.z * at[0] + p.down.z * at[1],
            );
            let got = crate::vr_hud::project(&screen, world).expect("on the canvas");
            assert!(
                (got[0] - at[0]).abs() < 0.05 && (got[1] - at[1]).abs() < 0.05,
                "{lock:?} {at:?}: {got:?}"
            );
        }
    }
}

/// **Why the marks are drawn per eye** (the owner's caution, built): the two
/// eyes see a point of the plane 10 m out and a target 400 m away along the
/// same line at different offsets. A box on the plane would stand off the
/// target by half the plane's disparity in each eye, in opposite directions,
/// and the two eyes' boxes would not fuse on it; a box at the target's own
/// projection in each eye is on it in both. Printed with the disparities at
/// 100, 400 and 1,000 m.
#[test]
fn a_mark_on_the_plane_would_stand_off_its_target_in_each_eye() {
    let looking = eyes(0.0, 0.0);
    let f = frames(&looking);
    let p = plane(plane_frame(Lock::Cockpit, &f), 1000.0, 55.0);
    let point = middle(&p);
    for metres in [100.0_f32, 400.0, 1000.0] {
        let target = Vec3::new(0.0, 0.0, -metres * 100.0);
        let [l, r] = looking.map(|eye| {
            let a = crate::vr_hud::project(&eye, point).unwrap();
            let b = crate::vr_hud::project(&eye, target).unwrap();
            (a[0] - eye.rect.x as f32, b[0] - eye.rect.x as f32)
        });
        let plane_disparity = l.0 - r.0;
        let target_disparity = l.1 - r.1;
        let off = (l.0 - l.1).abs();
        println!(
            "b9 disparity: target at {metres:.0} m: the plane's {plane_disparity:.1} px between the eyes, the target's {target_disparity:.2}; a box on the plane {off:.1} px off the target in each eye ({:.2} degrees)",
            (off / eye_focal(&looking[0])).atan().to_degrees()
        );
        // 6.4 cm at 10 m through 992 pixels a radian: 6.3 pixels.
        assert!(plane_disparity > 5.0, "{plane_disparity}");
        assert!(target_disparity < plane_disparity / 5.0);
        assert!(off > 2.5, "{off}");
    }
}

/// **The marks' scale**: one plane pixel's angle in an eye, about one to one
/// on the stand-in's 100-degree eye at 55 degrees; and the flourish moved
/// into an eye keeps its rings about the target there, scaled.
#[test]
fn the_marks_are_scaled_to_the_plane_and_the_flourish_follows_the_target() {
    let eye = eyes(0.0, 0.0)[0];
    let k = eye_scale(&eye, 55.0);
    println!(
        "b9 scale: {k:.3} eye pixels a canvas pixel at 55 degrees on the stand-in (eye {:.0} px a radian, plane {:.0})",
        eye_focal(&eye),
        plane_focal(55.0)
    );
    assert!((k - 1.0).abs() < 0.05, "{k}");
    assert!(eye_scale(&eye, 40.0) < k && eye_scale(&eye, 70.0) > k);
    let ring = LockOnRing {
        centre: (530, 400),
        half: (40, 30),
        angle: 15.0,
    };
    let moved = ring_in_eye(ring, (512, 384), (3000, 1200), 2.0);
    assert_eq!(moved.centre, (3036, 1232));
    assert_eq!(moved.half, (80, 60));
    assert!((moved.angle - 15.0).abs() < f32::EPSILON);
}

/// **The plane's state leaves the marks out**: no reticle, lead, flourish
/// or shot marks; the target's screen kept only off the plane (its edge
/// marker), its panes, readout and name kept.
#[test]
fn the_plane_draws_no_marks() {
    let mut state = HudState {
        reticle: Some((10, 10)),
        lead: Some((20, 20)),
        target: Some(mercs_render::hud_original::target_state_for_test(
            mercs_render::hud::Relation::Enemy,
            TargetScreen::OnScreen {
                x: 1,
                y: 2,
                half: 3,
            },
        )),
        ..HudState::default()
    };
    state.shot_marks[0] = Some((5, 5));
    state.lock_on = mercs_render::hud::LockOn::opened((1024, 768));
    let on = TargetScreen::OnScreen {
        x: 500,
        y: 300,
        half: 4,
    };
    let off = TargetScreen::OffScreen { x: 1023, y: 300 };
    let panels = panels_of(&state, Some(on));
    assert!(panels.reticle.is_none() && panels.lead.is_none());
    assert!(panels.shot_marks.iter().all(Option::is_none));
    assert!(!panels.lock_on.running());
    assert_eq!(panels.target.as_ref().unwrap().screen, None);
    assert_eq!(
        panels.target.as_ref().unwrap().name,
        state.target.as_ref().unwrap().name
    );
    assert_eq!(
        panels_of(&state, Some(off)).target.unwrap().screen,
        Some(off)
    );
    assert_eq!(panels_of(&state, None).target.unwrap().screen, None);
}

/// **The panes' lever** (B10): on unless it says off; a word that does not
/// read is said and on stands.
#[test]
fn the_panes_lever_reads_on_and_off() {
    assert_eq!(panes_of(None), Ok(true));
    assert_eq!(panes_of(Some(" ")), Ok(true));
    assert_eq!(panes_of(Some("on")), Ok(true));
    assert_eq!(panes_of(Some("OFF")), Ok(false));
    assert_eq!(panes_of(Some("0")), Ok(false));
    assert!(panes_of(Some("sometimes")).is_err());
}
