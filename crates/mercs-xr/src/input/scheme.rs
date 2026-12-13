//! **The schemes**: how a controller's controls become a pad's sixteen
//! buttons (V6b, the owner's answer 8 to wave 1).
//!
//! The pad has View (a tap for the autopilot, a hold for every button's
//! second action) and a D-pad (four actions, and the Command Computer's rows),
//! and of the owner's controllers only the Steam Frame has both. So a scheme
//! makes them out of what a controller does have, **as data**: per family of
//! controllers, a [`Layout`] of plain binds, [`Chord`]s (two buttons pressed
//! together give a third) and at most one [`Overlay`] (a control held turns a
//! stick into a D-pad, flicked, and may lend other controls new meanings).
//! [`Mapper`] runs a layout over the session's readings a frame at a time.
//!
//! Three schemes, picked by the lever [`SCHEME_ENV`] so they can be tried in
//! flight (`docs/vr-controllers.md` has the tables and what to try):
//!
//! - **`grip`**, the default: the left grip held raises the overlay, its
//!   stick the D-pad and its trigger the left bumper; View is two face buttons
//!   pressed together. Nothing of the pad is out of reach.
//! - **`stick-click`**: the grips stay the bumpers; the left stick's click
//!   held raises the overlay and tapped is still L3; View the same chords.
//! - **`pad`**: the plain map, each control to its namesake: the reference.
//!
//! The Steam Frame has the whole pad and its own map under every scheme (the
//! owner's: shoulders to the bumpers, its D-pad to the D-pad); `grip` and
//! `stick-click` add its spare left grip as a second View, since its own View
//! is under the left thumb with the D-pad.
//!
//! **Nothing here decides what a pad button does in the game**: that stays
//! the player's `controls.json`, through `pad_bindings`. A scheme only
//! decides which of the controller's controls press which pad button.

use std::ops::RangeInclusive;

use super::actions::{ACTION_COUNT, Action, ActionKind};
use super::mapping::{ActionSnapshot, GAMEPAD_BUTTON_COUNT, GamepadButton as Pad, GamepadState};
use super::profiles::{Family, profile};

/// **The lever**: `grip`, `stick-click` or `pad`; unset or unread is
/// [`Scheme::Grip`].
pub const SCHEME_ENV: &str = "MERCS_VR_SCHEME";
/// **The chord window's lever**, in milliseconds, within [`CHORD_MS`].
pub const CHORD_ENV: &str = "MERCS_VR_CHORD_MS";
/// How close together a chord's two buttons must go down: about five frames
/// at 90 Hz, room to roll a thumb across two buttons. A chord's buttons each
/// wait this long before counting alone. This project's own figure, for
/// tuning in flight.
pub const CHORD_SECONDS: f64 = 0.06;
/// The window the lever may set, in milliseconds.
pub const CHORD_MS: RangeInclusive<u32> = 10..=250;
/// An overlay raised and dropped within this, with nothing else used meanwhile,
/// is a tap: the pad's own figure for View (`pad_bindings::TAP_SECONDS`).
pub const TAP_SECONDS: f64 = 0.4;
/// How far a stick leans to flick the D-pad: the pad's own step for a menu
/// (`pad_bindings::STICK_STEP`).
pub const FLICK: f32 = 0.5;
/// How near the centre a stick must come back before it flicks again.
pub const CENTRE: f32 = 0.3;

/// **Which scheme the controllers are read through.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scheme {
    /// The left grip raises the overlay; View by chord.
    #[default]
    Grip,
    /// The left stick's click held raises the overlay; View by chord.
    StickClick,
    /// Each control to its namesake, nothing composed.
    Pad,
}

impl Scheme {
    pub const ALL: [Self; 3] = [Self::Grip, Self::StickClick, Self::Pad];

    /// The lever's word for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grip => "grip",
            Self::StickClick => "stick-click",
            Self::Pad => "pad",
        }
    }

    /// The scheme a lever's word names: its name, any case, `_` for `-`.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        let word = word.trim().to_ascii_lowercase().replace('_', "-");
        Self::ALL.into_iter().find(|scheme| scheme.name() == word)
    }

    /// The layout for a family of controllers; `None` (a profile the tables
    /// do not know, or none reported yet) reads each action as its namesake.
    #[must_use]
    pub fn layout(self, family: Option<Family>) -> &'static Layout {
        match (self, family) {
            (_, None) => &AS_NAMED,
            (_, Some(Family::Simple)) => &SIMPLE,
            (Self::Pad, Some(Family::Frame)) => &FRAME_PAD,
            (Self::Grip | Self::StickClick, Some(Family::Frame)) => &FRAME_GRIP_VIEW,
            (Self::Pad, Some(Family::Index)) => &INDEX_PAD,
            (Self::Grip, Some(Family::Index)) => &INDEX_GRIP,
            (Self::StickClick, Some(Family::Index)) => &INDEX_STICK_CLICK,
            (Self::Pad, Some(Family::Touch)) => &TOUCH_PAD,
            (Self::Grip, Some(Family::Touch)) => &TOUCH_GRIP,
            (Self::StickClick, Some(Family::Touch)) => &TOUCH_STICK_CLICK,
        }
    }
}

/// **The levers' reading**: the scheme, the chord window, and a line for the
/// notice bar for each value that did not read (it then takes the default).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub scheme: Scheme,
    pub chord_seconds: f64,
    pub warnings: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scheme: Scheme::default(),
            chord_seconds: CHORD_SECONDS,
            warnings: Vec::new(),
        }
    }
}

impl Settings {
    /// [`SCHEME_ENV`] and [`CHORD_ENV`], as the process has them.
    #[must_use]
    pub fn from_env() -> Self {
        let scheme = std::env::var(SCHEME_ENV).ok();
        let chord = std::env::var(CHORD_ENV).ok();
        Self::read(scheme.as_deref(), chord.as_deref())
    }

