//! **A headless bot client**: it connects, handshakes, flies a recorded
//! flight's actions (`tools/perf/standard-run/*.flight.json`) as input
//! packets once a frame (60 a second), stamped with the tick the
//! [`ServerClock`] says its input runs at, sends the flight's orders on the
//! tick they were given, decodes every snapshot, interpolates the others
//! and counts what happened, a line a second.
//!
//! The flight's tick 0 is the first tick the bot stamps; a flight shorter
//! than the run starts again from its beginning.
//!
//! **The server's late rule, as the bot hears it**: each of a pilot's
//! snapshots says how many ticks the server has stepped with its last input
//! repeated (`Snapshot::input_repeats`, its input late or lost), and how far
//! ahead of its step it holds the bot's inputs (`input_ack - tick`).
//!
//! **Prediction** ([`BotConfig::predict`]; ADR 0112, *Prediction and
//! reconciliation*): given the archive, the bot assembles the match from the
//! welcome's settings before it says it is ready, predicts its own Mech
//! with every input it stamps ([`Predictor`]) and reconciles with the
//! movement state each snapshot carries, counting the corrections, their
//! size and how long the drawn pose takes to agree again.
//!
//! **Its ending** (ADR 0113 section 7): its own status says when it is
//! down, watching, or offered regeneration; with [`BotConfig::regenerate`]
//! it asks to be seated again (`Order::Regenerate`) at each offer. The
//! server's [`ServerReliable::MatchEnded`] ends its flight.

use mercs_maths::Maths;
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_net::clock::ServerClock;
use mercs_net::conditioner::LinkSpec;
use mercs_net::delta::DeltaReceiver;
use mercs_net::identity::Identity;
use mercs_net::interp::{Drawn, InterpStats, Interpolator, Sampled};
use mercs_net::msg::{
    ClientHello, ClientReady, ClientReliable, Event, EventDedup, Hash, InputPacket, InputState,
    MAX_INPUTS_PER_PACKET, MatchEnd, PROTOCOL_VERSION, PilotEnding, Presence, Refusal, ScoreBoard,
    ServerReliable, ServerWelcome, Snapshot, Tick,
};
use mercs_net::transport::{Client, NetEvent, TransportOptions};
use mercs_netclient::predict::{Correction, Pose, PredictStats, Predictor, Reconciled, Smoothing};
use mercs_session::flight_record::{Flight, SimInput};
use mercs_session::net_game::MatchSettings;

use crate::convert;

/// How far round its predicted Mech a bot builds the ground relief ahead
/// of the prediction, in metres (the single-player client's default is
/// 4,000; a bot process may hold a dozen).
pub const RELIEF_AHEAD_METRES: f64 = 2_000.0;

/// A bot's settings.
#[derive(Debug, Clone)]
pub struct BotConfig {
    pub server: SocketAddr,
    /// The server's certificate, pinned when known.
    pub fingerprint: Option<[u8; 32]>,
    /// The link conditioner on the bot's socket, both directions.
    pub link: LinkSpec,
    pub name: String,
    /// The Mech it asks for in its hello (`ClientHello::mech`, ADR 0141);
    /// empty: the server's choice.
    pub mech: String,
    /// **The design it asks to fly** (protocol 30,
    /// [`mercs_net::msg::ClientHello::design`]): a design file's bytes;
    /// `None`: the stock Mech [`Self::mech`] names.
    pub design: Option<Vec<u8>>,
    pub prj_hash: Hash,
    pub build: String,
    /// The flight whose actions and orders it flies; idle with none.
    pub flight: Option<Flight>,
    /// How long it flies once in the game.
    pub seconds: f64,
    /// Its frame: one input packet and one interpolated picture each.
    pub frame: Duration,
    /// Print a line a second (UTF-8, standard output).
    pub log: bool,
    /// Keep every input sent, snapshot decoded and picture drawn.
    pub record: bool,
    /// **The archive, to predict its own Mech with**: the match is
    /// assembled from the welcome's settings before the bot says it is
    /// ready. `None`: no prediction.
    pub predict: Option<Arc<Vec<u8>>>,
    /// **Where the archive lies**, so a match on a MercNet map finds the
    /// map's `.MWM` in the `Missions` directory beside it (the welcome
    /// names the map, its hash and its seats) to predict with.
    pub archive_path: Option<std::path::PathBuf>,
    /// **Its own folders of remade packages** (`mercs-bot --packages`, ADR
    /// 0251): with the prediction, the sheets the welcome names are read
    /// from them and installed in its copy of the match
    /// ([`crate::launch::join_sheets`]), and its ready names what was
    /// installed. Empty: none read, so a welcome that names sheets refuses
    /// it. Without the prediction it holds no copy of the match, and its
    /// ready repeats the welcome's list.
    pub packages: Vec<std::path::PathBuf>,
    /// How a correction is drawn.
    pub smoothing: Smoothing,
    /// **The control**: flight ticks on which the prediction is given
    /// another turn than the input sent, so it must be corrected (a test's
    /// lever; empty in play).
    pub predict_wrong: std::ops::Range<i64>,
    /// **Ask to be seated again** whenever the server offers regeneration.
    pub regenerate: bool,
    /// **Ask to watch the next player** (a co-op spectator's request, ADR
    /// 0222 §8; a test's lever): at each of these seconds into the flight,
    /// whether or not it still sends inputs (a downed pilot stops).
    pub watch_at: Vec<f64>,
    /// **A stalled client** (a test's lever): seconds into its flight in
    /// which it sends nothing at all, the connection kept; empty in play.
    pub quiet: std::ops::Range<f64>,
    /// **Its identity's file** (`Identity::load_or_create`), so a second
    /// run is the same player rejoining; `None`: a fresh identity.
    pub identity: Option<std::path::PathBuf>,
    /// **Walk into the nearest other actor drawn** at this throttle (a
    /// test's lever, ADR 0136): the legs turned toward it as the windowed
    /// client's `--net-seek` turns them, over the flight's turn and
    /// throttle, with no stand-off, so it walks into the other Mech and
    /// keeps pushing. Needs the prediction (its own Mech's place).
    pub seek: Option<f32>,
    /// **Hunt this actor** (a test's lever, ADR 0269): with [`Self::seek`],
    /// walk toward this actor rather than the nearest, and press fire-all
    /// every other tick while it is drawn within [`HUNT_FIRE_DEGREES`] of
    /// the torso's facing and [`HUNT_FIRE_METRES`]. `None`: as before.
    pub hunt: Option<mercs_net::delta::ActorId>,
    /// **Tell the prediction where the other pilots stand** (ADR 0136; on
    /// by default), so their Mechs stand in its sandbox when near. Off is
    /// the control: his Mech alone in it, as before.
    pub tell_others: bool,
    /// **The server's password** (ADR 0143), proved in the hello.
    pub password: Option<String>,
    /// **Fly on for the time the host dropped** (a test's lever, ADR
    /// 0136): a host stalled more than [`crate::host::MAX_BEHIND`] behind
    /// its schedule (a loaded machine) drops the time rather than catch
    /// up, and its snapshots count the ticks dropped
    /// ([`Snapshot::dropped`]). With this, the flight's end moves on by
    /// every tick dropped since its first snapshot (at most `seconds`
    /// more), so the server steps the whole of `seconds` while it flies.
    /// Off: `seconds` on the bot's own clock alone, as before.
    pub make_up_drops: bool,
}

