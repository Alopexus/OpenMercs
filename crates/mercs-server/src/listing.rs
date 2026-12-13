//! **The dedicated server on the master's list** (ADR 0157; the
//! multiplayer plan's phase 5; `tools/master-server/PROTOCOL.md`, *What the
//! game's side needs to do*, the server's steps 1, 3 and 5).
//!
//! Opt-in: `--master on` (the master [`mercs_master::master_url`] names:
//! `MERCS_MASTER_URL`, else `https://master.openmercs.com`) or `--master
//! <url>`, on the command line or as `master on` (`master <url>`) in a
//! `--config` file. On a thread of its own, never the match's:
//!
//! - it **registers** once the host has published its first status: the
//!   server's name, its game port, the mode (`melee` or `team`), the map,
//!   the pilot slots, the rules, [`mercs_master::listing_version`] and the
//!   certificate's fingerprint;
//! - it **heartbeats** every `heartbeat_s` the master asks for, with the
//!   pilots seated, the map, the state (`lobby` with nobody seated,
//!   `playing`, `debrief` once the match is over) and `reached`: whether a
//!   client completed a connection since the heartbeat before
//!   ([`crate::status::ServerStatus::connections`] grew);
//! - it **registers again** on `not_found`, `address_changed` and
//!   `bad_signature`; waits `Retry-After` on `too_frequent` and the other
//!   429s and 503s; retries at the next interval on a 5xx or a network
//!   error (and on a heartbeat's other refusals, one line a streak); stops
//!   trying on `banned` or a registration's refused fields (a line says
//!   why); the match runs on regardless;
//! - it **removes itself** when the server stops: `end` (once the match
//!   is over and the host stops), `quit`, Ctrl+C (the full-screen console's
//!   own; under the plain console, and on a Unix `SIGTERM`, this module's
//!   handler, which stops the host as `quit` does; a second Ctrl+C ends
//!   the process at once).
//!
//! Its state is the status's [`Listing`] (the full-screen console's match
//! pane, `status`), and every line goes through [`say!`](crate::say).
//!
//! **Through the host's router** (ADR 0160, [`crate::nat`]): before it
//! registers, two STUN queries from the game port give the public address
//! and port, which is the port registered; the rendezvous socket stays open
//! while listed (PROTOCOL.md's server steps 2 and 4), a punch from the game
//! port toward each client the master introduces; the checks' verdict is
//! the status's [`crate::nat::Reach`]. **Port mapping** (ADR 0162,
//! [`crate::mapping`]): with `--master` (or `--portmap on`), a thread of
//! its own asks the router to forward the game port; a mapped port is the
//! one registered, and the mapping is deleted when the listing ends.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use mercs_master::http::HttpOptions;
use mercs_master::protocol::{Action, MODE_FREE_FOR_ALL, MODE_TEAM, NAME_MAX_CHARS};
use mercs_master::{Heartbeat, Listing as Place, Master, MasterError, Registration, ServerState};
use mercs_net::transport::SidePort;

use crate::cli::Args;
use crate::host::{HostHandle, HostWatch};
use crate::mapping::{self, Mapper, PortMap};
use crate::nat::{self, NatConfig, Reach};
use crate::status::{Listing, ServerStatus};

/// How long the first status may take to come (the host publishes four
/// times a second).
const FIRST_STATUS: Duration = Duration::from_secs(10);

/// How long the shutdown waits for the removal before the process goes on
/// without it (the entry then expires in 90 s).
const REMOVAL_WAIT: Duration = Duration::from_secs(8);

/// **The listing's settings.**
#[derive(Debug, Clone)]
pub struct ListingConfig {
    /// The master's base address.
    pub url: String,
    /// The certificate's SHA-256, which the browser pins.
    pub fingerprint: [u8; 32],
    /// The wait before trying again when the master has not been reached
    /// yet (and so has named no interval); its own `heartbeat_s` after.
    pub retry: Duration,
    /// The connection's limits for every call.
    pub http: HttpOptions,
    /// The removal's whole exchange at most this long.
    pub removal_deadline: Duration,
    /// STUN and the hole punching (ADR 0160).
    pub nat: NatConfig,
}

impl ListingConfig {
    #[must_use]
    pub fn new(url: &str, fingerprint: [u8; 32]) -> Self {
        Self {
            url: url.to_owned(),
            fingerprint,
            retry: Duration::from_secs(30),
            http: HttpOptions {
                connect_timeout: Duration::from_secs(5),
                io_timeout: Duration::from_secs(10),
                deadline: Duration::from_secs(15),
                ..HttpOptions::default()
            },
            removal_deadline: Duration::from_secs(5),
            nat: NatConfig::from_option(None),
        }
    }
}

