//! **The one module that reads the runtime and steps the session.**
//!
//! Every read of [`MissionRuntime`] the server makes, and every call that
//! steps the session or hands it an order, is here, so a change to the
//! simulation's pilots (`MissionRuntime::pilots`, the per-pilot laws still
//! to come) lands in this file alone. The rest of the server speaks in pilot slots
//! (`0..pilot_slots`), wire actor ids and wire types.
//!
//! **A pilot slot for each of the session's pilots** (`runtime.pilots`, the
//! match assembled with `net_game::assemble_pilots`), stepped together with
//! one input each (`Session::step_pilots`); a client past the slots watches
//! (the host's rule).
//!
//! What it reads, and what it approximates (ADR 0112, *The server and its
//! bots*):
//!
//! - **Actors**: each pilot's Mech and every AI actor with a world handle
//!   (Mechs, vehicles, emplacements, craft), by that handle, the id shots and
//!   locks already carry.
//! - **The world's scenery** (ADR 0142): the statics a hit destroyed
//!   ([`WorldView::destroyed_statics`]) and where each path task carries its
//!   moving scenery ([`WorldView::scenery_poses`]).
//! - **Public state**: position, a velocity measured over the last step,
//!   leg heading, the torso's articulation (yaw against the legs, pitch),
//!   flags (jets lit, shut down, fallen, destroyed) and two bits a section
//!   of visible damage. The `class` is the chassis's raw actor class (the
//!   launch's table of what to draw is a later layer's), and the gait
//!   **phase is 0**: the walk cycles are the client's presentation, and the
//!   simulation keeps none.
//! - **Relevance**: every actor within [`RELEVANCE_RANGE`] of the pilot's
//!   Mech (the slant limit the recovered sensor model's nearest-contact test
//!   uses), the nearest [`MAX_RELEVANT`] of them, plus the pilot's locked
//!   target. The runtime keeps no per-observer contact list to read; no
//!   occlusion, no radar option.
//! - **His Mech's damage**, exact, in his own status
//!   (`mercs_netclient::predict::damage_of`), which his prediction is told
//!   (ADR 0117).
//! - **Events**: each Mech's shots of the step ([`MechState::last_shots`],
//!   taken once per update of that Mech) as fire events aimed
//!   [`AIM_REACH`] along the shot's line, and the step's impacts
//!   (`MissionRuntime::step_impacts`), the impact's effect as its kind, and
//!   **what each pilot is told of his own Mech** (ADR 0117,
//!   `mercs_netclient::told`): his blows, a shot's jolt, a palette dip.

use mercs_maths::Maths;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use mercs_app::input::ActionState;
use mercs_net::audience::ServerActor;
use mercs_net::delta::{ActorId, ActorState};
use mercs_net::msg::{Cue, MatchEnd, OwnLock, OwnStatus, PilotEnding, TargetStatus, Tick};
use mercs_net::quant;
use mercs_session::flight_record::SimInput;
use mercs_session::{Session, Stepped};
use mercs_sim::mech::{MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::weapons::SlotPhase;

/// How far a pilot's picture reaches, in world units (centimetres): the
/// recovered sensor model's slant limit for the nearest contact,
/// `mercs_sim::sensors::PLAYER_CONTACT_SLANT_LIMIT`, 1,750 m.
pub const RELEVANCE_RANGE: f32 = 175_000.0;

/// What [`WorldView::weaken`] leaves of each section's internal structure:
/// a sliver any shot takes.
const WEAKENED_INTERNAL: f32 = 0.01;

/// **The match's score, read from the runtime** ([`WorldView::tally`]):
/// the kill matrix and kills lines (`mercs_sim::score`), every player's
/// group (pilots then bots), whether teams score, each pilot's wire id
/// (its shot source) and who killed each dead Mech
/// (`MissionRuntime::killed_by`, by wire ids).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tally {
    pub score: mercs_sim::score::Score,
    pub groups: Vec<u8>,
    pub team_game: bool,
    pub sources: Vec<ActorId>,
    pub killed_by: Vec<(ActorId, Option<ActorId>)>,
}

/// The most actors one snapshot names, the nearest first: what keeps a full
/// snapshot (26 bytes an actor) inside one datagram.
pub const MAX_RELEVANT: usize = 32;

/// How far along a shot's line its fire event's aim is put, in world units.
pub const AIM_REACH: f32 = 100_000.0;

/// The simulation's ticks a second.
pub const TICKS_PER_SECOND: f64 = 1_000_000.0 / mercs_app::SIMULATION_STEP_MICROSECONDS as f64;

/// Drawn states, [`ActorState::flags`].
pub const FLAG_JETS: u8 = 1;
pub const FLAG_SHUT_DOWN: u8 = 2;
pub const FLAG_FALLEN: u8 = 4;
pub const FLAG_DESTROYED: u8 = 8;
/// Its wreck has come apart (`MechState::scattered`): the client throws
/// what is left of the model where the server says it came apart.
pub const FLAG_SCATTERED: u8 = 16;
/// **Its world actor carries the power-down bit `0x0010`** (ADR 0132):
/// on an AI actor its state machine writes it (dormant in `shutdown` or
/// `dead`, cleared by the state's exit and the reactor's `RUNNING` arm),
/// and the radar's actor loop (`0x1004FF76`) drops an actor with it, so
/// the client's copy, which never steps the AI, takes it from here.
pub const FLAG_DORMANT: u8 = 32;

/// An event as the step made it, before the host numbers it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventBody {
    Fire {
        tick: Tick,
        shooter: ActorId,
        weapon: u8,
        aim: [u32; 3],
        /// A guided shot's seeker target ([`mercs_sim::mech::FiredShot::target`]).
        target: Option<u32>,
        /// The first of its weapon's cycle
        /// ([`mercs_sim::mech::FiredShot::first_of_cycle`]).
        first_of_cycle: bool,
    },
    Impact {
        tick: Tick,
        position: [u32; 3],
        kind: u8,
        target: Option<ActorId>,
        shooter: ActorId,
    },
    /// What pilot `pilot` (his wire slot) is told of his own Mech.
    Told { tick: Tick, pilot: usize, cue: Cue },
}

/// The world as the server sends it, at one tick.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub tick: Tick,
    /// Every actor: what anyone who sees it may draw, its pilot's private
    /// state for a pilot's Mech, and its target pane.
    pub actors: BTreeMap<ActorId, ServerActor>,
    /// Each actor's position unquantised, world units.
    pub raw: BTreeMap<ActorId, [f64; 3]>,
    /// Each pilot slot's Mech.
    pub pilots: Vec<Option<ActorId>>,
    /// Each pilot slot's locked target.
    pub locks: Vec<Option<ActorId>>,
}

