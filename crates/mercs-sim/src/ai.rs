pub const AI_FULL_THROTTLE: f32 = 0.015_625;
pub const AI_APPROACH_THROTTLE: f32 = 0.012_5;
pub const AI_MINIMUM_THROTTLE: f32 = 0.001_562_5;
pub const AI_MAXIMUM_YAW: f32 = 819.2;
pub const AI_LINEAR_YAW_WINDOW_DEGREES: f32 = 45.0;
pub const AI_HEAT_SLOWDOWN_THRESHOLD: f32 = 65.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum AiState {
    Idle = 0,
    Avoid = 1,
    Target = 2,
    Attack = 3,
    Flee = 4,
    Follow = 5,
    Recon = 6,
    Patrol = 7,
    GoDirect = 8,
    Rest = 9,
    Shutdown = 10,
    Dead = 11,
    /// The state an AI actor **spawns in**, and the only one with no handler.
    ///
    /// It is absent from the diagnostic-name table the other twelve come from,
    /// which is why it was missed: it is established instead by the AI reset at
    /// `0x10008330` storing `0xc` for actor type 2, by the state-handler table at
    /// `0x1008B580` holding a **null** at index 12, and by the dispatcher at
    /// `0x10008407` guarding its whole body on `state != 12`.
    ///
    /// Nothing runs for an actor in it — not the rule pass, not the leader's work
    /// assignment, not steering. Only the live-record change path moves an actor
    /// out, which is what makes a mission's first record the thing that starts its
    /// AI. See [`UNASSIGNED_STATE`].
    Unassigned = 12,
}

/// The state an AI actor spawns in, before any order has reached it.
///
/// Named as a constant as well as an [`AiState`] because the dispatcher compares
/// against the raw value and a caller wiring the update needs the same test.
pub const UNASSIGNED_STATE: i16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum AiRuleProfile {
    Default = 1,
    FollowerDefend = 2,
    FollowerDestroy = 3,
    FollowerLeave = 4,
    FollowerRecon = 5,
    LeaderDefend = 6,
    LeaderDestroy = 7,
    LeaderLeave = 8,
    LeaderRecon = 9,
}

/// The profile installed into rule-table slot 0 when an actor **spawns**.
///
/// The selector at `0x1000BD9F` is indexed by *first set bit plus one*, and the
/// spawn path at `0x10007F35` calls it with index zero — the row no order bit can
/// reach. Every one of the six per-type matrices holds `DEFLT` in both columns of
/// that row, so this is not a per-type answer.
///
/// **This is the fact that makes the shipped tables make sense.** The nine
/// resources are wildly uneven — `DEFLT` declares nine states and fourteen rules
/// while `LDESTROY` declares one of each — and an actor carrying only its order's
/// profile would have almost no behaviour. It carries `DEFLT` underneath from the
/// moment it exists, and an order layers on top of it.
pub const SPAWN_RULE_PROFILE: AiRuleProfile = AiRuleProfile::Default;

/// Reproduces the legacy order-mask to `AIT` profile lookup.
///
/// The first set bit wins. `is_group_leader` selects the `L` profile column;
/// otherwise the `F` profile column is used. Bit 14 maps to the legacy zero
/// entry and higher bits fall outside the recovered table.
///
/// The table itself is indexed by *bit + 1*; row zero is the no-order default
/// this function cannot return and [`SPAWN_RULE_PROFILE`] names. All six
/// per-actor-type matrices are byte-identical, so the type is not a parameter.
pub fn classic_ai_rule_profile(order_mask: u32, is_group_leader: bool) -> Option<AiRuleProfile> {
    let bit = order_mask.trailing_zeros();
    if order_mask == 0 || bit >= 14 {
        return None;
    }
    let profile = match bit {
        0 | 1 => {
            if is_group_leader {
                AiRuleProfile::LeaderDestroy
            } else {
                AiRuleProfile::FollowerDestroy
            }
        }
        2 => {
            if is_group_leader {
                AiRuleProfile::LeaderDefend
            } else {
                AiRuleProfile::FollowerDefend
            }
        }
        3 | 5 | 8 => {
            if is_group_leader {
                AiRuleProfile::LeaderRecon
            } else {
                AiRuleProfile::FollowerRecon
            }
        }
        13 => {
            if is_group_leader {
                AiRuleProfile::LeaderLeave
            } else {
                AiRuleProfile::FollowerLeave
            }
        }
        _ => AiRuleProfile::Default,
    };
    Some(profile)
}

impl AiState {
    pub fn from_legacy(value: u16) -> Option<Self> {
        Some(match value {
            0 => Self::Idle,
            1 => Self::Avoid,
            2 => Self::Target,
            3 => Self::Attack,
            4 => Self::Flee,
            5 => Self::Follow,
            6 => Self::Recon,
            7 => Self::Patrol,
            8 => Self::GoDirect,
            9 => Self::Rest,
            10 => Self::Shutdown,
            11 => Self::Dead,
            12 => Self::Unassigned,
            _ => return None,
        })
    }
}

/// Which handler the state dispatcher runs for a state.
///
/// From the thirteen-entry table at `0x1008B580`. It is worth naming because the
/// grouping is not the one the states' names suggest: nine states share one
/// handler, `attack` has its own, `idle` and `dead` share a third, and the
/// unassigned state has none at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateHandler {
    /// `0x10009CBD`, for `idle` and `dead`. Steers nothing.
    Idle,
    /// `0x10009CD7`, the generic target-state update — the pursuit driver.
    Generic,
    /// `0x10009F0E`, the `attack` handler.
    Attack,
    /// A null table entry. Only the unassigned state has one, and the dispatcher
    /// never reaches it because it refuses to run at all in that state.
    None,
}

