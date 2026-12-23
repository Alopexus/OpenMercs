//! Shared desktop controls. Bind physical inputs to the existing flight commands.
//! Menu navigation and text entry keep their normal operating system bindings.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::OnceLock};
use winit::{
    event::{MouseScrollDelta, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Key(KeyCode, bool, bool),
    Group(usize),
    /// **A weapon grid input** (tester feedback item 29, `RULE` 142): one of
    /// `mercs_sim::group_keys::GRID_UP`, `GRID_DOWN`, `GRID_LEFT`,
    /// `GRID_RIGHT` and `GRID_TOGGLE`, on its press.
    Grid(u8),
}

#[derive(Debug, Clone)]
struct Action {
    name: &'static str,
    category: &'static str,
    command: Command,
    defaults: [Option<Binding>; 2],
    continuous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Binding {
    input: String,
    #[serde(default)]
    toggle: bool,
}

fn binding(input: &str) -> Option<Binding> {
    (!input.is_empty()).then(|| Binding {
        input: input.to_owned(),
        toggle: false,
    })
}

fn chord(key: &str, shift: bool, alt: bool) -> String {
    format!(
        "{}{}{key}",
        if alt { "Alt+" } else { "" },
        if shift { "Shift+" } else { "" }
    )
}

/// The alignment action's name, which is also its key in a saved profile.
const ALIGN_LEGS: &str = "Align legs to torso";
/// **The searchlight's row** (ADR 0314) and its default input: `Shift+L`,
/// beside light amplification's `L`, free in the original's maps and ours.
const SEARCHLIGHT: &str = "Searchlight";
const SEARCHLIGHT_DEFAULT: &str = "Shift+KeyL";
/// **The MASC's row** (`RULE` 147, ADR 0319) and its default input. The
/// original's `TOGGLE_MASC` is on `v` (`GAMEKEY.MAP`), which switches the view
/// here; `J` had no plain use in this client.
const MASC: &str = "MASC";
const MASC_DEFAULT: &str = "KeyJ";
/// **The hired aerotech's two orders** (`RULE` 149, ADR 0321) and their
/// default inputs, the original's (`AEROTECHSTRIKE` and
/// `AEROTECHSTRIKE_JOIN`, `GAMEKEY.MAP`).
const AEROTECH_STRIKE: &str = "Aerotech strike";
const AEROTECH_STRIKE_DEFAULT: &str = "Alt+KeyX";
const AEROTECH_RECALL: &str = "Aerotech recall";
const AEROTECH_RECALL_DEFAULT: &str = "Alt+KeyC";
/// Its default input.
const ALIGN_LEGS_DEFAULT: &str = "KeyF";

/// **The grid's inputs, as the simulation numbers them**
/// (`mercs_sim::group_keys::GRID_UP` and its four fellows). Written out
/// here because the launcher shares this file and does not link the
/// simulation; the client holds them to the simulation's at compile time
/// (`main.rs`).
pub const GRID_UP: u8 = 1;
pub const GRID_DOWN: u8 = 1 << 1;
pub const GRID_LEFT: u8 = 1 << 2;
pub const GRID_RIGHT: u8 = 1 << 3;
pub const GRID_TOGGLE: u8 = 1 << 4;

/// **The weapon grid's five actions** (tester feedback item 29, `RULE`
/// 142): each name (its key in a saved profile), its default input and its
/// grid input. Right Ctrl was the trigger's second key before them; Left
/// Ctrl stays the trigger. The arrows had no default.
const GRID_ACTIONS: [(&str, &str, u8); 5] = [
    ("Weapon grid up", "ArrowUp", GRID_UP),
    ("Weapon grid down", "ArrowDown", GRID_DOWN),
    ("Weapon grid left", "ArrowLeft", GRID_LEFT),
    ("Weapon grid right", "ArrowRight", GRID_RIGHT),
    ("Toggle weapon in group", "ControlRight", GRID_TOGGLE),
];

fn catalogue() -> &'static [Action] {
    use KeyCode::*;
    static LIST: OnceLock<Vec<Action>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut rows = Vec::new();
        let mut add = |category, name, key, modifier: &str, other: &str, continuous| {
            let shift = modifier == "Shift";
            let alt = modifier == "Alt";
            rows.push(Action {
                name,
                category,
                command: Command::Key(key, shift, alt),
                defaults: [
                    binding(&chord(&format!("{key:?}"), shift, alt)),
                    binding(other),
                ],
                continuous,
            });
        };
        for (name, key, other) in [
            ("Forward", KeyW, ""),
            ("Reverse", KeyS, ""),
            ("Turn left", KeyA, ""),
            ("Turn right", KeyD, ""),
            ("Increase throttle", Equal, "NumpadAdd"),
            ("Decrease throttle", Minus, "NumpadSubtract"),
            ("Jump jets", Space, ""),
            ("Free look", KeyC, ""),
            ("Pan left", Numpad4, ""),
            ("Pan right", Numpad6, ""),
            ("Tilt up", Numpad8, ""),
            ("Tilt down", Numpad2, ""),
            ("Camera modifier", Numpad0, ""),
            ("Glance left / raise", Numpad7, ""),
            ("Glance right", Numpad9, ""),
            ("Lower camera", Numpad1, ""),
        ] {
            add("Movement and look", name, key, "", other, true);
        }
        for (name, key) in [
            ("Toggle reverse", Backspace),
            ("Autopilot", KeyH),
            ("Reactor power", KeyP),
            ("Shutdown override", KeyO),
            ("Recentre torso", Home),
            ("Recentre head", Insert),
            ("Recentre VR headset", Numpad5),
            ("Zoom", KeyZ),
            ("Switch view", KeyV),
            ("Cockpit structure", KeyU),
            ("Cockpit mode", End),
            ("Light amplification", KeyL),
            ("Image enhancement", KeyY),
            ("Show HUD", PageUp),
            ("Shot marks", KeyM),
        ] {
            add("Systems and view", name, key, "", "", false);
        }
        add("Systems and view", "Reset zoom", KeyZ, "Shift", "", false);
        // The searchlight (ADR 0314): its place in the flight's key table is
        // its default, `Shift+L`.
        add("Systems and view", SEARCHLIGHT, KeyL, "Shift", "", false);
        add("Systems and view", "Free camera", KeyV, "Shift", "", false);
        add("Systems and view", MASC, KeyJ, "", "", false);
        // Left Ctrl alone since item 29: Right Ctrl is the grid's toggle.
        add(
            "Weapon controls",
            "Fire selected weapon",
            ControlLeft,
            "",
            "",
            true,
        );
        add(
            "Weapon controls",
            "Fire selected group",
            Semicolon,
            "",
            "",
            true,
        );
        add(
            "Weapon controls",
            "Fire and cycle groups",
            Semicolon,
            "Shift",
            "",
            true,
        );
        for (name, key) in [
            ("Next weapon", Tab),
            ("Next weapon group", Quote),
            ("Toggle group fire", Backslash),
            ("Alpha strike", KeyG),
            ("Jettison ammunition", KeyK),
            ("Clear selection", Digit0),
            ("Select weapon 1", Digit1),
            ("Select weapon 2", Digit2),
            ("Select weapon 3", Digit3),
            ("Select weapon 4", Digit4),
            ("Select weapon 5", Digit5),
            ("Select weapon 6", Digit6),
            ("Select weapon 7", Digit7),
            ("Select weapon 8", Digit8),
            ("Select weapon 9", Digit9),
        ] {
            add("Weapon controls", name, key, "", "", false);
        }
        for (name, key) in [
            ("Assign group 1", Digit1),
            ("Assign group 2", Digit2),
            ("Assign group 3", Digit3),
            ("Assign group 4", Digit4),
            ("Assign group 5", Digit5),
            ("Toggle AMS", KeyG),
        ] {
            add("Weapon controls", name, key, "Shift", "", false);
        }
        for (name, key) in [
            ("Target under reticle", KeyQ),
            ("Next target", KeyT),
            ("Previous target", KeyR),
            ("Nearest enemy", KeyE),
            ("Inspect", KeyI),
            ("Next nav point", KeyN),
            ("Radar zoom in", KeyX),
            ("Radar mode", F2),
            ("Radar map", F3),
            ("Objectives", F12),
            ("Cycle display", F1),
            ("Target display", F4),
            ("Damage display", F5),
            ("HTAL bars", F6),
            ("Rear view", F7),
            ("Down view", F8),
            ("Left display", F9),
            ("Centre display", F10),
            ("Right display", F11),
        ] {
            add("Navigation and displays", name, key, "", "", false);
        }
        for (name, key) in [
            ("Clear target", KeyT),
            ("Previous nav point", KeyN),
            ("Radar zoom out", KeyX),
            ("Reset displays", F12),
            ("Ordnance view", F10),
            ("Cycle target display", F1),
            ("Cycle display 2", F2),
            ("Cycle display 3", F3),
            ("Cycle display 4", F4),
            ("Cycle display 5", F5),
            ("Cycle display 6", F6),
        ] {
            add("Navigation and displays", name, key, "Shift", "", false);
        }
        add("Commands", "Command menu", KeyB, "", "", false);
        for (name, key) in [
            ("Eject", KeyE),
            ("All lancemates", Digit1),
            ("Lancemate 2", Digit2),
            ("Lancemate 3", Digit3),
            ("Engage at will", KeyW),
            ("Attack my target", KeyA),
            ("Regroup", KeyJ),
            ("Defend my target", KeyD),
            ("Disengage", KeyF),
            ("Shutdown order", KeyS),
            (AEROTECH_STRIKE, KeyX),
            (AEROTECH_RECALL, KeyC),
        ] {
            add(
                "Commands",
                name,
                key,
                "Alt",
                if key == KeyJ { "Alt+KeyR" } else { "" },
                false,
            );
        }
        for (i, (name, mouse, alternate)) in [
            ("Fire group 1", "MouseLeft", "BracketLeft"),
            ("Fire group 2", "MouseRight", "BracketRight"),
            ("Fire group 3", "MouseMiddle", ""),
            ("Fire group 4", "MouseForward", ""),
            ("Fire group 5", "MouseBack", ""),
        ]
        .into_iter()
        .enumerate()
        {
            rows.push(Action {
                name,
                category: "Weapon controls",
                command: Command::Group(i),
                defaults: [binding(mouse), binding(alternate)],
                continuous: true,
            });
        }
        // **Two rows whose default is not their own key.**
        //
        // *Align legs to torso* (item 21): its place in the flight's key
        // table is `Shift+Home`, beside the recentre it inverts, and its
        // default key is `F` (the owner, 2026-12-16).
        //
        // *Nearest friendly* has no default key (the owner, the same day):
        // `Q` on a friendly under the reticle targets it, and `F`, its key
        // until then, went to the alignment. It is still here to bind, and
        // a profile that bound it keeps its binding.
        rows.push(Action {
            name: ALIGN_LEGS,
            category: "Systems and view",
            command: Command::Key(Home, true, false),
            defaults: [binding(ALIGN_LEGS_DEFAULT), None],
            continuous: false,
        });
        rows.push(Action {
            name: "Nearest friendly",
            category: "Navigation and displays",
            command: Command::Key(KeyF, false, false),
            defaults: [None, None],
            continuous: false,
        });
        // The weapon grid (item 29): a press each, which the simulation
        // reads under `RULE` 142 alone.
        for (name, input, grid) in GRID_ACTIONS {
            rows.push(Action {
                name,
                category: "Weapon controls",
                command: Command::Grid(grid),
                defaults: [binding(input), None],
                continuous: false,
            });
        }
        // Keep the default movement bindings near the top.
        rows.sort_by_key(|row| match row.category {
            "Movement and look" => 0,
            "Systems and view" => 1,
            "Weapon controls" => 2,
            "Navigation and displays" => 3,
            _ => 4,
        });
        rows
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Profile {
    version: u8,
    sensitivity: f64,
    horizontal: f64,
    vertical: f64,
    zoom: f64,
    invert_y: bool,
    smoothing: bool,
    /// **Throttle down goes on past zero into reverse** on a second press
    /// (`throttle_through_zero.rs`). A file from before it reads off, and a
    /// build from before it passes over it.
    throttle_through_zero: bool,
    assignments: BTreeMap<String, [Option<Binding>; 2]>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            version: 1,
            sensitivity: 1.,
            horizontal: 1.,
            vertical: 1.,
            zoom: 1.,
            invert_y: false,
            smoothing: false,
            throttle_through_zero: false,
            assignments: BTreeMap::new(),
        }
    }
}

