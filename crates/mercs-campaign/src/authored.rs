//! The archive's campaign text, read as a screen should lay it out.
//!
//! Briefing orders (`ORDR`), the newsfeed (`NEWS`) and contract bodies
//! (`CTNT`) share one markup, read by the shell's text page `0x100765D9` and
//! its substitution pass `0x100073F0`:
//!
//! - `\n` ends a line; a real line break inside a line is a soft wrap.
//! - `\t` indents; a run of them separates a field's label from its value.
//! - `\c` (sometimes doubled) centres the line; `\l` sets it in the large
//!   face.
//! - `\s` ends the page. Every briefing's second page is the *MechWarrior's
//!   Campaign Journal*, which the original's briefing shows by a toggle.
//! - `\p` is the player's name and `\m` the company's, which the original
//!   also paints on the DropShip.
//!
//! Anything else after a backslash stays as written: the corrupted
//! transmissions of `iva3brf1` and `iva5brf1` are made of it.
//!
//! The bytes are Windows-1252; the apostrophes are `0x92`.
//!
//! This module decides what each line **is** — a title, a heading, a field,
//! an objective, a journal date, a paragraph — and leaves how it looks to
//! the screen. The classification is this project's reading of the authored
//! layout, not a recovered rule; the original drew every line in one face and
//! let the tabs line the fields up.

/// Windows-1252 bytes as text, stopping at the first NUL.
#[must_use]
pub fn decode(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| match b {
            0x80..=0x9F => HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

/// **Mend text an earlier build read as UTF-8.** That reader turned each
/// Windows-1252 byte above ASCII into U+FFFD, and a hired pilot's biography
/// was saved that way. Given the same field read properly from the archive,
/// this answers with it when, and only when, it is the saved text with its
/// marks restored: every other character equal, each U+FFFD standing where
/// the archive has a character above ASCII. Anything else (a different
/// edition's text, a name the player typed, a question mark that was
/// always a question mark) is not the same field and comes back `None`.
#[must_use]
pub fn mend_lossy(saved: &str, authoritative: &str) -> Option<String> {
    if !saved.contains('\u{FFFD}') {
        return None;
    }
    let mut saved_chars = saved.chars();
    for right in authoritative.chars() {
        let was = saved_chars.next()?;
        let matches = if right.is_ascii() {
            was == right
        } else {
            was == '\u{FFFD}'
        };
        if !matches {
            return None;
        }
    }
    saved_chars
        .next()
        .is_none()
        .then(|| authoritative.to_owned())
}

/// **Text as a search compares it**: lower case, with typographic quotes,
/// dashes and the ellipsis as the keys a player types, so `christian's`
/// finds `Christian’s`. For matching only; a screen shows the text as it is.
#[must_use]
pub fn search_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '‘' | '’' | '‚' | '‹' | '›' => key.push('\''),
            '“' | '”' | '„' => key.push('"'),
            '–' | '—' => key.push('-'),
            '…' => key.push_str("..."),
            '\u{A0}' => key.push(' '),
            _ => key.extend(c.to_lowercase()),
        }
    }
    key
}

/// What an objective line asks for, by its authored label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveKind {
    Target,
    Bonus,
    /// Thirteen briefings pay a bounty for a named kill.
    Bounty,
    Return,
}

/// One laid-out line of authored text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A `\l` line: the page's title.
    Title(String),
    /// A `\c` line: a sender, a dateline set centred, a section.
    Heading(String),
    /// A short capitalised line on its own: `Objectives`, `COMSTAR CONTRACT
    /// EVALUATION`.
    Section(String),
    /// `Label:<tabs>value`.
    Field {
        label: String,
        value: String,
    },
    /// A `Target`, `Bonus`, `Bounty` or `Return` field.
    Objective {
        kind: ObjectiveKind,
        text: String,
    },
    /// A journal entry's date.
    Dateline(String),
    /// A paragraph that gives orders: several words in capitals.
    Directive(String),
    Paragraph(String),
    /// A `\q` line: where the shell writes its caller's string
    /// (`0x100073F0`). Only a debrief's text carries one, and there the
    /// string is the objectives table (`0x1001BB15`; see
    /// [`crate::debrief::table`]).
    Table,
}

