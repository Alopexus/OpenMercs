//! The binding layer driven by recorded snapshots (PLAN_FLIGHT_DEVICES,
//! *Checks*): a replug, two identical devices, an absolute axis.

use super::*;
use crate::devices::script::Script;

/// vJoy 1 as SDL names it (the owner's replug run; the instance number is
/// a stand-in).
const COL01: &str =
    r"path:\\?\HID#HIDCLASS&COL01#1&1234567&0&0000#{4D1E55B2-F16F-11CF-88CB-001111000030}";

fn json_identity(identity: &str) -> String {
    serde_json::Value::String(identity.to_owned()).to_string()
}

fn stick(identity: &str, axes: Vec<f32>, buttons: Vec<bool>, hats: Vec<Hat>) -> DeviceSnapshot {
    DeviceSnapshot {
        identity: identity.to_owned(),
        name: "vJoy Device".to_owned(),
        kind: crate::devices::DeviceKind::Unknown,
        vendor: Some(0x1234),
        product: Some(0xbead),
        axes,
        buttons,
        hats,
    }
}

fn binder(entries: &str) -> Binder {
    let text = format!(r#"{{ "version": 1, "bindings": [ {entries} ] }}"#);
    Binder::new(Bindings::parse(&text).expect("the bindings read"))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn hotas_group_cycle_is_an_edge_and_selected_group_is_held() {
    let mut binder = binder(
        r#"
        { "device":"s", "control":"button 0", "action":"NextWeaponGroup" },
        { "device":"s", "control":"button 1", "action":"FireCurrentGroup" }
    "#,
    );
    let mut device = stick("s", vec![], vec![false; 2], vec![]);
    binder.frame(std::slice::from_ref(&device));
    device.buttons.fill(true);
    let first = binder.frame(std::slice::from_ref(&device));
    assert_eq!(first.pressed, [PadAction::NextWeaponGroup]);
    assert!(first.fire_current_group);
    let held = binder.frame(std::slice::from_ref(&device));
    assert!(held.pressed.is_empty() && held.fire_current_group);
    device.buttons.fill(false);
    let up = binder.frame(&[device]);
    assert!(!up.fire_current_group && up.pressed.is_empty());
}

#[test]
fn the_file_reads_with_modes_from_control_and_action() {
    let b = Bindings::parse(
        r#"{ "version": 1, "bindings": [
            { "device": "s", "control": "axis 0", "action": "legs_turn" },
            { "device": "s", "control": "axis 3", "action": "throttle", "mode": "absolute", "invert": true },
            { "device": "s", "control": "button 0", "action": "Fire" },
            { "device": "s", "control": "button 1", "action": "TargetNext" },
            { "device": "s", "control": "hat 0 n", "action": "throttle", "step": 0.1 },
            { "device": "s", "control": "axis 2", "action": "FireGroup2", "threshold": 0.8 }
        ] }"#,
    )
    .unwrap();
    let modes: Vec<Mode> = b.list.iter().map(|b| b.mode).collect();
    assert_eq!(
        modes,
        [
            Mode::Rate,
            Mode::Absolute,
            Mode::Held,
            Mode::OneShot,
            Mode::Buttons,
            Mode::Held
        ]
    );
    assert_eq!(b.list[4].control, Control::Hat(0, HatDirection::North));
    assert!(close(b.list[1].shape.dead_zone, LEVER_DEAD_ZONE));
    assert!(close(b.list[0].shape.dead_zone, CENTRE_DEAD_ZONE));
    assert_eq!(b.list[3].action, Action::Pad(PadAction::TargetNext));
}

