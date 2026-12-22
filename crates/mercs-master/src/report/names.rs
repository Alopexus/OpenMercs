//! **The user's and the computer's names, replaced** in every file of a
//! problem report (ADR 0195): a log names paths under the user's profile,
//! and a tester attaches the report to a message others read. Each name
//! is replaced by `<user>` or `<computer>` wherever it stands as a word of
//! its own, whatever its letters' case: between path separators, spaces,
//! quotes or the ends of a line, so `C:\Users\Ann\AppData` loses the name
//! and `Announce` keeps its letters.
//!
//! What a player types for the public issue goes through [`Names::public`],
//! which also takes out home folders of any name, e-mail addresses and IP
//! addresses.

/// The names to replace, the longest first so a computer named after its
/// user (`ANN-PC`) is replaced whole before the user's name is looked for.
#[derive(Clone, Debug, Default)]
pub struct Names {
    pairs: Vec<(String, &'static str)>,
}

pub const USER: &str = "<user>";
pub const COMPUTER: &str = "<computer>";
pub const EMAIL: &str = "<email>";
pub const ADDRESS: &str = "<address>";

impl Names {
    /// The names given, each trimmed; empty ones dropped.
    #[must_use]
    pub fn new(users: &[String], computers: &[String]) -> Names {
        let mut pairs: Vec<(String, &'static str)> = Vec::new();
        for (names, placeholder) in [(computers, COMPUTER), (users, USER)] {
            for name in names {
                let name = name.trim();
                if !name.is_empty()
                    && !pairs
                        .iter()
                        .any(|(kept, _)| kept.eq_ignore_ascii_case(name))
                {
                    pairs.push((name.to_owned(), placeholder));
                }
            }
        }
        pairs.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        Names { pairs }
    }

    /// **This machine's names**: on Windows the user's (`USERNAME`, and the
    /// profile folder's name where it differs) and the computer's
    /// (`COMPUTERNAME`); elsewhere `USER`, `LOGNAME`, the home folder's
    /// name, `HOSTNAME` and `/etc/hostname`.
    #[must_use]
    pub fn of_this_machine() -> Names {
        let var = |name: &str| std::env::var(name).ok();
        let leaf = |name: &str| {
            std::env::var_os(name).and_then(|path| {
                std::path::Path::new(&path)
                    .file_name()
                    .map(|leaf| leaf.to_string_lossy().into_owned())
            })
        };
        let users: Vec<String> = [
            var("USERNAME"),
            leaf("USERPROFILE"),
            var("USER"),
            var("LOGNAME"),
            leaf("HOME"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let computers: Vec<String> = [
            var("COMPUTERNAME"),
            var("HOSTNAME"),
            std::fs::read_to_string("/etc/hostname").ok(),
        ]
        .into_iter()
        .flatten()
        .chain(mac_names())
        .collect();
        Names::new(&users, &computers)
    }

    /// **`text` with every name replaced**, where it stands as a word.
    #[must_use]
    pub fn redact(&self, text: &str) -> String {
        if self.pairs.is_empty() {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        let mut after_word = false;
        while at < text.len() {
            if !after_word {
                if let Some((length, placeholder)) =
                    self.pairs.iter().find_map(|(name, placeholder)| {
                        let length = opens_with(&text[at..], name)?;
                        let next = text[at + length..].chars().next();
                        (!next.is_some_and(word)).then_some((length, placeholder))
                    })
                {
                    out.push_str(placeholder);
                    at += length;
                    after_word = true;
                    continue;
                }
            }
            let Some(c) = text[at..].chars().next() else {
                break;
            };
            out.push(c);
            after_word = word(c);
            at += c.len_utf8();
        }
        out
    }

    /// **`text` as it may stand in public**: every name replaced, and with
    /// them the folder after `Users` or `home` whoever it belongs to, a
    /// share's computer, e-mail addresses and IP addresses. What a person
    /// writes about themselves in words stays: only they can judge it.
    #[must_use]
    pub fn public(&self, text: &str) -> String {
        // Addresses first: a name replaced inside one would hide the rest.
        folders(&self.redact(&addresses(text)))
    }
}

/// The length of `name` at the start of `text`, whatever its letters' case.
fn opens_with(text: &str, name: &str) -> Option<usize> {
    let mut rest = text.chars();
    for wanted in name.chars() {
        let found = rest.next()?;
        if found != wanted && !found.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    Some(text.len() - rest.as_str().len())
}

/// The folder a home path names, replaced: `C:\Users\Ann Smith\x`,
/// `/home/ann`, JSON's doubled separators. A name with spaces in it is taken
/// whole where a separator ends it. A share's computer, `\\ann-pc\x`, too.
fn folders(text: &str) -> String {
    const SEPARATORS: [char; 2] = ['\\', '/'];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(SEPARATORS) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let opens = out
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || "\"'(=".contains(c));
        let names = from.trim_start_matches(SEPARATORS);
        out.push_str(&from[..from.len() - names.len()]);
        rest = names;
        let parent = before
            .rsplit(|c: char| !word(c))
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let share = opens && from.starts_with(r"\\");
        let home = matches!(parent.as_str(), "users" | "home")
            || before.to_lowercase().ends_with("documents and settings");
        if !home && !share {
            continue;
        }
        let ends = |c: char| SEPARATORS.contains(&c) || "\"'<>|:*?\r\n".contains(c);
        let whole = names.find(ends).unwrap_or(names.len());
        let name = &names[..whole];
        let closed = names[whole..].starts_with(SEPARATORS) && !name.ends_with(' ');
        let length = if closed {
            whole
        } else {
            name.find(char::is_whitespace).unwrap_or(whole)
        };
        if length > 0 {
            out.push_str(if home { USER } else { COMPUTER });
            rest = &names[length..];
        }
    }
    out.push_str(rest);
    out
}

/// E-mail and IP addresses, replaced word by word.
fn addresses(text: &str) -> String {
    let part = |c: char| !c.is_whitespace() && !"\"'<>()[]{},;=|/\\".contains(c);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.find(part).unwrap_or(rest.len());
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
        let (token, after) = rest.split_at(end);
        rest = after;
        // The full stop or colon of the sentence is not the address's.
        let bare = token.trim_end_matches(['.', ':', '!', '?']);
        let tail = &token[bare.len()..];
        let mail = bare
            .rsplit_once('@')
            .is_some_and(|(who, host)| !who.is_empty() && host.contains('.'));
        let ip = |s: &str| s.parse::<std::net::IpAddr>().is_ok();
        if mail {
            out.push_str(EMAIL);
        } else if ip(bare) || ip(bare.split('%').next().unwrap_or(bare)) {
            out.push_str(ADDRESS);
        } else if let Some((_, port)) = bare.rsplit_once(':').filter(|(host, _)| ip(host)) {
            out.push_str(ADDRESS);
            out.push(':');
            out.push_str(port);
        } else {
            out.push_str(bare);
        }
        out.push_str(tail);
    }
    out
}

/// A Mac keeps its name in neither place: "Ann's MacBook Pro" and
/// "Anns-MacBook-Pro.local".
#[cfg(target_os = "macos")]
fn mac_names() -> Vec<String> {
    ["ComputerName", "LocalHostName"]
        .into_iter()
        .filter_map(|key| {
            let said = std::process::Command::new("/usr/sbin/scutil")
                .args(["--get", key])
                .output()
                .ok()?;
            Some(String::from_utf8_lossy(&said.stdout).trim().to_owned())
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn mac_names() -> Vec<String> {
    Vec::new()
}

/// A letter, a digit or `_`: what a name must not be next to.
fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        Names::new(
            &["Ann".to_owned(), "Ann".to_owned(), " ".to_owned()],
            &["ANN-PC".to_owned()],
        )
    }

    #[test]
    fn a_name_is_replaced_where_it_stands_as_a_word() {
        let names = names();
        assert_eq!(
            names.redact(r"saves: C:\Users\Ann\AppData\Roaming\Mercs"),
            r"saves: C:\Users\<user>\AppData\Roaming\Mercs"
        );
        // JSON's doubled separators, another case, forward slashes, quotes.
        assert_eq!(
            names.redact(r#"{"archive":"C:\\Users\\ANN\\Games\\MW2.PRJ"}"#),
            r#"{"archive":"C:\\Users\\<user>\\Games\\MW2.PRJ"}"#
        );
        assert_eq!(
            names.redact("c:/users/ann/x 'ann'"),
            "c:/users/<user>/x '<user>'"
        );
        // The computer's name first, whole, though it holds the user's.
        assert_eq!(
            names.redact("host ANN-PC, user Ann"),
            "host <computer>, user <user>"
        );
        assert_eq!(names.redact(r"\\ann-pc\share"), r"\\<computer>\share");
        // Inside a longer word it stays.
        assert_eq!(
            names.redact("Announce Joann ann_x ann2 ANN"),
            "Announce Joann ann_x ann2 <user>"
        );
        // An 8.3 short name keeps its tail.
        assert_eq!(names.redact(r"C:\Users\ANN~1\x"), r"C:\Users\<user>~1\x");
        // Letters outside ASCII around it, and none to replace.
        assert_eq!(names.redact("é Ann é"), "é <user> é");
        assert_eq!(Names::new(&[], &[]).redact("Ann"), "Ann");
        assert!(Names::new(&[String::new()], &[]).pairs.is_empty());
    }

    #[test]
    fn a_name_is_found_whatever_the_case_of_its_accents() {
        let names = Names::new(&["Zoë".to_owned()], &[]);
        assert_eq!(names.redact("ZOË, zoë and Zoëy"), "<user>, <user> and Zoëy");
    }

    /// **What a player types can hold more than this machine's names**:
    /// another person's home folder, a share, an e-mail or an IP address.
    #[test]
    fn public_text_loses_folders_and_addresses_and_keeps_its_words() {
        for (typed, public) in [
            (
                r"C:\Users\Bob\Desktop\x.log",
                r"C:\Users\<user>\Desktop\x.log",
            ),
            (r"C:\Users\Bob Smith\x", r"C:\Users\<user>\x"),
            (r"C:\\Users\\Bob\\x", r"C:\\Users\\<user>\\x"),
            ("in /home/bob and /etc/x", "in /home/<user> and /etc/x"),
            ("/Users/bob/Library", "/Users/<user>/Library"),
            (
                r"C:\Documents and Settings\Bob\x",
                r"C:\Documents and Settings\<user>\x",
            ),
            (r"from \\bobs-pc\games\x", r"from \\<computer>\games\x"),
            (r"C:\\Games\\Mercs", r"C:\\Games\\Mercs"),
            ("mail bob.smith@example.com.", "mail <email>."),
            ("(bob@example.com)", "(<email>)"),
            ("ann@example.com", "<email>"),
            (
                "joined 192.168.1.20:47100, then",
                "joined <address>:47100, then",
            ),
            ("host 203.0.113.9.", "host <address>."),
            ("on [2001:db8::1]:47100", "on [<address>]:47100"),
            (r"Ann at C:\Users\Ann\x", r"<user> at C:\Users\<user>\x"),
        ] {
            assert_eq!(names().public(typed), public, "{typed}");
        }
        for kept in [
            "Froze at 12:30:45 in version 1.0.1, 60 fps @ 1080p.",
            "The AC/20 and/or PPC: 3/4 of the home base",
            "https://github.com/Alopexus/OpenMercs/issues/4",
            "Zeile eins\n\tzwei \u{2014} é",
            "",
        ] {
            assert_eq!(names().public(kept), kept);
        }
        // Cleaning clean text changes nothing.
        let once = names().public(r"C:\Users\Bob\x \\pc\y 10.0.0.1 a@b.cd");
        assert_eq!(names().public(&once), once);
    }

    #[test]
    fn this_machines_names_are_found() {
        let names = Names::of_this_machine();
        if let Ok(user) = std::env::var("USERNAME").or_else(|_| std::env::var("USER")) {
            let redacted = names.redact(&format!("/home/{user}/x"));
            // `<computer>` where the computer bears the user's name.
            assert!(
                redacted == "/home/<user>/x" || redacted == "/home/<computer>/x",
                "{redacted}"
            );
        }
    }
}
