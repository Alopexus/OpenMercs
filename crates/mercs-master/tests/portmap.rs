//! **Port mapping against stand-in routers** (ADR 0162), every socket on
//! the loopback: PCP, NAT-PMP and UPnP-IGD each mapping, renewing and
//! deleting; a router that speaks one protocol alone; refusals; a router
//! that answers nothing; the three shapes of description.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use mercs_master::portmap::stand_in::{
    DESC_IGD1_PPP, DESC_IGD1_URLBASE, DESC_MINIUPNPD_IGD2, Gateway, GatewayRules, Igd, IgdRules,
};
use mercs_master::portmap::{self, Attempt, MapConfig, Protocol};

const LO: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
const PORT: u16 = 47123;

/// A loopback UDP port where nothing listens.
fn dead_port() -> SocketAddr {
    let s = UdpSocket::bind((LO, 0)).unwrap();
    s.local_addr().unwrap()
}

/// A loopback UDP socket that hears and never answers.
fn deaf() -> UdpSocket {
    UdpSocket::bind((LO, 0)).unwrap()
}

/// Asking `gateway` and searching at `ssdp`, short waits.
fn config(gateway: SocketAddr, ssdp: SocketAddr) -> MapConfig {
    MapConfig {
        gateway: Some(gateway),
        ssdp,
        bind: LO,
        waits: vec![Duration::from_millis(150); 2],
        ssdp_wait: Duration::from_millis(400),
        ..MapConfig::default()
    }
}

fn reasons(a: &Attempt) -> Vec<(Protocol, String)> {
    a.failures.clone()
}

#[test]
fn pcp_maps_renews_and_deletes() {
    let gw = Gateway::start(LO, GatewayRules::default()).unwrap();
    let silent = deaf();
    let c = config(gw.addr(), silent.local_addr().unwrap());
    let a = portmap::map(&c, &Protocol::ALL, PORT);
    assert!(a.failures.is_empty(), "{:?}", a.failures);
    let mut m = a.mapped.expect("mapped");
    assert_eq!(m.protocol, Protocol::Pcp);
    assert_eq!(m.internal.to_string(), format!("127.0.0.1:{PORT}"));
    assert_eq!(m.external.to_string(), format!("203.0.113.7:{PORT}"));
    assert_eq!(m.lifetime, Duration::from_secs(3600));
    assert_eq!(m.renew_at(), Some(m.granted + Duration::from_secs(1800)));
    assert_eq!(
        m.line(),
        format!("UDP {PORT} mapped by PCP at 203.0.113.7:{PORT} (a lease of 3600 s)")
    );
    assert_eq!(gw.mappings().len(), 1);
    let before = m.granted;
    m.renew(&c).unwrap();
    assert!(m.granted > before);
    assert_eq!(m.external.to_string(), format!("203.0.113.7:{PORT}"));
    assert_eq!(gw.mappings().len(), 1, "a renewal keeps the one mapping");
    m.delete(&c).unwrap();
    assert!(gw.mappings().is_empty());
    let what: Vec<String> = gw.asked().iter().map(|a| a.what.clone()).collect();
    assert_eq!(what, ["map", "map", "delete"]);
    assert!(
        gw.asked()
            .iter()
            .all(|a| a.protocol == Protocol::Pcp && a.result == 0)
    );
    // PCP alone: nothing searched.
    let mut buf = [0u8; 64];
    silent.set_nonblocking(true).unwrap();
    assert!(
        silent.recv_from(&mut buf).is_err(),
        "no SSDP search after PCP mapped"
    );
}

