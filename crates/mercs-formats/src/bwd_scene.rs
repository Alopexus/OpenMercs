//! Bounds-checked readers and a pure resolver for the two BWD scene languages.
//!
//! Compiled BWD resources carry two ordered chunk languages that look alike and
//! are not:
//!
//! - **block placement**, `BLKX` / `BLK\0` / `OBJ\0` / `ENDB`, which anchors a
//!   set of deferred model placements to a block-local world matrix; and
//! - **model states**, `REPR` / `ENDR`, which fills up to five appearance slots
//!   of a single instance record and places nothing.
//!
//! The shipped archive keeps them strictly apart: 259 resources contain `BLK\0`
//! and no `REPR`, 128 contain `REPR` and no `BLK\0`, and no resource contains
//! both. [`resolve`] models both anyway, reports the mixture if it ever sees
//! one, and never merges their instance registries.
//!
//! Nothing here resolves a resource, opens a file, or reads an archive. The
//! caller supplies one ordered chunk sequence, exactly as [`crate::bwd_graph`]
//! takes an injected provider.
//!
//! Legacy defects on these paths are **reported, never reproduced**. Each one
//! has a variant in [`SceneIssue`] and a note on the field or function that
//! would otherwise have inherited it. See `docs/formats/bwd-scene-placement.md`
//! and `docs/formats/bwd-model-states.md`.

use crate::bwd::{BwdError, BwdFile, chunk_bytes};
use mercs_maths::Maths;
use serde::Serialize;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Bytes of tag and size that precede every chunk payload.
pub const CHUNK_HEADER_LEN: usize = 8;

/// Opens a block scope and captures the pending transform accumulator.
pub const BLOCK_TAG: &str = "BLK\0";
/// Loads the nine-integer transform accumulator consumed by the next `BLK\0`.
pub const BLOCK_TRANSFORM_TAG: &str = "BLKX";
/// Closes the innermost block scope.
pub const BLOCK_END_TAG: &str = "ENDB";
/// Dispatched between `BLK\0` and `ENDB`; its consumer is a bare return.
pub const BLOCK_ELSE_TAG: &str = "ELSB";
/// One placement in the block language, or one model slot in the state language.
pub const PLACEMENT_TAG: &str = "OBJ\0";
/// Advances the model-state slot cursor of the enclosing instance record.
pub const MODEL_STATE_TAG: &str = "REPR";
/// Closes the model-state region.
pub const MODEL_STATE_END_TAG: &str = "ENDR";
/// Per-actor marker that follows `GP\0\0`.
pub const ACTOR_MODEL_LIST_TAG: &str = "OBJL";
/// Per-actor marker that precedes `EYEO`.
pub const ACTOR_FORM_TAG: &str = "POFO";
/// Per-actor marker that follows the `POFO` run: names the actor's **aim
/// node**, which every shot's direction is read from and the cockpit view
/// sits at. See [`ActorMarkerRecord::eye_instance_key`].
pub const ACTOR_EYE_TAG: &str = "EYEO";
/// Per-actor marker that sits between `ENDR` and `GP\0\0`.
pub const ACTOR_THING_TAG: &str = "THNG";
/// Advances the identifier-rebase counter by one 64K namespace.
pub const NAMESPACE_OPEN_TAG: &str = "MON\0";
/// Clears the identifier rebase without rewinding the namespace counter.
pub const NAMESPACE_RESET_TAG: &str = "MOFF";
/// Opens another resource and re-enters this walk inside it, carrying the
/// transform accumulator in. Read here only for its position in the stream; the
/// record itself is `crate::bwd`'s.
pub const INCLUDE_TAG: &str = "INCL";

/// Binds the placement before it to one entry of the runtime effect pool.
pub const EFFECT_BINDING_TAG: &str = "XPLO";
/// Binds the placement before it to one entry of the runtime projectile pool.
pub const PROJECTILE_BINDING_TAG: &str = "BTHG";

/// Fixed size of a `BLK\0` chunk, header included.
pub const BLOCK_CHUNK_LEN: usize = 32;
/// Fixed size of a `BLKX` chunk, header included.
pub const BLOCK_TRANSFORM_CHUNK_LEN: usize = 44;
/// Fixed size of an `ENDB` chunk. Header only; no payload.
pub const BLOCK_END_CHUNK_LEN: usize = 8;
/// Fixed size of an `ELSB` chunk. Header only; no payload.
pub const BLOCK_ELSE_CHUNK_LEN: usize = 8;
/// Fixed size of an `OBJ\0` chunk, header included.
pub const PLACEMENT_CHUNK_LEN: usize = 60;
/// Fixed size of a `REPR` chunk. Header only; no payload.
pub const MODEL_STATE_CHUNK_LEN: usize = 8;
/// Fixed size of an `ENDR` chunk. Header only; no payload.
pub const MODEL_STATE_END_CHUNK_LEN: usize = 8;
/// Fixed size of an `OBJL`, `POFO`, or `THNG` chunk, header included.
pub const ACTOR_MARKER_CHUNK_LEN: usize = 12;
/// Fixed size of an `XPLO` chunk, header included.
pub const EFFECT_BINDING_CHUNK_LEN: usize = 16;
/// Fixed size of a `BTHG` chunk, header included.
pub const PROJECTILE_BINDING_CHUNK_LEN: usize = 12;

/// Size of one 64K identifier namespace opened by `MON\0`.
pub const NAMESPACE_STRIDE: i32 = 0x1_0000;
/// Runtime block-table capacity. `ENDB` never returns a slot, so this is a
/// per-load budget rather than a nesting limit.
pub const BLOCK_SLOT_COUNT: usize = 32;
/// Stride of one runtime block-table entry.
pub const BLOCK_SLOT_STRIDE: usize = 0x7c;
/// Model slots one instance record holds. A sixth write leaves the array.
pub const MODEL_STATE_SLOT_COUNT: usize = 5;
/// Size of one runtime scene node.
pub const SCENE_NODE_LEN: usize = 0x54;
/// Offset of the node kind within a runtime scene node.
pub const SCENE_NODE_KIND_OFFSET: usize = 0x24;

/// Node kind installed at node construction, and the value an out-of-range
/// authored kind is clamped to.
pub const DEFAULT_NODE_KIND: i16 = 4;
/// Highest authored node kind the loader accepts without clamping.
pub const MAX_AUTHORED_NODE_KIND: i16 = 7;
/// Mask the loader applies to the authored build parameter at `OBJ\0 +0x32`.
pub const BUILD_PARAMETER_MASK: u16 = 0x1ff;
/// Attachment sentinel selecting the enclosing block's anchor as the parent.
pub const BLOCK_ANCHORED_ATTACHMENT: i16 = -2;
/// Attachment sentinel selecting no parent.
pub const UNPARENTED_ATTACHMENT: i16 = -1;
/// Authored flag bit that accompanies [`BLOCK_ANCHORED_ATTACHMENT`] in every
/// shipped placement, and accompanies nothing else.
pub const BLOCK_ANCHORED_FLAG: u32 = 0x800;
/// Chunk offset of the name form the legacy loader reads when the geometry
/// identifier is `-1`. It begins inside the chunk and ends ten bytes past it.
pub const PLACEMENT_NAME_FORM_OFFSET: usize = 0x3a;
/// Bytes the legacy loader copies from [`PLACEMENT_NAME_FORM_OFFSET`].
pub const PLACEMENT_NAME_FORM_LEN: usize = 12;
/// Divisor converting a stored rotation component to degrees.
pub const ROTATION_DEGREES_DIVISOR: f64 = 65_536.0;

/// A single chunk of the sequence handed to [`resolve`].
///
/// `bytes` is the complete chunk, tag and size word included, exactly as
/// [`crate::bwd::chunk_bytes`] returns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneChunk<'a> {
    pub offset: u64,
    pub bytes: &'a [u8],
}

impl<'a> SceneChunk<'a> {
    pub fn new(offset: u64, bytes: &'a [u8]) -> Self {
        Self { offset, bytes }
    }

    /// The four tag bytes, or `None` when the chunk is too short or the tag is
    /// not valid UTF-8. Tags in this family embed NUL bytes, which UTF-8 keeps.
    pub fn tag(&self) -> Option<&'a str> {
        std::str::from_utf8(self.bytes.get(0..4)?).ok()
    }
}

/// Collects the chunks of one parsed BWD resource into resolver input.
///
/// This is a convenience over [`crate::bwd::chunk_bytes`]; it performs no
/// resolution, filtering, or interpretation.
pub fn scene_chunks<'a>(
    bytes: &'a [u8],
    file: &BwdFile,
) -> Result<Vec<SceneChunk<'a>>, SceneError> {
    file.chunks
        .iter()
        .map(|chunk| {
            chunk_bytes(bytes, chunk)
                .map(|slice| SceneChunk::new(chunk.offset, slice))
                .map_err(SceneError::Container)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneError {
    /// Fewer than the eight bytes a chunk header needs.
    ChunkTooSmall { offset: u64, actual: usize },
    /// The tag is not the one the reader was asked for.
    TagMismatch {
        offset: u64,
        expected: &'static str,
        actual: String,
    },
    /// The chunk is not the fixed length this record family always has.
    FixedSizeMismatch {
        offset: u64,
        tag: &'static str,
        expected: usize,
        actual: usize,
    },
    /// The size word disagrees with the bytes supplied.
    DeclaredSizeMismatch {
        offset: u64,
        tag: &'static str,
        declared: u32,
        actual: usize,
    },
    /// The requested name form does not fit inside the chunk. The legacy loader
    /// reads it anyway; this reader refuses.
    NameFormOutOfChunk {
        offset: u64,
        required: usize,
        available: usize,
    },
    /// The enclosing container could not supply the chunk bytes.
    Container(BwdError),
}

impl Display for SceneError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooSmall { offset, actual } => write!(
                formatter,
                "scene chunk at offset {offset} has {actual} bytes, fewer than a {CHUNK_HEADER_LEN}-byte header"
            ),
            Self::TagMismatch {
                offset,
                expected,
                actual,
            } => write!(
                formatter,
                "scene chunk at offset {offset} is {actual:?}, not {expected:?}"
            ),
            Self::FixedSizeMismatch {
                offset,
                tag,
                expected,
                actual,
            } => write!(
                formatter,
                "scene {tag:?} chunk at offset {offset} must be {expected} bytes, but is {actual}"
            ),
            Self::DeclaredSizeMismatch {
                offset,
                tag,
                declared,
                actual,
            } => write!(
                formatter,
                "scene {tag:?} chunk at offset {offset} declares {declared} bytes, but has {actual}"
            ),
            Self::NameFormOutOfChunk {
                offset,
                required,
                available,
            } => write!(
                formatter,
                "scene name form at offset {offset} needs {required} bytes, but the chunk has {available}"
            ),
            Self::Container(error) => write!(formatter, "scene chunk unavailable: {error}"),
        }
    }
}

impl Error for SceneError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Container(error) => Some(error),
            _ => None,
        }
    }
}

/// One `BLK\0` record: an axis-aligned box in world units.
///
/// The stored form is a corner and three signed extents. The legacy consumer
/// loads all six integers with no scaling, normalises a negative extent by
/// moving the corner and negating the extent, and stores the far corner as
/// `min + extent`. That normalisation is ordinary loader arithmetic rather than
/// a defect, so it is reproduced here; the axes it fired on are reported
/// because no shipped block exercises it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BlockRecord {
    pub chunk_offset: u64,
    /// `+0x08`, `+0x0C`, `+0x10`, exactly as stored.
    pub authored_corner: [i32; 3],
    /// `+0x14`, `+0x18`, `+0x1C`, exactly as stored. May be negative.
    pub authored_extent: [i32; 3],
    /// Near corner after normalisation. Widened so that normalisation cannot
    /// overflow a stored value.
    pub min: [i64; 3],
    /// Far corner after normalisation, `min + |extent|`.
    pub max: [i64; 3],
    /// Per axis, whether the stored extent was negative.
    pub normalized_axes: [bool; 3],
}

impl BlockRecord {
    /// Midpoint of the normalised box, the pivot the block matrix rotates
    /// about.
    pub fn centre(&self) -> [f64; 3] {
        [
            midpoint(self.min[0], self.max[0]),
            midpoint(self.min[1], self.max[1]),
            midpoint(self.min[2], self.max[2]),
        ]
    }
}

fn midpoint(min: i64, max: i64) -> f64 {
    (min as f64 + max as f64) / 2.0
}

/// The nine-integer transform accumulator a `BLKX` chunk loads.
///
/// This record carries no chunk offset because it also has a compiled default,
/// [`BlockTransform::COMPILED_DEFAULT`], which is not sourced from any chunk.
/// A resolved block reports where its accumulator came from instead; see
/// [`ResolvedBlock::transform_chunk_offset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BlockTransform {
    /// `+0x08`, `+0x0C`, `+0x10`. A per-axis integer multiplier applied in
    /// vertex space by the model builder. Returned unconverted; see
    /// [`PlacementRecord::build_scale`].
    pub build_scale: [i32; 3],
    /// `+0x14`, `+0x18`, `+0x1C`. `16.16` fixed-point degrees.
    pub rotation: [i32; 3],
    /// `+0x20`, `+0x24`, `+0x28`. Raw world units.
    pub translation: [i32; 3],
}

impl BlockTransform {
    /// The accumulator the module compiles in, and the value it returns to
    /// after every `BLK\0`. A `BLKX` therefore applies to exactly one block.
    pub const COMPILED_DEFAULT: Self = Self {
        build_scale: [1, 1, 1],
        rotation: [0, 0, 0],
        translation: [0, 0, 0],
    };

    /// Rotation components converted from `16.16` fixed point to degrees.
    pub fn rotation_degrees(&self) -> [f64; 3] {
        self.rotation.map(fixed_16_16_to_degrees)
    }
}

/// Converts a stored `16.16` rotation component to degrees.
///
/// Every one of the 56,709 rotation components in the shipped archive is an
/// exact multiple of `65536`, so every authored rotation is a whole number of
/// degrees. The conversion is nonetheless general.
pub fn fixed_16_16_to_degrees(raw: i32) -> f64 {
    f64::from(raw) / ROTATION_DEGREES_DIVISOR
}

/// What a placement's attachment field selects, before resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "attachment", rename_all = "snake_case")]
pub enum Attachment {
    /// `-2`: the enclosing block's anchor.
    BlockAnchoredRoot,
    /// `-1`: no parent.
    Unparented,
    /// Another instance key in the same scope, before rebasing.
    Instance { authored_key: i16 },
}

