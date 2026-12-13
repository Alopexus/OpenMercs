//! `FTBL` formation templates.
//!
//! A `STAR` record names a formation; this is the record that defines one. A
//! template is a name and up to eight slots, each slot an offset and a heading.
//! It is a **relative** template: the offsets are in the frame of the group's
//! formation anchor, and turning them into world positions needs the anchor's
//! placement. See `docs/formats/bwd-formation-tables.md` and
//! `docs/behavior/group-placement-and-formations.md`.
//!
//! Nothing here converts, scales, or rotates anything. The heading is returned
//! as the authored `16.16` integer, because the conversion belongs to the layer
//! that also knows the anchor.

use serde::Serialize;

/// Chunk tag.
pub const FORMATION_TAG: &str = "FTBL";
/// Bytes before the first slot: the eight-byte chunk header and the name.
pub const FORMATION_SLOT_OFFSET: usize = 0x18;
/// Offset of the name inside the chunk.
pub const FORMATION_NAME_OFFSET: usize = 0x08;
/// Bytes the loader copies for the name.
pub const FORMATION_NAME_LEN: usize = 0x10;
/// Bytes per slot: three `i32`.
pub const FORMATION_SLOT_LEN: usize = 0x0c;
/// The most slots the loader accepts. A chunk declaring more is refused whole.
pub const FORMATION_SLOT_CAPACITY: usize = 8;
/// The most templates the runtime table holds. A `FTBL` arriving when the table
/// is full is refused, and the load continues without it.
pub const FORMATION_TABLE_CAPACITY: usize = 0x20;

/// One slot of a formation template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FormationSlot {
    /// Slot index, which is also the index the runtime assigns to a member.
    pub slot: usize,
    /// `+0x00` of the slot record, converted to a float with no scale. World
    /// units along X, relative to the formation anchor.
    pub offset_x: i32,
    /// `+0x04`, likewise. World units along Z.
    pub offset_z: i32,
    /// `+0x08`, a `16.16` fixed-point quantity: the loader multiplies it by
    /// `1/65536` exactly as `NAVP +0x14` and the `BLKX` rotations are. It reaches
    /// the member's Y rotation directly, so it is an **absolute** heading and not
    /// an offset from the anchor's; see the behaviour specification.
    pub heading_16_16: i32,
}

impl FormationSlot {
    /// The heading in whole units of the authored quantity, that is degrees.
    pub fn heading(&self) -> f32 {
        self.heading_16_16 as f32 / 65536.0
    }
}

/// One `FTBL` chunk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FormationTable {
    pub chunk_offset: u64,
    /// `+0x08`, bounded to the `0x10` bytes the loader copies. `STAR` matches it
    /// case-insensitively, and the two namespaces do not agree on case, so a
    /// comparison must fold it. It is returned as stored.
    pub name: String,
    /// True when no terminator exists inside the name field.
    pub name_unterminated: bool,
    pub slots: Vec<FormationSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormationError {
    /// The chunk is shorter than a header plus a name.
    TruncatedChunk {
        offset: u64,
        actual: usize,
    },
    ChunkTagMismatch {
        offset: u64,
        actual: String,
    },
    /// The declared size disagrees with the bytes handed in.
    DeclaredSizeMismatch {
        offset: u64,
        declared: usize,
        actual: usize,
    },
    /// The slot count the loader computes exceeds what it accepts. The original
    /// refuses the whole chunk in this case rather than truncating it, and so
    /// does this reader.
    TooManySlots {
        offset: u64,
        slots: usize,
    },
    /// Payload bytes after the last complete slot. The loader's division floors
    /// and would silently ignore them.
    TrailingBytes {
        offset: u64,
        trailing: usize,
    },
}

impl std::fmt::Display for FormationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TruncatedChunk { offset, actual } => write!(
                formatter,
                "FTBL at {offset:#x} is {actual} bytes, shorter than a header and a name"
            ),
            Self::ChunkTagMismatch { offset, actual } => {
                write!(formatter, "chunk at {offset:#x} is {actual:?}, not FTBL")
            }
            Self::DeclaredSizeMismatch {
                offset,
                declared,
                actual,
            } => write!(
                formatter,
                "FTBL at {offset:#x} declares {declared} bytes and {actual} were supplied"
            ),
            Self::TooManySlots { offset, slots } => write!(
                formatter,
                "FTBL at {offset:#x} declares {slots} slots, above the {FORMATION_SLOT_CAPACITY} the loader accepts"
            ),
            Self::TrailingBytes { offset, trailing } => write!(
                formatter,
                "FTBL at {offset:#x} has {trailing} payload bytes after its last complete slot"
            ),
        }
    }
}

impl std::error::Error for FormationError {}

