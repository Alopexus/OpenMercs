//! What question an objective's kind asks of one bound target.
//!
//! [`crate::targets`] already owns how per-target answers **combine** — all of
//! them, all of them failing, or any of them being fatal. What it deliberately
//! does not know is which question is being asked, because the answer needs a
//! world.
//!
//! This module owns the missing half: the mapping from an objective kind to its
//! question, and an evaluator that answers the question against a
//! [`crate::world::World`]. Together with `targets::evaluate` that is enough to
//! turn a mission's objectives into outcomes, which is what lets a star resolve
//! from world state instead of from an injected verdict.
//!
//! The division is the one every other kernel keeps: the rule lives here and the
//! world is supplied by the caller.

use crate::ai::{TargetFamily, TargetHandle};
use crate::mission::{TargetOutcome, kind};
use crate::sensors::ContactFlags;
use crate::targets::{self, BoundTargets};
use crate::world::World;

/// The question an objective kind asks of one bound target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Is the target destroyed?
    ///
    /// Any of [`DESTRUCTION_MASK`]'s three bits answers it. They are separate
    /// bits in the recovered vocabulary and no consumer distinguishes them on
    /// this path.
    Destroyed,
    /// Has the target been identified, by the asking group?
    Identified,
    /// Is the asking group's anchor inside the target's proximity radius?
    ///
    /// Used by both the reach and the leave-area kinds, which ask the same
    /// question and combine the answer in opposite directions — a reach order
    /// wants every bound target answering yes, a leave-area order wants every one
    /// answering no. The direction is [`targets::quantifier`]'s business, not
    /// this enum's.
    InsideProximity,
}

/// The question a kind asks, or `None` for a kind that binds no targets.
///
/// The pairing is the one each kind's arm of the evaluator performs. Protect asks
/// the **destruction** question, not a protection question: a protected target
/// that dies is the bad news, and surviving to the deadline is what success is,
/// which the mission kernel's deadline handling supplies. There is no separate
/// "is it safe" test anywhere.
#[must_use]
pub fn question(kind_mask: u32) -> Option<Question> {
    // Order matters where a mask carries more than one kind bit, and this is the
    // order the quantifier lookup uses, so the two cannot disagree about which
    // kind a combined mask is.
    if kind_mask & (kind::TARGET_STATUS | kind::ALL_TARGETS_PASS) != 0 {
        return Some(Question::Destroyed);
    }
    if kind_mask & (kind::TARGETS_DISCOVERED | kind::GROUP_DISCOVERY) != 0 {
        return Some(Question::Identified);
    }
    if kind_mask & kind::REACH_TARGET != 0 {
        return Some(Question::InsideProximity);
    }
    if kind_mask & kind::PROTECT_TARGETS != 0 {
        return Some(Question::Destroyed);
    }
    if kind_mask & kind::LEAVE_AREA != 0 {
        return Some(Question::InsideProximity);
    }
    None
}

/// Every flag bit the destruction predicate tests: **three**, not two.
///
/// The recovered predicate masks the target's flag word with `0x0e`, which is
/// the two destruction bits and the static lifecycle bit together. The third is
/// what makes a static world object answer the destruction question at all, and
/// leaving it out silently un-destroys every static a mission asks about.
pub const DESTRUCTION_MASK: ContactFlags = ContactFlags(
    ContactFlags::DESTRUCTION_A.0
        | ContactFlags::DESTRUCTION_B.0
        | ContactFlags::STATIC_LIFECYCLE.0,
);

/// The radius a proximity question uses when the target does not carry one.
///
/// 20,000 units, and it is reached three ways: an actor target, a static target,
/// and a **marker whose authored radius is zero or negative**. Only the marker
/// family carries a radius at all, and the predicate substitutes this figure
/// rather than answering `false` — so a zero-radius marker is not an unreachable
/// one, it is a marker with a very large radius.
pub const DEFAULT_PROXIMITY_RADIUS: f32 = 20_000.0;

/// Whether a flag word says its target is destroyed.
///
/// See [`DESTRUCTION_MASK`] for why this is three bits. Note that the predicate
/// never reaches a *marker's* flag word: see [`answer`].
#[must_use]
pub fn is_destroyed(flags: ContactFlags) -> bool {
    (flags & DESTRUCTION_MASK) != ContactFlags::NONE
}

