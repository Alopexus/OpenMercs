//! **The listing through the host's router** (ADR 0160), on the loopback:
//! the server's game port behind a userspace NAT (`mercs_net::nat_relay`),
//! two STUN stand-ins, the stand-in master's rendezvous, the listing's own
//! thread (`mercs_server::listing::spawn`) checking, registering the
//! public port, keeping the socket and punching; a client reaching it with
//! `mercs_master::reach`.
//!
//! **The router's mapping** (ADR 0162): stand-in routers on the loopback
//! (`mercs_master::portmap::stand_in`) whose mappings open the userspace
//! NAT's port, so a player connects straight to the mapped port; a
//! loopback game asks no router.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mercs_master::ServerState;
use mercs_master::portmap::stand_in::{Gateway, GatewayRules, Igd, IgdRules};
use mercs_master::portmap::{MapConfig, Protocol};
use mercs_master::reach::{self, ReachOptions};
use mercs_master::rendezvous::StandIn;
use mercs_net::identity::ServerCert;
use mercs_net::nat_relay::{self, Nat, NatKind};
use mercs_net::stun::{self, QueryOptions};
use mercs_net::transport::{Client, NetEvent, Server, TransportOptions};
use mercs_server::listing::{self, Facts, Hooks, ListingConfig, ListingNow};
use mercs_server::mapping::PortMap;
use mercs_server::nat::{NatConfig, Verdict, Why};

fn ip(n: u8) -> IpAddr {
    if nat_relay::loopback_range() {
        IpAddr::from([127, 0, 0, n])
    } else {
        IpAddr::from([127, 0, 0, 1])
    }
}

fn quick() -> QueryOptions {
    QueryOptions {
        waits: vec![Duration::from_millis(300); 3],
    }
}

fn transport() -> TransportOptions {
    TransportOptions {
        idle_timeout: Duration::from_secs(3),
        ..TransportOptions::default()
    }
}

struct Setup {
    master: StandIn,
    _stun: [stun::StandIn; 2],
    stun_spec: String,
    server: Server,
    nat: Arc<Nat>,
    state: Arc<Mutex<ListingNow>>,
    listing: Option<listing::ListingThread>,
}

fn setup(kind: NatKind) -> Setup {
    let master = StandIn::start(ip(2), 1).unwrap();
    let url = master.url();
    setup_at(kind, master, &url, [ip(2), ip(4), ip(5)])
}

/// The host behind `kind` listed at `url`, its NAT at `ips[0]`, the STUN
/// stand-ins at the other two.
fn setup_at(kind: NatKind, master: StandIn, url: &str, ips: [IpAddr; 3]) -> Setup {
    let nat = Arc::new(Nat::new(kind, ips[0]));
    setup_with(nat, master, url, ips, None)
}

/// As [`setup_at`], behind `nat`, the router asked for a mapping with
/// `portmap`.
fn setup_with(
    nat: Arc<Nat>,
    master: StandIn,
    url: &str,
    ips: [IpAddr; 3],
    portmap: Option<MapConfig>,
) -> Setup {
    let stun = [
        stun::StandIn::start(SocketAddr::new(ips[1], 0)).unwrap(),
        stun::StandIn::start(SocketAddr::new(ips[2], 0)).unwrap(),
    ];
    let stun_spec = format!("{},{}", stun[0].addr(), stun[1].addr());
    let cert = ServerCert::generate().unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, transport()).unwrap();
    let state: Arc<Mutex<ListingNow>> = Arc::default();
    let mut config = ListingConfig::new(url, server.fingerprint());
    config.retry = Duration::from_millis(500);
    config.nat = NatConfig {
        stun: stun_spec.clone(),
        query: quick(),
        route: nat.router(),
        refresh: Duration::from_secs(1),
        portmap,
    };
    let port = server.local_addr().port();
    let hooks = Hooks {
        facts: Box::new(move || {
            Some(Facts {
                name: "behind a router".into(),
                port,
                mode: "melee",
                map: "FRE2".into(),
                slots: 4,
                rules: "enhanced".into(),
                players: 0,
                state: ServerState::Lobby,
                locked: false,
                connections: 0,
            })
        }),
        state: state.clone(),
        side: Some(server.side()),
    };
    let listing = listing::spawn(config, hooks).unwrap();
    Setup {
        master,
        _stun: stun,
        stun_spec,
        server,
        nat,
        state,
        listing: Some(listing),
    }
}

