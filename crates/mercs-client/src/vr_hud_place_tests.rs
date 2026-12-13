//! The status HUD's placement (N06): it holds its place in each eye as the
//! head turns, leans, leans past the clamp and is recentred; both eyes see
//! it at its distance; the cockpit anchor, V5's, is the control that moves;
//! and the aim keeps to the world. CPU only: the eyes are composed as the
//! frame composes them (`vr_head::compose`) from the stand-in's head.

use super::*;
use crate::views::Pose;
use crate::vr_head::{self, HeadFrames, LeanVolume};
use mercs_render::camera::direction;
use mercs_xr::session::frame_loop::{HeadPose, StandIn, TOUR, sway_at};

/// The owner's headset's eye, as the runtime recommends it.
const SIDE: u32 = 2364;

fn pose(yaw: f32, pitch: f32, roll: f32, position: [f32; 3]) -> HeadPose {
    HeadPose {
        yaw_degrees: yaw,
        pitch_degrees: pitch,
        roll_degrees: roll,
        position,
    }
}

/// The cockpit's frame, looking a little down and off the axes, as a
/// torso does.
fn cockpit() -> HeadFrames {
    HeadFrames::plain(direction(37.0, -2.0))
}

fn reference(at: HeadPose) -> Pose {
    let eyes = StandIn::eyes_at(at, 1.0);
    vr_head::reference_of(&Pose::between(&eyes[0], &eyes[1]))
}

/// Both eyes of a head at `at`, composed against `reference` as a frame
/// composes them; and the lean.
fn eyes(
    frames: &HeadFrames,
    reference: &Pose,
    at: HeadPose,
    volume: Option<&LeanVolume>,
) -> ([View; 2], vr_head::Lean) {
    let located = StandIn::eyes_at(at, 1.0);
    vr_head::compose(
        frames,
        reference,
        &located,
        volume,
        views::side_by_side(SIDE, SIDE),
    )
}

/// Canvas points sampled: the middle and two inner corners.
const SAMPLES: [[f32; 2]; 3] = [[640.0, 540.0], [160.0, 135.0], [1120.0, 945.0]];

/// Each sample's pixel in each eye (from the eye's rectangle's corner).
fn pixels(plane: &Plane, views: &[View; 2]) -> [[[f32; 2]; 3]; 2] {
    std::array::from_fn(|k| {
        let eye = &views[k];
        SAMPLES.map(|[u, v]| {
            let at = Vec3::new(
                plane.origin.x + plane.right.x * u + plane.down.x * v,
                plane.origin.y + plane.right.y * u + plane.down.y * v,
                plane.origin.z + plane.right.z * u + plane.down.z * v,
            );
            let p =
                crate::vr_hud::project(eye, at).unwrap_or_else(|| panic!("{u},{v} is in the eye"));
            [p[0] - eye.rect.x as f32, p[1] - eye.rect.y as f32]
        })
    })
}

fn farthest(a: &[[[f32; 2]; 3]; 2], b: &[[[f32; 2]; 3]; 2]) -> f32 {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]))
        .fold(0.0, f32::max)
}

/// Every check's poses: V4's tour (ahead, 45 and 90 left, down to the dash,
/// leaned forward and down, rolled, 90 right leaning left), two of N07's
/// sway, and one of everything at once.
fn poses() -> Vec<HeadPose> {
    let mut all = TOUR.to_vec();
    all.push(sway_at(1.3));
    all.push(sway_at(5.7));
    all.push(pose(-20.0, 12.0, -15.0, [0.05, 0.02, -0.03]));
    all
}

/// **The HUD holds its place in each eye** as the head turns, pitches,
/// rolls and leans: every sample within 0.05 px of where it is with the
/// head at rest, both eyes.
#[test]
fn the_head_hud_holds_its_place_in_each_eye() {
    let frames = cockpit();
    let rest = HeadPose::default();
    let reference = reference(rest);
    let placed = Resolved::default();
    let (ahead, _) = eyes(&frames, &reference, rest, None);
    let baseline = pixels(&plane(&placed, frames.world, &ahead), &ahead);
    for at in poses() {
        let (views, _) = eyes(&frames, &reference, at, None);
        let now = pixels(&plane(&placed, frames.world, &views), &views);
        let moved = farthest(&baseline, &now);
        assert!(moved < 0.05, "{at:?}: the HUD moved {moved} px in the eye");
    }
}

