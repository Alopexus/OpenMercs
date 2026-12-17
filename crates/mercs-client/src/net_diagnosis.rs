//! **Why a join failed, as a thing a program can read** (tester feedback
//! item 22): the step it failed at, what is known, and what the player can
//! usefully do next.
//!
//! A [`Notice`](crate::net_notice::Notice) is words. Beside its words each
//! failure now carries a [`Diagnosis`]: a [`Phase`] and a [`Reason`], set
//! where the failure is detected and never read back out of a sentence.
//! The MULTIPLAYER page, the standalone notice window and the console all
//! say the same diagnosis because all three print this module's text.
//!
//! **What it claims.** Only what the attempt itself showed. A connection
//! that got no reply says so and stops: a stopped server, a wrong address,
//! a closed port and a firewall look the same from here, and the advice
//! names the things worth checking without picking one.
//!
//! **What it never does.** It scans nothing, changes no setting, forgets no
//! certificate and sends nothing anywhere. The one thing it can do on
//! request is try the selected game's own address once more
//! ([`crate::net_shell::Page::start_recheck`]).
//!
//! **The summary is safe to paste** ([`Diagnosis::summary`]): the build,
//! the step, the time it took, the reason's code and the advice. It is made
//! from this module's own fixed words, so it cannot carry an address, a
//! name, a password, a proof, a key or a path, and a test holds it to that.

use std::time::Duration;

use mercs_net::msg::RefuseReason;

/// The step of a join a failure belongs to, in the order a join takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Reading the address typed, or resolving its host.
    Address,
    /// Looking for a game on the local network (`--find`).
    Finding,
    /// Opening the connection to the server.
    Connecting,
    /// Checking the server's certificate against the one on record.
    Certificate,
    /// Checking this client's own content against what the match needs.
    Content,
    /// The server's answer to the join.
    Handshake,
    /// Working out the seat the server gave.
    Seat,
    /// Reviewing the offered seat, the connection held.
    Review,
    /// In the match.
    Match,
}

impl Phase {
    /// The step as a code, for the summary and the console.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Finding => "finding",
            Self::Connecting => "connecting",
            Self::Certificate => "certificate",
            Self::Content => "content",
            Self::Handshake => "handshake",
            Self::Seat => "seat",
            Self::Review => "seat-review",
            Self::Match => "match",
        }
    }

    /// The step as the player reads it.
    pub(crate) fn said(self) -> &'static str {
        match self {
            Self::Address => "Reading the server's address",
            Self::Finding => "Looking for a game on the local network",
            Self::Connecting => "Reaching the server",
            Self::Certificate => "Checking the server's certificate",
            Self::Content => "Checking this game's files against the match",
            Self::Handshake => "Asking the server for a seat",
            Self::Seat => "Taking the seat the server gave",
            Self::Review => "Reviewing the offered seat",
            Self::Match => "Playing the match",
        }
    }
}

/// How a connection that was open ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lost {
    /// Nothing heard for the idle timeout.
    Silent,
    /// The server closed it and said why.
    Closed,
    /// The server no longer knew the connection.
    Reset,
    Other,
}

impl Lost {
    /// From the transport's reason (`timed out`, `closed by peer: ...`,
    /// `reset by peer`).
    pub(crate) fn of(reason: &str) -> Self {
        if reason == "timed out" {
            Self::Silent
        } else if reason.starts_with("closed by peer") {
            Self::Closed
        } else if reason == "reset by peer" {
            Self::Reset
        } else {
            Self::Other
        }
    }
}

/// Why, as a code. Each is set where the failure is detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The address does not read as a host and port, or its host has no
    /// address.
    BadAddress,
    /// No game answered on the local network in the time given.
    NoGameFound,
    /// Nothing answered at the address. The cause is not known.
    NoReply,
    /// The server presented a certificate other than the one this client
    /// recorded for its address.
    CertificateChanged,
    /// The server's certificate is not the one its listing names.
    CertificateNotListed,
    /// This client's ADDONS profile could not be read or is not valid.
    Addons,
    /// This client's content cannot play this match (an add-on, a
    /// capability the match needs).
    ContentMismatch,
    /// The server refused the join, and said which rule.
    Refused(RefuseReason),
    /// The server took the connection and did not answer the join.
    NoWelcome,
    /// Every pilot seat is taken.
    NoFreeSeat,
    /// The map the match is on is not this client's copy.
    MapDiffers,
    /// The match's remade sheets are not held here as the server holds
    /// them.
    PackagesDiffer,
    /// The seat the server gave could not be worked out or built here.
    SeatUnavailable,
    /// The connection was open and ended.
    Lost(Lost),
    /// Nothing more specific is known.
    Unknown,
}

