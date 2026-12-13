//! **Stand-in routers on the loopback**, for tests (ADR 0162): a PCP and
//! NAT-PMP gateway ([`Gateway`]) and a UPnP-IGD ([`Igd`]: an SSDP answer,
//! a device description, a SOAP control address), each bound to a
//! loopback address alone, keeping every mapping asked of it. A mapping
//! can open a real way in ([`Open`]: a userspace NAT's,
//! `mercs_net::nat_relay::Nat::open`), so a test sees a player connect to
//! the external port.
//!
//! The descriptions are shaped as real routers' are: miniupnpd's IGD:2
//! ([`DESC_MINIUPNPD_IGD2`]), a version-1 router with a `URLBase` and both
//! connection services ([`DESC_IGD1_URLBASE`]), an older one with
//! WANPPPConnection:1 alone, prefixed tags and a relative control address
//! ([`DESC_IGD1_PPP`]).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::Protocol;
use super::pmp::{NATPMP_VERSION, OP_EXTERNAL, OP_MAP, PCP_MAP_LEN, PCP_VERSION, RESPONSE};
use super::upnp;
use crate::stand_in::{Answer, Seen, StandIn};

/// **How a stand-in makes a mapping**: the external address for an
/// internal one (none: refused for want of resources).
pub type Open = Arc<dyn Fn(SocketAddrV4) -> Option<SocketAddrV4> + Send + Sync>;
/// What a deletion undoes.
pub type Close = Arc<dyn Fn(SocketAddrV4) + Send + Sync>;

/// **One request a stand-in answered.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub protocol: Protocol,
    /// `map`, `external`, `delete` (PCP's and NAT-PMP's), or the SOAP
    /// action's name.
    pub what: String,
    pub internal: Option<SocketAddrV4>,
    pub external_port: u16,
    pub lifetime: u32,
    /// The result code sent (zero: success).
    pub result: u32,
}

/// The mappings a stand-in holds: internal to external.
type Table = Arc<Mutex<HashMap<SocketAddrV4, SocketAddrV4>>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

// ------------------------------------------------------------ PCP and NAT-PMP

/// **What the stand-in gateway speaks and grants.**
#[derive(Clone)]
pub struct GatewayRules {
    pub pcp: bool,
    pub natpmp: bool,
    /// Refuse every mapping with this result code (PCP's; NAT-PMP's is 2,
    /// "not authorised", whatever is set).
    pub refuse: Option<u8>,
    /// Answer nothing at all (a router that drops the port).
    pub silent: bool,
    pub external_ip: Ipv4Addr,
    /// The longest lease granted.
    pub max_lifetime: u32,
    /// The mapping's external address (none: the internal port at
    /// [`Self::external_ip`]).
    pub open: Option<Open>,
    pub close: Option<Close>,
}

impl Default for GatewayRules {
    fn default() -> Self {
        Self {
            pcp: true,
            natpmp: true,
            refuse: None,
            silent: false,
            external_ip: Ipv4Addr::new(203, 0, 113, 7),
            max_lifetime: u32::MAX,
            open: None,
            close: None,
        }
    }
}

/// **A stand-in PCP / NAT-PMP gateway**, answering until dropped.
pub struct Gateway {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    asked: Arc<Mutex<Vec<Asked>>>,
    table: Table,
    thread: Option<JoinHandle<()>>,
}

impl Gateway {
    /// Listen on `ip` (a loopback address), a port of its own.
    pub fn start(ip: IpAddr, rules: GatewayRules) -> std::io::Result<Self> {
        assert!(ip.is_loopback(), "a stand-in binds the loopback alone");
        let sock = UdpSocket::bind(SocketAddr::new(ip, 0))?;
        sock.set_read_timeout(Some(Duration::from_millis(20)))?;
        let addr = sock.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let asked: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let table: Table = Arc::default();
        let thread = {
            let (stop, asked, table) = (stop.clone(), asked.clone(), table.clone());
            std::thread::Builder::new()
                .name("stand-in gateway".into())
                .spawn(move || {
                    let mut buf = [0u8; 1100];
                    while !stop.load(Ordering::Relaxed) {
                        let Ok((n, from)) = sock.recv_from(&mut buf) else {
                            continue;
                        };
                        if rules.silent {
                            continue;
                        }
                        if let Some(answer) = answer_pmp(&rules, &buf[..n], from, &asked, &table) {
                            let _ = sock.send_to(&answer, from);
                        }
                    }
                })?
        };
        Ok(Self {
            addr,
            stop,
            asked,
            table,
            thread: Some(thread),
        })
    }

    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Every request answered so far.
    #[must_use]
    pub fn asked(&self) -> Vec<Asked> {
        lock(&self.asked).clone()
    }

