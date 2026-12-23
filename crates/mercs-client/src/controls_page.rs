//! **The Controls page's state**, in Options (ADR 0034): the bindings being
//! edited, the action waiting for a button, and the pad the page shows; and
//! its **FLIGHT DEVICES** half (ADR 0110, phase 3; [`Flight`]): the sticks,
//! throttles and pedals connected or remembered, the control being bound by
//! moving it, a control already bound asked about, an axis's range being
//! learned, each binding's settings, and the profiles applied, saved, loaded
//! and exported. Every rule is here and tested without a window;
//! `devices_page.rs` draws it.
//!
//! Kept on the main thread beside the pad device rather than threaded through
//! the shell's screens, which every caller of `screens::draw` would otherwise
//! have to carry. The shell's loop feeds it the pad and the flight devices
//! each frame ([`Page::take_pad`], [`Page::take_devices`]); the Options
//! screen draws it. A desk nobody sits at drives it with [`PageScript`].

use std::cell::RefCell;
use std::path::PathBuf;

use crate::devices::DeviceSnapshot;
use crate::devices::bindings::{
    Action, AxisTarget, Binding, Control, HatDirection, JetAction, LEVER_DEAD_ZONE, LookAction,
    Mode, Source,
};
use crate::devices::profiles::Profile;
use crate::devices::script::Script;
use crate::pad::{PadButton, PadKind, PadState};
use crate::pad_art::Spot;
use crate::pad_bindings::{Controls, KnownDevice, Layer, MODIFIER, PadAction};

/// How a binding's control moves its action, where the action's name does
/// not say it.
#[must_use]
pub fn mode_word(binding: &crate::devices::bindings::Binding) -> &'static str {
    match (binding.control, binding.mode) {
        (crate::devices::bindings::Control::Axis(_), crate::devices::bindings::Mode::Rate) => {
            " (rate)"
        }
        (crate::devices::bindings::Control::Axis(_), crate::devices::bindings::Mode::Absolute)
            if binding.is_lever() =>
        {
            if binding.shape.reverse_below.is_some() {
                " (lever, reverse zone)"
            } else {
                " (lever)"
            }
        }
        (crate::devices::bindings::Control::Axis(_), crate::devices::bindings::Mode::Absolute) => {
            " (absolute)"
        }
        (_, crate::devices::bindings::Mode::Buttons) if binding.step.is_some() => " (steps)",
        (_, crate::devices::bindings::Mode::Buttons) => " (held, moves it)",
        _ => "",
    }
}

#[derive(Debug, Default)]
pub struct Page {
    pub open: bool,
    pub keyboard_mouse: crate::keyboard_mouse::Editor,
    pub controls: Controls,
    /// The action waiting for the next button pressed.
    pub capturing: Option<PadAction>,
    /// Whether the modifier went down while waiting: the next button then
    /// takes the action on the second layer, and the modifier let go alone
    /// takes it as its tap.
    capture_modifier: bool,
    /// The layer the drawing shows, picked on the page; holding the
    /// modifier shows the second whatever is picked.
    pub layer: Layer,
    /// The pad as the shell last read it.
    pub pad: PadState,
    /// The drawing picked by hand; otherwise the connected pad's.
    pub shown: Option<PadKind>,
    /// The last save's outcome, for the page's footer.
    pub status: Option<String>,
    /// **The flight devices' half of the page** (ADR 0110, phase 3).
    pub flight: Flight,
    /// **The Head tracking row's address field** (ADR 0170).
    pub head: crate::head_look::AddressField,
}

/// Which half of the page is shown: the pad's, or the flight devices'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum View {
    #[default]
    Controller,
    FlightDevices,
    KeyboardMouse,
}

/// **The flight devices' half of the page**: the devices as the shell last
/// read them, the device picked, the binding whose settings are open, and
/// what waits for the player (a control to move, an answer, a range).
#[derive(Debug, Default)]
pub struct Flight {
    pub view: View,
    /// The devices this pass: the live ones, and the script's under
    /// `MERCS_INPUT_SCRIPT`.
    pub devices: Vec<DeviceSnapshot>,
    /// The device picked, by identity.
    pub selected: Option<String>,
    /// The binding whose settings are open, by its index in the list.
    pub row: Option<usize>,
    /// Waiting for the control the player moves.
    pub capture: Option<Capture>,
    /// A control found already bound, asked about before replacing.
    pub conflict: Option<Conflict>,
    /// An absolute axis's range being learned.
    pub learning: Option<Learning>,
    /// Where the flight's bindings come from, read as the page opens.
    pub source: Option<Source>,
    pub picking: bool,
    pub search: String,
    pub adding: Option<Action>,
    /// The name typed for a saved or exported profile.
    pub profile_name: String,
    /// The folder the controls file and the profiles live in, over the
    /// player's own (a self-test's).
    pub home: Option<PathBuf>,
    /// **A long page grouped** (phase 4, second part): the picked device's
    /// live view folded away, ...
    pub live_folded: bool,
    /// ... its unbound controls hidden from it, ...
    pub bound_only: bool,
    /// ... and each group of its bindings folded, by [`Group::index`].
    pub folded: [bool; 3],
    script: Option<(Script, std::time::Instant)>,
    script_read: bool,
}

/// **A group of a device's bindings on the page**, by the kind of control:
/// a panel's hundred buttons fold away under one line, its axes and hats
/// left in sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Axes,
    Buttons,
    Hats,
}

impl Group {
    pub const ALL: [Self; 3] = [Self::Axes, Self::Buttons, Self::Hats];

    #[must_use]
    pub const fn of(control: Control) -> Self {
        match control {
            Control::Axis(_) => Self::Axes,
            Control::Button(_) => Self::Buttons,
            Control::Hat(..) => Self::Hats,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Axes => "AXES",
            Self::Buttons => "BUTTONS",
            Self::Hats => "HATS",
        }
    }

    fn from_word(word: &str) -> Result<Self, String> {
        match word {
            "axes" => Ok(Self::Axes),
            "buttons" => Ok(Self::Buttons),
            "hats" => Ok(Self::Hats),
            _ => Err(format!("fold: axes, buttons or hats, not {word:?}")),
        }
    }
}

/// **How far an axis has to move to be the one bound**, of its -1..1 from
/// where it was when the wait began: a quarter of its travel, so a noisy
/// pot or a resting hand binds nothing.
pub const MOVE_TO_BIND: f32 = 0.5;
/// A button or a hat pressed counts for this much movement: past any axis.
const PRESSED: f32 = 2.0;
/// A learned range narrower than this (of -1..1) is not kept.
pub const LEAST_RANGE: f32 = 0.5;

/// **Binding by moving**: the action, the binding being moved to another
/// control (else a new one), and the devices as the wait began.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub action: Action,
    pub replacing: Option<usize>,
    start: Vec<DeviceSnapshot>,
}

/// **A control found already bound**: the binding it would make, the one it
/// moves (if any), and those already on the control.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub binding: Binding,
    pub replacing: Option<usize>,
    pub others: Vec<usize>,
}

/// The player's answer to a [`Conflict`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The control does only the new action.
    Replace,
    /// The control does both.
    Both,
    Cancel,
}

/// **An absolute axis's range being learned**: the binding, and the lowest
/// and highest readings since the learning began.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Learning {
    pub index: usize,
    pub low: f32,
    pub high: f32,
}

/// One row of the device list.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub identity: String,
    pub name: String,
    pub connected: bool,
    pub profile: Option<String>,
    pub bindings: usize,
}

/// **Every action a flight device binds**, in the page's order: the axes,
/// the head's, then the pad's.
#[must_use]
pub fn actions() -> Vec<Action> {
    AxisTarget::ALL
        .into_iter()
        .map(Action::Axis)
        .chain(
            LookAction::ALL
                .into_iter()
                .map(|(look, _)| Action::Look(look)),
        )
        .chain(JetAction::ALL.into_iter().map(|(jet, _)| Action::Jet(jet)))
        .chain(PadAction::ALL.into_iter().map(Action::Pad))
        .collect()
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page::default());
}

#[cfg(test)]
thread_local! {
    /// How many times the page saved under test, where [`Page::save`]
    /// writes nothing: a test's proof that a change was saved.
    pub static SAVES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The page, for a moment.
pub fn with<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with(|page| f(&mut page.borrow_mut()))
}

impl Page {
    /// Open with the saved controls.
    pub fn open(&mut self) {
        self.open = true;
        self.keyboard_mouse.reload();
        self.controls = match &self.flight.home {
            Some(home) => Controls::load_from(&home.join("controls.json")),
            None => Controls::load(),
        };
        self.head = crate::head_look::AddressField::of(&self.controls.head);
        self.capturing = None;
        self.status = None;
        self.flight.capture = None;
        self.flight.conflict = None;
        self.flight.learning = None;
        self.flight.picking = false;
        self.flight.row = None;
        self.flight.source = Some(match Source::lever() {
            Some(_) => Source::read().0,
            None => Source::Controls {
                count: self.controls.bindings.len(),
            },
        });
    }

