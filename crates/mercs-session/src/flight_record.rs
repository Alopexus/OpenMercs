//! **Recorded flights and their exact replay** (scripted scenes, phase 1;
//! `docs/PLAN_SCRIPTED_CAMERA.md`).
//!
//! A flight is replayed by stepping the same mission from the same start
//! with the same inputs at the same ticks; the simulation is deterministic
//! (a fixed step, a fixed seed, no clock read in the step), so that is the
//! whole of it. **What crosses into the simulation is recorded**: each
//! step's [`ActionState`] (as changes), and the inputs that reach it between
//! frames ([`SimInput`]), each with the tick it acts before. One of those is
//! the camera's eye: missile trail clouds spawn only within the viewer's
//! range and draw from the simulation's own random stream, so a replay feeds
//! the recorded eye whatever its own camera shows.
//!
//! **What builds the mission** is in the [`Header`]: the launch arguments,
//! the requested Mech, a campaign mission's `Launch` (the career save's own
//! codecs), the ruleset as resolved for the flight, and the runtime's
//! environment-driven settings. **Checkpoints** hash the simulation every
//! [`CHECKPOINT_TICKS`], so a replay that drifts says when.
use std::path::PathBuf;

use mercs_app::input::ActionState;
use mercs_app::sheet_collision::SheetRecord;
use mercs_sim::mission_runtime::MissionRuntime;
use serde::{Deserialize, Serialize};

/// The recording's format, as a flight over the original's sheets is
/// written.
pub const FORMAT_VERSION: u32 = 1;

/// **The format of a flight that collided with remade terrain sheets**
/// (W5, [`Header::remade_sheets`]). A client older than W5 refuses it,
/// where it would otherwise replay over the original's sheets and drift.
pub const SHEETS_VERSION: u32 = 2;

/// **The format of a flight whose ground relief was built by a recipe past
/// the first** (N09, [`Header::relief_recipe`]). A client older than N09
/// refuses it, where it would otherwise rebuild a strength past the cap
/// under the first recipe and drift.
pub const RELIEF_VERSION: u32 = 3;

/// **The format of a flight that collided with a remade sheet moved onto
/// its seat** ([`RecordedSheet::seat`], `mercs_app::sheet_collision::seated`):
/// the newest this client reads. A client older than the seat refuses it,
/// where it would otherwise place the sheet as the original is, up to a
/// metre off, and drift.
pub const SEAT_VERSION: u32 = 4;

/// Content pins require a client that checks ADDONS before replay.
pub const ADDONS_VERSION: u32 = 5;

/// How often the simulation is hashed: once a second at 181 ticks.
pub const CHECKPOINT_TICKS: i32 = 181;

/// **An input that reaches the simulation between frames**, applied before
/// the step whose tick it carries (`Client::apply_input`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SimInput {
    /// The weapon selected (the number keys, `Tab`), as the controller holds
    /// it afterwards.
    SelectWeapon(Option<usize>),
    TargetNearest,
    TargetNext,
    TargetPrevious,
    TargetAtReticle,
    TargetFriendly,
    ClearTarget,
    Inspect,
    NavPoint {
        forward: bool,
    },
    Autopilot,
    PowerToggle,
    ShutdownOverride,
    JettisonAmmo,
    Eject,
    /// A lancemate addressed (`Alt+1`..`3`, the Command Computer).
    AddressPoint(i32),
    /// An order to an addressed lancemate.
    IssueOrder {
        addressee: i32,
        command: usize,
    },
    /// A formation chosen from the Command Computer.
    ChangeFormation(usize),
    /// **The effects' viewer**, the camera's eye this frame: the trail
    /// clouds are placed within its range. Under both presets' cosmetic
    /// draws it moves the simulation (each cloud draws from its stream), so
    /// a flight replays only with it; under a net game's (`RULE` 84) it
    /// moves only the clouds, drawn from the presentation's own stream.
    Viewer([f32; 3]),
    /// **Regenerate** (phase 2's D5): the viewpoint hold's `SPACEBAR` in a
    /// net game whose options regenerate (`MissionRuntime::request_regeneration`).
    Regenerate,
    /// **`TOGGLE_AMS`** (`RULE` 112, ADR 0227): park or wake the pilot's
    /// anti-missile system (`MissionRuntime::request_ams_toggle`).
    ToggleAms,
}

