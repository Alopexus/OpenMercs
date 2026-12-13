//! **The default profiles** (PLAN_FLIGHT_DEVICES, *Default layouts* and *The
//! census of the original's joystick maps*; ADR 0110, phase 2): a profile
//! is a list of bindings with the device left to be filled from the device
//! it is applied to.
//!
//! **The Classic profiles are the original's four joystick presets**, the
//! shell's `GIDDIWIN\fltstick.cpc`, `sidewind.cpc`, `TMASTER.CPC` and
//! `JOYSTICK.CPC`, which its "Default Config" loaded for the kind of stick
//! it saw ([`Profile::for_device`]), their signs carried into this record's
//! and their shaping the original's with one change the owner chose
//! (2026-11-08, "Yes, adjustable in settings"):
//!
//! - **The original's dead zone**: 1/16 of an axis's span about its centre,
//!   which is 1/8 of the way from the centre to an end (`dead_zone`
//!   0.125 here), and 1/8 of the span on the rudder (0.25) (`mercsw.dll`
//!   `0x1002D13F`, read 2026-11-08). **But a full deflection
//!   reaches the full range**: the original subtracted the dead zone without
//!   widening the rest, so a stick held over gave 7/8 of the action (3/4 on
//!   the rudder); here the band past the dead zone is stretched to the end.
//!   The Controls page changes each axis's dead zone.
//! - **The stick's tilt and the rudder's twist are absolute** (the
//!   original's per-Mech update copies the slot into the ramp's target,
//!   `0x1003B28D` and `0x1003B1DB`): stick centred, torso level; and the
//!   keys and the stick share the level, whichever moved last.
//! - **The throttle lever has no reverse**: the action's range, -120..1082
//!   of its scale, gives the bottom 120/1202 of the lever's travel a stop
//!   (any negative throttle is no speed, `0x1003AA34`), and the reverse
//!   latch is the keyboard's alone (`0x100272C2`). So the Classic lever is
//!   an idle dead zone of that tenth and no reverse zone. (Its centre dead
//!   zone, which made a flat spot at 44% of full in the middle of the
//!   lever, is not carried: a question for the owner, `notes\questions.md`.)
//! - **A full deflection is the Mech's whole limit**: the original's twist
//!   reached ±90 degrees (its slot's range), clamped to the chassis; here
//!   an absolute axis's end is the Mech's own limit, as for any binding.
//! - **The hat glances as this client's Classic hat does** (ADR 0170: up
//!   glances up), not as the presets do (up glances down): the owner's
//!   word of 2026-11-08, "users wanting to change this can rebind it".
//!
//! **Which axis is which**: SDL gives a stick's axes in DirectInput's order
//! (X, Y, Z, Rx, Ry, Rz, then the sliders) with those absent left out, and
//! no axis's usage. The original's order put the throttle (Z) before the
//! rudder (R); a modern single stick has its twist on Rz and its lever on a
//! slider (the Logitech Extreme 3D Pro, the SideWinder Precision Pro), so
//! with four axes or more the third is taken for the twist and the fourth
//! for the throttle, and with three the third is the throttle (the
//! flightstick's) or the rudder (the Thrustmaster's, which has no Z). A
//! stick whose lever comes first rebinds on the Controls page.
//!
//! **The Enhanced profiles** (phase 4; the plan's *Default layouts* and the
//! owner's answers of 2026-10-31): **the stick aims the torso and the twist
//! or the pedals turn the legs**, where Classic keeps the original's stick
//! turning the legs. A setup of several devices is a profile per device:
//!
//! - **Enhanced stick** (one stick alone): X and Y aim the torso at a rate
//!   (as the pad's aiming stick and the mouse do under Enhanced: let go, the
//!   torso stays where it was aimed; the Controls page makes either
//!   absolute), the twist turns the legs, the lever is the throttle with
//!   **the reverse zone** (the bottom tenth of its travel, where the
//!   original's lever had its stop; the owner's "the zone's size a
//!   setting"), the trigger and buttons fire the groups, then the jets,
//!   targeting, the view, zoom and nav; the hat is the free look.
//! - **Enhanced HOTAS**: the stick as above but its own lever left free (the
//!   throttle's lever is the throttle; a second lever on the stick would
//!   set it too on the stick's first touch) and its buttons the five
//!   groups, a second hat the view, zoom and nav; **the throttle**: its
//!   first axis the lever with the reverse zone, its buttons the jets and
//!   targeting, its hat the view, zoom and nav.
//! - **Enhanced HOSAS**: the right stick aims the torso and fires the groups,
//!   its hat the free look; the left stick's **Y is an absolute throttle
//!   whose stop is its centre** (the owner's answer 4; pushed forward walks,
//!   pulled back reverses, so a sprung stick let go stops and a springless
//!   one holds its speed), its X turns the legs, **and with four axes or
//!   more its twist too** (devices-p4b, a question for the owner: the third
//!   of four is a twist, as for the stick alone; of three it may be a lever
//!   or a wheel resting at an end, which as a rate would spin the Mech, so
//!   it is left free), its buttons the jets and targeting, its hat the
//!   view, zoom and nav.
//! - **Enhanced pedals**: the rudder turns the legs; **with the toe brakes**
//!   (a second profile) the right toe is a throttle from its rest and the
//!   left a full stop.
//! - **Enhanced panel** (phase 4's second part): a button box or a panel
//!   (vJoy 6 here: one axis, 128 buttons, four hats) takes **rows of eight
//!   buttons to the pad's one-shot actions, the MFD cycles first**
//!   ([`PANEL_ROWS`]): the panes, targeting, nav and radar, the view and
//!   vision, the weapons and the Mech. Its axis and hats are left free (an
//!   unbound hat looks about under Enhanced, as any device's does), and
//!   buttons past the fortieth unbound: a panel's layout is its maker's,
//!   so the rows are a start the page rebinds button by button.
//!
//! **Enhanced's choice** ([`enhanced_choice`]) looks at the devices
//! together, since what a stick is for depends on what else is there.
//! **A pad connected** (devices-p4b, a question for the owner) changes one
//! thing: it throttles, so pedals take no toes; a stick beside a pad keeps
//! its own lever (an absolute axis sets the throttle only on the frames it
//! moves, so the pad's throttle and the lever take turns).

use super::DeviceSnapshot;
use super::bindings::{
    Action, AxisShape, AxisTarget, Binding, Control, HatDirection, JetAction, LookAction, Mode,
};
use crate::pad_bindings::PadAction;

/// `MERCS_DEVICE_PROFILE=auto|<profile>`: the profile a connected device
/// that no binding names takes for the run (`auto`: the original's choice).
pub const LEVER: &str = "MERCS_DEVICE_PROFILE";

/// **The original's centre dead zone**: 1/16 of the span, 1/8 of the way
/// from the centre to an end.
pub const CLASSIC_DEAD_ZONE: f32 = 0.125;
/// The rudder's, twice that.
pub const CLASSIC_RUDDER_DEAD_ZONE: f32 = 0.25;
/// **The original's stop at the bottom of the lever**: the throttle's -120
/// of its -120..1082.
pub const CLASSIC_LEVER_STOP: f32 = 120.0 / 1202.0;

/// **Enhanced's dead zone on an aiming axis**: the record's own default.
pub const ENHANCED_AIM_DEAD_ZONE: f32 = super::bindings::CENTRE_DEAD_ZONE;
/// On an axis that turns the legs (a twist, a walking stick's X), twice that:
/// a twist is easily brushed while aiming.
pub const ENHANCED_TURN_DEAD_ZONE: f32 = 0.1;
/// **Enhanced's reverse zone**: the bottom tenth of the lever's travel, the
/// share the original's lever gave its stop.
pub const ENHANCED_REVERSE_ZONE: f32 = 0.1;
/// The stop above it, of the lever's band: a twentieth, so the stop can be
/// found by feel.
pub const ENHANCED_LEVER_STOP: f32 = 0.05;
/// **The walking stick's stop**: this much of its travel either side of its
/// centre (a tenth of its -1..1 each way), the reverse zone below it.
pub const HOSAS_STOP_HALF_WIDTH: f32 = 0.05;
/// The walking stick's reverse zone, so its centre is the stop.
pub const HOSAS_REVERSE_ZONE: f32 = 0.5 - HOSAS_STOP_HALF_WIDTH;
/// Its stop as the lever's dead zone, of the band above the reverse zone.
pub const HOSAS_STOP: f32 = 2.0 * HOSAS_STOP_HALF_WIDTH / (1.0 - HOSAS_REVERSE_ZONE);

/// **A default profile.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// `fltstick.cpc`: the CH Flightstick Pro, or any stick with a throttle,
    /// a hat and four buttons.
    ClassicFlightstick,
    /// `sidewind.cpc`: the Microsoft SideWinder, or a stick with a throttle,
    /// a rudder, a hat and eight buttons; its twist not inverted.
    ClassicSideWinder,
    /// `TMASTER.CPC`: the Thrustmaster, a rudder and no throttle.
    ClassicThrustmaster,
    /// `JOYSTICK.CPC`: any other stick; X, Y and four buttons, no throttle,
    /// rudder or hat.
    ClassicJoystick,
    /// One stick alone under Enhanced: it aims, turns and throttles.
    EnhancedStick,
    /// A HOTAS's stick: it aims, turns and fires; its own lever left free.
    EnhancedHotasStick,
    /// A HOTAS's throttle: the lever, the jets and targeting.
    EnhancedHotasThrottle,
    /// A HOSAS's left stick: it walks (throttle and turn), jets and targets.
    EnhancedHosasLeft,
    /// A HOSAS's right stick: it aims and fires.
    EnhancedHosasRight,
    /// Rudder pedals: the legs' turn.
    EnhancedPedals,
    /// Rudder pedals with their toe brakes as the throttle.
    EnhancedPedalsToes,
    /// A button box or a panel: rows of buttons to the pad's one-shot
    /// actions, the MFD cycles first (phase 4's second part).
    EnhancedPanel,
}