/// The names the markup fills in.
#[derive(Debug, Clone, Copy)]
pub struct Names<'a> {
    pub player: &'a str,
    pub company: &'a str,
}

/// Every page of `raw`, split at `\s`, each laid out.
#[must_use]
pub fn pages(raw: &str, names: Names<'_>) -> Vec<Vec<Block>> {
    raw.split("\\s")
        .map(|page| layout(page, names))
        .filter(|blocks| !blocks.is_empty())
        .collect()
}

/// A briefing's two pages: the orders and the journal. Four briefings
/// carry no `\s`; their journal starts at its own heading.
#[must_use]
pub fn briefing(raw: &str, names: Names<'_>) -> (Vec<Block>, Option<Vec<Block>>) {
    let mut pages = pages(raw, names);
    if pages.len() == 1
        && let Some(at) = pages[0].iter().position(is_journal_heading)
        && at > 0
    {
        let journal = pages[0].split_off(at);
        pages.push(journal);
    }
    let mut pages = pages.into_iter();
    let orders = pages.next().unwrap_or_default();
    let journal: Vec<Block> = pages.flatten().collect();
    (orders, (!journal.is_empty()).then_some(journal))
}

/// A debrief's two pages (`0x1001EDE1`): the report, the text before its
/// first `\s` with [`Block::Table`] where the objectives go, and the page
/// after it, the news. The original keeps two text panels and discards any
/// further page; so does this.
#[must_use]
pub fn debrief(raw: &str, names: Names<'_>) -> (Vec<Block>, Option<Vec<Block>>) {
    let mut pages = raw.split("\\s");
    let report = layout(pages.next().unwrap_or_default(), names);
    let news = pages
        .next()
        .map(|page| layout(page, names))
        .filter(|blocks| !blocks.is_empty());
    (report, news)
}

fn is_journal_heading(block: &Block) -> bool {
    matches!(block, Block::Heading(text) | Block::Title(text)
        if text.to_ascii_lowercase().contains("campaign journal"))
}

/// One page's blocks.
#[must_use]
pub fn layout(raw: &str, names: Names<'_>) -> Vec<Block> {
    let lines: Vec<String> = if raw.contains("\\n") {
        raw.replace("\r\n", " ")
            .replace(['\r', '\n'], " ")
            .split("\\n")
            .map(str::to_owned)
            .collect()
    } else {
        raw.lines().map(str::to_owned).collect()
    };
    lines
        .iter()
        .filter_map(|line| classify(line, names))
        .collect()
}

