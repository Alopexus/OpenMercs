//! **The master's bodies and error codes** (`tools/master-server/PROTOCOL.md`,
//! version 1), field for field.
//!
//! What the game sends is written exactly (the master refuses a field it
//! does not know); what it reads ignores fields it does not know, so the
//! master may add some without breaking a build in players' hands.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The protocol's version this crate speaks (`GET /v1`'s `protocol`).
pub const PROTOCOL: u32 = 1;

/// **A free-for-all game's mode** in the listing (the plan's MercNet
/// `FREE` maps, a scene without `--team`).
pub const MODE_FREE_FOR_ALL: &str = "melee";
/// **A team game's mode** (`TEAM` maps, ADR 0142).
pub const MODE_TEAM: &str = "team";
/// **A co-op lobby's mode** (ADR 0222): the commander's lobby, listed while
/// it forms. Its `map` is the contract's scene (`lobby` before one is
/// chosen), `slots` the pilots wanted (the commander and three), `players`
/// the pilots in, `rules` the preset.
pub const MODE_COOP: &str = "coop";

/// The bounds the master holds a registration to (PROTOCOL.md, *Limits*).
pub const NAME_MAX_CHARS: usize = 48;
pub const NAME_MAX_BYTES: usize = 192;
pub const VERSION_MAX: usize = 32;
pub const MAP_MAX: usize = 32;
pub const TOKEN_MAX: usize = 24;
pub const SLOTS_MAX: u8 = 32;

/// The headers of a signed call.
pub const TIMESTAMP_HEADER: &str = "X-Mercs-Timestamp";
pub const SIGNATURE_HEADER: &str = "X-Mercs-Signature";

/// Where a listed server stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerState {
    Lobby,
    Playing,
    Debrief,
    /// A state this build does not know (read only; never sent).
    #[serde(other, skip_serializing)]
    Unknown,
}

impl ServerState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lobby => "lobby",
            Self::Playing => "playing",
            Self::Debrief => "debrief",
            Self::Unknown => "unknown",
        }
    }
}

/// `GET /v1`: what the master is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MasterInfo {
    pub service: String,
    pub protocol: u32,
    pub heartbeat_s: u64,
    pub expires_in_s: u64,
}

/// **One server of the list** (`GET /v1/servers`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedServer {
    pub id: String,
    pub name: String,
    /// The public address the master saw it register from.
    pub address: String,
    pub port: u16,
    /// `address:port`, IPv6 in brackets: ready to connect to.
    pub endpoint: String,
    pub mode: String,
    pub map: String,
    pub slots: u8,
    pub players: u8,
    pub rules: String,
    /// [`crate::listing_version`] of the server's build: a client joins
    /// only a server whose version is its own.
    pub version: String,
    /// 64 hex: the SHA-256 of the server's certificate, which the client
    /// pins.
    pub fingerprint: String,
    pub state: ServerState,
    /// The host asks for a password at the join (the browser draws a
    /// lock). A master from before the field lists none.
    #[serde(default)]
    pub locked: bool,
    /// The continent (`EU`, `NA`, ...), or none when the master could not
    /// place the address.
    #[serde(default)]
    pub region: Option<String>,
    pub listed_s: u64,
    #[serde(default)]
    pub last_reached_s: Option<u64>,
    /// Listed ten minutes and no client reached it in the last ten.
    #[serde(default)]
    pub unreached: bool,
}

impl ListedServer {
    /// The endpoint as a socket address, when it parses.
    #[must_use]
    pub fn socket_addr(&self) -> Option<std::net::SocketAddr> {
        self.endpoint.parse().ok()
    }

    /// The fingerprint's 32 bytes, when it is 64 hex digits.
    #[must_use]
    pub fn fingerprint_bytes(&self) -> Option<[u8; 32]> {
        crate::sign::unhex32(&self.fingerprint)
    }

    /// Whether this build's client can join it (its version is this
    /// build's [`crate::listing_version`]).
    #[must_use]
    pub fn joinable(&self) -> bool {
        self.version == crate::listing_version()
    }
}

