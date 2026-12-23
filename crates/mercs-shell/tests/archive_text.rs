//! Item 18 against the archive: personnel text is read as Windows-1252, the
//! Fulton biography reads as its author wrote it, and a career saved by the
//! build that lost those marks is mended whole.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-shell --test archive_text -- --ignored --nocapture
//! ```

use mercs_campaign::authored;
use mercs_campaign::progression::ResourceSource;
use mercs_shell::Archive;

fn archive() -> Archive {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    Archive::open(std::fs::read(path).expect("the archive should be readable"))
        .expect("the archive should index")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn christian_fultons_biography_keeps_its_apostrophe() {
    let source = archive();
    let fulton = source.person("PILOT32").expect("PILOT32 is on file");
    assert_eq!(fulton.name, "Christian Fulton");
    assert!(
        fulton
            .biography
            .contains("Christian’s combat experience is limited to"),
        "{}",
        fulton.biography
    );
    // No personnel field in the archive loses a character, and the only
    // marks above ASCII are the two single quotes.
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let (mut people, mut marks, mut mended) = (0, 0, 0);
    for symbol in &group.symbols {
        let Some(person) = source.person(&symbol.name) else {
            continue;
        };
        people += 1;
        for field in [
            &person.name,
            &person.text_a,
            &person.text_b,
            &person.biography,
        ] {
            assert!(!field.contains('\u{FFFD}'), "{}: {field}", symbol.name);
            for c in field.chars().filter(|c| !c.is_ascii()) {
                assert!(matches!(c, '‘' | '’'), "{}: {c:?}", symbol.name);
                marks += 1;
            }
        }
        // What the earlier build saved for this field is mended to exactly
        // what the archive reads now, and a clean field needs nothing.
        let lossy: String = person
            .biography
            .chars()
            .map(|c| if c.is_ascii() { c } else { '\u{FFFD}' })
            .collect();
        match authored::mend_lossy(&lossy, &person.biography) {
            Some(text) => {
                assert_eq!(text, person.biography);
                mended += 1;
            }
            None => assert_eq!(lossy, person.biography),
        }
    }
    println!("{people} personnel records, {marks} quotation marks, {mended} biographies mended");
    assert_eq!(people, 43);
    assert_eq!((marks, mended), (23, 17));
}

/// Every piece of archive prose a screen shows, as `(resource, field, text)`:
/// definitions' news and offers, briefings and debriefs, biographies and
/// objective descriptions.
fn corpus(source: &Archive) -> Vec<(String, mercs_formats::proofread::Field, String)> {
    use mercs_formats::proofread::Field;
    let group = mercs_formats::prj_directory::parse_group(source.bytes(), "BWD").unwrap();
    let mut texts = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if let Some(definition) = source.definition(&name)
            && definition.header.is_some()
        {
            texts.push((
                name.clone(),
                Field::News,
                authored::decode(&definition.news),
            ));
            texts.push((
                name.clone(),
                Field::Body,
                authored::decode(&definition.body),
            ));
        }
        if let Some(orders) = source.briefing_orders(&name) {
            texts.push((name.clone(), Field::Orders, orders));
        }
        if let Some(person) = source.person(&name) {
            texts.push((name.clone(), Field::Biography, person.biography));
        }
        if let Some(entry) = group.resources.iter().find(|e| e.id == symbol.resource_id)
            && let Ok(content) =
                mercs_formats::prj_directory::resource_content(source.bytes(), entry)
            && let Ok(file) = mercs_formats::bwd::parse(content)
        {
            for chunk in file.chunks.iter().filter(|c| c.tag == "MTBL") {
                if let Ok(bytes) = mercs_formats::bwd::chunk_bytes(content, chunk)
                    && let Ok(table) = mercs_formats::mtbl::parse(bytes)
                {
                    for record in table.records {
                        texts.push((name.clone(), Field::Objective, record.description));
                    }
                }
            }
        }
    }
    texts
}

/// How often `find` stands in `text` as a whole word, by the correction
/// layer's own rule: no letter, digit or backslash before it, no letter or
/// digit after.
fn whole_words(text: &str, find: &str) -> usize {
    text.match_indices(find)
        .filter(|(at, _)| {
            let before = text[..*at].chars().next_back();
            let after = text[at + find.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '\\')
                && !after.is_some_and(|c| c.is_ascii_alphanumeric())
        })
        .count()
}

