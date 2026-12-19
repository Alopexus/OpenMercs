//! **Whether players on the internet can reach this server** (ADR 0160;
//! the multiplayer plan's *Telling a player they cannot host*), and the
//! hole punching that lets most of them in.
//!
//! When the server lists itself (`--master`), before it registers:
//!
//! - **two STUN queries** from the game port (its `SidePort`, beside
//!   quinn) to two STUN addresses (`--stun`'s, the first two it resolves
//!   to; `stun.cloudflare.com:3478` by default): the public address and
//!   port the internet sees, and whether the router maps the port the same
//!   way toward both ([`mercs_net::stun::Mapping`]);
//! - the port registered is the public one (PROTOCOL.md: "as seen from
//!   the internet, after any router mapping"), kept fresh by a query every
//!   [`REFRESH`] (which also keeps the router's mapping alive), and
//!   registered again if the router moves it;
//! - after the registration, STUN's address **against the one the master
//!   saw** (`Registered.address`).
//!
//! [`judge`] gives the verdict ([`Reach`]): reachable directly, reachable
//! by hole punching, or probably not reachable (a private or carrier-grade
//! `100.64.0.0/10` address seen by STUN, the master seeing another address
//! than STUN, a mapping that depends on the destination), with the plan's
//! plain advice that a friend may be better placed to host. It is shown in
//! the status, the full-screen console's match pane and the server
//! window's match panel, and said once in the log.
//!
//! While listed, the rendezvous socket stays open
//! ([`mercs_master::rendezvous::Keeper`], on the listing's own thread
//! between heartbeats), and each joining client's address gets
//! [`PUNCHES`] punches from the game port, [`PUNCH_GAP`] apart.
//!
//! **A port the router maps** (ADR 0162, [`crate::mapping`]): the
//! registration waits for the mapping's first answer (at most
//! [`MAP_WAIT`]); a mapping whose external address is the internet's (no
//! second NAT beyond the router, STUN and the master seeing the same
//! address) is the verdict [`Verdict::Mapped`], and its external port is
//! the one listed: players connect straight to it. The punches still go
//! out on an introduction (a client whose direct attempt failed asks for
//! one), from the game port as before.

#[path = "port_check.rs"]
mod port_check;

use std::fmt;
use std::net::{IpAddr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mercs_master::portmap::{MapConfig, Protocol};
use mercs_master::rendezvous::{Keeper, Kept};
use mercs_master::{Listing, Master};
use mercs_net::nat_relay::{self, Route};
use mercs_net::stun::{self, Mapping, QueryOptions};
use mercs_net::transport::SidePort;

use crate::listing::ListingNow;
use crate::mapping::PortMap;

/// Even an unlisted dedicated server can verify its bound UDP port.
pub(crate) fn check_local(side: &SidePort) {
    let status = if port_check::local(side) {
        "received"
    } else {
        "unconfirmed"
    };
    crate::say!("mercs-server: UDP local {status} | internet not tested");
}

/// Punches toward each joining client, and the gap between: three
/// seconds ("for a few seconds", PROTOCOL.md).
pub const PUNCHES: u32 = 30;
pub const PUNCH_GAP: Duration = Duration::from_millis(100);
/// How often STUN is asked again while listed (a router forgets an idle
/// UDP mapping after 30 s to a few minutes).
pub const REFRESH: Duration = Duration::from_secs(20);
/// How long the registration waits for the router's mapping (PCP's and
/// NAT-PMP's tries and SSDP's search take about 5.5 s when nothing
/// answers); a mapping that comes later is listed then.
pub const MAP_WAIT: Duration = Duration::from_secs(8);
/// How often a listed server looks at the mapping's state.
const MAP_POLL: Duration = Duration::from_secs(2);

/// Whether every STUN server `spec` names (`host:port`, comma-separated)
/// is on the loopback: an address there, or `localhost`.
#[must_use]
pub fn all_on_loopback(spec: &str) -> bool {
    let mut any = false;
    for entry in spec.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        any = true;
        let on_loopback = entry
            .parse::<SocketAddr>()
            .map(|a| a.ip().is_loopback())
            .unwrap_or_else(|_| {
                entry
                    .rsplit_once(':')
                    .is_some_and(|(host, _)| host.eq_ignore_ascii_case("localhost"))
            });
        if !on_loopback {
            return false;
        }
    }
    any
}

