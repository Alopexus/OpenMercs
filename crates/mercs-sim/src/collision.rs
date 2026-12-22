//! The actor-versus-actor collision sweep, and what it does to whoever ran it.
//!
//! The physical update at `0x1003880D` produces a displacement and a candidate
//! endpoint, then hands both to the collision solver at `0x10034470`. The solver
//! asks three questions in order; this module is the **first** of them,
//! `0x10034973`, which tests the candidate endpoint against every other actor.
//! Terrain and the world's own geometry are the other two and live elsewhere.
//!
//! **The solver runs twice per update and the second run's bookkeeping is
//! thrown away.** `0x10039004` is the primary pass; if it collides, the caller
//! recomputes the remaining displacement from the clipped endpoint and calls
//! again at `0x100390B0`, having saved the collision counter at `0x10039071` and
//! restoring it at `0x1003915B`. So one update that collides counts once,
//! however many passes it takes to resolve. See [`ActorCollisionState`].
//!
//! ## Who this runs for
//!
//! **Not everybody, and the gate is the surprising part.** `0x1003450A` lets the
//! solver proceed only when the actor is the player's, or its movement mode at
//! `+0xDD4` is `2` or `4`; otherwise it clears the counter and returns without
//! testing anything. This project has already established that a Mech's movement
//! mode is never `2` — see `docs/behavior/mech-movement.md`, which also records
//! that the reading behind that is incomplete — and mode `4` is the branch
//! `0x1003551A` removes an object on. **Superseded**: the gate admits the
//! player and every actor in lifecycle `2` (running) or `4`, so every running
//! Mech sweeps, as `MissionRuntime`'s actor pass does (read again 2026-10-02).
//!
//! That is **not** what keeps two AI Mechs out of each other. The avoidance pass
//! is, and it is already recovered: its per-hit dismissal at `0x10064806` takes
//! one argument, the collider record, and tests node kind, normal `Y` and
//! category. There is no target in it, so an actor's probes treat every other
//! actor as an obstacle right up to contact. See
//! [`crate::steering::classic_avoidance_pass`].
//!
//! See `docs/behavior/actor-collision.md`.

use crate::movement::Vector3;
use mercs_maths::Maths;

/// Below this length the separation direction is not recoverable from the
/// offset, and the sweep substitutes `+Z`.
///
/// `0x10087EB0`, and the comparison that reads it is `<=` rather than `<`
/// because it is an `FCOMP` tested on `C0|C3` — equal takes the substitute too.
pub const SEPARATION_EPSILON: f32 = f32::from_bits(0x33d6_bf95);

/// The divisor on the relative speed that becomes the push, `0x10087EBC`.
pub const PUSH_SPEED_DIVISOR: f32 = 2.0;

/// The floor the push speed is raised to, `0x10087EB4`.
///
/// **This is why a collision at a standstill still separates.** Two actors that
/// walk into each other at no relative speed take no impact damage — the damage
/// gate is a strict `> 2.0` on the same quantity — and are still pushed apart at
/// one unit, because the floor is applied to the push and not to the damage.
pub const PUSH_SPEED_FLOOR: f32 = 1.0;

/// What a **second** collision in one update multiplies the push by,
/// `0x10087F64`.
///
/// Not an unconditional scale. The physical update calls the solver twice --
/// primary, then a retry from the clipped endpoint -- and reaches `0x100390F2`
/// only when the retry collides too, applying `2.0` to each of the three
/// components in turn and reading each back before the next. A mover that is
/// still stuck after being separated once is thrown twice as hard.
///
/// `mercs_sim` runs the actor sweep once, so nothing applies this yet. It is
/// named here because the constant is the rule and a later world-collision
/// retry is where it belongs.
pub const RETRY_PUSH_SCALE: f32 = 2.0;

/// One actor as the sweep sees it.
///
/// The sweep reads position off the actor object at `+0x50` and radius and
/// velocity off its movement object, so a caller assembles both halves here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionActor {
    /// Index in the actor table, which is the identity `+0x7C` records and the
    /// quantity the mutual-resolution arm orders by.
    pub index: usize,
    pub position: Vector3,
    pub velocity: Vector3,
    /// The chassis's authored radius, `+0xE1C`. See
    /// `mercs_assets::chassis::COLLISION_RADIUS_FIELD`.
    pub radius: f32,
    /// Whether this actor is a candidate at all.
    ///
    /// Three separate skips in the original and one field here, because a caller
    /// that cannot express one of them should not be able to express none:
    /// no movement object, the removal flag `+0xE40 & 0x100` that `0x1003551A`
    /// sets, and the actor flag `+0x14 & 0x4000`.
    pub collidable: bool,
    /// **A wreck not yet scattered**: lifecycle `4`, the removal flag clear.
    ///
    /// Both arms of the sweep test the candidate's `+0xDD4` against `4`
    /// before they resolve anything (`0x10034A31`, `0x10034C54`), and for a
    /// wreck they call `0x1003551A` — the wreck comes apart — and end the
    /// sweep with nothing struck. See [`classic_actor_sweep_outcome`].
    pub wreck: bool,
    /// The actor this one resolved against on its own pass this tick, `+0x7C`.
    ///
    /// Cleared at the top of every physical update, at `0x10038FA2`.
    pub partner: Option<usize>,
    /// Whether this actor is a flying craft, `MechState::flies`. Nothing in
    /// the sweep reads it: the original meets flyers like everything else,
    /// and ADR 0041's departure is the runtime's, above it.
    pub flies: bool,
}

