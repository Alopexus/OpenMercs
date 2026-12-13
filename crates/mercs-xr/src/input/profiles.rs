//! **The suggested bindings**, one table per interaction profile: for each
//! action, the input paths that drive it on that controller, or why it has
//! none.
//!
//! The map is the owner's of 2026-10-02 (the plan's V6): sticks to sticks,
//! triggers to triggers, grips to the bumpers, A/B/X/Y to South/East/West/
//! North, menu to Start, stick clicks to L3/R3. Where a controller has no
//! button labelled X or Y (the Index), the left hand's lower and upper face
//! buttons take their places, which is where SteamVR's own emulation puts an
//! Oculus Touch's X and Y on an Index.
//!
//! These tables say only which input drives which action. What an action
//! then presses on the pad, the grips' bumpers among them, is the
//! [scheme](super::scheme)'s, per [`Family`]: the owner's answers of
//! 2026-10-03 put the Steam Frame's bumpers on its shoulder buttons and the
//! Index's Menu on a trackpad press, and leave the rest to schemes he tries
//! in flight.
//!
//! Every path is checked by the tests against the profile's components as the
//! OpenXR registry (or, for the Steam Frame, Valve) publishes them; see
//! `registry.rs`. A runtime refuses a whole `xrSuggestInteractionProfileBindings`
//! call over one path the profile does not have, so a typo here would lose a
//! controller outright.

use super::actions::{ACTION_COUNT, Action};

/// What an instance must have for a profile's paths to exist: any one of a
/// profile's requirements suffices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// Core in this OpenXR 1.x minor version and later.
    Core { minor: u16 },
    /// This instance extension, enabled at `xrCreateInstance`.
    Extension(&'static str),
}

/// **Which controllers a scheme treats alike**: the same buttons in the
/// same places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// The Steam Frame: a whole pad split across two hands.
    Frame,
    /// The Valve Index: two face buttons a hand, trackpads, no menu button.
    Index,
    /// Oculus Touch and every controller laid out like it (every Meta
    /// controller, the Pico 4): X, Y and Menu left, A and B right.
    Touch,
    /// The simple controller: a select and a menu a hand.
    Simple,
}

/// **Why an action has no binding on a controller.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// **The D-pad seam.** The controller has no D-pad, and the Command
    /// Computer is driven by it. The owner's answer (2026-10-03): a grip held
    /// to raise an overlay plus a gesture, or chords; the
    /// [scheme](super::scheme)'s overlay makes one from a stick.
    DPad,
    /// No button of its own: the [scheme](super::scheme) makes it, View from
    /// a chord or a trackpad's press.
    ByScheme,
    /// The only button left is the runtime's own system button, which an
    /// application may not count on receiving (the Index's Start).
    Reserved,
    /// The controller has nothing of the kind (the simple controller's
    /// sticks, grips and face buttons).
    NotOnController,
    /// **Left for the player to bind** (V4's recentre): not a pad control,
    /// so no table suggests one; the runtime's binding screen lists the
    /// action, and a [scheme](super::scheme) may give it a control.
    Unbound,
}

/// One action's entry in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Suggested bindings: one path, or several the runtime combines (a
    /// boolean action is held while any is).
    Bound(&'static [&'static str]),
    Absent(Gap),
}

/// The type of an input path, which decides the actions it may drive
/// (the specification's 11.4, *Suggested Bindings*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Boolean,
    Float,
    Vector2,
}

/// **One interaction profile's table.**
#[derive(Debug)]
pub struct Profile {
    /// The interaction profile path, for `xrSuggestInteractionProfileBindings`
    /// and to recognise `xrGetCurrentInteractionProfile`'s answer.
    pub path: &'static str,
    /// The controllers, as the notice bar names them.
    pub name: &'static str,
    /// Which of the owner's controllers this table serves.
    pub serves: &'static str,
    /// Whose layout the scheme reads it with.
    pub family: Family,
    pub requires: &'static [Requirement],
    /// Where the profile's paths are published.
    pub source: &'static str,
    /// Every action, in [`Action::ALL`]'s order.
    pub slots: [(Action, Slot); ACTION_COUNT],
}

