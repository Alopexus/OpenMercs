//! Validates the AI rule bridge against the nine `AIT` tables in the archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_ai:: -- --ignored --nocapture
//! ```
//!
//! `ai-transition-rules.md` publishes a per-resource table of declared states,
//! declared rules and retained bytes, reached through a different reader. Nine
//! resources is small enough that every row is asserted rather than a total —
//! a total would pass on a reader that mixed two tables up.

use mercs_assets::ai;
use mercs_formats::{ai_rules, prj_directory};
use mercs_sim::ai_rules::{Condition, Gate, TransitionRule, selector};
use std::collections::BTreeSet;

/// Resource id, symbol, declared states, declared rules, retained bytes.
const PUBLISHED: &[(u16, &str, usize, usize, usize)] = &[
    (1, "DEFLT", 9, 14, 0),
    (2, "FDEFEND", 1, 1, 96),
    (3, "FDESTROY", 1, 1, 96),
    (4, "FLEAVE", 1, 1, 0),
    (5, "FRECON", 4, 5, 36),
    (6, "LDEFEND", 1, 1, 84),
    (7, "LDESTROY", 1, 1, 56),
    (8, "LLEAVE", 1, 1, 0),
    (9, "LRECON", 4, 7, 0),
];

/// The high selectors the 32 declared rules author. The executable supports
/// more — player, self, player-force — and no shipped rule uses them, which is
/// worth asserting because a reader that invented one would go unnoticed.
const AUTHORED_HIGH_SELECTORS: &[u16] = &[0x2100, 0x2101, 0x2201, 0x4201];

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_nine_ait_tables_convert_to_the_published_shape() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "AIT").expect("AIT group should parse");

    let mut total_rules = 0usize;
    let mut selectors: BTreeSet<u16> = BTreeSet::new();
    let mut conditions: BTreeSet<u16> = BTreeSet::new();
    let mut gates: BTreeSet<u8> = BTreeSet::new();
    let mut all_rules: Vec<TransitionRule> = Vec::new();
    // `DEFLT` is kept aside: it is the profile every actor carries from spawn, and
    // the rules a fight actually runs on are in it. See the assertions below.
    let mut deflt: Vec<ai::StateRules> = Vec::new();

    for (id, symbol, states_expected, rules_expected, retained_expected) in PUBLISHED {
        let entry = group
            .resources
            .iter()
            .find(|e| e.id == *id)
            .unwrap_or_else(|| panic!("AIT resource {id} ({symbol}) should exist"));
        // The directory symbol establishes the name, so the join is checked
        // rather than assumed — a shifted id would otherwise read a real table
        // under the wrong name and still match its shape by luck.
        let name = group
            .symbols
            .iter()
            .find(|s| s.resource_id == *id)
            .map(|s| s.name.to_ascii_uppercase())
            .unwrap_or_default();
        assert_eq!(&name, symbol, "AIT resource {id} is named {name}");

        let content = prj_directory::resource_content(&bytes, entry).expect("resource readable");
        let table = ai_rules::parse(content).expect("AIT table should parse");
        let (states, report) = ai::rules_from_ait(&table);
        if *symbol == "DEFLT" {
            deflt = states.clone();
        }

        let declared_rules: usize = states.iter().map(|s| s.rules.len()).sum();
        println!(
            "{symbol:<9} states {:>2}  rules {:>2}  retained {:>3}",
            states.len(),
            declared_rules,
            table.trailing_bytes
        );

        assert_eq!(states.len(), *states_expected, "{symbol} declared states");
        assert_eq!(declared_rules, *rules_expected, "{symbol} declared rules");
        assert_eq!(
            table.trailing_bytes, *retained_expected,
            "{symbol} retained bytes"
        );
        assert!(
            report.is_clean(),
            "{symbol} carried an opcode outside the recovered set: {report:?}"
        );

        total_rules += declared_rules;
        for state in &states {
            for rule in &state.rules {
                // **Both** selector positions. The specification says
                // "the authored high selectors", not "selector A", and one of
                // the four appears only as a destination — comparing on the
                // narrower basis looks like a missing value and is a different
                // question.
                selectors.insert(rule.selector_a);
                selectors.insert(rule.destination_selector);
                conditions.insert(match rule.condition {
                    Condition::Unimplemented => 0,
                    Condition::NearestInside => 1,
                    Condition::FarthestOutside => 2,
                    Condition::Arrival => 3,
                    Condition::Passthrough => 4,
                    Condition::AlwaysFalse => 5,
                    Condition::TargetLost => 6,
                    Condition::ReactiveNearest => 7,
                    Condition::Unknown(value) => value,
                });
                gates.insert(match rule.gate {
                    Gate::Accept => 0,
                    Gate::ClearStack => 1,
                    Gate::Save => 2,
                    Gate::Resume => 3,
                    Gate::ForwardEvent => 4,
                    Gate::Unknown(value) => value,
                });
                all_rules.push(*rule);
            }
        }
    }

    println!("declared rules total : {total_rules}");
    println!("condition opcodes    : {conditions:?}");
    println!("gate opcodes         : {gates:?}");
    println!("selector values      : {selectors:?}");

    // The nine rows sum to 32, which the specification states separately when
    // it describes the authored selector set.
    assert_eq!(total_rules, 32, "the nine tables declare 32 rules");

    // Every authored high selector is one of the four, and each of the four is
    // used. The executable supports player, self and player-force selectors
    // that no shipped rule authors, so a reader inventing one would otherwise
    // go unnoticed.
    let high: BTreeSet<u16> = selectors
        .iter()
        .copied()
        .filter(|value| value & 0x6000 != 0)
        .collect();
    assert_eq!(
        high,
        AUTHORED_HIGH_SELECTORS.iter().copied().collect(),
        "authored high selectors"
    );

    // Every opcode used is inside the recovered set, which is what makes the
    // two tables in the specification complete rather than illustrative.
    assert!(
        conditions.iter().all(|opcode| *opcode <= 7),
        "condition opcodes outside the recovered 0..=7: {conditions:?}"
    );
    assert!(
        gates.iter().all(|opcode| *opcode <= 4),
        "gate opcodes outside the recovered 0..=4: {gates:?}"
    );

    // Opcode 5 is always false, and the specification cites the inert
    // `state = -1` profile records as its user. Three rules use it: two go to
    // `-1` and one names state 11, the dead state.
    //
    // The third is **not** a counter-example. The specification says opcode 5
    // is *used by* the inert records, not that every always-false rule is one,
    // and a condition that never succeeds makes its destination unreachable
    // whatever the destination says. Asserting uniformity here would be
    // asserting something the specification does not claim — and it is what
    // this test did first.
    let inert: Vec<&TransitionRule> = all_rules
        .iter()
        .filter(|rule| rule.condition == Condition::AlwaysFalse)
        .collect();
    let destinations: BTreeSet<i16> = inert.iter().map(|rule| rule.destination_state).collect();
    println!("always-false rules: {} to {destinations:?}", inert.len());
    assert_eq!(inert.len(), 3, "three rules use the always-false opcode");
    assert!(
        inert.iter().any(|rule| rule.destination_state == -1),
        "the specification cites inert `state = -1` records using opcode 5, so          at least one must exist"
    );
    assert_eq!(
        destinations,
        [-1, 11].into_iter().collect(),
        "the always-false destinations are -1 and the dead state; a new one is          a finding"
    );

    // `DEFLT`'s `target` and `attack` states are what an engagement actually runs
    // on, and `mercs-sim`'s state-machine tests transcribe them as a fixture. This
    // is what stops that transcription drifting from the archive: the six rules
    // below are the ones the fight is made of, and the arrival distance is the
    // 35,000 units an actor closes to before it stops and shoots.
    let rules_of = |state: i16| -> Vec<TransitionRule> {
        deflt
            .iter()
            .find(|entry| entry.state == state)
            .map(|entry| entry.rules.clone())
            .unwrap_or_default()
    };
    let target = rules_of(2);
    assert_eq!(target.len(), 3, "DEFLT target-state rules");
    assert_eq!(target[0].condition, Condition::Arrival);
    assert_eq!(target[0].selector_a, selector::WORKING_TARGET);
    assert_eq!(
        target[0].operand_b, 350,
        "the arrival operand is 350, which the nearest-inside search scales to \
         35,000 world units"
    );
    assert_eq!(target[0].gate, Gate::Accept);
    assert_eq!(target[0].destination_state, 3, "arriving means attacking");
    assert_eq!(target[1].condition, Condition::TargetLost);
    assert_eq!(
        target[1].gate,
        Gate::Resume,
        "losing the target resumes whatever the actor was doing"
    );

    let attack = rules_of(3);
    assert_eq!(attack.len(), 3, "DEFLT attack-state rules");
    assert_eq!(attack[0].condition, Condition::TargetLost);
    assert_eq!(attack[0].gate, Gate::Resume);
    assert_eq!(attack[2].condition, Condition::FarthestOutside);
    assert_eq!(attack[2].operand_b, 350);
    assert_eq!(
        attack[2].destination_state, 2,
        "a target that gets away past the same 35,000 units is pursued again"
    );

    // The condition-result selector is what lets a rule acquire a handle and
    // then enter a state aimed at it, so shipped data should use it.
    let acquiring = all_rules
        .iter()
        .filter(|rule| rule.destination_selector == selector::CONDITION_RESULT)
        .count();
    println!("rules aiming at their own result: {acquiring}");
    assert!(
        acquiring > 0,
        "no rule uses the condition-result selector, so the substitution rule \
         has no shipped example and should not be assumed"
    );
}
