//! **The server's status as one snapshot** (ADR 0154): the match, every
//! pilot and watcher, and the server's health, as the host last saw them.
//!
//! The host publishes a [`ServerStatus`] four times a second
//! ([`crate::host::HostHandle::status`]) and after each console command;
//! the full-screen console ([`crate::screen`]) draws it, the console's
//! `status` command prints [`ServerStatus::lines`], and a graphical server
//! reads the same snapshot. Nothing here draws or steps anything.

use std::net::SocketAddr;

use mercs_net::msg::Slot;

use crate::host::SecondStats;

/// **The server's status** at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerStatus {
    /// The server's name (`--name`).
    pub name: String,
    /// The map's id (`FRE2`), or the scene's (`bet1scn1`).
    pub map: String,
    /// A MercNet map's own name; empty for a scene.
    pub map_title: String,
    /// The rules' name (`enhanced`, `classic`, `custom`); empty if unnamed.
    pub rules: String,
    /// A team game (ADR 0142), else free for all.
    pub team_game: bool,
    /// The match's tick and its time, seconds.
    pub tick: u32,
    pub match_seconds: f64,
    /// The match is over.
    pub over: bool,
    /// Seconds since the server started.
    pub up_seconds: f64,
    /// A password is asked of every client.
    pub password: bool,
    /// Where the game listens, and the LAN discovery's port (none: off).
    pub address: Option<SocketAddr>,
    pub discovery_port: Option<u16>,
    /// **This machine's addresses a friend joins at** (ADR 0291,
    /// `crate::addresses::join_at`): the address bound when it is one, this
    /// machine's adapters' when it is every one; empty before the host's
    /// first status.
    pub join_at: Vec<SocketAddr>,
    /// The wire's protocol and the server's build.
    pub protocol: u16,
    pub build: String,
    pub pilot_slots: usize,
    /// Watcher places past the pilot slots.
    pub watcher_places: usize,
    /// The names of the identity keys banned (`bans.txt`'s), one a ban.
    pub banned: Vec<String>,
    /// **Every seated connection and every slot kept for a leaver**, by
    /// slot.
    pub people: Vec<Person>,
    /// Connections before their hello.
    pub waiting: usize,
    /// The last whole second's figures.
    pub health: SecondStats,
    /// **Connections completed since the start** (each QUIC handshake
    /// done), which a heartbeat's `reached` is read from (ADR 0157).
    pub connections: u64,
    /// **The server's place on the master's list** (ADR 0157).
    pub listing: Listing,
    /// **Whether internet players can reach it** (ADR 0160), once the
    /// listing has checked.
    pub reach: Option<crate::nat::Reach>,
}

/// **The server's place on the master's list** (`--master`, ADR 0157;
/// `crate::listing`).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Listing {
    /// Not listed (no `--master`, or the listing ended).
    #[default]
    Off,
    /// Registering at the master.
    Registering { master: String },
    /// Listed as `id`; the last heartbeat (or the registration) so many
    /// seconds ago.
    Listed {
        master: String,
        id: String,
        heartbeat_age_s: f64,
    },
    /// The last call failed: why (the listing tries again unless it says
    /// it gave up).
    Failed { master: String, error: String },
}

impl Listing {
    /// **The listing in a line**: `master off`, `master: registering at
    /// <url>`, `master: listed as <id>, heartbeat 12 s ago`, `master:
    /// <error>`. `short` cuts the id to eight digits (the console's pane).
    #[must_use]
    pub fn line(&self, short: bool) -> String {
        match self {
            Self::Off => "master off".to_owned(),
            Self::Registering { master } => format!("master: registering at {master}"),
            Self::Listed {
                id,
                heartbeat_age_s,
                ..
            } => {
                let id: String = if short {
                    id.chars().take(8).collect()
                } else {
                    id.clone()
                };
                format!("master: listed as {id}, heartbeat {heartbeat_age_s:.0} s ago")
            }
            Self::Failed { error, .. } => format!("master: {error}"),
        }
    }
}

