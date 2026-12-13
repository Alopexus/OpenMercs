//! The instantiated world the AI kernels ask.
//!
//! Every other module in this crate is a rule with its world injected. This one
//! is the world: three namespaces of objects, the handles that name them, and
//! the resolution that turns a handle into a distance.
//!
//! It is **assembly, not recovery**. Every rule it uses is already recovered and
//! lives elsewhere — the contact solution and the three validators in
//! [`crate::sensors`], the candidate relationships in [`crate::ai`], the searches
//! in [`crate::acquisition`]. What is new here is only that they now have real
//! tables to run against.
//!
//! Nothing here decodes an archive. A caller instantiates the tables from
//! whatever source it has, which is why `mercs-assets` owns that bridge and this
//! module takes plain values.

use crate::acquisition::{AcquisitionWorld, Caller, Peer};
use crate::ai::{ActorAllegiance, AiTargetSelector, TargetFamily, TargetHandle};
use crate::formation::GROUP_CAPACITY;
use crate::movement::Vector3;
use crate::player_threat::PlayerThreats;
use crate::sensors::{
    ContactCandidate, ContactFlags, ContactObserver, ContactOptions, ContactSolution, ContactTable,
    ContactTableFull, ContactTrigonometry, ContactVerdict, ContactWorld, classic_contact_solution,
    validate_contact,
};

/// The option word the AI's own resolver passes.
///
/// Zero. It admits every family and demands no flag and no allegiance, so the
/// AI path reaches only the gates that are properties of the candidate itself.
/// The player's reticle and cycle paths build richer words; this one does not.
pub const AI_RESOLVER_OPTIONS: ContactOptions = ContactOptions(0);

/// How many bytes of a marker's name the loader keeps.
///
/// `0x10072B4C` copies `0x15` bytes from the `NAVP` record's `+0x24` to the
/// marker's `+0x28` and then forces a terminator at `+0x3D`, so twenty
/// characters is the longest name that survives whole. That is longer than
/// the readout drew before, and it is why `TARGET_NAME` is this figure.
pub const MARKER_NAME: usize = 0x15;

/// The radius a temporary marker opens with, `0x453B8000` at `0x100669C9`.
///
/// It is also the preferred distance anything driving at the marker tapers to,
/// because [`World::marker_radius`] is what the pursuit driver asks — so an
/// actor walking its own planted cross stops three thousand units short of each
/// point rather than standing on it.
pub const TEMPORARY_MARKER_RADIUS: f32 = 3_000.0;

/// The flag word a temporary marker opens with, `0x401` at `0x100669A1`.
///
/// Bit 0 is the ownership discriminator, and `0x0400` is
/// [`ContactFlags::LOCAL_PLAYER_CONTACT`]. That bit's own note records it as
/// authored in two chunk families and ORed in **nowhere** in the simulation
/// module; the marker allocator is the exception, and it is the only one.
pub const TEMPORARY_MARKER_FLAGS: ContactFlags =
    ContactFlags(ContactFlags::NETWORK_UPDATED.0 | ContactFlags::LOCAL_PLAYER_CONTACT.0);

/// The one name byte the allocator writes, `0x21` at `0x100669DD`, with a
/// terminator after it.
pub const TEMPORARY_MARKER_NAME: u8 = b'!';

/// Where a handle lands once the marker in `removed` has been taken out.
///
/// The release's fix-up walk, `0x10066B03` onward, applied to one handle: a
/// handle naming a marker **above** the removed slot moves down one, a handle
/// naming the removed slot or one below it is left where it is, and a handle in
/// any other family is untouched. The test is `slot > removed`, so the handle
/// that named the marker just released now names whatever slid into its place —
/// which is the original's behaviour and not a rounding of it.
#[must_use]
pub fn handle_after_marker_release(handle: u16, removed: u8) -> u16 {
    let handle = TargetHandle(handle);
    if handle.family() != Some(TargetFamily::NavigationMarker) {
        return handle.0;
    }
    if handle.slot() > removed {
        return handle.0 - 1;
    }
    handle.0
}

/// A navigation or mission marker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerObject {
    pub position: Vector3,
    /// The marker's own radius, which is also its preferred distance.
    pub radius: f32,
    pub flags: ContactFlags,
    /// The handle of the actor that owns it, consulted only when flag bit 0 is
    /// set.
    pub owner_handle: u16,
    pub owning_group: u32,
    pub in_use: bool,
    /// Which groups have discovered it, one bit per group index.
    ///
    /// Beside the flag word rather than in it: the identification bit says the
    /// object was found, and this word says by whom. All three families carry
    /// one, at a fixed offset two bytes past their flags.
    pub discovered_by: u16,
    /// The authored name, `marker +0x28`, NUL-padded — *Nav Alpha*, *Nav
    /// Beta*, and so on in the shipped missions. The target readout draws it
    /// for a held marker (`0x10065C48`), which is the only consumer
    /// recovered.
    pub name: [u8; MARKER_NAME],
}

/// A live actor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorObject {
    pub position: Vector3,
    pub flags: ContactFlags,
    pub group: u32,
    /// `None` when the actor's group is unknown, which the relationship
    /// predicates treat as *not* a candidate rather than as neutral.
    pub allegiance: Option<ActorAllegiance>,
    pub group_leader_is_player: bool,
    pub is_player: bool,
    /// The chassis extent the identification range is built from.
    pub chassis_extent: f32,
    /// Its AI state, for the peer claim test.
    pub ai_state: i16,
    /// Its working target, likewise.
    pub working_target: u16,
    /// Its heading, for the one rule that needs another actor's **frame** rather
    /// than its position: manoeuvre 1 places a besieging actor by which octant of
    /// the *target's* facing it stands in. See `crate::manoeuvre::sector_of`.
    pub heading_degrees: f32,
    /// Whether the actor has geometry in the world. The recovered validator
    /// folds a null geometry handle and a failed presence query into one
    /// answer, so this is one flag rather than two.
    pub present: bool,
    /// Which groups have discovered it. See [`MarkerObject::discovered_by`].
    pub discovered_by: u16,
}

/// A static world object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticObject {
    pub position: Vector3,
    pub flags: ContactFlags,
    /// The extent its identification range is built from.
    pub extent: i32,
    /// Static-contact `+0x08`, from `GT +0x18`: what a projectile, a splash
    /// or a colliding Mech takes its truncated damage off (`0x10013010`), the
    /// object destroyed at zero. Zero from the start means the object cannot
    /// be damaged. See `MissionRuntime::damage_static`.
    pub hit_points: i32,
    pub present: bool,
    /// Which groups have discovered it. See [`MarkerObject::discovered_by`].
    pub discovered_by: u16,
    /// Its side, `0x1002A7DC`: neutral for a record outside any `AFFL`
    /// chunk, and otherwise the allegiance the `STAR` loader stored under the
    /// **team identity** the `AFFL` names (`0x100701D0`), which is not a group
    /// index. See `docs/formats/bwd-contact-records.md`.
    pub allegiance: Option<ActorAllegiance>,
}

/// Why an object could not be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamespaceFull {
    pub family: TargetFamily,
    pub capacity: usize,
}

/// The three object namespaces and the facts that span them.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub markers: ContactTable<MarkerObject>,
    pub actors: ContactTable<ActorObject>,
    pub statics: ContactTable<StaticObject>,
    pub multiplayer: bool,
    /// The per-group cooperative value the claim test reads.
    pub cooperation: u16,
    /// The first bound target of the group's first kind-`0x20` objective.
    ///
    /// `None` in every shipped mission: the objective kind that would supply it
    /// is supported and absent from the corpus. Carried so the selector has
    /// somewhere to come from rather than being quietly unreachable.
    pub first_kind20_target: Option<u16>,
    /// **Friend and foe between groups** (phase 2's D1, ADR 0113): `None`
    /// in single player, where each actor's authored allegiance is its side
    /// for everyone; a net game's assembly fills it. See
    /// [`Self::allegiance_seen_by`].
    pub relations: Option<GroupRelations>,
    /// **Who hurt each AI actor lately** (phase 2's D2, the owner's rule):
    /// what the `PlayerActor` selector names in a net game. Empty in single
    /// player. See [`crate::player_threat`].
    pub player_threats: PlayerThreats,
}