impl Reason {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::BadAddress => "bad-address",
            Self::NoGameFound => "no-game-found",
            Self::NoReply => "no-reply",
            Self::CertificateChanged => "certificate-changed",
            Self::CertificateNotListed => "certificate-not-listed",
            Self::Addons => "addons-profile",
            Self::ContentMismatch => "content-mismatch",
            Self::Refused(RefuseReason::Protocol) => "refused-protocol",
            Self::Refused(RefuseReason::Build) => "refused-build",
            Self::Refused(RefuseReason::Archive) => "refused-archive",
            Self::Refused(RefuseReason::Map) => "refused-map",
            Self::Refused(RefuseReason::Packages) => "refused-packages",
            Self::Refused(RefuseReason::Full) => "refused-full",
            Self::Refused(RefuseReason::BadName) => "refused-callsign",
            Self::Refused(RefuseReason::Identity) => "refused-identity",
            Self::Refused(RefuseReason::Password) => "refused-password",
            Self::Refused(RefuseReason::Banned) => "refused-banned",
            Self::Refused(RefuseReason::Design) => "refused-design",
            Self::NoWelcome => "no-welcome",
            Self::NoFreeSeat => "no-free-seat",
            Self::MapDiffers => "map-differs",
            Self::PackagesDiffer => "packages-differ",
            Self::SeatUnavailable => "seat-unavailable",
            Self::Lost(Lost::Silent) => "lost-silent",
            Self::Lost(Lost::Closed) => "lost-closed",
            Self::Lost(Lost::Reset) => "lost-reset",
            Self::Lost(Lost::Other) => "lost",
            Self::Unknown => "unknown",
        }
    }

    /// What is known, and no more than that.
    pub(crate) fn known(self) -> &'static str {
        match self {
            Self::BadAddress => {
                "The address could not be read as a host and a port, or its host name has no address."
            }
            Self::NoGameFound => "No game answered on the local network in the time given.",
            Self::NoReply => {
                "Nothing answered at the address. The attempt cannot tell why: a server that is not running, another address or port, and a firewall or router that drops the game's traffic all look the same from here."
            }
            Self::CertificateChanged => {
                "The server answered with a certificate other than the one this game recorded for that address. It may have been reinstalled, or it may not be the same server."
            }
            Self::CertificateNotListed => {
                "The server answered with a certificate other than the one its listing names."
            }
            Self::Addons => "This game's ADDONS profile could not be read as it stands.",
            Self::ContentMismatch => {
                "This game's content cannot play this match as it is set up here."
            }
            Self::Refused(reason) => reason.explain(),
            Self::NoWelcome => {
                "The server accepted the connection and did not answer the request for a seat within 10 seconds."
            }
            Self::NoFreeSeat => "Every pilot seat in the match is taken.",
            Self::MapDiffers => "Your copy of the match's map is not the server's.",
            Self::PackagesDiffer => {
                "The match uses remade sheets that this game does not hold as the server does."
            }
            Self::SeatUnavailable => {
                "The server gave a seat this game could not take up as offered."
            }
            Self::Lost(Lost::Silent) => {
                "The connection was open and the server stopped answering. It may have stopped, or the network between you failed."
            }
            Self::Lost(Lost::Closed) => "The server closed the connection.",
            Self::Lost(Lost::Reset) => {
                "The server no longer knew the connection. It may have restarted."
            }
            Self::Lost(Lost::Other) => "The connection was open and ended.",
            Self::Unknown => "The join failed, and the attempt recorded no more specific cause.",
        }
    }
}

/// One failed join, diagnosed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Diagnosis {
    pub phase: Phase,
    pub reason: Reason,
    /// How long the attempt had run when it failed, where it was timed.
    pub elapsed: Option<Duration>,
}

impl Diagnosis {
    pub(crate) fn new(phase: Phase, reason: Reason) -> Self {
        Self {
            phase,
            reason,
            elapsed: None,
        }
    }