/// A pilot or a watcher, or a pilot slot kept for one who left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Person {
    pub slot: Slot,
    pub name: String,
    /// The pilot slot flown; `None` for a watcher.
    pub pilot: Option<usize>,
    pub state: State,
    /// The identity key's short hash (`bans::short_key`).
    pub key: String,
    /// The Mech's configuration (`cat00std`); `None` for a watcher.
    pub mech: Option<String>,
    /// The squad in a team game (0: A, 1: B).
    pub team: Option<u8>,
    /// The connection's round trip, milliseconds, and its packets lost, per
    /// cent of those sent; `None` for a slot kept for a leaver.
    pub ping_ms: Option<u32>,
    pub loss_percent: Option<f64>,
    /// The HUD's kills line and the match's score (`ScoreLine`).
    pub kills: i32,
    pub score: i32,
    /// Seconds since the connection opened; zero for a kept slot.
    pub connected_seconds: f64,
}

/// Where a [`Person`] stands.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum State {
    /// Welcomed, building the match.
    Building,
    /// In the match.
    #[default]
    Playing,
    /// Left; the slot is kept for them so many seconds more.
    Kept(f64),
}

/// `seconds` as `h:mm:ss`.
#[must_use]
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// `seconds` as `m:ss`, or `h:mm:ss` past the hour.
#[must_use]
pub fn short_clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        clock(seconds)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A squad's letter (`A`, `B`), else its number.
#[must_use]
pub fn squad(team: u8) -> String {
    match team {
        0 => "A".to_owned(),
        1 => "B".to_owned(),
        n => n.to_string(),
    }
}

impl ServerStatus {
    /// Pilots seated (playing or building the match).
    #[must_use]
    pub fn pilots(&self) -> usize {
        self.people
            .iter()
            .filter(|p| p.pilot.is_some() && !matches!(p.state, State::Kept(_)))
            .count()
    }

    /// Watchers seated.
    #[must_use]
    pub fn watchers(&self) -> usize {
        self.people.iter().filter(|p| p.pilot.is_none()).count()
    }

    /// The names a console command may name, as typed: every person's.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.people.iter().map(|p| p.name.clone()).collect()
    }

    /// **Where friends join, in a line** (ADR 0291), once the host has said
    /// where it listens.
    #[must_use]
    pub fn join_line(&self) -> Option<String> {
        self.address
            .map(|address| crate::addresses::join_line(address, &self.join_at))
    }

    /// **The console's `status`** (ADR 0143): the match, its time, the
    /// seats, then a line per connection and per kept slot.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let pilots = self.pilots();
        let mut lines = vec![
            format!(
                "{} on {}{} ({}), the match at {} (tick {}{}), up {}",
                self.name,
                self.map,
                if self.map_title.is_empty() {
                    String::new()
                } else {
                    format!(", {}", self.map_title)
                },
                if self.rules.is_empty() {
                    "rules unnamed"
                } else {
                    self.rules.as_str()
                },
                clock(self.match_seconds),
                self.tick,
                if self.over { ", over" } else { "" },
                clock(self.up_seconds),
            ),
            format!(
                "{pilots} of {} pilot slot(s), {} watcher(s), {} ban(s){}",
                self.pilot_slots,
                self.watchers(),
                self.banned.len(),
                if self.password { ", a password" } else { "" }
            ),
        ];
        lines.extend(self.join_line());
        for p in self
            .people
            .iter()
            .filter(|p| !matches!(p.state, State::Kept(_)))
        {
            lines.push(format!(
                "  slot {:2}  {:<16}  {}  key {}  ping {}{}",
                p.slot,
                p.name,
                match p.pilot {
                    Some(n) => format!("pilot {n:2}"),
                    None => "watcher ".to_owned(),
                },
                p.key,
                p.ping_ms
                    .map_or_else(|| "-".to_owned(), |ms| format!("{ms} ms")),
                if p.state == State::Building {
                    "  (building the match)"
                } else {
                    ""
                }
            ));
        }
        for p in &self.people {
            if let State::Kept(left) = p.state {
                lines.push(format!(
                    "  slot {:2}  {:<16}  left: kept for them {left:.0} s more  key {}",
                    p.slot, p.name, p.key
                ));
            }
        }
        if self.waiting > 0 {
            lines.push(format!(
                "  {} connection(s) before their hello",
                self.waiting
            ));
        }
        if self.listing != Listing::Off {
            lines.push(self.listing.line(false));
        }
        if let Some(reach) = &self.reach {
            lines.push(reach.line());
            lines.extend(reach.check_line());
            lines.extend(reach.advice());
            lines.extend(reach.mapping_line());
        }
        lines
    }
}

