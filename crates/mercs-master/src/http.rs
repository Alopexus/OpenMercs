//! **A small blocking HTTP/1.1 client** over `std::net::TcpStream` (ADR
//! 0157), enough for the master server's JSON calls and nothing more.
//!
//! - One connection a request, `Connection: close`; no pooling, no
//!   keep-alive, no proxies, no cookies, no compression.
//! - `http://` and `https://`; TLS through `rustls` with the ring provider,
//!   the server's name checked against the trust roots
//!   ([`crate::roots::system_roots`], the system's and the built-in list,
//!   by default, or a test's own,
//!   [`Roots::Only`]).
//! - Bodies by `Content-Length`, by `Transfer-Encoding: chunked`, or up to
//!   the connection's close; at most [`HttpOptions::max_body`] bytes.
//! - A timeout on the connect, on each read and write, and on the whole
//!   exchange ([`HttpOptions::deadline`]), so a server that drips a byte at a
//!   time cannot hold a caller past it.
//! - **No redirect is followed**: a 3xx comes back as a [`Response`] like
//!   any other, and the caller decides (the master never redirects).

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

/// The `User-Agent` every request carries.
pub const USER_AGENT: &str = concat!("OpenMercs/", env!("CARGO_PKG_VERSION"));

/// The most header bytes a response may carry before its body.
const MAX_HEAD: usize = 64 * 1024;

/// `http://` or `https://`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    #[must_use]
    pub fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// **A base address**: a scheme, a host, a port and a path prefix (no
/// trailing `/`; empty for the root). No user, query or fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub scheme: Scheme,
    /// The host's name, or an IP address (an IPv6 one without brackets).
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    /// **Parse `http[s]://host[:port][/path]`**. A trailing `/` is dropped;
    /// a user, a query or a fragment is refused, as is any other scheme.
    pub fn parse(text: &str) -> Result<Self, HttpError> {
        let bad = |why: &str| HttpError::Url(format!("{text:?}: {why}"));
        let text_trim = text.trim();
        let (scheme, rest) = match text_trim.split_once("://") {
            Some((s, rest)) if s.eq_ignore_ascii_case("http") => (Scheme::Http, rest),
            Some((s, rest)) if s.eq_ignore_ascii_case("https") => (Scheme::Https, rest),
            Some(_) => return Err(bad("only http:// and https://")),
            None => return Err(bad("no http:// or https://")),
        };
        if rest.contains(['?', '#']) {
            return Err(bad("a query or fragment in a base address"));
        }
        let (authority, path) = match rest.find('/') {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        if authority.contains('@') {
            return Err(bad("a user in the address"));
        }
        let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
            let (host, after) = inner
                .split_once(']')
                .ok_or_else(|| bad("an IPv6 address without its ]"))?;
            if host.parse::<std::net::Ipv6Addr>().is_err() {
                return Err(bad("not an IPv6 address in the brackets"));
            }
            let port = match after {
                "" => None,
                p => Some(p.strip_prefix(':').ok_or_else(|| bad("junk after ]"))?),
            };
            (host, port)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (authority, None),
            }
        };
        if host.is_empty()
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
        {
            return Err(bad("no host, or a host with characters a host has not"));
        }
        let port = match port {
            None => scheme.default_port(),
            Some(p) => p
                .parse::<u16>()
                .ok()
                .filter(|&p| p != 0)
                .ok_or_else(|| bad("a port from 1 to 65535"))?,
        };
        Ok(Self {
            scheme,
            host: host.to_ascii_lowercase(),
            port,
            path: path.trim_end_matches('/').to_owned(),
        })
    }

    /// The `Host` header: the host, bracketed when IPv6, and the port when
    /// it is not the scheme's own.
    #[must_use]
    pub fn host_header(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == self.scheme.default_port() {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scheme = match self.scheme {
            Scheme::Http => "http",
            Scheme::Https => "https",
        };
        write!(f, "{scheme}://{}{}", self.host_header(), self.path)
    }
}

