//! **The MULTIPLAYER page's internet list, favourites and recent servers**
//! (ADR 0158): the games the master server lists, beside the LAN's
//! (`net_shell`), and the servers kept for joining again without it.
//!
//! The master's list is fetched on a thread of its own ([`Internet`]): the
//! page asks, draws its progress and never waits on the network. It asks
//! when one of the lists that need the master is shown (the internet's,
//! the favourites', the recent servers'): on first showing it, on a
//! REFRESH, on a filter changed, and at adaptive intervals while it is
//! shown; never twice within [`REFRESH_FLOOR`] (the protocol's floor,
//! `tools/master-server/PROTOCOL.md`, *What the game's side needs to
//! do*); and nothing while no such list is shown or the page is closed
//! (ADR 0141's rule for the LAN).
//!
//! The rows, the filters and the order are this module's own
//! ([`Listed`], [`Filters`], [`Sort`]); where they come from is a
//! [`Source`], which a test fakes.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The master is never asked twice within this (its list is cached 5 s).
pub(crate) const REFRESH_FLOOR: Duration = Duration::from_secs(5);
/// While a list that needs the master is shown, it is asked again this
/// often (a server's heartbeat is every 30 s; its pilots change between).
pub(crate) const REFRESH_EVERY: Duration = Duration::from_secs(15);
/// The recent servers kept: the last ten joined.
pub(crate) const RECENT: usize = 10;

/// The master's address this client asks: `mercs_master`'s (the default
/// `https://master.openmercs.com`, the lever `MERCS_MASTER_URL`), which
/// the dedicated server lists itself with too.
pub(crate) fn master_url() -> String {
    mercs_master::master_url()
}

/// **How old an answer is, as the page says it** (beside REFRESH): "just
/// now", then seconds, then minutes. The page's frames between inputs
/// (`net_shell::Page::wants_frame`) come when this reads differently.
pub(crate) fn age(now: Instant, at: Instant) -> String {
    let s = now.saturating_duration_since(at).as_secs();
    if s < 2 {
        "just now".to_owned()
    } else if s < 120 {
        format!("{s} s ago")
    } else {
        format!("{} min ago", s / 60)
    }
}

/// The master's address as the page says it: its host, without the
/// scheme.
pub(crate) fn master_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

/// **The version a listing must carry for this build to join it**:
/// `mercs_master`'s, the one string a server registers with and a browser
/// compares (the build and the protocol, ADR 0157).
pub(crate) fn listing_version() -> String {
    mercs_master::listing_version()
}

/// The modes a filter steps through before any list has come: the two a
/// server registers with.
pub(crate) const MODES: [&str; 3] = [
    mercs_master::protocol::MODE_FREE_FOR_ALL,
    mercs_master::protocol::MODE_TEAM,
    mercs_master::protocol::MODE_COOP,
];

/// One game the master lists, as the page reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// The master's id for the entry (new at each registration).
    pub id: String,
    pub name: String,
    /// Where to connect, ready for `--connect` (IPv6 in brackets).
    pub endpoint: String,
    pub mode: String,
    pub map: String,
    pub slots: u8,
    pub players: u8,
    /// The rules preset (`classic`, `enhanced`).
    pub rules: String,
    /// What it was built as ([`listing_version`]'s form).
    pub version: String,
    /// Its certificate's SHA-256, which the join pins.
    pub fingerprint: [u8; 32],
    /// `lobby`, `playing` or `debrief`.
    pub state: String,
    /// The continent the master placed it on, if it could.
    pub region: Option<String>,
    /// Listed ten minutes and nobody reached it in the last ten.
    pub unreached: bool,
    /// The host asks for a password at the join: the row draws a lock.
    pub locked: bool,
}

impl Listed {
    /// One of the master's entries as a row; none when its certificate
    /// does not read (nothing could be pinned).
    pub(crate) fn from_master(s: &mercs_master::ListedServer) -> Option<Self> {
        Some(Self {
            id: s.id.clone(),
            name: s.name.clone(),
            endpoint: s.endpoint.clone(),
            mode: s.mode.clone(),
            map: s.map.clone(),
            slots: s.slots,
            players: s.players,
            rules: s.rules.clone(),
            version: s.version.clone(),
            fingerprint: s.fingerprint_bytes()?,
            state: s.state.as_str().to_owned(),
            region: s.region.clone(),
            unreached: s.unreached,
            locked: s.locked,
        })
    }

    /// The row as the master's entry (the stand-in master serves it).
    pub(crate) fn to_master(&self) -> mercs_master::ListedServer {
        let (address, port) = match self.endpoint.rsplit_once(':') {
            Some((a, p)) => (
                a.trim_start_matches('[').trim_end_matches(']').to_owned(),
                p.parse().unwrap_or(0),
            ),
            None => (self.endpoint.clone(), 0),
        };
        mercs_master::ListedServer {
            id: self.id.clone(),
            name: self.name.clone(),
            address,
            port,
            endpoint: self.endpoint.clone(),
            mode: self.mode.clone(),
            map: self.map.clone(),
            slots: self.slots,
            players: self.players,
            rules: self.rules.clone(),
            version: self.version.clone(),
            fingerprint: mercs_net::identity::hex(&self.fingerprint),
            state: match self.state.as_str() {
                "lobby" => mercs_master::ServerState::Lobby,
                "debrief" => mercs_master::ServerState::Debrief,
                _ => mercs_master::ServerState::Playing,
            },
            region: self.region.clone(),
            listed_s: 600,
            last_reached_s: (!self.unreached).then_some(30),
            unreached: self.unreached,
            locked: self.locked,
        }
    }

    /// A co-op lobby (the master's `coop` mode): joined through the co-op
    /// lobby's own page, not the net game's.
    pub(crate) fn is_coop(&self) -> bool {
        self.mode == mercs_master::protocol::MODE_COOP
    }

    pub(crate) fn full(&self) -> bool {
        self.players >= self.slots
    }

