//! The two layout resources the cockpit HUD loads: the `HUD` group's record
//! a chassis's `HUDF` names, and the `CPIT` group's record its `CPTF` names.
//!
//! Both are read by the simulation module at mission start
//! (`0x10024696` and `0x100248C1`) and described in
//! `docs/behavior/hud.md`. The `HUD` record is 73 little-endian `i32`s —
//! five pairs, three scalars and fifteen rectangles — and the `CPIT` record
//! is 98 little-endian `i16`s: five rectangles, nineteen rectangles and one
//! pair, each rectangle as `x y w h`.
//!
//! **The rectangles' range rule is the original's.** A `HUD` rectangle with
//! any component outside 0 through 100 is written as **all zeros**, not
//! rejected and not clamped; a reimplementation that does either diverges on
//! any authored value outside the range. The shipped records are inside it.

use std::fmt;

/// Size in bytes of a `HUD` group resource.
pub const HUD_LAYOUT_LEN: usize = 292;
/// Size in bytes of a `CPIT` group resource.
pub const COCKPIT_LAYOUT_LEN: usize = 196;
/// How many wireframe overlays the `HUD` record carries.
pub const OVERLAY_COUNT: usize = 15;
/// How many element rectangles the `CPIT` record overrides.
pub const COCKPIT_ELEMENT_COUNT: usize = 19;

/// Which body section each of the fifteen wireframe overlays reports, in
/// the damage dispatcher's location codes (1 head, 2 left torso, 3 centre
/// torso, 4 right torso, 5 left arm, 6 right arm, 7 left leg, 8 right leg):
/// the table at `0x1009FC80`. Even-indexed overlays read the front armour
/// and odd-indexed ones the rear; the head has one.
pub const OVERLAY_SECTIONS: [u8; OVERLAY_COUNT] = [1, 3, 3, 2, 2, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8];

/// The `HUD` record as loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudLayout {
    /// Five pairs at `0x10099F68`, whose consumers are not attributed.
    pub pairs: [[i32; 2]; 5],
    /// Three scalars at `0x100B7780`; the first is the `SHP` identifier of
    /// the damage wireframe, before the resolution index is added.
    pub scalars: [i32; 3],
    /// Fifteen overlays as `x y w h` **in pixels of the base 320×200
    /// wireframe**, after the range rule.
    ///
    /// Read as percentages until 2026-09-06, which they are not: the
    /// layout apply divides each by the *base* variant's own width or
    /// height (`0x1006095C` opens the shape at its bare identifier for
    /// exactly that) and multiplies by the drawn variant's, so the values
    /// carry from the small figure's grid to whichever one is on screen.
    /// The range rule below still reads 0..100 because the base figure is
    /// smaller than that on both axes.
    pub overlays: [[i32; 4]; OVERLAY_COUNT],
}

impl HudLayout {
    /// The `SHP` identifier of the damage wireframe at resolution index 0.
    #[must_use]
    pub fn wireframe_sprite(&self) -> i32 {
        self.scalars[0]
    }
}

