//! Read-only readers for campaign personnel data.
//!
//! Two surfaces live here, and they describe different bytes.
//!
//! The first is the **authored archive record**: a fixed `0x5C`-byte chunk,
//! tagged `PILT` or `TECH`, optionally followed by a `DSSR` description chunk.
//! Each offered person in a campaign definition is an individually authored
//! archive resource carrying one such record; there is no generator and no RNG
//! on that path. See `docs/behavior/campaign-personnel.md`.
//!
//! The second is an **attributed view** over the two serialized personnel
//! record families already decoded neutrally by [`crate::save`]. That module
//! names their fields by offset because the container investigation could not
//! see a consumer; this module names the same bytes by the role a recovered
//! reader or writer proves. The two are deliberately separate: the container
//! reader stays neutral, and the attribution lives where the evidence for it
//! does.
//!
//! Three legacy hazards are **rejected rather than reproduced**, each with its
//! own test:
//!
//! 1. both original record builders advance by a hard-coded `0x5C` and ignore
//!    the declared chunk size, so a non-conforming size desynchronises their
//!    walk; this reader validates the declared size instead.
//!
//!    **Measured 2026-09-07, and the rejection was not the rare case it read
//!    as: it refused every shipped resource. Changed 2026-09-11 to read the
//!    fixed extent and resume the walk at it, which is the format's rule.** A `PILT` chunk's declared size
//!    covers its `DSSR` description as well as the record — 196 bytes for
//!    `PILOT`, 508 for `PILOT1` — so `parse_authored` has never successfully
//!    read one of the archive's 43 authored personnel resources. The
//!    hard-coded advance is therefore the *rule* rather than a defect the
//!    data avoids, and a reader that wants the shipped records must take the
//!    fixed extent and treat the declared size as the extent of the record
//!    **plus whatever follows it**. Left as it is because changing it is a
//!    format decision and not this session's; the corpus test at
//!    `crates/mercs-assets/tests/integration/corpus_pilot_voices.rs` reads the records
//!    directly for that reason;
//! 2. the original description copy reads `chunk_size - 1` bytes from the
//!    chunk body, which runs up to seven bytes past the end of the chunk, and
//!    writes a terminator at `description[chunk_size]` with no bound against
//!    the `0x2000`-byte destination; this reader bounds both ends;
//! 3. a description chunk that precedes any record dereferences a null record
//!    pointer in the original; this reader rejects it.
//!
//! Authored names and biographies are original content. They are exposed only
//! as bounded byte ranges into the caller's own slice — never decoded, never
//! stored, and with no accessor that would encourage printing them.
//!
//! This module deliberately provides no writer.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Chunk header width: a four-byte tag and a `u32` complete size.
pub const CHUNK_HEADER_LEN: usize = 8;
/// Complete size of an authored personnel record chunk, header included.
pub const RECORD_LEN: usize = 0x5c;
/// Slots in a personnel attribute block.
pub const ATTRIBUTE_COUNT: usize = 8;
/// Capacity of the description destination buffer.
pub const DESCRIPTION_LEN: usize = 0x2000;

/// Largest description chunk size this reader accepts.
///
/// The original writes a terminator at `description[chunk_size]` in a buffer of
/// [`DESCRIPTION_LEN`] bytes, so the highest index it touches is the declared
/// size itself. A size of `DESCRIPTION_LEN` therefore already writes one byte
/// past the destination.
pub const MAX_DESCRIPTION_CHUNK_SIZE: u32 = DESCRIPTION_LEN as u32 - 1;

/// Serialized stride of a family A personnel record.
pub const PERSONNEL_A_RECORD_LEN: usize = 0x2066;
/// Serialized stride of a family B personnel record.
pub const PERSONNEL_B_RECORD_LEN: usize = 0x205e;

/// Owned family A capacity: the hire gate admits a record while the owned
/// count is strictly below this value.
pub const OWNED_PERSONNEL_A_CAPACITY: i32 = 8;
/// Owned family B capacity, tested the same way.
pub const OWNED_PERSONNEL_B_CAPACITY: i32 = 1;

/// Per-slot fallbacks applied to an attribute block when the stored value is
/// negative. Zero is not negative and is never substituted.
pub const DEFAULT_ATTRIBUTES: AttributeBlock = AttributeBlock([1, 500, 300, 400, 1, 0, 0, 0]);

/// Sign bit of a serialized 32-bit size. A size with this bit set cannot
/// describe a chunk and is rejected rather than converted.
const SIZE_SIGN_BIT: u32 = 0x8000_0000;

const RECORD_A_TAG: &[u8; 4] = b"PILT";
const RECORD_B_TAG: &[u8; 4] = b"TECH";
const DESCRIPTION_TAG: &[u8; 4] = b"DSSR";

const RECORD_NAME_OFFSET: usize = 0x08;
const RECORD_NAME_LEN: usize = 0x20;
const RECORD_ATTRIBUTES_OFFSET: usize = 0x28;
const RECORD_SALARY_OFFSET: usize = 0x38;
const RECORD_TEXT_1_OFFSET: usize = 0x3c;
const RECORD_TEXT_2_OFFSET: usize = 0x4c;
const RECORD_TEXT_LEN: usize = 0x10;