impl std::str::FromStr for Url {
    type Err = HttpError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// The methods the master's calls use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

/// **What went wrong** before a response was read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// The address would not parse.
    Url(String),
    /// The host's name did not resolve.
    Resolve(String),
    /// No connection: refused, unreachable.
    Connect(String),
    /// The connect, a read or write, or the whole exchange took too long;
    /// which one.
    Timeout(&'static str),
    /// TLS: no trust roots, a certificate not trusted or not for this
    /// host, a handshake that failed.
    Tls(String),
    /// The connection failed mid-exchange.
    Io(String),
    /// The server's answer was not HTTP/1.1 as this client reads it.
    Protocol(String),
    /// The body is longer than [`HttpOptions::max_body`].
    TooLarge(usize),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(e) => write!(f, "a bad address: {e}"),
            Self::Resolve(e) => write!(f, "the name did not resolve: {e}"),
            Self::Connect(e) => write!(f, "no connection: {e}"),
            Self::Timeout(what) => write!(f, "timed out ({what})"),
            Self::Tls(e) => write!(f, "TLS: {e}"),
            Self::Io(e) => write!(f, "the connection failed: {e}"),
            Self::Protocol(e) => write!(f, "not an HTTP answer this client reads: {e}"),
            Self::TooLarge(max) => write!(f, "the answer is over {max} bytes"),
        }
    }
}

impl std::error::Error for HttpError {}

/// Which certificates a TLS connection trusts.
#[derive(Debug, Clone, Default)]
pub enum Roots {
    /// The operating system's joined by the built-in list
    /// ([`crate::roots::system_roots`]).
    #[default]
    System,
    /// These alone (a test's own authority).
    Only(Vec<CertificateDer<'static>>),
}

/// **A client's limits.**
#[derive(Debug, Clone)]
pub struct HttpOptions {
    /// Each address's connect.
    pub connect_timeout: Duration,
    /// Each read and each write.
    pub io_timeout: Duration,
    /// The whole exchange, from the connect to the body's last byte.
    pub deadline: Duration,
    /// The largest body read.
    pub max_body: usize,
    pub roots: Roots,
}

impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(5),
            io_timeout: Duration::from_secs(10),
            deadline: Duration::from_secs(20),
            // The whole list at the master's cap (2000 servers) is about
            // 1.2 MB.
            max_body: 8 * 1024 * 1024,
            roots: Roots::System,
        }
    }
}

/// **An answer**: its status, its headers (names in lower case) and its
/// body, de-chunked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The first header of this name (any case).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The body as text (lossy).
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// **The client.** Cheap to keep; it makes its TLS configuration on the
/// first `https://` request and keeps it.
#[derive(Debug)]
pub struct HttpClient {
    options: HttpOptions,
    tls: OnceLock<Result<Arc<ClientConfig>, String>>,
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new(HttpOptions::default())
    }
}

impl HttpClient {
    #[must_use]
    pub fn new(options: HttpOptions) -> Self {
        Self {
            options,
            tls: OnceLock::new(),
        }
    }

    #[must_use]
    pub fn options(&self) -> &HttpOptions {
        &self.options
    }

    fn tls_config(&self) -> Result<Arc<ClientConfig>, HttpError> {
        self.tls
            .get_or_init(|| {
                let roots = match &self.options.roots {
                    Roots::System => crate::roots::system_roots()?,
                    Roots::Only(certs) => {
                        let mut store = RootCertStore::empty();
                        let (added, _) = store.add_parsable_certificates(certs.iter().cloned());
                        if added == 0 {
                            return Err("none of the given roots parsed".to_owned());
                        }
                        Arc::new(store)
                    }
                };
                let provider = Arc::new(rustls::crypto::ring::default_provider());
                let config = ClientConfig::builder_with_provider(provider)
                    .with_safe_default_protocol_versions()
                    .map_err(|e| e.to_string())?
                    .with_root_certificates(roots)
                    .with_no_client_auth();
                Ok(Arc::new(config))
            })
            .clone()
            .map_err(HttpError::Tls)
    }