impl Profile {
    #[must_use]
    pub fn slot(&self, action: Action) -> Slot {
        self.slots[action.index()].1
    }

    /// Every suggested binding, action and path, for one
    /// `xrSuggestInteractionProfileBindings` call.
    pub fn bindings(&self) -> impl Iterator<Item = (Action, &'static str)> + '_ {
        self.slots.iter().flat_map(|(action, slot)| {
            let paths: &'static [&'static str] = match slot {
                Slot::Bound(paths) => paths,
                Slot::Absent(_) => &[],
            };
            paths.iter().map(move |path| (*action, *path))
        })
    }

    /// Whether an instance of OpenXR `1.minor` with `extensions` enabled
    /// knows this profile, so that its bindings may be suggested.
    #[must_use]
    pub fn available(&self, minor: u16, extensions: &[&str]) -> bool {
        self.requires.iter().any(|requirement| match requirement {
            Requirement::Core { minor: since } => minor >= *since,
            Requirement::Extension(name) => extensions.contains(name),
        })
    }
}

/// The profile with this path, if one of the tables is for it.
#[must_use]
pub fn profile(path: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.path == path)
}

/// Every extension some table needs, for V1 to enable where the runtime
/// offers it.
pub const EXTENSIONS: [&str; 3] = [
    "XR_VALVE_frame_controller_interaction",
    "XR_FB_touch_controller_pro",
    "XR_BD_controller_interaction",
];

const CORE_1_0: &[Requirement] = &[Requirement::Core { minor: 0 }];
const CORE_1_1: &[Requirement] = &[Requirement::Core { minor: 1 }];

const L_STICK: Slot = Slot::Bound(&["/user/hand/left/input/thumbstick"]);
const R_STICK: Slot = Slot::Bound(&["/user/hand/right/input/thumbstick"]);
const L_TRIGGER: Slot = Slot::Bound(&["/user/hand/left/input/trigger/value"]);
const R_TRIGGER: Slot = Slot::Bound(&["/user/hand/right/input/trigger/value"]);
const L_SQUEEZE: Slot = Slot::Bound(&["/user/hand/left/input/squeeze/value"]);
const R_SQUEEZE: Slot = Slot::Bound(&["/user/hand/right/input/squeeze/value"]);
const L_CLICK: Slot = Slot::Bound(&["/user/hand/left/input/thumbstick/click"]);
const R_CLICK: Slot = Slot::Bound(&["/user/hand/right/input/thumbstick/click"]);
const R_A: Slot = Slot::Bound(&["/user/hand/right/input/a/click"]);
const R_B: Slot = Slot::Bound(&["/user/hand/right/input/b/click"]);
const R_X: Slot = Slot::Bound(&["/user/hand/right/input/x/click"]);
const R_Y: Slot = Slot::Bound(&["/user/hand/right/input/y/click"]);
const L_A: Slot = Slot::Bound(&["/user/hand/left/input/a/click"]);
const L_B: Slot = Slot::Bound(&["/user/hand/left/input/b/click"]);
const L_X: Slot = Slot::Bound(&["/user/hand/left/input/x/click"]);
const L_Y: Slot = Slot::Bound(&["/user/hand/left/input/y/click"]);
const L_MENU: Slot = Slot::Bound(&["/user/hand/left/input/menu/click"]);
const R_MENU: Slot = Slot::Bound(&["/user/hand/right/input/menu/click"]);
const L_VIEW: Slot = Slot::Bound(&["/user/hand/left/input/view/click"]);
const L_DPAD_UP: Slot = Slot::Bound(&["/user/hand/left/input/dpad_up/click"]);
const L_DPAD_DOWN: Slot = Slot::Bound(&["/user/hand/left/input/dpad_down/click"]);
const L_DPAD_LEFT: Slot = Slot::Bound(&["/user/hand/left/input/dpad_left/click"]);
const L_DPAD_RIGHT: Slot = Slot::Bound(&["/user/hand/left/input/dpad_right/click"]);
const L_SHOULDER: Slot = Slot::Bound(&["/user/hand/left/input/shoulder/click"]);
const R_SHOULDER: Slot = Slot::Bound(&["/user/hand/right/input/shoulder/click"]);
// The press is the pad's force: the Index's trackpad has no click.
const L_TRACKPAD: Slot = Slot::Bound(&["/user/hand/left/input/trackpad/force"]);
const R_TRACKPAD: Slot = Slot::Bound(&["/user/hand/right/input/trackpad/force"]);
// A boolean bound to a float action reads 0.0 or 1.0 (11.4).
const L_SELECT: Slot = Slot::Bound(&["/user/hand/left/input/select/click"]);
const R_SELECT: Slot = Slot::Bound(&["/user/hand/right/input/select/click"]);
const BOTH_MENUS: Slot = Slot::Bound(&[
    "/user/hand/left/input/menu/click",
    "/user/hand/right/input/menu/click",
]);
const NONE: Slot = Slot::Absent(Gap::NotOnController);
/// The recentre's slot in every table: no suggestion.
const RECENTRE: (Action, Slot) = (Action::Recentre, Slot::Absent(Gap::Unbound));
const NO_SHOULDERS: [(Action, Slot); 2] =
    [(Action::LeftShoulder, NONE), (Action::RightShoulder, NONE)];
