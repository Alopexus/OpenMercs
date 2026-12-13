//! **The binding record** (PLAN_FLIGHT_DEVICES, *The input model*; ADR
//! 0110): a device's control, named by the device's stable identity, bound
//! to an action in a mode, and one frame of every connected device turned
//! into intent ([`DeviceFrame`]) that the window's loop lays over the
//! keyboard's and the pad's, so only `ActionState` reaches the simulation.
//!
//! **Where the bindings live** (phase 2): in `controls.json` (version 2,
//! `crate::pad_bindings`), beside the device list, edited on the Controls
//! page or applied from a profile (`super::profiles`). A version-1 or missing
//! `controls.json` folds in the phase-1 file `device_bindings.json` beside
//! it, which the next save writes into `controls.json`.
//! `MERCS_DEVICE_BINDINGS=<file>` names a hand-edited file to fly with
//! instead, for the run; a file it names that is missing or does not read
//! is said in the client's first log lines and on the Controls page
//! ([`Source`]), and the flight flies no device bindings.
//! `MERCS_DEVICE_PROFILE=auto|classic|enhanced|<profile>` gives every
//! connected device no binding names a profile for the run (`auto`: under
//! Classic's look the one the original would have picked for it, else
//! Enhanced's choice for the devices together; `classic` and `enhanced`
//! either choice under any preset). Without bindings nothing here runs:
//! keyboard and pad play is unchanged.
//!
//! The format, as `device_bindings.json` and `controls.json`'s `bindings`
//! hold it:
//!
//! ```json
//! { "version": 1,
//!   "bindings": [
//!     { "device": "path:\\\\?\\HID#HIDCLASS&COL01*", "control": "axis 0",
//!       "action": "legs_turn", "dead_zone": 0.05, "curve": 1.5 },
//!     { "device": "stick", "control": "axis 3", "action": "throttle",
//!       "mode": "absolute", "invert": true },
//!     { "device": "stick", "control": "button 0", "action": "Fire" },
//!     { "device": "stick", "control": "hat 0 n", "action": "throttle",
//!       "mode": "buttons", "step": 0.1 } ] }
//! ```
//!
//! - **`device`**: the identity the log prints when the device connects
//!   (`devices: "<name>" is <identity>`), exactly, or a prefix ending in
//!   `*`; `*` alone is any device.
//! - **`control`**: `axis <n>`, `button <n>` or `hat <n> <n|e|s|w>` (a
//!   diagonal holds both of its directions), counted from 0 as the device's
//!   own counts are.
//! - **`action`**: an axis target, `legs_turn` (the original's
//!   `legs_pan_delta`), `torso_pan`, `torso_tilt` or `throttle`; the head's
//!   actions, held (ADR 0170): the original's glances `glance_up`,
//!   `glance_down`, `glance_left`, `glance_right`, and the free look's pan
//!   `look_up`, `look_down`, `look_left`, `look_right`; the jets' four ways
//!   while jumping, held (`jet_forward`, `jet_back`, `jet_left`, `jet_right`:
//!   [`JetAction`]); or any of the pad's
//!   actions by its name in `controls.json` (`Fire`, `FireGroup2`, `Jump`,
//!   `TargetNext`, `CockpitZoom`, ...), held or pressed as the pad holds or
//!   presses it.
//! - **`mode`** (from the control and the action when left out): `held`,
//!   `one_shot`, `rate` (deflection sets a rate, as the pad's sticks do),
//!   `absolute` (position sets the value: a throttle lever, a twist or a
//!   rudder setting the torso's angle as the original's `torso_pan_set`), or
//!   `buttons` (an axis from a button or a hat: held it moves the axis at
//!   its rate, `direction` 1 or -1; with `step`, each press moves it by that
//!   fraction of its span).
//! - **Per axis**: `invert`; `dead_zone` (the centre's, or a lever's idle
//!   end), `saturation` (where the end is reached), `curve` (the response's
//!   exponent, 1 straight), `range` (the raw ends the device reaches, for
//!   one that never reaches -1 or 1); `threshold` for an axis held as a
//!   button (a two-stage trigger); and for an absolute throttle
//!   `reverse_below`, **the reverse zone**: below that share of the lever's
//!   travel from its idle end the lever is in reverse, the zone's bottom
//!   full reverse, and the lever's dead zone the band above it. The lever
//!   sets the reverse latch on the frames it moves, as it sets the level, so
//!   Backspace and the pad's Reverse still flip the latch while it rests.
//!
//! **Signs**: an axis's positive end turns the legs and the torso right,
//! tilts the torso up, and opens the throttle. SDL reads a stick's X
//! positive right and its Y positive pulled back (so pulling back tilts up,
//! as a flight stick pulls the nose up), and most throttle levers positive
//! pulled back, so a lever wants `invert` (the original's maps invert theirs
//! too: `- Throttle`).
//!
//! **Every device is live together** (the plan's third principle): a held
//! action is held if any binding holds it, a rate takes the largest
//! deflection, and an **absolute axis takes whatever moved it last**: it
//! sets the held level (the throttle `=` and `-` move, the torso's aim) on
//! the frames it moves, so the keyboard can still move the level while the
//! lever rests, and the lever takes it back by moving.
//!
//! **A device not yet heard from** sets no absolute level. Through
//! DirectInput (every non-gamepad stick on Windows) SDL reads a device's
//! state once on opening, and a HID device that reports only on a change
//! (vJoy; most sticks) reads at rest until any one of its controls moves,
//! when its next report carries every control at once (measured 2026-11-07;
//! SDL has nothing better to
//! offer: its "initial state" is that same first reading). So a device whose
//! first reading is all at rest is not trusted for absolute axes until
//! something on it changes: a throttle lever left at half does not snap the
//! Mech to the lever's reading of centre on the first frame; the first
//! touch of any control on that stick (the trigger, a button, the lever
//! itself) brings in the lever's real position. A device whose first
//! reading is off rest is reporting and is trusted at once. Rates and held
//! controls need no such care: at rest they ask for nothing.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{DeviceSnapshot, Hat};
use crate::pad_bindings::{
    AIM_PAN_DEGREES_PER_SECOND, AIM_TILT_DEGREES_PER_SECOND, PadAction,
    THROTTLE_FULL_SCALES_PER_SECOND,
};

/// `MERCS_DEVICE_BINDINGS=<file>`: the bindings file to read.
pub const LEVER: &str = "MERCS_DEVICE_BINDINGS";
/// The file read beside `controls.json` when the lever is not set.
pub const FILE_NAME: &str = "device_bindings.json";
/// The file format's version.
pub const VERSION: u32 = 1;
/// How far an absolute axis has to move (of its -1..1 span) to count as
/// moved, so a noisy pot at rest does not keep taking the level back.
pub const MOVED: f32 = 1.0 / 128.0;

