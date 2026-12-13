//! The transport: QUIC through `quinn`, on a thread of its own (ADR 0112).
//!
//! One connection per client carries unreliable **datagrams** (input,
//! snapshots) and one reliable ordered **stream** each way (handshake,
//! orders, chat, lobby), framed by length. TLS 1.3 on every connection,
//! the server's certificate pinned by fingerprint when the client knows it.
//!
//! The async runtime (`tokio`, current-thread) lives on the transport's own
//! thread. Callers on the game thread see a synchronous API: send by
//! connection id, and poll or wait for [`NetEvent`]s.
//!
//! Every socket is a [`ConditionedSocket`]: the link conditioner
//! ([`crate::conditioner`]) on what it sends and what it receives, and
//! counters of the bytes and datagrams that crossed it, which is how the
//! spike measured bytes on the wire.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::io::{self, IoSliceMut};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::rustls;
use quinn::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use quinn::rustls::crypto::CryptoProvider;
use quinn::rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime,
};
use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, Runtime, TokioRuntime, UdpPoller};
use tokio::sync::Notify;
use tokio::sync::mpsc as amp;

use crate::conditioner::{Conditioner, ConditionerStats, LinkSpec};
use crate::identity::{PROOF_LABEL, ServerCert, sha256};
use crate::limits::{Breach, Bucket, Gate, LimitCounters, LimitStats, Limits};

/// The ALPN protocol name: a client and server must agree on it.
pub const ALPN: &[u8] = b"mercs/1";
/// The largest reliable frame accepted.
pub const MAX_FRAME: usize = 1 << 20;

// ---------------------------------------------------------------- socket

/// Bytes and datagrams that crossed a socket, as the conditioner saw them
/// (sent counts what the transport handed down, before any loss).
#[derive(Debug, Default)]
pub struct SocketCounters {
    pub sent_datagrams: AtomicU64,
    pub sent_bytes: AtomicU64,
    pub received_datagrams: AtomicU64,
    pub received_bytes: AtomicU64,
}

impl SocketCounters {
    pub fn snapshot(&self) -> [u64; 4] {
        [
            self.sent_datagrams.load(Ordering::Relaxed),
            self.sent_bytes.load(Ordering::Relaxed),
            self.received_datagrams.load(Ordering::Relaxed),
            self.received_bytes.load(Ordering::Relaxed),
        ]
    }
}

#[derive(Clone)]
struct Outgoing {
    destination: SocketAddr,
    ecn: Option<quinn::udp::EcnCodepoint>,
    src_ip: Option<std::net::IpAddr>,
    bytes: Vec<u8>,
}

#[derive(Clone)]
struct Incoming {
    meta: RecvMeta,
    bytes: Vec<u8>,
}

struct Down {
    conditioner: Conditioner<Incoming>,
    timer: Pin<Box<tokio::time::Sleep>>,
    scratch: Vec<u8>,
}

struct Up {
    conditioner: Mutex<Conditioner<Outgoing>>,
    wake: Notify,
}

/// A UDP socket with the link conditioner on both directions and byte
/// counters. Built inside the transport's runtime; usable by `quinn` (it is
/// an [`AsyncUdpSocket`]) and by any other datagram protocol polled on the
/// same runtime (the spike's netcode-style alternative).
pub struct ConditionedSocket {
    inner: Arc<dyn AsyncUdpSocket>,
    up: Option<Arc<Up>>,
    down: Option<Mutex<Down>>,
    counters: Arc<SocketCounters>,
    /// Where STUN answers go instead of quinn (ADR 0160).
    side: Option<Arc<SideInbox>>,
}

// ---------------------------------------------------------------- the side

/// **STUN answers taken off the game port** before quinn sees them (ADR
/// 0160), for a query on another thread to read. At most
/// [`SideInbox::KEEP`] wait; older ones go first.
#[derive(Debug, Default)]
pub struct SideInbox {
    waiting: Mutex<std::collections::VecDeque<(Vec<u8>, SocketAddr)>>,
    arrived: std::sync::Condvar,
}

impl SideInbox {
    const KEEP: usize = 32;

    fn take(&self, bytes: &[u8], from: SocketAddr) {
        let mut w = self
            .waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if w.len() >= Self::KEEP {
            w.pop_front();
        }
        w.push_back((bytes.to_vec(), from));
        self.arrived.notify_all();
    }

    fn next(&self, wait: Duration) -> Option<(Vec<u8>, SocketAddr)> {
        let until = Instant::now() + wait;
        let mut w = self
            .waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(got) = w.pop_front() {
                return Some(got);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            w = self
                .arrived
                .wait_timeout(w, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
}

/// **The game port beside quinn** (ADR 0160): datagrams sent from the
/// server's own UDP port (a STUN query, a hole punch), and the STUN
/// answers that come back to it. Cheap to clone; usable from any thread.
#[derive(Clone)]
pub struct SidePort(Arc<SideShared>);

struct SideShared {
    inbox: Arc<SideInbox>,
    sends: amp::UnboundedSender<(Vec<u8>, SocketAddr)>,
    local: SocketAddr,
}

impl fmt::Debug for SidePort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SidePort")
            .field("local", &self.0.local)
            .finish_non_exhaustive()
    }
}

impl SidePort {
    /// The game port's own address.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.0.local
    }
}

impl crate::stun::Datagrams for SidePort {
    /// Queued for the transport's thread to send at once (an error only
    /// when the endpoint has stopped).
    fn send_to(&self, bytes: &[u8], to: SocketAddr) -> io::Result<()> {
        self.0
            .sends
            .send((bytes.to_vec(), to))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "the endpoint has stopped"))
    }

    /// The next STUN answer to reach the game port; nothing else comes
    /// here.
    fn recv_from(&self, buf: &mut [u8], wait: Duration) -> io::Result<Option<(usize, SocketAddr)>> {
        Ok(self.0.inbox.next(wait).map(|(bytes, from)| {
            let n = bytes.len().min(buf.len());
            buf[..n].copy_from_slice(&bytes[..n]);
            (n, from)
        }))
    }
}

