//! Read-only reader for the shell career save container.
//!
//! The container holds a fixed-size career record, an optional salvage
//! section, twelve fixed-stride record arrays governed by ten count fields,
//! and a four-byte trailer. See `docs/formats/save-shell-career.md` and
//! `docs/formats/salvage-mw2.md`.
//!
//! Field names stay neutral. Only offsets, strides, and sentinels are
//! established; transaction meaning is deliberately not asserted here.
//!
//! This module deliberately provides no writer. Byte-exact round tripping is
//! *not* claimed: fixed-width text fields are decoded up to their first
//! terminator and any residue behind that terminator is not retained. A round
//! trip would first need a writer and a demonstrating test.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Career record length, in bytes.
pub const CAREER_RECORD_LEN: usize = 0x2e63;
/// Primary record stride used by the ordinary reader.
pub const PRIMARY_RECORD_LEN: usize = 0x9d3;
/// Net stream consumption per primary record under the short-stride reader.
pub const PRIMARY_RECORD_SHORT_LEN: usize = 0x9d0;
/// Personnel family A record stride.
pub const PERSONNEL_A_RECORD_LEN: usize = 0x2066;
/// Personnel family B record stride.
pub const PERSONNEL_B_RECORD_LEN: usize = 0x205e;
/// Inventory record stride, shared by families X and Y.
pub const INVENTORY_RECORD_LEN: usize = 0x1a;
/// Salvage record stride in the standalone salvage grammar.
pub const SALVAGE_RECORD_LEN: usize = 0x453;
/// Trailer width, in bytes.
pub const TRAILER_LEN: usize = 4;

/// Career offset of the five owned list counts.
pub const OWNED_COUNTS_OFFSET: usize = 0x012e;
/// Career offset of the five offered list counts.
pub const OFFERED_COUNTS_OFFSET: usize = 0x0142;
/// Career offset of the salvage-section flag.
pub const SALVAGE_FLAG_OFFSET: usize = 0x0156;
/// Career offset of the monotonic identifier allocator.
pub const IDENTIFIER_COUNTER_OFFSET: usize = 0x015e;

/// Record offset of the primary-record identity used to pair arrays A and B.
pub const PRIMARY_IDENTITY_OFFSET: usize = 0x990;
/// Record offset of the primary-record field whose low two bits are meaningful.
pub const PRIMARY_FLAG_OFFSET: usize = 0x9cf;

const PRIMARY_CODE_COUNT: usize = 25;
const PRIMARY_PAIR_COUNT: usize = 14;
const PRIMARY_TABLE_ROWS: usize = 8;
const PRIMARY_TABLE_COLUMNS: usize = 12;
const PRIMARY_ENTRY_COUNT: usize = 78;
const PRIMARY_ENTRY_LEN: usize = 8;
const PRIMARY_LOCATION_COUNT: usize = 8;
const PRIMARY_LOCATION_LEN: usize = 0x12;
const PERSONNEL_SLOT_COUNT: usize = 8;
const PERSONNEL_DESCRIPTION_LEN: usize = 0x2000;

const SALVAGE_NAME_LEN: usize = 0x19;
const SALVAGE_LABEL_LEN: usize = 0x3a;
const SALVAGE_BLOCK_A_LEN: usize = 0x140;
const SALVAGE_BLOCK_B_LEN: usize = 0x140;
const SALVAGE_BLOCK_C_LEN: usize = 0x180;

/// Which primary-record stride the loader is using.
///
/// The original chooses between these two readers only after a short read in
/// the final section, and the choice then applies to all four primary loops.
/// This reader never switches on its own; the caller states the mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimaryStride {
    /// `0x9D3` bytes per record.
    Full,
    /// `0x9D0` bytes of net stream consumption per record.
    Short,
}

impl PrimaryStride {
    /// Bytes consumed from the stream by one primary record.
    pub fn record_len(self) -> usize {
        match self {
            Self::Full => PRIMARY_RECORD_LEN,
            Self::Short => PRIMARY_RECORD_SHORT_LEN,
        }
    }
}

/// One of the twelve record arrays, in serialized order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    OfferedPrimaryA,
    OfferedPrimaryB,
    OfferedPersonnelA,
    OfferedPersonnelB,
    OfferedInventoryX,
    OfferedInventoryY,
    OwnedPrimaryA,
    OwnedPrimaryB,
    OwnedPersonnelA,
    OwnedPersonnelB,
    OwnedInventoryX,
    OwnedInventoryY,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Self::OfferedPrimaryA => "offered primary A",
            Self::OfferedPrimaryB => "offered primary B",
            Self::OfferedPersonnelA => "offered personnel A",
            Self::OfferedPersonnelB => "offered personnel B",
            Self::OfferedInventoryX => "offered inventory X",
            Self::OfferedInventoryY => "offered inventory Y",
            Self::OwnedPrimaryA => "owned primary A",
            Self::OwnedPrimaryB => "owned primary B",
            Self::OwnedPersonnelA => "owned personnel A",
            Self::OwnedPersonnelB => "owned personnel B",
            Self::OwnedInventoryX => "owned inventory X",
            Self::OwnedInventoryY => "owned inventory Y",
        }
    }
}

impl Display for Section {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

/// Which half of the container an array belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Offered,
    Owned,
}

impl Display for Family {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Offered => "offered",
            Self::Owned => "owned",
        })
    }
}

/// The five count fields of one half of the container.
///
/// Each count sizes two written arrays, not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ListCounts {
    pub primary: i32,
    pub personnel_a: i32,
    pub personnel_b: i32,
    pub inventory_x: i32,
    pub inventory_y: i32,
}

impl ListCounts {
    fn decode(career: &[u8], offset: usize) -> Self {
        Self {
            primary: i32_at(career, offset),
            personnel_a: i32_at(career, offset + 4),
            personnel_b: i32_at(career, offset + 8),
            inventory_x: i32_at(career, offset + 12),
            inventory_y: i32_at(career, offset + 16),
        }
    }
}

/// Header scalars decoded from the career record.
///
/// The career record itself is retained verbatim in [`CareerSave`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CareerHeader {
    pub owned_counts: ListCounts,
    pub offered_counts: ListCounts,
    /// Raw flag value. The loader gates the salvage section on `== 1`.
    pub salvage_flag: i32,
    pub identifier_counter: i32,
}

impl CareerHeader {
    /// Whether the loader would read a salvage section for this record.
    pub fn salvage_present(&self) -> bool {
        self.salvage_flag == 1
    }
}

/// The optional salvage section carried inside the career save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SalvageSection {
    /// The `u32` that precedes the body.
    pub declared_length: u32,
    /// The body, retained verbatim.
    pub body: Vec<u8>,
}

impl SalvageSection {
    /// Optional parsed view of the body under the standalone salvage grammar.
    ///
    /// The body is meaningful on its own, so parsing it is a separate,
    /// fallible step rather than a precondition of loading the container.
    pub fn parsed(&self) -> Result<SalvageTable, SalvageError> {
        parse_salvage(&self.body)
    }
}

/// Standalone salvage file contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SalvageTable {
    pub records: Vec<SalvageRecord>,
}

/// One `0x453`-byte salvage record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SalvageRecord {
    pub name: Vec<u8>,
    pub label: Vec<u8>,
    pub block_a: Vec<u8>,
    pub block_b: Vec<u8>,
    pub block_c: Vec<u8>,
}

