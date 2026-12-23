//! **The actors of a net game's presentation copy, posed** (ADR 0114,
//! section 2), and the wire's input and orders beside the simulation's.
//!
//! The client draws a net game from a `MissionRuntime` it assembled as the
//! server did and never steps. Every actor in it but the player's own is a
//! **puppet**: posed here from the interpolated snapshots by its wire id,
//! and given nothing else. The player's own Mech is written here from the
//! prediction, with the figures only the server knows (heat, ammunition,
//! armour, structure, weapon cycles) from his own status, and the locked
//! target's sections from the target pane. Nothing here reads the copy's
//! own figures for another actor.

use std::collections::BTreeMap;

use mercs_app::input::ActionState;
use mercs_net::delta::ActorId;
use mercs_net::msg::{InputState, Order, OwnStatus, TargetStatus};
use mercs_session::flight_record::SimInput;
use mercs_sim::mech::{MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::{TORSO_TILT_PRESENTATION_SCALE, Vector3};
use mercs_sim::weapons::SlotPhase;

/// The simulation's ticks a second, as the wire counts them.
const TICKS_PER_SECOND: f32 = 1_000_000.0 / mercs_app::SIMULATION_STEP_MICROSECONDS as f32;

/// The drawn states a snapshot carries (`ActorState::flags`), as the
/// server's `world_view` writes them.
pub const FLAG_JETS: u8 = 1;
pub const FLAG_SHUT_DOWN: u8 = 2;
pub const FLAG_FALLEN: u8 = 4;
pub const FLAG_DESTROYED: u8 = 8;
/// Its wreck has come apart (`MechState::scattered`).
pub const FLAG_SCATTERED: u8 = 16;
/// Its world actor carries the power-down bit `0x0010` on the server
/// (protocol 16; read for an AI actor, [`lifecycle`]).
pub const FLAG_DORMANT: u8 = 32;

/// **How far a puppet first seen fallen is toppled at once**, ticks: past
/// the 327 a fall from rest takes to its furthest (`mercs_sim::mech::Fall`),
/// so a Mech that fell before the client saw it is drawn lying.
pub const FALLEN_CATCH_UP_TICKS: u32 = 400;

/// **Where an actor the snapshots do not name is put**: far below the
/// ground, so it is neither drawn nor heard nor on the radar, and its last
/// known place is kept for nothing. World units.
pub const PARKED_Y: f32 = -1.0e6;

/// Where an actor of the copy lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puppet {
    Pilot(usize),
    Ai(usize),
}

/// **The copy's table of who is who, by wire id**: each pilot's Mech by
/// its shot source, then every AI actor with a world handle by that handle,
/// as the server's `world_view` names them.
#[must_use]
pub fn table(runtime: &MissionRuntime) -> BTreeMap<ActorId, Puppet> {
    let mut out = BTreeMap::new();
    for p in 0..runtime.pilots.len() {
        out.insert(runtime.shot_source(p), Puppet::Pilot(p));
    }
    for (i, actor) in runtime.ai.iter().enumerate() {
        if let Some(handle) = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
        {
            out.entry(u32::from(handle.0)).or_insert(Puppet::Ai(i));
        }
    }
    out
}

/// The Mech-like state of the copy's actor `at`.
pub fn mech_mut(runtime: &mut MissionRuntime, at: Puppet) -> Option<&mut MechState> {
    match at {
        Puppet::Pilot(p) => runtime.pilots.get_mut(p).map(|pilot| &mut pilot.mech),
        Puppet::Ai(i) => runtime.ai.get_mut(i).map(|actor| &mut actor.mech),
    }
}

/// An angle in radians as the signed degrees the simulation keeps.
fn signed_degrees(radians: f32) -> f32 {
    let mut d = radians.to_degrees() % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d <= -180.0 {
        d += 360.0;
    }
    d
}

/// **The throttle whose commanded speed is `per_tick`** (world units a
/// tick), so the client's walk cycle strides at the speed the snapshots
/// show: the commanded speed rises with the throttle, so halving finds it.
fn throttle_for(m: &mut MechState, per_tick: f32) -> f32 {
    m.throttle_ramp.current = 1.0;
    let full = m.commanded_speed().abs();
    // Standing still, or as near it as the wire's velocity says: no stride.
    if full <= 0.0 || per_tick <= 0.01 * full {
        return 0.0;
    }
    if per_tick >= full {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        m.throttle_ramp.current = mid;
        if m.commanded_speed().abs() < per_tick {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// **A puppet posed from its interpolated pose**: where it stands, its
/// legs' heading, its torso's yaw and pitch, the walk cycle's speed from
/// the snapshot's velocity, the jets lit, shut down, destroyed (drawn as
/// its wreck), fallen (a fall begun, which [`topple`] turns), and each
/// section's visible damage (destroyed: marked and its structure gone;
/// intact: whole again, as after a regeneration).
pub fn pose(m: &mut MechState, pose: &mercs_net::interp::Pose) {
    let at = Vector3 {
        x: pose.position[0] as f32,
        y: pose.position[1] as f32,
        z: pose.position[2] as f32,
    };
    m.position = at;
    m.integrated_position = at;
    m.heading_degrees = signed_degrees(pose.heading);
    let shut_down = pose.flags & FLAG_SHUT_DOWN != 0;
    m.heat.shut_down = shut_down;
    m.jets_firing = pose.flags & FLAG_JETS != 0;
    m.destroyed = pose.flags & FLAG_DESTROYED != 0;
    // **Fallen**: the server's Mech has a fall (`MechState::fall`); the
    // wire does not carry its angle, so a fall begins here from upright and
    // [`topple`] turns it as the simulation does. Stood up again when the
    // flag goes (a regeneration seats a whole Mech).
    if pose.flags & FLAG_FALLEN != 0 {
        if m.fall.is_none() {
            m.fall = Some(mercs_sim::mech::Fall::seeded(0));
        }
    } else if m.fall.take().is_some() {
        m.pitch_degrees = 0.0;
        m.crash_pending = false;
    }
    let yaw = signed_degrees(pose.torso_yaw);
    let pitch = signed_degrees(pose.torso_pitch);
    m.torso_pan_ramp.current = yaw;
    m.torso_pan_ramp.target = yaw;
    let tilt = if m.is_emplacement() {
        pitch
    } else {
        pitch / TORSO_TILT_PRESENTATION_SCALE
    };
    if m.is_emplacement() || !shut_down {
        m.torso_tilt_ramp.current = tilt;
        m.torso_tilt_ramp.target = tilt;
    }
    // **Its velocity, a tick's**, as the simulation keeps it: the lead
    // marker reads it (`lead_target`; ADR 0132), as do the particles'
    // drift. The wire's is a second's.
    m.motion_x.velocity = pose.velocity[0] / TICKS_PER_SECOND;
    m.motion_y.velocity = pose.velocity[1] / TICKS_PER_SECOND;
    m.motion_z.velocity = pose.velocity[2] / TICKS_PER_SECOND;
    let speed = (pose.velocity[0].powi(2) + pose.velocity[2].powi(2)).sqrt();
    // Backing up when the motion is against the legs' facing
    // (`MechState::forward`: x the sine, z the cosine).
    let (sin, cos) = m.heading_degrees.to_radians().sin_cos();
    m.reverse_direction = speed > 1.0 && pose.velocity[0] * sin + pose.velocity[2] * cos < 0.0;
    let throttle = throttle_for(m, speed / TICKS_PER_SECOND);
    m.throttle_ramp.current = throttle;
    m.throttle_ramp.target = throttle;
    for s in 0..SECTION_COUNT.min(8) {
        let code = (pose.visible_damage >> (2 * s)) & 3;
        let whole = m.undamaged[s];
        match code {
            2 => {
                m.destroyed_marks[s] = true;
                m.sections[s].internal = 0.0;
            }
            0 => {
                m.destroyed_marks[s] = false;
                m.sections[s] = whole;
            }
            _ => {
                m.destroyed_marks[s] = false;
                if m.sections[s].internal <= 0.0 {
                    m.sections[s].internal = 0.5 * whole.internal;
                }
            }
        }
    }
}

/// **What the server's state says of a puppet's death**
/// ([`mercs_sim::mission_runtime::presented::Told`]), for the
/// presentation's death: each section the visible damage calls destroyed
/// (code 2), dead, its wreck come apart ([`FLAG_SCATTERED`]), and coming
/// down faster than [`mercs_sim::mission_runtime::presented::DESCENDING`].
#[must_use]
pub fn told(pose: &mercs_net::interp::Pose) -> mercs_sim::mission_runtime::presented::Told {
    mercs_sim::mission_runtime::presented::Told {
        lost: std::array::from_fn(|s| s < 8 && (pose.visible_damage >> (2 * s)) & 3 == 2),
        destroyed: pose.flags & FLAG_DESTROYED != 0,
        scattered: pose.flags & FLAG_SCATTERED != 0,
        descending: pose.velocity[1] < -mercs_sim::mission_runtime::presented::DESCENDING,
    }
}

/// **What the player's own Mech says of its death** (ADR 0120, *The
/// player's own death*), read off the predicted Mech as [`told`] reads a
/// puppet's off the wire: each section the server's visible damage would
/// call destroyed (code 2: marked, or its structure gone, as
/// `mercs_server::world_view` codes it), dead, come apart, and coming down
/// faster than [`mercs_sim::mission_runtime::presented::DESCENDING`]. The
/// predicted Mech's damage is the server's exactly (`OwnDamage`, ADR 0117);
/// the copy's structure is the status's figures over it, rounded
/// ([`own_status`]), so it is not read here.
#[must_use]
pub fn own_told(m: &MechState) -> mercs_sim::mission_runtime::presented::Told {
    mercs_sim::mission_runtime::presented::Told {
        lost: std::array::from_fn(|s| m.destroyed_marks[s] || m.sections[s].internal <= 0.0),
        destroyed: m.destroyed,
        scattered: m.scattered,
        descending: m.motion_y.velocity * TICKS_PER_SECOND
            < -mercs_sim::mission_runtime::presented::DESCENDING,
    }
}

/// **The player's own Mech's death, presented as another's is**
/// (`presented::Deaths`, the copy's pilot 0, `id` his wire id): a section
/// newly lost throws its nodes, his death throws the centre torso's
/// cascade, his wreck come apart throws the rest. The copy's pilot 0 is
/// the predicted Mech written over it each step, so it has come apart
/// already when the server says so (`OwnMotion`'s flag), where a puppet
/// comes apart only by its presentation: on the step it is first told so,
/// the copy's flag is taken off for the presentation to throw it, which
/// sets it again. `apart`: whether it was told come apart at the last step.
pub fn present_own(
    deaths: &mut mercs_sim::mission_runtime::presented::Deaths,
    runtime: &mut MissionRuntime,
    id: u32,
    told: mercs_sim::mission_runtime::presented::Told,
    apart: &mut bool,
) -> mercs_sim::mission_runtime::presented::Shown {
    if told.scattered
        && !*apart
        && let Some(own) = runtime.pilots.first_mut()
    {
        own.mech.scattered = false;
    }
    *apart = told.scattered;
    deaths.present(runtime, id, told)
}

/// **A puppet's told state against the copy's, for the console**: the
/// sections the wire's visible damage calls lost (code 2) and damaged
/// (code 1), its flags; and of the copy, its sections marked destroyed,
/// its death and fall, whether its wreck came apart, and how many nodes its
/// section and scatter throw lists hold (ADR 0120's instrument).
#[must_use]
pub fn told_line(runtime: &MissionRuntime, at: Puppet, pose: &mercs_net::interp::Pose) -> String {
    let coded = |code: u16| -> Vec<usize> {
        (0..8)
            .filter(|s| (pose.visible_damage >> (2 * s)) & 3 == code)
            .collect()
    };
    let (mech, lists, scatter) = match at {
        Puppet::Pilot(p) => {
            let Some(pilot) = runtime.pilots.get(p) else {
                return String::from("not in the copy");
            };
            (
                &pilot.mech,
                pilot
                    .section_throws
                    .iter()
                    .map(Vec::len)
                    .collect::<Vec<_>>(),
                pilot.scatter_throws.len(),
            )
        }
        Puppet::Ai(i) => {
            let Some(actor) = runtime.ai.get(i) else {
                return String::from("not in the copy");
            };
            (
                &actor.mech,
                runtime
                    .section_throws
                    .get(actor.actor_index)
                    .map_or_else(Vec::new, |l| l.iter().map(Vec::len).collect()),
                runtime
                    .scatter_throws
                    .get(actor.actor_index)
                    .map_or(0, Vec::len),
            )
        }
    };
    let marked: Vec<usize> = (0..SECTION_COUNT)
        .filter(|&s| mech.destroyed_marks[s])
        .collect();
    format!(
        "lost {:?} damaged {:?} flags {:#04x}; the copy's {at:?}: marked {marked:?}, destroyed {}, fallen {}, scattered {}, throw lists {lists:?} nodes, scatter {scatter}, parts in flight {}",
        coded(2),
        coded(1),
        pose.flags,
        mech.destroyed,
        mech.fall.is_some(),
        mech.scattered,
        runtime.effects.parts().len()
    )
}

/// **Where an actor of the copy stands, published** as the simulation's
/// step publishes it (`MissionRuntime::publish_ai_positions` and
/// `publish_position`, private to it): its placement's place and heading,
/// and its world record's (`World::position`, the record's heading).
///
/// The target box and the lock's diamond round it, the target pane's range
/// and its camera, and the viewpoint camera on another actor read the world
/// record, not the Mech; the copy is never stepped, so nothing else writes
/// it, and every one of them stood where the actor started while its Mech
/// walked away (the owner's flight of 2026-11-01). The radar reads the Mech.
pub fn publish(runtime: &mut MissionRuntime, at: Puppet) {
    let found = match at {
        Puppet::Pilot(p) => runtime.pilots.get(p).and_then(|pilot| {
            pilot
                .actor_index
                .map(|index| (index, pilot.mech.position, pilot.mech.heading_degrees))
        }),
        Puppet::Ai(i) => runtime.ai.get(i).map(|actor| {
            (
                actor.actor_index,
                actor.mech.position,
                actor.mech.heading_degrees,
            )
        }),
    };
    let Some((index, position, heading)) = found else {
        return;
    };
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = position.x;
        placement.y = position.y;
        placement.z = position.z;
        placement.heading_degrees = heading;
    }
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, position);
        if let Some(record) = runtime.world.actors.get_mut(i32::from(handle.slot())) {
            record.heading_degrees = heading;
        }
    }
}