/// **How far off the torso's facing a hunted actor may be drawn** for the
/// hunt to fire ([`BotConfig::hunt`]), degrees.
pub const HUNT_FIRE_DEGREES: f32 = 6.0;

/// **How near a hunted actor must be drawn** for the hunt to fire, metres.
pub const HUNT_FIRE_METRES: f32 = 300.0;

impl BotConfig {
    /// A bot for `server` with 60 frames a second, idle, for ten seconds.
    #[must_use]
    pub fn new(server: SocketAddr, name: &str, prj_hash: Hash) -> Self {
        Self {
            server,
            fingerprint: None,
            link: LinkSpec::default(),
            name: name.to_owned(),
            mech: String::new(),
            design: None,
            prj_hash,
            build: crate::host::BUILD.to_owned(),
            flight: None,
            seconds: 10.0,
            frame: Duration::from_micros(16_667),
            log: false,
            record: false,
            predict: None,
            archive_path: None,
            packages: Vec::new(),
            smoothing: Smoothing::default(),
            predict_wrong: 0..0,
            regenerate: false,
            watch_at: Vec::new(),
            quiet: 0.0..0.0,
            identity: None,
            seek: None,
            hunt: None,
            tell_others: true,
            password: None,
            make_up_drops: false,
        }
    }
}

/// One second of a bot's figures.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BotSecond {
    pub at: f64,
    /// UDP payload through the bot's socket.
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub snapshots: u64,
    /// Snapshots never received (gaps in the sequence).
    pub snapshots_missed: u64,
    pub events: u64,
    pub inputs_stamped: u64,
    /// Ticks the server stepped with this bot's last input repeated, as
    /// its snapshots say.
    pub repeated_at_server: u64,
    /// How many ticks of input the server held ahead of its step, at the
    /// last snapshot (`input_ack - tick`; negative: behind).
    pub server_holds_ahead: i64,
    /// Frames whose picture had an actor past its newest snapshot.
    pub frames_extrapolated: u64,
    pub frames_held: u64,
    pub interp_delay_ms: f64,
    pub rtt_ms: f64,
    pub lead_ms: f64,
    /// Snapshots whose movement state the prediction had exactly, and
    /// corrections, this second.
    pub agreed: u64,
    pub corrections: u64,
    /// Time spent predicting this second, in milliseconds.
    pub predict_ms: f64,
    /// The last view lag its input said this second, ticks
    /// ([`InputPacket::view_lag`], ADR 0135).
    pub view_lag: Option<u16>,
}

/// One correction as the bot saw it, with what it can say of its cause.
#[derive(Debug, Clone, PartialEq)]
pub struct BotCorrection {
    /// Seconds into the flight.
    pub at: f64,
    pub correction: Correction,
    /// How many more ticks the server said it had repeated the bot's input
    /// since the snapshot before.
    pub repeats: u64,
    /// The server's tick of the snapshot reconciled before it.
    pub since: Tick,
}

/// What a bot's prediction did.
#[derive(Debug, Clone, Default)]
pub struct PredictionReport {
    /// How long assembling the match took.
    pub assembly: Duration,
    pub stats: PredictStats,
    pub corrections: Vec<BotCorrection>,
    /// **Its own Mech as each frame drew it** (with [`BotConfig::record`];
    /// ADR 0136): the prediction's tick, the drawn pose (the eased
    /// correction in it), and the body's pitch, which a fall tips and
    /// nothing eases.
    pub drawn: Vec<(Tick, Pose, f32)>,
}