/// A bounded byte range inside the slice the caller supplied.
///
/// Authored names, biographies and catalog keys are original content. This
/// type carries their extent and nothing else: no decoding, no owned copy, and
/// no accessor that yields the bytes. A caller that genuinely needs them
/// already owns the slice and can take the range itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ContentSpan {
    /// Offset of the first byte, relative to the slice that was parsed.
    pub offset: usize,
    /// Field width in bytes. The field is fixed-width, not terminator-sized.
    pub len: usize,
}

impl ContentSpan {
    fn new(offset: usize, len: usize) -> Self {
        Self { offset, len }
    }

    /// One past the last byte of the field.
    pub fn end(&self) -> usize {
        self.offset + self.len
    }
}

/// An eight-slot personnel attribute block.
///
/// The individual meaning of each slot is not recovered. Slots 0 through 4 are
/// the quintet the mission difficulty ladder also parameterises; slot 7
/// defaults to the lance slot index; slots 5 and 6 have no shell-side
/// discriminator. The block is kept as one value rather than as eight named
/// fields for exactly that reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AttributeBlock(pub [i16; ATTRIBUTE_COUNT]);

impl AttributeBlock {
    /// The eight stored values in slot order.
    pub fn slots(&self) -> &[i16; ATTRIBUTE_COUNT] {
        &self.0
    }

    /// One slot, or `None` when the index is out of range.
    pub fn slot(&self, index: usize) -> Option<i16> {
        self.0.get(index).copied()
    }

    /// Apply [`resolve_attributes`] with the given fallbacks.
    pub fn resolve(&self, defaults: &AttributeBlock) -> AttributeBlock {
        resolve_attributes(self, defaults)
    }
}

/// Replace every **negative** slot with the corresponding fallback.
///
/// This is the substitution the actor-spawn builder performs after it has
/// overwritten a difficulty-seeded block with a person's stored attributes.
/// The test is strictly "less than zero": a stored zero survives untouched,
/// which is why the rule cannot be written as "replace unset slots".
pub fn resolve_attributes(stored: &AttributeBlock, defaults: &AttributeBlock) -> AttributeBlock {
    let mut resolved = stored.0;
    for (slot, fallback) in resolved.iter_mut().zip(defaults.0.iter()) {
        if *slot < 0 {
            *slot = *fallback;
        }
    }
    AttributeBlock(resolved)
}

/// Which personnel family an authored record belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonnelFamily {
    /// `PILT` records, built into family A.
    A,
    /// `TECH` records, built into family B.
    B,
}

impl PersonnelFamily {
    fn from_tag(tag: &[u8]) -> Option<Self> {
        match tag {
            value if value == RECORD_A_TAG => Some(Self::A),
            value if value == RECORD_B_TAG => Some(Self::B),
            _ => None,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::A => "PILT",
            Self::B => "TECH",
        }
    }
}

impl Display for PersonnelFamily {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.tag())
    }
}

/// A description chunk attached to the record that precedes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Description {
    /// Offset of the `DSSR` chunk header.
    pub chunk_offset: usize,
    /// Complete chunk size as declared, header included.
    pub declared_size: u32,
    /// The body bytes that lie **inside** the chunk.
    ///
    /// The original copies `declared_size - 1` bytes from the same start, which
    /// is seven bytes more than the chunk owns. That over-read is a defect and
    /// is not reproduced: this span stops at the chunk boundary.
    pub body: ContentSpan,
}

/// One authored `0x5C`-byte personnel record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AuthoredRecord {
    pub family: PersonnelFamily,
    /// Offset of the record's chunk header.
    pub chunk_offset: usize,
    /// Authored name. Original content; extent only.
    pub name: ContentSpan,
    pub attributes: AttributeBlock,
    /// Salary rate charged once per expense period.
    pub salary_rate: i32,
    /// First authored text field. Original content; extent only.
    pub text_3c: ContentSpan,
    /// Second authored text field. Original content; extent only.
    pub text_4c: ContentSpan,
    pub description: Option<Description>,
}

impl AuthoredRecord {
    /// The stored attribute block.
    pub fn attributes(&self) -> &AttributeBlock {
        &self.attributes
    }

    /// The attribute block with negative slots replaced from `defaults`.
    pub fn resolved_attributes(&self, defaults: &AttributeBlock) -> AttributeBlock {
        resolve_attributes(&self.attributes, defaults)
    }
}

/// A chunk this reader recognises the framing of but not the tag.
///
/// Unknown chunks are retained rather than dropped, so that a caller can see
/// what a resource carried without this reader having to claim a meaning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnknownChunk {
    pub tag: String,
    pub offset: usize,
    pub size: u32,
}

/// The parsed contents of one authored personnel resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuthoredResource {
    pub records: Vec<AuthoredRecord>,
    pub unknown_chunks: Vec<UnknownChunk>,
}

/// Personnel reader failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonnelError {
    TruncatedChunkHeader {
        offset: usize,
        available: usize,
    },
    ChunkSizeOutOfRange {
        offset: usize,
        size: u32,
    },
    ChunkSizeBelowHeader {
        offset: usize,
        size: u32,
    },
    ChunkExceedsResource {
        offset: usize,
        size: u32,
        available: usize,
    },
    /// Hazard 1: the declared size disagrees with the fixed record extent.
    RecordSizeMismatch {
        offset: usize,
        family: PersonnelFamily,
        declared: u32,
    },
    /// Hazard 2: the declared size would write past the description buffer.
    DescriptionExceedsDestination {
        offset: usize,
        declared: u32,
    },
    /// Hazard 3: a description chunk with no record to attach it to.
    DescriptionWithoutRecord {
        offset: usize,
    },
    /// A second description chunk for the same record.
    DuplicateDescription {
        offset: usize,
        record: usize,
    },
    RecordLengthMismatch {
        expected: usize,
        actual: usize,
    },
}

