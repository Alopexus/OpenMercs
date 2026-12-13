//! **A class 0 or class 1 face drawn from the palette, as both builds draw
//! it** (wave 5, E6; the owner on stage 9's sol1 read: "for classic yes").
//!
//! A class 0 or class 1 surface word carries no image. Both builds' primary
//! surface filter turns it into a palette entry and the dispatcher's class
//! 0/1 arm draws that entry. Read in the 16-bit `mercsw.dll` (SHA-256
//! `0E3D7CCC...2376`) and the unpacked 8-bit `MERCSW.DLL`:
//!
//! - **Class 0: the entry is in the word, and no light reaches it.** The
//!   filter (16-bit `0x1001AFB0`, its class switch `0x1001B2A6`, the class 0
//!   arm `0x1001B33C`-`0x1001B380`; 8-bit `0x1001397B`-`0x100139AD`) rebuilds
//!   the word as `((word & 0x0F00) >> 4) | ((word & 0x00FF) >> 4)` and
//!   returns at once, before any light is read ([`class0_entry`]).
//! - **Class 1: a ramp the word names, stepped by the light.** Class 1 falls
//!   to the filter's default arm (16-bit `0x1001B480`; 8-bit `0x1001396A`):
//!   the face's light level comes from the shade routine (16-bit
//!   `0x1002F543`, called at `0x1001B557`; 8-bit `0x10022350`, called at
//!   `0x100135CA`) with the word's low byte as its third argument, and the
//!   tail (16-bit `0x1001B6FD`-`0x1001B72C`; 8-bit `0x10013784`-`0x1001379B`)
//!   puts `(word & 0x0F00) >> 4` in the entry's high nibble and the level in
//!   its low one ([`class1_ramp`], [`class1_level`]). The 16-bit routine's
//!   level is its light accumulator (128 the full light) times
//!   `(word & 0xFF) >> 1`, over `0x440`, below 1 none and above 15 fifteen
//!   (`0x1002F742`-`0x1002F77A`): the low byte is how bright the face can get.
//!   A node whose descriptor carries bit `0x400` returns the word unchanged
//!   (`0x1001B48B`; 8-bit `0x10013972` takes the class 0 rebuild instead);
//!   no world face this client draws sits on one (E6's census).
//! - **Both are drawn at full intensity.** The 16-bit dispatcher
//!   (`0x10053040`) sends classes `0x0000` and `0x1000` to one arm,
//!   `0x10053153`-`0x100532E3`: each corner takes the float palette
//!   `0x102880C0` at the entry, alpha `0xFF` (`0x1005321D`) and **intensity
//!   `0xFF` at `+0x10` (`0x10053224`)**, then the fog byte, mode `0x0F`. So a
//!   class 0 face shows its entry whatever the light, and a class 1 face the
//!   entry its light chose.
//!
//! What this module does not carry: the 8-bit arm (`0x1003D000`) shades an
//! entry at or above `0x30` (but `0x60`-`0x7F`, `0xEA`, `0xDF`) once more on
//! its ramp; the 16-bit arm, which Classic follows, does not. The light this
//! client hands [`entry`] is its own per-face term, `0..=1`, the mean of its
//! three channels, standing in for the 16-bit accumulator over 128: a
//! labelled stand-in for how `0x1002F543` sums the authored lights.

/// The 16-bit shade routine's full light, its accumulator's top.
pub const FULL_LIGHT: i32 = 128;

/// The divisor the routine's level is taken over (`idiv 0x440` at
/// `0x1002F759`).
pub const LEVEL_DIVISOR: i32 = 0x440;

/// Whether `word` is class 0 or class 1, the two this draws.
#[must_use]
pub const fn is_palette_class(word: u16) -> bool {
    word >> 12 <= 1
}

/// **A class 0 word's entry**: `((word & 0x0F00) >> 4) | ((word & 0x00FF) >>
/// 4)`, as the filter's class 0 arm rebuilds it. `0x00B0` (sol1's lasers)
/// is entry 11; `0x0FF0` is 255.
#[must_use]
pub const fn class0_entry(word: u16) -> u8 {
    (((word & 0x0F00) >> 4) | ((word & 0x00FF) >> 4)) as u8
}