/// What a collision does to the actor that ran the sweep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorCollision {
    /// The actor collided with, by table index.
    pub other: usize,
    /// Where the mover ends up: touching the other actor exactly, along the
    /// separation normal.
    pub position: Vector3,
    /// The contact normal, pointing from the other actor to the mover.
    ///
    /// Published by the original into the three globals at `0x100A66FC`,
    /// `0x100A6700` and `0x100A6704`, which is where the contact-location
    /// resolver bands `Y` for a head or leg hit and where the avoidance pass's
    /// walkable-surface test reads it. One writer, several readers.
    pub normal: Vector3,
    /// The velocity the collision leaves on the mover.
    ///
    /// **It replaces the velocity rather than adding to it.** `+0xE28` is where
    /// the physical update keeps its working velocity between updates -- loaded
    /// at `0x10038912`, published to `+0xE34` at `0x10038F4E` for the sweep and
    /// the impact entry to read, and written back at `0x100398BC` -- and the
    /// sweep stores straight over it at `0x10034BB9`. So a collision does not
    /// deflect a Mech, it stops it dead and throws it back out along the normal.
    pub push: Vector3,
    /// The approximate relative speed, which is what the damage gate reads.
    pub relative_speed: f32,
}

/// The approximate vector magnitude at `0x100461FE`.
///
/// **Not a length**, and the collision chain uses it everywhere a length would
/// do: `max + (mid + min) / 4` over the absolute components. Exact on an axis
/// and **low** off one — 1.25 against 1.4142 on the unit square's diagonal, 1.5
/// against 1.7321 on the cube's, so up to about 13 per cent under.
///
/// The direction matters as much as the size. It decides the impact damage
/// through `docs/behavior/collision-damage.md`'s speed gate, so an oblique
/// collision does less damage than its true speed would give and one just over
/// the `2.0` gate may not register at all. It is also what the separation test
/// measures with, which makes the collision radius slightly **anisotropic**:
/// two actors approaching along a diagonal read as nearer than they are and
/// touch sooner. Both are the original's, and `sqrt` here would change every
/// off-axis collision in the game.
///
/// The `4.0` is `0x10088130`, and the expression is written as the original
/// orders it — `(max * 4 + mid + min) / 4` — because reassociating it moves the
/// last bit.
#[must_use]
pub fn approximate_magnitude(x: f32, y: f32, z: f32) -> f32 {
    const WEIGHT: f32 = 4.0;
    let (mut a, mut b, mut c) = (x.abs(), z.abs(), y.abs());
    // The original sorts with two compare-and-swaps and only needs the maximum
    // in `a`; `b` and `c` keep whatever order the swaps leave them in, which
    // does not matter because they are added.
    if a < b {
        std::mem::swap(&mut a, &mut b);
    }
    if a < c {
        std::mem::swap(&mut a, &mut c);
    }
    (a * WEIGHT + b + c) / WEIGHT
}

/// The contact bearing the damage resolver bands into a body location.
///
/// `0x1003519E`'s side-hit arm, and every part of it is deliberate:
///
/// - the normal is **negated** before the angle is taken, because the normal
///   points from the other actor towards the mover and the question is which of
///   the mover's own faces was struck;
/// - the angle is `atan2(x, z)` in degrees, the engine's heading convention —
///   zero along `+Z`, ninety at `+X`, the same primitive
///   [`crate::sensors`] documents;
/// - **both** the world heading and the torso pan are subtracted, so a Mech
///   with its torso twisted takes a collision on the arm the torso is pointing
///   rather than the one the legs are.
///
/// The result is not normalised here. `damage::classic_collision_hits` adjusts
/// it once into `-180..180` and bands it, which is where the original does it
/// too.
#[must_use]
pub fn classic_contact_bearing(
    normal: Vector3,
    heading_degrees: f32,
    torso_pan_degrees: f32,
) -> f32 {
    (-normal.x).arctangent2(-normal.z).to_degrees() - heading_degrees - torso_pan_degrees
}

/// The separation normal and the endpoint it puts the mover at.
///
/// Split out because both arms of the sweep end this way and the arms differ
/// only in what they tested to get here.
fn resolve(
    candidate: Vector3,
    other: &CollisionActor,
    separation: f32,
    mover_velocity: Vector3,
    other_velocity: Vector3,
) -> (Vector3, Vector3, Vector3, f32) {
    let offset = Vector3 {
        x: candidate.x - other.position.x,
        y: candidate.y - other.position.y,
        z: candidate.z - other.position.z,
    };
    let length = approximate_magnitude(offset.x, offset.y, offset.z);
    // **`+Z` and not a zero vector.** Two actors at exactly the same point have
    // no recoverable direction, and the original picks an axis rather than
    // leaving the normal at zero — a zero normal would place the mover on top of
    // the other actor and publish a normal the contact-location resolver would
    // band as a side hit.
    let normal = if length > SEPARATION_EPSILON {
        Vector3 {
            x: offset.x / length,
            y: offset.y / length,
            z: offset.z / length,
        }
    } else {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    };
    // Exactly touching, measured from the other actor rather than backed off
    // along the path. So a mover that arrives from any direction ends up on the
    // sphere, which is what makes the resolution independent of how deep the
    // candidate had penetrated.
    let position = Vector3 {
        x: other.position.x + normal.x * separation,
        y: other.position.y + normal.y * separation,
        z: other.position.z + normal.z * separation,
    };
    let relative_speed = approximate_magnitude(
        mover_velocity.x - other_velocity.x,
        mover_velocity.y - other_velocity.y,
        mover_velocity.z - other_velocity.z,
    );
    let mut speed = relative_speed / PUSH_SPEED_DIVISOR;
    if speed < PUSH_SPEED_FLOOR {
        speed = PUSH_SPEED_FLOOR;
    }
    let push = Vector3 {
        x: normal.x * speed,
        y: normal.y * speed,
        z: normal.z * speed,
    };
    (position, normal, push, relative_speed)
}

