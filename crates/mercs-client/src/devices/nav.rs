//! **The shell navigated by a flight device** (ADR 0110, phase 5): a stick's
//! hat moves the focus as the pad's D-pad does, its first button accepts and
//! its second goes back, through the pad's own path
//! (`MenuRepeat::steps_with`, then `UiHost::push_pad_step` in the shell and
//! the mission menu's keys in flight).
//!
//! - **Which controls.** Any hat on any device SDL reads moves; the first off
//!   centre is the one held (the hat look's rule, `head_look::look_hat`), a
//!   diagonal stepping its vertical part as the pad's D-pad does. Button 0
//!   ([`ACCEPT_BUTTON`], Windows' "button 1", a stick's trigger) accepts and
//!   button 1 ([`BACK_BUTTON`], a stick's thumb button) goes back, as a pad's
//!   A and B. The main axes do not step: a snapshot does not say which axes
//!   are sprung to a centre, and a throttle's lever or a pedal's toe brake
//!   rests at one end of its travel, which reads as full deflection.
//! - **Edges, not levels.** A button is a press when it goes down; the hat's
//!   direction is a level that the pad's repeat turns into one step and,
//!   held, the pad's repeat. Every device is one source: the direction held
//!   is the first device's, so two devices pushing at once step once.
//! - **What is held at a handover is let go until released** ([`Latch`], the
//!   pad's `HandoverLatch` for snapshots): a device first seen, a menu
//!   opening, the Controls page's wait for a control ending. And in flight
//!   ([`FlightHandover`]) the mission menu closing and the mission's first
//!   frame, so the trigger that took Resume or LAUNCH does not also fire.

use std::collections::BTreeMap;

use super::{DeviceSnapshot, Hat};
use crate::pad_bindings::MenuNav;

/// The button that accepts, on every device: SDL's first.
pub const ACCEPT_BUTTON: usize = 0;
/// The button that goes back: SDL's second.
pub const BACK_BUTTON: usize = 1;

/// **What the flight devices ask of a menu this frame**: the direction a hat
/// holds, and whether the accept and back buttons went down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MenuInput {
    pub held: Option<MenuNav>,
    pub accept: bool,
    pub back: bool,
}

/// The menu direction a hat holds: a diagonal its vertical part.
#[must_use]
pub fn hat_step(hat: Hat) -> Option<MenuNav> {
    match hat {
        Hat::Centre => None,
        Hat::North | Hat::NorthEast | Hat::NorthWest => Some(MenuNav::Up),
        Hat::South | Hat::SouthEast | Hat::SouthWest => Some(MenuNav::Down),
        Hat::West => Some(MenuNav::Left),
        Hat::East => Some(MenuNav::Right),
    }
}

/// The controls of one device let go until released.
#[derive(Debug, Clone, Default)]
struct Swallowed {
    buttons: Vec<bool>,
    hats: Vec<bool>,
}

/// **What is held when a device changes hands is let go until it is
/// released**: a swallowed button reads as up and a swallowed hat as centred
/// until the device itself reports them so, and they are then the player's
/// again. The axes pass through (a throttle held across a menu is meant).
#[derive(Debug, Clone, Default)]
pub struct Latch {
    swallowed: BTreeMap<String, Swallowed>,
    whole_next_frame: bool,
}

impl Latch {
    /// Swallow everything held in the next frame seen.
    pub fn swallow_next_frame(&mut self) {
        self.whole_next_frame = true;
    }

    /// Swallow every button and hat `device` holds.
    pub fn swallow(&mut self, device: &DeviceSnapshot) {
        let entry = self.swallowed.entry(device.identity.clone()).or_default();
        entry.buttons.resize(device.buttons.len(), false);
        entry.hats.resize(device.hats.len(), false);
        for (swallowed, held) in entry.buttons.iter_mut().zip(&device.buttons) {
            *swallowed |= *held;
        }
        for (swallowed, hat) in entry.hats.iter_mut().zip(&device.hats) {
            *swallowed |= *hat != Hat::Centre;
        }
    }