    /// The two levers' values, each unset or empty for its default.
    #[must_use]
    pub fn read(scheme: Option<&str>, chord_ms: Option<&str>) -> Self {
        let mut settings = Self::default();
        if let Some(word) = scheme.filter(|word| !word.trim().is_empty()) {
            match Scheme::parse(word) {
                Some(scheme) => settings.scheme = scheme,
                None => settings.warnings.push(format!(
                    "{SCHEME_ENV}={word} is not a scheme (grip, stick-click, pad); using {}",
                    settings.scheme.name()
                )),
            }
        }
        if let Some(word) = chord_ms.filter(|word| !word.trim().is_empty()) {
            match word.trim().parse::<u32>() {
                Ok(ms) if CHORD_MS.contains(&ms) => settings.chord_seconds = f64::from(ms) / 1000.0,
                _ => settings.warnings.push(format!(
                    "{CHORD_ENV}={word} is not {}..={} milliseconds; using {}",
                    CHORD_MS.start(),
                    CHORD_MS.end(),
                    CHORD_SECONDS * 1000.0
                )),
            }
        }
        settings
    }
}

/// One of the two sticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stick {
    Left,
    Right,
}

impl Stick {
    const fn action(self) -> Action {
        match self {
            Self::Left => Action::LeftStick,
            Self::Right => Action::RightStick,
        }
    }
}

/// **Two buttons pressed together give a third.** Each waits
/// [`CHORD_SECONDS`] for the other before it counts alone (a quick tap
/// inside the window still counts, on its release); together, the chord's
/// button is held for as long as both are, and the one left held afterwards
/// counts for nothing until it is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub keys: [Action; 2],
    pub gives: Pad,
}

/// **A control held to change what others mean.** While it is held its
/// stick reads centred and its flicks press the D-pad: a lean past [`FLICK`]
/// from the centre presses the direction it leans most, held until the stick
/// comes back within [`CENTRE`]. A stick already leaning when the overlay
/// rises flicks nothing until it has been back to the centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlay {
    /// Held, it raises the overlay; it presses nothing itself.
    pub raised_by: Action,
    /// The pad button a tap of it gives (raised and dropped within
    /// [`TAP_SECONDS`] with nothing else used), on the release.
    pub tap: Option<Pad>,
    /// The stick that becomes the D-pad.
    pub stick: Stick,
    /// What other controls press while it is held, in place of their own
    /// binds. A trigger bound here gives no pull meanwhile.
    pub binds: &'static [(Action, Pad)],
    /// While any of these is held the stick is a stick again, so that a
    /// fire group on a held control does not stop the legs.
    pub frees_stick: &'static [Action],
}

/// **One family's map**: what each control presses, the chords, the overlay.
/// The sticks and the triggers' pulls pass through unless the overlay takes
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub binds: &'static [(Action, Pad)],
    pub chords: &'static [Chord],
    pub overlay: Option<Overlay>,
    /// **A control that recentres the head** (V4), besides the
    /// [`Action::Recentre`] action the runtime's binding screen can bind.
    /// None in every layout yet: which control (the Steam Frame's right
    /// grip, say) is the owner's call with the scheme's revisit.
    pub recentre: Option<Action>,
}

impl Layout {
    /// What `action` presses alone, if anything.
    #[must_use]
    pub fn bind(&self, action: Action) -> Option<Pad> {
        self.binds
            .iter()
            .find(|(bound, _)| *bound == action)
            .map(|(_, button)| *button)
    }
}

use Action as A;

/// **Each action to the pad button it is named for**: for a profile the
/// tables do not know, whose bound actions are read at their word.
static AS_NAMED: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::View, Pad::View),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::DPadUp, Pad::DPadUp),
        (A::DPadDown, Pad::DPadDown),
        (A::DPadLeft, Pad::DPadLeft),
        (A::DPadRight, Pad::DPadRight),
        (A::LeftGrip, Pad::LeftBumper),
        (A::RightGrip, Pad::RightBumper),
        (A::LeftShoulder, Pad::LeftBumper),
        (A::RightShoulder, Pad::RightBumper),
        (A::LeftTrackpad, Pad::Menu),
        (A::RightTrackpad, Pad::View),
    ],
    chords: &[],
    overlay: None,
    recentre: None,
};

/// The simple controller: a select (the triggers) and a menu on each hand.
static SIMPLE: Layout = Layout {
    binds: &[(A::Start, Pad::Menu)],
    chords: &[],
    overlay: None,
    recentre: None,
};

/// **The Steam Frame, the owner's map**: its shoulders the bumpers, its
/// D-pad the D-pad, View and Menu their own; the grips spare.
static FRAME_PAD: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::View, Pad::View),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::DPadUp, Pad::DPadUp),
        (A::DPadDown, Pad::DPadDown),
        (A::DPadLeft, Pad::DPadLeft),
        (A::DPadRight, Pad::DPadRight),
        (A::LeftShoulder, Pad::LeftBumper),
        (A::RightShoulder, Pad::RightBumper),
    ],
    chords: &[],
    overlay: None,
    recentre: None,
};

/// **The Steam Frame with its left grip a second View**: the Frame's View
/// is under the left thumb, as its D-pad and the left stick's click are, so
/// View plus either was out of reach; a grip holds it while the thumb works.
static FRAME_GRIP_VIEW: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::View, Pad::View),
        (A::LeftGrip, Pad::View),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::DPadUp, Pad::DPadUp),
        (A::DPadDown, Pad::DPadDown),
        (A::DPadLeft, Pad::DPadLeft),
        (A::DPadRight, Pad::DPadRight),
        (A::LeftShoulder, Pad::LeftBumper),
        (A::RightShoulder, Pad::RightBumper),
    ],
    chords: &[],
    overlay: None,
    recentre: None,
};

/// **The grip overlay**: the left grip held makes the left stick the D-pad
/// and the left trigger the left bumper (the whole hand squeezed is the
/// fourth fire group), and the trigger held gives the stick back.
const GRIP_OVERLAY: Overlay = Overlay {
    raised_by: A::LeftGrip,
    tap: None,
    stick: Stick::Left,
    binds: &[(A::LeftTrigger, Pad::LeftBumper)],
    frees_stick: &[A::LeftTrigger],
};

/// **The stick-click overlay**: the left stick's click held makes that stick
/// the D-pad; tapped, it is still L3.
const STICK_CLICK_OVERLAY: Overlay = Overlay {
    raised_by: A::LeftStickClick,
    tap: Some(Pad::LeftStick),
    stick: Stick::Left,
    binds: &[],
    frees_stick: &[],
};

