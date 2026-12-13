//! Outer container index for `DATABASE.MW2`.
//!
//! The file begins with a little-endian item count followed by that many
//! absolute little-endian offsets. Item lengths are derived from the next
//! offset, with the final item extending to end-of-file.

use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatabaseIndex {
    pub header_size: u64,
    pub file_size: u64,
    pub items: Vec<DatabaseItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatabaseItem {
    /// One-based ID used by the legacy accessor.
    pub id: u32,
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseError(String);

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for DatabaseError {}

pub fn scan(bytes: &[u8]) -> Result<DatabaseIndex, DatabaseError> {
    let count = usize_from_u32(read_u32(bytes, 0)?)?;
    let table_bytes = count
        .checked_mul(4)
        .ok_or_else(|| DatabaseError("offset-table size overflow".to_owned()))?;
    let header_size = 4_usize
        .checked_add(table_bytes)
        .ok_or_else(|| DatabaseError("header size overflow".to_owned()))?;
    if header_size > bytes.len() {
        return fail("offset table exceeds file size");
    }

    let mut offsets = Vec::with_capacity(count);
    for index in 0..count {
        let table_offset = 4 + index * 4;
        offsets.push(usize_from_u32(read_u32(bytes, table_offset)?)?);
    }

    if let Some(first) = offsets.first()
        && *first < header_size
    {
        return fail("first item overlaps the database header");
    }

    let mut items = Vec::with_capacity(count);
    for (index, &offset) in offsets.iter().enumerate() {
        if offset > bytes.len() {
            return fail(&format!("item {} starts beyond end-of-file", index + 1));
        }
        let end = offsets.get(index + 1).copied().unwrap_or(bytes.len());
        if end < offset {
            return fail(&format!("item offsets decrease at item {}", index + 1));
        }
        if end > bytes.len() {
            return fail(&format!("item {} ends beyond end-of-file", index + 1));
        }
        items.push(DatabaseItem {
            id: u32::try_from(index + 1)
                .map_err(|_| DatabaseError("item ID overflow".to_owned()))?,
            offset: offset as u64,
            size: (end - offset) as u64,
        });
    }

    Ok(DatabaseIndex {
        header_size: header_size as u64,
        file_size: bytes.len() as u64,
        items,
    })
}

pub fn item<'a>(
    bytes: &'a [u8],
    index: &DatabaseIndex,
    id: u32,
) -> Result<&'a [u8], DatabaseError> {
    let zero_based = id
        .checked_sub(1)
        .ok_or_else(|| DatabaseError("database item IDs are one-based".to_owned()))?;
    let record = index
        .items
        .get(usize_from_u32(zero_based)?)
        .ok_or_else(|| DatabaseError(format!("database item ID {id} is out of range")))?;
    let start = usize::try_from(record.offset)
        .map_err(|_| DatabaseError("item offset does not fit this platform".to_owned()))?;
    let size = usize::try_from(record.size)
        .map_err(|_| DatabaseError("item size does not fit this platform".to_owned()))?;
    let end = start
        .checked_add(size)
        .ok_or_else(|| DatabaseError("item range overflow".to_owned()))?;
    bytes
        .get(start..end)
        .ok_or_else(|| DatabaseError("indexed item range exceeds file size".to_owned()))
}

