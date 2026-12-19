//! **Free play's named scenarios**: which entry of the 23-entry table a
//! settled mission marks done, and which definition a free-play board
//! offers for an entry.
//!
//! **The mark is the original's rule.** The debrief constructor `0x1001EDE1`
//! (the branch at `0x1001F61D`), in the Commander's mode and on a definition
//! whose selector is 2, 3 or 4, overwrites characters 3 to 7 of the scene
//! the mission flew with `1scn1` and looks the result up in the table at
//! `0x100AB918` without regard to case; a hit sets that entry's flag
//! (`0x1001F700`). The outcome is tested only after it (`0x1001F734`), so a
//! lost mission marks as a won one does. A Commander's death leaves the
//! constructor before the branch and marks nothing; here it ends the session
//! before the debrief, which is the same.
//!
//! **Two departures sit above it**, the owner's decision of 20 December 2026
//! (ADR 0297): the original's board never offers a named scenario (its
//! random contracts are written over them), and ours does, so the entries
//! must be playable and must leave the board.
//!
//! - [`MARK_EXCEPTIONS`]: `dow2scn1` reads `dow1scn1` to the rule, which
//!   the table does not hold, so entry 14 would stay on the board for good.
//!   Its scene marks it. Empty the table to keep the original's rule.
//! - [`STAND_INS`]: thirteen entries become definition names the Titanium
//!   archive does not hold. Each is offered as the one-mission story
//!   contract that flies its scene, from an audited table held to the
//!   archive by `tests/free_play_named.rs` in `mercs-shell`. A row applies
//!   only where the archive lacks the built name and its contract flies the
//!   entry's scene, so an archive that holds the built name plays its own.
//!
//! The flags are the career's `named_scenario_completion`, saved as they
//! always were: nothing here changes a save, a ruleset or a recording.
//! `docs/behavior/free-play-named-scenarios.md`.

use crate::career::{Career, Contract, Mode};
use crate::progression::{NAMED_SCENARIOS_TABLE, ResourceSource};

/// The entry of the table the original's debrief marks for a mission
/// flying `scene`: its characters 3 to 7 overwritten by `1scn1` (what
/// follows them kept), found without regard to case.
#[must_use]
pub fn debrief_entry(scene: &str) -> Option<usize> {
    let bytes = scene.as_bytes();
    let stem = bytes.get(..3)?;
    let mut name = stem.to_vec();
    name.extend_from_slice(b"1scn1");
    name.extend_from_slice(bytes.get(8..).unwrap_or_default());
    NAMED_SCENARIOS_TABLE
        .iter()
        .position(|entry| entry.as_bytes().eq_ignore_ascii_case(&name))
}

/// A scene that marks an entry the original's rule cannot reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkException {
    /// The scene flown, in lower case.
    pub scene: &'static str,
    /// The entry it marks.
    pub entry: usize,
    /// The one story contract of the Titanium archive that flies it.
    pub flown_by: &'static str,
}

/// Every exception to the debrief's rule. Empty it to mark entries as the
/// original does, under which entry 14 is never marked.
pub const MARK_EXCEPTIONS: &[MarkException] = &[MarkException {
    scene: "dow2scn1",
    entry: 14,
    flown_by: "masgcam1",
}];

/// The entry a settled mission flying `scene` marks: the original's rule,
/// then [`MARK_EXCEPTIONS`].
#[must_use]
pub fn marked_entry(scene: &str) -> Option<usize> {
    debrief_entry(scene).or_else(|| {
        MARK_EXCEPTIONS
            .iter()
            .find(|row| row.scene.eq_ignore_ascii_case(scene))
            .map(|row| row.entry)
    })
}

/// The debrief's mark: in the Commander's mode, on a contract whose
/// selector is 2, 3 or 4, the entry the flown scene names is marked done,
/// whatever the outcome. Returns the entry marked.
pub fn mark(career: &mut Career, contract: &Contract) -> Option<usize> {
    if career.mode != Mode::MercenaryCommander || !matches!(contract.campaign_type_selector, 2..=4)
    {
        return None;
    }
    let entry = marked_entry(&contract.scenario)?;
    career.named_scenario_completion[entry] = true;
    Some(entry)
}

/// The definition name the board builder `0x1000A530` makes of an entry:
/// `SCN` replaced by `cam`.
#[must_use]
pub fn built_name(scene: &str) -> String {
    let bytes = scene.as_bytes();
    let mut name = bytes[..4].to_vec();
    name.extend_from_slice(b"cam");
    name.extend_from_slice(&bytes[7..]);
    String::from_utf8_lossy(&name).into_owned()
}

/// One entry offered as the contract that flies its scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandIn {
    /// The entry of [`NAMED_SCENARIOS_TABLE`].
    pub entry: usize,
    /// The entry's scene, in lower case.
    pub scene: &'static str,
    /// The name the builder makes of it, which the Titanium archive lacks.
    pub builds: &'static str,
    /// The definition offered instead: the one story contract that flies
    /// the scene.
    pub offers: &'static str,
}