    /// Whether this build can join it (its listed version is ours).
    pub(crate) fn joinable(&self) -> bool {
        self.version == listing_version()
    }

    /// The row's figures after its name and map: pilots, mode, rules,
    /// region, and the ping when one is known.
    pub(crate) fn figures(&self, ping: Option<Duration>) -> String {
        let mut parts = vec![
            format!("{} of {} pilots", self.players, self.slots),
            if self.is_coop() {
                "co-op".to_owned()
            } else {
                self.mode.clone()
            },
            self.rules.clone(),
            self.region.as_deref().map_or_else(
                || "region unknown".to_owned(),
                |r| region_name(r).to_owned(),
            ),
        ];
        if let Some(ping) = ping {
            parts.push(format!("{} ms", ping.as_millis()));
        }
        parts.join(" \u{00b7} ")
    }

    /// What stands in the way of a join, if anything: another version,
    /// nobody reaching it.
    pub(crate) fn warning(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.joinable() {
            parts.push(format!(
                "Another version ({}): it refuses this one",
                self.version
            ));
        }
        if self.unreached {
            parts.push(if parts.is_empty() {
                "Nobody has reached this server in a while".to_owned()
            } else {
                "nobody has reached it in a while".to_owned()
            });
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

/// The regions the master places servers in, with the page's names.
pub(crate) const REGIONS: [(&str, &str); 7] = [
    ("AF", "Africa"),
    ("AN", "Antarctica"),
    ("AS", "Asia"),
    ("EU", "Europe"),
    ("NA", "North America"),
    ("OC", "Oceania"),
    ("SA", "South America"),
];

pub(crate) fn region_name(code: &str) -> &str {
    REGIONS
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code))
        .map_or(code, |(_, name)| name)
}

/// The rules presets a filter steps through.
pub(crate) const RULES: [&str; 2] = ["classic", "enhanced"];

/// What the master is asked for: `GET /v1/servers`' parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Query {
    pub mode: Option<String>,
    pub rules: Option<String>,
    pub map: Option<String>,
    pub region: Option<String>,
    pub not_full: bool,
    pub version: Option<String>,
}

impl Query {
    /// As `mercs_master` sends it.
    pub(crate) fn to_master(&self) -> mercs_master::ListQuery {
        mercs_master::ListQuery {
            mode: self.mode.clone(),
            map: self.map.clone(),
            rules: self.rules.clone(),
            version: self.version.clone(),
            region: self
                .region
                .as_deref()
                .and_then(mercs_master::Region::from_code),
            not_full: self.not_full,
        }
    }
}

/// **The internet list's filters**: each narrows the master's answer and
/// the rows already shown alike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Filters {
    pub rules: Option<String>,
    pub mode: Option<String>,
    pub map: Option<String>,
    pub region: Option<String>,
    pub not_full: bool,
    /// Only games this build can join (on by default).
    pub this_version: bool,
}

impl Filters {
    /// How many of them differ from the defaults: what the touch page's
    /// one FILTERS button counts.
    pub fn changed(&self) -> usize {
        let usual = Self::default();
        [
            self.rules != usual.rules,
            self.mode != usual.mode,
            self.map != usual.map,
            self.region != usual.region,
            self.not_full != usual.not_full,
            self.this_version != usual.this_version,
        ]
        .into_iter()
        .filter(|differs| *differs)
        .count()
    }
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            rules: None,
            mode: None,
            map: None,
            region: None,
            not_full: false,
            this_version: true,
        }
    }
}

impl Filters {
    /// Whether a row passes.
    pub(crate) fn admits(&self, row: &Listed) -> bool {
        let same = |want: &Option<String>, have: &str| {
            want.as_deref().is_none_or(|w| w.eq_ignore_ascii_case(have))
        };
        same(&self.rules, &row.rules)
            && same(&self.mode, &row.mode)
            && same(&self.map, &row.map)
            && self.region.as_deref().is_none_or(|w| {
                row.region
                    .as_deref()
                    .is_some_and(|r| r.eq_ignore_ascii_case(w))
            })
            && (!self.not_full || !row.full())
            && (!self.this_version || row.joinable())
    }

    /// The master's query for them.
    pub(crate) fn query(&self) -> Query {
        Query {
            mode: self.mode.clone(),
            rules: self.rules.clone(),
            map: self.map.clone(),
            region: self.region.clone(),
            not_full: self.not_full,
            version: self.this_version.then(listing_version),
        }
    }

    /// Whether they differ from the defaults (the page offers to clear
    /// them).
    pub(crate) fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// The next of `values` after `now` (none first, then each, then none).
pub(crate) fn step(values: &[String], now: &Option<String>) -> Option<String> {
    match now {
        None => values.first().cloned(),
        Some(v) => values
            .iter()
            .position(|x| x.eq_ignore_ascii_case(v))
            .and_then(|i| values.get(i + 1))
            .cloned(),
    }
}

/// The internet list's order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Sort {
    /// The most pilots first (a game being played), then by name.
    #[default]
    Pilots,
    Name,
    Map,
    Region,
}

impl Sort {
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Pilots => Self::Name,
            Self::Name => Self::Map,
            Self::Map => Self::Region,
            Self::Region => Self::Pilots,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Pilots => "PILOTS",
            Self::Name => "NAME",
            Self::Map => "MAP",
            Self::Region => "REGION",
        }
    }

    /// `rows` in this order, then by name. (A game this build cannot join
    /// is not sunk: "this version only" hides it, and with that off he
    /// asked to see it where it falls.)
    pub(crate) fn apply(self, rows: &mut [Listed]) {
        rows.sort_by(|a, b| {
            let by = match self {
                Self::Pilots => b.players.cmp(&a.players),
                Self::Name => std::cmp::Ordering::Equal,
                Self::Map => a.map.to_lowercase().cmp(&b.map.to_lowercase()),
                // A server the master could not place, last.
                Self::Region => {
                    (a.region.is_none(), &a.region).cmp(&(b.region.is_none(), &b.region))
                }
            };
            by.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.endpoint.cmp(&b.endpoint))
        });
    }
}

