//! **STUN** (RFC 8489, which RFC 5389 became): a binding request and its
//! XOR-MAPPED-ADDRESS, hand-rolled, from the game port (ADR 0160).
//!
//! A host learns the address and port the internet sees its game port at,
//! and a joining client the same for its own socket, before the master's
//! rendezvous introduces them (`tools/master-server/PROTOCOL.md`, *the
//! hole-punching rendezvous*). Two queries to two STUN addresses from one
//! port that come back with different public ports mean a mapping that
//! depends on the destination (a "symmetric" NAT), which hole punching
//! cannot pass ([`Mapping`]).
//!
//! - [`binding_request`], [`parse_binding_response`]: the messages;
//!   [`is_response`]: how the game port's socket tells a STUN answer from
//!   QUIC (RFC 7983's first byte, the magic cookie, the length;
//!   `transport::SidePort` takes them before quinn sees them);
//! - [`query`]: one query with retransmissions over any [`Datagrams`] (a
//!   plain `UdpSocket`, or the server's game port through its
//!   `SidePort`);
//! - [`StandIn`]: a loopback STUN server for tests (no test contacts a
//!   public host).

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The magic cookie every RFC 5389 message carries in bytes 4 to 8.
pub const MAGIC_COOKIE: u32 = 0x2112_A442;
/// **The default STUN servers**: Cloudflare's (the plan's, 2026-10-26)
/// and Google's (ADR 0162, the owner's word 2026-11-06). Cloudflare's name
/// resolves to one IPv4 address, so the symmetric-NAT check (two queries
/// toward two addresses) needs a second server; [`resolve`] puts one
/// address of each first.
pub const DEFAULT_SERVER: &str = "stun.cloudflare.com:3478,stun.l.google.com:19302";

const HEADER: usize = 20;
const BINDING_REQUEST: u16 = 0x0001;
const BINDING_SUCCESS: u16 = 0x0101;
const BINDING_ERROR: u16 = 0x0111;
const MAPPED_ADDRESS: u16 = 0x0001;
const ERROR_CODE: u16 = 0x0009;
const XOR_MAPPED_ADDRESS: u16 = 0x0020;
/// The largest STUN message this side reads.
pub const MAX_MESSAGE: usize = 548;

/// A request's twelve random bytes, which its answer repeats.
pub type TransactionId = [u8; 12];

/// **A fresh transaction id** (the system's random source).
#[must_use]
pub fn transaction_id() -> TransactionId {
    use ring::rand::SecureRandom as _;
    let mut id = [0u8; 12];
    if ring::rand::SystemRandom::new().fill(&mut id).is_err() {
        // A clock's nanoseconds: unique enough for a query's own answers.
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        id.copy_from_slice(&t.to_le_bytes()[..12]);
    }
    id
}

/// **A binding request**: the header alone (no attributes).
#[must_use]
pub fn binding_request(id: &TransactionId) -> [u8; HEADER] {
    let mut m = [0u8; HEADER];
    m[0..2].copy_from_slice(&BINDING_REQUEST.to_be_bytes());
    // Length 0.
    m[4..8].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
    m[8..20].copy_from_slice(id);
    m
}

/// **Whether `bytes` is a STUN message's header**: the first two bits zero
/// (RFC 7983: QUIC's first byte always has its fixed bit, 0x40, set; the
/// transport turns off greasing it), the magic cookie, and a length that
/// is the rest of the datagram in whole words.
#[must_use]
pub fn is_stun(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER
        && bytes[0] & 0xC0 == 0
        && u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) == MAGIC_COOKIE
        && {
            let len = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
            len % 4 == 0 && HEADER + len == bytes.len()
        }
}

/// **Whether `bytes` is a STUN binding answer** (success or error): what
/// the game port's socket takes aside for a query. A request (someone
/// probing the game port) is left to quinn, which drops it.
#[must_use]
pub fn is_response(bytes: &[u8]) -> bool {
    is_stun(bytes)
        && matches!(
            u16::from_be_bytes([bytes[0], bytes[1]]),
            BINDING_SUCCESS | BINDING_ERROR
        )
}

/// **What a query came to instead of an address.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StunError {
    /// No answer after every retransmission.
    NoAnswer { tries: u32, waited: Duration },
    /// The server's error response: its code and reason.
    Refused { code: u16, reason: String },
    /// An answer that is not a binding answer this side reads.
    BadAnswer(String),
    /// The socket failed, or the server's name did not resolve.
    Io(String),
}