/// **An input as a flight keeps it** ([`Flight::inputs`]): the tick it acts
/// before, the input, and the pilot it is for (phase 2). Written
/// `[tick, input]` for pilot 0, as every flight recorded before pilots were
/// counted has it, and `[tick, input, pilot]` for any other; read either
/// way, a missing pilot being pilot 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordedInput {
    pub tick: i32,
    pub input: SimInput,
    pub pilot: usize,
}

impl Serialize for RecordedInput {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeTuple;
        let mut tuple = serializer.serialize_tuple(if self.pilot == 0 { 2 } else { 3 })?;
        tuple.serialize_element(&self.tick)?;
        tuple.serialize_element(&self.input)?;
        if self.pilot != 0 {
            tuple.serialize_element(&self.pilot)?;
        }
        tuple.end()
    }
}

impl<'de> Deserialize<'de> for RecordedInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entry;
        impl<'de> serde::de::Visitor<'de> for Entry {
            type Value = RecordedInput;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("[tick, input] or [tick, input, pilot]")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<RecordedInput, A::Error> {
                use serde::de::Error;
                let tick = seq
                    .next_element()?
                    .ok_or_else(|| A::Error::invalid_length(0, &self))?;
                let input = seq
                    .next_element()?
                    .ok_or_else(|| A::Error::invalid_length(1, &self))?;
                let pilot = seq.next_element()?.unwrap_or(0);
                Ok(RecordedInput { tick, input, pilot })
            }
        }
        deserializer.deserialize_seq(Entry)
    }
}

/// Whether a stored field is `0`, left out of the recording then.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// Whether a stored axis is a positive zero, left out of the recording then.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_axis(value: &f32) -> bool {
    value.to_bits() == 0
}

/// Whether a stored flag is off, left out of the recording then.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// [`ActionState`] as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Actions {
    throttle: f32,
    reverse: bool,
    turn: f32,
    torso_pan: f32,
    torso_tilt: f32,
    /// The sideways demand (`RULE` 143, ADR 0283), a hovercraft seat's;
    /// written only on the ticks it is not a positive zero, read as `0` from
    /// a recording without it, so a recording that never strafes is byte for
    /// byte what it was.
    #[serde(default, skip_serializing_if = "is_zero_axis")]
    strafe: f32,
    jump: bool,
    fire: bool,
    fire_group: Option<u8>,
    /// Every group key held, a bit a group (`RULE` 137, ADR 0272); written
    /// only when one is, read as `0` from a recording without it.
    #[serde(default, skip_serializing_if = "is_zero")]
    fire_groups: u8,
    /// The weapon grid's presses (`RULE` 142, ADR 0282), a bit a request;
    /// written only on the ticks one is pressed, read as `0` from a
    /// recording without it, so a recording that never presses one is byte
    /// for byte what it was.
    #[serde(default, skip_serializing_if = "is_zero")]
    group_grid: u8,
    fire_all: bool,
    fire_current_group: bool,
    next_weapon_group: bool,
    toggle_group_fire: bool,
    assign_weapon_group: Option<u8>,
    jump_left: bool,
    jump_right: bool,
    jump_forward: bool,
    jump_backward: bool,
    /// Align the legs to the torso (item 21); written only on the ticks it
    /// is pressed, read as `false` from a recording without it. So a
    /// recording that never presses it is byte for byte what it was, and an
    /// older one replays with no press.
    #[serde(default, skip_serializing_if = "is_false")]
    feet_to_torso: bool,
    /// The MASC's press (`RULE` 147, ADR 0319), written only on the ticks it
    /// is pressed and read as `false` from a recording without it, as the
    /// alignment's is.
    #[serde(default, skip_serializing_if = "is_false")]
    toggle_masc: bool,
}

impl From<ActionState> for Actions {
    fn from(a: ActionState) -> Self {
        Self {
            throttle: a.throttle,
            reverse: a.reverse,
            turn: a.turn,
            torso_pan: a.torso_pan,
            torso_tilt: a.torso_tilt,
            strafe: a.strafe,
            jump: a.jump,
            fire: a.fire,
            fire_group: a.fire_group,
            fire_groups: a.fire_groups,
            group_grid: a.group_grid,
            fire_all: a.fire_all,
            fire_current_group: a.fire_current_group,
            next_weapon_group: a.next_weapon_group,
            toggle_group_fire: a.toggle_group_fire,
            assign_weapon_group: a.assign_weapon_group,
            jump_left: a.jump_left,
            jump_right: a.jump_right,
            jump_forward: a.jump_forward,
            jump_backward: a.jump_backward,
            feet_to_torso: a.feet_to_torso,
            toggle_masc: a.toggle_masc,
        }
    }
}