    /// **Whether the page is listening for a control to bind** (BIND,
    /// REBIND: "move the control", or the pad's own button wait), when the
    /// flight devices do not navigate it (ADR 0110, phase 5): the control
    /// moved is the binding, not a step. Learning a range listens to an axis
    /// alone, so the hat and the trigger still reach DONE and SKIP.
    #[must_use]
    pub fn listening(&self) -> bool {
        self.open && (self.capturing.is_some() || self.flight.capture.is_some())
    }

    pub fn close(&mut self) {
        self.open = false;
        self.keyboard_mouse.cancel();
        self.capturing = None;
        self.flight.capture = None;
        self.flight.conflict = None;
        self.flight.learning = None;
    }

    /// **RESET TO DEFAULTS** (the desktop's page and the touch one's): the
    /// default controls, the head tracking field with them, no wait, saved.
    pub fn reset_to_defaults(&mut self) {
        self.controls = Controls::default();
        self.head = crate::head_look::AddressField::of(&self.controls.head);
        self.capturing = None;
        self.save();
    }

    /// Wait for a button for `action`.
    pub fn capture(&mut self, action: PadAction) {
        self.capturing = Some(action);
        self.capture_modifier = false;
    }

    /// The layer the drawing shows now.
    #[must_use]
    pub fn shown_layer(&self) -> Layer {
        if self.pad.connected && self.pad.held(MODIFIER) {
            Layer::Second
        } else {
            self.layer
        }
    }

    /// Where an action is bound, named for the pad shown: `RT`, or
    /// `View + RT` on the second layer.
    #[must_use]
    pub fn binding_text(&self, action: PadAction) -> Option<String> {
        let kind = self.kind();
        self.controls
            .binding_for(action)
            .map(|(layer, button)| match layer {
                Layer::First if button == MODIFIER => format!("{} (tap)", button.name(kind)),
                Layer::First => button.name(kind).to_owned(),
                Layer::Second => format!("{} + {}", MODIFIER.name(kind), button.name(kind)),
            })
    }

    /// The drawing shown: the one picked, else the connected pad's, else Xbox.
    #[must_use]
    pub fn kind(&self) -> PadKind {
        self.shown.unwrap_or(if self.pad.connected {
            self.pad.kind
        } else {
            PadKind::Xbox
        })
    }

    /// Save now, and say where or why not. A test saves nowhere; a page
    /// with a `home` of its own saves there.
    pub fn save(&mut self) {
        if cfg!(test) {
            #[cfg(test)]
            SAVES.with(|saves| saves.set(saves.get() + 1));
            return;
        }
        let saved = match &self.flight.home {
            Some(home) => {
                let path = home.join("controls.json");
                self.controls.save_to(&path).map(|()| path)
            }
            None => self.controls.save(),
        };
        self.status = Some(match saved {
            Ok(path) => format!("Saved to {}", path.display()),
            Err(error) => format!("Not saved: {error}"),
        });
    }

    /// **The pad for this frame.** While an action waits for a button, the
    /// next button pressed takes it and the page keeps the pad's input for
    /// itself; Menu / Options gives up waiting. Returns whether the input
    /// was the page's.
    pub fn take_pad(&mut self, now: &PadState, before: &PadState) -> bool {
        self.pad = now.clone();
        let Some(action) = self.capturing else {
            return false;
        };
        if now.pressed(before, MODIFIER) {
            self.capture_modifier = true;
        }
        let other = PadButton::ALL
            .into_iter()
            .find(|button| *button != MODIFIER && now.pressed(before, *button));
        let target = if self.capture_modifier {
            match other {
                Some(button) => Some((Layer::Second, button)),
                None if !now.held(MODIFIER) => Some((Layer::First, MODIFIER)),
                None => None,
            }
        } else if other == Some(PadButton::Menu) {
            self.capturing = None;
            return true;
        } else {
            other.map(|button| (Layer::First, button))
        };
        if let Some((layer, button)) = target {
            self.capturing = None;
            if self.controls.bind(layer, button, action) {
                self.save();
            } else {
                self.status = Some(format!(
                    "{} gives the second layer; alone it can take a press, not a held action.",
                    MODIFIER.name(self.kind())
                ));
            }
        }
        true
    }

    /// What a button does on the layer shown.
    fn action(&self, button: PadButton) -> &'static str {
        if button == MODIFIER {
            return "Hold: second layer";
        }
        self.controls
            .action(self.shown_layer(), button)
            .map_or("—", PadAction::label)
    }

    /// A callout line naming the button: `A: Target nearest enemy`, or with
    /// the cluster's own word dropped, `Up: Next nav point`.
    fn line(&self, button: PadButton) -> String {
        let name = button.name(self.kind());
        let name = name
            .strip_prefix("D-pad ")
            .map_or(name.to_owned(), |direction| {
                let mut direction = direction.to_owned();
                direction[..1].make_ascii_uppercase();
                direction
            });
        format!("{name}: {}", self.action(button))
    }

    /// A callout's heading and lines, from the live bindings.
    #[must_use]
    pub fn callout_text(&self, spot: Spot) -> (String, Vec<String>) {
        let swap = self.controls.settings.swap_sticks;
        let (left_role, right_role) = if swap {
            ("Torso aim", "Legs and throttle")
        } else {
            ("Legs and throttle", "Torso aim")
        };
        let kind = self.kind();
        let single = |button: PadButton| {
            (
                button.name(kind).to_owned(),
                vec![self.action(button).to_owned()],
            )
        };
        match spot {
            Spot::LeftTrigger => single(PadButton::LeftTrigger),
            Spot::LeftBumper => single(PadButton::LeftBumper),
            Spot::RightTrigger => single(PadButton::RightTrigger),
            Spot::RightBumper => single(PadButton::RightBumper),
            // The modifier: its hold, and on the first layer its tap.
            Spot::View => {
                let mut lines = vec![self.action(MODIFIER).to_owned()];
                if self.shown_layer() == Layer::First
                    && let Some(tap) = self.controls.action(Layer::First, MODIFIER)
                {
                    lines.push(format!("Tap: {}", tap.label()));
                }
                (MODIFIER.name(kind).to_owned(), lines)
            }
            Spot::Menu => single(PadButton::Menu),
            Spot::LeftStick => (
                "Left stick".to_owned(),
                vec![left_role.to_owned(), self.line(PadButton::LeftStick)],
            ),
            Spot::RightStick => (
                "Right stick".to_owned(),
                vec![right_role.to_owned(), self.line(PadButton::RightStick)],
            ),
            Spot::DPad => (
                "D-pad".to_owned(),
                [
                    PadButton::DPadUp,
                    PadButton::DPadDown,
                    PadButton::DPadLeft,
                    PadButton::DPadRight,
                ]
                .into_iter()
                .map(|button| self.line(button))
                .collect(),
            ),
            Spot::Face => (
                "Face buttons".to_owned(),
                [
                    PadButton::North,
                    PadButton::West,
                    PadButton::East,
                    PadButton::South,
                ]
                .into_iter()
                .map(|button| self.line(button))
                .collect(),
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// The flight devices (ADR 0110, phase 3).

/// The folder beside `controls.json` the saved profiles live in.
pub const PROFILES_FOLDER: &str = "device_profiles";
/// The folder beside it an exported profile is written to, to share.
pub const EXPORTS_FOLDER: &str = "device_exports";

impl Flight {
    /// The script's devices now, under `MERCS_INPUT_SCRIPT`, played on the
    /// wall clock from the first look; none without one.
    fn scripted(&mut self) -> Vec<DeviceSnapshot> {
        if !self.script_read {
            self.script_read = true;
            let lever = crate::devices::script::LEVER;
            if let Some(path) = std::env::var_os(lever).filter(|v| !v.is_empty()) {
                match std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|text| Script::parse(&text))
                {
                    Ok(script) => {
                        println!(
                            "controls: {} plays {} device(s) on the Controls page",
                            path.to_string_lossy(),
                            script.devices.len()
                        );
                        self.script = Some((script, std::time::Instant::now()));
                    }
                    Err(error) => eprintln!(
                        "controls: {lever}={} does not read ({error})",
                        path.to_string_lossy()
                    ),
                }
            }
        }
        self.script
            .as_ref()
            .map_or_else(Vec::new, |(script, from)| {
                script.at(from.elapsed().as_secs_f64())
            })
    }
}

/// **The control moved most since `start`**, with the way it moved: a
/// button pressed or a hat pushed (past any axis), else the axis moved
/// furthest, by [`MOVE_TO_BIND`] at least. A device not in `start` is
/// passed over (its first reading is its start).
#[must_use]
pub fn moved_control(
    start: &[DeviceSnapshot],
    now: &[DeviceSnapshot],
) -> Option<(String, Control, f32)> {
    let mut best: Option<(f32, String, Control, f32)> = None;
    let mut offer = |strength: f32, identity: &str, control: Control, sign: f32| {
        if best.as_ref().is_none_or(|b| strength > b.0) {
            best = Some((strength, identity.to_owned(), control, sign));
        }
    };
    for device in now {
        let Some(was) = start.iter().find(|d| d.identity == device.identity) else {
            continue;
        };
        for (i, (v, w)) in device.axes.iter().zip(&was.axes).enumerate() {
            let moved = v - w;
            if moved.abs() >= MOVE_TO_BIND {
                offer(
                    moved.abs(),
                    &device.identity,
                    Control::Axis(i),
                    moved.signum(),
                );
            }
        }
        for (i, (v, w)) in device.buttons.iter().zip(&was.buttons).enumerate() {
            if *v && !*w {
                offer(PRESSED, &device.identity, Control::Button(i), 1.0);
            }
        }
        for (i, (v, w)) in device.hats.iter().zip(&was.hats).enumerate() {
            if let Some(direction) = HatDirection::ALL
                .into_iter()
                .find(|d| d.held_by(*v) && !d.held_by(*w))
            {
                offer(PRESSED, &device.identity, Control::Hat(i, direction), 1.0);
            }
        }
    }
    best.map(|(_, identity, control, sign)| (identity, control, sign))
}

/// **A new binding made by moving**: the action's own mode for the control;
/// the throttle on an axis a lever (absolute, its idle dead zone, inverted
/// when it moved toward SDL's negative end, as a lever pushed forward on
/// most sticks does).
fn fresh_binding(identity: &str, control: Control, action: Action, sign: f32) -> Binding {
    let mut binding = Binding::new(identity, control, action);
    if let (Action::Axis(AxisTarget::Throttle), Control::Axis(_)) = (action, control) {
        binding.mode = Mode::Absolute;
        binding.shape.dead_zone = LEVER_DEAD_ZONE;
        binding.shape.invert = sign < 0.0;
    }
    binding
}

fn same_kind(a: Control, b: Control) -> bool {
    matches!(a, Control::Axis(_)) == matches!(b, Control::Axis(_))
}

/// A profile's name as a file's: letters, digits, spaces, `-` and `_`.
fn file_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    (!cleaned.trim().is_empty()).then(|| format!("{}.json", cleaned.trim()))
}

/// **A profile's file**: the bindings in the hand-edited file's format with
/// the device left as `*`, so it reads as `MERCS_DEVICE_BINDINGS` too.
fn profile_text(bindings: &[Binding]) -> String {
    let entries: Vec<serde_json::Value> = bindings
        .iter()
        .map(|binding| {
            let mut binding = binding.clone();
            binding.device = "*".to_owned();
            serde_json::to_value(binding.entry()).unwrap_or_default()
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "version": crate::devices::bindings::VERSION,
        "bindings": entries,
    }))
    .unwrap_or_default()
}

