//! LAN discovery: a client asks the segment which servers are there, and
//! every server answers (the plan's *On a LAN*).
//!
//! - **The query** is a small UDP datagram broadcast to port
//!   [`DISCOVERY_PORT`] (47199) on IPv4 (`255.255.255.255`) and sent to the
//!   link-local multicast group [`IPV6_GROUP`] on IPv6. It is padded to
//!   [`QUERY_BYTES`], at least the size of any reply, so the protocol
//!   amplifies nothing.
//! - **The reply** ([`ServerInfo`]) goes back to the query's source: the
//!   server's name, map, mode, players and slots, rules preset, protocol
//!   version and build, its game port and its certificate's fingerprint, so
//!   a client connects with the certificate pinned; and **where its game
//!   plays** ([`ServerInfo::game_families`], [`ServerInfo::game_ips`]): a
//!   server bound to `0.0.0.0` plays on IPv4 alone, so the IPv6 group's
//!   reply (a link-local address) is no address to join it at, and the
//!   reply names the IPv4 address its route back to the asker leaves from
//!   ([`reachable_ips`]). A client joins at [`LanServer::join_addresses`].
//!   (The owner's flight of round three: this PC's IPv4 broadcast leaves by
//!   a Hyper-V adapter, whose route to `255.255.255.255` outranks the
//!   Ethernet's, so only the IPv6 reply came, and the page joined its
//!   link-local address and timed out.)
//! - **A co-op lobby answers the same query** (ADR 0299) with a reply of
//!   its own magic ([`ServerInfo::lobby`]): the versus reply's fields, then
//!   the commander's name and whether the lobby is locked or in flight. A
//!   reader from before it, at the same protocol, stops at the magic and
//!   counts the reply as one it ignores, so it never lists a lobby as a
//!   game it would join by the net game's path; a versus server's reply is
//!   byte for byte as it was.
//! - **Nothing is sent while nobody is looking**: a server only ever
//!   answers ([`LanResponder`]), and a client only queries while its
//!   browser is open and ticked ([`LanBrowser`]), every few seconds.
//! - A server answers only addresses on its own networks (private,
//!   link-local, loopback; [`is_lan`]) unless told otherwise, and at most
//!   [`REPLIES_PER_SECOND`] times a second to one address.
//!
//! The port is a parameter everywhere, so tests bind ephemeral ports on
//! loopback; a match server answers on 47199 and plays on 47100.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};

use crate::bits::{BitError, BitReader, BitWriter};

/// The port a server answers discovery queries on.
pub const DISCOVERY_PORT: u16 = 47199;
/// The port a match server plays on.
pub const GAME_PORT: u16 = 47100;
/// The IPv6 link-local multicast group queries go to (`ff02::` with
/// "MW2M" in its low bits; unassigned).
pub const IPV6_GROUP: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0x4d57, 0x324d);
/// The discovery format's version, separate from the game protocol's. 2:
/// the reply says where the game plays ([`ServerInfo::game_families`],
/// [`ServerInfo::game_ips`]).
pub const DISCOVERY_VERSION: u8 = 2;
/// A query's size: no reply is larger.
pub const QUERY_BYTES: usize = 256;
/// Replies to one address in one second, at most.
pub const REPLIES_PER_SECOND: u32 = 8;

const QUERY_MAGIC: &[u8; 4] = b"MW2Q";
const REPLY_MAGIC: &[u8; 4] = b"MW2R";
/// A co-op lobby's reply (ADR 0299): a magic a reader before it refuses.
const LOBBY_MAGIC: &[u8; 4] = b"MW2L";

pub const MAX_NAME: usize = 32;
/// The commander's name in a lobby's reply, at most (the reply's other
/// fields at their longest leave this much under [`QUERY_BYTES`]).
pub const MAX_COMMANDER: usize = 16;
pub const MAX_MAP: usize = 32;
pub const MAX_RULES: usize = 16;
pub const MAX_BUILD: usize = 32;
/// The game addresses a reply names, at most.
pub const MAX_GAME_IPS: usize = 4;

/// [`ServerInfo::game_families`]' bit: the game plays on IPv4.
pub const PLAYS_IPV4: u8 = 1;
/// [`ServerInfo::game_families`]' bit: the game plays on IPv6.
pub const PLAYS_IPV6: u8 = 2;

/// What a server says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerInfo {
    pub name: String,
    pub map: String,
    /// MercNet's mode, as the lobby numbers it.
    pub mode: u8,
    pub players: u8,
    pub slots: u8,
    /// The rules preset ("Classic", "Enhanced", ...).
    pub rules: String,
    /// `msg::PROTOCOL_VERSION`: a client shows a mismatch as such.
    pub protocol: u16,
    pub build: String,
    /// The UDP port the game listens on, at the address that answered.
    pub game_port: u16,
    /// SHA-256 of the server's certificate.
    pub fingerprint: [u8; 32],
    /// The address families the game plays on ([`PLAYS_IPV4`],
    /// [`PLAYS_IPV6`]); none said (0), either. A game bound to `0.0.0.0`
    /// plays on IPv4 alone, whichever family the reply came by.
    pub game_families: u8,
    /// The addresses the game plays at, as the server knows them: the
    /// address its game socket is bound to, or for one bound to every
    /// address (`0.0.0.0`), its addresses on its routes back to the asker
    /// and out to the world ([`reachable_ips`], filled per reply). At most
    /// [`MAX_GAME_IPS`]; never a link-local IPv6 address, whose zone is the
    /// asker's own.
    pub game_ips: Vec<IpAddr>,
    /// **Whether the game seats a joiner's own Mechlab design** (protocol
    /// 30, `mercs-server --custom-designs`): a byte after the addresses,
    /// which a reader of the same version before it ignores, and a reply
    /// without it reads as stock only. A game row reads STOCK ONLY or
    /// CUSTOM ALLOWED from it.
    pub custom_designs: bool,
    /// **Whether the game bars Clan Mechs and technology** (`mercs-server
    /// --no-clan`, ADR 0296): a byte after [`Self::custom_designs`]', which
    /// a reader before it ignores, and a reply without it reads as allowed,
    /// as every server before it allowed them. A game row says NO CLAN
    /// beside its rules, and the Mech selector shows the Clan's unavailable.
    pub no_clan: bool,
    /// **A co-op lobby's, not a game's** (ADR 0299): the commander's lobby
    /// between missions, joined by the co-op join and not by the net game.
    /// Its reply has a magic of its own, which a reader before it ignores.
    /// [`Self::name`] is then the company, [`Self::map`] the contract's
    /// scenario (empty before one is chosen), [`Self::players`] the pilots
    /// in (the commander one of them) of [`Self::slots`].
    pub lobby: Option<LobbyInfo>,
}

/// What a co-op lobby's reply says beyond a game's (ADR 0299).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LobbyInfo {
    /// The commander's callsign, at most [`MAX_COMMANDER`] bytes.
    pub commander: String,
    /// A join must give the lobby's password.
    pub locked: bool,
    /// A mission is in flight: the lobby takes no one until it is settled.
    pub in_flight: bool,
}

/// [`LobbyInfo`]'s flags byte: locked.
const LOBBY_LOCKED: u8 = 1;
/// [`LobbyInfo`]'s flags byte: a mission in flight.
const LOBBY_IN_FLIGHT: u8 = 2;

