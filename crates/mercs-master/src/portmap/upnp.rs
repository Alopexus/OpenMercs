//! **UPnP-IGD** (the UPnP Forum's Internet Gateway Device, versions 1 and
//! 2): find the router by SSDP, read its description, and ask its WAN
//! connection service for a mapping over SOAP, on [`crate::http`]'s
//! client.
//!
//! - **SSDP**: an `M-SEARCH` for `InternetGatewayDevice:1` and `:2` to
//!   `239.255.255.250:1900` (a test's stand-in instead); each answer's
//!   `LOCATION` is a description's address.
//! - **The description**: every `<service>`'s `serviceType` and
//!   `controlURL`; the WAN connection services kept
//!   (`WANIPConnection:2`, `WANIPConnection:1`, `WANPPPConnection:1`, in
//!   that order), each control address resolved against `URLBase` or the
//!   description's own address. A tag scanner of its own, no XML crate.
//! - **SOAP**: `GetExternalIPAddress` (a service without an address is a
//!   connection that is not up: the next is tried), `AddPortMapping`
//!   (renewed by asking again), `DeletePortMapping`; a refusal's
//!   `UPnPError` code and words. A router that grants only permanent
//!   leases (725) is asked again with a lease of zero; a port another
//!   computer holds (718) is asked of `AddAnyPortMapping` on version 2.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use crate::http::{HttpClient, Method, Url};

/// The WAN connection services, in the order they are tried.
pub const WAN_SERVICES: [&str; 3] = [
    "urn:schemas-upnp-org:service:WANIPConnection:2",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];

/// What SSDP searches for.
pub const SEARCH_TARGETS: [&str; 2] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
];

/// After the first answer, how long SSDP waits for more (a second router
/// in the house: a mesh, a modem).
const MORE_ANSWERS: Duration = Duration::from_millis(250);

/// **SSDP's search**: `M-SEARCH` for `target`, `host` in its `HOST`.
#[must_use]
pub fn m_search(target: &str, host: SocketAddr) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: {host}\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {target}\r\n\r\n"
    )
}

/// **An SSDP answer's `LOCATION`**, when it is a `200` that has one.
#[must_use]
pub fn parse_location(answer: &str) -> Option<String> {
    let mut lines = answer.lines();
    let status = lines.next()?;
    if !status.starts_with("HTTP/") || status.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim().to_owned())
            .filter(|v| !v.is_empty())
    })
}

/// **Search for routers**: the descriptions' addresses that answered
/// within `wait` (and [`MORE_ANSWERS`] after the first), in order.
pub fn discover(bind: IpAddr, to: SocketAddr, wait: Duration) -> Result<Vec<String>, String> {
    let from = match bind {
        IpAddr::V4(v4) => v4,
        _ => Ipv4Addr::UNSPECIFIED,
    };
    let sock = UdpSocket::bind(SocketAddr::new(IpAddr::V4(from), 0))
        .map_err(|e| format!("no socket for the search: {e}"))?;
    if to.ip().is_multicast() {
        let _ = sock.set_multicast_ttl_v4(2);
    }
    for target in SEARCH_TARGETS {
        sock.send_to(m_search(target, to).as_bytes(), to)
            .map_err(|e| format!("the search could not be sent to {to}: {e}"))?;
    }
    let started = Instant::now();
    let mut until = started + wait;
    let mut found: Vec<String> = Vec::new();
    let mut buf = [0u8; 2048];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let _ = sock.set_read_timeout(Some(left.max(Duration::from_millis(1))));
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => {
                if let Some(location) = parse_location(&String::from_utf8_lossy(&buf[..n])) {
                    if found.is_empty() {
                        until = until.min(Instant::now() + MORE_ANSWERS);
                    }
                    if !found.contains(&location) {
                        found.push(location);
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            // A stray "port unreachable" on an unconnected socket (Windows).
            Err(_) => {}
        }
    }
    if found.is_empty() {
        Err(format!(
            "no router answered the search in {:.1} s (UPnP may be off on the router)",
            started.elapsed().as_secs_f64()
        ))
    } else {
        Ok(found)
    }
}

// ------------------------------------------------------------ the XML

/// One piece of a document as the scanner reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    /// An element opens: its local name (any prefix dropped).
    Open(String),
    Close(String),
    /// Text, entities decoded.
    Text(String),
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

/// `&amp;` and the other four, and `&#n;` / `&#xn;`.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[1..end];
        let ch = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&after[..=end]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// **The document as elements and text**: declarations, comments and
/// processing instructions skipped, CDATA as text, attributes dropped.
fn tokens(xml: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut rest = xml;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            let text = rest.trim();
            if !text.is_empty() {
                out.push(Tok::Text(decode(text)));
            }
            break;
        };
        let text = rest[..at].trim();
        if !text.is_empty() {
            out.push(Tok::Text(decode(text)));
        }
        rest = &rest[at..];
        let skip_to = |rest: &str, end: &str| rest.find(end).map(|e| e + end.len());
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body.find("]]>").unwrap_or(body.len());
            out.push(Tok::Text(body[..end].trim().to_owned()));
            rest = body.get(end + 3..).unwrap_or("");
            continue;
        }
        let end = if rest.starts_with("<!--") {
            skip_to(rest, "-->")
        } else if rest.starts_with("<?") {
            skip_to(rest, "?>")
        } else {
            // An element's tag: '>' outside quotes.
            let mut quote = None;
            rest.char_indices()
                .find(|&(_, c)| match quote {
                    Some(q) if c == q => {
                        quote = None;
                        false
                    }
                    Some(_) => false,
                    None if c == '"' || c == '\'' => {
                        quote = Some(c);
                        false
                    }
                    None => c == '>',
                })
                .map(|(i, _)| i + 1)
        };
        let Some(end) = end else { break };
        let tag = &rest[..end];
        rest = &rest[end..];
        if tag.starts_with("<!") || tag.starts_with("<?") {
            continue;
        }
        let inner = tag[1..tag.len() - 1].trim();
        if let Some(name) = inner.strip_prefix('/') {
            out.push(Tok::Close(local(name.trim())));
            continue;
        }
        let closed = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name = inner.split_whitespace().next().unwrap_or("");
        out.push(Tok::Open(local(name)));
        if closed {
            out.push(Tok::Close(local(name)));
        }
    }
    out
}