fn classify(line: &str, names: Names<'_>) -> Option<Block> {
    if line.trim().eq_ignore_ascii_case("\\q") {
        return Some(Block::Table);
    }
    let mut rest = line.trim_start();
    let mut large = false;
    let mut centred = false;
    loop {
        if let Some(r) = rest.strip_prefix("\\l") {
            large = true;
            rest = r;
        } else if let Some(r) = rest
            .strip_prefix("\\\\c")
            .or_else(|| rest.strip_prefix("\\c"))
        {
            centred = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("\\t") {
            rest = r;
        } else if let Some(r) = rest.strip_prefix(['\t', ' ']) {
            rest = r;
        } else {
            break;
        }
    }
    let text = substitute(rest, names);
    let plain = tidy(&text.replace("\\t", " ").replace('\t', " "));
    if plain.is_empty() {
        return None;
    }
    if large {
        return Some(Block::Title(plain));
    }
    if is_date(&plain) {
        return Some(Block::Dateline(plain));
    }
    if centred {
        return Some(Block::Heading(plain));
    }
    if let Some((label, value)) = field(&text) {
        return Some(match objective(&label) {
            Some(kind) => Block::Objective { kind, text: value },
            None => Block::Field { label, value },
        });
    }
    if is_section(&plain) {
        return Some(Block::Section(plain));
    }
    if capital_words(&plain) >= 3 {
        return Some(Block::Directive(plain));
    }
    Some(Block::Paragraph(plain))
}

fn substitute(text: &str, names: Names<'_>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('p' | 'P') => {
                chars.next();
                out.push_str(names.player);
            }
            Some('m' | 'M') => {
                chars.next();
                out.push_str(names.company);
            }
            Some('c' | 'l' | 'r' | 'R') => {
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// Runs of spaces to one, ends trimmed.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `Label:<tabs>value`, `Label<tabs>value`, `Label:  value` (two spaces or
/// more), or a short `Label: value` line.
fn field(text: &str) -> Option<(String, String)> {
    let split = if let Some(at) = text.find(['\t']).or_else(|| text.find("\\t")) {
        let (label, value) = text.split_at(at);
        Some((label, value))
    } else if let Some(at) = text.find(":  ") {
        Some((&text[..=at], &text[at + 1..]))
    } else if let Some(at) = text.find(": ")
        && text.chars().count() <= 64
        && !text.trim_end().ends_with(['.', '!', '?'])
    {
        Some((&text[..=at], &text[at + 1..]))
    } else {
        None
    }?;
    let label = tidy(split.0).trim_end_matches(':').trim().to_owned();
    let value = tidy(&split.1.replace("\\t", " ").replace('\t', " "));
    let words = label.split_whitespace().count();
    let plausible = !label.is_empty()
        && label.chars().count() <= 24
        && (1..=3).contains(&words)
        && label
            .trim_start_matches('\'')
            .chars()
            .next()
            .is_some_and(char::is_uppercase)
        && !label.contains(['.', '!', '?', ','])
        && !value.is_empty();
    plausible.then_some((label, value))
}

fn objective(label: &str) -> Option<ObjectiveKind> {
    match label.to_ascii_lowercase().as_str() {
        "target" | "primary" => Some(ObjectiveKind::Target),
        "bonus" | "secondary" => Some(ObjectiveKind::Bonus),
        "bounty" => Some(ObjectiveKind::Bounty),
        "return" => Some(ObjectiveKind::Return),
        _ => None,
    }
}

/// `Objectives`, `Opponents:`, or a short line in capitals.
fn is_section(text: &str) -> bool {
    if text.eq_ignore_ascii_case("objectives") {
        return true;
    }
    if let Some(label) = text.strip_suffix(':')
        && label.chars().count() <= 24
        && label.chars().next().is_some_and(char::is_uppercase)
    {
        return true;
    }
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    text.chars().count() <= 40
        && letters.len() >= 4
        && letters.iter().all(|c| c.is_uppercase())
        && !text.ends_with(['.', '!', '?'])
}

/// `August 24, 3044`, and the authored variants `Later, April 3, 3049` and
/// `Februray 7, 3049`: a line of three or four words ending in a day and a
/// thirty-first-century year.
fn is_date(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if !(3..=4).contains(&words.len()) {
        return false;
    }
    let [.., month, day, year] = words.as_slice() else {
        return false;
    };
    month.chars().all(char::is_alphabetic)
        && month.chars().next().is_some_and(|c| c.is_alphabetic())
        && day
            .strip_suffix(',')
            .is_some_and(|d| !d.is_empty() && d.len() <= 2 && d.chars().all(|c| c.is_ascii_digit()))
        && year.len() == 4
        && year.starts_with("30")
        && year.chars().all(|c| c.is_ascii_digit())
}

/// Words of four or more letters written wholly in capitals.
fn capital_words(text: &str) -> usize {
    text.split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphabetic()).collect::<String>())
        .filter(|w| w.chars().count() >= 4 && w.chars().all(char::is_uppercase))
        .count()
}

