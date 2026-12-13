//! Bounds-checked reader for `POLY` model-geometry blocks.
//!
//! A `POLY` resource is a packed sequence of one or more geometry blocks whose
//! only terminator is the resource length. See `docs/formats/poly.md` for the
//! specification this reader implements.
//!
//! Two properties of the original loader shape this API.
//!
//! * The face stride depends on the declared index count but the number of
//!   index slots stored does not follow the declared count once the record is
//!   wide. A 12-byte record always stores four slots and an 18-byte record
//!   always stores seven, whatever the count claims.
//! * The stored integrity word can be reproduced by two different accumulator
//!   variants that disagree on a small number of shipped blocks. Neither
//!   variant is applied implicitly; verification is opt-in and the caller
//!   chooses the variant, or asks for both.
//!
//! The per-face surface word is decoded by [`SurfaceWord`], a view of masks and
//! shifts that resolves nothing. Parsing never consults it. See
//! `docs/formats/poly-surface-word.md`.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Fixed block header length, in bytes.
pub const BLOCK_HEADER_LEN: usize = 0x20;
/// Four-byte tag that opens every block.
pub const BLOCK_TAG: [u8; 4] = *b"WTBO";
/// Length of the scrambled name field at `+0x08`.
pub const NAME_LEN: usize = 16;
/// Length of one vertex record.
pub const VERTEX_LEN: usize = 16;
/// Stride of a face record whose declared index count is below
/// [`WIDE_FACE_THRESHOLD`].
pub const NARROW_FACE_LEN: usize = 12;
/// Stride of a face record whose declared index count is at or above
/// [`WIDE_FACE_THRESHOLD`].
pub const WIDE_FACE_LEN: usize = 18;
/// Index slots physically stored by a narrow face record.
pub const NARROW_FACE_SLOTS: usize = 4;
/// Index slots physically stored by a wide face record.
pub const WIDE_FACE_SLOTS: usize = 7;
/// Declared index count at which a face record becomes wide.
pub const WIDE_FACE_THRESHOLD: u16 = 5;

/// A name byte greater than this value selects the negated reading of the whole
/// name field. The comparison is strict: a leading `0x80` does not negate.
pub const NAME_NEGATION_THRESHOLD: u8 = 0x80;

/// Block flag that withholds the final vertex from geometry and reuses it as
/// the position of a separately allocated linkage object.
pub const FLAG_LINKAGE_VERTEX: u16 = 0x2000;
/// Block flag that enables the underscore/decimal name-suffix rule.
pub const FLAG_NAME_SUFFIX: u16 = 0x1000;
/// Mask applied to the flag word before the mode selector is compared.
pub const BLOCK_MODE_MASK: u16 = 0xcfff;

/// Bit 15 of the per-face surface word.
///
/// It carries two unrelated roles. At load time it gates a substitution whose
/// table is never installed in the traced module, and at draw time it is simply
/// the top bit of the class nibble. It is set in zero shipped faces. See
/// `docs/formats/poly-surface-word.md`.
pub const SURFACE_INDIRECTION_BIT: u16 = 0x8000;

/// Mask selecting the four-bit surface class, bits 12 through 15.
pub const SURFACE_CLASS_MASK: u16 = 0xf000;
/// Mask selecting the mid-nibble, bits 8 through 11.
pub const SURFACE_MID_NIBBLE_MASK: u16 = 0x0f00;
/// Mask selecting the eight-bit texture channel byte, bits 0 through 7.
///
/// Eight bits, not nine. The ninth bit of a table index comes from
/// [`TEXTURE_CHANNEL_BIAS`], never from bit 8 of the word.
pub const SURFACE_CHANNEL_MASK: u16 = 0x00ff;
/// Bias added to the channel byte before it indexes the runtime texture table.
pub const TEXTURE_CHANNEL_BIAS: u16 = 0x0100;
/// Bound the runtime accessor applies to a biased channel.
pub const TEXTURE_CHANNEL_TABLE_LEN: u16 = 0x0200;
/// Mask selecting the class `0x3000` selector, which shares no boundary with
/// the textured classes' channel byte.
pub const CLASS3_SELECTOR_MASK: u16 = 0x000f;
/// Mask selecting the class `0x3000` index, before [`CLASS3_INDEX_SHIFT`].
pub const CLASS3_INDEX_MASK: u16 = 0x0ff0;
/// Right shift applied after [`CLASS3_INDEX_MASK`].
pub const CLASS3_INDEX_SHIFT: u32 = 4;
/// The two class `0x3000` selector values the dispatcher accepts.
pub const CLASS3_ACCEPTED_SELECTORS: [u8; 2] = [0, 3];
/// Mask the two pass-through classes, `0x8000` and `0x9000`, are handled with.
pub const CLASS89_FIELD_MASK: u16 = 0x0fff;
/// Mask the load-time path applies after clearing [`SURFACE_INDIRECTION_BIT`].
///
/// The substitution it feeds is dead in the traced module: the only writer of
/// the substitution table pointer has zero call sites.
pub const LOAD_SUBSTITUTION_MASK: u16 = 0x7fff;

/// The four-bit surface class, as a closed set over all sixteen nibble values.
///
/// Eight of the sixteen occur in shipped faces. The other eight are retained
/// rather than dropped: two of them have recovered dispatcher arms, one more is
/// recorded as an untextured arm, and the remainder have no recovered
/// behaviour. Membership of this enumeration is a statement about the nibble's
/// width, not about what any class does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceClass {
    /// Untextured, per-vertex colour, submission mode `0x0F`.
    Class0,
    /// Untextured, per-vertex colour, submission mode `0x0F`.
    Class1,
    /// No dispatcher arm; faces in this class are shaded and never drawn.
    Class2,
    /// Selector in the low nibble, index in bits 4 through 11.
    Class3,
    /// Untextured, submission mode `0x0F`, flag taken from the low byte.
    Class4,
    /// Textured; the channel is the low byte.
    Class5,
    /// Textured; the channel is the low byte.
    Class6,
    /// Textured, plus a sub-parameter read from the mid-nibble.
    Class7,
    /// Pass-through, handled with the low twelve bits. Unobserved.
    Class8,
    /// Pass-through, handled with the low twelve bits. Unobserved.
    Class9,
    /// Untextured, submission mode `0x12`. Unobserved.
    ClassA,
    /// No recovered dispatcher arm. Unobserved.
    ClassB,
    /// No recovered dispatcher arm. Unobserved.
    ClassC,
    /// No recovered dispatcher arm. Unobserved.
    ClassD,
    /// No recovered dispatcher arm. Unobserved.
    ClassE,
    /// No recovered dispatcher arm. Unobserved.
    ClassF,
}

impl SurfaceClass {
    /// The class named by the low four bits of `nibble`.
    #[must_use]
    pub const fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0f {
            0x0 => Self::Class0,
            0x1 => Self::Class1,
            0x2 => Self::Class2,
            0x3 => Self::Class3,
            0x4 => Self::Class4,
            0x5 => Self::Class5,
            0x6 => Self::Class6,
            0x7 => Self::Class7,
            0x8 => Self::Class8,
            0x9 => Self::Class9,
            0xa => Self::ClassA,
            0xb => Self::ClassB,
            0xc => Self::ClassC,
            0xd => Self::ClassD,
            0xe => Self::ClassE,
            _ => Self::ClassF,
        }
    }

    /// The nibble value, 0 through 15.
    #[must_use]
    pub const fn nibble(self) -> u8 {
        self as u8
    }

    /// The class as it appears in a surface word, shifted back into bits 12
    /// through 15.
    #[must_use]
    pub const fn class_field(self) -> u16 {
        (self as u16) << 12
    }

    /// Whether any shipped face was observed in this class.
    ///
    /// Zero of 198,157 shipped faces carry a class above `Class7`.
    #[must_use]
    pub const fn observed_in_shipped_faces(self) -> bool {
        (self as u8) <= 0x7
    }
}