/// **Friend and foe between groups** (phase 2's D1, ADR 0113): the relation
/// each group bears every other, `[observer][candidate]`, over the sixteen
/// runtime groups. A net game's assembly fills [`World::relations`] with it;
/// single player has none and reads each actor's own authored allegiance.
///
/// The original keeps one relation per group (the group table's `+0x08`,
/// read by `0x1002A7C1`) and, in a network game, rewrites it **per machine**
/// around the local player (`0x100739F9`, at mission start): his group 0,
/// friendly, every other 1, hostile. One server has no local player, so the
/// relation becomes a pair: what the rewrite leaves on the machine of a
/// player in the observer's group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRelations {
    /// `None` where the candidate group has no side to see (a campaign
    /// scene's group whose `STAR` side is unknown, [`Self::of_authored_sides`]).
    table: [[Option<ActorAllegiance>; GROUP_CAPACITY]; GROUP_CAPACITY],
}

impl GroupRelations {
    /// **A MercNet game's** (`0x100739F9` on each machine): a group is
    /// friendly to itself and hostile to every other. Every map authors every
    /// group hostile, so the rewrite's work is the own group's friendliness.
    #[must_use]
    pub fn every_group_hostile() -> Self {
        let mut table = [[Some(ActorAllegiance::Opposing); GROUP_CAPACITY]; GROUP_CAPACITY];
        for (group, row) in table.iter_mut().enumerate() {
            row[group] = Some(ActorAllegiance::PlayerAligned);
        }
        Self { table }
    }

    /// **A net game over a campaign scene's** (ADR 0113, section 6): each
    /// group sees another from its own authored side. `sides[g]` is group
    /// `g`'s `STAR` side ([`World::authored_sides`]). A group is friendly to
    /// itself and to every group authored on its side, a neutral group is
    /// neutral to it, and every other group is hostile; a group with no side
    /// is seen as having none, as single player sees its actors.
    ///
    /// So a pilot on the player's side sees the scene exactly as single
    /// player does (his side's groups friendly, the opposing hostile), and a
    /// pilot seated in an opposing group sees it from that side. On a
    /// MercNet map every group is authored hostile, which would make every
    /// group friendly to every other here: such a map takes
    /// [`Self::every_group_hostile`], the original's rewrite.
    #[must_use]
    pub fn of_authored_sides(sides: &[Option<ActorAllegiance>; GROUP_CAPACITY]) -> Self {
        let mut table = [[None; GROUP_CAPACITY]; GROUP_CAPACITY];
        for (observer, row) in table.iter_mut().enumerate() {
            // A group with no side of its own sees as the player's side does.
            let own = sides[observer].unwrap_or(ActorAllegiance::PlayerAligned);
            for (candidate, cell) in row.iter_mut().enumerate() {
                *cell = if candidate == observer {
                    Some(ActorAllegiance::PlayerAligned)
                } else {
                    sides[candidate].map(|side| match side {
                        ActorAllegiance::Neutral => ActorAllegiance::Neutral,
                        side if side == own => ActorAllegiance::PlayerAligned,
                        _ => ActorAllegiance::Opposing,
                    })
                };
            }
        }
        Self { table }
    }

    /// The candidate group as the observer group sees it; `None` for a group
    /// past the table, or one with no side.
    #[must_use]
    pub fn of(&self, observer: u32, candidate: u32) -> Option<ActorAllegiance> {
        let row = self.table.get(usize::try_from(observer).ok()?)?;
        row.get(usize::try_from(candidate).ok()?).copied().flatten()
    }