impl std::fmt::Display for StunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAnswer { tries, waited } => write!(
                f,
                "no STUN answer ({tries} tries over {:.1} s)",
                waited.as_secs_f64()
            ),
            Self::Refused { code, reason } => write!(f, "STUN refused: {code} {reason}"),
            Self::BadAnswer(e) => write!(f, "a STUN answer that did not read: {e}"),
            Self::Io(e) => write!(f, "STUN: {e}"),
        }
    }
}

impl std::error::Error for StunError {}

/// **The address a binding answer carries** for the request `id`:
/// XOR-MAPPED-ADDRESS, else (an RFC 3489 server) MAPPED-ADDRESS. `None`
/// when the message is not an answer to `id` (another query's, a stray).
pub fn parse_binding_response(
    bytes: &[u8],
    id: &TransactionId,
) -> Option<Result<SocketAddr, StunError>> {
    if !is_response(bytes) || bytes[8..20] != id[..] {
        return None;
    }
    let kind = u16::from_be_bytes([bytes[0], bytes[1]]);
    let mut mapped = None;
    let mut xor_mapped = None;
    let mut error = None;
    let mut at = HEADER;
    while at + 4 <= bytes.len() {
        let attr = u16::from_be_bytes([bytes[at], bytes[at + 1]]);
        let len = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        let start = at + 4;
        let Some(value) = bytes.get(start..start + len) else {
            return Some(Err(StunError::BadAnswer(format!(
                "attribute {attr:#06x} runs past the message"
            ))));
        };
        match attr {
            XOR_MAPPED_ADDRESS => xor_mapped = Some(read_address(value, Some(id))),
            MAPPED_ADDRESS => mapped = Some(read_address(value, None)),
            ERROR_CODE if value.len() >= 4 => {
                let code = u16::from(value[2] & 0x07) * 100 + u16::from(value[3]);
                let reason = String::from_utf8_lossy(&value[4..]).into_owned();
                error = Some((code, reason));
            }
            _ => {}
        }
        // Attributes are padded to whole words.
        at = start + len.div_ceil(4) * 4;
    }
    if kind == BINDING_ERROR {
        let (code, reason) = error.unwrap_or((0, "no ERROR-CODE".into()));
        return Some(Err(StunError::Refused { code, reason }));
    }
    Some(match xor_mapped.or(mapped) {
        Some(Some(addr)) => Ok(addr),
        Some(None) => Err(StunError::BadAnswer("an address that did not read".into())),
        None => Err(StunError::BadAnswer("no MAPPED-ADDRESS".into())),
    })
}

/// An address attribute's value; XORed with the cookie (and for IPv6 the
/// transaction id) when `id` is given.
fn read_address(value: &[u8], id: Option<&TransactionId>) -> Option<SocketAddr> {
    if value.len() < 8 {
        return None;
    }
    let cookie = MAGIC_COOKIE.to_be_bytes();
    let mut port = u16::from_be_bytes([value[2], value[3]]);
    if id.is_some() {
        port ^= (MAGIC_COOKIE >> 16) as u16;
    }
    match value[1] {
        0x01 => {
            let mut ip = [value[4], value[5], value[6], value[7]];
            if id.is_some() {
                for (b, c) in ip.iter_mut().zip(cookie) {
                    *b ^= c;
                }
            }
            Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port))
        }
        0x02 if value.len() >= 20 => {
            let mut ip = [0u8; 16];
            ip.copy_from_slice(&value[4..20]);
            if let Some(id) = id {
                let mut key = [0u8; 16];
                key[..4].copy_from_slice(&cookie);
                key[4..].copy_from_slice(id);
                for (b, k) in ip.iter_mut().zip(key) {
                    *b ^= k;
                }
            }
            Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip)), port))
        }
        _ => None,
    }
}

/// **A binding success answer** to `id` carrying `mapped` as an
/// XOR-MAPPED-ADDRESS (the stand-in's; a test's own).
#[must_use]
pub fn binding_response(id: &TransactionId, mapped: SocketAddr) -> Vec<u8> {
    let cookie = MAGIC_COOKIE.to_be_bytes();
    let mut value = vec![0u8, 0];
    let port = mapped.port() ^ (MAGIC_COOKIE >> 16) as u16;
    match mapped.ip() {
        IpAddr::V4(ip) => {
            value[1] = 0x01;
            value.extend_from_slice(&port.to_be_bytes());
            value.extend(ip.octets().iter().zip(cookie).map(|(b, c)| b ^ c));
        }
        IpAddr::V6(ip) => {
            value[1] = 0x02;
            value.extend_from_slice(&port.to_be_bytes());
            let mut key = [0u8; 16];
            key[..4].copy_from_slice(&cookie);
            key[4..].copy_from_slice(id);
            value.extend(ip.octets().iter().zip(key).map(|(b, k)| b ^ k));
        }
    }
    let mut m = Vec::with_capacity(HEADER + 4 + value.len());
    m.extend_from_slice(&BINDING_SUCCESS.to_be_bytes());
    m.extend_from_slice(&((4 + value.len()) as u16).to_be_bytes());
    m.extend_from_slice(&cookie);
    m.extend_from_slice(id);
    m.extend_from_slice(&XOR_MAPPED_ADDRESS.to_be_bytes());
    m.extend_from_slice(&(value.len() as u16).to_be_bytes());
    m.extend_from_slice(&value);
    m
}