// **A test's own settings file**, so a page drawn in a test never reads or
// writes the player's.
#[cfg(test)]
thread_local! {
    static TEST_FILE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn path() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(file) = TEST_FILE.with_borrow(Clone::clone) {
        return Ok(file);
    }
    use crate::machine::paths;
    paths::env_path("MERCS_CONTROLS")
        .or_else(|| paths::data_dir().map(|p| p.join("Mercs/controls.json")))
        .map(|p| p.with_extension("keyboard.json"))
        .ok_or_else(|| "No settings folder available.".into())
}

impl Profile {
    fn load() -> Result<Self, String> {
        let path = path()?;
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let p: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        if p.version != 1
            || [p.sensitivity, p.horizontal, p.vertical, p.zoom]
                .iter()
                .any(|v| !(0.05..=5.0).contains(v))
        {
            return Err("Unsupported keyboard and mouse settings.".into());
        }
        Ok(p.migrated())
    }

    /// **A profile saved before an action existed keeps every key it
    /// chose.** Align legs to torso arrived with `F` as its default (item
    /// 21). A player who had already put `F` on something of their own
    /// (Nearest friendly kept there, or anything moved onto it) keeps that:
    /// the new action comes to them unbound, to be given a key in the
    /// editor, instead of two actions answering one key. A profile that
    /// never used `F` gets the default. Applying it again changes nothing.
    ///
    /// **The weapon grid's five actions likewise** (item 29): a profile
    /// that had bound an arrow or Right Ctrl (on the trigger, where it was a
    /// default, or anywhere else) keeps that binding, and the action whose
    /// default it is comes unbound.
    fn migrated(mut self) -> Self {
        let defaults = [
            (ALIGN_LEGS, ALIGN_LEGS_DEFAULT),
            (SEARCHLIGHT, SEARCHLIGHT_DEFAULT),
            (MASC, MASC_DEFAULT),
            (AEROTECH_STRIKE, AEROTECH_STRIKE_DEFAULT),
            (AEROTECH_RECALL, AEROTECH_RECALL_DEFAULT),
        ]
        .into_iter()
        .chain(GRID_ACTIONS.iter().map(|(name, input, _)| (*name, *input)));
        for (name, input) in defaults {
            if self.assignments.contains_key(name) {
                continue;
            }
            let taken = self
                .assignments
                .values()
                .flatten()
                .flatten()
                .any(|b| b.input == input);
            if taken {
                self.assignments.insert(name.to_owned(), [None, None]);
            }
        }
        self
    }

    fn save(&self) -> Result<(), String> {
        self.save_to(path()?)
    }
    fn save_to(&self, path: PathBuf) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|()| fs::write(&temp, data))
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|e| format!("Cannot save controls. {e}"))
    }

    fn slots<'a>(&'a self, row: &'a Action) -> &'a [Option<Binding>; 2] {
        self.assignments.get(row.name).unwrap_or(&row.defaults)
    }

    fn slot_mut(&mut self, index: usize, slot: usize) -> &mut Option<Binding> {
        let row = &catalogue()[index];
        &mut self
            .assignments
            .entry(row.name.into())
            .or_insert_with(|| row.defaults.clone())[slot]
    }

    /// **Every action `input` is given to**, in the page's order, each with
    /// its slot: more than one where the player kept both.
    fn owners(&self, input: &str) -> Vec<(usize, usize)> {
        catalogue()
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                self.slots(row)
                    .iter()
                    .position(|b| b.as_ref().is_some_and(|b| b.input == input))
                    .map(|s| (i, s))
            })
            .collect()
    }

    /// **An action's inputs written out, its defaults too**: an action the
    /// saved file does not name comes unbound where another has its default
    /// ([`Self::migrated`]), and two the player gave one input keep it.
    fn write_out(&mut self, index: usize) {
        let _ = self.slot_mut(index, 0);
    }

    #[cfg(test)]
    fn find(&self, input: &str) -> Option<(usize, usize)> {
        self.owners(input).first().copied()
    }
}

fn physical(event: &WindowEvent) -> Option<(String, bool)> {
    match event {
        WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
            let PhysicalKey::Code(key) = event.physical_key else {
                return None;
            };
            Some((format!("{key:?}"), event.state.is_pressed()))
        }
        WindowEvent::MouseInput { state, button, .. } => {
            Some((format!("Mouse{button:?}"), state.is_pressed()))
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let y = match delta {
                MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                MouseScrollDelta::PixelDelta(p) => p.y,
            };
            (y != 0.).then(|| (if y > 0. { "WheelUp" } else { "WheelDown" }.into(), true))
        }
        _ => None,
    }
}

#[derive(Default)]
pub struct Flight {
    profile: Profile,
    /// Each input held, and the actions it holds.
    held: BTreeMap<String, Vec<usize>>,
    toggled: std::collections::BTreeSet<(usize, usize)>,
    residual: (f64, f64),
}

