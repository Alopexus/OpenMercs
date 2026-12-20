//! **The title's MULTIPLAYER page** (ADR 0141, the multiplayer gaps'
//! group 7, its first piece): the games LAN discovery finds, a direct
//! connect by address, the pilot's callsign and the Mech he asks for.
//!
//! The page holds no connection. Its JOIN writes the arguments `--connect`
//! takes (`--connect <address>`, with a found game's `--fingerprint` and
//! the addresses to try after it, `--connect-also`; `--name`, `--mech` and
//! `--net-password`) and the shell's loop leaves for
//! [`crate::net_play::play`], the command line's own path into a match, on
//! the shell's event loop and window; the window comes back to this page
//! when the match ends or is left, with a refusal or a lost connection told
//! on it ([`Page::returned`]).
//!
//! This module is the page's state and what it does; `net_page.rs`, in the
//! campaign's screens beside the other menu pages, draws it.
//!
//! **Discovery sends only while the page is open** (its browser is made
//! when the page opens and dropped when it closes). `MERCS_NET_FIND_AT`
//! (`<address:port>[,...]`) asks those addresses alone in place of the LAN's
//! broadcast, and a browser whose targets are all on the loopback binds the
//! loopback: the self-tests' way to a found game on this PC without a
//! wildcard socket, which raises the firewall's prompt here.
//!
//! **The internet's games, favourites and recent servers** (ADR 0158): the
//! page shows one list at a time ([`List`]): the LAN's, the master
//! server's (`net_browser`, asked only while it, the favourites or the
//! recent servers are shown), the favourites (a star on any row) and the
//! last ten servers joined. A favourite or a recent server is joined at its
//! kept address with its kept certificate pinned, or where the master now
//! lists the same certificate; neither needs the master.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mercs_net::discovery::{BrowserOptions, LanBrowser, LanServer};

use crate::net_browser::{Filters, Internet, Listed, Saved, Sort};
use crate::net_diagnosis::{Diagnosis, Recheck};
use crate::net_notice::Notice;

/// The lever that points discovery at given addresses (see the module).
pub(crate) const FIND_AT: &str = "MERCS_NET_FIND_AT";
/// **A self-test's lever**: more arguments for every join from the page
/// (`--net-seconds 20 --net-seek`), as `--connect` would take them.
pub(crate) const EXTRA_ARGS: &str = "MERCS_NET_SHELL_ARGS";
/// **A self-test's lever**: the page opens with the title, and joins the
/// first game found (`found`), the address typed (`address`) or the first
/// joinable game the master lists (`internet`, its list shown) once.
pub(crate) const AUTO: &str = "MERCS_NET_SHELL_AUTO";
/// **Between frames, how often the open page looks at its threads and
/// sockets** ([`Page::wants_frame`], ADR 0158): an answer or a LAN reply
/// is drawn within this of coming.
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(100);

/// **What the page draws that its threads, sockets and clock change**: a
/// frame is asked for when it reads differently (ADR 0158). Input changes
/// the rest, and input brings its own frame.
#[derive(Debug, Default, PartialEq)]
struct Shown {
    /// The LAN's games: where, what they say, the ping to the millisecond
    /// (a reply's arrival alone draws nothing).
    lan: Vec<(SocketAddr, mercs_net::discovery::ServerInfo, u128)>,
    /// The master: requests sent, one in flight, the last answer's ask,
    /// and how old the answers read (only while a list needing it is
    /// shown).
    sent: u64,
    in_flight: bool,
    answered: Option<Instant>,
    ages: Option<(Option<String>, Option<String>)>,
    /// A listed server's way in: its stage, while under way.
    reaching: Option<&'static str>,
    refusal: Option<String>,
    selected: Option<Pick>,
    /// The troubleshooter's recheck: under way, and what it found.
    rechecking: bool,
    rechecked: Option<&'static str>,
}

/// Which list the page shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum List {
    /// The games LAN discovery finds.
    #[default]
    Lan,
    /// The games the master server lists.
    Internet,
    Favourites,
    Recent,
}

/// A row picked, in whichever list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    /// A game the LAN's browser found, by its address.
    Lan(SocketAddr),
    /// A game the master lists, by its entry's id.
    Listed(String),
    /// A favourite or a recent server.
    Saved(Saved),
}

/// **A co-op lobby picked**, from the internet's list or the LAN's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CoopPick {
    /// A master's `coop` row.
    Listed(Listed),
    /// A lobby that answered the LAN search (ADR 0299).
    Lan(LanServer),
}

impl CoopPick {
    /// The row's name: the company's, as the lobby says it.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Listed(row) => &row.name,
            Self::Lan(server) => &server.info.name,
        }
    }

    /// A join must give the lobby's password.
    pub(crate) fn locked(&self) -> bool {
        match self {
            Self::Listed(row) => row.locked,
            Self::Lan(server) => server.info.lobby.as_ref().is_some_and(|l| l.locked),
        }
    }

    /// **Why a LAN lobby takes no one now**, if it does not (ADR 0299):
    /// a mission in flight, or every seat taken. The internet's rows are
    /// as the list has always joined them.
    pub(crate) fn closed(&self) -> Option<&'static str> {
        let Self::Lan(server) = self else {
            return None;
        };
        let info = &server.info;
        if info.lobby.as_ref().is_some_and(|l| l.in_flight) {
            Some("in flight: it takes no one until its mission is settled")
        } else if info.players >= info.slots {
            Some("full: every seat is taken")
        } else {
            None
        }
    }
}

/// One Mech the page offers: its configuration (what the hello carries)
/// and how the row names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    pub configuration: String,
    pub label: String,
}

/// Where a JOIN goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// A game the browser found: the addresses it plays at, best first
    /// (`LanServer::join_addresses`, never empty), and its certificate.
    Found(Vec<SocketAddr>, [u8; 32], String),
    /// A game the master lists, a favourite or a recent server: the
    /// address `--connect` takes, the certificate pinned when known, its
    /// name.
    Pinned(String, Option<[u8; 32]>, String),
    /// The address typed.
    Address(String),
}

impl Target {
    /// Where it goes, as the footer says it.
    pub(crate) fn said(&self) -> String {
        match self {
            Self::Found(at, _, name) => format!("{name} at {}", at[0]),
            Self::Pinned(at, _, name) if name != at => format!("{name} at {at}"),
            Self::Pinned(at, ..) | Self::Address(at) => at.clone(),
        }
    }

    /// The server as the recent list keeps it.
    pub(crate) fn saved(&self) -> Saved {
        match self {
            Self::Found(at, fingerprint, name) => Saved {
                address: at[0].to_string(),
                fingerprint: Some(*fingerprint),
                name: name.clone(),
            },
            Self::Pinned(at, fingerprint, name) => Saved {
                address: at.clone(),
                fingerprint: *fingerprint,
                name: name.clone(),
            },
            Self::Address(at) => Saved {
                address: at.clone(),
                fingerprint: None,
                name: at.clone(),
            },
        }
    }
}

#[derive(Default)]
pub(crate) struct Page {
    pub obscured: bool,
    pub open: bool,
    browser: Option<LanBrowser>,
    /// What the browser asks, as the page was opened with.
    options: Option<BrowserOptions>,
    /// Why discovery could not start, if it could not.
    pub browser_error: Option<String>,
    /// The games found, as last read.
    pub servers: Vec<LanServer>,
    /// The list shown.
    pub list: List,
    /// The master's list (ADR 0158).
    pub internet: Internet,
    pub filters: Filters,
    pub sort: Sort,
    /// The servers starred, in the order starred.
    pub favourites: Vec<Saved>,
    /// The last [`crate::net_browser::RECENT`] servers joined, newest
    /// first.
    pub recent: Vec<Saved>,
    /// **A self-test's**: the body scrolls its list's heading to the top
    /// (the stills show the list, not the callsign).
    pub scroll_to_list: bool,
    /// Touch: the internet list's filters popped out from their one FILTERS
    /// button. Closed, the list has the room they took.
    pub filters_open: bool,
    /// The game picked from the list shown.
    pub selected: Option<Pick>,
    pub address: String,
    /// The server's password (`--net-password`), empty for none. Kept
    /// while the client runs, never written to the settings file.
    pub password: String,
    pub name: String,
    /// The name a callsign left empty or untouched joins under
    /// (`net_play`'s default: `Pilot` and four hex digits of his key).
    pub default_name: String,
    /// The Mechs offered, the first the server's choice.
    pub mechs: Vec<Offered>,
    pub mech: usize,
    pub review_seat: bool,
    pub offer: Option<crate::net_play::SeatOffer>,
    /// What the last join came back with: a refusal, a lost connection.
    pub refusal: Option<Notice>,
    /// The arguments of a join pressed, and whether its "joining" line
    /// has been drawn (the loop leaves once it has).
    pending: Option<(Vec<String>, String)>,
    announced: bool,
    /// The self-test's join, still to happen, and whether its page opened.
    auto: Option<String>,
    auto_opened: bool,
    /// Lines a second for the console: games found so far.
    logged: usize,
    /// **A listed server's way in, under way** (ADR 0160): the join waits
    /// for it, the page saying what it is doing.
    reaching: Option<Reaching>,
    /// What the last frame or look found drawn, and when the loop last
    /// looked ([`Self::wants_frame`]).
    shown: Shown,
    looked: Option<Instant>,
    /// The archive's hash, made when the page first opens: JOIN CO-OP's
    /// hello (ADR 0222 §11).
    pub prj_hash: Option<[u8; 32]>,
    /// **The troubleshooter** (item 22), while a failed join's notice is
    /// up: whether its panel is open, the one-address recheck and what it
    /// found.
    pub troubleshoot: Troubleshoot,
    /// The last join was a co-op mission's, launched by its lobby: the
    /// lobby owns the way back in, so the page offers no RETRY of its own.
    last_join_coop: bool,
    /// What asks the selected address once more. The real one opens a
    /// connection and closes it ([`crate::net_play::probe`]); a unit test
    /// answers for it.
    pub(crate) probe: Option<Probe>,
}

/// What asks an address whether it answers: the join's target, and the
/// flag that says the answer is no longer wanted.
pub(crate) type Probe = fn(&Target, &std::sync::atomic::AtomicBool) -> Recheck;

/// **How long the recheck may take.** The connection attempt is given this
/// long, and an answer later than this and a second's grace is not waited
/// for.
pub(crate) const RECHECK_LIMIT: Duration = Duration::from_secs(4);

/// The troubleshooter's state (item 22).
#[derive(Default)]
pub(crate) struct Troubleshoot {
    /// The panel is open under the notice.
    pub open: bool,
    rechecking: Option<Rechecking>,
    /// What the last recheck found, for the game still selected.
    pub result: Option<Recheck>,
    /// The summary has been copied since the panel opened.
    pub copied: bool,
}

