//! **The prediction of a pilot's own Mech, and its reconciliation with the
//! server** (ADR 0112, *Prediction and reconciliation*).
//!
//! The client steps its own Mech ahead of the server with **the
//! simulation's own step**: a [`Session`] the client assembled from the
//! match's settings, as the server did, with every AI actor taken out and
//! every other pilot's Mech taken out of the collision table, so what it
//! steps is the pilot's Mech alone against the map's static world (the
//! support, the world's collision, the relief), which the client has. It
//! never holds another actor's state: that is the server's, and the client
//! is not entitled to it.
//!
//! Each snapshot carries the server's exact movement state for the pilot's
//! Mech at the snapshot's tick ([`OwnMotion`]). [`Predictor::reconcile`]
//! compares it, bit for bit, with what the prediction had at that tick:
//! **equal, nothing is done**; different, the Mech is put back to the
//! server's state at that tick and every input since is stepped again (a
//! correction). What is drawn ([`Predictor::drawn`]) takes a small
//! correction at once and eases a larger one out over a few frames.
//!
//! Not predicted, the server's: heat as shown, weapon cycles, locks, other
//! actors. The movement state carries the heat and the damage's impairment
//! because they gate the drive.
//!
//! **The damage is told** (ADR 0117): each snapshot carries his Mech's
//! damage exactly ([`OwnDamage`]: its sections, the sections destroyed, the
//! weapons destroyed, the critical assignments left, the jump jets, the
//! rounds in each bin), and [`Predictor::reconcile`] compares it with the
//! prediction's at that tick as it compares the movement state: different,
//! a correction from the server's, so a lost arm's weapons no longer fire
//! in the prediction, an emptied bin feeds nothing, and the heat they
//! would have made is not made.
//!
//! **The lock is told** ([`Predictor::tell_lock`]): the sandbox holds no
//! other actor to earn one on, so its pilot's missile lock and held target
//! are the server's, which its steps keep as told; its lock tones and its
//! firing path (a guided weapon latching the lock's target) read them as
//! single player's read his. **And where the held target stands**
//! ([`Predictor::tell_target_at`]), its public pose as the client draws
//! it, so a guided shot of his steers at it and strikes it there.
//!
//! **The other pilots' Mechs stand in it when near** (ADR 0136): each
//! snapshot tells it where every other pilot's Mech stands, moves and faces
//! ([`Predictor::tell_others`]), and each step of the sandbox stands those
//! within reach of his Mech there, carried on by their velocity from the
//! snapshot's tick, back in its collision table: walking into one, or being
//! pushed by one, is then stepped as the server steps it, instead of
//! walking through it and being snapped back a round trip later. They are
//! stood afresh from the sandbox's own build of them each step, so nothing
//! the sandbox does to them lasts; a destroyed one stands nowhere (the
//! server's mover scatters a wreck and goes on), nor one whose pilot the
//! server no longer hears ([`Predictor::tell_silent`]: its sweeps pass
//! through a silent pilot's Mech).
//!
//! What a correction can come from, each its own cause: the server stepped
//! a tick with the pilot's last input repeated (late or lost); something
//! the client does not simulate touched the Mech (another Mech's
//! collision, a hit's heat or damage, a knockdown).
//!
//! **The weapon groups are told** (protocol 30, item 32): each snapshot
//! carries the pilot's groups' fire modes and the whole Mech's toggle
//! ([`OwnGroups`]). The sandbox steps a press of `\` at once from the same
//! input, under the same rule, as the server does;
//! [`Predictor::tell_groups`] gives it the server's, and a difference at the
//! tick is a correction from them, so a press the server did not take (an
//! input lost) is put right a round trip later.
//!
//! **Orders in a correction** (the `net3` lane): a correction puts back the
//! pilot as he stood before the server's tick (his Mech, and everything
//! the pilot's own state holds: the autopilot, the power and eject
//! requests, the throttle latch, the lock), the server's movement state
//! over his Mech, and replays every tick since **with its orders and its
//! actions**, so an order given in the replayed window takes effect once,
//! as it did on the server: a toggle neither flips back (a power toggle
//! whose effect is in the Mech, undone by the rewind and not given again)
//! nor twice (an autopilot toggle whose effect is in the pilot, kept
//! through the rewind and given again).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_net::damage::OwnDamage;
use mercs_net::motion::{MotionFall, MotionMasc, MotionRamp, OwnMotion};
use mercs_net::msg::{MAX_SHARED_SLOTS, OwnGroups, SharedGroups, Tick};
use mercs_session::Session;
use mercs_session::flight_record::SimInput;
use mercs_sim::ai::TargetHandle;
use mercs_sim::animation::{GaitCycle, GaitPhase};
use mercs_sim::masc::MascState;
use mercs_sim::mech::{Fall, MechState};
use mercs_sim::mission_runtime::Pilot;
use mercs_sim::movement::{ClassicRamp, Vector3};
use mercs_sim::target_lock::TargetLock;

use crate::relief_ahead::ReliefAhead;

// ---------------------------------------------------------------- mapping

fn ramp_of(r: &ClassicRamp) -> MotionRamp {
    MotionRamp {
        last_tick: r.last_tick,
        target: r.target,
        current: r.current,
    }
}

fn set_ramp(r: &mut ClassicRamp, m: &MotionRamp) {
    r.last_tick = m.last_tick;
    r.target = m.target;
    r.current = m.current;
}

