//! The network probe: the spike's measurements between two machines over a
//! real network, and LAN discovery from each end (ADR 0112, *Two
//! machines*).
//!
//! ```text
//! cargo build --release -p mercs-net --example netprobe
//! netprobe serve   [--port 47100] [--discovery-port 47199] [--name NAME]
//!                  [--link SPEC] [--seconds 1800]
//! netprobe measure HOST[:PORT] [--fingerprint HEX] [--link SPEC]
//!                  [--seconds 20] [--connects 20]
//! netprobe find    [--discovery-port 47199] [--seconds 7] [--target ADDR]... [--family 6]
//! netprobe echo    HOST[:PORT] [--fingerprint HEX] [--link SPEC]
//!                  [--measure-seconds 20]
//! ```
//!
//! `serve` answers QUIC on UDP 47100 and discovery on 47199 for at most
//! `--seconds`, then exits by itself. Every datagram it receives is echoed
//! at the size the datagram asks for. `measure` connects (`--connects`
//! times, for the connect time) and then echoes at 60 packets a second for
//! `--seconds` in three shapes: input-sized both ways (40 bytes),
//! snapshot-sized both ways (1,100) and the game's own (40 up, 1,100 down);
//! the server counts what it received of each run, so loss is split by
//! direction. `--link` puts the link conditioner on this end's socket
//! (both directions). `find` runs the LAN browser and prints what answers.
//!
//! `echo` is `measure` with the roles of the measurement reversed, for a
//! machine nothing can reach: it connects out to a `serve`, and the
//! *server* runs the three echo shapes against it and prints the table
//! (connect times are the connecting side's, so `measure` gives them).
//!
//! Everything prints as Markdown, ready for the ADR.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use mercs_net::book::parse_address;
use mercs_net::conditioner::LinkSpec;
use mercs_net::discovery::{
    BrowserOptions, DISCOVERY_PORT, GAME_PORT, LanBrowser, LanResponder, ResponderOptions,
    ServerInfo,
};
use mercs_net::identity::{ServerCert, hex};
use mercs_net::msg::PROTOCOL_VERSION;
use mercs_net::transport::{Client, ConnId, LinkStats, NetEvent, Server, TransportOptions};

fn epoch() -> Instant {
    static E: OnceLock<Instant> = OnceLock::new();
    *E.get_or_init(Instant::now)
}

fn now_us() -> u64 {
    epoch().elapsed().as_micros() as u64
}

/// The command line: positional words and `--key value` pairs (a key may
/// repeat).
struct Args {
    words: Vec<String>,
    flags: HashMap<String, Vec<String>>,
}

impl Args {
    fn parse() -> Self {
        let mut words = Vec::new();
        let mut flags: HashMap<String, Vec<String>> = HashMap::new();
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                let v = it.next().unwrap_or_default();
                flags.entry(k.to_owned()).or_default().push(v);
            } else {
                words.push(a);
            }
        }
        Self { words, flags }
    }

    fn get(&self, k: &str) -> Option<&str> {
        self.flags.get(k).and_then(|v| v.last()).map(String::as_str)
    }

    fn all(&self, k: &str) -> Vec<String> {
        self.flags.get(k).cloned().unwrap_or_default()
    }

    fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> T {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(default)
    }
}

fn host_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "netprobe".into())
}

fn unhex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

// ---------------------------------------------------------------- probe packets

/// `[run u8][seq u32][sent µs u64][reply size u16][padding]`.
const HEADER: usize = 15;

fn probe(run: u8, seq: u32, size: usize, reply: u16) -> Vec<u8> {
    let mut v = Vec::with_capacity(size.max(HEADER));
    v.push(run);
    v.extend_from_slice(&seq.to_le_bytes());
    v.extend_from_slice(&now_us().to_le_bytes());
    v.extend_from_slice(&reply.to_le_bytes());
    v.resize(size.max(HEADER), 0xab);
    v
}

fn parse_probe(p: &[u8]) -> Option<(u8, u32, u64, u16)> {
    if p.len() < HEADER {
        return None;
    }
    Some((
        p[0],
        u32::from_le_bytes(p[1..5].try_into().ok()?),
        u64::from_le_bytes(p[5..13].try_into().ok()?),
        u16::from_le_bytes(p[13..15].try_into().ok()?),
    ))
}

