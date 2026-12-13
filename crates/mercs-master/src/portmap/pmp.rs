//! **NAT-PMP (RFC 6886) and PCP (RFC 6887)**: a mapping asked of the
//! default gateway in one UDP exchange at its port 5351, IPv4 alone.
//!
//! - PCP's `MAP` (version 2): a 60-byte request naming this side's
//!   address (IPv4-mapped), a random nonce, UDP, the internal port and a
//!   suggested external address; its answer the granted lease and the
//!   external address and port. A renewal repeats the nonce; a deletion is
//!   the same request with a lease of zero.
//! - NAT-PMP (version 0): the external address (opcode 0), then a UDP
//!   mapping (opcode 1); its deletion a lease and suggested port of zero.
//! - A NAT-PMP-only router answers PCP's request with NAT-PMP's
//!   "unsupported version" ([`PmpError::OnlyNatPmp`]); a PCP-only one
//!   answers NAT-PMP's with a version-2 header ([`PmpError::OnlyPcp`]).
//!
//! Each request is sent again after each of the caller's waits (RFC 6886
//! starts at 250 ms and doubles); a socket connected to the gateway hears
//! "port unreachable" as an error at once ([`PmpError::Unreachable`]).

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

pub const PCP_VERSION: u8 = 2;
pub const NATPMP_VERSION: u8 = 0;
/// NAT-PMP's "the external address" opcode.
pub const OP_EXTERNAL: u8 = 0;
/// PCP's `MAP` and NAT-PMP's "map UDP" share the number.
pub const OP_MAP: u8 = 1;
/// An answer's opcode carries this bit.
pub const RESPONSE: u8 = 0x80;
/// IANA's protocol number for UDP.
pub const UDP: u8 = 17;
/// PCP's request and answer for `MAP`: the 24-byte header and 36 bytes of
/// the opcode's.
pub const PCP_MAP_LEN: usize = 60;

/// **What went wrong** asking the gateway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PmpError {
    /// No answer at all.
    NoAnswer { tries: u32, waited: Duration },
    /// Nothing listens at the gateway's port (the system heard "port
    /// unreachable"), or the gateway could not be reached.
    Unreachable(String),
    /// The router answered PCP's request in NAT-PMP's words: it speaks
    /// NAT-PMP alone.
    OnlyNatPmp,
    /// The router answered NAT-PMP's request with PCP's version: it speaks
    /// PCP alone.
    OnlyPcp,
    /// Refused: the result code and what it means.
    Refused { code: u16, meaning: &'static str },
    /// An answer that would not read, or a socket that failed.
    Io(String),
}

impl fmt::Display for PmpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAnswer { tries, waited } => write!(
                f,
                "no answer ({tries} tries over {:.1} s)",
                waited.as_secs_f64()
            ),
            Self::Unreachable(e) => write!(f, "nothing answers there ({e})"),
            Self::OnlyNatPmp => f.write_str("the router speaks NAT-PMP, not PCP"),
            Self::OnlyPcp => f.write_str("the router speaks PCP, not NAT-PMP"),
            Self::Refused { code, meaning } => write!(f, "refused: {meaning} (result {code})"),
            Self::Io(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for PmpError {}

/// PCP's result codes (RFC 6887 §7.4).
#[must_use]
pub fn pcp_result(code: u8) -> &'static str {
    match code {
        0 => "success",
        1 => "unsupported version",
        2 => "not authorised (the router does not allow mappings)",
        3 => "a malformed request",
        4 => "an unsupported opcode",
        5 => "an unsupported option",
        6 => "a malformed option",
        7 => "a network failure (the router has no external address yet)",
        8 => "no resources left",
        9 => "an unsupported protocol",
        10 => "this computer's quota of mappings is used up",
        11 => "the external address or port cannot be given",
        12 => "the address in the request is not the one it came from",
        13 => "too many remote peers",
        _ => "an unknown result",
    }
}

/// NAT-PMP's result codes (RFC 6886 §3.5).
#[must_use]
pub fn natpmp_result(code: u16) -> &'static str {
    match code {
        0 => "success",
        1 => "unsupported version",
        2 => "not authorised (NAT-PMP may be off on the router)",
        3 => "a network failure (the router has no external address yet)",
        4 => "out of resources",
        5 => "an unsupported opcode",
        _ => "an unknown result",
    }
}