const NO_TRACKPADS: [(Action, Slot); 2] =
    [(Action::LeftTrackpad, NONE), (Action::RightTrackpad, NONE)];
const NO_DPAD: [(Action, Slot); 4] = [
    (Action::DPadUp, Slot::Absent(Gap::DPad)),
    (Action::DPadDown, Slot::Absent(Gap::DPad)),
    (Action::DPadLeft, Slot::Absent(Gap::DPad)),
    (Action::DPadRight, Slot::Absent(Gap::DPad)),
];

/// **The Oculus Touch layout**, which every Meta controller and the Pico 4
/// share: X and Y on the left hand with the menu button, A and B on the
/// right with the system button.
const TOUCH: [(Action, Slot); ACTION_COUNT] = [
    (Action::LeftStick, L_STICK),
    (Action::RightStick, R_STICK),
    (Action::LeftTrigger, L_TRIGGER),
    (Action::RightTrigger, R_TRIGGER),
    (Action::LeftGrip, L_SQUEEZE),
    (Action::RightGrip, R_SQUEEZE),
    (Action::South, R_A),
    (Action::East, R_B),
    (Action::West, L_X),
    (Action::North, L_Y),
    (Action::Start, L_MENU),
    (Action::View, Slot::Absent(Gap::ByScheme)),
    (Action::LeftStickClick, L_CLICK),
    (Action::RightStickClick, R_CLICK),
    NO_DPAD[0],
    NO_DPAD[1],
    NO_DPAD[2],
    NO_DPAD[3],
    NO_SHOULDERS[0],
    NO_SHOULDERS[1],
    NO_TRACKPADS[0],
    NO_TRACKPADS[1],
    RECENTRE,
];

/// **The Valve Index**: an `a` and a `b` on each hand, no menu button, and
/// a trackpad under each stick, whose press the scheme makes Menu and View.
const INDEX: [(Action, Slot); ACTION_COUNT] = [
    (Action::LeftStick, L_STICK),
    (Action::RightStick, R_STICK),
    (Action::LeftTrigger, L_TRIGGER),
    (Action::RightTrigger, R_TRIGGER),
    (Action::LeftGrip, L_SQUEEZE),
    (Action::RightGrip, R_SQUEEZE),
    (Action::South, R_A),
    (Action::East, R_B),
    (Action::West, L_A),
    (Action::North, L_B),
    (Action::Start, Slot::Absent(Gap::Reserved)),
    (Action::View, Slot::Absent(Gap::ByScheme)),
    (Action::LeftStickClick, L_CLICK),
    (Action::RightStickClick, R_CLICK),
    NO_DPAD[0],
    NO_DPAD[1],
    NO_DPAD[2],
    NO_DPAD[3],
    NO_SHOULDERS[0],
    NO_SHOULDERS[1],
    (Action::LeftTrackpad, L_TRACKPAD),
    (Action::RightTrackpad, R_TRACKPAD),
    RECENTRE,
];

