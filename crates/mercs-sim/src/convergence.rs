//! Where a volley is aimed: the convergence point, and the geometry that
//! turns it into one direction per muzzle.
//!
//! **A departure with a lever, and the owner has settled which**
//! ([ADR 0018](../../../docs/decisions/0018-weapon-convergence.md)). The
//! original converges too, on another point: the creator aims every
//! projectile from its muzzle at the aim distance along the aim ray
//! (`0x1006DD6D`, read 2026-09-19), a ramp that follows what the reticle ray
//! met within 0.2 s and drifts out to 50,000 over 20 s otherwise. Over open
//! ground that is nearly parallel, which is the owner's memory of arm lasers
//! landing wide up close and closing in with range. The ADR first read the
//! original as parallel; the amendment corrects it.
//!
//! The argument for the departure is in the ADR and is short: on a Timber
//! Wolf the muzzles bracket the reticle by about seven degrees at 3,000
//! units, so a volley that does not converge on what the crosshair is over
//! misses where it shows. The shipped policy casts the ray when a cycle
//! opens and converges on what it meets, with no ramp.
//!
//! [`Convergence::Classic`] restores the original's point for the player.
//! **An AI actor takes the original's point under either policy**, at the
//! owner's decision of 2026-09-19, so that the closing aim's error carries
//! into where its volley goes.
//!
//! # What is invented, and it is one number
//!
//! The convergence point itself is not invented: it is what the aim ray
//! meets, which is the same question a shot asks of the same candidates.
//! [`MINIMUM_CONVERGENCE_DISTANCE`] is invented, and it is the only number
//! here that is. See its own documentation.

use crate::movement::Vector3;
use mercs_maths::Maths;

/// How far along the aim the convergence point is put when the ray meets
/// nothing at all.
///
/// **Not a range and not a stand-in for one**: it is the distance at which
/// convergence stops being distinguishable from parallel fire, so that a
/// pilot aiming at open sky fires nearly as the original does, whose aim
/// distance rests at 50,000 there. At two kilometres a
/// muzzle 384 units off the aim needs `0.11°` to reach the point, against
/// the seven degrees it is out at the range a fight is decided at.
///
/// It is deliberately past every weapon's reach — the longest lifetime in
/// the catalog carries no round this far — so nothing about where a shot
/// lands depends on the exact figure.
pub const UNOBSTRUCTED_AIM_DISTANCE: f32 = 200_000.0;

/// The nearest a volley is allowed to converge, in world units — a hundred
/// metres, at this project's hundred units to the metre.
///
/// **Invented, and labelled as invented**, which ADR 0018 asked for by name.
/// Nothing in the archive authors a convergence distance, because nothing in
/// the archive converges. What it is for is geometric: two arm muzzles 760
/// units apart converging on a point five metres ahead cross at better than
/// eighty degrees, and a volley that visibly crosses in front of the
/// cockpit looks like a fault rather than an aim.
///
/// A hundred metres is the low end of the engagement bands the per-actor
/// `GPS` record authors — slots 1 to 3 run 100 m to 600 m — so it is at
/// least anchored to a number the game itself uses, rather than to nothing.
/// It is not a claim that the original used it.
///
/// **The owner asked for it behind its own switch** so it can be flown at
/// several values: `MERCS_CONVERGENCE_MINIMUM=<units>` sets it and
/// `MERCS_CONVERGENCE_MINIMUM=off` removes the floor entirely. See
/// [`StandIns::convergence_minimum`](crate::mission_runtime::StandIns::convergence_minimum).
pub const MINIMUM_CONVERGENCE_DISTANCE: f32 = 10_000.0;

/// Whether a volley converges on what the crosshair is over, or leaves every
/// muzzle along the torso's aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Convergence {
    /// **The project's, and the shipped one.** Every weapon of a cycle is
    /// aimed from its own muzzle at the point the aim ray met when the
    /// trigger was pulled.
    #[default]
    Converged,
    /// **The recovered path**, restored by `MERCS_CONVERGENCE=classic`:
    /// every weapon is aimed at the point the aim distance names along the
    /// aim, taken as each shot leaves (`0x1006DD6D`). Parallel fire until
    /// 2026-09-19, when the reading found the creator's convergence.
    Classic,
}

