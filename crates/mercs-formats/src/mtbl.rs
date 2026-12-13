use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const HEADER_LEN: usize = 0x26;
pub const RECORD_LEN: usize = 0x97;
pub const DEPENDENCY_COUNT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissionTable {
    pub group_index: i32,
    pub group_deadline_seconds: i32,
    pub success_metadata: i16,
    pub success_token: String,
    pub failure_metadata: i16,
    pub failure_token: String,
    pub records: Vec<MissionObjective>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissionObjective {
    pub kind_mask: u32,
    pub visibility: ObjectiveVisibility,
    pub unknown_05: u8,
    pub dependency_mode: DependencyMode,
    pub unknown_07_09: [u8; 3],
    pub dependencies: Vec<ObjectiveDependency>,
    pub deadline_seconds: i32,
    /// `+0x2E`: **the objective's kind as the mission result reports it**, the
    /// byte the runtime copies to its record `+0x3B` and the result writer
    /// puts in each objective's `+0x04`, which settlement pays by (1, 2 and 4
    /// name the contract's three rates; 0 and 8 pay nothing). Not the kind
    /// mask at `+0x00`. The installed original's own result file carries
    /// exactly these bytes for its four objectives, and across the archive's
    /// 3,231 records the byte takes only 0, 1, 2, 4 and 8.
    pub result_kind: u8,
    pub requirement: ObjectiveRequirement,
    pub actor_limit: u8,
    pub assignment_mode: u8,
    pub success_metadata: i16,
    pub success_token: String,
    pub failure_metadata: i16,
    pub failure_token: String,
    pub key_metadata: i16,
    pub key: String,
    pub target_group: i16,
    pub target_record: i16,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ObjectiveVisibility {
    Hidden,
    Visible,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum DependencyMode {
    Any,
    All,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ObjectiveRequirement {
    Mandatory,
    Optional,
    Neither,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum DependencyRelation {
    Unused,
    Complete,
    Succeeded,
    Failed,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ObjectiveDependency {
    pub relation: DependencyRelation,
    pub record: u8,
    pub group: u8,
    pub unknown_03: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionTableError {
    TruncatedHeader,
    InvalidTag,
    DeclaredSizeMismatch { declared: usize, actual: usize },
    InvalidRecordArea { bytes: usize },
    InvalidString { offset: usize, length: usize },
}

impl Display for MissionTableError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => write!(formatter, "MTBL header is truncated"),
            Self::InvalidTag => write!(formatter, "invalid MTBL tag"),
            Self::DeclaredSizeMismatch { declared, actual } => write!(
                formatter,
                "MTBL declares {declared} bytes, but slice contains {actual}"
            ),
            Self::InvalidRecordArea { bytes } => write!(
                formatter,
                "MTBL record area has {bytes} bytes, not a multiple of {RECORD_LEN}"
            ),
            Self::InvalidString { offset, length } => write!(
                formatter,
                "MTBL string at offset {offset} has no terminator within {length} bytes"
            ),
        }
    }
}

impl Error for MissionTableError {}

pub fn parse(bytes: &[u8]) -> Result<MissionTable, MissionTableError> {
    if bytes.len() < HEADER_LEN {
        return Err(MissionTableError::TruncatedHeader);
    }
    if bytes.get(0..4) != Some(b"MTBL") {
        return Err(MissionTableError::InvalidTag);
    }
    let declared = usize::try_from(u32_at(bytes, 4)).unwrap_or(usize::MAX);
    if declared != bytes.len() {
        return Err(MissionTableError::DeclaredSizeMismatch {
            declared,
            actual: bytes.len(),
        });
    }
    let record_bytes = bytes.len() - HEADER_LEN;
    if record_bytes % RECORD_LEN != 0 {
        return Err(MissionTableError::InvalidRecordArea {
            bytes: record_bytes,
        });
    }

    let mut records = Vec::with_capacity(record_bytes / RECORD_LEN);
    for index in 0..record_bytes / RECORD_LEN {
        records.push(parse_record(bytes, HEADER_LEN + index * RECORD_LEN)?);
    }
    Ok(MissionTable {
        group_index: i32_at(bytes, 8),
        group_deadline_seconds: i32_at(bytes, 0x0c),
        success_metadata: i16_at(bytes, 0x10),
        success_token: fixed_string(bytes, 0x12, 9)?,
        failure_metadata: i16_at(bytes, 0x1b),
        failure_token: fixed_string(bytes, 0x1d, 9)?,
        records,
    })
}

fn parse_record(bytes: &[u8], offset: usize) -> Result<MissionObjective, MissionTableError> {
    let mut dependencies = Vec::with_capacity(DEPENDENCY_COUNT);
    for index in 0..DEPENDENCY_COUNT {
        let item = offset + 0x0a + index * 4;
        dependencies.push(ObjectiveDependency {
            relation: match bytes[item] {
                b'I' | 0xff => DependencyRelation::Unused,
                b'C' => DependencyRelation::Complete,
                b'S' => DependencyRelation::Succeeded,
                b'F' => DependencyRelation::Failed,
                value => DependencyRelation::Unknown(value),
            },
            record: bytes[item + 1],
            group: bytes[item + 2],
            unknown_03: bytes[item + 3],
        });
    }
    Ok(MissionObjective {
        kind_mask: u32_at(bytes, offset),
        visibility: match bytes[offset + 4] {
            b'H' => ObjectiveVisibility::Hidden,
            b'V' => ObjectiveVisibility::Visible,
            value => ObjectiveVisibility::Unknown(value),
        },
        unknown_05: bytes[offset + 5],
        dependency_mode: match bytes[offset + 6] {
            0 => DependencyMode::Any,
            1 => DependencyMode::All,
            value => DependencyMode::Unknown(value),
        },
        unknown_07_09: bytes[offset + 7..offset + 10]
            .try_into()
            .expect("fixed checked record"),
        dependencies,
        deadline_seconds: i32_at(bytes, offset + 0x2a),
        result_kind: bytes[offset + 0x2e],
        requirement: match bytes[offset + 0x2f] {
            b'M' => ObjectiveRequirement::Mandatory,
            b'O' => ObjectiveRequirement::Optional,
            b'N' => ObjectiveRequirement::Neither,
            value => ObjectiveRequirement::Unknown(value),
        },
        actor_limit: bytes[offset + 0x30],
        assignment_mode: bytes[offset + 0x31],
        success_metadata: i16_at(bytes, offset + 0x32),
        success_token: fixed_string(bytes, offset + 0x34, 9)?,
        failure_metadata: i16_at(bytes, offset + 0x3d),
        failure_token: fixed_string(bytes, offset + 0x3f, 9)?,
        key_metadata: i16_at(bytes, offset + 0x48),
        key: fixed_string(bytes, offset + 0x4a, 9)?,
        target_group: i16_at(bytes, offset + 0x53),
        target_record: i16_at(bytes, offset + 0x55),
        description: fixed_string(bytes, offset + 0x57, 64)?,
    })
}

fn fixed_string(bytes: &[u8], offset: usize, length: usize) -> Result<String, MissionTableError> {
    let field = &bytes[offset..offset + length];
    let end = field
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(MissionTableError::InvalidString { offset, length })?;
    Ok(String::from_utf8_lossy(&field[..end]).into_owned())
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

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_LEN + RECORD_LEN];
        bytes[0..4].copy_from_slice(b"MTBL");
        let length = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&length.to_le_bytes());
        bytes[8..12].copy_from_slice(&2_i32.to_le_bytes());
        bytes[12..16].copy_from_slice(&300_i32.to_le_bytes());
        bytes[0x12..0x16].copy_from_slice(b"ok\0\0");
        bytes[0x1d..0x22].copy_from_slice(b"fail\0");
        let record = HEADER_LEN;
        bytes[record..record + 4].copy_from_slice(&0x100_u32.to_le_bytes());
        bytes[record + 4] = b'V';
        bytes[record + 6] = 1;
        for index in 0..DEPENDENCY_COUNT {
            let item = record + 0x0a + index * 4;
            bytes[item] = 0xff;
            bytes[item + 1] = 0xff;
            bytes[item + 2] = 0xff;
        }
        bytes[record + 0x0a] = b'S';
        bytes[record + 0x0b] = 3;
        bytes[record + 0x0c] = 1;
        bytes[record + 0x2a..record + 0x2e].copy_from_slice(&60_i32.to_le_bytes());
        bytes[record + 0x2f] = b'M';
        bytes[record + 0x30] = 2;
        bytes[record + 0x34..record + 0x38].copy_from_slice(b"win\0");
        bytes[record + 0x3f..record + 0x44].copy_from_slice(b"lose\0");
        bytes[record + 0x4a..record + 0x4f].copy_from_slice(b"goal\0");
        bytes[record + 0x53..record + 0x55].copy_from_slice(&1_i16.to_le_bytes());
        bytes[record + 0x55..record + 0x57].copy_from_slice(&3_i16.to_le_bytes());
        bytes[record + 0x57..record + 0x5f].copy_from_slice(b"Proceed\0");
        bytes
    }

    #[test]
    fn parses_the_fixed_header_record_and_dependencies() {
        let table = parse(&fixture()).unwrap();
        assert_eq!(table.group_index, 2);
        assert_eq!(table.group_deadline_seconds, 300);
        assert_eq!(table.records.len(), 1);
        let record = &table.records[0];
        assert_eq!(record.kind_mask, 0x100);
        assert_eq!(record.visibility, ObjectiveVisibility::Visible);
        assert_eq!(record.dependency_mode, DependencyMode::All);
        assert_eq!(
            record.dependencies[0].relation,
            DependencyRelation::Succeeded
        );
        assert_eq!(record.dependencies[0].record, 3);
        assert_eq!(record.dependencies[0].group, 1);
        assert_eq!(record.deadline_seconds, 60);
        assert_eq!(record.requirement, ObjectiveRequirement::Mandatory);
        assert_eq!(record.key, "goal");
        assert_eq!(record.description, "Proceed");
    }

    #[test]
    fn rejects_non_integral_record_areas() {
        let mut bytes = fixture();
        bytes.push(0);
        let length = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&length.to_le_bytes());
        assert_eq!(
            parse(&bytes),
            Err(MissionTableError::InvalidRecordArea {
                bytes: RECORD_LEN + 1
            })
        );
    }
}