/// A recheck under way on a thread of its own.
struct Rechecking {
    /// The join's target it was started for, as [`target_key`] names it.
    key: String,
    started: Instant,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    done: std::sync::mpsc::Receiver<Recheck>,
}

/// A target as the recheck remembers it, so an answer for a game no longer
/// selected is recognised and dropped.
fn target_key(target: &Target) -> String {
    format!("{target:?}")
}

/// A join to a listed server connecting on a thread of its own (directly,
/// then through the host's router), before the page hands over.
struct Reaching {
    said: String,
    address: String,
    arguments: Vec<String>,
    stage: std::sync::Arc<std::sync::Mutex<&'static str>>,
    done: std::sync::mpsc::Receiver<ReachOutcome>,
    /// A unit test's answer for the way in.
    #[cfg(test)]
    tx: std::sync::mpsc::Sender<ReachOutcome>,
}

/// What a listed server's way in came to.
type ReachOutcome = Result<(SocketAddr, mercs_net::transport::Client), Notice>;

thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page::default());
}

/// The page, for a moment.
pub(crate) fn with<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with(|page| f(&mut page.borrow_mut()))
}

/// **Whether the self-test's page should open now** ([`AUTO`]): once, with
/// the title.
pub(crate) fn auto_open_due() -> bool {
    with(|page| {
        let due = !page.auto_opened && std::env::var(AUTO).is_ok_and(|a| !a.trim().is_empty());
        page.auto_opened = true;
        due
    })
}

/// Whether a join waits for the shell's loop to leave.
pub(crate) fn join_pending() -> bool {
    with(|page| page.pending.is_some() && page.announced)
}

/// The arguments of the join pressed, taken.
pub(crate) fn take_join() -> Option<Vec<String>> {
    with(|page| {
        if !page.announced {
            return None;
        }
        page.announced = false;
        page.pending.take().map(|(arguments, _)| arguments)
    })
}

/// The browser's options: the LAN's broadcast, or [`FIND_AT`]'s addresses.
pub(crate) fn browser_options() -> BrowserOptions {
    let mut options = BrowserOptions::default();
    if let Ok(list) = std::env::var(FIND_AT) {
        let targets: Vec<SocketAddr> = list
            .split(',')
            .filter_map(|a| a.trim().parse().ok())
            .collect();
        if !targets.is_empty() {
            options.targets = targets;
        }
    }
    options
}

/// **The player's file left alone**: set by `--selftest-net-shell`, whose
/// pad and keys press the stars, so that neither it nor a test reads or
/// writes the player's own `multiplayer.txt`.
pub(crate) static NO_FILE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The page's remembered choices, in the settings directory (the co-op
/// host's pick of address beside them, `crate::coop_host::SETTING`).
pub(crate) fn settings_file() -> Option<PathBuf> {
    if cfg!(test) || NO_FILE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    crate::campaign::data_dir().map(|d| d.join("Mercs").join("multiplayer.txt"))
}

impl Page {
    /// Open the page: discovery starts, the Mechs are listed once, and the
    /// last join's callsign, Mech and address come back.
    pub(crate) fn open(&mut self, archive: &[u8]) {
        self.open_at(archive, browser_options());
    }

    /// [`Self::open`] with discovery asking `options`' targets (the
    /// self-test's loopback).
    pub(crate) fn open_at(&mut self, archive: &[u8], options: BrowserOptions) {
        if self.open {
            return;
        }
        self.open = true;
        self.refusal = None;
        if self.default_name.is_empty() {
            self.default_name = crate::net_play::default_name_here();
        }
        if self.mechs.is_empty() {
            self.mechs = offered(archive);
            self.load();
        }
        if self.prj_hash.is_none() {
            self.prj_hash = Some(mercs_server::archive_hash(archive));
        }
        self.options = Some(options);
        self.start_browser();
        if self.auto.is_none() {
            self.auto = std::env::var(AUTO).ok().filter(|a| !a.trim().is_empty());
            if self.auto.as_deref() == Some("internet") {
                self.list = List::Internet;
            }
        }
    }

    fn start_browser(&mut self) {
        let options = self.options.clone().unwrap_or_else(browser_options);
        match LanBrowser::new(options) {
            Ok(mut browser) => {
                println!(
                    "net-shell: looking for games at {:?}",
                    browser.options().targets
                );
                browser.refresh_now(Instant::now());
                self.browser = Some(browser);
                self.browser_error = None;
            }
            Err(e) => {
                println!("net-shell: discovery: {e}");
                self.browser_error = Some(format!("Discovery could not start: {e}."));
            }
        }
    }

    /// Continue the held connection with the approved configuration.
    pub(crate) fn accept_seat(&mut self) {
        if self.offer.is_some() {
            self.pending = Some((vec!["--confirm-seat".into()], "Accepted seat".into()));
            self.announced = true;
        }
    }

    pub(crate) fn decline_seat(&mut self) -> bool {
        let Some(offer) = self.offer.take() else {
            return false;
        };
        offer.declined();
        self.pending = None;
        self.announced = false;
        self.start_browser();
        true
    }

    /// Close the page: discovery stops, and the master is asked nothing.
    pub(crate) fn close(&mut self) {
        self.review_seat = false;
        // The troubleshooter's check is no longer wanted, and its panel
        // does not wait open for the next failure.
        self.cancel_recheck();
        self.troubleshoot = Troubleshoot::default();
        if let Some(offer) = self.offer.take() {
            offer.declined();
        }
        self.open = false;
        self.browser = None;
        self.servers.clear();
        self.selected = None;
        self.internet.tick(Instant::now(), None);
    }

    /// Another list shown: the pick in the last gives way.
    pub(crate) fn show(&mut self, list: List) {
        if self.list != list {
            self.list = list;
            self.selected = None;
        }
    }

    /// What the master is asked while the list shown needs it: the
    /// filters' query for the internet's list, every entry for the
    /// favourites and the recent servers (their live entries); `None`
    /// while the LAN's is shown or the page is closed.
    pub(crate) fn master_query(&self) -> Option<crate::net_browser::Query> {
        if !self.open
            || self.obscured
            || self.pending.is_some()
            || self.reaching.is_some()
            || crate::coop_remote::active()
        {
            return None;
        }
        match self.list {
            List::Favourites if self.favourites.is_empty() => None,
            List::Recent if self.recent.is_empty() => None,
            List::Lan => None,
            List::Internet => Some(self.filters.query()),
            List::Favourites | List::Recent => Some(crate::net_browser::Query::default()),
        }
    }

    /// The internet list's rows as shown: filtered and in order.
    pub(crate) fn listed(&self) -> Vec<Listed> {
        self.internet.shown(&self.filters, self.sort)
    }

    /// The LAN's ping to the server with this certificate, when the LAN's
    /// browser hears it (the master's list carries no discovery port).
    pub(crate) fn lan_ping(&self, fingerprint: &[u8; 32]) -> Option<Duration> {
        self.servers
            .iter()
            .find(|s| &s.info.fingerprint == fingerprint)
            .map(|s| s.ping)
    }

    /// The live entry of a kept server: the master's, by its certificate.
    pub(crate) fn live(&self, saved: &Saved) -> Option<&Listed> {
        saved
            .fingerprint
            .as_ref()
            .and_then(|f| self.internet.by_fingerprint(f))
    }

    /// The LAN's game with a kept server's certificate.
    pub(crate) fn live_lan(&self, saved: &Saved) -> Option<&LanServer> {
        let fingerprint = saved.fingerprint.as_ref()?;
        self.servers
            .iter()
            .find(|s| &s.info.fingerprint == fingerprint)
    }

    /// Whether a server is a favourite.
    pub(crate) fn is_favourite(&self, server: &Saved) -> bool {
        self.favourites.iter().any(|f| f.same(server))
    }

    /// **A star pressed**: the server a favourite, or no longer; kept at
    /// once.
    pub(crate) fn star(&mut self, server: Saved) {
        self.star_quietly(server);
        self.save();
    }

    /// [`Self::star`] without keeping it (the tests', the self-test's).
    pub(crate) fn star_quietly(&mut self, server: Saved) {
        let now = crate::net_browser::toggle_favourite(&mut self.favourites, server.clone());
        println!(
            "net-shell: {} {} ({})",
            if now { "starred" } else { "unstarred" },
            server.name,
            server.address
        );
    }

    /// A frame of the open page: replies read, the list refreshed, and the
    /// self-test's join pressed once its game is there.
    pub(crate) fn tick(&mut self) {
        self.tick_at(Instant::now());
    }

    /// **Whether the shell's loop should draw a frame now, with no input**
    /// (ADR 0158): the open page's threads and sockets looked at, at most
    /// every [`LOOK_EVERY`] (the page's tick: an answer read, a LAN reply,
    /// a refresh fallen due sent, the way in's stage), and a frame asked
    /// for when what the page draws reads differently, or a join waits
    /// for its "joining" line to be drawn. A settled page asks for none.
    pub(crate) fn wants_frame(&mut self, now: Instant) -> bool {
        if !self.open {
            if self.internet.in_flight.is_some() {
                self.internet.tick(now, None);
            }
            return false;
        }
        if self.pending.is_some() && !self.announced {
            return true;
        }
        if self
            .looked
            .is_some_and(|at| now.saturating_duration_since(at) < LOOK_EVERY)
        {
            return false;
        }
        self.looked = Some(now);
        self.tick_at(now)
    }