fn v3(v: Vector3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

fn vector(a: [f32; 3]) -> Vector3 {
    Vector3 {
        x: a[0],
        y: a[1],
        z: a[2],
    }
}

/// **A Mech's movement state, as the wire carries it**: every field of
/// [`MechState`] its movement step reads and writes. The server sends it
/// for each pilot's own Mech; the predictor compares its own with it.
#[must_use]
pub fn motion_of(m: &MechState) -> OwnMotion {
    let flag = |on: bool, bit: u16| if on { bit } else { 0 };
    OwnMotion {
        ticks: m.ticks,
        position: v3(m.position),
        integrated: v3(m.integrated_position),
        velocity: [
            m.motion_x.velocity,
            m.motion_y.velocity,
            m.motion_z.velocity,
        ],
        heading: m.heading_degrees,
        previous_heading: m.previous_heading_degrees,
        pitch: m.pitch_degrees,
        ramps: [
            ramp_of(&m.throttle_ramp),
            ramp_of(&m.yaw_ramp),
            ramp_of(&m.torso_pan_ramp),
            ramp_of(&m.torso_tilt_ramp),
        ],
        throttle_band: m.throttle_band,
        movement_mode: m.movement_mode,
        fall: m.fall.map(|f| MotionFall {
            angle: f.angle,
            rate: f.rate,
            down: f.down,
        }),
        jump_fuel: m.jump_fuel,
        jump_fuel_before: m.jump_fuel_before,
        jump_recovery_remainder: m.jump_recovery_remainder,
        jump_acceleration: m.jump_acceleration,
        power_state: m.power.state,
        power_timer: m.power.timer_tick,
        heat: m.heat.current,
        heat_input: m.heat.input,
        heat_dissipation: m.heat.dissipation_per_tick,
        overheat_since: m.heat.overheat_since,
        shutdown_since: m.heat.shutdown_since,
        impairment: m.impairment,
        landing_impact: m.landing_impact,
        flags: flag(m.reverse_direction, OwnMotion::FLAG_REVERSE)
            | flag(m.supported, OwnMotion::FLAG_SUPPORTED)
            | flag(m.off_edge, OwnMotion::FLAG_OFF_EDGE)
            | flag(m.feet_to_torso_active, OwnMotion::FLAG_FEET_TO_TORSO)
            | flag(m.spawn_landing_grace, OwnMotion::FLAG_SPAWN_LANDING_GRACE)
            | flag(m.crash_pending, OwnMotion::FLAG_CRASH_PENDING)
            | flag(m.jets_firing, OwnMotion::FLAG_JETS_FIRING)
            | flag(m.heat.shut_down, OwnMotion::FLAG_SHUT_DOWN)
            | flag(
                m.heat.shutdown_inhibited,
                OwnMotion::FLAG_SHUTDOWN_INHIBITED,
            )
            | flag(m.powered_down, OwnMotion::FLAG_POWERED_DOWN)
            | flag(m.destroyed, OwnMotion::FLAG_DESTROYED)
            | flag(m.scattered, OwnMotion::FLAG_SCATTERED)
            | flag(m.scatter_pending, OwnMotion::FLAG_SCATTER_PENDING)
            | flag(m.wreck_falls, OwnMotion::FLAG_WRECK_FALLS),
        // The sideways drive's command (item 30, `RULE` 143).
        strafe: m.strafe_command,
        masc: m.masc.map(|masc| masc_of(masc, m.gait_cycle.as_ref())),
    }
}

/// A pilot's MASC with his walk cycle's phase, which its push follows under
/// `RULE` 147's rule, or with its gauge under 148's, which reads no stride; a
/// chassis with no cycle stands at none.
fn masc_of(masc: MascState, cycle: Option<&GaitCycle>) -> MotionMasc {
    let phase = cycle.filter(|_| masc.tier.is_none()).map(GaitCycle::phase);
    MotionMasc {
        engaged: masc.engaged,
        requested: masc.requested,
        key: phase.map_or(-1, |p| p.key),
        ticks_left: phase.map_or(0, |p| p.ticks_left),
        active: phase.is_some_and(|p| p.active),
        gait: phase.map_or(-1, |p| i32::from(p.current)),
        requested_gait: phase.map_or(-1, |p| i32::from(p.requested)),
        rate: phase.map_or(0, |p| p.rate),
        key_ticks: phase.map_or(0, |p| p.key_ticks),
        charge: masc.charge,
        held_off: masc.held_off,
    }
}

/// [`masc_of`]'s inverse, over the Mech's own MASC and cycle.
fn apply_masc(m: &mut MechState, told: Option<MotionMasc>) {
    let Some(told) = told else {
        m.masc = None;
        return;
    };
    let masc = m.masc.get_or_insert_default();
    masc.engaged = told.engaged;
    masc.requested = told.requested;
    masc.charge = told.charge;
    masc.held_off = told.held_off;
    if masc.tier.is_some() {
        return;
    }
    let gait = |gait: i32| i8::try_from(gait).unwrap_or(-1);
    if let Some(cycle) = m.gait_cycle.as_mut() {
        cycle.set_phase(GaitPhase {
            key: told.key,
            ticks_left: told.ticks_left,
            active: told.active,
            current: gait(told.gait),
            requested: gait(told.requested_gait),
            rate: told.rate,
            key_ticks: told.key_ticks,
        });
    }
}

/// **Put a Mech's movement state to `o`**, field for field
/// ([`motion_of`]'s inverse): `motion_of(m)` equals `o` afterwards.
pub fn apply_motion(m: &mut MechState, o: &OwnMotion) {
    let on = |bit: u16| o.flags & bit != 0;
    m.ticks = o.ticks;
    m.position = vector(o.position);
    m.integrated_position = vector(o.integrated);
    m.motion_x.velocity = o.velocity[0];
    m.motion_y.velocity = o.velocity[1];
    m.motion_z.velocity = o.velocity[2];
    m.heading_degrees = o.heading;
    m.previous_heading_degrees = o.previous_heading;
    m.pitch_degrees = o.pitch;
    set_ramp(&mut m.throttle_ramp, &o.ramps[0]);
    set_ramp(&mut m.yaw_ramp, &o.ramps[1]);
    set_ramp(&mut m.torso_pan_ramp, &o.ramps[2]);
    set_ramp(&mut m.torso_tilt_ramp, &o.ramps[3]);
    m.throttle_band = o.throttle_band;
    m.movement_mode = o.movement_mode;
    m.fall = o.fall.map(|f| Fall {
        angle: f.angle,
        rate: f.rate,
        down: f.down,
    });
    m.jump_fuel = o.jump_fuel;
    m.jump_fuel_before = o.jump_fuel_before;
    m.jump_recovery_remainder = o.jump_recovery_remainder;
    m.jump_acceleration = o.jump_acceleration;
    m.power.state = o.power_state;
    m.power.timer_tick = o.power_timer;
    m.heat.current = o.heat;
    m.heat.input = o.heat_input;
    m.heat.dissipation_per_tick = o.heat_dissipation;
    m.heat.overheat_since = o.overheat_since;
    m.heat.shutdown_since = o.shutdown_since;
    m.impairment = o.impairment;
    m.landing_impact = o.landing_impact;
    m.strafe_command = o.strafe;
    apply_masc(m, o.masc);
    m.reverse_direction = on(OwnMotion::FLAG_REVERSE);
    m.supported = on(OwnMotion::FLAG_SUPPORTED);
    m.off_edge = on(OwnMotion::FLAG_OFF_EDGE);
    m.feet_to_torso_active = on(OwnMotion::FLAG_FEET_TO_TORSO);
    m.spawn_landing_grace = on(OwnMotion::FLAG_SPAWN_LANDING_GRACE);
    m.crash_pending = on(OwnMotion::FLAG_CRASH_PENDING);
    m.jets_firing = on(OwnMotion::FLAG_JETS_FIRING);
    m.heat.shut_down = on(OwnMotion::FLAG_SHUT_DOWN);
    m.heat.shutdown_inhibited = on(OwnMotion::FLAG_SHUTDOWN_INHIBITED);
    m.powered_down = on(OwnMotion::FLAG_POWERED_DOWN);
    m.destroyed = on(OwnMotion::FLAG_DESTROYED);
    m.scattered = on(OwnMotion::FLAG_SCATTERED);
    m.scatter_pending = on(OwnMotion::FLAG_SCATTER_PENDING);
    m.wreck_falls = on(OwnMotion::FLAG_WRECK_FALLS);
}

/// A bit for each of `bits` set, the first the lowest.
fn mask8(bits: &[bool]) -> u8 {
    bits.iter()
        .take(8)
        .enumerate()
        .fold(0, |a, (i, &on)| if on { a | 1 << i } else { a })
}

/// **Which of a section's critical assignments it still holds**, a bit
/// each over its chassis's list: a critical hit only ever takes one away,
/// so what is left is a subsequence of `whole`, matched in order.
fn held(whole: &[u16], left: &[u16]) -> u64 {
    let mut mask = 0;
    let mut next = left.iter().peekable();
    for (i, code) in whole.iter().enumerate().take(64) {
        if next.peek() == Some(&code) {
            mask |= 1 << i;
            next.next();
        }
    }
    mask
}

/// **A Mech's damage, as the wire carries it** ([`OwnDamage`]): every
/// field a blow changes that the Mech's own step reads, exact.
#[must_use]
pub fn damage_of(m: &MechState) -> OwnDamage {
    OwnDamage {
        sections: m
            .sections
            .iter()
            .map(|s| {
                [
                    s.front_armor.to_bits(),
                    s.rear_armor.to_bits(),
                    s.internal.to_bits(),
                ]
            })
            .collect(),
        destroyed: mask8(&m.destroyed_marks),
        hobbled: mask8(&m.hobbled),
        unstruck_empty: mask8(&m.unstruck_empty),
        weapons: m
            .slots
            .iter()
            .take(64)
            .enumerate()
            .fold(0, |a, (i, w)| if w.destroyed { a | 1 << i } else { a }),
        criticals: m
            .critical_slots
            .iter()
            .zip(&m.spec.critical_slots)
            .map(|(left, whole)| held(whole, left))
            .collect(),
        jump_jets: m.jump_jets,
        rounds: m.ammunition.iter().map(|b| b.rounds).collect(),
    }
}

/// Each section's armour and structure from `d`, the rest left.
fn apply_sections(m: &mut MechState, d: &OwnDamage) {
    for (s, bits) in m.sections.iter_mut().zip(&d.sections) {
        s.front_armor = f32::from_bits(bits[0]);
        s.rear_armor = f32::from_bits(bits[1]);
        s.internal = f32::from_bits(bits[2]);
    }
}

/// **Put a Mech's damage to `d`** ([`damage_of`]'s inverse): `damage_of(m)`
/// equals `d` afterwards.
pub fn apply_damage(m: &mut MechState, d: &OwnDamage) {
    apply_sections(m, d);
    let on = |mask: u8, i: usize| i < 8 && mask >> i & 1 != 0;
    for i in 0..m.destroyed_marks.len() {
        m.destroyed_marks[i] = on(d.destroyed, i);
        m.hobbled[i] = on(d.hobbled, i);
        m.unstruck_empty[i] = on(d.unstruck_empty, i);
    }
    for (i, w) in m.slots.iter_mut().enumerate().take(64) {
        w.destroyed = d.weapons >> i & 1 != 0;
    }
    for ((left, whole), &mask) in m
        .critical_slots
        .iter_mut()
        .zip(&m.spec.critical_slots)
        .zip(&d.criticals)
    {
        *left = whole
            .iter()
            .take(64)
            .enumerate()
            .filter(|&(i, _)| mask >> i & 1 != 0)
            .map(|(_, &code)| code)
            .collect();
    }
    m.jump_jets = d.jump_jets;
    for (bin, &rounds) in m.ammunition.iter_mut().zip(&d.rounds) {
        bin.rounds = rounds;
    }
}

/// **A pilot's weapon groups, as the wire carries them** ([`OwnGroups`],
/// protocol 30): each group's mode a bit, and the whole Mech's toggle; and
/// under `RULE` 142 (item 29, the Mech's `shared_groups`) each weapon's set
/// and the grid cursor, whole.
#[must_use]
pub fn groups_of(p: &Pilot) -> OwnGroups {
    let wire = |slot: Option<usize>| slot.and_then(|slot| u16::try_from(slot).ok());
    OwnGroups {
        group_fire: (0u8..)
            .zip(p.group_fire_by_group)
            .filter(|(_, group_fire)| *group_fire)
            .fold(0, |bits, (group, _)| bits | 1 << group),
        chain_fire: p.chain_fire,
        shared: p.mech.shared_groups.then(|| SharedGroups {
            sets: p
                .mech
                .slots
                .iter()
                .take(MAX_SHARED_SLOTS)
                .map(|slot| slot.groups & 0b1_1111)
                .collect(),
            row: wire(p.mech.grid_cursor.row),
            column: p.mech.grid_cursor.column,
            followed: wire(p.mech.grid_cursor.followed),
        }),
    }
}

/// **Put a pilot's weapon groups to `g`** ([`groups_of`]'s inverse):
/// `groups_of(p)` equals `g` afterwards, for a pilot under the rule `g` was
/// taken under.
pub fn apply_groups(p: &mut Pilot, g: &OwnGroups) {
    for (group, mode) in p.group_fire_by_group.iter_mut().enumerate() {
        *mode = g.group_fire >> group & 1 != 0;
    }
    p.chain_fire = g.chain_fire;
    if let Some(shared) = &g.shared {
        for (slot, set) in p.mech.slots.iter_mut().zip(&shared.sets) {
            slot.groups = *set;
        }
        p.mech.grid_cursor = mercs_sim::mech::GridCursor {
            row: shared.row.map(usize::from),
            column: shared.column,
            followed: shared.followed.map(usize::from),
        };
    }
}

/// **A Mech's losses, said**: its sections destroyed, its weapons
/// destroyed (slot numbers), its critical assignments lost of its
/// chassis's, its jump jets, its ammunition's rounds.
#[must_use]
pub fn losses(m: &MechState) -> String {
    let sections: Vec<usize> = (0..m.sections.len())
        .filter(|&s| m.destroyed_marks[s])
        .collect();
    let weapons: Vec<usize> = (0..m.slots.len())
        .filter(|&w| m.slots[w].destroyed)
        .collect();
    let whole: usize = m.spec.critical_slots.iter().map(Vec::len).sum();
    let left: usize = m.critical_slots.iter().map(Vec::len).sum();
    let rounds: Vec<i32> = m.ammunition.iter().map(|b| b.rounds).collect();
    format!(
        "sections destroyed {sections:?}, weapons destroyed {weapons:?}, criticals lost {} of {whole}, jets {}, rounds {rounds:?}",
        whole - left.min(whole),
        m.jump_jets
    )
}

// ---------------------------------------------------------------- the pose

/// What is drawn of the pilot's own Mech: where it stands, its legs'
/// heading, and its torso's yaw against the legs and pitch, in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pose {
    pub position: [f32; 3],
    pub heading: f32,
    pub torso_yaw: f32,
    pub torso_pitch: f32,
}

