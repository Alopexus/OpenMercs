//! **The throttle keys through zero** (Options, *Keyboard & mouse*; off
//! unless the player turns it on): throttle down held slows to a stop and
//! waits there, and pressed again backs up, faster the longer it is held;
//! throttle up comes back the same way. Throttle up always means ahead and
//! throttle down always means back, whatever turned the Mech round.
//!
//! **Input, and nothing under it.** The simulation is given what it always
//! was, a throttle of `0..=1` and the reverse channel ([`super::Keys`],
//! [`super::Aim`]): this only chooses them. The original's lever stops at
//! zero and its reverse is a switch of its own (`GAMEKEY.MAP`,
//! `REVERSE_DIRECTION`), which is what the setting off keeps, in both
//! presets.

use super::{Aim, Keys, THROTTLE_KEY_FULL_SCALES_PER_SECOND};
use crate::devices::bindings::DeviceFrame;
use crate::pad_bindings::PadFrame;
use mercs_sim::movement::{CLASSIC_CENTRED_DEAD_ZONE, CLASSIC_THROTTLE_FULL_SCALE};

/// The lever's share under which a Mech stands still: the drive's own dead
/// zone, a thirty-second of the way. A lever this close to zero is at zero
/// to the pilot.
const STANDING: f32 = CLASSIC_CENTRED_DEAD_ZONE / CLASSIC_THROTTLE_FULL_SCALE;

/// **What the setting keeps of the lever**, beside the reverse latch.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ThroughZero {
    /// The reverse latch was set by the throttle keys, so the lever stands
    /// below zero: whatever asks for ahead takes it off. A latch set by
    /// *Toggle reverse* or a lever's reverse zone is not this.
    pub(super) astern: bool,
    /// Throttle up, and throttle down, held since it brought the lever to
    /// zero: it moves nothing until it is let go and pressed again.
    up_waits: bool,
    down_waits: bool,
    /// The same for a stick pushed ahead.
    stick_waits: bool,
}

impl Keys {
    /// The keys let go, and the direction kept: the window left, a menu or
    /// the chat opened.
    pub(super) fn released(self) -> Self {
        Self {
            reverse: self.reverse,
            through_zero: ThroughZero {
                astern: self.through_zero.astern,
                ..ThroughZero::default()
            },
            ..Self::default()
        }
    }

    /// **The throttle keys, for a frame**: the lever moved by them through
    /// zero where the setting is `on`, and the keys [`Aim::advance`] is to
    /// read, `read` without the two spent here. Off, `read` as it is.
    pub(super) fn throttle_through_zero(
        &mut self,
        on: bool,
        read: Keys,
        aim: &mut Aim,
        seconds: f32,
    ) -> Keys {
        if !on {
            return read;
        }
        self.move_lever(&mut aim.throttle, seconds);
        Keys {
            throttle_up: false,
            throttle_down: false,
            ..read
        }
    }

    fn move_lever(&mut self, lever: &mut f32, seconds: f32) {
        self.through_zero.up_waits &= self.throttle_up;
        self.through_zero.down_waits &= self.throttle_down;
        // Forward or Reverse held has the Mech, and leaves a lever below
        // zero at a stop, as Reverse has always left one above it.
        let (ahead, astern) = self.throttle_keys();
        if self.through_zero.astern && (ahead || astern) {
            self.stand(lever);
            self.through_zero.up_waits = self.throttle_up;
        }
        // Reverse held, the rear jet too: throttle down on the same key
        // must not leave the lever backing up once it is let go.
        self.through_zero.down_waits |= self.back && self.throttle_down;
        let up = self.throttle_up && !self.through_zero.up_waits;
        let down = self.throttle_down && !self.through_zero.down_waits;
        if up == down {
            return;
        }
        // The lever as one line, back below zero and ahead above it.
        let way = if up { 1.0 } else { -1.0 };
        let from = if self.reverse { -*lever } else { *lever };
        let to = (from + way * THROTTLE_KEY_FULL_SCALES_PER_SECOND * seconds).clamp(-1.0, 1.0);
        if from * way < -STANDING && to * way >= -STANDING {
            if self.reverse {
                self.stand(lever);
            }
            *lever = 0.0;
            self.through_zero.up_waits |= up;
            self.through_zero.down_waits |= down;
            return;
        }
        *lever = to.abs();
        self.reverse = to < 0.0;
        self.through_zero.astern = self.reverse;
    }

