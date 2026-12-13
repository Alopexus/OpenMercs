//! The command lines of `mercs-server` and `mercs-bot`: `--name value`
//! pairs, and the archive both read.
//!
//! **Only the options a binary knows** ([`Args::parse_known`], ADR 0143):
//! an argument that is not one of its usage line's options, a word that
//! follows no option taking a value, and an option that takes a value
//! given none, each stop the binary with an error naming it, where they
//! were dropped before (a server given `-ServerExtra '--password','mercs'`
//! started with no password).

use std::collections::HashMap;
use std::str::FromStr;

/// One option a binary takes: its name (without the `--`) and whether a
/// value follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opt {
    pub name: &'static str,
    pub takes_value: bool,
}

/// **The options a usage line names**, in its order: each `--name` that
/// opens a bracket, a parenthesis or an alternative (`[--a <x> | --b]`),
/// taking a value when anything but the bracket's end or a `|` follows its
/// name (`[--port 47100]` takes one, `[--regeneration]` none). `--help` is
/// always known, as a flag.
#[must_use]
pub fn options_from_usage(usage: &'static str) -> Vec<Opt> {
    let mut out: Vec<Opt> = Vec::new();
    let mut rest = usage;
    while let Some(at) = rest.find("--") {
        let opens = rest[..at]
            .trim_end()
            .chars()
            .next_back()
            .is_some_and(|c| matches!(c, '[' | '(' | '|'));
        let after = &rest[at + 2..];
        let len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(after.len());
        let name = &after[..len];
        let next = after[len..].trim_start().chars().next();
        rest = &after[len..];
        if !opens || name.is_empty() || out.iter().any(|o| o.name == name) {
            continue;
        }
        out.push(Opt {
            name,
            takes_value: !matches!(next, None | Some(']' | ')' | '|')),
        });
    }
    if !out.iter().any(|o| o.name == "help") {
        out.push(Opt {
            name: "help",
            takes_value: false,
        });
    }
    out
}

/// `--key value` pairs; a key given twice keeps its last value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    flags: HashMap<String, String>,
}

impl Args {
    /// The process's own arguments, each one of `known`'s
    /// ([`Self::parse_known`]).
    pub fn from_env(known: &[Opt]) -> Result<Self, String> {
        Self::parse_known(std::env::args().skip(1), known)
    }

    /// **`args` as `known`'s options**: a flag is `"true"`; an option that
    /// takes a value takes the next argument unless that starts with `--`.
    /// An argument that is no known option (with the word after it, its
    /// value), a word no option takes, and an option that takes a value
    /// given none, are an error naming each.
    pub fn parse_known(
        args: impl IntoIterator<Item = String>,
        known: &[Opt],
    ) -> Result<Self, String> {
        let mut flags = HashMap::new();
        let mut wrong: Vec<String> = Vec::new();
        let mut it = args.into_iter().peekable();
        // The flag just read, for a stray word's message.
        let mut after_flag: Option<&str> = None;
        let mut stray = false;
        while let Some(a) = it.next() {
            let Some(k) = a.strip_prefix("--").filter(|k| !k.is_empty()) else {
                wrong.push(match after_flag {
                    Some(flag) => format!("{a}: not an option (--{flag} takes no value)"),
                    None => format!("{a}: not an option"),
                });
                stray = true;
                continue;
            };
            after_flag = None;
            let Some(o) = known.iter().find(|o| o.name == k) else {
                wrong.push(format!("--{k}: no such option"));
                let _value = it.next_if(|next| !next.starts_with("--"));
                continue;
            };
            if !o.takes_value {
                flags.insert(k.to_owned(), "true".to_owned());
                after_flag = Some(o.name);
                continue;
            }
            match it.next_if(|next| !next.starts_with("--")) {
                Some(v) => {
                    flags.insert(k.to_owned(), v);
                }
                None => wrong.push(format!("--{k} needs a value")),
            }
        }
        if wrong.is_empty() {
            Ok(Self { flags })
        } else {
            let hint = if stray {
                "an option starts with --; --help lists them"
            } else {
                "--help lists the options"
            };
            Err(format!("{} ({hint})", wrong.join("; ")))
        }
    }