impl Pose {
    #[must_use]
    pub fn of(m: &MechState) -> Self {
        let torso = m.torso_articulation();
        Self {
            position: v3(m.position),
            heading: m.heading_degrees,
            torso_yaw: torso.yaw,
            torso_pitch: torso.pitch,
        }
    }

    /// How far `other` stands from this, in world units (centimetres).
    #[must_use]
    pub fn distance(&self, other: &Self) -> f32 {
        let d = |k: usize| f64::from(other.position[k]) - f64::from(self.position[k]);
        (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt() as f32
    }

    /// The largest of its three angles' differences from `other`'s, in
    /// degrees, each the short way round.
    #[must_use]
    pub fn turn(&self, other: &Self) -> f32 {
        [
            wrap(other.heading - self.heading),
            wrap(other.torso_yaw - self.torso_yaw),
            wrap(other.torso_pitch - self.torso_pitch),
        ]
        .into_iter()
        .fold(0.0, |a, b| a.max(b.abs()))
    }
}

/// An angle in degrees, into `(-180, 180]`.
fn wrap(d: f32) -> f32 {
    let d = d.rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

// ---------------------------------------------------------------- tuning

/// How a correction is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoothing {
    /// A correction smaller than both of these is drawn at once: too small
    /// to see as a jump (world units, degrees).
    pub snap_below_cm: f32,
    pub snap_below_deg: f32,
    /// A correction larger than this is drawn at once too: easing it out
    /// would only show the Mech sliding through what it hit.
    pub teleport_above_cm: f32,
    /// The drawn offset's time constant: it falls by `e` each this long.
    pub time_constant: Duration,
    /// The drawn pose agrees with the prediction again once the offset is
    /// under both of these.
    pub agree_cm: f32,
    pub agree_deg: f32,
}

impl Default for Smoothing {
    fn default() -> Self {
        Self {
            snap_below_cm: 5.0,
            snap_below_deg: 0.5,
            teleport_above_cm: 1_000.0,
            time_constant: Duration::from_millis(60),
            agree_cm: 1.0,
            agree_deg: 0.05,
        }
    }
}

// ---------------------------------------------------------------- records

/// **One correction**: the prediction differed from the server's state at
/// `tick`, and was stepped again from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Correction {
    /// The server's tick whose state differed.
    pub tick: Tick,
    /// The ticks stepped again, from `tick` to the prediction's own.
    pub replayed: u32,
    /// What differed at `tick`, by field.
    pub fields: Vec<&'static str>,
    /// How far the prediction stood from the server at `tick`.
    pub at_tick_cm: f32,
    pub at_tick_deg: f32,
    /// How far the predicted pose moved at the prediction's own tick: the
    /// size of the correction as it would be drawn.
    pub size_cm: f32,
    pub size_deg: f32,
    /// How far the body's pitch moved with it (ADR 0136): a fall's tip,
    /// which nothing eases.
    pub size_pitch_deg: f32,
    /// Drawn at once (small, or past the teleport bound) or eased out.
    pub snapped: bool,
}