impl From<Actions> for ActionState {
    fn from(a: Actions) -> Self {
        Self {
            throttle: a.throttle,
            reverse: a.reverse,
            turn: a.turn,
            torso_pan: a.torso_pan,
            torso_tilt: a.torso_tilt,
            strafe: a.strafe,
            jump: a.jump,
            fire: a.fire,
            fire_group: a.fire_group,
            fire_groups: a.fire_groups,
            group_grid: a.group_grid,
            fire_all: a.fire_all,
            fire_current_group: a.fire_current_group,
            next_weapon_group: a.next_weapon_group,
            toggle_group_fire: a.toggle_group_fire,
            assign_weapon_group: a.assign_weapon_group,
            jump_left: a.jump_left,
            jump_right: a.jump_right,
            jump_forward: a.jump_forward,
            jump_backward: a.jump_backward,
            feet_to_torso: a.feet_to_torso,
            toggle_masc: a.toggle_masc,
        }
    }
}

/// **What builds the mission again.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub version: u32,
    /// The archive's size in bytes, to warn of a different one.
    pub archive_bytes: u64,
    /// The client's launch arguments (the scene and the rest).
    pub arguments: Vec<String>,
    pub requested_mech: Option<String>,
    /// A campaign mission's `Launch`, `mercs_campaign::save::encode_launch`,
    /// in hex.
    pub launch: Option<String>,
    /// The ruleset as resolved for the flight (the environment's overrides
    /// laid over), `mercs_campaign::save::encode_ruleset`, in hex.
    pub ruleset: String,
    pub speech: bool,
    pub path_fly_on: Option<f32>,
    pub autopilot_throttles_up: bool,
    /// **The remade terrain sheets the flight collided with** (W5,
    /// [`crate::sheet_collision`]), by `POLY`, geometry key and collision
    /// digest: none for a flight over the original's, which is every
    /// recording made before W5 and every one with the ground relief rule
    /// off. A replay collides with exactly these, or refuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remade_sheets: Vec<RecordedSheet>,
    /// **The recipe the flight's ground relief was built by** (N09,
    /// `mercs_terrain::Recipe`): none for a flight with the relief off, and
    /// for every recording made before N09, which a replay builds under the
    /// first (`crate::relief_recipe::of_recording`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief_recipe: Option<u32>,
    /// **Recipe 5's levers the ground was built with** (R8,
    /// `mercs_terrain::Features`, as `size,sharpness,density`), and under
    /// recipe 6 its cliffs' after them (R9, `height,frequency,steepness`):
    /// none for a flight under another recipe or with the relief off, and
    /// for every recording made before R8; a replay of recipe 5 or 6 with
    /// none takes the defaults (`crate::relief_recipe::features_of_recording`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief_features: Option<String>,
    /// Grounded low vehicles follow walkable relief. Missing in older recordings.
    #[serde(default)]
    pub follow_relief: bool,
    /// **The layout the city roofs' tiers were raised by** (ADR 0108,
    /// `mercs_terrain::roofs::TIER_VERSION`): none for a flight with no
    /// tiers, and for one made by their first build, which a replay raises
    /// by the first (`crate::roof_tier_layout::of_recording`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_tiers: Option<u64>,
    /// Ordered package names, versions and content digests, absent on vanilla flights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addons: Option<String>,
}

impl Header {
    /// Record the remade sheets the flight collides with; a recording that
    /// carries any is [`SHEETS_VERSION`], and one with a sheet moved onto
    /// its seat [`SEAT_VERSION`].
    pub fn set_remade_sheets(&mut self, sheets: &[RecordedSheet]) {
        self.remade_sheets = sheets.to_vec();
        if !sheets.is_empty() {
            self.version = self.version.max(SHEETS_VERSION);
        }
        if sheets.iter().any(|sheet| sheet.seat.is_some()) {
            self.version = self.version.max(SEAT_VERSION);
        }
    }

