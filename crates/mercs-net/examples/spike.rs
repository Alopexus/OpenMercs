//! The transport spike (ADR 0112): QUIC through `quinn` against a minimal
//! `netcode.io`-style UDP protocol, on loopback, clear and through the link
//! conditioner.
//!
//! ```text
//! cargo run --release -p mercs-net --example spike [-- --quick]
//! ```
//!
//! Prints a Markdown report. Both transports run on the same conditioned
//! socket ([`ConditionedSocket`]) and a tokio thread each, so the
//! difference measured is the protocol's.
//!
//! **The alternative** is what `netcode.io` plus a `reliable.io`-style ack
//! header puts on the wire: a prefix byte, a variable-length sequence
//! number, an ack (16 bits) and ack bitfield (32 bits), the payload sealed
//! with ChaCha20-Poly1305 and its 16-byte tag. Its handshake has the same
//! packets and sizes as netcode's (a 1,078-byte request, a challenge and a
//! response of 308, then a keep-alive), without the connect token's crypto.
//! It has no congestion control and no reliable channel: it is the floor a
//! hand-written protocol starts from, not a finished one.

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mercs_net::conditioner::LinkSpec;
use mercs_net::identity::ServerCert;
use mercs_net::transport::{
    Client, ConditionedSocket, Congestion, ConnId, NetEvent, Server, SocketCounters,
    TransportOptions,
};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use tokio::sync::mpsc as amp;

// ---------------------------------------------------------------- clocks

fn epoch() -> Instant {
    static E: OnceLock<Instant> = OnceLock::new();
    *E.get_or_init(Instant::now)
}

fn now_us() -> u64 {
    epoch().elapsed().as_micros() as u64
}

/// This process's CPU time (all threads).
fn process_cpu() -> Duration {
    #[cfg(windows)]
    {
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "(Get-Process -Id {}).TotalProcessorTime.TotalMilliseconds",
                    std::process::id()
                ),
            ])
            .output()
            .expect("powershell");
        let text = String::from_utf8_lossy(&out.stdout);
        let ms: f64 = text
            .trim()
            .replace(',', ".")
            .parse()
            .unwrap_or_else(|_| panic!("process CPU time unreadable: {text:?}"));
        Duration::from_secs_f64(ms / 1e3)
    }
    #[cfg(not(windows))]
    {
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
        let f: Vec<&str> = stat
            .rsplit(')')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        let ticks = f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
            + f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        Duration::from_secs_f64(ticks as f64 / 100.0)
    }
}

// ---------------------------------------------------------------- one API

/// What the harness needs of a transport, server and client.
trait ServerSide {
    fn send(&self, conn: u64, bytes: Vec<u8>);
    fn poll(&self) -> Option<(u64, Vec<u8>)>;
    /// Wait for the first client; its id.
    fn accept(&self) -> u64;
    fn counters(&self) -> [u64; 4];
}

trait ClientSide {
    fn send(&self, bytes: Vec<u8>);
    fn poll(&self) -> Option<Vec<u8>>;
    fn counters(&self) -> [u64; 4];
    fn connect_time(&self) -> Duration;
    fn note(&self) -> String {
        String::new()
    }
}

impl ServerSide for Server {
    fn send(&self, conn: u64, bytes: Vec<u8>) {
        self.send_datagram(ConnId(conn), bytes);
    }
    fn poll(&self) -> Option<(u64, Vec<u8>)> {
        loop {
            match Server::poll(self)? {
                NetEvent::Datagram { conn, bytes } => return Some((conn.0, bytes)),
                _ => continue,
            }
        }
    }
    fn accept(&self) -> u64 {
        loop {
            if let Some(NetEvent::Connected { conn, .. }) = self.wait(Duration::from_secs(5)) {
                return conn.0;
            }
        }
    }
    fn counters(&self) -> [u64; 4] {
        self.socket_counters()
    }
}