/// **A fallen puppet toppled `ticks` ticks**, as the simulation topples a
/// Mech whose fall has begun (`MechState::topple`, the fall's own update,
/// over the copy's ground): forward from upright until a body node meets
/// the ground. Whether it landed this time (the crash's sound, which the
/// caller makes heard where it lies). Nothing for a puppet with no fall.
pub fn topple(runtime: &mut MissionRuntime, at: Puppet, ticks: u32) -> Option<Vector3> {
    let support = &runtime.support;
    let mech = match at {
        Puppet::Pilot(p) => runtime.pilots.get_mut(p).map(|pilot| &mut pilot.mech),
        Puppet::Ai(i) => runtime.ai.get_mut(i).map(|actor| &mut actor.mech),
    }?;
    // No fall, nothing to topple.
    mech.fall?;
    let mut landed = false;
    for _ in 0..ticks {
        mech.topple(1, |at| support.height_at(at.x, at.z, at.y));
        landed |= std::mem::take(&mut mech.crash_pending);
    }
    landed.then_some(mech.position)
}

/// **An actor the snapshots do not name**: parked out of sight
/// ([`PARKED_Y`]), standing still.
pub fn park(m: &mut MechState) {
    m.position.y = PARKED_Y;
    m.integrated_position.y = PARKED_Y;
    m.throttle_ramp.current = 0.0;
    m.throttle_ramp.target = 0.0;
    m.jets_firing = false;
    m.motion_x.velocity = 0.0;
    m.motion_y.velocity = 0.0;
    m.motion_z.velocity = 0.0;
}

/// **Another pilot's world actor carries his reactor's lifecycle bits as
/// the server's does** (ADR 0132): `0x0010`, the power-down bit, while the
/// snapshot calls him shut down or he is parked, and `0x2000`, the power
/// bit, while it does not. The server's step writes them on every Mech
/// (`mercs_sim::mission_runtime::step_lifecycle_flags`: its spawn's
/// power-down bit goes when the reactor first runs); the copy is never
/// stepped, so every other pilot kept his spawn's `0x0010` and the radar's
/// actor loop (`0x1004FF76`, which passes `0x0016`) showed none of them
/// (the owner's flight of `0083b769`: no bot on his radar). A shut-down
/// pilot leaves the radar as he does on the server's, and a parked one,
/// whom no snapshot names, is not shown where he was last seen. The
/// silent bits (`MissionRuntime::set_pilot_silent`) are left as they are.
/// **An AI actor takes `0x0010` as the server's carries it**
/// ([`FLAG_DORMANT`]): its state machine writes it there (dormant in
/// `shutdown` or `dead`), and the copy, which never steps the AI, kept the
/// spawn's on every AI actor, so a net game on a campaign scene showed
/// none of the AI on the radar (`bet1scn1`: one of three awake on the
/// server's, none on the client's). One no snapshot names takes it too.
/// Nothing for the player's own Mech.
pub fn lifecycle(runtime: &mut MissionRuntime, at: Puppet, pose: Option<&mercs_net::interp::Pose>) {
    use mercs_sim::sensors::ContactFlags;
    let p = match at {
        Puppet::Pilot(p) => p,
        Puppet::Ai(i) => {
            let Some(handle) = runtime
                .ai
                .get(i)
                .and_then(|actor| runtime.actor_handles.get(actor.actor_index))
                .copied()
                .flatten()
            else {
                return;
            };
            let Some(flags) = runtime.world.flags(handle) else {
                return;
            };
            let down = ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED;
            let dormant = pose.is_none_or(|pose| pose.flags & FLAG_DORMANT != 0);
            let flags = if dormant {
                flags.union(down)
            } else {
                flags.without(down)
            };
            runtime.world.set_flags(handle, flags);
            return;
        }
    };
    if p == 0 {
        return;
    }
    let Some(handle) = runtime
        .pilots
        .get(p)
        .and_then(|pilot| pilot.actor_index)
        .and_then(|index| runtime.actor_handles.get(index).copied().flatten())
    else {
        return;
    };
    let Some(flags) = runtime.world.flags(handle) else {
        return;
    };
    let down = ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED;
    let power = ContactFlags::ACTOR_POWER_REGION;
    let running = pose.is_some_and(|pose| pose.flags & FLAG_SHUT_DOWN == 0);
    let flags = if running {
        flags.without(down).union(power)
    } else {
        flags.without(power).union(down)
    };
    runtime.world.set_flags(handle, flags);
}

/// **Where `other` stands from `own`'s eye line**: metres away, and
/// degrees off the way the torso faces (the legs' heading and the torso's
/// yaw; positive to the right), for the line a second's "in view".
#[must_use]
pub fn bearing(own: &MechState, other: &MechState) -> (f32, f32) {
    bearing_to(own, other.position)
}