/// The server's reader of one session.
#[derive(Debug, Default)]
pub struct WorldView {
    /// Each actor's position after the step before, for its velocity.
    previous: HashMap<ActorId, Vector3>,
    velocity: HashMap<ActorId, [f32; 3]>,
    /// The update count ([`MechState::ticks`]) whose shots were taken, so a
    /// Mech not updated in a step does not fire its last shots again.
    shots_taken: HashMap<ActorId, i32>,
    /// Ground relief tiles the steps built since [`Self::take_relief_tiles`]
    /// (`Stepped::relief_tiles_built`, the known cause of a long step).
    relief_tiles: u64,
    /// Impacts the steps met as their shooters saw them, since taken.
    rewound: u64,
    /// **What each pilot was told and what his Mech has lost**, counted
    /// for the console ([`Self::take_census`]): the instrument of ADR 0117.
    census: Vec<Census>,
    /// Each pilot's palette dips already told him.
    dips_told: Vec<u32>,
    /// **The statics destroyed so far**, the pieces a hit destroyed, in the
    /// order they fell ([`Self::destroyed_statics`]), and the count of
    /// removed pieces they were last read at.
    destroyed: Vec<u32>,
    fallen_statics: BTreeSet<u16>,
    removed_seen: usize,
    /// **Each path task's pose as last read**, and the tick it last moved
    /// ([`Self::scenery_poses`]).
    poses: Vec<(mercs_net::msg::SceneryPose, Tick)>,
    /// The next still path task [`Self::scenery_poses`] names again.
    pose_turn: usize,
    /// **The fires a self-test set** ([`Self::flame`]) since the last
    /// step: each sent with the step's impacts, as a flamer's shot's is.
    flamed: Vec<(ActorId, Vector3)>,
}

/// **A fire set on a Mech, as the server's pool holds it** (the truth a
/// test holds the fires to; ADR 0122, part three's third amendment): a
/// flamer's or an inferno's fire (effect 10) with the Mech it rides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireTruth {
    /// The Mech it is set on ([`mercs_sim::effects::Effect::anchor`]).
    pub on: ActorId,
    /// Where it is, and its pulse with it, world units.
    pub at: [f64; 3],
    /// Ticks left.
    pub left: i32,
    /// Which spawn it is ([`mercs_sim::effects::Effect::generation`]).
    pub spawn: u32,
}

/// The persistent fire's effect index, a flamer's and both infernos'.
const FIRE_EFFECT: usize = 10;

/// **How long a path task is named in every snapshot after it last moved**,
/// ticks (a second): a lost datagram's pose is sent again.
pub const POSE_LINGER_TICKS: Tick = 182;
/// The most moving path tasks one snapshot names; one still task besides
/// is named in turn ([`WorldView::scenery_poses`]).
pub const POSES_PER_SNAPSHOT: usize = 8;

/// One pilot's presentation and damage since the console last said them.
#[derive(Debug, Default, Clone)]
struct Census {
    /// Blows on him (`Pilot::hits`), and their damage.
    hits: u32,
    damage: f32,
    /// Jolts asked for him: by a projectile, a landing, a contact.
    jolts: [u32; 3],
    /// Palette dips taken (`Pilot::palette_dips`'s rise), and the count seen.
    dips: u32,
    dips_seen: u32,
    /// The sounds, computer lines and spoken lines asked for him, by
    /// resource, line and head.
    sounds: BTreeMap<i32, u32>,
    lines: BTreeMap<usize, u32>,
    spoken: BTreeMap<i32, u32>,
    /// Of those, the ones told him (protocol 13): sounds by resource, lines
    /// by line, announcements; and the most AI actors holding a lock on him
    /// at once.
    told_sounds: BTreeMap<i32, u32>,
    told_lines: BTreeMap<u16, u32>,
    told_spoken: u32,
    locked_on: usize,
    /// His Mech's losses as last said: what a change is held against.
    losses: String,
    /// Losses changed since the console last said them.
    losses_changed: Option<Tick>,
}

impl Census {
    fn quiet(&self) -> bool {
        self.hits == 0
            && self.jolts == [0; 3]
            && self.dips == 0
            && self.sounds.is_empty()
            && self.lines.is_empty()
            && self.spoken.is_empty()
            && self.locked_on == 0
    }
}

/// Every Mech-like actor the runtime holds, with its wire id: each pilot's
/// in slot order, then the AI's in order.
fn mechs(runtime: &MissionRuntime) -> Vec<(ActorId, &MechState)> {
    let mut out: Vec<(ActorId, &MechState)> = runtime
        .pilots
        .iter()
        .enumerate()
        .map(|(p, pilot)| (runtime.shot_source(p), &pilot.mech))
        .collect();
    for actor in &runtime.ai {
        if let Some(handle) = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
        {
            out.push((u32::from(handle.0), &actor.mech));
        }
    }
    out
}