/// The text of the first element named `name` (its local name), trimmed.
#[must_use]
pub fn text_of(xml: &str, name: &str) -> Option<String> {
    let toks = tokens(xml);
    let mut inside = false;
    for t in toks {
        match t {
            Tok::Open(n) if n == name => inside = true,
            Tok::Text(text) if inside => return Some(text),
            Tok::Close(n) if n == name && inside => return Some(String::new()),
            Tok::Open(_) | Tok::Close(_) => inside = false,
            Tok::Text(_) => {}
        }
    }
    None
}

/// **A WAN connection service** a description lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// `urn:schemas-upnp-org:service:WANIPConnection:1` and the like.
    pub kind: String,
    /// The control address as the description gives it.
    pub control: String,
}

impl Service {
    /// `WANIPConnection:1` and the like.
    #[must_use]
    pub fn short(&self) -> &str {
        self.kind
            .rsplit_once("service:")
            .map_or(&self.kind, |(_, s)| s)
    }
}

/// **What a description says**: its `URLBase` (version 1's, optional) and
/// its WAN connection services, in [`WAN_SERVICES`]' order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Description {
    pub url_base: Option<String>,
    pub services: Vec<Service>,
}

/// **Read a device description.**
#[must_use]
pub fn describe(xml: &str) -> Description {
    let mut d = Description::default();
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut found = Vec::new();
    for t in tokens(xml) {
        match t {
            Tok::Open(n) => {
                if n == "service" {
                    current = Some((String::new(), String::new()));
                }
                stack.push(n);
            }
            Tok::Close(n) => {
                if n == "service" {
                    if let Some((kind, control)) = current.take() {
                        found.push(Service { kind, control });
                    }
                }
                if let Some(at) = stack.iter().rposition(|s| *s == n) {
                    stack.truncate(at);
                }
            }
            Tok::Text(text) => match stack.last().map(String::as_str) {
                Some("URLBase") => d.url_base = Some(text),
                Some("serviceType") => {
                    if let Some(c) = current.as_mut() {
                        c.0 = text;
                    }
                }
                Some("controlURL") => {
                    if let Some(c) = current.as_mut() {
                        c.1 = text;
                    }
                }
                _ => {}
            },
        }
    }
    for kind in WAN_SERVICES {
        d.services.extend(
            found
                .iter()
                .filter(|s| s.kind.trim() == kind && !s.control.trim().is_empty())
                .map(|s| Service {
                    kind: kind.to_owned(),
                    control: s.control.trim().to_owned(),
                }),
        );
    }
    d.url_base = d.url_base.filter(|u| !u.trim().is_empty());
    d
}

