use super::*;
use mercs_xr::input::ActionValue;
pub(super) const CENTRE: Pose = Pose {
    position: [0.; 3],
    orientation: [0., 0., 0., 1.],
};
pub(super) const SIZE: (u32, u32) = SHELL_SIZE;

#[test]
fn shell_canvas_and_laser_panel_are_widescreen() {
    let panel = Panel::new(CENTRE, SIZE, [None; 2]);
    assert_eq!(SIZE.0 * 9, SIZE.1 * 16);
    assert!((panel.half[0] / panel.half[1] - 16. / 9.).abs() < 1e-5);
}

pub(super) fn aim(x: f32, y: f32) -> Ray {
    Ray {
        origin: [x, y, 0.],
        direction: [0., 0., -1.],
    }
}

#[test]
fn edges_centres_and_rejections() {
    let mut p = Panel::new(CENTRE, SIZE, [None; 2]);
    for u in [0., 0.5, 1.] {
        for v in [0., 0.5, 1.] {
            p.rays[0] = Some(aim((u - 0.5) * 2. * p.half[0], (0.5 - v) * 2. * p.half[1]));
            assert_eq!(p.hit(0), Some([u, v]));
        }
    }
    for ray in [
        aim(1.251, 0.),
        aim(0., -1.),
        aim(f32::NAN, 0.),
        Ray {
            origin: [0., 0., -2.],
            direction: [0., 0., 1.],
        },
        Ray {
            origin: [0.; 3],
            direction: [1., 0., 0.],
        },
    ] {
        p.rays[0] = Some(ray);
        assert!(p.hit(0).is_none());
    }
}

#[test]
fn recentered_room_and_aspect() {
    let reference = Pose {
        position: [3., 1.1, -1.],
        orientation: mercs_xr::session::frame_loop::quaternion_yaw_pitch(1.7, 0.),
    };
    let ray = Ray {
        origin: reference.position,
        direction: rotate(reference.orientation, [0., 0., -1.]),
    };
    for size in [(960, 720), (2560, 720), (720, 1280)] {
        let p = Panel::new(reference, size, [None, Some(ray)]);
        assert!(p.hit(1).unwrap().iter().all(|v| (v - 0.5).abs() < 1e-5));
        assert!((p.half[0] / p.half[1] - size.0 as f32 / size.1 as f32).abs() < 1e-5);
    }
}

pub(super) fn snapshot(left: f32, right: f32) -> ActionSnapshot {
    let mut buttons = ActionSnapshot::connected();
    buttons
        .set(Action::LeftTrigger, ActionValue::Float(left))
        .unwrap();
    buttons
        .set(Action::RightTrigger, ActionValue::Float(right))
        .unwrap();
    buttons
}

#[test]
fn drag_has_one_owner_and_loss_needs_a_fresh_press() {
    let mut cursor = Pointers::default();
    let mut ui = UiHost::new();
    let mut keys = crate::osk::Keyboard::default();
    let mut step = |p: &mut Pointers, x: f32, left: f32, right: f32, tracked: bool| {
        let panel = Panel::new(
            CENTRE,
            SIZE,
            [tracked.then_some(aim(x, 0.)), Some(aim(0., 0.))],
        );
        p.update(
            &mut ui,
            &mut keys,
            Some(panel),
            &snapshot(left, right),
            SIZE,
            0.01,
        );
        p.capture
    };
    assert_eq!(step(&mut cursor, 0., 0., 0., true), None);
    assert_eq!(step(&mut cursor, 0., 1., 1., true), Some(0));
    assert_eq!(step(&mut cursor, 0.1, 0.5, 1., true), Some(0));
    assert!(cursor.last[0].unwrap().x > 960.);
    assert_eq!(step(&mut cursor, 0., 1., 1., false), None);
    assert_eq!(step(&mut cursor, 0., 1., 1., true), None);
    assert_eq!(step(&mut cursor, 0., 0., 0., true), None);
    assert_eq!(step(&mut cursor, 0., 0., 1., true), Some(1));
}

#[test]
fn each_hand_can_choose_instant_action_once() {
    for (i, jitter) in [(0, 0.), (1, 0.), (0, 12.), (1, 12.)] {
        let mut ui = UiHost::new();
        let mut cursor = Pointers::default();
        let mut keys = crate::osk::Keyboard::default();
        let (_, button, _) = crate::campaign::test_title(&mut ui, SIZE);
        let mut p = Panel::new(CENTRE, SIZE, [None; 2]);
        let x = (button.x * ui.scale() / SIZE.0 as f32 - 0.5) * 2. * p.half[0];
        let y = (0.5 - button.y * ui.scale() / SIZE.1 as f32) * 2. * p.half[1];
        let mut count = 0;
        for (trigger, dx) in [
            (0., 0.),
            (0., 0.),
            (1., 0.),
            (1., jitter),
            (0., jitter),
            (0., 0.),
        ] {
            let delta = dx * ui.scale() / SIZE.0 as f32 * 2. * p.half[0];
            p.rays[i] = Some(aim(x + delta, y));
            let state = if i == 0 {
                snapshot(trigger, 0.)
            } else {
                snapshot(0., trigger)
            };
            cursor.update(&mut ui, &mut keys, Some(p), &state, SIZE, 0.01);
            count += usize::from(crate::campaign::test_title(&mut ui, SIZE).2);
        }
        assert_eq!(count, 1);
    }
}