impl Profile {
    /// Every profile, in the Controls page's order: Classic's, then
    /// Enhanced's.
    pub const ALL: [Self; 12] = [
        Self::ClassicFlightstick,
        Self::ClassicSideWinder,
        Self::ClassicThrustmaster,
        Self::ClassicJoystick,
        Self::EnhancedStick,
        Self::EnhancedHotasStick,
        Self::EnhancedHotasThrottle,
        Self::EnhancedHosasLeft,
        Self::EnhancedHosasRight,
        Self::EnhancedPedals,
        Self::EnhancedPedalsToes,
        Self::EnhancedPanel,
    ];

    /// The name the files and the lever use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ClassicFlightstick => "classic_flightstick",
            Self::ClassicSideWinder => "classic_sidewinder",
            Self::ClassicThrustmaster => "classic_thrustmaster",
            Self::ClassicJoystick => "classic_joystick",
            Self::EnhancedStick => "enhanced_stick",
            Self::EnhancedHotasStick => "enhanced_hotas_stick",
            Self::EnhancedHotasThrottle => "enhanced_hotas_throttle",
            Self::EnhancedHosasLeft => "enhanced_hosas_left",
            Self::EnhancedHosasRight => "enhanced_hosas_right",
            Self::EnhancedPedals => "enhanced_pedals",
            Self::EnhancedPedalsToes => "enhanced_pedals_toes",
            Self::EnhancedPanel => "enhanced_panel",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClassicFlightstick => "Classic flightstick",
            Self::ClassicSideWinder => "Classic SideWinder",
            Self::ClassicThrustmaster => "Classic Thrustmaster",
            Self::ClassicJoystick => "Classic joystick",
            Self::EnhancedStick => "Enhanced stick",
            Self::EnhancedHotasStick => "Enhanced HOTAS stick",
            Self::EnhancedHotasThrottle => "Enhanced HOTAS throttle",
            Self::EnhancedHosasLeft => "Enhanced HOSAS left stick",
            Self::EnhancedHosasRight => "Enhanced HOSAS right stick",
            Self::EnhancedPedals => "Enhanced pedals",
            Self::EnhancedPedalsToes => "Enhanced pedals, toe brakes as throttle",
            Self::EnhancedPanel => "Enhanced panel, rows of buttons",
        }
    }

    /// Whether this is one of the original's presets.
    #[must_use]
    pub const fn is_classic(self) -> bool {
        matches!(
            self,
            Self::ClassicFlightstick
                | Self::ClassicSideWinder
                | Self::ClassicThrustmaster
                | Self::ClassicJoystick
        )
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// **The original's choice of preset** (the shell's `0x10034C07`): by
    /// the stick's name (`SideWinder`, `Flightstick Pro`, `Thrustmaster`),
    /// else by what it has: a throttle, a rudder, a hat and eight buttons
    /// is a SideWinder; a throttle, a hat and four buttons a flightstick;
    /// anything else a plain joystick. SDL cannot tell a throttle from a
    /// rudder, so by counts a third axis is taken for the throttle (a
    /// Thrustmaster is known by its name alone), and a fourth for the
    /// SideWinder's second. `None` for a head tracker (`Tracker`), which the
    /// original gave no preset.
    #[must_use]
    pub fn for_device(device: &DeviceSnapshot) -> Option<Self> {
        let name = device.name.to_ascii_lowercase();
        if name.contains("sidewinder") {
            return Some(Self::ClassicSideWinder);
        }
        if name.contains("flightstick pro") {
            return Some(Self::ClassicFlightstick);
        }
        if name.contains("thrustmaster") {
            return Some(Self::ClassicThrustmaster);
        }
        if name.contains("tracker") {
            return None;
        }
        let (axes, buttons, hats) = (device.axes.len(), device.buttons.len(), device.hats.len());
        Some(if axes >= 4 && hats >= 1 && buttons >= 8 {
            Self::ClassicSideWinder
        } else if axes >= 3 && hats >= 1 && buttons >= 4 {
            Self::ClassicFlightstick
        } else {
            Self::ClassicJoystick
        })
    }

    /// **The profile's bindings for `device`**, its identity filled in and
    /// any control it lacks left out, as the original dropped a preset's
    /// records past the device's own counts (`0x1000EBC3`).
    #[must_use]
    pub fn bindings(self, device: &DeviceSnapshot) -> Vec<Binding> {
        if !self.is_classic() {
            return self.enhanced(device);
        }
        let id = device.identity.as_str();
        let axes = device.axes.len();
        let axis = |i: usize, target: AxisTarget, mode: Mode, shape: AxisShape| {
            (i < axes).then(|| Binding {
                mode,
                shape,
                ..Binding::new(id, Control::Axis(i), Action::Axis(target))
            })
        };
        let centred = AxisShape::centre(CLASSIC_DEAD_ZONE);
        // The legs (`+ Left/Right`) and the tilt (`- Down/Up`, pulled back
        // up: SDL's Y grows pulled back, as WinMM's did), every preset.
        let mut list: Vec<Binding> = [
            axis(0, AxisTarget::LegsTurn, Mode::Rate, centred),
            axis(1, AxisTarget::TorsoTilt, Mode::Absolute, centred),
        ]
        .into_iter()
        .flatten()
        .collect();
        // The throttle (`- Throttle`: inverted, the lever forward full) and
        // the rudder (`- Rudder`, the SideWinder's twist `+`).
        let lever = AxisShape {
            invert: true,
            ..AxisShape::centre(CLASSIC_LEVER_STOP)
        };
        let rudder = AxisShape::centre(CLASSIC_RUDDER_DEAD_ZONE);
        let (throttle_at, rudder_at, rudder_inverted) = match self {
            Self::ClassicFlightstick if axes >= 4 => (Some(3), Some(2), true),
            Self::ClassicFlightstick => (Some(2), None, true),
            Self::ClassicSideWinder if axes >= 4 => (Some(3), Some(2), false),
            Self::ClassicSideWinder => (Some(2), None, false),
            Self::ClassicThrustmaster => (None, Some(2), true),
            // The plain joystick's; Enhanced's are [`Self::enhanced`]'s.
            _ => (None, None, false),
        };
        list.extend(throttle_at.and_then(|i| axis(i, AxisTarget::Throttle, Mode::Absolute, lever)));
        list.extend(rudder_at.and_then(|i| {
            axis(
                i,
                AxisTarget::TorsoPan,
                Mode::Absolute,
                rudder.inverted(rudder_inverted),
            )
        }));
        // Buttons 1 to 4: fire, the weapon cycle, target at the reticle, the
        // next target (`weapon_fire`, `weapon_cycle`, `target_reticle`,
        // `advance_target`), every preset.
        let buttons = [
            PadAction::Fire,
            PadAction::NextWeapon,
            PadAction::TargetAtReticle,
            PadAction::TargetNext,
        ];
        for (i, action) in buttons.into_iter().enumerate() {
            if i < device.buttons.len() {
                list.push(Binding::new(id, Control::Button(i), Action::Pad(action)));
            }
        }
        // The hat's four glances, but the plain joystick's.
        if self != Self::ClassicJoystick && !device.hats.is_empty() {
            for (direction, look) in [
                (HatDirection::North, LookAction::GlanceUp),
                (HatDirection::South, LookAction::GlanceDown),
                (HatDirection::West, LookAction::GlanceLeft),
                (HatDirection::East, LookAction::GlanceRight),
            ] {
                list.push(Binding::new(
                    id,
                    Control::Hat(0, direction),
                    Action::Look(look),
                ));
            }
        }
        list
    }

    /// **An Enhanced profile's bindings for `device`** (the module's head),
    /// any control it lacks left out.
    fn enhanced(self, device: &DeviceSnapshot) -> Vec<Binding> {
        let mut b = Builder {
            device,
            list: Vec::new(),
        };
        let axes = device.axes.len();
        let aim = AxisShape::centre(ENHANCED_AIM_DEAD_ZONE);
        let turn = AxisShape::centre(ENHANCED_TURN_DEAD_ZONE);
        // Pushed forward full (SDL's -1, so inverted), the bottom tenth
        // reverse.
        let lever = AxisShape {
            invert: true,
            reverse_below: Some(ENHANCED_REVERSE_ZONE),
            ..AxisShape::centre(ENHANCED_LEVER_STOP)
        };
        // Pushed forward walks, its centre the stop, pulled back reverses.
        let walking = AxisShape {
            invert: true,
            reverse_below: Some(HOSAS_REVERSE_ZONE),
            ..AxisShape::centre(HOSAS_STOP)
        };
        if matches!(
            self,
            Self::EnhancedStick | Self::EnhancedHotasStick | Self::EnhancedHosasRight
        ) {
            // Right twists right, pulled back tilts up (the record's signs).
            b.axis(0, AxisTarget::TorsoPan, Mode::Rate, aim);
            b.axis(1, AxisTarget::TorsoTilt, Mode::Rate, aim);
        }
        match self {
            Self::EnhancedStick => {
                // Four axes or more: the twist and the lever (the modern
                // single stick's, as Classic's rule); three: the lever.
                if axes >= 4 {
                    b.axis(2, AxisTarget::LegsTurn, Mode::Rate, turn);
                    b.jets(2, JetAction::Left, JetAction::Right);
                    b.axis(3, AxisTarget::Throttle, Mode::Absolute, lever);
                } else {
                    b.axis(2, AxisTarget::Throttle, Mode::Absolute, lever);
                }
                b.buttons(&STICK_BUTTONS);
                b.hat(0, LOOK);
                b.hat(1, VIEW_ZOOM_NAV);
            }
            Self::EnhancedHotasStick => {
                b.axis(2, AxisTarget::LegsTurn, Mode::Rate, turn);
                b.jets(2, JetAction::Left, JetAction::Right);
                b.buttons(&GROUPS);
                b.hat(0, LOOK);
                b.hat(1, VIEW_ZOOM_NAV);
            }
            Self::EnhancedHotasThrottle => {
                b.axis(0, AxisTarget::Throttle, Mode::Absolute, lever);
                b.buttons(&WALKING_BUTTONS);
                b.hat(0, VIEW_ZOOM_NAV);
            }
            Self::EnhancedHosasLeft => {
                b.axis(0, AxisTarget::LegsTurn, Mode::Rate, turn);
                b.axis(1, AxisTarget::Throttle, Mode::Absolute, walking);
                // While jumping it picks the jet, as the pad's movement
                // stick: pushed forward (SDL's negative) forward.
                b.jets(0, JetAction::Left, JetAction::Right);
                b.jets(1, JetAction::Forward, JetAction::Back);
                // **The twist turns the legs too, with four axes or more**
                // (devices-p4b): the third of four is the twist, as for the
                // stick alone; the further from centre of X and the twist
                // turns, and picks the side jet.
                if axes >= 4 {
                    b.axis(2, AxisTarget::LegsTurn, Mode::Rate, turn);
                    b.jets(2, JetAction::Left, JetAction::Right);
                }
                b.buttons(&WALKING_BUTTONS);
                b.hat(0, VIEW_ZOOM_NAV);
            }
            Self::EnhancedHosasRight => {
                b.buttons(&GROUPS);
                b.hat(0, LOOK);
            }
            Self::EnhancedPedals | Self::EnhancedPedalsToes => {
                // Toe, toe, rudder (X Y Rz, as most pedals report); one or
                // two axes: the first the rudder.
                let rudder = if axes >= 3 { 2 } else { 0 };
                b.axis(rudder, AxisTarget::LegsTurn, Mode::Rate, aim);
                b.jets(rudder, JetAction::Left, JetAction::Right);
                if self == Self::EnhancedPedalsToes && axes >= 3 {
                    // The right toe from its rest (SDL's -1) to full; the
                    // left pressed past its threshold a full stop.
                    b.axis(
                        1,
                        AxisTarget::Throttle,
                        Mode::Absolute,
                        AxisShape::centre(ENHANCED_LEVER_STOP),
                    );
                    b.control(Control::Axis(0), Action::Pad(PadAction::FullStop));
                }
            }
            Self::EnhancedPanel => b.buttons(&PANEL_ROWS),
            // Classic's are [`Self::bindings`]' own.
            _ => {}
        }
        b.list
    }
}

