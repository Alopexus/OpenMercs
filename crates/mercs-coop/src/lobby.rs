//! **The co-op lobby** (ADR 0222 §2 to §9): the commander's endpoint between
//! missions, driven on his own thread over his career's [`Shell`]
//! ([`CoopLobby::pump`], each frame or each turn of a test), and the match
//! host each mission runs on.
//!
//! A player connects and says who they are (the identity's proof, as a
//! match's hello); a known key rejoins its crew record, a new one waits for
//! the commander to admit it (or is admitted at once with
//! [`LobbyConfig::auto_admit`]). Between missions the lobby tells each
//! player their state ([`CoopState`]) and takes their requests: ask for a
//! Mech, a refit as Mechlab edits (judged by the shell), ready, chat. The
//! commander launches ([`CoopLobby::launch`]): the co-op launch from the
//! shell, the mission assembled with people in their lance places, the match
//! host started on its own port with each key's seat, every flying player
//! told where. When the match host stops ([`CoopLobby::mission_over`]), the
//! commander settles it ([`CoopLobby::settle`]): the return made from the
//! session, the shell's co-op settlement, the shared debrief told.

use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use mercs_assets::mission_runtime::AssemblyReport;
use mercs_campaign::career::{Career, Identity, Launch, Mech};
use mercs_campaign::coop::{self as rules, PlayerKey};
use mercs_net::coop::{
    BayRow, CoopHello, CoopNotice, CoopRefusal, CoopRequest, CoopState, DebriefLine, MechHome,
    RosterRow,
};
use mercs_net::identity::{ServerCert, password_proof, verify_proof};
use mercs_net::msg::{HandshakeTerms, PROTOCOL_VERSION};
use mercs_net::transport::{ConnId, NetEvent, Server, TransportOptions};
use mercs_server::host::{self, CoopMatch, HostConfig, HostHandle};
use mercs_session::coop::CoopSeating;
use mercs_session::net_game::MatchSettings;
use mercs_shell::Shell;
use mercs_shell::shell::{CoopFlown, Effect};

/// **The pilots a lobby wants** (ADR 0222: the commander and up to three
/// players), the slots it lists with.
pub const PILOTS_WANTED: u8 = 4;

/// How the lobby is hosted.
#[derive(Debug, Clone)]
pub struct LobbyConfig {
    /// Where the lobby listens: `127.0.0.1:0` in tests, UDP 47100 on a LAN.
    pub bind: SocketAddr,
    /// Where each mission's match listens: `127.0.0.1:0` in tests, 47101.
    pub match_bind: SocketAddr,
    /// The build and the archive a player must share.
    pub terms: HandshakeTerms,
    pub password: Option<String>,
    /// The commander's own identity key: his seat, pilot 0, in every match.
    pub commander: PlayerKey,
    /// Admit a new key at once, without the commander's word.
    pub auto_admit: bool,
    /// The archive, to assemble each mission with.
    pub archive: Arc<Vec<u8>>,
    pub transport: TransportOptions,
    /// Print a line for each thing done (UTF-8, standard output).
    pub log: bool,
    /// **A test's levers for each match** ([`HostConfig::strikes`],
    /// [`HostConfig::end_after`]): each pilot's Mech, by pilot index, struck
    /// on a section this long after the match starts; the match ended by
    /// the host this long after it starts. Empty and `None` in play.
    pub strikes: Vec<(usize, std::time::Duration, usize, Option<f32>)>,
    pub end_after: Option<std::time::Duration>,
    /// Another: every enemy Mech felled this long after the match starts
    /// ([`HostConfig::kills`]), which wins a mission that asks for that.
    pub enemies_fall: Option<std::time::Duration>,
}

/// A player connected to the lobby.
#[derive(Debug, Clone)]
struct Member {
    keying_material: [u8; 32],
    key: Option<PlayerKey>,
    name: String,
    admitted: bool,
    ready: bool,
}

/// A new player waiting for the commander's word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    pub key: PlayerKey,
    pub name: String,
}

/// A player's request for another Mech, waiting for the commander.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MechRequest {
    pub key: PlayerKey,
    pub mech: Identity,
}

/// A mission in flight.
pub struct Mission {
    host: HostHandle,
    launch: Launch,
    seating: CoopSeating,
    /// Each person's key beside their lance place.
    people: Vec<(usize, PlayerKey)>,
    closure: Vec<(String, Vec<u8>)>,
    report: AssemblyReport,
    /// Calling it off goes back to before it ([`Shell::abort_flies_again`]).
    flies_again: bool,
    /// The commander left it before it was over.
    left: bool,
}

impl Mission {
    /// Whether the commander's abort goes back to before the mission, for
    /// him and for every player (ADR 0327): what his mission menu says.
    #[must_use]
    pub fn flies_again(&self) -> bool {
        self.flies_again
    }

    /// A read handle for the commander's in-process match presentation.
    #[must_use]
    pub fn objectives(&self) -> Option<mercs_server::host::CoopObjectives> {
        self.host.coop_objectives()
    }

