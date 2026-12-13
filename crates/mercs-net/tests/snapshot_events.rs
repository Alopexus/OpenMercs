//! **A burst of events larger than a datagram**, over QUIC on loopback
//! (`127.0.0.1:0`): the multiplayer gaps' "a snapshot too big to send stops
//! that client's picture for good". Each unacknowledged event rides in every
//! snapshot; a burst (a big volley) makes the next snapshot larger than a
//! datagram, QUIC drops it, nothing acknowledges it, and every later one is
//! as large.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mercs_net::delta::{ActorState, DeltaReceiver, DeltaSender, View};
use mercs_net::msg::{
    Event, EventDedup, EventResend, FireEvent, InputPacket, SNAPSHOT_BUDGET, Snapshot,
};
use mercs_net::transport::{Client, ConnId, NetEvent, Server, TransportOptions};

fn loopback() -> SocketAddr {
    "127.0.0.1:0".parse().unwrap()
}

/// How the server fills a snapshot's events.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fill {
    /// Every pending event, as the host did before the fix: the control.
    All,
    /// As many as fit ([`EventResend::encode_snapshot`]), as the host does.
    Fitted,
}

#[derive(Debug, Default)]
struct Outcome {
    /// Snapshots the client decoded, and the last one's arrival (seconds
    /// into the run).
    received: u32,
    last_arrival: f64,
    /// Snapshots the server built larger than a datagram may be.
    oversize: u32,
    largest: usize,
    /// Events the client delivered, in order of delivery, and when the
    /// last of the burst came.
    delivered: Vec<u32>,
    burst_done: Option<f64>,
    max_datagram: Option<usize>,
}

const SNAPSHOT_HZ: f64 = 30.0;
const RUN: f64 = 4.0;
const BURST_AT: f64 = 1.0;
const BURST: u32 = 300;

/// A view of eight walking Mechs at `tick`.
fn view(tick: u32) -> View {
    (1..=8u32)
        .map(|id| {
            let s = ActorState {
                class: 3,
                position: [
                    0x40_0000 + id * 5_000 + tick * 7,
                    0x10_0000,
                    0x40_0000 + tick * (id % 3),
                ],
                ..Default::default()
            };
            (id, s)
        })
        .collect()
}

fn fire(id: u32, tick: u32, n: u32) -> Event {
    Event::Fire(FireEvent {
        id,
        tick,
        shooter: 1 + n % 8,
        weapon: (n % 6) as u8,
        aim: [0x41_0000 + n * 97, 0x10_2000 + n, 0x3f_0000 + n * 31],
        target: Some(1 + (n + 3) % 8),
        first_of_cycle: n % 4 == 0,
    })
}