impl ClientSide for Client {
    fn send(&self, bytes: Vec<u8>) {
        self.send_datagram(bytes);
    }
    fn poll(&self) -> Option<Vec<u8>> {
        loop {
            match Client::poll(self)? {
                NetEvent::Datagram { bytes, .. } => return Some(bytes),
                _ => continue,
            }
        }
    }
    fn counters(&self) -> [u64; 4] {
        self.socket_counters()
    }
    fn connect_time(&self) -> Duration {
        Client::connect_time(self)
    }
    fn note(&self) -> String {
        let s = self.stats().unwrap_or_default();
        format!(
            "cwnd {} B, congestion events {}, lost packets {}, rtt {:.1} ms",
            s.cwnd,
            s.congestion_events,
            s.lost_packets,
            s.rtt.as_secs_f64() * 1e3
        )
    }
}

// ---------------------------------------------------------------- the alternative

mod alt {
    use super::*;

    const KEY: [u8; 32] = [0x42; 32];
    const PROTOCOL_ID: u64 = 0x6d65_7263_735f_6e65;
    const REQUEST: u8 = 0;
    const CHALLENGE: u8 = 2;
    const RESPONSE: u8 = 3;
    const KEEPALIVE: u8 = 4;
    const PAYLOAD: u8 = 5;

    /// Received sequence numbers, for the ack and its bitfield.
    #[derive(Default)]
    struct Acks {
        highest: Option<u64>,
        bits: u32,
    }

    impl Acks {
        fn received(&mut self, seq: u64) {
            match self.highest {
                None => self.highest = Some(seq),
                Some(h) if seq > h => {
                    let shift = seq - h;
                    self.bits = if shift >= 32 {
                        0
                    } else {
                        (self.bits << shift) | (1 << (shift - 1))
                    };
                    self.highest = Some(seq);
                }
                Some(h) if seq < h && h - seq <= 32 => self.bits |= 1 << (h - seq - 1),
                _ => {}
            }
        }
    }

    struct Peer {
        send_seq: u64,
        acks: Acks,
    }

