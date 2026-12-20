//! **The pad on Android** (the android lane, 2026-11-27).
//!
//! gilrs has no Android backend, so on the phone the pad comes from the
//! activity's own input, through winit:
//!
//! - its **buttons** arrive as keys, a pad's buttons as Android key codes
//!   winit leaves unidentified (`BUTTON_A` is 96) and a D-pad that sends keys
//!   as the arrow keys;
//! - its **axes** (sticks, triggers, a D-pad that is a hat) arrive as
//!   `DeviceEvent::Motion`, one per axis, the axis id Android's `AXIS_*`
//!   number. Stock winit 0.30.13 turns them into a touch and loses all but
//!   the left stick; the Android build patches it
//!   (`tools/android/winit-android-pad.patch`).
//!
//! The handlers hand both here ([`window_event`], [`device_event`]); a key
//! that is a pad's is the pad's alone, and the handler skips it, so a D-pad
//! that sends arrow keys does not also step the shell's toolkit. [`install`]
//! makes this pad `pad.rs`'s second source ([`crate::pad::PadSource`]), so
//! the shell and the flight read it through `pad::poll()` as they read
//! gilrs on the desktop.
//!
//! The mapping ([`button_of`], [`Reading::state`]) is plain code, compiled
//! everywhere so its tests run on the desktop; only Android wires it in.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::pad::{BUTTON_COUNT, PadButton, PadKind, PadState};
use std::cell::RefCell;
use std::collections::HashSet;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};

/// Android's `AXIS_*` numbers this pad reads.
mod axis {
    pub const X: u32 = 0;
    pub const Y: u32 = 1;
    pub const Z: u32 = 11;
    pub const RX: u32 = 12;
    pub const RY: u32 = 13;
    pub const RZ: u32 = 14;
    pub const HAT_X: u32 = 15;
    pub const HAT_Y: u32 = 16;
    pub const LTRIGGER: u32 = 17;
    pub const RTRIGGER: u32 = 18;
    pub const GAS: u32 = 22;
    pub const BRAKE: u32 = 23;
    /// One past the highest read.
    pub const COUNT: usize = 24;
}

/// Nintendo's USB vendor id (the Switch Pro Controller, Joy-Cons).
pub const NINTENDO_VENDOR: u16 = 0x057E;

/// **The button for an Android key code**, by the face button's position:
/// South selects and East goes back, as gilrs reads every pad on the
/// desktop. Android's key layout decides which code a face button sends: an
/// Xbox-style pad or a DualSense sends `BUTTON_A` from its bottom button, but
/// Nintendo's layout (`Vendor_057e_Product_2009.kl`) names its buttons by
/// their labels, so its A (the right button) sends `BUTTON_A` and its X (the
/// top) `BUTTON_X`. `nintendo` turns those back into positions: B (the
/// bottom) selects and A goes back (the owner, 2026-11-27). `None` for a key
/// no pad button is.
#[must_use]
pub fn button_of(code: u32, nintendo: bool) -> Option<PadButton> {
    Some(match (code, nintendo) {
        (96, false) | (97, true) => PadButton::South,
        (97, false) | (96, true) => PadButton::East,
        (99, false) | (100, true) => PadButton::West,
        (100, false) | (99, true) => PadButton::North,
        (102, _) => PadButton::LeftBumper,
        (103, _) => PadButton::RightBumper,
        (104, _) => PadButton::LeftTrigger,
        (105, _) => PadButton::RightTrigger,
        (106, _) => PadButton::LeftStick,
        (107, _) => PadButton::RightStick,
        (108, _) => PadButton::Menu,
        (109, _) => PadButton::View,
        _ => return None,
    })
}

/// The D-pad's button for an arrow key from a pad.
fn dpad_of(code: KeyCode) -> Option<PadButton> {
    Some(match code {
        KeyCode::ArrowUp => PadButton::DPadUp,
        KeyCode::ArrowDown => PadButton::DPadDown,
        KeyCode::ArrowLeft => PadButton::DPadLeft,
        KeyCode::ArrowRight => PadButton::DPadRight,
        _ => return None,
    })
}

