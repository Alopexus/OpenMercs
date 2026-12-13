//! Minimal, bounds-checked Portable Executable reconnaissance.
//!
//! This is deliberately not a loader. It extracts structural metadata useful
//! for triaging the original Win32 modules without executing them.

use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PeImage {
    pub machine: u16,
    pub timestamp: u32,
    pub characteristics: u16,
    pub optional_magic: u16,
    pub linker_version: String,
    pub entry_point_rva: u32,
    pub image_base: u64,
    pub subsystem: u16,
    pub dll_characteristics: u16,
    pub size_of_image: u32,
    pub sections: Vec<Section>,
    pub imports: Vec<ImportModule>,
    pub exports: Vec<String>,
    pub codeview: Vec<CodeViewRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub name: String,
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportModule {
    pub name: String,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeViewRecord {
    pub signature: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeError(String);

impl fmt::Display for PeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PeError {}

pub fn inspect(bytes: &[u8]) -> Result<PeImage, PeError> {
    if bytes.get(..2) != Some(b"MZ") {
        return fail("missing DOS MZ signature");
    }
    let pe_offset = usize_from_u32(read_u32(bytes, 0x3c)?)?;
    if bytes.get(pe_offset..checked_add(pe_offset, 4)?) != Some(b"PE\0\0") {
        return fail("missing PE signature");
    }

    let coff = checked_add(pe_offset, 4)?;
    let machine = read_u16(bytes, coff)?;
    let section_count = usize::from(read_u16(bytes, checked_add(coff, 2)?)?);
    let timestamp = read_u32(bytes, checked_add(coff, 4)?)?;
    let optional_size = usize::from(read_u16(bytes, checked_add(coff, 16)?)?);
    let characteristics = read_u16(bytes, checked_add(coff, 18)?)?;
    let optional = checked_add(coff, 20)?;
    let optional_end = checked_add(optional, optional_size)?;
    require(bytes, optional, optional_size)?;

    let optional_magic = read_u16(bytes, optional)?;
    let (image_base, directory_count_offset, directories_offset) = match optional_magic {
        0x10b => (
            u64::from(read_u32(bytes, checked_add(optional, 28)?)?),
            92,
            96,
        ),
        0x20b => (read_u64(bytes, checked_add(optional, 24)?)?, 108, 112),
        value => return fail(&format!("unsupported optional-header magic 0x{value:04X}")),
    };
    let linker_version = format!(
        "{}.{}",
        read_u8(bytes, checked_add(optional, 2)?)?,
        read_u8(bytes, checked_add(optional, 3)?)?
    );
    let entry_point_rva = read_u32(bytes, checked_add(optional, 16)?)?;
    let size_of_image = read_u32(bytes, checked_add(optional, 56)?)?;
    let subsystem = read_u16(bytes, checked_add(optional, 68)?)?;
    let dll_characteristics = read_u16(bytes, checked_add(optional, 70)?)?;

    let section_table = optional_end;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = checked_add(section_table, checked_mul(index, 40)?)?;
        require(bytes, offset, 40)?;
        sections.push(Section {
            name: fixed_string(bytes, offset, 8),
            virtual_size: read_u32(bytes, checked_add(offset, 8)?)?,
            virtual_address: read_u32(bytes, checked_add(offset, 12)?)?,
            raw_size: read_u32(bytes, checked_add(offset, 16)?)?,
            raw_offset: read_u32(bytes, checked_add(offset, 20)?)?,
            characteristics: read_u32(bytes, checked_add(offset, 36)?)?,
        });
    }

    let directory_count = usize_from_u32(read_u32(
        bytes,
        checked_add(optional, directory_count_offset)?,
    )?)?;
    let directory = |index: usize| -> Result<(u32, u32), PeError> {
        if index >= directory_count {
            return Ok((0, 0));
        }
        let offset = checked_add(
            checked_add(optional, directories_offset)?,
            checked_mul(index, 8)?,
        )?;
        if checked_add(offset, 8)? > optional_end {
            return fail("data directory exceeds optional header");
        }
        Ok((
            read_u32(bytes, offset)?,
            read_u32(bytes, checked_add(offset, 4)?)?,
        ))
    };

    let exports = parse_exports(bytes, &sections, directory(0)?)?;
    let imports = parse_imports(bytes, &sections, directory(1)?, optional_magic == 0x20b)?;
    let codeview = parse_debug(bytes, &sections, directory(6)?)?;

    Ok(PeImage {
        machine,
        timestamp,
        characteristics,
        optional_magic,
        linker_version,
        entry_point_rva,
        image_base,
        subsystem,
        dll_characteristics,
        size_of_image,
        sections,
        imports,
        exports,
        codeview,
    })
}

fn parse_imports(
    bytes: &[u8],
    sections: &[Section],
    directory: (u32, u32),
    pe32_plus: bool,
) -> Result<Vec<ImportModule>, PeError> {
    let (rva, size) = directory;
    if rva == 0 || size == 0 {
        return Ok(Vec::new());
    }
    let start = rva_to_offset(rva, sections)?;
    let maximum = usize_from_u32(size)?.checked_div(20).unwrap_or(0).min(4096);
    let mut modules = Vec::new();
    let mut budget = MAX_IMPORTED_SYMBOLS;
    for index in 0..maximum {
        let offset = checked_add(start, checked_mul(index, 20)?)?;
        require(bytes, offset, 20)?;
        let original_thunk = read_u32(bytes, offset)?;
        let name_rva = read_u32(bytes, checked_add(offset, 12)?)?;
        let first_thunk = read_u32(bytes, checked_add(offset, 16)?)?;
        if original_thunk == 0 && name_rva == 0 && first_thunk == 0 {
            break;
        }
        let name = c_string(bytes, rva_to_offset(name_rva, sections)?, 512)?;
        let thunk_rva = if original_thunk != 0 {
            original_thunk
        } else {
            first_thunk
        };
        let symbols = parse_thunks(bytes, sections, thunk_rva, pe32_plus, &mut budget)?;
        modules.push(ImportModule { name, symbols });
    }
    Ok(modules)
}

/// The imported symbols one image may declare across all its modules. The
/// descriptor and thunk loops are each bounded, but descriptors may share a
/// thunk table and thunks a name, so without a shared budget the bounds
/// multiply: a few hundred kilobytes could name hundreds of millions of
/// strings. No real module comes near this.
const MAX_IMPORTED_SYMBOLS: usize = 65_536;

fn parse_thunks(
    bytes: &[u8],
    sections: &[Section],
    thunk_rva: u32,
    pe32_plus: bool,
    budget: &mut usize,
) -> Result<Vec<String>, PeError> {
    if thunk_rva == 0 {
        return Ok(Vec::new());
    }
    let start = rva_to_offset(thunk_rva, sections)?;
    let width = if pe32_plus { 8 } else { 4 };
    let ordinal_flag = if pe32_plus { 1_u64 << 63 } else { 1_u64 << 31 };
    let mut symbols = Vec::new();
    for index in 0..65_536_usize {
        let offset = checked_add(start, checked_mul(index, width)?)?;
        let value = if pe32_plus {
            read_u64(bytes, offset)?
        } else {
            u64::from(read_u32(bytes, offset)?)
        };
        if value == 0 {
            break;
        }
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| PeError("more imported symbols than the reader accepts".to_owned()))?;
        if value & ordinal_flag != 0 {
            symbols.push(format!("#{}", value & 0xffff));
        } else {
            let hint_name = rva_to_offset(value as u32, sections)?;
            symbols.push(c_string(bytes, checked_add(hint_name, 2)?, 4096)?);
        }
    }
    Ok(symbols)
}

fn parse_exports(
    bytes: &[u8],
    sections: &[Section],
    directory: (u32, u32),
) -> Result<Vec<String>, PeError> {
    let (rva, size) = directory;
    if rva == 0 || size == 0 {
        return Ok(Vec::new());
    }
    let offset = rva_to_offset(rva, sections)?;
    require(bytes, offset, 40)?;
    let count = usize_from_u32(read_u32(bytes, checked_add(offset, 24)?)?)?.min(65_536);
    let names_rva = read_u32(bytes, checked_add(offset, 32)?)?;
    let names_offset = rva_to_offset(names_rva, sections)?;
    let mut exports = Vec::with_capacity(count);
    for index in 0..count {
        let entry = checked_add(names_offset, checked_mul(index, 4)?)?;
        let name_rva = read_u32(bytes, entry)?;
        exports.push(c_string(bytes, rva_to_offset(name_rva, sections)?, 4096)?);
    }
    Ok(exports)
}

fn parse_debug(
    bytes: &[u8],
    sections: &[Section],
    directory: (u32, u32),
) -> Result<Vec<CodeViewRecord>, PeError> {
    let (rva, size) = directory;
    if rva == 0 || size == 0 {
        return Ok(Vec::new());
    }
    let start = rva_to_offset(rva, sections)?;
    let count = usize_from_u32(size)?.checked_div(28).unwrap_or(0).min(1024);
    let mut records = Vec::new();
    for index in 0..count {
        let entry = checked_add(start, checked_mul(index, 28)?)?;
        require(bytes, entry, 28)?;
        if read_u32(bytes, checked_add(entry, 12)?)? != 2 {
            continue;
        }
        let data_size = usize_from_u32(read_u32(bytes, checked_add(entry, 16)?)?)?;
        let data_offset = usize_from_u32(read_u32(bytes, checked_add(entry, 24)?)?)?;
        require(bytes, data_offset, data_size)?;
        let signature = fixed_string(bytes, data_offset, data_size.min(4));
        let path_start = match bytes.get(data_offset..data_offset.saturating_add(4)) {
            Some(b"RSDS") => data_offset.checked_add(24),
            Some(b"NB10") => data_offset.checked_add(16),
            _ => None,
        };
        let path = path_start
            .filter(|start| *start < checked_add(data_offset, data_size).unwrap_or(0))
            .and_then(|start| c_string(bytes, start, data_size - (start - data_offset)).ok());
        records.push(CodeViewRecord { signature, path });
    }
    Ok(records)
}

fn rva_to_offset(rva: u32, sections: &[Section]) -> Result<usize, PeError> {
    for section in sections {
        let span = section.virtual_size.max(section.raw_size);
        if rva >= section.virtual_address && rva < section.virtual_address.saturating_add(span) {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return fail(&format!("RVA 0x{rva:08X} has no file-backed data"));
            }
            return usize_from_u32(section.raw_offset.saturating_add(delta));
        }
    }
    fail(&format!("RVA 0x{rva:08X} is not mapped by a section"))
}

