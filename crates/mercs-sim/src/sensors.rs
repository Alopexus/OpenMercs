//! Sensor contacts, candidate eligibility, and target lock.
//!
//! See `docs/behavior/sensor-contacts-and-target-lock.md`. The recovered path is
//! three separable layers: a contact namespace of three fixed-capacity tables, a
//! per-family candidate validator driven by an option mask, and a one-shot
//! identification step. AI target selection and HUD drawing are neighbouring
//! systems and are not modelled here.
//!
//! World-object presence, model handles, and the legacy trigonometric
//! primitives are injected boundaries.

use core::ops::{BitAnd, BitOr, BitOrAssign};

use crate::ai::{ActorAllegiance, TargetFamily, TargetHandle};
use crate::movement::Vector3;

/// Slant-distance clamp applied to local-player contacts, bit pattern
/// `0x482AE600`.
pub const PLAYER_CONTACT_SLANT_LIMIT: f32 = f32::from_bits(0x482a_e600);
/// Identification range base, bit pattern `0x469C4000`.
pub const IDENTIFICATION_RANGE_BASE: f32 = f32::from_bits(0x469c_4000);
/// The same base as the 32-bit integer the static path adds before conversion.
pub const IDENTIFICATION_RANGE_BASE_INTEGER: i32 = 20_000;
/// Runtime marker default radius, bit pattern `0x453B8000`.
pub const RUNTIME_MARKER_DEFAULT_RADIUS: f32 = f32::from_bits(0x453b_8000);
/// Divide-by-zero guard, bit pattern `0x33D6BF95`. The comparison is strict.
pub const CONTACT_DIVIDE_GUARD: f32 = f32::from_bits(0x33d6_bf95);

/// Fixed capacity of the navigation/mission marker table.
pub const MARKER_TABLE_CAPACITY: usize = 128;
/// Serialized/runtime stride of one marker record.
pub const MARKER_RECORD_STRIDE: usize = 0x54;
/// Enforced actor index range is `0 <= i < 60`.
pub const ACTOR_INDEX_LIMIT: usize = 60;
/// Fixed capacity of the static world-object contact table.
pub const STATIC_TABLE_CAPACITY: usize = 254;
/// Serialized/runtime stride of one static contact record.
pub const STATIC_RECORD_STRIDE: usize = 0x40;

/// The 16-bit contact flag word. Bit numbering is shared between actors and
/// static contacts.
///
/// Provenance per bit is recorded on each constant. Two words author this
/// vocabulary — `GT\0\0 +0x1C` for a static contact and `GPS\0 +0x22` for an
/// actor — and both are copied verbatim, with no masking or normalization. See
/// `docs/formats/bwd-contact-records.md`. This type is the single home of the
/// vocabulary; `mercs_formats::bwd::contact_flag_records` deliberately returns a
/// raw `u16` rather than a second copy.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ContactFlags(pub u16);

impl ContactFlags {
    pub const NONE: Self = Self(0x0000);
    /// Network-updated. Markers additionally use bit 0 as their ownership
    /// discriminator. Runtime-written only.
    pub const NETWORK_UPDATED: Self = Self(0x0001);
    pub const DESTRUCTION_A: Self = Self(0x0002);
    pub const DESTRUCTION_B: Self = Self(0x0004);
    /// Static-only lifecycle bit, neutrally named.
    pub const STATIC_LIFECYCLE: Self = Self(0x0008);
    /// A live actor state bit, not a construction marker.
    ///
    /// It is set by the reset path, by entry to two terminal actor states, and
    /// by power-down control; it is cleared on leaving those states and by the
    /// same power-down control. It comes and goes during ordinary play. Its
    /// only reader on this path is the actor validator's fourth gate, which
    /// rejects `-3` for a local-player observer that has not latched the
    /// restriction bypass. Neither the static nor the marker validator consults
    /// it. Runtime-written only; never authored.
    pub const ACTOR_DORMANT_OR_CONSTRUCTED: Self = Self(0x0010);
    /// The only bit written by the identification step.
    pub const IDENTIFIED: Self = Self(0x0020);
    /// Required when option bit `0x10000` is used, on the actor and marker
    /// paths only.
    ///
    /// Measured absence: this bit is authored nowhere in `GT\0\0` or `GPS\0`
    /// and has no writer anywhere in the simulation module, so option word
    /// `0x10008` can never accept an actor. Marker flag authoring was not
    /// traced and is the one place it could still originate.
    pub const OPTION_REQUIRED: Self = Self(0x0040);
    pub const IDENTITY_CONCEALED: Self = Self(0x0100);
    /// Eligible as a local-player contact.
    ///
    /// Authored by `GT\0\0 +0x1C` and `GPS\0 +0x22`. Every one of the 469
    /// shipped actor-spawn records sets it, which is why spawned actors are
    /// eligible at all. Nothing in the simulation module ORs it in; it survives
    /// only through [`ACTOR_RESET_PRESERVE`](Self::ACTOR_RESET_PRESERVE).
    pub const LOCAL_PLAYER_CONTACT: Self = Self(0x0400);
    /// Excluded from the local player. Authored by `GT\0\0 +0x1C` and
    /// `GPS\0 +0x22`.
    pub const LOCAL_PLAYER_EXCLUDED: Self = Self(0x0800);
    /// Eligible as a local-player contact and exempt from the range clamp.
    ///
    /// Absent from the archived contact records and without a simulation-side
    /// writer. The shell's random-contract GPS writer (0x10060EB5) authors it;
    /// see `docs/behavior/campaign-random-contracts.md` for that producer.
    pub const LOCAL_PLAYER_CONTACT_UNCLAMPED: Self = Self(0x1000);
    /// Actor power/shutdown-region bit, neutrally named.
    pub const ACTOR_POWER_REGION: Self = Self(0x2000);
    pub const ACTOR_MULTIPLAYER_SLOT: Self = Self(0x4000);
    /// Static bit whose consumer lies outside the traced sensor boundary. It is
    /// the most common authored `GT\0\0` value, and it deliberately carries no
    /// gameplay reading here.
    pub const STATIC_WORLD_BIT: Self = Self(0x8000);

    /// The actor validator rejects a candidate intersecting these bits.
    pub const ACTOR_LIFECYCLE_REJECT: Self = Self(0x0006);
    /// The static validator rejects a candidate intersecting this bit only.
    pub const STATIC_LIFECYCLE_REJECT: Self = Self(0x0004);
    /// Either eligibility bit bypasses the player visibility restriction.
    pub const LOCAL_PLAYER_VISIBILITY_BYPASS: Self = Self(0x1400);
    /// The actor reset preserves everything outside this complement: it clears
    /// the low three bits and bit `0x4000`, then sets
    /// [`ACTOR_DORMANT_OR_CONSTRUCTED`](Self::ACTOR_DORMANT_OR_CONSTRUCTED).
    pub const ACTOR_RESET_PRESERVE: Self = Self(0xbff8);

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// The recovered actor flag reset, `(flags & 0xBFF8) | 0x0010`.
///
/// The mask is why an authored `0x0400` or `0x0800` survives every reset for the
/// life of a mission. A reimplementation that rebuilds the word from scratch
/// loses the authored eligibility.
pub const fn classic_actor_flag_reset(flags: ContactFlags) -> ContactFlags {
    ContactFlags(
        (flags.0 & ContactFlags::ACTOR_RESET_PRESERVE.0)
            | ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED.0,
    )
}

impl BitOr for ContactFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl BitOrAssign for ContactFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for ContactFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

/// The 32-bit option mask supplied by a validator caller.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ContactOptions(pub u32);

impl ContactOptions {
    pub const MARKERS: Self = Self(0x0000_0001);
    pub const ACTORS: Self = Self(0x0000_0002);
    pub const STATICS: Self = Self(0x0000_0004);
    pub const ACTORS_AND_STATICS: Self = Self(0x0000_0008);
    /// Restricts a marker cycle to markers the observer owns: a marker whose
    /// ownership bit `0x0001` is clear rejects with `-6`. Tested on the marker
    /// path only.
    pub const REQUIRE_MARKER_OWNERSHIP: Self = Self(0x0000_0100);
    /// Requires candidate flag `0x0040`. Tested on the actor and marker paths
    /// only; the static validator has no such gate.
    pub const REQUIRE_OPTION_FLAG: Self = Self(0x0001_0000);
    pub const REQUIRE_PLAYER_ALIGNED: Self = Self(0x0002_0000);
    pub const REQUIRE_OPPOSING: Self = Self(0x0004_0000);

    /// Observed wrapper: markers only, restricted to markers the observer owns.
    /// The wrapper builds this word at run time from a base of `0x1`.
    pub const MARKERS_OWNED_ONLY: Self = Self(0x0000_0101);
    pub const ACTORS_AND_STATICS_REQUIRING_FLAG: Self = Self(0x0001_0008);
    pub const PLAYER_ALIGNED_ONLY: Self = Self(0x0002_0008);
    pub const OPPOSING_ONLY: Self = Self(0x0004_0008);

    pub const MARKER_REJECT_MASK: u32 = 0x0000_000e;
    pub const ACTOR_REJECT_MASK: u32 = 0x0000_0015;
    pub const STATIC_REJECT_MASK: u32 = 0x0000_0023;

