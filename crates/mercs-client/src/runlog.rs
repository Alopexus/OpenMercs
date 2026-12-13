//! **A record of what happened to the player's Mech**, for a flight report to
//! be answered from rather than reconstructed.
//!
//! `MERCS_LOG=<path>` opens it; without that variable nothing is written and
//! nothing is computed. It exists because of a report this project could not
//! answer: *the first shot an enemy Hellbringer fired killed my fresh Timber
//! Wolf instantly, and no computer voice line played.* Every candidate for that
//! — a breach, a critical, an ammunition explosion, the cockpit's own silent
//! death, a collision, a fall — leaves a different trace, and none of them was
//! being written down.
//!
//! **What it records is what would have told them apart**: the player's eight
//! sections whenever one of them changes, the step counters that name a cause,
//! and the tick the Mech dies on. One line per event rather than per step, so a
//! mission that goes well writes almost nothing.
//!
//! **The deciding is separated from the writing** ([`RunLog::events`] against
//! [`RunLog::record`]) so the lines can be tested without an archive, a window
//! or a file. A log that is wrong about what it saw is worse than none, because
//! the next report will be answered from it.
//!
//! It is deliberately not the simulation's business. The runtime already
//! reports all of this through [`StepReport`] and its own public state; a log
//! inside it would be a second way to ask the same questions.

use std::fmt::Write as _;
use std::fs::File;
use std::io::Write as _;

use mercs_sim::damage::SectionDurability;
use mercs_sim::mech::SECTION_COUNT;
use mercs_sim::mission_runtime::{MissionRuntime, StepReport};

/// The environment variable that turns the log on, and names its file.
pub const LOG_ENV: &str = "MERCS_LOG";

/// How long an actor must hold its jets with nothing happening before the log
/// says so: a legacy second, `0xB5`.
const HELD_DRY_TICKS: i32 = 0xB5;

/// The eight body locations, in the order a Mech's section array keeps them
/// ([`mercs_sim::damage::BodyLocation`]). **The left torso is second**: this
/// list had the two torsos the other way round until 2026-09-19.
const SECTION_NAMES: [&str; SECTION_COUNT] = [
    "head",
    "left torso",
    "centre torso",
    "right torso",
    "left arm",
    "right arm",
    "left leg",
    "right leg",
];

/// The counters worth naming when something happens, and what to call them.
///
/// **Each is a different cause**, which is the whole point: a death beside
/// `equipment deaths` is the cockpit critical, beside `ammunition` is a bin
/// going up, beside `heat deaths` is the override's band, and beside none of
/// them is the ordinary arithmetic having reached zero.
type Cause = (&'static str, fn(&StepReport) -> u64);

const CAUSES: [Cause; 8] = [
    ("criticals", |report| report.critical_hits),
    ("weapons lost", |report| report.weapons_destroyed),
    ("ammunition", |report| report.ammunition_explosions),
    ("equipment deaths", |report| report.equipment_deaths),
    ("heat deaths", |report| report.heat_deaths),
    ("heat episodes", |report| report.heat_override_episodes),
    ("actor collisions", |report| report.actor_collisions),
    ("world collisions", |report| report.world_collisions),
];

/// One AI actor as the jet ledger reads it.
///
/// A **view** rather than the actor, so the ledger's judgement can be tested
/// without a mission around it, the way the rest of this module is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorJets {
    /// What the chassis can push with. Zero is a Mech with no jets at all, and
    /// it is the first thing worth knowing about a map.
    pub thrust: f32,
    /// Whether the jump button is held this step.
    pub commanded: bool,
    /// Whether the jets **actually burned** this step, which is not the same
    /// question. A Mech with no charge, no thrust or too much heat holds the
    /// button and goes nowhere, and one actor on `lut2scn1` does exactly that
    /// for 6,881 ticks.
    pub firing: bool,
    /// Whether its feet are on the support.
    pub supported: bool,
    pub height: f32,
    pub destroyed: bool,
    /// The manoeuvre asking, so a burn can be attributed to the arm that
    /// wanted it.
    pub manoeuvre: i16,
}

/// What one step did to the player, as the log reads it.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    pub tick: i32,
    pub sections: &'a [SectionDurability; SECTION_COUNT],
    pub destroyed: bool,
    pub report: &'a StepReport,
    /// **Every AI actor's jets**, for the report that says the AI never jumps.
    ///
    /// Empty is *do not write the ledger at all*, which is what a caller with
    /// no actors passes.
    pub actors: &'a [ActorJets],
}

/// What the jet ledger remembers about one actor between steps.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct JetState {
    ever_commanded: bool,
    ever_fired: bool,
    /// How long the button has been held without a burn, so the log can say so
    /// once rather than never or every step.
    held_dry: i32,
    said_dry: bool,
    ever_airborne: bool,
    airborne: bool,
    /// Where it stood when the jets lit, which is what a rise is measured from.
    ground: f32,
    peak: f32,
    since: i32,
    announced: bool,
}

/// **One lancemate as the lance ledger reads it**: where it is, what it is
/// after, whether it is firing and what is hurting it.
///
/// The ledger exists for a report a harness could not reproduce: on
/// `Wol1Cam1` (2026-09-24) the owner's Centurion walked into a raised platform
/// firing its LRMs into the side, with no live enemy on top, and killed itself
/// even when told to disengage. What it was shooting at, from where, and what
/// actually took its structure are what this writes down.
#[derive(Debug, Clone, PartialEq)]
pub struct LanceView {
    /// The formation slot, the point a player addresses it by.
    pub slot: i32,
    pub tonnage: i32,
    pub position: [f32; 3],
    pub state: i16,
    /// The working target's handle, and a description of it.
    pub target: u16,
    pub target_is: String,
    pub target_at: Option<[f32; 3]>,
    pub armour: f32,
    pub structure: f32,
    /// Every bin's rounds, summed: a drop is a shot.
    pub rounds: i32,
    pub engage_at_will: bool,
    pub destroyed: bool,
    /// Whose fire killed it, once it is dead, and its own shot source: the two
    /// equal is a Mech that killed itself.
    pub killer: Option<Option<u32>>,
    pub own_source: u32,
}

/// **The mission as the mission ledger reads it**: what the log needs to put
/// a flight's events on one timeline with the lance's. Built from the runtime
/// by [`mission_view`], and plain data so the ledger can be tested without a
/// mission.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MissionView {
    /// Per star: its group and, per record, the kind and the status's name.
    pub records: Vec<(i32, Vec<(u32, String)>)>,
    /// Every scripted nuke fired so far, and the centres of those sweeping.
    pub nukes_fired: u64,
    pub sweeping: Vec<[f32; 3]>,
    /// The command each addressable lance point holds.
    pub commands: Vec<(i32, &'static str)>,
    pub player: [f32; 3],
    pub heading: f32,
    /// Impact damage the player took from an actor collision this step, and
    /// the nearest AI actor then: its index, group and distance.
    pub collision: Option<(f32, Option<NearestActor>)>,
}

/// The AI actor nearest the player when a collision hurt him: its index, its
/// group and how far off it stood.
pub type NearestActor = (usize, u8, f32);

/// What the mission ledger remembers between steps.
#[derive(Debug, Clone, Default, PartialEq)]
struct MissionMemory {
    seen: bool,
    statuses: Vec<Vec<String>>,
    nukes_fired: u64,
    commands: std::collections::BTreeMap<i32, &'static str>,
}

/// How often the mission ledger writes where the player is: every ten
/// seconds of mission time.
const PLAYER_POSITION_TICKS: i32 = 1_810;

/// What the lance ledger remembers about one lancemate between steps.
#[derive(Debug, Clone, Default, PartialEq)]
struct LanceMemory {
    seen: bool,
    state: i16,
    target: u16,
    armour: f32,
    structure: f32,
    rounds: i32,
    engage_at_will: bool,
    announced_death: bool,
}

/// One mission's log.
pub struct RunLog {
    file: Option<File>,
    /// The player's sections as the last written line left them.
    sections: [SectionDurability; SECTION_COUNT],
    /// Running totals per cause, so the death line can say what preceded it.
    causes: [u64; CAUSES.len()],
    /// Whether the death line has been written, so a wreck does not repeat it.
    died: bool,
    opened: bool,
    /// The jet ledger's memory, one entry per AI actor, grown on first sight.
    jets: Vec<JetState>,
    /// The lance ledger's memory, by formation slot.
    lance: std::collections::BTreeMap<i32, LanceMemory>,
    /// The mission ledger's memory.
    mission: MissionMemory,
    /// The cockpit ledger's memory.
    cockpit: CockpitMemory,
    /// The ground relief's ledger ([`crate::relief_log`]).
    relief: crate::relief_log::ReliefLedger,
    /// **Every line kept in memory as well**, for the probes
    /// (`--probe`), which read what a flight's log would say.
    captured: Option<Vec<String>>,
    /// [`ACTOR_TRACE_ENV`]'s period in ticks: every AI actor's position and
    /// support written on each tick that is a multiple of it.
    actor_trace: Option<i32>,
    /// [`AI_FIRE_TRACE_ENV`]'s memory: each AI actor's slots firing, and
    /// each static destroyed, as the last step left them.
    fire_trace: Option<(Vec<Vec<bool>>, Vec<bool>)>,
    /// How many of `CageDrops::shown` have been written.
    shown: usize,
    /// Whether the first step's spawns set down have been written (G10).
    set_down: bool,
    /// [`MISSION_TRACE_ENV`]'s period in ticks, and the player's star's
    /// statuses its last lines saw.
    mission_trace: Option<i32>,
    mission_traced: Option<Vec<mercs_sim::mission::Status>>,
    /// Each AI actor's contact flags as [`MISSION_TRACE_ENV`] last saw them,
    /// so a power-up (the dormant bit `0x10` cleared) is named (G13).
    mission_flags: Vec<Option<u16>>,
}

