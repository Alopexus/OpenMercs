//! The AI transition rules: how an actor's `AIT` tables become a state change.
//!
//! Four things happen per pass and each is separately recovered — the tables
//! **merge**, the selectors **substitute**, a condition **evaluates**, and a
//! gate decides what to do with the destination. This module owns all four and
//! owns no world query: the conditions ask a [`RuleWorld`] a caller supplies,
//! for the same reason the mission kernel takes its target outcomes injected.
//!
//! Nothing here reads an `AIT` resource. `mercs-formats::ai_rules` parses one
//! and a caller converts it, so this stays a kernel.
//!
//! See `docs/behavior/ai-transition-rules.md`.

use crate::ai::TargetHandle;

/// Pointer slots the per-actor merged rule list holds, **including its null
/// terminator** — so five rules, not six.
///
/// Off by one here silently drops the lowest-priority rule of an actor that has
/// exactly five, which is the case a test would never happen to cover.
pub const MERGED_RULE_SLOTS: usize = 6;
/// Rules that fit in those slots.
pub const MERGED_RULE_CAPACITY: usize = MERGED_RULE_SLOTS - 1;

/// Table layers an actor carries. Merged **last first**, so a later layer wins.
pub const TABLE_LAYERS: usize = 3;

/// What a rule tests.
///
/// The opcode is **also an event code**. Every rule's opcode is compared
/// against the actor's pending event before its condition is considered, and
/// the forward-event gate writes the sending rule's opcode as the event the
/// receiver will match. The two uses are one field, which is why a condition
/// enum and an event enum would be the same enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// Opcode zero, whose dispatch slot is **null**.
    ///
    /// It is not "match the pending event" — that check is separate and applies
    /// to every rule. Nothing in the shipped tables uses opcode zero, and a
    /// rule that did would call through the null slot in the original unless
    /// the pending-event check caught it first. Here it simply never succeeds.
    Unimplemented,
    /// Nearest valid candidate **strictly inside** a range.
    NearestInside,
    /// Farthest valid candidate **strictly outside** a range.
    FarthestOutside,
    /// Arrival or inside-range test, with navigation-target side effects.
    Arrival,
    /// Returns selector A unchanged.
    Passthrough,
    /// Always false. Used by the inert `state = -1` profile records, so it is a
    /// real authored value rather than a hole in the table.
    AlwaysFalse,
    /// Returns selector A when the target **fails** the lifecycle test — when it
    /// is destroyed, invalidated, or names no record at all.
    ///
    /// **The polarity is the opposite of what this condition was first read as**,
    /// and the sign of the mistake is what makes it worth spelling out.
    /// `0x10009C69` calls the shared eligibility test and fails when that test
    /// *accepts*; the test returns nonzero for **rejected**, which the two
    /// searches confirm by resolving a candidate only when it returns zero. So the
    /// condition succeeds exactly when the target is gone.
    ///
    /// Read the other way it made the shipped tables incoherent: `DEFLT`'s
    /// `attack` state leads with this condition under the resume gate, so an
    /// actor with a *live* target would have abandoned its attack on the first
    /// tick of every engagement. Read this way it is the obvious rule — *my
    /// target is gone, go back to what I was doing* — and the reactive
    /// acquisition saving the actor's previous state is what it resumes to.
    TargetLost,
    /// Reactive nearest-valid acquisition, using the actor's range
    /// configuration.
    ReactiveNearest,
    Unknown(u16),
}

impl Condition {
    #[must_use]
    pub fn from_legacy(value: u16) -> Self {
        match value {
            0 => Self::Unimplemented,
            1 => Self::NearestInside,
            2 => Self::FarthestOutside,
            3 => Self::Arrival,
            4 => Self::Passthrough,
            5 => Self::AlwaysFalse,
            6 => Self::TargetLost,
            7 => Self::ReactiveNearest,
            other => Self::Unknown(other),
        }
    }

    /// The serialized opcode, which is also the event code the forward-event
    /// gate writes and the pending-event check matches on.
    #[must_use]
    pub fn to_legacy(self) -> u16 {
        match self {
            Self::Unimplemented => 0,
            Self::NearestInside => 1,
            Self::FarthestOutside => 2,
            Self::Arrival => 3,
            Self::Passthrough => 4,
            Self::AlwaysFalse => 5,
            Self::TargetLost => 6,
            Self::ReactiveNearest => 7,
            Self::Unknown(other) => other,
        }
    }
}

/// What a rule does with its destination once the condition has succeeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Accept the destination unconditionally.
    Accept,
    /// Clear the saved-state stack, then accept.
    ClearStack,
    /// Save the current state and target, then accept.
    Save,
    /// Resume a saved state and target, **suppressing this rule's own
    /// destination**. Accepts only when there is nothing saved.
    Resume,
    /// Forward an event to the group-associated actor, suppressing this rule's
    /// destination.
    ForwardEvent,
    Unknown(u8),
}

impl Gate {
    #[must_use]
    pub fn from_legacy(value: u8) -> Self {
        match value {
            0 => Self::Accept,
            1 => Self::ClearStack,
            2 => Self::Save,
            3 => Self::Resume,
            4 => Self::ForwardEvent,
            other => Self::Unknown(other),
        }
    }

    /// Whether the gate suppresses the rule's own destination.
    ///
    /// Two of the five do, and for different reasons: `Resume` has a
    /// destination of its own to go to, and `ForwardEvent` is not a transition
    /// at all. A gate treated as accepting would send the actor somewhere the
    /// rule never meant it to go.
    ///
    /// `Resume` suppresses only when it had something to resume; with an empty
    /// stack it accepts. That is why this takes the stack's state rather than
    /// answering from the gate alone.
    #[must_use]
    pub fn suppresses_destination(self, anything_saved: bool) -> bool {
        match self {
            Gate::Resume => anything_saved,
            Gate::ForwardEvent => true,
            _ => false,
        }
    }
}

/// One rule, as plain data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionRule {
    pub condition: Condition,
    pub selector_a: u16,
    /// Selector B, or a numeric operand — which of the two depends on the
    /// condition, and the serialized field is the same either way.
    pub operand_b: i16,
    pub gate: Gate,
    pub destination_state: i16,
    pub destination_selector: u16,
}

/// Where a selector is being resolved, which changes what two of the three
/// special values mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Condition,
    Destination,
}

/// Special selector values the resolver substitutes.
pub mod selector {
    /// The working or current target, in both positions.
    pub const WORKING_TARGET: u16 = 0x0040;
    /// Zero during condition evaluation, and the **condition's result handle**
    /// during destination evaluation. This is what lets a rule acquire a handle
    /// and then enter a state aimed at it.
    pub const CONDITION_RESULT: u16 = 0x0025;
    /// The persistent target, in both positions.
    pub const PERSISTENT_TARGET: u16 = 0x002A;
}

/// The targets a substitution draws on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Targets {
    pub working: u16,
    pub persistent: u16,
}

/// Substitute a selector for the position it appears in.
///
/// `result` is the handle the condition produced, and is only consulted in
/// [`Position::Destination`]. Passing it in the condition position would let a
/// rule read its own answer before it had one.
#[must_use]
pub fn substitute(selector: u16, position: Position, targets: Targets, result: u16) -> u16 {
    match selector {
        selector::WORKING_TARGET => targets.working,
        selector::PERSISTENT_TARGET => targets.persistent,
        selector::CONDITION_RESULT => match position {
            Position::Condition => 0,
            Position::Destination => result,
        },
        other => other,
    }
}

/// What a serialized range operand asks for.
///
/// The sentinels are negative and the ordinary values are not, so a reader that
/// treated the field as a plain distance would ask for a range of minus four
/// hundred world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Range {
    /// No bound. The nearest-inside search starts from a limit no world
    /// distance reaches.
    Unbounded,
    /// A limit of zero, which the farthest-outside search uses to mean *any
    /// candidate at all qualifies*.
    Zero,
    /// The actor's far range.
    ActorFar,
    /// The actor's other configured ranges, kept apart because they are
    /// different configured values and nothing says they agree.
    Configured(i16),
    /// The target family's preferred radius.
    FamilyPreferred,
    /// A world distance — the serialized number multiplied by one hundred.
    World(f32),
    /// The serialized number **unscaled**, in hundreds of world units. Only
    /// the reactive search asks for this, because it scales internally.
    Hundreds(i16),
    /// The condition does not read its operand.
    Unused,
}

