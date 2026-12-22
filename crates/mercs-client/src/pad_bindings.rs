//! **What the pad does**: the actions a button can hold, the default layout,
//! the player's `controls.json`, and one frame of the pad turned into intent
//! ([`PadFrame`]) and menu steps ([`MenuNav`]).
//!
//! Nothing here touches a device; it reads [`PadState`], so all of it is
//! tested without one. See `docs/PLAN_CONTROLLER_SUPPORT.md` for the layout's
//! reasons.

use std::path::PathBuf;

use crate::devices::nav::MenuInput;
use crate::pad::{BUTTON_COUNT, PadButton, PadState, TRIGGER_HELD};

/// Everything a pad button can be bound to.
///
/// **Held** actions are levels, merged into the keyboard's held controls; the
/// rest are presses, carried out once on the frame the button goes down, by
/// the same code the keyboard's key runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PadAction {
    Fire,
    FireGroup1,
    FireGroup2,
    FireGroup3,
    FireGroup4,
    FireGroup5,
    FireCurrentGroup,
    AlphaStrike,
    NextWeaponGroup,
    ToggleGroupFire,
    NextWeapon,
    JettisonAmmo,
    Jump,
    FullStop,
    Reverse,
    RecentreTorso,
    ShutdownOverride,
    TargetNearest,
    TargetNext,
    TargetPrevious,
    TargetAtReticle,
    TargetFriendly,
    ClearTarget,
    Inspect,
    ToggleView,
    CockpitZoom,
    CockpitStructure,
    LightAmplification,
    ImageEnhancement,
    /// Align legs to torso (item 21). Unbound on a pad by default.
    AlignLegs,
    NextNavPoint,
    PreviousNavPoint,
    RadarMode,
    RadarMap,
    RadarZoomIn,
    RadarZoomOut,
    TargetDisplayMode,
    CyclePane,
    /// `MFD_CYCLE_A`..`F`, named for where each pane sits in the element
    /// table of `docs/behavior/hud.md`: along the bottom, elements 17, 31,
    /// 32 and 33 left of the lower-right pane (2), and 26 and 22 above the
    /// two corners.
    CyclePaneLowerLeft,
    CyclePaneSecondLower,
    CyclePaneMiddleLower,
    CyclePaneFourthLower,
    CyclePaneUpperLeft,
    CyclePaneUpperRight,
    ResetPanes,
    Objectives,
    Autopilot,
    CommandComputer,
    /// **The mission menu**, which pauses the mission. A file written when
    /// there was a pause action binds it here: it is what pausing is now.
    #[serde(alias = "Pause")]
    MissionMenu,
    /// **The reactor down, or up once shut down** (`SHUTDOWN_MECH`,
    /// `STARTUP_MECH`), where the pause action stood.
    Power,
    NextViewpoint,
    LeaveMission,
    /// `TOGGLE_AMS` (`RULE` 112): park or wake the anti-missile system. No
    /// default button.
    ToggleAms,
    /// `TOGGLE_MASC` (`RULE` 147): engage or disengage the MASC. No default
    /// button: the pads are full.
    ToggleMasc,
    Searchlight,
    /// **The weapon grid** (tester feedback item 29, `RULE` 142): the cell
    /// cursor up, down, left and right, and the toggle of its weapon in its
    /// group. No default button: the D-pad's are taken.
    GridUp,
    GridDown,
    GridLeft,
    GridRight,
    GridToggle,
}

impl PadAction {
    /// In the order the Controls page lists them.
    pub const ALL: [Self; 60] = [
        Self::Fire,
        Self::FireGroup1,
        Self::FireGroup2,
        Self::FireGroup3,
        Self::FireGroup4,
        Self::FireGroup5,
        Self::FireCurrentGroup,
        Self::AlphaStrike,
        Self::NextWeaponGroup,
        Self::ToggleGroupFire,
        // The weapon grid (item 29), beside the groups' other actions.
        Self::GridUp,
        Self::GridDown,
        Self::GridLeft,
        Self::GridRight,
        Self::GridToggle,
        Self::NextWeapon,
        Self::JettisonAmmo,
        Self::Jump,
        Self::FullStop,
        Self::Reverse,
        Self::RecentreTorso,
        Self::ShutdownOverride,
        Self::TargetNearest,
        Self::TargetNext,
        Self::TargetPrevious,
        Self::TargetAtReticle,
        Self::TargetFriendly,
        Self::ClearTarget,
        Self::Inspect,
        Self::ToggleView,
        Self::CockpitZoom,
        Self::CockpitStructure,
        Self::LightAmplification,
        Self::ImageEnhancement,
        Self::AlignLegs,
        Self::NextNavPoint,
        Self::PreviousNavPoint,
        Self::RadarMode,
        Self::RadarMap,
        Self::RadarZoomIn,
        Self::RadarZoomOut,
        Self::TargetDisplayMode,
        Self::CyclePane,
        Self::CyclePaneLowerLeft,
        Self::CyclePaneSecondLower,
        Self::CyclePaneMiddleLower,
        Self::CyclePaneFourthLower,
        Self::CyclePaneUpperLeft,
        Self::CyclePaneUpperRight,
        Self::ResetPanes,
        Self::Objectives,
        Self::Autopilot,
        Self::CommandComputer,
        Self::MissionMenu,
        Self::Power,
        Self::NextViewpoint,
        Self::LeaveMission,
        Self::ToggleAms,
        Self::ToggleMasc,
        Self::Searchlight,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fire => "Fire selected weapon",
            Self::FireGroup1 => "Fire group 1",
            Self::FireGroup2 => "Fire group 2",
            Self::FireGroup3 => "Fire group 3",
            Self::FireGroup4 => "Fire group 4",
            Self::FireGroup5 => "Fire group 5",
            Self::FireCurrentGroup => "Fire current group",
            Self::AlphaStrike => "Alpha strike",
            Self::NextWeaponGroup => "Next weapon group",
            Self::ToggleGroupFire => "Toggle group fire",
            Self::NextWeapon => "Next weapon",
            Self::JettisonAmmo => "Jettison ammunition",
            Self::Jump => "Jump jets (stick steers)",
            Self::FullStop => "Full stop",
            Self::Reverse => "Reverse",
            Self::RecentreTorso => "Recentre torso",
            Self::ShutdownOverride => "Override shutdown",
            Self::TargetNearest => "Target nearest enemy",
            Self::TargetNext => "Next target",
            Self::TargetPrevious => "Previous target",
            Self::TargetAtReticle => "Target at reticle",
            Self::TargetFriendly => "Target friendly",
            Self::ClearTarget => "Clear target",
            Self::Inspect => "Inspect target",
            Self::ToggleView => "Cockpit / chase view",
            Self::CockpitZoom => "Cockpit zoom",
            Self::CockpitStructure => "Show / hide the cockpit",
            Self::LightAmplification => "Light amplification",
            Self::ImageEnhancement => "Image enhancement (Clan Mechs)",
            Self::AlignLegs => "Align legs to torso",
            Self::NextNavPoint => "Next nav point",
            Self::PreviousNavPoint => "Previous nav point",
            Self::RadarMode => "Radar mode",
            Self::RadarMap => "Radar map",
            Self::RadarZoomIn => "Radar zoom in",
            Self::RadarZoomOut => "Radar zoom out",
            Self::TargetDisplayMode => "Target display mode",
            Self::CyclePane => "Cycle the lower-right pane",
            Self::CyclePaneLowerLeft => "Cycle the lower-left (target) pane",
            Self::CyclePaneSecondLower => "Cycle the second lower pane",
            Self::CyclePaneMiddleLower => "Cycle the middle lower pane",
            Self::CyclePaneFourthLower => "Cycle the fourth lower pane",
            Self::CyclePaneUpperLeft => "Cycle the upper-left pane",
            Self::CyclePaneUpperRight => "Cycle the upper-right pane",
            Self::ResetPanes => "Reset the panes",
            Self::Objectives => "Objectives",
            Self::Autopilot => "Autopilot",
            Self::CommandComputer => "Command Computer",
            Self::MissionMenu => "Mission menu",
            Self::Power => "Power down / start up",
            Self::NextViewpoint => "Next viewpoint (mission over)",
            Self::LeaveMission => "Leave the mission (mission over)",
            Self::Searchlight => "Searchlight (Enhanced)",
            Self::ToggleAms => "Anti-missile system on / off",
            Self::ToggleMasc => "MASC on / off (Enhanced)",
            Self::GridUp => "Weapon grid up",
            Self::GridDown => "Weapon grid down",
            Self::GridLeft => "Weapon grid left",
            Self::GridRight => "Weapon grid right",
            Self::GridToggle => "Toggle weapon in group",
        }
    }

    /// Whether the action is a level for as long as the button is held,
    /// rather than a press.
    #[must_use]
    pub const fn is_held(self) -> bool {
        matches!(
            self,
            Self::Fire
                | Self::FireGroup1
                | Self::FireGroup2
                | Self::FireGroup3
                | Self::FireGroup4
                | Self::FireGroup5
                | Self::FireCurrentGroup
                | Self::Jump
        )
    }
}

/// How the throttle stick drives the Mech.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ThrottleModel {
    /// **The stick moves a lever that stays where it is left**, as the
    /// original's held throttle does (`Aim::throttle`).
    #[default]
    Lever,
    /// The speed follows the stick, and letting go stops the Mech.
    Spring,
}

