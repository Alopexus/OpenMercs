//! Proofread archive text for display (tester feedback item 18).
//!
//! The campaign's prose carries misspellings its authors never caught
//! (`Countract`, `canidate`, `opperations`, an `an small`, a tab escape that
//! lost its backslash). This module holds the reviewed corrections and
//! applies them **only where text is shown**: the archive, its checksums,
//! the definitions' names, what a save stores and everything the campaign
//! decides on are read as written.
//!
//! **A correction is keyed and guarded.** Each row names a resource, a field
//! and the exact text it expects there, and it replaces that text as a whole
//! word only. A resource of another edition or an add-on that carries
//! different text matches no row and is shown untouched; the same resource
//! with the same slip is corrected the same way. Corrected text matches no
//! row, so a second pass changes nothing.
//!
//! **What is left alone**, each for a reason the review list gives
//! (`docs/behavior/archive-text-corrections.md`): the developers' own notes,
//! the two deliberately corrupted transmissions, lines in other languages,
//! names of people, units and worlds whose spelling is the archive's own,
//! and house-style variants (`Mechwarrior`, `Comstar`).
//!
//! It lives in this crate because the screens that show archive text sit in
//! three crates above it (`mercs-app`'s HUD, `mercs-shell`'s views, the
//! client) and share no other.

use std::borrow::Cow;

mod table;
pub use table::CORRECTIONS;

/// Which text of a resource a correction applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    /// A campaign definition's `NEWS`.
    News,
    /// A campaign definition's `CTNT`, the contract's offer.
    Body,
    /// A briefing's or a debrief's `ORDR`.
    Orders,
    /// A personnel record's description.
    Biography,
    /// A mission table record's description.
    Objective,
}

/// One reviewed correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Correction {
    /// The resource's name in lower case, or `*` for any (objectives: the
    /// HUD holds a mission table and not the scene's name).
    pub resource: &'static str,
    pub field: Field,
    /// The text as the archive writes it.
    pub find: &'static str,
    pub replace: &'static str,
}

/// Whether `text[at..]` begins a whole-word occurrence of `find`: not
/// preceded by a letter, a digit or a backslash (which would make its first
/// letter an escape), and not followed by a letter or a digit.
fn whole_word(text: &str, at: usize, find: &str) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + find.len()..].chars().next();
    !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '\\')
        && !after.is_some_and(|c| c.is_ascii_alphanumeric())
}

fn replace_words<'a>(text: Cow<'a, str>, find: &str, replace: &str) -> Cow<'a, str> {
    if !text.contains(find) {
        return text;
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = 0;
    let mut changed = false;
    let mut from = 0;
    while let Some(found) = text[from..].find(find) {
        let at = from + found;
        if whole_word(&text, at, find) {
            out.push_str(&text[rest..at]);
            out.push_str(replace);
            rest = at + find.len();
            changed = true;
        }
        from = at + find.len();
    }
    if !changed {
        return text;
    }
    out.push_str(&text[rest..]);
    Cow::Owned(out)
}

/// `text`, the `field` of `resource`, as a screen should show it. Borrowed
/// back unchanged when no correction applies, which is nearly always.
#[must_use]
pub fn correct<'a>(resource: &str, field: Field, text: &'a str) -> Cow<'a, str> {
    let mut out = Cow::Borrowed(text);
    for row in &CORRECTIONS {
        if row.field == field
            && (row.resource == "*" || row.resource.eq_ignore_ascii_case(resource))
        {
            out = replace_words(out, row.find, row.replace);
        }
    }
    out
}