/// What the pad has said so far: its buttons held and its axes' last values.
#[derive(Debug, Clone, Default)]
pub struct Reading {
    pub connected: bool,
    pub buttons: [bool; BUTTON_COUNT],
    pub axes: [f32; axis::COUNT],
    /// The pad's name and vendor as Android's `InputDevice` reports them
    /// ([`identify`]), when it could be asked.
    pub name: Option<String>,
    pub vendor: Option<u16>,
}

impl Reading {
    /// Whether the pad is Nintendo's, whose face buttons Android names by
    /// their labels ([`button_of`]).
    #[must_use]
    pub fn nintendo(&self) -> bool {
        self.vendor == Some(NINTENDO_VENDOR)
    }

    /// Hold or let go a button.
    pub fn button(&mut self, button: PadButton, held: bool) {
        self.connected = true;
        self.buttons[button.index()] = held;
    }

    /// An axis's new value; an axis this pad does not read is ignored.
    pub fn axis(&mut self, axis: u32, value: f32) {
        self.connected = true;
        if let Some(slot) = self.axes.get_mut(axis as usize) {
            *slot = value;
        }
    }

    /// **As the pad layer's state**: sticks with up positive (Android's Y is
    /// down positive), the right stick on Z and RZ (Android's convention for
    /// a pad) or on RX and RY where those move instead, a trigger's pull from
    /// its axis (`LTRIGGER` or `BRAKE`, `RTRIGGER` or `GAS`) or fully pulled
    /// from its button, as `pad.rs`'s gilrs reading has them; a hat D-pad as
    /// the D-pad's buttons.
    #[must_use]
    pub fn state(&self) -> PadState {
        let a = |id: u32| self.axes[id as usize];
        let mut buttons = self.buttons;
        buttons[PadButton::DPadLeft.index()] |= a(axis::HAT_X) < -0.5;
        buttons[PadButton::DPadRight.index()] |= a(axis::HAT_X) > 0.5;
        buttons[PadButton::DPadUp.index()] |= a(axis::HAT_Y) < -0.5;
        buttons[PadButton::DPadDown.index()] |= a(axis::HAT_Y) > 0.5;
        let right = if a(axis::Z) == 0.0 && a(axis::RZ) == 0.0 {
            [a(axis::RX), -a(axis::RY)]
        } else {
            [a(axis::Z), -a(axis::RZ)]
        };
        let pull = |button: PadButton, first: u32, second: u32| {
            let pulled = a(first).max(a(second)).clamp(0.0, 1.0);
            if pulled == 0.0 && self.buttons[button.index()] {
                1.0
            } else {
                pulled
            }
        };
        let triggers = [
            pull(PadButton::LeftTrigger, axis::LTRIGGER, axis::BRAKE),
            pull(PadButton::RightTrigger, axis::RTRIGGER, axis::GAS),
        ];
        buttons[PadButton::LeftTrigger.index()] = false;
        buttons[PadButton::RightTrigger.index()] = false;
        PadState {
            connected: self.connected,
            buttons,
            left: [a(axis::X), -a(axis::Y)],
            right,
            triggers,
            name: self.name.clone().unwrap_or_else(|| "Controller".to_owned()),
            kind: PadKind::detect(self.name.as_deref().unwrap_or(""), self.vendor),
            hands: false,
        }
    }
}

#[derive(Default)]
struct Pad {
    reading: Reading,
    /// The devices that have shown themselves pads (an axis, or a pad
    /// button): their arrow keys are the D-pad's.
    devices: HashSet<DeviceId>,
}

thread_local! {
    static PAD: RefCell<Pad> = RefCell::new(Pad::default());
}

