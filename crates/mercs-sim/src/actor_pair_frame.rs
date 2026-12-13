//! **The actor sweep's pair test compares the two actors' origins** (wave
//! 5, V9; the owner's flight note of 2026-10-18: "It's also possible to
//! collide with a helicopter (bump into) when walking on the ground well
//! beneath it").
//!
//! Both original builds read the other actor's object position against the
//! mover's candidate, in the mutual arm and the ordinary arm alike (16-bit
//! `0x10034A5D`-`0x10034A9B` and `0x10034BF4`-`0x10034C3B`; 8-bit
//! `0x100264F3`-`0x1002651E` and `0x1002643A`-`0x10026464`), and the
//! candidate is the mover's own object position plus its step (the solver's
//! head, 16-bit `0x10034479`-`0x100344CB`, 8-bit `0x10025F42`-`0x10025F7B`).
//! An object's position is its origin, which the physical update rests
//! `MGEO` field 0 over its support. So the original never meets a
//! helicopter from the ground: `AIRCRFTA`'s origin is 10,000 up, a
//! Catapult's 654, and their radii sum to 1,640.
//!
//! **This project keeps an actor's position elsewhere**: a Mech's at its
//! feet, a vehicle's at its model frame, the root's authored height below
//! the origin (`ChassisSpec::rest_height`). `AIRCRFTA` authors its root at
//! 10,000, so its frame, and with it the sphere the sweep tested, sat on the
//! ground under a helicopter drawn 100 m up.
//!
//! [`PairFrame::Vehicles`], both presets' rule at `RULE` versions 30 to 79,
//! lifts both sides of every pair test with a shared-family vehicle in it
//! into the original's frame, runs the recovered sweep unchanged, and leaves
//! the answer in the mover's own frame, as `MissionRuntime::sweep_world`
//! does for the world query. [`PairFrame::Origins`], the original's in full,
//! lifts two Mechs as well: **both presets' since `RULE` 80** (the owner,
//! 2026-10-25, "Classic too"; stage 5's Q16). It moves Mech pairs at the
//! edge of their radius sum (71 of 612,080 pair tests over the corpus) and
//! lets a toppled Mech's sphere follow its body (the topple moves the
//! object position, `0x10039E5F`), so another Mech may walk over its legs.
//! V9 held it back for three mission_collision guards, which measured the
//! overlap at the feet (they measure in the sweep's frame now), and R8's
//! relief guard, whose sig2 fight re-phased: under both builds' attack mark
//! that fight now crosses the relief, and the guard's per-run properties
//! hold there. [`PairFrame::Positions`] is this project before version 30,
//! every recording made before it.

use crate::collision::CollisionActor;
use crate::mech::MechState;
use crate::movement::Vector3;

/// Which frame the actor sweep's pair test compares two actors in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PairFrame {
    /// This project before `RULE` version 30: each actor at its own
    /// position, a Mech's feet and a vehicle's model frame.
    Positions,
    /// **The original's frame for a pair with a shared-family vehicle in
    /// it** (classes 2, 4, 5 and 8); two Mechs, or a Mech and an
    /// emplacement, at their positions. Both presets' at versions 30 to 79.
    Vehicles,
    /// **The original's in full, both builds**: every pair at its two
    /// origins. Both presets' since `RULE` 80.
    #[default]
    Origins,
}

/// **How far an actor's origin stands from its position**, the lift the
/// pair test takes it by.
///
/// A vehicle's origin is [`MechState::origin_lift`] straight up from its
/// frame: the original's object position is where the physical update
/// rests it, and the body's pitch turns the model about it without moving
/// it. Any other actor's is [`MechState::classic_origin`], which a Mech's
/// topple carries round its arc (`0x10039E5F`), as it carries the object
/// position.
#[must_use]
pub fn origin_offset(mech: &MechState) -> Vector3 {
    if mech.is_shared_family_vehicle() {
        return Vector3 {
            x: 0.0,
            y: mech.origin_lift(),
            z: 0.0,
        };
    }
    let origin = mech.classic_origin();
    Vector3 {
        x: origin.x - mech.position.x,
        y: origin.y - mech.position.y,
        z: origin.z - mech.position.z,
    }
}

/// One actor of the collision table as the pair test frames it: its
/// [`origin_offset`] and whether it is a shared-family vehicle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub offset: Vector3,
    pub vehicle: bool,
}

impl Framing {
    #[must_use]
    pub fn of(mech: &MechState) -> Self {
        Self {
            offset: origin_offset(mech),
            vehicle: mech.is_shared_family_vehicle(),
        }
    }
}