/// Bit-field view of a per-face surface word.
///
/// Every accessor is one mask and at most one shift. This type resolves
/// nothing: it does not consult a table, does not decide which accessor applies
/// to a given class, and does not reach an image. Choosing the right accessor
/// for a class is the caller's decision, and the class-specific accessors are
/// named after their class so that a call site cannot silently apply one
/// class's split to another class's word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SurfaceWord(u16);

impl SurfaceWord {
    /// View the given stored halfword.
    #[must_use]
    pub const fn new(word: u16) -> Self {
        Self(word)
    }

    /// The stored halfword, unmodified.
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// The class nibble as a value from 0 through 15.
    #[must_use]
    pub const fn class_nibble(self) -> u8 {
        (self.0 >> 12) as u8
    }

    /// The class nibble still in place, `word & 0xF000`.
    #[must_use]
    pub const fn class_field(self) -> u16 {
        self.0 & SURFACE_CLASS_MASK
    }

    /// The class nibble as a member of the closed set.
    #[must_use]
    pub const fn class(self) -> SurfaceClass {
        SurfaceClass::from_nibble(self.class_nibble())
    }

    /// Bits 8 through 11, as a value from 0 through 15.
    ///
    /// These bits are **not an authored field** for classes 2, 5, 6, and 7: the
    /// runtime filter overwrites them with a computed shade level before the
    /// dispatcher sees the word. They are exposed because they are stored.
    #[must_use]
    pub const fn mid_nibble(self) -> u8 {
        ((self.0 & SURFACE_MID_NIBBLE_MASK) >> 8) as u8
    }

    /// The raw texture channel byte, `word & 0xFF`.
    #[must_use]
    pub const fn channel(self) -> u8 {
        (self.0 & SURFACE_CHANNEL_MASK) as u8
    }

    /// The channel byte plus [`TEXTURE_CHANNEL_BIAS`].
    ///
    /// The result is always within `0x100..=0x1FF`, so a POLY face addresses
    /// exactly the upper half of the runtime table and can never reach the
    /// lower half.
    #[must_use]
    pub const fn biased_channel(self) -> u16 {
        (self.0 & SURFACE_CHANNEL_MASK) + TEXTURE_CHANNEL_BIAS
    }

    /// The class `0x3000` selector, `word & 0xF`.
    #[must_use]
    pub const fn class3_selector(self) -> u8 {
        (self.0 & CLASS3_SELECTOR_MASK) as u8
    }

    /// Whether the class `0x3000` selector is one the dispatcher accepts.
    #[must_use]
    pub const fn class3_selector_accepted(self) -> bool {
        matches!(self.class3_selector(), 0 | 3)
    }

    /// The class `0x3000` index, `(word & 0xFF0) >> 4`.
    ///
    /// This is a different split from [`Self::channel`] and the two disagree on
    /// most words. Never substitute one for the other.
    #[must_use]
    pub const fn class3_index(self) -> u16 {
        (self.0 & CLASS3_INDEX_MASK) >> CLASS3_INDEX_SHIFT
    }

    /// The low twelve bits the two pass-through classes are handled with.
    #[must_use]
    pub const fn class89_field(self) -> u16 {
        self.0 & CLASS89_FIELD_MASK
    }

    /// Whether bit `0x8000` is set.
    ///
    /// At draw time this is the top bit of the class nibble. At load time it
    /// gates a substitution whose table is never installed in the traced
    /// module. It is set in zero shipped faces.
    #[must_use]
    pub const fn indirect(self) -> bool {
        self.0 & SURFACE_INDIRECTION_BIT != 0
    }

    /// The index the dead load-time substitution would use, `word & 0x7FFF`.
    #[must_use]
    pub const fn load_substitution_index(self) -> u16 {
        self.0 & LOAD_SUBSTITUTION_MASK
    }
}

/// Magnitude mask of the integrity accumulator's sign-magnitude fold.
pub const INTEGRITY_MAGNITUDE_MASK: i32 = 0x000f_ffff;

/// Stride of a face record with the given declared index count.
///
/// The original expresses this as `(((n < 5) - 1) & 6) + 12`, which yields 12
/// below the threshold and 18 at or above it.
#[must_use]
pub const fn face_stride(declared_index_count: u16) -> usize {
    if declared_index_count < WIDE_FACE_THRESHOLD {
        NARROW_FACE_LEN
    } else {
        WIDE_FACE_LEN
    }
}

/// Number of index slots physically stored by a face record with the given
/// declared index count. This is a function of the stride, not of the count.
#[must_use]
pub const fn face_slot_count(declared_index_count: u16) -> usize {
    if declared_index_count < WIDE_FACE_THRESHOLD {
        NARROW_FACE_SLOTS
    } else {
        WIDE_FACE_SLOTS
    }
}

/// One 16-byte vertex record.
///
/// The two trailing halfwords are sign-extended by the original and are never
/// negative in shipped data. They keep neutral names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PolyVertex {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub word_0c: i16,
    pub word_0e: i16,
}

/// One face record.
///
/// `slots` holds every index slot the record physically stores: four for a
/// narrow record, seven for a wide one. `declared_index_count` is retained
/// exactly as stored and may exceed `slots.len()` in malformed data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolyFace {
    /// Offset of this record from the start of the resource.
    pub offset: usize,
    /// Per-face reference word. Its meaning is not claimed here.
    pub surface_word: u16,
    /// Index count as stored.
    pub declared_index_count: u16,
    /// Complete record stride: 12 or 18.
    pub stride: usize,
    /// Every index slot the record stores.
    pub slots: Vec<u16>,
}

impl PolyFace {
    /// Bit-field view of [`Self::surface_word`].
    ///
    /// Parsing never consults it; decoding is a separate step the caller opts
    /// into.
    #[must_use]
    pub fn surface(&self) -> SurfaceWord {
        SurfaceWord::new(self.surface_word)
    }

    /// Whether the surface word has [`SURFACE_INDIRECTION_BIT`] set.
    #[must_use]
    pub fn surface_indirection_bit_set(&self) -> bool {
        self.surface_word & SURFACE_INDIRECTION_BIT != 0
    }

    /// Whether the record is the 18-byte form.
    #[must_use]
    pub fn is_wide(&self) -> bool {
        self.stride == WIDE_FACE_LEN
    }

    /// Whether the declared index count exceeds the slots the record stores.
    ///
    /// This is a malformed-data indicator, not a format variant: the shipped
    /// archive contains exactly one such face.
    #[must_use]
    pub fn declared_count_exceeds_slots(&self) -> bool {
        usize::from(self.declared_index_count) > self.slots.len()
    }

    /// The slots a consumer should treat as live: the first
    /// `declared_index_count` of them, clamped to the slots that exist.
    #[must_use]
    pub fn declared_slots(&self) -> &[u16] {
        let live = usize::from(self.declared_index_count).min(self.slots.len());
        &self.slots[..live]
    }
}

/// Which accumulator variant to fold a block with.
///
/// Both variants exist in the recovered evidence and they disagree on shipped
/// data, so neither is a default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrityVariant {
    /// Sum every index slot the record stores: four on a narrow face, seven on
    /// a wide one. This is the variant the authoring tool used.
    AllSlots,
    /// Sum all four slots of a narrow face but only the declared count of a
    /// wide face. This is the variant the shipped loader used.
    LegacyLoader,
}

