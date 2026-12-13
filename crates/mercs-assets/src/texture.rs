//! `CEL` images decoded into 8-bit RGBA a renderer can upload.
//!
//! `CEL` is two structurally different record classes with disjoint symbol
//! sets, and they take their colour from different places:
//!
//! - **class A** carries a bare header and indexes an **external** palette,
//!   whose channels are six-bit and must be widened;
//! - **class B** carries its own colour table with a per-entry transparency
//!   byte.
//!
//! Two polarity traps live here and both are handled by the format reader
//! rather than re-derived: the table's fourth byte is a **transparency**, so
//! alpha is `255 - transparency`, and the colour bytes are not in RGB order.
//! Treating either the way it looks gets every graded record backwards. See
//! `docs/formats/cel.md`.

use mercs_formats::cel::{self, CelClass, CelImage};
use mercs_formats::palette::Palette;

/// Reserved index. All 122 archived palettes make it maximum intensity.
/// [`decode`] **reports it and does not act on it**, exactly as the format
/// reader does. The one consumer read to the instruction that draws a class A
/// image, the 8-bit build's textured span loop, skips it: each texel is read,
/// passed through the light table at `0x1007FD48` and not stored when the
/// result is `0xFF` (`0x1005136E`, and the same test in every unrolled step).
/// [`decode_keyed`] is that consumer's decode.
pub const RESERVED_INDEX: u8 = 255;

/// Straight 8-bit RGBA, four bytes per texel, row-major from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba8 {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

impl Rgba8 {
    pub fn texel(&self, x: u16, y: u16) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let base = (usize::from(y) * usize::from(self.width) + usize::from(x)) * 4;
        Some([
            self.pixels[base],
            self.pixels[base + 1],
            self.pixels[base + 2],
            self.pixels[base + 3],
        ])
    }
}

/// What a decode produced, alongside the facts a caller may need to decide
/// policy the archive does not settle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTexture {
    pub image: Rgba8,
    pub class: CelClass,
    /// The class B `mode` word, verbatim; `None` for class A, which has no such
    /// field.
    ///
    /// It is surfaced because the **texture-coordinate normalisation the engine
    /// applies at submission selects its path from this word**, and the test is
    /// `mode != 0` rather than `mode & 1`. Keeping the raw word rather than a
    /// derived boolean means the 45 shipped records at `mode == 2` cannot be
    /// silently folded into the wrong path by a caller that reaches for the low
    /// bit. See `docs/formats/poly.md`, *The normalisation, and it has two
    /// paths*, and the entry layout in
    /// `docs/reverse-engineering/texture-channel-table.md`, whose `+0x14` is
    /// this same word copied verbatim into the runtime table.
    pub mode_word: Option<u16>,
    /// Texels carrying [`RESERVED_INDEX`]. Nonzero only matters for class A,
    /// and what to do about it is a caller's decision, not this crate's.
    pub reserved_index_texels: u64,
    /// Whether the record's dimensions pass the runtime accessor's
    /// power-of-two and upper-bound gate. Nine shipped records fail it while
    /// being otherwise well formed.
    pub passes_dimension_gate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextureError {
    Image(String),
    /// A class A record was decoded without the external palette it indexes.
    PaletteRequired,
    /// A class B record indexes past its own embedded table.
    IndexOutsideTable {
        index: u8,
        entries: u16,
    },
    Truncated,
}

impl std::fmt::Display for TextureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TextureError::Image(detail) => write!(f, "image record could not be read: {detail}"),
            TextureError::PaletteRequired => {
                write!(
                    f,
                    "class A indexes an external palette, which was not supplied"
                )
            }
            TextureError::IndexOutsideTable { index, entries } => {
                write!(
                    f,
                    "index {index} lies outside a {entries}-entry embedded table"
                )
            }
            TextureError::Truncated => write!(f, "the record ends before its declared texels"),
        }
    }
}

impl std::error::Error for TextureError {}

/// Decode a `CEL` record. `palette` is required for class A and ignored for
/// class B, which carries its own table.
pub fn decode(bytes: &[u8], palette: Option<&Palette>) -> Result<DecodedTexture, TextureError> {
    let scanned = cel::scan(bytes).map_err(|e| TextureError::Image(format!("{e:?}")))?;
    decode_scanned(bytes, &scanned, palette)
}

