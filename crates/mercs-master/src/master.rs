//! **The master's calls** (PROTOCOL.md, *Endpoints*): what the master is,
//! the list, and a server's registration, heartbeat and removal.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;

use crate::http::{HttpClient, HttpError, HttpOptions, Method, Response, Url};
use crate::protocol::{
    ErrorBody, ErrorCode, Heartbeat, HeartbeatAck, ListQuery, MasterInfo, Refusal, Registered,
    Registration, SIGNATURE_HEADER, ServerList, TIMESTAMP_HEADER,
};
use crate::sign;

/// **What a call came to instead of its answer.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterError {
    /// The master was not reached, or its answer not read whole.
    Http(HttpError),
    /// The master refused, with its error body.
    Refused(Refusal),
    /// An answer that is neither the call's nor an error body (a redirect,
    /// a proxy's page): its status and the start of its body.
    Unexpected { status: u16, body: String },
    /// A body that did not read as the call's answer.
    BadAnswer(String),
}

impl MasterError {
    /// The refusal's code, when the master refused.
    #[must_use]
    pub fn code(&self) -> Option<&ErrorCode> {
        match self {
            Self::Refused(r) => Some(&r.code),
            _ => None,
        }
    }

    /// The refusal's `Retry-After`.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Refused(r) => r.retry_after,
            _ => None,
        }
    }

    /// **Worth retrying at the next interval** (PROTOCOL.md: "on 5xx or a
    /// network error, retry"): the master not reached, or a fault of its
    /// own (an unknown 5xx too).
    #[must_use]
    pub fn transient(&self) -> bool {
        match self {
            Self::Http(_) => true,
            Self::Refused(r) => r.status >= 500,
            Self::Unexpected { status, .. } => *status >= 500,
            Self::BadAnswer(_) => false,
        }
    }
}

impl fmt::Display for MasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "{e}"),
            Self::Refused(r) => write!(f, "refused: {r}"),
            Self::Unexpected { status, body } => {
                write!(f, "an unexpected answer ({status}): {body}")
            }
            Self::BadAnswer(e) => write!(f, "an answer that did not read: {e}"),
        }
    }
}

impl std::error::Error for MasterError {}

impl From<HttpError> for MasterError {
    fn from(e: HttpError) -> Self {
        Self::Http(e)
    }
}

/// **A server's place on the list**: its id and secret (in memory only,
/// as PROTOCOL.md asks), what the master said at the registration, and the
/// last timestamp signed, so the next is always later.
#[derive(Clone, PartialEq, Eq)]
pub struct Listing {
    pub id: String,
    secret: [u8; 32],
    /// The public address the master saw.
    pub address: String,
    pub heartbeat_s: u64,
    pub expires_in_s: u64,
    last_timestamp: u64,
}

impl fmt::Debug for Listing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listing")
            .field("id", &self.id)
            .field("secret", &"<kept>")
            .field("address", &self.address)
            .field("heartbeat_s", &self.heartbeat_s)
            .finish_non_exhaustive()
    }
}

impl Listing {
    /// The heartbeat's interval the master asked for.
    #[must_use]
    pub fn interval(&self) -> Duration {
        Duration::from_secs(self.heartbeat_s.max(1))
    }

    /// **The next timestamp**: `max(now, last + 1)` in milliseconds.
    fn next_timestamp(&mut self) -> u64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        self.last_timestamp = now.max(self.last_timestamp + 1);
        self.last_timestamp
    }

    /// Note that the master has seen a timestamp up to `at` (after a
    /// `replayed`: the next one is later).
    pub fn seen_timestamp(&mut self, at: u64) {
        self.last_timestamp = self.last_timestamp.max(at);
    }

    /// **A signed call's two headers' values** for `method` on `path` (the
    /// path as the master sees it, a base's prefix included) over `body`:
    /// the timestamp and the signature (the rendezvous socket's opening,
    /// ADR 0160).
    pub(crate) fn sign(&mut self, method: &str, path: &str, body: &[u8]) -> (String, String) {
        let timestamp = self.next_timestamp().to_string();
        let sig = sign::signature(&self.secret, method, path, &timestamp, body);
        (timestamp, sig)
    }
}

/// **A master server**, at its base address.
#[derive(Debug)]
pub struct Master {
    base: Url,
    http: HttpClient,
}

impl Master {
    /// The master at `url` with the default limits.
    pub fn new(url: &str) -> Result<Self, MasterError> {
        Self::with_options(url, HttpOptions::default())
    }

    /// **The master the game uses**: [`crate::master_url`]'s.
    pub fn from_env() -> Result<Self, MasterError> {
        Self::new(&crate::master_url())
    }