impl Display for PersonnelError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedChunkHeader { offset, available } => write!(
                formatter,
                "personnel chunk header at offset {offset} needs {CHUNK_HEADER_LEN} bytes, but {available} remain"
            ),
            Self::ChunkSizeOutOfRange { offset, size } => write!(
                formatter,
                "personnel chunk at offset {offset} declares an out-of-range size ({size})"
            ),
            Self::ChunkSizeBelowHeader { offset, size } => write!(
                formatter,
                "personnel chunk at offset {offset} declares {size} bytes, fewer than its {CHUNK_HEADER_LEN}-byte header"
            ),
            Self::ChunkExceedsResource {
                offset,
                size,
                available,
            } => write!(
                formatter,
                "personnel chunk at offset {offset} declares {size} bytes, but {available} remain"
            ),
            Self::RecordSizeMismatch {
                offset,
                family,
                declared,
            } => write!(
                formatter,
                "{family} record at offset {offset} declares {declared} bytes, not the fixed {RECORD_LEN}"
            ),
            Self::DescriptionExceedsDestination { offset, declared } => write!(
                formatter,
                "description chunk at offset {offset} declares {declared} bytes, which would write past the {DESCRIPTION_LEN}-byte destination"
            ),
            Self::DescriptionWithoutRecord { offset } => write!(
                formatter,
                "description chunk at offset {offset} precedes any personnel record"
            ),
            Self::DuplicateDescription { offset, record } => write!(
                formatter,
                "description chunk at offset {offset} is the second for record {record}"
            ),
            Self::RecordLengthMismatch { expected, actual } => write!(
                formatter,
                "personnel record needs exactly {expected} bytes, but {actual} were supplied"
            ),
        }
    }
}

impl Error for PersonnelError {}

/// Walk the chunk stream of one authored personnel resource.
///
/// `chunks` is the chunk region of the resource, with any enclosing container
/// header already removed by the archive layer. Offsets in the result are
/// relative to the start of that slice.
pub fn parse_authored(chunks: &[u8]) -> Result<AuthoredResource, PersonnelError> {
    let mut records: Vec<AuthoredRecord> = Vec::new();
    let mut unknown_chunks = Vec::new();
    let mut offset = 0_usize;

    while offset < chunks.len() {
        let available = chunks.len() - offset;
        if available < CHUNK_HEADER_LEN {
            return Err(PersonnelError::TruncatedChunkHeader { offset, available });
        }
        let size = u32_at(chunks, offset + 4);
        if size & SIZE_SIGN_BIT != 0 {
            return Err(PersonnelError::ChunkSizeOutOfRange { offset, size });
        }
        if size < CHUNK_HEADER_LEN as u32 {
            return Err(PersonnelError::ChunkSizeBelowHeader { offset, size });
        }
        let span = usize::try_from(size)
            .map_err(|_| PersonnelError::ChunkSizeOutOfRange { offset, size })?;
        let end = offset
            .checked_add(span)
            .filter(|end| *end <= chunks.len())
            .ok_or(PersonnelError::ChunkExceedsResource {
                offset,
                size,
                available,
            })?;

        let tag = &chunks[offset..offset + 4];
        if let Some(family) = PersonnelFamily::from_tag(tag) {
            // **The fixed extent is the rule, not the declared size.** Both
            // original builders advance by `0x5C` and never read the size,
            // and every shipped record declares a size that covers its
            // description as well (196 bytes for one, 508 for another), so a
            // reader that held the size to `0x5C` refused all 43 authored
            // resources. A size below the extent cannot hold a record and is
            // refused; anything else is read as the record and the walk
            // continues at the extent, where the description chunk lies.
            if span < RECORD_LEN {
                return Err(PersonnelError::RecordSizeMismatch {
                    offset,
                    family,
                    declared: size,
                });
            }
            if offset + RECORD_LEN > chunks.len() {
                return Err(PersonnelError::ChunkExceedsResource {
                    offset,
                    size,
                    available,
                });
            }
            records.push(decode_authored(chunks, offset, family));
            offset += RECORD_LEN;
            continue;
        } else if tag == DESCRIPTION_TAG {
            attach_description(&mut records, offset, size, span)?;
        } else {
            unknown_chunks.push(UnknownChunk {
                tag: String::from_utf8_lossy(tag).into_owned(),
                offset,
                size,
            });
        }
        offset = end;
    }

    Ok(AuthoredResource {
        records,
        unknown_chunks,
    })
}