/// Both accumulator results for one block, next to the stored word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IntegrityReport {
    pub stored: u32,
    pub all_slots: u32,
    pub legacy_loader: u32,
    pub all_slots_matches: bool,
    pub legacy_loader_matches: bool,
}

impl IntegrityReport {
    /// Whether the two variants produced the same accumulator.
    #[must_use]
    pub fn variants_agree(&self) -> bool {
        self.all_slots == self.legacy_loader
    }
}

/// Mode selected by the masked flag word.
///
/// Only masked values 1 and 2 select a mode. Every other masked value, 0 and 3
/// included, clears both mode globals, so they collapse into [`BlockMode::Neither`].
/// Use [`PolyBlock::mode_selector`] when the raw masked value matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockMode {
    Neither,
    Selector1,
    Selector2,
}

/// The unscrambled name split by the underscore/decimal suffix rule that flag
/// [`FLAG_NAME_SUFFIX`] enables.
///
/// The number after the underscore is a **switch key over alternative meshes on
/// one scene node**, not a distance and not a resource-level detail index. The
/// block loader converts it to `f32` and inserts the block into a singly-linked
/// chain of alternatives held on a single node, ordered by ascending key. That
/// is level-of-detail in shape, per node, and it is a different mechanism from
/// the resource-level detail selected by symbol name; see
/// `docs/reverse-engineering/model-identification.md`.
///
/// The selector that would perform the switch has no reference in the
/// simulation module, so nothing in a shipped path ever switches and selection
/// rests on the first entry of the chain. The name says what the value *is* —
/// a key in an ordered chain — and deliberately says nothing about what a
/// consumer would compare it against.
///
/// The loader's own enabling condition is [`FLAG_NAME_SUFFIX`] set with
/// [`FLAG_LINKAGE_VERTEX`] clear, and it is a **latch** rather than a test at
/// the parse site: the bit pair writes a module-level global at one point in
/// the load and the name split consults that global afterwards. This view does
/// not model the latch. It reports the split whenever [`FLAG_NAME_SUFFIX`] is
/// set, which is the record-level answer; carrying a decision forward across
/// blocks needs somewhere to keep it, and that is a build layer's job.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NameSuffix {
    /// Name text before the first underscore.
    pub stem: String,
    /// Name text after the first underscore, exactly as it appears.
    pub suffix_text: String,
    /// The chain key: `suffix_text` converted to `f32`.
    ///
    /// `None` when the text does not begin with an ASCII digit, which is the
    /// loader's own gate, or when the remainder does not convert. Every shipped
    /// suffix is a plain ascending integer, so no shipped block distinguishes
    /// this reader's whole-text conversion from a conversion that stops at the
    /// first character it cannot use.
    pub chain_threshold: Option<f32>,
}

/// One geometry block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolyBlock {
    /// Offset of the block from the start of the resource.
    pub offset: usize,
    /// Complete block size, header included.
    pub size: usize,
    /// Name after the negation rule was applied, truncated at the first NUL.
    pub name: String,
    /// Whether the negation rule fired.
    pub name_negated: bool,
    /// Integrity word as stored at `+0x04`.
    pub stored_integrity_word: u32,
    /// Vertex count as stored at `+0x18`.
    pub declared_vertex_count: i16,
    /// Face count as stored at `+0x1A`.
    pub declared_face_count: i16,
    /// Flag word at `+0x1C`.
    pub flags: u16,
    /// Halfword at `+0x1E`; zero in every shipped block.
    pub word_1e: u16,
    /// Geometry vertices, excluding a withheld linkage vertex.
    pub vertices: Vec<PolyVertex>,
    /// The final vertex when [`FLAG_LINKAGE_VERTEX`] withheld it from geometry.
    pub linkage_vertex: Option<PolyVertex>,
    pub faces: Vec<PolyFace>,
}

impl PolyBlock {
    /// Offset one past the end of this block, which is where the next block
    /// begins when one follows.
    #[must_use]
    pub fn end(&self) -> usize {
        self.offset + self.size
    }

    /// Whether the final vertex was withheld from geometry.
    #[must_use]
    pub fn withholds_linkage_vertex(&self) -> bool {
        self.flags & FLAG_LINKAGE_VERTEX != 0
    }

    /// Whether the name-suffix rule is enabled for this block.
    #[must_use]
    pub fn name_suffix_enabled(&self) -> bool {
        self.flags & FLAG_NAME_SUFFIX != 0
    }

    /// Raw masked flag value the mode comparison uses.
    #[must_use]
    pub fn mode_selector(&self) -> u16 {
        self.flags & BLOCK_MODE_MASK
    }

    /// Mode selected by [`Self::mode_selector`].
    #[must_use]
    pub fn mode(&self) -> BlockMode {
        match self.mode_selector() {
            1 => BlockMode::Selector1,
            2 => BlockMode::Selector2,
            _ => BlockMode::Neither,
        }
    }

    /// The name split by the suffix rule, when the rule is enabled and the name
    /// contains an underscore.
    #[must_use]
    pub fn name_suffix(&self) -> Option<NameSuffix> {
        if !self.name_suffix_enabled() {
            return None;
        }
        let underscore = self.name.find('_')?;
        let suffix_text = self.name[underscore + 1..].to_owned();
        // The loader converts only when the remainder begins with a digit, so
        // the leading-character test is the gate rather than the conversion's
        // success.
        let chain_threshold = suffix_text
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_digit)
            .then(|| suffix_text.parse::<f32>().ok())
            .flatten();
        Some(NameSuffix {
            stem: self.name[..underscore].to_owned(),
            chain_threshold,
            suffix_text,
        })
    }

    /// Fold this block's stored contents with the requested variant.
    ///
    /// The fold covers every vertex that was read, the withheld linkage vertex
    /// included, because the original folds the serialized array rather than
    /// the geometry it keeps.
    #[must_use]
    pub fn computed_integrity(&self, variant: IntegrityVariant) -> u32 {
        let mut accumulator: i32 = 0;
        for vertex in self.vertices.iter().chain(self.linkage_vertex.iter()) {
            accumulator = accumulator
                .wrapping_add(vertex.x)
                .wrapping_add(vertex.y)
                .wrapping_add(vertex.z)
                .wrapping_add(i32::from(vertex.word_0c))
                .wrapping_add(i32::from(vertex.word_0e));
            accumulator = fold(accumulator);
        }
        for face in &self.faces {
            let summed = match variant {
                IntegrityVariant::AllSlots => face.slots.as_slice(),
                IntegrityVariant::LegacyLoader => {
                    if face.is_wide() {
                        face.declared_slots()
                    } else {
                        face.slots.as_slice()
                    }
                }
            };
            for slot in summed {
                accumulator = accumulator.wrapping_add(i32::from(*slot));
            }
            accumulator = accumulator
                .wrapping_add(i32::from(face.surface_word))
                .wrapping_add(i32::from(face.declared_index_count));
            accumulator = fold(accumulator);
        }
        accumulator as u32
    }

    /// Whether the requested variant reproduces the stored word.
    #[must_use]
    pub fn integrity_matches(&self, variant: IntegrityVariant) -> bool {
        self.computed_integrity(variant) == self.stored_integrity_word
    }

    /// Both variants next to the stored word.
    #[must_use]
    pub fn integrity_report(&self) -> IntegrityReport {
        let all_slots = self.computed_integrity(IntegrityVariant::AllSlots);
        let legacy_loader = self.computed_integrity(IntegrityVariant::LegacyLoader);
        IntegrityReport {
            stored: self.stored_integrity_word,
            all_slots,
            legacy_loader,
            all_slots_matches: all_slots == self.stored_integrity_word,
            legacy_loader_matches: legacy_loader == self.stored_integrity_word,
        }
    }
}