/// **`MERCS_ACTOR_TRACE=<ticks>`: every AI actor's position, whether it is
/// supported, the highest surface under it and every path task's height**,
/// written to the log on each tick that is a multiple of the period (wave 5's
/// G8, to say where spa2's Merc Mechs were from their release to their
/// deaths). It reads and changes nothing, so a replay still matches.
pub const ACTOR_TRACE_ENV: &str = "MERCS_ACTOR_TRACE";

/// **`MERCS_MISSION_TRACE=<ticks>`: the player's star, record by record, and
/// what holds the mission's end** (wave 5's G12, to say why the owner's
/// mcc1scn1 did not end with both primaries done). On the first step it
/// writes the player's star's table: every record's kind, requirement
/// (`M`andatory, `O`ptional, `N`either), visibility, dependencies, control
/// target and bound targets (each marker's or object's position and the
/// radius the proximity question uses). Then, on every tick a status in that
/// star changes and on each multiple of the period, the star's status, the
/// group's anchor and every mandatory record not yet succeeded, with each
/// bound target's distance from the anchor. And on every step (G13) each
/// computer line spoken and each AI actor whose dormant bit (`0x10`)
/// cleared, with its group, place, distance from the player and whether its
/// flags hide it from the radar. It reads and changes nothing, so a replay
/// still matches.
pub const MISSION_TRACE_ENV: &str = "MERCS_MISSION_TRACE";

/// **`MERCS_AI_FIRE_TRACE=1`: each firing cycle an AI actor's weapon opens,
/// and each static destroyed** (`RULE` 119, ADR 0241, to say where a replayed
/// flight's AI fires which weapon, and when the targets die): a line per
/// cycle, its AI slot, weapon slot, record name and group, on the step it
/// opens. It reads and changes nothing, so a replay still matches.
pub const AI_FIRE_TRACE_ENV: &str = "MERCS_AI_FIRE_TRACE";

impl Default for RunLog {
    fn default() -> Self {
        Self {
            file: None,
            sections: [SectionDurability {
                front_armor: 0.0,
                rear_armor: 0.0,
                internal: 0.0,
            }; SECTION_COUNT],
            causes: [0; CAUSES.len()],
            died: false,
            opened: false,
            jets: Vec::new(),
            lance: std::collections::BTreeMap::new(),
            mission: MissionMemory::default(),
            cockpit: CockpitMemory::default(),
            relief: crate::relief_log::ReliefLedger::default(),
            captured: None,
            actor_trace: None,
            fire_trace: None,
            shown: 0,
            set_down: false,
            mission_trace: None,
            mission_traced: None,
            mission_flags: Vec::new(),
        }
    }
}

impl RunLog {
    /// Open the log named by [`LOG_ENV`], or one that writes nothing.
    ///
    /// A path that cannot be opened is reported and then behaves as an absent
    /// variable: a flight is not worth losing to a read-only directory.
    ///
    /// **The directory is created if it is missing**, which is not tidiness.
    /// A flight was lost to this: the log was pointed at a Desktop folder that
    /// did not exist, because that account's Desktop is redirected to OneDrive.
    /// The client said so once on stderr, the line scrolled past in the launch
    /// output, and a mission was flown with logging off by somebody who
    /// believed it was on. Making the directory is what turns the most likely
    /// way to get this wrong into something that just works.
    ///
    /// **And a failure is now loud**, for the same reason: the point of this
    /// log is that a flight can be answered afterwards, and a silent one costs
    /// the whole flight rather than the log.
    #[must_use]
    pub fn open() -> Self {
        let mut log = Self::open_at(std::env::var(LOG_ENV).ok());
        log.actor_trace = std::env::var(ACTOR_TRACE_ENV)
            .ok()
            .and_then(|period| period.trim().parse::<i32>().ok())
            .filter(|period| *period > 0);
        log.mission_trace = std::env::var(MISSION_TRACE_ENV)
            .ok()
            .and_then(|period| period.trim().parse::<i32>().ok())
            .filter(|period| *period > 0);
        if std::env::var(AI_FIRE_TRACE_ENV).is_ok_and(|v| v.trim() == "1") {
            log.fire_trace = Some((Vec::new(), Vec::new()));
        }
        log
    }

    /// [`RunLog::open`] with the lever's value handed in: what a test opens,
    /// so it never sets the environment another test's flight reads (H2).
    #[must_use]
    pub fn open_at(path: Option<String>) -> Self {
        let file = match path {
            None => None,
            Some(path) => {
                if let Some(parent) = std::path::Path::new(&path).parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.is_dir()
                    && let Err(error) = std::fs::create_dir_all(parent)
                {
                    eprintln!(
                        "{LOG_ENV}: {} could not be created: {error}",
                        parent.display()
                    );
                }
                match File::create(&path) {
                    Ok(file) => {
                        println!("{LOG_ENV}: writing this mission's events to {path}");
                        Some(file)
                    }
                    Err(error) => {
                        eprintln!("\n{:=<78}", "");
                        eprintln!("{LOG_ENV}: {path} COULD NOT BE OPENED: {error}");
                        eprintln!(
                            "{LOG_ENV}: this mission will be flown with NO LOG. Fix the path \
                             and fly again."
                        );
                        eprintln!("{:=<78}\n", "");
                        None
                    }
                }
            }
        };
        Self {
            file,
            ..Self::default()
        }
    }

    /// One step, written only if it changed something worth a line.
    pub fn record(&mut self, runtime: &MissionRuntime, report: &StepReport) {
        if self.file.is_none() && self.captured.is_none() {
            return;
        }
        let actors: Vec<ActorJets> = runtime
            .ai
            .iter()
            .map(|actor| ActorJets {
                thrust: actor.mech.jump_acceleration,
                commanded: actor.input.jump,
                firing: actor.mech.jets_firing,
                supported: actor.mech.supported,
                height: actor.mech.position.y,
                destroyed: actor.mech.destroyed,
                manoeuvre: actor.manoeuvre.current,
            })
            .collect();
        let mut lines = self.events(Step {
            tick: runtime.tick,
            sections: &runtime.pilots[0].mech.sections,
            destroyed: runtime.pilots[0].mech.destroyed,
            report,
            actors: &actors,
        });
        let lance = lance_views(runtime);
        lines.extend(self.lance_events(runtime.tick, &lance, report.splash_hits > 0));
        let mission = mission_view(runtime, report);
        lines.extend(self.mission_events(runtime.tick, &mission));
        let cockpit = cockpit_view(runtime, report);
        lines.extend(self.cockpit_events(runtime.tick, &cockpit));
        let relief = crate::relief_log::ReliefView::of(runtime, report);
        lines.extend(self.relief.events(runtime.tick, &relief));
        // **The spawns the first step set on their ground** (G10), each
        // with the height it would have fallen.
        if !self.set_down && runtime.spawns_settled {
            self.set_down = true;
            lines.push(format!(
                "tick {:>7}  spawn drop {:?}: {} set down on their support",
                runtime.tick,
                runtime.spawn_drop,
                runtime.spawns_set_down.len()
            ));
            for set in &runtime.spawns_set_down {
                let who = set.slot.describe();
                lines.push(format!(
                    "tick {:>7}  {who} set down from y {:.0} to {:.0} ({:.1} m)",
                    runtime.tick,
                    set.from,
                    set.to,
                    set.drop() / 100.0
                ));
            }
            // **The starts inside a building** (R11) **or under a surface**
            // (R12, under its rule): under Beside, each moved clear and how
            // far; under Authored, each still inside.
            let inside = mercs_sim::spawn_clear::enclosures(runtime, runtime.spawn_clear);
            lines.push(format!(
                "tick {:>7}  spawn placement {:?} ({:?}): {} moved clear of what they start in, {} starting inside one",
                runtime.tick,
                runtime.spawn_placement,
                runtime.spawn_clear,
                runtime.spawns_moved_beside.len(),
                inside.len()
            ));
            // A box is a building's or a static's (R11's); a surface is a
            // polygon collider's, its depth the surface's height over the
            // feet.
            let what = |collider: usize| {
                if runtime
                    .scenery
                    .get(collider)
                    .is_some_and(|target| target.polygons.is_some())
                {
                    "surface"
                } else {
                    "box"
                }
            };
            for moved in &runtime.spawns_moved_beside {
                let who = moved.slot.describe();
                lines.push(format!(
                    "tick {:>7}  {who} moved beside {} {} ({:.1} m inside) by {:.1} m{}",
                    runtime.tick,
                    what(moved.collider),
                    moved.collider,
                    moved.depth / 100.0,
                    moved.distance() / 100.0,
                    moved.to.map_or_else(
                        || ", no clear spot".to_owned(),
                        |to| format!(" to ({:.0}, {:.0}, {:.0})", to.x, to.y, to.z)
                    )
                ));
            }
            for found in &inside {
                let who = found.slot.describe();
                lines.push(format!(
                    "tick {:>7}  {who} starts inside {} {} ({:.1} m inside)",
                    runtime.tick,
                    what(found.collider),
                    found.collider,
                    found.depth / 100.0
                ));
            }
        }
        // **A dropped Merc Mech shown to the player** (G9): spa2's, once it
        // lands.
        for (index, _) in runtime.cage_drops.shown.iter().skip(self.shown) {
            // Named by its AI slot, as the ground lines name it.
            let slot = runtime
                .ai
                .iter()
                .position(|actor| actor.actor_index == *index)
                .map_or_else(|| format!("placed {index}"), |slot| slot.to_string());
            lines.push(format!(
                "tick {:>7}  actor {slot} landed from its cage: on the radar and the target keys",
                runtime.tick
            ));
        }
        self.shown = runtime.cage_drops.shown.len();
        if let Some(period) = self.actor_trace
            && runtime.tick % period == 0
        {
            lines.extend(actor_trace_lines(runtime));
        }
        if let Some(period) = self.mission_trace {
            lines.extend(self.mission_trace_lines(runtime, period));
        }
        if let Some((firing, destroyed)) = self.fire_trace.as_mut() {
            lines.extend(fire_trace_lines(runtime, firing, destroyed));
        }
        self.write(lines);
    }