/// **Button pictures in the shell** (ADR 0303): the set the shell's badges
/// are drawn in, or none. A file from before the setting reads Automatic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ButtonPictures {
    /// The pad in hand's kind: PlayStation's shapes for a Sony pad, else
    /// Xbox's letters.
    #[default]
    Automatic,
    Xbox,
    PlayStation,
    Off,
}

impl ButtonPictures {
    pub const ALL: [Self; 4] = [Self::Automatic, Self::Xbox, Self::PlayStation, Self::Off];

    /// Its word on the Controls page.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::Off => "Off",
        }
    }
}

/// The stick and trigger settings.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PadSettings {
    /// Factors on the torso's pan and tilt rates, `0.25..=3` each.
    pub pan_sensitivity: f32,
    pub tilt_sensitivity: f32,
    pub invert_aim_y: bool,
    /// Each stick's radial dead zone, `0..=0.5`: per stick, because a worn
    /// stick drifts on its own.
    pub left_dead_zone: f32,
    pub right_dead_zone: f32,
    /// How far a trigger is pulled to count as held, `0.05..=0.95`.
    pub trigger_threshold: f32,
    pub throttle: ThrottleModel,
    /// The legs and throttle on the right stick and the aim on the left.
    pub swap_sticks: bool,
    /// How hard the pad rumbles, `0..=1`; nought is none (`crate::rumble`).
    pub rumble: f32,
    /// The shell's button pictures (ADR 0303).
    pub button_pictures: ButtonPictures,
}

impl PadSettings {
    pub const SENSITIVITY: std::ops::RangeInclusive<f32> = 0.25..=3.0;
    pub const DEAD_ZONE: std::ops::RangeInclusive<f32> = 0.0..=0.5;
    pub const TRIGGER: std::ops::RangeInclusive<f32> = 0.05..=0.95;
    pub const RUMBLE: std::ops::RangeInclusive<f32> = 0.0..=1.0;

    /// Every figure brought into its range; a hand-edited file may hold
    /// anything, and a NaN takes the default.
    #[must_use]
    fn clamped(self) -> Self {
        let default = Self::default();
        let clamp = |value: f32, range: &std::ops::RangeInclusive<f32>, or: f32| {
            if value.is_nan() {
                or
            } else {
                value.clamp(*range.start(), *range.end())
            }
        };
        Self {
            pan_sensitivity: clamp(self.pan_sensitivity, &Self::SENSITIVITY, 1.0),
            tilt_sensitivity: clamp(self.tilt_sensitivity, &Self::SENSITIVITY, 1.0),
            left_dead_zone: clamp(
                self.left_dead_zone,
                &Self::DEAD_ZONE,
                default.left_dead_zone,
            ),
            right_dead_zone: clamp(
                self.right_dead_zone,
                &Self::DEAD_ZONE,
                default.right_dead_zone,
            ),
            trigger_threshold: clamp(
                self.trigger_threshold,
                &Self::TRIGGER,
                default.trigger_threshold,
            ),
            rumble: clamp(self.rumble, &Self::RUMBLE, default.rumble),
            ..self
        }
    }
}

impl Default for PadSettings {
    fn default() -> Self {
        Self {
            pan_sensitivity: 1.0,
            tilt_sensitivity: 1.0,
            invert_aim_y: false,
            left_dead_zone: 0.15,
            right_dead_zone: 0.15,
            trigger_threshold: TRIGGER_HELD,
            throttle: ThrottleModel::Lever,
            swap_sticks: false,
            rumble: 0.8,
            button_pictures: ButtonPictures::Automatic,
        }
    }
}

/// Which of a button's two actions it gives: the first, or the second while
/// [`MODIFIER`] is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Layer {
    #[default]
    First,
    Second,
}

/// **The button whose hold gives every other button its second action**
/// (the owner's choice, 2026-09-19). Its own first action is a **tap**: it
/// is carried out on the release, when nothing else went down while it was
/// held and it was held for less than [`TAP_SECONDS`].
pub const MODIFIER: PadButton = PadButton::View;
pub const TAP_SECONDS: f32 = 0.4;

/// The player's pad setup: which actions each button holds, and the settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Controls {
    /// The first layer; [`MODIFIER`]'s entry is its tap.
    pub buttons: [Option<PadAction>; BUTTON_COUNT],
    /// The second layer, while [`MODIFIER`] is held; its own entry is unused.
    pub second: [Option<PadAction>; BUTTON_COUNT],
    pub settings: PadSettings,
    /// **Head tracking** (ADR 0170): OpenTrack's UDP output read or not,
    /// and where; `head_tracking` in the file, off when it is missing.
    pub head: crate::head_look::HeadTracking,
    /// **The flight devices the player has set up** (ADR 0110, the file's
    /// version 2): each one's identity, name, kind and the profile its
    /// bindings started from. The pad is the file's first device and not
    /// in this list.
    pub devices: Vec<KnownDevice>,
    /// **The flight devices' bindings** (`crate::devices::bindings`).
    pub bindings: Vec<crate::devices::bindings::Binding>,
}

/// **A flight device the controls remember** (version 2's device list).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct KnownDevice {
    /// Its stable identity (ADR 0110), as the bindings name it.
    pub identity: String,
    /// What it called itself when last seen.
    #[serde(default)]
    pub name: String,
    /// What it is (`stick`, `throttle`, `pedals`, `panel`, `unknown`).
    #[serde(default)]
    pub kind: String,
    /// The profile its bindings started from, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// The pad's identity in the file's device list.
pub const PAD_IDENTITY: &str = "pad";

impl Default for Controls {
    fn default() -> Self {
        let mut controls = Self {
            buttons: [None; BUTTON_COUNT],
            second: [None; BUTTON_COUNT],
            settings: PadSettings::default(),
            head: crate::head_look::HeadTracking::default(),
            devices: Vec::new(),
            bindings: Vec::new(),
        };
        for (button, action) in DEFAULT_LAYOUT {
            controls.buttons[button.index()] = Some(action);
        }
        for (button, action) in DEFAULT_SECOND_LAYER {
            controls.second[button.index()] = Some(action);
        }
        controls
    }
}

/// The default layout, the owner's of 2026-09-19: the four fire groups on
/// the four shoulders, the jets under the right thumb. See
/// `docs/PLAN_CONTROLLER_SUPPORT.md`, *The default layout*.
pub const DEFAULT_LAYOUT: [(PadButton, PadAction); 16] = [
    (PadButton::RightTrigger, PadAction::FireGroup1),
    (PadButton::LeftTrigger, PadAction::FireGroup2),
    (PadButton::RightBumper, PadAction::FireGroup3),
    (PadButton::LeftBumper, PadAction::FireGroup4),
    (PadButton::South, PadAction::Jump),
    (PadButton::East, PadAction::TargetNext),
    // Target at the reticle, `Q`, on a face button because recon flies on
    // it: X, then View + X to inspect (the owner, 2026-09-25).
    (PadButton::West, PadAction::TargetAtReticle),
    (PadButton::North, PadAction::ToggleView),
    (PadButton::DPadUp, PadAction::NextNavPoint),
    (PadButton::DPadDown, PadAction::Reverse),
    (PadButton::DPadLeft, PadAction::NextWeapon),
    (PadButton::DPadRight, PadAction::RadarMap),
    (PadButton::View, PadAction::Autopilot),
    (PadButton::Menu, PadAction::MissionMenu),
    (PadButton::LeftStick, PadAction::FullStop),
    (PadButton::RightStick, PadAction::RecentreTorso),
];

/// The second layer's defaults, with [`MODIFIER`] held.
pub const DEFAULT_SECOND_LAYER: [(PadButton, PadAction); 15] = [
    (PadButton::RightTrigger, PadAction::AlphaStrike),
    (PadButton::LeftTrigger, PadAction::FireGroup5),
    (PadButton::RightBumper, PadAction::NextWeaponGroup),
    (PadButton::LeftBumper, PadAction::Fire),
    (PadButton::South, PadAction::TargetNearest),
    (PadButton::East, PadAction::TargetPrevious),
    (PadButton::West, PadAction::Inspect),
    (PadButton::North, PadAction::ShutdownOverride),
    (PadButton::DPadUp, PadAction::PreviousNavPoint),
    (PadButton::DPadDown, PadAction::CyclePane),
    (PadButton::DPadLeft, PadAction::CockpitZoom),
    // Group fire's toggle, `\`, in radar mode's place (the owner,
    // 2026-09-25); radar mode is `F2` and bindable.
    (PadButton::DPadRight, PadAction::ToggleGroupFire),
    (PadButton::Menu, PadAction::Objectives),
    (PadButton::LeftStick, PadAction::JettisonAmmo),
    (PadButton::RightStick, PadAction::CommandComputer),
];

/// Written into the file. 2 is the shoulders' fire groups and the second
/// layer; a file older than that takes the current defaults and keeps its
/// settings. 3 is target-at-reticle on X and group fire on View + D-pad
/// right, which a layout-2 file takes by [`Controls::moved_in_layout_3`].
const LAYOUT: u32 = 3;

/// **The file's version** (ADR 0110, phase 2). 1, or none: the pad's
/// layout, buttons and settings at the top. 2: a device list, the pad its
/// first device with those under its `pad`, and the flight devices'
/// bindings beside it; a version-1 file reads as before and folds in the
/// phase-1 `device_bindings.json` beside it.
pub const FILE_VERSION: u32 = 2;

