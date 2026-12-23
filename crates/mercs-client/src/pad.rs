//! **The game controller**, read through `gilrs` and handed on as a
//! device-neutral snapshot ([ADR 0034](../../../docs/decisions/0034-game-controllers.md)).
//!
//! This is the only module that talks to `gilrs`. Everything after it — the
//! bindings, the menus, the Controls page — reads [`PadState`], which is what a
//! backend for another platform (Android, where `gilrs` does not run) would
//! fill instead.
//!
//! **One pad at a time**: the one that last sent input. A second pad takes over
//! as soon as it is used, which is what a player swapping pads expects.
//!
//! `MERCS_PAD=off` leaves the device closed, and `MERCS_PAD_LOG=1` prints each
//! event, for checking a pad on a new machine.
//!
//! **A second source** ([`PadSource`], installed by [`set_second_source`])
//! fills the same snapshot from somewhere `gilrs` cannot see: the VR
//! controllers, through [`XrPad`]. It is one more pad under the same rule,
//! the one that last sent input being the active one.

use std::cell::RefCell;

/// The sixteen controls every standard pad has, in the order the snapshot
/// keeps them. The names are position names: `South` is Xbox's A and
/// PlayStation's Cross.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PadButton {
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

pub const BUTTON_COUNT: usize = 16;

/// How far a trigger has to be pulled to count as held.
pub const TRIGGER_HELD: f32 = 0.5;

impl PadButton {
    pub const ALL: [Self; BUTTON_COUNT] = [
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

    /// What the button is called on this kind of pad. **Spelled out**: the
    /// shell's typefaces carry neither PlayStation's symbols nor arrows.
    #[must_use]
    pub const fn name(self, kind: PadKind) -> &'static str {
        let (xbox, playstation) = match self {
            Self::South => ("A", "Cross"),
            Self::East => ("B", "Circle"),
            Self::West => ("X", "Square"),
            Self::North => ("Y", "Triangle"),
            Self::LeftBumper => ("LB", "L1"),
            Self::RightBumper => ("RB", "R1"),
            Self::LeftTrigger => ("LT", "L2"),
            Self::RightTrigger => ("RT", "R2"),
            Self::View => ("View", "Create"),
            Self::Menu => ("Menu", "Options"),
            Self::LeftStick => ("L3", "L3"),
            Self::RightStick => ("R3", "R3"),
            Self::DPadUp => ("D-pad up", "D-pad up"),
            Self::DPadDown => ("D-pad down", "D-pad down"),
            Self::DPadLeft => ("D-pad left", "D-pad left"),
            Self::DPadRight => ("D-pad right", "D-pad right"),
        };
        match kind {
            PadKind::Xbox => xbox,
            PadKind::PlayStation => playstation,
        }
    }

    const fn gilrs(self) -> gilrs::Button {
        match self {
            Self::South => gilrs::Button::South,
            Self::East => gilrs::Button::East,
            Self::West => gilrs::Button::West,
            Self::North => gilrs::Button::North,
            Self::LeftBumper => gilrs::Button::LeftTrigger,
            Self::RightBumper => gilrs::Button::RightTrigger,
            Self::LeftTrigger => gilrs::Button::LeftTrigger2,
            Self::RightTrigger => gilrs::Button::RightTrigger2,
            Self::View => gilrs::Button::Select,
            Self::Menu => gilrs::Button::Start,
            Self::LeftStick => gilrs::Button::LeftThumb,
            Self::RightStick => gilrs::Button::RightThumb,
            Self::DPadUp => gilrs::Button::DPadUp,
            Self::DPadDown => gilrs::Button::DPadDown,
            Self::DPadLeft => gilrs::Button::DPadLeft,
            Self::DPadRight => gilrs::Button::DPadRight,
        }
    }
}

/// Which drawing and which button names a pad gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum PadKind {
    #[default]
    Xbox,
    PlayStation,
}

/// Sony's USB vendor id, which every DualShock and DualSense reports.
const SONY_VENDOR: u16 = 0x054C;

impl PadKind {
    /// The kind a pad resembles, from its vendor and its name. Anything that
    /// is not recognisably Sony is drawn as an Xbox pad, which is the layout
    /// most other pads copy.
    #[must_use]
    pub fn detect(name: &str, vendor: Option<u16>) -> Self {
        if vendor == Some(SONY_VENDOR) {
            return Self::PlayStation;
        }
        let name = name.to_ascii_lowercase();
        if [
            "dualsense",
            "dualshock",
            "playstation",
            "ps4",
            "ps5",
            "sony",
        ]
        .iter()
        .any(|word| name.contains(word))
        {
            Self::PlayStation
        } else {
            Self::Xbox
        }
    }
}

/// One frame of the active pad, whatever it is and wherever it came from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PadState {
    pub connected: bool,
    /// Every digital button, indexed by [`PadButton::index`]. The triggers
    /// are here too, as their own digital reading where the pad has one.
    pub buttons: [bool; BUTTON_COUNT],
    /// `[x, y]`, `-1..=1`, right and **up** positive.
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// Left then right, `0..=1`.
    pub triggers: [f32; 2],
    pub name: String,
    pub kind: PadKind,
    /// **Read from the VR hand controllers** ([`Self::from_xr`]): their
    /// triggers are each hand's laser click in the VR shell, so the shell's
    /// jump between panels takes no trigger of theirs.
    pub hands: bool,
}