/// A hat's four directions, as buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatDirection {
    North,
    East,
    South,
    West,
}

impl HatDirection {
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// The file's letter: `n`, `e`, `s` or `w`.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Self::North => "n",
            Self::East => "e",
            Self::South => "s",
            Self::West => "w",
        }
    }

    /// The page's word: up, right, down, left.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::North => "up",
            Self::East => "right",
            Self::South => "down",
            Self::West => "left",
        }
    }

    #[must_use]
    pub fn held_by(self, hat: Hat) -> bool {
        use Hat as H;
        match self {
            Self::North => matches!(hat, H::North | H::NorthEast | H::NorthWest),
            Self::East => matches!(hat, H::East | H::NorthEast | H::SouthEast),
            Self::South => matches!(hat, H::South | H::SouthEast | H::SouthWest),
            Self::West => matches!(hat, H::West | H::NorthWest | H::SouthWest),
        }
    }
}

/// **A physical control** of a device, by its index in the device's own
/// counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Axis(usize),
    Button(usize),
    Hat(usize, HatDirection),
}

impl Control {
    /// The file's words: `axis 3`, `button 0`, `hat 0 n`.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Self::Axis(i) => format!("axis {i}"),
            Self::Button(i) => format!("button {i}"),
            Self::Hat(i, direction) => format!("hat {i} {}", direction.letter()),
        }
    }

    /// The page's words, counted from 1 as a stick's own labels are:
    /// `Axis 4`, `Button 1`, `Hat 1 up`.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Axis(i) => format!("Axis {}", i + 1),
            Self::Button(i) => format!("Button {}", i + 1),
            Self::Hat(i, direction) => format!("Hat {} {}", i + 1, direction.word()),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let index = |word: &str| {
            word.parse::<usize>()
                .map_err(|_| format!("control {text:?}: {word:?} is not an index"))
        };
        match words[..] {
            ["axis", n] => Ok(Self::Axis(index(n)?)),
            ["button", n] => Ok(Self::Button(index(n)?)),
            ["hat", n, direction] => {
                let direction = match direction {
                    "n" => HatDirection::North,
                    "e" => HatDirection::East,
                    "s" => HatDirection::South,
                    "w" => HatDirection::West,
                    _ => {
                        return Err(format!(
                            "control {text:?}: a hat's direction is n, e, s or w"
                        ));
                    }
                };
                Ok(Self::Hat(index(n)?, direction))
            }
            _ => Err(format!(
                "control {text:?}: expected `axis <n>`, `button <n>` or `hat <n> <n|e|s|w>`"
            )),
        }
    }

    /// Whether this control is held now (an axis past `threshold`).
    fn held(self, device: &DeviceSnapshot, shape: &AxisShape, threshold: f32) -> bool {
        match self {
            Self::Axis(i) => device
                .axes
                .get(i)
                .is_some_and(|v| shape.centred(*v) >= threshold),
            Self::Button(i) => device.buttons.get(i).copied().unwrap_or(false),
            Self::Hat(i, direction) => device.hats.get(i).is_some_and(|h| direction.held_by(*h)),
        }
    }
}

/// **What an axis drives**: the four continuous controls of a Mech.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisTarget {
    /// The legs' turn (`legs_pan_delta`), a rate.
    LegsTurn,
    /// The torso's twist: a rate, or its angle outright (`torso_pan_set`).
    TorsoPan,
    /// The torso's tilt: a rate, or its angle outright.
    TorsoTilt,
    /// The throttle: its level outright (a lever), or a rate.
    Throttle,
}

impl AxisTarget {
    const NAMES: [(Self, &'static str); 5] = [
        (Self::LegsTurn, "legs_turn"),
        (Self::LegsTurn, "legs_pan_delta"),
        (Self::TorsoPan, "torso_pan"),
        (Self::TorsoTilt, "torso_tilt"),
        (Self::Throttle, "throttle"),
    ];

    pub const ALL: [Self; 4] = [
        Self::LegsTurn,
        Self::TorsoPan,
        Self::TorsoTilt,
        Self::Throttle,
    ];

    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(t, _)| *t)
    }

    /// The file's name (the first of its names).
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(t, _)| *t == self)
            .map_or("legs_turn", |(_, n)| n)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LegsTurn => "Turn the legs",
            Self::TorsoPan => "Twist the torso",
            Self::TorsoTilt => "Tilt the torso",
            Self::Throttle => "Throttle",
        }
    }
}

/// **The head's actions** (ADR 0170), held: the original's four glances,
/// eased one at a time as the keypad's are, and the free look's pan one
/// way, as Enhanced's hat pans. A hat no binding names keeps its own look
/// (`head_look::look_hat`, the preset's); these let any control, the hat's
/// four directions among them, glance or look whichever way the player
/// binds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookAction {
    GlanceUp,
    GlanceDown,
    GlanceLeft,
    GlanceRight,
    LookUp,
    LookDown,
    LookLeft,
    LookRight,
}

impl LookAction {
    pub const ALL: [(Self, &'static str); 8] = [
        (Self::GlanceUp, "glance_up"),
        (Self::GlanceDown, "glance_down"),
        (Self::GlanceLeft, "glance_left"),
        (Self::GlanceRight, "glance_right"),
        (Self::LookUp, "look_up"),
        (Self::LookDown, "look_down"),
        (Self::LookLeft, "look_left"),
        (Self::LookRight, "look_right"),
    ];

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(a, _)| *a)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(a, _)| *a == self)
            .map_or("glance_up", |(_, n)| n)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::GlanceUp => "Glance up",
            Self::GlanceDown => "Glance down",
            Self::GlanceLeft => "Glance left",
            Self::GlanceRight => "Glance right",
            Self::LookUp => "Free look up",
            Self::LookDown => "Free look down",
            Self::LookLeft => "Free look left",
            Self::LookRight => "Free look right",
        }
    }
}

/// **Jets from a stick** (phase 4; *The binding record, as built*: "the pad
/// picks a jet from its movement stick while the jets are held; a device's
/// hat or stick should do the same"), held: **while the jets are held**
/// (from any device, the keyboard or the pad), the way a device's controls
/// point picks one of the four jets, the strongest, as the pad's movement
/// stick does; at any other time nothing. An axis bound to one is held past
/// its threshold, its strength its shaped deflection; a button or a hat's
/// direction is full. A jet's binding shares its axis with the axis's own
/// (the Enhanced profiles put them on the controls that walk).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JetAction {
    Forward,
    Back,
    Left,
    Right,
}

