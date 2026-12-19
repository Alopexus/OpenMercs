//! **The clip a briefing's transmission plays**: the definition's
//! presentation name 0, as the original plays it, except where an audited
//! correction names another clip.
//!
//! The one correction is the owner's decision of 19 December 2026: the
//! Commander's first Sigurd mission, `SIG1CAM1`, names `NODATA` (the stock
//! "NO DATA AVAILABLE" clip), while the Mercenary mode's `NOVICE24`, which
//! flies the same scene, plays `SIG1BRF1.SMK`, the one clip shipped for it.
//! He took the Commander's `NODATA` for the developers' oversight. It is a
//! presentation correction, the same in both presets: the definition is
//! read as written and no ruleset byte, save or recording changes.
//!
//! **A row is keyed and guarded**, as the text corrections are: it applies
//! only to its definition, and only while that definition's presentation
//! name 0 reads what the row expects, so a definition of another edition or
//! an add-on that names something else is played as it names it. The
//! archive test `contract_fields::every_briefing_clip_correction_is_held_to_the_archive`
//! holds each row to the Titanium files. The briefing's view and the
//! client's player both ask [`briefing_clip`], so the panel and the film
//! cannot disagree. `docs/behavior/contract-briefing-fields.md`.

use mercs_campaign::career::Contract;

/// One audited correction of a briefing's clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipCorrection {
    /// The definition, in lower case.
    pub definition: &'static str,
    /// What the definition's presentation name 0 must read (in any case)
    /// for the row to apply.
    pub names: &'static str,
    /// The clip played instead, `SMK\<plays>.SMK`.
    pub plays: &'static str,
    /// A definition of the archive that already plays this clip.
    pub played_by: &'static str,
}

/// Every correction of a briefing's clip. Empty it to play every briefing
/// as the original does.
pub const BRIEFING_CLIP_CORRECTIONS: &[ClipCorrection] = &[ClipCorrection {
    definition: "sig1cam1",
    names: "nodata",
    plays: "sig1brf1",
    played_by: "novice24",
}];

/// The clip `contract`'s briefing plays: its presentation name 0, or the
/// clip of the correction that row's guard matches.
#[must_use]
pub fn briefing_clip(contract: &Contract) -> &str {
    let named = contract.presentation_names[0].as_str();
    BRIEFING_CLIP_CORRECTIONS
        .iter()
        .find(|row| {
            contract.definition.eq_ignore_ascii_case(row.definition)
                && named.trim().eq_ignore_ascii_case(row.names)
        })
        .map_or(named, |row| row.plays)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract(definition: &str, named: &str) -> Contract {
        let mut presentation_names: [String; 6] = Default::default();
        presentation_names[0] = named.into();
        Contract {
            definition: definition.into(),
            presentation_names,
            ..crate::shell::tests::blank_contract()
        }
    }

    #[test]
    fn a_row_applies_to_its_definition_while_it_names_what_the_row_expects() {
        for (definition, named, plays) in [
            ("sig1cam1", "NODATA", "sig1brf1"),
            ("SIG1CAM1", "nodata", "sig1brf1"),
            ("sig1cam1", "NODATA ", "sig1brf1"),
            ("sig2cam1", "NODATA", "NODATA"),
            ("masccam1", "nodata", "nodata"),
            ("sig1cam1", "sig1alt", "sig1alt"),
            ("bet1cam1", "bet1brf1", "bet1brf1"),
            ("", "", ""),
        ] {
            assert_eq!(
                briefing_clip(&contract(definition, named)),
                plays,
                "{definition} naming {named:?}"
            );
        }
    }

    #[test]
    fn the_table_is_one_row_in_lower_case() {
        assert_eq!(BRIEFING_CLIP_CORRECTIONS.len(), 1);
        for row in BRIEFING_CLIP_CORRECTIONS {
            for field in [row.definition, row.names, row.plays, row.played_by] {
                assert_eq!(field, field.to_ascii_lowercase());
                assert!(!field.is_empty());
            }
        }
    }
}