    /// [`MISSION_TRACE_ENV`]'s lines for one step: the table on the first,
    /// then what holds the end whenever the player's star moves and on each
    /// multiple of `period`.
    fn mission_trace_lines(&mut self, runtime: &MissionRuntime, period: i32) -> Vec<String> {
        let mission = &runtime.mission;
        let Some(star) = mission.player_star() else {
            return Vec::new();
        };
        let statuses: Vec<_> = mission.objectives[star].iter().map(|o| o.status).collect();
        let first = self.mission_traced.is_none();
        let moved = self.mission_traced.as_ref() != Some(&statuses);
        let mut lines = Vec::new();
        if first {
            lines.extend(mission_table_lines(runtime, star, true));
            // **Every other group's table too** (the escort on myb1scn1,
            // whose next order waited on a record of the player's): a group's
            // record can depend on any group's, so the player's table alone
            // cannot say what an AI group waits on.
            for other in 0..mission.spec.stars.len() {
                if other != star {
                    lines.extend(mission_table_lines(runtime, other, false));
                }
            }
        }
        if moved || runtime.tick % period == 0 {
            lines.extend(mission_holds_lines(runtime, star));
        }
        self.mission_traced = Some(statuses);
        // **Every computer line this step, and every AI actor that woke**
        // (G13: spa3's "Enemy contact detected" at two minutes with nothing
        // new on the radar): the line's words, and each actor whose dormant
        // bit cleared, with its group, where it stands, how far from the
        // player and whether its flags hide it from the radar (`0x0800`).
        let tick = runtime.tick;
        for posted in &runtime.messages {
            lines.push(format!(
                "tick {tick:>7}  trace mission: computer line {} \"{}\"",
                posted.line,
                posted.words()
            ));
        }
        let flags: Vec<Option<u16>> = runtime
            .ai
            .iter()
            .map(|actor| {
                let handle = runtime
                    .actor_handles
                    .get(actor.actor_index)
                    .copied()
                    .flatten()?;
                runtime.world.flags(handle).map(|f| f.0)
            })
            .collect();
        let player = runtime.pilots[0].mech.position;
        for (index, (now, before)) in flags.iter().zip(&self.mission_flags).enumerate() {
            let (Some(now), Some(before)) = (now, before) else {
                continue;
            };
            if before & 0x10 != 0 && now & 0x10 == 0 {
                let actor = &runtime.ai[index];
                let at = actor.mech.position;
                let (dx, dz) = (at.x - player.x, at.z - player.z);
                lines.push(format!(
                    "tick {tick:>7}  trace mission: AI {index} (group {}) woke at ({:.0}, {:.0}, {:.0}), {:.0} from the player, flags {now:#06x}{}",
                    actor.group,
                    at.x,
                    at.y,
                    at.z,
                    (dx * dx + dz * dz).sqrt(),
                    if now & 0x0800 != 0 { ", hidden from the radar" } else { "" }
                ));
            }
        }
        self.mission_flags = flags;
        lines
    }

    /// **A line from the client**, for what only it sees: the camera
    /// leaving the cockpit, the death's dip.
    pub fn note(&mut self, tick: i32, text: &str) {
        if self.file.is_none() && self.captured.is_none() {
            return;
        }
        self.write(vec![format!("tick {tick:>7}  {text}")]);
    }

    /// A log that writes nothing and keeps every line, for a probe.
    #[must_use]
    pub fn capturing() -> Self {
        Self {
            captured: Some(Vec::new()),
            ..Self::default()
        }
    }

    /// The lines kept so far ([`Self::capturing`]).
    #[must_use]
    pub fn captured(&self) -> &[String] {
        self.captured.as_deref().unwrap_or(&[])
    }

    fn write(&mut self, lines: Vec<String>) {
        if let Some(captured) = self.captured.as_mut() {
            captured.extend(lines.iter().cloned());
        }
        for line in lines {
            let Some(file) = self.file.as_mut() else {
                return;
            };
            if let Err(error) = writeln!(file, "{line}") {
                eprintln!("{LOG_ENV}: the log could not be written: {error}");
                self.file = None;
                return;
            }
        }
    }

    /// **What the cockpit felt this step**, the twentieth session's ledger
    /// for the flights it left unflown: the damage gate opening and the
    /// blows it refused before, a hard landing, each breach and critical
    /// sound, each jolt, each palette dip, the pilot's recorded fate, and
    /// each AI Mech's death with who is credited. Written after the
    /// player's death too, because the fate and the credits come then.
    pub fn cockpit_events(&mut self, tick: i32, view: &CockpitView) -> Vec<String> {
        let mut lines = Vec::new();
        let memory = &mut self.cockpit;
        if !view.damage_live {
            memory.refused += view.blows;
        } else if !memory.gate_open {
            memory.gate_open = true;
            lines.push(format!(
                "tick {tick:>7}  damage gate opens: a Mech is running ({} blows refused before it)",
                memory.refused
            ));
        }
        if let Some(per_leg) = view.landing {
            lines.push(format!(
                "tick {tick:>7}  hard landing: {per_leg:.2} to each leg"
            ));
        }
        for _ in 0..view.breach_sounds {
            lines.push(format!("tick {tick:>7}  breach sound (MECRDWA1)"));
        }
        for _ in 0..view.critical_sounds {
            lines.push(format!("tick {tick:>7}  critical sound (MECCHIN1)"));
        }
        for contact in &view.contacts {
            lines.push(format!("tick {tick:>7}  contact: {contact}"));
        }
        for (cause, v) in &view.jolts {
            lines.push(format!(
                "tick {tick:>7}  jolt: {cause} ({:.2}, {:.2}, {:.2})",
                v[0], v[1], v[2]
            ));
        }
        while memory.dips < view.palette_dips {
            memory.dips += 1;
            lines.push(format!(
                "tick {tick:>7}  palette dip {}, {} ticks",
                memory.dips,
                mercs_sim::mission_runtime::classic_palette_dip_ticks(3 * memory.dips)
            ));
        }
        if let Some(fate) = view.fate
            && !memory.fate_written
        {
            memory.fate_written = true;
            lines.push(format!("tick {tick:>7}  pilot recorded: {fate}"));
        }
        for &(index, killer) in &view.ai_dead {
            if memory.ai_dead.insert(index) {
                let by = match killer {
                    Some(Some(source)) if source == view.player_source => "the player",
                    Some(Some(_)) => "another actor",
                    _ => "nobody",
                };
                lines.push(format!(
                    "tick {tick:>7}  AI {index} destroyed, credited to {by}; the player's kills {}",
                    view.kills
                ));
            }
        }
        lines
    }

    /// **What this step is worth saying**, and the whole of the log's judgement.
    ///
    /// Returns the lines to write, which is none on almost every step.
    pub fn events(&mut self, step: Step<'_>) -> Vec<String> {
        let mut lines = Vec::new();
        let tick = step.tick;

        // The opening line, so a reader knows what the numbers started from.
        if !self.opened {
            self.opened = true;
            self.sections = *step.sections;
            let mut line = format!("tick {tick:>7}  mission opens, the player's Mech at");
            for (index, name) in SECTION_NAMES.iter().enumerate() {
                let section = step.sections[index];
                let _ = write!(
                    line,
                    "\n                      {name:>13}  armour {:>6.1}/{:>6.1}  structure {:>6.1}",
                    section.front_armor, section.rear_armor, section.internal
                );
            }
            lines.push(line);

            // **And what this mission's AI could do about jumping at all**,
            // which is the first thing a *nobody jumped* report needs and the
            // one fact a flight cannot see. A map with no jump-capable actor is
            // answered here, on the opening line, before anything has happened.
            let can: Vec<String> = step
                .actors
                .iter()
                .enumerate()
                .filter(|(_, actor)| actor.thrust > 0.0)
                .map(|(slot, actor)| format!("{slot} at {:.4}", actor.thrust))
                .collect();
            if step.actors.is_empty() {
            } else if can.is_empty() {
                lines.push(format!(
                    "tick {tick:>7}  jump jets: none of the {} AI Mechs on this map has any",
                    step.actors.len()
                ));
            } else {
                lines.push(format!(
                    "tick {tick:>7}  jump jets: {} of {} AI Mechs can jump, actor {}",
                    can.len(),
                    step.actors.len(),
                    can.join(", actor ")
                ));
            }
        }

        lines.extend(self.jet_events(&step));

        // **Every section that moved**, front, rear or structure. A breach is
        // named where it happens rather than left for the reader to infer: it
        // is the armour reaching zero with structure still behind it, which is
        // the condition the critical attempts run on.
        //
        // **Nothing is written once the Mech is destroyed**, which is the first
        // thing reading a real log taught this module. A wreck goes on being
        // shot, so every section goes on moving, and the first run this ledger
        // was flown with wrote **5,073 of its 5,182 lines after the death
        // line** — a quarter of a megabyte of a Mech that was already gone,
        // with the part anybody would read buried in the first two percent of
        // the file. The death line is the end of the record because it is the
        // end of the question.
        for (index, name) in SECTION_NAMES.iter().enumerate() {
            if self.died {
                break;
            }
            let now = step.sections[index];
            let was = self.sections[index];
            if now == was {
                continue;
            }
            // **And a change too small to print is not a line.** These are
            // written to one decimal, so a section drifting by hundredths
            // produced `armour 11.7 -> 11.7` — 2,555 times in that same run,
            // each of them saying nothing. The remembered value is deliberately
            // **not** updated here, so the drift keeps accumulating against it
            // and is reported on the tick it becomes visible rather than lost.
            if !Self::worth_printing(was, now) {
                continue;
            }
            let breached = was.front_armor > 0.0 && now.front_armor <= 0.0;
            let gone = was.internal > 0.0 && now.internal <= 0.0;
            let mut line = format!("tick {tick:>7}  {name:>13}");
            if now.front_armor != was.front_armor {
                let _ = write!(
                    line,
                    "  armour {:.1} -> {:.1}",
                    was.front_armor, now.front_armor
                );
            }
            if now.rear_armor != was.rear_armor {
                let _ = write!(
                    line,
                    "  rear {:.1} -> {:.1}",
                    was.rear_armor, now.rear_armor
                );
            }
            if now.internal != was.internal {
                let _ = write!(
                    line,
                    "  structure {:.1} -> {:.1}",
                    was.internal, now.internal
                );
            }
            if breached {
                line.push_str("  BREACHED");
            }
            if gone {
                line.push_str("  SECTION LOST");
            }
            lines.push(line);
            self.sections[index] = now;
        }

        // **And what the step says it did**, which is how a silent death is
        // told from a loud one.
        //
        // **Also silent after the death**, and for the same reason: these
        // counters are the whole mission's, so a wreck still being shot goes on
        // moving them and the lines say nothing about the question.
        let mut moved = String::new();
        if !self.died {
            for (index, (name, read)) in CAUSES.iter().enumerate() {
                let now = read(step.report);
                if now == 0 {
                    continue;
                }
                let _ = write!(moved, "  {name} {now}");
                self.causes[index] += now;
            }
        }
        if !moved.is_empty() {
            lines.push(format!("tick {tick:>7}  this step:{moved}"));
        }

        if step.destroyed && !self.died {
            self.died = true;
            let mut line = format!("tick {tick:>7}  THE PLAYER'S MECH IS DESTROYED, after");
            for (index, (name, _)) in CAUSES.iter().enumerate() {
                if self.causes[index] > 0 {
                    let _ = write!(line, "  {name} {}", self.causes[index]);
                }
            }
            if self.causes.iter().all(|total| *total == 0) {
                line.push_str(" no counted cause at all");
            }
            lines.push(line);
        }
        lines
    }