/// One run of [`RUN`] seconds, the client's socket conditioned by `link`
/// both ways.
fn fly(fill: Fill, link: &str) -> Outcome {
    let cert = mercs_net::identity::ServerCert::generate().unwrap();
    let server = Server::bind(loopback(), &cert, TransportOptions::default()).unwrap();
    let options = TransportOptions {
        link: link.parse().unwrap(),
        ..Default::default()
    };
    let client = Client::connect(server.local_addr(), Some(server.fingerprint()), options).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut conn: Option<ConnId> = None;
    while conn.is_none() && Instant::now() < deadline {
        if let Some(NetEvent::Connected { conn: c, .. }) = server.wait(Duration::from_millis(50)) {
            conn = Some(c);
        }
    }
    let conn = conn.expect("no connection reached the server");

    let mut out = Outcome::default();
    let mut tx = DeltaSender::new(32);
    let mut rx = DeltaReceiver::new(32);
    let mut resend = EventResend::default();
    let mut dedup = EventDedup::default();
    let mut next_id = 1u32;
    let mut seq = 0u32;
    let mut tick = 10_000u32;
    let mut burst_last: Option<u32> = None;
    let start = Instant::now();
    let mut next_snapshot = 0.0f64;
    loop {
        let t = start.elapsed().as_secs_f64();
        if t >= RUN {
            break;
        }
        // The server: acknowledgements in, a snapshot out on its schedule.
        while let Some(e) = server.poll() {
            if let NetEvent::Datagram { bytes, .. } = e
                && let Ok(p) = InputPacket::decode(&bytes)
                && let Some(ack) = p.snapshot_ack
            {
                tx.acknowledge(ack);
                resend.acknowledge(ack);
            }
        }
        if t >= next_snapshot {
            next_snapshot += 1.0 / SNAPSHOT_HZ;
            tick += 6;
            // Two shots a snapshot, and the burst once.
            let n = if burst_last.is_none() && t >= BURST_AT {
                BURST
            } else {
                2
            };
            for k in 0..n {
                resend.push(fire(next_id, tick, k));
                next_id += 1;
            }
            if n == BURST {
                burst_last = Some(next_id - 1);
            }
            let mut s = Snapshot {
                seq,
                tick,
                view: view(tick),
                ..Default::default()
            };
            let bytes = match fill {
                Fill::All => {
                    s.events = resend.for_snapshot(seq);
                    s.encode(&mut tx)
                }
                Fill::Fitted => resend.encode_snapshot(&mut s, &mut tx, SNAPSHOT_BUDGET),
            };
            seq += 1;
            out.largest = out.largest.max(bytes.len());
            if bytes.len() > SNAPSHOT_BUDGET {
                out.oversize += 1;
            }
            server.send_datagram(conn, bytes);
        }
        // The client: snapshots in, an acknowledgement out each one.
        while let Some(e) = client.poll() {
            if let NetEvent::Datagram { bytes, .. } = e
                && let Ok(s) = Snapshot::decode(&bytes, &mut rx)
            {
                out.received += 1;
                out.last_arrival = t;
                for e in dedup.fresh(&s.events) {
                    out.delivered.push(e.id());
                    if Some(e.id()) == burst_last {
                        out.burst_done = Some(t);
                    }
                }
                let ack = InputPacket {
                    snapshot_ack: Some(s.seq),
                    newest_tick: s.tick,
                    inputs: Vec::new(),
                    view_lag: None,
                };
                client.send_datagram(ack.encode());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    out.max_datagram = client.stats().and_then(|s| s.max_datagram);
    out
}

fn report(label: &str, o: &Outcome) {
    eprintln!(
        "{label}: received {} last at {:.2} s, oversize {}, largest {} bytes (max datagram {:?}), delivered {} of {}, burst done at {:?}",
        o.received,
        o.last_arrival,
        o.oversize,
        o.largest,
        o.max_datagram,
        o.delivered.len(),
        o.delivered.last().copied().unwrap_or(0),
        o.burst_done
    );
}

/// **The picture goes on through a burst**, and every event arrives once,
/// in order, within half a second of it. The control, every pending event
/// in every snapshot, stops the picture at the burst: the case is made.
#[test]
fn a_burst_of_events_bigger_than_a_datagram_does_not_stop_the_picture() {
    let control = fly(Fill::All, "");
    report("all pending (control)", &control);
    assert!(
        control.last_arrival < BURST_AT + 0.2 && control.burst_done.is_none(),
        "the control's picture went on: the burst did not overflow"
    );

    // The rest of a burst follows as the first is acknowledged: a round
    // trip or so a datagram's worth.
    for (link, within) in [("", 0.5), ("latency=75ms,jitter=10ms,loss=2%", 2.0)] {
        let o = fly(Fill::Fitted, link);
        let label = format!("fitted on '{link}'");
        report(&label, &o);
        assert!(
            o.last_arrival > RUN - 0.3,
            "{label}: the picture stopped at {:.2} s",
            o.last_arrival
        );
        assert_eq!(o.oversize, 0, "{label}: a snapshot over the budget");
        let done = o.burst_done.expect("the burst never arrived whole");
        assert!(
            done < BURST_AT + within,
            "{label}: the burst done at {done:.2} s"
        );
        let expected: Vec<u32> = (1..=*o.delivered.last().unwrap()).collect();
        assert_eq!(o.delivered, expected, "{label}: each event once, in order");
    }
}