/// Serialized world-distance scale for a range operand.
pub const RANGE_WORLD_SCALE: f32 = 100.0;
/// The limit the unbounded nearest-inside search starts from.
pub const RANGE_UNBOUNDED: i32 = 100_000_000;

/// Resolve a serialized range operand **for the condition that reads it**.
///
/// There is no single mapping, and assuming one is the natural mistake: the
/// specification's summary — `-4` is the far range, `-2` and `-1` are other
/// configured ranges, `0` is the family radius — is a *union across the three
/// searching conditions*, not a rule any one of them follows.
///
/// Read separately, each condition recognises its own subset and lets every
/// other value fall through to the ordinary arithmetic:
///
/// | operand | nearest inside | farthest outside | reactive nearest |
/// |---:|---|---|---|
/// | `-4` | `-400` world units | actor far range | `-4` hundreds |
/// | `-3` | unbounded | zero | `-3` hundreds |
/// | `-2` | `-200` world units | configured | configured |
/// | `-1` | `-100` world units | `-100` world units | configured |
/// | `0` | zero | family radius | family radius |
/// | `n>0` | `n × 100` | `n × 100` | `n` hundreds |
///
/// A sentinel outside its own condition's subset becomes a **negative limit**,
/// which no distance satisfies — so it does not mean *unbounded* or *default*,
/// it means the condition never succeeds. The shipped tables never do this: the
/// sentinels each appear under a condition that recognises them, which is a
/// check on this reading rather than a coincidence.
#[must_use]
pub fn range_operand(condition: Condition, value: i16) -> Range {
    match condition {
        Condition::NearestInside => match value {
            -3 => Range::Unbounded,
            v => Range::World(f32::from(v) * RANGE_WORLD_SCALE),
        },
        // Arrival delegates to the nearest-inside search, substituting the
        // family radius for a zero operand before it does.
        Condition::Arrival => match value {
            0 => Range::FamilyPreferred,
            -3 => Range::Unbounded,
            v => Range::World(f32::from(v) * RANGE_WORLD_SCALE),
        },
        Condition::FarthestOutside => match value {
            -3 => Range::Zero,
            -4 => Range::ActorFar,
            -2 => Range::Configured(-2),
            0 => Range::FamilyPreferred,
            v => Range::World(f32::from(v) * RANGE_WORLD_SCALE),
        },
        Condition::ReactiveNearest => match value {
            -2 => Range::Configured(-2),
            -1 => Range::Configured(-1),
            0 => Range::FamilyPreferred,
            v => Range::Hundreds(v),
        },
        Condition::Unimplemented
        | Condition::Passthrough
        | Condition::AlwaysFalse
        | Condition::TargetLost
        | Condition::Unknown(_) => Range::Unused,
    }
}

/// The world questions a condition asks.
///
/// Every one takes an **already substituted** selector, so an implementation
/// never has to know about the special values. Each returns the handle it
/// resolved, or `None` for a condition that did not succeed.
pub trait RuleWorld {
    fn nearest_inside(&mut self, selector: u16, range: Range) -> Option<TargetHandle>;
    fn farthest_outside(&mut self, selector: u16, range: Range) -> Option<TargetHandle>;
    fn arrived(&mut self, selector: u16, range: Range) -> Option<TargetHandle>;
    /// Whether the target is **gone** — destroyed, invalidated, or naming no
    /// record. See [`Condition::TargetLost`]: the handle comes back on the answer
    /// *yes*, which is the opposite of what the name of the underlying eligibility
    /// test suggests.
    fn target_lost(&mut self, selector: u16) -> Option<TargetHandle>;
    fn reactive_nearest(&mut self, selector: u16, range: Range) -> Option<TargetHandle>;

    /// **The handle the last search resolved**, which the original leaves in
    /// the actor's `+0xDC` and [`RuleActor::active_handle`] models.
    ///
    /// `0x1000A168` opens with `actor[+0xDC] = handle` and every search
    /// resolves its candidates through it. The reactive search `0x100098FF`
    /// re-checks its two answers last, the nearest after the unclaimed, so a
    /// sighting leaves the nearest enemy there. That field is what gate 4
    /// forwards to the leader. `None` when nothing has been resolved, which
    /// leaves the field as it was.
    fn last_resolved(&self) -> Option<TargetHandle> {
        None
    }

    /// Forward an event to the group-associated actor.
    ///
    /// `code` is the **sending rule's condition opcode**, which is what the
    /// receiver compares its own rules' opcodes against, and `target` is the
    /// sender's active resolver handle. Neither is the rule's destination
    /// selector: the gate does not read one.
    ///
    /// Written **only when no event is already pending** on the recipient, so
    /// this returns whether it was taken.
    fn forward_event(&mut self, code: u16, target: u16) -> bool;
}

/// An actor's saved state, for the gates that use it.
///
/// It is **one entry deep**, and that is not a simplification. The recovered
/// save gate appends only while the count is zero and otherwise overwrites the
/// single slot without growing, so an actor that saves twice has forgotten the
/// first. A growable stack would return an actor to a state the original had
/// already discarded, and it would do so only in the nested case a simple test
/// never reaches.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SavedStates {
    entry: Option<(i16, u16)>,
}

/// How many entries the saved-state slot holds.
pub const SAVED_STATE_DEPTH: usize = 1;

impl SavedStates {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Save a state and target, discarding whatever was there.
    pub fn push(&mut self, state: i16, target: u16) {
        self.entry = Some((state, target));
    }

    pub fn pop(&mut self) -> Option<(i16, u16)> {
        self.entry.take()
    }

    /// What is saved, without consuming it.
    #[must_use]
    pub fn peek(&self) -> Option<(i16, u16)> {
        self.entry
    }

    pub fn clear(&mut self) {
        self.entry = None;
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entry.is_none()
    }
}

/// What a pass decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub state: i16,
    pub target: u16,
    /// Which rule of the merged list produced it, for diagnosis.
    pub rule: usize,
    /// Whether the actor actually moved.
    ///
    /// A destination no rule table declares is **refused** by the entry guard, and
    /// the pass still ends. So a transition can be decided and not applied, and the
    /// two answers are different: the caller skips the state handler on *decided*,
    /// while *applied* is what says where the actor is.
    pub applied: bool,
}

/// The actor state one pass reads and updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleActor {
    pub state: i16,
    pub targets: Targets,
    pub saved: SavedStates,
    /// The event another actor forwarded to this one, as `(code, target)`.
    ///
    /// The code is a condition opcode. A pass consumes it against the first
    /// rule whose opcode and substituted selector A both match; consuming
    /// clears it, and the recipient never re-reads it.
    pub pending_event: Option<(u16, u16)>,
    /// The handle the target resolver last produced, which the forward-event
    /// gate sends as the event's target.
    pub active_handle: u16,
}

impl RuleActor {
    /// A freshly spawned actor.
    ///
    /// Its state is [`crate::ai::UNASSIGNED_STATE`], which is what the recovered
    /// reset stores and is not one of the twelve named states. Nothing runs for an
    /// actor in it until a live-record change moves it.
    #[must_use]
    pub fn spawned() -> Self {
        Self {
            state: crate::ai::UNASSIGNED_STATE,
            targets: Targets::default(),
            saved: SavedStates::new(),
            pending_event: None,
            active_handle: 0,
        }
    }
}

/// Merge an actor's table layers into its rule list.
///
/// Three things happen and each is load-bearing:
///
/// - **Slot 2 first, then 1, then 0.** A later layer has first priority, which
///   is what lets a mission order override a profile default.
/// - **A duplicate `(condition, selector_a)` pair is skipped**, so an
///   overriding layer's rule shadows the one it duplicates rather than running
///   before it and then letting it run too.
/// - **The list holds five rules.** The six pointer slots include the null
///   terminator.
#[must_use]
pub fn merge_rules(layers: [&[TransitionRule]; TABLE_LAYERS], state: i16) -> Vec<TransitionRule> {
    let mut merged: Vec<TransitionRule> = Vec::new();
    for layer in layers.iter().rev() {
        for rule in layer.iter() {
            if merged.len() >= MERGED_RULE_CAPACITY {
                return merged;
            }
            if merged
                .iter()
                .any(|kept| kept.condition == rule.condition && kept.selector_a == rule.selector_a)
            {
                continue;
            }
            let _ = state;
            merged.push(*rule);
        }
    }
    merged
}

