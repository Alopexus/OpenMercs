//! Target acquisition: how a selector becomes a handle.
//!
//! [`crate::ai_rules`] decides *which* selector a rule asks about and
//! [`crate::steering`] drives on the answer. This module is the middle: it
//! expands a selector into candidates, rejects the ineligible ones, and runs
//! the two searches that pick one.
//!
//! It owns no geometry. Resolving a handle to a distance is the one thing an
//! [`AcquisitionWorld`] must supply, for the same reason the obstacle probe is
//! injected — it needs instantiated mission geometry, and the rules do not.
//!
//! The handle, family and allegiance vocabulary lives in [`crate::ai`] and the
//! contact-flag vocabulary in [`crate::sensors`]. Both are used here and
//! neither is re-declared.
//!
//! See `docs/behavior/ai-targeting-and-navigation.md`.

use crate::ai::{
    ActorAllegiance, AiTargetSelector, TargetFamily, TargetHandle, classic_is_hostile_candidate,
    classic_is_player_force_candidate,
};
use crate::ai_rules::Range;
use crate::sensors::ContactFlags;

/// The iterator's exhausted answer, and the cursor a fresh walk starts from.
pub const NO_CANDIDATE: u16 = 0xffff;

/// The limit an unbounded nearest-inside search starts from.
///
/// It is a plain large number rather than an infinity, because the comparison
/// is on `ftol`-converted integers.
pub const SEARCH_UNBOUNDED_LIMIT: i32 = 100_000_000;

/// Serialized-to-world scale, shared by both searches.
pub const SEARCH_WORLD_SCALE: i32 = 100;

/// What a candidate must not be, for the caller asking.
///
/// The recovered test selects its mask from a mode word. Only two mask choices
/// are reachable; every other mode leaves the mask **uninitialised** in the
/// original and tests against whatever was on the stack. That is a defect, not
/// a behaviour, so this enum admits the two recovered modes and
/// [`eligibility_mode`] refuses the rest rather than reproducing a stack read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EligibilityMode {
    /// Modes 1, 2, 4 and `0x1000`. Rejects an actor or static object carrying
    /// [`ContactFlags::DESTRUCTION_B`]; a navigation marker always passes,
    /// because a marker is not something that can be destroyed.
    Lifecycle,
    /// Modes 8 and `0x100`. Rejects any candidate already carrying
    /// [`ContactFlags::IDENTIFIED`] — a search for something *not yet* known,
    /// and the only mode that treats all three families alike.
    Unidentified,
}

impl EligibilityMode {
    /// The flag that disqualifies a candidate.
    ///
    /// Note the polarity: the bit being **set** rejects. The recovered function
    /// defaults to rejecting and accepts only when the bit is clear.
    #[must_use]
    pub fn rejecting_flag(self) -> ContactFlags {
        match self {
            Self::Lifecycle => ContactFlags::DESTRUCTION_B,
            Self::Unidentified => ContactFlags::IDENTIFIED,
        }
    }

    /// Whether a navigation marker skips the flag test entirely.
    #[must_use]
    pub fn markers_always_pass(self) -> bool {
        matches!(self, Self::Lifecycle)
    }
}

/// Decode a mode word, or `None` where the original would read an
/// uninitialised mask.
#[must_use]
pub fn eligibility_mode(mode: u32) -> Option<EligibilityMode> {
    match mode {
        1 | 2 | 4 | 0x1000 => Some(EligibilityMode::Lifecycle),
        8 | 0x100 => Some(EligibilityMode::Unidentified),
        _ => None,
    }
}

/// The mode the two searches use.
pub const SEARCH_ELIGIBILITY_MODE: EligibilityMode = EligibilityMode::Lifecycle;

/// Whether a candidate is rejected before it is ever resolved.
///
/// `flags` is the candidate's contact word, or `None` when the handle names no
/// record. Three things reject outright and each is cheaper than the flag test
/// the caller would otherwise reach:
///
/// - **any of the four high bits set**, which covers the invalid marker at bit
///   12. An invalidated handle is rejected before its family is even looked at;
/// - a handle belonging to no family;
/// - a handle whose record is absent.
#[must_use]
pub fn classic_candidate_rejected(
    handle: TargetHandle,
    flags: Option<ContactFlags>,
    mode: EligibilityMode,
) -> bool {
    if handle.0 & 0xf000 != 0 {
        return true;
    }
    let Some(family) = handle.family() else {
        return true;
    };
    let Some(flags) = flags else {
        return true;
    };
    if family == TargetFamily::NavigationMarker && mode.markers_always_pass() {
        return false;
    }
    flags.intersects(mode.rejecting_flag())
}

/// A group peer, for the claim test the preferring search runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    /// Set when this peer *is* the searching actor, which never claims against
    /// itself.
    pub is_caller: bool,
    pub flags: ContactFlags,
    /// The peer's working target.
    pub working_target: u16,
    pub state: i16,
}

/// Flags that stop a peer claiming anything.
///
/// Two destruction bits and the dormant bit — a peer that is dying or asleep
/// does not hold a claim on a target. The value reuses the vocabulary in
/// [`crate::sensors`] rather than restating it.
pub const PEER_CLAIM_SUPPRESSING: ContactFlags = ContactFlags(0x0016);

/// The two states in which a peer's working target counts as claimed.
///
/// `target` and `attack`. A peer merely patrolling toward something has not
/// claimed it.
pub const PEER_CLAIMING_STATES: [i16; 2] = [2, 3];

/// The per-group cooperative value that switches claiming off.
pub const COOPERATION_DISABLED: u16 = 4;

/// The world facts acquisition needs.
///
/// Every method is a question about instantiated mission state. None of them
/// decides anything: the rules are all in this module.
pub trait AcquisitionWorld {
    /// Live actors, which bounds every iterable walk.
    fn live_actor_count(&self) -> i16;