    /// Where the match listens (the commander's own client connects here).
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.host.local_addr()
    }

    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        self.host.fingerprint()
    }

    /// The launch the mission flies (single player's, its lance filled from
    /// the roster).
    #[must_use]
    pub fn launch(&self) -> &Launch {
        &self.launch
    }

    /// Who flies which pilot: pilot 1.. beside each person's lance place.
    #[must_use]
    pub fn seating(&self) -> &CoopSeating {
        &self.seating
    }
}

/// What a settled mission said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoopDebrief {
    pub success: bool,
    pub lines: Vec<DebriefLine>,
}

/// **The commander's lobby.**
pub struct CoopLobby {
    config: LobbyConfig,
    server: Server,
    members: BTreeMap<ConnId, Member>,
    admissions: Vec<(ConnId, Admission)>,
    requests: Vec<MechRequest>,
    mission: Option<Mission>,
    /// The chat as the lobby relayed it, the commander's lines included.
    chat: Vec<(String, String)>,
    /// Hellos that passed every gate, ever: what the master's list marks a
    /// lobby "reached" by.
    arrivals: u64,
    // The commander can switch contracts without a network event.
    last_contract: Option<(String, String, String)>,
    /// The bay's Mechs and who crews each, as last told: he buys, sells and
    /// reassigns on his own pages, and a player's loan turns on it.
    last_bay: Vec<(Option<Identity>, Option<Identity>)>,
    /// The hovercraft a player flies when there is no Mech for them (ADR
    /// 0332), from the archive; `None` when it holds none.
    loan: Option<Mech>,
}

fn say(config: &LobbyConfig, line: impl AsRef<str>) {
    if config.log {
        println!("coop lobby: {}", line.as_ref());
    }
}