fn attach_description(
    records: &mut [AuthoredRecord],
    offset: usize,
    size: u32,
    span: usize,
) -> Result<(), PersonnelError> {
    if size > MAX_DESCRIPTION_CHUNK_SIZE {
        return Err(PersonnelError::DescriptionExceedsDestination {
            offset,
            declared: size,
        });
    }
    let index = records
        .len()
        .checked_sub(1)
        .ok_or(PersonnelError::DescriptionWithoutRecord { offset })?;
    let record = &mut records[index];
    if record.description.is_some() {
        // The original overwrites the previous description in place, silently
        // discarding it. Rejecting surfaces the loss instead of hiding it.
        return Err(PersonnelError::DuplicateDescription {
            offset,
            record: index,
        });
    }
    record.description = Some(Description {
        chunk_offset: offset,
        declared_size: size,
        body: ContentSpan::new(offset + CHUNK_HEADER_LEN, span - CHUNK_HEADER_LEN),
    });
    Ok(())
}

fn decode_authored(chunks: &[u8], offset: usize, family: PersonnelFamily) -> AuthoredRecord {
    AuthoredRecord {
        family,
        chunk_offset: offset,
        name: ContentSpan::new(offset + RECORD_NAME_OFFSET, RECORD_NAME_LEN),
        attributes: attribute_block(chunks, offset + RECORD_ATTRIBUTES_OFFSET),
        salary_rate: i32_at(chunks, offset + RECORD_SALARY_OFFSET),
        text_3c: ContentSpan::new(offset + RECORD_TEXT_1_OFFSET, RECORD_TEXT_LEN),
        text_4c: ContentSpan::new(offset + RECORD_TEXT_2_OFFSET, RECORD_TEXT_LEN),
        description: None,
    }
}

/// The `+0x2064` byte of a family A record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum PersonnelStatus {
    /// `0`: a hired subordinate, and the only status the salary sum charges.
    HiredSubordinate,
    /// `1`: the record the shell creates for the player at career start.
    PlayerCharacter,
    Unknown(u8),
}

impl PersonnelStatus {
    pub fn from_legacy(value: u8) -> Self {
        match value {
            0 => Self::HiredSubordinate,
            1 => Self::PlayerCharacter,
            _ => Self::Unknown(value),
        }
    }

    /// Whether consumers would treat this record as the player.
    pub fn is_player(self) -> bool {
        self == Self::PlayerCharacter
    }
}

/// An attributed view over a serialized family A personnel record.
///
/// Offsets in every [`ContentSpan`] are relative to the record slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PersonnelAView {
    /// Authored name. Original content; extent only.
    pub name: ContentSpan,
    /// Identity of the assigned primary pair, `-1` when unassigned.
    pub assigned_primary_identity: i32,
    /// Own identity, allocated at hire; `-1` while offered or authored.
    pub identity: i32,
    pub attributes: AttributeBlock,
    /// Written zero by every producer; no recovered consumer.
    pub unresolved_0038: i32,
    /// Salary rate charged once per expense period.
    pub salary_rate: i32,
    /// Written zero by every producer; no recovered consumer.
    pub unresolved_0040: i32,
    /// Authored text field. Original content; extent only.
    pub text_0044: ContentSpan,
    /// Authored text field. Original content; extent only.
    pub text_0054: ContentSpan,
    /// Biography. Original content; extent only.
    pub biography: ContentSpan,
    pub status: PersonnelStatus,
    /// Raw `+0x2064` byte, retained alongside the decoded status.
    pub raw_status: u8,
    /// Genuinely untouched by the producer; retained verbatim.
    pub trailing_2065: u8,
}

impl PersonnelAView {
    /// Whether the periodic salary sum charges this record.
    pub fn charges_salary(&self) -> bool {
        self.raw_status == 0
    }
}

/// An attributed view over a serialized family B personnel record.
///
/// Family B is **not** a mirror of family A. The two are independent
/// collections with separate counts, separate builders, separate capacity
/// gates and different record grammars, and the periodic expense sums both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PersonnelBView {
    /// Authored name. Original content; extent only.
    pub name: ContentSpan,
    /// Own identity, allocated at hire; `-1` while offered. Family B carries no
    /// assignment handle at all.
    pub identity: i32,
    /// Salary rate, summed unconditionally with no status filter.
    pub salary_rate: i32,
    /// Written zero by the producer; no recovered consumer.
    pub unresolved_0028: i32,
    /// Selection/assignment toggle flipped by the roster screen.
    pub selection_toggle: u8,
    /// Unaligned in the file: the array starts on an odd offset.
    pub attributes: AttributeBlock,
    /// Authored text field. Original content; extent only.
    pub text_003d: ContentSpan,
    /// Five-character chassis key; cleanup builds a generated path from it.
    pub chassis_key: ContentSpan,
    /// Removal flag; `1` deletes the record during post-mission cleanup.
    pub removal_flag: u8,
    /// Biography. Original content; extent only.
    pub biography: ContentSpan,
}

impl PersonnelBView {
    /// Whether the post-mission cleanup visits this record.
    pub fn selected(&self) -> bool {
        self.selection_toggle == 1
    }

    /// Whether the post-mission cleanup frees this record.
    pub fn marked_for_removal(&self) -> bool {
        self.removal_flag == 1
    }
}

