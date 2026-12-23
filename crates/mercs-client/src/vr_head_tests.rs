// **The head at rest, a reference worth having, and the recentre on
// unpausing** (ADR 0333): included by `vr_head::tests`.

/// The cockpit's own frames, level and facing along the package's `+Z`.
fn level_frames() -> HeadFrames {
    HeadFrames {
        model: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        ..HeadFrames::plain(Vec3::new(0.0, 0.0, 1.0))
    }
}

type Triangles = Vec<[[f32; 3]; 3]>;

/// Every remade cockpit package: its chassis, its faces and its room.
fn cockpits() -> Vec<(String, Triangles, LeanVolume)> {
    let mut chassis: Vec<_> = std::fs::read_dir(crate::remake::root())
        .expect("the remakes")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|dir| dir.join("cockpit.glb").exists())
        .collect();
    chassis.sort();
    chassis
        .iter()
        .map(|dir| {
            let interior = crate::remake_cockpit::load(dir)
                .expect("it validates")
                .expect("it has one");
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let faces = triangles_of(&interior)
                .into_iter()
                .filter(is_a_face)
                .collect();
            (name, faces, LeanVolume::of_interior(&interior))
        })
        .collect()
}

/// `at` in the cockpit's axes (left, up, ahead, units) as a head's place in
/// the seated space, metres.
fn seated(at: [f32; 3]) -> [f32; 3] {
    [-at[0] / UNITS, at[1] / UNITS, -at[2] / UNITS]
}

fn lean_at(volume: &LeanVolume, eyes: &[EyeView; EYES]) -> ([View; EYES], Lean) {
    compose(&level_frames(), &at_rest(), eyes, Some(volume), RECTS)
}

/// **A head at rest and ordinary seated movement sees clear, and the view
/// follows it, in every cockpit package**: 10 cm to each side, up, down and
/// back and 15 ahead, and all of them together, held back only where a face
/// stands in the way; the eyes at rest never moved however the head turns;
/// and however far it leans, turned any way, no eye sees inside a wall.
#[test]
fn ordinary_movement_is_clear_in_every_cockpit() {
    let cockpits = cockpits();
    assert!(cockpits.len() >= 18, "{}", cockpits.len());
    for (name, faces, volume) in &cockpits {
        println!("vr_head: {name}: the faces stand {volume:?}");
        let mut most_held = 0.0_f32;
        for k in 0..27 {
            let way: [i32; 3] = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
            let at: [f32; 3] = std::array::from_fn(|i| match way[i] {
                -1 => ORDINARY.min[i],
                0 => 0.0,
                _ => ORDINARY.max[i],
            });
            let (_, lean) = lean_at(volume, &pose(0.0, 0.0, 0.0, seated(at)));
            assert_eq!(lean.excess, 0.0, "{name}: dark at {at:?}");
            most_held = most_held.max(lean.clamped);
            if lean.clamped > 1e-4 {
                let low: [f32; 3] = std::array::from_fn(|i| at[i].min(0.0) - BODY.0[i]);
                let high: [f32; 3] = std::array::from_fn(|i| at[i].max(0.0) + BODY.1[i]);
                let centre: [f32; 3] = std::array::from_fn(|i| 0.5 * (low[i] + high[i]));
                let half: [f32; 3] = std::array::from_fn(|i| 0.5 * (high[i] - low[i]));
                assert!(
                    faces.iter().any(|t| triangle_meets_box(centre, half, t)),
                    "{name}: held back {} m at {at:?} with no face there",
                    lean.clamped
                );
            }
            // Far past it, turned three ways.
            let far = way.map(|w| w as f32 * 60.0);
            for (yaw, pitch) in [(0.0, 0.0), (75.0, -30.0), (-140.0, 20.0)] {
                let (views, _) = lean_at(volume, &pose(yaw, pitch, 0.0, seated(far)));
                for view in &views {
                    assert!(
                        !sees_inside(view, &level_frames().model.unwrap(), faces),
                        "{name}: an eye sees inside a wall, leaning {far:?} at {yaw}"
                    );
                }
            }
        }
        println!("vr_head: {name}: ordinary movement held back {most_held:.3} m at most");
        for yaw in [0.0, 45.0, 90.0, 180.0, -90.0] {
            for pitch in [-60.0, 0.0, 40.0] {
                let (_, lean) = lean_at(volume, &pose(yaw, pitch, 15.0, [0.0; 3]));
                assert!(lean.clamped < 1e-6, "{name}: moved at rest, {yaw} {pitch}");
                assert_eq!(lean.excess, 0.0);
            }
        }
    }
}