/// Send what a [`SidePort`] queues, from `sock`, until every port is gone.
async fn side_sends(
    sock: Arc<ConditionedSocket>,
    mut sends: amp::UnboundedReceiver<(Vec<u8>, SocketAddr)>,
) {
    while let Some((bytes, to)) = sends.recv().await {
        // A failed send is a lost datagram, as on any link.
        let _ = sock.send_to(&bytes, to).await;
    }
}

/// The endpoint's configuration: QUIC's fixed bit never greased, so every
/// QUIC packet's first byte keeps its 0x40 and a STUN answer (first byte
/// under 0x40, RFC 7983) is told from it exactly (ADR 0160).
fn endpoint_config() -> quinn::EndpointConfig {
    let mut c = quinn::EndpointConfig::default();
    c.grease_quic_bit(false);
    c
}

impl fmt::Debug for ConditionedSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConditionedSocket")
            .field("inner", &self.inner)
            .field("conditioned", &self.up.is_some())
            .finish()
    }
}

impl ConditionedSocket {
    /// Wrap `socket`; `link` applies to each direction. Must be called on a
    /// tokio runtime (the send side's pump is a task).
    pub fn new(socket: UdpSocket, link: LinkSpec) -> io::Result<Arc<Self>> {
        Self::with_side(socket, link, None)
    }

    /// [`Self::new`], with the STUN answers it receives taken into `side`
    /// instead of handed to quinn (ADR 0160).
    pub fn with_side(
        socket: UdpSocket,
        link: LinkSpec,
        side: Option<Arc<SideInbox>>,
    ) -> io::Result<Arc<Self>> {
        let inner = TokioRuntime.wrap_udp_socket(socket)?;
        let counters = Arc::new(SocketCounters::default());
        if link.is_clear() {
            return Ok(Arc::new(Self {
                inner,
                up: None,
                down: None,
                counters,
                side,
            }));
        }
        let up = Arc::new(Up {
            conditioner: Mutex::new(Conditioner::new(link)),
            wake: Notify::new(),
        });
        let down_spec = LinkSpec {
            seed: link.seed.wrapping_add(0x5eed),
            ..link
        };
        let down = Mutex::new(Down {
            conditioner: Conditioner::new(down_spec),
            timer: Box::pin(tokio::time::sleep(Duration::ZERO)),
            scratch: vec![0u8; 64 * 1024],
        });
        tokio::spawn(pump(up.clone(), inner.clone()));
        Ok(Arc::new(Self {
            inner,
            up: Some(up),
            down: Some(down),
            counters,
            side,
        }))
    }

    /// Whether `bytes` from `from` is a STUN answer, taken aside if so.
    fn divert(&self, bytes: &[u8], from: SocketAddr) -> bool {
        match &self.side {
            Some(side) if crate::stun::is_response(bytes) => {
                side.take(bytes, from);
                true
            }
            _ => false,
        }
    }

    pub fn counters(&self) -> Arc<SocketCounters> {
        self.counters.clone()
    }

    /// What each direction's conditioner did: `(sent, received)`.
    pub fn conditioner_stats(&self) -> Option<(ConditionerStats, ConditionerStats)> {
        let up = self.up.as_ref()?.conditioner.lock().ok()?.stats();
        let down = self.down.as_ref()?.lock().ok()?.conditioner.stats();
        Some((up, down))
    }

    /// Send one datagram (for protocols other than QUIC), waiting for the
    /// socket to be writable when it is not.
    pub async fn send_to(&self, bytes: &[u8], destination: SocketAddr) -> io::Result<()> {
        let transmit = Transmit {
            destination,
            ecn: None,
            contents: bytes,
            segment_size: None,
            src_ip: None,
        };
        let mut poller: Option<Pin<Box<dyn UdpPoller>>> = None;
        loop {
            match self.try_send(&transmit) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    let p = poller.get_or_insert_with(|| self.inner.clone().create_io_poller());
                    std::future::poll_fn(|cx| p.as_mut().poll_writable(cx)).await?;
                }
                r => return r,
            }
        }
    }

    /// Receive one datagram (for protocols other than QUIC).
    pub async fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        std::future::poll_fn(|cx| {
            let mut meta = [RecvMeta::default()];
            let mut bufs = [IoSliceMut::new(buf)];
            match self.poll_recv(cx, &mut bufs, &mut meta) {
                Poll::Ready(Ok(_)) => Poll::Ready(Ok((meta[0].len, meta[0].addr))),
                Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
                Poll::Pending => Poll::Pending,
            }
        })
        .await
    }
}

/// Release the send side's held datagrams as they fall due.
///
/// A socket that is not yet writable answers `WouldBlock` (tokio learns a
/// new socket's readiness from its first event), so a due datagram waits
/// for writability rather than being dropped: the conditioner's loss is the
/// only loss.
async fn pump(up: Arc<Up>, inner: Arc<dyn AsyncUdpSocket>) {
    let mut poller = inner.clone().create_io_poller();
    loop {
        loop {
            let due = {
                let mut c = up.conditioner.lock().expect("conditioner lock");
                c.pop_due(Instant::now())
            };
            let Some(o) = due else { break };
            let t = Transmit {
                destination: o.destination,
                ecn: o.ecn,
                contents: &o.bytes,
                segment_size: None,
                src_ip: o.src_ip,
            };
            loop {
                match inner.try_send(&t) {
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        if std::future::poll_fn(|cx| poller.as_mut().poll_writable(cx))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    // Sent, or an error a real link would also lose it to.
                    _ => break,
                }
            }
        }
        let next = up.conditioner.lock().expect("conditioner lock").next_due();
        match next {
            Some(due) => {
                let _ = tokio::time::timeout_at(
                    tokio::time::Instant::from_std(due),
                    up.wake.notified(),
                )
                .await;
            }
            None => up.wake.notified().await,
        }
        if Arc::strong_count(&up) == 1 {
            return; // the socket is gone
        }
    }
}

