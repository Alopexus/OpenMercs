//! Archive `CEL` image records.
//!
//! The group holds two structurally different record classes that share no
//! header fields. Class A is an unsigned width/height pair followed by indices
//! into an external `PAL` colour table. Class B carries a four-byte ASCII
//! signature and its own embedded colour table, and its indices address that
//! table rather than a global palette. Neither class is compressed.
//!
//! A class B table entry is stored as blue, green, red, transparency. The
//! trailing byte is an inverse alpha: zero is fully opaque. Only class B
//! records enter the runtime model texture path.
//!
//! The scanner validates framing and index bounds. It retains counts, the raw
//! `mode` word, and the raw embedded table bytes; it does not retain, decode,
//! or export pixel data. See `docs/formats/cel.md`.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Bytes the legacy loader compares when it classifies a record. The fourth
/// signature byte is a revision digit that the comparison ignores.
pub const CLASS_B_SIGNATURE_PREFIX: [u8; 3] = *b"1.2";

/// Class A header: `u16` width followed by `u16` height.
pub const CLASS_A_HEADER_LEN: usize = 4;

/// Class B header: signature, `mode`, width, height, and table length.
pub const CLASS_B_HEADER_LEN: usize = 12;

/// Bytes per embedded class B table entry.
pub const TABLE_ENTRY_LEN: u64 = 4;

/// Largest embedded table the legacy fixed-size load buffer can hold.
pub const MAX_TABLE_ENTRIES: u16 = 256;

/// Upper bound applied to both dimensions by the runtime accessor gate.
pub const DIMENSION_GATE_LIMIT: u16 = 128;

/// Bit of the class B `mode` word that gates graded transparency inside the
/// record's own table.
///
/// This is **not** the test the runtime submitter applies when it selects the
/// alpha-carrying colour-table variant; that test is `mode != 0`. See
/// [`EmbeddedTable::alpha_variant_selector`].
pub const GRADED_TRANSPARENCY_MODE_BIT: u16 = 0x0001;

/// Index treated as skipped by class A consumers. Probable, not confirmed.
pub const RESERVED_INDEX: u8 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CelClass {
    /// No signature; indices address an external `PAL` colour table.
    #[serde(rename = "class_a")]
    A,
    /// ASCII signature; indices address the record's own embedded table.
    #[serde(rename = "class_b")]
    B,
}

impl Display for CelClass {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::A => formatter.write_str("class A"),
            Self::B => formatter.write_str("class B"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CelImage {
    pub class: CelClass,
    pub width: u16,
    pub height: u16,
    /// Offset of the first index byte from the start of the record content.
    pub pixels_offset: u64,
    pub pixel_count: u64,
    pub content_len: u64,
    /// Largest index present. For class B this must be below the table length.
    pub max_pixel_index: u8,
    /// Count of indices equal to [`RESERVED_INDEX`]. Only class A consumers are
    /// believed to treat that index as skipped.
    pub pixels_at_index_255: u64,
    pub dimension_gate: DimensionGate,
    /// Present for class B only.
    pub embedded_table: Option<EmbeddedTable>,
}

/// Result of the runtime accessor's power-of-two and upper-bound test.
///
/// Nine shipped records fail this gate but are otherwise well formed, so the
/// scanner reports the result instead of rejecting the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DimensionGate {
    pub width_power_of_two: bool,
    pub height_power_of_two: bool,
    pub width_within_limit: bool,
    pub height_within_limit: bool,
}

impl DimensionGate {
    fn evaluate(width: u16, height: u16) -> Self {
        Self {
            width_power_of_two: width.is_power_of_two(),
            height_power_of_two: height.is_power_of_two(),
            width_within_limit: width <= DIMENSION_GATE_LIMIT,
            height_within_limit: height <= DIMENSION_GATE_LIMIT,
        }
    }