    fn key() -> LessSafeKey {
        LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &KEY).expect("key"))
    }

    fn nonce(seq: u64) -> Nonce {
        let mut n = [0u8; 12];
        n[4..].copy_from_slice(&seq.to_le_bytes());
        Nonce::assume_unique_for_key(n)
    }

    /// prefix | sequence (1-8 bytes) | ack u16 | ack bits u32 | sealed payload | tag
    fn seal(k: &LessSafeKey, kind: u8, peer: &mut Peer, payload: &[u8]) -> Vec<u8> {
        peer.send_seq += 1;
        let seq = peer.send_seq;
        let seq_bytes = (8 - seq.leading_zeros() as usize / 8).max(1);
        let mut out = Vec::with_capacity(1 + seq_bytes + 6 + payload.len() + 16);
        out.push(kind | (seq_bytes as u8) << 4);
        out.extend_from_slice(&seq.to_le_bytes()[..seq_bytes]);
        let ack = peer.acks.highest.unwrap_or(0) as u16;
        out.extend_from_slice(&ack.to_le_bytes());
        out.extend_from_slice(&peer.acks.bits.to_le_bytes());
        let header_len = out.len();
        out.extend_from_slice(payload);
        let mut aad = [0u8; 9];
        aad[..8].copy_from_slice(&PROTOCOL_ID.to_le_bytes());
        aad[8] = out[0];
        let tag = k
            .seal_in_place_separate_tag(nonce(seq), Aad::from(aad), &mut out[header_len..])
            .expect("seal");
        out.extend_from_slice(tag.as_ref());
        out
    }

    fn open(k: &LessSafeKey, peer: &mut Peer, packet: &mut [u8]) -> Option<(u8, Vec<u8>)> {
        let prefix = *packet.first()?;
        let kind = prefix & 0x0f;
        let seq_bytes = (prefix >> 4) as usize;
        if !(1..=8).contains(&seq_bytes) || packet.len() < 1 + seq_bytes + 6 + 16 {
            return None;
        }
        let mut s = [0u8; 8];
        s[..seq_bytes].copy_from_slice(&packet[1..1 + seq_bytes]);
        let seq = u64::from_le_bytes(s);
        let header_len = 1 + seq_bytes + 6;
        let mut aad = [0u8; 9];
        aad[..8].copy_from_slice(&PROTOCOL_ID.to_le_bytes());
        aad[8] = prefix;
        let plain = k
            .open_in_place(nonce(seq), Aad::from(aad), &mut packet[header_len..])
            .ok()?;
        peer.acks.received(seq);
        Some((kind, plain.to_vec()))
    }

    enum Cmd {
        Send(SocketAddr, Vec<u8>),
        /// A handshake packet to answer (the server's side).
        Handshake(SocketAddr, u8),
        Stop,
    }

    pub struct Endpoint {
        cmd: amp::UnboundedSender<Cmd>,
        events: mpsc::Receiver<(SocketAddr, Vec<u8>)>,
        counters: Arc<SocketCounters>,
        thread: Option<JoinHandle<()>>,
        pub local: SocketAddr,
        connect_time: Duration,
        peers_seen: mpsc::Receiver<SocketAddr>,
    }

    impl Drop for Endpoint {
        fn drop(&mut self) {
            let _ = self.cmd.send(Cmd::Stop);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    /// `server`: `None` to listen, `Some(addr)` to connect there.
    pub fn start(server: Option<SocketAddr>, link: LinkSpec) -> Endpoint {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("bind");
        let local = socket.local_addr().expect("addr");
        let (cmd, mut cmd_rx) = amp::unbounded_channel::<Cmd>();
        let cmd_loop = cmd.clone();
        let (ev_tx, events) = mpsc::channel();
        let (peer_tx, peers_seen) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            rt.block_on(async move {
                let sock = ConditionedSocket::new(socket, link).expect("socket");
                let k = Arc::new(key());
                let peers: Arc<std::sync::Mutex<HashMap<SocketAddr, Peer>>> = Arc::default();
                // Receiver.
                let rsock = sock.clone();
                let rk = k.clone();
                let rpeers = peers.clone();
                let (hs_tx, mut hs_rx) = amp::unbounded_channel::<(SocketAddr, u8)>();
                let recv = tokio::spawn(async move {
                    let mut buf = vec![0u8; 2048];
                    loop {
                        let Ok((n, from)) = rsock.recv_from(&mut buf).await else {
                            continue;
                        };
                        let opened = {
                            let mut p = rpeers.lock().unwrap();
                            let peer = p.entry(from).or_insert(Peer {
                                send_seq: 0,
                                acks: Acks::default(),
                            });
                            open(&rk, peer, &mut buf[..n])
                        };
                        match opened {
                            Some((PAYLOAD, data)) => {
                                let _ = ev_tx.send((from, data));
                            }
                            Some((kind @ (REQUEST | RESPONSE), _)) => {
                                let _ = cmd_loop.send(Cmd::Handshake(from, kind));
                            }
                            Some((kind, _)) => {
                                let _ = hs_tx.send((from, kind));
                            }
                            None => {}
                        }
                    }
                });
                let send = |to: SocketAddr, kind: u8, payload: &[u8]| {
                    let pkt = {
                        let mut p = peers.lock().unwrap();
                        let peer = p.entry(to).or_insert(Peer {
                            send_seq: 0,
                            acks: Acks::default(),
                        });
                        seal(&k, kind, peer, payload)
                    };
                    let sock = sock.clone();
                    async move {
                        let _ = sock.send_to(&pkt, to).await;
                    }
                };
                // Handshake: netcode's packet sizes. The request is 1,078
                // bytes on the wire, the challenge and response 308.
                let started = Instant::now();
                if let Some(server) = server {
                    // Each step resent every 100 ms until answered, as
                    // netcode's client does (the link may lose it).
                    loop {
                        send(server, REQUEST, &[0u8; 1078 - 1 - 1 - 6 - 16]).await;
                        if wait_hs(&mut hs_rx, |kind| kind == CHALLENGE).await {
                            break;
                        }
                    }
                    loop {
                        send(server, RESPONSE, &[0u8; 308 - 1 - 1 - 6 - 16]).await;
                        if wait_hs(&mut hs_rx, |kind| kind == KEEPALIVE).await {
                            break;
                        }
                    }
                }
                let _ = ready_tx.send((sock.counters(), started.elapsed()));
                // Commands from the game thread, and handshake replies.
                while let Some(c) = cmd_rx.recv().await {
                    match c {
                        Cmd::Send(to, data) => send(to, PAYLOAD, &data).await,
                        Cmd::Handshake(from, REQUEST) => {
                            send(from, CHALLENGE, &[0u8; 308 - 1 - 1 - 6 - 16]).await
                        }
                        Cmd::Handshake(from, _) => {
                            send(from, KEEPALIVE, &[0u8; 8]).await;
                            let _ = peer_tx.send(from);
                        }
                        Cmd::Stop => break,
                    }
                }
                recv.abort();
            });
        });
        let (counters, connect_time) = ready_rx.recv().expect("ready");
        Endpoint {
            cmd,
            events,
            counters,
            thread: Some(thread),
            local,
            connect_time,
            peers_seen,
        }
    }

    /// Wait up to 100 ms for a handshake packet of a kind.
    async fn wait_hs(
        rx: &mut amp::UnboundedReceiver<(SocketAddr, u8)>,
        want: impl Fn(u8) -> bool,
    ) -> bool {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(100);
        while let Ok(Some((_, kind))) = tokio::time::timeout_at(deadline, rx.recv()).await {
            if want(kind) {
                return true;
            }
        }
        false
    }

    pub struct AltServer {
        pub ep: Endpoint,
        addrs: std::sync::Mutex<Vec<SocketAddr>>,
    }

    pub struct AltClient {
        pub ep: Endpoint,
        server: SocketAddr,
    }

    pub fn server(link: LinkSpec) -> AltServer {
        AltServer {
            ep: start(None, link),
            addrs: Default::default(),
        }
    }

    pub fn client(server: SocketAddr, link: LinkSpec) -> AltClient {
        AltClient {
            ep: start(Some(server), link),
            server,
        }
    }

    impl AltServer {
        fn id_of(&self, a: SocketAddr) -> u64 {
            let mut v = self.addrs.lock().unwrap();
            match v.iter().position(|x| *x == a) {
                Some(i) => i as u64 + 1,
                None => {
                    v.push(a);
                    v.len() as u64
                }
            }
        }
    }

    impl ServerSide for AltServer {
        fn send(&self, conn: u64, bytes: Vec<u8>) {
            let a = self.addrs.lock().unwrap()[(conn - 1) as usize];
            let _ = self.ep.cmd.send(Cmd::Send(a, bytes));
        }
        fn poll(&self) -> Option<(u64, Vec<u8>)> {
            let (from, b) = self.ep.events.try_recv().ok()?;
            Some((self.id_of(from), b))
        }
        fn accept(&self) -> u64 {
            let a = self
                .ep
                .peers_seen
                .recv_timeout(Duration::from_secs(5))
                .expect("a client");
            self.id_of(a)
        }
        fn counters(&self) -> [u64; 4] {
            self.ep.counters.snapshot()
        }
    }

    impl ClientSide for AltClient {
        fn send(&self, bytes: Vec<u8>) {
            let _ = self.ep.cmd.send(Cmd::Send(self.server, bytes));
        }
        fn poll(&self) -> Option<Vec<u8>> {
            self.ep.events.try_recv().ok().map(|(_, b)| b)
        }
        fn counters(&self) -> [u64; 4] {
            self.ep.counters.snapshot()
        }
        fn connect_time(&self) -> Duration {
            self.ep.connect_time
        }
    }
}

