//! `TABL` name-to-identifier resolution tables.
//!
//! One indexed `TABL` resource accompanies each archive group and maps a
//! symbolic name to the resource identifier the group's index accepts. This is
//! the mechanism the shipped modules actually use to turn a name into an
//! identifier at run time; the archive directory's own symbol chunks are not
//! consulted by either shipped module. See `docs/formats/tabl.md`.
//!
//! Two properties of the grammar are easy to get wrong and both have their own
//! test here. The declared entry count is read by the consumer as a **signed
//! halfword** taken from the low half of a 32-bit field, and each name byte is
//! stored **negated**.
//!
//! A decoded table is a list of original resource names. The reader keeps them
//! in memory for a runtime; a probe over original data must report counts and
//! agreement rates rather than names.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Resource tag.
pub const TAG: &[u8; 4] = b"TABL";

/// Bytes before the first entry.
pub const HEADER_LEN: usize = 12;

/// Bytes per entry.
pub const ENTRY_LEN: usize = 12;

/// Bytes of the entry's name field. The consumer copies **ten**, not eight.
/// The last two are zero in every shipped entry and no shipped name is long
/// enough to reach them, so they are unexercised rather than absent.
pub const ENTRY_NAME_LEN: usize = 10;

/// Offset of the entry's resource identifier within the entry.
pub const ENTRY_ID_OFFSET: usize = 10;

/// Longest name any shipped entry stores, in bytes. Recorded as a corpus
/// measurement; the reader does not enforce it, because the field is ten bytes
/// wide and a longer name would still be well formed.
pub const LONGEST_SHIPPED_NAME_LEN: usize = 8;

/// What a lookup returns when no entry matches. The legacy consumer returns
/// this value rather than signalling an error, and callers test for it.
pub const NOT_FOUND: i32 = -1;

/// Complete bounded extent of a table declaring `entry_count` entries.
///
/// A negative count has no extent. This is the bound the reader applies; any
/// bytes beyond it inside the supplied slice are envelope slack rather than
/// table content, and the slack is not a fixed width across the archive.
#[must_use]
pub fn table_extent(entry_count: i16) -> Option<usize> {
    let count = usize::try_from(entry_count).ok()?;
    count.checked_mul(ENTRY_LEN)?.checked_add(HEADER_LEN)
}

/// Decodes one stored name field.
///
/// Every byte is stored as its two's-complement negation, so decoding negates
/// each byte back. A stored NUL is its own negation and still terminates the
/// name. The boolean reports a field with no terminator in its ten bytes, which
/// no shipped entry has.
#[must_use]
pub fn decode_name(field: &[u8]) -> (String, bool) {
    let decoded: Vec<u8> = field.iter().map(|byte| byte.wrapping_neg()).collect();
    match decoded.iter().position(|byte| *byte == 0) {
        Some(end) => (String::from_utf8_lossy(&decoded[..end]).into_owned(), false),
        None => (String::from_utf8_lossy(&decoded).into_owned(), true),
    }
}

/// One name-to-identifier entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableEntry {
    /// Index of this entry within the table.
    pub index: usize,
    /// The name with the stored negation undone, truncated at its terminator.
    pub name: String,
    /// Whether the ten-byte name field held no terminator.
    pub name_unterminated: bool,
    /// Resource identifier the name resolves to. It is not validated here:
    /// deciding whether an identifier is live needs the archive directory and
    /// belongs to the caller.
    pub resource_id: u16,
}

/// One decoded `TABL` resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NameTable {
    /// Word at `+0x04`. Zero in every shipped resource and read by nothing;
    /// retained rather than discarded.
    pub unknown_04: u32,
    /// The complete 32-bit field at `+0x08`, as stored.
    pub count_word: u32,
    /// Entry count as the consumer reads it: the low halfword of
    /// [`Self::count_word`], signed.
    pub entry_count: i16,
    /// Entries in stored order.
    pub entries: Vec<TableEntry>,
    /// Bytes of the supplied slice past `12 + 12 * entry_count`.
    ///
    /// Reported, never required. The live resources all carry 12 bytes of
    /// slack, and superseded copies carry 12, 22, or 32, so the slack is a
    /// property of the archive envelope rather than of this grammar.
    pub trailing_bytes: usize,
}