/// **The Steam Frame**: a pad split in two. A, B, X and Y and the menu
/// button on the right hand; a D-pad and the View button on the left; and
/// grips, triggers and shoulder buttons on each.
const FRAME: [(Action, Slot); ACTION_COUNT] = [
    (Action::LeftStick, L_STICK),
    (Action::RightStick, R_STICK),
    (Action::LeftTrigger, L_TRIGGER),
    (Action::RightTrigger, R_TRIGGER),
    // The grips are read too: the owner's map puts the bumpers on the
    // shoulder buttons (2026-10-03), and a scheme may use the grips.
    (Action::LeftGrip, L_SQUEEZE),
    (Action::RightGrip, R_SQUEEZE),
    (Action::South, R_A),
    (Action::East, R_B),
    (Action::West, R_X),
    (Action::North, R_Y),
    (Action::Start, R_MENU),
    (Action::View, L_VIEW),
    (Action::LeftStickClick, L_CLICK),
    (Action::RightStickClick, R_CLICK),
    (Action::DPadUp, L_DPAD_UP),
    (Action::DPadDown, L_DPAD_DOWN),
    (Action::DPadLeft, L_DPAD_LEFT),
    (Action::DPadRight, L_DPAD_RIGHT),
    (Action::LeftShoulder, L_SHOULDER),
    (Action::RightShoulder, R_SHOULDER),
    NO_TRACKPADS[0],
    NO_TRACKPADS[1],
    RECENTRE,
];

/// **The fallback**: a select and a menu button on each hand, which every
/// runtime must offer. Enough to fire and to open the mission menu.
const SIMPLE: [(Action, Slot); ACTION_COUNT] = [
    (Action::LeftStick, NONE),
    (Action::RightStick, NONE),
    (Action::LeftTrigger, L_SELECT),
    (Action::RightTrigger, R_SELECT),
    (Action::LeftGrip, NONE),
    (Action::RightGrip, NONE),
    (Action::South, NONE),
    (Action::East, NONE),
    (Action::West, NONE),
    (Action::North, NONE),
    (Action::Start, BOTH_MENUS),
    (Action::View, NONE),
    (Action::LeftStickClick, NONE),
    (Action::RightStickClick, NONE),
    NO_DPAD[0],
    NO_DPAD[1],
    NO_DPAD[2],
    NO_DPAD[3],
    NO_SHOULDERS[0],
    NO_SHOULDERS[1],
    NO_TRACKPADS[0],
    NO_TRACKPADS[1],
    RECENTRE,
];

const SPEC_6_4: &str = "OpenXR 1.1 specification, 6.4 Interaction Profile Paths; \
                        registry xr.xml 1.1.63";

