//! **Automatic port mapping** (ADR 0162): a hosting server asks its home
//! router to forward the game's UDP port, so players on the internet
//! connect straight in, without a port forwarded by hand and without hole
//! punching (ADR 0160, which stays the way in when no router maps).
//!
//! Three protocols, tried in turn ([`map`]); none needs a crate:
//!
//! 1. **PCP** (RFC 6887, [`pmp`]): `MAP` to the default gateway's UDP 5351;
//! 2. **NAT-PMP** (RFC 6886, [`pmp`]): its predecessor on the same port;
//! 3. **UPnP-IGD** ([`upnp`]): SSDP, the device's description, SOAP over
//!    [`crate::http`]'s client.
//!
//! The gateway comes from the routing table ([`crate::gateway`]) unless
//! [`MapConfig::gateway`] names one; SSDP's search goes to
//! [`MapConfig::ssdp`]. Every socket binds [`MapConfig::bind`] (the game's
//! own bind address), so a test's stand-ins on `127.0.0.1`
//! ([`stand_in`]) see everything and nothing leaves the loopback.
//!
//! A mapping is renewed at half its lease ([`Mapped::renew_at`],
//! [`Mapped::renew`]) and deleted when the server stops
//! ([`Mapped::delete`]); a lease of [`LIFETIME`] means one left behind by a
//! crash lapses within the hour (but a UPnP router that grants only
//! permanent leases keeps it until deleted).

pub mod pmp;
pub mod stand_in;
pub mod upnp;

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use crate::http::{HttpClient, HttpOptions};

/// NAT-PMP's and PCP's port on the gateway.
pub const PMP_PORT: u16 = 5351;
/// SSDP's multicast group and port.
pub const SSDP: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900));
/// The lease asked, in seconds: an hour.
pub const LIFETIME: u32 = 3600;
/// What a UPnP router lists the mapping as.
pub const DESCRIPTION: &str = "OpenMercs";
/// The soonest a renewal comes after a grant (a router granting a few
/// seconds is not asked every second).
const MIN_RENEW: Duration = Duration::from_secs(5);

/// **A mapping protocol.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    Pcp,
    NatPmp,
    Upnp,
}

impl Protocol {
    /// All three, in the order [`map`] tries them.
    pub const ALL: [Self; 3] = [Self::Pcp, Self::NatPmp, Self::Upnp];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pcp => "PCP",
            Self::NatPmp => "NAT-PMP",
            Self::Upnp => "UPnP-IGD",
        }
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// **How to ask.**
#[derive(Debug, Clone)]
pub struct MapConfig {
    /// The gateway PCP and NAT-PMP ask; none: the routing table's default
    /// gateway at [`PMP_PORT`].
    pub gateway: Option<SocketAddr>,
    /// Where SSDP's search goes.
    pub ssdp: SocketAddr,
    /// The address this side's sockets bind: the game's (`0.0.0.0`, a LAN
    /// address, a test's `127.0.0.1`).
    pub bind: IpAddr,
    /// Tried in this order.
    pub protocols: Vec<Protocol>,
    /// The lease asked, seconds.
    pub lifetime: u32,
    /// PCP's and NAT-PMP's waits for an answer, the request sent again
    /// after each.
    pub waits: Vec<Duration>,
    /// How long SSDP waits for a router.
    pub ssdp_wait: Duration,
    /// The description's and SOAP's limits.
    pub http: HttpOptions,
    pub description: String,
}

impl Default for MapConfig {
    fn default() -> Self {
        Self {
            gateway: None,
            ssdp: SSDP,
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            protocols: Protocol::ALL.to_vec(),
            lifetime: LIFETIME,
            waits: [250, 500, 1000].map(Duration::from_millis).to_vec(),
            ssdp_wait: Duration::from_secs(2),
            http: HttpOptions {
                connect_timeout: Duration::from_secs(2),
                io_timeout: Duration::from_secs(3),
                deadline: Duration::from_secs(4),
                max_body: 256 * 1024,
                ..HttpOptions::default()
            },
            description: DESCRIPTION.to_owned(),
        }
    }
}

impl MapConfig {
    /// **The protocols that may be asked from a game bound to `local`**: a
    /// game on the loopback reaches only this machine, so it asks nothing
    /// that is not itself on the loopback (a test's stand-ins named in
    /// [`Self::gateway`] and [`Self::ssdp`]); any other bind, all of
    /// [`Self::protocols`].
    #[must_use]
    pub fn allowed_from(&self, local: IpAddr) -> Vec<Protocol> {
        if !local.is_loopback() {
            return self.protocols.clone();
        }
        let gateway_here = self.gateway.is_some_and(|g| g.ip().is_loopback());
        self.protocols
            .iter()
            .copied()
            .filter(|p| match p {
                Protocol::Pcp | Protocol::NatPmp => gateway_here,
                Protocol::Upnp => self.ssdp.ip().is_loopback(),
            })
            .collect()
    }