/// **The list**, as of `generated_at` (milliseconds since 1970).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerList {
    pub generated_at: u64,
    pub servers: Vec<ListedServer>,
}

/// A continent the list filters by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Af,
    An,
    As,
    Eu,
    Na,
    Oc,
    Sa,
}

impl Region {
    pub const ALL: [Self; 7] = [
        Self::Af,
        Self::An,
        Self::As,
        Self::Eu,
        Self::Na,
        Self::Oc,
        Self::Sa,
    ];

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Af => "AF",
            Self::An => "AN",
            Self::As => "AS",
            Self::Eu => "EU",
            Self::Na => "NA",
            Self::Oc => "OC",
            Self::Sa => "SA",
        }
    }

    /// From its two letters, any case.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|r| r.code().eq_ignore_ascii_case(code))
    }
}

/// **The list's filters**, all combined with AND; the default lists every
/// server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListQuery {
    pub mode: Option<String>,
    /// Matched ignoring case.
    pub map: Option<String>,
    pub rules: Option<String>,
    /// Usually [`crate::listing_version`]: only the servers this build can
    /// join.
    pub version: Option<String>,
    pub region: Option<Region>,
    /// Only servers with a free slot.
    pub not_full: bool,
}

impl ListQuery {
    /// The query string, `?` included; empty when nothing filters.
    #[must_use]
    pub fn to_query(&self) -> String {
        let mut parts = Vec::new();
        for (name, value) in [
            ("mode", &self.mode),
            ("map", &self.map),
            ("rules", &self.rules),
            ("version", &self.version),
        ] {
            if let Some(v) = value {
                parts.push(format!("{name}={}", percent(v)));
            }
        }
        if let Some(r) = self.region {
            parts.push(format!("region={}", r.code()));
        }
        if self.not_full {
            parts.push("not_full=1".to_owned());
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("?{}", parts.join("&"))
        }
    }
}

/// A query value with everything but the unreserved characters escaped.
fn percent(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// **A registration** (`POST /v1/servers`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Registration {
    pub name: String,
    /// The UDP game port as the internet sees it.
    pub port: u16,
    pub mode: String,
    pub map: String,
    pub slots: u8,
    pub rules: String,
    pub version: String,
    /// 64 lower-case hex digits.
    pub fingerprint: String,
    pub players: u8,
    pub state: ServerState,
    /// The server asks for a password at the join. Sent only when true: a
    /// master from before the field refuses it (`unknown_field`), and
    /// [`crate::Master::register`] then registers again without it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// **The master's answer to a registration.**
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Registered {
    pub id: String,
    /// 64 hex; kept in memory only.
    pub secret: String,
    /// The public address the master saw.
    pub address: String,
    pub heartbeat_s: u64,
    pub expires_in_s: u64,
}

/// **A heartbeat** (`PUT /v1/servers/{id}`); every field required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Heartbeat {
    pub players: u8,
    pub map: String,
    pub state: ServerState,
    /// A client completed a connection since the heartbeat before.
    pub reached: bool,
}

/// The master's answer to a heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HeartbeatAck {
    pub next_heartbeat_s: u64,
    pub expires_in_s: u64,
}

/// **What the game does about a refusal** (PROTOCOL.md's last column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The request was wrong: a bug, or a field out of bounds; say so.
    FixRequest,
    /// Off Cloudflare only: say so.
    Report,
    /// Sign the call.
    Sign,
    /// The system clock is off; say so and try again.
    CheckClock,
    /// Register again (the entry expired, was removed, or moved address).
    Register,
    /// Send a later timestamp.
    LaterTimestamp,
    /// Stop listing and tell the host.
    Stop,
    /// Try a direct connection instead.
    TryDirect,
    /// Wait `Retry-After`, then try again.
    Wait,
    /// Try again later (a fault in the master).
    RetryLater,
    /// Nothing the game does (admin routes).
    None,
}

