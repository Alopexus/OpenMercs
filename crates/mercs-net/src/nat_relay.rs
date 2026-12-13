//! **A userspace NAT for tests** (ADR 0160): a UDP relay on the loopback
//! that stands for a home router, so a test shows a client that cannot
//! reach a server directly getting in after a hole punch, and a NAT that
//! hole punching cannot pass refusing it, with no real router and no
//! public host.
//!
//! The hosts behind it ("inside") reach an outside address `X` by sending
//! to [`Nat::route`]`(X)`, a socket of the relay's that stands for `X` on
//! the inside (a real NAT needs no such address: the inside sends to `X`
//! and the router rewrites the source; a test on one machine cannot route
//! that way). What the relay sends on to `X` leaves from the inside
//! socket's **mapping**, a socket of the relay's at
//! [`Nat::new`]'s outside address, which is what `X` sees as the inside
//! host's address (a STUN stand-in answers with it). What arrives at a
//! mapping from outside is passed in, from `route(Y)`, only as the
//! [`NatKind`] allows:
//!
//! - [`NatKind::AddressRestricted`]: one mapping per inside socket; in
//!   only from an IP the inside socket has sent to;
//! - [`NatKind::PortRestricted`]: one mapping per inside socket; in only
//!   from an address and port it has sent to;
//! - [`NatKind::Symmetric`]: a mapping per inside socket **and
//!   destination** (another public port toward each); in only from that
//!   destination. Hole punching cannot pass it: the port the server was
//!   listed at (its STUN mapping) is not the one it punches from.
//!
//! Everything else that arrives from outside is dropped and counted
//! ([`Nat::dropped`]).
//!
//! **A port mapping** (ADR 0162's stand-in routers): [`Nat::open`] gives an
//! inside socket one mapping that lets in anything from anywhere and that
//! the inside's datagrams leave from toward every destination (a symmetric
//! NAT's included), as a router's forwarded port does; [`Nat::close`]
//! filters it again.

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// **Where an inside host sends to reach an outside address** (the identity
/// with no NAT in the way): what a test hands the server's punch and the
/// client's way in.
pub type Route = Arc<dyn Fn(SocketAddr) -> SocketAddr + Send + Sync>;

/// The identity [`Route`]: no NAT between a host and the internet.
#[must_use]
pub fn direct() -> Route {
    Arc::new(|a| a)
}

/// **How the NAT maps and filters** (RFC 4787's terms in each variant's
/// note).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NatKind {
    /// Endpoint-independent mapping, address-dependent filtering.
    AddressRestricted,
    /// Endpoint-independent mapping, address- and port-dependent
    /// filtering (the commonest home router).
    PortRestricted,
    /// Address- and port-dependent mapping and filtering.
    Symmetric,
}

/// One inside socket's way out (for a symmetric NAT, toward one
/// destination).
struct Mapping {
    socket: UdpSocket,
    inside: SocketAddr,
    /// A symmetric mapping's one destination.
    only: Option<SocketAddr>,
    sent_to: Mutex<HashSet<SocketAddr>>,
    /// Forwarded: in from anyone ([`Nat::open`]).
    open: AtomicBool,
}

/// A mapping's key: the inside socket, and for a symmetric NAT the
/// destination.
type MappingKey = (SocketAddr, Option<SocketAddr>);

struct Shared {
    kind: NatKind,
    outside_ip: IpAddr,
    stop: AtomicBool,
    dropped: AtomicU64,
    passed: AtomicU64,
    /// The inside's stand-ins for outside addresses: `route(X)`'s socket.
    proxies: Mutex<HashMap<SocketAddr, Arc<UdpSocket>>>,
    /// Keyed by inside socket, and for a symmetric NAT the destination.
    mappings: Mutex<HashMap<MappingKey, Arc<Mapping>>>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

/// **The relay.** Dropping it stops every thread.
pub struct Nat {
    shared: Arc<Shared>,
}

const POLL: Duration = Duration::from_millis(20);

impl Nat {
    /// A NAT of `kind` whose mappings are at `outside_ip` (a test's
    /// `127.0.0.1`, or another loopback address where the system has them).
    #[must_use]
    pub fn new(kind: NatKind, outside_ip: IpAddr) -> Self {
        Self {
            shared: Arc::new(Shared {
                kind,
                outside_ip,
                stop: AtomicBool::new(false),
                dropped: AtomicU64::new(0),
                passed: AtomicU64::new(0),
                proxies: Mutex::default(),
                mappings: Mutex::default(),
                threads: Mutex::default(),
            }),
        }
    }

    /// **The inside's address for `outside`**: send there to reach it.
    ///
    /// # Panics
    /// When the loopback refuses a socket.
    #[must_use]
    pub fn route(&self, outside: SocketAddr) -> SocketAddr {
        Shared::proxy(&self.shared, outside)
            .expect("a loopback socket")
            .local_addr()
            .expect("an address")
    }