impl AsyncUdpSocket for ConditionedSocket {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        self.inner.clone().create_io_poller()
    }

    fn try_send(&self, transmit: &Transmit) -> io::Result<()> {
        let seg = transmit
            .segment_size
            .unwrap_or(transmit.contents.len())
            .max(1);
        let n = transmit.contents.len().div_ceil(seg) as u64;
        self.counters.sent_datagrams.fetch_add(n, Ordering::Relaxed);
        self.counters
            .sent_bytes
            .fetch_add(transmit.contents.len() as u64, Ordering::Relaxed);
        let Some(up) = &self.up else {
            return self.inner.try_send(transmit);
        };
        let now = Instant::now();
        {
            let mut c = up.conditioner.lock().expect("conditioner lock");
            for chunk in transmit.contents.chunks(seg) {
                c.push(
                    now,
                    Outgoing {
                        destination: transmit.destination,
                        ecn: transmit.ecn,
                        src_ip: transmit.src_ip,
                        bytes: chunk.to_vec(),
                    },
                );
            }
        }
        up.wake.notify_one();
        Ok(())
    }

    fn poll_recv(
        &self,
        cx: &mut Context,
        bufs: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        let Some(down) = &self.down else {
            loop {
                let r = self.inner.poll_recv(cx, bufs, meta);
                let Poll::Ready(Ok(n)) = r else {
                    return r;
                };
                for m in &meta[..n] {
                    let k = m.len.div_ceil(m.stride.max(1)) as u64;
                    self.counters
                        .received_datagrams
                        .fetch_add(k, Ordering::Relaxed);
                    self.counters
                        .received_bytes
                        .fetch_add(m.len as u64, Ordering::Relaxed);
                }
                if self.side.is_none() {
                    return Poll::Ready(Ok(n));
                }
                // STUN answers aside (ADR 0160), the rest closed up.
                let mut kept = 0;
                for i in 0..n {
                    let m = meta[i];
                    let stride = m.stride.max(1);
                    if crate::stun::is_response(&bufs[i][..m.len.min(stride)]) {
                        for chunk in bufs[i][..m.len].chunks(stride) {
                            self.divert(chunk, m.addr);
                        }
                        continue;
                    }
                    if kept != i {
                        let (lo, hi) = bufs.split_at_mut(i);
                        lo[kept][..m.len].copy_from_slice(&hi[0][..m.len]);
                        meta[kept] = m;
                    }
                    kept += 1;
                }
                if kept > 0 {
                    return Poll::Ready(Ok(kept));
                }
                // All of it STUN: poll again, so the waker is registered
                // before Pending.
            }
        };
        let mut d = down.lock().expect("conditioner lock");
        let d = &mut *d;
        // Take everything the socket has into the conditioner.
        loop {
            let mut m = [RecvMeta::default()];
            let polled = {
                let mut b = [IoSliceMut::new(&mut d.scratch)];
                self.inner.poll_recv(cx, &mut b, &mut m)
            };
            match polled {
                Poll::Ready(Ok(n)) => {
                    let now = Instant::now();
                    for m in &m[..n] {
                        let stride = m.stride.max(1);
                        for chunk in d.scratch[..m.len].chunks(stride) {
                            self.counters
                                .received_datagrams
                                .fetch_add(1, Ordering::Relaxed);
                            self.counters
                                .received_bytes
                                .fetch_add(chunk.len() as u64, Ordering::Relaxed);
                            if self.divert(chunk, m.addr) {
                                continue;
                            }
                            let mut meta = *m;
                            meta.len = chunk.len();
                            meta.stride = chunk.len();
                            d.conditioner.push(
                                now,
                                Incoming {
                                    meta,
                                    bytes: chunk.to_vec(),
                                },
                            );
                        }
                    }
                }
                Poll::Ready(Err(e)) => {
                    // Windows reports an ICMP port-unreachable for an
                    // earlier send as a receive error; the caller decides.
                    return Poll::Ready(Err(e));
                }
                Poll::Pending => break,
            }
        }
        // Hand over what is due.
        let now = Instant::now();
        let mut count = 0;
        while count < bufs.len().min(meta.len()) {
            let Some(p) = d.conditioner.pop_due(now) else {
                break;
            };
            let n = p.bytes.len().min(bufs[count].len());
            bufs[count][..n].copy_from_slice(&p.bytes[..n]);
            meta[count] = p.meta;
            meta[count].len = n;
            meta[count].stride = n;
            count += 1;
        }
        if count > 0 {
            return Poll::Ready(Ok(count));
        }
        if let Some(due) = d.conditioner.next_due() {
            d.timer.as_mut().reset(tokio::time::Instant::from_std(due));
            if d.timer.as_mut().poll(cx).is_ready() {
                cx.waker().wake_by_ref();
            }
        }
        Poll::Pending
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    fn may_fragment(&self) -> bool {
        self.inner.may_fragment()
    }
}

// ---------------------------------------------------------------- config

/// The congestion controller for a connection.
///
/// The default is [`Congestion::GAME`]: the spike (ADR 0112) measured plain
/// CUBIC holding snapshot-sized datagrams back at 150 ms and 2 % loss
/// (an application-limited sender's window never grows past its initial
/// 12,000 bytes and shrinks on each loss), while a floor under it removes
/// that and keeps the backing-off for traffic above the floor. BBR also
/// removed it, but `quinn` marks its BBR experimental.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Congestion {
    Cubic,
    NewReno,
    Bbr,
    /// CUBIC with its window never below `floor` bytes: a game's own send
    /// rate (snapshots, input) is never throttled by losses it did not
    /// cause, while bulk traffic above the floor still backs off.
    CubicFloor {
        floor: u64,
    },
}

