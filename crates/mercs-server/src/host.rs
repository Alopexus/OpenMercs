//! **The match host**: one match's session stepped at the original's tick
//! on a thread of its own, every client's handshake, input and orders taken
//! in between, and each client's snapshot sent at the snapshot rate.
//!
//! - **The tick**: `mercs_app::SIMULATION_STEP_MICROSECONDS` (5,494 µs,
//!   182 a second), each step due at `start + n` ticks; a step late by more
//!   than a tick counts as an overrun, and a host more than
//!   [`MAX_BEHIND`] behind drops the time rather than racing to catch up.
//!   Between steps the thread waits on the transport's events (the
//!   transport keeps its own thread and async runtime); nothing here is
//!   async.
//! - **A client**: QUIC connects; its hello is checked against the
//!   [`HandshakeTerms`] (protocol, build, archive, name) and its identity
//!   proof against the connection's keying material; a refusal says
//!   [`RefuseReason::explain`]'s plain reason and the connection closes a
//!   second later. An accepted client is given a pilot slot while one is
//!   free, or else **watches** (no Mech, no private state: the first pilot's
//!   picture) while watcher places are free, or else is refused as full.
//!   Its ready is checked against the map and packages, and its snapshots
//!   begin. **A stranger's server** (ADR 0143): a hello must prove the
//!   host's password ([`HostConfig::password`]) and come from a key not in
//!   [`HostConfig::bans`]; the host's console ([`HostHandle::admin`]) kicks
//!   and bans by identity key and says the server's status.
//! - **Input**: a pilot's [`InputQueue`] (the late rule: the last input
//!   repeated with its one-shot presses cleared, a late press carried to the
//!   next tick), begun at the first input packet; until then the slot is
//!   idle. Orders are applied before the step of the tick they were given
//!   on, or before the next step when they arrive after it.
//! - **Snapshots**, at [`HostConfig::snapshot_hz`]: the runtime's picture
//!   once, each client's relevance, and [`snapshot_for`] per client, with
//!   the fire and impact events since the last snapshot taken into that
//!   client's [`EventResend`] (repeated until a snapshot carrying them is
//!   acknowledged; a snapshot carries the oldest that fit a datagram, the
//!   rest following). A snapshot's `input_ack` is **the newest tick whose
//!   input the server holds or stepped with the pilot's own input** (what
//!   a client stops resending), and its `input_repeats` how many ticks the
//!   server has stepped with the pilot's last input repeated.

use mercs_maths::Maths;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_net::audience::{Player, Relevance, Roster, snapshot_for};
use mercs_net::clock::{InputQueue, InputStats};
use mercs_net::delta::{ActorId, DeltaSender, View};
use mercs_net::discovery::{LanResponder, ResponderOptions, ServerInfo};
use mercs_net::identity::{ServerCert, password_proof, verify_proof};
use mercs_net::msg::{
    ChatRelay, ChatScope, ChatSend, ClientReliable, Event, EventResend, FireEvent, HandshakeTerms,
    ImpactEvent, InputPacket, InputState, LanceOrder, MAX_PLAYERS, MatchEnd, Order,
    PROTOCOL_VERSION, PilotEnding, Presence, Refusal, RefuseReason, ScoreBoard, ServerReliable,
    ServerWelcome, Slot, SlotDesign, Tick, ToldEvent, WatchedStatus, WelcomeSeat,
};
use mercs_net::transport::{ConnId, NetEvent, Server, TransportOptions};
use mercs_session::Session;
use mercs_session::flight_record::SimInput;

use crate::bans::{BanList, short_key};
use crate::convert;
use crate::listing::ListingNow;
use crate::score::Scorer;
use crate::status::{Person, ServerStatus, State};
use crate::world_view::{EventBody, Picture, WorldView};

/// **How often the host publishes its status** ([`HostHandle::status`]).
pub const PUBLISH_EVERY: Duration = Duration::from_millis(250);
/// One simulation tick.
pub const TICK: Duration = Duration::from_micros(mercs_app::SIMULATION_STEP_MICROSECONDS);

/// The longest the host or a bot sleeps between looks at its events.
pub const NAP: Duration = Duration::from_millis(1);

/// A host further behind its schedule than this drops the time.
pub const MAX_BEHIND: Duration = Duration::from_millis(250);

/// How far ahead of the next step a pilot's input is held (two seconds).
pub const MAX_INPUT_AHEAD: Tick = 364;

/// **A pilot gone silent**: the original's receive loop marks a remote
/// player silent when nothing has come from him for more than 910 units of
/// its network clock (`0x10020D25`), a counter its 182 Hz timer callback
/// steps, so 910 ticks, five seconds (`docs/behavior/netmech.md`,
/// *Transport and synchronisation*). The server counts the same ticks from
/// his connection's last packet.
pub const SILENT_AFTER: Tick = 910;

/// **A stalled pilot's input goes neutral** after his last own input has
/// been held this long (half a second): the late-input rule repeats held
/// keys to cover a lost packet or two ([`InputQueue`]), not a client that
/// has stopped, whose throttle and trigger would otherwise run on until
/// the connection's idle timeout. In the original a remote Mech that went
/// quiet stood at its last state on every other machine (the state
/// broadcast was not extrapolated); a Mech whose pilot is not heard stops
/// and holds its fire here. Ours, not the original's: the original had no
/// server stepping another player's Mech.
pub const STALL_HOLD: Tick = 91;

/// Snapshot datagrams larger than this are counted (a QUIC datagram on a
/// 1,280-byte path carries a little under 1,200). A snapshot carries no
/// more events than keep it within this ([`EventResend::encode_snapshot`]),
/// so one still over it is over without events.
pub const DATAGRAM_WARNING: usize = mercs_net::msg::SNAPSHOT_BUDGET;

/// The delta encoder's window of snapshots kept for baselines.
pub const DELTA_WINDOW: usize = 32;

/// The build both ends must run (the handshake's strict match): the
/// version and the commit (`mercs_net::BUILD`).
pub const BUILD: &str = mercs_net::BUILD;

/// The match host's settings.
pub struct HostConfig {
    /// Where the game listens: `127.0.0.1:0` in tests, UDP 47100 on a LAN
    /// server.
    pub bind: SocketAddr,
    pub transport: TransportOptions,
    /// The server's certificate, made when `None`.
    pub cert: Option<ServerCert>,
    /// Snapshots a second (the plan's 30, adjustable 20 to 60).
    pub snapshot_hz: f64,
    /// Places for clients who watch once the pilot slots are taken.
    pub watchers: usize,
    pub terms: HandshakeTerms,
    /// The welcome's map name (a MercNet map's id, `FRE2`, or the scene),
    /// launch and ruleset bytes.
    pub map: String,
    /// The map as LAN discovery lists it (a MercNet map's display name);
    /// empty: [`Self::map`].
    pub map_title: String,
    pub launch: Vec<u8>,
    pub ruleset: Vec<u8>,
    /// On a MercNet map, every seat the match was assembled with
    /// ([`ServerWelcome::seats`]); empty on a scene.
    pub seats: Vec<WelcomeSeat>,
    /// **The configuration each pilot slot flies** (`cat00std`), in slot
    /// order, for the Mech a hello asks for
    /// ([`mercs_net::msg::ClientHello::mech`], ADR 0141): a joiner is seated in a free slot that flies it. Empty: every
    /// joiner takes the next free slot.
    pub slot_mechs: Vec<String>,
    /// The server's name and rules preset, as discovery lists them.
    pub name: String,
    pub rules_name: String,
    /// Answer LAN discovery with these options.
    pub discovery: Option<ResponderOptions>,
    /// Stop after this long.
    pub run_for: Option<Duration>,
    /// **The host ends the match** this long after it starts
    /// (`MissionRuntime::end_match`; [`HostHandle::end_match`] at any time):
    /// the sequencer ends it two seconds later, every client is told
    /// ([`ServerReliable::MatchEnded`]) and the host stops a second after.
    pub end_after: Option<Duration>,
    /// Print a line of figures each second (UTF-8, standard output).
    pub log: bool,
    /// Keep the truth (every tick's actors, every input stepped, every
    /// snapshot sent) for the tests.
    pub record: bool,
    /// **Build the ground relief ahead of the Mechs** within this many
    /// world units of each, on a thread of its own ([`ReliefAhead`]), so
    /// the steps find the tiles built; `None`: the steps build them.
    pub relief_ahead: Option<f32>,
    /// **Send each pilot's movement state in full**, not against the
    /// acknowledged snapshot's (`DeltaSender::set_motion_delta`): the
    /// control for measuring what the baseline saves.
    pub motion_in_full: bool,
    /// **A self-test's kills** (`mercs-server --kill`): each actor named
    /// killed this long after the host starts, through its centre torso or
    /// (`true`) its head ([`WorldView::kill`]), so a run shows a death.
    pub kills: Vec<(ActorId, Duration, bool)>,
    /// **A self-test's weakened actors** (`mercs-server --weaken`): each
    /// actor named left with no armour and a sliver of structure this long
    /// after the host starts ([`WorldView::weaken`]), so the next shot
    /// kills it and the kill is scored to its shooter.
    pub weakens: Vec<(ActorId, Duration)>,
    /// **A self-test's felled goals** (`mercs-server --fell`, ADR 0142):
    /// each squad named has the statics its goal binds (the other squad's
    /// base) destroyed this long after the host starts, as hits destroy
    /// them and credited to nobody ([`WorldView::fell_goal`]), so a run
    /// shows a base fall and the match end with that squad the winner.
    pub fells: Vec<(u8, Duration)>,
    /// **A self-test's blows** (`mercs-server --strike`): each pilot's
    /// Mech named struck on a section (0 head .. 7 right leg) this long
    /// after the host starts, enough to empty it or its armour and as much
    /// again as given past it
    /// ([`WorldView::strike`]), so a run shows him hit and losing it.
    pub strikes: Vec<(ActorId, Duration, usize, Option<f32>)>,
    /// **A self-test's fires** (a test's lever; ADR 0122, part three's
    /// third amendment): each actor named has a flamer's fire set on his
    /// Mech this long after the host starts ([`WorldView::flame`]), riding
    /// it, sent to the clients as a flamer's impact.
    pub flames: Vec<(ActorId, Duration)>,
    /// **A leaver's slot kept for him** this long ([`DEFAULT_REJOIN_GRACE`]
    /// by default; zero: none): nobody else is seated in it meanwhile, his
    /// name is his, and his identity (the hello's key) rejoining takes it
    /// again, with his score, and his Mech as his leaving left it.
    pub rejoin_grace: Duration,
    /// **The most a remote pilot's direct-fire shots are rewound by**
    /// (lag compensation, ADR 0135; [`crate::rewind::DEFAULT_REWIND_CAP`]
    /// by default; zero: none, every shot meets the present).
    pub rewind_cap: Duration,
    /// **A connection that says no hello** this long after it connects is
    /// closed ([`DEFAULT_HELLO_TIMEOUT`]; ADR 0143): a stranger cannot hold
    /// a place by connecting and saying nothing.
    pub hello_timeout: Duration,
    /// **A welcomed client that says no ready** this long after its welcome
    /// is closed ([`DEFAULT_READY_TIMEOUT`]; the client builds the match
    /// before it says it).
    pub ready_timeout: Duration,
    /// **The server's password** (`--password`; ADR 0143): a hello that
    /// does not prove it is refused ([`RefuseReason::Password`]).
    pub password: Option<String>,
    /// **The banned identity keys** (`--bans`' file): a hello from one is
    /// refused ([`RefuseReason::Banned`]); the console's `ban` adds to it.
    pub bans: BanList,
    /// **A co-op mission** (ADR 0222 §8), `None` in every other game: each
    /// pilot's seat is the key's alone, a leaver's Mech stands to the end
    /// and is never destroyed for his leaving, the match ends when every
    /// pilot in play is down, and the finished session is given back
    /// ([`HostHandle::join_coop`]).
    pub coop: Option<CoopMatch>,
    /// **A joiner may fly his own Mechlab design** (`mercs-server
    /// --custom-designs`, protocol 30): the archive the server judges a
    /// design by and builds it from. `None`, the default: stock
    /// configurations only, as before, and a hello that carries a design is
    /// refused ([`RefuseReason::Design`]).
    pub custom_designs: Option<CustomDesigns>,
    /// **Clan Mechs and technology barred** (`mercs-server --no-clan`, ADR
    /// 0296): the archive a stock Mech's weapons are read from. `None`, the
    /// default: allowed, as every server before. Barred, a hello is refused
    /// ([`RefuseReason::Design`], in a sentence beginning
    /// [`crate::design::NO_CLAN`]) when the stock Mech it asks for has a
    /// Clan chassis or mounts a Clan weapon or ammunition, or when the
    /// design it carries does; the listing says so. The slots and the AI
    /// bots are the host's own Mechs, which `launch` keeps clear of it.
    pub no_clan: Option<Arc<mercs_shell::Archive>>,
}

/// **What a server that seats designs judges them by** (protocol 30): its
/// archive (with the active ADDONS' variants, as the client's lab holds
/// them) and the match's durability, which a seated Mech is built under.
#[derive(Clone)]
pub struct CustomDesigns {
    pub archive: Arc<mercs_shell::Archive>,
    pub durability: f32,
}

impl CustomDesigns {
    /// The server's own archive's judge, for a match flown under `ruleset`.
    pub fn new(bytes: Vec<u8>, ruleset: &mercs_campaign::ruleset::Ruleset) -> Result<Self, String> {
        let archive = mercs_shell::Archive::open(bytes).map_err(|e| format!("{e:?}"))?;
        Ok(Self {
            archive: Arc::new(archive),
            durability: mercs_session::rules::FlightRules::of(*ruleset).durability,
        })
    }
}

/// **A co-op mission as its host left it** ([`HostHandle::join_coop`]).
pub struct CoopFinished {
    pub session: Session,
    /// **Each pilot's Mech as it was destroyed** (or as he ejected), by
    /// pilot index, latched at that tick: a wreck goes on burning and taking
    /// hits, and the owner's rule recovers the Mech "in whatever state it
    /// was in when it was destroyed" (ADR 0222 §9).
    pub fallen: BTreeMap<usize, mercs_sim::mech::MechState>,
    /// The host ended the mission because no connected pilot still flew.
    pub all_down: bool,
}

/// **A co-op mission's seats** (ADR 0222 §8).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoopMatch {
    /// Each pilot's identity key, by pilot index: pilot 0 the commander's,
    /// then each person in the lance's order.
    pub keys: Vec<[u8; 32]>,
    /// **Whom the commander's lance orders reach**: each person's formation
    /// slot beside his pilot (the simulation's own orders reach only the AI
    /// places; a person is told, ADR 0222 §8).
    pub order_slots: Vec<(i32, usize)>,
}

/// **A command from the server's console** ([`HostHandle::admin`]; ADR
/// 0143), answered with the lines the console prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admin {
    /// The match, its time, and every connection: slot, name, role, key's
    /// short hash, ping.
    Status,
    /// Close a client's connection (`<name|slot|key>`); a pilot's slot is
    /// not kept for him and his Mech falls, as a leaver's past his grace.
    Kick(String),
    /// Kick him and ban his key (also a pilot whose slot is kept for him).
    Ban(String),
    /// Lift the bans of a name or a key's short hash.
    Unban(String),
    /// The bans.
    Bans,
}