/// One entry of the fourteen-entry table at primary record `+0x2F0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PairEntry {
    /// `-1` marks an unused entry.
    pub first: i32,
    pub second: i32,
}

/// One `0x12`-byte location record inside a primary record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LocationRecord {
    pub value_00: i32,
    pub value_04: i32,
    pub value_08: i32,
    /// Populated only for location indices 1, 2 and 3; `-1` elsewhere.
    pub value_0c: i32,
    pub value_10: i16,
}

/// A `0x9D3`-stride primary record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrimaryRecord {
    pub text_000: String,
    pub text_100: String,
    pub scaled_value_200: i32,
    pub unknown_204: Vec<u8>,
    /// Twenty-five codes, `-1` terminated.
    pub code_array_28c: Vec<i32>,
    pub pair_table_2f0: Vec<PairEntry>,
    pub unknown_360: Vec<u8>,
    pub table_368: Vec<[u32; PRIMARY_TABLE_COLUMNS]>,
    pub table_4e8: Vec<[u32; PRIMARY_TABLE_COLUMNS]>,
    pub unknown_668: Vec<u8>,
    pub entry_table_670: Vec<[u8; PRIMARY_ENTRY_LEN]>,
    pub locations_8e0: Vec<LocationRecord>,
    pub unknown_970: Vec<u8>,
    pub unknown_974: Vec<u8>,
    pub scalar_988: i32,
    /// Cross-family handle; `-1` when unassigned.
    pub handle_98c: i32,
    /// Pairing key for arrays A and B.
    pub identity_990: i32,
    pub gate_994: i32,
    pub scalar_998: i32,
    pub text_99c: String,
    pub text_9a3: String,
    pub scalar_9c3: i32,
    pub scalar_9c7: i32,
    pub external_marker_9cb: u8,
    pub unknown_9cc: u8,
    pub scalar_9cd: u8,
    pub unknown_9ce: u8,
    /// The low two bits of the field at `+0x9CF`; only those bits are used.
    pub flags_9cf: u8,
    /// The full `u32` at `+0x9CF`, available only under the full stride.
    pub raw_9cf: Option<u32>,
}

/// Record *i* of array A paired with record *i* of array B.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrimaryPair {
    /// The shared identity at `+0x990`.
    pub identity: i32,
    pub a: PrimaryRecord,
    pub b: PrimaryRecord,
}

/// A `0x2066`-stride personnel record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PersonnelA {
    pub text_0000: String,
    /// `-1` when unassigned.
    pub assigned_primary_handle: i32,
    /// Own identity; authored records carry `-1`.
    pub identity_0024: i32,
    /// `-1` sentinels mark unused slots.
    pub slots_0028: [i16; PERSONNEL_SLOT_COUNT],
    pub scalar_0038: i32,
    pub scalar_003c: i32,
    pub scalar_0040: i32,
    pub text_0044: String,
    pub text_0054: String,
    pub description_0064: String,
    pub origin_flag_2064: u8,
    /// Never written by the producer; retained anyway.
    pub pad_2065: u8,
}

/// A `0x205E`-stride personnel record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PersonnelB {
    pub text_0000: String,
    /// The record's **own** identity, allocated from the career-wide counter
    /// when the record is hired; `-1` for as long as the record is only
    /// offered.
    ///
    /// It is deliberately *not* named after the field at the same offset in
    /// [`PersonnelA`], which genuinely does hold an assignment. Family B
    /// carries no assignment handle at all: no field in this record binds it to
    /// a primary record. Both values come from the same counter, so a reader
    /// that follows the parallel will occasionally resolve a real primary
    /// record and report a plausible, wrong association. See
    /// `docs/behavior/campaign-personnel.md`.
    pub identity_0020: i32,
    pub scalar_0024: i32,
    pub scalar_0028: i32,
    pub scalar_002c: u8,
    /// Unaligned in the file; decoded byte-wise.
    pub slots_002d: [i16; PERSONNEL_SLOT_COUNT],
    pub text_003d: String,
    pub text_004d: String,
    pub scalar_005d: u8,
    pub description_005e: String,
}

/// The `+0x08` byte of an inventory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum InventoryKind {
    Kind0,
    Kind1,
    Kind2,
    Unknown(u8),
}

impl InventoryKind {
    pub fn from_legacy(value: u8) -> Self {
        match value {
            0 => Self::Kind0,
            1 => Self::Kind1,
            2 => Self::Kind2,
            _ => Self::Unknown(value),
        }
    }
}

/// A `0x1A`-stride inventory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct InventoryRecord {
    pub catalog_index: i32,
    pub scalar_04: i32,
    pub kind: InventoryKind,
    /// Not padding: non-zero in most observed records.
    pub unknown_09: u8,
    pub scalar_0a: i32,
    pub scalar_0e: i32,
    pub scalar_12: i32,
    /// Reset to zero when a record moves from the offered half to the owned half.
    pub scalar_16: i32,
}

/// The six arrays of one half of the container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordFamilies {
    /// Arrays A and B zipped by identity.
    pub primary: Vec<PrimaryPair>,
    pub personnel_a: Vec<PersonnelA>,
    pub personnel_b: Vec<PersonnelB>,
    pub inventory_x: Vec<InventoryRecord>,
    pub inventory_y: Vec<InventoryRecord>,
}

/// A parsed career save container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CareerSave {
    pub stride: PrimaryStride,
    pub header: CareerHeader,
    /// The `0x2E63` career record, retained verbatim.
    pub career_record: Vec<u8>,
    pub salvage: Option<SalvageSection>,
    pub offered: RecordFamilies,
    pub owned: RecordFamilies,
    /// Preserved, never asserted. The producer emits `0x000000FF`.
    pub trailer: u32,
}

/// Container-level failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    TruncatedCareerRecord {
        actual: usize,
    },
    NegativeCount {
        section: Section,
        value: i32,
    },
    CountOverflow {
        section: Section,
        count: i32,
    },
    SizeOverflow,
    TruncatedSalvageLength {
        available: usize,
    },
    SalvageLengthExceedsFile {
        declared: u32,
        available: usize,
    },
    TrailingBytes {
        expected: usize,
        actual: usize,
    },
    TruncatedSection {
        section: Section,
        needed: usize,
        available: usize,
    },
    MissingTrailer {
        available: usize,
    },
    IdentityMismatch {
        family: Family,
        index: usize,
        a: i32,
        b: i32,
    },
}

impl Display for SaveError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedCareerRecord { actual } => write!(
                formatter,
                "career save has {actual} bytes, fewer than the {CAREER_RECORD_LEN}-byte career record"
            ),
            Self::NegativeCount { section, value } => {
                write!(formatter, "{section} count is negative ({value})")
            }
            Self::CountOverflow { section, count } => write!(
                formatter,
                "{section} count {count} overflows the container size arithmetic"
            ),
            Self::SizeOverflow => {
                write!(formatter, "career save size arithmetic overflows 32 bits")
            }
            Self::TruncatedSalvageLength { available } => write!(
                formatter,
                "salvage flag is set but only {available} bytes remain for its length word"
            ),
            Self::SalvageLengthExceedsFile {
                declared,
                available,
            } => write!(
                formatter,
                "salvage section declares {declared} bytes but only {available} remain"
            ),
            Self::TrailingBytes { expected, actual } => write!(
                formatter,
                "career save declares {expected} bytes but the file contains {actual}"
            ),
            Self::TruncatedSection {
                section,
                needed,
                available,
            } => write!(
                formatter,
                "{section} needs {needed} bytes but only {available} remain"
            ),
            Self::MissingTrailer { available } => write!(
                formatter,
                "career save has {available} bytes left, fewer than the {TRAILER_LEN}-byte trailer"
            ),
            Self::IdentityMismatch {
                family,
                index,
                a,
                b,
            } => write!(
                formatter,
                "{family} primary index {index} pairs identity {a} against {b}"
            ),
        }
    }
}