    /// **One request**: `method` to `url`'s host at `url.path` followed by
    /// `path` (which may carry a query), with `headers` and, when given, a
    /// body (`Content-Length` always sent then, `0` for an empty one).
    pub fn request(
        &self,
        method: Method,
        url: &Url,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Response, HttpError> {
        let started = Instant::now();
        let deadline = started + self.options.deadline;
        let mut conn = self.connect(url, deadline)?;
        let mut head = format!(
            "{} {}{} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {USER_AGENT}\r\nAccept: application/json\r\nConnection: close\r\n",
            method.as_str(),
            url.path,
            if path.is_empty() { "/" } else { path },
            url.host_header(),
        );
        for (name, value) in headers {
            if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
                return Err(HttpError::Protocol(format!("a bad header {name:?}")));
            }
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if let Some(body) = body {
            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        head.push_str("\r\n");
        let mut out = head.into_bytes();
        if let Some(body) = body {
            out.extend_from_slice(body);
        }
        conn.set_timeouts(self.options.io_timeout, deadline)?;
        conn.write_all(&out)
            .and_then(|()| conn.flush())
            .map_err(|e| io_error(e, "write"))?;
        let mut reader = Reader {
            conn,
            buf: Vec::new(),
            pos: 0,
            io_timeout: self.options.io_timeout,
            deadline,
        };
        read_response(&mut reader, self.options.max_body)
    }

    pub(crate) fn connect(&self, url: &Url, deadline: Instant) -> Result<Conn, HttpError> {
        let addrs: Vec<SocketAddr> = match url.host.parse::<IpAddr>() {
            Ok(ip) => vec![SocketAddr::new(ip, url.port)],
            Err(_) => (url.host.as_str(), url.port)
                .to_socket_addrs()
                .map_err(|e| HttpError::Resolve(format!("{}: {e}", url.host)))?
                .collect(),
        };
        if addrs.is_empty() {
            return Err(HttpError::Resolve(format!("{}: no address", url.host)));
        }
        let mut last = HttpError::Connect(url.host.clone());
        let mut stream = None;
        for addr in addrs {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(HttpError::Timeout("connect"));
            }
            match TcpStream::connect_timeout(&addr, self.options.connect_timeout.min(left)) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    last = HttpError::Timeout("connect");
                }
                Err(e) => last = HttpError::Connect(format!("{addr}: {e}")),
            }
        }
        let stream = stream.ok_or(last)?;
        let _ = stream.set_nodelay(true);
        match url.scheme {
            Scheme::Http => Ok(Conn::Plain(stream)),
            Scheme::Https => {
                let config = self.tls_config()?;
                let name = ServerName::try_from(url.host.clone())
                    .map_err(|e| HttpError::Tls(format!("{}: {e}", url.host)))?;
                let tls = ClientConnection::new(config, name)
                    .map_err(|e| HttpError::Tls(e.to_string()))?;
                let mut tls = StreamOwned::new(tls, stream);
                tls.sock
                    .set_read_timeout(Some(self.options.io_timeout))
                    .and_then(|()| tls.sock.set_write_timeout(Some(self.options.io_timeout)))
                    .map_err(|e| HttpError::Io(e.to_string()))?;
                // The handshake now, so its failure reads as TLS's.
                while tls.conn.is_handshaking() {
                    if Instant::now() >= deadline {
                        return Err(HttpError::Timeout("TLS handshake"));
                    }
                    tls.conn
                        .complete_io(&mut tls.sock)
                        .map_err(|e| tls_error(e, "TLS handshake"))?;
                }
                Ok(Conn::Tls(Box::new(tls)))
            }
        }
    }
}