/// One end of a connection, whichever made it.
trait Side {
    fn send(&self, bytes: Vec<u8>);
    fn send_reliable(&self, bytes: Vec<u8>);
    fn poll(&self) -> Option<NetEvent>;
    fn wait(&self, timeout: Duration) -> Option<NetEvent>;
    fn stats(&self) -> Option<LinkStats>;
}

impl Side for Client {
    fn send(&self, bytes: Vec<u8>) {
        self.send_datagram(bytes);
    }
    fn send_reliable(&self, bytes: Vec<u8>) {
        Client::send_reliable(self, bytes);
    }
    fn poll(&self) -> Option<NetEvent> {
        Client::poll(self)
    }
    fn wait(&self, timeout: Duration) -> Option<NetEvent> {
        Client::wait(self, timeout)
    }
    fn stats(&self) -> Option<LinkStats> {
        Client::stats(self)
    }
}

struct ServerConn<'a>(&'a Server, ConnId);

impl Side for ServerConn<'_> {
    fn send(&self, bytes: Vec<u8>) {
        self.0.send_datagram(self.1, bytes);
    }
    fn send_reliable(&self, bytes: Vec<u8>) {
        self.0.send_reliable(self.1, bytes);
    }
    fn poll(&self) -> Option<NetEvent> {
        self.0.poll()
    }
    fn wait(&self, timeout: Duration) -> Option<NetEvent> {
        self.0.wait(timeout)
    }
    fn stats(&self) -> Option<LinkStats> {
        self.0.stats(self.1)
    }
}

