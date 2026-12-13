//! **From the actions' state to a gamepad.** The pure half of the controllers:
//! one frame's [`ActionSnapshot`], as the session reads it, becomes a
//! [`GamepadState`] the client copies into its own pad snapshot, through a
//! [scheme](super::scheme)'s [`Mapper`](super::scheme::Mapper).
//!
//! **No dead zone and no threshold of its own.** The client's pad bindings
//! already take each stick's dead zone out and judge a trigger against the
//! player's threshold, so the sticks and triggers pass through raw, as a
//! pad's do, and doing either here would apply it twice. The one judgement
//! made here is a pull's that stands for a button (a grip as a bumper, a
//! trackpad's press): a pad's button is a button, so the pull is compared
//! with a threshold the caller passes in, the pad's own.

use super::actions::{ACTION_COUNT, Action, ActionKind};
use super::scheme::{Mapper, Scheme};

/// The sixteen controls of a standard pad, in the client's `PadButton`
/// order, whose names they share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GamepadButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    View,
    Menu,
    LeftStick,
    RightStick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

pub const GAMEPAD_BUTTON_COUNT: usize = 16;

impl GamepadButton {
    pub const ALL: [Self; GAMEPAD_BUTTON_COUNT] = [
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftBumper,
        Self::RightBumper,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::View,
        Self::Menu,
        Self::LeftStick,
        Self::RightStick,
        Self::DPadUp,
        Self::DPadDown,
        Self::DPadLeft,
        Self::DPadRight,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// One frame of the controllers as a pad: the client's pad snapshot's
/// fields, in the same conventions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamepadState {
    pub connected: bool,
    /// Indexed by [`GamepadButton::index`]. The triggers' entries stay
    /// false: a trigger's pull alone says whether it is held.
    pub buttons: [bool; GAMEPAD_BUTTON_COUNT],
    /// `[x, y]`, `-1..=1`, right and **up** positive, as OpenXR's `x` and `y`
    /// already are (the specification's 6.3.2, *Standard components*).
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Left then right, `0..=1`.
    pub triggers: [f32; 2],
    /// The interaction profile the runtime chose, if it said.
    pub profile: Option<&'static str>,
    /// **The head's recentre is held** (V4): the [`Action::Recentre`]
    /// action, or the control a scheme gives it. Not a pad button: the
    /// client recentres the head on its press, and the pad never sees it.
    pub recentre: bool,
}

impl GamepadState {
    #[must_use]
    pub fn held(&self, button: GamepadButton) -> bool {
        self.buttons[button.index()]
    }
}

/// One action's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActionValue {
    Boolean(bool),
    Float(f32),
    Vector2([f32; 2]),
}

impl ActionValue {
    #[must_use]
    pub const fn kind(self) -> ActionKind {
        match self {
            Self::Boolean(_) => ActionKind::Boolean,
            Self::Float(_) => ActionKind::Float,
            Self::Vector2(_) => ActionKind::Vector2,
        }
    }

    const fn at_rest(kind: ActionKind) -> Self {
        match kind {
            ActionKind::Boolean => Self::Boolean(false),
            ActionKind::Float => Self::Float(0.0),
            ActionKind::Vector2 => Self::Vector2([0.0, 0.0]),
        }
    }
}

/// A value of the wrong type for its action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindMismatch {
    pub action: Action,
    pub value: ActionValue,
}

/// **One frame of the action set**, as `xrSyncActions` and the
/// `xrGetActionState*` calls leave it. Every action starts at rest, which is
/// also what OpenXR reports for an inactive one.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionSnapshot {
    /// The session is focused and its actions are being read. While it is
    /// not, every value is ignored and the pad reads disconnected.
    pub connected: bool,
    /// The current interaction profile's path, from
    /// `xrGetCurrentInteractionProfile`: the notice bar names it, and the
    /// scheme reads the controllers by its family.
    pub profile: Option<&'static str>,
    /// When it was read, in seconds on the reader's own clock: only the
    /// differences count (a chord's window, a tap's length).
    pub time: f64,
    values: [ActionValue; ACTION_COUNT],
}

