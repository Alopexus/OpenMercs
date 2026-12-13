//! **The action set**, as data: one action per control of a standard gamepad,
//! so that what the controllers mean is decided where it already is, in the
//! client's pad bindings, and nowhere here; and one for each control a VR
//! controller has that a pad has not (the grips, the Steam Frame's shoulder
//! buttons, the Index's trackpads), which a [scheme](super::scheme) turns
//! into pad buttons.
//!
//! One action per hand rather than one action with two subaction paths: each
//! action then reads a single value, and SteamVR's binding screen lists every
//! control by the pad name it stands for.

/// Every action, in the order the tables and the snapshot keep them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    LeftStick,
    RightStick,
    LeftTrigger,
    RightTrigger,
    /// A grip, read as a pull; the scheme decides what it presses (V6's map:
    /// the pad's bumper).
    LeftGrip,
    RightGrip,
    South,
    East,
    West,
    North,
    /// The pad's Menu button (Start).
    Start,
    View,
    LeftStickClick,
    RightStickClick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    /// The Steam Frame's shoulder buttons, above the triggers: its bumpers
    /// (the owner, 2026-10-03).
    LeftShoulder,
    RightShoulder,
    /// An Index trackpad pressed, read as its force: the Index has no menu
    /// button an application may count on, so a press is Menu (the owner,
    /// 2026-10-03) or View.
    LeftTrackpad,
    RightTrackpad,
    /// **Recentre the head in the cockpit** (V4): not a pad control, so no
    /// table suggests a binding for it ([`super::profiles::Gap::Unbound`]).
    /// The runtime's binding screen lists it, so a player can bind it there,
    /// and a [scheme](super::scheme) may give it a control; the client then
    /// recentres the head on its press.
    Recentre,
}

pub const ACTION_COUNT: usize = 23;

/// The OpenXR action type each action is created with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    /// `XR_ACTION_TYPE_BOOLEAN_INPUT`.
    Boolean,
    /// `XR_ACTION_TYPE_FLOAT_INPUT`.
    Float,
    /// `XR_ACTION_TYPE_VECTOR2F_INPUT`.
    Vector2,
}

impl Action {
    pub const ALL: [Self; ACTION_COUNT] = [
        Self::LeftStick,
        Self::RightStick,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::LeftGrip,
        Self::RightGrip,
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::Start,
        Self::View,
        Self::LeftStickClick,
        Self::RightStickClick,
        Self::DPadUp,
        Self::DPadDown,
        Self::DPadLeft,
        Self::DPadRight,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftTrackpad,
        Self::RightTrackpad,
        Self::Recentre,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn kind(self) -> ActionKind {
        match self {
            Self::LeftStick | Self::RightStick => ActionKind::Vector2,
            // **A trigger, a grip and a trackpad's press are pulls**, so the
            // pad's own threshold decides when they count as held, not the
            // runtime's.
            Self::LeftTrigger
            | Self::RightTrigger
            | Self::LeftGrip
            | Self::RightGrip
            | Self::LeftTrackpad
            | Self::RightTrackpad => ActionKind::Float,
            _ => ActionKind::Boolean,
        }
    }

    /// The action's name for `xrCreateAction`: a well-formed path element.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LeftStick => "left_stick",
            Self::RightStick => "right_stick",
            Self::LeftTrigger => "left_trigger",
            Self::RightTrigger => "right_trigger",
            Self::LeftGrip => "left_grip",
            Self::RightGrip => "right_grip",
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
            Self::North => "north",
            Self::Start => "start",
            Self::View => "view",
            Self::LeftStickClick => "left_stick_click",
            Self::RightStickClick => "right_stick_click",
            Self::DPadUp => "dpad_up",
            Self::DPadDown => "dpad_down",
            Self::DPadLeft => "dpad_left",
            Self::DPadRight => "dpad_right",
            Self::LeftShoulder => "left_shoulder",
            Self::RightShoulder => "right_shoulder",
            Self::LeftTrackpad => "left_trackpad_press",
            Self::RightTrackpad => "right_trackpad_press",
            Self::Recentre => "recentre",
        }
    }

    /// What the runtime's binding screen shows: the pad control it stands
    /// for, with the Xbox name in brackets where the position name is not
    /// the one printed on a pad.
    #[must_use]
    pub const fn localized_name(self) -> &'static str {
        match self {
            Self::LeftStick => "Left stick",
            Self::RightStick => "Right stick",
            Self::LeftTrigger => "Left trigger",
            Self::RightTrigger => "Right trigger",
            Self::LeftGrip => "Left grip",
            Self::RightGrip => "Right grip",
            Self::South => "South (A)",
            Self::East => "East (B)",
            Self::West => "West (X)",
            Self::North => "North (Y)",
            Self::Start => "Menu (Start)",
            Self::View => "View",
            Self::LeftStickClick => "Left stick click (L3)",
            Self::RightStickClick => "Right stick click (R3)",
            Self::DPadUp => "D-pad up",
            Self::DPadDown => "D-pad down",
            Self::DPadLeft => "D-pad left",
            Self::DPadRight => "D-pad right",
            Self::LeftShoulder => "Left shoulder (LB)",
            Self::RightShoulder => "Right shoulder (RB)",
            Self::LeftTrackpad => "Left trackpad press",
            Self::RightTrackpad => "Right trackpad press",
            Self::Recentre => "Recentre the head",
        }
    }
}

