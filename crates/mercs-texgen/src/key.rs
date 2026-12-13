//! The texture key: how a remade texture is matched to the original image it
//! replaces.
//!
//! [ADR 0043](../../../docs/decisions/0043-remade-mech-packages.md) keeps
//! archive numbers out of remade packages, so a recipe cannot name the image
//! it remakes by its `CEL` identifier. It names it by a hash of the image's
//! **decoded pixels** instead, which the loader computes when it binds the
//! image and the generator computes when it reads the original. The two must
//! compute the same thing, so the definition lives here, once, and both call
//! [`pixel_key`].
//!
//! # The definition, exactly
//!
//! ```text
//! key = SHA-256( KEY_DOMAIN || width as u16 LE || height as u16 LE || rgba )
//! ```
//!
//! - [`KEY_DOMAIN`] is the 25 bytes `OpenMercs texture key v1` followed by one
//!   zero byte. A later definition changes the version digit, so a key from
//!   one definition can never be mistaken for a key from another.
//! - `width` and `height` are the record's own dimensions, two bytes each,
//!   little-endian. They are hashed because the pixels alone do not fix the
//!   shape: a 64 by 128 image and a 128 by 64 one can carry the same bytes.
//! - `rgba` is `width * height * 4` bytes, row-major from the top row, four
//!   bytes per texel in the order red, green, blue, alpha. It is **the colour
//!   table applied** — the form `mercs_assets::texture::decode` returns as
//!   `DecodedTexture::image.pixels`, and nothing later:
//!   - red, green and blue are the embedded table entry's bytes 2, 1 and 0
//!     (the table stores blue first; `docs/formats/cel.md`);
//!   - alpha is the **whole byte** `255 - transparency`, the table entry's
//!     byte 3 inverted. Not the device's nibble
//!     (`mercs_render::texture::device_alpha`), and stored as it is even on a
//!     record whose `mode` word is zero, where nothing draws it;
//!   - before anything the Enhanced presentation does to an image at load:
//!     the corner marks [ADR 0042](../../../docs/decisions/0042-the-sprite-corner-marks-are-cleared.md)
//!     clears, the sky sheet's flattening over the background, any
//!     resampling.
//!
//! The key is shown as 64 lowercase hexadecimal digits ([`TextureKey::hex`]),
//! and as its first 16 where a short label is enough ([`TextureKey::short`]).
//!
//! # What it covers
//!
//! Class B `CEL` records: the ones that carry their own colour table, which
//! are the only ones the 16-bit simulation binds. Its residency builder
//! (`0x1000275A` in `mercsw.dll`) compares each record against the string
//! `1.2` and skips everything else, so a class A record — palette-indexed,
//! with no signature — never reaches a face, and has no key: its colours
//! depend on a palette pairing the model path never makes. The 8-bit build
//! binds class A records out of its own archive with no such test; it is not
//! what this project loads.
//!
//! # Where the loader takes it
//!
//! From `mercs_assets::face_images::FaceImage::decoded.image`, the record as
//! the binder decoded it. Not from a `mercs_render::texture::Texture`, which
//! has already narrowed alpha to the device's nibble, and not from the
//! mission's image list after the corner marks are cleared.
//!
//! Two records with the same decoded pixels have the same key and share one
//! recipe, even where their `mode` words differ; the census reports any such
//! pair, because the mode word decides whether alpha is drawn at all.

use sha2::{Digest, Sha256};

/// The bytes every key's hash begins with. See the module note.
pub const KEY_DOMAIN: &[u8; 25] = b"OpenMercs texture key v1\0";

/// A texture key: the SHA-256 of an image's decoded pixels, as the module
/// note defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureKey(pub [u8; 32]);

impl TextureKey {
    /// All 64 lowercase hexadecimal digits: the form a recipe and the census
    /// carry.
    #[must_use]
    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The first 16 digits, for a label. Not unique by construction; use
    /// [`TextureKey::hex`] to match.
    #[must_use]
    pub fn short(&self) -> String {
        self.hex()[..16].to_owned()
    }

    /// Parse the 64-digit form back, either case. `None` for anything else.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        let mut out = [0u8; 32];
        for (slot, pair) in out.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
            let digits = std::str::from_utf8(pair).ok()?;
            *slot = u8::from_str_radix(digits, 16).ok()?;
        }
        Some(Self(out))
    }
}

impl std::fmt::Display for TextureKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.hex())
    }
}

/// Why [`pixel_key`] refused its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// A zero dimension: no `CEL` record has one, and the reader refuses it.
    EmptyImage,
    /// The pixel slice is not `width * height * 4` bytes long.
    LengthMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyError::EmptyImage => f.write_str("an image with a zero dimension has no key"),
            KeyError::LengthMismatch { expected, actual } => write!(
                f,
                "expected {expected} bytes of RGBA for the stated dimensions, got {actual}"
            ),
        }
    }
}

