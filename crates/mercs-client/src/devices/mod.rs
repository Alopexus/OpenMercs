//! **Flight devices**: joysticks, throttles, pedals and panels beside the
//! game controller ([PLAN_FLIGHT_DEVICES.md](../../../../docs/PLAN_FLIGHT_DEVICES.md)).
//!
//! Phase 0 of the plan, the rig: a device-neutral snapshot of each connected
//! device ([`DeviceSnapshot`]), the **scripted backend** that plays a file of
//! timed snapshots as if devices were connected ([`script`],
//! `MERCS_INPUT_SCRIPT=<file>`), and the **census**
//! ([`census`], `--probe input-census`) that writes what the platform's
//! library sees of each device to a report a tester can send back, itself a
//! script. Phase 1 (ADR 0110): the **live devices** ([`live`]), every
//! non-gamepad joystick SDL3's joystick subsystem sees (`sdl.rs`, the
//! client's `sdl3` feature, on by default) as a snapshot with a stable
//! identity, two identical sticks told apart by asking the player. The hat's
//! free look reads them (`head_look`), and the **bindings** ([`bindings`], a
//! hand-edited file until the Controls page) turn them into the flight's
//! intent, laid over the keyboard's and the pad's in `ActionState`. Phase 5:
//! the shell and the mission menu **navigated** by their hats and first two
//! buttons ([`nav`]); a device first connected **asked about** which setup
//! it is ([`prompt`]).

pub mod bindings;
pub mod census;
pub mod live;
pub mod nav;
pub mod profiles;
pub mod prompt;
pub mod script;
#[cfg(feature = "sdl3")]
mod sdl;

/// What a device is, as far as anyone can tell: a library rarely knows, so
/// a census says `unknown` and a script or a profile names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeviceKind {
    Gamepad,
    Stick,
    Throttle,
    Pedals,
    Panel,
    #[default]
    Unknown,
}

impl DeviceKind {
    const NAMES: [(Self, &'static str); 6] = [
        (Self::Gamepad, "gamepad"),
        (Self::Stick, "stick"),
        (Self::Throttle, "throttle"),
        (Self::Pedals, "pedals"),
        (Self::Panel, "panel"),
        (Self::Unknown, "unknown"),
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("unknown", |(_, n)| n)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(k, _)| *k)
    }
}

/// A hat (point of view switch): centred or one of eight directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hat {
    #[default]
    Centre,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Hat {
    const NAMES: [(Self, &'static str); 9] = [
        (Self::Centre, "c"),
        (Self::North, "n"),
        (Self::NorthEast, "ne"),
        (Self::East, "e"),
        (Self::SouthEast, "se"),
        (Self::South, "s"),
        (Self::SouthWest, "sw"),
        (Self::West, "w"),
        (Self::NorthWest, "nw"),
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(h, _)| *h == self)
            .map_or("c", |(_, n)| n)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(h, _)| *h)
    }

    /// The direction a hat's two axes make: `x` east positive, `y` north
    /// positive, each -1, 0 or 1 (anything else rounds to those).
    pub fn from_axes(x: f32, y: f32) -> Self {
        let step = |v: f32| {
            if v > 0.5 {
                1
            } else if v < -0.5 {
                -1
            } else {
                0
            }
        };
        match (step(x), step(y)) {
            (0, 1) => Self::North,
            (1, 1) => Self::NorthEast,
            (1, 0) => Self::East,
            (1, -1) => Self::SouthEast,
            (0, -1) => Self::South,
            (-1, -1) => Self::SouthWest,
            (-1, 0) => Self::West,
            (-1, 1) => Self::NorthWest,
            _ => Self::Centre,
        }
    }
}

/// **One connected device at a moment**, whatever read it: its identity (a
/// stable key bindings can name), what it calls itself, and its controls,
/// sized to the device. Axes run -1..1 as the device reports them; which are
/// absolute or centred is the bindings' business.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceSnapshot {
    pub identity: String,
    pub name: String,
    pub kind: DeviceKind,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    pub axes: Vec<f32>,
    pub buttons: Vec<bool>,
    pub hats: Vec<Hat>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_back() {
        for (kind, name) in DeviceKind::NAMES {
            assert_eq!(DeviceKind::from_name(name), Some(kind));
            assert_eq!(kind.name(), name);
        }
        for (hat, name) in Hat::NAMES {
            assert_eq!(Hat::from_name(name), Some(hat));
            assert_eq!(hat.name(), name);
        }
    }

    #[test]
    fn a_hat_from_its_axes() {
        assert_eq!(Hat::from_axes(0.0, 1.0), Hat::North);
        assert_eq!(Hat::from_axes(-1.0, 1.0), Hat::NorthWest);
        assert_eq!(Hat::from_axes(1.0, -1.0), Hat::SouthEast);
        assert_eq!(Hat::from_axes(0.2, -0.3), Hat::Centre);
    }
}