/// How long a connection may wait before its hello.
pub const DEFAULT_HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a welcomed client may take to build the match and say ready.
pub const DEFAULT_READY_TIMEOUT: Duration = Duration::from_secs(90);
/// **The orders a pilot may have waiting** for their ticks; past it, and
/// for a tick past [`MAX_INPUT_AHEAD`], an order is dropped (ADR 0143).
pub const MAX_HELD_ORDERS: usize = 256;

/// **How long a leaver's slot is kept for him** by default: a minute, long
/// enough for a client that crashed or lost its link to start again. Ours:
/// the original had no joining after launch.
pub const DEFAULT_REJOIN_GRACE: Duration = Duration::from_secs(60);

impl HostConfig {
    /// A host on `bind` with the plan's defaults: 30 snapshots a second,
    /// seven watcher places, no discovery, no log, nothing recorded.
    #[must_use]
    pub fn new(bind: SocketAddr, terms: HandshakeTerms) -> Self {
        Self {
            bind,
            transport: TransportOptions::default(),
            cert: None,
            snapshot_hz: 30.0,
            watchers: 7,
            terms,
            map: String::new(),
            map_title: String::new(),
            launch: Vec::new(),
            ruleset: Vec::new(),
            seats: Vec::new(),
            slot_mechs: Vec::new(),
            name: "OpenMercs".to_owned(),
            rules_name: String::new(),
            discovery: None,
            run_for: None,
            end_after: None,
            log: false,
            record: false,
            relief_ahead: None,
            motion_in_full: false,
            kills: Vec::new(),
            weakens: Vec::new(),
            fells: Vec::new(),
            strikes: Vec::new(),
            flames: Vec::new(),
            rejoin_grace: DEFAULT_REJOIN_GRACE,
            rewind_cap: crate::rewind::DEFAULT_REWIND_CAP,
            hello_timeout: DEFAULT_HELLO_TIMEOUT,
            ready_timeout: DEFAULT_READY_TIMEOUT,
            password: None,
            bans: BanList::new(),
            coop: None,
            custom_designs: None,
            no_clan: None,
        }
    }
}

/// One second of the host's figures.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SecondStats {
    /// Seconds since the host started.
    pub at: f64,
    pub ticks: u64,
    /// Steps begun more than a tick after they were due.
    pub overruns: u64,
    /// Time dropped because the host fell [`MAX_BEHIND`] behind.
    pub dropped_ms: f64,
    pub step_mean_ms: f64,
    pub step_max_ms: f64,
    /// The share of the second the match's thread was not asleep: the
    /// steps, the snapshots, the clients' messages, in per cent of one
    /// thread. (Windows' own per-process CPU time samples at its 15.6 ms
    /// tick and misses most of a thread that wakes for a millisecond.)
    pub busy_percent: f64,
    pub pilots: usize,
    pub watchers: usize,
    /// UDP payload through the server's socket, both directions.
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub snapshots: u64,
    /// Inputs over every pilot this second (`InputQueue`'s figures).
    pub on_time: u64,
    pub repeated: u64,
    pub late: u64,
    /// Snapshots larger than [`DATAGRAM_WARNING`] (which QUIC may drop).
    pub oversize: u64,
    /// **Snapshots that left events for later** to keep within
    /// [`DATAGRAM_WARNING`]: a burst larger than a datagram, the rest
    /// following as the first are acknowledged.
    pub held_over: u64,
    /// Ground relief tiles the steps built this second, on demand as the
    /// Mechs walk: the step-stall line's known cause of a long step.
    pub relief_tiles: u64,
    /// Tiles the relief-ahead thread built this second
    /// ([`HostConfig::relief_ahead`]); those it put in while a step ran are
    /// in [`Self::relief_tiles`] too.
    pub relief_ahead: u64,
    /// **Shots met on an actor as their shooter saw it** this second (lag
    /// compensation, ADR 0135), and the largest view lag a pilot's input
    /// said, and the most the steps rewound by, ticks.
    pub rewound: u64,
    pub view_lag_max: u16,
    pub rewound_by_max: Tick,
}

/// What one client saw of the host, for the record.
#[derive(Debug, Clone, Default)]
pub struct ClientRecord {
    pub conn: u64,
    pub name: String,
    pub slot: Option<Slot>,
    /// The pilot slot, `None` for a watcher.
    pub pilot: Option<usize>,
    pub refused: Option<RefuseReason>,
    pub inputs: InputStats,
    pub snapshots: u64,
    pub bytes_sent: u64,
    pub orders: u64,
    pub orders_late: u64,
    /// Orders dropped: stamped too far ahead, or too many waiting.
    pub orders_dropped: u64,
    /// Closed for saying no hello, or no ready, in time.
    pub timed_out: bool,
}

/// One tick's truth, kept when [`HostConfig::record`].
#[derive(Debug, Clone, Default)]
pub struct TickTruth {
    /// The tick the state is at (after stepping the tick before it).
    pub tick: Tick,
    pub raw: BTreeMap<ActorId, [f64; 3]>,
    pub actors: View,
    /// Each pilot slot's locked target.
    pub locks: Vec<Option<ActorId>>,
}

/// A snapshot as the host sent it.
#[derive(Debug, Clone)]
pub struct SentSnapshot {
    pub conn: u64,
    pub seq: u32,
    pub tick: Tick,
    pub view: View,
    /// The Mech whose private state it carried, if any.
    pub own_of: Option<ActorId>,
    pub target_of: Option<ActorId>,
    pub bytes: usize,
}

/// What the host keeps for the tests.
#[derive(Debug, Clone, Default)]
pub struct Truth {
    /// Each tick's actors at the moment a snapshot could be taken.
    pub ticks: BTreeMap<Tick, TickTruth>,
    /// Each pilot's stepped inputs: tick, the input, whether repeated.
    pub stepped: BTreeMap<usize, Vec<(Tick, InputState, bool)>>,
    /// Each pilot's view lag as the step of each tick took it, and the
    /// ticks the step rewound his shots by (ADR 0135).
    pub view_lags: BTreeMap<usize, Vec<(Tick, u16, Tick)>>,
    pub sent: Vec<SentSnapshot>,
    /// Every actor's position at every tick (after stepping the tick
    /// before it).
    pub positions: BTreeMap<Tick, BTreeMap<ActorId, [f64; 3]>>,
    /// **Every fire set on a Mech** at every tick it burns (after
    /// stepping the tick before it; [`crate::world_view::FireTruth`]).
    pub fires: BTreeMap<Tick, Vec<crate::world_view::FireTruth>>,
    /// **The heat each pilot's blows carried** at every tick any did, in
    /// slot order ([`WorldView::heat_taken`]).
    pub heat_taken: BTreeMap<Tick, Vec<f32>>,
    /// Every event the steps made, numbered.
    pub events: Vec<Event>,
    /// Every actor id that was ever a pilot's Mech, in slot order (every
    /// slot's Mech stands in the first picture).
    pub pilot_mechs: Vec<ActorId>,
    /// Each pilot's own ending as it changed: the tick the state is at,
    /// and the ending (every pilot flies at the start).
    pub endings: BTreeMap<usize, Vec<(Tick, PilotEnding)>>,
}

/// The host's figures and record when it ends.
#[derive(Debug, Clone, Default)]
pub struct HostReport {
    pub seconds: Vec<SecondStats>,
    /// Shots met on an actor as their shooter saw it, in all (ADR 0135).
    pub rewound: u64,
    pub clients: Vec<ClientRecord>,
    pub ticks: u64,
    pub overruns: u64,
    pub truth: Option<Truth>,
    /// How the match ended, if it did, and at which tick.
    pub ended: Option<(MatchEnd, Tick)>,
    /// The match's scores as last sent ([`ServerReliable::Scores`]).
    pub scores: ScoreBoard,
    /// **Each pilot marked silent or heard again**, in order.
    pub silences: Vec<Silence>,
    /// **Each pilot who left the match**: the pilot, the tick, and whether
    /// his Mech is destroyed for it (not once the match's end is latched).
    pub departures: Vec<(usize, Tick, bool)>,
    /// **Each pilot who rejoined his kept slot**: the pilot and the tick.
    pub rejoins: Vec<(usize, Tick)>,
    /// **Each kept slot's grace run out** (ADR 0127): the pilot, the tick,
    /// and whether his standing Mech is destroyed for it (not once the
    /// match's end is latched).
    pub expiries: Vec<(usize, Tick, bool)>,
    /// **Each newcomer seated afresh** in a slot whose pilot left for good
    /// (ADR 0127, `WorldView::seat_newcomer`): the pilot and the tick.
    pub fresh_seats: Vec<(usize, Tick)>,
    /// **Each pilot seated, with the Mech he asked for** (ADR 0141), in
    /// order of joining.
    pub seated_mechs: Vec<SeatedMech>,
    /// **Each design seated** (protocol 30), in order: the pilot, the
    /// design's name, its base configuration, and the Mech record the server
    /// derived and told every client.
    pub seated_designs: Vec<(usize, String, String, Vec<u8>)>,
    /// **Each hello's design refused** (protocol 30): the lab's words; and
    /// each Mech or design a server barring Clan technology refused (ADR
    /// 0296), in its sentence.
    pub refused_designs: Vec<String>,
}

/// A pilot seated at his hello, the Mech he asked for and his slot's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatedMech {
    pub pilot: usize,
    /// [`mercs_net::msg::ClientHello::mech`], trimmed; empty: no choice.
    pub asked: String,
    /// The slot's configuration ([`HostConfig::slot_mechs`]); `None` where
    /// the server was not told it.
    pub flies: Option<String>,
}

/// Whether configuration `flies` is the Mech `asked` names: the same
/// configuration, ignoring case.
#[must_use]
pub fn same_mech(flies: &str, asked: &str) -> bool {
    flies.trim().eq_ignore_ascii_case(asked.trim())
}

/// **The free pilot slot a joiner asking for `mech` takes** (ADR 0141):
/// the first of `free` whose configuration is `mech`, else the first whose
/// chassis is its chassis (a configuration's first three letters,
/// `match_settings`'s rule), else the first free; `None` with none free.
/// `slot_mechs` is each slot's configuration. An ask for a configuration
/// that is no Mech a player may fly (ADR 0298) is no ask: the first free
/// slot, as a code the server does not offer, and never a refusal.
#[must_use]
pub fn mech_slot(slot_mechs: &[String], free: &[usize], mech: &str) -> Option<usize> {
    let mech = Some(mech.trim())
        .filter(|m| crate::a_player_may_fly(m))
        .unwrap_or_default();
    let flies = |p: usize| slot_mechs.get(p).map(String::as_str);
    let chassis = |c: &str| c.get(..3).map(str::to_ascii_lowercase);
    (!mech.is_empty())
        .then(|| {
            free.iter()
                .copied()
                .find(|&p| flies(p).is_some_and(|f| same_mech(f, mech)))
                .or_else(|| {
                    let wanted = chassis(mech)?;
                    free.iter()
                        .copied()
                        .find(|&p| flies(p).and_then(chassis).is_some_and(|c| c == wanted))
                })
        })
        .flatten()
        .or_else(|| free.first().copied())
}

/// A pilot marked silent or heard again ([`SILENT_AFTER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Silence {
    pub pilot: usize,
    pub tick: Tick,
    /// Silent from `tick`, or heard again.
    pub silent: bool,
    /// Whether the simulation's bits were written
    /// (`MissionRuntime::set_pilot_silent`).
    pub written: bool,
}

/// The local commander's two HUD lists read the presentation mission, which
/// never steps. Supply only its player's rows from the running host. This
/// handle lives for one launch and never enters a snapshot or a save.
#[derive(Clone, Default)]
pub struct CoopObjectives(Arc<Mutex<Option<PlayerObjectives>>>);

struct PlayerObjectives {
    group: i32,
    star: mercs_sim::mission::StarState,
    records: Vec<mercs_sim::mission::ObjectiveState>,
}

impl CoopObjectives {
    fn publish(&self, mission: &mercs_sim::mission::MissionState) {
        let Some(i) = mission.player_star() else {
            return;
        };
        // Never stall the simulation for a frame. The next tick publishes
        // the complete current list, including hidden and reactivated rows.
        if let Ok(mut latest) = self.0.try_lock() {
            let rows = latest.get_or_insert_with(|| PlayerObjectives {
                group: mission.spec.stars[i].group_index,
                star: mission.stars[i],
                records: Vec::new(),
            });
            rows.group = mission.spec.stars[i].group_index;
            rows.star = mission.stars[i];
            rows.records.clone_from(&mission.objectives[i]);
        }
    }

    /// Refresh only the display copy. Keep the original record order so
    /// toggling visibility never changes which description owns a status.
    pub fn present(&self, copy: &mut mercs_sim::mission::MissionState) {
        let Some(i) = copy.player_star() else { return };
        if let Ok(latest) = self.0.try_lock()
            && let Some(rows) = latest.as_ref()
            && rows.group == copy.spec.stars[i].group_index
            && rows.records.len() == copy.objectives[i].len()
        {
            copy.stars[i] = rows.star;
            copy.objectives[i].copy_from_slice(&rows.records);
        }
    }
}

/// A running host.
pub struct HostHandle {
    objectives: Option<CoopObjectives>,
    thread: Option<JoinHandle<HostReport>>,
    /// A co-op mission as it finished, once the host has stopped.
    finished_session: Arc<Mutex<Option<CoopFinished>>>,
    stop: Arc<AtomicBool>,
    end: Arc<AtomicBool>,
    live: Arc<Mutex<SecondStats>>,
    published: Arc<Mutex<ServerStatus>>,
    /// The master's listing, as its thread last set it (ADR 0157).
    listing: Arc<Mutex<ListingNow>>,
    local_addr: SocketAddr,
    join_at: Vec<SocketAddr>,
    fingerprint: [u8; 32],
    admin: mpsc::Sender<(Admin, mpsc::Sender<Vec<String>>)>,
    /// The game port beside quinn (ADR 0160).
    side: mercs_net::transport::SidePort,
}

impl HostHandle {
    /// Local HUD feed scoped to this co-op mission.
    #[must_use]
    pub fn coop_objectives(&self) -> Option<CoopObjectives> {
        self.objectives.clone()
    }

    /// **A console command**, carried out on the match's thread at its
    /// next turn; the lines to print (none when the host has stopped).
    pub fn admin(&self, command: Admin) -> Vec<String> {
        let (tx, rx) = mpsc::channel();
        if self.admin.send((command, tx)).is_err() {
            return Vec::new();
        }
        rx.recv_timeout(Duration::from_secs(10)).unwrap_or_default()
    }

    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// **This machine's addresses a friend joins at** (ADR 0291,
    /// `crate::addresses::join_at`), found once at the start: the address
    /// bound when it is one, this machine's adapters' when it is every one.
    #[must_use]
    pub fn join_at(&self) -> &[SocketAddr] {
        &self.join_at
    }