    /// [`Self::route`] as a [`Route`].
    #[must_use]
    pub fn router(&self) -> Route {
        let shared = self.shared.clone();
        Arc::new(move |outside| {
            Shared::proxy(&shared, outside)
                .and_then(|p| p.local_addr())
                .unwrap_or(outside)
        })
    }

    /// Datagrams from outside that the filter dropped.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Datagrams from outside that it let in.
    #[must_use]
    pub fn passed(&self) -> u64 {
        self.shared.passed.load(Ordering::Relaxed)
    }

    /// **Forward to `inside`**: its mapping (made now when it has none
    /// toward every destination) lets in anything from anywhere, and the
    /// inside's datagrams leave from it; its public address.
    pub fn open(&self, inside: SocketAddr) -> io::Result<SocketAddr> {
        let m = Shared::mapping_for(&self.shared, (inside, None))?;
        m.open.store(true, Ordering::Relaxed);
        m.socket.local_addr()
    }

    /// The forward [`Self::open`] made, filtered again.
    pub fn close(&self, inside: SocketAddr) {
        if let Some(m) = self
            .shared
            .mappings
            .lock()
            .expect("mappings")
            .get(&(inside, None))
        {
            m.open.store(false, Ordering::Relaxed);
        }
    }

    /// The public addresses the inside socket `inside` is mapped to so far.
    #[must_use]
    pub fn public_of(&self, inside: SocketAddr) -> Vec<SocketAddr> {
        let mut out: Vec<SocketAddr> = self
            .shared
            .mappings
            .lock()
            .expect("mappings")
            .values()
            .filter(|m| m.inside == inside)
            .filter_map(|m| m.socket.local_addr().ok())
            .collect();
        out.sort();
        out
    }
}

impl Drop for Nat {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        let threads = std::mem::take(&mut *self.shared.threads.lock().expect("threads"));
        for t in threads {
            let _ = t.join();
        }
    }
}

fn socket(ip: IpAddr) -> io::Result<UdpSocket> {
    let s = UdpSocket::bind(SocketAddr::new(ip, 0))?;
    s.set_read_timeout(Some(POLL))?;
    Ok(s)
}

impl Shared {
    fn spawn(self: &Arc<Self>, name: &str, f: impl FnOnce() + Send + 'static) {
        if let Ok(t) = std::thread::Builder::new().name(name.into()).spawn(f) {
            self.threads.lock().expect("threads").push(t);
        }
    }

    /// `route(outside)`'s socket, made (and its reader started) the first
    /// time.
    fn proxy(self: &Arc<Self>, outside: SocketAddr) -> io::Result<Arc<UdpSocket>> {
        let mut proxies = self.proxies.lock().expect("proxies");
        if let Some(p) = proxies.get(&outside) {
            return Ok(p.clone());
        }
        let p = Arc::new(socket(IpAddr::from([127, 0, 0, 1]))?);
        proxies.insert(outside, p.clone());
        drop(proxies);
        let (me, reader) = (self.clone(), p.clone());
        self.spawn("nat proxy", move || me.read_inside(&reader, outside));
        Ok(p)
    }

    /// The inside's datagrams for `outside`, out through their mapping.
    fn read_inside(self: &Arc<Self>, proxy: &UdpSocket, outside: SocketAddr) {
        let mut buf = vec![0u8; 65536];
        while !self.stop.load(Ordering::Relaxed) {
            let Ok((n, inside)) = proxy.recv_from(&mut buf) else {
                continue;
            };
            let Ok(mapping) = self.mapping(inside, outside) else {
                continue;
            };
            mapping.sent_to.lock().expect("sent_to").insert(outside);
            let _ = mapping.socket.send_to(&buf[..n], outside);
        }
    }

    /// The mapping `inside`'s datagram to `outside` leaves from: a
    /// forwarded one ([`Nat::open`]) whatever the kind.
    fn mapping(
        self: &Arc<Self>,
        inside: SocketAddr,
        outside: SocketAddr,
    ) -> io::Result<Arc<Mapping>> {
        if let Some(m) = self.mappings.lock().expect("mappings").get(&(inside, None)) {
            if m.open.load(Ordering::Relaxed) {
                return Ok(m.clone());
            }
        }
        let key = (inside, (self.kind == NatKind::Symmetric).then_some(outside));
        Self::mapping_for(self, key)
    }

    /// The mapping of `key`, made (and its reader started) the first time.
    fn mapping_for(self: &Arc<Self>, key: MappingKey) -> io::Result<Arc<Mapping>> {
        let inside = key.0;
        let mut mappings = self.mappings.lock().expect("mappings");
        if let Some(m) = mappings.get(&key) {
            return Ok(m.clone());
        }
        let m = Arc::new(Mapping {
            socket: socket(self.outside_ip)?,
            inside,
            only: key.1,
            sent_to: Mutex::default(),
            open: AtomicBool::new(false),
        });
        mappings.insert(key, m.clone());
        drop(mappings);
        let (me, reader) = (self.clone(), m.clone());
        self.spawn("nat mapping", move || me.read_outside(&reader));
        Ok(m)
    }

