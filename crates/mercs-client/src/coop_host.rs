//! **The commander's co-op host in the client** (ADR 0222 §2, §11): the
//! lobby ([`mercs_coop::lobby::CoopLobby`]) held for the CO-OP tab, started
//! by its HOST CO-OP and stopped by STOP, pumped from the shell's loop on
//! every pass (`ShellApp::about_to_wait`) whatever screen is up, so a player
//! who connects while the commander is in the Mechlab is heard.
//!
//! **Where it listens** (ADR 0291, part 2): on port 47100 of every address
//! by default, or of the one address the host picks on the page from this
//! machine's ([`Listen`]); the pick is remembered in the multiplayer
//! settings (`coop_bind=`). `MERCS_COOP_BIND` (`<address:port>`) overrides
//! both. Each mission's match listens on the next port (`0` stays `0`: the
//! self-tests' free ports). The page says where a friend joins, never
//! `0.0.0.0`.
//!
//! **It answers the LAN search** (ADR 0299) while it is up, so the
//! MULTIPLAYER page's LAN list shows it as a co-op lobby: on the discovery
//! port of every address as a versus server's responder does, or on the
//! loopback alone when it listens there ([`responder_options`]); a lobby on
//! one address answers only a computer that would reach it there. It keeps
//! answering while a mission is in flight, saying so (no one is taken
//! then), and stops when the lobby closes.
//!
//! The page itself is drawn by `coop_page.rs` among the campaign's
//! screens, from [`CommanderPage`] alone.

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mercs_campaign::coop::PlayerKey;
use mercs_coop::lobby::{CoopDebrief, CoopLobby, LobbyConfig};
use mercs_coop::page::CommanderPage;
use mercs_net::discovery::{DISCOVERY_PORT, LanResponder, ResponderOptions};
use mercs_net::msg::HandshakeTerms;
use mercs_net::transport::TransportOptions;
use mercs_server::listing::{self, Facts, Hooks, ListingConfig, ListingNow, ListingThread};
use mercs_server::nat::NatConfig;
use mercs_server::status::Listing;
use mercs_shell::{Effect, Shell};

/// The lobby's port unless `MERCS_COOP_BIND` says otherwise; each
/// mission's match listens on the next.
pub(crate) const PORT: u16 = mercs_net::discovery::GAME_PORT;

/// **Where the lobby listens** (ADR 0291, part 2), as the host picks it on
/// the CO-OP page: every address (the default), or one of this machine's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Listen {
    /// `0.0.0.0`: every IPv4 address of this machine.
    #[default]
    Every,
    /// One address: an adapter's, or the loopback (this computer alone).
    One(IpAddr),
}

/// The settings line that remembers the pick, in the multiplayer settings
/// (`multiplayer.txt`, beside the callsign): `coop_bind=every` or
/// `coop_bind=<address>`. A file without it is every address.
pub(crate) const SETTING: &str = "coop_bind";

impl Listen {
    /// The address bound.
    pub(crate) fn ip(self) -> IpAddr {
        match self {
            Self::Every => mercs_server::addresses::DEFAULT_BIND,
            Self::One(ip) => ip,
        }
    }

    /// As the settings line keeps it.
    pub(crate) fn word(self) -> String {
        match self {
            Self::Every => "every".to_owned(),
            Self::One(ip) => ip.to_string(),
        }
    }

    /// From the settings line's word: an address, or every address for
    /// `every`, an unspecified address or anything unreadable.
    pub(crate) fn parse(word: &str) -> Self {
        word.trim()
            .parse::<IpAddr>()
            .ok()
            .filter(|ip| !ip.is_unspecified())
            .map_or(Self::Every, Self::One)
    }

    /// As the picker names it.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Every => "EVERY ADDRESS".to_owned(),
            Self::One(ip) if ip.is_loopback() => "THIS COMPUTER ONLY".to_owned(),
            Self::One(ip) => ip.to_string(),
        }
    }
}