fn pos(v: Vector3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

fn quantise_position(p: [f64; 3]) -> [u32; 3] {
    p.map(|c| quant::POSITION.quantise(c))
}

fn clamp_u16(v: f32) -> u16 {
    if v.is_finite() {
        v.round().clamp(0.0, f32::from(u16::MAX)) as u16
    } else {
        0
    }
}

fn fraction_u8(part: f32, whole: f32) -> u8 {
    if whole > 0.0 && part.is_finite() {
        ((part / whole).clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        0
    }
}

/// Two bits a section: 0 intact, 1 damaged, 2 destroyed.
fn visible_damage(m: &MechState) -> u16 {
    let mut bits = 0u16;
    for s in 0..SECTION_COUNT.min(8) {
        let now = m.sections[s];
        let whole = m.undamaged[s];
        let code = if m.destroyed_marks[s] || now.internal <= 0.0 {
            2
        } else if now.internal < whole.internal
            || now.front_armor < whole.front_armor
            || now.rear_armor < whole.rear_armor
        {
            1
        } else {
            0
        };
        bits |= code << (2 * s);
    }
    bits
}

fn flags(m: &MechState) -> u8 {
    let mut f = 0;
    if m.jets_firing {
        f |= FLAG_JETS;
    }
    if m.heat.shut_down || m.powered_down {
        f |= FLAG_SHUT_DOWN;
    }
    if m.fall.is_some() {
        f |= FLAG_FALLEN;
    }
    if m.destroyed {
        f |= FLAG_DESTROYED;
    }
    if m.scattered {
        f |= FLAG_SCATTERED;
    }
    f
}

/// [`FLAG_DORMANT`] when the actor `id` names has its power-down bit.
fn dormant(runtime: &MissionRuntime, id: ActorId) -> u8 {
    let flags = u16::try_from(id)
        .ok()
        .and_then(|h| runtime.world.flags(mercs_sim::ai::TargetHandle(h)));
    if flags.is_some_and(|f| {
        f.intersects(mercs_sim::sensors::ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED)
    }) {
        FLAG_DORMANT
    } else {
        0
    }
}

/// A pilot's own Mech's private state: what only its pilot is sent, its
/// movement state, his missile lock and his weapon groups among it.
fn own_status(
    m: &MechState,
    ending: PilotEnding,
    pilot: &mercs_sim::mission_runtime::Pilot,
    locked_on_by: Vec<ActorId>,
) -> OwnStatus {
    let lock = &pilot.missile_lock;
    OwnStatus {
        heat: clamp_u16(m.heat.current),
        ammo: m
            .ammunition
            .iter()
            .map(|b| clamp_u16(b.rounds as f32))
            .collect(),
        weapon_cycles: m
            .slots
            .iter()
            .map(|s| match s.phase {
                SlotPhase::Ready => 255,
                SlotPhase::Firing => 0,
                SlotPhase::Recycling => fraction_u8(
                    (m.ticks - s.recycle_started) as f32,
                    s.mount.class.recycle_ticks as f32,
                ),
            })
            .collect(),
        armour: m
            .sections
            .iter()
            .map(|s| clamp_u16(s.front_armor))
            .chain(m.sections.iter().map(|s| clamp_u16(s.rear_armor)))
            .collect(),
        internal: m.sections.iter().map(|s| clamp_u16(s.internal)).collect(),
        // The movement state at the snapshot's tick, exact, which the
        // pilot's prediction reconciles with (ADR 0112, *Prediction and
        // reconciliation*).
        motion: Some(mercs_netclient::predict::motion_of(m)),
        ending,
        // **His lock, the server's** (the owner's flight of `4f10b6c6`:
        // the client's copy holds no other actor to lock).
        lock: OwnLock {
            dwell_ticks: u16::try_from(lock.dwell_ticks.max(0)).unwrap_or(u16::MAX),
            acquiring: lock.acquiring,
            locked: lock.locked,
            in_cone: lock.in_cone,
        },
        // **His Mech's damage, exact** (ADR 0117), which his prediction is
        // told.
        damage: mercs_netclient::predict::damage_of(m),
        // **The AI actors whose missile lock is on him** (ADR 0117), what
        // his Enhanced HUD's LOCKED ON warning reads.
        locked_on_by,
        // **His weapon groups' modes** (protocol 30, item 32), which his
        // prediction reconciles with.
        groups: mercs_netclient::predict::groups_of(pilot),
    }
}

/// **The AI actors holding a missile lock on pilot `p`**
/// (`MissionRuntime::ai_locked_on`), by the ids the picture carries.
fn locked_on_by(runtime: &MissionRuntime, p: usize) -> Vec<ActorId> {
    runtime
        .ai_locked_on(p)
        .filter_map(|index| {
            runtime
                .actor_handles
                .get(runtime.ai[index].actor_index)
                .copied()
                .flatten()
        })
        .map(|handle| u32::from(handle.0))
        .take(mercs_net::msg::MAX_LOCKED_ON)
        .collect()
}

/// **Pilot `p`'s own ending** as his snapshot says it (ADR 0113 section 7):
/// single player's pilot, and every pilot until he falls, flies.
fn ending_of(runtime: &MissionRuntime, p: usize) -> PilotEnding {
    match runtime.pilot_end(p) {
        Some(end) if end.regeneration_offered() => PilotEnding::RegenerationOffered,
        Some(end) if end.watching() => PilotEnding::Watching,
        Some(end) if end.down().is_some() => PilotEnding::Down,
        _ => PilotEnding::Flying,
    }
}

/// The target pane's readout of a Mech: each section's armour and
/// structure as a fraction of its undamaged figure.
fn pane(id: ActorId, m: &MechState) -> TargetStatus {
    TargetStatus {
        target: id,
        armour: m
            .sections
            .iter()
            .zip(&m.undamaged)
            .map(|(s, u)| fraction_u8(s.front_armor + s.rear_armor, u.front_armor + u.rear_armor))
            .collect(),
        internal: m
            .sections
            .iter()
            .zip(&m.undamaged)
            .map(|(s, u)| fraction_u8(s.internal, u.internal))
            .collect(),
    }
}

/// **How many pilots the session's scene seats**: its Mech spawns that
/// resolve, the pilots' and the AI's Mechs together (`assemble_pilots`
/// seats the first N in spawn order; vehicles, emplacements and craft
/// seat nobody).
#[must_use]
pub fn seats(session: &Session) -> usize {
    let runtime = &session.runtime;
    runtime.pilots.len() + runtime.ai.iter().filter(|a| a.mech.is_mech()).count()
}

/// **The configuration each pilot slot flies** (`cat00std`, lower case),
/// in slot order, from the assembly's report (`actor_configurations`, by
/// each pilot's actor): what a hello's Mech is matched against
/// (`HostConfig::slot_mechs`, ADR 0141). Pilot 0's is the report's player
/// configuration: the match's launch puts `--mech`'s Mech in his place
/// (`launch::apply_launch`) and leaves his actor's authored entry as the
/// scene wrote it. A pilot whose actor names none has an empty entry.
#[must_use]
pub fn slot_mechs(
    session: &Session,
    report: &mercs_assets::mission_runtime::AssemblyReport,
) -> Vec<String> {
    session
        .runtime
        .pilots
        .iter()
        .enumerate()
        .map(|(p, pilot)| {
            let player = Some(&report.player_configuration).filter(|c| !c.trim().is_empty());
            let authored = pilot
                .actor_index
                .and_then(|i| report.actor_configurations.get(i));
            if p == 0 {
                player.or(authored)
            } else {
                authored
            }
            .map(|c| c.trim().to_ascii_lowercase())
            .unwrap_or_default()
        })
        .collect()
}

/// **How far round every Mech's start the ground relief is built before a
/// match opens** ([`warm_relief`]), world units: 2,500 m, the convergence's
/// aim ray (`UNOBSTRUCTED_AIM_DISTANCE`, 2,000 m, the longest ray that
/// builds tiles) from a Mech that has walked half a kilometre.
pub const RELIEF_WARM_RADIUS: f32 = 250_000.0;

/// The session's ground relief field, a handle sharing its cache of tiles,
/// when the relief is on: for a thread that builds tiles ahead of the
/// steps ([`warm_relief`], the host's relief-ahead thread).
#[must_use]
pub fn relief_field(session: &Session) -> Option<mercs_sim::relief::ReliefField> {
    let runtime = &session.runtime;
    runtime
        .support
        .relief()
        .filter(|_| runtime.relief_active())
        .cloned()
}

/// Every pilot's Mech's ground position, `[x, z]`, in slot order, then
/// every AI Mech's: where the rays that build relief start.
#[must_use]
pub fn mech_centres(session: &Session) -> Vec<[f32; 2]> {
    let runtime = &session.runtime;
    runtime
        .pilots
        .iter()
        .map(|p| p.mech.position)
        .chain(
            runtime
                .ai
                .iter()
                .filter(|a| a.mech.is_mech())
                .map(|a| a.mech.position),
        )
        .map(|p| [p.x, p.z])
        .collect()
}

/// Every relief tile whose centre lies within `radius` and a tile of one
/// of `centres` (`[x, z]`, world units).
#[must_use]
pub fn tiles_round(centres: &[[f32; 2]], radius: f32) -> BTreeSet<(i64, i64)> {
    use mercs_sim::relief::{TILE_SIZE, tile_of};
    let reach = f64::from(radius) + TILE_SIZE as f64;
    let span = (reach / TILE_SIZE as f64).ceil() as i64;
    let mut wanted = BTreeSet::new();
    for &[x, z] in centres {
        let (x, z) = (f64::from(x), f64::from(z));
        let (cx, cz) = tile_of(x, z);
        for tz in cz - span..=cz + span {
            for tx in cx - span..=cx + span {
                let dx = (tx as f64 + 0.5) * TILE_SIZE as f64 - x;
                let dz = (tz as f64 + 0.5) * TILE_SIZE as f64 - z;
                if dx.hypotenuse(dz) <= reach {
                    wanted.insert((tx, tz));
                }
            }
        }
    }
    wanted
}

/// What [`warm_relief`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReliefWarm {
    /// Tiles within the radius of a start.
    pub tiles: usize,
    /// Of them, built now (the rest were built already).
    pub built: usize,
    pub threads: usize,
    pub seconds: f64,
}

/// **The ground relief's tiles round every Mech's start, built before the
/// match opens** (a net game's warm-up; ADR 0112, *The long steps*): the
/// field's heights for every tile within `radius` of a pilot's or an AI
/// Mech's position, on `threads` threads. Building a tile on demand is what
/// made the host's long steps.
///
/// **It changes no answer.** A tile is a pure function of where it is
/// (`mercs_sim::relief::ReliefField::tile`), the field's cache only holds
/// it once built, and the scenery's targets, whose order is the order the
/// steps reach them, are still made by the steps
/// (`MissionRuntime::ensure_relief_tiles`), only from heights found built.
/// `relief_warm_up_changes_no_checkpoint` checks it. Nothing when the
/// relief is off.
#[must_use]
pub fn warm_relief(session: &Session, radius: f32, threads: usize) -> ReliefWarm {
    let Some(field) = relief_field(session) else {
        return ReliefWarm::default();
    };
    let started = std::time::Instant::now();
    let centres = mech_centres(session);
    let tiles: Vec<(i64, i64)> = tiles_round(&centres, radius).into_iter().collect();
    let field = &field;
    let threads = threads.clamp(1, 64);
    let chunk = tiles.len().div_ceil(threads).max(1);
    let built = std::thread::scope(|s| {
        let workers: Vec<_> = tiles
            .chunks(chunk)
            .map(|part| s.spawn(move || field.build_ahead(part.iter().copied(), &|| false)))
            .collect();
        workers.into_iter().map(|w| w.join().unwrap_or(0)).sum()
    });
    ReliefWarm {
        tiles: tiles.len(),
        built,
        threads,
        seconds: started.elapsed().as_secs_f64(),
    }
}

impl WorldView {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many pilots the session seats: a slot for each pilot the match
    /// was assembled with (`net_game::assemble_pilots`).
    #[must_use]
    pub fn pilot_slots(&self, session: &Session) -> usize {
        session.runtime.pilots.len()
    }

    /// The tick the next step starts from.
    #[must_use]
    pub fn tick(&self, session: &Session) -> Tick {
        session.runtime.tick.max(0) as Tick
    }

    /// **One tick**, each pilot slot's actions in slot order; the events it
    /// made. A slot past the inputs given is idle.
    pub fn step(&mut self, session: &mut Session, inputs: &[ActionState]) -> Vec<EventBody> {
        let stepped = session.step_pilots(inputs);
        self.after_step(session, &stepped)
    }

    /// An order for pilot `pilot` before the next step
    /// (`Session::apply_input_for`; the lance's commands refuse every pilot
    /// but the first). Whether it took. A viewer's input is the client's.
    pub fn order(&mut self, session: &mut Session, pilot: usize, input: SimInput) -> bool {
        if matches!(input, SimInput::Viewer(_)) {
            return false;
        }
        session.apply_input_for(pilot, input)
    }

    /// **The actor `id` names, killed** (a self-test's lever,
    /// `mercs-server --kill`; nothing in a match calls it): its centre
    /// torso, or with `head` its head, taken to nothing before the next
    /// step, as a blow that empties it would leave it; a head is taken again
    /// until the head arm's own draw kills (four draws in five restore it).
    /// Whether it is dead.
    pub fn kill(&self, session: &mut Session, id: ActorId, head: bool) -> bool {
        let runtime = &mut session.runtime;
        let pilot = (0..runtime.pilots.len()).find(|&p| runtime.shot_source(p) == id);
        let ai = runtime.ai.iter().position(|actor| {
            runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten()
                .is_some_and(|handle| u32::from(handle.0) == id)
        });
        let mech = match (pilot, ai) {
            (Some(p), _) => &mut runtime.pilots[p].mech,
            (None, Some(i)) => &mut runtime.ai[i].mech,
            (None, None) => return true,
        };
        if mech.destroyed {
            return true;
        }
        let section = if head {
            mercs_sim::damage::BodyLocation::Head
        } else {
            mercs_sim::damage::BodyLocation::CenterTorso
        } as usize;
        if !mech.destroyed_marks[section] {
            mech.sections[section].internal = 0.0;
            mech.sections[section].front_armor = 0.0;
            mech.sections[section].rear_armor = 0.0;
        }
        false
    }

    /// **The actor `id` names, weakened** (a self-test's lever,
    /// `mercs-server --weaken`; nothing in a match calls it): every
    /// section's armour taken off and its internal structure left a
    /// sliver, so the next shot from anyone kills it and the death is
    /// scored to the shooter (a [`Self::kill`] has no attacker and scores
    /// nothing). Whether the actor was found alive.
    pub fn weaken(&self, session: &mut Session, id: ActorId) -> bool {
        let runtime = &mut session.runtime;
        let pilot = (0..runtime.pilots.len()).find(|&p| runtime.shot_source(p) == id);
        let ai = runtime.ai.iter().position(|actor| {
            runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten()
                .is_some_and(|handle| u32::from(handle.0) == id)
        });
        let mech = match (pilot, ai) {
            (Some(p), _) => &mut runtime.pilots[p].mech,
            (None, Some(i)) => &mut runtime.ai[i].mech,
            (None, None) => return false,
        };
        if mech.destroyed {
            return false;
        }
        for (section, gone) in mech.sections.iter_mut().zip(mech.destroyed_marks) {
            if !gone {
                section.front_armor = 0.0;
                section.rear_armor = 0.0;
                section.internal = section.internal.min(WEAKENED_INTERNAL);
            }
        }
        true
    }

    /// **Pilot `p` marked silent, or heard again**
    /// (`MissionRuntime::set_pilot_silent`, the original's `0x800 | 0x4000`
    /// on a remote player not heard for 910 units): off the radar, passed
    /// through by the collisions, no target. Whether the bits were written.
    pub fn set_silent(&self, session: &mut Session, p: usize, silent: bool) -> bool {
        session.runtime.set_pilot_silent(p, silent)
    }

    /// **Seat a newcomer in pilot slot `p`** (ADR 0127,
    /// `MissionRuntime::seat_newcomer`): his Mech whole at the slot's start,
    /// nothing of the leaver's kept. Whether he was seated.
    pub fn seat_newcomer(&self, session: &mut Session, p: usize) -> bool {
        session.runtime.seat_newcomer(p)
    }

    /// Pilot `p`'s actor id (what [`Self::kill`] names).
    #[must_use]
    pub fn pilot_actor(&self, session: &Session, p: usize) -> ActorId {
        session.runtime.shot_source(p)
    }

    /// **Pilot `p`'s team** (ADR 0142): his group, which is his squad in a
    /// team game (squad A is 0) and his own in free for all; what the
    /// welcome and the roster carry.
    #[must_use]
    pub fn team_of(&self, session: &Session, p: usize) -> u8 {
        session.runtime.pilots.get(p).map_or(0, |pilot| pilot.group)
    }

    /// **A self-test's lever: squad `group`'s goal felled for it** (ADR
    /// 0142, `mercs-server --fell`): every static its star's mandatory
    /// objective of statics binds (on the team maps the other squad's base,
    /// on BAS3 the command post) destroyed as a hit destroys it
    /// (`MissionRuntime::destroy_static_for_review`), credited to nobody.
    /// Answers how many fell.
    pub fn fell_goal(&self, session: &mut Session, group: u8) -> usize {
        let runtime = &mut session.runtime;
        let Some(star) = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(group))
        else {
            return 0;
        };
        let Some(goal) = runtime.mission.spec.stars[star]
            .objectives
            .iter()
            .position(|o| {
                o.requirement == mercs_sim::mission::Requirement::Mandatory
                    && o.kind_mask & mercs_sim::mission::kind::ALL_TARGETS_PASS != 0
            })
        else {
            return 0;
        };
        let handles = runtime
            .bound
            .get(star)
            .and_then(|b| b.get(goal))
            .map(|b| b.handles().to_vec())
            .unwrap_or_default();
        let mut felled = 0;
        for handle in handles {
            let piece = runtime
                .scenery_statics
                .iter()
                .position(|link| link.is_some_and(|link| link.handle == handle));
            if piece.is_some_and(|piece| runtime.destroy_static_for_review(piece)) {
                felled += 1;
            }
        }
        felled
    }

    /// **The pilot whose success the match hears** (the original's `SU`,
    /// ADR 0142): once a squad's goals have succeeded in a team game, its
    /// first pilot by slot; `None` before, outside a team game, or for a
    /// squad of bots alone.
    #[must_use]
    pub fn succeeded_pilot(&self, session: &Session) -> Option<usize> {
        let team = session.runtime.winning_team()?;
        session
            .runtime
            .pilots
            .iter()
            .position(|pilot| pilot.group == team)
    }

    /// **Each squad's goals as they stand**, for the console: each group
    /// with a star, and its status.
    #[must_use]
    pub fn team_outcomes(&self, session: &Session) -> Vec<(u8, mercs_sim::mission::Status)> {
        session.runtime.team_outcomes()
    }

    /// **Each pilot's group** (`MissionRuntime::player_groups`): the squad
    /// in a team game, a group of their own in free for all.
    #[must_use]
    pub fn player_groups(&self, session: &Session) -> Vec<u8> {
        session.runtime.player_groups()
    }

    /// **Whether the match is a team game** (`MatchOptions::team_game`,
    /// the record's `+0xA`).
    #[must_use]
    pub fn team_game(&self, session: &Session) -> bool {
        session.runtime.match_options.team_game
    }

    /// **The match's end is latched** (the objectives or the host): the
    /// original's `[0x100A70B0]`, past which a leaver's Mech is left
    /// standing.
    #[must_use]
    pub fn ending_latched(&self, session: &Session) -> bool {
        session.runtime.mission_end.reason().is_some()
    }

    /// **The match's score as the simulation keeps it** ([`Tally`]), for the
    /// server's tally (`crate::score`).
    #[must_use]
    pub fn tally(&self, session: &Session) -> Tally {
        let runtime = &session.runtime;
        Tally {
            score: runtime.score,
            groups: runtime.player_groups(),
            team_game: runtime.match_options.team_game,
            // Every player's: the pilots', then the AI bots' (ADR 0269).
            sources: (0..runtime.pilots.len())
                .map(|p| runtime.shot_source(p))
                .chain(runtime.bots.iter().map(|b| runtime.ai_shot_source(b.ai)))
                .collect(),
            killed_by: runtime
                .killed_by
                .iter()
                .map(|(&victim, &by)| (ActorId::from(victim), by))
                .collect(),
        }
    }

    /// **The host ends the match** (`MissionRuntime::end_match`,
    /// `EndReason::Host`): the sequencer takes it at the next step and ends
    /// the match two seconds later ([`Self::ended`]).
    pub fn end_match(&mut self, session: &mut Session) {
        session.runtime.end_match();
    }

    /// Each pilot's own ending, in slot order.
    #[must_use]
    pub fn endings(&self, session: &Session) -> Vec<PilotEnding> {
        (0..session.runtime.pilots.len())
            .map(|p| ending_of(&session.runtime, p))
            .collect()
    }

    /// **Why the match is over**, once the sequencer has ended it; `None`
    /// while it runs (one pilot's death never ends it).
    #[must_use]
    pub fn ended(&self, session: &Session) -> Option<MatchEnd> {
        let end = &session.runtime.mission_end;
        if !end.ended() {
            return None;
        }
        Some(match end.reason() {
            Some(mercs_sim::mission_end::EndReason::Host) => MatchEnd::Host,
            // A team game's winner, the squad whose goals succeeded (D12).
            _ => session
                .runtime
                .winning_team()
                .map_or(MatchEnd::Objectives, MatchEnd::Won),
        })
    }

    /// **The statics a hit destroyed that are new since the last call**
    /// (ADR 0142, the gaps brief's item 14), in index order: each a removed
    /// scenery piece (`MissionRuntime::scenery_removed`) whose static took
    /// its last hit point (`damage_static` leaves it at 0 and marked
    /// destroyed; a registered child its parent's removal took keeps its
    /// hit points, and the client's copy takes it again with its parent).
    /// Every one so far is [`Self::all_destroyed`].
    pub fn destroyed_statics(&mut self, session: &Session) -> Vec<u32> {
        let runtime = &session.runtime;
        if runtime.scenery_removed.len() == self.removed_seen {
            return Vec::new();
        }
        self.removed_seen = runtime.scenery_removed.len();
        let mut fresh = Vec::new();
        for &index in &runtime.scenery_removed {
            let Some(Some(link)) = runtime.scenery_statics.get(index) else {
                continue;
            };
            let Some(object) = runtime.world.statics.get(i32::from(link.handle.slot())) else {
                continue;
            };
            let hit = object.hit_points == 0
                && object
                    .flags
                    .contains(mercs_sim::sensors::ContactFlags::DESTRUCTION_B);
            let Ok(index) = u32::try_from(index) else {
                continue;
            };
            // A static's first removed piece names it; its others fell with
            // it.
            if hit && self.fallen_statics.insert(link.handle.0) {
                fresh.push(index);
            }
        }
        self.destroyed.extend_from_slice(&fresh);
        fresh
    }

    /// Every static [`Self::destroyed_statics`] has named, in order: what a
    /// joining client is sent.
    #[must_use]
    pub fn all_destroyed(&self) -> &[u32] {
        &self.destroyed
    }

    /// **Where the moving scenery stands, for a snapshot** (ADR 0142): each
    /// path task that moved in the last [`POSE_LINGER_TICKS`], at most
    /// [`POSES_PER_SNAPSHOT`] (the most lately moved first), and one task
    /// that has not, in turn, so a client that missed one learns it again.
    /// Every task stands where the assembly left it until it first moves.
    pub fn scenery_poses(&mut self, session: &Session) -> Vec<mercs_net::msg::SceneryPose> {
        let runtime = &session.runtime;
        let tick = self.tick(session);
        let tasks = runtime.path_tasks.len().min(usize::from(u16::MAX));
        for (i, task) in runtime.path_tasks.iter().take(tasks).enumerate() {
            let pose = mercs_net::msg::SceneryPose {
                task: i as u16,
                rows: task.carried.rows.map(|row| row.map(|v| v as f32)),
                unposed: task.unposed,
            };
            match self.poses.get_mut(i) {
                Some((last, moved)) => {
                    if *last != pose {
                        *last = pose;
                        *moved = tick;
                    }
                }
                None => self.poses.push((
                    pose,
                    if task.carried == mercs_sim::path_motion::Rigid::IDENTITY {
                        0
                    } else {
                        tick
                    },
                )),
            }
        }
        let mut moving: Vec<(Tick, usize)> = self
            .poses
            .iter()
            .enumerate()
            .filter(|(_, (_, moved))| {
                *moved > 0 && tick.saturating_sub(*moved) <= POSE_LINGER_TICKS
            })
            .map(|(i, (_, moved))| (*moved, i))
            .collect();
        moving.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        moving.truncate(POSES_PER_SNAPSHOT);
        let mut out: Vec<_> = moving.iter().map(|&(_, i)| self.poses[i].0).collect();
        // One that has moved once and stands still now, in turn.
        let still: Vec<usize> = (0..self.poses.len())
            .filter(|&i| self.poses[i].1 > 0 && moving.iter().all(|&(_, m)| m != i))
            .collect();
        if !still.is_empty() {
            let i = still[self.pose_turn % still.len()];
            self.pose_turn = self.pose_turn.wrapping_add(1);
            out.push(self.poses[i].0);
        }
        out
    }

    /// **Shots met on an actor as their shooter saw it** since the last
    /// call (lag compensation, ADR 0135).
    pub fn take_rewound(&mut self) -> u64 {
        std::mem::take(&mut self.rewound)
    }

    /// The relief tiles built since the last call.
    pub fn take_relief_tiles(&mut self) -> u64 {
        std::mem::take(&mut self.relief_tiles)
    }

    /// The step's events, and each actor's velocity over it.
    fn after_step(&mut self, session: &Session, stepped: &Stepped) -> Vec<EventBody> {
        self.relief_tiles += stepped.relief_tiles_built as u64;
        self.rewound += stepped.report.rewound_impacts;
        let runtime = &session.runtime;
        let tick = stepped.tick.max(0) as Tick;
        let mut events = Vec::new();
        let mut seen = HashMap::new();
        for (id, m) in mechs(runtime) {
            let now = m.position;
            if let Some(before) = self.previous.get(&id) {
                let r = TICKS_PER_SECOND as f32;
                self.velocity.insert(
                    id,
                    [
                        (now.x - before.x) * r,
                        (now.y - before.y) * r,
                        (now.z - before.z) * r,
                    ],
                );
            }
            seen.insert(id, now);
            if !m.last_shots.is_empty() && self.shots_taken.get(&id) != Some(&m.ticks) {
                self.shots_taken.insert(id, m.ticks);
                for shot in &m.last_shots {
                    let aim = Vector3 {
                        x: shot.origin.x + shot.direction.x * AIM_REACH,
                        y: shot.origin.y + shot.direction.y * AIM_REACH,
                        z: shot.origin.z + shot.direction.z * AIM_REACH,
                    };
                    events.push(EventBody::Fire {
                        tick,
                        shooter: id,
                        weapon: u8::try_from(shot.slot).unwrap_or(u8::MAX),
                        aim: quantise_position(pos(aim)),
                        target: shot.target,
                        first_of_cycle: shot.first_of_cycle,
                    });
                }
            }
        }
        self.velocity.retain(|id, _| seen.contains_key(id));
        self.previous = seen;
        for impact in &runtime.step_impacts {
            let target = self
                .previous
                .contains_key(&impact.target)
                .then_some(impact.target);
            events.push(EventBody::Impact {
                tick,
                position: quantise_position(pos(impact.position)),
                kind: u8::try_from(impact.impact_effect).unwrap_or(u8::MAX),
                target,
                shooter: impact.source,
            });
        }
        // A self-test's fires (`Self::flame`), as a flamer's impacts,
        // credited to nobody.
        for (id, at) in std::mem::take(&mut self.flamed) {
            events.push(EventBody::Impact {
                tick,
                position: quantise_position(pos(at)),
                kind: FIRE_EFFECT as u8,
                target: Some(id),
                shooter: ActorId::MAX,
            });
        }
        // **What each pilot is told of his own Mech** (ADR 0117).
        self.dips_told.resize(runtime.pilots.len(), 0);
        for p in 0..runtime.pilots.len() {
            for cue in mercs_netclient::told::cues_of(runtime, p, &mut self.dips_told[p]) {
                self.census
                    .resize_with(runtime.pilots.len(), Census::default);
                let c = &mut self.census[p];
                match cue {
                    Cue::Sound { resource, .. } => *c.told_sounds.entry(resource).or_default() += 1,
                    Cue::Line { line, .. } => *c.told_lines.entry(line).or_default() += 1,
                    Cue::Spoken { .. } => c.told_spoken += 1,
                    _ => {}
                }
                events.push(EventBody::Told {
                    tick,
                    pilot: p,
                    cue,
                });
            }
        }
        self.count(runtime, tick);
        events
    }

    /// Each pilot's step, counted ([`Census`]).
    fn count(&mut self, runtime: &MissionRuntime, tick: Tick) {
        use mercs_sim::mission_runtime::JoltCause;
        self.census
            .resize_with(runtime.pilots.len(), Census::default);
        for (p, pilot) in runtime.pilots.iter().enumerate() {
            let c = &mut self.census[p];
            c.hits += pilot.hits.len() as u32;
            c.damage += pilot.hits.iter().map(|h| h.damage).sum::<f32>();
            for jolt in &pilot.jolts {
                c.jolts[match jolt.cause {
                    JoltCause::Projectile => 0,
                    JoltCause::Landing => 1,
                    JoltCause::Collision => 2,
                }] += 1;
            }
            c.dips += pilot.palette_dips.saturating_sub(c.dips_seen);
            c.dips_seen = pilot.palette_dips;
            for s in runtime.sounds_of(p) {
                *c.sounds.entry(s.resource).or_default() += 1;
            }
            for m in runtime.messages_of(p) {
                *c.lines.entry(m.line).or_default() += 1;
            }
            for s in runtime.spoken_of(p) {
                *c.spoken.entry(s.head).or_default() += 1;
            }
            c.locked_on = c.locked_on.max(runtime.ai_locked_on(p).count());
            let now = mercs_netclient::predict::losses(&pilot.mech);
            if now != c.losses {
                c.losses = now;
                c.losses_changed = Some(tick);
            }
        }
    }

    /// **What each pilot was told and lost since the last call**, a line
    /// each for the console (nothing for a quiet pilot): the instrument of
    /// ADR 0117.
    pub fn take_census(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for (p, c) in self.census.iter_mut().enumerate() {
            if let Some(tick) = c.losses_changed.take() {
                out.push(format!("pilot {p}'s Mech at tick {tick}: {}", c.losses));
            }
            if !c.quiet() {
                out.push(format!(
                    "told pilot {p}: hits {} ({:.1} damage), jolts projectile {} landing {} contact {}, dips {}, sounds {:?}, lines {:?}, spoken {:?}; told sounds {:?} lines {:?} spoken {}; locked on by {} at most",
                    c.hits,
                    c.damage,
                    c.jolts[0],
                    c.jolts[1],
                    c.jolts[2],
                    c.dips,
                    c.sounds,
                    c.lines,
                    c.spoken,
                    c.told_sounds,
                    c.told_lines,
                    c.told_spoken,
                    c.locked_on
                ));
            }
            let (losses, seen) = (std::mem::take(&mut c.losses), c.dips_seen);
            *c = Census {
                losses,
                dips_seen: seen,
                ..Census::default()
            };
        }
        out
    }

    /// **Whom the scene's AI holds as its targets**, a line for the console
    /// (ADR 0120's instrument; nothing on a map with no AI): of the live AI
    /// actors that are not bots, how many name each pilot's Mech in their
    /// working or persistent target, how many another actor, how many none
    /// (0) or something else (a marker, a static), and how far each pilot
    /// stands from the nearest of them.
    #[must_use]
    pub fn ai_targets(&self, session: &Session) -> Option<String> {
        let runtime = &session.runtime;
        let bots: BTreeSet<usize> = runtime.bots.iter().map(|b| b.ai).collect();
        let live: Vec<usize> = (0..runtime.ai.len())
            .filter(|i| !bots.contains(i) && !runtime.ai[*i].mech.destroyed)
            .collect();
        if live.is_empty() {
            return None;
        }
        let sources: Vec<u32> = (0..runtime.pilots.len())
            .map(|p| runtime.shot_source(p))
            .collect();
        let others: BTreeSet<u32> = mechs(runtime).into_iter().map(|(id, _)| id).collect();
        let mut held = vec![0usize; sources.len()];
        let (mut other, mut none, mut elsewhere) = (0, 0, 0);
        for &i in &live {
            let t = runtime.ai[i].rules.targets;
            let named: BTreeSet<u32> = [t.working, t.persistent]
                .into_iter()
                .filter(|&h| h != 0)
                .map(u32::from)
                .collect();
            if named.is_empty() {
                none += 1;
                continue;
            }
            let mut pilot = false;
            for (p, source) in sources.iter().enumerate() {
                if named.contains(source) {
                    held[p] += 1;
                    pilot = true;
                }
            }
            if !pilot {
                if named.iter().any(|h| others.contains(h)) {
                    other += 1;
                } else {
                    elsewhere += 1;
                }
            }
        }
        let nearest: Vec<String> = runtime
            .pilots
            .iter()
            .map(|pilot| {
                let at = pilot.mech.position;
                let metres = live
                    .iter()
                    .map(|&i| {
                        let m = runtime.ai[i].mech.position;
                        (m.x - at.x).hypotenuse(m.z - at.z) / 100.0
                    })
                    .fold(f32::INFINITY, f32::min);
                format!("{metres:.0} m")
            })
            .collect();
        Some(format!(
            "AI targets: {} live AI actors; held by pilot {held:?}, another actor {other}, none {none}, elsewhere {elsewhere}; each pilot's nearest AI {nearest:?}",
            live.len()
        ))
    }

    /// **Each AI bot as it stands**, a line for the console (ADR 0269; none
    /// in a match with no bot): each bot's wire id, its Mech whole or down,
    /// the AI state and the actor it works (its wire id, 0 none), and its
    /// kills line.
    #[must_use]
    pub fn bots_line(&self, session: &Session) -> Option<String> {
        let runtime = &session.runtime;
        if runtime.bots.is_empty() {
            return None;
        }
        let pilots = runtime.pilots.len();
        let each: Vec<String> = runtime
            .bots
            .iter()
            .enumerate()
            .map(|(b, bot)| {
                let actor = &runtime.ai[bot.ai];
                format!(
                    "{} actor {} {} state {} on {} kills {}",
                    crate::bot_name(b),
                    runtime.ai_shot_source(bot.ai),
                    if actor.mech.destroyed {
                        "down"
                    } else {
                        "whole"
                    },
                    actor.rules.state,
                    actor.rules.targets.working,
                    runtime
                        .score
                        .kills_line
                        .get(pilots + b)
                        .copied()
                        .unwrap_or(0)
                )
            })
            .collect();
        Some(format!("bots: {}", each.join("; ")))
    }

    /// **A blow on pilot `id`'s Mech** (a self-test's lever,
    /// `mercs-server --strike`; nothing in a match calls it): enough on the
    /// front of `section` (0 head .. 7 right leg) to empty it (or its
    /// armour and `past` more, into its structure), through the
    /// damage dispatcher as a shot's goes (`MissionRuntime::strike_player`:
    /// the blow, the breach and its sound, the dip's request, the
    /// criticals, the section settled), nobody credited. Whether it landed
    /// (a pilot's Mech standing, its damage live).
    pub fn strike(
        &self,
        session: &mut Session,
        id: ActorId,
        section: usize,
        past: Option<f32>,
    ) -> bool {
        use mercs_sim::damage::BodyLocation as L;
        let runtime = &mut session.runtime;
        let Some(p) = (0..runtime.pilots.len()).find(|&p| runtime.shot_source(p) == id) else {
            return false;
        };
        let mech = &runtime.pilots[p].mech;
        if mech.destroyed || section >= SECTION_COUNT {
            return false;
        }
        let location = [
            L::Head,
            L::LeftTorso,
            L::CenterTorso,
            L::RightTorso,
            L::LeftArm,
            L::RightArm,
            L::LeftLeg,
            L::RightLeg,
        ][section];
        let s = mech.sections[section];
        let amount = s.front_armor.max(0.0) + past.unwrap_or(s.internal.max(0.0) + 1.0);
        runtime.strike_player(p, location, amount)
    }

    /// **A flamer's fire set on actor `id`'s Mech** (a self-test's lever,
    /// `HostConfig::flames`; nothing in a match calls it): effect 10 spawned
    /// on it as a flamer's shot that struck it spawns one
    /// (`EffectPool::spawn_on`, set on the Mech, so it rides it), 3 m in
    /// front of its feet at 3 m up, credited to nobody, and sent with the
    /// next step's impacts so a client presents it as a shot's. Whether a
    /// fire was set (a Mech standing, a fire slot free).
    pub fn flame(&mut self, session: &mut Session, id: ActorId) -> bool {
        use mercs_sim::effects::SpawnOutcome;
        let runtime = &mut session.runtime;
        let Some((position, heading)) = mechs(runtime)
            .into_iter()
            .find(|(m, mech)| *m == id && !mech.destroyed)
            .map(|(_, mech)| (mech.position, mech.heading_degrees))
        else {
            return false;
        };
        let local = Vector3 {
            x: 0.0,
            y: 300.0,
            z: 300.0,
        };
        let at = mercs_sim::effects::out_of_body(local, position, heading);
        let outcome = runtime
            .effects
            .spawn_on(FIRE_EFFECT as i32, at, None, Some(id));
        let SpawnOutcome::Created(slot) = outcome else {
            return false;
        };
        runtime.effects.set_struck_place(slot, local);
        self.flamed.push((id, at));
        true
    }

    /// **Every fire set on a Mech**, as the server's pool holds it now
    /// ([`FireTruth`]).
    #[must_use]
    pub fn fires(&self, session: &Session) -> Vec<FireTruth> {
        session
            .runtime
            .effects
            .live()
            .filter(|e| e.index == FIRE_EFFECT)
            .filter_map(|e| {
                Some(FireTruth {
                    on: e.anchor?,
                    at: pos(e.position),
                    left: e.remaining_ticks,
                    spawn: e.generation,
                })
            })
            .collect()
    }

    /// **The heat each pilot's blows carried this step** (`Pilot::hits`),
    /// in slot order: a fire's pulse's among them where the rules deliver
    /// it (`mercs_sim::splash_heat`).
    #[must_use]
    pub fn heat_taken(&self, session: &Session) -> Vec<f32> {
        session
            .runtime
            .pilots
            .iter()
            .map(|pilot| pilot.hits.iter().map(|hit| hit.heat).sum())
            .collect()
    }

    /// Every actor's position unquantised, world units: the truth the
    /// tests hold a client's picture to.
    #[must_use]
    pub fn positions(&self, session: &Session) -> BTreeMap<ActorId, [f64; 3]> {
        mechs(&session.runtime)
            .into_iter()
            .map(|(id, m)| (id, pos(m.position)))
            .collect()
    }

    /// **The world as the server sends it**: every actor's public state,
    /// each pilot's private state on their own Mech, every Mech's pane, and
    /// each pilot's Mech and lock.
    #[must_use]
    pub fn picture(&self, session: &Session) -> Picture {
        let runtime = &session.runtime;
        let mut picture = Picture {
            tick: self.tick(session),
            ..Picture::default()
        };
        let pilot_mechs: Vec<ActorId> = (0..runtime.pilots.len())
            .map(|p| runtime.shot_source(p))
            .collect();
        for (id, m) in mechs(runtime) {
            let raw = pos(m.position);
            let velocity = self.velocity.get(&id).copied().unwrap_or_default();
            let torso = m.torso_articulation();
            let public = ActorState {
                class: u16::try_from(m.spec.actor_class).unwrap_or(u16::MAX),
                position: quantise_position(raw),
                velocity: velocity.map(|v| quant::VELOCITY.quantise(f64::from(v)) as u16),
                heading: quant::HEADING.quantise(f64::from(m.heading_degrees).to_radians()) as u16,
                torso_yaw: quant::TORSO_ANGLE.quantise(f64::from(torso.yaw).to_radians()) as u16,
                torso_pitch: quant::TORSO_ANGLE.quantise(f64::from(torso.pitch).to_radians())
                    as u16,
                phase: 0,
                flags: flags(m) | dormant(runtime, id),
                visible_damage: visible_damage(m),
            };
            picture.actors.insert(
                id,
                ServerActor {
                    public,
                    private: pilot_mechs.iter().position(|own| *own == id).map(|p| {
                        own_status(
                            m,
                            ending_of(runtime, p),
                            &runtime.pilots[p],
                            locked_on_by(runtime, p),
                        )
                    }),
                    pane: Some(pane(id, m)),
                },
            );
            picture.raw.insert(id, raw);
        }
        picture.pilots = pilot_mechs.into_iter().map(Some).collect();
        picture.locks = runtime
            .pilots
            .iter()
            .map(|pilot| pilot.lock.map(|h| u32::from(h.0)))
            .collect();
        picture
    }
}