    pub fn with_options(url: &str, options: HttpOptions) -> Result<Self, MasterError> {
        Ok(Self {
            base: Url::parse(url)?,
            http: HttpClient::new(options),
        })
    }

    #[must_use]
    pub fn url(&self) -> &Url {
        &self.base
    }

    /// The HTTP client every call goes through (the rendezvous's socket
    /// opens on it, ADR 0160).
    pub(crate) fn http(&self) -> &HttpClient {
        &self.http
    }

    /// **`GET /v1`**: what the master is.
    pub fn info(&self) -> Result<MasterInfo, MasterError> {
        let r = self
            .http
            .request(Method::Get, &self.base, "/v1", &[], None)?;
        answer(&r, 200)
    }

    /// **`GET /v1/servers`**: the list, filtered by `query`. Refresh no
    /// more often than every 5 s (the master's cache is that old anyway).
    pub fn list(&self, query: &ListQuery) -> Result<ServerList, MasterError> {
        let path = format!("/v1/servers{}", query.to_query());
        let r = self
            .http
            .request(Method::Get, &self.base, &path, &[], None)?;
        answer(&r, 200)
    }

    /// **`POST /v1/servers`**: register; the listing to heartbeat with.
    ///
    /// A master from before the `locked` field refuses a registration that
    /// carries it (`unknown_field`); the game registers again without it,
    /// so a passworded server is listed there, unmarked, as it was.
    pub fn register(&self, registration: &Registration) -> Result<Listing, MasterError> {
        match self.register_once(registration) {
            Err(MasterError::Refused(r))
                if registration.locked
                    && r.code == ErrorCode::UnknownField
                    && r.field.as_deref() == Some("locked") =>
            {
                self.register_once(&Registration {
                    locked: false,
                    ..registration.clone()
                })
            }
            other => other,
        }
    }

    fn register_once(&self, registration: &Registration) -> Result<Listing, MasterError> {
        let body =
            serde_json::to_vec(registration).map_err(|e| MasterError::BadAnswer(e.to_string()))?;
        let r = self.http.request(
            Method::Post,
            &self.base,
            "/v1/servers",
            &[("Content-Type", "application/json")],
            Some(&body),
        )?;
        let got: Registered = answer(&r, 201)?;
        let secret = sign::unhex32(&got.secret)
            .ok_or_else(|| MasterError::BadAnswer("the secret is not 64 hex digits".into()))?;
        Ok(Listing {
            id: got.id,
            secret,
            address: got.address,
            heartbeat_s: got.heartbeat_s,
            expires_in_s: got.expires_in_s,
            last_timestamp: 0,
        })
    }

    /// **`PUT /v1/servers/{id}`**, signed: the heartbeat.
    pub fn heartbeat(
        &self,
        listing: &mut Listing,
        heartbeat: &Heartbeat,
    ) -> Result<HeartbeatAck, MasterError> {
        let body =
            serde_json::to_vec(heartbeat).map_err(|e| MasterError::BadAnswer(e.to_string()))?;
        let r = self.signed(Method::Put, listing, &body)?;
        let ack: HeartbeatAck = answer(&r, 200)?;
        listing.heartbeat_s = ack.next_heartbeat_s;
        listing.expires_in_s = ack.expires_in_s;
        Ok(ack)
    }

    /// **`DELETE /v1/servers/{id}`**, signed over the empty body: off the
    /// list.
    pub fn remove(&self, listing: &mut Listing) -> Result<(), MasterError> {
        let r = self.signed(Method::Delete, listing, b"")?;
        let _: serde_json::Value = answer(&r, 200)?;
        Ok(())
    }

    fn signed(
        &self,
        method: Method,
        listing: &mut Listing,
        body: &[u8],
    ) -> Result<Response, MasterError> {
        let path = format!("/v1/servers/{}", listing.id);
        // The signature covers the path as the master sees it, the base's
        // own prefix included.
        let signed_path = format!("{}{path}", self.base.path);
        let timestamp = listing.next_timestamp().to_string();
        let sig = sign::signature(
            &listing.secret,
            method.as_str(),
            &signed_path,
            &timestamp,
            body,
        );
        let mut headers = vec![
            (TIMESTAMP_HEADER, timestamp.as_str()),
            (SIGNATURE_HEADER, sig.as_str()),
        ];
        if !body.is_empty() {
            headers.push(("Content-Type", "application/json"));
        }
        Ok(self
            .http
            .request(method, &self.base, &path, &headers, Some(body))?)
    }
}