pub fn decompress(item: &[u8], output_limit: usize) -> Result<Vec<u8>, DatabaseError> {
    let output_size = usize_from_u32(read_u32(item, 0)?)?;
    if output_size > output_limit {
        return fail(&format!(
            "declared decompressed size {output_size} exceeds limit {output_limit}"
        ));
    }

    let mut input_position = 4_usize;
    let mut output = Vec::with_capacity(output_size);
    let mut dictionary = [0_u8; 4096];
    let mut dictionary_position = 0_usize;
    let mut flags = 2_u16;

    while output.len() < output_size {
        flags >>= 1;
        if flags == 1 {
            let next = *item
                .get(input_position)
                .ok_or_else(|| DatabaseError("compressed flag stream is truncated".to_owned()))?;
            input_position += 1;
            flags = u16::from(next) | 0x100;
        }

        if flags & 1 != 0 {
            let value = *item.get(input_position).ok_or_else(|| {
                DatabaseError("compressed literal stream is truncated".to_owned())
            })?;
            input_position += 1;
            dictionary[dictionary_position] = value;
            dictionary_position = (dictionary_position + 1) & 0x0fff;
            output.push(value);
        } else {
            let low =
                u16::from(*item.get(input_position).ok_or_else(|| {
                    DatabaseError("compressed match stream is truncated".to_owned())
                })?);
            let high =
                u16::from(*item.get(input_position + 1).ok_or_else(|| {
                    DatabaseError("compressed match stream is truncated".to_owned())
                })?);
            input_position += 2;
            let token = low | (high << 8);
            let mut source = usize::from(token & 0x0fff);
            let length = usize::from(token >> 12) + 3;
            if length > output_size - output.len() {
                return fail("compressed match exceeds declared output size");
            }
            for _ in 0..length {
                let value = dictionary[source];
                source = (source + 1) & 0x0fff;
                dictionary[dictionary_position] = value;
                dictionary_position = (dictionary_position + 1) & 0x0fff;
                output.push(value);
            }
        }
    }

    Ok(output)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, DatabaseError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| DatabaseError("offset overflow".to_owned()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| DatabaseError("unexpected end of file".to_owned()))?;
    Ok(u32::from_le_bytes(
        slice.try_into().expect("length checked"),
    ))
}

fn usize_from_u32(value: u32) -> Result<usize, DatabaseError> {
    usize::try_from(value)
        .map_err(|_| DatabaseError("offset does not fit this platform".to_owned()))
}

fn fail<T>(message: &str) -> Result<T, DatabaseError> {
    Err(DatabaseError(message.to_owned()))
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

    #[test]
    fn parses_two_items() {
        let bytes = [
            2, 0, 0, 0, // count
            12, 0, 0, 0, // item 1 offset
            15, 0, 0, 0, // item 2 offset
            1, 2, 3, // item 1
            4, 5, // item 2
        ];
        assert_eq!(
            scan(&bytes).unwrap(),
            DatabaseIndex {
                header_size: 12,
                file_size: 17,
                items: vec![
                    DatabaseItem {
                        id: 1,
                        offset: 12,
                        size: 3,
                    },
                    DatabaseItem {
                        id: 2,
                        offset: 15,
                        size: 2,
                    },
                ],
            }
        );
    }

    fn rejects_a_truncated_offset_table() {
        assert_eq!(
            scan(&[2, 0, 0, 0, 8, 0, 0, 0]).unwrap_err().to_string(),
            "offset table exceeds file size"
        );
    }

    fn rejects_decreasing_offsets() {
        let bytes = [2, 0, 0, 0, 12, 0, 0, 0, 11, 0, 0, 0];
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "item offsets decrease at item 1"
        );
    }

    fn decompresses_literals() {
        let compressed = [3, 0, 0, 0, 0x07, b'A', b'B', b'C'];
        assert_eq!(decompress(&compressed, 16).unwrap(), b"ABC");
    }

    fn decompresses_a_dictionary_match() {
        let compressed = [6, 0, 0, 0, 0x07, b'A', b'B', b'C', 0, 0];
        assert_eq!(decompress(&compressed, 16).unwrap(), b"ABCABC");
    }

    fn rejects_output_beyond_the_configured_limit() {
        let compressed = [17, 0, 0, 0];
        assert_eq!(
            decompress(&compressed, 16).unwrap_err().to_string(),
            "declared decompressed size 17 exceeds limit 16"
        );
    }

    /// **The tests' audit, 2026-12-09: 5 tests folded into one table** of
    /// independent rows (the refusals of `scan` and the facts of `decompress`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_database_scans_and_decompresses_as_these_rows_say() {
        run_rows(&[
            (
                "rejects_a_truncated_offset_table",
                rejects_a_truncated_offset_table,
            ),
            ("rejects_decreasing_offsets", rejects_decreasing_offsets),
            ("decompresses_literals", decompresses_literals),
            (
                "decompresses_a_dictionary_match",
                decompresses_a_dictionary_match,
            ),
            (
                "rejects_output_beyond_the_configured_limit",
                rejects_output_beyond_the_configured_limit,
            ),
        ]);
    }
}