/// The `CPIT` record as loaded, every rectangle `x y w h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CockpitLayout {
    /// The five cockpit-frame rectangles (all zero in the shipped record).
    pub cockpit: [[i16; 4]; 5],
    /// The nineteen element rectangles that override the compiled table's
    /// elements 0 through 18.
    pub elements: [[i16; 4]; COCKPIT_ELEMENT_COUNT],
    pub pair: [i16; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudLayoutError(String);

impl fmt::Display for HudLayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for HudLayoutError {}

/// Read a `HUD` group resource.
pub fn scan(bytes: &[u8]) -> Result<HudLayout, HudLayoutError> {
    if bytes.len() != HUD_LAYOUT_LEN {
        return Err(HudLayoutError(format!(
            "a HUD layout is {HUD_LAYOUT_LEN} bytes, not {}",
            bytes.len()
        )));
    }
    let word = |index: usize| {
        let at = index * 4;
        i32::from_le_bytes(bytes[at..at + 4].try_into().expect("length checked"))
    };
    let mut pairs = [[0; 2]; 5];
    for (index, pair) in pairs.iter_mut().enumerate() {
        *pair = [word(index * 2), word(index * 2 + 1)];
    }
    let scalars = [word(10), word(11), word(12)];
    let mut overlays = [[0; 4]; OVERLAY_COUNT];
    for (index, overlay) in overlays.iter_mut().enumerate() {
        let base = 13 + index * 4;
        let read = [word(base), word(base + 1), word(base + 2), word(base + 3)];
        // `0x100247B6`–`0x100247FF`: any component outside 0..=100 zeroes
        // all four, and the loader carries on.
        *overlay = if read.iter().all(|value| (0..=100).contains(value)) {
            read
        } else {
            [0; 4]
        };
    }
    Ok(HudLayout {
        pairs,
        scalars,
        overlays,
    })
}

/// Read a `CPIT` group resource.
pub fn scan_cockpit(bytes: &[u8]) -> Result<CockpitLayout, HudLayoutError> {
    if bytes.len() != COCKPIT_LAYOUT_LEN {
        return Err(HudLayoutError(format!(
            "a cockpit layout is {COCKPIT_LAYOUT_LEN} bytes, not {}",
            bytes.len()
        )));
    }
    let half = |index: usize| {
        let at = index * 2;
        i16::from_le_bytes(bytes[at..at + 2].try_into().expect("length checked"))
    };
    let rect = |index: usize| {
        [
            half(index),
            half(index + 1),
            half(index + 2),
            half(index + 3),
        ]
    };
    let mut cockpit = [[0; 4]; 5];
    for (index, entry) in cockpit.iter_mut().enumerate() {
        *entry = rect(index * 4);
    }
    let mut elements = [[0; 4]; COCKPIT_ELEMENT_COUNT];
    for (index, entry) in elements.iter_mut().enumerate() {
        *entry = rect(20 + index * 4);
    }
    Ok(CockpitLayout {
        cockpit,
        elements,
        pair: [half(96), half(97)],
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

    fn hud_bytes(words: &[i32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    fn the_hud_record_splits_into_pairs_scalars_and_overlays() {
        let mut words = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 238, 0, 0];
        for i in 0..OVERLAY_COUNT as i32 {
            words.extend([i, i + 1, i + 2, i + 3]);
        }
        let layout = scan(&hud_bytes(&words)).expect("valid");
        assert_eq!(layout.pairs[3], [7, 8]);
        assert_eq!(layout.wireframe_sprite(), 238);
        assert_eq!(layout.overlays[14], [14, 15, 16, 17]);
    }

    fn an_overlay_outside_the_range_is_zeroed_whole_and_nothing_else_is() {
        let mut words = vec![0; 13];
        for i in 0..OVERLAY_COUNT as i32 {
            words.extend([i, 5, 5, 5]);
        }
        words[13 + 2 * 4 + 1] = 101;
        words[13 + 5 * 4 + 3] = -1;
        let layout = scan(&hud_bytes(&words)).expect("valid");
        assert_eq!(layout.overlays[2], [0; 4]);
        assert_eq!(layout.overlays[5], [0; 4]);
        assert_eq!(layout.overlays[1], [1, 5, 5, 5]);
        assert_eq!(layout.overlays[6], [6, 5, 5, 5]);
    }

    fn a_hud_record_of_the_wrong_length_is_refused() {
        assert!(scan(&[0; 291]).is_err());
        assert!(scan(&[0; 293]).is_err());
    }

    fn the_cockpit_record_reads_its_rectangles_as_halves() {
        let mut halves: Vec<i16> = vec![0; 98];
        halves[20..24].copy_from_slice(&[13, 10, 67, 50]);
        halves[92..96].copy_from_slice(&[10, 183, 100, 17]);
        halves[96] = 7;
        halves[97] = -3;
        let bytes: Vec<u8> = halves.iter().flat_map(|h| h.to_le_bytes()).collect();
        let layout = scan_cockpit(&bytes).expect("valid");
        assert_eq!(layout.cockpit, [[0; 4]; 5]);
        assert_eq!(layout.elements[0], [13, 10, 67, 50]);
        assert_eq!(layout.elements[18], [10, 183, 100, 17]);
        assert_eq!(layout.pair, [7, -3]);
        assert!(scan_cockpit(&[0; 200]).is_err());
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `scan` and `scan_cockpit`). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_hud_layout_reads_as_these_rows_say() {
        run_rows(&[
            (
                "the_hud_record_splits_into_pairs_scalars_and_overlays",
                the_hud_record_splits_into_pairs_scalars_and_overlays,
            ),
            (
                "an_overlay_outside_the_range_is_zeroed_whole_and_nothing_else_is",
                an_overlay_outside_the_range_is_zeroed_whole_and_nothing_else_is,
            ),
            (
                "a_hud_record_of_the_wrong_length_is_refused",
                a_hud_record_of_the_wrong_length_is_refused,
            ),
            (
                "the_cockpit_record_reads_its_rectangles_as_halves",
                the_cockpit_record_reads_its_rectangles_as_halves,
            ),
        ]);
    }
}