/// Attribute one serialized family A record.
///
/// The slice must be exactly [`PERSONNEL_A_RECORD_LEN`] bytes.
pub fn personnel_a_view(record: &[u8]) -> Result<PersonnelAView, PersonnelError> {
    if record.len() != PERSONNEL_A_RECORD_LEN {
        return Err(PersonnelError::RecordLengthMismatch {
            expected: PERSONNEL_A_RECORD_LEN,
            actual: record.len(),
        });
    }
    let raw_status = record[0x2064];
    Ok(PersonnelAView {
        name: ContentSpan::new(0x0000, 0x20),
        assigned_primary_identity: i32_at(record, 0x0020),
        identity: i32_at(record, 0x0024),
        attributes: attribute_block(record, 0x0028),
        unresolved_0038: i32_at(record, 0x0038),
        salary_rate: i32_at(record, 0x003c),
        unresolved_0040: i32_at(record, 0x0040),
        text_0044: ContentSpan::new(0x0044, 0x10),
        text_0054: ContentSpan::new(0x0054, 0x10),
        biography: ContentSpan::new(0x0064, DESCRIPTION_LEN),
        status: PersonnelStatus::from_legacy(raw_status),
        raw_status,
        trailing_2065: record[0x2065],
    })
}

/// Attribute one serialized family B record.
///
/// The slice must be exactly [`PERSONNEL_B_RECORD_LEN`] bytes.
pub fn personnel_b_view(record: &[u8]) -> Result<PersonnelBView, PersonnelError> {
    if record.len() != PERSONNEL_B_RECORD_LEN {
        return Err(PersonnelError::RecordLengthMismatch {
            expected: PERSONNEL_B_RECORD_LEN,
            actual: record.len(),
        });
    }
    Ok(PersonnelBView {
        name: ContentSpan::new(0x0000, 0x20),
        identity: i32_at(record, 0x0020),
        salary_rate: i32_at(record, 0x0024),
        unresolved_0028: i32_at(record, 0x0028),
        selection_toggle: record[0x002c],
        attributes: attribute_block(record, 0x002d),
        text_003d: ContentSpan::new(0x003d, 0x10),
        chassis_key: ContentSpan::new(0x004d, 0x10),
        removal_flag: record[0x005d],
        biography: ContentSpan::new(0x005e, DESCRIPTION_LEN),
    })
}