/// Reads one `FTBL` chunk.
pub fn parse(chunk: &[u8], chunk_offset: u64) -> Result<FormationTable, FormationError> {
    if chunk.len() < FORMATION_SLOT_OFFSET {
        return Err(FormationError::TruncatedChunk {
            offset: chunk_offset,
            actual: chunk.len(),
        });
    }
    if &chunk[0..4] != FORMATION_TAG.as_bytes() {
        return Err(FormationError::ChunkTagMismatch {
            offset: chunk_offset,
            actual: String::from_utf8_lossy(&chunk[0..4]).into_owned(),
        });
    }
    let declared = u32::from_le_bytes(chunk[4..8].try_into().expect("checked range")) as usize;
    if declared != chunk.len() {
        return Err(FormationError::DeclaredSizeMismatch {
            offset: chunk_offset,
            declared,
            actual: chunk.len(),
        });
    }
    let payload = chunk.len() - FORMATION_SLOT_OFFSET;
    let count = payload / FORMATION_SLOT_LEN;
    if count > FORMATION_SLOT_CAPACITY {
        return Err(FormationError::TooManySlots {
            offset: chunk_offset,
            slots: count,
        });
    }
    let trailing = payload % FORMATION_SLOT_LEN;
    if trailing != 0 {
        return Err(FormationError::TrailingBytes {
            offset: chunk_offset,
            trailing,
        });
    }
    let field = &chunk[FORMATION_NAME_OFFSET..FORMATION_NAME_OFFSET + FORMATION_NAME_LEN];
    let (name, name_unterminated) = match field.iter().position(|byte| *byte == 0) {
        Some(end) => (String::from_utf8_lossy(&field[..end]).into_owned(), false),
        None => (String::from_utf8_lossy(field).into_owned(), true),
    };
    let mut slots = Vec::with_capacity(count);
    for slot in 0..count {
        let base = FORMATION_SLOT_OFFSET + slot * FORMATION_SLOT_LEN;
        slots.push(FormationSlot {
            slot,
            offset_x: i32_at(chunk, base),
            offset_z: i32_at(chunk, base + 4),
            heading_16_16: i32_at(chunk, base + 8),
        });
    }
    Ok(FormationTable {
        chunk_offset,
        name,
        name_unterminated,
        slots,
    })
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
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

    fn chunk(name: &str, slots: &[(i32, i32, i32)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(FORMATION_TAG.as_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        let mut field = [0_u8; FORMATION_NAME_LEN];
        let source = name.as_bytes();
        field[..source.len()].copy_from_slice(source);
        bytes.extend_from_slice(&field);
        for (x, z, heading) in slots {
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&z.to_le_bytes());
            bytes.extend_from_slice(&heading.to_le_bytes());
        }
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes
    }

    fn reads_a_template_with_its_slots() {
        let bytes = chunk("star", &[(0, 0, 0), (-500, 1_200, 90 * 65_536)]);
        let table = parse(&bytes, 0).expect("template should read");
        assert_eq!(table.name, "star");
        assert!(!table.name_unterminated);
        assert_eq!(table.slots.len(), 2);
        assert_eq!(table.slots[1].offset_x, -500);
        assert_eq!(table.slots[1].offset_z, 1_200);
        assert_eq!(table.slots[1].heading(), 90.0);
        assert_eq!(table.slots[1].slot, 1);
    }

    /// A template may legitimately name no slot at all: the loader's own gate is
    /// `count < 9`, which zero satisfies.
    fn accepts_a_template_with_no_slots() {
        let bytes = chunk("empty", &[]);
        let table = parse(&bytes, 0).expect("an empty template should read");
        assert!(table.slots.is_empty());
    }

    fn refuses_more_slots_than_the_loader_accepts() {
        let slots = vec![(0, 0, 0); FORMATION_SLOT_CAPACITY + 1];
        let bytes = chunk("wide", &slots);
        assert!(matches!(
            parse(&bytes, 0x40),
            Err(FormationError::TooManySlots {
                offset: 0x40,
                slots: 9
            })
        ));
    }

    /// The loader's slot count is a floored division, so a partial slot is
    /// invisible to it. Reporting it is the deliberate divergence.
    fn reports_a_partial_slot_rather_than_ignoring_it() {
        let mut bytes = chunk("odd", &[(1, 2, 3)]);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        assert!(matches!(
            parse(&bytes, 0),
            Err(FormationError::TrailingBytes { trailing: 4, .. })
        ));
    }

    fn refuses_a_chunk_too_short_to_hold_a_name() {
        let mut bytes = FORMATION_TAG.as_bytes().to_vec();
        bytes.extend_from_slice(&12_u32.to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        assert!(matches!(
            parse(&bytes, 0),
            Err(FormationError::TruncatedChunk { actual: 12, .. })
        ));
    }

    fn reports_an_unterminated_name() {
        let bytes = chunk("0123456789abcdef", &[(0, 0, 0)]);
        let table = parse(&bytes, 0).expect("template should read");
        assert!(table.name_unterminated);
        assert_eq!(table.name, "0123456789abcdef");
    }

    /// **The tests' audit, 2026-12-09: 6 tests folded into one table** of
    /// independent rows (the facts of `parse` over a formation chunk). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_formation_chunk_reads_as_these_rows_say() {
        run_rows(&[
            (
                "reads_a_template_with_its_slots",
                reads_a_template_with_its_slots,
            ),
            (
                "accepts_a_template_with_no_slots",
                accepts_a_template_with_no_slots,
            ),
            (
                "refuses_more_slots_than_the_loader_accepts",
                refuses_more_slots_than_the_loader_accepts,
            ),
            (
                "reports_a_partial_slot_rather_than_ignoring_it",
                reports_a_partial_slot_rather_than_ignoring_it,
            ),
            (
                "refuses_a_chunk_too_short_to_hold_a_name",
                refuses_a_chunk_too_short_to_hold_a_name,
            ),
            ("reports_an_unterminated_name", reports_an_unterminated_name),
        ]);
    }
}