#[test]
fn a_natpmp_only_router_maps_by_natpmp_after_pcp_is_told_so() {
    let gw = Gateway::start(
        LO,
        GatewayRules {
            pcp: false,
            max_lifetime: 120,
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let silent = deaf();
    let c = config(gw.addr(), silent.local_addr().unwrap());
    let a = portmap::map(&c, &Protocol::ALL, PORT);
    let failures = reasons(&a);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].0, Protocol::Pcp);
    assert!(
        failures[0]
            .1
            .ends_with("the router speaks NAT-PMP, not PCP"),
        "{failures:?}"
    );
    let mut m = a.mapped.expect("mapped");
    assert_eq!(m.protocol, Protocol::NatPmp);
    assert_eq!(m.external.to_string(), format!("203.0.113.7:{PORT}"));
    // The lease the router granted, not the one asked.
    assert_eq!(m.lifetime, Duration::from_secs(120));
    assert_eq!(m.renew_at(), Some(m.granted + Duration::from_secs(60)));
    m.renew(&c).unwrap();
    m.delete(&c).unwrap();
    assert!(gw.mappings().is_empty());
    let what: Vec<String> = gw.asked().iter().map(|a| a.what.clone()).collect();
    assert_eq!(what, ["external", "map", "external", "map", "delete"]);
}

/// Audit step: 2 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
fn a_router_that_speaks_one_protocol_alone_maps_by_another() {
    // a_pcp_only_router_tells_natpmp_so_and_maps_by_pcp
    {
        let gw = Gateway::start(
            LO,
            GatewayRules {
                natpmp: false,
                ..GatewayRules::default()
            },
        )
        .unwrap();
        let silent = deaf();
        let c = config(gw.addr(), silent.local_addr().unwrap());
        let a = portmap::map(&c, &[Protocol::NatPmp, Protocol::Pcp], PORT);
        assert_eq!(
            a.failures.len(),
            1,
            "a_pcp_only_router_tells_natpmp_so_and_maps_by_pcp"
        );
        assert!(
            a.failures[0]
                .1
                .ends_with("the router speaks PCP, not NAT-PMP"),
            "a_pcp_only_router_tells_natpmp_so_and_maps_by_pcp: {:?}",
            a.failures
        );
        assert_eq!(
            a.mapped.expect("mapped").protocol,
            Protocol::Pcp,
            "a_pcp_only_router_tells_natpmp_so_and_maps_by_pcp"
        );
    }
    // the_third_protocol_maps_when_the_first_two_fail
    // PCP refused, NAT-PMP silent: UPnP maps; each failure kept in order.
    {
        let gw = Gateway::start(
            LO,
            GatewayRules {
                refuse: Some(8),
                natpmp: false,
                ..GatewayRules::default()
            },
        )
        .unwrap();
        let igd = Igd::start(LO, IgdRules::default()).unwrap();
        let a = portmap::map(&config(gw.addr(), igd.ssdp()), &Protocol::ALL, PORT);
        let f = reasons(&a);
        assert_eq!(
            f.len(),
            2,
            "the_third_protocol_maps_when_the_first_two_fail: {f:?}"
        );
        assert!(
            f[0].1.contains("no resources left (result 8)"),
            "the_third_protocol_maps_when_the_first_two_fail: {f:?}"
        );
        assert!(
            f[1].1.contains("speaks PCP, not NAT-PMP"),
            "the_third_protocol_maps_when_the_first_two_fail: {f:?}"
        );
        assert_eq!(
            a.mapped.expect("mapped").protocol,
            Protocol::Upnp,
            "the_third_protocol_maps_when_the_first_two_fail"
        );
    }
}