/// **What the router granted.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Granted {
    /// This side's address as the router has it, with the internal port.
    pub internal: SocketAddrV4,
    pub external: SocketAddrV4,
    /// The lease in seconds (zero after a deletion).
    pub lifetime: u32,
}

/// **A UDP socket toward `gateway`** from `bind` (the game's bind address,
/// so the request leaves by the interface the game listens on), connected
/// so the router's "port unreachable" comes back as an error.
pub fn socket_toward(bind: IpAddr, gateway: SocketAddr) -> io::Result<UdpSocket> {
    let from = match bind {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        // An IPv6 wildcard bind: the IPv4 gateway is asked from IPv4's.
        IpAddr::V6(v6) if v6.is_unspecified() => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the game is bound to an IPv6 address; port mapping is for IPv4",
            ));
        }
    };
    let sock = UdpSocket::bind(SocketAddr::new(from, 0))?;
    sock.connect(gateway)?;
    Ok(sock)
}

/// This side's IPv4 address as the connected `sock` sends from.
fn local_v4(sock: &UdpSocket) -> Result<Ipv4Addr, PmpError> {
    match sock.local_addr().map_err(|e| PmpError::Io(e.to_string()))? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Ok(*a.ip()),
        other => Err(PmpError::Io(format!(
            "no IPv4 address toward the gateway (the socket is {other})"
        ))),
    }
}

/// Send `request` and wait for an answer `accept` takes (`None`: not
/// this exchange's), sending again after each wait.
fn exchange<R>(
    sock: &UdpSocket,
    request: &[u8],
    waits: &[Duration],
    accept: impl Fn(&[u8]) -> Option<Result<R, PmpError>>,
) -> Result<R, PmpError> {
    let started = Instant::now();
    let mut buf = [0u8; 1100];
    for &wait in waits {
        if let Err(e) = sock.send(request) {
            return Err(unreachable_or_io(&e));
        }
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            sock.set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .map_err(|e| PmpError::Io(e.to_string()))?;
            match sock.recv(&mut buf) {
                Ok(n) => {
                    if let Some(answer) = accept(&buf[..n]) {
                        return answer;
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(e) => return Err(unreachable_or_io(&e)),
            }
        }
    }
    Err(PmpError::NoAnswer {
        tries: waits.len() as u32,
        waited: started.elapsed(),
    })
}

fn unreachable_or_io(e: &io::Error) -> PmpError {
    match e.kind() {
        io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionRefused
        | io::ErrorKind::HostUnreachable
        | io::ErrorKind::NetworkUnreachable => PmpError::Unreachable(e.to_string()),
        _ => PmpError::Io(e.to_string()),
    }
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

// ------------------------------------------------------------ PCP

/// **PCP's `MAP` request** for UDP `internal_port` from `client`, with
/// `nonce`, asking `lifetime` seconds (zero: delete) and, when given, the
/// external address to keep.
#[must_use]
pub fn pcp_request(
    lifetime: u32,
    client: Ipv4Addr,
    nonce: &[u8; 12],
    internal_port: u16,
    suggested: Option<SocketAddrV4>,
) -> [u8; PCP_MAP_LEN] {
    let mut b = [0u8; PCP_MAP_LEN];
    b[0] = PCP_VERSION;
    b[1] = OP_MAP;
    b[4..8].copy_from_slice(&lifetime.to_be_bytes());
    b[8..24].copy_from_slice(&client.to_ipv6_mapped().octets());
    b[24..36].copy_from_slice(nonce);
    b[36] = UDP;
    b[40..42].copy_from_slice(&internal_port.to_be_bytes());
    let (port, ip) = suggested.map_or((0, Ipv4Addr::UNSPECIFIED), |s| (s.port(), *s.ip()));
    b[42..44].copy_from_slice(&port.to_be_bytes());
    // "No preference" for IPv4 is the IPv4-mapped 0.0.0.0 (RFC 6887 §11.1).
    b[44..60].copy_from_slice(&ip.to_ipv6_mapped().octets());
    b
}

/// **A PCP answer to `MAP`**, read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcpAnswer {
    pub result: u8,
    pub lifetime: u32,
    pub epoch: u32,
    pub nonce: [u8; 12],
    pub protocol: u8,
    pub internal_port: u16,
    pub external: SocketAddr,
}

/// **Read a PCP `MAP` answer** (`None`: not one).
#[must_use]
pub fn parse_pcp_answer(b: &[u8]) -> Option<PcpAnswer> {
    if b.len() < PCP_MAP_LEN || b[0] != PCP_VERSION || b[1] != (RESPONSE | OP_MAP) {
        return None;
    }
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&b[24..36]);
    let mut ip = [0u8; 16];
    ip.copy_from_slice(&b[44..60]);
    let ip = Ipv6Addr::from(ip);
    let ip = ip.to_ipv4_mapped().map_or(IpAddr::V6(ip), IpAddr::V4);
    Some(PcpAnswer {
        result: b[3],
        lifetime: be32(b, 4),
        epoch: be32(b, 8),
        nonce,
        protocol: b[36],
        internal_port: be16(b, 40),
        external: SocketAddr::new(ip, be16(b, 42)),
    })
}