    /// The lever at zero and out of reverse. What thrust the drive's ramp
    /// still has keeps its way until it is spent
    /// ([`Keys::coast_from_reverse`]), so a stop is not a step ahead.
    fn stand(&mut self, lever: &mut f32) {
        *lever = 0.0;
        self.ahead();
        self.braking_from_reverse = true;
    }

    /// Out of a reverse the throttle keys set, the lever where it is.
    fn ahead(&mut self) {
        self.reverse = false;
        self.through_zero.astern = false;
    }

    /// *Full stop* pressed, or the Mech destroyed: a lever below zero is at
    /// zero.
    pub(super) fn stop_astern(&mut self, aim: &mut Aim) {
        if self.through_zero.astern {
            self.stand(&mut aim.throttle);
        }
    }

    /// The autopilot has the lever, which it only ever drives ahead by.
    pub(super) fn autopilot_took_the_lever(&mut self) {
        if self.through_zero.astern {
            self.ahead();
        }
    }

    /// The reverse latch set by a control of its own, *Toggle reverse* or a
    /// flight lever's reverse zone.
    pub(super) fn set_reverse(&mut self, reverse: bool) {
        self.reverse = reverse;
        self.through_zero.astern = false;
    }

    /// **Before the sticks and levers move the held throttle**: a lever the
    /// keys took below zero is turned over for them, so a stick pushed
    /// ahead slows the Mech and one pulled back backs it up faster; a
    /// flight lever that moved says where the throttle is, and a stick
    /// held ahead whose spring is the speed takes the lever to zero.
    pub(super) fn before_sticks(
        &mut self,
        aim: &mut Aim,
        touch: (&PadFrame, bool),
        pad: &PadFrame,
        devices: &DeviceFrame,
    ) -> Sticks {
        let of = |frame: &PadFrame| {
            if frame.connected {
                frame.throttle_rate
            } else {
                0.0
            }
        };
        let rate = of(touch.0) + of(pad) + devices.throttle_rate;
        self.through_zero.stick_waits &= rate > 0.0;
        if self.through_zero.astern {
            let held = |frame: &PadFrame| frame.connected && frame.throttle_level > Some(0.0);
            if devices.throttle_set.is_some() {
                self.ahead();
            } else if held(pad) || (held(touch.0) && !touch.1) {
                self.stand(&mut aim.throttle);
            }
        }
        let sticks = Sticks {
            turned: self.through_zero.astern && (rate != 0.0 || devices.throttle_step != 0.0),
            ahead: rate + devices.throttle_step > 0.0,
            held: rate > 0.0,
        };
        if sticks.turned {
            aim.throttle = 1.0 - aim.throttle;
        }
        sticks
    }

    /// **After them**: the lever turned back, and a stick that brought it
    /// to zero waiting to be let go.
    pub(super) fn after_sticks(&mut self, sticks: Sticks, aim: &mut Aim) {
        if sticks.turned {
            aim.throttle = 1.0 - aim.throttle;
            if sticks.ahead && aim.throttle <= STANDING {
                self.stand(&mut aim.throttle);
                self.through_zero.stick_waits = sticks.held;
            }
        } else if self.through_zero.stick_waits {
            aim.throttle = 0.0;
        }
    }
}

/// What [`Keys::before_sticks`] found, for [`Keys::after_sticks`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Sticks {
    turned: bool,
    ahead: bool,
    held: bool,
}