impl ServerInfo {
    /// **The game is bound at `ip`** (its socket's address): the family it
    /// plays on, and `ip`, which the responder resolves per reply when it
    /// is unspecified. (`[::]` is taken as IPv6 alone, as Windows binds it;
    /// a dual-stack system's IPv4 replies then go unused, its IPv6 ones
    /// and the addresses named do not.)
    #[must_use]
    pub fn bound_at(mut self, ip: IpAddr) -> Self {
        self.game_families = if ip.is_ipv4() { PLAYS_IPV4 } else { PLAYS_IPV6 };
        self.game_ips = vec![ip];
        self
    }

    /// Whether the game plays on `ip`'s family (either, when none is said).
    #[must_use]
    pub fn plays_on(&self, ip: IpAddr) -> bool {
        let bit = if ip.is_ipv4() { PLAYS_IPV4 } else { PLAYS_IPV6 };
        self.game_families == 0 || self.game_families & bit != 0
    }
}

/// `text` cut to at most `max` bytes on a character boundary.
fn clip(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A query: the version and a number the replies echo.
pub fn encode_query(nonce: u32) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write_raw(QUERY_MAGIC);
    w.write_u8(DISCOVERY_VERSION);
    w.write_u32(nonce);
    let mut v = w.finish();
    v.resize(QUERY_BYTES, 0);
    v
}

/// A query's nonce, if `bytes` is a query this version answers.
pub fn decode_query(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < QUERY_BYTES {
        return None; // too short to be answered without amplifying
    }
    let mut r = BitReader::new(bytes);
    (r.read_array::<4>().ok()? == *QUERY_MAGIC && r.read_u8().ok()? == DISCOVERY_VERSION)
        .then(|| r.read_u32().ok())
        .flatten()
}

pub fn encode_reply(nonce: u32, info: &ServerInfo) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write_raw(if info.lobby.is_some() {
        LOBBY_MAGIC
    } else {
        REPLY_MAGIC
    });
    w.write_u8(DISCOVERY_VERSION);
    w.write_u32(nonce);
    w.write_str(clip(&info.name, MAX_NAME));
    w.write_str(clip(&info.map, MAX_MAP));
    w.write_u8(info.mode);
    w.write_u8(info.players);
    w.write_u8(info.slots);
    w.write_str(clip(&info.rules, MAX_RULES));
    w.write_u16(info.protocol);
    w.write_str(clip(&info.build, MAX_BUILD));
    w.write_u16(info.game_port);
    w.write_raw(&info.fingerprint);
    w.write_u8(info.game_families);
    let ips: Vec<&IpAddr> = info.game_ips.iter().take(MAX_GAME_IPS).collect();
    w.write_u8(ips.len() as u8);
    for ip in ips {
        match ip {
            IpAddr::V4(v4) => {
                w.write_u8(4);
                w.write_raw(&v4.octets());
            }
            IpAddr::V6(v6) => {
                w.write_u8(6);
                w.write_raw(&v6.octets());
            }
        }
    }
    w.write_u8(u8::from(info.custom_designs));
    w.write_u8(u8::from(info.no_clan));
    // A lobby's: after the two flags, which its reply always carries.
    if let Some(lobby) = &info.lobby {
        w.write_str(clip(&lobby.commander, MAX_COMMANDER));
        let mut flags = 0;
        if lobby.locked {
            flags |= LOBBY_LOCKED;
        }
        if lobby.in_flight {
            flags |= LOBBY_IN_FLIGHT;
        }
        w.write_u8(flags);
    }
    w.finish()
}

pub fn decode_reply(bytes: &[u8]) -> Result<(u32, ServerInfo), BitError> {
    let mut r = BitReader::new(bytes);
    let lobby = match r.read_array::<4>()? {
        magic if magic == *REPLY_MAGIC => false,
        magic if magic == *LOBBY_MAGIC => true,
        _ => return Err(BitError::Invalid),
    };
    if r.read_u8()? != DISCOVERY_VERSION {
        return Err(BitError::Invalid);
    }
    let nonce = r.read_u32()?;
    let info = ServerInfo {
        name: r.read_str(MAX_NAME)?,
        map: r.read_str(MAX_MAP)?,
        mode: r.read_u8()?,
        players: r.read_u8()?,
        slots: r.read_u8()?,
        rules: r.read_str(MAX_RULES)?,
        protocol: r.read_u16()?,
        build: r.read_str(MAX_BUILD)?,
        game_port: r.read_u16()?,
        fingerprint: r.read_array()?,
        game_families: r.read_u8()?,
        game_ips: Vec::new(),
        custom_designs: false,
        no_clan: false,
        lobby: None,
    };
    let count = usize::from(r.read_u8()?);
    if count > MAX_GAME_IPS {
        return Err(BitError::Invalid);
    }
    let mut info = info;
    for _ in 0..count {
        let ip = match r.read_u8()? {
            4 => IpAddr::V4(Ipv4Addr::from(r.read_array::<4>()?)),
            6 => IpAddr::V6(Ipv6Addr::from(r.read_array::<16>()?)),
            _ => return Err(BitError::Invalid),
        };
        info.game_ips.push(ip);
    }
    if lobby {
        // A lobby's reply was never without its flags or its own part.
        info.custom_designs = r.read_u8()? == 1;
        info.no_clan = r.read_u8()? == 1;
        let commander = r.read_str(MAX_COMMANDER)?;
        let flags = r.read_u8()?;
        info.lobby = Some(LobbyInfo {
            commander,
            locked: flags & LOBBY_LOCKED != 0,
            in_flight: flags & LOBBY_IN_FLIGHT != 0,
        });
        return Ok((nonce, info));
    }
    // A reply from before the flag ends here: stock only.
    info.custom_designs = r.read_u8().is_ok_and(|flag| flag == 1);
    // And one from before the Clan switch here: allowed (ADR 0296).
    info.no_clan = r.read_u8().is_ok_and(|flag| flag == 1);
    Ok((nonce, info))
}

/// Whether `ip` is on a network of one's own: private, link-local or
/// loopback (IPv4); loopback, link-local or unique-local (IPv6). Not the
/// carrier-grade shared range (`100.64.0.0/10`), which is the ISP's.
pub fn is_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_lan(IpAddr::V4(v4));
            }
            let seg = v6.segments()[0];
            v6.is_loopback() || (seg & 0xffc0) == 0xfe80 || (seg & 0xfe00) == 0xfc00
        }
    }
}

/// A UDP socket bound to `addr`, sharing the port with other servers on
/// the machine, IPv6 sockets IPv6 only (so `[::]` and `0.0.0.0` can both
/// hold a port on every system).
fn bind_shared(addr: SocketAddr) -> io::Result<UdpSocket> {
    let domain = if addr.is_ipv4() {
        Domain::IPV4
    } else {
        Domain::IPV6
    };
    let s = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    // There the first alone does not let two servers hold one port: the
    // second would not start.
    #[cfg(target_os = "macos")]
    s.set_reuse_port(true)?;
    if addr.is_ipv6() {
        s.set_only_v6(true)?;
    }
    s.bind(&addr.into())?;
    Ok(s.into())
}

/// Where a reply leaves for the world's IPv4 when the asker came by IPv6:
/// an address of the documentation range (`192.0.2.1`), which no network
/// holds, so the system's default route carries it. Nothing is sent; a
/// connected UDP socket only names its source.
const WORLD_V4: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 9);
/// [`WORLD_V4`] for IPv6 (`2001:db8::1`).
const WORLD_V6: SocketAddr = SocketAddr::new(
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
    9,
);