/// Sign-magnitude fold to twenty bits, wrapping at 32 bits throughout.
fn fold(value: i32) -> i32 {
    let sign: i32 = if value < 0 { -1 } else { 0 };
    let magnitude = value.wrapping_abs() & INTEGRITY_MAGNITUDE_MASK;
    (magnitude ^ sign).wrapping_sub(sign)
}

/// Every block of one `POLY` resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolyResource {
    pub blocks: Vec<PolyBlock>,
}

impl PolyResource {
    /// Total geometry vertices, excluding withheld linkage vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.blocks.iter().map(|block| block.vertices.len()).sum()
    }

    /// Total withheld linkage vertices.
    #[must_use]
    pub fn linkage_vertex_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|block| block.linkage_vertex.is_some())
            .count()
    }

    /// Total face records.
    #[must_use]
    pub fn face_count(&self) -> usize {
        self.blocks.iter().map(|block| block.faces.len()).sum()
    }

    /// Blocks whose stored word is reproduced by the requested variant.
    #[must_use]
    pub fn integrity_matches(&self, variant: IntegrityVariant) -> usize {
        self.blocks
            .iter()
            .filter(|block| block.integrity_matches(variant))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyError {
    TruncatedBlockHeader {
        offset: usize,
        available: usize,
    },
    InvalidBlockTag {
        offset: usize,
    },
    NegativeVertexCount {
        offset: usize,
        declared: i16,
    },
    NegativeFaceCount {
        offset: usize,
        declared: i16,
    },
    VertexArrayOutOfBounds {
        offset: usize,
        declared_vertex_count: i16,
        required: usize,
        available: usize,
    },
    TruncatedFaceHeader {
        block_offset: usize,
        face_index: usize,
        declared_face_count: i16,
        available: usize,
    },
    FaceRecordOutOfBounds {
        block_offset: usize,
        face_index: usize,
        declared_index_count: u16,
        required: usize,
        available: usize,
    },
    SizeOverflow {
        offset: usize,
    },
}

impl Display for PolyError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedBlockHeader { offset, available } => write!(
                formatter,
                "POLY block at {offset} needs {BLOCK_HEADER_LEN} header bytes, but {available} remain"
            ),
            Self::InvalidBlockTag { offset } => {
                write!(formatter, "POLY block at {offset} has an invalid tag")
            }
            Self::NegativeVertexCount { offset, declared } => write!(
                formatter,
                "POLY block at {offset} declares {declared} vertices"
            ),
            Self::NegativeFaceCount { offset, declared } => write!(
                formatter,
                "POLY block at {offset} declares {declared} faces"
            ),
            Self::VertexArrayOutOfBounds {
                offset,
                declared_vertex_count,
                required,
                available,
            } => write!(
                formatter,
                "POLY block at {offset} declares {declared_vertex_count} vertices needing {required} bytes, but {available} remain"
            ),
            Self::TruncatedFaceHeader {
                block_offset,
                face_index,
                declared_face_count,
                available,
            } => write!(
                formatter,
                "POLY block at {block_offset} declares {declared_face_count} faces; face {face_index} has only {available} bytes for its four-byte header"
            ),
            Self::FaceRecordOutOfBounds {
                block_offset,
                face_index,
                declared_index_count,
                required,
                available,
            } => write!(
                formatter,
                "POLY block at {block_offset} face {face_index} declares {declared_index_count} indices needing a {required}-byte record, but {available} bytes remain"
            ),
            Self::SizeOverflow { offset } => write!(
                formatter,
                "POLY block at {offset} declares counts whose size arithmetic overflows"
            ),
        }
    }
}

impl Error for PolyError {}

/// Parse every block of a `POLY` resource.
///
/// An empty slice is a resource with no blocks. Seven shipped `POLY` symbols
/// have an envelope and no content, so this is a valid outcome rather than an
/// error.
pub fn parse(bytes: &[u8]) -> Result<PolyResource, PolyError> {
    let mut blocks = Vec::new();
    for block in blocks_of(bytes) {
        blocks.push(block?);
    }
    Ok(PolyResource { blocks })
}

/// Iterate the blocks of a `POLY` resource without collecting them.
///
/// The walk ends when the cursor reaches the resource length. It stops
/// permanently after the first error.
#[must_use]
pub fn blocks_of(bytes: &[u8]) -> PolyBlocks<'_> {
    PolyBlocks {
        bytes,
        cursor: 0,
        stopped: false,
    }
}

/// Block iterator returned by [`blocks_of`].
#[derive(Debug)]
pub struct PolyBlocks<'a> {
    bytes: &'a [u8],
    cursor: usize,
    stopped: bool,
}

impl Iterator for PolyBlocks<'_> {
    type Item = Result<PolyBlock, PolyError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.stopped || self.cursor >= self.bytes.len() {
            return None;
        }
        match parse_block(self.bytes, self.cursor) {
            Ok(block) => {
                self.cursor = block.end();
                Some(Ok(block))
            }
            Err(error) => {
                self.stopped = true;
                Some(Err(error))
            }
        }
    }
}

/// Parse the block starting at `offset`.
pub fn parse_block(bytes: &[u8], offset: usize) -> Result<PolyBlock, PolyError> {
    let available = bytes.len().saturating_sub(offset);
    if available < BLOCK_HEADER_LEN {
        return Err(PolyError::TruncatedBlockHeader { offset, available });
    }
    let header = &bytes[offset..offset + BLOCK_HEADER_LEN];
    if header[0..4] != BLOCK_TAG {
        return Err(PolyError::InvalidBlockTag { offset });
    }

    let stored_integrity_word = u32_at(header, 0x04);
    let (name, name_negated) = unscramble_name(&header[0x08..0x08 + NAME_LEN]);
    let declared_vertex_count = i16_at(header, 0x18);
    let declared_face_count = i16_at(header, 0x1a);
    let flags = u16_at(header, 0x1c);
    let word_1e = u16_at(header, 0x1e);

    if declared_vertex_count < 0 {
        return Err(PolyError::NegativeVertexCount {
            offset,
            declared: declared_vertex_count,
        });
    }
    if declared_face_count < 0 {
        return Err(PolyError::NegativeFaceCount {
            offset,
            declared: declared_face_count,
        });
    }

    let vertex_count = usize::try_from(declared_vertex_count).unwrap_or(0);
    let vertex_bytes = vertex_count
        .checked_mul(VERTEX_LEN)
        .ok_or(PolyError::SizeOverflow { offset })?;
    let vertex_end = offset
        .checked_add(BLOCK_HEADER_LEN)
        .and_then(|start| start.checked_add(vertex_bytes))
        .ok_or(PolyError::SizeOverflow { offset })?;
    if vertex_end > bytes.len() {
        return Err(PolyError::VertexArrayOutOfBounds {
            offset,
            declared_vertex_count,
            required: BLOCK_HEADER_LEN + vertex_bytes,
            available,
        });
    }

    let mut vertices = Vec::with_capacity(vertex_count);
    for index in 0..vertex_count {
        let at = offset + BLOCK_HEADER_LEN + index * VERTEX_LEN;
        vertices.push(PolyVertex {
            x: i32_at(bytes, at),
            y: i32_at(bytes, at + 4),
            z: i32_at(bytes, at + 8),
            word_0c: i16_at(bytes, at + 0x0c),
            word_0e: i16_at(bytes, at + 0x0e),
        });
    }

    let mut linkage_vertex = None;
    if flags & FLAG_LINKAGE_VERTEX != 0 {
        linkage_vertex = vertices.pop();
    }

    // The face count is untrusted, so records are appended one at a time after
    // their bytes have been shown to exist rather than reserved up front.
    let mut faces = Vec::new();
    let mut cursor = vertex_end;
    for face_index in 0..usize::try_from(declared_face_count).unwrap_or(0) {
        let remaining = bytes.len().saturating_sub(cursor);
        if remaining < 4 {
            return Err(PolyError::TruncatedFaceHeader {
                block_offset: offset,
                face_index,
                declared_face_count,
                available: remaining,
            });
        }
        let surface_word = u16_at(bytes, cursor);
        let declared_index_count = u16_at(bytes, cursor + 2);
        let stride = face_stride(declared_index_count);
        if remaining < stride {
            return Err(PolyError::FaceRecordOutOfBounds {
                block_offset: offset,
                face_index,
                declared_index_count,
                required: stride,
                available: remaining,
            });
        }
        let slot_count = face_slot_count(declared_index_count);
        let mut slots = Vec::with_capacity(slot_count);
        for slot in 0..slot_count {
            slots.push(u16_at(bytes, cursor + 4 + slot * 2));
        }
        faces.push(PolyFace {
            offset: cursor,
            surface_word,
            declared_index_count,
            stride,
            slots,
        });
        cursor += stride;
    }

    Ok(PolyBlock {
        offset,
        size: cursor - offset,
        name,
        name_negated,
        stored_integrity_word,
        declared_vertex_count,
        declared_face_count,
        flags,
        word_1e,
        vertices,
        linkage_vertex,
        faces,
    })
}