impl ThroughZero {
    /// A throttle key pressed: it no longer waits.
    pub(super) fn pressed(&mut self, up: bool) {
        if up {
            self.up_waits = false;
        } else {
            self.down_waits = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlightCommand, KeyCode, merge_devices, merge_pad};
    use super::*;
    use mercs_app::input::ActionState;

    /// A pilot's desk: the frame's order in [`super::super::App`]'s redraw,
    /// from the keys and the sticks to the actions the simulation is given.
    struct Desk {
        on: bool,
        keys: Keys,
        aim: Aim,
        pad: PadFrame,
        touch: (PadFrame, bool),
        devices: DeviceFrame,
    }

    impl Desk {
        fn new(on: bool) -> Self {
            Self {
                on,
                keys: Keys::default(),
                aim: Aim::default(),
                pad: PadFrame::default(),
                touch: (PadFrame::default(), false),
                devices: DeviceFrame::default(),
            }
        }

        fn frame(&mut self, seconds: f32, commanded: f32) -> ActionState {
            let read = self
                .keys
                .throttle_through_zero(self.on, self.keys, &mut self.aim, seconds);
            self.aim.advance(read, (0.0, 0.0), seconds, 90.0, 90.0);
            let touch = (&self.touch.0, self.touch.1);
            let sticks = self
                .keys
                .before_sticks(&mut self.aim, touch, &self.pad, &self.devices);
            self.aim.follow_pad(&self.touch.0, seconds, 90.0, 90.0);
            self.aim.follow_pad(&self.pad, seconds, 90.0, 90.0);
            self.aim.follow_devices(&self.devices, seconds, 90.0, 90.0);
            self.keys.after_sticks(sticks, &mut self.aim);
            let mut a = self.keys.actions(self.aim, 90.0, 90.0);
            merge_pad(&mut a, &self.pad, self.keys.stopping());
            merge_pad(&mut a, &self.touch.0, self.keys.stopping());
            a.reverse |= self.touch.1;
            merge_devices(&mut a, &self.devices);
            self.keys.coast_from_reverse(&mut a, commanded);
            a
        }

        /// The speed asked for after `seconds` at 60 frames a second, in
        /// hundredths, below zero astern.
        fn run(&mut self, seconds: f32) -> i32 {
            let mut a = ActionState::default();
            for _ in 0..(seconds * 60.0).round() as usize {
                a = self.frame(1.0 / 60.0, 0.0);
            }
            let speed = if a.reverse { -a.throttle } else { a.throttle };
            (speed * 100.0).round() as i32
        }

        fn key(&mut self, code: KeyCode, down: bool, seconds: f32) -> i32 {
            self.keys.drive_key(code, down);
            self.run(seconds)
        }

        /// A key held for `seconds` and let go, and the speed then.
        fn tap(&mut self, code: KeyCode, seconds: f32) -> i32 {
            self.key(code, true, seconds);
            self.key(code, false, 0.1)
        }

        /// The commands' own, as [`super::super::App::command`] does them.
        fn command(&mut self, command: FlightCommand) -> i32 {
            match command {
                FlightCommand::Reverse => self.keys.set_reverse(!self.keys.reverse),
                FlightCommand::FullStop => {
                    self.aim.throttle = 0.0;
                    self.keys.stop_astern(&mut self.aim);
                }
                _ => unreachable!(),
            }
            self.run(0.1)
        }

        /// Ahead at a half, then to a stop, then back at a half: two
        /// presses of throttle down.
        fn astern(on: bool) -> Self {
            let mut desk = Self::new(on);
            desk.tap(KeyCode::Equal, 1.0);
            desk.tap(KeyCode::Minus, 2.0);
            desk.tap(KeyCode::Minus, 1.0);
            desk
        }
    }

    /// **Down to a stop, and pressed again, back**; up the same way; as
    /// fast as the lever moves ahead, to full and no further.
    #[test]
    fn a_second_press_takes_the_throttle_through_zero() {
        let mut desk = Desk::new(true);
        assert_eq!(desk.tap(KeyCode::Equal, 1.0), 50);
        assert_eq!(desk.key(KeyCode::Minus, true, 0.5), 25);
        assert_eq!(desk.key(KeyCode::Minus, true, 0.0), 0);
        assert_eq!(desk.run(3.0), 0, "held, it waits at the stop");
        assert_eq!(desk.key(KeyCode::Minus, false, 0.1), 0);
        assert_eq!(desk.key(KeyCode::Minus, true, 0.5), -25);
        assert_eq!(desk.run(0.5), -50, "it rises as the lever ahead does");
        assert_eq!(desk.run(5.0), -100);
        assert_eq!(desk.key(KeyCode::Minus, false, 1.0), -100, "and holds");
        assert_eq!(desk.tap(KeyCode::Equal, 1.0), -50);
        assert_eq!(desk.key(KeyCode::Equal, true, 3.0), 0, "and stops again");
        desk.keys.drive_key(KeyCode::Equal, false);
        assert_eq!(desk.key(KeyCode::Equal, true, 1.0), 50, "the second press");
        // Let go and pressed between two frames is a press.
        let mut desk = Desk::new(true);
        desk.tap(KeyCode::Equal, 0.5);
        assert_eq!(desk.key(KeyCode::Minus, true, 2.0), 0);
        desk.keys.drive_key(KeyCode::Minus, false);
        assert_eq!(desk.key(KeyCode::Minus, true, 1.0), -50);
        // A lever let go a hair above zero stands still: one press backs.
        let mut desk = Desk::new(true);
        desk.aim.throttle = STANDING * 0.9;
        assert!(desk.key(KeyCode::Minus, true, 1.0) < -40);
    }

    /// **Off, the keys are what they were**: the lever stops at zero for
    /// every press, and *Toggle reverse* alone turns it round.
    #[test]
    fn off_the_throttle_keys_stop_at_zero() {
        let mut desk = Desk::astern(false);
        assert_eq!(desk.run(0.1), 0);
        assert!(!desk.keys.reverse);
        assert_eq!(desk.command(FlightCommand::Reverse), 0);
        assert_eq!(desk.tap(KeyCode::Equal, 1.0), -50);
        assert_eq!(desk.tap(KeyCode::Minus, 0.5), -25);
        assert_eq!(desk.key(KeyCode::KeyW, true, 0.1), -100);
        assert_eq!(desk.keys.through_zero, ThroughZero::default());
    }

    /// **What each other control does with a lever below zero**, and it
    /// with them.
    #[test]
    fn other_controls_with_the_lever_below_zero() {
        // Toggle reverse turns the Mech round at the speed it has.
        let mut desk = Desk::astern(true);
        assert_eq!(desk.run(0.1), -50);
        assert_eq!(desk.command(FlightCommand::Reverse), 50);
        assert_eq!(desk.command(FlightCommand::Reverse), -50);
        // And throttle up still means ahead: it slows, stops, goes.
        assert_eq!(desk.tap(KeyCode::Equal, 0.5), -25);
        assert_eq!(desk.key(KeyCode::Equal, true, 2.0), 0);
        // Toggle reverse at a standstill, then either key: the key's way.
        for (code, speed) in [(KeyCode::Equal, 50), (KeyCode::Minus, -50)] {
            let mut desk = Desk::new(true);
            desk.command(FlightCommand::Reverse);
            assert_eq!(desk.tap(code, 1.0), speed);
        }

        // Forward held runs ahead and leaves the Mech stopped; Reverse too.
        for (code, held) in [(KeyCode::KeyW, 100), (KeyCode::KeyS, -100)] {
            let mut desk = Desk::astern(true);
            assert_eq!(desk.key(code, true, 0.5), held);
            assert_eq!(desk.key(code, false, 0.5), 0, "{code:?} let go");
            assert!(!desk.keys.reverse);
        }

        // Full stop is a stop, and one press backs up from it.
        let mut desk = Desk::astern(true);
        assert_eq!(desk.command(FlightCommand::FullStop), 0);
        assert!(!desk.keys.reverse);
        assert_eq!(desk.tap(KeyCode::Minus, 1.0), -50);

        // The autopilot goes ahead at the lever it sets.
        let mut desk = Desk::astern(true);
        desk.keys.autopilot_took_the_lever();
        desk.aim.throttle = 1.0;
        assert_eq!(desk.run(0.1), 100);

        // A window left, a menu, the chat: the lever keeps its place, and a
        // key still down is let go.
        let mut desk = Desk::astern(true);
        desk.keys.drive_key(KeyCode::Minus, true);
        desk.keys = desk.keys.released();
        assert_eq!(desk.run(1.0), -50);
        assert_eq!(desk.tap(KeyCode::Equal, 0.5), -25);
    }

    /// **`S` on Reverse and throttle down, `W` on Forward and throttle up**
    /// (a tester's binding): Reverse wins while it is held and a stop is
    /// what it leaves, however often it is pressed; `W` from there raises
    /// the lever as it does with the setting off. The rear jet is not a
    /// throttle.
    #[test]
    fn a_key_shared_with_reverse_leaves_a_stop() {
        let mut desk = Desk::new(true);
        let both = |desk: &mut Desk, codes: [KeyCode; 2], down, seconds| {
            for code in codes {
                desk.keys.drive_key(code, down);
            }
            desk.run(seconds)
        };
        const S: [KeyCode; 2] = [KeyCode::KeyS, KeyCode::Minus];
        const W: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::Equal];
        assert_eq!(both(&mut desk, W, true, 1.0), 100);
        assert_eq!(both(&mut desk, W, false, 0.5), 50);
        for _ in 0..3 {
            assert_eq!(both(&mut desk, S, true, 1.0), -100);
            assert_eq!(both(&mut desk, S, false, 0.5), 0);
            assert!(!desk.keys.reverse);
        }
        // The rear jet, `SPACE` and then `S`: the lever is as it was.
        desk.keys.set_jump(true);
        assert_eq!(both(&mut desk, S, true, 1.0), 0);
        desk.keys.set_jump(false);
        assert_eq!(both(&mut desk, S, false, 0.5), 0);
        // `W` on a lever below zero: full ahead, and stopped when let go.
        let mut desk = Desk::astern(true);
        assert_eq!(both(&mut desk, W, true, 1.0), 100);
        assert_eq!(both(&mut desk, W, false, 0.5), 0);
        assert_eq!(both(&mut desk, W, true, 1.0), 100);
        assert_eq!(both(&mut desk, W, false, 0.5), 50);
    }