// ---------------------------------------------------------------- harness

fn quic_pair(server_link: &str, client_link: &str, cc: Congestion) -> (Server, Client) {
    let cert = ServerCert::generate().expect("cert");
    let so = TransportOptions {
        link: server_link.parse().expect("spec"),
        congestion: cc,
        ..Default::default()
    };
    let s = Server::bind("127.0.0.1:0".parse().unwrap(), &cert, so).expect("bind");
    let co = TransportOptions {
        link: client_link.parse().expect("spec"),
        congestion: cc,
        ..Default::default()
    };
    let c = Client::connect(s.local_addr(), Some(s.fingerprint()), co).expect("connect");
    (s, c)
}

fn alt_pair(server_link: &str, client_link: &str) -> (alt::AltServer, alt::AltClient) {
    let s = alt::server(server_link.parse().expect("spec"));
    let c = alt::client(s.ep.local, client_link.parse().expect("spec"));
    (s, c)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

struct Echo {
    delivered: f64,
    p50: f64,
    p90: f64,
    p99: f64,
    max: f64,
    /// Whole-process CPU per second of wall time, in ms (both ends and the
    /// harness's polling loop).
    cpu_per_second: f64,
}

/// Packet: [seq u32][sent µs u64][padding to `size`].
fn packet(seq: u32, size: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(size.max(12));
    v.extend_from_slice(&seq.to_le_bytes());
    v.extend_from_slice(&now_us().to_le_bytes());
    v.resize(size.max(12), 0xab);
    v
}

fn parse(p: &[u8]) -> (u32, u64) {
    (
        u32::from_le_bytes(p[..4].try_into().unwrap()),
        u64::from_le_bytes(p[4..12].try_into().unwrap()),
    )
}

/// The client sends `n` packets of `size` at `rate` a second; the server
/// echoes each. Round trips in milliseconds.
fn echo(s: &dyn ServerSide, c: &dyn ClientSide, n: u32, size: usize, rate: f64) -> Echo {
    let conn = s.accept();
    let gap = Duration::from_secs_f64(1.0 / rate);
    let mut rtts: Vec<Option<f64>> = vec![None; n as usize];
    let cpu0 = process_cpu();
    let start = Instant::now();
    let end = start + gap * n + Duration::from_secs(2);
    let mut next = 0u32;
    let mut echoed = 0u64;
    while Instant::now() < end {
        while next < n && Instant::now() >= start + gap * next {
            c.send(packet(next, size));
            next += 1;
        }
        while let Some((_, b)) = s.poll() {
            s.send(conn, b);
            echoed += 1;
        }
        while let Some(b) = c.poll() {
            let (seq, sent) = parse(&b);
            if let Some(slot) = rtts.get_mut(seq as usize) {
                slot.get_or_insert((now_us() - sent) as f64 / 1e3);
            }
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    let cpu = process_cpu().saturating_sub(cpu0);
    let wall = start.elapsed();
    let _ = echoed;
    let mut got: Vec<f64> = rtts.iter().flatten().copied().collect();
    got.sort_by(f64::total_cmp);
    Echo {
        delivered: got.len() as f64 / n as f64,
        p50: percentile(&got, 0.5),
        p90: percentile(&got, 0.9),
        p99: percentile(&got, 0.99),
        max: got.last().copied().unwrap_or(f64::NAN),
        cpu_per_second: cpu.as_secs_f64() * 1e3 / wall.as_secs_f64(),
    }
}

/// Bytes on the wire for `n` one-way packets of `size` at 60 a second:
/// UDP payload per packet from the client, and what the server sent back
/// (acknowledgements) per client packet.
fn overhead(s: &dyn ServerSide, c: &dyn ClientSide, n: u32, size: usize) -> (f64, f64, f64) {
    let _conn = s.accept();
    // Settle the handshake's own traffic.
    std::thread::sleep(Duration::from_millis(300));
    while s.poll().is_some() {}
    let c0 = c.counters();
    let s0 = s.counters();
    let gap = Duration::from_secs_f64(1.0 / 60.0);
    let start = Instant::now();
    for i in 0..n {
        while Instant::now() < start + gap * i {
            std::thread::sleep(Duration::from_micros(300));
        }
        c.send(vec![0x5a; size]);
        while s.poll().is_some() {}
    }
    std::thread::sleep(Duration::from_millis(300));
    while s.poll().is_some() {}
    let c1 = c.counters();
    let s1 = s.counters();
    let datagrams = (c1[0] - c0[0]) as f64;
    let bytes = (c1[1] - c0[1]) as f64;
    let back = (s1[1] - s0[1]) as f64;
    (bytes / datagrams, datagrams / n as f64, back / n as f64)
}

/// The server streams `n` snapshot-sized datagrams at `rate` to the client;
/// one-way latency and delivery (does congestion control hold datagrams
/// back or drop them?).
fn stream_down(s: &dyn ServerSide, c: &dyn ClientSide, n: u32, size: usize, rate: f64) -> Echo {
    let conn = s.accept();
    let gap = Duration::from_secs_f64(1.0 / rate);
    let mut lat: Vec<Option<f64>> = vec![None; n as usize];
    let start = Instant::now();
    let end = start + gap * n + Duration::from_secs(3);
    let mut next = 0;
    // A keep-alive from the client so a QUIC path has acks both ways is
    // implicit; nothing else is sent up.
    while Instant::now() < end {
        while next < n && Instant::now() >= start + gap * next {
            s.send(conn, packet(next, size));
            next += 1;
        }
        while let Some(b) = c.poll() {
            let (seq, sent) = parse(&b);
            if let Some(slot) = lat.get_mut(seq as usize) {
                slot.get_or_insert((now_us() - sent) as f64 / 1e3);
            }
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    let mut got: Vec<f64> = lat.iter().flatten().copied().collect();
    got.sort_by(f64::total_cmp);
    Echo {
        delivered: got.len() as f64 / n as f64,
        p50: percentile(&got, 0.5),
        p90: percentile(&got, 0.9),
        p99: percentile(&got, 0.99),
        max: got.last().copied().unwrap_or(f64::NAN),
        cpu_per_second: f64::NAN,
    }
}

fn row(label: &str, e: &Echo) {
    println!(
        "| {label} | {:.1} % | {:.2} | {:.2} | {:.2} | {:.2} | {} |",
        e.delivered * 100.0,
        e.p50,
        e.p90,
        e.p99,
        e.max,
        if e.cpu_per_second.is_nan() {
            "".to_owned()
        } else {
            format!("{:.1}", e.cpu_per_second)
        }
    );
}

fn connect_times(make: &dyn Fn() -> Duration, n: usize) -> (f64, f64) {
    let mut v: Vec<f64> = (0..n).map(|_| make().as_secs_f64() * 1e3).collect();
    v.sort_by(f64::total_cmp);
    (percentile(&v, 0.5), percentile(&v, 0.9))
}

fn main() {
    let quick = std::env::args().any(|a| a == "--quick");
    let scale = if quick { 0.25 } else { 1.0 };
    let n = |k: f64| ((k * scale) as u32).max(30);
    let _ = epoch();
    println!("# Transport spike\n");
    println!(
        "{} {}, {} logical CPUs, run {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get()),
        if quick { "quick" } else { "full" }
    );

    println!("## Connect time (ms, median / 90th percentile)\n");
    println!("| link | QUIC | netcode-style |\n| --- | --- | --- |");
    for (label, link, reps) in [
        ("loopback", "", 20usize),
        ("150 ms round trip", "latency=75ms", 5),
    ] {
        let reps = if quick { reps.min(5) } else { reps };
        let q = connect_times(
            &|| {
                let (_s, c) = quic_pair("", link, Congestion::GAME);
                c.connect_time()
            },
            reps,
        );
        let a = connect_times(
            &|| {
                let (_s, c) = alt_pair("", link);
                ClientSide::connect_time(&c)
            },
            reps,
        );
        println!(
            "| {label} | {:.2} / {:.2} | {:.2} / {:.2} |",
            q.0, q.1, a.0, a.1
        );
    }

    println!("\n## Idle: one connected pair, nothing sent, process CPU (ms a second)\n");
    println!("| transport | CPU |\n| --- | --- |");
    for quic in [true, false] {
        let secs = if quick { 3.0 } else { 10.0 };
        let pair: (Box<dyn ServerSide>, Box<dyn ClientSide>) = if quic {
            let (s, c) = quic_pair("", "", Congestion::GAME);
            (Box::new(s), Box::new(c))
        } else {
            let (s, c) = alt_pair("", "");
            (Box::new(s), Box::new(c))
        };
        let _ = pair.0.accept();
        let cpu0 = process_cpu();
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_secs_f64(secs));
        let cpu = process_cpu().saturating_sub(cpu0);
        println!(
            "| {} | {:.2} |",
            if quic { "QUIC" } else { "netcode-style" },
            cpu.as_secs_f64() * 1e3 / t0.elapsed().as_secs_f64()
        );
    }

    println!("\n## Bytes on the wire, 40-byte payload at 60/s, one way\n");
    println!(
        "UDP payload per packet as the socket saw it; add 28 for IPv4 and UDP headers (48 for IPv6).\n"
    );
    println!(
        "| transport | UDP payload per packet | overhead over 40 | socket sends per app packet | return traffic per app packet |\n| --- | --- | --- | --- | --- |"
    );
    {
        let (s, c) = quic_pair("", "", Congestion::GAME);
        let (per, sends, back) = overhead(&s, &c, n(600.0), 40);
        println!(
            "| QUIC | {per:.1} B | {:.1} B | {sends:.2} | {back:.1} B (acks) |",
            per - 40.0
        );
        let (s, c) = alt_pair("", "");
        let (per, sends, back) = overhead(&s, &c, n(600.0), 40);
        println!(
            "| netcode-style | {per:.1} B | {:.1} B | {sends:.2} | {back:.1} B |",
            per - 40.0
        );
    }

    println!("\n## Round trip, 40-byte echo at 60/s (ms)\n");
    println!(
        "| case | delivered | p50 | p90 | p99 | max | process CPU, ms a second |\n| --- | --- | --- | --- | --- | --- | --- |"
    );
    for (label, link, count) in [
        ("loopback", "", 1200.0),
        (
            "150 ms, 2 % loss each way",
            "latency=75ms,loss=2%,seed=11",
            1800.0,
        ),
        (
            "150 ms, 20 ms jitter, 2 % loss, 1 % reorder",
            "latency=75ms,jitter=20ms,loss=2%,reorder=1%,seed=12",
            1800.0,
        ),
    ] {
        let (s, c) = quic_pair("", link, Congestion::GAME);
        row(&format!("QUIC, {label}"), &echo(&s, &c, n(count), 40, 60.0));
        if !link.is_empty() {
            println!("|   | {} | | | | | |", c.note());
        }
        let (s, c) = alt_pair("", link);
        row(
            &format!("netcode-style, {label}"),
            &echo(&s, &c, n(count), 40, 60.0),
        );
    }

    println!("\n## Does congestion control throttle datagrams? Server to client, one way (ms)\n");
    println!(
        "Snapshot-sized datagrams at a snapshot rate and well above it, at 150 ms and 2 % loss each way.\n"
    );
    println!(
        "| case | delivered | p50 | p90 | p99 | max | |\n| --- | --- | --- | --- | --- | --- | --- |"
    );
    let link = "latency=75ms,loss=2%,seed=21";
    for (size, rate, secs) in [
        (300usize, 30.0, 20.0),
        (1100, 60.0, 20.0),
        (1100, 480.0, 10.0),
    ] {
        let count = n(rate * secs);
        for cc in [Congestion::Cubic, Congestion::Bbr, Congestion::GAME] {
            let (s, c) = quic_pair("", link, cc);
            let e = stream_down(&s, &c, count, size, rate);
            row(&format!("QUIC {cc:?}, {size} B at {rate}/s"), &e);
            println!("|   | {} | | | | | |", c.note());
        }
        let (s, c) = alt_pair("", link);
        row(
            &format!("netcode-style, {size} B at {rate}/s"),
            &stream_down(&s, &c, count, size, rate),
        );
    }

    println!("\n## CPU, flood: 40-byte datagrams one way as fast as the sender loop goes\n");
    println!(
        "| transport | packets sent | received | CPU ms per 1,000 sent |\n| --- | --- | --- | --- |"
    );
    for quic in [true, false] {
        let count = n(40_000.0);
        let (s, c): (Box<dyn ServerSide>, Box<dyn ClientSide>) = if quic {
            let (s, c) = quic_pair("", "", Congestion::GAME);
            (Box::new(s), Box::new(c))
        } else {
            let (s, c) = alt_pair("", "");
            (Box::new(s), Box::new(c))
        };
        let _conn = s.accept();
        let cpu0 = process_cpu();
        let start = Instant::now();
        let mut got = 0u64;
        for i in 0..count {
            c.send(vec![0x11; 40]);
            if i % 64 == 0 {
                while s.poll().is_some() {
                    got += 1;
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            while s.poll().is_some() {
                got += 1;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let cpu1 = process_cpu();
        let cpu = cpu1.saturating_sub(cpu0);
        eprintln!("flood cpu {cpu0:?} -> {cpu1:?}, wall {:?}", start.elapsed());
        println!(
            "| {} | {count} | {got} | {:.2} |",
            if quic { "QUIC" } else { "netcode-style" },
            cpu.as_secs_f64() * 1e3 / (count as f64 / 1000.0)
        );
    }
}