impl PadState {
    /// Whether a button is held; a trigger is held past [`TRIGGER_HELD`].
    #[must_use]
    pub fn held(&self, button: PadButton) -> bool {
        self.held_past(button, TRIGGER_HELD)
    }

    /// Whether a button is held, a trigger counting past `threshold`.
    #[must_use]
    pub fn held_past(&self, button: PadButton, threshold: f32) -> bool {
        let digital = self.buttons[button.index()];
        match button {
            PadButton::LeftTrigger => digital || self.triggers[0] > threshold,
            PadButton::RightTrigger => digital || self.triggers[1] > threshold,
            _ => digital,
        }
    }

    /// Whether a button went down between `before` and this frame.
    #[must_use]
    pub fn pressed(&self, before: &Self, button: PadButton) -> bool {
        self.held(button) && !before.held(button)
    }
}

/// How far a stick or a trigger has to move for its pad to take over as the
/// active one, as a `gilrs` axis event must.
const TAKES_OVER: f32 = 0.5;

/// **A source of pad readings besides `gilrs`**, read once a frame with it.
pub trait PadSource {
    /// This frame's reading; nothing to read is a disconnected pad.
    fn poll(&mut self) -> PadState;

    /// Its connection lines since the last call, for the notice bar.
    fn take_notices(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Its motors, heavy then light, as [`set_rumble`] has them; a source
    /// without any takes nothing.
    fn rumble(&mut self, levels: [f32; 2]) {
        let _ = levels;
    }
}

/// The open device: `gilrs`, and which of its pads is the active one.
pub struct Device {
    gilrs: Option<gilrs::Gilrs>,
    active: Option<gilrs::GamepadId>,
    log: bool,
    notices: Vec<String>,
    /// The active pad's two motors, while it has them; see [`set_rumble`].
    motors: Option<Motors>,
    /// The second source, and whether it is the active pad.
    second: Option<Box<dyn PadSource>>,
    second_active: bool,
}

/// **Two effects that never end**, one on each motor at full magnitude, whose
/// gains are the rumble's levels: `gilrs` mixes on its own thread, so a
/// frame's work is two gain changes, and only when a level moved.
struct Motors {
    pad: gilrs::GamepadId,
    heavy: gilrs::ff::Effect,
    light: gilrs::ff::Effect,
    levels: [f32; 2],
}

impl Motors {
    /// The motors of `pad`, or `None` for a pad without force feedback.
    fn open(gilrs: &mut gilrs::Gilrs, pad: gilrs::GamepadId) -> Option<Self> {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder};
        if !gilrs.connected_gamepad(pad)?.is_ff_supported() {
            return None;
        }
        let mut motor = |kind| {
            let effect = EffectBuilder::new()
                .add_effect(BaseEffect {
                    kind,
                    ..BaseEffect::default()
                })
                .gamepads(&[pad])
                .gain(0.0)
                .finish(gilrs)
                .ok()?;
            effect.play().ok()?;
            Some(effect)
        };
        Some(Self {
            pad,
            heavy: motor(BaseEffectType::Strong {
                magnitude: u16::MAX,
            })?,
            light: motor(BaseEffectType::Weak {
                magnitude: u16::MAX,
            })?,
            levels: [0.0; 2],
        })
    }

    fn set(&mut self, levels: [f32; 2]) {
        for (index, effect) in [&self.heavy, &self.light].into_iter().enumerate() {
            if (levels[index] - self.levels[index]).abs() > 0.004 || levels[index] == 0.0 {
                let _ = effect.set_gain(levels[index]);
            }
        }
        self.levels = levels;
    }
}

impl Device {
    fn open() -> Self {
        // A test never opens the device: the machine running it may have a
        // pad plugged in, and a test must not read it.
        let gilrs =
            if cfg!(test) || std::env::var("MERCS_PAD").is_ok_and(|value| value.trim() == "off") {
                None
            } else {
                match gilrs::Gilrs::new() {
                    Ok(gilrs) => Some(gilrs),
                    // A platform `gilrs` does not support hands back an inert
                    // context; keep it, and it simply reports nothing.
                    Err(gilrs::Error::NotImplemented(gilrs)) => Some(gilrs),
                    Err(error) => {
                        eprintln!("pad: no controller support: {error}");
                        None
                    }
                }
            };
        let active = gilrs.as_ref().and_then(|gilrs| {
            gilrs
                .gamepads()
                .find(|(_, pad)| !flight_device(pad))
                .map(|(id, _)| id)
        });
        let mut device = Self {
            gilrs,
            active,
            log: std::env::var("MERCS_PAD_LOG").is_ok_and(|value| value.trim() == "1"),
            notices: Vec::new(),
            motors: None,
            second: None,
            second_active: false,
        };
        if let Some(name) = device.active_name() {
            device.notice(format!("Controller: {name}"));
        }
        device
    }

    fn active_name(&self) -> Option<String> {
        let gilrs = self.gilrs.as_ref()?;
        let id = self.active?;
        Some(gilrs.gamepad(id).name().to_owned())
    }