/// View from either thumb's pair of face buttons, so that a thumb is always
/// free for the second action: A and B (the right thumb) leave the left
/// thumb its stick, X, Y and Menu; X and Y leave the right thumb A, B and R3.
const VIEW_CHORDS: &[Chord] = &[
    Chord {
        keys: [A::South, A::East],
        gives: Pad::View,
    },
    Chord {
        keys: [A::West, A::North],
        gives: Pad::View,
    },
];

/// The Index's left `a` and `b` (West and North here) together.
const INDEX_VIEW_CHORD: &[Chord] = &[Chord {
    keys: [A::West, A::North],
    gives: Pad::View,
}];

/// **The Valve Index, plain**: the trackpads pressed are Menu (left, the
/// owner's answer) and View (right, so the left thumb stays free for X, Y,
/// L3 and the stick while View is held).
static INDEX_PAD: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::LeftTrackpad, Pad::Menu),
        (A::RightTrackpad, Pad::View),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::LeftGrip, Pad::LeftBumper),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: &[],
    overlay: None,
    recentre: None,
};

static INDEX_GRIP: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::LeftTrackpad, Pad::Menu),
        (A::RightTrackpad, Pad::View),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: INDEX_VIEW_CHORD,
    overlay: Some(GRIP_OVERLAY),
    recentre: None,
};

static INDEX_STICK_CLICK: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::LeftTrackpad, Pad::Menu),
        (A::RightTrackpad, Pad::View),
        (A::RightStickClick, Pad::RightStick),
        (A::LeftGrip, Pad::LeftBumper),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: INDEX_VIEW_CHORD,
    overlay: Some(STICK_CLICK_OVERLAY),
    recentre: None,
};

/// **Touch, plain**: V6's map, no View and no D-pad.
static TOUCH_PAD: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::LeftGrip, Pad::LeftBumper),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: &[],
    overlay: None,
    recentre: None,
};

static TOUCH_GRIP: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::LeftStickClick, Pad::LeftStick),
        (A::RightStickClick, Pad::RightStick),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: VIEW_CHORDS,
    overlay: Some(GRIP_OVERLAY),
    recentre: None,
};

static TOUCH_STICK_CLICK: Layout = Layout {
    binds: &[
        (A::South, Pad::South),
        (A::East, Pad::East),
        (A::West, Pad::West),
        (A::North, Pad::North),
        (A::Start, Pad::Menu),
        (A::RightStickClick, Pad::RightStick),
        (A::LeftGrip, Pad::LeftBumper),
        (A::RightGrip, Pad::RightBumper),
    ],
    chords: VIEW_CHORDS,
    overlay: Some(STICK_CLICK_OVERLAY),
    recentre: None,
};

/// Where a chord's button stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Key {
    Up,
    /// Down, waiting for its partner since this time.
    Pending {
        since: f64,
    },
    /// Counting alone.
    Own,
    /// Part of this chord, by its index in the layout.
    Chorded(usize),
    /// Left held after its chord ended: nothing until let go.
    Spent,
}

/// The overlay's stick.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Flick {
    /// Leaning since before it could flick: waits for the centre.
    Disarmed,
    Armed,
    Pressed(Pad),
}

/// **A scheme run over the session's readings**, one frame at a time: the
/// chords' and the overlay's state between frames.
#[derive(Debug, Clone)]
pub struct Mapper {
    scheme: Scheme,
    held_past: f32,
    chord_seconds: f64,
    /// The family the state belongs to; `None` before the first connected
    /// frame.
    family: Option<Option<Family>>,
    keys: [Key; ACTION_COUNT],
    /// The overlay's rise time, and whether anything has spent its tap.
    raised: Option<(f64, bool)>,
    flick: Flick,
    before: [bool; ACTION_COUNT],
}

impl Mapper {
    /// `held_past` is the pull past which a grip, a trigger in an overlay or
    /// a trackpad's press counts as held, strictly past as a trigger is: the
    /// caller passes the pad's own (`pad::TRIGGER_HELD` in the client).
    #[must_use]
    pub fn new(scheme: Scheme, held_past: f32) -> Self {
        Self {
            scheme,
            held_past,
            chord_seconds: CHORD_SECONDS,
            family: None,
            keys: [Key::Up; ACTION_COUNT],
            raised: None,
            flick: Flick::Disarmed,
            before: [false; ACTION_COUNT],
        }
    }

    /// The levers' scheme and chord window.
    #[must_use]
    pub fn from_settings(settings: &Settings, held_past: f32) -> Self {
        Self::new(settings.scheme, held_past).with_chord_seconds(settings.chord_seconds)
    }

    #[must_use]
    pub fn with_chord_seconds(mut self, seconds: f64) -> Self {
        self.chord_seconds = seconds;
        self
    }

    #[must_use]
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    fn reset(&mut self) {
        *self = Self {
            family: None,
            ..Self::new(self.scheme, self.held_past).with_chord_seconds(self.chord_seconds)
        };
    }

    /// **One frame**: the session's reading as a pad's.
    pub fn map(&mut self, snapshot: &ActionSnapshot) -> GamepadState {
        if !snapshot.connected {
            self.reset();
            return GamepadState::default();
        }
        let family = snapshot.profile.and_then(profile).map(|table| table.family);
        if self.family != Some(family) {
            self.reset();
            self.family = Some(family);
        }
        let layout = self.scheme.layout(family);
        let now = snapshot.time;
        let held = Action::ALL.map(|action| match action.kind() {
            ActionKind::Boolean => snapshot.boolean(action),
            ActionKind::Float => snapshot.float(action) > self.held_past,
            ActionKind::Vector2 => false,
        });
        let pressed: [bool; ACTION_COUNT] =
            std::array::from_fn(|index| held[index] && !self.before[index]);

        let mut state = GamepadState {
            connected: true,
            left: snapshot.vector2(Action::LeftStick),
            right: snapshot.vector2(Action::RightStick),
            triggers: [
                snapshot.float(Action::LeftTrigger),
                snapshot.float(Action::RightTrigger),
            ],
            profile: snapshot.profile,
            ..GamepadState::default()
        };
        let mut out = [false; GAMEPAD_BUTTON_COUNT];
        // Actions whose own bind does not count this frame.
        let mut taken = [false; ACTION_COUNT];

        if let Some(overlay) = &layout.overlay {
            self.overlay(
                overlay, snapshot, &held, &pressed, &mut state, &mut out, &mut taken,
            );
        }
        self.chords(layout, &held, now, &mut out, &mut taken);
        for (action, button) in layout.binds {
            if !taken[action.index()] && held[action.index()] {
                out[button.index()] = true;
            }
        }
        state.buttons = out;
        // **The head's recentre**: its own action, or the layout's control
        // for it where the layout's other uses have not taken it.
        state.recentre = held[Action::Recentre.index()]
            || layout
                .recentre
                .is_some_and(|action| held[action.index()] && !taken[action.index()]);
        self.before = held;
        state
    }

