use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const HEADER_LEN: usize = 12;
pub const CHUNK_HEADER_LEN: usize = 8;
pub const INCLUDE_CHUNK_LEN: usize = 20;
pub const INCLUDE_NAME_LEN: usize = 10;
pub const ACTOR_SPAWN_CHUNK_LEN: usize = 100;
pub const ACTOR_SPAWN_NAME_LEN: usize = 12;
pub const BUDGET_CHUNK_LEN: usize = 28;
pub const SUBSTITUTION_ENTRY_LEN: usize = 12;
/// Fixed size of a `NAVP` chunk, header included.
pub const NAV_POINT_CHUNK_LEN: usize = 80;
/// Bytes the loader copies out of the `NAVP` name field. The field is followed
/// by 23 bytes that no consumer reads.
pub const NAV_POINT_NAME_LEN: usize = 0x15;
/// Fixed size of an `AFFL` chunk, header included. The whole payload is one
/// `i32`.
/// Fixed size of a `GT\0\0` chunk. All 1,826 shipped records are this size, and
/// the size is a consequence of the field layout rather than an independent fact:
/// the second name field starts at `+0x36` and is `0x16` bytes, so
/// `0x36 + 0x16 = 0x4C`.
pub const GAME_THING_CHUNK_LEN: usize = 0x4c;
/// Length of each of the two `GT\0\0` name fields, which is what the loader
/// copies into the static-contact record's two `0x16`-byte name slots.
pub const GAME_THING_NAME_LEN: usize = 0x16;
const GAME_THING_NAME_OFFSET: usize = 0x20;
const GAME_THING_ALTERNATE_NAME_OFFSET: usize = 0x36;
/// Chunk offset of the authored instance key of the placement a `GT\0\0` record
/// binds to. See [`StaticObjectRecord::placement_key`].
pub const GAME_THING_PLACEMENT_KEY_OFFSET: usize = 0x08;

pub const AFFILIATION_CHUNK_LEN: usize = 12;

/// Fixed size of a `PALG` chunk, header included.
pub const PALETTE_GROUP_CHUNK_LEN: usize = 48;

/// Palette slots a `PALG` chunk carries.
pub const PALETTE_GROUP_SLOT_COUNT: usize = 20;

/// Bytes a `PLGO` chunk needs, header included.
///
/// This is a **minimum, not a fixed size**. Zero `PLGO` chunks are authored
/// anywhere in the archive, so no measurement can establish a declared size the
/// way the shipped chunk families establish theirs.
pub const BUILD_BIAS_MIN_CHUNK_LEN: usize = 20;

/// Axes a `PLGO` chunk carries.
pub const BUILD_BIAS_AXES: usize = 3;

/// The `2⁻¹⁶` factor a `PLGO` component is converted by, as an exact bit
/// pattern. Spelled this way rather than as a decimal so that no rounding can
/// creep into a recovered float.
pub const BUILD_BIAS_SCALE_BITS: u32 = 0x3780_0000;

/// Fixed size of a `GP\0\0` chunk, header included. The payload is two `i16`.
pub const ACTOR_CLASS_CHUNK_LEN: usize = 12;

/// Bytes an `MGDF` chunk needs, header included: the class selector plus at
/// least one name byte.
///
/// A **minimum**, because the name field runs to the end of the chunk and the
/// archive authors it at two lengths — 16 and 20 bytes, for six- and
/// ten-byte name fields. Neither is the format's rule; the chunk size is.
pub const MODEL_DEFINITION_MIN_CHUNK_LEN: usize = 11;

/// Group index a static contact carries before any `AFFL` chunk has been seen.
///
/// The dispatcher initialises its affiliation accumulator to this value, so a
/// static contact authored outside every `AFFL` scope is *neutral* rather than
/// unclassified; see `docs/formats/bwd-contact-records.md`.
pub const UNAFFILIATED_GROUP_INDEX: i32 = -1;

/// First byte of a name that selects a dynamic substitution entry instead of a
/// literal resource name.
pub const DYNAMIC_NAME_MARKER: u8 = b'^';

/// Sign bit of a serialized 32-bit size. The legacy chunk walk compares the
/// header bound against a chunk size as a signed value, so a size with this bit
/// set passes its upper-bound test. This reader rejects such sizes instead.
const SIZE_SIGN_BIT: u32 = 0x8000_0000;

const GAME_THING_TAG: &str = "GT\0\0";
const NAV_POINT_TAG: &str = "NAVP";
const NAV_OBJECT_TAG: &str = "NAVO";
const ACTOR_TAG: &str = "GPS\0";
const OBJECT_TAG: &str = "OBJ\0";
const INCLUDE_TAG: &str = "INCL";
const BUDGET_TAG: &str = "DTBL";
const SUBSTITUTION_TAG: &str = "STBL";
const AFFILIATION_TAG: &str = "AFFL";
const PALETTE_GROUP_TAG: &str = "PALG";
const BUILD_BIAS_TAG: &str = "PLGO";
const ACTOR_CLASS_TAG: &str = "GP\0\0";
const MODEL_DEFINITION_TAG: &str = "MGDF";

/// Chunk tag that appends one image reference to the current frame set of the
/// authored image registry.
pub const IMAGE_APPEND_TAG: &str = "BMPJ";
/// Chunk tag that binds a registry identifier to the current frame set.
pub const IMAGE_BIND_TAG: &str = "BMID";
/// Chunk tag that sets a registry identifier's frame period.
pub const IMAGE_PERIOD_TAG: &str = "BSEC";
/// Chunk tag that sets a registry identifier's playback mode.
pub const IMAGE_MODE_TAG: &str = "BMEN";

const OBJECT_FLAGS_OFFSET: usize = 0x34;

/// Chunk offset of the contact flag word authored by a `GT\0\0` record. It sits
/// two bytes after that record's objective-kind mask at `+0x1A` and is a
/// different quantity with a different destination; see
/// `docs/formats/bwd-contact-records.md`.
pub const GAME_THING_CONTACT_FLAGS_OFFSET: usize = 0x1c;
/// Chunk offset of the contact flag word authored by a `GPS\0` record. It sits
/// two bytes after that record's objective-kind mask at `+0x20`.
pub const ACTOR_SPAWN_CONTACT_FLAGS_OFFSET: usize = 0x22;
/// Chunk offset of the contact flag word authored by a `NAVP` record.
///
/// Unlike the other two families the objective-kind mask does **not** sit two
/// bytes away from it: the marker mask is at `+0x22`, eight bytes later. The
/// two fields are as unrelated here as they are in the other families, but the
/// convenient adjacency that makes them easy to confuse is absent.
pub const NAV_POINT_CONTACT_FLAGS_OFFSET: usize = 0x1a;

const INCLUDE_ID_OFFSET: usize = 0x08;
const INCLUDE_NAME_OFFSET: usize = 0x0a;
const ACTOR_SPAWN_ID_OFFSET: usize = 0x0a;
const ACTOR_SPAWN_NAME_OFFSET: usize = 0x24;
const NAV_POINT_NAME_OFFSET: usize = 0x24;
/// First byte after the `NAVP` name field. Everything from here to the end of
/// the fixed chunk is unread by the loader.
const NAV_POINT_UNREAD_TAIL_OFFSET: usize = NAV_POINT_NAME_OFFSET + NAV_POINT_NAME_LEN;
/// Offsets inside the fixed 100-byte `GPS\0` actor-spawn record. The record
/// tiles exactly from `+0x08` to `+0x62`; see `docs/formats/bwd-actor-spawn.md`.
const ACTOR_SPAWN_SCALAR_OFFSET: usize = 0x08;
const ACTOR_SPAWN_GROUP_OFFSET: usize = 0x0c;
const ACTOR_SPAWN_ANCHOR_OFFSET: usize = 0x0d;
const ACTOR_SPAWN_ROLE_OFFSET: usize = 0x0e;
const ACTOR_SPAWN_UNREAD_OFFSET: usize = 0x0f;
const ACTOR_SPAWN_STATE_OFFSET: usize = 0x10;
const ACTOR_SPAWN_STATE_COUNT: usize = 8;
const ACTOR_SPAWN_KIND_MASK_OFFSET: usize = 0x20;
const ACTOR_SPAWN_CONFIGURATION_NAME_OFFSET: usize = 0x2d;
/// Bytes of each name field the handler copies. The field the record layout
/// leaves for a name is one byte wider, holding the terminator.
const ACTOR_SPAWN_COPIED_NAME_LEN: usize = 8;
const ACTOR_SPAWN_LABEL_A_OFFSET: usize = 0x36;
const ACTOR_SPAWN_LABEL_B_OFFSET: usize = 0x4c;
const ACTOR_SPAWN_LABEL_LEN: usize = 0x16;
/// First byte after the second label. Nothing reads the remainder.
const ACTOR_SPAWN_TAIL_OFFSET: usize = ACTOR_SPAWN_LABEL_B_OFFSET + ACTOR_SPAWN_LABEL_LEN;
/// The group index the handler clamps against, and the width of the runtime
/// group table.
pub const GROUP_TABLE_CAPACITY: u8 = 0x10;

const AFFILIATION_GROUP_OFFSET: usize = 0x08;
const PALETTE_GROUP_SLOT_OFFSET: usize = 0x08;
const BUILD_BIAS_COMPONENT_OFFSET: usize = 0x08;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BwdFile {
    pub declared_size: u32,
    /// Header field at `+0x08`: the largest complete chunk size stored in this
    /// resource. The legacy walk uses it as an upper bound per chunk.
    pub max_chunk_size: u32,
    pub chunks: Vec<BwdChunk>,
    pub trailing_bytes: usize,
}

impl BwdFile {
    /// Largest complete chunk size actually observed while walking.
    pub fn largest_chunk_size(&self) -> u32 {
        self.chunks
            .iter()
            .map(|chunk| chunk.size)
            .max()
            .unwrap_or(0)
    }

    /// Whether the header bound equals the largest observed chunk size. The
    /// shipped corpus satisfies this, but the reader does not require it.
    pub fn header_bound_matches_largest_chunk(&self) -> bool {
        self.max_chunk_size == self.largest_chunk_size()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BwdChunk {
    pub tag: String,
    pub offset: u64,
    /// Complete chunk size, including its eight-byte tag/size header.
    pub size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetFamily {
    Navigation,
    Actor,
    StaticObject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKeySource {
    EnclosingResource,
    ReservedDollar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetRegistration {
    pub chunk_offset: u64,
    pub chunk_tag: String,
    pub family: TargetFamily,
    pub key_source: TargetKeySource,
    pub authored_kind_mask: u16,
    pub normalized_kind_mask: u32,
}

/// Which runtime contact family a record authors a flag word for.
///
/// Three chunk families author a contact flag word, but only the two listed
/// here are reported by [`contact_flag_records`]. Navigation markers author one
/// as well, in `NAVP +0x1A`, and they are returned by [`navigation_markers`]
/// instead. The split is not cosmetic: a marker's runtime record places its
/// flag word at `+0x24` and its identified mask at `+0x26`, where the two
/// families below place them at `+0x00` and `+0x02`. Nothing about the marker
/// record can be reused from either family, so the marker reader is separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactFlagFamily {
    /// `GT\0\0`, reaching static-contact record `+0x00`.
    StaticObject,
    /// `GPS\0`, reaching actor record `+0x14`.
    Actor,
}

/// One authored contact flag word.
///
/// The value is retained exactly as stored. The runtime copy is verbatim: no
/// masking, no normalization, and no defaulting happens on this path, so this
/// reader must not transform the word either. In particular
/// [`normalize_target_kind_mask`] belongs to the objective-kind mask and is
/// never applied here.
///
/// The meaning of the individual bits lives once, in
/// `mercs_sim::sensors::ContactFlags`. This reader returns the raw word so the
/// two cannot drift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContactFlagRecord {
    pub chunk_offset: u64,
    pub chunk_tag: String,
    pub family: ContactFlagFamily,
    pub authored_flags: u16,
}

/// One authored `NAVP` navigation-marker record.
///
/// Every field is retained exactly as serialized. The runtime applies a
/// coordinate transform to the position, multiplies the radius by `100.0`, and
/// divides the `16.16` scalar by `65536`; none of those are reproduced here,
/// because they are properties of mission instantiation rather than of the
/// stored record. A caller that wants runtime values must apply them itself and
/// must know which world it is instantiating into.
///
/// See `docs/formats/bwd-navigation-markers.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavigationMarkerRecord {
    pub chunk_offset: u64,
    /// `+0x08`, `+0x0C`, `+0x10`. Transformed into marker `+0x18`/`+0x1C`/
    /// `+0x20` with no scale factor.
    pub position_x: i32,
    pub position_y: i32,
    pub position_z: i32,
    /// `+0x14`, a `16.16` fixed-point quantity reaching marker `+0x14` after a
    /// division by `65536`: **the heading a group faces when it is placed at
    /// this marker**, in degrees.
    ///
    /// The name stays neutral because the field has two consumers — a HUD path
    /// and the mission-start group placement — and the value is what it is
    /// regardless of which reads it. The division is deliberately not applied
    /// here; it belongs to mission instantiation. All 966 shipped values are
    /// exact multiples of `65536`, which is what confirms the divisor.
    pub scalar_16_16: i32,
    /// `+0x18`, sign-extended into marker `+0x00`. Zero makes the marker slot
    /// permanently fail the validator's slot-in-use gate; see
    /// [`NavigationMarkerRecord::slot_in_use`]. Values `1` and `2` are not
    /// distinguished by any recovered consumer.
    pub slot_kind: i16,
    /// `+0x1A`, copied **verbatim** into the marker's contact flag word at
    /// marker `+0x24`. No masking, no normalization, no defaulting; in
    /// particular [`normalize_target_kind_mask`] belongs to the objective-kind
    /// mask below and is never applied here.
    pub authored_flags: u16,
    /// `+0x1C`, sign-extended into marker `+0x08`, the owner handle the
    /// ownership gate compares against `observer_index | 0x0200`.
    pub owner_handle: i16,
    /// `+0x1E`, sign-extended into marker `+0x0C`, the owning group index.
    pub owning_group_index: i16,
    /// `+0x20`, zero-extended and multiplied by `100.0` on its way to the
    /// marker's identification radius at marker `+0x10`. Returned unscaled.
    pub authored_radius: u16,
    /// `+0x22`, the objective-kind mask, un-normalized. [`target_registrations`]
    /// reports the same field together with its normalized form.
    pub authored_kind_mask: u16,
    /// `+0x24`, bounded to the `0x15` bytes the loader copies.
    pub name: String,
    /// True when no terminator exists inside those `0x15` bytes. The loader
    /// forces one at marker `+0x3D` regardless.
    pub name_unterminated: bool,
    /// Whether the 23 bytes from `+0x39` to the end of the fixed chunk are all
    /// zero. No consumer reads them; the shipped corpus has them zero
    /// throughout, and this flag lets a caller check that assumption instead of
    /// trusting it.
    pub unread_tail_all_zero: bool,
}

impl NavigationMarkerRecord {
    /// Whether this record would produce a marker slot that passes the
    /// candidate validator's slot-in-use gate.
    ///
    /// That gate reads marker `+0x00`, which is this record's [`slot_kind`]
    /// sign-extended, and rejects with `-3` when it is zero. A marker that
    /// fails it can never be identified, though it still registers as an
    /// objective target.
    ///
    /// [`slot_kind`]: NavigationMarkerRecord::slot_kind
    pub fn slot_in_use(&self) -> bool {
        self.slot_kind != 0
    }
}

/// One `PALG` chunk: twenty palette slots.
///
/// The slots are the world side's way of naming `PAL` resources. Each is a
/// **resource identifier**, and the consumer sign-extends it, so a negative
/// value must survive the decode rather than being folded into a `u16`.
///
/// Nothing here resolves an identifier. Resolution needs the archive directory,
/// and a record reader that consulted one would stop being a record reader; an
/// out-of-range or non-positive identifier is therefore retained rather than
/// rejected. The slots keep positional names because only one of the twenty has
/// a proven selector. See `docs/formats/palette.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PaletteGroupRecord {
    pub chunk_offset: u64,
    /// Twenty signed identifiers in stored order.
    pub slots: [i16; PALETTE_GROUP_SLOT_COUNT],
}

/// One `PLGO` chunk: the per-axis additive bias of the model build parameters.
///
/// The bias is the `+ bias` of `world_axis = f32(vertex_axis) * scale_axis +
/// bias_axis`, and this record is its authoring source. The components are
/// stored as `16.16` fixed-point world units, axis-paired with the build scale
/// that shares the same expression; see `docs/formats/poly.md`.
///
/// The components are retained as stored. Use [`build_bias_world_units`] to
/// apply the conversion, which is kept separate because the conversion is a
/// build-layer operation and this is a record reader.
///
/// **Zero `PLGO` chunks are authored anywhere in the archive.** The reader
/// exists because the tag is real and the hazard it carries is real, not
/// because any shipped resource exercises it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BuildBiasRecord {
    pub chunk_offset: u64,
    /// Three components in stored order, one per axis, `16.16` fixed point.
    pub components: [i32; BUILD_BIAS_AXES],
}

/// One `GP\0\0` chunk: the raw actor class of the resource that carries it.
///
/// **This is not the `GPS\0` actor spawn record**, which is a different family
/// with a different meaning; the two tags differ by one byte. This one selects
/// which of the engine's actor classes a chassis instantiates, and through that
/// its movement and control callbacks.
///
/// The class is the **second** `i16` of the payload. The first is zero in every
/// shipped chunk and is retained rather than skipped, because a field that is
/// constant across the corpus is an observation about the corpus and not a
/// licence to stop reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ActorClassRecord {
    pub chunk_offset: u64,
    /// `+0x08`. Zero in all 125 shipped chunks.
    pub leading: i16,
    /// `+0x0a`. The engine's raw actor class.
    pub class: i16,
}

