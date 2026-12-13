//! Bounds-checked reader for `MGEO` model-linkage records.
//!
//! An `MGEO` record is 28 bytes holding seven signed 32-bit fields that the
//! original converts to `f32`. It is not geometry. See `docs/formats/mgeo.md`.
//!
//! Field 5 is additionally scaled by exactly `2^-16`, which makes it a 16.16
//! fixed-point quantity. The scale is spelled as a bit pattern so that no
//! decimal rounding can change the recovered float.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Fixed record length.
pub const RECORD_LEN: usize = 28;
/// Fields per record.
pub const FIELD_COUNT: usize = 7;
/// Index of the only field that carries a scale.
pub const SCALED_FIELD_INDEX: usize = 5;
/// Bit pattern of the scale applied to field 5: exactly `2^-16`.
pub const SCALED_FIELD_SCALE_BITS: u32 = 0x3780_0000;
/// The scale applied to field 5, as an exact bit pattern.
pub const SCALED_FIELD_SCALE: f32 = f32::from_bits(SCALED_FIELD_SCALE_BITS);
/// Low half of field 5, which is the fractional part of its 16.16 value.
pub const SCALED_FIELD_FRACTION_MASK: i32 = 0x0000_ffff;

/// One `MGEO` record.
///
/// Every field keeps a positional name. Consumers of these values are known but
/// belong to other specifications, and naming them here would be inference.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MgeoRecord {
    /// The seven fields exactly as stored.
    pub raw: [i32; FIELD_COUNT],
    /// The seven fields after conversion, with the `2^-16` scale applied to
    /// field 5 only.
    pub decoded: [f32; FIELD_COUNT],
}

impl MgeoRecord {
    /// Whether field 5 has a nonzero fractional half.
    ///
    /// Every one of the 132 shipped records has a zero low half, which is the
    /// evidence that the field is 16.16 fixed point rather than an integer with
    /// an unrelated scale. A nonzero half is therefore reportable, not invalid.
    #[must_use]
    pub fn scaled_field_has_fraction(&self) -> bool {
        self.raw[SCALED_FIELD_INDEX] & SCALED_FIELD_FRACTION_MASK != 0
    }

    /// Whether this record has the shape every shipped record has: fields 1, 3
    /// and 4 zero, and field 2 equal to the negation of field 0.
    ///
    /// This is a measured corpus property, reported rather than enforced. A
    /// record that fails it is still parsed.
    #[must_use]
    pub fn matches_shipped_shape(&self) -> bool {
        self.raw[1] == 0
            && self.raw[3] == 0
            && self.raw[4] == 0
            && self.raw[0].checked_neg() == Some(self.raw[2])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MgeoError {
    UnexpectedLength { actual: usize },
}

impl Display for MgeoError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedLength { actual } => write!(
                formatter,
                "MGEO record is {RECORD_LEN} bytes, but slice contains {actual}"
            ),
        }
    }
}

impl Error for MgeoError {}