    /// **What the mission did this step**: every objective record that changes
    /// status (by group and record, with its kind, to be read against the
    /// scene's table), every scripted nuke as it fires with how far off the
    /// player is, every order the player gives a lance point, the player's
    /// position every ten seconds, and an actor collision that hurt the
    /// player with the nearest AI actor then.
    pub fn mission_events(&mut self, tick: i32, view: &MissionView) -> Vec<String> {
        let mut lines = Vec::new();
        let memory = &mut self.mission;
        let at = |p: [f32; 3]| format!("({:.0}, {:.0}, {:.0})", p[0], p[1], p[2]);
        if !memory.seen {
            memory.seen = true;
            memory.statuses = view
                .records
                .iter()
                .map(|(_, records)| records.iter().map(|(_, s)| s.clone()).collect())
                .collect();
            memory.nukes_fired = view.nukes_fired;
            memory.commands = view.commands.iter().copied().collect();
            lines.push(format!(
                "tick {tick:>7}  mission: {} groups, the player at {} heading {:.0}",
                view.records.len(),
                at(view.player),
                view.heading
            ));
            return lines;
        }
        for (star, (group, records)) in view.records.iter().enumerate() {
            let Some(before) = memory.statuses.get_mut(star) else {
                continue;
            };
            for (record, (kind, status)) in records.iter().enumerate() {
                let Some(was) = before.get_mut(record) else {
                    continue;
                };
                if was != status {
                    lines.push(format!(
                        "tick {tick:>7}  mission: group {group} record {record} (kind {kind:#x}) {was} -> {status}"
                    ));
                    *was = status.clone();
                }
            }
        }
        if view.nukes_fired > memory.nukes_fired {
            for centre in &view.sweeping {
                let (dx, dz) = (centre[0] - view.player[0], centre[2] - view.player[2]);
                lines.push(format!(
                    "tick {tick:>7}  mission: SCRIPTED NUKE at {}, the player {:.0} units off at {}",
                    at(*centre),
                    (dx * dx + dz * dz).sqrt(),
                    at(view.player)
                ));
            }
            memory.nukes_fired = view.nukes_fired;
        }
        for (slot, command) in &view.commands {
            if memory.commands.get(slot) != Some(command) {
                lines.push(format!(
                    "tick {tick:>7}  mission: lance point {slot} ordered: {command}"
                ));
                memory.commands.insert(*slot, command);
            }
        }
        if tick % PLAYER_POSITION_TICKS == 0 {
            lines.push(format!(
                "tick {tick:>7}  mission: the player at {} heading {:.0}",
                at(view.player),
                view.heading
            ));
        }
        if let Some((damage, nearest)) = view.collision {
            let who = match nearest {
                Some((index, group, distance)) => {
                    format!("nearest AI actor {index} of group {group}, {distance:.0} units off")
                }
                None => "no AI actor near".to_owned(),
            };
            lines.push(format!(
                "tick {tick:>7}  mission: COLLISION cost the player {damage:.1}; {who}; the player at {}",
                at(view.player)
            ));
        }
        lines
    }

    /// **What the lance did this step**, one line per thing worth knowing:
    /// a lancemate's first sight, a change of state or target (with where it
    /// and the target stand), each shot it fires (the rounds, the range and the
    /// height between them), each loss of armour or structure (and whether a
    /// splash hit anything that step), and its death with whose fire it was.
    pub fn lance_events(&mut self, tick: i32, lance: &[LanceView], splashed: bool) -> Vec<String> {
        let mut lines = Vec::new();
        let at = |p: [f32; 3]| format!("({:.0}, {:.0}, {:.0})", p[0], p[1], p[2]);
        for view in lance {
            let memory = self.lance.entry(view.slot).or_default();
            if memory.announced_death {
                continue;
            }
            let point = view.slot;
            let aimed = match view.target_at {
                Some(t) => {
                    let (dx, dz) = (t[0] - view.position[0], t[2] - view.position[2]);
                    format!(
                        "{} at {}, {:.0} units off and {:+.0} up",
                        view.target_is,
                        at(t),
                        (dx * dx + dz * dz).sqrt(),
                        t[1] - view.position[1]
                    )
                }
                None => view.target_is.clone(),
            };
            if !memory.seen {
                *memory = LanceMemory {
                    seen: true,
                    state: view.state,
                    target: view.target,
                    armour: view.armour,
                    structure: view.structure,
                    rounds: view.rounds,
                    engage_at_will: view.engage_at_will,
                    announced_death: false,
                };
                lines.push(format!(
                    "tick {tick:>7}  lance point {point}: {}t at {}, armour {:.1}, structure {:.1}, {} rounds",
                    view.tonnage,
                    at(view.position),
                    view.armour,
                    view.structure,
                    view.rounds
                ));
                continue;
            }
            if view.destroyed {
                memory.announced_death = true;
                let by = match view.killer {
                    Some(Some(source)) if source == view.own_source => "ITS OWN FIRE".to_owned(),
                    Some(Some(source)) => format!("shot source {source:#06x}"),
                    Some(None) => "nobody the runtime could name".to_owned(),
                    None => "no recorded killer".to_owned(),
                };
                lines.push(format!(
                    "tick {tick:>7}  LANCE POINT {point} DESTROYED at {}, killed by {by}; in state {} after {aimed}",
                    at(view.position),
                    view.state
                ));
                continue;
            }
            if view.state != memory.state || view.target != memory.target {
                lines.push(format!(
                    "tick {tick:>7}  lance point {point} at {}: state {} -> {}, after {aimed}",
                    at(view.position),
                    memory.state,
                    view.state
                ));
                memory.state = view.state;
                memory.target = view.target;
            }
            if view.engage_at_will != memory.engage_at_will {
                lines.push(format!(
                    "tick {tick:>7}  lance point {point}: engage at will {}",
                    if view.engage_at_will { "on" } else { "off" }
                ));
                memory.engage_at_will = view.engage_at_will;
            }
            if view.rounds < memory.rounds {
                lines.push(format!(
                    "tick {tick:>7}  lance point {point} fires {} rounds from {} at {aimed}",
                    memory.rounds - view.rounds,
                    at(view.position)
                ));
            }
            memory.rounds = view.rounds;
            let shows = |a: f32, b: f32| format!("{a:.1}") != format!("{b:.1}");
            if shows(memory.armour, view.armour) || shows(memory.structure, view.structure) {
                lines.push(format!(
                    "tick {tick:>7}  lance point {point} hit at {}: armour {:.1} -> {:.1}, structure {:.1} -> {:.1}{}",
                    at(view.position),
                    memory.armour,
                    view.armour,
                    memory.structure,
                    view.structure,
                    if splashed { "; a splash struck this step" } else { "" }
                ));
                memory.armour = view.armour;
                memory.structure = view.structure;
            }
        }
        lines
    }

    /// Whether a section's change would show at the precision it is written to.
    ///
    /// One decimal place, which is what the lines format. A difference that
    /// rounds to the same string would print `armour 11.7 -> 11.7`, and a line
    /// that says nothing is worse than no line: it is the kind of thing a reader
    /// learns to skip, and then skips the one that mattered.
    fn worth_printing(was: SectionDurability, now: SectionDurability) -> bool {
        let shows = |before: f32, after: f32| format!("{before:.1}") != format!("{after:.1}");
        shows(was.front_armor, now.front_armor)
            || shows(was.rear_armor, now.rear_armor)
            || shows(was.internal, now.internal)
    }