/// **The master's error codes**, each with its documented status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCode {
    BadJson,
    MissingField,
    UnknownField,
    InvalidField,
    NoClientAddress,
    Unsigned,
    BadTimestamp,
    StaleTimestamp,
    BadSignature,
    Replayed,
    Unauthorised,
    Banned,
    NotFound,
    MethodNotAllowed,
    AddressChanged,
    ServerNotListening,
    BanListFull,
    BodyTooLarge,
    UpgradeRequired,
    RateLimited,
    TooManyServers,
    TooFrequent,
    RegistryFull,
    /// The report relay (PROTOCOL.md, *Reports*): not a multipart form.
    BadForm,
    /// The report relay has taken its day's reports.
    ReportsFull,
    /// The report relay kept the zip but the tracker took no issue.
    IssueFailed,
    Internal,
    /// A code this build does not know.
    Other(String),
}

impl ErrorCode {
    /// Every code PROTOCOL.md lists, in its table's order.
    pub const ALL: [Self; 27] = [
        Self::BadJson,
        Self::MissingField,
        Self::UnknownField,
        Self::InvalidField,
        Self::NoClientAddress,
        Self::Unsigned,
        Self::BadTimestamp,
        Self::StaleTimestamp,
        Self::BadSignature,
        Self::Replayed,
        Self::Unauthorised,
        Self::Banned,
        Self::NotFound,
        Self::MethodNotAllowed,
        Self::AddressChanged,
        Self::ServerNotListening,
        Self::BanListFull,
        Self::BodyTooLarge,
        Self::UpgradeRequired,
        Self::RateLimited,
        Self::TooManyServers,
        Self::TooFrequent,
        Self::RegistryFull,
        Self::BadForm,
        Self::ReportsFull,
        Self::IssueFailed,
        Self::Internal,
    ];

    #[must_use]
    pub fn parse(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|c| c.as_str() == code)
            .unwrap_or_else(|| Self::Other(code.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::BadJson => "bad_json",
            Self::MissingField => "missing_field",
            Self::UnknownField => "unknown_field",
            Self::InvalidField => "invalid_field",
            Self::NoClientAddress => "no_client_address",
            Self::Unsigned => "unsigned",
            Self::BadTimestamp => "bad_timestamp",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BadSignature => "bad_signature",
            Self::Replayed => "replayed",
            Self::Unauthorised => "unauthorised",
            Self::Banned => "banned",
            Self::NotFound => "not_found",
            Self::MethodNotAllowed => "method_not_allowed",
            Self::AddressChanged => "address_changed",
            Self::ServerNotListening => "server_not_listening",
            Self::BanListFull => "ban_list_full",
            Self::BodyTooLarge => "body_too_large",
            Self::UpgradeRequired => "upgrade_required",
            Self::RateLimited => "rate_limited",
            Self::TooManyServers => "too_many_servers",
            Self::TooFrequent => "too_frequent",
            Self::RegistryFull => "registry_full",
            Self::BadForm => "bad_form",
            Self::ReportsFull => "reports_full",
            Self::IssueFailed => "issue_failed",
            Self::Internal => "internal",
            Self::Other(code) => code,
        }
    }

    /// The status PROTOCOL.md gives the code; none for an unknown one.
    #[must_use]
    pub fn status(&self) -> Option<u16> {
        Some(match self {
            Self::BadJson
            | Self::MissingField
            | Self::UnknownField
            | Self::InvalidField
            | Self::NoClientAddress
            | Self::BadForm => 400,
            Self::Unsigned
            | Self::BadTimestamp
            | Self::StaleTimestamp
            | Self::BadSignature
            | Self::Replayed
            | Self::Unauthorised => 401,
            Self::Banned => 403,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::AddressChanged | Self::ServerNotListening | Self::BanListFull => 409,
            Self::BodyTooLarge => 413,
            Self::UpgradeRequired => 426,
            Self::RateLimited | Self::TooManyServers | Self::TooFrequent => 429,
            Self::RegistryFull | Self::ReportsFull => 503,
            Self::IssueFailed => 502,
            Self::Internal => 500,
            Self::Other(_) => return None,
        })
    }

