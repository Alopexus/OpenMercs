//! **The game port mapped on the host's router** (ADR 0162): a thread of
//! its own asks the router to forward the game's UDP port
//! ([`mercs_master::portmap`]: PCP, then NAT-PMP, then UPnP-IGD), renews
//! the lease at half its length, and deletes the mapping when the server
//! stops (the listing's end: `quit`, Ctrl+C, the window closing).
//!
//! **When**: `--portmap` (`on`, `off`, or the router's address,
//! [`option`]); by default only when the server lists itself on the
//! internet (`--master`). A game bound to the loopback never asks a router
//! ([`mercs_master::portmap::MapConfig::allowed_from`]): only stand-ins on
//! the loopback, a test's.
//!
//! What it comes to is [`PortMap`], in the listing's state
//! (`ListingNow::mapping`): the NAT verdict reads it (`crate::nat`), so a
//! mapped port is listed and shown as reached directly; every step, and
//! each protocol's failure, is a line in the log, and the state a line in
//! the status. A router that maps nothing leaves the server as it was:
//! hole punching (ADR 0160).

use std::net::{IpAddr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use mercs_master::portmap::{self, MapConfig, Mapped, PMP_PORT, Protocol};

use crate::cli::Args;
use crate::listing::{ListingNow, Stop};

/// How long the stop waits for the deletion.
const DELETE_WAIT: Duration = Duration::from_secs(6);

/// **The mapping as the status shows it.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortMap {
    /// Asking the router, these protocols in turn.
    Asking(Vec<Protocol>),
    Mapped {
        protocol: Protocol,
        /// The game port's address on the LAN, as the router has it.
        internal: SocketAddrV4,
        /// The router's external address and the port it forwards.
        external: SocketAddrV4,
        /// The lease in seconds; zero: until removed.
        lease_s: u64,
    },
    /// No protocol mapped it: each one's reason, in order.
    Failed(Vec<(Protocol, String)>),
    /// A mapping lost: its renewal failed, and asking again mapped nothing.
    Lost(String),
    /// Deleted from the router at the stop (or the deletion's failure).
    Removed(Result<(), String>),
}

impl PortMap {
    /// The external address while mapped.
    #[must_use]
    pub fn external(&self) -> Option<SocketAddrV4> {
        match self {
            Self::Mapped { external, .. } => Some(*external),
            _ => None,
        }
    }

    fn of(m: &Mapped) -> Self {
        Self::Mapped {
            protocol: m.protocol,
            internal: m.internal,
            external: m.external,
            lease_s: m.lifetime.as_secs(),
        }
    }