/// What a predictor did.
#[derive(Debug, Clone, Default)]
pub struct PredictStats {
    /// Ticks predicted (each a step of the sandbox), and stepped again.
    pub steps: u64,
    pub replayed: u64,
    /// Server states compared, and of them equal to the prediction.
    pub compared: u64,
    pub agreed: u64,
    /// Server states that came for a tick the prediction had not reached
    /// (it starts again from them) or had already let go of.
    pub restarts: u64,
    pub stale: u64,
    pub corrections: Vec<Correction>,
    /// Of the corrections, those whose damage differed from the server's
    /// (ADR 0117).
    pub damage_corrections: u64,
    /// Of the corrections, those whose weapon groups' modes differed from
    /// the server's (protocol 30, item 32).
    pub groups_corrections: u64,
    /// Server states whose movement state agreed and whose damage differed
    /// in armour and structure alone: the server's put over his Mech as it
    /// stands, with no replay (ADR 0117). Not among `agreed`.
    pub armour_told: u64,
    /// Destruction already agreed. The server's wreck replaced the local
    /// one directly, without replaying inputs or claiming exact agreement.
    pub wrecks_told: u64,
    /// For each eased correction (or run of them), how long until the
    /// drawn pose agreed with the prediction again.
    pub settles: Vec<Duration>,
    /// Time spent stepping, the first time and again.
    pub step_time: Duration,
    pub replay_time: Duration,
    /// The longest single step of the sandbox, and the ground relief's
    /// tiles its steps built on demand (the known cause of a long step).
    pub step_max: Duration,
    pub relief_tiles: u64,
    /// Steps of the sandbox with another pilot's Mech stood in it (ADR
    /// 0136).
    pub others_stood: u64,
}

/// What [`Predictor::reconcile`] found.
#[derive(Debug, Clone, PartialEq)]
pub enum Reconciled {
    /// The prediction had exactly the server's state.
    Agreed,
    /// It did not, and was corrected.
    Corrected(Correction),
    /// An already destroyed Mech followed the server's wreck directly.
    Wreck,
    /// The server's state was for a tick not yet predicted: taken as the
    /// start.
    Restarted,
    /// For a tick already let go of (an older snapshot arriving late).
    Stale,
}

// ---------------------------------------------------------------- predictor

/// One predicted tick: what was stepped and the pilot before it.
struct Stepped {
    actions: ActionState,
    /// The orders given before the step, replayed with it.
    orders: Vec<SimInput>,
    /// The pilot as he stood before the step and its orders, so a
    /// correction puts back what the movement state does not carry
    /// (weapons, ammunition, the pilot's toggles and requests).
    before: Pilot,
}