impl JetAction {
    /// In [`DeviceFrame::jets`]'s order.
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Forward, "jet_forward"),
        (Self::Back, "jet_back"),
        (Self::Left, "jet_left"),
        (Self::Right, "jet_right"),
    ];

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(a, _)| *a)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        Self::ALL[self.index()].1
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Forward => 0,
            Self::Back => 1,
            Self::Left => 2,
            Self::Right => 3,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Forward => "Jets forward (while jumping)",
            Self::Back => "Jets back (while jumping)",
            Self::Left => "Jets left (while jumping)",
            Self::Right => "Jets right (while jumping)",
        }
    }
}

/// **What a binding does.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Axis(AxisTarget),
    Look(LookAction),
    Jet(JetAction),
    Pad(PadAction),
}

impl Action {
    /// The file's name for it.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Axis(target) => target.name().to_owned(),
            Self::Look(look) => look.name().to_owned(),
            Self::Jet(jet) => jet.name().to_owned(),
            Self::Pad(action) => serde_json::to_value(action)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Axis(target) => target.label(),
            Self::Look(look) => look.label(),
            Self::Jet(jet) => jet.label(),
            Self::Pad(action) => action.label(),
        }
    }

    /// An action by its file name.
    pub fn from_name(name: &str) -> Result<Self, String> {
        if let Some(target) = AxisTarget::from_name(name) {
            return Ok(Self::Axis(target));
        }
        if let Some(look) = LookAction::from_name(name) {
            return Ok(Self::Look(look));
        }
        if let Some(jet) = JetAction::from_name(name) {
            return Ok(Self::Jet(jet));
        }
        serde_json::from_value::<PadAction>(serde_json::Value::String(name.to_owned()))
            .map(Self::Pad)
            .map_err(|_| {
                format!(
                    "action {name:?} is neither an axis (legs_turn, torso_pan, torso_tilt, \
                     throttle), a glance or look (glance_up, look_left, ...), a jet (jet_forward, \
                     jet_back, jet_left, jet_right), nor one of the pad's actions"
                )
            })
    }

    /// **The mode a control gives this action when none is named.**
    #[must_use]
    pub fn default_mode(self, control: Control) -> Mode {
        let is_axis = matches!(control, Control::Axis(_));
        match self {
            Self::Axis(_) if is_axis => Mode::Rate,
            Self::Axis(_) => Mode::Buttons,
            Self::Look(_) | Self::Jet(_) => Mode::Held,
            Self::Pad(a) if a.is_held() => Mode::Held,
            Self::Pad(_) => Mode::OneShot,
        }
    }
}

/// **The action's mode** (the plan's table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Held,
    OneShot,
    Rate,
    Absolute,
    Buttons,
}

impl Mode {
    const NAMES: [(Self, &'static str); 5] = [
        (Self::Held, "held"),
        (Self::OneShot, "one_shot"),
        (Self::Rate, "rate"),
        (Self::Absolute, "absolute"),
        (Self::Buttons, "buttons"),
    ];

    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(m, _)| *m)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(m, _)| *m == self)
            .map_or("held", |(_, n)| n)
    }
}

/// **An axis's shaping**: invert, dead zone, saturation, curve and range,
/// and a throttle lever's reverse zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisShape {
    pub invert: bool,
    pub dead_zone: f32,
    pub saturation: f32,
    pub curve: f32,
    /// The raw ends the device reaches, mapped onto -1..1.
    pub range: Option<[f32; 2]>,
    /// An absolute throttle's reverse zone: the share of the lever's travel
    /// from its idle end that is reverse.
    pub reverse_below: Option<f32>,
}

/// The centre's dead zone a stick's axis gets when the file names none.
pub const CENTRE_DEAD_ZONE: f32 = 0.05;
/// The idle end's dead zone a lever gets when the file names none.
pub const LEVER_DEAD_ZONE: f32 = 0.02;
/// The reverse zone's bounds, of the lever's travel.
pub const REVERSE_ZONE: std::ops::RangeInclusive<f32> = 0.02..=0.5;
/// The dead zone's bounds.
pub const DEAD_ZONE: std::ops::RangeInclusive<f32> = 0.0..=0.9;
/// The saturation's bounds.
pub const SATURATION: std::ops::RangeInclusive<f32> = 0.1..=1.0;
/// The curve's bounds.
pub const CURVE: std::ops::RangeInclusive<f32> = 0.2..=5.0;

impl AxisShape {
    /// **A centred axis's shaping** with this dead zone and nothing else.
    #[must_use]
    pub const fn centre(dead_zone: f32) -> Self {
        Self {
            invert: false,
            dead_zone,
            saturation: 1.0,
            curve: 1.0,
            range: None,
            reverse_below: None,
        }
    }

    /// The same with `invert` set.
    #[must_use]
    pub const fn inverted(self, invert: bool) -> Self {
        Self { invert, ..self }
    }

    /// The raw reading as -1..1, ranged and inverted.
    fn signed(&self, raw: f32) -> f32 {
        let raw = if raw.is_finite() { raw } else { 0.0 };
        let v = match self.range {
            Some([lo, hi]) if (hi - lo).abs() > f32::EPSILON => 2.0 * (raw - lo) / (hi - lo) - 1.0,
            _ => raw,
        }
        .clamp(-1.0, 1.0);
        if self.invert { -v } else { v }
    }

    fn response(&self, m: f32) -> f32 {
        let span = (self.saturation - self.dead_zone).max(f32::EPSILON);
        let m = ((m - self.dead_zone) / span).clamp(0.0, 1.0);
        if (self.curve - 1.0).abs() > f32::EPSILON && self.curve > 0.0 {
            m.powf(self.curve)
        } else {
            m
        }
    }

    /// **A centred axis** (a stick, a twist, pedals): -1..1 with the dead
    /// zone about the centre taken out, saturation and curve applied.
    #[must_use]
    pub fn centred(&self, raw: f32) -> f32 {
        let v = self.signed(raw);
        let m = v.abs();
        if m <= self.dead_zone {
            return 0.0;
        }
        self.response(m).copysign(v)
    }

    /// **A lever** (a throttle): 0..1 from its idle end, the dead zone at
    /// idle and saturation at full ([`Self::throttle`] without a zone).
    #[cfg(test)]
    #[must_use]
    pub fn lever(&self, raw: f32) -> f32 {
        self.lever_band(f32::midpoint(self.signed(raw), 1.0))
    }

    fn lever_band(&self, u: f32) -> f32 {
        if u <= self.dead_zone {
            return 0.0;
        }
        self.response(u)
    }