impl Default for ActionSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            profile: None,
            time: 0.0,
            values: Action::ALL.map(|action| ActionValue::at_rest(action.kind())),
        }
    }
}

impl ActionSnapshot {
    /// A connected snapshot with every action at rest.
    #[must_use]
    pub fn connected() -> Self {
        Self {
            connected: true,
            ..Self::default()
        }
    }

    /// Record one action's state, refused when the value's type is not the
    /// action's.
    pub fn set(&mut self, action: Action, value: ActionValue) -> Result<(), KindMismatch> {
        if value.kind() != action.kind() {
            return Err(KindMismatch { action, value });
        }
        self.values[action.index()] = value;
        Ok(())
    }

    #[must_use]
    pub fn value(&self, action: Action) -> ActionValue {
        self.values[action.index()]
    }

    #[must_use]
    pub fn boolean(&self, action: Action) -> bool {
        matches!(self.value(action), ActionValue::Boolean(true))
    }

    /// A float action's value, `0..=1`; anything not finite reads 0.
    #[must_use]
    pub fn float(&self, action: Action) -> f32 {
        match self.value(action) {
            ActionValue::Float(value) if value.is_finite() => value.clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// A vector action's value, each axis `-1..=1`; anything not finite
    /// reads 0.
    #[must_use]
    pub fn vector2(&self, action: Action) -> [f32; 2] {
        match self.value(action) {
            ActionValue::Vector2(value) => value.map(|axis| {
                if axis.is_finite() {
                    axis.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            }),
            _ => [0.0, 0.0],
        }
    }
}

/// **One frame through the plain scheme** ([`Scheme::Pad`]), which keeps
/// nothing between frames: each control to its namesake, a pull past
/// `held_past` (strictly, as a trigger is) counting as its button. The
/// client reads every frame through a [`Mapper`] instead, whose scheme may
/// compose View and the D-pad.
#[must_use]
pub fn to_gamepad(snapshot: &ActionSnapshot, held_past: f32) -> GamepadState {
    Mapper::new(Scheme::Pad, held_past).map(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: f32 = 0.5;

    fn with(values: &[(Action, ActionValue)]) -> ActionSnapshot {
        let mut snapshot = ActionSnapshot::connected();
        for (action, value) in values {
            snapshot.set(*action, *value).unwrap();
        }
        snapshot
    }

    #[test]
    fn the_buttons_keep_the_pads_order() {
        for (index, button) in GamepadButton::ALL.into_iter().enumerate() {
            assert_eq!(button.index(), index);
        }
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_gamepad_mapping_holds() {
        // at_rest_reads_a_centred_connected_pad
        {
            let state = to_gamepad(&ActionSnapshot::connected(), HELD);
            assert_eq!(
                state,
                GamepadState {
                    connected: true,
                    ..GamepadState::default()
                },
                "at_rest_reads_a_centred_connected_pad"
            );
        }
        // the_sticks_pass_through_raw_with_no_dead_zone_here
        {
            // The bindings take each stick's dead zone out; a small deflection
            // must reach them unchanged.
            let state = to_gamepad(
                &with(&[
                    (Action::LeftStick, ActionValue::Vector2([0.05, -0.02])),
                    (Action::RightStick, ActionValue::Vector2([-0.3, 0.7])),
                ]),
                HELD,
            );
            assert_eq!(
                state.left,
                [0.05, -0.02],
                "the_sticks_pass_through_raw_with_no_dead_zone_here"
            );
            assert_eq!(
                state.right,
                [-0.3, 0.7],
                "the_sticks_pass_through_raw_with_no_dead_zone_here"
            );
        }
        // up_is_up_and_right_is_right
        {
            let state = to_gamepad(
                &with(&[(Action::LeftStick, ActionValue::Vector2([1.0, 1.0]))]),
                HELD,
            );
            assert_eq!(state.left, [1.0, 1.0], "up_is_up_and_right_is_right");
        }
        // a_trigger_is_a_pull_not_a_button
        {
            let state = to_gamepad(
                &with(&[
                    (Action::LeftTrigger, ActionValue::Float(0.3)),
                    (Action::RightTrigger, ActionValue::Float(1.0)),
                ]),
                HELD,
            );
            assert_eq!(
                state.triggers,
                [0.3, 1.0],
                "a_trigger_is_a_pull_not_a_button"
            );
            assert!(
                !state.held(GamepadButton::LeftTrigger),
                "a_trigger_is_a_pull_not_a_button"
            );
            assert!(
                !state.held(GamepadButton::RightTrigger),
                "a_trigger_is_a_pull_not_a_button"
            );
        }
    }

    #[test]
    fn an_unfocused_session_reads_disconnected_whatever_it_held() {
        let mut snapshot = with(&[
            (Action::South, ActionValue::Boolean(true)),
            (Action::LeftStick, ActionValue::Vector2([1.0, 0.0])),
            (Action::RightTrigger, ActionValue::Float(1.0)),
        ]);
        snapshot.connected = false;
        assert_eq!(to_gamepad(&snapshot, HELD), GamepadState::default());
    }

    #[test]
    fn a_value_of_the_wrong_kind_is_refused() {
        let mut snapshot = ActionSnapshot::connected();
        assert!(
            snapshot
                .set(Action::South, ActionValue::Float(1.0))
                .is_err()
        );
        assert!(
            snapshot
                .set(Action::LeftStick, ActionValue::Boolean(true))
                .is_err()
        );
        assert_eq!(snapshot, ActionSnapshot::connected());
    }

    #[test]
    fn with_no_profile_each_boolean_presses_its_namesake() {
        // No profile reported: each action is read at its word.
        for (action, button) in [
            (Action::South, GamepadButton::South),
            (Action::East, GamepadButton::East),
            (Action::West, GamepadButton::West),
            (Action::North, GamepadButton::North),
            (Action::Start, GamepadButton::Menu),
            (Action::View, GamepadButton::View),
            (Action::LeftStickClick, GamepadButton::LeftStick),
            (Action::RightStickClick, GamepadButton::RightStick),
            (Action::DPadUp, GamepadButton::DPadUp),
            (Action::DPadDown, GamepadButton::DPadDown),
            (Action::DPadLeft, GamepadButton::DPadLeft),
            (Action::DPadRight, GamepadButton::DPadRight),
            (Action::LeftShoulder, GamepadButton::LeftBumper),
            (Action::RightShoulder, GamepadButton::RightBumper),
        ] {
            let state = to_gamepad(&with(&[(action, ActionValue::Boolean(true))]), HELD);
            for other in GamepadButton::ALL {
                assert_eq!(state.held(other), other == button, "{action:?}: {other:?}");
            }
        }
    }

    #[test]
    fn every_action_reaches_the_pad() {
        // Each action at full moves something; none is dropped.
        for action in Action::ALL {
            let value = match action.kind() {
                ActionKind::Boolean => ActionValue::Boolean(true),
                ActionKind::Float => ActionValue::Float(1.0),
                ActionKind::Vector2 => ActionValue::Vector2([1.0, 1.0]),
            };
            let state = to_gamepad(&with(&[(action, value)]), HELD);
            let rest = to_gamepad(&ActionSnapshot::connected(), HELD);
            assert_ne!(state, rest, "{action:?}");
        }
    }

    #[test]
    fn values_out_of_range_or_not_finite_are_tamed() {
        let state = to_gamepad(
            &with(&[
                (Action::LeftStick, ActionValue::Vector2([1.5, f32::NAN])),
                (
                    Action::RightStick,
                    ActionValue::Vector2([-2.0, f32::INFINITY]),
                ),
                (Action::LeftTrigger, ActionValue::Float(-0.1)),
                (Action::RightTrigger, ActionValue::Float(f32::NAN)),
                (Action::LeftGrip, ActionValue::Float(f32::NAN)),
            ]),
            HELD,
        );
        assert_eq!(state.left, [1.0, 0.0]);
        assert_eq!(state.right, [-1.0, 0.0]);
        assert_eq!(state.triggers, [0.0, 0.0]);
        assert!(!state.held(GamepadButton::LeftBumper));
    }

    #[test]
    fn a_grip_is_its_bumper_strictly_past_the_threshold() {
        let grip = |left: f32, right: f32| {
            let state = to_gamepad(
                &with(&[
                    (Action::LeftGrip, ActionValue::Float(left)),
                    (Action::RightGrip, ActionValue::Float(right)),
                ]),
                HELD,
            );
            (
                state.held(GamepadButton::LeftBumper),
                state.held(GamepadButton::RightBumper),
            )
        };
        assert_eq!(grip(HELD, HELD), (false, false));
        assert_eq!(grip(HELD + 0.01, HELD), (true, false));
        assert_eq!(grip(HELD, HELD + 0.01), (false, true));
        assert_eq!(grip(1.0, 1.0), (true, true));
        assert_eq!(grip(0.0, 0.0), (false, false));
        // The threshold is the caller's.
        let state = to_gamepad(&with(&[(Action::LeftGrip, ActionValue::Float(0.3))]), 0.2);
        assert!(state.held(GamepadButton::LeftBumper));
    }

    #[test]
    fn each_hand_moves_only_its_own_side() {
        let left = to_gamepad(
            &with(&[
                (Action::LeftStick, ActionValue::Vector2([0.4, 0.6])),
                (Action::LeftTrigger, ActionValue::Float(0.8)),
                (Action::LeftGrip, ActionValue::Float(0.9)),
                (Action::LeftStickClick, ActionValue::Boolean(true)),
            ]),
            HELD,
        );
        assert_eq!((left.left, left.right), ([0.4, 0.6], [0.0, 0.0]));
        assert_eq!(left.triggers, [0.8, 0.0]);
        assert!(left.held(GamepadButton::LeftBumper) && !left.held(GamepadButton::RightBumper));
        assert!(left.held(GamepadButton::LeftStick) && !left.held(GamepadButton::RightStick));

        let right = to_gamepad(
            &with(&[
                (Action::RightStick, ActionValue::Vector2([-0.4, -0.6])),
                (Action::RightTrigger, ActionValue::Float(0.8)),
                (Action::RightGrip, ActionValue::Float(0.9)),
                (Action::RightStickClick, ActionValue::Boolean(true)),
            ]),
            HELD,
        );
        assert_eq!((right.left, right.right), ([0.0, 0.0], [-0.4, -0.6]));
        assert_eq!(right.triggers, [0.0, 0.8]);
        assert!(!right.held(GamepadButton::LeftBumper) && right.held(GamepadButton::RightBumper));
        assert!(!right.held(GamepadButton::LeftStick) && right.held(GamepadButton::RightStick));
    }

    #[test]
    fn both_hands_at_once_add_up() {
        let state = to_gamepad(
            &with(&[
                (Action::LeftStick, ActionValue::Vector2([0.1, 0.2])),
                (Action::RightStick, ActionValue::Vector2([0.3, 0.4])),
                (Action::LeftTrigger, ActionValue::Float(0.5)),
                (Action::RightTrigger, ActionValue::Float(0.6)),
                (Action::LeftGrip, ActionValue::Float(1.0)),
                (Action::RightGrip, ActionValue::Float(1.0)),
                (Action::South, ActionValue::Boolean(true)),
                (Action::North, ActionValue::Boolean(true)),
            ]),
            HELD,
        );
        assert_eq!((state.left, state.right), ([0.1, 0.2], [0.3, 0.4]));
        assert_eq!(state.triggers, [0.5, 0.6]);
        for button in [
            GamepadButton::LeftBumper,
            GamepadButton::RightBumper,
            GamepadButton::South,
            GamepadButton::North,
        ] {
            assert!(state.held(button), "{button:?}");
        }
    }

    #[test]
    fn the_profile_is_carried_for_the_notice_bar() {
        let mut snapshot = ActionSnapshot::connected();
        snapshot.profile = Some("/interaction_profiles/valve/index_controller");
        assert_eq!(
            to_gamepad(&snapshot, HELD).profile,
            Some("/interaction_profiles/valve/index_controller")
        );
    }
}