    /// Set how `observer`'s group sees `candidate`'s; a group past the table
    /// is ignored.
    pub fn set(&mut self, observer: u8, candidate: u8, relation: ActorAllegiance) {
        if let Some(row) = self.table.get_mut(usize::from(observer))
            && let Some(cell) = row.get_mut(usize::from(candidate))
        {
            *cell = Some(relation);
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    #[must_use]
    pub fn new() -> Self {
        Self {
            markers: ContactTable::markers(),
            actors: ContactTable::actors(),
            statics: ContactTable::statics(),
            multiplayer: false,
            cooperation: 0,
            first_kind20_target: None,
            relations: None,
            player_threats: PlayerThreats::default(),
        }
    }

    /// **An actor's side as a member of `observer_group` sees it** (phase
    /// 2's D1): its group's relation in [`Self::relations`] in a net game,
    /// its own authored allegiance in single player.
    #[must_use]
    pub fn allegiance_seen_by(
        &self,
        observer_group: u32,
        actor: &ActorObject,
    ) -> Option<ActorAllegiance> {
        match &self.relations {
            Some(relations) => relations.of(observer_group, actor.group),
            None => actor.allegiance,
        }
    }

    /// **The asking actor's own side**, for the relationship predicates
    /// (phase 2's D1): the actor in `slot` as its own group sees it. In a
    /// net game that is [`ActorAllegiance::PlayerAligned`], since every
    /// group is friendly to itself and the relations are each group's view
    /// of the others ([`Self::relations`]); in single player its authored
    /// allegiance. An actor not there, or whose group is unknown, is
    /// neutral (see [`ActorView::caller_identity`]).
    #[must_use]
    pub fn caller_allegiance(&self, slot: u8) -> ActorAllegiance {
        self.actors
            .get(i32::from(slot))
            .and_then(|actor| self.allegiance_seen_by(actor.group, actor))
            .unwrap_or(ActorAllegiance::Neutral)
    }

    /// **Each group's authored side** (`STAR` allegiance): the first of its
    /// actors' own allegiance, in slot order; `None` for a group with no actor
    /// or no side. What [`GroupRelations::of_authored_sides`] is built from.
    #[must_use]
    pub fn authored_sides(&self) -> [Option<ActorAllegiance>; GROUP_CAPACITY] {
        let mut sides = [None; GROUP_CAPACITY];
        let mut seen = [false; GROUP_CAPACITY];
        for actor in self.actors.iter() {
            let Some(group) = usize::try_from(actor.group)
                .ok()
                .filter(|group| *group < GROUP_CAPACITY)
            else {
                continue;
            };
            if !seen[group] {
                seen[group] = true;
                sides[group] = actor.allegiance;
            }
        }
        sides
    }

    /// Add a marker, returning the handle that now names it.
    ///
    /// **The slot is creation order.** That is why a handle cannot be built at
    /// parse time and why `mercs-assets` produces registrations rather than
    /// handles: which object gets which slot is a property of what a mission
    /// includes and in what order.
    pub fn push_marker(&mut self, marker: MarkerObject) -> Result<TargetHandle, NamespaceFull> {
        let slot = self
            .markers
            .push(marker)
            .map_err(|full| Self::full(TargetFamily::NavigationMarker, full))?;
        Ok(TargetHandle::new(
            TargetFamily::NavigationMarker,
            slot as u8,
        ))
    }

    /// **Allocate a temporary navigation marker**, `0x10066940`, and the
    /// facility manoeuvre 12 is the only thing in the simulation that needs.
    ///
    /// It is a **bump allocator over the same packed table the mission's own
    /// markers live in**: the new record goes at the live count, the count goes
    /// up, and there is no free list and no reuse of a released slot. The cap is
    /// `0x80` — [`crate::sensors::MARKER_TABLE_CAPACITY`] — tested *before* the
    /// write, so a full table declines rather than overwriting slot 128.
    ///
    /// Five fields come from the routine rather than from a caller, and each of
    /// them is what makes the marker findable:
    ///
    /// - the flag word is `0x0401`, [`TEMPORARY_MARKER_FLAGS`] — bit 0 is the
    ///   ownership discriminator the marker validator branches on, and `0x0400`
    ///   is [`ContactFlags::LOCAL_PLAYER_CONTACT`], **which the simulation
    ///   module was recorded as never setting**. It sets it here;
    /// - the owner field is the owning actor's handle, family bits and all, so
    ///   the ownership gate can compare it against
    ///   [`crate::sensors::ContactObserver::owner_handle`];
    /// - the owning group is copied off the owner, so the gate's second test —
    ///   which applies to *every* marker, owned or not — passes for the owner
    ///   and fails for everybody else;
    /// - the radius is [`TEMPORARY_MARKER_RADIUS`], which is also the preferred
    ///   distance anything driving at it stops at;
    /// - the name is one byte, `'!'`, and a terminator.
    ///
    /// Returns the handle now naming it, or `None` when the table is full.
    pub fn allocate_temporary_marker(
        &mut self,
        owner_actor_index: u8,
        owning_group: u32,
        position: Vector3,
    ) -> Option<TargetHandle> {
        let marker = MarkerObject {
            position,
            radius: TEMPORARY_MARKER_RADIUS,
            flags: TEMPORARY_MARKER_FLAGS,
            owner_handle: TargetHandle::new(TargetFamily::Actor, owner_actor_index).0,
            owning_group,
            in_use: true,
            discovered_by: 0,
            name: {
                let mut name = [0u8; MARKER_NAME];
                name[0] = TEMPORARY_MARKER_NAME;
                name
            },
        };
        self.push_marker(marker).ok()
    }

    /// **Release a temporary marker**, `0x10066A07`, closing the gap behind it.
    ///
    /// Four tests stand in front of the removal and all four are the original's:
    /// the handle must name a marker, the slot must be below the live count, the
    /// marker's ownership bit must be set, and its owner field must be this
    /// actor's handle. A marker the mission authored fails the third, so an
    /// actor can never release *Nav Alpha* out from under the player.
    ///
    /// **The table is packed, so the removal renumbers everything above it** and
    /// the handles other objects are holding have to be walked down by one. This
    /// returns the slot it removed and leaves that walk to the caller, which is
    /// the only layer that can see the actors doing the holding —
    /// [`crate::mission_runtime::MissionRuntime::release_temporary_marker`].
    ///
    /// Returns the slot that was removed, or `None` when a test refused.
    pub fn release_temporary_marker(
        &mut self,
        owner_actor_index: u8,
        handle: TargetHandle,
    ) -> Option<u8> {
        if handle.family() != Some(TargetFamily::NavigationMarker) {
            return None;
        }
        let slot = handle.slot();
        let marker = *self.markers.get(i32::from(slot))?;
        if !marker.flags.intersects(ContactFlags::NETWORK_UPDATED) {
            return None;
        }
        if marker.owner_handle != TargetHandle::new(TargetFamily::Actor, owner_actor_index).0 {
            return None;
        }
        self.markers.remove(i32::from(slot)).then_some(slot)
    }

    pub fn push_actor(&mut self, actor: ActorObject) -> Result<TargetHandle, NamespaceFull> {
        let slot = self
            .actors
            .push(actor)
            .map_err(|full| Self::full(TargetFamily::Actor, full))?;
        Ok(TargetHandle::new(TargetFamily::Actor, slot as u8))
    }

    pub fn push_static(&mut self, object: StaticObject) -> Result<TargetHandle, NamespaceFull> {
        let slot = self
            .statics
            .push(object)
            .map_err(|full| Self::full(TargetFamily::StaticWorldObject, full))?;
        Ok(TargetHandle::new(
            TargetFamily::StaticWorldObject,
            slot as u8,
        ))
    }

    const fn full(family: TargetFamily, full: ContactTableFull) -> NamespaceFull {
        NamespaceFull {
            family,
            capacity: full.capacity,
        }
    }

    /// The position of whatever a handle names.
    #[must_use]
    pub fn position(&self, handle: TargetHandle) -> Option<Vector3> {
        let slot = i32::from(handle.slot());
        match handle.family()? {
            TargetFamily::NavigationMarker => self.markers.get(slot).map(|m| m.position),
            TargetFamily::Actor => self.actors.get(slot).map(|a| a.position),
            TargetFamily::StaticWorldObject => self.statics.get(slot).map(|s| s.position),
        }
    }

    /// The contact flags of whatever a handle names.
    #[must_use]
    pub fn flags(&self, handle: TargetHandle) -> Option<ContactFlags> {
        let slot = i32::from(handle.slot());
        match handle.family()? {
            TargetFamily::NavigationMarker => self.markers.get(slot).map(|m| m.flags),
            TargetFamily::Actor => self.actors.get(slot).map(|a| a.flags),
            TargetFamily::StaticWorldObject => self.statics.get(slot).map(|s| s.flags),
        }
    }

    /// Which groups have discovered whatever a handle names.
    #[must_use]
    pub fn discovered_by(&self, handle: TargetHandle) -> Option<u16> {
        let slot = i32::from(handle.slot());
        match handle.family()? {
            TargetFamily::NavigationMarker => self.markers.get(slot).map(|m| m.discovered_by),
            TargetFamily::Actor => self.actors.get(slot).map(|a| a.discovered_by),
            TargetFamily::StaticWorldObject => self.statics.get(slot).map(|s| s.discovered_by),
        }
    }

    /// Record that a group has discovered whatever a handle names, returning
    /// whether the handle resolved.
    ///
    /// The bit is [`crate::sensors::group_identification_bit`]'s, which is the
    /// recovered `1 << (group & 0x1F)` **truncated to the 16-bit store**. A
    /// group index of 16 or above therefore records nothing, as the original's
    /// lost upper half does. A mask of `0x0F` would instead alias such a group
    /// onto group zero and let it answer a discovery objective it never
    /// reached.
    pub fn mark_discovered(&mut self, handle: TargetHandle, group: u8) -> bool {
        let slot = i32::from(handle.slot());
        let bit = crate::sensors::group_identification_bit(u32::from(group));
        let Some(family) = handle.family() else {
            return false;
        };
        match family {
            TargetFamily::NavigationMarker => self
                .markers
                .get_mut(slot)
                .map(|m| m.discovered_by |= bit)
                .is_some(),
            TargetFamily::Actor => self
                .actors
                .get_mut(slot)
                .map(|a| a.discovered_by |= bit)
                .is_some(),
            TargetFamily::StaticWorldObject => self
                .statics
                .get_mut(slot)
                .map(|s| s.discovered_by |= bit)
                .is_some(),
        }
    }

    /// The **authored** proximity radius of whatever a handle names.
    ///
    /// Only a marker carries one, so this is `None` for an actor or a static
    /// object. That is a statement about the record, not about reachability: the
    /// proximity predicate substitutes a default for the families that carry no
    /// radius and for a marker whose authored radius is non-positive. See
    /// `crate::objectives::DEFAULT_PROXIMITY_RADIUS`, which is where that rule
    /// lives, because it is a rule rather than a datum.
    #[must_use]
    pub fn marker_radius(&self, handle: TargetHandle) -> Option<f32> {
        match handle.family()? {
            TargetFamily::NavigationMarker => self
                .markers
                .get(i32::from(handle.slot()))
                .map(|marker| marker.radius),
            TargetFamily::Actor | TargetFamily::StaticWorldObject => None,
        }
    }

    /// Set the contact flags of whatever a handle names, returning whether the
    /// handle resolved.
    ///
    /// The world is mutable state, and this is how a caller reflects an event back
    /// into it — a target identified, a target destroyed. It takes the whole word
    /// rather than offering a `mark_destroyed`, because which bit means what is the
    /// flag vocabulary's business and this module does not need a second opinion
    /// about it.
    pub fn set_flags(&mut self, handle: TargetHandle, flags: ContactFlags) -> bool {
        let slot = i32::from(handle.slot());
        let Some(family) = handle.family() else {
            return false;
        };
        match family {
            TargetFamily::NavigationMarker => {
                if let Some(marker) = self.markers.get_mut(slot) {
                    marker.flags = flags;
                    return true;
                }
            }
            TargetFamily::Actor => {
                if let Some(actor) = self.actors.get_mut(slot) {
                    actor.flags = flags;
                    return true;
                }
            }
            TargetFamily::StaticWorldObject => {
                if let Some(object) = self.statics.get_mut(slot) {
                    object.flags = flags;
                    return true;
                }
            }
        }
        false
    }

    /// Move whatever a handle names, returning whether the handle resolved.
    ///
    /// The counterpart to [`World::set_flags`]: a world is mutable state and a
    /// caller advancing a simulation has to be able to say where things are now.
    /// Nothing here decides how a thing moves — that is a kernel's business, and
    /// this only stores the answer.
    pub fn set_position(&mut self, handle: TargetHandle, position: Vector3) -> bool {
        let slot = i32::from(handle.slot());
        let Some(family) = handle.family() else {
            return false;
        };
        match family {
            TargetFamily::NavigationMarker => {
                if let Some(marker) = self.markers.get_mut(slot) {
                    marker.position = position;
                    return true;
                }
            }
            TargetFamily::Actor => {
                if let Some(actor) = self.actors.get_mut(slot) {
                    actor.position = position;
                    return true;
                }
            }
            TargetFamily::StaticWorldObject => {
                if let Some(object) = self.statics.get_mut(slot) {
                    object.position = position;
                    return true;
                }
            }
        }
        false
    }

    /// The live count the index gate for a family compares against.
    #[must_use]
    pub fn live_count(&self, family: TargetFamily) -> usize {
        match family {
            TargetFamily::NavigationMarker => self.markers.len(),
            TargetFamily::Actor => self.actors.len(),
            TargetFamily::StaticWorldObject => self.statics.len(),
        }
    }

    /// The slot of the player's actor, if one is present.
    #[must_use]
    pub fn player_slot(&self) -> Option<u8> {
        self.actors
            .iter()
            .position(|actor| actor.is_player)
            .map(|slot| slot as u8)
    }

    /// **Whether `slot` is a live candidate for `asker`'s player** (phase
    /// 2's D2): a pilot (an actor marked the player) or a bot
    /// ([`PlayerThreats::bots`]), not the asker, whose flags carry neither
    /// destruction bit.
    #[must_use]
    pub fn is_live_player_candidate(&self, asker: u8, slot: u8) -> bool {
        slot != asker
            && self.actors.get(i32::from(slot)).is_some_and(|actor| {
                (actor.is_player || self.player_threats.bots.contains(&slot))
                    && !actor.flags.intersects(ContactFlags::ACTOR_LIFECYCLE_REJECT)
            })
    }

    /// **The nearest live candidate to `from`** (phase 2's D2, ADR 0113):
    /// of every [live candidate](Self::is_live_player_candidate) for
    /// `asker`, a pilot or a bot, the nearest by the slant distance, the
    /// lower slot on a tie. The fallback of a net game's `PlayerActor`
    /// selector ([`Self::player_of`]).
    #[must_use]
    pub fn nearest_live_player(&self, asker: u8, from: Vector3) -> Option<u8> {
        let distance = |actor: &ActorObject| {
            let (dx, dy, dz) = (
                actor.position.x - from.x,
                actor.position.y - from.y,
                actor.position.z - from.z,
            );
            dx * dx + dy * dy + dz * dz
        };
        self.actors
            .iter()
            .enumerate()
            .filter_map(|(slot, actor)| Some((u8::try_from(slot).ok()?, actor)))
            .filter(|(slot, _)| self.is_live_player_candidate(asker, *slot))
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map(|(slot, _)| slot)
    }

    /// **The player AI actor `asker` names in a net game** (phase 2's D2,
    /// the owner's rule of 2026-11-01): the greater threat it holds, a live
    /// pilot or bot who hurt it most over the last 10 s
    /// ([`crate::player_threat`]), else the nearest live pilot or bot. In
    /// the original each machine's AI named its own local player, so no
    /// single answer is faithful.
    #[must_use]
    pub fn player_of(&self, asker: u8) -> Option<u8> {
        self.player_threats
            .held(asker)
            .filter(|slot| self.is_live_player_candidate(asker, *slot))
            .or_else(|| {
                let from = self.actors.get(i32::from(asker))?.position;
                self.nearest_live_player(asker, from)
            })
    }

    /// **Each AI actor's greater threat at `tick`** (phase 2's D2): the
    /// blows older than the window let go and every choice past its hold
    /// is made again. A candidate stands while its flags carry neither
    /// destruction bit.
    pub fn refresh_player_threats(&mut self, tick: i32) {
        let actors = &self.actors;
        self.player_threats.refresh(tick, |slot| {
            actors
                .get(i32::from(slot))
                .is_some_and(|actor| !actor.flags.intersects(ContactFlags::ACTOR_LIFECYCLE_REJECT))
        });
    }

    /// The leader of a group: its **first** actor, in slot order.
    ///
    /// Creation order is the only ordering the runtime has, and the profile
    /// selector compares an actor's identifier against the group leader's, so
    /// the leader is a member rather than a separate record.
    #[must_use]
    pub fn group_leader(&self, group: u32) -> Option<u8> {
        self.actors
            .iter()
            .position(|actor| actor.group == group)
            .map(|slot| slot as u8)
    }

    /// One eligibility question, asked of a **ring cursor** rather than of a
    /// handle.
    ///
    /// The difference matters: a cursor may point outside its family's live
    /// count, and the two rejects that says — `-1` a negative index, `-2` an
    /// index at or beyond the count — are the ring's navigation signals rather
    /// than failures. So this builds a candidate for a slot that does not
    /// exist and lets the validator's own index gate, which runs first, answer
    /// for it. Resolving the slot to a record beforehand would turn both
    /// signals into "no such object" and the walk would never change family.
    ///
    /// The distance the validators clamp against is the **slant** distance
    /// from the observing actor, which is the field the range clamp reads;
    /// see [`ActorView::resolve_handle`] for the identification counterpart
    /// that reads the horizontal one.
    #[must_use]
    pub fn validate_cursor<T: ContactTrigonometry>(
        &self,
        cursor: crate::sensors::ContactCursor,
        observer: ContactObserver,
        options: ContactOptions,
        trig: &T,
    ) -> ContactVerdict {
        let family = cursor.family;
        let slot = cursor.slot;
        let origin = self
            .actors
            .get(observer.actor_index)
            .map_or(Vector3::default(), |actor| actor.position);
        let slant = self
            .position(crate::sensors::contact_target_handle(family, slot))
            .map_or(f32::MAX, |target| {
                classic_contact_solution(origin, target, trig).slant_distance
            });
        let candidate = match family {
            TargetFamily::NavigationMarker => {
                let marker = self.markers.get(slot).copied();
                ContactCandidate {
                    index: slot,
                    flags: marker.map_or(ContactFlags::NONE, |marker| marker.flags),
                    in_use: marker.is_some_and(|marker| marker.in_use),
                    is_observer_itself: false,
                    allegiance: None,
                    slant_distance: slant,
                    marker_owner_handle: marker.map_or(0, |marker| marker.owner_handle),
                    owning_group_index: marker.map_or(0, |marker| marker.owning_group),
                }
            }
            TargetFamily::Actor => {
                let actor = self.actors.get(slot).copied();
                ContactCandidate {
                    index: slot,
                    flags: actor.map_or(ContactFlags::NONE, |actor| actor.flags),
                    in_use: actor.is_some(),
                    is_observer_itself: slot == observer.actor_index,
                    // As the observer's group sees it (D1): its authored
                    // side in single player.
                    allegiance: actor
                        .and_then(|actor| self.allegiance_seen_by(observer.group_index, &actor)),
                    slant_distance: slant,
                    marker_owner_handle: 0,
                    owning_group_index: actor.map_or(0, |actor| actor.group),
                }
            }
            TargetFamily::StaticWorldObject => {
                let object = self.statics.get(slot).copied();
                ContactCandidate {
                    index: slot,
                    flags: object.map_or(ContactFlags::NONE, |object| object.flags),
                    in_use: object.is_some(),
                    is_observer_itself: false,
                    allegiance: None,
                    slant_distance: slant,
                    marker_owner_handle: 0,
                    owning_group_index: 0,
                }
            }
        };
        validate_contact(
            family,
            observer,
            &candidate,
            self.live_count(family),
            options,
            self,
        )
    }

    /// Build a view bound to one actor, which is what answers the AI's
    /// questions.
    ///
    /// `patrol_return` is the marker the actor stored when it diverted from a
    /// patrol; it belongs to the actor rather than to the world, which is why
    /// it is supplied here.
    pub fn view<'a, T: ContactTrigonometry>(
        &'a mut self,
        actor: u8,
        trig: &'a T,
        patrol_return: Option<u16>,
    ) -> ActorView<'a, T> {
        let peers = self.peers_of(actor);
        ActorView {
            world: self,
            actor,
            trig,
            peers,
            patrol_return,
            solution: None,
        }
    }