impl Congestion {
    /// CUBIC over a 64 KiB floor: a 1,100-byte snapshot 60 times a second
    /// with up to a second of round trip, or 30 a second at 2 KB.
    pub const GAME: Self = Self::CubicFloor { floor: 64 * 1024 };
}

impl Default for Congestion {
    fn default() -> Self {
        Self::GAME
    }
}

/// A congestion controller whose window never falls below a floor.
#[derive(Debug)]
struct FloorFactory {
    floor: u64,
}

impl quinn::congestion::ControllerFactory for FloorFactory {
    fn build(
        self: Arc<Self>,
        now: Instant,
        current_mtu: u16,
    ) -> Box<dyn quinn::congestion::Controller> {
        let inner = Arc::new(quinn::congestion::CubicConfig::default()).build(now, current_mtu);
        Box::new(Floor {
            inner,
            floor: self.floor,
        })
    }
}

struct Floor {
    inner: Box<dyn quinn::congestion::Controller>,
    floor: u64,
}

impl quinn::congestion::Controller for Floor {
    fn on_sent(&mut self, now: Instant, bytes: u64, last_packet_number: u64) {
        self.inner.on_sent(now, bytes, last_packet_number);
    }

    fn on_ack(
        &mut self,
        now: Instant,
        sent: Instant,
        bytes: u64,
        app_limited: bool,
        rtt: &quinn_proto::RttEstimator,
    ) {
        self.inner.on_ack(now, sent, bytes, app_limited, rtt);
    }

    fn on_end_acks(
        &mut self,
        now: Instant,
        in_flight: u64,
        app_limited: bool,
        largest_packet_num_acked: Option<u64>,
    ) {
        self.inner
            .on_end_acks(now, in_flight, app_limited, largest_packet_num_acked);
    }

    fn on_congestion_event(
        &mut self,
        now: Instant,
        sent: Instant,
        is_persistent_congestion: bool,
        lost_bytes: u64,
    ) {
        self.inner
            .on_congestion_event(now, sent, is_persistent_congestion, lost_bytes);
    }

    fn on_mtu_update(&mut self, new_mtu: u16) {
        self.inner.on_mtu_update(new_mtu);
    }

    fn window(&self) -> u64 {
        self.inner.window().max(self.floor)
    }

    fn clone_box(&self) -> Box<dyn quinn::congestion::Controller> {
        Box::new(Floor {
            inner: self.inner.clone_box(),
            floor: self.floor,
        })
    }

    fn initial_window(&self) -> u64 {
        self.inner.initial_window().max(self.floor)
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }
}

/// Settings for a transport.
#[derive(Debug, Clone, Copy)]
pub struct TransportOptions {
    /// The link conditioner on this end's socket.
    pub link: LinkSpec,
    pub congestion: Congestion,
    /// A connection silent this long is closed.
    pub idle_timeout: Duration,
    pub keep_alive: Duration,
    /// **What a server lets each client send** (ADR 0143); a client's
    /// endpoint keeps none.
    pub limits: Limits,
}

impl Default for TransportOptions {
    fn default() -> Self {
        Self {
            link: LinkSpec::default(),
            congestion: Congestion::GAME,
            idle_timeout: Duration::from_secs(10),
            keep_alive: Duration::from_secs(1),
            limits: Limits::default(),
        }
    }
}

fn transport_config(o: &TransportOptions) -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.max_idle_timeout(Some(
        o.idle_timeout
            .try_into()
            .expect("an idle timeout within QUIC's range"),
    ));
    t.keep_alive_interval(Some(o.keep_alive));
    t.datagram_receive_buffer_size(Some(1 << 20));
    t.datagram_send_buffer_size(1 << 20);
    // One stream each way is all the game opens (the client's); a peer may
    // open no more.
    t.max_concurrent_bidi_streams(1u32.into());
    t.max_concurrent_uni_streams(0u32.into());
    match o.congestion {
        Congestion::Cubic => {
            t.congestion_controller_factory(Arc::new(quinn::congestion::CubicConfig::default()));
        }
        Congestion::NewReno => {
            t.congestion_controller_factory(Arc::new(quinn::congestion::NewRenoConfig::default()));
        }
        Congestion::Bbr => {
            t.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
        }
        Congestion::CubicFloor { floor } => {
            t.congestion_controller_factory(Arc::new(FloorFactory { floor }));
        }
    }
    Arc::new(t)
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// **What the client's check says of a certificate other than the one
/// pinned**, as the connection's error carries it
/// ([`certificate_refused`]).
pub const CERTIFICATE_NOT_PINNED: &str = "the server's certificate is not the one listed for it";

/// **Whether a connection failed on the pinned certificate**: the server
/// presented another ([`CERTIFICATE_NOT_PINNED`]), not an unreachable
/// address or a closed port.
#[must_use]
pub fn certificate_refused(error: &io::Error) -> bool {
    error.to_string().contains(CERTIFICATE_NOT_PINNED)
}

/// Accepts the server certificate whose SHA-256 is `expected`, or any
/// certificate when `expected` is `None` (a direct connect to an address
/// typed by hand, until the listing supplies a fingerprint). The handshake
/// signature is checked either way, so the server holds the certificate's
/// key.
#[derive(Debug)]
struct PinnedFingerprint {
    expected: Option<[u8; 32]>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedFingerprint {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.expected {
            Some(fp) if sha256(end_entity) != fp => {
                Err(rustls::Error::General(CERTIFICATE_NOT_PINNED.into()))
            }
            _ => Ok(ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn server_config(cert: &ServerCert, o: &TransportOptions) -> io::Result<quinn::ServerConfig> {
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.key_der.clone()));
    let mut tls = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(cert.cert_der.clone())], key)
        .map_err(io::Error::other)?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicServerConfig::try_from(tls).map_err(io::Error::other)?;
    let mut sc = quinn::ServerConfig::with_crypto(Arc::new(quic));
    sc.transport_config(transport_config(o));
    Ok(sc)
}