/// The blocks as plain text, one per line, for a place with no layout.
#[must_use]
pub fn plain(blocks: &[Block]) -> String {
    blocks
        .iter()
        .map(|block| match block {
            Block::Title(t)
            | Block::Heading(t)
            | Block::Section(t)
            | Block::Dateline(t)
            | Block::Directive(t)
            | Block::Paragraph(t) => t.clone(),
            Block::Field { label, value } => format!("{label}: {value}"),
            Block::Objective { kind, text } => format!("{kind:?}: {text}"),
            Block::Table => String::new(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes as the archive writes them: the apostrophe is 0x92, the quotes
    /// 0x93 and 0x94, the dashes 0x96 and 0x97, and Latin-1 letters stand.
    #[test]
    fn windows_1252_punctuation_and_accents_decode_to_their_characters() {
        assert_eq!(
            decode(b"Christian\x92s combat experience is limited to \x85"),
            "Christian’s combat experience is limited to …"
        );
        assert_eq!(
            decode(b"\x91a\x92 \x93b\x94 1\x962 c\x97d"),
            "‘a’ “b” 1–2 c—d"
        );
        assert_eq!(decode(b"Caf\xE9 M\xFCller na\xEFve"), "Café Müller naïve");
        // A real question mark, a straight apostrophe and a literal escape
        // are what they were.
        assert_eq!(decode(b"Who's there? \\p\\n"), "Who's there? \\p\\n");
        assert_eq!(decode(b"ends\0 here"), "ends");
    }

    #[test]
    fn a_lossy_save_is_mended_only_by_the_same_field() {
        let right = "Christian’s combat experience — “limited”. Why?";
        let lossy =
            String::from_utf8_lossy(b"Christian\x92s combat experience \x97 \x93limited\x94. Why?")
                .into_owned();
        assert_eq!(lossy.matches('\u{FFFD}').count(), 4);
        assert_eq!(mend_lossy(&lossy, right).as_deref(), Some(right));
        // Mended text has nothing left to mend, so a second pass is nothing.
        assert_eq!(mend_lossy(right, right), None);
        // Another text of the same shape is not this field.
        assert_eq!(
            mend_lossy(&lossy, "Christina’s combat experience — “limited”. Why?"),
            None
        );
        assert_eq!(mend_lossy(&lossy, &right[..20]), None);
        assert_eq!(mend_lossy(&lossy[..12], right), None);
        // A real question mark is never taken for a lost character, and a
        // lost character is never matched by a plain one.
        assert_eq!(mend_lossy("Why\u{FFFD}", "Why?"), None);
        assert_eq!(mend_lossy("Who? Me\u{FFFD}", "Who’ Me’"), None);
    }

    #[test]
    fn a_search_folds_typographic_marks_to_typed_ones() {
        let text = "Christian’s “Tusk” — née Fulton… CAFÉ";
        let key = search_key(text);
        assert_eq!(key, "christian's \"tusk\" - née fulton... café");
        assert!(key.contains(&search_key("Christian's")));
        assert!(key.contains(&search_key("christian’s")));
        assert!(key.contains(&search_key("\"tusk\"")));
        assert!(!key.contains(&search_key("christians")));
    }

    const NAMES: Names<'static> = Names {
        player: "Kell",
        company: "Long March",
    };

    /// A briefing as `bet1brf1` is written: sender, orders, the dossier, the
    /// objectives, `\s`, and the journal with its dates.
    #[test]
    fn a_briefing_splits_at_its_page_break_and_lays_out_its_parts() {
        let raw = concat!(
            "\\cDraconis Combine - Mercenary Briefing\\n\n",
            "\\cKobo Fukuzawa, DC Mercenary Liaison Officer\\n\n",
            "\\n\n",
            "\\tNovastar Armaments has been supplying \n rebel forces.\\n\n",
            "Codename:\\t\\tScalpel\\n\n",
            "Expected Resistance:\\tLight Tanks\\n\n",
            "Mean Temperature\\t-35 Celsius.\\n\n",
            "\\n\n",
            "DESTROY the THIRD FLOOR of the I.S. BUILDING at NAV ALPHA.\\n\n",
            "Objectives\\n\n",
            "Target:\\t\\tDESTROY THE 3RD FLOOR\\n\n",
            "Bonus:\\t\\tELIMINATE ALL ENEMY RESISTANCE\\n\n",
            "Return:\\t\\tNAV BETA\\n\n",
            "\\s\n",
            "\\cMechWarrior's Campaign Journal\\n\n",
            "\\n\n",
            "\\tAugust 24, 3044\\n\n",
            "\\tThere is more to this “little” revolution, \\p.\\n\n",
            "\\cJanuary 5, 3052\\n\n",
        );
        let (orders, journal) = briefing(raw, NAMES);
        assert_eq!(
            orders,
            vec![
                Block::Heading("Draconis Combine - Mercenary Briefing".into()),
                Block::Heading("Kobo Fukuzawa, DC Mercenary Liaison Officer".into()),
                Block::Paragraph("Novastar Armaments has been supplying rebel forces.".into()),
                Block::Field {
                    label: "Codename".into(),
                    value: "Scalpel".into()
                },
                Block::Field {
                    label: "Expected Resistance".into(),
                    value: "Light Tanks".into()
                },
                Block::Field {
                    label: "Mean Temperature".into(),
                    value: "-35 Celsius.".into()
                },
                Block::Directive(
                    "DESTROY the THIRD FLOOR of the I.S. BUILDING at NAV ALPHA.".into()
                ),
                Block::Section("Objectives".into()),
                Block::Objective {
                    kind: ObjectiveKind::Target,
                    text: "DESTROY THE 3RD FLOOR".into()
                },
                Block::Objective {
                    kind: ObjectiveKind::Bonus,
                    text: "ELIMINATE ALL ENEMY RESISTANCE".into()
                },
                Block::Objective {
                    kind: ObjectiveKind::Return,
                    text: "NAV BETA".into()
                },
            ]
        );
        assert_eq!(
            journal.unwrap(),
            vec![
                Block::Heading("MechWarrior's Campaign Journal".into()),
                Block::Dateline("August 24, 3044".into()),
                Block::Paragraph("There is more to this “little” revolution, Kell.".into()),
                Block::Dateline("January 5, 3052".into()),
            ]
        );
    }

    /// A debrief as `gra3dbff` is written: the head, the sender, the
    /// letter, `\q` where the table goes, `\s`, the news, and a trailing
    /// `\s` before an empty third page.
    #[test]
    fn a_debrief_splits_into_its_report_and_its_news() {
        let raw = concat!(
            "\\l\\cMISSION FAILED\\n\r\n",
            "\\n\r\n",
            "\\cA Liaison Officer\\n\r\n",
            "\\tYou have been terminated, \\p.\\n\r\n",
            "\\n\r\n",
            "\\q\\n\r\n",
            "\\s\r\n",
            "\\n\r\n",
            "\\c\\lA News Service - October 4, 3048\\n\r\n",
            "\\tThe battle is over.\\n\r\n",
            "\\s\r\n",
        );
        let (report, news) = debrief(raw, NAMES);
        assert_eq!(
            report,
            vec![
                Block::Title("MISSION FAILED".into()),
                Block::Heading("A Liaison Officer".into()),
                Block::Paragraph("You have been terminated, Kell.".into()),
                Block::Table,
            ]
        );
        assert_eq!(
            news.unwrap(),
            vec![
                Block::Title("A News Service - October 4, 3048".into()),
                Block::Paragraph("The battle is over.".into()),
            ]
        );
        // `\q` and `\s` on one line, broken by a real line break only, as
        // 55 of the archive's 136 debriefs have it; and a text with no news,
        // as the random contracts' are.
        let (report, news) = debrief("\\lWON\\n\\q\r\n\\s\r\n\\cJAMMED\\n", NAMES);
        assert_eq!(report, vec![Block::Title("WON".into()), Block::Table]);
        assert_eq!(news.unwrap(), vec![Block::Heading("JAMMED".into())]);
        let (report, news) = debrief("\\lWON\\n\\n\\tPaid.\\n\\n\\q\\n", NAMES);
        assert_eq!(report.last(), Some(&Block::Table));
        assert_eq!(news, None);
    }

    #[test]
    fn a_briefing_without_a_page_break_splits_at_the_journal_heading() {
        let raw = "\\cSender\\nOrders.\\n\\cMechWarrior's Campaign Journal\\n\\tEntry.\\n";
        let (orders, journal) = briefing(raw, NAMES);
        assert_eq!(orders.len(), 2);
        assert_eq!(journal.unwrap().len(), 2);
        let (orders, journal) = briefing("Only orders.\\n", NAMES);
        assert_eq!(orders, vec![Block::Paragraph("Only orders.".into())]);
        assert_eq!(journal, None);
    }

    /// The contract and news markup: `\l` titles, indented fields, the
    /// company on the DropShip, a capitalised section, and the corrupted
    /// transmission's escapes kept as written.
    #[test]
    fn titles_indented_fields_names_and_glitches() {
        let raw = concat!(
            "\\l\\cDRACONIS COMBINE COUNTER-INSURGENCY CAMPAIGN\\n\n",
            "COMSTAR CONTRACT EVALUATION\\n\n",
            "\\tWorld:\\t\\t\\tGaledon V\\n\n",
            "\\c-- TRANSMISSION FROM \\m DROPSHIP --\\n\n",
            "\\tCongratulations Mec~\\++rrior, at ^&#\\.  Once\\n\n",
            "Dear \\p\\n\n",
            "Sender: H. Harris - Automated Last Will\\n\n",
        );
        assert_eq!(
            layout(raw, NAMES),
            vec![
                Block::Title("DRACONIS COMBINE COUNTER-INSURGENCY CAMPAIGN".into()),
                Block::Section("COMSTAR CONTRACT EVALUATION".into()),
                Block::Field {
                    label: "World".into(),
                    value: "Galedon V".into()
                },
                Block::Heading("-- TRANSMISSION FROM Long March DROPSHIP --".into()),
                Block::Paragraph("Congratulations Mec~\\++rrior, at ^&#\\. Once".into()),
                Block::Paragraph("Dear Kell".into()),
                Block::Field {
                    label: "Sender".into(),
                    value: "H. Harris - Automated Last Will".into()
                },
            ]
        );
    }

    /// Text with no escapes — a generated briefing, or a dispatch saved
    /// before the layout existed — is one block per line.
    #[test]
    fn plain_text_is_one_block_per_line() {
        let raw = "Defend — Galedon V\n\nEmployer: Draconis Combine\n\nFollow the mission objectives. Return after.";
        assert_eq!(
            layout(raw, NAMES),
            vec![
                Block::Paragraph("Defend — Galedon V".into()),
                Block::Field {
                    label: "Employer".into(),
                    value: "Draconis Combine".into()
                },
                Block::Paragraph("Follow the mission objectives. Return after.".into()),
            ]
        );
    }

    /// Cases the corpus census found: the Solaris cards (`sol1brf1`), a
    /// bounty objective, and the journal's irregular dates.
    #[test]
    fn solaris_cards_bounties_and_irregular_dates() {
        let raw = concat!(
            "Opponents:\\n",
            "'Mech: Awesome\\n",
            "Bounty:\\t\\tDESTROY ALL 'MECHS\\n",
            "Later, April 3, 3049\\n",
            "Februray 7, 3049\\n",
            "Begin Date:\\t\\tAugust 1, 3044\\n",
        );
        assert_eq!(
            layout(raw, NAMES),
            vec![
                Block::Section("Opponents:".into()),
                Block::Field {
                    label: "'Mech".into(),
                    value: "Awesome".into()
                },
                Block::Objective {
                    kind: ObjectiveKind::Bounty,
                    text: "DESTROY ALL 'MECHS".into()
                },
                Block::Dateline("Later, April 3, 3049".into()),
                Block::Dateline("Februray 7, 3049".into()),
                Block::Field {
                    label: "Begin Date".into(),
                    value: "August 1, 3044".into()
                },
            ]
        );
    }

    #[test]
    fn windows_1252_decodes_the_apostrophes() {
        assert_eq!(decode(b"Carson\x92s \x93Far\x94\0junk"), "Carson’s “Far”");
        assert_eq!(decode(b"caf\xe9"), "café");
    }
}
