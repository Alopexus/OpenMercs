//! Building runtime AI rules from an archive `AIT` table.
//!
//! The same boundary the other bridges keep: archive decoding happens here and
//! `mercs-sim` receives plain data. The transition kernel never learns what an
//! `AIT` resource is.

use mercs_formats::{ai_rules as stored, prj_directory};
use mercs_sim::ai::AiRuleProfile;
use mercs_sim::ai_rules::{Condition, Gate, TransitionRule};

/// One state's rules. Re-exported from the kernel, which owns the type now that
/// an actor carries three layers of them.
pub use mercs_sim::ai_rules::{StateRules, rules_for_state};

/// What converting a table dropped or could not name.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuleReport {
    /// Rules whose condition opcode is outside the recovered set. They are
    /// carried through as `Unknown`, which never succeeds, so an unrecognised
    /// rule is inert rather than arbitrary.
    pub unknown_conditions: Vec<u16>,
    /// Rules whose gate opcode is outside the recovered set. Also carried and
    /// also inert — an unknown gate sending an actor somewhere is worse than an
    /// actor that does not move.
    pub unknown_gates: Vec<u8>,
    /// Rules whose trailing byte is nonzero. Observed as zero in every declared
    /// Titanium rule, so a nonzero one is a finding rather than noise.
    pub nonzero_padding: usize,
}

impl RuleReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unknown_conditions.is_empty()
            && self.unknown_gates.is_empty()
            && self.nonzero_padding == 0
    }
}

/// Convert a parsed `AIT` table.
///
/// Unrecognised opcodes are **carried rather than dropped**. Dropping a rule
/// would renumber the ones after it and silently promote a lower-priority rule;
/// carrying it as `Unknown` leaves it inert and keeps the order the table
/// authored.
#[must_use]
pub fn rules_from_ait(table: &stored::AiRuleTable) -> (Vec<StateRules>, RuleReport) {
    let mut report = RuleReport::default();
    let states = table
        .states
        .iter()
        .map(|state| StateRules {
            state: state.state,
            rules: state
                .rules
                .iter()
                .map(|rule| {
                    let condition = Condition::from_legacy(rule.condition_opcode);
                    if matches!(condition, Condition::Unknown(_)) {
                        report.unknown_conditions.push(rule.condition_opcode);
                    }
                    let gate = Gate::from_legacy(rule.gate_opcode);
                    if matches!(gate, Gate::Unknown(_)) {
                        report.unknown_gates.push(rule.gate_opcode);
                    }
                    if rule.unknown_0b != 0 {
                        report.nonzero_padding += 1;
                    }
                    TransitionRule {
                        condition,
                        selector_a: rule.selector_a,
                        operand_b: rule.selector_b,
                        gate,
                        destination_state: rule.destination_state,
                        destination_selector: rule.destination_selector,
                    }
                })
                .collect(),
        })
        .collect();
    (states, report)
}

/// Every `AIT` profile the archive holds, ready to install into a rule slot.
///
/// The nine resources are loaded **once at startup** in the original — resource
/// ids 1 through 9, with id 0 reserved as the null profile the `-1` selection
/// installs — so they belong to the session rather than to a mission. This is
/// that array, indexed by [`AiRuleProfile`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuleProfiles {
    profiles: Vec<Vec<StateRules>>,
    /// What every conversion dropped or could not name, combined.
    pub report: RuleReport,
}

/// The `AIT` resource ids the startup loader reads, which are `1..=9`.
pub const PROFILE_RESOURCE_IDS: std::ops::RangeInclusive<u16> = 1..=9;

impl RuleProfiles {
    /// Read all nine profiles from an archive.
    ///
    /// A resource that is absent or unparseable becomes an empty table rather than
    /// an error, because an actor whose profile did not load falls through to the
    /// layers below it exactly as one whose profile does not mention its state
    /// does. The report says what happened.
    #[must_use]
    pub fn from_archive(archive: &[u8]) -> Self {
        let Ok(group) = prj_directory::parse_group(archive, "AIT") else {
            return Self::default();
        };
        let mut profiles = vec![Vec::new()];
        let mut report = RuleReport::default();
        for id in PROFILE_RESOURCE_IDS {
            let table = group
                .resources
                .iter()
                .find(|entry| entry.id == id)
                .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
                .and_then(|content| stored::parse(content).ok());
            let states = match table {
                Some(table) => {
                    let (states, one) = rules_from_ait(&table);
                    report.unknown_conditions.extend(one.unknown_conditions);
                    report.unknown_gates.extend(one.unknown_gates);
                    report.nonzero_padding += one.nonzero_padding;
                    states
                }
                None => Vec::new(),
            };
            profiles.push(states);
        }
        Self { profiles, report }
    }