/// A rustls failure inside an `io::Error` as TLS's, a timeout as one.
fn tls_error(e: io::Error, what: &'static str) -> HttpError {
    if matches!(
        e.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ) {
        return HttpError::Timeout(what);
    }
    match e
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
    {
        Some(tls) => HttpError::Tls(tls.to_string()),
        None if e.kind() == io::ErrorKind::InvalidData => HttpError::Tls(e.to_string()),
        None => HttpError::Io(e.to_string()),
    }
}

pub(crate) fn io_error(e: io::Error, what: &'static str) -> HttpError {
    tls_error(e, what)
}

pub(crate) enum Conn {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Conn {
    pub(crate) fn sock(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => &s.sock,
        }
    }

    /// Each read and write at most `io`, and never past `deadline`.
    pub(crate) fn set_timeouts(&self, io: Duration, deadline: Instant) -> Result<(), HttpError> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(HttpError::Timeout("the whole exchange"));
        }
        let t = Some(io.min(left));
        self.sock()
            .set_read_timeout(t)
            .and_then(|()| self.sock().set_write_timeout(t))
            .map_err(|e| HttpError::Io(e.to_string()))
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

/// A buffered reader over the connection that keeps to the deadline.
struct Reader {
    conn: Conn,
    buf: Vec<u8>,
    pos: usize,
    io_timeout: Duration,
    deadline: Instant,
}

