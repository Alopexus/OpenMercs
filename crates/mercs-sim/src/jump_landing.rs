//! **An AI jump kept from landing in a gap it cannot turn in** (wave 5's
//! R12 follow-up; the owner's answer to R12's first question, "Yes, I think
//! that makes sense also.", both presets).
//!
//! **What both builds do.** The manoeuvre layer's jump arms latch a
//! directional jet (manoeuvre 5's forward or backward, `0x10064D0F`;
//! manoeuvre 9's; manoeuvre 11's right) through one write of the four jet
//! bytes, and the movement update pushes the actor that way while the jets
//! burn. Neither asks where that carries it: an actor jetting at its target
//! across a city meets the next building's side in the air and drops at its
//! foot. bet3's Rebel Panther, in the owner's stage 10 flight, jetted
//! south-east at 29 m/s into the side of building #30 21.9 m up and fell
//! into the 12.1 m alley between #32 and #30, where it pressed for 13 s.
//!
//! **The correction** ([`JumpLanding::Open`], `Rules::jump_landing`, `RULE`
//! version 62, a placeholder): before an AI actor's directional jet is
//! latched, its flight under that jet is forecast by its own movement
//! update for up to three seconds ([`landing_point`]): where its body would
//! run into a building's face it drops at its foot, else where it touches
//! down. If the corridor there (the narrowest room across it, four axes,
//! against the boxes that stand round its body on the ground) is narrower
//! than it needs to turn ([`turn_width`]: its diameter and a metre each
//! side, the clearance R11 gives a start), it latches no directional jet
//! (straight up) where that brings it down clear, else the opposite jet
//! where that does ([`steer`]).
//! [`JumpLanding::Anywhere`] is both builds': every recording made before
//! the version and `MERCS_AI_JUMP=anywhere`.
//!
//! **The cheap test** ([`JumpLanding::Probed`], R15, `RULE` version 66, a
//! placeholder; the owner on the forecast's cost, 0.3 ms per jumping AI per
//! tick in a city: "A cheaper version is preferable. The math can be crude,
//! as long as it gets the job done"): no flight is stepped. Each jet's
//! landing is read off a straight line ([`probed_landing`]): the body's
//! velocity and the jet's top speed in plan ([`jet_top_speed`]) along the
//! jet's heading, carried [`PROBE_TICKS`]; where one ray along that line
//! meets a building's face first, it comes down at that face's foot. The
//! gap there is read by the same probes as the forecast's ([`narrow`]),
//! against the boxes that stand near enough to matter ([`near_boxes`]), and
//! the same fall-backs follow (straight up, then the opposite jet). Both
//! presets take it; the forecast ([`JumpLanding::Open`]) stays for every
//! recording made at 62 to 65 and `MERCS_AI_JUMP=exact`.

use crate::mech::MechState;
use crate::mission_runtime::MissionRuntime;
use crate::movement::JumpDirection;
use crate::spawn_beside::CLEARANCE_MARGIN;
use mercs_maths::Maths;

/// **Where an AI jump may carry the actor.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JumpLanding {
    /// Both builds': the jet pushes it wherever it points.
    #[default]
    Anywhere,
    /// R12's: not into a building's side that would drop it in a gap
    /// narrower than it can turn in, by the three-second forecast.
    Open,
    /// R15's: the same, by the cheap test ([`probed_landing`]).
    Probed,
}

/// The width an actor needs to turn in: its diameter and
/// [`CLEARANCE_MARGIN`] each side.
#[must_use]
pub fn turn_width(mech: &MechState) -> f32 {
    2.0 * (mech.spec.collision_radius.max(0.0) + CLEARANCE_MARGIN)
}