/// Test a candidate endpoint against every other actor, `0x10034973`.
///
/// `others` is the actor table in its own order, because **the order is part of
/// the rule**: the sweep takes the first actor that answers and the
/// mutual-resolution arm compares table indices.
///
/// The two arms, and the difference between them is what is tested rather than
/// what is done:
///
/// - **the mutual-resolution arm** fires when another actor has already recorded
///   this one as its partner this tick *and* sits earlier in the table. It does
///   **no distance test at all** — the pair was resolved when the earlier actor
///   ran its own pass, and this is the later one taking the same resolution from
///   the other side. Testing again would let a resolution that had already
///   separated them read as no collision;
/// - **the ordinary arm** is `distance < r_mover + r_other`, strictly.
///
/// Returns `None` when nothing is struck, **a wreck scattered included**; see
/// [`classic_actor_sweep_outcome`] for the sweep that says which.
#[must_use]
pub fn classic_actor_sweep(
    mover: &CollisionActor,
    candidate: Vector3,
    others: &[CollisionActor],
) -> Option<ActorCollision> {
    match classic_actor_sweep_outcome(mover, candidate, others) {
        ActorSweep::Struck(hit) => Some(hit),
        ActorSweep::Scattered(_) | ActorSweep::Clear => None,
    }
}

/// What the actor sweep answered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActorSweep {
    /// Nothing was met.
    Clear,
    /// An actor was met, and the mover is resolved against it.
    Struck(ActorCollision),
    /// **A wreck was met, by table index, and it comes apart.** The sweep
    /// calls `0x1003551A` on it and returns with nothing struck — the walk
    /// ends there, so no later actor is tested this pass — and the mover
    /// runs on through where the wreck stood. The owner describes it from
    /// play: a destroyed Mech that has not already blown apart can be run
    /// through, and doing so scatters its parts.
    Scattered(usize),
}

/// [`classic_actor_sweep`], saying whether a wreck was scattered.
#[must_use]
pub fn classic_actor_sweep_outcome(
    mover: &CollisionActor,
    candidate: Vector3,
    others: &[CollisionActor],
) -> ActorSweep {
    for other in others {
        if other.index == mover.index || !other.collidable {
            continue;
        }
        let separation = mover.radius + other.radius;
        // The original compares the loop's own table position against the
        // mover's `+0x04`; both are actor-table indices, so this asks the same
        // question without requiring the slice to *be* the table.
        let mutual = other.partner == Some(mover.index) && other.index < mover.index;
        if !mutual {
            let offset = Vector3 {
                x: candidate.x - other.position.x,
                y: candidate.y - other.position.y,
                z: candidate.z - other.position.z,
            };
            let distance = approximate_magnitude(offset.x, offset.y, offset.z);
            if distance >= separation {
                continue;
            }
        }
        if other.wreck {
            return ActorSweep::Scattered(other.index);
        }
        let (position, normal, push, relative_speed) =
            resolve(candidate, other, separation, mover.velocity, other.velocity);
        return ActorSweep::Struck(ActorCollision {
            other: other.index,
            position,
            normal,
            push,
            relative_speed,
        });
    }
    ActorSweep::Clear
}

/// The divisor on the incoming speed that becomes the deflected velocity,
/// `0x10087EC0`.
///
/// Applied to a **negated** magnitude, so the response is a quarter of the
/// incoming approximate speed pointing back the way the actor came, along the
/// reflected direction rather than the contact normal.
pub const DEFLECTION_SPEED_DIVISOR: f32 = 4.0;

/// What the leftover travel past a contact is divided by before it is added to
/// the endpoint, `0x10087EC0` again.
pub const SLIDE_DIVISOR: f32 = 4.0;

/// How far the swept query lengthens an actor's path by its own size.
///
/// The query tests a segment from where the actor was to where it wants to be,
/// extended so that the actor's **surface** reaches the obstacle rather than its
/// centre. Which extent is used depends on how vertical the travel is:
///
/// ```text
/// extension = vertical_extent * |direction.y| + radius * (1 - |direction.y|)
/// ```
///
/// Neither extent is ever used alone, which is why they are read out of the
/// chassis together. See `mercs_assets::chassis::VERTICAL_EXTENT_FIELD`.
#[must_use]
pub fn classic_sweep_extension(direction_y: f32, vertical_extent: f32, radius: f32) -> f32 {
    let vertical = direction_y.abs();
    vertical_extent * vertical + (1.0 - vertical) * radius
}

/// The travel direction reflected about the contact normal.
///
/// `r = d - 2(N·d)N`, written in the original's own order — the dot product is
/// accumulated with the `2.0` folded into each term rather than applied once at
/// the end, which is not the same in `f32`.
///
/// **This is what makes a world contact a deflection where an actor contact is a
/// separation.** A Mech that walks into a wall at an angle slides along it; one
/// that walks into another Mech is pushed straight out along the line between
/// them.
#[must_use]
pub fn classic_deflection(direction: Vector3, normal: Vector3) -> Vector3 {
    let twice_dot =
        normal.x * 2.0 * direction.x + normal.y * 2.0 * direction.y + normal.z * 2.0 * direction.z;
    Vector3 {
        x: direction.x - twice_dot * normal.x,
        y: direction.y - twice_dot * normal.y,
        z: direction.z - twice_dot * normal.z,
    }
}