    /// What the page draws that its threads, sockets and clock change.
    fn shown_at(&self, now: Instant) -> Shown {
        let internet = &self.internet;
        let reaching = self.reaching.as_ref().map(|r| {
            *r.stage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        Shown {
            lan: self
                .servers
                .iter()
                .map(|s| (s.game_addr, s.info.clone(), s.ping.as_millis()))
                .collect(),
            sent: internet.sent,
            in_flight: internet.in_flight.is_some(),
            answered: internet.last.as_ref().map(|f| f.asked),
            ages: self.master_query().map(|_| {
                let age = |at| crate::net_browser::age(now, at);
                (
                    internet.rows_at.map(age),
                    internet.last.as_ref().map(|f| age(f.asked)),
                )
            }),
            reaching,
            refusal: self.refusal.as_ref().map(|n| n.title.clone()),
            selected: self.selected.clone(),
            rechecking: self.troubleshoot.rechecking.is_some(),
            rechecked: self.troubleshoot.result.map(Recheck::code),
        }
    }

    /// The page's tick at `now`; whether what it draws changed since the
    /// last (or a join waits to be drawn).
    pub(crate) fn tick_at(&mut self, now: Instant) -> bool {
        if !self.open {
            return false;
        }
        if let Some(offer) = &self.offer {
            if let Some(why) = offer.lost() {
                self.offer = None;
                self.refusal = Some(why);
                self.start_browser();
                return true;
            }
            return false;
        }
        self.tick_open(now);
        let shown = self.shown_at(now);
        let changed = shown != self.shown;
        self.shown = shown;
        changed || (self.pending.is_some() && !self.announced)
    }

    fn tick_open(&mut self, now: Instant) {
        self.reach_tick();
        self.recheck_tick(now);
        if let Some(browser) = &mut self.browser {
            browser.tick(now);
            let mut servers = browser.servers();
            servers.sort_by(|a, b| {
                a.info
                    .name
                    .cmp(&b.info.name)
                    .then(a.game_addr.cmp(&b.game_addr))
            });
            self.servers = servers;
        }
        if self.servers.len() != self.logged {
            self.logged = self.servers.len();
            for s in &self.servers {
                println!(
                    "net-shell: found {:?} at {}: map {}, {} of {} pilots, rules {}, protocol {}",
                    s.info.name,
                    s.game_addr,
                    s.info.map,
                    s.info.players,
                    s.info.slots,
                    s.info.rules,
                    s.info.protocol
                );
            }
        }
        let query = self.master_query();
        self.internet.tick(now, query.as_ref());
        // A pick its list no longer holds gives way.
        let gone = match &self.selected {
            Some(Pick::Lan(at)) => !self.servers.iter().any(|s| s.game_addr == *at),
            // Gone from the master's list, or hidden by a filter.
            Some(Pick::Listed(id)) => !self.listed().iter().any(|r| &r.id == id),
            Some(Pick::Saved(_)) | None => false,
        };
        if gone {
            self.selected = None;
        }
        let auto = self.auto.clone();
        match auto.as_deref() {
            // The first game found; a co-op lobby on the LAN is no game.
            Some("found") if self.pending.is_none() => {
                if let Some(at) = self
                    .servers
                    .iter()
                    .find(|s| !s.is_lobby())
                    .map(|s| s.game_addr)
                {
                    self.auto = None;
                    self.selected = Some(Pick::Lan(at));
                    self.address.clear();
                    self.join();
                }
            }
            Some("internet") if self.pending.is_none() && self.reaching.is_none() => {
                if let Some(first) = self.listed().into_iter().find(Listed::joinable) {
                    self.auto = None;
                    println!("net-shell: joining the master's {:?}", first.name);
                    self.select(Pick::Listed(first.id));
                    self.join();
                }
            }
            Some("address") if !self.address.trim().is_empty() && self.pending.is_none() => {
                self.auto = None;
                self.join();
            }
            _ => {}
        }
    }

    /// A game from the list picked: the address typed gives way to it.
    pub(crate) fn select(&mut self, pick: Pick) {
        self.dismiss_refusal();
        self.selected = Some(pick);
        self.address.clear();
    }

    /// The address typed changed: a game picked gives way to it.
    pub(crate) fn typed_address(&mut self) {
        self.dismiss_refusal();
        if !self.address.trim().is_empty() {
            self.selected = None;
        }
    }

    // ------------------------------------------------ the troubleshooter

    /// The failed join's diagnosis, while its notice is up.
    pub(crate) fn diagnosis(&self) -> Option<Diagnosis> {
        self.refusal.as_ref().and_then(|notice| notice.diagnosis)
    }

    /// **BACK**: the notice put away, the selected game, the Mech and the
    /// password kept. A recheck under way is cancelled.
    pub(crate) fn dismiss_refusal(&mut self) {
        self.refusal = None;
        self.cancel_recheck();
        self.troubleshoot = Troubleshoot::default();
    }

    /// TROUBLESHOOT: the panel under the notice, opened or closed. Closing
    /// it cancels a recheck under way.
    pub(crate) fn troubleshoot(&mut self, open: bool) {
        if self.refusal.is_none() {
            return;
        }
        if !open {
            self.cancel_recheck();
        }
        self.troubleshoot.open = open;
        self.troubleshoot.copied = false;
    }

    /// Whether RETRY can run the same join again from here: a game is
    /// still selected and the failed join was this page's own.
    pub(crate) fn retry_available(&self) -> bool {
        self.refusal.is_some()
            && !self.last_join_coop
            && !matches!(self.picked_coop(), Some(CoopPick::Lan(_)))
            && self.reaching.is_none()
            && self.pending.is_none()
            && self.offer.is_none()
            && self.target().is_some()
    }

    /// **RETRY**: the same join again, to the game still selected, with
    /// the Mech, the callsign and the password as they stand. It asks for
    /// the seat afresh and shows it for review, as JOIN does: nothing of
    /// the failed attempt is reused but the request.
    pub(crate) fn retry(&mut self) -> bool {
        if !self.retry_available() {
            return false;
        }
        self.cancel_recheck();
        self.troubleshoot = Troubleshoot::default();
        self.review_seat = true;
        self.join();
        true
    }

    /// Whether CHECK AGAIN is offered: the diagnosis is one where asking
    /// the address once more can add something, and a game is selected.
    pub(crate) fn recheck_available(&self) -> bool {
        self.diagnosis().is_some_and(|d| d.recheck_offered())
            && self.troubleshoot.rechecking.is_none()
            && self.target().is_some()
    }

    /// **CHECK AGAIN**: ask the selected game's own address, once, whether
    /// it answers. On a thread of its own, limited to [`RECHECK_LIMIT`],
    /// and only that address: nothing else is asked, nothing is changed,
    /// no certificate is forgotten and no seat is requested.
    pub(crate) fn start_recheck(&mut self) -> bool {
        if !self.recheck_available() {
            return false;
        }
        let Some(target) = self.target() else {
            return false;
        };
        let probe = self.probe.unwrap_or(crate::net_play::probe);
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (tx, done) = std::sync::mpsc::channel();
        let key = target_key(&target);
        let flag = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("net-shell recheck".into())
            .spawn(move || {
                let _ = tx.send(probe(&target, &flag));
            });
        if spawned.is_err() {
            return false;
        }
        println!("net-shell: checking the selected address again");
        self.troubleshoot.result = None;
        self.troubleshoot.rechecking = Some(Rechecking {
            key,
            started: Instant::now(),
            cancel,
            done,
        });
        true
    }

    /// CANCEL: the recheck's answer is no longer wanted. Its thread ends
    /// by its own limit; what it says then is dropped.
    pub(crate) fn cancel_recheck(&mut self) {
        if let Some(checking) = self.troubleshoot.rechecking.take() {
            checking
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            println!("net-shell: the address check cancelled");
        }
    }

    /// How long the recheck has been running, while it is.
    pub(crate) fn rechecking(&self) -> Option<Duration> {
        self.troubleshoot
            .rechecking
            .as_ref()
            .map(|checking| checking.started.elapsed())
    }

    /// The recheck's end. An answer for a game no longer selected, or
    /// after its limit, is dropped unread.
    fn recheck_tick(&mut self, now: Instant) {
        let Some(checking) = &self.troubleshoot.rechecking else {
            return;
        };
        let selected = self.target().map(|target| target_key(&target));
        let late = now.saturating_duration_since(checking.started)
            > RECHECK_LIMIT + Duration::from_secs(1);
        let answer = match checking.done.try_recv() {
            Ok(answer) => Some(answer),
            Err(std::sync::mpsc::TryRecvError::Empty) if late => Some(Recheck::NoReply),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Recheck::NoReply),
        };
        let checking = self.troubleshoot.rechecking.take().expect("rechecking");
        checking
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if selected.as_deref() != Some(checking.key.as_str()) || self.refusal.is_none() {
            println!("net-shell: an address check's late answer dropped");
            return;
        }
        if let Some(answer) = answer {
            println!("net-shell: the address check: {}", answer.code());
            self.troubleshoot.result = Some(answer);
        }
    }

    /// **The redacted summary** of the failed join, for the player to copy
    /// if they choose ([`Diagnosis::summary`]): the build, the step, the
    /// time, the reason and the advice, with the recheck's result when one
    /// was made. No address, name, password or key.
    pub(crate) fn summary(&self) -> Option<String> {
        let diagnosis = self.diagnosis()?;
        let build = mercs_net::BUILD.rsplit(' ').next().unwrap_or("unknown");
        let mut text = diagnosis.summary(build, true);
        if let Some(result) = self.troubleshoot.result {
            text.push_str(&format!("Checked again: {}\n", result.code()));
        }
        Some(text)
    }

    /// COPY SUMMARY: the summary onto the clipboard, on the player's press
    /// and at no other time. Whether it was copied.
    pub(crate) fn copy_summary(&mut self) -> bool {
        let Some(text) = self.summary() else {
            return false;
        };
        self.troubleshoot.copied = put_on_clipboard(&text);
        self.troubleshoot.copied
    }

    /// Where JOIN goes now, if anywhere.
    pub(crate) fn target(&self) -> Option<Target> {
        // Where it plays, not where it answered: a server bound to
        // `0.0.0.0` answers the IPv6 group too (the owner's flight).
        let found = |s: &LanServer| {
            Target::Found(s.join_addresses(), s.info.fingerprint, s.info.name.clone())
        };
        let listed =
            |l: &Listed| Target::Pinned(l.endpoint.clone(), Some(l.fingerprint), l.name.clone());
        match &self.selected {
            Some(Pick::Lan(at)) => {
                if let Some(s) = self.servers.iter().find(|s| s.game_addr == *at) {
                    return Some(found(s));
                }
            }
            Some(Pick::Listed(id)) => {
                if let Some(l) = self.internet.by_id(id) {
                    return Some(listed(l));
                }
            }
            // A kept server where it is now: the LAN's game or the
            // master's entry with its certificate, else where it was.
            Some(Pick::Saved(saved)) => {
                return Some(if let Some(s) = self.live_lan(saved) {
                    found(s)
                } else if let Some(l) = self.live(saved) {
                    listed(l)
                } else {
                    Target::Pinned(saved.address.clone(), saved.fingerprint, saved.name.clone())
                });
            }
            None => {}
        }
        let typed = self.address.trim();
        (!typed.is_empty()).then(|| Target::Address(typed.to_owned()))
    }

    /// The co-op lobby picked, if one: the internet list's (the master's
    /// `coop` rows), or the LAN list's (ADR 0299), or a kept server the
    /// LAN finds a lobby at. Each is joined through the lobby's page, not
    /// the net game.
    pub(crate) fn picked_coop(&self) -> Option<CoopPick> {
        match &self.selected {
            Some(Pick::Listed(id)) => self
                .internet
                .by_id(id)
                .filter(|l| l.is_coop())
                .cloned()
                .map(CoopPick::Listed),
            Some(Pick::Lan(at)) => self
                .servers
                .iter()
                .find(|s| s.game_addr == *at && s.is_lobby())
                .cloned()
                .map(CoopPick::Lan),
            Some(Pick::Saved(saved)) => self
                .live_lan(saved)
                .filter(|s| s.is_lobby())
                .cloned()
                .map(CoopPick::Lan),
            None => None,
        }
    }

    /// **JOIN CO-OP on the lobby picked**, with the page's password: the
    /// listed lobby's way in, or the typed address's join at the address
    /// a LAN lobby's reply names. A LAN lobby that is full or in flight is
    /// not joined.
    pub(crate) fn join_coop(&mut self, row: &CoopPick) {
        let name = self.callsign().to_owned();
        let hash = self.prj_hash.unwrap_or_default();
        let password = self.password.clone();
        match row {
            CoopPick::Listed(row) => {
                let master = if self.internet.master.is_empty() {
                    crate::net_browser::master_url()
                } else {
                    self.internet.master.clone()
                };
                crate::coop_remote::with(|l| l.join_listed(row, &master, &name, hash, &password));
            }
            CoopPick::Lan(server) if row.closed().is_none() => {
                crate::coop_remote::with(|l| l.join_found(server, &name, hash, &password));
            }
            CoopPick::Lan(_) => {}
        }
    }

    /// The callsign he joins under.
    pub(crate) fn callsign(&self) -> &str {
        match self.name.trim() {
            "" => &self.default_name,
            name => name,
        }
    }

    /// The Mech he asks for: none for the server's choice.
    pub(crate) fn asked_mech(&self) -> Option<&Offered> {
        self.mechs
            .get(self.mech)
            .filter(|m| !m.configuration.is_empty())
    }

    /// **A co-op mission's join** (ADR 0222 §11): the lobby launched this
    /// player, so the shell's loop leaves for the match at once with these
    /// arguments, as JOIN's, and comes back to this page and its lobby.
    pub(crate) fn join_with(&mut self, arguments: Vec<String>, said: String) {
        println!("net-shell: co-op join {}", said_arguments(&arguments));
        self.dismiss_refusal();
        self.last_join_coop = true;
        self.pending = Some((arguments, said));
        self.announced = true;
    }

    /// **JOIN**: the arguments `--connect` takes, for the shell's loop to
    /// carry to [`crate::net_play::play`].
    pub(crate) fn join(&mut self) {
        // A LAN lobby is the co-op join's (ADR 0299), never the net game's.
        if matches!(self.picked_coop(), Some(CoopPick::Lan(_))) {
            return;
        }
        let Some(target) = self.target() else {
            return;
        };
        let (mut arguments, said) = match &target {
            Target::Found(at, fingerprint, _) => {
                let mut arguments = vec![
                    "--connect".to_owned(),
                    at[0].to_string(),
                    "--fingerprint".to_owned(),
                    mercs_net::identity::hex(fingerprint),
                ];
                if at.len() > 1 {
                    let also: Vec<String> = at[1..].iter().map(ToString::to_string).collect();
                    arguments.extend(["--connect-also".to_owned(), also.join(",")]);
                }
                (arguments, target.said())
            }
            Target::Pinned(at, fingerprint, _) => {
                let mut arguments = vec!["--connect".to_owned(), at.clone()];
                if let Some(fingerprint) = fingerprint {
                    arguments.extend([
                        "--fingerprint".to_owned(),
                        mercs_net::identity::hex(fingerprint),
                    ]);
                }
                (arguments, target.said())
            }
            Target::Address(address) => (
                vec!["--connect".to_owned(), address.clone()],
                address.clone(),
            ),
        };
        arguments.push("--net-shell".to_owned());
        let name = self.name.trim();
        if !name.is_empty() && name != self.default_name {
            arguments.extend(["--name".to_owned(), name.to_owned()]);
        }
        if let Some(mech) = self.asked_mech() {
            arguments.extend(["--mech".to_owned(), mech.configuration.clone()]);
        }
        if !self.password.is_empty() {
            arguments.extend(["--net-password".to_owned(), self.password.clone()]);
        }
        if let Ok(extra) = std::env::var(EXTRA_ARGS) {
            arguments.extend(extra.split_whitespace().map(str::to_owned));
        }
        println!("net-shell: join {}", said_arguments(&arguments));
        crate::net_browser::remember(&mut self.recent, target.saved());
        self.save();
        self.dismiss_refusal();
        self.last_join_coop = false;
        self.announced = false;
        // A listed server (ADR 0160): its id, so a join it does not
        // answer goes through its host's router.
        let listed = match (&self.selected, &target) {
            (Some(Pick::Listed(id)), Target::Pinned(at, Some(fp), _)) => {
                Some((id.clone(), at.clone(), *fp))
            }
            (Some(Pick::Saved(saved)), Target::Pinned(at, Some(fp), _)) => {
                self.live(saved).map(|l| (l.id.clone(), at.clone(), *fp))
            }
            _ => None,
        };
        match listed {
            Some((id, at, fingerprint)) => {
                arguments.extend(["--net-listed".to_owned(), id.clone()]);
                self.start_reaching(&id, &at, fingerprint, arguments, said);
            }
            None => self.pending = Some((arguments, said)),
        }
    }

    /// **A listed server's way in, started**: directly, then through its
    /// host's router (ADR 0160), on a thread; the join waits for it.
    fn start_reaching(
        &mut self,
        id: &str,
        address: &str,
        fingerprint: [u8; 32],
        arguments: Vec<String>,
        said: String,
    ) {
        let Ok(endpoint) = mercs_net::book::parse_address(address) else {
            self.pending = Some((arguments, said));
            return;
        };
        let stage = std::sync::Arc::new(std::sync::Mutex::new(
            mercs_master::reach::Stage::Direct.said(),
        ));
        let (tx, done) = std::sync::mpsc::channel();
        // A unit test's page connects to nothing: the test answers for
        // the way in through `tx`.
        #[cfg(test)]
        {
            let _ = (id, fingerprint, endpoint);
            self.reaching = Some(Reaching {
                said,
                address: address.to_owned(),
                arguments,
                stage,
                done,
                tx,
            });
        }
        #[cfg(not(test))]
        self.spawn_reaching(
            id,
            address,
            endpoint,
            fingerprint,
            arguments,
            said,
            stage,
            tx,
            done,
        );
    }

    /// The way in's thread.
    #[cfg(not(test))]
    #[allow(clippy::too_many_arguments)]
    fn spawn_reaching(
        &mut self,
        id: &str,
        address: &str,
        endpoint: SocketAddr,
        fingerprint: [u8; 32],
        arguments: Vec<String>,
        said: String,
        stage: std::sync::Arc<std::sync::Mutex<&'static str>>,
        tx: std::sync::mpsc::Sender<ReachOutcome>,
        done: std::sync::mpsc::Receiver<ReachOutcome>,
    ) {
        let (id, thread_stage) = (id.to_owned(), stage.clone());
        let spawned = std::thread::Builder::new()
            .name("net-shell reach".into())
            .spawn(move || {
                let got = crate::net_play::reach_listed_with(
                    &id,
                    endpoint,
                    fingerprint,
                    mercs_net::transport::TransportOptions::default(),
                    &mut |s| {
                        println!("net-shell: {}", s.said());
                        *thread_stage
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = s.said();
                    },
                );
                let _ = tx.send(got);
            });
        if spawned.is_err() {
            self.pending = Some((arguments, said));
            return;
        }
        self.reaching = Some(Reaching {
            said,
            address: address.to_owned(),
            arguments,
            stage,
            done,
        });
    }

    /// The way in's end: the join goes on with its connection, or the
    /// page says why not.
    fn reach_tick(&mut self) {
        let Some(r) = &self.reaching else { return };
        let outcome = match r.done.try_recv() {
            Ok(outcome) => outcome,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(Notice::new(
                "Could not reach the server",
                ["The way in stopped.".to_owned()],
            )),
        };
        let r = self.reaching.take().expect("reaching");
        match outcome {
            Ok((at, client)) => {
                println!("net-shell: reached {} at {at}", r.address);
                crate::net_play::hand_over(&r.address, at, client);
                self.pending = Some((r.arguments, r.said));
                self.announced = false;
            }
            Err(notice) => {
                println!("net-shell: {}", notice.console());
                self.refusal = Some(notice);
            }
        }
    }

    /// The join pressed and not yet left for, as the page says it.
    pub(crate) fn joining(&mut self) -> Option<String> {
        if let Some(r) = &self.reaching {
            let stage = *r
                .stage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            return Some(format!("{}: {stage}", r.said));
        }
        let said = self.pending.as_ref().map(|(_, said)| said.clone())?;
        self.announced = true;
        Some(said)
    }

    /// **Back from a join**: the page again, with why it failed if it did.
    /// Discovery starts afresh (the browser stopped while the match flew).
    pub(crate) fn returned(&mut self, outcome: Option<Notice>) {
        self.review_seat = false;
        if self.offer.is_some() && outcome.is_none() {
            return;
        }
        println!(
            "net-shell: back on the page: {}",
            outcome
                .as_ref()
                .map_or("the match over or left", |n| n.title.as_str())
        );
        self.refusal = outcome;
        self.browser = None;
        if self.open {
            self.start_browser();
        }
    }

    fn load(&mut self) {
        if let Some(file) = settings_file() {
            self.load_from(&file);
        }
    }

    /// The remembered choices, favourites and recent servers, from `file`.
    pub(crate) fn load_from(&mut self, file: &Path) {
        let Ok(text) = std::fs::read_to_string(file) else {
            return;
        };
        self.favourites.clear();
        self.recent.clear();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("name", v)) => v.trim().clone_into(&mut self.name),
                Some(("address", v)) => v.trim().clone_into(&mut self.address),
                Some(("favourite", v)) => {
                    if let Some(saved) = Saved::parse(v)
                        && !self.is_favourite(&saved)
                    {
                        self.favourites.push(saved);
                    }
                }
                Some(("recent", v)) => {
                    if let Some(saved) = Saved::parse(v)
                        && self.recent.len() < crate::net_browser::RECENT
                    {
                        self.recent.push(saved);
                    }
                }
                Some(("mech", v)) => {
                    if let Some(at) = self
                        .mechs
                        .iter()
                        .position(|m| m.configuration.eq_ignore_ascii_case(v.trim()))
                    {
                        self.mech = at;
                    }
                }
                _ => {}
            }
        }
    }

    fn save(&self) {
        if let Some(file) = settings_file() {
            self.save_to(&file);
        }
    }

    /// The remembered choices, favourites and recent servers, to `file`
    /// (`multiplayer.txt`, where the callsign is kept): a `favourite=` and
    /// a `recent=` line each, address, certificate and name between tabs.
    pub(crate) fn save_to(&self, file: &Path) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mech = self.asked_mech().map_or("", |m| m.configuration.as_str());
        let mut text = format!(
            "name={}\naddress={}\nmech={mech}\n",
            self.name.trim(),
            self.address.trim()
        );
        for saved in &self.favourites {
            text.push_str(&format!("favourite={}\n", saved.line()));
        }
        for saved in &self.recent {
            text.push_str(&format!("recent={}\n", saved.line()));
        }
        // The co-op host's pick of address is kept as the file had it.
        if let Ok(old) = std::fs::read_to_string(file)
            && old
                .lines()
                .any(|l| l.starts_with(crate::coop_host::SETTING))
        {
            let listen = crate::coop_host::remembered_in(&old);
            text = crate::coop_host::remember_in(&text, listen);
        }
        if let Err(e) = std::fs::write(file, text) {
            println!("net-shell: {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
thread_local! {
    /// **A unit test's clipboard**: what COPY SUMMARY last put, in place of
    /// the clipboard of whoever runs the tests.
    pub(crate) static COPIED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The text onto the clipboard (a unit test's own: [`COPIED`]).
fn put_on_clipboard(text: &str) -> bool {
    #[cfg(test)]
    {
        COPIED.with(|copied| *copied.borrow_mut() = Some(text.to_owned()));
        true
    }
    #[cfg(not(test))]
    {
        crate::clipboard::set_text(text)
    }
}

/// A join's arguments for the console, a password's value hidden.
fn said_arguments(arguments: &[String]) -> String {
    let mut said = Vec::with_capacity(arguments.len());
    let mut hide = false;
    for a in arguments {
        said.push(if hide { "(hidden)" } else { a.as_str() });
        hide = a == "--net-password";
    }
    said.join(" ")
}

/// **The Mechs the page offers**: the server's choice, then every Mech
/// a player may fly that the archive's own spawns fly
/// (`mercs_server::offered_mechs`, what a server's `--mech` takes; ADR
/// 0298), lightest first. The server seats him in one only where a free
/// slot flies it (ADR 0141).
pub(crate) fn offered(archive: &[u8]) -> Vec<Offered> {
    let started = Instant::now();
    let roster = mercs_server::offered_mechs(archive);
    let mut out = vec![Offered {
        configuration: String::new(),
        label: "The server's choice".to_owned(),
    }];
    // By its chassis's name where the designations table knows it (a
    // configuration's own name is often `Primary Config`).
    out.extend(roster.into_iter().map(|m| Offered {
        label: format!(
            "{} ({}t, {})",
            crate::designations::chassis_name(&m.configuration)
                .unwrap_or_else(|| m.display_name.trim()),
            m.tonnage,
            m.configuration
        ),
        configuration: m.configuration,
    }));
    println!(
        "net-shell: {} Mechs offered in {:.2} s",
        out.len() - 1,
        started.elapsed().as_secs_f64()
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page {
            default_name: "Pilot 1A2B".to_owned(),
            mechs: vec![
                Offered {
                    configuration: String::new(),
                    label: "The server's choice".to_owned(),
                },
                Offered {
                    configuration: "tbr00std".to_owned(),
                    label: "Timber Wolf".to_owned(),
                },
            ],
            ..Page::default()
        }
    }

    /// The page's JOIN writes the arguments `--connect` takes: the address
    /// typed, the callsign unless it is the default, the Mech unless it is
    /// the server's choice.
    #[test]
    fn a_join_by_address_is_the_command_lines() {
        let mut p = page();
        p.address = " 192.168.7.32 ".to_owned();
        p.name = "Hanson".to_owned();
        p.mech = 1;
        p.join();
        assert!(!join_pending_of(&p), "not before the joining line is drawn");
        assert_eq!(p.joining().as_deref(), Some("192.168.7.32"));
        let (arguments, _) = p.pending.clone().unwrap();
        assert_eq!(
            arguments,
            [
                "--connect",
                "192.168.7.32",
                "--net-shell",
                "--name",
                "Hanson",
                "--mech",
                "tbr00std"
            ]
        );
        let mut q = page();
        q.address = "host:47101".to_owned();
        q.name = "Pilot 1A2B".to_owned();
        q.join();
        assert_eq!(
            q.pending.unwrap().0,
            ["--connect", "host:47101", "--net-shell"]
        );
        assert_eq!(page().callsign(), "Pilot 1A2B");
    }

    /// **A password on the page** (the owner's round-three finding): one
    /// typed rides the join as `--net-password`, as on the command line;
    /// none sends none; the console's line hides it.
    #[test]
    fn a_password_typed_rides_the_join() {
        let mut p = page();
        p.address = "192.168.7.32".to_owned();
        p.join();
        assert!(
            !p.pending
                .clone()
                .unwrap()
                .0
                .iter()
                .any(|a| a == "--net-password"),
            "an empty field sends no password"
        );
        let mut p = page();
        p.address = "192.168.7.32".to_owned();
        p.password = "let me in".to_owned();
        p.join();
        let (arguments, _) = p.pending.clone().unwrap();
        assert_eq!(
            arguments,
            [
                "--connect",
                "192.168.7.32",
                "--net-shell",
                "--net-password",
                "let me in"
            ]
        );
        assert_eq!(
            said_arguments(&arguments),
            "--connect 192.168.7.32 --net-shell --net-password (hidden)"
        );
        // A found game's join carries it too.
        let mut p = page();
        p.password = "mercs".to_owned();
        p.servers = vec![found(&["192.168.7.32:47199"], 0, &[])];
        p.select(Pick::Lan(p.servers[0].game_addr));
        p.join();
        let (arguments, _) = p.pending.clone().unwrap();
        assert_eq!(
            &arguments[arguments.len() - 2..],
            ["--net-password", "mercs"]
        );
    }

    /// A game found by replies from `addresses` (the discovery port's),
    /// the first heard first, playing on 47100 on `families` at `ips`.
    fn found(addresses: &[&str], families: u8, ips: &[&str]) -> LanServer {
        let addresses: Vec<SocketAddr> = addresses.iter().map(|a| a.parse().unwrap()).collect();
        let mut game_addr = addresses[0];
        game_addr.set_port(47100);
        LanServer {
            game_addr,
            answered_from: addresses[0],
            addresses,
            info: mercs_net::discovery::ServerInfo {
                name: "R2".to_owned(),
                game_port: 47100,
                fingerprint: [9; 32],
                game_families: families,
                game_ips: ips.iter().map(|a| a.parse().unwrap()).collect(),
                ..Default::default()
            },
            ping: std::time::Duration::ZERO,
            last_seen: Instant::now(),
        }
    }

    /// A co-op lobby found on the LAN (ADR 0299) at 192.168.7.32, its
    /// `players` in of four.
    fn lobby_found(players: u8, locked: bool, in_flight: bool) -> LanServer {
        use mercs_net::discovery::{LobbyInfo, PLAYS_IPV4};
        let mut s = found(&["192.168.7.32:47199"], PLAYS_IPV4, &["192.168.7.32"]);
        s.info.name = "Hanson's Roughriders".to_owned();
        s.info.fingerprint = [4; 32];
        s.info.players = players;
        s.info.slots = 4;
        s.info.protocol = mercs_net::msg::PROTOCOL_VERSION;
        s.info.build = mercs_net::BUILD.to_owned();
        s.info.lobby = Some(LobbyInfo {
            commander: "Gideon".to_owned(),
            locked,
            in_flight,
        });
        s
    }

    /// **A lobby on the LAN list is the co-op join's** (ADR 0299): picked,
    /// it is the page's co-op pick (from the list or kept as a favourite)
    /// and JOIN's net game never goes to it; a game beside it is joined as
    /// before; a lobby full or in flight says so and is not joined.
    #[test]
    fn a_lan_lobby_is_the_coop_joins_and_never_the_net_games() {
        let mut p = page();
        let game = found(&["10.0.0.2:47199"], mercs_net::discovery::PLAYS_IPV4, &[]);
        p.servers = vec![lobby_found(2, true, false), game.clone()];
        let at = p.servers[0].game_addr;
        p.select(Pick::Lan(at));
        let Some(CoopPick::Lan(row)) = p.picked_coop() else {
            panic!("{:?}", p.picked_coop());
        };
        assert_eq!(row.lobby_address(), "192.168.7.32:47100".parse().unwrap());
        let pick = CoopPick::Lan(row);
        assert_eq!(pick.name(), "Hanson's Roughriders");
        assert!(pick.locked() && pick.closed().is_none());
        p.join();
        assert!(p.pending.is_none(), "no net game's join to a lobby");
        p.refusal = Some(Notice::new("x", ["y".to_owned()]));
        assert!(!p.retry_available());
        p.refusal = None;
        // Kept as a favourite and found again on the LAN: still a lobby.
        p.select(Pick::Saved(Saved {
            address: "192.168.7.32:47100".to_owned(),
            fingerprint: Some([4; 32]),
            name: "Hanson's Roughriders".to_owned(),
        }));
        assert!(matches!(p.picked_coop(), Some(CoopPick::Lan(_))));
        // The game beside it: no co-op pick, JOIN as before.
        p.select(Pick::Lan(game.game_addr));
        assert!(p.picked_coop().is_none());
        p.join();
        assert!(p.pending.is_some(), "the game's join as before");
        // Full, then in flight: said, and not joined.
        let full = CoopPick::Lan(lobby_found(4, false, false));
        assert!(full.closed().unwrap().starts_with("full"));
        let flying = CoopPick::Lan(lobby_found(2, false, true));
        assert!(flying.closed().unwrap().starts_with("in flight"));
        p.pending = None;
        p.servers = vec![lobby_found(4, false, false)];
        p.select(Pick::Lan(at));
        let picked = p.picked_coop().unwrap();
        p.join_coop(&picked);
        assert!(!crate::coop_remote::active(), "a full lobby is not joined");
    }

    /// **The owner's LAN list** (round three's flight): a server on the R2
    /// bound to `0.0.0.0`, heard here only by the IPv6 group's reply (this
    /// PC's IPv4 broadcast leaves by a Hyper-V adapter), is joined at the
    /// IPv4 address its reply names, not at the link-local one.
    #[test]
    fn a_game_found_by_its_ipv6_reply_is_joined_at_its_ipv4_address() {
        use mercs_net::discovery::PLAYS_IPV4;
        let mut p = page();
        p.servers = vec![found(
            &["[fe80::1%20]:47199"],
            PLAYS_IPV4,
            &["192.168.7.32"],
        )];
        p.select(Pick::Lan(p.servers[0].game_addr));
        p.join();
        let (arguments, said) = p.pending.clone().unwrap();
        assert_eq!(
            arguments,
            [
                "--connect",
                "192.168.7.32:47100",
                "--fingerprint",
                &mercs_net::identity::hex(&[9; 32]),
                "--net-shell"
            ]
        );
        assert_eq!(said, "R2 at 192.168.7.32:47100");
        // Several addresses: the first, then the rest in order.
        let mut p = page();
        p.servers = vec![found(
            &["10.0.0.2:47199"],
            PLAYS_IPV4,
            &["192.168.7.32", "172.28.224.1"],
        )];
        p.select(Pick::Lan(p.servers[0].game_addr));
        p.join();
        let (arguments, _) = p.pending.clone().unwrap();
        assert_eq!(arguments[1], "10.0.0.2:47100");
        assert_eq!(
            arguments[4..6],
            ["--connect-also", "192.168.7.32:47100,172.28.224.1:47100"]
        );
    }

    fn join_pending_of(p: &Page) -> bool {
        p.pending.is_some() && p.announced
    }

    /// A game picked from the list gives way to an address typed, and the
    /// other way round; with neither, JOIN goes nowhere.
    #[test]
    fn a_picked_game_and_a_typed_address_give_way_to_each_other() {
        let mut p = page();
        assert_eq!(p.target(), None);
        p.join();
        assert!(p.pending.is_none());
        p.address = "10.0.0.2".to_owned();
        p.typed_address();
        assert_eq!(p.target(), Some(Target::Address("10.0.0.2".to_owned())));
        // A pick of a game the list does not hold leaves the address's
        // place empty and goes nowhere.
        p.select(Pick::Lan("10.0.0.3:47100".parse().unwrap()));
        assert!(p.address.is_empty());
        assert_eq!(p.target(), None);
    }

    use crate::net_browser::tests::{Fixed, listed};
    use crate::net_browser::{Fetched, Query};

    /// The master's answer, as if it had just come.
    fn listing(p: &mut Page, rows: Vec<Listed>) {
        p.internet.take(Fetched {
            asked: Instant::now(),
            took: Duration::ZERO,
            query: Query::default(),
            outcome: Ok(rows),
        });
    }

    /// **An internet game is joined as a found one is** (ADR 0141 §2): at
    /// its listed endpoint with its listed certificate pinned; the join is
    /// first among the recent servers.
    #[test]
    fn an_internet_game_is_joined_at_its_endpoint_with_its_certificate_pinned() {
        let mut p = page();
        let mut v6 = listed("Roughriders", "FRE2", 2, 8);
        v6.endpoint = "[2001:db8::7]:47100".to_owned();
        listing(&mut p, vec![listed("Wolf's Dragoons", "LUTHIEN", 3, 8), v6]);
        p.address = "10.0.0.2".to_owned();
        p.select(Pick::Listed(p.internet.rows[1].id.clone()));
        assert!(p.address.is_empty(), "a typed address gives way");
        p.join();
        // A listed server's way in first (ADR 0160): the join waits for
        // it, the page saying what it does.
        assert!(p.pending.is_none());
        let reaching = p.reaching.as_ref().expect("the way in under way");
        let (arguments, said) = (reaching.arguments.clone(), reaching.said.clone());
        let (stage, tx) = (reaching.stage.clone(), reaching.tx.clone());
        let id = p.internet.rows[1].id.clone();
        assert_eq!(
            arguments,
            [
                "--connect",
                "[2001:db8::7]:47100",
                "--fingerprint",
                &mercs_net::identity::hex(&[11; 32]),
                "--net-shell",
                "--net-listed",
                &id,
            ]
        );
        assert_eq!(said, "Roughriders at [2001:db8::7]:47100");
        assert_eq!(
            p.joining().as_deref(),
            Some("Roughriders at [2001:db8::7]:47100: connecting")
        );
        assert!(!join_pending_of(&p));
        *stage.lock().unwrap() = mercs_master::reach::Stage::Punching.said();
        assert_eq!(
            p.joining().as_deref(),
            Some("Roughriders at [2001:db8::7]:47100: reaching through the host's router")
        );
        // It fails: the page says why, plainly, and no join leaves.
        tx.send(Err(Notice::new(
            "Could not reach the server",
            [
                "The server did not answer, even after reaching through the host's router."
                    .to_owned(),
            ],
        )))
        .unwrap();
        p.open = true;
        p.tick();
        assert!(p.reaching.is_none() && p.pending.is_none());
        assert_eq!(
            p.refusal.as_ref().map(|n| n.title.as_str()),
            Some("Could not reach the server")
        );
        assert_eq!(
            p.recent,
            [Saved {
                address: "[2001:db8::7]:47100".to_owned(),
                fingerprint: Some([11; 32]),
                name: "Roughriders".to_owned(),
            }]
        );
        // The entry gone from the next list: the pick gives way.
        listing(&mut p, Vec::new());
        p.open = true;
        p.tick();
        assert_eq!(p.selected, None);
    }

    /// **A favourite or a recent server needs no master**: joined at its
    /// kept address with its kept certificate; where the master now lists
    /// the same certificate elsewhere, there; one typed pins nothing (the
    /// first connection records it, as a direct connect does).
    #[test]
    fn a_kept_server_joins_where_it_is_listed_now_or_where_it_was() {
        let mut p = page();
        let kept = Saved {
            address: "203.0.113.9:47100".to_owned(),
            fingerprint: Some([11; 32]),
            name: "Roughriders".to_owned(),
        };
        p.star_quietly(kept.clone());
        assert!(p.is_favourite(&kept));
        p.show(List::Favourites);
        p.select(Pick::Saved(kept.clone()));
        assert_eq!(
            p.target(),
            Some(Target::Pinned(
                "203.0.113.9:47100".to_owned(),
                Some([11; 32]),
                "Roughriders".to_owned()
            ))
        );
        // The master lists the same certificate at a new address.
        listing(&mut p, vec![listed("Roughriders", "FRE2", 2, 8)]);
        assert_eq!(p.live(&kept).map(|l| l.players), Some(2));
        assert_eq!(
            p.target(),
            Some(Target::Pinned(
                "203.0.113.11:47100".to_owned(),
                Some([11; 32]),
                "Roughriders".to_owned()
            ))
        );
        let typed = Saved {
            address: "192.168.7.32".to_owned(),
            fingerprint: None,
            name: "192.168.7.32".to_owned(),
        };
        p.select(Pick::Saved(typed));
        p.join();
        assert_eq!(
            p.pending.clone().unwrap().0,
            ["--connect", "192.168.7.32", "--net-shell"]
        );
        // Another list shown: the pick gives way.
        p.show(List::Recent);
        assert_eq!(p.selected, None);
    }

    /// **Favourites and recent servers are kept** where the callsign is
    /// (`multiplayer.txt`) and read back the same; a direct connect is
    /// remembered as typed.
    #[test]
    fn favourites_and_recent_servers_are_saved_and_read_back() {
        let dir = std::env::temp_dir().join(format!("mercs-net-browser-{}", std::process::id()));
        let file = dir.join("Mercs").join("multiplayer.txt");
        let mut p = page();
        p.name = "Hanson".to_owned();
        listing(&mut p, vec![listed("Roughriders", "FRE2", 2, 8)]);
        p.select(Pick::Listed(p.internet.rows[0].id.clone()));
        p.star_quietly(p.target().unwrap().saved());
        p.join();
        p.address = "192.168.7.32".to_owned();
        p.typed_address();
        p.join();
        p.save_to(&file);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("favourite=203.0.113.11:47100\t0b0b"),
            "{text}"
        );
        assert!(
            text.contains("recent=192.168.7.32\t-\t192.168.7.32\n"),
            "{text}"
        );
        let mut q = page();
        q.load_from(&file);
        assert_eq!(q.name, "Hanson");
        assert_eq!(q.favourites, p.favourites);
        assert_eq!(q.recent, p.recent);
        assert_eq!(q.recent.len(), 2);
        assert_eq!(q.recent[0].address, "192.168.7.32");
        assert_eq!(q.recent[1].name, "Roughriders");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The master is asked only while a list that needs it is shown**:
    /// not with the LAN's list, not with the page closed; the internet's
    /// list asks with the filters, the favourites for every entry.
    #[test]
    fn the_master_is_asked_only_while_its_lists_are_shown() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let asked = Arc::new(AtomicUsize::new(0));
        let mut p = page();
        p.internet = Internet::with_source(
            Box::new(Fixed {
                rows: Ok(vec![listed("Roughriders", "FRE2", 2, 8)]),
                asked: asked.clone(),
            }),
            "http://127.0.0.1:1",
        );
        assert_eq!(p.master_query(), None, "closed");
        p.open = true;
        assert_eq!(p.master_query(), None, "the LAN's list");
        for _ in 0..50 {
            p.tick();
        }
        assert_eq!(p.internet.sent, 0);
        p.show(List::Internet);
        assert_eq!(p.master_query(), Some(p.filters.query()));
        assert_eq!(
            p.master_query().unwrap().version,
            Some(crate::net_browser::listing_version()),
            "this version only, by default"
        );
        p.tick();
        assert_eq!(p.internet.sent, 1);
        let started = Instant::now();
        while p.internet.rows.is_empty() && started.elapsed() < Duration::from_secs(5) {
            p.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(p.listed().len(), 1);
        p.show(List::Favourites);
        assert_eq!(p.master_query(), None);
        p.show(List::Recent);
        assert_eq!(p.master_query(), None);
        p.show(List::Internet);
        p.obscured = true;
        assert_eq!(p.master_query(), None);
        p.obscured = false;
        p.close();
        for _ in 0..50 {
            p.tick();
        }
        assert_eq!(p.internet.sent, 1, "nothing while closed");
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    /// A master whose list the test changes between asks.
    struct Changing(std::sync::Arc<std::sync::Mutex<Vec<Listed>>>);

    impl crate::net_browser::Source for Changing {
        fn fetch(&mut self, _query: &Query) -> Result<Vec<Listed>, crate::net_browser::Failure> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    /// The loop's looks at the page after `from`, one every
    /// [`LOOK_EVERY`] (the page's threads given a moment between), until
    /// one asks for a frame, at most `looks`; when it did.
    fn look_until_frame(p: &mut Page, from: Instant, looks: u32) -> Option<Instant> {
        let mut at = from;
        for _ in 0..looks {
            at += LOOK_EVERY;
            std::thread::sleep(Duration::from_millis(2));
            if p.wants_frame(at) {
                return Some(at);
            }
        }
        None
    }

    /// **The page keeps its own frames coming while it waits on
    /// something** (ADR 0158; round eight's smoke test, in which the page
    /// asked once and never again, its answers drawn only on input): the
    /// first ask, its answer drawn without input; a settled page asks for
    /// no frame but its age line's, once a second; the ask again at 15 s;
    /// a game listed after the first ask drawn and joined; the way in's
    /// stage and its end each drawn.
    #[test]
    fn the_open_page_asks_for_frames_only_while_it_waits_on_something() {
        use crate::net_browser::REFRESH_EVERY;
        let rows = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut p = page();
        p.internet = Internet::with_source(Box::new(Changing(rows.clone())), "http://127.0.0.1:1");
        let t0 = Instant::now();
        assert!(!p.wants_frame(t0), "closed");
        p.open = true;
        p.show(List::Internet);
        p.auto = Some("internet".to_owned());
        assert!(p.wants_frame(t0), "the first ask goes, the page saying so");
        assert_eq!(p.internet.sent, 1);
        assert!(
            !p.wants_frame(t0 + LOOK_EVERY / 2),
            "within a look of the last"
        );
        let answered = look_until_frame(&mut p, t0, 100).expect("the answer drawn without input");
        assert!(p.internet.in_flight.is_none() && p.internet.rows_at.is_some());
        assert!(p.listed().is_empty());
        // Settled: the age line alone changes ("just now", "2 s ago", ...
        // "14 s ago"), and nothing is asked before 15 s.
        let (mut at, mut frames) = (answered, 0);
        while at + LOOK_EVERY < t0 + REFRESH_EVERY {
            at += LOOK_EVERY;
            frames += usize::from(p.wants_frame(at));
        }
        assert_eq!(p.internet.sent, 1, "nothing asked before 15 s");
        assert!((12..=13).contains(&frames), "{frames} frames in 15 s");
        // A game listed after the first ask: asked for at 15 s, with no
        // input, drawn and joined.
        rows.lock()
            .unwrap()
            .push(listed("Roughriders", "FRE2", 2, 8));
        let asked = look_until_frame(&mut p, at, 10).expect("the ask at 15 s");
        assert!(asked >= t0 + REFRESH_EVERY);
        assert_eq!(p.internet.sent, 2);
        let mut at = asked;
        while p.reaching.is_none() {
            at = look_until_frame(&mut p, at, 100).expect("the answer drawn");
        }
        assert_eq!(p.listed().len(), 1);
        // The way in's stage and its end, each drawn without input.
        assert_eq!(
            look_until_frame(&mut p, at, 5),
            None,
            "under way, unchanged"
        );
        let (stage, tx) = {
            let r = p.reaching.as_ref().unwrap();
            (r.stage.clone(), r.tx.clone())
        };
        *stage.lock().unwrap() = mercs_master::reach::Stage::Punching.said();
        let at = look_until_frame(&mut p, at + LOOK_EVERY * 5, 1).expect("the stage drawn");
        tx.send(Err(Notice::new(
            "Could not reach the server",
            ["No.".to_owned()],
        )))
        .unwrap();
        look_until_frame(&mut p, at, 1).expect("the refusal drawn");
        assert!(p.reaching.is_none() && p.refusal.is_some());
        assert!(p.joining().is_none());
        assert!(p.target().is_some(), "the failed join may be retried");
        p.select(Pick::Listed(p.internet.rows[0].id.clone()));
        assert!(p.refusal.is_none(), "a new selection clears the old error");
        p.refusal = Some(Notice::from("Network timeout"));
        p.address = "localhost".to_owned();
        p.typed_address();
        assert!(p.refusal.is_none());
    }

    /// **A join waits for its "joining" line**: a frame is asked for at
    /// once, every pass, until the line is drawn; none after.
    #[test]
    fn a_join_asks_for_the_frame_that_draws_its_line() {
        let mut p = page();
        p.open = true;
        let t0 = Instant::now();
        assert!(!p.wants_frame(t0), "a settled page asks for none");
        p.address = "10.0.0.2".to_owned();
        p.join();
        assert!(
            p.wants_frame(t0 + Duration::from_millis(1)),
            "within a look"
        );
        assert!(p.wants_frame(t0 + Duration::from_millis(2)));
        assert_eq!(p.joining().as_deref(), Some("10.0.0.2"));
        assert!(!p.wants_frame(t0 + LOOK_EVERY * 2), "drawn");
    }

    /// **A LAN game found is drawn without input**: the open page's look
    /// sends the browser's query and reads its reply.
    #[test]
    fn a_lan_reply_is_drawn_without_input() {
        use mercs_net::discovery::{LanResponder, PLAYS_IPV4, ResponderOptions, ServerInfo};
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
        let info = ServerInfo {
            name: "Loop".into(),
            map: "FRE2".into(),
            mode: 1,
            players: 1,
            slots: 8,
            rules: "Enhanced".into(),
            protocol: mercs_net::msg::PROTOCOL_VERSION,
            build: "test".into(),
            game_port: 47100,
            fingerprint: [7; 32],
            game_families: PLAYS_IPV4,
            game_ips: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
            custom_designs: false,
            no_clan: false,
            lobby: None,
        };
        let responder = LanResponder::start(
            ResponderOptions {
                port: 0,
                ipv4: Ipv4Addr::LOCALHOST,
                ipv6: false,
                ipv6_addr: Ipv6Addr::LOCALHOST,
                answer_anyone: false,
            },
            info,
        )
        .unwrap();
        let mut p = page();
        p.open = true;
        p.browser = Some(
            LanBrowser::new(BrowserOptions {
                targets: vec![SocketAddr::new(
                    Ipv4Addr::LOCALHOST.into(),
                    responder.port(),
                )],
                ..BrowserOptions::default()
            })
            .unwrap(),
        );
        look_until_frame(&mut p, Instant::now(), 200).expect("the game drawn without input");
        assert_eq!(p.servers.len(), 1);
        assert_eq!(p.servers[0].info.name, "Loop");
    }

    // ------------------------------------------------ the troubleshooter

    use crate::net_diagnosis::{Lost, Phase, Reason};
    use mercs_net::msg::RefuseReason;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A silent address, as `net_play` tells it: its words name the
    /// address, its diagnosis does not.
    fn no_reply() -> Notice {
        Notice::new(
            "Could not reach the server",
            ["Connecting to 192.168.7.32:47100: timed out.".to_owned()],
        )
        .because(Phase::Connecting, Reason::NoReply)
        .timed(Phase::Seat, Duration::from_millis(10_200))
    }

    fn refused(reason: RefuseReason) -> Notice {
        Notice::new(
            "The server refused to seat you",
            [reason.explain().to_owned()],
        )
        .because(Phase::Handshake, Reason::Refused(reason))
    }

    /// **The page's join comes back failed**, as the shell's loop brings it
    /// back: JOIN pressed, its line drawn, its arguments taken, and
    /// `notice` returned. Answers the arguments the join left with.
    fn failed(p: &mut Page, notice: Notice) -> Vec<String> {
        p.review_seat = true;
        p.join();
        let _ = p.joining();
        let (arguments, _) = p.pending.take().expect("a join under way");
        p.announced = false;
        // Closed while it is brought back: a unit test's page starts no
        // discovery of its own.
        p.open = false;
        p.returned(Some(notice));
        p.open = true;
        arguments
    }

    /// The page's ticks until `done`, for at most five seconds.
    fn tick_until(p: &mut Page, done: impl Fn(&Page) -> bool) -> bool {
        let started = Instant::now();
        let mut drawn = false;
        while !done(p) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the page never got there"
            );
            std::thread::sleep(Duration::from_millis(2));
            drawn |= p.tick_at(Instant::now());
        }
        drawn
    }

    /// **TROUBLESHOOT and BACK**: a failed join carries its diagnosis to
    /// the page; the panel opens and closes; BACK puts the notice away and
    /// keeps the game, the Mech, the callsign and the password.
    #[test]
    fn back_puts_the_notice_away_and_keeps_the_selection() {
        let mut p = page();
        p.address = "192.168.7.32:47100".to_owned();
        p.password = "hunter2".to_owned();
        p.name = "Natasha".to_owned();
        p.mech = 1;
        failed(&mut p, no_reply());
        let diagnosis = p.diagnosis().expect("the failure diagnosed");
        assert_eq!(diagnosis.code(), "connecting/no-reply");
        assert_eq!(diagnosis.elapsed, Some(Duration::from_millis(10_200)));
        assert!(!p.troubleshoot.open, "the panel waits to be asked for");
        assert!(p.retry_available() && p.recheck_available());
        p.troubleshoot(true);
        assert!(p.troubleshoot.open);
        p.troubleshoot(false);
        assert!(!p.troubleshoot.open && p.refusal.is_some());
        p.troubleshoot(true);
        p.dismiss_refusal();
        assert!(p.refusal.is_none() && p.diagnosis().is_none());
        assert!(!p.troubleshoot.open, "the panel goes with its notice");
        assert_eq!(
            p.target(),
            Some(Target::Address("192.168.7.32:47100".to_owned()))
        );
        assert_eq!(
            (p.password.as_str(), p.name.as_str(), p.mech),
            ("hunter2", "Natasha", 1)
        );
        // With no notice there is nothing to troubleshoot or retry.
        p.troubleshoot(true);
        assert!(!p.troubleshoot.open);
        assert!(!p.retry_available() && !p.retry());
        assert!(!p.recheck_available() && !p.start_recheck());
        assert!(p.pending.is_none());
    }

    /// **RETRY is the same join again**: to the game still selected, with
    /// the Mech, the callsign and the password as they stand, and the seat
    /// to be reviewed afresh. A correction typed since rides it.
    #[test]
    fn retry_runs_the_same_join_again_with_the_seat_reviewed_afresh() {
        let mut p = page();
        p.password = "hunter2".to_owned();
        p.name = "Natasha".to_owned();
        p.mech = 1;
        p.servers = vec![found(&["192.168.7.32:47199"], 0, &[])];
        let pick = Pick::Lan(p.servers[0].game_addr);
        p.select(pick.clone());
        let first = failed(&mut p, refused(RefuseReason::Full));
        assert!(!p.review_seat, "the failed join's review is over");
        assert!(p.retry_available());
        p.troubleshoot(true);
        assert!(p.retry());
        assert_eq!(p.selected, Some(pick.clone()));
        assert!(p.review_seat, "the seat is asked for and shown afresh");
        assert!(p.refusal.is_none() && !p.troubleshoot.open);
        let (again, _) = p.pending.clone().expect("the join under way");
        assert_eq!(again, first, "the same request");
        for carried in [
            "192.168.7.32:47100",
            "--fingerprint",
            "Natasha",
            "tbr00std",
            "hunter2",
        ] {
            assert!(again.iter().any(|a| a == carried), "{carried} in {again:?}");
        }
        // Under way: there is nothing to retry.
        assert!(!p.retry_available() && !p.retry());
        // The password refused, corrected, retried: the new one rides.
        let _ = p.joining();
        p.pending = None;
        p.announced = false;
        p.returned(Some(refused(RefuseReason::Password)));
        assert!(p.retry_available(), "after a correction it can change");
        assert!(!p.diagnosis().unwrap().retry_may_help());
        p.password = "mercs".to_owned();
        assert!(p.retry());
        let (corrected, _) = p.pending.clone().unwrap();
        assert_eq!(
            &corrected[corrected.len() - 2..],
            ["--net-password", "mercs"]
        );
        assert_eq!(p.selected, Some(pick));
    }

    /// **A co-op mission's join is its lobby's to make again**: the page
    /// tells the failure and offers BACK, and no RETRY of its own.
    #[test]
    fn no_retry_of_its_own_after_a_co_op_mission_join() {
        let mut p = page();
        p.address = "192.168.7.32:47100".to_owned();
        p.join_with(
            vec!["--connect".to_owned(), "192.168.7.32:47311".to_owned()],
            "the lance's mission".to_owned(),
        );
        assert!(p.pending.take().is_some());
        p.announced = false;
        p.returned(Some(
            Notice::new(
                "Connection to the server lost",
                ["The server stopped answering.".to_owned()],
            )
            .because(Phase::Match, Reason::Lost(Lost::Silent)),
        ));
        assert!(
            p.refusal.is_some() && p.target().is_some(),
            "the failure is told, an address still typed"
        );
        assert!(!p.retry_available() && !p.retry());
        assert!(p.pending.is_none(), "no join left for the mission's port");
        p.dismiss_refusal();
        assert!(p.refusal.is_none());
        // The page's own join afterwards is its own to retry.
        failed(&mut p, no_reply());
        assert!(p.retry_available());
    }

    /// **CHECK AGAIN asks the selected game's address, once**: on its own
    /// thread, one check at a time, and what it found is drawn without
    /// input and written into the summary. A refusal the server gave in
    /// words is not checked: the server answered.
    #[test]
    fn check_again_asks_the_selected_address_once() {
        static ASKED: Mutex<Vec<Target>> = Mutex::new(Vec::new());
        fn answers(target: &Target, _cancel: &AtomicBool) -> Recheck {
            ASKED.lock().unwrap().push(target.clone());
            Recheck::Answered(Duration::from_millis(42))
        }
        let mut p = page();
        p.probe = Some(answers);
        p.address = "192.168.7.32:47100".to_owned();
        failed(&mut p, no_reply());
        let _ = p.tick_at(Instant::now());
        assert!(p.start_recheck());
        assert!(p.rechecking().is_some());
        assert!(
            !p.recheck_available() && !p.start_recheck(),
            "one at a time"
        );
        let drawn = tick_until(&mut p, |p| p.troubleshoot.result.is_some());
        assert!(drawn, "the answer asks for its frame");
        assert_eq!(
            p.troubleshoot.result,
            Some(Recheck::Answered(Duration::from_millis(42)))
        );
        assert!(p.rechecking().is_none() && p.recheck_available());
        assert_eq!(
            *ASKED.lock().unwrap(),
            [Target::Address("192.168.7.32:47100".to_owned())],
            "the selected address, and nothing else"
        );
        assert!(p.summary().unwrap().contains("Checked again: answered\n"));
        // The server said no in words: it answers, and there is nothing
        // for a check to add.
        p.dismiss_refusal();
        failed(&mut p, refused(RefuseReason::Password));
        assert!(!p.recheck_available() && !p.start_recheck());
        assert_eq!(ASKED.lock().unwrap().len(), 1);
    }

    /// A probe that waits to be let go, then says whether it had been
    /// cancelled by then.
    macro_rules! held_probe {
        ($go:ident, $ended:ident, $probe:ident) => {
            static $go: AtomicBool = AtomicBool::new(false);
            static $ended: Mutex<Option<bool>> = Mutex::new(None);
            fn $probe(_target: &Target, cancel: &AtomicBool) -> Recheck {
                let started = Instant::now();
                while !$go.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(20) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                *$ended.lock().unwrap() = Some(cancel.load(Ordering::SeqCst));
                Recheck::Answered(Duration::from_millis(7))
            }
        };
    }

    /// The held probe's thread ended; whether it had been told to stop.
    fn ended(flag: &Mutex<Option<bool>>) -> bool {
        let started = Instant::now();
        loop {
            if let Some(cancelled) = *flag.lock().unwrap() {
                // Its answer is sent after this is set.
                std::thread::sleep(Duration::from_millis(20));
                return cancelled;
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the probe ended"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// **CANCEL CHECK**: the answer is no longer wanted. The probe is told
    /// so, its late answer is never shown, and another check can be asked
    /// for. Closing the panel, BACK and closing the page cancel it too.
    #[test]
    fn a_cancelled_check_shows_nothing_when_its_answer_comes() {
        held_probe!(GO, ENDED, held);
        let mut p = page();
        p.probe = Some(held);
        p.address = "192.168.7.32:47100".to_owned();
        failed(&mut p, no_reply());
        p.troubleshoot(true);
        assert!(p.start_recheck());
        let _ = p.tick_at(Instant::now());
        assert!(p.rechecking().is_some(), "still asking");
        p.cancel_recheck();
        assert!(p.rechecking().is_none());
        assert!(p.recheck_available(), "another may be asked for");
        GO.store(true, Ordering::SeqCst);
        assert!(ended(&ENDED), "the probe was told to stop");
        let _ = p.tick_at(Instant::now());
        assert_eq!(p.troubleshoot.result, None, "a cancelled answer is dropped");
        assert!(p.refusal.is_some() && p.troubleshoot.open);
        // Each way out of the panel cancels the check under way.
        for way in 0..3 {
            p.troubleshoot(true);
            assert!(p.start_recheck(), "way {way}");
            match way {
                0 => p.troubleshoot(false),
                1 => p.dismiss_refusal(),
                _ => p.close(),
            }
            assert!(p.rechecking().is_none(), "way {way}");
            assert_eq!(p.troubleshoot.result, None);
            if way == 1 {
                failed(&mut p, no_reply());
            }
        }
        assert!(!p.troubleshoot.open, "a closed page's panel is closed");
    }

    /// **A late answer for a game no longer selected is dropped**: the
    /// selection changed by the player, and the picked game gone from its
    /// list, while the check was out.
    #[test]
    fn an_answer_for_a_game_no_longer_selected_is_dropped() {
        held_probe!(GO, ENDED, held);
        let mut p = page();
        p.probe = Some(held);
        p.servers = vec![
            found(&["192.168.7.32:47199"], 0, &[]),
            found(&["192.168.7.40:47199"], 0, &[]),
        ];
        let (first, second) = (p.servers[0].game_addr, p.servers[1].game_addr);
        // The game gone from the list while the check is out: the pick
        // gives way, and the answer has no game to be about.
        p.select(Pick::Lan(first));
        failed(&mut p, no_reply());
        assert!(p.start_recheck());
        p.servers.remove(0);
        GO.store(true, Ordering::SeqCst);
        assert!(!ended(&ENDED), "not cancelled: its answer does come");
        let _ = p.tick_at(Instant::now());
        assert_eq!(p.selected, None);
        assert!(p.rechecking().is_none());
        assert_eq!(p.troubleshoot.result, None, "dropped unread");
        // The player picks another game while a check is out.
        GO.store(false, Ordering::SeqCst);
        *ENDED.lock().unwrap() = None;
        p.dismiss_refusal();
        p.select(Pick::Lan(second));
        failed(&mut p, no_reply());
        assert!(p.start_recheck());
        p.address = "192.168.7.99".to_owned();
        p.typed_address();
        assert!(p.rechecking().is_none() && p.refusal.is_none());
        GO.store(true, Ordering::SeqCst);
        assert!(ended(&ENDED), "told to stop when the selection changed");
        let _ = p.tick_at(Instant::now());
        assert_eq!(p.troubleshoot.result, None);
        assert_eq!(p.target(), Some(Target::Address("192.168.7.99".to_owned())));
    }

    /// **The check is bounded**: an answer not here a second past its
    /// limit is not waited for, and reads as no reply with no cause given.
    #[test]
    fn a_check_past_its_limit_reads_as_no_reply() {
        held_probe!(GO, ENDED, held);
        let mut p = page();
        p.probe = Some(held);
        p.address = "192.168.7.32:47100".to_owned();
        failed(&mut p, no_reply());
        assert!(p.start_recheck());
        let now = Instant::now();
        let _ = p.tick_at(now + RECHECK_LIMIT);
        assert!(p.rechecking().is_some(), "within its limit and a second");
        assert!(p.tick_at(now + RECHECK_LIMIT + Duration::from_secs(2)));
        assert!(p.rechecking().is_none());
        assert_eq!(p.troubleshoot.result, Some(Recheck::NoReply));
        assert!(Recheck::NoReply.said().contains("cannot tell why"));
        GO.store(true, Ordering::SeqCst);
        assert!(ended(&ENDED), "and its probe was told to stop");
        let _ = p.tick_at(Instant::now());
        assert_eq!(p.troubleshoot.result, Some(Recheck::NoReply));
    }

    /// **The summary of a page that holds a password, an address, a
    /// callsign, a Mech and a certificate has none of them**, and reaches
    /// the clipboard only on COPY SUMMARY.
    #[test]
    fn the_summary_leaves_out_what_the_page_holds() {
        COPIED.with(|copied| *copied.borrow_mut() = None);
        let mut p = page();
        p.password = "hunter2".to_owned();
        p.name = "Natasha".to_owned();
        p.mech = 1;
        p.servers = vec![found(&["192.168.7.32:47199"], 0, &[])];
        p.servers[0].info.name = "Kell Hounds".to_owned();
        p.servers[0].info.fingerprint = [0xab; 32];
        p.select(Pick::Lan(p.servers[0].game_addr));
        let arguments = failed(&mut p, no_reply());
        assert!(
            arguments.iter().any(|a| a == "hunter2")
                && arguments.iter().any(|a| a.contains("abab")),
            "the join itself carried them: {arguments:?}"
        );
        p.troubleshoot(true);
        let summary = p.summary().expect("a diagnosed failure");
        // Every line but the build's own stamp, which is this binary's.
        let said: String = summary
            .lines()
            .filter(|line| !line.starts_with("Build: "))
            .collect::<Vec<_>>()
            .join("\n");
        for held in [
            "hunter2",
            "Natasha",
            "192.168",
            "47100",
            "47199",
            "Kell",
            "abab",
            "tbr00std",
            "Timber",
            "Pilot 1A2B",
        ] {
            assert!(!said.contains(held), "{held} in {said}");
        }
        assert!(summary.starts_with("OpenMercs connection summary\nBuild: "));
        assert!(
            summary.contains("Reason: connecting/no-reply\n"),
            "{summary}"
        );
        assert!(summary.contains("Elapsed: 10.2 s\n"), "{summary}");
        assert!(summary.contains("Check with the host that the server is running."));
        assert_eq!(
            COPIED.with(|copied| copied.borrow().clone()),
            None,
            "nothing is copied by showing it"
        );
        assert!(!p.troubleshoot.copied);
        assert!(p.copy_summary());
        assert!(p.troubleshoot.copied);
        assert_eq!(COPIED.with(|copied| copied.borrow().clone()), Some(summary));
        // The panel reopened says nothing was copied since.
        p.troubleshoot(false);
        p.troubleshoot(true);
        assert!(!p.troubleshoot.copied);
        // A notice that is no diagnosed failure has no summary to copy.
        p.refusal = Some(Notice::from("The match ended."));
        COPIED.with(|copied| *copied.borrow_mut() = None);
        assert!(p.summary().is_none() && !p.copy_summary());
        assert_eq!(COPIED.with(|copied| copied.borrow().clone()), None);
    }
}