/// The handler a state dispatches to.
#[must_use]
pub fn classic_state_handler(state: i16) -> StateHandler {
    match state {
        0 | 11 => StateHandler::Idle,
        1 | 2 | 4..=10 => StateHandler::Generic,
        3 => StateHandler::Attack,
        _ => StateHandler::None,
    }
}

/// Whether entering `state` **shuts the actor's reactor down and marks it
/// dormant**, `0x1000A79B`.
///
/// The state-change function `0x1000A5E5` is not only a write of `+0x176`: it
/// runs an exit action, then dispatches the *new* state through a thirteen-entry
/// table at `0x1000A9FB` indexed by `state + 1`, so the table covers `-1`
/// through `11`. Two of its arms reach `0x1000A79B`, and they are the two
/// terminal states — `10` `shutdown` and `11` `dead`, the latter arriving
/// through `0x1000A78E`, which sets `+0x17E` and falls through. The arm does
/// three things:
///
/// - sets the actor's [`ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED`] bit
///   (`0x1000A79B`) — the *dormant* bit
///   [`ASSIGNMENT_REJECTING_FLAGS`] already names;
/// - **ORs the movement object's lifecycle `+0xDD4` with `3`** (`0x1000A7C1`),
///   which from `OFF` or `RUNNING` is
///   [`SHUTDOWN`](crate::movement::power::SHUTDOWN); and
/// - zeroes the drive command block's throttle, which is
///   [`classic_state_entry_clears_throttle`].
///
/// **This is what stops a dormant actor walking.** The pilot command block runs
/// in lifecycle state `2` alone (`0x1003A57E`), so once the reactor is down the
/// throttle the generic handler's default arm keeps writing every tick — a flat
/// `0.0125`, four fifths of the axis maximum, with no steering and no avoidance
/// — reaches nothing. Without this coupling that arm really does drive: a
/// reserve group authored to wait walks in a straight line until the map or a
/// building stops it.
///
/// The `-1` sentinel shares the arm and is unreachable: [`enter_state`] refuses
/// it before the dispatch.
///
/// [`ASSIGNMENT_REJECTING_FLAGS`]: crate::ai::ASSIGNMENT_REJECTING_FLAGS
/// [`ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED`]: crate::sensors::ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED
/// [`enter_state`]: crate::ai_rules::enter_state
#[must_use]
pub const fn classic_state_entry_goes_dormant(state: i16) -> bool {
    // 10 `shutdown` and 11 `dead`, as [`classic_state_handler`] spells them.
    matches!(state, 10 | 11)
}

/// Whether entering `state` zeroes the drive command block's throttle,
/// `0x1000A7C7`.
///
/// Three arms of the entry table reach it: `idle` outright, and the two
/// terminal states by falling through [`classic_state_entry_goes_dormant`]'s
/// arm above it. It is a **one-shot** write at the transition and not a per-tick
/// rule — `idle`'s own handler `0x10009CBD` writes nothing but `+0xC0`, so for
/// `idle` the zero is what stands, and for the two terminal states the default
/// arm overwrites it every tick and the dead reactor is what makes that
/// harmless.
///
/// `+0xC0`, the float the same arm clears and `idle`'s handler clears again, is
/// a per-actor ranking term the rule pass compares across actors
/// (`0x100096D4`); this project has no equivalent and does not model it.
#[must_use]
pub const fn classic_state_entry_clears_throttle(state: i16) -> bool {
    // 0 `idle`, plus the two terminal states that fall through into it.
    matches!(state, 0 | 10 | 11)
}

/// What **leaving** any state does, `0x1000A5EE` — the head of the same
/// function, before the entry dispatch.
///
/// One test and it is on the flag rather than on the state: an actor carrying
/// the dormant bit has it cleared and its lifecycle written to
/// [`OFF`](crate::movement::power::OFF) — **not** to `RUNNING`. So a group
/// released from `shutdown` starts its reactors from cold and takes the
/// ordinary six to eight seconds to move, which is the same exit the heat
/// shutdown takes.
///
/// It runs on **every** state change, including one that goes straight to
/// another dormant state, so the pair is always clear-then-set rather than an
/// accumulating `OR`.
#[must_use]
pub const fn classic_state_exit_wakes(flags: crate::sensors::ContactFlags) -> bool {
    flags.intersects(crate::sensors::ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED)
}

/// Kinds whose live record assigns **no** work: bits 4, 9, 10 and 11.
///
/// The work-assignment path at `0x1000C4C4` returns before gathering anything
/// when the record's kind mask intersects this. Bit 4 is the bootstrap record
/// every shipped group carries at index zero, which is why a mission's opening
/// tick assigns nobody and the group sits in the state its record change gave it.
pub const ASSIGNMENT_SUPPRESSING_KINDS: u32 = 0xe10;

/// The state a **work assignment** puts an actor into, from the live record's
/// kind mask.
///
/// Recovered from the switch in `0x1000C4C4`. Two properties are easy to get
/// wrong and both are load-bearing:
///
/// - **The tests are equality, not bit tests.** A record whose kind is `0x102`
///   matches none of these arms and assigns no state, even though it carries two
///   bits that each would on their own. The profile selection above *does* use
///   the first set bit, so the two halves of one record disagree about how to
///   read the same field, and that is the original's answer rather than a tidied
///   one.
/// - **`0x1000` enters `idle`**, which reads like assigning nothing. It is paired
///   with a call this project has not traced, so the state is reproduced and the
///   side effect is not.
///
/// `None` means the record names no state and the actor is left where it was.
#[must_use]
pub fn classic_assignment_state(kind_mask: u32) -> Option<i16> {
    Some(match kind_mask {
        1 | 2 | 8 => AiState::Target as i16,
        4 => AiState::Patrol as i16,
        0x20 | 0x100 | 0x200 | 0x400 => AiState::GoDirect as i16,
        0x1000 => AiState::Idle as i16,
        0x2000 => AiState::Flee as i16,
        _ => return None,
    })
}