/// **The cockpit anchor, V5's, is the control**: at rest it is the head's
/// HUD at V5's placement to a small fraction of a pixel, and turned it
/// leaves its place, so the test above would see a HUD that does not
/// follow.
#[test]
fn the_cockpit_anchor_moves_in_the_eye_and_matches_at_rest() {
    let frames = cockpit();
    let rest = HeadPose::default();
    let reference = reference(rest);
    let head = Resolved {
        placement: Placement::default().v5(),
        ..Resolved::default()
    };
    let control = Resolved::control();
    let (ahead, _) = eyes(&frames, &reference, rest, None);
    let at_rest = farthest(
        &pixels(&plane(&head, frames.world, &ahead), &ahead),
        &pixels(&plane(&control, frames.world, &ahead), &ahead),
    );
    assert!(at_rest < 0.05, "at rest the two differ by {at_rest} px");
    let turned = pose(15.0, -10.0, 0.0, [0.0; 3]);
    let (views, _) = eyes(&frames, &reference, turned, None);
    let moved = farthest(
        &pixels(&plane(&head, frames.world, &views), &views),
        &pixels(&plane(&control, frames.world, &views), &views),
    );
    assert!(moved > 200.0, "the cockpit's HUD moved only {moved} px");
}

/// **V5's plane, exactly**, from the cockpit anchor as its lever resolves
/// it over the default setting and over a saved one of another distance
/// and width (N15): the control draws what the reviewed build drew, with
/// its own explicit 2 m and 80 degrees. A size lever set over it still
/// wins, and then it is not V5's.
#[test]
fn the_cockpit_anchor_at_the_defaults_is_v5s_canopy() {
    let frames = cockpit();
    let (views, _) = eyes(
        &frames,
        &reference(HeadPose::default()),
        pose(30.0, 0.0, 0.0, [0.0; 3]),
        None,
    );
    let v5 = Plane::canopy(frames.world);
    let bits = |p: &Plane| {
        [p.origin, p.right, p.down].map(|v| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()])
    };
    let cockpit_lever = Levers {
        anchor: Some("cockpit"),
        ..Levers::default()
    };
    for page in [
        Placement::default(),
        Placement {
            distance_cm: 150,
            size_degrees: 60,
            dash_hide: true,
            ..Placement::default()
        },
    ] {
        let (control, _) = read(cockpit_lever, page);
        assert_eq!(control.anchor, Anchor::Cockpit);
        assert_eq!(
            (
                control.placement.distance_cm,
                control.placement.size_degrees
            ),
            (200, 80)
        );
        assert_eq!(
            bits(&plane(&control, frames.world, &views)),
            bits(&v5),
            "{page:?}"
        );
    }
    assert_eq!(
        bits(&plane(&Resolved::control(), frames.world, &views)),
        bits(&v5)
    );
    let (sized, _) = read(
        Levers {
            size: Some("55"),
            ..cockpit_lever
        },
        Placement::default(),
    );
    assert_eq!(sized.placement.size_degrees, 55);
    assert_ne!(bits(&plane(&sized, frames.world, &views)), bits(&v5));
}

/// **Leaning past the cockpit's clamp** (V7's boundary): the eyes are drawn
/// where the clamp holds them, and the HUD is placed about those eyes, so it
/// holds its place; and **a recentre** moves the world, not the HUD.
#[test]
fn the_hud_holds_past_the_clamp_and_through_a_recentre() {
    let mut frames = cockpit();
    frames.model = Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    let volume = LeanVolume {
        min: [-10.0; 3],
        max: [10.0; 3],
    };
    let rest = HeadPose::default();
    let reference_at_rest = reference(rest);
    let placed = Resolved::default();
    let (ahead, _) = eyes(&frames, &reference_at_rest, rest, Some(&volume));
    let baseline = pixels(&plane(&placed, frames.world, &ahead), &ahead);
    for at in [
        pose(0.0, 0.0, 0.0, [0.3, 0.0, 0.0]),
        pose(40.0, -20.0, 10.0, [-0.25, 0.1, -0.2]),
    ] {
        let (views, lean) = eyes(&frames, &reference_at_rest, at, Some(&volume));
        assert!(
            lean.clamped > 0.1,
            "{at:?}: the clamp held {}",
            lean.clamped
        );
        let moved = farthest(
            &baseline,
            &pixels(&plane(&placed, frames.world, &views), &views),
        );
        assert!(
            moved < 0.05,
            "{at:?}: past the clamp the HUD moved {moved} px"
        );
    }
    // Recentred on a head turned 30 degrees and leaned 10 cm: the world's
    // views turn with the new reference; the HUD does not move in the eye.
    let recentred = reference(pose(30.0, 0.0, 0.0, [0.1, 0.0, 0.0]));
    let (views, _) = eyes(&frames, &recentred, rest, None);
    assert!(
        views[0].forward.dot(ahead[0].forward) < 0.9,
        "the recentre turned the world's view"
    );
    let moved = farthest(
        &baseline,
        &pixels(&plane(&placed, frames.world, &views), &views),
    );
    assert!(moved < 0.05, "a recentre moved the HUD {moved} px");
}