/// One `MGDF` chunk: the name of the `MGEO` model definition this resource
/// loads, and a selector alongside it.
///
/// `MGDF` is the **sole** trigger of an `MGEO` load, so this record is the only
/// link between a chassis and the seven actor values that definition carries —
/// among them the torso-pan limit. See `docs/formats/mgeo.md`.
///
/// The name is authored in lower case while `MGEO` symbols are upper case, so
/// resolution is case-insensitive. That is a property of the archive rather
/// than of this record, and folding case here would hide it; the name is
/// returned as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelDefinitionRecord {
    pub chunk_offset: u64,
    /// `+0x08`. Distinct per definition and dense from 2; its consumer has not
    /// been traced, so it keeps a positional name.
    pub selector: i16,
    /// `+0x0a` to the end of the chunk, `NUL`-terminated.
    pub name: String,
    /// Set when the name field ran to the end of the chunk with no terminator.
    pub name_unterminated: bool,
}

/// One `GT\0\0` chunk: a static world object, and the placement it *is*.
///
/// **A static contact has no position of its own.** The runtime static-contact
/// record is fully mapped in `docs/formats/bwd-contact-records.md` and there is
/// no coordinate anywhere in its `0x40` bytes; the proximity predicate resolves a
/// static's centre through its world object instead. This record is what names
/// that object, and [`placement_key`] is the whole of the binding: a placement in
/// the same resource carries the position, the geometry and the extent.
///
/// See `docs/formats/bwd-contact-records.md`.
///
/// [`placement_key`]: StaticObjectRecord::placement_key
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StaticObjectRecord {
    pub chunk_offset: u64,
    /// `+0x08`: the **authored** instance key of the placement this contact is.
    ///
    /// Authored rather than rebased — the `MON\0` namespace base is added by the
    /// scene resolver, so a caller matches this against
    /// `bwd_scene::PlacementRecord::authored_instance_key` and not against
    /// `ResolvedPlacement::instance_key`.
    pub placement_key: i16,
    /// `+0x0A`: a second placement, or negative for none.
    ///
    /// The name stays neutral because what the second placement is *for* is not
    /// recovered. What is measured is in the specification: it resolves whenever
    /// it is non-negative, it is almost always a node of kind `7`, and it usually
    /// sits at the same translation as the first. Nothing here claims a role.
    pub secondary_placement_key: i16,
    /// `+0x0C`, `+0x10`, `+0x14`. Three signed words, `-1` in every shipped
    /// record, retained so a modified archive that sets one is visible rather
    /// than silently dropped.
    pub reserved: [i32; 3],
    /// `+0x18`, **the object's hit points**: sign-extended into static-contact
    /// `+0x08`, which the static-object damage path `0x10013010` subtracts a
    /// projectile's, a splash's or a colliding Mech's truncated damage from,
    /// destroying the object when it reaches zero. Zero means the object
    /// cannot be damaged at all. Read on 2026-09-05; it was `unknown_18`
    /// while no consumer had been found inside the traced boundary. See
    /// `docs/formats/bwd-contact-records.md`.
    pub hit_points: i16,
    /// `+0x1A`, the objective-kind mask, un-normalized. [`target_registrations`]
    /// reports the same field together with its normalized form.
    pub authored_kind_mask: u16,
    /// `+0x1C`, copied **verbatim** into static-contact `+0x00`. No masking, no
    /// normalization, no defaulting; see [`contact_flag_records`].
    pub contact_flags: u16,
    /// `+0x20`, bounded to the `0x16` bytes the loader copies into static-contact
    /// `+0x14`. This is what a player is shown: the shipped values are English
    /// descriptions — `Building`, `Armored Car`, `Target: 3rd Floor` — and not
    /// archive symbols.
    pub name: String,
    /// True when no terminator exists inside those `0x16` bytes. The loader
    /// forces one regardless.
    pub name_unterminated: bool,
    /// `+0x36`, the second `0x16`-byte name, reaching static-contact `+0x2A`.
    /// Empty in 1,680 of the 1,826 shipped records.
    pub alternate_name: String,
    /// True when no terminator exists inside those `0x16` bytes.
    pub alternate_name_unterminated: bool,
}

/// One `AFFL` chunk: the whole record is a single group index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AffiliationRecord {
    pub chunk_offset: u64,
    /// `+0x08`. Stored into the dispatcher's affiliation accumulator, from
    /// which every later `GT\0\0` in the same resource inherits its
    /// static-contact group index.
    pub group_index: i32,
}

/// One step of the affiliation walk over a single resource.
///
/// The walk models the dispatcher's affiliation accumulator, which is
/// initialised to [`UNAFFILIATED_GROUP_INDEX`] at the start of every dispatcher
/// invocation and is a plain variable rather than a stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AffiliationScopeEvent {
    /// An `AFFL` chunk replaced the accumulator. A second `AFFL` in the same
    /// resource overwrites the first; there is no push, no pop, no bracket, and
    /// no terminator.
    GroupIndexSet { chunk_offset: u64, group_index: i32 },
    /// A `GT\0\0` chunk inherited the accumulator into static-contact `+0x0C`.
    StaticContact { chunk_offset: u64, group_index: i32 },
    /// An `INCL` chunk. The dispatcher is re-entered for the named resource, so
    /// the nested walk begins from [`UNAFFILIATED_GROUP_INDEX`] again and this
    /// resource's accumulator, reported here, is undisturbed on return.
    NestedResource { chunk_offset: u64, group_index: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObjectRecord {
    pub chunk_offset: u64,
    /// Authored flags copied to the runtime 3D-object descriptor.
    pub flags: u32,
    /// The collision family consumed as `(flags & 0x00f0)` at runtime.
    pub collision_category: u8,
    pub damageable_bit_authored: bool,
}

/// Which authoring record of the image registry a chunk tag selects.
///
/// The four tags are one ordered language rather than four independent
/// records: their meaning depends on the order they appear in, so a consumer
/// must keep them in chunk order. The records themselves are read by
/// [`crate::image_registry`], and their grammar is specified in
/// `docs/formats/bwd-image-registry.md`.
///
/// These tags describe images and animation timing. They are **not** terrain:
/// no BWD chunk family carries a lattice, an elevation array, or a cell record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageRegistryRecord {
    /// `BMPJ`: append one image reference to the current frame set.
    Append,
    /// `BMID`: bind a registry identifier to the current frame set.
    Bind,
    /// `BSEC`: set a frame period.
    Period,
    /// `BMEN`: set a playback mode.
    Mode,
}

/// Classifies a chunk tag as an image-registry authoring record.
pub fn classify_image_registry_tag(tag: &str) -> Option<ImageRegistryRecord> {
    match tag {
        IMAGE_APPEND_TAG => Some(ImageRegistryRecord::Append),
        IMAGE_BIND_TAG => Some(ImageRegistryRecord::Bind),
        IMAGE_PERIOD_TAG => Some(ImageRegistryRecord::Period),
        IMAGE_MODE_TAG => Some(ImageRegistryRecord::Mode),
        _ => None,
    }
}

/// Which chunk family produced a reference to another BWD resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    /// `INCL`: recursive ingest of another compiled world resource.
    Include,
    /// `GPS\0`: an actor spawn whose record names another resource.
    ActorSpawn,
}

/// How a reference asks for its target to be located.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceResolution {
    /// The serialized identifier selects the resource directly.
    ById,
    /// A sentinel identifier requests a name lookup.
    ByName,
    /// The name begins with the dynamic-substitution marker and is not a
    /// literal resource name.
    DynamicSubstitution,
}

/// A reference from one compiled resource to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourceReference {
    pub chunk_offset: u64,
    pub kind: ReferenceKind,
    /// Serialized identifier, retained raw. `-1` and `-2` request a name
    /// lookup; other values are index-like and need an archive directory.
    pub resource_id: i16,
    /// Name bounded to the bytes that exist inside the chunk.
    pub name: String,
    /// True when no terminator was found inside the in-chunk name field.
    pub name_unterminated: bool,
    pub resolution: ReferenceResolution,
}

/// The fixed `DTBL` record. All nine serialized fields keep neutral names;
/// three of them correlate with chunk counts in the same resource, but that
/// correlation is recorded in the specification rather than in these names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BudgetRecord {
    pub chunk_offset: u64,
    pub budget_08: i16,
    pub budget_0a: i16,
    pub budget_0c: i16,
    pub budget_0e: i16,
    pub budget_10: i16,
    pub budget_12: i16,
    pub budget_14: i16,
    pub budget_16: i16,
    pub budget_18: i32,
}

/// The complete numeric and textual content of one fixed 100-byte `GPS\0`
/// actor-spawn record.
///
/// **A spawn record carries no world coordinate**, and that is a recovered
/// negative rather than a gap in this reader: the record's numeric region ends
/// at `+0x24` where printable text begins, and every one of its fields is
/// attributed below. Where the actor stands comes from the group it joins; see
/// `docs/behavior/group-placement-and-formations.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActorSpawnRecord {
    pub chunk_offset: u64,
    /// `+0x08`. Passed to the model-selection call alongside both names and
    /// nowhere else, so it keeps a neutral name.
    pub scalar_08: i16,
    /// `+0x0A`, the referenced resource identifier. [`resource_references`]
    /// reports the same field with its sentinel classification.
    pub resource_id: i16,
    /// `+0x0C`, the group this actor joins, **as authored**. The handler clamps
    /// it; see [`ActorSpawnRecord::effective_group_index`].
    pub authored_group_index: u8,
    /// `+0x0D`. When it is exactly `1` this actor becomes its group's formation
    /// anchor, which is the actor every other member is positioned relative to.
    /// Any other value leaves the actor an ordinary member.
    pub formation_anchor: bool,
    /// `+0x0E`, copied verbatim into the runtime actor record. **Zero
    /// additionally selects this actor's group as the player's group**, which is
    /// the only recovered consequence of a particular value.
    pub role: u8,
    /// `+0x0F`. Read by nothing on the traced path.
    pub unread_0f: u8,
    /// `+0x10` through `+0x1F`, eight halfwords copied verbatim into the runtime
    /// actor record. No consumer distinguishes them from one another, so they
    /// are returned as authored rather than named individually.
    pub serialized_state: [i16; ACTOR_SPAWN_STATE_COUNT],
    /// `+0x20`, the objective-kind mask, un-normalized. [`target_registrations`]
    /// reports the same field together with its normalized form.
    pub authored_kind_mask: u16,
    /// `+0x22`, the contact flag word, verbatim.
    pub authored_flags: u16,
    /// `+0x24`, the referenced resource name, bounded to the eight bytes the
    /// handler copies.
    pub resource_name: String,
    pub resource_name_unterminated: bool,
    /// `+0x2D`, a second eight-byte name passed to model selection together with
    /// the first. The resource opener never sees it.
    pub configuration_name: String,
    pub configuration_name_unterminated: bool,
    /// `+0x36`, bounded to `0x16` bytes, copied into the runtime actor record.
    pub label_a: String,
    /// `+0x4C`, bounded to `0x16` bytes, copied into the runtime actor record.
    pub label_b: String,
    /// Whether the two bytes from `+0x62` to the end of the fixed chunk are
    /// zero. Nothing reads them; this lets a caller check the assumption rather
    /// than trust it.
    pub unread_tail_all_zero: bool,
}

impl ActorSpawnRecord {
    /// The group index the handler actually uses.
    ///
    /// The authored byte is tested against the table width and **replaced with
    /// zero** when it is not below it, rather than rejecting the record. An
    /// out-of-range authored group therefore silently joins group zero, which no
    /// shipped record does but a modified world could.
    pub fn effective_group_index(&self) -> u8 {
        if self.authored_group_index < GROUP_TABLE_CAPACITY {
            self.authored_group_index
        } else {
            0
        }
    }

    /// Whether this record selects its group as the player's group.
    pub fn selects_player_group(&self) -> bool {
        self.role == 0
    }
}

/// A `STBL` substitution table. Entry contents have no recovered consumer, so
/// each entry keeps its raw bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubstitutionTable {
    pub chunk_offset: u64,
    pub entries: Vec<SubstitutionEntry>,
    /// Payload bytes after the last complete entry.
    pub trailing_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SubstitutionEntry {
    pub raw: [u8; SUBSTITUTION_ENTRY_LEN],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwdError {
    TruncatedHeader,
    InvalidMagic,
    DeclaredSizeTooSmall,
    DeclaredSizeOutOfBounds {
        declared: usize,
        actual: usize,
    },
    HeaderChunkBoundOutOfRange {
        bound: u32,
    },
    TruncatedChunkHeader {
        offset: usize,
    },
    InvalidChunkSize {
        offset: usize,
        size: u32,
    },
    ChunkSizeSignBitSet {
        offset: usize,
        size: u32,
    },
    ChunkSizeExceedsHeaderBound {
        offset: usize,
        size: u32,
        bound: u32,
    },
    ChunkOutOfBounds {
        offset: usize,
        size: u32,
    },
    ChunkTooSmall {
        offset: u64,
        tag: String,
        minimum: usize,
        actual: usize,
    },
    ChunkTagMismatch {
        offset: u64,
        expected: String,
        actual: String,
    },
    DeclaredChunkSizeMismatch {
        offset: u64,
        declared: usize,
        actual: usize,
    },
    FixedChunkSizeMismatch {
        offset: u64,
        tag: String,
        expected: usize,
        actual: usize,
    },
    TargetRecordTruncated {
        offset: usize,
        tag: String,
        required: usize,
        actual: usize,
    },
    ContactFlagRecordTruncated {
        offset: usize,
        tag: String,
        required: usize,
        actual: usize,
    },
    ObjectRecordTruncated {
        offset: usize,
        required: usize,
        actual: usize,
    },
}

impl Display for BwdError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => write!(formatter, "BWD header is truncated"),
            Self::InvalidMagic => write!(formatter, "invalid BWD magic"),
            Self::DeclaredSizeTooSmall => {
                write!(formatter, "BWD declared size is smaller than its header")
            }
            Self::DeclaredSizeOutOfBounds { declared, actual } => write!(
                formatter,
                "BWD declares {declared} bytes, but only {actual} are available"
            ),
            Self::HeaderChunkBoundOutOfRange { bound } => write!(
                formatter,
                "BWD header chunk bound {bound} is not representable as a positive size"
            ),
            Self::TruncatedChunkHeader { offset } => {
                write!(
                    formatter,
                    "BWD chunk header is truncated at offset {offset}"
                )
            }
            Self::InvalidChunkSize { offset, size } => {
                write!(
                    formatter,
                    "BWD chunk at offset {offset} has invalid size {size}"
                )
            }
            Self::ChunkSizeSignBitSet { offset, size } => write!(
                formatter,
                "BWD chunk at offset {offset} has size {size} with its sign bit set"
            ),
            Self::ChunkSizeExceedsHeaderBound {
                offset,
                size,
                bound,
            } => write!(
                formatter,
                "BWD chunk at offset {offset} has size {size}, above the header bound {bound}"
            ),
            Self::ChunkOutOfBounds { offset, size } => write!(
                formatter,
                "BWD chunk at offset {offset} with size {size} exceeds the declared file"
            ),
            Self::ChunkTooSmall {
                offset,
                tag,
                minimum,
                actual,
            } => write!(
                formatter,
                "BWD {tag:?} chunk at offset {offset} needs {minimum} bytes, but has {actual}"
            ),
            Self::ChunkTagMismatch {
                offset,
                expected,
                actual,
            } => write!(
                formatter,
                "BWD chunk at offset {offset} is {actual:?}, not {expected:?}"
            ),
            Self::DeclaredChunkSizeMismatch {
                offset,
                declared,
                actual,
            } => write!(
                formatter,
                "BWD chunk at offset {offset} declares {declared} bytes, but has {actual}"
            ),
            Self::FixedChunkSizeMismatch {
                offset,
                tag,
                expected,
                actual,
            } => write!(
                formatter,
                "BWD {tag:?} chunk at offset {offset} must be {expected} bytes, but is {actual}"
            ),
            Self::TargetRecordTruncated {
                offset,
                tag,
                required,
                actual,
            } => write!(
                formatter,
                "BWD {tag:?} target record at offset {offset} needs {required} bytes, but has {actual}"
            ),
            Self::ContactFlagRecordTruncated {
                offset,
                tag,
                required,
                actual,
            } => write!(
                formatter,
                "BWD {tag:?} contact flag record at offset {offset} needs {required} bytes, but has {actual}"
            ),
            Self::ObjectRecordTruncated {
                offset,
                required,
                actual,
            } => write!(
                formatter,
                "BWD object record at offset {offset} needs {required} bytes, but has {actual}"
            ),
        }
    }
}

impl Error for BwdError {}

pub fn parse(bytes: &[u8]) -> Result<BwdFile, BwdError> {
    if bytes.len() < HEADER_LEN {
        return Err(BwdError::TruncatedHeader);
    }
    if bytes.get(0..4) != Some(b"BWD\0") {
        return Err(BwdError::InvalidMagic);
    }
    let declared_size = u32_at(bytes, 4);
    let declared =
        usize::try_from(declared_size).map_err(|_| BwdError::DeclaredSizeOutOfBounds {
            declared: usize::MAX,
            actual: bytes.len(),
        })?;
    if declared < HEADER_LEN {
        return Err(BwdError::DeclaredSizeTooSmall);
    }
    if declared > bytes.len() {
        return Err(BwdError::DeclaredSizeOutOfBounds {
            declared,
            actual: bytes.len(),
        });
    }
    let max_chunk_size = u32_at(bytes, 8);
    if max_chunk_size & SIZE_SIGN_BIT != 0 {
        return Err(BwdError::HeaderChunkBoundOutOfRange {
            bound: max_chunk_size,
        });
    }

    let mut chunks = Vec::new();
    let mut offset = HEADER_LEN;
    while offset < declared {
        if declared - offset < CHUNK_HEADER_LEN {
            return Err(BwdError::TruncatedChunkHeader { offset });
        }
        let size = u32_at(bytes, offset + 4);
        if size & SIZE_SIGN_BIT != 0 {
            return Err(BwdError::ChunkSizeSignBitSet { offset, size });
        }
        if size < CHUNK_HEADER_LEN as u32 {
            return Err(BwdError::InvalidChunkSize { offset, size });
        }
        if size > max_chunk_size {
            return Err(BwdError::ChunkSizeExceedsHeaderBound {
                offset,
                size,
                bound: max_chunk_size,
            });
        }
        let size_usize =
            usize::try_from(size).map_err(|_| BwdError::ChunkOutOfBounds { offset, size })?;
        let end = offset
            .checked_add(size_usize)
            .filter(|end| *end <= declared)
            .ok_or(BwdError::ChunkOutOfBounds { offset, size })?;
        chunks.push(BwdChunk {
            tag: String::from_utf8_lossy(&bytes[offset..offset + 4]).into_owned(),
            offset: offset as u64,
            size,
        });
        offset = end;
    }

    Ok(BwdFile {
        declared_size,
        max_chunk_size,
        chunks,
        trailing_bytes: bytes.len() - declared,
    })
}

