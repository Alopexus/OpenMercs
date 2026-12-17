//! The transport over loopback, clear and through the link conditioner.
//! Every test binds `127.0.0.1:0`.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mercs_net::conditioner::LinkSpec;
use mercs_net::identity::{Identity, ServerCert, verify_proof};
use mercs_net::limits::Limits;
use mercs_net::msg::{ClientHello, ClientReliable, PROTOCOL_VERSION};
use mercs_net::transport::{Client, ConnId, NetEvent, Server, TransportOptions};

fn loopback() -> SocketAddr {
    "127.0.0.1:0".parse().unwrap()
}

fn server(link: &str) -> (Server, ServerCert) {
    server_with(link, Limits::default())
}

fn server_with(link: &str, limits: Limits) -> (Server, ServerCert) {
    let cert = ServerCert::generate().unwrap();
    let options = TransportOptions {
        link: link.parse().unwrap(),
        limits,
        ..Default::default()
    };
    (Server::bind(loopback(), &cert, options).unwrap(), cert)
}

fn connect(s: &Server, link: &str) -> Client {
    let options = TransportOptions {
        link: link.parse().unwrap(),
        ..Default::default()
    };
    Client::connect(s.local_addr(), Some(s.fingerprint()), options).unwrap()
}

/// Wait for the server's `Connected` event.
fn accepted(s: &Server) -> (ConnId, [u8; 32]) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(NetEvent::Connected {
            conn,
            keying_material,
        }) = s.wait(Duration::from_millis(100))
        {
            return (conn, keying_material);
        }
    }
    panic!("no connection reached the server");
}

#[test]
fn datagrams_and_frames_cross_both_ways_and_the_identity_proof_verifies() {
    let (s, _) = server("");
    let c = connect(&s, "");
    let (conn, server_ekm) = accepted(&s);
    assert_eq!(
        server_ekm,
        c.keying_material(),
        "both ends export the same secret"
    );

    // The hello with a proof signed over the connection's secret.
    let me = Identity::generate().unwrap();
    let hello = ClientReliable::Hello(Box::new(ClientHello {
        protocol: PROTOCOL_VERSION,
        build: "test".into(),
        addons: [0; 32],
        prj_hash: [1; 32],
        display_name: "Pilot".into(),
        mech: String::new(),
        public_key: me.public_key(),
        proof: me.prove(&c.keying_material()),
        password: [0; 32],
        design: None,
    }));
    c.send_reliable(hello.encode());
    c.send_datagram(b"up".to_vec());
    let mut got_hello = false;
    let mut got_datagram = false;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !(got_hello && got_datagram) && Instant::now() < deadline {
        match s.wait(Duration::from_millis(100)) {
            Some(NetEvent::Reliable { conn: k, bytes }) => {
                assert_eq!(k, conn);
                let ClientReliable::Hello(h) = ClientReliable::decode(&bytes).unwrap() else {
                    panic!("not a hello")
                };
                assert!(verify_proof(&h.public_key, &server_ekm, &h.proof));
                got_hello = true;
            }
            Some(NetEvent::Datagram { conn: k, bytes }) => {
                assert_eq!((k, bytes.as_slice()), (conn, &b"up"[..]));
                got_datagram = true;
            }
            _ => {}
        }
    }
    assert!(got_hello && got_datagram);

    s.send_reliable(conn, b"down frame".to_vec());
    s.send_datagram(conn, b"down".to_vec());
    let mut got = (false, false);
    let deadline = Instant::now() + Duration::from_secs(5);
    while got != (true, true) && Instant::now() < deadline {
        match c.wait(Duration::from_millis(100)) {
            Some(NetEvent::Reliable { bytes, .. }) => {
                assert_eq!(bytes, b"down frame");
                got.0 = true;
            }
            Some(NetEvent::Datagram { bytes, .. }) => {
                assert_eq!(bytes, b"down");
                got.1 = true;
            }
            _ => {}
        }
    }
    assert_eq!(got, (true, true));
    let stats = c.stats().unwrap();
    assert!(stats.max_datagram.unwrap() >= 1000, "{stats:?}");
}

#[test]
fn a_client_pinned_to_another_certificate_is_refused() {
    let (s, _) = server("");
    let other = ServerCert::generate().unwrap();
    let r = Client::connect(
        s.local_addr(),
        Some(other.fingerprint()),
        TransportOptions::default(),
    );
    assert!(
        r.is_err(),
        "connected to a server whose certificate is not the pinned one"
    );
    // Unpinned connects (a typed-in address), and the right pin connects.
    assert!(Client::connect(s.local_addr(), None, TransportOptions::default()).is_ok());
    assert!(
        Client::connect(
            s.local_addr(),
            Some(s.fingerprint()),
            TransportOptions::default()
        )
        .is_ok()
    );
}

