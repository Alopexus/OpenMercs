use serde::Serialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const HEADER_LEN: usize = 12;
pub const CHUNK_HEADER_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjHeader {
    pub magic: String,
    pub declared_size: u32,
    /// The meaning of this field has not yet been established.
    pub unknown_08: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjChunk {
    pub tag: String,
    pub offset: u64,
    pub data_offset: u64,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjFile {
    pub file_size: u64,
    pub header: PrjHeader,
    pub chunks: Vec<PrjChunk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjScan {
    pub file_size: u64,
    pub header: PrjHeader,
    pub chunks: Vec<PrjChunk>,
    pub complete: bool,
    pub issue: Option<PrjIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjIssue {
    pub offset: u64,
    pub message: String,
}

impl PrjScan {
    pub fn chunk_counts(&self) -> BTreeMap<String, usize> {
        summarize_counts(&self.chunks)
    }

    pub fn chunk_bytes(&self) -> BTreeMap<String, u64> {
        summarize_bytes(&self.chunks)
    }
}

impl PrjFile {
    pub fn chunk_counts(&self) -> BTreeMap<String, usize> {
        summarize_counts(&self.chunks)
    }

    pub fn chunk_bytes(&self) -> BTreeMap<String, u64> {
        summarize_bytes(&self.chunks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrjError {
    HeaderTooShort {
        actual: usize,
    },
    InvalidMagic {
        actual: [u8; 4],
    },
    DeclaredSizeMismatch {
        declared: u64,
        actual: u64,
    },
    TruncatedChunkHeader {
        offset: usize,
        remaining: usize,
    },
    InvalidChunkTag {
        offset: usize,
        actual: [u8; 4],
    },
    ChunkOutOfBounds {
        offset: usize,
        size: u32,
        file_size: usize,
    },
}

impl Display for PrjError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort { actual } => write!(
                formatter,
                "PRJ header requires {HEADER_LEN} bytes, found {actual}"
            ),
            Self::InvalidMagic { actual } => {
                write!(formatter, "invalid PRJ magic: {}", escaped_tag(*actual))
            }
            Self::DeclaredSizeMismatch { declared, actual } => write!(
                formatter,
                "PRJ declared total size is {declared} bytes, actual size is {actual} bytes"
            ),
            Self::TruncatedChunkHeader { offset, remaining } => write!(
                formatter,
                "truncated PRJ chunk header at offset {offset}: {remaining} bytes remain"
            ),
            Self::InvalidChunkTag { offset, actual } => write!(
                formatter,
                "invalid PRJ chunk tag at offset {offset}: {}",
                escaped_tag(*actual)
            ),
            Self::ChunkOutOfBounds {
                offset,
                size,
                file_size,
            } => write!(
                formatter,
                "PRJ chunk at offset {offset} declares {size} data bytes beyond file size {file_size}"
            ),
        }
    }
}

impl Error for PrjError {}

pub fn parse(bytes: &[u8]) -> Result<PrjFile, PrjError> {
    let scan = scan(bytes)?;
    if scan.issue.is_some() {
        // Re-run only until the recorded structural issue so callers of the
        // strict API retain the detailed typed error.
        return Err(scan_chunks(bytes).1.expect("scan recorded an issue"));
    }
    Ok(PrjFile {
        file_size: scan.file_size,
        header: scan.header,
        chunks: scan.chunks,
    })
}

/// Scans all structurally valid chunks and reports the first unresolved area.
///
/// This is useful during format research: a variant-specific construct should
/// remain visible without being silently accepted or making earlier findings
/// inaccessible. Header and total-size errors still prevent a scan.
pub fn scan(bytes: &[u8]) -> Result<PrjScan, PrjError> {
    if bytes.len() < HEADER_LEN {
        return Err(PrjError::HeaderTooShort {
            actual: bytes.len(),
        });
    }

    let magic = array_at(bytes, 0);
    if &magic != b"PROJ" {
        return Err(PrjError::InvalidMagic { actual: magic });
    }

    let declared_size = u32_at(bytes, 4);
    // Observed Titanium files encode the byte count following the first eight
    // bytes, so declared_size + 8 equals the complete file length.
    let declared_total = u64::from(declared_size) + 8;
    let actual_total = bytes.len() as u64;
    if declared_total != actual_total {
        return Err(PrjError::DeclaredSizeMismatch {
            declared: declared_total,
            actual: actual_total,
        });
    }

    let header = PrjHeader {
        magic: "PROJ".to_owned(),
        declared_size,
        unknown_08: u32_at(bytes, 8),
    };

    let (chunks, error) = scan_chunks(bytes);
    let issue = error.as_ref().map(|error| PrjIssue {
        offset: error.offset() as u64,
        message: error.to_string(),
    });

    Ok(PrjScan {
        file_size: actual_total,
        header,
        chunks,
        complete: issue.is_none(),
        issue,
    })
}

fn scan_chunks(bytes: &[u8]) -> (Vec<PrjChunk>, Option<PrjError>) {
    let mut chunks = Vec::new();
    let mut offset = HEADER_LEN;
    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < CHUNK_HEADER_LEN {
            return (
                chunks,
                Some(PrjError::TruncatedChunkHeader { offset, remaining }),
            );
        }

        let raw_tag = array_at(bytes, offset);
        if !raw_tag.iter().all(|byte| byte.is_ascii_uppercase()) {
            return (
                chunks,
                Some(PrjError::InvalidChunkTag {
                    offset,
                    actual: raw_tag,
                }),
            );
        }

        let size = u32_at(bytes, offset + 4);
        let data_offset = offset + CHUNK_HEADER_LEN;
        let Some(end) = data_offset
            .checked_add(size as usize)
            .filter(|end| *end <= bytes.len())
        else {
            return (
                chunks,
                Some(PrjError::ChunkOutOfBounds {
                    offset,
                    size,
                    file_size: bytes.len(),
                }),
            );
        };

        chunks.push(PrjChunk {
            tag: String::from_utf8_lossy(&raw_tag).into_owned(),
            offset: offset as u64,
            data_offset: data_offset as u64,
            size,
        });
        offset = end;
    }

    (chunks, None)
}

impl PrjError {
    fn offset(&self) -> usize {
        match self {
            Self::HeaderTooShort { .. }
            | Self::InvalidMagic { .. }
            | Self::DeclaredSizeMismatch { .. } => 0,
            Self::TruncatedChunkHeader { offset, .. }
            | Self::InvalidChunkTag { offset, .. }
            | Self::ChunkOutOfBounds { offset, .. } => *offset,
        }
    }
}

fn summarize_counts(chunks: &[PrjChunk]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for chunk in chunks {
        *counts.entry(chunk.tag.clone()).or_default() += 1;
    }
    counts
}

fn summarize_bytes(chunks: &[PrjChunk]) -> BTreeMap<String, u64> {
    let mut sizes = BTreeMap::new();
    for chunk in chunks {
        *sizes.entry(chunk.tag.clone()).or_default() += u64::from(chunk.size);
    }
    sizes
}

fn array_at(bytes: &[u8], offset: usize) -> [u8; 4] {
    bytes[offset..offset + 4]
        .try_into()
        .expect("validated four-byte field")
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(array_at(bytes, offset))
}

fn escaped_tag(tag: [u8; 4]) -> String {
    tag.into_iter()
        .flat_map(std::ascii::escape_default)
        .map(char::from)
        .collect()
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

    fn fixture(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut bytes = Vec::from(&b"PROJ\0\0\0\0\x62\x01\x07\x0c"[..]);
        for (tag, data) in chunks {
            bytes.extend_from_slice(*tag);
            bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(data);
        }
        let declared = (bytes.len() as u32) - 8;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes
    }

    fn parses_unaligned_chunks_and_summarizes_them() {
        let bytes = fixture(&[(b"DDIT", b"abc"), (b"DATA", b"x"), (b"DATA", b"yz")]);
        let prj = parse(&bytes).unwrap();

        assert_eq!(prj.header.unknown_08, 0x0c070162);
        assert_eq!(prj.chunks[0].offset, 12);
        assert_eq!(prj.chunks[1].offset, 23);
        assert_eq!(prj.chunk_counts()["DATA"], 2);
        assert_eq!(prj.chunk_bytes()["DATA"], 3);
    }

    fn rejects_a_chunk_that_exceeds_the_file() {
        let mut bytes = fixture(&[(b"DATA", b"a")]);
        bytes[16..20].copy_from_slice(&100_u32.to_le_bytes());

        assert!(matches!(
            parse(&bytes),
            Err(PrjError::ChunkOutOfBounds { .. })
        ));
    }

    fn rejects_a_declared_file_size_mismatch() {
        let mut bytes = fixture(&[]);
        bytes[4..8].copy_from_slice(&99_u32.to_le_bytes());

        assert!(matches!(
            parse(&bytes),
            Err(PrjError::DeclaredSizeMismatch { .. })
        ));
    }

    fn scan_preserves_valid_prefix_before_an_issue() {
        let mut bytes = fixture(&[(b"DATA", b"a"), (b"FREE", b"b")]);
        let second_tag = HEADER_LEN + CHUNK_HEADER_LEN + 1;
        bytes[second_tag] = 0x06;

        let scan = scan(&bytes).unwrap();
        assert!(!scan.complete);
        assert_eq!(scan.chunks.len(), 1);
        assert_eq!(scan.issue.unwrap().offset, second_tag as u64);
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `parse` and `scan` over a fixture project). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_project_file_reads_as_these_rows_say() {
        run_rows(&[
            (
                "parses_unaligned_chunks_and_summarizes_them",
                parses_unaligned_chunks_and_summarizes_them,
            ),
            (
                "rejects_a_chunk_that_exceeds_the_file",
                rejects_a_chunk_that_exceeds_the_file,
            ),
            (
                "rejects_a_declared_file_size_mismatch",
                rejects_a_declared_file_size_mismatch,
            ),
            (
                "scan_preserves_valid_prefix_before_an_issue",
                scan_preserves_valid_prefix_before_an_issue,
            ),
        ]);
    }
}