    /// **What the AI did about its jets this step**, and the four lines are
    /// four different answers to *the enemy never jumps*.
    ///
    /// The report this exists for is one a diagnostic already contradicts:
    /// `manoeuvre_diagnostic` measures an actor on `lut2scn1` rising five
    /// thousand units, and the owner flying that map saw nothing. The two runs
    /// are not the same program — a flight has a player in it who moves,
    /// shoots and kills — so the question is not *does the rule work* but *what
    /// happened to this actor on this run*, and only the run can say.
    ///
    /// Each line rules something out:
    ///
    /// - **asks for its jets** — the manoeuvre layer wanted a jump. Absent, the
    ///   arm was never selected;
    /// - **leaves the ground** — the jets actually lifted it. Commanded without
    ///   this is thrust or charge, not the arm;
    /// - **lands** — with the rise and the time, so a burn too small to notice
    ///   is told from one that did not happen;
    /// - **destroyed without ever jumping** — the likeliest answer of all on a
    ///   map with one jump-capable Mech, and invisible from inside the cockpit.
    fn jet_events(&mut self, step: &Step<'_>) -> Vec<String> {
        let tick = step.tick;
        let mut lines = Vec::new();
        if self.jets.len() < step.actors.len() {
            self.jets.resize(step.actors.len(), JetState::default());
        }
        for (slot, actor) in step.actors.iter().enumerate() {
            let state = &mut self.jets[slot];
            if actor.destroyed {
                // **The line that answers the report when nothing jumped.** A
                // jump-capable actor that dies before it ever burns is why a
                // map with one such Mech can look like a map with none.
                if !state.announced {
                    state.announced = true;
                    if actor.thrust > 0.0 && !state.ever_airborne {
                        lines.push(format!(
                            "tick {tick:>7}  actor {slot} destroyed, and it could jump and never did"
                        ));
                    }
                }
                continue;
            }
            if actor.commanded && !state.ever_commanded {
                state.ever_commanded = true;
                lines.push(format!(
                    "tick {tick:>7}  actor {slot} asks for its jets, manoeuvre {}, thrust {:.4}",
                    actor.manoeuvre, actor.thrust
                ));
            }
            if actor.firing && !state.ever_fired {
                state.ever_fired = true;
                lines.push(format!(
                    "tick {tick:>7}  actor {slot} fires its jets, manoeuvre {}",
                    actor.manoeuvre
                ));
            }
            // **Held and not burning**, which is the arm working and the jets
            // not. Said once, after a second of it, so a Mech with no thrust
            // does not write a line a step for the rest of the mission.
            if actor.commanded && !actor.firing {
                state.held_dry += 1;
                if state.held_dry >= HELD_DRY_TICKS && !state.said_dry {
                    state.said_dry = true;
                    lines.push(format!(
                        "tick {tick:>7}  actor {slot} has held its jets {} ticks without a burn, manoeuvre {}, thrust {:.4}",
                        state.held_dry, actor.manoeuvre, actor.thrust
                    ));
                }
            } else {
                state.held_dry = 0;
            }
            if !actor.supported && !state.airborne {
                state.airborne = true;
                state.ever_airborne = true;
                state.ground = actor.height;
                state.peak = actor.height;
                state.since = tick;
                lines.push(format!(
                    "tick {tick:>7}  actor {slot} leaves the ground, manoeuvre {}",
                    actor.manoeuvre
                ));
            }
            if state.airborne {
                state.peak = state.peak.max(actor.height);
                if actor.supported {
                    state.airborne = false;
                    lines.push(format!(
                        "tick {tick:>7}  actor {slot} lands, rose {:.0} units over {} ticks",
                        state.peak - state.ground,
                        tick - state.since
                    ));
                }
            }
        }
        lines
    }
}

/// A bound target as [`MISSION_TRACE_ENV`] names it: its family and slot,
/// where it is, and the radius a proximity question measures it by.
fn traced_target(runtime: &MissionRuntime, handle: mercs_sim::ai::TargetHandle) -> String {
    use mercs_sim::ai::TargetFamily;
    let family = match handle.family() {
        Some(TargetFamily::NavigationMarker) => "marker",
        Some(TargetFamily::Actor) => "actor",
        Some(TargetFamily::StaticWorldObject) => "static",
        None => "handle",
    };
    let at = runtime.world.position(handle).map_or_else(
        || "nowhere".to_owned(),
        |p| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z),
    );
    let radius = match runtime.world.marker_radius(handle) {
        Some(r) if r > 0.0 => r,
        _ => mercs_sim::objectives::DEFAULT_PROXIMITY_RADIUS,
    };
    format!("{family} {} at {at} radius {radius:.0}", handle.slot())
}

/// [`MISSION_TRACE_ENV`]'s table of one star, written once: the player's
/// under its own heading, any other group's with its group named on each
/// line.
fn mission_table_lines(runtime: &MissionRuntime, star: usize, players: bool) -> Vec<String> {
    use mercs_sim::mission::{DependencyMode, Relation, Requirement};
    let tick = runtime.tick;
    let mission = &runtime.mission;
    let spec = &mission.spec.stars[star];
    let group = spec.group_index;
    let (heading, of) = if players {
        (format!("the player's star is group {group}"), String::new())
    } else {
        (format!("group {group}"), format!("group {group} "))
    };
    let mut lines = vec![format!(
        "tick {tick:>7}  trace mission: {heading}, {} records, deadline {} s",
        spec.objectives.len(),
        spec.deadline_seconds
    )];
    for (record, objective) in spec.objectives.iter().enumerate() {
        let requirement = match objective.requirement {
            Requirement::Mandatory => 'M',
            Requirement::Optional => 'O',
            Requirement::Neither => 'N',
        };
        let mode = match objective.dependency_mode {
            DependencyMode::Any => "any",
            DependencyMode::All => "all",
        };
        let dependencies: Vec<String> = objective
            .dependencies
            .iter()
            .map(|d| {
                let relation = match d.relation {
                    Relation::Complete => "complete",
                    Relation::Succeeded => "succeeded",
                    Relation::Failed => "failed",
                };
                format!("{relation} {}.{}", d.reference.group, d.reference.record)
            })
            .collect();
        let control = objective.control_target.map_or_else(String::new, |t| {
            format!(" acts on {}.{}", t.group, t.record)
        });
        let targets: Vec<String> = runtime
            .bound
            .get(star)
            .and_then(|s| s.get(record))
            .map(|b| {
                b.handles()
                    .iter()
                    .map(|h| traced_target(runtime, *h))
                    .collect()
            })
            .unwrap_or_default();
        lines.push(format!(
            "tick {tick:>7}  trace mission: {of}record {record} kind {:#x} {requirement} {} \
             {mode}({}){control} deadline {} targets [{}]",
            objective.kind_mask,
            if objective.visible { "shown" } else { "hidden" },
            dependencies.join(", "),
            objective.deadline_seconds,
            targets.join("; ")
        ));
    }
    lines
}

/// [`MISSION_TRACE_ENV`]'s lines on a tick that traces: the star's status,
/// the group's anchor, and every mandatory record not yet succeeded with
/// each bound target's distance from the anchor.
fn mission_holds_lines(runtime: &MissionRuntime, star: usize) -> Vec<String> {
    use mercs_sim::mission::{Requirement, Status};
    let tick = runtime.tick;
    let mission = &runtime.mission;
    let spec = &mission.spec.stars[star];
    let states = &mission.objectives[star];
    let anchor = runtime
        .observers
        .get(star)
        .and_then(|o| o.anchor)
        .and_then(|a| runtime.world.position(a));
    let mut lines = vec![format!(
        "tick {tick:>7}  trace mission: star {:?}, the mission {}, the anchor at {}",
        mission.stars[star].status,
        if runtime.mission_over() {
            "over"
        } else if mission.complete() {
            "complete, ending"
        } else {
            "running"
        },
        anchor.map_or_else(
            || "nowhere".to_owned(),
            |p| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z)
        )
    )];
    let mut holding = Vec::new();
    for (record, objective) in spec.objectives.iter().enumerate() {
        if objective.requirement != Requirement::Mandatory
            || states[record].status == Status::Succeeded
        {
            continue;
        }
        holding.push(record);
        let distances: Vec<String> = runtime
            .bound
            .get(star)
            .and_then(|s| s.get(record))
            .map(|b| {
                b.handles()
                    .iter()
                    .map(|h| {
                        let d = match (anchor, runtime.world.position(*h)) {
                            (Some(a), Some(p)) => format!(
                                "{:.0}",
                                ((a.x - p.x).powi(2) + (a.y - p.y).powi(2) + (a.z - p.z).powi(2))
                                    .sqrt()
                            ),
                            _ => "?".to_owned(),
                        };
                        format!("{}, {d} from the anchor", traced_target(runtime, *h))
                    })
                    .collect()
            })
            .unwrap_or_default();
        lines.push(format!(
            "tick {tick:>7}  trace mission: holding the end: record {record} kind {:#x} {} {:?} \
             [{}]",
            objective.kind_mask,
            if states[record].visible {
                "shown"
            } else {
                "hidden"
            },
            states[record].status,
            distances.join("; ")
        ));
    }
    if holding.is_empty() {
        lines.push(format!(
            "tick {tick:>7}  trace mission: every mandatory record has succeeded"
        ));
    }
    lines
}

/// [`ACTOR_TRACE_ENV`]'s lines for one tick: each AI actor, then each path
/// task's pose (authored frame) and where its subtree is carried to.
/// [`AI_FIRE_TRACE_ENV`]'s lines for one step, against what the last step
/// left in `firing` and `destroyed`.
fn fire_trace_lines(
    runtime: &MissionRuntime,
    firing: &mut Vec<Vec<bool>>,
    destroyed: &mut Vec<bool>,
) -> Vec<String> {
    let tick = runtime.tick;
    let mut lines = Vec::new();
    firing.resize(runtime.ai.len(), Vec::new());
    for (ai, actor) in runtime.ai.iter().enumerate() {
        let was = &mut firing[ai];
        was.resize(actor.mech.slots.len(), false);
        for (k, slot) in actor.mech.slots.iter().enumerate() {
            let now = slot.phase == mercs_sim::weapons::SlotPhase::Firing;
            if now && !was[k] {
                let name = slot
                    .mount
                    .catalog_index
                    .and_then(mercs_sim::weapon_catalog::entry_at)
                    .map_or("?", |e| e.name);
                lines.push(format!(
                    "tick {tick:>7}  trace fire ai {ai} slot {k} {name} group {}",
                    slot.mount.group
                ));
            }
            was[k] = now;
        }
    }
    let statics = runtime.world.statics.len();
    destroyed.resize(statics, false);
    for (index, gone) in destroyed.iter_mut().enumerate() {
        let now = i32::try_from(index)
            .ok()
            .and_then(|i| runtime.world.statics.get(i))
            .is_some_and(|s| mercs_sim::objectives::is_destroyed(s.flags));
        if now && !*gone {
            lines.push(format!("tick {tick:>7}  trace static {index} destroyed"));
        }
        *gone = now;
    }
    lines
}