/// **How a said line reads** in the console's log pane: its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// A join, a rejoin.
    Good,
    /// A leave, a kick, a ban, a slot kept or freed, a silence.
    Notice,
    /// A refusal, a connection closed by the server, the limits, a command
    /// the console does not know, a failure.
    Warn,
    /// A line typed at the console.
    Typed,
}

/// **The tone of a said line**, by its words (the host's lines,
/// `crate::host`); a graphical server colours its log the same way.
/// The end's line per client (`launch::report_lines`: `... refused None:
/// ...`) is plain, a record and not a refusal (the server window shows the
/// end's lines in its log, ADR 0159).
#[must_use]
pub fn tone(line: &str) -> Tone {
    let has = |words: &[&str]| words.iter().any(|w| line.contains(w));
    if line.starts_with("> ") {
        Tone::Typed
    } else if line.starts_with("mercs-server: client ") {
        Tone::Plain
    } else if has(&[
        "refused",
        "closed connection",
        "limits:",
        "the console knows",
        "nobody here is",
        "no ban names",
        "the ban list:",
        "error",
        "failed",
        "did not",
    ]) {
        Tone::Warn
    } else if has(&[
        " left",
        "kicked",
        "banned",
        "unbanned",
        "kept for",
        " silent at",
        "ending the match",
        "stopping",
        "the match ended",
    ]) {
        Tone::Notice
    } else if has(&[
        " joined as ",
        " rejoins ",
        " connects again",
        "listening on",
    ]) {
        Tone::Good
    } else {
        Tone::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(slot: Slot, name: &str, pilot: Option<usize>, state: State) -> Person {
        Person {
            slot,
            name: name.to_owned(),
            pilot,
            state,
            key: "1a2b3c4d".to_owned(),
            ping_ms: (!matches!(state, State::Kept(_))).then_some(12),
            ..Person::default()
        }
    }

    #[test]
    fn the_status_command_reads_as_it_did() {
        let status = ServerStatus {
            name: "Status test".to_owned(),
            map: "bet1scn1".to_owned(),
            rules: "enhanced".to_owned(),
            tick: 182,
            match_seconds: 1.0,
            up_seconds: 3_725.0,
            pilot_slots: 2,
            banned: vec!["Griefer".to_owned()],
            password: true,
            people: vec![
                person(0, "Ann", Some(0), State::Playing),
                person(1, "Gone", Some(1), State::Kept(41.6)),
                person(2, "Eye", None, State::Building),
            ],
            waiting: 1,
            ..ServerStatus::default()
        };
        let lines = status.lines();
        assert_eq!(
            lines[0],
            "Status test on bet1scn1 (enhanced), the match at 0:00:01 (tick 182), up 1:02:05"
        );
        assert_eq!(
            lines[1],
            "1 of 2 pilot slot(s), 1 watcher(s), 1 ban(s), a password"
        );
        assert_eq!(
            lines[2],
            "  slot  0  Ann               pilot  0  key 1a2b3c4d  ping 12 ms"
        );
        assert_eq!(
            lines[3],
            "  slot  2  Eye               watcher   key 1a2b3c4d  ping 12 ms  (building the match)"
        );
        assert_eq!(
            lines[4],
            "  slot  1  Gone              left: kept for them 42 s more  key 1a2b3c4d"
        );
        assert_eq!(lines[5], "  1 connection(s) before their hello");
        assert_eq!(lines.len(), 6, "no listing line when not listed");
        assert_eq!(status.names(), ["Ann", "Gone", "Eye"]);
    }

    #[test]
    fn the_status_command_says_the_listing() {
        let listed = |listing| ServerStatus {
            name: "Listed".to_owned(),
            map: "FRE2".to_owned(),
            listing,
            ..ServerStatus::default()
        };
        let id = "0fc53593afd465662a47f3af21ebba35".to_owned();
        let s = listed(Listing::Listed {
            master: "http://127.0.0.1:8787".into(),
            id: id.clone(),
            heartbeat_age_s: 12.4,
        });
        assert_eq!(
            s.lines().last().unwrap(),
            "master: listed as 0fc53593afd465662a47f3af21ebba35, heartbeat 12 s ago"
        );
        assert_eq!(
            s.listing.line(true),
            "master: listed as 0fc53593, heartbeat 12 s ago"
        );
        let s = listed(Listing::Registering {
            master: "http://127.0.0.1:8787".into(),
        });
        assert_eq!(
            s.lines().last().unwrap(),
            "master: registering at http://127.0.0.1:8787"
        );
        let s = listed(Listing::Failed {
            master: "m".into(),
            error: "registering: no connection".into(),
        });
        assert_eq!(
            s.lines().last().unwrap(),
            "master: registering: no connection"
        );
        assert_eq!(Listing::Off.line(true), "master off");
    }

    /// **Where friends join** (ADR 0291): this machine's addresses when the
    /// server listens on every one, the loopback's own words when it was
    /// asked for, nothing before the host's first status.
    #[test]
    fn the_status_says_where_friends_join() {
        let at = |address: &str, join_at: &[&str]| ServerStatus {
            name: "Joins".to_owned(),
            map: "FRE2".to_owned(),
            address: Some(address.parse().unwrap()),
            join_at: join_at.iter().map(|a| a.parse().unwrap()).collect(),
            ..ServerStatus::default()
        };
        let every = at("0.0.0.0:47100", &["192.168.7.32:47100", "25.4.5.6:47100"]);
        assert_eq!(
            every.join_line().as_deref(),
            Some("join at 192.168.7.32:47100 or 25.4.5.6:47100")
        );
        assert_eq!(
            every.lines()[2],
            "join at 192.168.7.32:47100 or 25.4.5.6:47100",
            "the console's status says it under the seats"
        );
        assert_eq!(
            at("0.0.0.0:47100", &[]).join_line().as_deref(),
            Some("bound to every address, but none of this machine's was found to give a friend")
        );
        assert_eq!(
            at("127.0.0.1:47100", &["127.0.0.1:47100"])
                .join_line()
                .as_deref(),
            Some("join at 127.0.0.1:47100: this machine alone (bound to the loopback)")
        );
        assert_eq!(
            at("192.168.7.32:47100", &["192.168.7.32:47100"])
                .join_line()
                .as_deref(),
            Some("join at 192.168.7.32:47100")
        );
        assert_eq!(ServerStatus::default().join_line(), None);
    }

    #[test]
    fn the_hosts_lines_take_their_tones() {
        for (line, tone_is) in [
            (
                "server: Bot2 joined as pilot 1 (slot 1, connection 3)",
                Tone::Good,
            ),
            ("server: refused connection 4: banned Bot3", Tone::Warn),
            ("server: closed connection 5: no hello in time", Tone::Warn),
            ("server: kicked Bot2 (slot 1, connection 3)", Tone::Notice),
            ("server: banned Bot3 (key 1a2b3c4d)", Tone::Notice),
            (
                "server: Bot1 left (slot 0) at tick 9: their Mech destroyed with no attacker",
                Tone::Notice,
            ),
            (
                "mercs-server: frob: the console knows end, quit",
                Tone::Warn,
            ),
            ("server: nobody here is Zed", Tone::Warn),
            ("> kick Bot2", Tone::Typed),
            ("server: scores: Bot1 2, Bot2 0", Tone::Plain),
            (
                "mercs-server: client 2 \"Bot2\" slot Some(1) pilot Some(1) refused None: 1805 snapshots",
                Tone::Plain,
            ),
        ] {
            assert_eq!(tone(line), tone_is, "{line}");
        }
    }

    #[test]
    fn clocks_read_short_and_long() {
        assert_eq!(short_clock(65.4), "1:05");
        assert_eq!(short_clock(3_725.0), "1:02:05");
        assert_eq!(clock(59.9), "0:00:59");
        assert_eq!(squad(0), "A");
        assert_eq!(squad(1), "B");
        assert_eq!(squad(4), "4");
    }
}