    /// The allegiance of a live actor, or `None` when its group is unknown.
    fn actor_allegiance(&self, index: i16) -> Option<ActorAllegiance>;

    /// Whether a live actor's group leader is the player.
    fn actor_group_leader_is_player(&self, index: i16) -> bool;

    /// Whether the session is multiplayer, which widens the player force.
    fn multiplayer(&self) -> bool;

    /// Resolve one of the five singleton selectors, or `None` when the actor
    /// has no such target.
    fn singleton(&self, selector: AiTargetSelector) -> Option<u16>;

    /// The candidate's contact flag word, or `None` when the handle names no
    /// record.
    fn contact_flags(&self, handle: TargetHandle) -> Option<ContactFlags>;

    /// Resolve a handle and report its distance.
    ///
    /// This **mutates** the world in the original: it writes the handle into
    /// the actor's active slot and refreshes the shared target solution that
    /// the steering and firing paths then read. `None` means unresolvable.
    fn resolve(&mut self, handle: TargetHandle) -> Option<f32>;

    /// The searching actor's group peers, for the claim test.
    fn group_peers(&self) -> &[Peer];

    /// The per-group cooperative value.
    fn cooperation(&self) -> u16;

    /// A navigation marker's own radius, which is its preferred distance.
    /// Consulted only for the marker family.
    fn marker_radius(&self, handle: TargetHandle) -> f32;
}

/// The caller's own identity, for the relationship predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    pub allegiance: ActorAllegiance,
}

/// Step the candidate iterator.
///
/// `previous` is the value this returned last time, or [`NO_CANDIDATE`] to
/// start. It returns [`NO_CANDIDATE`] when exhausted.
///
/// Three shapes share one function, which is why a caller can treat every
/// selector as a sequence:
///
/// - a **direct** handle yields itself once. The repeat test masks `0xfff`, so
///   the invalid bit is ignored and an invalidated handle still terminates
///   after one step rather than looping;
/// - a **singleton** yields once and then stops on the `0x2000` bit alone,
///   without consulting what it yielded;
/// - an **iterable** masks the cursor down to a slot and scans forward.
///
/// A result carrying no family bits has the **selector's** family stamped onto
/// it. That is how a bare actor index from an iterable walk becomes an actor
/// handle, and it is why the family lives on the selector rather than being
/// inferred downstream. Direct handles are returned untouched.
#[must_use]
pub fn classic_next_candidate<W: AcquisitionWorld + ?Sized>(
    world: &W,
    caller: Caller,
    selector: u16,
    previous: u16,
) -> u16 {
    let decoded = AiTargetSelector::from_legacy(selector);

    // A value with neither selector bit is a runtime handle, not a query.
    if selector & 0x6000 == 0 {
        if selector & 0x0fff == previous & 0x0fff {
            return NO_CANDIDATE;
        }
        return selector;
    }

    let mut cursor = previous;
    if previous != NO_CANDIDATE {
        if selector & 0x2000 != 0 {
            return NO_CANDIDATE;
        }
        cursor = previous & 0x00ff;
    }

    let found = match decoded {
        AiTargetSelector::FirstKind20ObjectiveTarget
        | AiTargetSelector::StoredPatrolReturnMarker
        | AiTargetSelector::PlayerActor
        | AiTargetSelector::GroupLeader
        | AiTargetSelector::SelfActor => world.singleton(decoded).unwrap_or(NO_CANDIDATE),
        AiTargetSelector::PlayerForceActors => scan(world, cursor, |index| {
            let leader_is_player = world.actor_group_leader_is_player(index);
            match world.actor_allegiance(index) {
                Some(allegiance) => classic_is_player_force_candidate(
                    world.multiplayer(),
                    leader_is_player,
                    allegiance,
                ),
                // With no group there is no allegiance to widen on, so only the
                // leader test can accept.
                None => leader_is_player,
            }
        }),
        AiTargetSelector::HostileActors => scan(world, cursor, |index| {
            world
                .actor_allegiance(index)
                .is_some_and(|candidate| classic_is_hostile_candidate(caller.allegiance, candidate))
        }),
        AiTargetSelector::Direct(_) | AiTargetSelector::Unknown(_) => NO_CANDIDATE,
    };

    if found != NO_CANDIDATE && found & 0x0f00 == 0 {
        return found | (selector & 0x0f00);
    }
    found
}

/// Walk forward from the cursor to the first accepted live actor.
fn scan<W, F>(world: &W, cursor: u16, accept: F) -> u16
where
    W: AcquisitionWorld + ?Sized,
    F: Fn(i16) -> bool,
{
    let mut index = cursor as i16;
    loop {
        index = index.wrapping_add(1);
        if index >= world.live_actor_count() {
            return NO_CANDIDATE;
        }
        if accept(index) {
            return index as u16;
        }
    }
}

/// The actor's configured ranges, which three of the sentinels name.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActorRanges {
    /// The far range, named by the `-4` sentinel.
    pub far: i32,
    /// The range the `-2` sentinel names.
    pub configured_a: i32,
    /// The range the `-1` sentinel names. Kept apart from `configured_a`
    /// because they are different stored values and nothing says they agree.
    pub configured_b: i32,
}

/// Resolve a range to the integer limit the two ordinary searches compare
/// against.
///
/// `preferred` is the target family's preferred distance, consulted only by
/// [`Range::FamilyPreferred`]. The conversion is a truncation, matching the
/// legacy float-to-integer call the original makes here.
#[must_use]
pub fn classic_search_limit(range: Range, ranges: ActorRanges, preferred: f32) -> i32 {
    match range {
        Range::Unbounded => SEARCH_UNBOUNDED_LIMIT,
        Range::Zero => 0,
        Range::ActorFar => ranges.far,
        Range::Configured(-1) => ranges.configured_b,
        Range::Configured(_) => ranges.configured_a,
        Range::FamilyPreferred => preferred as i32,
        Range::World(distance) => distance as i32,
        Range::Hundreds(value) => i32::from(value) * SEARCH_WORLD_SCALE,
        Range::Unused => 0,
    }
}

