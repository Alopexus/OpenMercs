//! **The hole-punching rendezvous** (ADR 0160; PROTOCOL.md, `GET
//! /v1/servers/{id}/connect`): the server's socket, open while it is
//! listed, on which the master passes it each joining client's public
//! address; and a joining client's one exchange, its own public address
//! for the server's.
//!
//! - [`Master::open_rendezvous`] signs the upgrade and waits for `ready`;
//!   [`ServerSocket::next`] gives the master's messages ([`ServerEvent`]),
//!   sending the protocol's `ping` every [`PING_EVERY`] on the way.
//! - [`Master::introduce`]: a client's socket, its `punch` with the
//!   address STUN gave it, and the master's answer ([`Introduction`]).
//! - [`StandIn`]: a loopback master with the rendezvous, for tests (the
//!   real Worker under `wrangler dev` is the other evidence).

use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::master::{Listing, Master, MasterError, answer};
use crate::protocol::{SIGNATURE_HEADER, TIMESTAMP_HEADER};
use crate::ws::{self, Message, WebSocket, WsError};

/// How often the server's socket says `ping` (the master answers `pong`
/// for nothing; a router's or proxy's idle timer stays fed).
pub const PING_EVERY: Duration = Duration::from_secs(30);
/// How long a joining client waits for `ready` and then the answer.
pub const INTRODUCTION_WAIT: Duration = Duration::from_secs(10);

/// **What went wrong** at the rendezvous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RendezvousError {
    /// The master not reached, or the upgrade refused: as any call's
    /// (`not_found`, `server_not_listening`, `rate_limited`, ...).
    Master(MasterError),
    /// The master's error message on the socket: its code and message
    /// (`address_mismatch`, `rate_limited`, `idle`, ...).
    Error { code: String, message: String },
    /// The socket closed or broke, or the master said something this side
    /// does not read.
    Closed(String),
}

impl RendezvousError {
    /// The master's code, when it gave one.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Master(e) => e.code().map(crate::protocol::ErrorCode::as_str),
            Self::Error { code, .. } => Some(code),
            Self::Closed(_) => None,
        }
    }
}

impl fmt::Display for RendezvousError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Master(e) => write!(f, "{e}"),
            Self::Error { code, message } => write!(f, "{code}: {message}"),
            Self::Closed(why) => write!(f, "the rendezvous socket closed: {why}"),
        }
    }
}

impl std::error::Error for RendezvousError {}

impl From<WsError> for RendezvousError {
    fn from(e: WsError) -> Self {
        match e {
            WsError::Http(h) => Self::Master(MasterError::Http(h)),
            WsError::Refused(r) => {
                Self::Master(answer::<serde_json::Value>(&r, 101).err().unwrap_or(
                    MasterError::Unexpected {
                        status: r.status,
                        body: String::new(),
                    },
                ))
            }
            other => Self::Closed(other.to_string()),
        }
    }
}

/// **What the master tells a listed server** on its socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerEvent {
    /// A client joining: send to `client` from the game port at once.
    Punch { token: String, client: SocketAddr },
    /// A newer socket for the same id took over (the master closes this).
    Replaced,
    /// The entry is gone: `removed`, `expired`, `banned` or `replaced`.
    Removed { reason: String },
}

/// **What the master answers a joining client**: where the server is, and
/// its certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Introduction {
    pub token: String,
    pub server: SocketAddr,
    pub fingerprint: [u8; 32],
}

fn json(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text).ok()
}

fn field<'a>(v: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    v.get(name).and_then(serde_json::Value::as_str)
}

/// The path of a server's rendezvous.
fn connect_path(id: &str) -> String {
    format!("/v1/servers/{id}/connect")
}

