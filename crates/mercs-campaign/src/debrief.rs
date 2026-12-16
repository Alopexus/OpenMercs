//! The debrief's own text and the table the shell writes into it.
//!
//! The original's debrief (the constructor `0x1001EDE1`) shows one authored
//! text per outcome: the scene's `DBFS` when the mission succeeded and its
//! `DBFF` otherwise (`0x1001C6EA`). The text is an `ORDR` page in the
//! briefing's markup ([`crate::authored`]); where it says `\q` the shell
//! writes the caller's string, which the payment rule `0x1001BB15` has just
//! filled with the objectives table. A random contract's two texts are not in
//! the archive: the generator `0x1004F490` writes them from two strings
//! compiled into the shell, which [`Catalog`] reads as data.
//!
//! See docs/behavior/campaign-mission-result.md, *The debrief's text*.

use crate::career::Mode;
use crate::random_contract::Catalog;
use crate::settlement;
use mercs_sim::result::{CareerHandoff, MissionResult};

/// The resource the debrief shows, `0x1001C6EA`: the scene name's first four
/// characters (stopping at a NUL or a `.`), `_`-padded to four, then `dbfs`
/// for a success (outcome code 2) and `dbff` for any other code.
///
/// The shell upper-cases the name (`0x1000739D`) before it looks it up; the
/// archive's lookup is blind to case, and this project's names are lower
/// case. A name beginning `RAN` is a random contract's, which the shell
/// takes from the generator's files rather than the archive (`0x100076EB`).
#[must_use]
pub fn text_name(scenario: &str, success: bool) -> String {
    let mut name: String = scenario
        .chars()
        .take_while(|&c| c != '\0' && c != '.')
        .take(4)
        .collect::<String>()
        .to_ascii_lowercase();
    while name.chars().count() < 4 {
        name.push('_');
    }
    name.push_str(if success { "dbfs" } else { "dbff" });
    name
}

/// A random contract's debrief text, as the generator `0x1004F490` writes
/// it into `ranNdbfs` and `ranNdbff`: the shell's own success string with the
/// contract's success award in it, or its failure string.
///
/// The award the generator prints is the one the offer and the briefing
/// print as the mission's pay, the definition's `contract_award_a`, grouped
/// in threes ([`grouped`], `0x1005108F`). `None` when the catalog was read
/// without the two strings.
#[must_use]
pub fn random_text(catalog: &Catalog, success: bool, award_a: i32) -> Option<String> {
    let format = if success {
        &catalog.debrief_success
    } else {
        &catalog.debrief_failure
    };
    if format.is_empty() {
        return None;
    }
    Some(if success {
        format.replacen("%s", &grouped(award_a), 1)
    } else {
        format.clone()
    })
}

/// **Whether the debrief texts' tables are corrected** (wave 5's B16b; the
/// owner: "that sounds like an accidental omission. Perhaps we can craft
/// something for them?").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebriefTable {
    /// The texts as authored: `bet4dbff` and `big1dbfs` carry no `\q`, so
    /// their debriefs show no objectives table, as the original's shell
    /// shows them. `MERCS_DEBRIEF_TABLE=authored`.
    Authored,
    /// Every text [`TABLE_REPAIRS`] names gets its `\q`, in both presets.
    #[default]
    Corrected,
}

impl DebriefTable {
    /// The lever's value: `authored` keeps the texts as authored; anything
    /// else, or nothing, corrects them.
    #[must_use]
    pub fn from_lever(value: Option<&str>) -> Self {
        match value {
            Some(v) if v.trim().eq_ignore_ascii_case("authored") => Self::Authored,
            _ => Self::Corrected,
        }
    }
}

/// **The two debrief texts the authors left without a `\q`**, so without
/// the objectives table every other campaign debrief shows. Their siblings
/// (the other 134, `bet4dbfs` and `big1dbff` among them) put it on a line
/// of its own after the letter, at the end of the first page, in all but
/// six: [`with_table`] puts it there.
pub const TABLE_REPAIRS: [&str; 2] = ["bet4dbff", "big1dbfs"];

/// `raw`, the text named `name`, with its `\q` restored when `rule`
/// corrects it and [`TABLE_REPAIRS`] names it: a `\q` line inserted
/// before the first `\s` (at the end when there is none). A text that
/// already carries a `\q`, or one not named, is returned as it is; the
/// authored text is never edited, only this copy of it.
#[must_use]
pub fn with_table(name: &str, raw: String, rule: DebriefTable) -> String {
    let named = TABLE_REPAIRS
        .iter()
        .any(|repair| repair.eq_ignore_ascii_case(name));
    if rule == DebriefTable::Authored || !named || raw.contains("\\q") || raw.contains("\\Q") {
        return raw;
    }
    let at = raw.find("\\s").unwrap_or(raw.len());
    let mut out = String::with_capacity(raw.len() + 6);
    out.push_str(&raw[..at]);
    out.push_str("\\n\\q\\n");
    out.push_str(&raw[at..]);
    out
}