/// **An address's base and path**: `http://host:port` as a [`Url`] and
/// the rest (with any query), `/` when none.
pub fn split_url(text: &str) -> Result<(Url, String), String> {
    let text = text.trim();
    let (scheme, rest) = text
        .split_once("://")
        .ok_or_else(|| format!("{text:?} is not an address"))?;
    let (authority, path) = match rest.find('/') {
        Some(at) => rest.split_at(at),
        None => (rest, "/"),
    };
    let base = Url::parse(&format!("{scheme}://{authority}")).map_err(|e| e.to_string())?;
    Ok((base, path.to_owned()))
}

/// **The control address** of `control` (absolute, `/path`, or relative)
/// against `url_base` or else the description's `location`.
#[must_use]
pub fn resolve(location: &str, url_base: Option<&str>, control: &str) -> String {
    if control.contains("://") {
        return control.to_owned();
    }
    let base = url_base.unwrap_or(location).trim();
    let (origin, path) = match base.split_once("://") {
        Some((scheme, rest)) => match rest.find('/') {
            Some(at) => (format!("{scheme}://{}", &rest[..at]), &rest[at..]),
            None => (base.to_owned(), "/"),
        },
        None => (base.to_owned(), "/"),
    };
    if control.starts_with('/') {
        return format!("{origin}{control}");
    }
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    format!("{origin}{dir}/{control}")
}

// ------------------------------------------------------------ SOAP

/// **A SOAP call's failure.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoapError {
    /// The router's `UPnPError`: its code and words.
    Upnp(u32, String),
    /// No answer, or one that was not SOAP.
    Http(String),
}

impl fmt::Display for SoapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Upnp(code, words) if words.is_empty() => {
                write!(f, "refused: {} (UPnP error {code})", upnp_error(*code))
            }
            Self::Upnp(code, words) => write!(f, "refused: {words} (UPnP error {code})"),
            Self::Http(e) => f.write_str(e),
        }
    }
}

/// The IGD's error codes a router gives without words.
#[must_use]
pub fn upnp_error(code: u32) -> &'static str {
    match code {
        401 => "invalid action",
        402 => "invalid arguments",
        501 => "action failed",
        606 => "action not authorised",
        714 => "no such mapping",
        718 => "the port is mapped to another computer",
        724 => "the internal and external ports must be the same",
        725 => "only permanent leases are supported",
        728 => "no port mappings left",
        729 => "a conflict with another mechanism",
        _ => "an error",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// **The envelope** of `action` on `service` with `args`.
#[must_use]
pub fn envelope(service: &str, action: &str, args: &[(&str, String)]) -> String {
    let mut body = String::new();
    for (name, value) in args {
        body.push_str(&format!("<{name}>{}</{name}>", escape(value)));
    }
    format!(
        "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{body}</u:{action}></s:Body></s:Envelope>\r\n"
    )
}

/// **A WAN connection service to call**: where, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub base: Url,
    pub path: String,
    /// The service's type, which the `SOAPAction` names.
    pub service: String,
}

impl Control {
    /// The service at `control` (an absolute address).
    pub fn new(control: &str, service: &str) -> Result<Self, String> {
        let (base, path) = split_url(control)?;
        Ok(Self {
            base,
            path,
            service: service.to_owned(),
        })
    }