const fn stand_in(
    entry: usize,
    scene: &'static str,
    builds: &'static str,
    offers: &'static str,
) -> StandIn {
    StandIn {
        entry,
        scene,
        builds,
        offers,
    }
}

/// The thirteen entries the Titanium archive does not define, each with the
/// one-mission story contract (selector 2) that flies its scene there.
pub const STAND_INS: [StandIn; 13] = [
    stand_in(10, "big1scn1", "big1cam1", "mas1cam1"),
    stand_in(11, "buz1scn1", "buz1cam1", "mas8cam1"),
    stand_in(12, "dom1scn1", "dom1cam1", "mas6cam1"),
    stand_in(13, "dou1scn1", "dou1cam1", "masbcam1"),
    stand_in(14, "dow2scn1", "dow2cam1", "masgcam1"),
    stand_in(15, "myb1scn1", "myb1cam1", "masccam1"),
    stand_in(16, "rec1scn1", "rec1cam1", "mas3cam1"),
    stand_in(17, "rev1scn1", "rev1cam1", "mas5cam1"),
    stand_in(18, "rog1scn1", "rog1cam1", "mas4cam1"),
    stand_in(19, "sur1scn1", "sur1cam1", "mas2cam1"),
    stand_in(20, "wou1scn1", "wou1cam1", "mas7cam1"),
    stand_in(21, "med1scn1", "med1cam1", "masdcam1"),
    stand_in(22, "mou1scn1", "mou1cam1", "masecam1"),
];

/// Whether `source` holds `name` as a definition with a header flying
/// `scene`, or with any header when `scene` is `None`.
fn holds(source: &impl ResourceSource, name: &str, scene: Option<&str>) -> bool {
    source
        .definition(name)
        .and_then(|d| d.header)
        .is_some_and(|h| scene.is_none_or(|s| h.scenario.eq_ignore_ascii_case(s)))
}

/// The definition a free-play board offers for `entry`: the built name, or
/// its [`STAND_INS`] row's contract where the archive lacks the built name
/// and that contract flies the entry's scene.
#[must_use]
pub fn offered_name(entry: usize, source: &impl ResourceSource) -> String {
    let scene = NAMED_SCENARIOS_TABLE[entry];
    let built = built_name(scene);
    if holds(source, &built, None) {
        return built;
    }
    STAND_INS
        .iter()
        .find(|row| row.entry == entry && row.builds.eq_ignore_ascii_case(&built))
        .filter(|row| holds(source, row.offers, Some(scene)))
        .map_or(built, |row| row.offers.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_reads_characters_3_to_7_without_regard_to_case() {
        for (scene, entry) in [
            ("bet3scn1", Some(1)),
            ("BET5SCN1", Some(1)),
            ("betxscn1", Some(1)),
            ("lut4scn1", Some(9)),
            ("Out3SCN1", Some(8)),
            ("big1scn1", Some(10)),
            ("rec2scn9", Some(16)),
            ("dow2scn1", None),
            ("ran1scn1", None),
            ("bet3scn1.bwd", None),
            ("be", None),
            ("", None),
        ] {
            assert_eq!(debrief_entry(scene), entry, "{scene:?}");
        }
    }

    #[test]
    fn entry_14_is_reached_only_by_its_exception() {
        let rule: Vec<usize> = ["bet", "big", "dow", "lut"]
            .iter()
            .filter_map(|stem| debrief_entry(&format!("{stem}9scn9")))
            .collect();
        assert_eq!(rule, [1, 10, 9], "dow reaches nothing by the rule");
        assert_eq!(marked_entry("dow2scn1"), Some(14));
        assert_eq!(marked_entry("DOW2SCN1"), Some(14));
        assert_eq!(marked_entry("dow3scn1"), None);
        assert_eq!(MARK_EXCEPTIONS.len(), 1);
        for row in MARK_EXCEPTIONS {
            assert_eq!(debrief_entry(row.scene), None, "{row:?} is the rule's own");
            assert!(NAMED_SCENARIOS_TABLE[row.entry].eq_ignore_ascii_case(row.scene));
            assert!(
                STAND_INS
                    .iter()
                    .any(|s| s.entry == row.entry && s.offers == row.flown_by)
            );
        }
    }

    #[test]
    fn the_stand_ins_are_the_last_thirteen_entries_each_its_own_contract() {
        let mut offers: Vec<&str> = Vec::new();
        for (index, row) in STAND_INS.iter().enumerate() {
            assert_eq!(row.entry, 10 + index);
            assert_eq!(
                row.scene,
                NAMED_SCENARIOS_TABLE[row.entry].to_ascii_lowercase()
            );
            assert_eq!(row.builds, built_name(row.scene));
            for field in [row.scene, row.builds, row.offers] {
                assert_eq!(field, field.to_ascii_lowercase());
            }
            assert!(row.offers.starts_with("mas") && row.offers.ends_with("cam1"));
            offers.push(row.offers);
        }
        offers.sort_unstable();
        offers.dedup();
        assert_eq!(offers.len(), 13);
    }
}