fn c_string(bytes: &[u8], offset: usize, maximum: usize) -> Result<String, PeError> {
    let end_limit = checked_add(offset, maximum)?.min(bytes.len());
    let tail = bytes
        .get(offset..end_limit)
        .ok_or_else(|| PeError("string offset outside file".to_owned()))?;
    let length = tail
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(tail.len());
    Ok(String::from_utf8_lossy(&tail[..length]).into_owned())
}

fn fixed_string(bytes: &[u8], offset: usize, length: usize) -> String {
    let slice = bytes
        .get(offset..offset.saturating_add(length))
        .unwrap_or_default();
    let end = slice
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn read_u8(bytes: &[u8], offset: usize) -> Result<u8, PeError> {
    bytes
        .get(offset)
        .copied()
        .ok_or_else(|| PeError("unexpected end of file".to_owned()))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, PeError> {
    let slice = require(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, PeError> {
    let slice = require(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, PeError> {
    let slice = require(bytes, offset, 8)?;
    Ok(u64::from_le_bytes(
        slice.try_into().expect("length checked"),
    ))
}

fn require(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], PeError> {
    let end = checked_add(offset, length)?;
    bytes
        .get(offset..end)
        .ok_or_else(|| PeError("unexpected end of file".to_owned()))
}

fn checked_add(left: usize, right: usize) -> Result<usize, PeError> {
    left.checked_add(right)
        .ok_or_else(|| PeError("offset overflow".to_owned()))
}

fn checked_mul(left: usize, right: usize) -> Result<usize, PeError> {
    left.checked_mul(right)
        .ok_or_else(|| PeError("offset overflow".to_owned()))
}

fn usize_from_u32(value: u32) -> Result<usize, PeError> {
    usize::try_from(value).map_err(|_| PeError("offset does not fit this platform".to_owned()))
}

fn fail<T>(message: &str) -> Result<T, PeError> {
    Err(PeError(message.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_pe_input() {
        assert_eq!(
            inspect(b"not a PE").unwrap_err().to_string(),
            "missing DOS MZ signature"
        );
    }

    #[test]
    fn rejects_truncated_dos_header() {
        assert_eq!(
            inspect(b"MZ").unwrap_err().to_string(),
            "unexpected end of file"
        );
    }

    /// Two descriptors sharing one thunk table draw on one budget, so the
    /// loops' bounds cannot multiply.
    #[test]
    fn imported_symbols_share_one_budget() {
        let sections = [Section {
            name: ".idata".to_owned(),
            virtual_address: 0x1000,
            virtual_size: 16,
            raw_offset: 0,
            raw_size: 16,
            characteristics: 0,
        }];
        // Three ordinal thunks and the terminator.
        let mut bytes = Vec::new();
        for ordinal in 1..=3_u32 {
            bytes.extend_from_slice(&(0x8000_0000 | ordinal).to_le_bytes());
        }
        bytes.extend_from_slice(&0_u32.to_le_bytes());

        let mut budget = 5;
        let first = parse_thunks(&bytes, &sections, 0x1000, false, &mut budget).unwrap();
        assert_eq!(first, ["#1", "#2", "#3"]);
        assert_eq!(
            parse_thunks(&bytes, &sections, 0x1000, false, &mut budget)
                .unwrap_err()
                .to_string(),
            "more imported symbols than the reader accepts"
        );
    }
}