/// The trigger and the buttons under it: the five groups.
const GROUPS: [PadAction; 5] = [
    PadAction::FireGroup1,
    PadAction::FireGroup2,
    PadAction::FireGroup3,
    PadAction::FireGroup4,
    PadAction::FireGroup5,
];
/// A throttle's or a walking stick's buttons: the jets and targeting.
const WALKING_BUTTONS: [PadAction; 5] = [
    PadAction::Jump,
    PadAction::TargetNext,
    PadAction::TargetAtReticle,
    PadAction::TargetNearest,
    PadAction::TargetPrevious,
];
/// A stick alone's twelve (the Extreme 3D Pro's count): four groups, the
/// jets, targeting, the view, zoom and nav, the fifth group.
const STICK_BUTTONS: [PadAction; 12] = [
    PadAction::FireGroup1,
    PadAction::FireGroup2,
    PadAction::FireGroup3,
    PadAction::FireGroup4,
    PadAction::Jump,
    PadAction::TargetNext,
    PadAction::TargetAtReticle,
    PadAction::TargetNearest,
    PadAction::ToggleView,
    PadAction::CockpitZoom,
    PadAction::NextNavPoint,
    PadAction::FireGroup5,
];
/// **A panel's rows** (phase 4's second part): the pad's one-shot actions,
/// eight a row as a panel's buttons often stand, **the MFD cycles first**.
/// Held actions (the groups, the jets) are a stick's; the mission menu,
/// and the viewpoint and leaving once a mission is over, are left to the
/// keyboard and the pad.
pub const PANEL_ROWS: [PadAction; 40] = [
    // 1-8: the panes, each cycled, then all reset.
    PadAction::CyclePane,
    PadAction::CyclePaneLowerLeft,
    PadAction::CyclePaneSecondLower,
    PadAction::CyclePaneMiddleLower,
    PadAction::CyclePaneFourthLower,
    PadAction::CyclePaneUpperLeft,
    PadAction::CyclePaneUpperRight,
    PadAction::ResetPanes,
    // 9-16: targeting.
    PadAction::TargetNearest,
    PadAction::TargetNext,
    PadAction::TargetPrevious,
    PadAction::TargetAtReticle,
    PadAction::TargetFriendly,
    PadAction::ClearTarget,
    PadAction::Inspect,
    PadAction::TargetDisplayMode,
    // 17-24: nav and radar.
    PadAction::NextNavPoint,
    PadAction::PreviousNavPoint,
    PadAction::RadarMode,
    PadAction::RadarMap,
    PadAction::RadarZoomIn,
    PadAction::RadarZoomOut,
    PadAction::Autopilot,
    PadAction::Objectives,
    // 25-32: the view and vision, the torso, the stop and reverse.
    PadAction::ToggleView,
    PadAction::CockpitZoom,
    PadAction::CockpitStructure,
    PadAction::LightAmplification,
    PadAction::ImageEnhancement,
    PadAction::RecentreTorso,
    PadAction::FullStop,
    PadAction::Reverse,
    // 33-40: the weapons and the Mech.
    PadAction::NextWeaponGroup,
    PadAction::NextWeapon,
    PadAction::ToggleGroupFire,
    PadAction::AlphaStrike,
    PadAction::JettisonAmmo,
    PadAction::ShutdownOverride,
    PadAction::Power,
    PadAction::CommandComputer,
];
/// A hat's up, down, left and right as the free look (Enhanced's hat).
const LOOK: [Action; 4] = [
    Action::Look(LookAction::LookUp),
    Action::Look(LookAction::LookDown),
    Action::Look(LookAction::LookLeft),
    Action::Look(LookAction::LookRight),
];
/// A hat's up, down, left and right as the zoom, the view and the nav
/// points, back and on.
const VIEW_ZOOM_NAV: [Action; 4] = [
    Action::Pad(PadAction::CockpitZoom),
    Action::Pad(PadAction::ToggleView),
    Action::Pad(PadAction::PreviousNavPoint),
    Action::Pad(PadAction::NextNavPoint),
];

/// An Enhanced profile being built: a control the device lacks is left out.
struct Builder<'a> {
    device: &'a DeviceSnapshot,
    list: Vec<Binding>,
}

impl Builder<'_> {
    fn fits(&self, control: Control) -> bool {
        match control {
            Control::Axis(i) => i < self.device.axes.len(),
            Control::Button(i) => i < self.device.buttons.len(),
            Control::Hat(i, _) => i < self.device.hats.len(),
        }
    }

    fn control(&mut self, control: Control, action: Action) {
        if self.fits(control) {
            self.list
                .push(Binding::new(&self.device.identity, control, action));
        }
    }

    fn axis(&mut self, i: usize, target: AxisTarget, mode: Mode, shape: AxisShape) {
        if self.fits(Control::Axis(i)) {
            self.list.push(Binding {
                mode,
                shape,
                ..Binding::new(
                    &self.device.identity,
                    Control::Axis(i),
                    Action::Axis(target),
                )
            });
        }
    }

    /// **Jets from a stick** on axis `i`: its negative end the `negative`
    /// jet, its positive end the `positive`, each past half its deflection
    /// (the binding's threshold), only while the jets are held.
    fn jets(&mut self, i: usize, negative: JetAction, positive: JetAction) {
        for (jet, invert) in [(negative, true), (positive, false)] {
            if self.fits(Control::Axis(i)) {
                self.list.push(Binding {
                    shape: AxisShape::centre(ENHANCED_AIM_DEAD_ZONE).inverted(invert),
                    ..Binding::new(&self.device.identity, Control::Axis(i), Action::Jet(jet))
                });
            }
        }
    }

    fn buttons(&mut self, actions: &[PadAction]) {
        for (i, action) in actions.iter().enumerate() {
            self.control(Control::Button(i), Action::Pad(*action));
        }
    }

    /// Up, down, left, right.
    fn hat(&mut self, hat: usize, actions: [Action; 4]) {
        let directions = [
            HatDirection::North,
            HatDirection::South,
            HatDirection::West,
            HatDirection::East,
        ];
        for (direction, action) in directions.into_iter().zip(actions) {
            self.control(Control::Hat(hat, direction), action);
        }
    }
}

/// **What a device is to Enhanced's choice.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Stick,
    Throttle,
    Pedals,
    /// A button box or a panel (phase 4's second part): the panel's rows.
    Panel,
    /// A head tracker, or a device with no axis or button: no Enhanced
    /// profile.
    Other,
}