    pub const fn reject_mask(family: TargetFamily) -> u32 {
        match family {
            TargetFamily::NavigationMarker => Self::MARKER_REJECT_MASK,
            TargetFamily::Actor => Self::ACTOR_REJECT_MASK,
            TargetFamily::StaticWorldObject => Self::STATIC_REJECT_MASK,
        }
    }

    /// A family is admitted exactly when the option word misses its reject mask.
    pub const fn admits(self, family: TargetFamily) -> bool {
        self.0 & Self::reject_mask(family) == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The allegiance the option word demands, if any.
    pub const fn required_allegiance(self) -> Option<ActorAllegiance> {
        if self.contains(Self::REQUIRE_PLAYER_ALIGNED) {
            Some(ActorAllegiance::PlayerAligned)
        } else if self.contains(Self::REQUIRE_OPPOSING) {
            Some(ActorAllegiance::Opposing)
        } else {
            None
        }
    }
}

impl BitOr for ContactOptions {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Typed reject reason. The legacy numeric code is retained for traceability
/// against the recovered validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactReject {
    NegativeIndex,
    IndexBeyondLiveCount,
    InactiveDestroyedOrSelf,
    MissingOptionFlag,
    PlayerVisibilityRestricted,
    MarkerOwnershipMismatch,
    BeyondRangeClamp,
    WorldObjectAbsent,
    ExcludedByOptionOrAllegiance,
}

impl ContactReject {
    pub const fn legacy_code(self) -> i32 {
        match self {
            Self::NegativeIndex => -1,
            Self::IndexBeyondLiveCount => -2,
            Self::InactiveDestroyedOrSelf => -3,
            Self::MissingOptionFlag => -4,
            Self::PlayerVisibilityRestricted => -5,
            Self::MarkerOwnershipMismatch => -6,
            Self::BeyondRangeClamp => -7,
            Self::WorldObjectAbsent => -8,
            Self::ExcludedByOptionOrAllegiance => -9,
        }
    }

    pub const fn from_legacy_code(code: i32) -> Option<Self> {
        Some(match code {
            -1 => Self::NegativeIndex,
            -2 => Self::IndexBeyondLiveCount,
            -3 => Self::InactiveDestroyedOrSelf,
            -4 => Self::MissingOptionFlag,
            -5 => Self::PlayerVisibilityRestricted,
            -6 => Self::MarkerOwnershipMismatch,
            -7 => Self::BeyondRangeClamp,
            -8 => Self::WorldObjectAbsent,
            -9 => Self::ExcludedByOptionOrAllegiance,
            _ => return None,
        })
    }
}

/// Validator outcome. The legacy accept code is `1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactVerdict {
    Accept,
    Reject(ContactReject),
}

impl ContactVerdict {
    pub const fn legacy_code(self) -> i32 {
        match self {
            Self::Accept => 1,
            Self::Reject(reason) => reason.legacy_code(),
        }
    }

    pub const fn is_accept(self) -> bool {
        matches!(self, Self::Accept)
    }

    pub const fn reject_reason(self) -> Option<ContactReject> {
        match self {
            Self::Accept => None,
            Self::Reject(reason) => Some(reason),
        }
    }
}

/// The observer side of one eligibility question.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ContactObserver {
    /// Live-actor index of the observer, used to rebuild its own actor handle.
    pub actor_index: i32,
    /// The observer's runtime group (star) index.
    pub group_index: u32,
    pub is_local_player: bool,
    /// The restriction-bypass latch, injected rather than owned here.
    ///
    /// In the legacy module this is a single module-scope `i32` in
    /// uninitialised data, initial value `0`, shared by every observer, with
    /// exactly two writers: the top of the ring iterator forces it to `0` when
    /// the cycling actor is the local player, and the last statement of the
    /// nearest/reticle acquisition sets it to `1` unconditionally. Both are
    /// reached only from one-shot input command bytes that are cleared
    /// immediately after use, and the latch persists across missions within a
    /// process run. It is not a mission mode, a difficulty setting, or a
    /// configuration value, and the marker validator never reads it.
    ///
    /// Nonzero disables the player visibility restriction for actors and static
    /// objects, and disables the actor `0x0010` gate.
    pub restriction_bypass_mode: i32,
}

impl ContactObserver {
    /// The handle a marker owner field must match when marker bit 0 is set.
    pub const fn owner_handle(self) -> u16 {
        (self.actor_index as u16) | 0x0200
    }
}

/// The candidate side of one eligibility question.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ContactCandidate {
    pub index: i32,
    pub flags: ContactFlags,
    /// Marker slot in use.
    ///
    /// Only the marker validator consults this. The recovered actor and static
    /// gate sequences have no in-use test: liveness on those paths is carried
    /// by the index gate against the live count and, for actors, by the
    /// `0x0010` state gate.
    pub in_use: bool,
    /// Set when the candidate resolves to the observer itself. Actors only.
    pub is_observer_itself: bool,
    /// Absent for markers, which are never allegiance-filtered, and for actors
    /// whose group is unknown.
    pub allegiance: Option<ActorAllegiance>,
    /// Slant distance from the contact solution; only the clamp consumes it.
    pub slant_distance: f32,
    /// Marker owner field. Consulted only when marker bit 0 is set.
    pub marker_owner_handle: u16,
    /// Marker owning group index. Consulted for every marker.
    pub owning_group_index: u32,
}

/// Injected world boundary. Both actor and static contacts are validated
/// against a world query that can report the object absent.
pub trait ContactWorld {
    /// The actor world-presence answer. The recovered path rejects `-8` when
    /// the actor's geometry handle is null **or** the world-presence query
    /// fails; a host reports both conditions through this one answer.
    fn actor_contact_present(&self, slot: i32) -> bool;

    /// The static world-presence answer, covering both recovered queries.
    fn static_contact_present(&self, slot: i32) -> bool;
}

/// Injected legacy trigonometric primitives.
///
/// Both are table lookups in the original and their exact rounding is part of
/// Classic compatibility, so they stay outside the kernel. What each one *is*, on
/// the other hand, is settled:
///
/// - **`polar_angle(first, second)` is `atan2(first, second)` in degrees**, in the
///   engine's heading convention — zero along `+Z`, ninety at `+X`. The recovered
///   routine returns exactly `0`, `180`, `90` and `-90` for the four axis cases.
/// - **`partner(angle)` is `sin(angle)`, in degrees.** It is a sine table and not a
///   cosine one, which matters because the caller asks for a cosine by adding
///   [`PARTNER_QUARTER_TURN`] to the angle rather than by calling a second
///   primitive. A host that answers with a cosine gets the right distance for
///   half the plane and zero for a target due east or west of the observer.
pub trait ContactTrigonometry {
    fn polar_angle(&self, first: f32, second: f32) -> f32;
    fn partner(&self, angle: f32) -> f32;
}

/// The shift that turns [`ContactTrigonometry::partner`]'s sine into a cosine.
///
/// The recovered geometry adds it to an angle before two of its three partner
/// lookups. It is a real `f32` in the module rather than an idiom.
pub const PARTNER_QUARTER_TURN: f32 = 90.0;

/// The geometry the contact path hands to the range clamp, identification, and
/// presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactSolution {
    pub horizontal_bearing: f32,
    pub elevation: f32,
    pub horizontal_distance: f32,
    pub slant_distance: f32,
}

/// Reproduces the recovered `f32` operation order exactly.
///
/// There is no squared comparison and no square root: both distances come from
/// a guarded division against a trigonometric partner value. A partner below
/// `1e-7` in magnitude yields exactly zero rather than an infinity.
///
/// **The two branches do not divide by the same thing**, and that is the whole
/// point of the branch. Each divides the *larger* delta by the trigonometric
/// component that pairs with it — `dz` by the cosine, `dx` by the sine — which
/// keeps the divisor away from zero wherever the target happens to lie. The
/// original expresses the cosine as `partner(angle + 90)` because
/// [`ContactTrigonometry::partner`] is a sine table; see
/// [`PARTNER_QUARTER_TURN`].
///
/// An earlier revision of this function, and of the specification it was written
/// from, called `partner(bearing)` in both branches. That is correct for a target
/// mostly ahead or behind and gives **zero** for one due east or west, because the
/// guard then catches a divisor that should have been one. It was found by wiring
/// the AI state machine, whose arrival test believed every actor off to one side
/// had already been reached.
pub fn classic_contact_solution<T>(observer: Vector3, target: Vector3, trig: &T) -> ContactSolution
where
    T: ContactTrigonometry + ?Sized,
{
    let dx = target.x - observer.x;
    let dy = target.y - observer.y;
    let dz = target.z - observer.z;

    let horizontal_bearing = trig.polar_angle(dx, dz);
    let horizontal_distance = if dx.abs() <= dz.abs() {
        let t = trig.partner(horizontal_bearing + PARTNER_QUARTER_TURN);
        if t.abs() < CONTACT_DIVIDE_GUARD {
            0.0
        } else {
            dz / t
        }
    } else {
        let t = trig.partner(horizontal_bearing);
        if t.abs() < CONTACT_DIVIDE_GUARD {
            0.0
        } else {
            dx / t
        }
    };

    let elevation = trig.polar_angle(dy, horizontal_distance);
    let u = trig.partner(elevation + PARTNER_QUARTER_TURN);
    let slant_distance = if u.abs() < CONTACT_DIVIDE_GUARD {
        0.0
    } else {
        horizontal_distance / u
    };

    ContactSolution {
        horizontal_bearing,
        elevation,
        horizontal_distance,
        slant_distance,
    }
}