impl Page {
    /// **The devices for this pass**: the live ones the shell read and the
    /// script's (`MERCS_INPUT_SCRIPT`). While the page waits for a control,
    /// the one moved is bound; while it learns a range, the axis's ends are
    /// kept. Returns whether the page should be drawn again.
    pub fn take_devices(&mut self, live: Vec<DeviceSnapshot>) -> bool {
        let mut now = live;
        now.extend(self.flight.scripted());
        let changed = now != self.flight.devices;
        self.flight.devices = now;
        if !self.open {
            return false;
        }
        let waiting = self.flight.capture.is_some() || self.flight.learning.is_some();
        self.learn();
        self.detect();
        let rows = self.device_rows();
        if self
            .flight
            .selected
            .as_ref()
            .is_none_or(|id| !rows.iter().any(|r| &r.identity == id))
        {
            self.flight.selected = rows.first().map(|r| r.identity.clone());
        }
        (changed || waiting) && self.flight.view == View::FlightDevices
    }

    /// **The device list**: those connected, in the order read, then those
    /// remembered and unplugged.
    #[must_use]
    pub fn device_rows(&self) -> Vec<DeviceRow> {
        let count = |id: &str| {
            self.controls
                .bindings
                .iter()
                .filter(|b| b.names(id))
                .count()
        };
        let known = |id: &str| self.controls.devices.iter().find(|d| d.identity == id);
        let mut rows: Vec<DeviceRow> = self
            .flight
            .devices
            .iter()
            .map(|device| DeviceRow {
                identity: device.identity.clone(),
                name: device.name.clone(),
                connected: true,
                profile: known(&device.identity).and_then(|k| k.profile.clone()),
                bindings: count(&device.identity),
            })
            .collect();
        for device in &self.controls.devices {
            if !rows.iter().any(|r| r.identity == device.identity) {
                rows.push(DeviceRow {
                    identity: device.identity.clone(),
                    name: device.name.clone(),
                    connected: false,
                    profile: device.profile.clone(),
                    bindings: count(&device.identity),
                });
            }
        }
        rows
    }

    /// The device picked, if connected.
    #[must_use]
    pub fn selected_device(&self) -> Option<&DeviceSnapshot> {
        let id = self.flight.selected.as_ref()?;
        self.flight.devices.iter().find(|d| &d.identity == id)
    }