/// Wait for `{"type":"ready","role":<role>}`.
fn ready(ws: &mut WebSocket, role: &str) -> Result<(), RendezvousError> {
    let until = Instant::now() + INTRODUCTION_WAIT;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(RendezvousError::Closed("no ready from the master".into()));
        }
        match ws.recv(left)? {
            Some(Message::Text(t)) => {
                let v = json(&t);
                match v.as_ref().and_then(|v| field(v, "type")) {
                    Some("ready") if v.as_ref().and_then(|v| field(v, "role")) == Some(role) => {
                        return Ok(());
                    }
                    Some("error") => return Err(error_of(v.as_ref())),
                    _ => {}
                }
            }
            Some(Message::Close(code, reason)) => {
                return Err(RendezvousError::Closed(format!(
                    "{} {reason}",
                    code.unwrap_or(0)
                )));
            }
            Some(Message::Binary(_)) | None => {}
        }
    }
}

fn error_of(v: Option<&serde_json::Value>) -> RendezvousError {
    RendezvousError::Error {
        code: v.and_then(|v| field(v, "code")).unwrap_or("").to_owned(),
        message: v.and_then(|v| field(v, "message")).unwrap_or("").to_owned(),
    }
}

impl Master {
    /// **A listed server's rendezvous socket**, its upgrade signed with
    /// `listing`'s secret (a fresh timestamp), open once the master says
    /// `ready`.
    pub fn open_rendezvous(&self, listing: &mut Listing) -> Result<ServerSocket, RendezvousError> {
        let path = connect_path(&listing.id);
        let signed_path = format!("{}{path}", self.url().path);
        let (timestamp, signature) = listing.sign("GET", &signed_path, b"");
        let headers = [
            (TIMESTAMP_HEADER, timestamp.as_str()),
            (SIGNATURE_HEADER, signature.as_str()),
        ];
        let mut ws = WebSocket::connect(self.http(), self.url(), &path, &headers)?;
        ready(&mut ws, "server")?;
        Ok(ServerSocket {
            ws,
            pinged: Instant::now(),
        })
    }

    /// **A joining client's introduction** to the server `id`: its own
    /// public address `addr` (STUN's, from the socket it will play on; the
    /// master checks its IP is the one this call comes from), and the
    /// server's in return. The master tells the server at the same moment.
    pub fn introduce(&self, id: &str, addr: SocketAddr) -> Result<Introduction, RendezvousError> {
        let mut ws = WebSocket::connect(self.http(), self.url(), &connect_path(id), &[])?;
        ready(&mut ws, "client")?;
        ws.send_text(&format!(r#"{{"type":"punch","addr":"{addr}"}}"#))?;
        let until = Instant::now() + INTRODUCTION_WAIT;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RendezvousError::Closed(
                    "no answer to the punch request".into(),
                ));
            }
            match ws.recv(left)? {
                Some(Message::Text(t)) => {
                    let v = json(&t);
                    match v.as_ref().and_then(|v| field(v, "type")) {
                        Some("punch") => {
                            let v = v.expect("read");
                            let server = field(&v, "server").and_then(|s| s.parse().ok());
                            let fingerprint =
                                field(&v, "fingerprint").and_then(crate::sign::unhex32);
                            let (Some(server), Some(fingerprint)) = (server, fingerprint) else {
                                return Err(RendezvousError::Closed(format!(
                                    "an answer that did not read: {t}"
                                )));
                            };
                            ws.close(1000, "");
                            return Ok(Introduction {
                                token: field(&v, "token").unwrap_or("").to_owned(),
                                server,
                                fingerprint,
                            });
                        }
                        Some("error") => return Err(error_of(v.as_ref())),
                        _ => {}
                    }
                }
                Some(Message::Close(code, reason)) => {
                    return Err(RendezvousError::Closed(format!(
                        "{} {reason}",
                        code.unwrap_or(0)
                    )));
                }
                Some(Message::Binary(_)) | None => {}
            }
        }
    }
}

/// **A listed server's open rendezvous socket.**
#[derive(Debug)]
pub struct ServerSocket {
    ws: WebSocket,
    pinged: Instant,
}