/// The order flags a mission record gives the actors it moves, `0x1000BD7E`
/// over the record's assignment mode ([`crate::mission::ObjectiveSpec::assignment_mode`]),
/// with `0x40` set beside them.
///
/// Mode 1 sets `0x2` and mode 2 sets `0x1`; anything else sets neither. Either
/// of the low two bits switches the reactive search off (`0x10009B73`), so an
/// actor on a mode-1 or mode-2 errand does not go hunting on its own. The
/// record change `0x1000BA52` clears the low two bits and sets these; the work
/// assignment `0x1000C4C4` sets them over whatever is there. `0x40`'s reader
/// is not traced.
///
/// **This is why the training instructor leaves the trainee alone** in the
/// original: every record of `tra1scn1`'s instructor and trainee groups is
/// mode 1, and their side (neutral) would otherwise let the hostile selector
/// pick the player.
#[must_use]
pub fn classic_record_order_flags(assignment_mode: u8) -> u16 {
    0x40 | match assignment_mode {
        1 => 0x2,
        2 => 0x1,
        _ => 0,
    }
}

/// The state a **live-record change** puts every actor of the group into.
///
/// Recovered from `0x1000BA52`, which reads the record's kind as a `u16` where
/// the assignment path above reads it as a `u32`, and likewise compares for
/// equality. Everything it does not recognise becomes `follow`, aimed at the
/// group leader — and the state-change path turns that into `idle` for the leader
/// itself, so a group does not follow its own leader in a circle.
///
/// This is the path that starts a mission's AI: it is the only one that runs for
/// an actor still in [`AiState::Unassigned`].
#[must_use]
pub fn classic_record_change_state(kind_mask: u32) -> i16 {
    match kind_mask & 0xffff {
        0x400 => AiState::Shutdown as i16,
        0x800 | 0x10 => AiState::Dead as i16,
        _ => AiState::Follow as i16,
    }
}

/// Whether an actor in `state` counts against a bound target's share of actors,
/// for a live record of this kind.
///
/// The work-assignment path counts how many of the group's actors are already on a
/// bound target before it decides that target needs another, and **which states
/// count depends on the kind**: a destroy order counts actors in `target` or
/// `attack`, a protect order counts actors patrolling, and a reach order counts
/// actors driving direct. An actor merely following its leader counts against
/// nothing, which is why followers are the pool the assignment draws from.
///
/// Kind `0x1000` counts an actor in **any** state, which is the one arm with no
/// state test at all.
#[must_use]
pub fn classic_assignment_counts_state(kind_mask: u32, state: i16) -> bool {
    match kind_mask {
        1 | 2 => state == AiState::Target as i16 || state == AiState::Attack as i16,
        4 => state == AiState::Patrol as i16,
        8 => state == AiState::Target as i16,
        0x20 | 0x100 | 0x200 | 0x400 => state == AiState::GoDirect as i16,
        0x1000 => true,
        0x2000 => state == AiState::Flee as i16,
        _ => false,
    }
}