impl Picture {
    /// **What pilot `pilot` is entitled to see**: the actors within
    /// [`RELEVANCE_RANGE`] of their Mech, the nearest [`MAX_RELEVANT`], and
    /// their locked target. Their own Mech is added by the audience.
    #[must_use]
    pub fn relevant_to(&self, pilot: usize) -> BTreeSet<ActorId> {
        let Some(Some(own)) = self.pilots.get(pilot).copied() else {
            return BTreeSet::new();
        };
        let Some(centre) = self.raw.get(&own).copied() else {
            return BTreeSet::new();
        };
        let range = f64::from(RELEVANCE_RANGE);
        let mut near: Vec<(f64, ActorId)> = self
            .raw
            .iter()
            .filter(|(id, _)| **id != own)
            .map(|(id, p)| {
                let d = (0..3).map(|k| (p[k] - centre[k]).squared()).sum::<f64>();
                (d.sqrt(), *id)
            })
            .filter(|(d, _)| *d <= range)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut set: BTreeSet<ActorId> = near
            .into_iter()
            .take(MAX_RELEVANT)
            .map(|(_, id)| id)
            .collect();
        if let Some(Some(lock)) = self.locks.get(pilot).copied()
            && self.actors.contains_key(&lock)
        {
            set.insert(lock);
        }
        set.insert(own);
        set
    }
}
