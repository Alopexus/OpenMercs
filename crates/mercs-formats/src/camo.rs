//! `CAMO` team camouflage assignments and the surface-word channel remap.
//!
//! A `CAMO` chunk binds one team identity to one camouflage scheme. The runtime
//! keeps those bindings in an eight-entry table which the model load path reads
//! to rewrite a face's texture channel. Both halves are pure arithmetic and are
//! reproduced here; nothing in this module resolves an image or touches a
//! device.
//!
//! See `docs/formats/bwd-camo.md` and
//! `docs/reverse-engineering/camouflage-remap.md`.

use serde::Serialize;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Ordinary BWD chunk header length.
pub const HEADER_LEN: usize = 8;
/// Payload length of a `CAMO` chunk: two little-endian `i32`.
pub const PAYLOAD_LEN: usize = 8;
/// Complete chunk size, header included. Every shipped chunk uses this size.
pub const CHUNK_LEN: usize = HEADER_LEN + PAYLOAD_LEN;

/// Entries in the runtime camouflage table, one per team identity.
pub const TEAM_COUNT: usize = 8;
/// Distinct camouflage schemes; the same closed range as a team identity.
pub const SCHEME_COUNT: usize = 8;

/// Base channel per scheme, the compiled table the remap indexes.
///
/// Entries 0 and 1 are unreachable: schemes 0 and 1 take the addition arm and
/// never consult this table. They are kept so that the constant matches the
/// module's eight bytes rather than a trimmed six.
pub const BASE_CHANNEL_TABLE: [u8; SCHEME_COUNT] = [0x00, 0x01, 0x56, 0x66, 0x76, 0x86, 0xf3, 0xf9];

/// The only low bytes the six-channel arm accepts.
pub const REMAPPED_LOW_BYTES: [u8; 6] = [0x00, 0x02, 0x04, 0x06, 0x08, 0x0a];

/// The low byte that selects the team-identity ramp instead.
pub const TEAM_RAMP_LOW_BYTE: u8 = 0x3f;

/// Mode written by the per-actor model reload enabler.
pub const MODE_MODEL_RELOAD: u16 = 0x100;
/// Mode written by the effect and projectile model creation enabler.
pub const MODE_EFFECT_CREATE: u16 = 0x200;

/// Sentinel meaning "no family-B team identity is available".
pub const NO_FAMILY_B_TEAM: i32 = -1;

/// A camouflage scheme, always inside `0..=7` by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct CamoScheme(u8);

impl CamoScheme {
    /// Accepts a value already known to be in range.
    pub const fn new(value: u8) -> Option<Self> {
        if (value as usize) < SCHEME_COUNT {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Applies the legacy signed clamp described in [`clamp_field`].
    pub const fn from_legacy(value: i32) -> Self {
        Self(clamp_field(value))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The legacy clamp, applied to both `CAMO` fields at the dispatch arm.
///
/// The original reads the value twice and writes
/// `if (v < 1) v = 0; else if (7 < v) v = 7;`. The comparisons are **signed**,
/// so a negative field collapses to 0 rather than being rejected. A reader that
/// treats the fields as unsigned turns `-1` into a huge index and diverges here.
pub const fn clamp_field(value: i32) -> u8 {
    if value < 1 {
        return 0;
    }
    if value > 7 {
        return 7;
    }
    value as u8
}

/// One `CAMO` chunk, both fields exactly as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CamoRecord {
    /// Team identity key, `+0x00`. Observed range 0 through 7.
    pub team_identity: i32,
    /// Camouflage scheme, `+0x04`. Observed range 0 through 7.
    pub scheme: i32,
}

/// The clamped form of a record, as the dispatch arm would apply it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClampedAssignment {
    /// Table slot the assignment lands in.
    pub slot: u8,
    /// Scheme the slot receives.
    pub scheme: CamoScheme,
    /// The stored key was outside `0..=7` and the clamp moved it, so this
    /// assignment **aliases** another team's slot rather than being rejected.
    pub key_clamped: bool,
    /// The stored scheme was outside `0..=7` and the clamp moved it.
    pub scheme_clamped: bool,
}

impl CamoRecord {
    /// Reproduces the signed clamp on both fields and reports whether either
    /// field moved.
    pub const fn clamped(self) -> ClampedAssignment {
        ClampedAssignment {
            slot: clamp_field(self.team_identity),
            scheme: CamoScheme::from_legacy(self.scheme),
            key_clamped: self.team_identity < 0 || self.team_identity > 7,
            scheme_clamped: self.scheme < 0 || self.scheme > 7,
        }
    }
}

/// The eight-entry runtime camouflage table.
///
/// The module image's initial contents were not recovered, so this reader
/// starts from the identity — team `n` wears scheme `n` — and says so rather
/// than implying an original default. Shipped ingest overwrites every slot: the
/// map resource carries a complete set of eight assignments before any scenario
/// override is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CamoTable {
    entries: [CamoScheme; TEAM_COUNT],
}

impl CamoTable {
    /// Team `n` wears scheme `n`.
    pub const fn identity() -> Self {
        Self {
            entries: [
                CamoScheme(0),
                CamoScheme(1),
                CamoScheme(2),
                CamoScheme(3),
                CamoScheme(4),
                CamoScheme(5),
                CamoScheme(6),
                CamoScheme(7),
            ],
        }
    }