    pub fn passes(&self) -> bool {
        self.width_power_of_two
            && self.height_power_of_two
            && self.width_within_limit
            && self.height_within_limit
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EmbeddedTable {
    /// Fourth signature byte. The loader ignores it; the scanner retains it.
    pub signature_revision: u8,
    /// Raw class B `mode` word. Only bit 0 has an established meaning.
    pub mode: u16,
    pub entries: Vec<TableEntry>,
}

impl EmbeddedTable {
    /// Bit 0 of `mode` gates graded transparency across the whole record.
    pub fn graded_transparency(&self) -> bool {
        self.mode & GRADED_TRANSPARENCY_MODE_BIT != 0
    }

    /// The runtime submitter's alpha-variant selector, `0` or `1`.
    ///
    /// The test is `mode != 0`, **not** `mode & 1`. The two disagree on exactly
    /// the 45 shipped records with `mode == 2`, which take the alpha-carrying
    /// variant despite having bit 0 clear. A reimplementation written to
    /// `mode & 1` is wrong on those records and on nothing else, which is why
    /// this is an accessor with its own fixture rather than an inline test at a
    /// call site.
    pub fn alpha_variant_selector(&self) -> u32 {
        u32::from(self.mode != 0)
    }

    /// Number of declared entries; equal to `entries.len()`.
    pub fn entry_count(&self) -> u16 {
        u16::try_from(self.entries.len()).unwrap_or(u16::MAX)
    }

    pub fn entry(&self, index: u8) -> Option<&TableEntry> {
        self.entries.get(usize::from(index))
    }

    /// True when at least one entry uses a transparency value between the byte
    /// extremes. Records with `mode` bit 0 clear never do.
    pub fn has_intermediate_transparency(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.transparency != 0 && entry.transparency != u8::MAX)
    }
}

/// One four-byte embedded table entry.
///
/// The stored byte order is blue, green, red, transparency. That order is fixed
/// by what the renderer plugins do with an entry, not by anything in the
/// archive; it is the reverse of a vertex colour's channel order.
///
/// Byte 3 is a **transparency**, an inverse alpha: `0` is fully opaque and
/// `255` is fully transparent. Use [`Self::alpha`] for the device-facing value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TableEntry {
    /// Bytes 0 through 2 of the entry, in stored order: blue, green, red.
    pub colour_bytes: [u8; 3],
    /// Byte 3 of the entry, stored unmodified.
    pub transparency: u8,
}

impl TableEntry {
    /// Byte 0.
    pub fn blue(&self) -> u8 {
        self.colour_bytes[0]
    }

    /// Byte 1.
    pub fn green(&self) -> u8 {
        self.colour_bytes[1]
    }

    /// Byte 2.
    pub fn red(&self) -> u8 {
        self.colour_bytes[2]
    }

    /// The opacity the devices compute from [`Self::transparency`].
    ///
    /// ```text
    /// alpha = 255 - transparency
    /// ```
    ///
    /// Two of the three renderer plugins independently compute this
    /// `maximum - value` inversion, which is what fixes the polarity. A
    /// reimplementation that treats the stored byte as an opacity renders every
    /// graded surface backwards, self-consistently, so the inversion has its own
    /// round-trip test.
    pub fn alpha(&self) -> u8 {
        u8::MAX - self.transparency
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CelError {
    TruncatedHeader {
        class: CelClass,
        needed: usize,
        actual: usize,
    },
    ZeroDimension {
        width: u16,
        height: u16,
    },
    ContentSizeOverflow,
    ContentSizeMismatch {
        class: CelClass,
        expected: u64,
        actual: u64,
    },
    InvalidTableLength {
        declared: u16,
    },
    PixelIndexOutOfRange {
        index: u8,
        entry_count: u16,
    },
}

impl Display for CelError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader {
                class,
                needed,
                actual,
            } => write!(
                formatter,
                "CEL {class} header needs {needed} bytes, but the record has {actual}"
            ),
            Self::ZeroDimension { width, height } => write!(
                formatter,
                "CEL record declares empty dimensions {width}x{height}"
            ),
            Self::ContentSizeOverflow => {
                formatter.write_str("CEL content size does not fit an unsigned 64-bit value")
            }
            Self::ContentSizeMismatch {
                class,
                expected,
                actual,
            } => write!(
                formatter,
                "CEL {class} record needs exactly {expected} bytes, but the record has {actual}"
            ),
            Self::InvalidTableLength { declared } => write!(
                formatter,
                "CEL class B declares {declared} table entries, outside the supported range 1 through {MAX_TABLE_ENTRIES}"
            ),
            Self::PixelIndexOutOfRange { index, entry_count } => write!(
                formatter,
                "CEL class B index {index} addresses beyond its {entry_count}-entry table"
            ),
        }
    }
}

impl Error for CelError {}