    /// `devices` as the layer should see them.
    #[must_use]
    pub fn filter(&mut self, devices: &[DeviceSnapshot]) -> Vec<DeviceSnapshot> {
        self.swallowed
            .retain(|identity, _| devices.iter().any(|d| d.identity == *identity));
        if std::mem::take(&mut self.whole_next_frame) {
            for device in devices {
                self.swallow(device);
            }
        }
        devices
            .iter()
            .map(|device| {
                let mut seen = device.clone();
                if let Some(swallowed) = self.swallowed.get_mut(&device.identity) {
                    for (i, latched) in swallowed.buttons.iter_mut().enumerate() {
                        match seen.buttons.get_mut(i) {
                            Some(held) if *latched && *held => *held = false,
                            _ => *latched = false,
                        }
                    }
                    for (i, latched) in swallowed.hats.iter_mut().enumerate() {
                        match seen.hats.get_mut(i) {
                            Some(hat) if *latched && *hat != Hat::Centre => *hat = Hat::Centre,
                            _ => *latched = false,
                        }
                    }
                }
                seen
            })
            .collect()
    }
}

/// **The devices' half of a menu's input**: the latch, each device's last
/// reading (for the buttons' edges), and whether the last frame was muted.
#[derive(Debug, Clone, Default)]
pub struct Nav {
    latch: Latch,
    before: Vec<DeviceSnapshot>,
    was_muted: bool,
}

impl Nav {
    /// **This frame's devices as menu input.** `muted` while the devices are
    /// not the menu's (the Controls page listening for a control to bind,
    /// the twin question up, the window not in front, the mission menu
    /// closed): nothing is asked then, everything held is swallowed until
    /// released, and so is the frame after, so the control that ended the
    /// wait (the button bound, the trigger that answered) is no step. A
    /// device first seen has what it holds swallowed too: it was held before
    /// any menu could see it go down.
    pub fn read(&mut self, devices: &[DeviceSnapshot], muted: bool) -> MenuInput {
        let muted = std::mem::replace(&mut self.was_muted, muted) || muted;
        if muted {
            self.latch.swallow_next_frame();
        }
        for device in devices {
            if !self.before.iter().any(|b| b.identity == device.identity) {
                self.latch.swallow(device);
            }
        }
        let now = self.latch.filter(devices);
        let input = if muted {
            MenuInput::default()
        } else {
            let pressed = |button: usize| {
                now.iter().any(|device| {
                    device.buttons.get(button).copied().unwrap_or(false)
                        && !self
                            .before
                            .iter()
                            .find(|b| b.identity == device.identity)
                            .and_then(|b| b.buttons.get(button).copied())
                            .unwrap_or(true)
                })
            };
            MenuInput {
                held: hat_step(crate::head_look::look_hat(&now)),
                accept: pressed(ACCEPT_BUTTON),
                back: pressed(BACK_BUTTON),
            }
        };
        self.before = now;
        input
    }
}

/// **The flight's devices across the mission menu**: what the bindings and
/// the hat's look see. A button or hat held when the menu closes (the
/// trigger that took Resume) is let go until released, and so is whatever a
/// live device holds on the mission's first frame (the trigger that took
/// LAUNCH); a script has no hand on it, so plays as written.
#[derive(Debug, Clone, Default)]
pub struct FlightHandover {
    latch: Latch,
    menu_open: bool,
    started: bool,
}