/// **A class 1 word's ramp**, the entry's high nibble: `(word & 0x0F00) >>
/// 4`.
#[must_use]
pub const fn class1_ramp(word: u16) -> u8 {
    ((word & 0x0F00) >> 4) as u8
}

/// **A class 1 word's level on its ramp at `light`** (`0..=1` of the full
/// light): `light * 128 * ((word & 0xFF) >> 1) / 0x440`, truncated, below 1
/// none and above 15 fifteen.
#[must_use]
pub fn class1_level(word: u16, light: f32) -> u8 {
    let accumulator = (light.clamp(0.0, 1.0) * FULL_LIGHT as f32) as i32;
    let level = accumulator * (i32::from(word & 0xFF) >> 1) / LEVEL_DIVISOR;
    level.clamp(0, 15) as u8
}

/// **The palette entry a class 0 or class 1 word draws at `light`**, or
/// `None` for any other class.
#[must_use]
pub fn entry(word: u16, light: f32) -> Option<u8> {
    match word >> 12 {
        0 => Some(class0_entry(word)),
        1 => Some(class1_ramp(word) | class1_level(word, light)),
        _ => None,
    }
}

/// The entry a word draws in the full light: a class 0 word's own, a class 1
/// word's brightest. What Enhanced lights as the face's colour.
#[must_use]
pub fn entry_in_full_light(word: u16) -> Option<u8> {
    entry(word, 1.0)
}

/// The light a face's three channels stand for, their mean (see the module
/// note).
#[must_use]
pub fn light_of(intensity: [f32; 3]) -> f32 {
    (intensity[0] + intensity[1] + intensity[2]) / 3.0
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

    /// sol1's lasers, its beacons' authored word and the face tasks' frames.
    fn a_class_0_word_names_its_entry_whatever_the_light() {
        assert_eq!(entry(0x00B0, 0.0), Some(11));
        assert_eq!(entry(0x00B0, 1.0), Some(11));
        assert_eq!(entry(0x0FF0, 0.3), Some(255));
        // A face task's frame 63 is stored `63 << 4`.
        assert_eq!(entry(63 << 4, 0.5), Some(63));
        assert_eq!(entry(0, 1.0), Some(0));
    }

    /// The routine's arithmetic: 128 times the low byte's half over 0x440.
    fn a_class_1_word_steps_its_ramp_by_the_light() {
        // 0x1C80: ramp 0xC0, low byte 0x80 (half 64): 128 * 64 / 1088 = 7.5.
        assert_eq!(entry(0x1C80, 1.0), Some(0xC7));
        assert_eq!(entry(0x1C80, 0.5), Some(0xC3));
        assert_eq!(entry(0x1C80, 0.0), Some(0xC0));
        // 0x1440: half 32, 3.76 at full.
        assert_eq!(entry(0x1440, 1.0), Some(0x43));
        // 0x1EFF: half 127, 14.9 at full, never past 15.
        assert_eq!(entry(0x1EFF, 1.0), Some(0xEE));
        assert_eq!(class1_level(0x1EFF, 2.0), 14);
        // Below one, none.
        assert_eq!(class1_level(0x1004, 1.0), 0);
        assert_eq!(entry_in_full_light(0x1790), Some(0x78));
    }

    fn the_other_classes_are_not_drawn_from_the_palette() {
        for word in [0x2447, 0x47F0, 0x54C1, 0x3240] {
            assert_eq!(entry(word, 1.0), None, "{word:#06x}");
            assert!(!is_palette_class(word));
        }
        assert!(is_palette_class(0x00B0) && is_palette_class(0x1C80));
    }

    /// **The tests' audit, 2026-12-09: 3 tests folded into one table** of
    /// independent rows (the facts of `entry` over a surface word). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_surface_word_picks_its_palette_entry_as_these_rows_say() {
        run_rows(&[
            (
                "a_class_0_word_names_its_entry_whatever_the_light",
                a_class_0_word_names_its_entry_whatever_the_light,
            ),
            (
                "a_class_1_word_steps_its_ramp_by_the_light",
                a_class_1_word_steps_its_ramp_by_the_light,
            ),
            (
                "the_other_classes_are_not_drawn_from_the_palette",
                the_other_classes_are_not_drawn_from_the_palette,
            ),
        ]);
    }
}