/// Classifies and validates one `CEL` record's content bytes.
///
/// Classification uses the three-byte signature prefix the legacy loader
/// compares. Every archived record satisfies its class size equation exactly,
/// so any residual byte is rejected.
pub fn scan(bytes: &[u8]) -> Result<CelImage, CelError> {
    if bytes.get(..CLASS_B_SIGNATURE_PREFIX.len()) == Some(&CLASS_B_SIGNATURE_PREFIX) {
        scan_class_b(bytes)
    } else {
        scan_class_a(bytes)
    }
}

fn scan_class_a(bytes: &[u8]) -> Result<CelImage, CelError> {
    if bytes.len() < CLASS_A_HEADER_LEN {
        return Err(CelError::TruncatedHeader {
            class: CelClass::A,
            needed: CLASS_A_HEADER_LEN,
            actual: bytes.len(),
        });
    }

    let width = read_u16(bytes, 0);
    let height = read_u16(bytes, 2);
    let pixel_count = pixel_count(width, height)?;
    let expected = checked_add(CLASS_A_HEADER_LEN as u64, pixel_count)?;
    let pixels = exact_content(bytes, CelClass::A, expected, CLASS_A_HEADER_LEN)?;

    Ok(image(
        CelClass::A,
        width,
        height,
        CLASS_A_HEADER_LEN as u64,
        pixels,
        bytes.len(),
        None,
    ))
}

fn scan_class_b(bytes: &[u8]) -> Result<CelImage, CelError> {
    if bytes.len() < CLASS_B_HEADER_LEN {
        return Err(CelError::TruncatedHeader {
            class: CelClass::B,
            needed: CLASS_B_HEADER_LEN,
            actual: bytes.len(),
        });
    }

    let signature_revision = bytes[3];
    let mode = read_u16(bytes, 4);
    let width = read_u16(bytes, 6);
    let height = read_u16(bytes, 8);
    let declared_entries = read_u16(bytes, 10);
    if declared_entries == 0 || declared_entries > MAX_TABLE_ENTRIES {
        return Err(CelError::InvalidTableLength {
            declared: declared_entries,
        });
    }

    let table_len = u64::from(declared_entries)
        .checked_mul(TABLE_ENTRY_LEN)
        .ok_or(CelError::ContentSizeOverflow)?;
    let pixel_count = pixel_count(width, height)?;
    let expected = checked_add(
        checked_add(CLASS_B_HEADER_LEN as u64, table_len)?,
        pixel_count,
    )?;
    let pixels_offset = checked_add(CLASS_B_HEADER_LEN as u64, table_len)?;
    let pixels_start = usize::try_from(pixels_offset).map_err(|_| CelError::ContentSizeOverflow)?;
    let pixels = exact_content(bytes, CelClass::B, expected, pixels_start)?;

    let entries = bytes[CLASS_B_HEADER_LEN..pixels_start]
        .chunks_exact(TABLE_ENTRY_LEN as usize)
        .map(|entry| TableEntry {
            colour_bytes: [entry[0], entry[1], entry[2]],
            transparency: entry[3],
        })
        .collect::<Vec<_>>();

    if let Some(&index) = pixels.iter().max()
        && u16::from(index) >= declared_entries
    {
        return Err(CelError::PixelIndexOutOfRange {
            index,
            entry_count: declared_entries,
        });
    }

    Ok(image(
        CelClass::B,
        width,
        height,
        pixels_offset,
        pixels,
        bytes.len(),
        Some(EmbeddedTable {
            signature_revision,
            mode,
            entries,
        }),
    ))
}

fn image(
    class: CelClass,
    width: u16,
    height: u16,
    pixels_offset: u64,
    pixels: &[u8],
    content_len: usize,
    embedded_table: Option<EmbeddedTable>,
) -> CelImage {
    CelImage {
        class,
        width,
        height,
        pixels_offset,
        pixel_count: pixels.len() as u64,
        content_len: content_len as u64,
        max_pixel_index: pixels.iter().copied().max().unwrap_or(0),
        pixels_at_index_255: pixels
            .iter()
            .filter(|index| **index == RESERVED_INDEX)
            .count() as u64,
        dimension_gate: DimensionGate::evaluate(width, height),
        embedded_table,
    }
}