fn actor_trace_lines(runtime: &MissionRuntime) -> Vec<String> {
    let tick = runtime.tick;
    let mut lines = Vec::new();
    for (slot, actor) in runtime.ai.iter().enumerate() {
        let p = actor.mech.position;
        let under = runtime.support.height_below(p.x, p.z, p.y);
        lines.push(format!(
            "tick {tick:>7}  trace actor {slot} at ({:.0}, {:.0}, {:.0}) supported {} \
             destroyed {} surface below {under:.0}",
            p.x, p.y, p.z, actor.mech.supported, actor.mech.destroyed
        ));
        // **Its drive** (wave 5's G9, to say why spa2's fighters were slow
        // to the fight): the rule state and manoeuvre, the throttle and turn
        // it commands, its heading, its speed over the ground and its
        // contact flags.
        let (vx, vz) = (actor.mech.motion_x.velocity, actor.mech.motion_z.velocity);
        lines.push(format!(
            "tick {tick:>7}  trace drive {slot} class {} movement {} gravity {:.3} state {} \
             manoeuvre {} throttle {:.6} turn {:.3} heading {:.1} speed {:.2} contact flags \
             {:#06x}",
            actor.mech.spec.actor_class,
            actor.mech.spec.movement,
            actor.mech.gravity.multiplier(),
            actor.rules.state,
            actor.manoeuvre.current,
            actor.input.throttle,
            actor.input.turn,
            actor.mech.heading_degrees,
            vx.hypot(vz),
            runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten()
                .and_then(|handle| runtime.world.flags(handle))
                .map_or(0, |flags| flags.0),
        ));
        // **Its quarry and what reaches it** (wave 5's G11, to say why spa2's
        // fighters circled the station and who killed them): the target its
        // manoeuvre works against and the plan distance to it, the standing
        // collision and its partner, its durability and the last unit whose
        // blow reached it.
        let target = actor.manoeuvre.target;
        let distance = target
            .and_then(|handle| runtime.world.position(handle))
            .map_or(-1.0, |q| (q.x - p.x).hypot(q.z - p.z));
        let durability: f32 = actor
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor + s.internal)
            .sum();
        lines.push(format!(
            "tick {tick:>7}  trace aim {slot} target {} plan distance {distance:.0} collided {} \
             partner {:?} durability {durability:.1} last damaged by {:?}",
            target.map_or_else(|| "none".to_owned(), |handle| format!("{:#06x}", handle.0)),
            actor.collision.consecutive,
            actor.collision.partner,
            actor.mech.last_damaged_by,
        ));
    }
    for (index, task) in runtime.path_tasks.iter().enumerate() {
        let Some(pose) = task.motion.pose() else {
            continue;
        };
        let carried = task.carried.apply([0.0; 3]);
        lines.push(format!(
            "tick {tick:>7}  trace path {index} pose ({:.0}, {:.0}, {:.0}) angles ({:.1}, {:.1}, \
             {:.1}) ended {} unposed {} carries the origin to ({:.0}, {:.0}, {:.0})",
            pose.position[0],
            pose.position[1],
            pose.position[2],
            pose.angles[0],
            pose.angles[1],
            pose.angles[2],
            task.motion.ended(),
            task.unposed,
            carried[0],
            carried[1],
            carried[2]
        ));
    }
    lines
}