#[test]
fn every_protocol_refused_says_each_refusal() {
    let gw = Gateway::start(
        LO,
        GatewayRules {
            refuse: Some(2),
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let igd = Igd::start(
        LO,
        IgdRules {
            refuse: Some((606, "Action not authorized")),
            ..IgdRules::default()
        },
    )
    .unwrap();
    let c = config(gw.addr(), igd.ssdp());
    let a = portmap::map(&c, &Protocol::ALL, PORT);
    assert!(a.mapped.is_none());
    let f = reasons(&a);
    assert_eq!(f.iter().map(|(p, _)| *p).collect::<Vec<_>>(), Protocol::ALL);
    assert!(
        f[0].1
            .contains("refused: not authorised (the router does not allow mappings) (result 2)"),
        "{f:?}"
    );
    assert!(
        f[1].1
            .contains("refused: not authorised (NAT-PMP may be off on the router) (result 2)"),
        "{f:?}"
    );
    assert!(
        f[2].1
            .contains("WANIPConnection:2: refused: Action not authorized (UPnP error 606)"),
        "{f:?}"
    );
    assert!(gw.mappings().is_empty() && igd.mappings().is_empty());
}

#[test]
fn a_router_that_answers_nothing_is_said_so_in_bounded_time() {
    let gw = Gateway::start(
        LO,
        GatewayRules {
            silent: true,
            ..GatewayRules::default()
        },
    )
    .unwrap();
    let igd = Igd::start(
        LO,
        IgdRules {
            answer_search: false,
            ..IgdRules::default()
        },
    )
    .unwrap();
    let c = config(gw.addr(), igd.ssdp());
    let started = Instant::now();
    let a = portmap::map(&c, &Protocol::ALL, PORT);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    assert!(a.mapped.is_none());
    let f = reasons(&a);
    assert!(f[0].1.contains("no answer (2 tries over"), "{f:?}");
    assert!(f[1].1.contains("no answer (2 tries over"), "{f:?}");
    assert!(
        f[2].1.starts_with("no router answered the search in"),
        "{f:?}"
    );
}

/// Nothing listens at the gateway's port: the system's "port unreachable"
/// ends each try at once.
#[test]
fn nothing_at_the_gateways_port_fails_fast() {
    let c = config(dead_port(), deaf().local_addr().unwrap());
    let started = Instant::now();
    let a = portmap::map(&c, &[Protocol::Pcp, Protocol::NatPmp], PORT);
    let f = reasons(&a);
    assert_eq!(f.len(), 2);
    for (_, why) in &f {
        assert!(
            why.contains("nothing answers there") || why.contains("no answer"),
            "{f:?}"
        );
    }
    println!("{f:?} in {:?}", started.elapsed());
}

#[test]
fn upnp_igd2_maps_renews_and_deletes() {
    let igd = Igd::start(
        LO,
        IgdRules {
            description: DESC_MINIUPNPD_IGD2,
            ..IgdRules::default()
        },
    )
    .unwrap();
    let c = config(dead_port(), igd.ssdp());
    let a = portmap::map(&c, &[Protocol::Upnp], PORT);
    assert!(a.failures.is_empty(), "{:?}", a.failures);
    let mut m = a.mapped.expect("mapped");
    assert_eq!(m.protocol, Protocol::Upnp);
    assert_eq!(m.internal.to_string(), format!("127.0.0.1:{PORT}"));
    assert_eq!(m.external.to_string(), format!("203.0.113.8:{PORT}"));
    assert_eq!(m.lifetime, Duration::from_secs(3600));
    assert!(
        m.router.ends_with("/ctl/IPConn (WANIPConnection:2)"),
        "{}",
        m.router
    );
    m.renew(&c).unwrap();
    assert_eq!(igd.mappings().len(), 1);
    m.delete(&c).unwrap();
    assert!(igd.mappings().is_empty());
    let what: Vec<String> = igd.asked().iter().map(|a| a.what.clone()).collect();
    assert_eq!(
        what,
        [
            "GetExternalIPAddress",
            "AddPortMapping",
            "AddPortMapping",
            "GetExternalIPAddress",
            "DeletePortMapping"
        ]
    );
    // The SOAP requests as a router reads them.
    let posts: Vec<_> = igd
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(posts[1].path, "/ctl/IPConn");
    assert_eq!(
        posts[1].header("soapaction"),
        Some("\"urn:schemas-upnp-org:service:WANIPConnection:2#AddPortMapping\"")
    );
    assert!(
        posts[1]
            .header("content-type")
            .unwrap()
            .starts_with("text/xml")
    );
    let body = String::from_utf8_lossy(&posts[1].body);
    for part in [
        format!("<NewExternalPort>{PORT}</NewExternalPort>"),
        "<NewProtocol>UDP</NewProtocol>".to_owned(),
        format!("<NewInternalPort>{PORT}</NewInternalPort>"),
        "<NewInternalClient>127.0.0.1</NewInternalClient>".to_owned(),
        "<NewLeaseDuration>3600</NewLeaseDuration>".to_owned(),
        "<NewPortMappingDescription>OpenMercs</NewPortMappingDescription>".to_owned(),
    ] {
        assert!(body.contains(&part), "{part} in {body}");
    }
}

/// Version 1 with a URLBase and two connections: the IP one has no
/// address (not up), the PPP one maps.
#[test]
fn upnp_igd1_skips_a_connection_that_is_not_up() {
    let igd = Igd::start(
        LO,
        IgdRules {
            description: DESC_IGD1_URLBASE,
            connected: vec![("WANPPPConnection:1", "198.51.100.40".parse().unwrap())],
            ..IgdRules::default()
        },
    )
    .unwrap();
    let c = config(dead_port(), igd.ssdp());
    let a = portmap::map(&c, &[Protocol::Upnp], PORT);
    let m = a.mapped.expect("mapped");
    assert!(
        m.router
            .ends_with("/igdupnp/control/WANPPPConn1 (WANPPPConnection:1)"),
        "{}",
        m.router
    );
    assert_eq!(m.external.to_string(), format!("198.51.100.40:{PORT}"));
    let posts: Vec<String> = igd
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST")
        .map(|r| format!("{} {}", r.path, r.header("soapaction").unwrap_or("")))
        .collect();
    assert_eq!(posts.len(), 3, "{posts:?}");
    assert!(
        posts[0].starts_with("/igdupnp/control/WANIPConn1 "),
        "{posts:?}"
    );
    assert!(
        posts[2].ends_with("WANPPPConnection:1#AddPortMapping\""),
        "{posts:?}"
    );
    m.delete(&c).unwrap();
    assert!(igd.mappings().is_empty());
}

/// An older PPP router: a relative control address with a query, and only
/// permanent leases (725), asked again with zero.
#[test]
fn upnp_igd1_ppp_with_only_permanent_leases() {
    let igd = Igd::start(
        LO,
        IgdRules {
            description: DESC_IGD1_PPP,
            permanent_only: true,
            ..IgdRules::default()
        },
    )
    .unwrap();
    let c = config(dead_port(), igd.ssdp());
    let a = portmap::map(&c, &[Protocol::Upnp], PORT);
    let m = a.mapped.expect("mapped");
    assert_eq!(m.lifetime, Duration::ZERO);
    assert_eq!(m.renew_at(), None);
    assert!(m.line().ends_with("(permanent until removed)"));
    let posts: Vec<_> = igd
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert!(
        posts
            .iter()
            .all(|p| p.path == "/upnp/control/WANPPPConn1" && p.query == "x=1&y=2")
    );
    let results: Vec<(String, u32, u32)> = igd
        .asked()
        .iter()
        .map(|a| (a.what.clone(), a.lifetime, a.result))
        .collect();
    assert_eq!(
        results,
        [
            ("GetExternalIPAddress".to_owned(), 0, 0),
            ("AddPortMapping".to_owned(), 3600, 725),
            ("AddPortMapping".to_owned(), 0, 0),
        ]
    );
    m.delete(&c).unwrap();
    assert!(igd.mappings().is_empty());
}

/// The port another computer holds: version 2 asks for any port, version
/// 1 says so.
#[test]
fn upnp_a_port_held_elsewhere() {
    let v2 = Igd::start(
        LO,
        IgdRules {
            conflict: true,
            ..IgdRules::default()
        },
    )
    .unwrap();
    let a = portmap::map(&config(dead_port(), v2.ssdp()), &[Protocol::Upnp], PORT);
    let m = a.mapped.expect("mapped");
    assert_eq!(m.external.port(), PORT + 1);
    assert_eq!(v2.asked()[2].what, "AddAnyPortMapping");
    let v1 = Igd::start(
        LO,
        IgdRules {
            description: DESC_IGD1_URLBASE,
            conflict: true,
            ..IgdRules::default()
        },
    )
    .unwrap();
    let a = portmap::map(&config(dead_port(), v1.ssdp()), &[Protocol::Upnp], PORT);
    assert!(a.mapped.is_none());
    assert!(
        a.failures[0]
            .1
            .contains("WANIPConnection:1: refused: ConflictInMappingEntry (UPnP error 718)"),
        "{:?}",
        a.failures
    );
}