/// Whether a target's flag word says it has been identified.
///
/// The bit alone is not the whole predicate — discovery is also **per group**;
/// see [`is_discovered_by`].
#[must_use]
pub fn is_identified(flags: ContactFlags) -> bool {
    (flags & ContactFlags::IDENTIFIED) != ContactFlags::NONE
}

/// Whether a target's discovery word records this group as having discovered it.
///
/// The identification bit says *somebody* found it; this word says who. A group
/// asks about its own bit, which is why two groups can have different answers to
/// the same discovery objective about the same target.
///
/// The bit is the writer's: `1 << (group & 0x1F)` truncated to the 16-bit
/// store, so a group index of 16 or above has no bit and answers `false` to
/// every discovery question. That is the recovered defect and not a guard —
/// see `docs/behavior/sensor-contacts-and-target-lock.md`,
/// *Identified-mask width against the group index*.
#[must_use]
pub fn is_discovered_by(discovered_by: u16, group: u8) -> bool {
    let bit = crate::sensors::group_identification_bit(u32::from(group));
    bit != 0 && discovered_by & bit != 0
}

/// The group asking the question.
///
/// **A proximity question measures from one position, not from a set**: the
/// predicate resolves the asking group's *formation anchor* and measures from
/// that object alone. An earlier reading here — "the player or a group actor",
/// taken from a specification summary — was a set, and it is withdrawn: the
/// recovered predicate takes a group index, resolves the group's anchor through
/// the same table the timed-order arm uses, and reads that one position. For the
/// player's own group the anchor *is* the player, which is how the summary's
/// wording arose.
///
/// A group whose anchor does not resolve answers `false` to every proximity
/// question rather than falling back to another member.
///
/// The group index is carried too, because the discovery predicate asks the
/// target which groups have found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Observer {
    /// The group's index, for the discovery bitmask.
    pub group: u8,
    /// The group's formation anchor.
    pub anchor: Option<TargetHandle>,
}

/// Answer one kind's question about one handle, against the world.
///
/// Returns `false` for a handle the world does not hold. A missing target is not
/// a passing one, and treating it as passing would let a mission complete on a
/// binding that failed — the same reasoning `targets::evaluate` uses for refusing
/// a vacuous `All` over an empty set.
///
/// Every question dispatches on the target's **family** first, and the families
/// do not answer alike: a navigation marker is never destroyed, and only a marker
/// carries an authored radius.
#[must_use]
pub fn answer(world: &World, question: Question, handle: TargetHandle, observer: Observer) -> bool {
    match question {
        Question::Destroyed => {
            // A navigation marker is never destroyed. The predicate's marker arm
            // returns zero without reading a flag word at all, so a destruction
            // objective bound to a marker can never be satisfied — which is a
            // property of the data, not a gap here.
            if handle.family() == Some(TargetFamily::NavigationMarker) {
                return false;
            }
            world.flags(handle).is_some_and(is_destroyed)
        }
        Question::Identified => {
            world.flags(handle).is_some_and(is_identified)
                && world
                    .discovered_by(handle)
                    .is_some_and(|mask| is_discovered_by(mask, observer.group))
        }
        Question::InsideProximity => inside_proximity(world, handle, observer),
    }
}

/// The radius a proximity question uses for one target, or `None` if the target
/// cannot be inside anything.
///
/// Only a marker carries an authored radius, and a non-positive one is replaced
/// by [`DEFAULT_PROXIMITY_RADIUS`]. The other two families have no radius and
/// take that default outright — the recovered predicate passes the constant
/// directly rather than reading anything off the object.
///
/// A **destroyed actor** is not somewhere you can arrive: its arm tests the two
/// destruction bits before measuring anything. Note that this is the pair, not
/// the three of [`DESTRUCTION_MASK`] — the two predicates mask differently and
/// sharing a constant between them would be wrong.
#[must_use]
fn proximity_radius(world: &World, handle: TargetHandle) -> Option<f32> {
    match handle.family()? {
        TargetFamily::NavigationMarker => {
            let radius = world.marker_radius(handle)?;
            Some(if radius <= 0.0 {
                DEFAULT_PROXIMITY_RADIUS
            } else {
                radius
            })
        }
        TargetFamily::Actor => {
            let flags = world.flags(handle)?;
            if flags.intersects(ContactFlags::ACTOR_LIFECYCLE_REJECT) {
                return None;
            }
            Some(DEFAULT_PROXIMITY_RADIUS)
        }
        TargetFamily::StaticWorldObject => {
            world.position(handle)?;
            Some(DEFAULT_PROXIMITY_RADIUS)
        }
    }
}