fn client_config(
    fingerprint: Option<[u8; 32]>,
    o: &TransportOptions,
) -> io::Result<quinn::ClientConfig> {
    let p = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(p.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedFingerprint {
            expected: fingerprint,
            provider: p,
        }))
        .with_no_client_auth();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let quic = QuicClientConfig::try_from(tls).map_err(io::Error::other)?;
    let mut cc = quinn::ClientConfig::new(Arc::new(quic));
    cc.transport_config(transport_config(o));
    Ok(cc)
}

// ---------------------------------------------------------------- events

/// A connection, numbered by the endpoint from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnId(pub u64);

/// What the transport reports to the game thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    /// A connection completed its handshake. `keying_material` is the TLS
    /// session's exported secret the identity proof signs (the same on both
    /// ends).
    Connected {
        conn: ConnId,
        keying_material: [u8; 32],
    },
    Datagram {
        conn: ConnId,
        bytes: Vec<u8>,
    },
    Reliable {
        conn: ConnId,
        bytes: Vec<u8>,
    },
    Disconnected {
        conn: ConnId,
        reason: String,
    },
}

/// A connection's figures from the QUIC stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinkStats {
    pub rtt: Duration,
    pub min_rtt: Duration,
    pub cwnd: u64,
    pub congestion_events: u64,
    pub lost_packets: u64,
    pub sent_packets: u64,
    pub udp_tx_datagrams: u64,
    pub udp_tx_bytes: u64,
    pub udp_rx_datagrams: u64,
    pub udp_rx_bytes: u64,
    pub datagram_frames_tx: u64,
    pub datagram_frames_rx: u64,
    pub max_datagram: Option<usize>,
}

enum Command {
    Datagram(ConnId, Vec<u8>),
    Reliable(ConnId, Vec<u8>),
    Close(ConnId, String),
    Shutdown,
}

struct Conn {
    connection: quinn::Connection,
    frames: amp::UnboundedSender<Vec<u8>>,
}

type Conns = Arc<Mutex<HashMap<ConnId, Conn>>>;

/// The shared machinery of a server and a client: the thread, its command
/// queue and its event queue.
struct Endpoint {
    commands: amp::UnboundedSender<Command>,
    events: mpsc::Receiver<NetEvent>,
    local_addr: SocketAddr,
    counters: Arc<SocketCounters>,
    /// The connections, shared with the transport's thread: a
    /// connection's figures are read here without a round trip to it.
    conns: Conns,
    thread: Option<JoinHandle<()>>,
}

impl Endpoint {
    fn send(&self, c: Command) {
        let _ = self.commands.send(c);
    }