    /// **A throttle lever with its reverse zone**: the level `0..=1` and
    /// whether the lever is in reverse. Below [`Self::reverse_below`] of
    /// its travel from the idle end it is, the deeper the faster (the
    /// zone's bottom is full reverse, as the reverse latch with the throttle
    /// full); above it the lever's own band, from its dead zone (the band
    /// above the zone that gives nothing) to full. Without a zone,
    /// [`Self::lever`] and never reverse.
    #[must_use]
    pub fn throttle(&self, raw: f32) -> (f32, bool) {
        let u = f32::midpoint(self.signed(raw), 1.0);
        match self.reverse_below {
            Some(zone) if zone > 0.0 && zone < 1.0 => {
                if u < zone {
                    (((zone - u) / zone).clamp(0.0, 1.0), true)
                } else {
                    (self.lever_band((u - zone) / (1.0 - zone)), false)
                }
            }
            _ => (self.lever_band(u), false),
        }
    }
}

/// **One binding**: a control of a device to an action, in a mode.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// An identity, a prefix ending in `*`, or `*`.
    pub device: String,
    pub control: Control,
    pub action: Action,
    pub mode: Mode,
    pub shape: AxisShape,
    /// An axis held as a button is held past this (of its shaped -1..1).
    pub threshold: f32,
    /// `buttons`: which way a held button moves its axis.
    pub direction: f32,
    /// `buttons`: each press moves the axis this far (of its span) instead.
    pub step: Option<f32>,
}

impl Binding {
    /// **A binding with the record's defaults**: the action's own mode for
    /// the control, and the shaping a file naming none would give.
    #[must_use]
    pub fn new(device: &str, control: Control, action: Action) -> Self {
        let mode = action.default_mode(control);
        let lever = matches!(
            (action, mode),
            (Action::Axis(AxisTarget::Throttle), Mode::Absolute)
        );
        Self {
            device: device.to_owned(),
            control,
            action,
            mode,
            shape: AxisShape::centre(if lever {
                LEVER_DEAD_ZONE
            } else {
                CENTRE_DEAD_ZONE
            }),
            threshold: 0.5,
            direction: 1.0,
            step: None,
        }
    }

    /// Whether this binding names `identity`.
    #[must_use]
    pub fn names(&self, identity: &str) -> bool {
        match self.device.strip_suffix('*') {
            Some(prefix) => identity.starts_with(prefix),
            None => self.device == identity,
        }
    }

    /// Whether this is a throttle lever (an absolute throttle), whose dead
    /// zone sits at idle and which may have a reverse zone.
    #[must_use]
    pub fn is_lever(&self) -> bool {
        matches!(
            (self.action, self.mode),
            (Action::Axis(AxisTarget::Throttle), Mode::Absolute)
        )
    }

    /// **The binding as the file writes it**: only what applies to its
    /// control and mode (an axis's shaping, a held axis's threshold, a
    /// button's direction and step), so it reads back the same.
    #[must_use]
    pub fn entry(&self) -> Entry {
        let axis = matches!(self.control, Control::Axis(_));
        let held_axis = axis && matches!(self.mode, Mode::Held | Mode::OneShot);
        Entry {
            device: self.device.clone(),
            control: self.control.text(),
            action: self.action.name(),
            mode: Some(self.mode.name().to_owned()),
            invert: axis && self.shape.invert,
            dead_zone: axis.then_some(self.shape.dead_zone),
            saturation: axis.then_some(self.shape.saturation),
            curve: axis.then_some(self.shape.curve),
            range: if axis { self.shape.range } else { None },
            reverse_below: if self.is_lever() {
                self.shape.reverse_below
            } else {
                None
            },
            threshold: held_axis.then_some(self.threshold),
            direction: (self.mode == Mode::Buttons).then_some(self.direction),
            step: if self.mode == Mode::Buttons {
                self.step
            } else {
                None
            },
        }
    }
}

/// **One entry of the file, as written** (`device_bindings.json`, and
/// `controls.json`'s `bindings`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    device: String,
    control: String,
    action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    invert: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dead_zone: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saturation: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    curve: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reverse_below: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    threshold: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    direction: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    step: Option<f32>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    bindings: Vec<Entry>,
}

impl Entry {
    /// The binding the entry names, or what is wrong with it.
    pub fn binding(self) -> Result<Binding, String> {
        let control = Control::parse(&self.control)?;
        let action = Action::from_name(&self.action)?;
        let is_axis = matches!(control, Control::Axis(_));
        let default_mode = action.default_mode(control);
        let mode = match &self.mode {
            Some(name) => Mode::from_name(name).ok_or_else(|| {
                format!("mode {name:?}: expected held, one_shot, rate, absolute or buttons")
            })?,
            None => default_mode,
        };
        // The mode has to fit the control and the action.
        match (action, mode) {
            (Action::Axis(AxisTarget::LegsTurn), Mode::Absolute) => {
                return Err("legs_turn is a rate: its mode is rate or buttons".to_owned());
            }
            (Action::Axis(_), Mode::Rate | Mode::Absolute) if !is_axis => {
                return Err(format!(
                    "{:?} on {:?}: a button or a hat drives an axis in the buttons mode",
                    self.action, self.control
                ));
            }
            (Action::Axis(_), Mode::Held | Mode::OneShot) => {
                return Err(format!(
                    "{:?} is an axis: its mode is rate, absolute or buttons",
                    self.action
                ));
            }
            (Action::Pad(a), Mode::Held) if !a.is_held() => {
                return Err(format!(
                    "{:?} is a press: its mode is one_shot",
                    self.action
                ));
            }
            (Action::Pad(a), Mode::OneShot) if a.is_held() => {
                return Err(format!("{:?} is held: its mode is held", self.action));
            }
            (Action::Pad(_), Mode::Rate | Mode::Absolute | Mode::Buttons) => {
                return Err(format!(
                    "{:?} is a button's action: its mode is held or one_shot",
                    self.action
                ));
            }
            (Action::Look(_) | Action::Jet(_), m) if m != Mode::Held => {
                return Err(format!("{:?} is held: its mode is held", self.action));
            }
            _ => {}
        }
        let lever = matches!(
            (action, mode),
            (Action::Axis(AxisTarget::Throttle), Mode::Absolute)
        );
        if self.reverse_below.is_some() && !lever {
            return Err(format!(
                "reverse_below is a throttle lever's (the throttle, absolute), not {:?}'s",
                self.action
            ));
        }
        let bounded = |value: f32, range: &std::ops::RangeInclusive<f32>| {
            value.clamp(*range.start(), *range.end())
        };
        let shape = AxisShape {
            invert: self.invert,
            dead_zone: bounded(
                self.dead_zone.unwrap_or(if lever {
                    LEVER_DEAD_ZONE
                } else {
                    CENTRE_DEAD_ZONE
                }),
                &DEAD_ZONE,
            ),
            saturation: bounded(self.saturation.unwrap_or(1.0), &SATURATION),
            curve: bounded(self.curve.unwrap_or(1.0), &CURVE),
            range: self.range,
            reverse_below: self
                .reverse_below
                .filter(|z| z.is_finite())
                .map(|z| bounded(z, &REVERSE_ZONE)),
        };
        if shape.saturation <= shape.dead_zone {
            return Err(format!(
                "saturation {} is not past the dead zone {}",
                shape.saturation, shape.dead_zone
            ));
        }
        let direction = self.direction.unwrap_or(1.0);
        Ok(Binding {
            device: self.device,
            control,
            action,
            mode,
            shape,
            threshold: self.threshold.unwrap_or(0.5),
            direction: if direction < 0.0 { -1.0 } else { 1.0 },
            step: self.step.filter(|s| s.is_finite() && *s > 0.0),
        })
    }
}