/// Whether a pair is compared at its origins under `frame`.
#[must_use]
pub fn lifts(frame: PairFrame, mover: Framing, other: Framing) -> bool {
    match frame {
        PairFrame::Positions => false,
        PairFrame::Vehicles => mover.vehicle || other.vehicle,
        PairFrame::Origins => true,
    }
}

/// **The table as the mover's pair test sees it**, or `None` when no pair
/// moves.
///
/// The candidate stays the mover's own position. A lifted pair's other
/// actor is moved by its own offset less the mover's, which asks the
/// recovered sweep exactly what it asks of two origins: `(candidate +
/// mover's offset) - (other + its offset)`. What the sweep answers, the
/// point on the other's sphere, is then already the mover's position, so
/// nothing is lowered back afterwards. `framings` is parallel to `table`.
#[must_use]
pub fn framed_table(
    frame: PairFrame,
    mover: usize,
    table: &[CollisionActor],
    framings: &[Framing],
) -> Option<Vec<CollisionActor>> {
    let own = *framings.get(mover)?;
    let mut moved = false;
    let framed: Vec<CollisionActor> = table
        .iter()
        .zip(framings)
        .map(|(actor, framing)| {
            if !lifts(frame, own, *framing) {
                return *actor;
            }
            let shift = Vector3 {
                x: framing.offset.x - own.offset.x,
                y: framing.offset.y - own.offset.y,
                z: framing.offset.z - own.offset.z,
            };
            if shift.x == 0.0 && shift.y == 0.0 && shift.z == 0.0 {
                return *actor;
            }
            moved = true;
            CollisionActor {
                position: Vector3 {
                    x: actor.position.x + shift.x,
                    y: actor.position.y + shift.y,
                    z: actor.position.z + shift.z,
                },
                ..*actor
            }
        })
        .collect();
    moved.then_some(framed)
}

/// **The pair frame's census**: at every pair test the runtime runs, what
/// each of the three frames answers on the same state, so the forms can be
/// compared per opportunity rather than by the fights they produce (the
/// run itself takes the runtime's own frame). Only a diagnostic fills it
/// (`MissionRuntime::pair_frame_census`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PairFrameCensus {
    /// Pair tests asked: one per collidable mover per tick (the retry from
    /// a clipped endpoint is not counted).
    pub opportunities: u64,
    /// Contacts (struck or scattered) each frame answers, in
    /// [`PairFrame::Positions`], [`PairFrame::Vehicles`],
    /// [`PairFrame::Origins`] order.
    pub contacts: [u64; 3],
    /// Opportunities where the narrow and the full form answer differently
    /// (a contact against none, or a different actor met), by the kind of
    /// the pair either met, in [`PairKind`] order.
    pub narrow_and_full_differ: [u64; 3],
    /// Opportunities where the as-built frame and the full form differ, by
    /// pair kind.
    pub positions_and_full_differ: [u64; 3],
    /// Opportunities where the as-built frame and the narrow form differ,
    /// by pair kind.
    pub positions_and_narrow_differ: [u64; 3],
    /// Contacts by pair, the mover's actor index and the other's, in the
    /// order of [`Self::contacts`].
    pub pairs: std::collections::BTreeMap<(usize, usize), [u64; 3]>,
    /// The first few opportunities by pair where the as-built frame and the
    /// full form differ: the mover's offset, the other's, and the other's
    /// position less the mover's, as the as-built table had them.
    pub samples: std::collections::BTreeMap<(usize, usize), Vec<[Vector3; 3]>>,
}

/// The kind of a pair the census sorts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    /// Two actors neither of which is a shared-family vehicle.
    MechMech = 0,
    /// A shared-family vehicle and an actor that is not one.
    MechVehicle = 1,
    /// Two shared-family vehicles.
    VehicleVehicle = 2,
}

impl PairKind {
    #[must_use]
    pub fn of(a: Framing, b: Framing) -> Self {
        match (a.vehicle, b.vehicle) {
            (false, false) => Self::MechMech,
            (true, true) => Self::VehicleVehicle,
            _ => Self::MechVehicle,
        }
    }
}

/// What a sweep met, for the census: the other actor's table index, or
/// `None` for a clear sweep.
fn met(outcome: crate::collision::ActorSweep) -> Option<usize> {
    match outcome {
        crate::collision::ActorSweep::Clear => None,
        crate::collision::ActorSweep::Struck(hit) => Some(hit.other),
        crate::collision::ActorSweep::Scattered(other) => Some(other),
    }
}