/// Contact flags that disqualify an actor from receiving work.
///
/// The gather at `0x1000BF8B` takes a mode: the work-assignment path passes the
/// wider `0x16` — the two destruction bits and the dormant bit, the same word the
/// peer claim test rejects on — and the record-change path passes `0x06`, the two
/// destruction bits alone. A dormant actor therefore keeps taking record changes
/// while it stops taking assignments.
pub const ASSIGNMENT_REJECTING_FLAGS: u16 = 0x0016;
/// Contact flags that disqualify an actor from taking a record change.
pub const RECORD_CHANGE_REJECTING_FLAGS: u16 = 0x0006;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFamily {
    NavigationMarker,
    Actor,
    StaticWorldObject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetHandle(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiTargetSelector {
    Direct(TargetHandle),
    FirstKind20ObjectiveTarget,
    StoredPatrolReturnMarker,
    PlayerActor,
    GroupLeader,
    SelfActor,
    PlayerForceActors,
    HostileActors,
    Unknown(u16),
}

/// The singleton selector naming the leader of the asking actor's group.
///
/// Named because the state-entry path compares against the literal: entering
/// `follow` aimed at this selector is the one pair it rewrites.
pub const GROUP_LEADER_SELECTOR: u16 = 0x2201;
/// The iterable selector naming actors on a different, non-neutral allegiance.
pub const HOSTILE_ACTORS_SELECTOR: u16 = 0x4201;

impl AiTargetSelector {
    pub fn from_legacy(value: u16) -> Self {
        match value {
            0x2100 => Self::FirstKind20ObjectiveTarget,
            0x2101 => Self::StoredPatrolReturnMarker,
            0x2200 => Self::PlayerActor,
            0x2201 => Self::GroupLeader,
            0x2202 => Self::SelfActor,
            0x4200 => Self::PlayerForceActors,
            0x4201 => Self::HostileActors,
            value if value & 0x6000 == 0 => Self::Direct(TargetHandle(value)),
            value => Self::Unknown(value),
        }
    }

    pub fn is_iterable(self) -> bool {
        matches!(self, Self::PlayerForceActors | Self::HostileActors)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ActorAllegiance {
    PlayerAligned = 0,
    Opposing = 1,
    Neutral = 2,
}

impl ActorAllegiance {
    pub fn from_legacy(value: u32) -> Option<Self> {
        Some(match value {
            0 => Self::PlayerAligned,
            1 => Self::Opposing,
            2 => Self::Neutral,
            _ => return None,
        })
    }
}

/// The iterable hostile selector excludes actors on the caller's allegiance
/// and all neutral actors.
pub fn classic_is_hostile_candidate(caller: ActorAllegiance, candidate: ActorAllegiance) -> bool {
    candidate != caller && candidate != ActorAllegiance::Neutral
}

/// The player-force selector uses the player's group in single-player and
/// expands to allegiance zero in multiplayer.
pub fn classic_is_player_force_candidate(
    multiplayer: bool,
    candidate_group_leader_is_player: bool,
    candidate: ActorAllegiance,
) -> bool {
    candidate_group_leader_is_player || (multiplayer && candidate == ActorAllegiance::PlayerAligned)
}

impl TargetFamily {
    /// The family bits a handle of this family carries.
    ///
    /// The inverse of [`TargetHandle::family`], and the reason both live here:
    /// a second copy elsewhere would eventually disagree about the mask.
    #[must_use]
    pub fn bits(self) -> u16 {
        match self {
            TargetFamily::NavigationMarker => 0x0100,
            TargetFamily::Actor => 0x0200,
            TargetFamily::StaticWorldObject => 0x0400,
        }
    }
}

impl TargetHandle {
    pub const INVALID_FLAG: u16 = 0x1000;

    /// Build a handle from a family and a slot.
    ///
    /// The slot depends on include and creation order, so a parser cannot know
    /// it: this is for the layer that instantiates a mission and has them.
    #[must_use]
    pub fn new(family: TargetFamily, slot: u8) -> Self {
        Self(family.bits() | slot as u16)
    }

    pub fn family(self) -> Option<TargetFamily> {
        match self.0 & 0x0f00 {
            0x0100 => Some(TargetFamily::NavigationMarker),
            0x0200 => Some(TargetFamily::Actor),
            0x0400 => Some(TargetFamily::StaticWorldObject),
            _ => None,
        }
    }

    pub fn slot(self) -> u8 {
        self.0 as u8
    }

    pub fn is_invalid(self) -> bool {
        self.0 & Self::INVALID_FLAG != 0
    }
}

pub fn classic_ai_yaw_command(bearing_error_degrees: f32) -> f32 {
    let error = bearing_error_degrees % 360.0;
    if error <= AI_LINEAR_YAW_WINDOW_DEGREES {
        if error >= -AI_LINEAR_YAW_WINDOW_DEGREES {
            AI_MAXIMUM_YAW * (error / AI_LINEAR_YAW_WINDOW_DEGREES)
        } else {
            -AI_MAXIMUM_YAW
        }
    } else {
        AI_MAXIMUM_YAW
    }
}

pub fn classic_ai_throttle_command(
    distance: f32,
    preferred_distance: f32,
    current_yaw_command: f32,
    mobility_class: i32,
    heat: f32,
) -> f32 {
    let mut throttle = if distance <= preferred_distance * 2.0 {
        if preferred_distance <= distance {
            AI_APPROACH_THROTTLE
        } else {
            0.0
        }
    } else {
        AI_FULL_THROTTLE
    };

    if mobility_class == 2 || mobility_class == 8 {
        throttle = AI_FULL_THROTTLE;
    }

    if throttle != 0.0 && current_yaw_command.abs() > AI_LINEAR_YAW_WINDOW_DEGREES {
        throttle = AI_FULL_THROTTLE - (current_yaw_command.abs() / 1.5) / 65_536.0;
        if throttle < AI_MINIMUM_THROTTLE {
            throttle = AI_MINIMUM_THROTTLE;
        }
    }

    if heat > AI_HEAT_SLOWDOWN_THRESHOLD {
        throttle /= 2.0;
    }
    if throttle < AI_MINIMUM_THROTTLE {
        throttle = 0.0;
    }
    throttle
}

/// The per-actor AI configuration the spawn path derives from its record.
///
/// `0x10007F35` copies eight halfwords out of the actor's `GPS\0` spawn record —
/// the record's `+0x10` through `+0x1F` — into the runtime actor, substituting a
/// default for each that was left zero and scaling three of them. Those eight
/// were read but unnamed: `mercs_formats::bwd::ActorSpawnRecord::serialized_state`
/// records that "no consumer distinguishes them from one another". Their
/// consumers are here.
///
/// **Two sides of the interface were recovered independently and agree.** The
/// campaign shell's difficulty ladder bounds the same eight slots at 1–6,
/// 850–250, a constant 1, 850–250 and 1–6, with slots 5 and 6 defaulting to zero
/// and slot 7 to the lance slot index — see `docs/behavior/campaign-personnel.md`,
/// which names enumerating these reads as the discriminator it was waiting on.
/// Every bound matches what the consumers turn out to want, and the ladder's
/// direction matches too: it runs **best to worst**, because a rising slot 0 is a
/// larger firing modulus and so a slower shooter, and a rising slot 4 is a worse
/// skill.
///
/// **All eight are named now.** Slots 5 and 6 were carried as `unnamed_188` and
/// `unnamed_189` for one session because their single consumer at `0x100081C1`
/// had not been traced. It turned out to be two table lookups rather than a
/// computation - see [`crate::pilot`] - and the shell defaulting both to zero
/// matches: zero is the first preset and the first pilot record.
///
/// **Slot 7 was named wrong, and the corpus is what corrected it.** It is not
/// the lance slot the shell's ladder seeds it with - that seed is overwritten
/// unconditionally - it is the **pilot's voice**. See
/// [`AiConfiguration::voice_index`] and [`crate::lance_voices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiConfiguration {
    /// Runtime `+0x186`: the modulus every firing decision after the first draws
    /// against. **Slot 0, plus one** — the increment is applied after the
    /// zero-substitution, so an unauthored record yields `2` rather than `1`.
    pub fire_decision_modulus: i32,
    /// Runtime `+0x19E`, the **far** range the `-4` sentinel names. Slot 1.
    pub far_range: i32,
    /// Runtime `+0x196`, the range the `-1` sentinel names. Slot 2.
    pub configured_range_minus_one: i32,
    /// Runtime `+0x19A`, the range the `-2` sentinel names. Slot 3.
    pub configured_range_minus_two: i32,
    /// Runtime `+0x187`: the skill byte, **one is best**. Slot 4.
    ///
    /// Clamped to `1..=6` by the AI reset rather than by the spawn path, and the
    /// flags it derives are in [`crate::manoeuvre::SkillFlags`].
    pub skill: i8,
    /// Runtime `+0x188`. Slot 5: the **behaviour preset**, one of three cases at
    /// `0x100081C1`. One of the three fields it writes is the threshold the
    /// combat-manoeuvre selector compares against. See [`crate::pilot::preset`].
    pub behaviour_preset: u8,
    /// Runtime `+0x189`. Slot 6: the **pilot record index**, into the nine-entry
    /// compiled table at `0x1008B2F8`. It carries the heat tolerance an actor
    /// will not fire past, and the flag that chooses between two weapon-selection
    /// paths. See [`crate::pilot::record`].
    pub pilot_index: u8,
    /// Runtime `+0x16A`. Slot 7: the **pilot voice index**, into the
    /// 33-entry table of eight-line voice sets at `0x1008C9C0`. See
    /// [`crate::lance_voices`].
    ///
    /// **This was carried as the lance slot index for one session**, because
    /// the campaign shell's difficulty ladder seeds slot 7 with it. The seed
    /// never survives: the hired person's own attribute block overwrites all
    /// eight slots unconditionally a moment later (`0x10052540`), and the
    /// archive's 32 hireable pilot records author **27 distinct values in
    /// `0..=30`** here, one per pilot, where a lance slot would have spanned
    /// `0..2`.
    ///
    /// The one consumer is `0x10008149`, a few instructions below this copy
    /// in the spawn path: for an actor whose group index equals the local
    /// player's, it widens the halfword into `+0x18A` and hands it to
    /// `0x10010B36` with the actor's formation slot. Nothing else in the
    /// module reads either field, and **every one of the archive's 469 spawn
    /// records leaves this zero** — they are the AI's actors, in nobody's
    /// lance.
    pub voice_index: u16,
}

/// The value the spawn path substitutes for a zero range slot, before the
/// hundredfold scale: `0xFA`.
pub const AI_RANGE_DEFAULT: i32 = 0xFA;
/// The scale the spawn path applies to all three range slots.
pub const AI_RANGE_SCALE: i32 = 100;

impl AiConfiguration {
    /// Apply the spawn path's substitutions and scales to a record's eight
    /// halfwords.
    ///
    /// The order is load-bearing in one place and it is easy to get backwards:
    /// **the zero-substitution runs first and the scale second**, so a range
    /// authored zero becomes `25,000` and not `0`. The same holds for the firing
    /// modulus, where the increment is applied after the substitution.
    ///
    /// The four byte-width slots take the **low byte** of their halfword, which
    /// is what the copy does — it writes halfwords and the consumers read bytes.
    #[must_use]
    pub fn from_serialized_state(state: [i16; 8]) -> Self {
        let byte = |value: i16| (value as u16 & 0xFF) as u8;
        let range = |value: i16| {
            let stored = i32::from(value as u16);
            let substituted = if stored == 0 {
                AI_RANGE_DEFAULT
            } else {
                stored
            };
            substituted * AI_RANGE_SCALE
        };
        let cadence = byte(state[0]);
        let skill = byte(state[4]);
        Self {
            fire_decision_modulus: i32::from(if cadence == 0 { 1 } else { cadence }) + 1,
            far_range: range(state[1]),
            configured_range_minus_one: range(state[2]),
            configured_range_minus_two: range(state[3]),
            skill: if skill == 0 { 1 } else { skill as i8 },
            behaviour_preset: byte(state[5]),
            pilot_index: byte(state[6]),
            voice_index: state[7] as u16,
        }
    }

    /// The ranges as the acquisition searches want them.
    #[must_use]
    pub fn ranges(&self) -> crate::acquisition::ActorRanges {
        crate::acquisition::ActorRanges {
            far: self.far_range,
            configured_a: self.configured_range_minus_two,
            configured_b: self.configured_range_minus_one,
        }
    }
}

impl Default for AiConfiguration {
    /// What an actor spawned from an all-zero record gets, which is what every
    /// substitution above is for.
    fn default() -> Self {
        Self::from_serialized_state([0; 8])
    }
}

#[cfg(test)]
mod configuration_tests {
    use super::*;

    /// **The zero-substitution runs before the scale**, which is the one ordering
    /// in this that is easy to get backwards and changes every unauthored actor.
    #[test]
    fn an_unauthored_record_takes_the_substituted_defaults() {
        let config = AiConfiguration::default();
        assert_eq!(config.far_range, 25_000);
        assert_eq!(config.configured_range_minus_one, 25_000);
        assert_eq!(config.configured_range_minus_two, 25_000);
        // Not 0xFA, and not 1: substituted to one, then incremented.
        assert_eq!(config.fire_decision_modulus, 2);
        assert_eq!(config.skill, 1);
        assert_eq!(config.voice_index, 0);
    }

    /// The eight slots go to eight different places, and this is the mapping the
    /// spawn path applies. Distinct values throughout, so a transposition fails.
    #[test]
    fn each_slot_reaches_its_own_consumer() {
        let config = AiConfiguration::from_serialized_state([3, 500, 400, 300, 4, 1, 6, 2]);
        assert_eq!(config.fire_decision_modulus, 4, "slot 0, plus one");
        assert_eq!(config.far_range, 50_000, "slot 1, the -4 sentinel");
        assert_eq!(config.configured_range_minus_one, 40_000, "slot 2, -1");
        assert_eq!(config.configured_range_minus_two, 30_000, "slot 3, -2");
        assert_eq!(config.skill, 4, "slot 4");
        assert_eq!(config.behaviour_preset, 1, "slot 5");
        assert_eq!(config.pilot_index, 6, "slot 6");
        assert_eq!(config.voice_index, 2, "slot 7");

        // And the ranges reach the searches under the right sentinels. Getting
        // these two the wrong way round is invisible until an actor engages at
        // the wrong distance.
        let ranges = config.ranges();
        assert_eq!(ranges.far, 50_000);
        assert_eq!(ranges.configured_b, 40_000, "-1");
        assert_eq!(ranges.configured_a, 30_000, "-2");
    }

    /// **The shipped values, and what they mean in metres.** The archive's 469
    /// spawn records author slot 0 in `1..=5` and the ranges mostly in
    /// `100..=600`, which at a hundred units to the slot and a centimetre to the
    /// unit is 100 m to 600 m. That is the range band a Mech fight happens in,
    /// and it is a check on the hundredfold scale rather than a restatement of
    /// it.
    #[test]
    fn the_shipped_range_band_is_a_hundred_to_six_hundred_metres() {
        for (authored, metres) in [(100i16, 100.0), (250, 250.0), (500, 500.0), (600, 600.0)] {
            let config = AiConfiguration::from_serialized_state([0, authored, 0, 0, 0, 0, 0, 0]);
            // 100 units to the slot, and 100 units to the metre.
            assert_eq!(f64::from(config.far_range) / 100.0, metres);
        }
        // The commonest authored value in the archive, on all three slots.
        let common = AiConfiguration::from_serialized_state([1, 500, 500, 500, 1, 0, 0, 0]);
        assert_eq!(common.far_range, 50_000);
        assert_eq!(common.fire_decision_modulus, 2);
    }

    /// The four byte slots take the **low byte**, because the copy writes
    /// halfwords and the consumers read bytes. A record authoring `103` in slot 0
    /// — six of the archive's do — is a very slow shooter rather than a bad read.
    #[test]
    fn the_byte_slots_take_the_low_byte_of_their_halfword() {
        let config = AiConfiguration::from_serialized_state([103, 0, 0, 0, 5, 0, 0, 0]);
        assert_eq!(config.fire_decision_modulus, 104);
        assert_eq!(config.skill, 5);

        // A halfword whose low byte is zero substitutes, even though the
        // halfword is not zero.
        let high = AiConfiguration::from_serialized_state([0x100, 0, 0, 0, 0x200, 0, 0, 0]);
        assert_eq!(high.fire_decision_modulus, 2);
        assert_eq!(high.skill, 1);
    }

    /// A negative authored range is read **unsigned**, which is what the copy
    /// does: three of the archive's records carry `-1` and six carry `-5536`.
    /// Recorded rather than repaired — this is what the original computes.
    #[test]
    fn a_negative_range_is_read_unsigned() {
        let config = AiConfiguration::from_serialized_state([0, -1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(config.far_range, 65_535 * 100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.000_01,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn decodes_confirmed_ai_states() {
        assert_eq!(AiState::from_legacy(0), Some(AiState::Idle));
        assert_eq!(AiState::from_legacy(3), Some(AiState::Attack));
        assert_eq!(AiState::from_legacy(11), Some(AiState::Dead));
        assert_eq!(AiState::from_legacy(13), None);
    }

    /// The spawn state is a thirteenth state the diagnostic-name table does not
    /// carry. It has to decode, because an actor is in it before anything else
    /// happens and a reader that called it unknown could not represent a freshly
    /// spawned actor at all.
    #[test]
    fn the_spawn_state_is_the_thirteenth_and_has_no_handler() {
        assert_eq!(AiState::from_legacy(12), Some(AiState::Unassigned));
        assert_eq!(UNASSIGNED_STATE, AiState::Unassigned as i16);
        assert_eq!(classic_state_handler(UNASSIGNED_STATE), StateHandler::None);
    }

    /// Nine states share the generic driver, `attack` has its own, and `idle` and
    /// `dead` share a third. The grouping is not the one the names suggest, which
    /// is the reason to assert it.
    #[test]
    fn the_state_handler_table_groups_states_the_way_the_dispatch_table_does() {
        assert_eq!(classic_state_handler(0), StateHandler::Idle);
        assert_eq!(classic_state_handler(11), StateHandler::Idle);
        assert_eq!(classic_state_handler(3), StateHandler::Attack);
        for state in [1, 2, 4, 5, 6, 7, 8, 9, 10] {
            assert_eq!(
                classic_state_handler(state),
                StateHandler::Generic,
                "state {state} should reach the generic driver"
            );
        }
        assert_eq!(classic_state_handler(-1), StateHandler::None);
    }

    /// The assignment switch compares the **whole** kind mask for equality while
    /// the profile selector reads its first set bit. A record carrying two bits
    /// therefore selects a profile and no state, and reproducing that is the point.
    #[test]
    fn a_work_assignment_reads_its_kind_by_equality_not_by_bits() {
        assert_eq!(classic_assignment_state(2), Some(AiState::Target as i16));
        assert_eq!(classic_assignment_state(4), Some(AiState::Patrol as i16));
        assert_eq!(classic_assignment_state(8), Some(AiState::Target as i16));
        assert_eq!(
            classic_assignment_state(0x100),
            Some(AiState::GoDirect as i16)
        );
        assert_eq!(classic_assignment_state(0x2000), Some(AiState::Flee as i16));
        assert_eq!(classic_assignment_state(0x1000), Some(AiState::Idle as i16));
        // Two bits set matches no arm, even though each would alone.
        assert_eq!(classic_assignment_state(0x102), None);
        assert_eq!(classic_assignment_state(0), None);
        assert!(
            classic_ai_rule_profile(0x102, true).is_some(),
            "the profile selector still answers, which is the disagreement"
        );
    }

    /// The bootstrap record every shipped group carries assigns no work, which is
    /// why a mission's opening ticks move nobody.
    #[test]
    fn the_suppressing_kinds_are_the_bootstrap_and_the_timed_orders() {
        for kind in [0x10u32, 0x200, 0x400, 0x800] {
            assert_ne!(
                kind & ASSIGNMENT_SUPPRESSING_KINDS,
                0,
                "kind {kind:#x} should suppress assignment"
            );
        }
        for kind in [1u32, 2, 4, 8, 0x100, 0x1000, 0x2000] {
            assert_eq!(
                kind & ASSIGNMENT_SUPPRESSING_KINDS,
                0,
                "kind {kind:#x} should assign"
            );
        }
    }

    /// The entry table's two dormant arms are the two terminal states, and the
    /// throttle arm is those plus `idle`.
    #[test]
    fn only_the_two_terminal_states_shut_an_actor_down() {
        for state in 0..=11 {
            assert_eq!(
                classic_state_entry_goes_dormant(state),
                matches!(state, 10 | 11),
                "state {state}"
            );
        }
        assert!(
            classic_state_entry_goes_dormant(AiState::Shutdown as i16),
            "a group parked by a 0x400 record is what this is for"
        );
        assert!(classic_state_entry_goes_dormant(AiState::Dead as i16));
        // Every state an actor spends a mission in leaves the reactor alone.
        for state in [
            AiState::Target,
            AiState::Attack,
            AiState::Flee,
            AiState::Follow,
            AiState::Recon,
            AiState::Patrol,
            AiState::GoDirect,
        ] {
            assert!(!classic_state_entry_goes_dormant(state as i16));
        }
    }

    /// `idle` shares the throttle arm by being the one it starts at; the two
    /// terminal states reach it by falling through the arm above.
    #[test]
    fn idle_and_the_terminal_states_zero_the_throttle_on_entry() {
        for state in 0..=11 {
            assert_eq!(
                classic_state_entry_clears_throttle(state),
                matches!(state, 0 | 10 | 11),
                "state {state}"
            );
        }
        assert!(
            classic_state_entry_goes_dormant(10) && classic_state_entry_clears_throttle(10),
            "the dormant arm falls through into the throttle arm, so it does both"
        );
        assert!(
            !classic_state_entry_goes_dormant(0) && classic_state_entry_clears_throttle(0),
            "idle takes the throttle arm alone and keeps its reactor"
        );
    }

    /// **Why the dormant coupling exists at all.** `shutdown` reaches the generic
    /// handler, and the generic handler's default arm drives.
    #[test]
    fn a_dormant_state_still_reaches_the_handler_that_drives() {
        assert!(matches!(
            classic_state_handler(AiState::Shutdown as i16),
            StateHandler::Generic
        ));
        // Four fifths of the axis maximum, with no steering and no avoidance.
        // Nothing about the handler stops a parked actor walking — the dead
        // reactor is the only thing that does.
        assert!((AI_APPROACH_THROTTLE / AI_FULL_THROTTLE - 0.8).abs() < 1e-6);
    }

    /// The exit tests the **flag**, not the state it is leaving, which is why a
    /// freshly reset actor takes it on its first change.
    #[test]
    fn the_exit_reads_the_dormant_flag_and_the_spawn_reset_sets_it() {
        use crate::sensors::{ContactFlags, classic_actor_flag_reset};
        assert!(classic_state_exit_wakes(
            ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED
        ));
        assert!(!classic_state_exit_wakes(ContactFlags::NONE));
        assert!(
            classic_state_exit_wakes(classic_actor_flag_reset(ContactFlags::NONE)),
            "the actor reset leaves the bit set, so the first state change wakes it"
        );
        assert_eq!(
            ASSIGNMENT_REJECTING_FLAGS & ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED.0,
            ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED.0,
            "and while it is set the leader's work assignment refuses the actor"
        );
    }

    /// The record change is the only path that runs for an unassigned actor, and
    /// what it does with an unrecognised kind is `follow`, not nothing.
    #[test]
    fn a_record_change_defaults_to_following_the_group_leader() {
        assert_eq!(
            classic_record_change_state(2),
            AiState::Follow as i16,
            "a destroy order sends the group after its leader, not after the target"
        );
        assert_eq!(classic_record_change_state(0x10), AiState::Dead as i16);
        assert_eq!(classic_record_change_state(0x800), AiState::Dead as i16);
        assert_eq!(classic_record_change_state(0x400), AiState::Shutdown as i16);
        // It reads a `u16` where the assignment path reads a `u32`, so the high
        // half cannot change its answer.
        assert_eq!(
            classic_record_change_state(0x0001_0400),
            AiState::Shutdown as i16
        );
    }

    /// A dormant actor stops taking assignments and keeps taking record changes.
    #[test]
    fn the_two_order_paths_reject_on_different_flag_words() {
        assert_eq!(
            ASSIGNMENT_REJECTING_FLAGS & !RECORD_CHANGE_REJECTING_FLAGS,
            0x0010,
            "the dormant bit is the difference between the two"
        );
    }

    #[test]
    fn selects_rule_profiles_from_the_first_order_bit() {
        assert_eq!(classic_ai_rule_profile(0, true), None);
        assert_eq!(
            classic_ai_rule_profile(1, true),
            Some(AiRuleProfile::LeaderDestroy)
        );
        assert_eq!(
            classic_ai_rule_profile(1, false),
            Some(AiRuleProfile::FollowerDestroy)
        );
        assert_eq!(
            classic_ai_rule_profile(0x24, true),
            Some(AiRuleProfile::LeaderDefend)
        );
        assert_eq!(
            classic_ai_rule_profile(0x2000, false),
            Some(AiRuleProfile::FollowerLeave)
        );
        assert_eq!(classic_ai_rule_profile(0x4000, true), None);
    }

    #[test]
    fn decodes_runtime_target_handles() {
        let actor = TargetHandle(0x023a);
        assert_eq!(actor.family(), Some(TargetFamily::Actor));
        assert_eq!(actor.slot(), 0x3a);
        assert!(!actor.is_invalid());

        assert_eq!(
            TargetHandle(0x1402).family(),
            Some(TargetFamily::StaticWorldObject)
        );
        assert!(TargetHandle(0x1402).is_invalid());
        assert_eq!(TargetHandle(0).family(), None);
    }

    #[test]
    fn decodes_singleton_and_iterable_target_selectors() {
        assert_eq!(
            AiTargetSelector::from_legacy(0x2101),
            AiTargetSelector::StoredPatrolReturnMarker
        );
        assert_eq!(
            AiTargetSelector::from_legacy(0x2201),
            AiTargetSelector::GroupLeader
        );
        assert!(AiTargetSelector::from_legacy(0x4201).is_iterable());
        assert_eq!(
            AiTargetSelector::from_legacy(0x023a),
            AiTargetSelector::Direct(TargetHandle(0x023a))
        );
        assert_eq!(
            AiTargetSelector::from_legacy(0x4300),
            AiTargetSelector::Unknown(0x4300)
        );
    }

    #[test]
    fn selector_relationships_exclude_same_side_and_neutral_targets() {
        assert!(classic_is_hostile_candidate(
            ActorAllegiance::PlayerAligned,
            ActorAllegiance::Opposing
        ));
        assert!(!classic_is_hostile_candidate(
            ActorAllegiance::Opposing,
            ActorAllegiance::Opposing
        ));
        assert!(!classic_is_hostile_candidate(
            ActorAllegiance::PlayerAligned,
            ActorAllegiance::Neutral
        ));

        assert!(classic_is_player_force_candidate(
            false,
            true,
            ActorAllegiance::Opposing
        ));
        assert!(!classic_is_player_force_candidate(
            false,
            false,
            ActorAllegiance::PlayerAligned
        ));
        assert!(classic_is_player_force_candidate(
            true,
            false,
            ActorAllegiance::PlayerAligned
        ));
    }

    #[test]
    fn yaw_is_linear_inside_forty_five_degrees_and_saturates_outside() {
        assert_eq!(classic_ai_yaw_command(0.0), 0.0);
        assert_eq!(classic_ai_yaw_command(45.0), AI_MAXIMUM_YAW);
        assert_eq!(classic_ai_yaw_command(-45.0), -AI_MAXIMUM_YAW);
        assert_eq!(classic_ai_yaw_command(90.0), AI_MAXIMUM_YAW);
        assert_eq!(classic_ai_yaw_command(-90.0), -AI_MAXIMUM_YAW);
        assert_eq!(classic_ai_yaw_command(405.0), AI_MAXIMUM_YAW);
    }

    #[test]
    fn throttle_uses_three_distance_bands() {
        assert_eq!(classic_ai_throttle_command(50.0, 100.0, 0.0, 1, 0.0), 0.0);
        assert_eq!(
            classic_ai_throttle_command(150.0, 100.0, 0.0, 1, 0.0),
            AI_APPROACH_THROTTLE
        );
        assert_eq!(
            classic_ai_throttle_command(250.0, 100.0, 0.0, 1, 0.0),
            AI_FULL_THROTTLE
        );
    }

    #[test]
    fn selected_mobility_classes_ignore_the_stop_band() {
        assert_eq!(
            classic_ai_throttle_command(50.0, 100.0, 0.0, 2, 0.0),
            AI_FULL_THROTTLE
        );
        assert_eq!(
            classic_ai_throttle_command(50.0, 100.0, 0.0, 8, 0.0),
            AI_FULL_THROTTLE
        );
    }

    #[test]
    fn turning_and_heat_reduce_throttle_in_legacy_order() {
        let turning = classic_ai_throttle_command(250.0, 100.0, AI_MAXIMUM_YAW, 1, 0.0);
        assert_close(
            turning,
            AI_FULL_THROTTLE - (AI_MAXIMUM_YAW / 1.5) / 65_536.0,
        );
        assert_close(
            classic_ai_throttle_command(250.0, 100.0, AI_MAXIMUM_YAW, 1, 65.000_01),
            turning / 2.0,
        );
        assert_eq!(
            classic_ai_throttle_command(250.0, 100.0, 10_000.0, 1, 100.0),
            0.0
        );
    }
}