/// **Another pilot's Mech as the newest snapshot told it** (ADR 0136).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heard {
    /// The snapshot's tick.
    tick: Tick,
    position: [f32; 3],
    /// World units a tick.
    velocity: [f32; 3],
    /// Degrees.
    heading: f32,
}

/// **Another pilot's Mech in the sandbox**, out of its collision table but
/// while it is near.
struct Other {
    pilot: usize,
    /// Its place in the sandbox's actor table, which the collision pass
    /// orders its movers by, as the server's does.
    actor_index: usize,
    /// Its wire id.
    id: mercs_net::delta::ActorId,
    /// Its Mech as the sandbox built it, put back each step it stands in,
    /// so a push's damage or his shots' do not last.
    built: MechState,
    heard: Option<Heard>,
    /// Its pilot not heard by the server (silent, gone or left), whose
    /// Mech the server's sweeps pass through.
    silent: bool,
}

/// **How near another pilot's Mech stands in the sandbox**: within this
/// of touching his (world units, 10 m). A Mech crosses well under a metre a
/// step; the reach leaves the extrapolation's error and a long lead room,
/// and keeps the others out of everything else the sandbox does (his shots
/// strike only what stands in it).
pub const OTHERS_REACH: f32 = 1_000.0;

/// A snapshot's drawn states that take another Mech out of the sandbox:
/// destroyed, and its wreck come apart (as `mercs_server::world_view`
/// writes them).
const FLAG_DESTROYED: u8 = 8;
const FLAG_SCATTERED: u8 = 16;

/// The eased offset between the drawn pose and the prediction.
#[derive(Debug, Clone, Copy, Default)]
struct Offset {
    position: [f32; 3],
    heading: f32,
    torso_yaw: f32,
    torso_pitch: f32,
}

impl Offset {
    fn scaled(self, k: f32) -> Self {
        Self {
            position: self.position.map(|v| v * k),
            heading: self.heading * k,
            torso_yaw: self.torso_yaw * k,
            torso_pitch: self.torso_pitch * k,
        }
    }

    fn cm(&self) -> f32 {
        self.position.iter().map(|v| v * v).sum::<f32>().sqrt()
    }

    fn deg(&self) -> f32 {
        self.heading
            .abs()
            .max(self.torso_yaw.abs())
            .max(self.torso_pitch.abs())
    }
}

/// **A pilot's own Mech, predicted** with the simulation's step and
/// reconciled with the server's exact state.
pub struct Predictor {
    session: Session,
    pilot: usize,
    smoothing: Smoothing,
    /// The tick the sandbox steps next; `None` until started.
    next: Option<Tick>,
    /// The predicted state at each tick not yet reconciled (the state
    /// before stepping it), and each predicted step from there.
    states: BTreeMap<Tick, OwnMotion>,
    steps: BTreeMap<Tick, Stepped>,
    /// Ticks below this are let go of.
    reconciled: Tick,
    offset: Offset,
    /// When the offset was last decayed, and when the eased correction it
    /// carries began.
    eased_at: Option<Instant>,
    easing_since: Option<Instant>,
    stats: PredictStats,
    /// The thread building the relief round the predicted Mech.
    relief_ahead: Option<ReliefAhead>,
    /// The other pilots' Mechs, stood in its collision table when near
    /// (ADR 0136).
    others: Vec<Other>,
    /// **The server's weapon groups at a tick** ([`Self::tell_groups`]),
    /// what [`Self::reconcile`] compares at that tick.
    told_groups: Option<(Tick, OwnGroups)>,
}

impl Predictor {
    /// **A predictor over `session`**, the match as the client assembled
    /// it (`net_game::assemble_pilots` with the welcome's settings, at
    /// least `pilot + 1` pilots), flying pilot `pilot`'s Mech: every AI
    /// actor is taken out of it and every other pilot's Mech out of the
    /// collision table, its spawns count as settled (the server's state
    /// replaces the Mech's at [`Self::start`]), and it is stepped once,
    /// idle, to build what the first step would.
    #[must_use]
    pub fn new(mut session: Session, pilot: usize, smoothing: Smoothing) -> Self {
        assert!(
            pilot < session.runtime.pilots.len(),
            "the session seats pilot {pilot}"
        );
        let runtime = &mut session.runtime;
        runtime.ai.clear();
        // Each other pilot's place and id, before it is taken out.
        let placed: Vec<(usize, usize, mercs_net::delta::ActorId)> = (0..runtime.pilots.len())
            .filter(|&p| p != pilot)
            .filter_map(|p| Some((p, runtime.pilots[p].actor_index?, runtime.shot_source(p))))
            .collect();
        for (p, other) in runtime.pilots.iter_mut().enumerate() {
            if p != pilot {
                other.actor_index = None;
            }
        }
        runtime.spawns_settled = true;
        // What his MASC costs is the server's roll (`RULE` 147's
        // malfunction, 148's damage to the legs): this copy's random stream
        // is not the server's. Told by his movement state and his damage.
        runtime.masc_rolls = false;
        // **One idle step now**, before the client says it is ready: it
        // builds the ground relief's tiles about the spawns (the step-stall
        // line's known cause, 0.7 s on bet1scn1), which would otherwise
        // stall the first predicted tick. The server's state replaces the
        // Mech's at the start, and the two random streams are put back: a
        // start-up draws from one, and the first must be the server's.
        let streams = (
            session.runtime.random.clone(),
            session.runtime.startup_random.clone(),
        );
        session.step_pilots(&vec![ActionState::default(); pilot + 1]);
        (session.runtime.random, session.runtime.startup_random) = streams;
        let others = placed
            .into_iter()
            .map(|(p, actor_index, id)| Other {
                pilot: p,
                actor_index,
                id,
                built: session.runtime.pilots[p].mech.clone(),
                heard: None,
                silent: false,
            })
            .collect();
        Self {
            session,
            pilot,
            smoothing,
            next: None,
            states: BTreeMap::new(),
            steps: BTreeMap::new(),
            reconciled: 0,
            offset: Offset::default(),
            eased_at: None,
            easing_since: None,
            stats: PredictStats::default(),
            relief_ahead: None,
            others,
            told_groups: None,
        }
    }