    /// The bindings that name `identity`, by index, **in the page's
    /// order**: its axes', then its buttons', then its hats' (each group
    /// in the list's order), as the page lists them under their groups.
    #[must_use]
    pub fn bindings_of(&self, identity: &str) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.controls.bindings.len())
            .filter(|i| self.controls.bindings[*i].names(identity))
            .collect();
        found.sort_by_key(|i| Group::of(self.controls.bindings[*i].control).index());
        found
    }

    /// **The controls of device `identity` that a binding names**, for the
    /// live view's "bound only": its axes', buttons' and hats' indices.
    #[must_use]
    pub fn bound_controls(&self, identity: &str) -> [Vec<usize>; 3] {
        let mut bound: [Vec<usize>; 3] = Default::default();
        for i in self.bindings_of(identity) {
            let (group, n) = match self.controls.bindings[i].control {
                Control::Axis(n) => (Group::Axes, n),
                Control::Button(n) => (Group::Buttons, n),
                Control::Hat(n, _) => (Group::Hats, n),
            };
            let list = &mut bound[group.index()];
            if !list.contains(&n) {
                list.push(n);
            }
        }
        for list in &mut bound {
            list.sort_unstable();
        }
        bound
    }

    /// **The other bindings on binding `index`'s control** of the same
    /// device: a control bound twice, shown as such. A jet on an axis shares
    /// it by design (it acts only while the jets are held, its two ways the
    /// axis's two ends), so it is no conflict there.
    #[must_use]
    pub fn conflicts_of(&self, index: usize) -> Vec<usize> {
        let Some(binding) = self.controls.bindings.get(index) else {
            return Vec::new();
        };
        let identity = self
            .flight
            .selected
            .clone()
            .unwrap_or_else(|| binding.device.clone());
        let jet_on_axis =
            |b: &Binding| matches!((b.control, b.action), (Control::Axis(_), Action::Jet(_)));
        if jet_on_axis(binding) {
            return Vec::new();
        }
        (0..self.controls.bindings.len())
            .filter(|j| {
                let other = &self.controls.bindings[*j];
                *j != index
                    && other.control == binding.control
                    && other.names(&identity)
                    && !jet_on_axis(other)
            })
            .collect()
    }

    /// A setting changed on the page: saved.
    pub fn save_change(&mut self) {
        self.saved("Changed.");
    }

    /// Save, and say what was done and where it went.
    fn saved(&mut self, said: impl Into<String>) {
        let said = said.into();
        self.save();
        self.status = Some(match self.status.take() {
            Some(saved) if !cfg!(test) => format!("{said} {saved}."),
            _ => said,
        });
    }

    pub fn action_matches(&self) -> Vec<Action> {
        let query = self.flight.search.trim().to_lowercase();
        actions()
            .into_iter()
            .filter(|action| {
                action.label().to_lowercase().contains(&query)
                    || action.name().to_lowercase().contains(&query)
            })
            .collect()
    }

    pub fn choose_action(&mut self, action: Action) {
        self.flight.adding = Some(action);
        self.flight.picking = false;
    }

    /// **Wait for the control the player moves** for `action`, on any
    /// device.
    pub fn bind_by_moving(&mut self, action: Action) {
        self.flight.capture = Some(Capture {
            action,
            replacing: None,
            start: self.flight.devices.clone(),
        });
        self.flight.conflict = None;
        self.flight.learning = None;
        self.status = Some(format!(
            "{} — Press a button, move a hat or move an axis.",
            action.label()
        ));
    }

    /// **Move binding `index` to the next control moved**, its settings
    /// kept where the new control is of its kind.
    pub fn rebind_by_moving(&mut self, index: usize) {
        let Some(action) = self.controls.bindings.get(index).map(|b| b.action) else {
            return;
        };
        self.bind_by_moving(action);
        if let Some(capture) = &mut self.flight.capture {
            capture.replacing = Some(index);
        }
    }

    /// Give up waiting, or learning, or the question.
    pub fn cancel_wait(&mut self) {
        self.flight.capture = None;
        self.flight.conflict = None;
        self.flight.learning = None;
        self.status = Some("Nothing changed.".to_owned());
    }

    fn detect(&mut self) {
        let Some(capture) = &mut self.flight.capture else {
            return;
        };
        // A reconnected lever may have changed position while unplugged.
        capture.start.retain(|old| {
            self.flight
                .devices
                .iter()
                .any(|d| d.identity == old.identity)
        });
        for device in &self.flight.devices {
            if !capture.start.iter().any(|d| d.identity == device.identity) {
                capture.start.push(device.clone());
            }
        }
        // **The wait follows a release** (ADR 0110, phase 5): a button or a
        // hat held as the wait began (the stick's trigger that accepted
        // BIND) is let go in the start once it is let go, so its next press
        // binds; a release itself binds nothing.
        for was in &mut capture.start {
            let Some(now) = self
                .flight
                .devices
                .iter()
                .find(|d| d.identity == was.identity)
            else {
                continue;
            };
            for (w, v) in was.buttons.iter_mut().zip(&now.buttons) {
                *w &= *v;
            }
            for (w, v) in was.hats.iter_mut().zip(&now.hats) {
                if *v == crate::devices::Hat::Centre {
                    *w = crate::devices::Hat::Centre;
                }
            }
        }
        if let Some(found) = moved_control(&capture.start, &self.flight.devices) {
            self.found(found);
        }
    }

    fn device_label<'a>(&'a self, identity: &'a str) -> &'a str {
        self.flight
            .devices
            .iter()
            .find(|d| d.identity == identity)
            .map_or(identity, |d| d.name.as_str())
    }

    fn found(&mut self, (identity, control, sign): (String, Control, f32)) {
        let Some(capture) = self.flight.capture.take() else {
            return;
        };
        let old = capture
            .replacing
            .and_then(|i| self.controls.bindings.get(i).cloned());
        let binding = match old {
            Some(old) if same_kind(old.control, control) => Binding {
                device: identity.clone(),
                control,
                ..old
            },
            _ => fresh_binding(&identity, control, capture.action, sign),
        };
        let others: Vec<usize> = (0..self.controls.bindings.len())
            .filter(|i| {
                let b = &self.controls.bindings[*i];
                Some(*i) != capture.replacing && b.control == control && b.names(&identity)
            })
            .collect();
        if others.is_empty() {
            self.commit(binding, capture.replacing, &[]);
            return;
        }
        let taken: Vec<&str> = others
            .iter()
            .map(|i| self.controls.bindings[*i].action.label())
            .collect();
        self.status = Some(format!(
            "{} · {} already does {}. Add {}?",
            self.device_label(&identity),
            control.label(),
            taken.join(", "),
            capture.action.label()
        ));
        self.flight.conflict = Some(Conflict {
            binding,
            replacing: capture.replacing,
            others,
        });
    }

    /// The player's answer to the question of a control already bound.
    pub fn answer(&mut self, answer: Answer) {
        let Some(conflict) = self.flight.conflict.take() else {
            return;
        };
        match answer {
            Answer::Replace => self.commit(conflict.binding, conflict.replacing, &conflict.others),
            Answer::Both => self.commit(conflict.binding, conflict.replacing, &[]),
            Answer::Cancel => self.status = Some("Nothing bound.".to_owned()),
        }
    }

    /// **The binding made**: put in place of the one it moves or added,
    /// `remove` taken off, the device remembered, and saved; an absolute
    /// axis then asks for its range by moving it end to end.
    fn commit(&mut self, binding: Binding, replacing: Option<usize>, remove: &[usize]) {
        let identity = binding.device.clone();
        let absolute =
            binding.mode == Mode::Absolute && matches!(binding.control, Control::Axis(_));
        let said = format!(
            "Bound {} on {} · {}.",
            binding.action.label(),
            self.device_label(&identity),
            binding.control.label()
        );
        let list = &mut self.controls.bindings;
        let mut index = match replacing {
            Some(i) if i < list.len() => {
                list[i] = binding;
                i
            }
            _ => {
                list.push(binding);
                list.len() - 1
            }
        };
        let mut remove = remove.to_vec();
        remove.sort_unstable();
        for i in remove.into_iter().rev() {
            if i < list.len() && i != index {
                list.remove(i);
                if i < index {
                    index -= 1;
                }
            }
        }
        self.remember(&identity);
        self.flight.conflict = None;
        self.flight.row = Some(index);
        if absolute {
            self.start_learning(index);
            self.saved(format!(
                "{said} {}",
                self.status.as_deref().unwrap_or_default()
            ));
        } else {
            self.saved(said);
        }
    }

    fn remember(&mut self, identity: &str) {
        let snapshot = self.flight.devices.iter().find(|d| d.identity == identity);
        match self
            .controls
            .devices
            .iter_mut()
            .find(|d| d.identity == identity)
        {
            Some(known) => {
                if let Some(snapshot) = snapshot {
                    known.name.clone_from(&snapshot.name);
                }
            }
            None => self.controls.devices.push(KnownDevice {
                identity: identity.to_owned(),
                name: snapshot.map_or_else(|| identity.to_owned(), |s| s.name.clone()),
                kind: snapshot.map_or("unknown", |s| s.kind.name()).to_owned(),
                profile: None,
            }),
        }
    }

    /// Take binding `index` off.
    pub fn clear_binding(&mut self, index: usize) {
        if index >= self.controls.bindings.len() {
            return;
        }
        let gone = self.controls.bindings.remove(index);
        let shift = |slot: &mut Option<usize>| {
            *slot = match *slot {
                Some(i) if i == index => None,
                Some(i) if i > index => Some(i - 1),
                other => other,
            };
        };
        shift(&mut self.flight.row);
        if let Some(learning) = self.flight.learning {
            let mut at = Some(learning.index);
            shift(&mut at);
            self.flight.learning = at.map(|index| Learning { index, ..learning });
        }
        self.saved(format!(
            "Cleared: {} on {}.",
            gone.action.label(),
            gone.control.label()
        ));
    }

    /// The raw reading of binding `index`'s axis on a connected device.
    #[must_use]
    pub fn raw_of(&self, index: usize) -> Option<f32> {
        let binding = self.controls.bindings.get(index)?;
        let Control::Axis(i) = binding.control else {
            return None;
        };
        let device = self
            .flight
            .devices
            .iter()
            .find(|d| binding.names(&d.identity))?;
        device.axes.get(i).copied()
    }

    /// **Learn binding `index`'s range**: move the axis end to end, then
    /// DONE.
    pub fn start_learning(&mut self, index: usize) {
        let Some(raw) = self.raw_of(index) else {
            self.status = Some("Plug the device in to learn the axis's range.".to_owned());
            return;
        };
        self.flight.learning = Some(Learning {
            index,
            low: raw,
            high: raw,
        });
        self.status = Some(
            "Move the axis from one end to the other, then DONE (SKIP keeps the range it has)."
                .to_owned(),
        );
    }

    fn learn(&mut self) {
        let Some(learning) = self.flight.learning else {
            return;
        };
        if let Some(raw) = self.raw_of(learning.index) {
            self.flight.learning = Some(Learning {
                low: learning.low.min(raw),
                high: learning.high.max(raw),
                ..learning
            });
        }
    }

    /// The range learned, kept if it is wide enough.
    pub fn finish_learning(&mut self) {
        let Some(learning) = self.flight.learning.take() else {
            return;
        };
        let wide = learning.high - learning.low;
        if wide < LEAST_RANGE {
            // `wide` is of -1..1, twice the travel.
            self.status = Some(format!(
                "It moved only {:.0}% of its travel: the range is left as it was.",
                wide * 50.0
            ));
            return;
        }
        if let Some(binding) = self.controls.bindings.get_mut(learning.index) {
            binding.shape.range = Some([learning.low, learning.high]);
        }
        self.saved(format!(
            "Range learned: {:.3} to {:.3}.",
            learning.low, learning.high
        ));
    }

    /// Stop learning, the range as it was.
    pub fn skip_learning(&mut self) {
        self.flight.learning = None;
        self.status = None;
    }

    /// **Enhanced's choice for device `identity`** among the devices
    /// connected now, taken together as `MERCS_DEVICE_PROFILE=enhanced` takes
    /// them (`devices::profiles::enhanced_choice`); `None` for a panel, a
    /// box, a tracker or a device not connected.
    #[must_use]
    pub fn enhanced_choice_for(&self, identity: &str) -> Option<Profile> {
        let devices: Vec<&DeviceSnapshot> = self.flight.devices.iter().collect();
        let at = devices.iter().position(|d| d.identity == identity)?;
        crate::devices::profiles::enhanced_choice(&devices, false, self.pad.connected)
            .get(at)
            .copied()
            .flatten()
    }

    /// **Give device `identity` a default profile**: its own bindings
    /// replaced by the profile's for its counts, the profile remembered.
    pub fn apply_profile(&mut self, identity: &str, profile: Profile) {
        let Some(device) = self
            .flight
            .devices
            .iter()
            .find(|d| d.identity == identity)
            .cloned()
        else {
            self.status = Some(
                "Plug the device in to give it a profile: the profile takes the device's counts."
                    .to_owned(),
            );
            return;
        };
        let added = profile.bindings(&device);
        self.replace_bindings(identity, added, profile.name().to_owned());
        let count = self.bindings_of(identity).len();
        self.saved(format!(
            "{}: the {} profile, {count} bindings.",
            device.name,
            profile.label()
        ));
    }

    fn replace_bindings(&mut self, identity: &str, added: Vec<Binding>, profile: String) {
        self.controls.bindings.retain(|b| b.device != identity);
        self.controls.bindings.extend(added);
        self.remember(identity);
        if let Some(known) = self
            .controls
            .devices
            .iter_mut()
            .find(|d| d.identity == identity)
        {
            known.profile = Some(profile);
            if known.kind == crate::devices::DeviceKind::Unknown.name() {
                crate::devices::DeviceKind::Stick
                    .name()
                    .clone_into(&mut known.kind);
            }
        }
        self.flight.row = None;
        self.flight.capture = None;
        self.flight.conflict = None;
        self.flight.learning = None;
    }

    fn home(&self) -> Option<PathBuf> {
        self.flight.home.clone().or_else(|| {
            crate::pad_bindings::path().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        })
    }

    /// Where the saved profiles live.
    #[must_use]
    pub fn profiles_folder(&self) -> Option<PathBuf> {
        self.home().map(|home| home.join(PROFILES_FOLDER))
    }

    /// **The saved profiles**, by name.
    #[must_use]
    pub fn saved_profiles(&self) -> Vec<String> {
        let Some(folder) = self.profiles_folder() else {
            return Vec::new();
        };
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_owned)
            })
            .collect();
        names.sort();
        names
    }

    fn write_profile(
        &mut self,
        identity: &str,
        name: &str,
        folder: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let (Some(folder), Some(file)) = (folder, file_name(name)) else {
            self.status = Some("Type a name for the profile first.".to_owned());
            return None;
        };
        let mine: Vec<Binding> = self
            .bindings_of(identity)
            .into_iter()
            .map(|i| self.controls.bindings[i].clone())
            .collect();
        let path = folder.join(file);
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&path, profile_text(&mine)));
        match written {
            Ok(()) => Some(path),
            Err(error) => {
                self.status = Some(format!("Not written: {error}"));
                None
            }
        }
    }

    /// **Save device `identity`'s bindings as a named profile.**
    pub fn save_profile(&mut self, identity: &str, name: &str) {
        let folder = self.profiles_folder();
        if let Some(path) = self.write_profile(identity, name, folder) {
            self.status = Some(format!("Profile saved: {}", path.display()));
        }
    }

    /// **Export device `identity`'s bindings to a file to share**: the
    /// saved profile's format, in its own folder; another player loads it
    /// by putting it in their `device_profiles` folder, or flies it with
    /// `MERCS_DEVICE_BINDINGS`.
    pub fn export_profile(&mut self, identity: &str, name: &str) {
        let folder = self.home().map(|home| home.join(EXPORTS_FOLDER));
        if let Some(path) = self.write_profile(identity, name, folder) {
            self.status = Some(format!("Exported to {}", path.display()));
        }
    }

    /// **Load a named profile onto device `identity`**, its bindings
    /// replaced.
    pub fn load_profile(&mut self, identity: &str, name: &str) {
        let (Some(folder), Some(file)) = (self.profiles_folder(), file_name(name)) else {
            return;
        };
        let path = folder.join(file);
        match crate::devices::bindings::Bindings::read(&path) {
            Ok(bindings) => {
                let added: Vec<Binding> = bindings
                    .list
                    .into_iter()
                    .map(|b| Binding {
                        device: identity.to_owned(),
                        ..b
                    })
                    .collect();
                self.replace_bindings(identity, added, format!("saved:{name}"));
                let count = self.bindings_of(identity).len();
                self.saved(format!("Profile {name} loaded, {count} bindings."));
            }
            Err(error) => self.status = Some(format!("{}: {error}", path.display())),
        }
    }
}