/// A number with its digits grouped in threes by commas, `0x1005108F`:
/// `2000000` is `2,000,000`, `-1500` is `-1,500`.
#[must_use]
pub fn grouped(value: i32) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// One row of the objectives table, `0x1001BB15`, in its columns: *Time*,
/// *Type*, *Objective*, *Status* and, in career mode, *Reward*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Minutes and seconds, the hours computed and dropped
    /// ([`settlement::display_time`]); `None` prints `DNF`.
    pub time: Option<(i32, i32)>,
    /// The objective's result kind by name: 0 *Default*, 1 *Target*, 2
    /// *Bonus*, 4 *Bounty*, 8 *Return*, anything else *Unknown*.
    pub kind: &'static str,
    /// The description, each run of blanks and control characters one
    /// space (`0x1001B5C5`).
    pub objective: String,
    /// *Successful* or *Failed*.
    pub status: &'static str,
    /// What the row pays in career mode: the kind's rate when it succeeded
    /// and nothing when it did not, for kinds 1, 2 and 4; nothing for kind
    /// 8 and an unknown kind. `None` (a blank cell) for kind 0, and for
    /// every row outside career mode.
    pub reward: Option<i32>,
}

/// The table the shell writes where a debrief's text says `\q`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    /// Career mode: the *Reward* column and the cash bounty are printed.
    pub career: bool,
    /// The visible objectives, completed ones first by elapsed time, then
    /// the ones that never completed.
    pub rows: Vec<Row>,
    /// Every enemy Mech and other unit destroyed, by anyone (the handoff's
    /// two tallies).
    pub kills: u32,
    /// In career mode with a kill, the cash bounty: the kills at the kind-4
    /// rate. The line is *Cash bounty for N confirmed kill(s)*. Outside
    /// career mode the table ends *Total confirmed kills: N* instead.
    pub bounty: Option<i32>,
}

/// The objectives table, `0x1001BB15`, at the contract's three objective
/// rates: the result's visible objectives sorted by elapsed time
/// (`0x1001B557`: a negative time sorts after every completed one), each
/// with its kind, status and reward.
///
/// The original sorts with `qsort`, which leaves equal times in no
/// particular order; a stable sort keeps the result's order there.
#[must_use]
pub fn table(result: &MissionResult, handoff: CareerHandoff, rates: [i32; 3], mode: Mode) -> Table {
    let career = mode == Mode::MercenaryCommander;
    let mut objectives: Vec<_> = result.objectives.iter().collect();
    objectives.sort_by_key(|o| (o.elapsed_seconds < 0, o.elapsed_seconds));
    let rows = objectives
        .into_iter()
        .map(|o| {
            let rate = |index: usize| Some(if o.succeeded { rates[index] } else { 0 });
            let (kind, reward) = match o.kind {
                0 => ("Default", None),
                1 => ("Target", rate(0)),
                2 => ("Bonus", rate(1)),
                4 => ("Bounty", rate(2)),
                8 => ("Return", Some(0)),
                _ => ("Unknown", Some(0)),
            };
            Row {
                time: settlement::display_time(o.elapsed_seconds),
                kind,
                objective: collapse(&mercs_formats::proofread::objective(&o.description)),
                status: if o.succeeded { "Successful" } else { "Failed" },
                reward: reward.filter(|_| career),
            }
        })
        .collect();
    let kills = handoff.confirmed_kills();
    let bounty = (career && kills > 0).then(|| {
        i32::try_from(kills)
            .unwrap_or(i32::MAX)
            .wrapping_mul(rates[2])
    });
    Table {
        career,
        rows,
        kills,
        bounty,
    }
}