impl Flight {
    pub fn load() -> Self {
        Self {
            profile: Profile::load().unwrap_or_else(|e| {
                eprintln!("Controls: {e}");
                Profile::default()
            }),
            ..Self::default()
        }
    }
    /// **Every action with the inputs that do it now**, in the page's order:
    /// its category, its name and its inputs, for a page that only shows
    /// them.
    #[must_use]
    pub fn bindings(&self) -> Vec<(&'static str, &'static str, String)> {
        catalogue()
            .iter()
            .map(|row| {
                let inputs: Vec<String> = self
                    .profile
                    .slots(row)
                    .iter()
                    .flatten()
                    .map(|b| {
                        let toggle = if b.toggle { " (toggle)" } else { "" };
                        format!("{}{toggle}", label(&b.input))
                    })
                    .collect();
                let inputs = if inputs.is_empty() {
                    "\u{2014}".to_owned()
                } else {
                    inputs.join(" / ")
                };
                (row.category, row.name, inputs)
            })
            .collect()
    }
    pub fn clear(&mut self) {
        self.held.clear();
        self.toggled.clear();
        self.residual = (0., 0.);
    }
    /// What the event does: a command for each action its input is given to.
    pub fn event(&mut self, event: &WindowEvent, shift: bool, alt: bool) -> Vec<(Command, bool)> {
        physical(event).map_or_else(Vec::new, |(input, down)| {
            self.changes(input, down, shift, alt)
        })
    }
    fn active(&self, index: usize) -> bool {
        self.held.values().flatten().any(|&i| i == index)
            || self.toggled.iter().any(|&(i, _)| i == index)
    }
    /// **Every command an input's press or release gives**: one for each
    /// action it is bound to, in the page's order. A press with Shift or Alt
    /// held is the chord's where the chord is bound, and the bare input's
    /// where it is not.
    pub fn changes(
        &mut self,
        input: String,
        down: bool,
        shift: bool,
        alt: bool,
    ) -> Vec<(Command, bool)> {
        let rows = catalogue();
        if !down {
            let let_go = self.held.remove(&input).unwrap_or_default();
            return let_go
                .into_iter()
                .filter(|&i| !self.active(i))
                .map(|i| (rows[i].command, false))
                .collect();
        }
        if self.held.contains_key(&input) {
            return Vec::new();
        }
        let mut owners = self.profile.owners(&chord(&input, shift, alt));
        if owners.is_empty() {
            owners = self.profile.owners(&input);
        }
        let wheel = input.starts_with("Wheel");
        let mut commands = Vec::new();
        let mut held = Vec::new();
        for (i, s) in owners {
            let row = &rows[i];
            let before = self.active(i);
            let toggle = self.profile.slots(row)[s]
                .as_ref()
                .is_some_and(|b| b.toggle);
            let after = if row.continuous && toggle {
                if !self.toggled.remove(&(i, s)) {
                    self.toggled.insert((i, s));
                }
                self.active(i)
            } else if !wheel {
                held.push(i);
                true
            } else {
                // A wheel's step has no release: a press's action alone.
                !row.continuous
            };
            if before != after {
                commands.push((row.command, after));
            }
        }
        if !held.is_empty() {
            self.held.insert(input, held);
        }
        commands
    }

    /// [`Self::changes`] for an input one action has.
    #[cfg(test)]
    fn change(
        &mut self,
        input: String,
        down: bool,
        shift: bool,
        alt: bool,
    ) -> Option<(Command, bool)> {
        let commands = self.changes(input, down, shift, alt);
        assert!(commands.len() < 2, "{commands:?}");
        commands.first().copied()
    }

    /// The defaults with `inputs` (an action, its slot, its input) over
    /// them, saved and loaded.
    #[cfg(test)]
    pub fn bound(inputs: &[(&str, usize, &str)]) -> Self {
        let mut profile = Profile::default();
        for (name, slot, input) in inputs {
            let index = catalogue().iter().position(|row| row.name == *name);
            *profile.slot_mut(index.expect("an action"), *slot) = binding(input);
        }
        let saved = serde_json::to_vec(&profile).unwrap();
        Self {
            profile: serde_json::from_slice::<Profile>(&saved)
                .unwrap()
                .migrated(),
            ..Self::default()
        }
    }

    /// Whether throttle down goes on past zero into reverse.
    pub fn throttle_through_zero(&self) -> bool {
        self.profile.throttle_through_zero
    }

    pub fn motion(&mut self, delta: (f64, f64), zoomed: bool, seconds: f32) -> (f64, f64) {
        let p = &self.profile;
        let gain = p.sensitivity * if zoomed { p.zoom } else { 1. };
        let x = delta.0 * gain * p.horizontal + self.residual.0;
        let y = delta.1 * gain * p.vertical * if p.invert_y { -1. } else { 1. } + self.residual.1;
        let keep = if p.smoothing {
            (-f64::from(seconds.max(0.0)) / 0.025).exp()
        } else {
            0.
        };
        self.residual = (x * keep, y * keep);
        (x - self.residual.0, y - self.residual.1)
    }
}

/// What an action's row says beside its name, where its name alone would
/// mislead. The name is the saved profile's key and stays as it is.
/// **What a hovercraft seat does with the movement keys** (tester feedback
/// item 30, `RULE` 143): shown on the page under *Movement and look*. A
/// plain constant: the launcher builds this file without the simulation.
pub const HOVER_STRAFE_NOTE: &str = "In a hovercraft (the Pegasus on Freedom Fight), under Enhanced rules: Turn left and Turn right strafe, and the mouse, Pan left and Pan right turn the hull. The pad's left stick strafes and its right stick turns.";

fn note(action: &str) -> Option<&'static str> {
    match action {
        "Image enhancement" => Some("Clan Mechs only"),
        // ADR 0314: it rides the sun's shadow map.
        SEARCHLIGHT => Some("Enhanced only; needs shadows (Medium and up)"),
        MASC => Some("On a Mech fitted with it"),
        AEROTECH_STRIKE => Some("Enhanced only; a hired aerotech attacks your target"),
        AEROTECH_RECALL => Some("Enhanced only; a hired aerotech rejoins you"),
        // The hovercraft seat (item 30).
        "Turn left" | "Turn right" => Some("Strafes in a hovercraft (Enhanced)"),
        "Pan left" | "Pan right" => Some("Turns the hull in a hovercraft (Enhanced)"),
        _ => None,
    }
}

fn label(input: &str) -> String {
    input
        .replace("Key", "")
        .replace("Digit", "")
        .replace("Mouse", "Mouse ")
        .replace("Wheel", "Wheel ")
        .replace("Numpad", "Pad ")
        .replace("Control", "Ctrl ")
}

/// **The throttle keys' setting** and what the page says of it.
const THROUGH_ZERO: &str = "Decrease throttle also reverses";
const THROUGH_ZERO_HINT: &str = "Decrease throttle stops at zero. Press it again to back up. Increase throttle comes back the same way.";

/// The actions `rows` names, as a sentence lists them.
fn names(rows: &[(usize, usize)]) -> String {
    let names: Vec<_> = rows.iter().map(|&(row, _)| catalogue()[row].name).collect();
    names.join(", ")
}

/// The mouse's sensitivities' sliders: their range and step.
const SENSITIVITY_RANGE: std::ops::RangeInclusive<f64> = 0.05..=5.0;
const SENSITIVITY_STEP: f64 = 0.05;

/// **A question the page waits on**: what it asks, the profile a yes gives,
/// the one that leaves the input with every action too (`None`: the question
/// is not about an input), and the action whose row asks it (`None`: *Reset
/// all*'s own).
#[derive(Debug)]
struct Question {
    message: String,
    next: Profile,
    both: Option<Profile>,
    row: Option<usize>,
}

#[derive(Default, Debug)]
pub struct Editor {
    profile: Profile,
    search: String,
    waiting: Option<(usize, usize)>,
    pending: Option<Question>,
    /// The height the asking row had before it asked, kept while it does.
    asking_height: f32,
    /// The slot pressed with the focus on it (the pad's or Tab's press),
    /// which has the focus again once its question is over.
    return_focus: Option<(usize, usize)>,
    shift: bool,
    alt: bool,
    message: String,
    invalid: bool,
    dirty: bool,
}

impl Editor {
    pub fn reload(&mut self) {
        *self = Self::default();
        match Profile::load() {
            Ok(profile) => self.profile = profile,
            Err(e) => {
                self.invalid = true;
                self.message = e;
            }
        }
    }
    pub fn cancel(&mut self) {
        self.waiting = None;
        self.pending = None;
    }
    pub fn event(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::ModifiersChanged(m) = event {
            self.shift = m.state().shift_key();
            self.alt = m.state().alt_key();
        }
        if matches!(event, WindowEvent::Focused(false)) {
            self.cancel();
            self.shift = false;
            self.alt = false;
        }
        if self.waiting.is_none() {
            return false;
        }
        let Some((input, down)) = physical(event) else {
            return false;
        };
        if down {
            self.take(input);
        }
        true
    }

    /// The input pressed while an action waits for one.
    fn take(&mut self, input: String) {
        let Some((i, s)) = self.waiting else {
            return;
        };
        match input.as_str() {
            "Escape" => {
                self.waiting = None;
                self.message.clear();
            }
            "ShiftLeft" | "ShiftRight" | "AltLeft" | "AltRight" => {}
            "Enter" | "NumpadEnter" | "Backquote" | "SuperLeft" | "SuperRight" => {
                self.message = "Reserved for menus, chat or the system.".into()
            }
            _ => {
                let input = chord(&input, self.shift, self.alt);
                if input.contains("Wheel") && catalogue()[i].continuous {
                    self.message = "Select a key or mouse button for this held action.".into();
                } else {
                    self.waiting = None;
                    self.assign(i, s, input);
                }
            }
        }
    }

    fn assign(&mut self, i: usize, s: usize, input: String) {
        let owners = self.profile.owners(&input);
        if owners.contains(&(i, s)) {
            return;
        }
        let mut next = self.profile.clone();
        // The action's other slot gives the input up: nobody loses it.
        for &(_, slot) in owners.iter().filter(|(row, _)| *row == i) {
            *next.slot_mut(i, slot) = None;
        }
        *next.slot_mut(i, s) = binding(&input);
        let others: Vec<_> = owners.into_iter().filter(|(row, _)| *row != i).collect();
        let message = format!(
            "{} is assigned to {}. Use it for {} too?",
            label(&input),
            names(&others),
            catalogue()[i].name
        );
        self.settle(i, next, &others, message);
    }