    #[must_use]
    pub fn get(&self, k: &str) -> Option<&str> {
        self.flags.get(k).map(String::as_str)
    }

    #[must_use]
    pub fn has(&self, k: &str) -> bool {
        self.flags.contains_key(k)
    }

    /// **The options of a config file** (`--config <file>`; ADR 0143): one
    /// option a line, its name with or without the `--`, then its value
    /// after a space or an `=` (the rest of the line, quotes around it
    /// dropped); a name alone is a flag that is on, and `false`, `off` or
    /// `no` leave it off. A line starting with `#` and a blank line say
    /// nothing. Each name must be one of `known`, so a misspelt option is
    /// an error, not a default, and an option that takes a value must have
    /// one; each error names its line.
    pub fn parse_config(text: &str, known: &[Opt]) -> Result<Self, String> {
        let mut flags = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("--").unwrap_or(line);
            let at = line
                .find(|c: char| c == '=' || c.is_whitespace())
                .unwrap_or(line.len());
            let (k, v) = line.split_at(at);
            let v = v.trim();
            let v = v.strip_prefix('=').unwrap_or(v).trim();
            let quoted = v.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            let v = quoted.unwrap_or(v);
            let Some(o) = known.iter().find(|o| o.name == k && k != "config") else {
                return Err(format!("line {}: {k}: no such option", n + 1));
            };
            if o.takes_value && v.is_empty() {
                return Err(format!("line {}: {k} needs a value", n + 1));
            }
            match v {
                "" => {
                    flags.insert(k.to_owned(), "true".to_owned());
                }
                // A flag's off; an option's value in quotes is its value
                // (`name "no"`), as [`Self::config_text`] writes it.
                "false" | "off" | "no" if !o.takes_value || quoted.is_none() => {
                    flags.remove(k);
                }
                v => {
                    flags.insert(k.to_owned(), v.to_owned());
                }
            }
        }
        Ok(Self { flags })
    }

    /// **These options over `--config`'s file**: the command line wins.
    pub fn with_config(self, known: &[Opt]) -> Result<Self, String> {
        let Some(path) = self.get("config") else {
            return Ok(self);
        };
        let text = std::fs::read_to_string(path).map_err(|e| format!("--config {path}: {e}"))?;
        let mut merged =
            Self::parse_config(&text, known).map_err(|e| format!("--config {path}: {e}"))?;
        merged.flags.extend(self.flags);
        Ok(merged)
    }

    /// **Set option `k`** to `value` (a flag's is `"true"`, as the
    /// command line gives it).
    pub fn set(&mut self, k: &str, value: &str) {
        self.flags.insert(k.to_owned(), value.to_owned());
    }

    /// Flag `k` on or off.
    pub fn set_flag(&mut self, k: &str, on: bool) {
        if on {
            self.set(k, "true");
        } else {
            self.remove(k);
        }
    }

    /// Option `k` not given.
    pub fn remove(&mut self, k: &str) {
        self.flags.remove(k);
    }

    /// **These options as a config file** ([`Self::parse_config`] reads it
    /// back to the same options): one a line in `known`'s order, a flag by
    /// its name alone, an option by its name and its value. A value is put
    /// in quotes where it would otherwise read differently: spaces at
    /// either end, a quote or an `=` at its start, or a flag's off-word
    /// (`no`). `config` is never written (a config file names none), nor an
    /// option `known` lacks. A value that holds a line break is an error.
    pub fn config_text(&self, known: &[Opt]) -> Result<String, String> {
        let mut out = String::new();
        for o in known {
            let Some(v) = self.get(o.name) else { continue };
            if o.name == "config" {
                continue;
            }
            if v.contains(['\n', '\r']) {
                return Err(format!("{}: a value of one line", o.name));
            }
            if !o.takes_value {
                out.push_str(o.name);
            } else if v.is_empty()
                || v != v.trim()
                || v.starts_with(['"', '='])
                || matches!(v, "false" | "off" | "no")
            {
                out.push_str(&format!("{} \"{v}\"", o.name));
            } else {
                out.push_str(&format!("{} {v}", o.name));
            }
            out.push('\n');
        }
        Ok(out)
    }

    /// The options' names, sorted.
    #[must_use]
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.flags.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// `k`'s value parsed, `default` when absent; an unparsable value is an
    /// error naming it.
    pub fn num<T: FromStr>(&self, k: &str, default: T) -> Result<T, String> {
        match self.get(k) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| format!("--{k} {v}: not a number")),
        }
    }
}