/// Where the list comes from: the master, or a test's fake. `fetch` runs
/// on the list's own thread and may take seconds.
#[derive(Debug, Clone)]
pub(crate) struct Failure {
    message: String,
    delay: Option<Duration>,
    permanent: bool,
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            delay: None,
            permanent: false,
        }
    }
}
impl From<mercs_master::MasterError> for Failure {
    fn from(e: mercs_master::MasterError) -> Self {
        use mercs_master::MasterError::*;
        let status = match &e {
            Refused(r) => r.status,
            Unexpected { status, .. } => *status,
            _ => 0,
        };
        Self {
            delay: e.retry_after(),
            permanent: !e.transient() && !matches!(status, 408 | 429),
            message: if status == 0 {
                "The directory did not answer. Try Refresh or a direct address.".into()
            } else {
                format!(
                    "Directory request failed (HTTP {status}). Try Refresh or a direct address."
                )
            },
        }
    }
}
pub(crate) trait Source: Send {
    fn fetch(&mut self, query: &Query) -> Result<Vec<Listed>, Failure>;
}

/// The master at [`master_url`].
struct Master {
    url: String,
}

impl Source for Master {
    /// `GET /v1/servers` through `mercs_master` (blocking: the list's own
    /// thread). An entry whose certificate does not read is left out.
    fn fetch(&mut self, query: &Query) -> Result<Vec<Listed>, Failure> {
        let master = mercs_master::Master::new(&self.url).map_err(|e| e.to_string())?;
        let list = master.list(&query.to_master())?;
        let rows: Vec<Listed> = list
            .servers
            .iter()
            .filter_map(Listed::from_master)
            .collect();
        if rows.len() < list.servers.len() {
            println!(
                "net-shell: {} listed server(s) left out: no certificate to pin",
                list.servers.len() - rows.len()
            );
        }
        Ok(rows)
    }
}

/// **A stand-in master on the loopback** (the self-test's; this module's
/// tests): `mercs_master`'s, serving `rows` as `GET /v1/servers` does,
/// whatever the query. Binds `127.0.0.1` alone.
pub(crate) struct StandIn {
    server: mercs_master::stand_in::StandIn,
}

impl StandIn {
    /// An internet list that asks it, as the master is asked.
    pub(crate) fn internet(&self) -> Internet {
        let url = self.server.url();
        Internet::with_source(Box::new(Master { url: url.clone() }), &url)
    }

    /// The queries it was asked, in order (`version=...&not_full=1`).
    pub(crate) fn queries(&self) -> Vec<String> {
        self.server
            .requests()
            .into_iter()
            .map(|r| r.query)
            .collect()
    }
}

/// A stand-in master serving `rows`.
pub(crate) fn stand_in(rows: &[Listed]) -> std::io::Result<StandIn> {
    let list = mercs_master::ServerList {
        generated_at: 1_793_423_142_963,
        servers: rows.iter().map(Listed::to_master).collect(),
    };
    let body = serde_json::to_string(&list).map_err(std::io::Error::other)?;
    let server = mercs_master::stand_in::StandIn::start(move |seen| {
        if seen.path == "/v1/servers" {
            mercs_master::stand_in::Answer::json(200, body.clone())
        } else {
            mercs_master::stand_in::Answer::error(404, "not_found")
        }
    })?;
    Ok(StandIn { server })
}

/// An internet list whose master nobody answers: a loopback port bound and
/// let go, so the connect is refused as an absent master's would be.
pub(crate) fn stand_in_unreachable() -> Internet {
    let url = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map_or_else(
            |_| "http://127.0.0.1:9".to_owned(),
            |a| format!("http://{a}"),
        );
    Internet::with_source(Box::new(Master { url: url.clone() }), &url)
}

/// One answer, as the page keeps it.
#[derive(Debug, Clone)]
pub(crate) struct Fetched {
    /// When it was asked for.
    pub asked: Instant,
    /// How long the answer took.
    pub took: Duration,
    pub query: Query,
    pub outcome: Result<Vec<Listed>, Failure>,
}

/// The thread that asks: a request in, an answer out.
struct Worker {
    requests: Sender<(Instant, Query)>,
    answers: Receiver<Fetched>,
}