    fn reset_row(&mut self, i: usize) {
        let row = &catalogue()[i];
        let mut next = self.profile.clone();
        next.assignments.remove(row.name);
        let mut others = Vec::new();
        for b in row.defaults.iter().flatten() {
            others.extend(next.owners(&b.input).into_iter().filter(|(j, _)| *j != i));
        }
        let message = format!(
            "The default is assigned to {}. Use it here too?",
            names(&others)
        );
        self.settle(i, next, &others, message);
    }

    /// **`next` taken at once, or asked about** where `others` have an input
    /// it gives to action `i`: *Keep both* leaves it with them all, and
    /// *Replace* takes it from them.
    fn settle(&mut self, i: usize, next: Profile, others: &[(usize, usize)], message: String) {
        if others.is_empty() {
            self.profile = next;
            self.dirty = true;
            return;
        }
        let (mut both, mut next) = (next.clone(), next);
        both.write_out(i);
        for &(row, slot) in others {
            both.write_out(row);
            *next.slot_mut(row, slot) = None;
        }
        self.pending = Some(Question {
            message,
            next,
            both: Some(both),
            row: Some(i),
        });
    }

    /// **What the page waits for, in the place that asked for it**: an
    /// action's row for its key or its conflict, *Reset all*'s line for its
    /// own. The rest of the page stays drawn and takes no presses, so the
    /// list keeps its place.
    fn ask(&mut self, ui: &mut egui::Ui) {
        if self.waiting.is_some() {
            ui.strong("Press a key or mouse button, or scroll the wheel.");
            ui.label("Shift and Alt are optional. Esc cancels.");
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
        } else if let Some(question) = &self.pending {
            ui.strong(&question.message);
            // An input's question has the flight devices' three answers.
            let keep = question
                .both
                .is_some()
                .then(|| crate::ui::follow_pad_focus(ui.button("Keep both")));
            let yes = if keep.is_some() { "Replace" } else { "Confirm" };
            let yes = crate::ui::follow_pad_focus(ui.button(yes));
            // A pad's press asked: its focus is on the first answer.
            if self.return_focus.is_some() && ui.memory(|m| m.focused().is_none()) {
                keep.as_ref().unwrap_or(&yes).request_focus();
            }
            let kept = keep.is_some_and(|keep| keep.clicked());
            if (kept || yes.clicked())
                && let Some(question) = self.pending.take()
            {
                self.profile = question.both.filter(|_| kept).unwrap_or(question.next);
                self.dirty = true;
            }
            if crate::ui::follow_pad_focus(ui.button("Cancel")).clicked() {
                self.cancel();
            }
        }
        ui.ctx().request_repaint();
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        if self.invalid {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.message);
            ui.label("Using defaults. The unreadable profile has been left untouched.");
            if ui.button("Reload profile").clicked() {
                self.reload();
            }
            return;
        }
        // **The list stays drawn while the page waits for a key or an answer**
        // ([`Self::ask`]): a page of the prompt alone was too short to
        // scroll, and the list came back at its top.
        let asking = match (&self.waiting, &self.pending) {
            (Some((i, _)), _) => Some(Some(*i)),
            (None, Some(question)) => Some(question.row),
            (None, None) => None,
        };
        let free = asking.is_none();
        // **The pad follows its focus down the page**
        // (`ui::follow_pad_focus`): every control of the page counts, so a
        // step goes on past the fold; the keyboard and the pointer are left
        // as they were.
        let pad = crate::ui::follow_pad_focus;
        // **The pad's Left and Right step a ringed slider's value** by the
        // slider's own step (`ui::pad_slider`).
        let slider = |ui: &mut egui::Ui, value: &mut f64| {
            let mut response = ui.add(
                egui::Slider::new(&mut *value, SENSITIVITY_RANGE)
                    .step_by(SENSITIVITY_STEP)
                    .fixed_decimals(2),
            );
            crate::ui::pad_slider(&mut response, value, SENSITIVITY_RANGE, SENSITIVITY_STEP);
            pad(response).changed()
        };
        ui.horizontal_wrapped(|ui| {
            if !free {
                ui.disable();
            }
            ui.label("Sensitivity");
            self.dirty |= slider(ui, &mut self.profile.sensitivity);
            if pad(ui.button("Reset mouse")).clicked() {
                self.profile = Profile {
                    assignments: std::mem::take(&mut self.profile.assignments),
                    throttle_through_zero: self.profile.throttle_through_zero,
                    ..Profile::default()
                };
                self.dirty = true;
            }
            self.dirty |= pad(ui.checkbox(&mut self.profile.invert_y, "Invert Y")).changed();
            self.dirty |= pad(ui.checkbox(&mut self.profile.smoothing, "Smoothing")).changed();
        });
        let axes = ui
            .add_enabled_ui(free, |ui| {
                ui.collapsing("Axis and zoom sensitivity", |ui| {
                    egui::Grid::new("mouse-settings").show(ui, |ui| {
                        for (text, value) in [
                            ("Horizontal", &mut self.profile.horizontal),
                            ("Vertical", &mut self.profile.vertical),
                            ("Zoom multiplier", &mut self.profile.zoom),
                        ] {
                            ui.label(text);
                            self.dirty |= slider(ui, value);
                            ui.end_row();
                        }
                    });
                })
            })
            .inner;
        pad(axes.header_response);
        ui.horizontal_wrapped(|ui| {
            if !free {
                ui.disable();
            }
            let on = &mut self.profile.throttle_through_zero;
            self.dirty |= pad(ui.checkbox(on, THROUGH_ZERO)).changed();
            ui.weak(THROUGH_ZERO_HINT);
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            // *Reset all* asks on its own line.
            if asking == Some(None) {
                self.ask(ui);
                return;
            }
            if !free {
                ui.disable();
            }
            pad(ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Find an action or input")
                    .desired_width(200.),
            ));
            if pad(ui.button("Reset all")).clicked() {
                ui.ctx().request_repaint();
                self.pending = Some(Question {
                    message: "Restore all keyboard and mouse defaults?".into(),
                    next: Profile::default(),
                    both: None,
                    row: None,
                });
            }
            if free && !self.message.is_empty() {
                ui.label(&self.message);
            }
        });
        ui.label("Select either binding to change it. Use × to clear it. Toggle stays on until you press again.");
        let query = self.search.trim().to_lowercase();
        // Which actions have each input, for the rows that share one.
        let mut sharing: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, row) in catalogue().iter().enumerate() {
            for b in self.profile.slots(row).iter().flatten() {
                sharing.entry(b.input.clone()).or_default().push(i);
            }
        }
        let mut category = "";
        for (i, row) in catalogue().iter().enumerate() {
            let slots = self.profile.slots(row).clone();
            if !query.is_empty()
                && !row.category.to_lowercase().contains(&query)
                && !row.name.to_lowercase().contains(&query)
                && !slots
                    .iter()
                    .flatten()
                    .any(|b| label(&b.input).to_lowercase().contains(&query))
            {
                continue;
            }
            if category != row.category {
                category = row.category;
                ui.separator();
                ui.strong(category);
                // A hovercraft seat strafes (item 30): said once, under the
                // keys it changes.
                if category == "Movement and look" {
                    ui.label(HOVER_STRAFE_NOTE);
                }
            }
            let here = asking == Some(Some(i));
            let drawn = ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if here {
                        ui.add_sized([158., 26.], egui::Label::new(row.name));
                        self.ask(ui);
                        return;
                    }
                    if !free {
                        ui.disable();
                    }
                    let name = ui.add_sized([158., 26.], egui::Label::new(row.name));
                    if let Some(note) = note(row.name) {
                        name.on_hover_text(note);
                    }
                    for (s, slot) in slots.iter().enumerate() {
                        let name = slot
                            .as_ref()
                            .map_or_else(|| "Bind".into(), |b| label(&b.input));
                        ui.push_id(s, |ui| {
                            let button = pad(ui.add_sized([105., 26.], egui::Button::new(name)));
                            if free && self.return_focus == Some((i, s)) {
                                self.return_focus = None;
                                button.request_focus();
                            }
                            if button.clicked() {
                                self.message.clear();
                                ui.ctx().request_repaint();
                                self.waiting = Some((i, s));
                                self.return_focus = button.has_focus().then_some((i, s));
                            }
                            if pad(ui.add_enabled(slot.is_some(), egui::Button::new("×")))
                                .on_hover_text("Clear this input")
                                .clicked()
                            {
                                *self.profile.slot_mut(i, s) = None;
                                self.dirty = true;
                            }
                            if row.continuous
                                && let Some(b) = slot
                            {
                                let mut toggle = b.toggle;
                                if pad(ui.checkbox(&mut toggle, "Toggle")).changed()
                                    && let Some(binding) = self.profile.slot_mut(i, s)
                                {
                                    binding.toggle = toggle;
                                    self.dirty = true;
                                }
                            }
                        });
                    }
                    let default = row
                        .defaults
                        .iter()
                        .flatten()
                        .map(|b| label(&b.input))
                        .collect::<Vec<_>>()
                        .join(" / ");
                    if pad(ui.small_button("Reset"))
                        .on_hover_text(format!("Default · {default}"))
                        .clicked()
                    {
                        self.reset_row(i);
                    }
                    if let Some(note) = note(row.name) {
                        ui.weak(note);
                    }
                    for b in slots.iter().flatten() {
                        let others: Vec<_> = sharing
                            .get(&b.input)
                            .into_iter()
                            .flatten()
                            .filter(|&&other| other != i)
                            .map(|&other| (other, 0))
                            .collect();
                        if !others.is_empty() {
                            ui.weak(format!("{} is also {}", label(&b.input), names(&others)));
                        }
                    }
                });
            });
            // The asking row keeps the height it had, so nothing under it
            // moves unless what it asks needs more.
            let height = drawn.response.rect.height();
            if here {
                ui.add_space((self.asking_height - height).max(0.));
            } else if free {
                let asks = self.waiting.map(|(row, _)| row);
                if asks.or(self.pending.as_ref().and_then(|q| q.row)) == Some(i) {
                    self.asking_height = height;
                }
            }
        }
        if self.waiting.is_some() || self.pending.is_some() {
            ui.ctx().request_repaint();
        }
        if self.dirty && !ui.ctx().input(|i| i.pointer.any_down()) {
            self.dirty = false;
            self.message = match self.profile.save() {
                Ok(()) => "Saved".into(),
                Err(e) => e,
            };
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    /// **The page says a hovercraft strafes** (item 30): the note names
    /// four actions the page lists, by the names it lists them under, and
    /// each of the four carries its own hover note.
    #[test]
    fn the_page_says_a_hovercraft_seat_strafes() {
        for name in ["Turn left", "Turn right", "Pan left", "Pan right"] {
            assert!(super::HOVER_STRAFE_NOTE.contains(name), "{name}");
            assert!(
                super::catalogue()
                    .iter()
                    .any(|row| row.name == name && row.category == "Movement and look"),
                "{name} is listed under Movement and look"
            );
            assert!(super::note(name).is_some_and(|n| n.contains("hovercraft")));
        }
        assert!(super::HOVER_STRAFE_NOTE.contains("strafe"));
    }

    use super::*;

    #[test]
    fn every_default_has_one_owner_and_releases_with_modifiers_changed() {
        let mut inputs = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for row in catalogue() {
            assert!(names.insert(row.name));
            for b in row.defaults.iter().flatten() {
                assert!(inputs.insert(&b.input), "{}", b.input);
                let mut f = Flight::default();
                let input = b.input.split('+').next_back().unwrap();
                assert_eq!(
                    f.change(
                        input.into(),
                        true,
                        b.input.starts_with("Shift+"),
                        b.input.starts_with("Alt+")
                    ),
                    Some((row.command, true))
                );
                assert_eq!(f.change(input.into(), true, false, false), None);
                assert_eq!(
                    f.change(input.into(), false, false, false),
                    Some((row.command, false))
                );
            }
        }
    }

    fn row(name: &str) -> usize {
        catalogue()
            .iter()
            .position(|row| row.name == name)
            .unwrap_or_else(|| panic!("no action {name}"))
    }

    const ALIGN: Command = Command::Key(KeyCode::Home, true, false);
    const RECENTRE: Command = Command::Key(KeyCode::Home, false, false);
    const FRIENDLY: Command = Command::Key(KeyCode::KeyF, false, false);

    /// **Align legs to torso is on `F`, one press a press** (item 21): `F`
    /// sends the alignment and nothing else, a held `F` sends it once, Home
    /// still recentres the torso (with Shift or without), End, Insert and
    /// keypad 5 are what they were, and Nearest friendly has no key.
    #[test]
    fn f_aligns_the_legs_and_home_still_recentres_the_torso() {
        let align = row(ALIGN_LEGS);
        assert_eq!(catalogue()[align].command, ALIGN);
        assert_eq!(catalogue()[align].category, "Systems and view");
        assert!(!catalogue()[align].continuous);
        let profile = Profile::default();
        assert_eq!(profile.find("KeyF"), Some((align, 0)));
        assert_eq!(
            profile.slots(&catalogue()[row("Nearest friendly")]),
            &[None, None]
        );
        assert_eq!(catalogue()[row("Nearest friendly")].command, FRIENDLY);

        let mut f = Flight::default();
        assert_eq!(
            f.change("KeyF".into(), true, false, false),
            Some((ALIGN, true))
        );
        // Still down: the window's repeats never arrive (`physical`), and a
        // second down for a held input is ignored here too.
        assert_eq!(f.change("KeyF".into(), true, false, false), None);
        assert_eq!(
            f.change("KeyF".into(), false, false, false),
            Some((ALIGN, false))
        );
        // The keys beside it keep their meaning.
        for (input, shift, command) in [
            ("Home", false, RECENTRE),
            ("Home", true, RECENTRE),
            ("End", false, Command::Key(KeyCode::End, false, false)),
            ("Insert", false, Command::Key(KeyCode::Insert, false, false)),
            (
                "Numpad5",
                false,
                Command::Key(KeyCode::Numpad5, false, false),
            ),
        ] {
            assert_eq!(
                f.change(input.into(), true, shift, false),
                Some((command, true)),
                "{input}"
            );
            f.change(input.into(), false, shift, false);
        }
        // Focus lost with the key down: nothing is left held.
        f.change("KeyF".into(), true, false, false);
        f.clear();
        assert!(!f.active(align));
        assert_eq!(
            f.change("KeyF".into(), true, false, false),
            Some((ALIGN, true))
        );
    }

    /// **The MASC is on `J`** (`RULE` 147): the original's `v` switches the
    /// view here. Its `Alt` chord stays the lance's, and a profile that had
    /// put `J` to another use keeps it, the MASC unbound there.
    #[test]
    fn masc_is_on_j_and_leaves_a_saved_j_alone() {
        let masc = Command::Key(KeyCode::KeyJ, false, false);
        let row = catalogue()
            .iter()
            .position(|action| action.name == MASC)
            .expect("the MASC has a row");
        assert_eq!(catalogue()[row].command, masc);
        assert_eq!(Profile::default().find("KeyJ"), Some((row, 0)));
        // The lance's order beside it is its own.
        assert!(
            Profile::default()
                .find("Alt+KeyJ")
                .is_some_and(|at| at.0 != row)
        );
        // A profile that had put J on something keeps it there, and the MASC
        // comes to it unbound.
        let mut older = Profile::default();
        older
            .assignments
            .insert("Autopilot".into(), [binding("KeyJ"), None]);
        let older = older.migrated();
        assert_eq!(older.assignments[MASC], [None, None]);
        assert!(older.find("KeyJ").is_some_and(|at| at.0 != row));
    }

    /// **The aerotech's two orders are on the original's chords** (`RULE`
    /// 149), have rows to rebind, and leave plain `X` and `C` to the radar
    /// and the free look.
    #[test]
    fn the_aerotechs_orders_are_alt_x_and_alt_c() {
        for (name, input, code, plain) in [
            (AEROTECH_STRIKE, "Alt+KeyX", KeyCode::KeyX, "Radar zoom in"),
            (AEROTECH_RECALL, "Alt+KeyC", KeyCode::KeyC, "Free look"),
        ] {
            let row = catalogue()
                .iter()
                .position(|action| action.name == name)
                .expect("the order has a row");
            assert_eq!(catalogue()[row].command, Command::Key(code, false, true));
            assert_eq!(Profile::default().find(input), Some((row, 0)));
            let own = Profile::default().find(input.trim_start_matches("Alt+"));
            assert_eq!(own.map(|(row, _)| catalogue()[row].name), Some(plain));
            // A profile that had the chord on something keeps it there.
            let mut older = Profile::default();
            older
                .assignments
                .insert("Autopilot".into(), [binding(input), None]);
            assert_eq!(older.migrated().assignments[name], [None, None]);
        }
    }

    /// **The searchlight is `Shift+L`**, beside light amplification's `L`
    /// (the touch overlay's OPTICS button holds both): its own row under
    /// *Systems and view*, rebindable like any other, a press a press; `L`
    /// alone still light amplification; the row says what it needs. A
    /// profile that had put `Shift+L` to another use keeps it, and the
    /// searchlight comes unbound there.
    #[test]
    fn searchlight_is_shift_l_beside_light_amplification() {
        const SEARCHLIGHT: Command = Command::Key(KeyCode::KeyL, true, false);
        const AMPLIFICATION: Command = Command::Key(KeyCode::KeyL, false, false);
        let searchlight = row("Searchlight");
        assert_eq!(catalogue()[searchlight].command, SEARCHLIGHT);
        assert_eq!(catalogue()[searchlight].category, "Systems and view");
        assert!(!catalogue()[searchlight].continuous);
        assert!(
            note("Searchlight").is_some_and(|n| n.contains("Enhanced") && n.contains("shadows"))
        );
        let mut f = Flight::default();
        assert_eq!(
            f.change("KeyL".into(), true, true, false),
            Some((SEARCHLIGHT, true))
        );
        assert_eq!(
            f.change("KeyL".into(), false, true, false),
            Some((SEARCHLIGHT, false))
        );
        assert_eq!(
            f.change("KeyL".into(), true, false, false),
            Some((AMPLIFICATION, true))
        );
        f.change("KeyL".into(), false, false, false);
        let mut older = Profile::default();
        older
            .assignments
            .insert("Zoom".to_owned(), [binding("Shift+KeyL"), binding("KeyZ")]);
        let older = older.migrated();
        assert_eq!(older.find("Shift+KeyL"), Some((row("Zoom"), 0)));
        assert_eq!(older.slots(&catalogue()[searchlight]), &[None, None]);
        assert_eq!(
            Profile::default().migrated().find("Shift+KeyL"),
            Some((searchlight, 0))
        );
    }

    /// The alignment is rebound, given a second key, cleared and reset like
    /// any other action, and its conflicts are asked about, not taken.
    #[test]
    fn the_alignment_rebinds_clears_resets_and_asks_before_taking_a_key() {
        let align = row(ALIGN_LEGS);
        let friendly = row("Nearest friendly");
        let mut e = Editor::default();
        // A free key: taken at once. An alternate beside it.
        e.assign(align, 0, "F13".into());
        assert!(e.pending.is_none());
        e.assign(align, 1, "Shift+Home".into());
        assert!(e.pending.is_none(), "Shift+Home is nobody's by default");
        let mut f = Flight {
            profile: e.profile.clone(),
            ..Default::default()
        };
        assert_eq!(
            f.change("F13".into(), true, false, false),
            Some((ALIGN, true))
        );
        f.change("F13".into(), false, false, false);
        assert_eq!(
            f.change("Home".into(), true, true, false),
            Some((ALIGN, true))
        );
        f.change("Home".into(), false, true, false);
        assert_eq!(
            f.change("Home".into(), true, false, false),
            Some((RECENTRE, true))
        );
        f.change("Home".into(), false, false, false);
        assert_eq!(
            f.change("KeyF".into(), true, false, false),
            None,
            "F is free again"
        );
        // Nearest friendly can take F back, with no question: it is free.
        e.assign(friendly, 0, "KeyF".into());
        assert!(e.pending.is_none());
        assert_eq!(e.profile.find("KeyF"), Some((friendly, 0)));
        // A key somebody has: the editor asks, and Cancel leaves both alone.
        let before = e.profile.clone();
        e.assign(align, 0, "KeyT".into());
        let question = e.pending.as_ref().expect("a question").message.clone();
        assert!(
            question.contains("Next target") && question.contains(ALIGN_LEGS),
            "{question}"
        );
        e.cancel();
        assert_eq!(e.profile, before);
        // Cleared: no key sends it.
        *e.profile.slot_mut(align, 0) = None;
        *e.profile.slot_mut(align, 1) = None;
        let mut f = Flight {
            profile: e.profile.clone(),
            ..Default::default()
        };
        assert_eq!(f.change("F13".into(), true, false, false), None);
        // Reset: F again, which Nearest friendly now holds, so it asks.
        e.reset_row(align);
        let question = e.pending.as_ref().expect("a question").message.clone();
        assert!(question.contains("Nearest friendly"), "{question}");
        e.profile = e.pending.take().unwrap().next;
        assert_eq!(e.profile.find("KeyF"), Some((align, 0)));
        assert_eq!(e.profile.slots(&catalogue()[friendly]), &[None, None]);
        // Reset all is the shipped state.
        assert_eq!(Profile::default().find("KeyF"), Some((align, 0)));
    }

    /// **A profile saved before the action existed keeps the keys it chose.**
    #[test]
    fn an_older_profile_keeps_f_where_its_player_put_it() {
        let align = row(ALIGN_LEGS);
        let load = |json: &str| {
            let profile: Profile = serde_json::from_str(json).unwrap();
            profile.migrated()
        };
        // Untouched defaults: the new action takes F, as on a new install.
        let plain = load(r#"{"version":1,"assignments":{}}"#);
        assert_eq!(plain.find("KeyF"), Some((align, 0)));
        // Nearest friendly kept on F on purpose (its alternate changed, so
        // the row was saved): it keeps F and the new action is unbound.
        let kept = load(
            r#"{"version":1,"assignments":{"Nearest friendly":[{"input":"KeyF"},{"input":"MouseBack"}]}}"#,
        );
        assert_eq!(kept.find("KeyF"), Some((row("Nearest friendly"), 0)));
        assert_eq!(kept.slots(&catalogue()[align]), &[None, None]);
        let mut f = Flight {
            profile: kept.clone(),
            ..Default::default()
        };
        assert_eq!(
            f.change("KeyF".into(), true, false, false),
            Some((FRIENDLY, true))
        );
        // Another action moved onto F: the same.
        let moved = load(r#"{"version":1,"assignments":{"Inspect":[{"input":"KeyF"},null]}}"#);
        assert_eq!(moved.find("KeyF"), Some((row("Inspect"), 0)));
        assert_eq!(moved.slots(&catalogue()[align]), &[None, None]);
        // A profile that moved Nearest friendly off F: F is the new action's.
        let off =
            load(r#"{"version":1,"assignments":{"Nearest friendly":[{"input":"F14"},null]}}"#);
        assert_eq!(off.find("KeyF"), Some((align, 0)));
        assert_eq!(off.find("F14"), Some((row("Nearest friendly"), 0)));
        // Migrating twice, and a profile that already chose for the new
        // action, change nothing.
        assert_eq!(kept.clone().migrated(), kept);
        let chose = load(
            r#"{"version":1,"assignments":{"Align legs to torso":[{"input":"KeyJ"},null],"Inspect":[{"input":"KeyF"},null]}}"#,
        );
        assert_eq!(chose.find("KeyJ"), Some((align, 0)));
        assert_eq!(chose.clone().migrated(), chose);
    }

    /// **The weapon grid's keys** (tester feedback item 29): on a new
    /// install the arrows move the cursor and Right Ctrl toggles, Left Ctrl
    /// alone fires; a profile that had saved the trigger's row with Right
    /// Ctrl on it keeps it there and the toggle comes unbound; one that put
    /// an arrow on something else keeps it and that arrow's action comes
    /// unbound; migrating again changes nothing.
    #[test]
    fn the_weapon_grid_takes_the_arrows_and_right_ctrl_unless_a_profile_has_them() {
        let fire = row("Fire selected weapon");
        let toggle = row("Toggle weapon in group");
        let up = row("Weapon grid up");
        let load = |json: &str| {
            let profile: Profile = serde_json::from_str(json).unwrap();
            profile.migrated()
        };
        let plain = load(r#"{"version":1,"assignments":{}}"#);
        assert_eq!(plain.find("ControlRight"), Some((toggle, 0)));
        assert_eq!(plain.find("ControlLeft"), Some((fire, 0)));
        assert_eq!(plain.find("ArrowUp"), Some((up, 0)));
        let mut f = Flight {
            profile: plain.clone(),
            ..Default::default()
        };
        assert_eq!(
            f.change("ControlRight".into(), true, false, false),
            Some((Command::Grid(GRID_TOGGLE), true))
        );
        assert_eq!(
            f.change("ArrowUp".into(), true, false, false),
            Some((Command::Grid(GRID_UP), true))
        );
        // The trigger's row saved as it was (Right Ctrl its second key).
        let kept = load(
            r#"{"version":1,"assignments":{"Fire selected weapon":[{"input":"ControlLeft"},{"input":"ControlRight"}]}}"#,
        );
        assert_eq!(kept.find("ControlRight"), Some((fire, 1)));
        assert_eq!(kept.slots(&catalogue()[toggle]), &[None, None]);
        assert_eq!(
            kept.find("ArrowUp"),
            Some((up, 0)),
            "the arrows still move it"
        );
        // An arrow put on something else.
        let arrow = load(r#"{"version":1,"assignments":{"Zoom":[{"input":"ArrowUp"},null]}}"#);
        assert_eq!(arrow.find("ArrowUp"), Some((row("Zoom"), 0)));
        assert_eq!(arrow.slots(&catalogue()[up]), &[None, None]);
        assert_eq!(arrow.find("ControlRight"), Some((toggle, 0)));
        assert_eq!(kept.clone().migrated(), kept);
        assert_eq!(arrow.clone().migrated(), arrow);
    }

    #[test]
    fn alternate_mouse_and_keyboard_hold_and_toggle_independently() {
        let mut f = Flight::default();
        let group = Command::Group(0);
        assert_eq!(
            f.change("MouseLeft".into(), true, false, false),
            Some((group, true))
        );
        assert_eq!(f.change("BracketLeft".into(), true, false, false), None);
        assert_eq!(f.change("MouseLeft".into(), false, false, false), None);
        assert_eq!(
            f.change("BracketLeft".into(), false, false, false),
            Some((group, false))
        );
        let (i, s) = f.profile.find("KeyC").unwrap();
        f.profile.slot_mut(i, s).as_mut().unwrap().toggle = true;
        let look = catalogue()[i].command;
        assert_eq!(
            f.change("KeyC".into(), true, false, false),
            Some((look, true))
        );
        assert_eq!(f.change("KeyC".into(), false, false, false), None);
        assert_eq!(
            f.change("KeyC".into(), true, false, false),
            Some((look, false))
        );
        f.clear();
        assert!(!f.active(i));
    }

    #[test]
    fn remapped_reverse_releases_the_same_command() {
        let mut flight = Flight::default();
        let (row, slot) = flight.profile.find("KeyS").unwrap();
        *flight.profile.slot_mut(row, slot) = binding("Alt+F12");
        for down in [true, false] {
            assert_eq!(
                flight.change("F12".into(), down, false, down),
                Some((Command::Key(KeyCode::KeyS, false, false), down))
            );
        }
    }

    #[test]
    fn keyboard_profile_conflicts_cancel_and_round_trip() {
        let mut e = Editor::default();
        let (i, s) = e.profile.find("KeyT").unwrap();
        e.assign(i, s, "KeyW".into());
        assert!(e.pending.is_some());
        e.cancel();
        assert_eq!(e.profile, Profile::default());
        e.assign(i, s, "KeyW".into());
        e.profile = e.pending.take().unwrap().next;
        assert_eq!(e.profile.find("KeyW"), Some((i, s)));
        e.assign(i, 1, "WheelUp".into());
        e.profile.invert_y = true;
        e.profile.zoom = 0.5;
        let file =
            std::env::temp_dir().join(format!("openmercs-keyboard-{}.json", std::process::id()));
        e.profile.save_to(file.clone()).unwrap();
        let mut f = Flight {
            profile: serde_json::from_slice(&fs::read(&file).unwrap()).unwrap(),
            ..Default::default()
        };
        fs::remove_file(file).unwrap();
        assert_eq!(f.profile, e.profile);
        for _ in 0..2 {
            assert_eq!(
                f.change("WheelUp".into(), true, false, false),
                Some((catalogue()[i].command, true))
            );
        }
        assert_eq!(f.motion((12., 4.), true, 0.01), (6., -2.));
    }

    #[test]
    fn mouse_gain_does_not_depend_on_the_frame_rate() {
        for hz in [30, 60, 120] {
            let mut f = Flight::default();
            f.profile.sensitivity = 1.5;
            f.profile.vertical = 2.;
            let mut total = (0., 0.);
            for _ in 0..hz {
                let (x, y) = f.motion(
                    (120. / f64::from(hz), 60. / f64::from(hz)),
                    false,
                    1. / hz as f32,
                );
                total.0 += x;
                total.1 += y;
            }
            assert_eq!(total, (180., 180.));
        }
    }

    /// **The page as its two hosts draw it**: the editor in a vertical scroll
    /// area (the shell's Options and the launcher), its settings in a file
    /// of the test's own.
    struct Drawn {
        ctx: egui::Context,
        editor: Editor,
        size: egui::Vec2,
        /// The last pass's scroll offset.
        offset: f32,
        /// The last pass's words, each with its place.
        words: Vec<(String, egui::Rect)>,
        file: PathBuf,
    }

    impl Drawn {
        fn new(tag: &str, size: egui::Vec2) -> Self {
            let file = std::env::temp_dir().join(format!(
                "openmercs-controls-{tag}-{}.json",
                std::process::id()
            ));
            let _ = fs::remove_file(&file);
            TEST_FILE.set(Some(file.clone()));
            let mut page = Self {
                ctx: egui::Context::default(),
                editor: Editor::default(),
                size,
                offset: 0.,
                words: Vec::new(),
                file,
            };
            page.look(Vec::new());
            page
        }

        fn pass(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                events,
                ..Default::default()
            };
            let (editor, offset) = (&mut self.editor, &mut self.offset);
            let out = self.ctx.clone().run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    *offset = egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| editor.draw(ui))
                        .state
                        .offset
                        .y;
                });
            });
            self.words = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some((
                        text.galley.text().to_owned(),
                        egui::Rect::from_min_size(text.pos, text.galley.size()),
                    )),
                    _ => None,
                })
                .collect();
        }

        /// The events, and the passes a scroll or a changed page settles in.
        fn look(&mut self, events: Vec<egui::Event>) {
            self.pass(events);
            for _ in 0..30 {
                self.pass(Vec::new());
            }
        }

        fn at(&self, words: &str) -> Option<egui::Rect> {
            self.words
                .iter()
                .find(|(text, _)| text == words)
                .map(|(_, rect)| *rect)
        }

        /// How far down the screen `action`'s row stands.
        fn row(&self, action: &str) -> Option<f32> {
            self.at(action).map(|rect| rect.center().y)
        }

        fn click(&mut self, at: egui::Pos2) {
            self.pass(vec![egui::Event::PointerMoved(at)]);
            for pressed in [true, false] {
                self.pass(vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            self.look(Vec::new());
        }

        /// The button `words` in `action`'s row: the leftmost there, or on
        /// the line a narrow window wraps it to.
        fn press(&mut self, action: &str, words: &str) {
            let y = self
                .row(action)
                .unwrap_or_else(|| panic!("no row {action}"));
            let at = self
                .words
                .iter()
                .filter(|(text, rect)| text == words && rect.center().y > y - 14.)
                .map(|(_, rect)| rect.center())
                .min_by_key(|at| (((at.y - y) / 20.).round() as i32, at.x as i32))
                .unwrap_or_else(|| panic!("no {words} in {action}: {:?}", self.words));
            self.click(at);
        }

        /// An answer to a question, wherever it stands.
        fn answer(&mut self, words: &str) {
            let at = self
                .at(words)
                .unwrap_or_else(|| panic!("no {words}: {:?}", self.words))
                .center();
            self.click(at);
        }

        /// Scrolled until `action`'s row is a third of the way down.
        fn scroll_to(&mut self, action: &str) {
            for _ in 0..200 {
                let third = self.size.y / 3.;
                let by = self.row(action).map_or(-200., |y| third - y);
                if by.abs() < 1. {
                    break;
                }
                self.look(vec![
                    egui::Event::PointerMoved((self.size / 2.).to_pos2()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., by),
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
    }

    impl Drop for Drawn {
        fn drop(&mut self) {
            TEST_FILE.set(None);
            let _ = fs::remove_file(&self.file);
        }
    }

    /// **The list stays where it was while a key is chosen, and after**: the
    /// row picked keeps its place on the screen through the wait and the
    /// question, and every way out of them (a key taken, Esc, the window
    /// left, a question answered each way, a row cleared, a row reset),
    /// at the shell's width and at a narrow window's.
    #[test]
    fn choosing_a_key_leaves_the_list_where_it_was() {
        const ACTION: &str = "Inspect";
        type Way = (
            &'static str,
            fn(&mut Drawn, &mut Vec<(&'static str, Option<f32>)>),
        );
        let ways: [Way; 9] = [
            ("a key taken", |page, seen| {
                page.press(ACTION, "I");
                seen.push(("waiting", page.row(ACTION)));
                page.editor.take("F13".into());
                page.look(Vec::new());
            }),
            ("Esc", |page, seen| {
                page.press(ACTION, "I");
                seen.push(("waiting", page.row(ACTION)));
                page.editor.take("Escape".into());
                page.look(Vec::new());
            }),
            ("a key refused, then the window left", |page, seen| {
                page.press(ACTION, "I");
                page.editor.take("Enter".into());
                page.look(Vec::new());
                seen.push(("refused", page.row(ACTION)));
                page.editor.event(&WindowEvent::Focused(false));
                page.look(Vec::new());
            }),
            ("a question, cancelled", |page, seen| {
                page.press(ACTION, "I");
                page.editor.take("KeyW".into());
                page.look(Vec::new());
                seen.push(("asked", page.row(ACTION)));
                page.answer("Cancel");
            }),
            ("a question, replaced", |page, seen| {
                page.press(ACTION, "I");
                page.editor.take("KeyW".into());
                page.look(Vec::new());
                seen.push(("asked", page.row(ACTION)));
                page.answer("Replace");
            }),
            ("a question, both kept", |page, seen| {
                page.press(ACTION, "I");
                page.editor.take("KeyW".into());
                page.look(Vec::new());
                seen.push(("asked", page.row(ACTION)));
                page.answer("Keep both");
            }),
            ("cleared", |page, _| page.press(ACTION, "×")),
            ("reset", |page, _| page.press(ACTION, "Reset")),
            ("reset with a question", |page, seen| {
                let zoom = row("Zoom");
                *page.editor.profile.slot_mut(row(ACTION), 0) = None;
                *page.editor.profile.slot_mut(zoom, 0) = binding("KeyI");
                page.look(Vec::new());
                page.press(ACTION, "Reset");
                seen.push(("asked", page.row(ACTION)));
                page.answer("Replace");
            }),
        ];
        let mut failures = Vec::new();
        for (name, size) in [
            ("wide", egui::vec2(1600., 700.)),
            ("narrow", egui::vec2(420., 700.)),
        ] {
            for (way, run) in &ways {
                let mut page = Drawn::new("scroll", size);
                page.scroll_to(ACTION);
                let before = page.row(ACTION).expect("the row is on the screen");
                let offset = page.offset;
                assert!(offset > 300., "scrolled well down the list: {offset}");
                let mut seen = vec![("before", Some(before))];
                run(&mut page, &mut seen);
                seen.push(("after", page.row(ACTION)));
                println!(
                    "{name}, {way}: offset {offset} then {}, row {seen:?}",
                    page.offset
                );
                if seen
                    .iter()
                    .any(|(_, at)| at.is_none_or(|y| (y - before).abs() > 1.))
                    || (page.offset - offset).abs() > 1.
                {
                    failures.push(format!(
                        "{name}, {way}: {offset} then {}, {seen:?}",
                        page.offset
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    const FORWARD: Command = Command::Key(KeyCode::KeyW, false, false);
    const REVERSE: Command = Command::Key(KeyCode::KeyS, false, false);
    const UP: Command = Command::Key(KeyCode::Equal, false, false);
    const DOWN: Command = Command::Key(KeyCode::Minus, false, false);

    /// **One key given to two actions**, on the page as a player does it:
    /// Increase throttle's key pressed and then `W`, which Forward has;
    /// *Keep both*; the same with `S`. Both rows show the key and say so,
    /// the file saved holds both, and the flight that loads it sends both
    /// commands on the press and both on the release.
    #[test]
    fn one_key_kept_on_two_actions_is_saved_and_sends_both() {
        let mut page = Drawn::new("both", egui::vec2(1600., 1000.));
        for (action, button, input) in [
            ("Increase throttle", "Equal", "KeyW"),
            ("Decrease throttle", "Minus", "KeyS"),
        ] {
            page.press(action, button);
            page.editor.take(input.into());
            page.look(Vec::new());
            page.answer("Keep both");
        }
        assert!(page.at("W is also Forward").is_some(), "{:?}", page.words);
        assert!(page.at("W is also Increase throttle").is_some());
        assert!(page.at("S is also Reverse").is_some());
        assert!(page.at("S is also Decrease throttle").is_some());
        let mut f = Flight::load();
        assert_eq!(f.profile, page.editor.profile, "the file holds both");
        for (input, pair) in [("KeyW", [FORWARD, UP]), ("KeyS", [REVERSE, DOWN])] {
            for down in [true, false] {
                let sent = f.changes(input.into(), down, false, false);
                assert_eq!(sent, pair.map(|command| (command, down)), "{input}");
            }
        }
        // Their second keys are still their own.
        assert_eq!(
            f.change("NumpadAdd".into(), true, false, false),
            Some((UP, true))
        );
        // *Replace* takes it from every action that had it.
        page.editor.assign(row("Zoom"), 0, "KeyW".into());
        let question = page.editor.pending.take().unwrap();
        assert!(
            question.message.contains("Forward, Increase throttle"),
            "{}",
            question.message
        );
        assert_eq!(question.next.owners("KeyW"), [(row("Zoom"), 0)]);
        assert_eq!(question.both.unwrap().owners("KeyW").len(), 3);
    }

    /// **A default kept beside another action's survives a load**: `F` on
    /// Inspect and still on Align legs to torso, the arrow on Zoom and still
    /// on the grid, whichever of the two was bound last. A profile from
    /// before those actions still brings them unbound
    /// (`an_older_profile_keeps_f_where_its_player_put_it`).
    #[test]
    fn a_default_shared_by_choice_is_still_shared_after_a_load() {
        let loaded = |e: &Editor| {
            let saved = serde_json::to_vec(&e.profile).unwrap();
            serde_json::from_slice::<Profile>(&saved)
                .unwrap()
                .migrated()
        };
        for (newer, input, other) in [
            (ALIGN_LEGS, "KeyF", "Inspect"),
            ("Weapon grid up", "ArrowUp", "Zoom"),
        ] {
            let (newer, other) = (row(newer), row(other));
            let mut e = Editor::default();
            e.assign(other, 0, input.into());
            e.profile = e.pending.take().unwrap().both.unwrap();
            let mut both = vec![(newer, 0), (other, 0)];
            both.sort_unstable();
            assert_eq!(loaded(&e).owners(input), both);
            // Reset onto the shared default, both kept again.
            *e.profile.slot_mut(newer, 0) = binding("F13");
            e.reset_row(newer);
            e.profile = e.pending.take().unwrap().both.unwrap();
            assert_eq!(loaded(&e).owners(input), both);
        }
    }

    /// **Two actions on one key keep their own ways**: one set to Toggle
    /// stays on past the release that ends the other; one held by a second
    /// key too is not let go; a wheel's step sends every press's action; an
    /// action's own second slot takes its key with no question.
    #[test]
    fn two_actions_on_one_key_toggle_and_release_apart() {
        let mut f = Flight::bound(&[("Increase throttle", 0, "KeyW")]);
        f.profile
            .slot_mut(row("Forward"), 0)
            .as_mut()
            .unwrap()
            .toggle = true;
        let mut press = |input: &str, down| f.changes(input.into(), down, false, false);
        assert_eq!(press("KeyW", true), [(FORWARD, true), (UP, true)]);
        assert_eq!(press("KeyW", true), []);
        assert_eq!(press("NumpadAdd", true), []);
        assert_eq!(press("KeyW", false), [], "the keypad still holds it");
        assert_eq!(press("NumpadAdd", false), [(UP, false)]);
        assert_eq!(press("KeyW", true), [(FORWARD, false), (UP, true)]);
        let mut f = Flight::bound(&[("Zoom", 0, "WheelUp"), ("Next target", 0, "WheelUp")]);
        for _ in 0..2 {
            assert_eq!(f.changes("WheelUp".into(), true, false, false).len(), 2);
        }
        let mut e = Editor::default();
        e.assign(row("Forward"), 1, "KeyW".into());
        assert!(e.pending.is_none());
        assert_eq!(e.profile.owners("KeyW"), [(row("Forward"), 1)]);
    }

    /// **A slot pressed with the focus on it has it again afterwards**, as
    /// the pad and Tab press it: through the wait, through a question whose
    /// first answer takes the focus, and back.
    #[test]
    fn a_slot_pressed_from_the_focus_has_it_again() {
        let mut page = Drawn::new("focus", egui::vec2(1600., 700.));
        page.scroll_to("Inspect");
        let focused = |page: &Drawn| page.ctx.memory(egui::Memory::focused);
        let enter = |page: &mut Drawn| {
            let key = |pressed| egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            page.look(vec![key(true), key(false)]);
        };
        let at = page.at("I").expect("Inspect's key").center();
        let slot = page.ctx.viewport(|viewport| {
            let widgets = &viewport.prev_pass.widgets;
            let mut hit = widgets.layers().flat_map(|(_, layer)| layer.iter());
            hit.find(|w| w.sense.senses_click() && w.rect.contains(at))
                .map(|w| w.id)
        });
        let slot = slot.expect("the slot's button");
        for (input, asks) in [("F13", false), ("KeyW", true)] {
            page.ctx.memory_mut(|m| m.request_focus(slot));
            page.look(Vec::new());
            enter(&mut page);
            assert!(page.editor.waiting.is_some(), "{input}");
            page.editor.take(input.into());
            page.look(Vec::new());
            assert_eq!(page.editor.pending.is_some(), asks, "{input}");
            if asks {
                assert!(focused(&page).is_some_and(|id| id != slot));
                enter(&mut page);
                assert!(page.editor.pending.is_none());
                assert_eq!(page.editor.profile.owners("KeyW").len(), 2, "Keep both");
            }
            assert_eq!(focused(&page), Some(slot), "{input}");
        }
    }

    /// **The throttle's setting is off until it is ticked**, on the page as
    /// a player does it: ticked, it is saved, the flight that loads the file
    /// has it, and *Reset mouse* leaves it. A file from before it loads with
    /// it off and its keys as they were.
    #[test]
    fn the_throttle_setting_is_off_until_ticked() {
        let mut page = Drawn::new("through-zero", egui::vec2(1600., 700.));
        let saved = |page: &Drawn| -> serde_json::Value {
            serde_json::from_slice(&fs::read(&page.file).unwrap()).unwrap()
        };
        assert!(!Flight::load().throttle_through_zero(), "no file yet");
        page.answer("Decrease throttle also reverses");
        assert_eq!(saved(&page)["throttle_through_zero"], true);
        assert!(Flight::load().throttle_through_zero());
        page.answer("Reset mouse");
        assert_eq!(saved(&page)["throttle_through_zero"], true);
        page.answer("Decrease throttle also reverses");
        assert_eq!(saved(&page)["throttle_through_zero"], false);
        let old =
            r#"{"version":1,"sensitivity":1.5,"assignments":{"Forward":[{"input":"KeyI"},null]}}"#;
        fs::write(&page.file, old).unwrap();
        let flight = Flight::load();
        assert!(!flight.throttle_through_zero());
        assert_eq!(flight.profile.find("KeyI"), Some((row("Forward"), 0)));
    }

    /// **A build from before the setting reads a file that has it**: the
    /// profile as that build declared it, over a file saved by this one.
    #[test]
    fn an_older_build_reads_a_file_with_the_throttle_setting() {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Before {
            version: u8,
            sensitivity: f64,
            horizontal: f64,
            vertical: f64,
            zoom: f64,
            invert_y: bool,
            smoothing: bool,
            assignments: BTreeMap<String, [Option<Binding>; 2]>,
        }
        let mut profile = Profile {
            throttle_through_zero: true,
            invert_y: true,
            ..Profile::default()
        };
        *profile.slot_mut(row("Forward"), 0) = binding("KeyI");
        let file = serde_json::to_vec(&profile).unwrap();
        let old: Before = serde_json::from_slice(&file).unwrap();
        assert_eq!(old.version, 1, "the version it accepts");
        let mouse = [old.sensitivity, old.horizontal, old.vertical, old.zoom];
        assert_eq!(mouse, [1.0; 4]);
        assert_eq!((old.invert_y, old.smoothing), (true, false));
        assert_eq!(old.assignments, profile.assignments);
    }
}