/// Echo `n` datagrams at 60 a second from the client and time each round
/// trip; the server echoes on its own thread.
fn echo_rtts(s: &Server, c: &Client, conn: ConnId, n: u32) -> Vec<Option<Duration>> {
    let mut sent_at = Vec::new();
    let mut rtts = vec![None; n as usize];
    let start = Instant::now();
    let gap = Duration::from_micros(16_667);
    let mut next = 0u32;
    let end = start + gap * n + Duration::from_secs(2);
    while Instant::now() < end {
        let now = Instant::now();
        if next < n && now >= start + gap * next {
            sent_at.push(now);
            c.send_datagram(next.to_le_bytes().to_vec());
            next += 1;
        }
        while let Some(e) = s.poll() {
            if let NetEvent::Datagram { conn: k, bytes } = e {
                s.send_datagram(k, bytes);
            }
        }
        while let Some(e) = c.poll() {
            if let NetEvent::Datagram { bytes, .. } = e {
                let i = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
                if rtts[i].is_none() {
                    rtts[i] = Some(sent_at[i].elapsed());
                }
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    let _ = conn;
    rtts
}

/// The conditioner on the client's socket alone: `latency=40ms` each way
/// adds 80 ms to every round trip, and `loss=10%` each way loses about
/// 19 % of echoes (1 - 0.9 squared). Real time, so the bounds are wide.
#[test]
fn the_conditioner_delivers_its_latency_and_loss_through_quic() {
    let (s, _) = server("");
    let c = connect(&s, "latency=40ms,loss=10%,seed=5");
    let (conn, _) = accepted(&s);
    let rtts = echo_rtts(&s, &c, conn, 600);
    let got: Vec<f64> = rtts
        .iter()
        .flatten()
        .map(|d| d.as_secs_f64() * 1e3)
        .collect();
    let delivered = got.len() as f64 / rtts.len() as f64;
    let mut sorted = got.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let lo = sorted[0];
    println!("conditioned echo: delivered {delivered:.3}, min {lo:.1} ms, median {median:.1} ms");
    assert!((0.74..0.88).contains(&delivered), "delivered {delivered}");
    assert!(lo >= 80.0, "min {lo}");
    assert!(median < 100.0, "median {median}");
    let (sent, recv) = (c.socket_counters()[0], c.socket_counters()[2]);
    assert!(sent > 0 && recv > 0);
}

/// Reliable frames all arrive, in order, through 10 % loss each way.
#[test]
fn reliable_frames_survive_loss_in_order() {
    // 300 frames at once is past what a client may send (ADR 0143): a
    // server whose limit allows them.
    let (s, _) = server_with(
        "loss=10%,seed=1",
        Limits {
            frames_per_second: 1e6,
            ..Limits::default()
        },
    );
    let c = connect(&s, "loss=10%,seed=2");
    let (conn, _) = accepted(&s);
    for i in 0..300u32 {
        c.send_reliable(i.to_le_bytes().to_vec());
        s.send_reliable(conn, (1000 + i).to_le_bytes().to_vec());
    }
    let mut at_server = Vec::new();
    let mut at_client = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(20);
    while (at_server.len() < 300 || at_client.len() < 300) && Instant::now() < deadline {
        while let Some(e) = s.poll() {
            if let NetEvent::Reliable { bytes, .. } = e {
                at_server.push(u32::from_le_bytes(bytes.try_into().unwrap()));
            }
        }
        while let Some(e) = c.poll() {
            if let NetEvent::Reliable { bytes, .. } = e {
                at_client.push(u32::from_le_bytes(bytes.try_into().unwrap()));
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(at_server, (0..300).collect::<Vec<_>>());
    assert_eq!(at_client, (1000..1300).collect::<Vec<_>>());
}

/// A frame and a datagram sent the moment `Client::connect` returns
/// arrive: the client's connection is registered before `connect` returns,
/// so the command loop never meets a send for a connection it does not
/// know yet (the race behind `limits.rs`'s intermittent failures). Many
/// clients at once, each on its own thread, so the transport threads are
/// pre-empted the way a loaded machine pre-empts them.
#[test]
fn a_frame_sent_the_moment_connect_returns_arrives() {
    const CLIENTS: u8 = 24;
    for round in 0..3 {
        let (s, _) = server("");
        let addr = s.local_addr();
        let fingerprint = s.fingerprint();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(usize::from(CLIENTS)));
        let threads: Vec<_> = (0..CLIENTS)
            .map(|i| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    let c = Client::connect(addr, Some(fingerprint), TransportOptions::default())
                        .unwrap();
                    c.send_reliable(vec![i]);
                    c
                })
            })
            .collect();
        let clients: Vec<Client> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        let mut got = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while got.len() < usize::from(CLIENTS) && Instant::now() < deadline {
            if let Some(NetEvent::Reliable { bytes, .. }) = s.wait(Duration::from_millis(50)) {
                got.push(bytes[0]);
            }
        }
        got.sort_unstable();
        assert_eq!(got, (0..CLIENTS).collect::<Vec<_>>(), "round {round}");
        // Each client's drop waits for its endpoint to go idle: all at once.
        std::thread::scope(|scope| {
            for c in clients {
                scope.spawn(move || drop(c));
            }
        });
    }
}

#[test]
fn a_dropped_client_is_reported_disconnected() {
    let (s, _) = server("");
    let c = connect(&s, "");
    let (conn, _) = accepted(&s);
    c.disconnect("bye");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = false;
    while !seen && Instant::now() < deadline {
        if let Some(NetEvent::Disconnected { conn: k, reason }) = s.wait(Duration::from_millis(100))
        {
            assert_eq!(k, conn);
            assert!(reason.contains("bye") || !reason.is_empty());
            seen = true;
        }
    }
    assert!(seen);
    let _ = LinkSpec::default();
}

/// The same conditioned socket under a plain datagram protocol (the
/// spike's netcode-style alternative uses it so): `latency=30ms` and
/// `loss=10%` on the sender alone, so one-way 30 ms and 10 % lost.
#[test]
fn the_conditioner_wraps_a_plain_datagram_socket_too() {
    use mercs_net::transport::ConditionedSocket;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let a = ConditionedSocket::new(
            std::net::UdpSocket::bind(loopback()).unwrap(),
            "latency=30ms,loss=10%,seed=4".parse().unwrap(),
        )
        .unwrap();
        let b = ConditionedSocket::new(
            std::net::UdpSocket::bind(loopback()).unwrap(),
            LinkSpec::default(),
        )
        .unwrap();
        use quinn::AsyncUdpSocket;
        let to = b.local_addr().unwrap();
        let n = 1000u32;
        let start = Instant::now();
        let recv = async {
            let mut got = Vec::new();
            let mut buf = [0u8; 64];
            let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
            while let Ok(Ok((len, _))) =
                tokio::time::timeout_at(deadline, b.recv_from(&mut buf)).await
            {
                let i = u32::from_le_bytes(buf[..4].try_into().unwrap());
                let sent = start + Duration::from_millis(u64::from(i));
                got.push((i, Instant::now().saturating_duration_since(sent)));
                assert_eq!(len, 4);
            }
            got
        };
        let sender = a.clone();
        let send = tokio::spawn(async move {
            for i in 0..n {
                tokio::time::sleep_until((start + Duration::from_millis(u64::from(i))).into())
                    .await;
                sender.send_to(&i.to_le_bytes(), to).await.unwrap();
            }
        });
        let got = recv.await;
        send.await.unwrap();
        let delivered = got.len() as f64 / f64::from(n);
        let mut ms: Vec<f64> = got.iter().map(|(_, d)| d.as_secs_f64() * 1e3).collect();
        ms.sort_by(f64::total_cmp);
        let median = ms[ms.len() / 2];
        println!("plain socket: delivered {delivered:.3}, median one-way {median:.1} ms");
        assert!((0.86..0.94).contains(&delivered), "{delivered}");
        assert!((29.0..40.0).contains(&median), "{median}");
        assert!(ms[0] >= 29.0, "{}", ms[0]);
        let (up, _) = a.conditioner_stats().unwrap();
        assert_eq!(up.offered, u64::from(n));
        assert_eq!(up.offered - up.lost, got.len() as u64);
    });
}