    #[allow(clippy::too_many_arguments)]
    fn overlay(
        &mut self,
        overlay: &Overlay,
        snapshot: &ActionSnapshot,
        held: &[bool; ACTION_COUNT],
        pressed: &[bool; ACTION_COUNT],
        state: &mut GamepadState,
        out: &mut [bool; GAMEPAD_BUTTON_COUNT],
        taken: &mut [bool; ACTION_COUNT],
    ) {
        let now = snapshot.time;
        let raiser = overlay.raised_by.index();
        taken[raiser] = true;
        if !held[raiser] {
            if let Some((since, used)) = self.raised.take()
                && !used
                && now - since < TAP_SECONDS
                && let Some(tap) = overlay.tap
            {
                out[tap.index()] = true;
            }
            self.flick = Flick::Disarmed;
            return;
        }
        let stick = snapshot.vector2(overlay.stick.action());
        let lean = stick[0].hypot(stick[1]);
        let (_, mut used) = *self.raised.get_or_insert((now, false));
        if pressed[raiser] {
            self.flick = if lean < CENTRE {
                Flick::Armed
            } else {
                Flick::Disarmed
            };
        }
        for (action, button) in overlay.binds {
            taken[action.index()] = true;
            if held[action.index()] {
                out[button.index()] = true;
            }
            match action {
                Action::LeftTrigger => state.triggers[0] = 0.0,
                Action::RightTrigger => state.triggers[1] = 0.0,
                _ => {}
            }
        }
        if overlay
            .frees_stick
            .iter()
            .any(|action| held[action.index()])
        {
            // The stick drives again, and flicks nothing until it has been
            // back to the centre.
            self.flick = Flick::Disarmed;
        } else {
            match overlay.stick {
                Stick::Left => state.left = [0.0, 0.0],
                Stick::Right => state.right = [0.0, 0.0],
            }
            self.flick = match self.flick {
                Flick::Disarmed | Flick::Pressed(_) if lean < CENTRE => Flick::Armed,
                Flick::Armed if lean > FLICK => {
                    used = true;
                    Flick::Pressed(direction(stick))
                }
                other => other,
            };
            if let Flick::Pressed(button) = self.flick {
                out[button.index()] = true;
            }
        }
        // Anything else going down spends the tap.
        if Action::ALL
            .into_iter()
            .any(|action| action.index() != raiser && pressed[action.index()])
        {
            used = true;
        }
        if let Some((_, spent)) = &mut self.raised {
            *spent = used;
        }
    }

    fn chords(
        &mut self,
        layout: &Layout,
        held: &[bool; ACTION_COUNT],
        now: f64,
        out: &mut [bool; GAMEPAD_BUTTON_COUNT],
        taken: &mut [bool; ACTION_COUNT],
    ) {
        if layout.chords.is_empty() {
            return;
        }
        let mut keys = [false; ACTION_COUNT];
        for chord in layout.chords {
            for key in chord.keys {
                keys[key.index()] = !taken[key.index()];
            }
        }
        let keys = Action::ALL
            .into_iter()
            .filter(move |action| keys[action.index()]);
        // Each key's own change: down, a quick tap, let go.
        for action in keys.clone() {
            let index = action.index();
            let down = held[index];
            self.keys[index] = match self.keys[index] {
                Key::Up if down => {
                    if self.partner_could_join(layout, action) {
                        Key::Pending { since: now }
                    } else {
                        Key::Own
                    }
                }
                Key::Pending { .. } if !down => {
                    // Let go inside the window, alone: a tap of its own.
                    if let Some(button) = layout.bind(action) {
                        out[button.index()] = true;
                    }
                    Key::Up
                }
                Key::Own | Key::Chorded(_) | Key::Spent if !down => Key::Up,
                key => key,
            };
        }
        for (which, chord) in layout.chords.iter().enumerate() {
            let [a, b] = chord.keys.map(Action::index);
            match (self.keys[a], self.keys[b]) {
                (Key::Pending { .. }, Key::Pending { .. }) => {
                    self.keys[a] = Key::Chorded(which);
                    self.keys[b] = Key::Chorded(which);
                }
                (Key::Chorded(c), other) if c == which && other != Key::Chorded(which) => {
                    self.keys[a] = Key::Spent;
                }
                (other, Key::Chorded(c)) if c == which && other != Key::Chorded(which) => {
                    self.keys[b] = Key::Spent;
                }
                _ => {}
            }
            if self.keys[a] == Key::Chorded(which) && self.keys[b] == Key::Chorded(which) {
                out[chord.gives.index()] = true;
            }
        }
        for action in keys {
            let index = action.index();
            if let Key::Pending { since } = self.keys[index]
                && now - since >= self.chord_seconds
            {
                self.keys[index] = Key::Own;
            }
            if self.keys[index] == Key::Own
                && let Some(button) = layout.bind(action)
            {
                out[button.index()] = true;
            }
            taken[index] = true;
        }
    }

    /// Whether some chord of `action`'s has its other key up or waiting.
    fn partner_could_join(&self, layout: &Layout, action: Action) -> bool {
        layout.chords.iter().any(|chord| {
            chord.keys.contains(&action)
                && chord.keys.iter().any(|other| {
                    *other != action
                        && matches!(self.keys[other.index()], Key::Up | Key::Pending { .. })
                })
        })
    }
}

/// The D-pad direction a stick leans most toward; `y` is up.
fn direction([x, y]: [f32; 2]) -> Pad {
    if x.abs() > y.abs() {
        if x > 0.0 {
            Pad::DPadRight
        } else {
            Pad::DPadLeft
        }
    } else if y > 0.0 {
        Pad::DPadUp
    } else {
        Pad::DPadDown
    }
}