impl NameTable {
    /// Resolves a name to its resource identifier, or [`NOT_FOUND`].
    ///
    /// Matching is ASCII case-insensitive, following the consumer. The scan is
    /// linear and in stored order, so the first matching entry wins; no shipped
    /// table carries a duplicate name, but nothing in the grammar forbids one.
    #[must_use]
    pub fn lookup(&self, name: &str) -> i32 {
        match self.entry(name) {
            Some(entry) => i32::from(entry.resource_id),
            None => NOT_FOUND,
        }
    }

    /// The first entry whose name matches, ignoring ASCII case.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&TableEntry> {
        self.entries
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
    }

    /// Bytes the table occupies, header included.
    #[must_use]
    pub fn extent(&self) -> usize {
        HEADER_LEN + self.entries.len() * ENTRY_LEN
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablError {
    TruncatedHeader {
        actual: usize,
    },
    InvalidTag {
        actual: String,
    },
    NegativeEntryCount {
        declared: i16,
    },
    EntryAreaOutOfBounds {
        entry_count: i16,
        required: usize,
        actual: usize,
    },
}

impl Display for TablError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader { actual } => write!(
                formatter,
                "TABL resource needs {HEADER_LEN} header bytes, but has {actual}"
            ),
            Self::InvalidTag { actual } => {
                write!(formatter, "TABL resource is tagged {actual:?}")
            }
            Self::NegativeEntryCount { declared } => write!(
                formatter,
                "TABL resource declares {declared} entries, which is negative"
            ),
            Self::EntryAreaOutOfBounds {
                entry_count,
                required,
                actual,
            } => write!(
                formatter,
                "TABL resource declares {entry_count} entries needing {required} bytes, but has {actual}"
            ),
        }
    }
}

impl Error for TablError {}

