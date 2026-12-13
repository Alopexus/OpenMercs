//! **The user's and the computer's names, replaced** in every file of a
//! problem report (ADR 0195): a log names paths under the user's profile,
//! and a tester attaches the report to a message others read. Each name
//! is replaced by `<user>` or `<computer>` wherever it stands as a word of
//! its own, whatever its letters' case: between path separators, spaces,
//! quotes or the ends of a line, so `C:\Users\Ann\AppData` loses the name
//! and `Announce` keeps its letters.

/// The names to replace, the longest first so a computer named after its
/// user (`ANN-PC`) is replaced whole before the user's name is looked for.
#[derive(Clone, Debug, Default)]
pub struct Names {
    pairs: Vec<(String, &'static str)>,
}

pub const USER: &str = "<user>";
pub const COMPUTER: &str = "<computer>";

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
                if let Some((name, placeholder)) = self.pairs.iter().find(|(name, _)| {
                    let end = at + name.len();
                    end <= text.len()
                        && text.is_char_boundary(end)
                        && text[at..end].eq_ignore_ascii_case(name)
                        && !text[end..].chars().next().is_some_and(word)
                }) {
                    out.push_str(placeholder);
                    at += name.len();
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