/// **The checks' settings.**
#[derive(Clone)]
pub struct NatConfig {
    /// STUN servers, `host:port` comma-separated; empty for none.
    pub stun: String,
    pub query: QueryOptions,
    /// Where the game port sends to reach an address (a test's NAT).
    pub route: Route,
    /// The refresh's period.
    pub refresh: Duration,
    /// The router asked for a mapping of the game port (ADR 0162); none:
    /// not asked.
    pub portmap: Option<MapConfig>,
}

impl fmt::Debug for NatConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NatConfig")
            .field("stun", &self.stun)
            .field("portmap", &self.portmap.is_some())
            .finish_non_exhaustive()
    }
}

impl NatConfig {
    /// `--stun`'s: `off` for none, else the servers given (default
    /// [`stun::DEFAULT_SERVER`]).
    #[must_use]
    pub fn from_option(value: Option<&str>) -> Self {
        let stun = match value.map(str::trim) {
            None | Some("" | "on") => stun::DEFAULT_SERVER.to_owned(),
            Some("off" | "none") => String::new(),
            Some(list) => list.to_owned(),
        };
        Self {
            stun,
            query: QueryOptions::default(),
            route: nat_relay::direct(),
            refresh: REFRESH,
            portmap: None,
        }
    }
}

/// **The two queries' answers.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// The game port's own address.
    pub local: SocketAddr,
    /// Each STUN address asked and what came back.
    pub answers: Vec<(SocketAddr, Result<SocketAddr, String>)>,
    /// Why nothing was asked (no STUN server resolved).
    pub not_asked: Option<String>,
}

impl Probe {
    /// The first public address STUN gave.
    #[must_use]
    pub fn public(&self) -> Option<SocketAddr> {
        self.answers
            .iter()
            .find_map(|(_, a)| a.as_ref().ok().copied())
    }

    /// The mapping's kind, from the first two answers.
    #[must_use]
    pub fn mapping(&self) -> Mapping {
        let mut ok = self
            .answers
            .iter()
            .filter_map(|(_, a)| a.as_ref().ok().copied());
        stun::mapping_of(ok.next(), ok.next())
    }
}

/// **Ask STUN twice** from the game port: the first two addresses `config`
/// resolves to, of the port's family.
#[must_use]
pub fn probe(side: &SidePort, config: &NatConfig) -> Probe {
    let local = side.local_addr();
    let mut probe = Probe {
        local,
        answers: Vec::new(),
        not_asked: None,
    };
    let servers = match stun::resolve(&config.stun, local.is_ipv4()) {
        Ok(s) => s,
        Err(e) => {
            probe.not_asked = Some(e.to_string());
            return probe;
        }
    };
    for server in servers.into_iter().take(2) {
        let answer =
            stun::query(side, (config.route)(server), &config.query).map_err(|e| e.to_string());
        probe.answers.push((server, answer));
    }
    probe
}

/// **Why players probably cannot reach the server.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// STUN saw a carrier-grade address (`100.64.0.0/10`): the provider's
    /// NAT beyond the home router.
    CarrierNat,
    /// STUN saw a private address: a second NAT.
    PrivateAddress,
    /// The master saw another address than STUN: more than one way out
    /// (a second NAT, a VPN or a proxy).
    MasterSeesOther,
    /// The router maps the port anew toward each address ("symmetric"),
    /// which hole punching cannot pass.
    Symmetric,
}

impl Why {
    fn said(self) -> &'static str {
        match self {
            Self::CarrierNat => "the internet provider's own NAT (a carrier-grade address)",
            Self::PrivateAddress => "a second NAT beyond the router (a private address)",
            Self::MasterSeesOther => {
                "the master and STUN see different addresses (a second NAT, a VPN or a proxy)"
            }
            Self::Symmetric => {
                "a router that maps the port anew for each player (a \"symmetric\" NAT)"
            }
        }
    }

    fn short(self) -> &'static str {
        match self {
            Self::CarrierNat => "carrier-grade NAT",
            Self::PrivateAddress => "a second NAT",
            Self::MasterSeesOther => "the master sees another address",
            Self::Symmetric => "symmetric NAT",
        }
    }
}

/// **The verdict.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The checks are running.
    Checking,
    /// The game port's own address is the public one: no NAT (a firewall
    /// may still stand in the way).
    Direct,
    /// Behind a router that keeps one mapping for the port: players get in
    /// through hole punching (or a forwarded port). `untested`: only one
    /// STUN answer, so the mapping's kind is not known.
    Punchable { untested: bool },
    /// Players on the internet probably cannot reach this game.
    Unlikely(Why),
    /// The router forwards the game port (by this protocol) from an
    /// address the internet reaches: players connect directly (ADR 0162).
    Mapped(Protocol),
    /// STUN did not answer (or was not asked): why.
    Unknown(String),
    /// The game port is bound to this loopback address, which nothing
    /// beyond this machine reaches: no STUN asked but one on the loopback
    /// itself (a test's), and the registration not held up for it.
    Loopback(IpAddr),
}