/// Reads one `TABL` resource from its bounded content.
///
/// The table is bounded at `12 + 12 * entry_count`; anything past that is
/// reported through [`NameTable::trailing_bytes`] and is not interpreted.
pub fn parse(bytes: &[u8]) -> Result<NameTable, TablError> {
    if bytes.len() < HEADER_LEN {
        return Err(TablError::TruncatedHeader {
            actual: bytes.len(),
        });
    }
    if &bytes[0..4] != TAG {
        return Err(TablError::InvalidTag {
            actual: String::from_utf8_lossy(&bytes[0..4]).into_owned(),
        });
    }

    let count_word = u32_at(bytes, 8);
    // The consumer loads the low halfword and sign-extends it. A resource
    // whose high halfword is non-zero would therefore still declare the low
    // one, so the whole word is retained and only the low half is used.
    let entry_count = count_word as u16 as i16;
    let required = table_extent(entry_count).ok_or(TablError::NegativeEntryCount {
        declared: entry_count,
    })?;
    if required > bytes.len() {
        return Err(TablError::EntryAreaOutOfBounds {
            entry_count,
            required,
            actual: bytes.len(),
        });
    }

    let count = usize::try_from(entry_count).expect("checked above");
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let at = HEADER_LEN + index * ENTRY_LEN;
        let (name, name_unterminated) = decode_name(&bytes[at..at + ENTRY_NAME_LEN]);
        entries.push(TableEntry {
            index,
            name,
            name_unterminated,
            resource_id: u16_at(bytes, at + ENTRY_ID_OFFSET),
        });
    }

    Ok(NameTable {
        unknown_04: u32_at(bytes, 4),
        count_word,
        entry_count,
        entries,
        trailing_bytes: bytes.len() - required,
    })
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("checked range"))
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

    /// Stores one name the way the format does: every byte negated, then NUL
    /// padding to the full ten-byte field.
    fn store_name(name: &str) -> [u8; ENTRY_NAME_LEN] {
        let mut field = [0_u8; ENTRY_NAME_LEN];
        for (slot, byte) in field.iter_mut().zip(name.as_bytes()) {
            *slot = byte.wrapping_neg();
        }
        field
    }

    fn table(entries: &[(&str, u16)]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_LEN + entries.len() * ENTRY_LEN);
        bytes.extend_from_slice(TAG);
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (name, id) in entries {
            bytes.extend_from_slice(&store_name(name));
            bytes.extend_from_slice(&id.to_le_bytes());
        }
        bytes
    }

    fn sample() -> Vec<u8> {
        table(&[("ALPHA", 7), ("BravoTwo", 4096), ("c", 1)])
    }

    fn reads_the_header_and_every_entry() {
        let decoded = parse(&sample()).unwrap();
        assert_eq!(decoded.unknown_04, 0);
        assert_eq!(decoded.entry_count, 3);
        assert_eq!(decoded.entries.len(), 3);
        assert_eq!(decoded.extent(), HEADER_LEN + 3 * ENTRY_LEN);
        assert_eq!(decoded.trailing_bytes, 0);

        assert_eq!(decoded.entries[0].index, 0);
        assert_eq!(decoded.entries[0].name, "ALPHA");
        assert!(!decoded.entries[0].name_unterminated);
        assert_eq!(decoded.entries[0].resource_id, 7);
        assert_eq!(decoded.entries[1].name, "BravoTwo");
        assert_eq!(decoded.entries[1].resource_id, 4096);
        assert_eq!(decoded.entries[2].name, "c");
    }

    fn undoes_the_stored_negation() {
        // The stored bytes must not be readable as text before decoding, or the
        // fixture would not exercise the rule at all.
        let bytes = sample();
        assert_eq!(bytes[HEADER_LEN], b'A'.wrapping_neg());
        assert_eq!(bytes[HEADER_LEN + 8], 0);
        assert_eq!(bytes[HEADER_LEN + 9], 0);
        assert_eq!(decode_name(&[0_u8; ENTRY_NAME_LEN]).0, "");
    }

    fn resolves_a_name_without_regard_to_case() {
        let decoded = parse(&sample()).unwrap();
        assert_eq!(decoded.lookup("ALPHA"), 7);
        assert_eq!(decoded.lookup("alpha"), 7);
        assert_eq!(decoded.lookup("AlPhA"), 7);
        assert_eq!(decoded.lookup("bravotwo"), 4096);
        assert_eq!(decoded.lookup("C"), 1);
    }

    fn returns_the_miss_sentinel_rather_than_an_error() {
        let decoded = parse(&sample()).unwrap();
        assert_eq!(decoded.lookup("DELTA"), NOT_FOUND);
        assert_eq!(decoded.lookup(""), NOT_FOUND);
        assert_eq!(decoded.lookup("ALPHA "), NOT_FOUND);
        assert!(decoded.entry("DELTA").is_none());
    }

    fn returns_the_first_of_two_entries_sharing_a_name() {
        let decoded = parse(&table(&[("SAME", 11), ("SAME", 22)])).unwrap();
        assert_eq!(decoded.lookup("same"), 11);
    }

    fn accepts_a_table_with_no_entries() {
        let decoded = parse(&table(&[])).unwrap();
        assert_eq!(decoded.entry_count, 0);
        assert!(decoded.entries.is_empty());
        assert_eq!(decoded.extent(), HEADER_LEN);
        assert_eq!(decoded.lookup("ALPHA"), NOT_FOUND);
    }

    fn reads_only_the_low_halfword_of_the_count_field() {
        let mut bytes = sample();
        bytes[10..12].copy_from_slice(&0xbeef_u16.to_le_bytes());
        let decoded = parse(&bytes).unwrap();
        assert_eq!(decoded.entry_count, 3);
        assert_eq!(decoded.count_word, 0xbeef_0003);
        assert_eq!(decoded.entries.len(), 3);
    }

    fn reports_trailing_slack_without_rejecting_it() {
        for slack in [12_usize, 22, 32] {
            let mut bytes = sample();
            bytes.extend(std::iter::repeat_n(0_u8, slack));
            let decoded = parse(&bytes).unwrap();
            assert_eq!(decoded.entries.len(), 3);
            assert_eq!(decoded.trailing_bytes, slack);
        }
    }

    fn reports_a_name_field_with_no_terminator() {
        let decoded = parse(&table(&[("ABCDEFGHIJ", 5)])).unwrap();
        assert_eq!(decoded.entries[0].name, "ABCDEFGHIJ");
        assert!(decoded.entries[0].name_unterminated);
        assert_eq!(decoded.lookup("abcdefghij"), 5);
    }

    /// **Every malformed table is refused with its own error** (the tests'
    /// audit, 2026-12-08: 4 tests of one shape folded into a row each). A
    /// row is the test it replaces, the error the parser gave (`None` when it
    /// gave none) and the error it must give.
    #[test]
    fn rejects_what_it_should() {
        let rows: [(&str, Option<TablError>, TablError); 5] = [
            (
                "rejects_a_header_one_byte_short",
                parse(&sample()[..HEADER_LEN - 1]).err(),
                TablError::TruncatedHeader {
                    actual: HEADER_LEN - 1,
                },
            ),
            (
                "rejects_a_header_one_byte_short",
                parse(&[]).err(),
                TablError::TruncatedHeader { actual: 0 },
            ),
            (
                "rejects_a_resource_that_is_not_a_table",
                {
                    let mut bytes = sample();
                    bytes[0..4].copy_from_slice(b"SYMB");
                    parse(&bytes).err()
                },
                TablError::InvalidTag {
                    actual: "SYMB".to_owned(),
                },
            ),
            (
                "rejects_a_negative_declared_count",
                {
                    let mut bytes = sample();
                    bytes[8..12].copy_from_slice(&0xffff_u32.to_le_bytes());
                    parse(&bytes).err()
                },
                TablError::NegativeEntryCount { declared: -1 },
            ),
            (
                "rejects_a_count_that_overruns_the_resource",
                {
                    let mut bytes = sample();
                    bytes[8..12].copy_from_slice(&4_u32.to_le_bytes());
                    parse(&bytes).err()
                },
                TablError::EntryAreaOutOfBounds {
                    entry_count: 4,
                    required: HEADER_LEN + 4 * ENTRY_LEN,
                    actual: HEADER_LEN + 3 * ENTRY_LEN,
                },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
        assert_eq!(
            table_extent(-1),
            None,
            "rejects_a_negative_declared_count: no extent for a negative count"
        );
    }

    fn accepts_a_count_that_exactly_fills_the_resource() {
        let bytes = sample();
        let decoded = parse(&bytes).unwrap();
        assert_eq!(decoded.extent(), bytes.len());
        assert_eq!(decoded.trailing_bytes, 0);
        assert_eq!(table_extent(3), Some(bytes.len()));
        assert_eq!(table_extent(0), Some(HEADER_LEN));
    }

    /// **The tests' audit, 2026-12-09: 10 tests folded into one table** of
    /// independent rows (the facts of a name table `parse` and `lookup` over the sample). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_name_table_reads_as_these_rows_say() {
        run_rows(&[
            (
                "reads_the_header_and_every_entry",
                reads_the_header_and_every_entry,
            ),
            ("undoes_the_stored_negation", undoes_the_stored_negation),
            (
                "resolves_a_name_without_regard_to_case",
                resolves_a_name_without_regard_to_case,
            ),
            (
                "returns_the_miss_sentinel_rather_than_an_error",
                returns_the_miss_sentinel_rather_than_an_error,
            ),
            (
                "returns_the_first_of_two_entries_sharing_a_name",
                returns_the_first_of_two_entries_sharing_a_name,
            ),
            (
                "accepts_a_table_with_no_entries",
                accepts_a_table_with_no_entries,
            ),
            (
                "reads_only_the_low_halfword_of_the_count_field",
                reads_only_the_low_halfword_of_the_count_field,
            ),
            (
                "reports_trailing_slack_without_rejecting_it",
                reports_trailing_slack_without_rejecting_it,
            ),
            (
                "reports_a_name_field_with_no_terminator",
                reports_a_name_field_with_no_terminator,
            ),
            (
                "accepts_a_count_that_exactly_fills_the_resource",
                accepts_a_count_that_exactly_fills_the_resource,
            ),
        ]);
    }
}
