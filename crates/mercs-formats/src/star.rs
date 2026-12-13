use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const HEADER_LEN: usize = 8;
pub const RECORD_LEN: usize = 0x18;
pub const FORMATION_NAME_LEN: usize = 0x10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarTable {
    pub records: Vec<StarRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarRecord {
    pub team_identity: u32,
    pub allegiance: StarAllegiance,
    pub formation_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum StarAllegiance {
    PlayerAligned,
    Opposing,
    Neutral,
    Unknown(u32),
}

impl StarAllegiance {
    pub fn from_legacy(value: u32) -> Self {
        match value {
            0 => Self::PlayerAligned,
            1 => Self::Opposing,
            2 => Self::Neutral,
            _ => Self::Unknown(value),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StarError {
    TruncatedHeader,
    InvalidTag,
    DeclaredSizeMismatch { declared: usize, actual: usize },
    InvalidRecordArea { bytes: usize },
    InvalidFormationName { record: usize },
}

impl Display for StarError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => write!(formatter, "STAR header is truncated"),
            Self::InvalidTag => write!(formatter, "invalid STAR tag"),
            Self::DeclaredSizeMismatch { declared, actual } => write!(
                formatter,
                "STAR declares {declared} bytes, but slice contains {actual}"
            ),
            Self::InvalidRecordArea { bytes } => write!(
                formatter,
                "STAR record area has {bytes} bytes, not a multiple of {RECORD_LEN}"
            ),
            Self::InvalidFormationName { record } => write!(
                formatter,
                "STAR formation name in record {record} has no terminator"
            ),
        }
    }
}

impl Error for StarError {}

pub fn parse(bytes: &[u8]) -> Result<StarTable, StarError> {
    if bytes.len() < HEADER_LEN {
        return Err(StarError::TruncatedHeader);
    }
    if bytes.get(0..4) != Some(b"STAR") {
        return Err(StarError::InvalidTag);
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().expect("checked header")) as usize;
    if declared != bytes.len() {
        return Err(StarError::DeclaredSizeMismatch {
            declared,
            actual: bytes.len(),
        });
    }
    let record_bytes = declared - HEADER_LEN;
    if record_bytes % RECORD_LEN != 0 {
        return Err(StarError::InvalidRecordArea {
            bytes: record_bytes,
        });
    }

    let mut records = Vec::with_capacity(record_bytes / RECORD_LEN);
    for record in 0..record_bytes / RECORD_LEN {
        let offset = HEADER_LEN + record * RECORD_LEN;
        let name_bytes = &bytes[offset + 8..offset + 8 + FORMATION_NAME_LEN];
        let length = name_bytes
            .iter()
            .position(|value| *value == 0)
            .ok_or(StarError::InvalidFormationName { record })?;
        records.push(StarRecord {
            team_identity: u32::from_le_bytes(
                bytes[offset..offset + 4]
                    .try_into()
                    .expect("checked record"),
            ),
            allegiance: StarAllegiance::from_legacy(u32::from_le_bytes(
                bytes[offset + 4..offset + 8]
                    .try_into()
                    .expect("checked record"),
            )),
            formation_name: String::from_utf8_lossy(&name_bytes[..length]).into_owned(),
        });
    }
    Ok(StarTable { records })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_identity_allegiance_and_formation() {
        let mut bytes = vec![0; HEADER_LEN + RECORD_LEN];
        bytes[0..4].copy_from_slice(b"STAR");
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&7_u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..22].copy_from_slice(b"WEDGE\0");
        let table = parse(&bytes).unwrap();
        assert_eq!(table.records[0].team_identity, 7);
        assert_eq!(table.records[0].allegiance, StarAllegiance::Opposing);
        assert_eq!(table.records[0].formation_name, "WEDGE");
    }

    #[test]
    fn rejects_partial_records() {
        let bytes = [b'S', b'T', b'A', b'R', 9, 0, 0, 0, 0];
        assert_eq!(
            parse(&bytes),
            Err(StarError::InvalidRecordArea { bytes: 1 })
        );
    }
}