/// **What the host is told**: the verdict and what it rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    pub verdict: Verdict,
    /// STUN's public address for the game port.
    pub public: Option<SocketAddr>,
    /// The address the master saw the registration come from.
    pub master_saw: Option<String>,
    /// Whether the rendezvous socket is open now.
    pub rendezvous: bool,
    /// Introductions the master passed on (each one punched toward).
    pub introductions: u64,
    /// The router's mapping of the game port (ADR 0162); none when not
    /// asked.
    pub mapping: Option<PortMap>,
    /// Why a mapping made does not reach the internet (another NAT beyond
    /// the router).
    pub mapping_blocked: Option<String>,
    /// Delivery to the actual game socket. Neither result proves WAN access.
    pub local_udp: Option<bool>,
    pub router_loopback: Option<bool>,
}

/// The plan's advice when the game is probably not reachable.
pub const FRIEND: &str = "Players on the internet probably cannot reach this game; a friend may be better placed to host. A LAN game still works.";

impl Reach {
    /// Before the checks have run.
    #[must_use]
    pub fn checking() -> Self {
        Self {
            verdict: Verdict::Checking,
            public: None,
            master_saw: None,
            rendezvous: false,
            introductions: 0,
            mapping: None,
            mapping_blocked: None,
            local_udp: None,
            router_loopback: None,
        }
    }

    /// Kept separate from NAT type, rendezvous and actual pilot admission.
    #[must_use]
    pub fn check_line(&self) -> Option<String> {
        let local = if self.local_udp? {
            "received"
        } else {
            "unconfirmed"
        };
        let router = match self.router_loopback {
            Some(true) => "received",
            Some(false) => "unconfirmed",
            None => "not tested",
        };
        Some(format!(
            "UDP local {local} | router loopback {router} | verify from another network"
        ))
    }

    /// Whether the host should be warned.
    #[must_use]
    pub fn warns(&self) -> bool {
        matches!(
            self.verdict,
            Verdict::Unlikely(_) | Verdict::Unknown(_) | Verdict::Loopback(_)
        )
    }

    /// **The verdict in a line** (the panes and `status`).
    #[must_use]
    pub fn line(&self) -> String {
        let public = self.public.map_or_else(String::new, |p| format!(" at {p}"));
        let rendezvous = if self.rendezvous {
            format!("; rendezvous open, {} introduction(s)", self.introductions)
        } else {
            String::new()
        };
        match &self.verdict {
            Verdict::Checking => "internet: checking the router (STUN)".to_owned(),
            Verdict::Direct => format!("internet: no NAT{public}{rendezvous}"),
            Verdict::Punchable { untested } => format!(
                "internet: behind a router{public}, hole punching may work{}{rendezvous}",
                if *untested { " (mapping untested)" } else { "" }
            ),
            Verdict::Unlikely(why) => format!(
                "internet: probably unreachable ({}){public}; a friend may be better placed to host",
                why.short()
            ),
            Verdict::Mapped(protocol) => format!(
                "internet: the router forwards the game port by {protocol}{}, direct join unverified{rendezvous}",
                self.mapping
                    .as_ref()
                    .and_then(PortMap::external)
                    .map_or_else(String::new, |e| format!(" from {e}"))
            ),
            Verdict::Unknown(why) => format!("internet: not checked ({why}){rendezvous}"),
            Verdict::Loopback(ip) => format!(
                "internet: not checked (bound to {ip}, which only this machine reaches){rendezvous}"
            ),
        }
    }

    /// **The mapping in a line** (ADR 0162), when the router was asked.
    #[must_use]
    pub fn mapping_line(&self) -> Option<String> {
        self.mapping
            .as_ref()
            .map(|m| m.line(self.mapping_blocked.as_deref()))
    }

    /// **The plain advice**, when there is any.
    #[must_use]
    pub fn advice(&self) -> Option<String> {
        match &self.verdict {
            Verdict::Unlikely(why) => Some(format!("This connection shows {}. {FRIEND}", why.said())),
            Verdict::Unknown(_) => Some(
                "STUN did not answer, so whether players on the internet can reach this game is not known; a router that blocks UDP out would also keep them out.".to_owned(),
            ),
            Verdict::Loopback(ip) => Some(format!(
                "This game is bound to {ip}, so only this machine can join it; to take players from the LAN or the internet, start it without --bind (every address, the default) or with --bind 0.0.0.0."
            )),
            _ => None,
        }
    }
}