    /// **What the game does** on this code (PROTOCOL.md's table); an
    /// unknown code by its status: a 5xx retried later, a 429 waited on,
    /// anything else reported.
    #[must_use]
    pub fn action(&self, status: u16) -> Action {
        match self {
            Self::BadJson
            | Self::MissingField
            | Self::UnknownField
            | Self::InvalidField
            | Self::BadTimestamp
            | Self::MethodNotAllowed
            | Self::BodyTooLarge
            | Self::BadForm
            | Self::UpgradeRequired => Action::FixRequest,
            Self::NoClientAddress => Action::Report,
            Self::Unsigned => Action::Sign,
            Self::StaleTimestamp => Action::CheckClock,
            Self::BadSignature | Self::NotFound | Self::AddressChanged => Action::Register,
            Self::Replayed => Action::LaterTimestamp,
            Self::Banned => Action::Stop,
            Self::ServerNotListening => Action::TryDirect,
            Self::RateLimited
            | Self::TooManyServers
            | Self::TooFrequent
            | Self::RegistryFull
            | Self::ReportsFull => Action::Wait,
            Self::Internal => Action::RetryLater,
            Self::Unauthorised | Self::BanListFull | Self::IssueFailed => Action::None,
            Self::Other(_) => match status {
                500..=599 => Action::RetryLater,
                429 => Action::Wait,
                _ => Action::Report,
            },
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// **A refusal**: the master's error body and its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub status: u16,
    pub code: ErrorCode,
    pub message: String,
    /// The field at fault, when one is.
    pub field: Option<String>,
    /// `Retry-After` (on a 429 or a 503).
    pub retry_after: Option<Duration>,
}

impl Refusal {
    #[must_use]
    pub fn action(&self) -> Action {
        self.code.action(self.status)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.code, self.status)?;
        if !self.message.is_empty() {
            write!(f, ": {}", self.message)?;
        }
        if let Some(after) = self.retry_after {
            write!(f, "; retry after {} s", after.as_secs())?;
        }
        Ok(())
    }
}

/// The error body on the wire.
#[derive(Debug, Deserialize)]
pub(crate) struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ErrorDetail {
    pub code: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub field: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every code of PROTOCOL.md's table, its status and its action**,
    /// read from the table itself so a code added there and not here
    /// fails.
    #[test]
    fn every_error_code_of_the_protocol_is_mapped() {
        let protocol = include_str!("../../../tools/master-server/PROTOCOL.md");
        let table: Vec<(String, u16)> = protocol
            .lines()
            .filter_map(|l| {
                let cells: Vec<&str> = l.split('|').map(str::trim).collect();
                let code = cells.get(1)?.strip_prefix('`')?.strip_suffix('`')?;
                let status = cells.get(2)?.parse().ok()?;
                Some((code.to_owned(), status))
            })
            .collect();
        assert_eq!(table.len(), ErrorCode::ALL.len(), "{table:?}");
        for (code, status) in &table {
            let c = ErrorCode::parse(code);
            assert!(!matches!(c, ErrorCode::Other(_)), "{code} is not mapped");
            assert_eq!(c.as_str(), code);
            assert_eq!(c.status(), Some(*status), "{code}");
        }
        // The server's own part of the table.
        let act = |c: &str, s| ErrorCode::parse(c).action(s);
        assert_eq!(act("not_found", 404), Action::Register);
        assert_eq!(act("address_changed", 409), Action::Register);
        assert_eq!(act("bad_signature", 401), Action::Register);
        assert_eq!(act("too_frequent", 429), Action::Wait);
        assert_eq!(act("rate_limited", 429), Action::Wait);
        assert_eq!(act("registry_full", 503), Action::Wait);
        assert_eq!(act("internal", 500), Action::RetryLater);
        assert_eq!(act("banned", 403), Action::Stop);
        assert_eq!(act("stale_timestamp", 401), Action::CheckClock);
        assert_eq!(act("replayed", 401), Action::LaterTimestamp);
        assert_eq!(act("server_not_listening", 409), Action::TryDirect);
        assert_eq!(act("invalid_field", 400), Action::FixRequest);
        assert_eq!(act("something_new", 502), Action::RetryLater);
        assert_eq!(act("something_new", 429), Action::Wait);
        assert_eq!(act("something_new", 400), Action::Report);
        assert_eq!(ErrorCode::parse("something_new").status(), None);
    }

    #[test]
    fn a_query_says_only_what_filters() {
        assert_eq!(ListQuery::default().to_query(), "");
        let q = ListQuery {
            mode: Some("melee".into()),
            map: Some("FRE2".into()),
            rules: None,
            version: Some("0.1.0+p22 x".into()),
            region: Region::from_code("eu"),
            not_full: true,
        };
        assert_eq!(
            q.to_query(),
            "?mode=melee&map=FRE2&version=0.1.0%2Bp22%20x&region=EU&not_full=1"
        );
    }

    /// PROTOCOL.md's own example of a listed server reads, and a field
    /// the master adds later does not break it.
    #[test]
    fn the_protocols_list_example_reads() {
        let fp = "ab".repeat(32);
        let body = format!(
            r#"{{"generated_at":1793423142963,"servers":[{{"id":"0123456789abcdef0123456789abcdef","name":"Hanson's Roughriders","address":"203.0.113.7","port":47100,"endpoint":"203.0.113.7:47100","mode":"melee","map":"luthien","slots":8,"players":3,"rules":"classic","version":"0.1.0","fingerprint":"{fp}","state":"playing","region":"EU","listed_s":1260,"last_reached_s":45,"unreached":false,"later":1}},{{"id":"1","name":"v6","address":"2001:db8::1","port":47100,"endpoint":"[2001:db8::1]:47100","mode":"team","map":"BAS1","slots":4,"players":0,"rules":"enhanced","version":"x","fingerprint":"{fp}","state":"warming","region":null,"listed_s":0,"last_reached_s":null,"unreached":true}}]}}"#
        );
        let list: ServerList = serde_json::from_str(&body).unwrap();
        assert_eq!(list.servers.len(), 2);
        let a = &list.servers[0];
        assert_eq!(a.state, ServerState::Playing);
        assert_eq!(a.socket_addr(), Some("203.0.113.7:47100".parse().unwrap()));
        assert_eq!(a.fingerprint_bytes(), Some([0xab; 32]));
        assert_eq!(a.last_reached_s, Some(45));
        let b = &list.servers[1];
        assert_eq!(b.state, ServerState::Unknown);
        assert_eq!(b.region, None);
        assert_eq!(
            b.socket_addr(),
            Some("[2001:db8::1]:47100".parse().unwrap())
        );
        assert!(b.unreached);
    }

    #[test]
    fn a_registration_and_a_heartbeat_are_written_as_the_protocol_reads_them() {
        let r = Registration {
            name: "Hanson's Roughriders".into(),
            port: 47100,
            mode: MODE_FREE_FOR_ALL.into(),
            map: "luthien".into(),
            slots: 8,
            rules: "classic".into(),
            version: "0.1.0".into(),
            fingerprint: "0".repeat(64),
            players: 0,
            state: ServerState::Lobby,
            locked: false,
        };
        let text = serde_json::to_string(&r).unwrap();
        assert!(text.starts_with(r#"{"name":"Hanson's Roughriders","port":47100,"mode":"melee""#));
        assert!(text.ends_with(r#""players":0,"state":"lobby"}"#), "{text}");
        let h = Heartbeat {
            players: 3,
            map: "luthien".into(),
            state: ServerState::Playing,
            reached: true,
        };
        // The test vector's body, byte for byte.
        assert_eq!(
            serde_json::to_string(&h).unwrap(),
            r#"{"players":3,"map":"luthien","state":"playing","reached":true}"#
        );
    }
}