#[cfg(test)]
mod tests {
    use super::super::actions::ActionKind;
    use super::super::mapping::ActionValue;
    use super::super::profiles::{PROFILES, Profile, Slot};
    use super::*;
    use std::collections::{BTreeSet, HashMap};

    const TOUCH: &str = "/interaction_profiles/oculus/touch_controller";
    const INDEX: &str = "/interaction_profiles/valve/index_controller";
    const FRAME: &str = "/interaction_profiles/valve/frame_controller_valve";
    const SIMPLE: &str = "/interaction_profiles/khr/simple_controller";
    const HELD: f32 = 0.5;
    const FRAME_SECONDS: f64 = 1.0 / 90.0;

    /// A scripted pair of controllers through a mapper, a frame at a time.
    struct Hands {
        mapper: Mapper,
        snapshot: ActionSnapshot,
    }

    impl Hands {
        fn new(scheme: Scheme, profile: &'static str) -> Self {
            let mut snapshot = ActionSnapshot::connected();
            snapshot.profile = Some(profile);
            Self {
                mapper: Mapper::new(scheme, HELD),
                snapshot,
            }
        }

        /// Press or let go: a button, or a pull to full or to nothing.
        fn set(&mut self, action: Action, on: bool) -> &mut Self {
            let value = match action.kind() {
                ActionKind::Boolean => ActionValue::Boolean(on),
                ActionKind::Float => ActionValue::Float(if on { 1.0 } else { 0.0 }),
                ActionKind::Vector2 => panic!("{action:?} is a stick"),
            };
            self.snapshot.set(action, value).unwrap();
            self
        }

        fn stick(&mut self, action: Action, value: [f32; 2]) -> &mut Self {
            self.snapshot
                .set(action, ActionValue::Vector2(value))
                .unwrap();
            self
        }

        /// One frame read, and the clock moved on.
        fn frame(&mut self) -> GamepadState {
            let state = self.mapper.map(&self.snapshot);
            self.snapshot.time += FRAME_SECONDS;
            state
        }

        /// Frames for `seconds`, the last one's state.
        fn wait(&mut self, seconds: f64) -> GamepadState {
            let until = self.snapshot.time + seconds;
            let mut state = self.frame();
            while self.snapshot.time < until {
                state = self.frame();
            }
            state
        }
    }

    fn held(state: &GamepadState) -> Vec<Pad> {
        Pad::ALL
            .into_iter()
            .filter(|button| state.held(*button))
            .collect()
    }

    #[test]
    fn the_levers_read_a_scheme_and_a_window() {
        assert_eq!(Settings::read(None, None), Settings::default());
        assert_eq!(Settings::default().scheme, Scheme::Grip);
        let settings = Settings::read(Some(" Stick_Click "), Some("90"));
        assert_eq!(settings.scheme, Scheme::StickClick);
        assert!((settings.chord_seconds - 0.09).abs() < 1e-9);
        assert!(settings.warnings.is_empty());
        let bad = Settings::read(Some("paddle"), Some("5000"));
        assert_eq!(bad.scheme, Scheme::Grip);
        assert_eq!(bad.chord_seconds, CHORD_SECONDS);
        assert_eq!(bad.warnings.len(), 2, "{:?}", bad.warnings);
        assert!(bad.warnings[0].contains("MERCS_VR_SCHEME=paddle"));
        assert_eq!(Settings::read(Some(""), Some(" ")), Settings::default());
        for scheme in Scheme::ALL {
            assert_eq!(Scheme::parse(scheme.name()), Some(scheme));
        }
    }

    /// **The head's recentre is no pad button** (V4): its action held
    /// recentres under every scheme and family and presses nothing of the
    /// pad, and no layout gives it a control yet, so nothing else does.
    #[test]
    fn the_recentre_action_recentres_and_presses_nothing() {
        for scheme in Scheme::ALL {
            for profile in [TOUCH, INDEX, FRAME, SIMPLE] {
                let mut hands = Hands::new(scheme, profile);
                assert!(!hands.frame().recentre);
                hands.set(A::Recentre, true);
                let state = hands.frame();
                assert!(state.recentre, "{scheme:?} on {profile}");
                assert!(held(&state).is_empty(), "{scheme:?} on {profile}");
                hands.set(A::Recentre, false);
                assert!(!hands.frame().recentre);
                let family = super::super::profiles::profile(profile).map(|p| p.family);
                assert_eq!(scheme.layout(family).recentre, None);
            }
        }
    }

    #[test]
    fn the_pad_scheme_is_v6s_map() {
        let mut hands = Hands::new(Scheme::Pad, TOUCH);
        hands.set(A::LeftGrip, true).set(A::South, true);
        assert_eq!(held(&hands.frame()), [Pad::South, Pad::LeftBumper]);
        let mut frame = Hands::new(Scheme::Pad, FRAME);
        frame.set(A::LeftShoulder, true).set(A::RightGrip, true);
        // The Frame's bumpers are its shoulders; its grips press nothing.
        assert_eq!(held(&frame.frame()), [Pad::LeftBumper]);
        let mut index = Hands::new(Scheme::Pad, INDEX);
        index.set(A::LeftTrackpad, true).set(A::RightTrackpad, true);
        assert_eq!(held(&index.frame()), [Pad::View, Pad::Menu]);
    }

    #[test]
    fn a_trackpad_is_pressed_strictly_past_the_threshold() {
        let mut index = Hands::new(Scheme::Grip, INDEX);
        index
            .snapshot
            .set(A::LeftTrackpad, ActionValue::Float(HELD))
            .unwrap();
        assert!(!index.frame().held(Pad::Menu));
        index
            .snapshot
            .set(A::LeftTrackpad, ActionValue::Float(HELD + 0.01))
            .unwrap();
        assert!(index.frame().held(Pad::Menu));
    }