/// Whether `ip` is an address the internet does not route to a home:
/// private (RFC 1918, unique local), link-local, or carrier-grade
/// (`100.64.0.0/10`, the latter told apart).
fn private_or_carrier(ip: IpAddr) -> Option<Why> {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            if o[0] == 100 && (o[1] & 0xC0) == 64 {
                Some(Why::CarrierNat)
            } else if v4.is_private() || v4.is_link_local() {
                Some(Why::PrivateAddress)
            } else {
                None
            }
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            ((first & 0xFE00) == 0xFC00 || (first & 0xFFC0) == 0xFE80)
                .then_some(Why::PrivateAddress)
        }
    }
}

/// **The verdict** of a probe, the address the master saw (none before
/// the registration) and the router's mapping (none when not asked): a
/// mapping that reaches the internet is [`Verdict::Mapped`], whatever STUN
/// said of the mapping's kind; one behind another NAT leaves STUN's
/// verdict, with why in [`Reach::mapping_blocked`].
#[must_use]
pub fn judge(probe: &Probe, master_saw: Option<&str>, mapping: Option<&PortMap>) -> Reach {
    let mut reach = judge_stun(probe, master_saw);
    reach.mapping = mapping.cloned();
    if let Some(PortMap::Mapped {
        protocol, external, ..
    }) = mapping
    {
        let master_ip = master_saw.and_then(|m| m.parse::<IpAddr>().ok());
        match mapping_blocked(*external, reach.public, master_ip) {
            None => reach.verdict = Verdict::Mapped(*protocol),
            Some(why) => reach.mapping_blocked = Some(why),
        }
    }
    reach
}

/// Why the router's mapping at `external` does not reach the internet:
/// its own address is private or carrier-grade (another NAT beyond it),
/// or STUN or the master sees another IPv4 address.
fn mapping_blocked(
    external: SocketAddrV4,
    stun_saw: Option<SocketAddr>,
    master_saw: Option<IpAddr>,
) -> Option<String> {
    let ip = IpAddr::V4(*external.ip());
    if let Some(why) = private_or_carrier(ip) {
        return Some(format!(
            "the router's own address {ip} shows {}",
            why.said()
        ));
    }
    if let Some(seen) = stun_saw.map(|s| s.ip()).filter(|s| s.is_ipv4() && *s != ip) {
        return Some(format!(
            "STUN sees {seen}, not the router's {ip} (another NAT or a VPN beyond it)"
        ));
    }
    if let Some(seen) = master_saw.filter(|m| m.is_ipv4() && *m != ip) {
        return Some(format!(
            "the master sees {seen}, not the router's {ip} (another NAT or a VPN beyond it)"
        ));
    }
    None
}

/// STUN's verdict alone.
fn judge_stun(probe: &Probe, master_saw: Option<&str>) -> Reach {
    let public = probe.public();
    let mut reach = Reach {
        public,
        master_saw: master_saw.map(str::to_owned),
        ..Reach::checking()
    };
    let Some(public) = public else {
        let why = probe.not_asked.clone().unwrap_or_else(|| {
            probe
                .answers
                .first()
                .and_then(|(_, a)| a.as_ref().err().cloned())
                .unwrap_or_else(|| "no STUN server".to_owned())
        });
        reach.verdict = Verdict::Unknown(why);
        return reach;
    };
    let master_ip = master_saw.and_then(|m| m.parse::<IpAddr>().ok());
    reach.verdict = if let Some(why) = private_or_carrier(public.ip()) {
        Verdict::Unlikely(why)
    } else if master_ip.is_some_and(|m| m.is_ipv4() == public.is_ipv4() && m != public.ip()) {
        Verdict::Unlikely(Why::MasterSeesOther)
    } else {
        match probe.mapping() {
            Mapping::Dependent => Verdict::Unlikely(Why::Symmetric),
            _ if public == probe.local => Verdict::Direct,
            Mapping::Independent => Verdict::Punchable { untested: false },
            Mapping::Untested => Verdict::Punchable { untested: true },
        }
    };
    reach
}