    /// The mappings held now.
    #[must_use]
    pub fn mappings(&self) -> HashMap<SocketAddrV4, SocketAddrV4> {
        lock(&self.table).clone()
    }
}

impl Drop for Gateway {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Make, keep or delete `internal`'s mapping: its external address, or
/// none when `open` refused.
fn grant(
    rules_open: Option<&Open>,
    rules_close: Option<&Close>,
    external_ip: Ipv4Addr,
    table: &Table,
    internal: SocketAddrV4,
    lifetime: u32,
) -> Option<SocketAddrV4> {
    let mut t = lock(table);
    if lifetime == 0 {
        if let Some(_ext) = t.remove(&internal) {
            if let Some(close) = rules_close {
                close(internal);
            }
        }
        return Some(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
    }
    if let Some(ext) = t.get(&internal) {
        return Some(*ext);
    }
    let ext = match rules_open {
        Some(open) => open(internal)?,
        None => SocketAddrV4::new(external_ip, internal.port()),
    };
    t.insert(internal, ext);
    Some(ext)
}

fn answer_pmp(
    rules: &GatewayRules,
    b: &[u8],
    from: SocketAddr,
    asked: &Mutex<Vec<Asked>>,
    table: &Table,
) -> Option<Vec<u8>> {
    let SocketAddr::V4(from) = from else {
        return None;
    };
    let note = |protocol, what: &str, internal, external_port, lifetime, result| {
        lock(asked).push(Asked {
            protocol,
            what: what.to_owned(),
            internal,
            external_port,
            lifetime,
            result,
        });
    };
    if b.len() < 2 {
        return None;
    }
    match b[0] {
        PCP_VERSION if !rules.pcp => {
            // A NAT-PMP-only router: "unsupported version" in its words.
            rules.natpmp.then(|| {
                let mut out = vec![0u8; 8];
                out[1] = RESPONSE | (b[1] & 0x7f);
                out[2..4].copy_from_slice(&1u16.to_be_bytes());
                out
            })
        }
        PCP_VERSION => {
            if b.len() < PCP_MAP_LEN || b[1] != OP_MAP {
                return None;
            }
            let lifetime = u32::from_be_bytes([b[4], b[5], b[6], b[7]]).min(rules.max_lifetime);
            let client =
                std::net::Ipv6Addr::from(<[u8; 16]>::try_from(&b[8..24]).ok()?).to_ipv4_mapped()?;
            let internal = SocketAddrV4::new(client, u16::from_be_bytes([b[40], b[41]]));
            let mut out = b[..PCP_MAP_LEN].to_vec();
            out[1] = RESPONSE | OP_MAP;
            out[2] = 0;
            out[4..8].copy_from_slice(&lifetime.to_be_bytes());
            out[8..12].copy_from_slice(&1u32.to_be_bytes());
            out[12..24].fill(0);
            let what = if lifetime == 0 { "delete" } else { "map" };
            let result: u8 = if client != *from.ip() {
                12
            } else if let Some(code) = rules.refuse {
                code
            } else {
                match grant(
                    rules.open.as_ref(),
                    rules.close.as_ref(),
                    rules.external_ip,
                    table,
                    internal,
                    lifetime,
                ) {
                    Some(ext) => {
                        out[42..44].copy_from_slice(&ext.port().to_be_bytes());
                        out[44..60].copy_from_slice(&ext.ip().to_ipv6_mapped().octets());
                        0
                    }
                    None => 8,
                }
            };
            out[3] = result;
            let ext_port = u16::from_be_bytes([out[42], out[43]]);
            note(
                Protocol::Pcp,
                what,
                Some(internal),
                ext_port,
                lifetime,
                u32::from(result),
            );
            Some(out)
        }
        NATPMP_VERSION if !rules.natpmp => {
            // A PCP-only router: its own version's "unsupported version".
            rules.pcp.then(|| {
                let mut out = vec![0u8; 24];
                out[0] = PCP_VERSION;
                out[1] = RESPONSE | b[1];
                out[3] = 1;
                out
            })
        }
        NATPMP_VERSION => match b[1] {
            OP_EXTERNAL => {
                let code: u16 = if rules.refuse.is_some() { 2 } else { 0 };
                note(Protocol::NatPmp, "external", None, 0, 0, u32::from(code));
                let mut out = vec![0u8; 12];
                out[1] = RESPONSE | OP_EXTERNAL;
                out[2..4].copy_from_slice(&code.to_be_bytes());
                out[4..8].copy_from_slice(&1u32.to_be_bytes());
                out[8..12].copy_from_slice(&rules.external_ip.octets());
                Some(out)
            }
            OP_MAP if b.len() >= 12 => {
                let internal = SocketAddrV4::new(*from.ip(), u16::from_be_bytes([b[4], b[5]]));
                let lifetime =
                    u32::from_be_bytes([b[8], b[9], b[10], b[11]]).min(rules.max_lifetime);
                let mut out = vec![0u8; 16];
                out[1] = RESPONSE | OP_MAP;
                out[4..8].copy_from_slice(&1u32.to_be_bytes());
                out[8..10].copy_from_slice(&internal.port().to_be_bytes());
                let code: u16 = if rules.refuse.is_some() {
                    2
                } else {
                    match grant(
                        rules.open.as_ref(),
                        rules.close.as_ref(),
                        rules.external_ip,
                        table,
                        internal,
                        lifetime,
                    ) {
                        Some(ext) => {
                            out[10..12].copy_from_slice(&ext.port().to_be_bytes());
                            out[12..16].copy_from_slice(&lifetime.to_be_bytes());
                            0
                        }
                        None => 4,
                    }
                };
                out[2..4].copy_from_slice(&code.to_be_bytes());
                note(
                    Protocol::NatPmp,
                    if lifetime == 0 { "delete" } else { "map" },
                    Some(internal),
                    u16::from_be_bytes([out[10], out[11]]),
                    lifetime,
                    u32::from(code),
                );
                Some(out)
            }
            _ => None,
        },
        _ => None,
    }
}

// ------------------------------------------------------------ UPnP-IGD

/// miniupnpd's root description for an IGD:2 (trimmed of its icons and
/// presentation): WANIPConnection:2 beside WANIPv6FirewallControl and
/// WANCommonInterfaceConfig. Its control addresses are absolute paths.
pub const DESC_MINIUPNPD_IGD2: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0" configId="1337"><specVersion><major>1</major><minor>1</minor></specVersion><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:2</deviceType><friendlyName>OpenWRT router</friendlyName><manufacturer>OpenWRT</manufacturer><manufacturerURL>https://openwrt.org/</manufacturerURL><modelDescription>OpenWRT router</modelDescription><modelName>OpenWRT router</modelName><modelNumber>1</modelNumber><serialNumber>00000000</serialNumber><UDN>uuid:6f3c2b1e-1d4a-4b8b-9a0e-1f2e3d4c5b6a</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType><serviceId>urn:upnp-org:serviceId:L3Forwarding1</serviceId><SCPDURL>/L3F.xml</SCPDURL><controlURL>/ctl/L3F</controlURL><eventSubURL>/evt/L3F</eventSubURL></service></serviceList><deviceList><device><deviceType>urn:schemas-upnp-org:device:WANDevice:2</deviceType><friendlyName>WANDevice</friendlyName><manufacturer>MiniUPnP</manufacturer><UDN>uuid:6f3c2b1e-1d4a-4b8b-9a0e-1f2e3d4c5b6b</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType><serviceId>urn:upnp-org:serviceId:WANCommonIFC1</serviceId><SCPDURL>/WANCfg.xml</SCPDURL><controlURL>/ctl/CmnIfCfg</controlURL><eventSubURL>/evt/CmnIfCfg</eventSubURL></service></serviceList><deviceList><device><deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:2</deviceType><friendlyName>WANConnectionDevice</friendlyName><UDN>uuid:6f3c2b1e-1d4a-4b8b-9a0e-1f2e3d4c5b6c</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:2</serviceType><serviceId>urn:upnp-org:serviceId:WANIPConn1</serviceId><SCPDURL>/WANIPCn.xml</SCPDURL><controlURL>/ctl/IPConn</controlURL><eventSubURL>/evt/IPConn</eventSubURL></service><service><serviceType>urn:schemas-upnp-org:service:WANIPv6FirewallControl:1</serviceType><serviceId>urn:upnp-org:serviceId:WANIPv6Firewall1</serviceId><SCPDURL>/WANIP6FC.xml</SCPDURL><controlURL>/ctl/IP6FCtl</controlURL><eventSubURL>/evt/IP6FCtl</eventSubURL></service></serviceList></device></deviceList></device></deviceList><presentationURL>http://192.168.1.1/</presentationURL></device></root>"#;

/// A version-1 router's description with a `URLBase`, its WAN connection
/// device holding both WANIPConnection:1 and WANPPPConnection:1 (the
/// shape of AVM's), indented, a comment between.
pub const DESC_IGD1_URLBASE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <specVersion>
    <major>1</major>
    <minor>0</minor>
  </specVersion>
  <URLBase>http://192.168.178.1:49000</URLBase>
  <device>
    <deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType>
    <friendlyName>Home router</friendlyName>
    <UDN>uuid:75802409-bccb-40e7-8e6c-000000000001</UDN>
    <serviceList>
      <service>
        <serviceType>urn:schemas-any-com:service:Any:1</serviceType>
        <serviceId>urn:any-com:serviceId:any1</serviceId>
        <controlURL>/igdupnp/control/any</controlURL>
        <eventSubURL>/igdupnp/control/any</eventSubURL>
        <SCPDURL>/any.xml</SCPDURL>
      </service>
    </serviceList>
    <deviceList>
      <device>
        <deviceType>urn:schemas-upnp-org:device:WANDevice:1</deviceType>
        <UDN>uuid:76802409-bccb-40e7-8e6c-000000000001</UDN>
        <deviceList>
          <device>
            <deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:1</deviceType>
            <UDN>uuid:76812409-bccb-40e7-8e6c-000000000001</UDN>
            <serviceList>
              <!-- the DSL line's PPP session and the IP view of it -->
              <service>
                <serviceType>urn:schemas-upnp-org:service:WANPPPConnection:1</serviceType>
                <serviceId>urn:upnp-org:serviceId:WANPPPConn1</serviceId>
                <controlURL>/igdupnp/control/WANPPPConn1</controlURL>
                <eventSubURL>/igdupnp/control/WANPPPConn1</eventSubURL>
                <SCPDURL>/igdconnSCPD.xml</SCPDURL>
              </service>
              <service>
                <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
                <serviceId>urn:upnp-org:serviceId:WANIPConn1</serviceId>
                <controlURL>/igdupnp/control/WANIPConn1</controlURL>
                <eventSubURL>/igdupnp/control/WANIPConn1</eventSubURL>
                <SCPDURL>/igdipconnSCPD.xml</SCPDURL>
              </service>
            </serviceList>
          </device>
        </deviceList>
      </device>
    </deviceList>
    <presentationURL>http://192.168.178.1</presentationURL>
  </device>
</root>
"#;

/// An older router's: WANPPPConnection:1 alone, the tags prefixed, CRLF,
/// a comment, an entity in a relative control address.
pub const DESC_IGD1_PPP: &str = "<?xml version=\"1.0\"?>\r\n<!-- generated -->\r\n<u:root xmlns:u=\"urn:schemas-upnp-org:device-1-0\">\r\n<u:specVersion><u:major>1</u:major><u:minor>0</u:minor></u:specVersion>\r\n<u:device>\r\n<u:deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</u:deviceType>\r\n<u:friendlyName>ADSL Modem &amp; Router</u:friendlyName>\r\n<u:deviceList><u:device><u:deviceType>urn:schemas-upnp-org:device:WANDevice:1</u:deviceType>\r\n<u:deviceList><u:device><u:deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:1</u:deviceType>\r\n<u:serviceList>\r\n<u:service>\r\n<u:serviceType>urn:schemas-upnp-org:service:WANDSLLinkConfig:1</u:serviceType>\r\n<u:controlURL>upnp/control/WANDSLLinkC1</u:controlURL>\r\n</u:service>\r\n<u:service>\r\n<u:serviceType> urn:schemas-upnp-org:service:WANPPPConnection:1 </u:serviceType>\r\n<u:serviceId>urn:upnp-org:serviceId:WANPPPConn1</u:serviceId>\r\n<u:SCPDURL>/WANPPPConnection.xml</u:SCPDURL>\r\n<u:controlURL>upnp/control/WANPPPConn1?x=1&amp;y=2</u:controlURL>\r\n<u:eventSubURL/>\r\n</u:service>\r\n</u:serviceList></u:device></u:deviceList></u:device></u:deviceList>\r\n</u:device>\r\n</u:root>\r\n";

/// **What the stand-in IGD serves and grants.**
#[derive(Clone)]
pub struct IgdRules {
    /// The description, one of this module's (its control addresses are
    /// served whatever they are).
    pub description: &'static str,
    /// Each service's external address (by its short name,
    /// `WANIPConnection:1`); a service not named answers `0.0.0.0` (not
    /// connected). Empty: every service at `203.0.113.8`.
    pub connected: Vec<(&'static str, Ipv4Addr)>,
    /// Refuse every `AddPortMapping` with this code and words.
    pub refuse: Option<(u32, &'static str)>,
    /// Grant only permanent leases (725 to a lease that is not zero).
    pub permanent_only: bool,
    /// The port is another computer's (718); `AddAnyPortMapping` grants
    /// the next one up.
    pub conflict: bool,
    /// Answer the search.
    pub answer_search: bool,
    pub open: Option<Open>,
    pub close: Option<Close>,
}

impl Default for IgdRules {
    fn default() -> Self {
        Self {
            description: DESC_MINIUPNPD_IGD2,
            connected: Vec::new(),
            refuse: None,
            permanent_only: false,
            conflict: false,
            answer_search: true,
            open: None,
            close: None,
        }
    }
}

/// **A stand-in UPnP-IGD**: its SSDP socket and its HTTP server, on the
/// loopback, until dropped.
pub struct Igd {
    ssdp: SocketAddr,
    http: StandIn,
    stop: Arc<AtomicBool>,
    asked: Arc<Mutex<Vec<Asked>>>,
    table: Table,
    thread: Option<JoinHandle<()>>,
}

impl Igd {
    /// The SSDP socket on `ip`, the HTTP server on `127.0.0.1`.
    pub fn start(ip: IpAddr, rules: IgdRules) -> std::io::Result<Self> {
        assert!(ip.is_loopback(), "a stand-in binds the loopback alone");
        let asked: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let table: Table = Arc::default();
        let http = {
            let (rules, asked, table) = (rules.clone(), asked.clone(), table.clone());
            StandIn::start(move |seen| answer_http(&rules, seen, &asked, &table))?
        };
        let location = format!("{}/rootDesc.xml", http.url());
        let sock = UdpSocket::bind(SocketAddr::new(ip, 0))?;
        sock.set_read_timeout(Some(Duration::from_millis(20)))?;
        let ssdp = sock.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            let answer_search = rules.answer_search;
            std::thread::Builder::new()
                .name("stand-in ssdp".into())
                .spawn(move || {
                    let mut buf = [0u8; 2048];
                    while !stop.load(Ordering::Relaxed) {
                        let Ok((n, from)) = sock.recv_from(&mut buf) else {
                            continue;
                        };
                        let text = String::from_utf8_lossy(&buf[..n]);
                        let Some(st) = text.lines().find_map(|l| {
                            l.split_once(':')
                                .filter(|(n, _)| n.trim().eq_ignore_ascii_case("st"))
                                .map(|(_, v)| v.trim().to_owned())
                        }) else {
                            continue;
                        };
                        if !answer_search
                            || !text.starts_with("M-SEARCH")
                            || !st.contains("InternetGatewayDevice")
                        {
                            continue;
                        }
                        let answer = format!(
                            "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: {st}\r\nUSN: uuid:6f3c2b1e::{st}\r\nEXT:\r\nSERVER: StandIn UPnP/1.1 MiniUPnPd/2.3.3\r\nLOCATION: {location}\r\n\r\n"
                        );
                        let _ = sock.send_to(answer.as_bytes(), from);
                    }
                })?
        };
        Ok(Self {
            ssdp,
            http,
            stop,
            asked,
            table,
            thread: Some(thread),
        })
    }

    /// Where the search goes ([`super::MapConfig::ssdp`]).
    #[must_use]
    pub fn ssdp(&self) -> SocketAddr {
        self.ssdp
    }

    /// The HTTP server's requests.
    #[must_use]
    pub fn requests(&self) -> Vec<Seen> {
        self.http.requests()
    }

    /// Every SOAP action answered so far.
    #[must_use]
    pub fn asked(&self) -> Vec<Asked> {
        lock(&self.asked).clone()
    }

    /// The mappings held now.
    #[must_use]
    pub fn mappings(&self) -> HashMap<SocketAddrV4, SocketAddrV4> {
        lock(&self.table).clone()
    }
}

impl Drop for Igd {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn soap_answer(service: &str, action: &str, args: &[(&str, String)]) -> Answer {
    let mut inner = String::new();
    for (n, v) in args {
        inner.push_str(&format!("<{n}>{v}</{n}>"));
    }
    Answer {
        status: 200,
        headers: vec![("Content-Type".into(), "text/xml; charset=\"utf-8\"".into())],
        body: format!(
            "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action}Response xmlns:u=\"{service}\">{inner}</u:{action}Response></s:Body></s:Envelope>\r\n"
        )
        .into_bytes(),
        ..Answer::default()
    }
}

fn soap_fault(code: u32, words: &str) -> Answer {
    Answer {
        status: 500,
        headers: vec![("Content-Type".into(), "text/xml; charset=\"utf-8\"".into())],
        body: format!(
            "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode>{code}</errorCode><errorDescription>{words}</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>\r\n"
        )
        .into_bytes(),
        ..Answer::default()
    }
}

fn answer_http(rules: &IgdRules, seen: &Seen, asked: &Mutex<Vec<Asked>>, table: &Table) -> Answer {
    if seen.method == "GET" && seen.path == "/rootDesc.xml" {
        // A URLBase names the stand-in itself, so nothing leaves the
        // loopback.
        let mut text = rules.description.to_owned();
        if let (Some(a), Some(b)) = (text.find("<URLBase>"), text.find("</URLBase>")) {
            text.replace_range(
                a + "<URLBase>".len()..b,
                &format!("http://127.0.0.1:{}", seen.local_port),
            );
        }
        return Answer {
            status: 200,
            headers: vec![("Content-Type".into(), "text/xml".into())],
            body: text.into_bytes(),
            ..Answer::default()
        };
    }
    if seen.method != "POST" {
        return Answer {
            status: 404,
            ..Answer::default()
        };
    }
    let Some((service, action)) = seen
        .header("soapaction")
        .map(|a| a.trim().trim_matches('"'))
        .and_then(|a| a.split_once('#'))
        .map(|(s, a)| (s.to_owned(), a.to_owned()))
    else {
        return soap_fault(401, "Invalid Action");
    };
    let body = String::from_utf8_lossy(&seen.body).into_owned();
    let arg = |name: &str| upnp::text_of(&body, name).unwrap_or_default();
    let short = service.rsplit_once("service:").map_or("", |(_, s)| s);
    let external_ip = if rules.connected.is_empty() {
        Ipv4Addr::new(203, 0, 113, 8)
    } else {
        rules
            .connected
            .iter()
            .find(|(s, _)| *s == short)
            .map_or(Ipv4Addr::UNSPECIFIED, |(_, ip)| *ip)
    };
    let port: u16 = arg("NewExternalPort").parse().unwrap_or(0);
    let lease: u32 = arg("NewLeaseDuration").parse().unwrap_or(0);
    let internal = arg("NewInternalClient")
        .parse::<Ipv4Addr>()
        .ok()
        .zip(arg("NewInternalPort").parse::<u16>().ok())
        .map(|(ip, p)| SocketAddrV4::new(ip, p));
    let note = |result: u32, external_port: u16| {
        lock(asked).push(Asked {
            protocol: Protocol::Upnp,
            what: action.clone(),
            internal,
            external_port,
            lifetime: lease,
            result,
        });
    };
    match action.as_str() {
        "GetExternalIPAddress" => {
            note(0, 0);
            soap_answer(
                &service,
                &action,
                &[("NewExternalIPAddress", external_ip.to_string())],
            )
        }
        "AddPortMapping" | "AddAnyPortMapping" => {
            let Some(internal) = internal else {
                note(402, port);
                return soap_fault(402, "Invalid Args");
            };
            if !internal.ip().is_loopback() {
                note(606, port);
                return soap_fault(606, "Action not authorized");
            }
            if let Some((code, words)) = rules.refuse {
                note(code, port);
                return soap_fault(code, words);
            }
            if rules.permanent_only && lease != 0 {
                note(725, port);
                return soap_fault(725, "OnlyPermanentLeasesSupported");
            }
            let mut chosen = port;
            if rules.conflict && !lock(table).contains_key(&internal) {
                if action == "AddPortMapping" {
                    note(718, port);
                    return soap_fault(718, "ConflictInMappingEntry");
                }
                chosen = port.wrapping_add(1);
            }
            let ext = {
                let mut t = lock(table);
                match t.get(&internal) {
                    Some(e) => Some(*e),
                    None => {
                        let e = match &rules.open {
                            Some(open) => open(internal),
                            None => Some(SocketAddrV4::new(external_ip, chosen)),
                        };
                        // A forward that cannot be at the port asked is
                        // the port held elsewhere, to `AddPortMapping`.
                        if let Some(opened) = e.filter(|e| {
                            action == "AddPortMapping" && rules.open.is_some() && e.port() != port
                        }) {
                            drop(t);
                            if let Some(close) = &rules.close {
                                close(internal);
                            }
                            note(718, opened.port());
                            return soap_fault(718, "ConflictInMappingEntry");
                        }
                        if let Some(e) = e {
                            t.insert(internal, e);
                        }
                        e
                    }
                }
            };
            let Some(ext) = ext else {
                note(728, port);
                return soap_fault(728, "NoPortMapsAvailable");
            };
            note(0, ext.port());
            if action == "AddAnyPortMapping" {
                soap_answer(
                    &service,
                    &action,
                    &[("NewReservedPort", ext.port().to_string())],
                )
            } else {
                soap_answer(&service, &action, &[])
            }
        }
        "DeletePortMapping" => {
            let mut t = lock(table);
            let found = t.iter().find(|(_, e)| e.port() == port).map(|(i, _)| *i);
            match found {
                Some(i) => {
                    t.remove(&i);
                    drop(t);
                    if let Some(close) = &rules.close {
                        close(i);
                    }
                    note(0, port);
                    soap_answer(&service, &action, &[])
                }
                None => {
                    note(714, port);
                    soap_fault(714, "NoSuchEntryInArray")
                }
            }
        }
        _ => {
            note(401, 0);
            soap_fault(401, "Invalid Action")
        }
    }
}
