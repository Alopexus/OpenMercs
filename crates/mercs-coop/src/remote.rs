//! **A player's side of the co-op lobby** (ADR 0222 §4, §11): the one
//! connection a joining player holds between missions, pumped without
//! blocking (each frame of the client's lobby page, or each turn of the
//! headless player), keeping what the lobby last said: whether they are
//! admitted, the lobby's state, the refit's answer, the debrief and the
//! chat. A launch is handed out once ([`CoopRemote::take_launch`]) for the
//! caller to fly on the match's own connection; this one stays up through
//! the mission and the player comes back to it.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use mercs_net::coop::{
    CoopHello, CoopNotice, CoopRefusal, CoopRequest, CoopState, DebriefLine, WireEdit,
};
use mercs_net::identity::{Identity, password_proof};
use mercs_net::msg::{Hash, PROTOCOL_VERSION};
use mercs_net::transport::{Client, NetEvent, TransportOptions};

/// Where and as whom a player joins.
#[derive(Debug, Clone)]
pub struct RemoteConfig {
    pub lobby: SocketAddr,
    /// The lobby's certificate, pinned when known.
    pub fingerprint: Option<[u8; 32]>,
    pub name: String,
    /// The identity's file; the same file is the same player rejoining.
    pub identity: PathBuf,
    pub prj_hash: Hash,
    pub build: String,
    pub password: Option<String>,
}

/// Where the player stands with the lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Connected, the hello sent, no answer yet.
    Hello,
    /// A new player waiting for the commander's word.
    Waiting,
    /// Admitted as this crew record.
    Admitted { crew: i32 },
    /// Turned away; the connection is closed.
    Refused(CoopRefusal),
    /// The connection was lost or closed, with its reason.
    Lost(String),
}

/// A mission the lobby launched the player into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The match's address: the lobby's host, the match's port.
    pub at: SocketAddr,
    pub fingerprint: Hash,
    pub scene: String,
}

/// Something the lobby said, as the pump hands it on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Standing(Standing),
    State,
    Refit(Result<i32, String>),
    Launch(Launch),
    Debrief,
    CalledOff,
    Chat { from: String, text: String },
    Unreadable,
}

/// The longest chat kept for the page.
pub const CHAT_KEPT: usize = 64;

/// **A player's lobby connection.**
pub struct CoopRemote {
    client: Client,
    pending_hello: Option<(mercs_net::content::Offer, Vec<u8>)>,
    lobby: SocketAddr,
    standing: Standing,
    state: Option<CoopState>,
    refit: Option<Result<i32, String>>,
    refit_waiting: bool,
    launch: Option<Launch>,
    debrief: Option<(bool, Vec<DebriefLine>)>,
    called_off: bool,
    chat: Vec<(String, String)>,
    ready: bool,
    /// The commander changed the player's Mech: said on their page.
    changed: Option<String>,
}

impl CoopRemote {
    /// Connect (blocking until the transport's handshake completes) and
    /// send the hello with the identity's proof.
    pub fn connect(config: &RemoteConfig) -> io::Result<Self> {
        let client = Client::connect(
            config.lobby,
            config.fingerprint,
            TransportOptions::default(),
        )?;
        Self::over(client, config)
    }

    /// [`Self::connect`] over a connection already made (a listed lobby's
    /// way in: directly, then through its host's router), the hello sent.
    pub fn over(client: Client, config: &RemoteConfig) -> io::Result<Self> {
        let identity = Identity::load_or_create(&config.identity)?;
        let km = client.keying_material();
        let content = mercs_server::content_offer().map_err(io::Error::other)?;
        client.send_reliable(mercs_net::content::QUERY.to_vec());
        let hello = CoopRequest::Hello(Box::new(CoopHello {
            protocol: PROTOCOL_VERSION,
            build: config.build.clone(),
            addons: content.digest,
            prj_hash: config.prj_hash,
            display_name: config.name.clone(),
            public_key: identity.public_key(),
            proof: identity.prove(&km),
            password: config
                .password
                .as_deref()
                .map_or([0; 32], |p| password_proof(&km, p)),
        }))
        .encode();
        Ok(Self {
            pending_hello: Some((content, hello)),
            client,
            lobby: config.lobby,
            standing: Standing::Hello,
            state: None,
            refit: None,
            refit_waiting: false,
            launch: None,
            debrief: None,
            called_off: false,
            chat: Vec::new(),
            ready: false,
            changed: None,
        })
    }

    /// **Take in everything the lobby has said**, without blocking.
    pub fn pump(&mut self) -> Vec<Heard> {
        let mut heard = Vec::new();
        while let Some(event) = self.client.poll() {
            if let Some(h) = self.take(event) {
                heard.push(h);
            }
        }
        heard
    }

    /// Wait up to `timeout` for the next thing the lobby says (the headless
    /// player's turn).
    pub fn wait(&mut self, timeout: Duration) -> Option<Heard> {
        let event = self.client.wait(timeout)?;
        self.take(event)
    }