/// **The address this machine sends to `target` from**: a UDP socket
/// connected to it (nothing is sent) names the source its route picks.
/// Bound to the loopback for a loopback target, else to every address of
/// the family (a server's machine: the R2, never a desk's tests).
pub fn route_source(target: SocketAddr) -> Option<IpAddr> {
    let any: IpAddr = match (target.is_ipv4(), target.ip().is_loopback()) {
        (true, true) => Ipv4Addr::LOCALHOST.into(),
        (true, false) => Ipv4Addr::UNSPECIFIED.into(),
        (false, true) => Ipv6Addr::LOCALHOST.into(),
        (false, false) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let s = UdpSocket::bind(SocketAddr::new(any, 0)).ok()?;
    if target.ip() == IpAddr::V4(Ipv4Addr::BROADCAST) {
        s.set_broadcast(true).ok()?;
    }
    s.connect(target).ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

/// Whether `ip` is IPv6 link-local (`fe80::/10`): its zone is the asker's,
/// so it names no address to anyone else.
fn link_local_v6(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80)
}

/// **The game's addresses for a reply to `asker`** ([`ServerInfo::game_ips`]):
/// each address the game is bound to as it is, and in place of an
/// unspecified one (`0.0.0.0`, `[::]`), this machine's addresses of that
/// family on its route back to the asker (when the asker came by that
/// family) and on its default route (`route`: [`route_source`]; IPv4
/// broadcast's route when there is no default). Link-local IPv6 addresses
/// and repeats left out, at most [`MAX_GAME_IPS`].
pub fn reachable_ips(
    bound: &[IpAddr],
    asker: SocketAddr,
    route: impl Fn(SocketAddr) -> Option<IpAddr>,
) -> Vec<IpAddr> {
    let asker_ip = match asker.ip() {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    let mut out: Vec<IpAddr> = Vec::new();
    let add = |ip: Option<IpAddr>, out: &mut Vec<IpAddr>| {
        if let Some(ip) = ip
            && !ip.is_unspecified()
            && !link_local_v6(ip)
            && !out.contains(&ip)
        {
            out.push(ip);
        }
    };
    for &ip in bound {
        if !ip.is_unspecified() {
            add(Some(ip), &mut out);
            continue;
        }
        let v4 = ip.is_ipv4();
        if asker_ip.is_ipv4() == v4 && !link_local_v6(asker_ip) {
            add(route(SocketAddr::new(asker_ip, asker.port())), &mut out);
        }
        let before = out.len();
        add(route(if v4 { WORLD_V4 } else { WORLD_V6 }), &mut out);
        if v4 && out.len() == before && !out.iter().any(IpAddr::is_ipv4) {
            add(
                route(SocketAddr::new(Ipv4Addr::BROADCAST.into(), 9)),
                &mut out,
            );
        }
    }
    out.truncate(MAX_GAME_IPS);
    out
}

/// **Whether a co-op lobby bound at `bound` answers `asker`** (ADR 0299):
/// a lobby on every address answers anyone it hears; one bound to one
/// address (an adapter's, or the loopback) only an asker this machine's
/// route back reaches from that address (`route`: [`route_source`]), for
/// that is where the asker's join would have to come in. Its search may be
/// heard on another of the machine's networks, as its responder listens
/// on every address to hear a broadcast at all.
pub fn lobby_answers(
    bound: &[IpAddr],
    asker: SocketAddr,
    route: impl Fn(SocketAddr) -> Option<IpAddr>,
) -> bool {
    if bound.is_empty() || bound.iter().any(IpAddr::is_unspecified) {
        return true;
    }
    let asker_ip = match asker.ip() {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    route(SocketAddr::new(asker_ip, asker.port())).is_some_and(|from| bound.contains(&from))
}

/// Windows reports an ICMP port-unreachable from an earlier send as an
/// error on the next receive; it says nothing about this socket.
fn transient(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock
            | io::ErrorKind::TimedOut
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::Interrupted
    )
}

// ---------------------------------------------------------------- server

/// What a responder has done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResponderStats {
    pub queries: u64,
    pub replies: u64,
    /// Queries from addresses not on a network of the server's own.
    pub refused_foreign: u64,
    /// Queries over the per-address rate.
    pub refused_rate: u64,
    /// Datagrams that were not a query.
    pub ignored: u64,
}

#[derive(Default)]
struct Counters {
    queries: AtomicU64,
    replies: AtomicU64,
    refused_foreign: AtomicU64,
    refused_rate: AtomicU64,
    ignored: AtomicU64,
}

/// The responder's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponderOptions {
    /// The discovery port; 0 binds an ephemeral one (tests).
    pub port: u16,
    /// IPv4's unspecified address, or one interface's.
    pub ipv4: Ipv4Addr,
    /// Also answer on IPv6 (best effort: a machine without it answers on
    /// IPv4 alone).
    pub ipv6: bool,
    /// IPv6's unspecified address, or one interface's (tests use the
    /// loopback, so no wildcard bind raises the firewall's prompt).
    pub ipv6_addr: Ipv6Addr,
    /// Answer queries from any address, not only the server's own
    /// networks (a VPN's addresses, say).
    pub answer_anyone: bool,
}

impl Default for ResponderOptions {
    fn default() -> Self {
        Self {
            port: DISCOVERY_PORT,
            ipv4: Ipv4Addr::UNSPECIFIED,
            ipv6: true,
            ipv6_addr: Ipv6Addr::UNSPECIFIED,
            answer_anyone: false,
        }
    }
}

/// A server's discovery responder: a thread a socket that answers queries
/// with the current [`ServerInfo`] and sends nothing else. Dropping it
/// stops the threads.
pub struct LanResponder {
    info: Arc<Mutex<ServerInfo>>,
    counters: Arc<Counters>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    port: u16,
    ipv6: Option<io::Error>,
}

impl LanResponder {
    pub fn start(options: ResponderOptions, info: ServerInfo) -> io::Result<Self> {
        let v4 = bind_shared(SocketAddr::new(options.ipv4.into(), options.port))?;
        let port = v4.local_addr()?.port();
        let info = Arc::new(Mutex::new(info));
        let counters = Arc::new(Counters::default());
        let stop = Arc::new(AtomicBool::new(false));
        let mut sockets = vec![v4];
        let mut ipv6 = None;
        if options.ipv6 {
            let v6 = bind_shared(SocketAddr::new(options.ipv6_addr.into(), port)).inspect(|s| {
                // Joining the group is best effort too: unicast to the
                // port works without it.
                let _ = s.join_multicast_v6(&IPV6_GROUP, 0);
            });
            match v6 {
                Ok(s) => sockets.push(s),
                Err(e) => ipv6 = Some(e),
            }
        }
        let mut threads = Vec::new();
        for socket in sockets {
            socket.set_read_timeout(Some(Duration::from_millis(200)))?;
            let (info, counters, stop) = (info.clone(), counters.clone(), stop.clone());
            let anyone = options.answer_anyone;
            threads.push(
                std::thread::Builder::new()
                    .name("mercs-net discovery".into())
                    .spawn(move || answer(socket, info, counters, stop, anyone))?,
            );
        }
        Ok(Self {
            info,
            counters,
            stop,
            threads,
            port,
            ipv6,
        })
    }