    /// Record the recipe the flight's relief was built by, `None` with the
    /// relief off; a recording past the first recipe is [`RELIEF_VERSION`].
    /// Under recipe 5 (R8) its levers in force are recorded with it
    /// ([`Header::relief_features`]), and under recipe 6 (R9) the cliffs'
    /// too.
    pub fn set_relief_recipe(&mut self, recipe: Option<u32>) {
        self.relief_recipe = recipe;
        if recipe.is_some_and(|recipe| recipe > 1) {
            self.version = self.version.max(RELIEF_VERSION);
        }
        let levers = crate::relief_recipe::features_in_force();
        self.relief_features = match recipe {
            Some(5) => Some(levers.to_string()),
            Some(6) => Some(levers.recording_text()),
            _ => None,
        };
    }
}

/// **A recorded flight**, as written to disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub header: Header,
    /// Each step's actions where they changed: `(tick, actions)`.
    pub actions: Vec<(i32, Actions)>,
    /// The between-frames inputs, in order, each with its tick and pilot.
    pub inputs: Vec<RecordedInput>,
    /// `(tick, hash)` after the step that reached each multiple of
    /// [`CHECKPOINT_TICKS`].
    pub checkpoints: Vec<(i32, u64)>,
    /// The tick the recording stopped at.
    pub end_tick: i32,
}

impl Flight {
    #[must_use]
    pub fn new(header: Header) -> Self {
        Self {
            header,
            actions: Vec::new(),
            inputs: Vec::new(),
            checkpoints: Vec::new(),
            end_tick: 0,
        }
    }

    /// **Read a recording**, refused with the reason.
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let flight: Self =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if flight.header.version > ADDONS_VERSION {
            return Err(format!(
                "{}: format {} is newer than this client's {ADDONS_VERSION}",
                path.display(),
                flight.header.version
            ));
        }
        if (flight.header.version == ADDONS_VERSION) != flight.header.addons.is_some() {
            return Err("inconsistent ADDONS recording format and content pin".into());
        }
        Ok(flight)
    }
}

/// **A flight being recorded**, written to its path when it is dropped
/// (the mission's client going, however the mission ended).
#[derive(Debug)]
pub struct Recording {
    pub path: PathBuf,
    pub flight: Flight,
    last: Option<ActionState>,
}

impl Recording {
    #[must_use]
    pub fn new(path: PathBuf, header: Header) -> Self {
        Self {
            path,
            flight: Flight::new(header),
            last: None,
        }
    }

    /// The actions for the step at `tick`, kept where they changed.
    pub fn actions(&mut self, tick: i32, actions: ActionState) {
        if self.last != Some(actions) {
            self.flight.actions.push((tick, actions.into()));
            self.last = Some(actions);
        }
    }

    /// Pilot 0's input before the step at `tick`.
    pub fn input(&mut self, tick: i32, input: SimInput) {
        self.input_for(tick, 0, input);
    }

    /// Pilot `pilot`'s input before the step at `tick`.
    pub fn input_for(&mut self, tick: i32, pilot: usize, input: SimInput) {
        self.flight
            .inputs
            .push(RecordedInput { tick, input, pilot });
    }

    pub fn checkpoint(&mut self, tick: i32, hash: u64) {
        self.flight.checkpoints.push((tick, hash));
    }

    pub fn ended_at(&mut self, tick: i32) {
        self.flight.end_tick = tick;
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if self.flight.end_tick <= 0 {
            return;
        }
        match serde_json::to_string(&self.flight) {
            Ok(text) => match std::fs::write(&self.path, text) {
                Ok(()) => println!(
                    "flight: recorded {:.0} s to {}",
                    self.flight.end_tick as f32 / CHECKPOINT_TICKS as f32,
                    self.path.display()
                ),
                Err(error) => eprintln!("flight: could not write {}: {error}", self.path.display()),
            },
            Err(error) => eprintln!("flight: could not encode the recording: {error}"),
        }
    }
}

/// **A flight being replayed**: its inputs handed to each step in turn, its
/// checkpoints compared.
#[derive(Debug)]
pub struct Playback {
    pub flight: Flight,
    next_input: usize,
    next_checkpoint: usize,
    /// The first tick a checkpoint did not match, said once.
    pub diverged_at: Option<i32>,
    /// How many checkpoints matched.
    pub matched: usize,
    ended: bool,
}

impl Playback {
    #[must_use]
    pub fn new(flight: Flight) -> Self {
        Self {
            flight,
            next_input: 0,
            next_checkpoint: 0,
            diverged_at: None,
            matched: 0,
            ended: false,
        }
    }

    /// The actions in force for the step at `tick`.
    #[must_use]
    pub fn actions_at(&self, tick: i32) -> ActionState {
        let actions = &self.flight.actions;
        match actions.partition_point(|(at, _)| *at <= tick) {
            0 => ActionState::default(),
            n => actions[n - 1].1.into(),
        }
    }