    /// The router's control address as an IPv4 socket address.
    pub fn addr(&self) -> Result<SocketAddr, String> {
        (self.base.host.as_str(), self.base.port)
            .to_socket_addrs()
            .map_err(|e| format!("{}: {e}", self.base.host))?
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| format!("{} has no IPv4 address", self.base.host))
    }

    /// Whether this is version 2 of WANIPConnection.
    #[must_use]
    pub fn is_v2(&self) -> bool {
        self.service.ends_with(":2")
    }

    /// **Call `action`**: the answer's body, or the router's refusal.
    pub fn call(
        &self,
        http: &HttpClient,
        action: &str,
        args: &[(&str, String)],
    ) -> Result<String, SoapError> {
        let body = envelope(&self.service, action, args);
        let soap_action = format!("\"{}#{action}\"", self.service);
        let answer = http
            .request(
                Method::Post,
                &self.base,
                &self.path,
                &[
                    ("Content-Type", "text/xml; charset=\"utf-8\""),
                    ("SOAPAction", &soap_action),
                ],
                Some(body.as_bytes()),
            )
            .map_err(|e| SoapError::Http(format!("{action}: {e}")))?;
        let text = answer.text();
        if let Some(code) = text_of(&text, "errorCode").and_then(|c| c.parse::<u32>().ok()) {
            return Err(SoapError::Upnp(
                code,
                text_of(&text, "errorDescription").unwrap_or_default(),
            ));
        }
        if answer.status != 200 {
            return Err(SoapError::Http(format!(
                "{action}: HTTP {} from the router",
                answer.status
            )));
        }
        Ok(text)
    }

    /// `GetExternalIPAddress`: none when the connection has no address (it
    /// is not up).
    pub fn external_ip(&self, http: &HttpClient) -> Result<Option<Ipv4Addr>, SoapError> {
        let text = self.call(http, "GetExternalIPAddress", &[])?;
        Ok(text_of(&text, "NewExternalIPAddress")
            .and_then(|a| a.parse::<Ipv4Addr>().ok())
            .filter(|a| !a.is_unspecified()))
    }

    /// `AddPortMapping` for UDP: `external` to `internal`, `lease` seconds
    /// (zero: until deleted).
    pub fn add(
        &self,
        http: &HttpClient,
        external: u16,
        internal: (Ipv4Addr, u16),
        lease: u32,
        description: &str,
    ) -> Result<(), SoapError> {
        self.call(
            http,
            "AddPortMapping",
            &mapping_args(external, internal, lease, description),
        )
        .map(drop)
    }

    /// Version 2's `AddAnyPortMapping`: the port the router chose.
    pub fn add_any(
        &self,
        http: &HttpClient,
        external: u16,
        internal: (Ipv4Addr, u16),
        lease: u32,
        description: &str,
    ) -> Result<u16, SoapError> {
        let text = self.call(
            http,
            "AddAnyPortMapping",
            &mapping_args(external, internal, lease, description),
        )?;
        text_of(&text, "NewReservedPort")
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| SoapError::Http("AddAnyPortMapping: no NewReservedPort".into()))
    }

    /// `DeletePortMapping` for UDP `external`.
    pub fn delete(&self, http: &HttpClient, external: u16) -> Result<(), SoapError> {
        self.call(
            http,
            "DeletePortMapping",
            &[
                ("NewRemoteHost", String::new()),
                ("NewExternalPort", external.to_string()),
                ("NewProtocol", "UDP".into()),
            ],
        )
        .map(drop)
    }
}

fn mapping_args(
    external: u16,
    internal: (Ipv4Addr, u16),
    lease: u32,
    description: &str,
) -> Vec<(&'static str, String)> {
    vec![
        ("NewRemoteHost", String::new()),
        ("NewExternalPort", external.to_string()),
        ("NewProtocol", "UDP".into()),
        ("NewInternalPort", internal.1.to_string()),
        ("NewInternalClient", internal.0.to_string()),
        ("NewEnabled", "1".into()),
        ("NewPortMappingDescription", description.to_owned()),
        ("NewLeaseDuration", lease.to_string()),
    ]
}