/// **The bindings read from a file.**
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bindings {
    pub list: Vec<Binding>,
}

impl Bindings {
    /// The file's bindings, or what is wrong with it (the first bad entry,
    /// counted from 1).
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if file.version != VERSION {
            return Err(format!(
                "version {} (this build reads {VERSION})",
                file.version
            ));
        }
        let list = file
            .bindings
            .into_iter()
            .enumerate()
            .map(|(i, entry)| {
                entry
                    .binding()
                    .map_err(|e| format!("binding {}: {e}", i + 1))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { list })
    }

    /// A file's bindings by path, or why not: missing, unreadable, or not
    /// the format.
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::parse(&text).map_err(|e| format!("does not read: {e}"))
    }

    /// **The bindings to fly with**: the lever's file, else `controls.json`'s
    /// own; said in the log either way. `None` without any, or when the
    /// lever's file is missing or does not read (said loudly: [`Source`]).
    #[must_use]
    pub fn load() -> Option<Self> {
        match Source::read() {
            (Source::Lever { path, count }, Some(bindings)) => {
                println!(
                    "devices: {count} binding(s) from {LEVER}={}",
                    path.display()
                );
                Some(bindings)
            }
            (source @ Source::LeverFailed { .. }, _) => {
                eprintln!("devices: {}", source.line());
                None
            }
            (Source::Controls { count }, Some(bindings)) if count > 0 => {
                println!("devices: {count} binding(s) from the controls file");
                Some(bindings)
            }
            _ => None,
        }
    }
}

/// **Where the flight's device bindings come from**: said in the client's
/// first log lines ([`say_at_start`]) and at the head of the Controls
/// page's device list, so a lever naming a file that is not there is seen
/// (the owner's flight of 2026-11-08 named `\bind-stick.json`, a variable
/// empty in the window he launched from, and saw a stick that did nothing).
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// `MERCS_DEVICE_BINDINGS` names a file that reads.
    Lever { path: PathBuf, count: usize },
    /// `MERCS_DEVICE_BINDINGS` names a file that is missing or does not
    /// read: the flight flies no device bindings.
    LeverFailed { path: PathBuf, why: String },
    /// The controls file's own (none is a count of nought).
    Controls { count: usize },
}

impl Source {
    /// The lever's file, if the lever is set (an empty value is unset).
    #[must_use]
    pub fn lever() -> Option<PathBuf> {
        std::env::var_os(LEVER)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }

    /// Where the bindings come from now, and the bindings.
    #[must_use]
    pub fn read() -> (Self, Option<Bindings>) {
        match Self::lever() {
            Some(path) => match Bindings::read(&path) {
                Ok(bindings) => (
                    Self::Lever {
                        path,
                        count: bindings.list.len(),
                    },
                    Some(bindings),
                ),
                Err(why) => (Self::LeverFailed { path, why }, None),
            },
            None => {
                let list = crate::pad_bindings::Controls::load().bindings;
                (
                    Self::Controls { count: list.len() },
                    Some(Bindings { list }),
                )
            }
        }
    }

    /// Whether the lever's file failed.
    #[must_use]
    pub fn failed(&self) -> bool {
        matches!(self, Self::LeverFailed { .. })
    }

    /// **The line to say**: where the bindings come from, or what is wrong.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Lever { path, count } => {
                format!("{count} binding(s) from {LEVER}={}", path.display())
            }
            Self::LeverFailed { path, why } => format!(
                "{LEVER}={}: {why}{}; the flight flies NO device bindings",
                path.display(),
                if looks_cut(path) {
                    " (the path starts at the drive's root with no folder: was a variable in it empty?)"
                } else {
                    ""
                }
            ),
            Self::Controls { count: 0 } => {
                "no device bindings (the Controls page's FLIGHT DEVICES sets them)".to_owned()
            }
            Self::Controls { count } => format!("{count} binding(s) from the controls file"),
        }
    }
}

/// A path that begins at a root with nothing between it and the file
/// (`\bind-stick.json`): what `$folder\bind-stick.json` becomes when
/// `$folder` is empty.
fn looks_cut(path: &std::path::Path) -> bool {
    // The setting may contain a Windows path even on a Unix host.
    let text = path.to_string_lossy();
    let Some(file) = text.strip_prefix(['\\', '/']) else {
        return false;
    };
    !file.is_empty() && !file.contains(['\\', '/'])
}

/// **The client's first lines on the devices' bindings** ([`Source`]): on
/// stdout, and on stderr as well when the lever's file failed.
pub fn say_at_start() {
    let (source, _) = Source::read();
    println!("devices: {}", source.line());
    if source.failed() {
        eprintln!("devices: {}", source.line());
    }
}

/// **One frame of the bound devices as intent**, in the pad's units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceFrame {
    /// Leg yaw, `-1..=1`, **left positive**, as `ActionState::turn` is.
    pub turn: f32,
    /// Torso rates in degrees a second, **left and up positive**.
    pub pan_rate: f32,
    pub tilt_rate: f32,
    /// The held throttle's rate, in full scales a second.
    pub throttle_rate: f32,
    /// Absolute axes that moved this frame: the torso's twist as a
    /// fraction of its limit (**left positive**), its tilt of its range (up
    /// positive), the throttle's level `0..=1`.
    pub pan_set: Option<f32>,
    pub tilt_set: Option<f32>,
    pub throttle_set: Option<f32>,
    /// The reverse latch, set or cleared by a lever with a reverse zone on
    /// the frames it moves.
    pub reverse_set: Option<bool>,
    /// The original's glances held (`glance_*`).
    pub glances: crate::head_look::Glances,
    /// The free look's pan held (`look_*`): up, down, left, right.
    pub look: [bool; 4],
    /// The jets' four ways held (`jet_*`), forward, back, left, right: each
    /// the strongest of its bindings, which [`Self::jet`] picks among while
    /// the jets are held.
    pub jets: [f32; 4],
    /// Steps pressed this frame (buttons with `step`), in the same
    /// fractions.
    pub pan_step: f32,
    pub tilt_step: f32,
    pub throttle_step: f32,
    pub fire: bool,
    pub jump: bool,
    pub groups: [bool; 5],
    pub fire_current_group: bool,
    /// The one-shot actions whose control went down this frame.
    pub pressed: Vec<PadAction>,
}