/// **Map (or renew, or with `lifetime` zero delete) UDP `internal_port`
/// by PCP** over `sock` (connected to the gateway).
pub fn pcp_map(
    sock: &UdpSocket,
    waits: &[Duration],
    nonce: &[u8; 12],
    internal_port: u16,
    lifetime: u32,
    suggested: Option<SocketAddrV4>,
) -> Result<Granted, PmpError> {
    let client = local_v4(sock)?;
    let request = pcp_request(lifetime, client, nonce, internal_port, suggested);
    exchange(sock, &request, waits, |b| {
        // NAT-PMP's "unsupported version" to a version it does not speak.
        if b.len() >= 4 && b[0] == NATPMP_VERSION && b[1] == (RESPONSE | OP_MAP) {
            return Some(Err(if be16(b, 2) == 1 {
                PmpError::OnlyNatPmp
            } else {
                PmpError::Refused {
                    code: be16(b, 2),
                    meaning: natpmp_result(be16(b, 2)),
                }
            }));
        }
        // An error answer may stop at the header.
        if b.len() >= 24 && b[0] == PCP_VERSION && b[1] == (RESPONSE | OP_MAP) && b[3] != 0 {
            return Some(Err(PmpError::Refused {
                code: u16::from(b[3]),
                meaning: pcp_result(b[3]),
            }));
        }
        let a = parse_pcp_answer(b)?;
        if a.nonce != *nonce || a.protocol != UDP || a.internal_port != internal_port {
            return None;
        }
        Some(match a.external {
            SocketAddr::V4(external) => Ok(Granted {
                internal: SocketAddrV4::new(client, internal_port),
                external,
                lifetime: a.lifetime,
            }),
            SocketAddr::V6(_) if lifetime == 0 => Ok(Granted {
                internal: SocketAddrV4::new(client, internal_port),
                external: SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0),
                lifetime: 0,
            }),
            SocketAddr::V6(v6) => Err(PmpError::Io(format!(
                "the router gave an IPv6 external address ({v6})"
            ))),
        })
    })
}

// ------------------------------------------------------------ NAT-PMP

/// NAT-PMP's "map UDP" request.
#[must_use]
pub fn natpmp_request(internal_port: u16, suggested_port: u16, lifetime: u32) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[0] = NATPMP_VERSION;
    b[1] = OP_MAP;
    b[4..6].copy_from_slice(&internal_port.to_be_bytes());
    b[6..8].copy_from_slice(&suggested_port.to_be_bytes());
    b[8..12].copy_from_slice(&lifetime.to_be_bytes());
    b
}

/// A PCP-only router's answer to a NAT-PMP request: a version-2 header.
fn pcp_answers_natpmp(b: &[u8]) -> bool {
    b.len() >= 4 && b[0] == PCP_VERSION && b[1] & RESPONSE != 0
}

/// NAT-PMP's refusal in an answer whose opcode is `op`, or `None` when it
/// is a success (or not that answer).
fn natpmp_refusal(b: &[u8], op: u8) -> Option<PmpError> {
    if pcp_answers_natpmp(b) {
        return Some(PmpError::OnlyPcp);
    }
    if b.len() >= 4 && b[0] == NATPMP_VERSION && b[1] == (RESPONSE | op) && be16(b, 2) != 0 {
        let code = be16(b, 2);
        return Some(PmpError::Refused {
            code,
            meaning: natpmp_result(code),
        });
    }
    None
}