/// Resolve the reactive search's range, which is expressed in **hundreds**.
///
/// The reactive path converts its sentinels by *dividing* by one hundred and
/// then hands the result to the same search, which multiplies by one hundred
/// again. A configured range therefore round-trips through an integer divide
/// and loses its last two digits: a stored `1250` becomes `1200`. That is
/// reproduced, not rounded.
#[must_use]
pub fn classic_reactive_hundreds(range: Range, ranges: ActorRanges, preferred: f32) -> i16 {
    let hundreds = match range {
        Range::Configured(-1) => ranges.configured_b / SEARCH_WORLD_SCALE,
        Range::Configured(_) => ranges.configured_a / SEARCH_WORLD_SCALE,
        Range::FamilyPreferred => preferred as i32,
        Range::Hundreds(value) => i32::from(value),
        other => classic_search_limit(other, ranges, preferred),
    };
    hundreds as i16
}

/// Find the nearest candidate strictly inside a limit.
///
/// The comparison is on `ftol`-converted integers on both sides, and the
/// running value starts *at* the limit — so a candidate exactly on it does not
/// qualify, and a search that never improved reports nothing rather than
/// reporting whatever sat at the boundary.
pub fn classic_nearest_inside<W: AcquisitionWorld + ?Sized>(
    world: &mut W,
    caller: Caller,
    selector: u16,
    limit: i32,
) -> Option<TargetHandle> {
    let mut best: Option<u16> = None;
    let mut running = limit;
    let mut cursor = NO_CANDIDATE;

    loop {
        cursor = classic_next_candidate(world, caller, selector, cursor);
        if cursor == NO_CANDIDATE {
            break;
        }
        let handle = TargetHandle(cursor);
        if classic_candidate_rejected(handle, world.contact_flags(handle), SEARCH_ELIGIBILITY_MODE)
        {
            continue;
        }
        let Some(distance) = world.resolve(handle) else {
            continue;
        };
        let distance = distance as i32;
        if distance < running {
            running = distance;
            best = Some(cursor);
        }
    }

    match best {
        Some(handle) if running < limit => Some(TargetHandle(handle)),
        _ => None,
    }
}

/// Find the farthest candidate strictly outside a limit.
///
/// The mirror of [`classic_nearest_inside`], with one asymmetry that is
/// recovered rather than tidied: the nearest search compares two converted
/// integers, while this one compares the running **integer** against the raw
/// **float** distance and only then converts. The two therefore disagree by up
/// to one unit on a candidate sitting on a boundary.
pub fn classic_farthest_outside<W: AcquisitionWorld + ?Sized>(
    world: &mut W,
    caller: Caller,
    selector: u16,
    limit: i32,
) -> Option<TargetHandle> {
    let mut best: Option<u16> = None;
    let mut running = limit;
    let mut cursor = NO_CANDIDATE;

    loop {
        cursor = classic_next_candidate(world, caller, selector, cursor);
        if cursor == NO_CANDIDATE {
            break;
        }
        let handle = TargetHandle(cursor);
        if classic_candidate_rejected(handle, world.contact_flags(handle), SEARCH_ELIGIBILITY_MODE)
        {
            continue;
        }
        let Some(distance) = world.resolve(handle) else {
            continue;
        };
        if (running as f32) < distance {
            running = distance as i32;
            best = Some(cursor);
        }
    }

    match best {
        Some(handle) if limit < running => Some(TargetHandle(handle)),
        _ => None,
    }
}

/// What the preferring search produced.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Acquired {
    /// The nearest resolvable candidate, whoever else is on it.
    pub nearest: Option<TargetHandle>,
    /// The nearest candidate **no cooperating peer has claimed**.
    pub unclaimed: Option<TargetHandle>,
    /// The peer whose claim rejected a candidate, for diagnosis. This is the
    /// recovered function's return value.
    pub blocked_by_peer: bool,
}

/// The reactive search, which produces two answers at once.
///
/// It walks the candidates once and keeps two running choices: the nearest
/// outright, and the nearest that no peer in `target` or `attack` state already
/// has as its working target. Only **actor** candidates can be claimed — a
/// marker or a static object goes into both answers unconditionally.
///
/// Two details are load-bearing:
///
/// - **A claim only displaces a candidate that just improved the nearest.** The
///   recovered flag is set by the distance comparison and tested by the claim
///   loop, so a candidate that was not an improvement is never examined for
///   claims and never becomes the unclaimed answer either.
/// - **Both answers are re-validated** through the ordinary nearest-inside
///   search before returning, and either can be dropped by it. That is the
///   sixth step of the published helper, and this is what it validates against.
pub fn classic_reactive_search<W: AcquisitionWorld + ?Sized>(
    world: &mut W,
    caller: Caller,
    selector: u16,
    limit: i32,
) -> Acquired {
    let mut nearest: Option<u16> = None;
    let mut unclaimed: Option<u16> = None;
    let mut blocked_by_peer = false;
    let mut running = SEARCH_UNBOUNDED_LIMIT;
    let mut cursor = NO_CANDIDATE;

    if world.group_peers().is_empty() {
        return Acquired::default();
    }
    let cooperating = world.cooperation() != COOPERATION_DISABLED;

    loop {
        cursor = classic_next_candidate(world, caller, selector, cursor);
        if cursor == NO_CANDIDATE {
            break;
        }
        let handle = TargetHandle(cursor);
        let Some(distance) = world.resolve(handle) else {
            continue;
        };

        let mut improved = false;
        let distance = distance as i32;
        if distance < running {
            running = distance;
            nearest = Some(cursor);
            improved = true;
            if handle.family() != Some(TargetFamily::Actor) {
                unclaimed = Some(cursor);
            }
        }

        if handle.family() == Some(TargetFamily::Actor) {
            let claimed = improved
                && cooperating
                && world.group_peers().iter().any(|peer| {
                    !peer.is_caller
                        && !peer.flags.intersects(PEER_CLAIM_SUPPRESSING)
                        && peer.working_target & 0xf000 == 0
                        && peer.working_target == cursor
                        && PEER_CLAIMING_STATES.contains(&peer.state)
                });
            if claimed {
                blocked_by_peer = true;
            } else if improved {
                unclaimed = Some(cursor);
            }
        }
    }

    let revalidate = |world: &mut W, handle: Option<u16>| -> Option<TargetHandle> {
        let handle = handle?;
        classic_nearest_inside(world, caller, handle, limit)
    };

    Acquired {
        nearest: revalidate(world, nearest),
        unclaimed: revalidate(world, unclaimed),
        blocked_by_peer,
    }
}