/// `0x1001B5C5`: every run of characters below `!` becomes one space; the
/// ends are not trimmed.
fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = false;
    for c in text.chars() {
        if c < '!' {
            if !blank {
                out.push(' ');
                blank = true;
            }
        } else {
            out.push(c);
            blank = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::result::{OUTCOME_SUCCESS, ObjectiveResult};

    #[test]
    fn the_name_is_the_scenes_stem_and_the_outcome() {
        assert_eq!(text_name("gra3scn1", true), "gra3dbfs");
        assert_eq!(text_name("gra3scn1", false), "gra3dbff");
        assert_eq!(text_name("GRA3SCN1", false), "gra3dbff");
        // A stem shorter than four is padded, and a `.` ends it.
        assert_eq!(text_name("ab.bwd", true), "ab__dbfs");
        assert_eq!(text_name("", false), "____dbff");
        // A random contract's scene is `ranNscn1`.
        assert_eq!(text_name("ran1scn1", true), "ran1dbfs");
    }

    /// bet4dbff and big1dbfs get their `\q` at the end of the first page,
    /// where their siblings carry it; the lever keeps them as authored, and
    /// no other text, nor one already carrying a `\q`, is touched.
    #[test]
    fn the_two_texts_without_a_table_get_one_where_their_siblings_have_it() {
        let raw = "\\lMISSION FAILED\\n\r\n\\tA letter.\\n\r\n\\n\r\n\\s\r\n\\cNews\\n".to_owned();
        let (report, news) = crate::authored::debrief(
            &with_table("bet4dbff", raw.clone(), DebriefTable::Corrected),
            NAMES,
        );
        assert_eq!(
            report,
            vec![
                Block::Title("MISSION FAILED".into()),
                Block::Paragraph("A letter.".into()),
                Block::Table,
            ]
        );
        assert_eq!(news, Some(vec![Block::Heading("News".into())]));
        assert_eq!(
            with_table("BIG1DBFS", raw.clone(), DebriefTable::Authored),
            raw
        );
        assert_eq!(
            with_table("bet4dbfs", raw.clone(), DebriefTable::Corrected),
            raw
        );
        let carried = "\\lWON\\n\\q\\n\\s".to_owned();
        assert_eq!(
            with_table("big1dbfs", carried.clone(), DebriefTable::Corrected),
            carried
        );
        // No page break: the table goes at the end.
        assert!(
            with_table("big1dbfs", "\\lWON\\n".into(), DebriefTable::Corrected)
                .ends_with("\\n\\q\\n")
        );
        assert_eq!(
            DebriefTable::from_lever(Some("authored")),
            DebriefTable::Authored
        );
        assert_eq!(
            DebriefTable::from_lever(Some("on")),
            DebriefTable::Corrected
        );
        assert_eq!(DebriefTable::from_lever(None), DebriefTable::Corrected);
    }

    const NAMES: crate::authored::Names<'static> = crate::authored::Names {
        player: "Kell",
        company: "Long March",
    };
    use crate::authored::Block;

    #[test]
    fn a_number_is_grouped_in_threes() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(2_000_000), "2,000,000");
        assert_eq!(grouped(-1_500), "-1,500");
        assert_eq!(grouped(i32::MIN), "-2,147,483,648");
    }

    fn catalog(success: &str, failure: &str) -> Catalog {
        Catalog {
            environments: Vec::new(),
            planets: Vec::new(),
            planet_homes: Vec::new(),
            factions: Vec::new(),
            pilots: Vec::new(),
            chassis: Vec::new(),
            debrief_success: success.into(),
            debrief_failure: failure.into(),
        }
    }

    #[test]
    fn a_random_contracts_text_carries_its_award() {
        let catalog = catalog("\\lWON\\nPaid %s.\\n\\q\\n", "\\lLOST\\n\\q\\n");
        assert_eq!(
            random_text(&catalog, true, 400_000).as_deref(),
            Some("\\lWON\\nPaid 400,000.\\n\\q\\n")
        );
        assert_eq!(
            random_text(&catalog, false, 400_000).as_deref(),
            Some("\\lLOST\\n\\q\\n")
        );
        assert_eq!(random_text(&super::tests::catalog("", ""), true, 1), None);
    }

    fn objective(kind: u8, succeeded: bool, elapsed_seconds: i32, text: &str) -> ObjectiveResult {
        ObjectiveResult {
            succeeded,
            kind,
            unknown_08: -1,
            elapsed_seconds,
            mandatory: true,
            description: text.into(),
        }
    }

    const RATES: [i32; 3] = [100_000, 50_000, 25_000];

    #[test]
    fn the_table_sorts_by_time_and_pays_by_kind() {
        let result = MissionResult {
            tag: *b"MRES",
            outcome_code: OUTCOME_SUCCESS,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![
                objective(8, false, -1, "Nav  Alpha"),
                objective(1, true, 3_725, "Destroy\tthe depot"),
                objective(2, false, -1, "Spare the town"),
                objective(0, true, 60, "Arrive"),
                objective(4, true, 200, "Kill the ace"),
            ],
        };
        let handoff = CareerHandoff {
            status: 1,
            kills_first: 2,
            kills_second: 1,
        };
        let table = table(&result, handoff, RATES, Mode::MercenaryCommander);
        let rows: Vec<_> = table
            .rows
            .iter()
            .map(|r| (r.time, r.kind, r.objective.as_str(), r.status, r.reward))
            .collect();
        assert_eq!(
            rows,
            vec![
                (Some((1, 0)), "Default", "Arrive", "Successful", None),
                (
                    Some((3, 20)),
                    "Bounty",
                    "Kill the ace",
                    "Successful",
                    Some(25_000)
                ),
                // 3,725 s is an hour and 125 s: the hour is dropped.
                (
                    Some((2, 5)),
                    "Target",
                    "Destroy the depot",
                    "Successful",
                    Some(100_000)
                ),
                (None, "Return", "Nav Alpha", "Failed", Some(0)),
                (None, "Bonus", "Spare the town", "Failed", Some(0)),
            ]
        );
        assert_eq!((table.kills, table.bounty), (3, Some(75_000)));
        assert!(table.career);

        let linear = super::table(&result, handoff, RATES, Mode::Mercenary);
        assert!(!linear.career);
        assert!(linear.rows.iter().all(|r| r.reward.is_none()));
        assert_eq!((linear.kills, linear.bounty), (3, None));
    }
}