/// **The port to register**: STUN's public port when the router keeps one
/// mapping for the game port, else (no answer, a symmetric NAT) the port
/// the server binds.
#[must_use]
pub fn listed_port(probe: &Probe) -> Option<u16> {
    match probe.mapping() {
        Mapping::Dependent => None,
        _ => probe.public().map(|p| p.port()),
    }
}

// ------------------------------------------------------------ the listing's part

/// What [`Through::wait`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited {
    Stopped,
    Elapsed,
    /// The master no longer lists the server: register again.
    Register(String),
    /// The router moved the game port's public port: list it again.
    Moved {
        from: SocketAddr,
        to: SocketAddr,
    },
    /// The port to list changed with the router's mapping (made, moved
    /// or lost; ADR 0162): list it again, for this reason.
    Relist(String),
}

/// **The listing's way through the router**: the checks, the port to
/// register, the rendezvous kept and the punches, on the listing's thread
/// (`crate::listing`).
pub struct Through {
    side: Option<SidePort>,
    config: NatConfig,
    state: Arc<Mutex<ListingNow>>,
    probe: Option<Probe>,
    /// The port to register in place of the bound one (the mapping's, or
    /// STUN's).
    pub listed_port: Option<u16>,
    pub keeper: Keeper,
    refreshed: Instant,
    reach: Option<Reach>,
    /// The verdict last said in the log.
    said: Option<Verdict>,
    /// The mapping as last judged.
    mapping_seen: Option<PortMap>,
    local_udp: Option<bool>,
    router_loopback: Option<(SocketAddr, bool)>,
}

impl Through {
    #[must_use]
    pub fn new(side: Option<SidePort>, config: NatConfig, state: Arc<Mutex<ListingNow>>) -> Self {
        Self {
            side,
            config,
            state,
            probe: None,
            listed_port: None,
            keeper: Keeper::new(),
            refreshed: Instant::now(),
            reach: None,
            said: None,
            mapping_seen: None,
            local_udp: None,
            router_loopback: None,
        }
    }

    fn publish(&mut self) {
        if let Some(r) = self.reach.as_mut() {
            r.local_udp = self.local_udp;
            r.router_loopback = self.router_loopback.and_then(|(addr, result)| {
                (matches!(r.verdict, Verdict::Mapped(_))
                    && r.mapping.as_ref()?.external().map(SocketAddr::V4) == Some(addr))
                .then_some(result)
            });
            r.rendezvous = self.keeper.is_open();
            r.introductions = self.keeper.punches;
        }
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .reach
            .clone_from(&self.reach);
    }

    /// Say the verdict in the log when it is new, with its advice.
    fn say(&mut self) {
        let Some(r) = &self.reach else { return };
        if self.said.as_ref() == Some(&r.verdict) {
            return;
        }
        crate::say!("mercs-server: {}", r.line());
        if let Some(line) = r.check_line() {
            crate::say!("mercs-server: {line}");
        }
        if let Some(advice) = r.advice() {
            crate::say!("mercs-server: {advice}");
        }
        self.said = Some(r.verdict.clone());
    }