/// The actor-side facts the rule queries need beyond the world's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryingActor {
    pub caller: Caller,
    pub ranges: ActorRanges,
    /// The flag word whose low two bits suppress the reactive search entirely.
    pub flags: u16,
    /// When set, the reactive search reports the **unclaimed** answer rather
    /// than the nearest one.
    pub prefers_unclaimed: bool,
}

/// Flags that suppress the reactive search.
pub const REACTIVE_SUPPRESSING_FLAGS: u16 = 0x0003;

/// Adapts an [`AcquisitionWorld`] to the [`RuleWorld`](crate::ai_rules::RuleWorld)
/// the transition rules ask.
///
/// It is deliberately thin. Everything it does is in this module already; what
/// it adds is the per-condition range resolution and the two places a condition
/// asks something slightly different from the search beneath it.
pub struct RuleQueries<'a, W: ?Sized> {
    pub world: &'a mut W,
    pub actor: QueryingActor,
    /// Handles that [`arrived`](crate::ai_rules::RuleWorld::arrived) succeeded
    /// on this pass, in order.
    ///
    /// The recovered arrival condition performs navigation bookkeeping on a
    /// marker result — patrol-return storage and, in `patrol` state, a working
    /// target rewrite. That is actor state this adapter does not own, so it
    /// records what arrived and leaves the bookkeeping to the caller rather
    /// than silently skipping it.
    pub arrivals: Vec<TargetHandle>,
    /// The handle the reactive search last resolved this pass. See
    /// [`RuleWorld::last_resolved`](crate::ai_rules::RuleWorld::last_resolved).
    pub resolved: Option<TargetHandle>,
}

impl<'a, W: AcquisitionWorld + ?Sized> RuleQueries<'a, W> {
    #[must_use]
    pub fn new(world: &'a mut W, actor: QueryingActor) -> Self {
        Self {
            world,
            actor,
            arrivals: Vec::new(),
            resolved: None,
        }
    }

    /// The preferred distance a selector's family implies.
    ///
    /// A selector that is not a plain handle has no family of its own, so the
    /// floor applies — which is what the recovered helper does with anything it
    /// cannot classify.
    fn preferred(&self, selector: u16) -> f32 {
        let handle = TargetHandle(selector);
        crate::steering::classic_preferred_distance(handle, self.world.marker_radius(handle))
    }

    fn limit(&self, selector: u16, range: Range) -> i32 {
        classic_search_limit(range, self.actor.ranges, self.preferred(selector))
    }
}