    /// **The sticks and the levers on a lever below zero**: a pad's stick
    /// pushed ahead slows it, stops at zero and goes ahead when pushed
    /// again, pulled back it backs faster; a sprung stick and the touch
    /// stick go ahead while held and leave a stop; a flight lever that
    /// moves is where the throttle is; none crosses zero by itself.
    #[test]
    fn sticks_and_levers_with_the_lever_below_zero() {
        let push = |rate: f32| PadFrame {
            connected: true,
            throttle_rate: rate,
            ..PadFrame::default()
        };
        let sprung = |level: f32| PadFrame {
            connected: true,
            throttle_level: Some(level),
            ..PadFrame::default()
        };
        let mut desk = Desk::astern(true);
        desk.pad = push(0.5);
        assert_eq!(desk.run(0.5), -25);
        assert_eq!(desk.run(3.0), 0, "it waits to be let go");
        desk.pad = push(0.0);
        assert_eq!(desk.run(0.1), 0);
        desk.pad = push(0.5);
        assert_eq!(desk.run(1.0), 50);
        desk.pad = push(-0.5);
        assert_eq!(desk.run(3.0), 0);
        desk.pad = push(0.0);
        desk.run(0.1);
        desk.pad = push(-0.5);
        assert_eq!(desk.run(1.0), 0, "a stick has no way below zero");
        let mut desk = Desk::astern(true);
        desk.pad = push(-0.5);
        assert_eq!(desk.run(0.5), -75);
        assert_eq!(desk.run(3.0), -100);
        desk.pad = push(0.5);
        assert_eq!(desk.run(1.0), -50, "and full astern can be left");

        for touch in [false, true] {
            let mut desk = Desk::astern(true);
            let mut hold = |level| {
                if touch {
                    desk.touch.0 = sprung(level);
                } else {
                    desk.pad = sprung(level);
                }
                desk.run(0.5)
            };
            assert_eq!(hold(0.0), -50, "at rest it asks for nothing");
            assert_eq!(hold(0.7), 70);
            assert_eq!(hold(0.0), 0);
        }

        // A flight lever, without a reverse zone and with one.
        let mut desk = Desk::astern(true);
        desk.devices.throttle_set = Some(0.6);
        assert_eq!(desk.run(0.1), 60);
        desk.devices = DeviceFrame::default();
        assert_eq!(desk.run(0.5), 60);
        desk.keys.set_reverse(true);
        desk.devices.throttle_set = Some(0.3);
        assert_eq!(desk.run(0.1), -30);
        desk.devices = DeviceFrame::default();
        assert_eq!(desk.tap(KeyCode::Equal, 0.2), -20);
        // A button's step, a tenth a press.
        let mut desk = Desk::astern(true);
        for speed in [-40, -30, -20, -10, 0, 10] {
            desk.devices.throttle_step = 0.1;
            desk.frame(1.0 / 60.0, 0.0);
            desk.devices.throttle_step = 0.0;
            assert_eq!(desk.run(0.1), speed);
        }
    }