// ---------------------------------------------------------------------------
// The page driven by a file.

/// `MERCS_CONTROLS_PAGE_SCRIPT=<file>`: **the page driven by a file**, for a
/// desk nobody sits at (scripts cannot click a window there). One step a
/// line, `<seconds> <step> [argument]`, the seconds from the shell's first
/// pass;
/// `#` begins a comment. The steps: `open` (Options, the Controls tab,
/// FLIGHT DEVICES), `select <n>|<text>` (the n-th device listed, from 1, or
/// the first whose identity holds the text), `bind <action>` (by its file
/// name), `rebind <n>` and `clear <n>` (the picked
/// device's n-th binding), `answer replace|both|cancel`, `row <n>` (open
/// its settings), `set dead_zone|saturation|curve|reverse_below|threshold
/// <value>` (on the open row; `reverse_below 0` is none), `invert on|off`,
/// `mode rate|absolute`, `learn`, `done`, `skip`, `cancel`, `profile
/// <name>`, `save <name>`, `load <name>`, `export <name>`, `say <text>`
/// (a line in the log, for a capture to wait on), and `quit`. The Head
/// tracking row's: `view controller|devices|keyboard` (the tab shown), `head
/// on|off` (its box) and `head_address <text>` (typed into its field and
/// applied). A long page grouped (phase 4, second part): `live on|off` (the
/// picked device's live view shown or folded), `unbound show|hide` (its
/// unbound controls in the live view) and `fold|unfold axes|buttons|hats`
/// (a group of its bindings).
pub const SCRIPT_LEVER: &str = "MERCS_CONTROLS_PAGE_SCRIPT";

/// A setting a script step changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    DeadZone,
    Saturation,
    Curve,
    ReverseBelow,
    Threshold,
}

/// One step of the page's script.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Open,
    Select(String),
    Bind(Action),
    Rebind(usize),
    Clear(usize),
    Answer(Answer),
    Row(usize),
    Set(Setting, f32),
    Invert(bool),
    Mode(Mode),
    Learn,
    Done,
    Skip,
    Cancel,
    Profile(Profile),
    Save(String),
    Load(String),
    Export(String),
    Say(String),
    Quit,
    /// The Head tracking row's (ADR 0170).
    View(View),
    Head(bool),
    HeadAddress(String),
    /// A long page grouped (phase 4, second part): the live view shown or
    /// folded, its unbound controls shown or hidden, a group of the
    /// bindings folded or unfolded.
    Live(bool),
    Unbound(bool),
    Fold(Group, bool),
}

impl Step {
    fn parse(line: &str) -> Result<Self, String> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let number = || {
            rest.parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| format!("{word}: a number from 1, not {rest:?}"))
        };
        Ok(match word {
            "open" => Self::Open,
            "select" => Self::Select(rest.to_owned()),
            "bind" => Self::Bind(Action::from_name(rest)?),
            "rebind" => Self::Rebind(number()?),
            "clear" => Self::Clear(number()?),
            "row" => Self::Row(number()?),
            "answer" => Self::Answer(match rest {
                "replace" => Answer::Replace,
                "both" => Answer::Both,
                "cancel" => Answer::Cancel,
                _ => return Err(format!("answer: replace, both or cancel, not {rest:?}")),
            }),
            "set" => {
                let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
                let setting = match name {
                    "dead_zone" => Setting::DeadZone,
                    "saturation" => Setting::Saturation,
                    "curve" => Setting::Curve,
                    "reverse_below" => Setting::ReverseBelow,
                    "threshold" => Setting::Threshold,
                    _ => return Err(format!("set: no setting {name:?}")),
                };
                let value = value
                    .trim()
                    .parse::<f32>()
                    .map_err(|_| format!("set {name}: {value:?} is not a number"))?;
                Self::Set(setting, value)
            }
            "invert" => Self::Invert(rest == "on"),
            "mode" => Self::Mode(match rest {
                "rate" => Mode::Rate,
                "absolute" => Mode::Absolute,
                _ => return Err(format!("mode: rate or absolute, not {rest:?}")),
            }),
            "learn" => Self::Learn,
            "done" => Self::Done,
            "skip" => Self::Skip,
            "cancel" => Self::Cancel,
            "profile" => Self::Profile(
                Profile::from_name(rest).ok_or_else(|| format!("profile: no {rest:?}"))?,
            ),
            "save" => Self::Save(rest.to_owned()),
            "load" => Self::Load(rest.to_owned()),
            "export" => Self::Export(rest.to_owned()),
            "say" => Self::Say(rest.to_owned()),
            "quit" => Self::Quit,
            "view" => Self::View(match rest {
                "controller" => View::Controller,
                "devices" => View::FlightDevices,
                "keyboard" => View::KeyboardMouse,
                _ => return Err(format!("unknown controls view {rest:?}")),
            }),
            "head" => Self::Head(rest == "on"),
            "head_address" => Self::HeadAddress(rest.to_owned()),
            "live" => Self::Live(rest == "on"),
            "unbound" => Self::Unbound(match rest {
                "show" => true,
                "hide" => false,
                _ => return Err(format!("unbound: show or hide, not {rest:?}")),
            }),
            "fold" => Self::Fold(Group::from_word(rest)?, true),
            "unfold" => Self::Fold(Group::from_word(rest)?, false),
            _ => return Err(format!("no step {word:?}")),
        })
    }
}