/// The contact normal above which a world contact is ground rather than an
/// obstacle, `0x10087F74`.
///
/// The same `0.7071` the contact-location resolver bands a two-leg hit at. A
/// face this near vertical is something you are standing on.
pub const GROUND_CONTACT_NORMAL_Y: f32 = f32::from_bits(0x3f35_0481);

/// The lower edge of the height band in which an upward contact is dismissed,
/// `0x10087F7C`. **Exclusive**: the comparison skips on `<=`.
pub const GROUND_CONTACT_FLOOR: f32 = -10_000.0;

/// The upper edge of the same band, `0x10087F78`. **Exclusive**: the comparison
/// skips on `>=`.
///
/// Both edges are written as bare comparisons rather than a Rust range, because
/// a `Range` includes its start and this one does not — a Mech exactly ten
/// thousand units below the ground is landing, not standing.
pub const GROUND_CONTACT_CEILING: f32 = 1_000.0;

/// Whether a world contact is the ground, and therefore not a collision at all.
///
/// **Without this every actor is in contact on every update**, because the
/// swept query is tested against the same geometry an actor stands on and a
/// Mech walking on terrain sweeps along its surface continuously. The physical
/// update at `0x10039370` recognises that and does not merely ignore it — it
/// **clears the collision counter**, so standing on the ground actively cancels
/// a contact rather than being skipped past.
///
/// Two conditions, both strict as written:
///
/// - the contact normal's `Y` exceeds [`GROUND_CONTACT_NORMAL_Y`], so the face
///   points up. A wall's normal is horizontal and never qualifies;
/// - the actor's feet are between [`GROUND_CONTACT_FLOOR`] and
///   [`GROUND_CONTACT_CEILING`] of the support height under it — from ten
///   thousand units below to a thousand above, both exclusive. The lower
///   bound is what stops a Mech that has fallen a long way through the world
///   from having its landing quietly cancelled, and the upper is what lets it
///   step **up** onto something a little higher rather than being stopped by it.
///
/// `feet_above_ground` is `candidate_y - clearance - support_height` in the
/// original, where the clearance is `MGEO` field 0 — the height of an actor's
/// origin above its feet. **This project puts an actor's origin at its feet**,
/// so its clearance is zero and the term is simply `position.y - support`. That
/// is a frame difference rather than a missing quantity.
#[must_use]
pub fn classic_contact_is_ground(normal_y: f32, feet_above_ground: f32) -> bool {
    normal_y > GROUND_CONTACT_NORMAL_Y
        && feet_above_ground > GROUND_CONTACT_FLOOR
        && feet_above_ground < GROUND_CONTACT_CEILING
}

/// What a swept world contact does to the actor that ran it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldCollision {
    /// Where the actor ends up: backed off the contact by its own extent, then
    /// slid along the deflected direction by a quarter of the travel it had
    /// left.
    pub position: Vector3,
    /// The contact normal, as the query reported it or as
    /// [`classic_contact_normal_from_centre`] recovered it.
    pub normal: Vector3,
    /// The velocity the contact leaves on the actor. Replaces, as everywhere
    /// else in this module.
    pub velocity: Vector3,
    /// Which collider was struck.
    pub collider: u32,
}

/// Recover a contact normal from the collider's own centre.
///
/// The slab test reports no normal for a segment that begins **inside** a
/// volume — there is no face it entered by — and the original notices exactly
/// that, testing all three published normal components against zero before
/// building a direction from the collider's centre to the contact point.
///
/// So an actor that is already inside something is pushed out **away from its
/// middle**, which is the only direction available once the entry face is gone.
#[must_use]
pub fn classic_contact_normal_from_centre(centre: Vector3, contact: Vector3) -> Vector3 {
    let offset = Vector3 {
        x: contact.x - centre.x,
        y: contact.y - centre.y,
        z: contact.z - centre.z,
    };
    let length = approximate_magnitude(offset.x, offset.y, offset.z);
    if length > SEPARATION_EPSILON {
        Vector3 {
            x: offset.x / length,
            y: offset.y / length,
            z: offset.z / length,
        }
    } else {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    }
}

/// The path one update wants to take, as the swept query tests it.
///
/// The four are grouped because they are one thing — a segment with an actor's
/// own size on the end of it — and because separating `travel` from `extension`
/// at a call site is how a caller ends up testing the extended length against
/// the unextended one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweptPath {
    /// Where the actor stood before it integrated.
    pub origin: Vector3,
    /// Unit direction of travel.
    pub direction: Vector3,
    /// How far the actor wanted to move, before any extension.
    pub travel: f32,
    /// What [`classic_sweep_extension`] added on the far end.
    pub extension: f32,
}

