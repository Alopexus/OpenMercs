//! Indexed bitmap-font resources stored as raw `DATABASE.MW2` items.
//!
//! The format contains a fixed header and one absolute offset per glyph. Each
//! glyph record begins with its width and is followed by `width * height`
//! bytes of row-major indexed pixels.

use serde::Serialize;
use std::fmt;

pub const SIGNATURE_1_DOT: u32 = 0x0000_2e31;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FontResource {
    pub signature: u32,
    pub glyph_count: u32,
    pub height: u32,
    /// Semantics are not yet confirmed. Observed values are zero and 255.
    pub field_0c: u32,
    pub header_size: u64,
    pub file_size: u64,
    pub glyphs: Vec<FontGlyph>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FontGlyph {
    pub index: u32,
    pub offset: u64,
    pub width: u32,
    pub pixel_offset: u64,
    pub pixel_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontError(String);

impl fmt::Display for FontError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FontError {}

pub fn scan(bytes: &[u8]) -> Result<FontResource, FontError> {
    let signature = read_u32(bytes, 0)?;
    if signature != SIGNATURE_1_DOT {
        return fail(&format!("unsupported font signature 0x{signature:08X}"));
    }

    let glyph_count_u32 = read_u32(bytes, 4)?;
    let glyph_count = usize_from_u32(glyph_count_u32)?;
    let height = read_u32(bytes, 8)?;
    let field_0c = read_u32(bytes, 12)?;
    let table_size = glyph_count
        .checked_mul(4)
        .ok_or_else(|| FontError("glyph offset-table size overflow".to_owned()))?;
    let header_size = 16_usize
        .checked_add(table_size)
        .ok_or_else(|| FontError("font header size overflow".to_owned()))?;
    if header_size > bytes.len() {
        return fail("glyph offset table exceeds item size");
    }

    let mut offsets = Vec::with_capacity(glyph_count);
    for index in 0..glyph_count {
        offsets.push(usize_from_u32(read_u32(bytes, 16 + index * 4)?)?);
    }
    if let Some(&first) = offsets.first()
        && first != header_size
    {
        return fail("first glyph does not begin immediately after the header");
    }

    let height_usize = usize_from_u32(height)?;
    let mut glyphs = Vec::with_capacity(glyph_count);
    for (index, &offset) in offsets.iter().enumerate() {
        let end = offsets.get(index + 1).copied().unwrap_or(bytes.len());
        if offset < header_size {
            return fail(&format!("glyph {index} overlaps the font header"));
        }
        if end < offset {
            return fail(&format!("glyph offsets decrease at glyph {index}"));
        }
        if end > bytes.len() {
            return fail(&format!("glyph {index} ends beyond the item"));
        }

        let width = read_u32(bytes, offset)?;
        let pixel_size = usize_from_u32(width)?
            .checked_mul(height_usize)
            .ok_or_else(|| FontError(format!("glyph {index} pixel size overflow")))?;
        let expected_size = 4_usize
            .checked_add(pixel_size)
            .ok_or_else(|| FontError(format!("glyph {index} record size overflow")))?;
        if end - offset != expected_size {
            return fail(&format!(
                "glyph {index} record size does not equal 4 + width * height"
            ));
        }

        glyphs.push(FontGlyph {
            index: u32::try_from(index)
                .map_err(|_| FontError("glyph index overflow".to_owned()))?,
            offset: offset as u64,
            width,
            pixel_offset: (offset + 4) as u64,
            pixel_size: pixel_size as u64,
        });
    }

    Ok(FontResource {
        signature,
        glyph_count: glyph_count_u32,
        height,
        field_0c,
        header_size: header_size as u64,
        file_size: bytes.len() as u64,
        glyphs,
    })
}

/// One glyph's row-major indexed pixels, `width * height` of them.
///
/// The HUD's `BASE6X7` family carries `0x0E` for ink and `0xFF` for blank;
/// the original draws them through a translation table whose entry 14 it
/// sets to the text colour, so a renderer that paints every pixel other
/// than `0xFF` in the text colour reproduces it.
pub fn glyph_pixels<'a>(bytes: &'a [u8], glyph: &FontGlyph) -> Result<&'a [u8], FontError> {
    let start = usize::try_from(glyph.pixel_offset)
        .map_err(|_| FontError("glyph offset does not fit this platform".to_owned()))?;
    let size = usize::try_from(glyph.pixel_size)
        .map_err(|_| FontError("glyph size does not fit this platform".to_owned()))?;
    let end = start
        .checked_add(size)
        .ok_or_else(|| FontError("glyph extent overflow".to_owned()))?;
    bytes
        .get(start..end)
        .ok_or_else(|| FontError("glyph pixels end beyond the item".to_owned()))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, FontError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| FontError("offset overflow".to_owned()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| FontError("unexpected end of font item".to_owned()))?;
    Ok(u32::from_le_bytes(
        slice.try_into().expect("length checked"),
    ))
}

fn usize_from_u32(value: u32) -> Result<usize, FontError> {
    usize::try_from(value).map_err(|_| FontError("value does not fit this platform".to_owned()))
}

fn fail<T>(message: &str) -> Result<T, FontError> {
    Err(FontError(message.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append_u32(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn two_glyph_font() -> Vec<u8> {
        let mut bytes = Vec::new();
        append_u32(&mut bytes, SIGNATURE_1_DOT);
        append_u32(&mut bytes, 2);
        append_u32(&mut bytes, 2);
        append_u32(&mut bytes, 255);
        append_u32(&mut bytes, 24);
        append_u32(&mut bytes, 32);
        append_u32(&mut bytes, 2);
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        append_u32(&mut bytes, 1);
        bytes.extend_from_slice(&[5, 6]);
        bytes
    }

    #[test]
    fn parses_indexed_glyph_records() {
        let parsed = scan(&two_glyph_font()).unwrap();
        assert_eq!(parsed.glyph_count, 2);
        assert_eq!(parsed.height, 2);
        assert_eq!(parsed.field_0c, 255);
        assert_eq!(parsed.header_size, 24);
        assert_eq!(parsed.file_size, 38);
        assert_eq!(
            parsed.glyphs,
            vec![
                FontGlyph {
                    index: 0,
                    offset: 24,
                    width: 2,
                    pixel_offset: 28,
                    pixel_size: 4,
                },
                FontGlyph {
                    index: 1,
                    offset: 32,
                    width: 1,
                    pixel_offset: 36,
                    pixel_size: 2,
                },
            ]
        );
    }

    #[test]
    fn rejects_a_glyph_record_with_the_wrong_size() {
        let mut bytes = two_glyph_font();
        bytes.pop();
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "glyph 1 record size does not equal 4 + width * height"
        );
    }

    #[test]
    fn rejects_a_first_glyph_offset_before_the_header() {
        let mut bytes = two_glyph_font();
        bytes[16..20].copy_from_slice(&20_u32.to_le_bytes());
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "first glyph does not begin immediately after the header"
        );
    }
}