/// One state's rules, as a table declares them.
///
/// The `state` is `i16` because `-1` is authored: four of the nine shipped
/// profiles declare rules for it, and a reader that treated the field as unsigned
/// would file them under 65,535.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRules {
    pub state: i16,
    pub rules: Vec<TransitionRule>,
}

/// The rules a table declares for one state, or an empty slice.
///
/// A state a table does not mention contributes nothing rather than failing: an
/// actor in a state its profile does not name falls through to the layers below
/// it, which is what the merge is for.
#[must_use]
pub fn rules_for_state(states: &[StateRules], state: i16) -> &[TransitionRule] {
    states
        .iter()
        .find(|entry| entry.state == state)
        .map_or(&[], |entry| entry.rules.as_slice())
}

/// The sentinel destination state that means *no transition*.
pub const NO_STATE: i16 = -1;

/// The three rule-table layers an actor carries.
///
/// **Which layers are filled is recovered and is not what one would guess.** The
/// reset at `0x10008330` clears all three, the spawn path at `0x10007F35` then
/// installs the no-order default — `DEFLT` for every actor type — into **slot 0**,
/// and both order paths install the selected profile into **slot 2**. Nothing in
/// the module ever writes slot 1.
///
/// So an actor always carries `DEFLT` underneath whatever its order gave it, which
/// is the fact that makes the shipped tables usable: `LDESTROY` declares a single
/// rule for a single state, and an actor holding only that would stand still.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuleLayers {
    layers: [Vec<StateRules>; TABLE_LAYERS],
}

/// The slot an actor's spawn-time default profile occupies.
pub const SPAWN_TABLE_SLOT: usize = 0;
/// The slot a mission order's profile occupies.
pub const ORDER_TABLE_SLOT: usize = 2;

impl RuleLayers {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Install a table into a slot, replacing whatever was there.
    ///
    /// Out-of-range slots are ignored rather than panicking, because the recovered
    /// installer takes the slot as a parameter and a caller passing a fourth would
    /// be writing past the object in the original.
    pub fn install(&mut self, slot: usize, table: Vec<StateRules>) {
        if let Some(layer) = self.layers.get_mut(slot) {
            *layer = table;
        }
    }

    /// Clear a slot, which is what installing the `-1` profile does.
    pub fn clear(&mut self, slot: usize) {
        if let Some(layer) = self.layers.get_mut(slot) {
            layer.clear();
        }
    }

    /// The merged rule list for a state, in priority order.
    #[must_use]
    pub fn merged(&self, state: i16) -> Vec<TransitionRule> {
        merge_rules(
            [
                rules_for_state(&self.layers[0], state),
                rules_for_state(&self.layers[1], state),
                rules_for_state(&self.layers[2], state),
            ],
            state,
        )
    }

    /// Whether **any** layer declares a state.
    ///
    /// This is the guard `0x1000AEEA` applies before every state change, and it is
    /// not a formality: a transition to a state no layer declares is silently
    /// refused. An actor carrying only `DEFLT` can therefore never enter `avoid`,
    /// `recon` or `rest`, because `DEFLT` declares none of the three — and a
    /// recon-profile actor can, because `LRECON` declares `recon`.
    ///
    /// It walks the **state directory**, not the merged list, so a state a table
    /// declares with zero rules still admits entry.
    #[must_use]
    pub fn declares(&self, state: i16) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.iter().any(|entry| entry.state == state))
    }
}

/// What a state change does with the saved slot on the way in.
///
/// The recovered entry path takes this as a flag, and its callers genuinely
/// disagree — which is the mechanism behind the whole excursion-and-return shape
/// of the shipped tables:
///
/// | Caller | Flag |
/// | --- | --- |
/// | order assignment (`0x1000AE8F`), resume gate, peer reset | `0` — clear |
/// | reactive acquisition, group engage-on-sighting | `1` — save |
/// | **the transition evaluator** | **not passed at all** |
///
/// So being *sent* to engage saves what you were doing and lets `TargetLost`
/// resume it, while an order discards it.
///
/// [`Keep`](Self::Keep) is what this crate did on the third row until `RULE`
/// version 107, and it was a misreading. The evaluator's call site at
/// `0x100086DC` has three pushes directly above it, which was read as three
/// arguments where the callee reads four. **The fourth is pushed first**, the
/// constant 0 at `0x100086A2`, before the nested call that expands the
/// destination (whose own four arguments `add esp, 0x10` removes, leaving the
/// 0): the callee receives `(actor, state, destination, 0)` in both builds,
/// and on 0 it clears. So the evaluator's entry is [`Clear`](Self::Clear),
/// and `DEFLT`'s patrol rule, the one rule in the nine tables that saves
/// through the save gate, has its save undone by the entry that follows: a
/// patroller comes back through the work assignment, not the slot. See
/// [`crate::state_entry`], which chooses between the two for a flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnEntry {
    Clear,
    Save,
    /// Leave the saved slot exactly as the gates left it.
    Keep,
}

/// Enter a state, reporting whether the change was allowed.
///
/// `resolved_target` is the destination selector **already expanded to a handle**,
/// because expanding it needs the world and this does not. Four recovered steps,
/// in order:
///
/// 1. the `-1` sentinel is refused;
/// 2. a state no layer declares is refused — see [`RuleLayers::declares`];
/// 3. the saved slot is cleared or written, per `on_entry`;
/// 4. the resolved target becomes **both** the persistent and the working target.
///
/// Step 4 is the "state entry copies persistent to current" rule, and it means an
/// entry discards whatever the actor was working on. A caller that wants the old
/// working target kept has to be using [`OnEntry::Save`].
pub fn enter_state(
    actor: &mut RuleActor,
    layers: &RuleLayers,
    state: i16,
    resolved_target: u16,
    on_entry: OnEntry,
) -> bool {
    if state == NO_STATE || !layers.declares(state) {
        return false;
    }
    match on_entry {
        OnEntry::Clear => actor.saved.clear(),
        OnEntry::Save => actor.saved.push(actor.state, actor.targets.working),
        OnEntry::Keep => {}
    }
    actor.targets.persistent = resolved_target;
    actor.targets.working = resolved_target;
    actor.state = state;
    true
}

/// Enter a state, **unless the actor has something saved**, in which case nothing
/// happens at all.
///
/// This is `0x1000AE8F`, the wrapper both order paths go through, and its second
/// arm is a defect being reproduced rather than a behaviour. With something saved
/// it writes the pair at index *count* of the saved array while the resume gate
/// reads index *count − 1*, so the write lands in a slot nothing ever reads. The
/// observable effect is that **an order cannot move an actor that is part-way
/// through a saved excursion** — one that reacted to being attacked, say — until
/// that excursion resumes.
///
/// Returns whether the actor moved.
pub fn enter_state_or_hold(
    actor: &mut RuleActor,
    layers: &RuleLayers,
    state: i16,
    resolved_target: u16,
) -> bool {
    if !actor.saved.is_empty() {
        return false;
    }
    enter_state(actor, layers, state, resolved_target, OnEntry::Clear)
}

/// The `(state, destination selector)` a *follow the group leader* entry becomes.
///
/// A leader told to follow its own group's leader would follow itself, so the
/// entry path rewrites the pair to `idle` with no target. The rewrite happens
/// **before** the selector is expanded, which is why this returns a selector
/// rather than a handle.
#[must_use]
pub fn classic_follow_leader_entry(
    state: i16,
    destination_selector: u16,
    is_group_leader: bool,
) -> (i16, u16) {
    if state == crate::ai::AiState::Follow as i16
        && destination_selector == crate::ai::GROUP_LEADER_SELECTOR
        && is_group_leader
    {
        (crate::ai::AiState::Idle as i16, 0)
    } else {
        (state, destination_selector)
    }
}