/// The mission as the mission ledger reads it.
fn mission_view(runtime: &MissionRuntime, report: &StepReport) -> MissionView {
    let records = runtime
        .mission
        .spec
        .stars
        .iter()
        .enumerate()
        .map(|(star, spec)| {
            let statuses = runtime.mission.objectives.get(star);
            (
                spec.group_index,
                spec.objectives
                    .iter()
                    .enumerate()
                    .map(|(record, objective)| {
                        let status = statuses
                            .and_then(|s| s.get(record))
                            .map_or_else(|| "?".to_owned(), |s| format!("{:?}", s.status));
                        (objective.kind_mask, status)
                    })
                    .collect(),
            )
        })
        .collect();
    let player = runtime.pilots[0].mech.position;
    let collision = (report.actor_collisions > 0 && report.collision_damage > 0.0).then(|| {
        let nearest = runtime
            .ai
            .iter()
            .enumerate()
            .map(|(index, actor)| {
                let (dx, dz) = (
                    actor.mech.position.x - player.x,
                    actor.mech.position.z - player.z,
                );
                (index, actor.group, (dx * dx + dz * dz).sqrt())
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        (report.collision_damage, nearest)
    });
    MissionView {
        records,
        nukes_fired: runtime.nukes_fired,
        sweeping: runtime
            .scripted_nukes
            .iter()
            .map(|nuke| [nuke.position.x, nuke.position.y, nuke.position.z])
            .collect(),
        commands: (1..=3)
            .map(|slot| (slot, runtime.lance_point(slot)))
            .filter(|(_, point)| point.filled)
            .map(|(slot, point)| (slot, point.command))
            .collect(),
        player: [player.x, player.y, player.z],
        heading: runtime.pilots[0].mech.heading_degrees,
        collision,
    }
}

/// The player's lancemates as the ledger reads them.
fn lance_views(runtime: &MissionRuntime) -> Vec<LanceView> {
    use mercs_sim::ai::{TargetFamily, TargetHandle};
    runtime
        .ai
        .iter()
        .filter(|actor| actor.group == runtime.pilots[0].group)
        .map(|actor| {
            let handle = TargetHandle(actor.rules.targets.working);
            let own = runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten();
            let target_is = match handle.family() {
                _ if handle.0 == 0 => "no target".to_owned(),
                Some(TargetFamily::Actor) => {
                    let slot = i32::from(handle.slot());
                    let allegiance = runtime.world.actors.get(slot).and_then(|a| a.allegiance);
                    format!("actor {slot} ({allegiance:?})")
                }
                Some(TargetFamily::StaticWorldObject) => {
                    format!("static object {}", handle.slot())
                }
                Some(TargetFamily::NavigationMarker) => format!("nav marker {}", handle.slot()),
                None => format!("handle {:#06x}", handle.0),
            };
            let sum = |f: fn(&SectionDurability) -> f32| -> f32 {
                actor.mech.sections.iter().map(|s| f(s).max(0.0)).sum()
            };
            LanceView {
                slot: actor.formation_slot,
                tonnage: actor.mech.spec.tonnage,
                position: [
                    actor.mech.position.x,
                    actor.mech.position.y,
                    actor.mech.position.z,
                ],
                state: actor.rules.state,
                target: handle.0,
                target_is,
                target_at: runtime.world.position(handle).map(|p| [p.x, p.y, p.z]),
                armour: sum(|s| s.front_armor) + sum(|s| s.rear_armor),
                structure: sum(|s| s.internal),
                rounds: actor.mech.ammunition.iter().map(|bin| bin.rounds).sum(),
                engage_at_will: actor.engage_at_will,
                destroyed: actor.mech.destroyed,
                killer: own.and_then(|handle| runtime.killer_of(handle)),
                own_source: own.map_or(u32::MAX, |handle| u32::from(handle.0)),
            }
        })
        .collect()
}

/// **The cockpit as its ledger reads it** ([`RunLog::cockpit_events`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CockpitView {
    /// Whether the damage gate is open (`MissionRuntime::damage_live`).
    pub damage_live: bool,
    /// The step's impacts and splash hits, which the gate refuses while
    /// it is closed.
    pub blows: u64,
    /// The player's hard landing this step, each leg's.
    pub landing: Option<f32>,
    pub breach_sounds: usize,
    pub critical_sounds: usize,
    /// The player's jolts this step: the cause and the vector.
    pub jolts: Vec<(&'static str, [f32; 3])>,
    /// The palette dips counted so far this mission.
    pub palette_dips: u32,
    /// The pilot's status as the death recorded it.
    pub fate: Option<&'static str>,
    /// The player's contacts this step, as lines' bodies.
    pub contacts: Vec<String>,
    /// Every destroyed AI Mech and its recorded killer.
    pub ai_dead: Vec<(usize, Option<Option<u32>>)>,
    pub player_source: u32,
    pub kills: u32,
}

/// What the cockpit ledger remembers between steps.
#[derive(Debug, Clone, Default, PartialEq)]
struct CockpitMemory {
    gate_open: bool,
    refused: u64,
    dips: u32,
    fate_written: bool,
    ai_dead: std::collections::BTreeSet<usize>,
}

/// The cockpit, read off the runtime.
fn cockpit_view(runtime: &MissionRuntime, report: &StepReport) -> CockpitView {
    use mercs_sim::mission_runtime::{JoltCause, PilotFate};
    let sounds = |resource| {
        runtime
            .sounds
            .iter()
            .filter(|s| s.resource == resource)
            .count()
    };
    CockpitView {
        damage_live: runtime.damage_live(),
        blows: report.impacts + report.splash_hits,
        landing: report.player_landing,
        breach_sounds: sounds(mercs_sim::audio::BREACH_SOUND),
        critical_sounds: sounds(mercs_sim::audio::CRITICAL_SOUND),
        jolts: runtime.pilots[0]
            .jolts
            .iter()
            .map(|jolt| {
                let cause = match jolt.cause {
                    JoltCause::Projectile => "a shot",
                    JoltCause::Landing => "landing",
                    JoltCause::Collision => "collision",
                };
                (cause, [jolt.vector.x, jolt.vector.y, jolt.vector.z])
            })
            .collect(),
        palette_dips: runtime.pilots[0].palette_dips,
        contacts: runtime.pilots[0]
            .contacts
            .iter()
            .map(|c| {
                use mercs_sim::mission_runtime::{ContactOutcome, Solid};
                let met = match c.met {
                    Solid::Actor => "a Mech",
                    Solid::Static => "a static object",
                    Solid::World => "the world",
                };
                let outcome = match c.outcome {
                    ContactOutcome::Ground => "taken as ground, no sound or jolt".to_owned(),
                    ContactOutcome::OutsideCockpit => {
                        "outside the cockpit, no sound or jolt".to_owned()
                    }
                    ContactOutcome::Latched => {
                        "latched by an earlier contact, no sound or jolt".to_owned()
                    }
                    ContactOutcome::TooSlow => "under the speed gate, no sound or jolt".to_owned(),
                    ContactOutcome::Jolted { volume } => {
                        format!("jolted, sound at volume {volume} of 100")
                    }
                };
                format!(
                    "{met} at speed {:.2}, normal y {:.2}: {outcome}",
                    c.speed, c.normal_y
                )
            })
            .collect(),
        fate: runtime.pilot_fate().map(|fate| match fate {
            PilotFate::Ejected if runtime.player_ejected_by_key() => "ejected, by the key",
            PilotFate::Ejected => "ejected, by the auto-eject",
            PilotFate::Dead => "dead",
        }),
        ai_dead: runtime
            .ai
            .iter()
            .enumerate()
            .filter(|(_, actor)| actor.mech.destroyed)
            .map(|(index, actor)| {
                let own = runtime
                    .actor_handles
                    .get(actor.actor_index)
                    .copied()
                    .flatten();
                (index, own.and_then(|handle| runtime.killer_of(handle)))
            })
            .collect(),
        player_source: runtime.player_shot_source(),
        kills: runtime.confirmed_kills(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> [SectionDurability; SECTION_COUNT] {
        [SectionDurability {
            front_armor: 18.0,
            rear_armor: 0.0,
            internal: 6.0,
        }; SECTION_COUNT]
    }

    fn step<'a>(
        tick: i32,
        sections: &'a [SectionDurability; SECTION_COUNT],
        destroyed: bool,
        report: &'a StepReport,
    ) -> Step<'a> {
        Step {
            tick,
            sections,
            destroyed,
            report,
            actors: &[],
        }
    }

    /// A step with a jet ledger: the same helper, plus the actors.
    fn flying<'a>(
        tick: i32,
        sections: &'a [SectionDurability; SECTION_COUNT],
        report: &'a StepReport,
        actors: &'a [ActorJets],
    ) -> Step<'a> {
        Step {
            tick,
            sections,
            destroyed: false,
            report,
            actors,
        }
    }

    fn grounded(thrust: f32) -> ActorJets {
        ActorJets {
            thrust,
            commanded: false,
            firing: false,
            supported: true,
            height: 0.0,
            destroyed: false,
            manoeuvre: -1,
        }
    }

    /// **A quiet mission writes one line and then nothing**, which is what
    /// makes the log safe to leave on for half an hour.
    #[test]
    fn an_untouched_mech_writes_only_its_opening() {
        let mut log = RunLog::default();
        let sections = fresh();
        let report = StepReport::default();
        let opening = log.events(step(0, &sections, false, &report));
        assert_eq!(opening.len(), 1);
        assert!(opening[0].contains("mission opens"));
        for tick in 1..500 {
            assert!(
                log.events(step(tick, &sections, false, &report)).is_empty(),
                "a step that changed nothing wrote a line"
            );
        }
    }

    /// **The two hits the owner's report turns on**, written the way a reader
    /// would have to read them: the first takes armour and says nothing else,
    /// the second breaches and takes the section with it.
    #[test]
    fn a_head_taken_in_two_hits_reads_as_two_hits() {
        let mut log = RunLog::default();
        let mut sections = fresh();
        let report = StepReport::default();
        let _ = log.events(step(0, &sections, false, &report));

        // The first cER PPC: 15 into 18 points of armour.
        sections[0].front_armor = 3.0;
        let first = log.events(step(100, &sections, false, &report));
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("head"), "{}", first[0]);
        assert!(first[0].contains("armour 18.0 -> 3.0"), "{}", first[0]);
        assert!(!first[0].contains("BREACHED"), "nothing was breached yet");

        // The second: the armour goes and the six points behind it with it.
        sections[0].front_armor = 0.0;
        sections[0].internal = 0.0;
        let second = log.events(step(140, &sections, true, &report));
        assert!(second[0].contains("BREACHED"), "{}", second[0]);
        assert!(second[0].contains("SECTION LOST"), "{}", second[0]);
        let death = second
            .iter()
            .find(|line| line.contains("IS DESTROYED"))
            .expect("the death was not written");
        // **And it says the death had no counted cause**, which is exactly the
        // distinction the flight report needed: a head taken off is not a
        // cockpit critical, and the log must not let the two read alike.
        assert!(death.contains("no counted cause at all"), "{death}");
    }

    /// **A silent death names its cause**, so the cockpit critical is never
    /// again something anybody has to guess at.
    #[test]
    fn a_cockpit_critical_is_named_in_the_death_line() {
        let mut log = RunLog::default();
        let sections = fresh();
        let mut report = StepReport::default();
        let _ = log.events(step(0, &sections, false, &report));

        report.critical_hits = 1;
        report.equipment_deaths = 1;
        let lines = log.events(step(90, &sections, true, &report));
        let death = lines
            .iter()
            .find(|line| line.contains("IS DESTROYED"))
            .expect("a death line");
        assert!(death.contains("equipment deaths 1"), "{death}");
        assert!(death.contains("criticals 1"), "{death}");
        // Written once, not on every tick of the wreck.
        assert!(
            log.events(step(91, &sections, true, &report))
                .iter()
                .all(|line| !line.contains("IS DESTROYED"))
        );
    }

    /// **The opening line answers the map**, which is the first thing a
    /// *nobody jumped* report needs: how many of these Mechs could have.
    #[test]
    fn the_opening_says_how_many_ai_mechs_can_jump_at_all() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let actors = [grounded(0.0), grounded(0.0987), grounded(0.0)];
        let lines = log.events(flying(0, &sections, &report, &actors));
        let jets = lines
            .iter()
            .find(|line| line.contains("jump jets"))
            .expect("the opening should say");
        assert!(jets.contains("1 of 3"), "{jets}");
        assert!(jets.contains("actor 1 at 0.0987"), "{jets}");
    }

    /// And a map where nothing can jump says so outright, rather than leaving
    /// a reader to notice an absence.
    #[test]
    fn a_map_with_no_jets_says_so_on_its_opening_line() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let actors = [grounded(0.0), grounded(0.0)];
        let lines = log.events(flying(0, &sections, &report, &actors));
        assert!(
            lines.iter().any(|line| line.contains("none of the 2")),
            "{lines:?}"
        );
    }

    /// **A whole burn, and each line rules something different out.**
    #[test]
    fn a_burn_is_recorded_from_the_command_to_the_landing() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0987);
        log.events(flying(0, &sections, &report, &[actor]));

        actor.commanded = true;
        actor.firing = true;
        actor.manoeuvre = 4;
        let asked = log.events(flying(10, &sections, &report, &[actor]));
        assert!(
            asked
                .iter()
                .any(|line| line.contains("asks for its jets") && line.contains("manoeuvre 4")),
            "{asked:?}"
        );
        // Asked once, said once: a held button is not a line a step.
        assert!(
            log.events(flying(11, &sections, &report, &[actor]))
                .is_empty()
        );

        actor.supported = false;
        actor.height = 100.0;
        let left = log.events(flying(12, &sections, &report, &[actor]));
        assert!(
            left.iter().any(|line| line.contains("leaves the ground")),
            "{left:?}"
        );

        actor.height = 5_059.0;
        assert!(
            log.events(flying(40, &sections, &report, &[actor]))
                .is_empty()
        );
        actor.height = 3_000.0;
        actor.supported = true;
        let landed = log.events(flying(60, &sections, &report, &[actor]));
        let line = landed
            .iter()
            .find(|line| line.contains("lands"))
            .expect("a landing");
        // Measured from where it stood when it left, not from the map's floor.
        assert!(line.contains("rose 4959 units"), "{line}");
        assert!(line.contains("over 48 ticks"), "{line}");
    }

    /// **The log stops at the death line**, which reading a real one taught it.
    ///
    /// A wreck goes on being shot, so every section goes on moving. The first
    /// flight this was used on wrote 5,073 of its 5,182 lines after the player
    /// was destroyed.
    #[test]
    fn nothing_is_written_after_the_mech_is_destroyed() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let mut sections = fresh();
        log.events(step(0, &sections, false, &report));

        sections[1].front_armor = 10.0;
        let dying = log.events(step(10, &sections, true, &report));
        assert!(
            dying.iter().any(|line| line.contains("DESTROYED")),
            "{dying:?}"
        );
        // The section that moved on the death tick is still reported:
        // index 1, the left torso.
        assert!(dying.iter().any(|line| line.contains("left torso")));

        // And then nothing, however much the wreck is shot.
        for tick in 11..200 {
            sections[1].front_armor -= 1.0;
            sections[0].internal -= 0.5;
            assert!(
                log.events(step(tick, &sections, true, &report)).is_empty(),
                "a wreck wrote a line at tick {tick}"
            );
        }
    }

    /// **A change too small to print is not a line**, and the drift is kept
    /// rather than dropped: it is reported on the tick it becomes visible.
    #[test]
    fn a_change_below_the_printed_precision_waits_until_it_shows() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let mut sections = fresh();
        log.events(step(0, &sections, false, &report));

        // Eight hundredths, one at a time: nothing to say for the first four.
        for tick in 1..=4 {
            sections[1].front_armor -= 0.01;
            assert!(
                log.events(step(tick, &sections, false, &report)).is_empty(),
                "hundredths should not print at tick {tick}"
            );
        }
        // The fifth crosses the rounding, and the line is measured from where
        // the last *printed* line left it rather than from the previous tick.
        sections[1].front_armor -= 0.01;
        let lines = log.events(step(5, &sections, false, &report));
        let line = lines
            .iter()
            .find(|line| line.contains("left torso"))
            .expect("the accumulated drift should print");
        assert!(line.contains("18.0 -> 17.9"), "{line}");
    }

    /// **A missing directory is made rather than losing the flight**, which is
    /// the failure that actually happened: a Desktop redirected to OneDrive, a
    /// path that named the un-redirected one, and a mission flown believing the
    /// log was on.
    #[test]
    fn opening_a_log_makes_the_directory_it_names() {
        let root = std::env::temp_dir().join(format!(
            "mercs-runlog-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos())
        ));
        let path = root.join("nested").join("flight.log");
        assert!(!root.exists());
        let log = RunLog::open_at(Some(path.display().to_string()));
        assert!(log.file.is_some(), "the log should have opened");
        assert!(
            path.is_file(),
            "the file should exist at {}",
            path.display()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// And a path with no directory part at all is left alone rather than
    /// having `create_dir_all("")` attempted on it.
    #[test]
    fn a_bare_filename_needs_no_directory_made() {
        let name = format!("mercs-runlog-bare-{}.log", std::process::id());
        let log = RunLog::open_at(Some(name.clone()));
        assert!(log.file.is_some());
        let _ = std::fs::remove_file(&name);
    }

    /// **Held and not burning is its own answer**, and the one that separates
    /// the manoeuvre layer working from the jets working.
    ///
    /// One actor on `lut2scn1` holds its jump button for 6,881 ticks on a
    /// chassis with no thrust at all. From outside that is indistinguishable
    /// from an arm that was never selected.
    #[test]
    fn a_jump_button_held_with_no_burn_is_named_once() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0);
        log.events(flying(0, &sections, &report, &[actor]));

        actor.commanded = true;
        actor.manoeuvre = 4;
        let mut said = 0;
        for tick in 1..1_000 {
            for line in log.events(flying(tick, &sections, &report, &[actor])) {
                if line.contains("without a burn") {
                    said += 1;
                    assert!(line.contains("thrust 0.0000"), "{line}");
                }
            }
        }
        assert_eq!(
            said, 1,
            "the dry hold should be said once, not never or always"
        );
    }

    /// And a burn that works never writes that line.
    #[test]
    fn a_working_burn_is_not_reported_as_a_dry_hold() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0987);
        log.events(flying(0, &sections, &report, &[actor]));
        actor.commanded = true;
        actor.firing = true;
        for tick in 1..1_000 {
            for line in log.events(flying(tick, &sections, &report, &[actor])) {
                assert!(!line.contains("without a burn"), "{line}");
            }
        }
    }

    /// **The line that answers the report when nothing jumped at all.**
    ///
    /// A map with one jump-capable Mech looks like a map with none if the
    /// player kills it first, and from the cockpit those are the same flight.
    #[test]
    fn a_jump_capable_actor_that_dies_without_jumping_is_named() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0987);
        log.events(flying(0, &sections, &report, &[actor]));

        actor.destroyed = true;
        let died = log.events(flying(500, &sections, &report, &[actor]));
        assert!(
            died.iter()
                .any(|line| line.contains("could jump and never did")),
            "{died:?}"
        );
        // Once, and not again for the rest of the mission.
        assert!(
            log.events(flying(501, &sections, &report, &[actor]))
                .is_empty()
        );
    }

    /// A Mech with no jets that dies is not worth a line: it was never a
    /// candidate, and a log that says so on every death is a log nobody reads.
    #[test]
    fn a_jetless_actor_that_dies_is_not_mentioned() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0);
        log.events(flying(0, &sections, &report, &[actor]));
        actor.destroyed = true;
        assert!(
            log.events(flying(500, &sections, &report, &[actor]))
                .is_empty()
        );
    }

    /// And an actor that jumped and then died says nothing on its death: the
    /// question it would answer is already answered.
    #[test]
    fn an_actor_that_jumped_before_it_died_is_not_mentioned() {
        let mut log = RunLog::default();
        let report = StepReport::default();
        let sections = fresh();
        let mut actor = grounded(0.0987);
        log.events(flying(0, &sections, &report, &[actor]));
        actor.supported = false;
        actor.height = 500.0;
        log.events(flying(10, &sections, &report, &[actor]));
        actor.supported = true;
        log.events(flying(20, &sections, &report, &[actor]));
        actor.destroyed = true;
        let died = log.events(flying(30, &sections, &report, &[actor]));
        assert!(
            !died.iter().any(|line| line.contains("never did")),
            "{died:?}"
        );
    }

    fn lancemate(
        rounds: i32,
        armour: f32,
        destroyed: bool,
        killer: Option<Option<u32>>,
    ) -> LanceView {
        LanceView {
            slot: 2,
            tonnage: 50,
            position: [1000.0, 0.0, 2000.0],
            state: 3,
            target: 0x0205,
            target_is: "actor 5 (Some(Opposing))".to_owned(),
            target_at: Some([1000.0, 3200.0, 3000.0]),
            armour,
            structure: 166.0,
            rounds,
            engage_at_will: true,
            destroyed,
            killer,
            own_source: 0x020b,
        }
    }

    /// **The lance ledger names a shot, a hit and a Mech that killed
    /// itself**, which are the three things the Centurion report turns on:
    /// what it fired at and from how far below, what hurt it, and whose fire
    /// finished it.
    #[test]
    fn the_lance_ledger_names_a_shot_a_hit_and_its_own_fire() {
        let mut log = RunLog::default();
        assert_eq!(
            log.lance_events(1, &[lancemate(240, 264.0, false, None)], false)
                .len(),
            1
        );
        let fired = log.lance_events(2, &[lancemate(230, 264.0, false, None)], false);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert!(fired[0].contains("fires 10 rounds"), "{fired:?}");
        assert!(
            fired[0].contains("1000 units off and +3200 up"),
            "{fired:?}"
        );
        let hit = log.lance_events(3, &[lancemate(230, 250.0, false, None)], true);
        assert!(
            hit[0].contains("armour 264.0 -> 250.0") && hit[0].contains("splash"),
            "{hit:?}"
        );
        let died = log.lance_events(4, &[lancemate(230, 0.0, true, Some(Some(0x020b)))], false);
        assert!(died[0].contains("ITS OWN FIRE"), "{died:?}");
        assert!(
            log.lance_events(5, &[lancemate(230, 0.0, true, None)], false)
                .is_empty()
        );
    }

    /// **The mission ledger puts the flight's events on the timeline**: a
    /// record changing status, a nuke with the player's distance, an order
    /// to a lance point, and a collision that hurt the player.
    #[test]
    fn the_mission_ledger_names_records_nukes_orders_and_collisions() {
        let view = |status: &str, nukes: u64, command: &'static str| MissionView {
            records: vec![(5, vec![(0x400, status.to_owned())])],
            nukes_fired: nukes,
            sweeping: if nukes > 0 {
                vec![[78_000.0, 1_901.0, -19_300.0]]
            } else {
                Vec::new()
            },
            commands: vec![(2, command)],
            player: [48_000.0, 0.0, -19_300.0],
            heading: 90.0,
            collision: None,
        };
        let mut log = RunLog::default();
        assert_eq!(log.mission_events(1, &view("Active", 0, "No Cmd")).len(), 1);
        let lines = log.mission_events(2, &view("Succeeded", 1, "Disengage"));
        assert!(
            lines
                .iter()
                .any(|l| l.contains("group 5 record 0 (kind 0x400) Active -> Succeeded")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("SCRIPTED NUKE") && l.contains("30000 units off")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("lance point 2 ordered: Disengage")),
            "{lines:?}"
        );
        let mut hit = view("Succeeded", 1, "Disengage");
        hit.collision = Some((42.5, Some((5, 4, 900.0))));
        let lines = log.mission_events(3, &hit);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("COLLISION cost the player 42.5") && lines[0].contains("group 4")
        );
    }

    /// **The cockpit ledger says each thing once**: the gate with the blows
    /// it refused, every dip with its length, the pilot's fate once, an AI
    /// Mech's death once with who is credited, and nothing on a quiet step.
    #[test]
    fn the_cockpit_ledger_says_each_thing_once() {
        let mut log = RunLog::default();
        let closed = CockpitView {
            blows: 3,
            player_source: 7,
            ..CockpitView::default()
        };
        assert!(log.cockpit_events(1, &closed).is_empty());
        assert!(log.cockpit_events(2, &closed).is_empty());
        let open = CockpitView {
            damage_live: true,
            ..closed.clone()
        };
        let lines = log.cockpit_events(3, &open);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("damage gate opens") && lines[0].contains("(6 blows refused"));
        assert!(log.cockpit_events(4, &open).is_empty(), "a quiet step");

        let felt = CockpitView {
            landing: Some(4.5),
            breach_sounds: 2,
            jolts: vec![("landing", [0.0, 22.0, 0.0])],
            palette_dips: 2,
            fate: Some("dead"),
            ai_dead: vec![(3, Some(Some(7))), (4, Some(None))],
            kills: 1,
            ..open.clone()
        };
        let lines = log.cockpit_events(5, &felt);
        let has = |text: &str| lines.iter().filter(|l| l.contains(text)).count();
        assert_eq!(has("hard landing: 4.50 to each leg"), 1, "{lines:?}");
        assert_eq!(has("breach sound"), 2);
        assert_eq!(has("jolt: landing"), 1);
        assert_eq!(has("palette dip 1, 72 ticks"), 1);
        assert_eq!(has("palette dip 2, 145 ticks"), 1);
        assert_eq!(has("pilot recorded: dead"), 1);
        assert_eq!(has("AI 3 destroyed, credited to the player"), 1);
        assert_eq!(has("AI 4 destroyed, credited to nobody"), 1);

        let after = CockpitView {
            landing: None,
            breach_sounds: 0,
            jolts: Vec::new(),
            ..felt
        };
        assert!(
            log.cockpit_events(6, &after).is_empty(),
            "the dips, the fate and the deaths are said once"
        );
    }
}