    #[must_use]
    pub(crate) fn after(mut self, elapsed: Duration) -> Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// `connecting/no-reply`.
    pub(crate) fn code(&self) -> String {
        format!("{}/{}", self.phase.code(), self.reason.code())
    }

    /// **What the player can usefully do next**, most likely first. `shell`
    /// is the MULTIPLAYER page (a field to type in) and not the command
    /// line (a flag to pass).
    pub(crate) fn advice(&self, shell: bool) -> Vec<&'static str> {
        match self.reason {
            Reason::BadAddress => vec![
                "Correct the host or the port, then retry. A full address is a host name or an IP address, a colon and the port.",
            ],
            Reason::NoGameFound => vec![
                "Check that the host's game is running and on the same local network.",
                "Or ask the host for its address and port and enter them.",
            ],
            Reason::NoReply => vec![
                "Check with the host that the server is running.",
                "Confirm the address and the game's port with the host.",
                "If both are right, the host's firewall or router may not be letting the game's port (UDP) through. That is the host's to check.",
            ],
            Reason::CertificateChanged => vec![
                "Do not accept it on trust. Ask the host for the fingerprint their server prints and compare it.",
                "Only once it matches: start the game once with --net-forget-certificate and that address, which records the new certificate. Nothing here does that for you.",
            ],
            Reason::CertificateNotListed => vec![
                "Refresh the server list and pick the game again.",
                "If it happens again, tell the host: the listing and the server disagree.",
            ],
            Reason::Addons => vec!["Open ADDONS from the launcher and check the active profile."],
            Reason::ContentMismatch => vec![
                "Compare your active ADDONS profile with the host's. Both need the same add-ons for this match.",
            ],
            Reason::Refused(RefuseReason::Protocol | RefuseReason::Build) => vec![
                "Both computers must run OpenMercs built from the same commit. The build is on the title screen and in About.",
                "Update whichever is older, then retry.",
            ],
            Reason::Refused(RefuseReason::Archive) => vec![
                "Both need the same MW2.PRJ. Play from a copy of the host's game files (the 8-bit and 16-bit editions differ).",
            ],
            Reason::Refused(RefuseReason::Map) | Reason::MapDiffers => vec![
                "Copy the host's map file into the Missions folder beside your MW2.PRJ, then retry.",
                "Check your active ADDONS profile against the host's as well.",
            ],
            Reason::Refused(RefuseReason::Packages) | Reason::PackagesDiffer => vec![
                "Use the host's remade packages folder, or ask the host to start the server without its packages.",
            ],
            Reason::Refused(RefuseReason::Full) | Reason::NoFreeSeat => {
                vec!["Retry when a seat is free. Nothing is wrong with your connection."]
            }
            Reason::Refused(RefuseReason::BadName) => vec![if shell {
                "Choose another callsign in the Callsign field, then retry."
            } else {
                "Start the game with --name and another name."
            }],
            Reason::Refused(RefuseReason::Password) => vec![if shell {
                "Type the host's password in the Password field, then retry."
            } else {
                "Start the game with --net-password and the host's password."
            }],
            Reason::Refused(RefuseReason::Identity) => {
                vec!["Retry. If it is refused again, restart the game and try once more."]
            }
            Reason::Refused(RefuseReason::Banned) => {
                vec!["The host has barred this pilot from the server. Only the host can lift that."]
            }
            Reason::Refused(RefuseReason::Design) => vec![
                "Fly the design's base configuration, choose another Mech, or edit the design in the Mechlab until it keeps the lab's rules.",
            ],
            Reason::NoWelcome => vec![
                "Retry: the server may have been busy starting or ending a match.",
                "If it repeats, ask the host whether the server is still running its match.",
            ],
            Reason::SeatUnavailable => vec!["Retry to be offered a seat again and review it."],
            Reason::Lost(_) => match self.phase {
                Phase::Review => vec![
                    "The seat you were shown has been released. Retry to connect again and be offered a seat afresh.",
                ],
                Phase::Match => vec![
                    "Retry to connect again. The server keeps a pilot's place for a short while, and otherwise offers a seat afresh.",
                    "If it does not answer, check with the host that the server is still running.",
                ],
                _ => vec![
                    "Retry. If it does not answer, check with the host that the server is still running.",
                ],
            },
            Reason::Unknown => {
                vec!["Retry. If it fails the same way, the console's last lines say more."]
            }
        }
    }

    /// Whether trying the same join again can change the answer without the
    /// player changing something first.
    pub(crate) fn retry_may_help(&self) -> bool {
        !matches!(
            self.reason,
            Reason::BadAddress
                | Reason::CertificateChanged
                | Reason::Addons
                | Reason::ContentMismatch
                | Reason::MapDiffers
                | Reason::PackagesDiffer
                | Reason::Refused(
                    RefuseReason::Protocol
                        | RefuseReason::Build
                        | RefuseReason::Archive
                        | RefuseReason::Map
                        | RefuseReason::Packages
                        | RefuseReason::BadName
                        | RefuseReason::Password
                        | RefuseReason::Banned
                        | RefuseReason::Design
                )
        )
    }

    /// Whether asking the selected address once more can add anything: only
    /// where the question is whether the server answers at all.
    pub(crate) fn recheck_offered(&self) -> bool {
        matches!(
            self.reason,
            Reason::NoReply | Reason::NoWelcome | Reason::Lost(_) | Reason::Unknown
        )
    }

    /// **A summary safe to paste to the host or a forum**: this build, the
    /// step, the time, the reason and the advice, all in this module's own
    /// words. No address, name, password, proof, key or path can be in it,
    /// because nothing the attempt was given is copied into it.
    pub(crate) fn summary(&self, build: &str, shell: bool) -> String {
        // The build id is this binary's own stamp (a commit, or
        // `unknown`); held to its expected alphabet all the same.
        let build: String = build
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(40)
            .collect();
        let mut text = String::from("OpenMercs connection summary\n");
        text.push_str(&format!("Build: {build}\n"));
        text.push_str(&format!(
            "Step: {} ({})\n",
            self.phase.said(),
            self.phase.code()
        ));
        if let Some(elapsed) = self.elapsed {
            text.push_str(&format!("Elapsed: {:.1} s\n", elapsed.as_secs_f64()));
        }
        text.push_str(&format!("Reason: {}\n", self.code()));
        text.push_str(&format!("Known: {}\n", self.reason.known()));
        text.push_str("Suggested:\n");
        for line in self.advice(shell) {
            text.push_str(&format!("- {line}\n"));
        }
        text.push_str("Addresses, names, passwords and keys are left out of this summary.\n");
        text
    }
}