    /// **Where the other pilots' Mechs stand, as a snapshot of `tick`
    /// tells it** (ADR 0136): each one's place, velocity and heading in
    /// `view`, which the sandbox's steps stand it at, carried on by its
    /// velocity, while it is within [`OTHERS_REACH`] of touching his Mech.
    /// One the view does not hold, or holds destroyed, stands nowhere. An
    /// older snapshot than one told already is not taken. Told before the
    /// snapshot's [`Self::reconcile`], its replay steps with them.
    pub fn tell_others(&mut self, tick: Tick, view: &mercs_net::delta::View) {
        let per_tick = mercs_app::SIMULATION_STEP_MICROSECONDS as f32 / 1_000_000.0;
        for o in &mut self.others {
            if o.heard.is_some_and(|h| h.tick > tick) {
                continue;
            }
            o.heard = view
                .get(&o.id)
                .filter(|s| s.flags & (FLAG_DESTROYED | FLAG_SCATTERED) == 0)
                .map(|s| Heard {
                    tick,
                    position: mercs_net::quant::dequantise_position(s.position),
                    velocity: mercs_net::quant::dequantise_velocity(s.velocity.map(u32::from))
                        .map(|v| v * per_tick),
                    heading: mercs_net::quant::HEADING
                        .dequantise(u32::from(s.heading))
                        .to_degrees() as f32,
                });
        }
    }

    /// **Which other pilots the server no longer hears** (ADR 0136): the
    /// score board's presence, each pilot (its slot) for which `silent`
    /// says so is stood nowhere, as the server's sweeps pass through a
    /// silent pilot's Mech (its multiplayer-slot bits).
    pub fn tell_silent(&mut self, silent: impl Fn(usize) -> bool) {
        for o in &mut self.others {
            o.silent = silent(o.pilot);
        }
    }

    /// **The other pilots' Mechs stood for the step of `tick`** (ADR
    /// 0136): each heard one within reach of his Mech put back as the
    /// sandbox built it, at its heard place carried on by its velocity to
    /// `tick`, and in the collision table; every other out of it.
    ///
    /// **Stood afresh every step, not carried on by the sandbox's step.**
    /// Carried on from where the step before left it (pushed or stopped as
    /// the server's step does it), a Mech the sandbox steps with no input
    /// slows by its drive's ramp, and one shoved along by him takes the
    /// sandbox's push from the wire's velocity, not the server's: the
    /// instrument measured it worse (walking into one on a clear link, the
    /// largest correction drawn 55.4 cm carried on while touching against
    /// 29.1 cm stood afresh).
    fn stand_others(&mut self, tick: Tick) {
        let runtime = &mut self.session.runtime;
        let me = runtime.pilots[self.pilot].mech.position;
        let my_radius = runtime.pilots[self.pilot].mech.spec.collision_radius;
        let mut stood = false;
        for o in &self.others {
            let at = o.heard.map(|h| {
                let ticks = (i64::from(tick) - i64::from(h.tick)) as f32;
                Vector3 {
                    x: h.position[0] + h.velocity[0] * ticks,
                    y: h.position[1] + h.velocity[1] * ticks,
                    z: h.position[2] + h.velocity[2] * ticks,
                }
            });
            let near = at.filter(|_| !o.silent).filter(|a| {
                (a.x - me.x).hypot(a.z - me.z)
                    < my_radius + o.built.spec.collision_radius + OTHERS_REACH
            });
            let Some(pilot) = runtime.pilots.get_mut(o.pilot) else {
                continue;
            };
            match (near, o.heard) {
                (Some(at), Some(h)) => {
                    let mut m = o.built.clone();
                    m.position = at;
                    m.integrated_position = at;
                    m.motion_x.velocity = h.velocity[0];
                    m.motion_y.velocity = h.velocity[1];
                    m.motion_z.velocity = h.velocity[2];
                    m.heading_degrees = h.heading;
                    m.previous_heading_degrees = h.heading;
                    pilot.mech = m;
                    pilot.actor_index = Some(o.actor_index);
                    stood = true;
                }
                _ => pilot.actor_index = None,
            }
        }
        if stood {
            self.stats.others_stood += 1;
        }
    }

    /// **Build the relief ahead of the prediction** on a thread of its
    /// own, `metres` round the predicted Mech ([`ReliefAhead`]): its steps
    /// then find the tiles built. Nothing without the ground relief.
    pub fn build_relief_ahead(&mut self, metres: f64) {
        self.relief_ahead = self
            .session
            .runtime
            .support
            .relief()
            .cloned()
            .and_then(|field| ReliefAhead::start(field, metres));
        self.follow();
    }

    fn follow(&self) {
        if let Some(ahead) = &self.relief_ahead {
            let at = self.mech().position;
            ahead.follow(at.x, at.z);
        }
    }

    /// The pilot this predicts.
    #[must_use]
    pub fn pilot(&self) -> usize {
        self.pilot
    }

    /// The tick the prediction steps next, once started.
    #[must_use]
    pub fn next_tick(&self) -> Option<Tick> {
        self.next
    }

    #[must_use]
    pub fn stats(&self) -> &PredictStats {
        &self.stats
    }

    /// The predicted Mech, at [`Self::next_tick`].
    #[must_use]
    pub fn mech(&self) -> &MechState {
        &self.session.runtime.pilots[self.pilot].mech
    }

    /// **The sandbox itself**, read only: the windowed client draws the
    /// pilot's own shots in flight from its projectiles, which the sandbox
    /// alone fires at once (ADR 0114).
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// **The sandbox, to seat a slot's design in** (protocol 30): a design
    /// the server tells in the match (`ServerReliable::Design`) is built
    /// into the copy as the server built it, before the next step.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// **The pilot's lock, as the server told it**: his missile lock and
    /// his held target, kept by the sandbox's steps as told
    /// (`Pilot::lock_told`), and whether he looks from the cockpit (the
    /// lock tones are the cockpit's). Its steps then sound the tones and
    /// latch the lock's target onto a guided weapon's shots as single
    /// player's do. Written before a step, it is in the pilot as he stood
    /// for a correction's replay.
    pub fn tell_lock(&mut self, lock: TargetLock, target: Option<TargetHandle>, cockpit: bool) {
        let pilot = &mut self.session.runtime.pilots[self.pilot];
        pilot.lock_told = true;
        pilot.missile_lock = lock;
        pilot.lock = target;
        pilot.cockpit_view = cockpit;
    }

    /// **Where the held target stands, as the client draws it**: its
    /// placement at `position` facing `heading` (what the sandbox's shots
    /// strike, by its volume) and its world record at `seek` (the point a
    /// seeker steers at, the body origin of its Mech, which the sandbox
    /// holds no Mech of to work out). Nothing for an actor the match did
    /// not place.
    pub fn tell_target_at(
        &mut self,
        target: TargetHandle,
        position: Vector3,
        heading: f32,
        seek: Vector3,
    ) {
        let runtime = &mut self.session.runtime;
        let Some(index) = runtime
            .actor_handles
            .iter()
            .position(|held| *held == Some(target))
        else {
            return;
        };
        if let Some(placement) = runtime.actors.get_mut(index) {
            placement.x = position.x;
            placement.y = position.y;
            placement.z = position.z;
            placement.heading_degrees = heading;
        }
        runtime.world.set_position(target, seek);
    }