impl Controls {
    fn layer(&self, layer: Layer) -> &[Option<PadAction>; BUTTON_COUNT] {
        match layer {
            Layer::First => &self.buttons,
            Layer::Second => &self.second,
        }
    }

    /// What `button` does on `layer`.
    #[must_use]
    pub fn action(&self, layer: Layer, button: PadButton) -> Option<PadAction> {
        if layer == Layer::Second && button == MODIFIER {
            return None;
        }
        self.layer(layer)[button.index()]
    }

    /// Where an action is bound, if anywhere.
    #[must_use]
    pub fn binding_for(&self, action: PadAction) -> Option<(Layer, PadButton)> {
        [Layer::First, Layer::Second].into_iter().find_map(|layer| {
            PadButton::ALL
                .into_iter()
                .find(|button| self.action(layer, *button) == Some(action))
                .map(|button| (layer, button))
        })
    }

    /// Put `action` on `button` in `layer`. A button holds one action a
    /// layer, so whatever it held there is left unbound; an action is bound
    /// once, so it leaves wherever it was. **Refused** — `false` — for the
    /// modifier's second layer, which it cannot have, and for a held action
    /// on the modifier, whose own action is a tap.
    pub fn bind(&mut self, layer: Layer, button: PadButton, action: PadAction) -> bool {
        if button == MODIFIER && (layer == Layer::Second || action.is_held()) {
            return false;
        }
        self.unbind(action);
        match layer {
            Layer::First => self.buttons[button.index()] = Some(action),
            Layer::Second => self.second[button.index()] = Some(action),
        }
        true
    }

    pub fn unbind(&mut self, action: PadAction) {
        for slot in self.buttons.iter_mut().chain(&mut self.second) {
            if *slot == Some(action) {
                *slot = None;
            }
        }
    }

    fn to_file(&self) -> ControlsFile {
        let map = |layer: Layer| {
            PadButton::ALL
                .into_iter()
                .filter_map(|button| Some((button, self.action(layer, button)?)))
                .collect()
        };
        let pad = DeviceFile {
            device: KnownDevice {
                identity: PAD_IDENTITY.to_owned(),
                name: "Game controller".to_owned(),
                kind: crate::devices::DeviceKind::Gamepad.name().to_owned(),
                profile: None,
            },
            pad: Some(PadFile {
                layout: LAYOUT,
                buttons: map(Layer::First),
                second: map(Layer::Second),
                settings: SettingsFile {
                    settings: self.settings,
                    ..SettingsFile::default()
                },
            }),
        };
        ControlsFile {
            version: FILE_VERSION,
            head_tracking: self.head.clone(),
            devices: std::iter::once(pad)
                .chain(self.devices.iter().map(|device| DeviceFile {
                    device: device.clone(),
                    pad: None,
                }))
                .collect(),
            bindings: self
                .bindings
                .iter()
                .map(crate::devices::bindings::Binding::entry)
                .collect(),
            ..ControlsFile::default()
        }
    }

    /// **The file read**: the pad from its place in the version (the top,
    /// or the device list's pad), and in version 2 the flight devices and
    /// their bindings; a binding that does not read is left out and said.
    fn from_file(file: ControlsFile) -> Self {
        let ControlsFile {
            version,
            layout,
            buttons,
            second,
            settings,
            head_tracking,
            devices,
            bindings,
        } = file;
        let (pad, devices) = if version >= 2 {
            let mut pad = None;
            let mut known = Vec::new();
            for device in devices {
                match device.pad {
                    Some(file) if pad.is_none() => pad = Some(file),
                    _ if device.device.identity == PAD_IDENTITY => {}
                    _ => known.push(device.device),
                }
            }
            (pad.unwrap_or_default(), known)
        } else {
            (
                PadFile {
                    layout,
                    buttons,
                    second,
                    settings,
                },
                Vec::new(),
            )
        };
        let mut controls = Self::from_pad(pad, head_tracking);
        controls.devices = devices;
        controls.bindings = bindings
            .into_iter()
            .enumerate()
            .filter_map(|(i, entry)| match entry.binding() {
                Ok(binding) => Some(binding),
                Err(error) => {
                    eprintln!(
                        "controls: binding {} does not read ({error}); left out",
                        i + 1
                    );
                    None
                }
            })
            .collect();
        controls
    }

    fn from_pad(file: PadFile, head: crate::head_look::HeadTracking) -> Self {
        let SettingsFile {
            mut settings,
            aim_sensitivity,
            dead_zone,
        } = file.settings;
        // The first pass's one sensitivity and one dead zone, into both.
        if let Some(value) = aim_sensitivity {
            settings.pan_sensitivity = value;
            settings.tilt_sensitivity = value;
        }
        if let Some(value) = dead_zone {
            settings.left_dead_zone = value;
            settings.right_dead_zone = value;
        }
        let settings = settings.clamped();
        let mut controls = Self {
            settings,
            head,
            ..Self::default()
        };
        if file.layout < 2 {
            return controls;
        }
        controls.buttons = [None; BUTTON_COUNT];
        controls.second = [None; BUTTON_COUNT];
        for (button, action) in file.buttons {
            controls.bind(Layer::First, button, action);
        }
        for (button, action) in file.second {
            controls.bind(Layer::Second, button, action);
        }
        if file.layout == 2 {
            controls.moved_in_layout_3();
        }
        controls
    }

    /// **Layout 3's moves, onto a layout-2 file**, each only where the
    /// player left layout 2's default in place: a button he bound himself
    /// keeps what he gave it.
    fn moved_in_layout_3(&mut self) {
        let at = |c: &Self, layer, button| c.action(layer, button);
        if at(self, Layer::First, PadButton::West) == Some(PadAction::TargetNearest)
            && at(self, Layer::Second, PadButton::South) == Some(PadAction::TargetAtReticle)
        {
            self.buttons[PadButton::West.index()] = Some(PadAction::TargetAtReticle);
            self.second[PadButton::South.index()] = Some(PadAction::TargetNearest);
        }
        if at(self, Layer::Second, PadButton::DPadRight) == Some(PadAction::RadarMode)
            && self.binding_for(PadAction::ToggleGroupFire).is_none()
        {
            self.second[PadButton::DPadRight.index()] = Some(PadAction::ToggleGroupFire);
        }
    }

    /// The saved controls, or the defaults where there are none or they do
    /// not read. A bad file never stops the game from starting.
    #[must_use]
    pub fn load() -> Self {
        path().map_or_else(Self::default, |path| Self::load_from(&path))
    }

    pub(crate) fn load_from(path: &std::path::Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default().folding(path);
        };
        match serde_json::from_str::<ControlsFile>(&text) {
            Ok(file) => {
                let layout = if file.version >= 2 {
                    file.devices
                        .iter()
                        .find_map(|d| d.pad.as_ref().map(|p| p.layout))
                        .unwrap_or(LAYOUT)
                } else {
                    file.layout
                };
                if layout < 2 {
                    eprintln!(
                        "controls: {} holds an older layout; its buttons take the new defaults and its settings are kept",
                        path.display()
                    );
                } else if layout < LAYOUT {
                    eprintln!(
                        "controls: {} holds layout {layout}; it takes layout {LAYOUT}'s moves where its buttons were still the defaults",
                        path.display(),
                    );
                }
                if file.version > FILE_VERSION {
                    eprintln!(
                        "controls: {} is version {} (this build writes {FILE_VERSION}); read as far as this build knows it",
                        path.display(),
                        file.version
                    );
                }
                let version = file.version;
                let controls = Self::from_file(file);
                if version < 2 {
                    controls.folding(path)
                } else {
                    controls
                }
            }
            Err(error) => {
                // **Set aside, because the next save would write over it.**
                // The page loads these defaults and saves on the first
                // change, and a file that only a newer build or a slip of
                // the hand made unreadable is the player's bindings still.
                let aside = path.with_extension("unreadable.json");
                let kept = std::fs::copy(path, &aside).is_ok();
                eprintln!(
                    "controls: {} does not read ({error}); using the defaults{}",
                    path.display(),
                    if kept {
                        format!(", and keeping it as {}", aside.display())
                    } else {
                        String::new()
                    }
                );
                Self::default()
            }
        }
    }

    /// **The phase-1 bindings folded in**: a version-1 or missing
    /// `controls.json` takes `device_bindings.json` from beside it, once,
    /// as the next save writes them into the controls file (version 2 does
    /// not read it again). One that does not read is said and left.
    fn folding(mut self, path: &std::path::Path) -> Self {
        let beside = path.with_file_name(crate::devices::bindings::FILE_NAME);
        if !self.bindings.is_empty() || !beside.exists() {
            return self;
        }
        match crate::devices::bindings::Bindings::read(&beside) {
            Ok(bindings) => {
                println!(
                    "controls: {} binding(s) folded in from {}; the next save keeps them in {}",
                    bindings.list.len(),
                    beside.display(),
                    path.display()
                );
                self.bindings = bindings.list;
            }
            Err(error) => eprintln!("controls: {} {error}; nothing folded in", beside.display()),
        }
        self
    }

    /// Write the controls to the player's file.
    pub fn save(&self) -> std::io::Result<PathBuf> {
        let path = path().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "no data directory")
        })?;
        self.save_to(&path)?;
        Ok(path)
    }

    pub(crate) fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.to_file()).map_err(std::io::Error::other)?;
        // Whole or not at all, as a career is saved: a write cut short would
        // leave half a file, which reads as no bindings at all.
        let temporary = path.with_extension(format!("pending-{}", std::process::id()));
        let result = (|| {
            use std::io::Write;
            let mut output = std::fs::File::create(&temporary)?;
            output.write_all(text.as_bytes())?;
            output.sync_all()?;
            drop(output);
            std::fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }
}