fn index_gate(index: i32, live_count: usize) -> Option<ContactReject> {
    if index < 0 {
        Some(ContactReject::NegativeIndex)
    } else if index as usize >= live_count {
        Some(ContactReject::IndexBeyondLiveCount)
    } else {
        None
    }
}

fn option_flag_gate(options: ContactOptions, flags: ContactFlags) -> Option<ContactReject> {
    if options.contains(ContactOptions::REQUIRE_OPTION_FLAG)
        && !flags.contains(ContactFlags::OPTION_REQUIRED)
    {
        Some(ContactReject::MissingOptionFlag)
    } else {
        None
    }
}

/// The player visibility gate, preserving its two-part evaluation order.
///
/// The bypass chain and the `0x0800` exclusion are separate tests, not two arms
/// of one branch, so a candidate carrying both `0x1000` and `0x0800` is still
/// rejected for the local player.
///
/// This gate belongs to the actor and static paths only. The marker validator
/// has no visibility gate and never reads the restriction-bypass latch.
pub fn player_visibility_gate(
    observer: ContactObserver,
    flags: ContactFlags,
) -> Option<ContactReject> {
    // The bypass chain is evaluated left to right: a nonzero bypass mode wins
    // first, then either eligibility bit, and only then does a local-player
    // observer restrict the candidate.
    let restricted = if observer.restriction_bypass_mode != 0
        || flags.intersects(ContactFlags::LOCAL_PLAYER_VISIBILITY_BYPASS)
    {
        false
    } else {
        observer.is_local_player
    };
    if restricted {
        return Some(ContactReject::PlayerVisibilityRestricted);
    }

    if flags.intersects(ContactFlags::LOCAL_PLAYER_EXCLUDED) && observer.is_local_player {
        return Some(ContactReject::PlayerVisibilityRestricted);
    }
    None
}

/// The range clamp used by actors and static objects. The boundary value
/// `175000.0` is accepted.
pub fn classic_range_clamp_accepts(
    flags: ContactFlags,
    slant_distance: f32,
    observer_is_local_player: bool,
) -> bool {
    flags.intersects(ContactFlags::LOCAL_PLAYER_CONTACT_UNCLAMPED)
        || slant_distance <= PLAYER_CONTACT_SLANT_LIMIT
        || !observer_is_local_player
}

/// The nearest-contact search uses the mirror comparison `limit < best`, so the
/// boundary value `175000.0` is accepted by this path too.
pub fn classic_nearest_contact_accepts(slant_distance: f32) -> bool {
    if PLAYER_CONTACT_SLANT_LIMIT < slant_distance {
        return false;
    }
    true
}

/// The marker ownership gate.
///
/// The ownership bit selects between two exclusive branches: an unowned marker
/// is rejected by option bit `0x100` and never compared against an owner
/// handle, while an owned marker is compared and never rejected by the option
/// bit alone. The owning-group comparison then applies to every marker.
fn marker_ownership_gate(
    observer: ContactObserver,
    candidate: &ContactCandidate,
    options: ContactOptions,
) -> Option<ContactReject> {
    if candidate.flags.intersects(ContactFlags::NETWORK_UPDATED) {
        if candidate.marker_owner_handle != observer.owner_handle() {
            return Some(ContactReject::MarkerOwnershipMismatch);
        }
    } else if options.contains(ContactOptions::REQUIRE_MARKER_OWNERSHIP) {
        return Some(ContactReject::MarkerOwnershipMismatch);
    }
    if candidate.owning_group_index != observer.group_index {
        return Some(ContactReject::MarkerOwnershipMismatch);
    }
    None
}

/// The family admission gate alone. It is the **third** gate in every
/// validator, not the last, so a candidate that is both option-excluded and
/// destroyed rejects with `-9`.
fn family_admission_gate(options: ContactOptions, family: TargetFamily) -> Option<ContactReject> {
    if options.admits(family) {
        None
    } else {
        Some(ContactReject::ExcludedByOptionOrAllegiance)
    }
}

/// The allegiance filters, which are separate from family admission and apply
/// to the actor and static paths only.
fn allegiance_gate(
    options: ContactOptions,
    allegiance: Option<ActorAllegiance>,
) -> Option<ContactReject> {
    match options.required_allegiance() {
        Some(required) if allegiance != Some(required) => {
            Some(ContactReject::ExcludedByOptionOrAllegiance)
        }
        _ => None,
    }
}

/// The actor state gate: `bypass == 0 && (flags & 0x0010) && observer is local`.
///
/// This is the only reader of bit `0x0010` on the contact path, and it exists on
/// the actor path alone.
fn actor_state_gate(observer: ContactObserver, flags: ContactFlags) -> Option<ContactReject> {
    if observer.restriction_bypass_mode == 0
        && flags.intersects(ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED)
        && observer.is_local_player
    {
        Some(ContactReject::InactiveDestroyedOrSelf)
    } else {
        None
    }
}

/// Navigation/mission marker validator.
///
/// The marker sequence is index, index, family mask, slot in use, the `0x10000`
/// flag requirement, then ownership. It has **no** bypass test, **no** `0x0800`
/// test, **no** allegiance filter, and **no** range clamp.
pub fn validate_marker_contact(
    observer: ContactObserver,
    candidate: &ContactCandidate,
    live_count: usize,
    options: ContactOptions,
) -> ContactVerdict {
    if let Some(reason) = index_gate(candidate.index, live_count) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = family_admission_gate(options, TargetFamily::NavigationMarker) {
        return ContactVerdict::Reject(reason);
    }
    if !candidate.in_use {
        return ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf);
    }
    if let Some(reason) = option_flag_gate(options, candidate.flags) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = marker_ownership_gate(observer, candidate, options) {
        return ContactVerdict::Reject(reason);
    }
    ContactVerdict::Accept
}

/// Live-actor validator.
///
/// The actor sequence is index, index, family mask, the `0x0010` state gate,
/// the `0x0006` lifecycle mask, the self test, the `0x10000` flag requirement,
/// the two allegiance filters, the bypass chain, the `0x0800` exclusion, the
/// world-presence query, and finally the range clamp.
pub fn validate_actor_contact(
    observer: ContactObserver,
    candidate: &ContactCandidate,
    live_count: usize,
    options: ContactOptions,
    world: &dyn ContactWorld,
) -> ContactVerdict {
    if let Some(reason) = index_gate(candidate.index, live_count) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = family_admission_gate(options, TargetFamily::Actor) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = actor_state_gate(observer, candidate.flags) {
        return ContactVerdict::Reject(reason);
    }
    if candidate
        .flags
        .intersects(ContactFlags::ACTOR_LIFECYCLE_REJECT)
        || candidate.is_observer_itself
    {
        return ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf);
    }
    if let Some(reason) = option_flag_gate(options, candidate.flags) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = allegiance_gate(options, candidate.allegiance) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = player_visibility_gate(observer, candidate.flags) {
        return ContactVerdict::Reject(reason);
    }
    if !world.actor_contact_present(candidate.index) {
        return ContactVerdict::Reject(ContactReject::WorldObjectAbsent);
    }
    if !classic_range_clamp_accepts(
        candidate.flags,
        candidate.slant_distance,
        observer.is_local_player,
    ) {
        return ContactVerdict::Reject(ContactReject::BeyondRangeClamp);
    }
    ContactVerdict::Accept
}

/// Static world-object validator.
///
/// The static sequence is index, index, family mask, the `0x0004` lifecycle
/// bit, the allegiance filters, the bypass chain, the `0x0800` exclusion, the
/// world-presence queries, and the range clamp. It has **no**
/// `0x10000`/`0x0040` gate and **no** `0x0010` gate.
pub fn validate_static_contact(
    observer: ContactObserver,
    candidate: &ContactCandidate,
    live_count: usize,
    options: ContactOptions,
    world: &dyn ContactWorld,
) -> ContactVerdict {
    if let Some(reason) = index_gate(candidate.index, live_count) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = family_admission_gate(options, TargetFamily::StaticWorldObject) {
        return ContactVerdict::Reject(reason);
    }
    if candidate
        .flags
        .intersects(ContactFlags::STATIC_LIFECYCLE_REJECT)
    {
        return ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf);
    }
    if let Some(reason) = allegiance_gate(options, candidate.allegiance) {
        return ContactVerdict::Reject(reason);
    }
    if let Some(reason) = player_visibility_gate(observer, candidate.flags) {
        return ContactVerdict::Reject(reason);
    }
    if !world.static_contact_present(candidate.index) {
        return ContactVerdict::Reject(ContactReject::WorldObjectAbsent);
    }
    if !classic_range_clamp_accepts(
        candidate.flags,
        candidate.slant_distance,
        observer.is_local_player,
    ) {
        return ContactVerdict::Reject(ContactReject::BeyondRangeClamp);
    }
    ContactVerdict::Accept
}

