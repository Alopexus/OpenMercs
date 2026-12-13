//! **A client reaching a listed server behind a NAT** (ADR 0160), on the
//! loopback alone: a userspace NAT (`mercs_net::nat_relay`) in front of the
//! server's game port, a STUN stand-in, the stand-in master's rendezvous,
//! the server's side kept by a [`Keeper`] punching through its game port
//! (`SidePort`), and the client's [`reach::connect`].

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use mercs_master::reach::{self, ReachError, ReachOptions, Stage};
use mercs_master::rendezvous::{Keeper, StandIn};
use mercs_master::{Master, Registration, ServerState};
use mercs_net::identity::ServerCert;
use mercs_net::nat_relay::{self, Nat, NatKind};
use mercs_net::stun::{self, QueryOptions};
use mercs_net::transport::{Client, NetEvent, Server, TransportOptions};

/// A loopback address of its own where the system has them.
fn ip(n: u8) -> IpAddr {
    if nat_relay::loopback_range() {
        IpAddr::from([127, 0, 0, n])
    } else {
        IpAddr::from([127, 0, 0, 1])
    }
}

fn transport() -> TransportOptions {
    TransportOptions {
        idle_timeout: Duration::from_secs(3),
        ..TransportOptions::default()
    }
}

fn quick() -> QueryOptions {
    QueryOptions {
        waits: vec![Duration::from_millis(300); 3],
    }
}

/// **A host behind `kind`**: the server, its NAT, its STUN mapping, its
/// listing at the stand-in master and its rendezvous kept on a thread.
struct Host {
    server: Server,
    nat: Arc<Nat>,
    endpoint: SocketAddr,
    id: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    fn start(kind: NatKind, master: &StandIn, stun_at: SocketAddr) -> Self {
        Self::start_punching(kind, master, stun_at, true)
    }