/// **Map external `port` to `internal`**, asking again with a permanent
/// lease when only those are granted (725) and, on version 2, for any
/// port when another computer holds this one (718): the port and lease
/// granted.
pub fn add_mapping(
    control: &Control,
    http: &HttpClient,
    port: u16,
    internal: (Ipv4Addr, u16),
    lease: u32,
    description: &str,
) -> Result<(u16, u32), SoapError> {
    match control.add(http, port, internal, lease, description) {
        Ok(()) => Ok((port, lease)),
        Err(SoapError::Upnp(725, _)) if lease != 0 => control
            .add(http, port, internal, 0, description)
            .map(|()| (port, 0)),
        Err(SoapError::Upnp(718, _)) if control.is_v2() => control
            .add_any(http, port, internal, lease, description)
            .map(|p| (p, lease)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portmap::stand_in::{DESC_IGD1_PPP, DESC_IGD1_URLBASE, DESC_MINIUPNPD_IGD2};

    #[test]
    fn an_ssdp_answer_gives_its_location() {
        let answer = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nUSN: uuid:a::urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nEXT:\r\nSERVER: Linux UPnP/1.1 MiniUPnPd/2.3.3\r\nlocation: http://192.168.1.1:5000/rootDesc.xml\r\n\r\n";
        assert_eq!(
            parse_location(answer).as_deref(),
            Some("http://192.168.1.1:5000/rootDesc.xml")
        );
        assert_eq!(parse_location("NOTIFY * HTTP/1.1\r\nLOCATION: x\r\n"), None);
        assert_eq!(
            parse_location("HTTP/1.1 404 Not Found\r\nLOCATION: x\r\n"),
            None
        );
        assert_eq!(parse_location("HTTP/1.1 200 OK\r\nST: x\r\n"), None);
        let search = m_search(SEARCH_TARGETS[0], "239.255.255.250:1900".parse().unwrap());
        assert!(search.starts_with("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\n"));
        assert!(search.contains("MAN: \"ssdp:discover\"\r\n"));
        assert!(search.ends_with("InternetGatewayDevice:1\r\n\r\n"));
    }

    /// miniupnpd's IGD:2: WANIPConnection:2 among other services.
    #[test]
    fn an_igd2_description_lists_wanipconnection_2() {
        let d = describe(DESC_MINIUPNPD_IGD2);
        assert_eq!(d.url_base, None);
        assert_eq!(
            d.services,
            vec![Service {
                kind: WAN_SERVICES[0].into(),
                control: "/ctl/IPConn".into()
            }]
        );
        assert_eq!(d.services[0].short(), "WANIPConnection:2");
        assert_eq!(
            resolve("http://192.168.1.1:5000/rootDesc.xml", None, "/ctl/IPConn"),
            "http://192.168.1.1:5000/ctl/IPConn"
        );
    }

    /// A version-1 description with a URLBase and both connections: the IP
    /// one first.
    #[test]
    fn an_igd1_description_with_urlbase_lists_both_connections() {
        let d = describe(DESC_IGD1_URLBASE);
        assert_eq!(d.url_base.as_deref(), Some("http://192.168.178.1:49000"));
        let kinds: Vec<&str> = d.services.iter().map(Service::short).collect();
        assert_eq!(kinds, ["WANIPConnection:1", "WANPPPConnection:1"]);
        assert_eq!(
            resolve(
                "http://192.168.178.1:49000/igddesc.xml",
                d.url_base.as_deref(),
                &d.services[1].control
            ),
            "http://192.168.178.1:49000/igdupnp/control/WANPPPConn1"
        );
    }

    /// An older router: WANPPPConnection:1 alone, prefixed tags, comments,
    /// an entity, a relative control address.
    #[test]
    fn an_igd1_ppp_description_with_a_relative_control() {
        let d = describe(DESC_IGD1_PPP);
        assert_eq!(d.services.len(), 1);
        assert_eq!(d.services[0].short(), "WANPPPConnection:1");
        assert_eq!(d.services[0].control, "upnp/control/WANPPPConn1?x=1&y=2");
        assert_eq!(
            resolve(
                "http://10.0.0.138:80/DeviceDescription.xml",
                None,
                &d.services[0].control
            ),
            "http://10.0.0.138:80/upnp/control/WANPPPConn1?x=1&y=2"
        );
        assert_eq!(
            resolve("http://10.0.0.138/a/b/desc.xml", None, "ctl"),
            "http://10.0.0.138/a/b/ctl"
        );
        assert_eq!(
            resolve("http://10.0.0.138/desc.xml", None, "http://10.0.0.1:1/x"),
            "http://10.0.0.1:1/x"
        );
        let (base, path) = split_url("http://10.0.0.138/upnp/c?x=1").unwrap();
        assert_eq!(
            (base.host.as_str(), base.port, path.as_str()),
            ("10.0.0.138", 80, "/upnp/c?x=1")
        );
    }

    #[test]
    fn soap_answers_and_faults_read() {
        let ok = "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:GetExternalIPAddressResponse xmlns:u=\"urn:schemas-upnp-org:service:WANIPConnection:1\"><NewExternalIPAddress>203.0.113.9</NewExternalIPAddress></u:GetExternalIPAddressResponse></s:Body></s:Envelope>";
        assert_eq!(
            text_of(ok, "NewExternalIPAddress").as_deref(),
            Some("203.0.113.9")
        );
        let fault = "<?xml version=\"1.0\"?>\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode>718</errorCode><errorDescription>ConflictInMappingEntry</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>";
        assert_eq!(text_of(fault, "errorCode").as_deref(), Some("718"));
        assert_eq!(
            text_of(fault, "errorDescription").as_deref(),
            Some("ConflictInMappingEntry")
        );
        assert_eq!(
            text_of("<a><NewRemoteHost/></a>", "NewRemoteHost").as_deref(),
            Some("")
        );
        let env = envelope(
            WAN_SERVICES[1],
            "DeletePortMapping",
            &[
                ("NewProtocol", "UDP".into()),
                ("NewPortMappingDescription", "a<b&c".into()),
            ],
        );
        assert!(env.contains("<u:DeletePortMapping xmlns:u=\"urn:schemas-upnp-org:service:WANIPConnection:1\"><NewProtocol>UDP</NewProtocol>"));
        assert!(env.contains("a&lt;b&amp;c"));
        assert_eq!(
            text_of(&env, "NewPortMappingDescription").as_deref(),
            Some("a<b&c")
        );
        assert_eq!(decode("&#65;&#x42;&bogus;"), "AB&bogus;");
    }
}
