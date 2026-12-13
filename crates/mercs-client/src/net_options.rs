//! **The net game's options, and only those** (ADR 0143, round six).
//!
//! `mercs-server` and `mercs-bot` stop on an argument they do not know
//! (round four, `mercs_server::cli`). The client's net game read its
//! options by scanning for each (`net_play::net_args`) and ignored the
//! rest, so `--connect host --net-pasword mercs` joined with no password.
//! Now:
//!
//! - **In a net game** (`--connect` or `--find` among the arguments, and
//!   the title's MULTIPLAYER page's joins, `MERCS_NET_SHELL_ARGS` too)
//!   every word must be one of [`OPTIONS`] or the value one of them takes:
//!   an unknown `--word` (with the word after it, its value), a stray word
//!   and an option that takes a value given none each stop the client
//!   (exit 2, before any window) with one line naming them.
//! - **Outside a net game** the client's arguments stay free-form, because
//!   single player's are: its scene is the first bare word
//!   (`mercs_session::assembly::start`) and dozens of self-tests, makes
//!   and probes are flags matched anywhere, some with optional values
//!   (`--make-save [slot]`, `--selftest-surfaces [prefix]`). There only
//!   what can be nothing but a net word is refused: a net game's own
//!   option (all of [`OPTIONS`] but `--mech`, which single player reads
//!   too), any `--net-...`, and a near miss of `--connect` or `--find`
//!   (`--conect`), so a mistyped `--connect` does not fly single player
//!   with the net words dropped.
//! - `--help` prints [`USAGE`] and exits.

/// What follows an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    /// A flag.
    Nothing,
    /// The next word, which must not start with `--`.
    Value,
    /// The next word if it is a number (`--find [seconds]`).
    OptionalNumber,
}

/// **Every option a net game reads** (`net_play::net_args`), in
/// [`USAGE`]'s order.
const OPTIONS: [(&str, Takes); 25] = [
    ("--connect", Takes::Value),
    ("--find", Takes::OptionalNumber),
    ("--connect-also", Takes::Value),
    ("--fingerprint", Takes::Value),
    ("--net-forget-certificate", Takes::Nothing),
    ("--net-password", Takes::Value),
    ("--name", Takes::Value),
    ("--mech", Takes::Value),
    ("--link", Takes::Value),
    ("--net-shell", Takes::Nothing),
    ("--net-flight", Takes::Value),
    ("--net-seconds", Takes::Value),
    ("--net-regenerate", Takes::Nothing),
    ("--net-seek", Takes::Nothing),
    ("--net-face", Takes::Value),
    ("--net-face-scenery", Takes::Value),
    ("--net-stand-off", Takes::Value),
    ("--net-eject", Takes::Value),
    ("--net-hide-own-shots", Takes::Nothing),
    ("--net-lock", Takes::Value),
    ("--net-lock-friendly", Takes::Nothing),
    ("--net-fire", Takes::Value),
    ("--net-weapon", Takes::Value),
    ("--net-listed", Takes::Value),
    ("--net-scan", Takes::Value),
];

/// **`mercs-client --help`**: a net game's options.
pub(crate) const USAGE: &str = "\
mercs-client: with no arguments, the game; a net game:
mercs-client (--connect <host[:port]> | --find [seconds]) [--connect-also <address>[,...]]
    [--fingerprint <hex>] [--net-forget-certificate] [--net-password <password>]
    [--name <callsign>] [--mech <configuration>] [--link latency=75ms,jitter=10ms,loss=2%]
    [--net-listed <master id>] (a listed server: when it does not answer, reach through
    its host's router by the master's introduction; needs --fingerprint)
  a run nobody flies:
    [--net-flight <flight.json>] [--net-seconds <s>] [--net-regenerate] [--net-seek]
    [--net-face <actor> | --net-face-scenery <piece>] [--net-stand-off <m>] [--net-eject <s>]
    [--net-hide-own-shots] [--net-lock <s>] [--net-lock-friendly] [--net-scan <s>] [--net-fire <s>] [--net-weapon <slot>]
  the title's MULTIPLAYER page adds [--net-shell] to its joins.