    #[test]
    fn a_chords_button_waits_out_the_window_then_counts_alone() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::South, true);
        assert!(!hands.frame().held(Pad::South));
        assert!(
            !hands
                .wait(CHORD_SECONDS - 2.0 * FRAME_SECONDS)
                .held(Pad::South)
        );
        assert!(hands.wait(3.0 * FRAME_SECONDS).held(Pad::South));
        hands.set(A::South, false);
        assert!(!hands.frame().held(Pad::South));
    }

    #[test]
    fn a_quick_tap_counts_on_its_release_for_one_frame() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::West, true);
        assert!(!hands.frame().held(Pad::West));
        hands.set(A::West, false);
        assert_eq!(held(&hands.frame()), [Pad::West]);
        assert!(held(&hands.frame()).is_empty());
    }

    #[test]
    fn two_face_buttons_together_are_view_until_either_is_let_go() {
        for [a, b] in [[A::South, A::East], [A::West, A::North]] {
            let mut hands = Hands::new(Scheme::Grip, TOUCH);
            hands.set(a, true);
            assert!(held(&hands.frame()).is_empty());
            hands.set(b, true);
            assert_eq!(held(&hands.frame()), [Pad::View], "{a:?} {b:?}");
            assert_eq!(held(&hands.wait(1.0)), [Pad::View]);
            // One let go: View goes, and the other is spent until let go.
            hands.set(a, false);
            assert!(held(&hands.frame()).is_empty());
            assert!(held(&hands.wait(0.5)).is_empty());
            hands.set(b, false);
            assert!(held(&hands.frame()).is_empty());
            // And then counts again.
            hands.set(b, true);
            assert!(hands.wait(0.2).held(Pad::from_action(b)));
        }
    }

    #[test]
    fn a_partner_already_counting_lets_the_other_count_at_once() {
        // The jets held on A: B is the next target straight away, not after
        // the window, and is no chord.
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::South, true);
        hands.wait(0.2);
        hands.set(A::East, true);
        assert_eq!(held(&hands.frame()), [Pad::South, Pad::East]);
    }

    #[test]
    fn a_chord_tap_is_a_view_tap() {
        // Pressed together and let go at once: View for a frame or two,
        // which the pad's bindings take as the autopilot's tap.
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::West, true).set(A::North, true);
        assert_eq!(held(&hands.frame()), [Pad::View]);
        hands.set(A::West, false).set(A::North, false);
        assert!(held(&hands.frame()).is_empty());
        assert!(held(&hands.wait(0.5)).is_empty());
    }

    #[test]
    fn the_grip_overlay_makes_the_left_stick_a_dpad() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.stick(A::LeftStick, [0.0, 0.7]);
        assert_eq!(hands.frame().left, [0.0, 0.7]);
        // Raised while leaning: the stick reads centred and flicks nothing.
        hands.set(A::LeftGrip, true);
        let state = hands.frame();
        assert_eq!(state.left, [0.0, 0.0]);
        assert!(held(&state).is_empty(), "no bumper, no D-pad");
        // Back to the centre, then a flick, held until the centre again.
        hands.stick(A::LeftStick, [0.1, 0.0]);
        assert!(held(&hands.frame()).is_empty());
        for (lean, button) in [
            ([0.0, 0.9], Pad::DPadUp),
            ([0.0, -0.9], Pad::DPadDown),
            ([-0.9, 0.2], Pad::DPadLeft),
            ([0.8, -0.3], Pad::DPadRight),
        ] {
            hands.stick(A::LeftStick, lean);
            assert_eq!(held(&hands.frame()), [button]);
            assert_eq!(held(&hands.wait(0.5)), [button]);
            // Swept round without the centre: still the first direction.
            hands.stick(A::LeftStick, [lean[1], -lean[0]]);
            assert_eq!(held(&hands.frame()), [button]);
            // Between the centre and a flick: still held.
            hands.stick(A::LeftStick, [0.0, 0.4]);
            assert_eq!(held(&hands.frame()), [button]);
            hands.stick(A::LeftStick, [0.0, 0.0]);
            assert!(held(&hands.frame()).is_empty());
        }
        // Let go of the grip: the stick walks again.
        hands
            .set(A::LeftGrip, false)
            .stick(A::LeftStick, [0.0, 0.9]);
        let state = hands.frame();
        assert!(held(&state).is_empty());
        assert_eq!(state.left, [0.0, 0.9]);
    }

    #[test]
    fn the_left_trigger_in_the_grip_overlay_is_the_left_bumper_and_frees_the_stick() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::LeftTrigger, true);
        let state = hands.frame();
        assert_eq!(state.triggers, [1.0, 0.0]);
        assert!(held(&state).is_empty());
        // The whole hand squeezed: the fourth fire group, and the legs still
        // turn under the stick.
        hands
            .set(A::LeftGrip, true)
            .stick(A::LeftStick, [-0.9, 0.0]);
        let state = hands.frame();
        assert_eq!(held(&state), [Pad::LeftBumper]);
        assert_eq!(state.triggers, [0.0, 0.0]);
        assert_eq!(state.left, [-0.9, 0.0]);
        // The trigger let go with the stick still leaning: no D-pad until it
        // has been back to the centre.
        hands.set(A::LeftTrigger, false);
        let state = hands.frame();
        assert!(held(&state).is_empty());
        assert_eq!(state.left, [0.0, 0.0]);
        hands.stick(A::LeftStick, [0.0, 0.0]);
        hands.frame();
        hands.stick(A::LeftStick, [-0.9, 0.0]);
        assert_eq!(held(&hands.frame()), [Pad::DPadLeft]);
    }

    #[test]
    fn view_and_the_dpad_together_reach_the_second_layer_dpad() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::South, true).set(A::East, true);
        hands.frame();
        hands.set(A::LeftGrip, true);
        hands.frame();
        hands.stick(A::LeftStick, [0.0, -1.0]);
        assert_eq!(held(&hands.frame()), [Pad::View, Pad::DPadDown]);
    }

    #[test]
    fn a_stick_click_tapped_is_l3_and_held_raises_the_overlay() {
        let mut hands = Hands::new(Scheme::StickClick, TOUCH);
        hands.set(A::LeftStickClick, true);
        assert!(held(&hands.frame()).is_empty());
        hands.wait(0.1);
        hands.set(A::LeftStickClick, false);
        assert_eq!(held(&hands.frame()), [Pad::LeftStick]);
        assert!(held(&hands.frame()).is_empty());
        // Held and flicked: the D-pad, and no L3 on the release.
        hands.set(A::LeftStickClick, true);
        hands.frame();
        hands.stick(A::LeftStick, [1.0, 0.0]);
        assert_eq!(held(&hands.frame()), [Pad::DPadRight]);
        hands
            .stick(A::LeftStick, [0.0, 0.0])
            .set(A::LeftStickClick, false);
        assert!(held(&hands.frame()).is_empty());
        // Held too long: no tap either.
        hands.set(A::LeftStickClick, true);
        hands.wait(TAP_SECONDS + 0.05);
        hands.set(A::LeftStickClick, false);
        assert!(held(&hands.frame()).is_empty());
        // The grips stay the bumpers under this scheme.
        hands.set(A::LeftGrip, true);
        assert_eq!(held(&hands.frame()), [Pad::LeftBumper]);
    }

    #[test]
    fn another_control_used_during_the_hold_spends_the_tap() {
        let mut hands = Hands::new(Scheme::StickClick, TOUCH);
        hands.set(A::LeftStickClick, true);
        hands.frame();
        hands.set(A::RightTrigger, true);
        hands.frame();
        hands.set(A::LeftStickClick, false);
        assert!(!hands.frame().held(Pad::LeftStick));
    }

    #[test]
    fn the_frames_left_grip_is_a_second_view_except_under_pad() {
        for (scheme, view) in [
            (Scheme::Grip, true),
            (Scheme::StickClick, true),
            (Scheme::Pad, false),
        ] {
            let mut hands = Hands::new(scheme, FRAME);
            hands.set(A::LeftGrip, true).set(A::DPadUp, true);
            let state = hands.frame();
            assert_eq!(state.held(Pad::View), view, "{scheme:?}");
            assert!(state.held(Pad::DPadUp));
        }
    }

    #[test]
    fn a_new_profile_or_a_lost_session_starts_afresh() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.set(A::South, true);
        hands.frame();
        hands.snapshot.connected = false;
        assert_eq!(hands.frame(), GamepadState::default());
        hands.snapshot.connected = true;
        // Seen as pressed anew: it waits out the window again.
        assert!(!hands.frame().held(Pad::South));
        hands.snapshot.profile = Some(SIMPLE);
        // The simple controller has no face buttons.
        assert!(held(&hands.wait(0.2)).is_empty());
    }

    #[test]
    fn an_unknown_profile_reads_each_action_at_its_word() {
        let mut hands = Hands::new(Scheme::Grip, TOUCH);
        hands.snapshot.profile = Some("/interaction_profiles/htc/vive_controller");
        hands.set(A::View, true).set(A::LeftGrip, true);
        assert_eq!(held(&hands.frame()), [Pad::LeftBumper, Pad::View]);
    }

    /// **Every layout reads only controls its controllers have**, and none
    /// presses a trigger's button (a trigger is a pull).
    #[test]
    fn every_layout_uses_only_its_familys_controls() {
        for scheme in Scheme::ALL {
            for table in &PROFILES {
                let layout = scheme.layout(Some(table.family));
                let mut used: Vec<(Action, Option<Pad>)> = layout
                    .binds
                    .iter()
                    .map(|(action, button)| (*action, Some(*button)))
                    .collect();
                for chord in layout.chords {
                    used.extend(chord.keys.map(|key| (key, Some(chord.gives))));
                }
                if let Some(overlay) = &layout.overlay {
                    used.push((overlay.raised_by, overlay.tap));
                    used.push((overlay.stick.action(), None));
                    used.extend(overlay.binds.iter().map(|(a, b)| (*a, Some(*b))));
                }
                for (action, button) in used {
                    assert!(
                        matches!(table.slot(action), Slot::Bound(_)),
                        "{scheme:?} on {}: {action:?}",
                        table.path
                    );
                    assert!(
                        !matches!(button, Some(Pad::LeftTrigger | Pad::RightTrigger)),
                        "{scheme:?}: {action:?}"
                    );
                }
            }
        }
    }

    // **The reach search.** Which pad buttons a player can press on a
    // family's controllers under a scheme, on the first layer and with View
    // held, found by playing every gesture of up to two controls, then up to
    // two more and a flick, that two hands can make, through the mapper as a
    // black box.

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum Digit {
        Thumb(bool),
        Index(bool),
        Middle(bool),
    }

    /// The digit that works a control, and the control's component, read
    /// from the table's own path for it.
    fn digit(table: &Profile, action: Action) -> (Digit, &'static str) {
        let Slot::Bound(paths) = table.slot(action) else {
            panic!("{action:?} unbound on {}", table.path)
        };
        let path = paths[0];
        let left = path.starts_with("/user/hand/left/");
        let component = path.split('/').nth(5).unwrap();
        let digit = match component {
            "trigger" | "shoulder" | "select" => Digit::Index(left),
            "squeeze" => Digit::Middle(left),
            _ => Digit::Thumb(left),
        };
        (digit, component)
    }

    /// Whether two hands can do it: one control a digit, except a thumb
    /// rolled across two face buttons, or clicking the stick it flicks.
    fn playable(table: &Profile, controls: &[Action], flick: Option<Stick>) -> bool {
        let mut digits: HashMap<Digit, BTreeSet<&str>> = HashMap::new();
        for action in controls {
            let (digit, component) = digit(table, *action);
            digits.entry(digit).or_default().insert(component);
        }
        if let Some(stick) = flick {
            let (digit, component) = digit(table, stick.action());
            digits.entry(digit).or_default().insert(component);
        }
        digits.values().all(|components| {
            components.len() == 1
                || (components.len() == 2
                    && components
                        .iter()
                        .all(|component| matches!(*component, "a" | "b" | "x" | "y")))
        })
    }

    #[derive(Debug, Default, PartialEq)]
    struct Reach {
        first: BTreeSet<Pad>,
        second: BTreeSet<Pad>,
    }

    /// The pad as the bindings see it: a trigger held past the threshold.
    fn pressed_now(state: &GamepadState) -> [bool; GAMEPAD_BUTTON_COUNT] {
        let mut now = state.buttons;
        now[Pad::LeftTrigger.index()] |= state.triggers[0] > HELD;
        now[Pad::RightTrigger.index()] |= state.triggers[1] > HELD;
        now
    }

    /// One gesture: `first` pressed together, `then` after the chord window,
    /// the flick after that; `then` and the flick let go before `first`, so
    /// a tap under a held View lands on the second layer. `quick` lets
    /// `first` go at once instead, a tap.
    fn play(
        scheme: Scheme,
        table: &'static Profile,
        first: &[Action],
        then: &[Action],
        flick: Option<(Stick, [f32; 2])>,
        quick: bool,
        reach: &mut Reach,
    ) {
        let mut hands = Hands::new(scheme, table.path);
        let mut before = [false; GAMEPAD_BUTTON_COUNT];
        let mut look = |hands: &mut Hands, at: f64| {
            hands.snapshot.time = at;
            let now = pressed_now(&hands.mapper.map(&hands.snapshot));
            let view = now[Pad::View.index()];
            for button in Pad::ALL {
                if now[button.index()] && !before[button.index()] {
                    if button != Pad::View && view {
                        reach.second.insert(button);
                    } else {
                        reach.first.insert(button);
                    }
                }
            }
            before = now;
        };
        for action in first {
            hands.set(*action, true);
        }
        look(&mut hands, 0.0);
        if quick {
            for action in first {
                hands.set(*action, false);
            }
            look(&mut hands, 0.03);
            look(&mut hands, 0.6);
            return;
        }
        look(&mut hands, 0.08);
        for action in then {
            hands.set(*action, true);
        }
        look(&mut hands, 0.12);
        look(&mut hands, 0.2);
        if let Some((stick, lean)) = flick {
            hands.stick(stick.action(), lean);
        }
        look(&mut hands, 0.24);
        for action in then {
            hands.set(*action, false);
        }
        if let Some((stick, _)) = flick {
            hands.stick(stick.action(), [0.0, 0.0]);
        }
        look(&mut hands, 0.3);
        for action in first {
            hands.set(*action, false);
        }
        look(&mut hands, 0.36);
        look(&mut hands, 0.9);
    }

    fn reach(scheme: Scheme, path: &str) -> Reach {
        let table = PROFILES.iter().find(|table| table.path == path).unwrap();
        let controls: Vec<Action> = Action::ALL
            .into_iter()
            .filter(|action| {
                action.kind() != ActionKind::Vector2
                    && matches!(table.slot(*action), Slot::Bound(_))
            })
            .collect();
        let mut firsts: Vec<Vec<Action>> = vec![vec![]];
        for (i, a) in controls.iter().enumerate() {
            firsts.push(vec![*a]);
            for b in &controls[i + 1..] {
                firsts.push(vec![*a, *b]);
            }
        }
        let mut flicks = vec![None];
        for stick in [Stick::Left, Stick::Right] {
            if matches!(table.slot(stick.action()), Slot::Bound(_)) {
                for lean in [[0.0, 1.0], [0.0, -1.0], [-1.0, 0.0], [1.0, 0.0]] {
                    flicks.push(Some((stick, lean)));
                }
            }
        }
        let mut found = Reach::default();
        for first in &firsts {
            if playable(table, first, None) {
                play(scheme, table, first, &[], None, true, &mut found);
            }
            for then in &firsts {
                if then.iter().any(|action| first.contains(action)) {
                    continue;
                }
                let all = [&first[..], &then[..]].concat();
                if !playable(table, &all, None) {
                    continue;
                }
                for flick in &flicks {
                    if playable(table, &all, flick.map(|(stick, _)| stick)) {
                        play(scheme, table, first, then, *flick, false, &mut found);
                    }
                }
            }
        }
        found
    }

    fn all_but(missing: &[Pad]) -> BTreeSet<Pad> {
        Pad::ALL
            .into_iter()
            .filter(|button| !missing.contains(button))
            .collect()
    }

    const DPAD: [Pad; 4] = [Pad::DPadUp, Pad::DPadDown, Pad::DPadLeft, Pad::DPadRight];

    /// **The schemes' promise, measured**: under `grip` and `stick-click`
    /// every controller with sticks reaches the whole pad, both layers, with
    /// two hands; `pad` is V6's map and leaves what the owner asked about.
    /// `docs/vr-controllers.md` tabulates the same.
    #[test]
    fn every_scheme_reaches_what_its_table_says() {
        let everything = all_but(&[]);
        let second_everything = all_but(&[Pad::View]);
        for scheme in [Scheme::Grip, Scheme::StickClick] {
            for path in [TOUCH, INDEX, FRAME] {
                let found = reach(scheme, path);
                assert_eq!(found.first, everything, "{scheme:?} {path}: first layer");
                assert_eq!(
                    found.second, second_everything,
                    "{scheme:?} {path}: View held"
                );
            }
        }
        // The plain map.
        let touch = reach(Scheme::Pad, TOUCH);
        assert_eq!(touch.first, all_but(&[&DPAD[..], &[Pad::View]].concat()));
        assert!(touch.second.is_empty());
        let index = reach(Scheme::Pad, INDEX);
        assert_eq!(index.first, all_but(&DPAD));
        // View on the right thumb's trackpad leaves that thumb's buttons.
        assert_eq!(
            index.second,
            all_but(
                &[
                    &DPAD[..],
                    &[Pad::View, Pad::South, Pad::East, Pad::RightStick]
                ]
                .concat()
            )
        );
        let frame = reach(Scheme::Pad, FRAME);
        assert_eq!(frame.first, everything);
        // The Frame's View is under the left thumb, with its D-pad and L3.
        assert_eq!(
            frame.second,
            all_but(&[&DPAD[..], &[Pad::View, Pad::LeftStick]].concat())
        );
        for scheme in Scheme::ALL {
            let simple = reach(scheme, SIMPLE);
            assert_eq!(
                simple.first,
                [Pad::LeftTrigger, Pad::RightTrigger, Pad::Menu].into(),
                "{scheme:?}"
            );
            assert!(simple.second.is_empty());
        }
    }

    #[test]
    fn the_search_refuses_what_hands_cannot_do() {
        let touch = PROFILES.iter().find(|table| table.path == TOUCH).unwrap();
        // A rolled thumb, and a stick clicked and flicked, are playable.
        assert!(playable(touch, &[A::South, A::East], None));
        assert!(playable(touch, &[A::LeftStickClick], Some(Stick::Left)));
        // A thumb on a face button and a stick at once is not.
        assert!(!playable(touch, &[A::West], Some(Stick::Left)));
        assert!(!playable(touch, &[A::South, A::RightStickClick], None));
        assert!(playable(
            touch,
            &[A::LeftGrip, A::LeftTrigger],
            Some(Stick::Left)
        ));
    }

    impl Pad {
        /// The button an action is named for, for the chord test.
        fn from_action(action: Action) -> Self {
            AS_NAMED.bind(action).unwrap()
        }
    }
}