/// Parse one `MGEO` record. The slice must be exactly [`RECORD_LEN`] bytes.
pub fn parse(bytes: &[u8]) -> Result<MgeoRecord, MgeoError> {
    if bytes.len() != RECORD_LEN {
        return Err(MgeoError::UnexpectedLength {
            actual: bytes.len(),
        });
    }
    let mut raw = [0_i32; FIELD_COUNT];
    let mut decoded = [0.0_f32; FIELD_COUNT];
    for (index, (stored, value)) in raw.iter_mut().zip(decoded.iter_mut()).enumerate() {
        let at = index * 4;
        *stored = i32::from_le_bytes(bytes[at..at + 4].try_into().expect("checked length"));
        *value = *stored as f32;
        if index == SCALED_FIELD_INDEX {
            *value *= SCALED_FIELD_SCALE;
        }
    }
    Ok(MgeoRecord { raw, decoded })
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

    fn record(fields: [i32; FIELD_COUNT]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(RECORD_LEN);
        for field in fields {
            bytes.extend_from_slice(&field.to_le_bytes());
        }
        bytes
    }

    fn the_scale_is_exactly_two_to_the_minus_sixteen() {
        assert_eq!(SCALED_FIELD_SCALE, 1.0_f32 / 65_536.0_f32);
        assert_eq!(SCALED_FIELD_SCALE.to_bits(), SCALED_FIELD_SCALE_BITS);
    }

    fn parses_seven_fields_and_scales_only_field_five() {
        let fields = [12_000, 0, -12_000, 0, 0, 3 << 16, 450];
        let parsed = parse(&record(fields)).unwrap();
        assert_eq!(parsed.raw, fields);
        assert_eq!(parsed.decoded[0], 12_000.0);
        assert_eq!(parsed.decoded[1], 0.0);
        assert_eq!(parsed.decoded[2], -12_000.0);
        assert_eq!(parsed.decoded[5], 3.0);
        assert_eq!(parsed.decoded[6], 450.0);
        assert!(!parsed.scaled_field_has_fraction());
        assert!(parsed.matches_shipped_shape());
    }

    fn a_nonzero_low_half_of_field_five_carries_a_fraction() {
        let fields = [0, 0, 0, 0, 0, (2 << 16) | 0x8000, 0];
        let parsed = parse(&record(fields)).unwrap();
        assert!(parsed.scaled_field_has_fraction());
        assert_eq!(parsed.decoded[5], 2.5);
        // The raw field is retained untouched next to the decoded value.
        assert_eq!(parsed.raw[SCALED_FIELD_INDEX], (2 << 16) | 0x8000);
    }

    fn a_negative_field_five_decodes_with_the_same_scale() {
        let fields = [0, 0, 0, 0, 0, -(1 << 16) - 0x4000, 0];
        let parsed = parse(&record(fields)).unwrap();
        assert!(parsed.scaled_field_has_fraction());
        assert_eq!(parsed.decoded[5], -1.25);
    }

    fn rejects_a_twenty_seven_byte_payload() {
        let mut bytes = record([0; FIELD_COUNT]);
        bytes.pop();
        assert_eq!(
            parse(&bytes),
            Err(MgeoError::UnexpectedLength { actual: 27 })
        );
    }

    fn rejects_a_twenty_nine_byte_payload() {
        let mut bytes = record([0; FIELD_COUNT]);
        bytes.push(0);
        assert_eq!(
            parse(&bytes),
            Err(MgeoError::UnexpectedLength { actual: 29 })
        );
    }

    fn reports_a_record_that_departs_from_the_shipped_shape() {
        let parsed = parse(&record([5, 1, 5, 0, 0, 0, 0])).unwrap();
        assert!(!parsed.matches_shipped_shape());
    }

    /// **The tests' audit, 2026-12-09: 7 tests folded into one table** of
    /// independent rows (the facts of `parse` over a seven-field record). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn an_mgeo_record_parses_as_these_rows_say() {
        run_rows(&[
            (
                "the_scale_is_exactly_two_to_the_minus_sixteen",
                the_scale_is_exactly_two_to_the_minus_sixteen,
            ),
            (
                "parses_seven_fields_and_scales_only_field_five",
                parses_seven_fields_and_scales_only_field_five,
            ),
            (
                "a_nonzero_low_half_of_field_five_carries_a_fraction",
                a_nonzero_low_half_of_field_five_carries_a_fraction,
            ),
            (
                "a_negative_field_five_decodes_with_the_same_scale",
                a_negative_field_five_decodes_with_the_same_scale,
            ),
            (
                "rejects_a_twenty_seven_byte_payload",
                rejects_a_twenty_seven_byte_payload,
            ),
            (
                "rejects_a_twenty_nine_byte_payload",
                rejects_a_twenty_nine_byte_payload,
            ),
            (
                "reports_a_record_that_departs_from_the_shipped_shape",
                reports_a_record_that_departs_from_the_shipped_shape,
            ),
        ]);
    }
}