    /// Every actor in the caller's group, the caller included.
    ///
    /// The caller is present and flagged rather than filtered out, because the
    /// claim test rejects it by identity and a list that had already removed it
    /// would hide that rule.
    fn peers_of(&self, actor: u8) -> Vec<Peer> {
        let Some(caller) = self.actors.get(i32::from(actor)) else {
            return Vec::new();
        };
        self.actors
            .iter()
            .enumerate()
            .filter(|(_, other)| other.group == caller.group)
            .map(|(slot, other)| Peer {
                is_caller: slot as u8 == actor,
                flags: other.flags,
                working_target: other.working_target,
                state: other.ai_state,
            })
            .collect()
    }
}

impl ContactWorld for World {
    fn actor_contact_present(&self, slot: i32) -> bool {
        self.actors.get(slot).is_some_and(|actor| actor.present)
    }

    fn static_contact_present(&self, slot: i32) -> bool {
        self.statics.get(slot).is_some_and(|object| object.present)
    }
}

/// A world bound to one asking actor.
///
/// The binding is what makes the singleton selectors answerable: *self*,
/// *group leader* and the stored patrol marker are all relative to whoever is
/// asking.
pub struct ActorView<'a, T: ContactTrigonometry> {
    pub world: &'a mut World,
    /// The asking actor's slot.
    pub actor: u8,
    pub trig: &'a T,
    peers: Vec<Peer>,
    patrol_return: Option<u16>,
    /// The solution the last successful resolution produced.
    ///
    /// The recovered resolver writes one shared solution into the AI object and
    /// the steering and firing paths both read it, so keeping it here rather
    /// than returning it preserves that sharing.
    solution: Option<ContactSolution>,
}