impl Error for SaveError {}

/// Salvage-grammar failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SalvageError {
    TruncatedCount {
        actual: usize,
    },
    NegativeRecordCount {
        value: i32,
    },
    RecordCountOverflow {
        count: i32,
    },
    SizeMismatch {
        declared_records: i32,
        expected: usize,
        actual: usize,
    },
}

impl Display for SalvageError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedCount { actual } => write!(
                formatter,
                "salvage body has {actual} bytes, too few for its record count"
            ),
            Self::NegativeRecordCount { value } => {
                write!(formatter, "salvage record count is negative ({value})")
            }
            Self::RecordCountOverflow { count } => write!(
                formatter,
                "salvage record count {count} overflows the size arithmetic"
            ),
            Self::SizeMismatch {
                declared_records,
                expected,
                actual,
            } => write!(
                formatter,
                "salvage declares {declared_records} records needing {expected} bytes, but the body has {actual}"
            ),
        }
    }
}

impl Error for SalvageError {}

/// Parse a career save under the ordinary `0x9D3` primary stride.
pub fn parse(bytes: &[u8]) -> Result<CareerSave, SaveError> {
    parse_with_stride(bytes, PrimaryStride::Full)
}

/// Parse a career save under an explicitly chosen primary stride.
///
/// The short stride is never selected automatically. The original only reaches
/// it after a short read in the final section, and reproducing that automatic
/// fallback would let a mis-strided file be accepted under the wrong model.
pub fn parse_with_stride(bytes: &[u8], stride: PrimaryStride) -> Result<CareerSave, SaveError> {
    if bytes.len() < CAREER_RECORD_LEN {
        return Err(SaveError::TruncatedCareerRecord {
            actual: bytes.len(),
        });
    }
    let career_record = &bytes[..CAREER_RECORD_LEN];
    let header = CareerHeader {
        owned_counts: ListCounts::decode(career_record, OWNED_COUNTS_OFFSET),
        offered_counts: ListCounts::decode(career_record, OFFERED_COUNTS_OFFSET),
        salvage_flag: i32_at(career_record, SALVAGE_FLAG_OFFSET),
        identifier_counter: i32_at(career_record, IDENTIFIER_COUNTER_OFFSET),
    };

    let mut cursor = Cursor::new(bytes, CAREER_RECORD_LEN);
    let salvage = read_salvage_section(&mut cursor, &header)?;

    let expected = expected_len(&header, salvage.as_ref(), stride)?;
    if expected < bytes.len() {
        return Err(SaveError::TrailingBytes {
            expected,
            actual: bytes.len(),
        });
    }

    let offered = read_family(&mut cursor, Family::Offered, &header.offered_counts, stride)?;
    let owned = read_family(&mut cursor, Family::Owned, &header.owned_counts, stride)?;

    if cursor.remaining() < TRAILER_LEN {
        return Err(SaveError::MissingTrailer {
            available: cursor.remaining(),
        });
    }
    let trailer = u32::from_le_bytes(
        cursor
            .take(TRAILER_LEN)
            .try_into()
            .expect("checked trailer width"),
    );

    Ok(CareerSave {
        stride,
        header,
        career_record: career_record.to_vec(),
        salvage,
        offered,
        owned,
        trailer,
    })
}

/// Parse a standalone salvage file, or the body of an in-file salvage section.
pub fn parse_salvage(bytes: &[u8]) -> Result<SalvageTable, SalvageError> {
    if bytes.len() < 4 {
        return Err(SalvageError::TruncatedCount {
            actual: bytes.len(),
        });
    }
    let declared_records = i32_at(bytes, 0);
    if declared_records < 0 {
        return Err(SalvageError::NegativeRecordCount {
            value: declared_records,
        });
    }
    let count = u32::try_from(declared_records).expect("checked non-negative");
    let body = (SALVAGE_RECORD_LEN as u32).checked_mul(count).ok_or(
        SalvageError::RecordCountOverflow {
            count: declared_records,
        },
    )?;
    let expected = 4_u32
        .checked_add(body)
        .ok_or(SalvageError::RecordCountOverflow {
            count: declared_records,
        })? as usize;
    if expected != bytes.len() {
        return Err(SalvageError::SizeMismatch {
            declared_records,
            expected,
            actual: bytes.len(),
        });
    }

    let records = bytes[4..]
        .chunks_exact(SALVAGE_RECORD_LEN)
        .map(|record| {
            let label = SALVAGE_NAME_LEN;
            let block_a = label + SALVAGE_LABEL_LEN;
            let block_b = block_a + SALVAGE_BLOCK_A_LEN;
            let block_c = block_b + SALVAGE_BLOCK_B_LEN;
            SalvageRecord {
                name: record[..label].to_vec(),
                label: record[label..block_a].to_vec(),
                block_a: record[block_a..block_b].to_vec(),
                block_b: record[block_b..block_c].to_vec(),
                block_c: record[block_c..block_c + SALVAGE_BLOCK_C_LEN].to_vec(),
            }
        })
        .collect();
    Ok(SalvageTable { records })
}

fn read_salvage_section(
    cursor: &mut Cursor<'_>,
    header: &CareerHeader,
) -> Result<Option<SalvageSection>, SaveError> {
    if !header.salvage_present() {
        return Ok(None);
    }
    if cursor.remaining() < 4 {
        return Err(SaveError::TruncatedSalvageLength {
            available: cursor.remaining(),
        });
    }
    let declared_length = u32::from_le_bytes(cursor.take(4).try_into().expect("checked width"));
    let available = cursor.remaining();
    let length = usize::try_from(declared_length).unwrap_or(usize::MAX);
    if length > available {
        return Err(SaveError::SalvageLengthExceedsFile {
            declared: declared_length,
            available,
        });
    }
    Ok(Some(SalvageSection {
        declared_length,
        body: cursor.take(length).to_vec(),
    }))
}

fn expected_len(
    header: &CareerHeader,
    salvage: Option<&SalvageSection>,
    stride: PrimaryStride,
) -> Result<usize, SaveError> {
    let mut total = CAREER_RECORD_LEN as u32;
    if let Some(section) = salvage {
        total = total
            .checked_add(4)
            .and_then(|value| value.checked_add(section.declared_length))
            .ok_or(SaveError::SizeOverflow)?;
    }
    for (section, count, record_len) in section_plan(header, stride) {
        total = total
            .checked_add(section_bytes(section, count, record_len)?)
            .ok_or(SaveError::SizeOverflow)?;
    }
    total = total
        .checked_add(TRAILER_LEN as u32)
        .ok_or(SaveError::SizeOverflow)?;
    Ok(total as usize)
}

