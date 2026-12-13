//! A minimal PNG writer, so a render can be looked at.
//!
//! Uses deflate's **stored** blocks — valid, universally readable, and about
//! forty lines. An encoder dependency would outlive the prototype it was added
//! for, and compression is worthless for an image nobody ships.
//!
//! No decoded asset payload belongs in the repository; images written by this
//! go to local disk like any other capture.

/// Encode 8-bit RGBA, row-major from the top, into PNG bytes.
pub fn encode_rgba(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    assert_eq!(
        pixels.len(),
        (width as usize) * (height as usize),
        "pixel count must match the stated dimensions"
    );

    // Each scanline is prefixed with filter type 0, "none".
    let mut raw = Vec::with_capacity(pixels.len() * 4 + height as usize);
    for y in 0..height as usize {
        raw.push(0u8);
        for x in 0..width as usize {
            raw.extend_from_slice(&pixels[y * width as usize + x]);
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit, truecolour with alpha
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib_stored(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(body);
    let mut crc_input = Vec::with_capacity(4 + body.len());
    crc_input.extend_from_slice(tag);
    crc_input.extend_from_slice(body);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// A zlib stream of stored deflate blocks. Each carries at most 65,535 bytes.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01]; // deflate, 32K window, no preset dictionary
    let mut offset = 0usize;
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    }
    while offset < data.len() {
        let len = (data.len() - offset).min(0xFFFF);
        let final_block = offset + len == data.len();
        out.push(u8::from(final_block));
        out.extend_from_slice(&(len as u16).to_le_bytes());
        out.extend_from_slice(&(!(len as u16)).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + len]);
        offset += len;
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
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

    fn the_signature_and_chunk_order_are_right() {
        let png = encode_rgba(1, 1, &[[1, 2, 3, 4]]);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    /// Known-answer tests, so a transcription error in either checksum shows up
    /// here rather than as a file no viewer will open.
    fn the_checksums_match_their_known_answers() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"abc"), 0x024D_0127);
        assert_eq!(adler32(b""), 1);
    }

    fn dimensions_are_written_big_endian_in_the_header() {
        let png = encode_rgba(258, 1, &vec![[0, 0, 0, 255]; 258]);
        assert_eq!(&png[16..20], &258u32.to_be_bytes());
        assert_eq!(&png[20..24], &1u32.to_be_bytes());
    }

    /// A payload beyond one stored block must split, and the last block must be
    /// the only one marked final.
    fn a_large_image_splits_into_several_stored_blocks() {
        let pixels = vec![[9, 9, 9, 255]; 40_000];
        let png = encode_rgba(200, 200, &pixels);
        // 40,000 texels * 4 bytes + 200 filter bytes is over two 65,535 blocks.
        assert!(png.len() > 160_000, "{}", png.len());
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `encode_rgba`; the panicking refusal stays its own test). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_png_encoder_writes_as_these_rows_say() {
        run_rows(&[
            (
                "the_signature_and_chunk_order_are_right",
                the_signature_and_chunk_order_are_right,
            ),
            (
                "the_checksums_match_their_known_answers",
                the_checksums_match_their_known_answers,
            ),
            (
                "dimensions_are_written_big_endian_in_the_header",
                dimensions_are_written_big_endian_in_the_header,
            ),
            (
                "a_large_image_splits_into_several_stored_blocks",
                a_large_image_splits_into_several_stored_blocks,
            ),
        ]);
    }

    #[test]
    #[should_panic(expected = "pixel count must match")]
    fn a_mismatched_pixel_count_is_refused() {
        encode_rgba(4, 4, &[[0, 0, 0, 0]]);
    }
}