    /// With `punches` false, the host hears the introduction and sends
    /// nothing (the control).
    fn start_punching(kind: NatKind, master: &StandIn, stun_at: SocketAddr, punches: bool) -> Self {
        let cert = ServerCert::generate().unwrap();
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, transport()).unwrap();
        let nat = Arc::new(Nat::new(kind, ip(2)));
        let side = server.side();
        let public = stun::query(&side, nat.route(stun_at), &quick()).unwrap();
        assert_eq!(public.ip(), ip(2), "the NAT's address");
        assert_ne!(public, server.local_addr(), "mapped");
        let m = Master::new(&master.url()).unwrap();
        let mut listing = m
            .register(&Registration {
                name: "behind a router".into(),
                port: public.port(),
                mode: "melee".into(),
                map: "luthien".into(),
                slots: 8,
                rules: "classic".into(),
                version: "0.1.0".into(),
                fingerprint: mercs_net::identity::hex(&server.fingerprint()),
                players: 0,
                state: ServerState::Lobby,
                locked: false,
            })
            .unwrap();
        let id = listing.id.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (stop, nat) = (stop.clone(), nat.clone());
            std::thread::spawn(move || {
                let mut keeper = Keeper::new();
                while !stop.load(Ordering::Relaxed) {
                    keeper.wait(
                        &m,
                        &mut listing,
                        Duration::from_millis(500),
                        &|| stop.load(Ordering::Relaxed),
                        &mut |client| {
                            if !punches {
                                return;
                            }
                            let (side, to) = (side.clone(), nat.route(client));
                            std::thread::spawn(move || {
                                stun::punch(&side, to, 20, Duration::from_millis(100));
                            });
                        },
                    );
                }
                keeper.reset();
            })
        };
        // The keeper's socket open before a client asks.
        for _ in 0..50 {
            if master.opened() > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Self {
            endpoint: SocketAddr::new(ip(2), public.port()),
            server,
            nat,
            id,
            stop,
            thread: Some(thread),
        }
    }

    /// The server's `Connected`, within a few seconds.
    fn accepted(&self) -> bool {
        for _ in 0..50 {
            if let Some(NetEvent::Connected { .. }) = self.server.wait(Duration::from_millis(100)) {
                return true;
            }
        }
        false
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The client's way in to `host`: where it got in (or why not), the stages,
/// and the connected client, kept open so the host hears it (dropped at
/// once, it closed straight after its handshake, and the host's
/// `Connected` raced its close: a third of the runs).
fn join(
    master: &StandIn,
    host: &Host,
    stun_at: SocketAddr,
    route: nat_relay::Route,
) -> (Result<SocketAddr, ReachError>, Vec<Stage>, Option<Client>) {
    let m = Master::new(&master.url()).unwrap();
    let options = ReachOptions {
        stun: stun_at.to_string(),
        stun_query: quick(),
        route,
        ..ReachOptions::default()
    };
    let mut stages = Vec::new();
    let got = reach::connect(
        Some(&m),
        &host.id,
        host.endpoint,
        host.server.fingerprint(),
        transport(),
        &options,
        &mut |s| stages.push(s),
    )
    .map(|(at, client)| {
        client.send_reliable(b"hello".to_vec());
        (at, client)
    });
    match got {
        Ok((at, client)) => (Ok(at), stages, Some(client)),
        Err(e) => (Err(e), stages, None),
    }
}

#[test]
fn a_client_gets_in_through_a_port_restricted_nat_after_the_punch() {
    let master = StandIn::start(ip(2), 30).unwrap();
    let stun_server = stun::StandIn::start(SocketAddr::new(ip(4), 0)).unwrap();
    let host = Host::start(NatKind::PortRestricted, &master, stun_server.addr());
    let dropped_before = host.nat.dropped();
    let (got, stages, _client) = join(&master, &host, stun_server.addr(), nat_relay::direct());
    let at = got.unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(at, host.endpoint);
    assert_eq!(
        stages,
        [
            Stage::Direct,
            Stage::Stun,
            Stage::Introducing,
            Stage::Punching
        ],
        "the direct attempt failed first"
    );
    assert!(
        host.nat.dropped() > dropped_before,
        "the NAT dropped the direct attempt"
    );
    assert!(host.accepted());
    assert_eq!(master.punches(), 1);
}

#[test]
fn an_address_restricted_nat_too_and_a_client_behind_its_own_nat() {
    if !nat_relay::loopback_range() {
        println!("skipped: this system has no loopback addresses beyond 127.0.0.1");
        return;
    }
    let master = StandIn::start(ip(2), 30).unwrap();
    // The client's NAT is at another loopback address than its TCP comes
    // from.
    master.set_check_ip(false);
    let stun_server = stun::StandIn::start(SocketAddr::new(ip(4), 0)).unwrap();
    let host = Host::start(NatKind::AddressRestricted, &master, stun_server.addr());
    let client_nat = Nat::new(NatKind::PortRestricted, ip(3));
    let (got, stages, _client) = join(&master, &host, stun_server.addr(), client_nat.router());
    got.unwrap_or_else(|e| panic!("{e}: {}", e.plain()));
    assert_eq!(stages.last(), Some(&Stage::Punching));
    assert!(host.nat.dropped() > 0, "the direct attempt was dropped");
    assert!(host.accepted());
}

#[test]
fn a_symmetric_nat_is_not_passed_and_the_player_is_told_plainly() {
    let master = StandIn::start(ip(2), 30).unwrap();
    let stun_server = stun::StandIn::start(SocketAddr::new(ip(4), 0)).unwrap();
    let host = Host::start(NatKind::Symmetric, &master, stun_server.addr());
    let (got, stages, _) = join(&master, &host, stun_server.addr(), nat_relay::direct());
    let e = got.expect_err("hole punching cannot pass a symmetric NAT");
    assert!(matches!(e, ReachError::Punched { .. }), "{e}");
    assert!(e.plain().contains("symmetric"), "{}", e.plain());
    assert_eq!(stages.last(), Some(&Stage::Punching));
    assert_eq!(master.punches(), 1, "the introduction was made");
}

#[test]
fn a_server_without_its_socket_is_said_plainly() {
    let master = StandIn::start(ip(2), 30).unwrap();
    let stun_server = stun::StandIn::start(SocketAddr::new(ip(4), 0)).unwrap();
    // Registered, no rendezvous: the master says try directly.
    let cert = ServerCert::generate().unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, transport()).unwrap();
    let nat = Nat::new(NatKind::PortRestricted, ip(2));
    let public = stun::query(&server.side(), nat.route(stun_server.addr()), &quick()).unwrap();
    let m = Master::new(&master.url()).unwrap();
    let listing = m
        .register(&Registration {
            name: "no socket".into(),
            port: public.port(),
            mode: "melee".into(),
            map: "luthien".into(),
            slots: 8,
            rules: "classic".into(),
            version: "0.1.0".into(),
            fingerprint: mercs_net::identity::hex(&server.fingerprint()),
            players: 0,
            state: ServerState::Lobby,
            locked: false,
        })
        .unwrap();
    let options = ReachOptions {
        stun: stun_server.addr().to_string(),
        stun_query: quick(),
        ..ReachOptions::default()
    };
    let e = reach::connect(
        Some(&m),
        &listing.id,
        SocketAddr::new(ip(2), public.port()),
        server.fingerprint(),
        transport(),
        &options,
        &mut |_| {},
    )
    .map(|_| ())
    .expect_err("not reachable");
    assert!(
        e.plain().contains("not taking introductions"),
        "{}",
        e.plain()
    );
}

/// **The control**: the same NAT and introduction, the host sending
/// nothing back; the client stays out, so the punch is what let it in.
#[test]
fn without_the_hosts_punch_the_client_stays_out() {
    let master = StandIn::start(ip(2), 30).unwrap();
    let stun_server = stun::StandIn::start(SocketAddr::new(ip(4), 0)).unwrap();
    let host = Host::start_punching(NatKind::PortRestricted, &master, stun_server.addr(), false);
    let (got, _, _) = join(&master, &host, stun_server.addr(), nat_relay::direct());
    assert!(matches!(got, Err(ReachError::Punched { .. })), "{got:?}");
    assert_eq!(master.punches(), 1);
}