    /// The inputs recorded before the step at `tick`, in order, each with
    /// its pilot; each once.
    pub fn inputs_at(&mut self, tick: i32) -> Vec<RecordedInput> {
        let mut due = Vec::new();
        while let Some(recorded) = self.flight.inputs.get(self.next_input) {
            if recorded.tick > tick {
                break;
            }
            due.push(*recorded);
            self.next_input += 1;
        }
        due
    }

    /// Compare the hash after the step that reached `tick` with the
    /// recording's, if it has one there.
    pub fn check(&mut self, tick: i32, hash: u64) {
        while let Some((at, recorded)) = self.flight.checkpoints.get(self.next_checkpoint) {
            if *at > tick {
                return;
            }
            self.next_checkpoint += 1;
            if *at < tick {
                continue;
            }
            if *recorded == hash {
                self.matched += 1;
            } else if self.diverged_at.is_none() {
                self.diverged_at = Some(tick);
                eprintln!(
                    "flight: the replay has drifted from the recording by {:.1} s (tick {tick})",
                    tick as f32 / CHECKPOINT_TICKS as f32
                );
            }
        }
    }

    /// Whether the recording has run out.
    #[must_use]
    pub fn finished(&self, tick: i32) -> bool {
        tick >= self.flight.end_tick
    }

    /// **Say once that the recording has run out**, with how its
    /// checkpoints fared; true the first time.
    pub fn announce_end(&mut self, tick: i32) -> bool {
        if self.ended || !self.finished(tick) {
            return false;
        }
        self.ended = true;
        match self.diverged_at {
            None => println!(
                "flight: the replay is over at {:.0} s, every one of its {} checkpoints matched",
                tick as f32 / CHECKPOINT_TICKS as f32,
                self.matched
            ),
            Some(at) => println!(
                "flight: the replay is over; it drifted at {:.1} s ({} checkpoints matched before)",
                at as f32 / CHECKPOINT_TICKS as f32,
                self.matched
            ),
        }
        true
    }
}

/// **The simulation's state as one number**, for a checkpoint: the tick,
/// the random stream's cursors, every pilot's and every AI Mech's place,
/// heading, sections and state, each pilot's attack and lock, the live
/// projectiles. With one pilot, the single player's hash as it was.
#[must_use]
pub fn state_hash(runtime: &MissionRuntime) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    fold(runtime.tick as u64);
    let (uniform, gaussian) = runtime.random.cursors();
    fold(uniform as u64);
    fold(gaussian as u64);
    let mech = |m: &mercs_sim::mech::MechState, fold: &mut dyn FnMut(u64)| {
        for v in [m.position.x, m.position.y, m.position.z, m.heading_degrees] {
            fold(u64::from(v.to_bits()));
        }
        for section in &m.sections {
            for v in [section.front_armor, section.rear_armor, section.internal] {
                fold(u64::from(v.to_bits()));
            }
        }
        fold(u64::from(m.destroyed));
        fold(u64::from(m.heat.current.to_bits()));
        fold(m.power.state as u64);
        fold(m.power.timer_tick as u64);
        for bin in &m.ammunition {
            fold(bin.rounds as u64);
        }
    };
    for pilot in &runtime.pilots {
        mech(&pilot.mech, &mut fold);
    }
    for actor in &runtime.ai {
        mech(&actor.mech, &mut fold);
        fold(actor.state() as u64);
    }
    let handle = |h: Option<mercs_sim::ai::TargetHandle>| h.map_or(u64::MAX, |h| u64::from(h.0));
    for pilot in &runtime.pilots {
        fold(handle(pilot.attack_target));
        fold(handle(pilot.lock));
    }
    fold(runtime.projectiles.live() as u64);
    hash
}

/// Bytes as hex, and back.
#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