    fn gateway(&self) -> Result<SocketAddr, String> {
        match self.gateway {
            Some(g) => Ok(g),
            None => crate::gateway::default_gateway()
                .map(|g| SocketAddr::new(IpAddr::V4(g), PMP_PORT))
                .map_err(|e| format!("no default gateway ({e})")),
        }
    }
}

/// How a mapping was made, for its renewal and deletion.
#[derive(Debug, Clone)]
enum How {
    Pcp {
        gateway: SocketAddr,
        nonce: [u8; 12],
    },
    NatPmp {
        gateway: SocketAddr,
    },
    Upnp(upnp::Control),
}

/// **A mapping the router made.**
#[derive(Debug, Clone)]
pub struct Mapped {
    pub protocol: Protocol,
    /// The game port's address on the LAN, as the router has it.
    pub internal: SocketAddrV4,
    /// The router's external address and the port it forwards.
    pub external: SocketAddrV4,
    /// The lease granted; zero: until deleted.
    pub lifetime: Duration,
    /// When it was granted (or last renewed).
    pub granted: Instant,
    /// Where the router was asked (the gateway, or the control address).
    pub router: String,
    how: How,
}

impl Mapped {
    /// **When to renew**: half the lease after the grant; never for a
    /// permanent one.
    #[must_use]
    pub fn renew_at(&self) -> Option<Instant> {
        (!self.lifetime.is_zero()).then(|| self.granted + (self.lifetime / 2).max(MIN_RENEW))
    }