/// Whether the asking group's anchor is inside the target's proximity radius.
///
/// The comparison is **three-dimensional** — `dx² + dy² + dz² <= r²`, squared on
/// both sides so no square root is taken. A previous reading here was horizontal,
/// borrowed from the AI's own distance, and it is withdrawn: the AI's horizontal
/// distance is a different function at a different call site. A Mech that jumps
/// high enough over a marker really is outside it.
#[must_use]
fn inside_proximity(world: &World, handle: TargetHandle, observer: Observer) -> bool {
    let Some(anchor) = observer.anchor else {
        return false;
    };
    let Some(position) = world.position(anchor) else {
        return false;
    };
    let Some(centre) = world.position(handle) else {
        return false;
    };
    let Some(radius) = proximity_radius(world, handle) else {
        return false;
    };
    let dx = position.x - centre.x;
    let dy = position.y - centre.y;
    let dz = position.z - centre.z;
    dx * dx + dy * dy + dz * dz <= radius * radius
}

/// One objective's outcome, from its kind, its bound targets and the world.
///
/// This is the composition the mission update wants: the question comes from the
/// kind, the answers come from the world, and the combination is
/// [`targets::evaluate`]'s. An objective whose kind asks nothing — the control
/// records — stays [`TargetOutcome::Pending`], and so does one that bound nothing.
#[must_use]
pub fn outcome(
    world: &World,
    kind_mask: u32,
    bound: &BoundTargets,
    observer: Observer,
) -> TargetOutcome {
    let Some(question) = question(kind_mask) else {
        return TargetOutcome::Pending;
    };
    targets::evaluate(kind_mask, bound, |handle| {
        answer(world, question, handle, observer)
    })
}