/// Resolve a swept world contact into an endpoint and a velocity.
///
/// `hit_distance` is how far along the **extended** segment the query struck.
///
/// Three stages, and the order is the original's:
///
/// 1. the direction is reflected about the normal;
/// 2. the velocity is replaced by that reflection times a **quarter** of the
///    incoming approximate speed, negated — so a Mech that runs into a wall
///    rebounds rather than stopping dead as it does against another Mech;
/// 3. the endpoint is the contact backed off by `extension`, plus the deflected
///    direction times a quarter of whatever travel was left. **A contact does
///    not stop an actor where it stood**; it turns the rest of the step into a
///    slide along the obstacle, which is what lets a Mech walk down a wall
///    rather than sticking to it.
#[must_use]
pub fn classic_world_contact(
    path: SweptPath,
    hit_distance: f32,
    normal: Vector3,
    speed: f32,
    collider: u32,
) -> WorldCollision {
    let SweptPath {
        origin,
        direction,
        travel,
        extension,
    } = path;
    let deflected = classic_deflection(direction, normal);
    let response = -speed / DEFLECTION_SPEED_DIVISOR;
    // Not floored. A contact closer than the actor's own extent means the
    // obstacle is already inside it, and the original takes the negative at
    // face value — `0x10051A46` writes `endpoint = origin + direction * length`
    // with no clamp, putting the endpoint behind where the actor started.
    let clipped = hit_distance - extension;
    let leftover = travel - clipped;
    let slide = if leftover > 0.0 {
        leftover / SLIDE_DIVISOR
    } else {
        0.0
    };
    WorldCollision {
        position: Vector3 {
            x: origin.x + direction.x * clipped + deflected.x * slide,
            y: origin.y + direction.y * clipped + deflected.y * slide,
            z: origin.z + direction.z * clipped + deflected.z * slide,
        },
        normal,
        velocity: Vector3 {
            x: deflected.x * response,
            y: deflected.y * response,
            z: deflected.z * response,
        },
        collider,
    }
}

/// The consecutive-collision counter at `+0xDD8`, and its lifecycle.
///
/// **Consecutive, not cumulative.** The solver's tail at `0x1003494A` clears it
/// on any pass that finds nothing and returns it, so it counts how many updates
/// in a row this actor has been in contact. Zeroed at spawn (`0x10038240`), on
/// the eligibility gate (`0x1003452B`), and by the physical update's upward-
/// contact arm at `0x10039370`.
///
/// It is the field manoeuvre 8 returns as its abandon condition at `0x10063A7B`
/// and the one `0x10065453` forces manoeuvre 10 from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActorCollisionState {
    /// Updates in a row ending in a collision.
    pub consecutive: i32,
    /// The actor last resolved against, `+0x7C`. Cleared each update.
    pub partner: Option<usize>,
}

impl ActorCollisionState {
    /// Whether a collision is standing, which is the whole of what the
    /// manoeuvre layer asks.
    #[must_use]
    pub fn collided(&self) -> bool {
        self.consecutive != 0
    }

    /// Start an update: the partner handle is cleared before anything tests it.
    ///
    /// `0x10038FA2`, and it matters that this is at the **top** — the mutual
    /// arm reads other actors' partners, so a handle left over from last tick
    /// would resolve a pair that had already separated.
    pub fn begin_update(&mut self) {
        self.partner = None;
    }

    /// Record a collision against `other`.
    pub fn collide(&mut self, other: usize) {
        self.consecutive += 1;
        self.partner = Some(other);
    }

    /// Record a collision with the world.
    ///
    /// The counter moves exactly as it does for an actor; what is absent is the
    /// partner handle, because `+0x7C` names an entry in the actor table and a
    /// building has none. The counter alone is what *forces* the unstick, so a
    /// Mech is unstuck from a wall by the same rule that unsticks it from
    /// another Mech — but **the absence itself is read**: the unstick's second
    /// attempt at `0x1006308F` runs only when `+0x7C` is `-1`, which is to say
    /// only when what was hit was world geometry. See
    /// [`crate::manoeuvre::UnstickContext`].
    pub fn collide_with_world(&mut self) {
        self.consecutive += 1;
    }

    /// Record an update that found nothing, or one this actor was not eligible
    /// for. Both clear.
    pub fn clear(&mut self) {
        self.consecutive = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vector3 {
        Vector3 { x, y: 0.0, z }
    }

    fn actor(index: usize, x: f32, z: f32, radius: f32) -> CollisionActor {
        CollisionActor {
            index,
            position: at(x, z),
            velocity: Vector3::default(),
            radius,
            collidable: true,
            wreck: false,
            partner: None,
            flies: false,
        }
    }

    /// **The magnitude is not a length and the difference is not rounding.**
    ///
    /// Exact on an axis and low off one: 1.25 against a true 1.4142 on the
    /// square's diagonal and 1.5 against 1.7321 on the cube's. It gates the
    /// impact damage and measures the separation, so a reimplementation that
    /// quietly used `sqrt` would both damage differently and touch at a
    /// different distance on every off-axis collision in the game.
    #[test]
    fn the_approximate_magnitude_is_exact_on_an_axis_and_low_on_a_diagonal() {
        assert_eq!(approximate_magnitude(5.0, 0.0, 0.0), 5.0);
        assert_eq!(approximate_magnitude(0.0, -5.0, 0.0), 5.0);
        assert_eq!(approximate_magnitude(0.0, 0.0, 5.0), 5.0);

        // max + (mid + min) / 4, and the two smaller components are
        // interchangeable because they are summed.
        assert_eq!(approximate_magnitude(1.0, 1.0, 0.0), 1.25);
        assert_eq!(approximate_magnitude(1.0, 0.0, 1.0), 1.25);
        assert_eq!(approximate_magnitude(1.0, 1.0, 1.0), 1.5);
        assert!(approximate_magnitude(1.0, 1.0, 0.0) < 2.0_f32.sqrt());
        assert!(approximate_magnitude(1.0, 1.0, 1.0) < 3.0_f32.sqrt());

        // Signs never reach the result; every component is made absolute first.
        assert_eq!(
            approximate_magnitude(-3.0, 4.0, -12.0),
            approximate_magnitude(3.0, -4.0, 12.0)
        );
    }

    /// The ordinary arm, and the boundary is the interesting half: the
    /// comparison is strict, so two actors **exactly** touching are not
    /// colliding. That is what stops a resolved pair from re-colliding on the
    /// next tick and pushing each other apart for ever.
    #[test]
    fn the_ordinary_arm_tests_the_sum_of_radii_strictly() {
        let mover = actor(1, 0.0, 0.0, 500.0);
        let other = actor(0, 0.0, 0.0, 400.0);

        // Clear of the sum: nothing.
        assert!(classic_actor_sweep(&mover, at(0.0, 901.0), &[other]).is_none());

        // Exactly the sum: still nothing. The comparison is strict, which is
        // what stops a pair the sweep has just placed at exactly this distance
        // from colliding again on the next tick and being pushed apart for ever.
        assert!(
            classic_actor_sweep(&mover, at(0.0, 900.0), &[other]).is_none(),
            "exactly the sum of the radii is not a collision"
        );

        // A unit inside it is.
        let inside = classic_actor_sweep(&mover, at(0.0, 899.0), &[other])
            .expect("a unit inside the sum collides");
        assert_eq!(inside.other, 0);
    }

    /// The resolution puts the mover **exactly** on the other actor's sphere,
    /// measured from the other actor rather than backed off along the path —
    /// so it does not matter how deep the candidate had penetrated.
    #[test]
    fn the_resolution_places_the_mover_exactly_touching() {
        let mover = actor(1, 0.0, 0.0, 500.0);
        let deep = classic_actor_sweep(&mover, at(0.0, 10.0), &[actor(0, 0.0, 0.0, 400.0)])
            .expect("deeply overlapped");
        let shallow = classic_actor_sweep(&mover, at(0.0, 890.0), &[actor(0, 0.0, 0.0, 400.0)])
            .expect("barely overlapped");
        assert_eq!(deep.position, at(0.0, 900.0));
        assert_eq!(shallow.position, at(0.0, 900.0));
        assert_eq!(
            deep.normal,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            }
        );
    }