// ------------------------------------------------------------ the query

/// **Something datagrams go out of and come back to**: a plain socket, or
/// the server's game port beside quinn (`transport::SidePort`).
pub trait Datagrams {
    fn send_to(&self, bytes: &[u8], to: SocketAddr) -> io::Result<()>;
    /// The next datagram within `wait`, or none.
    fn recv_from(&self, buf: &mut [u8], wait: Duration) -> io::Result<Option<(usize, SocketAddr)>>;
}

impl Datagrams for UdpSocket {
    fn send_to(&self, bytes: &[u8], to: SocketAddr) -> io::Result<()> {
        UdpSocket::send_to(self, bytes, to).map(|_| ())
    }

    fn recv_from(&self, buf: &mut [u8], wait: Duration) -> io::Result<Option<(usize, SocketAddr)>> {
        self.set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        match UdpSocket::recv_from(self, buf) {
            Ok(got) => Ok(Some(got)),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            // Windows reports an earlier send's ICMP port-unreachable here.
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// **A query's retransmissions**: the waits after each send (RFC 8489's
/// doubling from its initial RTO, cut short: a game's join should not wait
/// the RFC's 39.5 s).
#[derive(Debug, Clone)]
pub struct QueryOptions {
    pub waits: Vec<Duration>,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            waits: [250, 500, 1000, 1500]
                .into_iter()
                .map(Duration::from_millis)
                .collect(),
        }
    }
}

/// **One binding query** to `server` from `socket`: the address and port
/// the server saw the request come from.
pub fn query(
    socket: &dyn Datagrams,
    server: SocketAddr,
    options: &QueryOptions,
) -> Result<SocketAddr, StunError> {
    let id = transaction_id();
    let request = binding_request(&id);
    let started = Instant::now();
    let mut buf = [0u8; 2048];
    for wait in &options.waits {
        socket
            .send_to(&request, server)
            .map_err(|e| StunError::Io(format!("sending to {server}: {e}")))?;
        let until = Instant::now() + *wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let Some((n, _from)) = socket
                .recv_from(&mut buf, left)
                .map_err(|e| StunError::Io(e.to_string()))?
            else {
                continue;
            };
            // Another query's answer, a stray, a game packet: not ours.
            if let Some(answer) = parse_binding_response(&buf[..n], &id) {
                return answer;
            }
        }
    }
    Err(StunError::NoAnswer {
        tries: options.waits.len() as u32,
        waited: started.elapsed(),
    })
}

/// **The STUN addresses `spec` names** (`host:port`, comma-separated),
/// those of the family `v4` asks for, each once: the first address of
/// each server in the order named, then each server's second, and so on
/// (so the first two are one address from each of two servers, ADR 0162;
/// a single server gives its own first two).
pub fn resolve(spec: &str, v4: bool) -> Result<Vec<SocketAddr>, StunError> {
    let mut each: Vec<Vec<SocketAddr>> = Vec::new();
    let mut last = None;
    for one in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        match one.to_socket_addrs() {
            Ok(addrs) => each.push(addrs.filter(|a| a.is_ipv4() == v4).collect()),
            Err(e) => last = Some(StunError::Io(format!("{one}: {e}"))),
        }
    }
    finish_resolve(spec, v4, spread(&each), last)
}

/// One address of each list in turn, each address once.
fn spread(each: &[Vec<SocketAddr>]) -> Vec<SocketAddr> {
    let mut out = Vec::new();
    let longest = each.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..longest {
        for a in each.iter().filter_map(|l| l.get(i)) {
            if !out.contains(a) {
                out.push(*a);
            }
        }
    }
    out
}