/// **A window event, if it is a pad's**: its buttons taken, and `true` so
/// the handler skips the event (the toolkit and the game's keys never see a
/// pad's key). Anything else is `false` and goes on as before.
pub fn window_event(event: &WindowEvent) -> bool {
    let WindowEvent::KeyboardInput {
        device_id, event, ..
    } = event
    else {
        return false;
    };
    let held = event.state.is_pressed();
    PAD.with(|pad| {
        let mut pad = pad.borrow_mut();
        let button = match event.physical_key {
            PhysicalKey::Unidentified(NativeKeyCode::Android(code))
                if button_of(code, false).is_some() =>
            {
                meet(&mut pad, *device_id);
                button_of(code, pad.reading.nintendo())
            }
            PhysicalKey::Code(code) if pad.devices.contains(device_id) => dpad_of(code),
            _ => None,
        };
        let Some(button) = button else {
            return false;
        };
        pad.reading.button(button, held);
        true
    })
}

/// A device event: a pad's axis.
pub fn device_event(device_id: DeviceId, event: &DeviceEvent) {
    let DeviceEvent::Motion { axis, value } = event else {
        return;
    };
    PAD.with(|pad| {
        let mut pad = pad.borrow_mut();
        meet(&mut pad, device_id);
        #[allow(clippy::cast_possible_truncation)]
        pad.reading.axis(*axis, *value as f32);
    });
}

/// **A device that has shown itself a pad**: remembered (its arrow keys are
/// the D-pad's from now on), and the first time asked its name and vendor,
/// said once on the console.
fn meet(pad: &mut Pad, device_id: DeviceId) {
    if !pad.devices.insert(device_id) {
        return;
    }
    let number = device_number(&device_id);
    match number.and_then(identify) {
        Some((name, vendor)) => {
            println!(
                "pad: {name} (vendor {vendor:04x}, Android device {}){} on Android, its buttons as keys and its axes as motion",
                number.unwrap_or_default(),
                if vendor == NINTENDO_VENDOR {
                    ", Nintendo's face buttons by position"
                } else {
                    ""
                }
            );
            pad.reading.name = Some(name);
            pad.reading.vendor = Some(vendor);
        }
        None => println!(
            "pad: a controller on Android (device {number:?}; its name and vendor not read), its buttons as keys and its axes as motion"
        ),
    }
}

/// **Android's device id inside winit's `DeviceId`**, which keeps it private:
/// read from its debug form, `DeviceId(DeviceId(6))`.
fn device_number(device_id: &DeviceId) -> Option<i32> {
    number_in(&format!("{device_id:?}"))
}

/// The last whole number in `text`, a sign kept.
fn number_in(text: &str) -> Option<i32> {
    let end = text.rfind(|c: char| c.is_ascii_digit())? + 1;
    let start = text[..end]
        .rfind(|c: char| !(c.is_ascii_digit() || c == '-'))
        .map_or(0, |i| i + 1);
    text[start..end].parse().ok()
}

/// **The pad's name and vendor** from Android's `InputDevice`, through JNI
/// (the activity's Java VM, on this thread, which android-activity already
/// attached). `None` where Java does not answer.
#[cfg(target_os = "android")]
fn identify(number: i32) -> Option<(String, u16)> {
    use jni::objects::{JString, JValue};
    let app = crate::android::app();
    // SAFETY: the pointer is the activity's JavaVM, valid for the process.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let mut ask = || -> jni::errors::Result<Option<(String, u16)>> {
        let device = env
            .call_static_method(
                "android/view/InputDevice",
                "getDevice",
                "(I)Landroid/view/InputDevice;",
                &[JValue::Int(number)],
            )?
            .l()?;
        if device.is_null() {
            return Ok(None);
        }
        let vendor = env.call_method(&device, "getVendorId", "()I", &[])?.i()?;
        let name: JString = env
            .call_method(&device, "getName", "()Ljava/lang/String;", &[])?
            .l()?
            .into();
        let name: String = env.get_string(&name)?.into();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Ok(Some((name, vendor as u16)))
    };
    let answer = ask();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    answer.ok().flatten()
}

/// Off Android there is no `InputDevice` to ask.
#[cfg(not(target_os = "android"))]
fn identify(_number: i32) -> Option<(String, u16)> {
    None
}

