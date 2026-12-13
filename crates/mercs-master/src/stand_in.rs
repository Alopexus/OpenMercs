//! **A stand-in master on the loopback**, for tests: an HTTP/1.1 listener
//! on `127.0.0.1:0` that answers each request with what a test's handler
//! says, and keeps every request it read. This crate's tests use it, the
//! dedicated server's listing loop is tested against it, and the
//! browser's tests may serve a list from it. It binds the loopback alone
//! (the fleet's firewall rule) and is no master: it checks nothing a
//! handler does not.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// **A request as the stand-in read it.**
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub method: String,
    /// The path without its query.
    pub path: String,
    /// The query without its `?`; empty when none.
    pub query: String,
    /// Names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The stand-in's own port (what a `Host` header should name).
    pub local_port: u16,
}

impl Seen {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The body as JSON, `Null` when it is not.
    #[must_use]
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or(serde_json::Value::Null)
    }
}

/// **An answer** to send.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Send the body in chunks of this many bytes (`Transfer-Encoding:
    /// chunked`) instead of with a `Content-Length`.
    pub chunked: Option<usize>,
    /// Wait this long before answering at all.
    pub delay: Option<Duration>,
    /// Send the answer a byte at a time, this long apart.
    pub drip: Option<Duration>,
    /// Send these bytes as they are instead of an answer built from the
    /// fields above.
    pub raw: Option<Vec<u8>>,
}

impl Answer {
    /// `status` with a JSON body.
    #[must_use]
    pub fn json(status: u16, body: String) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.into_bytes(),
            ..Self::default()
        }
    }

    /// The master's error body (PROTOCOL.md, *Errors*).
    #[must_use]
    pub fn error(status: u16, code: &str) -> Self {
        Self::json(
            status,
            format!(r#"{{"error":{{"code":"{code}","message":"the stand-in says {code}"}}}}"#),
        )
    }

    fn bytes(&self) -> Vec<u8> {
        if let Some(raw) = &self.raw {
            return raw.clone();
        }
        let mut head = format!("HTTP/1.1 {} Stand-in\r\nConnection: close\r\n", self.status);
        for (n, v) in &self.headers {
            head.push_str(&format!("{n}: {v}\r\n"));
        }
        let mut out;
        match self.chunked {
            Some(size) => {
                head.push_str("Transfer-Encoding: chunked\r\n\r\n");
                out = head.into_bytes();
                for chunk in self.body.chunks(size.max(1)) {
                    out.extend_from_slice(format!("{:x};ext=1\r\n", chunk.len()).as_bytes());
                    out.extend_from_slice(chunk);
                    out.extend_from_slice(b"\r\n");
                }
                out.extend_from_slice(b"0\r\nX-Trailer: yes\r\n\r\n");
            }
            None => {
                head.push_str(&format!("Content-Length: {}\r\n\r\n", self.body.len()));
                out = head.into_bytes();
                out.extend_from_slice(&self.body);
            }
        }
        out
    }
}

type Handler = dyn Fn(&Seen) -> Answer + Send + Sync;

/// **The stand-in**, listening until dropped.
pub struct StandIn {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<Seen>>>,
    thread: Option<JoinHandle<()>>,
}

impl StandIn {
    /// Listen on `127.0.0.1:0`, answering each request with `handler`'s
    /// answer (each connection on a thread of its own).
    pub fn start(
        handler: impl Fn(&Seen) -> Answer + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let handler: Arc<Handler> = Arc::new(handler);
        let thread = {
            let (stop, seen) = (stop.clone(), seen.clone());
            std::thread::Builder::new()
                .name("stand-in master".into())
                .spawn(move || {
                    for conn in listener.incoming() {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let Ok(conn) = conn else { continue };
                        let (seen, handler) = (seen.clone(), handler.clone());
                        std::thread::spawn(move || serve(conn, addr.port(), &seen, &*handler));
                    }
                })?
        };
        Ok(Self {
            addr,
            stop,
            seen,
            thread: Some(thread),
        })
    }

    /// `http://127.0.0.1:<port>`.
    #[must_use]
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Every request read so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wake the accept.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn serve(mut conn: TcpStream, port: u16, seen: &Mutex<Vec<Seen>>, handler: &Handler) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let Some(request) = read_request(&mut conn, port) else {
        return;
    };
    seen.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(request.clone());
    let answer = handler(&request);
    if let Some(d) = answer.delay {
        std::thread::sleep(d);
    }
    let bytes = answer.bytes();
    match answer.drip {
        Some(gap) => {
            for b in bytes {
                if conn.write_all(&[b]).is_err() {
                    return;
                }
                std::thread::sleep(gap);
            }
        }
        None => {
            let _ = conn.write_all(&bytes);
        }
    }
    let _ = conn.flush();
    let _ = conn.shutdown(std::net::Shutdown::Write);
}

fn read_request(conn: &mut TcpStream, port: u16) -> Option<Seen> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        let n = conn.read(&mut chunk).ok()?;
        if n == 0 || buf.len() > 64 * 1024 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_owned();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let len: usize = headers
        .iter()
        .find(|(n, _)| n == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < len {
        let n = conn.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some(Seen {
        method,
        path: path.to_owned(),
        query: query.to_owned(),
        headers,
        body,
        local_port: port,
    })
}