/// **The report**: a head over its reference in the Commando saw the view go
/// dark, by half at 5 cm and black at 10. The room was measured against 266
/// triangles of no width, 10 cm behind the eye.
#[test]
fn a_head_at_rest_in_the_commando_sees_clear() {
    let interior = crate::remake_cockpit::load(&crate::remake::root().join("commando"))
        .expect("it validates")
        .expect("it has one");
    let volume = LeanVolume::of_interior(&interior);
    for (name, eyes) in [
        ("at rest", pose(0.0, 0.0, 0.0, [0.0; 3])),
        ("8 cm up", pose(0.0, 0.0, 0.0, [0.0, 0.08, 0.0])),
        ("10 cm up", pose(0.0, 0.0, 0.0, [0.0, 0.10, 0.0])),
        ("looking down", pose(0.0, -40.0, 0.0, [0.0, -0.04, -0.06])),
    ] {
        let (_, lean) = lean_at(&volume, &eyes);
        println!(
            "vr_head: the Commando, {name}: {:.3} m past a face, held back {:.3} m",
            lean.excess, lean.clamped
        );
        assert_eq!(crate::vr_comfort::fade(lean.excess), 0.0, "{name}");
        assert!(lean.clamped < 1e-4, "{name}: the view follows");
    }
    // Well past the canopy it still goes black.
    let (_, out) = lean_at(&volume, &pose(0.0, 0.0, 0.0, [0.0, 0.45, 0.0]));
    assert_eq!(crate::vr_comfort::fade(out.excess), 1.0, "{out:?}");
}

