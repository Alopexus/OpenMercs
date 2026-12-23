//! **A headless co-op player** (ADR 0222, the loopback tests' stand-in for
//! a person): joins the commander's lobby with its identity, sends a refit
//! once its own Mech is shown, marks ready, flies each mission it is
//! launched into as a bot ([`mercs_server::bot`]) on the match's own
//! connection, and reads the debrief; it leaves after its missions. Its
//! lobby connection is a client's ([`crate::remote`]).

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_net::coop::{CoopRefusal, CoopState, DebriefLine, WireEdit};
use mercs_net::msg::Hash;
use mercs_server::bot::{self, BotConfig, BotReport};
use mercs_session::flight_record::Flight;

use crate::remote::{CoopRemote, Heard, RemoteConfig, Standing};

/// How the player plays.
#[derive(Debug, Clone)]
pub struct PlayerConfig {
    pub lobby: SocketAddr,
    pub fingerprint: Option<[u8; 32]>,
    pub name: String,
    /// Its identity's file; the same file is the same player rejoining.
    pub identity: PathBuf,
    pub prj_hash: Hash,
    pub build: String,
    pub password: Option<String>,
    /// The archive, to predict its own Mech with in each match.
    pub archive: Arc<Vec<u8>>,
    /// The flight each mission is flown with; idle with none.
    pub flight: Option<Flight>,
    /// How long it flies in each match at most.
    pub seconds: f64,
    /// A refit sent once, when its own Mech is first shown.
    pub refit: Vec<WireEdit>,
    /// Ask for this Mech once admitted.
    pub ask_for: Option<i32>,
    /// Missions to fly before leaving.
    pub missions: usize,
    /// Give up after this long in all.
    pub patience: Duration,
    pub log: bool,
}

/// What it saw.
#[derive(Debug, Default)]
pub struct PlayerReport {
    pub crew: Option<i32>,
    pub refused: Option<CoopRefusal>,
    pub waited: bool,
    pub states: usize,
    pub last_state: Option<CoopState>,
    /// Each Mech record and inventory record the lobby sent as the player's
    /// own, in order, a change at a time: what the player's Mechlab would
    /// have opened from.
    pub own_mechs: Vec<(Vec<u8>, Vec<u8>)>,
    pub refits: Vec<Result<i32, String>>,
    pub flights: Vec<BotReport>,
    pub debriefs: Vec<(bool, Vec<DebriefLine>)>,
    /// Missions the commander called off, to be flown again.
    pub called_off: u32,
    pub chat: Vec<(String, String)>,
}

/// **Play**: the lobby, each mission it is launched into, and the debriefs,
/// until its missions are flown, it is refused, or its patience runs out.
pub fn run(config: &PlayerConfig) -> io::Result<PlayerReport> {
    let say = |line: String| {
        if config.log {
            println!("coop player {}: {line}", config.name);
        }
    };
    let mut remote = CoopRemote::connect(&RemoteConfig {
        lobby: config.lobby,
        fingerprint: config.fingerprint,
        name: config.name.clone(),
        identity: config.identity.clone(),
        prj_hash: config.prj_hash,
        build: config.build.clone(),
        password: config.password.clone(),
    })?;
    let mut report = PlayerReport::default();
    let mut refit_sent = config.refit.is_empty();
    let mut asked = config.ask_for.is_none();
    let started = Instant::now();
    while started.elapsed() < config.patience && report.debriefs.len() < config.missions {
        let Some(heard) = remote.wait(Duration::from_millis(50)) else {
            continue;
        };
        match heard {
            Heard::Standing(Standing::Admitted { crew }) => {
                say(format!("welcomed as crew {crew}"));
                report.crew = Some(crew);
                remote.set_ready(true);
            }
            Heard::Standing(Standing::Waiting) => report.waited = true,
            Heard::Standing(Standing::Refused(reason)) => {
                say(format!("refused: {}", reason.message()));
                report.refused = Some(reason);
                break;
            }
            Heard::Standing(Standing::Lost(reason)) => {
                say(format!("disconnected: {reason}"));
                break;
            }
            Heard::Standing(Standing::Hello) => {}
            Heard::State => {
                report.states += 1;
                if !asked && let Some(mech) = config.ask_for {
                    remote.ask_for(mech);
                    asked = true;
                }
                let state = remote.state().cloned();
                if let Some(state) = state {
                    if !state.own_mech.is_empty()
                        && report
                            .own_mechs
                            .last()
                            .is_none_or(|(m, i)| *m != state.own_mech || *i != state.inventory)
                    {
                        report
                            .own_mechs
                            .push((state.own_mech.clone(), state.inventory.clone()));
                    }
                    if !refit_sent && !state.own_mech.is_empty() && state.refits_open {
                        remote.send_refit(config.refit.clone());
                        refit_sent = true;
                    }
                    report.last_state = Some(state);
                }
            }
            Heard::Refit(answer) => {
                say(format!("refit: {answer:?}"));
                report.refits.push(answer);
            }
            Heard::Launch(_) => {
                let Some(launch) = remote.take_launch() else {
                    continue;
                };
                say(format!(
                    "launching into {} on port {}",
                    launch.scene,
                    launch.at.port()
                ));
                let mut bot = BotConfig::new(launch.at, &config.name, config.prj_hash);
                bot.fingerprint = Some(launch.fingerprint);
                bot.identity = Some(config.identity.clone());
                bot.predict = Some(config.archive.clone());
                bot.flight = config.flight.clone();
                bot.seconds = config.seconds;
                bot.log = config.log;
                bot.build.clone_from(&config.build);
                bot.password.clone_from(&config.password);
                report.flights.push(bot::run(&bot)?);
                remote.set_ready(true);
            }
            Heard::Debrief => {
                if let Some((success, lines)) = remote.debrief().cloned() {
                    say(format!("debrief: success {success}, {lines:?}"));
                    report.debriefs.push((success, lines));
                }
            }
            Heard::CalledOff => {
                say("the commander called the mission off".into());
                report.called_off += 1;
                remote.set_ready(true);
            }
            Heard::Chat { from, text } => report.chat.push((from, text)),
            Heard::Unreadable => say("an unreadable notice".into()),
        }
    }
    remote.leave("the player's missions are flown");
    Ok(report)
}