impl<T: ContactTrigonometry> ActorView<'_, T> {
    /// The asking actor.
    #[must_use]
    pub fn caller(&self) -> Option<&ActorObject> {
        self.world.actors.get(i32::from(self.actor))
    }

    /// The caller's identity for the relationship predicates.
    ///
    /// An actor whose group is unknown is reported as neutral. That is a
    /// choice, and **not** a passive one: the hostile selector's neutral
    /// rejection is a rule about the *candidate*, so a neutral caller still
    /// acquires every non-neutral actor. Whatever keeps noncombatants passive
    /// in the original has not been traced, and inventing it here would be
    /// indistinguishable from having recovered it.
    ///
    /// **In a net game the caller stands on its own side** (phase 2's D1,
    /// [`World::caller_allegiance`]), as every candidate is seen by its
    /// group ([`AcquisitionWorld::actor_allegiance`]).
    #[must_use]
    pub fn caller_identity(&self) -> Caller {
        Caller {
            allegiance: self.world.caller_allegiance(self.actor),
        }
    }

    /// The solution the last successful resolution produced.
    #[must_use]
    pub fn solution(&self) -> Option<ContactSolution> {
        self.solution
    }

    /// Validate and resolve a handle, keeping its solution.
    ///
    /// Returns the **horizontal** distance. That is the one the AI compares:
    /// the resolver's identification test uses the same field the throttle
    /// bands and both searches read, and identification is specified against
    /// horizontal distance. Slant distance is carried on the solution for the
    /// clamp that does consume it.
    ///
    /// Identification is deliberately **not** performed here. The recovered
    /// resolver only identifies when the observing object is the player's, and
    /// that path already exists in [`crate::sensors`]; doing it here would
    /// have every AI actor in the mission revealing contacts for the player.
    pub fn resolve_handle(&mut self, handle: TargetHandle) -> Option<f32> {
        let family = handle.family()?;
        let slot = i32::from(handle.slot());
        let caller = *self.caller()?;

        let observer = ContactObserver {
            actor_index: i32::from(self.actor),
            group_index: caller.group,
            is_local_player: caller.is_player,
            restriction_bypass_mode: 0,
        };

        let target = self.world.position(handle)?;
        let solution = classic_contact_solution(caller.position, target, self.trig);

        let candidate = match family {
            TargetFamily::NavigationMarker => {
                let marker = *self.world.markers.get(slot)?;
                ContactCandidate {
                    index: slot,
                    flags: marker.flags,
                    in_use: marker.in_use,
                    is_observer_itself: false,
                    allegiance: None,
                    slant_distance: solution.slant_distance,
                    marker_owner_handle: marker.owner_handle,
                    owning_group_index: marker.owning_group,
                }
            }
            TargetFamily::Actor => {
                let actor = *self.world.actors.get(slot)?;
                ContactCandidate {
                    index: slot,
                    flags: actor.flags,
                    in_use: true,
                    is_observer_itself: slot == i32::from(self.actor),
                    // As the asking actor's group sees it (D1): its
                    // authored side in single player.
                    allegiance: self.caller().map_or(actor.allegiance, |caller| {
                        self.world.allegiance_seen_by(caller.group, &actor)
                    }),
                    slant_distance: solution.slant_distance,
                    marker_owner_handle: 0,
                    owning_group_index: actor.group,
                }
            }
            TargetFamily::StaticWorldObject => {
                let object = *self.world.statics.get(slot)?;
                ContactCandidate {
                    index: slot,
                    flags: object.flags,
                    in_use: true,
                    is_observer_itself: false,
                    allegiance: None,
                    slant_distance: solution.slant_distance,
                    marker_owner_handle: 0,
                    owning_group_index: 0,
                }
            }
        };

        let verdict = validate_contact(
            family,
            observer,
            &candidate,
            self.world.live_count(family),
            AI_RESOLVER_OPTIONS,
            self.world,
        );
        if verdict != ContactVerdict::Accept {
            return None;
        }

        self.solution = Some(solution);
        Some(solution.horizontal_distance)
    }
}

