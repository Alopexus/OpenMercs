//! Item 25a's instrument: every campaign definition in the archive with the
//! terms it declares and the terms the code settles. It prints one line a
//! definition and asserts nothing; the audited table it produced is pinned
//! in `mercs_campaign::terms` and checked by `terms_table.rs`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test terms_audit -- --ignored --nocapture
//! ```
//!
//! The figures are read out of the declared text here, in the audit, to say
//! where declared and actual differ. Nothing at run time reads a figure.

use mercs_campaign::progression::{self, ResourceSource};
use mercs_campaign::{authored, salvage};
use mercs_shell::Archive;
use std::collections::{BTreeSet, VecDeque};

fn reach(source: &Archive, starts: &[String]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<String> = starts.iter().map(|s| s.to_ascii_lowercase()).collect();
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        for next in definition
            .success_successors
            .iter()
            .chain(&definition.failure_successors)
        {
            queue.push_back(next.to_ascii_lowercase());
        }
        if let Some(header) = &definition.header {
            let back = header.presentation_names[5].trim();
            if !back.is_empty() {
                queue.push_back(back.to_ascii_lowercase());
            }
        }
    }
    seen
}

/// The leading figure of a declared value, for the audit's comparison only:
/// `5,000,000 C-Bills plus ...` is 5,000,000; a value with no leading digit
/// (`Bounty`, `None.`) is no figure.
fn leading_figure(value: &str) -> Option<i64> {
    let digits: String = value
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_definition_with_its_declared_and_settled_terms() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let source = Archive::open(std::fs::read(path).unwrap()).unwrap();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let camp = reach(&source, &["camp".into()]);
    let novice = reach(&source, &["novice".into()]);
    let free: Vec<String> = progression::NAMED_SCENARIOS_TABLE
        .iter()
        .map(|scene| format!("{}cam{}", &scene[..4], &scene[7..]))
        .chain(["ran1cam1".to_owned()])
        .collect();
    let free_play = reach(&source, &free);
    // A board offers a successor list (or free play's named list): every
    // name that stands in one.
    let mut on_a_board: BTreeSet<String> = free.iter().map(|s| s.to_ascii_lowercase()).collect();
    for symbol in &group.symbols {
        if let Some(definition) = source.definition(&symbol.name) {
            for next in definition
                .success_successors
                .iter()
                .chain(&definition.failure_successors)
            {
                on_a_board.insert(next.to_ascii_lowercase());
            }
        }
    }
    let (mut rows, mut declaring, mut differ) = (0, 0, Vec::new());
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        rows += 1;
        let body = authored::decode(&definition.body);
        let terms = mercs_campaign::terms::declared(&body);
        // The briefing the shell shows (item 28): the scene's, else
        // presentation name 0.
        let briefing = header
            .scenario
            .get(..4)
            .map(|prefix| format!("{prefix}brf1").to_ascii_lowercase())
            .filter(|name| source.briefing_orders(name).is_some())
            .unwrap_or_else(|| header.presentation_names[0].trim().to_ascii_lowercase());
        let mission_pay = source
            .briefing_orders(&briefing)
            .and_then(|orders| mercs_campaign::terms::mission_pay(&orders));
        // The gate reads the scene the definition launches.
        let gate = salvage::allowed(&header.scenario);
        let reached = format!(
            "{}{}{}{}",
            if camp.contains(&name) { "C" } else { "-" },
            if novice.contains(&name) { "N" } else { "-" },
            if free_play.contains(&name) { "F" } else { "-" },
            if on_a_board.contains(&name) { "B" } else { "-" },
        );
        let mut notes = Vec::new();
        if let Some(max) = &terms.maximum_pay {
            match leading_figure(max) {
                Some(figure) if figure != i64::from(header.award_a) => {
                    notes.push(format!("max {figure} != award_a {}", header.award_a));
                }
                None => notes.push("max names no figure".into()),
                _ => {}
            }
        }
        if let Some(min) = &terms.minimum_pay
            && let Some(figure) = leading_figure(min)
            && figure != i64::from(header.award_b)
        {
            notes.push(format!("min {figure} != award_b {}", header.award_b));
        }
        if let Some(pay) = &mission_pay {
            match leading_figure(pay) {
                Some(figure) if figure != i64::from(header.award_a) => {
                    notes.push(format!("mission {figure} != award_a {}", header.award_a));
                }
                None if header.award_a != 0 => {
                    notes.push(format!(
                        "mission names no figure, award_a {}",
                        header.award_a
                    ));
                }
                _ => {}
            }
        }
        if let Some(rights) = &terms.salvage_rights {
            let none = rights.to_ascii_lowercase().starts_with("none");
            if none == gate {
                notes.push(format!("salvage {rights:?} but gate {gate}"));
            }
        } else if terms.maximum_pay.is_some() && gate {
            notes.push("no salvage line but gate allows".into());
        }
        if !terms.is_empty() || mission_pay.is_some() {
            declaring += 1;
        }
        if !notes.is_empty() && !progression::is_random(&name) {
            differ.push(name.clone());
        }
        println!(
            "{name:<9} {reached} sel {} scene {:<9} brf {:<9} award_a {:>9} award_b {:>8} gate {} max {:?} min {:?} salvage {:?} mission {:?} {}",
            header.campaign_type_selector,
            header.scenario,
            briefing,
            header.award_a,
            header.award_b,
            u8::from(gate),
            terms.maximum_pay,
            terms.minimum_pay,
            terms.salvage_rights,
            mission_pay,
            if notes.is_empty() {
                String::new()
            } else {
                format!("DIFFER: {}", notes.join("; "))
            },
        );
    }
    println!(
        "{rows} definitions; {declaring} declare a term; {} differ: {}",
        differ.len(),
        differ.join(" ")
    );
}
