//! **The server's console commands** (ADR 0143's console; ADR 0154): what
//! a typed line means, carried out on a running host, and the completion
//! of a command's name and of the pilot it names. The plain console (a line
//! at a time on standard input) and the full-screen one ([`crate::screen`])
//! both go through [`run`], so a command means the same in either.

use crate::host::{Admin, HostHandle};
use crate::status::ServerStatus;

/// **A typed line's meaning.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Nothing typed.
    Empty,
    /// `end`: end the match (the sequencer ends it two seconds later).
    End,
    /// `quit`: stop the server at once.
    Quit,
    /// A command the host answers ([`HostHandle::admin`]).
    Admin(Admin),
    /// A command the console does not know.
    Unknown(String),
}

/// **The console's commands**, with what each takes, in the order the
/// hint row names them.
pub const COMMANDS: [(&str, &str); 7] = [
    ("status", ""),
    ("kick", "<name|slot|key>"),
    ("ban", "<name|slot|key>"),
    ("unban", "<name|key>"),
    ("bans", ""),
    ("end", ""),
    ("quit", ""),
];

/// What the console says of a command it does not know.
#[must_use]
pub fn unknown(typed: &str) -> String {
    format!("mercs-server: {typed}: the console knows end, quit, status, kick, ban, unban and bans")
}

/// **What `line` asks**, as the console reads it (the words trimmed; a
/// command's name in lower case, as typed).
#[must_use]
pub fn parse(line: &str) -> Command {
    let line = line.trim();
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let who = || rest.trim().to_owned();
    match verb {
        "" => Command::Empty,
        "end" => Command::End,
        "quit" => Command::Quit,
        "status" => Command::Admin(Admin::Status),
        "kick" => Command::Admin(Admin::Kick(who())),
        "ban" => Command::Admin(Admin::Ban(who())),
        "unban" => Command::Admin(Admin::Unban(who())),
        "bans" => Command::Admin(Admin::Bans),
        _ => Command::Unknown(line.to_owned()),
    }
}

/// **Carry out `line`** on the running host. Every answer is said
/// ([`crate::say!`]): the host says its own, this the console's.
pub fn run(handle: &HostHandle, line: &str) {
    match parse(line) {
        Command::Empty => {}
        Command::End => {
            crate::say!("mercs-server: ending the match (console)");
            handle.end_match();
        }
        Command::Quit => {
            crate::say!("mercs-server: stopping (console)");
            handle.stop();
        }
        // The host says its answer.
        Command::Admin(command) => {
            let _ = handle.admin(command);
        }
        Command::Unknown(typed) => crate::say!("{}", unknown(&typed)),
    }
}

/// **What Tab may put in place of the line's last word**: the byte where
/// that word starts, and every candidate in order. The first word is a
/// command's name; after `kick` or `ban`, the rest is a name in the match
/// (or a slot kept for a leaver); after `unban`, a banned name. Case is
/// ignored; a line with nothing to complete gives none.
#[must_use]
pub fn candidates(line: &str, status: &ServerStatus) -> (usize, Vec<String>) {
    let lead = line.len() - line.trim_start().len();
    let body = &line[lead..];
    let starts = |pool: &[String], typed: &str| -> Vec<String> {
        let typed = typed.to_lowercase();
        let mut found: Vec<String> = Vec::new();
        for name in pool {
            if name.to_lowercase().starts_with(&typed) && !found.contains(name) {
                found.push(name.clone());
            }
        }
        found
    };
    match body.split_once(' ') {
        None => {
            let names: Vec<String> = COMMANDS.iter().map(|(c, _)| (*c).to_owned()).collect();
            (lead, starts(&names, body))
        }
        Some((verb, rest)) => {
            let at = lead + verb.len() + 1 + (rest.len() - rest.trim_start().len());
            let typed = rest.trim_start();
            let pool = match verb {
                "kick" | "ban" => status.names(),
                "unban" => status.banned.clone(),
                _ => return (at, Vec::new()),
            };
            (at, starts(&pool, typed))
        }
    }
}

/// The longest start every one of `words` shares (by characters).
#[must_use]
pub fn shared_start(words: &[String]) -> String {
    let Some(first) = words.first() else {
        return String::new();
    };
    let mut end = first.len();
    for w in &words[1..] {
        let common = first
            .char_indices()
            .zip(w.chars())
            .take_while(|((_, a), b)| a.eq_ignore_ascii_case(b))
            .last()
            .map_or(0, |((i, a), _)| i + a.len_utf8());
        end = end.min(common);
    }
    first[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::Person;

    fn status() -> ServerStatus {
        let person = |name: &str| Person {
            name: name.to_owned(),
            ..Person::default()
        };
        ServerStatus {
            people: vec![person("Bot1"), person("Bot2"), person("Ann")],
            banned: vec!["Bot3".to_owned(), "Griefer".to_owned()],
            ..ServerStatus::default()
        }
    }

    #[test]
    fn a_typed_line_means_what_it_did() {
        assert_eq!(parse("  "), Command::Empty);
        assert_eq!(parse("end"), Command::End);
        assert_eq!(parse(" quit "), Command::Quit);
        assert_eq!(parse("status"), Command::Admin(Admin::Status));
        assert_eq!(
            parse("kick  Bot2 "),
            Command::Admin(Admin::Kick("Bot2".to_owned()))
        );
        assert_eq!(parse("ban 3"), Command::Admin(Admin::Ban("3".to_owned())));
        assert_eq!(
            parse("unban Bot3"),
            Command::Admin(Admin::Unban("Bot3".to_owned()))
        );
        assert_eq!(parse("bans"), Command::Admin(Admin::Bans));
        assert_eq!(parse("frob it"), Command::Unknown("frob it".to_owned()));
        assert_eq!(parse("Status"), Command::Unknown("Status".to_owned()));
        assert_eq!(
            unknown("frob"),
            "mercs-server: frob: the console knows end, quit, status, kick, ban, unban and bans"
        );
    }

    #[test]
    fn tab_offers_commands_then_names() {
        let s = status();
        assert_eq!(candidates("st", &s), (0, vec!["status".to_owned()]));
        assert_eq!(
            candidates("b", &s),
            (0, vec!["ban".to_owned(), "bans".to_owned()])
        );
        assert_eq!(
            candidates("kick B", &s),
            (5, vec!["Bot1".to_owned(), "Bot2".to_owned()])
        );
        assert_eq!(candidates("kick  bot2", &s), (6, vec!["Bot2".to_owned()]));
        assert_eq!(candidates("ban a", &s), (4, vec!["Ann".to_owned()]));
        assert_eq!(
            candidates("unban ", &s),
            (6, vec!["Bot3".to_owned(), "Griefer".to_owned()])
        );
        assert_eq!(candidates("status x", &s).1, Vec::<String>::new());
        assert_eq!(candidates("zz", &s).1, Vec::<String>::new());
        assert_eq!(shared_start(&["Bot1".to_owned(), "Bot2".to_owned()]), "Bot");
        assert_eq!(shared_start(&["ban".to_owned(), "bans".to_owned()]), "ban");
        assert_eq!(shared_start(&["Ann".to_owned()]), "Ann");
    }
}