    /// The certificate's SHA-256, which clients pin.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint
    }

    /// **The game port beside quinn** (ADR 0160): the listing's STUN
    /// queries and hole punches leave from it.
    #[must_use]
    pub fn side(&self) -> mercs_net::transport::SidePort {
        self.side.clone()
    }

    /// The last whole second's figures.
    #[must_use]
    pub fn last_second(&self) -> SecondStats {
        *self.live.lock().expect("the host's figures")
    }

    /// **The server's status** as the host last published it (ADR 0154):
    /// four times a second, and after each console command; the master's
    /// listing as of now (ADR 0157).
    #[must_use]
    pub fn status(&self) -> ServerStatus {
        self.watch().status()
    }

    /// **What another thread reads and does**: the status, the stop, the
    /// listing's state (the master's listing thread, ADR 0157).
    #[must_use]
    pub fn watch(&self) -> HostWatch {
        HostWatch {
            published: self.published.clone(),
            stop: self.stop.clone(),
            listing: self.listing.clone(),
        }
    }

    /// **End the match** (`MissionRuntime::end_match`): the sequencer ends
    /// it two seconds later, every client is told, and the host stops a
    /// second after ([`HostConfig::end_after`]).
    pub fn end_match(&self) {
        self.end.store(true, Ordering::Relaxed);
    }

    /// Ask the host to stop at its next tick.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Whether the host's thread has ended.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stop and wait for the host's report.
    pub fn join(mut self) -> HostReport {
        self.stop();
        self.thread
            .take()
            .and_then(|t| t.join().ok())
            .unwrap_or_default()
    }

    /// **A co-op mission's end** ([`HostConfig::coop`]): the host's report
    /// and the finished mission, waiting for the host to stop by itself
    /// (the match's end) rather than stopping it.
    pub fn join_coop(mut self) -> (HostReport, Option<CoopFinished>) {
        let report = self
            .thread
            .take()
            .and_then(|t| t.join().ok())
            .unwrap_or_default();
        let session = self
            .finished_session
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        (report, session)
    }
}

/// **A running host as another thread sees it** ([`HostHandle::watch`]).
#[derive(Clone)]
pub struct HostWatch {
    published: Arc<Mutex<ServerStatus>>,
    stop: Arc<AtomicBool>,
    listing: Arc<Mutex<ListingNow>>,
}

impl HostWatch {
    /// [`HostHandle::status`].
    #[must_use]
    pub fn status(&self) -> ServerStatus {
        let mut status = self
            .published
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let listing = self
            .listing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        status.listing = listing.as_of(Instant::now());
        status.reach.clone_from(&listing.reach);
        drop(listing);
        status
    }

