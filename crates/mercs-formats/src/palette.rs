//! Archive `PAL` colour tables and `LUMA` light ramps.
//!
//! A `PAL` resource is a headerless 256-entry table of three six-bit channels
//! stored in red, green, blue order. A `LUMA` resource is a headerless 16-by-256
//! index remap: one row per light level, each byte a destination palette index.
//!
//! Both readers require an exact length and reject out-of-range values. See
//! `docs/formats/palette.md`. Decoded colour tables are original content and
//! must not be exported from a local probe.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub const PALETTE_LEN: usize = 768;
pub const PALETTE_ENTRIES: usize = 256;
pub const PALETTE_ENTRY_LEN: usize = 3;

/// Largest value any archived channel byte takes; the domain is six-bit.
pub const MAX_CHANNEL_VALUE: u8 = 63;

/// Shift the legacy conversion applies when widening a channel to eight bits.
pub const CHANNEL_WIDENING_SHIFT: u32 = 2;

pub const LIGHT_RAMP_LEN: usize = 4096;
pub const LIGHT_RAMP_LEVELS: usize = 16;
pub const LIGHT_RAMP_ROW_LEN: usize = 256;

/// One six-bit colour-table entry.
///
/// Channel order is established by the Win32 palette-entry construction the
/// legacy code performs. The values are not eight-bit intensities; use
/// [`PaletteEntry::widened`] to obtain the legacy eight-bit triple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PaletteEntry {
    pub red_6bit: u8,
    pub green_6bit: u8,
    pub blue_6bit: u8,
}

impl PaletteEntry {
    /// Channels in stored order.
    pub fn channels_6bit(&self) -> [u8; PALETTE_ENTRY_LEN] {
        [self.red_6bit, self.green_6bit, self.blue_6bit]
    }

    /// The legacy widening: a left shift by two, not a rescale to full range.
    /// The maximum six-bit value therefore widens to 252, not 255.
    pub fn widened(&self) -> [u8; PALETTE_ENTRY_LEN] {
        [
            widen_channel(self.red_6bit),
            widen_channel(self.green_6bit),
            widen_channel(self.blue_6bit),
        ]
    }
}

/// Widens one six-bit channel the way the legacy conversion does.
pub fn widen_channel(value: u8) -> u8 {
    value << CHANNEL_WIDENING_SHIFT
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Palette {
    entries: Vec<PaletteEntry>,
}

impl Palette {
    pub fn entries(&self) -> &[PaletteEntry] {
        &self.entries
    }

    pub fn entry(&self, index: u8) -> PaletteEntry {
        self.entries[usize::from(index)]
    }
}

impl Palette {
    /// A palette from 768 raw six-bit channel bytes, unchecked; the inverse of
    /// [`Palette::bytes_6bit`] for a table a fade produced.
    #[must_use]
    pub fn from_6bit_bytes(bytes: &[u8; PALETTE_LEN]) -> Self {
        Self {
            entries: bytes
                .chunks_exact(PALETTE_ENTRY_LEN)
                .map(|chunk| PaletteEntry {
                    red_6bit: chunk[0],
                    green_6bit: chunk[1],
                    blue_6bit: chunk[2],
                })
                .collect(),
        }
    }

    /// The 768 six-bit channel bytes in stored order, which is what the
    /// cross-fade blends.
    #[must_use]
    pub fn bytes_6bit(&self) -> [u8; PALETTE_LEN] {
        let mut bytes = [0u8; PALETTE_LEN];
        for (entry, chunk) in self
            .entries
            .iter()
            .zip(bytes.chunks_exact_mut(PALETTE_ENTRY_LEN))
        {
            chunk.copy_from_slice(&entry.channels_6bit());
        }
        bytes
    }

    /// Every entry widened to the legacy eight-bit triple, as a display shows
    /// it.
    #[must_use]
    pub fn widened_table(&self) -> [[u8; PALETTE_ENTRY_LEN]; PALETTE_ENTRIES] {
        let mut table = [[0u8; PALETTE_ENTRY_LEN]; PALETTE_ENTRIES];
        for (out, entry) in table.iter_mut().zip(self.entries.iter()) {
            *out = entry.widened();
        }
        table
    }
}

/// The cross-fade between two palettes, as the record at `0x100B1910` runs it.
///
/// `0x1004A545` sets one up: the current table is a copy of `from`, each byte
/// of the delta is `to - from` **as a byte**, and a sixteen-bit accumulator per
/// byte starts at zero. `0x1004A653` steps it once a frame while the counter is
/// below the step count: every accumulator takes its delta, the current byte
/// takes the accumulator's truncating quotient by the step count, and the
/// accumulator keeps the remainder — an integer line-drawing fade, so after
/// `steps` steps every byte has moved by exactly its delta and lands on `to`.
/// See `docs/formats/palette.md`, *The cross-fade*.
///
/// The bytes are the six-bit channel bytes of a `PAL`; nothing here widens
/// them, because the original blends the stored values and widens on upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteFade {
    current: Vec<u8>,
    delta: Vec<i8>,
    accumulator: Vec<i16>,
    steps: i32,
    counter: i32,
}

