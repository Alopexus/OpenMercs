//! Multi-frame indexed sprites stored as raw `DATABASE.MW2` items.
//!
//! Each frame has inclusive destination bounds followed by row-wise RLE data.
//! The scanner validates the stream without exporting or retaining pixel data.

use serde::Serialize;
use std::fmt;

pub const SIGNATURE_1_10: u32 = 0x3031_2e31;

/// The widest and tallest frame the reader accepts. A frame's bounds are two
/// `i32` pairs and its rows may each be a single terminator, so nothing in the
/// encoded size limits what a header can declare; without a ceiling a few
/// dozen bytes could ask [`decode_frame`] for gigabytes. The game's art is
/// drawn for a 640×480 screen, which this clears several times over.
pub const MAX_FRAME_EXTENT: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpriteResource {
    pub signature: u32,
    pub frame_count: u32,
    pub header_size: u64,
    pub file_size: u64,
    pub frames: Vec<SpriteFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpriteFrame {
    pub index: u32,
    pub offset: u64,
    pub size: u64,
    /// Unknown second word in the frame-table entry; observed as zero.
    pub table_field_04: u32,
    /// The frame header's first word, packed `x << 16 | y`: the frame's
    /// extent, `right - left` and `bottom - top` (one less than the width
    /// and height). Measured on the shipped archive's 384 frames, it equals
    /// that in 323; the rest are a pixel or two more, and a handful of wide
    /// frames more still. Nothing reads it: the bounds below are what a blit
    /// uses.
    pub extent_packed: u32,
    /// The frame header's second word, packed `x << 16 | y`: the origin's
    /// distance from the bitmap's left and top edges, so `max(0, -left)` and
    /// `max(0, -top)` for all but a few frames. It is zero for every frame
    /// whose bounds start at or after the origin, and for all the database
    /// sprites; 180 of the 377 `SHP` frames carry it. `DecodedFrame::hotspot`
    /// is this word split into `(x, y)`.
    pub origin_packed: u32,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub width: u32,
    pub height: u32,
    pub encoded_offset: u64,
    pub encoded_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteError(String);

impl fmt::Display for SpriteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SpriteError {}

pub fn scan(bytes: &[u8]) -> Result<SpriteResource, SpriteError> {
    let signature = read_u32(bytes, 0)?;
    if signature != SIGNATURE_1_10 {
        return fail(&format!("unsupported sprite signature 0x{signature:08X}"));
    }

    let frame_count_u32 = read_u32(bytes, 4)?;
    let frame_count = usize_from_u32(frame_count_u32)?;
    let table_size = frame_count
        .checked_mul(8)
        .ok_or_else(|| SpriteError("frame-table size overflow".to_owned()))?;
    let header_size = 8_usize
        .checked_add(table_size)
        .ok_or_else(|| SpriteError("sprite header size overflow".to_owned()))?;
    if header_size > bytes.len() {
        return fail("frame table exceeds item size");
    }

    let mut entries = Vec::with_capacity(frame_count);
    for index in 0..frame_count {
        entries.push((
            usize_from_u32(read_u32(bytes, 8 + index * 8)?)?,
            read_u32(bytes, 12 + index * 8)?,
        ));
    }
    if let Some(&(first, _)) = entries.first()
        && first != header_size
    {
        return fail("first frame does not begin immediately after the header");
    }

    let mut frames = Vec::with_capacity(frame_count);
    for (index, &(offset, table_field_04)) in entries.iter().enumerate() {
        let end = entries
            .get(index + 1)
            .map(|entry| entry.0)
            .unwrap_or(bytes.len());
        if offset < header_size {
            return fail(&format!("frame {index} overlaps the sprite header"));
        }
        if end < offset {
            return fail(&format!("frame offsets decrease at frame {index}"));
        }
        if end > bytes.len() {
            return fail(&format!("frame {index} ends beyond the item"));
        }
        let encoded_offset = offset
            .checked_add(24)
            .ok_or_else(|| SpriteError(format!("frame {index} header overflow")))?;
        if encoded_offset > end {
            return fail(&format!("frame {index} header is truncated"));
        }

        let extent_packed = read_u32(bytes, offset)?;
        let origin_packed = read_u32(bytes, offset + 4)?;
        let left = read_i32(bytes, offset + 8)?;
        let top = read_i32(bytes, offset + 12)?;
        let right = read_i32(bytes, offset + 16)?;
        let bottom = read_i32(bytes, offset + 20)?;
        let width = inclusive_extent(left, right, index, "horizontal")?;
        let height = inclusive_extent(top, bottom, index, "vertical")?;
        validate_rle(bytes, encoded_offset, end, width, height, index)?;

        frames.push(SpriteFrame {
            index: u32::try_from(index)
                .map_err(|_| SpriteError("frame index overflow".to_owned()))?,
            offset: offset as u64,
            size: (end - offset) as u64,
            table_field_04,
            extent_packed,
            origin_packed,
            left,
            top,
            right,
            bottom,
            width,
            height,
            encoded_offset: encoded_offset as u64,
            encoded_size: (end - encoded_offset) as u64,
        });
    }

    Ok(SpriteResource {
        signature,
        frame_count: frame_count_u32,
        header_size: header_size as u64,
        file_size: bytes.len() as u64,
        frames,
    })
}

/// One frame decoded to indexed pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    /// The frame's inclusive bounds, so a blit at a point places the frame
    /// at `point + (left, top)`: the reticle's bounds are `-8..=8`, which
    /// centres it.
    pub left: i32,
    pub top: i32,
    /// The frame header's second word as `(x, y)`, its high half then its
    /// low half: how far the origin sits from the bitmap's left and top
    /// edges. The HUD shapes carry it (the reticle's is `8, 8`; a frame with
    /// bounds `-1..=1` across and `0..=5` down carries `1, 0`), and the
    /// database sprites carry zero. It was read as `(low, high)` until the
    /// corpus showed the x half is the high one; the reticle's two halves
    /// are equal and could not tell.
    pub hotspot: (u16, u16),
    /// Row-major palette indices; `None` where the row RLE left the pixel
    /// untouched, which the original leaves as the destination's own.
    pub pixels: Vec<Option<u8>>,
}

impl DecodedFrame {
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels[(y * self.width + x) as usize]
    }
}