    /// **The pilot's weapon groups at `tick`, as the server's simulation
    /// holds them** (protocol 30, item 32): each group's mode and the whole
    /// Mech's toggle. Told before the snapshot's [`Self::reconcile`] of the
    /// same tick, which compares them with the prediction's there and
    /// corrects from them when they differ.
    pub fn tell_groups(&mut self, tick: Tick, groups: OwnGroups) {
        self.told_groups = Some((tick, groups));
    }

    /// The server's weapon groups for `tick`, when told.
    fn groups_told_at(&self, tick: Tick) -> Option<OwnGroups> {
        self.told_groups
            .as_ref()
            .filter(|(at, _)| *at == tick)
            .map(|(_, groups)| groups.clone())
    }

    /// The server's weapon groups put on the pilot as he stands (a start).
    fn told_groups_now(&mut self, tick: Tick) {
        if let Some(groups) = self.groups_told_at(tick) {
            apply_groups(&mut self.session.runtime.pilots[self.pilot], &groups);
        }
    }

    /// The server's damage put on the Mech as it stands (a start).
    fn told_damage(&mut self, damage: Option<&OwnDamage>) {
        if let Some(d) = damage {
            apply_damage(&mut self.session.runtime.pilots[self.pilot].mech, d);
        }
    }

    /// The predicted pose, at [`Self::next_tick`].
    #[must_use]
    pub fn pose(&self) -> Pose {
        Pose::of(self.mech())
    }

    /// **Start from the server's state at `tick`**: the Mech put to
    /// `motion`, the sandbox's clock to `tick`, nothing predicted yet.
    pub fn start(&mut self, tick: Tick, motion: &OwnMotion) {
        apply_motion(&mut self.session.runtime.pilots[self.pilot].mech, motion);
        self.session.runtime.tick = tick as i32;
        self.next = Some(tick);
        self.states.clear();
        self.steps.clear();
        self.states.insert(tick, *motion);
        self.reconciled = tick;
        self.offset = Offset::default();
        self.easing_since = None;
    }

    /// One step of the sandbox with the pilot's actions (and the orders
    /// given before it), recorded.
    fn step_once(&mut self, tick: Tick, actions: &ActionState, orders: &[SimInput]) {
        self.stand_others(tick);
        let before = self.session.runtime.pilots[self.pilot].clone();
        for order in orders {
            self.session.apply_input_for(self.pilot, *order);
        }
        let mut all = vec![ActionState::default(); self.pilot + 1];
        all[self.pilot] = *actions;
        let started = Instant::now();
        let stepped = self.session.step_pilots(&all);
        self.stats.step_max = self.stats.step_max.max(started.elapsed());
        self.stats.relief_tiles += stepped.relief_tiles_built as u64;
        self.steps.insert(
            tick,
            Stepped {
                actions: *actions,
                orders: orders.to_vec(),
                before,
            },
        );
        self.states.insert(tick + 1, motion_of(self.mech()));
    }

    /// **Predict tick `tick`** with the pilot's `actions` and the orders
    /// given on it. A tick past the next is reached through idle ticks (the
    /// server steps a pilot with no input yet with none); a tick already
    /// predicted, or any before [`Self::start`], is ignored.
    pub fn step(&mut self, tick: Tick, actions: &ActionState, orders: &[SimInput]) {
        let Some(next) = self.next else {
            return;
        };
        if tick < next {
            return;
        }
        let started = Instant::now();
        for idle in next..tick {
            self.step_once(idle, &ActionState::default(), &[]);
            self.stats.steps += 1;
        }
        self.step_once(tick, actions, orders);
        self.stats.steps += 1;
        self.next = Some(tick + 1);
        self.follow();
        self.stats.step_time += started.elapsed();
    }