    /// The mapping's state now (the mapping's own thread writes it).
    fn mapping_now(&self) -> Option<PortMap> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .mapping
            .clone()
    }

    /// Wait while the router is being asked, at most until `until`.
    fn await_mapping(&self, until: Instant) {
        while matches!(self.mapping_now(), Some(PortMap::Asking(_))) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// **The verdict again** from the probe, the master's address and the
    /// mapping now; the port to list with it.
    fn rejudge(&mut self, master_saw: Option<&str>) {
        let mapping = self.mapping_now();
        let empty;
        let probe = match &self.probe {
            Some(p) => p,
            None => {
                empty = Probe {
                    local: self
                        .side
                        .as_ref()
                        .map_or(SocketAddr::from(([0, 0, 0, 0], 0)), SidePort::local_addr),
                    answers: Vec::new(),
                    not_asked: Some("--stun off".into()),
                };
                &empty
            }
        };
        let reach = judge(probe, master_saw, mapping.as_ref());
        self.listed_port = match (&reach.verdict, &mapping) {
            (Verdict::Mapped(_), Some(m)) => m.external().map(|e| e.port()),
            _ => self.probe.as_ref().and_then(listed_port),
        };
        self.reach = Some(reach);
        self.mapping_seen = mapping;
    }

    /// **The checks before the registration** (or, with `--stun` and no
    /// `--master`, the only ones): two STUN queries from the game port and
    /// the router's mapping's first answer, the port to register, the
    /// verdict said.
    pub fn check(&mut self) {
        let Some(side) = self.side.clone() else {
            return;
        };
        let started = Instant::now();
        self.local_udp = Some(port_check::local(&side));
        if self.config.stun.is_empty() {
            self.reach = Some(Reach {
                verdict: Verdict::Unknown("--stun off".into()),
                ..Reach::checking()
            });
            self.publish();
            if self.mapping_now().is_some() {
                self.await_mapping(started + MAP_WAIT);
                self.rejudge(None);
                self.publish();
                self.say();
            }
            return;
        }
        // Bound to the loopback, the game port reaches only this machine:
        // a STUN server elsewhere cannot answer it (round eight's smoke
        // test waited 3 s on two that could not), one on the loopback can.
        let local = side.local_addr().ip();
        if local.is_loopback() && !all_on_loopback(&self.config.stun) {
            self.reach = Some(Reach {
                verdict: Verdict::Loopback(local),
                ..Reach::checking()
            });
            self.publish();
            self.say();
            return;
        }
        self.reach = Some(Reach::checking());
        self.publish();
        let probe = probe(&side, &self.config);
        for (server, answer) in &probe.answers {
            match answer {
                Ok(public) => crate::say!(
                    "mercs-server: STUN {server}: the game port {} is {public} on the internet",
                    probe.local
                ),
                Err(e) => crate::say!("mercs-server: STUN {server}: {e}"),
            }
        }
        self.probe = Some(probe);
        self.await_mapping(started + MAP_WAIT);
        self.rejudge(None);
        self.router_loopback = self
            .reach
            .as_ref()
            .and_then(|r| port_check::router(&side, r));
        self.refreshed = Instant::now();
        self.publish();
        self.say();
    }

    /// **Registered**: the verdict again, with the address the master saw.
    pub fn registered(&mut self, master_saw: &str) {
        if self.probe.is_some() || self.mapping_now().is_some() {
            self.rejudge(Some(master_saw));
        } else if let Some(r) = self.reach.as_mut() {
            r.master_saw = Some(master_saw.to_owned());
        }
        self.publish();
        self.say();
    }

    /// **The mapping followed** (ADR 0162): when its state has changed
    /// since it was last judged, the verdict again; a reason to list again
    /// when the port to list changed.
    pub fn follow_mapping(&mut self) -> Option<Waited> {
        let now = self.mapping_now();
        // Removed: the server is stopping (the listing goes too).
        if now == self.mapping_seen || matches!(now, Some(PortMap::Removed(_))) {
            return None;
        }
        let before = self.listed_port;
        let master_saw = self.reach.as_ref().and_then(|r| r.master_saw.clone());
        self.rejudge(master_saw.as_deref());
        self.publish();
        self.say();
        (self.listed_port != before).then(|| {
            Waited::Relist(match self.listed_port {
                Some(p) => format!("the port to list is now {p} (the router's mapping changed)"),
                None => "the router's mapping is gone".to_owned(),
            })
        })
    }

    /// **Wait `wait` while listed**: the rendezvous socket open and each
    /// introduction punched toward, STUN asked again every
    /// [`NatConfig::refresh`], the mapping followed.
    pub fn wait(
        &mut self,
        master: &Master,
        place: &mut Listing,
        wait: Duration,
        stopped: &dyn Fn() -> bool,
        sleep: &dyn Fn(Duration) -> bool,
    ) -> Waited {
        let Some(side) = self.side.clone() else {
            return if sleep(wait) {
                Waited::Stopped
            } else {
                Waited::Elapsed
            };
        };
        let until = Instant::now() + wait;
        loop {
            if stopped() {
                return Waited::Stopped;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Waited::Elapsed;
            }
            let refresh_in = self.config.refresh.saturating_sub(self.refreshed.elapsed());
            let mut chunk = left.min(refresh_in.max(Duration::from_millis(10)));
            if self.mapping_seen.is_some() || self.config.portmap.is_some() {
                chunk = chunk.min(MAP_POLL);
            }
            let route = self.config.route.clone();
            let kept = self.keeper.wait(
                master,
                place,
                chunk,
                stopped,
                &mut |client| {
                    crate::say!("mercs-server: internet: a player at {client} is joining through the master; punching toward them");
                    let (side, to) = (side.clone(), route(client));
                    let _ = std::thread::Builder::new()
                        .name("mercs-server punch".into())
                        .spawn(move || stun::punch(&side, to, PUNCHES, PUNCH_GAP));
                },
            );
            self.publish();
            if let Kept::Register(why) = kept {
                return Waited::Register(why);
            }
            if let Some(relist) = self.follow_mapping() {
                return relist;
            }
            if self.refreshed.elapsed() >= self.config.refresh {
                self.refreshed = Instant::now();
                if let Some(moved) = self.refresh(&side) {
                    return moved;
                }
            }
        }
    }

    /// One STUN query to the first server: the mapping kept alive, and a
    /// moved port noticed (listed again when the port to list or the
    /// public address moved with it; a port the router maps stays
    /// listed).
    fn refresh(&mut self, side: &SidePort) -> Option<Waited> {
        let server = self.probe.as_ref()?.answers.first()?.0;
        let now = stun::query(side, (self.config.route)(server), &self.config.query).ok()?;
        let then = self.probe.as_ref()?.public()?;
        if now == then {
            return None;
        }
        // The new mapping stands for the old in the probe.
        if let Some(p) = self.probe.as_mut() {
            for (_, a) in &mut p.answers {
                if a.as_ref().is_ok_and(|a| *a == then) {
                    *a = Ok(now);
                }
            }
        }
        let before = self.listed_port;
        let master_saw = self.reach.as_ref().and_then(|r| r.master_saw.clone());
        self.rejudge(master_saw.as_deref());
        self.publish();
        (self.listed_port != before || now.ip() != then.ip()).then_some(Waited::Moved {
            from: then,
            to: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// STUN's verdict, no mapping asked.
    fn judged(p: &Probe, master_saw: Option<&str>) -> Reach {
        judge(p, master_saw, None)
    }

    fn probe(local: &str, answers: &[Option<&str>]) -> Probe {
        Probe {
            local: local.parse().unwrap(),
            answers: answers
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    (
                        SocketAddr::from(([198, 51, 100, 1 + i as u8], 3478)),
                        a.map(|a| a.parse().unwrap())
                            .ok_or_else(|| "no answer".to_owned()),
                    )
                })
                .collect(),
            not_asked: None,
        }
    }

    #[test]
    fn each_verdict() {
        let home = probe(
            "192.168.1.20:47100",
            &[Some("203.0.113.7:61234"), Some("203.0.113.7:61234")],
        );
        let r = judged(&home, Some("203.0.113.7"));
        assert_eq!(r.verdict, Verdict::Punchable { untested: false });
        assert!(!r.warns());
        assert_eq!(listed_port(&home), Some(61234));
        // The master sees another address.
        let r = judged(&home, Some("203.0.113.99"));
        assert_eq!(r.verdict, Verdict::Unlikely(Why::MasterSeesOther));
        assert!(
            r.advice()
                .unwrap()
                .contains("a friend may be better placed to host")
        );
        // Over another family the master's address says nothing.
        assert_eq!(
            judged(&home, Some("2001:db8::1")).verdict,
            Verdict::Punchable { untested: false }
        );
        // Symmetric: another port toward each.
        let sym = probe(
            "192.168.1.20:47100",
            &[Some("203.0.113.7:61234"), Some("203.0.113.7:61240")],
        );
        assert_eq!(
            judged(&sym, None).verdict,
            Verdict::Unlikely(Why::Symmetric)
        );
        assert_eq!(listed_port(&sym), None);
        // Carrier-grade and private mappings.
        let cgn = probe("192.168.1.20:47100", &[Some("100.72.1.2:61234")]);
        assert_eq!(
            judged(&cgn, None).verdict,
            Verdict::Unlikely(Why::CarrierNat)
        );
        assert!(judged(&cgn, None).line().contains("carrier-grade"));
        let double = probe("192.168.1.20:47100", &[Some("10.0.0.5:61234")]);
        assert_eq!(
            judged(&double, None).verdict,
            Verdict::Unlikely(Why::PrivateAddress)
        );
        // 100.128.0.1 is outside 100.64.0.0/10.
        let public = probe("192.168.1.20:47100", &[Some("100.128.0.1:61234")]);
        assert_eq!(
            judged(&public, None).verdict,
            Verdict::Punchable { untested: true }
        );
        // No NAT, no answer.
        let open = probe(
            "203.0.113.7:47100",
            &[Some("203.0.113.7:47100"), Some("203.0.113.7:47100")],
        );
        assert_eq!(judged(&open, None).verdict, Verdict::Direct);
        let silent = probe("192.168.1.20:47100", &[None, None]);
        let r = judged(&silent, None);
        assert!(matches!(r.verdict, Verdict::Unknown(_)));
        assert!(r.warns());
        assert_eq!(listed_port(&silent), None);
    }

    /// **A mapped port** (ADR 0162): reached directly whatever STUN said
    /// of the mapping's kind, unless another NAT stands beyond the router.
    #[test]
    fn a_mapped_port_is_reached_directly() {
        let mapped = |external: &str| PortMap::Mapped {
            protocol: Protocol::NatPmp,
            internal: "192.168.1.20:47100".parse().unwrap(),
            external: external.parse().unwrap(),
            lease_s: 3600,
        };
        let sym = probe(
            "192.168.1.20:47100",
            &[Some("203.0.113.7:61234"), Some("203.0.113.7:61240")],
        );
        let m = mapped("203.0.113.7:50000");
        let r = judge(&sym, Some("203.0.113.7"), Some(&m));
        assert_eq!(r.verdict, Verdict::Mapped(Protocol::NatPmp));
        assert!(!r.warns());
        assert_eq!(r.advice(), None);
        assert_eq!(
            r.line(),
            "internet: the router forwards the game port by NAT-PMP from 203.0.113.7:50000, direct join unverified"
        );
        assert_eq!(
            r.mapping_line().unwrap(),
            "port mapping: UDP 47100 forwarded from 203.0.113.7:50000 by NAT-PMP (a lease of 3600 s, renewed at half)"
        );
        // STUN unasked (`--stun off`): the mapping alone.
        let none = Probe {
            local: "192.168.1.20:47100".parse().unwrap(),
            answers: Vec::new(),
            not_asked: Some("--stun off".into()),
        };
        assert_eq!(
            judge(&none, None, Some(&m)).verdict,
            Verdict::Mapped(Protocol::NatPmp)
        );
        // The router's own address is private: a second NAT beyond it.
        let r = judge(&sym, None, Some(&mapped("10.0.0.2:47100")));
        assert_eq!(r.verdict, Verdict::Unlikely(Why::Symmetric));
        assert!(
            r.mapping_line().unwrap().contains(
                "but the router's own address 10.0.0.2 shows a second NAT beyond the router (a private address); players still come in by hole punching"
            ),
            "{:?}",
            r.mapping_line()
        );
        // STUN, or the master, sees another address.
        let r = judge(&sym, None, Some(&mapped("198.51.100.9:47100")));
        assert!(
            r.mapping_blocked
                .unwrap()
                .starts_with("STUN sees 203.0.113.7")
        );
        let r = judge(&none, Some("203.0.113.99"), Some(&m));
        assert!(
            r.mapping_blocked
                .unwrap()
                .starts_with("the master sees 203.0.113.99")
        );
        // Asking, failed: STUN's verdict, the state in its line.
        let home = probe("192.168.1.20:47100", &[Some("203.0.113.7:61234")]);
        let failed = PortMap::Failed(vec![(Protocol::Upnp, "no router answered".into())]);
        let r = judge(&home, None, Some(&failed));
        assert_eq!(r.verdict, Verdict::Punchable { untested: true });
        assert!(
            r.mapping_line()
                .unwrap()
                .starts_with("port mapping: none (UPnP-IGD: no router answered)")
        );
        assert_eq!(judged(&home, None).mapping_line(), None);
    }

    /// **A loopback game asks only a loopback STUN**: the default and any
    /// server elsewhere are skipped (nothing beyond this machine reaches
    /// the port); a test's stand-ins on 127.x are asked.
    #[test]
    fn a_loopback_game_asks_only_a_loopback_stun() {
        assert!(!all_on_loopback(stun::DEFAULT_SERVER));
        assert!(!all_on_loopback("127.0.0.4:3478,203.0.113.1:3478"));
        assert!(all_on_loopback("127.0.0.4:3478,127.0.0.5:3479"));
        assert!(all_on_loopback("[::1]:3478, localhost:3478"));
        assert!(!all_on_loopback(""));
        let r = Reach {
            verdict: Verdict::Loopback("127.0.0.1".parse().unwrap()),
            ..Reach::checking()
        };
        assert_eq!(
            r.line(),
            "internet: not checked (bound to 127.0.0.1, which only this machine reaches)"
        );
        assert!(r.warns());
        assert!(r.advice().unwrap().contains("--bind 0.0.0.0"));
    }

    #[test]
    fn the_option() {
        assert_eq!(NatConfig::from_option(None).stun, stun::DEFAULT_SERVER);
        assert_eq!(NatConfig::from_option(Some("off")).stun, "");
        assert_eq!(NatConfig::from_option(Some("a:1,b:2")).stun, "a:1,b:2");
    }
}