/// One `OBJ\0` record, exactly as stored.
///
/// Nothing in this struct is converted, scaled, or validated against an
/// expected value. In particular [`build_scale`] is a neutral per-axis integer
/// triple: converting it, guarding it against zero, and composing it with a
/// bias into `vertex * scale + bias` all belong to a model-build layer, not to
/// a record reader.
///
/// [`build_scale`]: PlacementRecord::build_scale
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlacementRecord {
    pub chunk_offset: u64,
    /// `+0x08`. Rebased by the enclosing `MON\0` namespace; see
    /// [`ResolvedPlacement::instance_key`].
    pub authored_instance_key: i16,
    /// `+0x0A`. Rebased in the same namespace when it names an instance.
    pub authored_attachment: i16,
    /// `+0x0C`. Accepted in `0..=7`; anything else is clamped by the loader.
    pub authored_node_kind: i16,
    /// `+0x0E`, `+0x12`, `+0x16`. A plain per-axis integer multiplier: the
    /// loader converts each with a bare integer-to-float load and no divisor,
    /// so a stored `1` means `1.0` and a stored `50` means `50.0`. It is a
    /// **vector**, not a scalar: 555 of the 1,092 non-identity triples in the
    /// shipped archive are anisotropic. Returned unconverted.
    pub build_scale: [i32; 3],
    /// `+0x1A`, `+0x1E`, `+0x22`. `16.16` fixed-point degrees.
    pub rotation: [i32; 3],
    /// `+0x26`, `+0x2A`, `+0x2E`. Raw world units, no scaling.
    pub translation: [i32; 3],
    /// `+0x32`, exactly as stored.
    pub authored_build_parameter: i16,
    /// `+0x32` after the loader's `& 0x1ff`.
    pub build_parameter: u16,
    /// `+0x34`, the authored flag word.
    pub flags: u32,
    /// `+0x38`, a geometry resource identifier. **Not** rebased by `MON\0`.
    pub geometry_id: i16,
}

impl PlacementRecord {
    /// The node kind the loader installs, and whether it had to clamp.
    ///
    /// An authored kind outside `0..=7` is replaced by [`DEFAULT_NODE_KIND`]
    /// and logged as legacy error `0x37`. Kind `-1` alone accounts for 13,692
    /// of the archive's 18,903 placements, so clamping is the common case and
    /// not an error path.
    pub fn node_kind(&self) -> (i16, bool) {
        if (0..=MAX_AUTHORED_NODE_KIND).contains(&self.authored_node_kind) {
            (self.authored_node_kind, false)
        } else {
            (DEFAULT_NODE_KIND, true)
        }
    }

    /// What the attachment field selects, before namespace rebasing.
    pub fn attachment(&self) -> Attachment {
        match self.authored_attachment {
            BLOCK_ANCHORED_ATTACHMENT => Attachment::BlockAnchoredRoot,
            UNPARENTED_ATTACHMENT => Attachment::Unparented,
            authored_key => Attachment::Instance { authored_key },
        }
    }

    /// Rotation components converted from `16.16` fixed point to degrees.
    pub fn rotation_degrees(&self) -> [f64; 3] {
        self.rotation.map(fixed_16_16_to_degrees)
    }

    /// Whether [`BLOCK_ANCHORED_FLAG`] is authored.
    ///
    /// In the shipped archive this bit and `attachment == -2` are the same
    /// 2,284 placements, exactly. [`resolve`] reports any record where the two
    /// disagree rather than preferring one of them.
    pub fn block_anchored_flag(&self) -> bool {
        self.flags & BLOCK_ANCHORED_FLAG != 0
    }

    /// Low sixteen bits of the flag word, the part that reaches the runtime
    /// 3D-object descriptor.
    pub fn flags_low16(&self) -> u16 {
        self.flags as u16
    }

    /// Whether the record requests the loader's name form, which it does by
    /// storing `-1` as the geometry identifier.
    ///
    /// No shipped placement does: `0` of 18,903. Reading the form is refused;
    /// see [`placement_name_form`].
    pub fn name_form_requested(&self) -> bool {
        self.geometry_id == -1
    }
}

/// Which per-actor marker a chunk is.
///
/// None of the four is a placement record and none ever appears inside a
/// `BLK\0` scope in the shipped archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorMarkerKind {
    /// `OBJL`, which follows `GP\0\0`.
    ModelList,
    /// `POFO`, which precedes `EYEO`.
    Form,
    /// `EYEO`, which follows the `POFO` run.
    Eye,
    /// `THNG`, which sits between `ENDR` and `GP\0\0`.
    Thing,
}

/// One per-actor marker chunk.
///
/// The twelve bytes hold a header and a single four-byte payload word. For
/// `THNG` and `EYEO` the low half is an instance key and the high half is
/// unread; for `POFO` and `OBJL` it is **two `i16` halves** and the accessors
/// below name them. The word is kept whole either way, so a reader that wants
/// the bytes still has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ActorMarkerRecord {
    pub chunk_offset: u64,
    pub kind: ActorMarkerKind,
    /// `+0x08`, retained raw.
    pub payload_word: u32,
}

impl ActorMarkerRecord {
    /// The instance key naming the scene node this fire origin sits on, for a
    /// `POFO` and `None` for anything else.
    ///
    /// **Rebasing is the caller's**, because a marker carries no record of the
    /// namespace in force where it was read. The key is authored; the instance key
    /// a placement registers is `namespace_base + authored`, and a chassis opens a
    /// namespace. See
    /// [BWD model-state records](../../../docs/formats/bwd-model-states.md#pofo-is-a-fire-origin-and-its-payload-is-two-halves).
    #[must_use]
    pub fn fire_origin_instance_key(&self) -> Option<i16> {
        matches!(self.kind, ActorMarkerKind::Form).then(|| self.payload_word as u16 as i16)
    }

    /// The instance key a `THNG` registers, for a `THNG` and `None` for
    /// anything else. **Rebasing is the caller's**, as for
    /// [`Self::fire_origin_instance_key`]: the dispatcher's `THNG` arm at
    /// `0x10071BFD` adds the namespace base before resolving the key. The
    /// physical update claims the first two registered per chassis as the
    /// body nodes its ground pass and a legged Mech's fall test ask; see
    /// `docs/formats/bwd-model-states.md`, *`THNG`'s payload is an instance
    /// key*.
    #[must_use]
    pub fn thing_instance_key(&self) -> Option<i16> {
        matches!(self.kind, ActorMarkerKind::Thing).then(|| self.payload_word as u16 as i16)
    }

    /// The instance key naming the actor's **aim node**, for an `EYEO` and
    /// `None` for anything else. **Rebasing is the caller's**, as for
    /// [`Self::fire_origin_instance_key`].
    ///
    /// The dispatcher's `EYEO` arm (`0x100722AC`) reads the `i16` at `+0x08`,
    /// rebases it by the namespace in force (`0x1007076A`), resolves it to a
    /// node (`0x1005E783`, `0x1001F010`) and stores the node on the actor's
    /// object at `+0x44` — the same three helpers the `POFO` arm beside it
    /// uses, and the halfword at `+0x0A` is not read. That node is what the
    /// projectile direction helper reads its rotation from, so every shot
    /// leaves along the node's facing, and it is where the cockpit camera
    /// sits: the view fill (`0x100235E1`) takes the view position from the
    /// node's world matrix when the subject has one. See
    /// `docs/formats/bwd-model-states.md`, *`EYEO` is the aim node*.
    #[must_use]
    pub fn eye_instance_key(&self) -> Option<i16> {
        matches!(self.kind, ActorMarkerKind::Eye).then(|| self.payload_word as u16 as i16)
    }

    /// Which body location this fire origin serves, zero-based over the `MEK`
    /// record's eight body-location records — head, left torso, centre torso, right
    /// torso, left arm, right arm, left leg, right leg.
    ///
    /// `None` for a marker that is not a `POFO`, and for a value outside `0..=7`:
    /// the runtime array has exactly eight entries, so anything else has no home.
    /// Every location the shipped archive authors is inside the range.
    #[must_use]
    pub fn fire_origin_location(&self) -> Option<u8> {
        if !matches!(self.kind, ActorMarkerKind::Form) {
            return None;
        }
        let location = (self.payload_word >> 16) as u16 as i16;
        u8::try_from(location)
            .ok()
            .filter(|location| usize::from(*location) < FIRE_ORIGIN_COUNT)
    }
}

impl ActorMarkerRecord {
    /// The instance key naming the model node an `OBJL` tags, for an `OBJL`
    /// and `None` for anything else. **Rebasing is the caller's**, as for
    /// [`Self::fire_origin_instance_key`]: the world loader's `OBJL` arm adds
    /// the namespace base in force (`0x1007076A`) before resolving the key.
    #[must_use]
    pub fn section_tag_instance_key(&self) -> Option<i16> {
        matches!(self.kind, ActorMarkerKind::ModelList).then(|| self.payload_word as u16 as i16)
    }

    /// Which body section the tagged node falls off with, zero-based over the
    /// same eight locations as [`Self::fire_origin_location`].
    ///
    /// **Authored one-based.** The loader stores the halfword at `+0x0A` on the
    /// node's object and the section-destruction handler compares it against
    /// its own one-based section index — `sections[(section - 1)]` at
    /// `0x10036AB3` — so `1` is the head and `8` the right leg, and this
    /// returns the value less one. `None` for a marker that is not an `OBJL`
    /// or a value outside `1..=8`; every shipped value is inside. See
    /// `docs/formats/bwd-model-states.md`, *`OBJL` is a section tag*.
    #[must_use]
    pub fn section_tag_location(&self) -> Option<u8> {
        if !matches!(self.kind, ActorMarkerKind::ModelList) {
            return None;
        }
        let authored = (self.payload_word >> 16) as u16 as i16;
        u8::try_from(authored)
            .ok()
            .filter(|value| (1..=FIRE_ORIGIN_COUNT as u8).contains(value))
            .map(|value| value - 1)
    }
}

/// Body locations a chassis can author a fire origin for.
///
/// **Eight, and the count is the original's own**: the actor object's constructor
/// clears exactly this many entries of the node array a `POFO` fills, which is what
/// fixes both the length and the location's zero-based encoding.
pub const FIRE_ORIGIN_COUNT: usize = 8;

/// Effect records the compiled table holds, and the bound the `XPLO` handler
/// range-checks an authored index against.
pub const EFFECT_INDEX_COUNT: i16 = 36;
/// The effect index the loader substitutes for an out-of-range authored one.
///
/// The handler tests `0 <= index < 36` at `0x10072893` and writes this on
/// failure, so a bad index selects the missile impact rather than being
/// rejected. No shipped record needs it.
pub const DEFAULT_EFFECT_INDEX: i16 = 3;
/// Sentinel in an `XPLO` image field meaning the effect shows no frame set.
pub const NO_IMAGE_REGISTRY_ID: i16 = -1;

/// One `XPLO` record: what one effect index looks like.
///
/// The record carries no geometry of its own. It names the `OBJ\0` placement
/// that precedes it — which is where the model and the scene node come from —
/// and says which of the compiled effect table's records that placement serves.
/// The loader binds the placement's scene node into the next free slot of the
/// 255-entry runtime effect pool and stores the index alongside it; the spawner
/// then only ever considers a pool slot already bound to the index it wants, so
/// **an effect index with no `XPLO` record can never spawn at all**.
///
/// See `docs/formats/bwd-effect-bindings.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EffectBindingRecord {
    pub chunk_offset: u64,
    /// `+0x08`. The instance key of the placement this record binds, before any
    /// `MON\0` rebasing. Every shipped record names the placement immediately
    /// before it.
    pub authored_instance_key: i16,
    /// `+0x0A`. An identifier in the authored image registry, or
    /// [`NO_IMAGE_REGISTRY_ID`] for an effect that animates no texture.
    ///
    /// See [BWD authored image registry](../../../docs/formats/bwd-image-registry.md).
    pub authored_image_registry_id: i16,
    /// `+0x0C`, exactly as stored, before the loader's range check.
    pub authored_effect_index: i16,
}

impl EffectBindingRecord {
    /// The effect index the loader installs, and whether it had to substitute.
    ///
    /// An authored index outside `0..36` is replaced by
    /// [`DEFAULT_EFFECT_INDEX`]. No shipped record is out of range, so the
    /// substitution is specified rather than observed.
    #[must_use]
    pub fn effect_index(&self) -> (i16, bool) {
        if (0..EFFECT_INDEX_COUNT).contains(&self.authored_effect_index) {
            (self.authored_effect_index, false)
        } else {
            (DEFAULT_EFFECT_INDEX, true)
        }
    }

    /// The frame set this effect plays, or `None` where it animates nothing.
    #[must_use]
    pub fn image_registry_id(&self) -> Option<i16> {
        (self.authored_image_registry_id != NO_IMAGE_REGISTRY_ID)
            .then_some(self.authored_image_registry_id)
    }
}

/// One `BTHG` record: the projectile-pool counterpart of an `XPLO`.
///
/// It has the same shape and the same binding rule — it names the placement
/// before it — but it fills the 255-entry projectile pool at `0x1023C900`
/// instead, and carries one payload halfword rather than two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProjectileBindingRecord {
    pub chunk_offset: u64,
    /// `+0x08`. As [`EffectBindingRecord::authored_instance_key`].
    pub authored_instance_key: i16,
    /// `+0x0A`, written to the projectile-pool entry's `+0x00` at
    /// `0x100727BD`.
    ///
    /// **Retained without a name.** The field the loader writes it to is
    /// initialised to `-1` and this project has not recovered a reader for it,
    /// so calling it a projectile class would be a guess. Shipped values are
    /// `0..=12`.
    pub authored_payload: i16,
}

fn fixed_chunk<'a>(
    chunk: SceneChunk<'a>,
    tag: &'static str,
    expected: usize,
) -> Result<&'a [u8], SceneError> {
    let bytes = chunk.bytes;
    if bytes.len() < CHUNK_HEADER_LEN {
        return Err(SceneError::ChunkTooSmall {
            offset: chunk.offset,
            actual: bytes.len(),
        });
    }
    let actual_tag = chunk.tag().unwrap_or_default();
    if actual_tag != tag {
        return Err(SceneError::TagMismatch {
            offset: chunk.offset,
            expected: tag,
            actual: actual_tag.to_owned(),
        });
    }
    if bytes.len() != expected {
        return Err(SceneError::FixedSizeMismatch {
            offset: chunk.offset,
            tag,
            expected,
            actual: bytes.len(),
        });
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().expect("checked header"));
    if declared as usize != bytes.len() {
        return Err(SceneError::DeclaredSizeMismatch {
            offset: chunk.offset,
            tag,
            declared,
            actual: bytes.len(),
        });
    }
    Ok(bytes)
}

fn read_i32(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("checked chunk length"),
    )
}

fn read_i32x3(bytes: &[u8], offset: usize) -> [i32; 3] {
    [
        read_i32(bytes, offset),
        read_i32(bytes, offset + 4),
        read_i32(bytes, offset + 8),
    ]
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("checked chunk length"),
    )
}

fn normalize_extent(corner: i32, extent: i32) -> (i64, i64, bool) {
    let corner = i64::from(corner);
    let extent = i64::from(extent);
    if extent < 0 {
        let min = corner + extent;
        (min, min - extent, true)
    } else {
        (corner, corner + extent, false)
    }
}