/// The point a cycle converges on: `distance` along `direction` from
/// `origin`, never nearer than `minimum`.
///
/// `distance` is what the aim ray met, or [`UNOBSTRUCTED_AIM_DISTANCE`] when
/// it met nothing. `minimum` is [`MINIMUM_CONVERGENCE_DISTANCE`] or whatever
/// the run's own floor is, and a non-positive floor is no floor.
///
/// `direction` is taken as a unit vector, which every caller's is: it comes
/// from `MechState::aim_direction`, whose components are a sine and a cosine
/// pair.
#[must_use]
pub fn convergence_point(
    origin: Vector3,
    direction: Vector3,
    distance: f32,
    minimum: f32,
) -> Vector3 {
    let reach = if distance.is_finite() {
        distance.max(minimum.max(0.0))
    } else {
        UNOBSTRUCTED_AIM_DISTANCE
    };
    Vector3 {
        x: origin.x + direction.x * reach,
        y: origin.y + direction.y * reach,
        z: origin.z + direction.z * reach,
    }
}

/// The unit direction from a muzzle to the convergence point, or `None`
/// where the two coincide.
///
/// **`None` is the caller's cue to keep the parallel aim**, and it is not a
/// theoretical case: a muzzle can sit exactly on a point the ray met at zero
/// distance when the pilot is inside the volume they are shooting at.
#[must_use]
pub fn direction_to(muzzle: Vector3, point: Vector3) -> Option<Vector3> {
    let (dx, dy, dz) = (point.x - muzzle.x, point.y - muzzle.y, point.z - muzzle.z);
    let length = (dx * dx + dy * dy + dz * dz).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    Some(Vector3 {
        x: dx / length,
        y: dy / length,
        z: dz / length,
    })
}