    /// Applies one record, returning the clamped assignment that was performed.
    pub fn apply(&mut self, record: CamoRecord) -> ClampedAssignment {
        let assignment = record.clamped();
        if let Some(entry) = self.entries.get_mut(usize::from(assignment.slot)) {
            *entry = assignment.scheme;
        }
        assignment
    }

    /// Applies records in ingest order. Later records win, which is the whole
    /// of the base-plus-override rule.
    pub fn apply_all(&mut self, records: &[CamoRecord]) -> Vec<ClampedAssignment> {
        records.iter().map(|record| self.apply(*record)).collect()
    }

    /// Scheme worn by a team, or `None` when the team is outside `0..=7`. The
    /// read path's own bounds behaviour was not recovered, so this refuses
    /// rather than guessing.
    pub fn scheme(&self, team: u8) -> Option<CamoScheme> {
        self.entries.get(usize::from(team)).copied()
    }

    pub const fn entries(&self) -> &[CamoScheme; TEAM_COUNT] {
        &self.entries
    }
}

impl Default for CamoTable {
    fn default() -> Self {
        Self::identity()
    }
}

/// Everything outside the surface word that the remap reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemapContext {
    /// State of the enable flag both enablers write. When it is clear the word
    /// reaches only the dead substitution path and is returned untouched.
    pub enabled: bool,
    /// Mode written by whichever enabler bracketed this load.
    pub mode: u16,
    /// Scheme of the drawn actor's team, read from the runtime table.
    pub scheme: CamoScheme,
    /// Team identity of the drawn actor's group. The ramp arm adds this value
    /// **without** clamping it.
    pub team_identity: i32,
    /// Family-B team identity, or [`NO_FAMILY_B_TEAM`] when none is available.
    pub family_b_team: i32,
}

/// Rewrites one surface word for a camouflaged actor.
///
/// Pure. Never panics and never allocates. The additions wrap, which models the
/// original storing its result back into a halfword; with the shipped base
/// table no addition on the six-channel arm ever carries out of the low byte.
pub fn remap(word: u16, context: RemapContext, base_table: &[u8; SCHEME_COUNT]) -> u16 {
    if !context.enabled {
        return word;
    }

    let low = (word & 0x00ff) as u8;

    if REMAPPED_LOW_BYTES.contains(&low) {
        if context.mode != MODE_MODEL_RELOAD {
            return word;
        }
        let scheme = context.scheme.get();
        if scheme < 2 {
            // Schemes 0 and 1 are the addition arm, which is why the base
            // table's first two entries are unreachable.
            return word.wrapping_add(u16::from(scheme));
        }
        // The mask is redundant against `CamoScheme`'s invariant and is kept so
        // that the index is in range by inspection.
        let base = base_table[usize::from(scheme & 0x07)];
        let assembled = (word & 0xff00) | u16::from(base);
        return assembled.wrapping_add(u16::from(low >> 1));
    }

    if low == TEAM_RAMP_LOW_BYTE {
        let addend = if context.mode == MODE_MODEL_RELOAD {
            context.team_identity
        } else if context.family_b_team != NO_FAMILY_B_TEAM {
            context.family_b_team
        } else {
            return word;
        };
        return word.wrapping_add((addend & 0xffff) as u16);
    }

    word
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CamoError {
    TruncatedHeader,
    InvalidTag,
    DeclaredSizeMismatch { declared: usize, actual: usize },
    UnexpectedChunkSize { bytes: usize },
    UnexpectedPayloadLength { bytes: usize },
}

impl Display for CamoError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => write!(formatter, "CAMO header is truncated"),
            Self::InvalidTag => write!(formatter, "invalid CAMO tag"),
            Self::DeclaredSizeMismatch { declared, actual } => write!(
                formatter,
                "CAMO declares {declared} bytes, but slice contains {actual}"
            ),
            Self::UnexpectedChunkSize { bytes } => write!(
                formatter,
                "CAMO chunk is {bytes} bytes, not the {CHUNK_LEN} every shipped chunk uses"
            ),
            Self::UnexpectedPayloadLength { bytes } => write!(
                formatter,
                "CAMO payload is {bytes} bytes, not {PAYLOAD_LEN}"
            ),
        }
    }
}