/// Run one evaluation pass over an actor's merged rules.
///
/// **The pass ends when a gate takes a destination**, which is not the same as
/// when a condition succeeds. Three things follow, and each was wrong here
/// before the evaluator was read:
///
/// - **A pending event is checked against every rule**, before its condition.
///   The rule's *condition opcode* is compared with the event's code and its
///   substituted selector A with the event's target; on a match the condition
///   is not evaluated at all and the event is consumed. Opcode zero is not a
///   "pending event" condition — see [`Condition::Unimplemented`].
/// - **A matched event stays matched for the rest of the pass.** The recovered
///   flag is set once before the loop and never cleared, so if the matching
///   rule's gate declines the destination, every *later* rule is taken as
///   successful without evaluating its condition. It is a quirk and it is
///   reproduced.
/// - **Resuming and forwarding do not end the pass.** Both decline the
///   destination and the loop moves on, so a later rule can transition an actor
///   that has just resumed. Ending the pass there would strand it.
///
/// The rule that *does* hold is that the merge order is a priority order: the
/// first rule to reach a destination wins and no later one is consulted.
///
/// **Every transition goes through [`enter_state`]**, `layers` being what its
/// declaration guard consults. A rule naming a state no layer declares therefore
/// ends the pass **without moving the actor** — reported as a [`Transition`] with
/// [`Transition::applied`] clear, because the original's evaluator returns
/// "transition taken" either way and its caller skips the state handler on that
/// answer. An actor can lose a tick of steering to a rule that went nowhere.
pub fn evaluate_pass<W: RuleWorld + ?Sized>(
    rules: &[TransitionRule],
    layers: &RuleLayers,
    actor: &mut RuleActor,
    world: &mut W,
) -> Option<Transition> {
    evaluate_pass_with(rules, layers, actor, world, OnEntry::Keep)
}