/// What a bot did.
#[derive(Debug, Clone, Default)]
pub struct BotReport {
    pub welcome: Option<ServerWelcome>,
    pub refusal: Option<Refusal>,
    /// **The packages its ready named** (ADR 0251): the sheets it
    /// installed when predicting, else the welcome's list.
    pub ready_packages: Vec<mercs_net::msg::PackageHash>,
    pub connect_time: Duration,
    /// It was given no Mech (no snapshot carried private state).
    pub watching: bool,
    pub seconds: Vec<BotSecond>,
    pub snapshots: u64,
    pub snapshots_missed: u64,
    pub decode_errors: u64,
    pub events: u64,
    pub interp: InterpStats,
    /// Ticks the server stepped with this bot's last input repeated, in
    /// all, as its newest snapshot said.
    pub repeated_at_server: u64,
    pub first_input_tick: Option<Tick>,
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub flown: Duration,
    /// Kept when [`BotConfig::record`].
    pub sent: BTreeMap<Tick, InputState>,
    pub decoded: Vec<Snapshot>,
    pub drawn: Vec<(f64, Vec<Drawn>)>,
    /// Each event as it was first delivered.
    pub delivered: Vec<Event>,
    /// Why the connection ended early, if it did.
    pub ended: Option<String>,
    /// What its prediction did, when it predicted.
    pub prediction: Option<PredictionReport>,
    /// **Its own ending as its snapshots said it**, each change: seconds
    /// into the flight, the snapshot's tick, the ending.
    pub endings: Vec<(f64, Tick, PilotEnding)>,
    /// The regenerations it asked for, by the tick each was stamped with.
    pub regenerations_asked: Vec<Tick>,
    /// **Whom a co-op spectator's snapshots showed him watching**: each
    /// change, with the snapshot's tick (ADR 0222 §8).
    pub watched: Vec<(Tick, mercs_net::delta::ActorId)>,
    /// The match's end, when the server said it.
    pub match_ended: Option<MatchEnd>,
    /// **Every score board the server sent**, in order
    /// ([`ServerReliable::Scores`]).
    pub scores: Vec<ScoreBoard>,
    /// **The statics the server said fell** ([`ServerReliable::Scenery`],
    /// ADR 0142), in order, and **the successes it said**
    /// ([`ServerReliable::Success`], the original's `SU`).
    pub scenery: Vec<u32>,
    pub successes: Vec<mercs_net::msg::Slot>,
    /// **The commander's lance orders it was told** (a co-op person's,
    /// ADR 0222 §8).
    pub lance_orders: Vec<mercs_net::msg::LanceOrder>,
    /// **The designs the server told** (protocol 30): the welcome's, then
    /// each one told in the match, in order.
    pub designs: Vec<mercs_net::msg::SlotDesign>,
    /// **Each pilot's Mech in its copy of the match** (protocol 30), after
    /// the welcome's designs and again after each one told in the match:
    /// every weapon's equipment code, and the armour on all eight sections.
    pub copy_mechs: Vec<Vec<(Vec<u32>, f32)>>,
}

/// The actions in force at flight tick `t` (the flight looped).
fn actions_at(flight: &Flight, t: i64) -> ActionState {
    let end = i64::from(flight.end_tick.max(1));
    let t = t.rem_euclid(end) as i32;
    match flight.actions.partition_point(|(at, _)| *at <= t) {
        0 => ActionState::default(),
        n => flight.actions[n - 1].1.into(),
    }
}

/// The orders given at flight tick `t` (the flight looped).
fn orders_at(flight: &Flight, t: i64) -> Vec<SimInput> {
    let end = i64::from(flight.end_tick.max(1));
    let t = t.rem_euclid(end) as i32;
    flight
        .inputs
        .iter()
        .filter(|r| r.tick == t && r.pilot == 0)
        .map(|r| r.input)
        .collect()
}