    /// The mapping in a line: `UDP 47100 mapped by NAT-PMP at
    /// 203.0.113.5:47100 (a lease of 3600 s)`.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "UDP {} mapped by {} at {} ({})",
            self.internal.port(),
            self.protocol,
            self.external,
            lease_words(self.lifetime)
        )
    }

    /// **Renew it**: the same mapping asked again (PCP's nonce, the
    /// external port suggested); the router may move it, which
    /// [`Self::external`] then says.
    pub fn renew(&mut self, config: &MapConfig) -> Result<(), String> {
        let lifetime = config.lifetime;
        match &self.how {
            How::Pcp { gateway, nonce } => {
                let sock = pmp::socket_toward(config.bind, *gateway).map_err(|e| e.to_string())?;
                let g = pmp::pcp_map(
                    &sock,
                    &config.waits,
                    nonce,
                    self.internal.port(),
                    lifetime,
                    Some(self.external),
                )
                .map_err(|e| e.to_string())?;
                self.granted_now(g.external, g.lifetime);
            }
            How::NatPmp { gateway } => {
                let sock = pmp::socket_toward(config.bind, *gateway).map_err(|e| e.to_string())?;
                let g = pmp::natpmp_map(
                    &sock,
                    &config.waits,
                    self.internal.port(),
                    self.external.port(),
                    lifetime,
                )
                .map_err(|e| e.to_string())?;
                self.granted_now(g.external, g.lifetime);
            }
            How::Upnp(control) => {
                let http = HttpClient::new(config.http.clone());
                let (port, lease) = upnp::add_mapping(
                    control,
                    &http,
                    self.external.port(),
                    (*self.internal.ip(), self.internal.port()),
                    if self.lifetime.is_zero() { 0 } else { lifetime },
                    &config.description,
                )
                .map_err(|e| e.to_string())?;
                let ip = control
                    .external_ip(&http)
                    .ok()
                    .flatten()
                    .unwrap_or(*self.external.ip());
                self.granted_now(SocketAddrV4::new(ip, port), lease);
            }
        }
        Ok(())
    }

    fn granted_now(&mut self, external: SocketAddrV4, lifetime: u32) {
        self.external = external;
        self.lifetime = Duration::from_secs(u64::from(lifetime));
        self.granted = Instant::now();
    }

    /// **Delete it** from the router.
    pub fn delete(&self, config: &MapConfig) -> Result<(), String> {
        match &self.how {
            How::Pcp { gateway, nonce } => {
                let sock = pmp::socket_toward(config.bind, *gateway).map_err(|e| e.to_string())?;
                pmp::pcp_map(&sock, &config.waits, nonce, self.internal.port(), 0, None)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            How::NatPmp { gateway } => {
                let sock = pmp::socket_toward(config.bind, *gateway).map_err(|e| e.to_string())?;
                pmp::natpmp_map(&sock, &config.waits, self.internal.port(), 0, 0)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            How::Upnp(control) => control
                .delete(&HttpClient::new(config.http.clone()), self.external.port())
                .map_err(|e| e.to_string()),
        }
    }
}

/// `a lease of 3600 s`, or `permanent until removed`.
#[must_use]
pub fn lease_words(lifetime: Duration) -> String {
    if lifetime.is_zero() {
        "permanent until removed".to_owned()
    } else {
        format!("a lease of {} s", lifetime.as_secs())
    }
}

/// **What [`map`] came to**: each protocol that failed and why, in order,
/// and the mapping when one was made.
#[derive(Debug, Clone, Default)]
pub struct Attempt {
    pub failures: Vec<(Protocol, String)>,
    pub mapped: Option<Mapped>,
}

/// **Ask for UDP `internal_port`**: each of `protocols` in turn until one
/// maps it, the external port suggested the same as the internal.
#[must_use]
pub fn map(config: &MapConfig, protocols: &[Protocol], internal_port: u16) -> Attempt {
    let mut attempt = Attempt::default();
    let mut gateway: Option<Result<SocketAddr, String>> = None;
    for &protocol in protocols {
        let result = match protocol {
            Protocol::Pcp | Protocol::NatPmp => {
                match gateway.get_or_insert_with(|| config.gateway()) {
                    Err(e) => Err(e.clone()),
                    Ok(g) => map_pmp(config, protocol, *g, internal_port),
                }
            }
            Protocol::Upnp => map_upnp(config, internal_port),
        };
        match result {
            Ok(m) => {
                attempt.mapped = Some(m);
                break;
            }
            Err(why) => attempt.failures.push((protocol, why)),
        }
    }
    attempt
}

fn map_pmp(
    config: &MapConfig,
    protocol: Protocol,
    gateway: SocketAddr,
    internal_port: u16,
) -> Result<Mapped, String> {
    let at = |e: &dyn fmt::Display| format!("{gateway}: {e}");
    let sock = pmp::socket_toward(config.bind, gateway).map_err(|e| at(&e))?;
    let (granted, how) = if protocol == Protocol::Pcp {
        let nonce = nonce().map_err(|e| at(&e))?;
        let g = pmp::pcp_map(
            &sock,
            &config.waits,
            &nonce,
            internal_port,
            config.lifetime,
            None,
        )
        .map_err(|e| at(&e))?;
        (g, How::Pcp { gateway, nonce })
    } else {
        let g = pmp::natpmp_map(
            &sock,
            &config.waits,
            internal_port,
            internal_port,
            config.lifetime,
        )
        .map_err(|e| at(&e))?;
        (g, How::NatPmp { gateway })
    };
    if granted.external.ip().is_unspecified() || granted.external.port() == 0 {
        return Err(at(&format!(
            "the router answered without an external address ({})",
            granted.external
        )));
    }
    Ok(Mapped {
        protocol,
        internal: granted.internal,
        external: granted.external,
        lifetime: Duration::from_secs(u64::from(granted.lifetime)),
        granted: Instant::now(),
        router: gateway.to_string(),
        how,
    })
}

fn map_upnp(config: &MapConfig, internal_port: u16) -> Result<Mapped, String> {
    let http = HttpClient::new(config.http.clone());
    let locations = upnp::discover(config.bind, config.ssdp, config.ssdp_wait)?;
    let mut why = Vec::new();
    for location in &locations {
        match map_at(config, &http, location, internal_port) {
            Ok(m) => return Ok(m),
            Err(e) => why.push(e),
        }
    }
    Err(why.join("; "))
}

/// The mapping asked of the router whose description is at `location`:
/// each WAN connection in turn, the first with an external address.
fn map_at(
    config: &MapConfig,
    http: &HttpClient,
    location: &str,
    internal_port: u16,
) -> Result<Mapped, String> {
    let (base, path) = upnp::split_url(location).map_err(|e| format!("{location}: {e}"))?;
    let answer = http
        .request(crate::http::Method::Get, &base, &path, &[], None)
        .map_err(|e| format!("{location}: {e}"))?;
    if answer.status != 200 {
        return Err(format!("{location}: HTTP {}", answer.status));
    }
    let d = upnp::describe(&answer.text());
    if d.services.is_empty() {
        return Err(format!(
            "{location}: the router lists no WAN connection (WANIPConnection or WANPPPConnection)"
        ));
    }
    let mut why = Vec::new();
    for s in &d.services {
        let url = upnp::resolve(location, d.url_base.as_deref(), &s.control);
        let control = match upnp::Control::new(&url, &s.kind) {
            Ok(c) => c,
            Err(e) => {
                why.push(format!("{}: {e}", s.short()));
                continue;
            }
        };
        let internal_ip = match control
            .addr()
            .and_then(|to| local_ipv4_toward(config.bind, to))
        {
            Ok(ip) => ip,
            Err(e) => {
                why.push(format!("{}: {e}", s.short()));
                continue;
            }
        };
        let external_ip = match control.external_ip(http) {
            Ok(Some(ip)) => ip,
            Ok(None) => {
                why.push(format!(
                    "{}: no external address (not connected)",
                    s.short()
                ));
                continue;
            }
            Err(e) => {
                why.push(format!("{}: {e}", s.short()));
                continue;
            }
        };
        match upnp::add_mapping(
            &control,
            http,
            internal_port,
            (internal_ip, internal_port),
            config.lifetime,
            &config.description,
        ) {
            Ok((port, lease)) => {
                return Ok(Mapped {
                    protocol: Protocol::Upnp,
                    internal: SocketAddrV4::new(internal_ip, internal_port),
                    external: SocketAddrV4::new(external_ip, port),
                    lifetime: Duration::from_secs(u64::from(lease)),
                    granted: Instant::now(),
                    router: format!("{url} ({})", s.short()),
                    how: How::Upnp(control),
                });
            }
            Err(e) => why.push(format!("{}: {e}", s.short())),
        }
    }
    Err(format!("{location}: {}", why.join("; ")))
}

/// This side's IPv4 address toward `to` (a connected UDP socket's; nothing
/// is sent).
fn local_ipv4_toward(bind: IpAddr, to: SocketAddr) -> Result<Ipv4Addr, String> {
    let sock = pmp::socket_toward(bind, to).map_err(|e| e.to_string())?;
    match sock.local_addr().map_err(|e| e.to_string())? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Ok(*a.ip()),
        other => Err(format!("no IPv4 address toward {to} ({other})")),
    }
}