impl std::error::Error for KeyError {}

/// The key of a decoded image: `rgba` is straight 8-bit RGBA, row-major from
/// the top, exactly as the module note defines it.
///
/// # Errors
///
/// A zero dimension, or a slice whose length does not match the dimensions.
/// Both are refused rather than hashed, because a key computed over the wrong
/// bytes would match nothing and say nothing about why.
pub fn pixel_key(width: u16, height: u16, rgba: &[u8]) -> Result<TextureKey, KeyError> {
    if width == 0 || height == 0 {
        return Err(KeyError::EmptyImage);
    }
    let expected = usize::from(width) * usize::from(height) * 4;
    if rgba.len() != expected {
        return Err(KeyError::LengthMismatch {
            expected,
            actual: rgba.len(),
        });
    }
    let mut hasher = Sha256::new();
    hasher.update(KEY_DOMAIN);
    hasher.update(width.to_le_bytes());
    hasher.update(height.to_le_bytes());
    hasher.update(rgba);
    Ok(TextureKey(hasher.finalize().into()))
}

/// **The SHA-256 of `parts`, one after another**: a digest that is the same
/// on every machine and with every Rust release, where `std`'s hasher
/// promises neither. What a cache shipped with the game is keyed by (the
/// client's BC7 blocks, P6).
#[must_use]
pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digest is SHA-256's: the standard's "abc" example, split.
    #[test]
    fn sha256_is_the_standards() {
        let hex: String = sha256(&[b"a", b"bc"])
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// A 2 by 1 image: one opaque red texel, one clear blue one.
    const TWO_TEXELS: [u8; 8] = [255, 0, 0, 255, 0, 0, 255, 0];

    /// The definition pinned to a value computed outside this crate, with
    /// Python's `hashlib.sha256(b"OpenMercs texture key v1\0" + bytes([2, 0,
    /// 1, 0, 255, 0, 0, 255, 0, 0, 255, 0])).hexdigest()`. A change to the
    /// domain, the byte order of the dimensions or the texel layout fails
    /// here, and every recipe keyed under the old definition would stop
    /// matching, so it must fail loudly.
    #[test]
    fn the_definition_matches_an_independent_computation() {
        let key = pixel_key(2, 1, &TWO_TEXELS).unwrap();
        assert_eq!(
            key.hex(),
            "d90a9a4a209a6af5dbb6a55763fd80faca461dc168503d355ccf757fd7f637f8"
        );
    }

    #[test]
    fn the_domain_is_twenty_five_bytes_ending_in_a_zero() {
        assert_eq!(KEY_DOMAIN.len(), 25);
        assert_eq!(KEY_DOMAIN[24], 0);
        assert!(KEY_DOMAIN.starts_with(b"OpenMercs texture key v1"));
    }

    /// The same bytes in a different shape are a different image.
    #[test]
    fn the_shape_is_part_of_the_key() {
        let pixels = [7u8; 2 * 4 * 4];
        let wide = pixel_key(4, 2, &pixels).unwrap();
        let tall = pixel_key(2, 4, &pixels).unwrap();
        assert_ne!(wide, tall);
    }

    /// Alpha is part of the image: a keyed layer and the same colours opaque
    /// are two textures.
    #[test]
    fn alpha_is_part_of_the_key() {
        let mut opaque = TWO_TEXELS;
        opaque[7] = 255;
        assert_ne!(
            pixel_key(2, 1, &TWO_TEXELS).unwrap(),
            pixel_key(2, 1, &opaque).unwrap()
        );
    }

    #[test]
    fn a_wrong_length_or_an_empty_image_is_refused() {
        assert_eq!(
            pixel_key(2, 1, &TWO_TEXELS[..7]),
            Err(KeyError::LengthMismatch {
                expected: 8,
                actual: 7
            })
        );
        assert_eq!(pixel_key(0, 1, &[]), Err(KeyError::EmptyImage));
    }

    #[test]
    fn the_hex_form_round_trips_and_the_short_form_is_its_prefix() {
        let key = pixel_key(2, 1, &TWO_TEXELS).unwrap();
        assert_eq!(TextureKey::from_hex(&key.hex()), Some(key));
        assert_eq!(
            TextureKey::from_hex(&key.hex().to_ascii_uppercase()),
            Some(key)
        );
        assert!(key.hex().starts_with(&key.short()));
        assert_eq!(key.short().len(), 16);
        assert_eq!(TextureKey::from_hex("abc"), None);
        assert_eq!(TextureKey::from_hex(&"g".repeat(64)), None);
    }
}