impl Reader {
    /// More bytes into the buffer; `false` at the connection's end.
    fn fill(&mut self) -> Result<bool, HttpError> {
        if self.pos > 0 && self.pos == self.buf.len() {
            self.buf.clear();
            self.pos = 0;
        }
        self.conn.set_timeouts(self.io_timeout, self.deadline)?;
        let mut chunk = [0u8; 16 * 1024];
        loop {
            match self.conn.read(&mut chunk) {
                Ok(0) => return Ok(false),
                Ok(n) => {
                    self.buf.extend_from_slice(&chunk[..n]);
                    return Ok(true);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // A TLS peer that closes without its close_notify: the end,
                // which a body with a length or chunks still checks.
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => {
                    return Err(match io_error(e, "read") {
                        HttpError::Timeout(_) if Instant::now() >= self.deadline => {
                            HttpError::Timeout("the whole exchange")
                        }
                        other => other,
                    });
                }
            }
        }
    }

    /// A line ending in CRLF (or LF), without it; at most `max` bytes.
    fn line(&mut self, max: usize) -> Result<String, HttpError> {
        loop {
            if let Some(at) = self.buf[self.pos..].iter().position(|&b| b == b'\n') {
                let raw = &self.buf[self.pos..self.pos + at];
                let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
                let line = String::from_utf8_lossy(raw).into_owned();
                self.pos += at + 1;
                return Ok(line);
            }
            if self.buf.len() - self.pos > max {
                return Err(HttpError::Protocol("a line too long".into()));
            }
            if !self.fill()? {
                return Err(HttpError::Protocol(
                    "the connection closed mid-answer".into(),
                ));
            }
        }
    }

    /// Exactly `n` bytes onto `out`.
    fn exact(&mut self, n: usize, out: &mut Vec<u8>) -> Result<(), HttpError> {
        let mut left = n;
        while left > 0 {
            if self.pos == self.buf.len() && !self.fill()? {
                return Err(HttpError::Protocol("the connection closed mid-body".into()));
            }
            let take = left.min(self.buf.len() - self.pos);
            out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
            self.pos += take;
            left -= take;
        }
        Ok(())
    }

    /// Everything to the connection's end onto `out`, at most `max`.
    fn read_to_close(&mut self, max: usize, out: &mut Vec<u8>) -> Result<(), HttpError> {
        loop {
            out.extend_from_slice(&self.buf[self.pos..]);
            self.pos = self.buf.len();
            if out.len() > max {
                return Err(HttpError::TooLarge(max));
            }
            if !self.fill()? {
                return Ok(());
            }
        }
    }
}

fn read_response(r: &mut Reader, max_body: usize) -> Result<Response, HttpError> {
    loop {
        let status_line = r.line(MAX_HEAD)?;
        let mut parts = status_line.splitn(3, ' ');
        let version = parts.next().unwrap_or_default();
        if !version.starts_with("HTTP/1.") {
            return Err(HttpError::Protocol(format!(
                "the status line {status_line:?}"
            )));
        }
        let status: u16 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .filter(|s| (100..1000).contains(s))
            .ok_or_else(|| HttpError::Protocol(format!("the status line {status_line:?}")))?;
        let mut headers = Vec::new();
        let mut head_bytes = status_line.len();
        loop {
            let line = r.line(MAX_HEAD)?;
            if line.is_empty() {
                break;
            }
            head_bytes += line.len();
            if head_bytes > MAX_HEAD {
                return Err(HttpError::Protocol("the headers are too long".into()));
            }
            if line.starts_with([' ', '\t']) {
                return Err(HttpError::Protocol("a folded header".into()));
            }
            let (name, value) = line
                .split_once(':')
                .ok_or_else(|| HttpError::Protocol(format!("the header {line:?}")))?;
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
        // An interim answer (100 Continue): the real one follows.
        if (100..200).contains(&status) && status != 101 {
            continue;
        }
        let mut response = Response {
            status,
            headers,
            body: Vec::new(),
        };
        if status == 204 || status == 304 || (100..200).contains(&status) {
            return Ok(response);
        }
        let chunked = response.header("transfer-encoding").is_some_and(|te| {
            te.rsplit(',')
                .next()
                .is_some_and(|last| last.trim().eq_ignore_ascii_case("chunked"))
        });
        if chunked {
            read_chunked(r, max_body, &mut response.body)?;
        } else if let Some(len) = content_length(&response)? {
            if len > max_body {
                return Err(HttpError::TooLarge(max_body));
            }
            r.exact(len, &mut response.body)?;
        } else {
            r.read_to_close(max_body, &mut response.body)?;
        }
        return Ok(response);
    }
}

/// The `Content-Length`, every copy of it the same.
fn content_length(response: &Response) -> Result<Option<usize>, HttpError> {
    let mut found: Option<usize> = None;
    for (_, v) in response
        .headers
        .iter()
        .filter(|(n, _)| n == "content-length")
    {
        for part in v.split(',') {
            let n: usize = part
                .trim()
                .parse()
                .map_err(|_| HttpError::Protocol(format!("Content-Length {v:?}")))?;
            if found.is_some_and(|f| f != n) {
                return Err(HttpError::Protocol("two Content-Lengths".into()));
            }
            found = Some(n);
        }
    }
    Ok(found)
}

fn read_chunked(r: &mut Reader, max: usize, out: &mut Vec<u8>) -> Result<(), HttpError> {
    loop {
        let line = r.line(1024)?;
        let size = line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size, 16)
            .map_err(|_| HttpError::Protocol(format!("the chunk size {line:?}")))?;
        if size == 0 {
            // The trailers, to their empty line.
            while !r.line(MAX_HEAD)?.is_empty() {}
            return Ok(());
        }
        if out.len().saturating_add(size) > max {
            return Err(HttpError::TooLarge(max));
        }
        r.exact(size, out)?;
        if !r.line(16)?.is_empty() {
            return Err(HttpError::Protocol("no CRLF after a chunk".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::{Answer, StandIn};

    fn client() -> HttpClient {
        HttpClient::new(HttpOptions {
            connect_timeout: Duration::from_secs(2),
            io_timeout: Duration::from_millis(500),
            deadline: Duration::from_secs(3),
            ..HttpOptions::default()
        })
    }

    #[test]
    fn urls_parse_and_refuse() {
        let u = Url::parse("https://master.openmercs.com").unwrap();
        assert_eq!(
            (u.scheme, u.host.as_str(), u.port, u.path.as_str()),
            (Scheme::Https, "master.openmercs.com", 443, "")
        );
        assert_eq!(u.to_string(), "https://master.openmercs.com");
        let u = Url::parse("http://127.0.0.1:8787/").unwrap();
        assert_eq!((u.port, u.path.as_str()), (8787, ""));
        assert_eq!(u.host_header(), "127.0.0.1:8787");
        let u = Url::parse("HTTP://[::1]:9/base/").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.path.as_str()),
            ("::1", 9, "/base")
        );
        assert_eq!(u.to_string(), "http://[::1]:9/base");
        for bad in [
            "ftp://x",
            "master.openmercs.com",
            "http://",
            "http://a:0",
            "http://a:70000",
            "http://u@a",
            "http://a/?q",
            "http://[::1",
            "http://[nope]:1",
            "http://a b",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_request_and_its_body_by_length() {
        let s = StandIn::start(|req| {
            assert_eq!(
                req.header("host"),
                Some(format!("127.0.0.1:{}", req.local_port).as_str())
            );
            assert_eq!(req.header("connection"), Some("close"));
            Answer::json(201, format!("{{\"got\":{}}}", req.body.len()))
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let r = client()
            .request(
                Method::Post,
                &url,
                "/v1/servers",
                &[("Content-Type", "application/json")],
                Some(b"{\"a\":1}"),
            )
            .unwrap();
        assert_eq!(r.status, 201);
        assert_eq!(r.text(), "{\"got\":7}");
        let seen = s.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].method.as_str(), seen[0].path.as_str()),
            ("POST", "/v1/servers")
        );
        assert_eq!(seen[0].header("content-length"), Some("7"));
        assert_eq!(seen[0].header("content-type"), Some("application/json"));
    }

    #[test]
    fn put_delete_and_an_empty_body() {
        let s = StandIn::start(|req| Answer::json(200, format!("\"{}\"", req.method))).unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let c = client();
        assert_eq!(
            c.request(Method::Put, &url, "/x", &[], Some(b"{}"))
                .unwrap()
                .text(),
            "\"PUT\""
        );
        assert_eq!(
            c.request(Method::Delete, &url, "/x", &[], Some(b""))
                .unwrap()
                .text(),
            "\"DELETE\""
        );
        let seen = s.requests();
        assert_eq!(seen[1].header("content-length"), Some("0"));
        assert!(seen[1].body.is_empty());
    }

    #[test]
    fn a_chunked_body_is_put_together() {
        let body: String = (0..500).map(|i| format!("{i},")).collect();
        let expect = body.clone();
        let s = StandIn::start(move |_| Answer {
            chunked: Some(7),
            ..Answer::json(200, body.clone())
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let r = client()
            .request(Method::Get, &url, "/v1/servers", &[], None)
            .unwrap();
        assert_eq!(r.header("transfer-encoding"), Some("chunked"));
        assert_eq!(r.text(), expect);
    }

    #[test]
    fn a_body_to_the_close_and_an_interim_answer() {
        let s = StandIn::start(|_| Answer {
            raw: Some(
                b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nX-A: b\r\n\r\nto the end"
                    .to_vec(),
            ),
            ..Answer::json(200, String::new())
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let r = client().request(Method::Get, &url, "", &[], None).unwrap();
        assert_eq!(
            (r.status, r.header("x-a"), r.text().as_str()),
            (200, Some("b"), "to the end")
        );
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let s = StandIn::start(|_| Answer {
            headers: vec![("Location".into(), "http://127.0.0.1:1/elsewhere".into())],
            ..Answer::json(302, String::new())
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let r = client()
            .request(Method::Get, &url, "/v1", &[], None)
            .unwrap();
        assert_eq!(r.status, 302);
        assert_eq!(s.requests().len(), 1);
    }

    #[test]
    fn a_silent_server_times_out_and_a_dripping_one_meets_the_deadline() {
        let s = StandIn::start(|_| Answer {
            delay: Some(Duration::from_secs(2)),
            ..Answer::json(200, "{}".into())
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let t = Instant::now();
        let e = client()
            .request(Method::Get, &url, "/", &[], None)
            .unwrap_err();
        assert_eq!(e, HttpError::Timeout("read"), "{e}");
        assert!(
            t.elapsed() < Duration::from_millis(1_500),
            "{:?}",
            t.elapsed()
        );
        // A byte every 200 ms: each read is in time, the whole is not.
        let s = StandIn::start(|_| Answer {
            drip: Some(Duration::from_millis(200)),
            ..Answer::json(200, "x".repeat(100))
        })
        .unwrap();
        let url = Url::parse(&s.url()).unwrap();
        let t = Instant::now();
        let e = client()
            .request(Method::Get, &url, "/", &[], None)
            .unwrap_err();
        assert_eq!(e, HttpError::Timeout("the whole exchange"), "{e}");
        assert!(
            t.elapsed() < Duration::from_millis(4_000),
            "{:?}",
            t.elapsed()
        );
    }

    #[test]
    fn a_closed_port_is_no_connection() {
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let url = Url::parse(&format!("http://127.0.0.1:{port}")).unwrap();
        let e = client()
            .request(Method::Get, &url, "/", &[], None)
            .unwrap_err();
        assert!(
            matches!(e, HttpError::Connect(_) | HttpError::Timeout("connect")),
            "{e}"
        );
    }

    #[test]
    fn bad_answers_are_refused() {
        for (raw, max, what) in [
            (&b"SSH-2.0-OpenSSH\r\n\r\n"[..], 1024, "status"),
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort",
                1024,
                "mid-body",
            ),
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nContent-Length: 5\r\n\r\nabcde",
                1024,
                "two",
            ),
            (
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n",
                1024,
                "chunk size",
            ),
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 2000\r\n\r\n",
                1000,
                "over",
            ),
        ] {
            let raw = raw.to_vec();
            let s = StandIn::start(move |_| Answer {
                raw: Some(raw.clone()),
                ..Answer::json(200, String::new())
            })
            .unwrap();
            let url = Url::parse(&s.url()).unwrap();
            let c = HttpClient::new(HttpOptions {
                max_body: max,
                io_timeout: Duration::from_millis(500),
                ..HttpOptions::default()
            });
            let e = c.request(Method::Get, &url, "/", &[], None).unwrap_err();
            assert!(e.to_string().contains(what), "{what}: {e}");
        }
    }

    // ---------------------------------------------------------------- TLS

    /// A certificate authority, and a server certificate for 127.0.0.1 it
    /// signed: (the authority's DER, the server's chain, its key).
    fn authority(
        for_the_loopback: bool,
    ) -> (
        CertificateDer<'static>,
        Vec<CertificateDer<'static>>,
        rustls::pki_types::PrivateKeyDer<'static>,
    ) {
        use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair, SanType};
        let ca_key = KeyPair::generate().unwrap();
        let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca.distinguished_name
            .push(rcgen::DnType::CommonName, "OpenMercs test authority");
        let ca_cert = ca.self_signed(&ca_key).unwrap();
        let key = KeyPair::generate().unwrap();
        let mut leaf = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        if for_the_loopback {
            leaf.subject_alt_names
                .push(SanType::IpAddress(IpAddr::from([127, 0, 0, 1])));
        }
        let leaf_cert = leaf.signed_by(&key, &ca_cert, &ca_key).unwrap();
        (
            ca_cert.der().clone(),
            vec![leaf_cert.der().clone(), ca_cert.der().clone()],
            rustls::pki_types::PrivateKeyDer::Pkcs8(key.serialize_der().into()),
        )
    }

    /// A TLS server on 127.0.0.1 that answers each request with `body`;
    /// its port, and the requests' first lines as it read them.
    fn tls_server(
        chain: Vec<CertificateDer<'static>>,
        key: rustls::pki_types::PrivateKeyDer<'static>,
        body: &'static str,
        connections: usize,
    ) -> (u16, std::thread::JoinHandle<Vec<String>>) {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = Arc::new(
            rustls::ServerConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(chain, key)
                .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let mut lines = Vec::new();
            for _ in 0..connections {
                let Ok((sock, _)) = listener.accept() else {
                    break;
                };
                sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut tls = StreamOwned::new(conn, sock);
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    match tls.read(&mut byte) {
                        Ok(1) => head.push(byte[0]),
                        _ => break,
                    }
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                lines.push(text.lines().next().unwrap_or_default().to_owned());
                if head.ends_with(b"\r\n\r\n") {
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                        body.len()
                    );
                    let _ = tls.write_all(answer.as_bytes());
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                }
            }
            lines
        });
        (port, thread)
    }

    #[test]
    fn https_through_a_trusted_authority() {
        let (ca, chain, key) = authority(true);
        let (port, server) = tls_server(chain, key, "{\"servers\":[]}", 1);
        let c = HttpClient::new(HttpOptions {
            roots: Roots::Only(vec![ca]),
            io_timeout: Duration::from_secs(3),
            ..HttpOptions::default()
        });
        let url = Url::parse(&format!("https://127.0.0.1:{port}")).unwrap();
        let r = c
            .request(Method::Get, &url, "/v1/servers", &[], None)
            .unwrap();
        assert_eq!((r.status, r.text().as_str()), (200, "{\"servers\":[]}"));
        assert_eq!(server.join().unwrap(), ["GET /v1/servers HTTP/1.1"]);
    }

    #[test]
    fn https_refuses_an_authority_it_does_not_trust() {
        let (_, chain, key) = authority(true);
        let (other_ca, _, _) = authority(true);
        let (port, server) = tls_server(chain, key, "{}", 1);
        let c = HttpClient::new(HttpOptions {
            roots: Roots::Only(vec![other_ca]),
            ..HttpOptions::default()
        });
        let url = Url::parse(&format!("https://127.0.0.1:{port}")).unwrap();
        let e = c.request(Method::Get, &url, "/v1", &[], None).unwrap_err();
        // The same authority's name with another key: its signature fails.
        assert!(
            matches!(&e, HttpError::Tls(m) if m.contains("invalid peer certificate")),
            "{e}"
        );
        // No request was read.
        assert_eq!(server.join().unwrap(), [""]);
    }

    /// The default roots (the system's joined by the built-in list) refuse
    /// an authority in neither, with a plain error.
    #[test]
    fn https_with_the_default_roots_refuses_an_authority_in_neither() {
        let (_, chain, key) = authority(true);
        let (port, server) = tls_server(chain, key, "{}", 1);
        let c = HttpClient::new(HttpOptions::default());
        assert!(matches!(c.options().roots, Roots::System));
        let url = Url::parse(&format!("https://127.0.0.1:{port}")).unwrap();
        let e = c.request(Method::Get, &url, "/v1", &[], None).unwrap_err();
        assert_eq!(
            e.to_string(),
            "TLS: invalid peer certificate: UnknownIssuer"
        );
        assert_eq!(server.join().unwrap(), [""]);
    }

    #[test]
    fn https_refuses_a_certificate_for_another_name() {
        let (ca, chain, key) = authority(false);
        let (port, server) = tls_server(chain, key, "{}", 1);
        let c = HttpClient::new(HttpOptions {
            roots: Roots::Only(vec![ca]),
            ..HttpOptions::default()
        });
        // The certificate names localhost alone, not 127.0.0.1.
        let url = Url::parse(&format!("https://127.0.0.1:{port}")).unwrap();
        let e = c.request(Method::Get, &url, "/v1", &[], None).unwrap_err();
        assert!(
            matches!(&e, HttpError::Tls(m) if m.contains("not valid for name \"127.0.0.1\"")),
            "{e}"
        );
        assert_eq!(server.join().unwrap(), [""]);
    }
}