/// The twelve arrays in serialized order, with the count that sizes each.
fn section_plan(header: &CareerHeader, stride: PrimaryStride) -> [(Section, i32, usize); 12] {
    let primary = stride.record_len();
    let offered = &header.offered_counts;
    let owned = &header.owned_counts;
    [
        (Section::OfferedPrimaryA, offered.primary, primary),
        (Section::OfferedPrimaryB, offered.primary, primary),
        (
            Section::OfferedPersonnelA,
            offered.personnel_a,
            PERSONNEL_A_RECORD_LEN,
        ),
        (
            Section::OfferedPersonnelB,
            offered.personnel_b,
            PERSONNEL_B_RECORD_LEN,
        ),
        (
            Section::OfferedInventoryX,
            offered.inventory_x,
            INVENTORY_RECORD_LEN,
        ),
        (
            Section::OfferedInventoryY,
            offered.inventory_y,
            INVENTORY_RECORD_LEN,
        ),
        (Section::OwnedPrimaryA, owned.primary, primary),
        (Section::OwnedPrimaryB, owned.primary, primary),
        (
            Section::OwnedPersonnelA,
            owned.personnel_a,
            PERSONNEL_A_RECORD_LEN,
        ),
        (
            Section::OwnedPersonnelB,
            owned.personnel_b,
            PERSONNEL_B_RECORD_LEN,
        ),
        (
            Section::OwnedInventoryX,
            owned.inventory_x,
            INVENTORY_RECORD_LEN,
        ),
        (
            Section::OwnedInventoryY,
            owned.inventory_y,
            INVENTORY_RECORD_LEN,
        ),
    ]
}

/// Byte size of one array.
///
/// The container is a 32-bit era format, so a region whose size does not fit in
/// a `u32` cannot describe a real file and is rejected rather than wrapped.
fn section_bytes(section: Section, count: i32, record_len: usize) -> Result<u32, SaveError> {
    if count < 0 {
        return Err(SaveError::NegativeCount {
            section,
            value: count,
        });
    }
    let count_u32 = u32::try_from(count).expect("checked non-negative");
    (record_len as u32)
        .checked_mul(count_u32)
        .ok_or(SaveError::CountOverflow { section, count })
}

fn read_family(
    cursor: &mut Cursor<'_>,
    family: Family,
    counts: &ListCounts,
    stride: PrimaryStride,
) -> Result<RecordFamilies, SaveError> {
    let (primary_a, primary_b, personnel_a, personnel_b, inventory_x, inventory_y) = match family {
        Family::Offered => (
            Section::OfferedPrimaryA,
            Section::OfferedPrimaryB,
            Section::OfferedPersonnelA,
            Section::OfferedPersonnelB,
            Section::OfferedInventoryX,
            Section::OfferedInventoryY,
        ),
        Family::Owned => (
            Section::OwnedPrimaryA,
            Section::OwnedPrimaryB,
            Section::OwnedPersonnelA,
            Section::OwnedPersonnelB,
            Section::OwnedInventoryX,
            Section::OwnedInventoryY,
        ),
    };

    let side_a = read_primaries(cursor, primary_a, counts.primary, stride)?;
    let side_b = read_primaries(cursor, primary_b, counts.primary, stride)?;
    let primary = pair_primaries(side_a, side_b, family)?;

    let personnel_a = take_section(
        cursor,
        personnel_a,
        counts.personnel_a,
        PERSONNEL_A_RECORD_LEN,
    )?
    .chunks_exact(PERSONNEL_A_RECORD_LEN)
    .map(decode_personnel_a)
    .collect();
    let personnel_b = take_section(
        cursor,
        personnel_b,
        counts.personnel_b,
        PERSONNEL_B_RECORD_LEN,
    )?
    .chunks_exact(PERSONNEL_B_RECORD_LEN)
    .map(decode_personnel_b)
    .collect();
    let inventory_x = take_section(
        cursor,
        inventory_x,
        counts.inventory_x,
        INVENTORY_RECORD_LEN,
    )?
    .chunks_exact(INVENTORY_RECORD_LEN)
    .map(decode_inventory)
    .collect();
    let inventory_y = take_section(
        cursor,
        inventory_y,
        counts.inventory_y,
        INVENTORY_RECORD_LEN,
    )?
    .chunks_exact(INVENTORY_RECORD_LEN)
    .map(decode_inventory)
    .collect();

    Ok(RecordFamilies {
        primary,
        personnel_a,
        personnel_b,
        inventory_x,
        inventory_y,
    })
}

fn read_primaries(
    cursor: &mut Cursor<'_>,
    section: Section,
    count: i32,
    stride: PrimaryStride,
) -> Result<Vec<PrimaryRecord>, SaveError> {
    let record_len = stride.record_len();
    Ok(take_section(cursor, section, count, record_len)?
        .chunks_exact(record_len)
        .map(|record| decode_primary(record, stride))
        .collect())
}

/// Zip arrays A and B, refusing to pair records whose identities disagree.
fn pair_primaries(
    side_a: Vec<PrimaryRecord>,
    side_b: Vec<PrimaryRecord>,
    family: Family,
) -> Result<Vec<PrimaryPair>, SaveError> {
    let mut pairs = Vec::with_capacity(side_a.len());
    for (index, (a, b)) in side_a.into_iter().zip(side_b).enumerate() {
        if a.identity_990 != b.identity_990 {
            return Err(SaveError::IdentityMismatch {
                family,
                index,
                a: a.identity_990,
                b: b.identity_990,
            });
        }
        pairs.push(PrimaryPair {
            identity: a.identity_990,
            a,
            b,
        });
    }
    Ok(pairs)
}

fn take_section<'a>(
    cursor: &mut Cursor<'a>,
    section: Section,
    count: i32,
    record_len: usize,
) -> Result<&'a [u8], SaveError> {
    let count = usize::try_from(count).expect("counts validated as non-negative");
    let needed = count
        .checked_mul(record_len)
        .ok_or(SaveError::CountOverflow {
            section,
            count: i32::try_from(count).unwrap_or(i32::MAX),
        })?;
    let available = cursor.remaining();
    if needed > available {
        return Err(SaveError::TruncatedSection {
            section,
            needed,
            available,
        });
    }
    Ok(cursor.take(needed))
}

