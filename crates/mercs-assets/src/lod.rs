//! Level-of-detail selection.
//!
//! Detail is a property of the **resource**, chosen by symbol name, not of the
//! blocks inside one. A complete-unit model's symbol carries a chassis code, a
//! detail digit and a part name, and for every chassis with more than one
//! populated level the vertex and face counts fall strictly as the digit rises.
//! A lower digit is therefore more detailed.
//!
//! **The trap this module exists for:** the most detailed level is a
//! zero-block envelope for seven chassis. A selector that simply takes the
//! lowest digit draws nothing at all for them, and it looks exactly like a
//! missing model rather than a fallback that was never taken. See
//! `docs/reverse-engineering/model-identification.md`.

/// A symbol split into the parts the selector needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailName {
    /// Leading chassis or subject code, before the detail digit.
    pub code: String,
    /// The detail digit. Lower is more detailed.
    pub level: u8,
    /// Whatever follows the digit, identifying the part.
    pub part: String,
}

/// Split a symbol of the form `<code><digit><part>`.
///
/// Returns `None` when the name does not carry a detail digit, which is not an
/// error: plenty of resources are not levelled.
pub fn parse(symbol: &str) -> Option<DetailName> {
    let bytes = symbol.as_bytes();
    // The digit follows an alphabetic code of at least one character, and the
    // first digit in the name is the level. Scanning rather than fixing the
    // width keeps two- and three-character codes both working.
    let index = bytes.iter().position(u8::is_ascii_digit)?;
    if index == 0 {
        return None;
    }
    if !bytes[..index].iter().all(u8::is_ascii_alphabetic) {
        return None;
    }
    Some(DetailName {
        code: symbol[..index].to_string(),
        level: bytes[index] - b'0',
        part: symbol[index + 1..].to_string(),
    })
}

/// One candidate offered to the selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub symbol: &'a str,
    pub level: u8,
    /// Whether the resource actually holds geometry. An envelope with no
    /// blocks is **populated: false**.
    pub populated: bool,
}

/// Choose the most detailed populated candidate at or above `requested`.
///
/// "At or above" means a numerically greater-or-equal digit, since a higher
/// digit is coarser. Asking for level 1 on a chassis whose level 1 is an empty
/// envelope yields level 2, and so on.
///
/// Returns `None` only when no candidate is populated at all, which is a real
/// condition worth surfacing rather than substituting something arbitrary.
pub fn select<'a>(candidates: &[Candidate<'a>], requested: u8) -> Option<Candidate<'a>> {
    candidates
        .iter()
        .filter(|c| c.populated && c.level >= requested)
        .min_by_key(|c| c.level)
        .or_else(|| {
            // Nothing at or coarser than the request: fall back to the most
            // detailed populated level that exists, rather than drawing
            // nothing.
            candidates
                .iter()
                .filter(|c| c.populated)
                .min_by_key(|c| c.level)
        })
        .copied()
}

/// Candidates whose level is unpopulated, for reporting.
///
/// Worth surfacing at import time: an unpopulated most-detailed level is a
/// property of the shipped data, and silently falling back hides it.
pub fn empty_levels<'a>(candidates: &'a [Candidate<'a>]) -> Vec<u8> {
    let mut levels: Vec<u8> = candidates
        .iter()
        .filter(|c| !c.populated)
        .map(|c| c.level)
        .collect();
    levels.sort_unstable();
    levels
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

    fn candidate(symbol: &str, level: u8, populated: bool) -> Candidate<'_> {
        Candidate {
            symbol,
            level,
            populated,
        }
    }

    fn a_levelled_symbol_splits_into_code_digit_and_part() {
        let parsed = parse("AD3_FULL").expect("should split");
        assert_eq!(parsed.code, "AD");
        assert_eq!(parsed.level, 3);
        assert_eq!(parsed.part, "_FULL");
    }

    fn a_symbol_without_a_digit_is_not_an_error() {
        assert_eq!(parse("TURRET"), None);
    }

    fn a_symbol_beginning_with_a_digit_is_rejected() {
        assert_eq!(parse("1ABC"), None);
    }

    /// **The tests' audit, 2026-12-09: 3 tests folded into one table** of
    /// independent rows (the facts of `parse` over a symbol). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_symbol_parses_as_these_rows_say() {
        run_rows(&[
            (
                "a_levelled_symbol_splits_into_code_digit_and_part",
                a_levelled_symbol_splits_into_code_digit_and_part,
            ),
            (
                "a_symbol_without_a_digit_is_not_an_error",
                a_symbol_without_a_digit_is_not_an_error,
            ),
            (
                "a_symbol_beginning_with_a_digit_is_rejected",
                a_symbol_beginning_with_a_digit_is_rejected,
            ),
        ]);
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_candidate_fixture_holds() {
        // the_lowest_populated_level_is_the_most_detailed_choice
        {
            let candidates = [
                candidate("AD1", 1, true),
                candidate("AD2", 2, true),
                candidate("AD4", 4, true),
            ];
            assert_eq!(
                select(&candidates, 1).unwrap().symbol,
                "AD1",
                "the_lowest_populated_level_is_the_most_detailed_choice"
            );
        }
        // an_empty_most_detailed_level_falls_through_instead_of_drawing_nothing
        // The hazard this module exists for. Level 1 is an empty envelope for
        // seven chassis, and a naive selector would draw nothing.
        {
            let candidates = [
                candidate("AN1", 1, false),
                candidate("AN2", 2, true),
                candidate("AN3", 3, true),
            ];
            let chosen = select(&candidates, 1).expect("a populated level exists");
            assert_eq!(
                chosen.symbol, "AN2",
                "an_empty_most_detailed_level_falls_through_instead_of_drawing_nothing"
            );
            assert_eq!(
                empty_levels(&candidates),
                vec![1],
                "an_empty_most_detailed_level_falls_through_instead_of_drawing_nothing"
            );
        }
        // asking_for_a_coarser_level_gets_that_level_not_the_finest
        {
            let candidates = [
                candidate("AD1", 1, true),
                candidate("AD2", 2, true),
                candidate("AD4", 4, true),
            ];
            assert_eq!(
                select(&candidates, 2).unwrap().symbol,
                "AD2",
                "asking_for_a_coarser_level_gets_that_level_not_the_finest"
            );
            assert_eq!(
                select(&candidates, 3).unwrap().symbol,
                "AD4",
                "asking_for_a_coarser_level_gets_that_level_not_the_finest"
            );
        }
        // a_request_beyond_the_coarsest_level_falls_back_rather_than_failing
        // Asking for a level coarser than anything present must still draw
        // something; the finest populated level is the only sensible answer.
        {
            let candidates = [candidate("CM2", 2, true), candidate("CM3", 3, true)];
            assert_eq!(
                select(&candidates, 9).unwrap().symbol,
                "CM2",
                "a_request_beyond_the_coarsest_level_falls_back_rather_than_failing"
            );
        }
        // a_chassis_with_no_populated_level_at_all_returns_nothing
        {
            let candidates = [candidate("XX1", 1, false), candidate("XX2", 2, false)];
            assert_eq!(
                select(&candidates, 1),
                None,
                "a_chassis_with_no_populated_level_at_all_returns_nothing"
            );
            assert_eq!(
                empty_levels(&candidates),
                vec![1, 2],
                "a_chassis_with_no_populated_level_at_all_returns_nothing"
            );
        }
    }
}