/// **The page's script**, its steps due by the wall clock from the shell's
/// first pass: the pass that starts `MERCS_INPUT_SCRIPT`'s devices on the
/// page ([`Page::take_devices`] runs just before the steps), so a step and
/// a scripted move meet as their seconds say. (Timed from the shell's start
/// instead, the moves ran 1 to 2 s behind the steps on 2026-11-08.)
#[derive(Debug)]
pub struct PageScript {
    steps: Vec<(f32, Step)>,
    from: Option<std::time::Instant>,
    next: usize,
}

impl PageScript {
    /// The script the lever names, said once; a line that does not read is
    /// said and left out.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os(SCRIPT_LEVER).filter(|v| !v.is_empty())?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!(
                    "controls: {SCRIPT_LEVER}={}: {error}",
                    path.to_string_lossy()
                );
                return None;
            }
        };
        let steps = Self::parse(&text);
        println!(
            "controls: {} drives the Controls page, {} step(s)",
            path.to_string_lossy(),
            steps.len()
        );
        Some(Self {
            steps,
            from: None,
            next: 0,
        })
    }

    #[must_use]
    pub fn parse(text: &str) -> Vec<(f32, Step)> {
        let mut steps = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (at, step) = line.split_once(' ').unwrap_or((line, ""));
            match (at.parse::<f32>(), Step::parse(step.trim())) {
                (Ok(at), Ok(step)) => steps.push((at, step)),
                (Err(_), _) => eprintln!("controls: script line {}: {at:?} is no time", n + 1),
                (_, Err(error)) => eprintln!("controls: script line {}: {error}", n + 1),
            }
        }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        steps
    }

    /// The steps due now; the first call starts the clock.
    pub fn due(&mut self) -> Vec<Step> {
        let now = self
            .from
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_secs_f32();
        let mut due = Vec::new();
        while let Some((at, step)) = self.steps.get(self.next) {
            if *at > now {
                break;
            }
            due.push(step.clone());
            self.next += 1;
        }
        due
    }
}

impl Page {
    /// The picked device's `n`-th binding (from 1), by index.
    fn nth_binding(&self, n: usize) -> Option<usize> {
        let id = self.flight.selected.as_ref()?;
        self.bindings_of(id).get(n.checked_sub(1)?).copied()
    }

    /// **A script step carried out** (all but `open` and `quit`, which are
    /// the shell's), said in the log.
    pub fn run(&mut self, step: &Step) {
        println!("controls-script: {step:?}");
        let selected = self.flight.selected.clone().unwrap_or_default();
        match step {
            Step::Open | Step::Quit => {}
            Step::Select(which) => {
                let rows = self.device_rows();
                let row = match which.parse::<usize>() {
                    Ok(n) if n > 0 => rows.get(n - 1),
                    _ => rows.iter().find(|r| r.identity.contains(which.as_str())),
                };
                if let Some(row) = row {
                    self.flight.selected = Some(row.identity.clone());
                    self.flight.row = None;
                }
            }
            Step::Bind(action) => self.bind_by_moving(*action),
            Step::Rebind(n) => {
                if let Some(i) = self.nth_binding(*n) {
                    self.rebind_by_moving(i);
                }
            }
            Step::Clear(n) => {
                if let Some(i) = self.nth_binding(*n) {
                    self.clear_binding(i);
                }
            }
            Step::Answer(answer) => self.answer(*answer),
            Step::Row(n) => self.flight.row = self.nth_binding(*n),
            Step::Set(setting, value) => self.set(*setting, *value),
            Step::Invert(on) => self.edit_row(|b| b.shape.invert = *on),
            Step::Mode(mode) => {
                let mode = *mode;
                self.edit_row(|b| {
                    if Self::fits(b, mode) {
                        b.mode = mode;
                    }
                });
            }
            Step::Learn => {
                if let Some(row) = self.flight.row {
                    self.start_learning(row);
                }
            }
            Step::Done => self.finish_learning(),
            Step::Skip => self.skip_learning(),
            Step::Cancel => self.cancel_wait(),
            Step::Profile(profile) => self.apply_profile(&selected, *profile),
            Step::Save(name) => self.save_profile(&selected, name),
            Step::Load(name) => self.load_profile(&selected, name),
            Step::Export(name) => self.export_profile(&selected, name),
            Step::Say(text) => println!("controls-script: say {text}"),
            Step::View(view) => self.flight.view = *view,
            Step::Head(on) => {
                self.controls.head.opentrack = *on;
                self.head.ticked(&self.controls.head);
                self.save();
            }
            Step::HeadAddress(text) => {
                self.head.text.clone_from(text);
                if self.head.apply(&mut self.controls.head) {
                    self.save();
                }
            }
            Step::Live(on) => self.flight.live_folded = !*on,
            Step::Unbound(shown) => self.flight.bound_only = !*shown,
            Step::Fold(group, folded) => self.flight.folded[group.index()] = *folded,
        }
        if let Step::Head(_) | Step::HeadAddress(_) = step {
            self.head.reveal = true;
            if let Some(said) = &self.head.said {
                println!("controls-script: head {said:?}");
            }
        }
        if let Some(status) = &self.status {
            println!("controls-script: status {status}");
        }
    }

    /// Whether `mode` fits binding `b` (an axis target on an axis: rate, or
    /// absolute but for the legs).
    #[must_use]
    pub fn fits(b: &Binding, mode: Mode) -> bool {
        match (b.action, b.control, mode) {
            (Action::Axis(AxisTarget::LegsTurn), _, Mode::Absolute) => false,
            (Action::Axis(_), Control::Axis(_), Mode::Rate | Mode::Absolute) => true,
            _ => mode == b.mode,
        }
    }

    /// Change the open row's binding and save.
    pub fn edit_row(&mut self, change: impl FnOnce(&mut Binding)) {
        let Some(binding) = self
            .flight
            .row
            .and_then(|i| self.controls.bindings.get_mut(i))
        else {
            return;
        };
        change(binding);
        self.saved("Changed.");
    }