/// **The view darkens past a face, not before it**: a wall 20 cm ahead. The
/// view is held where the near rectangle meets it, and is clear until the
/// head's own eyes are at it; half dark 5 cm on. A wall 12 cm over the eye
/// holds the view inside ordinary movement and darkens nothing there. A face
/// at the eye leaves the view at the eye.
#[test]
fn the_view_darkens_past_a_face_not_before_it() {
    let wall = |axis: usize, at: f32| -> [[[f32; 3]; 3]; 2] {
        let point = |u: f32, v: f32| {
            let mut p = [0.0; 3];
            p[axis] = at;
            p[(axis + 1) % 3] = u;
            p[(axis + 2) % 3] = v;
            p
        };
        let c = [
            point(-200.0, -200.0),
            point(200.0, -200.0),
            point(200.0, 200.0),
            point(-200.0, 200.0),
        ];
        [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
    };
    let ahead = LeanVolume::measure(&wall(2, 20.0), HEAD_CLEARANCE, LEAN_REACH);
    let at = |z: f32| lean_at(&ahead, &pose(0.0, 0.0, 0.0, [0.0, 0.0, -z])).1;
    assert!(at(0.17).clamped < 1e-6, "{:?}", at(0.17));
    assert!(at(0.19).clamped > 0.0);
    assert_eq!(at(0.19).excess, 0.0, "the eye is not at the wall yet");
    let past = at(0.25).excess;
    assert!((0.05..=0.055).contains(&past), "{past}");
    assert!((0.5..0.6).contains(&crate::vr_comfort::fade(past)));
    let low = LeanVolume::measure(&wall(1, 12.0), HEAD_CLEARANCE, LEAN_REACH);
    let (views, lean) = lean_at(&low, &pose(0.0, 0.0, 0.0, [0.0, 0.10, 0.0]));
    assert!(lean.clamped > 0.0 && lean.excess == 0.0, "{lean:?}");
    let model = level_frames().model.unwrap();
    assert!(!sees_inside(&views[0], &model, &wall(1, 12.0)));
    // The control: the head's own place would have been cut.
    let (free, _) = compose(
        &level_frames(),
        &at_rest(),
        &pose(0.0, 0.0, 0.0, [0.0, 0.10, 0.0]),
        None,
        RECTS,
    );
    assert!(sees_inside(&free[0], &model, &wall(1, 12.0)));
    let through = LeanVolume::measure(&wall(1, 0.0), HEAD_CLEARANCE, LEAN_REACH);
    let (_, lean) = lean_at(&through, &pose(0.0, 0.0, 0.0, [0.05, 0.05, -0.05]));
    assert_eq!(lean.head, [0.0; 3], "{through:?}");
}

/// **A triangle of no width is not a face**, and one a millimetre wide is.
#[test]
fn a_triangle_of_no_width_is_not_a_face() {
    let sliver = |width: f32| [[0.0, 10.2, -10.0], [width, 15.0, -10.0], [0.0, 16.4, -10.0]];
    let room = |t: [[f32; 3]; 3]| LeanVolume::measure(&[t], HEAD_CLEARANCE, LEAN_REACH);
    assert_eq!(room(sliver(0.0)).max[1], LEAN_REACH);
    assert!(room(sliver(0.1)).max[1] < 10.6, "{:?}", room(sliver(0.1)));
}

/// **A reference taken bent down is the upright head's**: the head pitched 40
/// degrees about its neck to find a key, then upright, stands where it was
/// recentred, not above and behind it.
#[test]
fn a_reference_taken_bent_down_is_the_upright_heads() {
    // The eyes of a head turned down about its neck.
    let bent = pose(0.0, -40.0, 0.0, [0.0, -0.069, -0.029]);
    let reference = reference_of(&Pose::between(&bent[0], &bent[1]));
    println!("vr_head: the reference of a bent head {reference:?}");
    for axis in reference.position {
        assert!(axis.abs() < 0.002, "{reference:?}");
    }
    // A level head's is its own.
    let level = pose(20.0, 0.0, 0.0, [0.1, 1.1, -0.2]);
    let reference = reference_of(&Pose::between(&level[0], &level[1]));
    for (got, want) in reference.position.iter().zip([0.1, 1.1, -0.2]) {
        assert!((got - want).abs() < 1e-5, "{reference:?}");
    }
}

const MS: i64 = 1_000_000;

fn head() -> Head {
    let _ = take_recentre_request();
    Head::new(Settings::read(None, None, None, None, None))
}

/// One located frame `ms` in, tracked or not.
fn see(head: &mut Head, ms: i64, eyes: &[EyeView; EYES], tracked: bool) -> Option<Recentre> {
    head.located(
        eyes,
        false,
        false,
        Sight {
            nanos: ms * MS,
            tracked: Some(tracked),
        },
    )
}

/// **The first reference waits for a head that has settled**: taken at once
/// to draw against, and again once the headset is on, tracked and still for
/// half a second; and after five seconds whatever the head does.
#[test]
fn the_first_reference_is_the_settled_heads() {
    let mut first = head();
    let going_on = pose(20.0, -50.0, 10.0, [0.1, -0.3, 0.2]);
    assert_eq!(
        see(&mut first, 0, &going_on, false),
        Some(Recentre::FirstPose)
    );
    // Untracked and still, then moving: not settled.
    for ms in (10..1000).step_by(10) {
        assert_eq!(see(&mut first, ms, &going_on, false), None);
    }
    for k in 0..50 {
        let moving = pose(0.0, 0.0, 0.0, [0.0, -0.3 + 0.006 * k as f32, 0.0]);
        assert_eq!(
            see(&mut first, 1000 + 10 * i64::from(k), &moving, true),
            None
        );
    }
    let upright = pose(0.0, 0.0, 0.0, [0.0; 3]);
    let taken = (1500..3000)
        .step_by(10)
        .find(|ms| see(&mut first, *ms, &upright, true).is_some())
        .expect("it settles");
    assert!((1900..=2100).contains(&taken), "{taken} ms");
    let place = first.reference().unwrap().position;
    assert!(place.iter().all(|c| c.abs() < 1e-5), "{place:?}");
    assert_eq!(first.recentres, [2, 0, 0, 0, 0, 0]);
    assert_eq!(see(&mut first, 9000, &going_on, true), None, "once");
    // The limit: a head that never keeps still.
    let mut restless = head();
    let ended = (0..8000)
        .step_by(10)
        .filter(|ms| {
            let x = 0.2 * f32::from(i16::try_from(ms / 10 % 2).unwrap());
            see(
                &mut restless,
                *ms,
                &pose(0.0, 0.0, 0.0, [x, 0.0, 0.0]),
                true,
            )
            .is_some()
        })
        .last();
    assert_eq!(ended, Some(5000));
}

/// **Unpausing recentres**: a head that moved 15 cm while the menu was up
/// stands at its reference on the first frame after it; turned a little, its
/// heading is ahead; looking far aside, the cockpit does not turn. Off, it
/// is left alone.
#[test]
fn unpausing_recentres_the_head() {
    let at = [0.10, 0.09, 0.07];
    for (yaw, ahead) in [(20.0, 20.0), (-44.0, -44.0), (70.0, 0.0), (-120.0, 0.0)] {
        let mut head = head();
        head.reference = Some(at_rest());
        request_recentre(Recentre::Resume);
        let moved = pose(yaw, 0.0, 0.0, at);
        assert_eq!(see(&mut head, 10, &moved, true), Some(Recentre::Resume));
        let reference = *head.reference().unwrap();
        let faces = heading_of(reference.orientation).to_degrees();
        assert!((faces - ahead).abs() < 1e-3, "{yaw}: {faces}");
        // Facing its reference's way, upright, the head is at it.
        let neck = |yaw: f32| {
            let q = quaternion_yaw_pitch(yaw.to_radians(), 0.0);
            rotate(q, NECK_TO_EYES)
        };
        let (from, to) = (neck(yaw), neck(ahead));
        let rest = std::array::from_fn(|i| at[i] - from[i] + to[i]);
        head.views(&level_frames(), &pose(ahead, 0.0, 0.0, rest), None, RECTS);
        assert!(
            head.lean.head.iter().all(|c| c.abs() < 1e-5),
            "{yaw}: {:?}",
            head.lean
        );
        assert_eq!(head.recentres, [0, 0, 0, 0, 1, 0]);
    }
    let mut off = head();
    off.settings.on_resume = false;
    off.reference = Some(at_rest());
    request_recentre(Recentre::Resume);
    let moved = pose(20.0, 0.0, 0.0, at);
    assert_eq!(see(&mut off, 10, &moved, true), None);
    request_recentre(Recentre::Key);
    assert_eq!(see(&mut off, 20, &moved, true), Some(Recentre::Key));
}

/// **The headset put back on recentres once it has settled**; a key's
/// recentre takes the first tracked pose, or the one there is after a second.
#[test]
fn a_headset_put_back_on_recentres_when_it_settles() {
    let mut head = head();
    head.reference = Some(at_rest());
    let on = pose(5.0, 0.0, 0.0, [0.0, 0.12, 0.05]);
    let put_on = |head: &mut Head, ms: i64, told: bool| {
        head.located(
            &on,
            false,
            told,
            Sight {
                nanos: ms * MS,
                tracked: Some(true),
            },
        )
    };
    assert_eq!(put_on(&mut head, 0, true), None);
    assert_eq!(put_on(&mut head, 490, false), None);
    assert_eq!(put_on(&mut head, 500, false), Some(Recentre::PutOn));
    assert_eq!(put_on(&mut head, 1500, false), None);
    request_recentre(Recentre::Key);
    assert_eq!(see(&mut head, 2000, &on, false), None);
    assert_eq!(see(&mut head, 2010, &on, true), Some(Recentre::Key));
    request_recentre(Recentre::Key);
    assert_eq!(see(&mut head, 3000, &on, false), None);
    assert_eq!(see(&mut head, 4000, &on, false), Some(Recentre::Key));
}

/// **The log answers the question by itself**: the first time the view is
/// half dark in a flight, which side, how far, and the reference's age.
#[test]
fn a_dark_view_is_said_once_a_flight() {
    let mut head = head();
    let rest = pose(0.0, 0.0, 0.0, [0.0; 3]);
    see(&mut head, 0, &rest, true);
    see(&mut head, 600, &rest, true);
    let volume = LeanVolume {
        min: [-20.0; 3],
        max: [20.0, 12.0, 20.0],
    };
    let high = pose(0.0, 0.0, 0.0, [0.0, 0.18, 0.0]);
    see(&mut head, 42_600, &high, true);
    head.views(&level_frames(), &high, Some(&volume), RECTS);
    let fade = crate::vr_comfort::fade(head.lean.excess);
    let line = head.say_dark(fade).expect("half dark");
    println!("{line}");
    assert!(
        line.contains("18.0 cm up of where it was recentred"),
        "{line}"
    );
    assert!(line.contains("an eye 6.0 cm past"), "{line}");
    assert!(
        line.contains("recentred 42 s ago at the session's first pose"),
        "{line}"
    );
    assert_eq!(head.say_dark(1.0), None);
    head.another_flight();
    assert!(head.say_dark(1.0).is_some());
}