fn decode_primary(record: &[u8], stride: PrimaryStride) -> PrimaryRecord {
    let mut code_array_28c = Vec::with_capacity(PRIMARY_CODE_COUNT);
    for index in 0..PRIMARY_CODE_COUNT {
        code_array_28c.push(i32_at(record, 0x28c + index * 4));
    }
    let mut pair_table_2f0 = Vec::with_capacity(PRIMARY_PAIR_COUNT);
    for index in 0..PRIMARY_PAIR_COUNT {
        let at = 0x2f0 + index * 8;
        pair_table_2f0.push(PairEntry {
            first: i32_at(record, at),
            second: i32_at(record, at + 4),
        });
    }
    let mut entry_table_670 = Vec::with_capacity(PRIMARY_ENTRY_COUNT);
    for index in 0..PRIMARY_ENTRY_COUNT {
        let at = 0x670 + index * PRIMARY_ENTRY_LEN;
        entry_table_670.push(
            record[at..at + PRIMARY_ENTRY_LEN]
                .try_into()
                .expect("checked entry width"),
        );
    }
    let mut locations_8e0 = Vec::with_capacity(PRIMARY_LOCATION_COUNT);
    for index in 0..PRIMARY_LOCATION_COUNT {
        let at = 0x8e0 + index * PRIMARY_LOCATION_LEN;
        locations_8e0.push(LocationRecord {
            value_00: i32_at(record, at),
            value_04: i32_at(record, at + 4),
            value_08: i32_at(record, at + 8),
            value_0c: i32_at(record, at + 12),
            value_10: i16_at(record, at + 16),
        });
    }
    let (flags_9cf, raw_9cf) = match stride {
        PrimaryStride::Full => {
            let raw = u32_at(record, PRIMARY_FLAG_OFFSET);
            ((raw & 3) as u8, Some(raw))
        }
        // The short-stride reader consumes only 0x9D0 bytes, so the wider
        // field is not available. Only its low two bits are ever used, and
        // they live in the last byte the record actually owns.
        PrimaryStride::Short => (record[PRIMARY_FLAG_OFFSET] & 3, None),
    };

    PrimaryRecord {
        text_000: bounded_text(&record[0x000..0x100]),
        text_100: bounded_text(&record[0x100..0x200]),
        scaled_value_200: i32_at(record, 0x200),
        unknown_204: record[0x204..0x28c].to_vec(),
        code_array_28c,
        pair_table_2f0,
        unknown_360: record[0x360..0x368].to_vec(),
        table_368: decode_table(record, 0x368),
        table_4e8: decode_table(record, 0x4e8),
        unknown_668: record[0x668..0x670].to_vec(),
        entry_table_670,
        locations_8e0,
        unknown_970: record[0x970..0x974].to_vec(),
        unknown_974: record[0x974..0x988].to_vec(),
        scalar_988: i32_at(record, 0x988),
        handle_98c: i32_at(record, 0x98c),
        identity_990: i32_at(record, PRIMARY_IDENTITY_OFFSET),
        gate_994: i32_at(record, 0x994),
        scalar_998: i32_at(record, 0x998),
        text_99c: bounded_text(&record[0x99c..0x9a3]),
        text_9a3: bounded_text(&record[0x9a3..0x9c3]),
        scalar_9c3: i32_at(record, 0x9c3),
        scalar_9c7: i32_at(record, 0x9c7),
        external_marker_9cb: record[0x9cb],
        unknown_9cc: record[0x9cc],
        scalar_9cd: record[0x9cd],
        unknown_9ce: record[0x9ce],
        flags_9cf,
        raw_9cf,
    }
}

fn decode_table(record: &[u8], offset: usize) -> Vec<[u32; PRIMARY_TABLE_COLUMNS]> {
    let mut rows = Vec::with_capacity(PRIMARY_TABLE_ROWS);
    for row in 0..PRIMARY_TABLE_ROWS {
        let mut values = [0_u32; PRIMARY_TABLE_COLUMNS];
        for (column, value) in values.iter_mut().enumerate() {
            *value = u32_at(record, offset + (row * PRIMARY_TABLE_COLUMNS + column) * 4);
        }
        rows.push(values);
    }
    rows
}

fn decode_personnel_a(record: &[u8]) -> PersonnelA {
    let mut slots_0028 = [0_i16; PERSONNEL_SLOT_COUNT];
    for (index, slot) in slots_0028.iter_mut().enumerate() {
        *slot = i16_at(record, 0x0028 + index * 2);
    }
    PersonnelA {
        text_0000: bounded_text(&record[0x0000..0x0020]),
        assigned_primary_handle: i32_at(record, 0x0020),
        identity_0024: i32_at(record, 0x0024),
        slots_0028,
        scalar_0038: i32_at(record, 0x0038),
        scalar_003c: i32_at(record, 0x003c),
        scalar_0040: i32_at(record, 0x0040),
        text_0044: bounded_text(&record[0x0044..0x0054]),
        text_0054: bounded_text(&record[0x0054..0x0064]),
        description_0064: bounded_text(&record[0x0064..0x0064 + PERSONNEL_DESCRIPTION_LEN]),
        origin_flag_2064: record[0x2064],
        pad_2065: record[0x2065],
    }
}

fn decode_personnel_b(record: &[u8]) -> PersonnelB {
    let mut slots_002d = [0_i16; PERSONNEL_SLOT_COUNT];
    for (index, slot) in slots_002d.iter_mut().enumerate() {
        *slot = i16_at(record, 0x002d + index * 2);
    }
    PersonnelB {
        text_0000: bounded_text(&record[0x0000..0x0020]),
        identity_0020: i32_at(record, 0x0020),
        scalar_0024: i32_at(record, 0x0024),
        scalar_0028: i32_at(record, 0x0028),
        scalar_002c: record[0x002c],
        slots_002d,
        text_003d: bounded_text(&record[0x003d..0x004d]),
        text_004d: bounded_text(&record[0x004d..0x005d]),
        scalar_005d: record[0x005d],
        description_005e: bounded_text(&record[0x005e..0x005e + PERSONNEL_DESCRIPTION_LEN]),
    }
}

fn decode_inventory(record: &[u8]) -> InventoryRecord {
    InventoryRecord {
        catalog_index: i32_at(record, 0x00),
        scalar_04: i32_at(record, 0x04),
        kind: InventoryKind::from_legacy(record[0x08]),
        unknown_09: record[0x09],
        scalar_0a: i32_at(record, 0x0a),
        scalar_0e: i32_at(record, 0x0e),
        scalar_12: i32_at(record, 0x12),
        scalar_16: i32_at(record, 0x16),
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], offset: usize) -> Self {
        Self { bytes, offset }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    /// Callers must check [`Cursor::remaining`] first.
    fn take(&mut self, len: usize) -> &'a [u8] {
        let slice = &self.bytes[self.offset..self.offset + len];
        self.offset += len;
        slice
    }
}

