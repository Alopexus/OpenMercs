//! **The commander's co-op host in the client** (ADR 0222 §2, §11): the
//! lobby ([`mercs_coop::lobby::CoopLobby`]) held for the CO-OP tab, started
//! by its HOST CO-OP and stopped by STOP, pumped from the shell's loop on
//! every pass (`ShellApp::about_to_wait`) whatever screen is up, so a player
//! who connects while the commander is in the Mechlab is heard.
//!
//! **Where it listens**: `MERCS_COOP_BIND` (`<address:port>`), by default
//! `127.0.0.1:47100`: on this PC only the loopback is bound (a wildcard
//! raises the firewall's prompt), and a LAN game names the LAN address.
//! Each mission's match listens on the next port (`0` stays `0`: the
//! self-tests' free ports).
//!
//! The page itself is drawn by `coop_page.rs` among the campaign's
//! screens, from [`CommanderPage`] alone.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mercs_campaign::coop::PlayerKey;
use mercs_coop::lobby::{CoopDebrief, CoopLobby, LobbyConfig};
use mercs_coop::page::CommanderPage;
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_server::listing::{self, Facts, Hooks, ListingConfig, ListingNow, ListingThread};
use mercs_server::nat::NatConfig;
use mercs_server::status::Listing;
use mercs_shell::{Effect, Shell};

/// Where the lobby listens unless `MERCS_COOP_BIND` says otherwise.
pub(crate) const DEFAULT_BIND: &str = "127.0.0.1:47100";

/// How often the lobby is looked at from the shell's loop.
const PUMP_EVERY: Duration = Duration::from_millis(50);

/// The co-op host's state, kept between frames.
#[derive(Default)]
pub(crate) struct Host {
    lobby: Option<CoopLobby>,
    /// The page as last drawn, to tell the loop when it changed.
    shown: Option<CommanderPage>,
    last_pump: Option<Instant>,
    /// The commander's chat line being written.
    pub draft: String,
    /// Why HOST CO-OP failed, or a refusal the page says.
    pub error: Option<String>,
    /// The lance row whose ASSIGN MECH list is open, by its player's key.
    pub assigning: Option<PlayerKey>,
    /// The mission launched and not yet flown: where the commander's own
    /// client connects.
    flight: Option<Flight>,
    /// The last mission's shared debrief, for the commander's debrief's
    /// co-op panel; cleared at the next launch.
    pub debrief: Option<CoopDebrief>,
    /// **The lobby's password** as typed before HOST CO-OP (empty for
    /// none): a join must prove it, the match's too. Kept until the client
    /// quits, never saved.
    pub password: String,
    /// **List the lobby on the master server's internet list** (off until
    /// the commander turns it on; nothing leaves this PC otherwise).
    pub list_online: bool,
    /// The host's setting for his open question (go-live plan, section 9):
    /// a passworded lobby is listed with a lock; with this on it is not
    /// listed at all and is joined by its address. Off by default.
    pub hide_locked: bool,
    /// The lobby on the list while it forms; removed at a launch, at
    /// STOP and when the client ends.
    listing: Option<ListingThread>,
    /// What the listing's thread reads of the lobby, kept fresh by the
    /// pump (the lobby itself lives on this thread alone).
    facts: Arc<Mutex<Option<Facts>>>,
    listing_state: Arc<Mutex<ListingNow>>,
}

/// **The commander's own flight** into his match: the net game's path, the
/// match on the loopback beside the lobby, his own identity's seat.
pub(crate) struct Flight {
    pub at: SocketAddr,
    pub fingerprint: [u8; 32],
    pub name: String,
    password: String,
}

impl Flight {
    /// The arguments `net_play::play` takes for it, with `extra` after (a
    /// self-test's `--net-seconds`).
    pub(crate) fn arguments(&self, extra: &[String]) -> Vec<String> {
        let hex: String = self
            .fingerprint
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut arguments = vec![
            "--connect".to_owned(),
            self.at.to_string(),
            "--fingerprint".to_owned(),
            hex,
            "--name".to_owned(),
            self.name.clone(),
        ];
        // The commander's own connection passes the same match gate as a guest.
        if !self.password.is_empty() {
            arguments.extend(["--net-password".to_owned(), self.password.clone()]);
        }
        arguments.extend_from_slice(extra);
        arguments
    }
}

/// How long the settlement waits for a match the commander has left to
/// stop.
const END_WAIT: Duration = Duration::from_secs(30);

thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::default());
}

/// **The co-op lobby and a player's lobby let go before the main thread
/// ends**, held by `main` for the whole run. The owner's first flight
/// (2026-11-29): both clients crashed on closing, "thread local panicked on
/// drop": a lobby's transport dropped in a thread-local's destructor, at the
/// thread's end, cannot shut down. Dropped here, while the thread is whole.
pub(crate) struct LetGoAtTheEnd;

impl Drop for LetGoAtTheEnd {
    fn drop(&mut self) {
        with(Host::stop);
        crate::coop_remote::with(crate::coop_remote::Lobby::leave);
    }
}