/// [`evaluate_pass`] with what the pass's own entry does to the saved slot:
/// [`OnEntry::Keep`] as this crate ran before `RULE` version 107 (and as
/// [`evaluate_pass`] runs, for every harness written against it),
/// [`OnEntry::Clear`] as both builds do
/// ([`crate::state_entry::StateEntry::evaluator_entry`]).
pub fn evaluate_pass_with<W: RuleWorld + ?Sized>(
    rules: &[TransitionRule],
    layers: &RuleLayers,
    actor: &mut RuleActor,
    world: &mut W,
    on_entry: OnEntry,
) -> Option<Transition> {
    // Set once, deliberately not per rule. See the note above.
    let mut event_matched = false;
    // A resume moves the actor without taking a destination, so the pass runs
    // on. The original's caller sees "no transition" in that case even though
    // the actor moved; this reports the move, because a kernel whose answer is
    // *what the pass decided* would otherwise hide it.
    let mut resumed_to = None;
    // **The list the pass walks is the actor's current one, re-read at every
    // step.** The evaluator indexes `[actor+0x144]` afresh each time round,
    // and a state change ends by rebuilding that list in place for the new
    // state (`0x1000AF67` → `0x100086F6`). So after a resume the pass carries
    // on down the *resumed* state's rules from the next index, not down the
    // rest of the list it started with. Walking the old list let a wingman
    // that had just resumed `follow` on its kill fall through to `attack`'s
    // last rule, aimed at the restored formation anchor: the player.
    let mut current: std::borrow::Cow<'_, [TransitionRule]> = std::borrow::Cow::Borrowed(rules);
    let mut index = 0;

    while let Some(rule) = current.get(index).copied() {
        let rule = &rule;
        index += 1;
        let selector_a = substitute(rule.selector_a, Position::Condition, actor.targets, 0);

        if let Some((code, target)) = actor.pending_event
            && code == rule.condition.to_legacy()
            && target == selector_a
        {
            event_matched = true;
            actor.pending_event = None;
        }

        // On the event path the condition never runs, so the handle the
        // destination's `0x0025` resolves to is the substituted selector A
        // rather than a condition's answer.
        let handle = if event_matched {
            TargetHandle(selector_a)
        } else {
            let range = range_operand(rule.condition, rule.operand_b);
            let result = match rule.condition {
                Condition::NearestInside => world.nearest_inside(selector_a, range),
                Condition::FarthestOutside => world.farthest_outside(selector_a, range),
                Condition::Arrival => world.arrived(selector_a, range),
                Condition::Passthrough => Some(TargetHandle(selector_a)),
                Condition::Unimplemented | Condition::AlwaysFalse | Condition::Unknown(_) => None,
                Condition::TargetLost => world.target_lost(selector_a),
                Condition::ReactiveNearest => {
                    let found = world.reactive_nearest(selector_a, range);
                    // What the search resolved is the actor's active handle,
                    // and a forwarding gate on this rule sends it. Never
                    // written, it stayed 0, and every sighting a follower
                    // forwarded named nothing.
                    if let Some(resolved) = world.last_resolved() {
                        actor.active_handle = resolved.0;
                    }
                    found
                }
            };
            let Some(handle) = result else { continue };
            handle
        };

        let destination = substitute(
            rule.destination_selector,
            Position::Destination,
            actor.targets,
            handle.0,
        );

        let mut resumed = None;
        match rule.gate {
            Gate::Accept => {}
            Gate::ClearStack => actor.saved.clear(),
            Gate::Save => actor.saved.push(actor.state, actor.targets.working),
            Gate::Resume => {
                // Resuming goes to the saved state instead of this rule's
                // destination. With nothing saved it accepts its own, which is
                // what stops an actor being stuck in a state it can only leave
                // by resuming something that was never saved.
                if let Some((state, target)) = actor.saved.pop() {
                    let applied = enter_state(actor, layers, state, target, OnEntry::Clear);
                    resumed = Some(Transition {
                        state,
                        target,
                        rule: index - 1,
                        applied,
                    });
                    resumed_to = resumed;
                    // A refused entry returns before the rebuild, so only an
                    // applied one changes the list.
                    if applied {
                        current = std::borrow::Cow::Owned(layers.merged(actor.state));
                    }
                }
            }
            Gate::ForwardEvent => {
                world.forward_event(rule.condition.to_legacy(), actor.active_handle);
            }
            // A gate whose meaning is not recovered must not move an actor. The
            // original would call through its table slot; refusing is the
            // conservative reading and the only safe one.
            Gate::Unknown(_) => return None,
        }

        if rule.gate.suppresses_destination(resumed.is_some()) {
            // The pass continues. A resumed actor has already moved, and that
            // is what a later rule would override.
            continue;
        }

        // The caller's choice: `Clear` is both builds' (the fourth argument
        // is the constant 0), `Keep` this crate's before `RULE` 107. See
        // [`OnEntry`].
        let applied = enter_state(actor, layers, rule.destination_state, destination, on_entry);
        return Some(Transition {
            state: rule.destination_state,
            target: destination,
            rule: index - 1,
            applied,
        });
    }
    resumed_to
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(condition: Condition, selector_a: u16, destination_state: i16) -> TransitionRule {
        TransitionRule {
            condition,
            selector_a,
            operand_b: 0,
            gate: Gate::Accept,
            destination_state,
            destination_selector: 0,
        }
    }

    /// A world that answers everything the same way, so a test can isolate one
    /// rule's behaviour from the question it asks.
    #[derive(Default)]
    struct Always {
        handle: Option<u16>,
        forwarded: Vec<(u16, u16)>,
        event_pending: bool,
        /// What a search leaves in the actor's `+0xDC`, when set.
        resolved: Option<u16>,
    }

    impl RuleWorld for Always {
        fn nearest_inside(&mut self, _selector: u16, _range: Range) -> Option<TargetHandle> {
            self.handle.map(TargetHandle)
        }
        fn farthest_outside(&mut self, _selector: u16, _range: Range) -> Option<TargetHandle> {
            self.handle.map(TargetHandle)
        }
        fn arrived(&mut self, _selector: u16, _range: Range) -> Option<TargetHandle> {
            self.handle.map(TargetHandle)
        }
        fn target_lost(&mut self, _selector: u16) -> Option<TargetHandle> {
            self.handle.map(TargetHandle)
        }
        fn reactive_nearest(&mut self, _selector: u16, _range: Range) -> Option<TargetHandle> {
            self.handle.map(TargetHandle)
        }
        fn last_resolved(&self) -> Option<TargetHandle> {
            self.resolved.map(TargetHandle)
        }
        fn forward_event(&mut self, code: u16, target: u16) -> bool {
            if self.event_pending {
                return false;
            }
            self.forwarded.push((code, target));
            self.event_pending = true;
            true
        }
    }

    /// Layers that declare every state these tests transition to, so the entry
    /// guard admits them.
    ///
    /// A real actor's layers declare only its own profiles' states, and that the
    /// guard refuses the rest is covered on its own by
    /// [`a_state_no_layer_declares_cannot_be_entered`]. Threading it through every
    /// pass test would otherwise turn each of them into a test of the guard.
    fn everything() -> RuleLayers {
        let mut layers = RuleLayers::new();
        layers.install(
            SPAWN_TABLE_SLOT,
            (0..=99)
                .map(|state| StateRules {
                    state,
                    rules: Vec::new(),
                })
                .collect(),
        );
        layers
    }

    fn actor() -> RuleActor {
        RuleActor {
            state: 7,
            targets: Targets {
                working: 0x0201,
                persistent: 0x0102,
            },
            saved: SavedStates::new(),
            pending_event: None,
            active_handle: 0x0301,
        }
    }

    /// A later layer has first priority, which is what lets a mission order
    /// override a profile default rather than queue behind it.
    #[test]
    fn a_later_table_layer_is_merged_first() {
        let base = [rule(Condition::NearestInside, 0x4201, 3)];
        let middle = [rule(Condition::Arrival, 0x2100, 8)];
        let top = [rule(Condition::TargetLost, 0x2201, 4)];
        let merged = merge_rules([&base, &middle, &top], 0);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].destination_state, 4, "slot 2 first");
        assert_eq!(merged[1].destination_state, 8, "then slot 1");
        assert_eq!(merged[2].destination_state, 3, "then slot 0");
    }

    /// A duplicate `(condition, selector_a)` is skipped, so an overriding
    /// layer's rule shadows the one it duplicates. Keeping both would run the
    /// override and then let the original run too.
    #[test]
    fn a_duplicated_condition_and_selector_is_shadowed_not_queued() {
        let base = [
            rule(Condition::NearestInside, 0x4201, 3),
            rule(Condition::Arrival, 0x2100, 9),
        ];
        let top = [rule(Condition::NearestInside, 0x4201, 5)];
        let merged = merge_rules([&base, &[], &top], 0);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].destination_state, 5, "the override survives");
        assert_eq!(merged[1].destination_state, 9, "the non-duplicate survives");
        assert!(
            !merged.iter().any(|r| r.destination_state == 3),
            "the shadowed rule must not also be present"
        );
    }

    /// The same condition with a **different** selector is not a duplicate.
    #[test]
    fn the_same_condition_on_a_different_selector_is_kept() {
        let base = [rule(Condition::NearestInside, 0x4201, 3)];
        let top = [rule(Condition::NearestInside, 0x2201, 5)];
        let merged = merge_rules([&base, &[], &top], 0);
        assert_eq!(merged.len(), 2);
    }

    /// Six pointer slots **including the null terminator** means five rules. An
    /// off-by-one here drops the lowest-priority rule of an actor that has
    /// exactly five, which no ordinary test would happen to cover.
    #[test]
    fn the_merged_list_holds_five_rules_because_the_sixth_slot_is_the_terminator() {
        assert_eq!(MERGED_RULE_CAPACITY, MERGED_RULE_SLOTS - 1);
        let many: Vec<TransitionRule> = (0..10)
            .map(|i| rule(Condition::NearestInside, 0x1000 + i, i as i16))
            .collect();
        let merged = merge_rules([&many, &[], &[]], 0);
        assert_eq!(merged.len(), 5);
        // The first five by priority, not the last.
        assert_eq!(merged[0].selector_a, 0x1000);
        assert_eq!(merged[4].selector_a, 0x1004);
    }

    /// Two of the three special selectors mean the same thing in both
    /// positions and one does not. `0x0025` is zero while the condition runs
    /// and the condition's own result afterwards — which is what lets a rule
    /// acquire a handle and then enter a state aimed at it.
    #[test]
    fn the_condition_result_selector_means_different_things_in_each_position() {
        let targets = Targets {
            working: 0x0201,
            persistent: 0x0102,
        };
        for position in [Position::Condition, Position::Destination] {
            assert_eq!(
                substitute(selector::WORKING_TARGET, position, targets, 0x0999),
                0x0201
            );
            assert_eq!(
                substitute(selector::PERSISTENT_TARGET, position, targets, 0x0999),
                0x0102
            );
            assert_eq!(substitute(0x4201, position, targets, 0x0999), 0x4201);
        }
        assert_eq!(
            substitute(
                selector::CONDITION_RESULT,
                Position::Condition,
                targets,
                0x0999
            ),
            0,
            "a rule must not read its own answer before it has one"
        );
        assert_eq!(
            substitute(
                selector::CONDITION_RESULT,
                Position::Destination,
                targets,
                0x0999
            ),
            0x0999
        );
    }

    /// The range sentinels are negative and ordinary values are not, so a
    /// reader treating the field as a plain distance asks for minus four
    /// hundred world units.
    #[test]
    fn the_range_sentinels_are_kept_apart_from_world_distances() {
        use Condition::{FarthestOutside, ReactiveNearest};
        assert_eq!(range_operand(FarthestOutside, -4), Range::ActorFar);
        assert_eq!(range_operand(FarthestOutside, -2), Range::Configured(-2));
        assert_eq!(range_operand(ReactiveNearest, -1), Range::Configured(-1));
        assert_eq!(range_operand(FarthestOutside, 0), Range::FamilyPreferred);
        assert_eq!(range_operand(FarthestOutside, 7), Range::World(700.0));
        // The two configured sentinels stay distinct; nothing says they agree.
        assert_ne!(
            range_operand(ReactiveNearest, -1),
            range_operand(ReactiveNearest, -2)
        );
    }

    /// The published sentinel table is a **union across conditions**, not a
    /// rule any one of them follows. Each reads its own subset and lets the
    /// rest fall through to ordinary arithmetic — which for a negative operand
    /// is a limit no distance satisfies.
    #[test]
    fn each_condition_recognises_its_own_subset_of_the_sentinels() {
        use Condition::{Arrival, FarthestOutside, NearestInside, ReactiveNearest};

        // `-4` is the far range only where it is read as one.
        assert_eq!(range_operand(FarthestOutside, -4), Range::ActorFar);
        assert_eq!(range_operand(NearestInside, -4), Range::World(-400.0));
        assert_eq!(range_operand(ReactiveNearest, -4), Range::Hundreds(-4));

        // `-3` means opposite things in the two searches that read it.
        assert_eq!(range_operand(NearestInside, -3), Range::Unbounded);
        assert_eq!(range_operand(FarthestOutside, -3), Range::Zero);

        // `-1` is configured only for the reactive search.
        assert_eq!(range_operand(ReactiveNearest, -1), Range::Configured(-1));
        assert_eq!(range_operand(FarthestOutside, -1), Range::World(-100.0));

        // The reactive search takes its operand unscaled; the others scale.
        assert_eq!(range_operand(ReactiveNearest, 7), Range::Hundreds(7));
        assert_eq!(range_operand(NearestInside, 7), Range::World(700.0));

        // Arrival substitutes the family radius for zero, then searches as
        // nearest-inside does.
        assert_eq!(range_operand(Arrival, 0), Range::FamilyPreferred);
        assert_eq!(range_operand(Arrival, 7), Range::World(700.0));

        // The conditions that do not read an operand say so.
        assert_eq!(range_operand(Condition::Passthrough, -4), Range::Unused);
        assert_eq!(range_operand(Condition::TargetLost, 7), Range::Unused);
    }

    /// The first successful rule ends the pass, which is what makes the merge
    /// order a priority order rather than a concatenation.
    #[test]
    fn the_first_successful_rule_ends_the_pass() {
        let rules = [
            rule(Condition::AlwaysFalse, 0x4201, 1),
            rule(Condition::Passthrough, 0x2201, 3),
            rule(Condition::Passthrough, 0x2100, 9),
        ];
        let mut a = actor();
        let transition = evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("the passthrough rule should succeed");
        assert_eq!(transition.state, 3);
        assert_eq!(transition.rule, 1, "the always-false rule was skipped");
        assert_eq!(a.state, 3);
    }

    /// Opcode 5 is a real authored value, not a hole: the inert `state = -1`
    /// profile records use it, so it must fail rather than be unknown.
    #[test]
    fn the_always_false_condition_never_succeeds() {
        let rules = [TransitionRule {
            destination_state: -1,
            ..rule(Condition::AlwaysFalse, 0x4201, -1)
        }];
        let mut a = actor();
        assert_eq!(
            evaluate_pass(&rules, &everything(), &mut a, &mut Always::default()),
            None
        );
        assert_eq!(a.state, 7, "the actor must not move");
    }

    /// Save then resume returns the actor to where it was, and resume
    /// **suppresses its own rule's destination** — going to the saved state
    /// instead of the authored one.
    #[test]
    fn saving_and_resuming_returns_the_actor_to_where_it_was() {
        let mut a = actor();
        let save = [TransitionRule {
            gate: Gate::Save,
            destination_selector: selector::CONDITION_RESULT,
            ..rule(Condition::Passthrough, 0x2100, 3)
        }];
        let mut world = Always {
            handle: Some(0x0405),
            ..Always::default()
        };
        evaluate_pass(&save, &everything(), &mut a, &mut world).expect("should transition");
        assert_eq!(a.state, 3);
        assert!(!a.saved.is_empty());

        let resume = [TransitionRule {
            gate: Gate::Resume,
            ..rule(Condition::Passthrough, 0x2100, 99)
        }];
        let transition =
            evaluate_pass(&resume, &everything(), &mut a, &mut world).expect("should resume");
        assert_eq!(transition.state, 7, "back to the saved state, not 99");
        assert_eq!(a.state, 7);
        assert_eq!(a.targets.working, 0x0201, "and the saved target");
        assert!(a.saved.is_empty());
    }

    /// **Both builds' entry clears the saved slot** (`RULE` 107,
    /// [`crate::state_entry`]): the evaluator passes the entry a fourth
    /// argument of 0. An excursion saved before a rule's own entry, by the
    /// reactive acquisition or by the save gate itself, is gone once that
    /// entry is taken, so a later "target lost: resume" takes its own
    /// destination and an order is not refused. **The control**: under
    /// [`OnEntry::Keep`], this crate's entry before, the same pass leaves it,
    /// which is what held `myb1scn1`'s escort after its first fight. And an
    /// entry that is refused clears nothing under either.
    #[test]
    fn the_evaluators_entry_clears_the_saved_slot_as_both_builds_do() {
        // Attacked while attacking: (attack, the first enemy) saved, the
        // actor in `target` on the second. The rule that takes it on.
        let onward = [rule(Condition::Passthrough, 0x2100, 3)];
        let excursion = || {
            let mut a = actor();
            a.saved.push(3, 0x0202);
            a
        };
        let mut cleared = excursion();
        evaluate_pass_with(
            &onward,
            &everything(),
            &mut cleared,
            &mut Always::default(),
            OnEntry::Clear,
        )
        .expect("should transition");
        assert_eq!(cleared.state, 3);
        assert!(cleared.saved.is_empty(), "both builds' entry clears");
        assert!(
            enter_state_or_hold(&mut cleared, &everything(), 8, 0x0107),
            "so the next order moves it"
        );

        let mut kept = excursion();
        evaluate_pass_with(
            &onward,
            &everything(),
            &mut kept,
            &mut Always::default(),
            OnEntry::Keep,
        )
        .expect("should transition");
        assert_eq!(kept.saved.peek(), Some((3, 0x0202)), "the control");
        assert!(!enter_state_or_hold(&mut kept, &everything(), 8, 0x0107));
        let mut plain = excursion();
        evaluate_pass(&onward, &everything(), &mut plain, &mut Always::default());
        assert_eq!(plain.saved.peek(), Some((3, 0x0202)), "evaluate_pass keeps");

        // The save gate's own save does not outlive the entry either.
        let save = [TransitionRule {
            gate: Gate::Save,
            ..rule(Condition::Passthrough, 0x2100, 3)
        }];
        let mut saved = actor();
        evaluate_pass_with(
            &save,
            &everything(),
            &mut saved,
            &mut Always::default(),
            OnEntry::Clear,
        );
        assert!(saved.saved.is_empty());

        // An entry refused (a state no layer declares) returns before the
        // slot is touched.
        let mut layers = RuleLayers::new();
        layers.install(SPAWN_TABLE_SLOT, vec![state_rules(5, Vec::new())]);
        let mut refused = excursion();
        let taken = evaluate_pass_with(
            &onward,
            &layers,
            &mut refused,
            &mut Always::default(),
            OnEntry::Clear,
        )
        .expect("the pass ends");
        assert!(!taken.applied);
        assert_eq!(refused.saved.peek(), Some((3, 0x0202)));
    }

    /// With nothing saved, resume accepts its own destination. Otherwise an
    /// actor is stuck in a state it can only leave by resuming something that
    /// was never saved.
    #[test]
    fn resuming_with_nothing_saved_accepts_the_rules_own_destination() {
        let mut a = actor();
        let rules = [TransitionRule {
            gate: Gate::Resume,
            ..rule(Condition::Passthrough, 0x2100, 4)
        }];
        assert!(a.saved.is_empty());
        let transition = evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("an empty stack accepts the destination");
        assert_eq!(transition.state, 4);
        assert_eq!(a.state, 4);
    }

    /// The saved slot is **one entry deep**: the recovered gate appends only
    /// while the count is zero and otherwise overwrites without growing. A
    /// growable stack would return an actor to a state the original had already
    /// forgotten.
    #[test]
    fn saving_twice_forgets_the_first() {
        let mut a = actor();
        a.saved.push(2, 0x0301);
        a.saved.push(5, 0x0302);
        assert_eq!(a.saved.pop(), Some((5, 0x0302)));
        assert!(a.saved.is_empty(), "there was never a second entry");
        assert_eq!(SAVED_STATE_DEPTH, 1);
    }

    /// Resuming does **not** end the pass. The gate performs its own transition
    /// and declines the destination, and the loop moves on — down the
    /// **resumed state's** rules, which the state change has just rebuilt, from
    /// the next index. So a later rule of the new state can override an actor
    /// that has just resumed.
    #[test]
    fn a_later_rule_of_the_resumed_state_overrides_a_resumed_actor() {
        let mut layers = everything();
        layers.install(
            1,
            vec![state_rules(
                3,
                vec![
                    rule(Condition::AlwaysFalse, 0x2100, 98),
                    rule(Condition::Passthrough, 0x4201, 6),
                ],
            )],
        );
        let mut a = actor();
        a.saved.push(3, 0x0401);
        let rules = [TransitionRule {
            gate: Gate::Resume,
            ..rule(Condition::Passthrough, 0x2100, 99)
        }];
        let transition = evaluate_pass(&rules, &layers, &mut a, &mut Always::default())
            .expect("the resumed state's later rule transitions");
        assert_eq!(transition.state, 6);
        assert_eq!(transition.rule, 1, "index 1 of the rebuilt list");
        assert_eq!(a.state, 6, "not the resumed 3, and not the suppressed 99");
    }

    /// **And the rest of the list the pass started with does not run.** The
    /// shipped `attack` state is *target lost → resume*, then *working target
    /// farther than 350 → target it*. A wingman resuming `follow` on its kill
    /// gets the formation anchor, the player, back as its working target;
    /// walking on down `attack`'s list sent it after the player (owner
    /// flight, 2026-09-23). `follow`'s own list has one rule, so the original's
    /// pass ends there.
    #[test]
    fn a_resumed_actor_does_not_run_the_old_states_later_rules() {
        let mut layers = everything();
        layers.install(
            1,
            vec![state_rules(
                5,
                vec![TransitionRule {
                    gate: Gate::ForwardEvent,
                    ..rule(Condition::ReactiveNearest, 0x4201, 5)
                }],
            )],
        );
        let mut a = actor();
        a.state = 3;
        a.saved.push(5, 0x0200);
        let attack = [
            TransitionRule {
                gate: Gate::Resume,
                ..rule(Condition::TargetLost, selector::WORKING_TARGET, 5)
            },
            TransitionRule {
                destination_selector: selector::CONDITION_RESULT,
                ..rule(Condition::FarthestOutside, selector::WORKING_TARGET, 2)
            },
        ];
        let mut world = Always {
            handle: Some(0x0201),
            ..Always::default()
        };
        let transition =
            evaluate_pass(&attack, &layers, &mut a, &mut world).expect("the resume is reported");
        assert_eq!(transition.state, 5);
        assert_eq!(a.state, 5, "back in formation");
        assert_eq!(a.targets.working, 0x0200, "on the formation anchor");
    }

    /// With nothing after it, a resume is still reported — the actor moved even
    /// though no destination was taken.
    #[test]
    fn a_resume_with_nothing_after_it_is_still_reported() {
        let mut a = actor();
        a.saved.push(3, 0x0401);
        let rules = [TransitionRule {
            gate: Gate::Resume,
            ..rule(Condition::Passthrough, 0x2100, 99)
        }];
        let transition = evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("the resume is reported");
        assert_eq!(transition.state, 3);
        assert_eq!(a.state, 3);
    }

    #[test]
    fn clearing_the_stack_discards_what_was_saved() {
        let mut a = actor();
        a.saved.push(2, 0x0301);
        a.saved.push(5, 0x0302);
        let rules = [TransitionRule {
            gate: Gate::ClearStack,
            ..rule(Condition::Passthrough, 0x2100, 6)
        }];
        evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("should transition");
        assert!(a.saved.is_empty());
        assert_eq!(a.state, 6, "and it still accepts its destination");
    }

    /// Forwarding an event is **not a transition** and does **not** end the
    /// pass: the forwarding actor stays put and the next rule still runs.
    ///
    /// The event carries the sending rule's own condition opcode and the
    /// sender's active handle. Neither is the destination selector — the gate
    /// does not read one, which is why a rule can forward and still name a
    /// destination it will never take.
    #[test]
    fn forwarding_an_event_moves_nobody_and_lets_the_pass_run_on() {
        let mut a = actor();
        let rules = [
            TransitionRule {
                gate: Gate::ForwardEvent,
                destination_selector: 0x2201,
                ..rule(Condition::TargetLost, 0x2100, 3)
            },
            rule(Condition::Passthrough, 0x4201, 9),
        ];
        let mut world = Always {
            handle: Some(0x0405),
            ..Always::default()
        };
        let transition =
            evaluate_pass(&rules, &everything(), &mut a, &mut world).expect("the next rule runs");
        assert_eq!(transition.state, 9);
        assert_eq!(transition.rule, 1);
        assert_eq!(
            world.forwarded,
            vec![(Condition::TargetLost.to_legacy(), 0x0301)],
            "the sending rule's opcode and the sender's active handle"
        );
    }

    /// **A sighting forwards the enemy sighted.** Every shipped gate-4 rule
    /// is a reactive-nearest one, and the search leaves what it resolved in
    /// the actor's active handle before the gate reads it. A follower fresh
    /// from its spawn holds 0 there; forwarding that sent the leader after
    /// nothing, and the wingman it dispatched found its target lost on the
    /// next pass and reported a kill every tick (owner flight, 2026-09-23).
    #[test]
    fn a_reactive_sighting_forwards_the_handle_it_resolved() {
        let mut a = RuleActor::spawned();
        a.state = 5;
        let rules = [TransitionRule {
            gate: Gate::ForwardEvent,
            ..rule(Condition::ReactiveNearest, 0x4201, 5)
        }];
        let mut world = Always {
            handle: Some(0x0203),
            resolved: Some(0x0203),
            ..Always::default()
        };
        evaluate_pass(&rules, &everything(), &mut a, &mut world);
        assert_eq!(
            world.forwarded,
            vec![(Condition::ReactiveNearest.to_legacy(), 0x0203)]
        );
        assert_eq!(a.active_handle, 0x0203, "and it stays in the field");
    }

    /// A search that resolved nothing leaves the field as it was.
    #[test]
    fn a_search_that_resolved_nothing_keeps_the_active_handle() {
        let mut a = actor();
        let rules = [rule(Condition::ReactiveNearest, 0x4201, 5)];
        evaluate_pass(&rules, &everything(), &mut a, &mut Always::default());
        assert_eq!(a.active_handle, 0x0301);
    }

    /// A forwarded event is matched against a rule's **condition opcode** and
    /// its substituted selector A. On a match the condition never runs, and
    /// consuming the event clears it.
    ///
    /// The event target is compared **after** substitution, so a rule naming
    /// the working target matches an event aimed at whatever that currently is.
    ///
    /// An event that matches nothing leaves every rule to its condition, and
    /// stays pending.
    ///
    /// One rule, whose condition is always false, and a pending event carrying
    /// that condition's opcode; a row is (its name, the event's target, the
    /// rule's selector A, the state the pass moves to or `None` for no
    /// transition, the event left pending after it where the row says, the
    /// actor's working target where the row says).
    #[test]
    fn a_pending_event_fires_the_rule_it_matches_and_no_other() {
        for (row, event_target, selector_a, state, pending_after, working) in [
            (
                "a_pending_event_fires_a_rule_whose_condition_would_have_failed",
                0x2100,
                0x2100,
                Some(5),
                Some(None),
                None,
            ),
            (
                "the_event_target_is_compared_after_substitution",
                0x0201,
                selector::WORKING_TARGET,
                Some(5),
                None,
                Some(0x0201),
            ),
            (
                "a_pending_event_that_matches_nothing_leaves_every_rule_to_its_condition",
                0x9999,
                0x2100,
                None,
                Some(Some((5, 0x9999))),
                None,
            ),
        ] {
            let mut a = actor();
            a.pending_event = Some((Condition::AlwaysFalse.to_legacy(), event_target));
            let rules = [rule(Condition::AlwaysFalse, selector_a, 5)];
            if let Some(working) = working {
                assert_eq!(a.targets.working, working, "{row}: the working target");
            }
            let transition = evaluate_pass(&rules, &everything(), &mut a, &mut Always::default());
            assert_eq!(
                transition.map(|transition| transition.state),
                state,
                "{row}: the state the pass moved to"
            );
            if let Some(pending_after) = pending_after {
                assert_eq!(a.pending_event, pending_after, "{row}: the event left");
            }
        }
    }

    /// The recovered match flag is set once before the loop and never cleared.
    /// So when the matching rule's gate declines the destination, every later
    /// rule is taken as successful without its condition being evaluated. It is
    /// a quirk, and reproducing it is the point.
    #[test]
    fn a_matched_event_carries_past_the_rule_that_consumed_it() {
        let mut a = actor();
        a.pending_event = Some((Condition::TargetLost.to_legacy(), 0x2100));
        let rules = [
            TransitionRule {
                gate: Gate::ForwardEvent,
                ..rule(Condition::TargetLost, 0x2100, 3)
            },
            // This condition can never succeed on its own.
            rule(Condition::AlwaysFalse, 0x4201, 9),
        ];
        let transition = evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("the always-false rule is taken anyway");
        assert_eq!(transition.state, 9);
        assert_eq!(transition.rule, 1);
    }

    /// An event is written only when none is already pending, so a second
    /// forward in the same tick is dropped rather than overwriting the first.
    #[test]
    fn a_second_forwarded_event_does_not_overwrite_a_pending_one() {
        let mut world = Always {
            event_pending: true,
            ..Always::default()
        };
        let mut a = actor();
        let rules = [TransitionRule {
            gate: Gate::ForwardEvent,
            ..rule(Condition::Passthrough, 0x2100, 3)
        }];
        evaluate_pass(&rules, &everything(), &mut a, &mut world);
        assert!(world.forwarded.is_empty());
    }

    /// An unknown gate must not be treated as accepting. A gate whose meaning
    /// is not recovered sending an actor to a destination is worse than an
    /// actor that does not move.
    #[test]
    fn an_unknown_gate_moves_nobody() {
        let mut a = actor();
        let rules = [TransitionRule {
            gate: Gate::Unknown(9),
            ..rule(Condition::Passthrough, 0x2100, 3)
        }];
        assert_eq!(
            evaluate_pass(&rules, &everything(), &mut a, &mut Always::default()),
            None
        );
        assert_eq!(a.state, 7);
        assert!(!Gate::Unknown(9).suppresses_destination(false));
    }

    fn state_rules(state: i16, rules: Vec<TransitionRule>) -> StateRules {
        StateRules { state, rules }
    }

    /// A rule naming a state no layer declares **ends the pass and moves nobody**.
    /// Both halves matter: the caller skips the state handler on a decided
    /// transition, so the actor loses a tick of steering to a rule that went
    /// nowhere, and a later rule that *could* have fired never runs.
    #[test]
    fn a_refused_destination_still_ends_the_pass() {
        let mut layers = RuleLayers::new();
        layers.install(SPAWN_TABLE_SLOT, vec![state_rules(9, Vec::new())]);
        let rules = [
            rule(Condition::Passthrough, 0x2100, 6),
            rule(Condition::Passthrough, 0x4201, 9),
        ];
        let mut a = actor();
        let transition = evaluate_pass(&rules, &layers, &mut a, &mut Always::default())
            .expect("the pass still decided a transition");
        assert_eq!(transition.state, 6);
        assert_eq!(transition.rule, 0);
        assert!(!transition.applied, "but the guard refused it");
        assert_eq!(a.state, 7, "so the actor is where it started");
    }

    /// The save gate's entry has to survive the transition that follows it, or the
    /// gate could never accomplish anything — which is the argument for `Keep` on
    /// the evaluator's path. `DEFLT` patrols by saving and `attack` resumes to it.
    #[test]
    fn a_transition_does_not_disturb_what_a_gate_just_saved() {
        let mut a = actor();
        let rules = [TransitionRule {
            gate: Gate::Save,
            ..rule(Condition::Passthrough, 0x2100, 2)
        }];
        evaluate_pass(&rules, &everything(), &mut a, &mut Always::default())
            .expect("should transition");
        assert_eq!(a.state, 2);
        assert_eq!(
            a.saved.pop(),
            Some((7, 0x0201)),
            "the excursion the gate recorded must still be there"
        );
    }

    /// The spawn default sits in slot 0 and an order's profile in slot 2, so the
    /// order wins and the default is still there underneath. Slot 1 is never
    /// written by anything, and the merge has to cope with an empty middle.
    #[test]
    fn an_order_profile_overrides_the_spawn_default_without_replacing_it() {
        let mut layers = RuleLayers::new();
        layers.install(
            SPAWN_TABLE_SLOT,
            vec![
                state_rules(2, vec![rule(Condition::Arrival, 0x0040, 3)]),
                state_rules(7, vec![rule(Condition::ReactiveNearest, 0x4201, 2)]),
            ],
        );
        layers.install(
            ORDER_TABLE_SLOT,
            vec![state_rules(2, vec![rule(Condition::Arrival, 0x0040, 9)])],
        );

        let merged = layers.merged(2);
        assert_eq!(
            merged.len(),
            1,
            "the duplicate pair is shadowed, not queued"
        );
        assert_eq!(merged[0].destination_state, 9, "the order's rule wins");

        // The state the order does not mention still reaches the default's rule.
        let merged = layers.merged(7);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].destination_state, 2);
    }

    /// A transition to a state no layer declares is **refused**. An actor carrying
    /// only `DEFLT`'s nine states can never enter `avoid`, `recon` or `rest`, and
    /// that is a property of the tables rather than of the evaluator.
    #[test]
    fn a_state_no_layer_declares_cannot_be_entered() {
        let mut layers = RuleLayers::new();
        layers.install(
            SPAWN_TABLE_SLOT,
            vec![state_rules(2, vec![rule(Condition::Arrival, 0x0040, 3)])],
        );
        assert!(layers.declares(2));
        assert!(!layers.declares(6), "nothing declares recon");

        let mut a = actor();
        assert!(!enter_state(&mut a, &layers, 6, 0x0301, OnEntry::Clear));
        assert_eq!(a.state, 7, "the actor must not have moved");
        assert!(enter_state(&mut a, &layers, 2, 0x0301, OnEntry::Clear));
        assert_eq!(a.state, 2);
    }

    /// A state declared with **no rules** still admits entry, because the guard
    /// walks the state directory rather than the merged list.
    #[test]
    fn a_state_declared_with_no_rules_still_admits_entry() {
        let mut layers = RuleLayers::new();
        layers.install(SPAWN_TABLE_SLOT, vec![state_rules(8, Vec::new())]);
        assert!(layers.declares(8));
        assert!(layers.merged(8).is_empty());
        let mut a = actor();
        assert!(enter_state(&mut a, &layers, 8, 0x0301, OnEntry::Clear));
        assert_eq!(a.state, 8);
    }

    /// Entry copies the resolved target into **both** target fields, and the two
    /// entry modes differ only in what they do with the saved slot.
    #[test]
    fn entry_copies_the_target_into_both_fields_and_the_mode_decides_the_slot() {
        let mut layers = RuleLayers::new();
        layers.install(SPAWN_TABLE_SLOT, vec![state_rules(2, Vec::new())]);

        let mut clearing = actor();
        clearing.saved.push(3, 0x0402);
        assert!(enter_state(
            &mut clearing,
            &layers,
            2,
            0x0301,
            OnEntry::Clear
        ));
        assert_eq!(clearing.targets.working, 0x0301);
        assert_eq!(clearing.targets.persistent, 0x0301);
        assert!(clearing.saved.is_empty(), "clearing discards the excursion");

        let mut saving = actor();
        assert!(enter_state(&mut saving, &layers, 2, 0x0301, OnEntry::Save));
        assert_eq!(
            saving.saved.pop(),
            Some((7, 0x0201)),
            "saving keeps where the actor was, which is what a resume returns to"
        );
    }

    /// An order cannot move an actor that has something saved. The recovered
    /// wrapper writes the pair into a slot the one-deep resume never reads, so the
    /// order is simply lost — reproduced as *nothing happens*.
    #[test]
    fn an_order_cannot_move_an_actor_part_way_through_an_excursion() {
        let mut layers = RuleLayers::new();
        layers.install(SPAWN_TABLE_SLOT, vec![state_rules(5, Vec::new())]);
        let mut a = actor();
        assert!(enter_state_or_hold(&mut a, &layers, 5, 0x0301));
        assert_eq!(a.state, 5);

        a.saved.push(2, 0x0402);
        assert!(!enter_state_or_hold(&mut a, &layers, 5, 0x0999));
        assert_eq!(a.state, 5, "the order was dropped");
        assert_eq!(
            a.saved.pop(),
            Some((2, 0x0402)),
            "and it did not disturb what was saved"
        );
    }

    /// A group leader told to follow its group's leader is sent to `idle` instead,
    /// and the rewrite happens before the selector is expanded.
    #[test]
    fn a_leader_told_to_follow_itself_goes_idle() {
        let follow = crate::ai::AiState::Follow as i16;
        let leader = crate::ai::GROUP_LEADER_SELECTOR;
        assert_eq!(
            classic_follow_leader_entry(follow, leader, true),
            (crate::ai::AiState::Idle as i16, 0)
        );
        assert_eq!(
            classic_follow_leader_entry(follow, leader, false),
            (follow, leader),
            "a follower really does follow the leader"
        );
        assert_eq!(
            classic_follow_leader_entry(follow, 0x0201, true),
            (follow, 0x0201),
            "only the group-leader selector is rewritten"
        );
        assert_eq!(
            classic_follow_leader_entry(crate::ai::AiState::Target as i16, leader, true),
            (crate::ai::AiState::Target as i16, leader),
            "and only on the follow state"
        );
    }

    /// A spawned actor is in the thirteenth state with nothing saved and no
    /// targets, which is what makes the first record change the thing that starts
    /// its AI.
    #[test]
    fn a_spawned_actor_starts_unassigned() {
        let a = RuleActor::spawned();
        assert_eq!(a.state, crate::ai::UNASSIGNED_STATE);
        assert_eq!(a.targets, Targets::default());
        assert!(a.saved.is_empty());
        assert_eq!(a.pending_event, None);
        // And no shipped profile declares it, so nothing can transition *into* it.
        assert!(!RuleLayers::new().declares(crate::ai::UNASSIGNED_STATE));
    }

    #[test]
    fn the_opcode_tables_round_trip_their_recovered_values() {
        for (value, condition) in [
            (0u16, Condition::Unimplemented),
            (1, Condition::NearestInside),
            (2, Condition::FarthestOutside),
            (3, Condition::Arrival),
            (4, Condition::Passthrough),
            (5, Condition::AlwaysFalse),
            (6, Condition::TargetLost),
            (7, Condition::ReactiveNearest),
        ] {
            assert_eq!(Condition::from_legacy(value), condition);
        }
        assert_eq!(Condition::from_legacy(8), Condition::Unknown(8));
        for (value, gate) in [
            (0u8, Gate::Accept),
            (1, Gate::ClearStack),
            (2, Gate::Save),
            (3, Gate::Resume),
            (4, Gate::ForwardEvent),
        ] {
            assert_eq!(Gate::from_legacy(value), gate);
        }
        assert_eq!(Gate::from_legacy(5), Gate::Unknown(5));
    }
}
