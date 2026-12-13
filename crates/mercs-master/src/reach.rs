//! **A client's way in to a listed server** (ADR 0160; PROTOCOL.md, *What
//! the game's side needs to do*, the client's step 3): a direct connection
//! first; when it times out, STUN from a fresh socket, the master's
//! introduction, a punch toward the server from that socket while the
//! server punches back, and the connection again on it.
//!
//! [`Stage`] says what it is doing as it goes (the MULTIPLAYER page shows
//! it), and [`ReachError::plain`] what came of it in the player's words.

use std::fmt;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use mercs_net::nat_relay::{self, Route};
use mercs_net::stun::{self, QueryOptions, StunError};
use mercs_net::transport::{Client, TransportOptions, certificate_refused};

use crate::master::Master;
use crate::rendezvous::RendezvousError;

/// **What the way in is doing.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Connecting straight to the listed address.
    Direct,
    /// Asking STUN for this computer's internet address.
    Stun,
    /// Asking the master to introduce it to the server.
    Introducing,
    /// Punching through, and connecting again.
    Punching,
}

impl Stage {
    /// What the page says.
    #[must_use]
    pub fn said(self) -> &'static str {
        match self {
            Self::Direct => "connecting",
            Self::Stun => "no direct answer; learning this computer's internet address",
            Self::Introducing => "asking the master to introduce us to the host",
            Self::Punching => "reaching through the host's router",
        }
    }
}

/// **How the way in goes.**
#[derive(Clone)]
pub struct ReachOptions {
    /// The STUN servers (`host:port`, comma-separated); the first that
    /// answers is used.
    pub stun: String,
    pub stun_query: QueryOptions,
    /// Punches sent before the connection again, and the gap between.
    pub punches: u32,
    pub punch_gap: Duration,
    /// Where this computer sends to reach an address ([`nat_relay`]'s,
    /// in a test; the identity otherwise).
    pub route: Route,
}

impl Default for ReachOptions {
    fn default() -> Self {
        Self {
            stun: stun::DEFAULT_SERVER.to_owned(),
            stun_query: QueryOptions::default(),
            punches: 5,
            punch_gap: Duration::from_millis(50),
            route: nat_relay::direct(),
        }
    }
}

impl fmt::Debug for ReachOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReachOptions")
            .field("stun", &self.stun)
            .field("punches", &self.punches)
            .finish_non_exhaustive()
    }
}

/// **Why the way in failed.**
#[derive(Debug)]
pub enum ReachError {
    /// The direct connection failed for a reason a punch does not mend (a
    /// certificate not the one listed), or there was no master to ask.
    Direct(io::Error),
    /// The direct connection timed out and STUN did not answer.
    Stun { direct: io::Error, stun: StunError },
    /// The direct connection timed out and the master would not
    /// introduce us.
    Introduction {
        direct: io::Error,
        rendezvous: RendezvousError,
    },
    /// The punch was made and the connection still failed.
    Punched {
        server: SocketAddr,
        error: io::Error,
    },
}

impl ReachError {
    /// **What the player is told**, in a sentence or two.
    #[must_use]
    pub fn plain(&self) -> String {
        const FORWARD: &str = "The host can forward the game's UDP port on their router, or a friend whose connection accepts players may be better placed to host.";
        match self {
            Self::Direct(e) => format!("The server did not answer: {e}."),
            Self::Stun { stun, .. } => format!(
                "The server did not answer, and this computer could not learn its internet address to reach through the host's router ({stun}). {FORWARD}"
            ),
            Self::Introduction { rendezvous, .. } => match rendezvous.code() {
                Some("server_not_listening") => format!(
                    "The server did not answer, and it is not taking introductions through the master. {FORWARD}"
                ),
                Some("not_found") => {
                    "The server did not answer, and the master no longer lists it.".to_owned()
                }
                Some("rate_limited") => {
                    "The server did not answer, and too many players are joining it at once; try again in a minute.".to_owned()
                }
                _ => format!(
                    "The server did not answer, and the master could not introduce us ({rendezvous})."
                ),
            },
            Self::Punched { .. } => format!(
                "The server did not answer, even after reaching through the host's router. Their router (or yours) may be one that hole punching cannot pass, such as a \"symmetric\" or a carrier's NAT. {FORWARD}"
            ),
        }
    }
}

impl fmt::Display for ReachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct(e) => write!(f, "direct: {e}"),
            Self::Stun { direct, stun } => write!(f, "direct: {direct}; then {stun}"),
            Self::Introduction { direct, rendezvous } => {
                write!(f, "direct: {direct}; then the introduction: {rendezvous}")
            }
            Self::Punched { server, error } => {
                write!(f, "after punching toward {server}: {error}")
            }
        }
    }
}

impl std::error::Error for ReachError {}

/// **Connect to the listed server** `id` at `endpoint`, its certificate
/// `fingerprint` pinned: directly, then (with a `master`) through the
/// host's router. The address connected to and the connection.
pub fn connect(
    master: Option<&Master>,
    id: &str,
    endpoint: SocketAddr,
    fingerprint: [u8; 32],
    transport: TransportOptions,
    options: &ReachOptions,
    progress: &mut dyn FnMut(Stage),
) -> Result<(SocketAddr, Client), ReachError> {
    let route = &options.route;
    progress(Stage::Direct);
    let direct = match Client::connect(route(endpoint), Some(fingerprint), transport) {
        Ok(client) => return Ok((endpoint, client)),
        Err(e) if certificate_refused(&e) => return Err(ReachError::Direct(e)),
        Err(e) => e,
    };
    let Some(master) = master else {
        return Err(ReachError::Direct(direct));
    };
    progress(Stage::Stun);
    let socket = match UdpSocket::bind(Client::bind_for(route(endpoint))) {
        Ok(s) => s,
        Err(e) => {
            return Err(ReachError::Stun {
                direct,
                stun: StunError::Io(e.to_string()),
            });
        }
    };
    let mapped = match ask_stun(&socket, endpoint.is_ipv4(), options) {
        Ok(m) => m,
        Err(stun) => return Err(ReachError::Stun { direct, stun }),
    };
    progress(Stage::Introducing);
    let intro = match master.introduce(id, mapped) {
        Ok(i) => i,
        Err(rendezvous) => return Err(ReachError::Introduction { direct, rendezvous }),
    };
    progress(Stage::Punching);
    let to = route(intro.server);
    stun::punch(&socket, to, options.punches, options.punch_gap);
    match Client::connect_on(socket, to, Some(fingerprint), transport) {
        Ok(client) => Ok((intro.server, client)),
        Err(error) => Err(ReachError::Punched {
            server: intro.server,
            error,
        }),
    }
}

/// The first STUN address of the family that answers.
fn ask_stun(socket: &UdpSocket, v4: bool, options: &ReachOptions) -> Result<SocketAddr, StunError> {
    let mut last = None;
    for server in stun::resolve(&options.stun, v4)? {
        match stun::query(socket, (options.route)(server), &options.stun_query) {
            Ok(mapped) => return Ok(mapped),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| StunError::Io("no STUN server".into())))
}