    /// [`HostHandle::stop`].
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Whether the host has been asked to stop (`quit`, its end, a
    /// [`Self::stop`]).
    #[must_use]
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Where the listing's thread keeps its state.
    #[must_use]
    pub fn listing(&self) -> Arc<Mutex<ListingNow>> {
        self.listing.clone()
    }
}

impl Drop for HostHandle {
    fn drop(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// **Start a host** over `session`, listening at `config.bind`.
pub fn start(config: HostConfig, session: Session) -> io::Result<HostHandle> {
    let cert = match &config.cert {
        Some(c) => ServerCert {
            cert_der: c.cert_der.clone(),
            key_der: c.key_der.clone(),
        },
        None => ServerCert::generate()?,
    };
    let server = Server::bind(config.bind, &cert, config.transport)?;
    let side = server.side();
    let local_addr = server.local_addr();
    // Where friends join (ADR 0291): found once, here; for a game bound to
    // one address (every test's loopback) nothing is opened to find it.
    let join_at = crate::addresses::join_at(local_addr);
    let fingerprint = server.fingerprint();
    let stop = Arc::new(AtomicBool::new(false));
    let end = Arc::new(AtomicBool::new(false));
    let live = Arc::new(Mutex::new(SecondStats::default()));
    let published = Arc::new(Mutex::new(ServerStatus::default()));
    let listing: Arc<Mutex<ListingNow>> = Arc::default();
    let finished_session: Arc<Mutex<Option<CoopFinished>>> = Arc::default();
    let objectives = config.coop.as_ref().map(|_| CoopObjectives::default());
    let (admin, admin_rx) = mpsc::channel();
    let responder = match config.discovery {
        Some(options) => Some(LanResponder::start(
            options,
            ServerInfo {
                name: config.name.clone(),
                map: if config.map_title.is_empty() {
                    config.map.clone()
                } else {
                    config.map_title.clone()
                },
                // The shell's mode byte: bit 1 a team game (ADR 0142).
                mode: if WorldView::new().team_game(&session) {
                    2
                } else {
                    0
                },
                players: 0,
                slots: u8::try_from(WorldView::new().pilot_slots(&session).min(MAX_PLAYERS))
                    .unwrap_or(u8::MAX),
                rules: config.rules_name.clone(),
                protocol: PROTOCOL_VERSION,
                build: config.terms.build.clone(),
                game_port: local_addr.port(),
                fingerprint,
                custom_designs: config.custom_designs.is_some(),
                no_clan: config.no_clan.is_some(),
                ..ServerInfo::default()
            }
            // Where the game plays: a reply names it (ADR 0141, the
            // owner's LAN list).
            .bound_at(local_addr.ip()),
        )?),
        None => None,
    };
    let thread = {
        let stop = stop.clone();
        let end = end.clone();
        let live = live.clone();
        let published = published.clone();
        let listing = listing.clone();
        let finished_session = finished_session.clone();
        let objectives = objectives.clone();
        let join_at = join_at.clone();
        std::thread::Builder::new()
            .name("mercs-server match".into())
            .spawn(move || {
                // The levers sealed for the match's life, as for its
                // assembly: nothing in this process's environment reaches
                // the simulation every player shares.
                let _seal = mercs_session::levers::Seal::new();
                let mut host = Host::new(config, session, server, responder, stop, live);
                host.admin = Some(admin_rx);
                host.published = published;
                host.listing = listing;
                host.finished_session = finished_session;
                host.join_at = join_at;
                host.run(&end, objectives.as_ref())
            })?
    };
    Ok(HostHandle {
        objectives,
        thread: Some(thread),
        finished_session,
        stop,
        end,
        live,
        published,
        listing,
        local_addr,
        join_at,
        fingerprint,
        admin,
        side,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Hello,
    Ready,
    InGame,
    /// Refused; closing at the instant.
    Closing(Instant),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Pilot(usize),
    Watcher,
}

struct Remote {
    conn: ConnId,
    phase: Phase,
    chat_due: Instant,
    keying_material: [u8; 32],
    name: String,
    public_key: [u8; 32],
    slot: Slot,
    role: Role,
    /// Begun at the first input packet.
    queue: Option<InputQueue>,
    /// The newest tick stepped with this pilot's own input.
    last_own: Option<Tick>,
    orders: BTreeMap<Tick, Vec<SimInput>>,
    delta: DeltaSender,
    resend: EventResend,
    seq: u32,
    record: ClientRecord,
    counted: InputStats,
    /// The tick at which a packet of his last arrived (or he joined):
    /// what [`SILENT_AFTER`] counts from.
    heard: Tick,
    /// He is marked silent ([`WorldView::set_silent`]).
    silent: bool,
    /// When he connected, or was welcomed: what the hello's and the
    /// ready's timeouts count from.
    since: Instant,
    /// When the connection opened (the status's time connected).
    connected: Instant,
    /// **The pilot a downed co-op pilot asked to watch** (ADR 0222 §8);
    /// `None`: the commander, or the next player alive.
    watching: Option<usize>,
}

impl Remote {
    fn input_ack(&self) -> Option<Tick> {
        let queue = self.queue.as_ref()?;
        let held = queue.newest_received()?;
        // Held inputs are for the next step or later; with none held the
        // newest the pilot's own input stepped is the answer.
        if held >= queue.next_tick() {
            Some(held)
        } else {
            self.last_own
        }
    }
}

struct Host {
    config: HostConfig,
    session: Session,
    world: WorldView,
    server: Server,
    responder: Option<LanResponder>,
    stop: Arc<AtomicBool>,
    live: Arc<Mutex<SecondStats>>,
    remotes: BTreeMap<ConnId, Remote>,
    pilot_slots: usize,
    /// Events since the last snapshot, numbered.
    fresh: Vec<Event>,
    /// The squads' goals as last said ([`Self::success`]).
    team_outcomes: Vec<(u8, mercs_sim::mission::Status)>,
    /// Whether the match's success has been sent (`SU`, once).
    success_sent: bool,
    next_event: u32,
    report: HostReport,
    second: SecondStats,
    step_total: Duration,
    slept: Duration,
    socket_before: [u64; 4],
    finished: Vec<ClientRecord>,
    second_began: Instant,
    ahead: Option<ReliefAhead>,
    /// The ticks dropped in all (`mercs_net::msg::Snapshot::dropped`).
    dropped_ticks: u32,
    /// The match's score: what the clients are sent, what the console says.
    scorer: Scorer,
    /// **Leavers' Mechs** to destroy, with no attacker, until they are.
    leavers: Vec<usize>,
    /// **Pilot slots kept for the identities that left them**
    /// ([`HostConfig::rejoin_grace`]), by pilot.
    kept: BTreeMap<usize, Kept>,
    // Latest order per reserved co-op pilot, never per connection. The
    // authenticated crew-to-seat mapping remains fixed through reconnects.
    waiting_orders: BTreeMap<usize, Vec<u8>>,
    /// **Pilot slots whose pilot left for good** (ADR 0127): his entry
    /// closed, his Mech destroyed; the next pilot to take one is seated
    /// afresh.
    vacated: BTreeSet<usize>,
    /// **Each pilot slot's Mech record, where a design was seated in it**
    /// (protocol 30): what the welcome and [`ServerReliable::Design`] tell.
    slot_designs: BTreeMap<usize, (Vec<u8>, Option<mercs_net::msg::SlotLivery>)>,
    /// **Every actor as shots met it, for the rewind** (ADR 0135).
    history: crate::rewind::ShotHistory,
    /// What the transport's limits had done at the last second's line.
    limited: mercs_net::limits::LimitStats,
    /// The console's commands ([`HostHandle::admin`]).
    admin: Option<mpsc::Receiver<(Admin, mpsc::Sender<Vec<String>>)>>,
    /// **The status the host publishes** ([`HostHandle::status`]).
    published: Arc<Mutex<ServerStatus>>,
    /// Where a co-op mission's session goes at the end ([`HostConfig::coop`]).
    finished_session: Arc<Mutex<Option<CoopFinished>>>,
    /// A co-op mission has had a pilot in play (its end waits for one).
    coop_flown: bool,
    /// [`CoopFinished::all_down`].
    ended_all_down: bool,
    /// A co-op mission's pilots' Mechs latched as each fell.
    fallen: BTreeMap<usize, mercs_sim::mech::MechState>,
    started: Instant,
    /// Connections completed since the start
    /// ([`ServerStatus::connections`]).
    connections: u64,
    /// The master's listing, which its own thread sets (ADR 0157).
    listing: Arc<Mutex<ListingNow>>,
    /// This machine's addresses a friend joins at ([`HostHandle::join_at`]).
    join_at: Vec<SocketAddr>,
}

/// Whom a console command names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Named {
    Remote(ConnId),
    Kept(usize),
}

/// A pilot slot kept for the identity that left it.
struct Kept {
    public_key: [u8; 32],
    name: String,
    /// The tick past which it is free.
    until: Tick,
}

impl Host {
    fn new(
        config: HostConfig,
        session: Session,
        server: Server,
        responder: Option<LanResponder>,
        stop: Arc<AtomicBool>,
        live: Arc<Mutex<SecondStats>>,
    ) -> Self {
        let world = WorldView::new();
        let config_rewind_cap = config.rewind_cap;
        // A roster holds MAX_PLAYERS; a pilot past them stays idle.
        let pilot_slots = world.pilot_slots(&session).min(MAX_PLAYERS);
        let ai_bots = session.runtime.bots.len();
        let record = config.record;
        let ahead = config.relief_ahead.and_then(|radius| {
            let field = crate::world_view::relief_field(&session)?;
            let mut ahead = ReliefAhead::start(field, radius);
            ahead.follow(crate::world_view::mech_centres(&session));
            Some(ahead)
        });
        Self {
            config,
            session,
            world,
            server,
            responder,
            stop,
            live,
            remotes: BTreeMap::new(),
            pilot_slots,
            fresh: Vec::new(),
            team_outcomes: Vec::new(),
            success_sent: false,
            next_event: 1,
            report: HostReport {
                truth: record.then(Truth::default),
                ..HostReport::default()
            },
            second: SecondStats::default(),
            step_total: Duration::ZERO,
            slept: Duration::ZERO,
            socket_before: [0; 4],
            finished: Vec::new(),
            second_began: Instant::now(),
            ahead,
            dropped_ticks: 0,
            // The AI bots after the pilots (ADR 0269), none by default.
            scorer: Scorer::with_bots(pilot_slots, ai_bots),
            leavers: Vec::new(),
            kept: BTreeMap::new(),
            waiting_orders: BTreeMap::new(),
            vacated: BTreeSet::new(),
            slot_designs: BTreeMap::new(),
            history: crate::rewind::ShotHistory::new(config_rewind_cap, TICK),
            limited: mercs_net::limits::LimitStats::default(),
            admin: None,
            published: Arc::default(),
            finished_session: Arc::default(),
            coop_flown: false,
            ended_all_down: false,
            fallen: BTreeMap::new(),
            started: Instant::now(),
            connections: 0,
            listing: Arc::default(),
            join_at: Vec::new(),
        }
    }

    fn run(mut self, end: &AtomicBool, objectives: Option<&CoopObjectives>) -> HostReport {
        let start = Instant::now();
        // The host's end asked of the simulation, and the instant the host
        // stops once the match is over and every client told.
        let mut end_asked = false;
        let mut closing: Option<Instant> = None;
        let mut endings = self.world.endings(&self.session);
        let mut stepped: u32 = 0;
        // Ticks are due from `origin`; dropping time moves it.
        let mut origin = start;
        let snapshot_every =
            Duration::from_secs_f64(1.0 / self.config.snapshot_hz.clamp(1.0, 182.0));
        let mut next_snapshot = start;
        let mut next_second = start + Duration::from_secs(1);
        let mut next_publish = start;
        self.socket_before = self.server.socket_counters();
        self.second_began = start;
        self.update_listing();
        if self.config.log {
            // Each pilot slot's actor id, what `--kill` and `--weaken` name.
            let ids: Vec<String> = (self.world.tally(&self.session).sources.iter())
                .take(self.pilot_slots)
                .enumerate()
                .map(|(p, id)| format!("{p}: {id}"))
                .collect();
            crate::say!("server: the pilots' actor ids: {}", ids.join(", "));
        }
        loop {
            if self.serve_admin() || Instant::now() >= next_publish {
                self.publish();
                next_publish = Instant::now() + PUBLISH_EVERY;
            }
            if self.stop.load(Ordering::Relaxed)
                || self.config.run_for.is_some_and(|d| start.elapsed() >= d)
            {
                break;
            }
            if let Some(at) = closing {
                // Over: the clients' last messages, then stop.
                while let Some(event) = self.server.poll() {
                    self.on_event(event);
                }
                if Instant::now() >= at {
                    break;
                }
                std::thread::sleep(NAP);
                continue;
            }
            if !end_asked
                && (end.load(Ordering::Relaxed)
                    || self.config.end_after.is_some_and(|d| start.elapsed() >= d))
            {
                end_asked = true;
                self.world.end_match(&mut self.session);
                if self.config.log {
                    crate::say!(
                        "server: the host ends the match at tick {}",
                        self.world.tick(&self.session)
                    );
                }
            }
            let due = origin + TICK * stepped;
            let now = Instant::now();
            if now < due {
                // Events as they come, and a sleep of at most a
                // millisecond: the transport's channel waits at the
                // system timer's resolution (15.6 ms on an idle Windows,
                // which made the R2 step in bursts), the thread's sleep on
                // a high-resolution timer.
                while let Some(event) = self.server.poll() {
                    self.on_event(event);
                }
                let nap = Instant::now();
                std::thread::sleep(due.saturating_duration_since(nap).min(NAP));
                self.slept += nap.elapsed();
                continue;
            }
            // Drain whatever is waiting before the step.
            while let Some(event) = self.server.poll() {
                self.on_event(event);
            }
            let late = now - due;
            if late > MAX_BEHIND {
                let dropped = late - TICK;
                origin += dropped;
                self.dropped_ticks = self
                    .dropped_ticks
                    .saturating_add((dropped.as_secs_f64() / TICK.as_secs_f64()).round() as u32);
                self.second.dropped_ms += dropped.as_secs_f64() * 1000.0;
            }
            if late > TICK {
                self.second.overruns += 1;
                self.report.overruns += 1;
            }
            self.step();
            if let Some(feed) = objectives {
                feed.publish(&self.session.runtime.mission);
            }
            stepped += 1;
            let now_endings = self.world.endings(&self.session);
            if now_endings != endings {
                let tick = self.world.tick(&self.session);
                for (p, (was, is)) in endings.iter().zip(&now_endings).enumerate() {
                    if was == is {
                        continue;
                    }
                    if self.config.log {
                        crate::say!("server: pilot {p} {was:?} -> {is:?} at tick {tick}");
                    }
                    if let Some(truth) = self.report.truth.as_mut() {
                        truth.endings.entry(p).or_default().push((tick, *is));
                    }
                }
                endings = now_endings;
            }
            self.score();
            self.scenery();
            self.success();
            self.latch_fallen();
            if !end_asked && self.coop_all_down() {
                end_asked = true;
                self.ended_all_down = true;
                self.world.end_match(&mut self.session);
                if self.config.log {
                    crate::say!(
                        "server: every co-op pilot in play is down at tick {}: the mission ends",
                        self.world.tick(&self.session)
                    );
                }
            }
            if let Some(reason) = self.world.ended(&self.session) {
                let tick = self.world.tick(&self.session);
                self.report.ended = Some((reason, tick));
                // Each pilot who left and is not back left early (ADR
                // 0127): his entry closed, so the end's board says so,
                // sent before the end on the ordered stream.
                let leavers = self.scorer.close_leavers();
                if !leavers.is_empty() {
                    if self.config.log {
                        for &p in &leavers {
                            crate::say!(
                                "server: slot {p}'s pilot left early: their entry closed for the end's report"
                            );
                        }
                    }
                    self.send_scores(None);
                }
                let message = ServerReliable::MatchEnded(reason).encode();
                for r in self.remotes.values() {
                    if matches!(r.phase, Phase::Ready | Phase::InGame) {
                        self.server.send_reliable(r.conn, message.clone());
                    }
                }
                if self.config.log {
                    crate::say!("server: the match ended ({reason:?}) at tick {tick}");
                    if let MatchEnd::Won(team) = reason {
                        crate::say!(
                            "server: squad {} wins: its goals succeeded",
                            match team {
                                0 => "A".to_owned(),
                                1 => "B".to_owned(),
                                n => n.to_string(),
                            }
                        );
                    }
                    crate::say!("{}", self.scorer.final_line());
                }
                // A second for the message to arrive before the connections
                // close.
                closing = Some(Instant::now() + Duration::from_secs(1));
                continue;
            }
            let now = Instant::now();
            if now >= next_snapshot {
                self.snapshots();
                next_snapshot += snapshot_every;
                if next_snapshot < now {
                    next_snapshot = now + snapshot_every;
                }
            }
            if now >= next_second {
                self.close_second(start, now);
                next_second += Duration::from_secs(1);
            }
            self.close_refused(now);
            self.close_quiet(now);
        }
        for (_, r) in std::mem::take(&mut self.remotes) {
            self.server.disconnect(r.conn, "the match ended");
            self.finished.push(Self::finish_record(r));
        }
        self.report.clients = std::mem::take(&mut self.finished);
        self.report.scores = self.scorer.board().clone();
        let report = std::mem::take(&mut self.report);
        if self.config.coop.is_some()
            && let Ok(mut slot) = self.finished_session.lock()
        {
            *slot = Some(CoopFinished {
                session: self.session,
                fallen: std::mem::take(&mut self.fallen),
                all_down: self.ended_all_down,
            });
        }
        report
    }

    /// **The commander's lance order told to the people it names**
    /// ([`CoopMatch::order_slots`]; every slot for an order to the whole
    /// lance), with his target as he holds it. Only the commander's, only
    /// in co-op.
    fn tell_lance_order(&mut self, conn: ConnId, order: Order) {
        let (Some(coop), Some(r)) = (&self.config.coop, self.remotes.get(&conn)) else {
            return;
        };
        let (Role::Pilot(0), Order::IssueOrder { addressee, command }) = (r.role, order) else {
            return;
        };
        let pilots: Vec<usize> = coop
            .order_slots
            .iter()
            .filter(|(slot, _)| {
                addressee == mercs_sim::command_computer::ALL_POINTS || *slot == addressee
            })
            .map(|(_, p)| *p)
            .collect();
        if pilots.is_empty() {
            return;
        }
        let target = self
            .world
            .picture(&self.session)
            .locks
            .first()
            .copied()
            .flatten();
        let message = ServerReliable::LanceOrder(LanceOrder {
            from: r.slot,
            command,
            addressee,
            target,
        })
        .encode();
        // A guest can be between the lobby and the mission connection,
        // or still building the world. Supersede, never enqueue a backlog.
        for &pilot in &pilots {
            self.waiting_orders.insert(pilot, message.clone());
        }
        let mut told = 0;
        for other in self.remotes.values() {
            if other.phase == Phase::InGame
                && matches!(other.role, Role::Pilot(p) if pilots.contains(&p))
            {
                self.server.send_reliable(other.conn, message.clone());
                if let Role::Pilot(p) = other.role {
                    self.waiting_orders.remove(&p);
                }
                told += 1;
            }
        }
        if self.config.log {
            crate::say!(
                "server: lance order {command} to slot {addressee} for pilots {pilots:?}, told to {told} in the game"
            );
        }
    }

    /// **The co-op pilots in play**: connected, in the game, and flying, in
    /// pilot order (the commander first).
    fn living(&self) -> Vec<usize> {
        let endings = self.world.endings(&self.session);
        let mut living: Vec<usize> = self
            .remotes
            .values()
            .filter(|r| r.phase == Phase::InGame)
            .filter_map(|r| match r.role {
                Role::Pilot(p) if endings.get(p) == Some(&PilotEnding::Flying) => Some(p),
                _ => None,
            })
            .collect();
        living.sort_unstable();
        living
    }

    /// **Whom each downed co-op pilot watches**, by his connection (ADR
    /// 0222 §8): the pilot he asked for while that one is in play, else the
    /// first in play (the commander while he flies). Empty outside co-op.
    fn watched(&self) -> BTreeMap<ConnId, usize> {
        let mut out = BTreeMap::new();
        if self.config.coop.is_none() {
            return out;
        }
        let endings = self.world.endings(&self.session);
        let living = self.living();
        for r in self.remotes.values() {
            let Role::Pilot(p) = r.role else { continue };
            if r.phase != Phase::InGame || endings.get(p) == Some(&PilotEnding::Flying) {
                continue;
            }
            let q = r
                .watching
                .filter(|q| living.contains(q))
                .or_else(|| living.first().copied());
            if let Some(q) = q {
                out.insert(r.conn, q);
            }
        }
        out
    }

    /// **A downed co-op pilot asks for the next (or previous) player in
    /// play** ([`ClientReliable::Watch`]).
    fn cycle_watch(&mut self, conn: ConnId, forward: bool) {
        let current = self.watched().get(&conn).copied();
        let living = self.living();
        let Some(r) = self.remotes.get_mut(&conn) else {
            return;
        };
        let (Some(current), false) = (current, living.is_empty()) else {
            return;
        };
        let at = living.iter().position(|&q| q == current).unwrap_or(0);
        let n = living.len();
        let next = if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        };
        r.watching = Some(living[next]);
        if self.config.log {
            crate::say!("server: {} watches pilot {}", r.name, living[next]);
        }
    }

    /// **A co-op pilot's Mech latched the tick it falls** (destroyed, or
    /// left by his ejection): what the career recovers (ADR 0222 §9).
    fn latch_fallen(&mut self) {
        if self.config.coop.is_none() {
            return;
        }
        for (p, pilot) in self.session.runtime.pilots.iter().enumerate() {
            let mech = &pilot.mech;
            if !self.fallen.contains_key(&p)
                && (mech.destroyed || mech.power.state == mercs_sim::movement::power::EJECTED)
            {
                self.fallen.insert(p, mech.clone());
            }
        }
    }

    /// **Whether every co-op pilot in play is down** ([`HostConfig::coop`]):
    /// once a pilot has flown, a mission none of whose connected pilots
    /// still flies is over. A leaver's standing Mech is not in play.
    fn coop_all_down(&mut self) -> bool {
        if self.config.coop.is_none() {
            return false;
        }
        let endings = self.world.endings(&self.session);
        let in_play = self.remotes.values().any(|r| {
            r.phase == Phase::InGame
                && matches!(r.role, Role::Pilot(p) if endings.get(p) == Some(&PilotEnding::Flying))
        });
        if in_play {
            self.coop_flown = true;
            return false;
        }
        self.coop_flown
    }

    /// **The score after a step**: each kill and change of score on the
    /// console, and the board to every client in the match when it
    /// changed. The stream is ordered, so the board sent here before a
    /// [`ServerReliable::MatchEnded`] is the final one.
    fn score(&mut self) {
        let tally = self.world.tally(&self.session);
        let update = self.scorer.update(&tally, self.world.tick(&self.session));
        if self.config.log {
            for line in &update.lines {
                crate::say!("{line}");
            }
        }
        if update.changed {
            self.send_scores(None);
        }
    }

    /// **A squad's success**, once a match (the original's `SU`, ADR
    /// 0142): its first pilot's slot to every client in the match, which
    /// posts his success; the squads' goals on the console as they change.
    fn success(&mut self) {
        let outcomes = self.world.team_outcomes(&self.session);
        if outcomes != self.team_outcomes {
            if self.config.log {
                crate::say!(
                    "server: the squads' goals at tick {}: {outcomes:?}",
                    self.world.tick(&self.session)
                );
            }
            self.team_outcomes = outcomes;
        }
        if self.success_sent {
            return;
        }
        let Some(p) = self.world.succeeded_pilot(&self.session) else {
            return;
        };
        self.success_sent = true;
        let Ok(slot) = Slot::try_from(p) else {
            return;
        };
        if self.config.log {
            crate::say!(
                "server: success: slot {slot}'s squad's goals succeeded at tick {}",
                self.world.tick(&self.session)
            );
        }
        let message = ServerReliable::Success(slot).encode();
        for r in self.remotes.values() {
            if r.phase == Phase::InGame {
                self.server.send_reliable(r.conn, message.clone());
            }
        }
    }

    /// **The statics a step destroyed**, to every client in the match
    /// (ADR 0142), and said on the console.
    fn scenery(&mut self) {
        let fallen = self.world.destroyed_statics(&self.session);
        if fallen.is_empty() {
            return;
        }
        if self.config.log {
            crate::say!(
                "server: scenery destroyed at tick {}: pieces {fallen:?} ({} in all)",
                self.world.tick(&self.session),
                self.world.all_destroyed().len()
            );
        }
        let message = ServerReliable::Scenery(fallen).encode();
        // A client still loading is sent every one at his joining.
        for r in self.remotes.values() {
            if r.phase == Phase::InGame {
                self.server.send_reliable(r.conn, message.clone());
            }
        }
    }

    /// The board to `only`, or to every client in the match.
    fn send_scores(&mut self, only: Option<ConnId>) {
        let message = ServerReliable::Scores(self.scorer.board().clone()).encode();
        for r in self.remotes.values() {
            if matches!(r.phase, Phase::Ready | Phase::InGame) && only.is_none_or(|c| c == r.conn) {
                self.server.send_reliable(r.conn, message.clone());
            }
        }
    }

    fn finish_record(r: Remote) -> ClientRecord {
        let mut rec = r.record;
        if let Some(q) = &r.queue {
            rec.inputs = q.stats();
        }
        rec
    }

    // ------------------------------------------------------------ events

    fn on_event(&mut self, event: NetEvent) {
        match event {
            NetEvent::Connected {
                conn,
                keying_material,
            } => {
                self.connections += 1;
                self.remotes.insert(
                    conn,
                    Remote {
                        conn,
                        phase: Phase::Hello,
                        chat_due: Instant::now(),
                        keying_material,
                        name: String::new(),
                        public_key: [0; 32],
                        slot: Slot::MAX,
                        role: Role::Watcher,
                        queue: None,
                        last_own: None,
                        orders: BTreeMap::new(),
                        delta: {
                            let mut d = DeltaSender::new(DELTA_WINDOW);
                            d.set_motion_delta(!self.config.motion_in_full);
                            d
                        },
                        resend: EventResend::default(),
                        seq: 0,
                        record: ClientRecord {
                            conn: conn.0,
                            ..ClientRecord::default()
                        },
                        counted: InputStats::default(),
                        heard: self.world.tick(&self.session),
                        silent: false,
                        since: Instant::now(),
                        connected: Instant::now(),
                        watching: None,
                    },
                );
            }
            NetEvent::Reliable { conn, bytes } => {
                self.heard(conn);
                if bytes.is_empty() {
                    return;
                }
                if bytes == mercs_net::content::QUERY {
                    if self
                        .remotes
                        .get(&conn)
                        .is_some_and(|r| matches!(r.phase, Phase::Hello))
                    {
                        match crate::content_offer() {
                            Ok(content) => self.server.send_reliable(conn, content.encode()),
                            Err(_) => self.server.disconnect(conn, "invalid host ADDONS"),
                        }
                    }
                    return;
                }
                match ClientReliable::decode(&bytes) {
                    Ok(message) => self.on_reliable(conn, message),
                    Err(_) => self
                        .server
                        .disconnect(conn, "a message that did not decode"),
                }
            }
            NetEvent::Datagram { conn, bytes } => {
                self.heard(conn);
                let Ok(packet) = InputPacket::decode(&bytes) else {
                    return;
                };
                self.on_input(conn, &packet);
            }
            NetEvent::Disconnected { conn, .. } => {
                if let Some(r) = self.remotes.remove(&conn) {
                    match (r.phase, r.role) {
                        (Phase::InGame, Role::Pilot(p)) => {
                            self.leave(p, &r.name, r.slot, Some(r.public_key));
                        }
                        (Phase::InGame, Role::Watcher) if self.config.log => {
                            crate::say!("server: {} left (slot {}, a watcher)", r.name, r.slot);
                        }
                        _ => {}
                    }
                    self.finished.push(Self::finish_record(r));
                    self.update_listing();
                }
            }
        }
    }

    fn refuse(&mut self, conn: ConnId, reason: RefuseReason, detail: String) {
        let message = ServerReliable::Refusal(Refusal {
            reason,
            detail: detail.clone(),
        });
        self.server.send_reliable(conn, message.encode());
        if let Some(r) = self.remotes.get_mut(&conn) {
            r.phase = Phase::Closing(Instant::now() + Duration::from_secs(1));
            r.record.refused = Some(reason);
        }
        if self.config.log {
            crate::say!(
                "server: refused connection {}: {} {}",
                conn.0,
                reason.explain(),
                detail
            );
        }
    }

    // ------------------------------------------------------------ console

    /// The console's commands waiting, each answered; whether there were
    /// any.
    fn serve_admin(&mut self) -> bool {
        let Some(rx) = &self.admin else {
            return false;
        };
        let waiting: Vec<_> = rx.try_iter().collect();
        let any = !waiting.is_empty();
        for (command, reply) in waiting {
            let lines = match command {
                Admin::Status => self.status(),
                Admin::Kick(who) => self.kick(&who, false),
                Admin::Ban(who) => self.kick(&who, true),
                Admin::Unban(who) => match self.config.bans.remove(&who) {
                    Ok(gone) if gone.is_empty() => vec![format!("no ban names {who}")],
                    Ok(gone) => gone
                        .iter()
                        .map(|b| format!("unbanned {} (key {})", b.name, short_key(&b.key)))
                        .collect(),
                    Err(e) => vec![format!("the ban list: {e}")],
                },
                Admin::Bans => {
                    let mut lines = vec![format!(
                        "{} ban(s){}",
                        self.config.bans.bans().len(),
                        self.config
                            .bans
                            .file()
                            .map_or_else(String::new, |f| format!(" in {}", f.display()))
                    )];
                    lines.extend(
                        self.config
                            .bans
                            .bans()
                            .iter()
                            .map(|b| format!("  {} key {}", b.name, short_key(&b.key))),
                    );
                    lines
                }
            };
            if self.config.log {
                for line in &lines {
                    crate::say!("server: {line}");
                }
            }
            let _ = reply.send(lines);
        }
        any
    }

    /// **Whom `who` names**: a slot's number, a name (any case), or the
    /// start of a key's short hash (four digits or more); a connection
    /// before its hello is named by nothing.
    fn named(&self, who: &str) -> Result<Named, String> {
        let who = who.trim();
        if who.is_empty() {
            return Err("name a pilot or watcher: their name, slot or key".to_owned());
        }
        let seated = || self.remotes.values().filter(|r| r.phase != Phase::Hello);
        if let Ok(slot) = who.parse::<Slot>() {
            if let Some(r) = seated().find(|r| r.slot == slot) {
                return Ok(Named::Remote(r.conn));
            }
            if self.kept.contains_key(&usize::from(slot)) {
                return Ok(Named::Kept(usize::from(slot)));
            }
        }
        if let Some(r) = seated().find(|r| r.name.eq_ignore_ascii_case(who)) {
            return Ok(Named::Remote(r.conn));
        }
        if let Some((&p, _)) = self
            .kept
            .iter()
            .find(|(_, k)| k.name.eq_ignore_ascii_case(who))
        {
            return Ok(Named::Kept(p));
        }
        let lower = who.to_ascii_lowercase();
        if lower.len() >= 4 {
            let mut by_key = seated().filter(|r| short_key(&r.public_key).starts_with(&lower));
            if let (Some(r), None) = (by_key.next(), by_key.next()) {
                return Ok(Named::Remote(r.conn));
            }
        }
        Err(format!("nobody here is {who}"))
    }

    /// **Kick `who`**, and with `ban` ban his key: his connection closed
    /// saying so, and a pilot's slot not kept for him (his Mech falls with
    /// no attacker and his entry closes, as a leaver's past his grace).
    fn kick(&mut self, who: &str, ban: bool) -> Vec<String> {
        let named = match self.named(who) {
            Ok(n) => n,
            Err(e) => return vec![e],
        };
        let (name, key) = match named {
            Named::Remote(conn) => {
                let r = &self.remotes[&conn];
                (r.name.clone(), r.public_key)
            }
            Named::Kept(p) => {
                let k = &self.kept[&p];
                (k.name.clone(), k.public_key)
            }
        };
        let mut lines = Vec::new();
        if ban {
            match self.config.bans.add(key, &name) {
                Ok(true) => lines.push(format!("banned {name} (key {})", short_key(&key))),
                Ok(false) => lines.push(format!(
                    "{name} (key {}) was banned already",
                    short_key(&key)
                )),
                Err(e) => lines.push(format!("banned {name} for this run; the ban list: {e}")),
            }
        }
        match named {
            Named::Remote(conn) => {
                let why = if ban {
                    "banned by the server's host"
                } else {
                    "kicked by the server's host"
                };
                self.server.disconnect(conn, why);
                if let Some(r) = self.remotes.remove(&conn) {
                    if let (Phase::InGame, Role::Pilot(p)) = (r.phase, r.role) {
                        self.leave(p, &r.name, r.slot, None);
                    }
                    lines.push(format!(
                        "{} {name} (slot {}, connection {})",
                        if ban { "kicked and banned" } else { "kicked" },
                        r.slot,
                        conn.0
                    ));
                    self.finished.push(Self::finish_record(r));
                    self.update_listing();
                }
            }
            Named::Kept(p) => {
                if !ban {
                    lines.push(format!(
                        "{name} has left; slot {p} is kept for them (ban them to free it)"
                    ));
                } else if let Some(kept) = self.kept.remove(&p) {
                    let tick = self.world.tick(&self.session);
                    self.expire(p, &kept, tick);
                    lines.push(format!("slot {p} no longer kept for {name}"));
                }
            }
        }
        lines
    }

    /// **The server's status**: the match, its time, and every connection
    /// (the console's `status`, [`ServerStatus::lines`]).
    fn status(&self) -> Vec<String> {
        let mut lines = self.snapshot().lines();
        // Each AI bot (ADR 0269), with any seated.
        if let Some(line) = self.world.bots_line(&self.session) {
            lines.push(format!("{line} (tick {})", self.world.tick(&self.session)));
        }
        lines
    }

    /// Publish the status for [`HostHandle::status`].
    fn publish(&self) {
        let status = self.snapshot();
        *self
            .published
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    /// **The server's status now** (ADR 0154): the match, every seated
    /// connection and kept slot by slot, and the last second's figures.
    fn snapshot(&self) -> ServerStatus {
        let tick = self.world.tick(&self.session);
        let team_game = self.world.team_game(&self.session);
        let groups = self.world.player_groups(&self.session);
        let board = self.scorer.board();
        let score = |slot: usize| {
            board
                .players
                .iter()
                .find(|l| usize::from(l.slot) == slot)
                .map_or((0, 0), |l| (l.kills, l.score))
        };
        let pilot_facts = |p: usize| {
            (
                self.config.slot_mechs.get(p).cloned(),
                team_game.then(|| groups.get(p).copied()).flatten(),
            )
        };
        let mut people: Vec<Person> = self
            .remotes
            .values()
            .filter(|r| r.phase != Phase::Hello)
            .map(|r| {
                let link = self.server.stats(r.conn);
                let pilot = match r.role {
                    Role::Pilot(p) => Some(p),
                    Role::Watcher => None,
                };
                let (mech, team) = pilot.map_or((None, None), pilot_facts);
                let (kills, score) = pilot.map_or((0, 0), score);
                Person {
                    slot: r.slot,
                    name: r.name.clone(),
                    pilot,
                    state: if r.phase == Phase::Ready {
                        State::Building
                    } else {
                        State::Playing
                    },
                    key: short_key(&r.public_key),
                    mech,
                    team,
                    ping_ms: link
                        .as_ref()
                        .map(|s| u32::try_from(s.rtt.as_millis()).unwrap_or(u32::MAX)),
                    loss_percent: link.as_ref().map(|s| {
                        if s.sent_packets == 0 {
                            0.0
                        } else {
                            100.0 * s.lost_packets as f64 / s.sent_packets as f64
                        }
                    }),
                    kills,
                    score,
                    connected_seconds: r.connected.elapsed().as_secs_f64(),
                }
            })
            .collect();
        for (&p, k) in &self.kept {
            let (mech, team) = pilot_facts(p);
            let (kills, score) = score(p);
            people.push(Person {
                slot: Slot::try_from(p).unwrap_or(Slot::MAX),
                name: k.name.clone(),
                pilot: Some(p),
                state: State::Kept(f64::from(k.until.saturating_sub(tick)) * TICK.as_secs_f64()),
                key: short_key(&k.public_key),
                mech,
                team,
                kills,
                score,
                ..Person::default()
            });
        }
        people.sort_by_key(|p| p.slot);
        // One lock for both (a second in the same expression would wait on
        // the first's guard, still alive to the expression's end).
        let (listing, reach) = {
            let now = self
                .listing
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (now.as_of(Instant::now()), now.reach.clone())
        };
        ServerStatus {
            name: self.config.name.clone(),
            map: self.config.map.clone(),
            map_title: self.config.map_title.clone(),
            rules: self.config.rules_name.clone(),
            team_game,
            tick,
            match_seconds: f64::from(tick) * TICK.as_secs_f64(),
            over: self.report.ended.is_some(),
            up_seconds: self.started.elapsed().as_secs_f64(),
            password: self.config.password.is_some(),
            address: Some(self.server.local_addr()),
            discovery_port: self.config.discovery.as_ref().map(|d| d.port),
            join_at: self.join_at.clone(),
            protocol: PROTOCOL_VERSION,
            build: self.config.terms.build.clone(),
            pilot_slots: self.pilot_slots,
            watcher_places: self.config.watchers,
            banned: self
                .config
                .bans
                .bans()
                .iter()
                .map(|b| b.name.clone())
                .collect(),
            people,
            waiting: self
                .remotes
                .values()
                .filter(|r| r.phase == Phase::Hello)
                .count(),
            health: *self.live.lock().expect("the host's figures"),
            connections: self.connections,
            listing,
            reach,
        }
    }

    /// **Close the connections that said no hello, or no ready, in
    /// time** ([`HostConfig::hello_timeout`], [`HostConfig::ready_timeout`]).
    fn close_quiet(&mut self, now: Instant) {
        let (hello, ready) = (self.config.hello_timeout, self.config.ready_timeout);
        let due: Vec<(ConnId, &'static str)> = self
            .remotes
            .values()
            .filter_map(|r| match r.phase {
                Phase::Hello if now.duration_since(r.since) > hello => Some((r.conn, "no hello")),
                Phase::Ready if now.duration_since(r.since) > ready => Some((r.conn, "no ready")),
                _ => None,
            })
            .collect();
        for (conn, what) in due {
            self.server.disconnect(conn, &format!("{what} in time"));
            if let Some(mut r) = self.remotes.remove(&conn) {
                if self.config.log {
                    crate::say!("server: closed connection {}: {what} in time", conn.0);
                }
                r.record.timed_out = true;
                self.finished.push(Self::finish_record(r));
            }
        }
    }

    fn close_refused(&mut self, now: Instant) {
        let due: Vec<ConnId> = self
            .remotes
            .values()
            .filter(|r| matches!(r.phase, Phase::Closing(at) if at <= now))
            .map(|r| r.conn)
            .collect();
        for conn in due {
            self.server.disconnect(conn, "refused");
            if let Some(r) = self.remotes.remove(&conn) {
                self.finished.push(Self::finish_record(r));
            }
        }
    }

    fn on_reliable(&mut self, conn: ConnId, message: ClientReliable) {
        let Some(phase) = self.remotes.get(&conn).map(|r| r.phase) else {
            return;
        };
        match (phase, message) {
            (Phase::Hello, ClientReliable::Hello(hello)) => {
                if let Err(refusal) = self.config.terms.check_hello(&hello) {
                    return self.refuse(conn, refusal.reason, refusal.detail);
                }
                if !crate::content_offer().is_ok_and(|c| c.digest == hello.addons) {
                    return self.refuse(
                        conn,
                        RefuseReason::Packages,
                        "Gameplay ADDONS changed. Return to ADDONS and restart.".into(),
                    );
                }
                let km = self.remotes[&conn].keying_material;
                if !verify_proof(&hello.public_key, &km, &hello.proof) {
                    return self.refuse(conn, RefuseReason::Identity, String::new());
                }
                // A banned key first (ADR 0143): he learns nothing of the
                // password.
                if self.config.bans.contains(&hello.public_key) {
                    return self.refuse(
                        conn,
                        RefuseReason::Banned,
                        format!("key {}", short_key(&hello.public_key)),
                    );
                }
                if let Some(password) = &self.config.password
                    && hello.password != password_proof(&km, password)
                {
                    let detail = if hello.password == [0; 32] {
                        "none given"
                    } else {
                        "wrong"
                    };
                    return self.refuse(conn, RefuseReason::Password, detail.to_owned());
                }
                let name = hello.display_name.trim().to_owned();
                // **The same identity again** while its old connection
                // lingers (a client that crashed and started again before
                // the idle timeout): the old one leaves, and its slot is
                // kept for this one.
                let stale: Vec<ConnId> = self
                    .remotes
                    .values()
                    .filter(|r| {
                        r.conn != conn
                            && r.phase != Phase::Hello
                            && r.public_key == hello.public_key
                    })
                    .map(|r| r.conn)
                    .collect();
                for old in stale {
                    if let Some(r) = self.remotes.remove(&old) {
                        if self.config.log {
                            crate::say!(
                                "server: {} connects again (connection {} replaces {})",
                                r.name,
                                conn.0,
                                old.0
                            );
                        }
                        self.server
                            .disconnect(old, "the same identity connected again");
                        if let (Phase::InGame, Role::Pilot(p)) = (r.phase, r.role) {
                            self.leave(p, &r.name, r.slot, Some(r.public_key));
                        }
                        self.finished.push(Self::finish_record(r));
                    }
                }
                let tick = self.world.tick(&self.session);
                if self
                    .remotes
                    .values()
                    .any(|r| r.phase != Phase::Hello && r.conn != conn && r.name == name)
                {
                    return self.refuse(conn, RefuseReason::BadName, format!("{name} is taken"));
                }
                if self
                    .kept
                    .values()
                    .any(|k| k.until >= tick && k.name == name && k.public_key != hello.public_key)
                {
                    return self.refuse(
                        conn,
                        RefuseReason::BadName,
                        format!("{name} is kept for the pilot who left"),
                    );
                }
                // **His own design** (protocol 30): judged before a place is
                // found, on this server's own archive under the lab's rules,
                // and refused with the lab's words, or as stock only.
                let design = match (&hello.design, &self.config.custom_designs) {
                    (None, _) => None,
                    (Some(_), None) => {
                        let why = "This server flies stock configurations only.";
                        self.report.refused_designs.push(why.to_owned());
                        return self.refuse(conn, RefuseReason::Design, why.to_owned());
                    }
                    (Some(bytes), Some(custom)) => {
                        match crate::design::judge(&*custom.archive, bytes) {
                            Ok(judged) => Some(judged),
                            Err(why) => {
                                if self.config.log {
                                    crate::say!("server: {name}'s design is refused: {why}");
                                }
                                self.report.refused_designs.push(why.clone());
                                return self.refuse(conn, RefuseReason::Design, why);
                            }
                        }
                    }
                };
                // **Clan Mechs and technology barred** (ADR 0296): a design
                // by the Mech the server derived from it, a stock Mech by the
                // configuration asked for; refused before a place is found,
                // with the sentence that says why.
                let clan = self
                    .config
                    .no_clan
                    .as_ref()
                    .and_then(|archive| match &design {
                        Some((_, mech, _)) => crate::design::clan_refusal(mech),
                        None => crate::design::stock_clan_refusal(&**archive, &hello.mech),
                    });
                if let Some(why) = clan {
                    if self.config.log {
                        crate::say!("server: {name} is refused: {why}");
                    }
                    self.report.refused_designs.push(why.clone());
                    return self.refuse(conn, RefuseReason::Design, why);
                }
                // A design asks for the seat its base flies.
                let asked_for = design.as_ref().map_or_else(
                    || hello.mech.clone(),
                    |(_, mech, _)| mech.designation.clone(),
                );
                let Some((slot, role)) = self.free_place(&hello.public_key, &asked_for) else {
                    return self.refuse(
                        conn,
                        RefuseReason::Full,
                        format!(
                            "{} pilot slot(s) and {} watcher place(s), all taken",
                            self.pilot_slots, self.config.watchers
                        ),
                    );
                };
                // **The Mech he asked for** (ADR 0141): the slot's, said
                // on the console either way.
                if let Role::Pilot(p) = role {
                    let flies = self.config.slot_mechs.get(p).cloned();
                    let asked = hello.mech.trim();
                    if self.config.log && !asked.is_empty() {
                        let given = flies.as_deref().unwrap_or("the slot's Mech");
                        if !crate::a_player_may_fly(asked) {
                            crate::say!(
                                "server: {name} asked for {asked}, which is not a Mech a player may fly; slot {slot}, {given}"
                            );
                        } else if flies.as_deref().is_some_and(|f| same_mech(f, asked)) {
                            crate::say!("server: {name} asked for {asked}: slot {slot} flies it");
                        } else {
                            crate::say!(
                                "server: {name} asked for {asked}: no free slot flies it; slot {slot}, {given}"
                            );
                        }
                    }
                    self.report.seated_mechs.push(SeatedMech {
                        pilot: p,
                        asked: asked.to_owned(),
                        flies,
                    });
                }
                // **A slot whose pilot left for good** (ADR 0127): the
                // newcomer has a Mech of his own, whole at the slot's
                // start, not the leaver's wreck.
                if let Role::Pilot(p) = role
                    && self.vacated.remove(&p)
                {
                    self.leavers.retain(|&l| l != p);
                    let seated = self.world.seat_newcomer(&mut self.session, p);
                    if seated {
                        self.report.fresh_seats.push((p, tick));
                    }
                    if self.config.log {
                        crate::say!(
                            "server: {name} takes slot {slot}, which its pilot left: {}",
                            if seated {
                                "a Mech of their own at the slot's start"
                            } else {
                                "not seated afresh"
                            }
                        );
                    }
                }
                // **His design in his seat** (protocol 30): only in a seat
                // that flies its base, not a rejoin of his kept slot (his
                // Mech is as he left it); a seat that flew another's design
                // flies its stock configuration again.
                if let Role::Pilot(p) = role
                    && !self.kept.contains_key(&p)
                {
                    let flies = self.config.slot_mechs.get(p).cloned().unwrap_or_default();
                    let fits = design
                        .as_ref()
                        .filter(|(_, mech, _)| same_mech(&flies, &mech.designation));
                    if let (Some(_), None) = (&design, fits)
                        && self.config.log
                    {
                        crate::say!(
                            "server: {name}'s design is not seated: slot {slot} flies {flies}, not its base"
                        );
                    }
                    self.seat_design(
                        conn,
                        p,
                        fits.map(|(title, mech, livery)| (title.as_str(), mech, livery)),
                    );
                }
                let welcome = ServerWelcome {
                    team_chat: matches!(role, Role::Pilot(_))
                        && (self.config.coop.is_some() || self.world.team_game(&self.session)),
                    protocol: PROTOCOL_VERSION,
                    build: self.config.terms.build.clone(),
                    prj_hash: self.config.terms.prj_hash,
                    map: self.config.map.clone(),
                    mwm_hash: self.config.terms.mwm_hash,
                    packages: self.config.terms.packages.clone(),
                    launch: self.config.launch.clone(),
                    ruleset: self.config.ruleset.clone(),
                    slot,
                    team: match role {
                        Role::Pilot(p) => self.world.team_of(&self.session, p),
                        Role::Watcher => 0,
                    },
                    tick: self.world.tick(&self.session),
                    seats: self.config.seats.clone(),
                    pilot_slots: u8::try_from(self.pilot_slots).unwrap_or(u8::MAX),
                    custom_designs: self.config.custom_designs.is_some(),
                    designs: self.welcome_designs(),
                };
                self.server
                    .send_reliable(conn, ServerReliable::Welcome(welcome).encode());
                let r = self.remotes.get_mut(&conn).expect("the remote");
                r.phase = Phase::Ready;
                r.since = Instant::now();
                r.name = name;
                r.public_key = hello.public_key;
                r.slot = slot;
                r.role = role;
                r.record.name = r.name.clone();
                r.record.slot = Some(slot);
                r.record.pilot = match role {
                    Role::Pilot(p) => Some(p),
                    Role::Watcher => None,
                };
                if let Role::Pilot(p) = role
                    && self.kept.remove(&p).is_some()
                {
                    // His Mech, standing where he left it, is his again.
                    self.world.set_silent(&mut self.session, p, false);
                    self.report.rejoins.push((p, tick));
                    if self.config.log {
                        crate::say!(
                            "server: {} rejoins their slot {slot} at tick {tick}",
                            r.name
                        );
                    }
                }
            }
            (Phase::Ready, ClientReliable::Ready(ready)) => {
                if let Err(refusal) = self.config.terms.check_ready(&ready) {
                    return self.refuse(conn, refusal.reason, refusal.detail);
                }
                let tick = self.world.tick(&self.session);
                let r = self.remotes.get_mut(&conn).expect("the remote");
                r.phase = Phase::InGame;
                r.heard = tick;
                // The board to the joiner, and to everyone if his name
                // changed it.
                let changed = match r.role {
                    Role::Pilot(p) => self.scorer.joined(p, &r.name),
                    Role::Watcher => false,
                };
                let role = r.role;
                self.send_scores((!changed).then_some(conn));
                if let Role::Pilot(p) = role
                    && let Some(line) = self.waiting_orders.remove(&p)
                {
                    self.server.send_reliable(conn, line);
                }
                // The statics fallen before he came (ADR 0142).
                let fallen = self.world.all_destroyed();
                if !fallen.is_empty() {
                    let message = ServerReliable::Scenery(fallen.to_vec()).encode();
                    self.server.send_reliable(conn, message);
                }
                let r = &self.remotes[&conn];
                if self.config.log {
                    crate::say!(
                        "server: {} joined as {} (slot {}, connection {})",
                        r.name,
                        match r.role {
                            Role::Pilot(p) => format!("pilot {p}"),
                            Role::Watcher => "a watcher".to_owned(),
                        },
                        r.slot,
                        conn.0
                    );
                }
                self.update_listing();
            }
            (Phase::InGame, ClientReliable::Order { tick, order }) => {
                let next = self.world.tick(&self.session);
                let r = self.remotes.get_mut(&conn).expect("the remote");
                let (Role::Pilot(_), Some(input)) = (r.role, convert::sim_input_of(order)) else {
                    return;
                };
                r.record.orders += 1;
                if tick < next {
                    r.record.orders_late += 1;
                }
                // Bounded (ADR 0143): an order for a tick past what input
                // may run ahead, or past the orders a pilot may hold, is
                // dropped, so a stranger cannot make the server keep them.
                let held: usize = r.orders.values().map(Vec::len).sum();
                if tick > next.saturating_add(MAX_INPUT_AHEAD) || held >= MAX_HELD_ORDERS {
                    r.record.orders_dropped += 1;
                    return;
                }
                r.orders.entry(tick.max(next)).or_default().push(input);
                self.tell_lance_order(conn, order);
            }
            (Phase::InGame, ClientReliable::Watch { forward }) => {
                self.cycle_watch(conn, forward);
            }
            (Phase::InGame, ClientReliable::Chat(line)) => self.relay_chat(conn, line),
            (Phase::InGame, ClientReliable::Lobby(_)) => {}
            (Phase::Closing(_), _) => {}
            (_, _) => {
                self.server
                    .disconnect(conn, "a message out of the handshake's order");
            }
        }
    }

    /// Match chat, including a co-op mission (ADR 0277). The authenticated
    /// connection supplies the slot. A watcher has no squad, even squad 0.
    fn relay_chat(&mut self, conn: ConnId, line: ChatSend) {
        let sender = self.remotes.get_mut(&conn).expect("in game");
        // Three quick lines, then one per second. No backlog or match ticks.
        let now = Instant::now();
        if sender.chat_due > now + Duration::from_secs(2) {
            return;
        }
        let text = line.text.trim();
        if text.is_empty() || !text.chars().all(mercs_net::msg::chat_character) {
            return;
        }
        if line.scope == ChatScope::Team
            && self.config.coop.is_none()
            && !self.world.team_game(&self.session)
        {
            return;
        }
        let team = match (line.scope, sender.role) {
            (ChatScope::All, _) => None,
            (ChatScope::Team, Role::Pilot(p)) => Some(self.world.team_of(&self.session, p)),
            (ChatScope::Team, Role::Watcher) => return,
        };
        sender.chat_due = now.max(sender.chat_due) + Duration::from_secs(1);
        let message = ServerReliable::Chat(ChatRelay {
            from: sender.slot,
            scope: line.scope,
            text: text.to_owned(),
        })
        .encode();
        for peer in self.remotes.values().filter(|r| r.phase == Phase::InGame) {
            if let Some(team) = team {
                let Role::Pilot(p) = peer.role else { continue };
                if self.config.coop.is_none() && self.world.team_of(&self.session, p) != team {
                    continue;
                }
            }
            self.server.send_reliable(peer.conn, message.clone());
        }
    }

    /// The pilot slot kept for `public_key`, or else the first free pilot
    /// slot not kept for another that flies `mech` (ADR 0141: its
    /// configuration, or failing that its chassis), or else the first free
    /// one, or else a watcher's place.
    /// Every slot's seated design, as the welcome tells them.
    fn welcome_designs(&self) -> Vec<SlotDesign> {
        self.slot_designs
            .iter()
            .filter_map(|(&p, (mech, livery))| {
                Some(SlotDesign {
                    slot: Slot::try_from(p).ok()?,
                    mech: mech.clone(),
                    livery: livery.clone(),
                })
            })
            .collect()
    }

    /// **Pilot slot `p` seated in `design`** (its name and the Mech the
    /// server derived), or in its stock configuration again where another's
    /// design flew it (protocol 30): the server's Mech rebuilt
    /// (`mercs_session::launch::seat_design`) before the welcome, and every
    /// other client in the match told; `conn`, the joiner, learns it from
    /// his welcome. Nothing where the slot flies its stock Mech and he asks
    /// for nothing else.
    fn seat_design(
        &mut self,
        conn: ConnId,
        p: usize,
        design: Option<(
            &str,
            &mercs_campaign::career::Mech,
            &mercs_campaign::livery::Livery,
        )>,
    ) {
        let Some(custom) = self.config.custom_designs.clone() else {
            return;
        };
        let stock;
        let plain = mercs_campaign::livery::Livery::default();
        let (title, mech, livery) = match design {
            Some(design) => design,
            None if self.slot_designs.contains_key(&p) => {
                let code = self.config.slot_mechs.get(p).cloned().unwrap_or_default();
                match crate::design::Draft::new(&*custom.archive, &code) {
                    Ok(draft) => {
                        stock = draft.mech();
                        ("its stock configuration", &stock, &plain)
                    }
                    Err(why) => {
                        crate::say!("server: slot {p}'s stock {code} does not build again: {why}");
                        return;
                    }
                }
            }
            None => return,
        };
        let bytes = custom.archive.bytes();
        let chassis =
            mercs_session::launch::chassis_of(bytes, &mech.chassis_key, &mech.designation);
        if !mercs_session::launch::seat_design(
            &mut self.session.runtime,
            bytes,
            &chassis,
            p,
            mech,
            custom.durability,
        ) {
            crate::say!(
                "server: slot {p}: {} does not build on {chassis}",
                mech.designation
            );
            return;
        }
        let record = mercs_campaign::save::encode_coop_mech(mech, &[]).0;
        // **What it wears** (protocol 31, ADR 0287): the livery the judge
        // read from the design and held to what the game offers.
        let livery = (!livery.is_default()).then(|| mercs_net::msg::SlotLivery {
            scheme: livery.scheme.clone(),
            number: livery.number,
            visor: livery.visor.clone(),
        });
        if self.config.log {
            crate::say!(
                "server: slot {p} flies {title} ({} on {chassis}, {} bytes){}",
                mech.designation,
                record.len(),
                livery.as_ref().map_or_else(String::new, |l| format!(
                    ", wearing {} / {} / {}",
                    l.scheme.as_deref().unwrap_or("its scheme"),
                    l.number
                        .map_or_else(|| "its number".to_owned(), |n| format!("{n:02}")),
                    l.visor.as_deref().unwrap_or("its coating")
                ))
            );
        }
        self.report.seated_designs.push((
            p,
            title.to_owned(),
            mech.designation.clone(),
            record.clone(),
        ));
        let message = ServerReliable::Design(SlotDesign {
            slot: Slot::try_from(p).unwrap_or(Slot::MAX),
            mech: record.clone(),
            livery: livery.clone(),
        })
        .encode();
        self.slot_designs.insert(p, (record, livery));
        let others: Vec<ConnId> = self
            .remotes
            .values()
            .filter(|r| {
                r.conn != conn && r.phase != Phase::Hello && !matches!(r.phase, Phase::Closing(_))
            })
            .map(|r| r.conn)
            .collect();
        for other in others {
            self.server.send_reliable(other, message.clone());
        }
    }

    fn free_place(&self, public_key: &[u8; 32], mech: &str) -> Option<(Slot, Role)> {
        let tick = self.world.tick(&self.session);
        let taken = |slot: Slot| {
            self.remotes
                .values()
                .any(|r| r.phase != Phase::Hello && r.slot == slot)
        };
        let kept = |p: usize| self.kept.get(&p).filter(|k| k.until >= tick);
        // **A co-op mission seats each key in its own place**, and no one
        // else (ADR 0222 §7): a rejoin takes the same place back.
        if let Some(coop) = &self.config.coop {
            let p = coop.keys.iter().position(|k| k == public_key)?;
            let slot = Slot::try_from(p).ok()?;
            return (!taken(slot)).then_some((slot, Role::Pilot(p)));
        }
        if let Some((&p, _)) = self
            .kept
            .iter()
            .find(|(_, k)| k.until >= tick && k.public_key == *public_key)
            && let Ok(slot) = Slot::try_from(p)
            && !taken(slot)
        {
            return Some((slot, Role::Pilot(p)));
        }
        let free: Vec<usize> = (0..self.pilot_slots)
            .filter(|&p| Slot::try_from(p).is_ok_and(|s| !taken(s)) && kept(p).is_none())
            .collect();
        if let Some(p) = mech_slot(&self.config.slot_mechs, &free, mech) {
            return Some((Slot::try_from(p).ok()?, Role::Pilot(p)));
        }
        let places = (self.pilot_slots + self.config.watchers).min(MAX_PLAYERS);
        (self.pilot_slots..places)
            .filter_map(|s| Slot::try_from(s).ok())
            .find(|s| !taken(*s))
            .map(|s| (s, Role::Watcher))
    }

    fn on_input(&mut self, conn: ConnId, packet: &InputPacket) {
        let next = self.world.tick(&self.session);
        let Some(r) = self.remotes.get_mut(&conn) else {
            return;
        };
        if r.phase != Phase::InGame {
            return;
        }
        if let Some(seq) = packet.snapshot_ack {
            r.delta.acknowledge(seq);
            r.resend.acknowledge(seq);
        }
        let Role::Pilot(p) = r.role else {
            return;
        };
        if packet.inputs.is_empty() {
            return;
        }
        let queue = r.queue.get_or_insert_with(|| {
            let first = packet.tick_of(0).max(next);
            InputQueue::new(first, MAX_INPUT_AHEAD)
        });
        queue.receive(packet);
        // His input is his Mech's state here, as the original's `DA`
        // packet was there: only it clears the silence (`0x100209D6`).
        if r.silent {
            r.silent = false;
            let line = format!(
                "server: {} (slot {}) heard again at tick {next}",
                r.name, r.slot
            );
            let written = self.world.set_silent(&mut self.session, p, false);
            self.report.silences.push(Silence {
                pilot: p,
                tick: next,
                silent: false,
                written,
            });
            if self.config.log {
                crate::say!("{line}");
            }
            if self.scorer.set_presence(p, Presence::Here) {
                self.send_scores(None);
            }
        }
    }

    /// **Pilot `p`'s client has gone** (it closed, or its connection timed
    /// out): every client's board says he is gone, and their bars that he
    /// exited. With `public_key`, his slot is kept for him for
    /// [`HostConfig::rejoin_grace`], and **his Mech stands** through it
    /// (ADR 0127, the owner's departure from the original), silent as a
    /// quiet pilot's is (off the radar, passed through, no target), his
    /// again if he rejoins and destroyed when the grace runs out
    /// ([`Self::expire`]). Without a grace, as the original did on a
    /// player's leaving (`0x100208AB`, and `0x10020B67` on his own `SS`
    /// notice), his Mech is destroyed at once with no attacker, which
    /// scores nothing, and his entry is closed. Neither once the match's
    /// end is latched: his Mech stands.
    fn leave(&mut self, p: usize, name: &str, slot: Slot, public_key: Option<[u8; 32]>) {
        let tick = self.world.tick(&self.session);
        let grace = if self.config.coop.is_some() {
            // A co-op Mech stands to the mission's end (ADR 0222 §8).
            Tick::MAX - tick
        } else {
            (self.config.rejoin_grace.as_secs_f64() / TICK.as_secs_f64()).round() as Tick
        };
        let latched = self.world.ending_latched(&self.session);
        let kept = public_key.is_some() && grace > 0;
        if let Some(public_key) = public_key
            && grace > 0
        {
            self.kept.insert(
                p,
                Kept {
                    public_key,
                    name: name.to_owned(),
                    until: tick + grace,
                },
            );
            if self.config.log {
                crate::say!(
                    "server: slot {slot} kept for {name} until tick {}",
                    tick + grace
                );
            }
        }
        let destroy = !latched && !kept;
        self.world
            .set_silent(&mut self.session, p, kept && !latched);
        if destroy && !self.leavers.contains(&p) {
            self.leavers.push(p);
        }
        self.report.departures.push((p, tick, destroy));
        if self.config.log {
            crate::say!(
                "server: {name} left (slot {slot}) at tick {tick}: {}",
                if latched {
                    "the match is ending; their Mech stands"
                } else if kept {
                    "their Mech stands through their grace"
                } else {
                    "their Mech destroyed with no attacker"
                }
            );
        }
        // Once the match is over its board is final: the clients that
        // close after the end are not gone from it.
        if self.report.ended.is_none() {
            let changed = if destroy {
                self.vacated.insert(p);
                self.scorer.close(p)
            } else {
                self.scorer.set_presence(p, Presence::Gone)
            };
            if changed {
                self.send_scores(None);
            }
        }
    }

    /// **Pilot `p`'s kept slot's grace has run out** (ADR 0127): he left
    /// for good. His standing Mech is destroyed with no attacker (as the
    /// original destroyed it at his leaving), his entry closed and kept
    /// for the match's report, and the slot's next pilot seated afresh;
    /// none of it once the match's end is latched.
    fn expire(&mut self, p: usize, kept: &Kept, tick: Tick) {
        let destroy = !self.world.ending_latched(&self.session) && self.report.ended.is_none();
        self.report.expiries.push((p, tick, destroy));
        if self.config.log {
            crate::say!(
                "server: slot {p} no longer kept for {} at tick {tick}{}",
                kept.name,
                if destroy {
                    ": their Mech destroyed with no attacker, their entry closed"
                } else {
                    ""
                }
            );
        }
        if !destroy {
            return;
        }
        self.world.set_silent(&mut self.session, p, false);
        if !self.leavers.contains(&p) {
            self.leavers.push(p);
        }
        self.vacated.insert(p);
        if self.scorer.close(p) {
            self.send_scores(None);
        }
    }

    /// A packet from `conn` has arrived.
    fn heard(&mut self, conn: ConnId) {
        let tick = self.world.tick(&self.session);
        if let Some(r) = self.remotes.get_mut(&conn) {
            r.heard = tick;
        }
    }

    /// **Pilots not heard for [`SILENT_AFTER`] ticks marked silent**
    /// (`MissionRuntime::set_pilot_silent`): off the radar, passed through,
    /// no target, as the original's flag bits make him.
    fn silence(&mut self, tick: Tick) {
        let mut silenced = Vec::new();
        for r in self.remotes.values_mut() {
            let (Phase::InGame, Role::Pilot(p)) = (r.phase, r.role) else {
                continue;
            };
            if r.silent || tick.saturating_sub(r.heard) <= SILENT_AFTER {
                continue;
            }
            r.silent = true;
            let written = self.world.set_silent(&mut self.session, p, true);
            self.report.silences.push(Silence {
                pilot: p,
                tick,
                silent: true,
                written,
            });
            if self.config.log {
                crate::say!(
                    "server: {} (slot {}) silent at tick {tick}: nothing heard for {} ticks",
                    r.name,
                    r.slot,
                    tick - r.heard
                );
            }
            silenced.push(p);
        }
        let mut changed = false;
        for p in silenced {
            changed |= self.scorer.set_presence(p, Presence::Silent);
        }
        if changed {
            self.send_scores(None);
        }
    }

    // ------------------------------------------------------------ the tick

    fn step(&mut self) {
        let tick = self.world.tick(&self.session);
        self.silence(tick);
        let expired: Vec<usize> = self
            .kept
            .iter()
            .filter(|(_, k)| k.until < tick)
            .map(|(&p, _)| p)
            .collect();
        for p in expired {
            if let Some(kept) = self.kept.remove(&p) {
                self.expire(p, &kept, tick);
            }
        }
        let mut inputs = vec![ActionState::default(); self.pilot_slots];
        let mut orders: Vec<(usize, SimInput)> = Vec::new();
        // Each remote pilot's view lag, as the input this step takes says.
        let mut lags: Vec<(usize, u16)> = Vec::new();
        for r in self.remotes.values_mut() {
            let (Phase::InGame, Role::Pilot(p)) = (r.phase, r.role) else {
                continue;
            };
            // Orders stamped this tick or earlier.
            let later = r.orders.split_off(&(tick + 1));
            for (_, due) in std::mem::replace(&mut r.orders, later) {
                orders.extend(due.into_iter().map(|o| (p, o)));
            }
            let Some(queue) = r.queue.as_mut() else {
                continue;
            };
            if queue.next_tick() > tick {
                // The pilot's inputs begin at a later tick: idle until then.
                continue;
            }
            let mut taken = queue.take(tick);
            if !taken.repeated {
                r.last_own = Some(tick);
            }
            // Stalled: no input of his own for STALL_HOLD ticks.
            if taken.repeated && r.last_own.is_some_and(|own| tick - own > STALL_HOLD) {
                taken.input = InputState::default();
            }
            inputs[p] = convert::actions_of(&taken.input);
            if let Some(lag) = taken.view_lag {
                lags.push((p, lag));
            }
            if let Some(truth) = self.report.truth.as_mut() {
                truth
                    .stepped
                    .entry(p)
                    .or_default()
                    .push((tick, taken.input, taken.repeated));
            }
        }
        for (p, order) in orders {
            self.world.order(&mut self.session, p, order);
        }
        // A self-test's kills, from their time until the actor is dead.
        let elapsed =
            Duration::from_secs_f64(self.report.ticks as f64 / crate::world_view::TICKS_PER_SECOND);
        let (world, session) = (&self.world, &mut self.session);
        self.config.kills.retain(|&(actor, after, head)| {
            let dead = elapsed >= after && world.kill(session, actor, head);
            if dead {
                crate::say!("mercs-server: --kill: {actor} dead at tick {tick}");
            }
            !dead
        });
        // Leavers' Mechs, until each is dead (`WorldView::kill`: no
        // attacker, so the kill matrix counts nothing, as the original's
        // attacker -2).
        self.leavers.retain(|&p| {
            let dead = world.kill(session, world.pilot_actor(session, p), false);
            if dead {
                crate::say!("server: pilot {p}'s Mech destroyed at tick {tick} (they left)");
            }
            !dead
        });
        self.config.fells.retain(|&(squad, after)| {
            if elapsed < after {
                return true;
            }
            let felled = world.fell_goal(session, squad);
            crate::say!(
                "mercs-server: --fell: squad {squad}'s goal, {felled} statics felled at tick {tick}"
            );
            false
        });
        self.config.weakens.retain(|&(actor, after)| {
            if elapsed < after {
                return true;
            }
            let weakened = world.weaken(session, actor);
            crate::say!(
                "mercs-server: --weaken: {actor} {} at tick {tick}",
                if weakened {
                    "weakened"
                } else {
                    "not found alive"
                }
            );
            false
        });
        self.config
            .strikes
            .retain(|&(actor, after, section, amount)| {
                if elapsed < after {
                    return true;
                }
                let landed = world.strike(session, actor, section, amount);
                crate::say!(
                    "mercs-server: --strike: {actor} section {section} {} at tick {tick}",
                    if landed { "struck" } else { "not struck" }
                );
                false
            });
        let (world, session) = (&mut self.world, &mut self.session);
        self.config.flames.retain(|&(actor, after)| {
            if elapsed < after {
                return true;
            }
            let set = world.flame(session, actor);
            crate::say!(
                "mercs-server: flame: {actor} {} at tick {tick}",
                if set { "set alight" } else { "not set alight" }
            );
            false
        });
        // **The others as each remote pilot saw them** (lag compensation,
        // ADR 0135), for his direct-fire shots this step.
        let sources: Vec<(u32, u16)> = lags
            .iter()
            .map(|&(p, lag)| (self.session.runtime.shot_source(p), lag))
            .collect();
        self.session.runtime.shot_views = self.history.views(tick, &sources);
        for &(p, lag) in &lags {
            let by = self.history.rewound_by(tick, lag);
            self.second.view_lag_max = self.second.view_lag_max.max(lag);
            self.second.rewound_by_max = self.second.rewound_by_max.max(by);
            if let Some(truth) = self.report.truth.as_mut() {
                truth.view_lags.entry(p).or_default().push((tick, lag, by));
            }
        }
        let started = Instant::now();
        let bodies = self.world.step(&mut self.session, &inputs);
        let took = started.elapsed();
        self.session.runtime.shot_views.clear();
        self.history
            .record(self.world.tick(&self.session), &self.session.runtime);
        let rewound = self.world.take_rewound();
        self.second.rewound += rewound;
        self.report.rewound += rewound;
        self.step_total += took;
        self.second.ticks += 1;
        self.report.ticks += 1;
        self.second.step_max_ms = self.second.step_max_ms.max(took.as_secs_f64() * 1000.0);
        if let Some(truth) = self.report.truth.as_mut() {
            let now = self.world.tick(&self.session);
            truth
                .positions
                .insert(now, self.world.positions(&self.session));
            let fires = self.world.fires(&self.session);
            if !fires.is_empty() {
                truth.fires.insert(now, fires);
            }
            let heat = self.world.heat_taken(&self.session);
            if heat.iter().any(|&h| h > 0.0) {
                truth.heat_taken.insert(now, heat);
            }
        }
        let before = self.fresh.len();
        for body in bodies {
            let id = self.next_event;
            self.next_event = self.next_event.wrapping_add(1);
            self.fresh.push(match body {
                EventBody::Fire {
                    tick,
                    shooter,
                    weapon,
                    aim,
                    target,
                    first_of_cycle,
                } => Event::Fire(FireEvent {
                    id,
                    tick,
                    shooter,
                    weapon,
                    aim,
                    target,
                    first_of_cycle,
                }),
                EventBody::Impact {
                    tick,
                    position,
                    kind,
                    target,
                    shooter,
                } => Event::Impact(ImpactEvent {
                    id,
                    tick,
                    position,
                    kind,
                    target,
                    shooter,
                }),
                // To his slot: pilot p sits in slot p.
                EventBody::Told { tick, pilot, cue } => Event::Told(ToldEvent {
                    id,
                    tick,
                    slot: Slot::try_from(pilot).unwrap_or(Slot::MAX),
                    cue,
                }),
            });
        }
        if let Some(truth) = self.report.truth.as_mut() {
            truth.events.extend_from_slice(&self.fresh[before..]);
        }
        // Events nobody can be sent are not kept past a few snapshots'
        // worth (a match with nobody in it).
        if self.fresh.len() > 4096 {
            let cut = self.fresh.len() - 4096;
            self.fresh.drain(..cut);
        }
    }

    // ------------------------------------------------------------ snapshots

    fn snapshots(&mut self) {
        let picture = self.world.picture(&self.session);
        if let Some(truth) = self.report.truth.as_mut() {
            truth.ticks.insert(
                picture.tick,
                TickTruth {
                    tick: picture.tick,
                    raw: picture.raw.clone(),
                    actors: picture
                        .actors
                        .iter()
                        .map(|(id, a)| (*id, a.public))
                        .collect(),
                    locks: picture.locks.clone(),
                },
            );
            for m in picture.pilots.iter().flatten() {
                if !truth.pilot_mechs.contains(m) {
                    truth.pilot_mechs.push(*m);
                }
            }
        }
        let (roster, relevance) = self.audience(&picture);
        let watched = self.watched();
        let fresh = std::mem::take(&mut self.fresh);
        let tick = picture.tick;
        let scenery = self.world.scenery_poses(&self.session);
        for r in self.remotes.values_mut() {
            if r.phase != Phase::InGame {
                continue;
            }
            let Some(player) = roster.get(&r.slot) else {
                continue;
            };
            let seq = r.seq;
            r.seq = r.seq.wrapping_add(1);
            let mut snapshot = snapshot_for(
                player,
                &picture.actors,
                &relevance,
                &fresh,
                seq,
                tick,
                r.input_ack(),
            );
            snapshot.dropped = self.dropped_ticks;
            snapshot.scenery.clone_from(&scenery);
            if let Some(&q) = watched.get(&r.conn)
                && let Some(actor) = picture.pilots.get(q).copied().flatten()
                && let Some(seen) = picture.actors.get(&actor)
            {
                snapshot.view.insert(actor, seen.public);
                snapshot.watched = seen.private.as_ref().map(|o| WatchedStatus {
                    actor,
                    heat: o.heat,
                    ammo: o.ammo.clone(),
                    weapon_cycles: o.weapon_cycles.clone(),
                    armour: o.armour.clone(),
                    internal: o.internal.clone(),
                });
            }
            snapshot.input_repeats = r
                .queue
                .as_ref()
                .map(|q| u32::try_from(q.stats().repeated).unwrap_or(u32::MAX));
            for e in std::mem::take(&mut snapshot.events) {
                r.resend.push(e);
            }
            let bytes = r
                .resend
                .encode_snapshot(&mut snapshot, &mut r.delta, DATAGRAM_WARNING);
            if snapshot.events.len() < r.resend.pending() {
                self.second.held_over += 1;
            }
            if bytes.len() > DATAGRAM_WARNING {
                self.second.oversize += 1;
            }
            r.record.snapshots += 1;
            r.record.bytes_sent += bytes.len() as u64;
            self.second.snapshots += 1;
            if let Some(truth) = self.report.truth.as_mut() {
                truth.sent.push(SentSnapshot {
                    conn: r.conn.0,
                    seq,
                    tick,
                    view: snapshot.view.clone(),
                    own_of: snapshot.own.as_ref().and(player.mech),
                    target_of: snapshot.target.as_ref().map(|t| t.target),
                    bytes: bytes.len(),
                });
            }
            self.server.send_datagram(r.conn, bytes);
        }
    }

    /// The roster and each player's relevance: a pilot's own; a watcher's,
    /// the first pilot's.
    fn audience(&self, picture: &Picture) -> (Roster, Relevance) {
        let mut roster = Roster::new();
        let mut relevance = Relevance::new();
        let watched = self.watched();
        for r in self.remotes.values() {
            if r.phase != Phase::InGame {
                continue;
            }
            let (mech, locked, seen) = match r.role {
                Role::Pilot(p) => (
                    picture.pilots.get(p).copied().flatten(),
                    picture.locks.get(p).copied().flatten(),
                    // A downed co-op pilot sees what the pilot he watches
                    // sees (ADR 0222 §8; one side, so he is entitled to it).
                    picture.relevant_to(watched.get(&r.conn).copied().unwrap_or(p)),
                ),
                Role::Watcher => (None, None, picture.relevant_to(0)),
            };
            roster.insert(
                r.slot,
                Player {
                    slot: r.slot,
                    name: r.name.clone(),
                    // His group: his squad in a team game, his own in free
                    // for all (ADR 0142); what a chat to the team reaches.
                    team: match r.role {
                        Role::Pilot(p) => self.world.team_of(&self.session, p),
                        Role::Watcher => 0,
                    },
                    mech_name: String::new(),
                    ready: true,
                    mech,
                    locked_target: locked,
                    // The transport does not say where a client is; the
                    // server's record has no use for it yet.
                    address: SocketAddr::from(([0, 0, 0, 0], 0)),
                    public_key: r.public_key,
                },
            );
            relevance.insert(r.slot, seen);
        }
        (roster, relevance)
    }

    // ------------------------------------------------------------ figures

    fn close_second(&mut self, start: Instant, now: Instant) {
        let counters = self.server.socket_counters();
        // [sent datagrams, sent bytes, received datagrams, received bytes]
        self.second.bytes_down = counters[1] - self.socket_before[1];
        self.second.bytes_up = counters[3] - self.socket_before[3];
        self.socket_before = counters;
        self.second.at = (now - start).as_secs_f64();
        let span = (now - self.second_began).as_secs_f64();
        if span > 0.0 {
            self.second.busy_percent =
                100.0 * (1.0 - self.slept.as_secs_f64() / span).clamp(0.0, 1.0);
        }
        if self.second.ticks > 0 {
            self.second.step_mean_ms =
                self.step_total.as_secs_f64() * 1000.0 / self.second.ticks as f64;
        }
        for r in self.remotes.values_mut() {
            if r.phase != Phase::InGame {
                continue;
            }
            match r.role {
                Role::Pilot(_) => self.second.pilots += 1,
                Role::Watcher => self.second.watchers += 1,
            }
            if let Some(q) = &r.queue {
                let s = q.stats();
                self.second.on_time += s.on_time - r.counted.on_time;
                self.second.repeated += s.repeated - r.counted.repeated;
                self.second.late += s.late - r.counted.late;
                r.counted = s;
            }
        }
        self.second.relief_tiles = self.world.take_relief_tiles();
        if let Some(ahead) = &mut self.ahead {
            ahead.follow(crate::world_view::mech_centres(&self.session));
            self.second.relief_ahead = ahead.take_built();
        }
        let s = self.second;
        if self.config.log {
            // The figures of every second: under the full-screen console,
            // to the log file alone (its status pane shows them, ADR 0154).
            crate::say_stats!(
                "server: {:5.0} s ticks {} overruns {} dropped {:.0} ms step mean {:.3} ms max {:.2} ms busy {:.1} % | pilots {} watchers {} | up {:.2} KB/s down {:.2} KB/s | snapshots {} oversize {} held over {} | inputs on time {} repeated {} late {} | relief tiles {} ahead {} | rewound {} view lag max {} by {} ticks",
                s.at,
                s.ticks,
                s.overruns,
                s.dropped_ms,
                s.step_mean_ms,
                s.step_max_ms,
                s.busy_percent,
                s.pilots,
                s.watchers,
                s.bytes_up as f64 / 1000.0,
                s.bytes_down as f64 / 1000.0,
                s.snapshots,
                s.oversize,
                s.held_over,
                s.on_time,
                s.repeated,
                s.late,
                s.relief_tiles,
                s.relief_ahead,
                s.rewound,
                s.view_lag_max,
                s.rewound_by_max,
            );
            for line in self.world.take_census() {
                crate::say_stats!("server: {line}");
            }
            let limited = self.server.limit_stats();
            if limited != self.limited {
                crate::say!(
                    "server: limits: {} connection(s) refused, {} address(es) held off, {} datagram(s) dropped, {} connection(s) closed for a flood",
                    limited.refused,
                    limited.held_off,
                    limited.datagrams_dropped,
                    limited.closed
                );
                self.limited = limited;
            }
            // Every fifth second: whom the scene's AI holds as its targets.
            if self.report.seconds.len() % 5 == 0
                && let Some(line) = self.world.ai_targets(&self.session)
            {
                crate::say_stats!("server: {line}");
            }
            // Every fifth second: each AI bot (ADR 0269), with any seated.
            if self.report.seconds.len() % 5 == 0
                && let Some(line) = self.world.bots_line(&self.session)
            {
                crate::say_stats!("server: {line}");
            }
        }
        *self.live.lock().expect("the host's figures") = s;
        self.report.seconds.push(s);
        self.second = SecondStats::default();
        self.step_total = Duration::ZERO;
        self.slept = Duration::ZERO;
        self.second_began = now;
    }

    fn update_listing(&self) {
        let Some(responder) = &self.responder else {
            return;
        };
        let players = self
            .remotes
            .values()
            .filter(|r| r.phase == Phase::InGame && matches!(r.role, Role::Pilot(_)))
            .count();
        let mut info = responder.info();
        info.players = u8::try_from(players).unwrap_or(u8::MAX);
        info.slots = u8::try_from(self.pilot_slots).unwrap_or(u8::MAX);
        responder.set_info(info);
    }
}

/// **The ground relief built ahead of the Mechs** (ADR 0112, *The long
/// steps*): a thread that keeps every tile within its radius of each
/// Mech's position built, nearest first, and follows them as the host
/// tells it once a second. The steps then find the tiles' heights built;
/// they still make the scenery's targets themselves, in their own order.
/// **No answer changes** (`world_view::warm_relief` has why).
struct ReliefAhead {
    /// The Mechs' positions and a generation that changes with them.
    ask: Arc<Mutex<(u64, Vec<[f32; 2]>)>>,
    stop: Arc<AtomicBool>,
    built: Arc<std::sync::atomic::AtomicU64>,
    /// The centres' tiles last asked for.
    last: Vec<(i64, i64)>,
    thread: Option<JoinHandle<()>>,
}

impl ReliefAhead {
    fn start(field: mercs_sim::relief::ReliefField, radius: f32) -> Self {
        let ask = Arc::new(Mutex::new((0u64, Vec::new())));
        let stop = Arc::new(AtomicBool::new(false));
        let built = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let thread = {
            let (ask, stop, built) = (ask.clone(), stop.clone(), built.clone());
            std::thread::Builder::new()
                .name("mercs-server relief ahead".into())
                .spawn(move || relief_ahead(&field, radius, &ask, &stop, &built))
                .ok()
        };
        Self {
            ask,
            stop,
            built,
            last: Vec::new(),
            thread,
        }
    }

    /// Build round `centres` (`[x, z]`) from now; nothing new when every
    /// one stands in the tile it stood in.
    fn follow(&mut self, centres: Vec<[f32; 2]>) {
        let tiles: Vec<(i64, i64)> = centres
            .iter()
            .map(|&[x, z]| mercs_sim::relief::tile_of(f64::from(x), f64::from(z)))
            .collect();
        if tiles == self.last {
            return;
        }
        self.last = tiles;
        let mut ask = self.ask.lock().unwrap_or_else(|e| e.into_inner());
        ask.0 += 1;
        ask.1 = centres;
    }

    /// The tiles built since the last call.
    fn take_built(&self) -> u64 {
        self.built.swap(0, Ordering::Relaxed)
    }
}

impl Drop for ReliefAhead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The relief-ahead thread: every tile round the latest centres not yet
/// known built, nearest a centre first; start again as soon as the centres
/// change; idle when all is built.
fn relief_ahead(
    field: &mercs_sim::relief::ReliefField,
    radius: f32,
    ask: &Mutex<(u64, Vec<[f32; 2]>)>,
    stop: &AtomicBool,
    built: &std::sync::atomic::AtomicU64,
) {
    use mercs_sim::relief::TILE_SIZE;
    let mut known: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
    let mut done = 0u64;
    let generation = || ask.lock().unwrap_or_else(|e| e.into_inner()).0;
    while !stop.load(Ordering::Acquire) {
        let (now, centres) = ask.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if now == done {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let half = TILE_SIZE as f64 / 2.0;
        let mut todo: Vec<(f64, (i64, i64))> = crate::world_view::tiles_round(&centres, radius)
            .into_iter()
            .filter(|t| !known.contains(t))
            .map(|(tx, tz)| {
                let (x, z) = (
                    tx as f64 * TILE_SIZE as f64 + half,
                    tz as f64 * TILE_SIZE as f64 + half,
                );
                let near = centres
                    .iter()
                    .map(|&[cx, cz]| (x - f64::from(cx)).hypotenuse(z - f64::from(cz)))
                    .fold(f64::INFINITY, f64::min);
                (near, (tx, tz))
            })
            .collect();
        todo.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut interrupted = false;
        for (_, tile) in todo {
            if stop.load(Ordering::Acquire) || generation() != now {
                interrupted = true;
                break;
            }
            let n = field.build_ahead(std::iter::once(tile), &|| false);
            built.fetch_add(n as u64, Ordering::Relaxed);
            known.insert(tile);
        }
        if !interrupted {
            done = now;
        }
    }
}

#[cfg(test)]
mod mech_slot_tests {
    use super::mech_slot;

    fn mechs(list: &[&str]) -> Vec<String> {
        list.iter().map(|&m| m.to_owned()).collect()
    }

    #[test]
    fn a_joiner_takes_a_free_slot_that_flies_the_mech_he_asked_for() {
        let slots = mechs(&["cat00std", "tbr00std", "cat00std", "tbr00std"]);
        assert_eq!(mech_slot(&slots, &[0, 1, 2, 3], "tbr00std"), Some(1));
        assert_eq!(mech_slot(&slots, &[0, 2, 3], "TBR00STD"), Some(3));
        // His chassis in another configuration, when none flies his.
        assert_eq!(mech_slot(&slots, &[0, 2, 3], "tbr01std"), Some(3));
        // No free slot flies it: the next free slot, the server's choice.
        assert_eq!(mech_slot(&slots, &[0, 2], "tbr00std"), Some(0));
        assert_eq!(mech_slot(&slots, &[2, 3], "mad00std"), Some(2));
        // No choice: the next free slot, as before.
        assert_eq!(mech_slot(&slots, &[1, 2], ""), Some(1));
        // The server told nothing of its slots' Mechs.
        assert_eq!(mech_slot(&[], &[1, 2], "tbr00std"), Some(1));
        assert_eq!(mech_slot(&slots, &[], "tbr00std"), None);
    }

    /// **An ask for what is no Mech a player may fly is no ask** (ADR
    /// 0298): a scene's own slot may fly one, and a joiner asking for it
    /// takes the first free slot, as for a code the server does not offer;
    /// a Mech's ask is as before.
    #[test]
    fn a_joiners_ask_for_what_is_no_mech_is_no_ask() {
        let slots = mechs(&["cat00std", "peg00std", "elm00std", "tbr00std"]);
        assert_eq!(mech_slot(&slots, &[0, 1, 2, 3], "peg00std"), Some(0));
        assert_eq!(mech_slot(&slots, &[0, 1, 2, 3], "ELM00STD"), Some(0));
        assert_eq!(mech_slot(&slots, &[2, 3], "elm00std"), Some(2));
        assert_eq!(mech_slot(&slots, &[0, 1, 2, 3], "tbr00std"), Some(3));
    }
}

#[cfg(test)]
mod coop_objective_tests {
    use super::CoopObjectives;
    use mercs_sim::mission::{
        DependencyMode, MissionSpec, MissionState, ObjectiveSpec, Requirement, StarSpec, Status,
    };

    #[test]
    fn coop_objectives_follow_the_host_between_draws_and_ignore_other_stars() {
        let star = |group_index| StarSpec {
            group_index,
            deadline_seconds: 0,
            objectives: vec![ObjectiveSpec {
                kind_mask: 0,
                visible: false,
                dependency_mode: DependencyMode::Any,
                dependencies: Vec::new(),
                deadline_seconds: 0,
                requirement: Requirement::Mandatory,
                control_target: None,
                actor_limit: 0,
                assignment_mode: 0,
            }],
        };
        let mut host = MissionState::new(
            MissionSpec {
                stars: vec![star(7), star(2)],
            },
            0,
        )
        .for_player_group(2);
        let mut copy = host.clone();
        copy.spec.stars.swap(0, 1);
        let feed = CoopObjectives::default();
        let view = feed.clone();
        host.objectives[1][0].visible = true;
        host.objectives[1][0].status = Status::Active;
        feed.publish(&host);
        view.present(&mut copy);
        assert!(copy.objectives[0][0].visible);
        assert_eq!(copy.objectives[0][0].status, Status::Active);
        assert_eq!(copy.objectives[1][0].status, Status::Pending);
        for status in [Status::Succeeded, Status::Failed, Status::TimedOut] {
            host.stars[1].status = status;
            host.objectives[1][0].status = status;
            feed.publish(&host);
            view.present(&mut copy);
            assert_eq!(copy.objectives[0][0].status, status);
            assert_eq!(copy.stars[0].status, status);
        }
        let text = mercs_app::hud::objectives_text(&copy, 0, &[]);
        assert!(text.lines[0].starts_with(b"Primary: Out of time"));
        copy.player_group = Some(7);
        view.present(&mut copy);
        assert_eq!(copy.objectives[1][0].status, Status::Pending);
    }
}