/// Reads one `BLK\0` chunk.
pub fn read_block(chunk: SceneChunk<'_>) -> Result<BlockRecord, SceneError> {
    let bytes = fixed_chunk(chunk, BLOCK_TAG, BLOCK_CHUNK_LEN)?;
    let authored_corner = read_i32x3(bytes, 0x08);
    let authored_extent = read_i32x3(bytes, 0x14);
    let x = normalize_extent(authored_corner[0], authored_extent[0]);
    let y = normalize_extent(authored_corner[1], authored_extent[1]);
    let z = normalize_extent(authored_corner[2], authored_extent[2]);
    Ok(BlockRecord {
        chunk_offset: chunk.offset,
        authored_corner,
        authored_extent,
        min: [x.0, y.0, z.0],
        max: [x.1, y.1, z.1],
        normalized_axes: [x.2, y.2, z.2],
    })
}

/// Reads one `BLKX` chunk.
pub fn read_block_transform(chunk: SceneChunk<'_>) -> Result<BlockTransform, SceneError> {
    let bytes = fixed_chunk(chunk, BLOCK_TRANSFORM_TAG, BLOCK_TRANSFORM_CHUNK_LEN)?;
    Ok(BlockTransform {
        build_scale: read_i32x3(bytes, 0x08),
        rotation: read_i32x3(bytes, 0x14),
        translation: read_i32x3(bytes, 0x20),
    })
}

/// Validates one `ENDB` chunk. The record is a header and nothing else.
pub fn read_block_end(chunk: SceneChunk<'_>) -> Result<(), SceneError> {
    fixed_chunk(chunk, BLOCK_END_TAG, BLOCK_END_CHUNK_LEN).map(|_| ())
}

/// Validates one `ELSB` chunk. The record is a header and nothing else, and its
/// legacy consumer is a five-byte bare return.
pub fn read_block_else(chunk: SceneChunk<'_>) -> Result<(), SceneError> {
    fixed_chunk(chunk, BLOCK_ELSE_TAG, BLOCK_ELSE_CHUNK_LEN).map(|_| ())
}

/// Validates one `REPR` chunk. The record is a header and nothing else.
pub fn read_model_state(chunk: SceneChunk<'_>) -> Result<(), SceneError> {
    fixed_chunk(chunk, MODEL_STATE_TAG, MODEL_STATE_CHUNK_LEN).map(|_| ())
}

/// Validates one `ENDR` chunk. The record is a header and nothing else.
pub fn read_model_state_end(chunk: SceneChunk<'_>) -> Result<(), SceneError> {
    fixed_chunk(chunk, MODEL_STATE_END_TAG, MODEL_STATE_END_CHUNK_LEN).map(|_| ())
}

/// Reads one `OBJL` chunk.
pub fn read_actor_model_list(chunk: SceneChunk<'_>) -> Result<ActorMarkerRecord, SceneError> {
    read_actor_marker(chunk, ACTOR_MODEL_LIST_TAG, ActorMarkerKind::ModelList)
}

/// Reads one `POFO` chunk.
pub fn read_actor_form(chunk: SceneChunk<'_>) -> Result<ActorMarkerRecord, SceneError> {
    read_actor_marker(chunk, ACTOR_FORM_TAG, ActorMarkerKind::Form)
}

/// Reads one `EYEO` chunk.
pub fn read_actor_eye(chunk: SceneChunk<'_>) -> Result<ActorMarkerRecord, SceneError> {
    read_actor_marker(chunk, ACTOR_EYE_TAG, ActorMarkerKind::Eye)
}

/// Reads one `THNG` chunk.
pub fn read_actor_thing(chunk: SceneChunk<'_>) -> Result<ActorMarkerRecord, SceneError> {
    read_actor_marker(chunk, ACTOR_THING_TAG, ActorMarkerKind::Thing)
}

fn read_actor_marker(
    chunk: SceneChunk<'_>,
    tag: &'static str,
    kind: ActorMarkerKind,
) -> Result<ActorMarkerRecord, SceneError> {
    let bytes = fixed_chunk(chunk, tag, ACTOR_MARKER_CHUNK_LEN)?;
    Ok(ActorMarkerRecord {
        chunk_offset: chunk.offset,
        kind,
        payload_word: u32::from_le_bytes(bytes[8..12].try_into().expect("checked chunk length")),
    })
}

/// Reads one `XPLO` chunk.
pub fn read_effect_binding(chunk: SceneChunk<'_>) -> Result<EffectBindingRecord, SceneError> {
    let bytes = fixed_chunk(chunk, EFFECT_BINDING_TAG, EFFECT_BINDING_CHUNK_LEN)?;
    Ok(EffectBindingRecord {
        chunk_offset: chunk.offset,
        authored_instance_key: read_i16(bytes, 0x08),
        authored_image_registry_id: read_i16(bytes, 0x0a),
        authored_effect_index: read_i16(bytes, 0x0c),
    })
}

/// Reads one `BTHG` chunk.
pub fn read_projectile_binding(
    chunk: SceneChunk<'_>,
) -> Result<ProjectileBindingRecord, SceneError> {
    let bytes = fixed_chunk(chunk, PROJECTILE_BINDING_TAG, PROJECTILE_BINDING_CHUNK_LEN)?;
    Ok(ProjectileBindingRecord {
        chunk_offset: chunk.offset,
        authored_instance_key: read_i16(bytes, 0x08),
        authored_payload: read_i16(bytes, 0x0a),
    })
}

/// Reads one `OBJ\0` chunk.
pub fn read_placement(chunk: SceneChunk<'_>) -> Result<PlacementRecord, SceneError> {
    let bytes = fixed_chunk(chunk, PLACEMENT_TAG, PLACEMENT_CHUNK_LEN)?;
    let authored_build_parameter = read_i16(bytes, 0x32);
    Ok(PlacementRecord {
        chunk_offset: chunk.offset,
        authored_instance_key: read_i16(bytes, 0x08),
        authored_attachment: read_i16(bytes, 0x0a),
        authored_node_kind: read_i16(bytes, 0x0c),
        build_scale: read_i32x3(bytes, 0x0e),
        rotation: read_i32x3(bytes, 0x1a),
        translation: read_i32x3(bytes, 0x26),
        authored_build_parameter,
        build_parameter: authored_build_parameter as u16 & BUILD_PARAMETER_MASK,
        flags: u32::from_le_bytes(bytes[0x34..0x38].try_into().expect("checked chunk length")),
        geometry_id: read_i16(bytes, 0x38),
    })
}

/// Reads the placement name form the legacy loader consults when the geometry
/// identifier is `-1`.
///
/// The form begins at `+0x3A` and runs twelve bytes, so it ends ten bytes past
/// the end of a 60-byte `OBJ\0` chunk. The legacy loader copies those twelve
/// bytes regardless, taking ten bytes of whatever follows the chunk. **This
/// function refuses.** It is provided so that the refusal is explicit and
/// testable rather than an omission, and so that an authored 70-byte record, if
/// one ever appears, still has a reader.
pub fn placement_name_form(chunk: SceneChunk<'_>) -> Result<String, SceneError> {
    if chunk.bytes.len() < CHUNK_HEADER_LEN {
        return Err(SceneError::ChunkTooSmall {
            offset: chunk.offset,
            actual: chunk.bytes.len(),
        });
    }
    let required = PLACEMENT_NAME_FORM_OFFSET + PLACEMENT_NAME_FORM_LEN;
    let field = chunk
        .bytes
        .get(PLACEMENT_NAME_FORM_OFFSET..required)
        .ok_or(SceneError::NameFormOutOfChunk {
            offset: chunk.offset,
            required,
            available: chunk.bytes.len(),
        })?;
    let length = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    Ok(String::from_utf8_lossy(&field[..length]).into_owned())
}

/// A four-by-four matrix in row-major order, applied to a column vector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matrix4 {
    pub rows: [[f64; 4]; 4],
}

impl Matrix4 {
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    /// A pure translation.
    pub fn translation(offset: [f64; 3]) -> Self {
        let mut matrix = Self::IDENTITY;
        matrix.rows[0][3] = offset[0];
        matrix.rows[1][3] = offset[1];
        matrix.rows[2][3] = offset[2];
        matrix
    }

    /// A rotation about the x axis, in degrees.
    pub fn rotation_x(degrees: f64) -> Self {
        let (sin, cos) = sin_cos_degrees(degrees);
        let mut matrix = Self::IDENTITY;
        matrix.rows[1][1] = cos;
        matrix.rows[1][2] = -sin;
        matrix.rows[2][1] = sin;
        matrix.rows[2][2] = cos;
        matrix
    }

    /// A rotation about the y axis, in degrees.
    pub fn rotation_y(degrees: f64) -> Self {
        let (sin, cos) = sin_cos_degrees(degrees);
        let mut matrix = Self::IDENTITY;
        matrix.rows[0][0] = cos;
        matrix.rows[0][2] = sin;
        matrix.rows[2][0] = -sin;
        matrix.rows[2][2] = cos;
        matrix
    }

    /// A rotation about the z axis, in degrees.
    pub fn rotation_z(degrees: f64) -> Self {
        let (sin, cos) = sin_cos_degrees(degrees);
        let mut matrix = Self::IDENTITY;
        matrix.rows[0][0] = cos;
        matrix.rows[0][1] = -sin;
        matrix.rows[1][0] = sin;
        matrix.rows[1][1] = cos;
        matrix
    }

    /// The three per-axis rotations combined in the caller's chosen order.
    pub fn rotation(degrees: [f64; 3], order: RotationOrder) -> Self {
        let mut matrix = Self::IDENTITY;
        for axis in order.application_order() {
            let step = match axis {
                Axis::X => Self::rotation_x(degrees[0]),
                Axis::Y => Self::rotation_y(degrees[1]),
                Axis::Z => Self::rotation_z(degrees[2]),
            };
            // Later steps pre-multiply, so the first axis in the order is the
            // one applied first to a point.
            matrix = step.multiply(&matrix);
        }
        matrix
    }

    /// Matrix product `self * other`.
    pub fn multiply(&self, other: &Self) -> Self {
        let mut rows = [[0.0f64; 4]; 4];
        for (row_index, row) in rows.iter_mut().enumerate() {
            for (column_index, cell) in row.iter_mut().enumerate() {
                let mut sum = 0.0;
                for step in 0..4 {
                    sum += self.rows[row_index][step] * other.rows[step][column_index];
                }
                *cell = sum;
            }
        }
        Self { rows }
    }

    /// Applies the matrix to a point, treating the fourth component as one.
    pub fn transform_point(&self, point: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0f64; 3];
        for (index, value) in out.iter_mut().enumerate() {
            let row = self.rows[index];
            *value = row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + row[3];
        }
        out
    }
}

/// Sine and cosine of an angle in degrees, exact on the four quarter turns.
///
/// Every shipped rotation is a whole number of degrees and quarter turns are
/// common, so the quarter turns are answered from constants rather than through
/// radians. `cos(90.0f64.to_radians())` is not zero, and a matrix built from it
/// leaves a residue that a reimplementation would then have to explain away.
fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    /// Sine and cosine of the four quarter turns, indexed by turn / 90.
    const QUARTER_TURNS: [(f64, f64); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];

    let turn = degrees.rem_euclid(360.0);
    let quarter = turn / 90.0;
    if quarter.fract() == 0.0 {
        if let Some(exact) = QUARTER_TURNS.get(quarter as usize) {
            return *exact;
        }
    }
    degrees.to_radians().sine_cosine()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The order in which the three per-axis rotations of a `BLKX` accumulator are
/// applied to a point.
///
/// The variant name lists the axes in application order, so
/// [`RotationOrder::Xyz`] means the x rotation is applied to a point first and the
/// z rotation last.
///
/// **The scene placement path's order is recovered: it is [`RotationOrder::Zxy`]**,
/// and [`PLACEMENT_ROTATION_ORDER`] names it. The matrix builder at `0x10031EC9`
/// composes `Ry · Rx · Rz`, which applied to a column vector means z first. It was
/// read off the six matrix entries the builder writes, cross-checked against the
/// three single-axis fast paths in the same function, and confirmed by the
/// cross-product completion at `0x1003185C` that fills the seventh through ninth.
///
/// The parameter survives because **the engine genuinely supports three orders**:
/// the builder selects among them on the low two bits of a flag word, and the
/// placement path passes zero. A caller reproducing one of the other two needs to
/// say so. An earlier revision of this document recorded the order as unrecovered
/// and left every caller guessing `Xyz`; that guess happened to be harmless for
/// chassis models, whose placements carry no rotation at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RotationOrder {
    Xyz,
    Xzy,
    Yxz,
    Yzx,
    Zxy,
    Zyx,
}

/// The order the scene placement path composes its rotations in.
///
/// **Recovered**, from the matrix builder at `0x10031EC9`: it composes
/// `Ry · Rx · Rz`, so applied to a point the z rotation goes first. Every caller
/// resolving a scene or a chassis should pass this rather than choosing.
pub const PLACEMENT_ROTATION_ORDER: RotationOrder = RotationOrder::Zxy;

impl RotationOrder {
    /// The axes in the order they are applied to a point.
    pub fn application_order(self) -> [Axis; 3] {
        match self {
            Self::Xyz => [Axis::X, Axis::Y, Axis::Z],
            Self::Xzy => [Axis::X, Axis::Z, Axis::Y],
            Self::Yxz => [Axis::Y, Axis::X, Axis::Z],
            Self::Yzx => [Axis::Y, Axis::Z, Axis::X],
            Self::Zxy => [Axis::Z, Axis::X, Axis::Y],
            Self::Zyx => [Axis::Z, Axis::Y, Axis::X],
        }
    }
}

/// Builds a block's own matrix from its box and its captured accumulator.
///
/// ```text
/// M = T(centre) . T(translation) . R(rotation) . T(-centre)
/// ```
///
/// The box centre is the pivot: the block rotates about its own middle and is
/// then displaced by the accumulator's translation. The accumulator's build
/// scale takes no part in this; it is a vertex-space quantity and never enters
/// a matrix.
pub fn block_local_matrix(
    block: &BlockRecord,
    transform: &BlockTransform,
    order: RotationOrder,
) -> Matrix4 {
    let centre = block.centre();
    let negated = [-centre[0], -centre[1], -centre[2]];
    let translation = transform.translation.map(f64::from);
    Matrix4::translation(centre)
        .multiply(&Matrix4::translation(translation))
        .multiply(&Matrix4::rotation(transform.rotation_degrees(), order))
        .multiply(&Matrix4::translation(negated))
}