    /// **What the Mech does and both HUDs show**, from half ahead to a
    /// stop, back, and to a stop again: the Mech never lurches the other
    /// way, the Enhanced HUD's reverse (its amber pips and caret, below
    /// their zero) is lit while the drive pushes astern and at no other
    /// time, and Classic's needle takes the lever's share, half its length
    /// in reverse.
    #[test]
    fn the_mech_and_the_huds_through_zero() {
        use mercs_app::hud;
        use mercs_sim::movement::Vector3;
        let controller = mercs_app::controller::PlayerController::new(90.0);
        let sources = hud::HudSources {
            scene: "",
            actor_names: &[],
            actor_pilots: &[],
            player_chassis: "",
            statics: &[],
            objectives_shown: false,
            objective_tables: &[],
            radar_mode: 0,
            radar_range: 0.0,
            pane_modes: [0; mercs_render::hud::PANE_COUNT],
            tracking: None,
            group_teams: &[],
        };
        for fps in [30, 60, 144] {
            let mut rt = crate::net_puppet::tests::copy();
            rt.pilots[0].mech.spec.actor_class = 1;
            let mut desk = Desk::new(true);
            let mut seen = Vec::new();
            let mut frame = ActionState::default();
            // Up a second, let go; down to a stop; down again; up to a stop.
            let script = [
                (0, KeyCode::Equal, true),
                (1, KeyCode::Equal, false),
                (6, KeyCode::Minus, true),
                (12, KeyCode::Minus, false),
                (13, KeyCode::Minus, true),
                (15, KeyCode::Minus, false),
                (20, KeyCode::Equal, true),
                (27, KeyCode::Equal, false),
            ];
            for tick in 0..181 * 30 {
                let mech = &mut rt.pilots[0].mech;
                for &(_, code, down) in script.iter().filter(|(at, ..)| at * 181 == tick) {
                    desk.keys.drive_key(code, down);
                }
                if tick == 0 || tick * fps / 181 != (tick - 1) * fps / 181 {
                    frame = desk.frame(1.0 / fps as f32, mech.commanded_speed());
                }
                let up = Vector3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                };
                mech.step_over_sloped_support(&controller.intent(&frame), 1, |_| 0.0, |_| Some(up));
                let speed = mech.motion_z.velocity;
                let state = hud::state_from_runtime(&rt, None, &sources);
                let needle = hud::speed_needle_lever(&frame, None);
                match tick / 181 {
                    0..=12 => assert!(speed >= 0.0 && !state.reverse, "{fps}: {tick}"),
                    13..=29 => assert!(speed <= 0.02, "{fps}: {tick} {speed}"),
                    _ => {}
                }
                if tick % 181 == 180 {
                    seen.push((
                        tick / 181 + 1,
                        state.speed_kph,
                        state.reverse,
                        (state.throttle * 100.0).round() as i32,
                        needle.lever,
                        needle.reverse,
                    ));
                }
            }
            println!("{fps} frames a second: {seen:?}");
            let at = |second: i32| seen[second as usize - 1];
            assert!(at(6).1 > 0 && !at(6).2);
            assert_eq!((at(12).1, at(12).2, at(12).3), (0, false, 0));
            let back = at(20);
            assert!(back.1 < 0 && back.2 && back.5, "{back:?}");
            assert!((back.3 - 100).abs() <= 2 && back.4 > 0.98, "{back:?}");
            assert_eq!((at(30).1, at(30).2, at(30).3), (0, false, 0));
        }
    }
}