pub fn chunk_bytes<'a>(bytes: &'a [u8], chunk: &BwdChunk) -> Result<&'a [u8], BwdError> {
    let offset = usize::try_from(chunk.offset).map_err(|_| BwdError::ChunkOutOfBounds {
        offset: usize::MAX,
        size: chunk.size,
    })?;
    let size = usize::try_from(chunk.size).map_err(|_| BwdError::ChunkOutOfBounds {
        offset,
        size: chunk.size,
    })?;
    let end = offset.checked_add(size).ok_or(BwdError::ChunkOutOfBounds {
        offset,
        size: chunk.size,
    })?;
    bytes.get(offset..end).ok_or(BwdError::ChunkOutOfBounds {
        offset,
        size: chunk.size,
    })
}

/// Extracts the four BWD record families that register objective targets.
///
/// The symbolic key is the enclosing BWD resource name, supplied by the
/// archive/include layer rather than repeated in these records. Runtime slot
/// numbers also depend on mission load order, so this format-level result
/// deliberately reports the handle family without inventing a complete handle.
pub fn target_registrations(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<TargetRegistration>, BwdError> {
    let mut registrations = Vec::new();
    let mut key_source = TargetKeySource::EnclosingResource;
    for chunk in &file.chunks {
        if chunk.tag == "MTBL" {
            key_source = TargetKeySource::ReservedDollar;
            continue;
        }
        let (family, mask_offset) = match chunk.tag.as_str() {
            GAME_THING_TAG => (TargetFamily::StaticObject, 0x1a),
            NAV_POINT_TAG => (TargetFamily::Navigation, 0x22),
            NAV_OBJECT_TAG => (TargetFamily::Navigation, 0x0e),
            ACTOR_TAG => (TargetFamily::Actor, 0x20),
            _ => continue,
        };
        let record = chunk_bytes(bytes, chunk)?;
        let required = mask_offset + 2;
        if record.len() < required {
            return Err(BwdError::TargetRecordTruncated {
                offset: chunk.offset as usize,
                tag: chunk.tag.clone(),
                required,
                actual: record.len(),
            });
        }
        let authored_kind_mask = u16::from_le_bytes(
            record[mask_offset..required]
                .try_into()
                .expect("checked target mask range"),
        );
        registrations.push(TargetRegistration {
            chunk_offset: chunk.offset,
            chunk_tag: chunk.tag.clone(),
            family,
            key_source,
            authored_kind_mask,
            normalized_kind_mask: normalize_target_kind_mask(authored_kind_mask.into()),
        });
    }
    Ok(registrations)
}

/// Extracts every authored sensor-contact flag word in this resource.
///
/// Two chunk families author one: `GT\0\0` at `+0x1C` for a static-contact
/// record, and `GPS\0` at `+0x22` for an actor. Both are copied verbatim into
/// the runtime contact flag word, so this reader returns the stored `u16`
/// unchanged.
///
/// This is deliberately a separate walk from [`target_registrations`]. The
/// objective-kind mask sits two bytes earlier in each of the same two chunks and
/// **is** normalized on its way to the objective registrar; conflating the two
/// words, or normalizing this one, changes authored data. See
/// `docs/formats/bwd-contact-records.md`.
pub fn contact_flag_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<ContactFlagRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        let (family, flags_offset) = match chunk.tag.as_str() {
            GAME_THING_TAG => (
                ContactFlagFamily::StaticObject,
                GAME_THING_CONTACT_FLAGS_OFFSET,
            ),
            ACTOR_TAG => (ContactFlagFamily::Actor, ACTOR_SPAWN_CONTACT_FLAGS_OFFSET),
            _ => continue,
        };
        let record = chunk_bytes(bytes, chunk)?;
        let required = flags_offset + 2;
        if record.len() < required {
            return Err(BwdError::ContactFlagRecordTruncated {
                offset: chunk.offset as usize,
                tag: chunk.tag.clone(),
                required,
                actual: record.len(),
            });
        }
        records.push(ContactFlagRecord {
            chunk_offset: chunk.offset,
            chunk_tag: chunk.tag.clone(),
            family,
            authored_flags: u16::from_le_bytes(
                record[flags_offset..required]
                    .try_into()
                    .expect("checked contact flag range"),
            ),
        });
    }
    Ok(records)
}

/// Reads one fixed 80-byte `NAVP` chunk.
///
/// `NAVO`, the other chunk that fills a marker slot, is deliberately not read
/// by this function. It has a different, sixteen-byte layout, it writes neither
/// the owning group index nor the name, and it has zero shipped chunks; see
/// `docs/formats/bwd-navigation-markers.md`.
pub fn parse_navigation_marker(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<NavigationMarkerRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, NAV_POINT_TAG, NAV_POINT_CHUNK_LEN)?;
    let (name, name_unterminated) =
        bounded_name(&chunk[NAV_POINT_NAME_OFFSET..NAV_POINT_NAME_OFFSET + NAV_POINT_NAME_LEN]);
    Ok(NavigationMarkerRecord {
        chunk_offset,
        position_x: i32_at(chunk, 0x08),
        position_y: i32_at(chunk, 0x0c),
        position_z: i32_at(chunk, 0x10),
        scalar_16_16: i32_at(chunk, 0x14),
        slot_kind: i16_at(chunk, 0x18),
        authored_flags: u16_at(chunk, NAV_POINT_CONTACT_FLAGS_OFFSET),
        owner_handle: i16_at(chunk, 0x1c),
        owning_group_index: i16_at(chunk, 0x1e),
        authored_radius: u16_at(chunk, 0x20),
        authored_kind_mask: u16_at(chunk, 0x22),
        name,
        name_unterminated,
        unread_tail_all_zero: chunk[NAV_POINT_UNREAD_TAIL_OFFSET..]
            .iter()
            .all(|byte| *byte == 0),
    })
}

/// Collects every `NAVP` chunk in this resource, in chunk order.
///
/// The authored contact flag word is returned exactly as stored, on the same
/// rule as [`contact_flag_records`]: the loader copies it verbatim, so this
/// reader must not transform it either. That matters beyond fidelity. Bit
/// `0x0040` is authored in none of the shipped chunks and written by no runtime
/// site, yet the copy is unconditional, so a modified `NAVP` carrying it would
/// reach the runtime flag word unchanged — and this reader will surface it.
pub fn navigation_markers(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<NavigationMarkerRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != NAV_POINT_TAG {
            continue;
        }
        records.push(parse_navigation_marker(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(records)
}

/// Reads one fixed 76-byte `GT\0\0` chunk.
pub fn parse_static_object(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<StaticObjectRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, GAME_THING_TAG, GAME_THING_CHUNK_LEN)?;
    let (name, name_unterminated) =
        bounded_name(&chunk[GAME_THING_NAME_OFFSET..GAME_THING_NAME_OFFSET + GAME_THING_NAME_LEN]);
    let (alternate_name, alternate_name_unterminated) = bounded_name(
        &chunk[GAME_THING_ALTERNATE_NAME_OFFSET
            ..GAME_THING_ALTERNATE_NAME_OFFSET + GAME_THING_NAME_LEN],
    );
    Ok(StaticObjectRecord {
        chunk_offset,
        placement_key: i16_at(chunk, GAME_THING_PLACEMENT_KEY_OFFSET),
        secondary_placement_key: i16_at(chunk, GAME_THING_PLACEMENT_KEY_OFFSET + 2),
        reserved: [
            i32_at(chunk, 0x0c),
            i32_at(chunk, 0x10),
            i32_at(chunk, 0x14),
        ],
        hit_points: i16_at(chunk, 0x18),
        authored_kind_mask: u16_at(chunk, 0x1a),
        contact_flags: u16_at(chunk, GAME_THING_CONTACT_FLAGS_OFFSET),
        name,
        name_unterminated,
        alternate_name,
        alternate_name_unterminated,
    })
}

/// Collects every `GT\0\0` chunk in this resource, in chunk order.
///
/// Chunk order is the order the dispatcher constructs static contacts in, and it
/// is also what makes the binding checkable: every shipped record names the
/// placement immediately before it. See `docs/formats/bwd-contact-records.md`.
pub fn static_object_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<StaticObjectRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != GAME_THING_TAG {
            continue;
        }
        records.push(parse_static_object(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(records)
}

/// Reads one fixed 12-byte `AFFL` chunk.
pub fn parse_affiliation(chunk: &[u8], chunk_offset: u64) -> Result<AffiliationRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, AFFILIATION_TAG, AFFILIATION_CHUNK_LEN)?;
    Ok(AffiliationRecord {
        chunk_offset,
        group_index: i32_at(chunk, AFFILIATION_GROUP_OFFSET),
    })
}

/// Collects every `AFFL` chunk in this resource, in chunk order.
pub fn affiliation_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<AffiliationRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != AFFILIATION_TAG {
            continue;
        }
        records.push(parse_affiliation(chunk_bytes(bytes, chunk)?, chunk.offset)?);
    }
    Ok(records)
}

/// Reads one fixed 48-byte `PALG` chunk.
pub fn parse_palette_group(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<PaletteGroupRecord, BwdError> {
    check_fixed_chunk(
        chunk,
        chunk_offset,
        PALETTE_GROUP_TAG,
        PALETTE_GROUP_CHUNK_LEN,
    )?;
    let mut slots = [0_i16; PALETTE_GROUP_SLOT_COUNT];
    for (index, slot) in slots.iter_mut().enumerate() {
        *slot = i16_at(chunk, PALETTE_GROUP_SLOT_OFFSET + index * 2);
    }
    Ok(PaletteGroupRecord {
        chunk_offset,
        slots,
    })
}

/// Collects every `PALG` chunk in this resource, in chunk order.
pub fn palette_group_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<PaletteGroupRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != PALETTE_GROUP_TAG {
            continue;
        }
        records.push(parse_palette_group(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(records)
}

/// Reads one `GP\0\0` chunk.
pub fn parse_actor_class(chunk: &[u8], chunk_offset: u64) -> Result<ActorClassRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, ACTOR_CLASS_TAG, ACTOR_CLASS_CHUNK_LEN)?;
    Ok(ActorClassRecord {
        chunk_offset,
        leading: i16_at(chunk, 0x08),
        class: i16_at(chunk, 0x0a),
    })
}

/// Collects every `GP\0\0` chunk in this resource, in chunk order.
///
/// A chassis authors exactly one. The result is a vector rather than an option
/// because that is a corpus property, and a reader that returned one record
/// would silently discard a second.
pub fn actor_class_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<ActorClassRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != ACTOR_CLASS_TAG {
            continue;
        }
        records.push(parse_actor_class(chunk_bytes(bytes, chunk)?, chunk.offset)?);
    }
    Ok(records)
}

/// Reads one `MGDF` chunk.
///
/// The name field is everything from `+0x0a` to the end of the chunk, so the
/// chunk size is what bounds it. Reading a fixed-width name instead would
/// truncate the ten-byte form or overrun the six-byte one.
pub fn parse_model_definition(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<ModelDefinitionRecord, BwdError> {
    check_chunk(
        chunk,
        chunk_offset,
        MODEL_DEFINITION_TAG,
        MODEL_DEFINITION_MIN_CHUNK_LEN,
    )?;
    let (name, name_unterminated) = bounded_name(&chunk[0x0a..]);
    Ok(ModelDefinitionRecord {
        chunk_offset,
        selector: i16_at(chunk, 0x08),
        name,
        name_unterminated,
    })
}

/// Collects every `MGDF` chunk in this resource, in chunk order.
pub fn model_definition_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<ModelDefinitionRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != MODEL_DEFINITION_TAG {
            continue;
        }
        records.push(parse_model_definition(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(records)
}

/// Converts one stored `PLGO` component into world units.
///
/// The conversion is a single `f32` multiplication by exactly `2⁻¹⁶`. It is a
/// pure function and is deliberately not applied inside the reader: the record
/// stores an integer, and turning it into a world offset belongs to the layer
/// that also holds the build scale.
///
/// The integer-to-float conversion is the original's and is lossy above `2²⁴`,
/// which is a property of the arithmetic rather than of this function.
#[must_use]
pub fn build_bias_world_units(component: i32) -> f32 {
    component as f32 * f32::from_bits(BUILD_BIAS_SCALE_BITS)
}

/// Reads one `PLGO` chunk.
///
/// The length test is a **minimum** rather than the exact test the shipped
/// chunk families get, because no `PLGO` chunk is authored anywhere and no
/// measurement can supply a fixed size.
pub fn parse_build_bias(chunk: &[u8], chunk_offset: u64) -> Result<BuildBiasRecord, BwdError> {
    check_chunk(
        chunk,
        chunk_offset,
        BUILD_BIAS_TAG,
        BUILD_BIAS_MIN_CHUNK_LEN,
    )?;
    let mut components = [0_i32; BUILD_BIAS_AXES];
    for (index, component) in components.iter_mut().enumerate() {
        *component = i32_at(chunk, BUILD_BIAS_COMPONENT_OFFSET + index * 4);
    }
    Ok(BuildBiasRecord {
        chunk_offset,
        components,
    })
}

/// Collects every `PLGO` chunk in this resource, in chunk order.
///
/// Every shipped resource returns an empty vector. That is the expected result
/// and not a failure to find them.
pub fn build_bias_records(bytes: &[u8], file: &BwdFile) -> Result<Vec<BuildBiasRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != BUILD_BIAS_TAG {
            continue;
        }
        records.push(parse_build_bias(chunk_bytes(bytes, chunk)?, chunk.offset)?);
    }
    Ok(records)
}

/// Replays the affiliation accumulator across one resource and reports, in
/// chunk order, every `AFFL` that writes it and every `GT\0\0` that inherits
/// it.
///
/// The accumulator starts at [`UNAFFILIATED_GROUP_INDEX`] for **this resource
/// alone**. Scope is per resource because `INCL` re-enters the dispatcher: a
/// nested resource gets its own accumulator, and this one is unchanged when the
/// nested walk returns. A caller that follows includes must therefore call this
/// function again for the included resource rather than continuing the parent
/// walk, and `INCL` chunks are reported so the boundary is visible.
pub fn affiliation_scope(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<AffiliationScopeEvent>, BwdError> {
    let mut events = Vec::new();
    let mut group_index = UNAFFILIATED_GROUP_INDEX;
    for chunk in &file.chunks {
        let event = match chunk.tag.as_str() {
            AFFILIATION_TAG => {
                group_index =
                    parse_affiliation(chunk_bytes(bytes, chunk)?, chunk.offset)?.group_index;
                AffiliationScopeEvent::GroupIndexSet {
                    chunk_offset: chunk.offset,
                    group_index,
                }
            }
            GAME_THING_TAG => AffiliationScopeEvent::StaticContact {
                chunk_offset: chunk.offset,
                group_index,
            },
            INCLUDE_TAG => AffiliationScopeEvent::NestedResource {
                chunk_offset: chunk.offset,
                group_index,
            },
            _ => continue,
        };
        events.push(event);
    }
    Ok(events)
}

/// Extracts the flags copied from compiled `OBJ\0` records to runtime object
/// descriptors. Movement class is authored separately in `GP\0\0`; this
/// function deliberately exposes only the collision-category namespace.
pub fn object_records(bytes: &[u8], file: &BwdFile) -> Result<Vec<ObjectRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != OBJECT_TAG {
            continue;
        }
        let record = chunk_bytes(bytes, chunk)?;
        let required = OBJECT_FLAGS_OFFSET + 4;
        if record.len() < required {
            return Err(BwdError::ObjectRecordTruncated {
                offset: chunk.offset as usize,
                required,
                actual: record.len(),
            });
        }
        let flags = u32_at(record, OBJECT_FLAGS_OFFSET);
        records.push(ObjectRecord {
            chunk_offset: chunk.offset,
            flags,
            collision_category: (flags & 0x00f0) as u8,
            damageable_bit_authored: flags & 0x0200 != 0,
        });
    }
    Ok(records)
}

/// Reads one fixed 20-byte `INCL` chunk.
///
/// The name is bounded to the ten bytes that exist inside the chunk. The legacy
/// loader copies twelve bytes from the same offset and therefore reads two
/// bytes past the record; that over-read is not reproduced here.
pub fn parse_include(chunk: &[u8], chunk_offset: u64) -> Result<ResourceReference, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, INCLUDE_TAG, INCLUDE_CHUNK_LEN)?;
    Ok(reference_at(
        chunk,
        chunk_offset,
        ReferenceKind::Include,
        INCLUDE_ID_OFFSET,
        INCLUDE_NAME_OFFSET,
        INCLUDE_NAME_LEN,
    ))
}

/// Reads the resource reference carried by one fixed 100-byte `GPS\0` chunk.
///
/// Only the identifier and name fields are interpreted here; the rest of the
/// actor-spawn record has no recovered format claim in this reader.
pub fn parse_actor_spawn(chunk: &[u8], chunk_offset: u64) -> Result<ResourceReference, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, ACTOR_TAG, ACTOR_SPAWN_CHUNK_LEN)?;
    Ok(reference_at(
        chunk,
        chunk_offset,
        ReferenceKind::ActorSpawn,
        ACTOR_SPAWN_ID_OFFSET,
        ACTOR_SPAWN_NAME_OFFSET,
        ACTOR_SPAWN_NAME_LEN,
    ))
}