impl PairFrameCensus {
    /// Count one pair test. `sweep` asks the runtime's sweep (its flyer and
    /// marker rules included) of a table; `table` and `framings` are the
    /// as-built table and its framing, and `mover` the mover's place in
    /// them.
    pub fn count(
        &mut self,
        mover: usize,
        table: &[CollisionActor],
        framings: &[Framing],
        sweep: impl Fn(&[CollisionActor]) -> crate::collision::ActorSweep,
    ) {
        let Some(own) = framings.get(mover).copied() else {
            return;
        };
        let answer = |frame: PairFrame| {
            let framed = framed_table(frame, mover, table, framings);
            met(sweep(framed.as_deref().unwrap_or(table)))
        };
        let answers = [
            answer(PairFrame::Positions),
            answer(PairFrame::Vehicles),
            answer(PairFrame::Origins),
        ];
        self.opportunities += 1;
        for (frame, (count, answer)) in self.contacts.iter_mut().zip(answers).enumerate() {
            *count += u64::from(answer.is_some());
            if let (Some(other), Some(me)) = (answer, table.get(mover)) {
                self.pairs.entry((me.index, other)).or_default()[frame] += 1;
            }
        }
        if answers[0] != answers[2]
            && let Some(other) = answers[0].or(answers[2])
            && let Some(at) = table.iter().position(|actor| actor.index == other)
        {
            let me = table[mover];
            let samples = self.samples.entry((me.index, other)).or_default();
            if samples.len() < 3 {
                let them = table[at].position;
                samples.push([
                    own.offset,
                    framings[at].offset,
                    Vector3 {
                        x: them.x - me.position.x,
                        y: them.y - me.position.y,
                        z: them.z - me.position.z,
                    },
                ]);
            }
        }
        let kind = |a: Option<usize>, b: Option<usize>| {
            let other = a.or(b)?;
            let at = table.iter().position(|actor| actor.index == other)?;
            Some(PairKind::of(own, framings[at]) as usize)
        };
        for (differ, (a, b)) in [
            (&mut self.narrow_and_full_differ, (answers[1], answers[2])),
            (
                &mut self.positions_and_full_differ,
                (answers[0], answers[2]),
            ),
            (
                &mut self.positions_and_narrow_differ,
                (answers[0], answers[1]),
            ),
        ] {
            if a != b
                && let Some(kind) = kind(b, a)
            {
                differ[kind] += 1;
            }
        }
    }

    /// Add another census's counts to this one.
    pub fn add(&mut self, other: &Self) {
        self.opportunities += other.opportunities;
        for (a, b) in [
            (&mut self.contacts[..], &other.contacts[..]),
            (
                &mut self.narrow_and_full_differ[..],
                &other.narrow_and_full_differ[..],
            ),
            (
                &mut self.positions_and_full_differ[..],
                &other.positions_and_full_differ[..],
            ),
            (
                &mut self.positions_and_narrow_differ[..],
                &other.positions_and_narrow_differ[..],
            ),
        ] {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        for (pair, counts) in &other.pairs {
            let mine = self.pairs.entry(*pair).or_default();
            for (x, y) in mine.iter_mut().zip(counts) {
                *x += y;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(index: usize, y: f32) -> CollisionActor {
        CollisionActor {
            index,
            position: Vector3 { x: 0.0, y, z: 0.0 },
            velocity: Vector3::default(),
            radius: 1_000.0,
            collidable: true,
            wreck: false,
            partner: None,
            flies: false,
        }
    }

    fn framing(lift: f32, vehicle: bool) -> Framing {
        Framing {
            offset: Vector3 {
                x: 0.0,
                y: lift,
                z: 0.0,
            },
            vehicle,
        }
    }

    /// A Mech (origin 654 over its feet) under a craft whose frame is on the
    /// ground and whose origin is 10,000 up: the as-built table is left
    /// alone, and both original forms put the craft 9,346 over the Mech's
    /// feet.
    #[test]
    fn a_craft_drawn_high_is_lifted_off_the_mech_below_it() {
        let table = [actor(0, 0.0), actor(1, 0.0)];
        let framings = [framing(654.0, false), framing(10_000.0, true)];
        assert_eq!(
            framed_table(PairFrame::Positions, 0, &table, &framings),
            None
        );
        for frame in [PairFrame::Vehicles, PairFrame::Origins] {
            let framed = framed_table(frame, 0, &table, &framings).expect("moved");
            assert_eq!(framed[0], table[0], "the mover's own entry is untouched");
            assert_eq!(framed[1].position.y, 9_346.0);
        }
    }

    /// Two Mechs: only the full form compares their origins.
    #[test]
    fn two_mechs_move_only_under_the_full_form() {
        let table = [actor(0, 0.0), actor(1, 0.0)];
        let framings = [framing(654.0, false), framing(890.0, false)];
        assert_eq!(
            framed_table(PairFrame::Vehicles, 0, &table, &framings),
            None
        );
        let framed = framed_table(PairFrame::Origins, 0, &table, &framings).expect("moved");
        assert_eq!(framed[1].position.y, 236.0);
    }
}