    /// Drive the active pad's motors, the other source's kept still.
    fn rumble(&mut self, levels: [f32; 2]) {
        let (first, second) = if self.second_active {
            ([0.0; 2], levels)
        } else {
            (levels, [0.0; 2])
        };
        if let Some(source) = self.second.as_mut() {
            source.rumble(second);
        }
        self.rumble_gilrs(first);
    }

    /// Drive the active `gilrs` pad's motors; a pad that changed hands leaves
    /// its motors still and the new one takes them up.
    fn rumble_gilrs(&mut self, levels: [f32; 2]) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };
        if self.motors.as_ref().map(|m| m.pad) != self.active {
            if let Some(mut old) = self.motors.take() {
                old.set([0.0; 2]);
            }
            let wanted = levels.iter().any(|level| *level > 0.0);
            if let (Some(pad), true) = (self.active, wanted) {
                self.motors = Motors::open(gilrs, pad);
            }
        }
        if let Some(motors) = self.motors.as_mut() {
            motors.set(levels.map(|level| level.clamp(0.0, 1.0)));
        }
    }

    fn notice(&mut self, line: String) {
        println!("pad: {line}");
        self.notices.push(line);
    }

    /// Read both sources and hand on the active one.
    fn poll(&mut self) -> PadState {
        let first = self.poll_gilrs();
        let Some(source) = self.second.as_mut() else {
            return first;
        };
        // The stall instrument (B7): `gilrs` read, the second source next.
        crate::vr_stall::mark(crate::vr_stall::Mark::PadSecond);
        let second = source.poll();
        for line in source.take_notices() {
            self.notice(line);
        }
        self.second_active = second_is_active(self.second_active, &first, &second);
        if self.second_active { second } else { first }
    }

    /// Take every waiting event, follow connections, and read the active pad.
    fn poll_gilrs(&mut self) -> PadState {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return PadState::default();
        };
        let mut lines = Vec::new();
        while let Some(gilrs::Event { id, event, .. }) = gilrs.next_event() {
            if self.log {
                println!("pad: {id} {event:?}");
            }
            // **A flight device is not a pad** (ADR 0110): `gilrs` lists
            // every joystick, and one the flight devices read never takes
            // the pad over (nor is it said as a controller).
            if gilrs
                .connected_gamepad(id)
                .is_some_and(|pad| flight_device(&pad))
            {
                if self.active == Some(id) {
                    self.active = None;
                }
                continue;
            }
            match event {
                gilrs::EventType::Connected => {
                    lines.push(format!(
                        "Controller connected: {}",
                        gilrs.gamepad(id).name()
                    ));
                    self.active.get_or_insert(id);
                }
                gilrs::EventType::Disconnected => {
                    lines.push(format!(
                        "Controller disconnected: {}",
                        gilrs.gamepad(id).name()
                    ));
                    if self.active == Some(id) {
                        self.active = gilrs
                            .gamepads()
                            .find(|(other, _)| *other != id)
                            .map(|(other, _)| other);
                    }
                }
                gilrs::EventType::ButtonPressed(..) => self.active = Some(id),
                gilrs::EventType::AxisChanged(_, value, _) if value.abs() > TAKES_OVER => {
                    self.active = Some(id);
                }
                _ => {}
            }
        }
        let state = self.active.map(|id| snapshot(&gilrs.gamepad(id)));
        for line in lines {
            self.notice(line);
        }
        state.unwrap_or_default()
    }
}

/// Whether the flight devices read `pad` (ADR 0110), by its vendor and
/// product, so the pad leaves it to them.
fn flight_device(pad: &gilrs::Gamepad<'_>) -> bool {
    crate::devices::live::reads(pad.vendor_id(), pad.product_id(), pad.name())
}

fn snapshot(gamepad: &gilrs::Gamepad<'_>) -> PadState {
    if !gamepad.is_connected() {
        return PadState::default();
    }
    let mut buttons = [false; BUTTON_COUNT];
    for button in PadButton::ALL {
        buttons[button.index()] = gamepad.is_pressed(button.gilrs());
    }
    // **A D-pad can arrive as a hat**, two axes rather than four buttons,
    // depending on the pad and the backend; either reading counts.
    let hat_x = gamepad.value(gilrs::Axis::DPadX);
    let hat_y = gamepad.value(gilrs::Axis::DPadY);
    buttons[PadButton::DPadLeft.index()] |= hat_x < -0.5;
    buttons[PadButton::DPadRight.index()] |= hat_x > 0.5;
    buttons[PadButton::DPadUp.index()] |= hat_y > 0.5;
    buttons[PadButton::DPadDown.index()] |= hat_y < -0.5;
    // **And a trigger as a button with a value, or as an axis.** Its pull
    // alone says whether it is held, against the player's threshold, so
    // `gilrs`'s own digital reading is set aside; a trigger with no value
    // pressed reads fully pulled.
    let trigger = |button: gilrs::Button, axis: gilrs::Axis| {
        let pulled = gamepad.button_data(button).map_or(0.0, |data| data.value());
        let pulled = pulled.max(gamepad.value(axis)).clamp(0.0, 1.0);
        if pulled == 0.0 && gamepad.is_pressed(button) {
            1.0
        } else {
            pulled
        }
    };
    buttons[PadButton::LeftTrigger.index()] = false;
    buttons[PadButton::RightTrigger.index()] = false;
    let name = gamepad.name().to_owned();
    PadState {
        connected: true,
        buttons,
        left: [
            gamepad.value(gilrs::Axis::LeftStickX),
            gamepad.value(gilrs::Axis::LeftStickY),
        ],
        right: [
            gamepad.value(gilrs::Axis::RightStickX),
            gamepad.value(gilrs::Axis::RightStickY),
        ],
        triggers: [
            trigger(gilrs::Button::LeftTrigger2, gilrs::Axis::LeftZ),
            trigger(gilrs::Button::RightTrigger2, gilrs::Axis::RightZ),
        ],
        kind: PadKind::detect(&name, gamepad.vendor_id()),
        name,
        hands: false,
    }
}