/// Decode one validated frame's row RLE into pixels.
///
/// The commands are the scanner's (`0x00` end of row, `0x01 n` skip `n`,
/// even `c` repeat one index `c / 2` times, odd `c` copy `c / 2` literal
/// indices). A row that ends short leaves the rest of it untouched.
pub fn decode_frame(bytes: &[u8], frame: &SpriteFrame) -> Result<DecodedFrame, SpriteError> {
    let start = usize::try_from(frame.encoded_offset)
        .map_err(|_| SpriteError("frame offset does not fit this platform".to_owned()))?;
    let end = start
        .checked_add(usize::try_from(frame.encoded_size).unwrap_or(usize::MAX))
        .ok_or_else(|| SpriteError("frame extent overflow".to_owned()))?;
    if end > bytes.len() {
        return fail("frame ends beyond the item");
    }
    let (width, height) = (frame.width, frame.height);
    // A frame need not have come from `scan`, so its extents are checked here
    // as well; within the ceiling none of the arithmetic below can overflow.
    if width > MAX_FRAME_EXTENT || height > MAX_FRAME_EXTENT {
        return fail("frame is larger than the reader accepts");
    }
    let mut pixels = vec![None; usize_from_u32(width)? * usize_from_u32(height)?];
    let mut position = start;
    let frame_index = usize::try_from(frame.index).unwrap_or(0);
    for row in 0..height {
        let mut x = 0_u32;
        let row_base = usize_from_u32(row * width)?;
        loop {
            let command = read_byte(bytes, &mut position, end, frame_index, row)?;
            if command == 0 {
                break;
            }
            if command == 1 {
                x += u32::from(read_byte(bytes, &mut position, end, frame_index, row)?);
            } else if command & 1 == 0 {
                let count = u32::from(command >> 1);
                let value = read_byte(bytes, &mut position, end, frame_index, row)?;
                for _ in 0..count {
                    if x >= width {
                        return fail(&format!("frame {frame_index} row {row} overruns"));
                    }
                    pixels[row_base + x as usize] = Some(value);
                    x += 1;
                }
            } else {
                let count = u32::from(command >> 1);
                for _ in 0..count {
                    let value = read_byte(bytes, &mut position, end, frame_index, row)?;
                    if x >= width {
                        return fail(&format!("frame {frame_index} row {row} overruns"));
                    }
                    pixels[row_base + x as usize] = Some(value);
                    x += 1;
                }
            }
            if x > width {
                return fail(&format!("frame {frame_index} row {row} overruns"));
            }
        }
    }
    let hotspot = (
        (frame.origin_packed >> 16) as u16,
        (frame.origin_packed & 0xFFFF) as u16,
    );
    Ok(DecodedFrame {
        width,
        height,
        left: frame.left,
        top: frame.top,
        hotspot,
        pixels,
    })
}