/// Apply the name negation rule and truncate at the first NUL.
fn unscramble_name(field: &[u8]) -> (String, bool) {
    let negated = field
        .first()
        .is_some_and(|first| *first > NAME_NEGATION_THRESHOLD);
    let decoded: Vec<u8> = if negated {
        field.iter().map(|byte| byte.wrapping_neg()).collect()
    } else {
        field.to_vec()
    };
    let end = decoded
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(decoded.len());
    (
        String::from_utf8_lossy(&decoded[..end]).into_owned(),
        negated,
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// Build a block header. Counts and flags are supplied; the integrity word
    /// starts at zero and is patched by [`seal`].
    fn header(name: &[u8], vertex_count: i16, face_count: i16, flags: u16) -> Vec<u8> {
        let mut bytes = vec![0_u8; BLOCK_HEADER_LEN];
        bytes[0..4].copy_from_slice(&BLOCK_TAG);
        let limit = name.len().min(NAME_LEN);
        bytes[0x08..0x08 + limit].copy_from_slice(&name[..limit]);
        bytes[0x18..0x1a].copy_from_slice(&vertex_count.to_le_bytes());
        bytes[0x1a..0x1c].copy_from_slice(&face_count.to_le_bytes());
        bytes[0x1c..0x1e].copy_from_slice(&flags.to_le_bytes());
        bytes
    }

    fn vertex(x: i32, y: i32, z: i32, word_0c: i16, word_0e: i16) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(VERTEX_LEN);
        bytes.extend_from_slice(&x.to_le_bytes());
        bytes.extend_from_slice(&y.to_le_bytes());
        bytes.extend_from_slice(&z.to_le_bytes());
        bytes.extend_from_slice(&word_0c.to_le_bytes());
        bytes.extend_from_slice(&word_0e.to_le_bytes());
        bytes
    }

    /// Build a face record. `declared` is written verbatim; the stride follows
    /// the stride rule, and `slots` is padded or truncated to fit it.
    fn face(surface_word: u16, declared: u16, slots: &[u16]) -> Vec<u8> {
        let stride = face_stride(declared);
        let mut bytes = vec![0_u8; stride];
        bytes[0..2].copy_from_slice(&surface_word.to_le_bytes());
        bytes[2..4].copy_from_slice(&declared.to_le_bytes());
        for (index, slot) in slots.iter().take(face_slot_count(declared)).enumerate() {
            let at = 4 + index * 2;
            bytes[at..at + 2].copy_from_slice(&slot.to_le_bytes());
        }
        bytes
    }

    /// Patch a block's stored integrity word so the requested variant matches.
    fn seal(bytes: &mut [u8], offset: usize, variant: IntegrityVariant) {
        let word = parse_block(bytes, offset)
            .expect("fixture parses")
            .computed_integrity(variant);
        bytes[offset + 4..offset + 8].copy_from_slice(&word.to_le_bytes());
    }

    fn minimal_block() -> Vec<u8> {
        let mut bytes = header(b"HULL\0", 1, 1, 0);
        bytes.extend_from_slice(&vertex(10, -20, 30, 4, 5));
        bytes.extend_from_slice(&face(0x0011, 3, &[0, 1, 2, 0]));
        bytes
    }

    #[test]
    fn minimal_block_is_sixty_bytes() {
        let bytes = minimal_block();
        assert_eq!(bytes.len(), 60);
        let resource = parse(&bytes).unwrap();
        assert_eq!(resource.blocks.len(), 1);
        let block = &resource.blocks[0];
        assert_eq!(block.size, 60);
        assert_eq!(block.end(), 60);
        assert_eq!(block.name, "HULL");
        assert!(!block.name_negated);
        assert_eq!(block.vertices.len(), 1);
        assert_eq!(
            block.vertices[0],
            PolyVertex {
                x: 10,
                y: -20,
                z: 30,
                word_0c: 4,
                word_0e: 5
            }
        );
        assert_eq!(block.faces.len(), 1);
        assert_eq!(block.faces[0].stride, NARROW_FACE_LEN);
        assert_eq!(block.faces[0].slots.len(), NARROW_FACE_SLOTS);
        assert_eq!(block.faces[0].declared_slots(), &[0, 1, 2]);
        assert!(!block.faces[0].surface_indirection_bit_set());
        assert!(block.linkage_vertex.is_none());
    }

    #[test]
    fn narrow_and_wide_faces_use_twelve_and_eighteen_byte_strides() {
        let mut bytes = header(b"MIX\0", 2, 2, 0);
        bytes.extend_from_slice(&vertex(1, 2, 3, 0, 0));
        bytes.extend_from_slice(&vertex(4, 5, 6, 0, 0));
        bytes.extend_from_slice(&face(0x0001, 3, &[0, 1, 2, 0]));
        bytes.extend_from_slice(&face(0x0002, 7, &[0, 1, 2, 3, 4, 5, 6]));
        let expected = BLOCK_HEADER_LEN + 2 * VERTEX_LEN + NARROW_FACE_LEN + WIDE_FACE_LEN;
        assert_eq!(bytes.len(), expected);

        let block = parse_block(&bytes, 0).unwrap();
        assert_eq!(block.faces[0].stride, NARROW_FACE_LEN);
        assert_eq!(block.faces[0].slots.len(), NARROW_FACE_SLOTS);
        assert_eq!(block.faces[1].stride, WIDE_FACE_LEN);
        assert_eq!(block.faces[1].slots.len(), WIDE_FACE_SLOTS);
        assert!(block.faces[1].is_wide());
        assert_eq!(block.size, expected);
        assert_eq!(block.end(), bytes.len());
    }

    #[test]
    fn a_four_index_face_is_narrow_and_a_five_index_face_is_wide() {
        assert_eq!(face_stride(4), NARROW_FACE_LEN);
        assert_eq!(face_stride(5), WIDE_FACE_LEN);
        assert_eq!(face_slot_count(4), NARROW_FACE_SLOTS);
        assert_eq!(face_slot_count(5), WIDE_FACE_SLOTS);
    }

    #[test]
    fn packed_blocks_start_at_the_previous_block_end() {
        let first = minimal_block();
        let mut second = header(b"TURRET\0", 2, 1, 0);
        second.extend_from_slice(&vertex(7, 8, 9, 0, 0));
        second.extend_from_slice(&vertex(-7, -8, -9, 0, 0));
        second.extend_from_slice(&face(0x0020, 6, &[0, 1, 2, 3, 4, 5, 0]));

        let mut bytes = first.clone();
        bytes.extend_from_slice(&second);

        let resource = parse(&bytes).unwrap();
        assert_eq!(resource.blocks.len(), 2);
        assert_eq!(resource.blocks[0].end(), first.len());
        assert_eq!(resource.blocks[1].offset, resource.blocks[0].end());
        assert_eq!(resource.blocks[1].name, "TURRET");
        assert_eq!(resource.blocks[1].end(), bytes.len());
        assert_eq!(resource.vertex_count(), 3);
        assert_eq!(resource.face_count(), 2);
    }

    #[test]
    fn empty_content_is_a_resource_with_no_blocks() {
        let resource = parse(&[]).unwrap();
        assert!(resource.blocks.is_empty());
        assert_eq!(resource.vertex_count(), 0);
    }

    /// **Every malformed polygon block is refused with its own error** (the
    /// tests' audit, 2026-12-08: 5 tests of one shape folded into a row each).
    /// A row is the test it replaces, the error the parser gave (`None` when
    /// it gave none) and the error it must give.
    #[test]
    fn rejects_what_it_should() {
        let rows: [(&str, Option<PolyError>, PolyError); 6] = [
            (
                "rejects_a_vertex_count_that_overruns_the_buffer",
                {
                    let mut bytes = header(b"BAD\0", 4, 0, 0);
                    bytes.extend_from_slice(&vertex(1, 1, 1, 0, 0));
                    parse(&bytes).err()
                },
                PolyError::VertexArrayOutOfBounds {
                    offset: 0,
                    declared_vertex_count: 4,
                    required: BLOCK_HEADER_LEN + 4 * VERTEX_LEN,
                    available: BLOCK_HEADER_LEN + VERTEX_LEN,
                },
            ),
            (
                "rejects_a_final_face_record_truncated_by_one_byte",
                {
                    let mut bytes = header(b"CLIP\0", 1, 2, 0);
                    bytes.extend_from_slice(&vertex(1, 2, 3, 0, 0));
                    bytes.extend_from_slice(&face(0x0001, 3, &[0, 1, 2, 0]));
                    bytes.extend_from_slice(&face(0x0002, 3, &[0, 1, 2, 0]));
                    bytes.pop();
                    parse(&bytes).err()
                },
                PolyError::FaceRecordOutOfBounds {
                    block_offset: 0,
                    face_index: 1,
                    declared_index_count: 3,
                    required: NARROW_FACE_LEN,
                    available: NARROW_FACE_LEN - 1,
                },
            ),
            (
                "rejects_a_truncated_block_header",
                {
                    let bytes = vec![b'W', b'T', b'B', b'O', 0, 0, 0, 0];
                    parse(&bytes).err()
                },
                PolyError::TruncatedBlockHeader {
                    offset: 0,
                    available: 8,
                },
            ),
            (
                "rejects_a_block_without_the_tag",
                {
                    let mut bytes = minimal_block();
                    bytes[0] = b'X';
                    parse(&bytes).err()
                },
                PolyError::InvalidBlockTag { offset: 0 },
            ),
            (
                "rejects_negative_counts",
                parse(&header(b"NEG\0", -1, 0, 0)).err(),
                PolyError::NegativeVertexCount {
                    offset: 0,
                    declared: -1,
                },
            ),
            (
                "rejects_negative_counts",
                parse(&header(b"NEG\0", 0, -3, 0)).err(),
                PolyError::NegativeFaceCount {
                    offset: 0,
                    declared: -3,
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    #[test]
    fn an_index_count_of_229_is_reported_and_never_allocated() {
        let mut bytes = header(b"CORRUPT\0", 1, 1, 0);
        bytes.extend_from_slice(&vertex(1, 2, 3, 0, 0));
        bytes.extend_from_slice(&face(0x0003, 229, &[9; 7]));
        // 229 is at or above the threshold, so the record is the wide form and
        // stores seven slots; nothing sizes an allocation from the count.
        assert_eq!(face_stride(229), WIDE_FACE_LEN);
        let block = parse_block(&bytes, 0).unwrap();
        let corrupt = &block.faces[0];
        assert_eq!(corrupt.declared_index_count, 229);
        assert_eq!(corrupt.slots.len(), WIDE_FACE_SLOTS);
        assert!(corrupt.declared_count_exceeds_slots());
        assert_eq!(corrupt.declared_slots().len(), WIDE_FACE_SLOTS);
        assert_eq!(block.size, BLOCK_HEADER_LEN + VERTEX_LEN + WIDE_FACE_LEN);
    }

    #[test]
    fn a_face_count_of_229_that_overruns_the_block_is_reported() {
        let mut bytes = header(b"OVERRUN\0", 1, 229, 0);
        bytes.extend_from_slice(&vertex(1, 2, 3, 0, 0));
        bytes.extend_from_slice(&face(0x0003, 3, &[0, 1, 2, 0]));
        let error = parse(&bytes).unwrap_err();
        assert_eq!(
            error,
            PolyError::TruncatedFaceHeader {
                block_offset: 0,
                face_index: 1,
                declared_face_count: 229,
                available: 0,
            }
        );
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_minimal_block_fixture_holds() {
        // integrity_is_opt_in_and_a_mismatch_does_not_reject_the_block
        {
            let mut bytes = minimal_block();
            bytes[4..8].copy_from_slice(&0xdead_beef_u32.to_le_bytes());
            let block = parse_block(&bytes, 0).expect("a mismatch must not reject the block");
            assert_eq!(
                block.stored_integrity_word, 0xdead_beef,
                "integrity_is_opt_in_and_a_mismatch_does_not_reject_the_block"
            );
            assert!(
                !block.integrity_matches(IntegrityVariant::AllSlots),
                "integrity_is_opt_in_and_a_mismatch_does_not_reject_the_block"
            );
            assert!(
                !block.integrity_matches(IntegrityVariant::LegacyLoader),
                "integrity_is_opt_in_and_a_mismatch_does_not_reject_the_block"
            );
        }
        // both_variants_reproduce_a_sealed_block
        {
            let mut bytes = minimal_block();
            seal(&mut bytes, 0, IntegrityVariant::AllSlots);
            let block = parse_block(&bytes, 0).unwrap();
            let report = block.integrity_report();
            assert!(
                report.variants_agree(),
                "both_variants_reproduce_a_sealed_block"
            );
            assert!(
                report.all_slots_matches,
                "both_variants_reproduce_a_sealed_block"
            );
            assert!(
                report.legacy_loader_matches,
                "both_variants_reproduce_a_sealed_block"
            );
        }
        // the_iterator_stops_after_the_first_error
        {
            let mut bytes = minimal_block();
            bytes.extend_from_slice(&header(b"SHORT\0", 9, 0, 0));
            let results: Vec<_> = blocks_of(&bytes).collect();
            assert_eq!(results.len(), 2, "the_iterator_stops_after_the_first_error");
            assert!(
                results[0].is_ok(),
                "the_iterator_stops_after_the_first_error"
            );
            assert!(
                results[1].is_err(),
                "the_iterator_stops_after_the_first_error"
            );
        }
    }

    #[test]
    fn a_wide_face_with_data_past_its_declared_count_splits_the_two_variants() {
        let mut bytes = header(b"SPLIT\0", 1, 1, 0);
        bytes.extend_from_slice(&vertex(3, 4, 5, 1, 2));
        // Declares five indices, but slots six and seven carry nonzero data.
        bytes.extend_from_slice(&face(0x0007, 5, &[1, 2, 3, 4, 5, 60, 700]));
        seal(&mut bytes, 0, IntegrityVariant::AllSlots);

        let block = parse_block(&bytes, 0).unwrap();
        let report = block.integrity_report();
        assert!(!report.variants_agree());
        assert!(report.all_slots_matches);
        assert!(!report.legacy_loader_matches);
        // Both accumulators are reported; neither is applied as a rejection.
        assert_eq!(report.all_slots, block.stored_integrity_word);
        assert_eq!(
            report.legacy_loader,
            report.all_slots.wrapping_sub(60 + 700)
        );
    }

    #[test]
    fn the_fold_wraps_the_accumulator_into_twenty_bits() {
        // A magnitude above the mask folds down; the sign survives.
        assert_eq!(fold(0x0010_0000), 0);
        assert_eq!(fold(0x0010_0001), 1);
        assert_eq!(fold(-0x0010_0001), -1);
        assert_eq!(fold(INTEGRITY_MAGNITUDE_MASK), INTEGRITY_MAGNITUDE_MASK);
        assert_eq!(fold(i32::MIN), 0);
    }

    #[test]
    fn the_linkage_flag_withholds_the_final_vertex_from_geometry() {
        let mut bytes = header(b"LINK\0", 1, 0, FLAG_LINKAGE_VERTEX);
        bytes.extend_from_slice(&vertex(100, 200, 300, 0, 0));
        let block = parse_block(&bytes, 0).unwrap();
        assert!(block.withholds_linkage_vertex());
        assert_eq!(block.declared_vertex_count, 1);
        assert_eq!(block.vertices.len(), 0);
        assert_eq!(
            block.linkage_vertex,
            Some(PolyVertex {
                x: 100,
                y: 200,
                z: 300,
                word_0c: 0,
                word_0e: 0
            })
        );

        // The withheld vertex still contributes to the accumulator.
        let mut sealed = bytes.clone();
        seal(&mut sealed, 0, IntegrityVariant::AllSlots);
        assert_ne!(u32_at(&sealed, 4), 0);
        assert!(
            parse_block(&sealed, 0)
                .unwrap()
                .integrity_matches(IntegrityVariant::AllSlots)
        );
    }

    fn a_leading_0x80_does_not_negate_the_name() {
        let mut field = [0_u8; NAME_LEN];
        field[0] = 0x80;
        field[1] = b'A';
        let bytes = header(&field, 0, 0, 0);
        let block = parse_block(&bytes, 0).unwrap();
        assert!(!block.name_negated);

        // One higher, and the whole field is negated.
        field[0] = 0x81;
        let bytes = header(&field, 0, 0, 0);
        let block = parse_block(&bytes, 0).unwrap();
        assert!(block.name_negated);
        assert_eq!(block.name.as_bytes()[0], 0x81_u8.wrapping_neg());
    }

    fn a_negated_name_decodes_back_to_its_plain_text() {
        let plain = b"ARM_12\0";
        let mut field = [0_u8; NAME_LEN];
        for (slot, byte) in field.iter_mut().zip(plain.iter()) {
            *slot = byte.wrapping_neg();
        }
        let bytes = header(&field, 0, 0, FLAG_NAME_SUFFIX);
        let block = parse_block(&bytes, 0).unwrap();
        assert!(block.name_negated);
        assert_eq!(block.name, "ARM_12");

        let suffix = block.name_suffix().expect("the suffix rule is enabled");
        assert_eq!(suffix.stem, "ARM");
        assert_eq!(suffix.suffix_text, "12");
        assert_eq!(suffix.chain_threshold, Some(12.0));
    }

    fn the_suffix_rule_is_gated_by_its_flag() {
        let bytes = header(b"ARM_12\0", 0, 0, 0);
        assert!(parse_block(&bytes, 0).unwrap().name_suffix().is_none());
    }

    /// The chain key is an `f32`, and the corpus's largest observed suffixes are
    /// five-digit thresholds. The conversion is exact for every shipped value.
    fn converts_the_suffix_to_a_chain_key() {
        for (name, expected) in [
            (&b"A_0\0"[..], Some(0.0_f32)),
            (&b"A_1\0"[..], Some(1.0)),
            (&b"A_17500\0"[..], Some(17_500.0)),
            (&b"A_75000\0"[..], Some(75_000.0)),
        ] {
            let bytes = header(name, 0, 0, FLAG_NAME_SUFFIX);
            let suffix = parse_block(&bytes, 0)
                .unwrap()
                .name_suffix()
                .expect("the rule is enabled and the name has an underscore");
            assert_eq!(suffix.chain_threshold, expected, "{name:?}");
        }
    }

    /// The loader converts only when the remainder begins with a digit. A
    /// leading sign is therefore not a small negative threshold; it is no
    /// threshold at all.
    fn refuses_a_suffix_that_does_not_begin_with_a_digit() {
        for name in [
            &b"A_-3\0"[..],
            &b"A_+3\0"[..],
            &b"A_MAIN\0"[..],
            &b"A_\0"[..],
        ] {
            let bytes = header(name, 0, 0, FLAG_NAME_SUFFIX);
            let suffix = parse_block(&bytes, 0)
                .unwrap()
                .name_suffix()
                .expect("the rule is enabled and the name has an underscore");
            assert_eq!(suffix.chain_threshold, None, "{name:?}");
        }
    }

    /// The split is at the *first* underscore, so a second one stays inside the
    /// suffix text and takes the conversion with it.
    fn splits_at_the_first_underscore_only() {
        let bytes = header(b"A_1_2\0", 0, 0, FLAG_NAME_SUFFIX);
        let suffix = parse_block(&bytes, 0).unwrap().name_suffix().unwrap();
        assert_eq!(suffix.stem, "A");
        assert_eq!(suffix.suffix_text, "1_2");
        assert_eq!(suffix.chain_threshold, None);
    }

    fn reports_no_suffix_for_a_name_without_an_underscore() {
        let bytes = header(b"ARM12\0", 0, 0, FLAG_NAME_SUFFIX);
        assert!(parse_block(&bytes, 0).unwrap().name_suffix().is_none());
    }

    fn only_masked_values_one_and_two_select_a_mode() {
        for (flags, expected) in [
            (0_u16, BlockMode::Neither),
            (1, BlockMode::Selector1),
            (2, BlockMode::Selector2),
            (3, BlockMode::Neither),
            (FLAG_NAME_SUFFIX | 1, BlockMode::Selector1),
            (FLAG_LINKAGE_VERTEX | 2, BlockMode::Selector2),
        ] {
            let bytes = header(b"MODE\0", 0, 0, flags);
            let block = parse_block(&bytes, 0).unwrap();
            assert_eq!(block.mode(), expected, "flags {flags:#06x}");
            assert_eq!(block.mode_selector(), flags & BLOCK_MODE_MASK);
        }
    }

    /// **The tests' audit, 2026-12-09: 8 tests folded into one table** of
    /// independent rows (the facts of a block header's name, suffix and mode). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_block_name_and_mode_read_as_these_rows_say() {
        run_rows(&[
            (
                "a_leading_0x80_does_not_negate_the_name",
                a_leading_0x80_does_not_negate_the_name,
            ),
            (
                "a_negated_name_decodes_back_to_its_plain_text",
                a_negated_name_decodes_back_to_its_plain_text,
            ),
            (
                "the_suffix_rule_is_gated_by_its_flag",
                the_suffix_rule_is_gated_by_its_flag,
            ),
            (
                "converts_the_suffix_to_a_chain_key",
                converts_the_suffix_to_a_chain_key,
            ),
            (
                "refuses_a_suffix_that_does_not_begin_with_a_digit",
                refuses_a_suffix_that_does_not_begin_with_a_digit,
            ),
            (
                "splits_at_the_first_underscore_only",
                splits_at_the_first_underscore_only,
            ),
            (
                "reports_no_suffix_for_a_name_without_an_underscore",
                reports_no_suffix_for_a_name_without_an_underscore,
            ),
            (
                "only_masked_values_one_and_two_select_a_mode",
                only_masked_values_one_and_two_select_a_mode,
            ),
        ]);
    }

    fn the_channel_is_the_low_byte_in_every_dispatch_class() {
        // A mid-nibble of 2 leaves bit 8 clear, which is what makes the correct
        // eight-bit mask and the tempting nine-bit mask give different answers.
        for nibble in [0x0_u16, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0x8, 0x9] {
            let word = SurfaceWord::new((nibble << 12) | 0x02a5);
            assert_eq!(word.class_nibble(), nibble as u8, "class {nibble:#x}");
            assert_eq!(word.class_field(), nibble << 12);
            assert_eq!(word.class(), SurfaceClass::from_nibble(nibble as u8));
            assert_eq!(word.mid_nibble(), 2);
            assert_eq!(word.channel(), 0xa5, "class {nibble:#x}");
            assert_eq!(word.biased_channel(), 0x01a5);
            // The nine-bit reading is the trap this test exists to catch: it
            // folds bit 8, which belongs to the mid-nibble, into the index.
            assert_ne!(word.biased_channel(), word.raw() & 0x01ff);
            assert_eq!(word.indirect(), nibble >= 0x8);
        }
    }

    fn every_channel_byte_biases_into_the_upper_half_of_the_table() {
        for channel in 0..=u8::MAX {
            let word = SurfaceWord::new(0x5000 | u16::from(channel));
            assert_eq!(word.channel(), channel);
            let biased = word.biased_channel();
            assert_eq!(biased, u16::from(channel) + TEXTURE_CHANNEL_BIAS);
            assert!(
                (TEXTURE_CHANNEL_BIAS..TEXTURE_CHANNEL_TABLE_LEN).contains(&biased),
                "channel {channel} biased to {biased}"
            );
        }
        assert_eq!(SurfaceWord::new(0x5000).biased_channel(), 256);
        assert_eq!(SurfaceWord::new(0x50ff).biased_channel(), 511);
    }

    fn the_class_three_split_disagrees_with_the_class_five_split() {
        let word = SurfaceWord::new(0x35a3);
        assert_eq!(word.class(), SurfaceClass::Class3);
        assert_eq!(word.class3_selector(), 3);
        assert!(word.class3_selector_accepted());
        assert_eq!(word.class3_index(), 0x5a);

        // Reusing the textured split on this word yields 0xA3, and biasing it
        // yields 0x1A3. Both differ from the class-3 index, so a decoder that
        // reuses the class-5 split fails here instead of succeeding quietly.
        assert_eq!(word.channel(), 0xa3);
        assert_ne!(word.class3_index(), u16::from(word.channel()));
        assert_ne!(word.class3_index(), word.biased_channel());

        // The gate accepts only two selector values.
        assert!(SurfaceWord::new(0x35a0).class3_selector_accepted());
        for rejected in [1_u16, 2, 4, 5, 0xf] {
            let word = SurfaceWord::new(0x3500 | rejected);
            assert!(
                !word.class3_selector_accepted(),
                "selector {rejected:#x} must be rejected"
            );
        }
        assert_eq!(CLASS3_ACCEPTED_SELECTORS, [0, 3]);
    }

    fn the_class_enumeration_covers_all_sixteen_nibbles() {
        for nibble in 0..=0x0f_u8 {
            let class = SurfaceClass::from_nibble(nibble);
            assert_eq!(class.nibble(), nibble);
            assert_eq!(class.class_field(), u16::from(nibble) << 12);
            assert_eq!(SurfaceWord::new(class.class_field()).class(), class);
            assert_eq!(class.observed_in_shipped_faces(), nibble <= 0x7);
        }
        // Only the low four bits select; a wider value cannot escape the set.
        assert_eq!(SurfaceClass::from_nibble(0xff), SurfaceClass::ClassF);
    }

    fn the_pass_through_classes_keep_their_low_twelve_bits() {
        for (raw, expected_class) in [
            (0x8abc_u16, SurfaceClass::Class8),
            (0x9abc, SurfaceClass::Class9),
        ] {
            let word = SurfaceWord::new(raw);
            assert_eq!(word.class(), expected_class);
            assert_eq!(word.class89_field(), 0x0abc);
            // Bit 0x8000 is set for both, because it is the class nibble's top
            // bit rather than a separate selector.
            assert!(word.indirect());
            assert!(!word.class().observed_in_shipped_faces());
        }
        assert!(!SurfaceWord::new(0x7fff).indirect());
    }

    fn the_dead_load_time_substitution_index_clears_only_the_top_bit() {
        assert_eq!(SurfaceWord::new(0x8abc).load_substitution_index(), 0x0abc);
        assert_eq!(SurfaceWord::new(0x9abc).load_substitution_index(), 0x1abc);
        assert_eq!(SurfaceWord::new(0x0abc).load_substitution_index(), 0x0abc);
        assert_eq!(LOAD_SUBSTITUTION_MASK, !SURFACE_INDIRECTION_BIT);
    }

    fn a_parsed_face_exposes_its_surface_word_raw_and_decoded() {
        let mut bytes = header(b"SURF\0", 1, 1, 0);
        bytes.extend_from_slice(&vertex(1, 2, 3, 0, 0));
        bytes.extend_from_slice(&face(0x6042, 3, &[0, 1, 2, 0]));
        let block = parse_block(&bytes, 0).unwrap();
        let face = &block.faces[0];
        assert_eq!(face.surface_word, 0x6042);

        let surface = face.surface();
        assert_eq!(surface.raw(), 0x6042);
        assert_eq!(surface.class(), SurfaceClass::Class6);
        assert_eq!(surface.mid_nibble(), 0);
        assert_eq!(surface.channel(), 0x42);
        assert_eq!(surface.biased_channel(), 0x142);
        assert!(!surface.indirect());
        assert!(!face.surface_indirection_bit_set());
    }

    /// **The tests' audit, 2026-12-09: 7 tests folded into one table** of
    /// independent rows (the facts of a `SurfaceWord`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_surface_word_reads_as_these_rows_say() {
        run_rows(&[
            (
                "the_channel_is_the_low_byte_in_every_dispatch_class",
                the_channel_is_the_low_byte_in_every_dispatch_class,
            ),
            (
                "every_channel_byte_biases_into_the_upper_half_of_the_table",
                every_channel_byte_biases_into_the_upper_half_of_the_table,
            ),
            (
                "the_class_three_split_disagrees_with_the_class_five_split",
                the_class_three_split_disagrees_with_the_class_five_split,
            ),
            (
                "the_class_enumeration_covers_all_sixteen_nibbles",
                the_class_enumeration_covers_all_sixteen_nibbles,
            ),
            (
                "the_pass_through_classes_keep_their_low_twelve_bits",
                the_pass_through_classes_keep_their_low_twelve_bits,
            ),
            (
                "the_dead_load_time_substitution_index_clears_only_the_top_bit",
                the_dead_load_time_substitution_index_clears_only_the_top_bit,
            ),
            (
                "a_parsed_face_exposes_its_surface_word_raw_and_decoded",
                a_parsed_face_exposes_its_surface_word_raw_and_decoded,
            ),
        ]);
    }
}