impl PaletteFade {
    /// A fade from one table to another over `steps` frames. A step count
    /// below one is read as one, which is the caller's own clamp at
    /// `0x1006B573`.
    #[must_use]
    pub fn between(from: &[u8; PALETTE_LEN], to: &[u8; PALETTE_LEN], steps: i32) -> Self {
        Self {
            current: from.to_vec(),
            delta: from
                .iter()
                .zip(to.iter())
                .map(|(a, b)| b.wrapping_sub(*a) as i8)
                .collect(),
            accumulator: vec![0; PALETTE_LEN],
            steps: steps.max(1),
            counter: 0,
        }
    }

    /// One frame's step. Returns whether anything moved; a finished fade
    /// leaves its table where it is.
    pub fn step(&mut self) -> bool {
        if self.counter >= self.steps {
            return false;
        }
        for ((byte, delta), accumulator) in self
            .current
            .iter_mut()
            .zip(self.delta.iter())
            .zip(self.accumulator.iter_mut())
        {
            *accumulator = accumulator.wrapping_add(i16::from(*delta));
            let whole = i32::from(*accumulator) / self.steps;
            let remainder = i32::from(*accumulator) % self.steps;
            *byte = byte.wrapping_add(whole as u8);
            *accumulator = remainder as i16;
        }
        self.counter += 1;
        true
    }

    /// Whether every step has been taken.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.counter >= self.steps
    }

    /// The table as it stands, six-bit channel bytes.
    #[must_use]
    pub fn current(&self) -> &[u8] {
        &self.current
    }

    #[must_use]
    pub fn steps(&self) -> i32 {
        self.steps
    }
}

/// A 16-level index remap. Each row is copied wholesale into the rasteriser's
/// remap buffer; it is a light ramp, not a translucency or blending table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LightRamp {
    rows: Vec<Vec<u8>>,
}

impl LightRamp {
    pub fn level_count(&self) -> usize {
        self.rows.len()
    }

    /// Checked accessor. Levels outside 0 through 15 are rejected.
    pub fn row(&self, level: usize) -> Result<&[u8], PaletteError> {
        self.rows
            .get(level)
            .map(Vec::as_slice)
            .ok_or(PaletteError::LevelOutOfRange { level })
    }

    /// Reproduces the legacy consumer, which clamps the requested light level
    /// into the stored range before offsetting the base by `level * 256`.
    pub fn row_clamped(&self, level: i32) -> &[u8] {
        let highest = self.rows.len().saturating_sub(1);
        let index = usize::try_from(level).unwrap_or(0).min(highest);
        &self.rows[index]
    }

    /// True when the row maps every index to itself.
    pub fn is_identity_row(&self, level: usize) -> Result<bool, PaletteError> {
        let row = self.row(level)?;
        Ok(row
            .iter()
            .enumerate()
            .all(|(index, value)| usize::from(*value) == index))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteError {
    PaletteLength {
        actual: usize,
    },
    ChannelOutOfRange {
        entry: usize,
        channel: usize,
        value: u8,
    },
    LightRampLength {
        actual: usize,
    },
    LevelOutOfRange {
        level: usize,
    },
}

impl Display for PaletteError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::PaletteLength { actual } => write!(
                formatter,
                "PAL resource must be exactly {PALETTE_LEN} bytes, but has {actual}"
            ),
            Self::ChannelOutOfRange {
                entry,
                channel,
                value,
            } => write!(
                formatter,
                "PAL entry {entry} channel {channel} is {value}, above the six-bit maximum {MAX_CHANNEL_VALUE}"
            ),
            Self::LightRampLength { actual } => write!(
                formatter,
                "LUMA resource must be exactly {LIGHT_RAMP_LEN} bytes, but has {actual}"
            ),
            Self::LevelOutOfRange { level } => write!(
                formatter,
                "LUMA light level {level} is outside 0 through {}",
                LIGHT_RAMP_LEVELS - 1
            ),
        }
    }
}

impl Error for PaletteError {}