/// **The file's shape** ([`FILE_VERSION`]): version 2 writes the device
/// list, the pad its first entry with its layout, buttons and settings, and
/// the flight devices' bindings; version 1's pad at the top is read and
/// never written.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct ControlsFile {
    version: u32,
    #[serde(skip_serializing)]
    layout: u32,
    #[serde(skip_serializing)]
    buttons: std::collections::BTreeMap<PadButton, PadAction>,
    #[serde(skip_serializing)]
    second: std::collections::BTreeMap<PadButton, PadAction>,
    #[serde(skip_serializing)]
    settings: SettingsFile,
    head_tracking: crate::head_look::HeadTracking,
    devices: Vec<DeviceFile>,
    bindings: Vec<crate::devices::bindings::Entry>,
}

/// **The pad's part**: the layout it was written under, the bound buttons
/// of each layer by name, and the settings.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PadFile {
    layout: u32,
    buttons: std::collections::BTreeMap<PadButton, PadAction>,
    second: std::collections::BTreeMap<PadButton, PadAction>,
    settings: SettingsFile,
}

/// One entry of the device list: the pad's carries `pad`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct DeviceFile {
    #[serde(flatten)]
    device: KnownDevice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pad: Option<PadFile>,
}

/// The settings as the file holds them: today's, and the first pass's two
/// figures that are two apiece now, read and never written.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
struct SettingsFile {
    #[serde(flatten)]
    settings: PadSettings,
    #[serde(default, skip_serializing)]
    aim_sensitivity: Option<f32>,
    #[serde(default, skip_serializing)]
    dead_zone: Option<f32>,
}

/// Where the controls are kept: `MERCS_CONTROLS`, or beside the saves.
#[must_use]
pub fn path() -> Option<PathBuf> {
    path_in(&crate::campaign::env_path)
}

/// [`path`] from the variables `var` gives (a test's own, not the
/// process's).
pub(crate) fn path_in(var: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = var("MERCS_CONTROLS") {
        return Some(path);
    }
    crate::machine::paths::data_dir_in(var).map(|dir| dir.join("Mercs").join("controls.json"))
}

/// Top rates, matching the keyboard's held aim keys and a one-second lever.
pub const AIM_PAN_DEGREES_PER_SECOND: f32 = 90.0;
pub const AIM_TILT_DEGREES_PER_SECOND: f32 = 45.0;
pub const THROTTLE_FULL_SCALES_PER_SECOND: f32 = 1.0;
/// How far the stick has to lean to pick a jet or step a menu.
pub const STICK_STEP: f32 = 0.5;

/// One frame of the pad as intent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PadFrame {
    /// Whether a pad is connected at all.
    pub connected: bool,
    /// Leg yaw, `-1..=1`, **left positive**, as `ActionState::turn` is.
    pub turn: f32,
    /// How fast to move the held throttle, in full scales a second.
    pub throttle_rate: f32,
    /// Under the spring model, the throttle the stick asks for outright.
    pub throttle_level: Option<f32>,
    /// Torso aim rates in degrees a second, **left and up positive**.
    pub pan_rate: f32,
    pub tilt_rate: f32,
    pub fire: bool,
    pub jump: bool,
    pub groups: [bool; 5],
    pub fire_current_group: bool,
    pub jet_forward: bool,
    pub jet_back: bool,
    pub jet_left: bool,
    pub jet_right: bool,
    /// The press actions whose button went down this frame, in button
    /// order, and the modifier's tap on its release.
    pub pressed: Vec<PadAction>,
    /// Whether the jets' button went down this frame, which the viewpoint
    /// hold takes as its next-viewpoint press.
    pub jump_pressed: bool,
    /// The layer the buttons are giving.
    pub layer: Layer,
}

/// The modifier's hold, between frames: how long it has been down, and
/// whether another button went down meanwhile, which spends the tap.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModifierHold {
    held: Option<(f32, bool)>,
}

/// A stick with a radial dead zone taken out and the rest rescaled to reach
/// the edge, so the output starts at zero where the dead zone ends.
#[must_use]
pub fn radial(stick: [f32; 2], dead_zone: f32) -> [f32; 2] {
    let [x, y] = stick.map(|value| if value.is_finite() { value } else { 0.0 });
    let magnitude = x.hypot(y);
    if magnitude <= dead_zone || magnitude == 0.0 {
        return [0.0, 0.0];
    }
    let scaled = ((magnitude - dead_zone) / (1.0 - dead_zone).max(f32::EPSILON)).min(1.0);
    [x / magnitude * scaled, y / magnitude * scaled]
}

/// The aim's response: the direction kept and the magnitude squared, so the
/// middle of the stick is fine and the edge is fast.
#[must_use]
pub fn curved(stick: [f32; 2]) -> [f32; 2] {
    let magnitude = stick[0].hypot(stick[1]);
    [stick[0] * magnitude, stick[1] * magnitude]
}

impl Controls {
    /// This frame's pad as intent: the sticks, the held actions, and the
    /// presses since `before`, `seconds` ago, on the layer [`MODIFIER`]
    /// gives; `hold` carries the modifier's tap between frames.
    #[must_use]
    pub fn frame(
        &self,
        now: &PadState,
        before: &PadState,
        hold: &mut ModifierHold,
        seconds: f32,
    ) -> PadFrame {
        if !now.connected {
            *hold = ModifierHold::default();
            return PadFrame::default();
        }
        let settings = self.settings;
        let (move_stick, aim_stick) = if settings.swap_sticks {
            (now.right, now.left)
        } else {
            (now.left, now.right)
        };
        let (move_zone, aim_zone) = if settings.swap_sticks {
            (settings.right_dead_zone, settings.left_dead_zone)
        } else {
            (settings.left_dead_zone, settings.right_dead_zone)
        };
        let movement = radial(move_stick, move_zone);
        let aim = curved(radial(aim_stick, aim_zone));
        let threshold = settings.trigger_threshold;
        let held = |state: &PadState, button| state.held_past(button, threshold);
        let pressed = |button| held(now, button) && !held(before, button);

        let layer = if held(now, MODIFIER) {
            Layer::Second
        } else {
            Layer::First
        };
        let mut frame = PadFrame {
            connected: true,
            layer,
            ..PadFrame::default()
        };
        let others_pressed = PadButton::ALL
            .into_iter()
            .any(|button| button != MODIFIER && pressed(button));
        if pressed(MODIFIER) {
            hold.held = Some((0.0, others_pressed));
        } else if let Some((held_for, spent)) = &mut hold.held {
            *held_for += seconds;
            *spent |= others_pressed;
        }
        if !held(now, MODIFIER)
            && let Some((held_for, spent)) = hold.held.take()
            && !spent
            && held_for < TAP_SECONDS
            && let Some(tap) = self.buttons[MODIFIER.index()]
            && !tap.is_held()
        {
            frame.pressed.push(tap);
        }
        for button in PadButton::ALL {
            if button == MODIFIER {
                continue;
            }
            let Some(action) = self.action(layer, button) else {
                continue;
            };
            if action == PadAction::Jump && pressed(button) {
                frame.jump_pressed = true;
            }
            if action.is_held() {
                if held(now, button) {
                    match action {
                        PadAction::Fire => frame.fire = true,
                        PadAction::FireGroup1 => frame.groups[0] = true,
                        PadAction::FireGroup2 => frame.groups[1] = true,
                        PadAction::FireGroup3 => frame.groups[2] = true,
                        PadAction::FireGroup4 => frame.groups[3] = true,
                        PadAction::FireGroup5 => frame.groups[4] = true,
                        PadAction::FireCurrentGroup => frame.fire_current_group = true,
                        PadAction::Jump => frame.jump = true,
                        _ => {}
                    }
                }
            } else if pressed(button) {
                frame.pressed.push(action);
            }
        }

        if frame.jump {
            // **While the jets are held, the movement stick picks one of the
            // four jets**, its strongest direction, and the legs' turn is
            // zero: the recovered physics reads the directional jets only
            // while the turn command is exactly zero.
            let [x, y] = movement;
            if x.hypot(y) > STICK_STEP {
                if x.abs() > y.abs() {
                    frame.jet_right = x > 0.0;
                    frame.jet_left = x < 0.0;
                } else {
                    frame.jet_forward = y > 0.0;
                    frame.jet_back = y < 0.0;
                }
            }
        } else {
            // Right on the stick is a right turn, which is negative.
            frame.turn = -movement[0];
            match settings.throttle {
                ThrottleModel::Lever => {
                    frame.throttle_rate = movement[1] * THROTTLE_FULL_SCALES_PER_SECOND;
                }
                ThrottleModel::Spring => frame.throttle_level = Some(movement[1].max(0.0)),
            }
        }
        // Right on the stick turns the torso right, a negative pan.
        frame.pan_rate = -aim[0] * AIM_PAN_DEGREES_PER_SECOND * settings.pan_sensitivity;
        let tilt = aim[1] * AIM_TILT_DEGREES_PER_SECOND * settings.tilt_sensitivity;
        frame.tilt_rate = if settings.invert_aim_y { -tilt } else { tilt };
        frame
    }
}