/// **Fly a bot** to its end: connect, handshake, then frames for
/// [`BotConfig::seconds`]. A refusal ends it with the refusal recorded.
pub fn run(config: &BotConfig) -> io::Result<BotReport> {
    let client = Client::connect(
        config.server,
        config.fingerprint,
        TransportOptions {
            link: config.link,
            ..TransportOptions::default()
        },
    )?;
    let mut report = BotReport {
        connect_time: client.connect_time(),
        ..BotReport::default()
    };
    let identity = match &config.identity {
        Some(path) => Identity::load_or_create(path)?,
        None => Identity::generate()?,
    };
    let content = crate::content_offer().map_err(io::Error::other)?;
    let hello = ClientHello {
        protocol: PROTOCOL_VERSION,
        build: config.build.clone(),
        addons: content.digest,
        prj_hash: config.prj_hash,
        display_name: config.name.clone(),
        mech: config.mech.clone(),
        public_key: identity.public_key(),
        proof: identity.prove(&client.keying_material()),
        password: mercs_net::identity::password_proof(
            &client.keying_material(),
            config.password.as_deref().unwrap_or(""),
        ),
        design: config.design.clone(),
    };
    client.send_reliable(ClientReliable::Hello(Box::new(hello)).encode());
    // The welcome, or a refusal.
    let deadline = Instant::now() + Duration::from_secs(10);
    let welcome = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "no welcome or refusal within 10 s",
            ));
        }
        match client.wait(left) {
            Some(NetEvent::Reliable { bytes, .. }) if !bytes.is_empty() => {
                match ServerReliable::decode(&bytes) {
                    Ok(ServerReliable::Welcome(w)) => break w,
                    Ok(ServerReliable::Refusal(r)) => {
                        if config.log {
                            println!(
                                "bot {}: refused: {} {}",
                                config.name,
                                r.reason.explain(),
                                r.detail
                            );
                        }
                        report.refusal = Some(r);
                        client.disconnect("refused");
                        return Ok(report);
                    }
                    _ => {}
                }
            }
            Some(NetEvent::Disconnected { reason, .. }) => {
                report.ended = Some(reason);
                return Ok(report);
            }
            _ => {}
        }
    };
    // The match, assembled as the server did, to predict with: before the
    // ready, which says the client holds the map.
    let mut predictor = None;
    // Without a copy of the match it holds every package trivially.
    let mut ready_packages = welcome.packages.clone();
    // A watcher flies no Mech, so has none to predict.
    if config.predict.is_some() && welcome.watching() {
        if config.log {
            println!(
                "bot {}: no prediction: slot {} watches",
                config.name, welcome.slot
            );
        }
    } else if let Some(archive) = &config.predict {
        let started = Instant::now();
        let pilot = usize::from(welcome.slot);
        let settings = MatchSettings::decode(&welcome.launch).ok();
        let assembled = settings
            .as_ref()
            .and_then(|settings| {
                if welcome.seats.is_empty() {
                    // A scene: a co-op mission when the settings say so.
                    return mercs_session::net_game::assemble_scene(archive, settings, pilot + 1);
                }
                // A MercNet map: the map the welcome names, by its hash,
                // and every seat as the server assembled it.
                let map = config
                    .archive_path
                    .as_deref()
                    .and_then(|path| crate::find_map_in(path, &welcome.map, archive).ok())
                    .filter(|(_, hash)| *hash == welcome.mwm_hash);
                let Some((map, _)) = map else {
                    if config.log {
                        println!(
                            "bot {}: no prediction: no map {} with the server's hash beside the archive",
                            config.name, welcome.map
                        );
                    }
                    return None;
                };
                let seats = crate::seats_of_welcome(&welcome.seats);
                mercs_session::net_game::assemble_map(archive, settings, &map, &seats)
            });
        ready_packages = Vec::new();
        match (assembled, settings) {
            (Some(mut a), Some(settings)) => {
                // **Every slot's design, as the server seated it** (protocol
                // 30), the bot's own among them, before it predicts.
                let durability = settings.rules().durability;
                for d in &welcome.designs {
                    let p = usize::from(d.slot);
                    if p < a.session.runtime.pilots.len() {
                        let seated = mercs_session::launch::seat_told_design(
                            &mut a.session.runtime,
                            archive,
                            p,
                            &d.mech,
                            durability,
                        );
                        if config.log {
                            println!("bot {}: slot {p}'s design: {seated:?}", config.name);
                        }
                    }
                }
                report.designs.extend(welcome.designs.iter().cloned());
                report.copy_mechs.push(copy_mechs(&a.session));
                // The welcome's remade sheets, from its own folders (ADR 0251).
                let sheets = crate::launch::join_sheets(
                    archive,
                    &settings,
                    &mut a,
                    &config.packages,
                    &welcome.packages,
                );
                if config.log && !welcome.packages.is_empty() {
                    for line in sheets.read_report.iter().chain(&sheets.done.report) {
                        println!("bot {}: sheets: {line}", config.name);
                    }
                    for (p, other) in sheets.unmatched(&welcome.packages) {
                        println!(
                            "bot {}: sheets: {} {}",
                            config.name,
                            p.name,
                            if other {
                                "installed with other collision than the server's"
                            } else {
                                "not found in its folders"
                            }
                        );
                    }
                }
                ready_packages = sheets.ready;
                let mut p = Predictor::new(a.session, pilot, config.smoothing);
                p.build_relief_ahead(RELIEF_AHEAD_METRES);
                predictor = Some(p);
                report.prediction = Some(PredictionReport {
                    assembly: started.elapsed(),
                    ..PredictionReport::default()
                });
            }
            _ if config.log => println!(
                "bot {}: no prediction: the match does not assemble with slot {pilot}",
                config.name
            ),
            _ => {}
        }
    }
    client.send_reliable(
        ClientReliable::Ready(ClientReady {
            mwm_hash: welcome.mwm_hash,
            packages: ready_packages.clone(),
        })
        .encode(),
    );
    report.ready_packages = ready_packages;
    if config.log {
        println!(
            "bot {}: welcomed to {} as slot {} at tick {} (connect {:.2} ms)",
            config.name,
            welcome.map,
            welcome.slot,
            welcome.tick,
            report.connect_time.as_secs_f64() * 1000.0
        );
    }
    report.welcome = Some(welcome);
    let mut flying = Flying::new(config, &client, report);
    flying.predictor = predictor;
    flying.fly()
}

/// Each pilot's Mech in a copy of the match ([`BotReport::copy_mechs`]).
fn copy_mechs(session: &mercs_session::Session) -> Vec<(Vec<u32>, f32)> {
    session
        .runtime
        .pilots
        .iter()
        .map(|pilot| {
            let mech = &pilot.mech;
            (
                mech.slots
                    .iter()
                    .map(|s| u32::from(s.mount.equipment_code))
                    .collect(),
                mech.sections
                    .iter()
                    .map(|s| s.front_armor + s.rear_armor)
                    .sum(),
            )
        })
        .collect()
}

struct Flying<'a> {
    config: &'a BotConfig,
    client: &'a Client,
    report: BotReport,
    clock: ServerClock,
    interp: Interpolator,
    receiver: DeltaReceiver,
    dedup: EventDedup,
    newest_seq: Option<u32>,
    /// Inputs not yet acknowledged, by tick, contiguous.
    unacked: BTreeMap<Tick, InputState>,
    last_stamped: Option<Tick>,
    seen_own: bool,
    seen_snapshot: bool,
    second: BotSecond,
    socket_before: [u64; 4],
    predictor: Option<Predictor>,
    /// The flight's start, and the server's repeat count and tick at the
    /// snapshot last reconciled.
    started: Instant,
    repeats_reconciled: u64,
    tick_reconciled: Tick,
    /// Its own ending, as the newest snapshot said it.
    ending: PilotEnding,
    /// Regeneration to ask for with the next tick stamped.
    asked: bool,
    /// Watch requests sent so far (`BotConfig::watch_at`).
    watches_sent: usize,
    /// The nearest other actor drawn at the last frame, metres, degrees off
    /// the torso's facing and degrees of elevation ([`BotConfig::seek`]).
    nearest: Option<(f32, f32, f32)>,
    /// The ticks the host had dropped in all at the first snapshot and at
    /// the newest ([`BotConfig::make_up_drops`]).
    drops: Option<(u32, u32)>,
}

impl<'a> Flying<'a> {
    fn new(config: &'a BotConfig, client: &'a Client, report: BotReport) -> Self {
        Self {
            config,
            client,
            report,
            clock: ServerClock::default(),
            interp: Interpolator::default(),
            receiver: DeltaReceiver::new(crate::host::DELTA_WINDOW),
            dedup: EventDedup::default(),
            newest_seq: None,
            unacked: BTreeMap::new(),
            last_stamped: None,
            seen_own: false,
            seen_snapshot: false,
            second: BotSecond::default(),
            socket_before: [0; 4],
            predictor: None,
            started: Instant::now(),
            repeats_reconciled: 0,
            tick_reconciled: 0,
            ending: PilotEnding::Flying,
            asked: false,
            watches_sent: 0,
            nearest: None,
            drops: None,
        }
    }

