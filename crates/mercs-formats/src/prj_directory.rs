use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const FILE_HEADER_LEN: usize = 12;
const CHUNK_HEADER_LEN: usize = 8;
const DIRECTORY_HEADER_LEN: usize = 14;
const GROUP_DESCRIPTOR_LEN: usize = 24;
const GROUP_INDEX_HEADER_LEN: usize = 22;
const INDEX_ENTRY_LEN: usize = 8;
const SYMBOL_ENTRY_LEN: usize = 18;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjDirectory {
    pub group_count: u16,
    pub groups: Vec<PrjGroupDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjGroupDescriptor {
    pub tag: String,
    pub index_offset: u32,
    pub index_size: u32,
    pub symbol_offset: u32,
    pub symbol_size: u32,
    pub resource_data_offset: u16,
    pub resource_size_bias: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjGroupIndex {
    pub tag: String,
    pub capacity: u16,
    pub index_high_water: u16,
    pub symbol_count: u16,
    pub resources: Vec<PrjResourceEntry>,
    pub symbols: Vec<PrjSymbol>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjResourceEntry {
    pub id: u16,
    pub stored_offset: u32,
    pub stored_size: u32,
    pub content_offset: u64,
    pub content_size: u32,
    pub legacy_read_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrjSymbol {
    pub slot: u16,
    pub name: String,
    pub resource_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrjDirectoryError {
    Truncated { context: &'static str },
    InvalidMagic,
    DeclaredSizeMismatch,
    MissingDirectory,
    InvalidTag { context: &'static str },
    ChunkOutOfBounds { context: &'static str },
    GroupNotFound { tag: String },
    GroupTagMismatch { context: &'static str },
    InvalidCapacity,
    InvalidSymbol { slot: u16 },
    InvalidResource { id: u16 },
}

impl Display for PrjDirectoryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { context } => write!(formatter, "truncated {context}"),
            Self::InvalidMagic => write!(formatter, "invalid PRJ magic"),
            Self::DeclaredSizeMismatch => {
                write!(formatter, "PRJ declared size does not match file")
            }
            Self::MissingDirectory => write!(formatter, "first PRJ chunk is not DDIT"),
            Self::InvalidTag { context } => write!(formatter, "invalid tag in {context}"),
            Self::ChunkOutOfBounds { context } => {
                write!(formatter, "{context} exceeds the PRJ file")
            }
            Self::GroupNotFound { tag } => write!(formatter, "PRJ group not found: {tag}"),
            Self::GroupTagMismatch { context } => {
                write!(formatter, "group tag mismatch in {context}")
            }
            Self::InvalidCapacity => {
                write!(formatter, "PRJ group index capacities are inconsistent")
            }
            Self::InvalidSymbol { slot } => write!(formatter, "invalid PRJ symbol in slot {slot}"),
            Self::InvalidResource { id } => write!(formatter, "invalid PRJ resource entry {id}"),
        }
    }
}

impl Error for PrjDirectoryError {}

pub fn parse_directory(bytes: &[u8]) -> Result<PrjDirectory, PrjDirectoryError> {
    validate_file(bytes)?;
    let directory_offset = FILE_HEADER_LEN;
    let directory_end = chunk_end(bytes, directory_offset, "DDIT chunk")?;
    if bytes.get(directory_offset..directory_offset + 4) != Some(b"DDIT") {
        return Err(PrjDirectoryError::MissingDirectory);
    }
    require_range(bytes, directory_offset, DIRECTORY_HEADER_LEN, "DDIT header")?;
    let group_count = u16_at(bytes, directory_offset + 12);
    let descriptors_end = directory_offset
        .checked_add(DIRECTORY_HEADER_LEN)
        .and_then(|value| value.checked_add(usize::from(group_count) * GROUP_DESCRIPTOR_LEN))
        .ok_or(PrjDirectoryError::ChunkOutOfBounds {
            context: "DDIT descriptors",
        })?;
    if descriptors_end > directory_end {
        return Err(PrjDirectoryError::ChunkOutOfBounds {
            context: "DDIT descriptors",
        });
    }

    let mut groups = Vec::with_capacity(usize::from(group_count));
    for index in 0..usize::from(group_count) {
        let offset = directory_offset + DIRECTORY_HEADER_LEN + index * GROUP_DESCRIPTOR_LEN;
        groups.push(PrjGroupDescriptor {
            tag: group_tag(bytes, offset, "DDIT group descriptor")?,
            index_offset: u32_at(bytes, offset + 4),
            index_size: u32_at(bytes, offset + 8),
            symbol_offset: u32_at(bytes, offset + 12),
            symbol_size: u32_at(bytes, offset + 16),
            resource_data_offset: u16_at(bytes, offset + 20),
            resource_size_bias: u16_at(bytes, offset + 22),
        });
    }
    Ok(PrjDirectory {
        group_count,
        groups,
    })
}

pub fn parse_group(bytes: &[u8], tag: &str) -> Result<PrjGroupIndex, PrjDirectoryError> {
    let directory = parse_directory(bytes)?;
    let descriptor = directory
        .groups
        .iter()
        .find(|group| group.tag.eq_ignore_ascii_case(tag))
        .ok_or_else(|| PrjDirectoryError::GroupNotFound {
            tag: tag.to_owned(),
        })?;

    let index_offset = usize::try_from(descriptor.index_offset).map_err(|_| {
        PrjDirectoryError::ChunkOutOfBounds {
            context: "INDX chunk",
        }
    })?;
    let symbol_offset = usize::try_from(descriptor.symbol_offset).map_err(|_| {
        PrjDirectoryError::ChunkOutOfBounds {
            context: "SYMB chunk",
        }
    })?;
    validate_chunk(
        bytes,
        index_offset,
        descriptor.index_size,
        b"INDX",
        "INDX chunk",
    )?;
    validate_chunk(
        bytes,
        symbol_offset,
        descriptor.symbol_size,
        b"SYMB",
        "SYMB chunk",
    )?;
    require_range(bytes, index_offset, GROUP_INDEX_HEADER_LEN, "INDX header")?;
    require_range(bytes, symbol_offset, GROUP_INDEX_HEADER_LEN, "SYMB header")?;

    let index_tag = group_tag(bytes, index_offset + 12, "INDX group tag")?;
    let symbol_tag = group_tag(bytes, symbol_offset + 12, "SYMB group tag")?;
    if !index_tag.eq_ignore_ascii_case(&descriptor.tag) {
        return Err(PrjDirectoryError::GroupTagMismatch { context: "INDX" });
    }
    if !symbol_tag.eq_ignore_ascii_case(&descriptor.tag) {
        return Err(PrjDirectoryError::GroupTagMismatch { context: "SYMB" });
    }

    let capacity = u16_at(bytes, index_offset + 16);
    let symbol_capacity = u16_at(bytes, symbol_offset + 16);
    if capacity == 0 || capacity != symbol_capacity {
        return Err(PrjDirectoryError::InvalidCapacity);
    }
    let index_high_water = u16_at(bytes, index_offset + 18);
    let symbol_count = u16_at(bytes, symbol_offset + 18);
    let index_bytes = usize::from(capacity) * INDEX_ENTRY_LEN;
    let symbol_bytes = usize::from(capacity) * SYMBOL_ENTRY_LEN;
    require_within_chunk(
        index_offset,
        descriptor.index_size,
        GROUP_INDEX_HEADER_LEN,
        index_bytes,
        "INDX entries",
    )?;
    require_within_chunk(
        symbol_offset,
        descriptor.symbol_size,
        GROUP_INDEX_HEADER_LEN,
        symbol_bytes,
        "SYMB entries",
    )?;

    let mut resources = Vec::new();
    for id in 1..capacity {
        let offset = index_offset + GROUP_INDEX_HEADER_LEN + usize::from(id) * INDEX_ENTRY_LEN;
        let stored_offset = u32_at(bytes, offset);
        let stored_size = u32_at(bytes, offset + 4);
        if stored_offset == 0 && stored_size == 0 {
            continue;
        }
        let content_size = stored_size
            .checked_sub(u32::from(descriptor.resource_data_offset))
            .ok_or(PrjDirectoryError::InvalidResource { id })?;
        let legacy_read_size = stored_size
            .checked_sub(u32::from(descriptor.resource_size_bias))
            .ok_or(PrjDirectoryError::InvalidResource { id })?;
        let stored_end = u64::from(stored_offset) + u64::from(stored_size);
        if stored_end > bytes.len() as u64 {
            return Err(PrjDirectoryError::InvalidResource { id });
        }
        resources.push(PrjResourceEntry {
            id,
            stored_offset,
            stored_size,
            content_offset: u64::from(stored_offset) + u64::from(descriptor.resource_data_offset),
            content_size,
            legacy_read_size,
        });
    }

    let mut symbols = Vec::with_capacity(usize::from(symbol_count));
    for slot in 0..capacity {
        let offset = symbol_offset + GROUP_INDEX_HEADER_LEN + usize::from(slot) * SYMBOL_ENTRY_LEN;
        let raw_name = &bytes[offset..offset + 16];
        let name_end = raw_name.iter().position(|byte| *byte == 0).unwrap_or(16);
        let resource_id = u16_at(bytes, offset + 16);
        if name_end == 0 && resource_id == 0 {
            continue;
        }
        if name_end == 0
            || !raw_name[..name_end].iter().all(u8::is_ascii_graphic)
            || resource_id == 0
            || resource_id >= capacity
        {
            return Err(PrjDirectoryError::InvalidSymbol { slot });
        }
        symbols.push(PrjSymbol {
            slot,
            name: String::from_utf8_lossy(&raw_name[..name_end]).into_owned(),
            resource_id,
        });
    }
    if symbols.len() != usize::from(symbol_count) {
        return Err(PrjDirectoryError::InvalidCapacity);
    }

    Ok(PrjGroupIndex {
        tag: descriptor.tag.clone(),
        capacity,
        index_high_water,
        symbol_count,
        resources,
        symbols,
    })
}

pub fn resource_content<'a>(
    bytes: &'a [u8],
    resource: &PrjResourceEntry,
) -> Result<&'a [u8], PrjDirectoryError> {
    let start = usize::try_from(resource.content_offset)
        .map_err(|_| PrjDirectoryError::InvalidResource { id: resource.id })?;
    let size = usize::try_from(resource.content_size)
        .map_err(|_| PrjDirectoryError::InvalidResource { id: resource.id })?;
    let end = start
        .checked_add(size)
        .ok_or(PrjDirectoryError::InvalidResource { id: resource.id })?;
    bytes
        .get(start..end)
        .ok_or(PrjDirectoryError::InvalidResource { id: resource.id })
}

fn validate_file(bytes: &[u8]) -> Result<(), PrjDirectoryError> {
    require_range(bytes, 0, FILE_HEADER_LEN, "PRJ header")?;
    if bytes.get(0..4) != Some(b"PROJ") {
        return Err(PrjDirectoryError::InvalidMagic);
    }
    if u64::from(u32_at(bytes, 4)) + 8 != bytes.len() as u64 {
        return Err(PrjDirectoryError::DeclaredSizeMismatch);
    }
    Ok(())
}

fn validate_chunk(
    bytes: &[u8],
    offset: usize,
    expected_size: u32,
    expected_tag: &[u8; 4],
    context: &'static str,
) -> Result<(), PrjDirectoryError> {
    let end = chunk_end(bytes, offset, context)?;
    if bytes.get(offset..offset + 4) != Some(expected_tag) {
        return Err(PrjDirectoryError::InvalidTag { context });
    }
    if end - offset != usize::try_from(expected_size).unwrap_or(usize::MAX) {
        return Err(PrjDirectoryError::ChunkOutOfBounds { context });
    }
    Ok(())
}

fn chunk_end(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<usize, PrjDirectoryError> {
    require_range(bytes, offset, CHUNK_HEADER_LEN, context)?;
    let payload_size = usize::try_from(u32_at(bytes, offset + 4))
        .map_err(|_| PrjDirectoryError::ChunkOutOfBounds { context })?;
    let end = offset
        .checked_add(CHUNK_HEADER_LEN)
        .and_then(|value| value.checked_add(payload_size))
        .ok_or(PrjDirectoryError::ChunkOutOfBounds { context })?;
    if end > bytes.len() {
        return Err(PrjDirectoryError::ChunkOutOfBounds { context });
    }
    Ok(end)
}

fn require_within_chunk(
    chunk_offset: usize,
    chunk_size: u32,
    relative_offset: usize,
    size: usize,
    context: &'static str,
) -> Result<(), PrjDirectoryError> {
    let required = relative_offset
        .checked_add(size)
        .ok_or(PrjDirectoryError::ChunkOutOfBounds { context })?;
    if required > usize::try_from(chunk_size).unwrap_or(usize::MAX)
        || chunk_offset.checked_add(required).is_none()
    {
        return Err(PrjDirectoryError::ChunkOutOfBounds { context });
    }
    Ok(())
}

fn require_range(
    bytes: &[u8],
    offset: usize,
    size: usize,
    context: &'static str,
) -> Result<(), PrjDirectoryError> {
    let Some(end) = offset.checked_add(size) else {
        return Err(PrjDirectoryError::Truncated { context });
    };
    if end > bytes.len() {
        return Err(PrjDirectoryError::Truncated { context });
    }
    Ok(())
}

fn group_tag(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<String, PrjDirectoryError> {
    require_range(bytes, offset, 4, context)?;
    let raw = &bytes[offset..offset + 4];
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(4);
    if end == 0
        || !raw[..end].iter().all(u8::is_ascii_uppercase)
        || raw[end..].iter().any(|byte| *byte != 0)
    {
        return Err(PrjDirectoryError::InvalidTag { context });
    }
    Ok(String::from_utf8_lossy(&raw[..end]).into_owned())
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("validated field"),
    )
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated field"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        const DDIT_SIZE: usize = 38;
        const INDX_SIZE: usize = GROUP_INDEX_HEADER_LEN + 3 * INDEX_ENTRY_LEN;
        const SYMB_SIZE: usize = GROUP_INDEX_HEADER_LEN + 3 * SYMBOL_ENTRY_LEN;
        const DATA_SIZE: usize = 66;
        let index_offset = FILE_HEADER_LEN + DDIT_SIZE;
        let symbol_offset = index_offset + INDX_SIZE;
        let data_offset = symbol_offset + SYMB_SIZE;
        let mut bytes = vec![0_u8; data_offset + DATA_SIZE];
        bytes[0..4].copy_from_slice(b"PROJ");
        bytes[8..12].copy_from_slice(&0x0c070162_u32.to_le_bytes());

        bytes[12..16].copy_from_slice(b"DDIT");
        bytes[16..20].copy_from_slice(&30_u32.to_le_bytes());
        bytes[24..26].copy_from_slice(&1_u16.to_le_bytes());
        bytes[26..30].copy_from_slice(b"MEK\0");
        bytes[30..34].copy_from_slice(&(index_offset as u32).to_le_bytes());
        bytes[34..38].copy_from_slice(&(INDX_SIZE as u32).to_le_bytes());
        bytes[38..42].copy_from_slice(&(symbol_offset as u32).to_le_bytes());
        bytes[42..46].copy_from_slice(&(SYMB_SIZE as u32).to_le_bytes());
        bytes[46..48].copy_from_slice(&62_u16.to_le_bytes());
        bytes[48..50].copy_from_slice(&58_u16.to_le_bytes());

        write_group_chunk(&mut bytes, index_offset, b"INDX", INDX_SIZE, 3, 2);
        let entry = index_offset + GROUP_INDEX_HEADER_LEN + INDEX_ENTRY_LEN;
        bytes[entry..entry + 4].copy_from_slice(&(data_offset as u32).to_le_bytes());
        bytes[entry + 4..entry + 8].copy_from_slice(&(DATA_SIZE as u32).to_le_bytes());

        write_group_chunk(&mut bytes, symbol_offset, b"SYMB", SYMB_SIZE, 3, 1);
        let symbol = symbol_offset + GROUP_INDEX_HEADER_LEN;
        bytes[symbol..symbol + 4].copy_from_slice(b"TEST");
        bytes[symbol + 16..symbol + 18].copy_from_slice(&1_u16.to_le_bytes());

        bytes[data_offset..data_offset + 4].copy_from_slice(b"DATA");
        bytes[data_offset + 4..data_offset + 8]
            .copy_from_slice(&((DATA_SIZE - 8) as u32).to_le_bytes());
        bytes[data_offset + 62..data_offset + 66].copy_from_slice(b"body");
        let declared = bytes.len() as u32 - 8;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes
    }

    fn write_group_chunk(
        bytes: &mut [u8],
        offset: usize,
        tag: &[u8; 4],
        size: usize,
        capacity: u16,
        used: u16,
    ) {
        bytes[offset..offset + 4].copy_from_slice(tag);
        bytes[offset + 4..offset + 8].copy_from_slice(&((size - 8) as u32).to_le_bytes());
        bytes[offset + 12..offset + 16].copy_from_slice(b"MEK\0");
        bytes[offset + 16..offset + 18].copy_from_slice(&capacity.to_le_bytes());
        bytes[offset + 18..offset + 20].copy_from_slice(&used.to_le_bytes());
    }

    #[test]
    fn parses_a_directory_group_and_resource() {
        let bytes = fixture();
        let directory = parse_directory(&bytes).unwrap();
        assert_eq!(directory.groups[0].tag, "MEK");

        let group = parse_group(&bytes, "MEK").unwrap();
        assert_eq!(group.symbol_count, 1);
        assert_eq!(group.symbols[0].name, "TEST");
        assert_eq!(group.resources[0].content_size, 4);
        assert_eq!(group.resources[0].legacy_read_size, 8);
        assert_eq!(
            resource_content(&bytes, &group.resources[0]).unwrap(),
            b"body"
        );
    }

    #[test]
    fn rejects_an_out_of_bounds_resource() {
        let mut bytes = fixture();
        let index_offset = FILE_HEADER_LEN + 38;
        let entry = index_offset + GROUP_INDEX_HEADER_LEN + INDEX_ENTRY_LEN;
        bytes[entry..entry + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            parse_group(&bytes, "MEK"),
            Err(PrjDirectoryError::InvalidResource { id: 1 })
        ));
    }
}