#[test]
fn a_wrong_entry_is_named() {
    let bad = |entry: &str| {
        Bindings::parse(&format!(r#"{{ "version": 1, "bindings": [ {entry} ] }}"#)).unwrap_err()
    };
    assert!(
        bad(r#"{ "device": "s", "control": "axis 0", "action": "legs_turn", "mode": "absolute" }"#)
            .contains("binding 1")
    );
    assert!(
        bad(
            r#"{ "device": "s", "control": "button 0", "action": "throttle", "mode": "absolute" }"#
        )
        .contains("buttons mode")
    );
    assert!(
        bad(r#"{ "device": "s", "control": "button 0", "action": "Fly" }"#).contains("neither")
    );
    assert!(
        bad(r#"{ "device": "s", "control": "knob 0", "action": "Fire" }"#).contains("expected")
    );
    assert!(
        bad(r#"{ "device": "s", "control": "button 0", "action": "TargetNext", "mode": "held" }"#)
            .contains("one_shot")
    );
    assert!(
        bad(r#"{ "device": "s", "control": "button 0", "action": "Fire", "colour": 1 }"#)
            .contains("unknown field")
    );
    assert!(
        Bindings::parse(r#"{ "version": 2, "bindings": [] }"#)
            .unwrap_err()
            .contains("version 2")
    );
}

#[test]
fn an_axis_is_shaped_by_invert_dead_zone_saturation_curve_and_range() {
    let shape = AxisShape {
        invert: false,
        dead_zone: 0.1,
        saturation: 0.9,
        curve: 1.0,
        range: None,
        reverse_below: None,
    };
    assert!(close(shape.centred(0.05), 0.0));
    assert!(close(shape.centred(-0.1), 0.0));
    assert!(close(shape.centred(0.5), 0.5));
    assert!(close(shape.centred(-0.5), -0.5));
    assert!(close(shape.centred(0.95), 1.0));
    let curved = AxisShape {
        curve: 2.0,
        ..shape
    };
    assert!(close(curved.centred(0.5), 0.25));
    assert!(close(curved.centred(-0.5), -0.25));
    let inverted = AxisShape {
        invert: true,
        ..shape
    };
    assert!(close(inverted.centred(0.5), -0.5));
    // A device that reaches only 0.2..0.8 of its raw span.
    let ranged = AxisShape {
        dead_zone: 0.0,
        saturation: 1.0,
        range: Some([0.2, 0.8]),
        ..shape
    };
    assert!(close(ranged.centred(0.8), 1.0));
    assert!(close(ranged.centred(0.5), 0.0));
    assert!(close(ranged.centred(0.2), -1.0));
    // A lever: 0..1 from its idle end.
    let lever = AxisShape {
        dead_zone: 0.02,
        saturation: 1.0,
        ..shape
    };
    assert!(close(lever.lever(-1.0), 0.0));
    assert!(close(lever.lever(1.0), 1.0));
    assert!((lever.lever(0.0) - 0.4898).abs() < 1e-3);
}

/// **A lever left off its idle end before the stick was opened** (measured
/// on vJoy 1 through SDL3, 2026-11-07, `initial\census2.txt`): every control
/// reads at rest until the button goes down, when the report brings the
/// stick's 0.7 and the lever's -0.4 at once. The throttle is not set from
/// the rest reading; it is set from the first report.
#[test]
fn an_absolute_axis_waits_for_a_device_to_be_heard() {
    let mut binder = binder(&format!(
        r#"{{ "device": {id}, "control": "axis 1", "action": "throttle", "mode": "absolute", "invert": true, "dead_zone": 0 }},
           {{ "device": {id}, "control": "button 0", "action": "Fire" }}"#,
        id = json_identity(COL01)
    ));
    let rest = stick(COL01, vec![0.0; 4], vec![false; 12], vec![Hat::Centre]);
    for _ in 0..3 {
        let frame = binder.frame(std::slice::from_ref(&rest));
        assert_eq!(frame.throttle_set, None, "a device at rest is not trusted");
        assert!(frame.idle());
    }
    assert!(!binder.heard(COL01));
    let mut buttons = vec![false; 12];
    buttons[0] = true;
    let report = stick(COL01, vec![0.7, -0.4, 0.0, 0.5], buttons, vec![Hat::West]);
    let frame = binder.frame(std::slice::from_ref(&report));
    assert!(binder.heard(COL01));
    assert!(frame.fire);
    assert!(close(frame.throttle_set.unwrap(), 0.7), "{frame:?}");
    // Still: not set again, so the keyboard keeps the level it moves.
    let frame = binder.frame(std::slice::from_ref(&report));
    assert_eq!(frame.throttle_set, None);
    // Noise is not a move; a move is.
    let mut jitter = report.clone();
    jitter.axes[1] = -0.402;
    assert_eq!(
        binder.frame(std::slice::from_ref(&jitter)).throttle_set,
        None
    );
    jitter.axes[1] = -1.0;
    assert_eq!(binder.frame(&[jitter]).throttle_set, Some(1.0));
}

#[test]
fn a_device_off_rest_at_its_first_reading_is_trusted_at_once() {
    let mut binder = binder(
        r#"{ "device": "twist", "control": "axis 0", "action": "torso_pan", "mode": "absolute", "dead_zone": 0 }"#,
    );
    let frame = binder.frame(&[stick("twist", vec![0.5], vec![], vec![])]);
    assert!(
        close(frame.pan_set.unwrap(), -0.5),
        "right is a negative pan"
    );
}

/// **The replug, as recorded** (the owner's run of 2026-11-07, trimmed to
/// vJoy 1: unplugged at 4.511 s, back at 10.044 s with the same identity and
/// another name): the trigger held through it fires before and after and
/// not while it is gone, and the lever waits to be heard again.
#[test]
fn a_replugged_device_keeps_its_bindings() {
    let script = Script::parse(&format!(
        "device d5 identity={COL01} axes=4 buttons=12 hats=1 name=\"Shaul Eizikovich vJoy - Virtual Joystick\"\n\
         device d7 identity={COL01} axes=4 buttons=12 hats=1 name=\"vJoy Device\"\n\
         0.000 plug d5\n\
         1.000 axis d5 3 0.5\n\
         1.000 button d5 0 1\n\
         4.511 unplug d5\n\
         10.044 plug d7\n\
         11.000 button d7 0 1\n\
         11.000 axis d7 3 0.5\n"
    ))
    .unwrap();
    let mut binder = binder(&format!(
        r#"{{ "device": {id}, "control": "axis 3", "action": "throttle", "mode": "absolute", "dead_zone": 0 }},
           {{ "device": {id}, "control": "button 0", "action": "Fire" }}"#,
        id = json_identity(COL01)
    ));
    let at = |binder: &mut Binder, t: f64| binder.frame(&script.at(t));
    assert!(at(&mut binder, 0.5).idle());
    let first = at(&mut binder, 2.0);
    assert!(first.fire);
    assert!(close(first.throttle_set.unwrap(), 0.75));
    assert!(at(&mut binder, 3.0).fire);
    let gone = at(&mut binder, 5.0);
    assert!(gone.idle(), "{gone:?}");
    assert!(!binder.heard(COL01));
    // Back, at rest: nothing until it reports.
    assert!(at(&mut binder, 10.5).idle());
    let back = at(&mut binder, 11.5);
    assert!(back.fire);
    assert!(
        close(back.throttle_set.unwrap(), 0.75),
        "re-armed and set again"
    );
}

/// vJoy 3 and 4 on this PC: one model, their own paths (the census,
/// 2026-11-09).
const COL03: &str =
    r"path:\\?\HID#HIDCLASS&COL03#1&1234567&0&0002#{4D1E55B2-F16F-11CF-88CB-001111000030}";
const COL04: &str =
    r"path:\\?\HID#HIDCLASS&COL04#1&1234567&0&0003#{4D1E55B2-F16F-11CF-88CB-001111000030}";

/// **Two identical sticks with their own paths** (phase 4; Windows, vJoy 3
/// and 4): each keeps its own bindings by its path; the right unplugged and
/// back flies its own again, its absolute axis waiting to be heard, while
/// the left flies on and its lever is not set again.
#[test]
fn identical_sticks_with_their_own_paths_keep_their_bindings_across_a_replug() {
    let script = Script::parse(&format!(
        "device l identity={COL03} axes=6 buttons=32 hats=2 name=\"vJoy Device\"\n\
         device r identity={COL04} axes=6 buttons=32 hats=2 name=\"vJoy Device\"\n\
         0.0 plug l\n0.0 plug r\n\
         1.0 axis l 1 -1.0\n\
         1.0 axis r 0 1.0\n\
         1.0 button r 0 1\n\
         2.5 axis r 0 0.0\n\
         2.5 button r 0 0\n\
         3.0 unplug r\n\
         3.2 axis l 0 0.5\n\
         5.0 plug r\n\
         6.0 button r 0 1\n\
         6.0 axis r 1 -0.5\n"
    ))
    .unwrap();
    let mut binder = binder(&format!(
        r#"{{ "device": {l}, "control": "axis 1", "action": "throttle", "mode": "absolute", "invert": true, "dead_zone": 0 }},
           {{ "device": {l}, "control": "axis 0", "action": "legs_turn", "dead_zone": 0 }},
           {{ "device": {r}, "control": "axis 0", "action": "torso_pan", "dead_zone": 0 }},
           {{ "device": {r}, "control": "axis 1", "action": "torso_tilt", "mode": "absolute", "dead_zone": 0 }},
           {{ "device": {r}, "control": "button 0", "action": "Fire" }}"#,
        l = json_identity(COL03),
        r = json_identity(COL04)
    ));
    let mut at = |t: f64| binder.frame(&script.at(t));
    assert!(at(0.5).idle());
    let both = at(2.0);
    assert_eq!(both.throttle_set, Some(1.0), "the left's lever");
    assert!(
        close(both.pan_rate, -AIM_PAN_DEGREES_PER_SECOND),
        "the right's X"
    );
    assert!(
        both.fire && both.turn == 0.0,
        "the right's trigger, not the left's"
    );
    assert!(!at(2.7).fire);
    let gone = at(4.0);
    assert!(close(gone.turn, -0.5), "the left flies on");
    assert!(!gone.fire && gone.pan_rate == 0.0);
    let back = at(5.5);
    assert_eq!((back.tilt_set, back.fire), (None, false), "back at rest");
    let heard = at(6.5);
    assert!(heard.fire);
    assert_eq!(heard.tilt_set, Some(-0.5), "heard again, its own tilt");
    assert_eq!(
        heard.throttle_set, None,
        "the left's lever is not set again"
    );
    assert!(close(heard.turn, -0.5));
}

/// **Two identical sticks**, told apart as `#left` and `#right` (the twins'
/// question, `live::Twins`): each keeps its own bindings, the left walking
/// and the right aiming and firing.
#[test]
fn two_identical_devices_keep_their_own_bindings() {
    let model = "model:1234:bead:vJoy_Device:6/32/2";
    let script = Script::parse(&format!(
        "device l identity={model}#left axes=6 buttons=32 hats=2 name=\"vJoy Device\"\n\
         device r identity={model}#right axes=6 buttons=32 hats=2 name=\"vJoy Device\"\n\
         0.0 plug l\n0.0 plug r\n\
         1.0 axis l 0 0.6\n\
         1.0 axis r 0 -0.4\n\
         1.0 button r 0 1\n\
         1.0 button l 1 1\n"
    ))
    .unwrap();
    let mut binder = binder(&format!(
        r#"{{ "device": "{model}#left", "control": "axis 0", "action": "legs_turn", "dead_zone": 0 }},
           {{ "device": "{model}#right", "control": "axis 0", "action": "torso_pan", "dead_zone": 0 }},
           {{ "device": "{model}#right", "control": "button 0", "action": "Fire" }},
           {{ "device": "{model}#right", "control": "button 1", "action": "Jump" }}"#
    ));
    assert!(binder.frame(&script.at(0.5)).idle());
    let frame = binder.frame(&script.at(1.5));
    assert!(close(frame.turn, -0.6), "the left stick right turns right");
    assert!(close(frame.pan_rate, 0.4 * AIM_PAN_DEGREES_PER_SECOND));
    assert!(frame.fire);
    assert!(!frame.jump, "the left stick's button 1 is not the right's");
}

#[test]
fn rates_take_the_largest_and_presses_fire_once() {
    let mut binder = binder(
        r#"{ "device": "*", "control": "axis 0", "action": "legs_turn", "dead_zone": 0 },
           { "device": "pedals", "control": "button 0", "action": "TargetNext" },
           { "device": "pedals", "control": "hat 0 n", "action": "throttle", "step": 0.1 },
           { "device": "pedals", "control": "hat 0 e", "action": "torso_pan" }"#,
    );
    let a = stick("stick", vec![0.3], vec![], vec![]);
    let mut b = stick("pedals", vec![-0.8], vec![false], vec![Hat::Centre]);
    assert!(close(binder.frame(&[a.clone(), b.clone()]).turn, 0.8));
    b.buttons[0] = true;
    b.hats[0] = Hat::NorthEast;
    let frame = binder.frame(&[a.clone(), b.clone()]);
    assert_eq!(frame.pressed, [PadAction::TargetNext]);
    assert!(close(frame.throttle_step, 0.1));
    assert!(
        close(frame.pan_rate, -AIM_PAN_DEGREES_PER_SECOND),
        "a diagonal holds east"
    );
    let frame = binder.frame(&[a, b]);
    assert!(frame.pressed.is_empty());
    assert!(close(frame.throttle_step, 0.0));
    assert!(close(frame.pan_rate, -AIM_PAN_DEGREES_PER_SECOND), "held");
}

#[test]
fn a_prefix_names_a_device() {
    let mut binder = binder(&format!(
        r#"{{ "device": {}, "control": "button 0", "action": "Fire" }}"#,
        json_identity(r"path:\\?\HID#HIDCLASS&COL01*")
    ));
    assert!(
        binder
            .frame(&[stick(COL01, vec![], vec![true], vec![])])
            .fire
    );
    assert!(
        !binder
            .frame(&[stick("path:other", vec![], vec![true], vec![])])
            .fire
    );
}

/// **The throttle's reverse zone** (phase 2): the bottom of the lever's
/// travel reverses, deeper faster; the band above it gives nothing; the
/// latch is set and cleared only on the frames the lever moves.
#[test]
fn a_reverse_zone_reverses_below_its_mark_and_sets_the_latch_as_it_moves() {
    let shape = AxisShape {
        reverse_below: Some(0.2),
        ..AxisShape::centre(0.05)
    };
    // The lever's travel u from idle (raw -1) to full (raw 1).
    let raw = |u: f32| 2.0 * u - 1.0;
    assert_eq!(
        shape.throttle(raw(0.0)),
        (1.0, true),
        "the zone's bottom is full reverse"
    );
    let (level, reverse) = shape.throttle(raw(0.1));
    assert!(reverse && close(level, 0.5));
    assert_eq!(
        shape.throttle(raw(0.22)),
        (0.0, false),
        "the band above the zone"
    );
    let (level, reverse) = shape.throttle(raw(0.6));
    assert!(!reverse && close(level, (0.5 - 0.05) / 0.95));
    assert_eq!(shape.throttle(raw(1.0)), (1.0, false));
    // Without a zone, never reverse.
    assert_eq!(AxisShape::centre(0.05).throttle(raw(0.0)), (0.0, false));

    let mut binder = binder(
        r#"{ "device": "s", "control": "axis 0", "action": "throttle", "mode": "absolute", "dead_zone": 0.05, "reverse_below": 0.2 }"#,
    );
    let at = |u: f32| stick("s", vec![raw(u)], vec![], vec![]);
    let frame = binder.frame(&[at(0.6)]);
    assert_eq!(frame.reverse_set, Some(false), "heard at once: off rest");
    let frame = binder.frame(&[at(0.6)]);
    assert_eq!(
        (frame.reverse_set, frame.throttle_set),
        (None, None),
        "resting: nothing"
    );
    let frame = binder.frame(&[at(0.05)]);
    assert_eq!(frame.reverse_set, Some(true));
    assert!(close(frame.throttle_set.unwrap(), 0.75));
    // Resting in the zone, the latch is the keyboard's to flip.
    assert_eq!(binder.frame(&[at(0.05)]).reverse_set, None);
    let frame = binder.frame(&[at(0.4)]);
    assert_eq!(frame.reverse_set, Some(false), "moved out of the zone");
}

#[test]
fn a_reverse_zone_belongs_to_a_throttle_lever_alone() {
    let error = Bindings::parse(
        r#"{ "version": 1, "bindings": [ { "device": "s", "control": "axis 0", "action": "torso_pan", "mode": "absolute", "reverse_below": 0.2 } ] }"#,
    )
    .unwrap_err();
    assert!(error.contains("reverse_below"), "{error}");
    let b = Bindings::parse(
        r#"{ "version": 1, "bindings": [ { "device": "s", "control": "axis 0", "action": "throttle", "mode": "absolute", "reverse_below": 0.9 } ] }"#,
    )
    .unwrap();
    assert_eq!(
        b.list[0].shape.reverse_below,
        Some(0.5),
        "kept to its bounds"
    );
}

/// **The hat's four directions bound to the head's actions**: a glance and
/// a free look's pan held, and the bound hat no longer the look's own.
#[test]
fn a_hat_bound_to_glances_and_looks_holds_them() {
    let mut binder = binder(
        r#"{ "device": "s", "control": "hat 0 n", "action": "glance_down" },
           { "device": "s", "control": "hat 0 w", "action": "look_left" },
           { "device": "s", "control": "button 0", "action": "glance_up" }"#,
    );
    assert_eq!(binder.bindings.list[0].mode, Mode::Held);
    let frame = binder.frame(&[stick("s", vec![], vec![false], vec![Hat::NorthWest])]);
    assert!(frame.glances.down && !frame.glances.up);
    assert_eq!(frame.look, [false, false, true, false]);
    assert_eq!(frame.look_hat(), Hat::West);
    let frame = binder.frame(&[stick("s", vec![], vec![true], vec![Hat::Centre])]);
    assert!(frame.glances.up && !frame.glances.down);
    let looking = binder.without_bound_hats(&[stick("s", vec![], vec![], vec![Hat::East])]);
    assert_eq!(
        looking[0].hats[0],
        Hat::Centre,
        "a bound hat does not also look"
    );
    assert!(
        Bindings::parse(
            r#"{ "version": 1, "bindings": [ { "device": "s", "control": "button 0", "action": "glance_up", "mode": "one_shot" } ] }"#
        )
        .is_err()
    );
}

/// **A binding written reads back the same** (the controls file's
/// `bindings`), every mode.
#[test]
fn a_binding_written_reads_back_the_same() {
    let b = Bindings::parse(
        r#"{ "version": 1, "bindings": [
            { "device": "s", "control": "axis 0", "action": "legs_turn", "dead_zone": 0.125, "curve": 1.5 },
            { "device": "s", "control": "axis 3", "action": "throttle", "mode": "absolute", "invert": true, "range": [-0.9, 0.95], "reverse_below": 0.15 },
            { "device": "s", "control": "axis 2", "action": "FireGroup2", "threshold": 0.8 },
            { "device": "s", "control": "button 0", "action": "Fire" },
            { "device": "s", "control": "button 1", "action": "TargetNext" },
            { "device": "s", "control": "hat 0 n", "action": "throttle", "step": 0.1 },
            { "device": "s", "control": "hat 0 s", "action": "torso_tilt", "direction": -1 },
            { "device": "s", "control": "hat 0 e", "action": "look_right" }
        ] }"#,
    )
    .unwrap();
    for binding in &b.list {
        let entry = binding.entry();
        let text = serde_json::to_string(&entry).unwrap();
        let back: Entry = serde_json::from_str(&text).unwrap();
        assert_eq!(&back.binding().unwrap(), binding, "{text}");
    }
    let fire = serde_json::to_string(&b.list[3].entry()).unwrap();
    assert_eq!(
        fire,
        r#"{"device":"s","control":"button 0","action":"Fire","mode":"held"}"#
    );
}

/// **A missing bindings file is said, and a path cut short by an empty
/// variable is named as one** (the owner's flight of 2026-11-08).
#[test]
fn a_missing_lever_file_says_so_and_names_an_empty_variable() {
    let source = Source::LeverFailed {
        path: PathBuf::from(r"\bind-stick.json"),
        why: "The system cannot find the file specified. (os error 2)".to_owned(),
    };
    let line = source.line();
    assert!(source.failed());
    assert!(
        line.contains("NO device bindings") && line.contains("variable"),
        "{line}"
    );
    let elsewhere = Source::LeverFailed {
        path: PathBuf::from(r"D:\flights\bind-stick.json"),
        why: "missing".to_owned(),
    };
    assert!(!elsewhere.line().contains("variable"));
    assert!(!looks_cut(std::path::Path::new(r"\server\share\bind.json")));
    assert!(!looks_cut(std::path::Path::new(
        r"\\server\share\bind.json"
    )));
    assert!(!looks_cut(std::path::Path::new("/profile/bind.json")));
    assert!(!looks_cut(std::path::Path::new(r"\profile/bind.json")));
    assert!(looks_cut(std::path::Path::new("/bind.json")));
    assert!(
        Source::Controls { count: 0 }
            .line()
            .contains("FLIGHT DEVICES")
    );
}

/// **The profile lever**: a device no binding names takes its profile as
/// it arrives; one a binding names keeps its own.
#[test]
fn the_profile_lever_gives_an_unbound_device_its_profile() {
    let mut binder =
        binder(r#"{ "device": "path:named", "control": "button 0", "action": "Jump" }"#);
    binder.profile = Some(crate::devices::profiles::Choice::Original);
    let unbound = || {
        stick(
            "path:fresh",
            vec![0.0; 4],
            vec![false; 12],
            vec![Hat::Centre],
        )
    };
    let named = stick(
        "path:named",
        vec![0.0; 4],
        vec![true; 12],
        vec![Hat::Centre],
    );
    binder.frame(&[unbound(), named.clone()]);
    let fresh = binder
        .bindings
        .list
        .iter()
        .filter(|b| b.names("path:fresh"))
        .count();
    assert_eq!(fresh, 12, "the SideWinder's by counts");
    assert_eq!(
        binder
            .bindings
            .list
            .iter()
            .filter(|b| b.names("path:named"))
            .count(),
        1
    );
    let mut pressed = unbound();
    pressed.buttons[0] = true;
    assert!(binder.frame(&[pressed, named]).fire, "button 1 fires");
}

/// **A jet's binding** (phase 4): held, on an axis past its threshold with
/// its deflection's strength, on a hat or a button full; any other mode is
/// refused, and it reads back the same.
#[test]
fn a_jet_binds_held_on_an_axis_a_hat_or_a_button() {
    let b = Bindings::parse(
        r#"{ "version": 1, "bindings": [
            { "device": "s", "control": "axis 0", "action": "jet_left", "invert": true, "dead_zone": 0 },
            { "device": "s", "control": "hat 0 n", "action": "jet_forward" }
        ] }"#,
    )
    .unwrap();
    assert!(b.list.iter().all(|b| b.mode == Mode::Held));
    assert_eq!(b.list[0].action, Action::Jet(JetAction::Left));
    let again = Bindings::parse(&format!(
        r#"{{ "version": 1, "bindings": [ {} ] }}"#,
        serde_json::to_string(&b.list[0].entry()).unwrap()
    ))
    .unwrap();
    assert_eq!(again.list[0], b.list[0]);
    let error = Bindings::parse(
        r#"{ "version": 1, "bindings": [ { "device": "s", "control": "axis 0", "action": "jet_back", "mode": "rate" } ] }"#,
    )
    .unwrap_err();
    assert!(error.contains("held"), "{error}");
    let mut binder = Binder::new(b);
    let s = |x: f32, hat: Hat| stick("s", vec![x], vec![], vec![hat]);
    assert_eq!(
        binder.frame(&[s(-0.7, Hat::Centre)]).jets,
        [0.0, 0.0, 0.7, 0.0]
    );
    assert_eq!(
        binder.frame(&[s(-0.3, Hat::Centre)]).jet(),
        None,
        "under half"
    );
    assert_eq!(
        binder.frame(&[s(-0.3, Hat::NorthEast)]).jet(),
        Some(JetAction::Forward)
    );
}

/// **A self-test flies from flight devices only when asked** (ADR 0110,
/// *Self-tests and the controls file*): with no lever and live devices it
/// asks for none, so the controls file's bindings (the owner's binds vJoy 1,
/// always connected here) are left unread and the run turns as it always
/// did; a profile lever of `off` or empty, or another value of the
/// self-test's lever, asks for none either.
#[test]
fn a_selftest_with_no_lever_flies_no_devices() {
    assert_eq!(SelftestAsk::choose(false, None, false, None), None);
    for profile in ["", "off", " off "] {
        assert_eq!(SelftestAsk::choose(false, Some(profile), false, None), None);
    }
    for lever in ["", "off", "control", "1", "Controls"] {
        assert_eq!(SelftestAsk::choose(false, None, false, Some(lever)), None);
    }
}

/// Each lever, and a scripted hat, asks for the devices, whichever others
/// are set.
#[test]
fn a_selftest_flies_devices_for_each_lever_and_a_scripted_hat() {
    assert_eq!(
        SelftestAsk::choose(true, None, false, None),
        Some(SelftestAsk::Bindings)
    );
    for profile in [
        "enhanced",
        "auto",
        "classic",
        "classic_sidewinder",
        "nonsense",
    ] {
        assert_eq!(
            SelftestAsk::choose(false, Some(profile), false, None),
            Some(SelftestAsk::Profile)
        );
    }
    assert_eq!(
        SelftestAsk::choose(false, None, true, None),
        Some(SelftestAsk::Script)
    );
    for lever in ["controls", " controls "] {
        assert_eq!(
            SelftestAsk::choose(false, None, false, Some(lever)),
            Some(SelftestAsk::Controls)
        );
    }
    assert_eq!(
        SelftestAsk::choose(true, Some("enhanced"), true, Some("controls")),
        Some(SelftestAsk::Bindings)
    );
    assert_eq!(
        SelftestAsk::choose(false, Some("off"), true, None),
        Some(SelftestAsk::Script)
    );
}