    /// The time the host dropped since the first snapshot, flown on for
    /// ([`BotConfig::make_up_drops`]): at most `seconds` more.
    fn made_up(&self, seconds: Duration) -> Duration {
        match self.drops {
            Some((first, newest)) if self.config.make_up_drops => {
                (mercs_net::clock::TICK * newest.saturating_sub(first)).min(seconds)
            }
            _ => Duration::ZERO,
        }
    }

    fn fly(mut self) -> io::Result<BotReport> {
        let start = Instant::now();
        self.started = start;
        let seconds = Duration::from_secs_f64(self.config.seconds.max(0.0));
        let mut next_frame = start;
        let mut next_rtt = start;
        let mut next_second = start + Duration::from_secs(1);
        self.socket_before = self.client.socket_counters();
        'flying: while Instant::now() < start + seconds + self.made_up(seconds) {
            // Events as they arrive until the frame is due.
            loop {
                let now = Instant::now();
                if now >= next_frame {
                    break;
                }
                // As the host does: the channel's own wait is as coarse as
                // the system timer (15.6 ms on an idle Windows).
                match self.client.poll() {
                    Some(event) => {
                        if !self.on_event(event) {
                            break 'flying;
                        }
                    }
                    None => std::thread::sleep((next_frame - now).min(crate::host::NAP)),
                }
            }
            let now = Instant::now();
            next_frame += self.config.frame;
            if next_frame < now {
                next_frame = now + self.config.frame;
            }
            if now >= next_rtt {
                if let Some(stats) = self.client.stats() {
                    self.clock.observe_rtt(now, stats.rtt);
                    self.second.rtt_ms = stats.rtt.as_secs_f64() * 1000.0;
                }
                next_rtt = now + Duration::from_millis(100);
            }
            if !self.config.quiet.contains(&(now - start).as_secs_f64()) {
                self.send_inputs(now);
            }
            let flown = (now - start).as_secs_f64();
            while self.watches_sent < self.config.watch_at.len()
                && flown >= self.config.watch_at[self.watches_sent]
            {
                self.watches_sent += 1;
                self.client
                    .send_reliable(ClientReliable::Watch { forward: true }.encode());
            }
            if let Some(p) = self.predictor.as_mut() {
                // The frame's own Mech, a correction easing out.
                let pose = p.drawn(now);
                if self.config.record
                    && let (Some(tick), Some(r)) = (p.next_tick(), self.report.prediction.as_mut())
                {
                    r.drawn.push((tick, pose, p.mech().pitch_degrees));
                }
            }
            let drawn = self.interp.sample(now);
            if self.config.seek.is_some() {
                self.nearest = self.nearest_of(&drawn);
            }
            if drawn.iter().any(|d| d.how == Sampled::Extrapolated) {
                self.second.frames_extrapolated += 1;
            }
            if drawn.iter().any(|d| d.how == Sampled::Held) {
                self.second.frames_held += 1;
            }
            if self.config.record
                && let Some(r) = self.interp.render_tick(now)
            {
                self.report.drawn.push((r, drawn));
            }
            if now >= next_second {
                self.close_second((now - start).as_secs_f64());
                next_second += Duration::from_secs(1);
            }
        }
        self.report.flown = start.elapsed();
        self.report.watching = self.seen_snapshot && !self.seen_own;
        self.report.interp = self.interp.stats();
        if let (Some(p), Some(r)) = (&self.predictor, self.report.prediction.as_mut()) {
            r.stats = p.stats().clone();
        }
        let counters = self.client.socket_counters();
        self.report.bytes_up = counters[1];
        self.report.bytes_down = counters[3];
        self.client.disconnect("the bot's flight ended");
        Ok(self.report)
    }

    /// **The nearest other actor drawn** from its predicted Mech: metres,
    /// and degrees off the torso's facing, as the windowed client's
    /// `net_puppet::bearing` takes them. None without the prediction.
    fn nearest_of(&self, drawn: &[Drawn]) -> Option<(f32, f32, f32)> {
        let p = self.predictor.as_ref()?;
        let own = p.session().runtime.shot_source(p.pilot());
        let me = p.mech();
        let facing = me.heading_degrees + me.torso_articulation().yaw;
        drawn
            .iter()
            .filter(|d| d.id != own && self.config.hunt.is_none_or(|id| d.id == id))
            .map(|d| {
                let dx = d.pose.position[0] as f32 - me.position.x;
                let dz = d.pose.position[2] as f32 - me.position.z;
                let metres = dx.hypotenuse(dz) / 100.0;
                let off =
                    (dx.arctangent2(dz).to_degrees() - facing + 180.0).rem_euclid(360.0) - 180.0;
                let dy = d.pose.position[1] as f32 - me.position.y;
                (metres, off, dy.arctangent2(dx.hypotenuse(dz)).to_degrees())
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether to go on.
    fn on_event(&mut self, event: NetEvent) -> bool {
        let now = Instant::now();
        match event {
            NetEvent::Datagram { bytes, .. } => {
                match Snapshot::decode(&bytes, &mut self.receiver) {
                    Ok(s) => self.on_snapshot(now, s),
                    Err(_) => self.report.decode_errors += 1,
                }
            }
            NetEvent::Reliable { bytes, .. } => match ServerReliable::decode(&bytes) {
                Ok(ServerReliable::Refusal(r)) => self.report.refusal = Some(r),
                Ok(ServerReliable::Scores(board)) => {
                    // Whom the server no longer hears: their Mechs are
                    // passed through, in its sweeps and the prediction's.
                    if let Some(p) = self.predictor.as_mut() {
                        p.tell_silent(|slot| {
                            board.players.iter().any(|l| {
                                usize::from(l.slot) == slot && l.presence != Presence::Here
                            })
                        });
                    }
                    self.report.scores.push(board);
                }
                Ok(ServerReliable::Scenery(fallen)) => self.report.scenery.extend(fallen),
                // **A slot's design changed in the match** (protocol 30):
                // built into the prediction's copy as the server built it.
                Ok(ServerReliable::Design(d)) => {
                    if let (Some(predictor), Some(archive)) =
                        (self.predictor.as_mut(), self.config.predict.as_ref())
                    {
                        let durability = self
                            .report
                            .welcome
                            .as_ref()
                            .and_then(|w| MatchSettings::decode(&w.launch).ok())
                            .map_or(1.0, |s| s.rules().durability);
                        let session = predictor.session_mut();
                        let p = usize::from(d.slot);
                        if p < session.runtime.pilots.len() {
                            let seated = mercs_session::launch::seat_told_design(
                                &mut session.runtime,
                                archive,
                                p,
                                &d.mech,
                                durability,
                            );
                            if self.config.log {
                                println!("bot {}: slot {p}'s design: {seated:?}", self.config.name);
                            }
                        }
                        self.report.copy_mechs.push(copy_mechs(predictor.session()));
                    }
                    self.report.designs.push(d);
                }
                Ok(ServerReliable::Success(slot)) => {
                    if self.config.log {
                        println!("bot {}: slot {slot}'s success", self.config.name);
                    }
                    self.report.successes.push(slot);
                }
                Ok(ServerReliable::LanceOrder(order)) => {
                    if self.config.log {
                        println!("bot {}: told the lance order {order:?}", self.config.name);
                    }
                    self.report.lance_orders.push(order);
                }
                Ok(ServerReliable::MatchEnded(end)) => {
                    if self.config.log {
                        println!("bot {}: the match ended ({end:?})", self.config.name);
                    }
                    self.report.match_ended = Some(end);
                    return false;
                }
                _ => {}
            },
            NetEvent::Disconnected { reason, .. } => {
                self.report.ended = Some(reason);
                return false;
            }
            NetEvent::Connected { .. } => {}
        }
        true
    }

    fn on_snapshot(&mut self, now: Instant, s: Snapshot) {
        self.seen_snapshot = true;
        self.seen_own |= s.own.is_some();
        let drops = self.drops.get_or_insert((s.dropped, s.dropped));
        drops.1 = drops.1.max(s.dropped);
        self.clock.observe_snapshot(now, s.tick, s.dropped);
        self.interp.push(now, s.tick, s.dropped, &s.view);
        let fresh = self.dedup.fresh(&s.events);
        self.second.events += fresh.len() as u64;
        self.report.events += fresh.len() as u64;
        if self.config.record {
            self.report.delivered.extend(fresh.iter().copied());
        }
        self.second.snapshots += 1;
        self.report.snapshots += 1;
        if let Some(w) = &s.watched
            && self.report.watched.last().map(|(_, a)| *a) != Some(w.actor)
        {
            self.report.watched.push((s.tick, w.actor));
        }
        match self.newest_seq {
            Some(n) if s.seq > n => {
                let missed = u64::from(s.seq - n - 1);
                self.second.snapshots_missed += missed;
                self.report.snapshots_missed += missed;
                self.newest_seq = Some(s.seq);
            }
            Some(_) => {}
            None => self.newest_seq = Some(s.seq),
        }
        if let Some(n) = s.input_repeats {
            let n = u64::from(n);
            if n > self.report.repeated_at_server {
                self.second.repeated_at_server += n - self.report.repeated_at_server;
                self.report.repeated_at_server = n;
            }
        }
        if let Some(own) = &s.own
            && own.ending != self.ending
        {
            self.on_ending(now, s.tick, own.ending);
        }
        // The others where the snapshot has them, for the replay below and
        // the steps after (ADR 0136).
        if self.config.tell_others
            && let Some(p) = self.predictor.as_mut()
        {
            p.tell_others(s.tick, &s.view);
        }
        // **His weapon groups' modes** (protocol 30, item 32), compared
        // with the prediction's at the tick as its movement is.
        if let Some(own) = s.own.as_ref()
            && let Some(p) = self.predictor.as_mut()
        {
            p.tell_groups(s.tick, own.groups.clone());
        }
        if let Some(own) = s.own.as_ref()
            && let Some(motion) = own.motion
        {
            let damage = own.damage.clone();
            self.reconcile(now, s.tick, &motion, &damage);
        }
        if let Some(ack) = s.input_ack {
            self.second.server_holds_ahead = i64::from(ack) - i64::from(s.tick);
            // Acknowledged, or stepped already: no use sending again.
            self.unacked = self.unacked.split_off(&(ack + 1).max(s.tick));
        }
        if self.config.record {
            self.report.decoded.push(s);
        }
    }

    /// Its own ending changed at the snapshot of `tick`: counted, and at an
    /// offer of regeneration, asked for when [`BotConfig::regenerate`].
    fn on_ending(&mut self, now: Instant, tick: Tick, ending: PilotEnding) {
        let at = now.saturating_duration_since(self.started).as_secs_f64();
        if self.config.log {
            println!(
                "bot {}: {:?} -> {ending:?} at tick {tick} ({at:.2} s)",
                self.config.name, self.ending
            );
        }
        self.ending = ending;
        self.report.endings.push((at, tick, ending));
        if ending == PilotEnding::RegenerationOffered && self.config.regenerate {
            // The order goes with the next tick it stamps, to the server and
            // to the prediction alike (its own pilot watches as the
            // server's does, so it is seated again on the same tick).
            self.asked = true;
        }
    }

    /// The prediction against the server's movement state and damage at
    /// `tick`.
    fn reconcile(
        &mut self,
        now: Instant,
        tick: Tick,
        motion: &mercs_net::motion::OwnMotion,
        damage: &mercs_net::damage::OwnDamage,
    ) {
        let Some(p) = self.predictor.as_mut() else {
            return;
        };
        let repeats = self.report.repeated_at_server;
        match p.reconcile(tick, motion, Some(damage), now) {
            Reconciled::Agreed => self.second.agreed += 1,
            Reconciled::Corrected(correction) => {
                self.second.corrections += 1;
                let c = BotCorrection {
                    at: now.saturating_duration_since(self.started).as_secs_f64(),
                    correction,
                    repeats: repeats - self.repeats_reconciled,
                    since: self.tick_reconciled,
                };
                if self.config.log {
                    println!(
                        "bot {}: correction at tick {} ({:.2} s): {:.2} cm {:.3} deg at the tick, drawn {:.2} cm {:.3} deg ({}), {} ticks replayed, {} repeated since tick {}, fields {:?}",
                        self.config.name,
                        c.correction.tick,
                        c.at,
                        c.correction.at_tick_cm,
                        c.correction.at_tick_deg,
                        c.correction.size_cm,
                        c.correction.size_deg,
                        if c.correction.snapped {
                            "at once"
                        } else {
                            "eased"
                        },
                        c.correction.replayed,
                        c.repeats,
                        c.since,
                        c.correction.fields
                    );
                }
                if let Some(r) = self.report.prediction.as_mut() {
                    r.corrections.push(c);
                }
            }
            Reconciled::Wreck | Reconciled::Restarted | Reconciled::Stale => return,
        }
        self.repeats_reconciled = repeats;
        self.tick_reconciled = tick;
    }

    fn send_inputs(&mut self, now: Instant) {
        if !self.clock.is_synced() || (self.seen_snapshot && !self.seen_own) {
            // Not yet in time with the server, or watching: acknowledge
            // snapshots only.
            if let Some(seq) = self.newest_seq {
                let packet = InputPacket {
                    snapshot_ack: Some(seq),
                    newest_tick: 0,
                    inputs: Vec::new(),
                    view_lag: None,
                };
                self.client.send_datagram(packet.encode());
            }
            return;
        }
        let target = self.clock.input_tick_floor(now);
        let mut predict = Vec::new();
        let first = *self.report.first_input_tick.get_or_insert(target);
        let from = self.last_stamped.map_or(first, |l| l + 1);
        for t in from..=target {
            let ft = i64::from(t) - i64::from(first);
            let (mut actions, mut orders) = match &self.config.flight {
                Some(f) => (actions_at(f, ft), orders_at(f, ft)),
                None => (ActionState::default(), Vec::new()),
            };
            // `seek`: toward the nearest drawn, full turn beyond 20 degrees
            // (the windowed client's `seek_turn`), and on into it.
            if let (Some(throttle), Some((metres, off, elevation))) =
                (self.config.seek, self.nearest)
            {
                actions.turn = (off / 20.0).clamp(-1.0, 1.0);
                actions.throttle = throttle;
                actions.reverse = false;
                // A press every other tick: the trigger fires on its press.
                // The hunt tilts the torso at it: the tilt's request is
                // twice the elevation (the presented pitch is half the
                // ramp's), in the controller's full-scale range.
                if self.config.hunt.is_some() {
                    actions.torso_tilt = (elevation * 2.0
                        / mercs_app::controller::DEFAULT_TORSO_TILT_RANGE)
                        .clamp(-1.0, 1.0);
                }
                if self.config.hunt.is_some()
                    && off.abs() < HUNT_FIRE_DEGREES
                    && metres < HUNT_FIRE_METRES
                {
                    actions.fire_all = t % 2 == 0;
                }
            }
            if std::mem::take(&mut self.asked) {
                orders.push(SimInput::Regenerate);
                self.report.regenerations_asked.push(t);
            }
            let input = convert::input_of(&actions);
            self.unacked.insert(t, input);
            if self.config.record {
                self.report.sent.insert(t, input);
            }
            let orders: Vec<_> = orders.into_iter().filter_map(convert::order_of).collect();
            if self.predictor.is_some() {
                // What the server will step: the input and the orders as
                // they cross the wire, predicted once the packet is away.
                let given: Vec<SimInput> = orders
                    .iter()
                    .filter_map(|o| convert::sim_input_of(*o))
                    .collect();
                let mut predicted = convert::actions_of(&input);
                if self.config.predict_wrong.contains(&ft) {
                    predicted.turn = if predicted.turn == 1.0 { -1.0 } else { 1.0 };
                }
                predict.push((t, predicted, given));
            }
            for order in orders {
                self.client
                    .send_reliable(ClientReliable::Order { tick: t, order }.encode());
            }
            self.second.inputs_stamped += 1;
        }
        if target >= from {
            self.last_stamped = Some(target);
        }
        let Some(newest) = self.last_stamped else {
            return;
        };
        let inputs: Vec<InputState> = self
            .unacked
            .range(..=newest)
            .rev()
            .take(MAX_INPUTS_PER_PACKET)
            .map(|(_, i)| *i)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        // How far behind this input it draws the others (ADR 0135): its
        // frame's picture is sampled at `now`.
        let view_lag = self
            .interp
            .render_tick(now)
            .map(|seen| InputPacket::view_lag_of(newest, seen));
        if view_lag.is_some() {
            self.second.view_lag = view_lag;
        }
        let packet = InputPacket {
            snapshot_ack: self.newest_seq,
            newest_tick: newest,
            inputs,
            view_lag,
        };
        self.client.send_datagram(packet.encode());
        // The prediction after the input is away: a long step (the relief
        // built on demand) must not hold the input back.
        if let Some(p) = self.predictor.as_mut() {
            let started = Instant::now();
            for (t, actions, given) in &predict {
                p.step(*t, actions, given);
            }
            self.second.predict_ms += started.elapsed().as_secs_f64() * 1000.0;
        }
    }

    fn close_second(&mut self, at: f64) {
        let counters = self.client.socket_counters();
        self.second.at = at;
        self.second.bytes_up = counters[1] - self.socket_before[1];
        self.second.bytes_down = counters[3] - self.socket_before[3];
        self.socket_before = counters;
        self.second.interp_delay_ms = self.interp.delay().as_secs_f64() * 1000.0;
        self.second.lead_ms = self.clock.lead().as_secs_f64() * 1000.0;
        let s = self.second;
        if self.config.log {
            println!(
                "bot {}: {:4.0} s up {:.2} KB/s down {:.2} KB/s | snapshots {} missed {} events {} | inputs {} repeated at the server {} (server holds {} ticks ahead) | interp delay {:.0} ms frames extrapolated {} held {} | rtt {:.1} ms lead {:.1} ms{}{}",
                self.config.name,
                s.at,
                s.bytes_up as f64 / 1000.0,
                s.bytes_down as f64 / 1000.0,
                s.snapshots,
                s.snapshots_missed,
                s.events,
                s.inputs_stamped,
                s.repeated_at_server,
                s.server_holds_ahead,
                s.interp_delay_ms,
                s.frames_extrapolated,
                s.frames_held,
                s.rtt_ms,
                s.lead_ms,
                if self.seen_snapshot && !self.seen_own {
                    " | watching"
                } else {
                    ""
                },
                if self.predictor.is_some() {
                    format!(
                        " | predicted: agreed {} corrected {} in {:.1} ms{}",
                        s.agreed,
                        s.corrections,
                        s.predict_ms,
                        self.predictor
                            .as_ref()
                            .map_or_else(String::new, weapons_list)
                    )
                } else {
                    String::new()
                },
            );
        }
        self.report.seconds.push(s);
        self.second = BotSecond {
            rtt_ms: s.rtt_ms,
            ..BotSecond::default()
        };
    }
}

/// **The weapons list as the windowed client's HUD reads it** off the
/// predicted Mech (`mercs_app::hud::state_from_runtime`, as the client's
/// copy presents the prediction): each weapon's status, `RDY`, `FIRE`, the
/// recycle's seconds left or `DST`, with the match's tick and the Mech's
/// own clock, which a regeneration starts again. Pilot 0's alone (the HUD
/// reads pilot 0); empty for another.
fn weapons_list(p: &Predictor) -> String {
    let runtime = &p.session().runtime;
    if p.pilot() != 0 {
        return String::new();
    }
    let state = mercs_app::hud::state_from_runtime(
        runtime,
        None,
        &mercs_app::hud::HudSources {
            scene: "",
            actor_names: &[],
            actor_pilots: &[],
            player_chassis: "",
            statics: &[],
            objectives_shown: false,
            objective_tables: &[],
            radar_mode: 0,
            radar_range: 0.0,
            pane_modes: Default::default(),
            tracking: None,
            group_teams: &[],
        },
    );
    let figures: Vec<String> = state
        .weapons
        .iter()
        .filter(|w| w.present)
        .map(|w| match format!("{:?}", w.phase).as_str() {
            _ if w.destroyed => "DST".to_owned(),
            "Recycling" => format!("{:.1}", w.recycle_left_s),
            "Firing" => "FIRE".to_owned(),
            _ => "RDY".to_owned(),
        })
        .collect();
    format!(
        " | weapons list at tick {} (the Mech's clock {}): {}",
        runtime.tick,
        p.mech().ticks,
        figures.join(" ")
    )
}

/// The `q` quantile of `v` (sorted in place), 0 when empty.
fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// **A prediction's figures in a line**: the server states compared and
/// agreed, the corrections a minute, their size drawn (centimetres and
/// degrees, the median, 90th percentile and largest), how many were
/// eased, how long the eased ones took to agree again, and what the
/// prediction cost.
#[must_use]
pub fn prediction_summary(p: &PredictionReport, flown: Duration) -> String {
    let s = &p.stats;
    let n = p.corrections.len();
    let minutes = flown.as_secs_f64() / 60.0;
    let mut cm: Vec<f64> = p
        .corrections
        .iter()
        .map(|c| f64::from(c.correction.size_cm))
        .collect();
    let mut deg: Vec<f64> = p
        .corrections
        .iter()
        .map(|c| f64::from(c.correction.size_deg))
        .collect();
    let mut settle: Vec<f64> = s.settles.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    let eased = p
        .corrections
        .iter()
        .filter(|c| !c.correction.snapped)
        .count();
    let repeated = p.corrections.iter().filter(|c| c.repeats > 0).count();
    let replayed: u64 = p
        .corrections
        .iter()
        .map(|c| u64::from(c.correction.replayed))
        .sum();
    format!(
        "prediction: assembled in {:.2} s; {} server states compared, {} agreed exactly; {} corrections ({:.1} a minute; {} with a repeat heard), drawn cm p50 {:.2} p90 {:.2} max {:.2}, deg p50 {:.3} p90 {:.3} max {:.3}; {} eased, agreeing again in ms p50 {:.0} max {:.0}; {} replayed ticks a correction; {} steps at {:.1} us (longest {:.1} ms, {} relief tiles built), {} replayed at {:.1} us; {} restarts, {} stale",
        p.assembly.as_secs_f64(),
        s.compared,
        s.agreed,
        n,
        if minutes > 0.0 {
            n as f64 / minutes
        } else {
            0.0
        },
        repeated,
        quantile(&mut cm, 0.5),
        quantile(&mut cm, 0.9),
        quantile(&mut cm, 1.0),
        quantile(&mut deg, 0.5),
        quantile(&mut deg, 0.9),
        quantile(&mut deg, 1.0),
        eased,
        quantile(&mut settle, 0.5),
        quantile(&mut settle, 1.0),
        if n > 0 { replayed / n as u64 } else { 0 },
        s.steps,
        s.step_time.as_secs_f64() * 1e6 / s.steps.max(1) as f64,
        s.step_max.as_secs_f64() * 1e3,
        s.relief_tiles,
        s.replayed,
        s.replay_time.as_secs_f64() * 1e6 / s.replayed.max(1) as f64,
        s.restarts,
        s.stale,
    )
}