    /// **The state in a line** (`port mapping: ...`); `blocked`: why a
    /// mapping made does not reach the internet.
    #[must_use]
    pub fn line(&self, blocked: Option<&str>) -> String {
        match self {
            Self::Asking(protocols) => format!(
                "port mapping: asking the router ({})",
                protocols
                    .iter()
                    .map(|p| p.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Mapped {
                protocol,
                internal,
                external,
                lease_s,
            } => {
                let lease = portmap::lease_words(Duration::from_secs(*lease_s));
                match blocked {
                    None => format!(
                        "port mapping: UDP {} forwarded from {external} by {protocol} ({lease}, renewed at half)",
                        internal.port()
                    ),
                    Some(why) => format!(
                        "port mapping: UDP {} forwarded from {external} by {protocol}, but {why}; players still come in by hole punching",
                        internal.port()
                    ),
                }
            }
            Self::Failed(failures) => format!(
                "port mapping: none ({}); players still come in by hole punching",
                failures
                    .iter()
                    .map(|(p, why)| format!("{p}: {why}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Self::Lost(why) => {
                format!("port mapping: lost ({why}); players still come in by hole punching")
            }
            Self::Removed(Ok(())) => "port mapping: removed from the router".to_owned(),
            Self::Removed(Err(e)) => format!("port mapping: the removal failed ({e})"),
        }
    }
}

/// **`--portmap`**: when the router is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortmapOption {
    /// Not given: when the server lists itself (`--master`).
    Listed,
    On,
    Off,
    /// `on`, asking PCP and NAT-PMP at this gateway (where the routing
    /// table is not read, or to name another router).
    Gateway(SocketAddr),
}

/// **`--portmap on|off|<router>[:port]`.** A config file says `portmap
/// never` (or `portmap "off"`): its bare `off` leaves an option out, which
/// is the default.
pub fn option(args: &Args) -> Result<PortmapOption, String> {
    let Some(value) = args.get("portmap").map(str::trim) else {
        return Ok(PortmapOption::Listed);
    };
    match value {
        "on" | "true" | "yes" => Ok(PortmapOption::On),
        "off" | "false" | "no" | "none" | "never" => Ok(PortmapOption::Off),
        other => other
            .parse::<SocketAddr>()
            .or_else(|_| {
                other
                    .parse::<IpAddr>()
                    .map(|ip| SocketAddr::new(ip, PMP_PORT))
            })
            .ok()
            .filter(SocketAddr::is_ipv4)
            .map(PortmapOption::Gateway)
            .ok_or_else(|| {
                format!("--portmap: {other:?} is not on, off or a router's IPv4 address")
            }),
    }
}

/// **The mapping's settings** for a game bound to `bind`, listed or not:
/// none when it is off.
#[must_use]
pub fn config_for(option: PortmapOption, listed: bool, bind: IpAddr) -> Option<MapConfig> {
    let gateway = match option {
        PortmapOption::Off => return None,
        PortmapOption::Listed if !listed => return None,
        PortmapOption::Listed | PortmapOption::On => None,
        PortmapOption::Gateway(g) => Some(g),
    };
    Some(MapConfig {
        gateway,
        bind,
        ..MapConfig::default()
    })
}

/// **The mapping's thread**: dropping it (or [`Self::finish`]) deletes the
/// mapping and ends the thread.
pub struct Mapper {
    stop: Arc<Stop>,
    done: mpsc::Receiver<()>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Mapper {
    /// **Start mapping** the game port at `local` with `config`, its state
    /// in `state`; none when nothing may be asked from `local` (a loopback
    /// game and no stand-in on the loopback).
    pub fn spawn(
        config: MapConfig,
        local: SocketAddr,
        state: Arc<Mutex<ListingNow>>,
    ) -> Result<Option<Self>, String> {
        let protocols = config.allowed_from(local.ip());
        if protocols.is_empty() {
            return Ok(None);
        }
        set(&state, PortMap::Asking(protocols.clone()));
        let stop = Arc::new(Stop::default());
        let (done_tx, done) = mpsc::channel();
        let thread = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("mercs-server portmap".into())
                .spawn(move || {
                    run(&config, &protocols, local.port(), &state, &stop);
                    let _ = done_tx.send(());
                })
                .map_err(|e| format!("the port mapping's thread: {e}"))?
        };
        Ok(Some(Self {
            stop,
            done,
            thread: Some(thread),
        }))
    }

    /// Ask the thread to stop (the deletion starts) without waiting.
    pub fn stop(&self) {
        self.stop.set();
    }

    /// Stop, delete the mapping, and wait for it at most [`DELETE_WAIT`].
    pub fn finish(mut self) {
        self.end();
    }

    fn end(&mut self) {
        self.stop.set();
        if let Some(t) = self.thread.take() {
            if self.done.recv_timeout(DELETE_WAIT).is_ok() {
                let _ = t.join();
            } else {
                crate::say!(
                    "mercs-server: port mapping: the removal did not finish in time; the router drops the mapping when its lease ends"
                );
            }
        }
    }
}

impl Drop for Mapper {
    fn drop(&mut self) {
        self.end();
    }
}

fn set(state: &Mutex<ListingNow>, now: PortMap) {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .mapping = Some(now);
}

/// Ask; on a mapping, say it and renew it until stopped, then delete it.
fn map_once(
    config: &MapConfig,
    protocols: &[Protocol],
    port: u16,
    state: &Mutex<ListingNow>,
) -> Option<Mapped> {
    set(state, PortMap::Asking(protocols.to_vec()));
    let attempt = portmap::map(config, protocols, port);
    for (p, why) in &attempt.failures {
        crate::say!("mercs-server: port mapping: {p}: {why}");
    }
    match attempt.mapped {
        Some(m) => {
            crate::say!(
                "mercs-server: port mapping: {}; asked of {}",
                m.line(),
                m.router
            );
            set(state, PortMap::of(&m));
            Some(m)
        }
        None => {
            crate::say!(
                "mercs-server: port mapping: no router mapped the game port; players still come in by hole punching"
            );
            set(state, PortMap::Failed(attempt.failures));
            None
        }
    }
}

fn run(
    config: &MapConfig,
    protocols: &[Protocol],
    port: u16,
    state: &Mutex<ListingNow>,
    stop: &Stop,
) {
    let Some(mut mapped) = map_once(config, protocols, port, state) else {
        stop.wait(None);
        return;
    };
    loop {
        let wait = mapped
            .renew_at()
            .map(|at| at.saturating_duration_since(Instant::now()));
        if stop.wait(wait) {
            break;
        }
        let was = mapped.external;
        match mapped.renew(config) {
            Ok(()) => {
                crate::log::to_file(&format!("port mapping: renewed: {}", mapped.line()));
                if mapped.external != was {
                    crate::say!(
                        "mercs-server: port mapping: the router moved the mapping from {was} to {}",
                        mapped.external
                    );
                }
                set(state, PortMap::of(&mapped));
            }
            Err(e) => {
                crate::say!(
                    "mercs-server: port mapping: the renewal failed ({e}); asking the router again"
                );
                // The protocol that mapped it first, then the rest.
                let mut again = vec![mapped.protocol];
                again.extend(protocols.iter().filter(|p| **p != mapped.protocol));
                if let Some(m) = map_once(config, &again, port, state) {
                    mapped = m;
                } else {
                    set(state, PortMap::Lost(e));
                    stop.wait(None);
                    return;
                }
            }
        }
    }
    let removed = mapped.delete(config);
    match &removed {
        Ok(()) => crate::say!(
            "mercs-server: port mapping: removed UDP {} ({}) from the router",
            mapped.external,
            mapped.protocol
        ),
        Err(e) => crate::say!(
            "mercs-server: port mapping: the removal failed ({e}); {}",
            if mapped.lifetime.is_zero() {
                "the router keeps the mapping until it is removed there".to_owned()
            } else {
                format!("the router drops it within {} s", mapped.lifetime.as_secs())
            }
        ),
    }
    set(state, PortMap::Removed(removed));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Opt;

    fn args(words: &[&str]) -> Args {
        let known = vec![Opt {
            name: "portmap",
            takes_value: true,
        }];
        Args::parse_known(words.iter().map(|w| (*w).to_owned()), &known).unwrap()
    }

    #[test]
    fn the_option() {
        assert_eq!(option(&args(&[])), Ok(PortmapOption::Listed));
        assert_eq!(option(&args(&["--portmap", "on"])), Ok(PortmapOption::On));
        assert_eq!(option(&args(&["--portmap", "off"])), Ok(PortmapOption::Off));
        assert_eq!(
            option(&args(&["--portmap", "never"])),
            Ok(PortmapOption::Off)
        );
        assert_eq!(
            option(&args(&["--portmap", "192.168.1.1"])),
            Ok(PortmapOption::Gateway("192.168.1.1:5351".parse().unwrap()))
        );
        assert_eq!(
            option(&args(&["--portmap", "127.0.0.3:6000"])),
            Ok(PortmapOption::Gateway("127.0.0.3:6000".parse().unwrap()))
        );
        assert!(option(&args(&["--portmap", "router"])).is_err());
        assert!(option(&args(&["--portmap", "::1"])).is_err());
        let any = IpAddr::from([0, 0, 0, 0]);
        // By default, only listed.
        assert!(config_for(PortmapOption::Listed, false, any).is_none());
        let c = config_for(PortmapOption::Listed, true, any).unwrap();
        assert_eq!((c.gateway, c.bind), (None, any));
        assert!(config_for(PortmapOption::Off, true, any).is_none());
        assert!(config_for(PortmapOption::On, false, any).is_some());
    }

    #[test]
    fn the_lines() {
        let mapped = PortMap::Mapped {
            protocol: Protocol::NatPmp,
            internal: "192.168.1.20:47100".parse().unwrap(),
            external: "203.0.113.5:47100".parse().unwrap(),
            lease_s: 3600,
        };
        assert_eq!(
            mapped.line(None),
            "port mapping: UDP 47100 forwarded from 203.0.113.5:47100 by NAT-PMP (a lease of 3600 s, renewed at half)"
        );
        assert_eq!(
            PortMap::Failed(vec![
                (
                    Protocol::Pcp,
                    "192.168.1.1:5351: no answer (3 tries over 1.8 s)".into()
                ),
                (
                    Protocol::Upnp,
                    "no router answered the search in 2.0 s".into()
                ),
            ])
            .line(None),
            "port mapping: none (PCP: 192.168.1.1:5351: no answer (3 tries over 1.8 s); UPnP-IGD: no router answered the search in 2.0 s); players still come in by hole punching"
        );
        assert_eq!(
            PortMap::Asking(Protocol::ALL.to_vec()).line(None),
            "port mapping: asking the router (PCP, NAT-PMP, UPnP-IGD)"
        );
        assert_eq!(
            mapped.external(),
            Some("203.0.113.5:47100".parse().unwrap())
        );
    }
}