/// **The router's external IPv4 address by NAT-PMP.**
pub fn natpmp_external(sock: &UdpSocket, waits: &[Duration]) -> Result<Ipv4Addr, PmpError> {
    exchange(sock, &[NATPMP_VERSION, OP_EXTERNAL], waits, |b| {
        if let Some(e) = natpmp_refusal(b, OP_EXTERNAL) {
            return Some(Err(e));
        }
        (b.len() >= 12 && b[0] == NATPMP_VERSION && b[1] == (RESPONSE | OP_EXTERNAL))
            .then(|| Ok(Ipv4Addr::new(b[8], b[9], b[10], b[11])))
    })
}

/// **Map (renew, or with `lifetime` zero delete) UDP `internal_port` by
/// NAT-PMP** over `sock`; the external address asked first unless
/// deleting.
pub fn natpmp_map(
    sock: &UdpSocket,
    waits: &[Duration],
    internal_port: u16,
    suggested_port: u16,
    lifetime: u32,
) -> Result<Granted, PmpError> {
    let client = local_v4(sock)?;
    let external_ip = if lifetime == 0 {
        Ipv4Addr::UNSPECIFIED
    } else {
        natpmp_external(sock, waits)?
    };
    let request = natpmp_request(internal_port, suggested_port, lifetime);
    exchange(sock, &request, waits, |b| {
        if let Some(e) = natpmp_refusal(b, OP_MAP) {
            return Some(Err(e));
        }
        if b.len() < 16 || b[0] != NATPMP_VERSION || b[1] != (RESPONSE | OP_MAP) {
            return None;
        }
        if be16(b, 8) != internal_port {
            return None;
        }
        Some(Ok(Granted {
            internal: SocketAddrV4::new(client, internal_port),
            external: SocketAddrV4::new(external_ip, be16(b, 10)),
            lifetime: be32(b, 12),
        }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pcp_request_reads_as_rfc_6887_lays_it_out() {
        let nonce = [7u8; 12];
        let b = pcp_request(
            3600,
            Ipv4Addr::new(192, 168, 1, 20),
            &nonce,
            47100,
            Some(SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 5), 47100)),
        );
        assert_eq!(&b[..4], &[2, 1, 0, 0]);
        assert_eq!(be32(&b, 4), 3600);
        assert_eq!(&b[8..20], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]);
        assert_eq!(&b[20..24], &[192, 168, 1, 20]);
        assert_eq!(&b[24..36], &nonce);
        assert_eq!(b[36], 17);
        assert_eq!(be16(&b, 40), 47100);
        assert_eq!(be16(&b, 42), 47100);
        assert_eq!(&b[56..60], &[203, 0, 113, 5]);
        // No preference: ::ffff:0.0.0.0.
        let none = pcp_request(0, Ipv4Addr::new(10, 0, 0, 2), &nonce, 1, None);
        assert_eq!(&none[54..60], &[0xff, 0xff, 0, 0, 0, 0]);
        assert_eq!(be16(&none, 42), 0);
    }

    #[test]
    fn a_natpmp_request_reads_as_rfc_6886_lays_it_out() {
        let b = natpmp_request(47100, 47101, 7200);
        assert_eq!(b, [0, 1, 0, 0, 0xb7, 0xfc, 0xb7, 0xfd, 0, 0, 0x1c, 0x20]);
    }

    #[test]
    fn a_pcp_answer_reads() {
        let mut b = [0u8; PCP_MAP_LEN];
        b[0] = 2;
        b[1] = 0x81;
        b[4..8].copy_from_slice(&1800u32.to_be_bytes());
        b[8..12].copy_from_slice(&99u32.to_be_bytes());
        b[24..36].copy_from_slice(&[3u8; 12]);
        b[36] = 17;
        b[40..42].copy_from_slice(&47100u16.to_be_bytes());
        b[42..44].copy_from_slice(&50000u16.to_be_bytes());
        b[44..60].copy_from_slice(&Ipv4Addr::new(198, 51, 100, 7).to_ipv6_mapped().octets());
        let a = parse_pcp_answer(&b).unwrap();
        assert_eq!(a.result, 0);
        assert_eq!(a.lifetime, 1800);
        assert_eq!(a.epoch, 99);
        assert_eq!(a.internal_port, 47100);
        assert_eq!(a.external, "198.51.100.7:50000".parse().unwrap());
        // A request is not an answer.
        b[1] = 1;
        assert!(parse_pcp_answer(&b).is_none());
        assert!(parse_pcp_answer(&b[..20]).is_none());
    }
}