/// Reads the complete fixed 100-byte `GPS\0` actor-spawn record.
///
/// Both name fields are bounded to the eight bytes the handler copies, which is
/// narrower than the twelve the resource opener reads. That overread is a legacy
/// hazard rather than a format rule: the record's own layout gives the first name
/// nine bytes before the second name begins at `+0x2D`, so a twelve-byte copy
/// runs three bytes into the second field. It is harmless for every shipped
/// record because a terminator stops it, and it is not reproduced here.
pub fn parse_actor_spawn_record(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<ActorSpawnRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, ACTOR_TAG, ACTOR_SPAWN_CHUNK_LEN)?;
    let mut serialized_state = [0_i16; ACTOR_SPAWN_STATE_COUNT];
    for (index, halfword) in serialized_state.iter_mut().enumerate() {
        *halfword = i16_at(chunk, ACTOR_SPAWN_STATE_OFFSET + index * 2);
    }
    let (resource_name, resource_name_unterminated) = bounded_name(
        &chunk[ACTOR_SPAWN_NAME_OFFSET..ACTOR_SPAWN_NAME_OFFSET + ACTOR_SPAWN_COPIED_NAME_LEN],
    );
    let (configuration_name, configuration_name_unterminated) = bounded_name(
        &chunk[ACTOR_SPAWN_CONFIGURATION_NAME_OFFSET
            ..ACTOR_SPAWN_CONFIGURATION_NAME_OFFSET + ACTOR_SPAWN_COPIED_NAME_LEN],
    );
    let (label_a, _) = bounded_name(
        &chunk[ACTOR_SPAWN_LABEL_A_OFFSET..ACTOR_SPAWN_LABEL_A_OFFSET + ACTOR_SPAWN_LABEL_LEN],
    );
    let (label_b, _) = bounded_name(
        &chunk[ACTOR_SPAWN_LABEL_B_OFFSET..ACTOR_SPAWN_LABEL_B_OFFSET + ACTOR_SPAWN_LABEL_LEN],
    );
    Ok(ActorSpawnRecord {
        chunk_offset,
        scalar_08: i16_at(chunk, ACTOR_SPAWN_SCALAR_OFFSET),
        resource_id: i16_at(chunk, ACTOR_SPAWN_ID_OFFSET),
        authored_group_index: chunk[ACTOR_SPAWN_GROUP_OFFSET],
        formation_anchor: chunk[ACTOR_SPAWN_ANCHOR_OFFSET] == 1,
        role: chunk[ACTOR_SPAWN_ROLE_OFFSET],
        unread_0f: chunk[ACTOR_SPAWN_UNREAD_OFFSET],
        serialized_state,
        authored_kind_mask: u16_at(chunk, ACTOR_SPAWN_KIND_MASK_OFFSET),
        authored_flags: u16_at(chunk, ACTOR_SPAWN_CONTACT_FLAGS_OFFSET),
        resource_name,
        resource_name_unterminated,
        configuration_name,
        configuration_name_unterminated,
        label_a,
        label_b,
        unread_tail_all_zero: chunk[ACTOR_SPAWN_TAIL_OFFSET..]
            .iter()
            .all(|byte| *byte == 0),
    })
}

/// Collects every `GPS\0` chunk in this resource, in chunk order.
///
/// Chunk order is the order actors are created in, and the runtime assigns
/// formation slots by creation order, so the sequence is load-bearing and must
/// not be reordered or de-duplicated.
pub fn actor_spawn_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<ActorSpawnRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != ACTOR_TAG {
            continue;
        }
        records.push(parse_actor_spawn_record(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(records)
}

/// Reads one fixed 28-byte `DTBL` chunk.
pub fn parse_budget(chunk: &[u8], chunk_offset: u64) -> Result<BudgetRecord, BwdError> {
    check_fixed_chunk(chunk, chunk_offset, BUDGET_TAG, BUDGET_CHUNK_LEN)?;
    Ok(BudgetRecord {
        chunk_offset,
        budget_08: i16_at(chunk, 0x08),
        budget_0a: i16_at(chunk, 0x0a),
        budget_0c: i16_at(chunk, 0x0c),
        budget_0e: i16_at(chunk, 0x0e),
        budget_10: i16_at(chunk, 0x10),
        budget_12: i16_at(chunk, 0x12),
        budget_14: i16_at(chunk, 0x14),
        budget_16: i16_at(chunk, 0x16),
        budget_18: i32_at(chunk, 0x18),
    })
}

/// Reads one `STBL` chunk. The entry count is the payload divided by the
/// twelve-byte stride; any remainder is reported rather than interpreted.
pub fn parse_substitution_table(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<SubstitutionTable, BwdError> {
    check_chunk(chunk, chunk_offset, SUBSTITUTION_TAG, CHUNK_HEADER_LEN)?;
    let payload =
        chunk
            .len()
            .checked_sub(CHUNK_HEADER_LEN)
            .ok_or_else(|| BwdError::ChunkTooSmall {
                offset: chunk_offset,
                tag: SUBSTITUTION_TAG.to_owned(),
                minimum: CHUNK_HEADER_LEN,
                actual: chunk.len(),
            })?;
    let count = payload / SUBSTITUTION_ENTRY_LEN;
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let start = CHUNK_HEADER_LEN + index * SUBSTITUTION_ENTRY_LEN;
        entries.push(SubstitutionEntry {
            raw: chunk[start..start + SUBSTITUTION_ENTRY_LEN]
                .try_into()
                .expect("checked substitution entry range"),
        });
    }
    Ok(SubstitutionTable {
        chunk_offset,
        entries,
        trailing_bytes: payload % SUBSTITUTION_ENTRY_LEN,
    })
}

/// Collects every reference this resource makes to another BWD resource, in
/// chunk order. Ingest order is the order of this list.
pub fn resource_references(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<ResourceReference>, BwdError> {
    let mut references = Vec::new();
    for chunk in &file.chunks {
        let record = match chunk.tag.as_str() {
            INCLUDE_TAG => parse_include(chunk_bytes(bytes, chunk)?, chunk.offset)?,
            ACTOR_TAG => parse_actor_spawn(chunk_bytes(bytes, chunk)?, chunk.offset)?,
            _ => continue,
        };
        references.push(record);
    }
    Ok(references)
}

/// Collects every `DTBL` chunk in this resource.
pub fn budget_records(bytes: &[u8], file: &BwdFile) -> Result<Vec<BudgetRecord>, BwdError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != BUDGET_TAG {
            continue;
        }
        records.push(parse_budget(chunk_bytes(bytes, chunk)?, chunk.offset)?);
    }
    Ok(records)
}

/// Collects every `STBL` chunk in this resource.
pub fn substitution_tables(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<SubstitutionTable>, BwdError> {
    let mut tables = Vec::new();
    for chunk in &file.chunks {
        if chunk.tag != SUBSTITUTION_TAG {
            continue;
        }
        tables.push(parse_substitution_table(
            chunk_bytes(bytes, chunk)?,
            chunk.offset,
        )?);
    }
    Ok(tables)
}

/// Reproduces the legacy loader's objective-family expansion.
pub fn normalize_target_kind_mask(mut mask: u32) -> u32 {
    if mask & 0x730 != 0 {
        mask |= 0x730;
    }
    if mask & 0x3 != 0 {
        mask |= 0x3;
    }
    mask
}

/// Classifies how a reference asks for its target to be located.
pub fn classify_reference(resource_id: i16, name: &str) -> ReferenceResolution {
    if name.as_bytes().first() == Some(&DYNAMIC_NAME_MARKER) {
        ReferenceResolution::DynamicSubstitution
    } else if resource_id == -1 || resource_id == -2 {
        ReferenceResolution::ByName
    } else {
        ReferenceResolution::ById
    }
}

fn reference_at(
    chunk: &[u8],
    chunk_offset: u64,
    kind: ReferenceKind,
    id_offset: usize,
    name_offset: usize,
    name_len: usize,
) -> ResourceReference {
    let resource_id = i16_at(chunk, id_offset);
    let (name, name_unterminated) = bounded_name(&chunk[name_offset..name_offset + name_len]);
    let resolution = classify_reference(resource_id, &name);
    ResourceReference {
        chunk_offset,
        kind,
        resource_id,
        name,
        name_unterminated,
        resolution,
    }
}

fn bounded_name(field: &[u8]) -> (String, bool) {
    match field.iter().position(|byte| *byte == 0) {
        Some(end) => (String::from_utf8_lossy(&field[..end]).into_owned(), false),
        None => (String::from_utf8_lossy(field).into_owned(), true),
    }
}

fn check_chunk(chunk: &[u8], chunk_offset: u64, tag: &str, minimum: usize) -> Result<(), BwdError> {
    if chunk.len() < CHUNK_HEADER_LEN || chunk.len() < minimum {
        return Err(BwdError::ChunkTooSmall {
            offset: chunk_offset,
            tag: tag.to_owned(),
            minimum: minimum.max(CHUNK_HEADER_LEN),
            actual: chunk.len(),
        });
    }
    if &chunk[0..4] != tag.as_bytes() {
        return Err(BwdError::ChunkTagMismatch {
            offset: chunk_offset,
            expected: tag.to_owned(),
            actual: String::from_utf8_lossy(&chunk[0..4]).into_owned(),
        });
    }
    let declared = usize::try_from(u32_at(chunk, 4)).unwrap_or(usize::MAX);
    if declared != chunk.len() {
        return Err(BwdError::DeclaredChunkSizeMismatch {
            offset: chunk_offset,
            declared,
            actual: chunk.len(),
        });
    }
    Ok(())
}

fn check_fixed_chunk(
    chunk: &[u8],
    chunk_offset: u64,
    tag: &str,
    expected: usize,
) -> Result<(), BwdError> {
    check_chunk(chunk, chunk_offset, tag, expected)?;
    if chunk.len() != expected {
        return Err(BwdError::FixedChunkSizeMismatch {
            offset: chunk_offset,
            tag: tag.to_owned(),
            expected,
            actual: chunk.len(),
        });
    }
    Ok(())
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("checked range"))
}

fn i16_at(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("checked range"))
}

/// The complete `PLNT` chunk size, tag and length header included.
pub const PLANET_CHUNK_LEN: usize = 80;
/// The tag of the per-map planet record.
pub const PLANET_TAG: &str = "PLNT";

/// The fields of the planet record this project reads: the gravity multiplier
/// at `+0x08`, in `16.16`, the jump climb divisor at `+0x28`, the ground quad's
/// gate at `+0x48`, the radar's floor at `+0x30`, and the damage appearance's
/// branch at `+0x3C`.
///
/// **The record has eighteen fields and thirteen of them are not read here.**
/// Their offsets, statuses and value distributions are in
/// `docs/formats/bwd-environment-records.md`; four have a confirmed consumer, ten
/// have a traced destination and no decompiled reader, and three are zero in all
/// sixty-eight records. This returns the one whose whole dataflow is reproduced,
/// rather than a struct of fields nothing can use yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanetRecord {
    /// The stored `16.16` multiplier, **not** a magnitude. Six values occur
    /// across the sixty-eight shipped records, from 19,660 to 78,643.
    pub gravity_multiplier: i32,
    /// `+0x28`, the divisor in the rising-jump correction, **as a whole number
    /// rather than a fixed-point one**.
    ///
    /// `0x10071029` loads it with `fild` and stores it unscaled, and the store is
    /// guarded on the field being positive — so a record authoring zero or less
    /// leaves the compiled default of `100,000` standing. **No shipped record
    /// does**: all sixty-eight author a positive value and fifty-seven of them
    /// author `50,000`, so the compiled default is dead on shipped data in exactly
    /// the way the gravity multiplier's is.
    ///
    /// It sets the terminal climb of a jump outright, at `divisor / 3620` units a
    /// tick. See `mercs_sim::movement::classic_jump_jet_acceleration`.
    pub climb_divisor: i32,
    /// `+0x48`, the ground quad's authored gate, **stored exactly as authored**.
    ///
    /// **It is a negation, and the polarity is the trap.** `0x10070FFF` compares
    /// the field against zero and `sete` writes the *complement* into the
    /// renderer's own gate at `0x1009E930`, which `0x1005579B` tests before it
    /// builds the quad. So a zero draws the floor and a one suppresses it, and
    /// the natural reading of a one-valued flag as "enable" is exactly
    /// backwards. Ask [`PlanetRecord::draws_ground_quad`] rather than the field.
    ///
    /// 64 of the 68 shipped records author zero and 4 author one.
    pub ground_quad_gate: i32,
    /// `+0x30`, **the radar's floor**: the world height the radar's plan
    /// reaches down to, in world units, stored as authored.
    ///
    /// The loader stores it at `0x100AF974` (`0x10071055`), the radar's
    /// initialiser takes a thousand off it (`0x1004F548`), and the radar's
    /// frame (`0x1004F951`–`0x1004F96E`) extends the plan's far distance
    /// by it when it is negative: the far is `range − floor`, so a plan
    /// whose camera sits `range` above `y = 0` reaches the terrain below
    /// zero. Zero or positive leaves the far at the range. See
    /// `docs/behavior/hud.md`, *The radar*.
    pub radar_floor: i32,
    /// `+0x3C`, **which way a damaged Mech's parts go**, stored raw.
    ///
    /// The loader writes it unchanged to `0x100A6710` (`0x10070FCB`) and the
    /// only reader is the surface filter's damage fold at `0x1001B5C7`: zero
    /// takes the branch that collapses a hurt section to black, non-zero the
    /// one that washes it towards full brightness. **It is stored raw and not
    /// negated**, unlike the four boolean-shaped fields around it, so the
    /// natural reading is the right one here and the ground quad's is not.
    ///
    /// 47 of the 68 shipped records author zero and 21 author one. Ask
    /// [`PlanetRecord::damage_brightens`] rather than the field.
    pub damage_appearance: i32,
    /// `+0x38`, **whether a life-support critical kills the Mech**, and it is
    /// a negation like the ground quad's.
    ///
    /// `0x10070FBE` compares the field against zero and `sete` writes the
    /// *complement* into `0x100A6BC4`; the only reader that matters is the
    /// critical handler's life-support arm at `0x10037504`, which calls
    /// full-unit destruction when that global is set. So a **zero** here is
    /// what makes the arm fatal and a one is what disables it.
    ///
    /// **Every shipped record authors one**, so the arm never fires. Ask
    /// [`PlanetRecord::life_support_critical_is_fatal`] rather than the field,
    /// and see `mercs-assets/tests/integration/corpus_planet_gates.rs` for the census.
    pub life_support_gate: i32,
    /// `+0x34`, **the slope limit**, stored raw: the loader scales it by
    /// `2^-16` into `[0x10099FEC]` where it is positive (`0x1007105B`-
    /// `0x10071070`), and both builds' slope term acts only where the
    /// heading's slope passes that (ADR 0174). Of the 68 records only
    /// `SPA1PLT1`'s authors one, `6553` (0.1); the others leave the compiled
    /// 0.125. See `mercs_sim::slope_pull::slope_limit`.
    pub slope_limit: i32,
}

impl PlanetRecord {
    /// Whether a hurt section's parts are washed **towards full brightness**
    /// rather than collapsed to black. See
    /// [`PlanetRecord::damage_appearance`].
    #[must_use]
    pub fn damage_brightens(&self) -> bool {
        self.damage_appearance != 0
    }

    /// Whether a life-support critical destroys the Mech on this map.
    ///
    /// The negation, in one place. **No shipped map returns `true`.** See
    /// [`PlanetRecord::life_support_gate`].
    #[must_use]
    pub fn life_support_critical_is_fatal(&self) -> bool {
        self.life_support_gate == 0
    }

    /// Whether this map draws the flat ground quad at `Y = 0`.
    ///
    /// The negation, in one place, so that no caller has to remember which way
    /// round it runs. See [`PlanetRecord::ground_quad_gate`].
    #[must_use]
    pub fn draws_ground_quad(&self) -> bool {
        self.ground_quad_gate == 0
    }
}

/// The whole `PLNT` chunk of one `BWD` resource, tag and length header
/// included, if it carries one of the record's length: the bytes a
/// correction fingerprints before it overrides a field (wave 5, S10:
/// `mercs_app::ground`'s floor repair).
#[must_use]
pub fn planet_chunk(bytes: &[u8]) -> Option<&[u8]> {
    let file = parse(bytes).ok()?;
    let chunk = file.chunks.iter().find(|chunk| chunk.tag == PLANET_TAG)?;
    if chunk.size as usize != PLANET_CHUNK_LEN {
        return None;
    }
    let at = usize::try_from(chunk.offset).ok()?;
    bytes.get(at..at + PLANET_CHUNK_LEN)
}

/// Read the `PLNT` record out of one `BWD` resource, if it carries one.
///
/// Sixty-eight of the archive's resources do, one per map, and a mission scene's
/// resource closure contains exactly one of them.
pub fn parse_planet(bytes: &[u8]) -> Option<PlanetRecord> {
    let file = parse(bytes).ok()?;
    let chunk = file.chunks.iter().find(|chunk| chunk.tag == PLANET_TAG)?;
    if chunk.size as usize != PLANET_CHUNK_LEN {
        return None;
    }
    let at = usize::try_from(chunk.offset).ok()?;
    let record = bytes.get(at..at + PLANET_CHUNK_LEN)?;
    let field = |offset: usize| {
        i32::from_le_bytes([
            record[offset],
            record[offset + 1],
            record[offset + 2],
            record[offset + 3],
        ])
    };
    Some(PlanetRecord {
        gravity_multiplier: field(0x08),
        climb_divisor: field(0x28),
        ground_quad_gate: field(0x48),
        radar_floor: field(0x30),
        damage_appearance: field(0x3C),
        life_support_gate: field(0x38),
        slope_limit: field(0x34),
    })
}

