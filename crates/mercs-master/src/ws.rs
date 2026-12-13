//! **A small WebSocket client** (RFC 6455) over [`crate::http`]'s
//! connection, TLS included (ADR 0160): enough for the master's rendezvous
//! socket (`GET /v1/servers/{id}/connect`, PROTOCOL.md), and nothing more.
//!
//! - The upgrade: `GET` with `Upgrade: websocket`, a random
//!   `Sec-WebSocket-Key`, version 13; a `101` whose `Sec-WebSocket-Accept`
//!   is the key's (SHA-1 and base64, both here: no crate). Any other answer
//!   comes back whole as [`WsError::Refused`], so the master's error body
//!   is read as any call's.
//! - Text and binary messages, fragmented or not, at most [`MAX_MESSAGE`];
//!   every frame the client sends masked; a ping answered with its pong; a
//!   close answered and reported.
//! - [`WebSocket::recv`] waits at most the time given, so one thread can
//!   keep the socket and do other work between (the listing's heartbeats).
//!
//! The server's side of the same framing ([`accept`], [`write_frame`],
//! [`read_frame`]) is here too, for the loopback stand-ins of the tests.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use crate::http::{Conn, HttpClient, HttpError, Response, USER_AGENT, Url, io_error};

/// The largest message read (the master's are under 300 bytes).
pub const MAX_MESSAGE: usize = 64 * 1024;
/// RFC 6455's GUID, which the accept key hashes with the client's key.
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_HEAD: usize = 16 * 1024;

pub const OP_CONTINUATION: u8 = 0x0;
pub const OP_TEXT: u8 = 0x1;
pub const OP_BINARY: u8 = 0x2;
pub const OP_CLOSE: u8 = 0x8;
pub const OP_PING: u8 = 0x9;
pub const OP_PONG: u8 = 0xA;

/// Headers as read: names in lower case.
pub type Headers = Vec<(String, String)>;

/// **What went wrong** with a socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsError {
    /// The connection (or its TLS) failed, or a read or write timed out.
    Http(HttpError),
    /// The server answered the upgrade with something other than `101`:
    /// its answer, body and all.
    Refused(Response),
    /// The other side broke the protocol.
    Protocol(String),
    /// The socket is closed: the close's code and reason when one came.
    Closed { code: Option<u16>, reason: String },
}

impl fmt::Display for WsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "{e}"),
            Self::Refused(r) => write!(f, "the upgrade was refused ({}): {}", r.status, r.text()),
            Self::Protocol(e) => write!(f, "a WebSocket protocol error: {e}"),
            Self::Closed { code, reason } => match code {
                Some(c) => write!(f, "the socket closed ({c} {reason})"),
                None => write!(f, "the socket closed"),
            },
        }
    }
}

impl std::error::Error for WsError {}

impl From<HttpError> for WsError {
    fn from(e: HttpError) -> Self {
        Self::Http(e)
    }
}

/// **A message.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Binary(Vec<u8>),
    /// The other side closed: its code and reason (already answered).
    Close(Option<u16>, String),
}

/// One frame, unmasked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub fin: bool,
    pub opcode: u8,
    pub payload: Vec<u8>,
}