    /// **Reconcile with the server's state at `tick`**: its movement state
    /// and, when told, its damage (ADR 0117). Equal to the
    /// prediction's at that tick, bit for bit: nothing to do. Different:
    /// the pilot is put back as he stood at that tick with the server's
    /// state over his Mech, and every step since is taken again with the
    /// same orders and actions, and the drawn pose eases the difference out
    /// ([`Smoothing`]).
    pub fn reconcile(
        &mut self,
        tick: Tick,
        motion: &OwnMotion,
        damage: Option<&OwnDamage>,
        now: Instant,
    ) -> Reconciled {
        let Some(next) = self.next else {
            self.start(tick, motion);
            self.told_damage(damage);
            self.told_groups_now(tick);
            self.stats.restarts += 1;
            return Reconciled::Restarted;
        };
        if tick >= next {
            // The server has stepped past the prediction (none yet, or a
            // stall): take its state.
            let before = self.pose();
            self.start(tick, motion);
            self.told_damage(damage);
            self.told_groups_now(tick);
            let after = self.pose();
            self.stats.restarts += 1;
            if before.distance(&after) > self.smoothing.teleport_above_cm {
                self.offset = Offset::default();
            }
            return Reconciled::Restarted;
        }
        if tick < self.reconciled {
            self.stats.stale += 1;
            return Reconciled::Stale;
        }
        let Some(predicted) = self.states.get(&tick).copied() else {
            self.stats.stale += 1;
            return Reconciled::Stale;
        };
        // What is no longer needed: everything before this tick.
        self.reconciled = tick;
        self.states = self.states.split_off(&tick);
        self.steps = self.steps.split_off(&tick);
        // After destruction, further hits and the fall can change the
        // wreck every snapshot. Inputs cannot steer it. Take the server's
        // motion and all its damage together, preserving the input clock
        // and history for regeneration. The first death and a return to
        // flight still reconcile normally.
        if motion.flags & predicted.flags & OwnMotion::FLAG_DESTROYED != 0 && self.mech().destroyed
        {
            apply_motion(&mut self.session.runtime.pilots[self.pilot].mech, motion);
            self.told_damage(damage);
            self.told_groups_now(tick);
            self.offset = Offset::default();
            self.easing_since = None;
            self.eased_at = None;
            self.stats.wrecks_told += 1;
            return Reconciled::Wreck;
        }
        self.stats.compared += 1;
        // **The damage at the tick, the prediction's against the server's**
        // (ADR 0117): the pilot as he stood before the tick's step.
        let damage_differs = match (damage, self.steps.get(&tick)) {
            (Some(told), Some(s)) => {
                let had = damage_of(&s.before.mech);
                (had != *told).then(|| had.differences(told))
            }
            _ => None,
        };
        // **The weapon groups at the tick** (protocol 30, item 32): the
        // pilot's before the tick's step against the server's.
        let told_groups = self.groups_told_at(tick);
        let groups_differ = match (&told_groups, self.steps.get(&tick)) {
            (Some(told), Some(s)) => groups_of(&s.before) != *told,
            _ => false,
        };
        if predicted == *motion && damage_differs.is_none() && !groups_differ {
            self.stats.agreed += 1;
            return Reconciled::Agreed;
        }
        // **Armour and structure alone** (a fire riding on him changes them
        // every step, and only the next blow's arithmetic reads them): the
        // server's are put over his Mech as it stands, with no replay. The
        // after self-test of ADR 0117 had 587 corrections where the
        // instrument's run had 23, 572 of them these, each replaying
        // the lead to the same movement.
        if predicted == *motion
            && !groups_differ
            && damage_differs.as_deref() == Some(&["sections"][..])
            && let Some(d) = damage
        {
            apply_sections(&mut self.session.runtime.pilots[self.pilot].mech, d);
            self.stats.armour_told += 1;
            return Reconciled::Agreed;
        }
        let mut fields = predicted.differences(motion);
        if let Some(parts) = damage_differs {
            self.stats.damage_corrections += 1;
            fields.extend(parts);
        }
        if groups_differ {
            self.stats.groups_corrections += 1;
            fields.push("groups");
        }
        let at_server = {
            let mut m = self.mech().clone();
            apply_motion(&mut m, motion);
            Pose::of(&m)
        };
        let at_predicted = {
            let mut m = self.mech().clone();
            apply_motion(&mut m, &predicted);
            Pose::of(&m)
        };
        let drawn_before = self.pose();
        let pitch_before = self.mech().pitch_degrees;
        let started = Instant::now();
        // Back to the server's state at `tick`, over the pilot as he stood.
        let pilot = &mut self.session.runtime.pilots[self.pilot];
        if let Some(s) = self.steps.get(&tick) {
            *pilot = s.before.clone();
        }
        apply_motion(&mut pilot.mech, motion);
        if let Some(d) = damage {
            apply_damage(&mut pilot.mech, d);
        }
        if let Some(groups) = told_groups {
            apply_groups(pilot, &groups);
        }
        self.session.runtime.tick = tick as i32;
        self.states.clear();
        self.states.insert(tick, *motion);
        let replay: Vec<(Tick, ActionState, Vec<SimInput>)> = std::mem::take(&mut self.steps)
            .into_iter()
            .map(|(t, s)| (t, s.actions, s.orders))
            .collect();
        for (t, actions, orders) in &replay {
            self.step_once(*t, actions, orders);
        }
        self.stats.replayed += replay.len() as u64;
        self.stats.replay_time += started.elapsed();
        let drawn_after = self.pose();
        let size_cm = drawn_before.distance(&drawn_after);
        let size_deg = drawn_before.turn(&drawn_after);
        let s = self.smoothing;
        let snapped = (size_cm < s.snap_below_cm && size_deg < s.snap_below_deg)
            || size_cm > s.teleport_above_cm;
        if snapped {
            if size_cm > s.teleport_above_cm {
                self.offset = Offset::default();
                self.easing_since = None;
            }
        } else {
            // The drawn pose stays where it was, and eases to the new.
            self.decay(now);
            let o = &mut self.offset;
            for k in 0..3 {
                o.position[k] += drawn_before.position[k] - drawn_after.position[k];
            }
            o.heading += wrap(drawn_before.heading - drawn_after.heading);
            o.torso_yaw += wrap(drawn_before.torso_yaw - drawn_after.torso_yaw);
            o.torso_pitch += wrap(drawn_before.torso_pitch - drawn_after.torso_pitch);
            self.eased_at = Some(now);
            self.easing_since.get_or_insert(now);
        }
        let correction = Correction {
            tick,
            replayed: replay.len() as u32,
            fields,
            at_tick_cm: at_predicted.distance(&at_server),
            at_tick_deg: at_predicted.turn(&at_server),
            size_cm,
            size_deg,
            size_pitch_deg: (self.mech().pitch_degrees - pitch_before).abs(),
            snapped,
        };
        self.stats.corrections.push(correction.clone());
        Reconciled::Corrected(correction)
    }

    /// The offset decayed to `now`; once it is under the agreement bounds
    /// it is gone, and the eased correction's settling time recorded.
    fn decay(&mut self, now: Instant) {
        let Some(at) = self.eased_at else {
            return;
        };
        let dt = now.saturating_duration_since(at).as_secs_f32();
        let tau = self.smoothing.time_constant.as_secs_f32().max(1e-6);
        self.offset = self.offset.scaled((-dt / tau).exp());
        self.eased_at = Some(now);
        if self.offset.cm() < self.smoothing.agree_cm
            && self.offset.deg() < self.smoothing.agree_deg
        {
            self.offset = Offset::default();
            self.eased_at = None;
            if let Some(since) = self.easing_since.take() {
                self.stats
                    .settles
                    .push(now.saturating_duration_since(since));
            }
        }
    }

    /// **What to draw at `now`**: the predicted pose with what is left of
    /// an eased correction's offset.
    pub fn drawn(&mut self, now: Instant) -> Pose {
        self.decay(now);
        let mut p = self.pose();
        let o = self.offset;
        for k in 0..3 {
            p.position[k] += o.position[k];
        }
        p.heading = wrap(p.heading + o.heading);
        p.torso_yaw += o.torso_yaw;
        p.torso_pitch += o.torso_pitch;
        p
    }

    /// Whether the drawn pose is still easing a correction out.
    #[must_use]
    pub fn easing(&self) -> bool {
        self.easing_since.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_wrap_the_short_way() {
        assert_eq!(wrap(190.0), -170.0);
        assert_eq!(wrap(-190.0), 170.0);
        assert_eq!(wrap(180.0), 180.0);
        let a = Pose {
            heading: 359.0,
            ..Pose::default()
        };
        let b = Pose {
            heading: 1.0,
            ..Pose::default()
        };
        assert!((a.turn(&b) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn an_offset_decays_by_e_each_time_constant() {
        let o = Offset {
            position: [100.0, 0.0, 0.0],
            ..Offset::default()
        };
        let k = (-1.0f32).exp();
        assert!((o.scaled(k).cm() - 36.787_94).abs() < 1e-3);
    }
}