/// **The picker's choices**: every address first (the default), then the
/// addresses of this machine `found`, the one `chosen` if it is not among
/// them (an adapter that has gone, still the host's pick), and this
/// computer alone (the loopback) last.
pub(crate) fn choices(found: &[IpAddr], chosen: Listen) -> Vec<Listen> {
    let loopback = Listen::One(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let mut out = vec![Listen::Every];
    for ip in found {
        let one = Listen::One(*ip);
        if !ip.is_unspecified() && !ip.is_loopback() && !out.contains(&one) {
            out.push(one);
        }
    }
    if !out.contains(&chosen) && chosen != loopback {
        out.push(chosen);
    }
    out.push(loopback);
    out
}

/// The choice after `chosen` among `choices`, round to the first: one
/// press of the picker.
pub(crate) fn next_choice(choices: &[Listen], chosen: Listen) -> Listen {
    let at = choices.iter().position(|c| *c == chosen);
    let next = at.map_or(0, |i| (i + 1) % choices.len().max(1));
    choices.get(next).copied().unwrap_or_default()
}

/// **Where a friend joins a lobby listening as `listen`**, before it is
/// up, with this machine's addresses `found`: a line for the page, never
/// `0.0.0.0` (ADR 0291's `join_line`).
pub(crate) fn join_said(listen: Listen, found: &[IpAddr]) -> String {
    let bound = SocketAddr::new(listen.ip(), PORT);
    let at: Vec<SocketAddr> = match listen {
        Listen::Every => found
            .iter()
            .filter(|ip| ip.is_ipv4() && !ip.is_loopback() && !ip.is_unspecified())
            .map(|ip| SocketAddr::new(*ip, PORT))
            .collect(),
        Listen::One(ip) => vec![SocketAddr::new(ip, PORT)],
    };
    if at.is_empty() {
        return "No address of this machine was found to give a friend; the lobby still listens on every address.".to_owned();
    }
    capital(&mercs_server::addresses::join_line(bound, &at))
}

/// A line's first letter in capitals, for a sentence on the page.
fn capital(line: &str) -> String {
    let mut chars = line.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The pick remembered in the settings' `text`; every address when the
/// line is missing (a file from before the pick) or unreadable.
pub(crate) fn remembered_in(text: &str) -> Listen {
    text.lines()
        .rev()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == SETTING)
        .map_or(Listen::Every, |(_, word)| Listen::parse(word))
}

/// The settings' `text` with the pick `listen` in place of the one there,
/// every other line kept as it was.
pub(crate) fn remember_in(text: &str, listen: Listen) -> String {
    let mut out: String = text
        .lines()
        .filter(|line| {
            line.split_once('=')
                .is_none_or(|(key, _)| key.trim() != SETTING)
        })
        .map(|line| format!("{line}\n"))
        .collect();
    out.push_str(&format!("{SETTING}={}\n", listen.word()));
    out
}

/// The pick from the settings file (every address in a test, which reads
/// no file).
fn remembered() -> Listen {
    crate::net_shell::settings_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .map_or(Listen::Every, |text| remembered_in(&text))
}

/// The pick into the settings file, its other lines kept.
fn remember(listen: Listen) {
    let Some(file) = crate::net_shell::settings_file() else {
        return;
    };
    remember_at(&file, listen);
}

/// [`remember`] at `file`.
pub(crate) fn remember_at(file: &Path, listen: Listen) {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(file, remember_in(&text, listen)) {
        println!("coop: {}: {e}", file.display());
    }
}

/// **The picker as a page draws it** ([`Host::picker`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Picker {
    /// The pick's name (`EVERY ADDRESS`, an address, `THIS COMPUTER
    /// ONLY`), or `MERCS_COOP_BIND`'s address.
    pub label: String,
    /// Where a friend will join, in a line.
    pub join: String,
    /// `MERCS_COOP_BIND` decides: the picker is not offered.
    pub lever: bool,
}

/// `MERCS_COOP_BIND`, when set: it overrides the pick.
pub(crate) fn lever() -> Option<String> {
    std::env::var("MERCS_COOP_BIND").ok()
}