    /// A connection's figures, read from quinn's own (a lock, no wait on
    /// the transport's thread: the match's thread asks them four times a
    /// second for the server's status, ADR 0154).
    fn stats(&self, conn: ConnId) -> Option<LinkStats> {
        self.conns
            .lock()
            .expect("conns")
            .get(&conn)
            .map(|c| stats_of(&c.connection))
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn stats_of(c: &quinn::Connection) -> LinkStats {
    let s = c.stats();
    LinkStats {
        rtt: s.path.rtt,
        min_rtt: s.path.min_rtt,
        cwnd: s.path.cwnd,
        congestion_events: s.path.congestion_events,
        lost_packets: s.path.lost_packets,
        sent_packets: s.path.sent_packets,
        udp_tx_datagrams: s.udp_tx.datagrams,
        udp_tx_bytes: s.udp_tx.bytes,
        udp_rx_datagrams: s.udp_rx.datagrams,
        udp_rx_bytes: s.udp_rx.bytes,
        datagram_frames_tx: s.frame_tx.datagram,
        datagram_frames_rx: s.frame_rx.datagram,
        max_datagram: c.max_datagram_size(),
    }
}

/// **A server's limits on one connection** ([`crate::limits`]): its
/// address, and the door it holds a place at until it is dropped.
struct Guard {
    gate: Arc<Mutex<Gate>>,
    counters: Arc<LimitCounters>,
    ip: IpAddr,
    limits: Limits,
}

impl Guard {
    /// **A breach**: the connection closed, saying why, and its address
    /// held off.
    fn breach(&self, connection: &quinn::Connection, why: Breach) {
        self.gate
            .lock()
            .expect("the gate")
            .hold_off(self.ip, Instant::now());
        LimitCounters::count(&self.counters.closed);
        LimitCounters::count(&self.counters.held_off);
        connection.close(1u32.into(), why.reason().as_bytes());
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.gate.lock().expect("the gate").release(self.ip);
    }
}

/// **Put a connection where the command loop finds it**, returning the
/// queue its outgoing frames wait in for [`serve_connection`]'s writer.
///
/// A client registers before [`Client::connect`] returns: the game may send
/// at once, and on the transport's one-thread runtime the command loop can
/// take those commands before a spawned task has run, so a command for a
/// connection not yet registered would be dropped.
fn register(id: ConnId, connection: &quinn::Connection, conns: &Conns) -> Frames {
    let (frames_tx, frames_rx) = amp::unbounded_channel::<Vec<u8>>();
    conns.lock().expect("conns").insert(
        id,
        Conn {
            connection: connection.clone(),
            frames: frames_tx,
        },
    );
    frames_rx
}

/// The outgoing frames of one connection, as [`register`] queues them.
type Frames = amp::UnboundedReceiver<Vec<u8>>;

/// Run one connection, [`register`]ed: its datagrams and stream frames up
/// to the game thread, its outgoing frames down the stream. With a `guard`
/// (a server's), its rates and frame sizes are held to the guard's limits.
#[allow(clippy::too_many_arguments)]
async fn serve_connection(
    id: ConnId,
    connection: quinn::Connection,
    send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    mut frames_rx: Frames,
    conns: Conns,
    events: mpsc::Sender<NetEvent>,
    guard: Option<Arc<Guard>>,
) {
    let mut keying_material = [0u8; 32];
    let _ = connection.export_keying_material(&mut keying_material, PROOF_LABEL, b"");
    let _ = events.send(NetEvent::Connected {
        conn: id,
        keying_material,
    });
    // Writer: length-prefixed frames, in order.
    let mut send = send;
    let writer = tokio::spawn(async move {
        while let Some(f) = frames_rx.recv().await {
            let len = (f.len() as u32).to_le_bytes();
            if send.write_all(&len).await.is_err() || send.write_all(&f).await.is_err() {
                break;
            }
        }
    });
    // Reader of the stream.
    let ev = events.clone();
    let reader_guard = guard.clone();
    let reader_connection = connection.clone();
    let stream_reader = tokio::spawn(async move {
        let mut len = [0u8; 4];
        let max_frame = reader_guard
            .as_ref()
            .map_or(MAX_FRAME, |g| g.limits.max_frame_in.min(MAX_FRAME));
        let mut frames = reader_guard.as_ref().map(|g| {
            let rate = g.limits.frames_per_second;
            Bucket::new(rate, rate * 2.0, Instant::now())
        });
        loop {
            if recv.read_exact(&mut len).await.is_err() {
                break;
            }
            let n = u32::from_le_bytes(len) as usize;
            if n > max_frame {
                if let Some(g) = &reader_guard {
                    g.breach(&reader_connection, Breach::FrameSize);
                }
                break;
            }
            if n == 0 {
                continue; // the opening frame
            }
            if let (Some(g), Some(b)) = (&reader_guard, frames.as_mut())
                && !b.take(Instant::now())
            {
                g.breach(&reader_connection, Breach::Frames);
                break;
            }
            let mut buf = vec![0u8; n];
            if recv.read_exact(&mut buf).await.is_err() {
                break;
            }
            if ev
                .send(NetEvent::Reliable {
                    conn: id,
                    bytes: buf,
                })
                .is_err()
            {
                break;
            }
        }
    });
    // Datagrams, until the connection ends.
    let mut datagrams = guard.as_ref().map(|g| {
        let rate = g.limits.datagrams_per_second;
        Bucket::new(rate, rate, Instant::now())
    });
    let mut dropped = 0u64;
    let reason = loop {
        match connection.read_datagram().await {
            Ok(b) => {
                if let (Some(g), Some(bucket)) = (&guard, datagrams.as_mut())
                    && !bucket.take(Instant::now())
                {
                    LimitCounters::count(&g.counters.datagrams_dropped);
                    dropped += 1;
                    if dropped > g.limits.datagram_flood {
                        g.breach(&connection, Breach::Datagrams);
                    }
                    continue;
                }
                if events
                    .send(NetEvent::Datagram {
                        conn: id,
                        bytes: b.to_vec(),
                    })
                    .is_err()
                {
                    break "the game stopped listening".to_owned();
                }
            }
            Err(e) => break e.to_string(),
        }
    };
    writer.abort();
    stream_reader.abort();
    conns.lock().expect("conns").remove(&id);
    let _ = events.send(NetEvent::Disconnected { conn: id, reason });
}

/// Carry out the game thread's commands until it shuts the endpoint down.
async fn command_loop(mut commands: amp::UnboundedReceiver<Command>, conns: Conns) {
    while let Some(c) = commands.recv().await {
        match c {
            Command::Datagram(id, bytes) => {
                if let Some(c) = conns.lock().expect("conns").get(&id) {
                    // Too large or no peer support: dropped, as a datagram may be.
                    let _ = c.connection.send_datagram(bytes.into());
                }
            }
            Command::Reliable(id, bytes) => {
                if let Some(c) = conns.lock().expect("conns").get(&id) {
                    let _ = c.frames.send(bytes);
                }
            }
            Command::Close(id, reason) => {
                if let Some(c) = conns.lock().expect("conns").get(&id) {
                    c.connection.close(0u32.into(), reason.as_bytes());
                }
            }
            Command::Shutdown => break,
        }
    }
    for c in conns.lock().expect("conns").values() {
        c.connection.close(0u32.into(), b"shutdown");
    }
}

fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

// ---------------------------------------------------------------- server

/// A listening endpoint: accepts clients, and sends to each by id.
pub struct Server {
    endpoint: Endpoint,
    fingerprint: [u8; 32],
    limited: Arc<LimitCounters>,
    side: SidePort,
}

impl Server {
    /// Listen on `addr` (tests pass `127.0.0.1:0`; a match server UDP
    /// 47100) with `cert`, on a thread of its own, holding each client to
    /// `options.limits`.
    pub fn bind(
        addr: SocketAddr,
        cert: &ServerCert,
        options: TransportOptions,
    ) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        let local_addr = socket.local_addr()?;
        let config = server_config(cert, &options)?;
        let inbox = Arc::new(SideInbox::default());
        let (side_tx, side_rx) = amp::unbounded_channel();
        let side = SidePort(Arc::new(SideShared {
            inbox: inbox.clone(),
            sends: side_tx,
            local: local_addr,
        }));
        let (commands, commands_rx) = amp::unbounded_channel();
        let (events_tx, events) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel::<io::Result<Arc<SocketCounters>>>();
        let limited = Arc::new(LimitCounters::default());
        let gate = Arc::new(Mutex::new(Gate::new(options.limits)));
        let accept_limited = limited.clone();
        let conns: Conns = Arc::default();
        let thread_conns = conns.clone();
        let thread = std::thread::Builder::new()
            .name("mercs-net server".into())
            .spawn(move || {
                let rt = match runtime() {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                rt.block_on(async move {
                    let sock = match ConditionedSocket::with_side(socket, options.link, Some(inbox))
                    {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                            return;
                        }
                    };
                    let counters = sock.counters();
                    let side_task = tokio::spawn(side_sends(sock.clone(), side_rx));
                    let endpoint = match quinn::Endpoint::new_with_abstract_socket(
                        endpoint_config(),
                        Some(config),
                        sock,
                        Arc::new(TokioRuntime),
                    ) {
                        Ok(e) => e,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                            return;
                        }
                    };
                    let _ = ready_tx.send(Ok(counters));
                    let conns = thread_conns;
                    let ep = endpoint.clone();
                    let accept_conns = conns.clone();
                    let accept = tokio::spawn(async move {
                        let mut next = 1u64;
                        while let Some(incoming) = ep.accept().await {
                            // The door first: a refused connection costs
                            // no handshake (ADR 0143).
                            let ip = incoming.remote_address().ip();
                            let admitted = gate.lock().expect("the gate").admit(ip, Instant::now());
                            if let Err(why) = admitted {
                                LimitCounters::count(&accept_limited.refused);
                                if why == Breach::Joins {
                                    LimitCounters::count(&accept_limited.held_off);
                                }
                                incoming.refuse();
                                continue;
                            }
                            let guard = Arc::new(Guard {
                                gate: gate.clone(),
                                counters: accept_limited.clone(),
                                ip,
                                limits: options.limits,
                            });
                            let id = ConnId(next);
                            next += 1;
                            let conns = accept_conns.clone();
                            let events = events_tx.clone();
                            tokio::spawn(async move {
                                let Ok(connection) = incoming.await else {
                                    return;
                                };
                                let Ok((send, recv)) = connection.accept_bi().await else {
                                    return;
                                };
                                let frames = register(id, &connection, &conns);
                                serve_connection(
                                    id,
                                    connection,
                                    send,
                                    recv,
                                    frames,
                                    conns,
                                    events,
                                    Some(guard),
                                )
                                .await;
                            });
                        }
                    });
                    command_loop(commands_rx, conns).await;
                    accept.abort();
                    side_task.abort();
                    endpoint.close(0u32.into(), b"shutdown");
                    let _ = tokio::time::timeout(Duration::from_millis(500), endpoint.wait_idle())
                        .await;
                });
            })?;
        let counters = ready_rx
            .recv()
            .map_err(|_| io::Error::other("the transport thread ended"))??;
        Ok(Self {
            endpoint: Endpoint {
                commands,
                events,
                local_addr,
                counters,
                conns,
                thread: Some(thread),
            },
            fingerprint: cert.fingerprint(),
            limited,
            side,
        })
    }