impl Setup {
    /// Wait until `f` holds of the listing's state.
    fn until(&self, what: &str, f: impl Fn(&ListingNow) -> bool) {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            {
                let now = self.state.lock().unwrap();
                if f(&now) {
                    return;
                }
                assert!(Instant::now() < until, "{what}: {:?}", now.reach);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn id(&self) -> String {
        self.master.ports()[0].0.clone()
    }

    /// A player joins: where it connected, and its connection (kept, so
    /// the server sees it: a client dropped at once may never open its
    /// stream, and the server says `Connected` only then).
    fn join(&self) -> Result<(SocketAddr, Client), reach::ReachError> {
        self.join_staged(&mut |_| {})
    }

    fn join_staged(
        &self,
        stages: &mut dyn FnMut(reach::Stage),
    ) -> Result<(SocketAddr, Client), reach::ReachError> {
        let m = mercs_master::Master::new(&self.master.url()).unwrap();
        let (id, port) = self.master.ports()[0].clone();
        reach::connect(
            Some(&m),
            &id,
            SocketAddr::new(ip(2), port),
            self.server.fingerprint(),
            transport(),
            &ReachOptions {
                stun: self.stun_spec.clone(),
                stun_query: quick(),
                ..ReachOptions::default()
            },
            stages,
        )
    }

    /// Wait for the server to see a connection.
    fn connected(&self) -> bool {
        for _ in 0..50 {
            if let Some(NetEvent::Connected { .. }) = self.server.wait(Duration::from_millis(100)) {
                return true;
            }
        }
        false
    }

    fn mapping(&self) -> Option<PortMap> {
        self.state.lock().unwrap().mapping.clone()
    }
}

/// The userspace NAT's forward as a stand-in router's mapping.
fn opens(
    nat: &Arc<Nat>,
) -> (
    mercs_master::portmap::stand_in::Open,
    mercs_master::portmap::stand_in::Close,
) {
    let (a, b) = (nat.clone(), nat.clone());
    (
        Arc::new(move |internal| match a.open(SocketAddr::V4(internal)) {
            Ok(SocketAddr::V4(e)) => Some(e),
            _ => None,
        }),
        Arc::new(move |internal| b.close(SocketAddr::V4(internal))),
    )
}

/// Short waits for the stand-in routers.
fn map_config(gateway: SocketAddr, ssdp: SocketAddr) -> MapConfig {
    MapConfig {
        gateway: Some(gateway),
        ssdp,
        bind: IpAddr::from([127, 0, 0, 1]),
        waits: vec![Duration::from_millis(200); 2],
        ssdp_wait: Duration::from_millis(500),
        ..MapConfig::default()
    }
}

fn v4(ip: IpAddr) -> std::net::Ipv4Addr {
    match ip {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(_) => unreachable!(),
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        if let Some(l) = self.listing.take() {
            l.finish();
        }
    }
}

#[test]
fn a_host_behind_a_router_lists_its_public_port_and_lets_a_player_in_by_punching() {
    let s = setup(NatKind::PortRestricted);
    s.until("the verdict after the registration", |n| {
        n.reach.as_ref().is_some_and(|r| {
            r.master_saw.is_some() && r.verdict == Verdict::Punchable { untested: false }
        })
    });
    // The port listed is the router's, not the one bound.
    let public = s.nat.public_of(s.server.local_addr());
    assert_eq!(public.len(), 1, "one mapping for both STUN addresses");
    assert_eq!(s.master.ports()[0].1, public[0].port());
    assert_ne!(public[0].port(), s.server.local_addr().port());
    s.until("the rendezvous open", |n| {
        n.reach.as_ref().is_some_and(|r| r.rendezvous)
    });
    let (at, _client) = s.join().unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(at, public[0]);
    let mut connected = false;
    for _ in 0..50 {
        if let Some(NetEvent::Connected { .. }) = s.server.wait(Duration::from_millis(100)) {
            connected = true;
            break;
        }
    }
    assert!(connected, "the server saw the player");
    s.until("the introduction counted", |n| {
        n.reach.as_ref().is_some_and(|r| r.introductions == 1)
    });
    let line = s.state.lock().unwrap().reach.clone().unwrap().line();
    assert!(line.contains("hole punching may work"), "{line}");
    assert!(line.contains("1 introduction"), "{line}");
    // The master drops the socket: the listing opens it again.
    s.master.drop_sockets();
    let until = Instant::now() + Duration::from_secs(10);
    while s.master.opened() < 2 {
        assert!(Instant::now() < until, "not reopened");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(s.master.registrations(), 1, "the same listing");
    let _ = s.id();
}

#[test]
fn a_host_behind_a_symmetric_nat_is_told_plainly_that_a_friend_may_host() {
    let s = setup(NatKind::Symmetric);
    s.until("the verdict", |n| {
        n.reach
            .as_ref()
            .is_some_and(|r| r.verdict == Verdict::Unlikely(Why::Symmetric))
    });
    let reach = s.state.lock().unwrap().reach.clone().unwrap();
    assert!(reach.warns());
    assert!(
        reach
            .advice()
            .unwrap()
            .contains("a friend may be better placed to host"),
        "{:?}",
        reach.advice()
    );
    assert!(
        reach
            .line()
            .contains("probably unreachable (symmetric NAT)"),
        "{}",
        reach.line()
    );
    // Two mappings, and the bound port listed (no STUN port stands).
    assert_eq!(s.nat.public_of(s.server.local_addr()).len(), 2);
    s.until("registered", |_| !s.master.ports().is_empty());
    assert_eq!(s.master.ports()[0].1, s.server.local_addr().port());
}

/// **A symmetric NAT whose router maps by NAT-PMP** (ADR 0162): without
/// the mapping the host is told players probably cannot reach it; with
/// it, the verdict is the mapping's, the mapped port is listed, and a
/// player connects straight in (no introduction). At the end the mapping
/// is deleted and the NAT drops strangers at that port again.
#[test]
fn a_symmetric_nat_whose_router_maps_by_natpmp_is_joined_directly() {
    let master = StandIn::start(ip(2), 1).unwrap();
    let url = master.url();
    let nat = Arc::new(Nat::new(NatKind::Symmetric, ip(2)));
    let (open, close) = opens(&nat);
    let gateway = Gateway::start(
        ip(6),
        GatewayRules {
            pcp: false,
            external_ip: v4(ip(2)),
            open: Some(open),
            close: Some(close),
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let silent = std::net::UdpSocket::bind((ip(7), 0)).unwrap();
    let mut s = setup_with(
        nat,
        master,
        &url,
        [ip(2), ip(4), ip(5)],
        Some(map_config(gateway.addr(), silent.local_addr().unwrap())),
    );
    s.until("the mapping's verdict after the registration", |n| {
        n.reach.as_ref().is_some_and(|r| {
            r.master_saw.is_some() && r.verdict == Verdict::Mapped(Protocol::NatPmp)
        })
    });
    let Some(PortMap::Mapped { external, .. }) = s.mapping() else {
        panic!("{:?}", s.mapping());
    };
    // Listed at the mapped port: the NAT's forward for the game port.
    let forwarded = s.nat.open(s.server.local_addr()).unwrap();
    assert_eq!(SocketAddr::V4(external), forwarded);
    assert_eq!(s.master.ports()[0].1, external.port());
    let reach = s.state.lock().unwrap().reach.clone().unwrap();
    assert!(!reach.warns());
    assert_eq!(reach.local_udp, Some(true));
    assert!(
        reach
            .check_line()
            .unwrap()
            .contains("verify from another network")
    );
    let line = reach.line();
    assert!(
        line.contains(&format!(
            "forwards the game port by NAT-PMP from {external}, direct join unverified"
        )),
        "{line}"
    );
    assert!(
        reach.mapping_line().unwrap().contains("forwarded from"),
        "{:?}",
        reach.mapping_line()
    );
    // PCP was told it is not spoken, and NAT-PMP mapped.
    let asked: Vec<String> = gateway.asked().iter().map(|a| a.what.clone()).collect();
    assert_eq!(asked, ["external", "map"], "{asked:?}");
    // A player straight in: the direct attempt alone.
    let mut stages = Vec::new();
    let (at, _client) = s
        .join_staged(&mut |st| stages.push(st))
        .unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(at, SocketAddr::new(ip(2), external.port()));
    assert_eq!(stages, [reach::Stage::Direct]);
    assert!(s.connected(), "the server saw the player");
    assert_eq!(
        s.state
            .lock()
            .unwrap()
            .reach
            .as_ref()
            .unwrap()
            .introductions,
        0,
        "no introduction"
    );
    // The listing ends: the mapping is deleted, the forward closed.
    s.listing.take().unwrap().finish();
    assert_eq!(s.mapping(), Some(PortMap::Removed(Ok(()))));
    assert!(gateway.mappings().is_empty());
    assert_eq!(gateway.asked().last().unwrap().what, "delete");
    let before = s.nat.dropped();
    let stranger = std::net::UdpSocket::bind((ip(8), 0)).unwrap();
    stranger.send_to(b"knock", forwarded).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while s.nat.dropped() == before {
        assert!(
            Instant::now() < until,
            "the closed forward let a stranger in"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// **A port-restricted NAT whose router speaks UPnP-IGD alone**: PCP and
/// NAT-PMP find nothing at the gateway's port and say so; UPnP maps (the
/// NAT's forward is at a port of its own, so version 2's
/// `AddAnyPortMapping` after `AddPortMapping`'s conflict); the player is
/// in directly; the mapping deleted at the end.
#[test]
fn a_router_that_speaks_upnp_alone_maps_after_pcp_and_natpmp_fail() {
    let master = StandIn::start(ip(2), 1).unwrap();
    let url = master.url();
    let nat = Arc::new(Nat::new(NatKind::PortRestricted, ip(2)));
    let (open, close) = opens(&nat);
    let igd = Igd::start(
        ip(6),
        IgdRules {
            connected: vec![("WANIPConnection:2", v4(ip(2)))],
            open: Some(open),
            close: Some(close),
            ..IgdRules::default()
        },
    )
    .unwrap();
    // Nothing listens at the "gateway".
    let dead = std::net::UdpSocket::bind((ip(9), 0))
        .unwrap()
        .local_addr()
        .unwrap();
    let mut s = setup_with(
        nat,
        master,
        &url,
        [ip(2), ip(4), ip(5)],
        Some(map_config(dead, igd.ssdp())),
    );
    s.until("the mapping's verdict", |n| {
        n.reach
            .as_ref()
            .is_some_and(|r| r.master_saw.is_some() && r.verdict == Verdict::Mapped(Protocol::Upnp))
    });
    let Some(PortMap::Mapped {
        external, lease_s, ..
    }) = s.mapping()
    else {
        panic!("{:?}", s.mapping());
    };
    assert_eq!(lease_s, 3600);
    assert_eq!(s.master.ports()[0].1, external.port());
    let mut stages = Vec::new();
    let (_at, _client) = s
        .join_staged(&mut |st| stages.push(st))
        .unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(stages, [reach::Stage::Direct]);
    assert!(s.connected());
    s.listing.take().unwrap().finish();
    assert_eq!(s.mapping(), Some(PortMap::Removed(Ok(()))));
    assert!(igd.mappings().is_empty());
    let actions: Vec<String> = igd.asked().iter().map(|a| a.what.clone()).collect();
    assert_eq!(
        actions,
        [
            "GetExternalIPAddress",
            "AddPortMapping",
            "AddAnyPortMapping",
            "DeletePortMapping"
        ]
    );
}

/// **Every router refuses** (PCP and NAT-PMP not authorised, UPnP's 606):
/// the status says each refusal and the server goes on as before, listed
/// at STUN's port and reached by hole punching.
#[test]
fn a_router_that_refuses_leaves_hole_punching() {
    let master = StandIn::start(ip(2), 1).unwrap();
    let url = master.url();
    let nat = Arc::new(Nat::new(NatKind::PortRestricted, ip(2)));
    let gateway = Gateway::start(
        ip(6),
        GatewayRules {
            refuse: Some(2),
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let igd = Igd::start(
        ip(6),
        IgdRules {
            refuse: Some((606, "Action not authorized")),
            ..IgdRules::default()
        },
    )
    .unwrap();
    let s = setup_with(
        nat,
        master,
        &url,
        [ip(2), ip(4), ip(5)],
        Some(map_config(gateway.addr(), igd.ssdp())),
    );
    s.until("the verdict after the registration", |n| {
        n.reach.as_ref().is_some_and(|r| {
            r.master_saw.is_some() && r.verdict == Verdict::Punchable { untested: false }
        })
    });
    let Some(PortMap::Failed(failures)) = s.mapping() else {
        panic!("{:?}", s.mapping());
    };
    assert_eq!(
        failures.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
        Protocol::ALL
    );
    let public = s.nat.public_of(s.server.local_addr());
    assert_eq!(
        s.master.ports()[0].1,
        public[0].port(),
        "STUN's port listed"
    );
    let lines = {
        let reach = s.state.lock().unwrap().reach.clone().unwrap();
        reach.mapping_line().unwrap()
    };
    assert!(lines.starts_with("port mapping: none (PCP: "), "{lines}");
    assert!(lines.contains("UPnP-IGD: "), "{lines}");
    assert!(
        lines.ends_with("players still come in by hole punching"),
        "{lines}"
    );
    let (at, _client) = s.join().unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(at, public[0]);
}

/// **A loopback game registers at once** (round eight's smoke test: a
/// server on `127.0.0.1` waited about 3 s on two STUN queries that could
/// not be answered before it registered): the default STUN not asked, the
/// line saying why, the port bound listed.
#[test]
fn a_loopback_game_registers_without_asking_stun() {
    let master = StandIn::start(IpAddr::from([127, 0, 0, 1]), 1).unwrap();
    let cert = ServerCert::generate().unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, transport()).unwrap();
    let state: Arc<Mutex<ListingNow>> = Arc::default();
    let mut config = ListingConfig::new(&master.url(), server.fingerprint());
    config.nat = NatConfig::from_option(None);
    assert_eq!(config.nat.stun, stun::DEFAULT_SERVER);
    // The router asked by default (ADR 0162): a loopback game asks none.
    config.nat.portmap = Some(MapConfig {
        bind: IpAddr::from([127, 0, 0, 1]),
        ..MapConfig::default()
    });
    let port = server.local_addr().port();
    let hooks = Hooks {
        facts: Box::new(move || {
            Some(Facts {
                name: "on the loopback".into(),
                port,
                mode: "melee",
                map: "FRE2".into(),
                slots: 4,
                rules: "enhanced".into(),
                players: 0,
                state: ServerState::Lobby,
                locked: false,
                connections: 0,
            })
        }),
        state: state.clone(),
        side: Some(server.side()),
    };
    let started = Instant::now();
    let listing = listing::spawn(config, hooks).unwrap();
    while master.ports().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(10), "never listed");
        std::thread::sleep(Duration::from_millis(5));
    }
    let took = started.elapsed();
    println!("listed {} ms after the listing started", took.as_millis());
    assert!(took < Duration::from_millis(1000), "{took:?}");
    assert_eq!(master.ports()[0].1, port, "the port bound");
    let reach = state.lock().unwrap().reach.clone().unwrap();
    assert_eq!(
        reach.verdict,
        Verdict::Loopback(IpAddr::from([127, 0, 0, 1]))
    );
    assert!(
        reach.line().contains("which only this machine reaches"),
        "{}",
        reach.line()
    );
    assert_eq!(state.lock().unwrap().mapping, None, "no router asked");
    assert_eq!(reach.mapping_line(), None);
    listing.finish();
}

/// **Through the real Worker** (`tools/master-server` under `wrangler dev
/// --ip 127.0.0.1`, its address in `MERCS_TEST_WRANGLER_URL`): the host
/// behind a port-restricted NAT and the player behind another, every
/// address `127.0.0.1` (the Worker takes the player's IP from its TCP
/// connection and checks the punch's `addr` against it). The player's
/// direct attempt is dropped; the Worker's introduction gets it in.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs the Worker under wrangler dev; MERCS_TEST_WRANGLER_URL=http://127.0.0.1:<port>"]
fn both_behind_routers_through_the_real_worker() {
    // A suite run with --include-ignored and no Worker passes it by.
    let Ok(url) = std::env::var("MERCS_TEST_WRANGLER_URL") else {
        println!("skipped: MERCS_TEST_WRANGLER_URL names no Worker under wrangler dev");
        return;
    };
    // A stand-in nobody asks: the Setup's shape.
    let unused = StandIn::start(IpAddr::from([127, 0, 0, 1]), 30).unwrap();
    let one = IpAddr::from([127, 0, 0, 1]);
    let s = setup_at(NatKind::PortRestricted, unused, &url, [one; 3]);
    s.until("listed, checked and the rendezvous open", |n| {
        n.reach
            .as_ref()
            .is_some_and(|r| r.rendezvous && r.verdict == Verdict::Punchable { untested: false })
    });
    let id = match &s.state.lock().unwrap().state {
        mercs_server::status::Listing::Listed { id, .. } => id.clone(),
        other => panic!("{other:?}"),
    };
    let public = s.nat.public_of(s.server.local_addr())[0];
    // The Worker lists the router's port.
    let list = mercs_master::Master::new(&url)
        .unwrap()
        .list(&mercs_master::ListQuery::default())
        .unwrap();
    let entry = list.servers.iter().find(|e| e.id == id).expect("listed");
    assert_eq!(entry.port, public.port());
    println!("the Worker lists {} at {}", entry.id, entry.endpoint);
    let client_nat = Nat::new(NatKind::PortRestricted, one);
    let m = mercs_master::Master::new(&url).unwrap();
    let mut stages = Vec::new();
    let got = reach::connect(
        Some(&m),
        &id,
        entry.endpoint.parse().unwrap(),
        s.server.fingerprint(),
        transport(),
        &ReachOptions {
            stun: s.stun_spec.clone(),
            stun_query: quick(),
            route: client_nat.router(),
            ..ReachOptions::default()
        },
        &mut |st| stages.push(st),
    );
    let (at, _client) = got.unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    println!(
        "stages {stages:?}; connected to {at}; the host's NAT dropped {}, the player's {}",
        s.nat.dropped(),
        client_nat.dropped()
    );
    assert_eq!(
        stages.len(),
        4,
        "the direct attempt failed first: {stages:?}"
    );
    assert!(s.nat.dropped() > 0);
    let mut connected = false;
    for _ in 0..50 {
        if let Some(NetEvent::Connected { .. }) = s.server.wait(Duration::from_millis(100)) {
            connected = true;
            break;
        }
    }
    assert!(connected);
    s.until("the introduction counted", |n| {
        n.reach.as_ref().is_some_and(|r| r.introductions == 1)
    });
}

/// **The mapping's thread renews and deletes** (ADR 0162): a PCP router
/// granting 6 s (renewed at the 5 s floor), the renewal seen at the
/// router, the state kept `Mapped`; the finish deletes it.
#[test]
fn the_mapping_thread_renews_before_the_lease_ends_and_deletes_at_the_stop() {
    let gateway = Gateway::start(
        ip(6),
        GatewayRules {
            max_lifetime: 6,
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let silent = std::net::UdpSocket::bind((ip(7), 0)).unwrap();
    let game = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let state: Arc<Mutex<ListingNow>> = Arc::default();
    let mapper = mercs_server::mapping::Mapper::spawn(
        map_config(gateway.addr(), silent.local_addr().unwrap()),
        game.local_addr().unwrap(),
        state.clone(),
    )
    .unwrap()
    .expect("a loopback router may be asked");
    let maps = || {
        gateway
            .asked()
            .iter()
            .filter(|a| a.what == "map" && a.result == 0)
            .count()
    };
    let until = Instant::now() + Duration::from_secs(10);
    while maps() < 2 {
        assert!(Instant::now() < until, "not renewed: {:?}", gateway.asked());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(matches!(
        state.lock().unwrap().mapping,
        Some(PortMap::Mapped {
            protocol: Protocol::Pcp,
            lease_s: 6,
            ..
        })
    ));
    assert_eq!(gateway.mappings().len(), 1);
    mapper.finish();
    assert_eq!(
        state.lock().unwrap().mapping,
        Some(PortMap::Removed(Ok(())))
    );
    assert!(gateway.mappings().is_empty());
}