/// Whether a pad is being used this frame: a button held, or a stick or a
/// trigger past [`TAKES_OVER`].
fn shows_input(state: &PadState) -> bool {
    state.buttons.iter().any(|held| *held)
        || state
            .left
            .iter()
            .chain(&state.right)
            .any(|axis| axis.abs() > TAKES_OVER)
        || state.triggers.iter().any(|pull| *pull > TAKES_OVER)
}

/// **Which of the two sources is the active pad**, by this module's rule
/// for pads: the one that last sent input. A connected source is preferred
/// to a disconnected one; between two connected, the active one keeps the
/// pad while it is in use, and the other takes it when it is used and the
/// active one is not.
fn second_is_active(was: bool, first: &PadState, second: &PadState) -> bool {
    match (first.connected, second.connected) {
        (true, false) => false,
        (false, true) => true,
        (false, false) => was,
        (true, true) => {
            let (active, other) = if was {
                (second, first)
            } else {
                (first, second)
            };
            if !shows_input(active) && shows_input(other) {
                !was
            } else {
                was
            }
        }
    }
}

/// The client's button for each of `mercs_xr`'s, which share their names
/// and their order.
pub(crate) const fn from_xr_button(button: mercs_xr::input::GamepadButton) -> PadButton {
    use mercs_xr::input::GamepadButton as Xr;
    match button {
        Xr::South => PadButton::South,
        Xr::East => PadButton::East,
        Xr::West => PadButton::West,
        Xr::North => PadButton::North,
        Xr::LeftBumper => PadButton::LeftBumper,
        Xr::RightBumper => PadButton::RightBumper,
        Xr::LeftTrigger => PadButton::LeftTrigger,
        Xr::RightTrigger => PadButton::RightTrigger,
        Xr::View => PadButton::View,
        Xr::Menu => PadButton::Menu,
        Xr::LeftStick => PadButton::LeftStick,
        Xr::RightStick => PadButton::RightStick,
        Xr::DPadUp => PadButton::DPadUp,
        Xr::DPadDown => PadButton::DPadDown,
        Xr::DPadLeft => PadButton::DPadLeft,
        Xr::DPadRight => PadButton::DPadRight,
    }
}

impl PadState {
    /// The VR controllers' reading as a pad's. Their button labels are an
    /// Xbox pad's (A, B, X, Y), so they are named as one.
    #[must_use]
    pub fn from_xr(state: &mercs_xr::input::GamepadState) -> Self {
        if !state.connected {
            return Self::default();
        }
        let mut buttons = [false; BUTTON_COUNT];
        for button in mercs_xr::input::GamepadButton::ALL {
            buttons[from_xr_button(button).index()] = state.held(button);
        }
        let name = state
            .profile
            .and_then(mercs_xr::input::profile)
            .map_or("VR controllers", |profile| profile.name);
        Self {
            connected: true,
            buttons,
            left: state.left,
            right: state.right,
            triggers: state.triggers,
            name: name.to_owned(),
            kind: PadKind::Xbox,
            hands: true,
        }
    }
}

/// **The VR controllers as a second source**: the session's action state
/// each frame, through a `mercs_xr` scheme ([`mercs_xr::input::Scheme`]),
/// with a pull that stands for a button (a grip as a bumper, a trackpad's
/// press) counting past [`TRIGGER_HELD`] as a trigger does.
///
/// The VR flight installs it over the session's reader as the session is
/// created (`vr_frames`, `OpenXrLoop::attach_controllers`) and takes it away
/// before the session goes:
///
/// ```ignore
/// let (_tables, reader) = pacer.attach_controllers()?;
/// pad::set_second_source(Some(Box::new(pad::XrPad::new(reader))));
/// ```
pub struct XrPad<R> {
    reader: R,
    mapper: mercs_xr::input::Mapper,
    /// The name it was last connected under, for the notice bar.
    connected: Option<String>,
    notices: Vec<String>,
    /// The head's recentre was held last frame (V4): it acts on the press.
    recentre_held: bool,
}

impl<R: mercs_xr::input::ActionReader> XrPad<R> {
    /// The scheme and chord window the levers name (`MERCS_VR_SCHEME`,
    /// `MERCS_VR_CHORD_MS`), or the defaults; a lever that does not read
    /// says so on the notice bar.
    pub fn new(reader: R) -> Self {
        let settings = mercs_xr::input::Settings::from_env();
        let mut pad = Self::with_mapper(
            reader,
            mercs_xr::input::Mapper::from_settings(&settings, TRIGGER_HELD),
        );
        pad.notices.extend(settings.warnings);
        pad
    }