    /// What arrives at a mapping from outside, in to its inside socket
    /// when the filter allows.
    fn read_outside(self: &Arc<Self>, mapping: &Mapping) {
        let mut buf = vec![0u8; 65536];
        while !self.stop.load(Ordering::Relaxed) {
            let Ok((n, from)) = mapping.socket.recv_from(&mut buf) else {
                continue;
            };
            let allowed = mapping.open.load(Ordering::Relaxed) || {
                let sent = mapping.sent_to.lock().expect("sent_to");
                match self.kind {
                    NatKind::AddressRestricted => sent.iter().any(|a| a.ip() == from.ip()),
                    NatKind::PortRestricted => sent.contains(&from),
                    NatKind::Symmetric => mapping.only == Some(from) && sent.contains(&from),
                }
            };
            if !allowed {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            self.passed.fetch_add(1, Ordering::Relaxed);
            if let Ok(proxy) = self.proxy(from) {
                let _ = proxy.send_to(&buf[..n], mapping.inside);
            }
        }
    }
}

/// **Whether the system answers on loopback addresses beyond
/// `127.0.0.1`** (Windows and Linux do; macOS has only `127.0.0.1` unless
/// told), so a test can put each NAT at an address of its own.
#[must_use]
pub fn loopback_range() -> bool {
    UdpSocket::bind("127.0.0.2:0").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (UdpSocket, UdpSocket) {
        let a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        for s in [&a, &b] {
            s.set_read_timeout(Some(Duration::from_millis(300)))
                .unwrap();
        }
        (a, b)
    }

    fn recv(s: &UdpSocket) -> Option<(Vec<u8>, SocketAddr)> {
        let mut buf = [0u8; 64];
        s.recv_from(&mut buf)
            .ok()
            .map(|(n, a)| (buf[..n].to_vec(), a))
    }

    #[test]
    fn port_restricted_lets_in_only_whom_the_inside_sent_to() {
        let nat = Nat::new(NatKind::PortRestricted, IpAddr::from([127, 0, 0, 1]));
        let (inside, outside) = pair();
        let stranger = UdpSocket::bind("127.0.0.1:0").unwrap();
        let o = outside.local_addr().unwrap();
        inside.send_to(b"out", nat.route(o)).unwrap();
        let (got, public) = recv(&outside).expect("out through the NAT");
        assert_eq!(got, b"out");
        assert_ne!(public, inside.local_addr().unwrap());
        assert_eq!(nat.public_of(inside.local_addr().unwrap()), vec![public]);
        // A stranger at the mapping is dropped; the one sent to is let in,
        // and seen inside as coming from its route.
        stranger.send_to(b"knock", public).unwrap();
        outside.send_to(b"back", public).unwrap();
        let (got, from) = recv(&inside).expect("in through the NAT");
        assert_eq!(got, b"back");
        assert_eq!(from, nat.route(o));
        assert!(recv(&inside).is_none(), "the stranger stays out");
        assert_eq!(nat.dropped(), 1);
    }

    #[test]
    fn symmetric_maps_each_destination_to_its_own_port() {
        let nat = Nat::new(NatKind::Symmetric, IpAddr::from([127, 0, 0, 1]));
        let (inside, a) = pair();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        b.set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        inside
            .send_to(b"1", nat.route(a.local_addr().unwrap()))
            .unwrap();
        inside
            .send_to(b"2", nat.route(b.local_addr().unwrap()))
            .unwrap();
        let (_, pa) = recv(&a).unwrap();
        let (_, pb) = recv(&b).unwrap();
        assert_ne!(pa, pb, "another public port toward each");
        // b at a's mapping is dropped, though the inside has sent to b.
        b.send_to(b"x", pa).unwrap();
        assert!(recv(&inside).is_none());
        assert_eq!(nat.dropped(), 1);
    }
    /// **A forwarded port** (ADR 0162): a stranger gets in at the opened
    /// mapping, even through a symmetric NAT, and the inside's answers
    /// leave from it; closed, the stranger is dropped again.
    #[test]
    fn an_opened_mapping_lets_anyone_in() {
        let nat = Nat::new(NatKind::Symmetric, IpAddr::from([127, 0, 0, 1]));
        let (inside, stranger) = pair();
        let public = nat.open(inside.local_addr().unwrap()).unwrap();
        stranger.send_to(b"knock", public).unwrap();
        let (got, from) = recv(&inside).expect("in at the forwarded port");
        assert_eq!(got, b"knock");
        assert_eq!(from, nat.route(stranger.local_addr().unwrap()));
        inside.send_to(b"answer", from).unwrap();
        let (got, at) = recv(&stranger).expect("the answer out");
        assert_eq!((got.as_slice(), at), (&b"answer"[..], public));
        assert_eq!(nat.public_of(inside.local_addr().unwrap()), vec![public]);
        nat.close(inside.local_addr().unwrap());
        let other = UdpSocket::bind("127.0.0.1:0").unwrap();
        other.send_to(b"knock", public).unwrap();
        assert!(recv(&inside).is_none(), "closed again");
        assert_eq!(nat.dropped(), 1);
    }
}