/// The archive: `--prj`, or else `MERCS_PRJ`.
pub fn archive(args: &Args) -> Result<(String, Vec<u8>), String> {
    let path = args
        .get("prj")
        .map(str::to_owned)
        .or_else(|| std::env::var("MERCS_PRJ").ok())
        .ok_or("no archive: pass --prj <MW2.PRJ> or set MERCS_PRJ")?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok((path, bytes))
}

/// 64 hexadecimal digits as 32 bytes.
pub fn hash_from_hex(text: &str) -> Result<[u8; 32], String> {
    let text = text.trim();
    if text.len() != 64 || !text.is_ascii() {
        return Err(format!("{text}: not 64 hexadecimal digits"));
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)
            .map_err(|_| format!("{text}: not hexadecimal"))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const USAGE: &str = "test [--port 47100] [--lan] [--name <text>] [--cert <file> | --fresh-cert] [--pilots 1|max] [--regeneration] [--password <text>] [--rules enhanced|classic] [--config <file>] (console: end, quit)";

    fn parse(args: &[&str]) -> Result<Args, String> {
        Args::parse_known(
            args.iter().map(|&a| a.to_owned()),
            &options_from_usage(USAGE),
        )
    }

    #[test]
    fn a_usage_line_names_its_options_and_which_take_values() {
        let o = options_from_usage(USAGE);
        let named: Vec<(&str, bool)> = o.iter().map(|o| (o.name, o.takes_value)).collect();
        assert_eq!(
            named,
            [
                ("port", true),
                ("lan", false),
                ("name", true),
                ("cert", true),
                ("fresh-cert", false),
                ("pilots", true),
                ("regeneration", false),
                ("password", true),
                ("rules", true),
                ("config", true),
                ("help", false),
            ]
        );
    }

    #[test]
    fn flags_take_values_and_bare_flags_are_true() {
        let a = parse(&["--port", "47100", "--lan", "--name", "R2 server"]).unwrap();
        assert_eq!(a.get("port"), Some("47100"));
        assert_eq!(a.get("lan"), Some("true"));
        assert_eq!(a.get("name"), Some("R2 server"));
        assert_eq!(a.num("port", 0u16), Ok(47100));
        assert!(a.num::<u16>("name", 0).is_err());
        assert!(parse(&["--help"]).unwrap().has("help"));
        assert!(parse(&[]).unwrap().names().is_empty());
    }

    /// **The owner's line** (round three's flight): `Fly-Fleet.ps1`'s
    /// switches on the server's own command line, as cmd.exe passes them,
    /// and as PowerShell does; each is named, none dropped.
    #[test]
    fn an_argument_it_does_not_know_stops_it_naming_each() {
        let e = parse(&[
            "--pilots",
            "4",
            "-ServerExtra",
            "'--password','mercs'",
            "-ClientExtra",
            "'--net-password','mercs'",
        ])
        .unwrap_err();
        for said in [
            "-ServerExtra: not an option",
            "'--password','mercs': not an option",
            "-ClientExtra: not an option",
            "'--net-password','mercs': not an option",
        ] {
            assert!(e.contains(said), "{said} in {e}");
        }
        let e = parse(&[
            "-ServerExtra",
            "--password",
            "mercs",
            "-ClientExtra",
            "--net-password",
            "mercs",
        ])
        .unwrap_err();
        assert!(e.contains("-ServerExtra: not an option"), "{e}");
        assert!(e.contains("--net-password: no such option"), "{e}");
        assert!(
            !e.contains("mercs"),
            "the unknown option's value is its own: {e}"
        );
        // A misspelt option, a word after a flag, a word after a value.
        let e = parse(&["--regeneration", "yes"]).unwrap_err();
        assert!(
            e.contains("yes: not an option (--regeneration takes no value)"),
            "{e}"
        );
        let e = parse(&["--name", "R2", "server"]).unwrap_err();
        assert!(e.starts_with("server: not an option"), "{e}");
        assert!(
            e.ends_with("(an option starts with --; --help lists them)"),
            "{e}"
        );
        let e = parse(&["--pasword", "x"]).unwrap_err();
        assert_eq!(e, "--pasword: no such option (--help lists the options)");
    }

    #[test]
    fn an_option_that_takes_a_value_given_none_stops_it() {
        let e = parse(&["--password"]).unwrap_err();
        assert!(e.starts_with("--password needs a value"), "{e}");
        let e = parse(&["--password", "--lan"]).unwrap_err();
        assert!(e.starts_with("--password needs a value"), "{e}");
        // A value that is not an option's name is a value, dashes and all.
        let a = parse(&["--name", "-dash-", "--password", "-"]).unwrap();
        assert_eq!(
            (a.get("name"), a.get("password")),
            (Some("-dash-"), Some("-"))
        );
    }

    #[test]
    fn a_config_file_gives_every_option_and_the_command_line_wins() {
        let known = options_from_usage(USAGE);
        let text = "# the R2's server\n\
                    port 47100\n\
                    --name = \"R2 server\"\n\
                    regeneration\n\
                    password=let me in\n\
                    \n\
                    rules classic\n";
        let file = std::env::temp_dir().join(format!("mercs-config-{}.txt", std::process::id()));
        std::fs::write(&file, text).unwrap();
        let line = parse(&["--config", file.to_str().unwrap(), "--rules", "enhanced"]).unwrap();
        let a = line.with_config(&known).unwrap();
        assert_eq!(a.num("port", 0u16), Ok(47100));
        assert_eq!(a.get("name"), Some("R2 server"));
        assert!(a.has("regeneration"));
        assert_eq!(a.get("password"), Some("let me in"));
        assert_eq!(a.get("rules"), Some("enhanced"), "the command line wins");
        let _ = std::fs::remove_file(&file);

        let off = Args::parse_config("regeneration off\n", &known).unwrap();
        assert!(!off.has("regeneration"));
        let e = Args::parse_config("port 1\nprot 2\n", &known).unwrap_err();
        assert!(e.contains("line 2") && e.contains("prot"), "{e}");
        assert!(Args::parse_config("config other.txt\n", &known).is_err());
        let e = Args::parse_config("port 1\n\npassword\n", &known).unwrap_err();
        assert_eq!(e, "line 3: password needs a value");
    }

    /// **A config file written reads back to the same options** (ADR 0159:
    /// the server window saves one, the headless server reads it), values
    /// that would read otherwise in quotes.
    #[test]
    fn options_written_as_a_config_read_back_the_same() {
        let known = options_from_usage(USAGE);
        let mut a = Args::default();
        a.set("port", "47163");
        a.set("name", " R2 server ");
        a.set("password", "no");
        a.set("rules", "\"classic\"");
        a.set("cert", "=odd");
        a.set_flag("regeneration", true);
        a.set_flag("lan", false);
        a.set("config", "ignored.txt");
        let text = a.config_text(&known).unwrap();
        assert_eq!(
            text,
            "port 47163\nname \" R2 server \"\ncert \"=odd\"\nregeneration\npassword \"no\"\nrules \"\"classic\"\"\n"
        );
        let mut back = Args::parse_config(&text, &known).unwrap();
        back.set("config", "ignored.txt");
        assert_eq!(back, a);
        // Unquoted, a value-taking option's off-word still leaves it off,
        // as before.
        assert!(
            !Args::parse_config("password no\n", &known)
                .unwrap()
                .has("password")
        );
        // And a flag's off-word in quotes is still its off.
        assert!(
            !Args::parse_config("regeneration \"off\"\n", &known)
                .unwrap()
                .has("regeneration")
        );
        a.set("name", "two\nlines");
        assert!(a.config_text(&known).is_err());
    }

    #[test]
    fn a_fingerprint_reads_back() {
        let h = [0xab; 32];
        let text = mercs_net::identity::hex(&h);
        assert_eq!(hash_from_hex(&text), Ok(h));
        assert!(hash_from_hex("12").is_err());
    }
}