/// A launch velocity turned onto a new direction, keeping its speed.
///
/// The speed **is** recovered — weapon record `+0x3C` — so convergence turns
/// the vector and does not rescale it. Computing the velocity again from the
/// class would give the same number by a longer road and one more place for
/// the two to disagree.
#[must_use]
pub fn velocity_along(velocity: Vector3, direction: Vector3) -> Vector3 {
    let speed =
        (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
    Vector3 {
        x: direction.x * speed,
        y: direction.y * speed,
        z: direction.z * speed,
    }
}

/// The angle between two unit vectors, in degrees.
///
/// The aim diagnostic reads this: the angle each muzzle needs to reach the
/// point. It read `0.000°` for every muzzle under the parallel fire this
/// project first took for the original's.
#[must_use]
pub fn angle_between_degrees(a: Vector3, b: Vector3) -> f32 {
    let dot = a.x * b.x + a.y * b.y + a.z * b.z;
    let length = ((a.x * a.x + a.y * a.y + a.z * a.z) * (b.x * b.x + b.y * b.y + b.z * b.z)).sqrt();
    if length <= f32::EPSILON {
        return 0.0;
    }
    (dot / length).clamp(-1.0, 1.0).arccosine().to_degrees()
}

/// How much of an AI pilot's aim error survives one tick, best pilot and
/// worst.
///
/// **Invented, and the mechanism is invented with them** — ADR 0018 decided
/// that an AI's aim should *close* on its target over time rather than be
/// right or wrong at each opportunity, and nothing in the module works that
/// way, so there is nothing to recover. What is authored is the skill byte
/// the rate is hung on: `GPS` slot 4, `1..=6` with one the best, which until
/// now drove three manoeuvre gates and nothing about gunnery at all.
///
/// The two figures are settle times read backwards. At the 181 ticks a
/// second [`HEADING_TICKS_PER_SECOND`](crate::movement::HEADING_TICKS_PER_SECOND)
/// counts, retaining `0.9676` of the error each tick leaves five per cent of
/// it after half a second, and `0.9945` leaves the same after three. So the
/// best pilot in the game settles onto a target in about half a second and
/// the worst takes six times as long, and in between a target that keeps
/// opening the error faster than the pilot closes it is never squarely aimed
/// at. That is the whole of *speed is life*.
///
/// **The trap the ADR names is in the data, not here**: 316 of the archive's
/// 469 `GPS` records author skill `1`, so a shipped scene shows almost none
/// of this ladder and a build tuned on one mission is tuned against the best
/// pilots in the game. The spread lives in the campaign's difficulty
/// progression.
pub const CLOSING_RETAINED_BEST: f32 = 0.9676;
/// The worst pilot's share of its aim error retained per tick; see
/// [`CLOSING_RETAINED_BEST`].
pub const CLOSING_RETAINED_WORST: f32 = 0.9945;

/// The worst skill byte the `GPS` record authors, `6`; `1` is the best.
pub const WORST_SKILL: u8 = 6;

/// What one tick leaves of an AI pilot's aim error, for an authored skill
/// byte.
///
/// Linear between [`CLOSING_RETAINED_BEST`] at skill `1` and
/// [`CLOSING_RETAINED_WORST`] at skill [`WORST_SKILL`]. A byte outside the
/// authored range is clamped rather than rejected, because a record this
/// project has not seen is not a reason for an actor to aim perfectly.
#[must_use]
pub fn retained_per_tick(skill: u8) -> f32 {
    let steps = f32::from(WORST_SKILL - 1);
    let along = f32::from(skill.clamp(1, WORST_SKILL) - 1) / steps;
    CLOSING_RETAINED_BEST + (CLOSING_RETAINED_WORST - CLOSING_RETAINED_BEST) * along
}

/// The bearing and elevation from one point to another, in degrees: the
/// bearing `atan2(dx, dz)` as every other bearing in this crate, and the
/// elevation positive upward.
#[must_use]
pub fn angles_to(from: Vector3, to: Vector3) -> (f32, f32) {
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let flat = (dx * dx + dz * dz).sqrt();
    let bearing = dx.arctangent2(dz).to_degrees();
    let elevation = if flat <= f32::EPSILON && dy == 0.0 {
        0.0
    } else {
        dy.arctangent2(flat).to_degrees()
    };
    (bearing, elevation)
}

/// **Where an AI actor's aim actually is**, against where its target
/// actually is.
///
/// The state is the error rather than the aim, which is what makes the rule
/// short: the target's own movement *opens* the error, and the pilot
/// *closes* it by a fraction that its skill decides. A stationary target
/// opens nothing and is settled onto; one moving straight at the actor opens
/// almost nothing; one crossing fast opens the bearing faster than the pilot
/// closes it and is hit by little of a volley, with the occasional catch-up
/// when it turns.
///
/// **Only the target's movement opens it, and that is the whole design.**
/// The first build measured the change in bearing tick over tick, which was
/// wrong in a way a soak found at once: an actor circling its own target
/// changes the bearing to it as fast as the target could, so every actor
/// that manoeuvred spoiled its own aim and the AI's fire fell by a factor of
/// seven. Both angles are therefore measured from the actor's aim node **as
/// it stands now**, to where the target is now and to where it was — so what
/// the actor does with its own feet cannot open the error, and what the
/// target does with its own can.
///
/// **Alive only with convergence on.** Under [`Convergence::Classic`] an
/// actor aims exactly at its target every tick, as it did before, and this
/// is left at zero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClosingAim {
    /// How far the actor's aim is off the true bearing, in degrees.
    pub yaw_error_degrees: f32,
    /// How far it is off the true elevation, in degrees.
    pub pitch_error_degrees: f32,
    /// Where the target was on the last tick, or `None` on the first tick
    /// against this target — where the error opens by nothing, because there
    /// is nowhere for it to have moved from.
    pub previous_target: Option<Vector3>,
}