impl CoopLobby {
    /// The lobby listening on [`LobbyConfig::bind`].
    pub fn start(config: LobbyConfig) -> io::Result<Self> {
        let cert = ServerCert::generate()?;
        let server = Server::bind(config.bind, &cert, config.transport)?;
        say(&config, format!("listening on {}", server.local_addr()));
        let loan = mercs_assets::mission_runtime::authored_config(&config.archive, rules::LOAN)
            .map(rules::loan);
        Ok(Self {
            config,
            server,
            members: BTreeMap::new(),
            admissions: Vec::new(),
            requests: Vec::new(),
            mission: None,
            chat: Vec::new(),
            arrivals: 0,
            last_contract: None,
            last_bay: Vec::new(),
            loan,
        })
    }

    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.server.local_addr()
    }

    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        self.server.fingerprint()
    }

    /// **The game port beside quinn** (ADR 0160): STUN and the hole punches
    /// of the lobby's listing go out of the lobby's own UDP port.
    #[must_use]
    pub fn side(&self) -> mercs_net::transport::SidePort {
        self.server.side()
    }

    /// Whether a join must give the lobby's password.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.config.password.is_some()
    }

    /// **What the master's list says of this lobby** (ADR 0222; the
    /// master's `coop` mode): the host's company, the contract's scenario
    /// (`lobby` before one is chosen), the pilots in of the four wanted
    /// (the commander and three), the rules preset, the lock. A lobby with
    /// a mission in flight is `playing`; the client takes it off the list
    /// while that lasts.
    #[must_use]
    pub fn listing_facts(&self, shell: &Shell) -> mercs_server::listing::Facts {
        use mercs_campaign::ruleset::Preset;
        use mercs_master::{ServerState, protocol::MODE_COOP};
        let company = shell.career.as_ref().map_or("", |c| c.unit_name.as_str());
        let scenario = shell.contract.as_ref().map_or("", |c| c.scenario.as_str());
        let map: String = scenario
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .take(mercs_master::protocol::MAP_MAX)
            .collect();
        let connected = u8::try_from(self.connected().len()).unwrap_or(u8::MAX);
        mercs_server::listing::Facts {
            name: mercs_server::listing::listed_name(&format!("{company} co-op")),
            port: self.local_addr().port(),
            mode: MODE_COOP,
            map: if map.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                map
            } else {
                "lobby".to_owned()
            },
            slots: PILOTS_WANTED,
            rules: match shell.ruleset.rules.preset() {
                Preset::Classic => "classic",
                Preset::Enhanced => "enhanced",
                Preset::Custom => "custom",
            }
            .to_owned(),
            players: connected.saturating_add(1).min(PILOTS_WANTED),
            state: if self.mission.is_some() {
                ServerState::Playing
            } else {
                ServerState::Lobby
            },
            locked: self.locked(),
            connections: self.arrivals,
        }
    }

    /// **What the lobby's LAN reply says** (ADR 0299): the company, the
    /// contract's scenario (empty before one is chosen), the pilots in of
    /// the four wanted, the rules preset, the commander's callsign, the
    /// lock, and whether a mission is in flight; the build, the port and
    /// the certificate a join is made with; where it plays, as it is bound
    /// ([`mercs_net::discovery::ServerInfo::bound_at`]).
    #[must_use]
    pub fn lan_info(&self, shell: &Shell) -> mercs_net::discovery::ServerInfo {
        use mercs_net::discovery::{LobbyInfo, ServerInfo};
        let facts = self.listing_facts(shell);
        let career = shell.career.as_ref();
        let commander = career
            .and_then(|c| c.crew.iter().find(|p| p.is_player))
            .map_or_else(String::new, |p| p.name.clone());
        ServerInfo {
            name: career.map_or_else(String::new, |c| c.unit_name.clone()),
            map: shell
                .contract
                .as_ref()
                .map_or_else(String::new, |c| c.scenario.clone()),
            mode: 0,
            players: facts.players,
            slots: facts.slots,
            rules: match shell.ruleset.rules.preset() {
                mercs_campaign::ruleset::Preset::Classic => "Classic",
                mercs_campaign::ruleset::Preset::Enhanced => "Enhanced",
                mercs_campaign::ruleset::Preset::Custom => "Custom",
            }
            .to_owned(),
            protocol: PROTOCOL_VERSION,
            build: self.config.terms.build.clone(),
            game_port: self.local_addr().port(),
            fingerprint: self.fingerprint(),
            lobby: Some(LobbyInfo {
                commander,
                locked: self.locked(),
                in_flight: self.mission.is_some(),
            }),
            ..ServerInfo::default()
        }
        .bound_at(self.local_addr().ip())
    }

    /// New players waiting for the commander's word.
    pub fn admissions(&self) -> impl Iterator<Item = &Admission> {
        self.admissions.iter().map(|(_, a)| a)
    }

    /// Players' requests for another Mech, waiting.
    #[must_use]
    pub fn requests(&self) -> &[MechRequest] {
        &self.requests
    }

    /// What a player without a Mech is lent (ADR 0332); `None` for an archive
    /// without one.
    #[must_use]
    pub fn loan(&self) -> Option<&Mech> {
        self.loan.as_ref()
    }

    /// The keys of the admitted players connected now.
    #[must_use]
    pub fn connected(&self) -> Vec<PlayerKey> {
        self.members
            .values()
            .filter(|m| m.admitted)
            .filter_map(|m| m.key)
            .collect()
    }

    /// Whether each connected player has marked ready.
    #[must_use]
    pub fn all_ready(&self) -> bool {
        self.members
            .values()
            .filter(|m| m.admitted)
            .all(|m| m.ready)
    }

    #[must_use]
    pub fn mission(&self) -> Option<&Mission> {
        self.mission.as_ref()
    }

    /// **The commander has left his mission** (ADR 0222 §8: his dropping
    /// ends the session for everyone): its match ended now, to be settled.
    pub fn end_mission(&mut self) {
        if let Some(mission) = &mut self.mission {
            say(&self.config, "the commander left: the match ends");
            mission.left = true;
            mission.host.end_match();
        }
    }

    /// **The mission's match host has stopped**: settle it.
    #[must_use]
    pub fn mission_over(&self) -> bool {
        self.mission.as_ref().is_some_and(|m| m.host.is_finished())
    }

    fn send(&self, conn: ConnId, notice: &CoopNotice) {
        self.server.send_reliable(conn, notice.encode());
    }

    fn refuse(&mut self, conn: ConnId, reason: CoopRefusal) {
        say(
            &self.config,
            format!("refused a player: {}", reason.message()),
        );
        self.send(conn, &CoopNotice::Refused(reason));
        self.server.disconnect(conn, reason.message());
        self.members.remove(&conn);
    }

    /// **One turn**: every event waiting handled against the career.
    pub fn pump(&mut self, shell: &mut Shell) {
        let contract = shell.contract.as_ref().map(|c| {
            (
                c.scenario.clone(),
                c.presentation_names[0].clone(),
                c.generated
                    .as_ref()
                    .map_or_else(|| c.body_text.clone(), |g| g.briefing.clone()),
            )
        });
        let mut changed = self.last_contract != contract;
        self.last_contract = contract;
        let bay: Vec<_> = shell.career.as_ref().map_or_else(Vec::new, |c| {
            c.hangar
                .iter()
                .map(|m| (m.identity, m.assigned_crew))
                .collect()
        });
        changed |= self.last_bay != bay;
        self.last_bay = bay;
        while let Some(event) = self.server.poll() {
            changed |= self.on_event(shell, event);
        }
        if changed {
            self.publish(shell);
        }
    }

    fn on_event(&mut self, shell: &mut Shell, event: NetEvent) -> bool {
        match event {
            NetEvent::Connected {
                conn,
                keying_material,
            } => {
                self.members.insert(
                    conn,
                    Member {
                        keying_material,
                        key: None,
                        name: String::new(),
                        admitted: false,
                        ready: false,
                    },
                );
                false
            }
            NetEvent::Disconnected { conn, reason } => {
                let gone = self.members.remove(&conn);
                self.admissions.retain(|(c, _)| *c != conn);
                if let Some(m) = gone {
                    say(&self.config, format!("{} left ({reason})", m.name));
                    return m.admitted;
                }
                false
            }
            NetEvent::Datagram { .. } => false,
            NetEvent::Reliable { conn, bytes } if bytes == mercs_net::content::QUERY => {
                if self.members.get(&conn).is_some_and(|m| m.key.is_none()) {
                    match mercs_server::content_offer() {
                        Ok(content) => self.server.send_reliable(conn, content.encode()),
                        Err(_) => self.server.disconnect(conn, "invalid host ADDONS"),
                    }
                }
                false
            }
            NetEvent::Reliable { conn, bytes } => match CoopRequest::decode(&bytes) {
                Ok(request) => self.on_request(shell, conn, request),
                Err(_) => {
                    self.server
                        .disconnect(conn, "a message this lobby cannot read");
                    self.members.remove(&conn);
                    false
                }
            },
        }
    }

    fn on_request(&mut self, shell: &mut Shell, conn: ConnId, request: CoopRequest) -> bool {
        let Some(member) = self.members.get(&conn).cloned() else {
            return false;
        };
        match request {
            CoopRequest::Hello(hello) if member.key.is_none() => self.on_hello(shell, conn, &hello),
            _ if !member.admitted => {
                self.server.disconnect(conn, "a request before admission");
                self.members.remove(&conn);
                false
            }
            CoopRequest::Hello(_) => false,
            CoopRequest::AskMech { mech } => {
                let key = member.key.expect("an admitted member has a key");
                let Some(career) = &shell.career else {
                    return false;
                };
                if rules::may_ask(career, &key, mech).is_ok() {
                    self.requests.retain(|r| r.key != key);
                    self.requests.push(MechRequest { key, mech });
                    say(
                        &self.config,
                        format!("{} asks for Mech {mech}", member.name),
                    );
                }
                false
            }
            CoopRequest::Refit { edits } => {
                let key = member.key.expect("an admitted member has a key");
                let answer = match crate::edits::all_from_wire(&edits) {
                    None => Err("A malformed edit: nothing was changed.".to_owned()),
                    Some(edits) => shell
                        .coop_refit(&key, &edits)
                        .map_err(|refusal| refusal.message()),
                };
                say(
                    &self.config,
                    format!(
                        "{}'s refit of {} edits: {answer:?}",
                        member.name,
                        edits.len()
                    ),
                );
                let committed = answer.is_ok();
                self.send(conn, &CoopNotice::Refit(answer));
                committed
            }
            CoopRequest::Ready(ready) => {
                if let Some(m) = self.members.get_mut(&conn) {
                    m.ready = ready;
                }
                true
            }
            CoopRequest::Chat(text) => {
                self.relay_chat(member.name.clone(), text);
                false
            }
        }
    }

    fn on_hello(&mut self, shell: &mut Shell, conn: ConnId, hello: &CoopHello) -> bool {
        let Some(member) = self.members.get(&conn).cloned() else {
            return false;
        };
        let km = member.keying_material;
        let terms = &self.config.terms;
        let refusal = if hello.protocol != PROTOCOL_VERSION {
            Some(CoopRefusal::Protocol)
        } else if hello.build != terms.build {
            Some(CoopRefusal::Build)
        } else if !mercs_server::content_offer().is_ok_and(|offer| offer.digest == hello.addons) {
            Some(CoopRefusal::Addons)
        } else if hello.prj_hash != terms.prj_hash {
            Some(CoopRefusal::Archive)
        } else if !verify_proof(&hello.public_key, &km, &hello.proof) {
            Some(CoopRefusal::Proof)
        } else if self
            .config
            .password
            .as_deref()
            .is_some_and(|p| hello.password != password_proof(&km, p))
        {
            Some(CoopRefusal::Password)
        } else if self
            .members
            .values()
            .any(|m| m.key == Some(hello.public_key))
        {
            Some(CoopRefusal::AlreadyHere)
        } else {
            None
        };
        if let Some(reason) = refusal {
            self.refuse(conn, reason);
            return false;
        }
        self.arrivals += 1;
        // Trimmed and cut to the crew record's limit (the wire's own).
        let name = rules::crew_name(&hello.display_name);
        if let Some(m) = self.members.get_mut(&conn) {
            m.key = Some(hello.public_key);
            m.name.clone_from(&name);
        }
        let Some(career) = shell.career.as_ref() else {
            self.refuse(conn, CoopRefusal::NotAdmitted);
            return false;
        };
        if let Some(crew) = rules::crew_of(career, &hello.public_key) {
            return self.welcome(conn, crew);
        }
        if self.mission.is_some() {
            self.refuse(conn, CoopRefusal::MissionUnderWay);
            return false;
        }
        if self.config.auto_admit {
            return self.admit_conn(shell, conn, hello.public_key, &name);
        }
        say(&self.config, format!("{name} waits to be admitted"));
        self.admissions.push((
            conn,
            Admission {
                key: hello.public_key,
                name,
            },
        ));
        self.send(conn, &CoopNotice::Waiting);
        false
    }

    fn welcome(&mut self, conn: ConnId, crew: Identity) -> bool {
        if let Some(m) = self.members.get_mut(&conn) {
            m.admitted = true;
            say(&self.config, format!("{} is in (crew {crew})", m.name));
        }
        self.send(
            conn,
            &CoopNotice::Welcome {
                protocol: PROTOCOL_VERSION,
                crew,
            },
        );
        // A player rejoining while their mission flies is told where.
        if let (Some(mission), Some(key)) =
            (&self.mission, self.members.get(&conn).and_then(|m| m.key))
            && mission.people.iter().any(|(_, k)| *k == key)
        {
            self.send(conn, &launching(mission));
        }
        true
    }

    fn admit_conn(&mut self, shell: &mut Shell, conn: ConnId, key: PlayerKey, name: &str) -> bool {
        let Some(career) = shell.career.as_mut() else {
            return false;
        };
        match rules::admit(career, key, name) {
            Ok(crew) => self.welcome(conn, crew),
            Err(rules::CoopRefusal::CrewFull) => {
                self.refuse(conn, CoopRefusal::CrewFull);
                false
            }
            Err(rules::CoopRefusal::AlreadyAdmitted(crew)) => self.welcome(conn, crew),
            Err(_) => {
                self.refuse(conn, CoopRefusal::NotAdmitted);
                false
            }
        }
    }

    /// **The commander admits a waiting player**: a crew record in his
    /// career (ADR 0222 §3).
    pub fn admit(&mut self, shell: &mut Shell, key: &PlayerKey) -> bool {
        let Some(at) = self.admissions.iter().position(|(_, a)| &a.key == key) else {
            return false;
        };
        let (conn, admission) = self.admissions.remove(at);
        let admitted = self.admit_conn(shell, conn, admission.key, &admission.name);
        if admitted {
            self.publish(shell);
        }
        admitted
    }

    /// The commander turns a waiting player away.
    pub fn turn_away(&mut self, key: &PlayerKey) {
        if let Some(at) = self.admissions.iter().position(|(_, a)| &a.key == key) {
            let (conn, _) = self.admissions.remove(at);
            self.refuse(conn, CoopRefusal::NotAdmitted);
        }
    }

    /// The commander grants a player's request (or assigns a Mech of his
    /// own choice): the career's seating, then everyone told.
    pub fn assign(&mut self, shell: &mut Shell, key: &PlayerKey, mech: Identity) -> bool {
        let Some(career) = shell.career.as_mut() else {
            return false;
        };
        let done = rules::assign(career, key, mech).is_ok();
        if done {
            self.requests.retain(|r| &r.key != key);
            // **A Mech changed under a ready player makes them not ready**
            // (the owner's flight, 2026-11-29): they see the change and mark
            // ready again.
            for member in self.members.values_mut() {
                if member.key.as_ref() == Some(key) {
                    member.ready = false;
                }
            }
            self.publish(shell);
        }
        done
    }

    /// The commander ignores a player's request for another Mech.
    pub fn ignore(&mut self, key: &PlayerKey) {
        self.requests.retain(|r| &r.key != key);
    }

    /// **The commander sets a player's refit allowance** (ADR 0222 §5),
    /// everyone told.
    pub fn set_allowance(
        &mut self,
        shell: &mut Shell,
        key: &PlayerKey,
        allowance: rules::Allowance,
    ) -> bool {
        let Some(career) = shell.career.as_mut() else {
            return false;
        };
        let done = rules::set_allowance(career, key, allowance).is_ok();
        if done {
            self.publish(shell);
        }
        done
    }

    /// **The commander's own line in the chat**, under his name.
    pub fn say(&mut self, shell: &Shell, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let name = shell
            .career
            .as_ref()
            .and_then(|c| c.crew.iter().find(|p| p.is_player))
            .map_or_else(|| "Commander".to_owned(), |p| p.name.clone());
        self.relay_chat(name, text.to_owned());
    }

    /// The chat as the lobby relayed it, oldest first.
    #[must_use]
    pub fn chat(&self) -> &[(String, String)] {
        &self.chat
    }

    fn relay_chat(&mut self, from: String, text: String) {
        let text = crate::page::clip_chat(&text);
        let notice = CoopNotice::Chat {
            from: from.clone(),
            text: text.clone(),
        };
        for (&c, m) in &self.members {
            if m.admitted {
                self.send(c, &notice);
            }
        }
        self.chat.push((from, text));
        if self.chat.len() > crate::remote::CHAT_KEPT {
            self.chat.remove(0);
        }
    }

    /// **The commander's co-op page** as the lobby and the career stand now.
    #[must_use]
    pub fn page(&self, shell: &Shell) -> crate::page::CommanderPage {
        crate::page::commander_page(self, shell)
    }

    /// The roster as every player sees it (the commander's page's lance).
    pub(crate) fn roster(&self, career: &Career, shell: &Shell) -> Vec<RosterRow> {
        roster_rows(career, &self.members, &self.loans(career, shell))
    }

    /// The crew records of the connected players who would fly the loan if
    /// the commander launched now; none where the contract supplies craft.
    fn loans(&self, career: &Career, shell: &Shell) -> Vec<Identity> {
        let supplied = shell
            .contract
            .as_ref()
            .is_some_and(|c| Shell::coop_supplies_craft(&c.scenario));
        if self.loan.is_none() || supplied {
            return Vec::new();
        }
        rules::owed_a_loan(career, &self.connected())
            .iter()
            .filter_map(|key| rules::crew_of(career, key))
            .collect()
    }

    /// **The lobby as each admitted player sees it**, sent to each.
    pub fn publish(&self, shell: &Shell) {
        let Some(career) = &shell.career else {
            return;
        };
        let contract = std::cell::OnceCell::new();
        let roster = self.roster(career, shell);
        for (&conn, member) in &self.members {
            let Some(key) = member.key.filter(|_| member.admitted) else {
                continue;
            };
            let briefing = contract.get_or_init(|| {
                let (scene, text) = shell.coop_briefing(&self.config.archive)?;
                Some((scene, bounded_briefing(text)))
            });
            let state = state_for(career, shell, roster.clone(), &key, briefing.clone());
            self.send(conn, &CoopNotice::State(Box::new(state)));
        }
    }

    /// **The commander launches** (ADR 0222 §7): the shell's co-op launch
    /// with the connected players, the mission assembled with each person in
    /// their lance place, the match host started with each key's seat, and
    /// every flying player told where to connect.
    pub fn launch(&mut self, shell: &mut Shell) -> Result<&Mission, String> {
        if self.mission.is_some() {
            return Err("A mission is already in flight.".into());
        }
        let connected = self.connected();
        let flies_again = shell.abort_flies_again();
        let lancemates = shell.coop_lancemates(&self.config.archive);
        let coop = shell
            .coop_launch(&connected, self.loan.as_ref(), lancemates)
            .map_err(|effect| {
                shell
                    .take_notice()
                    .unwrap_or_else(|| format!("the shell did not launch: {effect:?}"))
            })?;
        let places: Vec<usize> = coop.seats.iter().map(|s| s.lance_index).collect();
        let settings = MatchSettings::new(coop.launch.clone()).with_coop_people(places.clone());
        let (assembled, seating) =
            mercs_session::coop::assemble_coop(&self.config.archive, &settings, &places)
                .ok_or("the mission did not assemble")?;
        let mut keys = vec![self.config.commander];
        let mut people = Vec::new();
        for &(_, place) in &seating.pilots {
            let key = coop
                .seats
                .iter()
                .find(|s| s.lance_index == place)
                .map(|s| s.key)
                .ok_or("a seated place with no player")?;
            keys.push(key);
            people.push((place, key));
        }
        let mut config = HostConfig::new(self.config.match_bind, self.config.terms.clone());
        config.transport = self.config.transport;
        config.map = coop.launch.scene.clone();
        config.launch = settings.encode();
        config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
        config.watchers = 0;
        config.password = self.config.password.clone();
        config.log = self.config.log;
        config.coop = Some(CoopMatch {
            keys,
            order_slots: seating.slots.iter().map(|&(p, slot)| (slot, p)).collect(),
        });
        config.end_after = self.config.end_after;
        let view = mercs_server::world_view::WorldView::new();
        config.strikes = self
            .config
            .strikes
            .iter()
            .filter(|(p, ..)| *p < assembled.session.runtime.pilots.len())
            .map(|&(p, at, section, past)| {
                (view.pilot_actor(&assembled.session, p), at, section, past)
            })
            .collect();
        if let Some(after) = self.config.enemies_fall {
            let runtime = &assembled.session.runtime;
            config.kills = runtime
                .ai
                .iter()
                .filter(|a| a.group != runtime.pilots[0].group)
                .filter_map(|a| runtime.actor_handles.get(a.actor_index).copied().flatten())
                .map(|handle| (u32::from(handle.0), after, false))
                .collect();
        }
        let mercs_session::assembly::Assembled {
            session,
            closure,
            report,
            ..
        } = assembled;
        let host = host::start(config, session).map_err(|e| format!("the match host: {e}"))?;
        say(
            &self.config,
            format!(
                "launched {} on port {} with {} player(s); unseated places {:?}",
                coop.launch.scene,
                host.local_addr().port(),
                people.len(),
                seating.unseated
            ),
        );
        let mission = Mission {
            host,
            launch: coop.launch,
            seating,
            people,
            closure,
            report,
            flies_again,
            left: false,
        };
        let notice = launching(&mission);
        for (&conn, member) in &self.members {
            if member
                .key
                .is_some_and(|k| mission.people.iter().any(|(_, p)| *p == k))
            {
                self.send(conn, &notice);
            }
        }
        for member in self.members.values_mut() {
            member.ready = false;
        }
        self.mission = Some(mission);
        Ok(self.mission.as_ref().expect("just set"))
    }

    /// **The commander settles the mission** once its match host has
    /// stopped (ADR 0222 §9): the return made from the session, the shell's
    /// co-op settlement, the shared debrief told to every admitted player.
    ///
    /// `None` where he called off one that can be flown again (ADR 0327):
    /// nothing is settled, and every admitted player is told that.
    pub fn settle(&mut self, shell: &mut Shell) -> Result<Option<CoopDebrief>, String> {
        let mission = self.mission.take().ok_or("No mission is in flight.")?;
        let Mission {
            host,
            launch,
            seating,
            people,
            closure,
            report,
            flies_again,
            left,
        } = mission;
        let (_, finished) = host.join_coop();
        let finished = finished.ok_or("the match host gave no session back")?;
        let session = &finished.session;
        // Without an outcome, the mission was lost if everyone who flew it
        // was down, and otherwise the commander left it: himself still up,
        // or down with a player flying on.
        let commander_up = !finished.fallen.contains_key(&0);
        if flies_again
            && session.runtime.mission.outcome().is_none()
            && (commander_up || (left && !finished.all_down))
        {
            let effect = shell.coop_called_off();
            if !matches!(effect, Effect::Saved(_)) {
                return Err(shell
                    .take_notice()
                    .unwrap_or_else(|| format!("the return: {effect:?}")));
            }
            say(&self.config, "called off: nothing is recorded");
            self.tell_admitted(&CoopNotice::CalledOff);
            self.publish(shell);
            return Ok(None);
        }
        let launched_under = shell.ruleset;
        let back = crate::mission_return::coop_return(
            &session.runtime,
            &finished.fallen,
            &report,
            &closure,
            &launch,
            &seating,
            launched_under,
            false,
        );
        let flown: Vec<CoopFlown> = back
            .people
            .iter()
            .filter_map(|&(place, kills)| {
                let key = people.iter().find(|(p, _)| *p == place)?.1;
                Some(CoopFlown { key, kills })
            })
            .collect();
        // Who flew which Mech, for the debrief's lines: `None` for one who
        // flew the contract's own (the commander on the four scenes that
        // author their own player, sig2's and sig4's guests; ADR 0222 §12).
        // A loan is said as one ([`MechHome::Loan`]).
        let flies = mercs_session::launch::career_lance_reaches(&closure);
        let mut flew: Vec<(String, Result<Option<Identity>, MechHome>, u32)> = vec![(
            launch.player.person_name.clone(),
            flies
                .then_some(launch.player.mech.identity)
                .ok_or(MechHome::Contract),
            session.runtime.confirmed_kills(),
        )];
        for &(place, kills) in &back.people {
            if let Some(seat) = launch.lance.get(place) {
                let career = seating
                    .pilot_of(place)
                    .is_none_or(|p| *seating.craft_of(p) == mercs_session::coop::SeatCraft::Career);
                let home = if rules::is_loan(&seat.mech) {
                    Err(MechHome::Loan)
                } else {
                    career
                        .then_some(seat.mech.identity)
                        .ok_or(MechHome::Contract)
                };
                flew.push((seat.person_name.clone(), home, kills));
            }
        }
        let effect = shell.coop_mission_returned(back.returned, &flown);
        if !matches!(effect, Effect::Saved(_)) {
            return Err(shell
                .take_notice()
                .unwrap_or_else(|| format!("the settlement: {effect:?}")));
        }
        let career = shell.career.as_ref().ok_or("no career")?;
        let lines = flew
            .into_iter()
            .map(|(name, mech, kills)| DebriefLine {
                name,
                kills,
                mech: mech.map_or_else(|home| home, |mech| home_of(career, mech)),
            })
            .collect();
        let debrief = CoopDebrief {
            success: shell.debrief.as_ref().is_some_and(|d| d.success),
            lines,
        };
        say(&self.config, format!("settled: {debrief:?}"));
        let notice = CoopNotice::Debrief {
            success: debrief.success,
            lines: debrief.lines.clone(),
        };
        self.tell_admitted(&notice);
        self.publish(shell);
        Ok(Some(debrief))
    }

    fn tell_admitted(&self, notice: &CoopNotice) {
        for (&conn, member) in &self.members {
            if member.admitted {
                self.send(conn, notice);
            }
        }
    }
}