/// **The call's answer**: `ok`'s status read as `T`; the error body as a
/// [`Refusal`]; anything else as unexpected.
pub(crate) fn answer<T: DeserializeOwned>(r: &Response, ok: u16) -> Result<T, MasterError> {
    if r.status == ok {
        return serde_json::from_slice(&r.body).map_err(|e| MasterError::BadAnswer(e.to_string()));
    }
    match serde_json::from_slice::<ErrorBody>(&r.body) {
        Ok(body) => Err(MasterError::Refused(Refusal {
            status: r.status,
            code: ErrorCode::parse(&body.error.code),
            message: body.error.message,
            field: body.error.field,
            retry_after: r
                .header("retry-after")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(Duration::from_secs),
        })),
        Err(_) => Err(MasterError::Unexpected {
            status: r.status,
            body: r.text().chars().take(200).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Action, ServerState};
    use crate::stand_in::{Answer, StandIn};
    use std::sync::{Arc, Mutex};

    fn fast() -> HttpOptions {
        HttpOptions {
            io_timeout: Duration::from_secs(2),
            deadline: Duration::from_secs(4),
            ..HttpOptions::default()
        }
    }

    fn registration() -> Registration {
        Registration {
            name: "Loopback".into(),
            port: 47100,
            mode: "melee".into(),
            map: "FRE2".into(),
            slots: 4,
            rules: "enhanced".into(),
            version: crate::listing_version(),
            fingerprint: "ab".repeat(32),
            players: 0,
            state: ServerState::Lobby,
            locked: false,
        }
    }

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn the_list_with_its_filters() {
        let s = StandIn::start(|req| {
            assert_eq!(req.path, "/v1/servers");
            assert_eq!(req.query, "mode=team&not_full=1");
            Answer::json(200, r#"{"generated_at":5,"servers":[]}"#.into())
        })
        .unwrap();
        let m = Master::with_options(&s.url(), fast()).unwrap();
        let q = ListQuery {
            mode: Some("team".into()),
            not_full: true,
            ..ListQuery::default()
        };
        assert_eq!(
            m.list(&q).unwrap(),
            ServerList {
                generated_at: 5,
                servers: Vec::new()
            }
        );
    }

    #[test]
    fn register_heartbeat_and_remove_are_signed_as_the_protocol_says() {
        // Each call: its method, path, timestamp, body and whether its
        // signature was right.
        type Call = (String, String, String, Vec<u8>, bool);
        let seen: Arc<Mutex<Vec<Call>>> = Arc::default();
        let log = seen.clone();
        let s = StandIn::start(move |req| {
            let secret = sign::unhex32(SECRET).unwrap();
            let (ts, sig) = (
                req.header("x-mercs-timestamp").unwrap_or_default().to_owned(),
                req.header("x-mercs-signature").unwrap_or_default().to_owned(),
            );
            let good = sign::verify(&secret, &req.method, &req.path, &ts, &req.body, &sig);
            log.lock()
                .unwrap()
                .push((req.method.clone(), req.path.clone(), ts, req.body.clone(), good));
            match req.method.as_str() {
                "POST" => {
                    let r: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                    assert_eq!(r["name"], "Loopback");
                    Answer::json(
                        201,
                        format!(
                            r#"{{"id":"0123456789abcdef0123456789abcdef","secret":"{SECRET}","address":"127.0.0.1","heartbeat_s":30,"expires_in_s":90}}"#
                        ),
                    )
                }
                "PUT" => Answer::json(200, r#"{"next_heartbeat_s":25,"expires_in_s":90}"#.into()),
                "DELETE" => Answer::json(200, r#"{"removed":true}"#.into()),
                _ => Answer::json(405, String::new()),
            }
        })
        .unwrap();
        let m = Master::with_options(&s.url(), fast()).unwrap();
        let mut l = m.register(&registration()).unwrap();
        assert_eq!((l.address.as_str(), l.heartbeat_s), ("127.0.0.1", 30));
        assert!(
            !format!("{l:?}").contains(SECRET),
            "the secret stays out of logs"
        );
        let hb = Heartbeat {
            players: 1,
            map: "FRE2".into(),
            state: ServerState::Playing,
            reached: true,
        };
        m.heartbeat(&mut l, &hb).unwrap();
        assert_eq!(l.heartbeat_s, 25);
        m.heartbeat(&mut l, &hb).unwrap();
        m.remove(&mut l).unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 4);
        let path = "/v1/servers/0123456789abcdef0123456789abcdef";
        for (i, method) in ["PUT", "PUT", "DELETE"].iter().enumerate() {
            let (m, p, _, _, good) = &seen[i + 1];
            assert_eq!(
                (m.as_str(), p.as_str(), *good),
                (*method, path, true),
                "{i}"
            );
        }
        assert_eq!(
            seen[1].3,
            br#"{"players":1,"map":"FRE2","state":"playing","reached":true}"#
        );
        assert!(seen[3].3.is_empty());
        let ts: Vec<u64> = seen[1..].iter().map(|s| s.2.parse().unwrap()).collect();
        assert!(ts[0] < ts[1] && ts[1] < ts[2], "strictly later: {ts:?}");
    }

    #[test]
    fn a_refusal_carries_its_code_field_and_retry_after() {
        let s = StandIn::start(|req| match req.method.as_str() {
            "POST" => Answer {
                headers: vec![("Retry-After".into(), "7".into())],
                ..Answer::json(
                    429,
                    r#"{"error":{"code":"rate_limited","message":"slow down"}}"#.into(),
                )
            },
            _ => Answer::json(
                404,
                r#"{"error":{"code":"not_found","message":"no such route or server"}}"#.into(),
            ),
        })
        .unwrap();
        let m = Master::with_options(&s.url(), fast()).unwrap();
        let e = m.register(&registration()).unwrap_err();
        assert_eq!(e.code(), Some(&ErrorCode::RateLimited));
        assert_eq!(e.retry_after(), Some(Duration::from_secs(7)));
        assert!(!e.transient());
        let MasterError::Refused(r) = &e else {
            panic!("{e}")
        };
        assert_eq!(r.action(), Action::Wait);
        assert_eq!(
            e.to_string(),
            "refused: rate_limited (429): slow down; retry after 7 s"
        );
        let mut l = Listing {
            id: "gone".into(),
            secret: [0; 32],
            address: String::new(),
            heartbeat_s: 30,
            expires_in_s: 90,
            last_timestamp: 0,
        };
        let hb = Heartbeat {
            players: 0,
            map: "FRE2".into(),
            state: ServerState::Lobby,
            reached: false,
        };
        let e = m.heartbeat(&mut l, &hb).unwrap_err();
        assert_eq!(e.code(), Some(&ErrorCode::NotFound));
    }

    #[test]
    fn a_field_at_fault_and_a_page_that_is_no_error_body() {
        let s = StandIn::start(|req| match req.method.as_str() {
            "POST" => Answer::json(
                400,
                r#"{"error":{"code":"invalid_field","message":"\"port\" must be an integer from 1 to 65535","field":"port"}}"#.into(),
            ),
            _ => Answer::json(502, "<html>Bad gateway</html>".into()),
        })
        .unwrap();
        let m = Master::with_options(&s.url(), fast()).unwrap();
        let MasterError::Refused(r) = m.register(&registration()).unwrap_err() else {
            panic!("a refusal")
        };
        assert_eq!(
            (r.code, r.field.as_deref()),
            (ErrorCode::InvalidField, Some("port"))
        );
        let e = m.info().unwrap_err();
        assert!(
            matches!(&e, MasterError::Unexpected { status: 502, .. }),
            "{e}"
        );
        assert!(e.transient());
    }

    #[test]
    fn a_master_not_there_is_a_network_error_worth_retrying() {
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let m = Master::with_options(&format!("http://127.0.0.1:{port}"), fast()).unwrap();
        let e = m.list(&ListQuery::default()).unwrap_err();
        assert!(matches!(e, MasterError::Http(_)), "{e}");
        assert!(e.transient());
    }

    #[test]
    fn a_base_path_is_signed_with_the_call() {
        let s = StandIn::start(|req| {
            let secret = sign::unhex32(SECRET).unwrap();
            let ok = sign::verify(
                &secret,
                &req.method,
                &req.path,
                req.header("x-mercs-timestamp").unwrap_or_default(),
                &req.body,
                req.header("x-mercs-signature").unwrap_or_default(),
            );
            assert_eq!(req.path, "/master/v1/servers/abc");
            if ok {
                Answer::json(200, r#"{"removed":true}"#.into())
            } else {
                Answer::json(
                    401,
                    r#"{"error":{"code":"bad_signature","message":"no"}}"#.into(),
                )
            }
        })
        .unwrap();
        let m = Master::with_options(&format!("{}/master/", s.url()), fast()).unwrap();
        let mut l = Listing {
            id: "abc".into(),
            secret: sign::unhex32(SECRET).unwrap(),
            address: String::new(),
            heartbeat_s: 30,
            expires_in_s: 90,
            last_timestamp: 0,
        };
        m.remove(&mut l).unwrap();
    }
}