/// **The master `--master` names**: `on` for
/// [`mercs_master::master_url`]'s, else the address given; none without
/// the option (or with a config file's `master off`).
pub fn master_option(args: &Args) -> Result<Option<String>, String> {
    let Some(value) = args.get("master") else {
        return Ok(None);
    };
    let url = match value.trim() {
        "on" | "true" | "yes" | "default" => mercs_master::master_url(),
        url => url.to_owned(),
    };
    mercs_master::http::Url::parse(&url).map_err(|e| format!("--master: {e}"))?;
    Ok(Some(url))
}

/// **What the listing reads of the server** at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub name: String,
    pub port: u16,
    pub mode: &'static str,
    pub map: String,
    pub slots: u8,
    pub rules: String,
    pub players: u8,
    pub state: ServerState,
    /// Whether a join must give the host's password (the browser draws a
    /// lock; a master from before the field lists none).
    pub locked: bool,
    /// Connections completed since the server started.
    pub connections: u64,
}

impl Facts {
    /// The facts of a published status; none before the host's first.
    #[must_use]
    pub fn of(status: &ServerStatus) -> Option<Self> {
        if status.name.is_empty() {
            return None;
        }
        let slots = u8::try_from(status.pilot_slots.clamp(1, 32)).unwrap_or(32);
        let players = u8::try_from(status.pilots()).unwrap_or(u8::MAX).min(slots);
        Some(Self {
            name: listed_name(&status.name),
            port: status.address.map_or(0, |a| a.port()),
            mode: if status.team_game {
                MODE_TEAM
            } else {
                MODE_FREE_FOR_ALL
            },
            map: status.map.clone(),
            slots,
            rules: if status.rules.is_empty() {
                "custom".to_owned()
            } else {
                status.rules.clone()
            },
            players,
            state: if status.over {
                ServerState::Debrief
            } else if players == 0 {
                ServerState::Lobby
            } else {
                ServerState::Playing
            },
            locked: status.password,
            connections: status.connections,
        })
    }

    fn registration(&self, fingerprint: &[u8; 32]) -> Registration {
        Registration {
            name: self.name.clone(),
            port: self.port,
            mode: self.mode.to_owned(),
            map: self.map.clone(),
            slots: self.slots,
            rules: self.rules.clone(),
            version: mercs_master::listing_version(),
            fingerprint: mercs_master::sign::hex(fingerprint),
            players: self.players,
            state: self.state,
            locked: self.locked,
        }
    }
}

/// **The name as the master takes it**: control characters dropped, white
/// space at its ends trimmed, at most 48 characters; `OpenMercs` when
/// nothing is left.
#[must_use]
pub fn listed_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control()).collect();
    let cut: String = clean.trim().chars().take(NAME_MAX_CHARS).collect();
    let cut = cut.trim_end();
    if cut.is_empty() {
        "OpenMercs".to_owned()
    } else {
        cut.to_owned()
    }
}

/// **The listing's state as the status shows it, and when it was set**
/// (the age of a listed server's last heartbeat is read from it).
#[derive(Debug, Clone, Default)]
pub struct ListingNow {
    pub state: Listing,
    pub at: Option<Instant>,
    /// Whether internet players can reach the server (ADR 0160); none
    /// before the checks, or without a game port to ask from.
    pub reach: Option<Reach>,
    /// The router's mapping of the game port (ADR 0162), as its thread
    /// last set it; none when not asked.
    pub mapping: Option<PortMap>,
}

impl ListingNow {
    /// The state as of `now`, a listed server's heartbeat age filled in.
    #[must_use]
    pub fn as_of(&self, now: Instant) -> Listing {
        match &self.state {
            Listing::Listed { master, id, .. } => Listing::Listed {
                master: master.clone(),
                id: id.clone(),
                heartbeat_age_s: self
                    .at
                    .map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f64()),
            },
            other => other.clone(),
        }
    }
}

/// A stop the listing's thread (and the mapping's) waits on.
#[derive(Default)]
pub(crate) struct Stop {
    stopped: Mutex<bool>,
    wake: Condvar,
}

impl Stop {
    pub(crate) fn set(&self) {
        *self
            .stopped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.wake.notify_all();
    }