/// The complete `VIEW` chunk size, tag and length header included.
pub const VIEW_CHUNK_LEN: usize = 16;
/// The tag of the per-map view record.
pub const VIEW_TAG: &str = "VIEW";

/// The view record's two fields: the frame's **near and far draw distances**,
/// in world units.
///
/// **Read at the chunk handler, `0x100710D3`–`0x100710EB`.** The `VIEW` arm of
/// the world loader's chunk dispatcher loads `+0x08` with `fild` and stores it
/// at `0x1009E864`, and `+0x0C` the same way at `0x1009E868`. Those are the
/// `+0x3C` and `+0x40` fields of the engine's own view block at `0x1009E828`
/// — the block `0x1009E90C` points at and every frame's view set-up
/// (`0x1006A310`) copies into the per-frame globals: `+0x3C` becomes the near
/// distance at `0x100B6850` and `+0x40` the far distance at `0x100B67F8`. The
/// node cull (`0x1006AD7B`) rejects a scene node whose bounding sphere lies
/// wholly beyond the far distance, and the face emitter (`0x10056EB6`)
/// rejects a face whose every vertex does. So the second field is **how far
/// the world is drawn**. `docs/reverse-engineering/frame-draw-reach.md` has
/// the whole chain.
///
/// The block's static values, which stand where a closure carries no `VIEW`,
/// are `64.0` and `150,000.0`. Every one of the 68 shipped planet-family
/// resources authors 64 for the near and one of ten values from 40,000 to
/// 640,000 for the far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRecord {
    /// `+0x08`, the near draw distance, as authored.
    pub near: i32,
    /// `+0x0C`, the far draw distance, as authored.
    pub far: i32,
}

impl ViewRecord {
    /// The engine's own values, from the static view block at `0x1009E828`:
    /// what stands until a `VIEW` record is loaded over them.
    pub const STATIC: Self = Self {
        near: 64,
        far: 150_000,
    };
}

/// Read the `VIEW` record out of one BWD resource, or `None` where the resource
/// carries none or carries one of the wrong size.
#[must_use]
pub fn parse_view(bytes: &[u8]) -> Option<ViewRecord> {
    let file = parse(bytes).ok()?;
    let chunk = file.chunks.iter().find(|chunk| chunk.tag == VIEW_TAG)?;
    if chunk.size as usize != VIEW_CHUNK_LEN {
        return None;
    }
    let at = usize::try_from(chunk.offset).ok()?;
    let record = bytes.get(at..at + VIEW_CHUNK_LEN)?;
    Some(ViewRecord {
        near: i32_at(record, 0x08),
        far: i32_at(record, 0x0C),
    })
}

/// The `WTHR` chunk's tag (N17, `docs/reverse-engineering/weather.md`).
pub const WEATHER_TAG: &str = "WTHR";
/// The whole chunk, its header included: the shipped size, and the least a
/// reader needs for the fields below.
pub const WEATHER_CHUNK_LEN: usize = 0x950;
const WEATHER_LEAST: usize = 8 + 0xB4;

/// **What falls in a mission** (N17): the `WTHR` chunk, which both builds'
/// chunk loaders hand to one handler (16-bit `0x1006EB46` from
/// `0x100736D4`; 8-bit `0x10062570` from `0x1006576A`). Fields as that
/// handler reads them, offsets from the chunk's body (after its 8-byte
/// header): `+0x00` the kind, `2` one fall and anything else the other;
/// `+0x04` flags that say which of the rest are authored (`1` a 32-entry
/// colour table at `+0x08`, `4` the rate at `+0xB0`, `8` the velocity at
/// `+0xA4`), each falling back to the handler's defaults where clear.
/// Eight resources author one: kind 1 on the three `WOL` maps that also
/// loop a sound named `rain`, kind 2 on three `IVA` and two `MCC` maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherRecord {
    pub kind: i32,
    pub flags: i32,
    /// The authored velocity, world units a second (`+0xA4`, `+0xA8`,
    /// `+0xAC`), where flag `8` is set.
    pub velocity: Option<[i32; 3]>,
    /// The authored rate, falls spawned a second in each of the nine cells
    /// round the eye (`+0xB0`), where flag `4` is set.
    pub rate: Option<i32>,
    /// The first entry of the colour table (a palette index), where flag
    /// `1` is set.
    pub first_colour: Option<i32>,
    /// The whole colour table, 32 palette indices from `+0x08`, where flag
    /// `1` is set (W7): the snow's and the ash's colour by depth, nearest
    /// first, in the 8-bit build.
    pub colours: Option<[i32; 32]>,
}

/// **The handler's default colour table** (both builds' load,
/// `0x1006E1E6`/`0x10061F80`): 254 down to 247, then 239 down to 232, each
/// twice, which every cell takes before a record's flag `1` replaces it.
pub const WEATHER_DEFAULT_COLOURS: [i32; 32] = [
    254, 254, 253, 253, 252, 252, 251, 251, 250, 250, 249, 249, 248, 248, 247, 247, 239, 239, 238,
    238, 237, 237, 236, 236, 235, 235, 234, 234, 233, 233, 232, 232,
];

impl WeatherRecord {
    /// The handler's own defaults where a field is not authored: a rate of
    /// 14 a second a cell, and a fall straight down at 10,000 units a
    /// second for kind 1 and 5,000 for kind 2 (both builds:
    /// `0x1006ED43`/`0x10062666`, and the kind's speed set beside the kind
    /// at `0x1006EB74`/`0x10062589`).
    #[must_use]
    pub fn rate_or_default(&self) -> i32 {
        self.rate.unwrap_or(14)
    }

    #[must_use]
    pub fn velocity_or_default(&self) -> [i32; 3] {
        self.velocity
            .unwrap_or([0, if self.kind == 2 { -5_000 } else { -10_000 }, 0])
    }

    /// The colour table, or the handler's default where none is authored.
    #[must_use]
    pub fn colours_or_default(&self) -> [i32; 32] {
        self.colours.unwrap_or(WEATHER_DEFAULT_COLOURS)
    }
}