/// **A frame's bytes**: `mask` given for a client's (every client frame
/// is masked), none for a server's.
#[must_use]
pub fn encode(opcode: u8, payload: &[u8], mask: Option<[u8; 4]>) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 14);
    out.push(0x80 | (opcode & 0x0F));
    let m = if mask.is_some() { 0x80 } else { 0 };
    match payload.len() {
        n @ 0..=125 => out.push(m | n as u8),
        n @ 126..=0xFFFF => {
            out.push(m | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(m | 127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    match mask {
        Some(key) => {
            out.extend_from_slice(&key);
            out.extend(payload.iter().enumerate().map(|(i, b)| b ^ key[i % 4]));
        }
        None => out.extend_from_slice(payload),
    }
    out
}

/// **The first whole frame in `buf`** and the bytes it took; none until
/// it has all arrived. A masked frame is unmasked.
pub fn decode(buf: &[u8], max: usize) -> Result<Option<(Frame, usize)>, String> {
    if buf.len() < 2 {
        return Ok(None);
    }
    if buf[0] & 0x70 != 0 {
        return Err("a reserved bit set (no extension was agreed)".into());
    }
    let fin = buf[0] & 0x80 != 0;
    let opcode = buf[0] & 0x0F;
    let masked = buf[1] & 0x80 != 0;
    let mut at = 2;
    let len = match buf[1] & 0x7F {
        126 => {
            let Some(b) = buf.get(2..4) else {
                return Ok(None);
            };
            at = 4;
            u64::from(u16::from_be_bytes([b[0], b[1]]))
        }
        127 => {
            let Some(b) = buf.get(2..10) else {
                return Ok(None);
            };
            at = 10;
            u64::from_be_bytes(b.try_into().expect("eight bytes"))
        }
        n => u64::from(n),
    };
    if len > max as u64 {
        return Err(format!("a frame of {len} bytes, over {max}"));
    }
    if opcode >= 0x8 && (len > 125 || !fin) {
        return Err("a control frame too long or fragmented".into());
    }
    let len = len as usize;
    let key = if masked {
        let Some(k) = buf.get(at..at + 4) else {
            return Ok(None);
        };
        at += 4;
        Some([k[0], k[1], k[2], k[3]])
    } else {
        None
    };
    let Some(body) = buf.get(at..at + len) else {
        return Ok(None);
    };
    let payload = match key {
        Some(k) => body.iter().enumerate().map(|(i, b)| b ^ k[i % 4]).collect(),
        None => body.to_vec(),
    };
    Ok(Some((
        Frame {
            fin,
            opcode,
            payload,
        },
        at + len,
    )))
}

/// Standard base64 with padding (the key and its accept value).
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// **The accept value** for a client's key.
#[must_use]
pub fn accept_value(key: &str) -> String {
    let digest = ring::digest::digest(
        &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
        format!("{key}{GUID}").as_bytes(),
    );
    base64(digest.as_ref())
}

fn random<const N: usize>() -> [u8; N] {
    use ring::rand::SecureRandom as _;
    let mut out = [0u8; N];
    let _ = ring::rand::SystemRandom::new().fill(&mut out);
    out
}

/// **An open socket** (the client's end).
pub struct WebSocket {
    conn: Conn,
    buf: Vec<u8>,
    /// A fragmented message's opcode and its bytes so far.
    partial: Option<(u8, Vec<u8>)>,
    /// A close sent (by either side's start).
    close_sent: bool,
    /// The close received, once it has been.
    closed: Option<(Option<u16>, String)>,
    io_timeout: Duration,
}

impl fmt::Debug for WebSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebSocket")
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl WebSocket {
    /// **Open a socket** at `url`'s host, at its path prefix followed by
    /// `path`, with `headers` on the upgrade (a signature), within the
    /// client's deadline.
    pub fn connect(
        http: &HttpClient,
        url: &Url,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<Self, WsError> {
        let options = http.options();
        let deadline = Instant::now() + options.deadline;
        let mut conn = http.connect(url, deadline)?;
        let key = base64(&random::<16>());
        let mut head = format!(
            "GET {}{} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {USER_AGENT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n",
            url.path,
            if path.is_empty() { "/" } else { path },
            url.host_header(),
        );
        for (name, value) in headers {
            if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
                return Err(WsError::Protocol(format!("a bad header {name:?}")));
            }
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        conn.set_timeouts(options.io_timeout, deadline)?;
        conn.write_all(head.as_bytes())
            .and_then(|()| conn.flush())
            .map_err(|e| io_error(e, "write"))?;
        let mut ws = Self {
            conn,
            buf: Vec::new(),
            partial: None,
            close_sent: false,
            closed: None,
            io_timeout: options.io_timeout,
        };
        let (status, headers, body_start) = ws.read_head(deadline)?;
        let header = |name: &str| {
            headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        if status != 101 {
            // The refusal's body: by its length, at most a little.
            let len = header("content-length")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .map(|n| n.min(8192));
            let mut body = ws.buf[body_start..].to_vec();
            while len.is_some_and(|len| body.len() < len) && Instant::now() < deadline {
                let mut chunk = [0u8; 4096];
                match ws.conn.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                }
            }
            if let Some(len) = len {
                body.truncate(len);
            }
            return Err(WsError::Refused(Response {
                status,
                headers,
                body,
            }));
        }
        let upgrade_ok = header("upgrade").is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
        if !upgrade_ok || header("sec-websocket-accept") != Some(accept_value(&key).as_str()) {
            return Err(WsError::Protocol(
                "a 101 without the right Upgrade or Sec-WebSocket-Accept".into(),
            ));
        }
        ws.buf.drain(..body_start);
        Ok(ws)
    }

    /// The answer's head, read to its blank line: the status, the headers
    /// (names in lower case) and where what follows starts in `buf`.
    fn read_head(&mut self, deadline: Instant) -> Result<(u16, Headers, usize), WsError> {
        let end = loop {
            if let Some(at) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break at + 4;
            }
            if self.buf.len() > MAX_HEAD {
                return Err(WsError::Protocol("the upgrade's head is too long".into()));
            }
            if Instant::now() >= deadline {
                return Err(WsError::Http(HttpError::Timeout("the whole exchange")));
            }
            let mut chunk = [0u8; 4096];
            match self.conn.read(&mut chunk) {
                Ok(0) => {
                    return Err(WsError::Protocol("the connection closed mid-answer".into()));
                }
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(WsError::Http(io_error(e, "read"))),
            }
        };
        let text = String::from_utf8_lossy(&self.buf[..end]).into_owned();
        let mut lines = text.split("\r\n");
        let status_line = lines.next().unwrap_or_default();
        let status = status_line
            .split(' ')
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|_| status_line.starts_with("HTTP/1."))
            .ok_or_else(|| WsError::Protocol(format!("the status line {status_line:?}")))?;
        let headers = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
            .collect();
        Ok((status, headers, end))
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), WsError> {
        if self.close_sent && opcode != OP_CLOSE {
            return Err(self.closed_error());
        }
        let bytes = encode(opcode, payload, Some(random::<4>()));
        let sock = self.conn.sock();
        let _ = sock.set_write_timeout(Some(self.io_timeout));
        self.conn
            .write_all(&bytes)
            .and_then(|()| self.conn.flush())
            .map_err(|e| WsError::Http(io_error(e, "write")))
    }

    fn closed_error(&self) -> WsError {
        let (code, reason) = self.closed.clone().unwrap_or_default();
        WsError::Closed { code, reason }
    }

    /// **Send a text message.**
    pub fn send_text(&mut self, text: &str) -> Result<(), WsError> {
        self.send_frame(OP_TEXT, text.as_bytes())
    }

    /// **The next message**, waiting at most `wait`; none when none came.
    /// A ping is answered on the way; a close is answered and returned once
    /// (after it, every call is [`WsError::Closed`]).
    pub fn recv(&mut self, wait: Duration) -> Result<Option<Message>, WsError> {
        if self.closed.is_some() {
            return Err(self.closed_error());
        }
        let until = Instant::now() + wait;
        loop {
            while let Some((frame, used)) =
                decode(&self.buf, MAX_MESSAGE).map_err(WsError::Protocol)?
            {
                self.buf.drain(..used);
                if let Some(message) = self.take(frame)? {
                    return Ok(Some(message));
                }
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let _ = self.conn.sock().set_read_timeout(Some(left));
            let mut chunk = [0u8; 4096];
            match self.conn.read(&mut chunk) {
                Ok(0) => {
                    self.closed = Some((None, "the connection ended".into()));
                    return Err(self.closed_error());
                }
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => {
                    self.closed = Some((None, e.to_string()));
                    return Err(WsError::Http(io_error(e, "read")));
                }
            }
        }
    }

    /// One frame's part in a message.
    fn take(&mut self, frame: Frame) -> Result<Option<Message>, WsError> {
        match frame.opcode {
            OP_PING => {
                self.send_frame(OP_PONG, &frame.payload)?;
                Ok(None)
            }
            OP_PONG => Ok(None),
            OP_CLOSE => {
                let code = (frame.payload.len() >= 2)
                    .then(|| u16::from_be_bytes([frame.payload[0], frame.payload[1]]));
                let reason = String::from_utf8_lossy(frame.payload.get(2..).unwrap_or_default())
                    .into_owned();
                if !self.close_sent {
                    let echo = code.map(|c| c.to_be_bytes().to_vec()).unwrap_or_default();
                    let _ = self.send_frame(OP_CLOSE, &echo);
                    self.close_sent = true;
                }
                self.closed = Some((code, reason.clone()));
                Ok(Some(Message::Close(code, reason)))
            }
            OP_TEXT | OP_BINARY | OP_CONTINUATION => {
                let (opcode, mut bytes) = match (frame.opcode, self.partial.take()) {
                    (OP_CONTINUATION, Some(p)) => p,
                    (OP_CONTINUATION, None) => {
                        return Err(WsError::Protocol("a continuation of nothing".into()));
                    }
                    (_, Some(_)) => {
                        return Err(WsError::Protocol("a new message mid-message".into()));
                    }
                    (op, None) => (op, Vec::new()),
                };
                bytes.extend_from_slice(&frame.payload);
                if bytes.len() > MAX_MESSAGE {
                    return Err(WsError::Protocol("a message too long".into()));
                }
                if !frame.fin {
                    self.partial = Some((opcode, bytes));
                    return Ok(None);
                }
                Ok(Some(if opcode == OP_TEXT {
                    Message::Text(
                        String::from_utf8(bytes)
                            .map_err(|_| WsError::Protocol("a text message not UTF-8".into()))?,
                    )
                } else {
                    Message::Binary(bytes)
                }))
            }
            op => Err(WsError::Protocol(format!("the opcode {op:#x}"))),
        }
    }

    /// **Close** with `code` and `reason` (waiting a moment for the
    /// other side's close).
    pub fn close(&mut self, code: u16, reason: &str) {
        if !self.close_sent {
            let mut payload = code.to_be_bytes().to_vec();
            payload.extend_from_slice(reason.as_bytes());
            let _ = self.send_frame(OP_CLOSE, &payload);
            self.close_sent = true;
        }
        let until = Instant::now() + Duration::from_millis(500);
        while self.closed.is_none() && Instant::now() < until {
            if self.recv(Duration::from_millis(100)).is_err() {
                break;
            }
        }
    }
}

// ------------------------------------------------------------ the server's side

/// **A server's side of the upgrade** on `stream`: the request's path and
/// headers (names in lower case), after answering `101` with the accept
/// value; none (and the stream answered `400`) when it is no upgrade. The
/// loopback stand-ins' own.
pub fn accept(stream: &mut TcpStream) -> io::Result<Option<(String, Headers)>> {
    let (path, headers) = read_request_head(stream)?;
    let key = headers
        .iter()
        .find(|(n, _)| n == "sec-websocket-key")
        .map(|(_, v)| v.clone());
    let Some(key) = key else {
        stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")?;
        return Ok(None);
    };
    let answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        accept_value(&key)
    );
    stream.write_all(answer.as_bytes())?;
    Ok(Some((path, headers)))
}

/// A request's line and headers, read a byte at a time (nothing past the
/// blank line is taken from the stream).
pub fn read_request_head(stream: &mut TcpStream) -> io::Result<(String, Headers)> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 || head.len() > MAX_HEAD {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "no request head",
            ));
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.split("\r\n");
    let request = lines.next().unwrap_or_default().to_owned();
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    Ok((request, headers))
}