    /// **The game port beside quinn** (ADR 0160): STUN queries and hole
    /// punches from the server's own UDP port.
    #[must_use]
    pub fn side(&self) -> SidePort {
        self.side.clone()
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.endpoint.local_addr
    }

    /// What the limits refused, dropped and closed so far (ADR 0143).
    #[must_use]
    pub fn limit_stats(&self) -> LimitStats {
        self.limited.snapshot()
    }

    /// The certificate's fingerprint, for the listing and discovery.
    pub fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint
    }

    pub fn send_datagram(&self, conn: ConnId, bytes: Vec<u8>) {
        self.endpoint.send(Command::Datagram(conn, bytes));
    }

    pub fn send_reliable(&self, conn: ConnId, bytes: Vec<u8>) {
        self.endpoint.send(Command::Reliable(conn, bytes));
    }

    pub fn disconnect(&self, conn: ConnId, reason: &str) {
        self.endpoint.send(Command::Close(conn, reason.to_owned()));
    }

    /// The next event, if one is waiting.
    pub fn poll(&self) -> Option<NetEvent> {
        self.endpoint.events.try_recv().ok()
    }

    /// The next event, waiting up to `timeout`.
    pub fn wait(&self, timeout: Duration) -> Option<NetEvent> {
        self.endpoint.events.recv_timeout(timeout).ok()
    }

    pub fn stats(&self, conn: ConnId) -> Option<LinkStats> {
        self.endpoint.stats(conn)
    }

    /// The socket's own counts: `[sent datagrams, sent bytes, received
    /// datagrams, received bytes]`, UDP payload only.
    pub fn socket_counters(&self) -> [u64; 4] {
        self.endpoint.counters.snapshot()
    }
}

// ---------------------------------------------------------------- client

/// A connection to one server.
pub struct Client {
    endpoint: Endpoint,
    keying_material: [u8; 32],
    connect_time: Duration,
    server_fingerprint: [u8; 32],
}

/// The connection is always number 1 on a client.
const CLIENT_CONN: ConnId = ConnId(1);

impl Client {
    /// Connect to `server`, blocking until the QUIC handshake completes or
    /// fails. `fingerprint` pins the server's certificate.
    pub fn connect(
        server: SocketAddr,
        fingerprint: Option<[u8; 32]>,
        options: TransportOptions,
    ) -> io::Result<Self> {
        let socket = UdpSocket::bind(Self::bind_for(server))?;
        Self::connect_on(socket, server, fingerprint, options)
    }

    /// **Where a client's socket binds to reach `server`**: the loopback
    /// for a loopback IPv4 server (no firewall prompt), else any address
    /// of its family, port chosen by the system.
    #[must_use]
    pub fn bind_for(server: SocketAddr) -> SocketAddr {
        if server.ip().is_loopback() && server.is_ipv4() {
            "127.0.0.1:0".parse().expect("an address")
        } else if server.is_ipv4() {
            "0.0.0.0:0".parse().expect("an address")
        } else {
            "[::]:0".parse().expect("an address")
        }
    }