fn finish_resolve(
    spec: &str,
    v4: bool,
    out: Vec<SocketAddr>,
    last: Option<StunError>,
) -> Result<Vec<SocketAddr>, StunError> {
    match (out.is_empty(), last) {
        (true, Some(e)) => Err(e),
        (true, None) => Err(StunError::Io(format!(
            "{spec}: no {} address",
            if v4 { "IPv4" } else { "IPv6" }
        ))),
        _ => Ok(out),
    }
}

// ------------------------------------------------------------ punches

/// **A hole punch's datagram**: eight bytes that open a NAT's way toward
/// the address they go to and mean nothing on arrival. Its first byte is
/// zero, so it is neither a STUN answer (no cookie) nor QUIC (no fixed
/// bit): quinn drops it.
pub const PUNCH: [u8; 8] = *b"\0mpunch\0";

/// **Punch toward `to`** from `socket`: `count` datagrams `gap` apart
/// (PROTOCOL.md: "for a few seconds"). Blocking; a server runs it on a
/// thread of its own.
pub fn punch(socket: &dyn Datagrams, to: SocketAddr, count: u32, gap: Duration) {
    for i in 0..count {
        if socket.send_to(&PUNCH, to).is_err() {
            return;
        }
        if i + 1 < count {
            std::thread::sleep(gap);
        }
    }
}

// ------------------------------------------------------------ mappings

/// **How a NAT maps the game port** (RFC 4787), as two queries to two STUN
/// addresses from the one port tell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping {
    /// The same public address and port toward both: hole punching works
    /// through it.
    Independent,
    /// Another public port (or address) toward each: a "symmetric" NAT,
    /// which hole punching cannot pass.
    Dependent,
    /// Only one query answered, or only one STUN address to ask.
    Untested,
}

/// [`Mapping`] of two queries' answers.
#[must_use]
pub fn mapping_of(first: Option<SocketAddr>, second: Option<SocketAddr>) -> Mapping {
    match (first, second) {
        (Some(a), Some(b)) if a == b => Mapping::Independent,
        (Some(_), Some(_)) => Mapping::Dependent,
        _ => Mapping::Untested,
    }
}

// ------------------------------------------------------------ the stand-in