impl Worker {
    fn start(mut source: Box<dyn Source>) -> std::io::Result<Self> {
        let (requests, asked) = mpsc::channel::<(Instant, Query)>();
        let (answer, answers) = mpsc::channel();
        std::thread::Builder::new()
            .name("master-list".to_owned())
            .spawn(move || {
                // Ends when the page's side is dropped.
                while let Ok((at, query)) = asked.recv() {
                    let outcome = source.fetch(&query);
                    let fetched = Fetched {
                        asked: at,
                        took: at.elapsed(),
                        query,
                        outcome,
                    };
                    if answer.send(fetched).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { requests, answers })
    }
}

/// **The internet list's state**: what was asked and when, the last
/// answer, and the list it gave.
#[derive(Default)]
pub(crate) struct Internet {
    /// The source the thread will take (the master when none is set).
    source: Option<Box<dyn Source>>,
    worker: Option<Worker>,
    /// The master's address, as the page says it.
    pub master: String,
    /// When the last request went, and what it asked.
    last_sent: Option<(Instant, Query)>,
    /// A request asked for (a REFRESH, the list shown again) that the
    /// floor holds back.
    wanted: bool,
    /// Whether the list was being looked at last frame.
    looking: bool,
    activity: Option<Instant>,
    observed: Option<Query>,
    retry: Option<(Instant, Duration)>,
    failures: u32,
    refused: bool,
    /// A request in flight, since when.
    pub in_flight: Option<Instant>,
    /// The latest answer.
    pub last: Option<Fetched>,
    /// The rows of the latest list the master gave, and the query it
    /// answered.
    pub rows: Vec<Listed>,
    pub rows_query: Option<Query>,
    /// When those rows were asked for.
    pub rows_at: Option<Instant>,
    /// The maps and modes seen in any answer since the client started:
    /// what the filters step through.
    pub seen_maps: BTreeSet<String>,
    pub seen_modes: BTreeSet<String>,
    /// Requests sent since the client started (the tests count them).
    pub sent: u64,
}

impl Internet {
    /// An internet list asking `source` (a test's, the self-test's).
    pub(crate) fn with_source(source: Box<dyn Source>, master: &str) -> Self {
        Self {
            source: Some(source),
            master: master.to_owned(),
            ..Self::default()
        }
    }

    /// A REFRESH: asked as soon as the floor allows.
    pub(crate) fn refresh(&mut self) {
        self.wanted = true;
    }

    /// When the floor next lets a request go, if it holds one back now.
    #[cfg(test)]
    pub(crate) fn held_until(&self, now: Instant) -> Option<Instant> {
        let (at, _) = self.last_sent.as_ref()?;
        let free = *at + REFRESH_FLOOR;
        (now < free).then_some(free)
    }

    /// **A frame**: an answer read if one came; a request sent if the
    /// list is being looked at (`looking`: the query it wants) and one is
    /// due. Nothing is sent while `looking` is `None`.
    pub(crate) fn tick(&mut self, now: Instant, looking: Option<&Query>) {
        self.receive(now, looking);
        let Some(query) = looking else {
            self.looking = false;
            return;
        };
        let changed = self.observed.as_ref() != Some(query);
        let entered = !self.looking;
        self.looking = true;
        if changed || entered || self.wanted {
            self.activity = Some(now);
            self.observed = Some(query.clone());
        }
        if self.in_flight.is_some() || (self.refused && !self.wanted) {
            return;
        }
        if self
            .retry
            .is_some_and(|(at, delay)| now.saturating_duration_since(at) < delay)
        {
            return;
        }
        let since = self
            .last_sent
            .as_ref()
            .map_or(Duration::MAX, |(at, _)| now.saturating_duration_since(*at));
        if since < REFRESH_FLOOR {
            return;
        }
        // Only an exact match can represent a complete answer. A wider
        // result may still be filtered locally while its replacement arrives.
        let same = self.rows_query.as_ref() == Some(query);
        let idle = self
            .last_sent
            .as_ref()
            .zip(self.activity)
            .map_or(0, |((t, _), a)| t.saturating_duration_since(a).as_secs());
        let cadence = match idle {
            0..45 => REFRESH_EVERY,
            45..105 => Duration::from_secs(30),
            _ => Duration::from_secs(60),
        };
        if self.wanted || !same || since >= cadence || self.retry.is_some() {
            self.send(now, query.clone());
        }
    }

    pub(crate) fn interact(&mut self, now: Instant) {
        self.activity = Some(now);
    }

    fn send(&mut self, now: Instant, query: Query) {
        // Even a failed spawn or disconnected channel consumes an attempt.
        self.last_sent = Some((now, query.clone()));
        self.wanted = false;
        self.retry = None;
        self.refused = false;
        if self.worker.is_none() {
            if self.master.is_empty() {
                self.master = master_url();
            }
            let source = self.source.take().unwrap_or_else(|| {
                Box::new(Master {
                    url: self.master.clone(),
                })
            });
            match Worker::start(source) {
                Ok(worker) => self.worker = Some(worker),
                Err(e) => {
                    self.failed_worker(now, format!("Directory worker could not start ({e})"));
                    return;
                }
            }
        }
        let Some(worker) = &self.worker else {
            return;
        };
        if worker.requests.send((now, query.clone())).is_ok() {
            self.sent += 1;
            self.in_flight = Some(now);
        } else {
            self.failed_worker(now, "Directory worker stopped".into());
        }
    }

    fn failed_worker(&mut self, now: Instant, message: String) {
        self.worker = None;
        if let Some((asked, query)) = self.last_sent.clone() {
            self.accept(
                now,
                Fetched {
                    asked,
                    query,
                    took: Duration::ZERO,
                    outcome: Err(message.into()),
                },
            );
        }
    }

    fn receive(&mut self, now: Instant, looking: Option<&Query>) {
        loop {
            let Some(worker) = &self.worker else {
                return;
            };
            match worker.answers.try_recv() {
                Ok(fetched) => {
                    self.in_flight = None;
                    // Rate limits apply across all tabs even for obsolete requests.
                    if fetched.outcome.is_err() || looking.is_none_or(|q| q == &fetched.query) {
                        self.accept(now, fetched);
                    } else {
                        self.failures = 0;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.in_flight.is_some() {
                        self.failed_worker(now, "Directory worker disconnected".into());
                    } else {
                        self.worker = None;
                    }
                    break;
                }
            }
        }
    }

    /// An answer kept: a list replaces the rows; a failure leaves the
    /// last rows (the page says how old they are) and says why.
    #[cfg(test)]
    pub(crate) fn take(&mut self, fetched: Fetched) {
        self.accept(fetched.asked, fetched);
    }
    fn accept(&mut self, now: Instant, fetched: Fetched) {
        self.in_flight = None;
        match &fetched.outcome {
            Ok(rows) => {
                println!(
                    "net-shell: the master lists {} game(s) ({} ms)",
                    rows.len(),
                    fetched.took.as_millis()
                );
                self.failures = 0;
                self.retry = None;
                self.refused = false;
                for row in rows {
                    self.seen_maps.insert(row.map.clone());
                    self.seen_modes.insert(row.mode.clone());
                }
                self.rows.clone_from(rows);
                self.rows_query = Some(fetched.query.clone());
                self.rows_at = Some(fetched.asked);
            }
            Err(e) => {
                self.refused = e.permanent;
                let seconds = 15u64 << self.failures.min(3);
                self.failures = self.failures.saturating_add(1);
                let jitter = (u64::from(std::process::id()) * 31 + self.sent * 137) % 1000;
                let delay = Duration::from_millis(seconds * 1000 + jitter);
                self.retry = Some((now, delay.max(e.delay.unwrap_or_default())));
            }
        }
        self.last = Some(fetched);
    }

    /// Why the last request failed, if it did.
    pub(crate) fn error(&self) -> Option<&str> {
        self.last
            .as_ref()
            .and_then(|f| f.outcome.as_ref().err())
            .map(|e| e.message.as_str())
    }

    /// The rows `filters` admit, in `sort`'s order.
    pub(crate) fn shown(&self, filters: &Filters, sort: Sort) -> Vec<Listed> {
        let mut rows: Vec<Listed> = self
            .rows
            .iter()
            .filter(|r| filters.admits(r))
            .cloned()
            .collect();
        sort.apply(&mut rows);
        rows
    }

    /// The listed entry with this certificate, if the last list has one.
    pub(crate) fn by_fingerprint(&self, fingerprint: &[u8; 32]) -> Option<&Listed> {
        self.rows.iter().find(|r| &r.fingerprint == fingerprint)
    }

    pub(crate) fn by_id(&self, id: &str) -> Option<&Listed> {
        self.rows.iter().find(|r| r.id == id)
    }
}

/// **A server kept for joining again** (a favourite, a recent one): what
/// `--connect` takes, the certificate it pins when known, and the name it
/// last went by. Joinable without the master.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    pub address: String,
    pub fingerprint: Option<[u8; 32]>,
    pub name: String,
}

impl Saved {
    /// The same server: the same certificate when both know one, else the
    /// same address.
    pub(crate) fn same(&self, other: &Saved) -> bool {
        match (&self.fingerprint, &other.fingerprint) {
            (Some(a), Some(b)) => a == b,
            _ => self.address.eq_ignore_ascii_case(&other.address),
        }
    }

    /// Its line in the settings file: address, certificate (or `-`) and
    /// name, between tabs (no name holds one).
    pub(crate) fn line(&self) -> String {
        let fingerprint = self
            .fingerprint
            .as_ref()
            .map_or_else(|| "-".to_owned(), |f| mercs_net::identity::hex(f));
        let name: String = self.name.chars().filter(|c| !c.is_control()).collect();
        format!("{}\t{fingerprint}\t{name}", self.address.trim())
    }

    pub(crate) fn parse(line: &str) -> Option<Self> {
        let mut parts = line.splitn(3, '\t');
        let address = parts.next()?.trim();
        if address.is_empty() {
            return None;
        }
        let fingerprint = match parts.next().map(str::trim) {
            None | Some("-" | "") => None,
            Some(hex) => Some(parse_hex32(hex)?),
        };
        let name = parts.next().map_or("", str::trim);
        Some(Self {
            address: address.to_owned(),
            fingerprint,
            name: if name.is_empty() { address } else { name }.to_owned(),
        })
    }
}

fn parse_hex32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// A join remembered: first among the recent, the same server's older
/// entry gone, ten kept.
pub(crate) fn remember(recent: &mut Vec<Saved>, joined: Saved) {
    recent.retain(|s| !s.same(&joined));
    recent.insert(0, joined);
    recent.truncate(RECENT);
}

/// A star pressed: the server kept as a favourite, or no longer.
/// Answers whether it is one now.
pub(crate) fn toggle_favourite(favourites: &mut Vec<Saved>, server: Saved) -> bool {
    let before = favourites.len();
    favourites.retain(|s| !s.same(&server));
    if favourites.len() == before {
        favourites.push(server);
        true
    } else {
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A listed game: `name` on `map`, joinable unless `version` says.
    pub(crate) fn listed(name: &str, map: &str, players: u8, slots: u8) -> Listed {
        Listed {
            id: format!("{:0>32}", name.len()),
            name: name.to_owned(),
            endpoint: format!("203.0.113.{}:47100", name.len()),
            mode: "melee".to_owned(),
            map: map.to_owned(),
            slots,
            players,
            rules: "enhanced".to_owned(),
            version: listing_version(),
            fingerprint: [name.len() as u8; 32],
            state: "playing".to_owned(),
            region: Some("OC".to_owned()),
            unreached: false,
            locked: false,
        }
    }

    /// **The list read from a master on the loopback**: `mercs_master`'s
    /// client through the list's thread, the filters in the query, an
    /// entry with no certificate left out; a master gone, its reason.
    #[test]
    fn the_list_is_read_from_a_master_on_the_loopback() {
        let mut rows = vec![listed("Roughriders", "FRE2", 2, 8)];
        let mut other = listed("Old", "LUTHIEN", 3, 8);
        other.version = "0.0.9-p21-0123456789".to_owned();
        other.unreached = true;
        other.endpoint = "[2001:db8::7]:47100".to_owned();
        rows.push(other);
        // A co-op lobby with its lock rides the list as any other row.
        let mut lobby = listed("Hanson's Lance", "sig2scn1", 1, 4);
        lobby.mode = "coop".to_owned();
        lobby.locked = true;
        rows.push(lobby);
        let master = stand_in(&rows).expect("a loopback stand-in");
        let mut internet = master.internet();
        let t0 = Instant::now();
        let q = Filters {
            not_full: true,
            region: Some("OC".to_owned()),
            ..Filters::default()
        }
        .query();
        internet.tick(t0, Some(&q));
        let started = Instant::now();
        while internet.in_flight.is_some() && started.elapsed() < Duration::from_secs(10) {
            internet.receive(Instant::now(), None);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(internet.error(), None);
        assert_eq!(internet.rows, rows, "read back as served");
        let lobby = &internet.rows[2];
        assert!(lobby.locked && lobby.is_coop() && !internet.rows[0].locked);
        assert!(
            lobby
                .figures(None)
                .starts_with("1 of 4 pilots \u{00b7} co-op")
        );
        let asked = master.queries();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].contains(&format!("version={}", listing_version()))
                && asked[0].contains("region=OC")
                && asked[0].contains("not_full=1"),
            "{asked:?}"
        );
        drop(master);
        let mut gone = stand_in_unreachable();
        gone.tick(t0, Some(&q));
        let started = Instant::now();
        while gone.in_flight.is_some() && started.elapsed() < Duration::from_secs(15) {
            gone.receive(Instant::now(), None);
            std::thread::sleep(Duration::from_millis(5));
        }
        let error = gone.error().expect("nobody answers").to_owned();
        assert!(!error.is_empty());
        println!("an absent master: {error}");
        // An entry whose certificate does not read is no row.
        let mut unpinnable = rows[0].to_master();
        unpinnable.fingerprint = "not hex".to_owned();
        assert_eq!(Listed::from_master(&unpinnable), None);
    }

    /// A fake master: a fixed answer, the requests counted.
    pub(crate) struct Fixed {
        pub rows: Result<Vec<Listed>, String>,
        pub asked: Arc<AtomicUsize>,
    }

    impl Source for Fixed {
        fn fetch(&mut self, _query: &Query) -> Result<Vec<Listed>, Failure> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.rows.clone().map_err(Into::into)
        }
    }

    fn fake(rows: Result<Vec<Listed>, String>) -> (Internet, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let internet = Internet::with_source(
            Box::new(Fixed {
                rows,
                asked: asked.clone(),
            }),
            "http://127.0.0.1:1",
        );
        (internet, asked)
    }

    /// Ticks (not looking) until the answer in flight comes back.
    fn settle(internet: &mut Internet, _now: Instant) {
        let started = Instant::now();
        while internet.in_flight.is_some() && started.elapsed() < Duration::from_secs(5) {
            internet.receive(_now, None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(internet.in_flight.is_none(), "the fake answers at once");
    }

    #[test]
    fn ten_idle_minutes() {
        let (mut browser, requests) = fake(Ok(Vec::new()));
        let start = Instant::now();
        let q = Filters::default().query();
        let mut reads = vec![];
        for second in 0..600 {
            let now = start + Duration::from_secs(second);
            browser.tick(now, Some(&q));
            if browser.in_flight.is_some() {
                reads.push(second);
                settle(&mut browser, now);
            }
        }
        println!("idle list reads {reads:?}");
        assert_eq!(
            reads,
            [
                0, 15, 30, 45, 75, 105, 165, 225, 285, 345, 405, 465, 525, 585
            ]
        );
        assert_eq!(requests.load(Ordering::SeqCst), 14);
    }

    /// **The 5 s floor** (PROTOCOL.md, the client's step 1): a REFRESH
    /// within 5 s of the last request waits for the floor; the list shown
    /// asks again every 15 s; a filter changed asks once the floor allows.
    #[test]
    fn the_master_is_never_asked_twice_within_five_seconds() {
        let (mut internet, asked) = fake(Ok(vec![listed("Roughriders", "FRE2", 2, 8)]));
        let t0 = Instant::now();
        let q = Filters::default().query();
        internet.tick(t0, Some(&q));
        assert_eq!(internet.sent, 1, "asked on first showing the list");
        settle(&mut internet, t0);
        assert_eq!(internet.rows.len(), 1);
        // A REFRESH pressed at once, and every frame for 4.9 s: held.
        internet.refresh();
        for ms in (0..4900).step_by(100) {
            internet.tick(t0 + Duration::from_millis(ms), Some(&q));
        }
        assert_eq!(internet.sent, 1, "held by the floor");
        assert!(internet.held_until(t0 + Duration::from_secs(1)).is_some());
        internet.tick(t0 + Duration::from_secs(5), Some(&q));
        assert_eq!(internet.sent, 2, "the REFRESH goes at 5 s");
        settle(&mut internet, t0);
        // Shown and left alone: asked again at 15 s after the last, not
        // before.
        let t1 = t0 + Duration::from_secs(5);
        internet.tick(t1 + Duration::from_secs(14), Some(&q));
        assert_eq!(internet.sent, 2);
        internet.tick(t1 + Duration::from_secs(15), Some(&q));
        assert_eq!(internet.sent, 3, "the list kept fresh while shown");
        settle(&mut internet, t0);
        // A filter changed 1 s later: asked at the floor, with it.
        let t2 = t1 + Duration::from_secs(15);
        let f = Filters {
            not_full: true,
            ..Filters::default()
        };
        let q2 = f.query();
        internet.tick(t2 + Duration::from_secs(1), Some(&q2));
        assert_eq!(internet.sent, 3);
        internet.tick(t2 + Duration::from_secs(5), Some(&q2));
        assert_eq!(internet.sent, 4);
        settle(&mut internet, t0);
        assert_eq!(internet.rows_query.as_ref(), Some(&q2));
        assert_eq!(asked.load(Ordering::SeqCst), 4, "the source saw each");
    }

    /// **Nothing is sent while nobody is looking**: the list not shown
    /// (the LAN's shown, or the page closed) asks nothing however long;
    /// shown again, it asks once the floor allows.
    #[test]
    fn nothing_is_asked_while_the_list_is_not_shown() {
        let (mut internet, asked) = fake(Ok(Vec::new()));
        let t0 = Instant::now();
        for s in 0..120 {
            internet.tick(t0 + Duration::from_secs(s), None);
        }
        assert_eq!(internet.sent, 0);
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        let q = Filters::default().query();
        internet.tick(t0, Some(&q));
        settle(&mut internet, t0);
        assert_eq!(internet.sent, 1);
        // Hidden for a minute, then shown 2 s after the last: held to 5 s.
        for s in 0..60 {
            internet.tick(t0 + Duration::from_millis(s * 30), None);
        }
        assert_eq!(internet.sent, 1);
        internet.tick(t0 + Duration::from_secs(2), Some(&q));
        assert_eq!(internet.sent, 1);
        internet.tick(t0 + Duration::from_secs(5), Some(&q));
        assert_eq!(internet.sent, 1, "fresh answer reused");
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    /// **The master unreachable** keeps the rows of the last list, says
    /// why, and asks again later as before.
    #[test]
    fn an_unreachable_master_says_why_and_keeps_the_last_rows() {
        let (mut internet, _) = fake(Err("could not connect to 127.0.0.1:1: refused".to_owned()));
        let t0 = Instant::now();
        let q = Filters::default().query();
        internet.tick(t0, Some(&q));
        settle(&mut internet, t0);
        assert_eq!(
            internet.error(),
            Some("could not connect to 127.0.0.1:1: refused")
        );
        assert!(internet.rows.is_empty());
        internet.take(Fetched {
            asked: t0,
            took: Duration::ZERO,
            query: q.clone(),
            outcome: Ok(vec![listed("A", "FRE2", 1, 8)]),
        });
        assert_eq!(internet.error(), None);
        internet.take(Fetched {
            asked: t0,
            took: Duration::ZERO,
            query: q,
            outcome: Err("timed out".to_owned().into()),
        });
        assert_eq!(internet.error(), Some("timed out"));
        assert_eq!(internet.rows.len(), 1, "the last list's rows kept");
    }

    #[test]
    fn worker_failure_and_server_backoff_survive_tab_and_refresh() {
        let (mut b, count) = fake(Ok(vec![]));
        let t = Instant::now();
        let q = Query::default();
        b.last_sent = Some((t, q.clone()));
        b.failed_worker(t, "start failed".into());
        b.refresh();
        b.tick(t + Duration::from_secs(14), Some(&q));
        assert_eq!(b.sent, 0);
        b.accept(
            t,
            Fetched {
                asked: t,
                took: Duration::ZERO,
                query: q.clone(),
                outcome: Err(Failure {
                    message: "429".into(),
                    delay: Some(Duration::from_secs(90)),
                    permanent: false,
                }),
            },
        );
        b.tick(t + Duration::from_secs(50), None);
        b.refresh();
        b.tick(t + Duration::from_secs(89), Some(&q));
        assert_eq!(b.sent, 0);
        b.tick(t + Duration::from_secs(90), Some(&q));
        settle(&mut b, t + Duration::from_secs(90));
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(b.failures, 0);
        b.accept(
            t,
            Fetched {
                asked: t,
                took: Duration::ZERO,
                query: q.clone(),
                outcome: Err(Failure {
                    message: "403".into(),
                    delay: None,
                    permanent: true,
                }),
            },
        );
        b.tick(t + Duration::from_secs(600), Some(&q));
        assert_eq!(b.sent, 1);
    }

    #[test]
    fn late_answer_cannot_replace_new_filter() {
        let t = Instant::now();
        let (requests, rx) = mpsc::channel();
        let (tx, answers) = mpsc::channel();
        let mut b = Internet {
            worker: Some(Worker { requests, answers }),
            ..Default::default()
        };
        let mut q = Query::default();
        b.tick(t, Some(&q));
        let (asked, query) = rx.recv().unwrap();
        q.not_full = true;
        b.tick(t + Duration::from_secs(6), Some(&q));
        assert!(rx.try_recv().is_err());
        q.mode = Some("coop".into());
        tx.send(Fetched {
            asked,
            query,
            took: Duration::from_secs(7),
            outcome: Ok(vec![listed("Old", "FRE2", 1, 2)]),
        })
        .unwrap();
        b.tick(t + Duration::from_secs(7), Some(&q));
        assert!(b.rows.is_empty());
        assert_eq!(rx.recv().unwrap().1, q);
        drop(tx);
        b.tick(t + Duration::from_secs(9), Some(&q));
        assert!(b.error().is_some() && b.retry.is_some());
    }

    /// **The filters**: each narrows the rows and goes in the master's
    /// query; "this version only" is on by default and hides a game on
    /// another version, which says it refuses this one when shown.
    #[test]
    fn the_filters_narrow_the_rows_and_the_query() {
        let mut other = listed("Old", "FRE2", 1, 8);
        other.version = "p21".to_owned();
        let mut full = listed("Full", "LUTHIEN", 8, 8);
        full.rules = "classic".to_owned();
        full.region = Some("EU".to_owned());
        let mut team = listed("Teams", "fre2", 3, 8);
        team.mode = "team".to_owned();
        team.region = None;
        let rows = [listed("Roughriders", "FRE2", 2, 8), other, full, team];
        let names = |f: &Filters| -> Vec<String> {
            rows.iter()
                .filter(|r| f.admits(r))
                .map(|r| r.name.clone())
                .collect()
        };
        let f = Filters::default();
        assert!(f.this_version);
        assert!(!f.any());
        assert_eq!(names(&f), ["Roughriders", "Full", "Teams"]);
        assert_eq!(f.query().version, Some(listing_version()));
        let all = Filters {
            this_version: false,
            ..Filters::default()
        };
        assert!(all.any());
        assert_eq!(names(&all), ["Roughriders", "Old", "Full", "Teams"]);
        assert_eq!(all.query().version, None);
        let map = Filters {
            map: Some("FRE2".to_owned()),
            ..Filters::default()
        };
        assert_eq!(names(&map), ["Roughriders", "Teams"], "map ignores case");
        let not_full = Filters {
            not_full: true,
            ..Filters::default()
        };
        assert_eq!(names(&not_full), ["Roughriders", "Teams"]);
        assert!(not_full.query().not_full);
        let rules = Filters {
            rules: Some("classic".to_owned()),
            ..Filters::default()
        };
        assert_eq!(names(&rules), ["Full"]);
        let mode = Filters {
            mode: Some("team".to_owned()),
            ..Filters::default()
        };
        assert_eq!(names(&mode), ["Teams"]);
        // A server the master could not place matches no region.
        let region = Filters {
            region: Some("OC".to_owned()),
            ..Filters::default()
        };
        assert_eq!(names(&region), ["Roughriders"]);
        assert_eq!(region.query().region.as_deref(), Some("OC"));
        // The row of a game on another version, and of one unreached.
        let mut old = rows[1].clone();
        old.unreached = true;
        assert_eq!(
            old.warning().as_deref(),
            Some("Another version (p21): it refuses this one; nobody has reached it in a while")
        );
        old.version = listing_version();
        assert_eq!(
            old.warning().as_deref(),
            Some("Nobody has reached this server in a while")
        );
        assert_eq!(rows[0].warning(), None);
        assert_eq!(
            rows[0].figures(Some(Duration::from_millis(38))),
            "2 of 8 pilots \u{00b7} melee \u{00b7} enhanced \u{00b7} Oceania \u{00b7} 38 ms"
        );
        // A filter steps through its values, then back to any.
        let maps = vec!["FRE2".to_owned(), "LUTHIEN".to_owned()];
        assert_eq!(step(&maps, &None).as_deref(), Some("FRE2"));
        assert_eq!(
            step(&maps, &Some("fre2".to_owned())).as_deref(),
            Some("LUTHIEN")
        );
        assert_eq!(step(&maps, &Some("LUTHIEN".to_owned())), None);
    }

    /// **The order**: by pilots (most first), name, map or region (one
    /// the master could not place last), then by name.
    #[test]
    fn the_list_sorts_by_pilots_name_map_or_region() {
        let mut old = listed("Aardvark", "FRE2", 7, 8);
        old.version = "p21".to_owned();
        let mut lost = listed("Bravo", "ALPHA", 6, 8);
        lost.unreached = true;
        let mut eu = listed("Zulu", "ZETA", 1, 8);
        eu.region = Some("EU".to_owned());
        let rows = vec![old, lost, eu, listed("Charlie", "BETA", 4, 8)];
        let order = |sort: Sort| -> Vec<String> {
            let mut r = rows.clone();
            sort.apply(&mut r);
            r.into_iter().map(|r| r.name).collect()
        };
        assert_eq!(
            order(Sort::Pilots),
            ["Aardvark", "Bravo", "Charlie", "Zulu"]
        );
        assert_eq!(order(Sort::Name), ["Aardvark", "Bravo", "Charlie", "Zulu"]);
        assert_eq!(order(Sort::Map), ["Bravo", "Charlie", "Aardvark", "Zulu"]);
        assert_eq!(
            order(Sort::Region),
            ["Zulu", "Aardvark", "Bravo", "Charlie"]
        );
        let mut nowhere = listed("Alpha", "X", 1, 8);
        nowhere.region = None;
        let mut r = rows.clone();
        r.push(nowhere);
        Sort::Region.apply(&mut r);
        assert_eq!(r.last().map(|r| r.name.as_str()), Some("Alpha"));
        let mut joinable: Vec<Listed> = vec![
            listed("b", "M2", 1, 8),
            listed("a", "M1", 3, 8),
            listed("cc", "M0", 2, 8),
        ];
        Sort::Name.apply(&mut joinable);
        assert_eq!(joinable[0].name, "a");
        Sort::Map.apply(&mut joinable);
        assert_eq!(joinable[0].map, "M0");
        Sort::Pilots.apply(&mut joinable);
        assert_eq!(joinable[0].players, 3);
        assert_eq!(Sort::Region.next(), Sort::Pilots);
    }

    /// **Favourites and recent servers**: a line each, read back the same;
    /// the recent ten, newest first, a server once; a star toggles.
    #[test]
    fn saved_servers_read_back_and_keep_ten_recent() {
        let pinned = Saved {
            address: "[2001:db8::7]:47100".to_owned(),
            fingerprint: Some([0xab; 32]),
            name: "Hanson's Roughriders".to_owned(),
        };
        assert_eq!(Saved::parse(&pinned.line()), Some(pinned.clone()));
        let typed = Saved {
            address: "192.168.7.32".to_owned(),
            fingerprint: None,
            name: "192.168.7.32".to_owned(),
        };
        assert_eq!(typed.line(), "192.168.7.32\t-\t192.168.7.32");
        assert_eq!(Saved::parse(&typed.line()), Some(typed.clone()));
        assert_eq!(Saved::parse("10.0.0.2").unwrap().name, "10.0.0.2");
        assert_eq!(Saved::parse("10.0.0.2\tnot hex\tX"), None);
        assert_eq!(Saved::parse(""), None);
        let mut recent = Vec::new();
        for i in 0..12 {
            remember(
                &mut recent,
                Saved {
                    address: format!("10.0.0.{i}:47100"),
                    fingerprint: Some([i; 32]),
                    name: format!("S{i}"),
                },
            );
        }
        assert_eq!(recent.len(), RECENT);
        assert_eq!(recent[0].name, "S11");
        assert_eq!(recent[9].name, "S2");
        // The same certificate at a new address: once, first, the new one.
        remember(
            &mut recent,
            Saved {
                address: "10.0.0.99:47100".to_owned(),
                fingerprint: Some([5; 32]),
                name: "S5".to_owned(),
            },
        );
        assert_eq!(recent.len(), RECENT);
        assert_eq!(recent[0].address, "10.0.0.99:47100");
        assert_eq!(recent.iter().filter(|s| s.name == "S5").count(), 1);
        let mut favourites = Vec::new();
        assert!(toggle_favourite(&mut favourites, pinned.clone()));
        assert!(toggle_favourite(&mut favourites, typed.clone()));
        assert_eq!(favourites.len(), 2);
        assert!(!toggle_favourite(&mut favourites, pinned));
        assert_eq!(favourites, [typed]);
    }

    #[test]
    fn the_master_is_named_by_its_host() {
        assert_eq!(
            master_host("https://master.openmercs.com"),
            "master.openmercs.com"
        );
        assert_eq!(master_host("http://127.0.0.1:8787/x"), "127.0.0.1:8787");
        assert_eq!(region_name("eu"), "Europe");
        assert_eq!(region_name("XX"), "XX");
    }
}