impl DeviceFrame {
    /// Whether this frame asks for anything at all.
    #[must_use]
    pub fn idle(&self) -> bool {
        *self == Self::default()
    }

    fn rate(slot: &mut f32, value: f32) {
        if value.abs() > slot.abs() {
            *slot = value;
        }
    }

    /// **The jet the devices pick**: the strongest of the four ways held,
    /// as the pad's movement stick picks its strongest direction (the
    /// recovered jets are four exclusive cases); `None` with none held.
    #[must_use]
    pub fn jet(&self) -> Option<JetAction> {
        JetAction::ALL
            .iter()
            .map(|(jet, _)| (*jet, self.jets[jet.index()]))
            .filter(|(_, strength)| *strength > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(jet, _)| jet)
    }

    /// **The free look's pan held, as a hat**: the way the `look_*`
    /// actions point together (up and left is north-west).
    #[must_use]
    pub fn look_hat(&self) -> Hat {
        let [up, down, left, right] = self.look.map(f32::from);
        Hat::from_axes(right - left, up - down)
    }
}

/// `MERCS_DEVICE_FRAME_LOG=1`: a window flight's bound devices said once a
/// second, as the self-test's `devices at frame` lines are, for a run that
/// shows what a device flies (round fifteen's arrival over the mission
/// menu). Off unless set; it reads and prints, nothing else.
pub const FRAME_LOG_LEVER: &str = "MERCS_DEVICE_FRAME_LOG";

/// **This frame of the bound devices in the log**, at most once a second
/// of the flight, under [`FRAME_LOG_LEVER`]: the frame's intent (nothing
/// while the mission menu is up; an absolute axis's level only on a frame
/// it moved), and the Mech's place (`x`, `z`), heading and throttle.
pub fn log_frame(frame: &DeviceFrame, mech: [f32; 4], menu_open: bool) {
    thread_local! {
        /// Whether the lever is on, the first frame's time, the last second said.
        static LOG: std::cell::Cell<Option<(bool, std::time::Instant, u64)>> =
            const { std::cell::Cell::new(None) };
    }
    let (on, start, said) = LOG.with(std::cell::Cell::get).unwrap_or_else(|| {
        let on = std::env::var(FRAME_LOG_LEVER).is_ok_and(|v| v.trim() == "1");
        (on, std::time::Instant::now(), u64::MAX)
    });
    let elapsed = start.elapsed();
    let second = elapsed.as_secs();
    LOG.with(|log| log.set(Some((on, start, second))));
    if !on || second == said {
        return;
    }
    let level = |v: Option<f32>| v.map_or_else(|| "-".to_owned(), |v| format!("{v:.3}"));
    println!(
        "devices: frame at {:.1} s: turn {:.3} pan {:.3} tilt {:.3} throttle level {} rate {:.3} fire {} jump {} groups {:?} menu {}; mech at ({:.1}, {:.1}) heading {:.1} throttle {:.3}",
        elapsed.as_secs_f64(),
        frame.turn,
        frame.pan_rate,
        frame.tilt_rate,
        level(frame.throttle_set),
        frame.throttle_rate,
        frame.fire,
        frame.jump,
        frame.groups,
        if menu_open { "open" } else { "closed" },
        mech[0],
        mech[1],
        mech[2],
        mech[3],
    );
}

/// What the binder remembers of a device between frames.
#[derive(Debug, Clone)]
struct Seen {
    /// The device's first reading since it connected.
    first: DeviceSnapshot,
    /// Whether it has been heard from (see the module's head).
    heard: bool,
    /// The last reading.
    before: DeviceSnapshot,
}

fn at_rest(device: &DeviceSnapshot) -> bool {
    device.axes.iter().all(|a| a.abs() < 0.001)
        && device.buttons.iter().all(|b| !b)
        && device.hats.iter().all(|h| *h == Hat::Centre)
}

/// `MERCS_SELFTEST_FLIGHT_DEVICES=controls`: a self-test flies from the
/// controls file's device bindings, as a flight does (ADR 0110, *Self-tests
/// and the controls file*). Not `MERCS_SELFTEST_DEVICE`, the audio's
/// `real` device.
pub const SELFTEST_LEVER: &str = "MERCS_SELFTEST_FLIGHT_DEVICES";

/// **What asks a self-test to fly from the flight devices** (ADR 0110,
/// *Self-tests and the controls file*). Nothing else does: the per-user
/// controls file's bindings are a flight's, not a self-test's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelftestAsk {
    /// `MERCS_DEVICE_BINDINGS` names a file.
    Bindings,
    /// `MERCS_DEVICE_PROFILE` is set, to anything but `off`.
    Profile,
    /// The hat's devices are scripted (`MERCS_INPUT_SCRIPT`).
    Script,
    /// `MERCS_SELFTEST_FLIGHT_DEVICES=controls`.
    Controls,
}

impl SelftestAsk {
    /// The ask from the levers' values: whether `MERCS_DEVICE_BINDINGS` is
    /// set, `MERCS_DEVICE_PROFILE`'s value, whether the hat is scripted, and
    /// [`SELFTEST_LEVER`]'s value; `None` with none of them.
    #[must_use]
    pub fn choose(
        bindings_lever: bool,
        profile: Option<&str>,
        scripted: bool,
        lever: Option<&str>,
    ) -> Option<Self> {
        if bindings_lever {
            Some(Self::Bindings)
        } else if profile.is_some_and(|v| !matches!(v.trim(), "" | "off")) {
            Some(Self::Profile)
        } else if scripted {
            Some(Self::Script)
        } else {
            lever
                .is_some_and(|v| v.trim() == "controls")
                .then_some(Self::Controls)
        }
    }

    /// What the log says of it.
    #[must_use]
    pub fn words(self) -> String {
        match self {
            Self::Bindings => format!("{LEVER} names a file"),
            Self::Profile => format!("{} is set", super::profiles::LEVER),
            Self::Script => format!("the hat's devices are scripted, {}", super::script::LEVER),
            Self::Controls => format!("{SELFTEST_LEVER}=controls: the controls file's bindings"),
        }
    }
}

/// **The bindings applied frame by frame**: the devices' last readings for
/// the presses' edges, whether each has been heard from, and each absolute
/// binding's last value for "moved".
#[derive(Debug, Clone, Default)]
pub struct Binder {
    pub bindings: Bindings,
    seen: BTreeMap<String, Seen>,
    /// Per binding (by index) and device: the absolute value last applied.
    applied: BTreeMap<(usize, String), f32>,
    /// `MERCS_DEVICE_PROFILE`: the profile a device no binding names takes
    /// when it arrives, for the run.
    pub profile: Option<super::profiles::Choice>,
    /// **A pad is connected** (devices-p4b): Enhanced's choice then gives
    /// pedals no toes, the pad throttling. Set by the client each frame.
    pub pad: bool,
    /// **The profile the controls file remembers for each device** (its
    /// device list; the first-connect prompt's answers among them), said in
    /// the log when the device arrives.
    pub started: BTreeMap<String, String>,
}

