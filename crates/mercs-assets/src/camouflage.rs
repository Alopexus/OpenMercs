//! A mission's camouflage table, and an actor's surface words as the
//! per-actor model reload rewrites them.
//!
//! The transform itself is recovered in `mercs_formats::camo` and specified in
//! `docs/reverse-engineering/camouflage-remap.md`. This is its wiring: the
//! table the `CAMO` chunks build, and the word the drawn actor's team gives a
//! face. Two arms reach a Mech:
//!
//! - **the six-channel arm** moves low bytes `0, 2, 4, 6, 8, 0x0A` to the run of
//!   the team's scheme, which is its paint;
//! - **the team ramp** adds the team identity to low byte `0x3F`, so a decal's
//!   channel lands on registry `0x13F + team`. Every one of the 68 scenes with
//!   Mechs binds `0x13F` to `0x146` to the eight hi-colour logos in the logo
//!   slots' order (`THFEDCOM`, `THDRACON`, `THFREERL`, `THCLWOLF`, `THCLSJAG`,
//!   `THCLBEAR`, `THHANSON`, `THPIRAT1`), so this is how a Mech wears its side's
//!   insignia.

use mercs_formats::{bwd, camo};

/// The table the mission's `CAMO` chunks leave, applied in ingest order.
///
/// `resources` are `(name, bytes)` in ingest order, depth-first and pre-order
/// with repeats, as a closure holds them. The map resource carries all eight
/// assignments and a scenario's chunks override them afterwards; applying
/// every chunk in that order is the whole of the base-plus-override rule. See
/// `docs/formats/bwd-camo.md`.
#[must_use]
pub fn table(resources: &[(String, Vec<u8>)]) -> camo::CamoTable {
    let mut table = camo::CamoTable::default();
    for (_, content) in resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag != "CAMO" {
                continue;
            }
            if let Ok(bytes) = bwd::chunk_bytes(content, chunk)
                && let Ok(record) = camo::parse_chunk(bytes)
            {
                table.apply(record);
            }
        }
    }
    table
}

/// One of an actor's surface words, as its model reload leaves it.
///
/// The per-actor reload (`0x1001E9DF`) arms the remap in mode `0x100`, the
/// actor mode, for every actor model, its wreck state included. A team outside
/// the table's eight is left alone: no shipped `STAR` record carries one, and
/// the ramp arm's unclamped addition would walk off the logos.
#[must_use]
pub fn actor_word(word: u16, table: &camo::CamoTable, team: u32) -> u16 {
    let Some(scheme) = u8::try_from(team).ok().and_then(|t| table.scheme(t)) else {
        return word;
    };
    camo::remap(
        word,
        camo::RemapContext {
            enabled: true,
            mode: camo::MODE_MODEL_RELOAD,
            scheme,
            team_identity: team as i32,
            family_b_team: camo::NO_FAMILY_B_TEAM,
        },
        &camo::BASE_CHANNEL_TABLE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A decal's `0x7C3F` walks the logo ramp: team 4, Smoke Jaguar in the
    /// slot order, draws channel `0x43`, registry `0x143`.
    #[test]
    fn the_decal_word_takes_the_team_s_logo() {
        let table = camo::CamoTable::default();
        for team in 0..8u32 {
            assert_eq!(actor_word(0x7C3F, &table, team), 0x7C3F + team as u16);
        }
    }

    /// The paint's low bytes move to the team's scheme run; a word outside
    /// both arms is untouched, and so is a team outside the table.
    #[test]
    fn the_paint_moves_to_the_scheme_and_the_rest_is_left() {
        let table = camo::CamoTable::default();
        // Scheme 3 (the identity table gives team 3 scheme 3): base 0x66, plus
        // the halved low byte.
        assert_eq!(actor_word(0x5004, &table, 3), 0x5066 + 2);
        assert_eq!(actor_word(0x5012, &table, 3), 0x5012);
        assert_eq!(actor_word(0x7C3F, &table, 9), 0x7C3F);
    }
}