/// **Every table**, the controller-specific ones first. A runtime picks one
/// profile per hand from those suggested; ALVR presents its controllers as
/// one of these, by its own emulation setting.
pub static PROFILES: [Profile; 9] = [
    Profile {
        path: "/interaction_profiles/valve/frame_controller_valve",
        name: "Steam Frame controllers",
        serves: "Steam Frame",
        family: Family::Frame,
        requires: &[Requirement::Extension(
            "XR_VALVE_frame_controller_interaction",
        )],
        source: "XR_VALVE_frame_controller_interaction, Valve's Steamworks page \
                 'Steam Frame Input' (partner.steamgames.com/doc/steamhardware/\
                 steamframe/input) and ValveSoftware/Unity \
                 com.valvesoftware.openxr.utils; not in the Khronos registry at \
                 1.1.63. Without it SteamVR presents the Frame as Oculus Touch.",
        slots: FRAME,
    },
    Profile {
        path: "/interaction_profiles/valve/index_controller",
        name: "Valve Index controllers",
        serves: "Valve Index",
        family: Family::Index,
        requires: CORE_1_0,
        source: SPEC_6_4,
        slots: INDEX,
    },
    Profile {
        path: "/interaction_profiles/meta/touch_pro_controller",
        name: "Meta Quest Touch Pro controllers",
        serves: "Quest Pro",
        family: Family::Touch,
        requires: CORE_1_1,
        source: "OpenXR 1.1 specification, 6.4; XR_FB_touch_controller_pro \
                 promoted and renamed in 1.1 (registry xr.xml 1.1.63)",
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/facebook/touch_controller_pro",
        name: "Meta Quest Touch Pro controllers",
        serves: "Quest Pro, on a 1.0 runtime",
        family: Family::Touch,
        requires: &[Requirement::Extension("XR_FB_touch_controller_pro")],
        source: "XR_FB_touch_controller_pro (extension 168), registry xr.xml 1.1.63",
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/meta/touch_controller_quest_2",
        name: "Quest 2 controllers",
        serves: "Quest 2",
        family: Family::Touch,
        requires: CORE_1_1,
        source: "OpenXR 1.1 specification, 6.4; legacy Touch profiles promoted \
                 in 1.1 (registry xr.xml 1.1.63)",
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/meta/touch_controller_quest_1_rift_s",
        name: "Quest and Rift S controllers",
        serves: "Quest 1, Rift S",
        family: Family::Touch,
        requires: CORE_1_1,
        source: "OpenXR 1.1 specification, 6.4; legacy Touch profiles promoted \
                 in 1.1 (registry xr.xml 1.1.63)",
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/oculus/touch_controller",
        name: "Oculus Touch controllers",
        serves: "Quest 1, Quest 2, Quest Pro and Rift S on any runtime",
        family: Family::Touch,
        requires: CORE_1_0,
        source: SPEC_6_4,
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/bytedance/pico4_controller",
        name: "PICO 4 controllers",
        serves: "Pico 4",
        family: Family::Touch,
        requires: &[
            Requirement::Core { minor: 1 },
            Requirement::Extension("XR_BD_controller_interaction"),
        ],
        source: "XR_BD_controller_interaction (extension 385), promoted to \
                 OpenXR 1.1 (registry xr.xml 1.1.63)",
        slots: TOUCH,
    },
    Profile {
        path: "/interaction_profiles/khr/simple_controller",
        name: "VR controllers",
        serves: "any controller, as the fallback",
        family: Family::Simple,
        requires: CORE_1_0,
        source: SPEC_6_4,
        slots: SIMPLE,
    },
];

#[cfg(test)]
mod tests {
    use super::super::actions::ActionKind;
    use super::super::registry::{COMPONENTS, Components, Reserved};
    use super::*;
    use std::collections::HashSet;