/// Dispatches to the validator for `family`.
pub fn validate_contact(
    family: TargetFamily,
    observer: ContactObserver,
    candidate: &ContactCandidate,
    live_count: usize,
    options: ContactOptions,
    world: &dyn ContactWorld,
) -> ContactVerdict {
    match family {
        TargetFamily::NavigationMarker => {
            validate_marker_contact(observer, candidate, live_count, options)
        }
        TargetFamily::Actor => {
            validate_actor_contact(observer, candidate, live_count, options, world)
        }
        TargetFamily::StaticWorldObject => {
            validate_static_contact(observer, candidate, live_count, options, world)
        }
    }
}

/// The identification state carried by every namespace member.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ContactIdentity {
    pub flags: ContactFlags,
    /// One bit per observing group. The store is 16 bits wide.
    pub identified_groups: u16,
}

/// `1 << (group_index & 0x1F)`, truncated to the 16-bit mask store.
///
/// Group indices of 16 and above therefore contribute no bit. See the
/// specification's bounded-uncertainty section.
pub const fn group_identification_bit(group_index: u32) -> u16 {
    (1u32 << (group_index & 0x1f)) as u16
}

impl ContactIdentity {
    pub const fn identified_by_group(self, group_index: u32) -> bool {
        let bit = group_identification_bit(group_index);
        bit != 0 && self.identified_groups & bit != 0
    }
}

/// The result code published to presentation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AcquisitionResult {
    #[default]
    NotResolved = 0,
    NewlyIdentified = 1,
    BeyondIdentificationRange = 2,
    AlreadyIdentified = 3,
}

impl AcquisitionResult {
    pub const fn legacy_code(self) -> i32 {
        self as i32
    }

    pub const fn from_legacy_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::NotResolved,
            1 => Self::NewlyIdentified,
            2 => Self::BeyondIdentificationRange,
            3 => Self::AlreadyIdentified,
            _ => return None,
        })
    }
}

/// Actor identification range. Identification uses the horizontal distance,
/// deliberately unlike the slant-based range clamp.
///
/// **`chassis_extent` is the authored `MGEO` field 6**, the collision sweep's
/// half-width — the actor arm of `0x10067668` follows the actor object's `+0x20`
/// to its movement object and reads the float at `+0xE1C`. It is *not* the
/// bounding-sphere radius the static arm's record field carries: the two families
/// share the `20,000` base and nothing else. See
/// `docs/behavior/sensor-contacts-and-target-lock.md`, *Identification*.
///
/// A caller with no extent in hand passes `0.0` and gets the bare base, a flat
/// 200 m. That is a degraded reading rather than the rule.
///
/// **What the field actually runs**, from `corpus_chassis`'s census over the
/// archive rather than from a table: class 1 — the Mechs — is `min=100
/// median=590 max=890`, so a Mech identifies between 201.0 m and 208.9 m. The
/// other classes author wider records: maxima of 4,000, 3,200, 1,500, 12,000 and
/// 3,200 for classes 2, 3, 4, 5 and 8. **This project builds none of those**, so
/// their contacts are the callers that really do pass `0.0` — up to 320 m of
/// recovered range read as 200 m. The stand-in is labelled at
/// `mercs_app::geometry::measure_actor_extents`.
pub fn classic_actor_identification_range(chassis_extent: f32) -> f32 {
    IDENTIFICATION_RANGE_BASE + chassis_extent
}

pub fn classic_actor_is_identifiable(horizontal_distance: f32, chassis_extent: f32) -> bool {
    horizontal_distance < classic_actor_identification_range(chassis_extent)
}

/// Static identification range. The recovered order adds in 32-bit integer
/// arithmetic first and converts afterwards; the wrapping add preserves the
/// legacy 32-bit behavior.
pub fn classic_static_identification_range(record_extent: i32) -> f32 {
    record_extent.wrapping_add(IDENTIFICATION_RANGE_BASE_INTEGER) as f32
}

pub fn classic_static_is_identifiable(horizontal_distance: f32, record_extent: i32) -> bool {
    horizontal_distance < classic_static_identification_range(record_extent)
}

pub fn classic_marker_is_identifiable(horizontal_distance: f32, marker_radius: f32) -> bool {
    horizontal_distance < marker_radius
}

/// The one-shot identification step.
///
/// On success the flag word gains bit `0x0020` and the mask gains the
/// observing group's bit. Repeating the check for an already identified group
/// makes no further state change.
pub fn classic_identify_contact(
    identity: &mut ContactIdentity,
    observer_group_index: u32,
    within_identification_range: bool,
) -> AcquisitionResult {
    if identity.identified_by_group(observer_group_index) {
        return AcquisitionResult::AlreadyIdentified;
    }
    if !within_identification_range {
        return AcquisitionResult::BeyondIdentificationRange;
    }
    identity.flags = identity.flags.union(ContactFlags::IDENTIFIED);
    identity.identified_groups |= group_identification_bit(observer_group_index);
    AcquisitionResult::NewlyIdentified
}

/// The result code is written only when the observer is the local player.
pub fn published_acquisition_result(
    result: AcquisitionResult,
    observer_is_local_player: bool,
) -> AcquisitionResult {
    if observer_is_local_player {
        result
    } else {
        AcquisitionResult::NotResolved
    }
}

pub const fn contact_family_bits(family: TargetFamily) -> u16 {
    match family {
        TargetFamily::NavigationMarker => 0x0100,
        TargetFamily::Actor => 0x0200,
        TargetFamily::StaticWorldObject => 0x0400,
    }
}

pub fn contact_target_handle(family: TargetFamily, slot: i32) -> TargetHandle {
    TargetHandle(contact_family_bits(family) | (slot as u16 & 0x00ff))
}

/// The ring order is actors, static objects, markers, actors.
pub const CONTACT_RING_ORDER: [TargetFamily; 3] = [
    TargetFamily::Actor,
    TargetFamily::StaticWorldObject,
    TargetFamily::NavigationMarker,
];

pub const fn next_ring_family(family: TargetFamily) -> TargetFamily {
    match family {
        TargetFamily::Actor => TargetFamily::StaticWorldObject,
        TargetFamily::StaticWorldObject => TargetFamily::NavigationMarker,
        TargetFamily::NavigationMarker => TargetFamily::Actor,
    }
}

pub const fn previous_ring_family(family: TargetFamily) -> TargetFamily {
    match family {
        TargetFamily::Actor => TargetFamily::NavigationMarker,
        TargetFamily::NavigationMarker => TargetFamily::StaticWorldObject,
        TargetFamily::StaticWorldObject => TargetFamily::Actor,
    }
}

/// The caller-supplied ring step. `Restart` is the recovered `0` step: the walk
/// begins again at the first actor and then continues forwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingStep {
    Forward,
    Backward,
    Restart,
}

impl RingStep {
    pub const fn from_legacy(step: i32) -> Option<Self> {
        Some(match step {
            1 => Self::Forward,
            -1 => Self::Backward,
            0 => Self::Restart,
            _ => return None,
        })
    }

    const fn slot_delta(self) -> i32 {
        match self {
            Self::Backward => -1,
            Self::Forward | Self::Restart => 1,
        }
    }
}

/// One position in the ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContactCursor {
    pub family: TargetFamily,
    pub slot: i32,
}

/// Live counts backing the ring's iteration bound and backwards wrap.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ContactRingLimits {
    pub actors: usize,
    pub statics: usize,
    pub markers: usize,
}

impl ContactRingLimits {
    pub const fn live_count(self, family: TargetFamily) -> usize {
        match family {
            TargetFamily::Actor => self.actors,
            TargetFamily::StaticWorldObject => self.statics,
            TargetFamily::NavigationMarker => self.markers,
        }
    }

    /// `actors + statics + markers + 3`.
    pub const fn iteration_bound(self) -> usize {
        self.actors + self.statics + self.markers + 3
    }
}

/// Walks the contact ring until a candidate is accepted or the bound is spent.
///
/// Reject code `-2` advances to the next family, `-1` wraps backwards to the
/// previous family's last slot, and every other reject advances by the step.
/// On exhaustion the returned handle carries the invalid bit `0x1000`.
pub fn classic_contact_ring_scan<F>(
    start: ContactCursor,
    step: RingStep,
    limits: ContactRingLimits,
    mut validate: F,
) -> TargetHandle
where
    F: FnMut(ContactCursor) -> ContactVerdict,
{
    let mut cursor = if step == RingStep::Restart {
        ContactCursor {
            family: TargetFamily::Actor,
            slot: 0,
        }
    } else {
        start
    };

    for _ in 0..limits.iteration_bound() {
        match validate(cursor) {
            ContactVerdict::Accept => return contact_target_handle(cursor.family, cursor.slot),
            ContactVerdict::Reject(ContactReject::IndexBeyondLiveCount) => {
                cursor = ContactCursor {
                    family: next_ring_family(cursor.family),
                    slot: 0,
                };
            }
            ContactVerdict::Reject(ContactReject::NegativeIndex) => {
                let family = previous_ring_family(cursor.family);
                cursor = ContactCursor {
                    family,
                    slot: limits.live_count(family) as i32 - 1,
                };
            }
            ContactVerdict::Reject(_) => {
                cursor.slot += step.slot_delta();
            }
        }
    }

    TargetHandle(TargetHandle::INVALID_FLAG)
}