fn inclusive_extent(start: i32, end: i32, index: usize, axis: &str) -> Result<u32, SpriteError> {
    let extent = i64::from(end) - i64::from(start) + 1;
    if extent <= 0 {
        return fail(&format!("frame {index} has inverted {axis} bounds"));
    }
    match u32::try_from(extent) {
        Ok(extent) if extent <= MAX_FRAME_EXTENT => Ok(extent),
        _ => fail(&format!(
            "frame {index} {axis} extent is larger than the reader accepts"
        )),
    }
}

fn validate_rle(
    bytes: &[u8],
    mut position: usize,
    end: usize,
    width: u32,
    height: u32,
    frame_index: usize,
) -> Result<(), SpriteError> {
    for row in 0..height {
        let mut extent = 0_u32;
        loop {
            let command = read_byte(bytes, &mut position, end, frame_index, row)?;
            if command == 0 {
                break;
            }

            let count = if command == 1 {
                u32::from(read_byte(bytes, &mut position, end, frame_index, row)?)
            } else {
                let count = u32::from(command >> 1);
                if command & 1 == 0 {
                    let _value = read_byte(bytes, &mut position, end, frame_index, row)?;
                } else {
                    let literal_count = usize::from(command >> 1);
                    position = position.checked_add(literal_count).ok_or_else(|| {
                        SpriteError(format!("frame {frame_index} row {row} position overflow"))
                    })?;
                    if position > end {
                        return fail(&format!(
                            "frame {frame_index} row {row} literal run is truncated"
                        ));
                    }
                }
                count
            };
            extent = extent.checked_add(count).ok_or_else(|| {
                SpriteError(format!("frame {frame_index} row {row} extent overflow"))
            })?;
            if extent > width {
                return fail(&format!(
                    "frame {frame_index} row {row} exceeds its declared width"
                ));
            }
        }
    }
    if position != end {
        return fail(&format!(
            "frame {frame_index} has trailing or missing encoded rows"
        ));
    }
    Ok(())
}

fn read_byte(
    bytes: &[u8],
    position: &mut usize,
    end: usize,
    frame_index: usize,
    row: u32,
) -> Result<u8, SpriteError> {
    if *position >= end {
        return fail(&format!(
            "frame {frame_index} row {row} command stream is truncated"
        ));
    }
    let value = bytes[*position];
    *position += 1;
    Ok(value)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, SpriteError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| SpriteError("offset overflow".to_owned()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| SpriteError("unexpected end of sprite item".to_owned()))?;
    Ok(u32::from_le_bytes(
        slice.try_into().expect("length checked"),
    ))
}

fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, SpriteError> {
    Ok(i32::from_le_bytes(read_u32(bytes, offset)?.to_le_bytes()))
}

fn usize_from_u32(value: u32) -> Result<usize, SpriteError> {
    usize::try_from(value).map_err(|_| SpriteError("value does not fit this platform".to_owned()))
}