#[path = "menu_nav.rs"]
mod navigation;
pub use navigation::MenuNav;

/// Held-direction repeat for menus: a step on the press, then after a pause
/// a step at a steady rate for as long as it is held.
#[derive(Debug, Clone, Copy, Default)]
pub struct MenuRepeat {
    /// The direction held, how long it has been held, and when it next steps.
    held: Option<(MenuNav, f32, f32)>,
    /// A held on a control that repeats, how long, and when it next
    /// presses ([`Self::repeat_accept`]).
    accept: Option<(f32, f32)>,
    repeat_accept: bool,
}

const MENU_REPEAT_DELAY: f32 = 0.4;
const MENU_REPEAT_EVERY: f32 = 0.12;

/// The buttons a menu over the flight takes while it is open — the D-pad,
/// A, B and Menu — so the sticks and triggers still fly the Mech.
pub const FLIGHT_MENU_BUTTONS: [PadButton; 7] = [
    PadButton::DPadUp,
    PadButton::DPadDown,
    PadButton::DPadLeft,
    PadButton::DPadRight,
    PadButton::South,
    PadButton::East,
    PadButton::Menu,
];

/// `state` with `buttons` let go.
#[must_use]
pub fn without(state: &PadState, buttons: &[PadButton]) -> PadState {
    let mut state = state.clone();
    for button in buttons {
        state.buttons[button.index()] = false;
    }
    state
}

/// `state` with every control at rest: what a pad reads as while the window
/// is not the one in front, so that a pad in use elsewhere flies nothing and
/// takes nothing here.
#[must_use]
pub fn at_rest(state: &PadState) -> PadState {
    PadState {
        buttons: [false; BUTTON_COUNT],
        left: [0.0; 2],
        right: [0.0; 2],
        triggers: [0.0; 2],
        ..state.clone()
    }
}

/// **What is held when the pad changes hands is let go until it is
/// released.** A layer reads its presses as edges against its own last
/// frame, and the held controls are levels, so a button that closed a menu
/// was still down on the next layer's first frame: A on Resume fired the
/// jets, A on Load took the first button of the screen it loaded. Each
/// boundary swallows here and the layer after it sees the button only once
/// it has been let go and pressed again.
///
/// The sticks pass through: a throttle or an aim held across a menu is meant.
#[derive(Debug, Clone, Default)]
pub struct HandoverLatch {
    swallowed: [bool; BUTTON_COUNT],
    whole_next_frame: bool,
}

impl HandoverLatch {
    /// A latch that swallows whatever the first frame it sees has held: for a
    /// layer that starts before it has read the pad, and for a window that
    /// has just come back to the front.
    #[must_use]
    pub fn swallowing_first_frame() -> Self {
        Self {
            swallowed: [false; BUTTON_COUNT],
            whole_next_frame: true,
        }
    }

    /// Swallow everything held in the next frame seen.
    pub fn swallow_next_frame(&mut self) {
        self.whole_next_frame = true;
    }

    /// Swallow those of `buttons` that `state` has held.
    pub fn swallow(&mut self, state: &PadState, buttons: &[PadButton]) {
        for button in buttons {
            if state.held(*button) {
                self.swallowed[button.index()] = true;
            }
        }
    }

    /// `state` as the layer should see it: a swallowed button reads as let
    /// go until the pad itself reports it so, and is then the player's again.
    #[must_use]
    pub fn filter(&mut self, state: &PadState) -> PadState {
        if std::mem::take(&mut self.whole_next_frame) {
            self.swallow(state, &PadButton::ALL);
        }
        let mut seen = state.clone();
        for button in PadButton::ALL {
            let index = button.index();
            if !self.swallowed[index] {
                continue;
            }
            if state.held(button) {
                seen.buttons[index] = false;
                match button {
                    PadButton::LeftTrigger => seen.triggers[0] = 0.0,
                    PadButton::RightTrigger => seen.triggers[1] = 0.0,
                    _ => {}
                }
            } else {
                self.swallowed[index] = false;
            }
        }
        seen
    }
}

fn direction(state: &PadState, stick: bool) -> Option<MenuNav> {
    let [x, y] = if stick { state.left } else { [0.0, 0.0] };
    if state.held(PadButton::DPadUp) || y > STICK_STEP {
        Some(MenuNav::Up)
    } else if state.held(PadButton::DPadDown) || y < -STICK_STEP {
        Some(MenuNav::Down)
    } else if state.held(PadButton::DPadLeft) || x < -STICK_STEP {
        Some(MenuNav::Left)
    } else if state.held(PadButton::DPadRight) || x > STICK_STEP {
        Some(MenuNav::Right)
    } else {
        None
    }
}

impl MenuRepeat {
    /// **Whether A held repeats** this frame, as a held direction does:
    /// on a ringed value's `−` or `+` (`ui::pad_value`; the controller's
    /// traps), where one press is one point. Off, A presses once, as it
    /// does everywhere else (BUY, a save's LOAD).
    pub fn repeat_accept(&mut self, on: bool) {
        self.repeat_accept = on;
    }

    /// The pad's menu steps this frame alone (the tests'; the shell and the
    /// mission menu take the devices' with them, [`Self::steps_with`]).
    #[cfg(test)]
    pub fn steps(&mut self, now: &PadState, before: &PadState, seconds: f32) -> Vec<MenuNav> {
        self.steps_from(now, before, seconds, true, &MenuInput::default())
    }

    /// **The menu steps this frame**, the pad's and the flight devices'
    /// together (ADR 0110, phase 5). The D-pad and the left stick move; the
    /// face buttons and Menu are fixed, as consoles fix them. One repeat for
    /// both, so the direction held is the pad's or else a device's hat, and
    /// a press on both the same frame is one step.
    pub fn steps_with(
        &mut self,
        now: &PadState,
        before: &PadState,
        seconds: f32,
        devices: &MenuInput,
    ) -> Vec<MenuNav> {
        self.steps_from(now, before, seconds, true, devices)
    }

    /// The steps of a menu over the flight: the D-pad alone moves, because
    /// the left stick is still walking the Mech.
    pub fn dpad_steps(&mut self, now: &PadState, before: &PadState, seconds: f32) -> Vec<MenuNav> {
        self.steps_from(now, before, seconds, false, &MenuInput::default())
    }