/// **A server's frame** (unmasked) onto `stream`.
pub fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> io::Result<()> {
    stream.write_all(&encode(opcode, payload, None))
}

/// **The next frame** from `stream` (a server's read of a client's,
/// unmasked), with `buf` carrying what was read past it; none at the
/// stream's end.
pub fn read_frame(stream: &mut TcpStream, buf: &mut Vec<u8>) -> io::Result<Option<Frame>> {
    loop {
        if let Some((frame, used)) =
            decode(buf, MAX_MESSAGE).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        {
            buf.drain(..used);
            return Ok(Some(frame));
        }
        let mut chunk = [0u8; 4096];
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::HttpOptions;
    use std::net::TcpListener;

    #[test]
    fn base64_and_the_rfcs_accept_value() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        // RFC 6455 1.3's example.
        assert_eq!(
            accept_value("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn frames_round_trip_at_every_length_form() {
        for len in [0usize, 5, 125, 126, 300, 0xFFFF, 0x1_0000] {
            let payload: Vec<u8> = (0..len).map(|i| i as u8).collect();
            for mask in [None, Some([1, 2, 3, 4])] {
                let bytes = encode(OP_BINARY, &payload, mask);
                // Not whole yet.
                assert_eq!(decode(&bytes[..bytes.len() - 1], 1 << 20).unwrap(), None);
                let (frame, used) = decode(&bytes, 1 << 20).unwrap().unwrap();
                assert_eq!(used, bytes.len());
                assert_eq!(frame.payload, payload);
                assert!(frame.fin);
            }
        }
        assert!(decode(&encode(OP_TEXT, &[0; 200], None), 100).is_err());
    }

    /// A loopback server: the upgrade, then what `script` does.
    fn serve(script: impl FnOnce(&mut TcpStream) + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            if accept(&mut s).unwrap().is_some() {
                script(&mut s);
            }
        });
        format!("http://{addr}")
    }

    fn client() -> HttpClient {
        HttpClient::new(HttpOptions {
            deadline: Duration::from_secs(5),
            ..HttpOptions::default()
        })
    }

    #[test]
    fn text_both_ways_a_ping_answered_and_a_close() {
        let url = serve(|s| {
            write_frame(s, OP_TEXT, br#"{"type":"ready"}"#).unwrap();
            let mut buf = Vec::new();
            let got = read_frame(s, &mut buf).unwrap().unwrap();
            assert_eq!(got.payload, b"ping");
            // A fragmented answer, a ping between its pieces.
            s.write_all(&{
                let mut f = encode(OP_TEXT, b"po", None);
                f[0] &= 0x7F; // not the last
                f
            })
            .unwrap();
            write_frame(s, OP_PING, b"hi").unwrap();
            write_frame(s, OP_CONTINUATION, b"ng").unwrap();
            let pong = read_frame(s, &mut buf).unwrap().unwrap();
            assert_eq!(
                (pong.opcode, pong.payload.as_slice()),
                (OP_PONG, &b"hi"[..])
            );
            let mut close = 1000u16.to_be_bytes().to_vec();
            close.extend_from_slice(b"done");
            write_frame(s, OP_CLOSE, &close).unwrap();
            let echo = read_frame(s, &mut buf).unwrap().unwrap();
            assert_eq!(echo.opcode, OP_CLOSE);
        });
        let url = Url::parse(&url).unwrap();
        let mut ws = WebSocket::connect(&client(), &url, "/v1/x", &[("X-Test", "1")]).unwrap();
        assert_eq!(
            ws.recv(Duration::from_secs(2)).unwrap(),
            Some(Message::Text(r#"{"type":"ready"}"#.into()))
        );
        ws.send_text("ping").unwrap();
        assert_eq!(
            ws.recv(Duration::from_secs(2)).unwrap(),
            Some(Message::Text("pong".into()))
        );
        assert_eq!(
            ws.recv(Duration::from_secs(2)).unwrap(),
            Some(Message::Close(Some(1000), "done".into()))
        );
        assert!(matches!(
            ws.recv(Duration::from_millis(10)),
            Err(WsError::Closed {
                code: Some(1000),
                ..
            })
        ));
    }

    #[test]
    fn a_quiet_socket_waits_no_longer_than_asked() {
        let url = serve(|s| {
            std::thread::sleep(Duration::from_millis(600));
            write_frame(s, OP_TEXT, b"late").unwrap();
            std::thread::sleep(Duration::from_millis(200));
        });
        let url = Url::parse(&url).unwrap();
        let mut ws = WebSocket::connect(&client(), &url, "/", &[]).unwrap();
        let started = Instant::now();
        assert_eq!(ws.recv(Duration::from_millis(100)).unwrap(), None);
        assert!(started.elapsed() < Duration::from_millis(400));
        assert_eq!(
            ws.recv(Duration::from_secs(3)).unwrap(),
            Some(Message::Text("late".into()))
        );
    }

    #[test]
    fn a_refused_upgrade_comes_back_with_its_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let _ = read_request_head(&mut s).unwrap();
            let body = r#"{"error":{"code":"server_not_listening","message":"no"}}"#;
            write!(
                s,
                "HTTP/1.1 409 Conflict\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let url = Url::parse(&format!("http://{addr}")).unwrap();
        match WebSocket::connect(&client(), &url, "/", &[]) {
            Err(WsError::Refused(r)) => {
                assert_eq!(r.status, 409);
                assert!(r.text().contains("server_not_listening"), "{}", r.text());
            }
            other => panic!("{other:?}"),
        }
    }
}