/// **A loopback STUN server for tests**: it answers every binding request
/// with the address it came from.
pub struct StandIn {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    answered: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl StandIn {
    /// Serve at `bind` (a test's `127.0.0.1:0`).
    pub fn start(bind: SocketAddr) -> io::Result<Self> {
        let socket = UdpSocket::bind(bind)?;
        socket.set_read_timeout(Some(Duration::from_millis(50)))?;
        let addr = socket.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let answered = Arc::new(AtomicU64::new(0));
        let thread = {
            let (stop, answered) = (stop.clone(), answered.clone());
            std::thread::Builder::new()
                .name("stun stand-in".into())
                .spawn(move || {
                    let mut buf = [0u8; 2048];
                    while !stop.load(Ordering::Relaxed) {
                        let Ok((n, from)) = socket.recv_from(&mut buf) else {
                            continue;
                        };
                        let m = &buf[..n];
                        if is_stun(m) && u16::from_be_bytes([m[0], m[1]]) == BINDING_REQUEST {
                            let mut id = [0u8; 12];
                            id.copy_from_slice(&m[8..20]);
                            // Counted before it is sent, so a caller that
                            // has its answer always sees it counted.
                            answered.fetch_add(1, Ordering::Relaxed);
                            let _ = socket.send_to(&binding_response(&id, from), from);
                        }
                    }
                })?
        };
        Ok(Self {
            addr,
            stop,
            answered,
            thread: Some(thread),
        })
    }

    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The requests answered so far.
    #[must_use]
    pub fn answered(&self) -> u64 {
        self.answered.load(Ordering::Relaxed)
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_and_its_answer_round_trip() {
        let id = transaction_id();
        let request = binding_request(&id);
        assert!(is_stun(&request));
        assert!(!is_response(&request), "a request is not taken aside");
        for mapped in [
            "203.0.113.7:61234".parse::<SocketAddr>().unwrap(),
            "[2001:db8::1]:47100".parse().unwrap(),
        ] {
            let answer = binding_response(&id, mapped);
            assert!(is_response(&answer));
            assert_eq!(parse_binding_response(&answer, &id), Some(Ok(mapped)));
            // Another query's answer is not this one's.
            assert_eq!(parse_binding_response(&answer, &[9; 12]), None);
        }
    }

    #[test]
    fn rfc_5769_sample_ipv4_response() {
        // RFC 5769 2.2: XOR-MAPPED-ADDRESS 192.0.2.1:32853 (the SOFTWARE,
        // MESSAGE-INTEGRITY and FINGERPRINT attributes are read past).
        let hex = "0101003c2112a442b7e7a701bc34d686fa87dfae\
                   8022000b7465737420766563746f7220\
                   002000080001a147e112a643\
                   000800142b91f599fd9e90c38c7489f92af9ba53f06be7d7\
                   80280004c07d4c96";
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let mut id = [0u8; 12];
        id.copy_from_slice(&bytes[8..20]);
        assert_eq!(
            parse_binding_response(&bytes, &id),
            Some(Ok("192.0.2.1:32853".parse().unwrap()))
        );
    }

    #[test]
    fn quic_packets_are_not_stun() {
        // A QUIC long header (Initial) and a short header: the fixed bit.
        let mut initial = vec![0xC3u8; 1200];
        initial[4..8].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
        assert!(!is_stun(&initial));
        let mut short = vec![0x41u8; 40];
        short[4..8].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
        assert!(!is_stun(&short));
        // A punch (the server's and the client's) is neither.
        assert!(!is_stun(&PUNCH));
        assert_eq!(PUNCH[0] & 0x40, 0, "no fixed bit");
    }

    #[test]
    fn an_error_answer_says_its_code() {
        let id = transaction_id();
        let mut m = binding_request(&id).to_vec();
        m[0..2].copy_from_slice(&BINDING_ERROR.to_be_bytes());
        let reason = b"Bad Request";
        let mut value = vec![0, 0, 4, 0];
        value.extend_from_slice(reason);
        while value.len() % 4 != 0 {
            value.push(0);
        }
        m.extend_from_slice(&ERROR_CODE.to_be_bytes());
        m.extend_from_slice(&(4 + reason.len() as u16).to_be_bytes());
        m.extend_from_slice(&value);
        let len = (m.len() - HEADER) as u16;
        m[2..4].copy_from_slice(&len.to_be_bytes());
        assert_eq!(
            parse_binding_response(&m, &id),
            Some(Err(StunError::Refused {
                code: 400,
                reason: "Bad Request".into()
            }))
        );
    }

    #[test]
    fn a_query_to_the_stand_in_sees_the_socket() {
        let stun = StandIn::start("127.0.0.1:0".parse().unwrap()).unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let got = query(&socket, stun.addr(), &QueryOptions::default()).unwrap();
        assert_eq!(got, socket.local_addr().unwrap());
        assert_eq!(stun.answered(), 1);
    }

    #[test]
    fn a_silent_server_is_no_answer_after_the_retries() {
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let options = QueryOptions {
            waits: vec![Duration::from_millis(30); 3],
        };
        match query(&socket, silent.local_addr().unwrap(), &options) {
            Err(StunError::NoAnswer { tries: 3, .. }) => {}
            other => panic!("{other:?}"),
        }
        let mut buf = [0u8; 64];
        let (n, _) = silent.recv_from(&mut buf).unwrap();
        assert_eq!(n, HEADER, "the request was sent");
    }

    #[test]
    fn mappings() {
        let a = "203.0.113.7:61234".parse().ok();
        let b = "203.0.113.7:61240".parse().ok();
        assert_eq!(mapping_of(a, a), Mapping::Independent);
        assert_eq!(mapping_of(a, b), Mapping::Dependent);
        assert_eq!(mapping_of(a, None), Mapping::Untested);
    }
    /// One address of each server first (ADR 0162): Cloudflare's single
    /// IPv4 address and Google's first are the symmetric check's pair.
    #[test]
    fn one_address_of_each_server_first() {
        let a = |s: &str| s.parse::<SocketAddr>().unwrap();
        let each = vec![
            vec![a("127.0.0.2:1"), a("127.0.0.3:1")],
            vec![a("127.0.0.4:2")],
            vec![a("127.0.0.2:1"), a("127.0.0.5:3"), a("127.0.0.6:3")],
        ];
        assert_eq!(
            spread(&each),
            [
                a("127.0.0.2:1"),
                a("127.0.0.4:2"),
                a("127.0.0.3:1"),
                a("127.0.0.5:3"),
                a("127.0.0.6:3")
            ]
        );
        assert_eq!(
            resolve("127.0.0.2:10, 127.0.0.3:20", true).unwrap(),
            [a("127.0.0.2:10"), a("127.0.0.3:20")]
        );
        assert!(resolve("127.0.0.2:10", false).is_err());
        assert!(DEFAULT_SERVER.contains("stun.cloudflare.com:3478"));
        assert!(DEFAULT_SERVER.contains("stun.l.google.com:19302"));
    }
}