fn fail<T>(message: &str) -> Result<T, SpriteError> {
    Err(SpriteError(message.to_owned()))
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

    fn append_u32(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn append_i32(bytes: &mut Vec<u8>, value: i32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn one_frame_sprite() -> Vec<u8> {
        let mut bytes = Vec::new();
        append_u32(&mut bytes, SIGNATURE_1_10);
        append_u32(&mut bytes, 1);
        append_u32(&mut bytes, 16);
        append_u32(&mut bytes, 0);
        append_u32(&mut bytes, 0x0003_0001);
        append_u32(&mut bytes, 0);
        append_i32(&mut bytes, 0);
        append_i32(&mut bytes, 0);
        append_i32(&mut bytes, 3);
        append_i32(&mut bytes, 1);
        bytes.extend_from_slice(&[4, 7, 5, 8, 9, 0]);
        bytes.extend_from_slice(&[1, 1, 7, 1, 2, 3, 0]);
        bytes
    }

    /// The fixture's two rows decode as the commands say: a repeat of two
    /// sevens, a literal of two, a skip, then a skip of one, a repeat and a
    /// literal — with the untouched pixels left `None`.
    fn decodes_the_validated_rows_to_pixels() {
        let bytes = one_frame_sprite();
        let parsed = scan(&bytes).unwrap();
        let frame = decode_frame(&bytes, &parsed.frames[0]).unwrap();
        assert_eq!((frame.width, frame.height), (4, 2));
        assert_eq!((frame.left, frame.top), (0, 0));
        assert_eq!(frame.hotspot, (0, 0));
        assert_eq!(
            frame.pixels,
            vec![
                Some(7),
                Some(7),
                Some(8),
                Some(9),
                None,
                Some(1),
                Some(2),
                Some(3)
            ]
        );
        assert_eq!(frame.pixel(1, 1), Some(1));
        assert_eq!(frame.pixel(4, 0), None);
    }

    /// The header's second word is `x << 16 | y`: the high half is the
    /// hotspot's x. Halves that differ tell the two orders apart, which the
    /// reticle's `8, 8` cannot. (In the archive a frame with bounds
    /// `-1..=1` across and `0..=5` down carries `0x0001_0000`.)
    fn the_origin_word_splits_into_x_high_then_y_low() {
        let mut bytes = one_frame_sprite();
        // The frame starts at 16: its extent word, then its origin word.
        bytes[20..24].copy_from_slice(&0x0002_0005_u32.to_le_bytes());
        let parsed = scan(&bytes).unwrap();
        let frame = &parsed.frames[0];
        assert_eq!(
            frame.extent_packed, 0x0003_0001,
            "right - left, bottom - top"
        );
        assert_eq!(frame.origin_packed, 0x0002_0005);
        let decoded = decode_frame(&bytes, frame).unwrap();
        assert_eq!(decoded.hotspot, (2, 5), "x is the high half");
    }

    /// Bounds spanning the whole `i32` range over rows of one terminator each:
    /// a few dozen bytes that would otherwise size a multi-gigabyte buffer.
    fn refuses_a_frame_whose_bounds_outgrow_the_ceiling() {
        let mut bytes = one_frame_sprite();
        bytes[24..28].copy_from_slice(&i32::MIN.to_le_bytes());
        bytes[32..36].copy_from_slice(&(i32::MAX - 1).to_le_bytes());
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "frame 0 horizontal extent is larger than the reader accepts"
        );

        let mut frame = scan(&one_frame_sprite()).unwrap().frames.remove(0);
        frame.height = MAX_FRAME_EXTENT + 1;
        assert!(decode_frame(&one_frame_sprite(), &frame).is_err());
    }

    fn parses_and_validates_sprite_rle() {
        let parsed = scan(&one_frame_sprite()).unwrap();
        assert_eq!(parsed.frame_count, 1);
        assert_eq!(parsed.header_size, 16);
        assert_eq!(parsed.file_size, 53);
        assert_eq!(parsed.frames[0].width, 4);
        assert_eq!(parsed.frames[0].height, 2);
        assert_eq!(parsed.frames[0].encoded_offset, 40);
        assert_eq!(parsed.frames[0].encoded_size, 13);
    }

    fn rejects_a_run_beyond_the_frame_width() {
        let mut bytes = one_frame_sprite();
        bytes[40] = 10;
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "frame 0 row 0 exceeds its declared width"
        );
    }

    fn rejects_a_truncated_command_stream() {
        let mut bytes = one_frame_sprite();
        bytes.pop();
        assert_eq!(
            scan(&bytes).unwrap_err().to_string(),
            "frame 0 row 1 command stream is truncated"
        );
    }

    /// **The tests' audit, 2026-12-09: 6 tests folded into one table** of
    /// independent rows (the facts of `scan` and `decode_frame` over the one frame sprite). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_sprite_scans_and_decodes_as_these_rows_say() {
        run_rows(&[
            (
                "decodes_the_validated_rows_to_pixels",
                decodes_the_validated_rows_to_pixels,
            ),
            (
                "the_origin_word_splits_into_x_high_then_y_low",
                the_origin_word_splits_into_x_high_then_y_low,
            ),
            (
                "refuses_a_frame_whose_bounds_outgrow_the_ceiling",
                refuses_a_frame_whose_bounds_outgrow_the_ceiling,
            ),
            (
                "parses_and_validates_sprite_rle",
                parses_and_validates_sprite_rle,
            ),
            (
                "rejects_a_run_beyond_the_frame_width",
                rejects_a_run_beyond_the_frame_width,
            ),
            (
                "rejects_a_truncated_command_stream",
                rejects_a_truncated_command_stream,
            ),
        ]);
    }
}