/// The host, for the page and the loop.
pub(crate) fn with<R>(f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

/// The lobby's address from the lever, or the default.
pub(crate) fn bind_address(var: Option<String>) -> Result<SocketAddr, String> {
    let text = var.unwrap_or_else(|| DEFAULT_BIND.to_owned());
    text.trim()
        .parse()
        .map_err(|_| format!("MERCS_COOP_BIND: not an address and port: {text}"))
}

/// The match's address beside the lobby's: the next port, `0` kept.
pub(crate) fn match_address(lobby: SocketAddr) -> SocketAddr {
    let port = match lobby.port() {
        0 => 0,
        p => p.saturating_add(1),
    };
    SocketAddr::new(lobby.ip(), port)
}

/// This computer's identity key: the commander's seat in every match, the
/// same file `--connect` proves itself with.
pub(crate) fn commander_key() -> PlayerKey {
    crate::net_play::identity().public_key()
}

impl Host {
    /// **HOST CO-OP**: the lobby started over this career, where the lever
    /// says, the commander seated by this computer's identity.
    pub(crate) fn start(&mut self, shell: &Shell, archive: &[u8]) -> Result<SocketAddr, String> {
        if let Some(lobby) = &self.lobby {
            return Ok(lobby.local_addr());
        }
        let bind = bind_address(std::env::var("MERCS_COOP_BIND").ok())?;
        self.start_at(shell, archive, bind, commander_key())
    }

    /// The lobby started at `bind` with `commander`'s key (the self-test's
    /// free port and its own identity).
    pub(crate) fn start_at(
        &mut self,
        shell: &Shell,
        archive: &[u8],
        bind: SocketAddr,
        commander: PlayerKey,
    ) -> Result<SocketAddr, String> {
        if let Some(lobby) = &self.lobby {
            return Ok(lobby.local_addr());
        }
        if shell.career.is_none() {
            return Err("No career is open.".into());
        }
        let bytes = Arc::new(archive.to_vec());
        let config = LobbyConfig {
            bind,
            match_bind: match_address(bind),
            terms: HandshakeTerms {
                build: mercs_server::host::BUILD.to_owned(),
                prj_hash: mercs_server::archive_hash(&bytes),
                mwm_hash: [0; 32],
                packages: Vec::new(),
            },
            password: (!self.password.is_empty()).then(|| self.password.clone()),
            commander,
            auto_admit: false,
            archive: bytes,
            transport: TransportOptions::default(),
            log: true,
            strikes: Vec::new(),
            end_after: None,
        };
        let lobby = CoopLobby::start(config).map_err(|e| format!("The lobby did not open: {e}"))?;
        let at = lobby.local_addr();
        println!("coop: hosting on {at}");
        self.lobby = Some(lobby);
        self.error = None;
        self.shown = None;
        Ok(at)
    }

    /// **STOP**: the lobby closed, every player let go.
    pub(crate) fn stop(&mut self) {
        // Off the list first: its removal is signed while the lobby is up.
        self.listing = None;
        if self.lobby.take().is_some() {
            println!("coop: the lobby closed");
        }
        self.shown = None;
        self.assigning = None;
    }

    /// **LAUNCH while hosting** (ADR 0222 §7, §11): the co-op launch made
    /// through the lobby in place of single player's, the match host started
    /// with each player's seat, every flying player told where; the
    /// commander's own flight kept for the run loop. Not hosting: single
    /// player's launch, untouched.
    pub(crate) fn launch(&mut self, shell: &mut Shell) -> Effect {
        let Some(lobby) = self.lobby.as_mut() else {
            return shell.launch();
        };
        let name = shell
            .career
            .as_ref()
            .and_then(|c| c.crew.iter().find(|p| p.is_player))
            .map_or_else(|| "Commander".to_owned(), |p| p.name.clone());
        match lobby.launch(shell) {
            Ok(mission) => {
                let at = mission.local_addr();
                let at = if at.ip().is_unspecified() {
                    SocketAddr::from(([127, 0, 0, 1], at.port()))
                } else {
                    at
                };
                self.flight = Some(Flight {
                    at,
                    fingerprint: mission.fingerprint(),
                    name,
                    password: self.password.clone(),
                });
                // The shell pump stops while flying. Remove a listed lobby now.
                self.listing = None;
                self.debrief = None;
                println!("coop: launched {} on {at}", mission.launch().scene);
                Effect::Launch(Box::new(mission.launch().clone()))
            }
            Err(why) => {
                // The shell's co-op launch may have marked the mission
                // under way before the assembly failed: stood down.
                if shell.screen == mercs_shell::Screen::Mission {
                    shell.stand_down();
                    if let Some(contract) = &mut shell.contract {
                        contract.mission_pending = false;
                    }
                }
                shell.notice = Some(format!("The co-op launch failed: {why}"));
                Effect::None
            }
        }
    }

    /// The commander's flight, taken once by the run loop.
    pub(crate) fn take_flight(&mut self) -> Option<Flight> {
        self.flight.take()
    }

    /// **After the commander's flight**: the match ended if he left it
    /// early (his leaving ends it for everyone), then settled through the
    /// lobby, the shared debrief told to every player and kept for his own
    /// debrief's panel.
    pub(crate) fn finish(&mut self, shell: &mut Shell) -> Result<CoopDebrief, String> {
        let lobby = self.lobby.as_mut().ok_or("The lobby closed.")?;
        if lobby.mission().is_none() {
            return Err("No co-op mission is in flight.".into());
        }
        if !lobby.mission_over() {
            lobby.end_mission();
        }
        let until = Instant::now() + END_WAIT;
        while !lobby.mission_over() && Instant::now() < until {
            lobby.pump(shell);
            std::thread::sleep(Duration::from_millis(20));
        }
        if !lobby.mission_over() {
            return Err("The match did not stop.".into());
        }
        let debrief = lobby.settle(shell)?;
        println!(
            "coop: settled, success {}, {:?}",
            debrief.success, debrief.lines
        );
        self.debrief = Some(debrief.clone());
        self.shown = None;
        Ok(debrief)
    }

    /// **The lobby on the master's list, or off it**: listed while the
    /// commander asked for it and the lobby forms (no mission in flight),
    /// unless it is locked and he chose to hide a locked lobby. Called from
    /// the pump; the thread reads the facts this keeps.
    fn keep_listing(&mut self, shell: &Shell) {
        let Some(lobby) = self.lobby.as_ref() else {
            return;
        };
        *self
            .facts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(lobby.listing_facts(shell));
        let hidden = self.hide_locked && lobby.locked();
        let want = self.list_online && !hidden && lobby.mission().is_none();
        if !want {
            self.listing = None;
        } else if self.listing.is_none() {
            let mut config = ListingConfig::new(&mercs_master::master_url(), lobby.fingerprint());
            config.nat = NatConfig::from_option(std::env::var("MERCS_COOP_STUN").ok().as_deref());
            let facts = self.facts.clone();
            let hooks = Hooks {
                facts: Box::new(move || {
                    facts
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone()
                }),
                state: self.listing_state.clone(),
                side: Some(lobby.side()),
            };
            match listing::spawn(config, hooks) {
                Ok(thread) => self.listing = Some(thread),
                Err(why) => {
                    self.list_online = false;
                    self.error = Some(format!("The lobby was not listed: {why}"));
                }
            }
        }
    }

    /// Where the lobby stands on the master's list, in a line for the page;
    /// none when it is not to be listed.
    pub(crate) fn listing_line(&self) -> Option<String> {
        if !self.list_online {
            return None;
        }
        if self.hide_locked && self.lobby.as_ref().is_some_and(CoopLobby::locked) {
            return Some(
                "Not listed: a locked lobby is hidden; players join by its address.".into(),
            );
        }
        if self.listing.is_none() {
            return Some("Off the list while the mission is flown.".into());
        }
        let state = self
            .listing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .state
            .clone();
        Some(match state {
            Listing::Off => "Not listed yet.".to_owned(),
            Listing::Registering { master } => format!("Listing on {master}\u{2026}"),
            Listing::Listed { master, .. } => format!("Listed on {master}."),
            Listing::Failed { master, error } => format!("Not listed on {master}: {error}"),
        })
    }

    pub(crate) fn lobby(&mut self) -> Option<&mut CoopLobby> {
        self.lobby.as_mut()
    }

    /// The page as the lobby and the career stand now.
    pub(crate) fn page(&self, shell: &Shell) -> Option<CommanderPage> {
        self.lobby.as_ref().map(|l| l.page(shell))
    }

    /// **One look at the lobby** from the shell's loop, held to every
    /// [`PUMP_EVERY`]; whether the page changed and wants drawing.
    pub(crate) fn pump(&mut self, shell: &mut Shell, now: Instant) -> bool {
        let Some(lobby) = self.lobby.as_mut() else {
            return false;
        };
        if self
            .last_pump
            .is_some_and(|t| now.duration_since(t) < PUMP_EVERY)
        {
            return false;
        }
        self.last_pump = Some(now);
        lobby.pump(shell);
        let page = lobby.page(shell);
        self.keep_listing(shell);
        if self.shown.as_ref() == Some(&page) {
            return false;
        }
        self.shown = Some(page);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commander_proves_the_locked_lobby_password_again_at_launch() {
        let mut flight = Flight {
            at: "127.0.0.1:47101".parse().unwrap(),
            fingerprint: [1; 32],
            name: "Commander".into(),
            password: String::new(),
        };
        assert!(!flight.arguments(&[]).iter().any(|a| a == "--net-password"));
        flight.password = "fixture".into();
        assert!(
            flight
                .arguments(&[])
                .ends_with(&["--net-password".into(), "fixture".into()])
        );
    }

    #[test]
    fn the_lobby_binds_the_loopback_unless_told_and_the_match_the_next_port() {
        let at = bind_address(None).unwrap();
        assert!(at.ip().is_loopback(), "no wildcard on this PC");
        assert_eq!(at.port(), 47100);
        assert_eq!(match_address(at).port(), 47101);
        let free = bind_address(Some("127.0.0.1:0".into())).unwrap();
        assert_eq!(match_address(free).port(), 0, "a free port stays free");
        assert!(bind_address(Some("not an address".into())).is_err());
    }
}