/// [`bearing`] to a point: its distance in metres, and how far off the
/// torso's facing it stands, degrees.
#[must_use]
pub fn bearing_to(own: &MechState, at: mercs_sim::movement::Vector3) -> (f32, f32) {
    let dx = at.x - own.position.x;
    let dz = at.z - own.position.z;
    let metres = (dx * dx + dz * dz).sqrt() / 100.0;
    let facing = own.heading_degrees + own.torso_articulation().yaw;
    let off = signed_degrees((dx.atan2(dz).to_degrees() - facing).to_radians());
    (metres, off)
}

/// Whether the copy's actor is parked.
#[cfg(test)]
#[must_use]
pub fn parked(m: &MechState) -> bool {
    m.position.y <= PARKED_Y
}

/// **The player's missile lock as the server sent it**
/// ([`mercs_net::msg::OwnLock`]): what the HUD's lock reticle and its
/// progress read, and what the prediction is told.
#[must_use]
pub fn lock_of(own: &mercs_net::msg::OwnLock) -> mercs_sim::target_lock::TargetLock {
    mercs_sim::target_lock::TargetLock {
        dwell_ticks: i32::from(own.dwell_ticks),
        acquiring: own.acquiring,
        locked: own.locked,
        in_cone: own.in_cone,
    }
}

/// **The AI actors holding a missile lock on him, as the server says**
/// (`OwnStatus::locked_on_by`, ADR 0117): each such puppet's lock made and
/// its persistent target his Mech, every other AI puppet's lock cleared, so
/// the copy's `MissionRuntime::ai_locked_on_player`, which the Enhanced
/// HUD's LOCKED ON warning reads, names them. Nothing else on the copy
/// reads an AI's lock or its persistent target.
pub fn locked_on(runtime: &mut MissionRuntime, table: &BTreeMap<ActorId, Puppet>, by: &[ActorId]) {
    let his = u16::try_from(runtime.shot_source(0)).unwrap_or(u16::MAX);
    for (id, &at) in table {
        if let Puppet::Ai(i) = at
            && let Some(actor) = runtime.ai.get_mut(i)
        {
            actor.missile_locked = by.contains(id);
            if actor.missile_locked {
                actor.rules.targets.persistent = his;
            }
        }
    }
}

/// **The player's own figures, as the server sent them**, over the
/// predicted Mech: heat, rounds per bin, armour front and rear and
/// structure per section, and each weapon's cycle (ready, firing, or the
/// share of its recycle done).
pub fn own_status(m: &mut MechState, own: &OwnStatus) {
    figures(
        m,
        own.heat,
        &own.ammo,
        &own.armour,
        &own.internal,
        &own.weapon_cycles,
        true,
    );
}

/// **The figures of the pilot a co-op spectator watches** (ADR 0222 §8,
/// §11), on that pilot's Mech in the copy, so his HUD reads as his own.
pub fn watched_status(m: &mut MechState, watched: &mercs_net::msg::WatchedStatus) {
    // A puppet is never stepped, so its reactor reads off: the watched
    // pilot's runs (his cockpit and HUD lit, not the start-up's dark).
    m.power.state = mercs_sim::movement::power::RUNNING;
    figures(
        m,
        watched.heat,
        &watched.ammo,
        &watched.armour,
        &watched.internal,
        &watched.weapon_cycles,
        false,
    );
}

/// A cockpit's figures as the server told them: heat, rounds, armour front
/// then rear, internal structure, each weapon's cycle.
fn figures(
    m: &mut MechState,
    heat: u16,
    ammo: &[u16],
    armour: &[u16],
    internal: &[u16],
    weapon_cycles: &[u8],
    predicted: bool,
) {
    m.heat.current = f32::from(heat);
    for (bin, rounds) in m.ammunition.iter_mut().zip(ammo) {
        // The predictor reconciles bins from OwnDamage and steps them
        // forward. Mixing an older bin with its newer pending rounds can
        // increase the displayed count on fire. A spectator has no prediction.
        if predicted
            && m.slots
                .iter()
                .any(|s| s.rounds_a_unit > 1 && s.mount.catalog_index == Some(bin.class_index))
        {
            continue;
        }
        bin.rounds = i32::from(*rounds);
    }
    let n = m.sections.len();
    for (s, section) in m.sections.iter_mut().enumerate() {
        if let Some(front) = armour.get(s) {
            section.front_armor = f32::from(*front);
        }
        if let Some(rear) = armour.get(n + s) {
            section.rear_armor = f32::from(*rear);
        }
        if let Some(value) = internal.get(s) {
            section.internal = f32::from(*value);
        }
    }
    let ticks = m.ticks;
    for (slot, cycle) in m.slots.iter_mut().zip(weapon_cycles) {
        match *cycle {
            255 => slot.phase = SlotPhase::Ready,
            0 => slot.phase = SlotPhase::Firing,
            share => {
                slot.phase = SlotPhase::Recycling;
                let done = f32::from(share) / 255.0 * slot.mount.class.recycle_ticks as f32;
                slot.recycle_started = ticks - done.round() as i32;
            }
        }
    }
}

/// **The locked target's sections, as its pane says them**: each
/// section's armour and structure the pane's share of the undamaged figure.
pub fn pane(m: &mut MechState, pane: &TargetStatus) {
    for s in 0..m.sections.len() {
        let whole = m.undamaged[s];
        if let Some(a) = pane.armour.get(s) {
            let share = f32::from(*a) / 255.0;
            m.sections[s].front_armor = whole.front_armor * share;
            m.sections[s].rear_armor = whole.rear_armor * share;
        }
        if let Some(i) = pane.internal.get(s) {
            m.sections[s].internal = whole.internal * f32::from(*i) / 255.0;
        }
    }
}

/// The input that carries `a`, every axis's bits as they are (the bot's
/// `mercs_server::convert::input_of`, field for field).
#[must_use]
pub fn input_of(a: &ActionState) -> InputState {
    InputState {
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
        group_grid: a.group_grid,
    }
}

/// The actions `i` carries (the bot's `actions_of`).
#[must_use]
pub fn actions_of(i: &InputState) -> ActionState {
    ActionState {
        throttle: i.throttle,
        reverse: i.reverse,
        turn: i.turn,
        torso_pan: i.torso_pan,
        torso_tilt: i.torso_tilt,
        // The sideways demand (protocol 30, item 30, `RULE` 143).
        strafe: i.strafe,
        jump: i.jump,
        fire: i.fire,
        fire_group: i.fire_group,
        // Every held group key (protocol 30, item 32): a net game under
        // Enhanced flies `RULE` 137's keys together (ADR 0272).
        fire_groups: i.fire_groups,
        fire_all: i.fire_all,
        fire_current_group: i.fire_current_group,
        next_weapon_group: i.next_weapon_group,
        toggle_group_fire: i.toggle_group_fire,
        assign_weapon_group: i.assign_weapon_group,
        jump_left: i.jump_left,
        jump_right: i.jump_right,
        jump_forward: i.jump_forward,
        jump_backward: i.jump_backward,
        feet_to_torso: i.feet_to_torso,
        toggle_masc: i.toggle_masc,
        // The weapon grid's presses (protocol 30, item 29, `RULE` 142).
        group_grid: i.group_grid,
    }
}

/// The order that carries a session's input (the bot's `order_of`); `None`
/// for the effects' viewer, the client's own presentation, and for a number
/// too large for the wire.
#[must_use]
pub fn order_of(input: SimInput) -> Option<Order> {
    use Order as O;
    use SimInput as S;
    Some(match input {
        S::SelectWeapon(slot) => O::SelectWeapon(match slot {
            Some(s) => Some(u32::try_from(s).ok()?),
            None => None,
        }),
        S::TargetNearest => O::TargetNearest,
        S::TargetNext => O::TargetNext,
        S::TargetPrevious => O::TargetPrevious,
        S::TargetAtReticle => O::TargetAtReticle,
        S::TargetFriendly => O::TargetFriendly,
        S::ClearTarget => O::ClearTarget,
        S::Inspect => O::Inspect,
        S::NavPoint { forward } => O::NavPoint { forward },
        S::Autopilot => O::Autopilot,
        S::PowerToggle => O::PowerToggle,
        S::ShutdownOverride => O::ShutdownOverride,
        S::JettisonAmmo => O::JettisonAmmo,
        S::Eject => O::Eject,
        S::AddressPoint(a) => O::AddressPoint(a),
        S::IssueOrder { addressee, command } => O::IssueOrder {
            addressee,
            command: u32::try_from(command).ok()?,
        },
        S::ChangeFormation(f) => O::ChangeFormation(u32::try_from(f).ok()?),
        S::Viewer(_) => return None,
        S::Regenerate => O::Regenerate,
        S::ToggleAms => O::ToggleAms,
    })
}