impl Binder {
    #[must_use]
    pub fn new(bindings: Bindings) -> Self {
        Self {
            bindings,
            ..Self::default()
        }
    }

    /// The flight's binder: the bindings ([`Bindings::load`]) and the
    /// profile lever, whose `auto` is the original's choice when `classic`
    /// (the flight's Classic look) and Enhanced's otherwise; `None` with
    /// neither.
    #[must_use]
    pub fn from_env(classic: bool) -> Option<Self> {
        let profile = super::profiles::Choice::from_env(classic);
        let bindings = Bindings::load();
        if bindings.is_none() && profile.is_none() {
            return None;
        }
        let started = if Source::lever().is_none() {
            crate::pad_bindings::Controls::load()
                .devices
                .into_iter()
                .filter_map(|k| Some((k.identity, k.profile?)))
                .collect()
        } else {
            BTreeMap::new()
        };
        Some(Self {
            profile,
            started,
            ..Self::new(bindings.unwrap_or_default())
        })
    }

    /// **A self-test's binder** (ADR 0110, *Self-tests and the controls
    /// file*): the flight's ([`Self::from_env`]) only when the run asks for
    /// flight devices ([`SelftestAsk`]), each way said in the log. Without
    /// an ask it is `None` and the controls file's device bindings are not
    /// flown (the start's source line, [`say_at_start`], still counts
    /// them), so a PC whose controls file binds a stick that is always
    /// connected (vJoy) does not fly the self-test's Mech from it in place
    /// of the run's scripted turn and trigger. `scripted`: the hat's devices
    /// are scripted (`MERCS_INPUT_SCRIPT`).
    #[must_use]
    pub fn for_selftest(classic: bool, scripted: bool) -> Option<Self> {
        let lever = std::env::var(SELFTEST_LEVER).ok();
        if let Some(value) = lever
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty() && *v != "controls")
        {
            eprintln!(
                "devices: {SELFTEST_LEVER}={value:?} names nothing (controls); not asked by it"
            );
        }
        let profile = std::env::var(super::profiles::LEVER).ok();
        let ask = SelftestAsk::choose(
            Source::lever().is_some(),
            profile.as_deref(),
            scripted,
            lever.as_deref(),
        );
        if let Some(ask) = ask {
            println!(
                "devices: the self-test flies the flight devices ({})",
                ask.words()
            );
            Self::from_env(classic)
        } else {
            println!(
                "devices: the self-test flies no flight devices: the controls file's device \
                 bindings are a flight's, not flown here; {SELFTEST_LEVER}=controls, {LEVER}, {} \
                 or a scripted hat ({}) asks for them",
                super::profiles::LEVER,
                super::script::LEVER
            );
            None
        }
    }

    /// **The devices arriving that no binding names take the profile lever's
    /// profiles**, chosen together (Enhanced's choice looks at the setup),
    /// for the run, each said in the log.
    fn give_profiles(&mut self, devices: &[DeviceSnapshot]) {
        let Some(choice) = self.profile else {
            return;
        };
        let arriving: Vec<&DeviceSnapshot> = devices
            .iter()
            .filter(|d| {
                !self.seen.contains_key(&d.identity)
                    && !self.bindings.list.iter().any(|b| b.names(&d.identity))
            })
            .collect();
        if arriving.is_empty() {
            return;
        }
        let throttle_elsewhere =
            devices.iter().any(|d| {
                !arriving.iter().any(|a| a.identity == d.identity)
                    && self.bindings.list.iter().any(|b| {
                        b.names(&d.identity) && b.action == Action::Axis(AxisTarget::Throttle)
                    })
            });
        let chosen = choice.for_devices(&arriving, throttle_elsewhere, self.pad);
        let words = if self.pad && choice == super::profiles::Choice::Enhanced {
            format!("{}, a pad connected", choice.words())
        } else {
            choice.words()
        };
        let mut added = Vec::new();
        for (device, profile) in arriving.into_iter().zip(chosen) {
            let Some(profile) = profile else {
                continue;
            };
            let list = profile.bindings(device);
            println!(
                "devices: {:?} takes the {} profile ({} binding(s)) for this run ({})",
                device.name,
                profile.label(),
                list.len(),
                words
            );
            added.extend(list);
        }
        self.bindings.list.extend(added);
    }

    /// **The devices with every hat a binding names centred**, for the
    /// hat's look (ADR 0170), which reads the first hat off centre: a hat
    /// bound to an action does not also look.
    #[must_use]
    pub fn without_bound_hats(&self, devices: &[DeviceSnapshot]) -> Vec<DeviceSnapshot> {
        devices
            .iter()
            .map(|device| {
                let mut device = device.clone();
                for binding in &self.bindings.list {
                    if let Control::Hat(i, _) = binding.control
                        && binding.names(&device.identity)
                        && let Some(hat) = device.hats.get_mut(i)
                    {
                        *hat = Hat::Centre;
                    }
                }
                device
            })
            .collect()
    }

    /// Whether `identity` has been heard from.
    #[cfg(test)]
    #[must_use]
    pub fn heard(&self, identity: &str) -> bool {
        self.seen.get(identity).is_some_and(|s| s.heard)
    }

    /// **This frame's devices as intent.** A device gone since the last
    /// frame is forgotten (its absolute axes wait to be heard again when it
    /// comes back); one arriving is said in the log with its bindings.
    pub fn frame(&mut self, devices: &[DeviceSnapshot]) -> DeviceFrame {
        self.seen
            .retain(|identity, _| devices.iter().any(|d| d.identity == *identity));
        self.applied
            .retain(|(_, identity), _| devices.iter().any(|d| d.identity == *identity));
        self.give_profiles(devices);
        let mut frame = DeviceFrame::default();
        for device in devices {
            let seen = self.seen.entry(device.identity.clone()).or_insert_with(|| {
                let bound = self
                    .bindings
                    .list
                    .iter()
                    .filter(|b| b.names(&device.identity))
                    .count();
                println!(
                    "devices: {:?} has {bound} binding(s); bind it as \"device\": {}",
                    device.name,
                    serde_json::Value::String(device.identity.clone())
                );
                if let Some(name) = self.started.get(&device.identity) {
                    println!(
                        "devices: {:?} flies the {} profile the controls file remembers",
                        device.name,
                        super::profiles::Profile::from_name(name)
                            .map_or(name.as_str(), |p| p.label())
                    );
                }
                Seen {
                    first: device.clone(),
                    heard: !at_rest(device),
                    before: device.clone(),
                }
            });
            if !seen.heard && *device != seen.first {
                seen.heard = true;
                println!(
                    "devices: {:?} heard from: its absolute axes set their levels now",
                    device.name
                );
            }
            let heard = seen.heard;
            let before = std::mem::replace(&mut seen.before, device.clone());
            for (index, binding) in self.bindings.list.iter().enumerate() {
                if !binding.names(&device.identity) {
                    continue;
                }
                apply(
                    binding,
                    device,
                    &before,
                    heard,
                    self.applied.entry((index, device.identity.clone())),
                    &mut frame,
                );
            }
        }
        frame
    }
}