fn launching(mission: &Mission) -> CoopNotice {
    CoopNotice::Launching {
        port: mission.host.local_addr().port(),
        fingerprint: mission.host.fingerprint(),
        scene: mission.launch.scene.clone(),
    }
}

/// How a launched Mech came home, read from the career after settlement.
fn home_of(career: &Career, mech: Option<Identity>) -> MechHome {
    match mech.and_then(|id| career.hangar.iter().find(|m| m.identity == Some(id))) {
        None => MechHome::Lost,
        Some(m) if mercs_campaign::settlement::mech_destroyed(&m.config) => MechHome::Destroyed,
        Some(_) => MechHome::Whole,
    }
}

fn bounded_briefing(mut text: String) -> String {
    let mut end = text.len().min(mercs_net::coop::MAX_BRIEFING);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

#[test]
fn coop_briefing_stops_before_a_split_character() {
    let prefix = "a".repeat(mercs_net::coop::MAX_BRIEFING - 1);
    assert_eq!(bounded_briefing(format!("{prefix}雪")), prefix);
}

/// The lobby as the player with `key` sees it.
fn state_for(
    career: &Career,
    shell: &Shell,
    roster: Vec<RosterRow>,
    key: &PlayerKey,
    contract: Option<(String, String)>,
) -> CoopState {
    let bay = bay_rows(career);
    let (own_mech, inventory) = rules::mech_of(career, key)
        .and_then(|id| career.hangar.iter().find(|m| m.identity == Some(id)))
        .map_or_else(
            || (Vec::new(), Vec::new()),
            |mech| mercs_campaign::save::encode_coop_mech(mech, &career.inventory),
        );
    CoopState {
        company: career.unit_name.clone(),
        balance: career.balance,
        roster,
        bay,
        contract,
        own_mech,
        inventory,
        refits_open: shell.coop_refits_open(),
    }
}

/// The lance's rows: the commander, the players, and the crew who have a
/// Mech. `loans` are the crew records of the players flying the loan.
fn roster_rows(
    career: &Career,
    members: &BTreeMap<ConnId, Member>,
    loans: &[Identity],
) -> Vec<RosterRow> {
    let connected = |crew: Option<Identity>| {
        members.values().any(|m| {
            m.admitted
                && m.key
                    .and_then(|k| rules::crew_of(career, &k))
                    .is_some_and(|c| Some(c) == crew)
        })
    };
    let ready = |crew: Option<Identity>| {
        members.values().any(|m| {
            m.admitted
                && m.ready
                && m.key
                    .and_then(|k| rules::crew_of(career, &k))
                    .is_some_and(|c| Some(c) == crew)
        })
    };
    let mech_line = |id: Option<Identity>| {
        let id = id?;
        let mech = career.hangar.iter().find(|m| m.identity == Some(id))?;
        Some((id, mech_name(career, mech)))
    };
    career
        .crew
        .iter()
        .filter(|p| {
            p.is_player
                || p.assigned_mech.is_some()
                || career.coop.by_crew(p.identity.unwrap_or(-1)).is_some()
        })
        .map(|p| {
            let joiner = p.identity.and_then(|id| career.coop.by_crew(id));
            let loan = p.identity.is_some_and(|id| loans.contains(&id));
            RosterRow {
                crew: p.identity.unwrap_or(-1),
                name: p.name.clone(),
                commander: p.is_player,
                player: joiner.is_some(),
                connected: p.is_player || connected(p.identity),
                ready: ready(p.identity),
                mech: mech_line(p.assigned_mech)
                    .or_else(|| loan.then(|| (-1, rules::LOAN_NAME.to_owned()))),
                loan,
                allowance_left: joiner.and_then(rules::Joiner::allowance_left),
            }
        })
        .collect()
}

/// A Mech as the pages name it, as the shell's own `MechLine::display_name`
/// does: the name the commander gave it (ADR 0290), else its configuration's
/// display name, else its designation. The pages carry it as words, so the
/// crew read the commander's names with nothing new on the wire.
pub(crate) fn mech_name(career: &Career, mech: &mercs_campaign::career::Mech) -> String {
    career.mech_name(mech)
}

/// The bay's Mechs, each with who crews it.
pub(crate) fn bay_rows(career: &Career) -> Vec<BayRow> {
    career
        .hangar
        .iter()
        .filter_map(|m| {
            Some(BayRow {
                mech: m.identity?,
                designation: mech_name(career, m),
                crewed_by: m
                    .assigned_crew
                    .and_then(|c| career.crew.iter().find(|p| p.identity == Some(c)))
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
            })
        })
        .collect()
}

/// **The crew read the commander's names for the bay's Mechs** (tester
/// feedback item 41, ADR 0290): the lobby's roster and bay rows are words
/// the host writes from its career, so a name the commander gave a Mech is
/// what every player's page shows, with nothing new on the wire.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_pages_call_a_mech_by_the_name_its_commander_gave_it() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(path).expect("the archive reads");
    let config = mercs_assets::mission_runtime::authored_config(&bytes, "cat00std")
        .expect("the archive's Catapult");
    let model = config.display_name.clone();
    let mut career = Career::new(
        mercs_campaign::career::Mode::MercenaryCommander,
        "s",
        "u",
        "p",
        0,
    );
    let identity = career.allocate_identity();
    career.hangar.push(mercs_campaign::career::Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity: Some(identity),
        chassis_key: "cat".into(),
        designation: "cat00std".into(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: Some(0),
        pending_change: false,
        lab_committed: false,
        config,
    });
    career.crew[0].assigned_mech = Some(identity);
    let names = |career: &Career| {
        let bay = bay_rows(career)[0].designation.clone();
        let roster = roster_rows(career, &BTreeMap::new(), &[])[0]
            .mech
            .clone()
            .map(|(_, m)| m);
        (bay, roster)
    };
    assert_eq!(names(&career), (model.clone(), Some(model)));
    career.rename_mech(identity, "Lucky Strike").unwrap();
    assert_eq!(
        names(&career),
        ("Lucky Strike".to_owned(), Some("Lucky Strike".to_owned()))
    );
}