    /// One profile's table, or an empty slice.
    #[must_use]
    pub fn get(&self, profile: AiRuleProfile) -> &[StateRules] {
        self.profiles
            .get(profile as usize)
            .map_or(&[], Vec::as_slice)
    }

    /// One profile's table, cloned for installing into an actor's slot.
    #[must_use]
    pub fn table(&self, profile: AiRuleProfile) -> Vec<StateRules> {
        self.get(profile).to_vec()
    }

    /// Whether any profile loaded at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.profiles.iter().all(Vec::is_empty)
    }

    /// The tables as a runtime consumes them, indexed by profile with index zero
    /// the null profile.
    #[must_use]
    pub fn into_tables(self) -> Vec<Vec<StateRules>> {
        self.profiles
    }

    /// Declared rules across every profile, which the archive corpus pins at 32.
    #[must_use]
    pub fn declared_rules(&self) -> usize {
        self.profiles
            .iter()
            .flat_map(|states| states.iter())
            .map(|state| state.rules.len())
            .sum()
    }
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

    fn stored_rule(condition: u16, gate: u8) -> stored::AiTransitionRule {
        stored::AiTransitionRule {
            condition_opcode: condition,
            selector_a: 0x4201,
            selector_b: -4,
            gate_opcode: gate,
            destination_state: 3,
            destination_selector: 0x0025,
            unknown_0b: 0,
        }
    }

    fn table(states: Vec<stored::AiRuleState>) -> stored::AiRuleTable {
        stored::AiRuleTable {
            state_count: states.len() as u16,
            states,
            trailing_bytes: 0,
        }
    }

    fn a_table_converts_state_by_state() {
        let (states, report) = rules_from_ait(&table(vec![
            stored::AiRuleState {
                state: 7,
                rules: vec![stored_rule(1, 0)],
            },
            stored::AiRuleState {
                state: 3,
                rules: vec![stored_rule(6, 2), stored_rule(4, 3)],
            },
        ]));
        assert!(report.is_clean());
        assert_eq!(states.len(), 2);
        assert_eq!(states[0].state, 7);
        assert_eq!(states[0].rules[0].condition, Condition::NearestInside);
        assert_eq!(states[1].rules[0].gate, Gate::Save);
        assert_eq!(states[1].rules[1].condition, Condition::Passthrough);
        assert_eq!(states[1].rules[1].gate, Gate::Resume);
    }

    /// An unrecognised opcode is carried rather than dropped. Dropping it would
    /// renumber the rules after it and silently promote a lower-priority one.
    fn an_unrecognised_opcode_is_carried_as_inert_rather_than_dropped() {
        let (states, report) = rules_from_ait(&table(vec![stored::AiRuleState {
            state: 0,
            rules: vec![stored_rule(9, 0), stored_rule(1, 8), stored_rule(1, 0)],
        }]));
        assert_eq!(states[0].rules.len(), 3, "the order must be preserved");
        assert_eq!(states[0].rules[0].condition, Condition::Unknown(9));
        assert_eq!(states[0].rules[1].gate, Gate::Unknown(8));
        assert_eq!(report.unknown_conditions, vec![9]);
        assert_eq!(report.unknown_gates, vec![8]);
        assert!(!report.is_clean());
    }

    /// The trailing byte is zero in every declared Titanium rule, so a nonzero
    /// one is a finding rather than noise.
    fn a_nonzero_trailing_byte_is_reported() {
        let (_, report) = rules_from_ait(&table(vec![stored::AiRuleState {
            state: 0,
            rules: vec![stored::AiTransitionRule {
                unknown_0b: 1,
                ..stored_rule(1, 0)
            }],
        }]));
        assert_eq!(report.nonzero_padding, 1);
    }

    /// A state a table does not mention contributes nothing, so the actor falls
    /// through to the layers below it. That is what the merge is for.
    fn a_state_the_table_does_not_mention_contributes_nothing() {
        let (states, _) = rules_from_ait(&table(vec![stored::AiRuleState {
            state: 7,
            rules: vec![stored_rule(1, 0)],
        }]));
        assert_eq!(rules_for_state(&states, 7).len(), 1);
        assert!(rules_for_state(&states, 2).is_empty());
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the facts of `rules_from_ait` over a stored table). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn an_ait_table_converts_as_these_rows_say() {
        run_rows(&[
            (
                "a_table_converts_state_by_state",
                a_table_converts_state_by_state,
            ),
            (
                "an_unrecognised_opcode_is_carried_as_inert_rather_than_dropped",
                an_unrecognised_opcode_is_carried_as_inert_rather_than_dropped,
            ),
            (
                "a_nonzero_trailing_byte_is_reported",
                a_nonzero_trailing_byte_is_reported,
            ),
            (
                "a_state_the_table_does_not_mention_contributes_nothing",
                a_state_the_table_does_not_mention_contributes_nothing,
            ),
        ]);
    }
}