/// **Where a lobby bound at `bind` answers the LAN search** (ADR 0299):
/// the discovery port of every address, IPv4 and IPv6, as a versus
/// server's responder (a broadcast reaches no socket bound to one adapter's
/// address on every system; the reply names the lobby's own address, and a
/// lobby on one address answers only a computer that reaches it there);
/// the loopback alone for a lobby on the loopback (this computer alone
/// finds it). A lobby on a free port (the self-tests' and the tests') takes
/// a free discovery port too.
pub(crate) fn responder_options(bind: SocketAddr) -> ResponderOptions {
    let loopback = bind.ip().is_loopback();
    ResponderOptions {
        port: if bind.port() == 0 { 0 } else { DISCOVERY_PORT },
        ipv4: if loopback {
            Ipv4Addr::LOCALHOST
        } else {
            Ipv4Addr::UNSPECIFIED
        },
        ipv6: true,
        ipv6_addr: if loopback {
            std::net::Ipv6Addr::LOCALHOST
        } else {
            std::net::Ipv6Addr::UNSPECIFIED
        },
        answer_anyone: false,
    }
}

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
    /// **Where HOST CO-OP listens**, as picked on the page; read from the
    /// settings when the page first asks ([`Self::picked`]).
    listen: Option<Listen>,
    /// This machine's addresses for the picker, found once a run, when the
    /// page first asks (`mercs_server::addresses::join_addresses`).
    found: Option<Vec<IpAddr>>,
    /// Where a friend joins the lobby that is up, found once at its start
    /// (`mercs_server::addresses::join_at`).
    join_at: Vec<SocketAddr>,
    /// **The lobby's answer to the LAN search** (ADR 0299), up while the
    /// lobby is; what it says kept fresh by the pump and the launch.
    responder: Option<LanResponder>,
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