/// The reviewed corrections against the archive: every row is met by the
/// text it expects, a second pass changes nothing, what must stay as written
/// stays, and no contract's dates or layout marks move.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_reviewed_corrections_meet_the_archive_and_apply_once() {
    use mercs_formats::proofread::{self, CORRECTIONS, Field};
    use std::collections::BTreeSet;
    let source = archive();
    let texts = corpus(&source);
    let mut met = BTreeSet::new();
    let mut changed = BTreeSet::new();
    let escapes = |text: &str| text.matches('\\').count();
    for (name, field, text) in &texts {
        let once = proofread::correct(name, *field, text).into_owned();
        // Idempotent on the whole corpus.
        assert_eq!(
            proofread::correct(name, *field, &once),
            once,
            "{name} {field:?}"
        );
        for (index, row) in CORRECTIONS.iter().enumerate() {
            if row.field == *field
                && (row.resource == "*" || row.resource == name)
                && whole_words(text, row.find) > 0
                && whole_words(&once, row.find) == 0
            {
                met.insert(index);
            }
        }
        if once == *text {
            continue;
        }
        changed.insert(format!("{} {field:?}", name.to_ascii_uppercase()));
        // The developers' notes and the two corrupted transmissions are
        // never touched.
        assert!(!name.ends_with("bio"), "{name}");
        assert!(name != "iva3brf1" && name != "iva5brf1", "{name}");
        // A contract's dates are what they were.
        assert_eq!(
            mercs_campaign::calendar::window(&once),
            mercs_campaign::calendar::window(text),
            "{name}"
        );
        // Layout marks: untouched, but for the one tab and the one player's
        // name that get their backslashes back.
        let restored = usize::from(name == "big1brf1")
            + usize::from(name == "ranqcam1" && *field == Field::News);
        assert_eq!(escapes(&once), escapes(text) + restored, "{name} {field:?}");
        // No character is lost or invented beyond the words corrected.
        assert!(once.len().abs_diff(text.len()) <= 24, "{name} {field:?}");
    }
    let unmet: Vec<_> = CORRECTIONS
        .iter()
        .enumerate()
        .filter(|(index, _)| !met.contains(index))
        .map(|(_, row)| row)
        .collect();
    assert!(
        unmet.is_empty(),
        "rows the archive does not meet: {unmet:?}"
    );
    println!("{} texts, {} changed:", texts.len(), changed.len());
    for id in &changed {
        println!("  {id}");
    }
    assert_eq!(changed.len(), 103);
    // The two the owner named, as the board and the hiring hall show them.
    let shown = |name: &str, field| {
        let (_, _, text) = texts
            .iter()
            .find(|(n, f, _)| n == name && *f == field)
            .unwrap();
        proofread::correct(name, field, text).into_owned()
    };
    assert!(shown("bet4cam1", Field::Body).contains("Counter-Insurgency Contract"));
    assert!(!shown("bet4cam1", Field::Body).contains("Countract"));
    assert!(shown("out1cam1", Field::Body).contains("The ideal candidate has"));
    // GRA1's mission pay, a digit short in the archive, as GRA2's reads.
    let gra1 = shown("gra1brf1", Field::Orders);
    assert!(
        gra1.contains("Mission Pay:\\t\\t500,000 plus bounty and bonus."),
        "{gra1}"
    );
    assert!(!gra1.contains("500,00 "));
    assert_eq!(
        mercs_campaign::terms::mission_pay(&gra1).as_deref(),
        Some("500,000 plus bounty and bonus.")
    );
    assert!(texts.iter().all(|(n, f, t)| {
        let shown = proofread::correct(n, *f, t);
        n.ends_with("bio") || (!shown.contains("Countract") && !shown.contains("canidate"))
    }));
}

/// **A layout mark written with the wrong slash** (`/p` for `\p`, and so
/// for `\n`, `\c`, `\t`, `\l`, `\s`, `\m`, `\q`): the archive holds one,
/// `RANQCAM1`'s news, and no screen shows it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn no_screen_shows_a_mark_with_the_wrong_slash() {
    use mercs_formats::proofread::{self, Field};
    let texts = corpus(&archive());
    let slipped = |text: &str| {
        text.match_indices('/')
            .filter(|(at, _)| {
                let mut after = text[at + 1..].chars();
                let mark = after.next().is_some_and(|c| "pnctlsmq".contains(c));
                let before = text[..*at].chars().next_back();
                mark && !after.next().is_some_and(char::is_alphanumeric)
                    && !before.is_some_and(|c| c.is_alphanumeric() || "/:.".contains(c))
            })
            .count()
    };
    let written: Vec<_> = texts
        .iter()
        .filter(|(_, _, t)| slipped(t) > 0)
        .map(|(n, f, _)| (n.as_str(), *f))
        .collect();
    assert_eq!(written, [("ranqcam1", Field::News)]);
    for (name, field, text) in &texts {
        let shown = proofread::correct(name, *field, text);
        assert_eq!(slipped(&shown), 0, "{name} {field:?}: {shown}");
    }
}