/// The echoing end: a probe goes back at the size it asks for, and
/// "count <run>" is answered with how many of that run arrived. Returns
/// whether `ev` was one of these.
fn echo_event(side: &dyn Side, counts: &mut HashMap<u8, u64>, ev: &NetEvent) -> bool {
    match ev {
        NetEvent::Datagram { bytes, .. } => {
            if let Some((run, seq, sent, reply)) = parse_probe(bytes) {
                *counts.entry(run).or_default() += 1;
                let mut back = probe(run, seq, usize::from(reply), reply);
                back[5..13].copy_from_slice(&sent.to_le_bytes());
                side.send(back);
            }
            true
        }
        NetEvent::Reliable { bytes, .. } => {
            let text = String::from_utf8_lossy(bytes);
            match text.strip_prefix("count ").and_then(|r| r.parse().ok()) {
                Some(run) => {
                    let n = counts.get(&run).copied().unwrap_or(0);
                    side.send_reliable(format!("{run} {n}").into_bytes());
                    true
                }
                None => false,
            }
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- serve

fn serve(args: &Args) {
    let port: u16 = args.num("port", GAME_PORT);
    let dport: u16 = args.num("discovery-port", DISCOVERY_PORT);
    let secs: u64 = args.num("seconds", 1800);
    let name = args.get("name").map_or_else(host_name, str::to_owned);
    let link: LinkSpec = args.get("link").unwrap_or("").parse().expect("--link");
    let cert = ServerCert::generate().expect("a certificate");
    let server = Server::bind(
        SocketAddr::from(([0, 0, 0, 0], port)),
        &cert,
        TransportOptions {
            link,
            ..Default::default()
        },
    )
    .expect("bind the game port");
    let info = ServerInfo {
        name: name.clone(),
        map: "netprobe".into(),
        mode: 0,
        players: 0,
        slots: 16,
        rules: "Probe".into(),
        protocol: PROTOCOL_VERSION,
        build: concat!("netprobe ", env!("CARGO_PKG_VERSION")).into(),
        game_port: server.local_addr().port(),
        fingerprint: server.fingerprint(),
        ..ServerInfo::default()
    }
    .bound_at(server.local_addr().ip());
    let responder = LanResponder::start(
        ResponderOptions {
            port: dport,
            ..Default::default()
        },
        info.clone(),
    );
    println!(
        "serve: {name} on {} for {secs} s; fingerprint {}",
        server.local_addr(),
        hex(&server.fingerprint())
    );
    match &responder {
        Ok(r) => println!(
            "serve: discovery on UDP {} (IPv6: {})",
            r.port(),
            r.ipv6_error()
                .map_or_else(|| "yes".to_owned(), |e| format!("no, {e}"))
        ),
        Err(e) => println!("serve: discovery NOT answered: {e}"),
    }
    let end = Instant::now() + Duration::from_secs(secs);
    // Datagrams received per connection and run.
    let mut counts: HashMap<u64, HashMap<u8, u64>> = HashMap::new();
    let mut players = 0u8;
    let mut last_queries = 0;
    while Instant::now() < end {
        let Some(ev) = server.wait(Duration::from_millis(50)) else {
            if let Ok(r) = &responder {
                let q = r.stats().queries;
                if q != last_queries {
                    println!("serve: discovery {:?}", r.stats());
                    last_queries = q;
                }
            }
            continue;
        };
        match ev {
            NetEvent::Connected { conn, .. } => {
                players = players.saturating_add(1);
                if let Ok(r) = &responder {
                    r.set_info(ServerInfo {
                        players,
                        ..info.clone()
                    });
                }
                println!("serve: connection {} ", conn.0);
            }
            NetEvent::Datagram { conn, .. } | NetEvent::Reliable { conn, .. } => {
                let side = ServerConn(&server, conn);
                if echo_event(&side, counts.entry(conn.0).or_default(), &ev) {
                    continue;
                }
                // "measure <seconds>": the client wants this end to measure.
                if let NetEvent::Reliable { bytes, .. } = &ev
                    && let Some(secs) = String::from_utf8_lossy(bytes)
                        .strip_prefix("measure ")
                        .and_then(|s| s.parse::<f64>().ok())
                {
                    println!(
                        "\n# netprobe: {name} measuring its connection {} (the other end connected out){}\n",
                        conn.0,
                        if link.is_clear() {
                            String::new()
                        } else {
                            format!(
                                ", link conditioner `{}` on this end",
                                args.get("link").unwrap_or("")
                            )
                        }
                    );
                    echo_table(&side, secs);
                    side.send_reliable(b"done".to_vec());
                }
            }
            NetEvent::Disconnected { conn, reason } => {
                players = players.saturating_sub(1);
                if let Ok(r) = &responder {
                    r.set_info(ServerInfo {
                        players,
                        ..info.clone()
                    });
                }
                println!("serve: connection {} closed: {reason}", conn.0);
            }
        }
    }
    println!("serve: time is up");
}

// ---------------------------------------------------------------- measure

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

struct Run {
    sent: u32,
    up: u64,
    rtts: Vec<f64>,
    stats: Option<mercs_net::transport::LinkStats>,
}

fn echo_run(c: &dyn Side, run: u8, secs: f64, up: usize, down: u16) -> Run {
    let rate = 60.0;
    let n = (secs * rate) as u32;
    let gap = Duration::from_secs_f64(1.0 / rate);
    let mut rtts: Vec<Option<f64>> = vec![None; n as usize];
    let start = Instant::now();
    let end = start + gap * n + Duration::from_secs(2);
    let mut next = 0u32;
    while Instant::now() < end {
        while next < n && Instant::now() >= start + gap * next {
            c.send(probe(run, next, up, down));
            next += 1;
        }
        while let Some(ev) = c.poll() {
            if let NetEvent::Datagram { bytes, .. } = ev
                && let Some((r, seq, sent, _)) = parse_probe(&bytes)
                && r == run
                && let Some(slot) = rtts.get_mut(seq as usize)
            {
                slot.get_or_insert((now_us().saturating_sub(sent)) as f64 / 1e3);
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    // How many the server received.
    c.send_reliable(format!("count {run}").into_bytes());
    let mut got_up = u64::MAX;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && got_up == u64::MAX {
        if let Some(NetEvent::Reliable { bytes, .. }) = c.wait(Duration::from_millis(100)) {
            let text = String::from_utf8_lossy(&bytes).to_string();
            if let Some((r, k)) = text.split_once(' ')
                && r.parse() == Ok(run)
            {
                got_up = k.parse().unwrap_or(u64::MAX);
            }
        }
    }
    let mut rtts: Vec<f64> = rtts.into_iter().flatten().collect();
    rtts.sort_by(f64::total_cmp);
    Run {
        sent: n,
        up: got_up,
        rtts,
        stats: c.stats(),
    }
}

fn row(label: &str, r: &Run) {
    let n = f64::from(r.sent);
    let back = r.rtts.len() as f64;
    let up = if r.up == u64::MAX {
        "?".to_owned()
    } else {
        format!("{:.2} %", 100.0 * (1.0 - r.up as f64 / n))
    };
    let down = if r.up == u64::MAX || r.up == 0 {
        "?".to_owned()
    } else {
        format!("{:.2} %", 100.0 * (1.0 - back / r.up as f64))
    };
    let s = &r.rtts;
    println!(
        "| {label} | {} | {:.2} % | {up} | {down} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {} |",
        r.sent,
        100.0 * back / n,
        percentile(s, 0.0),
        percentile(s, 0.5),
        percentile(s, 0.9),
        percentile(s, 0.99),
        s.last().copied().unwrap_or(f64::NAN),
        r.stats.map_or("?".to_owned(), |st| format!(
            "{:.1} ms, {} lost of {}",
            st.rtt.as_secs_f64() * 1e3,
            st.lost_packets,
            st.sent_packets
        )),
    );
}

fn measure(args: &Args) {
    let target = args.words.get(1).expect("measure HOST[:PORT]");
    let addr = parse_address(target).expect("an address");
    let fingerprint = args
        .get("fingerprint")
        .map(|f| unhex32(f).expect("--fingerprint: 64 hex digits"));
    let link_text = args.get("link").unwrap_or("").to_owned();
    let link: LinkSpec = link_text.parse().expect("--link");
    let secs: f64 = args.num("seconds", 20.0);
    let connects: usize = args.num("connects", 20);
    let options = TransportOptions {
        link,
        ..Default::default()
    };
    let _ = epoch();
    println!(
        "# netprobe: {} to {addr}{}\n",
        host_name(),
        if link.is_clear() {
            String::new()
        } else {
            format!(", link conditioner `{link_text}` on this end")
        }
    );

    let mut times = Vec::new();
    let mut fp = fingerprint;
    for _ in 0..connects {
        match Client::connect(addr, fp, options) {
            Ok(c) => {
                times.push(c.connect_time().as_secs_f64() * 1e3);
                fp = Some(c.server_fingerprint());
                c.disconnect("probe");
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => println!("connect failed: {e}"),
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "**QUIC connect** ({} of {connects}): min {:.2} ms, median {:.2}, p90 {:.2}, max {:.2}\n",
        times.len(),
        percentile(&times, 0.0),
        percentile(&times, 0.5),
        percentile(&times, 0.9),
        times.last().copied().unwrap_or(f64::NAN)
    );
    let Ok(c) = Client::connect(addr, fp, options) else {
        println!("no connection for the echo runs");
        std::process::exit(1);
    };
    println!("Server fingerprint {}\n", hex(&c.server_fingerprint()));
    echo_table(&c, secs);
    c.disconnect("done");
    std::thread::sleep(Duration::from_millis(200));
}

/// The three echo shapes from `c`'s end, as a table.
fn echo_table(c: &dyn Side, secs: f64) {
    println!(
        "**Echo at 60 packets a second, {secs} s each** (round trip in ms; loss up as the far end counted, down of what it echoed; QUIC's own smoothed RTT and lost packets at the end)\n"
    );
    println!(
        "| shape | sent | echoed | lost up | lost down | min | p50 | p90 | p99 | max | QUIC |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    );
    for (run, label, up, down) in [
        (1u8, "input-sized, 40 B both ways", 40usize, 40u16),
        (2, "snapshot-sized, 1,100 B both ways", 1100, 1100),
        (3, "the game's shape, 40 B up, 1,100 B down", 40, 1100),
    ] {
        let r = echo_run(c, run, secs, up, down);
        row(label, &r);
    }
    println!();
}

// ---------------------------------------------------------------- echo

fn echo(args: &Args) {
    let target = args.words.get(1).expect("echo HOST[:PORT]");
    let addr = parse_address(target).expect("an address");
    let fingerprint = args
        .get("fingerprint")
        .map(|f| unhex32(f).expect("--fingerprint: 64 hex digits"));
    let link: LinkSpec = args.get("link").unwrap_or("").parse().expect("--link");
    let secs: f64 = args.num("measure-seconds", 20.0);
    let c = Client::connect(
        addr,
        fingerprint,
        TransportOptions {
            link,
            ..Default::default()
        },
    )
    .expect("connect");
    println!(
        "echo: {} connected to {addr} in {:.2} ms; asking it to measure for {secs} s a shape",
        host_name(),
        c.connect_time().as_secs_f64() * 1e3
    );
    c.send_reliable(format!("measure {secs}").into_bytes());
    let mut counts = HashMap::new();
    let end = Instant::now() + Duration::from_secs_f64(secs * 3.0 + 30.0);
    while Instant::now() < end {
        let Some(ev) = c.wait(Duration::from_millis(50)) else {
            continue;
        };
        if echo_event(&c, &mut counts, &ev) {
            continue;
        }
        match ev {
            NetEvent::Reliable { bytes, .. } if bytes == b"done" => {
                println!("echo: the server has measured; counts {counts:?}");
                break;
            }
            NetEvent::Disconnected { reason, .. } => {
                println!("echo: disconnected: {reason}");
                break;
            }
            _ => {}
        }
    }
    c.disconnect("done");
    std::thread::sleep(Duration::from_millis(200));
}

// ---------------------------------------------------------------- find

fn find(args: &Args) {
    let dport: u16 = args.num("discovery-port", DISCOVERY_PORT);
    let secs: f64 = args.num("seconds", 7.0);
    let mut options = BrowserOptions::on_port(dport);
    // `--family 6`: the IPv6 group alone, as a desk whose IPv4 broadcast
    // leaves by another adapter hears a server.
    if args.get("family") == Some("6") {
        options.targets.retain(SocketAddr::is_ipv6);
    }
    for t in args.all("target") {
        let a = t
            .parse()
            .unwrap_or_else(|_| SocketAddr::new(t.parse().expect("--target: an address"), dport));
        options.targets.push(a);
    }
    let mut b = LanBrowser::new(options.clone()).expect("a browser");
    println!(
        "find: {} querying {:?} every {:?} for {secs} s",
        host_name(),
        options.targets,
        options.refresh
    );
    let start = Instant::now();
    let mut reported = 0;
    while start.elapsed().as_secs_f64() < secs {
        b.tick(Instant::now());
        let found = b.servers();
        if found.len() != reported {
            reported = found.len();
            for s in &found {
                println!(
                    "find: {:.0} ms: {} at {} (answered from {:?}; plays on families {} at {:?}; joins at {:?}), ping {:.2} ms, map {}, {} of {} players, rules {}, protocol {}, build {}, fingerprint {}",
                    start.elapsed().as_secs_f64() * 1e3,
                    s.info.name,
                    s.game_addr,
                    s.addresses,
                    s.info.game_families,
                    s.info.game_ips,
                    s.join_addresses(),
                    s.ping.as_secs_f64() * 1e3,
                    s.info.map,
                    s.info.players,
                    s.info.slots,
                    s.info.rules,
                    s.info.protocol,
                    s.info.build,
                    hex(&s.info.fingerprint)
                );
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let found = b.servers();
    println!(
        "find: {} server(s) at the end; {:?}",
        found.len(),
        b.stats()
    );
    for s in &found {
        println!(
            "find: {} at {} from {:?}, last ping {:.2} ms",
            s.info.name,
            s.game_addr,
            s.addresses,
            s.ping.as_secs_f64() * 1e3
        );
    }
    if found.is_empty() {
        std::process::exit(2);
    }
}

fn main() {
    let args = Args::parse();
    match args.words.first().map(String::as_str) {
        Some("serve") => serve(&args),
        Some("measure") => measure(&args),
        Some("find") => find(&args),
        Some("echo") => echo(&args),
        _ => {
            eprintln!(
                "netprobe serve | measure HOST[:PORT] | find | echo HOST[:PORT]  (see the source's head)"
            );
            std::process::exit(64);
        }
    }
}