impl ClosingAim {
    /// Open the error by however far the target moved, close it by the
    /// pilot's share, and return the bearing and elevation to aim at.
    ///
    /// `signed` wraps an angle difference into `-180..=180`; the caller
    /// supplies its own so this module does not grow a second copy of the
    /// steering kernel's.
    pub fn close(
        &mut self,
        from: Vector3,
        target: Vector3,
        retained: f32,
        signed: impl Fn(f32) -> f32,
    ) -> (f32, f32) {
        let (bearing, elevation) = angles_to(from, target);
        if let Some(previous) = self.previous_target {
            let (was_bearing, was_elevation) = angles_to(from, previous);
            self.yaw_error_degrees += signed(bearing - was_bearing);
            self.pitch_error_degrees += elevation - was_elevation;
        }
        self.previous_target = Some(target);
        self.yaw_error_degrees *= retained;
        self.pitch_error_degrees *= retained;
        (
            bearing + self.yaw_error_degrees,
            elevation + self.pitch_error_degrees,
        )
    }

    /// Forget the target: the next tick opens the error by nothing.
    ///
    /// **The error itself is kept**, which is deliberate. An actor that
    /// loses sight of one target and picks up another does not get a free
    /// squarely-aimed shot for having switched.
    pub fn lost_the_target(&mut self) {
        self.previous_target = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// The floor is a floor and nothing else: a ray that met something
    /// beyond it keeps its own distance, one that met something inside it is
    /// pushed out to it, and a run with no floor keeps whatever it met.
    #[test]
    fn the_minimum_pushes_a_near_point_out_and_leaves_a_far_one() {
        let origin = v(0.0, 0.0, 0.0);
        let forward = v(0.0, 0.0, 1.0);
        let far = convergence_point(origin, forward, 40_000.0, MINIMUM_CONVERGENCE_DISTANCE);
        assert_eq!(far.z, 40_000.0);
        let near = convergence_point(origin, forward, 500.0, MINIMUM_CONVERGENCE_DISTANCE);
        assert_eq!(near.z, MINIMUM_CONVERGENCE_DISTANCE);
        let unfloored = convergence_point(origin, forward, 500.0, 0.0);
        assert_eq!(unfloored.z, 500.0);
    }

    /// A ray that met nothing puts the point where convergence and parallel
    /// fire are the same thing.
    #[test]
    fn an_unobstructed_ray_converges_at_the_far_point() {
        let point = convergence_point(
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 1.0),
            f32::INFINITY,
            MINIMUM_CONVERGENCE_DISTANCE,
        );
        assert_eq!(point.z, UNOBSTRUCTED_AIM_DISTANCE);
        // The arm muzzle's own offset, at the far point: under a tenth of a
        // degree, where parallel fire is out by seven at fighting range.
        let muzzle = v(384.0, 0.0, 0.0);
        let converged = direction_to(muzzle, point).unwrap();
        assert!(
            angle_between_degrees(converged, v(0.0, 0.0, 1.0)) < 0.2,
            "{converged:?}"
        );
    }

    /// Two muzzles either side of the aim both point at the same place, and
    /// they toe in rather than out.
    #[test]
    fn two_muzzles_toe_in_onto_one_point() {
        let point = v(0.0, 0.0, 30_000.0);
        let left = direction_to(v(-384.0, 0.0, 0.0), point).unwrap();
        let right = direction_to(v(384.0, 0.0, 0.0), point).unwrap();
        assert!(left.x > 0.0, "the left muzzle aims right: {left:?}");
        assert!(right.x < 0.0, "the right muzzle aims left: {right:?}");
        let angle = angle_between_degrees(left, v(0.0, 0.0, 1.0));
        assert!((angle - 0.733).abs() < 0.01, "{angle}");
    }