/// **A device's kind**, by its name (`pedal`, `rudder`, `throttle`;
/// `tracker` none), else by what it has, since SDL tells no throttle or
/// pedals from a stick: buttons and no axis, or one axis with sixteen
/// buttons or more, a box or a panel (vJoy 6 here); up to three axes, a
/// button at most and no hat, pedals (vJoy 5's shape here: X Y Rz and one
/// button); no axis and no button, nothing; anything else a stick.
#[must_use]
pub fn enhanced_kind(device: &DeviceSnapshot) -> Kind {
    let name = device.name.to_ascii_lowercase();
    if name.contains("tracker") {
        return Kind::Other;
    }
    if name.contains("pedal") || name.contains("rudder") {
        return Kind::Pedals;
    }
    if name.contains("throttle") {
        return Kind::Throttle;
    }
    let (axes, buttons, hats) = (device.axes.len(), device.buttons.len(), device.hats.len());
    if (axes == 0 && buttons > 0) || (axes <= 1 && buttons >= 16) {
        Kind::Panel
    } else if axes == 0 {
        Kind::Other
    } else if hats == 0 && axes <= 3 && buttons <= 1 {
        Kind::Pedals
    } else {
        Kind::Stick
    }
}

/// Which of a pair of identical sticks is the left: the twins' answer
/// (`#left`, else `#1`, numbered as found); between two with their own paths
/// the lesser identity (SDL lists this PC's vJoy 6 to 1, so the order it
/// lists in would make vJoy 4 the left; a path holds across a restart).
fn side_rank(device: &DeviceSnapshot) -> u8 {
    let id = device.identity.as_str();
    if id.ends_with("#left") {
        0
    } else if id.ends_with("#1") {
        1
    } else if id.ends_with("#right") {
        2
    } else if id.ends_with("#2") {
        3
    } else {
        4
    }
}

/// **Enhanced's choice for devices arriving together**, in their order
/// (SDL's): `None` for a device it gives nothing. `throttle_elsewhere`: a
/// device already connected binds the throttle. `pad`: a pad is connected,
/// which throttles too, so pedals take no toes; a stick keeps its own lever
/// beside it (devices-p4b).
///
/// - **Two sticks of one model are a HOSAS** (two identical devices: a
///   twin pair, or two with their own paths): the left is the twins'
///   `#left` (or `#1`), else the lesser path, and walks; the other aims
///   and fires.
/// - **A stick and a throttle are a HOTAS**: a device named a throttle, else
///   of two different sticks the one with more axes (then more buttons),
///   which is a throttle's way (the Warthog's, the T.16000M's TWCS, vJoy 1
///   and 2 here).
/// - **A stick alone** is the Enhanced stick, its own lever the throttle.
/// - **Pedals** turn the legs; with no other throttle in the setup (a
///   device's, or a pad's) their toe brakes are the throttle.
/// - **A box or a panel** takes the panel's rows.
#[must_use]
pub fn enhanced_choice(
    devices: &[&DeviceSnapshot],
    throttle_elsewhere: bool,
    pad: bool,
) -> Vec<Option<Profile>> {
    enhanced_choice_beside(devices, &[], throttle_elsewhere, pad)
}

/// **Enhanced's choice for devices arriving beside others** already
/// connected (`beside`: bound, remembered or not; the first-connect prompt's
/// devices outside its question). As [`enhanced_choice`], and one more
/// rule (round sixteen, the owner agreed: "a throttle-shaped device is
/// offered the throttle whatever else is already bound"): **a lone stick of
/// the setup is the throttle** when it has more axes (then more buttons)
/// than each stick beside it, the HOTAS rule's own comparison, so the
/// choice is the one it would be were they all new. The owner's desk:
/// vJoy 1 (the Classic SideWinder) and 6 (the panel) bound, vJoy 2 asked
/// about beside the HOSAS pair 3 and 4 is the HOTAS throttle, as with all
/// six new, not the HOTAS stick. Sticks beside that are twins of each other
/// (the HOSAS's, paired first when all are new), a device beside named a
/// throttle, or a stick of the setup's own model or larger leave the
/// choice as [`enhanced_choice`]'s.
#[must_use]
pub fn enhanced_choice_beside(
    devices: &[&DeviceSnapshot],
    beside: &[&DeviceSnapshot],
    throttle_elsewhere: bool,
    pad: bool,
) -> Vec<Option<Profile>> {
    let kinds: Vec<Kind> = devices.iter().map(|d| enhanced_kind(d)).collect();
    let mut chosen: Vec<Option<Profile>> = vec![None; devices.len()];
    let of =
        |kind: Kind| -> Vec<usize> { (0..devices.len()).filter(|&i| kinds[i] == kind).collect() };
    let sticks = of(Kind::Stick);
    let mut paired = false;
    for (n, &a) in sticks.iter().enumerate() {
        if chosen[a].is_some() {
            continue;
        }
        let model = super::live::model(devices[a]);
        let Some(&b) = sticks[n + 1..]
            .iter()
            .find(|&&b| chosen[b].is_none() && super::live::model(devices[b]) == model)
        else {
            continue;
        };
        let side = |i: usize| (side_rank(devices[i]), devices[i].identity.as_str());
        let (left, right) = if side(b) < side(a) { (b, a) } else { (a, b) };
        chosen[left] = Some(Profile::EnhancedHosasLeft);
        chosen[right] = Some(Profile::EnhancedHosasRight);
        paired = true;
    }
    let mut throttles = of(Kind::Throttle);
    let mut rest: Vec<usize> = sticks
        .into_iter()
        .filter(|&i| chosen[i].is_none())
        .collect();
    if throttles.is_empty() && rest.len() >= 2 {
        // `max_by_key` takes the last of equals: the later listed.
        if let Some(&lever) = rest
            .iter()
            .max_by_key(|&&i| (devices[i].axes.len(), devices[i].buttons.len()))
        {
            throttles.push(lever);
            rest.retain(|&i| i != lever);
        }
    }
    if throttles.is_empty() && rest.len() == 1 && is_lever_beside(devices[rest[0]], beside) {
        throttles.append(&mut rest);
    }
    for &i in &throttles {
        chosen[i] = Some(Profile::EnhancedHotasThrottle);
    }
    let alone = rest.len() == 1 && throttles.is_empty() && !paired && !throttle_elsewhere;
    for &i in &rest {
        chosen[i] = Some(if alone {
            Profile::EnhancedStick
        } else {
            Profile::EnhancedHotasStick
        });
    }
    let throttled = throttle_elsewhere
        || pad
        || devices.iter().zip(&chosen).any(|(device, profile)| {
            profile.is_some_and(|p| {
                p.bindings(device)
                    .iter()
                    .any(|b| b.action == Action::Axis(AxisTarget::Throttle))
            })
        });
    for i in of(Kind::Pedals) {
        chosen[i] = Some(if throttled {
            Profile::EnhancedPedals
        } else {
            Profile::EnhancedPedalsToes
        });
    }
    for i in of(Kind::Panel) {
        chosen[i] = Some(Profile::EnhancedPanel);
    }
    chosen
}

/// Whether `lone`, the setup's one stick left after its pairs, is the
/// lever beside the devices already connected
/// ([`enhanced_choice_beside`]): no device beside named a throttle, at least
/// one stick beside that is no twin of another beside, and `lone` with more
/// axes (then more buttons) than each.
fn is_lever_beside(lone: &DeviceSnapshot, beside: &[&DeviceSnapshot]) -> bool {
    if beside.iter().any(|d| enhanced_kind(d) == Kind::Throttle) {
        return false;
    }
    let sticks: Vec<&DeviceSnapshot> = beside
        .iter()
        .copied()
        .filter(|d| enhanced_kind(d) == Kind::Stick)
        .collect();
    let twinned = |d: &DeviceSnapshot| {
        let model = super::live::model(d);
        sticks
            .iter()
            .filter(|o| super::live::model(o) == model)
            .count()
            > 1
    };
    let shape = |d: &DeviceSnapshot| (d.axes.len(), d.buttons.len());
    let mut others = sticks.iter().filter(|d| !twinned(d)).peekable();
    others.peek().is_some() && others.all(|o| shape(o) < shape(lone))
}

/// **The profile lever's choice.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The original's choice for each device (Classic's).
    Original,
    /// Enhanced's choice, for the devices together ([`enhanced_choice`]).
    Enhanced,
    /// One profile for every device.
    Fixed(Profile),
}

impl Choice {
    /// `MERCS_DEVICE_PROFILE`, said once if it names no profile. `auto` is
    /// the flight's preset's choice: the original's under Classic's look
    /// (`classic`, as the hat's look is chosen), Enhanced's otherwise;
    /// `classic` and `enhanced` take that choice under either preset.
    #[must_use]
    pub fn from_env(classic: bool) -> Option<Self> {
        Self::parse(&std::env::var(LEVER).ok()?, classic)
    }

    /// The lever's value read.
    #[must_use]
    pub fn parse(value: &str, classic: bool) -> Option<Self> {
        let value = value.trim();
        match value {
            "" | "off" => return None,
            "auto" if classic => return Some(Self::Original),
            "auto" | "enhanced" => return Some(Self::Enhanced),
            "classic" | "original" => return Some(Self::Original),
            _ => {}
        }
        let found = Profile::from_name(value).map(Self::Fixed);
        if found.is_none() {
            let names: Vec<&str> = Profile::ALL.iter().map(|p| p.name()).collect();
            eprintln!(
                "devices: {LEVER}={value:?} names no profile (auto, classic, enhanced, {}); none given",
                names.join(", ")
            );
        }
        found
    }

    /// What the log says of it.
    #[must_use]
    pub fn words(self) -> String {
        match self {
            Self::Original => format!("{LEVER}: the original's choice"),
            Self::Enhanced => format!("{LEVER}: Enhanced's choice"),
            Self::Fixed(profile) => format!("{LEVER}={}", profile.name()),
        }
    }