impl ServerSocket {
    /// **The master's next message**, waiting at most `wait`; none when
    /// nothing came. An error when the socket has closed (reconnect, unless
    /// the server is stopping).
    pub fn next(&mut self, wait: Duration) -> Result<Option<ServerEvent>, RendezvousError> {
        if self.pinged.elapsed() >= PING_EVERY {
            self.ws.send_text("ping")?;
            self.pinged = Instant::now();
        }
        let wait = wait.min(PING_EVERY.saturating_sub(self.pinged.elapsed()));
        match self.ws.recv(wait)? {
            Some(Message::Text(t)) => {
                let v = json(&t);
                Ok(match v.as_ref().and_then(|v| field(v, "type")) {
                    Some("punch") => {
                        let v = v.expect("read");
                        field(&v, "client")
                            .and_then(|c| c.parse().ok())
                            .map(|client| ServerEvent::Punch {
                                token: field(&v, "token").unwrap_or("").to_owned(),
                                client,
                            })
                    }
                    Some("replaced") => Some(ServerEvent::Replaced),
                    Some("removed") => Some(ServerEvent::Removed {
                        reason: v
                            .as_ref()
                            .and_then(|v| field(v, "reason"))
                            .unwrap_or("")
                            .to_owned(),
                    }),
                    // "pong", and anything this build does not know.
                    _ => None,
                })
            }
            Some(Message::Close(code, reason)) => Err(RendezvousError::Closed(format!(
                "{} {reason}",
                code.unwrap_or(0)
            ))),
            Some(Message::Binary(_)) | None => Ok(None),
        }
    }

    /// Close it (the server stopping).
    pub fn close(&mut self) {
        self.ws.close(1000, "stopping");
    }
}

// ------------------------------------------------------------ the keeper

/// **What a listed server's socket came to** while [`Keeper::wait`]
/// waited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Open, or being reopened.
    Fine,
    /// The master no longer lists the server (`not_found`, a `removed`
    /// message): register again.
    Register(String),
}

/// **A listed server's socket kept open** (PROTOCOL.md: "on any close it
/// reconnects, with a fresh timestamp, unless it is shutting down"), and
/// each introduction handed on; on the listing's own thread, between its
/// heartbeats, so every signed call takes its timestamp in turn.
#[derive(Debug, Default)]
pub struct Keeper {
    socket: Option<ServerSocket>,
    retry_at: Option<Instant>,
    failures: u32,
    /// The last failure to open, for the status.
    pub last_error: Option<String>,
    /// Introductions handed on since the start.
    pub punches: u64,
}

impl Keeper {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the socket is open now.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.socket.is_some()
    }

    /// Forget the socket (a new registration: its id is another).
    pub fn reset(&mut self) {
        if let Some(mut s) = self.socket.take() {
            s.close();
        }
        self.retry_at = None;
        self.failures = 0;
    }

    /// **Wait `wait`** (or until `stop` says so) with the socket open,
    /// opening it when it is not (a failure tried again 1, 2, 4 ... 60 s
    /// later), handing each joining client's address to `punch`.
    pub fn wait(
        &mut self,
        master: &Master,
        listing: &mut Listing,
        wait: Duration,
        stop: &dyn Fn() -> bool,
        punch: &mut dyn FnMut(SocketAddr),
    ) -> Kept {
        let until = Instant::now() + wait;
        loop {
            if stop() {
                return Kept::Fine;
            }
            let now = Instant::now();
            let left = until.saturating_duration_since(now);
            if left.is_zero() {
                return Kept::Fine;
            }
            let Some(socket) = self.socket.as_mut() else {
                if self.retry_at.is_some_and(|at| now < at) {
                    std::thread::sleep(left.min(Duration::from_millis(100)));
                    continue;
                }
                match master.open_rendezvous(listing) {
                    Ok(s) => {
                        self.socket = Some(s);
                        self.failures = 0;
                        self.last_error = None;
                    }
                    Err(e) => {
                        self.failures += 1;
                        let back = Duration::from_secs(1 << self.failures.min(6))
                            .min(Duration::from_secs(60));
                        self.retry_at = Some(Instant::now() + back);
                        self.last_error = Some(e.to_string());
                        if matches!(e.code(), Some("not_found" | "address_changed")) {
                            return Kept::Register(e.to_string());
                        }
                    }
                }
                continue;
            };
            match socket.next(left.min(Duration::from_millis(200))) {
                Ok(Some(ServerEvent::Punch { client, .. })) => {
                    self.punches += 1;
                    punch(client);
                }
                Ok(Some(ServerEvent::Removed { reason })) => {
                    self.socket = None;
                    self.retry_at = None;
                    return Kept::Register(format!("removed ({reason})"));
                }
                Ok(Some(ServerEvent::Replaced)) | Err(_) => {
                    // Closed under us: open again in a second.
                    self.socket = None;
                    self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                }
                Ok(None) => {}
            }
        }
    }
}