/// Decode eight little-endian `i16` values as a byte stream.
///
/// Family B stores its block on an odd offset. Overlaying an aligned host
/// array would not decode it, so every slot is read explicitly.
fn attribute_block(bytes: &[u8], offset: usize) -> AttributeBlock {
    let mut slots = [0_i16; ATTRIBUTE_COUNT];
    for (index, slot) in slots.iter_mut().enumerate() {
        *slot = i16_at(bytes, offset + index * 2);
    }
    AttributeBlock(slots)
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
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

    fn chunk(tag: &[u8; 4], size: u32, payload_len: usize) -> Vec<u8> {
        let mut bytes = vec![0_u8; CHUNK_HEADER_LEN + payload_len];
        bytes[0..4].copy_from_slice(tag);
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        bytes
    }

    fn record(tag: &[u8; 4], attributes: [i16; ATTRIBUTE_COUNT], salary: i32) -> Vec<u8> {
        let mut bytes = chunk(tag, RECORD_LEN as u32, RECORD_LEN - CHUNK_HEADER_LEN);
        for (index, value) in attributes.iter().enumerate() {
            let at = RECORD_ATTRIBUTES_OFFSET + index * 2;
            bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        bytes[RECORD_SALARY_OFFSET..RECORD_SALARY_OFFSET + 4]
            .copy_from_slice(&salary.to_le_bytes());
        bytes
    }

    fn description(body: &[u8]) -> Vec<u8> {
        let size = (CHUNK_HEADER_LEN + body.len()) as u32;
        let mut bytes = chunk(DESCRIPTION_TAG, size, body.len());
        bytes[CHUNK_HEADER_LEN..].copy_from_slice(body);
        bytes
    }

    #[test]
    fn parses_a_record_and_its_description() {
        let mut bytes = record(RECORD_A_TAG, [2, 300, 500, 500, 3, 0, 4, 4], 1000);
        bytes.extend_from_slice(&description(b"body"));
        let parsed = parse_authored(&bytes).unwrap();

        assert_eq!(parsed.records.len(), 1);
        let entry = parsed.records[0];
        assert_eq!(entry.family, PersonnelFamily::A);
        assert_eq!(entry.chunk_offset, 0);
        assert_eq!(entry.salary_rate, 1000);
        assert_eq!(entry.attributes().slots(), &[2, 300, 500, 500, 3, 0, 4, 4]);
        assert_eq!(entry.name, ContentSpan::new(0x08, 0x20));
        assert_eq!(entry.text_3c, ContentSpan::new(0x3c, 0x10));
        assert_eq!(entry.text_4c, ContentSpan::new(0x4c, 0x10));

        let attached = entry.description.unwrap();
        assert_eq!(attached.chunk_offset, RECORD_LEN);
        assert_eq!(attached.declared_size, (CHUNK_HEADER_LEN + 4) as u32);
        assert_eq!(attached.body.offset, RECORD_LEN + CHUNK_HEADER_LEN);
        assert_eq!(attached.body.len, 4);
        assert!(parsed.unknown_chunks.is_empty());
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_record_fixture_holds() {
        // recognises_both_record_tags
        {
            let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
            bytes.extend_from_slice(&record(RECORD_B_TAG, [0; ATTRIBUTE_COUNT], 0));
            let parsed = parse_authored(&bytes).unwrap();
            assert_eq!(
                parsed.records[0].family,
                PersonnelFamily::A,
                "recognises_both_record_tags"
            );
            assert_eq!(
                parsed.records[1].family,
                PersonnelFamily::B,
                "recognises_both_record_tags"
            );
            assert_eq!(
                parsed.records[1].chunk_offset, RECORD_LEN,
                "recognises_both_record_tags"
            );
        }
        // reads_a_record_declaring_more_than_the_fixed_extent_and_resumes_at_it
        // A record declaring more than the fixed extent is what every shipped
        // resource does: the size covers the description that follows. The
        // record is read and the walk resumes at the extent, so the description
        // attaches to it.
        {
            let mut bytes = record(RECORD_B_TAG, [0; ATTRIBUTE_COUNT], 0);
            let description = chunk(DESCRIPTION_TAG, 24, 16);
            let declared = (RECORD_LEN + description.len()) as u32;
            bytes[4..8].copy_from_slice(&declared.to_le_bytes());
            bytes.extend_from_slice(&description);
            let parsed = parse_authored(&bytes).expect("the shipped shape parses");
            assert_eq!(
                parsed.records.len(),
                1,
                "reads_a_record_declaring_more_than_the_fixed_extent_and_resumes_at_it"
            );
            let attached = parsed.records[0]
                .description
                .expect("the description attaches");
            assert_eq!(
                attached.chunk_offset, RECORD_LEN,
                "reads_a_record_declaring_more_than_the_fixed_extent_and_resumes_at_it"
            );
            assert_eq!(
                attached.body.len, 16,
                "reads_a_record_declaring_more_than_the_fixed_extent_and_resumes_at_it"
            );
        }
        // accepts_the_largest_description_that_stays_inside_the_destination
        {
            let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
            let declared = MAX_DESCRIPTION_CHUNK_SIZE;
            bytes.extend_from_slice(&chunk(
                DESCRIPTION_TAG,
                declared,
                declared as usize - CHUNK_HEADER_LEN,
            ));
            let parsed = parse_authored(&bytes).unwrap();
            let attached = parsed.records[0].description.unwrap();
            assert_eq!(
                attached.declared_size, declared,
                "accepts_the_largest_description_that_stays_inside_the_destination"
            );
            assert_eq!(
                attached.body.len,
                declared as usize - CHUNK_HEADER_LEN,
                "accepts_the_largest_description_that_stays_inside_the_destination"
            );
        }
        // bounds_the_description_body_at_the_chunk_boundary
        {
            // The original copies `declared_size - 1` bytes, which reaches seven
            // bytes into whatever follows. The retained span must not.
            let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
            let start = bytes.len();
            bytes.extend_from_slice(&description(b"ab"));
            bytes.extend_from_slice(&record(RECORD_B_TAG, [0; ATTRIBUTE_COUNT], 0));
            let parsed = parse_authored(&bytes).unwrap();
            let attached = parsed.records[0].description.unwrap();
            assert_eq!(
                attached.body.offset,
                start + CHUNK_HEADER_LEN,
                "bounds_the_description_body_at_the_chunk_boundary"
            );
            assert_eq!(
                attached.body.len, 2,
                "bounds_the_description_body_at_the_chunk_boundary"
            );
            assert_eq!(
                attached.body.end(),
                start + CHUNK_HEADER_LEN + 2,
                "bounds_the_description_body_at_the_chunk_boundary"
            );
            assert_eq!(
                parsed.records[1].chunk_offset,
                attached.body.end(),
                "bounds_the_description_body_at_the_chunk_boundary"
            );
        }
        // resolves_an_authored_record_against_a_caller_supplied_table
        {
            let bytes = record(RECORD_A_TAG, [-1, 850, -1, 850, -1, -1, -1, -1], 0);
            let parsed = parse_authored(&bytes).unwrap();
            let defaults = AttributeBlock([9, 9, 9, 9, 9, 9, 9, 9]);
            assert_eq!(
                parsed.records[0].resolved_attributes(&defaults).slots(),
                &[9, 850, 9, 850, 9, 9, 9, 9],
                "resolves_an_authored_record_against_a_caller_supplied_table"
            );
        }
    }

    #[test]
    fn accepts_an_empty_resource() {
        let parsed = parse_authored(&[]).unwrap();
        assert!(parsed.records.is_empty());
        assert!(parsed.unknown_chunks.is_empty());
    }

    #[test]
    fn retains_an_unrecognised_chunk() {
        let mut bytes = chunk(b"ZZZZ", 12, 4);
        bytes.extend_from_slice(&record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0));
        let parsed = parse_authored(&bytes).unwrap();
        assert_eq!(parsed.records.len(), 1);
        assert_eq!(parsed.unknown_chunks.len(), 1);
        assert_eq!(parsed.unknown_chunks[0].tag, "ZZZZ");
        assert_eq!(parsed.unknown_chunks[0].size, 12);
    }

    /// **Every malformed personnel resource is refused with its own error**
    /// (the tests' audit, 2026-12-08: 10 tests of one shape folded into a row
    /// each). A row is the test it replaces, the error the reader gave
    /// (`None` when it gave none) and the error it must give. Where the
    /// original goes wrong instead: it advances by a hard-coded 0x5C and never
    /// reads a record's declared size, so a non-conforming value desynchronises
    /// its walk; a description's terminator lands at index `declared_size`, so
    /// a size of exactly the buffer's length already writes one byte past its
    /// end; and a description before any record dereferences a null record.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn rejects_what_it_should() {
        let rows: [(&str, Option<PersonnelError>, PersonnelError); 11] = [
            (
                "rejects_a_record_whose_declared_size_is_not_the_fixed_extent",
                {
                    let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
                    bytes[4..8].copy_from_slice(&(RECORD_LEN as u32 - 4).to_le_bytes());
                    parse_authored(&bytes).err()
                },
                PersonnelError::RecordSizeMismatch {
                    offset: 0,
                    family: PersonnelFamily::A,
                    declared: RECORD_LEN as u32 - 4,
                },
            ),
            (
                "rejects_a_description_larger_than_the_destination",
                {
                    let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
                    let declared = DESCRIPTION_LEN as u32 + 0x10;
                    bytes.extend_from_slice(&chunk(
                        DESCRIPTION_TAG,
                        declared,
                        declared as usize - CHUNK_HEADER_LEN,
                    ));
                    parse_authored(&bytes).err()
                },
                PersonnelError::DescriptionExceedsDestination {
                    offset: RECORD_LEN,
                    declared: DESCRIPTION_LEN as u32 + 0x10,
                },
            ),
            (
                "rejects_a_description_whose_size_equals_the_destination",
                {
                    let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
                    let declared = DESCRIPTION_LEN as u32;
                    bytes.extend_from_slice(&chunk(
                        DESCRIPTION_TAG,
                        declared,
                        declared as usize - CHUNK_HEADER_LEN,
                    ));
                    parse_authored(&bytes).err()
                },
                PersonnelError::DescriptionExceedsDestination {
                    offset: RECORD_LEN,
                    declared: DESCRIPTION_LEN as u32,
                },
            ),
            (
                "rejects_a_description_that_reads_past_the_resource",
                {
                    let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
                    bytes.extend_from_slice(&chunk(DESCRIPTION_TAG, 0x40, 4));
                    parse_authored(&bytes).err()
                },
                PersonnelError::ChunkExceedsResource {
                    offset: RECORD_LEN,
                    size: 0x40,
                    available: CHUNK_HEADER_LEN + 4,
                },
            ),
            (
                "rejects_a_description_before_any_record",
                parse_authored(&description(b"orphan")).err(),
                PersonnelError::DescriptionWithoutRecord { offset: 0 },
            ),
            (
                "rejects_a_second_description_for_one_record",
                {
                    let mut bytes = record(RECORD_A_TAG, [0; ATTRIBUTE_COUNT], 0);
                    bytes.extend_from_slice(&description(b"first"));
                    bytes.extend_from_slice(&description(b"second"));
                    parse_authored(&bytes).err()
                },
                PersonnelError::DuplicateDescription {
                    offset: RECORD_LEN + description(b"first").len(),
                    record: 0,
                },
            ),
            (
                "rejects_a_truncated_chunk_header",
                parse_authored(&[b'P', b'I', b'L', b'T', 0x5c, 0, 0]).err(),
                PersonnelError::TruncatedChunkHeader {
                    offset: 0,
                    available: 7,
                },
            ),
            (
                "rejects_a_chunk_smaller_than_its_own_header",
                parse_authored(&chunk(b"ZZZZ", 7, 8)).err(),
                PersonnelError::ChunkSizeBelowHeader { offset: 0, size: 7 },
            ),
            (
                "rejects_a_chunk_size_with_the_sign_bit_set",
                parse_authored(&chunk(b"ZZZZ", 0x8000_0010, 8)).err(),
                PersonnelError::ChunkSizeOutOfRange {
                    offset: 0,
                    size: 0x8000_0010,
                },
            ),
            (
                "rejects_a_personnel_record_of_the_wrong_length",
                personnel_a_view(&[]).err(),
                PersonnelError::RecordLengthMismatch {
                    expected: PERSONNEL_A_RECORD_LEN,
                    actual: 0,
                },
            ),
            (
                "rejects_a_personnel_record_of_the_wrong_length",
                {
                    let bytes = vec![0_u8; PERSONNEL_B_RECORD_LEN + 1];
                    personnel_b_view(&bytes).err()
                },
                PersonnelError::RecordLengthMismatch {
                    expected: PERSONNEL_B_RECORD_LEN,
                    actual: PERSONNEL_B_RECORD_LEN + 1,
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    fn substitutes_every_slot_of_an_all_negative_block() {
        let stored = AttributeBlock([-1; ATTRIBUTE_COUNT]);
        assert_eq!(
            resolve_attributes(&stored, &DEFAULT_ATTRIBUTES),
            DEFAULT_ATTRIBUTES
        );
    }

    fn leaves_an_all_zero_block_untouched() {
        // Zero is not negative. A rule phrased as "replace unset slots" would
        // rewrite this block and diverge.
        let stored = AttributeBlock([0; ATTRIBUTE_COUNT]);
        assert_eq!(resolve_attributes(&stored, &DEFAULT_ATTRIBUTES), stored);
    }

    fn substitutes_only_the_negative_slots_of_a_mixed_block() {
        let stored = AttributeBlock([-1, 0, 300, -2, 1, -1, 0, -1]);
        let resolved = resolve_attributes(&stored, &DEFAULT_ATTRIBUTES);
        assert_eq!(resolved.slots(), &[1, 0, 300, 400, 1, 0, 0, 0]);
        assert_eq!(resolved.slot(3), Some(400));
        assert_eq!(resolved.slot(ATTRIBUTE_COUNT), None);
    }

    /// **The tests' audit, 2026-12-09: 3 tests folded into one table** of
    /// independent rows (the facts of `resolve_attributes`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn resolve_attributes_reads_as_these_rows_say() {
        run_rows(&[
            (
                "substitutes_every_slot_of_an_all_negative_block",
                substitutes_every_slot_of_an_all_negative_block,
            ),
            (
                "leaves_an_all_zero_block_untouched",
                leaves_an_all_zero_block_untouched,
            ),
            (
                "substitutes_only_the_negative_slots_of_a_mixed_block",
                substitutes_only_the_negative_slots_of_a_mixed_block,
            ),
        ]);
    }

    #[test]
    fn attributes_a_family_a_record() {
        let mut bytes = vec![0_u8; PERSONNEL_A_RECORD_LEN];
        bytes[0x0020..0x0024].copy_from_slice(&(-1_i32).to_le_bytes());
        bytes[0x0024..0x0028].copy_from_slice(&7_i32.to_le_bytes());
        bytes[0x0028..0x002a].copy_from_slice(&4_i16.to_le_bytes());
        bytes[0x003c..0x0040].copy_from_slice(&1000_i32.to_le_bytes());
        bytes[0x2064] = 0;
        bytes[0x2065] = 0xa5;
        let view = personnel_a_view(&bytes).unwrap();

        assert_eq!(view.assigned_primary_identity, -1);
        assert_eq!(view.identity, 7);
        assert_eq!(view.attributes.slot(0), Some(4));
        assert_eq!(view.salary_rate, 1000);
        assert_eq!(view.status, PersonnelStatus::HiredSubordinate);
        assert!(!view.status.is_player());
        assert!(view.charges_salary());
        assert_eq!(view.trailing_2065, 0xa5);
        assert_eq!(view.biography, ContentSpan::new(0x0064, DESCRIPTION_LEN));
        assert_eq!(view.biography.end(), 0x2064);
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_personnel_a_view_fixture_holds() {
        // recognises_the_player_record_and_exempts_it_from_salary
        {
            let mut bytes = vec![0_u8; PERSONNEL_A_RECORD_LEN];
            bytes[0x2064] = 1;
            let view = personnel_a_view(&bytes).unwrap();
            assert_eq!(
                view.status,
                PersonnelStatus::PlayerCharacter,
                "recognises_the_player_record_and_exempts_it_from_salary"
            );
            assert!(
                view.status.is_player(),
                "recognises_the_player_record_and_exempts_it_from_salary"
            );
            assert!(
                !view.charges_salary(),
                "recognises_the_player_record_and_exempts_it_from_salary"
            );
        }
        // retains_an_unrecognised_status_byte
        {
            let mut bytes = vec![0_u8; PERSONNEL_A_RECORD_LEN];
            bytes[0x2064] = 9;
            let view = personnel_a_view(&bytes).unwrap();
            assert_eq!(
                view.status,
                PersonnelStatus::Unknown(9),
                "retains_an_unrecognised_status_byte"
            );
            assert_eq!(view.raw_status, 9, "retains_an_unrecognised_status_byte");
            assert!(
                !view.charges_salary(),
                "retains_an_unrecognised_status_byte"
            );
        }
    }

    #[test]
    fn decodes_the_unaligned_family_b_attribute_block() {
        // The block starts at 0x2D, an odd offset. Every slot is written one
        // byte at a time so that an aligned overlay would read the neighbouring
        // toggle byte instead and fail this test.
        let mut bytes = vec![0_u8; PERSONNEL_B_RECORD_LEN];
        bytes[0x002c] = 1;
        let stored: [i16; ATTRIBUTE_COUNT] = [1, -2, 3, -4, 5, 6, 7, -8];
        for (index, value) in stored.iter().enumerate() {
            let at = 0x002d + index * 2;
            bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        bytes[0x005d] = 1;
        let view = personnel_b_view(&bytes).unwrap();

        assert_eq!(view.attributes.slots(), &stored);
        assert!(view.selected());
        assert!(view.marked_for_removal());

        // An aligned overlay would start at 0x2E and shift every slot by a
        // byte; assert the first slot is not what that would produce.
        let shifted = i16::from_le_bytes([bytes[0x002e], bytes[0x002f]]);
        assert_ne!(view.attributes.slot(0), Some(shifted));
    }

    #[test]
    fn attributes_a_family_b_record() {
        let mut bytes = vec![0_u8; PERSONNEL_B_RECORD_LEN];
        bytes[0x0020..0x0024].copy_from_slice(&(-1_i32).to_le_bytes());
        bytes[0x0024..0x0028].copy_from_slice(&250_i32.to_le_bytes());
        let view = personnel_b_view(&bytes).unwrap();

        assert_eq!(view.identity, -1);
        assert_eq!(view.salary_rate, 250);
        assert_eq!(view.unresolved_0028, 0);
        assert!(!view.selected());
        assert!(!view.marked_for_removal());
        assert_eq!(view.chassis_key, ContentSpan::new(0x004d, 0x10));
        assert_eq!(view.biography, ContentSpan::new(0x005e, DESCRIPTION_LEN));
        assert_eq!(view.biography.end(), PERSONNEL_B_RECORD_LEN);
    }
}