    /// One scheme, whatever the levers say (the tests' scripted sessions).
    #[cfg(test)]
    pub fn with_scheme(reader: R, scheme: mercs_xr::input::Scheme) -> Self {
        Self::with_mapper(reader, mercs_xr::input::Mapper::new(scheme, TRIGGER_HELD))
    }

    /// The scheme's lever word, for a log.
    #[must_use]
    pub fn scheme_name(&self) -> &'static str {
        self.mapper.scheme().name()
    }

    fn with_mapper(reader: R, mapper: mercs_xr::input::Mapper) -> Self {
        Self {
            reader,
            mapper,
            connected: None,
            notices: Vec::new(),
            recentre_held: false,
        }
    }
}

impl<R: mercs_xr::input::ActionReader> PadSource for XrPad<R> {
    fn poll(&mut self) -> PadState {
        let snapshot = self.reader.read();
        let mapped = self.mapper.map(&snapshot);
        // **The head's recentre** (V4), on its press: not a pad button, so
        // it goes to the VR frames rather than into the pad's state.
        if mapped.recentre && !self.recentre_held {
            crate::vr_head::request_recentre(crate::vr_head::Recentre::Action);
        }
        self.recentre_held = mapped.recentre;
        let state = PadState::from_xr(&mapped);
        let now = state.connected.then(|| state.name.clone());
        if now != self.connected {
            if let Some(name) = &self.connected {
                self.notices
                    .push(format!("Controller disconnected: {name}"));
            }
            if let Some(name) = &now {
                self.notices.push(format!(
                    "Controller connected: {name}, the {} scheme",
                    self.mapper.scheme().name()
                ));
            }
            self.connected = now;
        }
        state
    }

    fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }
}

thread_local! {
    /// Opened on first use and kept for the process, on the main thread,
    /// which both the shell's loop and the flight's run on. `gilrs` is not
    /// `Send`, and one handle serves every loop the window passes through.
    static DEVICE: RefCell<Option<Device>> = const { RefCell::new(None) };
}

/// Drop the shared controller while worker threads can still finish. Windows
/// process teardown terminates workers before TLS destructors run, too late
/// for the WGI backend's Drop to signal and join its polling thread.
/// Keep this guard in main's stack frame, across every shell/flight handover.
pub struct ShutdownGuard;

impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        let device = DEVICE.with(|slot| slot.borrow_mut().take());
        drop(device);
        // The flight devices' library too (ADR 0110), on the same grounds.
        crate::devices::live::shut_down();
    }
}

/// This frame's reading of the active pad. A machine with no pad, or with
/// the device off, reads a disconnected, centred pad.
pub fn poll() -> PadState {
    DEVICE.with(|device| device.borrow_mut().get_or_insert_with(Device::open).poll())
}

/// **Whether a pad is connected**, from the library's list as it stands,
/// reading no event (so no press is taken from [`poll`]): a pad the flight
/// devices read is not one. Enhanced's choice of the flight devices' profiles
/// asks (devices-p4b: a pad throttles, so pedals take no toes).
#[must_use]
pub fn connected() -> bool {
    DEVICE.with(|device| {
        let mut device = device.borrow_mut();
        let device = device.get_or_insert_with(Device::open);
        device.second_active
            || device.gilrs.as_ref().is_some_and(|gilrs| {
                gilrs
                    .gamepads()
                    .any(|(_, pad)| pad.is_connected() && !flight_device(&pad))
            })
    })
}

/// **Drive the active pad's two motors**, heavy then light, `0..=1`, until
/// the next call; `[0.0, 0.0]` is still. A pad without force feedback, or
/// no pad, takes nothing. See `crate::rumble` for what sets them.
pub fn set_rumble(levels: [f32; 2]) {
    DEVICE.with(|device| {
        if let Some(device) = device.borrow_mut().as_mut() {
            device.rumble(levels);
        }
    });
}

/// **Install the second source**, or take it away with `None`: from the next
/// [`poll`] it is read beside `gilrs`, and whichever was last used is the pad.
pub fn set_second_source(source: Option<Box<dyn PadSource>>) {
    DEVICE.with(|device| {
        let mut device = device.borrow_mut();
        let device = device.get_or_insert_with(Device::open);
        if let Some(mut old) = std::mem::replace(&mut device.second, source) {
            old.rumble([0.0; 2]);
        }
        device.second_active = false;
    });
}