    fn components(profile: &Profile) -> &'static Components {
        COMPONENTS
            .iter()
            .find(|components| components.profile == profile.path)
            .unwrap_or_else(|| panic!("no component list for {}", profile.path))
    }

    fn component(profile: &Profile, path: &str) -> Option<(PathKind, Reserved)> {
        components(profile)
            .inputs
            .iter()
            .find(|(input, ..)| *input == path)
            .map(|(_, kind, reserved)| (*kind, *reserved))
    }

    /// **The owner's map as rules**: for each action, the inputs that carry
    /// it, in order of preference. The first a profile has is the one its
    /// table must bind; a profile with none must leave the action absent.
    fn candidates(action: Action) -> &'static [&'static str] {
        match action {
            Action::LeftStick => &["/user/hand/left/input/thumbstick"],
            Action::RightStick => &["/user/hand/right/input/thumbstick"],
            Action::LeftTrigger => &[
                "/user/hand/left/input/trigger/value",
                "/user/hand/left/input/select/click",
            ],
            Action::RightTrigger => &[
                "/user/hand/right/input/trigger/value",
                "/user/hand/right/input/select/click",
            ],
            Action::LeftGrip => &[
                "/user/hand/left/input/squeeze/value",
                "/user/hand/left/input/squeeze/click",
            ],
            Action::RightGrip => &[
                "/user/hand/right/input/squeeze/value",
                "/user/hand/right/input/squeeze/click",
            ],
            Action::South => &["/user/hand/right/input/a/click"],
            Action::East => &["/user/hand/right/input/b/click"],
            // X and Y wherever they are; on a controller with neither, the
            // left hand's lower and upper buttons.
            Action::West => &[
                "/user/hand/left/input/x/click",
                "/user/hand/right/input/x/click",
                "/user/hand/left/input/a/click",
            ],
            Action::North => &[
                "/user/hand/left/input/y/click",
                "/user/hand/right/input/y/click",
                "/user/hand/left/input/b/click",
            ],
            Action::Start => &[
                "/user/hand/left/input/menu/click",
                "/user/hand/right/input/menu/click",
            ],
            Action::View => &["/user/hand/left/input/view/click"],
            Action::LeftStickClick => &["/user/hand/left/input/thumbstick/click"],
            Action::RightStickClick => &["/user/hand/right/input/thumbstick/click"],
            Action::DPadUp => &["/user/hand/left/input/dpad_up/click"],
            Action::DPadDown => &["/user/hand/left/input/dpad_down/click"],
            Action::DPadLeft => &["/user/hand/left/input/dpad_left/click"],
            Action::DPadRight => &["/user/hand/left/input/dpad_right/click"],
            Action::LeftShoulder => &["/user/hand/left/input/shoulder/click"],
            Action::RightShoulder => &["/user/hand/right/input/shoulder/click"],
            Action::LeftTrackpad => &["/user/hand/left/input/trackpad/force"],
            Action::RightTrackpad => &["/user/hand/right/input/trackpad/force"],
            // Not a pad control: no table binds it.
            Action::Recentre => &[],
        }
    }

    #[test]
    fn every_table_lists_every_action_in_order() {
        for profile in &PROFILES {
            for (index, (action, _)) in profile.slots.iter().enumerate() {
                assert_eq!(*action, Action::ALL[index], "{}", profile.path);
            }
        }
    }

    #[test]
    fn every_path_is_one_the_profile_has_and_fits_its_action() {
        for profile in &PROFILES {
            for (action, path) in profile.bindings() {
                let Some((kind, reserved)) = component(profile, path) else {
                    panic!("{} has no {path}", profile.path);
                };
                assert_eq!(reserved, Reserved::No, "{path} is the runtime's");
                // 11.4: a vector takes only a parent with x and y; a float
                // takes a value or a boolean (as 0 or 1); a boolean takes a
                // boolean or a value past the runtime's threshold. Ours are
                // all booleans, so that a pull is judged by the pad's own.
                let fits = match action.kind() {
                    ActionKind::Vector2 => kind == PathKind::Vector2,
                    ActionKind::Float => kind != PathKind::Vector2,
                    ActionKind::Boolean => kind == PathKind::Boolean,
                };
                assert!(fits, "{}: {action:?} on {path}", profile.path);
            }
        }
    }

    #[test]
    fn every_table_is_the_owners_map_applied_to_its_controller() {
        for profile in &PROFILES {
            for action in Action::ALL {
                let first = candidates(action)
                    .iter()
                    .find(|path| component(profile, path).is_some());
                match (profile.slot(action), first) {
                    (Slot::Bound(paths), Some(first)) => {
                        assert!(paths.contains(first), "{}: {action:?}", profile.path);
                        for path in paths {
                            assert!(
                                candidates(action).contains(path),
                                "{}: {action:?} on {path}",
                                profile.path
                            );
                        }
                    }
                    (Slot::Absent(_), None) => {}
                    (slot, first) => {
                        panic!("{}: {action:?} is {slot:?}, {first:?}", profile.path)
                    }
                }
            }
        }
    }

    #[test]
    fn a_gap_says_why() {
        for profile in &PROFILES {
            for action in Action::ALL {
                let Slot::Absent(gap) = profile.slot(action) else {
                    continue;
                };
                let dpad = matches!(
                    action,
                    Action::DPadUp | Action::DPadDown | Action::DPadLeft | Action::DPadRight
                );
                // The D-pad's gap is always the seam, and the seam is only
                // ever the D-pad's.
                assert_eq!(dpad, gap == Gap::DPad, "{}: {action:?}", profile.path);
                // The player's to bind: the recentre, and nothing else.
                assert_eq!(
                    action == Action::Recentre,
                    gap == Gap::Unbound,
                    "{}: {action:?}",
                    profile.path
                );
                if gap == Gap::Reserved {
                    // Only where the runtime's own button is all there is.
                    assert!(
                        components(profile)
                            .inputs
                            .iter()
                            .any(|(_, _, reserved)| *reserved == Reserved::System),
                        "{}",
                        profile.path
                    );
                }
            }
        }
    }

    #[test]
    fn each_of_the_owners_controllers_has_a_table() {
        for path in [
            "/interaction_profiles/valve/index_controller",
            "/interaction_profiles/valve/frame_controller_valve",
            "/interaction_profiles/meta/touch_pro_controller",
            "/interaction_profiles/meta/touch_controller_quest_2",
            "/interaction_profiles/meta/touch_controller_quest_1_rift_s",
            "/interaction_profiles/oculus/touch_controller",
            "/interaction_profiles/bytedance/pico4_controller",
            "/interaction_profiles/khr/simple_controller",
        ] {
            assert!(profile(path).is_some(), "{path}");
        }
        let paths: HashSet<_> = PROFILES.iter().map(|profile| profile.path).collect();
        assert_eq!(paths.len(), PROFILES.len());
        assert_eq!(COMPONENTS.len(), PROFILES.len());
    }

    #[test]
    fn every_hands_own_control_is_on_its_own_hand() {
        for profile in &PROFILES {
            for (action, path) in profile.bindings() {
                let hand = match action {
                    Action::LeftStick
                    | Action::LeftTrigger
                    | Action::LeftGrip
                    | Action::LeftStickClick
                    | Action::LeftShoulder
                    | Action::LeftTrackpad => "/user/hand/left/",
                    Action::RightStick
                    | Action::RightTrigger
                    | Action::RightGrip
                    | Action::RightStickClick
                    | Action::RightShoulder
                    | Action::RightTrackpad => "/user/hand/right/",
                    _ => continue,
                };
                assert!(path.starts_with(hand), "{}: {action:?}", profile.path);
            }
        }
    }

    #[test]
    fn a_profile_is_offered_only_where_the_instance_knows_it() {
        let index = profile("/interaction_profiles/valve/index_controller").unwrap();
        let quest_2 = profile("/interaction_profiles/meta/touch_controller_quest_2").unwrap();
        let pico = profile("/interaction_profiles/bytedance/pico4_controller").unwrap();
        let frame = profile("/interaction_profiles/valve/frame_controller_valve").unwrap();
        assert!(index.available(0, &[]));
        assert!(!quest_2.available(0, &[]));
        assert!(quest_2.available(1, &[]));
        assert!(!pico.available(0, &[]));
        assert!(pico.available(0, &["XR_BD_controller_interaction"]));
        assert!(pico.available(1, &[]));
        assert!(!frame.available(1, &[]));
        assert!(frame.available(0, &["XR_VALVE_frame_controller_interaction"]));
        for profile in &PROFILES {
            assert!(profile.available(1, &EXTENSIONS), "{}", profile.path);
            for requirement in profile.requires {
                if let Requirement::Extension(name) = requirement {
                    assert!(EXTENSIONS.contains(name), "{name}");
                }
            }
        }
    }

    #[test]
    fn each_family_is_the_layout_its_controllers_share() {
        for table in &PROFILES {
            let has = |action| matches!(table.slot(action), Slot::Bound(_));
            let fits = match table.family {
                Family::Frame => {
                    has(Action::DPadUp) && has(Action::View) && has(Action::LeftShoulder)
                }
                Family::Index => {
                    has(Action::LeftTrackpad) && !has(Action::Start) && !has(Action::View)
                }
                Family::Touch => has(Action::Start) && has(Action::West) && !has(Action::View),
                Family::Simple => has(Action::Start) && !has(Action::South),
            };
            assert!(fits, "{}", table.path);
        }
    }

    #[test]
    fn every_path_is_well_formed() {
        for profile in &PROFILES {
            assert!(profile.path.starts_with("/interaction_profiles/"));
            for (_, path) in profile.bindings() {
                assert!(
                    path.starts_with("/user/hand/left/input/")
                        || path.starts_with("/user/hand/right/input/"),
                    "{path}"
                );
                assert!(
                    path.bytes().all(|byte| byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || b"-_./".contains(&byte)),
                    "{path}"
                );
            }
        }
    }
}