/// The `BLKX` accumulator standing at a resource boundary.
///
/// **The accumulator is a module-level global, not a per-resource local**, and
/// is carried independently of the active enclosing block matrix. The
/// `BLKX` handler `0x1005EF87` writes nine dwords to `0x1009FC00`; the `BLK\0`
/// handler `0x1005EA6E` copies them into the block's own record and then
/// restores `0x1009FC00` from the compiled default at `0x1009FC28`. The `INCL`
/// arm at `0x100731B0` neither saves the accumulator, nor clears it, nor
/// restores it — it pushes the dispatcher as a callback and re-enters. So an
/// accumulator loaded before an `INCL` is still standing inside the included
/// resource, and the first `BLK\0` in that resource captures it.
///
/// There is therefore **no separate include transform** to decode. A caller
/// walking a closure reproduces the placement by threading this value from one
/// resource to the next in ingest order, which is what
/// [`resolve_continuing`] is for. A caller that resolves each resource from the
/// compiled default draws every included resource at its own authored
/// coordinates; see `docs/formats/bwd-world-construction.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PendingTransform {
    /// The accumulator itself.
    pub transform: BlockTransform,
    /// Offset of the `BLKX` that loaded it, or `None` at the compiled default.
    ///
    /// An offset is unique within a resource and not across a closure, so this
    /// names a chunk in whichever resource loaded it. When a resolution consumed
    /// a carried accumulator, [`ResolvedBlock::transform_carried`] says the
    /// offset belongs to an earlier resource rather than this one.
    pub chunk_offset: Option<u64>,
}

impl PendingTransform {
    /// Nothing pending: the compiled default, from no chunk.
    pub const NONE: Self = Self {
        transform: BlockTransform::COMPILED_DEFAULT,
        chunk_offset: None,
    };

    /// Whether a `BLKX` loaded this, as opposed to it being the compiled default.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        self.chunk_offset.is_some()
    }
}

impl Default for PendingTransform {
    fn default() -> Self {
        Self::NONE
    }
}

/// Which of the two placement languages a chunk sequence uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LanguagesObserved {
    /// At least one `BLK\0` chunk was seen.
    pub block_placement: bool,
    /// At least one `REPR` chunk was seen.
    pub model_states: bool,
}

/// One resolved block scope.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedBlock {
    pub index: usize,
    /// Runtime block-table slot, or `None` once the 32-slot budget is spent.
    pub slot: Option<usize>,
    /// Nesting depth, counting from one at the outermost block.
    pub depth: usize,
    /// Enclosing block, when this one is nested.
    pub parent: Option<usize>,
    pub record: BlockRecord,
    pub transform: BlockTransform,
    /// Offset of the `BLKX` that supplied the accumulator, or `None` when the
    /// block took [`BlockTransform::COMPILED_DEFAULT`].
    pub transform_chunk_offset: Option<u64>,
    /// Whether the accumulator was carried in from an earlier resource rather
    /// than loaded by a `BLKX` in this one.
    ///
    /// When true, [`Self::transform_chunk_offset`] names a chunk in that earlier
    /// resource, and this block is an included resource being placed by the
    /// `BLKX` that stood before its `INCL`. See [`PendingTransform`].
    pub transform_carried: bool,
    /// `T(centre) . T(translation) . R(rotation) . T(-centre)`.
    pub local_matrix: Matrix4,
    /// The local matrix composed with the parent's world matrix exactly once.
    pub world_matrix: Matrix4,
    /// Placements registered inside this scope, in chunk order.
    pub placements: Vec<usize>,
    /// Whether an `ENDB` closed this scope.
    pub closed: bool,
}

/// A placement's attachment after namespace rebasing and registry lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "attachment", rename_all = "snake_case")]
pub enum ResolvedAttachment {
    /// `-2`: parented to the enclosing block's anchor.
    BlockAnchoredRoot,
    /// `-1`: no parent.
    Unparented,
    /// Resolved to an instance already registered in the same scope.
    Instance { key: i32, placement: usize },
    /// Named an instance that the registry did not hold at lookup time. The
    /// legacy loader logs error `0x2D` and degrades to unparented; so does
    /// this, with the requested key retained.
    Degraded { requested_key: i32 },
}

/// Which matrix a placement's own local transform composes with.
///
/// This is a separate question from [`ResolvedAttachment`], which reports what
/// the authored field *says*. The two were once assumed to answer each other
/// and they do not: an attachment of `-1` inside a block scope names no parent
/// and is still expressed in the block's space.
///
/// The deferred instantiation path makes the identical block-matrix
/// multiplication — same block-table slot, same local matrix, same
/// destination — for an attachment of `-1` as it does for `-2`. The named-parent
/// case is the one that omits it, and correctly so, because the parent it
/// composes with already carries the block matrix.
///
/// See `docs/reverse-engineering/scene-assembly-validation.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "space", rename_all = "snake_case")]
pub enum PlacementSpace {
    /// Composed with the enclosing block's world matrix.
    ///
    /// The block is the one that was open when this record was read. That is
    /// the block the runtime uses too: the index is stored on the instance
    /// rather than re-read from whichever block happens to be current when the
    /// deferred placement is finally instantiated.
    Block { block: usize },
    /// Composed with a named parent instance, which already carries the block
    /// matrix. Applying the block matrix here as well would apply it twice.
    ParentInstance { placement: usize },
    /// No enclosing block scope and no resolved parent. The record's own local
    /// transform stands alone.
    Unattached,
}

/// One resolved `OBJ\0` placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ResolvedPlacement {
    pub index: usize,
    pub record: PlacementRecord,
    /// Enclosing block scope, when the placement is block-scoped.
    pub block: Option<usize>,
    /// Enclosing model-state slot, when the placement is state-scoped.
    pub model_state_slot: Option<usize>,
    /// Namespace rebase in force when this record was read.
    pub namespace_base: i32,
    /// `namespace_base + authored_instance_key`.
    pub instance_key: i32,
    pub attachment: ResolvedAttachment,
    /// The matrix this placement's local transform composes with, which is not
    /// decided by [`Self::attachment`] alone.
    pub space: PlacementSpace,
    /// Node kind after the loader's clamp.
    pub node_kind: i16,
    pub node_kind_clamped: bool,
}

/// One model-state slot of the enclosing instance record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelStateSlot {
    /// Slot index within the instance record, `0..5`.
    pub index: usize,
    /// Offset of the `REPR` that opened the slot.
    pub chunk_offset: u64,
    /// Placements read while this slot was current, in chunk order.
    pub placements: Vec<usize>,
}

/// A namespace control chunk and the rebase it leaves in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum NamespaceEvent {
    /// `MON\0`: advances the monotonic namespace counter by
    /// [`NAMESPACE_STRIDE`] and installs it as the rebase.
    Opened { chunk_offset: u64, base: i32 },
    /// `MOFF`: clears the rebase to zero. It does **not** rewind the counter,
    /// so the next `MON\0` opens a namespace that was never used before.
    Reset { chunk_offset: u64, base: i32 },
}

/// Everything [`resolve`] reports without failing the walk.
///
/// Every variant is a legacy behaviour observed rather than reproduced, or a
/// structural inconsistency in the supplied sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum SceneIssue {
    /// A chunk of a known scene tag did not read as its record.
    RecordUnreadable {
        chunk_offset: u64,
        tag: String,
        message: String,
    },
    /// An `ENDB` arrived with no block scope open. The legacy depth counter
    /// goes negative; this one stays at zero.
    BlockEndWithoutOpenBlock { chunk_offset: u64 },
    /// A block scope was still open when the sequence ended.
    BlockNotClosed { chunk_offset: u64, block: usize },
    /// A `BLK\0` arrived after the 32-slot block table was spent. `ENDB` never
    /// frees a slot, so this is a per-load budget rather than a nesting limit.
    BlockSlotBudgetExhausted { chunk_offset: u64, budget: usize },
    /// A block nested two or more deep. The legacy composition walks the whole
    /// ancestor chain multiplying each ancestor's already-composed matrix, so
    /// every ancestor above the immediate parent is applied twice. This
    /// resolver composes once, with the immediate parent only, and reports the
    /// divergence here. No shipped resource nests deeper than one.
    AncestorMatrixDoubleComposition {
        chunk_offset: u64,
        block: usize,
        depth: usize,
    },
    /// A `BLK\0` box had a negative extent on this axis and was normalised. No
    /// shipped block does.
    NegativeExtentNormalized { chunk_offset: u64, axis: Axis },
    /// A `BLKX` accumulator was replaced or discarded before any `BLK\0`
    /// consumed it.
    ///
    /// `carried` says the accumulator had been handed in from an earlier
    /// resource, so `chunk_offset` names a chunk in *that* resource and what was
    /// lost is an include's placement. No shipped resource does this: none of
    /// the 66 resources an `INCL` places carries a `BLKX` of its own.
    BlockTransformDiscarded { chunk_offset: u64, carried: bool },
    /// An `ELSB` chunk. The tag is dispatched and its consumer returns
    /// immediately, so it does nothing at all; the shipped archive holds none.
    InertElseBlock { chunk_offset: u64 },
    /// An authored node kind outside `0..=7`. The loader clamps to
    /// [`DEFAULT_NODE_KIND`] and logs error `0x37`.
    NodeKindClamped {
        chunk_offset: u64,
        authored: i16,
        effective: i16,
    },
    /// An attachment naming an instance the scope's registry did not hold.
    /// Lookup runs before the record registers its own key, so a self-reference
    /// and a forward reference both land here. The loader logs error `0x2D` and
    /// degrades to unparented; exactly one shipped placement does this.
    AttachmentUnresolved {
        chunk_offset: u64,
        requested_key: i32,
    },
    /// A placement whose geometry identifier is `-1`, which asks the loader for
    /// its name form. Reading that form leaves the chunk by ten bytes, so it is
    /// refused. No shipped placement requests it.
    NameFormRefused { chunk_offset: u64 },
    /// `attachment == -2` and the [`BLOCK_ANCHORED_FLAG`] bit disagree. Across
    /// the shipped archive they are the same 2,284 records, so a disagreement
    /// means the record is not authored the way any shipped record is.
    BlockAnchorFlagDisagreement {
        chunk_offset: u64,
        authored_attachment: i16,
        flags: u32,
    },
    /// A sixth `REPR`. The instance record holds five model slots and the
    /// legacy write is unbounded, so slot five lands on the attachment field of
    /// the same record. The slot is refused instead. No shipped resource
    /// authors more than five.
    ModelStateSlotOverflow {
        chunk_offset: u64,
        slot_index: usize,
        budget: usize,
    },
    /// An `ENDR` with no model-state region open.
    ModelStateEndWithoutOpenState { chunk_offset: u64 },
    /// A model-state region was still open when the sequence ended.
    ModelStateNotClosed { chunk_offset: u64 },
    /// A per-actor marker inside a block scope. `OBJL`, `POFO`, and `THNG` are
    /// actor records, not placement records, and none appears inside a block in
    /// the shipped archive.
    ActorMarkerInsideBlock { chunk_offset: u64, tag: String },
    /// The sequence used both placement languages. No shipped resource does:
    /// 259 hold `BLK\0` without `REPR`, 128 hold `REPR` without `BLK\0`, and
    /// none holds both.
    MixedPlacementLanguages { chunk_offset: u64 },
}

/// The result of walking one ordered chunk sequence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SceneResolution {
    /// The enclosing resource's open block, in authored axes. Included roots
    /// inherit it even after BLK has consumed the pending BLKX accumulator.
    pub inherited_block: Option<Matrix4>,
    /// Active block matrix at each NAVP, before the runtime's basis conversion.
    pub marker_transforms: std::collections::BTreeMap<u64, Matrix4>,
    /// The convention the caller chose for composing the three rotations.
    pub rotation_order: RotationOrder,
    pub blocks: Vec<ResolvedBlock>,
    pub placements: Vec<ResolvedPlacement>,
    pub model_state_slots: Vec<ModelStateSlot>,
    pub actor_markers: Vec<ActorMarkerRecord>,
    pub namespaces: Vec<NamespaceEvent>,
    pub languages: LanguagesObserved,
    /// Greatest block nesting depth reached, counting from one.
    pub max_block_depth: usize,
    /// Block-table slots consumed. `ENDB` never returns one.
    pub block_slots_used: usize,
    /// `ELSB` chunks seen. Each does nothing.
    pub else_block_chunks: usize,
    /// The accumulator still standing when the sequence ended.
    ///
    /// **This is an output, not a leftover.** The accumulator is a global and an
    /// `INCL` does not disturb it, so a closure walk hands this to the next
    /// resource; see [`PendingTransform`] and [`resolve_continuing`].
    pub pending_transform: PendingTransform,
    pub issues: Vec<SceneIssue>,
}