    /// The speed the catalog fixed survives being turned.
    #[test]
    fn turning_a_velocity_keeps_its_speed() {
        let velocity = v(0.0, 0.0, 1_500.0);
        let turned = velocity_along(
            velocity,
            direction_to(v(0.0, 0.0, 0.0), v(3.0, 4.0, 0.0)).unwrap(),
        );
        let speed = (turned.x * turned.x + turned.y * turned.y + turned.z * turned.z).sqrt();
        assert!((speed - 1_500.0).abs() < 1e-2, "{speed}");
        assert!((turned.x - 900.0).abs() < 1e-2, "{turned:?}");
    }

    /// A muzzle standing on the convergence point has no direction to offer,
    /// and the caller is told so rather than handed a zero vector.
    #[test]
    fn a_muzzle_on_the_point_has_no_direction() {
        assert!(direction_to(v(1.0, 2.0, 3.0), v(1.0, 2.0, 3.0)).is_none());
    }

    /// The skill byte runs the right way round: `1` is the best pilot and
    /// keeps least of its error, `6` the worst and keeps most, and a byte
    /// outside the authored range does not make an actor a marksman.
    #[test]
    fn the_best_skill_closes_fastest_and_a_wild_byte_is_clamped() {
        assert!((retained_per_tick(1) - CLOSING_RETAINED_BEST).abs() < 1e-6);
        assert!((retained_per_tick(6) - CLOSING_RETAINED_WORST).abs() < 1e-6);
        assert!(retained_per_tick(1) < retained_per_tick(3));
        assert!(retained_per_tick(3) < retained_per_tick(6));
        assert_eq!(retained_per_tick(0), retained_per_tick(1));
        assert_eq!(retained_per_tick(200), retained_per_tick(6));
    }

    /// The firing window an AI actor is gated on,
    /// `mission_runtime::AI_AIM_WINDOW_DEGREES`. Named here rather than
    /// imported so this module keeps no dependency on the runtime.
    const AI_WINDOW: f32 = 10.0;

    fn signed(angle: f32) -> f32 {
        let mut a = angle % 360.0;
        if a > 180.0 {
            a -= 360.0;
        }
        if a < -180.0 {
            a += 360.0;
        }
        a
    }

    /// A target that does not move is settled onto, and the best pilot gets
    /// there about six times faster than the worst.
    #[test]
    fn a_still_target_is_settled_onto_and_skill_decides_how_fast() {
        let settle = |skill: u8| {
            let retained = retained_per_tick(skill);
            let mut aim = ClosingAim {
                yaw_error_degrees: 10.0,
                ..ClosingAim::default()
            };
            let (here, there) = (v(0.0, 0.0, 0.0), v(0.0, 0.0, 30_000.0));
            for tick in 0..2_000 {
                let (bearing, _) = aim.close(here, there, retained, signed);
                if bearing.abs() <= 0.5 {
                    return tick;
                }
            }
            i32::MAX
        };
        let (best, worst) = (settle(1), settle(6));
        assert!(
            best < 100,
            "the best pilot settles in half a second: {best}"
        );
        assert!(worst > 5 * best, "the worst is six times slower: {worst}");
    }