/// How far a ray in plan from `(x, z)` along `(dx, dz)` runs before it meets
/// a box that stands between `low` and `high`.
fn box_ray(
    runtime: &MissionRuntime,
    boxes: &[usize],
    (x, z): (f32, f32),
    (dx, dz): (f32, f32),
    low: f32,
    high: f32,
) -> Option<f32> {
    stats::add(&stats::RAYS, 1);
    stats::add(&stats::RAY_BOXES, boxes.len());
    let mut best: Option<f32> = None;
    for index in boxes {
        let t = &runtime.scenery[*index];
        if t.max.y <= low || t.min.y >= high {
            continue;
        }
        let (mut near, mut far) = (0.0_f32, f32::INFINITY);
        let mut miss = false;
        for (o, d, lo, hi) in [(x, dx, t.min.x, t.max.x), (z, dz, t.min.z, t.max.z)] {
            if d.abs() < 1e-6 {
                // Along a face (on its line) is past it, not in it.
                if o <= lo || o >= hi {
                    miss = true;
                }
                continue;
            }
            let (a, b) = ((lo - o) / d, (hi - o) / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        // Ahead only: a ray leaving a face it starts on meets nothing there.
        if !miss && near <= far && far > 1.0 && best.is_none_or(|b| near < b) {
            best = Some(near);
        }
    }
    best
}

/// **The narrowest corridor at `(x, z)`** for something standing between
/// `low` and `high`: the least, over four axes every 45 degrees, of the room
/// one way plus the room the other; `None` when every axis is open one way.
#[must_use]
pub fn corridor(
    runtime: &MissionRuntime,
    boxes: &[usize],
    x: f32,
    z: f32,
    low: f32,
    high: f32,
) -> Option<f32> {
    (0..4)
        .filter_map(|n| {
            let (s, c) = ((n as f32) * std::f32::consts::FRAC_PI_4).sine_cosine();
            let one = box_ray(runtime, boxes, (x, z), (s, c), low, high)?;
            let other = box_ray(runtime, boxes, (x, z), (-s, -c), low, high)?;
            Some(one + other)
        })
        .min_by(f32::total_cmp)
}

/// Whether `mech`'s body, where it is, has run into a box among `boxes`
/// at its height: against one of its faces (its centre within the box's span
/// along that face), its centre within [`GRAZE`] of its radius of it. A body
/// passing a corner (bet3's Panther past #32's) slides round it, as the
/// swept query lets it, and only a face stops it.
fn meets_a_box(runtime: &MissionRuntime, boxes: &[usize], mech: &MechState) -> bool {
    let p = mech.position;
    let radius = mech.spec.collision_radius.max(0.0);
    let (low, high) = (p.y + 50.0, p.y + 2.0 * mech.spec.vertical_extent);
    boxes.iter().any(|index| {
        let t = &runtime.scenery[*index];
        t.max.y > low && t.min.y < high && {
            let dx = (t.min.x - p.x).max(p.x - t.max.x).max(0.0);
            let dz = (t.min.z - p.z).max(p.z - t.max.z).max(0.0);
            (dx == 0.0 || dz == 0.0) && dx.hypotenuse(dz) <= radius * GRAZE
        }
    })
}

/// **Where AI slot `index` comes down under `jets`**: its flight forecast
/// tick by tick by its own movement update ([`MechState`]'s step over the
/// support, the jets burning with `jets` latched, its other inputs as they
/// are, no collision) for at most [`LOOK_AHEAD_TICKS`]: the point where its
/// body first runs into a building's face (it drops at that face's foot),
/// or where it touches down on the ground; still in the air at the
/// horizon, where it is then (it comes down near there, its jets spent).
#[must_use]
pub fn landing_point(
    runtime: &MissionRuntime,
    boxes: &[usize],
    index: usize,
    jets: Option<JumpDirection>,
) -> Option<(f32, f32)> {
    let actor = runtime.ai.get(index)?;
    let mut ghost = actor.mech.clone();
    let mut input = actor.input;
    input.jump = true;
    input.jump_direction = crate::movement::JumpJetControls {
        right: jets == Some(JumpDirection::Right),
        left: jets == Some(JumpDirection::Left),
        forward: jets == Some(JumpDirection::Forward),
        backward: jets == Some(JumpDirection::Backward),
    };
    // Only the boxes the flight can reach are asked about each tick.
    let p = ghost.position;
    let reach = flight_reach(&ghost);
    let near: Vec<usize> = boxes
        .iter()
        .copied()
        .filter(|i| plan_distance(runtime, *i, p.x, p.z) <= reach)
        .collect();
    stats::add(&stats::FORECASTS, 1);
    stats::add(&stats::NEAR, near.len());
    let support = &runtime.support;
    for _ in 0..LOOK_AHEAD_TICKS {
        stats::add(&stats::STEPS, 1);
        ghost.step_over_support(&input, 1, |q| {
            support.actor_ground_at(q.x, q.z, q.y, runtime.actor_ground)
        });
        if meets_a_box(runtime, &near, &ghost) {
            return Some((ghost.position.x, ghost.position.z));
        }
        // Down: on the ground under it, not held at the jump's ceiling
        // (which also reads as supported while the jets burn).
        let q = ghost.position;
        if ghost.supported && q.y - support.height_below(q.x, q.z, q.y + 1.0) < LANDED {
            return Some((q.x, q.z));
        }
    }
    Some((ghost.position.x, ghost.position.z))
}

/// How far a forecast flight from `mech` can carry its body, in plan: its
/// speed with all a jet can add ([`JET_SPEED_PER_TICK`]) over
/// [`LOOK_AHEAD_TICKS`], and its radius.
fn flight_reach(mech: &MechState) -> f32 {
    let speed = mech.motion_x.velocity.hypotenuse(mech.motion_z.velocity);
    (speed + JET_SPEED_PER_TICK) * LOOK_AHEAD_TICKS as f32 + mech.spec.collision_radius.max(0.0)
}

/// How far box `index` stands from `(x, z)`, in plan (zero inside it).
fn plan_distance(runtime: &MissionRuntime, index: usize, x: f32, z: f32) -> f32 {
    let t = &runtime.scenery[index];
    let dx = (t.min.x - x).max(x - t.max.x).max(0.0);
    let dz = (t.min.z - z).max(z - t.max.z).max(0.0);
    dx.hypotenuse(dz)
}

/// How far ahead [`landing_point`] forecasts a flight: three seconds
/// (bet3's Panther met #30 0.9 s after it latched the forward jet, and was
/// on the alley's floor 2.5 s later).
pub const LOOK_AHEAD_TICKS: usize = 543;

/// The most a jet can add to an actor's speed over a forecast, per tick of
/// it, for the boxes a forecast asks about: 30 m/s (bet3's Panther reached
/// 29 m/s from 6).
const JET_SPEED_PER_TICK: f32 = 3_000.0 / 181.0;

/// How far into its radius a forecast body has to come to a box before it
/// has run into it rather than grazed it: half.
pub const GRAZE: f32 = 0.5;

/// How near the ground under it a supported forecast stands before it has
/// landed: a metre.
const LANDED: f32 = 100.0;

/// Whether `mech` would come down at `(x, z)` in a gap narrower than its
/// [`turn_width`] ([`corridor`] on the ground there, at its centre and a
/// radius to each side, so a body landing across an alley's mouth counts).
#[must_use]
pub fn narrow(
    runtime: &MissionRuntime,
    boxes: &[usize],
    mech: &MechState,
    (x, z): (f32, f32),
) -> bool {
    let r = mech.spec.collision_radius.max(0.0);
    [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)]
        .iter()
        .any(|(ox, oz)| {
            let (sx, sz) = (x + ox, z + oz);
            let ground = runtime.support.height_below(sx, sz, mech.position.y);
            // A side point inside a building says nothing about the room.
            let inside = boxes.iter().any(|i| {
                let t = &runtime.scenery[*i];
                t.max.y > ground + 50.0
                    && sx > t.min.x
                    && sx < t.max.x
                    && sz > t.min.z
                    && sz < t.max.z
            });
            !inside
                && corridor(
                    runtime,
                    boxes,
                    sx,
                    sz,
                    ground + 50.0,
                    ground + 2.0 * mech.spec.vertical_extent,
                )
                .is_some_and(|width| width < turn_width(mech))
        })
}

/// The jet opposite `direction`.
fn opposite(direction: JumpDirection) -> JumpDirection {
    match direction {
        JumpDirection::Forward => JumpDirection::Backward,
        JumpDirection::Backward => JumpDirection::Forward,
        JumpDirection::Right => JumpDirection::Left,
        JumpDirection::Left => JumpDirection::Right,
    }
}

/// **The jet AI slot `index` latches under `rule`**: `direction`, unless
/// [`JumpLanding::Open`] and that jet would bring it down in a gap narrower
/// than [`turn_width`] ([`landing_point`]); then no directional jet
/// (straight up) where that brings it down clear, else the opposite jet
/// where that does; else `direction` (nothing it can do helps).
#[must_use]
pub fn steer(
    runtime: &MissionRuntime,
    rule: JumpLanding,
    index: usize,
    direction: JumpDirection,
) -> Option<JumpDirection> {
    match rule {
        JumpLanding::Anywhere => Some(direction),
        JumpLanding::Open => {
            let started = std::time::Instant::now();
            let boxes = crate::spawn_beside::boxes(runtime);
            let latched = steer_among(runtime, &boxes, index, direction);
            stats::count(runtime.tick, index, Some(direction), latched, started);
            latched
        }
        JumpLanding::Probed => {
            let started = std::time::Instant::now();
            let latched = steer_probed(runtime, index, direction);
            stats::count(runtime.tick, index, Some(direction), latched, started);
            // An instrument's shadow: the forecast asked of the same write,
            // counted apart and never latched.
            if stats::shadowed() {
                let boxes = crate::spawn_beside::boxes(runtime);
                let exact = steer_among(runtime, &boxes, index, direction);
                stats::shadow(runtime.tick, index, Some(direction), latched, exact);
            }
            latched
        }
    }
}

/// **[`steer`] under [`JumpLanding::Probed`]**: the jet asked, unless its
/// [`probed_landing`] comes down in a gap narrower than [`turn_width`]
/// ([`narrow`]); then no directional jet where that one's comes down clear,
/// else the opposite where that one's does, else the jet asked. Only the
/// boxes [`near_boxes`] finds within reach of any of the three are probed;
/// with none, the jet asked is latched unprobed.
fn steer_probed(
    runtime: &MissionRuntime,
    index: usize,
    direction: JumpDirection,
) -> Option<JumpDirection> {
    let Some(actor) = runtime.ai.get(index) else {
        return Some(direction);
    };
    let mech = &actor.mech;
    let p = mech.position;
    let radius = mech.spec.collision_radius.max(0.0);
    // Every landing lies within the line's length of the actor, and a gap
    // there is narrow only between boxes within a turn's width of a point a
    // radius off it.
    let speed = mech.motion_x.velocity.hypotenuse(mech.motion_z.velocity);
    let reach = (speed + jet_top_speed(mech)) * PROBE_TICKS + 2.0 * radius + turn_width(mech);
    let near = near_boxes(runtime, p.x, p.z, reach);
    stats::add(&stats::NEAR, near.len());
    if near.is_empty() {
        stats::add(&stats::UNFORECAST, 1);
        return Some(direction);
    }
    let clear = |jets: Option<JumpDirection>| {
        stats::add(&stats::FORECASTS, 1);
        !narrow(
            runtime,
            &near,
            mech,
            probed_landing(runtime, &near, mech, jets),
        )
    };
    if clear(Some(direction)) {
        return Some(direction);
    }
    if clear(None) {
        return None;
    }
    if clear(Some(opposite(direction))) {
        return Some(opposite(direction));
    }
    Some(direction)
}

/// **The boxes within `reach` of `(x, z)` in plan** that
/// [`crate::spawn_beside::boxes`] would list (a building's box, not a
/// polygon object's, not moving, not destroyed, not released), the distance
/// asked first.
#[must_use]
pub fn near_boxes(runtime: &MissionRuntime, x: f32, z: f32, reach: f32) -> Vec<usize> {
    stats::add(&stats::BOXES, runtime.scenery.len());
    (0..runtime.scenery.len())
        .filter(|index| {
            runtime.scenery[*index].polygons.is_none()
                && plan_distance(runtime, *index, x, z) <= reach
                && !runtime.scenery_removed.contains(index)
                && !runtime.released_scenery.contains(index)
                && !runtime
                    .path_tasks
                    .iter()
                    .any(|task| task.colliders.iter().any(|c| c.scenery == *index))
        })
        .collect()
}

/// **How fast a jet carries a body in plan, at most**: where its drag meets
/// its thrust, the aerodynamic capacity of
/// [`crate::movement::classic_jump_jet_acceleration`] (its movement capacity
/// on the planet's gravity, `x 0.015625 x 2.5`), units a tick.
#[must_use]
pub fn jet_top_speed(mech: &MechState) -> f32 {
    crate::movement::classic_movement_capacity(mech.spec.movement, mech.pace_gravity())
        * 0.015625
        * 2.5
}

/// The unit vector in plan a jet pushes `mech` along (the arms'
/// `0x10038c92` to `0x10038e07`).
fn jet_heading(mech: &MechState, direction: JumpDirection) -> (f32, f32) {
    let f = mech.forward();
    match direction {
        JumpDirection::Right => (-f.z, f.x),
        JumpDirection::Left => (f.z, -f.x),
        JumpDirection::Forward => (f.x, f.z),
        JumpDirection::Backward => (-f.x, -f.z),
    }
}

/// **Where a jet brings `mech` down, crudely** (R15): along the line of its
/// velocity in plan plus the jet's [`jet_top_speed`] on the jet's heading,
/// carried [`PROBE_TICKS`]: where one ray along it, at the body's height,
/// meets a box's face first, at that face's foot ([`GRAZE`] of its radius
/// short of it, where the forecast drops it), else at the line's end. With
/// no jet the line is its drift.
#[must_use]
pub fn probed_landing(
    runtime: &MissionRuntime,
    boxes: &[usize],
    mech: &MechState,
    jets: Option<JumpDirection>,
) -> (f32, f32) {
    let p = mech.position;
    let (ux, uz) = jets.map_or((0.0, 0.0), |d| jet_heading(mech, d));
    let top = jet_top_speed(mech);
    let (wx, wz) = (
        mech.motion_x.velocity + ux * top,
        mech.motion_z.velocity + uz * top,
    );
    let speed = wx.hypotenuse(wz);
    let length = speed * PROBE_TICKS;
    if length < 1.0 {
        return (p.x, p.z);
    }
    let (dx, dz) = (wx / speed, wz / speed);
    let radius = mech.spec.collision_radius.max(0.0);
    let (low, high) = (p.y + 50.0, p.y + 2.0 * mech.spec.vertical_extent);
    let run = match box_ray(runtime, boxes, (p.x, p.z), (dx, dz), low, high) {
        Some(face) if face < length => (face - radius * GRAZE).max(0.0),
        _ => length,
    };
    (p.x + dx * run, p.z + dz * run)
}

/// How far [`probed_landing`]'s line carries a body: two seconds (bet3's
/// Panther met #30 0.9 s after it latched the forward jet; a jet burns a
/// few seconds).
pub const PROBE_TICKS: f32 = 362.0;

/// [`steer`] under [`JumpLanding::Open`], against `boxes`
/// ([`crate::spawn_beside::boxes`]).
fn steer_among(
    runtime: &MissionRuntime,
    boxes: &[usize],
    index: usize,
    direction: JumpDirection,
) -> Option<JumpDirection> {
    stats::add(&stats::BOXES, boxes.len());
    let Some(actor) = runtime.ai.get(index) else {
        return Some(direction);
    };
    // **Nothing to come down among** (R12's second follow-up, the cost):
    // [`narrow`] needs a box on each side of a point within a turn's
    // width, at the landing or a radius off it, and every landing a
    // forecast can reach lies within [`flight_reach`] of the actor (the
    // bound the forecast already asks its boxes by). With no box that near,
    // every jet comes down clear, so the jet asked is latched unforecast:
    // the same answer, without stepping the flight.
    let mech = &actor.mech;
    let p = mech.position;
    let near = flight_reach(mech) + mech.spec.collision_radius.max(0.0) + turn_width(mech);
    if !boxes
        .iter()
        .any(|i| plan_distance(runtime, *i, p.x, p.z) <= near)
    {
        stats::add(&stats::UNFORECAST, 1);
        return Some(direction);
    }
    let clear = |jets: Option<JumpDirection>| {
        landing_point(runtime, boxes, index, jets)
            .is_none_or(|at| !narrow(runtime, boxes, &actor.mech, at))
    };
    if clear(Some(direction)) {
        return Some(direction);
    }
    if clear(None) {
        return None;
    }
    if clear(Some(opposite(direction))) {
        return Some(opposite(direction));
    }
    Some(direction)
}

/// **What the rule costs, counted** (R12's second follow-up: the owner asked
/// whether forecasting three seconds ahead is cheap before locking it in).
/// Process-wide counters an instrument zeroes and reads with
/// [`stats::take`]: one relaxed add each, under [`JumpLanding::Open`] and
/// [`JumpLanding::Probed`] only.
/// `nanos` is time (an instrument whose job is to measure it); the rest are
/// counts. The verdict hash folds every `(tick, slot, asked, latched)` in
/// call order, so two runs that latch the same jets on the same ticks hash
/// the same.
pub mod stats {
    use crate::movement::JumpDirection;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

    pub(crate) static CALLS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static FORECASTS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static STEPS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static BOXES: AtomicU64 = AtomicU64::new(0);
    pub(crate) static NEAR: AtomicU64 = AtomicU64::new(0);
    pub(crate) static UNFORECAST: AtomicU64 = AtomicU64::new(0);
    pub(crate) static RAYS: AtomicU64 = AtomicU64::new(0);
    pub(crate) static RAY_BOXES: AtomicU64 = AtomicU64::new(0);
    static NANOS: AtomicU64 = AtomicU64::new(0);
    static HASH: AtomicU64 = AtomicU64::new(FNV_OFFSET);
    static TURNED: Mutex<Vec<(i32, usize, u8, u8)>> = Mutex::new(Vec::new());
    static SHADOW: AtomicBool = AtomicBool::new(false);
    static SHADOW_CALLS: AtomicU64 = AtomicU64::new(0);
    /// One shadowed write the two rules answered differently: `(tick, slot,
    /// asked, probed, forecast)`.
    pub type Differed = (i32, usize, u8, u8, u8);
    static DIFFERED: Mutex<Vec<Differed>> = Mutex::new(Vec::new());
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

    /// One run's counts.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Stats {
        /// [`super::steer`] calls under `Open` or `Probed`: one per jet write.
        pub calls: u64,
        /// Calls answered with no box near enough to come down among, no
        /// forecast.
        pub unforecast: u64,
        /// [`super::landing_point`] forecasts (under `Probed`, landings
        /// probed).
        pub forecasts: u64,
        /// Ticks those forecasts stepped a Mech.
        pub steps: u64,
        /// Boxes [`crate::spawn_beside::boxes`] listed, summed over calls
        /// (under `Probed`, the scenery [`super::near_boxes`] scanned).
        pub boxes: u64,
        /// Boxes a forecast kept as reachable, summed over forecasts (under
        /// `Probed`, the near boxes, summed over calls).
        pub near: u64,
        /// Time inside `steer` under `Open` or `Probed`, nanoseconds.
        pub nanos: u64,
        /// The verdicts folded in order.
        pub verdict_hash: u64,
        /// Every verdict that latched other than it was asked, in order:
        /// `(tick, slot, asked, latched)`, jets 0 none (straight up), 1
        /// forward, 2 backward, 3 right, 4 left.
        pub turned: Vec<(i32, usize, u8, u8)>,
        /// Rays cast across the boxes (the corridor's probes and, under
        /// `Probed`, the line's), under either rule.
        pub rays: u64,
        /// Boxes those rays were tested against, summed.
        pub ray_boxes: u64,
        /// Writes the shadow forecast was asked of ([`set_shadow`]).
        pub shadowed: u64,
        /// Every shadowed write whose forecast latched otherwise than the
        /// probe: `(tick, slot, asked, probed, forecast)`.
        pub differed: Vec<Differed>,
    }

    /// The counts since the last call, and zero them.
    pub fn take() -> Stats {
        Stats {
            calls: CALLS.swap(0, Relaxed),
            unforecast: UNFORECAST.swap(0, Relaxed),
            forecasts: FORECASTS.swap(0, Relaxed),
            steps: STEPS.swap(0, Relaxed),
            boxes: BOXES.swap(0, Relaxed),
            near: NEAR.swap(0, Relaxed),
            nanos: NANOS.swap(0, Relaxed),
            verdict_hash: HASH.swap(FNV_OFFSET, Relaxed),
            turned: std::mem::take(&mut *TURNED.lock().unwrap_or_else(|e| e.into_inner())),
            rays: RAYS.swap(0, Relaxed),
            ray_boxes: RAY_BOXES.swap(0, Relaxed),
            shadowed: SHADOW_CALLS.swap(0, Relaxed),
            differed: std::mem::take(&mut *DIFFERED.lock().unwrap_or_else(|e| e.into_inner())),
        }
    }

    /// **An instrument's shadow** (R15): with it on, every write under
    /// `Probed` also asks the forecast ([`super::JumpLanding::Open`]) of the
    /// same write and records where the two differ, latching the probe's.
    /// The forecast's work then shows in `forecasts`, `steps` and `rays`;
    /// `nanos` times the probe alone.
    pub fn set_shadow(on: bool) {
        SHADOW.store(on, Relaxed);
    }

    pub(crate) fn shadowed() -> bool {
        SHADOW.load(Relaxed)
    }

    pub(crate) fn shadow(
        tick: i32,
        slot: usize,
        asked: Option<JumpDirection>,
        probed: Option<JumpDirection>,
        forecast: Option<JumpDirection>,
    ) {
        SHADOW_CALLS.fetch_add(1, Relaxed);
        if probed != forecast {
            DIFFERED.lock().unwrap_or_else(|e| e.into_inner()).push((
                tick,
                slot,
                code(asked),
                code(probed),
                code(forecast),
            ));
        }
    }

    pub(crate) fn add(counter: &AtomicU64, n: usize) {
        counter.fetch_add(n as u64, Relaxed);
    }

    fn code(jets: Option<JumpDirection>) -> u8 {
        match jets {
            None => 0,
            Some(JumpDirection::Forward) => 1,
            Some(JumpDirection::Backward) => 2,
            Some(JumpDirection::Right) => 3,
            Some(JumpDirection::Left) => 4,
        }
    }

    pub(crate) fn count(
        tick: i32,
        slot: usize,
        asked: Option<JumpDirection>,
        latched: Option<JumpDirection>,
        started: std::time::Instant,
    ) {
        let nanos = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        NANOS.fetch_add(nanos, Relaxed);
        CALLS.fetch_add(1, Relaxed);
        let (asked, latched) = (code(asked), code(latched));
        let mut h = HASH.load(Relaxed);
        for byte in tick
            .to_le_bytes()
            .into_iter()
            .chain((slot as u32).to_le_bytes())
            .chain([asked, latched])
        {
            h ^= u64::from(byte);
            h = h.wrapping_mul(FNV_PRIME);
        }
        HASH.store(h, Relaxed);
        if asked != latched {
            TURNED
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((tick, slot, asked, latched));
        }
    }
}