    pub(crate) fn is_set(&self) -> bool {
        *self
            .stopped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Wait `d` (none: until stopped), or until stopped: whether stopped.
    pub(crate) fn wait(&self, d: Option<Duration>) -> bool {
        let until = d.and_then(|d| Instant::now().checked_add(d));
        let mut stopped = self
            .stopped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if *stopped {
                return true;
            }
            let left = match until {
                Some(until) => until.saturating_duration_since(Instant::now()),
                None => Duration::from_secs(3600),
            };
            if left.is_zero() {
                return false;
            }
            stopped = self
                .wake
                .wait_timeout(stopped, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
}

/// What the listing's thread reads and writes through: the server's
/// facts, and where its state goes.
pub struct Hooks {
    pub facts: Box<dyn FnMut() -> Option<Facts> + Send>,
    pub state: Arc<Mutex<ListingNow>>,
    /// The game port beside quinn, for STUN and the punches (ADR 0160);
    /// none for no checks and no rendezvous.
    pub side: Option<SidePort>,
}

/// **The running listing**: dropping it (or [`Self::finish`]) removes the
/// server from the list, deletes the router's mapping (ADR 0162) and ends
/// the threads. Without `--master` it is the checks' thread alone
/// (`--stun`, `--portmap on`).
pub struct ListingThread {
    stop: Arc<Stop>,
    done: mpsc::Receiver<()>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Boxed: the server window keeps this in a phase of its own.
    mapper: Option<Box<Mapper>>,
}

impl ListingThread {
    /// Remove the server and wait for the thread, at most [`REMOVAL_WAIT`].
    pub fn finish(mut self) {
        self.end();
    }

    fn end(&mut self) {
        self.stop.set();
        // The mapping's deletion beside the removal.
        if let Some(m) = &self.mapper {
            m.stop();
        }
        if let Some(t) = self.thread.take() {
            if self.done.recv_timeout(REMOVAL_WAIT).is_ok() {
                let _ = t.join();
            } else {
                crate::say!(
                    "mercs-server: master: the removal did not finish in time; the entry expires in 90 s"
                );
            }
        }
        if let Some(m) = self.mapper.take() {
            m.finish();
        }
    }
}

impl Drop for ListingThread {
    fn drop(&mut self) {
        self.end();
    }
}

/// **The bin's one call**: with `--master`, start listing the server
/// `handle` runs (and, unless `--portmap off`, mapping its port); without,
/// the checks alone when `--stun` or `--portmap on` asks for them, else
/// nothing.
pub fn start(args: &Args, handle: &HostHandle) -> Result<Option<ListingThread>, String> {
    let master = master_option(args)?;
    let portmap = mapping::config_for(
        mapping::option(args)?,
        master.is_some(),
        handle.local_addr().ip(),
    );
    let Some(url) = master else {
        // `--stun` alone: the router's checks once, unlisted (ADR 0160);
        // `--portmap on`: the mapping too (ADR 0162).
        let stun = args
            .get("stun")
            .filter(|s| !matches!(s.trim(), "off" | "none"));
        if stun.is_none() && portmap.is_none() {
            nat::check_local(&handle.side());
            return Ok(None);
        }
        let mut nat = NatConfig::from_option(args.get("stun"));
        let mapped = portmap.is_some();
        nat.portmap = portmap;
        let watch = handle.watch();
        let unlisted = spawn_unlisted(nat, handle.side(), watch.listing())?;
        if mapped {
            // Ctrl+C stops the server, so the mapping is deleted.
            watch_interrupts(watch);
        }
        return Ok(Some(unlisted));
    };
    let watch = handle.watch();
    let mut config = ListingConfig::new(&url, handle.fingerprint());
    config.nat = NatConfig::from_option(args.get("stun"));
    config.nat.portmap = portmap;
    let facts_watch = watch.clone();
    let hooks = Hooks {
        facts: Box::new(move || Facts::of(&facts_watch.status())),
        state: watch.listing(),
        side: Some(handle.side()),
    };
    let listing = spawn(config, hooks)?;
    watch_interrupts(watch);
    Ok(Some(listing))
}

/// **Ctrl+C stops the server** as `quit` does, so the listing removes it
/// (the plain console; the full-screen one reads Ctrl+C as a key): this
/// module's handler counts it, and a thread of its own stops the host,
/// until the host stops.
fn watch_interrupts(watch: HostWatch) {
    install_interrupt();
    let spawned = std::thread::Builder::new()
        .name("mercs-server interrupt".into())
        .spawn(move || {
            while !watch.stopping() {
                if take_interrupt() {
                    crate::say!("mercs-server: stopping (Ctrl+C)");
                    crate::log::to_file("console: Ctrl+C");
                    watch.stop();
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    if let Err(e) = spawned {
        crate::say!("mercs-server: Ctrl+C will not remove the listing: {e}");
    }
}

/// **The router's mapping**, when `nat` asks for one and the game port
/// may ask (ADR 0162).
fn spawn_mapper(
    nat: &NatConfig,
    side: Option<&SidePort>,
    state: &Arc<Mutex<ListingNow>>,
) -> Result<Option<Box<Mapper>>, String> {
    match (&nat.portmap, side) {
        (Some(config), Some(side)) => {
            Mapper::spawn(config.clone(), side.local_addr(), state.clone()).map(|m| m.map(Box::new))
        }
        _ => Ok(None),
    }
}

/// **The checks without a listing** (`--stun`, `--portmap on`): STUN and
/// the mapping's first answer, then the mapping followed until the stop.
pub fn spawn_unlisted(
    nat: NatConfig,
    side: SidePort,
    state: Arc<Mutex<ListingNow>>,
) -> Result<ListingThread, String> {
    let mapper = spawn_mapper(&nat, Some(&side), &state)?;
    let stop = Arc::new(Stop::default());
    let (done_tx, done) = mpsc::channel();
    let thread = {
        let stop = stop.clone();
        let mut through = nat::Through::new(Some(side), nat, state);
        std::thread::Builder::new()
            .name("mercs-server stun".into())
            .spawn(move || {
                through.check();
                while !stop.wait(Some(Duration::from_secs(1))) {
                    let _ = through.follow_mapping();
                }
                let _ = through.follow_mapping();
                let _ = done_tx.send(());
            })
            .map_err(|e| format!("the STUN check's thread: {e}"))?
    };
    Ok(ListingThread {
        stop,
        done,
        thread: Some(thread),
        mapper,
    })
}

/// **Start the listing's thread** (and the mapping's, when
/// [`NatConfig::portmap`] asks).
pub fn spawn(config: ListingConfig, hooks: Hooks) -> Result<ListingThread, String> {
    let master = Master::with_options(&config.url, config.http.clone())
        .map_err(|e| format!("--master {}: {e}", config.url))?;
    let remover = Master::with_options(
        &config.url,
        HttpOptions {
            deadline: config.removal_deadline,
            ..config.http.clone()
        },
    )
    .map_err(|e| format!("--master {}: {e}", config.url))?;
    let mapper = spawn_mapper(&config.nat, hooks.side.as_ref(), &hooks.state)?;
    let stop = Arc::new(Stop::default());
    let (done_tx, done) = mpsc::channel();
    let thread = {
        let stop = stop.clone();
        std::thread::Builder::new()
            .name("mercs-server master".into())
            .spawn(move || {
                run(&master, &remover, &config, hooks, &stop);
                let _ = done_tx.send(());
            })
            .map_err(|e| format!("the master's thread: {e}"))?
    };
    Ok(ListingThread {
        stop,
        done,
        thread: Some(thread),
        mapper,
    })
}

/// The listing's loop, until stopped; then the removal.
fn run(master: &Master, remover: &Master, config: &ListingConfig, mut hooks: Hooks, stop: &Stop) {
    let url = master.url().to_string();
    let set = |state: Listing| {
        let mut now = hooks
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        now.state = state;
        now.at = Some(Instant::now());
    };
    set(Listing::Registering {
        master: url.clone(),
    });
    // The first status.
    let started = Instant::now();
    let mut facts = loop {
        if let Some(f) = (hooks.facts)() {
            break f;
        }
        if started.elapsed() > FIRST_STATUS {
            set(Listing::Failed {
                master: url.clone(),
                error: "the host published no status".into(),
            });
            crate::say!("mercs-server: master: the host published no status; not listed");
            stop.wait(None);
            return;
        }
        if stop.wait(Some(Duration::from_millis(100))) {
            return;
        }
    };
    crate::say!(
        "mercs-server: master: listing {:?} at {url} as version {}",
        facts.name,
        mercs_master::listing_version()
    );
    let mut through =
        nat::Through::new(hooks.side.clone(), config.nat.clone(), hooks.state.clone());
    through.check();
    let mut place: Option<Place> = None;
    // Connections counted at the last heartbeat (or registration).
    let mut connections_then = facts.connections;
    // Whether the last call failed, so a streak of failures says one line.
    let mut failing = false;
    loop {
        if stop.is_set() {
            break;
        }
        if let Some(f) = (hooks.facts)() {
            facts = f;
        }
        if let Some(port) = through.listed_port {
            facts.port = port;
        }
        let wait = match place.as_mut() {
            None => match master.register(&facts.registration(&config.fingerprint)) {
                Ok(p) => {
                    crate::say!(
                        "mercs-server: master: listed as {} (the master sees {}; a heartbeat every {} s)",
                        p.id,
                        p.address,
                        p.heartbeat_s
                    );
                    connections_then = facts.connections;
                    failing = false;
                    set(Listing::Listed {
                        master: url.clone(),
                        id: p.id.clone(),
                        heartbeat_age_s: 0.0,
                    });
                    through.registered(&p.address);
                    let interval = p.interval();
                    place = Some(p);
                    Some(interval)
                }
                Err(e) => refused(&e, "registering", config.retry, &url, &set, &mut failing),
            },
            Some(p) => {
                let heartbeat = Heartbeat {
                    players: facts.players,
                    map: facts.map.clone(),
                    state: facts.state,
                    reached: facts.connections > connections_then,
                };
                match master.heartbeat(p, &heartbeat) {
                    Ok(_) => {
                        connections_then = facts.connections;
                        if failing {
                            crate::say!("mercs-server: master: heard again; listed as {}", p.id);
                        }
                        failing = false;
                        set(Listing::Listed {
                            master: url.clone(),
                            id: p.id.clone(),
                            heartbeat_age_s: 0.0,
                        });
                        Some(p.interval())
                    }
                    Err(e) => match e.code().map(|c| c.action(e_status(&e))) {
                        Some(Action::Register) => {
                            crate::say!(
                                "mercs-server: master: the heartbeat was refused ({}); registering again",
                                e.code().map_or("", |c| c.as_str())
                            );
                            place = None;
                            set(Listing::Registering {
                                master: url.clone(),
                            });
                            Some(Duration::ZERO)
                        }
                        Some(Action::LaterTimestamp) => {
                            // The next timestamp is later anyway: try at
                            // the next interval.
                            Some(p.interval())
                        }
                        _ => {
                            let interval = p.interval();
                            refused(&e, HEARTBEAT, interval, &url, &set, &mut failing)
                        }
                    },
                }
            }
        };
        let Some(wait) = wait else {
            // Given up: wait for the stop alone.
            stop.wait(None);
            break;
        };
        let Some(p) = place.as_mut() else {
            if stop.wait(Some(wait)) {
                break;
            }
            continue;
        };
        // Listed: the rendezvous kept open, and STUN asked again, while
        // the heartbeat waits.
        match through.wait(master, p, wait, &|| stop.is_set(), &|d| stop.wait(Some(d))) {
            nat::Waited::Stopped => break,
            nat::Waited::Elapsed => {}
            nat::Waited::Register(why) => {
                crate::say!("mercs-server: master: {why}; registering again");
                place = None;
                set(Listing::Registering {
                    master: url.clone(),
                });
            }
            nat::Waited::Moved { from, to } => {
                crate::say!(
                    "mercs-server: internet: the router moved the game port from {from} to {to}; listing it again"
                );
                if let Some(mut old) = place.take() {
                    let _ = remover.remove(&mut old);
                }
                set(Listing::Registering {
                    master: url.clone(),
                });
            }
            nat::Waited::Relist(why) => {
                crate::say!("mercs-server: internet: {why}; listing it again");
                if let Some(mut old) = place.take() {
                    let _ = remover.remove(&mut old);
                }
                set(Listing::Registering {
                    master: url.clone(),
                });
            }
        }
    }
    through.keeper.reset();
    // The removal.
    if let Some(mut p) = place {
        match remover.remove(&mut p) {
            Ok(()) => crate::say!("mercs-server: master: removed {} from the list", p.id),
            Err(e) => crate::say!(
                "mercs-server: master: the removal failed ({e}); the entry expires in {} s",
                p.expires_in_s
            ),
        }
    }
    set(Listing::Off);
    REMOVED.store(true, Ordering::Relaxed);
}

/// What a heartbeat's refusal says it was.
const HEARTBEAT: &str = "heartbeat";

fn e_status(e: &MasterError) -> u16 {
    match e {
        MasterError::Refused(r) => r.status,
        MasterError::Unexpected { status, .. } => *status,
        _ => 0,
    }
}

/// **A failed call**: its line (once a streak), the state, and the wait
/// before the next try; none when the listing gives up.
fn refused(
    e: &MasterError,
    what: &str,
    interval: Duration,
    url: &str,
    set: &dyn Fn(Listing),
    failing: &mut bool,
) -> Option<Duration> {
    let action = e.code().map(|c| c.action(e_status(e)));
    let (wait, why) = match action {
        Some(Action::Wait) => (
            Some(
                e.retry_after()
                    .unwrap_or(interval)
                    .max(Duration::from_secs(1)),
            ),
            "waiting as the master asks",
        ),
        _ if e.transient() => (Some(interval), "the server runs on and tries again"),
        Some(Action::CheckClock) => (Some(interval), "check this machine's clock; trying again"),
        Some(Action::Stop) => (None, "not listed; the master's ban list holds this server"),
        // A heartbeat's own fault (players over the slots, say) passes
        // with the facts; its place stays, so try at the next interval.
        _ if what == HEARTBEAT => (Some(interval), "trying again at the next heartbeat"),
        _ => (None, "not listed (a refusal of the server's own fields)"),
    };
    let error = format!("{what}: {e}");
    if !*failing || wait.is_none() {
        crate::say!(
            "mercs-server: master: {error}; {why}{}",
            wait.map_or_else(String::new, |w| format!(" in {} s", w.as_secs()))
        );
    }
    *failing = true;
    set(Listing::Failed {
        master: url.to_owned(),
        error,
    });
    wait
}

// ------------------------------------------------------------ interrupts

/// Interrupts (Ctrl+C, Ctrl+Break, `SIGINT`, `SIGTERM`) since the start.
static INTERRUPTS: AtomicU8 = AtomicU8::new(0);
/// Whether the listing has removed itself (a closing console waits for it).
static REMOVED: AtomicBool = AtomicBool::new(false);
/// Whether the listing's handler has taken an interrupt it has not acted on.
static PENDING: AtomicBool = AtomicBool::new(false);

fn take_interrupt() -> bool {
    PENDING.swap(false, Ordering::Relaxed)
}

/// **Take Ctrl+C** while the server lists itself, so it can remove itself:
/// the first stops the server as `quit` does, the second ends the process
/// at once. The full-screen console reads Ctrl+C as a key and never sees
/// this.
fn install_interrupt() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(platform::install);
}

/// The handler's own work: count, and say whether to end at once.
fn interrupted() -> bool {
    let before = INTERRUPTS.fetch_add(1, Ordering::Relaxed);
    PENDING.store(true, Ordering::Relaxed);
    before > 0
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::Console::{
        CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, SetConsoleCtrlHandler,
    };

    unsafe extern "system" fn handler(kind: u32) -> windows_sys::core::BOOL {
        match kind {
            // A second one: FALSE, and Windows' own handler ends the
            // process.
            CTRL_C_EVENT | CTRL_BREAK_EVENT => i32::from(!super::interrupted()),
            // The console's window closing: Windows ends the process once
            // this returns, so wait (at most 4.5 s of its 5) for the
            // removal.
            CTRL_CLOSE_EVENT => {
                super::interrupted();
                for _ in 0..45 {
                    if super::REMOVED.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                1
            }
            _ => 0,
        }
    }

    pub fn install() {
        // SAFETY: a handler with the routine's signature, added once.
        unsafe {
            SetConsoleCtrlHandler(Some(handler), 1);
        }
    }
}

#[cfg(unix)]
mod platform {
    extern "C" fn handler(_signal: libc::c_int) {
        if super::interrupted() {
            // SAFETY: `_exit` is async-signal-safe.
            unsafe { libc::_exit(130) };
        }
    }

    pub fn install() {
        // SAFETY: a handler that touches atomics alone (and `_exit`).
        unsafe {
            libc::signal(
                libc::SIGINT,
                handler as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
            libc::signal(
                libc::SIGTERM,
                handler as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod platform {
    pub fn install() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_master::stand_in::{Answer, Seen, StandIn};

    /// A stand-in master that registers, heartbeats with an interval of
    /// one second, removes, and answers `not_found` to the heartbeats
    /// `lose` names (counting from 1); its calls in order.
    fn master(lose: &'static [usize]) -> StandIn {
        let beats = Arc::new(Mutex::new(0usize));
        let ids = Arc::new(Mutex::new(0usize));
        StandIn::start(move |req: &Seen| match req.method.as_str() {
            "POST" => {
                let mut ids = ids.lock().unwrap();
                *ids += 1;
                Answer::json(
                    201,
                    format!(
                        r#"{{"id":"{:032x}","secret":"{}","address":"127.0.0.1","heartbeat_s":1,"expires_in_s":90}}"#,
                        *ids,
                        "11".repeat(32)
                    ),
                )
            }
            "PUT" => {
                let mut beats = beats.lock().unwrap();
                *beats += 1;
                if lose.contains(&beats) {
                    Answer::error(404, "not_found")
                } else {
                    Answer::json(200, r#"{"next_heartbeat_s":1,"expires_in_s":90}"#.into())
                }
            }
            "DELETE" => Answer::json(200, r#"{"removed":true}"#.into()),
            _ => Answer::error(405, "method_not_allowed"),
        })
        .unwrap()
    }

    fn facts(players: u8, connections: u64) -> Facts {
        Facts {
            name: "Loopback".into(),
            port: 47100,
            mode: MODE_FREE_FOR_ALL,
            map: "FRE2".into(),
            slots: 4,
            rules: "enhanced".into(),
            players,
            state: if players == 0 {
                ServerState::Lobby
            } else {
                ServerState::Playing
            },
            locked: false,
            connections,
        }
    }

    /// The facts a test moves on: a client joins, which counts a
    /// connection and seats a pilot.
    fn hooks(live: Arc<Mutex<Facts>>, state: Arc<Mutex<ListingNow>>) -> Hooks {
        Hooks {
            facts: Box::new(move || Some(live.lock().unwrap().clone())),
            state,
            side: None,
        }
    }

    fn calls(s: &StandIn) -> Vec<String> {
        s.requests()
            .iter()
            .map(|r| match r.method.as_str() {
                "PUT" => format!(
                    "PUT players {} reached {}",
                    r.json()["players"],
                    r.json()["reached"]
                ),
                m => m.to_owned(),
            })
            .collect()
    }

    fn wait_for(s: &StandIn, n: usize) {
        let until = Instant::now() + Duration::from_secs(20);
        while s.requests().len() < n {
            assert!(Instant::now() < until, "{:?}", calls(s));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn it_registers_heartbeats_with_reached_and_removes_itself() {
        let s = master(&[]);
        let live = Arc::new(Mutex::new(facts(0, 0)));
        let state: Arc<Mutex<ListingNow>> = Arc::default();
        let t = spawn(
            ListingConfig::new(&s.url(), [0xab; 32]),
            hooks(live.clone(), state.clone()),
        )
        .unwrap();
        wait_for(&s, 2);
        assert!(matches!(
            state.lock().unwrap().as_of(Instant::now()),
            Listing::Listed { ref id, .. } if id.ends_with('1')
        ));
        // A client reaches it and is seated.
        *live.lock().unwrap() = facts(1, 1);
        wait_for(&s, 4);
        t.finish();
        let c = calls(&s);
        assert_eq!(c[0], "POST");
        assert_eq!(c[1], "PUT players 0 reached false");
        let joined = c
            .iter()
            .position(|c| c == "PUT players 1 reached true")
            .expect("reached");
        // Reached once, for the heartbeat after the join alone.
        assert_eq!(
            c[joined + 1..]
                .iter()
                .filter(|c| c.contains("reached true"))
                .count(),
            0,
            "{c:?}"
        );
        assert_eq!(c.last().map(String::as_str), Some("DELETE"), "{c:?}");
        // The registration's body.
        let reg = s.requests()[0].json();
        assert_eq!(reg["name"], "Loopback");
        assert_eq!(reg["port"], 47100);
        assert_eq!(reg["mode"], "melee");
        assert_eq!(reg["map"], "FRE2");
        assert_eq!(reg["slots"], 4);
        assert_eq!(reg["rules"], "enhanced");
        assert_eq!(reg["version"], mercs_master::listing_version());
        assert_eq!(reg["fingerprint"], "ab".repeat(32));
        assert_eq!(reg["state"], "lobby");
        assert_eq!(state.lock().unwrap().state, Listing::Off);
    }

    #[test]
    fn it_registers_again_on_not_found() {
        let s = master(&[2]);
        let live = Arc::new(Mutex::new(facts(0, 0)));
        let state: Arc<Mutex<ListingNow>> = Arc::default();
        let t = spawn(
            ListingConfig::new(&s.url(), [1; 32]),
            hooks(live, state.clone()),
        )
        .unwrap();
        wait_for(&s, 5);
        t.finish();
        let c = calls(&s);
        assert_eq!(
            &c[..4],
            [
                "POST",
                "PUT players 0 reached false",
                "PUT players 0 reached false",
                "POST"
            ],
            "{c:?}"
        );
        // The removal is the new id's.
        let last = s.requests().last().cloned().unwrap();
        assert_eq!(
            (last.method.as_str(), last.path.as_str()),
            ("DELETE", "/v1/servers/00000000000000000000000000000002")
        );
    }

    #[test]
    fn a_master_not_there_leaves_the_server_running_and_retries() {
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let live = Arc::new(Mutex::new(facts(0, 0)));
        let state: Arc<Mutex<ListingNow>> = Arc::default();
        let mut config = ListingConfig::new(&format!("http://127.0.0.1:{port}"), [1; 32]);
        config.retry = Duration::from_millis(300);
        let t = spawn(config, hooks(live, state.clone())).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Listing::Failed { error, .. } = &state.lock().unwrap().state {
                assert!(error.starts_with("registering: no connection"), "{error}");
                break;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(20));
        }
        let t0 = Instant::now();
        t.finish();
        assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
    }

    #[test]
    fn too_frequent_waits_and_banned_gives_up() {
        let s = StandIn::start(|req: &Seen| match req.method.as_str() {
            "POST" => Answer::error(403, "banned"),
            _ => Answer::error(405, "method_not_allowed"),
        })
        .unwrap();
        let state: Arc<Mutex<ListingNow>> = Arc::default();
        let t = spawn(
            ListingConfig::new(&s.url(), [1; 32]),
            hooks(Arc::new(Mutex::new(facts(0, 0))), state.clone()),
        )
        .unwrap();
        wait_for(&s, 1);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(s.requests().len(), 1, "no retry after a ban");
        assert!(
            matches!(&state.lock().unwrap().state, Listing::Failed { error, .. } if error.contains("banned"))
        );
        t.finish();
        // too_frequent: the next heartbeat after Retry-After.
        let beats = Arc::new(Mutex::new(0usize));
        let s = StandIn::start(move |req: &Seen| match req.method.as_str() {
            "POST" => Answer::json(
                201,
                format!(r#"{{"id":"{:032x}","secret":"{}","address":"127.0.0.1","heartbeat_s":1,"expires_in_s":90}}"#, 7, "22".repeat(32)),
            ),
            "PUT" => {
                let mut b = beats.lock().unwrap();
                *b += 1;
                if *b == 1 {
                    Answer {
                        headers: vec![("Retry-After".into(), "2".into())],
                        ..Answer::error(429, "too_frequent")
                    }
                } else {
                    Answer::json(200, r#"{"next_heartbeat_s":1,"expires_in_s":90}"#.into())
                }
            }
            _ => Answer::json(200, r#"{"removed":true}"#.into()),
        })
        .unwrap();
        let t = spawn(
            ListingConfig::new(&s.url(), [1; 32]),
            hooks(Arc::new(Mutex::new(facts(0, 0))), Arc::default()),
        )
        .unwrap();
        wait_for(&s, 3);
        t.finish();
        let r = s.requests();
        assert_eq!(r[1].method, "PUT");
        assert_eq!(r[2].method, "PUT");
        let gap = r.len();
        assert!(gap >= 3);
        assert_eq!(r.last().unwrap().method, "DELETE");
        // No re-registration: too_frequent keeps the place.
        assert_eq!(r.iter().filter(|r| r.method == "POST").count(), 1);
    }

    #[test]
    fn the_status_says_the_listing() {
        let a = ServerStatus {
            name: "S".into(),
            map: "FRE2".into(),
            pilot_slots: 4,
            address: Some("127.0.0.1:47100".parse().unwrap()),
            connections: 3,
            ..ServerStatus::default()
        };
        let f = Facts::of(&a).unwrap();
        assert_eq!(
            (f.port, f.slots, f.players, f.state, f.rules.as_str()),
            (47100, 4, 0, ServerState::Lobby, "custom")
        );
        assert_eq!(Facts::of(&ServerStatus::default()), None);
        let over = ServerStatus {
            over: true,
            team_game: true,
            ..a
        };
        let f = Facts::of(&over).unwrap();
        assert_eq!((f.state, f.mode), (ServerState::Debrief, MODE_TEAM));
        assert_eq!(listed_name("  R2\tserver  "), "R2server");
        assert_eq!(listed_name(&"x".repeat(60)).chars().count(), 48);
        assert_eq!(listed_name(" \u{7} "), "OpenMercs");
        let now = ListingNow {
            state: Listing::Listed {
                master: "m".into(),
                id: "abc".into(),
                heartbeat_age_s: 0.0,
            },
            at: Some(Instant::now() - Duration::from_secs(12)),
            reach: None,
            mapping: None,
        };
        assert!(
            matches!(now.as_of(Instant::now()), Listing::Listed { heartbeat_age_s, .. } if (12.0..13.0).contains(&heartbeat_age_s))
        );
    }

    #[test]
    fn the_option_names_the_master() {
        let known = crate::cli::options_from_usage("x [--master <on|url>]");
        let parse =
            |v: &[&str]| Args::parse_known(v.iter().map(|s| (*s).to_owned()), &known).unwrap();
        assert_eq!(master_option(&parse(&[])).unwrap(), None);
        assert_eq!(
            master_option(&parse(&["--master", "http://127.0.0.1:8787"]))
                .unwrap()
                .as_deref(),
            Some("http://127.0.0.1:8787")
        );
        assert!(master_option(&parse(&["--master", "nope"])).is_err());
        // `on`, on the command line or in a config file, names the
        // lever's master or the default.
        let on = master_option(&parse(&["--master", "on"])).unwrap().unwrap();
        assert_eq!(on, mercs_master::master_url());
        let config = Args::parse_config("master on\n", &known).unwrap();
        // A bare `master` is refused: the option takes a value.
        assert!(Args::parse_config("master\n", &known).is_err());
        assert_eq!(
            master_option(&config).unwrap().unwrap(),
            mercs_master::master_url()
        );
        let off = Args::parse_config("master off\n", &known).unwrap();
        assert_eq!(master_option(&off).unwrap(), None);
    }
}