#[test]
fn captured_key_types_once_and_loss_types_nothing() {
    let mut ui = UiHost::new();
    let mut cursor = Pointers::default();
    let mut keys = crate::osk::Keyboard::default();
    keys.set_board(true);
    let pos = egui::pos2(960., 540.);
    cursor.keys.push((
        egui::Rect::from_center_size(pos, egui::vec2(50., 50.)),
        crate::osk::Key::Char('7'),
    ));
    let panel = Panel::new(CENTRE, SIZE, [Some(aim(0., 0.)), None]);
    for (tracked, value) in [
        (true, 0.),
        (true, 1.),
        (false, 1.),
        (true, 1.),
        (true, 0.),
        (true, 1.),
        (true, 0.),
    ] {
        cursor.update(
            &mut ui,
            &mut keys,
            tracked.then_some(panel),
            &snapshot(value, 0.),
            SIZE,
            0.01,
        );
    }
    let mut events = Vec::new();
    ui.run(SIZE, |ctx| events = ctx.input(|i| i.events.clone()));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e,Event::Text(t) if t=="7"))
            .count(),
        1
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::PointerButton { .. }))
    );
}

#[test]
fn stick_scroll_and_back_are_shell_actions() {
    let mut ui = UiHost::new();
    let mut cursor = Pointers::default();
    let mut keys = crate::osk::Keyboard::default();
    // B is the pad's (the hands are its second source): no back here.
    let mut b = snapshot(0., 0.);
    b.set(Action::East, ActionValue::Boolean(true)).unwrap();
    let panel = Panel::new(CENTRE, SIZE, [None, Some(aim(0., 0.))]);
    assert!(!cursor.update(&mut ui, &mut keys, Some(panel), &b, SIZE, 0.01));
    assert!(!cursor.update(
        &mut ui,
        &mut keys,
        Some(panel),
        &snapshot(0., 0.),
        SIZE,
        0.01
    ));
    let mut input = snapshot(0., 0.);
    input
        .set(Action::Start, ActionValue::Boolean(true))
        .unwrap();
    input
        .set(Action::RightStick, ActionValue::Vector2([0., 0.8]))
        .unwrap();
    let panel = Panel::new(CENTRE, SIZE, [None, Some(aim(0., 0.))]);
    for pressed in [true, false] {
        assert_eq!(
            cursor.update(&mut ui, &mut keys, Some(panel), &input, SIZE, 0.01),
            pressed
        );
    }
    let mut wheel = false;
    ui.run(SIZE, |ctx| {
        wheel = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e,Event::MouseWheel{delta,..} if delta.y>0.))
        })
    });
    assert!(wheel);
}

#[test]
fn the_pulls_numbers_are_levers() {
    use pull::*;
    let none = Tuning::from_levers(|_| None);
    assert_eq!(none, (Tuning::DEFAULT, Vec::new()));
    let set = |pairs: &'static [(&'static str, &'static str)]| {
        Tuning::from_levers(move |name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    };
    let (tuning, notes) = set(&[
        (PRESS_LEVER, "0.7"),
        (RELEASE_LEVER, " 0.3 "),
        (PULL_LEVER, "0.05"),
        (HOLD_LEVER, "4.5"),
        (PULL_SECONDS_LEVER, "0.8"),
        (CATCH_UP_LEVER, "0"),
    ]);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        tuning,
        Tuning {
            press: 0.7,
            release: 0.3,
            pull: 0.05,
            hold_degrees: 4.5,
            pull_seconds: 0.8,
            catch_up: 0.,
        }
    );
    // A word or a number out of range keeps the default and says so.
    let (tuning, notes) = set(&[(HOLD_LEVER, "wide"), (PRESS_LEVER, "2")]);
    assert_eq!(tuning, Tuning::DEFAULT);
    assert_eq!(notes.len(), 2, "{notes:?}");
    // A release at or above the press keeps the default thresholds.
    let (tuning, notes) = set(&[(RELEASE_LEVER, "0.8"), (HOLD_LEVER, "2")]);
    assert_eq!(
        (tuning.press, tuning.release, tuning.pull),
        (PRESS, RELEASE, PULL)
    );
    assert_eq!(tuning.hold_degrees, 2.);
    assert_eq!(notes.len(), 1, "{notes:?}");
    // The earlier hold, from the press: a pull threshold at the press.
    let (tuning, notes) = set(&[(PULL_LEVER, "0.65"), (HOLD_LEVER, "0.8")]);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!((tuning.pull, tuning.hold_degrees), (0.65, 0.8));
}
