//! **A stranger's client held to the server's limits** (ADR 0143, the
//! gaps' group 9) over loopback: connections from one address, a join
//! flood, an oversized frame, a frame flood and a datagram flood, each
//! refused, closed or dropped as `mercs_net::limits` says, and a client
//! within the limits untouched beside them. Every test binds
//! `127.0.0.1:0`.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mercs_net::identity::ServerCert;
use mercs_net::limits::Limits;
use mercs_net::transport::{Client, NetEvent, Server, TransportOptions};

fn server(limits: Limits) -> Server {
    let cert = ServerCert::generate().unwrap();
    let options = TransportOptions {
        limits,
        ..Default::default()
    };
    Server::bind("127.0.0.1:0".parse::<SocketAddr>().unwrap(), &cert, options).unwrap()
}

fn connect(s: &Server) -> std::io::Result<Client> {
    Client::connect(
        s.local_addr(),
        Some(s.fingerprint()),
        TransportOptions::default(),
    )
}

/// Every event the server reports for `for_`.
fn drain(s: &Server, for_: Duration) -> Vec<NetEvent> {
    let deadline = Instant::now() + for_;
    let mut out = Vec::new();
    while Instant::now() < deadline {
        if let Some(e) = s.wait(Duration::from_millis(20)) {
            out.push(e);
        }
    }
    out
}

/// The server's events until one matches `until` (kept, last), or `for_`
/// passes: what a test waits for, rather than a window it assumes is long
/// enough.
fn drain_until(s: &Server, for_: Duration, until: impl Fn(&NetEvent) -> bool) -> Vec<NetEvent> {
    let deadline = Instant::now() + for_;
    let mut out = Vec::new();
    while Instant::now() < deadline {
        if let Some(e) = s.wait(Duration::from_millis(20)) {
            let done = until(&e);
            out.push(e);
            if done {
                break;
            }
        }
    }
    out
}

/// The reason the client's connection closed, waiting up to `for_`.
fn closed(c: &Client, for_: Duration) -> Option<String> {
    let deadline = Instant::now() + for_;
    while Instant::now() < deadline {
        if let Some(NetEvent::Disconnected { reason, .. }) = c.wait(Duration::from_millis(50)) {
            return Some(reason);
        }
    }
    None
}

#[test]
fn one_address_holds_at_most_its_connections_and_a_place_freed_is_taken() {
    let s = server(Limits {
        max_per_address: 2,
        ..Limits::default()
    });
    let a = connect(&s).expect("the first");
    let _b = connect(&s).expect("the second");
    let refused = connect(&s);
    assert!(refused.is_err(), "a third from the same address is refused");
    assert_eq!(s.limit_stats().refused, 1);
    drop(a);
    // The server hears the first leave, then has a place again.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut again = None;
    while again.is_none() && Instant::now() < deadline {
        drain(&s, Duration::from_millis(200));
        again = connect(&s).ok();
    }
    assert!(again.is_some(), "a freed place is taken");
}

#[test]
fn a_join_flood_holds_its_address_off() {
    let s = server(Limits {
        joins_per_minute: 3,
        hold_off: Duration::from_secs(60),
        ..Limits::default()
    });
    for i in 0..3 {
        let c = connect(&s).unwrap_or_else(|e| panic!("join {i}: {e}"));
        drop(c);
    }
    assert!(connect(&s).is_err(), "the fourth join in a minute");
    assert!(connect(&s).is_err(), "and the address held off");
    let stats = s.limit_stats();
    assert_eq!(stats.refused, 2, "{stats:?}");
    assert_eq!(stats.held_off, 1, "{stats:?}");
}

#[test]
fn an_oversized_frame_closes_its_connection_and_holds_its_address_off() {
    let s = server(Limits {
        max_frame_in: 256,
        ..Limits::default()
    });
    let c = connect(&s).unwrap();
    // Within the limit: delivered.
    c.send_reliable(vec![7; 200]);
    let events = drain_until(&s, Duration::from_secs(5), |e| {
        matches!(e, NetEvent::Reliable { .. })
    });
    assert!(
        events
            .iter()
            .any(|e| matches!(e, NetEvent::Reliable { bytes, .. } if bytes.len() == 200)),
        "{events:?}"
    );
    c.send_reliable(vec![7; 2000]);
    let reason = closed(&c, Duration::from_secs(5)).expect("closed");
    assert!(reason.contains("a message too large"), "{reason}");
    assert_eq!(s.limit_stats().closed, 1);
    assert!(connect(&s).is_err(), "its address is held off");
}

#[test]
fn a_frame_flood_closes_its_connection() {
    let s = server(Limits {
        frames_per_second: 5.0,
        ..Limits::default()
    });
    let c = connect(&s).unwrap();
    for _ in 0..40 {
        c.send_reliable(vec![1; 8]);
    }
    let reason = closed(&c, Duration::from_secs(5)).expect("closed");
    assert!(reason.contains("too many messages"), "{reason}");
    // Everything the server passed on comes before its own word that the
    // connection ended.
    let events = drain_until(&s, Duration::from_secs(5), |e| {
        matches!(e, NetEvent::Disconnected { .. })
    });
    assert!(
        matches!(events.last(), Some(NetEvent::Disconnected { .. })),
        "the server saw it end: {events:?}"
    );
    let delivered = events
        .iter()
        .filter(|e| matches!(e, NetEvent::Reliable { .. }))
        .count();
    assert!(delivered <= 10, "{delivered} delivered: the burst at most");
    assert_eq!(s.limit_stats().closed, 1);
}

#[test]
fn datagrams_past_the_rate_are_dropped_and_a_flood_is_closed() {
    let s = server(Limits {
        datagrams_per_second: 20.0,
        datagram_flood: 400,
        ..Limits::default()
    });
    let polite = connect(&s).unwrap();
    let flooder = connect(&s).unwrap();
    // The flood, a datagram a time; the polite client sends ten slowly.
    for i in 0..600 {
        flooder.send_datagram(vec![2; 32]);
        if i % 60 == 0 {
            polite.send_datagram(vec![1; 32]);
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    let events = drain(&s, Duration::from_millis(500));
    let from = |byte: u8| {
        events
            .iter()
            .filter(|e| matches!(e, NetEvent::Datagram { bytes, .. } if bytes[0] == byte))
            .count()
    };
    assert_eq!(from(1), 10, "the polite client's datagrams all arrive");
    assert!(
        from(2) < 60,
        "{} of the flood arrive: the burst and the rate",
        from(2)
    );
    let stats = s.limit_stats();
    assert!(stats.datagrams_dropped > 400, "{stats:?}");
    let reason = closed(&flooder, Duration::from_secs(5)).expect("the flooder closed");
    assert!(reason.contains("too many packets"), "{reason}");
    assert!(
        closed(&polite, Duration::from_millis(300)).is_none(),
        "the polite client stays"
    );
}