/// **The game port shared** (ADR 0160): a STUN query and a punch leave
/// from the server's own port while a client plays on it, the STUN answer
/// is taken aside before quinn sees it, and the game goes on; clear and
/// through the conditioner.
#[test]
fn stun_and_punches_share_the_game_port_with_quic() {
    use mercs_net::stun::{self, Datagrams as _};
    for link in ["", "latency=20ms,loss=0%"] {
        let (s, _) = server(link);
        let c = connect(&s, "");
        let (conn, _) = accepted(&s);
        let stun_server = stun::StandIn::start(loopback()).unwrap();
        let side = s.side();
        assert_eq!(side.local_addr(), s.local_addr());
        let options = stun::QueryOptions {
            waits: vec![Duration::from_millis(500); 4],
        };
        let mapped = stun::query(&side, stun_server.addr(), &options).unwrap();
        assert_eq!(
            mapped,
            s.local_addr(),
            "{link:?}: the game port's own address"
        );
        // A punch from the game port.
        let peer = std::net::UdpSocket::bind(loopback()).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        side.send_to(&[0u8; 8], peer.local_addr().unwrap()).unwrap();
        let mut buf = [0u8; 64];
        let (n, from) = peer.recv_from(&mut buf).unwrap();
        assert_eq!(
            (n, from),
            (8, s.local_addr()),
            "{link:?}: from the game port"
        );
        // The game still crosses both ways.
        c.send_datagram(b"after".to_vec());
        s.send_datagram(conn, b"back".to_vec());
        let mut got = (false, false);
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && got != (true, true) {
            if let Some(NetEvent::Datagram { bytes, .. }) = s.wait(Duration::from_millis(20)) {
                got.0 |= bytes == b"after";
            }
            if let Some(NetEvent::Datagram { bytes, .. }) = c.poll() {
                got.1 |= bytes == b"back";
            }
        }
        assert_eq!(got, (true, true), "{link:?}");
    }
}