/// PCP's twelve random bytes.
fn nonce() -> Result<[u8; 12], String> {
    use ring::rand::SecureRandom;
    let mut n = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut n)
        .map_err(|_| "no random bytes for PCP's nonce".to_owned())?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game on the loopback asks only stand-ins on the loopback; any
    /// other bind asks all three.
    #[test]
    fn a_loopback_game_asks_only_a_loopback_router() {
        let lo = IpAddr::from([127, 0, 0, 1]);
        let lan = IpAddr::from([192, 168, 50, 20]);
        let mut c = MapConfig::default();
        assert_eq!(c.allowed_from(lo), []);
        assert_eq!(c.allowed_from(IpAddr::from([0, 0, 0, 0])), Protocol::ALL);
        assert_eq!(c.allowed_from(lan), Protocol::ALL);
        c.gateway = Some("192.168.7.1:5351".parse().unwrap());
        assert_eq!(c.allowed_from(lo), []);
        c.gateway = Some("127.0.0.3:5351".parse().unwrap());
        assert_eq!(c.allowed_from(lo), [Protocol::Pcp, Protocol::NatPmp]);
        c.ssdp = "127.0.0.4:1900".parse().unwrap();
        assert_eq!(c.allowed_from(lo), Protocol::ALL);
        assert_eq!(
            c.allowed_from(IpAddr::from([0u16, 0, 0, 0, 0, 0, 0, 1])),
            Protocol::ALL
        );
    }

    #[test]
    fn a_permanent_lease_is_never_renewed() {
        let m = Mapped {
            protocol: Protocol::Upnp,
            internal: "192.168.1.20:47100".parse().unwrap(),
            external: "203.0.113.5:47100".parse().unwrap(),
            lifetime: Duration::ZERO,
            granted: Instant::now(),
            router: String::new(),
            how: How::NatPmp {
                gateway: "192.168.1.1:5351".parse().unwrap(),
            },
        };
        assert_eq!(m.renew_at(), None);
        assert_eq!(
            m.line(),
            "UDP 47100 mapped by UPnP-IGD at 203.0.113.5:47100 (permanent until removed)"
        );
        let leased = Mapped {
            lifetime: Duration::from_secs(4),
            ..m
        };
        assert_eq!(leased.renew_at(), Some(leased.granted + MIN_RENEW));
    }
}