/// Reads a `PAL` resource: 256 entries of three six-bit channels, no header.
pub fn parse_pal(bytes: &[u8]) -> Result<Palette, PaletteError> {
    if bytes.len() != PALETTE_LEN {
        return Err(PaletteError::PaletteLength {
            actual: bytes.len(),
        });
    }

    let mut entries = Vec::with_capacity(PALETTE_ENTRIES);
    for (entry, chunk) in bytes.chunks_exact(PALETTE_ENTRY_LEN).enumerate() {
        for (channel, value) in chunk.iter().enumerate() {
            if *value > MAX_CHANNEL_VALUE {
                return Err(PaletteError::ChannelOutOfRange {
                    entry,
                    channel,
                    value: *value,
                });
            }
        }
        entries.push(PaletteEntry {
            red_6bit: chunk[0],
            green_6bit: chunk[1],
            blue_6bit: chunk[2],
        });
    }
    Ok(Palette { entries })
}

/// Reads a `LUMA` resource: 16 rows of 256 destination indices, no header.
pub fn parse_luma(bytes: &[u8]) -> Result<LightRamp, PaletteError> {
    if bytes.len() != LIGHT_RAMP_LEN {
        return Err(PaletteError::LightRampLength {
            actual: bytes.len(),
        });
    }
    Ok(LightRamp {
        rows: bytes
            .chunks_exact(LIGHT_RAMP_ROW_LEN)
            .map(<[u8]>::to_vec)
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_palette() -> Vec<u8> {
        (0..PALETTE_ENTRIES)
            .flat_map(|entry| {
                let base = (entry % 64) as u8;
                [base, (base + 1) % 64, (base + 2) % 64]
            })
            .collect()
    }

    fn identity_light_ramp() -> Vec<u8> {
        (0..LIGHT_RAMP_LEVELS)
            .flat_map(|level| {
                (0..LIGHT_RAMP_ROW_LEN).map(move |index| {
                    if level == LIGHT_RAMP_LEVELS - 1 {
                        index as u8
                    } else {
                        (index * level / LIGHT_RAMP_LEVELS) as u8
                    }
                })
            })
            .collect()
    }

    #[test]
    fn parses_a_six_bit_palette_in_stored_channel_order() {
        let palette = parse_pal(&synthetic_palette()).unwrap();
        assert_eq!(palette.entries().len(), PALETTE_ENTRIES);
        assert_eq!(palette.entry(0).channels_6bit(), [0, 1, 2]);
        assert_eq!(palette.entry(63).red_6bit, 63);
        assert_eq!(palette.entry(64).channels_6bit(), [0, 1, 2]);
    }

    /// **Every malformed palette or light ramp is refused with its own error**
    /// (the tests' audit, 2026-12-08: 5 tests of one shape folded into a row
    /// each). A row is the test it replaces, the error given (`None` when
    /// none was) and the error it must give.
    #[test]
    fn rejects_what_it_should() {
        let ramp = parse_luma(&identity_light_ramp()).unwrap();
        let rows: [(&str, Option<PaletteError>, PaletteError); 6] = [
            (
                "rejects_a_palette_one_byte_short",
                {
                    let mut bytes = synthetic_palette();
                    bytes.pop();
                    parse_pal(&bytes).err()
                },
                PaletteError::PaletteLength { actual: 767 },
            ),
            (
                "rejects_a_palette_one_byte_long",
                {
                    let mut bytes = synthetic_palette();
                    bytes.push(0);
                    parse_pal(&bytes).err()
                },
                PaletteError::PaletteLength { actual: 769 },
            ),
            (
                "rejects_a_channel_above_the_six_bit_maximum",
                {
                    let mut bytes = synthetic_palette();
                    bytes[7] = 64;
                    parse_pal(&bytes).err()
                },
                PaletteError::ChannelOutOfRange {
                    entry: 2,
                    channel: 1,
                    value: 64,
                },
            ),
            (
                "rejects_a_light_ramp_one_byte_short",
                {
                    let mut bytes = identity_light_ramp();
                    bytes.pop();
                    parse_luma(&bytes).err()
                },
                PaletteError::LightRampLength { actual: 4095 },
            ),
            (
                "rejects_a_light_level_above_the_last_row",
                ramp.row(LIGHT_RAMP_LEVELS).err(),
                PaletteError::LevelOutOfRange { level: 16 },
            ),
            (
                "rejects_a_light_level_above_the_last_row",
                ramp.is_identity_row(16).err(),
                PaletteError::LevelOutOfRange { level: 16 },
            ),
        ];
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    #[test]
    fn widens_channels_with_the_documented_shift() {
        assert_eq!(widen_channel(0), 0);
        assert_eq!(widen_channel(1), 4);
        assert_eq!(widen_channel(MAX_CHANNEL_VALUE), 252);
        let palette = parse_pal(&synthetic_palette()).unwrap();
        assert_eq!(palette.entry(0).widened(), [0, 4, 8]);
        assert_eq!(palette.entry(61).widened(), [244, 248, 252]);
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_light_ramp_fixture_holds() {
        // reads_sixteen_light_ramp_rows
        {
            let ramp = parse_luma(&identity_light_ramp()).unwrap();
            assert_eq!(
                ramp.level_count(),
                LIGHT_RAMP_LEVELS,
                "reads_sixteen_light_ramp_rows"
            );
            assert_eq!(
                ramp.row(0).unwrap().len(),
                LIGHT_RAMP_ROW_LEN,
                "reads_sixteen_light_ramp_rows"
            );
            assert!(
                !ramp.is_identity_row(0).unwrap(),
                "reads_sixteen_light_ramp_rows"
            );
        }
        // round_trips_an_identity_light_ramp_row
        {
            let ramp = parse_luma(&identity_light_ramp()).unwrap();
            let row = ramp.row(LIGHT_RAMP_LEVELS - 1).unwrap();
            assert!(
                row.iter()
                    .enumerate()
                    .all(|(index, value)| usize::from(*value) == index),
                "round_trips_an_identity_light_ramp_row"
            );
            assert!(
                ramp.is_identity_row(15).unwrap(),
                "round_trips_an_identity_light_ramp_row"
            );
        }
        // clamps_light_levels_the_way_the_consumer_does
        {
            let ramp = parse_luma(&identity_light_ramp()).unwrap();
            assert_eq!(
                ramp.row_clamped(99),
                ramp.row(15).unwrap(),
                "clamps_light_levels_the_way_the_consumer_does"
            );
            assert_eq!(
                ramp.row_clamped(-3),
                ramp.row(0).unwrap(),
                "clamps_light_levels_the_way_the_consumer_does"
            );
            assert_eq!(
                ramp.row_clamped(4),
                ramp.row(4).unwrap(),
                "clamps_light_levels_the_way_the_consumer_does"
            );
        }
    }

    // ----- the cross-fade ----------------------------------------------------

    fn table(value: u8) -> [u8; PALETTE_LEN] {
        [value; PALETTE_LEN]
    }

    /// The integer fade lands exactly on its target after its step count, and
    /// moves by whole steps of the delta on the way — the remainder carried,
    /// not dropped.
    #[test]
    fn a_fade_reaches_its_target_exactly_in_its_step_count() {
        let mut fade = PaletteFade::between(&table(10), &table(17), 3);
        assert_eq!(fade.current()[0], 10);
        assert!(fade.step());
        // 7 / 3 = 2, remainder 1
        assert_eq!(fade.current()[0], 12);
        assert!(fade.step());
        // (1 + 7) / 3 = 2, remainder 2
        assert_eq!(fade.current()[0], 14);
        assert!(fade.step());
        // (2 + 7) / 3 = 3, remainder 0
        assert_eq!(fade.current()[0], 17);
        assert!(fade.finished());
        assert!(!fade.step(), "a finished fade does not move");
        assert_eq!(fade.current()[0], 17);
    }

    /// A fade downward truncates toward zero, as `idiv` does, and still lands.
    #[test]
    fn a_downward_fade_truncates_toward_zero_and_lands() {
        let mut fade = PaletteFade::between(&table(63), &table(0), 4);
        let mut seen = Vec::new();
        while fade.step() {
            seen.push(fade.current()[0]);
        }
        // -63 / 4 = -15 r -3; (-3-63)/4 = -16 r -2; (-2-63)/4 = -16 r -1;
        // (-1-63)/4 = -16 r 0.
        assert_eq!(seen, [48, 32, 16, 0]);
    }

    /// One step is one jump, which is what the nuke's instant mode asks for.
    #[test]
    fn a_one_step_fade_is_a_jump_and_a_zero_step_count_reads_as_one() {
        let mut jump = PaletteFade::between(&table(3), &table(40), 1);
        jump.step();
        assert_eq!(jump.current()[5], 40);
        let mut clamped = PaletteFade::between(&table(3), &table(40), 0);
        assert_eq!(clamped.steps(), 1);
        clamped.step();
        assert_eq!(clamped.current()[5], 40);
    }

    #[test]
    fn a_palette_round_trips_through_its_bytes_and_widens_by_a_shift() {
        let mut bytes = [0u8; PALETTE_LEN];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = (index % 64) as u8;
        }
        let palette = Palette::from_6bit_bytes(&bytes);
        assert_eq!(palette.bytes_6bit(), bytes);
        assert_eq!(palette.widened_table()[1], [12, 16, 20]);
        assert_eq!(palette.widened_table()[21], [63 << 2, 0, 4]);
    }
}