    /// **The profiles `devices` take**, arriving together (see
    /// [`enhanced_choice`] for `throttle_elsewhere` and `pad`, which only
    /// Enhanced's choice reads).
    #[must_use]
    pub fn for_devices(
        self,
        devices: &[&DeviceSnapshot],
        throttle_elsewhere: bool,
        pad: bool,
    ) -> Vec<Option<Profile>> {
        match self {
            Self::Original => devices.iter().map(|d| Profile::for_device(d)).collect(),
            Self::Enhanced => enhanced_choice(devices, throttle_elsewhere, pad),
            Self::Fixed(profile) => vec![Some(profile); devices.len()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceKind, Hat};

    fn stick(name: &str, axes: usize, buttons: usize, hats: usize) -> DeviceSnapshot {
        DeviceSnapshot {
            identity: "path:stick".to_owned(),
            name: name.to_owned(),
            kind: DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes: vec![0.0; axes],
            buttons: vec![false; buttons],
            hats: vec![Hat::Centre; hats],
        }
    }

    fn find(list: &[Binding], control: Control) -> Option<&Binding> {
        list.iter().find(|b| b.control == control)
    }

    #[test]
    fn names_read_back() {
        for profile in Profile::ALL {
            assert_eq!(Profile::from_name(profile.name()), Some(profile));
        }
    }

    /// **The original's classifier**: by name first, then by counts.
    #[test]
    fn the_original_picks_the_preset_by_name_then_by_what_the_stick_has() {
        let p = |d: &DeviceSnapshot| Profile::for_device(d);
        assert_eq!(
            p(&stick("Microsoft SideWinder Precision Pro", 4, 9, 1)),
            Some(Profile::ClassicSideWinder)
        );
        assert_eq!(
            p(&stick("CH FLIGHTSTICK PRO", 2, 4, 1)),
            Some(Profile::ClassicFlightstick),
            "by name, whatever it has"
        );
        assert_eq!(
            p(&stick("Thrustmaster T.16000M", 4, 16, 1)),
            Some(Profile::ClassicThrustmaster)
        );
        assert_eq!(p(&stick("NaturalPoint Tracker", 3, 0, 0)), None);
        // vJoy 1 of this PC's rig: X Y Rz Slider, 12 buttons, a hat.
        assert_eq!(
            p(&stick("vJoy Device", 4, 12, 1)),
            Some(Profile::ClassicSideWinder)
        );
        assert_eq!(
            p(&stick("Logitech Extreme 3D", 4, 12, 1)),
            Some(Profile::ClassicSideWinder)
        );
        assert_eq!(
            p(&stick("a stick", 3, 4, 1)),
            Some(Profile::ClassicFlightstick)
        );
        assert_eq!(
            p(&stick("a stick", 4, 4, 1)),
            Some(Profile::ClassicFlightstick),
            "four buttons is no SideWinder"
        );
        assert_eq!(
            p(&stick("a stick", 2, 2, 0)),
            Some(Profile::ClassicJoystick)
        );
        assert_eq!(
            p(&stick("a stick", 3, 6, 0)),
            Some(Profile::ClassicJoystick),
            "no hat"
        );
    }

    /// **The flightstick's preset**, action by action against the census.
    #[test]
    fn the_flightstick_binds_the_presets_controls_with_the_originals_dead_zones() {
        let device = stick("a stick", 4, 12, 1);
        let list = Profile::ClassicFlightstick.bindings(&device);
        let legs = find(&list, Control::Axis(0)).unwrap();
        assert_eq!(legs.action, Action::Axis(AxisTarget::LegsTurn));
        assert_eq!(legs.mode, Mode::Rate);
        assert_eq!(legs.shape.dead_zone, 0.125);
        assert!(!legs.shape.invert);
        let tilt = find(&list, Control::Axis(1)).unwrap();
        assert_eq!(
            (tilt.action, tilt.mode, tilt.shape.invert),
            (Action::Axis(AxisTarget::TorsoTilt), Mode::Absolute, false)
        );
        let twist = find(&list, Control::Axis(2)).unwrap();
        assert_eq!(
            (twist.action, twist.mode, twist.shape.invert),
            (Action::Axis(AxisTarget::TorsoPan), Mode::Absolute, true),
            "`- Rudder`"
        );
        assert_eq!(twist.shape.dead_zone, 0.25);
        let lever = find(&list, Control::Axis(3)).unwrap();
        assert!(lever.is_lever() && lever.shape.invert);
        assert!((lever.shape.dead_zone - 0.0998).abs() < 1e-3);
        assert_eq!(
            lever.shape.reverse_below, None,
            "the original's lever never reversed"
        );
        let buttons: Vec<Action> = (0..4)
            .map(|i| find(&list, Control::Button(i)).unwrap().action)
            .collect();
        assert_eq!(
            buttons,
            [
                Action::Pad(PadAction::Fire),
                Action::Pad(PadAction::NextWeapon),
                Action::Pad(PadAction::TargetAtReticle),
                Action::Pad(PadAction::TargetNext),
            ]
        );
        assert!(find(&list, Control::Button(4)).is_none());
        // The owner's word (2026-11-08): the hat's up glances up.
        assert_eq!(
            find(&list, Control::Hat(0, HatDirection::North))
                .unwrap()
                .action,
            Action::Look(LookAction::GlanceUp)
        );
        assert_eq!(
            find(&list, Control::Hat(0, HatDirection::South))
                .unwrap()
                .action,
            Action::Look(LookAction::GlanceDown)
        );
        assert!(list.iter().all(|b| b.device == "path:stick"));
        assert_eq!(list.len(), 12);
    }

    #[test]
    fn a_smaller_stick_drops_what_it_lacks_and_the_sidewinders_twist_is_not_inverted() {
        let three = Profile::ClassicFlightstick.bindings(&stick("s", 3, 2, 1));
        assert!(
            find(&three, Control::Axis(2)).unwrap().is_lever(),
            "the third is the lever"
        );
        assert!(find(&three, Control::Button(2)).is_none());
        let side = Profile::ClassicSideWinder.bindings(&stick("s", 4, 9, 1));
        assert!(
            !find(&side, Control::Axis(2)).unwrap().shape.invert,
            "`+ Twist`"
        );
        let tm = Profile::ClassicThrustmaster.bindings(&stick("s", 3, 4, 1));
        let rudder = find(&tm, Control::Axis(2)).unwrap();
        assert_eq!(rudder.action, Action::Axis(AxisTarget::TorsoPan));
        assert!(!tm.iter().any(Binding::is_lever), "no throttle");
        let plain = Profile::ClassicJoystick.bindings(&stick("s", 4, 6, 1));
        assert_eq!(
            plain.len(),
            6,
            "X, Y and four buttons; no throttle, rudder or hat"
        );
    }

    /// **A full deflection reaches the full range** (the owner's word), the
    /// original's dead zone kept.
    #[test]
    fn the_classic_dead_zone_is_the_originals_and_the_end_is_full() {
        let shape = AxisShape::centre(CLASSIC_DEAD_ZONE);
        assert_eq!(shape.centred(0.12), 0.0);
        assert_eq!(shape.centred(1.0), 1.0);
        assert!((shape.centred(-0.5625) + 0.5).abs() < 1e-6);
        let lever = AxisShape {
            invert: true,
            ..AxisShape::centre(CLASSIC_LEVER_STOP)
        };
        // Pushed fully forward (SDL's -1), full; at the bottom tenth, stop.
        assert_eq!(lever.lever(-1.0), 1.0);
        assert_eq!(lever.lever(0.81), 0.0);
        // The original's scale through its middle: half the lever's travel
        // is (601 - 120) / 1082 of full.
        assert!((lever.lever(0.0) - 481.0 / 1082.0).abs() < 1e-3);
    }

    // -----------------------------------------------------------------
    // Enhanced's (phase 4).

    use crate::devices::bindings::{Binder, Bindings};
    use crate::pad_bindings::{AIM_PAN_DEGREES_PER_SECOND, AIM_TILT_DEGREES_PER_SECOND};

    /// A device of this PC's vJoy rig by its shape (`--probe input-census`,
    /// 2026-11-09): 1 X Y Rz Slider, 12 buttons, a hat; 2 Z Rx Ry Slider
    /// Dial, 32 buttons, a hat; 3 and 4 X Y Z Rx Ry Rz, 32 buttons, two
    /// hats; 5 X Y Rz, one button; 6 a Dial, 128 buttons, four hats.
    fn vjoy(n: u8) -> DeviceSnapshot {
        let (axes, buttons, hats) = match n {
            1 => (4, 12, 1),
            2 => (5, 32, 1),
            3 | 4 => (6, 32, 2),
            5 => (3, 1, 0),
            _ => (1, 128, 4),
        };
        DeviceSnapshot {
            identity: format!(r"path:\\?\HID#HIDCLASS&COL0{n}"),
            vendor: Some(0x1234),
            product: Some(0xbead),
            ..stick("vJoy Device", axes, buttons, hats)
        }
    }

    fn action(list: &[Binding], control: Control) -> Option<Action> {
        find(list, control).map(|b| b.action)
    }

    fn enhanced(devices: &[DeviceSnapshot]) -> Vec<Option<Profile>> {
        let refs: Vec<&DeviceSnapshot> = devices.iter().collect();
        enhanced_choice(&refs, false, false)
    }

    /// A binder flying `profile` on `device` alone.
    fn flying(profile: Profile, device: &DeviceSnapshot) -> Binder {
        Binder::new(Bindings {
            list: profile.bindings(device),
        })
    }

    fn moved(device: &DeviceSnapshot, f: impl FnOnce(&mut DeviceSnapshot)) -> DeviceSnapshot {
        let mut d = device.clone();
        f(&mut d);
        d
    }

    #[test]
    fn the_profiles_are_classic_then_enhanced() {
        assert_eq!(Profile::ALL.iter().filter(|p| p.is_classic()).count(), 4);
        assert!(Profile::ALL[..4].iter().all(|p| p.is_classic()));
        assert!(
            Profile::ALL[4..]
                .iter()
                .all(|p| p.name().starts_with("enhanced_"))
        );
        // The original's choice is never an Enhanced profile.
        for n in 1..=6 {
            assert!(Profile::for_device(&vjoy(n)).is_none_or(Profile::is_classic));
        }
    }

    /// **The Enhanced stick** (one stick alone): X and Y aim the torso at a
    /// rate, the twist turns the legs, the lever throttles with the reverse
    /// zone, the trigger fires group 1; a full deflection reaches the full
    /// range.
    #[test]
    fn the_enhanced_stick_aims_turns_and_throttles() {
        let d = vjoy(1);
        let list = Profile::EnhancedStick.bindings(&d);
        let pan = find(&list, Control::Axis(0)).unwrap();
        assert_eq!(
            (pan.action, pan.mode, pan.shape.dead_zone),
            (Action::Axis(AxisTarget::TorsoPan), Mode::Rate, 0.05)
        );
        let tilt = find(&list, Control::Axis(1)).unwrap();
        assert_eq!(
            (tilt.action, tilt.mode, tilt.shape.invert),
            (Action::Axis(AxisTarget::TorsoTilt), Mode::Rate, false)
        );
        let twist = find(&list, Control::Axis(2)).unwrap();
        assert_eq!(
            (twist.action, twist.mode, twist.shape.dead_zone),
            (Action::Axis(AxisTarget::LegsTurn), Mode::Rate, 0.1)
        );
        let lever = find(&list, Control::Axis(3)).unwrap();
        assert!(lever.is_lever() && lever.shape.invert);
        assert_eq!(lever.shape.reverse_below, Some(ENHANCED_REVERSE_ZONE));
        assert_eq!(
            action(&list, Control::Button(0)),
            Some(Action::Pad(PadAction::FireGroup1))
        );
        assert_eq!(
            action(&list, Control::Button(4)),
            Some(Action::Pad(PadAction::Jump))
        );
        assert_eq!(
            action(&list, Control::Hat(0, HatDirection::West)),
            Some(Action::Look(LookAction::LookLeft))
        );
        assert_eq!(
            list.len(),
            4 + 2 + 12 + 4,
            "four axes, the twist's two jets, twelve buttons, a hat"
        );

        let mut binder = flying(Profile::EnhancedStick, &d);
        assert!(binder.frame(std::slice::from_ref(&d)).idle());
        // Full right, pulled full back, twisted full left, lever forward,
        // the trigger.
        let held = moved(&d, |d| {
            d.axes = vec![1.0, 1.0, -1.0, -1.0];
            d.buttons[0] = true;
        });
        let frame = binder.frame(&[held]);
        assert_eq!(
            frame.pan_rate, -AIM_PAN_DEGREES_PER_SECOND,
            "right is negative"
        );
        assert_eq!(
            frame.tilt_rate, AIM_TILT_DEGREES_PER_SECOND,
            "pulled back up"
        );
        assert_eq!(frame.turn, 1.0, "twisted left turns left, full");
        assert_eq!(frame.throttle_set, Some(1.0));
        assert_eq!(frame.reverse_set, Some(false));
        assert_eq!(frame.groups, [true, false, false, false, false]);
        // The lever at the bottom: full reverse.
        let back = moved(&d, |d| d.axes = vec![0.0, 0.0, 0.0, 1.0]);
        let frame = binder.frame(&[back]);
        assert_eq!(
            (frame.throttle_set, frame.reverse_set),
            (Some(1.0), Some(true))
        );
        // Three axes: the third is the lever, as Classic's rule.
        let three = Profile::EnhancedStick.bindings(&stick("s", 3, 4, 1));
        assert!(find(&three, Control::Axis(2)).unwrap().is_lever());
        assert!(
            !three
                .iter()
                .any(|b| b.action == Action::Axis(AxisTarget::LegsTurn))
        );
    }

    /// **The Enhanced HOTAS**: vJoy 1 the stick and vJoy 2, with more axes,
    /// the throttle; the stick's own lever left free.
    #[test]
    fn the_enhanced_hotas_is_a_stick_and_a_throttle() {
        let (stick1, throttle) = (vjoy(1), vjoy(2));
        assert_eq!(
            enhanced(&[stick1.clone(), throttle.clone()]),
            [
                Some(Profile::EnhancedHotasStick),
                Some(Profile::EnhancedHotasThrottle)
            ]
        );
        assert_eq!(
            enhanced(&[throttle.clone(), stick1.clone()]),
            [
                Some(Profile::EnhancedHotasThrottle),
                Some(Profile::EnhancedHotasStick)
            ],
            "whatever the order"
        );
        let named = DeviceSnapshot {
            name: "Thrustmaster TWCS Throttle".to_owned(),
            ..stick("x", 3, 14, 1)
        };
        assert_eq!(
            enhanced(&[vjoy(2), named]),
            [
                Some(Profile::EnhancedHotasStick),
                Some(Profile::EnhancedHotasThrottle)
            ],
            "a throttle by its name, though it has fewer axes"
        );
        let s = Profile::EnhancedHotasStick.bindings(&stick1);
        assert_eq!(
            action(&s, Control::Axis(2)),
            Some(Action::Axis(AxisTarget::LegsTurn))
        );
        assert!(find(&s, Control::Axis(3)).is_none(), "its lever left free");
        assert_eq!(
            (0..5)
                .map(|i| action(&s, Control::Button(i)))
                .collect::<Vec<_>>(),
            GROUPS.map(|g| Some(Action::Pad(g)))
        );
        assert_eq!(s.len(), 3 + 2 + 5 + 4);
        let t = Profile::EnhancedHotasThrottle.bindings(&throttle);
        let lever = find(&t, Control::Axis(0)).unwrap();
        assert!(lever.is_lever() && lever.shape.reverse_below == Some(ENHANCED_REVERSE_ZONE));
        assert_eq!(
            action(&t, Control::Button(0)),
            Some(Action::Pad(PadAction::Jump))
        );
        assert_eq!(
            action(&t, Control::Button(1)),
            Some(Action::Pad(PadAction::TargetNext))
        );
        assert_eq!(
            action(&t, Control::Hat(0, HatDirection::North)),
            Some(Action::Pad(PadAction::CockpitZoom))
        );
        assert_eq!(
            action(&t, Control::Hat(0, HatDirection::East)),
            Some(Action::Pad(PadAction::NextNavPoint))
        );
        assert_eq!(t.len(), 1 + 5 + 4);
        // Flown: the lever pushed full forward is full; at the bottom
        // tenth, reverse; its stop just above.
        let mut binder = flying(Profile::EnhancedHotasThrottle, &throttle);
        let lever_at = |v: f32| moved(&throttle, |d| d.axes[0] = v);
        assert_eq!(binder.frame(&[lever_at(-1.0)]).throttle_set, Some(1.0));
        let stop = binder.frame(&[lever_at(0.75)]);
        assert_eq!(
            (stop.throttle_set, stop.reverse_set),
            (Some(0.0), Some(false))
        );
        let reverse = binder.frame(&[lever_at(1.0)]);
        assert_eq!(
            (reverse.throttle_set, reverse.reverse_set),
            (Some(1.0), Some(true))
        );
    }

    /// **The Enhanced HOSAS**: two sticks of one model, the left walking (Y
    /// an absolute throttle whose stop is its centre, X the legs) and the
    /// right aiming and firing; the twins' `#left` wherever it is listed.
    #[test]
    fn the_enhanced_hosas_is_two_identical_sticks() {
        let (three, four) = (vjoy(3), vjoy(4));
        assert_eq!(
            enhanced(&[four.clone(), three.clone()]),
            [
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedHosasLeft)
            ],
            "by paths: the lesser is the left, though SDL lists vJoy 4 first"
        );
        let twin = |side: &str| DeviceSnapshot {
            identity: format!("model:1234:bead:vJoy_Device:6/32/2#{side}"),
            ..vjoy(3)
        };
        assert_eq!(
            enhanced(&[twin("right"), twin("left")]),
            [
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedHosasLeft)
            ],
            "the twins' answer"
        );
        assert_eq!(
            enhanced(&[twin("2"), twin("1")]),
            [
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedHosasLeft)
            ],
            "numbered as found"
        );
        let left = Profile::EnhancedHosasLeft.bindings(&three);
        assert_eq!(
            action(&left, Control::Axis(0)),
            Some(Action::Axis(AxisTarget::LegsTurn))
        );
        let y = find(&left, Control::Axis(1)).unwrap();
        assert!(y.is_lever() && y.shape.invert);
        assert_eq!(
            action(&left, Control::Button(0)),
            Some(Action::Pad(PadAction::Jump))
        );
        assert!(find(&left, Control::Hat(1, HatDirection::North)).is_none());
        assert_eq!(
            left.len(),
            3 + 6 + 5 + 4,
            "three axes (the twist with four or more) and their six jets"
        );
        let right = Profile::EnhancedHosasRight.bindings(&four);
        assert_eq!(
            action(&right, Control::Axis(0)),
            Some(Action::Axis(AxisTarget::TorsoPan))
        );
        assert_eq!(
            action(&right, Control::Button(0)),
            Some(Action::Pad(PadAction::FireGroup1))
        );
        assert_eq!(
            action(&right, Control::Hat(0, HatDirection::North)),
            Some(Action::Look(LookAction::LookUp))
        );
        assert_eq!(right.len(), 2 + 5 + 4);
        // The walking stick's Y: centred is the stop (either side of it by
        // a tenth), pushed full forward full, pulled full back full reverse.
        let shape = y.shape;
        assert_eq!(shape.throttle(0.0), (0.0, false));
        assert_eq!(shape.throttle(0.09), (0.0, false));
        assert_eq!(shape.throttle(-0.09), (0.0, false));
        assert_eq!(shape.throttle(-1.0), (1.0, false));
        assert_eq!(shape.throttle(1.0), (1.0, true));
        let (half, reverse) = shape.throttle(-0.55);
        assert!(!reverse && (half - 0.5).abs() < 1e-5, "{half}");
    }

    /// **Pedals**: the rudder turns the legs; alone, the toe brakes are the
    /// throttle, the right from its rest, the left a full stop.
    #[test]
    fn pedals_turn_the_legs_and_their_toes_throttle_when_nothing_else_does() {
        let pedals = vjoy(5);
        assert_eq!(enhanced_kind(&pedals), Kind::Pedals);
        assert_eq!(
            enhanced(std::slice::from_ref(&pedals)),
            [Some(Profile::EnhancedPedalsToes)]
        );
        assert_eq!(
            enhanced(&[vjoy(1), pedals.clone()]),
            [Some(Profile::EnhancedStick), Some(Profile::EnhancedPedals)],
            "the stick's lever is the throttle"
        );
        assert_eq!(
            enhanced_choice(&[&pedals], true, false),
            [Some(Profile::EnhancedPedals)],
            "a throttle already bound elsewhere"
        );
        let plain = Profile::EnhancedPedals.bindings(&pedals);
        assert_eq!(plain.len(), 3, "the rudder and its two jets");
        assert_eq!(plain[0].control, Control::Axis(2));
        assert_eq!(plain[0].action, Action::Axis(AxisTarget::LegsTurn));
        let toes = Profile::EnhancedPedalsToes.bindings(&pedals);
        assert_eq!(toes.len(), 5);
        let mut binder = flying(Profile::EnhancedPedalsToes, &pedals);
        // Toes released (SDL's -1), rudder centred: heard at once.
        let rest = moved(&pedals, |d| d.axes = vec![-1.0, -1.0, 0.0]);
        let frame = binder.frame(std::slice::from_ref(&rest));
        assert_eq!(
            frame.throttle_set,
            Some(0.0),
            "the right toe at rest is idle"
        );
        let right_toe = moved(&rest, |d| d.axes[1] = 1.0);
        assert_eq!(
            binder.frame(std::slice::from_ref(&right_toe)).throttle_set,
            Some(1.0)
        );
        let left_toe = moved(&right_toe, |d| d.axes[0] = 1.0);
        assert_eq!(binder.frame(&[left_toe]).pressed, [PadAction::FullStop]);
        let rudder = moved(&rest, |d| d.axes[2] = 1.0);
        assert_eq!(
            binder.frame(&[rudder]).turn,
            -1.0,
            "right rudder turns right, full"
        );
    }

    /// **What Enhanced takes a device for**, by name, else by what it has.
    #[test]
    fn enhanced_knows_a_device_by_name_then_by_what_it_has() {
        let named =
            |name: &str, axes, buttons, hats| enhanced_kind(&stick(name, axes, buttons, hats));
        assert_eq!(
            named("Saitek Pro Flight Rudder Pedals", 3, 0, 0),
            Kind::Pedals
        );
        assert_eq!(named("MFG Crosswind V2", 3, 0, 0), Kind::Pedals);
        assert_eq!(named("Throttle - HOTAS Warthog", 5, 32, 1), Kind::Throttle);
        assert_eq!(named("Joystick - HOTAS Warthog", 2, 19, 1), Kind::Stick);
        assert_eq!(named("NaturalPoint Tracker", 3, 0, 0), Kind::Other);
        assert_eq!(enhanced_kind(&vjoy(6)), Kind::Panel, "a panel");
        assert_eq!(named("a button box", 0, 32, 0), Kind::Panel);
        assert_eq!(named("a small box", 0, 6, 0), Kind::Panel);
        assert_eq!(named("hats alone", 0, 0, 2), Kind::Other);
        assert_eq!(enhanced_kind(&vjoy(1)), Kind::Stick);
        assert_eq!(
            enhanced_kind(&vjoy(2)),
            Kind::Stick,
            "SDL tells no throttle by its shape"
        );
    }

    /// **The whole rig at once**: vJoy 3 and 4 a HOSAS, 1 and 2 a HOTAS, 5
    /// pedals (the throttles bound elsewhere, so no toes), 6 the panel.
    #[test]
    fn the_rigs_six_together() {
        let rig: Vec<DeviceSnapshot> = (1..=6).map(vjoy).collect();
        assert_eq!(
            enhanced(&rig),
            [
                Some(Profile::EnhancedHotasStick),
                Some(Profile::EnhancedHotasThrottle),
                Some(Profile::EnhancedHosasLeft),
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedPedals),
                Some(Profile::EnhancedPanel),
            ]
        );
        // As SDL lists them here: vJoy 6 to 1.
        let listed: Vec<DeviceSnapshot> = rig.into_iter().rev().collect();
        assert_eq!(
            enhanced(&listed),
            [
                Some(Profile::EnhancedPanel),
                Some(Profile::EnhancedPedals),
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedHosasLeft),
                Some(Profile::EnhancedHotasThrottle),
                Some(Profile::EnhancedHotasStick),
            ]
        );
    }

    /// **A lone stick beside sticks already connected** (round sixteen):
    /// the throttle when it has more axes (then buttons) than each, as were
    /// they all new; otherwise the choice is [`enhanced_choice`]'s, beside
    /// twins, a named throttle, a stick of its own model or a larger one.
    #[test]
    fn a_lone_stick_larger_than_the_sticks_beside_it_is_the_throttle() {
        let rig: Vec<DeviceSnapshot> = (1..=6).map(vjoy).collect();
        let choose = |setup: &[usize], beside: &[&DeviceSnapshot], elsewhere: bool| {
            let refs: Vec<&DeviceSnapshot> = setup.iter().map(|&n| &rig[n - 1]).collect();
            enhanced_choice_beside(&refs, beside, elsewhere, false)
        };
        // The owner's desk: vJoy 1 and 6 bound, 2 to 5 asked about.
        assert_eq!(
            choose(&[2, 3, 4, 5], &[&rig[0], &rig[5]], true),
            [
                Some(Profile::EnhancedHotasThrottle),
                Some(Profile::EnhancedHosasLeft),
                Some(Profile::EnhancedHosasRight),
                Some(Profile::EnhancedPedals),
            ]
        );
        // Without vJoy 1 beside it, the rule before: the HOTAS stick.
        assert_eq!(
            choose(&[2, 3, 4, 5], &[&rig[5]], true)[0],
            Some(Profile::EnhancedHotasStick)
        );
        // Alone beside the bound one, the throttle; no toes for the pedals.
        assert_eq!(
            choose(&[2], &[&rig[0]], false),
            [Some(Profile::EnhancedHotasThrottle)]
        );
        assert_eq!(
            choose(&[2, 5], &[&rig[0]], false),
            [
                Some(Profile::EnhancedHotasThrottle),
                Some(Profile::EnhancedPedals)
            ]
        );
        // Unchanged: the smaller beside the larger, beside the HOSAS twins
        // alone, beside its own model, beside a named throttle, and pedals
        // or a panel beside a stick.
        let named = stick("Thrustmaster TWCS Throttle", 6, 14, 1);
        let own_model = DeviceSnapshot {
            identity: "path:another".to_owned(),
            ..rig[1].clone()
        };
        for (setup, beside, elsewhere) in [
            (&[1][..], vec![&rig[1]], false),
            (&[1][..], vec![&rig[1]], true),
            (&[2][..], vec![&rig[2], &rig[3]], false),
            (&[2][..], vec![&own_model], false),
            (&[2][..], vec![&rig[0], &named], true),
            (&[5][..], vec![&rig[0]], false),
            (&[6][..], vec![&rig[0]], false),
        ] {
            let refs: Vec<&DeviceSnapshot> = setup.iter().map(|&n| &rig[n - 1]).collect();
            assert_eq!(
                choose(setup, &beside, elsewhere),
                enhanced_choice(&refs, elsewhere, false),
                "{setup:?} beside {}",
                beside.len()
            );
        }
        assert_eq!(
            choose(&[2], &[&rig[2], &rig[3]], false),
            [Some(Profile::EnhancedStick)]
        );
    }

    /// **The HOSAS left stick's twist** (devices-p4b): on vJoy 3's recorded
    /// counts (six axes) the third axis turns the legs at a rate beside X
    /// and picks the side jets, the further from centre turning; a left
    /// stick of three axes leaves its third free.
    #[test]
    fn the_hosas_left_sticks_twist_turns_with_four_axes_or_more() {
        let three = vjoy(3);
        let left = Profile::EnhancedHosasLeft.bindings(&three);
        let twist = find(&left, Control::Axis(2)).expect("the twist bound");
        assert_eq!(twist.action, Action::Axis(AxisTarget::LegsTurn));
        assert_eq!(twist.mode, Mode::Rate);
        let jets: Vec<Action> = left
            .iter()
            .filter(|b| b.control == Control::Axis(2))
            .map(|b| b.action)
            .collect();
        assert!(jets.contains(&Action::Jet(JetAction::Left)));
        assert!(jets.contains(&Action::Jet(JetAction::Right)));
        let mut binder = flying(Profile::EnhancedHosasLeft, &three);
        binder.frame(std::slice::from_ref(&three));
        let twisted = moved(&three, |d| {
            d.axes[0] = 0.3;
            d.axes[2] = -0.8;
        });
        let frame = binder.frame(&[twisted]);
        assert!(
            frame.turn > 0.5,
            "the twist, the further from centre, turns: {}",
            frame.turn
        );
        let small = stick("a three-axis stick", 3, 12, 1);
        let small_left = Profile::EnhancedHosasLeft.bindings(&small);
        assert!(find(&small_left, Control::Axis(2)).is_none());
    }

    /// **A pad and the devices together** (devices-p4b), on the rig's
    /// recorded counts: a pad connected throttles, so pedals take the rudder
    /// alone, not the toes; a stick alone beside a pad keeps the Enhanced
    /// stick and its own lever; a HOTAS and a HOSAS are as without it; and
    /// the original's choice is the original's with or without a pad.
    #[test]
    fn a_pad_connected_throttles_so_pedals_take_no_toes_and_a_stick_keeps_its_lever() {
        let pedals = vjoy(5);
        assert_eq!(
            enhanced_choice(&[&pedals], false, false),
            [Some(Profile::EnhancedPedalsToes)]
        );
        assert_eq!(
            enhanced_choice(&[&pedals], false, true),
            [Some(Profile::EnhancedPedals)]
        );
        let one = vjoy(1);
        assert_eq!(
            enhanced_choice(&[&one], false, true),
            [Some(Profile::EnhancedStick)],
            "a stick keeps its lever beside a pad"
        );
        let rig: Vec<DeviceSnapshot> = (1..=6).map(vjoy).collect();
        let refs: Vec<&DeviceSnapshot> = rig.iter().collect();
        assert_eq!(
            enhanced_choice(&refs, false, true),
            enhanced_choice(&refs, false, false)
        );
        for pad in [false, true] {
            assert_eq!(
                Choice::Original.for_devices(&refs, false, pad),
                rig.iter().map(Profile::for_device).collect::<Vec<_>>()
            );
        }
        // On the binder: Enhanced's choice with a pad connected gives the
        // pedals no throttle binding; without, the right toe throttles.
        for (pad, toes) in [(true, false), (false, true)] {
            let mut binder = Binder::default();
            binder.profile = Some(Choice::Enhanced);
            binder.pad = pad;
            binder.frame(std::slice::from_ref(&pedals));
            let throttles = binder
                .bindings
                .list
                .iter()
                .any(|b| b.action == Action::Axis(AxisTarget::Throttle));
            assert_eq!(throttles, toes, "a pad connected: {pad}");
        }
    }

    /// **A panel's rows** (phase 4's second part), on vJoy 6's recorded
    /// counts (one axis, 128 buttons, four hats): buttons 1 to 8 the MFD
    /// cycles, then targeting, nav and radar, the view, the weapons; one
    /// shot each, nothing held; the axis, the hats and buttons past the
    /// fortieth free. A box of sixteen takes the first two rows. Pressed
    /// on the binder, button 1 cycles the lower-right pane once; Classic's
    /// choice for the panel is unchanged (the original's plain joystick).
    #[test]
    fn a_panel_takes_rows_of_one_shot_actions_the_mfd_cycles_first() {
        let panel = vjoy(6);
        let list = Profile::EnhancedPanel.bindings(&panel);
        assert_eq!(list.len(), 40);
        assert!(list.iter().all(|b| matches!(b.control, Control::Button(_))));
        assert!(
            list.iter()
                .all(|b| matches!(b.action, Action::Pad(a) if !a.is_held()))
        );
        let cycles = [
            PadAction::CyclePane,
            PadAction::CyclePaneLowerLeft,
            PadAction::CyclePaneSecondLower,
            PadAction::CyclePaneMiddleLower,
            PadAction::CyclePaneFourthLower,
            PadAction::CyclePaneUpperLeft,
            PadAction::CyclePaneUpperRight,
            PadAction::ResetPanes,
        ];
        for (i, cycle) in cycles.iter().enumerate() {
            assert_eq!(action(&list, Control::Button(i)), Some(Action::Pad(*cycle)));
        }
        assert_eq!(
            action(&list, Control::Button(8)),
            Some(Action::Pad(PadAction::TargetNearest))
        );
        assert_eq!(action(&list, Control::Button(40)), None);
        assert_eq!(action(&list, Control::Axis(0)), None);
        let mut actions: Vec<PadAction> = PANEL_ROWS.to_vec();
        actions.sort_by_key(|a| PadAction::ALL.iter().position(|b| b == a));
        actions.dedup();
        assert_eq!(actions.len(), 40, "no action twice");
        let small = stick("a button box", 0, 16, 0);
        assert_eq!(Profile::EnhancedPanel.bindings(&small).len(), 16);
        assert_eq!(enhanced(&[small]), [Some(Profile::EnhancedPanel)]);
        let mut binder = flying(Profile::EnhancedPanel, &panel);
        binder.frame(std::slice::from_ref(&panel));
        let pressed = moved(&panel, |d| d.buttons[0] = true);
        let frame = binder.frame(std::slice::from_ref(&pressed));
        assert_eq!(frame.pressed, vec![PadAction::CyclePane]);
        assert!(binder.frame(&[pressed]).pressed.is_empty(), "once a press");
        assert_eq!(
            Profile::for_device(&panel),
            Some(Profile::ClassicJoystick),
            "Classic's choice unchanged"
        );
    }

    /// **The lever's `auto` follows the preset**: the original's choice
    /// under Classic's look (exactly as before), Enhanced's otherwise.
    #[test]
    fn the_lever_reads_auto_by_the_preset() {
        assert_eq!(Choice::parse("auto", true), Some(Choice::Original));
        assert_eq!(Choice::parse(" auto ", false), Some(Choice::Enhanced));
        assert_eq!(Choice::parse("classic", false), Some(Choice::Original));
        assert_eq!(Choice::parse("enhanced", true), Some(Choice::Enhanced));
        assert_eq!(
            Choice::parse("enhanced_hosas_left", true),
            Some(Choice::Fixed(Profile::EnhancedHosasLeft))
        );
        assert_eq!(Choice::parse("off", false), None);
        assert_eq!(Choice::parse("hotas", false), None);
        // Classic's choice is the original's per device, as before.
        let rig: Vec<DeviceSnapshot> = (1..=6).map(vjoy).collect();
        let refs: Vec<&DeviceSnapshot> = rig.iter().collect();
        assert_eq!(
            Choice::Original.for_devices(&refs, false, false),
            rig.iter().map(Profile::for_device).collect::<Vec<_>>()
        );
    }

    /// **Through the binder**: each device of a HOSAS pair takes its side
    /// as it arrives, kept apart by identity.
    #[test]
    fn the_binder_gives_a_hosas_pair_its_sides() {
        let (three, four) = (vjoy(3), vjoy(4));
        let mut binder = Binder::default();
        binder.profile = Some(Choice::Enhanced);
        binder.frame(&[three.clone(), four.clone()]);
        let of = |id: &str| -> Vec<Action> {
            binder
                .bindings
                .list
                .iter()
                .filter(|b| b.names(id))
                .map(|b| b.action)
                .collect()
        };
        assert!(of(&three.identity).contains(&Action::Axis(AxisTarget::Throttle)));
        assert!(!of(&four.identity).contains(&Action::Axis(AxisTarget::Throttle)));
        assert!(of(&four.identity).contains(&Action::Axis(AxisTarget::TorsoPan)));
        // The left's trigger jets, the right's fires group 1.
        let frame = binder.frame(&[
            moved(&three, |d| d.buttons[0] = true),
            moved(&four, |d| d.buttons[0] = true),
        ]);
        assert!(frame.jump);
        assert_eq!(frame.groups, [true, false, false, false, false]);
    }

    /// **Jets from a stick**: the walking stick picks the jet as the pad's
    /// movement stick does, the strongest way past half; the Classic
    /// profiles bind none, so a Classic flight jets as it did.
    #[test]
    fn the_walking_controls_pick_the_jet_and_classic_binds_none() {
        let left = vjoy(3);
        let mut binder = flying(Profile::EnhancedHosasLeft, &left);
        let at = |x: f32, y: f32, jets: bool| {
            moved(&left, |d| {
                d.axes[0] = x;
                d.axes[1] = y;
                d.buttons[0] = jets;
            })
        };
        let frame = binder.frame(&[at(0.3, -0.9, true)]);
        assert!(frame.jump);
        assert_eq!(frame.jet(), Some(JetAction::Forward), "pushed forward");
        let frame = binder.frame(&[at(0.8, -0.6, true)]);
        assert_eq!(frame.jet(), Some(JetAction::Right), "the strongest way");
        assert_eq!(
            binder.frame(&[at(-1.0, 0.0, true)]).jet(),
            Some(JetAction::Left)
        );
        assert_eq!(
            binder.frame(&[at(0.0, 1.0, false)]).jet(),
            Some(JetAction::Back)
        );
        assert_eq!(
            binder.frame(&[at(0.4, 0.4, true)]).jet(),
            None,
            "under half"
        );
        // The twist and the rudder pick left and right.
        let twist = Profile::EnhancedHotasStick.bindings(&vjoy(1));
        let jets: Vec<Action> = twist
            .iter()
            .filter(|b| b.control == Control::Axis(2) && matches!(b.action, Action::Jet(_)))
            .map(|b| b.action)
            .collect();
        assert_eq!(
            jets,
            [Action::Jet(JetAction::Left), Action::Jet(JetAction::Right)]
        );
        for profile in Profile::ALL.into_iter().filter(|p| p.is_classic()) {
            for n in 1..=6 {
                assert!(
                    !profile
                        .bindings(&vjoy(n))
                        .iter()
                        .any(|b| matches!(b.action, Action::Jet(_))),
                    "{profile:?} on vJoy {n}"
                );
            }
        }
    }
}