    /// **Speed is life**, and the geometry is what says so. A target
    /// circling at thirty metres a second opens the bearing by how fast it
    /// crosses *divided by the range*, so the same speed is nothing at four
    /// hundred metres and beats the best pilot in the game inside about
    /// thirty.
    ///
    /// The steady state is the opening rate over `1 - retained`. Measured:
    /// against skill `1` a thirty-metre-a-second crosser leaves a residual of
    /// `9.5°` at thirty metres and `0.7°` at four hundred, so the ten-degree
    /// firing window closes somewhere just inside thirty metres — which is
    /// knife range, and is the honest reading of how much this protects a
    /// strafing target from the **best** pilot in the game. Against the worst
    /// it protects one at any range.
    #[test]
    fn a_close_crosser_stays_ahead_of_the_best_pilot_and_a_far_one_does_not() {
        // Thirty metres a second, at this project's hundred units to the
        // metre and 181 ticks to the second.
        const UNITS_A_TICK: f32 = 3_000.0 / 181.0;
        let residual = |radius: f32, skill: u8| {
            let retained = retained_per_tick(skill);
            let mut aim = ClosingAim::default();
            let here = v(0.0, 0.0, 0.0);
            let mut worst = 0.0f32;
            for tick in 0..4_000 {
                let angle = tick as f32 * UNITS_A_TICK / radius;
                let target = v(angle.sin() * radius, 0.0, angle.cos() * radius);
                let (aimed, _) = aim.close(here, target, retained, signed);
                let (bearing, _) = angles_to(here, target);
                if tick > 1_000 {
                    worst = worst.max(signed(aimed - bearing).abs());
                }
            }
            worst
        };
        let close = residual(2_000.0, 1);
        assert!(
            close > AI_WINDOW,
            "a crosser at thirty metres beats the best pilot: {close}"
        );
        let far = residual(40_000.0, 1);
        assert!(
            far < 1.0,
            "the same speed at four hundred metres is nothing: {far}"
        );
        // And the ladder: the worst pilot is beaten where the best is not.
        let far_worst = residual(40_000.0, 6);
        // The ladder's own ratio, which is `(1 - best) / (1 - worst)` and so
        // about six: `0.7°` for the best pilot at four hundred metres against
        // `4.3°` for the worst, which is more than a Mech's width at that
        // range and most of what separates the two.
        assert!(
            far_worst > far * 5.0,
            "skill decides the residual: {far_worst} against {far}"
        );
    }

    /// **An actor circling its own target does not spoil its own aim**,
    /// which is the fault the first build had and a soak found: the bearing
    /// changes as fast as a crossing target would make it change, and none
    /// of that is the target's doing.
    #[test]
    fn the_actor_moving_around_a_still_target_opens_nothing() {
        let retained = retained_per_tick(6);
        let mut aim = ClosingAim::default();
        let target = v(0.0, 0.0, 0.0);
        let mut worst = 0.0f32;
        for tick in 0..1_000 {
            // The actor walks a circle of 15,000 units about a target that
            // never moves, a degree of arc a tick.
            let angle = (tick as f32).to_radians();
            let here = v(angle.sin() * 15_000.0, 0.0, angle.cos() * 15_000.0);
            let (aimed, _) = aim.close(here, target, retained, signed);
            let (bearing, _) = angles_to(here, target);
            if tick > 200 {
                worst = worst.max(signed(aimed - bearing).abs());
            }
        }
        assert!(
            worst < 0.1,
            "the actor's own circling opened its aim by {worst}"
        );
    }

    /// Losing a target does not hand the actor a free shot: the error it had
    /// is carried onto the next one, and only the opening term is forgotten.
    #[test]
    fn losing_a_target_keeps_the_error_and_forgets_only_the_movement() {
        let mut aim = ClosingAim {
            yaw_error_degrees: 8.0,
            previous_target: Some(v(0.0, 0.0, 100.0)),
            ..ClosingAim::default()
        };
        aim.lost_the_target();
        assert!(aim.previous_target.is_none());
        // A target ninety degrees away opens nothing on the first tick, so
        // the aim is that target's own bearing plus the old error.
        let (aimed, _) = aim.close(v(0.0, 0.0, 0.0), v(100.0, 0.0, 0.0), 1.0, signed);
        assert!((aimed - 98.0).abs() < 1e-3, "{aimed}");
    }

    /// The elevation is measured the same way and closes the same way.
    #[test]
    fn the_elevation_closes_like_the_bearing() {
        let retained = retained_per_tick(1);
        let mut aim = ClosingAim {
            pitch_error_degrees: 8.0,
            ..ClosingAim::default()
        };
        let (here, there) = (v(0.0, 0.0, 0.0), v(0.0, 5_000.0, 10_000.0));
        let (_, truth) = angles_to(here, there);
        let mut aimed = 0.0;
        for _ in 0..200 {
            aimed = aim.close(here, there, retained, signed).1;
        }
        assert!((aimed - truth).abs() < 0.5, "{aimed} against {truth}");
    }
}