/// The lobby's address from the lever, or else the host's pick on
/// [`PORT`].
pub(crate) fn bind_address(var: Option<String>, listen: Listen) -> Result<SocketAddr, String> {
    let Some(text) = var else {
        return Ok(SocketAddr::new(listen.ip(), PORT));
    };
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
        let bind = bind_address(lever(), self.picked())?;
        self.start_at(shell, archive, bind, commander_key())
    }

    /// **The host's pick**, read from the settings the first time.
    pub(crate) fn picked(&mut self) -> Listen {
        *self.listen.get_or_insert_with(remembered)
    }

    /// **This machine's addresses for the picker**, found the first time
    /// (one connected UDP socket a probe, nothing sent; none in a test).
    pub(crate) fn found(&mut self) -> &[IpAddr] {
        self.found.get_or_insert_with(|| {
            if cfg!(test) {
                Vec::new()
            } else {
                mercs_server::addresses::join_addresses(mercs_server::addresses::DEFAULT_BIND)
            }
        })
    }

    /// The addresses the picker offers, as a self-test's stand-in machine
    /// has them (nothing is looked for).
    pub(crate) fn set_found(&mut self, found: Vec<IpAddr>) {
        self.found = Some(found);
    }

    /// The pick, as a self-test shows it (not remembered).
    pub(crate) fn set_picked(&mut self, listen: Listen) {
        self.listen = Some(listen);
    }

    /// **The picker's press**: the next choice, remembered.
    pub(crate) fn pick_next(&mut self) {
        let chosen = self.picked();
        let choices = choices(self.found(), chosen);
        let next = next_choice(&choices, chosen);
        self.listen = Some(next);
        remember(next);
    }

    /// **The picker as the page shows it**: its label (`MERCS_COOP_BIND`'s
    /// address when that is set, which the picker does not change) and the
    /// line saying where a friend will join.
    pub(crate) fn picker(&mut self) -> Picker {
        if let Some(text) = lever() {
            return Picker {
                label: text.trim().to_owned(),
                join: "Set by MERCS_COOP_BIND; each mission's match on the next port.".to_owned(),
                lever: true,
            };
        }
        let chosen = self.picked();
        let join = join_said(chosen, self.found());
        Picker {
            label: chosen.label(),
            join,
            lever: false,
        }
    }

    /// **Where a friend joins the lobby that is up**: the addresses found
    /// at its start (never `0.0.0.0`), or its own address when it is bound
    /// to one; empty when it is not up.
    pub(crate) fn join_at(&self) -> Vec<SocketAddr> {
        let Some(lobby) = &self.lobby else {
            return Vec::new();
        };
        if self.join_at.is_empty() && !lobby.local_addr().ip().is_unspecified() {
            return vec![lobby.local_addr()];
        }
        self.join_at.clone()
    }

    /// The lobby that is up's [`Self::join_at`] in a line for the page.
    pub(crate) fn join_line(&self) -> Option<String> {
        let lobby = self.lobby.as_ref()?;
        Some(capital(&mercs_server::addresses::join_line(
            lobby.local_addr(),
            &self.join_at(),
        )))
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
            enemies_fall: None,
        };
        let lobby = CoopLobby::start(config).map_err(|e| format!("The lobby did not open: {e}"))?;
        let at = lobby.local_addr();
        // Where a friend joins: found once, here (a loopback or one
        // address opens nothing to find it).
        self.join_at = mercs_server::addresses::join_at(at);
        println!(
            "coop: hosting on {at}, {}",
            mercs_server::addresses::join_line(at, &self.join_at)
        );
        // The LAN list's answer (ADR 0299): a lobby that cannot answer is
        // still hosted, joined by its address.
        self.responder = match LanResponder::start(responder_options(bind), lobby.lan_info(shell)) {
            Ok(responder) => {
                println!("coop: answering the LAN search on UDP {}", responder.port());
                Some(responder)
            }
            Err(e) => {
                println!("coop: the LAN search goes unanswered: {e}");
                None
            }
        };
        self.lobby = Some(lobby);
        self.error = None;
        self.shown = None;
        Ok(at)
    }

    /// **STOP**: the lobby closed, every player let go.
    pub(crate) fn stop(&mut self) {
        // Off the list first: its removal is signed while the lobby is up.
        self.listing = None;
        // And off the LAN's: no answer for a lobby that is gone.
        self.responder = None;
        if self.lobby.take().is_some() {
            println!("coop: the lobby closed");
        }
        self.join_at.clear();
        self.shown = None;
        self.assigning = None;
    }

    /// **LAUNCH while hosting** (ADR 0222 §7, §11): the co-op launch made
    /// through the lobby in place of single player's, the match host started
    /// with each player's seat, every flying player told where; the
    /// commander's own flight kept for the run loop. Not hosting: single
    /// player's launch, untouched.
    pub(crate) fn launch(
        &mut self,
        shell: &mut Shell,
        archive: &impl mercs_campaign::progression::ResourceSource,
    ) -> Effect {
        let Some(lobby) = self.lobby.as_mut() else {
            return shell.launch_from(archive);
        };
        let name = shell
            .career
            .as_ref()
            .and_then(|c| c.crew.iter().find(|p| p.is_player))
            .map_or_else(|| "Commander".to_owned(), |p| p.name.clone());
        let effect = match lobby.launch(shell) {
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
        };
        // The pump stops while flying: the LAN's answer says the mission
        // is in flight now (ADR 0299).
        self.answer_lan(shell);
        effect
    }

    /// **The LAN's answer as the lobby stands** (ADR 0299).
    fn answer_lan(&self, shell: &Shell) {
        if let (Some(responder), Some(lobby)) = (&self.responder, &self.lobby) {
            responder.set_info(lobby.lan_info(shell));
        }
    }

    /// The UDP port the lobby answers the LAN search on, while it does (a
    /// test's: the log says it in play).
    #[cfg(test)]
    pub(crate) fn lan_port(&self) -> Option<u16> {
        self.responder.as_ref().map(LanResponder::port)
    }

    /// The commander's flight, taken once by the run loop.
    pub(crate) fn take_flight(&mut self) -> Option<Flight> {
        self.flight.take()
    }

    /// **After the commander's flight**: the match ended if he left it
    /// early (his leaving ends it for everyone), then settled through the
    /// lobby, the shared debrief told to every player and kept for his own
    /// debrief's panel. `None` where he called off a mission that can be
    /// flown again (ADR 0327): the shell is aboard the DropShip, and the
    /// lobby open.
    pub(crate) fn finish(&mut self, shell: &mut Shell) -> Result<Option<CoopDebrief>, String> {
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
        match &debrief {
            Some(debrief) => println!(
                "coop: settled, success {}, {:?}",
                debrief.success, debrief.lines
            ),
            None => println!("coop: called off, nothing recorded"),
        }
        self.debrief.clone_from(&debrief);
        self.shown = None;
        self.answer_lan(shell);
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
        self.answer_lan(shell);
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

    /// **Where the lobby answers the LAN search** (ADR 0299): every address
    /// on the discovery port by default and for one address picked (a
    /// broadcast reaches only a socket on every address), the loopback
    /// alone for this computer, a free port for a lobby on a free port.
    /// Nothing here binds.
    #[test]
    fn the_lobby_answers_the_lan_search_where_it_listens() {
        let every = responder_options(bind_address(None, Listen::Every).unwrap());
        assert_eq!(every.port, mercs_net::discovery::DISCOVERY_PORT);
        assert!(every.ipv4.is_unspecified() && every.ipv6_addr.is_unspecified());
        assert!(!every.answer_anyone, "the LAN's own networks only");
        let one = responder_options(SocketAddr::new("192.168.7.32".parse().unwrap(), PORT));
        assert!(one.ipv4.is_unspecified(), "{one:?}");
        let here = responder_options(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), PORT));
        assert!(here.ipv4.is_loopback() && here.ipv6_addr.is_loopback());
        assert_eq!(here.port, mercs_net::discovery::DISCOVERY_PORT);
        assert_eq!(responder_options("127.0.0.1:0".parse().unwrap()).port, 0);
    }

    /// **A hosted lobby is found by the LAN's search** (ADR 0299), on the
    /// loopback in one process: the company, the commander, the pilots in
    /// of four, the lock, joined at its own address with its certificate;
    /// and gone from the list once STOP closes it.
    #[test]
    fn a_hosted_lobby_is_found_on_the_lan_and_leaves_the_list_at_stop() {
        use mercs_campaign::career::{Career, Mode};
        use mercs_net::discovery::{BrowserOptions, LanBrowser};
        let dir = std::env::temp_dir().join(format!("coop-lan-{}", std::process::id()));
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(dir.join("saves")));
        shell.career = Some(Career::new(
            Mode::MercenaryCommander,
            "s",
            "Hanson's Roughriders",
            "Gideon",
            100,
        ));
        let mut host = Host {
            password: "let me in".into(),
            ..Host::default()
        };
        let at = host
            .start_at(&shell, &[], "127.0.0.1:0".parse().unwrap(), [1; 32])
            .unwrap();
        let port = host.lan_port().expect("the lobby answers the LAN search");
        assert_ne!(port, mercs_net::discovery::DISCOVERY_PORT, "a free port");
        let mut browser = LanBrowser::new(BrowserOptions {
            targets: vec![SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port)],
            refresh: Duration::from_millis(100),
            expire: Duration::from_millis(500),
        })
        .unwrap();
        let look = |browser: &mut LanBrowser, host: &mut Host, shell: &mut Shell, ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                host.pump(shell, Instant::now());
                browser.tick(Instant::now());
                std::thread::sleep(Duration::from_millis(5));
            }
            browser.servers()
        };
        let found = look(&mut browser, &mut host, &mut shell, 400);
        assert_eq!(found.len(), 1, "{:?}", browser.stats());
        let row = &found[0];
        assert!(row.is_lobby());
        assert_eq!(row.info.name, "Hanson's Roughriders");
        let said = row.info.lobby.clone().unwrap();
        assert_eq!(said.commander, "Gideon");
        assert!(said.locked && !said.in_flight, "{said:?}");
        assert_eq!((row.info.players, row.info.slots), (1, 4));
        assert_eq!(row.info.map, "", "no contract chosen yet");
        assert_eq!(row.lobby_address(), at, "joined where it listens");
        assert_eq!(
            row.info.fingerprint,
            host.lobby().map(|l| l.fingerprint()).unwrap()
        );
        assert_eq!(row.info.protocol, mercs_net::msg::PROTOCOL_VERSION);
        // STOP: the lobby closes and no longer answers.
        host.stop();
        assert!(host.lan_port().is_none());
        let left = look(&mut browser, &mut host, &mut shell, 800);
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_lobby_binds_every_interface_unless_told_and_the_match_the_next_port() {
        // Nothing here binds: the addresses are only worked out.
        let at = bind_address(None, Listen::default()).unwrap();
        assert!(
            at.ip().is_unspecified(),
            "every address by default, so a friend on the LAN can join: {at}"
        );
        assert_eq!(at.port(), 47100);
        assert_eq!(match_address(at).port(), 47101);
        assert_eq!(
            match_address(at).ip(),
            at.ip(),
            "the match beside the lobby"
        );
        // One address picked: that address, the same port.
        let lan: IpAddr = "192.168.7.32".parse().unwrap();
        assert_eq!(
            bind_address(None, Listen::One(lan)).unwrap(),
            SocketAddr::new(lan, 47100)
        );
        // The lever overrides the pick.
        let free = bind_address(Some("127.0.0.1:0".into()), Listen::One(lan)).unwrap();
        assert_eq!(free, "127.0.0.1:0".parse::<SocketAddr>().unwrap());
        assert_eq!(match_address(free).port(), 0, "a free port stays free");
        assert!(bind_address(Some("not an address".into()), Listen::Every).is_err());
    }

    /// **The picker**: every address first, this machine's addresses in
    /// the order found, this computer alone last; a press steps round; an
    /// address picked that is no longer found is still offered.
    #[test]
    fn the_picker_offers_every_address_first_then_each_found_then_this_computer() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let found = [
            ip("192.168.7.32"),
            ip("10.1.2.3"),
            ip("127.0.0.1"),
            ip("0.0.0.0"),
        ];
        let loopback = Listen::One(ip("127.0.0.1"));
        let offered = choices(&found, Listen::Every);
        assert_eq!(
            offered,
            [
                Listen::Every,
                Listen::One(ip("192.168.7.32")),
                Listen::One(ip("10.1.2.3")),
                loopback,
            ]
        );
        let mut at = Listen::Every;
        let mut walked = Vec::new();
        for _ in 0..offered.len() {
            at = next_choice(&offered, at);
            walked.push(at);
        }
        assert_eq!(walked.last(), Some(&Listen::Every), "round to the first");
        assert_eq!(walked[..3], offered[1..]);
        // Gone since it was picked: offered before this computer.
        let gone = Listen::One(ip("192.168.50.9"));
        let offered = choices(&[ip("192.168.7.32")], gone);
        assert_eq!(offered[2], gone);
        assert_eq!(offered.last(), Some(&loopback));
        // Nothing found: every address and this computer.
        assert_eq!(choices(&[], Listen::Every), [Listen::Every, loopback]);
        assert_eq!(choices(&[], loopback), [Listen::Every, loopback]);
        // Labels.
        assert_eq!(Listen::Every.label(), "EVERY ADDRESS");
        assert_eq!(loopback.label(), "THIS COMPUTER ONLY");
        assert_eq!(Listen::One(ip("10.1.2.3")).label(), "10.1.2.3");
    }

    /// **Where a friend joins, said before the lobby is up**: the addresses
    /// found on the lobby's port, never `0.0.0.0`.
    #[test]
    fn the_page_says_real_addresses_to_give_a_friend_never_the_wildcard() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let found = [ip("192.168.7.32"), ip("25.4.5.6")];
        let every = join_said(Listen::Every, &found);
        assert_eq!(every, "Join at 192.168.7.32:47100 or 25.4.5.6:47100");
        let one = join_said(Listen::One(ip("25.4.5.6")), &found);
        assert_eq!(one, "Join at 25.4.5.6:47100");
        let here = join_said(Listen::One(ip("127.0.0.1")), &found);
        assert!(here.contains("this machine alone"), "{here}");
        let none = join_said(Listen::Every, &[]);
        for line in [&every, &one, &here, &none] {
            assert!(!line.contains("0.0.0.0"), "{line}");
        }
    }

    /// **The pick is remembered** in the multiplayer settings beside the
    /// callsign: a file from before it loads as every address, the line is
    /// replaced and every other line kept, and the MULTIPLAYER page's own
    /// save keeps it.
    #[test]
    fn the_pick_is_remembered_beside_the_callsign_and_an_older_file_loads() {
        let older = "name=Kestrel\naddress=192.168.7.40:47100\nmech=cmd00std\n";
        assert_eq!(remembered_in(older), Listen::Every);
        assert_eq!(remembered_in("coop_bind=what\n"), Listen::Every);
        assert_eq!(remembered_in("coop_bind=0.0.0.0\n"), Listen::Every);
        let lan = Listen::One("192.168.7.32".parse().unwrap());
        let text = remember_in(older, lan);
        assert!(text.starts_with(older), "{text}");
        assert_eq!(remembered_in(&text), lan);
        let again = remember_in(&text, Listen::Every);
        assert_eq!(again.matches("coop_bind=").count(), 1, "{again}");
        assert_eq!(remembered_in(&again), Listen::Every);
        // The MULTIPLAYER page rewrites the file: the pick stays.
        let dir = std::env::temp_dir().join(format!("coop-bind-{}", std::process::id()));
        let file = dir.join("multiplayer.txt");
        let _ = std::fs::remove_dir_all(&dir);
        remember_at(&file, lan);
        let mut page = crate::net_shell::Page::default();
        page.name = "Kestrel".into();
        page.save_to(&file);
        let saved = std::fs::read_to_string(&file).unwrap();
        assert_eq!(remembered_in(&saved), lan, "{saved}");
        assert!(saved.contains("name=Kestrel"), "{saved}");
        page.name.clear();
        page.load_from(&file);
        assert_eq!(
            page.name, "Kestrel",
            "the page reads its file past the line"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