/// **Both eyes see the HUD at its distance**: its middle is that far ahead
/// of each eye, the eyes' separation apart across and level, and the
/// disparity in pixels is the eye's focal length times the separation over
/// the distance, at every pose and for near, default and far settings.
#[test]
fn both_eyes_see_the_hud_at_its_distance() {
    let frames = cockpit();
    let reference = reference(HeadPose::default());
    // The stand-in's field: 50 degrees each way across 2364 pixels.
    let focal = SIDE as f32 * 0.5 / 50.0_f32.to_radians().tan();
    for distance_cm in [75_u16, 200, 1000] {
        let placed = Resolved {
            placement: Placement {
                distance_cm,
                ..Placement::default()
            },
            ..Resolved::default()
        };
        let metres = f32::from(distance_cm) / 100.0;
        for at in poses() {
            let (views, _) = eyes(&frames, &reference, at, None);
            let hud = plane(&placed, frames.world, &views);
            let note = noted(&placed, &hud, &views, None);
            let [l, r] = note.eyes;
            for e in [l, r] {
                assert!(
                    (e.centre[2] - metres).abs() < 1e-3,
                    "{distance_cm} {at:?}: {:?}",
                    e.centre
                );
            }
            assert!(
                (l.centre[0] - r.centre[0] - 0.064).abs() < 1e-4,
                "{l:?} {r:?}"
            );
            assert!((l.centre[1] - r.centre[1]).abs() < 1e-4);
            let (lp, rp) = (l.pixel.unwrap(), r.pixel.unwrap());
            let expected = focal * 0.064 / metres;
            assert!(
                (rp[0] - lp[0] + expected).abs() < 0.05,
                "{distance_cm}: disparity {} against {expected}",
                lp[0] - rp[0]
            );
            assert!((lp[1] - rp[1]).abs() < 0.05);
        }
    }
}

/// **The aim keeps to the world**: a point 300 m along the cockpit's
/// forward is where a pinhole camera built apart puts it in each eye, and as
/// the head turns it moves in the eye while the HUD does not, so the HUD
/// following the head never carries the aim with it.
#[test]
fn the_aim_keeps_to_the_world_as_the_hud_follows_the_head() {
    let frames = cockpit();
    let reference = reference(HeadPose::default());
    let placed = Resolved::default();
    let forward = frames.world.forward.normalised();
    let aim = Vec3::new(
        forward.x * 30_000.0,
        forward.y * 30_000.0,
        forward.z * 30_000.0,
    );
    let focal = SIDE as f32 * 0.5 / 50.0_f32.to_radians().tan();
    let mut seen = Vec::new();
    for at in [
        HeadPose::default(),
        pose(10.0, 0.0, 0.0, [0.0; 3]),
        pose(-12.0, 8.0, 5.0, [0.05, 0.0, 0.0]),
    ] {
        let (views, _) = eyes(&frames, &reference, at, None);
        let hud = plane(&placed, frames.world, &views);
        let note = noted(&placed, &hud, &views, Some(aim));
        for (k, eye) in views.iter().enumerate() {
            let [x, y, z] = in_eye(eye, aim);
            let pinhole = [
                SIDE as f32 * 0.5 + focal * x / z,
                SIDE as f32 * 0.5 - focal * y / z,
            ];
            let drawn = note.eyes[k].aim.expect("the aim is in the eye");
            assert!(
                (drawn[0] - pinhole[0]).abs() < 0.05 && (drawn[1] - pinhole[1]).abs() < 0.05,
                "{at:?} eye {k}: {drawn:?} against {pinhole:?}"
            );
        }
        seen.push(note);
    }
    for later in &seen[1..] {
        for k in 0..2 {
            let hud = later.eyes[k].pixel.unwrap();
            let base = seen[0].eyes[k].pixel.unwrap();
            assert!((hud[0] - base[0]).hypot(hud[1] - base[1]) < 0.05);
            let aim = later.eyes[k].aim.unwrap();
            let rest = seen[0].eyes[k].aim.unwrap();
            assert!(
                (aim[0] - rest[0]).hypot(aim[1] - rest[1]) > 100.0,
                "the aim followed the head"
            );
        }
    }
}