pub fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 {
        return Err("odd-length hex".into());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

/// **One remade sheet a recorded flight collided with.**
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RecordedSheet {
    pub poly: String,
    /// The geometry key of the original it was made from.
    pub key: String,
    /// The digest of its collision triangles.
    pub digest: String,
    pub triangles: usize,
    /// Its placements in the mission, every one swapped.
    pub placements: usize,
    /// The most triangles in one of its scenery targets: the chunks are
    /// part of the collision (an AI's avoidance probe steers by a chunk's
    /// middle), so a replay chunks as the flight did.
    pub chunk_triangles: usize,
    /// **The seat a placement of it was moved to** (archive units in the
    /// sheet's own frame, `mercs_app::sheet_collision::seated`): none for a
    /// sheet that stood where the original's does at every placement, which
    /// is every recording made before the seat. A replay seats by this, not
    /// by what the package says today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<i32>,
}

impl RecordedSheet {
    /// A sheet placed, chunked at `chunk_triangles`.
    #[must_use]
    pub fn of(record: &SheetRecord, chunk_triangles: usize) -> Self {
        Self {
            poly: record.poly.clone(),
            key: record.key.clone(),
            digest: record.digest.clone(),
            triangles: record.triangles,
            placements: record.placements,
            chunk_triangles,
            seat: record.seat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The alignment's press in a recording** (item 21): written on the
    /// ticks it is pressed and nowhere else, so a recording that never
    /// presses it is the text it always was; a recording made before the
    /// field reads back with no press; and a press reads back as one.
    #[test]
    fn the_alignment_press_is_recorded_only_where_it_is_pressed() {
        let quiet = Actions::from(ActionState {
            throttle: 0.5,
            fire: true,
            ..ActionState::default()
        });
        let text = serde_json::to_string(&quiet).unwrap();
        assert!(!text.contains("feet_to_torso"), "{text}");
        // An older recording's actions: the same text, no press.
        let older: Actions = serde_json::from_str(&text).unwrap();
        assert_eq!(older, quiet);
        assert!(!ActionState::from(older).feet_to_torso);
        let pressed = Actions::from(ActionState {
            feet_to_torso: true,
            ..ActionState::from(quiet)
        });
        let text = serde_json::to_string(&pressed).unwrap();
        assert!(text.contains("\"feet_to_torso\":true"), "{text}");
        let back: Actions = serde_json::from_str(&text).unwrap();
        assert_eq!(back, pressed);
        assert!(ActionState::from(back).feet_to_torso);
        assert_ne!(pressed, quiet);
        // The fingerprint: an input without the press folds as it did
        // before the field (bit 11 clear), and the press moves it.
        let (mut a, mut b) = (0u64, 0u64);
        ActionState::from(quiet).fold_into(&mut a);
        ActionState::from(pressed).fold_into(&mut b);
        assert_ne!(a, b);
    }

    /// **The sideways demand in a recording** (`RULE` 143, item 30):
    /// written on the ticks it is not a positive zero and nowhere else, so a
    /// recording that never strafes (every one made before the field, and
    /// every seat but a strafing hovercraft) is the text it always was and
    /// folds the fingerprint it always did; a strafe, a minus zero and an
    /// analogue value read back bit for bit.
    #[test]
    fn the_strafe_is_recorded_only_where_it_is_held() {
        let quiet = Actions::from(ActionState {
            throttle: 1.0,
            turn: -0.25,
            ..ActionState::default()
        });
        let text = serde_json::to_string(&quiet).unwrap();
        assert!(!text.contains("strafe"), "{text}");
        let older: Actions = serde_json::from_str(&text).unwrap();
        assert_eq!(ActionState::from(older).strafe.to_bits(), 0);
        for strafe in [1.0f32, -1.0, -0.0, 0.312_5, -0.777_777_7] {
            let held = Actions::from(ActionState {
                strafe,
                ..ActionState::from(quiet)
            });
            let text = serde_json::to_string(&held).unwrap();
            assert!(text.contains("\"strafe\":"), "{text}");
            let back: Actions = serde_json::from_str(&text).unwrap();
            assert_eq!(
                ActionState::from(back).strafe.to_bits(),
                strafe.to_bits(),
                "{text}"
            );
        }
        // The fingerprint: an input without it folds as before the field.
        let before = |a: ActionState| {
            let mut hash = 0u64;
            a.fold_into(&mut hash);
            hash
        };
        let plain = ActionState::from(quiet);
        assert_ne!(
            before(plain),
            before(ActionState {
                strafe: 1.0,
                ..plain
            })
        );
    }

    /// **The MASC's press in a recording** (`RULE` 147): written on the
    /// ticks it is pressed and nowhere else, read as none from an older
    /// recording, and in the fingerprint.
    #[test]
    fn the_masc_press_is_recorded_only_where_it_is_pressed() {
        let quiet = Actions::from(ActionState {
            throttle: 0.5,
            ..ActionState::default()
        });
        let text = serde_json::to_string(&quiet).unwrap();
        assert!(!text.contains("masc"), "{text}");
        let older: Actions = serde_json::from_str(&text).unwrap();
        assert!(!ActionState::from(older).toggle_masc);
        let pressed = Actions::from(ActionState {
            toggle_masc: true,
            ..ActionState::from(quiet)
        });
        let text = serde_json::to_string(&pressed).unwrap();
        assert!(text.contains("\"toggle_masc\":true"), "{text}");
        let back: Actions = serde_json::from_str(&text).unwrap();
        assert!(ActionState::from(back).toggle_masc);
        let (mut a, mut b) = (0u64, 0u64);
        ActionState::from(quiet).fold_into(&mut a);
        ActionState::from(pressed).fold_into(&mut b);
        assert_ne!(a, b, "the press reaches the fingerprint");
    }

    /// **The weapon grid's presses in a recording** (`RULE` 142, item 29):
    /// written on the ticks one is pressed and nowhere else, so a recording
    /// that never presses one is the text it always was; an older recording
    /// reads back with none; a press reads back as itself.
    #[test]
    fn the_grid_presses_are_recorded_only_where_they_are_pressed() {
        let quiet = Actions::from(ActionState {
            throttle: 0.5,
            fire_groups: 0b101,
            ..ActionState::default()
        });
        let text = serde_json::to_string(&quiet).unwrap();
        assert!(!text.contains("group_grid"), "{text}");
        let older: Actions = serde_json::from_str(&text).unwrap();
        assert_eq!(ActionState::from(older).group_grid, 0);
        let pressed = Actions::from(ActionState {
            group_grid: 0b1_0100,
            ..ActionState::from(quiet)
        });
        let text = serde_json::to_string(&pressed).unwrap();
        assert!(text.contains("\"group_grid\":20"), "{text}");
        let back: Actions = serde_json::from_str(&text).unwrap();
        assert_eq!(ActionState::from(back).group_grid, 0b1_0100);
        let (mut a, mut b) = (0u64, 0u64);
        ActionState::from(quiet).fold_into(&mut a);
        ActionState::from(pressed).fold_into(&mut b);
        assert_ne!(a, b, "the press reaches the fingerprint");
    }

    /// **The actions are kept where they change and read back by tick**;
    /// the inputs come back once each, at their ticks, in order; a
    /// checkpoint that differs is the drift's tick.
    #[test]
    fn a_flight_plays_back_what_was_recorded() {
        let header = Header {
            version: FORMAT_VERSION,
            archive_bytes: 0,
            arguments: Vec::new(),
            requested_mech: None,
            launch: None,
            ruleset: String::new(),
            speech: true,
            path_fly_on: None,
            autopilot_throttles_up: true,
            remade_sheets: Vec::new(),
            relief_recipe: None,
            relief_features: None,
            follow_relief: false,
            roof_tiers: None,
            addons: None,
        };
        // **A flight over the original's sheets is written as before**: no
        // field, the first format, so a recording made before W5 and one
        // made after with no remade sheet are the same text.
        let plain = serde_json::to_string(&header).unwrap();
        assert!(!plain.contains("addons"));
        let mut pinned = header.clone();
        pinned.version = ADDONS_VERSION;
        pinned.addons = Some("ordered content pin".into());
        pinned.set_relief_recipe(Some(2));
        assert_eq!(pinned.version, ADDONS_VERSION);
        assert_eq!(
            serde_json::from_slice::<Header>(&serde_json::to_vec(&pinned).unwrap()).unwrap(),
            pinned
        );
        assert!(!plain.contains("remade_sheets"));
        assert!(!plain.contains("relief_recipe"));
        let older: Header = serde_json::from_str(&plain).unwrap();
        assert_eq!(older, header);
        let mut sheets = header.clone();
        sheets.set_remade_sheets(&[RecordedSheet {
            poly: "TL1WHAMO".to_owned(),
            key: "7".repeat(64),
            digest: "d".repeat(64),
            triangles: 47_950,
            placements: 1,
            chunk_triangles: 4_096,
            seat: None,
        }]);
        assert_eq!(sheets.version, SHEETS_VERSION);
        let text = serde_json::to_string(&sheets).unwrap();
        assert!(!text.contains("seat"));
        assert_eq!(serde_json::from_str::<Header>(&text).unwrap(), sheets);
        // **A sheet moved onto its seat**: the format after, read back; a
        // sheet recorded before the seat reads as one never moved.
        let mut seated = sheets.clone();
        let mut sheet = seated.remade_sheets[0].clone();
        sheet.seat = Some(-28);
        seated.set_remade_sheets(&[sheet]);
        assert_eq!(seated.version, SEAT_VERSION);
        let text = serde_json::to_string(&seated).unwrap();
        assert!(text.contains("\"seat\":-28"));
        assert_eq!(serde_json::from_str::<Header>(&text).unwrap(), seated);
        // **The relief's recipe** (N09): the first keeps the format, a later
        // one takes the relief's, and either reads back.
        let mut first = header.clone();
        first.set_relief_recipe(Some(1));
        assert_eq!(first.version, FORMAT_VERSION);
        let mut second = sheets.clone();
        second.set_relief_recipe(Some(2));
        assert_eq!(second.version, RELIEF_VERSION);
        let text = serde_json::to_string(&second).unwrap();
        assert!(text.contains("\"relief_recipe\":2"), "{text}");
        assert!(!text.contains("relief_features"), "{text}");
        assert_eq!(serde_json::from_str::<Header>(&text).unwrap(), second);
        // **Recipe 5 names its levers** (R8), and they read back.
        let mut fifth = header.clone();
        fifth.set_relief_recipe(Some(5));
        assert_eq!(fifth.version, RELIEF_VERSION);
        assert_eq!(
            fifth.relief_features,
            Some(crate::relief_recipe::features_in_force().to_string())
        );
        let text = serde_json::to_string(&fifth).unwrap();
        assert!(text.contains("\"relief_features\""), "{text}");
        assert_eq!(serde_json::from_str::<Header>(&text).unwrap(), fifth);
        // **Recipe 6 names its cliffs after the shapes** (R9), and they read
        // back as the levers in force.
        let mut sixth = header.clone();
        sixth.set_relief_recipe(Some(6));
        let levers = crate::relief_recipe::features_in_force();
        assert_eq!(sixth.relief_features, Some(levers.recording_text()));
        let written = sixth.relief_features.as_deref().expect("its levers");
        assert_eq!(written.split(',').count(), 6, "{written}");
        assert_eq!(
            crate::relief_recipe::features_of_recording(Some(written)),
            Ok(levers)
        );
        let mut recording = Recording::new(PathBuf::new(), header);
        let full = ActionState {
            throttle: 1.0,
            ..ActionState::default()
        };
        recording.actions(0, ActionState::default());
        recording.actions(1, full);
        recording.actions(2, full);
        recording.input(2, SimInput::TargetNearest);
        recording.input(2, SimInput::SelectWeapon(Some(1)));
        recording.input(5, SimInput::Viewer([1.0, 2.0, 3.0]));
        recording.input_for(5, 1, SimInput::TargetNearest);
        recording.checkpoint(181, 42);
        recording.ended_at(200);
        let flight = recording.flight.clone();
        recording.flight.end_tick = 0; // nothing written in a test
        assert_eq!(flight.actions.len(), 2, "kept where it changed");

        let text = serde_json::to_string(&flight).unwrap();
        // Pilot 0's inputs are written as every flight before phase 2 wrote
        // them, `[tick, input]`; another pilot's carries him.
        assert!(text.contains(r#"[2,"TargetNearest"]"#), "{text}");
        assert!(text.contains(r#"[5,"TargetNearest",1]"#), "{text}");
        let mut playback = Playback::new(serde_json::from_str(&text).unwrap());
        assert_eq!(playback.actions_at(0), ActionState::default());
        assert_eq!(playback.actions_at(7), full);
        assert!(playback.inputs_at(1).is_empty());
        let input = |tick, input, pilot| RecordedInput { tick, input, pilot };
        assert_eq!(
            playback.inputs_at(2),
            [
                input(2, SimInput::TargetNearest, 0),
                input(2, SimInput::SelectWeapon(Some(1)), 0)
            ]
        );
        assert!(playback.inputs_at(2).is_empty(), "each once");
        assert_eq!(
            playback.inputs_at(9),
            [
                input(5, SimInput::Viewer([1.0, 2.0, 3.0]), 0),
                input(5, SimInput::TargetNearest, 1)
            ]
        );
        playback.check(181, 41);
        assert_eq!(playback.diverged_at, Some(181));
        assert!(!playback.finished(199) && playback.finished(200));
        assert_eq!(from_hex(&to_hex(&[0, 7, 255])).unwrap(), [0, 7, 255]);
    }
}