    fn set(&mut self, setting: Setting, value: f32) {
        use crate::devices::bindings::{CURVE, DEAD_ZONE, REVERSE_ZONE, SATURATION};
        let bounded =
            |range: std::ops::RangeInclusive<f32>| value.clamp(*range.start(), *range.end());
        self.edit_row(|b| match setting {
            Setting::DeadZone => b.shape.dead_zone = bounded(DEAD_ZONE),
            Setting::Saturation => b.shape.saturation = bounded(SATURATION),
            Setting::Curve => b.shape.curve = bounded(CURVE),
            Setting::ReverseBelow if b.is_lever() => {
                b.shape.reverse_below = (value > 0.0).then(|| bounded(REVERSE_ZONE));
            }
            Setting::ReverseBelow => {}
            Setting::Threshold => b.threshold = value.clamp(0.05, 0.95),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Hat;

    fn pressing(button: PadButton) -> PadState {
        let mut state = PadState {
            connected: true,
            ..PadState::default()
        };
        state.buttons[button.index()] = true;
        state
    }

    #[test]
    fn a_waiting_action_takes_the_next_button_and_keeps_the_input() {
        let mut page = Page {
            capturing: Some(PadAction::Inspect),
            ..Page::default()
        };
        let idle = PadState {
            connected: true,
            ..PadState::default()
        };
        assert!(page.take_pad(&idle, &idle), "waiting keeps the pad");
        assert_eq!(page.capturing, Some(PadAction::Inspect));
        assert!(page.take_pad(&pressing(PadButton::North), &idle));
        assert_eq!(page.capturing, None);
        assert_eq!(
            page.controls.binding_for(PadAction::Inspect),
            Some((Layer::First, PadButton::North))
        );
    }

    #[test]
    fn the_modifier_then_a_button_binds_the_second_layer_and_alone_its_tap() {
        let idle = PadState {
            connected: true,
            ..PadState::default()
        };
        let modifier = pressing(MODIFIER);
        let mut both = modifier.clone();
        both.buttons[PadButton::North.index()] = true;

        let mut page = Page::default();
        page.capture(PadAction::Power);
        assert!(page.take_pad(&modifier, &idle));
        assert_eq!(page.capturing, Some(PadAction::Power), "still waiting");
        assert!(page.take_pad(&both, &modifier));
        assert_eq!(
            page.controls.binding_for(PadAction::Power),
            Some((Layer::Second, PadButton::North))
        );
        assert_eq!(page.binding_text(PadAction::Power).unwrap(), "View + Y");

        page.capture(PadAction::RadarZoomIn);
        page.take_pad(&modifier, &idle);
        page.take_pad(&idle, &modifier);
        assert_eq!(
            page.controls.binding_for(PadAction::RadarZoomIn),
            Some((Layer::First, MODIFIER))
        );
        assert_eq!(
            page.binding_text(PadAction::RadarZoomIn).unwrap(),
            "View (tap)"
        );

        // A held action cannot be a tap: refused, and said why.
        page.capture(PadAction::FireGroup1);
        page.take_pad(&modifier, &idle);
        page.take_pad(&idle, &modifier);
        assert_eq!(page.capturing, None);
        assert_eq!(
            page.controls.binding_for(PadAction::FireGroup1),
            Some((Layer::First, PadButton::RightTrigger))
        );
        assert!(page.status.is_some());
    }

    #[test]
    fn menu_gives_up_waiting() {
        let mut page = Page {
            capturing: Some(PadAction::Inspect),
            ..Page::default()
        };
        let idle = PadState::default();
        assert!(page.take_pad(&pressing(PadButton::Menu), &idle));
        assert_eq!(page.capturing, None);
        assert_eq!(
            page.controls.binding_for(PadAction::Inspect),
            Some((Layer::Second, PadButton::West)),
            "where it was"
        );
    }

    #[test]
    fn the_callouts_name_the_live_bindings_on_the_pad_shown() {
        let mut page = Page::default();
        let (heading, lines) = page.callout_text(Spot::RightTrigger);
        assert_eq!(
            (heading.as_str(), lines[0].as_str()),
            ("RT", "Fire group 1")
        );
        page.shown = Some(PadKind::PlayStation);
        let (heading, _) = page.callout_text(Spot::RightTrigger);
        assert_eq!(heading, "R2");
        let (_, lines) = page.callout_text(Spot::Face);
        assert_eq!(lines[3], "Cross: Jump jets (stick steers)");
        let (_, lines) = page.callout_text(Spot::DPad);
        assert_eq!(lines[0], "Up: Next nav point");
        let (_, lines) = page.callout_text(Spot::View);
        assert_eq!(lines, ["Hold: second layer", "Tap: Autopilot"]);

        page.layer = Layer::Second;
        let (_, lines) = page.callout_text(Spot::Face);
        assert_eq!(lines[0], "Triangle: Override shutdown");
        let (_, lines) = page.callout_text(Spot::View);
        assert_eq!(lines, ["Hold: second layer"]);
    }

    // The flight devices (ADR 0110, phase 3).

    fn stick(identity: &str) -> DeviceSnapshot {
        DeviceSnapshot {
            identity: identity.to_owned(),
            name: "vJoy Device".to_owned(),
            kind: crate::devices::DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes: vec![0.0; 4],
            buttons: vec![false; 12],
            hats: vec![Hat::Centre],
        }
    }

    fn open_page(devices: Vec<DeviceSnapshot>) -> Page {
        let mut page = Page {
            open: true,
            ..Page::default()
        };
        page.flight.view = View::FlightDevices;
        page.flight.script_read = true;
        page.take_devices(devices);
        page
    }

    #[test]
    fn search_selects_last_action_and_reconnect_rearms_capture() {
        let mut held = stick("throttle");
        held.buttons[0] = true;
        let mut page = open_page(vec![held.clone()]);
        page.flight.search = " SEARCHL ".into();
        let action = *actions().last().unwrap();
        assert_eq!(page.action_matches(), [action]);
        page.choose_action(action);
        page.bind_by_moving(page.flight.adding.unwrap());
        page.take_devices(vec![held.clone()]);
        page.take_devices(vec![]);
        held.axes[0] = 1.;
        page.take_devices(vec![held.clone()]);
        assert!(page.controls.bindings.is_empty());
        held.buttons[0] = false;
        page.take_devices(vec![held.clone()]);
        held.buttons[0] = true;
        page.take_devices(vec![held]);
        let path = std::env::temp_dir().join(format!("mercs-picker-{}.json", std::process::id()));
        page.controls.save_to(&path).unwrap();
        page.controls = Controls::load_from(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(page.controls.bindings[0].action, action);
        assert_eq!(page.controls.bindings[0].control, Control::Button(0));
        assert!(page.flight.learning.is_none());
    }

    /// **Binding by moving**: noise binds nothing; an axis moved a quarter
    /// of its travel binds; a button pressed wins over an axis moving.
    #[test]
    fn the_control_moved_is_bound_and_noise_is_not() {
        let mut page = open_page(vec![stick("a")]);
        assert_eq!(page.flight.selected.as_deref(), Some("a"));
        page.bind_by_moving(Action::Axis(AxisTarget::LegsTurn));
        let mut moved = stick("a");
        moved.axes[0] = 0.3;
        page.take_devices(vec![moved.clone()]);
        assert!(
            page.flight.capture.is_some(),
            "0.3 is noise or a resting hand"
        );
        moved.axes[0] = 0.7;
        moved.axes[1] = -0.55;
        page.take_devices(vec![moved]);
        assert!(page.flight.capture.is_none());
        let bound = &page.controls.bindings[0];
        assert_eq!(bound.control, Control::Axis(0), "the axis moved furthest");
        assert_eq!(bound.mode, Mode::Rate);
        assert_eq!(
            page.controls.devices[0].identity, "a",
            "the device is remembered"
        );

        page.bind_by_moving(Action::Pad(PadAction::Fire));
        let mut both = stick("a");
        both.axes[2] = 0.9;
        both.buttons[3] = true;
        page.take_devices(vec![both]);
        assert_eq!(page.controls.bindings[1].control, Control::Button(3));
        // A hat pushed binds the direction it went.
        page.bind_by_moving(Action::Look(LookAction::GlanceDown));
        let mut hat = stick("a");
        hat.hats[0] = Hat::North;
        page.take_devices(vec![hat]);
        assert_eq!(
            page.controls.bindings[2].control,
            Control::Hat(0, HatDirection::North)
        );
    }

    /// **The throttle on an axis is a lever**, inverted when pushed toward
    /// SDL's negative end, and asks for its range.
    #[test]
    fn a_throttle_moved_is_a_lever_and_its_range_is_learned() {
        let mut page = open_page(vec![stick("a")]);
        page.bind_by_moving(Action::Axis(AxisTarget::Throttle));
        let mut lever = stick("a");
        lever.axes[3] = -0.8;
        page.take_devices(vec![lever.clone()]);
        let bound = page.controls.bindings[0].clone();
        assert!(bound.is_lever() && bound.shape.invert);
        assert!(
            page.flight.learning.is_some(),
            "an absolute axis asks for its range"
        );
        for v in [-0.95, 0.2, 0.9] {
            lever.axes[3] = v;
            page.take_devices(vec![lever.clone()]);
        }
        page.finish_learning();
        assert_eq!(page.controls.bindings[0].shape.range, Some([-0.95, 0.9]));
        // Too little travel leaves the range as it was: the learning starts
        // where the lever rests (0.1) and it moves only to 0.3.
        lever.axes[3] = 0.1;
        page.take_devices(vec![lever.clone()]);
        page.start_learning(0);
        lever.axes[3] = 0.3;
        page.take_devices(vec![lever]);
        page.finish_learning();
        assert_eq!(page.controls.bindings[0].shape.range, Some([-0.95, 0.9]));
        assert!(page.status.as_deref().unwrap_or("").contains("only 10%"));
    }

    /// **A control bound twice is asked about**: replace takes the old
    /// binding off, both keeps it (and the list says so), cancel binds
    /// nothing.
    #[test]
    fn a_control_already_bound_asks_before_replacing() {
        let press = |page: &mut Page, action: PadAction| {
            page.bind_by_moving(Action::Pad(action));
            let mut held = stick("a");
            held.buttons[1] = true;
            page.take_devices(vec![held]);
            page.take_devices(vec![stick("a")]);
        };
        let mut page = open_page(vec![stick("a")]);
        press(&mut page, PadAction::NextWeapon);
        assert_eq!(page.controls.bindings.len(), 1);
        press(&mut page, PadAction::TargetNext);
        assert!(page.flight.conflict.is_some(), "asked");
        assert_eq!(page.controls.bindings.len(), 1, "nothing yet");
        page.answer(Answer::Cancel);
        assert_eq!(page.controls.bindings.len(), 1);
        press(&mut page, PadAction::TargetNext);
        page.answer(Answer::Both);
        assert_eq!(page.controls.bindings.len(), 2);
        assert_eq!(page.conflicts_of(0), [1], "shown as bound twice");
        press(&mut page, PadAction::Jump);
        page.answer(Answer::Replace);
        assert_eq!(page.controls.bindings.len(), 1);
        assert_eq!(
            page.controls.bindings[0].action,
            Action::Pad(PadAction::Jump)
        );
    }

    /// **A rebind moves a binding to another control** and keeps its
    /// settings.
    #[test]
    fn a_rebind_keeps_the_settings() {
        let mut page = open_page(vec![stick("a")]);
        page.apply_profile("a", Profile::ClassicSideWinder);
        let tilt = page
            .controls
            .bindings
            .iter()
            .position(|b| b.action == Action::Axis(AxisTarget::TorsoTilt))
            .unwrap();
        page.rebind_by_moving(tilt);
        let mut moved = stick("a");
        moved.axes[2] = 1.0;
        page.take_devices(vec![moved]);
        // The twist was there: asked, and replaced.
        page.answer(Answer::Replace);
        let tilt = page
            .controls
            .bindings
            .iter()
            .find(|b| b.action == Action::Axis(AxisTarget::TorsoTilt))
            .unwrap();
        assert_eq!(tilt.control, Control::Axis(2));
        assert_eq!((tilt.mode, tilt.shape.dead_zone), (Mode::Absolute, 0.125));
    }

    /// **The Enhanced profiles offered beside Classic's** (phase 4): the
    /// page says Enhanced's choice for each device with the others connected,
    /// and a script's `profile enhanced_...` applies one as APPLY does.
    #[test]
    fn the_page_offers_enhanced_profiles_and_says_enhanceds_choice() {
        let twin = |identity: &str| DeviceSnapshot {
            axes: vec![0.0; 6],
            buttons: vec![false; 32],
            hats: vec![Hat::Centre; 2],
            ..stick(identity)
        };
        let mut page = open_page(vec![twin("b4"), twin("a3")]);
        assert_eq!(
            page.enhanced_choice_for("a3"),
            Some(Profile::EnhancedHosasLeft)
        );
        assert_eq!(
            page.enhanced_choice_for("b4"),
            Some(Profile::EnhancedHosasRight)
        );
        assert_eq!(page.enhanced_choice_for("gone"), None);
        page.flight.selected = Some("a3".to_owned());
        let steps = PageScript::parse("0 profile enhanced_hosas_left\n");
        assert_eq!(steps.len(), 1);
        page.run(&steps[0].1);
        assert_eq!(page.bindings_of("a3").len(), 18, "with the twist");
        assert!(page.bindings_of("b4").is_empty());
        assert_eq!(
            page.controls
                .devices
                .iter()
                .find(|d| d.identity == "a3")
                .and_then(|d| d.profile.as_deref()),
            Some("enhanced_hosas_left")
        );
        // A stick alone is the Enhanced stick.
        let page = open_page(vec![stick("solo")]);
        assert_eq!(
            page.enhanced_choice_for("solo"),
            Some(Profile::EnhancedStick)
        );
    }

    /// **A profile replaces the device's own bindings** and is remembered;
    /// an unplugged device keeps its bindings and is listed greyed.
    #[test]
    fn a_profile_replaces_a_devices_bindings_and_an_unplugged_one_is_listed() {
        let mut page = open_page(vec![stick("a"), stick("b")]);
        page.bind_by_moving(Action::Pad(PadAction::Jump));
        let mut b = stick("b");
        b.buttons[5] = true;
        page.take_devices(vec![stick("a"), b]);
        page.apply_profile("a", Profile::ClassicFlightstick);
        assert_eq!(page.bindings_of("a").len(), 12);
        assert_eq!(page.bindings_of("b").len(), 1, "b's own left alone");
        assert_eq!(
            page.controls
                .devices
                .iter()
                .find(|d| d.identity == "a")
                .unwrap()
                .profile
                .as_deref(),
            Some("classic_flightstick")
        );
        page.take_devices(vec![stick("a")]);
        let rows = page.device_rows();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].connected && !rows[1].connected);
        assert_eq!((rows[1].identity.as_str(), rows[1].bindings), ("b", 1));
        page.flight.selected = Some("b".to_owned());
        page.apply_profile("b", Profile::ClassicJoystick);
        assert_eq!(page.bindings_of("b").len(), 1, "unplugged: no profile");
    }

    /// **Saved, loaded and exported**: a profile's file names any device,
    /// and loads onto another.
    #[test]
    fn a_saved_profile_loads_onto_another_device() {
        let home = std::env::temp_dir().join(format!(
            "mercs-device-profiles-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&home);
        let mut page = open_page(vec![stick("a"), stick("b")]);
        page.flight.home = Some(home.clone());
        page.apply_profile("a", Profile::ClassicFlightstick);
        page.save_profile("a", "my stick");
        assert_eq!(page.saved_profiles(), ["my stick"]);
        let text =
            std::fs::read_to_string(home.join("device_profiles").join("my stick.json")).unwrap();
        assert!(text.contains("\"device\": \"*\""), "{text}");
        assert!(
            crate::devices::bindings::Bindings::parse(&text).is_ok(),
            "the hand-edited format"
        );
        page.load_profile("b", "my stick");
        assert_eq!(page.bindings_of("b").len(), 12);
        assert!(
            page.controls
                .bindings
                .iter()
                .filter(|b| b.names("b"))
                .all(|b| b.device == "b")
        );
        page.export_profile("a", "to share");
        assert!(home.join("device_exports").join("to share.json").exists());
        page.save_profile("a", "  ");
        assert!(page.status.as_deref().unwrap_or("").contains("name"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_page_script_reads_its_steps() {
        let steps = PageScript::parse(
            "# a comment\n0.5 open\n1 select 1\n2 bind throttle\n3 answer replace\n4 set dead_zone 0.2\n5 profile classic_flightstick\n6 save my stick\n7 fly\n8 quit",
        );
        assert_eq!(steps.len(), 8, "the bad line left out");
        assert_eq!(steps[0], (0.5, Step::Open));
        assert_eq!(steps[2].1, Step::Bind(Action::Axis(AxisTarget::Throttle)));
        assert_eq!(steps[4].1, Step::Set(Setting::DeadZone, 0.2));
        assert_eq!(steps[6].1, Step::Save("my stick".to_owned()));
    }

    /// **A long page grouped** (phase 4, second part): a device's bindings
    /// listed axes first, then buttons, then hats, whatever order the list
    /// has them in, so a script's `row <n>` is the n-th row drawn; the live
    /// view's bound controls; and the steps that fold and hide.
    #[test]
    fn a_devices_bindings_are_grouped_and_its_unbound_controls_hide() {
        let mut page = open_page(vec![stick("a")]);
        page.apply_profile("a", Profile::ClassicSideWinder);
        let shown: Vec<Group> = page
            .bindings_of("a")
            .iter()
            .map(|i| Group::of(page.controls.bindings[*i].control))
            .collect();
        let mut sorted = shown.clone();
        sorted.sort_by_key(|g| g.index());
        assert_eq!(shown, sorted, "grouped: {shown:?}");
        assert!(shown.contains(&Group::Axes) && shown.contains(&Group::Hats));
        // Out of order in the list: a button bound first still lists after
        // the axes.
        page.controls.bindings.insert(
            0,
            Binding::new("a", Control::Button(9), Action::Pad(PadAction::TargetNext)),
        );
        let first = page.bindings_of("a")[0];
        assert_eq!(
            Group::of(page.controls.bindings[first].control),
            Group::Axes
        );
        let [axes, buttons, hats] = page.bound_controls("a");
        assert_eq!(axes, vec![0, 1, 2, 3], "the SideWinder's four axes");
        assert!(
            buttons.contains(&9) && !buttons.contains(&10),
            "{buttons:?}"
        );
        assert_eq!(hats, vec![0], "a hat's four ways are one hat");
        let steps = PageScript::parse(
            "1 live off\n2 unbound hide\n3 fold buttons\n4 unfold hats\n5 fold knobs",
        );
        assert_eq!(steps.len(), 4, "the bad line left out");
        for (_, step) in &steps {
            page.run(step);
        }
        assert!(page.flight.live_folded && page.flight.bound_only);
        assert_eq!(page.flight.folded, [false, true, false]);
        page.run(&Step::Live(true));
        page.run(&Step::Unbound(true));
        assert!(!page.flight.live_folded && !page.flight.bound_only);
    }

    /// **A Classic profile's dead zone is adjustable** (the owner's answer
    /// of 2026-11-08): the open row's dead zone set, bounded to its range,
    /// and the full deflection still reaching the end; a reverse zone is a
    /// lever's alone.
    #[test]
    fn a_rows_dead_zone_is_set_on_the_page_and_bounded() {
        let mut page = open_page(vec![stick("a")]);
        page.apply_profile("a", Profile::ClassicSideWinder);
        let tilt = page
            .controls
            .bindings
            .iter()
            .position(|b| b.action == Action::Axis(AxisTarget::TorsoTilt))
            .unwrap();
        assert_eq!(page.controls.bindings[tilt].shape.dead_zone, 0.125);
        page.flight.row = Some(tilt);
        page.run(&Step::Set(Setting::DeadZone, 0.2));
        let shape = &page.controls.bindings[tilt].shape;
        assert_eq!(shape.dead_zone, 0.2);
        assert_eq!(shape.centred(0.15), 0.0, "inside the new dead zone");
        assert!(
            (shape.centred(1.0) - 1.0).abs() < 1e-6,
            "full deflection, full range"
        );
        page.run(&Step::Set(Setting::DeadZone, 3.0));
        assert_eq!(
            page.controls.bindings[tilt].shape.dead_zone,
            *crate::devices::bindings::DEAD_ZONE.end()
        );
        page.run(&Step::Set(Setting::ReverseBelow, 0.2));
        assert_eq!(page.controls.bindings[tilt].shape.reverse_below, None);
    }
}