fn exact_content(
    bytes: &[u8],
    class: CelClass,
    expected: u64,
    pixels_start: usize,
) -> Result<&[u8], CelError> {
    if expected != bytes.len() as u64 {
        return Err(CelError::ContentSizeMismatch {
            class,
            expected,
            actual: bytes.len() as u64,
        });
    }
    bytes
        .get(pixels_start..)
        .ok_or(CelError::ContentSizeMismatch {
            class,
            expected,
            actual: bytes.len() as u64,
        })
}

fn pixel_count(width: u16, height: u16) -> Result<u64, CelError> {
    if width == 0 || height == 0 {
        return Err(CelError::ZeroDimension { width, height });
    }
    u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(CelError::ContentSizeOverflow)
}

fn checked_add(left: u64, right: u64) -> Result<u64, CelError> {
    left.checked_add(right).ok_or(CelError::ContentSizeOverflow)
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("caller checked the header length"),
    )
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

    fn class_a(width: u16, height: u16, pixels: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(pixels);
        bytes
    }

    fn class_b(
        revision: u8,
        mode: u16,
        width: u16,
        height: u16,
        table: &[[u8; 4]],
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&CLASS_B_SIGNATURE_PREFIX);
        bytes.push(revision);
        bytes.extend_from_slice(&mode.to_le_bytes());
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&(table.len() as u16).to_le_bytes());
        for entry in table {
            bytes.extend_from_slice(entry);
        }
        bytes.extend_from_slice(pixels);
        bytes
    }

    fn graded_record() -> Vec<u8> {
        class_b(
            b'2',
            3,
            2,
            2,
            &[[10, 20, 30, 0], [40, 50, 60, 128], [70, 80, 90, 255]],
            &[0, 1, 2, 1],
        )
    }

    fn parses_class_a_with_a_reserved_index_frame() {
        let image = scan(&class_a(2, 3, &[255, 255, 255, 9, 255, 255])).unwrap();
        assert_eq!(image.class, CelClass::A);
        assert_eq!((image.width, image.height), (2, 3));
        assert_eq!(image.pixels_offset, 4);
        assert_eq!(image.pixel_count, 6);
        assert_eq!(image.content_len, 10);
        assert_eq!(image.max_pixel_index, 255);
        assert_eq!(image.pixels_at_index_255, 5);
        assert!(image.embedded_table.is_none());
        assert!(!image.dimension_gate.passes());
        assert!(image.dimension_gate.width_power_of_two);
        assert!(!image.dimension_gate.height_power_of_two);
    }

    fn parses_class_b_with_graded_opacity() {
        let image = scan(&graded_record()).unwrap();
        assert_eq!(image.class, CelClass::B);
        assert_eq!(image.pixels_offset, 24);
        assert_eq!(image.pixel_count, 4);
        assert_eq!(image.content_len, 28);
        assert_eq!(image.max_pixel_index, 2);
        let table = image.embedded_table.unwrap();
        assert_eq!(table.signature_revision, b'2');
        assert_eq!(table.mode, 3);
        assert_eq!(table.entry_count(), 3);
        assert!(table.graded_transparency());
        assert!(table.has_intermediate_transparency());
        let entry = table.entry(1).unwrap();
        assert_eq!(entry.colour_bytes, [40, 50, 60]);
        assert_eq!((entry.blue(), entry.green(), entry.red()), (40, 50, 60));
        assert_eq!(entry.transparency, 128);
        assert_eq!(entry.alpha(), 127);
        assert!(table.entry(3).is_none());
    }

    fn the_trailing_byte_inverts_into_an_alpha() {
        let table = scan(&class_b(
            b'2',
            3,
            2,
            2,
            &[[1, 2, 3, 0], [4, 5, 6, 255], [7, 8, 9, 64]],
            &[0, 1, 2, 0],
        ))
        .unwrap()
        .embedded_table
        .unwrap();

        // Zero stored is fully opaque and 255 stored is fully transparent. This
        // assertion fails loudly if anyone "fixes" the polarity back to an
        // opacity reading.
        assert_eq!(table.entries[0].transparency, 0);
        assert_eq!(table.entries[0].alpha(), 255);
        assert_eq!(table.entries[1].transparency, 255);
        assert_eq!(table.entries[1].alpha(), 0);
        assert_eq!(table.entries[2].transparency, 64);
        assert_eq!(table.entries[2].alpha(), 191);

        // The inversion is exact over the whole byte range.
        for stored in 0..=u8::MAX {
            let entry = TableEntry {
                colour_bytes: [0, 0, 0],
                transparency: stored,
            };
            assert_eq!(entry.alpha(), u8::MAX - stored);
            assert_eq!(u8::MAX - entry.alpha(), stored);
        }
    }

    fn the_stored_triple_is_blue_green_red_in_ascending_order() {
        let table = scan(&class_b(b'2', 0, 1, 1, &[[11, 22, 33, 0]], &[0]))
            .unwrap()
            .embedded_table
            .unwrap();
        let entry = table.entries[0];
        assert_eq!(entry.colour_bytes, [11, 22, 33]);
        assert_eq!(entry.blue(), 11);
        assert_eq!(entry.green(), 22);
        assert_eq!(entry.red(), 33);
        // A vertex colour is R, G, B ascending; this is the reverse, and a
        // helper shared between the two without an ordering parameter swaps the
        // red and blue channels.
        assert_ne!(entry.red(), entry.colour_bytes[0]);
    }

    fn mode_two_selects_the_alpha_variant_although_bit_zero_is_clear() {
        let table = scan(&class_b(b'2', 2, 1, 1, &[[1, 2, 3, 0]], &[0]))
            .unwrap()
            .embedded_table
            .unwrap();
        assert_eq!(table.mode, 2);
        // The runtime test is `mode != 0`, so the selector is 1 here.
        assert_eq!(table.alpha_variant_selector(), 1);
        // A `mode & 1` implementation would produce 0, and would be wrong on
        // the 45 shipped records with this mode.
        assert_eq!(table.mode & GRADED_TRANSPARENCY_MODE_BIT, 0);
        assert!(!table.graded_transparency());
    }

    fn the_alpha_variant_selector_follows_every_observed_mode() {
        for (mode, expected) in [(0_u16, 0_u32), (1, 1), (2, 1), (3, 1), (7, 1)] {
            let table = scan(&class_b(b'2', mode, 1, 1, &[[1, 2, 3, 0]], &[0]))
                .unwrap()
                .embedded_table
                .unwrap();
            assert_eq!(table.alpha_variant_selector(), expected, "mode {mode}");
        }
    }

    fn parses_class_b_with_a_single_entry() {
        let image = scan(&class_b(b'2', 0, 1, 1, &[[1, 2, 3, 255]], &[0])).unwrap();
        assert_eq!(image.content_len, 17);
        assert_eq!(image.max_pixel_index, 0);
        assert!(image.dimension_gate.passes());
        let table = image.embedded_table.unwrap();
        assert_eq!(table.entry_count(), 1);
        assert!(!table.graded_transparency());
        assert!(!table.has_intermediate_transparency());
        assert_eq!(table.entries[0].transparency, 255);
        assert_eq!(table.entries[0].alpha(), 0);
        assert_eq!(table.alpha_variant_selector(), 0);
    }

    fn retains_an_unrecognised_revision_byte_as_class_b() {
        let image = scan(&class_b(b'9', 0, 1, 1, &[[1, 2, 3, 255]], &[0])).unwrap();
        assert_eq!(image.class, CelClass::B);
        assert_eq!(image.embedded_table.unwrap().signature_revision, b'9');
    }

    fn reports_a_failing_class_b_dimension_gate() {
        let pixels = vec![1_u8; 64 * 67];
        let image = scan(&class_b(
            b'2',
            0,
            64,
            67,
            &[[0, 0, 0, 255], [9, 9, 9, 255]],
            &pixels,
        ))
        .unwrap();
        assert_eq!(image.pixel_count, 4288);
        assert!(!image.dimension_gate.passes());
        assert!(image.dimension_gate.width_power_of_two);
        assert!(!image.dimension_gate.height_power_of_two);
        assert!(image.dimension_gate.width_within_limit);
        assert!(image.dimension_gate.height_within_limit);
    }

    /// **The tests' audit, 2026-12-09: 9 tests folded into one table** of
    /// independent rows (the facts of `scan` over a class A or class B record). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn cel_records_scan_as_these_rows_say() {
        run_rows(&[
            (
                "parses_class_a_with_a_reserved_index_frame",
                parses_class_a_with_a_reserved_index_frame,
            ),
            (
                "parses_class_b_with_graded_opacity",
                parses_class_b_with_graded_opacity,
            ),
            (
                "the_trailing_byte_inverts_into_an_alpha",
                the_trailing_byte_inverts_into_an_alpha,
            ),
            (
                "the_stored_triple_is_blue_green_red_in_ascending_order",
                the_stored_triple_is_blue_green_red_in_ascending_order,
            ),
            (
                "mode_two_selects_the_alpha_variant_although_bit_zero_is_clear",
                mode_two_selects_the_alpha_variant_although_bit_zero_is_clear,
            ),
            (
                "the_alpha_variant_selector_follows_every_observed_mode",
                the_alpha_variant_selector_follows_every_observed_mode,
            ),
            (
                "parses_class_b_with_a_single_entry",
                parses_class_b_with_a_single_entry,
            ),
            (
                "retains_an_unrecognised_revision_byte_as_class_b",
                retains_an_unrecognised_revision_byte_as_class_b,
            ),
            (
                "reports_a_failing_class_b_dimension_gate",
                reports_a_failing_class_b_dimension_gate,
            ),
        ]);
    }

    /// **Every malformed CEL record is refused with its own error** (the
    /// tests' audit, 2026-12-08: 8 tests of one shape folded into a row each).
    /// A row is the test it replaces, the error the scan gave (`None` when it
    /// gave none) and the error it must give.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn rejects_what_it_should() {
        let rows: [(&str, Option<CelError>, CelError); 10] = [
            (
                "rejects_a_class_b_index_equal_to_the_table_length",
                scan(&class_b(
                    b'2',
                    0,
                    2,
                    1,
                    &[[0, 0, 0, 255], [1, 1, 1, 255]],
                    &[1, 2],
                ))
                .err(),
                CelError::PixelIndexOutOfRange {
                    index: 2,
                    entry_count: 2,
                },
            ),
            (
                "rejects_a_class_b_record_with_a_trailing_byte",
                {
                    let mut bytes = graded_record();
                    bytes.push(0);
                    scan(&bytes).err()
                },
                CelError::ContentSizeMismatch {
                    class: CelClass::B,
                    expected: 28,
                    actual: 29,
                },
            ),
            (
                "rejects_a_class_b_table_length_above_the_buffer_cap",
                {
                    let mut bytes = graded_record();
                    bytes[10..12].copy_from_slice(&257_u16.to_le_bytes());
                    scan(&bytes).err()
                },
                CelError::InvalidTableLength { declared: 257 },
            ),
            (
                "rejects_a_class_b_record_with_no_table_entries",
                {
                    let mut bytes = graded_record();
                    bytes[10..12].copy_from_slice(&0_u16.to_le_bytes());
                    scan(&bytes).err()
                },
                CelError::InvalidTableLength { declared: 0 },
            ),
            (
                "rejects_class_a_dimensions_that_overflow_the_record",
                scan(&class_a(u16::MAX, u16::MAX, &[0, 0])).err(),
                CelError::ContentSizeMismatch {
                    class: CelClass::A,
                    expected: 4_294_836_229,
                    actual: 6,
                },
            ),
            (
                "rejects_a_class_a_record_one_byte_short",
                scan(&class_a(2, 3, &[0, 1, 2, 3, 4])).err(),
                CelError::ContentSizeMismatch {
                    class: CelClass::A,
                    expected: 10,
                    actual: 9,
                },
            ),
            (
                "rejects_zero_dimensions",
                scan(&class_a(0, 8, &[])).err(),
                CelError::ZeroDimension {
                    width: 0,
                    height: 8,
                },
            ),
            (
                "rejects_zero_dimensions",
                scan(&class_b(b'2', 0, 8, 0, &[[0, 0, 0, 0]], &[])).err(),
                CelError::ZeroDimension {
                    width: 8,
                    height: 0,
                },
            ),
            (
                "rejects_truncated_headers",
                scan(&[16, 0, 16]).err(),
                CelError::TruncatedHeader {
                    class: CelClass::A,
                    needed: CLASS_A_HEADER_LEN,
                    actual: 3,
                },
            ),
            (
                "rejects_truncated_headers",
                scan(b"1.22\0\0\0\0").err(),
                CelError::TruncatedHeader {
                    class: CelClass::B,
                    needed: CLASS_B_HEADER_LEN,
                    actual: 8,
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }
}