/// The session's input an order carries (the bot's `sim_input_of`).
#[must_use]
pub fn sim_input_of(order: Order) -> Option<SimInput> {
    use Order as O;
    use SimInput as S;
    Some(match order {
        O::SelectWeapon(slot) => S::SelectWeapon(match slot {
            Some(s) => Some(usize::try_from(s).ok()?),
            None => None,
        }),
        O::TargetNearest => S::TargetNearest,
        O::TargetNext => S::TargetNext,
        O::TargetPrevious => S::TargetPrevious,
        O::TargetAtReticle => S::TargetAtReticle,
        O::TargetFriendly => S::TargetFriendly,
        O::ClearTarget => S::ClearTarget,
        O::Inspect => S::Inspect,
        O::NavPoint { forward } => S::NavPoint { forward },
        O::Autopilot => S::Autopilot,
        O::PowerToggle => S::PowerToggle,
        O::ShutdownOverride => S::ShutdownOverride,
        O::JettisonAmmo => S::JettisonAmmo,
        O::Eject => S::Eject,
        O::AddressPoint(a) => S::AddressPoint(a),
        O::IssueOrder { addressee, command } => S::IssueOrder {
            addressee,
            command: usize::try_from(command).ok()?,
        },
        O::ChangeFormation(f) => S::ChangeFormation(usize::try_from(f).ok()?),
        O::Regenerate => S::Regenerate,
        O::ToggleAms => S::ToggleAms,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mercs_net::interp::Pose;

    /// A walking Mech as far as the posing needs: movement 6, each section
    /// 20 front, 10 rear, 12 structure.
    fn mech() -> MechState {
        use mercs_sim::damage::SectionDurability;
        use mercs_sim::mech::ChassisSpec;
        let spec = ChassisSpec {
            tonnage: 50,
            movement: 6,
            jump: 0,
            base_cooling: 10,
            actor_class: 0,
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 760.0,
            rest_height: 0.0,
            model_floor: 0.0,
            wreck_floor: 0.0,
            sections: [SectionDurability {
                front_armor: 20.0,
                rear_armor: 10.0,
                internal: 12.0,
            }; SECTION_COUNT],
            ammunition: Vec::new(),
            weapons: Vec::new(),
            critical_slots: Default::default(),
            section_metadata: [0; SECTION_COUNT],
            durability_scale: 1.0,
            armour_multiplier: 1.0,
        };
        MechState::new(spec, mercs_sim::movement::ClassicGravity::default())
    }

    /// A pose standing still at the origin, facing north.
    fn still() -> Pose {
        Pose {
            class: 0,
            position: [0.0; 3],
            velocity: [0.0; 3],
            heading: 0.0,
            torso_yaw: 0.0,
            torso_pitch: 0.0,
            phase: 0.0,
            flags: 0,
            visible_damage: 0,
        }
    }

    /// A puppet stands where its pose says, faces its heading, turns its
    /// torso and shows its visible damage; nothing of the copy's own
    /// figures survives a section the server calls destroyed or intact.
    #[test]
    fn a_puppet_takes_its_pose_and_its_visible_damage() {
        let mut m = mech();
        m.sections[2].internal = 3.0;
        let pose = Pose {
            position: [1_234.0, -56.0, 7_890.0],
            velocity: [0.0; 3],
            heading: 270f32.to_radians(),
            torso_yaw: 350f32.to_radians(),
            torso_pitch: 10f32.to_radians(),
            flags: FLAG_JETS,
            // Section 0 destroyed, 1 damaged, 2 intact.
            visible_damage: 0b01_10,
            ..still()
        };
        super::pose(&mut m, &pose);
        assert_eq!(
            (m.position.x, m.position.y, m.position.z),
            (1_234.0, -56.0, 7_890.0)
        );
        assert!(
            (m.heading_degrees - -90.0).abs() < 1e-3,
            "{}",
            m.heading_degrees
        );
        let torso = m.torso_articulation();
        assert!((torso.yaw - -10.0).abs() < 1e-3, "{}", torso.yaw);
        assert!((torso.pitch - 10.0).abs() < 1e-3, "{}", torso.pitch);
        assert!(m.jets_firing && !m.destroyed && !m.heat.shut_down);
        assert!(m.destroyed_marks[0] && m.sections[0].internal == 0.0);
        assert!(!m.destroyed_marks[1] && m.sections[1].internal > 0.0);
        assert_eq!(m.sections[2].internal, 12.0);
        // Destroyed and shut down at the next snapshot.
        let pose = Pose {
            flags: FLAG_DESTROYED | FLAG_SHUT_DOWN,
            ..pose
        };
        super::pose(&mut m, &pose);
        assert!(m.destroyed && m.heat.shut_down && !m.jets_firing);
    }

    /// The walk cycle's speed follows the snapshot's velocity: standing
    /// still is no throttle, and a faster puppet a higher one.
    #[test]
    fn a_puppets_stride_follows_its_velocity() {
        let mut m = mech();
        let standing = still();
        super::pose(&mut m, &standing);
        assert_eq!(m.throttle_ramp.current, 0.0);
        let full = {
            m.throttle_ramp.current = 1.0;
            m.commanded_speed().abs() * TICKS_PER_SECOND
        };
        assert!(full > 0.0, "the test Mech moves");
        let walking = Pose {
            velocity: [0.3 * full, 0.0, 0.0],
            ..still()
        };
        super::pose(&mut m, &walking);
        let slow = m.throttle_ramp.current;
        let speed = m.commanded_speed().abs() * TICKS_PER_SECOND;
        assert!(
            (speed - 0.3 * full).abs() < 0.01 * full,
            "{speed} of {full}"
        );
        let running = Pose {
            velocity: [0.0, 0.0, 0.9 * full],
            ..still()
        };
        super::pose(&mut m, &running);
        assert!(m.throttle_ramp.current > slow);
    }

    /// **A copy holding the player at the origin and two other actors**, a
    /// Mech and a vehicle 100 m north, each in the world's records as a
    /// mission assembles them: what the HUD and the cockpit read.
    pub(crate) fn copy() -> MissionRuntime {
        copy_under(stand_ins())
    }

    /// [`copy`] with the ground relief's rule on, for a relief of the
    /// test's own to be installed.
    pub(crate) fn copy_for_relief() -> MissionRuntime {
        copy_under(mercs_sim::mission_runtime::StandIns {
            ground_relief: true,
            ..stand_ins()
        })
    }

    fn copy_under(stand_ins: mercs_sim::mission_runtime::StandIns) -> MissionRuntime {
        use mercs_sim::ai::ActorAllegiance;
        use mercs_sim::formation::MemberPlacement;
        use mercs_sim::sensors::ContactFlags;
        use mercs_sim::world::{ActorObject, World};
        let mut world = World::new();
        let (mut actors, mut handles) = (Vec::new(), Vec::new());
        let mut ai = Vec::new();
        for (index, x) in [0.0f32, -1_000.0, 1_000.0].into_iter().enumerate() {
            let position = Vector3 {
                x,
                y: 0.0,
                z: if index == 0 { 0.0 } else { 10_000.0 },
            };
            let handle = world
                .push_actor(ActorObject {
                    position,
                    flags: ContactFlags::LOCAL_PLAYER_CONTACT,
                    group: index as u32,
                    allegiance: Some(if index == 0 {
                        ActorAllegiance::PlayerAligned
                    } else {
                        ActorAllegiance::Opposing
                    }),
                    group_leader_is_player: index == 0,
                    is_player: index == 0,
                    chassis_extent: 400.0,
                    ai_state: 0,
                    working_target: 0,
                    heading_degrees: 0.0,
                    present: true,
                    discovered_by: 0,
                })
                .expect("the actor fits");
            actors.push(MemberPlacement {
                x: position.x,
                y: position.y,
                z: position.z,
                heading_degrees: 0.0,
            });
            handles.push(Some(handle));
            if index > 0 {
                let mut m = mech();
                // The second a vehicle (raw class 2), as a tank is.
                m.spec.actor_class = if index == 1 { 1 } else { 2 };
                m.position = position;
                ai.push(mercs_sim::mission_runtime::AiActor::new(m, 1, index));
            }
        }
        let mut runtime = MissionRuntime::new(
            mech(),
            mercs_sim::movement::ClassicGravity::default(),
            mercs_sim::projectiles::ProjectilePool::new(),
            mercs_sim::mission::MissionState::new(
                mercs_sim::mission::MissionSpec { stars: Vec::new() },
                0,
            ),
            actors,
            world,
            handles,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            stand_ins,
        );
        runtime.pilots[0].actor_index = Some(0);
        runtime.ai = ai;
        runtime
    }

    /// The stand-ins a hand-built copy runs under (the integration tests').
    fn stand_ins() -> mercs_sim::mission_runtime::StandIns {
        use mercs_sim::mission_runtime as r;
        r::StandIns {
            target_radius: 3_000.0,
            target_range: 10_000.0,
            destruction_threshold: 40.0,
            player_actor: 0,
            muzzle_height: 800.0,
            stand_in_actor: None,
            ai_circle_strafe: false,
            leg_loss: r::LegLoss::TwoStage,
            facing_heading: r::FacingHeading::Torso,
            durability_scale: 1.0,
            difficulty: None,
            place_player_at_spawn: true,
            spawn_fall_is_harmless: false,
            convergence: mercs_sim::convergence::Convergence::Classic,
            convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
            heat_override_penalty: r::HeatOverridePenalty::CentreTorso,
            heat_override_share: r::OVERRIDE_STRUCTURE_SHARE,
            ai_needs_line_of_fire: false,
            ai_clears_wrecks: false,
            flyers_give_way: false,
            ground_relief: false,
            reticle_takes_first_press: false,
            lock_with_any_launcher: false,
            lock_needs_sight: false,
            narc_plants_beacon: true,
            group_volleys: true,
        }
    }

    /// **Every reader of a puppet's place follows it as it moves** (the
    /// owner's flight of 2026-11-01: the target boxes stood where the Mechs
    /// and vehicles started). A Mech and a vehicle walk 50 m east and 30 m
    /// on from where they were assembled, posed and published as each
    /// presentation step does it; the lock is on each in turn. The target
    /// box, the lock's diamond, the pane's range and its camera read the
    /// world record (`World::position`, the box through
    /// `Client::target_centre`), the radar the Mech, the viewpoint camera
    /// the record's place and heading.
    #[test]
    fn every_reader_of_a_puppets_place_follows_it() {
        let mut runtime = copy();
        let table = table(&runtime);
        assert_eq!(table.len(), 3, "{table:?}");
        for i in 0..2 {
            let at = Puppet::Ai(i);
            let handle = runtime.actor_handles[runtime.ai[i].actor_index].expect("a handle");
            let start = runtime.ai[i].mech.position;
            let moved = Pose {
                position: [
                    f64::from(start.x) + 5_000.0,
                    0.0,
                    f64::from(start.z) + 3_000.0,
                ],
                heading: 90f32.to_radians(),
                ..still()
            };
            pose(mech_mut(&mut runtime, at).expect("the puppet"), &moved);
            for &each in table.values() {
                publish(&mut runtime, each);
            }
            let now = Vector3 {
                x: start.x + 5_000.0,
                y: 0.0,
                z: start.z + 3_000.0,
            };
            // The target box, its diamond, the pane's range and camera.
            runtime.pilots[0].lock = Some(handle);
            assert_eq!(runtime.hud_target(), Some(handle));
            assert_eq!(runtime.world.position(handle), Some(now), "puppet {i}");
            // The placement and the viewpoint's record.
            let placed = runtime.actors[runtime.ai[i].actor_index];
            assert_eq!(
                (placed.x, placed.z, placed.heading_degrees),
                (now.x, now.z, 90.0)
            );
            let record = runtime
                .world
                .actors
                .get(i32::from(handle.slot()))
                .expect("a record");
            assert_eq!(record.heading_degrees, 90.0);
            // The radar's contact, in the legs' frame of a player facing
            // north: the puppet's offset, east to the player's right.
            let contacts = mercs_app::hud::contacts(&runtime, Some(handle), true);
            let contact = contacts
                .iter()
                .flatten()
                .find(|c| c.id == handle.0)
                .expect("on the radar");
            let (east, north) = mercs_app::hud::radar_frame(
                Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
                now.x,
                now.z,
            );
            assert!(contact.is_target);
            assert!(
                (contact.east - east).abs() < 1e-3 && (contact.north - north).abs() < 1e-3,
                "{contact:?} against {east} {north}"
            );
        }
        // The player's own record follows his Mech too.
        runtime.pilots[0].mech.position.x = 2_500.0;
        publish(&mut runtime, Puppet::Pilot(0));
        let own = runtime.actor_handles[0].expect("the player's handle");
        assert_eq!(runtime.world.position(own).map(|p| p.x), Some(2_500.0));
    }

    /// A parked actor is far below the ground and stands still.
    #[test]
    fn an_actor_out_of_the_picture_is_parked() {
        let mut m = mech();
        m.throttle_ramp.current = 0.7;
        park(&mut m);
        assert!(parked(&m));
        assert_eq!(m.throttle_ramp.current, 0.0);
    }

    /// **The lead marker leads another pilot** (ADR 0132): his Mech is the
    /// lead's target as an AI actor's is, posed with the snapshot's velocity
    /// as a tick's, so a lead is predicted; parked, he stands still.
    #[test]
    fn the_lead_marker_leads_another_pilot_by_his_velocity() {
        let mut runtime = copy();
        runtime.ai.remove(0);
        let mut other = mercs_sim::mission_runtime::Pilot::new(mech());
        other.actor_index = Some(1);
        runtime.pilots.push(other);
        let handle = runtime.actor_handles[1].expect("pilot 1's handle");
        let tank = runtime.actor_handles[2].expect("the tank's handle");
        let at = Vector3 {
            x: -1_000.0,
            y: 0.0,
            z: 10_000.0,
        };
        let walking = Pose {
            position: [f64::from(at.x), 0.0, f64::from(at.z)],
            velocity: [TICKS_PER_SECOND * 20.0, 0.0, 0.0],
            ..still()
        };
        pose(&mut runtime.pilots[1].mech, &walking);
        let led = crate::lead_target(&runtime, handle).expect("a pilot is led");
        assert!(
            (led.motion_x.velocity - 20.0).abs() < 1e-3,
            "a tick's velocity"
        );
        assert_eq!((led.motion_y.velocity, led.motion_z.velocity), (0.0, 0.0));
        let velocity = Vector3 {
            x: led.motion_x.velocity,
            y: led.motion_y.velocity,
            z: led.motion_z.velocity,
        };
        let point = mercs_sim::lead::predict(
            runtime.pilots[0].mech.position,
            led.position,
            velocity,
            300.0,
            2_000,
            1,
        )
        .expect("a lead ahead of him");
        assert!(point.x > at.x, "{point:?} leads him east");
        // An AI actor is still the AI's Mech; the player's own is not led.
        let ai = crate::lead_target(&runtime, tank).expect("the tank is led");
        assert!(std::ptr::eq(ai, &runtime.ai[0].mech));
        let own = runtime.actor_handles[0].expect("the player's handle");
        assert!(crate::lead_target(&runtime, own).is_none());
        park(&mut runtime.pilots[1].mech);
        assert_eq!(runtime.pilots[1].mech.motion_x.velocity, 0.0);
    }

    /// **Another pilot walking up a slope is led by the climb the server
    /// measured** (`RULE` 115, ADR 0236): the wire's velocity is his
    /// position's change over the server's step, so a walker's carries the
    /// ground's rise the server's seeker leads him by; posed, he is not
    /// standing on this copy's ground, and his lead (a drawn missile's,
    /// `net_shots::seek_of`, and the HUD's marker) is that velocity under
    /// either rule.
    #[test]
    fn another_pilot_climbing_a_slope_is_led_by_the_climb_the_server_measured() {
        use mercs_sim::lead_rise::LeadRise;
        let mut runtime = copy();
        runtime.ai.remove(0);
        let mut other = mercs_sim::mission_runtime::Pilot::new(mech());
        other.actor_index = Some(1);
        runtime.pilots.push(other);
        let handle = runtime.actor_handles[1].expect("pilot 1's handle");
        let rise = 6.0 * 35f32.to_radians().tan();
        let climbing = Pose {
            position: [0.0, 0.0, 10_000.0],
            velocity: [0.0, TICKS_PER_SECOND * rise, TICKS_PER_SECOND * 6.0],
            ..still()
        };
        pose(&mut runtime.pilots[1].mech, &climbing);
        for rule in [LeadRise::Level, LeadRise::Ground] {
            runtime.lead_rise = rule;
            let led = runtime
                .seek_velocity(u32::from(handle.0))
                .expect("a pilot is led");
            assert!(
                (led.y - rise).abs() < 1e-3 && (led.z - 6.0).abs() < 1e-3,
                "{rule:?}: {led:?}"
            );
            let m = crate::lead_target(&runtime, handle).expect("a pilot is led");
            assert_eq!(runtime.lead_velocity(m), led, "the marker's is the same");
        }
    }

    /// **Another pilot is on the radar while his reactor runs** (ADR 0132):
    /// built as the copy builds him, with his spawn's power-down bit, the
    /// radar passes him; posed running he is shown, shut down or parked he
    /// is not, and silent he is not whatever his pose. An AI actor takes
    /// the server's power-down bit, a reactor's state aside; the player's
    /// own bits are left alone.
    #[test]
    fn another_pilot_is_on_the_radar_while_his_reactor_runs() {
        use mercs_sim::sensors::ContactFlags;
        let mut runtime = copy();
        runtime.world.multiplayer = true;
        // The first AI actor's world actor becomes pilot 1's.
        runtime.ai.remove(0);
        let mut other = mercs_sim::mission_runtime::Pilot::new(mech());
        other.actor_index = Some(1);
        other.mech.position = runtime
            .world
            .position(runtime.actor_handles[1].expect("a handle"))
            .expect("a place");
        runtime.pilots.push(other);
        let handle = runtime.actor_handles[1].expect("pilot 1's handle");
        let tank = runtime.actor_handles[2].expect("the tank's handle");
        let spawned = ContactFlags(0x0410);
        runtime.world.set_flags(handle, spawned);
        runtime.world.set_flags(tank, spawned);
        let on_radar = |runtime: &MissionRuntime| {
            mercs_app::hud::contacts(runtime, None, false)
                .iter()
                .flatten()
                .any(|c| c.id == handle.0)
        };
        assert!(!on_radar(&runtime), "the spawn's power-down bit hides him");

        let running = still();
        let shut_down = Pose {
            flags: FLAG_SHUT_DOWN,
            ..still()
        };
        lifecycle(&mut runtime, Puppet::Pilot(1), Some(&running));
        assert!(on_radar(&runtime), "running, he is on the radar");
        assert_eq!(runtime.world.flags(handle), Some(ContactFlags(0x2400)));
        lifecycle(&mut runtime, Puppet::Pilot(1), Some(&shut_down));
        assert!(!on_radar(&runtime), "shut down, he is not");
        assert_eq!(runtime.world.flags(handle), Some(spawned));
        lifecycle(&mut runtime, Puppet::Pilot(1), Some(&running));
        lifecycle(&mut runtime, Puppet::Pilot(1), None);
        assert!(!on_radar(&runtime), "parked, he is not");

        lifecycle(&mut runtime, Puppet::Pilot(1), Some(&running));
        assert!(runtime.set_pilot_silent(1, true));
        lifecycle(&mut runtime, Puppet::Pilot(1), Some(&running));
        assert!(!on_radar(&runtime), "silent, he is not");
        assert!(runtime.set_pilot_silent(1, false));
        assert!(on_radar(&runtime), "heard again, he is");

        // An AI actor: the server's power-down bit, whatever the pose's
        // reactor says; dormant or unnamed, off the radar.
        let tank_on_radar = |runtime: &MissionRuntime| {
            mercs_app::hud::contacts(runtime, None, false)
                .iter()
                .flatten()
                .any(|c| c.id == tank.0)
        };
        assert!(
            !tank_on_radar(&runtime),
            "the spawn's power-down bit hides it"
        );
        let awake_shut_down = Pose {
            flags: FLAG_SHUT_DOWN,
            ..still()
        };
        lifecycle(&mut runtime, Puppet::Ai(0), Some(&awake_shut_down));
        assert_eq!(runtime.world.flags(tank), Some(ContactFlags(0x0400)));
        assert!(
            tank_on_radar(&runtime),
            "awake on the server's, on the radar"
        );
        let dormant = Pose {
            flags: FLAG_DORMANT,
            ..still()
        };
        lifecycle(&mut runtime, Puppet::Ai(0), Some(&dormant));
        assert_eq!(runtime.world.flags(tank), Some(spawned));
        assert!(!tank_on_radar(&runtime), "dormant on the server's, not");
        lifecycle(&mut runtime, Puppet::Ai(0), Some(&running));
        lifecycle(&mut runtime, Puppet::Ai(0), None);
        assert!(!tank_on_radar(&runtime), "unnamed, not");

        // The player's own are not written.
        let own = runtime.actor_handles[0].expect("the player's handle");
        let own_flags = runtime.world.flags(own);
        lifecycle(&mut runtime, Puppet::Pilot(0), Some(&running));
        assert_eq!(runtime.world.flags(own), own_flags);
    }

    /// The player's own heat, rounds, armour, structure and cycles are the
    /// server's figures.
    #[test]
    fn the_players_own_figures_are_the_servers() {
        let mut m = mech();
        m.ammunition = vec![
            mercs_sim::ammunition::Bin {
                class_index: 0,
                rounds: 0,
            };
            2
        ];
        let own = OwnStatus {
            heat: 431,
            ammo: vec![7, 0],
            weapon_cycles: Vec::new(),
            armour: (0..2 * SECTION_COUNT as u16).collect(),
            internal: vec![5; SECTION_COUNT],
            motion: None,
            ending: mercs_net::msg::PilotEnding::Flying,
            lock: mercs_net::msg::OwnLock::default(),
            damage: mercs_net::damage::OwnDamage::default(),
            locked_on_by: Vec::new(),
            groups: mercs_net::msg::OwnGroups::default(),
        };
        own_status(&mut m, &own);
        assert_eq!(m.heat.current, 431.0);
        assert_eq!(m.ammunition[0].rounds, 7);
        assert_eq!(m.ammunition[1].rounds, 0);
        assert_eq!(m.sections[1].front_armor, 1.0);
        assert_eq!(m.sections[1].rear_armor, (SECTION_COUNT + 1) as f32);
        assert_eq!(m.sections[3].internal, 5.0);

        let index = mercs_sim::weapon_catalog::index_of("MGun").unwrap();
        let slot = mercs_sim::weapons::WeaponSlot::new(mercs_sim::weapons::WeaponMount {
            catalog_index: Some(index),
            group: 0,
            location: None,
            original_location: None,
            class: mercs_sim::weapon_catalog::CATALOG[index as usize].class,
            equipment_code: 0,
        });
        m.slots.push(slot);
        m.ammunition[0].class_index = index;
        m.ammunition[0].rounds = 6;
        own_status(&mut m, &own);
        assert_eq!(m.ammunition[0].rounds, 7, "Classic uses server units");
        let slot = m.slots.last_mut().unwrap();
        slot.rounds_a_unit = 3;
        slot.rounds_owed = 2;
        m.ammunition[0].rounds = 6;
        own_status(&mut m, &own);
        assert_eq!(m.ammunition[0].rounds, 6);
        figures(&mut m, own.heat, &own.ammo, &[], &[], &[], false);
        assert_eq!(m.ammunition[0].rounds, 7);
    }

    // Synthetic 0239cac14 flight. Hold through the second Classic cycle,
    // then release. Pending rounds still leave after the release.
    #[test]
    fn classic_139_replays_its_original_ticks() {
        use mercs_campaign::ruleset::Ruleset;
        use mercs_session::flight_record::{Flight, Playback, from_hex};
        use mercs_session::rules::FlightRules;
        use mercs_sim::mech::MechInput;
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/classic139.json");
        let flight = Flight::load(&path).unwrap();
        let old = mercs_campaign::save::decode_ruleset(&from_hex(&flight.header.ruleset).unwrap())
            .unwrap();
        let wr14_one = mercs_shell::ruleset::resolve(
            old,
            &crate::campaign::overrides_from(|name| {
                (name == "MERCS_MG_ROUNDS").then(|| "one".to_owned())
            }),
        );
        // A recording made before `RULE` 141 keeps a plain pilot's legs in
        // `target`; Classic's column turns the torso. And one made before
        // `RULE` 144 the repairs alone (gra5 runs on); Classic's column
        // closes its protect. And one made before `RULE` 146 lut1's trap at
        // its own markers; Classic's column sets it on its bait. And one made
        // before 149 no hired fighter, before 150 the Stuka whoever flew, and
        // before 151 the raw leader's word.
        // Before 154 sol1's champions start in the middle of the arena, and
        // before 155 a Clan Jenner stands on the Inner Sphere's chassis, and
        // before 156 wou1's lance has no formation, and before 157 an actor
        // that gets nowhere presses on.
        let classic_then = Ruleset {
            rules: mercs_campaign::ruleset::Rules {
                target_aim: mercs_campaign::ruleset::TargetAim::Legs,
                objective_repairs: mercs_campaign::ruleset::ObjectiveRepairs::Corrected,
                trap_markers: mercs_campaign::ruleset::TrapMarkers::Windows,
                masc: mercs_campaign::ruleset::Masc::Absent,
                hired_fighter: mercs_campaign::ruleset::HiredFighter::Absent,
                hired_model: mercs_campaign::ruleset::HiredModel::Stuka,
                leader_selector: mercs_campaign::ruleset::LeaderSelector::WorldSlot,
                arena_starts: mercs_campaign::ruleset::ArenaStarts::Titanium,
                clan_jenner: mercs_campaign::ruleset::ClanJenner::InnerSphere,
                scene_formations: mercs_campaign::ruleset::SceneFormations::Authored,
                way_out: mercs_campaign::ruleset::WayOut::Presses,
                wake_together: mercs_campaign::ruleset::WakeTogether::Alone,
                quick_start: mercs_campaign::ruleset::QuickStart::Cold,
                range_falloff: mercs_campaign::ruleset::RangeFalloff::Whole,
                long_fire: mercs_campaign::ruleset::LongFire::Listed,
                ..Ruleset::CLASSIC.rules
            },
            ..Ruleset::CLASSIC
        };
        assert_eq!(wr14_one, classic_then);
        let stop = flight.end_tick;
        let playback = Playback::new(flight);
        for gun in ["MGun", "cMGun"] {
            let index = mercs_sim::weapon_catalog::index_of(gun).unwrap();
            let play = |rules| {
                let rules = FlightRules::of(rules);
                let mut spec = mech().spec;
                spec.weapons.push(mercs_sim::weapons::WeaponMount {
                    catalog_index: Some(index),
                    group: 0,
                    location: None,
                    original_location: None,
                    class: mercs_sim::weapon_catalog::CATALOG[index as usize].class,
                    equipment_code: 0,
                });
                spec.ammunition.push(mercs_sim::ammunition::Bin {
                    class_index: index,
                    rounds: 3,
                });
                let mut m = MechState::new(spec, mercs_sim::movement::ClassicGravity::default());
                m.set_weapon_pace(rules.weapon_pace);
                m.set_machine_gun_rounds(rules.machine_gun_rounds);
                let mut ticks = Vec::new();
                for tick in 0..stop {
                    m.step(
                        &MechInput {
                            fire: playback.actions_at(tick).fire,
                            selected_weapon: Some(0),
                            ..MechInput::default()
                        },
                        1,
                    );
                    ticks.extend(m.last_shots.iter().map(|_| tick));
                }
                (ticks, m.ammunition[0].rounds)
            };
            // The initial 11-tick cadence finishes on zero-based tick 10.
            assert_eq!(play(old), (vec![10, 17, 24, 32, 39, 46], 1), "{gun}");
            assert_eq!(play(Ruleset::CLASSIC), (vec![10, 32], 1), "{gun}");
            assert_eq!(play(Ruleset::ENHANCED), (vec![10, 30, 50], 2), "{gun}");
        }
    }

    /// **The weapons list counts a recycle down after a respawn** (the
    /// owner's checklist 9, block 14: "the weapon cooldown timer on the
    /// weapon list after a weapon is fired stays at "0.0" if a player has
    /// respawned at least once"). The copy as the net game presents it: the
    /// match at tick 20 678 (`NetPlay::present` sets the copy's tick to the
    /// prediction's), his Mech seated again from its first pass's copy, so
    /// its own clock reads 50, and the server telling his laser half
    /// through its recycle (`own_status`, which stamps the start on the
    /// Mech's clock as the simulation does). The HUD's figure is the half
    /// left, not 0.0, which it read while it counted against the match's
    /// tick.
    #[test]
    fn a_recycle_told_after_a_respawn_counts_down_on_the_hud() {
        let index = mercs_sim::weapon_catalog::index_of("MLAS").expect("a named record");
        let class = mercs_sim::weapon_catalog::CATALOG[index as usize].class;
        let mut spec = mech().spec.clone();
        spec.weapons = vec![mercs_sim::weapons::WeaponMount {
            catalog_index: Some(index),
            group: 0,
            location: Some(2),
            original_location: Some(2),
            class,
            equipment_code: 0,
        }];
        let mut seated_again = MechState::new(spec, mercs_sim::movement::ClassicGravity::default());
        seated_again.ticks = 50;
        let own = OwnStatus {
            heat: 0,
            ammo: Vec::new(),
            weapon_cycles: vec![128],
            armour: Vec::new(),
            internal: Vec::new(),
            motion: None,
            ending: mercs_net::msg::PilotEnding::Flying,
            lock: mercs_net::msg::OwnLock::default(),
            damage: mercs_net::damage::OwnDamage::default(),
            locked_on_by: Vec::new(),
            groups: mercs_net::msg::OwnGroups::default(),
        };
        own_status(&mut seated_again, &own);
        let mut runtime = copy();
        runtime.pilots[0].mech = seated_again;
        runtime.tick = 20_678;
        let state = mercs_app::hud::state_from_runtime(
            &runtime,
            Some(0),
            &mercs_app::hud::HudSources {
                scene: "",
                actor_names: &[],
                actor_pilots: &[],
                player_chassis: "",
                statics: &[],
                objectives_shown: false,
                objective_tables: &[],
                radar_mode: 0,
                radar_range: 0.0,
                pane_modes: [0; mercs_render::hud::PANE_COUNT],
                tracking: None,
                group_teams: &[],
            },
        );
        let laser = state
            .weapons
            .iter()
            .find(|w| w.present)
            .expect("the laser's column");
        assert_eq!(laser.phase, mercs_render::hud::WeaponPhase::Recycling);
        let length = class.recycle_ticks;
        let done = (128.0 / 255.0 * length as f32).round();
        let per_second = 1_000_000.0 / mercs_app::SIMULATION_STEP_MICROSECONDS as f32;
        let left = (length as f32 - done) / per_second;
        assert!(
            left > 0.1 && (laser.recycle_left_s - left).abs() < 1e-5,
            "half the recycle left, {left} s: the HUD read {} s",
            laser.recycle_left_s
        );
        assert!((laser.recycle_spent - done / length as f32).abs() < 1e-5);
    }

    /// The pane's shares over the target's undamaged sections.
    #[test]
    fn the_target_pane_is_the_servers_share_of_the_whole() {
        let mut m = mech();
        let status = TargetStatus {
            target: 9,
            armour: vec![255, 0, 128],
            internal: vec![255, 51, 0],
        };
        pane(&mut m, &status);
        assert_eq!(m.sections[0].front_armor, 20.0);
        assert_eq!(m.sections[1].front_armor + m.sections[1].rear_armor, 0.0);
        assert!((m.sections[1].internal - 2.4).abs() < 1e-4);
        assert!((m.sections[2].front_armor - 20.0 * 128.0 / 255.0).abs() < 1e-4);
    }

    /// Every field of the actions crosses the wire bit for bit, and every
    /// order maps to the session's input and back; the viewer stays home.
    #[test]
    fn input_and_orders_cross_the_wire_unchanged() {
        let a = ActionState {
            throttle: 0.734_521,
            reverse: true,
            turn: -0.0,
            torso_pan: 1.0,
            fire_group: Some(2),
            // Every held group key (protocol 30, item 32).
            fire_groups: 0b1_0010,
            // The weapon grid's presses (item 29).
            group_grid: 0b0_1001,
            assign_weapon_group: Some(4),
            jump_forward: true,
            ..ActionState::default()
        };
        let i = input_of(&a);
        let mut w = mercs_net::bits::BitWriter::new();
        i.write(&mut w);
        let bytes = w.finish();
        let back =
            InputState::read(&mut mercs_net::bits::BitReader::new(&bytes)).expect("it reads");
        assert_eq!(format!("{a:?}"), format!("{:?}", actions_of(&back)));
        assert_eq!(actions_of(&back).turn.to_bits(), (-0.0f32).to_bits());
        for input in [
            SimInput::SelectWeapon(Some(3)),
            SimInput::SelectWeapon(None),
            SimInput::TargetNearest,
            SimInput::TargetNext,
            SimInput::TargetPrevious,
            SimInput::TargetAtReticle,
            SimInput::TargetFriendly,
            SimInput::ClearTarget,
            SimInput::Inspect,
            SimInput::NavPoint { forward: false },
            SimInput::Autopilot,
            SimInput::PowerToggle,
            SimInput::ToggleAms,
            SimInput::ShutdownOverride,
            SimInput::JettisonAmmo,
            SimInput::Eject,
            SimInput::AddressPoint(-2),
            SimInput::IssueOrder {
                addressee: 1,
                command: 7,
            },
            SimInput::ChangeFormation(5),
            SimInput::Regenerate,
        ] {
            let order = order_of(input).expect("an order");
            assert_eq!(sim_input_of(order), Some(input));
        }
        assert_eq!(order_of(SimInput::Viewer([1.0, 2.0, 3.0])), None);
    }

    /// **A fallen puppet is drawn fallen**: the server's flag begins a fall
    /// from upright, each step topples it forward as the simulation's fall
    /// does (the test Mech has no landing nodes, so it turns until the
    /// 8-bit integrator's rate overflows, 81.58 degrees), a puppet first
    /// seen fallen is laid down at once, and a regeneration stands it up.
    #[test]
    fn a_fallen_puppet_topples() {
        let mut runtime = copy();
        let at = Puppet::Ai(0);
        let fallen = Pose {
            flags: FLAG_FALLEN,
            ..still()
        };
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &still());
        assert_eq!(topple(&mut runtime, at, 10), None);
        assert_eq!(runtime.ai[0].mech.pitch_degrees, 0.0, "standing: no fall");
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &fallen);
        let mut last = 0.0;
        for _ in 0..60 {
            let _ = topple(&mut runtime, at, 1);
            let pitch = runtime.ai[0].mech.pitch_degrees;
            assert!(pitch >= last, "forward, steadily: {pitch} after {last}");
            last = pitch;
        }
        assert!(last > 1.0 && last < 30.0, "falling: {last}");
        // Posed again from the same flag, the fall goes on where it was.
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &fallen);
        let _ = topple(&mut runtime, at, FALLEN_CATCH_UP_TICKS);
        let lying = runtime.ai[0].mech.pitch_degrees;
        assert!((lying - 81.58).abs() < 0.05, "down: {lying}");
        // A Mech first seen fallen is laid down in one step.
        let other = Puppet::Ai(1);
        pose(mech_mut(&mut runtime, other).expect("the puppet"), &fallen);
        let _ = topple(&mut runtime, other, FALLEN_CATCH_UP_TICKS);
        assert!((runtime.ai[1].mech.pitch_degrees - lying).abs() < 1e-3);
        // Seated again: standing.
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &still());
        assert_eq!(runtime.ai[0].mech.pitch_degrees, 0.0);
        assert!(runtime.ai[0].mech.fall.is_none());
    }

    /// **A flyer's death in a net game is drawn as single player draws it**
    /// (the owner's flight of `4f10b6c6`: a helicopter he killed simply
    /// disappeared, its explosion under where it was). A craft whose frame
    /// is on the ground and its body 100 m up, as `AIRCRFTA`'s, killed
    /// through its centre torso: its parts are thrown (not only hidden), its
    /// death lit at its body, its blast heard; the same state again throws
    /// and lights nothing more; its wreck come apart throws the rest of its
    /// model and is drawn as nothing; one first seen dead and come apart
    /// throws nothing; and one seated again is whole.
    #[test]
    fn a_flyers_death_throws_its_parts_and_is_lit_at_its_body() {
        use mercs_sim::mission_runtime::PartThrow;
        use mercs_sim::mission_runtime::presented::{Deaths, Shown};
        let mut runtime = copy();
        let actor = runtime.ai[1].actor_index;
        let id = u32::from(runtime.actor_handles[actor].expect("a handle").0);
        {
            let m = &mut runtime.ai[1].mech;
            m.spec.actor_class = 5;
            m.spec.rest_height = 0.0;
            m.spec.vertical_extent = 10_000.0;
            m.spec.model_floor = 9_800.0;
            assert!(m.flies(), "a flyer");
        }
        let ct = mercs_sim::damage::BodyLocation::CenterTorso as usize;
        let part = |node: i32| PartThrow {
            node,
            part: usize::try_from(node).ok(),
            section: ct as u8,
            offset: Vector3 {
                x: 0.0,
                y: 10_000.0,
                z: 0.0,
            },
            radius: 100.0,
            half_extents: Vector3 {
                x: 100.0,
                y: 100.0,
                z: 100.0,
            },
            turns_with_torso: false,
            tilts_with_mount: false,
        };
        runtime.section_throws[actor][ct] = (0..3).map(part).collect();
        runtime.scatter_throws[actor] = (0..5).map(part).collect();
        let mut deaths = Deaths::default();
        let at = Puppet::Ai(1);
        let thrown = |runtime: &MissionRuntime| {
            runtime
                .effects
                .parts()
                .iter()
                .filter(|p| p.owner == id)
                .count()
        };
        // Flying, whole.
        let flying = Pose {
            position: [1_000.0, 0.0, 10_000.0],
            ..still()
        };
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &flying);
        assert_eq!(
            deaths.present(&mut runtime, id, told(&flying)),
            Shown::default()
        );
        // Killed through its centre torso: its parts fly.
        let dead = Pose {
            flags: FLAG_DESTROYED,
            visible_damage: 2 << (2 * ct),
            ..flying
        };
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &dead);
        let shown = deaths.present(&mut runtime, id, told(&dead));
        assert!(shown.died && shown.thrown == 3, "{shown:?}");
        assert_eq!(thrown(&runtime), 3);
        // Lit at its body, 100 m up, not at its frame on the ground.
        let burn = runtime
            .effects
            .wrecks()
            .iter()
            .find(|w| w.of == Some(id))
            .expect("its burn")
            .position;
        assert!((burn.y - 10_000.0).abs() < 1.0, "lit at its body: {burn:?}");
        // The blast heard by the player.
        let blast = mercs_sim::effects::sound_at(mercs_sim::effects::DEATH_INDEX)
            .expect("the blast's sound")
            .0;
        let before = runtime.sounds.len();
        let mut random = mercs_sim::random::ClassicRandom::new();
        assert!(runtime.present_effect_sounds(&mut random) >= 1);
        assert!(
            runtime.sounds[before..].iter().any(|s| s.resource == blast),
            "the blast heard"
        );
        // The same state again: nothing more.
        let again = deaths.present(&mut runtime, id, told(&dead));
        assert_eq!((again.died, again.thrown), (false, 0), "{again:?}");
        assert_eq!(thrown(&runtime), 3);
        // Come apart: the rest of its model (the death threw three of its
        // five nodes), drawn as nothing.
        let apart = Pose {
            flags: FLAG_DESTROYED | FLAG_SCATTERED,
            ..dead
        };
        pose(mech_mut(&mut runtime, at).expect("the puppet"), &apart);
        let shown = deaths.present(&mut runtime, id, told(&apart));
        assert!(shown.scattered && shown.thrown == 2, "{shown:?}");
        assert!(runtime.ai[1].mech.scattered, "drawn as nothing");
        // Another, first seen dead and come apart: nothing thrown.
        let other = Puppet::Ai(0);
        let other_id = u32::from(
            runtime.actor_handles[runtime.ai[0].actor_index]
                .expect("a handle")
                .0,
        );
        let parts = runtime.effects.parts().len();
        pose(mech_mut(&mut runtime, other).expect("the puppet"), &apart);
        let shown = deaths.present(&mut runtime, other_id, told(&apart));
        assert_eq!(shown.thrown, 0, "{shown:?}");
        assert_eq!(runtime.effects.parts().len(), parts);
        assert!(runtime.ai[0].mech.scattered);
        // Seated again (a regeneration): whole, not come apart.
        pose(mech_mut(&mut runtime, other).expect("the puppet"), &still());
        let shown = deaths.present(&mut runtime, other_id, told(&still()));
        assert!(shown.whole, "{shown:?}");
        assert!(!runtime.ai[0].mech.scattered);
    }

    /// **A falling wreck is told by its velocity**: coming down faster than
    /// [`mercs_sim::mission_runtime::presented::DESCENDING`], with each
    /// destroyed section and the scatter read off the wire.
    #[test]
    fn what_the_wire_says_of_a_death_is_read_off_it() {
        let ct = mercs_sim::damage::BodyLocation::CenterTorso as usize;
        let falling = Pose {
            flags: FLAG_DESTROYED | FLAG_SCATTERED,
            velocity: [0.0, -500.0, 0.0],
            visible_damage: (2 << (2 * ct)) | 1,
            ..still()
        };
        let t = told(&falling);
        assert!(t.destroyed && t.scattered && t.descending);
        assert!(t.lost[ct] && !t.lost[0], "{:?}", t.lost);
        let hovering = told(&still());
        assert!(!hovering.descending && !hovering.destroyed && !hovering.lost.contains(&true));
    }

    /// **The player's own death throws its parts on his copy** (ADR 0120,
    /// *The player's own death*: it threw none, both presets). The copy's
    /// pilot 0 is the predicted Mech, written over it each step as the
    /// presentation writes it, its damage, death and come-apart the
    /// server's; presented as [`own_told`] reads it, an arm struck off
    /// throws its part, the death its centre torso's and the other arm's,
    /// a side torso whose mark its cascade cleared nothing (it throws
    /// nothing of its own), and the wreck come apart the rest. Told his
    /// death alone, as before, nothing flies.
    #[test]
    fn the_players_own_death_throws_its_parts_on_his_copy() {
        use mercs_sim::damage::BodyLocation;
        use mercs_sim::mission_runtime::PartThrow;
        use mercs_sim::mission_runtime::presented::{Deaths, Shown, Told};
        let (ct, lt, la, ra) = (
            BodyLocation::CenterTorso as usize,
            BodyLocation::LeftTorso as usize,
            BodyLocation::LeftArm as usize,
            BodyLocation::RightArm as usize,
        );
        let part = |section: usize, node: i32| PartThrow {
            node,
            part: usize::try_from(node).ok(),
            section: section as u8,
            offset: Vector3 {
                x: 0.0,
                y: 500.0,
                z: 0.0,
            },
            radius: 100.0,
            half_extents: Vector3 {
                x: 100.0,
                y: 100.0,
                z: 100.0,
            },
            turns_with_torso: false,
            tilts_with_mount: false,
        };
        /// His copy and its presentation's record of him.
        struct His {
            runtime: MissionRuntime,
            deaths: Deaths,
            apart: bool,
            id: u32,
        }
        impl His {
            /// A presentation step: the predicted Mech over the copy's
            /// pilot 0, then his death presented as `told` says.
            fn step(&mut self, predicted: &MechState, told: Told) -> Shown {
                self.runtime.pilots[0].mech = predicted.clone();
                present_own(
                    &mut self.deaths,
                    &mut self.runtime,
                    self.id,
                    told,
                    &mut self.apart,
                )
            }
            /// The step as the presentation now tells it.
            fn told(&mut self, predicted: &MechState) -> Shown {
                self.step(predicted, own_told(predicted))
            }
            fn thrown(&self) -> usize {
                self.runtime.effects.parts().len()
            }
        }
        // His copy: pilot 0 two centre-torso nodes, one on each arm, and
        // a scatter list of six.
        let his_copy = || {
            let mut runtime = copy();
            let id = u32::from(runtime.actor_handles[0].expect("his handle").0);
            let own = &mut runtime.pilots[0];
            own.section_throws[ct] = vec![part(ct, 0), part(ct, 1)];
            own.section_throws[la] = vec![part(la, 2)];
            own.section_throws[ra] = vec![part(ra, 3)];
            own.scatter_throws = (0..6).map(|n| part(ct, n)).collect();
            His {
                runtime,
                deaths: Deaths::default(),
                apart: false,
                id,
            }
        };
        // Killed through the centre torso: its cascade's arms and its own
        // nodes; the side torso's mark cleared after its cascade, its
        // structure gone (the section-destruction handler's).
        let kill = |m: &mut MechState| {
            m.destroyed = true;
            for s in [ct, lt, ra] {
                m.sections[s].internal = 0.0;
                m.destroyed_marks[s] = s != lt;
            }
        };
        let whole = mech();
        // Before: told his death alone.
        {
            let mut his = his_copy();
            let alone = |m: &MechState| Told {
                destroyed: m.destroyed,
                ..Told::default()
            };
            his.step(&whole, alone(&whole));
            let mut dead = whole.clone();
            dead.sections[la].internal = 0.0;
            dead.destroyed_marks[la] = true;
            kill(&mut dead);
            let shown = his.step(&dead, alone(&dead));
            assert!(shown.died && shown.thrown == 0, "{shown:?}");
            assert_eq!(his.thrown(), 0, "nothing flies, told his death alone");
        }
        let mut his = his_copy();
        let mut predicted = whole.clone();
        assert_eq!(his.told(&predicted), Shown::default(), "whole: nothing");
        // His left arm struck off: its part flies.
        predicted.sections[la].internal = 0.0;
        predicted.destroyed_marks[la] = true;
        let shown = his.told(&predicted);
        assert!(!shown.died && shown.thrown == 1, "{shown:?}");
        assert_eq!(his.thrown(), 1);
        // Killed: the right arm's part and the centre torso's two.
        kill(&mut predicted);
        assert!(
            own_told(&predicted).lost[lt],
            "a side torso's structure gone is lost"
        );
        let shown = his.told(&predicted);
        assert!(shown.died && shown.thrown == 3, "{shown:?}");
        assert_eq!(his.thrown(), 4);
        // The same state again: nothing more.
        assert_eq!(his.told(&predicted), Shown::default(), "nothing more");
        // His wreck come apart, as the prediction holds it: the rest of
        // its model (two of the six nodes left), drawn as nothing.
        predicted.scattered = true;
        let shown = his.told(&predicted);
        assert!(shown.scattered && shown.thrown == 2, "{shown:?}");
        assert_eq!(his.thrown(), 6);
        assert!(his.runtime.pilots[0].mech.scattered, "drawn as nothing");
        assert_eq!(his.told(&predicted), Shown::default(), "nothing more");
        assert!(his.runtime.pilots[0].mech.scattered, "still nothing");
        // Seated again: whole, nothing thrown; struck again, it throws
        // again.
        let shown = his.told(&whole);
        assert!(shown.whole && shown.thrown == 0, "{shown:?}");
        assert!(!his.apart && !his.runtime.pilots[0].mech.scattered);
        let mut struck = whole.clone();
        struck.sections[la].internal = 0.0;
        struck.destroyed_marks[la] = true;
        assert_eq!(his.told(&struck).thrown, 1);
    }

    /// **The server's word that an AI holds a lock on him** draws the
    /// Enhanced HUD's LOCKED ON (ADR 0117): the copy's
    /// `ai_locked_on_player` names the told puppet, and no other; told
    /// none, none; a destroyed puppet's lock warns of nothing.
    #[test]
    fn a_lock_on_him_told_is_the_copys() {
        let mut runtime = copy();
        let table = table(&runtime);
        let ids: Vec<ActorId> = table
            .iter()
            .filter(|(_, at)| matches!(at, Puppet::Ai(_)))
            .map(|(&id, _)| id)
            .collect();
        assert_eq!(ids.len(), 2, "{table:?}");
        assert_eq!(runtime.ai_locked_on_player().count(), 0, "none at first");
        locked_on(&mut runtime, &table, &ids[1..]);
        let named: Vec<usize> = runtime.ai_locked_on_player().collect();
        let Puppet::Ai(second) = table[&ids[1]] else {
            unreachable!()
        };
        assert_eq!(named, vec![second]);
        locked_on(&mut runtime, &table, &[]);
        assert_eq!(runtime.ai_locked_on_player().count(), 0, "told none");
        locked_on(&mut runtime, &table, &ids);
        assert_eq!(runtime.ai_locked_on_player().count(), 2);
        runtime.ai[second].mech.destroyed = true;
        assert_eq!(
            runtime.ai_locked_on_player().count(),
            1,
            "a wreck warns of nothing"
        );
    }
}