    /// Two actors at the same point have no recoverable direction, and the
    /// original substitutes `+Z` rather than leaving a zero normal. A zero
    /// normal would leave them coincident and publish a contact normal the
    /// damage resolver bands as a side hit.
    #[test]
    fn coincident_actors_separate_along_positive_z() {
        let mover = actor(1, 0.0, 0.0, 500.0);
        let hit = classic_actor_sweep(&mover, at(0.0, 0.0), &[actor(0, 0.0, 0.0, 400.0)])
            .expect("coincident actors collide");
        assert_eq!(
            hit.normal,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            }
        );
        assert_eq!(hit.position, at(0.0, 900.0));
    }

    /// **The push has a floor and the damage does not.** Two actors that meet at
    /// no relative speed take no impact damage — the gate is a strict `> 2.0` on
    /// the same quantity — and are still pushed apart, because the floor is
    /// applied to the push alone.
    #[test]
    fn a_standstill_collision_still_pushes_but_does_not_damage() {
        let mover = actor(1, 0.0, 0.0, 500.0);
        let hit = classic_actor_sweep(&mover, at(0.0, 100.0), &[actor(0, 0.0, 0.0, 400.0)])
            .expect("overlapped");
        assert_eq!(hit.relative_speed, 0.0);
        assert_eq!(
            hit.push,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: PUSH_SPEED_FLOOR
            }
        );
        assert_eq!(
            crate::damage::classic_impact_damage(hit.relative_speed),
            None,
            "the damage gate is not floored"
        );
    }

    /// Above the floor the push is half the relative speed, and it **replaces**
    /// the mover's velocity rather than adding to it — so a Mech that runs into
    /// something is stopped dead and thrown back out at half the closing speed.
    #[test]
    fn the_push_is_half_the_relative_speed_and_replaces_the_velocity() {
        let mut mover = actor(1, 0.0, 0.0, 500.0);
        mover.velocity = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -40.0,
        };
        let mut other = actor(0, 0.0, 0.0, 400.0);
        other.velocity = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 20.0,
        };

        let hit = classic_actor_sweep(&mover, at(0.0, 100.0), &[other]).expect("overlapped");
        assert_eq!(hit.relative_speed, 60.0);
        assert_eq!(
            hit.push.z, 30.0,
            "half the closing speed, and outward along the normal rather than              along the mover's own -40"
        );
        assert_eq!(hit.push.z * RETRY_PUSH_SCALE, 60.0);
    }

    /// **The mutual-resolution arm does no distance test.** The earlier actor in
    /// the table resolved the pair on its own pass and recorded this one; this
    /// is the later actor taking the same resolution from the other side. By
    /// then they are exactly touching, so a distance test would find nothing and
    /// the second actor would never be separated.
    #[test]
    fn the_mutual_arm_resolves_a_pair_the_earlier_actor_already_separated() {
        let mover = actor(3, 0.0, 900.0, 500.0);
        let mut partner = actor(0, 0.0, 0.0, 400.0);
        partner.partner = Some(3);

        // Exactly touching: the ordinary arm would decline.
        assert!(
            classic_actor_sweep(&mover, at(0.0, 900.0), &[actor(0, 0.0, 0.0, 400.0)]).is_none()
        );
        let hit = classic_actor_sweep(&mover, at(0.0, 900.0), &[partner])
            .expect("the mutual arm does not test distance");
        assert_eq!(hit.other, 0);
    }

    /// The mutual arm is **ordered**, and the order is by table position. Only
    /// an actor earlier in the table can hand its resolution on, which is what
    /// stops the two halves of a pair resolving each other in a loop.
    #[test]
    fn the_mutual_arm_only_accepts_an_earlier_actor() {
        let mover = actor(0, 0.0, 900.0, 500.0);
        let mut later = actor(3, 0.0, 0.0, 400.0);
        later.partner = Some(0);
        assert!(
            classic_actor_sweep(&mover, at(0.0, 900.0), &[later]).is_none(),
            "a later actor's partner handle is not taken"
        );
    }

    /// An actor with no movement object, one the removal flag has been set on,
    /// and the mover itself are all skipped — and skipping is `continue` rather
    /// than `return`, so a later actor is still found.
    #[test]
    fn the_sweep_skips_itself_and_uncollidable_actors_without_giving_up() {
        let mover = actor(2, 0.0, 0.0, 500.0);
        let mut removed = actor(0, 0.0, 100.0, 400.0);
        removed.collidable = false;
        let table = [
            removed,
            actor(2, 0.0, 0.0, 500.0),
            actor(1, 0.0, 200.0, 400.0),
        ];
        let hit = classic_actor_sweep(&mover, at(0.0, 0.0), &table)
            .expect("the third candidate is found");
        assert_eq!(hit.other, 1);
    }

    /// **A wreck in reach is scattered, and the walk ends there.** Both arms
    /// test the candidate's lifecycle for `4` after the reach test and before
    /// any resolution (`0x10034A31`, `0x10034C54`), call `0x1003551A` and
    /// return with nothing struck, so the mover is not pushed and an actor
    /// later in the table is not tested on this pass. A wreck out of reach
    /// is passed over like anything else.
    #[test]
    fn a_wreck_in_reach_is_scattered_and_ends_the_sweep() {
        let mover = actor(2, 0.0, 0.0, 500.0);
        let mut wreck = actor(0, 0.0, 100.0, 400.0);
        wreck.wreck = true;
        let table = [wreck, actor(1, 0.0, 200.0, 400.0)];
        assert_eq!(
            classic_actor_sweep_outcome(&mover, at(0.0, 0.0), &table),
            ActorSweep::Scattered(0)
        );
        assert!(
            classic_actor_sweep(&mover, at(0.0, 0.0), &table).is_none(),
            "nothing is struck, the live actor behind it included"
        );

        let mut distant = actor(0, 0.0, 5_000.0, 400.0);
        distant.wreck = true;
        let hit = classic_actor_sweep(
            &mover,
            at(0.0, 0.0),
            &[distant, actor(1, 0.0, 200.0, 400.0)],
        )
        .expect("a wreck out of reach is passed over");
        assert_eq!(hit.other, 1);
    }

    /// **The normal is negated and the torso is subtracted**, and both change
    /// which section takes the damage.
    ///
    /// An actor struck from dead ahead has a contact normal pointing back at it
    /// along `-Z`, so negating gives `+Z` and a bearing of zero — the front, and
    /// `classic_collision_hits` bands zero as the right torso. Twist the torso
    /// ninety degrees and the same physical contact lands on an arm instead.
    #[test]
    fn the_contact_bearing_negates_the_normal_and_subtracts_the_torso() {
        let ahead = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        };
        assert_eq!(classic_contact_bearing(ahead, 0.0, 0.0), 0.0);

        // The mover's own heading comes out, so a bearing is in its frame.
        assert_eq!(classic_contact_bearing(ahead, 90.0, 0.0), -90.0);

        // And so does the torso pan, on top of the heading.
        assert_eq!(classic_contact_bearing(ahead, 0.0, 90.0), -90.0);

        // Struck from its right: the normal points out to `+X`, negated to `-X`,
        // which is -90 and the right arm.
        let right = Vector3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        };
        let bearing = classic_contact_bearing(right, 0.0, 0.0);
        assert_eq!(bearing, -90.0);
        assert_eq!(
            crate::damage::classic_collision_hits(0.0, bearing, 4.0, 50, Some(50)),
            crate::damage::CollisionHitSet::One(crate::damage::CollisionHit {
                location: crate::damage::BodyLocation::RightArm,
                damage: 4.0,
            })
        );
    }

    /// The extension blends the two authored extents by how vertical the travel
    /// is, so neither is ever used alone.
    #[test]
    fn the_sweep_extension_blends_the_two_authored_extents() {
        // Flat: the collision radius, exactly.
        assert_eq!(classic_sweep_extension(0.0, 760.0, 500.0), 500.0);
        // Straight up or down: the vertical extent, exactly, and the sign of the
        // direction does not matter because the blend takes its magnitude.
        assert_eq!(classic_sweep_extension(1.0, 760.0, 500.0), 760.0);
        assert_eq!(classic_sweep_extension(-1.0, 760.0, 500.0), 760.0);
        // Halfway, which is where the two differ.
        assert_eq!(classic_sweep_extension(0.5, 760.0, 500.0), 630.0);
    }

    /// **A world contact deflects where an actor contact separates**, and that
    /// is the whole behavioural difference between the two halves of the solver.
    #[test]
    fn a_deflection_mirrors_the_travel_about_the_contact_normal() {
        let wall = Vector3 {
            x: -1.0,
            y: 0.0,
            z: 0.0,
        };

        // Head-on into a wall: straight back.
        let head_on = Vector3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        };
        assert_eq!(
            classic_deflection(head_on, wall),
            Vector3 {
                x: -1.0,
                y: 0.0,
                z: 0.0
            }
        );

        // Glancing: the component along the wall survives untouched, which is
        // what turns a collision into a slide.
        let glancing = Vector3 {
            x: 1.0,
            y: 0.0,
            z: 1.0,
        };
        let slid = classic_deflection(glancing, wall);
        assert_eq!(slid.z, 1.0, "the along-wall component is untouched");
        assert_eq!(slid.x, -1.0, "the into-wall component is reversed");

        // Travelling parallel to a wall is not deflected at all.
        let parallel = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        assert_eq!(classic_deflection(parallel, wall), parallel);
    }

    /// A segment that begins inside a volume has no entry face, so the query
    /// reports no normal and the original builds one from the collider's centre.
    #[test]
    fn a_contact_with_no_face_takes_its_normal_from_the_colliders_centre() {
        let centre = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let contact = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 250.0,
        };
        assert_eq!(
            classic_contact_normal_from_centre(centre, contact),
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            }
        );
        // Coincident with the centre: the same `+Z` substitute the actor sweep
        // uses, for the same reason.
        assert_eq!(
            classic_contact_normal_from_centre(centre, centre),
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            }
        );
    }

    /// **A contact does not stop an actor where it stood.** It is backed off the
    /// obstacle by its own extent and then slid along the deflection by a
    /// quarter of the travel it had left, which is what lets a Mech walk along a
    /// wall instead of sticking to it.
    #[test]
    fn a_world_contact_backs_off_and_slides_the_remainder() {
        let origin = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        // Travelling along +Z into a wall whose face points back at -Z.
        let direction = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let normal = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        };
        let hit = classic_world_contact(
            SweptPath {
                origin,
                direction,
                travel: 100.0,
                extension: 400.0,
            },
            500.0,
            normal,
            40.0,
            7,
        );

        // Backed off by the extension: 500 struck, 400 of it the actor's own
        // size, so the actor's centre stops at 100.
        // Travel was 100 and the clip is 100, so nothing is left to slide.
        assert_eq!(
            hit.position,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0
            }
        );
        // A quarter of the incoming speed, reversed, along the deflection.
        assert_eq!(
            hit.velocity,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 10.0
            }
        );
        assert_eq!(hit.collider, 7);
    }

    /// The slide, on its own: a glancing contact with travel left over carries
    /// the remainder along the wall rather than into it.
    #[test]
    fn leftover_travel_slides_along_the_obstacle() {
        let origin = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let direction = Vector3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        };
        // A wall facing -X, struck 100 in, with the actor 40 wide and 200 of
        // travel wanted: 60 of it is left over.
        let normal = Vector3 {
            x: -1.0,
            y: 0.0,
            z: 0.0,
        };
        let hit = classic_world_contact(
            SweptPath {
                origin,
                direction,
                travel: 200.0,
                extension: 40.0,
            },
            100.0,
            normal,
            0.0,
            1,
        );
        // Clipped to 60, leftover 140, a quarter of which is 35 — back along the
        // reflection, which for a head-on contact is straight back.
        assert_eq!(hit.position.x, 60.0 - 35.0);
    }

    /// **The ground is not an obstacle**, and without this rule every actor is
    /// in contact on every update: the swept query tests the same geometry an
    /// actor stands on, and walking sweeps along it continuously.
    #[test]
    fn an_upward_contact_near_the_ground_is_not_a_collision() {
        // Standing on it.
        assert!(classic_contact_is_ground(1.0, 0.0));
        // Stepping up onto something a little higher, which is what the upper
        // bound is for.
        assert!(classic_contact_is_ground(1.0, 999.0));
        // A wall: the normal is horizontal however close the ground is.
        assert!(!classic_contact_is_ground(0.0, 0.0));
        assert!(!classic_contact_is_ground(GROUND_CONTACT_NORMAL_Y, 0.0));
        // Far below the world: a landing is a real contact, not a dismissal.
        assert!(!classic_contact_is_ground(1.0, -10_000.0));
        // And far above it.
        assert!(!classic_contact_is_ground(1.0, 1_000.0));
    }

    /// A contact closer than the actor's own extent puts it **behind** where it
    /// started, which is the original's arithmetic taken at face value: the
    /// obstacle is already inside the actor, so the actor is pushed back out of
    /// it.
    ///
    /// It is asserted because it is the sharpest edge in this module. Flooring
    /// it at zero — which was tried — trades a divergence for permanent
    /// stickiness, and neither is the original. See
    /// `docs/behavior/actor-collision.md` for why the integration is gated.
    #[test]
    fn a_contact_inside_the_actors_own_extent_pushes_it_back_out() {
        let origin = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let direction = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let normal = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        };
        // Struck 10 units in by an actor 600 wide, wanting to travel 8.
        let hit = classic_world_contact(
            SweptPath {
                origin,
                direction,
                travel: 8.0,
                extension: 600.0,
            },
            10.0,
            normal,
            0.0,
            1,
        );
        // Clipped to -590, and the leftover is 8 - -590 = 598, a quarter of
        // which slides back along the reflection.
        assert_eq!(hit.position.z, -590.0 - 598.0 / SLIDE_DIVISOR);
    }

    /// The counter is **consecutive**: any update that finds nothing clears it,
    /// which is what makes "am I stuck" a question the manoeuvre layer can ask
    /// of one integer.
    #[test]
    fn the_counter_counts_consecutive_updates_and_clears_on_the_first_miss() {
        let mut state = ActorCollisionState::default();
        assert!(!state.collided());

        state.begin_update();
        state.collide(4);
        assert_eq!(state.consecutive, 1);
        assert_eq!(state.partner, Some(4));
        assert!(state.collided());

        state.begin_update();
        assert_eq!(
            state.partner, None,
            "the partner handle clears every update"
        );
        state.collide(4);
        assert_eq!(state.consecutive, 2);

        state.begin_update();
        state.clear();
        assert!(!state.collided());
        assert_eq!(state.consecutive, 0);
    }
}