impl Error for CamoError {}

/// Reads a complete `CAMO` chunk, header included.
pub fn parse_chunk(bytes: &[u8]) -> Result<CamoRecord, CamoError> {
    if bytes.len() < HEADER_LEN {
        return Err(CamoError::TruncatedHeader);
    }
    if bytes.get(0..4) != Some(b"CAMO") {
        return Err(CamoError::InvalidTag);
    }
    let declared = usize::try_from(u32_at(bytes, 4)).unwrap_or(usize::MAX);
    if declared != bytes.len() {
        return Err(CamoError::DeclaredSizeMismatch {
            declared,
            actual: bytes.len(),
        });
    }
    if declared != CHUNK_LEN {
        return Err(CamoError::UnexpectedChunkSize { bytes: declared });
    }
    parse_payload(&bytes[HEADER_LEN..])
}

/// Reads the eight-byte payload of a `CAMO` chunk.
pub fn parse_payload(bytes: &[u8]) -> Result<CamoRecord, CamoError> {
    if bytes.len() != PAYLOAD_LEN {
        return Err(CamoError::UnexpectedPayloadLength { bytes: bytes.len() });
    }
    Ok(CamoRecord {
        team_identity: i32_at(bytes, 0),
        scheme: i32_at(bytes, 4),
    })
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

fn i32_at(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("checked range"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(team_identity: i32, scheme: i32) -> Vec<u8> {
        let mut bytes = vec![0_u8; CHUNK_LEN];
        bytes[0..4].copy_from_slice(b"CAMO");
        bytes[4..8].copy_from_slice(&(CHUNK_LEN as u32).to_le_bytes());
        bytes[8..12].copy_from_slice(&team_identity.to_le_bytes());
        bytes[12..16].copy_from_slice(&scheme.to_le_bytes());
        bytes
    }

    fn context(mode: u16, scheme: u8) -> RemapContext {
        RemapContext {
            enabled: true,
            mode,
            scheme: CamoScheme::new(scheme).expect("scheme in range"),
            team_identity: 0,
            family_b_team: NO_FAMILY_B_TEAM,
        }
    }

    /// The 48 channels the six eligible low bytes reach under the eight
    /// schemes. Complete, not a subset: every scheme crossed with every
    /// eligible low byte.
    const CHANNEL_MATRIX: [[u8; 6]; SCHEME_COUNT] = [
        [0x00, 0x02, 0x04, 0x06, 0x08, 0x0a],
        [0x01, 0x03, 0x05, 0x07, 0x09, 0x0b],
        [0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b],
        [0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b],
        [0x76, 0x77, 0x78, 0x79, 0x7a, 0x7b],
        [0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b],
        [0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8],
        [0xf9, 0xfa, 0xfb, 0xfc, 0xfd, 0xfe],
    ];

    #[test]
    fn parses_a_chunk_and_its_payload_alike() {
        let bytes = chunk(3, 5);
        let record = parse_chunk(&bytes).unwrap();
        assert_eq!(record.team_identity, 3);
        assert_eq!(record.scheme, 5);
        assert_eq!(parse_payload(&bytes[HEADER_LEN..]).unwrap(), record);
    }

    #[test]
    fn rejects_a_chunk_that_is_not_sixteen_bytes() {
        let mut bytes = chunk(0, 0);
        bytes.push(0);
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        assert_eq!(
            parse_chunk(&bytes),
            Err(CamoError::UnexpectedChunkSize { bytes: 17 })
        );
        assert_eq!(parse_chunk(&[]), Err(CamoError::TruncatedHeader));
        assert_eq!(
            parse_payload(&[0, 0, 0, 0]),
            Err(CamoError::UnexpectedPayloadLength { bytes: 4 })
        );
    }

    #[test]
    fn a_negative_key_aliases_team_zero_and_a_high_scheme_saturates() {
        let record = parse_chunk(&chunk(-1, 9)).unwrap();
        assert_eq!(record.team_identity, -1);
        assert_eq!(record.scheme, 9);

        let assignment = record.clamped();
        assert_eq!(assignment.slot, 0);
        assert_eq!(assignment.scheme.get(), 7);
        assert!(assignment.key_clamped);
        assert!(assignment.scheme_clamped);

        let mut table = CamoTable::identity();
        table.apply(record);
        assert_eq!(table.scheme(0).unwrap().get(), 7);
        // Every other slot is untouched, which is what makes this an alias of
        // team 0 rather than a rejection.
        for team in 1..TEAM_COUNT as u8 {
            assert_eq!(table.scheme(team).unwrap().get(), team);
        }
    }

    #[test]
    fn the_clamp_is_signed_at_both_ends() {
        assert_eq!(clamp_field(i32::MIN), 0);
        assert_eq!(clamp_field(-1), 0);
        assert_eq!(clamp_field(0), 0);
        assert_eq!(clamp_field(7), 7);
        assert_eq!(clamp_field(8), 7);
        assert_eq!(clamp_field(i32::MAX), 7);
        assert_eq!(CamoScheme::from_legacy(-4096).get(), 0);
        assert_eq!(CamoScheme::from_legacy(255).get(), 7);
    }

    #[test]
    fn every_scheme_and_eligible_low_byte_reaches_its_documented_channel() {
        let mut seen = Vec::new();
        for (scheme, expected) in CHANNEL_MATRIX.iter().enumerate() {
            for (position, low) in REMAPPED_LOW_BYTES.iter().enumerate() {
                let result = remap(
                    u16::from(*low),
                    context(MODE_MODEL_RELOAD, scheme as u8),
                    &BASE_CHANNEL_TABLE,
                );
                assert_eq!(result, u16::from(expected[position]));
                assert!(result <= 0xff);
                seen.push(result);
            }
        }
        assert_eq!(seen.len(), 48);
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 48);
    }

    #[test]
    fn the_shipped_base_table_never_carries_out_of_the_low_byte() {
        for base in BASE_CHANNEL_TABLE.iter().skip(2) {
            for low in REMAPPED_LOW_BYTES {
                let sum = u16::from(*base) + u16::from(low >> 1);
                assert!(sum <= 0xff);
            }
        }
    }

    #[test]
    fn the_class_and_mid_nibbles_survive_the_substitution() {
        let word = 0x5a0a;
        let result = remap(word, context(MODE_MODEL_RELOAD, 6), &BASE_CHANNEL_TABLE);
        assert_eq!(result, 0x5af8);
        assert_eq!(result & 0xf000, word & 0xf000);
        assert_eq!(result & 0x0f00, word & 0x0f00);
    }

    #[test]
    fn the_first_two_base_entries_are_never_consulted() {
        let mut poisoned = BASE_CHANNEL_TABLE;
        poisoned[0] = 0xde;
        poisoned[1] = 0xad;
        for scheme in 0..2_u8 {
            for low in REMAPPED_LOW_BYTES {
                assert_eq!(
                    remap(
                        u16::from(low),
                        context(MODE_MODEL_RELOAD, scheme),
                        &poisoned
                    ),
                    u16::from(low) + u16::from(scheme)
                );
            }
        }
    }

    #[test]
    fn an_ineligible_low_byte_is_returned_unchanged_under_every_scheme() {
        for scheme in 0..SCHEME_COUNT as u8 {
            for low in 0_u16..=0xff {
                if REMAPPED_LOW_BYTES.contains(&(low as u8)) || low == u16::from(TEAM_RAMP_LOW_BYTE)
                {
                    continue;
                }
                let word = 0x5000 | low;
                assert_eq!(
                    remap(
                        word,
                        context(MODE_MODEL_RELOAD, scheme),
                        &BASE_CHANNEL_TABLE
                    ),
                    word
                );
            }
        }
    }

    #[test]
    fn the_effect_mode_leaves_an_eligible_low_byte_alone() {
        // The case a naive implementation gets wrong: the six-channel arm is
        // gated on mode 0x100 and must not run under mode 0x200.
        for scheme in 0..SCHEME_COUNT as u8 {
            let word = 0x5004;
            assert_eq!(
                remap(
                    word,
                    context(MODE_EFFECT_CREATE, scheme),
                    &BASE_CHANNEL_TABLE
                ),
                word
            );
        }
    }

    #[test]
    fn the_team_ramp_takes_a_different_addend_under_each_mode() {
        let word = 0x5000 | u16::from(TEAM_RAMP_LOW_BYTE);

        let mut reload = context(MODE_MODEL_RELOAD, 2);
        reload.team_identity = 5;
        reload.family_b_team = 1;
        assert_eq!(remap(word, reload, &BASE_CHANNEL_TABLE), word + 5);

        let mut effect = context(MODE_EFFECT_CREATE, 2);
        effect.team_identity = 5;
        effect.family_b_team = 1;
        assert_eq!(remap(word, effect, &BASE_CHANNEL_TABLE), word + 1);

        // The sentinel suppresses the second arm entirely.
        effect.family_b_team = NO_FAMILY_B_TEAM;
        assert_eq!(remap(word, effect, &BASE_CHANNEL_TABLE), word);

        // The reload arm is not clamped, so an out-of-range identity is added
        // verbatim instead of saturating at 7.
        reload.team_identity = 9;
        assert_eq!(remap(word, reload, &BASE_CHANNEL_TABLE), word + 9);
    }

    #[test]
    fn the_ramp_covers_eight_consecutive_channels() {
        let mut channels = Vec::new();
        for team in 0..TEAM_COUNT as i32 {
            let mut inputs = context(MODE_MODEL_RELOAD, 0);
            inputs.team_identity = team;
            channels.push(remap(
                u16::from(TEAM_RAMP_LOW_BYTE),
                inputs,
                &BASE_CHANNEL_TABLE,
            ));
        }
        assert_eq!(
            channels,
            vec![0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46]
        );
    }

    #[test]
    fn a_clear_enable_flag_suppresses_both_arms() {
        for low in [0x00_u16, 0x04, u16::from(TEAM_RAMP_LOW_BYTE)] {
            let mut inputs = context(MODE_MODEL_RELOAD, 6);
            inputs.enabled = false;
            inputs.team_identity = 3;
            let word = 0x5000 | low;
            assert_eq!(remap(word, inputs, &BASE_CHANNEL_TABLE), word);
        }
    }

    #[test]
    fn a_scenario_override_wins_over_the_complete_map_default() {
        // Depth-first ingest reads the included map's eight assignments first
        // and the scenario's sparse set last.
        let map_default = [
            CamoRecord {
                team_identity: 0,
                scheme: 4,
            },
            CamoRecord {
                team_identity: 1,
                scheme: 4,
            },
            CamoRecord {
                team_identity: 2,
                scheme: 4,
            },
            CamoRecord {
                team_identity: 3,
                scheme: 3,
            },
            CamoRecord {
                team_identity: 4,
                scheme: 3,
            },
            CamoRecord {
                team_identity: 5,
                scheme: 3,
            },
            CamoRecord {
                team_identity: 6,
                scheme: 1,
            },
            CamoRecord {
                team_identity: 7,
                scheme: 7,
            },
        ];
        let scenario = [
            CamoRecord {
                team_identity: 0,
                scheme: 5,
            },
            CamoRecord {
                team_identity: 2,
                scheme: 6,
            },
            CamoRecord {
                team_identity: 6,
                scheme: 2,
            },
        ];

        let mut table = CamoTable::identity();
        table.apply_all(&map_default);
        assert_eq!(
            table.entries().map(CamoScheme::get),
            [4, 4, 4, 3, 3, 3, 1, 7]
        );

        table.apply_all(&scenario);
        assert_eq!(
            table.entries().map(CamoScheme::get),
            [5, 4, 6, 3, 3, 3, 2, 7]
        );

        // The override changes what a face wears without touching the face.
        let word = 0x5004;
        let overridden = remap(
            word,
            RemapContext {
                enabled: true,
                mode: MODE_MODEL_RELOAD,
                scheme: table.scheme(2).unwrap(),
                team_identity: 2,
                family_b_team: NO_FAMILY_B_TEAM,
            },
            &BASE_CHANNEL_TABLE,
        );
        assert_eq!(overridden, 0x50f5);
    }

    #[test]
    fn the_table_refuses_a_team_outside_the_eight_slots() {
        let table = CamoTable::default();
        assert_eq!(table.scheme(7).unwrap().get(), 7);
        assert!(table.scheme(8).is_none());
        assert!(CamoScheme::new(8).is_none());
    }
}