/// Raised when a contact namespace has no representable slot left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContactTableFull {
    pub capacity: usize,
}

/// A fixed-capacity contact namespace. Insertion past the capacity fails rather
/// than growing the table or writing out of bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactTable<T> {
    capacity: usize,
    entries: Vec<T>,
}

impl<T> ContactTable<T> {
    pub fn with_capacity_limit(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Vec::new(),
        }
    }

    pub fn markers() -> Self {
        Self::with_capacity_limit(MARKER_TABLE_CAPACITY)
    }

    pub fn actors() -> Self {
        Self::with_capacity_limit(ACTOR_INDEX_LIMIT)
    }

    pub fn statics() -> Self {
        Self::with_capacity_limit(STATIC_TABLE_CAPACITY)
    }

    pub fn capacity_limit(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn push(&mut self, entry: T) -> Result<usize, ContactTableFull> {
        if self.entries.len() >= self.capacity {
            return Err(ContactTableFull {
                capacity: self.capacity,
            });
        }
        self.entries.push(entry);
        Ok(self.entries.len() - 1)
    }

    /// Take an entry out and **close the gap behind it**.
    ///
    /// The marker release `0x10066A07` is the one caller: it `memcpy`s every
    /// later record down one stride and decrements the count, so a slot is a
    /// position in a packed array rather than a reservation. That is why
    /// releasing a marker renumbers the ones above it and why the release has
    /// to walk every actor afterwards fixing handles up. See
    /// [`crate::world::World::release_temporary_marker`].
    ///
    /// Returns whether anything was removed.
    pub fn remove(&mut self, index: i32) -> bool {
        if index < 0 || index as usize >= self.entries.len() {
            return false;
        }
        self.entries.remove(index as usize);
        true
    }

    pub fn get(&self, index: i32) -> Option<&T> {
        if index < 0 {
            return None;
        }
        self.entries.get(index as usize)
    }

    pub fn get_mut(&mut self, index: i32) -> Option<&mut T> {
        if index < 0 {
            return None;
        }
        self.entries.get_mut(index as usize)
    }

    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.entries.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trigonometric host used only by the tests. It is intentionally a plain
    /// injected implementation, not part of the kernel.
    struct TestTrigonometry {
        partner: f32,
    }

    impl ContactTrigonometry for TestTrigonometry {
        fn polar_angle(&self, first: f32, second: f32) -> f32 {
            first.atan2(second)
        }

        fn partner(&self, _angle: f32) -> f32 {
            self.partner
        }
    }

    struct PresentWorld;

    impl ContactWorld for PresentWorld {
        fn actor_contact_present(&self, _slot: i32) -> bool {
            true
        }

        fn static_contact_present(&self, _slot: i32) -> bool {
            true
        }
    }

    struct AbsentWorld;

    impl ContactWorld for AbsentWorld {
        fn actor_contact_present(&self, _slot: i32) -> bool {
            false
        }

        fn static_contact_present(&self, _slot: i32) -> bool {
            false
        }
    }

    fn live_candidate() -> ContactCandidate {
        ContactCandidate {
            index: 0,
            flags: ContactFlags::NONE,
            in_use: true,
            is_observer_itself: false,
            allegiance: Some(ActorAllegiance::Opposing),
            slant_distance: 0.0,
            marker_owner_handle: 0,
            owning_group_index: 0,
        }
    }

    fn local_observer() -> ContactObserver {
        ContactObserver {
            actor_index: 0,
            group_index: 0,
            is_local_player: true,
            restriction_bypass_mode: 1,
        }
    }

    #[test]
    fn recovered_constants_keep_their_exact_bit_patterns() {
        assert_eq!(PLAYER_CONTACT_SLANT_LIMIT.to_bits(), 0x482a_e600);
        assert_eq!(IDENTIFICATION_RANGE_BASE.to_bits(), 0x469c_4000);
        assert_eq!(RUNTIME_MARKER_DEFAULT_RADIUS.to_bits(), 0x453b_8000);
        assert_eq!(CONTACT_DIVIDE_GUARD.to_bits(), 0x33d6_bf95);
        assert_eq!(PLAYER_CONTACT_SLANT_LIMIT, 175_000.0);
        assert_eq!(IDENTIFICATION_RANGE_BASE, 20_000.0);
        assert_eq!(RUNTIME_MARKER_DEFAULT_RADIUS, 3_000.0);
    }

    #[test]
    fn reject_reasons_round_trip_their_legacy_codes() {
        for code in -9..=-1 {
            let reason = ContactReject::from_legacy_code(code).expect("code is recovered");
            assert_eq!(reason.legacy_code(), code);
            assert_eq!(ContactVerdict::Reject(reason).legacy_code(), code);
        }
        assert_eq!(ContactVerdict::Accept.legacy_code(), 1);
        assert_eq!(ContactReject::from_legacy_code(-10), None);
        assert_eq!(ContactReject::from_legacy_code(1), None);
    }

    #[test]
    fn range_clamp_accepts_the_boundary_and_rejects_the_next_representable_value() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.slant_distance = PLAYER_CONTACT_SLANT_LIMIT;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );
        assert!(classic_nearest_contact_accepts(PLAYER_CONTACT_SLANT_LIMIT));

        let beyond = f32::from_bits(PLAYER_CONTACT_SLANT_LIMIT.to_bits() + 1);
        assert!(beyond > PLAYER_CONTACT_SLANT_LIMIT);
        candidate.slant_distance = beyond;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::BeyondRangeClamp)
        );
        assert!(!classic_nearest_contact_accepts(beyond));
    }

    #[test]
    fn range_clamp_is_bypassed_by_the_unclamped_flag_and_by_remote_observers() {
        let observer = local_observer();
        let beyond = f32::from_bits(PLAYER_CONTACT_SLANT_LIMIT.to_bits() + 1);

        let mut unclamped = live_candidate();
        unclamped.slant_distance = beyond;
        unclamped.flags = unclamped
            .flags
            .union(ContactFlags::LOCAL_PLAYER_CONTACT_UNCLAMPED);
        assert_eq!(
            validate_actor_contact(
                observer,
                &unclamped,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );

        let mut remote_observer = observer;
        remote_observer.is_local_player = false;
        let mut candidate = live_candidate();
        candidate.slant_distance = beyond;
        assert_eq!(
            validate_actor_contact(
                remote_observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );
    }

    #[test]
    fn actor_identification_uses_a_strict_horizontal_threshold() {
        let extent = 500.0_f32;
        let boundary = classic_actor_identification_range(extent);
        assert_eq!(boundary, IDENTIFICATION_RANGE_BASE + extent);
        assert!(!classic_actor_is_identifiable(boundary, extent));

        let mut identity = ContactIdentity::default();
        assert_eq!(
            classic_identify_contact(
                &mut identity,
                3,
                classic_actor_is_identifiable(boundary, extent)
            ),
            AcquisitionResult::BeyondIdentificationRange
        );
        assert_eq!(identity, ContactIdentity::default());

        let inside = f32::from_bits(boundary.to_bits() - 1);
        assert!(classic_actor_is_identifiable(inside, extent));
        assert_eq!(
            classic_identify_contact(
                &mut identity,
                3,
                classic_actor_is_identifiable(inside, extent)
            ),
            AcquisitionResult::NewlyIdentified
        );
        assert!(identity.flags.contains(ContactFlags::IDENTIFIED));
        assert_eq!(identity.identified_groups, 0b1000);

        let after_first = identity;
        assert_eq!(
            classic_identify_contact(
                &mut identity,
                3,
                classic_actor_is_identifiable(inside, extent)
            ),
            AcquisitionResult::AlreadyIdentified
        );
        assert_eq!(identity, after_first);
    }

    #[test]
    fn static_identification_uses_the_documented_integer_then_convert_order() {
        // Realistic extents are unaffected by the ordering.
        for extent in [0, 1, 250, 6_000, 40_000, 1_000_000] {
            assert_eq!(
                classic_static_identification_range(extent),
                extent as f32 + IDENTIFICATION_RANGE_BASE
            );
        }

        // Far above any realistic authored value the two orderings diverge.
        // This asserts the documented order, not a gameplay difference.
        let extent = 536_870_913_i32;
        let documented = classic_static_identification_range(extent);
        let alternative = extent as f32 + IDENTIFICATION_RANGE_BASE;
        assert_ne!(documented.to_bits(), alternative.to_bits());
        assert_eq!(documented.to_bits(), 0x4e00_0139);
        assert_eq!(alternative.to_bits(), 0x4e00_0138);

        assert!(classic_static_is_identifiable(19_999.0, 0));
        assert!(!classic_static_is_identifiable(20_000.0, 0));
        assert!(classic_marker_is_identifiable(
            2_999.0,
            RUNTIME_MARKER_DEFAULT_RADIUS
        ));
        assert!(!classic_marker_is_identifiable(
            RUNTIME_MARKER_DEFAULT_RADIUS,
            RUNTIME_MARKER_DEFAULT_RADIUS
        ));
    }

    #[test]
    fn identified_mask_is_per_group_and_sets_the_shared_flag_once() {
        let mut identity = ContactIdentity::default();
        assert_eq!(
            classic_identify_contact(&mut identity, 3, true),
            AcquisitionResult::NewlyIdentified
        );
        assert_eq!(identity.identified_groups, 1 << 3);
        assert!(identity.identified_by_group(3));
        assert!(!identity.identified_by_group(4));

        let flags_after_first = identity.flags;
        assert_eq!(
            classic_identify_contact(&mut identity, 4, true),
            AcquisitionResult::NewlyIdentified
        );
        assert_eq!(identity.flags, flags_after_first);
        assert_eq!(identity.identified_groups, (1 << 3) | (1 << 4));
    }

    #[test]
    fn group_indices_above_fifteen_are_lost_by_the_sixteen_bit_mask() {
        assert_eq!(group_identification_bit(15), 0x8000);
        assert_eq!(group_identification_bit(16), 0);
        assert_eq!(group_identification_bit(31), 0);
        assert_eq!(group_identification_bit(32), 1);

        let mut identity = ContactIdentity::default();
        assert_eq!(
            classic_identify_contact(&mut identity, 16, true),
            AcquisitionResult::NewlyIdentified
        );
        assert_eq!(identity.identified_groups, 0);
        assert!(!identity.identified_by_group(16));
    }

    #[test]
    fn acquisition_result_is_published_only_to_the_local_player() {
        assert_eq!(
            published_acquisition_result(AcquisitionResult::NewlyIdentified, true),
            AcquisitionResult::NewlyIdentified
        );
        assert_eq!(
            published_acquisition_result(AcquisitionResult::NewlyIdentified, false),
            AcquisitionResult::NotResolved
        );
        assert_eq!(AcquisitionResult::AlreadyIdentified.legacy_code(), 3);
        assert_eq!(
            AcquisitionResult::from_legacy_code(2),
            Some(AcquisitionResult::BeyondIdentificationRange)
        );
        assert_eq!(AcquisitionResult::from_legacy_code(4), None);
    }

    #[test]
    fn contact_solution_guards_a_tiny_trigonometric_partner_to_zero() {
        let observer = Vector3::default();
        let target = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1_000.0,
        };
        let guarded = classic_contact_solution(
            observer,
            target,
            &TestTrigonometry {
                partner: f32::from_bits(CONTACT_DIVIDE_GUARD.to_bits() - 1),
            },
        );
        assert_eq!(guarded.horizontal_distance, 0.0);
        assert_eq!(guarded.slant_distance, 0.0);
        assert!(guarded.slant_distance.is_finite());

        // The guard is strict, so the constant itself still divides.
        let at_guard = classic_contact_solution(
            observer,
            target,
            &TestTrigonometry {
                partner: CONTACT_DIVIDE_GUARD,
            },
        );
        assert!(at_guard.horizontal_distance.is_finite());
        assert_eq!(at_guard.horizontal_distance, 1_000.0 / CONTACT_DIVIDE_GUARD);
    }

    #[test]
    fn contact_solution_selects_the_component_by_magnitude() {
        let trig = TestTrigonometry { partner: 0.5 };
        let along_z = classic_contact_solution(
            Vector3::default(),
            Vector3 {
                x: 1.0,
                y: 0.0,
                z: 4.0,
            },
            &trig,
        );
        assert_eq!(along_z.horizontal_distance, 8.0);
        assert_eq!(along_z.slant_distance, 16.0);

        let along_x = classic_contact_solution(
            Vector3::default(),
            Vector3 {
                x: 4.0,
                y: 0.0,
                z: 1.0,
            },
            &trig,
        );
        assert_eq!(along_x.horizontal_distance, 8.0);
    }

    #[test]
    fn player_gate_bypass_beats_a_missing_eligibility_flag() {
        let mut observer = local_observer();
        observer.restriction_bypass_mode = 0;
        let plain = ContactFlags::NONE;
        assert_eq!(
            player_visibility_gate(observer, plain),
            Some(ContactReject::PlayerVisibilityRestricted)
        );

        observer.restriction_bypass_mode = 1;
        assert_eq!(player_visibility_gate(observer, plain), None);

        observer.restriction_bypass_mode = 0;
        assert_eq!(
            player_visibility_gate(observer, plain.union(ContactFlags::LOCAL_PLAYER_CONTACT)),
            None
        );
        assert_eq!(
            player_visibility_gate(
                observer,
                plain.union(ContactFlags::LOCAL_PLAYER_CONTACT_UNCLAMPED)
            ),
            None
        );
    }

    #[test]
    fn excluded_flag_rejects_even_alongside_the_unclamped_eligibility_flag() {
        let mut observer = local_observer();
        observer.restriction_bypass_mode = 0;
        let flags =
            ContactFlags::LOCAL_PLAYER_CONTACT_UNCLAMPED.union(ContactFlags::LOCAL_PLAYER_EXCLUDED);
        assert_eq!(
            player_visibility_gate(observer, flags),
            Some(ContactReject::PlayerVisibilityRestricted)
        );

        // Even the bypass mode does not suppress the separate exclusion test.
        observer.restriction_bypass_mode = 1;
        assert_eq!(
            player_visibility_gate(observer, flags),
            Some(ContactReject::PlayerVisibilityRestricted)
        );
    }

    #[test]
    fn a_non_local_observer_is_never_visibility_restricted() {
        let observer = ContactObserver {
            actor_index: 2,
            group_index: 0,
            is_local_player: false,
            restriction_bypass_mode: 0,
        };
        assert_eq!(player_visibility_gate(observer, ContactFlags::NONE), None);
        assert_eq!(
            player_visibility_gate(observer, ContactFlags::LOCAL_PLAYER_EXCLUDED),
            None
        );
    }

    #[test]
    fn option_masks_admit_only_their_own_family() {
        for (options, expected) in [
            (
                ContactOptions::MARKERS,
                [true, false, false], // marker, actor, static
            ),
            (ContactOptions::ACTORS, [false, true, false]),
            (ContactOptions::STATICS, [false, false, true]),
            (ContactOptions::ACTORS_AND_STATICS, [false, true, true]),
            (ContactOptions::MARKERS_OWNED_ONLY, [true, false, false]),
            (
                ContactOptions::ACTORS_AND_STATICS_REQUIRING_FLAG,
                [false, true, true],
            ),
            (ContactOptions::PLAYER_ALIGNED_ONLY, [false, true, true]),
            (ContactOptions::OPPOSING_ONLY, [false, true, true]),
        ] {
            assert_eq!(
                options.admits(TargetFamily::NavigationMarker),
                expected[0],
                "markers under {:#x}",
                options.0
            );
            assert_eq!(
                options.admits(TargetFamily::Actor),
                expected[1],
                "actors under {:#x}",
                options.0
            );
            assert_eq!(
                options.admits(TargetFamily::StaticWorldObject),
                expected[2],
                "statics under {:#x}",
                options.0
            );
        }
    }

    #[test]
    fn allegiance_option_bits_filter_candidates() {
        let observer = local_observer();
        let mut opposing = live_candidate();
        opposing.allegiance = Some(ActorAllegiance::Opposing);
        let mut aligned = live_candidate();
        aligned.allegiance = Some(ActorAllegiance::PlayerAligned);
        let mut neutral = live_candidate();
        neutral.allegiance = Some(ActorAllegiance::Neutral);

        let opposing_only = ContactOptions::OPPOSING_ONLY;
        assert_eq!(
            validate_actor_contact(observer, &opposing, 4, opposing_only, &PresentWorld),
            ContactVerdict::Accept
        );
        assert_eq!(
            validate_actor_contact(observer, &aligned, 4, opposing_only, &PresentWorld),
            ContactVerdict::Reject(ContactReject::ExcludedByOptionOrAllegiance)
        );
        assert_eq!(
            validate_actor_contact(observer, &neutral, 4, opposing_only, &PresentWorld),
            ContactVerdict::Reject(ContactReject::ExcludedByOptionOrAllegiance)
        );

        let aligned_only = ContactOptions::PLAYER_ALIGNED_ONLY;
        assert_eq!(
            validate_actor_contact(observer, &aligned, 4, aligned_only, &PresentWorld),
            ContactVerdict::Accept
        );
        assert_eq!(
            validate_actor_contact(observer, &opposing, 4, aligned_only, &PresentWorld),
            ContactVerdict::Reject(ContactReject::ExcludedByOptionOrAllegiance)
        );
    }

    #[test]
    fn option_bit_ten_thousand_requires_the_candidate_flag() {
        let observer = local_observer();
        let plain = live_candidate();
        let options = ContactOptions::ACTORS_AND_STATICS_REQUIRING_FLAG;
        assert_eq!(
            validate_actor_contact(observer, &plain, 4, options, &PresentWorld),
            ContactVerdict::Reject(ContactReject::MissingOptionFlag)
        );

        let mut flagged = plain;
        flagged.flags = flagged.flags.union(ContactFlags::OPTION_REQUIRED);
        assert_eq!(
            validate_actor_contact(observer, &flagged, 4, options, &PresentWorld),
            ContactVerdict::Accept
        );
    }

    /// The `0x10000` requirement belongs to the actor and marker paths. The
    /// static validator has no such gate, so the same option word admits a
    /// static contact that lacks flag `0x0040` while rejecting an actor.
    #[test]
    fn the_option_flag_requirement_skips_the_static_path() {
        let observer = local_observer();
        let candidate = live_candidate();
        let options = ContactOptions::ACTORS_AND_STATICS_REQUIRING_FLAG;
        assert!(!candidate.flags.contains(ContactFlags::OPTION_REQUIRED));

        assert_eq!(
            validate_static_contact(observer, &candidate, 4, options, &PresentWorld),
            ContactVerdict::Accept
        );
        assert_eq!(
            validate_actor_contact(observer, &candidate, 4, options, &PresentWorld).legacy_code(),
            -4
        );
    }

    /// Gate 4 of the actor sequence. It was absent from the earlier kernel.
    #[test]
    fn the_actor_state_bit_restricts_only_an_unlatched_local_player() {
        let mut candidate = live_candidate();
        candidate.flags = ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED;

        let mut observer = local_observer();
        observer.restriction_bypass_mode = 0;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
        );

        // The bypass latch suppresses the gate.
        observer.restriction_bypass_mode = 1;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );

        // So does a non-local observer, latch or not.
        let mut remote = observer;
        remote.is_local_player = false;
        remote.restriction_bypass_mode = 0;
        assert_eq!(
            validate_actor_contact(remote, &candidate, 4, ContactOptions::ACTORS, &PresentWorld),
            ContactVerdict::Accept
        );

        // The bit is actor-only: neither other family consults it.
        let mut marker = candidate;
        marker.allegiance = None;
        assert_eq!(
            validate_marker_contact(
                ContactObserver {
                    restriction_bypass_mode: 0,
                    ..local_observer()
                },
                &marker,
                4,
                ContactOptions::MARKERS
            ),
            ContactVerdict::Accept
        );
        assert_eq!(
            validate_static_contact(
                ContactObserver {
                    restriction_bypass_mode: 1,
                    ..local_observer()
                },
                &candidate,
                4,
                ContactOptions::STATICS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );
    }

    /// The family option mask is the third gate, ahead of every flag test, so a
    /// candidate that is both option-excluded and destroyed reports `-9`.
    #[test]
    fn the_family_option_mask_is_tested_before_the_lifecycle_flags() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.flags = ContactFlags::DESTRUCTION_A.union(ContactFlags::DESTRUCTION_B);

        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::MARKERS,
                &PresentWorld
            )
            .legacy_code(),
            -9
        );
        assert_eq!(
            validate_static_contact(
                observer,
                &candidate,
                4,
                ContactOptions::MARKERS,
                &PresentWorld
            )
            .legacy_code(),
            -9
        );

        // Under an admitting option word the same candidate reports `-3`.
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            )
            .legacy_code(),
            -3
        );
    }

    /// Actors consult a world-presence query too, and it precedes the range
    /// clamp.
    #[test]
    fn actors_are_rejected_by_the_world_presence_query() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.slant_distance = f32::from_bits(PLAYER_CONTACT_SLANT_LIMIT.to_bits() + 1);
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &AbsentWorld
            ),
            ContactVerdict::Reject(ContactReject::WorldObjectAbsent)
        );
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::BeyondRangeClamp)
        );
    }

    /// The marker path has no bypass test, no `0x0800` test and no range clamp.
    #[test]
    fn markers_skip_the_visibility_gate_and_the_range_clamp() {
        let observer = ContactObserver {
            actor_index: 0,
            group_index: 0,
            is_local_player: true,
            restriction_bypass_mode: 0,
        };
        let mut marker = live_candidate();
        marker.allegiance = None;
        marker.flags = ContactFlags::LOCAL_PLAYER_EXCLUDED;
        marker.slant_distance = f32::from_bits(PLAYER_CONTACT_SLANT_LIMIT.to_bits() + 1);
        assert_eq!(
            validate_marker_contact(observer, &marker, 4, ContactOptions::MARKERS),
            ContactVerdict::Accept
        );

        // The same flags and distance reject on the actor path.
        assert_eq!(
            validate_actor_contact(observer, &marker, 4, ContactOptions::ACTORS, &PresentWorld),
            ContactVerdict::Reject(ContactReject::PlayerVisibilityRestricted)
        );
    }

    /// Option bit `0x100` restricts a marker cycle to markers the observer
    /// owns, rejecting any marker whose ownership bit `0x0001` is clear.
    #[test]
    fn option_bit_one_hundred_requires_marker_ownership() {
        let observer = local_observer();
        let mut unowned = live_candidate();
        unowned.allegiance = None;
        assert!(!unowned.flags.contains(ContactFlags::NETWORK_UPDATED));

        assert_eq!(
            validate_marker_contact(observer, &unowned, 4, ContactOptions::MARKERS_OWNED_ONLY),
            ContactVerdict::Reject(ContactReject::MarkerOwnershipMismatch)
        );
        assert_eq!(
            validate_marker_contact(observer, &unowned, 4, ContactOptions::MARKERS),
            ContactVerdict::Accept
        );

        // An owned marker is compared against the owner handle instead, and the
        // option bit alone never rejects it.
        let mut owned = unowned;
        owned.flags = ContactFlags::NETWORK_UPDATED;
        owned.marker_owner_handle = observer.owner_handle();
        assert_eq!(
            validate_marker_contact(observer, &owned, 4, ContactOptions::MARKERS_OWNED_ONLY),
            ContactVerdict::Accept
        );
    }

    /// The reset preserves the authored eligibility bits, which is the only way
    /// `0x0400` and `0x0800` survive a mission.
    #[test]
    fn the_actor_reset_preserves_the_authored_eligibility_bits() {
        assert_eq!(ContactFlags::ACTOR_RESET_PRESERVE.0, 0xbff8);
        let before = ContactFlags(0x0c34);
        let after = classic_actor_flag_reset(before);

        assert!(after.contains(ContactFlags::LOCAL_PLAYER_CONTACT));
        assert!(after.contains(ContactFlags::LOCAL_PLAYER_EXCLUDED));
        assert!(after.contains(ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED));
        assert!(!after.intersects(ContactFlags(0x0007)));
        assert!(!after.intersects(ContactFlags::ACTOR_MULTIPLAYER_SLOT));
        assert_eq!(after, ContactFlags(0x0c30));

        // A zeroed word gains only the state bit; the reset never invents
        // eligibility.
        assert_eq!(
            classic_actor_flag_reset(ContactFlags::NONE),
            ContactFlags::ACTOR_DORMANT_OR_CONSTRUCTED
        );
    }

    #[test]
    fn actor_and_static_validators_use_different_lifecycle_masks() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.flags = candidate.flags.union(ContactFlags::DESTRUCTION_A);
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
        );
        assert_eq!(
            validate_static_contact(
                observer,
                &candidate,
                4,
                ContactOptions::STATICS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );

        let mut both = candidate;
        both.flags = both.flags.union(ContactFlags::DESTRUCTION_B);
        assert_eq!(
            validate_static_contact(observer, &both, 4, ContactOptions::STATICS, &PresentWorld),
            ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
        );

        let mut itself = live_candidate();
        itself.is_observer_itself = true;
        assert_eq!(
            validate_actor_contact(observer, &itself, 4, ContactOptions::ACTORS, &PresentWorld),
            ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
        );
    }

    #[test]
    fn index_gates_precede_every_other_rule() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.index = -1;
        candidate.in_use = false;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::NegativeIndex)
        );

        candidate.index = 4;
        assert_eq!(
            validate_actor_contact(
                observer,
                &candidate,
                4,
                ContactOptions::ACTORS,
                &PresentWorld
            ),
            ContactVerdict::Reject(ContactReject::IndexBeyondLiveCount)
        );
    }

    #[test]
    fn static_contacts_consult_the_injected_world_query() {
        let observer = local_observer();
        let candidate = live_candidate();
        assert_eq!(
            validate_static_contact(
                observer,
                &candidate,
                4,
                ContactOptions::STATICS,
                &PresentWorld
            ),
            ContactVerdict::Accept
        );
        assert_eq!(
            validate_static_contact(
                observer,
                &candidate,
                4,
                ContactOptions::STATICS,
                &AbsentWorld
            ),
            ContactVerdict::Reject(ContactReject::WorldObjectAbsent)
        );
    }

    #[test]
    fn marker_ownership_requires_the_owner_handle_and_the_owning_group() {
        let observer = ContactObserver {
            actor_index: 7,
            group_index: 2,
            is_local_player: true,
            restriction_bypass_mode: 1,
        };
        let mut marker = live_candidate();
        marker.allegiance = None;
        marker.owning_group_index = 2;
        marker.flags = ContactFlags::NETWORK_UPDATED;
        marker.marker_owner_handle = observer.owner_handle();
        assert_eq!(observer.owner_handle(), 0x0207);
        assert_eq!(
            validate_marker_contact(observer, &marker, 4, ContactOptions::MARKERS),
            ContactVerdict::Accept
        );

        let mut wrong_owner = marker;
        wrong_owner.marker_owner_handle = 0x0208;
        assert_eq!(
            validate_marker_contact(observer, &wrong_owner, 4, ContactOptions::MARKERS),
            ContactVerdict::Reject(ContactReject::MarkerOwnershipMismatch)
        );

        // The owner field is only consulted when marker bit 0 is set.
        let mut unowned = wrong_owner;
        unowned.flags = unowned.flags.without(ContactFlags::NETWORK_UPDATED);
        assert_eq!(
            validate_marker_contact(observer, &unowned, 4, ContactOptions::MARKERS),
            ContactVerdict::Accept
        );

        // A mismatched owning group rejects even in range.
        let mut wrong_group = marker;
        wrong_group.owning_group_index = 3;
        wrong_group.slant_distance = 0.0;
        assert_eq!(
            validate_marker_contact(observer, &wrong_group, 4, ContactOptions::MARKERS)
                .legacy_code(),
            -6
        );
    }

    #[test]
    fn ring_families_advance_forwards_and_wrap_backwards() {
        assert_eq!(
            CONTACT_RING_ORDER,
            [
                TargetFamily::Actor,
                TargetFamily::StaticWorldObject,
                TargetFamily::NavigationMarker
            ]
        );
        assert_eq!(
            next_ring_family(TargetFamily::Actor),
            TargetFamily::StaticWorldObject
        );
        assert_eq!(
            next_ring_family(TargetFamily::StaticWorldObject),
            TargetFamily::NavigationMarker
        );
        assert_eq!(
            next_ring_family(TargetFamily::NavigationMarker),
            TargetFamily::Actor
        );
        assert_eq!(
            previous_ring_family(TargetFamily::Actor),
            TargetFamily::NavigationMarker
        );
        assert_eq!(
            previous_ring_family(TargetFamily::NavigationMarker),
            TargetFamily::StaticWorldObject
        );
        assert_eq!(
            previous_ring_family(TargetFamily::StaticWorldObject),
            TargetFamily::Actor
        );
        assert_eq!(RingStep::from_legacy(1), Some(RingStep::Forward));
        assert_eq!(RingStep::from_legacy(-1), Some(RingStep::Backward));
        assert_eq!(RingStep::from_legacy(0), Some(RingStep::Restart));
        assert_eq!(RingStep::from_legacy(2), None);
    }

    fn recording_scan(
        start: ContactCursor,
        step: RingStep,
        limits: ContactRingLimits,
        accept: Option<ContactCursor>,
    ) -> (TargetHandle, Vec<ContactCursor>) {
        let mut visited = Vec::new();
        let handle = classic_contact_ring_scan(start, step, limits, |cursor| {
            visited.push(cursor);
            if Some(cursor) == accept {
                return ContactVerdict::Accept;
            }
            if cursor.slot < 0 {
                return ContactVerdict::Reject(ContactReject::NegativeIndex);
            }
            if cursor.slot as usize >= limits.live_count(cursor.family) {
                return ContactVerdict::Reject(ContactReject::IndexBeyondLiveCount);
            }
            ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
        });
        (handle, visited)
    }

    #[test]
    fn forward_step_from_the_last_actor_advances_into_static_objects() {
        let limits = ContactRingLimits {
            actors: 3,
            statics: 2,
            markers: 2,
        };
        let (handle, visited) = recording_scan(
            ContactCursor {
                family: TargetFamily::Actor,
                slot: 2,
            },
            RingStep::Forward,
            limits,
            Some(ContactCursor {
                family: TargetFamily::StaticWorldObject,
                slot: 0,
            }),
        );
        assert_eq!(
            visited,
            vec![
                ContactCursor {
                    family: TargetFamily::Actor,
                    slot: 2
                },
                ContactCursor {
                    family: TargetFamily::Actor,
                    slot: 3
                },
                ContactCursor {
                    family: TargetFamily::StaticWorldObject,
                    slot: 0
                },
            ]
        );
        assert_eq!(handle, TargetHandle(0x0400));
        assert!(!handle.is_invalid());
    }

    #[test]
    fn backward_step_from_the_first_actor_wraps_into_markers() {
        let limits = ContactRingLimits {
            actors: 3,
            statics: 2,
            markers: 2,
        };
        let (handle, visited) = recording_scan(
            ContactCursor {
                family: TargetFamily::Actor,
                slot: 0,
            },
            RingStep::Backward,
            limits,
            Some(ContactCursor {
                family: TargetFamily::NavigationMarker,
                slot: 1,
            }),
        );
        assert_eq!(
            visited,
            vec![
                ContactCursor {
                    family: TargetFamily::Actor,
                    slot: 0
                },
                ContactCursor {
                    family: TargetFamily::Actor,
                    slot: -1
                },
                ContactCursor {
                    family: TargetFamily::NavigationMarker,
                    slot: 1
                },
            ]
        );
        assert_eq!(handle, TargetHandle(0x0101));
    }

    #[test]
    fn a_restart_step_begins_again_at_the_first_actor() {
        let limits = ContactRingLimits {
            actors: 3,
            statics: 2,
            markers: 2,
        };
        let (_, visited) = recording_scan(
            ContactCursor {
                family: TargetFamily::NavigationMarker,
                slot: 1,
            },
            RingStep::Restart,
            limits,
            Some(ContactCursor {
                family: TargetFamily::Actor,
                slot: 0,
            }),
        );
        assert_eq!(
            visited,
            vec![ContactCursor {
                family: TargetFamily::Actor,
                slot: 0
            }]
        );
    }

    #[test]
    fn an_all_rejecting_ring_terminates_and_sets_the_invalid_bit() {
        let limits = ContactRingLimits {
            actors: 3,
            statics: 2,
            markers: 2,
        };
        assert_eq!(limits.iteration_bound(), 10);
        let mut visits = 0usize;
        let handle = classic_contact_ring_scan(
            ContactCursor {
                family: TargetFamily::Actor,
                slot: 0,
            },
            RingStep::Forward,
            limits,
            |cursor| {
                visits += 1;
                if cursor.slot < 0 {
                    ContactVerdict::Reject(ContactReject::NegativeIndex)
                } else if cursor.slot as usize >= limits.live_count(cursor.family) {
                    ContactVerdict::Reject(ContactReject::IndexBeyondLiveCount)
                } else {
                    ContactVerdict::Reject(ContactReject::InactiveDestroyedOrSelf)
                }
            },
        );
        assert_eq!(visits, limits.iteration_bound());
        assert!(handle.is_invalid());
        assert_eq!(handle, TargetHandle(TargetHandle::INVALID_FLAG));
    }

    #[test]
    fn contact_tables_reject_insertion_past_their_fixed_capacity() {
        let mut markers = ContactTable::markers();
        assert_eq!(markers.capacity_limit(), MARKER_TABLE_CAPACITY);
        assert!(markers.is_empty());
        for slot in 0..MARKER_TABLE_CAPACITY {
            assert_eq!(markers.push(ContactIdentity::default()), Ok(slot));
        }
        assert_eq!(markers.len(), 128);
        assert_eq!(
            markers.push(ContactIdentity::default()),
            Err(ContactTableFull {
                capacity: MARKER_TABLE_CAPACITY
            })
        );
        assert_eq!(markers.len(), 128);
        assert!(markers.get(128).is_none());
        assert!(markers.get(-1).is_none());

        let mut statics: ContactTable<ContactIdentity> = ContactTable::statics();
        assert_eq!(statics.capacity_limit(), STATIC_TABLE_CAPACITY);
        for _ in 0..STATIC_TABLE_CAPACITY {
            assert!(statics.push(ContactIdentity::default()).is_ok());
        }
        assert_eq!(
            statics.push(ContactIdentity::default()),
            Err(ContactTableFull {
                capacity: STATIC_TABLE_CAPACITY
            })
        );
        assert_eq!(statics.len(), 254);
        assert!(statics.get(254).is_none());

        let actors: ContactTable<ContactIdentity> = ContactTable::actors();
        assert_eq!(actors.capacity_limit(), ACTOR_INDEX_LIMIT);
        assert_eq!(actors.iter().count(), 0);
    }

    #[test]
    fn record_strides_and_family_bits_match_the_runtime_handle_encoding() {
        assert_eq!(MARKER_RECORD_STRIDE, 0x54);
        assert_eq!(STATIC_RECORD_STRIDE, 0x40);
        assert_eq!(
            contact_family_bits(TargetFamily::NavigationMarker),
            TargetHandle(0x0100).0
        );
        assert_eq!(
            contact_target_handle(TargetFamily::Actor, 0x3a).family(),
            Some(TargetFamily::Actor)
        );
        assert_eq!(
            contact_target_handle(TargetFamily::Actor, 0x3a).slot(),
            0x3a
        );
        assert_eq!(
            contact_target_handle(TargetFamily::StaticWorldObject, 253),
            TargetHandle(0x04fd)
        );
    }

    #[test]
    fn dispatching_by_family_matches_the_per_family_validators() {
        let observer = local_observer();
        let mut candidate = live_candidate();
        candidate.allegiance = None;
        candidate.owning_group_index = observer.group_index;
        for (family, options) in [
            (TargetFamily::NavigationMarker, ContactOptions::MARKERS),
            (TargetFamily::Actor, ContactOptions::ACTORS),
            (TargetFamily::StaticWorldObject, ContactOptions::STATICS),
        ] {
            assert_eq!(
                validate_contact(family, observer, &candidate, 4, options, &PresentWorld),
                ContactVerdict::Accept,
                "{family:?}"
            );
            assert_eq!(
                validate_contact(
                    family,
                    observer,
                    &candidate,
                    4,
                    ContactOptions(0),
                    &PresentWorld
                ),
                ContactVerdict::Accept,
                "{family:?} under an empty option word"
            );
        }
    }
}