    /// [`Self::connect`] on a socket already bound: the one a STUN query
    /// and a hole punch went out of (ADR 0160), so the server's NAT holds
    /// the way open for it.
    pub fn connect_on(
        socket: UdpSocket,
        server: SocketAddr,
        fingerprint: Option<[u8; 32]>,
        options: TransportOptions,
    ) -> io::Result<Self> {
        let local_addr = socket.local_addr()?;
        let config = client_config(fingerprint, &options)?;
        let (commands, commands_rx) = amp::unbounded_channel();
        let (events_tx, events) = mpsc::channel();
        type Ready = io::Result<(Arc<SocketCounters>, [u8; 32], Duration, [u8; 32])>;
        let (ready_tx, ready_rx) = mpsc::channel::<Ready>();
        let conns: Conns = Arc::default();
        let thread_conns = conns.clone();
        let thread = std::thread::Builder::new()
            .name("mercs-net client".into())
            .spawn(move || {
                let rt = match runtime() {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                rt.block_on(async move {
                    let fail = |e: io::Error| {
                        let _ = ready_tx.send(Err(e));
                    };
                    let sock = match ConditionedSocket::new(socket, options.link) {
                        Ok(s) => s,
                        Err(e) => return fail(e),
                    };
                    let counters = sock.counters();
                    let mut endpoint = match quinn::Endpoint::new_with_abstract_socket(
                        endpoint_config(),
                        None,
                        sock,
                        Arc::new(TokioRuntime),
                    ) {
                        Ok(e) => e,
                        Err(e) => return fail(e),
                    };
                    endpoint.set_default_client_config(config);
                    let started = Instant::now();
                    let connecting = match endpoint.connect(server, "mercs-server") {
                        Ok(c) => c,
                        Err(e) => return fail(io::Error::other(e)),
                    };
                    let connection = match connecting.await {
                        Ok(c) => c,
                        Err(e) => return fail(io::Error::new(io::ErrorKind::ConnectionRefused, e)),
                    };
                    let (mut send, recv) = match connection.open_bi().await {
                        Ok(s) => s,
                        Err(e) => return fail(io::Error::other(e)),
                    };
                    // A stream is announced to the peer by its first bytes:
                    // an empty frame opens it at once, so the server can
                    // accept it before the game sends anything. The
                    // receiver drops empty frames.
                    if let Err(e) = send.write_all(&0u32.to_le_bytes()).await {
                        return fail(io::Error::other(e));
                    }
                    let connect_time = started.elapsed();
                    let mut ekm = [0u8; 32];
                    let _ = connection.export_keying_material(&mut ekm, PROOF_LABEL, b"");
                    let fingerprint = connection
                        .peer_identity()
                        .and_then(|id| id.downcast::<Vec<CertificateDer<'static>>>().ok())
                        .and_then(|certs| certs.first().map(|c| sha256(c)))
                        .unwrap_or_default();
                    // Registered before `connect` returns, so the game's
                    // first sends find it (see `register`).
                    let conns = thread_conns;
                    let frames = register(CLIENT_CONN, &connection, &conns);
                    let _ = ready_tx.send(Ok((counters, ekm, connect_time, fingerprint)));
                    let serve = tokio::spawn(serve_connection(
                        CLIENT_CONN,
                        connection,
                        send,
                        recv,
                        frames,
                        conns.clone(),
                        events_tx,
                        None,
                    ));
                    command_loop(commands_rx, conns).await;
                    serve.abort();
                    endpoint.close(0u32.into(), b"shutdown");
                    let _ = tokio::time::timeout(Duration::from_millis(500), endpoint.wait_idle())
                        .await;
                });
            })?;
        let (counters, keying_material, connect_time, server_fingerprint) = ready_rx
            .recv()
            .map_err(|_| io::Error::other("the transport thread ended"))??;
        let client = Self {
            endpoint: Endpoint {
                commands,
                events,
                local_addr,
                counters,
                conns,
                thread: Some(thread),
            },
            keying_material,
            connect_time,
            server_fingerprint,
        };
        // The client's own Connected event says nothing the caller lacks.
        Ok(client)
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.endpoint.local_addr
    }

    /// The TLS session's exported secret, which the identity proof signs.
    pub fn keying_material(&self) -> [u8; 32] {
        self.keying_material
    }

    /// How long the QUIC and TLS handshake took.
    pub fn connect_time(&self) -> Duration {
        self.connect_time
    }

    /// SHA-256 of the certificate the server presented: what a client
    /// keeps to pin it next time (`book::ServerBook`).
    pub fn server_fingerprint(&self) -> [u8; 32] {
        self.server_fingerprint
    }

    pub fn send_datagram(&self, bytes: Vec<u8>) {
        self.endpoint.send(Command::Datagram(CLIENT_CONN, bytes));
    }

    pub fn send_reliable(&self, bytes: Vec<u8>) {
        self.endpoint.send(Command::Reliable(CLIENT_CONN, bytes));
    }

    pub fn disconnect(&self, reason: &str) {
        self.endpoint
            .send(Command::Close(CLIENT_CONN, reason.to_owned()));
    }

    /// The next event, if one is waiting. The client's own `Connected`
    /// event is skipped.
    pub fn poll(&self) -> Option<NetEvent> {
        loop {
            match self.endpoint.events.try_recv().ok()? {
                NetEvent::Connected { .. } => continue,
                e => return Some(e),
            }
        }
    }

    pub fn wait(&self, timeout: Duration) -> Option<NetEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.endpoint.events.recv_timeout(left).ok()? {
                NetEvent::Connected { .. } => continue,
                e => return Some(e),
            }
        }
    }

    pub fn stats(&self) -> Option<LinkStats> {
        self.endpoint.stats(CLIENT_CONN)
    }

    pub fn socket_counters(&self) -> [u64; 4] {
        self.endpoint.counters.snapshot()
    }
}