/// The connection lines since the last call, for a notice bar.
pub fn take_notices() -> Vec<String> {
    DEVICE.with(|device| {
        device
            .borrow_mut()
            .as_mut()
            .map(|device| std::mem::take(&mut device.notices))
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_takes_the_device_before_thread_local_teardown() {
        {
            let _shutdown = ShutdownGuard;
            poll();
            assert!(DEVICE.with(|slot| slot.borrow().is_some()));
        }
        assert!(DEVICE.with(|slot| slot.borrow().is_none()));
        drop(ShutdownGuard); // Also safe when the device was never opened.
    }

    #[test]
    fn sony_pads_are_drawn_as_playstation_pads() {
        assert_eq!(
            PadKind::detect("Anything", Some(0x054C)),
            PadKind::PlayStation
        );
        assert_eq!(
            PadKind::detect("DualSense Wireless Controller", None),
            PadKind::PlayStation
        );
        assert_eq!(
            PadKind::detect("Xbox Wireless Controller", Some(0x045E)),
            PadKind::Xbox
        );
        assert_eq!(PadKind::detect("8BitDo Pro 2", None), PadKind::Xbox);
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_pad_state_reads_triggers_and_edges() {
        // a_trigger_is_held_past_half_even_without_a_digital_reading
        {
            let mut state = PadState::default();
            state.triggers[1] = 0.6;
            assert!(
                state.held(PadButton::RightTrigger),
                "a_trigger_is_held_past_half_even_without_a_digital_reading"
            );
            assert!(
                !state.held(PadButton::LeftTrigger),
                "a_trigger_is_held_past_half_even_without_a_digital_reading"
            );
            state.triggers[1] = 0.4;
            assert!(
                !state.held(PadButton::RightTrigger),
                "a_trigger_is_held_past_half_even_without_a_digital_reading"
            );
        }
        // a_press_is_an_edge
        {
            let before = PadState::default();
            let mut now = PadState::default();
            now.buttons[PadButton::South.index()] = true;
            assert!(now.pressed(&before, PadButton::South), "a_press_is_an_edge");
            assert!(!now.pressed(&now, PadButton::South), "a_press_is_an_edge");
        }
    }

    #[test]
    fn the_names_follow_the_pad() {
        assert_eq!(PadButton::South.name(PadKind::Xbox), "A");
        assert_eq!(PadButton::South.name(PadKind::PlayStation), "Cross");
        assert_eq!(PadButton::RightTrigger.name(PadKind::PlayStation), "R2");
        for (index, button) in PadButton::ALL.into_iter().enumerate() {
            assert_eq!(button.index(), index);
        }
    }

    mod second_source {
        use super::super::*;
        use crate::pad_bindings::{PadSettings, radial};
        use mercs_xr::input::{
            Action, ActionSnapshot, ActionValue, GamepadButton, Scheme, ScriptedReader,
        };

        fn vr(values: &[(Action, ActionValue)]) -> ActionSnapshot {
            let mut snapshot = ActionSnapshot::connected();
            snapshot.profile = Some("/interaction_profiles/oculus/touch_controller");
            for (action, value) in values {
                snapshot.set(*action, *value).unwrap();
            }
            snapshot
        }

        /// One frame of the VR controllers through the whole seam: the
        /// scripted session, `XrPad` under the plain scheme, and the
        /// device's choice of pad.
        fn through_the_seam(values: &[(Action, ActionValue)]) -> PadState {
            let mut device = Device::open();
            device.second = Some(Box::new(XrPad::with_scheme(
                ScriptedReader::new([vr(values)]),
                Scheme::Pad,
            )));
            device.poll()
        }

        fn using(button: PadButton) -> PadState {
            let mut state = PadState {
                connected: true,
                ..PadState::default()
            };
            state.buttons[button.index()] = true;
            state
        }

        fn idle() -> PadState {
            PadState {
                connected: true,
                ..PadState::default()
            }
        }

        /// **The controllers' recentre asks the head to recentre once a
        /// press** (V4), whatever the scheme, and presses nothing of the
        /// pad: held over three frames it asks once, and again on the next
        /// press.
        #[test]
        fn the_recentre_action_asks_once_a_press() {
            let held = vr(&[(Action::Recentre, ActionValue::Boolean(true))]);
            for scheme in Scheme::ALL {
                let _ = crate::vr_head::take_recentre_request();
                let mut pad = XrPad::with_scheme(
                    ScriptedReader::new([
                        vr(&[]),
                        held.clone(),
                        held.clone(),
                        held.clone(),
                        vr(&[]),
                        held.clone(),
                    ]),
                    scheme,
                );
                let mut asked = Vec::new();
                for _ in 0..6 {
                    let state = pad.poll();
                    assert!(state.connected, "{scheme:?}");
                    assert!(!state.buttons.iter().any(|b| *b), "{scheme:?}");
                    asked.push(crate::vr_head::take_recentre_request().is_some());
                }
                assert_eq!(
                    asked,
                    [false, true, false, false, false, true],
                    "{scheme:?}"
                );
            }
        }

        #[test]
        fn the_buttons_are_the_same_buttons() {
            for button in GamepadButton::ALL {
                let pad = from_xr_button(button);
                assert_eq!(format!("{button:?}"), format!("{pad:?}"));
                assert_eq!(button.index(), pad.index());
            }
        }

        /// Audit step: 2 tests folded into one; each block is one of them, named in its
        /// assertion messages.
        #[test]
        fn the_test_device_reads_no_pad_and_rumbles_the_active_one() {
            // a_test_device_with_no_second_source_reads_no_pad
            {
                assert_eq!(
                    Device::open().poll(),
                    PadState::default(),
                    "a_test_device_with_no_second_source_reads_no_pad"
                );
            }
            // the_rumble_goes_to_the_active_pad
            {
                let seen = std::rc::Rc::new(RefCell::new(Vec::new()));
                let mut device = Device::open();
                device.second = Some(Box::new(Motors(seen.clone())));
                device.rumble([0.7, 0.2]);
                device.poll();
                device.rumble([0.7, 0.2]);
                assert_eq!(
                    *seen.borrow(),
                    [[0.0, 0.0], [0.7, 0.2]],
                    "the_rumble_goes_to_the_active_pad"
                );
            }
        }

        #[test]
        fn the_vr_controllers_fill_the_pad() {
            let state = through_the_seam(&[
                (Action::South, ActionValue::Boolean(true)),
                (Action::Start, ActionValue::Boolean(true)),
                (Action::LeftStick, ActionValue::Vector2([0.0, 1.0])),
                (Action::RightTrigger, ActionValue::Float(0.9)),
            ]);
            assert!(state.connected);
            assert_eq!(state.name, "Oculus Touch controllers");
            assert_eq!(state.kind, PadKind::Xbox);
            assert!(state.hands, "the hands' pad is marked as theirs");
            assert!(state.held(PadButton::South) && state.held(PadButton::Menu));
            assert!(state.held(PadButton::RightTrigger));
            assert!(!state.held(PadButton::LeftTrigger));
            assert_eq!(state.left, [0.0, 1.0]);
        }

        /// Audit step: 3 tests folded into one; each block is one of them, named in its
        /// assertion messages.
        #[test]
        fn the_vr_seam_reads_grips_sticks_and_unknown_profiles() {
            // a_grip_is_a_bumper_past_the_pads_own_threshold
            {
                let grip = |pull| {
                    through_the_seam(&[(Action::LeftGrip, ActionValue::Float(pull))])
                        .held(PadButton::LeftBumper)
                };
                assert!(
                    !grip(TRIGGER_HELD),
                    "a_grip_is_a_bumper_past_the_pads_own_threshold"
                );
                assert!(
                    grip(TRIGGER_HELD + 0.01),
                    "a_grip_is_a_bumper_past_the_pads_own_threshold"
                );
            }
            // a_drifting_stick_is_inside_the_bindings_dead_zone
            {
                let settings = PadSettings::default();
                let state = through_the_seam(&[
                    (Action::LeftStick, ActionValue::Vector2([0.05, 0.1])),
                    (Action::RightStick, ActionValue::Vector2([0.6, 0.0])),
                ]);
                // Raw here, as a pad's is; the bindings take the dead zone out.
                assert_eq!(
                    state.left,
                    [0.05, 0.1],
                    "a_drifting_stick_is_inside_the_bindings_dead_zone"
                );
                assert_eq!(
                    radial(state.left, settings.left_dead_zone),
                    [0.0, 0.0],
                    "a_drifting_stick_is_inside_the_bindings_dead_zone"
                );
                assert!(
                    radial(state.right, settings.right_dead_zone)[0] > 0.0,
                    "a_drifting_stick_is_inside_the_bindings_dead_zone"
                );
            }
            // an_unknown_profile_still_reads_as_vr_controllers
            {
                let mut snapshot = vr(&[]);
                snapshot.profile = None;
                let state =
                    PadState::from_xr(&mercs_xr::input::to_gamepad(&snapshot, TRIGGER_HELD));
                assert_eq!(
                    state.name, "VR controllers",
                    "an_unknown_profile_still_reads_as_vr_controllers"
                );
            }
        }

        #[test]
        fn a_trigger_is_judged_by_the_pads_threshold_and_the_players() {
            let state = through_the_seam(&[
                (Action::LeftTrigger, ActionValue::Float(TRIGGER_HELD)),
                (Action::RightTrigger, ActionValue::Float(0.4)),
            ]);
            assert!(!state.held(PadButton::LeftTrigger));
            assert!(!state.held(PadButton::RightTrigger));
            // A player who set the threshold at 0.3 has the right one held.
            assert!(state.held_past(PadButton::RightTrigger, 0.3));
            let state =
                through_the_seam(&[(Action::LeftTrigger, ActionValue::Float(TRIGGER_HELD + 0.01))]);
            assert!(state.held(PadButton::LeftTrigger));
        }

        #[test]
        fn connecting_and_leaving_are_noticed() {
            let mut pad = XrPad::with_scheme(
                ScriptedReader::new([
                    ActionSnapshot::default(),
                    vr(&[]),
                    vr(&[]),
                    ActionSnapshot::default(),
                ]),
                Scheme::Grip,
            );
            pad.poll();
            assert!(pad.take_notices().is_empty());
            pad.poll();
            assert_eq!(
                pad.take_notices(),
                ["Controller connected: Oculus Touch controllers, the grip scheme"]
            );
            pad.poll();
            assert!(pad.take_notices().is_empty());
            assert!(!pad.poll().connected);
            assert_eq!(
                pad.take_notices(),
                ["Controller disconnected: Oculus Touch controllers"]
            );
        }

        #[test]
        fn the_levers_pick_the_scheme_and_say_when_they_do_not_read() {
            let settings = mercs_xr::input::Settings::read(Some("pad"), None);
            assert_eq!(settings.scheme, Scheme::Pad);
            // The default, with the reason on the notice bar.
            let mut pad = XrPad::with_mapper(
                ScriptedReader::new([vr(&[])]),
                mercs_xr::input::Mapper::new(Scheme::Grip, TRIGGER_HELD),
            );
            pad.notices
                .extend(mercs_xr::input::Settings::read(Some("nope"), None).warnings);
            pad.poll();
            let notices = pad.take_notices();
            assert!(notices[0].contains("MERCS_VR_SCHEME=nope"), "{notices:?}");
            assert!(notices[1].ends_with("the grip scheme"), "{notices:?}");
        }

        #[test]
        fn the_pad_last_used_is_the_active_one() {
            let off = PadState::default();
            // A connected source wins over a disconnected one.
            assert!(second_is_active(false, &off, &idle()));
            assert!(!second_is_active(true, &idle(), &off));
            assert!(second_is_active(true, &off, &off));
            // Between two connected, the active one keeps the pad while it
            // is used, and the other takes it when it alone is used.
            assert!(!second_is_active(false, &idle(), &idle()));
            assert!(second_is_active(false, &idle(), &using(PadButton::South)));
            assert!(!second_is_active(
                false,
                &using(PadButton::East),
                &using(PadButton::South)
            ));
            assert!(!second_is_active(true, &using(PadButton::East), &idle()));
            assert!(second_is_active(true, &idle(), &idle()));
            // A stick or a trigger takes over past the gilrs axis rule.
            let mut stick = idle();
            stick.right = [0.0, -0.6];
            assert!(second_is_active(false, &idle(), &stick));
            stick.right = [0.0, -0.4];
            assert!(!second_is_active(false, &idle(), &stick));
            let mut trigger = idle();
            trigger.triggers = [0.0, 0.6];
            assert!(!second_is_active(true, &trigger, &idle()));
        }

        #[test]
        fn the_seam_lets_go_when_the_headset_comes_off() {
            let mut device = Device::open();
            device.second = Some(Box::new(XrPad::with_scheme(
                ScriptedReader::new([
                    vr(&[(Action::West, ActionValue::Boolean(true))]),
                    ActionSnapshot::default(),
                ]),
                Scheme::Pad,
            )));
            assert!(device.poll().held(PadButton::West));
            assert!(device.second_active);
            // The headset comes off: the session unfocuses and the pad reads
            // disconnected, with nothing left held. (With a `gilrs` pad
            // connected that pad would take over; a test opens none.)
            assert_eq!(device.poll(), PadState::default());
        }

        #[test]
        fn installing_through_the_thread_local_reaches_poll() {
            set_second_source(Some(Box::new(XrPad::with_scheme(
                ScriptedReader::new([vr(&[(Action::North, ActionValue::Boolean(true))])]),
                Scheme::Pad,
            ))));
            assert!(poll().held(PadButton::North));
            assert_eq!(
                take_notices(),
                ["Controller connected: Oculus Touch controllers, the pad scheme"]
            );
            set_second_source(None);
            assert_eq!(poll(), PadState::default());
        }

        /// A scripted session whose clock moves a frame each read.
        fn session(frames: &[&[(Action, ActionValue)]]) -> ScriptedReader {
            ScriptedReader::new(frames.iter().enumerate().map(|(index, values)| {
                let mut snapshot = vr(values);
                snapshot.time = index as f64 / 90.0;
                snapshot
            }))
        }

        /// **The default scheme on Touch, through the pad's own bindings**:
        /// X and Y together held with R3 open the Command Computer (View +
        /// R3), and the left grip held with the left stick flicked steps it
        /// (the D-pad); the grip and the trigger together fire group 4.
        #[test]
        fn touch_reaches_the_command_computer_and_the_fourth_group() {
            use crate::pad_bindings::{Controls, MenuNav, MenuRepeat, ModifierHold, PadAction};
            let on = ActionValue::Boolean(true);
            let pull = ActionValue::Float(1.0);
            let x_y = [(Action::West, on), (Action::North, on)];
            let x_y_r3 = [x_y[0], x_y[1], (Action::RightStickClick, on)];
            let grip = [(Action::LeftGrip, pull)];
            let grip_flick = [
                (Action::LeftGrip, pull),
                (Action::LeftStick, ActionValue::Vector2([0.0, -1.0])),
            ];
            let grip_trigger = [(Action::LeftGrip, pull), (Action::LeftTrigger, pull)];
            let mut pad = XrPad::with_scheme(
                session(&[&x_y, &x_y_r3, &[], &grip, &grip_flick, &grip, &grip_trigger]),
                Scheme::Grip,
            );
            let controls = Controls::default();
            let mut hold = ModifierHold::default();
            let mut before = PadState::default();
            let mut frames = Vec::new();
            for _ in 0..7 {
                let now = pad.poll();
                frames.push((
                    controls.frame(&now, &before, &mut hold, 1.0 / 90.0),
                    now.clone(),
                ));
                before = now;
            }
            assert_eq!(frames[1].0.pressed, [PadAction::CommandComputer]);
            // The flick is the D-pad's down, which the open Command Computer
            // takes as a step down.
            let mut repeat = MenuRepeat::default();
            assert_eq!(
                repeat.dpad_steps(&frames[4].1, &frames[3].1, 1.0 / 90.0),
                [MenuNav::Down]
            );
            assert!(frames[6].0.groups[3], "group 4 on the grip and trigger");
            assert!(!frames[6].0.groups[1], "and not group 2");
            // Nothing else fired on the way.
            assert!(frames.iter().all(|(frame, _)| !frame.groups[0]));
        }

        /// A source that records its motors.
        struct Motors(std::rc::Rc<RefCell<Vec<[f32; 2]>>>);

        impl PadSource for Motors {
            fn poll(&mut self) -> PadState {
                using(PadButton::South)
            }

            fn rumble(&mut self, levels: [f32; 2]) {
                self.0.borrow_mut().push(levels);
            }
        }
    }
}