impl<T: ContactTrigonometry> AcquisitionWorld for ActorView<'_, T> {
    fn live_actor_count(&self) -> i16 {
        self.world.actors.len() as i16
    }

    /// **As the asking actor's group sees it** (phase 2's D1): in a net game
    /// its group's relation to the asker's, so the hostile walk (`0x4201`)
    /// finds every other group's actors and none of its own; in single
    /// player its authored allegiance. The player-force walk (`0x4200`)
    /// reads it too, which no shipped rule declares.
    fn actor_allegiance(&self, index: i16) -> Option<ActorAllegiance> {
        let actor = self.world.actors.get(i32::from(index))?;
        match self.caller() {
            Some(caller) => self.world.allegiance_seen_by(caller.group, actor),
            None => actor.allegiance,
        }
    }

    fn actor_group_leader_is_player(&self, index: i16) -> bool {
        self.world
            .actors
            .get(i32::from(index))
            .is_some_and(|actor| actor.group_leader_is_player)
    }

    fn multiplayer(&self) -> bool {
        self.world.multiplayer
    }

    fn singleton(&self, selector: AiTargetSelector) -> Option<u16> {
        match selector {
            AiTargetSelector::FirstKind20ObjectiveTarget => self.world.first_kind20_target,
            AiTargetSelector::StoredPatrolReturnMarker => self.patrol_return,
            // **Which player?** A net game's every pilot and bot is one: the
            // greater threat to the asker, else the nearest (D2). Single
            // player's one player.
            AiTargetSelector::PlayerActor if self.world.multiplayer => {
                self.world.player_of(self.actor).map(u16::from)
            }
            AiTargetSelector::PlayerActor => self.world.player_slot().map(u16::from),
            AiTargetSelector::GroupLeader => {
                let group = self.caller()?.group;
                self.world.group_leader(group).map(u16::from)
            }
            AiTargetSelector::SelfActor => Some(u16::from(self.actor)),
            _ => None,
        }
    }

    fn contact_flags(&self, handle: TargetHandle) -> Option<ContactFlags> {
        self.world.flags(handle)
    }

    fn resolve(&mut self, handle: TargetHandle) -> Option<f32> {
        self.resolve_handle(handle)
    }

    fn group_peers(&self) -> &[Peer] {
        &self.peers
    }

    fn cooperation(&self) -> u16 {
        self.world.cooperation
    }

    fn marker_radius(&self, handle: TargetHandle) -> f32 {
        if handle.family() != Some(TargetFamily::NavigationMarker) {
            return 0.0;
        }
        self.world
            .markers
            .get(i32::from(handle.slot()))
            .map_or(0.0, |marker| marker.radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acquisition::{classic_nearest_inside, classic_next_candidate};
    use crate::sensors::{ACTOR_INDEX_LIMIT, MARKER_TABLE_CAPACITY, STATIC_TABLE_CAPACITY};

    /// A plain host trigonometry, as the contact tests use. It is injected
    /// rather than kernel behaviour, which is the whole point of the trait.
    struct Trig;

    impl ContactTrigonometry for Trig {
        fn polar_angle(&self, first: f32, second: f32) -> f32 {
            first.atan2(second).to_degrees()
        }
        // **Sine**, not cosine — the recovered primitive is a sine table and the
        // caller asks for a cosine by shifting the angle a quarter turn.
        fn partner(&self, angle: f32) -> f32 {
            angle.to_radians().sin()
        }
    }

    fn at(x: f32, z: f32) -> Vector3 {
        Vector3 { x, y: 0.0, z }
    }

    fn actor(position: Vector3, allegiance: ActorAllegiance, group: u32) -> ActorObject {
        ActorObject {
            position,
            flags: ContactFlags::NONE,
            group,
            allegiance: Some(allegiance),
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

    fn marker(position: Vector3, radius: f32) -> MarkerObject {
        MarkerObject {
            position,
            radius,
            flags: ContactFlags::NONE,
            owner_handle: 0,
            owning_group: 0,
            in_use: true,
            discovered_by: 0,
            name: [0; MARKER_NAME],
        }
    }

    /// Two hostiles at different ranges and the caller at the origin.
    fn world() -> World {
        let mut world = World::new();
        world
            .push_actor(actor(at(0.0, 0.0), ActorAllegiance::PlayerAligned, 0))
            .expect("caller");
        world
            .push_actor(actor(at(0.0, 900.0), ActorAllegiance::Opposing, 1))
            .expect("far");
        world
            .push_actor(actor(at(0.0, 300.0), ActorAllegiance::Opposing, 1))
            .expect("near");
        world
    }

    #[test]
    fn a_handle_names_the_slot_creation_order_gave_it() {
        let mut world = World::new();
        let first = world.push_marker(marker(at(0.0, 0.0), 500.0)).unwrap();
        let second = world.push_marker(marker(at(0.0, 0.0), 500.0)).unwrap();
        assert_eq!(first, TargetHandle::new(TargetFamily::NavigationMarker, 0));
        assert_eq!(second, TargetHandle::new(TargetFamily::NavigationMarker, 1));
        assert_eq!(first.family(), Some(TargetFamily::NavigationMarker));
    }

    /// A namespace refuses rather than growing, which is what stops a handle
    /// naming a slot the sixteen-bit encoding cannot hold.
    #[test]
    fn a_full_namespace_refuses() {
        let mut world = World::new();
        for _ in 0..ACTOR_INDEX_LIMIT {
            world
                .push_actor(actor(at(0.0, 0.0), ActorAllegiance::Opposing, 1))
                .expect("within capacity");
        }
        assert_eq!(
            world.push_actor(actor(at(0.0, 0.0), ActorAllegiance::Opposing, 1)),
            Err(NamespaceFull {
                family: TargetFamily::Actor,
                capacity: ACTOR_INDEX_LIMIT,
            })
        );
        // Every capacity is under 256, so a slot always fits the handle's
        // byte and no namespace can produce an unrepresentable handle.
        const { assert!(MARKER_TABLE_CAPACITY <= 256) };
        const { assert!(ACTOR_INDEX_LIMIT <= 256) };
        const { assert!(STATIC_TABLE_CAPACITY <= 256) };
    }

    /// An allocated marker carries the four fields the ownership gate reads,
    /// and the allocator stops at the table's cap rather than past it.
    #[test]
    fn a_temporary_marker_opens_owned_by_the_actor_that_planted_it() {
        let mut world = World::new();
        let handle = world
            .allocate_temporary_marker(5, 3, at(100.0, 200.0))
            .expect("the first should fit");
        let planted = *world.markers.get(i32::from(handle.slot())).unwrap();
        assert_eq!(planted.flags, TEMPORARY_MARKER_FLAGS);
        assert!(planted.flags.intersects(ContactFlags::NETWORK_UPDATED));
        // `0x0400`, which the flag's own note records the simulation module as
        // never setting. The marker allocator is the exception.
        assert!(planted.flags.intersects(ContactFlags::LOCAL_PLAYER_CONTACT));
        assert_eq!(
            planted.owner_handle,
            ContactObserver {
                actor_index: 5,
                ..ContactObserver::default()
            }
            .owner_handle()
        );
        assert_eq!(planted.owning_group, 3);
        assert_eq!(planted.radius, TEMPORARY_MARKER_RADIUS);
        assert_eq!(planted.name[0], TEMPORARY_MARKER_NAME);
        assert!(planted.in_use);

        while world.markers.len() < MARKER_TABLE_CAPACITY {
            world
                .allocate_temporary_marker(5, 3, at(0.0, 0.0))
                .expect("within capacity");
        }
        assert_eq!(world.allocate_temporary_marker(5, 3, at(0.0, 0.0)), None);
        assert_eq!(world.markers.len(), MARKER_TABLE_CAPACITY);
    }

    /// The release's four refusals, and the packing that follows the one it
    /// accepts.
    #[test]
    fn only_the_owner_releases_a_marker_and_the_table_packs_behind_it() {
        let mut world = World::new();
        // An authored mission marker first, so the slots below the temporary
        // ones are the ones that must survive.
        let authored = world.push_marker(marker(at(0.0, 0.0), 500.0)).unwrap();
        let mine = world
            .allocate_temporary_marker(5, 3, at(100.0, 0.0))
            .unwrap();
        let above = world
            .allocate_temporary_marker(5, 3, at(200.0, 0.0))
            .unwrap();

        // Not a marker handle at all.
        assert_eq!(
            world.release_temporary_marker(5, TargetHandle::new(TargetFamily::Actor, 0)),
            None
        );
        // Past the live count.
        assert_eq!(
            world.release_temporary_marker(5, TargetHandle::new(TargetFamily::NavigationMarker, 9)),
            None
        );
        // Authored: the ownership bit is clear, so no actor can take it away.
        assert_eq!(world.release_temporary_marker(5, authored), None);
        // Somebody else's.
        assert_eq!(world.release_temporary_marker(6, mine), None);

        assert_eq!(world.release_temporary_marker(5, mine), Some(mine.slot()));
        assert_eq!(world.markers.len(), 2);
        // The gap closed: what was above has slid down into the released slot,
        // and the handle that named it has to come with it.
        assert_eq!(
            handle_after_marker_release(above.0, mine.slot()),
            TargetHandle::new(TargetFamily::NavigationMarker, mine.slot()).0
        );
        assert_eq!(
            world.position(TargetHandle(handle_after_marker_release(
                above.0,
                mine.slot()
            ))),
            Some(at(200.0, 0.0))
        );
    }

    /// The fix-up is `slot > removed` and nothing else: the released slot's own
    /// handle stays where it is and names whatever slid into it, and a handle in
    /// another family is untouched.
    #[test]
    fn the_fix_up_walks_down_only_the_markers_above_the_released_slot() {
        let marker_at = |slot| TargetHandle::new(TargetFamily::NavigationMarker, slot).0;
        assert_eq!(handle_after_marker_release(marker_at(0), 2), marker_at(0));
        assert_eq!(handle_after_marker_release(marker_at(2), 2), marker_at(2));
        assert_eq!(handle_after_marker_release(marker_at(3), 2), marker_at(2));
        assert_eq!(handle_after_marker_release(marker_at(9), 2), marker_at(8));
        let actor = TargetHandle::new(TargetFamily::Actor, 9).0;
        assert_eq!(handle_after_marker_release(actor, 2), actor);
        // The sentinel `+0x1A2` ships as is in no family, so it never moves.
        assert_eq!(
            handle_after_marker_release(TargetHandle::INVALID_FLAG, 0),
            TargetHandle::INVALID_FLAG
        );
    }

    #[test]
    fn resolving_a_handle_reports_its_horizontal_distance() {
        let mut world = world();
        let mut view = world.view(0, &Trig, None);
        let distance = view
            .resolve_handle(TargetHandle::new(TargetFamily::Actor, 2))
            .expect("resolvable");
        assert!((distance - 300.0).abs() < 0.5, "{distance}");
        assert!(view.solution().is_some(), "and the solution is kept");
    }

    /// An actor with no geometry fails the world-presence gate, and the
    /// resolution reports nothing rather than a stale distance.
    #[test]
    fn an_absent_actor_does_not_resolve() {
        let mut world = world();
        world.actors.get_mut(2).unwrap().present = false;
        let mut view = world.view(0, &Trig, None);
        assert_eq!(
            view.resolve_handle(TargetHandle::new(TargetFamily::Actor, 2)),
            None
        );
        assert!(view.solution().is_none());
    }

    #[test]
    fn an_actor_never_resolves_itself() {
        let mut world = world();
        let mut view = world.view(0, &Trig, None);
        assert_eq!(
            view.resolve_handle(TargetHandle::new(TargetFamily::Actor, 0)),
            None
        );
    }

    #[test]
    fn the_hostile_walk_finds_the_opposing_actors_in_slot_order() {
        let mut world = world();
        let view = world.view(0, &Trig, None);
        let caller = view.caller_identity();
        let first = classic_next_candidate(&view, caller, 0x4201, 0xffff);
        assert_eq!(first, TargetHandle::new(TargetFamily::Actor, 1).0);
        let second = classic_next_candidate(&view, caller, 0x4201, first);
        assert_eq!(second, TargetHandle::new(TargetFamily::Actor, 2).0);
        assert_eq!(
            classic_next_candidate(&view, caller, 0x4201, second),
            0xffff
        );
    }

    /// The whole chain, end to end: a hostile selector expands, the candidates
    /// resolve through the contact path, and the nearest wins.
    #[test]
    fn a_search_over_the_real_world_picks_the_nearer_hostile() {
        let mut world = world();
        let mut view = world.view(0, &Trig, None);
        let caller = view.caller_identity();
        let found = classic_nearest_inside(&mut view, caller, 0x4201, 10_000);
        assert_eq!(found, Some(TargetHandle::new(TargetFamily::Actor, 2)));
    }

    #[test]
    fn a_destroyed_hostile_is_skipped_by_the_search() {
        let mut world = world();
        world.actors.get_mut(2).unwrap().flags = ContactFlags::DESTRUCTION_B;
        let mut view = world.view(0, &Trig, None);
        let caller = view.caller_identity();
        let found = classic_nearest_inside(&mut view, caller, 0x4201, 10_000);
        assert_eq!(
            found,
            Some(TargetHandle::new(TargetFamily::Actor, 1)),
            "the farther one, because the nearer is destroyed"
        );
    }

    #[test]
    fn the_singleton_selectors_answer_relative_to_the_asking_actor() {
        let mut world = world();
        world.actors.get_mut(0).unwrap().is_player = true;
        world
            .push_actor(actor(at(0.0, 50.0), ActorAllegiance::Opposing, 1))
            .expect("a second member of group one");

        let view = world.view(3, &Trig, Some(0x0105));
        assert_eq!(
            view.singleton(AiTargetSelector::SelfActor),
            Some(3),
            "itself"
        );
        assert_eq!(view.singleton(AiTargetSelector::PlayerActor), Some(0));
        assert_eq!(
            view.singleton(AiTargetSelector::GroupLeader),
            Some(1),
            "the first actor of its own group, in slot order"
        );
        assert_eq!(
            view.singleton(AiTargetSelector::StoredPatrolReturnMarker),
            Some(0x0105)
        );
        // No shipped mission supplies this one.
        assert_eq!(
            view.singleton(AiTargetSelector::FirstKind20ObjectiveTarget),
            None
        );
    }

    #[test]
    fn the_marker_radius_is_answered_only_for_markers() {
        let mut world = world();
        let handle = world.push_marker(marker(at(0.0, 0.0), 750.0)).unwrap();
        let view = world.view(0, &Trig, None);
        assert_eq!(view.marker_radius(handle), 750.0);
        assert_eq!(
            view.marker_radius(TargetHandle::new(TargetFamily::Actor, 1)),
            0.0
        );
    }

    /// The caller appears in its own peer list, flagged rather than removed —
    /// the claim test rejects it by identity, and filtering it out here would
    /// hide that rule instead of exercising it.
    #[test]
    fn the_caller_is_present_in_its_own_peer_list() {
        let mut world = world();
        world
            .push_actor(actor(at(0.0, 50.0), ActorAllegiance::Opposing, 1))
            .expect("a second member of group one");
        let view = world.view(1, &Trig, None);
        let peers = view.group_peers();
        assert_eq!(peers.len(), 3, "slots 1, 2 and 3 are all in group one");
        assert_eq!(peers.iter().filter(|peer| peer.is_caller).count(), 1);
    }

    /// A neutral caller is **not** passive. The hostile selector's neutral
    /// rejection tests the candidate, not the caller, so an ungrouped actor
    /// acquires every non-neutral one exactly as an opposing actor would.
    ///
    /// This is the behaviour the AI corpus work already recorded rather than
    /// patched, and it is asserted here so that giving the world a neutral
    /// default cannot quietly be read as making such an actor harmless.
    #[test]
    fn a_neutral_caller_still_acquires_hostiles() {
        let mut world = world();
        world.actors.get_mut(0).unwrap().allegiance = None;
        let mut view = world.view(0, &Trig, None);
        let caller = view.caller_identity();
        assert_eq!(caller.allegiance, ActorAllegiance::Neutral);
        assert_eq!(
            classic_nearest_inside(&mut view, caller, 0x4201, 10_000),
            Some(TargetHandle::new(TargetFamily::Actor, 2))
        );

        // A neutral *candidate* is what the rejection actually excludes.
        world.actors.get_mut(2).unwrap().allegiance = Some(ActorAllegiance::Neutral);
        let mut view = world.view(0, &Trig, None);
        let caller = view.caller_identity();
        assert_eq!(
            classic_nearest_inside(&mut view, caller, 0x4201, 10_000),
            Some(TargetHandle::new(TargetFamily::Actor, 1))
        );
    }

    /// Three pilots of groups 0, 1 and 2 on a line, each marked the player
    /// and leading his group, and an AI actor of group 3 asking.
    fn three_pilots_and_an_asker(asker_at: Vector3) -> World {
        let mut world = World::new();
        for (group, x) in [(0_u32, 0.0), (1, 1_000.0), (2, 2_000.0)] {
            let mut pilot = actor(at(x, 0.0), ActorAllegiance::Opposing, group);
            pilot.is_player = true;
            pilot.group_leader_is_player = true;
            world.push_actor(pilot).expect("a pilot");
        }
        world
            .push_actor(actor(asker_at, ActorAllegiance::Opposing, 3))
            .expect("the asker");
        world
    }

    /// **The AI's `PlayerActor` and player force in a net game** (D2 and
    /// D3, ADR 0113). Single player's selector names the first player
    /// wherever the asker stands; a net game's names the nearest live pilot,
    /// so an asker beside each pilot in turn names that pilot, and a dead
    /// pilot is passed over. The player force takes every pilot's actor (his
    /// group is led by a player) and, the widening reading the authored side,
    /// nothing a MercNet map authors hostile. Walks every pilot.
    #[test]
    fn a_net_games_player_is_the_nearest_live_pilot_and_every_pilot_is_the_force() {
        for pilot in 0..3_u8 {
            let beside = at(f32::from(pilot) * 1_000.0, 10.0);
            let mut world = three_pilots_and_an_asker(beside);
            let view = world.view(3, &Trig, None);
            assert_eq!(
                view.singleton(AiTargetSelector::PlayerActor),
                Some(0),
                "single player: the first player, beside pilot {pilot}"
            );
            world.multiplayer = true;
            let view = world.view(3, &Trig, None);
            assert_eq!(
                view.singleton(AiTargetSelector::PlayerActor),
                Some(u16::from(pilot)),
                "a net game: the pilot the asker stands beside"
            );

            // The player force and the hostiles, each walked to its end.
            let walk = |view: &ActorView<'_, Trig>, selector: u16| {
                let caller = view.caller_identity();
                let mut found = Vec::new();
                let mut previous = crate::acquisition::NO_CANDIDATE;
                loop {
                    previous = classic_next_candidate(view, caller, selector, previous);
                    if previous == crate::acquisition::NO_CANDIDATE {
                        break;
                    }
                    found.push(previous & 0xff);
                }
                found
            };
            assert_eq!(walk(&view, 0x4200), [0, 1, 2], "every pilot is the force");

            // A dead pilot is passed over for the next nearest.
            world
                .actors
                .get_mut(i32::from(pilot))
                .expect("the pilot")
                .flags = ContactFlags::DESTRUCTION_B;
            let view = world.view(3, &Trig, None);
            let next = view.singleton(AiTargetSelector::PlayerActor);
            assert!(next.is_some() && next != Some(u16::from(pilot)), "{next:?}");
        }
    }

    /// **A bot is a candidate** (D2, the owner's rule): an AI actor listed
    /// among the bots, nearer than every pilot, is the net game's
    /// `PlayerActor` for an asker beside it, and is never its own when it
    /// asks; an AI actor not listed is never named.
    #[test]
    fn a_net_games_player_may_be_a_bot_and_never_another_ai_mech() {
        let mut world = three_pilots_and_an_asker(at(5_000.0, 0.0));
        let candidate = world
            .push_actor(actor(at(5_000.0, 10.0), ActorAllegiance::Opposing, 4))
            .expect("an AI Mech beside the asker")
            .slot();
        world.multiplayer = true;
        let view = world.view(3, &Trig, None);
        assert_eq!(
            view.singleton(AiTargetSelector::PlayerActor),
            Some(2),
            "not a bot: the nearest pilot"
        );
        world.player_threats.bots = vec![candidate];
        let view = world.view(3, &Trig, None);
        assert_eq!(
            view.singleton(AiTargetSelector::PlayerActor),
            Some(u16::from(candidate)),
            "a bot: the nearest candidate"
        );
        let view = world.view(candidate, &Trig, None);
        assert_eq!(
            view.singleton(AiTargetSelector::PlayerActor),
            Some(2),
            "the bot asking: the nearest pilot, not itself"
        );
    }

    /// **A campaign scene's relations** (ADR 0113 section 6), every observer
    /// group against every candidate: a group sees itself and its own side
    /// friendly, a neutral group neutral, the other side hostile and a group
    /// with no side as having none; a player-side observer sees each actor's
    /// authored allegiance, which is what single player reads.
    #[test]
    fn a_campaign_scenes_relations_are_each_groups_authored_side() {
        use ActorAllegiance::{Neutral, Opposing, PlayerAligned};
        let mut world = World::new();
        // Groups 0-1 the player's side, 2-3 opposing, 4 neutral, 5 a side
        // the STAR reader could not name; 6 to 15 have no actor.
        let sides = [
            Some(PlayerAligned),
            Some(PlayerAligned),
            Some(Opposing),
            Some(Opposing),
            Some(Neutral),
            None,
        ];
        for (group, side) in sides.iter().enumerate() {
            for _ in 0..2 {
                let mut member = actor(at(0.0, 0.0), PlayerAligned, group as u32);
                member.allegiance = *side;
                world.push_actor(member).expect("room");
            }
        }
        let authored = world.authored_sides();
        assert_eq!(&authored[..sides.len()], &sides[..]);
        assert!(authored[sides.len()..].iter().all(Option::is_none));
        world.relations = Some(GroupRelations::of_authored_sides(&authored));

        for (observer, own) in sides.iter().enumerate() {
            for slot in 0..world.actors.len() {
                let candidate = *world.actors.get(slot as i32).expect("an actor");
                let seen = world.allegiance_seen_by(observer as u32, &candidate);
                let expected = if candidate.group as usize == observer {
                    Some(PlayerAligned)
                } else {
                    match (own.unwrap_or(PlayerAligned), candidate.allegiance) {
                        (_, None) => None,
                        (_, Some(Neutral)) => Some(Neutral),
                        (own, Some(side)) if side == own => Some(PlayerAligned),
                        _ => Some(Opposing),
                    }
                };
                assert_eq!(seen, expected, "group {observer} sees slot {slot}");
                if *own == Some(PlayerAligned) {
                    assert_eq!(
                        seen, candidate.allegiance,
                        "the player's side sees what single player reads"
                    );
                }
            }
        }
        // The two sides see each other's members the other way round.
        let opposing = *world.actors.get(4).expect("group 2's first");
        let aligned = *world.actors.get(0).expect("group 0's first");
        assert_eq!(world.allegiance_seen_by(3, &opposing), Some(PlayerAligned));
        assert_eq!(world.allegiance_seen_by(3, &aligned), Some(Opposing));
        assert_eq!(world.allegiance_seen_by(1, &opposing), Some(Opposing));
    }

    /// **Every observer of a net game, an AI actor included, stands on its
    /// own side** (phase 2's D1, the AI's half; D11's bots need it): on a
    /// MercNet map, every group authored hostile and the relations making
    /// every other group the enemy, each actor's hostile walk (`0x4201`)
    /// finds every other group's actors and none of its own; under a
    /// campaign scene's relations an opposing actor finds the player's side
    /// and not its own. The control: with no relations, single player's, an
    /// actor authored opposing finds only the player's side, so on the
    /// MercNet map nobody.
    #[test]
    fn every_observer_of_a_net_game_finds_every_other_groups_actors_hostile() {
        use ActorAllegiance::{Opposing, PlayerAligned};
        let hostiles = |world: &mut World, observer: u8| -> Vec<u8> {
            let view = world.view(observer, &Trig, None);
            let caller = view.caller_identity();
            let mut found = Vec::new();
            let mut cursor = 0xffff;
            loop {
                let next = classic_next_candidate(&view, caller, 0x4201, cursor);
                if next == 0xffff || found.len() > 16 {
                    break;
                }
                found.push(TargetHandle(next).slot());
                cursor = next;
            }
            found
        };
        // Four groups of two, every one authored hostile: a MercNet map.
        let mercnet = || {
            let mut world = World::new();
            for slot in 0..8u8 {
                let group = u32::from(slot / 2);
                let x = f32::from(slot) * 1_000.0;
                world
                    .push_actor(actor(at(x, 0.0), Opposing, group))
                    .expect("room");
            }
            world
        };
        let mut world = mercnet();
        world.relations = Some(GroupRelations::every_group_hostile());
        world.multiplayer = true;
        for observer in 0..8u8 {
            let expected: Vec<u8> = (0..8u8).filter(|slot| slot / 2 != observer / 2).collect();
            assert_eq!(
                hostiles(&mut world, observer),
                expected,
                "slot {observer} finds every other group's actors"
            );
        }
        let mut single = mercnet();
        for observer in 0..8u8 {
            assert!(
                hostiles(&mut single, observer).is_empty(),
                "the control: single player's absolute sides, all one"
            );
        }

        // A campaign scene: group 0 the player's side, groups 1 and 2
        // opposing.
        let mut campaign = World::new();
        for (slot, side) in [
            PlayerAligned,
            PlayerAligned,
            Opposing,
            Opposing,
            Opposing,
            Opposing,
        ]
        .into_iter()
        .enumerate()
        {
            let group = u32::try_from(slot / 2).expect("a group");
            let x = slot as f32 * 1_000.0;
            campaign
                .push_actor(actor(at(x, 0.0), side, group))
                .expect("room");
        }
        let authored = campaign.authored_sides();
        let absolute: Vec<Vec<u8>> = (0..6u8).map(|o| hostiles(&mut campaign, o)).collect();
        campaign.relations = Some(GroupRelations::of_authored_sides(&authored));
        campaign.multiplayer = true;
        for observer in 0..6u8 {
            let expected: Vec<u8> = if observer < 2 {
                (2..6).collect()
            } else {
                vec![0, 1]
            };
            let found = hostiles(&mut campaign, observer);
            assert_eq!(found, expected, "slot {observer}: the other side");
            assert_eq!(
                found,
                absolute[usize::from(observer)],
                "as single player's authored sides find it"
            );
        }
    }
}