impl FlightHandover {
    /// The devices for this frame's bindings and look; `menu_open` whether
    /// the mission menu is up now, `live` whether they are the live devices
    /// (else a script's).
    #[must_use]
    pub fn devices(
        &mut self,
        devices: &[DeviceSnapshot],
        menu_open: bool,
        live: bool,
    ) -> Vec<DeviceSnapshot> {
        let closed = std::mem::replace(&mut self.menu_open, menu_open) && !menu_open;
        let first = !std::mem::replace(&mut self.started, true);
        if closed || (first && live) {
            self.latch.swallow_next_frame();
        }
        self.latch.filter(devices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceKind;
    use crate::pad::PadState;
    use crate::pad_bindings::MenuRepeat;

    const FRAME: f32 = 1.0 / 60.0;

    fn stick(identity: &str) -> DeviceSnapshot {
        DeviceSnapshot {
            identity: identity.to_owned(),
            name: "vJoy Device".to_owned(),
            kind: DeviceKind::Unknown,
            vendor: Some(0x1234),
            product: Some(0xBEAD),
            axes: vec![0.0; 4],
            buttons: vec![false; 12],
            hats: vec![Hat::Centre],
        }
    }

    fn hat(device: &DeviceSnapshot, hat: Hat) -> DeviceSnapshot {
        let mut device = device.clone();
        device.hats[0] = hat;
        device
    }

    fn button(device: &DeviceSnapshot, index: usize, held: bool) -> DeviceSnapshot {
        let mut device = device.clone();
        device.buttons[index] = held;
        device
    }

    /// The steps a run of frames gives in the shell with no pad: each frame
    /// the devices, whether the devices were muted.
    fn steps(frames: &[(Vec<DeviceSnapshot>, bool)]) -> Vec<Vec<MenuNav>> {
        let mut nav = Nav::default();
        let mut repeat = MenuRepeat::default();
        let pad = PadState::default();
        frames
            .iter()
            .map(|(devices, muted)| {
                let input = nav.read(devices, *muted);
                repeat.steps_with(&pad, &pad, FRAME, &input)
            })
            .collect()
    }

    fn flat(steps: &[Vec<MenuNav>]) -> Vec<MenuNav> {
        steps.iter().flatten().copied().collect()
    }

    /// **A hat push is one step**: held for half the repeat's delay it steps
    /// once, on the frame it went down, whatever the frames between.
    #[test]
    fn a_hat_push_is_one_step() {
        let rest = stick("a");
        let down = hat(&rest, Hat::South);
        let mut frames = vec![(vec![rest.clone()], false)];
        frames.extend((0..12).map(|_| (vec![down.clone()], false)));
        frames.push((vec![rest.clone()], false));
        frames.push((vec![hat(&rest, Hat::North)], false));
        frames.push((vec![rest], false));
        let got = steps(&frames);
        assert_eq!(got[1], [MenuNav::Down]);
        assert_eq!(flat(&got), [MenuNav::Down, MenuNav::Up]);
        // A diagonal steps its vertical part; left and right are their own.
        assert_eq!(hat_step(Hat::SouthWest), Some(MenuNav::Down));
        assert_eq!(hat_step(Hat::NorthEast), Some(MenuNav::Up));
        assert_eq!(hat_step(Hat::West), Some(MenuNav::Left));
        assert_eq!(hat_step(Hat::East), Some(MenuNav::Right));
    }

    /// **A held hat repeats as the pad's D-pad does**: a step on the push,
    /// then after the pause one every repeat, for the same frames the pad's
    /// D-pad held as long gives.
    #[test]
    fn a_held_hat_repeats_as_the_pads_dpad() {
        let rest = stick("a");
        let down = hat(&rest, Hat::South);
        // A second at 60 frames: the push, then the repeat from 0.4 s every
        // 0.12 s (0.4, 0.52, 0.64, 0.76, 0.88, 1.0 less a frame's rounding).
        let mut frames = vec![(vec![rest], false)];
        frames.extend((0..60).map(|_| (vec![down.clone()], false)));
        let stick_steps = steps(&frames);
        let mut pad_repeat = MenuRepeat::default();
        let mut pad_before = PadState {
            connected: true,
            ..PadState::default()
        };
        let mut pad_steps = vec![pad_repeat.steps(&pad_before, &pad_before, FRAME)];
        for _ in 0..60 {
            let mut now = pad_before.clone();
            now.buttons[crate::pad::PadButton::DPadDown.index()] = true;
            pad_steps.push(pad_repeat.steps(&now, &pad_before, FRAME));
            pad_before = now;
        }
        assert_eq!(stick_steps, pad_steps);
        let count = flat(&stick_steps).len();
        assert!((5..=7).contains(&count), "{count} steps in a second held");
        assert!(flat(&stick_steps).iter().all(|s| *s == MenuNav::Down));
    }

    /// **The buttons are edges**: the trigger accepts once a press however
    /// long it is held, the thumb button goes back; other buttons do nothing.
    #[test]
    fn the_trigger_accepts_and_the_thumb_button_goes_back_once_a_press() {
        let rest = stick("a");
        let trigger = button(&rest, ACCEPT_BUTTON, true);
        let thumb = button(&rest, BACK_BUTTON, true);
        let mut frames = vec![(vec![rest.clone()], false)];
        frames.extend((0..40).map(|_| (vec![trigger.clone()], false)));
        frames.push((vec![rest.clone()], false));
        frames.push((vec![thumb], false));
        frames.push((vec![rest.clone()], false));
        frames.push((vec![button(&rest, 5, true)], false));
        assert_eq!(flat(&steps(&frames)), [MenuNav::Accept, MenuNav::Back]);
    }

    /// **Two devices pushing at once step once**, and a device beside the
    /// pad: the direction held is one, whichever holds it, and an accept on
    /// two the same frame is one Accept.
    #[test]
    fn two_devices_pushing_at_once_do_not_double_step() {
        let (a, b) = (stick("a"), stick("b"));
        let both_down = vec![hat(&a, Hat::South), hat(&b, Hat::South)];
        let both_accept = vec![button(&a, 0, true), button(&b, 0, true)];
        let frames = vec![
            (vec![a.clone(), b.clone()], false),
            (both_down.clone(), false),
            (both_down, false),
            // The first device lets go while the second still holds: the same
            // direction held, so no new step.
            (vec![a.clone(), hat(&b, Hat::South)], false),
            (vec![a.clone(), b.clone()], false),
            (both_accept, false),
            (vec![a.clone(), b.clone()], false),
        ];
        assert_eq!(flat(&steps(&frames)), [MenuNav::Down, MenuNav::Accept]);
        // The pad's D-pad and a hat down together: one step.
        let mut nav = Nav::default();
        let mut repeat = MenuRepeat::default();
        let rest_pad = PadState {
            connected: true,
            ..PadState::default()
        };
        let input = nav.read(std::slice::from_ref(&a), false);
        assert!(
            repeat
                .steps_with(&rest_pad, &rest_pad, FRAME, &input)
                .is_empty()
        );
        let mut pad_down = rest_pad.clone();
        pad_down.buttons[crate::pad::PadButton::DPadDown.index()] = true;
        pad_down.buttons[crate::pad::PadButton::South.index()] = true;
        let input = nav.read(&[button(&hat(&a, Hat::South), 0, true)], false);
        assert_eq!(
            repeat.steps_with(&pad_down, &rest_pad, FRAME, &input),
            [MenuNav::Down, MenuNav::Accept]
        );
    }

    /// **A device's controls held at a handover are no step**: a device seen
    /// for the first time with its trigger down and its hat pushed (the
    /// shell starting after a mission with the trigger still held) steps
    /// nothing until they are let go and pressed again.
    #[test]
    fn what_a_device_holds_when_first_seen_is_let_go_until_released() {
        let rest = stick("a");
        let held = button(&hat(&rest, Hat::South), ACCEPT_BUTTON, true);
        let frames = vec![
            (vec![held.clone()], false),
            (vec![held.clone()], false),
            (vec![rest.clone()], false),
            (vec![held], false),
        ];
        let got = steps(&frames);
        assert!(got[0].is_empty() && got[1].is_empty(), "{got:?}");
        assert_eq!(got[3], [MenuNav::Down, MenuNav::Accept]);
    }

    /// **A device being bound on the Controls page does not navigate it**:
    /// while the page listens, the hat that is bound steps nothing, nor on
    /// the frame the wait ends, nor while it is still held after; let go and
    /// pushed again, it steps.
    #[test]
    fn a_device_being_bound_does_not_navigate_the_page() {
        use crate::controls_page::Page;
        use crate::devices::bindings::{Action, Control, HatDirection, LookAction};
        let rest = stick("a");
        let down = hat(&rest, Hat::South);
        let mut page = Page::default();
        page.open = true;
        page.flight.view = crate::controls_page::View::FlightDevices;
        page.take_devices(vec![rest.clone()]);
        page.bind_by_moving(Action::Look(LookAction::LookDown));
        let mut nav = Nav::default();
        let mut repeat = MenuRepeat::default();
        let pad = PadState::default();
        let mut got = Vec::new();
        for devices in [
            vec![rest.clone()],
            vec![down.clone()],
            vec![down.clone()],
            vec![down.clone()],
            vec![rest.clone()],
            vec![down.clone()],
        ] {
            // The shell's order: the page's listening read before the page
            // takes the pass's devices.
            let input = nav.read(&devices, page.listening());
            page.take_devices(devices);
            got.push(repeat.steps_with(&pad, &pad, FRAME, &input));
        }
        assert!(
            page.controls
                .bindings
                .iter()
                .any(|b| b.control == Control::Hat(0, HatDirection::South)),
            "the hat was bound: {:?}",
            page.controls.bindings
        );
        assert_eq!(flat(&got[..5]), []);
        assert_eq!(got[5], [MenuNav::Down]);
    }

    /// **The trigger that accepted BIND binds when it is pressed again**:
    /// the wait began with it held, and a control held at the start used to
    /// read as never moving.
    #[test]
    fn the_trigger_that_accepted_bind_can_be_bound() {
        use crate::controls_page::Page;
        use crate::devices::bindings::{Action, Control};
        use crate::pad_bindings::PadAction;
        let rest = stick("a");
        let trigger = button(&rest, ACCEPT_BUTTON, true);
        let mut page = Page::default();
        page.open = true;
        page.take_devices(vec![trigger.clone()]);
        page.bind_by_moving(Action::Pad(PadAction::Fire));
        page.take_devices(vec![trigger.clone()]);
        assert!(
            page.flight.capture.is_some(),
            "held from the start: no move"
        );
        page.take_devices(vec![rest]);
        assert!(page.flight.capture.is_some(), "a release binds nothing");
        page.take_devices(vec![trigger]);
        assert!(page.flight.capture.is_none());
        assert!(
            page.controls
                .bindings
                .iter()
                .any(|b| b.control == Control::Button(ACCEPT_BUTTON)
                    && b.action == Action::Pad(PadAction::Fire))
        );
    }

    /// **The accept edge does not reach the flight**: the trigger bound to
    /// Fire takes Resume in the mission menu and is still held on the frames
    /// after it closes; the bindings see it let go until it is released, and
    /// it fires on the next press. On the mission's first frame likewise
    /// (the trigger that took LAUNCH), for live devices.
    #[test]
    fn the_accept_that_resumes_does_not_fire() {
        use crate::devices::bindings::{Action, Binder, Binding, Bindings, Control};
        use crate::pad_bindings::PadAction;
        let rest = stick("a");
        let trigger = button(&rest, ACCEPT_BUTTON, true);
        let binder = || {
            Binder::new(Bindings {
                list: vec![Binding::new(
                    "a",
                    Control::Button(ACCEPT_BUTTON),
                    Action::Pad(PadAction::Fire),
                )],
            })
        };
        // The mission menu up, the trigger pressed (its Accept), the menu
        // closing on it, the trigger held three frames more, let go, pressed.
        let mut handover = FlightHandover::default();
        let mut binder_a = binder();
        let mut nav = Nav::default();
        let mut fired = Vec::new();
        let mut accepted = Vec::new();
        for (devices, menu_open) in [
            (&rest, false),
            (&rest, true),
            (&trigger, true),
            (&trigger, false),
            (&trigger, false),
            (&trigger, false),
            (&rest, false),
            (&trigger, false),
        ] {
            let seen = handover.devices(std::slice::from_ref(devices), menu_open, true);
            let frame = binder_a.frame(&seen);
            // `read_devices`: nothing while the menu is up.
            fired.push(frame.fire && !menu_open);
            accepted.push(nav.read(std::slice::from_ref(devices), !menu_open).accept);
        }
        assert_eq!(
            fired,
            [false, false, false, false, false, false, false, true]
        );
        assert_eq!(
            accepted,
            [false, false, true, false, false, false, false, false]
        );
        // The mission's first frame with the trigger held: a live device's
        // is let go until released; a script's plays.
        for (live, first) in [(true, false), (false, true)] {
            let mut handover = FlightHandover::default();
            let mut binder_b = binder();
            let fire = |h: &mut FlightHandover, b: &mut Binder, d: &DeviceSnapshot| {
                b.frame(&h.devices(std::slice::from_ref(d), false, live))
                    .fire
            };
            assert_eq!(fire(&mut handover, &mut binder_b, &trigger), first);
            assert_eq!(fire(&mut handover, &mut binder_b, &trigger), first);
            assert!(!fire(&mut handover, &mut binder_b, &rest));
            assert!(fire(&mut handover, &mut binder_b, &trigger));
        }
    }

    /// **The hat's glances in flight do not move the mission menu's focus
    /// behind the scenes**: muted while the menu is closed, and a hat held
    /// as it opens steps nothing until it is let go and pushed again.
    #[test]
    fn a_glance_in_flight_moves_no_hidden_menu() {
        let rest = stick("a");
        let down = hat(&rest, Hat::South);
        let frames = vec![
            (vec![rest.clone()], true),
            (vec![down.clone()], true),
            (vec![down.clone()], true),
            // The menu opens with the glance still held.
            (vec![down.clone()], false),
            (vec![down.clone()], false),
            (vec![rest.clone()], false),
            (vec![down], false),
        ];
        let got = steps(&frames);
        assert_eq!(flat(&got[..6]), []);
        assert_eq!(got[6], [MenuNav::Down]);
    }
}