/// **The levers and the setting**: the defaults are V5's; a lever wins and
/// is held inside the bounds, said; a word that does not read leaves the
/// setting, said; the menus step round.
#[test]
fn the_levers_read_over_the_setting_within_bounds() {
    let page = Placement {
        distance_cm: 150,
        size_degrees: 60,
        dash_hide: false,
        ..Placement::default()
    };
    let (none, warnings) = read(Levers::default(), page);
    assert_eq!((none.anchor, none.placement), (Anchor::Head, page));
    assert!(warnings.is_empty() && !none.distance_lever && !none.size_lever);
    let (set, warnings) = read(
        Levers {
            anchor: Some("cockpit"),
            distance: Some("3.5"),
            size: Some("45"),
            dash: Some("hide"),
            layout: None,
            compass: Some("21"),
            centre: None,
        },
        page,
    );
    assert_eq!(set.anchor, Anchor::Cockpit);
    assert_eq!(
        set.placement,
        Placement {
            distance_cm: 350,
            size_degrees: 45,
            dash_hide: true,
            compass_pitch: 21,
            ..Placement::default()
        }
    );
    assert!(warnings.is_empty() && set.distance_lever && set.size_lever && set.dash_lever);
    assert!(set.compass_lever);
    let (held, warnings) = read(
        Levers {
            distance: Some("0.1"),
            size: Some("170"),
            ..Levers::default()
        },
        page,
    );
    assert_eq!(
        held.placement,
        Placement {
            distance_cm: DISTANCE_BOUNDS_CM.0,
            size_degrees: SIZE_BOUNDS_DEGREES.1,
            dash_hide: false,
            ..Placement::default()
        }
    );
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let (bad, warnings) = read(
        Levers {
            anchor: Some("helmet"),
            distance: Some("far"),
            size: Some(""),
            dash: Some("sometimes"),
            layout: None,
            compass: Some("high"),
            centre: None,
        },
        page,
    );
    assert_eq!((bad.anchor, bad.placement), (Anchor::Head, page));
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    // **The compass's height** (B6): held inside its bounds and said.
    let (held, warnings) = read(
        Levers {
            compass: Some("45"),
            ..Levers::default()
        },
        page,
    );
    assert_eq!(held.placement.compass_pitch, COMPASS_PITCH_BOUNDS.1);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    // The dash lever's words: hide and on hide, keep and off keep, over a
    // saved setting either way.
    for (word, hide) in [
        ("hide", true),
        ("ON", true),
        ("keep", false),
        ("off", false),
    ] {
        for saved in [false, true] {
            let (r, w) = read(
                Levers {
                    dash: Some(word),
                    ..Levers::default()
                },
                Placement {
                    dash_hide: saved,
                    ..page
                },
            );
            assert!(w.is_empty() && r.dash_lever, "{word}");
            assert_eq!(r.placement.dash_hide, hide, "{word} over {saved}");
        }
    }
    // A saved setting out of bounds (a hand-edited file) is held too.
    let (file, _) = read(
        Levers::default(),
        Placement {
            distance_cm: 5000,
            size_degrees: 5,
            dash_hide: false,
            ..Placement::default()
        },
    );
    assert_eq!(
        file.placement,
        Placement {
            distance_cm: DISTANCE_BOUNDS_CM.1,
            size_degrees: SIZE_BOUNDS_DEGREES.0,
            dash_hide: false,
            ..Placement::default()
        }
    );
    // **The default** (N15, the owner's Q14 of 2026-10-12, and B5's Q15):
    // 10 m, 55 degrees, hidden on a glance, the layout fixed in the cockpit
    // (B9, his Q5 of stage 4), Classic's plane fixed in the cockpit (B9, his
    // Q4), stamped; the cockpit anchor keeps V5's 2 m.
    assert_eq!(
        Placement::default(),
        Placement {
            distance_cm: 1000,
            size_degrees: 55,
            dash_hide: true,
            layout: super::layout::Layout::Cockpit,
            stamp: STAMP,
            compass_pitch: DEFAULT_COMPASS_PITCH,
            classic: super::classic::Lock::Cockpit,
            centre_drop: None,
        }
    );
    assert!(COMPASS_PITCHES.contains(&DEFAULT_COMPASS_PITCH));
    // A file from before B6 takes the default height.
    let old: Placement = serde_json::from_str(r#"{"distance_cm":1000,"size_degrees":55}"#).unwrap();
    assert_eq!(old.compass_pitch, DEFAULT_COMPASS_PITCH);
    assert!(DISTANCES_CM.contains(&DEFAULT_DISTANCE_CM));
    assert_eq!(DEFAULT_DISTANCE_CM, DISTANCE_BOUNDS_CM.1);
    assert_eq!(
        Placement::default().v5().distance(),
        crate::vr_hud::HUD_DISTANCE
    );
    assert!(SIZES_DEGREES.contains(&DEFAULT_SIZE_DEGREES));
}

/// **The setting is kept in `graphics.json`**: it round-trips, a file from
/// before it takes the default (10 m, 55 degrees, kept), a file naming
/// one field takes the others' defaults, and a file written by N06's build
/// keeps the width it names.
#[test]
fn the_setting_round_trips_in_the_graphics_file() {
    use crate::graphics_settings::Graphics;
    let graphics = Graphics {
        vr_hud: Placement {
            distance_cm: 300,
            size_degrees: 50,
            dash_hide: true,
            ..Placement::default()
        },
        ..Graphics::default()
    };
    let text = serde_json::to_string(&graphics).unwrap();
    assert!(
        text.contains(&format!(
            "\"vr_hud\":{{\"distance_cm\":300,\"size_degrees\":50,\"dash_hide\":true,\"layout\":\"cockpit\",\"stamp\":{STAMP},\"compass_pitch\":{DEFAULT_COMPASS_PITCH},\"classic\":\"cockpit\",\"centre_drop\":null}}"
        )),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<Graphics>(&text).unwrap(), graphics);
    let before: Graphics = serde_json::from_str(r#"{"version":2}"#).unwrap();
    assert_eq!(before.vr_hud, Placement::default());
    assert_eq!(before.vr_hud.size_degrees, 55);
    // A file naming some fields takes the others' defaults, and no stamp:
    // it was written before it.
    let one: Graphics = serde_json::from_str(r#"{"vr_hud":{"size_degrees":60}}"#).unwrap();
    assert_eq!(
        one.vr_hud,
        Placement {
            distance_cm: 1000,
            size_degrees: 60,
            stamp: 0,
            ..Placement::default()
        }
    );
    let n06: Graphics =
        serde_json::from_str(r#"{"vr_hud":{"distance_cm":200,"size_degrees":80}}"#).unwrap();
    assert_eq!(
        n06.vr_hud,
        Placement {
            distance_cm: 200,
            size_degrees: 80,
            stamp: 0,
            ..Placement::default()
        }
    );
    // **Settled** (B5, Q51): N06's untouched pair moves once to the
    // defaults and is stamped; stamped, it stays.
    let (moved, did) = n06.vr_hud.settled();
    assert!(did);
    assert_eq!(
        moved,
        Placement {
            distance_cm: DEFAULT_DISTANCE_CM,
            size_degrees: DEFAULT_SIZE_DEGREES,
            ..n06.vr_hud
        }
        .stamped()
    );
    assert_eq!(moved.settled(), (moved, false));
    let chosen = Placement {
        distance_cm: 200,
        size_degrees: 80,
        ..moved
    };
    assert_eq!(chosen.settled(), (chosen, false));
    for (d, s) in [(200, 55), (1000, 80), (150, 60)] {
        let other = Placement {
            distance_cm: d,
            size_degrees: s,
            stamp: 0,
            ..Placement::default()
        };
        assert_eq!(other.settled(), (other.stamped(), false), "{d} {s}");
    }
    // **B6's untouched compass height** (B7, the owner's Q6): a file B6's
    // build stamped (1) naming its default 18 moves once to 20, its 2 m and
    // 80 degrees (chosen after B5's stamp) kept; any other height stays and
    // nothing is written; stamped since, 18 is a choice and stays.
    assert_eq!(DEFAULT_COMPASS_PITCH, 20);
    let b6 = Placement {
        distance_cm: 200,
        size_degrees: 80,
        compass_pitch: B6_COMPASS_PITCH,
        stamp: V5_STAMP,
        ..Placement::default()
    };
    let (moved, did) = b6.settled();
    assert!(did);
    assert_eq!(
        moved,
        Placement {
            compass_pitch: 20,
            ..b6
        }
        .stamped()
    );
    assert!(
        moved
            .moved_words(b6)
            .contains("18 degrees, to the owner's 20")
    );
    assert!(!moved.moved_words(b6).contains("V5"));
    for height in [12, 16, 22, 24] {
        let chosen = Placement {
            compass_pitch: height,
            ..b6
        };
        assert_eq!(chosen.settled(), (chosen.stamped(), false), "{height}");
    }
    let kept = Placement {
        compass_pitch: B6_COMPASS_PITCH,
        ..Placement::default()
    };
    assert_eq!(kept.settled(), (kept, false));
}

/// **The head's pitch below the cockpit's level** reads from the eyes as
/// they are drawn, against the cockpit's own axes, whatever way the cockpit
/// itself faces: level ahead is 0, V4's look down at the dash is 35, and a
/// look up is negative; turned, the pitch is the same.
#[test]
fn the_head_pitch_reads_against_the_cockpit() {
    for frames in [cockpit(), HeadFrames::plain(direction(-120.0, 8.0))] {
        let reference = reference(HeadPose::default());
        for (yaw, pitch) in [
            (0.0, 0.0),
            (0.0, -35.0),
            (0.0, 12.0),
            (40.0, -22.0),
            (-70.0, -18.0),
        ] {
            let (views, _) = eyes(&frames, &reference, pose(yaw, pitch, 0.0, [0.0; 3]), None);
            let down = pitch_down_degrees(frames.world, &views).expect("eyes");
            assert!((down + pitch).abs() < 0.05, "{yaw},{pitch}: read {down}");
        }
    }
    assert_eq!(pitch_down_degrees(cockpit().world, &[]), None);
}

/// The shown share of one frame's glance after another, at `rate` frames a
/// second, over `pitches`.
fn sweep(enabled: bool, rate: f32, pitches: &[f32]) -> Vec<(f32, Glance)> {
    let mut glance = Glance::default();
    pitches
        .iter()
        .map(|p| {
            glance = glance.step(Some(*p), 1.0 / rate, enabled);
            (*p, glance)
        })
        .collect()
}

/// A slow nod: level, down to 35 degrees and back over `seconds`.
fn nod(rate: f32, seconds: f32) -> Vec<f32> {
    let n = (rate * seconds) as usize;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            35.0 * (0.5 - 0.5 * (std::f32::consts::TAU * t).cos())
        })
        .collect()
}

/// **The glance hides the HUD with hysteresis and never pops** (N15): on a
/// slow nod to the dash and back at 90 Hz the HUD fades fully out below 20
/// degrees and fully back in above 14; no frame changes its share by more
/// than a 0.25 s smoothstep allows; it starts hiding only past 20 and
/// starts showing only above 14. Held at 17, it stays as it was. Off, the
/// share is exactly 1 on every frame, so the HUD's instances are left as
/// they were.
#[test]
fn the_glance_hides_with_hysteresis_and_never_pops() {
    let rate = 90.0;
    let on = sweep(true, rate, &nod(rate, 6.0));
    assert!(on.iter().any(|(_, g)| g.shown() == 0.0), "fully hidden");
    assert_eq!(on.last().unwrap().1.shown(), 1.0, "fully back");
    // The largest per-frame change a 0.25 s smoothstep allows: 1.5 times
    // the linear step.
    let bound = 1.5 * (1.0 / rate) / GLANCE_FADE_SECONDS + 1e-4;
    for pair in on.windows(2) {
        let ((p, a), (q, b)) = (pair[0], pair[1]);
        assert!(
            (b.shown() - a.shown()).abs() <= bound,
            "{p} to {q}: {} to {}",
            a.shown(),
            b.shown()
        );
        if b.hidden && !a.hidden {
            assert!(q > GLANCE_HIDE_BELOW_DEGREES, "started hiding at {q}");
        }
        if a.hidden && !b.hidden {
            assert!(q <= GLANCE_SHOW_ABOVE_DEGREES, "started showing at {q}");
        }
    }
    // The band between the two: held, either way.
    for start in [false, true] {
        let mut g = Glance {
            hidden: start,
            weight: if start { 1.0 } else { 0.0 },
        };
        for _ in 0..200 {
            g = g.step(Some(17.0), 1.0 / rate, true);
        }
        assert_eq!(g.hidden, start, "held at 17 from {start}");
    }
    // A stall of a second takes one bounded step, not the whole fade.
    let stalled = Glance::default().step(Some(30.0), 1.0, true);
    assert!(
        stalled.shown() > 0.5,
        "a stall popped it: {}",
        stalled.shown()
    );
    // Off: always shown, exactly.
    let off = sweep(false, rate, &nod(rate, 6.0));
    assert!(off.iter().all(|(_, g)| g.shown() == 1.0 && !g.hidden));
    // Switched off while hidden, it fades back in rather than popping.
    let hidden = Glance {
        hidden: true,
        weight: 1.0,
    };
    let next = hidden.step(Some(30.0), 1.0 / rate, false);
    assert!(next.shown() < 0.1 && !next.hidden);
}

/// **Fading the HUD's instances**: a share of 1 leaves every instance bit
/// for bit, 0 leaves none, and between them each alpha is scaled and an
/// instance that no longer shows is dropped.
#[test]
fn the_hud_fades_by_its_instances_alpha() {
    use crate::instrument::Instance;
    let make = |alpha: u8| Instance {
        quad: [0.0, 0.0, 10.0, 10.0],
        p: [0.0; 8],
        kind: 1,
        colour: [10, 200, 30, alpha],
        panel: 0,
    };
    let all = vec![make(255), make(128), make(1)];
    let mut kept = all.clone();
    fade_instances(&mut kept, 1.0);
    assert_eq!(
        crate::instrument::pack(&kept),
        crate::instrument::pack(&all)
    );
    let mut quarter = all.clone();
    fade_instances(&mut quarter, 0.25);
    assert_eq!(
        quarter.iter().map(|i| i.colour[3]).collect::<Vec<_>>(),
        vec![64, 32]
    );
    assert!(quarter.iter().all(|i| i.colour[..3] == [10, 200, 30]));
    let mut none = all;
    fade_instances(&mut none, 0.0);
    assert!(none.is_empty());
}

/// **Every layout saved before B9 moves once to the one fixed in the
/// cockpit** (B9, the owner's Q5 of stage 4: "Pilot (fixed in the cockpit)
/// can be the default option", and of his own file: "yes, the saved layout
/// can be fixed up to correctly set the cockpit default"): a file stamped
/// before [`CHOICE_STAMP`] naming any other layout (his own, `horizon` at
/// stamp 3; B8's single plane among them, which B8 moved to the pilot's) is
/// moved to `cockpit`, stamped and written, and the log says so; one naming
/// `cockpit` already is stamped and not written; stamped since, any layout
/// chosen is kept.
#[test]
fn a_saved_layout_moves_once_to_the_cockpit() {
    use super::layout::Layout;
    assert_eq!(STAMP, CHOICE_STAMP);
    assert_eq!(Layout::default(), Layout::Cockpit);
    // The owner's file as it stands (graphics.json, 2026-10-17 23:45).
    let owner: crate::graphics_settings::Graphics = serde_json::from_str(
        r#"{"version":2,"vr_hud":{"distance_cm":1000,"size_degrees":55,"dash_hide":true,"layout":"horizon","stamp":3,"compass_pitch":20}}"#,
    )
    .unwrap();
    let (moved, did) = owner.vr_hud.settled();
    assert!(did);
    assert_eq!(
        moved,
        Placement {
            layout: Layout::Cockpit,
            ..owner.vr_hud
        }
        .stamped()
    );
    let said = moved.moved_words(owner.vr_hud);
    assert!(
        said.contains("horizon") && said.contains("cockpit"),
        "{said}"
    );
    assert!(!said.contains("V5") && !said.contains("compass"), "{said}");
    assert_eq!(moved.settled(), (moved, false));
    // Every other layout saved before the stamp moves too, whatever stamp.
    for stamp in [0, V5_STAMP, COMPASS_STAMP, LAYOUT_STAMP] {
        for layout in [
            Layout::Pilot,
            Layout::Helmet,
            Layout::Horizon,
            Layout::Single,
        ] {
            let saved = Placement {
                layout,
                stamp,
                ..Placement::default()
            };
            let (now, did) = saved.settled();
            assert!(did, "{layout:?} at {stamp}");
            assert_eq!(now.layout, Layout::Cockpit, "{layout:?} at {stamp}");
        }
        let already = Placement {
            layout: Layout::Cockpit,
            stamp,
            ..Placement::default()
        };
        assert_eq!(already.settled(), (already.stamped(), false), "{stamp}");
    }
    // Chosen since the stamp: kept.
    for layout in Layout::ALL {
        let chosen = Placement {
            layout,
            ..Placement::default()
        };
        assert_eq!(chosen.settled(), (chosen, false), "{layout:?}");
    }
    // An unstamped file naming V5's pair and the single plane moves both.
    let n06 = Placement {
        distance_cm: V5_DISTANCE_CM,
        size_degrees: V5_SIZE_DEGREES,
        layout: Layout::Single,
        stamp: 0,
        ..Placement::default()
    };
    let (both, did) = n06.settled();
    assert!(did);
    assert_eq!(
        (both.distance_cm, both.size_degrees, both.layout),
        (DEFAULT_DISTANCE_CM, DEFAULT_SIZE_DEGREES, Layout::Cockpit)
    );
}

/// **The centre's height** (round nine): a file from before it takes the
/// eyes' middle; the lever reads `lens`, `axis` or whole degrees, held
/// inside its bounds and said, a word it does not know said and the
/// setting kept; the menus step from the eyes' middle through each drop
/// and back; and on a symmetric eye the eyes' middle is the axis.
#[test]
fn the_centres_height_reads_steps_and_keeps() {
    let old: Placement = serde_json::from_str(r#"{"distance_cm":1000,"size_degrees":55}"#).unwrap();
    assert_eq!(old.centre_drop, None);
    let kept: Placement = serde_json::from_str(r#"{"centre_drop":7}"#).unwrap();
    assert_eq!(kept.centre_drop, Some(7));
    let page = Placement {
        centre_drop: Some(9),
        ..Placement::default()
    };
    let lever = |word: &'static str| {
        read(
            Levers {
                centre: Some(word),
                ..Levers::default()
            },
            page,
        )
    };
    let (none, warnings) = read(Levers::default(), page);
    assert!(warnings.is_empty() && !none.centre_lever);
    assert_eq!(none.placement.centre_drop, Some(9));
    for (word, drop, said) in [
        ("lens", None, 0),
        (" Axis ", Some(0), 0),
        ("6", Some(6), 0),
        ("6.6", Some(7), 0),
        ("45", Some(CENTRE_DROP_BOUNDS.1), 1),
        ("-3", Some(CENTRE_DROP_BOUNDS.0), 1),
    ] {
        let (set, warnings) = lever(word);
        assert!(set.centre_lever, "{word}");
        assert_eq!(set.placement.centre_drop, drop, "{word}");
        assert_eq!(warnings.len(), said, "{word}: {warnings:?}");
    }
    let (bad, warnings) = lever("low");
    assert!(!bad.centre_lever && warnings.len() == 1, "{warnings:?}");
    assert_eq!(bad.placement.centre_drop, Some(9));
    // The rows offer the eyes' middle first, then each drop in turn.
    assert_eq!(CENTRE_DROPS[0], Placement::default().centre_drop);
    assert_eq!(
        Placement {
            centre_drop: Some(200),
            ..Placement::default()
        }
        .bounded()
        .centre_drop,
        Some(CENTRE_DROP_BOUNDS.1)
    );
    let at = pose(0.0, 0.0, 0.0, [0.0; 3]);
    let (views, _) = eyes(&cockpit(), &reference(at), at, None);
    assert_eq!(lens_middle_degrees(&views), Some(0.0));
    assert_eq!(lens_middle_degrees(&[]), None);
    assert_eq!(centre_drop_degrees(Placement::default(), &views), 0.0);
    assert_eq!(centre_drop_degrees(kept, &views), 7.0);
}