    /// The port answered on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Why IPv6 is not answered, if it is not.
    pub fn ipv6_error(&self) -> Option<&io::Error> {
        self.ipv6.as_ref()
    }

    /// Change what the server says (a player joined, the map changed).
    pub fn set_info(&self, info: ServerInfo) {
        *self.info.lock().expect("the responder's info") = info;
    }

    pub fn info(&self) -> ServerInfo {
        self.info.lock().expect("the responder's info").clone()
    }

    pub fn stats(&self) -> ResponderStats {
        let c = &self.counters;
        ResponderStats {
            queries: c.queries.load(Ordering::Relaxed),
            replies: c.replies.load(Ordering::Relaxed),
            refused_foreign: c.refused_foreign.load(Ordering::Relaxed),
            refused_rate: c.refused_rate.load(Ordering::Relaxed),
            ignored: c.ignored.load(Ordering::Relaxed),
        }
    }
}

impl Drop for LanResponder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn answer(
    socket: UdpSocket,
    info: Arc<Mutex<ServerInfo>>,
    counters: Arc<Counters>,
    stop: Arc<AtomicBool>,
    anyone: bool,
) {
    let mut buf = [0u8; 1500];
    // Replies per address in the current second.
    let mut rate: HashMap<IpAddr, u32> = HashMap::new();
    let mut second = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(x) => x,
            Err(e) if transient(&e) => continue,
            Err(_) => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        let Some(nonce) = decode_query(&buf[..n]) else {
            counters.ignored.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        counters.queries.fetch_add(1, Ordering::Relaxed);
        if !anyone && !is_lan(from.ip()) {
            counters.refused_foreign.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let mut said = info.lock().expect("the responder's info").clone();
        if said.lobby.is_some() && !lobby_answers(&said.game_ips, from, route_source) {
            counters.refused_foreign.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        if second.elapsed() >= Duration::from_secs(1) {
            rate.clear();
            second = Instant::now();
        }
        let count = rate.entry(from.ip()).or_default();
        if *count >= REPLIES_PER_SECOND {
            counters.refused_rate.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        *count += 1;
        said.game_ips = reachable_ips(&said.game_ips, from, route_source);
        let reply = encode_reply(nonce, &said);
        if socket.send_to(&reply, from).is_ok() {
            counters.replies.fetch_add(1, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------- client

/// The browser's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserOptions {
    /// Where queries go: by default IPv4's broadcast and the IPv6 group on
    /// [`DISCOVERY_PORT`]. Add a favourite's address to ask it directly
    /// where broadcasts do not reach (some Wi-Fi, VPNs).
    pub targets: Vec<SocketAddr>,
    /// How often the list is refreshed while the browser is open.
    pub refresh: Duration,
    /// A server not heard from for this long leaves the list.
    pub expire: Duration,
}

impl BrowserOptions {
    /// Queries to `port` on IPv4 broadcast and the IPv6 group.
    pub fn on_port(port: u16) -> Self {
        Self {
            targets: vec![
                SocketAddr::new(Ipv4Addr::BROADCAST.into(), port),
                SocketAddr::new(IPV6_GROUP.into(), port),
            ],
            refresh: Duration::from_secs(3),
            expire: Duration::from_secs(10),
        }
    }
}

impl Default for BrowserOptions {
    fn default() -> Self {
        Self::on_port(DISCOVERY_PORT)
    }
}

/// A server the browser found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanServer {
    /// Where to connect: the replying address and its game port.
    pub game_addr: SocketAddr,
    /// The address that answered.
    pub answered_from: SocketAddr,
    /// Every address this server has answered from (IPv4 broadcast, the
    /// IPv6 group, a direct query), first first.
    pub addresses: Vec<SocketAddr>,
    pub info: ServerInfo,
    /// From the query to its reply, the latest.
    pub ping: Duration,
    pub last_seen: Instant,
}

impl LanServer {
    /// **Where to join it, best first**: each IPv4 address it answered from
    /// (when its game plays on IPv4), then the addresses its reply names
    /// ([`ServerInfo::game_ips`]), then each IPv6 address it answered from
    /// (when its game plays on IPv6, a link-local one with its zone), each
    /// with the game's port; [`Self::game_addr`] when none is left.
    #[must_use]
    pub fn join_addresses(&self) -> Vec<SocketAddr> {
        let port = self.info.game_port;
        let heard = |v4: bool| {
            self.addresses
                .iter()
                .filter(move |a| a.is_ipv4() == v4 && self.info.plays_on(a.ip()))
                .map(move |&a| {
                    let mut a = a;
                    a.set_port(port);
                    a
                })
        };
        let named = self
            .info
            .game_ips
            .iter()
            .filter(|ip| !ip.is_unspecified() && !link_local_v6(**ip))
            .map(|&ip| SocketAddr::new(ip, port));
        let mut out: Vec<SocketAddr> = Vec::new();
        for a in heard(true).chain(named).chain(heard(false)) {
            if !out.contains(&a) {
                out.push(a);
            }
        }
        if out.is_empty() {
            out.push(self.game_addr);
        }
        out
    }

    /// Whether it is a co-op lobby ([`ServerInfo::lobby`]), not a game.
    #[must_use]
    pub fn is_lobby(&self) -> bool {
        self.info.lobby.is_some()
    }

    /// **Where a co-op lobby is joined** (ADR 0299): the first address its
    /// reply names (the one it is bound to, or for every address its route
    /// back to this asker), with its port; else [`Self::join_addresses`]'
    /// first. Not the address that answered first: a lobby bound to one
    /// address hears a search on every one.
    #[must_use]
    pub fn lobby_address(&self) -> SocketAddr {
        self.info
            .game_ips
            .iter()
            .find(|ip| !ip.is_unspecified() && !link_local_v6(**ip))
            .map_or_else(
                || self.join_addresses()[0],
                |&ip| SocketAddr::new(ip, self.info.game_port),
            )
    }
}

/// What a browser has done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BrowserStats {
    pub queries_sent: u64,
    /// Sends that failed (no route, no IPv6...), per target.
    pub send_errors: u64,
    pub replies: u64,
    /// Replies to no query of ours, or malformed.
    pub ignored: u64,
}

/// A client's list of the servers on its LAN. It sends only from
/// [`Self::tick`], so a browser nobody ticks is silent.
pub struct LanBrowser {
    options: BrowserOptions,
    v4: UdpSocket,
    v6: Option<UdpSocket>,
    /// Queries in flight: nonce to when it was sent.
    sent: HashMap<u32, Instant>,
    next_nonce: u32,
    next_query: Option<Instant>,
    servers: HashMap<SocketAddr, LanServer>,
    stats: BrowserStats,
}

impl LanBrowser {
    pub fn new(options: BrowserOptions) -> io::Result<Self> {
        // A browser that only asks this machine (the tests) binds the
        // loopback: a wildcard bind on a desk nobody is at raises the
        // firewall's prompt, and Windows answers it with a Block rule.
        let local =
            !options.targets.is_empty() && options.targets.iter().all(|a| a.ip().is_loopback());
        let (any4, any6) = if local {
            (Ipv4Addr::LOCALHOST, Ipv6Addr::LOCALHOST)
        } else {
            (Ipv4Addr::UNSPECIFIED, Ipv6Addr::UNSPECIFIED)
        };
        let v4 = UdpSocket::bind((any4, 0))?;
        v4.set_broadcast(true)?;
        v4.set_nonblocking(true)?;
        let v6 = bind_shared(SocketAddr::new(any6.into(), 0))
            .and_then(|s| s.set_nonblocking(true).map(|_| s))
            .ok();
        // A nonce that differs between runs, so a reply to an earlier
        // browser on the same port is not taken for this one's.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() ^ (d.as_secs() as u32));
        Ok(Self {
            options,
            v4,
            v6,
            sent: HashMap::new(),
            next_nonce: seed ^ std::process::id().rotate_left(16),
            next_query: None,
            servers: HashMap::new(),
            stats: BrowserStats::default(),
        })
    }

    pub fn options(&self) -> &BrowserOptions {
        &self.options
    }

    pub fn stats(&self) -> BrowserStats {
        self.stats
    }

    /// Ask a server directly (a favourite whose broadcast may not reach).
    pub fn add_target(&mut self, addr: SocketAddr) {
        if !self.options.targets.contains(&addr) {
            self.options.targets.push(addr);
        }
    }

    /// Query now, whatever the refresh says.
    pub fn refresh_now(&mut self, now: Instant) {
        self.next_query = Some(now);
        self.tick(now);
    }

    /// Send a query when one is due, read replies, and drop servers not
    /// heard from. Call it every frame while the list is open.
    pub fn tick(&mut self, now: Instant) {
        if self.next_query.is_none_or(|t| now >= t) {
            self.query(now);
            self.next_query = Some(now + self.options.refresh);
        }
        self.receive(now);
        let expire = self.options.expire;
        self.servers
            .retain(|_, s| now.saturating_duration_since(s.last_seen) < expire);
        self.sent
            .retain(|_, &mut t| now.saturating_duration_since(t) < expire);
    }

    fn query(&mut self, now: Instant) {
        let nonce = self.next_nonce;
        self.next_nonce = self.next_nonce.wrapping_add(1);
        self.sent.insert(nonce, now);
        let q = encode_query(nonce);
        for target in &self.options.targets {
            let socket = if target.is_ipv4() {
                Some(&self.v4)
            } else {
                self.v6.as_ref()
            };
            match socket.map(|s| s.send_to(&q, target)) {
                Some(Ok(_)) => self.stats.queries_sent += 1,
                _ => self.stats.send_errors += 1,
            }
        }
    }

    fn receive(&mut self, now: Instant) {
        let mut buf = [0u8; 1500];
        for socket in std::iter::once(&self.v4).chain(self.v6.as_ref()) {
            loop {
                let (n, from) = match socket.recv_from(&mut buf) {
                    Ok(x) => x,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) if transient(&e) => continue,
                    Err(_) => break,
                };
                let Ok((nonce, info)) = decode_reply(&buf[..n]) else {
                    self.stats.ignored += 1;
                    continue;
                };
                let Some(&sent) = self.sent.get(&nonce) else {
                    self.stats.ignored += 1;
                    continue;
                };
                self.stats.replies += 1;
                // The answering address with the game's port, keeping an
                // IPv6 link-local address's scope.
                let mut game_addr = from;
                game_addr.set_port(info.game_port);
                // One server answers once per address it has (IPv4
                // broadcast, the IPv6 group, a direct query): list it once,
                // by its certificate and port, preferring IPv4.
                let same = self
                    .servers
                    .iter()
                    .find(|(_, s)| {
                        s.info.fingerprint == info.fingerprint && s.info.game_port == info.game_port
                    })
                    .map(|(&k, _)| k);
                let mut addresses = Vec::new();
                if let Some(k) = same {
                    let old = self.servers.get_mut(&k).expect("found above");
                    if !old.addresses.contains(&from) {
                        old.addresses.push(from);
                    }
                    if k != game_addr && k.is_ipv4() && game_addr.is_ipv6() {
                        old.last_seen = now;
                        old.info = info;
                        continue;
                    }
                    addresses = std::mem::take(&mut old.addresses);
                    self.servers.remove(&k);
                } else {
                    addresses.push(from);
                }
                self.servers.insert(
                    game_addr,
                    LanServer {
                        game_addr,
                        answered_from: from,
                        addresses,
                        info,
                        ping: now.saturating_duration_since(sent),
                        last_seen: now,
                    },
                );
            }
        }
    }

    /// The servers heard from, by name then address.
    pub fn servers(&self) -> Vec<LanServer> {
        let mut v: Vec<LanServer> = self.servers.values().cloned().collect();
        v.sort_by(|a, b| {
            a.info
                .name
                .cmp(&b.info.name)
                .then(a.game_addr.cmp(&b.game_addr))
        });
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, players: u8) -> ServerInfo {
        ServerInfo {
            name: name.into(),
            map: "Arena 01".into(),
            mode: 1,
            players,
            slots: 8,
            rules: "Classic".into(),
            protocol: crate::msg::PROTOCOL_VERSION,
            build: "test".into(),
            game_port: 47100,
            fingerprint: [7; 32],
            game_families: PLAYS_IPV4,
            game_ips: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
            custom_designs: false,
            no_clan: false,
            lobby: None,
        }
    }

    /// A co-op lobby's info: Hanson's company, its commander, a contract.
    fn lobby(players: u8, locked: bool, in_flight: bool) -> ServerInfo {
        ServerInfo {
            name: "Hanson's Roughriders".into(),
            map: "mas4cam1".into(),
            mode: 0,
            players,
            slots: 4,
            rules: "Enhanced".into(),
            protocol: crate::msg::PROTOCOL_VERSION,
            build: "test".into(),
            game_port: 47100,
            fingerprint: [9; 32],
            lobby: Some(LobbyInfo {
                commander: "Gideon".into(),
                locked,
                in_flight,
            }),
            ..ServerInfo::default()
        }
        .bound_at(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// **A co-op lobby's reply** (ADR 0299) crosses whole, its own part
    /// after the game's flags; **a reader from before it refuses it at
    /// its first check** (its magic is not the game's), so an older build
    /// lists nothing for it; a lobby's reply cut short is no reply; and
    /// at its longest it is no larger than a query.
    #[test]
    fn a_lobby_reply_round_trips_and_an_older_reader_refuses_it() {
        let open = lobby(2, false, false);
        let bytes = encode_reply(11, &open);
        println!("a lobby's reply: {} bytes {}", bytes.len(), hex(&bytes));
        assert_eq!(decode_reply(&bytes).unwrap(), (11, open.clone()));
        // The check an older reader makes first: the game's magic.
        assert_ne!(&bytes[..4], REPLY_MAGIC, "an older reader must refuse it");
        assert_eq!(&bytes[..4], LOBBY_MAGIC);
        for cut in 1..=3 {
            assert!(decode_reply(&bytes[..bytes.len() - cut]).is_err(), "{cut}");
        }
        for (locked, in_flight) in [(true, false), (false, true), (true, true)] {
            let said = lobby(4, locked, in_flight);
            let (_, back) = decode_reply(&encode_reply(1, &said)).unwrap();
            assert_eq!(back, said);
        }
        // Every field at its longest: the commander clipped, the reply no
        // larger than a query.
        let v6: IpAddr = "2001:db8::1:2:3:4".parse().unwrap();
        let long = ServerInfo {
            name: "Ж".repeat(40),
            map: "Ж".repeat(40),
            rules: "Ж".repeat(40),
            build: "Ж".repeat(40),
            game_families: PLAYS_IPV4 | PLAYS_IPV6,
            game_ips: vec![v6; MAX_GAME_IPS + 2],
            lobby: Some(LobbyInfo {
                commander: "Ж".repeat(40),
                locked: true,
                in_flight: true,
            }),
            ..lobby(0, false, false)
        };
        let r = encode_reply(1, &long);
        assert!(r.len() <= QUERY_BYTES, "{} bytes", r.len());
        let (_, back) = decode_reply(&r).unwrap();
        let said = back.lobby.unwrap();
        assert_eq!(said.commander, "Ж".repeat(MAX_COMMANDER / 2));
        assert!(said.locked && said.in_flight);
    }

    /// **A game's reply is byte for byte as it was** before lobbies
    /// answered (ADR 0299): an older reader reads a newer server as it did.
    #[test]
    fn a_games_reply_is_byte_for_byte_as_before() {
        let bytes = encode_reply(9, &info("A server", 3));
        println!("a game's reply: {} bytes {}", bytes.len(), hex(&bytes));
        assert_eq!(hex(&bytes), GAME_REPLY_BEFORE);
        assert!(decode_reply(&bytes).unwrap().1.lobby.is_none());
    }

    /// `encode_reply(9, &info("A server", 3))` as the build before ADR
    /// 0299 wrote it, 88 bytes at protocol 34 (whose number it carries: a
    /// protocol change changes it).
    const GAME_REPLY_BEFORE: &str = concat!(
        "4d5732520209000000084120736572766572084172656e6120303101030807436c61737369632200",
        "0474657374fcb7070707070707070707070707070707070707070707070707070707070707070701",
        "01047f0000010000",
    );

    /// **Who a lobby answers**: one on every address, anyone; one bound to
    /// one address, only an asker whose route back leaves from it (an
    /// asker on another of the host's networks could not join it there).
    #[test]
    fn a_lobby_bound_to_one_address_answers_only_through_it() {
        let ip = |s: &str| -> IpAddr { s.parse().unwrap() };
        let route = |to: SocketAddr| -> Option<IpAddr> {
            Some(match to.ip() {
                a if a == ip("10.0.0.9") => ip("10.0.0.2"),
                a if a.is_ipv4() => ip("192.168.7.32"),
                _ => ip("fe80::1"),
            })
        };
        let lan: SocketAddr = "192.168.7.141:50000".parse().unwrap();
        let other: SocketAddr = "10.0.0.9:50000".parse().unwrap();
        let mapped: SocketAddr = "[::ffff:192.168.7.141]:50000".parse().unwrap();
        assert!(lobby_answers(&[ip("0.0.0.0")], other, route));
        assert!(lobby_answers(&[], other, route));
        let one = [ip("192.168.7.32")];
        assert!(lobby_answers(&one, lan, route));
        assert!(lobby_answers(&one, mapped, route));
        assert!(!lobby_answers(&one, other, route));
        assert!(!lobby_answers(&one, lan, |_| None));
        // Through a responder on the loopback: a lobby bound (as its reply
        // says) to another loopback address than the one the route back
        // leaves from is not answered; a game said the same way still is.
        let elsewhere = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2));
        let lobby_r =
            LanResponder::start(quiet(), lobby(1, false, false).bound_at(elsewhere)).unwrap();
        let game_r = LanResponder::start(quiet(), info("Game", 1).bound_at(elsewhere)).unwrap();
        let mut b = browser_for(vec![
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), lobby_r.port()),
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), game_r.port()),
        ]);
        run(&mut b, 300);
        let found = b.servers();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].info.name, "Game");
        assert!(
            lobby_r.stats().refused_foreign >= 1,
            "{:?}",
            lobby_r.stats()
        );
        assert_eq!(lobby_r.stats().replies, 0);
    }

    /// **A lobby on the LAN list beside a game** (ADR 0299), both on the
    /// loopback: each found, the lobby told from the game, joined at the
    /// address its reply names; its changes followed; gone from the list
    /// once it closes, the game's row untouched.
    #[test]
    fn a_browser_lists_a_lobby_beside_a_game_and_drops_it_when_it_closes() {
        let game = info("A game", 2);
        let game_r = LanResponder::start(quiet(), game.clone()).unwrap();
        // One machine: the lobby on a port of its own beside the game's.
        let on_its_port = |info: ServerInfo| ServerInfo {
            game_port: 47110,
            ..info
        };
        let lobby_r = LanResponder::start(quiet(), on_its_port(lobby(1, false, false))).unwrap();
        let mut b = browser_for(vec![
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), game_r.port()),
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), lobby_r.port()),
        ]);
        run(&mut b, 300);
        let found = b.servers();
        assert_eq!(found.len(), 2, "{found:?}");
        let (lobbies, games): (Vec<_>, Vec<_>) = found.into_iter().partition(LanServer::is_lobby);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].info, game, "the game's row as before");
        let l = &lobbies[0];
        assert_eq!(l.info.name, "Hanson's Roughriders");
        assert_eq!(l.info.lobby.as_ref().unwrap().commander, "Gideon");
        assert_eq!((l.info.players, l.info.slots), (1, 4));
        assert_eq!(l.lobby_address(), "127.0.0.1:47110".parse().unwrap());
        // A player comes in and the mission launches: the next refresh
        // says so.
        lobby_r.set_info(on_its_port(lobby(2, false, true)));
        run(&mut b, 250);
        let l = b.servers().into_iter().find(LanServer::is_lobby).unwrap();
        assert_eq!(l.info.players, 2);
        assert!(l.info.lobby.unwrap().in_flight);
        // The lobby closes: it leaves the list; the game stays.
        drop(lobby_r);
        run(&mut b, 700);
        let left = b.servers();
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(!left[0].is_lobby());
    }

    /// Where a lobby is joined: the address its reply names, not the one
    /// that answered first; what answered when it names none.
    #[test]
    fn a_lobby_is_joined_at_the_address_its_reply_names() {
        let at = |a: &str| -> SocketAddr { a.parse().unwrap() };
        let mut heard = found(&["10.0.0.2:47199"], PLAYS_IPV4, &["192.168.7.32"]);
        heard.info.lobby = Some(LobbyInfo::default());
        assert!(heard.is_lobby());
        assert_eq!(heard.lobby_address(), at("192.168.7.32:47100"));
        heard.info.game_ips.clear();
        assert_eq!(heard.lobby_address(), at("10.0.0.2:47100"));
    }

    fn quiet() -> ResponderOptions {
        ResponderOptions {
            port: 0,
            ipv4: Ipv4Addr::LOCALHOST,
            ipv6: false,
            ipv6_addr: Ipv6Addr::LOCALHOST,
            answer_anyone: false,
        }
    }

    fn browser_for(targets: Vec<SocketAddr>) -> LanBrowser {
        LanBrowser::new(BrowserOptions {
            targets,
            refresh: Duration::from_millis(100),
            expire: Duration::from_millis(500),
        })
        .unwrap()
    }

    /// Tick `b` for `ms` of real time.
    fn run(b: &mut LanBrowser, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            b.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn query_and_reply_round_trip_and_no_reply_outgrows_a_query() {
        assert_eq!(decode_query(&encode_query(0xdead_beef)), Some(0xdead_beef));
        assert_eq!(decode_query(&encode_query(1)[..QUERY_BYTES - 1]), None);
        let mut q = encode_query(1);
        q[0] = b'X';
        assert_eq!(decode_query(&q), None);
        let i = info("A server", 3);
        assert_eq!(decode_reply(&encode_reply(9, &i)).unwrap(), (9, i));
        // Every text field at its longest, in multi-byte characters, and
        // more game addresses than a reply names, all IPv6.
        let v6: IpAddr = "2001:db8::1:2:3:4".parse().unwrap();
        let long = ServerInfo {
            name: "Ж".repeat(40),
            map: "Ж".repeat(40),
            rules: "Ж".repeat(40),
            build: "Ж".repeat(40),
            game_families: PLAYS_IPV4 | PLAYS_IPV6,
            game_ips: vec![v6; MAX_GAME_IPS + 2],
            ..info("", 0)
        };
        let r = encode_reply(1, &long);
        assert!(r.len() <= QUERY_BYTES, "{} bytes", r.len());
        let (_, back) = decode_reply(&r).unwrap();
        assert_eq!(back.name.len(), MAX_NAME);
        assert_eq!(back.game_ips, vec![v6; MAX_GAME_IPS]);
        assert_eq!(back.game_families, PLAYS_IPV4 | PLAYS_IPV6);
        assert!(back.lobby.is_none(), "a game's reply is no lobby's");
        // The design flag's and the Clan flag's bytes are optional; the
        // address before them is not.
        assert!(decode_reply(&r[..r.len() - 3]).is_err());
        assert!(decode_reply(&encode_query(1)).is_err());
    }

    /// **A game says whether it seats a joiner's own design** (protocol
    /// 30): the flag crosses in a byte after the addresses, and a reply
    /// from before it, which ends at the addresses, reads as stock only.
    #[test]
    fn a_reply_says_whether_the_game_seats_custom_designs() {
        let custom = ServerInfo {
            custom_designs: true,
            ..info("Kurita Front", 6)
        };
        let bytes = encode_reply(4, &custom);
        assert_eq!(decode_reply(&bytes).unwrap(), (4, custom.clone()));
        // A reply from before the flag ends at the addresses (the Clan
        // switch's byte after it is newer still).
        let (_, older) = decode_reply(&bytes[..bytes.len() - 2]).unwrap();
        assert!(
            !older.custom_designs,
            "a reply without the byte: stock only"
        );
        assert_eq!(older.name, "Kurita Front");
        let stock = info("Grey Wolves Den", 3);
        assert!(
            !decode_reply(&encode_reply(5, &stock))
                .unwrap()
                .1
                .custom_designs
        );
    }

    /// **A game says whether it bars Clan Mechs and technology** (ADR
    /// 0296): the flag crosses in a byte after the custom designs' one, and
    /// a reply from before it (ending at that byte, or at the addresses)
    /// reads as allowed, as every server before allowed them; the custom
    /// designs' flag reads as it did.
    #[test]
    fn a_reply_says_whether_the_game_bars_clan_technology() {
        let barred = ServerInfo {
            custom_designs: true,
            no_clan: true,
            ..info("Kurita Front", 6)
        };
        let bytes = encode_reply(4, &barred);
        assert_eq!(decode_reply(&bytes).unwrap(), (4, barred.clone()));
        let (_, older) = decode_reply(&bytes[..bytes.len() - 1]).unwrap();
        assert!(!older.no_clan, "a reply without the byte: allowed");
        assert!(
            older.custom_designs,
            "and its custom designs' byte as before"
        );
        let (_, oldest) = decode_reply(&bytes[..bytes.len() - 2]).unwrap();
        assert!(!oldest.no_clan && !oldest.custom_designs);
        let allowed = info("Grey Wolves Den", 3);
        assert!(!decode_reply(&encode_reply(5, &allowed)).unwrap().1.no_clan);
    }

    /// **Where a game bound to every address plays, per reply**: the
    /// route back to an IPv4 asker, then the default route; for the IPv6
    /// group's asker (a link-local address, the owner's case) the default
    /// route alone; with no default route, IPv4 broadcast's; a game bound
    /// to one address, that address; never a link-local IPv6 address.
    #[test]
    fn a_reply_names_the_addresses_the_game_plays_at() {
        let ip = |s: &str| -> IpAddr { s.parse().unwrap() };
        let lan = |to: SocketAddr| -> Option<IpAddr> {
            Some(match to {
                a if a == WORLD_V4 => ip("192.168.7.32"),
                a if a == WORLD_V6 => ip("2001:db8:50::32"),
                a if a.ip() == IpAddr::V4(Ipv4Addr::BROADCAST) => ip("172.28.224.1"),
                a if a.ip() == ip("172.28.230.5") => ip("172.28.224.1"),
                a if a.is_ipv4() => ip("192.168.7.32"),
                _ => ip("fe80::1"),
            })
        };
        let any4 = [ip("0.0.0.0")];
        let link_local: SocketAddr = "[fe80::a012:1f62:5fa5:d641%20]:50000".parse().unwrap();
        assert_eq!(reachable_ips(&any4, link_local, lan), [ip("192.168.7.32")]);
        let from_v4: SocketAddr = "192.168.7.141:50000".parse().unwrap();
        assert_eq!(reachable_ips(&any4, from_v4, lan), [ip("192.168.7.32")]);
        // An asker on another network: its route first, then the world's.
        let hyper_v: SocketAddr = "172.28.230.5:50000".parse().unwrap();
        assert_eq!(
            reachable_ips(&any4, hyper_v, lan),
            [ip("172.28.224.1"), ip("192.168.7.32")]
        );
        // No default route: broadcast's.
        let isolated =
            |to: SocketAddr| (to.ip() == IpAddr::V4(Ipv4Addr::BROADCAST)).then(|| ip("10.0.0.7"));
        assert_eq!(reachable_ips(&any4, link_local, isolated), [ip("10.0.0.7")]);
        assert!(reachable_ips(&any4, link_local, |_| None).is_empty());
        // Bound to one address: that, asked any way.
        assert_eq!(
            reachable_ips(&[ip("192.168.7.32")], link_local, |_| None),
            [ip("192.168.7.32")]
        );
        // Bound to every IPv6 address: the world's route, never a
        // link-local one.
        assert_eq!(
            reachable_ips(&[ip("::")], link_local, lan),
            [ip("2001:db8:50::32")]
        );
        assert!(reachable_ips(&[ip("fe80::5")], from_v4, lan).is_empty());
        // The route this machine takes to its own loopback.
        assert_eq!(
            route_source("127.0.0.1:9".parse().unwrap()),
            Some(ip("127.0.0.1"))
        );
    }

    /// A game found by replies from `addresses`, playing on 47100.
    fn found(addresses: &[&str], families: u8, ips: &[&str]) -> LanServer {
        let addresses: Vec<SocketAddr> = addresses.iter().map(|a| a.parse().unwrap()).collect();
        let mut game_addr = addresses[0];
        game_addr.set_port(47100);
        LanServer {
            game_addr,
            answered_from: addresses[0],
            addresses,
            info: ServerInfo {
                game_families: families,
                game_ips: ips.iter().map(|a| a.parse().unwrap()).collect(),
                ..info("R2", 0)
            },
            ping: Duration::ZERO,
            last_seen: Instant::now(),
        }
    }

    /// **The owner's LAN list** (round three's flight): a server bound to
    /// `0.0.0.0` heard only by the IPv6 group's reply is joined at the IPv4
    /// address its reply names, not at the link-local one that answered.
    #[test]
    fn a_game_is_joined_at_an_address_it_plays_at() {
        let at = |a: &str| -> SocketAddr { a.parse().unwrap() };
        let owner = found(&["[fe80::1%20]:47199"], PLAYS_IPV4, &["192.168.7.32"]);
        assert_eq!(owner.join_addresses(), [at("192.168.7.32:47100")]);
        // An IPv4 reply heard too: the address it came from first.
        let both = found(
            &["[fe80::1%20]:47199", "10.0.0.2:47199"],
            PLAYS_IPV4,
            &["192.168.7.32"],
        );
        assert_eq!(
            both.join_addresses(),
            [at("10.0.0.2:47100"), at("192.168.7.32:47100")]
        );
        // A game that plays on IPv6: the link-local reply, its zone kept,
        // after the IPv4 ones.
        let dual = found(
            &["[fe80::1%20]:47199", "192.168.7.32:47199"],
            PLAYS_IPV4 | PLAYS_IPV6,
            &["192.168.7.32"],
        );
        assert_eq!(
            dual.join_addresses(),
            [at("192.168.7.32:47100"), at("[fe80::1%20]:47100")]
        );
        // A reply that names nothing (families unsaid): what answered.
        let bare = found(&["[fe80::1%20]:47199"], 0, &[]);
        assert_eq!(bare.join_addresses(), [at("[fe80::1%20]:47100")]);
        // Nothing it plays at was heard or named: the address that answered.
        let none = found(&["[fe80::1%20]:47199"], PLAYS_IPV4, &[]);
        assert_eq!(none.join_addresses(), [none.game_addr]);
    }

    /// The same through a responder and a browser on the loopback: a game
    /// bound to IPv4 alone, its IPv6 reply heard first and alone, is
    /// joined at the IPv4 address the reply names.
    #[test]
    fn an_ipv6_reply_for_an_ipv4_game_names_its_ipv4_address() {
        let i = info("Four", 0).bound_at(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let r = LanResponder::start(
            ResponderOptions {
                ipv6: true,
                ..quiet()
            },
            i,
        )
        .unwrap();
        if let Some(e) = r.ipv6_error() {
            panic!("IPv6 not answered on this machine: {e}");
        }
        let mut b = browser_for(vec![SocketAddr::new(Ipv6Addr::LOCALHOST.into(), r.port())]);
        run(&mut b, 300);
        let found = b.servers();
        assert_eq!(found.len(), 1, "{:?}", b.stats());
        let s = &found[0];
        assert!(s.answered_from.is_ipv6(), "{s:?}");
        assert_eq!(s.info.game_families, PLAYS_IPV4);
        assert_eq!(s.info.game_ips, [IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        assert_eq!(
            s.join_addresses(),
            ["127.0.0.1:47100".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn only_a_servers_own_networks_are_answered() {
        for ip in [
            "192.168.7.224",
            "10.1.2.3",
            "172.20.0.1",
            "169.254.9.9",
            "127.0.0.1",
            "::1",
            "fe80::1",
            "fd12:3456::1",
            "::ffff:192.168.1.5",
        ] {
            assert!(is_lan(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "100.64.0.1", "2001:db8::1", "::ffff:1.1.1.1"] {
            assert!(!is_lan(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn a_browser_finds_a_server_on_loopback_and_follows_its_changes() {
        let r = LanResponder::start(quiet(), info("Loop", 1)).unwrap();
        let mut b = browser_for(vec![SocketAddr::new(Ipv4Addr::LOCALHOST.into(), r.port())]);
        run(&mut b, 300);
        let found = b.servers();
        assert_eq!(found.len(), 1, "{:?}", b.stats());
        let s = &found[0];
        assert_eq!(s.info, info("Loop", 1));
        assert_eq!(s.game_addr, "127.0.0.1:47100".parse().unwrap());
        assert!(s.ping < Duration::from_millis(100));
        // A player joins: the next refresh says so.
        r.set_info(info("Loop", 2));
        run(&mut b, 250);
        assert_eq!(b.servers()[0].info.players, 2);
        // The server goes: it leaves the list once expired.
        drop(r);
        run(&mut b, 700);
        assert!(b.servers().is_empty());
        let st = b.stats();
        assert!(st.queries_sent >= 8 && st.replies >= 4, "{st:?}");
    }

    #[test]
    fn nothing_is_sent_while_nobody_is_looking() {
        let r = LanResponder::start(quiet(), info("Idle", 0)).unwrap();
        let b = browser_for(vec![SocketAddr::new(Ipv4Addr::LOCALHOST.into(), r.port())]);
        // A browser made but never ticked, and a responder never asked.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(b.stats().queries_sent, 0);
        assert_eq!(r.stats(), ResponderStats::default());
    }

    #[test]
    fn a_flood_of_queries_from_one_address_is_rate_limited() {
        let r = LanResponder::start(quiet(), info("Busy", 0)).unwrap();
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), r.port());
        for n in 0..40 {
            s.send_to(&encode_query(n), to).unwrap();
        }
        s.send_to(b"not a query", to).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let st = r.stats();
        assert_eq!(st.queries, 40, "{st:?}");
        assert_eq!(st.replies, u64::from(REPLIES_PER_SECOND), "{st:?}");
        assert_eq!(st.refused_rate, 40 - u64::from(REPLIES_PER_SECOND));
        assert_eq!(st.ignored, 1);
    }

    #[test]
    fn a_server_answering_on_several_addresses_is_listed_once() {
        let r = LanResponder::start(
            ResponderOptions {
                ipv4: Ipv4Addr::LOCALHOST,
                ipv6: true,
                ..quiet()
            },
            info("Twice", 0),
        )
        .unwrap();
        assert!(r.ipv6_error().is_none());
        let mut b = browser_for(vec![
            SocketAddr::new(Ipv6Addr::LOCALHOST.into(), r.port()),
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), r.port()),
        ]);
        run(&mut b, 300);
        let found = b.servers();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].game_addr.is_ipv4(), "IPv4 preferred");
        assert_eq!(found[0].addresses.len(), 2, "{found:?}");
        assert!(b.stats().replies >= 4);
    }

    #[test]
    fn two_servers_share_the_port_and_ipv6_is_answered() {
        let a = LanResponder::start(
            ResponderOptions {
                ipv4: Ipv4Addr::LOCALHOST,
                ipv6: true,
                ..quiet()
            },
            info("A", 0),
        )
        .unwrap();
        // A second server on the same machine binds the same port.
        let b = LanResponder::start(
            ResponderOptions {
                port: a.port(),
                ipv4: Ipv4Addr::LOCALHOST,
                ipv6: false,
                ..quiet()
            },
            info("B", 0),
        );
        assert!(b.is_ok(), "{:?}", b.err());
        if let Some(e) = a.ipv6_error() {
            panic!("IPv6 not answered on this machine: {e}");
        }
        let mut br = browser_for(vec![SocketAddr::new(Ipv6Addr::LOCALHOST.into(), a.port())]);
        run(&mut br, 300);
        let found = br.servers();
        assert!(!found.is_empty(), "{:?}", br.stats());
        assert!(found.iter().all(|s| s.game_addr.is_ipv6()));
    }
}