/// The pad as `pad.rs`'s second source.
struct AndroidPad;

impl crate::pad::PadSource for AndroidPad {
    fn poll(&mut self) -> PadState {
        PAD.with(|pad| pad.borrow().reading.state())
    }
}

/// **Make the Android pad the pad layer's second source** (gilrs, the
/// first, reads nothing on Android). Called once, before the shell starts.
pub fn install() {
    crate::pad::set_second_source(Some(Box::new(AndroidPad)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Xbox-style pad's codes are its positions: `BUTTON_A`, 96, is the
    /// bottom button and selects.
    #[test]
    fn the_buttons_are_by_position() {
        assert_eq!(button_of(96, false), Some(PadButton::South));
        assert_eq!(button_of(97, false), Some(PadButton::East));
        assert_eq!(button_of(99, false), Some(PadButton::West));
        assert_eq!(button_of(100, false), Some(PadButton::North));
        assert_eq!(button_of(102, false), Some(PadButton::LeftBumper));
        assert_eq!(button_of(105, false), Some(PadButton::RightTrigger));
        assert_eq!(button_of(108, false), Some(PadButton::Menu));
        assert_eq!(button_of(4, false), None, "Back is the system's");
    }

    /// **The Pro Controller as the phone saw it** (2026-11-27): its A (the
    /// right button) sends `BUTTON_A`, 96, its B (the bottom) 97, its X (the
    /// top) 99, its Y (the left) 100. By position, B selects and A goes back
    /// (the owner's word); the shoulders are the same on every pad.
    #[test]
    fn nintendos_labels_become_positions() {
        assert_eq!(button_of(97, true), Some(PadButton::South));
        assert_eq!(button_of(96, true), Some(PadButton::East));
        assert_eq!(button_of(99, true), Some(PadButton::North));
        assert_eq!(button_of(100, true), Some(PadButton::West));
        assert_eq!(button_of(104, true), Some(PadButton::LeftTrigger));
        let reading = Reading {
            vendor: Some(NINTENDO_VENDOR),
            ..Reading::default()
        };
        assert!(reading.nintendo());
    }

    /// Android's device number out of winit's debug form, as the phone
    /// printed it (`MERCS_INPUT_LOG`, 2026-11-27).
    #[test]
    fn the_device_number_is_read_from_its_debug_form() {
        assert_eq!(number_in("DeviceId(DeviceId(6))"), Some(6));
        assert_eq!(number_in("DeviceId(DeviceId(-1))"), Some(-1));
        assert_eq!(number_in("DeviceId(DeviceId(12))"), Some(12));
        assert_eq!(number_in("DeviceId"), None);
    }

    /// Sticks up positive, the right stick on Z and RZ, a hat as the D-pad,
    /// a digital trigger fully pulled.
    #[test]
    fn a_reading_is_the_pad_layers_state() {
        let mut reading = Reading::default();
        reading.axis(axis::X, 0.5);
        reading.axis(axis::Y, -1.0);
        reading.axis(axis::Z, -0.25);
        reading.axis(axis::RZ, 0.75);
        reading.axis(axis::HAT_Y, -1.0);
        reading.button(PadButton::RightTrigger, true);
        let state = reading.state();
        assert!(state.connected);
        assert_eq!(state.left, [0.5, 1.0]);
        assert_eq!(state.right, [-0.25, -0.75]);
        assert!(state.held(PadButton::DPadUp));
        assert!(!state.held(PadButton::DPadDown));
        assert_eq!(state.triggers, [0.0, 1.0]);
        assert!(state.held(PadButton::RightTrigger));
    }

    /// A pad whose right stick is RX and RY reads it there.
    #[test]
    fn the_right_stick_may_be_rx_and_ry() {
        let mut reading = Reading::default();
        reading.axis(axis::RX, 1.0);
        reading.axis(axis::RY, 0.5);
        assert_eq!(reading.state().right, [1.0, -0.5]);
    }
}