/// Decode a **class A** record as the 8-bit build draws it: through
/// `palette`, with every texel at [`RESERVED_INDEX`] left clear (alpha zero)
/// and every other one opaque. See [`RESERVED_INDEX`] for the span loop's
/// test. A class B record decodes as [`decode`] decodes it, its own table
/// deciding its alpha.
///
/// # Errors
///
/// As [`decode`].
pub fn decode_keyed(bytes: &[u8], palette: &Palette) -> Result<DecodedTexture, TextureError> {
    let scanned = cel::scan(bytes).map_err(|e| TextureError::Image(format!("{e:?}")))?;
    let mut decoded = decode_scanned(bytes, &scanned, Some(palette))?;
    if scanned.embedded_table.is_none() {
        let start = usize::try_from(scanned.pixels_offset).map_err(|_| TextureError::Truncated)?;
        let count = usize::try_from(scanned.pixel_count).map_err(|_| TextureError::Truncated)?;
        let indices = bytes
            .get(start..start + count)
            .ok_or(TextureError::Truncated)?;
        for (texel, &index) in decoded.image.pixels.chunks_exact_mut(4).zip(indices) {
            if index == RESERVED_INDEX {
                texel[3] = 0;
            }
        }
    }
    Ok(decoded)
}

fn decode_scanned(
    bytes: &[u8],
    scanned: &CelImage,
    palette: Option<&Palette>,
) -> Result<DecodedTexture, TextureError> {
    let start = usize::try_from(scanned.pixels_offset).map_err(|_| TextureError::Truncated)?;
    let count = usize::try_from(scanned.pixel_count).map_err(|_| TextureError::Truncated)?;
    let indices = bytes
        .get(start..start + count)
        .ok_or(TextureError::Truncated)?;

    let mut pixels = Vec::with_capacity(count * 4);
    match (&scanned.embedded_table, palette) {
        (Some(table), _) => {
            for &index in indices {
                let entry = table.entry(index).ok_or(TextureError::IndexOutsideTable {
                    index,
                    entries: table.entry_count(),
                })?;
                pixels.extend_from_slice(&[
                    entry.red(),
                    entry.green(),
                    entry.blue(),
                    entry.alpha(),
                ]);
            }
        }
        (None, Some(palette)) => {
            for &index in indices {
                let [r, g, b] = palette.entry(index).widened();
                pixels.extend_from_slice(&[r, g, b, 255]);
            }
        }
        (None, None) => return Err(TextureError::PaletteRequired),
    }

    Ok(DecodedTexture {
        image: Rgba8 {
            width: scanned.width,
            height: scanned.height,
            pixels,
        },
        class: scanned.class,
        mode_word: scanned.embedded_table.as_ref().map(|table| table.mode),
        reserved_index_texels: scanned.pixels_at_index_255,
        passes_dimension_gate: scanned.dimension_gate.passes(),
    })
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

    use mercs_formats::palette;

    /// A class A record: four-byte header of width and height, then indices.
    fn class_a(width: u16, height: u16, indices: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(indices);
        out
    }

    /// A six-bit palette where entry `i` is `(i, i/2, i/4)` before widening.
    fn six_bit_palette() -> Palette {
        let mut raw = vec![0u8; palette::PALETTE_LEN];
        for i in 0..palette::PALETTE_ENTRIES {
            raw[i * 3] = (i as u8) & palette::MAX_CHANNEL_VALUE;
            raw[i * 3 + 1] = ((i as u8) / 2) & palette::MAX_CHANNEL_VALUE;
            raw[i * 3 + 2] = ((i as u8) / 4) & palette::MAX_CHANNEL_VALUE;
        }
        palette::parse_pal(&raw).expect("synthetic palette should parse")
    }

    fn class_a_without_a_palette_is_refused_rather_than_guessed() {
        let bytes = class_a(2, 2, &[0, 1, 2, 3]);
        assert_eq!(decode(&bytes, None), Err(TextureError::PaletteRequired));
    }

    fn class_a_widens_six_bit_channels_to_eight() {
        let bytes = class_a(2, 1, &[1, 2]);
        let decoded = decode(&bytes, Some(&six_bit_palette())).expect("should decode");
        assert_eq!(decoded.class, CelClass::A);
        assert_eq!(decoded.image.width, 2);
        // Widening is a two-bit left shift with the high bits replicated, which
        // the palette reader owns; assert against it rather than restating it.
        let expected = six_bit_palette().entry(1).widened();
        let texel = decoded.image.texel(0, 0).unwrap();
        assert_eq!([texel[0], texel[1], texel[2]], expected);
        assert_eq!(texel[3], 255, "class A carries no per-texel alpha");
    }

    /// A record declaring more texels than it supplies is refused. The format
    /// reader catches it first, by content size, which is the right place — so
    /// this asserts refusal rather than a particular variant. [`
    /// TextureError::Truncated`] remains as a bounds guard on the slice below
    /// it and is not expected to be reached through [`decode`].
    fn a_truncated_record_is_refused_rather_than_padded() {
        // Declares four texels, supplies two.
        let bytes = class_a(2, 2, &[0, 1]);
        let result = decode(&bytes, Some(&six_bit_palette()));
        assert!(
            matches!(result, Err(TextureError::Image(_))),
            "expected the format reader to reject it, got {result:?}"
        );
    }

    fn the_reserved_index_is_reported_and_not_acted_on() {
        let bytes = class_a(2, 1, &[RESERVED_INDEX, 0]);
        let decoded = decode(&bytes, Some(&six_bit_palette())).expect("should decode");
        assert_eq!(decoded.reserved_index_texels, 1);
        // Reported, not made transparent: the claim that it is skipped stops
        // short of proof, so acting on it here would encode a guess.
        assert_eq!(decoded.image.texel(0, 0).unwrap()[3], 255);
    }

    /// The 8-bit build's decode clears the reserved index and nothing else.
    fn the_keyed_decode_clears_the_reserved_index_alone() {
        let bytes = class_a(3, 1, &[RESERVED_INDEX, 0, 7]);
        let decoded = decode_keyed(&bytes, &six_bit_palette()).expect("should decode");
        assert_eq!(decoded.image.texel(0, 0).unwrap()[3], 0);
        assert_eq!(decoded.image.texel(1, 0).unwrap()[3], 255);
        let expected = six_bit_palette().entry(7).widened();
        let texel = decoded.image.texel(2, 0).unwrap();
        assert_eq!(&texel[..3], &expected[..]);
        assert_eq!(texel[3], 255);
        assert_eq!(decoded.mode_word, None, "still class A, still no mode word");
    }

    fn texel_addressing_is_row_major_and_bounds_checked() {
        let bytes = class_a(2, 2, &[0, 1, 2, 3]);
        let decoded = decode(&bytes, Some(&six_bit_palette())).expect("should decode");
        assert!(decoded.image.texel(1, 1).is_some());
        assert!(decoded.image.texel(2, 0).is_none());
        assert!(decoded.image.texel(0, 2).is_none());
    }

    /// A class B record: three-byte signature, revision, `mode`, dimensions, a
    /// table, then indices.
    fn class_b(mode: u16, width: u16, height: u16, table: &[[u8; 4]], indices: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&mercs_formats::cel::CLASS_B_SIGNATURE_PREFIX);
        out.push(b'2');
        out.extend_from_slice(&mode.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&(table.len() as u16).to_le_bytes());
        for entry in table {
            out.extend_from_slice(entry);
        }
        out.extend_from_slice(indices);
        out
    }

    /// The mode word chooses which of the two recovered normalisations the
    /// submitter applies, so it must survive the decode rather than being read
    /// and dropped. Mode 2 is here specifically: it has bit 0 clear and still
    /// takes the non-zero path, and a caller handed only a boolean could not
    /// tell.
    #[test]
    fn the_class_b_mode_word_survives_the_decode_verbatim() {
        for mode in [0u16, 1, 2, 3, 7] {
            let bytes = class_b(mode, 1, 1, &[[1, 2, 3, 0]], &[0]);
            let decoded = decode(&bytes, None).expect("class B needs no palette");
            assert_eq!(decoded.class, CelClass::B);
            assert_eq!(decoded.mode_word, Some(mode));
        }
    }

    /// Class A carries no mode word at all, and reporting one would invent the
    /// path selection for a record class that never reaches the model texture
    /// table in the first place.
    fn class_a_reports_no_mode_word_rather_than_a_default() {
        let bytes = class_a(2, 1, &[1, 2]);
        let decoded = decode(&bytes, Some(&six_bit_palette())).expect("should decode");
        assert_eq!(decoded.mode_word, None);
    }

    fn the_dimension_gate_result_is_carried_through() {
        // 3 is not a power of two, so the runtime accessor's gate fails while
        // the record itself is well formed.
        let bytes = class_a(3, 1, &[0, 1, 2]);
        let decoded = decode(&bytes, Some(&six_bit_palette())).expect("should decode");
        assert!(!decoded.passes_dimension_gate);
    }

    /// **The tests' audit, 2026-12-09: 8 tests folded into one table** of
    /// independent rows (the facts of the class A decode and its refusals). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn class_a_records_decode_as_these_rows_say() {
        run_rows(&[
            (
                "class_a_without_a_palette_is_refused_rather_than_guessed",
                class_a_without_a_palette_is_refused_rather_than_guessed,
            ),
            (
                "class_a_widens_six_bit_channels_to_eight",
                class_a_widens_six_bit_channels_to_eight,
            ),
            (
                "a_truncated_record_is_refused_rather_than_padded",
                a_truncated_record_is_refused_rather_than_padded,
            ),
            (
                "the_reserved_index_is_reported_and_not_acted_on",
                the_reserved_index_is_reported_and_not_acted_on,
            ),
            (
                "the_keyed_decode_clears_the_reserved_index_alone",
                the_keyed_decode_clears_the_reserved_index_alone,
            ),
            (
                "texel_addressing_is_row_major_and_bounds_checked",
                texel_addressing_is_row_major_and_bounds_checked,
            ),
            (
                "class_a_reports_no_mode_word_rather_than_a_default",
                class_a_reports_no_mode_word_rather_than_a_default,
            ),
            (
                "the_dimension_gate_result_is_carried_through",
                the_dimension_gate_result_is_carried_through,
            ),
        ]);
    }
}