/// Decode a fixed-width text field, stopping at the field boundary when the
/// field carries no terminator.
fn bounded_text(field: &[u8]) -> String {
    let end = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).into_owned()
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

    const NO_COUNTS: [i32; 5] = [0; 5];

    fn career(offered: [i32; 5], owned: [i32; 5], salvage_flag: i32) -> Vec<u8> {
        let mut bytes = vec![0_u8; CAREER_RECORD_LEN];
        for (index, value) in owned.iter().enumerate() {
            let at = OWNED_COUNTS_OFFSET + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (index, value) in offered.iter().enumerate() {
            let at = OFFERED_COUNTS_OFFSET + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[SALVAGE_FLAG_OFFSET..SALVAGE_FLAG_OFFSET + 4]
            .copy_from_slice(&salvage_flag.to_le_bytes());
        bytes
    }

    fn assemble(
        career: &[u8],
        salvage: Option<&[u8]>,
        region: &[u8],
        trailer: Option<u32>,
    ) -> Vec<u8> {
        let mut bytes = career.to_vec();
        if let Some(body) = salvage {
            bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
            bytes.extend_from_slice(body);
        }
        bytes.extend_from_slice(region);
        if let Some(value) = trailer {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    fn primary(identity: i32, stride: PrimaryStride) -> Vec<u8> {
        let mut bytes = vec![0_u8; stride.record_len()];
        bytes[PRIMARY_IDENTITY_OFFSET..PRIMARY_IDENTITY_OFFSET + 4]
            .copy_from_slice(&identity.to_le_bytes());
        bytes
    }

    fn personnel_a() -> Vec<u8> {
        vec![0_u8; PERSONNEL_A_RECORD_LEN]
    }

    fn personnel_b() -> Vec<u8> {
        vec![0_u8; PERSONNEL_B_RECORD_LEN]
    }

    fn inventory(catalog_index: i32, kind: u8, unknown_09: u8) -> Vec<u8> {
        let mut bytes = vec![0_u8; INVENTORY_RECORD_LEN];
        bytes[0x00..0x04].copy_from_slice(&catalog_index.to_le_bytes());
        bytes[0x08] = kind;
        bytes[0x09] = unknown_09;
        bytes
    }

    fn salvage_body(records: usize) -> Vec<u8> {
        let mut bytes = (records as i32).to_le_bytes().to_vec();
        bytes.resize(4 + records * SALVAGE_RECORD_LEN, 0);
        bytes
    }

    fn minimum_file() -> Vec<u8> {
        assemble(&career(NO_COUNTS, NO_COUNTS, 0), None, &[], Some(0xff))
    }

    #[test]
    fn parses_the_minimum_legal_file() {
        let bytes = minimum_file();
        assert_eq!(bytes.len(), CAREER_RECORD_LEN + TRAILER_LEN);
        let save = parse(&bytes).unwrap();
        assert_eq!(save.stride, PrimaryStride::Full);
        assert_eq!(save.trailer, 0xff);
        assert!(save.salvage.is_none());
        assert!(save.offered.primary.is_empty());
        assert!(save.owned.inventory_y.is_empty());
    }

    #[test]
    fn retains_the_career_record_verbatim() {
        let mut record = career(NO_COUNTS, NO_COUNTS, 0);
        record[0x0002] = b'S';
        record[0x2e62] = 0x5a;
        let save = parse(&assemble(&record, None, &[], Some(0xff))).unwrap();
        assert_eq!(save.career_record, record);
        assert_eq!(save.career_record.len(), CAREER_RECORD_LEN);
    }

    #[test]
    fn parses_one_record_in_every_family() {
        let counts = [1, 1, 1, 1, 1];
        let mut region = Vec::new();
        region.extend_from_slice(&primary(0, PrimaryStride::Full));
        region.extend_from_slice(&primary(0, PrimaryStride::Full));
        region.extend_from_slice(&personnel_a());
        region.extend_from_slice(&personnel_b());
        region.extend_from_slice(&inventory(7, 1, 0));
        region.extend_from_slice(&inventory(8, 2, 0));
        region.extend_from_slice(&primary(1, PrimaryStride::Full));
        region.extend_from_slice(&primary(1, PrimaryStride::Full));
        region.extend_from_slice(&personnel_a());
        region.extend_from_slice(&personnel_b());
        region.extend_from_slice(&inventory(9, 0, 0));
        region.extend_from_slice(&inventory(10, 0, 0));

        let bytes = assemble(&career(counts, counts, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();
        assert_eq!(save.offered.primary.len(), 1);
        assert_eq!(save.offered.primary[0].identity, 0);
        assert_eq!(save.owned.primary[0].identity, 1);
        assert_eq!(save.offered.personnel_a.len(), 1);
        assert_eq!(save.offered.personnel_b.len(), 1);
        assert_eq!(save.offered.inventory_x[0].catalog_index, 7);
        assert_eq!(save.offered.inventory_y[0].catalog_index, 8);
        assert_eq!(save.owned.inventory_x[0].catalog_index, 9);
        assert_eq!(save.owned.inventory_y[0].catalog_index, 10);
    }

    /// **Every malformed save is refused with its own error** (the tests'
    /// audit, 2026-12-08: 15 tests of one shape folded into a row each): a
    /// career's rows, then a salvage file's. A row is the test it replaces,
    /// the error the reader gave (`None` when it gave none) and the error it
    /// must give.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn rejects_what_it_should() {
        let careers: [(&str, Option<SaveError>, SaveError); 11] = [
            (
                "rejects_a_truncated_career_record",
                {
                    let bytes = vec![0_u8; CAREER_RECORD_LEN - 1];
                    parse(&bytes).err()
                },
                SaveError::TruncatedCareerRecord {
                    actual: CAREER_RECORD_LEN - 1,
                },
            ),
            (
                "rejects_an_array_truncated_mid_record",
                {
                    let region = vec![0_u8; PERSONNEL_A_RECORD_LEN / 2];
                    let counts = [0, 1, 0, 0, 0];
                    parse(&assemble(
                        &career(counts, NO_COUNTS, 0),
                        None,
                        &region,
                        Some(0xff),
                    ))
                    .err()
                },
                SaveError::TruncatedSection {
                    section: Section::OfferedPersonnelA,
                    needed: PERSONNEL_A_RECORD_LEN,
                    available: PERSONNEL_A_RECORD_LEN / 2 + TRAILER_LEN,
                },
            ),
            (
                "rejects_a_count_that_overflows_the_stride_multiplication",
                {
                    let counts = [0x0080_0000, 0, 0, 0, 0];
                    parse(&assemble(
                        &career(counts, NO_COUNTS, 0),
                        None,
                        &[],
                        Some(0xff),
                    ))
                    .err()
                },
                SaveError::CountOverflow {
                    section: Section::OfferedPrimaryA,
                    count: 0x0080_0000,
                },
            ),
            (
                "rejects_counts_that_are_plausible_alone_but_overrun_together",
                {
                    let counts = [0, 0, 0, 10, 10];
                    let mut region = Vec::new();
                    for index in 0..10 {
                        region.extend_from_slice(&inventory(index, 0, 0));
                    }
                    parse(&assemble(
                        &career(counts, NO_COUNTS, 0),
                        None,
                        &region,
                        Some(0xff),
                    ))
                    .err()
                },
                SaveError::TruncatedSection {
                    section: Section::OfferedInventoryY,
                    needed: 10 * INVENTORY_RECORD_LEN,
                    available: TRAILER_LEN,
                },
            ),
            (
                "rejects_a_negative_count",
                {
                    let owned = [0, 0, -1, 0, 0];
                    parse(&assemble(
                        &career(NO_COUNTS, owned, 0),
                        None,
                        &[],
                        Some(0xff),
                    ))
                    .err()
                },
                SaveError::NegativeCount {
                    section: Section::OwnedPersonnelB,
                    value: -1,
                },
            ),
            (
                "rejects_a_missing_trailer",
                parse(&assemble(&career(NO_COUNTS, NO_COUNTS, 0), None, &[], None)).err(),
                SaveError::MissingTrailer { available: 0 },
            ),
            (
                "rejects_one_extra_trailing_byte",
                {
                    let mut bytes = minimum_file();
                    bytes.push(0);
                    parse(&bytes).err()
                },
                SaveError::TrailingBytes {
                    expected: CAREER_RECORD_LEN + TRAILER_LEN,
                    actual: CAREER_RECORD_LEN + TRAILER_LEN + 1,
                },
            ),
            (
                "rejects_a_salvage_flag_with_no_room_for_its_length",
                parse(&career(NO_COUNTS, NO_COUNTS, 1)).err(),
                SaveError::TruncatedSalvageLength { available: 0 },
            ),
            (
                "rejects_a_salvage_length_exceeding_the_file",
                {
                    let mut bytes = career(NO_COUNTS, NO_COUNTS, 1);
                    bytes.extend_from_slice(&1000_u32.to_le_bytes());
                    bytes.extend_from_slice(&0xff_u32.to_le_bytes());
                    parse(&bytes).err()
                },
                SaveError::SalvageLengthExceedsFile {
                    declared: 1000,
                    available: 4,
                },
            ),
            (
                "rejects_primary_arrays_whose_identities_disagree",
                {
                    let counts = [2, 0, 0, 0, 0];
                    let mut region = Vec::new();
                    region.extend_from_slice(&primary(0, PrimaryStride::Full));
                    region.extend_from_slice(&primary(1, PrimaryStride::Full));
                    region.extend_from_slice(&primary(0, PrimaryStride::Full));
                    region.extend_from_slice(&primary(2, PrimaryStride::Full));
                    parse(&assemble(
                        &career(counts, NO_COUNTS, 0),
                        None,
                        &region,
                        Some(0xff),
                    ))
                    .err()
                },
                SaveError::IdentityMismatch {
                    family: Family::Offered,
                    index: 1,
                    a: 1,
                    b: 2,
                },
            ),
            (
                "rejects_a_full_stride_file_under_the_short_stride_mode",
                {
                    let counts = [1, 0, 0, 0, 0];
                    let mut region = primary(3, PrimaryStride::Full);
                    region.extend_from_slice(&primary(3, PrimaryStride::Full));
                    let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
                    assert!(
                        parse(&bytes).is_ok(),
                        "rejects_a_full_stride_file_under_the_short_stride_mode: the full stride reads"
                    );
                    parse_with_stride(&bytes, PrimaryStride::Short).err()
                },
                SaveError::TrailingBytes {
                    expected: CAREER_RECORD_LEN + PRIMARY_RECORD_SHORT_LEN * 2 + TRAILER_LEN,
                    actual: CAREER_RECORD_LEN + PRIMARY_RECORD_LEN * 2 + TRAILER_LEN,
                },
            ),
        ];
        let salvage: [(&str, Option<SalvageError>, SalvageError); 4] = [
            (
                "rejects_a_salvage_file_with_no_room_for_its_count",
                parse_salvage(&[0, 0, 0]).err(),
                SalvageError::TruncatedCount { actual: 3 },
            ),
            (
                "rejects_a_salvage_file_with_a_nonzero_residual",
                {
                    let mut body = salvage_body(1);
                    body.push(0);
                    parse_salvage(&body).err()
                },
                SalvageError::SizeMismatch {
                    declared_records: 1,
                    expected: 4 + SALVAGE_RECORD_LEN,
                    actual: 5 + SALVAGE_RECORD_LEN,
                },
            ),
            (
                "rejects_a_negative_salvage_record_count",
                parse_salvage(&(-1_i32).to_le_bytes()).err(),
                SalvageError::NegativeRecordCount { value: -1 },
            ),
            (
                "rejects_a_salvage_record_count_that_overflows",
                parse_salvage(&0x0040_0000_i32.to_le_bytes()).err(),
                SalvageError::RecordCountOverflow { count: 0x0040_0000 },
            ),
        ];
        for (test, got, want) in careers {
            assert_eq!(got, Some(want), "{test}");
        }
        for (test, got, want) in salvage {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    #[test]
    fn preserves_a_trailer_value_other_than_the_observed_one() {
        let bytes = assemble(
            &career(NO_COUNTS, NO_COUNTS, 0),
            None,
            &[],
            Some(0x1234_5678),
        );
        assert_eq!(parse(&bytes).unwrap().trailer, 0x1234_5678);
    }

    #[test]
    fn accepts_a_zero_length_salvage_section() {
        let bytes = assemble(&career(NO_COUNTS, NO_COUNTS, 1), Some(&[]), &[], Some(0xff));
        let save = parse(&bytes).unwrap();
        let salvage = save.salvage.unwrap();
        assert_eq!(salvage.declared_length, 0);
        assert!(salvage.body.is_empty());
    }

    #[test]
    fn ignores_a_salvage_flag_that_is_not_exactly_one() {
        let bytes = assemble(&career(NO_COUNTS, NO_COUNTS, 2), None, &[], Some(0xff));
        let save = parse(&bytes).unwrap();
        assert_eq!(save.header.salvage_flag, 2);
        assert!(save.salvage.is_none());
    }

    #[test]
    fn parses_an_embedded_salvage_body_under_the_confirmed_grammar() {
        let body = salvage_body(1);
        let bytes = assemble(
            &career(NO_COUNTS, NO_COUNTS, 1),
            Some(&body),
            &[],
            Some(0xff),
        );
        let save = parse(&bytes).unwrap();
        let salvage = save.salvage.unwrap();
        assert_eq!(salvage.declared_length as usize, 4 + SALVAGE_RECORD_LEN);
        let table = salvage.parsed().unwrap();
        assert_eq!(table.records.len(), 1);
        assert_eq!(table.records[0].name.len(), SALVAGE_NAME_LEN);
        assert_eq!(table.records[0].label.len(), SALVAGE_LABEL_LEN);
        assert_eq!(table.records[0].block_a.len(), SALVAGE_BLOCK_A_LEN);
        assert_eq!(table.records[0].block_b.len(), SALVAGE_BLOCK_B_LEN);
        assert_eq!(table.records[0].block_c.len(), SALVAGE_BLOCK_C_LEN);
    }

    #[test]
    fn accepts_a_salvage_file_declaring_no_records() {
        let table = parse_salvage(&salvage_body(0)).unwrap();
        assert!(table.records.is_empty());
    }

    #[test]
    fn pairs_records_carrying_the_unassigned_identity_sentinel() {
        let counts = [1, 0, 0, 0, 0];
        let mut region = primary(-1, PrimaryStride::Full);
        region.extend_from_slice(&primary(-1, PrimaryStride::Full));
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();
        assert_eq!(save.offered.primary.len(), 1);
        assert_eq!(save.offered.primary[0].identity, -1);
    }

    #[test]
    fn pairs_duplicate_identities_by_position() {
        let counts = [2, 0, 0, 0, 0];
        let mut region = Vec::new();
        for _ in 0..4 {
            region.extend_from_slice(&primary(5, PrimaryStride::Full));
        }
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();
        assert_eq!(save.offered.primary.len(), 2);
        assert_eq!(save.offered.primary[1].identity, 5);
    }

    #[test]
    fn accepts_a_short_stride_file_only_under_the_short_stride_mode() {
        let counts = [1, 0, 0, 0, 0];
        let mut region = primary(3, PrimaryStride::Short);
        region[PRIMARY_FLAG_OFFSET] = 0x07;
        region.extend_from_slice(&primary(3, PrimaryStride::Short));
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));

        let save = parse_with_stride(&bytes, PrimaryStride::Short).unwrap();
        assert_eq!(save.offered.primary.len(), 1);
        assert_eq!(save.offered.primary[0].identity, 3);
        assert_eq!(save.offered.primary[0].a.flags_9cf, 3);
        assert_eq!(save.offered.primary[0].a.raw_9cf, None);

        assert_eq!(
            parse(&bytes),
            Err(SaveError::TruncatedSection {
                section: Section::OfferedPrimaryB,
                needed: PRIMARY_RECORD_LEN,
                available: PRIMARY_RECORD_SHORT_LEN * 2 + TRAILER_LEN - PRIMARY_RECORD_LEN,
            })
        );
    }

    #[test]
    fn decodes_primary_record_scalars_tables_and_locations() {
        let counts = [1, 0, 0, 0, 0];
        let mut record = primary(4, PrimaryStride::Full);
        record[0x000..0x005].copy_from_slice(b"NAME\0");
        record[0x200..0x204].copy_from_slice(&1234_i32.to_le_bytes());
        record[0x28c..0x290].copy_from_slice(&(-1_i32).to_le_bytes());
        record[0x2f0..0x2f4].copy_from_slice(&(-1_i32).to_le_bytes());
        record[0x98c..0x990].copy_from_slice(&(-1_i32).to_le_bytes());
        record[0x994..0x998].copy_from_slice(&(-2_i32).to_le_bytes());
        record[0x9cb] = 1;
        record[0x9cf..0x9d3].copy_from_slice(&0x0000_0006_u32.to_le_bytes());
        for index in 0..PRIMARY_LOCATION_COUNT {
            let at = 0x8e0 + index * PRIMARY_LOCATION_LEN;
            let inner = if (1..=3).contains(&index) { 40_i32 } else { -1 };
            record[at + 12..at + 16].copy_from_slice(&inner.to_le_bytes());
        }
        let mut region = record.clone();
        region.extend_from_slice(&record);
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));

        let save = parse(&bytes).unwrap();
        let a = &save.offered.primary[0].a;
        assert_eq!(a.text_000, "NAME");
        assert_eq!(a.scaled_value_200, 1234);
        assert_eq!(a.code_array_28c.len(), PRIMARY_CODE_COUNT);
        assert_eq!(a.code_array_28c[0], -1);
        assert_eq!(a.pair_table_2f0.len(), PRIMARY_PAIR_COUNT);
        assert_eq!(a.pair_table_2f0[0].first, -1);
        assert_eq!(a.table_368.len(), PRIMARY_TABLE_ROWS);
        assert_eq!(a.table_4e8.len(), PRIMARY_TABLE_ROWS);
        assert_eq!(a.entry_table_670.len(), PRIMARY_ENTRY_COUNT);
        assert_eq!(a.locations_8e0.len(), PRIMARY_LOCATION_COUNT);
        assert_eq!(a.locations_8e0[0].value_0c, -1);
        assert_eq!(a.locations_8e0[2].value_0c, 40);
        assert_eq!(a.locations_8e0[4].value_0c, -1);
        assert_eq!(a.handle_98c, -1);
        assert_eq!(a.gate_994, -2);
        assert_eq!(a.external_marker_9cb, 1);
        assert_eq!(a.flags_9cf, 2);
        assert_eq!(a.raw_9cf, Some(6));
        assert_eq!(a.unknown_204.len(), 0x28c - 0x204);
        assert_eq!(a.unknown_360.len(), 8);
        assert_eq!(a.unknown_974.len(), 0x988 - 0x974);
    }

    #[test]
    fn decodes_inventory_kinds_and_the_byte_that_is_not_padding() {
        let counts = [0, 0, 0, 3, 0];
        let mut region = Vec::new();
        region.extend_from_slice(&inventory(10, 0, 0));
        region.extend_from_slice(&inventory(20, 1, 0x2a));
        region.extend_from_slice(&inventory(30, 2, 0));
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();
        let records = &save.offered.inventory_x;
        assert_eq!(records[0].kind, InventoryKind::Kind0);
        assert_eq!(records[1].kind, InventoryKind::Kind1);
        assert_eq!(records[1].unknown_09, 0x2a);
        assert_eq!(records[2].kind, InventoryKind::Kind2);
    }

    #[test]
    fn preserves_inventory_file_order() {
        let counts = [0, 0, 0, 4, 0];
        let mut region = Vec::new();
        for catalog_index in [3, 11, 12, 40] {
            region.extend_from_slice(&inventory(catalog_index, 0, 0));
        }
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();
        let order: Vec<i32> = save
            .offered
            .inventory_x
            .iter()
            .map(|record| record.catalog_index)
            .collect();
        assert_eq!(order, vec![3, 11, 12, 40]);
    }

    #[test]
    fn bounds_a_personnel_description_with_no_terminator() {
        let counts = [0, 1, 0, 0, 0];
        let mut record = personnel_a();
        record[0x0020..0x0024].copy_from_slice(&(-1_i32).to_le_bytes());
        record[0x0024..0x0028].copy_from_slice(&(-1_i32).to_le_bytes());
        for byte in record
            .iter_mut()
            .take(0x0064 + PERSONNEL_DESCRIPTION_LEN)
            .skip(0x0064)
        {
            *byte = b'A';
        }
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &record, Some(0xff));
        let save = parse(&bytes).unwrap();
        let personnel = &save.offered.personnel_a[0];
        assert_eq!(personnel.description_0064.len(), PERSONNEL_DESCRIPTION_LEN);
        assert_eq!(personnel.assigned_primary_handle, -1);
        assert_eq!(personnel.identity_0024, -1);
    }

    /// The first `i32` of a family B record is the record's own identity, not
    /// an assignment handle. An offered record carries the `-1` the hire path
    /// later replaces, and no other field in the record binds it to a primary
    /// record.
    #[test]
    fn reads_the_family_b_first_word_as_the_records_own_identity() {
        let counts = [0, 0, 2, 0, 0];
        let mut offered = personnel_b();
        offered[0x0020..0x0024].copy_from_slice(&(-1_i32).to_le_bytes());
        let mut hired = personnel_b();
        hired[0x0020..0x0024].copy_from_slice(&41_i32.to_le_bytes());

        let mut region = offered.clone();
        region.extend_from_slice(&hired);
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &region, Some(0xff));
        let save = parse(&bytes).unwrap();

        assert_eq!(save.offered.personnel_b[0].identity_0020, -1);
        assert_eq!(save.offered.personnel_b[1].identity_0020, 41);
    }

    #[test]
    fn decodes_the_unaligned_personnel_b_slot_array() {
        let counts = [0, 0, 1, 0, 0];
        let mut record = personnel_b();
        for index in 0..PERSONNEL_SLOT_COUNT {
            let at = 0x002d + index * 2;
            let value = -(index as i16) - 1;
            record[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        record[0x005d] = 9;
        let bytes = assemble(&career(counts, NO_COUNTS, 0), None, &record, Some(0xff));
        let save = parse(&bytes).unwrap();
        let personnel = &save.offered.personnel_b[0];
        assert_eq!(personnel.slots_002d[0], -1);
        assert_eq!(personnel.slots_002d[7], -8);
        assert_eq!(personnel.scalar_005d, 9);
        assert_eq!(personnel.description_005e, "");
    }

    #[test]
    fn reports_the_header_counts_and_identifier_counter() {
        let offered = [11, 1, 0, 41, 165];
        let owned = [1, 0, 0, 0, 0];
        let mut record = career(offered, owned, 0);
        record[IDENTIFIER_COUNTER_OFFSET..IDENTIFIER_COUNTER_OFFSET + 4]
            .copy_from_slice(&12_i32.to_le_bytes());
        let mut region = Vec::new();
        for identity in 0..11 {
            region.extend_from_slice(&primary(identity, PrimaryStride::Full));
        }
        for identity in 0..11 {
            region.extend_from_slice(&primary(identity, PrimaryStride::Full));
        }
        region.extend_from_slice(&personnel_a());
        for index in 0..41 {
            region.extend_from_slice(&inventory(index, 0, 0));
        }
        for index in 0..165 {
            region.extend_from_slice(&inventory(index, 1, 0));
        }
        region.extend_from_slice(&primary(11, PrimaryStride::Full));
        region.extend_from_slice(&primary(11, PrimaryStride::Full));
        let bytes = assemble(&record, None, &region, Some(0xff));

        assert_eq!(bytes.len(), 85_889);
        let save = parse(&bytes).unwrap();
        assert_eq!(save.header.identifier_counter, 12);
        assert_eq!(save.header.offered_counts.primary, 11);
        assert_eq!(save.offered.primary.len(), 11);
        assert_eq!(save.owned.primary.len(), 1);
        assert_eq!(save.owned.primary[0].identity, 11);
        assert_eq!(save.offered.inventory_y.len(), 165);
    }
}