    fn steps_from(
        &mut self,
        now: &PadState,
        before: &PadState,
        seconds: f32,
        stick: bool,
        devices: &MenuInput,
    ) -> Vec<MenuNav> {
        let mut steps = Vec::new();
        let pad = now.connected;
        let held = pad
            .then(|| direction(now, stick))
            .flatten()
            .or(devices.held);
        match (held, self.held) {
            (Some(held), Some((was, elapsed, mut next))) if held == was => {
                let elapsed = elapsed + seconds;
                while elapsed >= next {
                    steps.push(held);
                    next += MENU_REPEAT_EVERY;
                }
                self.held = Some((held, elapsed, next));
            }
            (Some(held), _) => {
                steps.push(held);
                self.held = Some((held, 0.0, MENU_REPEAT_DELAY));
            }
            (None, _) => self.held = None,
        }
        for (button, step, device) in [
            (PadButton::South, MenuNav::Accept, devices.accept),
            (PadButton::East, MenuNav::Back, devices.back),
            (PadButton::Menu, MenuNav::Menu, false),
        ] {
            if (pad && now.pressed(before, button)) || device {
                steps.push(step);
            }
        }
        // A held, where it repeats: the same pause and rate as a direction.
        if pad && self.repeat_accept && now.held(PadButton::South) {
            match self.accept {
                Some((elapsed, mut next)) => {
                    let elapsed = elapsed + seconds;
                    while elapsed >= next {
                        steps.push(MenuNav::Accept);
                        next += MENU_REPEAT_EVERY;
                    }
                    self.accept = Some((elapsed, next));
                }
                None => self.accept = Some((0.0, MENU_REPEAT_DELAY)),
            }
        } else {
            self.accept = None;
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The button pictures' setting is saved with the other pad settings**
    /// (ADR 0303), and a file from before it reads Automatic.
    #[test]
    fn the_button_pictures_setting_is_saved_and_an_older_file_reads_automatic() {
        let mut controls = Controls::default();
        controls.settings.button_pictures = ButtonPictures::PlayStation;
        let text = serde_json::to_string(&controls.to_file()).unwrap();
        assert!(
            text.contains("\"button_pictures\":\"PlayStation\""),
            "saved: {text}"
        );
        let back = Controls::from_file(serde_json::from_str(&text).unwrap());
        assert_eq!(back.settings.button_pictures, ButtonPictures::PlayStation);
        let older = text.replace(",\"button_pictures\":\"PlayStation\"", "");
        assert!(!older.contains("button_pictures"));
        let back = Controls::from_file(serde_json::from_str(&older).unwrap());
        assert_eq!(back.settings.button_pictures, ButtonPictures::Automatic);
        assert_eq!(
            Controls::default().settings.button_pictures,
            ButtonPictures::Automatic
        );
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn an_older_or_wild_controls_file_reads_as_the_layout_says() {
        // a_pause_binding_reads_as_the_mission_menu
        // **A file that bound the pause action binds the mission menu** (the
        // pause went, 2026-10-01: the menu pauses): it still reads, and the
        // rest of its bindings with it.
        {
            let text = serde_json::to_string(&Controls::default().to_file())
                .unwrap()
                .replacen("\"MissionMenu\"", "\"Pause\"", 1);
            assert!(
                text.contains("\"Pause\""),
                "a_pause_binding_reads_as_the_mission_menu"
            );
            let back = Controls::from_file(serde_json::from_str(&text).unwrap());
            assert_eq!(
                back,
                Controls::default(),
                "a_pause_binding_reads_as_the_mission_menu"
            );
        }
        // the_file_round_trips_and_a_bad_setting_is_clamped
        {
            let mut controls = Controls::default();
            controls.bind(Layer::First, PadButton::North, PadAction::Power);
            controls.bind(Layer::Second, PadButton::South, PadAction::RadarZoomIn);
            controls.settings.invert_aim_y = true;
            controls.head.opentrack = true;
            controls.head.address = "127.0.0.1:5000".to_owned();
            let text = serde_json::to_string(&controls.to_file()).unwrap();
            assert!(
                text.contains(r#""head_tracking":{"opentrack":true"#),
                "the_file_round_trips_and_a_bad_setting_is_clamped: {text}"
            );
            let back = Controls::from_file(serde_json::from_str(&text).unwrap());
            assert_eq!(
                back, controls,
                "the_file_round_trips_and_a_bad_setting_is_clamped"
            );

            let wild: ControlsFile = serde_json::from_str(
                r#"{"layout": 2, "settings": {"pan_sensitivity": 40.0, "trigger_threshold": 0.0}}"#,
            )
            .unwrap();
            let clamped = Controls::from_file(wild);
            assert_eq!(
                clamped.settings.pan_sensitivity, 3.0,
                "the_file_round_trips_and_a_bad_setting_is_clamped"
            );
            assert_eq!(
                clamped.settings.trigger_threshold, 0.05,
                "the_file_round_trips_and_a_bad_setting_is_clamped"
            );
            assert_eq!(
                clamped.head,
                crate::head_look::HeadTracking::default(),
                "the_file_round_trips_and_a_bad_setting_is_clamped: a file without head tracking reads it off"
            );
            assert_eq!(
                clamped.settings.left_dead_zone, 0.15,
                "the_file_round_trips_and_a_bad_setting_is_clamped: a missing setting is the default"
            );
            assert!(
                clamped
                    .buttons
                    .iter()
                    .chain(&clamped.second)
                    .all(Option::is_none),
                "the_file_round_trips_and_a_bad_setting_is_clamped: an empty map binds nothing"
            );
        }
        // the_first_pass_figures_are_read_into_both_of_theirs_and_not_written
        {
            let old: ControlsFile = serde_json::from_str(
                r#"{"layout": 2, "settings": {"aim_sensitivity": 2.0, "dead_zone": 0.3}}"#,
            )
            .unwrap();
            let controls = Controls::from_file(old);
            let settings = controls.settings;
            assert_eq!(
                (settings.pan_sensitivity, settings.tilt_sensitivity),
                (2.0, 2.0),
                "the_first_pass_figures_are_read_into_both_of_theirs_and_not_written"
            );
            assert_eq!(
                (settings.left_dead_zone, settings.right_dead_zone),
                (0.3, 0.3),
                "the_first_pass_figures_are_read_into_both_of_theirs_and_not_written"
            );
            let text = serde_json::to_string(&controls.to_file()).unwrap();
            assert!(
                !text.contains("aim_sensitivity") && !text.contains("\"dead_zone"),
                "the_first_pass_figures_are_read_into_both_of_theirs_and_not_written"
            );
        }
        // a_file_from_the_first_layout_takes_the_new_buttons_and_keeps_its_settings
        {
            let old: ControlsFile = serde_json::from_str(
                r#"{"buttons": {"RightTrigger": "Fire"}, "settings": {"invert_aim_y": true}}"#,
            )
            .unwrap();
            let controls = Controls::from_file(old);
            assert!(
                controls.settings.invert_aim_y,
                "a_file_from_the_first_layout_takes_the_new_buttons_and_keeps_its_settings"
            );
            assert_eq!(
                controls.buttons,
                Controls::default().buttons,
                "a_file_from_the_first_layout_takes_the_new_buttons_and_keeps_its_settings"
            );
            assert_eq!(
                controls.second,
                Controls::default().second,
                "a_file_from_the_first_layout_takes_the_new_buttons_and_keeps_its_settings"
            );
        }
        // a_layout_2_file_takes_the_new_targeting_and_group_fire
        // **A layout-2 file takes layout 3's moves where it still held the
        // defaults**: target at the reticle on X, target nearest on View + A,
        // group fire on View + D-pad right.
        {
            let controls = Controls::from_file(layout_2_file(PadAction::TargetNearest));
            assert_eq!(
                controls.buttons,
                Controls::default().buttons,
                "a_layout_2_file_takes_the_new_targeting_and_group_fire"
            );
            assert_eq!(
                controls.second,
                Controls::default().second,
                "a_layout_2_file_takes_the_new_targeting_and_group_fire"
            );
            assert_eq!(
                controls.binding_for(PadAction::RadarMode),
                None,
                "a_layout_2_file_takes_the_new_targeting_and_group_fire"
            );
        }
        // a_layout_2_file_keeps_the_players_own_binding
        // **And a button the player bound himself keeps what he gave it**: X
        // bound to pause stays pause, and target at the reticle stays on
        // View + A.
        {
            let controls = Controls::from_file(layout_2_file(PadAction::Power));
            assert_eq!(
                controls.action(Layer::First, PadButton::West),
                Some(PadAction::Power),
                "a_layout_2_file_keeps_the_players_own_binding"
            );
            assert_eq!(
                controls.action(Layer::Second, PadButton::South),
                Some(PadAction::TargetAtReticle),
                "a_layout_2_file_keeps_the_players_own_binding"
            );
            assert_eq!(
                controls.action(Layer::Second, PadButton::DPadRight),
                Some(PadAction::ToggleGroupFire),
                "a_layout_2_file_keeps_the_players_own_binding: the D-pad was still the default, so it moves"
            );
        }
    }

    fn a_stick() -> (KnownDevice, Vec<crate::devices::bindings::Binding>) {
        use crate::devices::bindings::{Action, AxisTarget, Binding, Control, Mode};
        let device = KnownDevice {
            identity: "path:\\\\?\\HID#VID_046D&PID_C215#7&1".to_owned(),
            name: "Logitech Extreme 3D".to_owned(),
            kind: "stick".to_owned(),
            profile: Some("classic_sidewinder".to_owned()),
        };
        let mut lever = Binding::new(
            &device.identity,
            Control::Axis(3),
            Action::Axis(AxisTarget::Throttle),
        );
        lever.mode = Mode::Absolute;
        lever.shape.invert = true;
        lever.shape.reverse_below = Some(0.15);
        let fire = Binding::new(
            &device.identity,
            Control::Button(0),
            Action::Pad(PadAction::Fire),
        );
        (device, vec![lever, fire])
    }

    /// **Version 2** (ADR 0110, phase 2): the pad is the device list's
    /// first entry with its layout, buttons and settings, the sticks follow
    /// it, and their bindings sit beside the list; all of it reads back.
    #[test]
    fn a_version_2_file_holds_the_pad_as_a_device_and_the_bindings_beside_it() {
        let mut controls = Controls::default();
        controls.settings.invert_aim_y = true;
        controls.bind(Layer::First, PadButton::North, PadAction::Power);
        let (stick, bindings) = a_stick();
        controls.devices.push(stick);
        controls.bindings = bindings;
        let text = serde_json::to_string_pretty(&controls.to_file()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 2);
        assert!(
            value.get("settings").is_none() && value.get("buttons").is_none(),
            "{text}"
        );
        assert_eq!(value["devices"][0]["identity"], "pad");
        assert_eq!(value["devices"][0]["kind"], "gamepad");
        assert_eq!(value["devices"][0]["pad"]["settings"]["invert_aim_y"], true);
        assert_eq!(value["devices"][0]["pad"]["buttons"]["North"], "Power");
        assert_eq!(value["devices"][1]["profile"], "classic_sidewinder");
        assert!(value["devices"][1].get("pad").is_none());
        assert_eq!(value["bindings"][0]["control"], "axis 3");
        assert_eq!(value["bindings"][0]["reverse_below"], 0.15);
        assert!(
            value["bindings"][1].get("dead_zone").is_none(),
            "a button has no shaping"
        );
        let back = Controls::from_file(serde_json::from_str(&text).unwrap());
        assert_eq!(back, controls);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "mercs-controls-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    const PHASE_1_BINDINGS: &str = r#"{ "version": 1, "bindings": [
        { "device": "path:stick", "control": "axis 0", "action": "legs_turn" },
        { "device": "path:stick", "control": "button 0", "action": "Fire" } ] }"#;

    /// **An older file still reads** (version 1, its pad at the top), and
    /// the phase-1 `device_bindings.json` beside it is folded in; saved, it
    /// is version 2 and reads back the same without the old file's help.
    #[test]
    fn a_version_1_file_still_reads_and_folds_in_the_phase_1_bindings() {
        let directory = scratch("v1");
        let path = directory.join("controls.json");
        std::fs::write(
            &path,
            r#"{"layout": 3, "buttons": {"North": "Power"}, "settings": {"invert_aim_y": true}}"#,
        )
        .unwrap();
        std::fs::write(directory.join("device_bindings.json"), PHASE_1_BINDINGS).unwrap();
        let controls = Controls::load_from(&path);
        assert!(controls.settings.invert_aim_y, "the pad's settings kept");
        assert_eq!(
            controls.action(Layer::First, PadButton::North),
            Some(PadAction::Power)
        );
        assert_eq!(controls.bindings.len(), 2, "folded in");
        controls.save_to(&path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("\"version\": 2"), "{saved}");
        std::fs::remove_file(directory.join("device_bindings.json")).unwrap();
        assert_eq!(Controls::load_from(&path), controls);

        // No controls file at all: the defaults, with the old file's bindings.
        let fresh = scratch("none");
        std::fs::write(fresh.join("device_bindings.json"), PHASE_1_BINDINGS).unwrap();
        let controls = Controls::load_from(&fresh.join("controls.json"));
        assert_eq!(controls.buttons, Controls::default().buttons);
        assert_eq!(controls.bindings.len(), 2);
        // A version-2 file does not take it again.
        let mut emptied = controls.clone();
        emptied.bindings.clear();
        emptied.save_to(&fresh.join("controls.json")).unwrap();
        assert!(
            Controls::load_from(&fresh.join("controls.json"))
                .bindings
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&directory);
        let _ = std::fs::remove_dir_all(&fresh);
    }

    /// A file that does not read is kept beside the one the next save
    /// writes, and a save leaves nothing half-written behind.
    #[test]
    fn an_unreadable_file_is_set_aside_before_a_save_can_replace_it() {
        let directory = std::env::temp_dir().join(format!(
            "mercs-controls-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("controls.json");
        std::fs::write(
            &path,
            "{ \"layout\": 2, \"buttons\": { \"South\": \"NotAnAct",
        )
        .unwrap();

        assert_eq!(Controls::load_from(&path), Controls::default());
        let aside = directory.join("controls.unreadable.json");
        assert!(
            std::fs::read_to_string(&aside)
                .unwrap()
                .contains("NotAnAct")
        );

        Controls::default().save_to(&path).unwrap();
        assert_eq!(Controls::load_from(&path), Controls::default());
        let left: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("pending"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_handover_swallows_what_it_names_and_leaves_the_rest() {
        // a_button_held_across_a_handover_is_swallowed_until_released
        // A button held across a handover is not the next layer's until it has
        // been let go; one pressed afterwards is, and the sticks pass through.
        {
            let mut held = PadState::default();
            held.buttons[PadButton::South.index()] = true;
            held.triggers[1] = 1.0;
            held.left = [0.0, 1.0];

            let mut latch = HandoverLatch::default();
            assert!(
                latch.filter(&held).held(PadButton::South),
                "a_button_held_across_a_handover_is_swallowed_until_released: idle, it passes"
            );

            latch.swallow_next_frame();
            let seen = latch.filter(&held);
            assert!(
                !seen.held(PadButton::South),
                "a_button_held_across_a_handover_is_swallowed_until_released"
            );
            assert!(
                !seen.held(PadButton::RightTrigger),
                "a_button_held_across_a_handover_is_swallowed_until_released: an analogue trigger too"
            );
            assert_eq!(
                seen.left,
                [0.0, 1.0],
                "a_button_held_across_a_handover_is_swallowed_until_released: the throttle is meant"
            );

            // A button pressed after the handover is the player's.
            let mut both = held.clone();
            both.buttons[PadButton::East.index()] = true;
            let seen = latch.filter(&both);
            assert!(
                seen.held(PadButton::East) && !seen.held(PadButton::South),
                "a_button_held_across_a_handover_is_swallowed_until_released"
            );

            // Let go, then pressed again.
            assert!(
                !latch.filter(&PadState::default()).held(PadButton::South),
                "a_button_held_across_a_handover_is_swallowed_until_released"
            );
            assert!(
                latch.filter(&held).held(PadButton::South),
                "a_button_held_across_a_handover_is_swallowed_until_released"
            );
        }
        // a_named_swallow_leaves_the_other_buttons_alone
        {
            let mut held = PadState::default();
            held.buttons[PadButton::South.index()] = true;
            held.buttons[PadButton::RightBumper.index()] = true;
            let mut latch = HandoverLatch::default();
            latch.swallow(&held, &[PadButton::South]);
            let seen = latch.filter(&held);
            assert!(
                !seen.held(PadButton::South),
                "a_named_swallow_leaves_the_other_buttons_alone"
            );
            assert!(
                seen.held(PadButton::RightBumper),
                "a_named_swallow_leaves_the_other_buttons_alone"
            );
            assert_eq!(
                at_rest(&held).buttons,
                [false; BUTTON_COUNT],
                "a_named_swallow_leaves_the_other_buttons_alone"
            );
        }
    }

    impl Controls {
        /// One frame with no modifier held before it.
        fn frame_now(&self, now: &PadState, before: &PadState) -> PadFrame {
            self.frame(now, before, &mut ModifierHold::default(), 0.016)
        }
    }

    fn connected() -> PadState {
        PadState {
            connected: true,
            ..PadState::default()
        }
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_layout_binds_each_action_once_and_a_bind_moves_it() {
        // the_default_layout_binds_each_button_once_and_each_action_once
        {
            let controls = Controls::default();
            let mut seen = std::collections::HashSet::new();
            for (button, action) in DEFAULT_LAYOUT {
                assert!(
                    seen.insert(action),
                    "the_default_layout_binds_each_button_once_and_each_action_once: {action:?} is bound twice"
                );
                assert_eq!(
                    controls.action(Layer::First, button),
                    Some(action),
                    "the_default_layout_binds_each_button_once_and_each_action_once"
                );
            }
            for (button, action) in DEFAULT_SECOND_LAYER {
                assert!(
                    seen.insert(action),
                    "the_default_layout_binds_each_button_once_and_each_action_once: {action:?} is bound twice"
                );
                assert_ne!(
                    button, MODIFIER,
                    "the_default_layout_binds_each_button_once_and_each_action_once"
                );
                assert_eq!(
                    controls.action(Layer::Second, button),
                    Some(action),
                    "the_default_layout_binds_each_button_once_and_each_action_once"
                );
            }
            assert_eq!(
                controls.buttons.iter().flatten().count(),
                BUTTON_COUNT,
                "the_default_layout_binds_each_button_once_and_each_action_once"
            );
            assert_eq!(
                controls.second.iter().flatten().count(),
                BUTTON_COUNT - 1,
                "the_default_layout_binds_each_button_once_and_each_action_once"
            );
            assert!(
                !controls.buttons[MODIFIER.index()].unwrap().is_held(),
                "the_default_layout_binds_each_button_once_and_each_action_once: the modifier's own action is a tap"
            );
        }
        // the_page_lists_each_action_once_under_its_own_label
        {
            let actions: std::collections::HashSet<_> = PadAction::ALL.into_iter().collect();
            assert_eq!(
                actions.len(),
                PadAction::ALL.len(),
                "the_page_lists_each_action_once_under_its_own_label"
            );
            let labels: std::collections::HashSet<_> =
                PadAction::ALL.into_iter().map(PadAction::label).collect();
            assert_eq!(
                labels.len(),
                PadAction::ALL.len(),
                "the_page_lists_each_action_once_under_its_own_label"
            );
        }
        // binding_moves_an_action_and_frees_the_button_it_displaced
        {
            let mut controls = Controls::default();
            assert!(
                controls.bind(Layer::First, PadButton::West, PadAction::Fire),
                "binding_moves_an_action_and_frees_the_button_it_displaced"
            );
            assert_eq!(
                controls.binding_for(PadAction::Fire),
                Some((Layer::First, PadButton::West)),
                "binding_moves_an_action_and_frees_the_button_it_displaced"
            );
            assert_eq!(
                controls.action(Layer::Second, PadButton::LeftBumper),
                None,
                "binding_moves_an_action_and_frees_the_button_it_displaced: it left the second layer"
            );
            assert_eq!(
                controls.binding_for(PadAction::TargetAtReticle),
                None,
                "binding_moves_an_action_and_frees_the_button_it_displaced"
            );
            assert!(
                controls.bind(Layer::Second, PadButton::West, PadAction::Power),
                "binding_moves_an_action_and_frees_the_button_it_displaced"
            );
            assert_eq!(
                controls.binding_for(PadAction::Inspect),
                None,
                "binding_moves_an_action_and_frees_the_button_it_displaced: the second layer's own slot was displaced, not the first's"
            );
            assert_eq!(
                controls.action(Layer::First, PadButton::West),
                Some(PadAction::Fire),
                "binding_moves_an_action_and_frees_the_button_it_displaced"
            );
        }
        // the_modifier_takes_no_second_action_and_no_held_one
        {
            let mut controls = Controls::default();
            assert!(
                !controls.bind(Layer::Second, MODIFIER, PadAction::Power),
                "the_modifier_takes_no_second_action_and_no_held_one"
            );
            assert!(
                !controls.bind(Layer::First, MODIFIER, PadAction::Jump),
                "the_modifier_takes_no_second_action_and_no_held_one"
            );
            assert_eq!(
                controls,
                Controls::default(),
                "the_modifier_takes_no_second_action_and_no_held_one: a refusal changes nothing"
            );
            assert!(
                controls.bind(Layer::First, MODIFIER, PadAction::Power),
                "the_modifier_takes_no_second_action_and_no_held_one"
            );
        }
    }

    #[test]
    fn the_trigger_threshold_and_each_sticks_dead_zone_are_the_players() {
        let mut controls = Controls::default();
        controls.settings.trigger_threshold = 0.8;
        controls.settings.right_dead_zone = 0.4;
        controls.settings.tilt_sensitivity = 0.5;
        let mut now = connected();
        now.triggers[1] = 0.6;
        now.left = [0.3, 0.0];
        now.right = [0.0, 1.0];
        let frame = controls.frame_now(&now, &connected());
        assert!(!frame.groups[0], "0.6 is short of 0.8");
        assert!(frame.turn < 0.0, "the left stick's own dead zone is 0.15");
        assert!((frame.tilt_rate - AIM_TILT_DEGREES_PER_SECOND * 0.5).abs() < 1e-3);
        now.triggers[1] = 0.9;
        assert!(controls.frame_now(&now, &connected()).groups[0]);
        now.right = [0.35, 0.0];
        assert_eq!(controls.frame_now(&now, &connected()).pan_rate, 0.0);
    }

    /// Layout 2's defaults as a file wrote them, before layout 3's moves.
    fn layout_2_file(west: PadAction) -> ControlsFile {
        let mut controls = Controls::default();
        controls.buttons[PadButton::West.index()] = Some(west);
        controls.second[PadButton::South.index()] = Some(PadAction::TargetAtReticle);
        controls.second[PadButton::DPadRight.index()] = Some(PadAction::RadarMode);
        let mut file = controls.to_file();
        file.devices[0].pad.as_mut().unwrap().layout = 2;
        file
    }

    #[test]
    fn holding_the_modifier_gives_the_second_layer() {
        let controls = Controls::default();
        let mut hold = ModifierHold::default();
        let idle = connected();
        let mut view = connected();
        view.buttons[MODIFIER.index()] = true;
        let frame = controls.frame(&view, &idle, &mut hold, 0.016);
        assert_eq!(frame.layer, Layer::Second);
        assert!(
            frame.pressed.is_empty(),
            "the modifier's press is not its tap"
        );

        let mut both = view.clone();
        both.buttons[PadButton::North.index()] = true;
        both.triggers[0] = 1.0;
        let frame = controls.frame(&both, &view, &mut hold, 0.016);
        assert_eq!(frame.pressed, vec![PadAction::ShutdownOverride]);
        assert!(frame.groups[4] && !frame.groups[1], "LT is group 5 now");

        // Let go of everything: the tap was spent on Y.
        let frame = controls.frame(&idle, &both, &mut hold, 0.016);
        assert!(frame.pressed.is_empty());
        assert_eq!(frame.layer, Layer::First);
    }

    #[test]
    fn a_tap_of_the_modifier_alone_is_its_own_action_on_the_release() {
        let controls = Controls::default();
        let idle = connected();
        let mut view = connected();
        view.buttons[MODIFIER.index()] = true;

        let mut hold = ModifierHold::default();
        let _ = controls.frame(&view, &idle, &mut hold, 0.016);
        let _ = controls.frame(&view, &view, &mut hold, 0.1);
        let frame = controls.frame(&idle, &view, &mut hold, 0.016);
        assert_eq!(frame.pressed, vec![PadAction::Autopilot]);

        // Held past the tap and let go: nothing.
        let mut hold = ModifierHold::default();
        let _ = controls.frame(&view, &idle, &mut hold, 0.016);
        let _ = controls.frame(&view, &view, &mut hold, TAP_SECONDS);
        let frame = controls.frame(&idle, &view, &mut hold, 0.016);
        assert!(frame.pressed.is_empty());
    }

    #[test]
    fn the_dead_zone_is_radial_and_rescaled() {
        assert_eq!(radial([0.1, 0.1], 0.15), [0.0, 0.0]);
        let [x, y] = radial([1.0, 0.0], 0.15);
        assert!((x - 1.0).abs() < 1e-6 && y == 0.0);
        let [x, _] = radial([0.575, 0.0], 0.15);
        assert!(
            (x - 0.5).abs() < 1e-6,
            "halfway past the dead zone is half: {x}"
        );
        assert_eq!(radial([f32::NAN, 0.0], 0.15), [0.0, 0.0]);
    }

    #[test]
    fn the_sticks_drive_the_legs_the_lever_and_the_aim() {
        let controls = Controls::default();
        let mut now = connected();
        now.left = [1.0, 1.0];
        now.right = [-1.0, 0.0];
        let frame = controls.frame_now(&now, &connected());
        assert!(frame.turn < 0.0, "right on the stick turns right");
        assert!(frame.throttle_rate > 0.0, "up on the stick opens the lever");
        assert!(frame.pan_rate > 0.0, "left on the aim stick pans left");
        assert_eq!(frame.tilt_rate, 0.0);
        assert!((frame.pan_rate - AIM_PAN_DEGREES_PER_SECOND).abs() < 1e-3);
    }

    #[test]
    fn holding_the_jets_turns_the_movement_stick_into_the_jet_selector() {
        let controls = Controls::default();
        let mut now = connected();
        now.buttons[PadButton::South.index()] = true;
        now.left = [0.9, 0.2];
        let frame = controls.frame_now(&now, &connected());
        assert!(frame.jump && frame.jump_pressed && frame.jet_right);
        assert!(!frame.jet_left && !frame.jet_forward && !frame.jet_back);
        assert_eq!(
            frame.turn, 0.0,
            "the directional jets need the turn at exactly zero"
        );
        assert_eq!(frame.throttle_rate, 0.0);
    }

    #[test]
    fn a_press_action_fires_once_and_a_held_one_for_as_long_as_it_is_held() {
        let controls = Controls::default();
        let before = connected();
        let mut now = connected();
        now.buttons[PadButton::West.index()] = true;
        now.triggers[1] = 1.0;
        let frame = controls.frame_now(&now, &before);
        assert_eq!(frame.pressed, vec![PadAction::TargetAtReticle]);
        assert!(frame.groups[0]);
        let again = controls.frame_now(&now, &now);
        assert!(again.pressed.is_empty());
        assert!(again.groups[0]);
    }

    #[test]
    fn the_spring_model_follows_the_stick_and_swapping_moves_the_sticks() {
        let mut controls = Controls::default();
        controls.settings.throttle = ThrottleModel::Spring;
        controls.settings.swap_sticks = true;
        let mut now = connected();
        now.right = [0.0, 1.0];
        let frame = controls.frame_now(&now, &connected());
        assert_eq!(frame.throttle_level, Some(1.0));
        assert_eq!(
            frame.tilt_rate, 0.0,
            "the left stick aims now, and it is centred"
        );
    }

    #[test]
    fn a_disconnected_pad_asks_for_nothing() {
        let controls = Controls::default();
        let now = PadState {
            left: [1.0, 1.0],
            ..PadState::default()
        };
        assert_eq!(controls.frame_now(&now, &now), PadFrame::default());
    }

    #[test]
    fn a_held_menu_direction_steps_then_repeats() {
        let mut repeat = MenuRepeat::default();
        let idle = connected();
        let mut down = connected();
        down.buttons[PadButton::DPadDown.index()] = true;
        assert_eq!(repeat.steps(&down, &idle, 0.016), vec![MenuNav::Down]);
        // Held under the delay: nothing more.
        assert!(repeat.steps(&down, &down, 0.3).is_empty());
        // Past it: steps at the repeat rate.
        let steps = repeat.steps(&down, &down, 0.35);
        assert!(!steps.is_empty() && steps.iter().all(|step| *step == MenuNav::Down));
        // Released and pressed again: one step at once.
        assert!(repeat.steps(&idle, &down, 0.016).is_empty());
        assert_eq!(repeat.steps(&down, &idle, 0.016), vec![MenuNav::Down]);
    }

    #[test]
    fn a_menu_over_the_flight_leaves_the_sticks_to_the_mech() {
        let mut repeat = MenuRepeat::default();
        let idle = connected();
        let mut now = connected();
        now.left = [0.0, 1.0];
        assert!(repeat.dpad_steps(&now, &idle, 0.016).is_empty());
        now.buttons[PadButton::DPadDown.index()] = true;
        assert_eq!(repeat.dpad_steps(&now, &idle, 0.016), vec![MenuNav::Down]);

        // What the menu holds is let go for the flight; the rest is not.
        now.buttons[PadButton::South.index()] = true;
        now.triggers[1] = 1.0;
        let flying = without(&now, &FLIGHT_MENU_BUTTONS);
        let frame = Controls::default().frame_now(&flying, &without(&idle, &FLIGHT_MENU_BUTTONS));
        assert!(!frame.jump, "A is the menu's, not the jets'");
        assert!(frame.groups[0] && frame.throttle_rate > 0.0);
    }

    #[test]
    fn the_menu_buttons_are_fixed() {
        let mut repeat = MenuRepeat::default();
        let idle = connected();
        let mut now = connected();
        now.buttons[PadButton::South.index()] = true;
        now.buttons[PadButton::Menu.index()] = true;
        assert_eq!(
            repeat.steps(&now, &idle, 0.016),
            vec![MenuNav::Accept, MenuNav::Menu]
        );
    }
}