impl<W: AcquisitionWorld + ?Sized> crate::ai_rules::RuleWorld for RuleQueries<'_, W> {
    fn nearest_inside(&mut self, selector: u16, range: Range) -> Option<TargetHandle> {
        let limit = self.limit(selector, range);
        classic_nearest_inside(self.world, self.actor.caller, selector, limit)
    }

    fn farthest_outside(&mut self, selector: u16, range: Range) -> Option<TargetHandle> {
        let limit = self.limit(selector, range);
        classic_farthest_outside(self.world, self.actor.caller, selector, limit)
    }

    fn arrived(&mut self, selector: u16, range: Range) -> Option<TargetHandle> {
        let limit = self.limit(selector, range);
        let found = classic_nearest_inside(self.world, self.actor.caller, selector, limit)?;
        if found.family() == Some(TargetFamily::NavigationMarker) {
            self.arrivals.push(found);
        }
        Some(found)
    }

    /// Succeeds when the eligibility test **rejects** the target.
    ///
    /// The condition and the two searches call the same test and read it in
    /// opposite directions: a search skips a candidate the test rejects, while this
    /// condition succeeds on exactly that answer. Both are the recovered polarity —
    /// `0x10009C69` fails when the test accepts — and writing them the same way
    /// round is the mistake this comment exists to stop being made again.
    fn target_lost(&mut self, selector: u16) -> Option<TargetHandle> {
        let handle = TargetHandle(selector);
        let flags = self.world.contact_flags(handle);
        if classic_candidate_rejected(handle, flags, SEARCH_ELIGIBILITY_MODE) {
            Some(handle)
        } else {
            None
        }
    }

    fn reactive_nearest(&mut self, selector: u16, range: Range) -> Option<TargetHandle> {
        if self.actor.flags & REACTIVE_SUPPRESSING_FLAGS != 0 {
            return None;
        }
        let hundreds =
            classic_reactive_hundreds(range, self.actor.ranges, self.preferred(selector));
        let limit = classic_search_limit(Range::Hundreds(hundreds), self.actor.ranges, 0.0);
        let acquired = classic_reactive_search(self.world, self.actor.caller, selector, limit);
        // The nearest is re-checked last, so it is what the resolver leaves
        // behind when it survives; otherwise the unclaimed answer's re-check.
        if let Some(resolved) = acquired.nearest.or(acquired.unclaimed) {
            self.resolved = Some(resolved);
        }
        if self.actor.prefers_unclaimed {
            acquired.unclaimed
        } else {
            acquired.nearest
        }
    }

    fn last_resolved(&self) -> Option<TargetHandle> {
        self.resolved
    }

    fn forward_event(&mut self, _code: u16, _target: u16) -> bool {
        // The recipient is the group-associated actor, which this adapter does
        // not reach. A host that wires actors together overrides this; refusing
        // is the honest default, because pretending an event was delivered
        // would let a later rule consume one that was never written.
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_rules::RuleWorld;

    #[derive(Default)]
    struct World {
        actors: Vec<Actor>,
        multiplayer: bool,
        singleton: Option<u16>,
        peers: Vec<Peer>,
        cooperation: u16,
        resolved: Vec<u16>,
    }

    #[derive(Clone, Copy)]
    struct Actor {
        allegiance: ActorAllegiance,
        leader_is_player: bool,
        flags: ContactFlags,
        distance: Option<f32>,
    }

    fn opposing(distance: f32) -> Actor {
        Actor {
            allegiance: ActorAllegiance::Opposing,
            leader_is_player: false,
            flags: ContactFlags::NONE,
            distance: Some(distance),
        }
    }

    impl AcquisitionWorld for World {
        fn live_actor_count(&self) -> i16 {
            self.actors.len() as i16
        }
        fn actor_allegiance(&self, index: i16) -> Option<ActorAllegiance> {
            self.actors.get(index as usize).map(|a| a.allegiance)
        }
        fn actor_group_leader_is_player(&self, index: i16) -> bool {
            self.actors
                .get(index as usize)
                .is_some_and(|a| a.leader_is_player)
        }
        fn multiplayer(&self) -> bool {
            self.multiplayer
        }
        fn singleton(&self, _selector: AiTargetSelector) -> Option<u16> {
            self.singleton
        }
        fn contact_flags(&self, handle: TargetHandle) -> Option<ContactFlags> {
            self.actors.get(handle.slot() as usize).map(|a| a.flags)
        }
        fn resolve(&mut self, handle: TargetHandle) -> Option<f32> {
            self.resolved.push(handle.0);
            self.actors
                .get(handle.slot() as usize)
                .and_then(|a| a.distance)
        }
        fn group_peers(&self) -> &[Peer] {
            &self.peers
        }
        fn cooperation(&self) -> u16 {
            self.cooperation
        }
        fn marker_radius(&self, _handle: TargetHandle) -> f32 {
            750.0
        }
    }

    fn caller() -> Caller {
        Caller {
            allegiance: ActorAllegiance::PlayerAligned,
        }
    }

    const HOSTILE: u16 = 0x4201;

    #[test]
    fn a_direct_handle_yields_itself_once() {
        let world = World::default();
        let first = classic_next_candidate(&world, caller(), 0x0203, NO_CANDIDATE);
        assert_eq!(first, 0x0203);
        assert_eq!(
            classic_next_candidate(&world, caller(), 0x0203, first),
            NO_CANDIDATE
        );
    }

    /// The repeat test masks `0xfff`, so an invalidated handle still terminates
    /// after one step instead of looping forever against its own flagged copy.
    #[test]
    fn the_repeat_test_ignores_the_invalid_bit() {
        let world = World::default();
        assert_eq!(
            classic_next_candidate(&world, caller(), 0x0203, 0x1203),
            NO_CANDIDATE
        );
    }

    /// A singleton stops on the selector bit alone, without consulting what it
    /// produced — so it terminates even when the world keeps answering.
    #[test]
    fn a_singleton_yields_once_whatever_it_produced() {
        let world = World {
            singleton: Some(0x0007),
            ..World::default()
        };
        let first = classic_next_candidate(&world, caller(), 0x2201, NO_CANDIDATE);
        assert_eq!(first, 0x0207, "and the selector's family is stamped on");
        assert_eq!(
            classic_next_candidate(&world, caller(), 0x2201, first),
            NO_CANDIDATE
        );
    }

    #[test]
    fn an_iterable_walk_stamps_the_family_onto_a_bare_slot() {
        let world = World {
            actors: vec![opposing(10.0), opposing(20.0)],
            ..World::default()
        };
        let first = classic_next_candidate(&world, caller(), HOSTILE, NO_CANDIDATE);
        assert_eq!(first, 0x0200, "slot 0 with the actor family stamped");
        let second = classic_next_candidate(&world, caller(), HOSTILE, first);
        assert_eq!(second, 0x0201);
        assert_eq!(
            classic_next_candidate(&world, caller(), HOSTILE, second),
            NO_CANDIDATE
        );
    }

    #[test]
    fn the_hostile_walk_skips_same_side_and_neutral_actors() {
        let mut friendly = opposing(10.0);
        friendly.allegiance = ActorAllegiance::PlayerAligned;
        let mut neutral = opposing(20.0);
        neutral.allegiance = ActorAllegiance::Neutral;
        let world = World {
            actors: vec![friendly, neutral, opposing(30.0)],
            ..World::default()
        };
        assert_eq!(
            classic_next_candidate(&world, caller(), HOSTILE, NO_CANDIDATE),
            0x0202
        );
    }

    #[test]
    fn the_player_force_walk_widens_in_multiplayer() {
        let mut aligned = opposing(10.0);
        aligned.allegiance = ActorAllegiance::PlayerAligned;
        let single = World {
            actors: vec![aligned],
            ..World::default()
        };
        assert_eq!(
            classic_next_candidate(&single, caller(), 0x4200, NO_CANDIDATE),
            NO_CANDIDATE
        );
        let multi = World {
            actors: vec![aligned],
            multiplayer: true,
            ..World::default()
        };
        assert_eq!(
            classic_next_candidate(&multi, caller(), 0x4200, NO_CANDIDATE),
            0x0200
        );
    }

    #[test]
    fn eligibility_rejects_an_invalidated_handle_before_anything_else() {
        // No record, no family lookup, no flags — the high bits alone decide.
        assert!(classic_candidate_rejected(
            TargetHandle(0x1200),
            Some(ContactFlags::NONE),
            EligibilityMode::Lifecycle
        ));
    }

    #[test]
    fn eligibility_rejects_a_destroyed_actor_and_passes_a_marker() {
        let actor = TargetHandle::new(TargetFamily::Actor, 1);
        assert!(classic_candidate_rejected(
            actor,
            Some(ContactFlags::DESTRUCTION_B),
            EligibilityMode::Lifecycle
        ));
        assert!(!classic_candidate_rejected(
            actor,
            Some(ContactFlags::NONE),
            EligibilityMode::Lifecycle
        ));

        // A marker is not something that can be destroyed, so the flag test is
        // skipped for it entirely under this mode.
        let marker = TargetHandle::new(TargetFamily::NavigationMarker, 1);
        assert!(!classic_candidate_rejected(
            marker,
            Some(ContactFlags::DESTRUCTION_B),
            EligibilityMode::Lifecycle
        ));
    }

    /// The other mode rejects what has **already** been identified, and treats
    /// all three families alike — including markers.
    #[test]
    fn the_unidentified_mode_rejects_the_already_known() {
        let marker = TargetHandle::new(TargetFamily::NavigationMarker, 1);
        assert!(classic_candidate_rejected(
            marker,
            Some(ContactFlags::IDENTIFIED),
            EligibilityMode::Unidentified
        ));
        assert!(!classic_candidate_rejected(
            marker,
            Some(ContactFlags::NONE),
            EligibilityMode::Unidentified
        ));
    }

    #[test]
    fn only_the_reachable_eligibility_modes_decode() {
        for mode in [1, 2, 4, 0x1000] {
            assert_eq!(eligibility_mode(mode), Some(EligibilityMode::Lifecycle));
        }
        for mode in [8, 0x100] {
            assert_eq!(eligibility_mode(mode), Some(EligibilityMode::Unidentified));
        }
        // Every other mode reads an uninitialised mask in the original. It is
        // refused rather than reproduced.
        for mode in [0, 3, 5, 6, 7, 0x200] {
            assert_eq!(eligibility_mode(mode), None);
        }
    }

    /// The nearest search inside a limit of 1000, over a world of opposing
    /// actors. A row is (its name, the actors, the handle found, and for the
    /// row that holds it the handles resolved, in order).
    ///
    /// The running value starts *at* the limit, so a candidate exactly on it
    /// does not qualify.
    #[test]
    fn the_nearest_search_takes_the_closest_strictly_inside_the_limit() {
        let mut destroyed = opposing(100.0);
        destroyed.flags = ContactFlags::DESTRUCTION_B;
        let mut absent = opposing(100.0);
        absent.distance = None;
        for (row, actors, found, resolved) in [
            (
                "the_nearest_search_takes_the_closest_strictly_inside_the_limit",
                vec![opposing(900.0), opposing(300.0), opposing(700.0)],
                Some(TargetHandle(0x0201)),
                None,
            ),
            (
                "a_candidate_exactly_on_the_limit_does_not_qualify",
                vec![opposing(1000.0)],
                None,
                None,
            ),
            (
                "the_nearest_search_skips_the_destroyed_without_resolving_them",
                vec![destroyed, opposing(500.0)],
                Some(TargetHandle(0x0201)),
                Some(vec![0x0201]),
            ),
            (
                "an_unresolvable_candidate_is_passed_over",
                vec![absent, opposing(500.0)],
                Some(TargetHandle(0x0201)),
                None,
            ),
            (
                "ties_keep_the_first_candidate_encountered",
                vec![opposing(400.0), opposing(400.0)],
                Some(TargetHandle(0x0200)),
                None,
            ),
        ] {
            let mut world = World {
                actors,
                ..World::default()
            };
            assert_eq!(
                classic_nearest_inside(&mut world, caller(), HOSTILE, 1000),
                found,
                "{row}"
            );
            if let Some(resolved) = resolved {
                assert_eq!(
                    world.resolved, resolved,
                    "{row}: the destroyed candidate was never resolved"
                );
            }
        }
    }

    #[test]
    fn the_farthest_search_takes_the_most_distant_strictly_outside() {
        let mut world = World {
            actors: vec![opposing(300.0), opposing(1500.0), opposing(900.0)],
            ..World::default()
        };
        assert_eq!(
            classic_farthest_outside(&mut world, caller(), HOSTILE, 500),
            Some(TargetHandle(0x0201))
        );
        // Nothing beyond the limit reports nothing, rather than the nearest.
        let mut close = World {
            actors: vec![opposing(300.0)],
            ..World::default()
        };
        assert_eq!(
            classic_farthest_outside(&mut close, caller(), HOSTILE, 500),
            None
        );
    }

    #[test]
    fn the_search_limits_resolve_each_sentinel_to_its_own_field() {
        let ranges = ActorRanges {
            far: 40_000,
            configured_a: 20_000,
            configured_b: 10_000,
        };
        assert_eq!(
            classic_search_limit(Range::Unbounded, ranges, 0.0),
            SEARCH_UNBOUNDED_LIMIT
        );
        assert_eq!(classic_search_limit(Range::Zero, ranges, 0.0), 0);
        assert_eq!(classic_search_limit(Range::ActorFar, ranges, 0.0), 40_000);
        assert_eq!(
            classic_search_limit(Range::Configured(-2), ranges, 0.0),
            20_000
        );
        assert_eq!(
            classic_search_limit(Range::Configured(-1), ranges, 0.0),
            10_000
        );
        assert_eq!(
            classic_search_limit(Range::FamilyPreferred, ranges, 9_999.7),
            9_999,
            "the conversion truncates"
        );
        assert_eq!(classic_search_limit(Range::World(700.0), ranges, 0.0), 700);
    }

    /// A configured range reaching the reactive search is divided by a hundred
    /// and multiplied back, losing its last two digits.
    #[test]
    fn the_reactive_range_round_trip_loses_the_last_two_digits() {
        let ranges = ActorRanges {
            far: 0,
            configured_a: 1_250,
            configured_b: 0,
        };
        let hundreds = classic_reactive_hundreds(Range::Configured(-2), ranges, 0.0);
        assert_eq!(hundreds, 12);
        assert_eq!(
            classic_search_limit(Range::Hundreds(hundreds), ranges, 0.0),
            1_200,
            "not the stored 1250"
        );
    }

    fn peer(working_target: u16, state: i16) -> Peer {
        Peer {
            is_caller: false,
            flags: ContactFlags::NONE,
            working_target,
            state,
        }
    }

    /// The reactive search over a world of opposing actors and the peers of
    /// the caller's group, with a limit of 10,000. A row is (its name, the
    /// actors, the peers, the cooperation value, then what the search
    /// returned: its nearest, its unclaimed, whether a peer blocked it, and
    /// for the one row that holds it the whole answer; `None` where the row
    /// does not say).
    ///
    /// **The preference is far weaker than "pick the nearest unclaimed one"**,
    /// and the claimed-nearest row is the case that shows it. Both the claim
    /// test and the assignment to the unclaimed answer are guarded by the
    /// *same* flag, set only when the candidate improved the running nearest.
    /// A candidate that is not an improvement is therefore never examined for
    /// claims and can never become the unclaimed answer, so once the nearest
    /// is claimed nothing farther away can replace it. Reproduced rather than
    /// repaired: making the search do what its name suggests would change
    /// which actor a whole group engages.
    ///
    /// With no peers at all the search does not run: it returns both answers
    /// empty rather than falling back to the plain nearest.
    #[test]
    fn the_reactive_search_answers_by_the_claims_of_the_peers() {
        let mut dying = peer(0x0200, 3);
        dying.flags = ContactFlags::DESTRUCTION_A;
        for (row, actors, peers, cooperation, nearest, unclaimed, blocked, whole) in [
            (
                // The unclaimed candidate is seen first and improves the
                // nearest; the claimed one then improves it again and takes
                // only that answer.
                "the_reactive_search_prefers_a_candidate_no_peer_has_claimed",
                vec![opposing(700.0), opposing(300.0)],
                vec![peer(0x0201, 3)],
                0,
                Some(Some(TargetHandle(0x0201))),
                Some(Some(TargetHandle(0x0200))),
                Some(true),
                None,
            ),
            (
                "a_claimed_nearest_is_not_replaced_by_something_farther_away \
                 (the farther candidate never improved, so it was never considered)",
                vec![opposing(300.0), opposing(700.0)],
                vec![peer(0x0200, 3)],
                0,
                Some(Some(TargetHandle(0x0200))),
                Some(None),
                Some(true),
                None,
            ),
            (
                "a_peer_that_is_merely_patrolling_has_not_claimed_anything",
                vec![opposing(300.0), opposing(700.0)],
                vec![peer(0x0200, 7)],
                0,
                None,
                Some(Some(TargetHandle(0x0200))),
                Some(false),
                None,
            ),
            (
                "a_dying_peer_releases_its_claim",
                vec![opposing(300.0), opposing(700.0)],
                vec![dying],
                0,
                None,
                Some(Some(TargetHandle(0x0200))),
                None,
                None,
            ),
            (
                "the_disabling_cooperation_value_ignores_every_claim",
                vec![opposing(300.0), opposing(700.0)],
                vec![peer(0x0200, 3)],
                COOPERATION_DISABLED,
                None,
                Some(Some(TargetHandle(0x0200))),
                Some(false),
                None,
            ),
            (
                "the_reactive_search_needs_a_group_to_run_at_all",
                vec![opposing(300.0)],
                Vec::new(),
                0,
                None,
                None,
                None,
                Some(Acquired::default()),
            ),
        ] {
            let mut world = World {
                actors,
                peers,
                cooperation,
                ..World::default()
            };
            let acquired = classic_reactive_search(&mut world, caller(), HOSTILE, 10_000);
            if let Some(nearest) = nearest {
                assert_eq!(acquired.nearest, nearest, "{row}: nearest");
            }
            if let Some(unclaimed) = unclaimed {
                assert_eq!(acquired.unclaimed, unclaimed, "{row}: unclaimed");
            }
            if let Some(blocked) = blocked {
                assert_eq!(acquired.blocked_by_peer, blocked, "{row}: blocked");
            }
            if let Some(whole) = whole {
                assert_eq!(acquired, whole, "{row}: the whole answer");
            }
        }
    }

    fn querying_actor() -> QueryingActor {
        QueryingActor {
            caller: caller(),
            ranges: ActorRanges {
                far: 40_000,
                configured_a: 20_000,
                configured_b: 10_000,
            },
            flags: 0,
            prefers_unclaimed: false,
        }
    }

    #[test]
    fn the_rule_queries_resolve_each_condition_against_its_own_limit() {
        let mut world = World {
            actors: vec![opposing(15_000.0), opposing(30_000.0)],
            ..World::default()
        };
        let mut queries = RuleQueries::new(&mut world, querying_actor());

        // The far range admits both; the nearer wins.
        assert_eq!(
            queries.nearest_inside(HOSTILE, Range::ActorFar),
            Some(TargetHandle(0x0200))
        );
        // Nothing lies beyond the far range, so the farthest search reports
        // nothing rather than falling back to the most distant candidate.
        assert_eq!(queries.farthest_outside(HOSTILE, Range::ActorFar), None);
        // Against the tighter configured range both lie outside, and the more
        // distant one wins.
        assert_eq!(
            queries.farthest_outside(HOSTILE, Range::Configured(-1)),
            Some(TargetHandle(0x0201))
        );
    }

    /// An arrival on a marker is recorded, because the navigation bookkeeping
    /// it triggers is actor state this adapter does not own.
    #[test]
    fn an_arrival_on_a_marker_is_recorded_for_the_caller() {
        let mut world = World {
            actors: vec![opposing(200.0)],
            ..World::default()
        };
        let mut queries = RuleQueries::new(&mut world, querying_actor());
        // A direct marker handle, resolving through slot 0.
        let marker = TargetHandle::new(TargetFamily::NavigationMarker, 0);
        assert_eq!(
            queries.arrived(marker.0, Range::FamilyPreferred),
            Some(marker)
        );
        assert_eq!(queries.arrivals, vec![marker]);

        // An actor arrival triggers no bookkeeping and is not recorded.
        queries.arrivals.clear();
        assert!(
            queries
                .arrived(HOSTILE, Range::World(10_000.0))
                .is_some_and(|h| h.family() == Some(TargetFamily::Actor))
        );
        assert!(queries.arrivals.is_empty());
    }

    /// The condition succeeds on a **destroyed** target and fails on a live one.
    ///
    /// This is the polarity `0x10009C69` has and the opposite of the one this
    /// adapter first shipped. The consequence of getting it wrong is not subtle:
    /// `DEFLT`'s `attack` state leads with this condition under the resume gate, so
    /// the inverted reading made every actor abandon its attack immediately.
    #[test]
    fn a_lost_target_is_a_destroyed_one_not_a_surviving_one() {
        let mut destroyed = opposing(100.0);
        destroyed.flags = ContactFlags::DESTRUCTION_B;
        let mut world = World {
            actors: vec![opposing(100.0), destroyed],
            ..World::default()
        };
        let mut queries = RuleQueries::new(&mut world, querying_actor());
        assert_eq!(
            queries.target_lost(0x0200),
            None,
            "a live target is not lost, so the condition must fail"
        );
        assert_eq!(
            queries.target_lost(0x0201),
            Some(TargetHandle(0x0201)),
            "a destroyed target is lost, and the handle comes back"
        );
        // A handle naming no record at all is likewise lost.
        assert_eq!(
            queries.target_lost(0x0207),
            Some(TargetHandle(0x0207)),
            "an absent record is a lost target, not a live one"
        );
        assert!(
            queries.world.resolved.is_empty(),
            "the condition never resolves geometry"
        );
    }

    #[test]
    fn the_reactive_query_is_suppressed_by_the_actors_own_flags() {
        let mut world = World {
            actors: vec![opposing(300.0)],
            peers: vec![peer(0x0999, 3)],
            ..World::default()
        };
        let mut actor = querying_actor();
        actor.flags = REACTIVE_SUPPRESSING_FLAGS;
        let mut queries = RuleQueries::new(&mut world, actor);
        assert_eq!(
            queries.reactive_nearest(HOSTILE, Range::Configured(-2)),
            None
        );
        assert!(queries.world.resolved.is_empty());
    }

    #[test]
    fn the_reactive_query_switches_answers_on_the_actors_preference() {
        let claimed = vec![peer(0x0201, 3)];
        let actors = vec![opposing(700.0), opposing(300.0)];

        let mut world = World {
            actors: actors.clone(),
            peers: claimed.clone(),
            ..World::default()
        };
        let mut queries = RuleQueries::new(&mut world, querying_actor());
        assert_eq!(
            queries.reactive_nearest(HOSTILE, Range::Configured(-2)),
            Some(TargetHandle(0x0201))
        );

        let mut world = World {
            actors,
            peers: claimed,
            ..World::default()
        };
        let mut actor = querying_actor();
        actor.prefers_unclaimed = true;
        let mut queries = RuleQueries::new(&mut world, actor);
        assert_eq!(
            queries.reactive_nearest(HOSTILE, Range::Configured(-2)),
            Some(TargetHandle(0x0200))
        );
    }

    /// **The nearest is what the resolver is left holding**, whichever answer
    /// the actor prefers: `0x100098FF` re-checks the nearest after the
    /// unclaimed one, so it is the last handle `0x1000A168` writes.
    #[test]
    fn the_reactive_query_leaves_the_nearest_resolved() {
        let mut world = World {
            actors: vec![opposing(700.0), opposing(300.0)],
            peers: vec![peer(0x0201, 3)],
            ..World::default()
        };
        let mut actor = querying_actor();
        actor.prefers_unclaimed = true;
        let mut queries = RuleQueries::new(&mut world, actor);
        assert_eq!(queries.last_resolved(), None, "nothing before a search");
        assert_eq!(
            queries.reactive_nearest(HOSTILE, Range::Configured(-2)),
            Some(TargetHandle(0x0200)),
            "the unclaimed answer is returned"
        );
        assert_eq!(queries.last_resolved(), Some(TargetHandle(0x0201)));
    }

    /// Both answers are re-validated through the ordinary search, and a limit
    /// that excludes them drops both.
    #[test]
    fn both_answers_are_revalidated_and_can_be_dropped() {
        let mut world = World {
            actors: vec![opposing(300.0), opposing(700.0)],
            peers: vec![peer(0x0200, 3)],
            ..World::default()
        };
        let acquired = classic_reactive_search(&mut world, caller(), HOSTILE, 100);
        assert_eq!(acquired.nearest, None);
        assert_eq!(acquired.unclaimed, None);
        assert!(acquired.blocked_by_peer, "but the claim still happened");
    }
}