/// What asking the selected address once more found
/// ([`crate::net_shell::Page::start_recheck`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recheck {
    /// The server answered: the connection opened, in this long, and was
    /// closed again at once. No seat was asked for.
    Answered(Duration),
    /// It answered with a certificate other than the one on record.
    CertificateDiffers,
    /// Nothing answered within the check's limit. The cause is not known.
    NoReply,
    /// The address could not be read.
    BadAddress,
}

impl Recheck {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Answered(_) => "answered",
            Self::CertificateDiffers => "certificate-differs",
            Self::NoReply => "no-reply",
            Self::BadAddress => "bad-address",
        }
    }

    /// The check's result as the player reads it.
    pub(crate) fn said(self) -> String {
        match self {
            Self::Answered(took) => format!(
                "The server answers now (in {:.0} ms). Retry the join.",
                took.as_secs_f64() * 1000.0
            ),
            Self::CertificateDiffers => {
                "The server answers, with a certificate other than the one on record. Check it with the host before joining."
                    .to_owned()
            }
            Self::NoReply => {
                "Still no answer at that address. The check cannot tell why.".to_owned()
            }
            Self::BadAddress => "The address still cannot be read.".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every() -> Vec<Diagnosis> {
        let mut reasons = vec![
            Reason::BadAddress,
            Reason::NoGameFound,
            Reason::NoReply,
            Reason::CertificateChanged,
            Reason::CertificateNotListed,
            Reason::Addons,
            Reason::ContentMismatch,
            Reason::NoWelcome,
            Reason::NoFreeSeat,
            Reason::MapDiffers,
            Reason::PackagesDiffer,
            Reason::SeatUnavailable,
            Reason::Lost(Lost::Silent),
            Reason::Lost(Lost::Closed),
            Reason::Lost(Lost::Reset),
            Reason::Lost(Lost::Other),
            Reason::Unknown,
        ];
        for refused in [
            RefuseReason::Protocol,
            RefuseReason::Build,
            RefuseReason::Archive,
            RefuseReason::Map,
            RefuseReason::Packages,
            RefuseReason::Full,
            RefuseReason::BadName,
            RefuseReason::Identity,
            RefuseReason::Password,
            RefuseReason::Banned,
            RefuseReason::Design,
        ] {
            reasons.push(Reason::Refused(refused));
        }
        let phases = [
            Phase::Address,
            Phase::Finding,
            Phase::Connecting,
            Phase::Certificate,
            Phase::Content,
            Phase::Handshake,
            Phase::Seat,
            Phase::Review,
            Phase::Match,
        ];
        reasons
            .into_iter()
            .flat_map(|reason| phases.map(|phase| Diagnosis::new(phase, reason)))
            .collect()
    }

    /// Every reason has a code of its own, something known and something to
    /// do, on the page and on the command line.
    #[test]
    fn every_reason_has_a_code_what_is_known_and_a_next_step() {
        let mut codes = std::collections::BTreeSet::new();
        for diagnosis in every() {
            assert!(!diagnosis.reason.known().is_empty());
            for shell in [true, false] {
                let advice = diagnosis.advice(shell);
                assert!(!advice.is_empty(), "{diagnosis:?}");
                assert!(advice.iter().all(|line| line.ends_with('.')), "{advice:?}");
            }
            codes.insert(diagnosis.reason.code());
            assert_eq!(
                diagnosis.code(),
                format!("{}/{}", diagnosis.phase.code(), diagnosis.reason.code())
            );
        }
        assert_eq!(codes.len(), 28, "a code a reason: {codes:?}");
    }

    /// **A timeout asserts no cause**: what is known says the attempt
    /// cannot tell, and the advice names what to check without saying which
    /// it is.
    #[test]
    fn no_reply_names_what_to_check_and_asserts_no_cause() {
        let diagnosis = Diagnosis::new(Phase::Connecting, Reason::NoReply);
        let known = diagnosis.reason.known();
        assert!(known.contains("cannot tell why"), "{known}");
        let advice = diagnosis.advice(true).join(" ");
        assert!(advice.contains("server is running"));
        assert!(advice.contains("address") && advice.contains("port"));
        assert!(
            advice.contains("may not be"),
            "a firewall is a maybe: {advice}"
        );
        for certain in [
            "is blocked",
            "is blocking",
            "is down",
            "is offline",
            "your firewall",
        ] {
            assert!(
                !known.contains(certain) && !advice.contains(certain),
                "{certain}"
            );
        }
        assert!(diagnosis.retry_may_help() && diagnosis.recheck_offered());
    }

    /// The plan's table, row by row: each failure's advice says what its
    /// row asks for.
    #[test]
    fn each_failure_gives_the_advice_its_row_asks_for() {
        let said = |phase, reason| Diagnosis::new(phase, reason).advice(true).join(" ");
        let bad = said(Phase::Address, Reason::BadAddress);
        assert!(bad.contains("Correct the host or the port"), "{bad}");
        let changed = said(Phase::Certificate, Reason::CertificateChanged);
        assert!(
            changed.contains("Ask the host for the fingerprint"),
            "{changed}"
        );
        assert!(
            changed.starts_with("Do not accept it on trust"),
            "{changed}"
        );
        for (reason, names) in [
            (RefuseReason::Build, "same commit"),
            (RefuseReason::Protocol, "same commit"),
            (RefuseReason::Archive, "MW2.PRJ"),
            (RefuseReason::Map, "Missions folder"),
            (RefuseReason::Packages, "packages"),
            (RefuseReason::Password, "Password field"),
            (RefuseReason::BadName, "Callsign field"),
            (RefuseReason::Full, "when a seat is free"),
            (RefuseReason::Banned, "Only the host"),
        ] {
            let advice = said(Phase::Handshake, Reason::Refused(reason));
            assert!(advice.contains(names), "{reason:?}: {advice}");
        }
        // The command line names its flags where the page names its fields.
        let flags = Diagnosis::new(Phase::Handshake, Reason::Refused(RefuseReason::Password))
            .advice(false)
            .join(" ");
        assert!(flags.contains("--net-password"), "{flags}");
        // A connection lost while the seat was on review, and in a match.
        let review = said(Phase::Review, Reason::Lost(Lost::Silent));
        assert!(
            review.contains("released") && review.contains("offered a seat afresh"),
            "{review}"
        );
        let playing = said(Phase::Match, Reason::Lost(Lost::Closed));
        assert!(playing.contains("connect again"), "{playing}");
        // What a retry cannot change on its own is said to need a change.
        for fixed in [
            Reason::BadAddress,
            Reason::CertificateChanged,
            Reason::Refused(RefuseReason::Build),
            Reason::Refused(RefuseReason::Password),
            Reason::MapDiffers,
        ] {
            assert!(
                !Diagnosis::new(Phase::Handshake, fixed).retry_may_help(),
                "{fixed:?}"
            );
        }
        for open in [
            Reason::NoReply,
            Reason::NoWelcome,
            Reason::Refused(RefuseReason::Full),
            Reason::Lost(Lost::Reset),
        ] {
            assert!(
                Diagnosis::new(Phase::Handshake, open).retry_may_help(),
                "{open:?}"
            );
        }
    }

    /// **The summary carries nothing it was not built from**: every reason
    /// at every phase, on both surfaces, has the build, the step, the code
    /// and the advice, and no address, path, key, proof or word a player
    /// typed. The build stamp is the one input, and it is cut to its
    /// alphabet.
    #[test]
    fn the_summary_is_redacted_whatever_the_failure() {
        let digits = |text: &str| {
            // Four dotted numbers: an IPv4 address.
            text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .any(|run| run.split('.').filter(|p| !p.is_empty()).count() >= 4)
        };
        for diagnosis in every() {
            for shell in [true, false] {
                let summary = diagnosis
                    .after(Duration::from_millis(10_250))
                    .summary("1f343bc17d", shell);
                assert!(summary.starts_with("OpenMercs connection summary\n"));
                assert!(summary.contains("Build: 1f343bc17d\n"));
                assert!(summary.contains(&format!("Reason: {}\n", diagnosis.code())));
                assert!(
                    summary.contains("Elapsed: 10.2 s\n") || summary.contains("Elapsed: 10.3 s\n")
                );
                assert!(summary.contains(diagnosis.phase.said()));
                for line in diagnosis.advice(shell) {
                    assert!(summary.contains(line));
                }
                assert!(!digits(&summary), "an address: {summary}");
                for leak in [
                    "\\",
                    ":/",
                    "@",
                    "[::",
                    "hunter2",
                    "Natasha",
                    "pilot.key",
                    "Users",
                ] {
                    assert!(!summary.contains(leak), "{leak} in {summary}");
                }
                // Nothing in it is longer than a sentence's word: no key,
                // fingerprint or proof in hex.
                assert!(
                    summary
                        .split(|c: char| !c.is_ascii_hexdigit())
                        .all(|run| run.len() < 16),
                    "a long hex run in {summary}"
                );
            }
        }
        // A build stamp that is not one is cut to its alphabet and length:
        // no separator survives to make an address or a path of it.
        let hostile = Diagnosis::new(Phase::Connecting, Reason::NoReply).summary(
            "C:\\Users\\Natasha\\key 192.168.1.20:4650 hunter2@host",
            true,
        );
        let build = hostile
            .lines()
            .nth(1)
            .and_then(|line| line.strip_prefix("Build: "))
            .expect("the build line");
        assert!(build.len() <= 40, "{build}");
        assert!(
            build.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{build}"
        );
        assert!(!digits(&hostile), "{hostile}");
    }

    #[test]
    fn a_lost_connection_is_classed_by_the_transports_reason() {
        assert_eq!(Lost::of("timed out"), Lost::Silent);
        assert_eq!(
            Lost::of("closed by peer: the match ended (code 0)"),
            Lost::Closed
        );
        assert_eq!(Lost::of("reset by peer"), Lost::Reset);
        assert_eq!(Lost::of("something else"), Lost::Other);
    }

    #[test]
    fn a_recheck_says_what_it_found_and_no_more() {
        assert!(
            Recheck::Answered(Duration::from_millis(42))
                .said()
                .contains("42 ms")
        );
        let none = Recheck::NoReply.said();
        assert!(none.contains("cannot tell why"), "{none}");
        assert!(
            Recheck::CertificateDiffers
                .said()
                .contains("Check it with the host")
        );
        let codes: std::collections::BTreeSet<_> = [
            Recheck::Answered(Duration::ZERO),
            Recheck::CertificateDiffers,
            Recheck::NoReply,
            Recheck::BadAddress,
        ]
        .map(Recheck::code)
        .into_iter()
        .collect();
        assert_eq!(codes.len(), 4);
    }
}