/// **The network twin of [`outcome`]** (`0x10040CA3`, `0x10041960`,
/// `0x10041A0F`, `docs/behavior/netmech.md`): in a net game a group's
/// question needs no leader. Each of `anchors`, the group's pilots still
/// standing, asks it as the group's anchor would; the objective is
/// satisfied when one of them satisfies it, violated when every one
/// violates it, and pending otherwise. With one anchor it is [`outcome`].
#[must_use]
pub fn twin_outcome(
    world: &World,
    kind_mask: u32,
    bound: &BoundTargets,
    group: u8,
    anchors: &[TargetHandle],
) -> TargetOutcome {
    let outcomes: Vec<TargetOutcome> = anchors
        .iter()
        .map(|&anchor| {
            let observer = Observer {
                group,
                anchor: Some(anchor),
            };
            outcome(world, kind_mask, bound, observer)
        })
        .collect();
    if outcomes.contains(&TargetOutcome::Satisfied) {
        TargetOutcome::Satisfied
    } else if !outcomes.is_empty() && outcomes.iter().all(|o| *o == TargetOutcome::Violated) {
        TargetOutcome::Violated
    } else {
        TargetOutcome::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::Vector3;
    use crate::world::{ActorObject, MarkerObject};

    fn marker(x: f32, z: f32, radius: f32) -> MarkerObject {
        MarkerObject {
            position: Vector3 { x, y: 0.0, z },
            radius,
            flags: ContactFlags::NONE,
            owner_handle: 0,
            owning_group: 0,
            in_use: true,
            discovered_by: 0,
            name: [0; crate::world::MARKER_NAME],
        }
    }

    fn actor(x: f32, z: f32, flags: ContactFlags) -> ActorObject {
        ActorObject {
            position: Vector3 { x, y: 0.0, z },
            flags,
            group: 0,
            allegiance: None,
            group_leader_is_player: false,
            is_player: false,
            chassis_extent: 100.0,
            ai_state: 0,
            working_target: 0,
            heading_degrees: 0.0,
            present: true,
            discovered_by: 0,
        }
    }

    /// A group whose anchor is `handle`, asking as group zero.
    fn asking(handle: TargetHandle) -> Observer {
        Observer {
            group: 0,
            anchor: Some(handle),
        }
    }

    /// A group with no anchor, which is all a destruction or discovery question
    /// needs — neither of them measures a distance.
    fn no_anchor() -> Observer {
        Observer::default()
    }

    #[test]
    fn each_kind_asks_the_question_its_description_states() {
        assert_eq!(question(kind::TARGET_STATUS), Some(Question::Destroyed));
        assert_eq!(question(kind::ALL_TARGETS_PASS), Some(Question::Destroyed));
        assert_eq!(
            question(kind::TARGETS_DISCOVERED),
            Some(Question::Identified)
        );
        assert_eq!(question(kind::GROUP_DISCOVERY), Some(Question::Identified));
        assert_eq!(
            question(kind::REACH_TARGET),
            Some(Question::InsideProximity)
        );
        assert_eq!(question(kind::LEAVE_AREA), Some(Question::InsideProximity));
        assert_eq!(question(0), None, "a control record asks nothing");
    }

    /// Protect asks the destruction question. There is no separate protection
    /// test, and inventing one would give the kind a second way to resolve.
    #[test]
    fn protect_asks_whether_the_target_died() {
        assert_eq!(question(kind::PROTECT_TARGETS), Some(Question::Destroyed));
    }

    /// The question and the quantifier are looked up in the same order, so a mask
    /// carrying two kind bits cannot get one kind's question and another's
    /// combination.
    #[test]
    fn the_question_and_the_quantifier_agree_on_a_combined_mask() {
        let mask = kind::TARGET_STATUS | kind::REACH_TARGET;
        assert_eq!(question(mask), Some(Question::Destroyed));
        assert_eq!(
            targets::quantifier(mask),
            Some(targets::Quantifier::All),
            "both lookups must resolve the same kind first"
        );
    }

    /// The destruction predicate masks **three** bits. The third is the static
    /// lifecycle bit, and it is what makes a static world object destroyable.
    #[test]
    fn the_destruction_question_tests_three_bits() {
        assert_eq!(DESTRUCTION_MASK, ContactFlags(0x000e));
        assert!(is_destroyed(ContactFlags::DESTRUCTION_A));
        assert!(is_destroyed(ContactFlags::DESTRUCTION_B));
        assert!(is_destroyed(ContactFlags::STATIC_LIFECYCLE));
        assert!(!is_destroyed(ContactFlags::IDENTIFIED));
        assert!(!is_destroyed(ContactFlags::NONE));
    }

    /// A navigation marker never answers the destruction question, whatever its
    /// flag word says. The predicate's marker arm returns zero without reading
    /// one, so a destruction objective bound to a marker can never be satisfied.
    #[test]
    fn a_navigation_marker_is_never_destroyed() {
        let mut world = World::new();
        let mut flagged = marker(0.0, 0.0, 500.0);
        flagged.flags = ContactFlags::DESTRUCTION_A;
        let handle = world.push_marker(flagged).unwrap();
        assert!(
            !answer(&world, Question::Destroyed, handle, no_anchor()),
            "the marker arm never reaches a flag word"
        );
        assert!(
            is_destroyed(ContactFlags::DESTRUCTION_A),
            "and the flag test itself is unchanged, so the family is what differs"
        );
    }

    #[test]
    fn destroying_every_bound_target_satisfies_an_all_objective() {
        let mut world = World::new();
        let alive = world
            .push_actor(actor(0.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let dead = world
            .push_actor(actor(10.0, 0.0, ContactFlags::DESTRUCTION_B))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(alive);
        bound.append(dead);

        assert_eq!(
            outcome(&world, kind::TARGET_STATUS, &bound, no_anchor()),
            TargetOutcome::Pending,
            "one target still alive"
        );

        let mut world = World::new();
        world
            .push_actor(actor(0.0, 0.0, ContactFlags::DESTRUCTION_A))
            .unwrap();
        world
            .push_actor(actor(10.0, 0.0, ContactFlags::DESTRUCTION_B))
            .unwrap();
        assert_eq!(
            outcome(&world, kind::TARGET_STATUS, &bound, no_anchor()),
            TargetOutcome::Satisfied
        );
    }

    #[test]
    fn a_protected_target_dying_violates_the_objective() {
        let mut world = World::new();
        let handle = world
            .push_actor(actor(0.0, 0.0, ContactFlags::DESTRUCTION_A))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);
        assert_eq!(
            outcome(&world, kind::PROTECT_TARGETS, &bound, no_anchor()),
            TargetOutcome::Violated
        );
    }

    /// **One observer, and it is the asking group's anchor.** Another actor
    /// standing on the marker does not reach it; the anchor moving there does.
    /// Under the set-of-observers reading this replaces, the first case would
    /// have satisfied the objective.
    #[test]
    fn only_the_asking_groups_anchor_reaches_a_marker() {
        let mut world = World::new();
        let handle = world.push_marker(marker(1_000.0, 0.0, 500.0)).unwrap();
        let anchor = world
            .push_actor(actor(9_000.0, 0.0, ContactFlags::NONE))
            .unwrap();
        // A second member of the same group, standing on the marker.
        world
            .push_actor(actor(1_100.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);

        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Pending,
            "a group member on the marker is not the group's anchor"
        );

        world.set_position(
            anchor,
            Vector3 {
                x: 1_200.0,
                y: 0.0,
                z: 0.0,
            },
        );
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Satisfied
        );
    }

    /// A group whose anchor does not resolve answers `false` rather than falling
    /// back to another member. The predicate reads one object and gives up if it
    /// is not there.
    #[test]
    fn a_group_with_no_anchor_reaches_nothing() {
        let mut world = World::new();
        let handle = world.push_marker(marker(0.0, 0.0, 500.0)).unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, no_anchor()),
            TargetOutcome::Pending
        );
        assert_eq!(
            outcome(&world, kind::LEAVE_AREA, &bound, no_anchor()),
            TargetOutcome::Satisfied,
            "a group with no anchor is outside everything, which is what a \
             leave-area order asks for"
        );
    }

    /// Leave-area asks the same question and reads it the other way round: it is
    /// **satisfied by being outside**, and being inside is not a violation but an
    /// order not yet carried out.
    #[test]
    fn a_leave_area_order_is_satisfied_by_getting_outside_the_radius() {
        let mut world = World::new();
        let handle = world.push_marker(marker(0.0, 0.0, 500.0)).unwrap();
        let anchor = world
            .push_actor(actor(100.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);
        assert_eq!(
            outcome(&world, kind::LEAVE_AREA, &bound, asking(anchor)),
            TargetOutcome::Pending,
            "still inside: not done, and not a violation"
        );

        world.set_position(
            anchor,
            Vector3 {
                x: 5_000.0,
                y: 0.0,
                z: 0.0,
            },
        );
        assert_eq!(
            outcome(&world, kind::LEAVE_AREA, &bound, asking(anchor)),
            TargetOutcome::Satisfied
        );
    }

    /// **The proximity test is three-dimensional.** A Mech high enough above a
    /// marker is outside it. The horizontal reading this replaces was borrowed
    /// from the AI's own distance, which is a different function at a different
    /// call site.
    #[test]
    fn proximity_measures_height_too() {
        let mut world = World::new();
        let handle = world.push_marker(marker(0.0, 0.0, 500.0)).unwrap();
        let mut high = actor(100.0, 0.0, ContactFlags::NONE);
        high.position.y = 40_000.0;
        let anchor = world.push_actor(high).unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Pending,
            "40,000 units up is outside a 500-unit radius"
        );

        // The same anchor at the same horizontal position, on the ground, is
        // inside — so it is the height that decided it and not the plan distance.
        world.set_position(
            anchor,
            Vector3 {
                x: 100.0,
                y: 0.0,
                z: 0.0,
            },
        );
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Satisfied
        );
    }

    /// A marker whose authored radius is zero is not unreachable — it takes the
    /// 20,000-unit default, which is a radius rather than an accept-all.
    #[test]
    fn a_marker_with_no_authored_radius_takes_the_default() {
        let mut world = World::new();
        let handle = world.push_marker(marker(0.0, 0.0, 0.0)).unwrap();
        let anchor = world
            .push_actor(actor(19_000.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(handle);
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Satisfied,
            "19,000 units is inside the default radius"
        );

        world.set_position(
            anchor,
            Vector3 {
                x: 21_000.0,
                y: 0.0,
                z: 0.0,
            },
        );
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Pending,
            "and 21,000 is outside it"
        );
    }

    /// **An actor is a proximity target**, at the same default radius. The
    /// reading this replaces refused a non-marker target for having no radius,
    /// which made every such objective permanently pending.
    #[test]
    fn an_actor_is_a_proximity_target_at_the_default_radius() {
        let mut world = World::new();
        let target = world
            .push_actor(actor(0.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let anchor = world
            .push_actor(actor(1_000.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(target);
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Satisfied
        );

        // A destroyed actor is not somewhere you can arrive: its arm tests the
        // two destruction bits before measuring anything.
        world.set_flags(target, ContactFlags::DESTRUCTION_B);
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Pending
        );
    }

    /// The proximity arm's destruction test is the **pair**, not the three bits
    /// the destruction question uses. The static lifecycle bit does not make an
    /// actor unreachable, and sharing one constant between the two would be wrong.
    #[test]
    fn the_two_predicates_mask_destruction_differently() {
        let mut world = World::new();
        let target = world
            .push_actor(actor(0.0, 0.0, ContactFlags::STATIC_LIFECYCLE))
            .unwrap();
        let anchor = world
            .push_actor(actor(1_000.0, 0.0, ContactFlags::NONE))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(target);
        assert!(
            answer(&world, Question::Destroyed, target, no_anchor()),
            "the destruction question counts the lifecycle bit"
        );
        assert_eq!(
            outcome(&world, kind::REACH_TARGET, &bound, asking(anchor)),
            TargetOutcome::Satisfied,
            "the proximity arm does not"
        );
    }

    /// **Discovery is per group.** The identification bit says the target was
    /// found; the discovery word says by whom, and a group asks about its own
    /// bit. Two groups can therefore disagree about the same target.
    #[test]
    fn discovery_is_asked_per_group() {
        let mut world = World::new();
        let target = world
            .push_actor(actor(0.0, 0.0, ContactFlags::IDENTIFIED))
            .unwrap();
        let mut bound = BoundTargets::new();
        bound.append(target);
        let group = |index: u8| Observer {
            group: index,
            anchor: None,
        };

        assert_eq!(
            outcome(&world, kind::TARGETS_DISCOVERED, &bound, group(0)),
            TargetOutcome::Pending,
            "the identification bit alone is not discovery by anyone in particular"
        );

        world.mark_discovered(target, 3);
        assert_eq!(
            outcome(&world, kind::TARGETS_DISCOVERED, &bound, group(3)),
            TargetOutcome::Satisfied
        );
        assert_eq!(
            outcome(&world, kind::TARGETS_DISCOVERED, &bound, group(0)),
            TargetOutcome::Pending,
            "group 3 finding it does not answer group 0's question"
        );
    }

    /// Both halves are required: a group's bit without the identification flag is
    /// not discovery either.
    #[test]
    fn discovery_needs_the_identification_bit_as_well_as_the_group_bit() {
        let mut world = World::new();
        let target = world
            .push_actor(actor(0.0, 0.0, ContactFlags::NONE))
            .unwrap();
        world.mark_discovered(target, 0);
        let mut bound = BoundTargets::new();
        bound.append(target);
        assert_eq!(
            outcome(&world, kind::TARGETS_DISCOVERED, &bound, no_anchor()),
            TargetOutcome::Pending
        );
    }

    /// A handle the world does not hold is not a passing target.
    #[test]
    fn a_missing_target_does_not_pass() {
        let world = World::new();
        let mut bound = BoundTargets::new();
        bound.append(TargetHandle::new(TargetFamily::Actor, 3));
        assert_eq!(
            outcome(&world, kind::TARGET_STATUS, &bound, no_anchor()),
            TargetOutcome::Pending
        );
    }

    #[test]
    fn an_objective_that_binds_nothing_stays_pending() {
        let world = World::new();
        let bound = BoundTargets::new();
        assert_eq!(
            outcome(&world, kind::TARGET_STATUS, &bound, no_anchor()),
            TargetOutcome::Pending
        );
    }
}