    fn take(&mut self, event: NetEvent) -> Option<Heard> {
        let bytes = match event {
            NetEvent::Reliable { bytes, .. } => bytes,
            NetEvent::Disconnected { reason, .. } => {
                if !matches!(self.standing, Standing::Refused(_)) {
                    self.standing = Standing::Lost(reason);
                }
                return Some(Heard::Standing(self.standing.clone()));
            }
            _ => return None,
        };
        if let Some((offer, hello)) = self.pending_hello.take() {
            if let Err(reason) = offer.check(&bytes) {
                self.standing = Standing::Lost(reason);
                return Some(Heard::Standing(self.standing.clone()));
            }
            self.client.send_reliable(hello);
            return None;
        }
        let Ok(notice) = CoopNotice::decode(&bytes) else {
            return Some(Heard::Unreadable);
        };
        Some(match notice {
            CoopNotice::Welcome { crew, .. } => {
                self.standing = Standing::Admitted { crew };
                Heard::Standing(self.standing.clone())
            }
            CoopNotice::Waiting => {
                self.standing = Standing::Waiting;
                Heard::Standing(self.standing.clone())
            }
            CoopNotice::Refused(reason) => {
                self.standing = Standing::Refused(reason);
                Heard::Standing(self.standing.clone())
            }
            CoopNotice::State(state) => {
                // **The Ready mark is the lobby's** (the owner's flight: a Mech
                // reassigned under a ready player left them shown ready): their
                // own row says it, and a changed Mech is said.
                if let Standing::Admitted { crew } = self.standing {
                    let row = |s: &CoopState| s.roster.iter().find(|r| r.crew == crew).cloned();
                    if let Some(now) = row(&state) {
                        self.ready = now.ready;
                        let before = self.state.as_ref().and_then(row).and_then(|r| r.mech);
                        if before.is_some() && before != now.mech {
                            let name = now.mech.as_ref().map_or("no Mech", |(_, d)| d.as_str());
                            self.changed = Some(format!(
                                "The commander has given you the {name}. Check it, then mark READY."
                            ));
                        }
                    }
                }
                // A new contract's briefing replaces the last debrief's pane.
                if state.contract.is_some()
                    && self.state.as_ref().and_then(|s| s.contract.as_ref())
                        != state.contract.as_ref()
                {
                    self.debrief = None;
                    self.called_off = false;
                }
                self.state = Some(*state);
                Heard::State
            }
            CoopNotice::Refit(answer) => {
                self.refit_waiting = false;
                self.refit = Some(answer.clone());
                Heard::Refit(answer)
            }
            CoopNotice::Launching {
                port,
                fingerprint,
                scene,
            } => {
                let launch = Launch {
                    at: SocketAddr::new(self.lobby.ip(), port),
                    fingerprint,
                    scene,
                };
                self.launch = Some(launch.clone());
                self.called_off = false;
                // The lobby clears every Ready mark at a launch.
                self.ready = false;
                Heard::Launch(launch)
            }
            CoopNotice::Debrief { success, lines } => {
                self.debrief = Some((success, lines));
                self.called_off = false;
                Heard::Debrief
            }
            CoopNotice::CalledOff => {
                self.debrief = None;
                self.called_off = true;
                Heard::CalledOff
            }
            CoopNotice::Chat { from, text } => {
                self.chat.push((from.clone(), text.clone()));
                if self.chat.len() > CHAT_KEPT {
                    self.chat.remove(0);
                }
                Heard::Chat { from, text }
            }
        })
    }

    /// The lobby's last state, once one has come.
    #[must_use]
    pub fn state(&self) -> Option<&CoopState> {
        self.state.as_ref()
    }

    #[must_use]
    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    /// The last refit's answer: the cost, or the rule that refused it.
    #[must_use]
    pub fn refit(&self) -> Option<&Result<i32, String>> {
        self.refit.as_ref()
    }

    /// A refit sent and not yet answered.
    #[must_use]
    pub fn refit_waiting(&self) -> bool {
        self.refit_waiting
    }

    /// The last mission's shared debrief, until a new contract is chosen.
    #[must_use]
    pub fn debrief(&self) -> Option<&(bool, Vec<DebriefLine>)> {
        self.debrief.as_ref()
    }

    /// The commander called the last mission off, and it can be flown again:
    /// until it launches, or another contract is chosen.
    #[must_use]
    pub fn called_off(&self) -> bool {
        self.called_off
    }

    #[must_use]
    pub fn chat(&self) -> &[(String, String)] {
        &self.chat
    }

    #[must_use]
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// What the commander last changed of the player's Mech, said on their
    /// page until they mark ready.
    #[must_use]
    pub fn changed(&self) -> Option<&str> {
        self.changed.as_deref()
    }

    /// The launch the lobby sent, handed out once.
    pub fn take_launch(&mut self) -> Option<Launch> {
        self.launch.take()
    }

    pub fn set_ready(&mut self, ready: bool) {
        self.ready = ready;
        if ready {
            self.changed = None;
        }
        self.send(&CoopRequest::Ready(ready));
    }

    pub fn ask_for(&mut self, mech: i32) {
        self.send(&CoopRequest::AskMech { mech });
    }

    pub fn send_refit(&mut self, edits: Vec<WireEdit>) {
        self.refit_waiting = true;
        self.refit = None;
        self.send(&CoopRequest::Refit { edits });
    }

    pub fn say(&mut self, text: String) {
        self.send(&CoopRequest::Chat(text));
    }

    fn send(&self, request: &CoopRequest) {
        self.client.send_reliable(request.encode());
    }

    /// Leave the lobby.
    pub fn leave(&self, reason: &str) {
        self.client.disconnect(reason);
    }
}