fn apply(
    binding: &Binding,
    device: &DeviceSnapshot,
    before: &DeviceSnapshot,
    heard: bool,
    applied: std::collections::btree_map::Entry<'_, (usize, String), f32>,
    frame: &mut DeviceFrame,
) {
    let held_now = binding
        .control
        .held(device, &binding.shape, binding.threshold);
    let pressed = held_now
        && !binding
            .control
            .held(before, &binding.shape, binding.threshold);
    match (binding.action, binding.mode) {
        (Action::Pad(action), Mode::Held) => {
            if held_now {
                match action {
                    PadAction::Fire => frame.fire = true,
                    PadAction::Jump => frame.jump = true,
                    PadAction::FireGroup1 => frame.groups[0] = true,
                    PadAction::FireGroup2 => frame.groups[1] = true,
                    PadAction::FireGroup3 => frame.groups[2] = true,
                    PadAction::FireGroup4 => frame.groups[3] = true,
                    PadAction::FireGroup5 => frame.groups[4] = true,
                    PadAction::FireCurrentGroup => frame.fire_current_group = true,
                    _ => {}
                }
            }
        }
        (Action::Pad(action), _) => {
            if pressed {
                frame.pressed.push(action);
            }
        }
        (Action::Jet(jet), _) => {
            if held_now {
                let strength = match binding.control {
                    Control::Axis(i) => binding
                        .shape
                        .centred(device.axes.get(i).copied().unwrap_or(0.0)),
                    Control::Button(_) | Control::Hat(..) => 1.0,
                };
                let slot = &mut frame.jets[jet.index()];
                *slot = slot.max(strength);
            }
        }
        (Action::Look(look), _) => {
            if held_now {
                let g = &mut frame.glances;
                match look {
                    LookAction::GlanceUp => g.up = true,
                    LookAction::GlanceDown => g.down = true,
                    LookAction::GlanceLeft => g.left = true,
                    LookAction::GlanceRight => g.right = true,
                    LookAction::LookUp => frame.look[0] = true,
                    LookAction::LookDown => frame.look[1] = true,
                    LookAction::LookLeft => frame.look[2] = true,
                    LookAction::LookRight => frame.look[3] = true,
                }
            }
        }
        (Action::Axis(target), Mode::Rate) => {
            let Control::Axis(i) = binding.control else {
                return;
            };
            let v = binding
                .shape
                .centred(device.axes.get(i).copied().unwrap_or(0.0));
            match target {
                AxisTarget::LegsTurn => DeviceFrame::rate(&mut frame.turn, -v),
                AxisTarget::TorsoPan => {
                    DeviceFrame::rate(&mut frame.pan_rate, -v * AIM_PAN_DEGREES_PER_SECOND);
                }
                AxisTarget::TorsoTilt => {
                    DeviceFrame::rate(&mut frame.tilt_rate, v * AIM_TILT_DEGREES_PER_SECOND);
                }
                AxisTarget::Throttle => DeviceFrame::rate(
                    &mut frame.throttle_rate,
                    v * THROTTLE_FULL_SCALES_PER_SECOND,
                ),
            }
        }
        (Action::Axis(target), Mode::Absolute) => {
            let Control::Axis(i) = binding.control else {
                return;
            };
            if !heard {
                return;
            }
            let raw = device.axes.get(i).copied().unwrap_or(0.0);
            // A reverse zone's reverse is the negative of its level here,
            // so a move across the zone's top is a move.
            let value = match target {
                AxisTarget::Throttle => match binding.shape.throttle(raw) {
                    (level, true) => -level,
                    (level, false) => level,
                },
                // Right is negative, as the torso's pan is.
                AxisTarget::TorsoPan => -binding.shape.centred(raw),
                AxisTarget::TorsoTilt => binding.shape.centred(raw),
                AxisTarget::LegsTurn => return,
            };
            // **Set on the frames it moves**, by more than noise; the
            // first heard reading is a move.
            let moved = match applied {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(value);
                    true
                }
                std::collections::btree_map::Entry::Occupied(mut slot) => {
                    let moved = (value - *slot.get()).abs() > MOVED
                        || (value != *slot.get() && (value == 0.0 || value.abs() == 1.0));
                    if moved {
                        slot.insert(value);
                    }
                    moved
                }
            };
            if moved {
                match target {
                    AxisTarget::Throttle => {
                        let (level, reverse) = binding.shape.throttle(raw);
                        frame.throttle_set = Some(level);
                        if binding.shape.reverse_below.is_some() {
                            frame.reverse_set = Some(reverse);
                        }
                    }
                    AxisTarget::TorsoPan => frame.pan_set = Some(value),
                    AxisTarget::TorsoTilt => frame.tilt_set = Some(value),
                    AxisTarget::LegsTurn => {}
                }
            }
        }
        (Action::Axis(target), Mode::Buttons) => {
            let d = binding.direction;
            if let Some(step) = binding.step {
                if pressed {
                    match target {
                        AxisTarget::Throttle => frame.throttle_step += d * step,
                        AxisTarget::TorsoPan => frame.pan_step -= d * step,
                        AxisTarget::TorsoTilt => frame.tilt_step += d * step,
                        // A turn has no level to step; the press turns.
                        AxisTarget::LegsTurn => DeviceFrame::rate(&mut frame.turn, -d),
                    }
                }
            } else if held_now {
                match target {
                    AxisTarget::LegsTurn => DeviceFrame::rate(&mut frame.turn, -d),
                    AxisTarget::TorsoPan => {
                        DeviceFrame::rate(&mut frame.pan_rate, -d * AIM_PAN_DEGREES_PER_SECOND);
                    }
                    AxisTarget::TorsoTilt => {
                        DeviceFrame::rate(&mut frame.tilt_rate, d * AIM_TILT_DEGREES_PER_SECOND);
                    }
                    AxisTarget::Throttle => DeviceFrame::rate(
                        &mut frame.throttle_rate,
                        d * THROTTLE_FULL_SCALES_PER_SECOND,
                    ),
                }
            }
        }
        (Action::Axis(_), Mode::Held | Mode::OneShot) => {}
    }
}

#[cfg(test)]
#[path = "bindings_tests.rs"]
mod tests;