/// An action set's creation data, `XrActionSetCreateInfo`'s three fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionSet {
    pub name: &'static str,
    pub localized_name: &'static str,
    pub priority: u32,
}

/// **The one action set**, active whenever the session is focused.
pub const ACTION_SET: ActionSet = ActionSet {
    name: "gamepad",
    localized_name: "Gamepad",
    priority: 0,
};

/// `XR_MAX_ACTION_SET_NAME_SIZE` and `XR_MAX_ACTION_NAME_SIZE`, each with the
/// terminating zero.
pub const MAX_NAME_SIZE: usize = 64;
/// `XR_MAX_LOCALIZED_ACTION_SET_NAME_SIZE` and
/// `XR_MAX_LOCALIZED_ACTION_NAME_SIZE`, each with the terminating zero.
pub const MAX_LOCALIZED_NAME_SIZE: usize = 128;

/// Whether `name` may name an action or an action set: lower-case ASCII
/// letters, digits, `-`, `_` and `.` only (the specification's 6.2,
/// *Well-Formed Path Strings*, which action names follow), not empty, and
/// short enough.
#[must_use]
pub fn is_well_formed_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < MAX_NAME_SIZE
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_.".contains(&byte)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_order_is_the_index() {
        for (index, action) in Action::ALL.into_iter().enumerate() {
            assert_eq!(action.index(), index);
        }
    }

    #[test]
    fn every_name_is_well_formed_and_unique() {
        assert!(is_well_formed_name(ACTION_SET.name));
        assert!(ACTION_SET.localized_name.len() < MAX_LOCALIZED_NAME_SIZE);
        let mut names = HashSet::new();
        let mut localized = HashSet::new();
        for action in Action::ALL {
            assert!(is_well_formed_name(action.name()), "{action:?}");
            assert!(action.localized_name().len() < MAX_LOCALIZED_NAME_SIZE);
            // A repeated name or localized name fails xrCreateAction
            // (XR_ERROR_NAME_DUPLICATED, XR_ERROR_LOCALIZED_NAME_DUPLICATED).
            assert!(names.insert(action.name()), "{action:?}");
            assert!(localized.insert(action.localized_name()), "{action:?}");
        }
    }

    #[test]
    fn a_name_with_a_capital_or_a_space_is_refused() {
        assert!(!is_well_formed_name("Left_stick"));
        assert!(!is_well_formed_name("left stick"));
        assert!(!is_well_formed_name(""));
        assert!(!is_well_formed_name(&"a".repeat(MAX_NAME_SIZE)));
        assert!(is_well_formed_name(&"a".repeat(MAX_NAME_SIZE - 1)));
    }

    #[test]
    fn sticks_are_vectors_and_pulls_are_floats() {
        assert_eq!(Action::LeftStick.kind(), ActionKind::Vector2);
        assert_eq!(Action::RightTrigger.kind(), ActionKind::Float);
        assert_eq!(Action::LeftGrip.kind(), ActionKind::Float);
        assert_eq!(Action::RightTrackpad.kind(), ActionKind::Float);
        assert_eq!(Action::LeftShoulder.kind(), ActionKind::Boolean);
        assert_eq!(Action::South.kind(), ActionKind::Boolean);
        assert_eq!(Action::DPadRight.kind(), ActionKind::Boolean);
        assert_eq!(Action::Recentre.kind(), ActionKind::Boolean);
    }
}