In a net game any other word stops the client; single player's arguments are its own.";

/// What [`check`] makes of the command line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Start as asked.
    Go,
    /// `--help`: print [`USAGE`] and exit.
    Help,
    /// Stop (exit 2) with this line.
    Refused(String),
}

/// **The command line checked** before the client opens anything.
#[must_use]
pub(crate) fn check(arguments: &[String]) -> Verdict {
    if arguments.iter().any(|a| a == "--help") {
        return Verdict::Help;
    }
    let outcome = if crate::net_play::wanted(arguments) {
        check_net_game(arguments)
    } else {
        check_outside(arguments)
    };
    match outcome {
        Ok(()) => Verdict::Go,
        Err(line) => Verdict::Refused(line),
    }
}

/// **A net game's arguments, each one an option or its value**, else one
/// line naming every word that is not.
pub(crate) fn check_net_game(arguments: &[String]) -> Result<(), String> {
    let mut wrong: Vec<String> = Vec::new();
    let mut stray = false;
    // The flag just read, for a stray word's message.
    let mut after_flag: Option<&str> = None;
    let mut it = arguments.iter().peekable();
    while let Some(a) = it.next() {
        if !a.starts_with("--") || a.len() == 2 {
            wrong.push(match after_flag {
                Some(flag) => format!("{a}: not an option ({flag} takes no value)"),
                None => format!("{a}: not an option"),
            });
            stray = true;
            continue;
        }
        after_flag = None;
        let Some(&(name, takes)) = OPTIONS.iter().find(|(o, _)| o == a) else {
            wrong.push(match nearest(a) {
                Some(near) => format!("{a}: no such option ({near}?)"),
                None => format!("{a}: no such option"),
            });
            let _value = it.next_if(|next| !next.starts_with("--"));
            continue;
        };
        match takes {
            Takes::Nothing => after_flag = Some(name),
            Takes::Value => {
                if it.next_if(|next| !next.starts_with("--")).is_none() {
                    wrong.push(format!("{name} needs a value"));
                }
            }
            Takes::OptionalNumber => {
                let _seconds = it.next_if(|next| next.parse::<f64>().is_ok());
            }
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    let hint = if stray {
        "an option starts with --; --help lists them"
    } else {
        "--help lists the options"
    };
    Err(format!("{} ({hint})", wrong.join("; ")))
}

/// **Outside a net game, the words that can only be a net game's**: its
/// options but `--mech`, any `--net-...`, and a near miss of `--connect`
/// or `--find`.
fn check_outside(arguments: &[String]) -> Result<(), String> {
    let mut wrong: Vec<String> = Vec::new();
    for a in arguments.iter().filter(|a| a.starts_with("--")) {
        let own = OPTIONS.iter().any(|(o, _)| o == a && *o != "--mech");
        if own || a.starts_with("--net") {
            wrong.push(format!(
                "{a}: a net game's option, without --connect or --find"
            ));
        } else if near_entry(a) {
            wrong.push(format!("{a}: no such option (--connect or --find?)"));
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} (--help lists the net game's options)",
            wrong.join("; ")
        ))
    }
}

/// Whether `word` is a near miss of `--connect` (two edits) or `--find`
/// (one), and not either.
fn near_entry(word: &str) -> bool {
    let Some(name) = word.strip_prefix("--") else {
        return false;
    };
    let connect = edits(name, "connect");
    let find = edits(name, "find");
    (connect > 0 && connect <= 2) || (find > 0 && find <= 1)
}

/// The known option a mistyped one is nearest, within two edits.
fn nearest(word: &str) -> Option<&'static str> {
    OPTIONS
        .iter()
        .map(|(o, _)| (edits(word, o), *o))
        .filter(|(d, _)| *d <= 2)
        .min_by_key(|(d, _)| *d)
        .map(|(_, o)| o)
}