/// Walks one ordered chunk sequence and resolves both placement languages.
///
/// The walk is pure: it reads only the bytes handed to it, never fails, and
/// reports every anomaly through [`SceneResolution::issues`]. It reproduces the
/// legacy transform accumulator, block stack, identifier-rebase namespaces, and
/// the two scoped instance registries, and it reproduces none of the legacy
/// defects on those paths.
///
/// `rotation_order` is required rather than defaulted because the axis order is
/// not a recovered fact; see [`RotationOrder`].
///
/// This resolves **one resource standing alone**: it starts at the compiled
/// default and reports a `BLKX` left unconsumed at the end as
/// [`SceneIssue::BlockTransformDiscarded`]. A caller walking a closure wants
/// [`resolve_continuing`] instead, because there an unconsumed accumulator is
/// not discarded — it places the resource that comes next.
pub fn resolve(chunks: &[SceneChunk<'_>], rotation_order: RotationOrder) -> SceneResolution {
    let mut state = Resolver::new(rotation_order, PendingTransform::NONE, false);
    for chunk in chunks {
        state.step(*chunk);
    }
    state.finish()
}

/// Walks one chunk sequence with an accumulator carried in from the resource
/// before it, and reports the one it leaves standing.
///
/// **This is the closure-walk entry point**, and the difference from [`resolve`]
/// is the whole of how an included resource is placed. Pass
/// [`PendingTransform::NONE`] for the root of a closure and each resolution's
/// [`SceneResolution::pending_transform`] for every resource after it, in ingest
/// order. A `BLKX` that no block in its own resource consumes is then not an
/// issue: it is the transform of the `INCL` that follows it.
///
/// The caller owns one further judgement that this cannot make: an accumulator
/// still pending after the **last** resource of a closure really is discarded,
/// and only the walker knows which resource is last.
pub fn resolve_continuing(
    chunks: &[SceneChunk<'_>],
    rotation_order: RotationOrder,
    incoming: PendingTransform,
) -> SceneResolution {
    resolve_including(chunks, rotation_order, incoming, |_, pending| pending)
}

/// Walks one chunk sequence and hands the accumulator to each `INCL` in turn.
///
/// **This is the faithful shape of ingest and the other two entry points are
/// conveniences over it.** An `INCL` is not a record the accumulator flows past:
/// the arm at `0x100731B0` re-enters the dispatcher with the global standing, the
/// included resource's first `BLK\0` captures it, and whatever the include leaves
/// in the global is what the chunks after the `INCL` see. So a closure walk has to
/// *interleave* — resolve the parent's chunks up to an `INCL`, resolve the
/// include, then carry on — and a walk that resolves a parent whole before
/// descending gives each include the accumulator of the last `BLKX` in the file
/// instead of the one standing before it.
///
/// `on_include` is called for every `INCL` chunk, in chunk order, with that
/// chunk's offset and the accumulator standing when it was read. It returns the
/// accumulator standing after the include, which the walk then adopts. A caller
/// that cannot open the include returns what it was given, which is what the
/// module does when its opener fails.
pub fn resolve_including<F>(
    chunks: &[SceneChunk<'_>],
    rotation_order: RotationOrder,
    incoming: PendingTransform,
    on_include: F,
) -> SceneResolution
where
    F: FnMut(u64, PendingTransform) -> PendingTransform,
{
    let mut on_include = on_include;
    resolve_including_scoped(
        chunks,
        rotation_order,
        incoming,
        None,
        |offset, pending, _| on_include(offset, pending),
    )
}

/// As `resolve_including`, also carrying the active enclosing block across a
/// balanced included resource. The pending accumulator and the captured block
/// are separate state; neither can substitute for the other.
pub fn resolve_including_scoped<F>(
    chunks: &[SceneChunk<'_>],
    rotation_order: RotationOrder,
    incoming: PendingTransform,
    inherited_block: Option<Matrix4>,
    on_include: F,
) -> SceneResolution
where
    F: FnMut(u64, PendingTransform, Option<Matrix4>) -> PendingTransform,
{
    let mut state = Resolver::new(rotation_order, incoming, true);
    state.result.inherited_block = inherited_block;
    state.on_include = Some(Box::new(on_include));
    for chunk in chunks {
        state.step(*chunk);
    }
    state.finish()
}

/// The two instance registries. They are keyed by rebased instance key and are
/// never merged, because the two languages never co-occur.
#[derive(Default)]
struct InstanceRegistries {
    block_language: HashMap<i32, usize>,
    state_language: HashMap<i32, usize>,
}

type IncludeHook<'a> =
    Box<dyn FnMut(u64, PendingTransform, Option<Matrix4>) -> PendingTransform + 'a>;

struct Resolver<'a> {
    result: SceneResolution,
    accumulator: BlockTransform,
    accumulator_source: Option<u64>,
    /// Whether the accumulator currently in force arrived from an earlier
    /// resource. Cleared the moment a `BLKX` in this resource replaces it.
    accumulator_carried: bool,
    /// Whether a closure walk owns the accumulator this resource leaves standing.
    /// When it does, `finish` reports no discard: the walker decides that.
    continuing: bool,
    /// What to do at an `INCL`. Absent for a standalone resolve, which reads a
    /// resource on its own and so has nothing to descend into.
    on_include: Option<IncludeHook<'a>>,
    open_blocks: Vec<usize>,
    namespace_counter: i32,
    namespace_base: i32,
    registries: InstanceRegistries,
    state_region_open: Option<u64>,
    active_state_slot: Option<usize>,
    model_states_seen: usize,
    mixed_reported: bool,
}

impl<'a> Resolver<'a> {
    fn new(rotation_order: RotationOrder, incoming: PendingTransform, continuing: bool) -> Self {
        Self {
            result: SceneResolution {
                inherited_block: None,
                marker_transforms: Default::default(),
                rotation_order,
                blocks: Vec::new(),
                placements: Vec::new(),
                model_state_slots: Vec::new(),
                actor_markers: Vec::new(),
                namespaces: Vec::new(),
                languages: LanguagesObserved::default(),
                max_block_depth: 0,
                block_slots_used: 0,
                else_block_chunks: 0,
                pending_transform: incoming,
                issues: Vec::new(),
            },
            accumulator: incoming.transform,
            accumulator_source: incoming.chunk_offset,
            accumulator_carried: incoming.is_pending(),
            continuing,
            on_include: None,
            open_blocks: Vec::new(),
            namespace_counter: 0,
            namespace_base: 0,
            registries: InstanceRegistries::default(),
            state_region_open: None,
            active_state_slot: None,
            model_states_seen: 0,
            mixed_reported: false,
        }
    }

    fn unreadable(&mut self, chunk: SceneChunk<'_>, tag: &str, error: &SceneError) {
        self.result.issues.push(SceneIssue::RecordUnreadable {
            chunk_offset: chunk.offset,
            tag: tag.to_owned(),
            message: error.to_string(),
        });
    }

    fn note_mixture(&mut self, chunk_offset: u64) {
        let languages = self.result.languages;
        if languages.block_placement && languages.model_states && !self.mixed_reported {
            self.mixed_reported = true;
            self.result
                .issues
                .push(SceneIssue::MixedPlacementLanguages { chunk_offset });
        }
    }

    fn step(&mut self, chunk: SceneChunk<'_>) {
        let Some(tag) = chunk.tag() else {
            return;
        };
        match tag {
            BLOCK_TRANSFORM_TAG => self.step_block_transform(chunk),
            BLOCK_TAG => self.step_block(chunk),
            BLOCK_END_TAG => self.step_block_end(chunk),
            BLOCK_ELSE_TAG => self.step_block_else(chunk),
            PLACEMENT_TAG => self.step_placement(chunk),
            MODEL_STATE_TAG => self.step_model_state(chunk),
            MODEL_STATE_END_TAG => self.step_model_state_end(chunk),
            ACTOR_MODEL_LIST_TAG => self.step_actor_marker(chunk, tag, ActorMarkerKind::ModelList),
            ACTOR_FORM_TAG => self.step_actor_marker(chunk, tag, ActorMarkerKind::Form),
            ACTOR_EYE_TAG => self.step_actor_marker(chunk, tag, ActorMarkerKind::Eye),
            ACTOR_THING_TAG => self.step_actor_marker(chunk, tag, ActorMarkerKind::Thing),
            NAMESPACE_OPEN_TAG => self.step_namespace_open(chunk),
            NAMESPACE_RESET_TAG => self.step_namespace_reset(chunk),
            INCLUDE_TAG => self.step_include(chunk),
            "NAVP" => {
                self.result.marker_transforms.insert(
                    chunk.offset,
                    self.active_block().unwrap_or(Matrix4::IDENTITY),
                );
            }
            _ => {}
        }
    }

    /// Hands the standing accumulator to the include and adopts what comes back.
    ///
    /// The record itself is not read here — the caller already knows what this
    /// chunk names, because it resolved the reference to walk the closure at all,
    /// and reading the name twice invites the two readings to disagree.
    fn active_block(&self) -> Option<Matrix4> {
        self.open_blocks
            .last()
            .map(|&i| self.result.blocks[i].world_matrix)
            .or(self.result.inherited_block)
    }

    fn step_include(&mut self, chunk: SceneChunk<'_>) {
        let active_block = self.active_block();
        let Some(hook) = self.on_include.as_mut() else {
            return;
        };
        let standing = PendingTransform {
            transform: self.accumulator,
            chunk_offset: self.accumulator_source,
        };
        let returned = hook(chunk.offset, standing, active_block);
        if returned != standing {
            // The include changed it, so whatever stands now was loaded inside
            // that resource rather than in this one.
            self.accumulator_carried = returned.is_pending();
        }
        self.accumulator = returned.transform;
        self.accumulator_source = returned.chunk_offset;
    }

    fn step_block_transform(&mut self, chunk: SceneChunk<'_>) {
        match read_block_transform(chunk) {
            Ok(transform) => {
                if let Some(previous) = self.accumulator_source {
                    self.result
                        .issues
                        .push(SceneIssue::BlockTransformDiscarded {
                            chunk_offset: previous,
                            carried: self.accumulator_carried,
                        });
                }
                self.accumulator = transform;
                self.accumulator_source = Some(chunk.offset);
                self.accumulator_carried = false;
            }
            Err(error) => self.unreadable(chunk, BLOCK_TRANSFORM_TAG, &error),
        }
    }

    fn step_block(&mut self, chunk: SceneChunk<'_>) {
        let record = match read_block(chunk) {
            Ok(record) => record,
            Err(error) => {
                self.unreadable(chunk, BLOCK_TAG, &error);
                return;
            }
        };
        self.result.languages.block_placement = true;
        self.note_mixture(chunk.offset);

        for (axis, normalized) in [Axis::X, Axis::Y, Axis::Z]
            .into_iter()
            .zip(record.normalized_axes)
        {
            if normalized {
                self.result
                    .issues
                    .push(SceneIssue::NegativeExtentNormalized {
                        chunk_offset: chunk.offset,
                        axis,
                    });
            }
        }

        let slot = if self.result.block_slots_used < BLOCK_SLOT_COUNT {
            let slot = self.result.block_slots_used;
            self.result.block_slots_used += 1;
            Some(slot)
        } else {
            self.result
                .issues
                .push(SceneIssue::BlockSlotBudgetExhausted {
                    chunk_offset: chunk.offset,
                    budget: BLOCK_SLOT_COUNT,
                });
            None
        };

        let transform = self.accumulator;
        let transform_chunk_offset = self.accumulator_source;
        let transform_carried = self.accumulator_carried;
        // A BLKX applies to exactly one block: the accumulator returns to the
        // compiled default the moment a block captures it. `0x1005EA6E` does
        // this by copying the nine dwords at `0x1009FC28` back over
        // `0x1009FC00`, which is why a resource's second block takes the default
        // even when its first was placed by an include.
        self.accumulator = BlockTransform::COMPILED_DEFAULT;
        self.accumulator_source = None;
        self.accumulator_carried = false;

        let parent = self.open_blocks.last().copied();
        let depth = self.open_blocks.len() + 1;
        let local_matrix = block_local_matrix(&record, &transform, self.result.rotation_order);
        let world_matrix = match parent {
            Some(parent) => self.result.blocks[parent]
                .world_matrix
                .multiply(&local_matrix),
            None => self
                .result
                .inherited_block
                .map_or(local_matrix, |m| m.multiply(&local_matrix)),
        };
        if depth >= 2 {
            self.result
                .issues
                .push(SceneIssue::AncestorMatrixDoubleComposition {
                    chunk_offset: chunk.offset,
                    block: self.result.blocks.len(),
                    depth,
                });
        }

        let index = self.result.blocks.len();
        self.result.blocks.push(ResolvedBlock {
            index,
            slot,
            depth,
            parent,
            record,
            transform,
            transform_chunk_offset,
            transform_carried,
            local_matrix,
            world_matrix,
            placements: Vec::new(),
            closed: false,
        });
        self.result.max_block_depth = self.result.max_block_depth.max(depth);
        self.open_blocks.push(index);
    }

    fn step_block_end(&mut self, chunk: SceneChunk<'_>) {
        if let Err(error) = read_block_end(chunk) {
            self.unreadable(chunk, BLOCK_END_TAG, &error);
            return;
        }
        match self.open_blocks.pop() {
            Some(index) => self.result.blocks[index].closed = true,
            None => self
                .result
                .issues
                .push(SceneIssue::BlockEndWithoutOpenBlock {
                    chunk_offset: chunk.offset,
                }),
        }
    }

    fn step_block_else(&mut self, chunk: SceneChunk<'_>) {
        if let Err(error) = read_block_else(chunk) {
            self.unreadable(chunk, BLOCK_ELSE_TAG, &error);
            return;
        }
        self.result.else_block_chunks += 1;
        self.result.issues.push(SceneIssue::InertElseBlock {
            chunk_offset: chunk.offset,
        });
    }

    fn step_placement(&mut self, chunk: SceneChunk<'_>) {
        let record = match read_placement(chunk) {
            Ok(record) => record,
            Err(error) => {
                self.unreadable(chunk, PLACEMENT_TAG, &error);
                return;
            }
        };

        if record.name_form_requested() {
            self.result.issues.push(SceneIssue::NameFormRefused {
                chunk_offset: chunk.offset,
            });
        }
        let anchored = record.authored_attachment == BLOCK_ANCHORED_ATTACHMENT;
        if anchored != record.block_anchored_flag() {
            self.result
                .issues
                .push(SceneIssue::BlockAnchorFlagDisagreement {
                    chunk_offset: chunk.offset,
                    authored_attachment: record.authored_attachment,
                    flags: record.flags,
                });
        }
        let (node_kind, node_kind_clamped) = record.node_kind();
        if node_kind_clamped {
            self.result.issues.push(SceneIssue::NodeKindClamped {
                chunk_offset: chunk.offset,
                authored: record.authored_node_kind,
                effective: node_kind,
            });
        }

        let index = self.result.placements.len();
        let block = self.open_blocks.last().copied();
        let model_state_slot = self.active_state_slot;
        // Wrapping, as the original's 32-bit add does: the base saturates
        // after enough `MON\0` chunks and a plain add would then overflow.
        let instance_key = self
            .namespace_base
            .wrapping_add(i32::from(record.authored_instance_key));

        // The legacy lookup runs before the record registers its own key, so a
        // self-reference cannot resolve. That ordering is kept.
        let registry = if model_state_slot.is_some() {
            &mut self.registries.state_language
        } else {
            &mut self.registries.block_language
        };
        let attachment = match record.attachment() {
            Attachment::BlockAnchoredRoot => ResolvedAttachment::BlockAnchoredRoot,
            Attachment::Unparented => ResolvedAttachment::Unparented,
            Attachment::Instance { authored_key } => {
                let key = self.namespace_base.wrapping_add(i32::from(authored_key));
                match registry.get(&key) {
                    Some(placement) => ResolvedAttachment::Instance {
                        key,
                        placement: *placement,
                    },
                    None => ResolvedAttachment::Degraded { requested_key: key },
                }
            }
        };
        registry.entry(instance_key).or_insert(index);

        if let ResolvedAttachment::Degraded { requested_key } = attachment {
            self.result.issues.push(SceneIssue::AttachmentUnresolved {
                chunk_offset: chunk.offset,
                requested_key,
            });
        }

        // A named parent already carries the block matrix, so it composes with
        // the parent and nothing else. Every other block-scoped placement
        // composes with the block, an attachment of `-1` included: the
        // instantiation path makes the same block-matrix multiplication for
        // `-1` as it does for `-2`. A degraded attachment lands here too,
        // because it degrades to "no parent" rather than to "no block".
        let space = match attachment {
            ResolvedAttachment::Instance { placement, .. } => {
                PlacementSpace::ParentInstance { placement }
            }
            _ => match block {
                Some(block) => PlacementSpace::Block { block },
                None => PlacementSpace::Unattached,
            },
        };

        self.result.placements.push(ResolvedPlacement {
            index,
            record,
            block,
            model_state_slot,
            namespace_base: self.namespace_base,
            instance_key,
            attachment,
            space,
            node_kind,
            node_kind_clamped,
        });
        if let Some(block) = block {
            self.result.blocks[block].placements.push(index);
        }
        if let Some(slot) = model_state_slot {
            self.result.model_state_slots[slot].placements.push(index);
        }
    }

    fn step_model_state(&mut self, chunk: SceneChunk<'_>) {
        if let Err(error) = read_model_state(chunk) {
            self.unreadable(chunk, MODEL_STATE_TAG, &error);
            return;
        }
        self.result.languages.model_states = true;
        self.note_mixture(chunk.offset);
        if self.state_region_open.is_none() {
            self.state_region_open = Some(chunk.offset);
        }
        let slot_index = self.model_states_seen;
        self.model_states_seen += 1;
        if slot_index >= MODEL_STATE_SLOT_COUNT {
            self.result.issues.push(SceneIssue::ModelStateSlotOverflow {
                chunk_offset: chunk.offset,
                slot_index,
                budget: MODEL_STATE_SLOT_COUNT,
            });
            return;
        }
        let index = self.result.model_state_slots.len();
        self.result.model_state_slots.push(ModelStateSlot {
            index: slot_index,
            chunk_offset: chunk.offset,
            placements: Vec::new(),
        });
        self.active_state_slot = Some(index);
    }

    fn step_model_state_end(&mut self, chunk: SceneChunk<'_>) {
        if let Err(error) = read_model_state_end(chunk) {
            self.unreadable(chunk, MODEL_STATE_END_TAG, &error);
            return;
        }
        if self.state_region_open.take().is_none() {
            self.result
                .issues
                .push(SceneIssue::ModelStateEndWithoutOpenState {
                    chunk_offset: chunk.offset,
                });
        }
        self.active_state_slot = None;
    }

    fn step_actor_marker(&mut self, chunk: SceneChunk<'_>, tag: &str, kind: ActorMarkerKind) {
        let record = match kind {
            ActorMarkerKind::ModelList => read_actor_model_list(chunk),
            ActorMarkerKind::Form => read_actor_form(chunk),
            ActorMarkerKind::Eye => read_actor_eye(chunk),
            ActorMarkerKind::Thing => read_actor_thing(chunk),
        };
        match record {
            Ok(record) => {
                if !self.open_blocks.is_empty() {
                    self.result.issues.push(SceneIssue::ActorMarkerInsideBlock {
                        chunk_offset: chunk.offset,
                        tag: tag.to_owned(),
                    });
                }
                self.result.actor_markers.push(record);
            }
            Err(error) => self.unreadable(chunk, tag, &error),
        }
    }

    fn step_namespace_open(&mut self, chunk: SceneChunk<'_>) {
        self.namespace_counter = self.namespace_counter.saturating_add(NAMESPACE_STRIDE);
        self.namespace_base = self.namespace_counter;
        self.result.namespaces.push(NamespaceEvent::Opened {
            chunk_offset: chunk.offset,
            base: self.namespace_base,
        });
    }

    fn step_namespace_reset(&mut self, chunk: SceneChunk<'_>) {
        self.namespace_base = 0;
        self.result.namespaces.push(NamespaceEvent::Reset {
            chunk_offset: chunk.offset,
            base: self.namespace_base,
        });
    }

    fn finish(mut self) -> SceneResolution {
        self.result.pending_transform = PendingTransform {
            transform: self.accumulator,
            chunk_offset: self.accumulator_source,
        };
        // Standing alone, an unconsumed accumulator is discarded and that is
        // worth reporting. Inside a closure walk it is not: it places the
        // resource the next `INCL` opens, and only the walker can tell whether
        // there is a next one.
        if !self.continuing
            && let Some(chunk_offset) = self.accumulator_source
        {
            self.result
                .issues
                .push(SceneIssue::BlockTransformDiscarded {
                    chunk_offset,
                    carried: self.accumulator_carried,
                });
        }
        let open = std::mem::take(&mut self.open_blocks);
        for index in open.into_iter().rev() {
            let chunk_offset = self.result.blocks[index].record.chunk_offset;
            self.result.issues.push(SceneIssue::BlockNotClosed {
                chunk_offset,
                block: index,
            });
        }
        if let Some(chunk_offset) = self.state_region_open {
            self.result
                .issues
                .push(SceneIssue::ModelStateNotClosed { chunk_offset });
        }
        self.result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(tag: &str, len: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        bytes[..4].copy_from_slice(tag.as_bytes());
        bytes[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        bytes
    }

    fn effect_binding(key: i16, registry: i16, index: i16) -> Vec<u8> {
        let mut bytes = header(EFFECT_BINDING_TAG, EFFECT_BINDING_CHUNK_LEN);
        bytes[0x08..0x0a].copy_from_slice(&key.to_le_bytes());
        bytes[0x0a..0x0c].copy_from_slice(&registry.to_le_bytes());
        bytes[0x0c..0x0e].copy_from_slice(&index.to_le_bytes());
        bytes
    }

    fn block(corner: [i32; 3], extent: [i32; 3]) -> Vec<u8> {
        let mut bytes = header(BLOCK_TAG, BLOCK_CHUNK_LEN);
        for (index, value) in corner.iter().chain(extent.iter()).enumerate() {
            let at = 0x08 + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    fn block_transform(scale: [i32; 3], rotation: [i32; 3], translation: [i32; 3]) -> Vec<u8> {
        let mut bytes = header(BLOCK_TRANSFORM_TAG, BLOCK_TRANSFORM_CHUNK_LEN);
        for (index, value) in scale
            .iter()
            .chain(rotation.iter())
            .chain(translation.iter())
            .enumerate()
        {
            let at = 0x08 + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    struct Placement {
        key: i16,
        attachment: i16,
        node_kind: i16,
        scale: [i32; 3],
        rotation: [i32; 3],
        translation: [i32; 3],
        build_parameter: i16,
        flags: u32,
        geometry_id: i16,
    }

    impl Default for Placement {
        fn default() -> Self {
            Self {
                key: 0,
                attachment: UNPARENTED_ATTACHMENT,
                node_kind: 0,
                scale: [1, 1, 1],
                rotation: [0, 0, 0],
                translation: [0, 0, 0],
                build_parameter: 0,
                flags: 0,
                geometry_id: 0,
            }
        }
    }

    impl Placement {
        fn bytes(&self) -> Vec<u8> {
            let mut bytes = header(PLACEMENT_TAG, PLACEMENT_CHUNK_LEN);
            bytes[0x08..0x0a].copy_from_slice(&self.key.to_le_bytes());
            bytes[0x0a..0x0c].copy_from_slice(&self.attachment.to_le_bytes());
            bytes[0x0c..0x0e].copy_from_slice(&self.node_kind.to_le_bytes());
            for (index, value) in self
                .scale
                .iter()
                .chain(self.rotation.iter())
                .chain(self.translation.iter())
                .enumerate()
            {
                let at = 0x0e + index * 4;
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            bytes[0x32..0x34].copy_from_slice(&self.build_parameter.to_le_bytes());
            bytes[0x34..0x38].copy_from_slice(&self.flags.to_le_bytes());
            bytes[0x38..0x3a].copy_from_slice(&self.geometry_id.to_le_bytes());
            bytes
        }
    }

    fn anchored() -> Placement {
        Placement {
            attachment: BLOCK_ANCHORED_ATTACHMENT,
            flags: BLOCK_ANCHORED_FLAG,
            ..Placement::default()
        }
    }

    fn walk(sequence: &[Vec<u8>]) -> SceneResolution {
        let mut offset = 12u64;
        let mut chunks = Vec::new();
        for bytes in sequence {
            chunks.push(SceneChunk::new(offset, bytes.as_slice()));
            offset += bytes.len() as u64;
        }
        resolve(&chunks, RotationOrder::Xyz)
    }

    /// [`walk`], but continuing a closure from an accumulator already standing.
    fn walk_continuing(sequence: &[Vec<u8>], incoming: PendingTransform) -> SceneResolution {
        let mut offset = 12u64;
        let mut chunks = Vec::new();
        for bytes in sequence {
            chunks.push(SceneChunk::new(offset, bytes.as_slice()));
            offset += bytes.len() as u64;
        }
        resolve_continuing(&chunks, RotationOrder::Xyz, incoming)
    }

    fn close(x: f64, y: f64) -> bool {
        (x - y).abs() < 1e-9
    }

    #[test]
    fn reads_a_block_transform_and_applies_it_to_the_next_block_only() {
        // A block one unit on a side centred on the origin, displaced by 100 on
        // x, then a second block that must take the compiled default.
        let sequence = vec![
            block_transform([1, 1, 1], [0, 0, 0], [100, 0, 0]),
            block([-1, -1, -1], [2, 2, 2]),
            anchored().bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            block([-1, -1, -1], [2, 2, 2]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.blocks.len(), 2);
        assert_eq!(scene.issues, Vec::new());

        let first = &scene.blocks[0];
        assert_eq!(first.transform.translation, [100, 0, 0]);
        assert!(first.transform_chunk_offset.is_some());
        assert_eq!(first.depth, 1);
        assert_eq!(first.slot, Some(0));
        assert_eq!(first.placements, vec![0]);
        let moved = first.world_matrix.transform_point([0.0, 0.0, 0.0]);
        assert!(close(moved[0], 100.0), "{moved:?}");
        assert!(close(moved[1], 0.0));
        assert!(close(moved[2], 0.0));

        let second = &scene.blocks[1];
        assert_eq!(second.transform, BlockTransform::COMPILED_DEFAULT);
        assert_eq!(second.transform_chunk_offset, None);
        assert_eq!(second.world_matrix, Matrix4::IDENTITY);
        assert_eq!(scene.block_slots_used, 2);
        assert_eq!(scene.max_block_depth, 1);
    }

    /// The pivot is the box centre, so a rotated block that is not centred on
    /// the origin stays where it is authored.
    #[test]
    fn rotates_a_block_about_its_own_centre() {
        // A quarter turn about y, expressed as 16.16 degrees.
        let quarter_turn = 90 << 16;
        assert_eq!(quarter_turn, 5_898_240);
        let sequence = vec![
            block_transform([1, 1, 1], [0, quarter_turn, 0], [0, 0, 0]),
            block([10, 0, 10], [20, 0, 20]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        let resolved = &scene.blocks[0];
        assert_eq!(resolved.transform.rotation_degrees(), [0.0, 90.0, 0.0]);
        assert_eq!(resolved.record.centre(), [20.0, 0.0, 20.0]);

        let centre = resolved.world_matrix.transform_point([20.0, 0.0, 20.0]);
        assert_eq!(centre, [20.0, 0.0, 20.0]);
        // A quarter turn about y sends +x to -z exactly, with no residue from a
        // radian conversion.
        let corner = resolved.world_matrix.transform_point([30.0, 0.0, 20.0]);
        assert_eq!(corner, [20.0, 0.0, 10.0]);
    }

    #[test]
    fn converts_a_quarter_turn_to_exactly_ninety_degrees() {
        assert_eq!(fixed_16_16_to_degrees(5_898_240), 90.0);
        assert_eq!(fixed_16_16_to_degrees(-5_898_240), -90.0);
        assert_eq!(fixed_16_16_to_degrees(65_536), 1.0);
        assert_eq!(fixed_16_16_to_degrees(0), 0.0);
        let matrix = Matrix4::rotation([0.0, 90.0, 0.0], RotationOrder::Xyz);
        assert_eq!(matrix.transform_point([1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]);
        let full = Matrix4::rotation([0.0, 360.0, 0.0], RotationOrder::Xyz);
        assert_eq!(full, Matrix4::IDENTITY);
    }

    /// No shipped block has a negative extent, so this exercises a branch the
    /// archive never reaches.
    #[test]
    fn normalizes_a_negative_extent_and_reports_the_axis() {
        let sequence = vec![
            block([100, 0, 50], [-40, 10, -20]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        let record = scene.blocks[0].record;
        assert_eq!(record.authored_corner, [100, 0, 50]);
        assert_eq!(record.authored_extent, [-40, 10, -20]);
        assert_eq!(record.min, [60, 0, 30]);
        assert_eq!(record.max, [100, 10, 50]);
        assert_eq!(record.normalized_axes, [true, false, true]);
        assert_eq!(record.centre(), [80.0, 5.0, 40.0]);
        assert_eq!(
            scene.issues,
            vec![
                SceneIssue::NegativeExtentNormalized {
                    chunk_offset: 12,
                    axis: Axis::X
                },
                SceneIssue::NegativeExtentNormalized {
                    chunk_offset: 12,
                    axis: Axis::Z
                },
            ]
        );
    }

    #[test]
    fn reports_ancestor_double_composition_instead_of_reproducing_it() {
        let sequence = vec![
            block_transform([1, 1, 1], [0, 0, 0], [10, 0, 0]),
            block([0, 0, 0], [0, 0, 0]),
            block_transform([1, 1, 1], [0, 0, 0], [3, 0, 0]),
            block([0, 0, 0], [0, 0, 0]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.blocks.len(), 2);
        assert_eq!(scene.max_block_depth, 2);
        assert_eq!(scene.blocks[1].parent, Some(0));
        assert_eq!(scene.blocks[1].depth, 2);

        // Composed once with the immediate parent: 10 + 3, not 10 + 10 + 3.
        let point = scene.blocks[1].world_matrix.transform_point([0.0; 3]);
        assert!(close(point[0], 13.0), "{point:?}");
        assert_eq!(
            scene.issues,
            vec![SceneIssue::AncestorMatrixDoubleComposition {
                chunk_offset: 12 + BLOCK_TRANSFORM_CHUNK_LEN as u64 * 2 + BLOCK_CHUNK_LEN as u64,
                block: 1,
                depth: 2,
            }]
        );
        assert!(scene.blocks.iter().all(|block| block.closed));
    }

    #[test]
    fn reports_an_end_block_with_no_open_block_and_keeps_depth_at_zero() {
        let sequence = vec![
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            block([0, 0, 0], [1, 1, 1]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.max_block_depth, 1);
        assert_eq!(scene.blocks[0].depth, 1);
        assert!(scene.blocks[0].closed);
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::BlockEndWithoutOpenBlock { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn refuses_a_sixth_model_state_slot() {
        let mut sequence = vec![header(ACTOR_THING_TAG, ACTOR_MARKER_CHUNK_LEN)];
        for _ in 0..6 {
            sequence.push(header(MODEL_STATE_TAG, MODEL_STATE_CHUNK_LEN));
            sequence.push(Placement::default().bytes());
        }
        sequence.push(header(MODEL_STATE_END_TAG, MODEL_STATE_END_CHUNK_LEN));
        let scene = walk(&sequence);

        assert_eq!(scene.model_state_slots.len(), MODEL_STATE_SLOT_COUNT);
        assert!(scene.languages.model_states);
        assert!(!scene.languages.block_placement);
        assert_eq!(scene.actor_markers.len(), 1);
        assert_eq!(scene.actor_markers[0].kind, ActorMarkerKind::Thing);
        let overflow: Vec<&SceneIssue> = scene
            .issues
            .iter()
            .filter(|issue| matches!(issue, SceneIssue::ModelStateSlotOverflow { .. }))
            .collect();
        assert_eq!(overflow.len(), 1);
        assert!(matches!(
            overflow[0],
            SceneIssue::ModelStateSlotOverflow {
                slot_index: 5,
                budget: 5,
                ..
            }
        ));
        // The sixth placement stays with the fifth slot rather than writing a
        // slot the record does not have.
        assert_eq!(scene.placements[5].model_state_slot, Some(4));
        assert_eq!(scene.model_state_slots[4].placements, vec![4, 5]);
    }

    #[test]
    fn clamps_only_node_kinds_outside_the_accepted_range() {
        let kinds = [-1i16, 8, 0, 7];
        let sequence: Vec<Vec<u8>> = kinds
            .iter()
            .map(|kind| {
                Placement {
                    node_kind: *kind,
                    ..Placement::default()
                }
                .bytes()
            })
            .collect();
        let scene = walk(&sequence);
        let effective: Vec<i16> = scene
            .placements
            .iter()
            .map(|placement| placement.node_kind)
            .collect();
        assert_eq!(effective, vec![4, 4, 0, 7]);
        let clamped: Vec<bool> = scene
            .placements
            .iter()
            .map(|placement| placement.node_kind_clamped)
            .collect();
        assert_eq!(clamped, vec![true, true, false, false]);
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::NodeKindClamped { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn refuses_the_name_form_instead_of_reading_past_the_chunk() {
        let bytes = Placement {
            geometry_id: -1,
            ..Placement::default()
        }
        .bytes();
        assert_eq!(bytes.len(), PLACEMENT_CHUNK_LEN);
        let chunk = SceneChunk::new(12, &bytes);
        let record = read_placement(chunk).expect("fixed 60-byte record");
        assert!(record.name_form_requested());
        assert_eq!(
            placement_name_form(chunk),
            Err(SceneError::NameFormOutOfChunk {
                offset: 12,
                required: 70,
                available: 60,
            })
        );

        let scene = walk(&[bytes]);
        assert_eq!(
            scene.issues,
            vec![SceneIssue::NameFormRefused { chunk_offset: 12 }]
        );
    }

    #[test]
    fn opens_a_fresh_namespace_for_every_mon_even_after_a_moff() {
        let sequence = vec![
            header(NAMESPACE_OPEN_TAG, 8),
            Placement::default().bytes(),
            header(NAMESPACE_RESET_TAG, 8),
            header(NAMESPACE_OPEN_TAG, 8),
            Placement::default().bytes(),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.placements.len(), 2);
        assert_eq!(scene.placements[0].record.authored_instance_key, 0);
        assert_eq!(scene.placements[1].record.authored_instance_key, 0);
        assert_eq!(scene.placements[0].instance_key, 0x1_0000);
        assert_eq!(scene.placements[1].instance_key, 0x2_0000);
        assert_ne!(
            scene.placements[0].instance_key,
            scene.placements[1].instance_key
        );
        assert_eq!(
            scene.namespaces,
            vec![
                NamespaceEvent::Opened {
                    chunk_offset: 12,
                    base: 0x1_0000
                },
                NamespaceEvent::Reset {
                    chunk_offset: 12 + 8 + PLACEMENT_CHUNK_LEN as u64,
                    base: 0
                },
                NamespaceEvent::Opened {
                    chunk_offset: 12 + 16 + PLACEMENT_CHUNK_LEN as u64,
                    base: 0x2_0000
                },
            ]
        );
    }

    /// A geometry identifier is not rebased, so two placements in different
    /// namespaces still name the same geometry.
    #[test]
    fn leaves_the_geometry_identifier_out_of_the_rebase() {
        let sequence = vec![
            header(NAMESPACE_OPEN_TAG, 8),
            Placement {
                key: 7,
                geometry_id: 42,
                ..Placement::default()
            }
            .bytes(),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.placements[0].instance_key, 0x1_0000 + 7);
        assert_eq!(scene.placements[0].record.geometry_id, 42);
    }

    #[test]
    fn resolves_an_attachment_only_against_keys_registered_before_it() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            anchored().bytes(),
            Placement {
                key: 1,
                attachment: 0,
                ..Placement::default()
            }
            .bytes(),
            // Names itself: the lookup runs before registration, so it fails.
            Placement {
                key: 2,
                attachment: 2,
                ..Placement::default()
            }
            .bytes(),
            // Names a key that only appears later.
            Placement {
                key: 3,
                attachment: 9,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(
            scene.placements[0].attachment,
            ResolvedAttachment::BlockAnchoredRoot
        );
        assert_eq!(
            scene.placements[1].attachment,
            ResolvedAttachment::Instance {
                key: 0,
                placement: 0
            }
        );
        assert_eq!(
            scene.placements[2].attachment,
            ResolvedAttachment::Degraded { requested_key: 2 }
        );
        assert_eq!(
            scene.placements[3].attachment,
            ResolvedAttachment::Degraded { requested_key: 9 }
        );
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::AttachmentUnresolved { .. }))
                .count(),
            2
        );
    }

    /// The settled result: inside a block scope, an attachment of `-1` is
    /// block space, exactly as `-2` is. The instantiation path makes the same
    /// block-matrix multiplication for both.
    ///
    /// This is the case that used to be a caller's choice, so it is pinned
    /// rather than merely exercised. 35 of the candidate scene's 53 placements
    /// take this path.
    #[test]
    fn a_block_scoped_placement_with_no_parent_is_in_block_space() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            anchored().bytes(),
            Placement {
                key: 1,
                attachment: UNPARENTED_ATTACHMENT,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);

        assert_eq!(
            scene.placements[0].space,
            PlacementSpace::Block { block: 0 }
        );
        assert_eq!(
            scene.placements[1].space,
            PlacementSpace::Block { block: 0 }
        );
        assert_eq!(scene.placements[0].space, scene.placements[1].space);

        // The authored field is still reported for what it says. Settling the
        // space must not fold `-1` into `-2`.
        assert_eq!(
            scene.placements[0].attachment,
            ResolvedAttachment::BlockAnchoredRoot
        );
        assert_eq!(
            scene.placements[1].attachment,
            ResolvedAttachment::Unparented
        );
    }

    /// The exception, and the reason the rule is not simply "block-scoped
    /// placements take the block matrix": a named parent already carries it.
    #[test]
    fn a_placement_naming_a_parent_composes_with_the_parent_not_the_block() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            anchored().bytes(),
            Placement {
                key: 1,
                attachment: 0,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(
            scene.placements[0].space,
            PlacementSpace::Block { block: 0 }
        );
        assert_eq!(
            scene.placements[1].space,
            PlacementSpace::ParentInstance { placement: 0 }
        );
    }

    /// An attachment that fails its lookup degrades to "no parent", not to "no
    /// block", so it keeps the block matrix.
    #[test]
    fn a_degraded_attachment_inside_a_block_stays_in_block_space() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            Placement {
                key: 5,
                attachment: 5,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(
            scene.placements[0].attachment,
            ResolvedAttachment::Degraded { requested_key: 5 }
        );
        assert_eq!(
            scene.placements[0].space,
            PlacementSpace::Block { block: 0 }
        );
    }

    /// Outside every block scope there is no block matrix to compose with, and
    /// the rule must not invent one.
    #[test]
    fn a_placement_outside_every_block_scope_is_unattached() {
        let sequence = vec![
            Placement {
                key: 1,
                attachment: UNPARENTED_ATTACHMENT,
                ..Placement::default()
            }
            .bytes(),
            Placement {
                key: 2,
                attachment: 1,
                ..Placement::default()
            }
            .bytes(),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.placements[0].block, None);
        assert_eq!(scene.placements[0].space, PlacementSpace::Unattached);
        assert_eq!(
            scene.placements[1].space,
            PlacementSpace::ParentInstance { placement: 0 }
        );
    }

    /// The block a placement composes with is the one open when its record was
    /// read, and it stays that block after a later block opens. The runtime
    /// stores the index on the instance rather than reading whichever block is
    /// current when the deferred placement is instantiated.
    #[test]
    fn a_placement_keeps_the_block_that_was_open_when_it_was_read() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            Placement {
                key: 1,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            block([10, 0, 0], [1, 1, 1]),
            Placement {
                key: 2,
                ..Placement::default()
            }
            .bytes(),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.blocks.len(), 2);
        assert_eq!(
            scene.placements[0].space,
            PlacementSpace::Block { block: 0 }
        );
        assert_eq!(
            scene.placements[1].space,
            PlacementSpace::Block { block: 1 }
        );
    }

    /// The 17,811 identity triples hide an axis transposition. This one does
    /// not.
    #[test]
    fn exposes_the_build_scale_as_three_distinct_axes_in_order() {
        let bytes = Placement {
            scale: [2, 1, 3],
            rotation: [11, 22, 33],
            translation: [44, 55, 66],
            ..Placement::default()
        }
        .bytes();
        let record = read_placement(SceneChunk::new(12, &bytes)).expect("fixed record");
        assert_eq!(record.build_scale, [2, 1, 3]);
        assert_eq!(record.rotation, [11, 22, 33]);
        assert_eq!(record.translation, [44, 55, 66]);
        // The reader neither converts the scale nor compares it against one.
        assert_eq!(record.build_scale[0], 2);
        assert_eq!(record.build_scale[1], 1);
        assert_eq!(record.build_scale[2], 3);
    }

    #[test]
    fn masks_the_build_parameter_and_keeps_the_authored_word() {
        let bytes = Placement {
            build_parameter: 0x3ff,
            flags: 0x0001_0070,
            ..Placement::default()
        }
        .bytes();
        let record = read_placement(SceneChunk::new(12, &bytes)).expect("fixed record");
        assert_eq!(record.authored_build_parameter, 0x3ff);
        assert_eq!(record.build_parameter, 0x1ff);
        assert_eq!(record.flags, 0x0001_0070);
        assert_eq!(record.flags_low16(), 0x0070);
        assert!(!record.block_anchored_flag());
    }

    #[test]
    fn reports_a_block_anchor_flag_that_disagrees_with_the_attachment() {
        let sequence = vec![
            Placement {
                attachment: BLOCK_ANCHORED_ATTACHMENT,
                flags: 0,
                ..Placement::default()
            }
            .bytes(),
            Placement {
                attachment: UNPARENTED_ATTACHMENT,
                flags: BLOCK_ANCHORED_FLAG,
                ..Placement::default()
            }
            .bytes(),
            anchored().bytes(),
        ];
        let scene = walk(&sequence);
        let disagreements: Vec<&SceneIssue> = scene
            .issues
            .iter()
            .filter(|issue| matches!(issue, SceneIssue::BlockAnchorFlagDisagreement { .. }))
            .collect();
        assert_eq!(disagreements.len(), 2);
    }

    #[test]
    fn reports_an_else_block_as_inert() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            header(BLOCK_ELSE_TAG, BLOCK_ELSE_CHUNK_LEN),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.else_block_chunks, 1);
        assert_eq!(scene.blocks.len(), 1);
        assert!(scene.blocks[0].closed);
        assert_eq!(
            scene.issues,
            vec![SceneIssue::InertElseBlock {
                chunk_offset: 12 + BLOCK_CHUNK_LEN as u64
            }]
        );
    }

    #[test]
    fn reports_a_sequence_that_mixes_the_two_languages() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            header(MODEL_STATE_TAG, MODEL_STATE_CHUNK_LEN),
            header(MODEL_STATE_END_TAG, MODEL_STATE_END_CHUNK_LEN),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(
            scene.languages,
            LanguagesObserved {
                block_placement: true,
                model_states: true
            }
        );
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::MixedPlacementLanguages { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn reports_an_actor_marker_inside_a_block_scope() {
        let sequence = vec![
            header(ACTOR_MODEL_LIST_TAG, ACTOR_MARKER_CHUNK_LEN),
            block([0, 0, 0], [1, 1, 1]),
            header(ACTOR_FORM_TAG, ACTOR_MARKER_CHUNK_LEN),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.actor_markers.len(), 2);
        assert_eq!(scene.actor_markers[0].kind, ActorMarkerKind::ModelList);
        assert_eq!(scene.actor_markers[1].kind, ActorMarkerKind::Form);
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::ActorMarkerInsideBlock { .. }))
                .count(),
            1
        );
    }

    /// An `EYEO` is read as a marker like its neighbours, and its key is the
    /// low half of the word; a `POFO`'s key is not an eye key and vice versa.
    #[test]
    fn an_eyeo_carries_the_aim_nodes_instance_key() {
        let mut eye = header(ACTOR_EYE_TAG, ACTOR_MARKER_CHUNK_LEN);
        eye[8..12].copy_from_slice(&0x0007_0013u32.to_le_bytes());
        let mut form = header(ACTOR_FORM_TAG, ACTOR_MARKER_CHUNK_LEN);
        form[8..12].copy_from_slice(&0x0004_0019u32.to_le_bytes());
        let scene = walk(&[form, eye]);
        assert_eq!(scene.actor_markers.len(), 2);
        let (form, eye) = (scene.actor_markers[0], scene.actor_markers[1]);
        assert_eq!(eye.kind, ActorMarkerKind::Eye);
        assert_eq!(eye.eye_instance_key(), Some(19));
        assert_eq!(eye.fire_origin_instance_key(), None);
        assert_eq!(eye.fire_origin_location(), None);
        assert_eq!(form.eye_instance_key(), None);
        assert_eq!(form.fire_origin_instance_key(), Some(25));
    }

    #[test]
    fn spends_the_block_table_budget_without_freeing_slots() {
        let mut sequence = Vec::new();
        for _ in 0..BLOCK_SLOT_COUNT + 1 {
            sequence.push(block([0, 0, 0], [1, 1, 1]));
            sequence.push(header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN));
        }
        let scene = walk(&sequence);
        assert_eq!(scene.blocks.len(), BLOCK_SLOT_COUNT + 1);
        assert_eq!(scene.block_slots_used, BLOCK_SLOT_COUNT);
        assert_eq!(scene.max_block_depth, 1);
        assert_eq!(scene.blocks[BLOCK_SLOT_COUNT].slot, None);
        assert_eq!(
            scene
                .issues
                .iter()
                .filter(|issue| matches!(issue, SceneIssue::BlockSlotBudgetExhausted { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn reports_an_unclosed_block_and_an_unconsumed_accumulator() {
        let sequence = vec![
            block([0, 0, 0], [1, 1, 1]),
            block_transform([1, 1, 1], [0, 0, 0], [1, 2, 3]),
        ];
        let scene = walk(&sequence);
        assert_eq!(
            scene.issues,
            vec![
                SceneIssue::BlockTransformDiscarded {
                    chunk_offset: 12 + BLOCK_CHUNK_LEN as u64,
                    carried: false
                },
                SceneIssue::BlockNotClosed {
                    chunk_offset: 12,
                    block: 0
                },
            ]
        );
    }

    #[test]
    fn a_sequence_hands_on_the_accumulator_no_block_consumed() {
        // What `rec1wld1` is: six `BLKX` chunks, no block of its own, and each
        // accumulator belongs to the `INCL` that follows it.
        let sequence = vec![block_transform(
            [1, 1, 1],
            [0, 0, 0],
            [-125_076, 0, -48_300],
        )];
        let scene = walk_continuing(&sequence, PendingTransform::NONE);
        assert_eq!(
            scene.pending_transform.transform.translation,
            [-125_076, 0, -48_300]
        );
        assert_eq!(scene.pending_transform.chunk_offset, Some(12));
        // Continuing, an unconsumed accumulator is an output rather than a loss.
        assert!(scene.issues.is_empty());
        // Standing alone, the same sequence reports it discarded.
        assert_eq!(
            walk(&sequence).issues,
            vec![SceneIssue::BlockTransformDiscarded {
                chunk_offset: 12,
                carried: false
            }]
        );
    }

    #[test]
    fn a_carried_accumulator_places_the_first_block_and_no_other() {
        // What every one of the 66 placed resources is: one `BLK\0` wrapping
        // everything. The second block here is the case the archive does not
        // ship, and it takes the compiled default as `0x1005EA6E` restores it.
        let incoming = PendingTransform {
            transform: BlockTransform {
                build_scale: [1, 1, 1],
                rotation: [0, 45 * 65_536, 0],
                translation: [-125_076, 0, -48_300],
            },
            chunk_offset: Some(72),
        };
        let sequence = vec![
            block([-11_779, -308, -11_574], [23_906, 9_463, 24_012]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
            block([0, 0, 0], [1, 1, 1]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk_continuing(&sequence, incoming);
        assert_eq!(scene.blocks.len(), 2);

        let placed = &scene.blocks[0];
        assert_eq!(placed.transform, incoming.transform);
        assert_eq!(placed.transform_chunk_offset, Some(72));
        assert!(
            placed.transform_carried,
            "the offset names a chunk in the resource that included this one"
        );

        let unplaced = &scene.blocks[1];
        assert_eq!(unplaced.transform, BlockTransform::COMPILED_DEFAULT);
        assert_eq!(unplaced.transform_chunk_offset, None);
        assert!(!unplaced.transform_carried);

        assert_eq!(scene.pending_transform, PendingTransform::NONE);
        assert!(scene.issues.is_empty());
    }

    #[test]
    fn a_carried_accumulator_moves_the_block_by_its_translation() {
        let translation = [-125_076, 7, -48_300];
        let sequence = vec![
            block([-100, -100, -100], [200, 200, 200]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk_continuing(
            &sequence,
            PendingTransform {
                transform: BlockTransform {
                    build_scale: [1, 1, 1],
                    rotation: [0, 0, 0],
                    translation,
                },
                chunk_offset: Some(72),
            },
        );
        let origin = scene.blocks[0]
            .world_matrix
            .transform_point([0.0, 0.0, 0.0]);
        for (axis, expected) in translation.iter().enumerate() {
            assert!(
                close(origin[axis], f64::from(*expected)),
                "axis {axis}: {} is not {expected}",
                origin[axis]
            );
        }
    }

    #[test]
    fn a_blkx_of_its_own_replaces_a_carried_accumulator_and_says_so() {
        // Not a shipped case — no resource an `INCL` places carries a `BLKX` —
        // but the report has to name which resource the lost offset is in.
        let sequence = vec![
            block_transform([1, 1, 1], [0, 0, 0], [5, 5, 5]),
            block([0, 0, 0], [1, 1, 1]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk_continuing(
            &sequence,
            PendingTransform {
                transform: BlockTransform {
                    build_scale: [1, 1, 1],
                    rotation: [0, 0, 0],
                    translation: [-125_076, 0, -48_300],
                },
                chunk_offset: Some(72),
            },
        );
        assert_eq!(
            scene.issues,
            vec![SceneIssue::BlockTransformDiscarded {
                chunk_offset: 72,
                carried: true
            }]
        );
        assert_eq!(scene.blocks[0].transform.translation, [5, 5, 5]);
        assert!(!scene.blocks[0].transform_carried);
    }

    /// **A fixed record of the wrong length, size or tag is refused with its
    /// own error** (the tests' audit, 2026-12-08: 3 tests of one shape folded
    /// into a row each). A row is the test it replaces, the error the reader
    /// gave (`None` when it gave none) and the error it must give.
    #[test]
    fn rejects_what_it_should() {
        let rows: [(&str, Option<SceneError>, SceneError); 3] = [
            (
                "rejects_a_record_whose_length_is_not_the_fixed_one",
                {
                    let mut bytes = header(BLOCK_TAG, BLOCK_CHUNK_LEN);
                    bytes.push(0);
                    read_block(SceneChunk::new(12, &bytes)).err()
                },
                SceneError::FixedSizeMismatch {
                    offset: 12,
                    tag: BLOCK_TAG,
                    expected: BLOCK_CHUNK_LEN,
                    actual: BLOCK_CHUNK_LEN + 1,
                },
            ),
            (
                "rejects_a_record_whose_declared_size_disagrees_with_its_bytes",
                {
                    let mut bytes = header(PLACEMENT_TAG, PLACEMENT_CHUNK_LEN);
                    bytes[4..8].copy_from_slice(&64u32.to_le_bytes());
                    read_placement(SceneChunk::new(12, &bytes)).err()
                },
                SceneError::DeclaredSizeMismatch {
                    offset: 12,
                    tag: PLACEMENT_TAG,
                    declared: 64,
                    actual: 60,
                },
            ),
            (
                "rejects_a_record_read_under_the_wrong_tag",
                {
                    let bytes = header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN);
                    read_model_state(SceneChunk::new(12, &bytes)).err()
                },
                SceneError::TagMismatch {
                    offset: 12,
                    expected: MODEL_STATE_TAG,
                    actual: BLOCK_END_TAG.to_owned(),
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    #[test]
    fn reports_a_malformed_record_without_stopping_the_walk() {
        let mut broken = header(BLOCK_TAG, BLOCK_CHUNK_LEN);
        broken.truncate(20);
        let sequence = vec![
            broken,
            block([0, 0, 0], [1, 1, 1]),
            header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN),
        ];
        let scene = walk(&sequence);
        assert_eq!(scene.blocks.len(), 1);
        assert!(matches!(
            scene.issues.first(),
            Some(SceneIssue::RecordUnreadable { .. })
        ));
    }

    #[test]
    fn keeps_every_rotation_order_available_and_distinct() {
        let degrees = [30.0, 45.0, 60.0];
        let orders = [
            RotationOrder::Xyz,
            RotationOrder::Xzy,
            RotationOrder::Yxz,
            RotationOrder::Yzx,
            RotationOrder::Zxy,
            RotationOrder::Zyx,
        ];
        let matrices: Vec<Matrix4> = orders
            .iter()
            .map(|order| Matrix4::rotation(degrees, *order))
            .collect();
        for (index, matrix) in matrices.iter().enumerate() {
            for other in matrices.iter().skip(index + 1) {
                assert_ne!(matrix, other);
            }
        }
        assert_eq!(
            RotationOrder::Zyx.application_order(),
            [Axis::Z, Axis::Y, Axis::X]
        );
    }

    #[test]
    fn collects_scene_chunks_from_a_parsed_resource() {
        let mut resource = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        resource.extend_from_slice(&block([0, 0, 0], [4, 4, 4]));
        resource.extend_from_slice(&header(BLOCK_END_TAG, BLOCK_END_CHUNK_LEN));
        let declared = resource.len() as u32;
        resource[4..8].copy_from_slice(&declared.to_le_bytes());
        resource[8..12].copy_from_slice(&(BLOCK_CHUNK_LEN as u32).to_le_bytes());

        let file = crate::bwd::parse(&resource).expect("synthetic resource");
        let chunks = scene_chunks(&resource, &file).expect("chunk bytes");
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].tag(), Some(BLOCK_TAG));
        let scene = resolve(&chunks, RotationOrder::Xyz);
        assert_eq!(scene.blocks.len(), 1);
        assert_eq!(scene.blocks[0].record.max, [4, 4, 4]);
        assert!(scene.issues.is_empty());
    }

    /// **A `POFO`'s payload word is two `i16`, not one quantity.** The low half
    /// names the scene node and the high half says which body location it serves,
    /// and the loader reads exactly those two.
    #[test]
    fn a_fire_origin_marker_splits_into_a_key_and_a_location() {
        let mut bytes = b"POFO".to_vec();
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(&19i16.to_le_bytes());
        bytes.extend_from_slice(&4i16.to_le_bytes());
        let record = read_actor_form(SceneChunk::new(0, &bytes)).expect("a valid POFO");
        assert_eq!(record.fire_origin_instance_key(), Some(19));
        assert_eq!(record.fire_origin_location(), Some(4));
        // The word is still there whole, for a reader that wants the bytes.
        assert_eq!(record.payload_word, 19 | (4 << 16));
    }

    /// A location outside the runtime array's eight entries has no home, so it is
    /// refused rather than wrapped or clamped. **Clamping would put a shot in the
    /// head**, which is location zero and a real answer.
    #[test]
    fn a_location_past_the_eight_is_refused() {
        let marker = |location: i16| {
            let mut bytes = b"POFO".to_vec();
            bytes.extend_from_slice(&12u32.to_le_bytes());
            bytes.extend_from_slice(&1i16.to_le_bytes());
            bytes.extend_from_slice(&location.to_le_bytes());
            read_actor_form(SceneChunk::new(0, &bytes))
                .expect("a valid POFO")
                .fire_origin_location()
        };
        assert_eq!(marker(7), Some(7), "the last entry is in range");
        assert_eq!(marker(8), None, "one past the array");
        assert_eq!(marker(-1), None, "negative is not location 255");
    }

    /// An `OBJL` names a node and the one-based section it falls off with;
    /// the accessor answers zero-based, and refuses the out-of-range value.
    #[test]
    fn an_objl_tags_a_node_with_its_section_one_based() {
        let mut bytes = b"OBJL".to_vec();
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(&(-3i16).to_le_bytes());
        bytes.extend_from_slice(&8i16.to_le_bytes());
        let record = read_actor_model_list(SceneChunk::new(0, &bytes)).expect("a valid OBJL");
        assert_eq!(record.section_tag_instance_key(), Some(-3));
        assert_eq!(
            record.section_tag_location(),
            Some(7),
            "the right leg, zero-based"
        );
        assert_eq!(record.fire_origin_location(), None, "not a fire origin");
        let mut zero = b"OBJL".to_vec();
        zero.extend_from_slice(&12u32.to_le_bytes());
        zero.extend_from_slice(&5i16.to_le_bytes());
        zero.extend_from_slice(&0i16.to_le_bytes());
        let record = read_actor_model_list(SceneChunk::new(0, &zero)).expect("a valid OBJL");
        assert_eq!(record.section_tag_location(), None, "zero is not a section");
    }

    /// The two halves are a `POFO` property. `OBJL` and `THNG` are the same size
    /// with the same payload word and **their consumer is not recovered**, so
    /// reading a key and a location out of one would be inventing a field.
    #[test]
    fn only_a_fire_origin_marker_offers_the_two_halves() {
        let mut bytes = b"OBJL".to_vec();
        bytes.extend_from_slice(&12u32.to_le_bytes());
        bytes.extend_from_slice(&(19u32 | (4 << 16)).to_le_bytes());
        let record = read_actor_model_list(SceneChunk::new(0, &bytes)).expect("a valid OBJL");
        assert_eq!(record.fire_origin_instance_key(), None);
        assert_eq!(record.fire_origin_location(), None);
        assert_eq!(record.payload_word, 19 | (4 << 16));
    }
    #[test]
    fn effect_binding_reads_its_three_halfwords() {
        let bytes = effect_binding(7, 118, 10);
        let record = read_effect_binding(SceneChunk::new(96, &bytes)).expect("readable");
        assert_eq!(record.chunk_offset, 96);
        assert_eq!(record.authored_instance_key, 7);
        assert_eq!(record.authored_image_registry_id, 118);
        assert_eq!(record.authored_effect_index, 10);
        assert_eq!(record.effect_index(), (10, false));
        assert_eq!(record.image_registry_id(), Some(118));
    }

    #[test]
    fn effect_binding_without_a_frame_set_reports_none() {
        let bytes = effect_binding(3, NO_IMAGE_REGISTRY_ID, 11);
        let record = read_effect_binding(SceneChunk::new(0, &bytes)).expect("readable");
        assert_eq!(record.image_registry_id(), None);
    }

    #[test]
    fn an_out_of_range_effect_index_is_substituted_not_rejected() {
        for authored in [-1i16, EFFECT_INDEX_COUNT, 1000] {
            let bytes = effect_binding(0, -1, authored);
            let record = read_effect_binding(SceneChunk::new(0, &bytes)).expect("readable");
            assert_eq!(
                record.effect_index(),
                (DEFAULT_EFFECT_INDEX, true),
                "authored index {authored}"
            );
        }
        let bytes = effect_binding(0, -1, EFFECT_INDEX_COUNT - 1);
        let record = read_effect_binding(SceneChunk::new(0, &bytes)).expect("readable");
        assert_eq!(record.effect_index(), (EFFECT_INDEX_COUNT - 1, false));
    }

    #[test]
    fn effect_binding_refuses_a_chunk_of_the_wrong_length() {
        let mut bytes = effect_binding(0, -1, 0);
        bytes.truncate(12);
        bytes[4..8].copy_from_slice(&12u32.to_le_bytes());
        let error = read_effect_binding(SceneChunk::new(8, &bytes)).expect_err("wrong length");
        assert!(matches!(
            error,
            SceneError::FixedSizeMismatch {
                tag: EFFECT_BINDING_TAG,
                expected: EFFECT_BINDING_CHUNK_LEN,
                actual: 12,
                ..
            }
        ));
    }

    #[test]
    fn effect_binding_refuses_a_projectile_binding() {
        let bytes = header(PROJECTILE_BINDING_TAG, PROJECTILE_BINDING_CHUNK_LEN);
        let error = read_effect_binding(SceneChunk::new(0, &bytes)).expect_err("wrong tag");
        assert!(matches!(
            error,
            SceneError::TagMismatch {
                expected: EFFECT_BINDING_TAG,
                ..
            }
        ));
    }

    #[test]
    fn projectile_binding_reads_its_two_halfwords() {
        let mut bytes = header(PROJECTILE_BINDING_TAG, PROJECTILE_BINDING_CHUNK_LEN);
        bytes[0x08..0x0a].copy_from_slice(&20i16.to_le_bytes());
        bytes[0x0a..0x0c].copy_from_slice(&8i16.to_le_bytes());
        let record = read_projectile_binding(SceneChunk::new(24, &bytes)).expect("readable");
        assert_eq!(record.chunk_offset, 24);
        assert_eq!(record.authored_instance_key, 20);
        assert_eq!(record.authored_payload, 8);
    }
}