// ------------------------------------------------------------ the stand-in

/// **A loopback master for the rendezvous's tests**: registration,
/// heartbeat and removal (signatures checked), and `/connect` in both
/// roles, as PROTOCOL.md describes them; a joining client's `addr` must
/// carry the IP its connection comes from. Servers are listed at
/// [`StandIn::start`]'s `address` (where the master "sees" them) and their
/// registered port.
pub struct StandIn {
    addr: SocketAddr,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Entry {
    secret: [u8; 32],
    port: u16,
    fingerprint: String,
    /// The server's open socket (the master's half, for writing).
    socket: Option<TcpStream>,
}

struct Shared {
    address: IpAddr,
    heartbeat_s: u64,
    entries: Mutex<HashMap<String, Entry>>,
    next_id: AtomicU64,
    opened: AtomicU64,
    punches: AtomicU64,
    registrations: AtomicU64,
    /// Whether a joining client's `addr` must carry its connection's IP.
    check_ip: AtomicBool,
}

impl StandIn {
    /// Serve on `127.0.0.1:0`, seeing every server at `address`, asking a
    /// heartbeat every `heartbeat_s`.
    pub fn start(address: IpAddr, heartbeat_s: u64) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let shared = Arc::new(Shared {
            address,
            heartbeat_s,
            entries: Mutex::default(),
            next_id: AtomicU64::new(1),
            opened: AtomicU64::new(0),
            punches: AtomicU64::new(0),
            registrations: AtomicU64::new(0),
            check_ip: AtomicBool::new(true),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (shared, stop) = (shared.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((conn, peer)) => {
                            let shared = shared.clone();
                            std::thread::spawn(move || serve(conn, peer, &shared));
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(10)),
                    }
                }
            })
        };
        Ok(Self {
            addr,
            shared,
            stop,
            thread: Some(thread),
        })
    }

    #[must_use]
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Whether a joining client's `addr` must carry the IP its connection
    /// comes from (the Worker's rule); off for a test whose NATs sit at
    /// other loopback addresses than the TCP connections come from.
    pub fn set_check_ip(&self, check: bool) {
        self.shared.check_ip.store(check, Ordering::Relaxed);
    }

    /// Server sockets opened so far.
    #[must_use]
    pub fn opened(&self) -> u64 {
        self.shared.opened.load(Ordering::Relaxed)
    }

    /// Introductions made so far.
    #[must_use]
    pub fn punches(&self) -> u64 {
        self.shared.punches.load(Ordering::Relaxed)
    }

    /// Registrations accepted so far.
    #[must_use]
    pub fn registrations(&self) -> u64 {
        self.shared.registrations.load(Ordering::Relaxed)
    }

    /// The registered ports, by id.
    #[must_use]
    pub fn ports(&self) -> Vec<(String, u16)> {
        let entries = self.shared.entries.lock().expect("entries");
        let mut out: Vec<_> = entries.iter().map(|(id, e)| (id.clone(), e.port)).collect();
        out.sort();
        out
    }

    /// Close every server's socket (as a master restarting would), so a
    /// test sees it reopened.
    pub fn drop_sockets(&self) {
        for e in self.shared.entries.lock().expect("entries").values_mut() {
            if let Some(mut s) = e.socket.take() {
                let _ = ws::write_frame(&mut s, ws::OP_CLOSE, &1001u16.to_be_bytes());
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.drop_sockets();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn reply(conn: &mut TcpStream, status: u16, body: &str) {
    let _ = write!(
        conn,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn refuse(conn: &mut TcpStream, status: u16, code: &str) {
    reply(
        conn,
        status,
        &format!(r#"{{"error":{{"code":"{code}","message":"stand-in"}}}}"#),
    );
}

fn serve(mut conn: TcpStream, peer: SocketAddr, shared: &Shared) {
    let _ = conn.set_nonblocking(false);
    let Ok((request, headers)) = ws::read_request_head(&mut conn) else {
        return;
    };
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    let mut parts = request.split(' ');
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let len = header("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; len.min(4096)];
    if conn.read_exact(&mut body).is_err() {
        return;
    }
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match (method, segments.as_slice()) {
        ("POST", ["v1", "servers"]) => {
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let n = shared.next_id.fetch_add(1, Ordering::Relaxed);
            let id = format!("{n:032x}");
            let mut secret = [0u8; 32];
            secret[..8].copy_from_slice(&n.to_le_bytes());
            let entry = Entry {
                secret,
                port: v
                    .get("port")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0) as u16,
                fingerprint: field(&v, "fingerprint").unwrap_or("").to_owned(),
                socket: None,
            };
            shared
                .entries
                .lock()
                .expect("entries")
                .insert(id.clone(), entry);
            shared.registrations.fetch_add(1, Ordering::Relaxed);
            reply(
                &mut conn,
                201,
                &format!(
                    r#"{{"id":"{id}","secret":"{}","address":"{}","heartbeat_s":{},"expires_in_s":90}}"#,
                    crate::sign::hex(&secret),
                    shared.address,
                    shared.heartbeat_s
                ),
            );
        }
        ("PUT" | "DELETE", ["v1", "servers", id]) => {
            if !signed_ok(shared, id, method, path, &header, &body) {
                return refuse(&mut conn, 404, "not_found");
            }
            if method == "DELETE" {
                if let Some(mut e) = shared.entries.lock().expect("entries").remove(*id)
                    && let Some(mut s) = e.socket.take()
                {
                    let _ = ws::write_frame(
                        &mut s,
                        ws::OP_TEXT,
                        br#"{"type":"removed","reason":"removed"}"#,
                    );
                    let _ = s.shutdown(std::net::Shutdown::Both);
                }
                reply(&mut conn, 200, r#"{"removed":true}"#);
            } else {
                reply(
                    &mut conn,
                    200,
                    &format!(
                        r#"{{"next_heartbeat_s":{},"expires_in_s":90}}"#,
                        shared.heartbeat_s
                    ),
                );
            }
        }
        ("GET", ["v1", "servers", id, "connect"]) => {
            if header("upgrade").is_none_or(|u| !u.eq_ignore_ascii_case("websocket")) {
                return refuse(&mut conn, 426, "upgrade_required");
            }
            if header("x-mercs-signature").is_some() {
                serve_server(conn, shared, id, path, &header);
            } else {
                serve_client(conn, peer, shared, id, &headers);
            }
        }
        _ => refuse(&mut conn, 404, "not_found"),
    }
}

fn signed_ok(
    shared: &Shared,
    id: &str,
    method: &str,
    path: &str,
    header: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
) -> bool {
    let secret = match shared.entries.lock().expect("entries").get(id) {
        Some(e) => e.secret,
        None => return false,
    };
    let (Some(ts), Some(sig)) = (header("x-mercs-timestamp"), header("x-mercs-signature")) else {
        return false;
    };
    crate::sign::verify(&secret, method, path, &ts, body, &sig)
}

fn serve_server(
    mut conn: TcpStream,
    shared: &Shared,
    id: &str,
    path: &str,
    header: &dyn Fn(&str) -> Option<String>,
) {
    if !signed_ok(shared, id, "GET", path, header, b"") {
        return refuse(&mut conn, 401, "bad_signature");
    }
    // The socket is counted and kept before the upgrade is answered. A
    // caller that has seen the answer may at once count the sockets or ask
    // for them to be dropped, and must find this one: kept afterwards, a
    // `drop_sockets` that came between found nothing and the socket lived.
    shared.opened.fetch_add(1, Ordering::Relaxed);
    let known = {
        let mut entries = shared.entries.lock().expect("entries");
        entries.get_mut(id).map(|e| {
            if let Some(mut old) = e.socket.take() {
                let _ = ws::write_frame(&mut old, ws::OP_TEXT, br#"{"type":"replaced"}"#);
                let _ = old.shutdown(std::net::Shutdown::Both);
            }
            e.socket = conn.try_clone().ok();
        })
    };
    // The upgrade's head was read already: answer it as `accept` would.
    let key = header("sec-websocket-key").unwrap_or_default();
    let _ = write!(
        conn,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        ws::accept_value(&key)
    );
    let _ = ws::write_frame(
        &mut conn,
        ws::OP_TEXT,
        br#"{"type":"ready","role":"server"}"#,
    );
    if known.is_none() {
        return;
    }
    // The server says only "ping"; answer it until the socket ends.
    let mut buf = Vec::new();
    while let Ok(Some(frame)) = ws::read_frame(&mut conn, &mut buf) {
        match frame.opcode {
            ws::OP_TEXT if frame.payload == b"ping" => {
                let _ = ws::write_frame(&mut conn, ws::OP_TEXT, b"pong");
            }
            ws::OP_CLOSE => {
                let _ = ws::write_frame(&mut conn, ws::OP_CLOSE, &frame.payload);
                break;
            }
            _ => {}
        }
    }
}

fn serve_client(
    mut conn: TcpStream,
    peer: SocketAddr,
    shared: &Shared,
    id: &str,
    headers: &[(String, String)],
) {
    let listening = shared
        .entries
        .lock()
        .expect("entries")
        .get(id)
        .map(|e| e.socket.is_some());
    match listening {
        None => return refuse(&mut conn, 404, "not_found"),
        Some(false) => return refuse(&mut conn, 409, "server_not_listening"),
        Some(true) => {}
    }
    let key = headers
        .iter()
        .find(|(n, _)| n == "sec-websocket-key")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    let _ = write!(
        conn,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        ws::accept_value(&key)
    );
    let _ = ws::write_frame(
        &mut conn,
        ws::OP_TEXT,
        br#"{"type":"ready","role":"client"}"#,
    );
    let mut buf = Vec::new();
    let Ok(Some(frame)) = ws::read_frame(&mut conn, &mut buf) else {
        return;
    };
    let say_error = |conn: &mut TcpStream, code: &str| {
        let _ = ws::write_frame(
            conn,
            ws::OP_TEXT,
            format!(r#"{{"type":"error","code":"{code}","message":"stand-in"}}"#).as_bytes(),
        );
        let mut close = 1000u16.to_be_bytes().to_vec();
        close.extend_from_slice(code.as_bytes());
        let _ = ws::write_frame(conn, ws::OP_CLOSE, &close);
    };
    let v = serde_json::from_slice::<serde_json::Value>(&frame.payload).unwrap_or_default();
    let Some(addr) = field(&v, "addr").and_then(|a| a.parse::<SocketAddr>().ok()) else {
        return say_error(&mut conn, "bad_message");
    };
    if shared.check_ip.load(Ordering::Relaxed) && addr.ip() != peer.ip() {
        return say_error(&mut conn, "address_mismatch");
    }
    let n = shared.punches.fetch_add(1, Ordering::Relaxed) + 1;
    let token = format!("{n:032x}");
    let (port, fingerprint) = {
        let mut entries = shared.entries.lock().expect("entries");
        let Some(e) = entries.get_mut(id) else {
            return say_error(&mut conn, "not_found");
        };
        if let Some(s) = e.socket.as_mut() {
            let _ = ws::write_frame(
                s,
                ws::OP_TEXT,
                format!(r#"{{"type":"punch","token":"{token}","client":"{addr}"}}"#).as_bytes(),
            );
        }
        (e.port, e.fingerprint.clone())
    };
    let server = SocketAddr::new(shared.address, port);
    let _ = ws::write_frame(
        &mut conn,
        ws::OP_TEXT,
        format!(
            r#"{{"type":"punch","token":"{token}","server":"{server}","fingerprint":"{fingerprint}"}}"#
        )
        .as_bytes(),
    );
    let mut close = 1000u16.to_be_bytes().to_vec();
    close.extend_from_slice(b"done");
    let _ = ws::write_frame(&mut conn, ws::OP_CLOSE, &close);
    let _ = conn.flush();
    // Let the client read before the stream drops.
    let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = ws::read_frame(&mut conn, &mut buf);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Registration, ServerState};

    fn registration(port: u16) -> Registration {
        Registration {
            name: "Hanson's Roughriders".into(),
            port,
            mode: "melee".into(),
            map: "luthien".into(),
            slots: 8,
            rules: "classic".into(),
            version: "0.1.0".into(),
            fingerprint: "ab".repeat(32),
            players: 0,
            state: ServerState::Lobby,
            locked: false,
        }
    }

    #[test]
    fn a_server_hears_each_introduction_and_the_client_hears_the_server() {
        let stand_in = StandIn::start(IpAddr::from([127, 0, 0, 1]), 30).unwrap();
        let master = Master::new(&stand_in.url()).unwrap();
        // Not listening yet: a client is told to try directly.
        let mut listing = master.register(&registration(47100)).unwrap();
        match master.introduce(&listing.id, "127.0.0.1:5000".parse().unwrap()) {
            Err(e) => assert_eq!(e.code(), Some("server_not_listening"), "{e}"),
            Ok(i) => panic!("{i:?}"),
        }
        let mut socket = master.open_rendezvous(&mut listing).unwrap();
        assert_eq!(socket.next(Duration::from_millis(50)).unwrap(), None);
        let intro = master
            .introduce(&listing.id, "127.0.0.1:5000".parse().unwrap())
            .unwrap();
        assert_eq!(intro.server, "127.0.0.1:47100".parse().unwrap());
        assert_eq!(intro.fingerprint, [0xab; 32]);
        let event = socket.next(Duration::from_secs(2)).unwrap();
        assert_eq!(
            event,
            Some(ServerEvent::Punch {
                token: intro.token.clone(),
                client: "127.0.0.1:5000".parse().unwrap()
            })
        );
        // Another IP than the one the client connects from is refused.
        match master.introduce(&listing.id, "198.51.100.20:5000".parse().unwrap()) {
            Err(e) => assert_eq!(e.code(), Some("address_mismatch"), "{e}"),
            Ok(i) => panic!("{i:?}"),
        }
        // A second socket replaces the first.
        let _second = master.open_rendezvous(&mut listing).unwrap();
        let mut said = None;
        for _ in 0..20 {
            match socket.next(Duration::from_millis(100)) {
                Ok(Some(e)) => {
                    said = Some(e);
                    break;
                }
                Ok(None) => {}
                Err(_) => break,
            }
        }
        assert_eq!(said, Some(ServerEvent::Replaced));
        assert_eq!(stand_in.opened(), 2);
        // An unknown server.
        match master.introduce(&"0".repeat(32), "127.0.0.1:5000".parse().unwrap()) {
            Err(e) => assert_eq!(e.code(), Some("not_found"), "{e}"),
            Ok(i) => panic!("{i:?}"),
        }
    }

    #[test]
    fn a_closed_socket_is_an_error_to_reconnect_on() {
        let stand_in = StandIn::start(IpAddr::from([127, 0, 0, 1]), 30).unwrap();
        let master = Master::new(&stand_in.url()).unwrap();
        let mut listing = master.register(&registration(47100)).unwrap();
        let mut socket = master.open_rendezvous(&mut listing).unwrap();
        stand_in.drop_sockets();
        let mut closed = false;
        for _ in 0..30 {
            if socket.next(Duration::from_millis(100)).is_err() {
                closed = true;
                break;
            }
        }
        assert!(closed);
        // A fresh timestamp opens it again.
        master.open_rendezvous(&mut listing).unwrap();
        assert_eq!(stand_in.opened(), 2);
    }
}