/// The edit distance between `a` and `b` (insertions, deletions and
/// substitutions, one each).
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// **Every way the client is started today goes** (the census in ADR
    /// 0143's round six): each caller's net line, and single player's.
    #[test]
    fn every_callers_arguments_are_accepted() {
        let lines = [
            // Fly-Fleet.ps1: --connect, -ClientExtra, -Name.
            "--connect 127.0.0.1:47100",
            "--connect 192.168.7.32:47100 --net-password mercs --name \"Hanson\"",
            "--connect 127.0.0.1:47100 --net-flight D:/f/enhanced.flight.json --net-seconds 60",
            // tools/perf/net-client-selftest.sh and its CLIENT_EXTRAs.
            "--connect 127.0.0.1:47100 --name Client --net-flight F --net-seek --net-seconds 60 --net-regenerate",
            "--connect 127.0.0.1:47100 --name Client --net-flight F --net-seek --net-seconds 60 --net-regenerate --net-lock 3",
            "--connect a:1 --name Client --net-flight F --net-seek --net-seconds 60 --net-regenerate --net-lock 3 --net-weapon 2",
            "--connect a:1 --net-flight F --net-seek --net-face 514 --net-stand-off 60 --net-lock 2",
            "--connect a:1 --net-flight F --net-seek --net-lock 2 --net-fire 1 --net-face 513",
            "--connect a:1 --net-flight F --net-seek --net-face-scenery 12 --net-stand-off 120",
            "--connect a:1 --net-seek --net-stand-off 0 --net-eject 20 --net-hide-own-shots",
            "--connect a:1 --net-lock 2 --net-lock-friendly",
            // census960.ps1's net case.
            "--connect 127.0.0.1:47150 --name Census --net-flight \"D:/x/bet1scn1-enhanced.flight.json\" --net-seek --net-seconds 60 --net-regenerate",
            // The title's page (net_shell::Page::join), found and typed.
            "--connect 192.168.7.32:47100 --fingerprint 00ff --connect-also 192.168.7.32:47100,172.28.224.1:47100 --net-shell --name Hanson --mech tbr00std --net-password mercs --net-seconds 20 --net-seek",
            "--connect host:47101 --net-shell",
            // ADR 0114's: a changed certificate trusted, a link conditioned.
            "--connect a:1 --net-forget-certificate --link latency=75ms,jitter=10ms,loss=2%",
            // --find, with and without its seconds.
            "--find",
            "--find 7",
            "--find 7 --name Hanson --mech cat00std",
            "--name Hanson --find",
            // Single player, untouched: the shell, scenes, self-tests,
            // replays, probes and makes (Launch-WorldReview.ps1,
            // census960.ps1, coord_verify.py, baseline.py, lane-sp-check.sh).
            "",
            "bet1scn1",
            "bet1scn1 --mech catapult",
            "--selftest bet1scn1 --mech tbr01std",
            "--selftest bet1scn1 --replay D:/x/bet1scn1-enhanced.flight.json",
            "--selftest --replay D:/x/f.flight.json",
            "--replay-check D:/x/f.flight.json",
            "--probe all bet1scn1",
            "--make-save TestCareer",
            "--prune-texture-caches 2 --remove",
            "--selftest-surfaces CEL",
            "--selftest-net-shell",
            "--mechs",
            "--record-standard-run D:/x/run.flight.json",
            "--compare bet1scn1",
        ];
        for line in lines {
            assert_eq!(check(&words(line)), Verdict::Go, "{line:?}");
        }
    }

    /// **Every flag single player reads stays its own**: no literal
    /// `"--word"` in the client's command-line code reads as a net word
    /// outside a net game (a new self-test named `--net...` or near
    /// `--connect` would fail here, not in a harness).
    #[test]
    fn no_single_player_flag_reads_as_a_net_word() {
        let sources = [include_str!("main.rs"), include_str!("probe.rs")];
        let mut flags: Vec<&str> = Vec::new();
        for source in sources {
            let mut rest = source;
            while let Some(at) = rest.find("\"--") {
                let after = &rest[at + 1..];
                let len = after[2..]
                    .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                    .map_or(after.len(), |l| l + 2);
                if after[len..].starts_with('"') && len > 2 {
                    flags.push(&after[..len]);
                }
                rest = &after[len..];
            }
        }
        assert!(flags.len() > 30, "{flags:?}");
        for flag in flags {
            if OPTIONS.iter().any(|(o, _)| *o == flag) {
                continue;
            }
            let line = vec![flag.to_owned()];
            assert_eq!(check(&line), Verdict::Go, "{flag}");
        }
    }

    /// **The owner's kind of typo is refused**, naming the word, in a net
    /// game and outside one.
    #[test]
    fn a_misspelled_net_argument_is_refused() {
        let refused = |line: &str| match check(&words(line)) {
            Verdict::Refused(e) => e,
            other => panic!("{line:?}: {other:?}"),
        };
        let e = refused("--connect 127.0.0.1:47100 --net-pasword mercs");
        assert_eq!(
            e,
            "--net-pasword: no such option (--net-password?) (--help lists the options)"
        );
        // A stray word, as PowerShell's -ClientExtra misquoted would give.
        let e = refused("--connect a:1 -ClientExtra --net-password mercs");
        assert!(e.contains("-ClientExtra: not an option"), "{e}");
        assert!(
            e.ends_with("(an option starts with --; --help lists them)"),
            "{e}"
        );
        // A flag given a value; an option that takes one given none.
        let e = refused("--connect a:1 --net-seek yes");
        assert!(
            e.contains("yes: not an option (--net-seek takes no value)"),
            "{e}"
        );
        let e = refused("--connect a:1 --net-password");
        assert!(e.contains("--net-password needs a value"), "{e}");
        let e = refused("--connect --name Hanson");
        assert!(e.contains("--connect needs a value"), "{e}");
        // --find's seconds are a number or nothing.
        let e = refused("--find soon");
        assert!(e.contains("soon: not an option"), "{e}");
        // A single-player word in a net game.
        let e = refused("--connect a:1 bet1scn1");
        assert!(e.contains("bet1scn1: not an option"), "{e}");
        // Every wrong word named, not the first.
        let e = refused("--connect a:1 --net-pasword x --net-seconds");
        assert!(e.contains("--net-pasword: no such option"), "{e}");
        assert!(e.contains("--net-seconds needs a value"), "{e}");
        // Outside a net game: a mistyped --connect, and net words without it.
        let e = refused("--conect 127.0.0.1:47100 --net-password mercs");
        assert_eq!(
            e,
            "--conect: no such option (--connect or --find?); --net-password: a net game's \
             option, without --connect or --find (--help lists the net game's options)"
        );
        assert!(refused("--fnd").contains("--fnd: no such option"));
        assert!(refused("--fingerprint 00ff").contains("without --connect"));
        assert!(refused("bet1scn1 --net-seek").contains("--net-seek: a net game's option"));
    }

    #[test]
    fn help_is_asked_for_anywhere() {
        assert_eq!(check(&words("--help")), Verdict::Help);
        assert_eq!(check(&words("--connect a:1 --help")), Verdict::Help);
        assert!(USAGE.contains("--net-password <password>"));
        // Every option is in the usage line.
        for (o, _) in OPTIONS {
            assert!(
                USAGE.contains(&format!("[{o}"))
                    || USAGE.contains(&format!("({o}"))
                    || USAGE.contains(&format!("| {o}")),
                "{o}"
            );
        }
    }
}