/// A mission objective's description as a screen should show it. The rows
/// are the objectives' own, whatever scene carries them.
#[must_use]
pub fn objective(text: &str) -> Cow<'_, str> {
    correct("*", Field::Objective, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_reported_misspellings_are_corrected_where_they_are_written() {
        let body = "\\lDraconis Combine Counter-Insurgency Countract\\n\n\\n\nThe Draconis Combine requires an small but experienced Mercenary unit.";
        assert_eq!(
            correct("BET4CAM1", Field::Body, body),
            "\\lDraconis Combine Counter-Insurgency Contract\\n\n\\n\nThe Draconis Combine requires a small but experienced Mercenary unit."
        );
        assert_eq!(
            correct(
                "out1cam1",
                Field::Body,
                "The ideal canidate has over five years"
            ),
            "The ideal candidate has over five years"
        );
        // The same words in a field or a resource that has no such row are
        // another text and stay as they are.
        assert_eq!(correct("bet4cam1", Field::News, body), body);
        assert_eq!(correct("addon1cam", Field::Body, body), body);
        assert!(matches!(
            correct("bet4cam1", Field::Body, "Nothing to mend here."),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn a_correction_takes_whole_words_and_leaves_escapes_alone() {
        // A tab escape that lost its backslash, beside ones that kept it.
        let journal = "\\cMechWarrior's Campaign Journal\\n\n\\n\n\\tMay 3, 3045\\n\n\\tWe're two hours out.\\n\n\\n\ntMay 3, 3045\\n\n\\tLast thought.";
        let shown = correct("big1brf1", Field::Orders, journal);
        assert_eq!(shown.matches("\\tMay 3, 3045").count(), 2);
        assert!(!shown.contains("\ntMay"));
        assert!(!shown.contains("\\\\tMay"));
        // A word inside a longer word is not that word.
        assert_eq!(
            replace_words(
                Cow::Borrowed("plent plenty replent plent."),
                "plent",
                "plenty"
            ),
            "plenty plenty replent plenty."
        );
        assert_eq!(
            replace_words(
                Cow::Borrowed("Liezens' air; the Liezens'x"),
                "Liezens'",
                "Liezen's"
            ),
            "Liezen's air; the Liezens'x"
        );
        assert_eq!(
            objective("See Rebel Command safetly to Nav Delta"),
            "See Rebel Command safely to Nav Delta"
        );
        assert_eq!(
            objective("Escape from New Ivaarsen at     Nav Simga"),
            "Escape from New Ivaarsen at     Nav Sigma"
        );
    }

    /// `GRA1BRF1` writes its mission pay "500,00", a digit short of the
    /// 500,000 the mission pays and `GRA2BRF1` writes. The row anchors on
    /// the tab before the figure; the whole figure and other briefings stay.
    #[test]
    fn gra1s_mission_pay_reads_its_whole_figure() {
        let orders = "Mean Temperature:\\t25 Celsius.\\n\r\nMission Pay:\\t\\t500,00 plus bounty and bonus.\\n \r\nExpected Resistance:\\tDread Legion\\n";
        let shown = correct("GRA1BRF1", Field::Orders, orders);
        assert!(
            shown.contains("Mission Pay:\\t\\t500,000 plus bounty and bonus.\\n"),
            "{shown}"
        );
        assert_eq!(shown.len(), orders.len() + 1);
        assert_eq!(correct("gra1brf1", Field::Orders, &shown), shown);
        assert_eq!(correct("gra2brf1", Field::Orders, orders), orders);
        assert_eq!(correct("gra1brf1", Field::Body, orders), orders);
    }

    /// Every row is safe to apply twice: its replacement holds no whole-word
    /// occurrence of its own text, nor of any other row's for that field.
    #[test]
    fn the_table_is_idempotent_and_has_no_duplicate_or_empty_row() {
        let mut seen = std::collections::BTreeSet::new();
        for row in &CORRECTIONS {
            assert!(!row.find.is_empty() && row.find != row.replace, "{row:?}");
            assert_eq!(row.resource, row.resource.to_ascii_lowercase(), "{row:?}");
            assert!(
                seen.insert((row.resource, row.field, row.find)),
                "twice: {row:?}"
            );
            let once = correct(row.resource, row.field, row.find).into_owned();
            assert_eq!(once, row.replace, "{row:?}");
            assert_eq!(correct(row.resource, row.field, &once), once, "{row:?}");
        }
        assert_eq!(seen.len(), CORRECTIONS.len());
    }
}
