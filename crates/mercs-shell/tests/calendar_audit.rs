//! Item 17a's instrument: every campaign definition in the archive with what
//! the calendar may rely on. It prints one line a definition and asserts
//! nothing; the audited table it produced is pinned in
//! `mercs_campaign::calendar` and checked by `calendar_table.rs`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test calendar_audit -- --ignored --nocapture
//! ```

use mercs_campaign::authored;
use mercs_campaign::progression::{self, ResourceSource};
use mercs_shell::Archive;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_definition_with_its_dates_and_edges() {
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
    let mut by_id: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for symbol in &group.symbols {
        by_id
            .entry(symbol.resource_id)
            .or_default()
            .push(symbol.name.to_ascii_lowercase());
    }
    let mut rows = 0;
    let mut dated = 0;
    let mut dated_ids = BTreeSet::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(definition) = source.definition(&name) else {
            continue;
        };
        let Some(header) = &definition.header else {
            continue;
        };
        rows += 1;
        let aliases = &by_id[&symbol.resource_id];
        let body = authored::decode(&definition.body);
        let news = authored::decode(&definition.news);
        let dates: Vec<String> = body
            .split("\\n")
            .filter(|line| line.to_ascii_lowercase().contains("date"))
            .map(|line| line.replace("\\t", " ").replace(['\r', '\n'], " "))
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        if dates.len() >= 2 {
            dated += 1;
            dated_ids.insert(symbol.resource_id);
        }
        let reached = format!(
            "{}{}{}",
            if camp.contains(&name) { "C" } else { "-" },
            if novice.contains(&name) { "N" } else { "-" },
            if free_play.contains(&name) { "F" } else { "-" },
        );
        println!(
            "{name:<9} id {:>5} alias {:<22} {reached} sel {} year {:>5} scene {:<9} back {:<9} ran {} ok {:?} fail {:?} dates {:?} news {}",
            symbol.resource_id,
            format!("{aliases:?}"),
            header.campaign_type_selector,
            header.campaign_year,
            header.scenario,
            header.presentation_names[5],
            u8::from(progression::is_random(&name)),
            definition.success_successors,
            definition.failure_successors,
            dates,
            news.len(),
        );
    }
    println!(
        "{rows} symbols carry a definition; {dated} of them a dated body, over {} resources",
        dated_ids.len()
    );
}

/// The player-facing archive text by resource and field, one line each with
/// control characters escaped, for items 17a and 18b's review. Written to
/// `MERCS_AUDIT_OUT/corpus.tsv`; the bytes are decoded as Windows-1252.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ and MERCS_AUDIT_OUT"]
fn the_text_corpus() {
    use std::fmt::Write as _;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let out = std::env::var("MERCS_AUDIT_OUT").expect("MERCS_AUDIT_OUT");
    let source = Archive::open(std::fs::read(path).unwrap()).unwrap();
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let escape = |text: &str| {
        text.replace('\r', "")
            .replace('\n', "\u{21b5}")
            .replace('\t', "\u{2192}")
    };
    let mut corpus = String::new();
    let mut seen = BTreeSet::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(definition) = source.definition(&name)
            && definition.header.is_some()
        {
            for (field, bytes) in [("news", &definition.news), ("body", &definition.body)] {
                if !bytes.is_empty() {
                    writeln!(
                        corpus,
                        "{name}\t{field}\t{}",
                        escape(&authored::decode(bytes))
                    )
                    .unwrap();
                }
            }
        }
        // Mission objectives: the description each `MTBL` record shows.
        if let Some(entry) = group.resources.iter().find(|e| e.id == symbol.resource_id)
            && let Ok(content) =
                mercs_formats::prj_directory::resource_content(source.bytes(), entry)
            && let Ok(file) = mercs_formats::bwd::parse(content)
        {
            for chunk in file.chunks.iter().filter(|c| c.tag == "MTBL") {
                let Ok(chunk_bytes) = mercs_formats::bwd::chunk_bytes(content, chunk) else {
                    continue;
                };
                let Ok(table) = mercs_formats::mtbl::parse(chunk_bytes) else {
                    continue;
                };
                for (index, record) in table.records.iter().enumerate() {
                    if !record.description.trim().is_empty() {
                        writeln!(
                            corpus,
                            "{name}\tobjective.{}.{index}\t{}",
                            table.group_index,
                            escape(&record.description)
                        )
                        .unwrap();
                    }
                }
            }
        }
        if let Some(orders) = source.briefing_orders(&name) {
            writeln!(corpus, "{name}\torders\t{}", escape(&orders)).unwrap();
        }
        if let Some(person) = source.person(&name) {
            for (field, text) in [
                ("name", &person.name),
                ("text_a", &person.text_a),
                ("text_b", &person.text_b),
                ("biography", &person.biography),
            ] {
                if !text.is_empty() {
                    writeln!(corpus, "{name}\t{field}\t{}", escape(text)).unwrap();
                }
            }
        }
    }
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(std::path::Path::new(&out).join("corpus.tsv"), corpus).unwrap();
}

/// Item 18's census: every byte above ASCII that sits inside words, in
/// every resource of the `BWD` and `MEK` groups, with its resource and the
/// text around it. It says which readers meet Windows-1252 punctuation.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn high_bytes_inside_words() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(path).unwrap();
    let mut total = BTreeMap::new();
    for tag in ["BWD", "MEK"] {
        let group = mercs_formats::prj_directory::parse_group(&bytes, tag).unwrap();
        let names: BTreeMap<u16, String> = group
            .symbols
            .iter()
            .map(|s| (s.resource_id, s.name.to_ascii_lowercase()))
            .collect();
        for entry in &group.resources {
            let Ok(content) = mercs_formats::prj_directory::resource_content(&bytes, entry) else {
                continue;
            };
            let name = names.get(&entry.id).cloned().unwrap_or_default();
            let letter = |b: u8| b.is_ascii_alphabetic() || b == b' ';
            for at in 2..content.len().saturating_sub(2) {
                let b = content[at];
                if b >= 0x80
                    && content[at - 1].is_ascii_alphabetic()
                    && content[at - 2].is_ascii_alphabetic()
                    && letter(content[at + 1])
                    && letter(content[at + 2])
                {
                    let from = at.saturating_sub(24);
                    let to = (at + 16).min(content.len());
                    // The chunk the byte is in: the nearest four capitals before it.
                    let chunk = (0..at.saturating_sub(3))
                        .rev()
                        .take(8192)
                        .find(|&i| content[i..i + 4].iter().all(u8::is_ascii_uppercase))
                        .map(|i| String::from_utf8_lossy(&content[i..i + 4]).into_owned())
                        .unwrap_or_default();
                    *total.entry((tag, chunk.clone(), b)).or_insert(0usize) += 1;
                    println!(
                        "{tag} {name:<9} {chunk} {b:#04x} {:?}",
                        authored::decode(
                            &content[from..to]
                                .iter()
                                .map(|&c| if c == 0 { b'|' } else { c })
                                .collect::<Vec<_>>()
                        )
                    );
                }
            }
        }
    }
    for ((tag, chunk, byte), count) in total {
        println!("TOTAL {tag} {chunk} {byte:#04x} {count}");
    }
}