/// Read the `WTHR` record out of one BWD resource, or `None` where it
/// carries none or one too short to hold the handler's fields.
#[must_use]
pub fn parse_weather(bytes: &[u8]) -> Option<WeatherRecord> {
    let file = parse(bytes).ok()?;
    let chunk = file.chunks.iter().find(|chunk| chunk.tag == WEATHER_TAG)?;
    if (chunk.size as usize) < WEATHER_LEAST {
        return None;
    }
    let at = usize::try_from(chunk.offset).ok()?;
    let record = bytes.get(at..at + WEATHER_LEAST)?;
    let body = |offset: usize| i32_at(record, 8 + offset);
    let flags = body(0x04);
    Some(WeatherRecord {
        kind: body(0x00),
        flags,
        velocity: (flags & 8 != 0).then(|| [body(0xA4), body(0xA8), body(0xAC)]),
        rate: (flags & 4 != 0).then(|| body(0xB0)),
        first_colour: (flags & 1 != 0).then(|| body(0x08)),
        colours: (flags & 1 != 0).then(|| std::array::from_fn(|k| body(0x08 + 4 * k))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the declared size and the header chunk bound of a fixture.
    fn finish(bytes: &mut [u8], max_chunk_size: u32) {
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&max_chunk_size.to_le_bytes());
    }

    fn header() -> Vec<u8> {
        vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0]
    }

    fn push_chunk(bytes: &mut Vec<u8>, tag: &[u8; 4], size: usize) -> usize {
        let start = bytes.len();
        bytes.resize(start + size, 0);
        bytes[start..start + 4].copy_from_slice(tag);
        bytes[start + 4..start + 8].copy_from_slice(&(size as u32).to_le_bytes());
        start
    }

    /// A `PLNT` fixture carrying one authored value at one offset.
    fn planet_with(offset: usize, value: i32) -> Vec<u8> {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"PLNT", PLANET_CHUNK_LEN);
        bytes[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        finish(&mut bytes, PLANET_CHUNK_LEN as u32);
        bytes
    }

    /// **The ground quad's gate is a negation, and this is the test that says
    /// so.** Zero draws the floor and one suppresses it; reading the field as an
    /// enable flag gets both maps exactly wrong, and 64 of the 68 shipped
    /// records author the value that looks like "off".
    #[test]
    fn the_ground_quad_gate_draws_on_zero_and_suppresses_on_one() {
        let drawn = parse_planet(&planet_with(0x48, 0)).expect("a PLNT record");
        assert_eq!(drawn.ground_quad_gate, 0);
        assert!(drawn.draws_ground_quad());

        let suppressed = parse_planet(&planet_with(0x48, 1)).expect("a PLNT record");
        assert_eq!(suppressed.ground_quad_gate, 1);
        assert!(!suppressed.draws_ground_quad());
    }

    /// **The chunk a fingerprint reads is the record's whole chunk**, its
    /// header included, and the field it overrides lies inside it.
    #[test]
    fn the_planet_chunk_is_the_whole_record() {
        let resource = planet_with(0x48, 1);
        let chunk = planet_chunk(&resource).expect("a PLNT chunk");
        assert_eq!(chunk.len(), PLANET_CHUNK_LEN);
        assert_eq!(&chunk[..4], PLANET_TAG.as_bytes());
        assert_eq!(chunk[0x48], 1);
    }

    /// The three read fields come from three different offsets, so a record that
    /// authors one must not move the others. This is the check that the offsets
    /// did not shift when the third was added.
    #[test]
    fn the_planet_records_three_read_fields_are_independent() {
        let record = parse_planet(&planet_with(0x28, 50_000)).expect("a PLNT record");
        assert_eq!(record.climb_divisor, 50_000);
        assert_eq!(record.gravity_multiplier, 0);
        assert_eq!(record.ground_quad_gate, 0);
    }

    /// **The weather record** (N17): the kind and flags, and only the
    /// fields its flags say are authored; the handler's defaults for the
    /// rest; a chunk too short for the handler's fields is refused.
    #[test]
    fn the_weather_record_reads_what_its_flags_author() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"WTHR", WEATHER_CHUNK_LEN);
        let body = start + 8;
        let put = |bytes: &mut Vec<u8>, at: usize, v: i32| {
            bytes[body + at..body + at + 4].copy_from_slice(&v.to_le_bytes());
        };
        put(&mut bytes, 0x00, 2);
        put(&mut bytes, 0x04, 13);
        for k in 0..32 {
            put(&mut bytes, 0x08 + 4 * k, 208 + (k as i32) / 2);
        }
        put(&mut bytes, 0xA4, 5_000);
        put(&mut bytes, 0xA8, -5_000);
        put(&mut bytes, 0xB0, 15);
        finish(&mut bytes, WEATHER_CHUNK_LEN as u32);
        let record = parse_weather(&bytes).expect("a record");
        assert_eq!(
            record,
            WeatherRecord {
                kind: 2,
                flags: 13,
                velocity: Some([5_000, -5_000, 0]),
                rate: Some(15),
                first_colour: Some(208),
                colours: Some(std::array::from_fn(|k| 208 + (k as i32) / 2)),
            }
        );
        assert_eq!(record.rate_or_default(), 15);
        assert_eq!(record.colours_or_default()[31], 223);

        let mut plain = header();
        let start = push_chunk(&mut plain, b"WTHR", WEATHER_CHUNK_LEN);
        plain[start + 8..start + 12].copy_from_slice(&1i32.to_le_bytes());
        finish(&mut plain, WEATHER_CHUNK_LEN as u32);
        let record = parse_weather(&plain).expect("a record");
        assert_eq!((record.kind, record.velocity, record.rate), (1, None, None));
        assert_eq!(record.velocity_or_default(), [0, -10_000, 0]);
        assert_eq!(record.rate_or_default(), 14);
        assert_eq!(record.colours, None);
        assert_eq!(record.colours_or_default(), WEATHER_DEFAULT_COLOURS);

        let mut short = header();
        push_chunk(&mut short, b"WTHR", 64);
        finish(&mut short, 64);
        assert_eq!(parse_weather(&short), None);
        assert_eq!(parse_weather(&planet_with(0x48, 0)), None);
    }

    /// The view record's two fields are the near and far draw distances, at
    /// `+0x08` and `+0x0C` of a sixteen-byte chunk; a chunk of another size is
    /// refused rather than read short.
    #[test]
    fn the_view_record_reads_near_and_far_and_refuses_the_wrong_size() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"VIEW", VIEW_CHUNK_LEN);
        bytes[start + 0x08..start + 0x0C].copy_from_slice(&64i32.to_le_bytes());
        bytes[start + 0x0C..start + 0x10].copy_from_slice(&128_000i32.to_le_bytes());
        finish(&mut bytes, VIEW_CHUNK_LEN as u32);
        assert_eq!(
            parse_view(&bytes),
            Some(ViewRecord {
                near: 64,
                far: 128_000
            })
        );

        let mut short = header();
        push_chunk(&mut short, b"VIEW", 12);
        finish(&mut short, 12);
        assert_eq!(parse_view(&short), None);
        assert_eq!(
            parse_view(&planet_with(0x48, 0)),
            None,
            "no VIEW, no record"
        );
        assert_eq!(ViewRecord::STATIC.far, 150_000);
    }

    #[test]
    fn parses_chunks_whose_sizes_include_their_headers() {
        let bytes = [
            b'B', b'W', b'D', 0, 32, 0, 0, 0, 12, 0, 0, 0, b'R', b'E', b'V', 0, 12, 0, 0, 0, b'1',
            b'.', b'0', 0, b'T', b'E', b'S', b'T', 8, 0, 0, 0, 0xaa, 0xbb,
        ];
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.declared_size, 32);
        assert_eq!(parsed.max_chunk_size, 12);
        assert_eq!(parsed.chunks.len(), 2);
        assert_eq!(parsed.chunks[1].offset, 24);
        assert_eq!(chunk_bytes(&bytes, &parsed.chunks[0]).unwrap().len(), 12);
        assert_eq!(parsed.trailing_bytes, 2);
        assert_eq!(parsed.largest_chunk_size(), 12);
        assert!(parsed.header_bound_matches_largest_chunk());
    }

    /// **Every malformed input is refused with its own error** (the tests'
    /// audit, 2026-12-08: 19 tests of one shape folded into a row each). A
    /// row is the test it replaces, the error the reader gave (`None` when it
    /// gave none) and the error it must give; a boundary's two sides are
    /// adjacent rows. The legacy walk's own checks, which this reader
    /// tightens: it tests the header bound with a signed comparison and the
    /// lower bound unsigned, so a size with bit 31 set passes both; and it
    /// only requires a chunk header to start inside the declared size, where
    /// this reader requires the chunk to end inside it. `GT\0\0` needs `0x1E`
    /// bytes and `GPS\0` `0x24`; `NAVP` is 80 bytes, `AFFL` twelve in all 36
    /// shipped chunks and `PALG` 48 in all 27, and a chunk one byte either
    /// side is refused rather than read short or long.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn rejects_what_it_should() {
        let mut rows: Vec<(String, Option<BwdError>, BwdError)> = Vec::new();
        let mut row = |test: &str, got: Option<BwdError>, want: BwdError| {
            rows.push((test.to_owned(), got, want));
        };
        row(
            "rejects_a_chunk_beyond_the_declared_file",
            parse(&[
                b'B', b'W', b'D', 0, 20, 0, 0, 0, 12, 0, 0, 0, b'B', b'A', b'D', b'!', 12, 0, 0, 0,
            ])
            .err(),
            BwdError::ChunkOutOfBounds {
                offset: 12,
                size: 12,
            },
        );
        row(
            "rejects_a_chunk_one_byte_above_the_header_bound",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"TEST", 17);
                bytes.resize(48, 0);
                finish(&mut bytes, 16);
                parse(&bytes).err()
            },
            BwdError::ChunkSizeExceedsHeaderBound {
                offset: 12,
                size: 17,
                bound: 16,
            },
        );
        row(
            "rejects_a_chunk_size_below_the_chunk_header",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"TEST", 8);
                bytes[16..20].copy_from_slice(&7_u32.to_le_bytes());
                finish(&mut bytes, 16);
                parse(&bytes).err()
            },
            BwdError::InvalidChunkSize {
                offset: 12,
                size: 7,
            },
        );
        row(
            "rejects_a_chunk_size_with_the_sign_bit_set",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"TEST", 8);
                bytes[16..20].copy_from_slice(&0x8000_0000_u32.to_le_bytes());
                let declared = bytes.len() as u32;
                bytes[4..8].copy_from_slice(&declared.to_le_bytes());
                bytes[8..12].copy_from_slice(&0x7fff_ffff_u32.to_le_bytes());
                parse(&bytes).err()
            },
            BwdError::ChunkSizeSignBitSet {
                offset: 12,
                size: 0x8000_0000,
            },
        );
        row(
            "rejects_a_header_bound_with_the_sign_bit_set",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"TEST", 8);
                finish(&mut bytes, 0x8000_0000);
                parse(&bytes).err()
            },
            BwdError::HeaderChunkBoundOutOfRange { bound: 0x8000_0000 },
        );
        row(
            "rejects_a_final_chunk_that_ends_past_the_declared_size",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"AAAA", 16);
                push_chunk(&mut bytes, b"BBBB", 16);
                finish(&mut bytes, 16);
                // The second chunk's header inside the declared size, its payload past it.
                bytes[4..8].copy_from_slice(&36_u32.to_le_bytes());
                parse(&bytes).err()
            },
            BwdError::ChunkOutOfBounds {
                offset: 28,
                size: 16,
            },
        );
        row(
            "rejects_a_declared_size_larger_than_the_buffer",
            {
                let mut bytes = header();
                push_chunk(&mut bytes, b"TEST", 8);
                finish(&mut bytes, 8);
                bytes[4..8].copy_from_slice(&24_u32.to_le_bytes());
                parse(&bytes).err()
            },
            BwdError::DeclaredSizeOutOfBounds {
                declared: 24,
                actual: 20,
            },
        );
        for (tag, size, required) in [
            (*b"GT\0\0", 0x1b_usize, 0x1e_usize),
            (*b"GPS\0", 0x21, 0x24),
        ] {
            let mut bytes = header();
            let start = push_chunk(&mut bytes, &tag, size);
            finish(&mut bytes, size as u32);
            let file = parse(&bytes).unwrap();
            assert_eq!(
                file.chunks.len(),
                1,
                "rejects_contact_flag_records_truncated_before_their_flag_word: one chunk"
            );
            row(
                "rejects_contact_flag_records_truncated_before_their_flag_word",
                contact_flag_records(&bytes, &file).err(),
                BwdError::ContactFlagRecordTruncated {
                    offset: start,
                    tag: String::from_utf8_lossy(&tag).into_owned(),
                    required,
                    actual: size,
                },
            );
        }
        let chunk = |tag: &[u8; 4], size: usize, declared: usize| {
            let mut chunk = vec![0_u8; size];
            chunk[0..4].copy_from_slice(tag);
            chunk[4..8].copy_from_slice(&(declared as u32).to_le_bytes());
            chunk
        };
        row(
            "rejects_an_include_chunk_that_is_not_twenty_bytes",
            parse_include(&chunk(b"INCL", 19, 19), 12).err(),
            BwdError::ChunkTooSmall {
                offset: 12,
                tag: "INCL".to_owned(),
                minimum: INCLUDE_CHUNK_LEN,
                actual: 19,
            },
        );
        row(
            "rejects_a_substitution_table_shorter_than_a_chunk_header",
            {
                let mut chunk = vec![0_u8; 7];
                chunk[0..4].copy_from_slice(b"STBL");
                chunk[4..7].copy_from_slice(&[7, 0, 0]);
                parse_substitution_table(&chunk, 12).err()
            },
            BwdError::ChunkTooSmall {
                offset: 12,
                tag: "STBL".to_owned(),
                minimum: CHUNK_HEADER_LEN,
                actual: 7,
            },
        );
        row(
            "rejects_a_budget_chunk_shorter_than_the_fixed_record",
            parse_budget(&chunk(b"DTBL", 27, 27), 12).err(),
            BwdError::ChunkTooSmall {
                offset: 12,
                tag: "DTBL".to_owned(),
                minimum: BUDGET_CHUNK_LEN,
                actual: 27,
            },
        );
        // A fixed-size chunk one byte either side of its size.
        let short_or_long = |tag: &str, length: usize, size: usize| {
            if size < length {
                BwdError::ChunkTooSmall {
                    offset: 12,
                    tag: tag.to_owned(),
                    minimum: length,
                    actual: size,
                }
            } else {
                BwdError::FixedChunkSizeMismatch {
                    offset: 12,
                    tag: tag.to_owned(),
                    expected: length,
                    actual: size,
                }
            }
        };
        for size in [NAV_POINT_CHUNK_LEN - 1, NAV_POINT_CHUNK_LEN + 1] {
            row(
                "rejects_a_navp_chunk_that_is_not_eighty_bytes",
                parse_navigation_marker(&chunk(b"NAVP", size, size), 12).err(),
                short_or_long(NAV_POINT_TAG, NAV_POINT_CHUNK_LEN, size),
            );
        }
        for size in [AFFILIATION_CHUNK_LEN - 1, AFFILIATION_CHUNK_LEN + 1] {
            row(
                "rejects_affiliation_chunks_that_are_not_twelve_bytes",
                parse_affiliation(&chunk(b"AFFL", size, size), 12).err(),
                short_or_long(AFFILIATION_TAG, AFFILIATION_CHUNK_LEN, size),
            );
        }
        for size in [PALETTE_GROUP_CHUNK_LEN - 1, PALETTE_GROUP_CHUNK_LEN + 1] {
            row(
                "rejects_palette_group_chunks_that_are_not_forty_eight_bytes",
                parse_palette_group(&chunk(b"PALG", size, size), 12).err(),
                short_or_long(PALETTE_GROUP_TAG, PALETTE_GROUP_CHUNK_LEN, size),
            );
        }
        row(
            "rejects_a_palette_group_chunk_whose_declared_size_disagrees",
            parse_palette_group(&chunk(b"PALG", PALETTE_GROUP_CHUNK_LEN, 40), 12).err(),
            BwdError::DeclaredChunkSizeMismatch {
                offset: 12,
                declared: 40,
                actual: PALETTE_GROUP_CHUNK_LEN,
            },
        );
        row(
            "rejects_a_chunk_of_another_tag_offered_as_a_palette_group",
            parse_palette_group(
                &chunk(b"BLKX", PALETTE_GROUP_CHUNK_LEN, PALETTE_GROUP_CHUNK_LEN),
                12,
            )
            .err(),
            BwdError::ChunkTagMismatch {
                offset: 12,
                expected: PALETTE_GROUP_TAG.to_owned(),
                actual: "BLKX".to_owned(),
            },
        );
        row(
            "rejects_a_build_bias_chunk_too_short_for_its_three_components",
            parse_build_bias(
                &chunk(
                    b"PLGO",
                    BUILD_BIAS_MIN_CHUNK_LEN - 1,
                    BUILD_BIAS_MIN_CHUNK_LEN - 1,
                ),
                12,
            )
            .err(),
            BwdError::ChunkTooSmall {
                offset: 12,
                tag: BUILD_BIAS_TAG.to_owned(),
                minimum: BUILD_BIAS_MIN_CHUNK_LEN,
                actual: BUILD_BIAS_MIN_CHUNK_LEN - 1,
            },
        );
        row(
            "rejects_a_build_bias_chunk_whose_declared_size_disagrees",
            parse_build_bias(&chunk(b"PLGO", BUILD_BIAS_MIN_CHUNK_LEN, 12), 12).err(),
            BwdError::DeclaredChunkSizeMismatch {
                offset: 12,
                declared: 12,
                actual: BUILD_BIAS_MIN_CHUNK_LEN,
            },
        );
        row(
            "rejects_a_chunk_of_another_tag_offered_as_a_build_bias",
            parse_build_bias(
                &chunk(b"PALG", BUILD_BIAS_MIN_CHUNK_LEN, BUILD_BIAS_MIN_CHUNK_LEN),
                12,
            )
            .err(),
            BwdError::ChunkTagMismatch {
                offset: 12,
                expected: BUILD_BIAS_TAG.to_owned(),
                actual: "PALG".to_owned(),
            },
        );
        assert_eq!(rows.len(), 23, "the rows");
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_chunk_bound_and_static_object_fixture_holds() {
        // accepts_a_chunk_equal_to_the_header_bound
        {
            let mut bytes = header();
            push_chunk(&mut bytes, b"TEST", 16);
            finish(&mut bytes, 16);
            let parsed = parse(&bytes).unwrap();
            assert_eq!(
                parsed.chunks.len(),
                1,
                "accepts_a_chunk_equal_to_the_header_bound"
            );
            assert_eq!(
                parsed.chunks[0].size, 16,
                "accepts_a_chunk_equal_to_the_header_bound"
            );
        }
        // accepts_a_chunk_size_of_exactly_the_chunk_header
        {
            let mut bytes = header();
            push_chunk(&mut bytes, b"TEST", 8);
            finish(&mut bytes, 8);
            let parsed = parse(&bytes).unwrap();
            assert_eq!(
                parsed.chunks.len(),
                1,
                "accepts_a_chunk_size_of_exactly_the_chunk_header"
            );
            assert_eq!(
                parsed.chunks[0].size, 8,
                "accepts_a_chunk_size_of_exactly_the_chunk_header"
            );
            assert_eq!(
                chunk_bytes(&bytes, &parsed.chunks[0]).unwrap().len(),
                8,
                "accepts_a_chunk_size_of_exactly_the_chunk_header"
            );
        }
        // a_negative_secondary_placement_key_stays_negative
        // A negative secondary key means "none" and must survive as a negative. Half
        // the shipped records carry one, and folding it into a `u16` would turn
        // "no second placement" into placement 65,535.
        {
            let mut bytes = header();
            let start = push_chunk(&mut bytes, b"GT\0\0", GAME_THING_CHUNK_LEN);
            bytes[start + 0x08..start + 0x0a].copy_from_slice(&28_i16.to_le_bytes());
            bytes[start + 0x0a..start + 0x0c].copy_from_slice(&(-1_i16).to_le_bytes());
            finish(&mut bytes, GAME_THING_CHUNK_LEN as u32);
            let file = parse(&bytes).unwrap();
            let record = &static_object_records(&bytes, &file).unwrap()[0];
            assert_eq!(
                record.placement_key, 28,
                "a_negative_secondary_placement_key_stays_negative"
            );
            assert_eq!(
                record.secondary_placement_key, -1,
                "a_negative_secondary_placement_key_stays_negative"
            );
        }
        // a_static_object_name_is_bounded_to_its_own_field
        // **The two names tile the record to its end and must be bounded.** The
        // loader forces a terminator rather than trusting one, so a name field with
        // no `NUL` in its `0x16` bytes must stop at the field and not run into its
        // neighbour — and the record's second name is that neighbour.
        {
            let mut bytes = header();
            let start = push_chunk(&mut bytes, b"GT\0\0", GAME_THING_CHUNK_LEN);
            bytes[start + 0x20..start + 0x36].copy_from_slice(&[b'A'; GAME_THING_NAME_LEN]);
            bytes[start + 0x36..start + 0x3c].copy_from_slice(b"Second");
            finish(&mut bytes, GAME_THING_CHUNK_LEN as u32);
            let file = parse(&bytes).unwrap();
            let record = &static_object_records(&bytes, &file).unwrap()[0];
            assert_eq!(
                record.name,
                "A".repeat(GAME_THING_NAME_LEN),
                "a_static_object_name_is_bounded_to_its_own_field"
            );
            assert!(
                record.name_unterminated,
                "a_static_object_name_is_bounded_to_its_own_field"
            );
            assert_eq!(
                record.alternate_name, "Second",
                "a_static_object_name_is_bounded_to_its_own_field"
            );
            assert!(
                !record.alternate_name_unterminated,
                "a_static_object_name_is_bounded_to_its_own_field"
            );
        }
    }

    /// **The two placement keys are two fields, not one number.** `GT +0x08` reads
    /// as an `i32` and it is a pair of `i16`, which is the same shape as `POFO`'s
    /// payload word one chunk family over. A reader that took the `i32` gets
    /// `131,075` where the archive means "placement 3, and placement 2 beside it",
    /// and 131,075 resolves to nothing in a resource with 38 placements.
    #[test]
    fn a_static_object_record_carries_two_placement_keys() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GT\0\0", GAME_THING_CHUNK_LEN);
        bytes[start + 0x08..start + 0x0a].copy_from_slice(&3_i16.to_le_bytes());
        bytes[start + 0x0a..start + 0x0c].copy_from_slice(&2_i16.to_le_bytes());
        finish(&mut bytes, GAME_THING_CHUNK_LEN as u32);
        let file = parse(&bytes).unwrap();
        let records = static_object_records(&bytes, &file).unwrap();
        assert_eq!(records[0].placement_key, 3);
        assert_eq!(records[0].secondary_placement_key, 2);
        // And read as one word it would be this, which names no placement.
        assert_eq!(
            i32::from_le_bytes(bytes[start + 8..start + 12].try_into().unwrap()),
            131_075
        );
    }

    /// The contact flag word is copied verbatim. `normalize_target_kind_mask`
    /// belongs to the objective-kind mask two bytes earlier and applying it here
    /// would invent bits the world author never wrote.
    #[test]
    fn a_static_object_flag_word_is_not_normalized() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GT\0\0", GAME_THING_CHUNK_LEN);
        bytes[start + 0x1a..start + 0x1c].copy_from_slice(&0x0100_u16.to_le_bytes());
        bytes[start + GAME_THING_CONTACT_FLAGS_OFFSET..start + GAME_THING_CONTACT_FLAGS_OFFSET + 2]
            .copy_from_slice(&0x0100_u16.to_le_bytes());
        finish(&mut bytes, GAME_THING_CHUNK_LEN as u32);
        let file = parse(&bytes).unwrap();
        let record = &static_object_records(&bytes, &file).unwrap()[0];
        assert_eq!(record.contact_flags, 0x0100);
        assert_eq!(record.authored_kind_mask, 0x0100);
        assert_eq!(
            normalize_target_kind_mask(record.authored_kind_mask.into()),
            0x0730,
            "the mask normalizes and the flag word beside it must not"
        );
    }

    /// The image-registry family is exactly four tags. Neighbouring world tags
    /// must not be classified into it, and neither must the tags that sound
    /// like terrain and have zero shipped chunks.
    #[test]
    fn classifies_only_the_four_image_registry_tags() {
        for (tag, record) in [
            (IMAGE_APPEND_TAG, ImageRegistryRecord::Append),
            (IMAGE_BIND_TAG, ImageRegistryRecord::Bind),
            (IMAGE_PERIOD_TAG, ImageRegistryRecord::Period),
            (IMAGE_MODE_TAG, ImageRegistryRecord::Mode),
        ] {
            assert_eq!(classify_image_registry_tag(tag), Some(record));
        }
        for tag in [
            "TERR", "GNDM", "SKYM", "HRZM", "BLKX", "OBJ\0", "INCL", "BMP",
        ] {
            assert_eq!(classify_image_registry_tag(tag), None);
        }
    }

    #[test]
    fn expands_the_two_legacy_objective_families() {
        assert_eq!(normalize_target_kind_mask(0), 0);
        assert_eq!(normalize_target_kind_mask(2), 3);
        assert_eq!(normalize_target_kind_mask(4), 4);
        assert_eq!(normalize_target_kind_mask(0x100), 0x730);
        assert_eq!(normalize_target_kind_mask(0x102), 0x733);
    }

    #[test]
    fn extracts_all_four_target_record_types() {
        let mut bytes = header();
        for (tag, size, mask_offset, mask) in [
            (*b"GT\0\0", 0x1c, 0x1a, 2_u16),
            (*b"NAVP", 0x24, 0x22, 0x100),
            (*b"NAVO", 0x10, 0x0e, 0x20),
            (*b"GPS\0", 0x22, 0x20, 6),
        ] {
            let start = push_chunk(&mut bytes, &tag, size);
            bytes[start + mask_offset..start + mask_offset + 2]
                .copy_from_slice(&mask.to_le_bytes());
        }
        finish(&mut bytes, 0x24);
        let file = parse(&bytes).unwrap();
        let records = target_registrations(&bytes, &file).unwrap();
        assert_eq!(records.len(), 4);
        assert_eq!(records[0].family, TargetFamily::StaticObject);
        assert_eq!(records[0].key_source, TargetKeySource::EnclosingResource);
        assert_eq!(records[0].normalized_kind_mask, 3);
        assert_eq!(records[1].family, TargetFamily::Navigation);
        assert_eq!(records[1].normalized_kind_mask, 0x730);
        assert_eq!(records[3].family, TargetFamily::Actor);
        assert_eq!(records[3].normalized_kind_mask, 7);
    }

    /// Writes a `u16` at a chunk-relative offset of a fixture chunk.
    fn put_u16(bytes: &mut [u8], start: usize, offset: usize, value: u16) {
        bytes[start + offset..start + offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// The three neighbouring `GT\0\0` fields have three different destinations.
    /// Distinct sentinels prove the reader never returns one for another.
    #[test]
    fn reads_the_static_contact_flag_word_without_conflating_its_neighbours() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GT\0\0", 76);
        put_u16(&mut bytes, start, 0x18, 0x1111);
        put_u16(&mut bytes, start, 0x1a, 0x2222);
        put_u16(&mut bytes, start, GAME_THING_CONTACT_FLAGS_OFFSET, 0x3333);
        finish(&mut bytes, 76);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            contact_flag_records(&bytes, &file).unwrap(),
            vec![ContactFlagRecord {
                chunk_offset: start as u64,
                chunk_tag: "GT\0\0".to_owned(),
                family: ContactFlagFamily::StaticObject,
                authored_flags: 0x3333,
            }]
        );

        // The objective-kind walk keeps reading `+0x1A`, unchanged.
        let registrations = target_registrations(&bytes, &file).unwrap();
        assert_eq!(registrations.len(), 1);
        assert_eq!(registrations[0].authored_kind_mask, 0x2222);
        assert_eq!(registrations[0].family, TargetFamily::StaticObject);
    }

    #[test]
    fn reads_the_actor_contact_flag_word_without_conflating_its_neighbours() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
        put_u16(&mut bytes, start, 0x20, 0x4444);
        put_u16(&mut bytes, start, ACTOR_SPAWN_CONTACT_FLAGS_OFFSET, 0x0c00);
        finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            contact_flag_records(&bytes, &file).unwrap(),
            vec![ContactFlagRecord {
                chunk_offset: start as u64,
                chunk_tag: "GPS\0".to_owned(),
                family: ContactFlagFamily::Actor,
                authored_flags: 0x0c00,
            }]
        );

        let registrations = target_registrations(&bytes, &file).unwrap();
        assert_eq!(registrations[0].authored_kind_mask, 0x4444);
        assert_eq!(registrations[0].family, TargetFamily::Actor);
    }

    /// The objective-mask expansion must never touch a contact flag word. An
    /// authored `0x0100` would normalize to `0x0730` and invent three bits.
    #[test]
    fn the_contact_flag_word_is_never_normalized() {
        assert_eq!(normalize_target_kind_mask(0x0100), 0x0730);

        let mut bytes = header();
        let gt = push_chunk(&mut bytes, b"GT\0\0", 76);
        put_u16(&mut bytes, gt, GAME_THING_CONTACT_FLAGS_OFFSET, 0x0100);
        let gps = push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
        put_u16(&mut bytes, gps, ACTOR_SPAWN_CONTACT_FLAGS_OFFSET, 0x0100);
        finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let records = contact_flag_records(&bytes, &file).unwrap();
        assert_eq!(records.len(), 2);
        for record in &records {
            assert_eq!(record.authored_flags, 0x0100);
            assert_ne!(record.authored_flags, 0x0730);
        }
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_contact_flag_and_marker_fixture_holds() {
        // resources_without_contact_bearing_chunks_report_no_flag_words
        {
            let mut bytes = header();
            push_chunk(&mut bytes, b"MTBL", 0x10);
            push_chunk(&mut bytes, b"OBJ\0", 0x3c);
            finish(&mut bytes, 0x3c);
            let file = parse(&bytes).unwrap();
            assert!(
                contact_flag_records(&bytes, &file).unwrap().is_empty(),
                "resources_without_contact_bearing_chunks_report_no_flag_words"
            );
        }
        // records_after_mtbl_use_the_reserved_dollar_key
        {
            let mut bytes = header();
            push_chunk(&mut bytes, b"MTBL", 8);
            let start = push_chunk(&mut bytes, b"NAVP", 0x24);
            bytes[start + 0x22..start + 0x24].copy_from_slice(&0x100_u16.to_le_bytes());
            finish(&mut bytes, 0x24);

            let file = parse(&bytes).unwrap();
            let records = target_registrations(&bytes, &file).unwrap();
            assert_eq!(
                records[0].key_source,
                TargetKeySource::ReservedDollar,
                "records_after_mtbl_use_the_reserved_dollar_key"
            );
        }
        // a_navp_flag_word_is_not_reported_as_a_static_or_actor_contact_flag
        // `contact_flag_records` covers the two families whose runtime record puts
        // the flag word at `+0x00`. A marker keeps its own reader because its
        // record puts the flag word at `+0x24`, and the two results must not be
        // merged by accident.
        {
            let mut bytes = header();
            push_sentinel_nav_point(&mut bytes);
            finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            assert!(
                contact_flag_records(&bytes, &file).unwrap().is_empty(),
                "a_navp_flag_word_is_not_reported_as_a_static_or_actor_contact_flag"
            );
            assert_eq!(
                navigation_markers(&bytes, &file).unwrap().len(),
                1,
                "a_navp_flag_word_is_not_reported_as_a_static_or_actor_contact_flag"
            );
        }
        // bounds_an_unterminated_marker_name_to_the_copied_length
        // The loader copies `0x15` bytes and forces a terminator in the
        // destination. A name that fills the field exactly is reported whole and
        // flagged as unterminated.
        {
            let mut bytes = header();
            let start = push_sentinel_nav_point(&mut bytes);
            bytes
                [start + NAV_POINT_NAME_OFFSET..start + NAV_POINT_NAME_OFFSET + NAV_POINT_NAME_LEN]
                .copy_from_slice(b"ABCDEFGHIJKLMNOPQRSTU");
            finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            let markers = navigation_markers(&bytes, &file).unwrap();
            assert_eq!(
                markers[0].name, "ABCDEFGHIJKLMNOPQRSTU",
                "bounds_an_unterminated_marker_name_to_the_copied_length"
            );
            assert_eq!(
                markers[0].name.len(),
                NAV_POINT_NAME_LEN,
                "bounds_an_unterminated_marker_name_to_the_copied_length"
            );
            assert!(
                markers[0].name_unterminated,
                "bounds_an_unterminated_marker_name_to_the_copied_length"
            );
            assert!(
                markers[0].unread_tail_all_zero,
                "bounds_an_unterminated_marker_name_to_the_copied_length"
            );
        }
        // truncates_a_marker_name_longer_than_the_copied_length
        // A twenty-second authored byte lands at `+0x39`, inside the region no
        // consumer reads. It never becomes part of the name.
        {
            let mut bytes = header();
            let start = push_sentinel_nav_point(&mut bytes);
            bytes[start + NAV_POINT_NAME_OFFSET..start + NAV_POINT_NAME_OFFSET + 22]
                .copy_from_slice(b"ABCDEFGHIJKLMNOPQRSTUV");
            finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            let markers = navigation_markers(&bytes, &file).unwrap();
            assert_eq!(
                markers[0].name, "ABCDEFGHIJKLMNOPQRSTU",
                "truncates_a_marker_name_longer_than_the_copied_length"
            );
            assert!(
                !markers[0].name.contains('V'),
                "truncates_a_marker_name_longer_than_the_copied_length"
            );
            assert!(
                markers[0].name_unterminated,
                "truncates_a_marker_name_longer_than_the_copied_length"
            );
            assert!(
                !markers[0].unread_tail_all_zero,
                "truncates_a_marker_name_longer_than_the_copied_length"
            );
        }
    }

    #[test]
    fn extracts_object_collision_flags_without_conflating_movement_class() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"OBJ\0", 0x3c);
        bytes[start + OBJECT_FLAGS_OFFSET..start + OBJECT_FLAGS_OFFSET + 4]
            .copy_from_slice(&0x02b4_u32.to_le_bytes());
        finish(&mut bytes, 0x3c);

        let parsed = parse(&bytes).unwrap();
        assert_eq!(
            object_records(&bytes, &parsed).unwrap(),
            vec![ObjectRecord {
                chunk_offset: start as u64,
                flags: 0x02b4,
                collision_category: 0xb0,
                damageable_bit_authored: true,
            }]
        );
    }

    /// A twenty-byte include record whose name field has no terminator. The
    /// legacy loader copies twelve bytes from a ten-byte field; this reader
    /// stops at the end of the chunk.
    #[test]
    fn bounds_an_unterminated_include_name_to_the_chunk() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"INCL", INCLUDE_CHUNK_LEN);
        bytes[start + INCLUDE_ID_OFFSET..start + INCLUDE_ID_OFFSET + 2]
            .copy_from_slice(&7_i16.to_le_bytes());
        bytes[start + INCLUDE_NAME_OFFSET..start + INCLUDE_NAME_OFFSET + INCLUDE_NAME_LEN]
            .copy_from_slice(b"ABCDEFGHIJ");
        // Bytes that the legacy over-read would have consumed.
        push_chunk(&mut bytes, b"REV\0", 8);
        finish(&mut bytes, INCLUDE_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let references = resource_references(&bytes, &file).unwrap();
        assert_eq!(references.len(), 1);
        assert_eq!(references[0].kind, ReferenceKind::Include);
        assert_eq!(references[0].resource_id, 7);
        assert_eq!(references[0].name, "ABCDEFGHIJ");
        assert_eq!(references[0].name.len(), INCLUDE_NAME_LEN);
        assert!(references[0].name_unterminated);
        assert_eq!(references[0].resolution, ReferenceResolution::ById);
    }

    #[test]
    fn reports_a_dynamic_include_name_without_resolving_it() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"INCL", INCLUDE_CHUNK_LEN);
        bytes[start + INCLUDE_ID_OFFSET..start + INCLUDE_ID_OFFSET + 2]
            .copy_from_slice(&(-1_i16).to_le_bytes());
        bytes[start + INCLUDE_NAME_OFFSET..start + INCLUDE_NAME_OFFSET + 5]
            .copy_from_slice(b"^SUB\0");
        finish(&mut bytes, INCLUDE_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let references = resource_references(&bytes, &file).unwrap();
        assert_eq!(references[0].resource_id, -1);
        assert_eq!(references[0].name, "^SUB");
        assert!(!references[0].name_unterminated);
        assert_eq!(
            references[0].resolution,
            ReferenceResolution::DynamicSubstitution
        );
    }

    #[test]
    fn reads_the_actor_spawn_resource_reference() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
        bytes[start + ACTOR_SPAWN_ID_OFFSET..start + ACTOR_SPAWN_ID_OFFSET + 2]
            .copy_from_slice(&(-2_i16).to_le_bytes());
        bytes[start + ACTOR_SPAWN_NAME_OFFSET..start + ACTOR_SPAWN_NAME_OFFSET + 6]
            .copy_from_slice(b"actor\0");
        finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let references = resource_references(&bytes, &file).unwrap();
        assert_eq!(references.len(), 1);
        assert_eq!(references[0].kind, ReferenceKind::ActorSpawn);
        assert_eq!(references[0].resource_id, -2);
        assert_eq!(references[0].name, "actor");
        assert_eq!(references[0].resolution, ReferenceResolution::ByName);
    }

    #[test]
    fn reads_an_empty_substitution_table() {
        let mut chunk = vec![0_u8; CHUNK_HEADER_LEN];
        chunk[0..4].copy_from_slice(b"STBL");
        chunk[4..8].copy_from_slice(&8_u32.to_le_bytes());
        let table = parse_substitution_table(&chunk, 12).unwrap();
        assert!(table.entries.is_empty());
        assert_eq!(table.trailing_bytes, 0);
    }

    #[test]
    fn reads_one_substitution_entry_and_reports_trailing_bytes() {
        let mut chunk = vec![0_u8; CHUNK_HEADER_LEN + SUBSTITUTION_ENTRY_LEN + 3];
        chunk[0..4].copy_from_slice(b"STBL");
        let declared = chunk.len() as u32;
        chunk[4..8].copy_from_slice(&declared.to_le_bytes());
        for (index, slot) in chunk[CHUNK_HEADER_LEN..].iter_mut().enumerate() {
            *slot = index as u8;
        }
        let table = parse_substitution_table(&chunk, 12).unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.entries[0].raw[0], 0);
        assert_eq!(table.entries[0].raw[SUBSTITUTION_ENTRY_LEN - 1], 11);
        assert_eq!(table.trailing_bytes, 3);
    }

    /// The entry count is a floor division, so a chunk one byte short of a
    /// complete entry holds none and reports its payload as trailing bytes.
    #[test]
    fn reports_a_substitution_payload_shorter_than_one_entry() {
        let mut chunk = vec![0_u8; 19];
        chunk[0..4].copy_from_slice(b"STBL");
        chunk[4..8].copy_from_slice(&19_u32.to_le_bytes());
        let table = parse_substitution_table(&chunk, 12).unwrap();
        assert!(table.entries.is_empty());
        assert_eq!(table.trailing_bytes, 11);
    }

    #[test]
    fn reads_all_nine_budget_fields() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"DTBL", BUDGET_CHUNK_LEN);
        for (offset, value) in [
            (0x08_usize, 1_i16),
            (0x0a, -2),
            (0x0c, 3),
            (0x0e, 4),
            (0x10, 5),
            (0x12, 6),
            (0x14, 7),
            (0x16, 8),
        ] {
            bytes[start + offset..start + offset + 2].copy_from_slice(&value.to_le_bytes());
        }
        bytes[start + 0x18..start + 0x1c].copy_from_slice(&2304_i32.to_le_bytes());
        finish(&mut bytes, BUDGET_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let records = budget_records(&bytes, &file).unwrap();
        assert_eq!(
            records,
            vec![BudgetRecord {
                chunk_offset: start as u64,
                budget_08: 1,
                budget_0a: -2,
                budget_0c: 3,
                budget_0e: 4,
                budget_10: 5,
                budget_12: 6,
                budget_14: 7,
                budget_16: 8,
                budget_18: 2304,
            }]
        );
    }

    fn put_i16(bytes: &mut [u8], start: usize, offset: usize, value: i16) {
        bytes[start + offset..start + offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_i32(bytes: &mut [u8], start: usize, offset: usize, value: i32) {
        bytes[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Every field of a spawn record, so a transposition between the group
    /// index, the anchor flag and the role byte fails: the three sit in
    /// consecutive bytes and all three are small integers.
    #[test]
    fn reads_every_field_of_an_actor_spawn_record() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
        put_i16(&mut bytes, start, ACTOR_SPAWN_SCALAR_OFFSET, 7);
        put_i16(&mut bytes, start, ACTOR_SPAWN_ID_OFFSET, -1);
        bytes[start + ACTOR_SPAWN_GROUP_OFFSET] = 3;
        bytes[start + ACTOR_SPAWN_ANCHOR_OFFSET] = 1;
        bytes[start + ACTOR_SPAWN_ROLE_OFFSET] = 0;
        bytes[start + ACTOR_SPAWN_UNREAD_OFFSET] = 0x5a;
        for index in 0..ACTOR_SPAWN_STATE_COUNT {
            put_i16(
                &mut bytes,
                start,
                ACTOR_SPAWN_STATE_OFFSET + index * 2,
                100 + index as i16,
            );
        }
        put_u16(&mut bytes, start, ACTOR_SPAWN_KIND_MASK_OFFSET, 0x0004);
        put_u16(&mut bytes, start, ACTOR_SPAWN_CONTACT_FLAGS_OFFSET, 0x0c00);
        bytes[start + ACTOR_SPAWN_NAME_OFFSET..start + ACTOR_SPAWN_NAME_OFFSET + 8]
            .copy_from_slice(b"ANIHILAT");
        bytes[start + ACTOR_SPAWN_CONFIGURATION_NAME_OFFSET
            ..start + ACTOR_SPAWN_CONFIGURATION_NAME_OFFSET + 8]
            .copy_from_slice(b"ANI00STD");
        bytes[start + ACTOR_SPAWN_LABEL_A_OFFSET..start + ACTOR_SPAWN_LABEL_A_OFFSET + 5]
            .copy_from_slice(b"alpha");
        bytes[start + ACTOR_SPAWN_LABEL_B_OFFSET..start + ACTOR_SPAWN_LABEL_B_OFFSET + 4]
            .copy_from_slice(b"beta");
        finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

        let file = parse(&bytes).expect("fixture should parse");
        let records = actor_spawn_records(&bytes, &file).expect("spawn should read");
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record.scalar_08, 7);
        assert_eq!(record.resource_id, -1);
        assert_eq!(record.authored_group_index, 3);
        assert_eq!(record.effective_group_index(), 3);
        assert!(record.formation_anchor);
        assert!(record.selects_player_group());
        assert_eq!(record.unread_0f, 0x5a);
        assert_eq!(record.serialized_state[0], 100);
        assert_eq!(record.serialized_state[7], 107);
        assert_eq!(record.authored_kind_mask, 0x0004);
        assert_eq!(record.authored_flags, 0x0c00);
        assert_eq!(record.resource_name, "ANIHILAT");
        assert!(record.resource_name_unterminated);
        assert_eq!(record.configuration_name, "ANI00STD");
        assert_eq!(record.label_a, "alpha");
        assert_eq!(record.label_b, "beta");
        assert!(record.unread_tail_all_zero);
    }

    /// The handler replaces an out-of-range group with zero rather than
    /// rejecting the record, and the reader reports both values.
    #[test]
    fn clamps_an_out_of_range_group_without_hiding_what_was_authored() {
        let mut bytes = header();
        let start = push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
        bytes[start + ACTOR_SPAWN_GROUP_OFFSET] = GROUP_TABLE_CAPACITY;
        bytes[start + ACTOR_SPAWN_ANCHOR_OFFSET] = 2;
        finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

        let file = parse(&bytes).expect("fixture should parse");
        let records = actor_spawn_records(&bytes, &file).expect("spawn should read");
        assert_eq!(records[0].authored_group_index, GROUP_TABLE_CAPACITY);
        assert_eq!(records[0].effective_group_index(), 0);
        assert!(
            !records[0].formation_anchor,
            "the anchor test is equality with one, not merely nonzero"
        );
    }

    fn push_affiliation(bytes: &mut Vec<u8>, group_index: i32) -> usize {
        let start = push_chunk(bytes, b"AFFL", AFFILIATION_CHUNK_LEN);
        put_i32(bytes, start, AFFILIATION_GROUP_OFFSET, group_index);
        start
    }

    /// A `NAVP` whose fields are all distinct sentinels, so that a reader that
    /// swaps two neighbouring fields cannot pass.
    fn push_sentinel_nav_point(bytes: &mut Vec<u8>) -> usize {
        let start = push_chunk(bytes, b"NAVP", NAV_POINT_CHUNK_LEN);
        put_i32(bytes, start, 0x08, 111);
        put_i32(bytes, start, 0x0c, -222);
        put_i32(bytes, start, 0x10, 333);
        put_i32(bytes, start, 0x14, 0x0001_8000);
        put_i16(bytes, start, 0x18, 1);
        put_u16(bytes, start, NAV_POINT_CONTACT_FLAGS_OFFSET, 0x0401);
        put_i16(bytes, start, 0x1c, -5);
        put_i16(bytes, start, 0x1e, 11);
        put_u16(bytes, start, 0x20, 30);
        put_u16(bytes, start, 0x22, 0x0100);
        bytes[start + NAV_POINT_NAME_OFFSET..start + NAV_POINT_NAME_OFFSET + 4]
            .copy_from_slice(b"nav\0");
        start
    }

    /// Gate 4 of the recovered marker candidate validator, in isolation. The
    /// validator reads marker `+0x00`, which is `NAVP +0x18` sign-extended, and
    /// rejects with `-3` when it is zero.
    fn marker_slot_gate(record: &NavigationMarkerRecord) -> i32 {
        if record.slot_in_use() { 1 } else { -3 }
    }

    /// Every `NAVP` field, read once, with no runtime arithmetic applied: the
    /// radius keeps its authored `30` rather than `3000.0`, and the `16.16`
    /// scalar keeps `0x00018000` rather than `1.5`.
    #[test]
    fn reads_every_navp_field_without_applying_a_runtime_transform() {
        let mut bytes = header();
        let start = push_sentinel_nav_point(&mut bytes);
        finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            navigation_markers(&bytes, &file).unwrap(),
            vec![NavigationMarkerRecord {
                chunk_offset: start as u64,
                position_x: 111,
                position_y: -222,
                position_z: 333,
                scalar_16_16: 0x0001_8000,
                slot_kind: 1,
                authored_flags: 0x0401,
                owner_handle: -5,
                owning_group_index: 11,
                authored_radius: 30,
                authored_kind_mask: 0x0100,
                name: "nav".to_owned(),
                name_unterminated: false,
                unread_tail_all_zero: true,
            }]
        );

        // The same walk that reports the objective-kind mask normalizes it; the
        // marker reader deliberately does not.
        let registrations = target_registrations(&bytes, &file).unwrap();
        assert_eq!(registrations[0].authored_kind_mask, 0x0100);
        assert_eq!(registrations[0].normalized_kind_mask, 0x0730);
    }

    /// The authored marker flag word reaches the runtime word by an
    /// unconditional copy, so the reader returns it untouched. `0x0040` is the
    /// case that matters: no shipped `NAVP` authors it and no runtime site
    /// writes it, but the copy would carry a modified one through, and this
    /// reader must show it rather than filter it away.
    #[test]
    fn the_marker_flag_word_is_returned_verbatim() {
        for authored in [0x0040_u16, 0x0400, 0x8000, 0xffff] {
            let mut bytes = header();
            let start = push_sentinel_nav_point(&mut bytes);
            put_u16(&mut bytes, start, NAV_POINT_CONTACT_FLAGS_OFFSET, authored);
            finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            let markers = navigation_markers(&bytes, &file).unwrap();
            assert_eq!(markers.len(), 1);
            assert_eq!(markers[0].authored_flags, authored);

            // Where the objective-mask expansion would have changed the value,
            // prove it was not applied. `0x0400` is such a value.
            let normalized = normalize_target_kind_mask(u32::from(authored));
            if normalized != u32::from(authored) {
                assert_ne!(u32::from(markers[0].authored_flags), normalized);
            }
        }
    }

    /// 374 of the 966 shipped `NAVP` chunks author `+0x18 = 0`, which makes the
    /// marker's slot-in-use word zero and the marker permanently unidentifiable.
    /// It still registers as an objective target.
    #[test]
    fn a_marker_with_slot_kind_zero_is_rejected_by_the_slot_in_use_gate() {
        let mut bytes = header();
        let start = push_sentinel_nav_point(&mut bytes);
        put_i16(&mut bytes, start, 0x18, 0);
        finish(&mut bytes, NAV_POINT_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let markers = navigation_markers(&bytes, &file).unwrap();
        assert_eq!(markers[0].slot_kind, 0);
        assert!(!markers[0].slot_in_use());
        assert_eq!(marker_slot_gate(&markers[0]), -3);

        assert_eq!(target_registrations(&bytes, &file).unwrap().len(), 1);
    }

    #[test]
    fn reads_affiliation_group_indices_and_offsets() {
        let mut bytes = header();
        let first = push_affiliation(&mut bytes, 6);
        let second = push_affiliation(&mut bytes, -1);
        finish(&mut bytes, AFFILIATION_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            affiliation_records(&bytes, &file).unwrap(),
            vec![
                AffiliationRecord {
                    chunk_offset: first as u64,
                    group_index: 6,
                },
                AffiliationRecord {
                    chunk_offset: second as u64,
                    group_index: -1,
                },
            ]
        );
    }

    #[test]
    fn an_affiliation_chunk_is_inherited_by_every_later_static_contact() {
        let mut bytes = header();
        let affl = push_affiliation(&mut bytes, 4);
        let first = push_chunk(&mut bytes, b"GT\0\0", 76);
        let second = push_chunk(&mut bytes, b"GT\0\0", 76);
        finish(&mut bytes, 76);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            affiliation_scope(&bytes, &file).unwrap(),
            vec![
                AffiliationScopeEvent::GroupIndexSet {
                    chunk_offset: affl as u64,
                    group_index: 4,
                },
                AffiliationScopeEvent::StaticContact {
                    chunk_offset: first as u64,
                    group_index: 4,
                },
                AffiliationScopeEvent::StaticContact {
                    chunk_offset: second as u64,
                    group_index: 4,
                },
            ]
        );
    }

    /// The accumulator is initialised to `-1`, so a static contact authored
    /// before any `AFFL` is neutral rather than unclassified.
    #[test]
    fn a_static_contact_before_any_affiliation_chunk_inherits_minus_one() {
        let mut bytes = header();
        let early = push_chunk(&mut bytes, b"GT\0\0", 76);
        let affl = push_affiliation(&mut bytes, 3);
        let late = push_chunk(&mut bytes, b"GT\0\0", 76);
        finish(&mut bytes, 76);

        let file = parse(&bytes).unwrap();
        assert_eq!(
            affiliation_scope(&bytes, &file).unwrap(),
            vec![
                AffiliationScopeEvent::StaticContact {
                    chunk_offset: early as u64,
                    group_index: UNAFFILIATED_GROUP_INDEX,
                },
                AffiliationScopeEvent::GroupIndexSet {
                    chunk_offset: affl as u64,
                    group_index: 3,
                },
                AffiliationScopeEvent::StaticContact {
                    chunk_offset: late as u64,
                    group_index: 3,
                },
            ]
        );
    }

    /// The accumulator is a variable, not a stack. A second `AFFL` overwrites
    /// the first and nothing restores it.
    #[test]
    fn a_second_affiliation_chunk_overwrites_the_first() {
        let mut bytes = header();
        push_affiliation(&mut bytes, 0);
        let middle = push_chunk(&mut bytes, b"GT\0\0", 76);
        push_affiliation(&mut bytes, 7);
        let last = push_chunk(&mut bytes, b"GT\0\0", 76);
        finish(&mut bytes, 76);

        let file = parse(&bytes).unwrap();
        let events = affiliation_scope(&bytes, &file).unwrap();
        assert_eq!(
            events[1],
            AffiliationScopeEvent::StaticContact {
                chunk_offset: middle as u64,
                group_index: 0,
            }
        );
        assert_eq!(
            events[3],
            AffiliationScopeEvent::StaticContact {
                chunk_offset: last as u64,
                group_index: 7,
            }
        );
    }

    /// `INCL` re-enters the dispatcher, so the included resource walks with its
    /// own accumulator and the parent's survives the return unchanged. The
    /// shipped corpus never exercises this — every one of the 36 resources
    /// carrying `AFFL` carries exactly one — but the rule is what a
    /// reimplementation must obey.
    #[test]
    fn an_affiliation_chunk_in_an_included_resource_leaves_the_parent_scope_alone() {
        let mut parent = header();
        push_affiliation(&mut parent, 4);
        let include = push_chunk(&mut parent, b"INCL", INCLUDE_CHUNK_LEN);
        let after = push_chunk(&mut parent, b"GT\0\0", 76);
        finish(&mut parent, 76);

        let mut child = header();
        push_affiliation(&mut child, 7);
        let nested = push_chunk(&mut child, b"GT\0\0", 76);
        finish(&mut child, 76);

        let parent_file = parse(&parent).unwrap();
        let parent_events = affiliation_scope(&parent, &parent_file).unwrap();
        assert_eq!(
            parent_events[1],
            AffiliationScopeEvent::NestedResource {
                chunk_offset: include as u64,
                group_index: 4,
            }
        );
        assert_eq!(
            parent_events[2],
            AffiliationScopeEvent::StaticContact {
                chunk_offset: after as u64,
                group_index: 4,
            }
        );

        let child_file = parse(&child).unwrap();
        let child_events = affiliation_scope(&child, &child_file).unwrap();
        assert_eq!(
            child_events[1],
            AffiliationScopeEvent::StaticContact {
                chunk_offset: nested as u64,
                group_index: 7,
            }
        );
    }

    fn push_actor_class(bytes: &mut Vec<u8>, leading: i16, class: i16) -> usize {
        let start = push_chunk(bytes, b"GP\0\0", ACTOR_CLASS_CHUNK_LEN);
        put_i16(bytes, start, 0x08, leading);
        put_i16(bytes, start, 0x0a, class);
        start
    }

    fn push_model_definition(
        bytes: &mut Vec<u8>,
        selector: i16,
        name: &[u8],
        size: usize,
    ) -> usize {
        let start = push_chunk(bytes, b"MGDF", size);
        put_i16(bytes, start, 0x08, selector);
        bytes[start + 0x0a..start + 0x0a + name.len()].copy_from_slice(name);
        start
    }

    /// Audit step: 6 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_actor_class_model_palette_and_bias_fixture_holds() {
        // the_actor_class_is_the_second_halfword
        // The class is the **second** halfword. A reader that took the first would
        // report zero for every shipped chassis, which looks like a valid class.
        {
            let mut bytes = header();
            let first = push_actor_class(&mut bytes, 0, 2);
            push_actor_class(&mut bytes, 0, 8);
            finish(&mut bytes, ACTOR_CLASS_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            let records = actor_class_records(&bytes, &file).unwrap();
            assert_eq!(records.len(), 2, "the_actor_class_is_the_second_halfword");
            assert_eq!(
                records[0].chunk_offset, first as u64,
                "the_actor_class_is_the_second_halfword"
            );
            assert_eq!(
                records[0].leading, 0,
                "the_actor_class_is_the_second_halfword"
            );
            assert_eq!(
                records[0].class, 2,
                "the_actor_class_is_the_second_halfword"
            );
            assert_eq!(
                records[1].class, 8,
                "the_actor_class_is_the_second_halfword"
            );
        }
        // an_actor_spawn_is_not_collected_as_an_actor_class
        // `GP\0\0` and `GPS\0` differ by one byte and mean different things. A
        // reader that matched on a prefix would collect actor spawns as classes.
        {
            let mut bytes = header();
            push_chunk(&mut bytes, b"GPS\0", ACTOR_SPAWN_CHUNK_LEN);
            let class = push_actor_class(&mut bytes, 0, 5);
            finish(&mut bytes, ACTOR_SPAWN_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            let records = actor_class_records(&bytes, &file).unwrap();
            assert_eq!(
                records.len(),
                1,
                "an_actor_spawn_is_not_collected_as_an_actor_class"
            );
            assert_eq!(
                records[0].chunk_offset, class as u64,
                "an_actor_spawn_is_not_collected_as_an_actor_class"
            );
            assert_eq!(
                records[0].class, 5,
                "an_actor_spawn_is_not_collected_as_an_actor_class"
            );
        }
        // a_model_definition_name_keeps_its_authored_case
        // The name is returned as stored. `MGDF` authors lower case and `MGEO`
        // symbols are upper case, so the fold belongs to whoever resolves them —
        // folding here would hide that the two namespaces disagree.
        {
            let mut bytes = header();
            push_model_definition(&mut bytes, 1, b"atlas", 16);
            finish(&mut bytes, 16);

            let file = parse(&bytes).unwrap();
            let records = model_definition_records(&bytes, &file).unwrap();
            assert_eq!(
                records[0].name, "atlas",
                "a_model_definition_name_keeps_its_authored_case"
            );
            assert_ne!(
                records[0].name, "ATLAS",
                "a_model_definition_name_keeps_its_authored_case"
            );
        }
        // reports_no_palette_groups_in_a_resource_that_has_none
        {
            let mut bytes = header();
            push_affiliation(&mut bytes, 1);
            finish(&mut bytes, AFFILIATION_CHUNK_LEN as u32);
            let file = parse(&bytes).unwrap();
            assert!(
                palette_group_records(&bytes, &file).unwrap().is_empty(),
                "reports_no_palette_groups_in_a_resource_that_has_none"
            );
        }
        // reads_three_build_bias_components_in_stored_order
        // Three distinct components, so a reader that transposed two axes or read
        // from the wrong offset cannot pass.
        {
            let mut bytes = header();
            let offset = push_build_bias(&mut bytes, [65_536, -131_072, 3]);
            finish(&mut bytes, BUILD_BIAS_MIN_CHUNK_LEN as u32);

            let file = parse(&bytes).unwrap();
            assert_eq!(
                build_bias_records(&bytes, &file).unwrap(),
                vec![BuildBiasRecord {
                    chunk_offset: offset as u64,
                    components: [65_536, -131_072, 3],
                }],
                "reads_three_build_bias_components_in_stored_order"
            );
        }
        // reports_no_build_bias_records_in_a_resource_that_has_none
        // The shipped result, in a test: every archived resource returns an empty
        // vector, because no resource authors the tag.
        {
            let mut bytes = header();
            push_palette_group(&mut bytes, [1_i16; PALETTE_GROUP_SLOT_COUNT]);
            finish(&mut bytes, PALETTE_GROUP_CHUNK_LEN as u32);
            let file = parse(&bytes).unwrap();
            assert!(
                build_bias_records(&bytes, &file).unwrap().is_empty(),
                "reports_no_build_bias_records_in_a_resource_that_has_none"
            );
        }
    }

    /// The name runs to the end of the chunk, and the archive authors two
    /// lengths. Both must read as the same kind of thing.
    #[test]
    fn a_model_definition_name_is_bounded_by_the_chunk_rather_than_a_width() {
        let mut bytes = header();
        push_model_definition(&mut bytes, 17, b"atlas", 16);
        push_model_definition(&mut bytes, 22, b"aeromesa", 20);
        finish(&mut bytes, 20);

        let file = parse(&bytes).unwrap();
        let records = model_definition_records(&bytes, &file).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].selector, 17);
        assert_eq!(records[0].name, "atlas");
        assert!(!records[0].name_unterminated);
        assert_eq!(records[1].selector, 22);
        assert_eq!(records[1].name, "aeromesa");
        assert!(!records[1].name_unterminated);
    }

    /// A name filling the chunk with no terminator is read and reported rather
    /// than refused, matching every other name field in this reader.
    #[test]
    fn an_unterminated_model_definition_name_is_reported_not_refused() {
        let mut bytes = header();
        push_model_definition(&mut bytes, 3, b"abcdef", 16);
        finish(&mut bytes, 16);

        let file = parse(&bytes).unwrap();
        let records = model_definition_records(&bytes, &file).unwrap();
        assert_eq!(records[0].name, "abcdef");
        assert!(records[0].name_unterminated);
    }

    fn push_palette_group(bytes: &mut Vec<u8>, slots: [i16; PALETTE_GROUP_SLOT_COUNT]) -> usize {
        let start = push_chunk(bytes, b"PALG", PALETTE_GROUP_CHUNK_LEN);
        for (index, value) in slots.iter().enumerate() {
            put_i16(bytes, start, PALETTE_GROUP_SLOT_OFFSET + index * 2, *value);
        }
        start
    }

    /// Every slot carries a different value, so a reader that transposed two
    /// neighbouring slots or read the array from the wrong offset cannot pass.
    #[test]
    fn reads_twenty_palette_slots_in_stored_order() {
        let mut slots = [0_i16; PALETTE_GROUP_SLOT_COUNT];
        for (index, slot) in slots.iter_mut().enumerate() {
            *slot = 2 + index as i16;
        }
        let mut bytes = header();
        let first = push_palette_group(&mut bytes, slots);
        let mut second_slots = slots;
        second_slots[19] = 121;
        let second = push_palette_group(&mut bytes, second_slots);
        finish(&mut bytes, PALETTE_GROUP_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let records = palette_group_records(&bytes, &file).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].chunk_offset, first as u64);
        assert_eq!(records[0].slots, slots);
        assert_eq!(records[0].slots[0], 2);
        assert_eq!(records[0].slots[19], 21);
        assert_eq!(records[1].chunk_offset, second as u64);
        assert_eq!(records[1].slots[19], 121);
    }

    /// The consumer sign-extends each halfword, so a negative identifier must
    /// survive the decode. It must also survive *unrejected*: whether an
    /// identifier is live is the caller's question, and answering it here would
    /// make a record reader depend on an archive.
    #[test]
    fn retains_negative_and_out_of_range_palette_identifiers() {
        let mut slots = [1_i16; PALETTE_GROUP_SLOT_COUNT];
        slots[0] = -1;
        slots[1] = 0;
        slots[2] = i16::MIN;
        slots[3] = i16::MAX;
        slots[4] = 123;
        let mut bytes = header();
        push_palette_group(&mut bytes, slots);
        finish(&mut bytes, PALETTE_GROUP_CHUNK_LEN as u32);

        let file = parse(&bytes).unwrap();
        let records = palette_group_records(&bytes, &file).unwrap();
        assert_eq!(records[0].slots[0], -1);
        assert_eq!(records[0].slots[1], 0);
        assert_eq!(records[0].slots[2], i16::MIN);
        assert_eq!(records[0].slots[3], i16::MAX);
        assert_eq!(records[0].slots[4], 123);
    }

    fn push_build_bias(bytes: &mut Vec<u8>, components: [i32; BUILD_BIAS_AXES]) -> usize {
        let start = push_chunk(bytes, b"PLGO", BUILD_BIAS_MIN_CHUNK_LEN);
        for (index, value) in components.iter().enumerate() {
            put_i32(
                bytes,
                start,
                BUILD_BIAS_COMPONENT_OFFSET + index * 4,
                *value,
            );
        }
        start
    }

    /// The conversion is a separate pure function and is exact for every value
    /// a `16.16` authoring tool produces, because `2⁻¹⁶` is a power of two.
    #[test]
    fn converts_a_build_bias_component_by_two_to_the_minus_sixteen() {
        assert_eq!(build_bias_world_units(0), 0.0);
        assert_eq!(build_bias_world_units(65_536), 1.0);
        assert_eq!(build_bias_world_units(-65_536), -1.0);
        assert_eq!(build_bias_world_units(-131_072), -2.0);
        assert_eq!(build_bias_world_units(32_768), 0.5);
        assert_eq!(
            build_bias_world_units(1),
            f32::from_bits(BUILD_BIAS_SCALE_BITS)
        );
        assert_eq!(f32::from_bits(BUILD_BIAS_SCALE_BITS), 1.0 / 65_536.0);
    }

    /// The original converts an `i32` to `f32` before scaling, which is lossy
    /// above `2²⁴`. The loss is a property of the arithmetic and is reproduced
    /// rather than corrected.
    #[test]
    fn keeps_the_lossy_integer_to_float_conversion_of_a_large_component() {
        assert_eq!(build_bias_world_units(i32::MAX), 32_768.0);
        assert_eq!(build_bias_world_units(i32::MIN), -32_768.0);
        // 2^24 + 1 has no exact f32, so it converts as 2^24.
        assert_eq!(
            build_bias_world_units(16_777_217),
            build_bias_world_units(16_777_216)
        );
    }
}
