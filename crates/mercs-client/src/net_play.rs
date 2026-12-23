//! **A net game in the windowed client** (ADR 0114): `--connect
//! <host[:port]>` or `--find [seconds]`.
//!
//! The client connects, says hello with the player's own identity, and
//! builds the match from the welcome twice: the prediction's sandbox
//! (`mercs_netclient::predict`, as the bot builds it) and the presentation's
//! copy, through the client's own `build_mission` with the server's
//! assembly underneath ([`start`], [`rules`]). The copy is never stepped:
//! each presentation step ([`puppet_step`]) writes the predicted Mech into
//! its pilot 0 with the server's own figures over it, and poses every other
//! actor from the interpolated snapshots ([`crate::net_puppet`]).
//!
//! Its hooks in `main.rs`, each a branch on [`crate::Client::net`]: the
//! entry in `main` ([`wanted`], [`run`]), the mission build's rules and
//! assembly ([`rules`], [`start`]), the frame's stepping ([`frame`]), the
//! step's simulation call ([`puppet_step`]) and the one entry for orders
//! ([`order`]).
//!
//! **For a run nobody flies** (the self-test, ADR 0114): `--net-flight
//! <file>` flies a recorded flight's actions and orders instead of the
//! devices, `--net-seconds <s>` leaves after that long in the game, and
//! `--net-regenerate` asks to be seated again at each offer.
//! `--net-seek` turns the legs toward the nearest other actor drawn and
//! walks up to it, over the flight's own turn and throttle (or the
//! devices'), so a run nobody flies looks at another pilot's Mech.
//! `--net-eject <seconds>` ejects that long into the game, once, so a run
//! nobody flies shows the player's own ending and his regeneration.
//! `--net-hide-own-shots` leaves the player's own shots undrawn, so the
//! frames show only others' (a control). `--net-lock <seconds>` locks the
//! nearest enemy that often (with
//! `--net-lock-friendly` the nearest friend), so it shows the target box on
//! a moving Mech or vehicle. `--net-fire <seconds>` presses the trigger that
//! often while his missile lock is made, so a run shows his locked missiles.
//! `--net-face <id>` has `--net-seek` turn toward that actor instead of the
//! nearest (a vehicle the server is told to kill, `mercs-server --kill`);
//! `--net-face-scenery <piece>` toward a scenery piece's middle (a team
//! map's base, `mercs-server --fell`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_app::session::Frame;
use mercs_net::clock::ServerClock;
use mercs_net::conditioner::LinkSpec;
use mercs_net::delta::{ActorId, DeltaReceiver};
use mercs_net::identity::Identity;
use mercs_net::interp::{Drawn, Interpolator, Sampled};
use mercs_net::msg::{
    ClientHello, ClientReady, ClientReliable, Event, EventDedup, InputPacket, InputState,
    MAX_INPUTS_PER_PACKET, MatchEnd, OwnStatus, PROTOCOL_VERSION, PilotEnding, Presence, Refusal,
    RefuseReason, ScoreBoard, ScoreLeader, ServerReliable, ServerWelcome, Snapshot, TargetStatus,
    Tick,
};
use mercs_net::transport::{Client as NetClient, NetEvent, TransportOptions};
use mercs_netclient::predict::{Predictor, Reconciled, Smoothing};
use mercs_netclient::told;
use mercs_session::flight_record::{Flight, SimInput};
use mercs_session::net_game::MatchSettings;
use mercs_session::rules::FlightRules;

use crate::net_diagnosis::{Lost, Phase, Reason};
use crate::net_notice::{self, Notice};
use crate::net_puppet::{self, Puppet};
use crate::net_shots::{self, OthersShots, OwnShots};
use crate::sheet_collision;

/// The build the client says in its hello, as the server's: the version
/// and the commit (`mercs_net::BUILD`).
const BUILD: &str = mercs_net::BUILD;
/// The snapshots' delta window, as the server's (`host::DELTA_WINDOW`).
const DELTA_WINDOW: usize = 32;
/// How far round the predicted Mech the sandbox's relief is built ahead,
/// metres (the bot's figure).
const RELIEF_AHEAD_METRES: f64 = 2_000.0;
/// **How long the window stays once the server ends the match**, so the
/// scores on the message bar can be read (the orchestrator's decision for
/// the owner, 2026-11-02): the server's disconnect a second after the end
/// does not cut it short ([`NetPlay::done`]). The message bar's two lines
/// of the end last longer ([`MATCH_END_LINE_TICKS`]).
const ENDING_HOLD: Duration = Duration::from_secs(10);
/// **How long the match's end and its result hold the bar** (ADR 0131):
/// the original's ending banner's `0x1536`, thirty seconds
/// ([`mercs_sim::mission_end::EXITING_BANNER_TICKS`]), past
/// [`ENDING_HOLD`], so the result is on the bar until the window closes.
/// At the voice's ten seconds it would come down about as the window does.
const MATCH_END_LINE_TICKS: i32 = mercs_sim::mission_end::EXITING_BANNER_TICKS;
/// The most players the match's result line names besides its winner.
const RESULT_NAMES: usize = 4;
/// One simulation tick, seconds.
const STEP_SECONDS: f64 = mercs_app::SIMULATION_STEP_MICROSECONDS as f64 / 1_000_000.0;

// ------------------------------------------------------------ the entry

/// Whether the command line asks for a net game.
#[must_use]
pub(crate) fn wanted(arguments: &[String]) -> bool {
    arguments.iter().any(|a| a == "--connect" || a == "--find")
}

fn value<'a>(arguments: &'a [String], flag: &str) -> Option<&'a String> {
    arguments
        .iter()
        .position(|a| a == flag)
        .and_then(|at| arguments.get(at + 1))
}

/// What the command line asks of a net game.
struct NetArgs {
    server: Option<String>,
    /// `--connect-also <address>[,...]`: where to try, in order, when
    /// `--connect`'s address does not answer (the page's found game, at
    /// each address it plays at; `LanServer::join_addresses`).
    also: Vec<SocketAddr>,
    find: Option<f64>,
    fingerprint: Option<[u8; 32]>,
    /// `--name`, or none for [`default_name`]'s.
    name: Option<String>,
    /// `--mech <configuration>`: the Mech he asks for in his hello
    /// (`ClientHello::mech`, ADR 0141); none for the server's choice.
    mech: Option<String>,
    /// `--net-shell`: the join comes from the title's MULTIPLAYER page
    /// (`net_shell`), so a refusal's advice names the page, not a flag.
    shell: bool,
    /// `--net-forget-certificate`: the certificate pinned for `--connect`'s
    /// address is forgotten first, and whatever the server presents is
    /// pinned again (a server reinstalled).
    forget_certificate: bool,
    /// `--net-password`: the server's password, proved in the hello (ADR
    /// 0143); none sends no proof, which a server with a password refuses.
    password: Option<String>,
    /// `--net-listed <id>`: the master's id of the server `--connect`
    /// names; when it does not answer, the way in goes through its host's
    /// router (ADR 0160, `mercs_master::reach`).
    listed: Option<String>,
    link: LinkSpec,
    flight: Option<Flight>,
    seconds: Option<f64>,
    regenerate: bool,
    seek: bool,
    /// `--net-hide-own-shots`: the player's own shots left out of the
    /// drawn pool, so a run's frames show only the others' (a control).
    hide_own_shots: bool,
    /// `--net-lock <seconds>`: the nearest actor locked that often
    /// (`TargetNearest`, or with `--net-lock-friendly` `TargetFriendly`),
    /// so a run nobody flies shows the target box.
    lock_every: Option<f64>,
    lock_friendly: bool,
    /// `--net-scan <seconds>`: the held target scanned (`Inspect`, the I
    /// key) that often, so a run nobody flies shows a scan's readout.
    scan_every: Option<f64>,
    eject: Option<f64>,
    /// `--net-fire <seconds>`: the trigger pressed that often while his
    /// missile lock is made.
    fire_every: Option<f64>,
    /// `--net-face <id>`: the actor `--net-seek` turns toward.
    face: Option<ActorId>,
    /// `--net-stand-off <metres>`: how near `--net-seek` walks, in place of
    /// its own stand-offs (a self-test's close look at a puppet).
    stand_off: Option<f32>,
    /// `--net-face-scenery <piece>`: `--net-seek` turns toward that scenery
    /// piece's middle (a team map's base, ADR 0142) instead of an actor.
    face_scenery: Option<usize>,
    /// `--net-weapon <slot>`: that weapon selected from the first tick, in
    /// place of the flight's own selections (a self-test of the lead
    /// marker, which reads an unguided weapon's).
    weapon: Option<usize>,
    /// The soundtrack and the loop the player's shell chooses; none from the
    /// command line, for the launcher's settings.
    music: Option<OwnMusic>,
}

/// **What `MERCS_NET_BURNS`'s trace last said** ([`NetPlay::trace_burns`]).
#[derive(Debug, Default)]
struct BurnTrace {
    /// The burns as last traced: whose, and where to the metre.
    said: Vec<(Option<u32>, [i32; 3])>,
    /// The newest effect the trace has seen (`Effect::generation`).
    pops_seen: u32,
}

fn parse_hex32(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

fn net_args(arguments: &[String]) -> Result<NetArgs, String> {
    // **Only the options below** (`net_options`, ADR 0143): `main` stops a
    // command line with any other word before a window opens; this refuses
    // a page's join (`MERCS_NET_SHELL_ARGS` too) in its notice.
    crate::net_options::check_net_game(arguments)?;
    let find = arguments.iter().position(|a| a == "--find").map(|at| {
        arguments
            .get(at + 1)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(5.0)
    });
    let flight = match value(arguments, "--net-flight") {
        Some(file) => Some(Flight::load(Path::new(file)).map_err(|e| format!("{file}: {e}"))?),
        None => None,
    };
    let link = match value(arguments, "--link") {
        Some(spec) => spec
            .parse::<LinkSpec>()
            .map_err(|e| format!("--link {spec}: {e}"))?,
        None => LinkSpec::default(),
    };
    let fingerprint = match value(arguments, "--fingerprint") {
        Some(hex) => Some(parse_hex32(hex).ok_or("--fingerprint takes 64 hex digits")?),
        None => None,
    };
    let also = match value(arguments, "--connect-also") {
        Some(list) => list
            .split(',')
            .filter(|a| !a.trim().is_empty())
            .map(|a| {
                mercs_net::book::parse_address(a.trim())
                    .map_err(|e| format!("--connect-also {a}: {e}"))
            })
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };
    Ok(NetArgs {
        server: value(arguments, "--connect").cloned(),
        also,
        find,
        fingerprint,
        name: value(arguments, "--name").cloned(),
        mech: value(arguments, "--mech")
            .map(|m| m.trim().to_ascii_lowercase())
            .filter(|m| !m.is_empty()),
        shell: arguments.iter().any(|a| a == "--net-shell"),
        forget_certificate: arguments.iter().any(|a| a == "--net-forget-certificate"),
        password: value(arguments, "--net-password").cloned(),
        listed: value(arguments, "--net-listed").cloned(),
        link,
        flight,
        seconds: value(arguments, "--net-seconds").and_then(|s| s.parse().ok()),
        regenerate: arguments.iter().any(|a| a == "--net-regenerate"),
        seek: arguments.iter().any(|a| a == "--net-seek"),
        hide_own_shots: arguments.iter().any(|a| a == "--net-hide-own-shots"),
        lock_every: value(arguments, "--net-lock").and_then(|s| s.parse().ok()),
        lock_friendly: arguments.iter().any(|a| a == "--net-lock-friendly"),
        scan_every: value(arguments, "--net-scan").and_then(|s| s.parse().ok()),
        eject: value(arguments, "--net-eject").and_then(|s| s.parse().ok()),
        fire_every: value(arguments, "--net-fire").and_then(|s| s.parse().ok()),
        face: value(arguments, "--net-face").and_then(|s| s.parse().ok()),
        stand_off: value(arguments, "--net-stand-off").and_then(|s| s.parse().ok()),
        face_scenery: value(arguments, "--net-face-scenery").and_then(|s| s.parse().ok()),
        weapon: value(arguments, "--net-weapon").and_then(|s| s.parse().ok()),
        music: None,
    })
}

/// The first server LAN discovery finds within `seconds`, at its IPv4
/// address once one answers (the bot's rule: the IPv6 group's link-local
/// reply may come first).
fn find(seconds: f64) -> Result<(SocketAddr, [u8; 32]), String> {
    use mercs_net::discovery::LanBrowser;
    // The LAN's broadcast, or `MERCS_NET_FIND_AT`'s addresses (`net_shell`).
    let mut browser = LanBrowser::new(crate::net_shell::browser_options())
        .map_err(|e| format!("discovery: {e}"))?;
    let started = Instant::now();
    let mut first_seen: Option<Instant> = None;
    while started.elapsed().as_secs_f64() < seconds {
        browser.tick(Instant::now());
        // A co-op lobby (ADR 0299) is no game to join by this path.
        if let Some(s) = browser.servers().into_iter().find(|s| !s.is_lobby()) {
            let seen = *first_seen.get_or_insert_with(Instant::now);
            let at = s.join_addresses()[0];
            if !at.is_ipv4() && seen.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            println!(
                "net: found {:?} at {at} in {:.0} ms: map {}, {} of {} pilots, rules {}",
                s.info.name,
                started.elapsed().as_secs_f64() * 1000.0,
                s.info.map,
                s.info.players,
                s.info.slots,
                s.info.rules,
            );
            return Ok((at, s.info.fingerprint));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("no server answered within {seconds} s"))
}

/// **The client's book of servers** (`mercs_net::book::ServerBook`), kept
/// in the settings directory as `servers.txt`.
struct Book {
    servers: mercs_net::book::ServerBook,
    file: Option<std::path::PathBuf>,
}

impl Book {
    fn open() -> Self {
        let file = crate::campaign::data_dir().map(|d| d.join("Mercs").join("servers.txt"));
        let servers = file
            .as_deref()
            .filter(|f| f.exists())
            .map(|f| {
                mercs_net::book::ServerBook::load(f).unwrap_or_else(|e| {
                    println!("net: {}: {e}; an empty book", f.display());
                    mercs_net::book::ServerBook::default()
                })
            })
            .unwrap_or_default();
        Self { servers, file }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = self.servers.save(file) {
            println!("net: {}: {e}", file.display());
        }
    }
}

/// **The server presented another certificate** than the one pinned for
/// its address: refused, with what it may mean and how to accept it.
fn certificate_changed_notice(address: &str, pinned: &[u8; 32], book: &Book) -> Notice {
    let hex = mercs_net::identity::hex(pinned);
    Notice::new(
        "The server's certificate has changed",
        [
            format!(
                "The server at {address} presented a certificate other than the one this \
                 client recorded on its first connection there ({}...).",
                &hex[..16]
            ),
            "Its host may have reinstalled it or started it with a new certificate, or \
             it may not be the same server. Ask the host for the fingerprint it prints."
                .to_owned(),
            format!(
                "To trust it, connect again with --net-forget-certificate{}.",
                book.file
                    .as_ref()
                    .map(|f| format!(" (the book: {})", f.display()))
                    .unwrap_or_default()
            ),
        ],
    )
    .because(Phase::Certificate, Reason::CertificateChanged)
}

/// The player's identity, kept in the client's settings directory beside
/// `graphics.json`; a fresh one when there is none. The co-op host
/// seats its commander by the same key (`coop_host`).
///
/// `MERCS_NET_IDENTITY` (a file's path) names another: a self-test's own,
/// or a second player on the same computer (ADR 0222's loopback runs), so
/// neither reads or makes the player's file.
pub(crate) fn identity() -> Identity {
    if let Some(path) = identity_file() {
        match Identity::load_or_create(&path) {
            Ok(identity) => {
                println!("net: identity {}", path.display());
                return identity;
            }
            Err(e) => println!(
                "net: identity {}: {e}; a fresh one for this game",
                path.display()
            ),
        }
    }
    Identity::generate().expect("an identity")
}

/// **The identity's file**: `MERCS_NET_IDENTITY`'s, else `identity.key` in
/// the client's settings directory (made if missing); `None` with neither.
/// The co-op lobby's hello proves the same key the match's does
/// (`coop_remote`).
pub(crate) fn identity_file() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("MERCS_NET_IDENTITY") {
        return Some(std::path::PathBuf::from(path));
    }
    let dir = crate::campaign::data_dir()?.join("Mercs");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join("identity.key"))
}

/// **The name a player who gave no `--name` joins under**: `Pilot` and
/// four hex digits of his identity key's hash, the same at every join from
/// one computer and unlike another's, where a bare `Pilot` was refused as
/// taken to the second person who forgot `--name` (the gaps' item 7).
fn default_name(public_key: &[u8; 32]) -> String {
    let hash = mercs_net::identity::sha256(public_key);
    format!("Pilot {:02X}{:02X}", hash[0], hash[1])
}

/// [`default_name`] for this computer's identity: the callsign the
/// MULTIPLAYER page offers (`net_shell`, ADR 0141).
pub(crate) fn default_name_here() -> String {
    default_name(&identity().public_key())
}

fn seats_of(welcome: &ServerWelcome) -> Vec<mercs_assets::mwm::Seat> {
    welcome
        .seats
        .iter()
        .map(|s| mercs_assets::mwm::Seat {
            group: s.group,
            chassis: s.chassis.clone(),
            configuration: s.configuration.clone(),
            label: s.label.clone(),
        })
        .collect()
}

// ------------------------------------------------------ the join's design

/// **The design the next join carries** (protocol 30,
/// `ClientHello::design`): set by the page's JOIN from the multiplayer
/// slot's working copy (`design_bay`), every JOIN, `None` for a stock Mech;
/// a RECONNECT carries the same.
static JOIN_DESIGN: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

/// Set what the next join carries.
pub(crate) fn set_join_design(design: Option<Vec<u8>>) {
    *JOIN_DESIGN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = design;
}

#[cfg(test)]
pub(crate) fn join_design_for_test() -> Option<Vec<u8>> {
    join_design()
}

fn join_design() -> Option<Vec<u8>> {
    JOIN_DESIGN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// **Each slot's design seated in a copy of the match** (protocol 30), as
/// the server seated it: slot `p` is pilot `index(p)` of the copy (the
/// presentation's own pilot is its 0), where the copy has him.
fn seat_designs(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    bytes: &[u8],
    designs: &[mercs_net::msg::SlotDesign],
    durability: f32,
    index: impl Fn(usize) -> usize,
    copy: &str,
) {
    for d in designs {
        let p = index(usize::from(d.slot));
        if p >= runtime.pilots.len() {
            continue;
        }
        match mercs_session::launch::seat_told_design(runtime, bytes, p, &d.mech, durability) {
            Ok(base) => println!("net: {copy}: slot {} flies a design on {base}", d.slot),
            Err(e) => println!("net: {copy}: slot {}'s design: {e}", d.slot),
        }
    }
}

/// **What each slot's design wears** (protocol 31, ADR 0287): `kept` with
/// `designs` told after it, a slot told a design with no livery (or its
/// stock Mech again) wearing none.
fn liveries_of(
    mut kept: BTreeMap<mercs_net::msg::Slot, mercs_net::msg::SlotLivery>,
    designs: &[mercs_net::msg::SlotDesign],
) -> BTreeMap<mercs_net::msg::Slot, mercs_net::msg::SlotLivery> {
    for d in designs {
        match &d.livery {
            Some(livery) => {
                kept.insert(d.slot, livery.clone());
            }
            None => {
                kept.remove(&d.slot);
            }
        }
    }
    kept
}

/// **Each pilot's remade Mech in his design's livery** (ADR 0287): the
/// actor of every slot told one, by the presentation's pilot it is, its
/// defaults filled in as a career's are (the company's scheme, the slot's
/// place for its number).
fn dress_pilots(client: &mut crate::Client, net: &NetPlay) {
    let own = usize::from(net.slot);
    let wearing: BTreeMap<usize, crate::remake::Wearing> = net
        .liveries
        .iter()
        .filter_map(|(&slot, livery)| {
            let pilot = presented_pilot(own, usize::from(slot));
            let actor = client.sim.runtime.pilots.get(pilot)?.actor_index?;
            Some((
                actor,
                (
                    livery
                        .scheme
                        .clone()
                        .unwrap_or_else(|| mercs_campaign::livery::COMPANY_SCHEME.to_owned()),
                    livery.number.unwrap_or(slot.saturating_add(1)),
                    livery.visor.clone(),
                ),
            ))
        })
        .collect();
    if let Some(mission) = client.remade.as_mut() {
        mission.pilots = wearing;
    }
}

/// The presentation's pilot for slot `p`, its own pilot `own` made pilot 0.
fn presented_pilot(own: usize, p: usize) -> usize {
    if p == own {
        0
    } else if p == 0 {
        own
    } else {
        p
    }
}

// ---------------------------------------------- the presentation's build

/// **The server's assembly, for the client's own build** of the copy: set
/// while `build_mission` runs for a net game and read by its hooks.
struct PendingBuild {
    beneath: BTreeMap<String, Vec<u8>>,
    occupants: Vec<mercs_assets::mission_runtime::Occupant>,
    /// Each seat's group (`mwm::own_groups`, ADR 0133): on a free-for-all
    /// map a seat past his start's first flies in a group of his own.
    groups: Vec<u8>,
    slot: usize,
    settings: MatchSettings,
    map: bool,
    /// Every slot's design the welcome named (protocol 30).
    designs: Vec<mercs_net::msg::SlotDesign>,
    /// The player's own soundtrack and loop.
    music: OwnMusic,
}

/// **The soundtrack and the loop a player chose for himself**: what a net
/// game plays him, whatever its host's career plays.
pub(crate) type OwnMusic = (
    mercs_campaign::ruleset::Soundtrack,
    mercs_campaign::ruleset::MusicLoop,
);

/// A shell's: its Options page's, a loaded career's or the title's.
pub(crate) fn own_music(shell: &mercs_shell::Shell) -> OwnMusic {
    let p = &shell.ruleset.presentation;
    (p.soundtrack, p.music_loop)
}

thread_local! {
    static PENDING: RefCell<Option<PendingBuild>> = const { RefCell::new(None) };
}

/// **The mission build's rules** (a hook): a net game's are the match's
/// ruleset with no override, drawn under the client's own presentation;
/// otherwise the flight's, as single player resolves them.
#[must_use]
pub(crate) fn rules(launch: Option<&mercs_campaign::career::Launch>) -> FlightRules {
    let own = crate::campaign::flight_rules(launch);
    PENDING.with(|p| match p.borrow().as_ref() {
        Some(build) => {
            let mut rules = build.settings.rules();
            rules.presentation = own.presentation;
            // **The music is the player's own choice**, not the host's
            // career's: the launch these come from is the host's. The levers
            // still win.
            let levers = crate::campaign::overrides_from_env();
            let (soundtrack, music_loop) = build.music;
            rules.presentation.soundtrack = levers.soundtrack.unwrap_or(soundtrack);
            rules.presentation.music_loop = levers.music_loop.unwrap_or(music_loop);
            rules
        }
        None => own,
    })
}

/// Whether the mission being built is a co-op match's copy (ADR 0222): the
/// build then makes the other pilots' cockpits for watching.
#[must_use]
pub(crate) fn building_coop() -> bool {
    PENDING.with(|p| {
        p.borrow()
            .as_ref()
            .is_some_and(|b| !b.settings.coop_people.is_empty())
    })
}

/// **The mission build's assembly** (a hook): single player's
/// `assembly::start`, or for a net game the server's (the map beneath the
/// archive, every seat, the match's options, friend and foe, a network
/// game's world), with the player's pilot made pilot 0.
pub(crate) fn start(
    bytes: &[u8],
    arguments: &[String],
    launch: Option<&mercs_campaign::career::Launch>,
    rules: &FlightRules,
    repairs: mercs_app::world_repairs::AssembleOptions,
    hooks: &mut dyn mercs_session::assembly::WorldHooks,
) -> Option<mercs_session::assembly::Started> {
    let pending = PENDING.with(|p| {
        p.borrow().as_ref().map(|b| {
            (
                b.beneath.clone(),
                b.occupants.clone(),
                b.groups.clone(),
                b.slot,
                b.settings.options,
                b.map,
                (!b.settings.coop_people.is_empty())
                    .then(|| (b.settings.launch.clone(), b.settings.coop_people.clone())),
                b.designs.clone(),
            )
        })
    });
    let Some((beneath, occupants, groups, slot, options, map, coop, designs)) = pending else {
        return mercs_session::assembly::start(bytes, arguments, launch, rules, repairs, hooks);
    };
    // **A co-op match** (ADR 0222): the copy started as the host starts it,
    // each person in their lance place with their chassis, the lance
    // friendly (the owner's pass 3: built as a plain net game, the guest's
    // Sentinel stood beside its lance mate's actor in the commander's
    // Commando's cockpit, and the commander was a red "Mech").
    let coop_match = coop.is_some();
    let mut started = if let Some((coop_launch, people)) = coop {
        let (started, _) =
            mercs_session::coop::start_coop(bytes, &coop_launch, &people, rules, repairs, hooks)?;
        started
    } else {
        mercs_session::assembly::start_on(
            bytes,
            &beneath,
            &[],
            launch,
            rules,
            repairs,
            &occupants,
            hooks,
        )?
    };
    let runtime = &mut started.runtime;
    runtime.set_match_options(options);
    if !coop_match {
        runtime.world.relations = Some(if map {
            mercs_sim::world::GroupRelations::every_group_hostile()
        } else {
            mercs_sim::world::GroupRelations::of_authored_sides(&runtime.world.authored_sides())
        });
        runtime.world.multiplayer = true;
        // Each seat in the group the server's assembly gives it, before the
        // slot's pilot is made pilot 0.
        mercs_session::net_game::give_seats_their_groups(runtime, &groups, &occupants);
    }
    // **Every pilot's Mech throws its parts when a section goes**
    // (`presented::Deaths`): the build's `configure` gives each pilot his
    // own chassis's throw lists, part boxes and pivot, the server's as the
    // copy's (ADR 0129; ADR 0120 copied the placements' lists here after the
    // build, which gave pilot 0 his alone).
    if slot != 0 && slot < runtime.pilots.len() {
        // The presentation reads the player as pilot 0: his record, and the
        // report's player, are the slot's.
        runtime.pilots.swap(0, slot);
        let report = &mut started.report;
        if slot < report.pilot_chassis.len() {
            report.pilot_chassis.swap(0, slot);
            report.player_chassis.clone_from(&report.pilot_chassis[0]);
        }
        if let Some(index) = runtime.pilots[0].actor_index
            && let Some(configuration) = report.actor_configurations.get(index)
        {
            report.player_configuration.clone_from(configuration);
        }
        report.player_group = runtime.pilots[0].group;
        println!(
            "net: the presentation's pilot 0 is slot {slot}'s ({})",
            report.player_chassis
        );
    }
    // **Every slot's design** (protocol 30), as the launch's Mech is seated:
    // before the build's configure and world, which arm it as the server's.
    seat_designs(
        &mut started.runtime,
        bytes,
        &designs,
        rules.durability,
        |p| presented_pilot(slot, p),
        "the presentation",
    );
    Some(started)
}

// --------------------------------------------------------------- the run

/// **Connect, build and fly** a net game in a window, to its end. Why it
/// could not start, or why the connection was lost in the match, is told
/// in a window of its own ([`net_notice`]) as well as on the console.
pub(crate) fn run(bytes: &[u8], path: &str, arguments: &[String], sound: crate::audio::SoundHost) {
    // winit makes one event loop a process: the game's window and the
    // notice's both run on it.
    let mut event_loop = match crate::new_event_loop() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("net: {error}");
            std::process::exit(1);
        }
    };
    let mut window = None;
    if let Err(notice) = net_args(arguments).map_err(Notice::from).and_then(|args| {
        run_inner(
            &mut event_loop,
            &mut window,
            false,
            bytes,
            path,
            args,
            sound,
        )
    }) {
        eprintln!("net: {}", notice.console());
        drop(window);
        net_notice::show(&mut event_loop, &notice);
        if std::env::var_os("MERCS_SUPERVISED").is_some()
            && notice.lines.iter().any(|s| s.contains("ADDONS"))
        {
            std::process::exit(crate::launcher_api::OPEN_ADDONS);
        }
        std::process::exit(1);
    }
}

/// **A net game from the title's MULTIPLAYER page** (ADR 0141): the
/// arguments `--connect` takes (`net_shell::Page::join`), on the shell's
/// event loop and in its window, which is handed back in `window` for the
/// shell to draw on again. Answers whether the player asked to close the
/// game, or why it could not start or was lost (the page tells it, where
/// the command line opens [`net_notice`]'s window).
pub(crate) fn play(
    event_loop: &mut winit::event_loop::EventLoop<()>,
    window: &mut Option<std::sync::Arc<winit::window::Window>>,
    bytes: &[u8],
    path: &str,
    arguments: &[String],
    sound: crate::audio::SoundHost,
    music: OwnMusic,
) -> Result<bool, Notice> {
    let outcome = if arguments == ["--confirm-seat"] {
        let mut offer = crate::net_shell::with(|page| page.offer.take()).ok_or_else(|| {
            Notice::from("The seat offer expired.").because(Phase::Review, Reason::SeatUnavailable)
        })?;
        offer.args.music = Some(music);
        enter_match(event_loop, window, true, bytes, path, offer, sound)
    } else {
        net_args(arguments)
            .map_err(Notice::from)
            .and_then(|mut args| {
                args.music = Some(music);
                run_inner(event_loop, window, true, bytes, path, args, sound)
            })
    };
    if let Err(notice) = &outcome {
        eprintln!("net: {}", notice.console());
    }
    outcome
}

/// Connect, build and fly, in `window` if there is one; with `shell`, from
/// the title's page, the window is handed back there afterwards. Whether
/// the player asked to close the game, or why not.
fn run_inner(
    event_loop: &mut winit::event_loop::EventLoop<()>,
    window: &mut Option<std::sync::Arc<winit::window::Window>>,
    shell: bool,
    bytes: &[u8],
    path: &str,
    args: NetArgs,
    sound: crate::audio::SoundHost,
) -> Result<bool, Notice> {
    let Some(offer) = seat_or_offer(bytes, args, shell)? else {
        return Ok(false);
    };
    enter_match(event_loop, window, shell, bytes, path, offer, sound)
}

/// **The join up to the match's window**: the seat asked for. From the
/// title's page with the seat to be reviewed, the offer is left on the page
/// with its connection held (its password dropped) and `None` is answered;
/// otherwise the offer, to fly.
fn seat_or_offer(bytes: &[u8], args: NetArgs, shell: bool) -> Result<Option<SeatOffer>, Notice> {
    let review = shell && args.shell && crate::net_shell::with(|page| page.review_seat);
    let mut offer = request_seat(bytes, args, review)?;
    if offer.review {
        offer.args.password = None;
        crate::net_shell::with(|page| page.offer = Some(offer));
        return Ok(None);
    }
    Ok(Some(offer))
}

/// **Ask the server for a seat**, each failure diagnosed where it happens
/// and timed from the start of the attempt (item 22).
fn request_seat(bytes: &[u8], args: NetArgs, review: bool) -> Result<SeatOffer, Notice> {
    let started = Instant::now();
    request_seat_inner(bytes, args, review)
        .map_err(|notice| notice.timed(Phase::Seat, started.elapsed()))
}

fn request_seat_inner(bytes: &[u8], args: NetArgs, review: bool) -> Result<SeatOffer, Notice> {
    println!("net: build {BUILD}");
    let (server, found) = match (&args.server, args.find) {
        (Some(address), _) => (
            mercs_net::book::parse_address(address).map_err(|e| {
                Notice::from(format!("--connect {address}: {e}"))
                    .because(Phase::Address, Reason::BadAddress)
            })?,
            None,
        ),
        (None, Some(seconds)) => {
            let (at, fingerprint) = find(seconds)
                .map_err(|e| Notice::from(e).because(Phase::Finding, Reason::NoGameFound))?;
            (at, Some(fingerprint))
        }
        (None, None) => {
            return Err(Notice::from("--connect <host[:port]> or --find [seconds]")
                .because(Phase::Address, Reason::BadAddress));
        }
    };
    // **A direct connect pins the certificate on first use**
    // (`mercs_net::book`): the address typed, with no `--fingerprint`, is
    // looked up in the client's book of servers; a server it knows must
    // present the certificate it presented before.
    let mut book = Book::open();
    let direct = args
        .server
        .as_deref()
        .filter(|_| args.fingerprint.is_none());
    if let Some(address) = direct
        && args.forget_certificate
    {
        let _ = book.servers.forget_fingerprint(address);
        println!("net: the certificate pinned for {address} forgotten");
    }
    let pinned = direct.and_then(|address| book.servers.fingerprint(address));
    // **A listed server reached already** by the MULTIPLAYER page (its
    // way in, through the host's router if need be: ADR 0160), or here
    // from the command line.
    let reached = args.server.as_deref().and_then(take_reached);
    let reached = match (reached, &args.listed, args.fingerprint) {
        (Some(r), _, _) => Some(r),
        (None, Some(id), Some(fingerprint)) => Some(reach_listed(
            id,
            server,
            fingerprint,
            TransportOptions {
                link: args.link,
                ..TransportOptions::default()
            },
        )?),
        _ => None,
    };
    // **Each address in turn** (`--connect-also`): a found game's next one
    // when the first does not answer.
    let (server, client) = if let Some(reached) = reached {
        reached
    } else {
        match connect_first(
            std::iter::once(server).chain(args.also.iter().copied()),
            args.fingerprint.or(found).or(pinned),
            TransportOptions {
                link: args.link,
                ..TransportOptions::default()
            },
            |e| pinned.is_some() && mercs_net::transport::certificate_refused(e),
        ) {
            Ok(connected) => connected,
            Err(Unreached::GaveUp) => {
                let fingerprint = pinned.expect("given up only on a pinned certificate");
                return Err(certificate_changed_notice(
                    direct.unwrap_or_default(),
                    &fingerprint,
                    &book,
                ));
            }
            Err(Unreached::Failed(failed)) => return Err(unreachable_notice(&failed)),
        }
    };
    println!(
        "net: connected to {server} in {:.1} ms, certificate {}",
        client.connect_time().as_secs_f64() * 1000.0,
        mercs_net::identity::hex(&client.server_fingerprint())
    );
    if let Some(address) = direct {
        println!(
            "net: {}",
            if pinned.is_some() {
                format!("the certificate is the one pinned for {address}")
            } else {
                format!("the certificate pinned for {address} on first use")
            }
        );
        let _ = book.servers.used(address, "", client.server_fingerprint());
        book.save();
    }
    let identity = identity();
    let name = args
        .name
        .clone()
        .unwrap_or_else(|| default_name(&identity.public_key()));
    let content = mercs_server::content_offer()
        .map_err(|e| Notice::new("Check ADDONS", [e]).because(Phase::Content, Reason::Addons))?;
    content.preflight(&client).map_err(|e| {
        Notice::new("Cannot join this match", [e]).because(Phase::Content, Reason::ContentMismatch)
    })?;
    println!("net: joining as {name:?}");
    client.send_reliable(
        ClientReliable::Hello(Box::new(ClientHello {
            protocol: PROTOCOL_VERSION,
            build: BUILD.to_owned(),
            addons: content.digest,
            prj_hash: mercs_net::identity::sha256(bytes),
            display_name: name,
            mech: args.mech.clone().unwrap_or_default(),
            public_key: identity.public_key(),
            proof: identity.prove(&client.keying_material()),
            password: mercs_net::identity::password_proof(
                &client.keying_material(),
                args.password.as_deref().unwrap_or(""),
            ),
            design: join_design(),
        }))
        .encode(),
    );
    if let Some(mech) = &args.mech {
        println!("net: asking for the {mech}");
    }
    let welcome = welcome(&client, args.shell)?;
    let slot = usize::from(welcome.slot);
    let settings = MatchSettings::decode(&welcome.launch).map_err(|e| {
        Notice::from(format!("the welcome's match: {e}"))
            .because(Phase::Seat, Reason::SeatUnavailable)
    })?;
    println!(
        "net: welcomed to {} as slot {slot} at tick {} ({} seats named)",
        welcome.map,
        welcome.tick,
        welcome.seats.len()
    );
    // **A watcher's place** (every pilot's seat taken): the client builds
    // and predicts a pilot's Mech, and a watcher has none (the gaps' watcher
    // crash: the predictor asserted the slot is a pilot's). Until watching
    // has its view, he is told and leaves.
    if welcome.watching() {
        client.disconnect("this client has no watcher's view yet");
        return Err(Notice::new(
            "The match is full",
            [
                match welcome.pilot_slots {
                    1 => "Its one pilot seat is taken.".to_owned(),
                    n => format!("Every one of its {n} pilot seats is taken."),
                },
                "The server offered a watcher's place, and this client cannot watch a \
                 match yet."
                    .to_owned(),
                "Join again when a seat is free.".to_owned(),
            ],
        )
        .because(Phase::Seat, Reason::NoFreeSeat));
    }

    let requested = args.mech.clone().unwrap_or_default();
    let review = review && settings.coop_people.is_empty();
    let offered = if !review {
        String::new()
    } else if let Some(seat) = welcome.seats.get(slot) {
        seat.configuration.clone()
    } else if welcome.seats.is_empty() {
        // Scripted scenes don't carry a map seat list. Resolve the exact
        // actor from the authenticated launch with the server's own helper.
        let unseated = |why: &str| Notice::from(why).because(Phase::Seat, Reason::SeatUnavailable);
        let built = mercs_session::net_game::assemble_scene(bytes, &settings, slot + 1)
            .ok_or_else(|| unseated("The scene could not assign your seat."))?;
        mercs_server::world_view::slot_mechs(&built.session, &built.report)
            .get(slot)
            .cloned()
            .ok_or_else(|| unseated("The host returned an invalid slot."))?
    } else {
        return Err(
            Notice::from("No such seat in this map.").because(Phase::Seat, Reason::SeatUnavailable)
        );
    };
    Ok(SeatOffer {
        client,
        welcome,
        args,
        requested,
        offered,
        review,
        server: server.to_string(),
    })
}

/// **A seat held for review, for `--selftest-net-shell`'s stills** (item
/// 31): a match host on the loopback (bet1scn1, one Catapult seat), the
/// page's own JOIN to it asking for `mech`, and the offer left on the page
/// as a join from the title leaves it. The host is answered, for the caller
/// to stop once its still is taken.
pub(crate) fn review_offer(
    bytes: &[u8],
    mech: &str,
) -> Result<mercs_server::host::HostHandle, String> {
    use mercs_server::host::{self, HostConfig};
    let ruleset = mercs_campaign::ruleset::Ruleset::ENHANCED;
    let settings = mercs_server::match_settings(bytes, "bet1scn1", "cat00std", ruleset)
        .ok_or("the Catapult's configuration is not in the archive")?;
    let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 1)
        .ok_or("the match did not assemble")?
        .session;
    let terms = mercs_net::msg::HandshakeTerms {
        build: host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut config = HostConfig::new(SocketAddr::from(([127, 0, 0, 1], 0)), terms);
    config.map = "bet1scn1".to_owned();
    config.launch = settings.encode();
    config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
    config.watchers = 0;
    let host = host::start(config, session).map_err(|e| e.to_string())?;
    let at = host.local_addr();
    crate::net_shell::with(|page| {
        page.address = at.to_string();
        page.typed_address();
        if let Some(i) = page.mechs.iter().position(|m| m.configuration == mech) {
            page.mech = i;
        }
        page.review_seat = true;
        page.join();
        let _ = page.joining();
    });
    let outcome = crate::net_shell::take_join()
        .ok_or_else(|| "no join was pressed".to_owned())
        .and_then(|arguments| net_args(&arguments))
        .and_then(|args| seat_or_offer(bytes, args, true).map_err(|n| n.console()));
    match outcome {
        Ok(None) => Ok(host),
        Ok(Some(_)) => {
            host.stop();
            Err("the join did not wait for its review".to_owned())
        }
        Err(why) => {
            host.stop();
            Err(why)
        }
    }
}

/// The server holds the seat until Ready or disconnect. Keep the actual
/// connection and Welcome together so consent can't race a second allocation.
pub(crate) struct SeatOffer {
    client: NetClient,
    welcome: ServerWelcome,
    args: NetArgs,
    pub requested: String,
    pub offered: String,
    pub server: String,
    review: bool,
}
impl SeatOffer {
    pub fn changed(&self) -> bool {
        seat_changed(&self.requested, &self.offered)
    }
    pub fn map(&self) -> &str {
        &self.welcome.map
    }
    pub fn declined(self) {
        self.client.disconnect("pilot declined the seat");
    }
    pub fn lost(&self) -> Option<Notice> {
        while let Some(event) = self.client.poll() {
            match event {
                NetEvent::Disconnected { reason, .. } => {
                    return Some(
                        lost_notice("Seat offer ended", &reason)
                            .because(Phase::Review, Reason::Lost(Lost::of(&reason))),
                    );
                }
                NetEvent::Reliable { bytes, .. } => {
                    if let Ok(ServerReliable::Refusal(r)) = ServerReliable::decode(&bytes) {
                        return Some(
                            refusal_notice(&r, true)
                                .because(Phase::Review, Reason::Refused(r.reason)),
                        );
                    }
                }
                _ => {}
            }
        }
        None
    }
}

fn enter_match(
    event_loop: &mut winit::event_loop::EventLoop<()>,
    window: &mut Option<std::sync::Arc<winit::window::Window>>,
    shell: bool,
    bytes: &[u8],
    path: &str,
    offer: SeatOffer,
    sound: crate::audio::SoundHost,
) -> Result<bool, Notice> {
    if offer.review
        && let Some(why) = offer.lost()
    {
        return Err(why);
    }
    // The window's loop turns while the match is assembled (Linux, ADR
    // 0315), so the desktop finds the game answering; nothing of the
    // connection to the server is read or sent by it.
    let breathing = crate::flight_loading::Breathing::new(event_loop);
    let client = build_match(bytes, path, offer, sound)?;
    let mut app = crate::App::new(client, window.take(), None);
    // From the title's page, *Abort mission* leaves for it (ADR 0141).
    app.shell_behind = shell;
    println!("net: Space asks to be seated again when the server offers it; Esc then quit leaves");
    #[cfg(target_os = "linux")]
    app.fill_ahead();
    breathing.end();
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
    {
        use crate::RunOnScreen;
        if let Err(error) = event_loop.run_app_on_screen(&mut app) {
            eprintln!("the event loop stopped: {error}");
        }
    }
    let lost = app.client.net.as_ref().and_then(|net| net.lost());
    if let Some(net) = app.client.net.as_mut() {
        net.leave();
    }
    // The host's figures, as a flight's close prints them: what the
    // requests became (opened, out of range, refused, never found), and
    // with `MERCS_AUDIO_CENSUS` each resource's.
    println!("audio: {}", app.client.sound.summary());
    if crate::audio_census_wanted() {
        print!("{}", app.client.sound.census_report());
    }
    if let Some(device) = app.hardware.take() {
        crate::hardware::gpu_wait::release(device, "tearing the net game's device down");
    }
    let quit = app.quit_requested;
    // The window goes back to the shell; from the command line it closes
    // before a notice opens.
    *window = crate::campaign::reusable(app.window.take()).filter(|_| shell);
    drop(app);
    match lost {
        Some(reason) => Err(
            lost_notice("The connection to the server was lost", &reason)
                .because(Phase::Match, Reason::Lost(Lost::of(&reason))),
        ),
        None => Ok(quit),
    }
}

/// **The seat taken**: the match built from the welcome twice, the ready
/// sent, and the client that flies it, with no window yet.
fn build_match(
    bytes: &[u8],
    path: &str,
    offer: SeatOffer,
    sound: crate::audio::SoundHost,
) -> Result<crate::Client, Notice> {
    let SeatOffer {
        client,
        welcome,
        args,
        offered,
        review,
        ..
    } = offer;
    let settings =
        MatchSettings::decode(&welcome.launch).map_err(|e| format!("the welcome's match: {e}"))?;
    let slot = usize::from(welcome.slot);
    // The prediction's sandbox, as the bot builds it.
    let started = Instant::now();
    let map = if welcome.seats.is_empty() {
        None
    } else {
        let (map, hash) = mercs_server::find_map_in(Path::new(path), &welcome.map, bytes)
            .map_err(|e| Notice::from(e).because(Phase::Content, Reason::MapDiffers))?;
        if hash != welcome.mwm_hash {
            return Err(Notice::new(
                "Could not join the match",
                [
                    format!("Your copy of the map {} is not the server's.", welcome.map),
                    "Check your local Missions files and active ADDONS profile against the host."
                        .to_owned(),
                ],
            )
            .because(Phase::Content, Reason::MapDiffers));
        }
        Some(map)
    };
    let seats = seats_of(&welcome);
    crate::flight_loading::breathe();
    let mut sandbox = {
        let _seal = mercs_session::levers::Seal::new();
        match &map {
            // A scene: a co-op mission when the settings say so (ADR 0222).
            None => mercs_session::net_game::assemble_scene(bytes, &settings, slot + 1),
            Some(map) => mercs_session::net_game::assemble_map(bytes, &settings, map, &seats),
        }
    }
    .ok_or("the match does not assemble here")?;
    crate::flight_loading::breathe();
    // **Every slot's design, as the server seated it** (protocol 30), the
    // player's own among them, before the prediction starts.
    let durability = settings.rules().durability;
    seat_designs(
        &mut sandbox.session.runtime,
        bytes,
        &welcome.designs,
        durability,
        |p| p,
        "the prediction",
    );
    crate::flight_loading::breathe();
    // **The welcome's remade terrain sheets** (ADR 0251): read from this
    // client's own folders and installed in the prediction's copy as the
    // server installed them; the ready names what was installed. None
    // where the welcome names none, whatever this client's levers say.
    let sheets = mercs_server::launch::join_sheets(
        bytes,
        &settings,
        &mut sandbox,
        &crate::world_assets::roots(),
        &welcome.packages,
    );
    if !welcome.packages.is_empty() {
        for line in sheets.read_report.iter().chain(&sheets.done.report) {
            println!("net: sheets: {line}");
        }
        let unmatched = sheets.unmatched(&welcome.packages);
        if !unmatched.is_empty() {
            client.disconnect("this client does not hold the match's terrain packages");
            return Err(packages_notice(&unmatched, &sheets.roots)
                .because(Phase::Content, Reason::PackagesDiffer));
        }
    }
    crate::flight_loading::breathe();
    let mut predictor = Predictor::new(sandbox.session, slot, Smoothing::default());
    crate::flight_loading::breathe();
    predictor.build_relief_ahead(RELIEF_AHEAD_METRES);
    crate::flight_loading::breathe();
    println!(
        "net: the prediction's sandbox in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    // The presentation's copy, through the client's own build.
    let mut beneath = BTreeMap::new();
    let (occupants, groups) = match &map {
        None => (
            vec![mercs_assets::mission_runtime::Occupant::Pilot; slot + 1],
            Vec::new(),
        ),
        Some(map) => {
            map.seat(&mut beneath, &seats)
                .map_err(|e| format!("{}: {e}", map.id))?;
            (
                vec![mercs_assets::mission_runtime::Occupant::Pilot; seats.len()],
                mercs_assets::mwm::own_groups(&seats, map.free_for_all()),
            )
        }
    };
    PENDING.with(|p| {
        *p.borrow_mut() = Some(PendingBuild {
            beneath,
            occupants,
            groups,
            slot,
            settings: settings.clone(),
            map: map.is_some(),
            designs: welcome.designs.clone(),
            music: args.music.unwrap_or_else(crate::launcher_api::own_music),
        });
    });
    // **The presentation collides with and draws the welcome's sheets
    // alone** (ADR 0251): the prediction's set pinned, as a replay pins its
    // recording's, and the world assets told the net game's set, so no
    // single-player lever (`MERCS_WORLD_ASSETS=remade`) makes the copy
    // collide or draw otherwise than server and prediction.
    sheet_collision::pin(Some(
        sheets
            .done
            .records
            .iter()
            .map(|r| sheet_collision::RecordedSheet::of(r, sheets.done.chunk_triangles))
            .collect(),
    ));
    crate::world_assets::net_sheets(
        sheets
            .done
            .records
            .iter()
            .map(|r| (r.poly.clone(), r.key.clone()))
            .collect(),
    );
    let built = {
        let _seal = mercs_session::levers::Seal::new();
        crate::build_mission(bytes, path, &[], None, Some(&settings.launch), sound)
    };
    sheet_collision::pin(None);
    PENDING.with(|p| *p.borrow_mut() = None);
    let mut built = built.ok_or_else(|| {
        Notice::from("the match's presentation does not build")
            .because(Phase::Seat, Reason::SeatUnavailable)
    })?;
    println!(
        "net: the match built in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    if review && !offered.eq_ignore_ascii_case(&built.client.player_configuration) {
        client.disconnect("offered seat and local configuration differ");
        return Err(Notice::new(
            "Seat mismatch",
            [format!(
                "The server offered {offered}, but the local configuration is {}. Reconnect to review the seat.",
                built.client.player_configuration
            )],
        )
        .because(Phase::Seat, Reason::SeatUnavailable));
    }
    // Ready: the client holds the map, and the sheets it installed.
    client.send_reliable(
        ClientReliable::Ready(ClientReady {
            mwm_hash: welcome.mwm_hash,
            packages: sheets.ready.clone(),
        })
        .encode(),
    );
    let runtime = &built.client.sim.runtime;
    let table = net_puppet::table(runtime);
    let own = runtime.shot_source(0);
    println!(
        "net: {} actors in the copy, the player's Mech {own}",
        table.len()
    );
    built.client.sim.flight_recording = None;
    let mech_note = mech_note(args.mech.as_deref(), &built.client.player_configuration);
    // A server that seats designs may seat another's in the match: the
    // archive kept to build it (protocol 30); a stock-only server's match
    // keeps none.
    let design_archive = welcome
        .custom_designs
        .then(|| std::sync::Arc::new(bytes.to_vec()));
    let mut play = NetPlay::new(client, welcome, predictor, table, own, args);
    play.design_archive = design_archive;
    play.durability = durability;
    if !settings.coop_people.is_empty() {
        play.coop = Some(crate::mission_menu::Coop::Guest);
    }
    if slot == 0 && !settings.coop_people.is_empty() {
        let fingerprint = play.net.server_fingerprint();
        let (objectives, flies_again) = crate::coop_host::with(|host| {
            let mission = host
                .lobby()?
                .mission()
                .filter(|mission| mission.fingerprint() == fingerprint)?;
            Some((mission.objectives(), mission.flies_again()))
        })
        .unwrap_or_default();
        play.objectives = objectives;
        play.coop = Some(crate::mission_menu::Coop::Commander { flies_again });
    }
    built.client.net = Some(Box::new(play));
    if let (Some(note), Some(net)) = (mech_note, built.client.net.as_mut()) {
        println!("net: {note}");
        net.notes.push(note);
    }
    Ok(built.client)
}

fn seat_changed(asked: &str, actual: &str) -> bool {
    !asked.is_empty() && !asked.eq_ignore_ascii_case(actual)
}
#[cfg(test)]
#[test]
fn substitute_requires_explicit_confirmation_before_ready() {
    assert!(!seat_changed("tbr00std", "TBR00STD"));
    assert!(!seat_changed("", "cmd00std"));
    assert!(seat_changed("tbr00std", "tbr01std"));
}

#[cfg(test)]
#[test]
#[ignore = "requires an isolated loopback test server and MERCS_PRJ"]
fn review_a_real_server_offer_before_ready() {
    let endpoint = std::env::var("MERCS_TEST_SEAT").unwrap();
    let address: std::net::SocketAddr = endpoint.parse().unwrap();
    assert!(address.ip().is_loopback());
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let join = || {
        net_args(&[
            "--connect".into(),
            endpoint.clone(),
            "--net-shell".into(),
            "--mech".into(),
            "cmd00std".into(),
        ])
        .unwrap()
    };
    let request = || request_seat(&bytes, join(), true);
    if std::env::var_os("MERCS_TEST_FULL").is_some() {
        let Err(why) = request() else {
            panic!("A full game admitted another player")
        };
        println!("{}", why.console());
        assert!(why.console().to_lowercase().contains("full") || why.console().contains("taken"));
        return;
    }
    let first = request().unwrap();
    assert!(first.changed());
    println!(
        "{} requested, {} offered. Declining.",
        first.requested, first.offered
    );
    first.declined();
    std::thread::sleep(Duration::from_millis(500));
    let offer = request().unwrap();
    assert!(offer.changed());
    assert!(offer.lost().is_none());
    crate::net_shell::with(|page| {
        page.offer = Some(offer);
        page.accept_seat();
    });
    assert_eq!(crate::net_shell::take_join().unwrap(), ["--confirm-seat"]);
    let accepted = crate::net_shell::with(|page| page.offer.take().unwrap());
    accepted.client.send_reliable(
        ClientReliable::Ready(ClientReady {
            mwm_hash: accepted.welcome.mwm_hash,
            packages: Vec::new(),
        })
        .encode(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(NetEvent::Datagram { .. }) = accepted.client.wait(Duration::from_millis(200)) {
            println!("READY confirmed by the server for {}", accepted.offered);
            std::thread::sleep(Duration::from_secs(4));
            accepted.client.disconnect("local review complete");
            return;
        }
    }
    panic!("no server snapshot after Ready");
}

/// **What the player is told of his Mech** at the match's start (ADR
/// 0141): nothing when he asked for none or flies the one he asked for;
/// otherwise that the server had no free seat in it, and what he flies.
fn mech_note(asked: Option<&str>, flies: &str) -> Option<String> {
    let asked = asked?.trim();
    let flies = flies.trim();
    // By the chassis's name where the designations table knows it.
    let named = |c: &str| match crate::designations::chassis_name(c) {
        Some(name) => format!("{name} ({c})"),
        None => c.to_owned(),
    };
    (!asked.is_empty() && !asked.eq_ignore_ascii_case(flies)).then(|| {
        format!(
            "No free seat flies the {}: the server seated you in its {}.",
            named(asked),
            named(flies)
        )
    })
}

/// **A connection the MULTIPLAYER page made** (ADR 0160): the address
/// `--connect` names, where it connected and the connection, for
/// [`run_inner`] to take.
type Reached = (String, SocketAddr, NetClient);
static REACHED: std::sync::Mutex<Option<Reached>> = std::sync::Mutex::new(None);

/// Keep the page's connection for the join it starts.
pub(crate) fn hand_over(address: &str, at: SocketAddr, client: NetClient) {
    *REACHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((address.to_owned(), at, client));
}

/// The page's connection to `address`, if it made one.
fn take_reached(address: &str) -> Option<(SocketAddr, NetClient)> {
    let mut slot = REACHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match slot.take() {
        Some((a, at, client)) if a == address => Some((at, client)),
        other => {
            *slot = other;
            None
        }
    }
}

/// **The way in to a listed server** (ADR 0160): directly, then through
/// its host's router, each stage on the console; a failure in plain words.
pub(crate) fn reach_listed(
    id: &str,
    endpoint: SocketAddr,
    fingerprint: [u8; 32],
    options: TransportOptions,
) -> Result<(SocketAddr, NetClient), Notice> {
    reach_listed_with(id, endpoint, fingerprint, options, &mut |stage| {
        println!("net: {}", stage.said());
    })
}

/// [`reach_listed`], each stage told to `progress`.
pub(crate) fn reach_listed_with(
    id: &str,
    endpoint: SocketAddr,
    fingerprint: [u8; 32],
    options: TransportOptions,
    progress: &mut dyn FnMut(mercs_master::reach::Stage),
) -> Result<(SocketAddr, NetClient), Notice> {
    let master = mercs_master::Master::from_env();
    if let Err(e) = &master {
        println!("net: no master to ask ({e}); a direct connection only");
    }
    mercs_master::reach::connect(
        master.as_ref().ok(),
        id,
        endpoint,
        fingerprint,
        options,
        &mercs_master::reach::ReachOptions::default(),
        progress,
    )
    .map_err(|e| {
        println!("net: {e}");
        if matches!(&e, mercs_master::reach::ReachError::Direct(d) if mercs_net::transport::certificate_refused(d))
        {
            Notice::new(
                "Could not reach the server",
                ["The server's certificate is not the one the master lists for it.".to_owned()],
            )
            .because(Phase::Certificate, Reason::CertificateNotListed)
        } else {
            Notice::new("Could not reach the server", [e.plain()])
                .because(Phase::Connecting, Reason::NoReply)
        }
    })
}

/// Why [`connect_first`] connected to none.
enum Unreached {
    /// Each address and what came of it, in order.
    Failed(Vec<String>),
    /// An error the caller gives up on at once (a pinned certificate
    /// refused), no later address tried.
    GaveUp,
}

/// **The first of `addresses` that answers**, tried in order, and its
/// connection; an error `give_up` names stops the trying.
fn connect_first(
    addresses: impl IntoIterator<Item = SocketAddr>,
    fingerprint: Option<[u8; 32]>,
    options: TransportOptions,
    give_up: impl Fn(&std::io::Error) -> bool,
) -> Result<(SocketAddr, NetClient), Unreached> {
    let mut failed = Vec::new();
    for at in addresses {
        match NetClient::connect(at, fingerprint, options) {
            Ok(client) => return Ok((at, client)),
            Err(e) if give_up(&e) => return Err(Unreached::GaveUp),
            Err(e) => {
                println!("net: connecting to {at}: {e}");
                failed.push(format!("{at}: {e}"));
            }
        }
    }
    Err(Unreached::Failed(failed))
}

/// **Ask the selected game's own address once whether it answers** (item
/// 22's CHECK AGAIN, on the page's thread for it): the connection opened
/// with the certificate on record for it and closed again at once. No
/// hello is sent, so no seat is asked for or held; nothing but that one
/// address is contacted; the book of servers is read and never written,
/// so no certificate is recorded or forgotten. Limited to the page's
/// [`crate::net_shell::RECHECK_LIMIT`].
pub(crate) fn probe(
    target: &crate::net_shell::Target,
    cancel: &std::sync::atomic::AtomicBool,
) -> crate::net_diagnosis::Recheck {
    use crate::net_diagnosis::Recheck;
    use crate::net_shell::Target;
    let parsed = |text: &str| mercs_net::book::parse_address(text).ok();
    let (address, fingerprint) = match target {
        Target::Found(at, fingerprint, _) => (Some(at[0]), Some(*fingerprint)),
        Target::Pinned(text, fingerprint, _) => (parsed(text), *fingerprint),
        Target::Address(text) => (parsed(text), Book::open().servers.fingerprint(text)),
    };
    let Some(address) = address else {
        return Recheck::BadAddress;
    };
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Recheck::NoReply;
    }
    let options = TransportOptions {
        idle_timeout: crate::net_shell::RECHECK_LIMIT,
        ..TransportOptions::default()
    };
    match NetClient::connect(address, fingerprint, options) {
        Ok(client) => {
            let took = client.connect_time();
            client.disconnect("reachability check");
            Recheck::Answered(took)
        }
        Err(e) if mercs_net::transport::certificate_refused(&e) => Recheck::CertificateDiffers,
        Err(_) => Recheck::NoReply,
    }
}

/// **No address answered**, as the player is told it: each address tried
/// and what came of it, in order.
fn unreachable_notice(failed: &[String]) -> Notice {
    Notice::new(
        "Could not reach the server",
        [
            format!("Connecting to {}.", failed.join("; then to ")),
            "Check the address, and that the host's server is running and \
             reachable through their firewall (UDP)."
                .to_owned(),
        ],
    )
    .because(Phase::Connecting, Reason::NoReply)
}

/// **A refusal as the player is told it**: what the server refused, its
/// particulars (which builds, which name, how many seats) and what to do.
pub(crate) fn refusal_notice(refusal: &Refusal, shell: bool) -> Notice {
    let hint = match refusal.reason {
        RefuseReason::Protocol | RefuseReason::Build => {
            "Both computers must run OpenMercs built from the same commit."
        }
        RefuseReason::Archive => "Play from a copy of the host's game files.",
        RefuseReason::Map => {
            "Copy the host's map file into the Missions folder beside your MW2.PRJ."
        }
        RefuseReason::Full => "Join again when a seat is free.",
        RefuseReason::BadName if shell => "Choose another callsign.",
        RefuseReason::BadName => "Start the game with --name and another name.",
        RefuseReason::Password if shell => "Type the host's password in the page's Password field.",
        RefuseReason::Password => "Start the game with --net-password and the host's password.",
        RefuseReason::Design if shell => "Fly its base, or choose another Mech.",
        RefuseReason::Design => "Join with the design's base (--mech) and no design.",
        RefuseReason::Packages | RefuseReason::Identity | RefuseReason::Banned => "",
    };
    let detail = match refusal.detail.trim() {
        "" => String::new(),
        detail => format!("({detail})"),
    };
    Notice::new(
        "The server refused to seat you",
        [refusal.reason.explain().to_owned(), detail, hint.to_owned()],
    )
    .because(Phase::Handshake, Reason::Refused(refusal.reason))
}

/// **The welcome's remade sheets this client does not hold as the server
/// does** (ADR 0251), as the player is told it before it would be refused
/// for them (`RefuseReason::Packages`): which sheets, missing or of other
/// collision, and the folders searched.
fn packages_notice(
    unmatched: &[(&mercs_net::msg::PackageHash, bool)],
    roots: &[std::path::PathBuf],
) -> Notice {
    let named = |p: &mercs_net::msg::PackageHash| match p.name.split_once('-') {
        Some((poly, key)) => format!("{poly} ({}…)", key.get(..8).unwrap_or(key)),
        None => p.name.clone(),
    };
    let list = |other: bool| {
        unmatched
            .iter()
            .filter(|(_, o)| *o == other)
            .map(|(p, _)| named(p))
            .collect::<Vec<_>>()
    };
    let (differ, missing) = (list(true), list(false));
    let mut lines = vec![RefuseReason::Packages.explain().to_owned()];
    if !missing.is_empty() {
        lines.push(format!("Not found here: {}.", missing.join(", ")));
    }
    if !differ.is_empty() {
        lines.push(format!(
            "Found here, but not the server's take: {}.",
            differ.join(", ")
        ));
    }
    lines.push(format!(
        "Searched {} ({}).",
        roots
            .iter()
            .map(|r| r.display().to_string())
            .collect::<Vec<_>>()
            .join("; "),
        crate::world_assets::DIR_LEVER
    ));
    lines.push(format!(
        "Name the host's packages folder first in {}, or ask the host to start the server \
         without --packages.",
        crate::world_assets::DIR_LEVER
    ));
    Notice::new("Could not join the match", lines)
}

/// **A lost connection as the player is told it**, from the transport's
/// reason (QUIC's: `timed out`, `closed by peer: <why> (code N)`, `reset by
/// peer`), under `title`.
fn lost_notice(title: &str, reason: &str) -> Notice {
    let said = if reason == "timed out" {
        "The server stopped answering: it may have stopped, or the network between \
         you failed."
            .to_owned()
    } else if let Some(why) = reason.strip_prefix("closed by peer: ") {
        let why = why.rsplit_once(" (code ").map_or(why, |(why, _)| why);
        format!("The server closed the connection: {why}.")
    } else if reason == "reset by peer" {
        "The server no longer knows this connection: it may have restarted.".to_owned()
    } else {
        format!("The connection ended: {reason}.")
    };
    Notice::new(title, [said])
}

/// The welcome, or why there is none.
fn welcome(client: &NetClient, shell: bool) -> Result<ServerWelcome, Notice> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Notice::new(
                "Could not join the match",
                ["The server did not answer the join within 10 s.".to_owned()],
            )
            .because(Phase::Handshake, Reason::NoWelcome));
        }
        match client.wait(left) {
            Some(NetEvent::Reliable { bytes, .. }) if !bytes.is_empty() => {
                match ServerReliable::decode(&bytes) {
                    Ok(ServerReliable::Welcome(w)) => return Ok(w),
                    Ok(ServerReliable::Refusal(r)) => return Err(refusal_notice(&r, shell)),
                    _ => {}
                }
            }
            Some(NetEvent::Disconnected { reason, .. }) => {
                return Err(lost_notice("Could not join the match", &reason)
                    .because(Phase::Handshake, Reason::Lost(Lost::of(&reason))));
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------- the game

/// One second's figures, for the line a second.
#[derive(Debug, Default, Clone, Copy)]
struct Second {
    snapshots: u64,
    missed: u64,
    stamped: u64,
    agreed: u64,
    corrections: u64,
    fires: u64,
    impacts: u64,
    drawn: usize,
    parked: usize,
    extrapolated: u64,
    held: u64,
    /// The nearest other actor drawn: its id, metres away, and degrees off
    /// the player's torso facing.
    nearest: Option<(ActorId, f32, f32)>,
    /// The locked actor: its id, its class (`ChassisSpec::actor_class`),
    /// and how far its world record and its Mech stand from the player,
    /// metres; the two agree when the record follows it (the target box,
    /// the pane's range).
    lock: Option<(ActorId, i32, f32, f32)>,
    /// The ticks the server stepped with this client's input repeated
    /// (late or lost) this second (`Snapshot::input_repeats`'s rise).
    repeats: u32,
    /// Start-up cues the player heard of his own Mech.
    startups: u64,
    /// What the copy asked to hear of the shots (`net_shots::HeardCounts`).
    heard: net_shots::HeardCounts,
    /// The longest gap between two frames this second, and how many
    /// frames came later than the clock's send interval covers.
    frame_max: Duration,
    late_frames: u64,
}

/// **What reached him of his own Mech this second** (ADR 0117's
/// instrument): the blows the copy presented, the prediction's own jolts,
/// his shots by weapon as the prediction fired them and as the server's
/// fire events say, and the cues the server told him.
#[derive(Debug, Default, Clone)]
struct HisSecond {
    /// On the copy's pilot: blows, jolts (projectile, landing, contact),
    /// palette dips.
    hits: u32,
    jolts: [u32; 3],
    dips: u32,
    /// The presented blows' damage, summed.
    hit_damage: f32,
    /// The prediction's own jolts (landing, contact) and blows.
    own_jolts: [u32; 2],
    own_hits: u32,
    /// His shots by weapon slot: the prediction's, the server's.
    predicted: BTreeMap<usize, u32>,
    served: BTreeMap<u8, u32>,
    /// The prediction's own sounds, computer lines and spoken lines, by
    /// resource, line and head: what it makes of his cues itself.
    own_sounds: BTreeMap<i32, u32>,
    own_lines: BTreeMap<usize, u32>,
    own_spoken: BTreeMap<i32, u32>,
    /// What the server told him (protocol 13): sounds by resource,
    /// computer lines by line, announcements; and the most AI actors the
    /// copy said held a lock on him at once.
    told_sounds: BTreeMap<i32, u32>,
    told_lines: BTreeMap<u16, u32>,
    told_spoken: u32,
    locked_on: usize,
}

impl HisSecond {
    fn quiet(&self) -> bool {
        self.hits == 0
            && self.jolts == [0; 3]
            && self.dips == 0
            && self.own_jolts == [0; 2]
            && self.own_hits == 0
            && self.predicted.is_empty()
            && self.served.is_empty()
            && self.own_sounds.is_empty()
            && self.own_lines.is_empty()
            && self.own_spoken.is_empty()
            && self.told_sounds.is_empty()
            && self.told_lines.is_empty()
            && self.told_spoken == 0
            && self.locked_on == 0
    }
}

/// **A net game under way**: the connection, the clocks, the prediction,
/// and what the server has told the player.
pub(crate) struct NetPlay {
    /// Only the commander shares a process with this mission's host.
    objectives: Option<mercs_server::host::CoopObjectives>,
    /// Who this player is in a co-op mission, for the mission menu.
    pub(crate) coop: Option<crate::mission_menu::Coop>,
    net: NetClient,
    clock: ServerClock,
    interp: Interpolator,
    receiver: DeltaReceiver,
    dedup: EventDedup,
    newest_seq: Option<u32>,
    unacked: BTreeMap<Tick, InputState>,
    last_stamped: Option<Tick>,
    first_stamped: Option<Tick>,
    first_stamped_at: Option<Instant>,
    predictor: Predictor,
    /// The copy's actors by wire id, and the player's own id.
    table: BTreeMap<ActorId, Puppet>,
    own_id: ActorId,
    /// The interpolated picture at the step being presented.
    drawn: Vec<Drawn>,
    /// The frame's blend between its last two steps ([`alpha`]).
    alpha: Option<f32>,
    own: Option<OwnStatus>,
    target: Option<TargetStatus>,
    ending: PilotEnding,
    /// Orders given since the last tick stamped, for the next.
    orders: Vec<SimInput>,
    /// Impacts to show at the next step: the player's own shots' and those
    /// on him (others' wait for the render tick, [`OthersShots`]).
    impacts: Vec<mercs_net::msg::ImpactEvent>,
    /// **Others' shots**: their fire events and impacts held for the
    /// render tick, and the shots in flight (`net_shots`).
    shots: OthersShots,
    /// **The player's own shots stopped where they strike** what the
    /// prediction does not hold (`net_shots`).
    own_shots: OwnShots,
    /// The others' render tick at the step being presented
    /// (`Interpolator::render_tick`).
    render_tick: Option<f64>,
    /// The copy's projectile pool as assembled, empty: what the drawn pool
    /// starts from before the prediction has a shot.
    blank: Option<mercs_sim::projectiles::ProjectilePool>,
    /// Lines for the message bar at the next step, each with how long it
    /// holds the bar: the player's ending as it changes (the voice's ten
    /// seconds), and the match's end with its scores
    /// ([`MATCH_END_LINE_TICKS`]).
    banners: Vec<(String, i32)>,
    /// **The copy's bar as last logged** (`net: bar:`), top and bottom:
    /// a line is printed as the bar changes, so a run's log says when each
    /// line went up and came down.
    bar_logged: [Option<String>; mercs_sim::message_bar::SLOTS],
    /// **The match's end empties the bar** before its two lines go up, so
    /// the second does not displace the first (`MessageBar::post` takes
    /// the later-expiring of two banners).
    clear_bar: bool,
    /// **Seated again: the ending's lines come down** at the next step
    /// ("Your Mech is down.", "Press Space to fly again.", "Watching."),
    /// and no line goes up for it (the owner's checklist 9, block 14: the
    /// "Fly" message after a respawn "can probably be removed").
    ending_lines_down: bool,
    /// **Every line this client put on the bar**, the newest last: what
    /// the Enhanced HUD lets through ([`NetPlay::own_line`]).
    posted: Vec<String>,
    /// His wire slot, from the welcome: his line on the score board.
    slot: mercs_net::msg::Slot,
    /// **The match's scores** as the server last sent them
    /// ([`ServerReliable::Scores`]).
    scores: Option<ScoreBoard>,
    pub(crate) chat: Option<crate::match_chat::Chat>,
    /// **Lines of the net game's own** for the bar at the original's
    /// network-line priority ([`NET_LINE_PRIORITY`]): who exited.
    notes: Vec<String>,
    /// **The other pilots silent** ([`Presence::Silent`]) by wire slot, as
    /// the board says, and as the copy carries them
    /// (`MissionRuntime::set_pilot_silent`: off the radar).
    silent: BTreeSet<mercs_net::msg::Slot>,
    marked_silent: BTreeSet<mercs_net::msg::Slot>,
    /// **The statics the server destroyed** not yet destroyed on the copy
    /// ([`ServerReliable::Scenery`], ADR 0142).
    fallen: Vec<u32>,
    /// **The archive a design told in the match is built from** (protocol
    /// 30): kept only where the server seats designs.
    design_archive: Option<std::sync::Arc<Vec<u8>>>,
    /// The match's durability, which a design is built under.
    durability: f32,
    /// **Designs told in the match** not yet seated on the presentation's
    /// copy ([`ServerReliable::Design`]).
    designs: Vec<mercs_net::msg::SlotDesign>,
    /// **What each slot's design wears** (protocol 31, ADR 0287), by slot:
    /// the welcome's and those told in the match, for the remade Mechs'
    /// dress ([`dress_pilots`]).
    liveries: BTreeMap<mercs_net::msg::Slot, mercs_net::msg::SlotLivery>,
    /// His team, the welcome's: his group, his squad in a team game.
    team: mercs_net::msg::Team,
    /// **Where the server has its moving scenery**, by path task, the
    /// newest snapshot's, not yet posed on the copy ([`Snapshot::scenery`]).
    poses: BTreeMap<u16, mercs_net::msg::SceneryPose>,
    /// Seated again since the last frame: the death's presentation is
    /// undone ([`frame`]).
    reseated: bool,
    /// **Co-op spectating** (ADR 0222 §8, §11, C12g): the pilot this
    /// downed player watches, as the snapshot tells him; the copy's pilot
    /// record swapped into pilot 0's place for the presentation (its index),
    /// undone before the next; the group key last held, so `[` and `]` ask
    /// once a press; the watched actor last announced; watching just begun.
    watched: Option<mercs_net::msg::WatchedStatus>,
    /// **The commander's lance orders to this person** (ADR 0222 §8,
    /// C12h): each told order's report, posted on the copy at the next
    /// presentation in the lance's voice; and *Attack*'s target, marked
    /// while it is drawn, with who gave it.
    orders_told: Vec<mercs_net::msg::LanceOrder>,
    ordered: Option<(ActorId, String)>,
    spectating: Option<usize>,
    /// The spectator's own chassis and configuration while the client
    /// presents the watched pilot's ([`present_watched`]).
    own_presented: Option<(String, String)>,
    watch_key: Option<u8>,
    announced_watch: Option<ActorId>,
    began_watching: bool,
    ended: Option<(MatchEnd, Instant)>,
    disconnected: Option<String>,
    args: NetArgs,
    /// The copy's own stream for its effects' movers.
    random: mercs_sim::random::ClassicRandom,
    second: Second,
    next_second: Instant,
    next_rtt: Instant,
    seen_own: bool,
    /// Every other actor ever drawn, for the record.
    seen: BTreeSet<ActorId>,
    /// **Each actor's death as last drawn** (`presented::Deaths`): what
    /// it threw, lit and carried, until seated again.
    deaths: mercs_sim::mission_runtime::presented::Deaths,
    /// Whether the player's own wreck was told come apart at the last
    /// step (`net_puppet::present_own`).
    own_apart: bool,
    /// **Each other actor's visible damage and drawn states as last said
    /// on the console** (`told_line`): a line each time they change.
    told_said: BTreeMap<ActorId, (u16, u8)>,
    /// **`MERCS_NET_BURNS`: each wreck's burn traced** (ADR 0144's
    /// instrument): a `net: burn` line each time a burn moves or lets go of
    /// its wreck, with the wreck's drawn place and death, and a `net: pop`
    /// line for each death's blast and burn's pop the copy spawns.
    burn_trace: bool,
    burns: BurnTrace,
    /// **Each other pilot's radar line as last said** (`radar_line`).
    radar_said: Vec<String>,
    /// The nearest other actor drawn at the last step (`--net-seek`).
    nearest: Option<(ActorId, f32, f32)>,
    /// Whether his missile lock was made, as last said on the console.
    lock_made: bool,
    /// The tick `--net-lock` last locked on.
    locked_at: Option<Tick>,
    /// The tick `--net-scan` last scanned on, and the scan's readout last
    /// said on the console (its target).
    scanned_at: Option<Tick>,
    scan_said: Option<u16>,
    /// The server's count of this client's inputs repeated, as the newest
    /// snapshot says it, and as it stood at the last correction.
    repeats: Option<u32>,
    repeats_at_correction: Option<u32>,
    /// When the last frame began.
    last_frame: Option<Instant>,
    /// **The prediction's steps when its sounds were last taken**: a
    /// presentation step it did not step takes nothing again.
    heard_steps: Option<u64>,
    /// What the copy asked to hear of the shots over the whole game.
    heard: net_shots::HeardCounts,
    /// What reached him of his own Mech this second (ADR 0117).
    his: HisSecond,
    /// **What the server told him of his own Mech** (ADR 0117), to present
    /// at the next step.
    told: Vec<mercs_net::msg::ToldEvent>,
    /// The prediction's losses, and the server's sections at no structure,
    /// as last said.
    losses_said: String,
}

impl NetPlay {
    pub(crate) fn touch_chat(&mut self, code: winit::keyboard::KeyCode, text: Option<&str>) {
        if let Some(chat) = self.chat.as_mut() {
            chat.touch(code, text, |line| {
                self.net.send_reliable(ClientReliable::Chat(line).encode())
            });
        }
    }

    pub(crate) fn chat_event(
        &mut self,
        event: &winit::event::WindowEvent,
        open: Option<mercs_net::msg::ChatScope>,
    ) -> bool {
        self.chat.as_mut().is_some_and(|chat| {
            chat.event(event, open, |line| {
                self.net.send_reliable(ClientReliable::Chat(line).encode());
            })
        })
    }

    pub(crate) fn typing(&self) -> bool {
        self.chat
            .as_ref()
            .is_some_and(crate::match_chat::Chat::typing)
    }

    fn new(
        net: NetClient,
        welcome: ServerWelcome,
        predictor: Predictor,
        table: BTreeMap<ActorId, Puppet>,
        own_id: ActorId,
        args: NetArgs,
    ) -> Self {
        let slot = welcome.slot;
        let team = welcome.team;
        let now = Instant::now();
        Self {
            objectives: None,
            coop: None,
            team,
            net,
            clock: ServerClock::default(),
            // **A wreck seated again is not slid to its start** (ADR 0144):
            // interpolated, it slid there over one snapshot's span still
            // dead, and its burn rode the slide (the owner's flight of
            // `6592c5df`: a respawned Mech's old explosion finished where it
            // was seated again).
            interp: Interpolator::new(mercs_net::interp::InterpConfig {
                reseat_flags: net_puppet::FLAG_DESTROYED,
                ..mercs_net::interp::InterpConfig::default()
            }),
            receiver: DeltaReceiver::new(DELTA_WINDOW),
            dedup: EventDedup::default(),
            newest_seq: None,
            unacked: BTreeMap::new(),
            last_stamped: None,
            first_stamped: None,
            first_stamped_at: None,
            predictor,
            table,
            own_id,
            drawn: Vec::new(),
            alpha: None,
            own: None,
            target: None,
            ending: PilotEnding::Flying,
            orders: Vec::new(),
            impacts: Vec::new(),
            shots: OthersShots::default(),
            own_shots: OwnShots::default(),
            render_tick: None,
            blank: None,
            banners: Vec::new(),
            bar_logged: Default::default(),
            clear_bar: false,
            ending_lines_down: false,
            posted: Vec::new(),
            slot,
            scores: None,
            chat: (!std::env::var("MERCS_CHAT")
                .is_ok_and(|s| s.eq_ignore_ascii_case("off") || s == "0"))
            .then(|| crate::match_chat::Chat::new(welcome.team_chat)),
            notes: Vec::new(),
            silent: BTreeSet::new(),
            marked_silent: BTreeSet::new(),
            fallen: Vec::new(),
            design_archive: None,
            durability: 1.0,
            designs: Vec::new(),
            liveries: liveries_of(BTreeMap::new(), &welcome.designs),
            poses: BTreeMap::new(),
            reseated: false,
            watched: None,
            orders_told: Vec::new(),
            ordered: None,
            spectating: None,
            own_presented: None,
            watch_key: None,
            announced_watch: None,
            began_watching: false,
            ended: None,
            disconnected: None,
            args,
            random: mercs_sim::random::ClassicRandom::new(),
            second: Second::default(),
            next_second: now + Duration::from_secs(1),
            next_rtt: now,
            seen_own: false,
            seen: BTreeSet::new(),
            deaths: mercs_sim::mission_runtime::presented::Deaths::default(),
            own_apart: false,
            told_said: BTreeMap::new(),
            burn_trace: std::env::var_os("MERCS_NET_BURNS").is_some(),
            burns: BurnTrace::default(),
            radar_said: Vec::new(),
            nearest: None,
            lock_made: false,
            locked_at: None,
            scanned_at: None,
            scan_said: None,
            repeats: None,
            repeats_at_correction: None,
            last_frame: None,
            heard_steps: None,
            heard: net_shots::HeardCounts::default(),
            his: HisSecond::default(),
            told: Vec::new(),
            losses_said: String::new(),
        }
    }

    /// Every event that has arrived.
    fn pump(&mut self, now: Instant) {
        while let Some(event) = self.net.poll() {
            match event {
                NetEvent::Datagram { bytes, .. } => {
                    if let Ok(s) = Snapshot::decode(&bytes, &mut self.receiver) {
                        self.on_snapshot(now, s);
                    }
                }
                NetEvent::Reliable { bytes, .. } => match ServerReliable::decode(&bytes) {
                    Ok(ServerReliable::MatchEnded(end)) if self.ended.is_none() => {
                        println!("net: the match ended ({end:?})");
                        self.ended = Some((end, now));
                        let board = self.scores.clone().unwrap_or_default();
                        println!("net: final scores: {}", console_scores(&board, self.slot));
                        // The end's two lines alone on the bar.
                        self.banners.clear();
                        self.clear_bar = true;
                        self.banners
                            .push((end_banner(end).to_owned(), MATCH_END_LINE_TICKS));
                        let result = match end {
                            MatchEnd::Won(team) => {
                                format!(
                                    "{} {}",
                                    squad_won(team, self.team),
                                    result_line(&board, self.slot)
                                )
                            }
                            _ => result_line(&board, self.slot),
                        };
                        println!("net: the result: {result}");
                        self.banners.push((result, MATCH_END_LINE_TICKS));
                    }
                    Ok(ServerReliable::Chat(line)) => {
                        if let Some(chat) = &mut self.chat {
                            chat.receive(now, line, self.slot, self.scores.as_ref());
                        }
                    }
                    Ok(ServerReliable::Scores(board)) => {
                        if self.scores.as_ref() != Some(&board) {
                            println!("net: scores: {}", console_scores(&board, self.slot));
                        }
                        for line in exited(self.scores.as_ref(), &board, self.slot) {
                            println!("net: {line}");
                            self.notes.push(line);
                        }
                        self.silent = board
                            .players
                            .iter()
                            .filter(|l| l.presence == Presence::Silent && l.slot != self.slot)
                            .map(|l| l.slot)
                            .collect();
                        // Whom the server no longer hears: their Mechs are
                        // passed through, in its sweeps and the
                        // prediction's (ADR 0136).
                        self.predictor.tell_silent(|slot| {
                            board.players.iter().any(|l| {
                                usize::from(l.slot) == slot && l.presence != Presence::Here
                            })
                        });
                        self.scores = Some(board);
                    }
                    Ok(ServerReliable::Scenery(fallen)) => {
                        println!("net: the server destroyed scenery pieces {fallen:?}");
                        self.fallen.extend(fallen);
                    }
                    // **A slot's design changed in the match** (protocol
                    // 30): built into the prediction's copy now, and into
                    // the presentation's at its next step.
                    // What it wears (protocol 31), for the remade Mechs.
                    Ok(ServerReliable::Design(d)) => {
                        self.liveries = liveries_of(
                            std::mem::take(&mut self.liveries),
                            std::slice::from_ref(&d),
                        );
                        match self.design_archive.clone() {
                            Some(archive) => {
                                seat_designs(
                                    &mut self.predictor.session_mut().runtime,
                                    &archive,
                                    std::slice::from_ref(&d),
                                    self.durability,
                                    |p| p,
                                    "the prediction",
                                );
                                self.designs.push(d);
                            }
                            None => println!(
                                "net: slot {} flies a design, and this match keeps no archive to build it",
                                d.slot
                            ),
                        }
                    }
                    Ok(ServerReliable::Success(slot)) => {
                        let line = success_line(self.scores.as_ref(), slot);
                        println!("net: success of slot {slot}: {line:?}");
                        if slot != self.slot {
                            self.notes.push(line);
                        }
                    }
                    // **A lance order to a co-op person** (ADR 0222 §8):
                    // the commander's order as a line on the bar; its voice
                    // and its target's marker are the co-op client's step.
                    Ok(ServerReliable::LanceOrder(order)) => {
                        let command = usize::try_from(order.command)
                            .ok()
                            .and_then(|c| mercs_sim::command_computer::COMMANDS.get(c))
                            .copied()
                            .unwrap_or("an order");
                        let from = self
                            .scores
                            .as_ref()
                            .and_then(|b| b.players.iter().find(|p| p.slot == order.from))
                            .map_or_else(|| "The commander".to_owned(), |p| p.name.clone());
                        println!("net: lance order {order:?} (his own actor {})", self.own_id);
                        self.notes.push(format!("{from}: {command}."));
                        // *Attack* (the menu's third) marks his target; any
                        // other order takes the mark down.
                        self.ordered = (order.command == 2)
                            .then_some(order.target)
                            .flatten()
                            .map(|t| (t, from.clone()));
                        self.orders_told.push(order);
                    }
                    _ => {}
                },
                NetEvent::Disconnected { reason, .. } => {
                    if self.disconnected.is_none() {
                        println!("net: disconnected: {reason}");
                    }
                    self.disconnected = Some(reason);
                }
                NetEvent::Connected { .. } => {}
            }
        }
    }

    fn on_snapshot(&mut self, now: Instant, s: Snapshot) {
        self.second.snapshots += 1;
        self.clock.observe_snapshot(now, s.tick, s.dropped);
        self.interp.push(now, s.tick, s.dropped, &s.view);
        let newest = match self.newest_seq {
            Some(n) if s.seq > n => {
                self.second.missed += u64::from(s.seq - n - 1);
                self.newest_seq = Some(s.seq);
                true
            }
            Some(_) => false,
            None => {
                self.newest_seq = Some(s.seq);
                true
            }
        };
        // The moving scenery as the newest snapshot has it (ADR 0142).
        if newest {
            for pose in &s.scenery {
                self.poses.insert(pose.task, *pose);
            }
        }
        for event in self.dedup.fresh(&s.events) {
            match event {
                Event::Fire(f) => {
                    self.second.fires += 1;
                    if f.shooter == self.own_id {
                        *self.his.served.entry(f.weapon).or_default() += 1;
                    }
                    // The player's own are the prediction's, fired at once.
                    if f.shooter != self.own_id {
                        self.shots.hold_fire(f);
                    }
                }
                Event::Impact(i) => {
                    self.second.impacts += 1;
                    // His own shots' and those on him drawn at once (his
                    // Mech is predicted, ahead of the others); another's
                    // shot's ends it at the render tick.
                    let mine = i.shooter == self.own_id;
                    let on_him = i.target == Some(self.own_id);
                    if mine || on_him {
                        self.impacts.push(i);
                    }
                    if mine {
                        self.own_shots.hold_impact(&i);
                    }
                    if !mine {
                        self.shots.hold_impact(i, on_him);
                    }
                }
                // What the server tells him of his own Mech, at the next
                // step, as the impacts on him are.
                Event::Told(t) => self.told.push(t),
            }
        }
        if let Some(n) = s.input_repeats {
            if let Some(before) = self.repeats {
                self.second.repeats += n.saturating_sub(before);
            }
            self.repeats = Some(n);
        }
        self.watched.clone_from(&s.watched);
        if let Some(own) = &s.own {
            self.seen_own = true;
            if own.ending != self.ending {
                println!(
                    "net: {:?} -> {:?} at tick {}",
                    self.ending, own.ending, s.tick
                );
                let flown_line = reseat_line_flown();
                if own.ending == PilotEnding::Flying {
                    self.reseated = true;
                    self.ending_lines_down = !flown_line;
                    println!(
                        "net: seated again: {} ({RESEAT_LINE_LEVER}=fly posts the flown build's \"{FLOWN_RESEAT_LINE}\" and leaves the ending's lines up)",
                        if flown_line {
                            "the flown build's line posted"
                        } else {
                            "the ending's lines taken down, no line posted"
                        }
                    );
                }
                self.ending = own.ending;
                let line = match own.ending {
                    PilotEnding::Flying if flown_line => Some(FLOWN_RESEAT_LINE),
                    ending => ending_banner(ending),
                };
                if let Some(line) = line {
                    self.banners.push((
                        line.to_owned(),
                        mercs_sim::message_bar::VOICE_DURATION_TICKS,
                    ));
                }
                if own.ending == PilotEnding::RegenerationOffered {
                    println!("net: the server offers regeneration: Space to fly again");
                    if self.args.regenerate {
                        self.orders.push(SimInput::Regenerate);
                    }
                }
            }
            // The other pilots where the snapshot has them, for the replay
            // and the steps after (ADR 0136).
            self.predictor.tell_others(s.tick, &s.view);
            // **His weapon groups' modes, the server's** (protocol 30, item
            // 32): compared with the prediction's at the tick, so a press
            // of `\` the server did not take is put right.
            self.predictor.tell_groups(s.tick, own.groups.clone());
            if let Some(motion) = own.motion {
                match self
                    .predictor
                    .reconcile(s.tick, &motion, Some(&own.damage), now)
                {
                    Reconciled::Agreed => self.second.agreed += 1,
                    Reconciled::Corrected(c) => {
                        self.second.corrections += 1;
                        // The server's repeats of this client's late or
                        // lost input, beside it: a correction with none
                        // since the last is the prediction's own.
                        let repeats = self.repeats.unwrap_or(0);
                        let since =
                            repeats.saturating_sub(self.repeats_at_correction.unwrap_or(repeats));
                        self.repeats_at_correction = Some(repeats);
                        println!(
                            "net: correction at tick {}: {:.2} cm {:.3} deg, drawn {:.2} cm {:.3} deg, {} ticks replayed, fields {:?}; the server has repeated {} of this client's inputs, {} since the last correction",
                            c.tick,
                            c.at_tick_cm,
                            c.at_tick_deg,
                            c.size_cm,
                            c.size_deg,
                            c.replayed,
                            c.fields,
                            repeats,
                            since
                        );
                    }
                    Reconciled::Wreck | Reconciled::Restarted | Reconciled::Stale => {}
                }
            }
            self.own = Some(own.clone());
        }
        self.target = s.target.clone();
        if let Some(ack) = s.input_ack {
            self.unacked = self.unacked.split_off(&(ack + 1).max(s.tick));
        }
    }

    /// The actions and orders for tick `t`: the flight's when one is
    /// flown, else the frame's and those given since the last tick.
    fn input_for(&mut self, t: Tick, frame: &ActionState) -> (ActionState, Vec<SimInput>) {
        let mut orders = std::mem::take(&mut self.orders);
        // `--net-eject`: once, that long into the game.
        if let (Some(after), Some(since)) = (self.args.eject, self.first_stamped_at)
            && since.elapsed().as_secs_f64() >= after
        {
            self.args.eject = None;
            println!("net: ejecting (--net-eject) at tick {t}");
            orders.push(SimInput::Eject);
        }
        let mut actions = match (&self.args.flight, self.first_stamped) {
            (Some(flight), Some(first)) => {
                let (actions, given) = flight_input(flight, first, t);
                orders.extend(given);
                actions
            }
            _ => *frame,
        };
        // `--net-weapon`: its slot on the first tick, the flight's own
        // selections left out.
        if let Some(slot) = self.args.weapon {
            orders.retain(|o| !matches!(o, SimInput::SelectWeapon(_)));
            if self.first_stamped == Some(t) {
                orders.push(SimInput::SelectWeapon(Some(slot)));
            }
        }
        // `--net-lock`: the nearest locked, that often.
        if let Some(every) = self.args.lock_every {
            let ticks = (every / STEP_SECONDS).max(1.0) as Tick;
            if self.locked_at.is_none_or(|at| t >= at + ticks) {
                self.locked_at = Some(t);
                orders.push(if self.args.lock_friendly {
                    SimInput::TargetFriendly
                } else {
                    SimInput::TargetNearest
                });
            }
        }
        // `--net-scan`: the held target scanned, that often.
        if let Some(every) = self.args.scan_every {
            let ticks = (every / STEP_SECONDS).max(1.0) as Tick;
            if self.scanned_at.is_none_or(|at| t >= at + ticks) {
                self.scanned_at = Some(t);
                orders.push(SimInput::Inspect);
            }
        }
        // `--net-fire`: the trigger, a quarter of a second that often, while
        // his missile lock is made.
        if let Some(every) = self.args.fire_every
            && self.lock_made
        {
            let ticks = (every / STEP_SECONDS).max(1.0) as Tick;
            let held = (0.25 / STEP_SECONDS) as Tick;
            if t % ticks < held {
                actions.fire = true;
            }
        }
        if self.args.seek
            && let Some((_, metres, off)) = self.nearest
        {
            actions.turn = seek_turn(off);
            // A named actor is stood off further: a craft 100 m up is
            // over the cockpit's view at the nearer stand-off.
            let stand_off = self.args.stand_off.unwrap_or(if self.args.face.is_some() {
                SEEK_FACE_STAND_OFF_METRES
            } else {
                SEEK_STAND_OFF_METRES
            });
            actions.throttle = if metres > SEEK_FAR_METRES {
                1.0
            } else if metres > stand_off {
                0.5
            } else {
                0.0
            };
            actions.reverse = false;
        }
        (actions, orders)
    }

    /// **Stamp every tick the input clock has reached**, send them with
    /// the unacknowledged before them, and say what to predict.
    fn stamp(
        &mut self,
        now: Instant,
        frame: &ActionState,
    ) -> Vec<(Tick, ActionState, Vec<SimInput>)> {
        let watching = self.newest_seq.is_some() && !self.seen_own;
        if !self.clock.is_synced() || watching {
            if let Some(seq) = self.newest_seq {
                let packet = InputPacket {
                    snapshot_ack: Some(seq),
                    newest_tick: 0,
                    inputs: Vec::new(),
                    view_lag: None,
                };
                self.net.send_datagram(packet.encode());
            }
            return Vec::new();
        }
        let target = self.clock.input_tick_floor(now);
        let first = *self.first_stamped.get_or_insert(target);
        self.first_stamped_at.get_or_insert(now);
        let from = self.last_stamped.map_or(first, |l| l + 1);
        let mut stamped = Vec::new();
        for t in from..=target {
            let (actions, orders) = self.input_for(t, frame);
            let input = net_puppet::input_of(&actions);
            self.unacked.insert(t, input);
            let wire: Vec<_> = orders
                .iter()
                .filter_map(|o| net_puppet::order_of(*o))
                .collect();
            for order in &wire {
                self.net.send_reliable(
                    ClientReliable::Order {
                        tick: t,
                        order: *order,
                    }
                    .encode(),
                );
            }
            let given = wire
                .into_iter()
                .filter_map(net_puppet::sim_input_of)
                .collect();
            stamped.push((t, net_puppet::actions_of(&input), given));
        }
        if target >= from {
            self.last_stamped = Some(target);
            self.second.stamped += stamped.len() as u64;
        }
        if let Some(newest) = self.last_stamped {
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
            // **How far behind this input he sees the others** (ADR 0135):
            // the render tick the step of `newest` draws them at, as the
            // frame samples it below (the moment of the state after it).
            let input_tick = self.clock.input_tick(now);
            let view_lag = self
                .interp
                .render_tick(moment(now, input_tick, f64::from(newest) + 1.0))
                .map(|seen| InputPacket::view_lag_of(newest, seen));
            let packet = InputPacket {
                snapshot_ack: self.newest_seq,
                newest_tick: newest,
                inputs,
                view_lag,
            };
            self.net.send_datagram(packet.encode());
        }
        stamped
    }

    /// The player's missile lock as his newest status says it (none while
    /// he has no Mech).
    fn told_lock(&self) -> mercs_sim::target_lock::TargetLock {
        self.own
            .as_ref()
            .map(|own| net_puppet::lock_of(&own.lock))
            .unwrap_or_default()
    }

    /// **The prediction told the lock, before it steps** (the owner's
    /// flight of `4f10b6c6`: no lock ever formed in a net game): its
    /// pilot's missile lock and held target the server's, whether he looks
    /// from the cockpit as `runtime` (the presentation's copy) has it, and
    /// where the held target is drawn (its posed Mech's place, heading and
    /// body origin), so the prediction's step sounds the lock tones and
    /// latches the target onto a guided weapon's shots, which steer at it
    /// as drawn, as single player's step does.
    fn tell(&mut self, runtime: &mercs_sim::mission_runtime::MissionRuntime) {
        let target = self
            .target
            .as_ref()
            .and_then(|t| u16::try_from(t.target).ok())
            .map(mercs_sim::ai::TargetHandle);
        let cockpit = runtime.pilots.first().is_none_or(|p| p.cockpit_view);
        self.predictor.tell_lock(self.told_lock(), target, cockpit);
        if let Some(handle) = target
            && let Some(&at) = self.table.get(&u32::from(handle.0))
            && net_shots::drawn(runtime, at)
            && let Some(mech) = net_shots::mech_of(runtime, at)
        {
            self.predictor.tell_target_at(
                handle,
                mech.position,
                mech.heading_degrees,
                mech.classic_origin(),
            );
        }
    }

    /// **The copy, as the server and the prediction say it now**: the
    /// player's Mech predicted, with his own figures and the eased
    /// correction over it; every other actor posed or parked; the lock and
    /// its pane; the impacts; the shots the player has in flight.
    /// **The net game's own lines and the silent pilots** on the copy: who
    /// exited, on the bar as the original posted it (`0x10042D4E`: 1,810
    /// ticks at priority `0x50`), and each silent pilot's bits, so the
    /// radar drops him as the original's did (`0x1004FF76`).
    fn post_notes(&mut self, runtime: &mut mercs_sim::mission_runtime::MissionRuntime) {
        for line in std::mem::take(&mut self.notes) {
            runtime.message_bar.post(
                &line,
                NET_LINE_PRIORITY,
                mercs_sim::message_bar::VOICE_DURATION_TICKS,
                runtime.tick,
            );
            self.posted.push(line);
            if self.posted.len() > 8 {
                self.posted.remove(0);
            }
        }
        if self.silent != self.marked_silent {
            let own = usize::from(self.slot);
            for &slot in self.silent.symmetric_difference(&self.marked_silent) {
                // The copy's pilot 0 is his own slot's ([`build`]).
                let p = match usize::from(slot) {
                    0 => own,
                    s if s == own => 0,
                    s => s,
                };
                let silent = self.silent.contains(&slot);
                let written = runtime.set_pilot_silent(p, silent);
                println!(
                    "net: slot {slot} {} (the copy's pilot {p}: bits {}, radar {})",
                    if silent { "silent" } else { "heard again" },
                    if written { "written" } else { "not written" },
                    if runtime.pilot_silent(p) {
                        "passes them"
                    } else {
                        "shows them"
                    }
                );
            }
            self.marked_silent = self.silent.clone();
        }
    }

    /// **What the radar is given of each other pilot** (ADR 0132's
    /// instrument): a line each time a pilot's changes.
    fn say_radar(&mut self, runtime: &mercs_sim::mission_runtime::MissionRuntime) {
        let shown: Vec<u16> = mercs_app::hud::contacts(runtime, None, false)
            .iter()
            .flatten()
            .map(|c| c.id)
            .collect();
        let lines: Vec<String> = (1..runtime.pilots.len())
            .map(|p| {
                let pilot = &runtime.pilots[p];
                let handle = pilot
                    .actor_index
                    .and_then(|i| runtime.actor_handles.get(i).copied().flatten());
                let flags = handle.and_then(|h| runtime.world.flags(h));
                format!(
                    "pilot {p}: actor {:?} handle {:?} flags {:?} destroyed {} radar {} (match radar {}, ai {})",
                    pilot.actor_index,
                    handle.map(|h| h.0),
                    flags.map(|f| format!("{:#06x}", f.0)),
                    pilot.mech.destroyed,
                    handle.is_some_and(|h| shown.contains(&h.0)),
                    mercs_app::hud::radar_runs(runtime),
                    runtime.ai.len(),
                )
            })
            .collect();
        // The AI actors, as one line: how many the radar shows, of how
        // many live, by their world flags.
        let mut ai_flags: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for actor in &runtime.ai {
            let handle = runtime
                .actor_handles
                .get(actor.actor_index)
                .copied()
                .flatten();
            let flags = handle.and_then(|h| runtime.world.flags(h));
            let key = format!(
                "{}{}",
                flags.map_or("none".to_owned(), |f| format!("{:#06x}", f.0)),
                if actor.mech.destroyed { " dead" } else { "" }
            );
            let entry = ai_flags.entry(key).or_default();
            entry.0 += 1;
            entry.1 += usize::from(handle.is_some_and(|h| shown.contains(&h.0)));
        }
        let mut lines = lines;
        lines.push(format!(
            "ai {}: {}",
            runtime.ai.len(),
            ai_flags
                .iter()
                .map(|(k, (n, on))| format!("{k} x{n} ({on} on the radar)"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        for (p, line) in lines.iter().enumerate() {
            if self.radar_said.get(p) != Some(line) {
                println!("net: radar: {line} (tick {})", runtime.tick);
            }
        }
        self.radar_said = lines;
    }

    /// **The copy's bar, printed as it changes** (`net: bar: tick N: top
    /// "...", bottom "..."`): when each line went up and came down.
    fn log_bar(&mut self, runtime: &mercs_sim::mission_runtime::MissionRuntime) {
        let now: [Option<String>; mercs_sim::message_bar::SLOTS] = runtime
            .message_bar
            .lines()
            .map(|line| line.map(str::to_owned));
        if now != self.bar_logged {
            let shown = |line: &Option<String>| {
                line.as_ref()
                    .map_or_else(|| "-".to_owned(), |text| format!("{text:?}"))
            };
            println!(
                "net: bar: tick {}: top {}, bottom {}",
                runtime.tick,
                shown(&now[0]),
                shown(&now[1])
            );
            self.bar_logged = now;
        }
    }

    /// **`MERCS_NET_BURNS`'s trace** (ADR 0144's instrument): each burning
    /// wreck's burn as the copy holds it, a line when one moves a metre or
    /// lets go of its wreck (`net: burn`), with its wreck's place as drawn
    /// and as the copy poses it and whether the copy holds it dead; and each
    /// death's blast and burn's pop the copy has spawned since the last
    /// frame (`net: pop`), where it is.
    fn trace_burns(
        trace: &mut BurnTrace,
        table: &BTreeMap<ActorId, Puppet>,
        runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
        drawn: &BTreeMap<ActorId, ([f64; 3], u8)>,
    ) {
        let metres = |v: f64| (v / 100.0).round() as i32;
        let burns: Vec<(Option<u32>, [i32; 3])> = runtime
            .effects
            .wrecks()
            .iter()
            .filter(|w| w.remaining_ticks > 0)
            .map(|w| {
                let p = w.position;
                (w.of, [p.x, p.y, p.z].map(|c| metres(f64::from(c))))
            })
            .collect();
        if burns != trace.said {
            for (i, &(of, at)) in burns.iter().enumerate() {
                if trace.said.get(i) == Some(&(of, at)) {
                    continue;
                }
                let left = runtime.effects.wrecks()[i].remaining_ticks;
                // Whose: its wreck's, or the one it was let go by.
                let was = trace.said.get(i).and_then(|&(was, _)| was);
                let wreck = of.or(was).map_or_else(
                    || String::from("let go"),
                    |id| {
                        let pose = drawn.get(&id).map_or_else(
                            || String::from("not drawn"),
                            |&(position, flags)| {
                                format!(
                                    "drawn at {:?} {}",
                                    position.map(metres),
                                    if flags & net_puppet::FLAG_DESTROYED != 0 {
                                        "dead"
                                    } else {
                                        "alive"
                                    }
                                )
                            },
                        );
                        let copy = table
                            .get(&id)
                            .and_then(|&at| net_puppet::mech_mut(runtime, at))
                            .map_or_else(
                                || String::from("not in the copy"),
                                |m| {
                                    let o = m.classic_origin();
                                    format!(
                                        "copy at {:?} {}",
                                        [o.x, o.y, o.z].map(|c| metres(f64::from(c))),
                                        if m.destroyed { "dead" } else { "alive" }
                                    )
                                },
                            );
                        let how = if of.is_some() { "of" } else { "let go by" };
                        format!("{how} {id}: {pose}, {copy}")
                    },
                );
                println!(
                    "net: burn {i} at {at:?} m, {left} ticks left, {wreck} (tick {})",
                    runtime.tick
                );
            }
            trace.said = burns;
        }
        let newest = runtime.effects.live().map(|e| e.generation).max();
        let mut said = Vec::new();
        for effect in runtime.effects.live() {
            if effect.generation <= trace.pops_seen || ![3, 11, 13].contains(&effect.index) {
                continue;
            }
            let p = effect.position;
            let at = [p.x, p.y, p.z].map(|c| metres(f64::from(c)));
            if said.contains(&(effect.index, at)) {
                continue;
            }
            said.push((effect.index, at));
            println!(
                "net: pop {} at {at:?} m (tick {})",
                match effect.index {
                    13 => "blast",
                    3 => "small pop",
                    _ => "burst",
                },
                runtime.tick
            );
        }
        if let Some(newest) = newest {
            trace.pops_seen = trace.pops_seen.max(newest);
        }
    }

    fn present(&mut self, runtime: &mut mercs_sim::mission_runtime::MissionRuntime, now: Instant) {
        // The copy as it is: the spectator's swap undone (made again last).
        self.unswap_watched(runtime);
        if let Some(feed) = &self.objectives {
            feed.present(&mut runtime.mission);
        }
        if self.blank.is_none() {
            self.blank = Some(runtime.projectiles.clone());
        }
        // **The copy's blows and jolts of his** (it is presented, not
        // stepped): emptied as a step empties them, then filled with this
        // step's below (ADR 0117).
        if let Some(pilot) = runtime.pilots.get_mut(0) {
            pilot.hits.clear();
            pilot.jolts.clear();
        }
        // Its computer lines too, which only the told lines post on it
        // (protocol 13) and a run's trace reads.
        runtime.messages.clear();
        // **The world's scenery as the server has it** (ADR 0142, the gaps
        // brief's item 14): each static a hit destroyed there falls here as
        // a hit fells it (its blast, its children, its wreck), and each
        // moving piece stands where the server carries it.
        if let Some(archive) = self.design_archive.clone() {
            let own = usize::from(self.slot);
            seat_designs(
                runtime,
                &archive,
                &std::mem::take(&mut self.designs),
                self.durability,
                |p| presented_pilot(own, p),
                "the presentation",
            );
        }
        for index in std::mem::take(&mut self.fallen) {
            let fell = runtime.present_destroyed_static(index as usize);
            println!(
                "net: scenery piece {index} {} at tick {}",
                if fell {
                    "destroyed on the copy"
                } else {
                    "already down on the copy (or no static's)"
                },
                runtime.tick
            );
        }
        for (task, pose) in std::mem::take(&mut self.poses) {
            let carried = mercs_sim::path_motion::Rigid {
                rows: pose.rows.map(|row| row.map(f64::from)),
            };
            if !runtime.present_path_task(usize::from(task), carried, pose.unposed) {
                println!("net: no path task {task} on the copy");
            }
        }
        // The player's own Mech.
        if self.predictor.next_tick().is_some() {
            let mut mech = self.predictor.mech().clone();
            let pose = self.predictor.pose();
            let drawn = self.predictor.drawn(now);
            mech.position.x += drawn.position[0] - pose.position[0];
            mech.position.y += drawn.position[1] - pose.position[1];
            mech.position.z += drawn.position[2] - pose.position[2];
            // The eased offset, the short way round (the drawn heading is
            // wrapped, the predicted one is not).
            let turned = (drawn.heading - pose.heading + 180.0).rem_euclid(360.0) - 180.0;
            mech.heading_degrees += turned;
            mech.torso_pan_ramp.current += drawn.torso_yaw - pose.torso_yaw;
            if let Some(own) = &self.own {
                net_puppet::own_status(&mut mech, own);
            }
            // **A scan's readout, the prediction's** (the owner's pass 3:
            // the I key scanned nothing in a net game): the sandbox steps the
            // Inspect order as single player does, and the copy, which is
            // presented, not stepped, takes its readout with the Mech.
            let readout = self
                .predictor
                .session()
                .runtime
                .pilots
                .get(self.predictor.pilot())
                .and_then(|p| p.inspection_readout);
            // **And the alignment's hold on his pan** (item 21): the
            // sandbox steps it as the server does, and the client's aim
            // reads it from the copy to zero its own pan when the legs
            // arrive.
            let leg_align = self
                .predictor
                .session()
                .runtime
                .pilots
                .get(self.predictor.pilot())
                .map(|p| p.leg_align);
            // **And his weapon groups' modes** (protocol 30, item 32): the
            // sandbox steps `\` at once, as the server does, and is put
            // right by the server's told modes ([`Predictor::tell_groups`]),
            // so the Enhanced HUD's group squares, which read the copy,
            // show the press at once and the server's state after.
            let groups = self
                .predictor
                .session()
                .runtime
                .pilots
                .get(self.predictor.pilot())
                .map(mercs_netclient::predict::groups_of);
            if let Some(pilot) = runtime.pilots.get_mut(0) {
                pilot.mech = mech;
                pilot.inspection_readout = readout;
                if let Some(leg_align) = leg_align {
                    pilot.leg_align = leg_align;
                }
                if let Some(groups) = groups {
                    mercs_netclient::predict::apply_groups(pilot, &groups);
                }
            }
            let shown = readout.map(|r| r.handle.0);
            if shown != self.scan_said {
                self.scan_said = shown;
                if let Some(handle) = shown {
                    println!("net: a scan's readout of {handle} at tick {}", runtime.tick);
                }
            }
            runtime.tick = self.predictor.next_tick().unwrap_or(0) as i32;
            // The shots the player has in flight: the sandbox fired them at
            // once, the server's verdict follows as impacts.
            let sandbox = &self.predictor.session().runtime;
            runtime.projectiles = sandbox.projectiles.clone();
            // **What the player's own Mech made heard**, his weapons, his
            // jets, his warnings, his start-up: the sandbox's step for his
            // pilot, as single player's step makes them for pilot 0, **once
            // a step of the sandbox**. Its lists hold its last step's until
            // it steps again, and a presentation step it does not step (its
            // clock behind the server's at the start, a tick predicted
            // already, a correction's replay) took them again: the start-up
            // three hundred times in the first second and a half, which the
            // owner heard as one very loud start-up. The first presentation
            // takes the idle step's (`Predictor::new`), the start-up he
            // hears as single player hears his.
            let pilot = self.predictor.pilot();
            let steps = self.predictor.stats().steps;
            if self.heard_steps != Some(steps) {
                self.heard_steps = Some(steps);
                let sounds = sandbox.sounds_of(pilot);
                let startups = sounds
                    .iter()
                    .filter(|r| r.resource == mercs_sim::audio::STARTUP_SOUND)
                    .count();
                if startups > 0 {
                    println!(
                        "net: their start-up heard at tick {} ({startups} cue)",
                        sandbox.tick
                    );
                }
                self.second.startups += startups as u64;
                // His shots, and his own jolts and blows, as the
                // prediction's step made them (ADR 0117's instrument).
                {
                    use mercs_sim::mission_runtime::JoltCause;
                    let own = &sandbox.pilots[pilot];
                    for shot in &own.mech.last_shots {
                        *self.his.predicted.entry(shot.slot).or_default() += 1;
                    }
                    for jolt in &own.jolts {
                        match jolt.cause {
                            JoltCause::Landing => self.his.own_jolts[0] += 1,
                            JoltCause::Collision => self.his.own_jolts[1] += 1,
                            JoltCause::Projectile => {}
                        }
                    }
                    self.his.own_hits += own.hits.len() as u32;
                    for r in sounds {
                        *self.his.own_sounds.entry(r.resource).or_default() += 1;
                    }
                    for m in sandbox.messages_of(pilot) {
                        *self.his.own_lines.entry(m.line).or_default() += 1;
                    }
                    for l in sandbox.spoken_of(pilot) {
                        *self.his.own_spoken.entry(l.head).or_default() += 1;
                    }
                }
                // His guided shots, said with their seeker's target.
                let locked: BTreeSet<(usize, u32)> = sandbox.pilots[pilot]
                    .mech
                    .last_shots
                    .iter()
                    .filter_map(|shot| Some((shot.slot, shot.target?)))
                    .collect();
                for (slot, target) in locked {
                    println!(
                        "net: they fired weapon {slot} at tick {}, its seeker on {target}",
                        sandbox.tick
                    );
                }
                // **His shots' impacts are the server's** (below): the
                // prediction holds no other actor, so a shot of his that
                // struck one flew on and struck the ground behind it, heard
                // there, while the server's impact on the Mech was silent.
                // Its impact sounds are left out, each impact then heard
                // once, where the server says it struck.
                let (kept, left) = net_shots::without_impacts(sounds, &sandbox.step_impacts);
                self.second.heard.his_impacts_left += left;
                // **What the server tells him is the server's** (a breach,
                // a critical, his fall's crash, a kill's line: protocol 13),
                // heard once; the rest is his own, at once.
                runtime.sounds.extend(
                    kept.into_iter()
                        .filter(|r| !told::left_to_server(r.resource)),
                );
                runtime.spoken.extend(told::own_spoken(sandbox, pilot));
                // **His own jolts**, a landing's and a contact's, at once as
                // single player's step asks them; a shot's is the server's
                // (ADR 0117).
                if let Some(copy) = runtime.pilots.get_mut(0) {
                    copy.jolts.extend(
                        sandbox.pilots[pilot].jolts.iter().filter(|j| {
                            j.cause != mercs_sim::mission_runtime::JoltCause::Projectile
                        }),
                    );
                }
            }
        } else if let Some(blank) = &self.blank {
            runtime.projectiles = blank.clone();
        }
        // **What the server told him of his own Mech** (ADR 0117): the
        // step's blows, a shot's jolt, a dip, presented as single player's
        // step leaves them.
        for t in std::mem::take(&mut self.told) {
            match t.cue {
                mercs_net::msg::Cue::Sound { resource, .. } => {
                    *self.his.told_sounds.entry(resource).or_default() += 1;
                }
                mercs_net::msg::Cue::Line { line, .. } => {
                    *self.his.told_lines.entry(line).or_default() += 1;
                }
                mercs_net::msg::Cue::Spoken { .. } => self.his.told_spoken += 1,
                _ => {}
            }
            told::present(runtime, &t.cue);
        }
        // The message bar's lines, as a banner takes it.
        if std::mem::take(&mut self.clear_bar) {
            runtime.message_bar.clear();
        }
        if std::mem::take(&mut self.ending_lines_down) {
            take_ending_lines_down(&mut runtime.message_bar);
        }
        for (line, ticks) in std::mem::take(&mut self.banners) {
            let now = runtime.tick;
            runtime
                .message_bar
                .post(&line, mercs_sim::message_bar::BANNER_PRIORITY, ticks, now);
            self.posted.push(line);
            // Lines long gone from the bar are forgotten.
            if self.posted.len() > 8 {
                self.posted.remove(0);
            }
        }
        self.post_notes(runtime);
        // **The lance's voice** for each order told him: the report single
        // player's lance makes for it, to the addressee it was given
        // (`MissionRuntime::post_report`: the point's voice, both points'
        // for the whole lance), on his own bar.
        for order in std::mem::take(&mut self.orders_told) {
            let report = usize::try_from(order.command)
                .ok()
                .and_then(mercs_sim::command_computer::order_for_command)
                .and_then(|o| o.report);
            if let Some(report) = report {
                runtime.post_report(report, order.addressee);
                println!(
                    "net: the lance's report {report} for order {} to {} posted",
                    order.command, order.addressee
                );
            }
        }
        // The mark comes down when its target is destroyed (the owner's
        // ask, 2026-11-29) or no longer drawn.
        if let Some((id, _)) = &self.ordered {
            let pose = self.drawn.iter().find(|d| d.id == *id).map(|d| &d.pose);
            let why = match pose {
                None => Some("no longer drawn"),
                Some(pose) if net_puppet::told(pose).destroyed => Some("destroyed"),
                Some(_) => None,
            };
            if let Some(why) = why {
                println!("net: the order's mark down: actor {id} {why}");
                self.ordered = None;
            }
        }
        self.say_radar(runtime);
        // **The bar's lines come down as they run out** (ADR 0131): single
        // player's step does this for every pilot's bar (`0x10042FAF`, the
        // draw's), and the copy is presented, not stepped, so every line
        // on it ('Bot1' exited the game., his ending, a told computer line)
        // stayed until another took its slot.
        runtime.message_bar.step(runtime.tick);
        self.log_bar(runtime);
        // Everyone else, from the picture.
        let drawn: BTreeMap<ActorId, &mercs_net::interp::Pose> =
            self.drawn.iter().map(|d| (d.id, &d.pose)).collect();
        let (mut shown, mut parked) = (0, 0);
        let mut first_seen = BTreeSet::new();
        // What the server says of each drawn actor's death
        // (`net_puppet::told`); of the player's own, what his predicted Mech
        // holds of it (`net_puppet::own_told`: its sections lost, its death,
        // its wreck come apart, as the server told them). Told his death
        // alone, his copy threw nothing of him (ADR 0120, *The player's own
        // death*).
        let mut deaths = runtime
            .pilots
            .first()
            .map(|p| {
                let predicted = if self.predictor.next_tick().is_some() {
                    self.predictor.mech()
                } else {
                    &p.mech
                };
                (self.own_id, net_puppet::own_told(predicted))
            })
            .into_iter()
            .collect::<Vec<_>>();
        for (&id, &at) in &self.table {
            if id == self.own_id {
                continue;
            }
            let Some(mech) = net_puppet::mech_mut(runtime, at) else {
                continue;
            };
            match drawn.get(&id) {
                Some(pose) => {
                    net_puppet::pose(mech, pose);
                    net_puppet::lifecycle(runtime, at, Some(pose));
                    shown += 1;
                    if self.seen.insert(id) {
                        first_seen.insert(id);
                    }
                    deaths.push((id, net_puppet::told(pose)));
                }
                None => {
                    net_puppet::park(mech);
                    net_puppet::lifecycle(runtime, at, None);
                    parked += 1;
                }
            }
        }
        self.second.drawn = shown;
        // **A fallen Mech topples**, as the simulation topples one, a step
        // a step (one first seen fallen at once), and its crash is heard
        // where it lands.
        for (&id, &at) in &self.table {
            if id == self.own_id || !drawn.contains_key(&id) {
                continue;
            }
            let ticks = if first_seen.contains(&id) {
                net_puppet::FALLEN_CATCH_UP_TICKS
            } else {
                1
            };
            if let Some(at) = net_puppet::topple(runtime, at, ticks) {
                runtime.request_sound(mercs_sim::audio::CRASH_SOUND, 0, Some(at));
            }
        }
        // **The AI actors holding a lock on him**, as the server says
        // (protocol 13): the Enhanced HUD's LOCKED ON.
        let by = self.own.as_ref().map_or(&[][..], |o| &o.locked_on_by[..]);
        net_puppet::locked_on(runtime, &self.table, by);
        // **Where each stands, published** to its placement and world
        // record, which the target box, the pane's range and the viewpoint
        // read (`net_puppet::publish`): the player's own and every other.
        for &at in self.table.values() {
            net_puppet::publish(runtime, at);
        }
        // **A death, drawn as single player draws it** (`presented::Deaths`;
        // the owner's flight of `4f10b6c6`: a helicopter he killed simply
        // disappeared, its explosion under where it was): a section the
        // server newly calls destroyed throws its parts (its nodes were only
        // hidden, and a vehicle's centre torso is its whole body), a death
        // is lit at the body origin (it was lit at the model's frame, a
        // helicopter's on the ground under it), a wreck carries its burn as
        // it falls, comes apart where the server says it did, and is whole
        // again when seated again.
        for (id, told) in deaths {
            let shown = if id == self.own_id {
                net_puppet::present_own(&mut self.deaths, runtime, id, told, &mut self.own_apart)
            } else {
                self.deaths.present(runtime, id, told)
            };
            if shown.died || shown.scattered || shown.thrown > 0 {
                let (class, lift) = self
                    .table
                    .get(&id)
                    .and_then(|&at| net_puppet::mech_mut(runtime, at))
                    .map_or((-1, 0.0), |m| {
                        (m.spec.actor_class, m.classic_origin().y - m.position.y)
                    });
                // What its throws had: an AI's scatter list and the nodes
                // gone before; a pilot's section and scatter lists (the
                // player's own among them); the parts in flight.
                let lists = match self.table.get(&id) {
                    Some(&net_puppet::Puppet::Ai(i)) => {
                        runtime.ai.get(i).map_or_else(String::new, |a| {
                            format!(
                                "its scatter list {} nodes, {} gone, ",
                                runtime
                                    .scatter_throws
                                    .get(a.actor_index)
                                    .map_or(0, Vec::len),
                                runtime.thrown_nodes_of_actor(a.actor_index).len(),
                            )
                        })
                    }
                    Some(&net_puppet::Puppet::Pilot(p)) => {
                        runtime.pilots.get(p).map_or_else(String::new, |pilot| {
                            format!(
                                "its section lists {} nodes, its scatter list {} nodes, ",
                                pilot.section_throws.iter().map(Vec::len).sum::<usize>(),
                                pilot.scatter_throws.len(),
                            )
                        })
                    }
                    None => String::new(),
                };
                println!(
                    "net: {id} (class {class}) {} at tick {}, {} parts thrown, lit {:.0} m over its frame ({lists}{} parts in flight)",
                    if shown.scattered {
                        "came apart"
                    } else if shown.died {
                        "died"
                    } else {
                        "lost a section"
                    },
                    runtime.tick,
                    shown.thrown,
                    lift / 100.0,
                    runtime.effects.parts().len()
                );
            }
        }
        if self.burn_trace {
            let at: BTreeMap<ActorId, ([f64; 3], u8)> = drawn
                .iter()
                .map(|(&id, pose)| (id, (pose.position, pose.flags)))
                .collect();
            Self::trace_burns(&mut self.burns, &self.table, runtime, &at);
        }
        // **What the server says of each other actor, and what the copy
        // holds of it**, a line each time the wire's visible damage or
        // drawn states change (ADR 0120's instrument): the sections it
        // calls lost and damaged, its flags, and the copy's marks, death,
        // fall and throw lists.
        for (&id, pose) in &drawn {
            let said = (pose.visible_damage, pose.flags);
            if id == self.own_id || self.told_said.get(&id) == Some(&said) {
                continue;
            }
            self.told_said.insert(id, said);
            if let Some(&at) = self.table.get(&id) {
                println!(
                    "net: {id} told: {} (tick {})",
                    net_puppet::told_line(runtime, at, pose),
                    runtime.tick
                );
            }
        }
        self.second.parked = parked;
        // The nearest other actor drawn, from the player's eye line.
        self.second.nearest = None;
        self.nearest = None;
        if let Some(me) = runtime.pilots.first().map(|p| p.mech.clone())
            && let Some(piece) = self.args.face_scenery
        {
            // `--net-face-scenery`: that piece's middle alone (id 0).
            if let Some(target) = runtime.scenery.get(piece) {
                let middle = mercs_sim::movement::Vector3 {
                    x: (target.min.x + target.max.x) * 0.5,
                    y: (target.min.y + target.max.y) * 0.5,
                    z: (target.min.z + target.max.z) * 0.5,
                };
                let (metres, off) = net_puppet::bearing_to(&me, middle);
                self.second.nearest = Some((0, metres, off));
                self.nearest = Some((0, metres, off));
            }
        } else if let Some(me) = runtime.pilots.first().map(|p| p.mech.clone()) {
            for (&id, &at) in &self.table {
                // `--net-face`: that actor alone.
                if id == self.own_id
                    || !drawn.contains_key(&id)
                    || self.args.face.is_some_and(|face| face != id)
                {
                    continue;
                }
                if let Some(other) = net_puppet::mech_mut(runtime, at) {
                    let (metres, off) = net_puppet::bearing(&me, other);
                    if self.second.nearest.is_none_or(|(_, m, _)| metres < m) {
                        self.second.nearest = Some((id, metres, off));
                    }
                    if self.nearest.is_none_or(|(_, m, _)| metres < m) {
                        self.nearest = Some((id, metres, off));
                    }
                }
            }
        }
        // The lock and its pane, the server's: the held target, and the
        // missile lock the HUD's lock reticle and its progress draw.
        let lock = self.target.as_ref().map(|t| t.target);
        if let Some(pilot) = runtime.pilots.get_mut(0) {
            pilot.lock = lock
                .and_then(|id| u16::try_from(id).ok())
                .map(mercs_sim::ai::TargetHandle);
            pilot.missile_lock = self.told_lock();
        }
        // **The lock made or lost, said** once each way, with the target.
        let made = self.told_lock().locked;
        if made != self.lock_made {
            self.lock_made = made;
            println!(
                "net: missile lock {} at tick {} on {lock:?}",
                if made { "made" } else { "lost" },
                runtime.tick
            );
        }
        if let Some(status) = &self.target
            && let Some(&at) = self.table.get(&status.target)
            && let Some(mech) = net_puppet::mech_mut(runtime, at)
        {
            net_puppet::pane(mech, status);
        }
        // The lock, measured: where its world record stands (what the box
        // and the pane's range read) against where its Mech is drawn.
        if let Some(id) = lock
            && let Some(&at) = self.table.get(&id)
            && let Ok(slot) = u16::try_from(id)
            && let Some(record) = runtime.world.position(mercs_sim::ai::TargetHandle(slot))
            && let Some(me) = runtime.pilots.first().map(|p| p.mech.position)
            && let Some(mech) = net_puppet::mech_mut(runtime, at)
        {
            let metres = |p: mercs_sim::movement::Vector3| (p.x - me.x).hypot(p.z - me.z) / 100.0;
            self.second.lock = Some((
                id,
                mech.spec.actor_class,
                metres(record),
                metres(mech.position),
            ));
        }
        // **Others' shots and their impacts, as the others are drawn**
        // (`net_shots`): each fire event due at the render tick heard as
        // single player hears another's shot (`present_shot_sound`: the
        // weapon's own sound at his posed muzzle, for the first projectile
        // of its cycle as the event says) and flown from that muzzle toward
        // its aim, as far as it has come since; each impact drawn where the
        // server says it struck (one on the player was drawn on arrival)
        // and ending the shot it struck with. Then one tick of every shot in
        // flight, and each put in the drawn pool beside the player's own.
        let (fires, impacts) = self.shots.release(self.render_tick);
        for fire in fires {
            // A shooter not drawn (parked) is neither heard nor seen firing.
            let Some(&at) = self.table.get(&fire.shooter) else {
                continue;
            };
            if !crate::net_shots::drawn(runtime, at) {
                continue;
            }
            let kind = net_shots::shooter_kind(runtime, at);
            self.second.heard.fired[kind] += 1;
            if runtime
                .present_shot_sound(fire.shooter, usize::from(fire.weapon), fire.first_of_cycle)
                .is_some()
            {
                self.second.heard.fired_heard[kind] += 1;
            }
            let age = self
                .render_tick
                .map_or(0, |r| (r - f64::from(fire.tick)).max(0.0) as u32);
            if self
                .shots
                .launch(runtime, at, &fire, age, fire.first_of_cycle)
                && let Some(mech) = net_puppet::mech_mut(runtime, at)
            {
                let kind = mech
                    .spec
                    .weapons
                    .get(usize::from(fire.weapon))
                    .map_or(-1, |mount| mount.class.weapon_type);
                println!(
                    "net: {} fired weapon {} (type {kind}) at tick {}, drawn {age} ticks on",
                    fire.shooter, fire.weapon, fire.tick
                );
            }
        }
        for (impact, shown) in impacts {
            if !shown {
                self.impacts.push(impact);
            }
            let _ = self.shots.end_at(&impact);
        }
        self.shots.advance(runtime, &mut self.random);
        // **The player's own shots stopped where they strike** what the
        // prediction does not hold: another actor as drawn, or where the
        // server's impact for one landed.
        if self.predictor.next_tick().is_some() {
            let targets = net_shots::others_volumes(runtime, &self.table, self.own_id);
            let tick = self.predictor.session().runtime.tick;
            self.own_shots
                .stop(&mut runtime.projectiles, tick, &targets);
        }
        if self.args.hide_own_shots
            && let Some(blank) = &self.blank
        {
            runtime.projectiles = blank.clone();
        }
        self.shots.draw_into(&mut runtime.projectiles);
        // **The impacts, drawn and heard as single player's step spawns
        // them** (`present_impact`: the effect set on the actor it struck,
        // and its record's sound where the pool placed it; the owner's
        // report of 2026-11-02, every impact was spawned silent). His own
        // shots' too: the prediction's impact sounds were left for these
        // (above), so each is heard once, where the server says it struck.
        for impact in std::mem::take(&mut self.impacts) {
            if impact.kind == u8::MAX {
                continue;
            }
            let p = mercs_net::quant::dequantise_position(impact.position);
            let at = mercs_sim::movement::Vector3 {
                x: p[0],
                y: p[1],
                z: p[2],
            };
            self.second.heard.impacts += 1;
            let (_, heard) = runtime.present_impact(
                i32::from(impact.kind),
                at,
                Some(impact.shooter),
                impact.target,
                &mut self.random,
            );
            if heard.is_some() {
                self.second.heard.impacts_heard += 1;
            }
        }
        // **The fires ride the Mechs they were set on**, every pilot's and
        // bot's as posed, as the server's step moves them before it ages
        // its pool (ADR 0122, part three's third amendment): the copy's
        // pool never moved one, so a fire's place (the original's card and
        // pulse at the feet, `MERCS_FLAMER_AT=feet`) stayed where it struck.
        runtime.follow_tracking_effects();
        let support = &runtime.support;
        let _ = runtime.effects.advance(
            1,
            &|at| support.height_at(at.x, at.z, at.y),
            &mut self.random,
        );
        // **The pool's own sounds, heard**: a death's blast, a thrown part
        // exploding, a wreck's pop, which single player's step asks for at
        // its end. Nothing asked for the copy's, so a death was silent.
        self.second.heard.pool_heard += runtime.present_effect_sounds(&mut self.random) as u64;
        // What the copy presents of blows on him (ADR 0117's instrument).
        if let Some(pilot) = runtime.pilots.first() {
            use mercs_sim::mission_runtime::JoltCause;
            self.his.hits += pilot.hits.len() as u32;
            self.his.hit_damage += pilot.hits.iter().map(|h| h.damage).sum::<f32>();
            for jolt in &pilot.jolts {
                self.his.jolts[match jolt.cause {
                    JoltCause::Projectile => 0,
                    JoltCause::Landing => 1,
                    JoltCause::Collision => 2,
                }] += 1;
            }
            self.his.dips = pilot.palette_dips;
        }
        self.his.locked_on = self
            .his
            .locked_on
            .max(runtime.ai_locked_on_player().count());
        self.swap_watched(runtime);
    }

    /// **The watched pilot presented as pilot 0** (ADR 0222 §11, C12g): his
    /// record, with the figures the server told of his cockpit, swapped into
    /// pilot 0's place, so the camera, the cockpit and the HUD (which read
    /// pilot 0) are his and every actor keeps its own index (the spectator's
    /// wreck stays where it lies); the cockpit-or-chase choice stays the
    /// spectator's. The copy's build makes the same swap for a seat past the
    /// first. Only while watching, and undone at the next presentation.
    fn swap_watched(&mut self, runtime: &mut mercs_sim::mission_runtime::MissionRuntime) {
        if self.ending != PilotEnding::Watching {
            return;
        }
        let Some(watched) = &self.watched else {
            return;
        };
        let Some(&net_puppet::Puppet::Pilot(p)) = self.table.get(&watched.actor) else {
            return;
        };
        if p == 0 || p >= runtime.pilots.len() {
            return;
        }
        net_puppet::watched_status(&mut runtime.pilots[p].mech, watched);
        let cockpit = runtime.pilots[0].cockpit_view;
        runtime.pilots.swap(0, p);
        runtime.pilots[0].cockpit_view = cockpit;
        self.spectating = Some(p);
        if self.announced_watch != Some(watched.actor) {
            // The first watched pilot: the death's camera put away (a
            // co-op match alone tells a watched pilot).
            if self.announced_watch.is_none() {
                self.began_watching = true;
            }
            self.announced_watch = Some(watched.actor);
            let name = self.name_of_copy_pilot(p);
            let at = |m: &mercs_sim::mech::MechState| [m.position.x, m.position.z];
            println!(
                "net: watching {name} (actor {}): the view at {:?}, his own wreck at {:?}",
                watched.actor,
                at(&runtime.pilots[0].mech),
                at(&runtime.pilots[p].mech)
            );
            self.banners.push((
                format!("Watching {name}: [ and ] for another, V for the view."),
                mercs_sim::message_bar::VOICE_DURATION_TICKS,
            ));
        }
    }

    /// **Whether pilot 0 is a watched pilot's** (ADR 0222 §11): the
    /// spectator's swap made, so what pilot 0 fires is not the player's.
    pub(crate) fn watching(&self) -> bool {
        self.spectating.is_some()
    }

    /// A spectator can see another pilot's HUD but has no local warning to play.
    pub(crate) fn local_pilot_flying(&self) -> bool {
        self.ending == PilotEnding::Flying && self.ended.is_none() && self.disconnected.is_none()
    }

    /// The spectator's swap undone.
    fn unswap_watched(&mut self, runtime: &mut mercs_sim::mission_runtime::MissionRuntime) {
        if let Some(p) = self.spectating.take()
            && p < runtime.pilots.len()
        {
            let cockpit = runtime.pilots[0].cockpit_view;
            runtime.pilots.swap(0, p);
            runtime.pilots[0].cockpit_view = cockpit;
        }
    }

    /// The name of the copy's pilot `p`: the copy's pilot 0 is this
    /// player's slot and that slot's index holds slot 0 ([`build`]), every
    /// other index its own slot; the name the score board gives that slot.
    fn name_of_copy_pilot(&self, p: usize) -> String {
        let own = usize::from(self.slot);
        let slot = if p == 0 {
            own
        } else if p == own {
            0
        } else {
            p
        };
        self.scores
            .as_ref()
            .and_then(|b| b.players.iter().find(|l| usize::from(l.slot) == slot))
            .map(|l| l.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("slot {slot}"))
    }

    /// **`[` and `]` while down** (ADR 0222 §11): the previous and next
    /// living player asked for, once a press (the group keys fire nothing
    /// once the Mech is down).
    fn ask_to_watch(&mut self, fire_group: Option<u8>) {
        let pressed = fire_group.filter(|g| self.watch_key != Some(*g));
        self.watch_key = fire_group;
        if !matches!(self.ending, PilotEnding::Down | PilotEnding::Watching) {
            return;
        }
        let forward = match pressed {
            Some(0) => false,
            Some(1) => true,
            _ => return,
        };
        println!(
            "net: asks to watch the {} player",
            if forward { "next" } else { "previous" }
        );
        self.net
            .send_reliable(ClientReliable::Watch { forward }.encode());
    }

    fn close_second(&mut self, now: Instant) {
        if now < self.next_second {
            return;
        }
        self.next_second += Duration::from_secs(1);
        let s = std::mem::take(&mut self.second);
        let stats = self.predictor.stats();
        // **What the shots made heard this second** (the owner's report of
        // 2026-11-02), on a line of its own when there was any.
        self.heard.add(&s.heard);
        if s.heard.fired.iter().sum::<u64>() + s.heard.impacts + s.heard.pool_heard > 0 {
            println!("net: heard: {}", s.heard.line());
        }
        // **What reached him of his own Mech** (ADR 0117's instrument).
        let his = std::mem::take(&mut self.his);
        if !his.quiet() {
            println!(
                "net: their Mech: presented hits {} ({:.3} damage) jolts projectile {} landing {} contact {}, dips {} in all; told sounds {:?} lines {:?} spoken {}; locked on by {} at most; the prediction's own jolts landing {} contact {}, hits {}, sounds {:?}, lines {:?}, spoken {:?}; their shots by weapon predicted {:?} served {:?}",
                his.hits,
                his.hit_damage,
                his.jolts[0],
                his.jolts[1],
                his.jolts[2],
                his.dips,
                his.told_sounds,
                his.told_lines,
                his.told_spoken,
                his.locked_on,
                his.own_jolts[0],
                his.own_jolts[1],
                his.own_hits,
                his.own_sounds,
                his.own_lines,
                his.own_spoken,
                his.predicted,
                his.served
            );
        }
        self.his.dips = his.dips;
        if self.predictor.next_tick().is_some() {
            let zero: Vec<usize> = self.own.as_ref().map_or_else(Vec::new, |o| {
                (0..o.internal.len())
                    .filter(|&s| o.internal[s] == 0)
                    .collect()
            });
            let said = format!(
                "the prediction's {}; the server's sections at no structure {zero:?}, weapons destroyed {:?}; corrections for damage {}",
                mercs_netclient::predict::losses(self.predictor.mech()),
                self.own.as_ref().map_or_else(Vec::new, |o| (0..64)
                    .filter(|w| o.damage.weapons >> w & 1 != 0)
                    .collect::<Vec<u32>>()),
                self.predictor.stats().damage_corrections
            );
            if said != self.losses_said {
                println!(
                    "net: their Mech at tick {}: {said}",
                    self.predictor.next_tick().unwrap_or(0)
                );
                self.losses_said = said;
            }
        }
        println!(
            "net: {:.0} s | snapshots {} missed {} | stamped {} | predicted agreed {} corrected {} (in all {} of {}) | others drawn {} parked {} (seen {}){}{} | frames extrapolated {} held {} | fire {} impacts {} | others' shots {} in flight, {} launched, {} ended at impacts, {} impacts unmatched, {} refused, {} nearest a shot already ended, {} ran out of life ({} hovering) | their shots stopped {} at actors {} at impacts | interp {:.0} ms rtt {:.1} ms lead {:.1} ms | inputs repeated {} | start-ups {} | frames: longest {:.1} ms, {} later than {:.1} ms | {:?}",
            self.first_stamped_at
                .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64()),
            s.snapshots,
            s.missed,
            s.stamped,
            s.agreed,
            s.corrections,
            stats.agreed,
            stats.compared,
            s.drawn,
            s.parked,
            self.seen.len(),
            s.nearest.map_or(String::new(), |(id, m, off)| format!(
                ", nearest {id} at {m:.0} m {off:+.0} deg"
            )),
            s.lock
                .map_or(String::new(), |(id, class, record, mech)| format!(
                    ", lock {id} (class {class}) record {record:.1} m drawn {mech:.1} m"
                )),
            s.extrapolated,
            s.held,
            s.fires,
            s.impacts,
            self.shots.in_flight(),
            self.shots.counts.launched,
            self.shots.counts.ended,
            self.shots.counts.unmatched,
            self.shots.counts.refused,
            self.shots.counts.taken_again,
            self.shots.counts.ran_out,
            self.shots.counts.ran_out_hovering,
            self.own_shots.counts.at_actor,
            self.own_shots.counts.at_impact,
            self.interp.delay().as_secs_f64() * 1000.0,
            self.net
                .stats()
                .map_or(0.0, |l| l.rtt.as_secs_f64() * 1000.0),
            self.clock.lead().as_secs_f64() * 1000.0,
            s.repeats,
            s.startups,
            s.frame_max.as_secs_f64() * 1000.0,
            s.late_frames,
            self.clock.config().send_interval.as_secs_f64() * 1000.0,
            self.ending,
        );
    }

    /// Whether the game is over for this window: once the match's end has
    /// been held ([`ENDING_HOLD`]), whatever the connection does meanwhile
    /// (the server closes it a second after the end); at once on a
    /// disconnect before any end.
    fn done(&self, now: Instant) -> bool {
        if let Some(over) = over(
            self.ended.map(|(_, at)| at),
            self.disconnected.is_some(),
            now,
        ) {
            return over;
        }
        match (self.args.seconds, self.first_stamped_at) {
            (Some(seconds), Some(at)) => now.saturating_duration_since(at).as_secs_f64() >= seconds,
            _ => false,
        }
    }

    /// **Whether the mission is live for this player**: his first tick has
    /// been stamped, at the match's start, in a match under way or back in
    /// one he left.
    pub(crate) fn live(&self) -> bool {
        self.first_stamped_at.is_some()
    }

    /// **Why the connection was lost**, when it was lost before the
    /// match's end (after it, the server closing it is the end's own).
    fn lost(&self) -> Option<String> {
        self.ended
            .is_none()
            .then(|| self.disconnected.clone())
            .flatten()
    }

    /// **His kills line** (the HUD's element 29), as the newest board says
    /// it: nought before any.
    pub(crate) fn kills(&self) -> i32 {
        self.scores
            .as_ref()
            .and_then(|board| board.line(self.slot))
            .map_or(0, |line| line.kills)
    }

    /// **Whether the message bar's `line` is one this client put there**:
    /// the net game's own lines (his ending, the match's end and its
    /// scores), which the Enhanced HUD lets through its empty bar.
    pub(crate) fn own_line(&self, line: &[u8]) -> bool {
        let end = line.iter().position(|&b| b == 0).unwrap_or(line.len());
        let text = &line[..end];
        !text.is_empty() && self.posted.iter().any(|posted| posted.as_bytes() == text)
    }

    /// **The prediction's side of `MERCS_OWN_WALK_TRACE`**
    /// (`feet_trace::own`): its next tick, its own pose (the drawn one
    /// less the eased offset), whether it eases one out, and its counts.
    pub(crate) fn own_trace(&self) -> String {
        let p = self.predictor.pose();
        let s = self.predictor.stats();
        format!(
            " | pred next {} at {:.2},{:.2},{:.2} hdg {:.3} easing {} steps {} replayed {} compared {} agreed {} corrections {} restarts {} stale {} alpha {:.3}",
            self.predictor.next_tick().map_or(-1, i64::from),
            p.position[0],
            p.position[1],
            p.position[2],
            p.heading,
            u8::from(self.predictor.easing()),
            s.steps,
            s.replayed,
            s.compared,
            s.agreed,
            s.corrections.len(),
            s.restarts,
            s.stale,
            self.alpha.unwrap_or(f32::NAN),
        )
    }

    fn leave(&mut self) {
        let stats = self.predictor.stats();
        println!(
            "net: left; prediction: {} server states compared, {} agreed exactly, {} armour told without a replay, {} corrections; {} other actors drawn",
            stats.compared,
            stats.agreed,
            stats.armour_told,
            stats.corrections.len(),
            self.seen.len()
        );
        if stats.wrecks_told > 0 {
            println!(
                "net: followed {} server wreck states without replay",
                stats.wrecks_told
            );
        }
        println!("net: heard in all: {}", self.heard.line());
        self.net.disconnect("the player left");
    }
}

/// **A recorded flight's input for tick `t`** when its tick 0 is stamped
/// `first`: the actions in force and the orders given on it, the flight
/// looped (the bot's rule, `mercs_server::bot`).
fn flight_input(flight: &Flight, first: Tick, t: Tick) -> (ActionState, Vec<SimInput>) {
    let end = i64::from(flight.end_tick.max(1));
    let ft = (i64::from(t) - i64::from(first)).rem_euclid(end) as i32;
    let orders = flight
        .inputs
        .iter()
        .filter(|r| r.tick == ft && r.pilot == 0)
        .map(|r| r.input)
        .collect();
    let actions = match flight.actions.partition_point(|(at, _)| *at <= ft) {
        0 => ActionState::default(),
        n => flight.actions[n - 1].1.into(),
    };
    (actions, orders)
}

/// How near `--net-seek` walks to the actor it turns to, metres.
const SEEK_STAND_OFF_METRES: f32 = 60.0;

/// **Beyond this `--net-seek` walks at full throttle**, metres (half within
/// it): a vehicle `--net-face` names may hover a kilometre off.
const SEEK_FAR_METRES: f32 = 300.0;

/// How near `--net-seek` walks to the actor `--net-face` names, metres: a
/// helicopter 100 m up stands about 22 degrees over the horizon from here.
const SEEK_FACE_STAND_OFF_METRES: f32 = 250.0;

/// **`--net-seek`'s turn** toward an actor `off` degrees off the torso's
/// facing ([`net_puppet::bearing`]), full beyond 20 degrees. The sign is
/// the self-test's finding: the other sign turned a bearing of -116
/// degrees out to 180 and held it there.
fn seek_turn(off: f32) -> f32 {
    (off / 20.0).clamp(-1.0, 1.0)
}

/// **Whether the window is done by the match's end or the connection's**:
/// held [`ENDING_HOLD`] from an end whatever the connection does; at once
/// on a disconnect with no end; `None`, undecided by either.
fn over(ended_at: Option<Instant>, disconnected: bool, now: Instant) -> Option<bool> {
    match ended_at {
        Some(at) => Some(now.saturating_duration_since(at) > ENDING_HOLD),
        None => disconnected.then_some(true),
    }
}

/// The message bar's line as the match ends.
fn end_banner(end: MatchEnd) -> &'static str {
    match end {
        MatchEnd::Objectives => "The match is over: its objectives are met.",
        MatchEnd::Host => "The match is over: the host ended it.",
        MatchEnd::Won(0) => "The match is over: squad A's goals are met.",
        MatchEnd::Won(1) => "The match is over: squad B's goals are met.",
        MatchEnd::Won(_) => "The match is over: a squad's goals are met.",
    }
}

/// A board's line as the player in `slot` reads it: "You" for his own.
///
/// A closed entry ([`Presence::Left`], ADR 0127) is never his, even in his
/// slot: it is a pilot who flew the slot before and left early, and says so.
fn name_of(line: &mercs_net::msg::ScoreLine, slot: mercs_net::msg::Slot) -> String {
    let left = line.presence == Presence::Left;
    if line.slot == slot && !left {
        "You".to_owned()
    } else if line.name.is_empty() {
        format!("Slot {}", line.slot)
    } else if left {
        format!("{} (left early)", line.name)
    } else {
        line.name.clone()
    }
}

/// **Which squad won**, as the player reads it (ADR 0142): his own, or the
/// other.
fn squad_won(team: mercs_net::msg::Team, own: mercs_net::msg::Team) -> String {
    let name = match team {
        0 => "A".to_owned(),
        1 => "B".to_owned(),
        n => n.to_string(),
    };
    if team == own {
        format!("Your squad ({name}) wins.")
    } else {
        format!("Squad {name} wins.")
    }
}

/// **A success, as the original's receiver of `SU` posts it**
/// (`0x1002268E`, `'%s' successful.`): the succeeding pilot's name, his
/// board line's (a slot's number when the board has none yet).
fn success_line(board: Option<&ScoreBoard>, slot: mercs_net::msg::Slot) -> String {
    let name = board
        .and_then(|b| b.line(slot))
        .map(|l| l.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("Slot {slot}"));
    format!("'{name}' successful.")
}

/// **The original's priority for the network's lines** on the message bar
/// (`0x50`, between a voice line's `0x32` and a banner's `0x64`): it can
/// take a voice line's slot, not a banner's.
const NET_LINE_PRIORITY: i32 = 0x50;

/// **Who exited the game** between two boards: each other pilot whose
/// line went from in the match to [`Presence::Gone`], as the original's
/// HUD said it (`'%s' exited the game.`). The first board says nothing.
fn exited(
    before: Option<&ScoreBoard>,
    board: &ScoreBoard,
    own: mercs_net::msg::Slot,
) -> Vec<String> {
    let Some(before) = before else {
        return Vec::new();
    };
    board
        .players
        .iter()
        .filter(|l| l.presence == Presence::Gone && l.slot != own && !l.name.is_empty())
        .filter(|l| {
            before
                .line(l.slot)
                .is_some_and(|b| b.presence != Presence::Gone)
        })
        .map(|l| format!("'{}' exited the game.", l.name))
        .collect()
}

/// The board's scores, best first, at most `most` of them: "Ann 2, You 1".
fn scores_line(board: &ScoreBoard, slot: mercs_net::msg::Slot, most: usize) -> String {
    let mut lines: Vec<&mercs_net::msg::ScoreLine> = board.players.iter().collect();
    lines.sort_by_key(|l| (std::cmp::Reverse(l.score), l.slot));
    if lines.is_empty() {
        return "none".to_owned();
    }
    lines
        .iter()
        .take(most)
        .map(|l| format!("{} {}", name_of(l, slot), l.score))
        .collect::<Vec<_>>()
        .join(", ")
}

/// **The board on the console**: [`scores_line`]'s every line, each whose
/// kills line differs from its score with its kills beside it ("You 0
/// (kills 1)"), so a log says what the kills line counted that the score
/// did not.
fn console_scores(board: &ScoreBoard, slot: mercs_net::msg::Slot) -> String {
    let mut lines: Vec<&mercs_net::msg::ScoreLine> = board.players.iter().collect();
    lines.sort_by_key(|l| (std::cmp::Reverse(l.score), l.slot));
    if lines.is_empty() {
        return "none".to_owned();
    }
    lines
        .iter()
        .map(|l| {
            let kills = if l.kills == l.score {
                String::new()
            } else {
                format!(" (kills {})", l.kills)
            };
            format!("{} {}{kills}", name_of(l, slot), l.score)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// **What his kills line counted that the score does not** (ADR 0116's
/// amendment, 2026-11-03), said after the result: the kills line counts
/// every hostile he destroyed (`0x10035EF6`), the score only pilots' Mechs
/// (the kill matrix, `0x10021F74`). On a MercNet map only pilots stand, so
/// the two agree and nothing is said; on a single-player scene flown as a
/// net game the scene's AI counts on the kills line alone. Empty when his
/// line has no difference.
fn unscored(board: &ScoreBoard, slot: mercs_net::msg::Slot) -> String {
    let Some(line) = board.line(slot) else {
        return String::new();
    };
    match line.kills - line.score {
        0 => String::new(),
        1 => " Your 1 AI kill is not scored.".to_owned(),
        n => format!(" Your {n} AI kills are not scored."),
    }
}

/// **The match's result on the message bar**, under the end's line: the
/// winner and the next few, a tie's names, or a team game's scores (the
/// simulation names no leader in a team game); then what his kills line
/// counted that the score does not ([`unscored`]).
fn result_line(board: &ScoreBoard, slot: mercs_net::msg::Slot) -> String {
    format!("{}{}", standing(board, slot), unscored(board, slot))
}

/// The result's standing: the winner, a tie or the scores.
fn standing(board: &ScoreBoard, slot: mercs_net::msg::Slot) -> String {
    let rest = |except: &[&mercs_net::msg::ScoreLine]| {
        let others = ScoreBoard {
            players: board
                .players
                .iter()
                .filter(|l| !except.contains(l))
                .cloned()
                .collect(),
            leader: None,
        };
        if others.players.is_empty() {
            String::new()
        } else {
            format!(" {}.", scores_line(&others, slot, RESULT_NAMES))
        }
    };
    match board.leader {
        Some(ScoreLeader::Player(_) | ScoreLeader::Left(_)) if board.leader_line().is_some() => {
            let line = board.leader_line().expect("the winner's line");
            let who = name_of(line, slot);
            let verb = if who == "You" { "win" } else { "wins" };
            format!("{who} {verb} with {}.{}", line.score, rest(&[line]))
        }
        Some(ScoreLeader::Tie) => {
            let best = board.players.iter().map(|l| l.score).max().unwrap_or(0);
            let tied: Vec<&mercs_net::msg::ScoreLine> =
                board.players.iter().filter(|l| l.score == best).collect();
            let names: Vec<String> = tied.iter().map(|l| name_of(l, slot)).collect();
            format!("A tie at {best}: {}.{}", names.join(", "), rest(&tied))
        }
        _ if board.players.is_empty() => "No scores.".to_owned(),
        _ => format!("Scores: {}.", scores_line(board, slot, RESULT_NAMES + 1)),
    }
}

/// The message bar's line as the player's ending becomes `ending`; none
/// as he is seated again (his ending becomes `Flying`), whose old line
/// "Seated again: fly." the owner had taken off (checklist 9, block 14).
/// The ending starts `Flying`, so a match's first start never had it.
fn ending_banner(ending: PilotEnding) -> Option<&'static str> {
    match ending {
        PilotEnding::Flying => None,
        PilotEnding::Down => Some("Your Mech is down."),
        PilotEnding::Watching => Some("Watching."),
        PilotEnding::RegenerationOffered => Some("Press Space to fly again."),
    }
}

/// **The lever that puts the flown build's respawn line back**:
/// `MERCS_NET_RESEAT_LINE=fly` posts [`FLOWN_RESEAT_LINE`] as he is seated
/// again and leaves the ending's lines up, as `wr11-1-2bfa78f4` did; unset
/// (or any other word), no line and the ending's lines come down.
const RESEAT_LINE_LEVER: &str = "MERCS_NET_RESEAT_LINE";

/// The flown build's line as he was seated again.
const FLOWN_RESEAT_LINE: &str = "Seated again: fly.";

/// Whether [`RESEAT_LINE_LEVER`] asks for the flown build's line, read once.
fn reseat_line_flown() -> bool {
    static FLOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLOWN.get_or_init(|| {
        std::env::var(RESEAT_LINE_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("fly"))
    })
}

/// **The ending's lines taken off the bar** as he is seated again: each
/// slot holding one of [`ending_banner`]'s lines is cleared, any other
/// line left as it is.
fn take_ending_lines_down(bar: &mut mercs_sim::message_bar::MessageBar) {
    let endings = [
        PilotEnding::Down,
        PilotEnding::Watching,
        PilotEnding::RegenerationOffered,
    ];
    for index in 0..mercs_sim::message_bar::SLOTS {
        let ending_line = bar.slot(index).is_some_and(|slot| {
            endings
                .iter()
                .any(|e| ending_banner(*e) == Some(slot.text()))
        });
        if ending_line {
            bar.clear_slot(index);
        }
    }
}

// -------------------------------------------------------------- the hooks

/// **The frame's stepping in a net game** (a hook, in place of the
/// accumulator's): the arrivals taken, every tick the input clock reached
/// stamped and sent, then each predicted and presented in turn.
pub(crate) fn frame(app: &mut crate::App, actions: ActionState) -> Frame {
    let now = Instant::now();
    let Some(net) = app.client.net.as_mut() else {
        return Frame::Held;
    };
    // The split's `net:` parts (`lit_split`, the CPU frame's census): the
    // socket read and the snapshots decoded, the inputs stamped, and per
    // step the prediction and the others sampled.
    crate::lit_split::skip();
    net.pump(now);
    crate::lit_split::mark("net: pump");
    // The frame's gap since the last: one longer than the clock's send
    // interval leaves the inputs it stamps less lead than the clock gave.
    if let Some(last) = net.last_frame.replace(now) {
        let gap = now.saturating_duration_since(last);
        net.second.frame_max = net.second.frame_max.max(gap);
        if gap > net.clock.config().send_interval {
            net.second.late_frames += 1;
        }
    }
    if now >= net.next_rtt {
        if let Some(stats) = net.net.stats() {
            net.clock.observe_rtt(now, stats.rtt);
        }
        net.next_rtt = now + Duration::from_millis(100);
    }
    // Space while the server offers regeneration asks for it.
    if net.ending == PilotEnding::RegenerationOffered
        && actions.jump
        && !net.orders.contains(&SimInput::Regenerate)
    {
        net.orders.push(SimInput::Regenerate);
    }
    net.ask_to_watch(actions.fire_group);
    let stamped = net.stamp(now, &actions);
    crate::lit_split::mark("net: stamp");
    let input_tick = net.clock.input_tick(now);
    // The frame is drawn at the input clock's moment, between the state
    // before the newest tick stamped and the state after it.
    net.alpha = net
        .last_stamped
        .map(|last| (input_tick - f64::from(last)).clamp(0.0, 1.0) as f32);
    for (t, a, orders) in &stamped {
        // A scripted selection (the flight's, `--net-weapon`) is the copy's
        // too, as a device's is (`order`): its HUD and lead marker read it.
        for order in orders {
            if let SimInput::SelectWeapon(slot) = order {
                app.client.sim.controller.select_weapon(*slot);
            }
        }
        if let Some(net) = app.client.net.as_mut() {
            crate::lit_split::skip();
            net.tell(&app.client.sim.runtime);
            crate::lit_split::mark("net: tell");
            net.predictor.step(*t, a, orders);
            crate::lit_split::mark("net: predict");
            // The others as they stood at this step's own moment (the state
            // after tick `t` is the input clock's `t + 1`), so the frame's
            // blend between its last two steps moves them as smoothly.
            let at = moment(now, input_tick, f64::from(*t) + 1.0);
            net.drawn = net.interp.sample(at);
            net.render_tick = net.interp.render_tick(at);
            crate::lit_split::mark("net: interpolate");
        }
        app.interpolation.stepping(&mut app.client).step(a);
    }
    // **Seated again** (regeneration): the death's presentation undone, the
    // camera back in the cockpit, as a mission's start has them.
    if app
        .client
        .net
        .as_mut()
        .is_some_and(|net| std::mem::take(&mut net.reseated))
    {
        app.client.boot_watch = crate::BootWatch::default();
        app.client.death_dip_due = false;
        app.client.sim.runtime.pilots[0].cockpit_view = true;
        app.view = crate::ViewMode::Cockpit;
    }
    // **Watching begins** (co-op, ADR 0222 §11): from the watched pilot's
    // cockpit, the death's camera put away.
    if app
        .client
        .net
        .as_mut()
        .is_some_and(|net| std::mem::take(&mut net.began_watching))
    {
        // No start-up or shutdown over a cockpit only watched.
        app.client.boot_watch = crate::BootWatch {
            skip: true,
            ..crate::BootWatch::default()
        };
        app.client.death_dip_due = false;
        if let Some(pilot) = app.client.sim.runtime.pilots.first_mut() {
            pilot.cockpit_view = true;
        }
        app.view = crate::ViewMode::Cockpit;
    }
    if let Some(net) = app.client.net.as_mut() {
        if net.drawn.iter().any(|d| d.how == Sampled::Extrapolated) {
            net.second.extrapolated += 1;
        }
        if net.drawn.iter().any(|d| d.how == Sampled::Held) {
            net.second.held += 1;
        }
        net.close_second(now);
        if net.done(now) {
            app.leave_requested = true;
        }
    }
    Frame::Stepped(u32::try_from(stamped.len()).unwrap_or(u32::MAX))
}

/// The instant the input clock reads `tick`, from its reading `input_tick`
/// at `now`.
fn moment(now: Instant, input_tick: f64, tick: f64) -> Instant {
    let seconds = (tick - input_tick) * STEP_SECONDS;
    if seconds >= 0.0 {
        now + Duration::from_secs_f64(seconds)
    } else {
        now.checked_sub(Duration::from_secs_f64(-seconds))
            .unwrap_or(now)
    }
}

/// **The commander's *Attack* target** (ADR 0222 §8, C12h) where the copy
/// draws it, with who ordered it: the Enhanced HUD's mark. `None` outside a
/// co-op order, or once the target is no longer drawn.
pub(crate) fn ordered_target(client: &crate::Client) -> Option<([f32; 3], String)> {
    let net = client.net.as_ref()?;
    let (id, from) = net.ordered.as_ref()?;
    let runtime = &client.sim.runtime;
    let mech = match *net.table.get(id)? {
        net_puppet::Puppet::Pilot(p) => &runtime.pilots.get(p)?.mech,
        net_puppet::Puppet::Ai(i) => &runtime.ai.get(i)?.mech,
    };
    let at = mech.classic_origin();
    Some(([at.x, at.y, at.z], from.clone()))
}

/// **The frame's blend between its last two steps** in a net game (a hook,
/// in place of the step accumulator's): how far the input clock is into the
/// tick after the newest stamped. `None` outside a net game, or before the
/// first tick is stamped.
#[must_use]
pub(crate) fn alpha(client: &crate::Client) -> Option<f32> {
    client.net.as_ref().and_then(|net| net.alpha)
}

/// **The step's simulation in a net game** (a hook, in place of
/// `Session::step`): the copy is not stepped; it is presented.
pub(crate) fn puppet_step(client: &mut crate::Client) -> mercs_session::Stepped {
    let tick = client.sim.runtime.tick;
    if let Some(mut net) = client.net.take() {
        net.present(&mut client.sim.runtime, Instant::now());
        present_watched(client, &mut net);
        dress_pilots(client, &net);
        client.net = Some(net);
    }
    mercs_session::Stepped {
        tick,
        replayed: Vec::new(),
        report: mercs_sim::mission_runtime::StepReport::default(),
        took: Duration::ZERO,
        relief_tiles_built: 0,
        scenery_polygons_added: 0,
    }
}

/// **The watched pilot's Mech presented as the player's** (ADR 0222 §11;
/// the owner's pass 5: a downed player watched the living one through the
/// cockpit of their own destroyed Mech). [`NetPlay::swap_watched`] puts the
/// watched pilot's record in pilot 0's place; what the client keys on the
/// player's chassis follows it here: the chassis (the chase view's model,
/// its walk, the damage panel's name), the configuration, the archive's 3D
/// cockpit (made at the build, `Client::spare_cockpits`) and the remade
/// cockpit's interior (loaded now, the window's device taking it at its next
/// frame). Back to the spectator's own when no pilot is watched.
fn present_watched(client: &mut crate::Client, net: &mut NetPlay) {
    let watched = net
        .spectating
        .and_then(|_| client.sim.runtime.pilots.first()?.actor_index)
        .and_then(|index| {
            Some((
                client.actor_chassis.get(index)?.clone(),
                client.actor_configurations.get(index)?.clone(),
            ))
        });
    let (chassis, configuration) = match watched {
        Some(watched) => {
            if net.own_presented.is_none() {
                net.own_presented = Some((
                    client.player_chassis.clone(),
                    client.player_configuration.clone(),
                ));
            }
            watched
        }
        None => match net.own_presented.take() {
            Some(own) => own,
            None => return,
        },
    };
    if chassis.eq_ignore_ascii_case(&client.player_chassis) {
        client.player_configuration = configuration;
        return;
    }
    let was = std::mem::replace(&mut client.player_chassis, chassis.clone());
    if let Some(cockpit) = client.cockpit.take() {
        client
            .spare_cockpits
            .insert(was.to_ascii_lowercase(), cockpit);
    }
    client.cockpit = client.spare_cockpits.remove(&chassis.to_ascii_lowercase());
    client.player_configuration = configuration;
    // The walk's state is the chassis's: begun afresh on the new one.
    client.player_animation = None;
    client
        .mech_gaits
        .drop_walker(crate::mech_gait::Walker::Player);
    let interior = client.remade.as_mut().is_some_and(|remade| {
        remade.with_cockpit(&chassis);
        remade.has_cockpit()
    });
    client.cockpit_upload_due = interior;
    println!(
        "net: presented as {chassis} (was {was}): the archive's cockpit {}, the remade interior {}",
        if client.cockpit.is_some() {
            "made"
        } else {
            "none"
        },
        if interior { "loaded" } else { "none" }
    );
}

/// **An order in a net game** (a hook, in `Client::sim_input`): sent with
/// the next tick stamped and given to the prediction on it; a weapon's
/// selection is the copy's too (its HUD shows it); the effects' viewer is
/// the copy's alone.
pub(crate) fn order(client: &mut crate::Client, input: SimInput) -> bool {
    let Some(net) = client.net.as_mut() else {
        return client.sim.sim_input(input);
    };
    if net_puppet::order_of(input).is_none() {
        return client.sim.sim_input(input);
    }
    net.orders.push(input);
    if let SimInput::SelectWeapon(slot) = input {
        client.sim.controller.select_weapon(slot);
    }
    true
}

/// Whether this client flies a net game from a recorded flight
/// (`--net-flight`): its orders are the flight's, so the start's weapon
/// selection (`Client::select_start_weapon`) is not added to them.
pub(crate) fn flies_a_recording(client: &crate::Client) -> bool {
    client
        .net
        .as_ref()
        .is_some_and(|net| net.args.flight.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_net::msg::ScoreLine;

    /// **What each slot's design wears, as told** (protocol 31, ADR
    /// 0287): the welcome's liveries, then a slot told a design in the
    /// match takes its livery, and a slot told one with none (a design
    /// with no paint, or its stock Mech again) wears none.
    #[test]
    fn each_slots_livery_follows_what_the_server_told() {
        use mercs_net::msg::{SlotDesign, SlotLivery};
        let worn = |scheme: &str| SlotLivery {
            scheme: Some(scheme.into()),
            number: Some(7),
            visor: None,
        };
        let told = |slot, livery| SlotDesign {
            slot,
            mech: vec![1],
            livery,
        };
        let welcome = liveries_of(
            BTreeMap::new(),
            &[told(0, Some(worn("desert"))), told(2, None)],
        );
        assert_eq!(welcome, BTreeMap::from([(0, worn("desert"))]));
        let later = liveries_of(welcome, &[told(2, Some(worn("night"))), told(0, None)]);
        assert_eq!(later, BTreeMap::from([(2, worn("night"))]));
    }

    #[test]
    fn wreck_hits_follow_the_server_without_replaying_and_regeneration_still_corrects() {
        use mercs_netclient::predict::{damage_of, motion_of};
        let session = mercs_session::Session::new(
            crate::net_puppet::tests::copy(),
            mercs_app::controller::PlayerController::new(90.0),
        );
        let mut p = Predictor::new(session, 0, Smoothing::default());
        let alive = p.mech().clone();
        let mut wreck = alive.clone();
        wreck.destroyed = true;
        let now = Instant::now();
        p.start(0, &motion_of(&alive));
        p.step(4, &mercs_app::input::ActionState::default(), &[]);
        assert!(matches!(
            p.reconcile(1, &motion_of(&wreck), Some(&damage_of(&wreck)), now),
            Reconciled::Corrected(_)
        ));
        let replayed = p.stats().replayed;
        for tick in 2..62 {
            p.step(tick + 3, &mercs_app::input::ActionState::default(), &[]);
            wreck.position.x += 2.0;
            wreck.sections[2].internal = 0.0;
            wreck.destroyed_marks[2] = true;
            assert_eq!(
                p.reconcile(tick, &motion_of(&wreck), Some(&damage_of(&wreck)), now),
                Reconciled::Wreck
            );
            assert_eq!(motion_of(p.mech()), motion_of(&wreck));
            assert_eq!(damage_of(p.mech()), damage_of(&wreck));
            assert_eq!(p.next_tick(), Some(tick + 4));
        }
        assert_eq!(p.stats().wrecks_told, 60);
        assert_eq!(p.stats().replayed, replayed);
        assert_eq!(p.stats().corrections.len(), 1);
        assert_eq!(
            p.reconcile(1, &motion_of(&alive), None, now),
            Reconciled::Stale
        );
        assert!(matches!(
            p.reconcile(62, &motion_of(&alive), Some(&damage_of(&alive)), now),
            Reconciled::Corrected(_)
        ));
        assert!(!p.mech().destroyed);
    }

    #[test]
    fn a_refusal_says_what_to_do() {
        let taken = Refusal {
            reason: RefuseReason::BadName,
            detail: "Pilot is taken".to_owned(),
        };
        let notice = refusal_notice(&taken, false);
        assert_eq!(
            notice.lines,
            [
                RefuseReason::BadName.explain(),
                "(Pilot is taken)",
                "Start the game with --name and another name."
            ]
        );
        // From the title's page, the page's own advice (ADR 0141).
        assert_eq!(
            refusal_notice(&taken, true).lines[2],
            "Choose another callsign."
        );
        let full = refusal_notice(
            &Refusal {
                reason: RefuseReason::Identity,
                detail: String::new(),
            },
            false,
        );
        assert_eq!(full.lines, [RefuseReason::Identity.explain()]);
        // A password refused on the page points at the page's field.
        let password = Refusal {
            reason: RefuseReason::Password,
            detail: "wrong".to_owned(),
        };
        assert_eq!(
            refusal_notice(&password, true).lines,
            [
                RefuseReason::Password.explain(),
                "(wrong)",
                "Type the host's password in the page's Password field."
            ]
        );
        assert_eq!(
            refusal_notice(&password, false).lines[2],
            "Start the game with --net-password and the host's password."
        );
    }

    /// The player hears of his Mech only when the server could not seat
    /// him in the one he asked for (ADR 0141).
    #[test]
    fn the_mech_note_speaks_only_of_a_choice_not_honoured() {
        assert_eq!(mech_note(None, "cat00std"), None);
        assert_eq!(mech_note(Some("CAT00STD"), "cat00std"), None);
        assert_eq!(
            mech_note(Some("tbr00std"), "cat00std").as_deref(),
            Some(
                "No free seat flies the Timber Wolf (tbr00std): the server seated you in its \
                 Catapult (cat00std)."
            )
        );
    }

    /// The page's arguments are the command line's: `--mech` and
    /// `--net-shell` read as the hello's Mech and the page's advice.
    #[test]
    fn the_pages_arguments_read_as_the_command_lines() {
        let arguments: Vec<String> = [
            "--connect",
            "127.0.0.1:47100",
            "--net-shell",
            "--mech",
            " TBR00STD ",
            "--net-password",
            "let me in",
        ]
        .map(str::to_owned)
        .to_vec();
        let args = net_args(&arguments).unwrap();
        assert_eq!(args.server.as_deref(), Some("127.0.0.1:47100"));
        assert_eq!(args.mech.as_deref(), Some("tbr00std"));
        assert_eq!(args.password.as_deref(), Some("let me in"));
        assert!(args.shell);
        let bare = net_args(&["--find".to_owned()]).unwrap();
        assert_eq!((bare.mech, bare.shell, bare.password), (None, false, None));
        // A word no option takes (`MERCS_NET_SHELL_ARGS` mistyped) is the
        // join's refusal, named (`net_options`, ADR 0143).
        let typo = ["--connect", "x", "--net-shell", "--net-pasword", "m"].map(String::from);
        let e = net_args(&typo).err().unwrap();
        assert!(e.starts_with("--net-pasword: no such option"), "{e}");
    }

    /// The page's found game tried at each address it plays at, in order;
    /// the notice when none answers names each, and "their" firewall (the
    /// owner's words).
    #[test]
    fn a_found_game_is_tried_at_each_address_and_the_notice_names_them() {
        let arguments: Vec<String> = [
            "--connect",
            "192.168.7.32:47100",
            "--connect-also",
            "172.28.224.1:47100,[fe80::1%20]:47100",
        ]
        .map(str::to_owned)
        .to_vec();
        let args = net_args(&arguments).unwrap();
        assert_eq!(
            args.also,
            [
                "172.28.224.1:47100".parse::<SocketAddr>().unwrap(),
                "[fe80::1%20]:47100".parse().unwrap()
            ]
        );
        assert!(net_args(&["--connect-also".to_owned(), "nowhere:x".to_owned()]).is_err());
        let notice = unreachable_notice(&[
            "192.168.7.32:47100: timed out".to_owned(),
            "172.28.224.1:47100: timed out".to_owned(),
        ]);
        assert_eq!(
            notice.lines,
            [
                "Connecting to 192.168.7.32:47100: timed out; then to 172.28.224.1:47100: timed out.",
                "Check the address, and that the host's server is running and reachable through \
                 their firewall (UDP)."
            ]
        );
    }

    /// The first address that answers is the one joined: a loopback port
    /// where nothing answers, then a server's; and with none answering,
    /// each is named.
    #[test]
    fn the_first_address_that_answers_is_joined() {
        let cert = mercs_net::identity::ServerCert::generate().unwrap();
        let options = TransportOptions {
            idle_timeout: std::time::Duration::from_millis(600),
            ..TransportOptions::default()
        };
        let server = mercs_net::transport::Server::bind(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            TransportOptions::default(),
        )
        .unwrap();
        // A socket that holds a port and answers nothing.
        let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let dead = silent.local_addr().unwrap();
        let live = server.local_addr();
        let Ok((at, client)) =
            connect_first([dead, live], Some(server.fingerprint()), options, |_| false)
        else {
            panic!("the live server was not reached");
        };
        assert_eq!(at, live);
        assert_eq!(client.server_fingerprint(), server.fingerprint());
        match connect_first([dead], None, options, |_| false) {
            Err(Unreached::Failed(failed)) => {
                assert_eq!(failed.len(), 1, "{failed:?}");
                assert!(failed[0].starts_with(&format!("{dead}: ")), "{failed:?}");
            }
            _ => panic!("a silent port answered"),
        }
        // A pinned certificate refused stops the trying.
        let wrong = Some([1; 32]);
        assert!(matches!(
            connect_first(
                [live, dead],
                wrong,
                options,
                mercs_net::transport::certificate_refused
            ),
            Err(Unreached::GaveUp)
        ));
    }

    #[test]
    fn a_lost_connection_reads_as_words() {
        let line = |reason| lost_notice("T", reason).lines.remove(0);
        assert_eq!(
            line("closed by peer: the match ended (code 0)"),
            "The server closed the connection: the match ended."
        );
        assert!(line("timed out").starts_with("The server stopped answering"));
        assert!(line("reset by peer").contains("restarted"));
        assert_eq!(line("closed"), "The connection ended: closed.");
    }

    #[test]
    fn two_players_without_a_name_join_under_two() {
        let (a, b) = ([1u8; 32], [2u8; 32]);
        let name = default_name(&a);
        assert_eq!(name, default_name(&a), "the same at every join");
        assert_ne!(name, default_name(&b));
        assert!(name.starts_with("Pilot ") && name.len() == 10, "{name}");
        // The server's own check takes it (`HandshakeTerms::check_hello`).
        assert!(name.len() <= mercs_net::msg::MAX_NAME_BYTES);
        // An explicit name is kept.
        let args = ["--connect", "x", "--name", "Hanson"].map(String::from);
        assert_eq!(net_args(&args).unwrap().name.as_deref(), Some("Hanson"));
        assert_eq!(net_args(&[]).unwrap().name, None);
    }

    fn board(lines: &[(u8, &str, i32)], leader: Option<ScoreLeader>) -> ScoreBoard {
        ScoreBoard {
            players: lines
                .iter()
                .map(|&(slot, name, score)| ScoreLine {
                    slot,
                    name: name.to_owned(),
                    score,
                    kills: score,
                    presence: Presence::Here,
                })
                .collect(),
            leader,
        }
    }

    /// **Who exited**: another pilot whose line goes from in the match
    /// (flying or silent) to gone, named as the original's HUD did; not
    /// on the first board, not his own line, not a line already gone or
    /// a seat nobody named.
    #[test]
    fn a_pilot_who_goes_is_said_to_have_exited() {
        let mut before = board(
            &[(0, "Ann", 0), (1, "Bob", 0), (2, "Cid", 0), (3, "", 0)],
            None,
        );
        before.players[2].presence = Presence::Silent;
        before.players[3].presence = Presence::Here;
        let mut after = before.clone();
        for line in &mut after.players {
            line.presence = Presence::Gone;
        }
        assert_eq!(
            exited(Some(&before), &after, 0),
            ["'Bob' exited the game.", "'Cid' exited the game."]
        );
        assert!(exited(None, &after, 0).is_empty(), "the first board");
        assert!(exited(Some(&after), &after, 0).is_empty(), "already gone");
        // Seen from Bob's slot: Ann and Cid.
        assert_eq!(exited(Some(&before), &after, 1).len(), 2);
    }

    /// **The match's result line**: a winner with the next best, "You" for
    /// his own line, a tie's names, a team game's scores and an empty board.
    #[test]
    fn the_result_line_names_the_winner_and_the_rest() {
        let b = board(
            &[(0, "Ann", 1), (1, "Bob", 3), (2, "", 0)],
            Some(ScoreLeader::Player(1)),
        );
        assert_eq!(result_line(&b, 0), "Bob wins with 3. You 1, Slot 2 0.");
        assert_eq!(result_line(&b, 1), "You win with 3. Ann 1, Slot 2 0.");
        let tie = board(
            &[(0, "Ann", 2), (1, "Bob", 2), (2, "Cid", -1)],
            Some(ScoreLeader::Tie),
        );
        assert_eq!(result_line(&tie, 1), "A tie at 2: Ann, You. Cid -1.");
        let teams = board(&[(0, "Ann", 1), (1, "Bob", 2)], None);
        assert_eq!(result_line(&teams, 0), "Scores: Bob 2, You 1.");
        assert_eq!(result_line(&ScoreBoard::default(), 0), "No scores.");
        // At most four besides the winner.
        let many = board(
            &[
                (0, "A", 5),
                (1, "B", 4),
                (2, "C", 3),
                (3, "D", 2),
                (4, "E", 1),
                (5, "F", 0),
            ],
            Some(ScoreLeader::Player(0)),
        );
        assert_eq!(result_line(&many, 7), "A wins with 5. B 4, C 3, D 2, E 1.");
    }

    /// **What the kills line counted that the score did not** (ADR 0116's
    /// amendment): net-lines' bet1scn1 game, his missiles killing the
    /// scene's AI actor 513, his kills line 1 and every score 0, "A tie at
    /// 0"; the result then says his AI kill is not scored, and the console
    /// gives each differing line its kills. Another pilot's difference is
    /// not his to be told on the bar.
    #[test]
    fn the_result_says_what_the_score_does_not_count() {
        let mut b = board(
            &[(0, "Client", 0), (1, "Bot1", 0), (2, "Bot2", 0)],
            Some(ScoreLeader::Tie),
        );
        b.players[0].kills = 1;
        assert_eq!(
            result_line(&b, 0),
            "A tie at 0: You, Bot1, Bot2. Your 1 AI kill is not scored."
        );
        assert_eq!(console_scores(&b, 0), "You 0 (kills 1), Bot1 0, Bot2 0");
        assert_eq!(result_line(&b, 1), "A tie at 0: Client, You, Bot2.");
        assert_eq!(console_scores(&b, 1), "Client 0 (kills 1), You 0, Bot2 0");
        b.players[0].kills = 3;
        b.players[0].score = 1;
        b.leader = Some(ScoreLeader::Player(0));
        assert_eq!(
            result_line(&b, 0),
            "You win with 1. Bot1 0, Bot2 0. Your 2 AI kills are not scored."
        );
        // Agreeing, as on every MercNet map: nothing more.
        b.players[0].kills = 1;
        assert_eq!(result_line(&b, 0), "You win with 1. Bot1 0, Bot2 0.");
        assert_eq!(console_scores(&b, 0), "You 1, Bot1 0, Bot2 0");
    }

    /// **A leaver's closed entry** (ADR 0127) in the newcomer's slot: it
    /// is not "You" to him, says it left early, can win, and no bar says
    /// it exited again when it closes.
    #[test]
    fn a_closed_entry_is_not_the_newcomers_and_says_it_left() {
        let mut b = board(
            &[(0, "Cid", 1), (1, "Bob", 0), (0, "Ann", 2)],
            Some(ScoreLeader::Left(2)),
        );
        b.players[2].presence = Presence::Left;
        assert_eq!(
            result_line(&b, 0),
            "Ann (left early) wins with 2. You 1, Bob 0."
        );
        b.leader = Some(ScoreLeader::Player(0));
        assert_eq!(
            result_line(&b, 0),
            "You win with 1. Ann (left early) 2, Bob 0."
        );
        let mut before = board(&[(0, "Ann", 2), (1, "Bob", 0)], None);
        before.players[0].presence = Presence::Gone;
        assert!(exited(Some(&before), &b, 1).is_empty());
    }

    /// **Seated again, no "fly" line, and the ending's lines come down**
    /// (the owner's checklist 9, block 14): the bar as his run left it at
    /// the respawn (`Your Mech is down.` over `Press Space to fly again.`)
    /// is emptied of both, a line of another's on it stays, and being
    /// seated again posts nothing.
    #[test]
    fn being_seated_again_posts_no_line_and_takes_the_endings_down() {
        use mercs_sim::message_bar::{BANNER_PRIORITY, MessageBar, VOICE_DURATION_TICKS};
        assert_eq!(ending_banner(PilotEnding::Flying), None);
        let down = ending_banner(PilotEnding::Down).expect("a line");
        let offered = ending_banner(PilotEnding::RegenerationOffered).expect("a line");
        let mut bar = MessageBar::default();
        assert!(bar.post(down, BANNER_PRIORITY, VOICE_DURATION_TICKS, 19_380));
        assert!(bar.post(offered, BANNER_PRIORITY, VOICE_DURATION_TICKS, 20_464));
        assert_eq!(bar.lines(), [Some(down), Some(offered)]);
        take_ending_lines_down(&mut bar);
        assert_eq!(bar.lines(), [None, None]);
        // Another line on the bar is not the ending's: it stays.
        assert!(bar.post("Bot 1 destroyed.", BANNER_PRIORITY, 100, 20_682));
        assert!(bar.post(down, BANNER_PRIORITY, VOICE_DURATION_TICKS, 20_682));
        take_ending_lines_down(&mut bar);
        assert_eq!(bar.lines(), [Some("Bot 1 destroyed."), None]);
    }

    /// **The end is held whatever the connection does**: the server's
    /// disconnect a second after the end does not cut the hold, which runs
    /// ten seconds; a disconnect with no end is done at once.
    #[test]
    fn the_end_is_held_through_the_servers_disconnect() {
        let at = Instant::now();
        assert_eq!(over(None, false, at), None);
        assert_eq!(over(None, true, at), Some(true));
        let later = |s: u64| at + Duration::from_secs(s);
        assert_eq!(over(Some(at), true, later(1)), Some(false));
        assert_eq!(over(Some(at), true, later(9)), Some(false));
        assert_eq!(over(Some(at), false, later(11)), Some(true));
        assert_eq!(ENDING_HOLD, Duration::from_secs(10));
    }

    /// A recorded flight's actions and orders are stamped on the ticks
    /// they were given, counted from the first tick stamped, and the
    /// flight loops past its end (the input path of a run nobody flies).
    #[test]
    fn a_flights_input_is_stamped_on_its_own_ticks() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
        let flight = Flight::load(&path).expect("the standard flight loads");
        let first: Tick = 5_000;
        let (at, recorded) = flight
            .actions
            .iter()
            .find(|(_, a)| ActionState::from(*a).throttle > 0.0)
            .copied()
            .expect("the flight opens its throttle");
        let recorded = ActionState::from(recorded);
        let stamped = first + Tick::try_from(at).unwrap();
        let (actions, _) = flight_input(&flight, first, stamped);
        assert_eq!(format!("{actions:?}"), format!("{recorded:?}"));
        // Looped: the same tick a whole flight later.
        let end = Tick::try_from(flight.end_tick).unwrap();
        let (again, _) = flight_input(&flight, first, stamped + end);
        assert_eq!(format!("{again:?}"), format!("{recorded:?}"));
        // An order on its own tick, and on no other.
        let order = flight
            .inputs
            .iter()
            .find(|r| r.pilot == 0)
            .copied()
            .expect("the flight gives an order");
        let on = first + Tick::try_from(order.tick).unwrap();
        assert!(flight_input(&flight, first, on).1.contains(&order.input));
        let given_next = flight
            .inputs
            .iter()
            .filter(|r| r.pilot == 0 && r.tick == order.tick + 1)
            .count();
        assert_eq!(flight_input(&flight, first, on + 1).1.len(), given_next);
    }

    /// The instant the input clock reads a tick, either side of now.
    #[test]
    fn a_ticks_moment_is_read_off_the_input_clock() {
        let now = Instant::now() + Duration::from_secs(1);
        let ahead = moment(now, 10.25, 11.0) - now;
        assert!((ahead.as_secs_f64() - 0.75 * STEP_SECONDS).abs() < 1e-6);
        let behind = now - moment(now, 10.25, 10.0);
        assert!((behind.as_secs_f64() - 0.25 * STEP_SECONDS).abs() < 1e-6);
    }

    /// **A mid-game line comes down; the match's result stays** (ADR
    /// 0131): who exited, at the network's priority for the voice's 1,810
    /// ticks, is off the bar ten seconds on, stepped a tick at a time as
    /// the copy's presentation steps it; the end's two lines outlast the
    /// window's [`ENDING_HOLD`].
    #[test]
    fn a_mid_game_line_comes_down_and_the_result_stays() {
        use mercs_sim::message_bar::{BANNER_PRIORITY, MessageBar, VOICE_DURATION_TICKS};
        let mut bar = MessageBar::default();
        let at = 12_000;
        bar.post(
            "'Bot1' exited the game.",
            NET_LINE_PRIORITY,
            VOICE_DURATION_TICKS,
            at,
        );
        let gone = (at..at + 10_000)
            .find(|&t| {
                bar.step(t);
                bar.lines() == [None, None]
            })
            .expect("the line comes down");
        assert_eq!(gone - at, 1_810);
        // 9.94 s at the step's 5,494 microseconds.
        assert!(((gone - at) as f64 * STEP_SECONDS - 9.944).abs() < 0.001);

        bar.post(
            "The match is over.",
            BANNER_PRIORITY,
            MATCH_END_LINE_TICKS,
            at,
        );
        bar.post("You win with 2.", BANNER_PRIORITY, MATCH_END_LINE_TICKS, at);
        let held = at + (ENDING_HOLD.as_secs_f64() / STEP_SECONDS).ceil() as i32;
        for t in at..=held {
            bar.step(t);
        }
        assert_eq!(
            bar.lines(),
            [Some("The match is over."), Some("You win with 2.")]
        );
    }

    // ------------------------------------- the troubleshooter (item 22)

    use crate::net_diagnosis::Recheck;
    use crate::net_shell::{self, Page, RECHECK_LIMIT, Target};
    use mercs_server::host::{self, Admin, HostConfig, HostHandle};
    use std::sync::atomic::AtomicBool;

    /// **Every failure's notice fits the window made for it**: with its
    /// diagnosis under its words none needs a window taller than 720, each
    /// says the step it failed at, and a plain notice keeps the old size.
    #[test]
    fn every_failure_notice_fits_its_window() {
        let book = Book {
            servers: mercs_net::book::ServerBook::default(),
            file: Some(std::path::PathBuf::from(
                r"C:\Users\Someone With A Long Name\AppData\Roaming\Mercs\servers.txt",
            )),
        };
        let mut notices = vec![
            unreachable_notice(&[
                "192.168.7.32:47100: connection refused: timed out".to_owned(),
                "[fe80::1c2d:3e4f:5a6b:7c8d]:47100: connection refused: timed out".to_owned(),
            ]),
            certificate_changed_notice("games.example.org:47100", &[7; 32], &book),
            lost_notice("Could not join the match", "timed out")
                .because(Phase::Handshake, Reason::Lost(Lost::Silent)),
            lost_notice(
                "Seat offer ended",
                "closed by peer: kicked by the host (code 0)",
            )
            .because(Phase::Review, Reason::Lost(Lost::Closed)),
            lost_notice("The connection to the server was lost", "reset by peer")
                .because(Phase::Match, Reason::Lost(Lost::Reset)),
            Notice::new(
                "Could not join the match",
                ["The server did not answer the join within 10 s.".to_owned()],
            )
            .because(Phase::Handshake, Reason::NoWelcome),
            Notice::from("--connect not an address: invalid socket address")
                .because(Phase::Address, Reason::BadAddress),
        ];
        for reason in [
            RefuseReason::Protocol,
            RefuseReason::Build,
            RefuseReason::Archive,
            RefuseReason::Map,
            RefuseReason::Packages,
            RefuseReason::Full,
            RefuseReason::BadName,
            RefuseReason::Identity,
            RefuseReason::Password,
            RefuseReason::Banned,
        ] {
            for shell in [true, false] {
                notices.push(refusal_notice(
                    &Refusal {
                        reason,
                        detail: "openmercs 1.0.0 962cdf855e here, openmercs 1.0.0 1f343bc17d there"
                            .to_owned(),
                    },
                    shell,
                ));
            }
        }
        for notice in &notices {
            let diagnosis = notice.diagnosis.expect("diagnosed where it is made");
            let step = notice.step_line().expect("its step");
            assert!(step.contains(&diagnosis.code()), "{step}");
            assert!(notice.console().contains(" Next: "), "{}", notice.console());
            let height = net_notice::height_for(notice);
            assert!(
                (340.0..=720.0).contains(&height),
                "{}: a window {height} high",
                notice.title
            );
        }
        assert_eq!(
            net_notice::height_for(&Notice::from("The match ended.")),
            340.0
        );
    }

    const LOOPBACK_RUN: &str = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings \
                                directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time";

    /// The archive, read once the run is seen to be its own: an identity
    /// file of the run's (the player's is neither read nor made).
    fn isolated_archive() -> Vec<u8> {
        assert!(
            std::env::var_os("MERCS_NET_IDENTITY").is_some(),
            "MERCS_NET_IDENTITY names the run's own identity file"
        );
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        std::fs::read(path).expect("the archive")
    }

    /// A real match host on the loopback at `bind`, over a net game on
    /// bet1scn1 with one pilot's seat and no watcher's place.
    fn host_at(bytes: &[u8], bind: SocketAddr, edit: impl FnOnce(&mut HostConfig)) -> HostHandle {
        assert!(bind.ip().is_loopback());
        let settings = mercs_server::match_settings(
            bytes,
            "bet1scn1",
            "cat00std",
            mercs_campaign::ruleset::Ruleset::ENHANCED,
        )
        .expect("the configuration is in the archive");
        let session = mercs_session::net_game::assemble_pilots(bytes, &settings, 1)
            .expect("the match assembles")
            .session;
        let terms = mercs_net::msg::HandshakeTerms {
            build: host::BUILD.to_owned(),
            prj_hash: mercs_server::archive_hash(bytes),
            mwm_hash: [0; 32],
            packages: Vec::new(),
        };
        let mut config = HostConfig::new(bind, terms);
        config.map = "bet1scn1".to_owned();
        config.launch = settings.encode();
        config.ruleset = mercs_campaign::save::encode_ruleset(&settings.ruleset());
        config.watchers = 0;
        edit(&mut config);
        // A port just left by another host is free within a moment.
        let waited = Instant::now();
        while bind.port() != 0
            && std::net::UdpSocket::bind(bind).is_err()
            && waited.elapsed() < Duration::from_secs(5)
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        let host = host::start(config, session).expect("the host starts");
        assert!(host.local_addr().ip().is_loopback());
        println!("troubleshooter: a host at {}", host.local_addr());
        host
    }

    fn any_loopback() -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], 0))
    }

    /// A loopback port nothing listens on.
    fn closed_port() -> SocketAddr {
        let socket = std::net::UdpSocket::bind(any_loopback()).expect("a loopback socket");
        socket.local_addr().expect("its address")
    }

    /// No certificate on record for `at`, as on a first visit (a port used
    /// by an earlier run of these tests may be on the run's book).
    fn first_visit(at: SocketAddr) {
        let mut book = Book::open();
        let _ = book.servers.forget_fingerprint(&at.to_string());
        book.save();
    }

    /// **The MULTIPLAYER page as the title opens it**, with the address
    /// typed and discovery asking the loopback alone.
    fn open_page(bytes: &[u8], at: SocketAddr) {
        net_shell::with(|p| {
            *p = Page::default();
            p.open_at(
                bytes,
                mercs_net::discovery::BrowserOptions {
                    targets: vec![closed_port()],
                    ..Default::default()
                },
            );
            p.name = "Tester".to_owned();
            p.address = at.to_string();
            p.typed_address();
        });
    }

    /// JOIN, as the footer's button presses it.
    fn press_join() {
        net_shell::with(|p| {
            p.review_seat = true;
            p.join();
        });
    }

    fn press_retry() {
        net_shell::with(|p| assert!(p.retry(), "RETRY is offered"));
    }

    /// **The join the page pressed, carried as the shell's loop carries
    /// it** (`play`, up to the match's window): its line drawn, its
    /// arguments taken, the seat asked for; an offer is left on the page
    /// for review, a failure is brought back to it and answered here.
    /// Every address a join goes to is noted in `used`.
    fn carry(bytes: &[u8], used: &mut Vec<SocketAddr>) -> Option<Notice> {
        net_shell::with(|p| {
            let _ = p.joining();
        });
        let arguments = net_shell::take_join().expect("a join pressed");
        let address = value(&arguments, "--connect").expect("where it goes");
        used.push(mercs_net::book::parse_address(address).expect("an address"));
        let args = net_args(&arguments).expect("the page's arguments");
        match seat_or_offer(bytes, args, true) {
            Ok(None) => {
                net_shell::with(|p| p.returned(None));
                None
            }
            Ok(Some(_)) => panic!("a join from the page reviews its seat"),
            Err(notice) => {
                println!("troubleshooter: {}", notice.console());
                net_shell::with(|p| p.returned(Some(notice.clone())));
                Some(notice)
            }
        }
    }

    /// The page's looks until `done` or `limit`; the longest one took.
    fn page_until(done: impl Fn(&Page) -> bool, limit: Duration) -> Duration {
        let started = Instant::now();
        let mut longest = Duration::ZERO;
        loop {
            let look = Instant::now();
            let finished = net_shell::with(|p| {
                let _ = p.tick_at(Instant::now());
                done(p)
            });
            longest = longest.max(look.elapsed());
            if finished {
                return longest;
            }
            assert!(started.elapsed() < limit, "the page never got there");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// CHECK AGAIN pressed and waited for: what it found, how long it
    /// took, and the longest the page's own look took meanwhile.
    fn check_again() -> (Recheck, Duration, Duration) {
        let asked = Instant::now();
        net_shell::with(|p| {
            p.troubleshoot(true);
            assert!(p.start_recheck(), "CHECK AGAIN is offered");
        });
        let longest = page_until(
            |p| p.troubleshoot.result.is_some(),
            RECHECK_LIMIT + Duration::from_secs(3),
        );
        let found = net_shell::with(|p| p.troubleshoot.result).expect("an answer");
        (found, asked.elapsed(), longest)
    }

    fn diagnosis_on_page() -> crate::net_diagnosis::Diagnosis {
        net_shell::with(|p| p.diagnosis()).expect("a diagnosed failure on the page")
    }

    fn pinned_for(at: SocketAddr) -> Option<[u8; 32]> {
        Book::open().servers.fingerprint(&at.to_string())
    }

    fn loopback_only(used: &[SocketAddr]) {
        assert!(!used.is_empty());
        assert!(
            used.iter().all(|at| at.ip().is_loopback()),
            "every address a join went to is the loopback's: {used:?}"
        );
    }

    /// Another pilot, seated: his own identity, his hello, his welcome.
    fn occupant(host: &HostHandle, bytes: &[u8]) -> NetClient {
        let key = Identity::generate().expect("an identity");
        let client = NetClient::connect(
            host.local_addr(),
            Some(host.fingerprint()),
            TransportOptions::default(),
        )
        .expect("the occupant connects");
        client.send_reliable(
            ClientReliable::Hello(Box::new(ClientHello {
                protocol: PROTOCOL_VERSION,
                build: BUILD.to_owned(),
                addons: mercs_server::content_offer().expect("the profile").digest,
                prj_hash: mercs_net::identity::sha256(bytes),
                display_name: "Occupant".to_owned(),
                mech: String::new(),
                public_key: key.public_key(),
                proof: key.prove(&client.keying_material()),
                password: mercs_net::identity::password_proof(&client.keying_material(), ""),
                design: None,
            }))
            .encode(),
        );
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if let Some(NetEvent::Reliable { bytes, .. }) = client.wait(Duration::from_millis(100))
                && let Ok(ServerReliable::Welcome(w)) = ServerReliable::decode(&bytes)
            {
                assert!(!w.watching(), "the occupant holds the pilot's seat");
                return client;
            }
        }
        panic!("the occupant was not welcomed");
    }

    /// **Nothing answers, and then the server starts** (the plan's "no
    /// reply" row): the failure names no cause; CHECK AGAIN finds no reply
    /// inside its limit without holding the page, and an answer once a
    /// server is there, asking for no seat and recording no certificate;
    /// RETRY is then offered the seat at the same address. A server with
    /// another certificate at that address is refused, the check says so,
    /// and nothing forgets the certificate on record.
    #[test]
    #[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
    fn a_silent_address_is_checked_and_joined_once_its_server_starts() {
        println!("troubleshooter: {LOOPBACK_RUN}");
        let bytes = isolated_archive();
        let mut used = Vec::new();
        let at = closed_port();
        first_visit(at);
        open_page(&bytes, at);
        press_join();
        let notice = carry(&bytes, &mut used).expect("nothing answers");
        let diagnosis = notice.diagnosis.expect("diagnosed");
        assert_eq!(diagnosis.code(), "connecting/no-reply");
        assert!(
            diagnosis
                .elapsed
                .is_some_and(|e| e >= Duration::from_secs(1))
        );
        let said = format!(
            "{} {}",
            diagnosis.reason.known(),
            diagnosis.advice(true).join(" ")
        );
        assert!(said.contains("cannot tell why"), "{said}");
        for cause in ["is blocked", "is blocking", "is down", "is offline"] {
            assert!(!said.contains(cause), "{cause}: no cause is asserted");
        }
        net_shell::with(|p| {
            assert_eq!(p.diagnosis(), Some(diagnosis));
            assert_eq!(p.target(), Some(Target::Address(at.to_string())));
            assert!(p.retry_available() && p.recheck_available());
        });

        // CHECK AGAIN with nothing there.
        let (found, took, longest) = check_again();
        assert_eq!(found, Recheck::NoReply);
        assert!(
            took <= RECHECK_LIMIT + Duration::from_millis(1_500),
            "bounded: {took:?}"
        );
        assert!(
            longest < Duration::from_millis(250),
            "the page is not held while it checks: a look took {longest:?}"
        );

        // The server starts there: the check finds it, and takes nothing.
        let server = host_at(&bytes, at, |_| {});
        let (found, _, _) = check_again();
        assert!(matches!(found, Recheck::Answered(_)), "{found:?}");
        assert_eq!(pinned_for(at), None, "a check records no certificate");
        assert!(
            net_shell::with(|p| p.summary())
                .expect("a summary")
                .contains("Checked again: answered\n")
        );

        // RETRY: the same address, the seat offered for review.
        press_retry();
        assert!(carry(&bytes, &mut used).is_none(), "seated on the retry");
        assert_eq!(used[0], used[1], "the same address");
        net_shell::with(|p| {
            let offer = p.offer.as_ref().expect("the seat offered for review");
            assert_eq!(offer.server, at.to_string());
            assert_eq!(offer.map(), "bet1scn1");
            assert!(offer.lost().is_none());
            assert!(p.refusal.is_none() && !p.troubleshoot.open);
        });
        let pinned = pinned_for(at).expect("pinned on first use");
        assert_eq!(pinned, server.fingerprint());
        net_shell::with(|p| assert!(p.decline_seat()));
        server.stop();
        let report = server.join();
        // The host saw two connections: the check's, which said no hello,
        // gave no name and was given no place, and the join's.
        let seated: Vec<&str> = report
            .clients
            .iter()
            .filter(|c| c.slot.is_some() || c.pilot.is_some())
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(seated, ["Tester"], "the check held no place");
        let checks: Vec<_> = report
            .clients
            .iter()
            .filter(|c| c.name.is_empty())
            .collect();
        assert_eq!(checks.len(), 1, "one connection for the one check");
        assert!(checks[0].refused.is_none() && !checks[0].timed_out);

        // Another server at that address, with another certificate.
        let other = host_at(&bytes, at, |_| {});
        assert_ne!(other.fingerprint(), pinned);
        press_join();
        let notice = carry(&bytes, &mut used).expect("a changed certificate is refused");
        assert_eq!(
            notice.diagnosis.map(|d| d.code()).as_deref(),
            Some("certificate/certificate-changed")
        );
        let diagnosis = diagnosis_on_page();
        assert!(!diagnosis.retry_may_help());
        assert!(diagnosis.advice(true)[0].starts_with("Do not accept it on trust"));
        assert!(!net_shell::with(|p| p.recheck_available()));
        assert_eq!(
            probe(&Target::Address(at.to_string()), &AtomicBool::new(false)),
            Recheck::CertificateDiffers
        );
        assert_eq!(
            pinned_for(at),
            Some(pinned),
            "nothing forgot the certificate"
        );
        net_shell::with(Page::close);
        other.stop();
        let _ = other.join();
        loopback_only(&used);
    }

    /// **A refusal is told as the server gave it, and the matching
    /// correction or wait gets a seat** (the plan's refusal row): a wrong
    /// password, corrected on the page and retried; a full server, retried
    /// when its pilot leaves; and a full server that offers a watcher's
    /// place.
    #[test]
    #[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
    fn a_refusal_is_corrected_or_waited_out_and_then_seated() {
        println!("troubleshooter: {LOOPBACK_RUN}");
        let bytes = isolated_archive();
        let mut used = Vec::new();

        // A wrong password.
        let server = host_at(&bytes, any_loopback(), |c| {
            c.password = Some("mercs".to_owned());
        });
        let at = server.local_addr();
        first_visit(at);
        open_page(&bytes, at);
        net_shell::with(|p| p.password = "hunter2".to_owned());
        press_join();
        let notice = carry(&bytes, &mut used).expect("a wrong password is refused");
        assert_eq!(notice.title, "The server refused to seat you");
        let diagnosis = diagnosis_on_page();
        assert_eq!(diagnosis.code(), "handshake/refused-password");
        assert!(!diagnosis.retry_may_help());
        assert!(diagnosis.advice(true).join(" ").contains("Password field"));
        net_shell::with(|p| {
            assert!(
                !p.recheck_available(),
                "the server answered: nothing to check"
            );
            assert_eq!(p.target(), Some(Target::Address(at.to_string())));
            assert_eq!(p.password, "hunter2", "the request is kept as typed");
            let summary = p.summary().expect("a summary");
            for held in ["hunter2", "Tester", "127.0.0.1", &at.port().to_string()] {
                assert!(!summary.contains(held), "{held} in {summary}");
            }
            // Corrected in the Password field, and retried.
            p.password = "mercs".to_owned();
        });
        press_retry();
        assert!(
            carry(&bytes, &mut used).is_none(),
            "seated with the password"
        );
        net_shell::with(|p| {
            assert_eq!(
                p.offer.as_ref().map(|o| o.server.clone()),
                Some(at.to_string())
            );
            assert!(p.decline_seat());
            p.close();
        });
        server.stop();
        let _ = server.join();

        // A full server: its one seat is another pilot's.
        let server = host_at(&bytes, any_loopback(), |c| {
            c.rejoin_grace = Duration::ZERO;
        });
        let at = server.local_addr();
        first_visit(at);
        open_page(&bytes, at);
        let other = occupant(&server, &bytes);
        press_join();
        let _ = carry(&bytes, &mut used).expect("no seat is free");
        let diagnosis = diagnosis_on_page();
        assert_eq!(diagnosis.code(), "handshake/refused-full");
        assert!(diagnosis.retry_may_help());
        assert!(diagnosis.advice(true)[0].contains("when a seat is free"));
        press_retry();
        let _ = carry(&bytes, &mut used).expect("still full");
        assert_eq!(diagnosis_on_page().code(), "handshake/refused-full");
        // Its pilot leaves, and the same request is seated.
        other.disconnect("left");
        let waited = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(200));
            press_retry();
            if carry(&bytes, &mut used).is_none() {
                break;
            }
            assert!(
                waited.elapsed() < Duration::from_secs(10),
                "the seat was never freed"
            );
        }
        net_shell::with(|p| {
            let offer = p.offer.as_ref().expect("the freed seat offered");
            assert!(!offer.changed() && offer.lost().is_none());
            assert!(p.decline_seat());
            p.close();
        });
        server.stop();
        let _ = server.join();

        // Full, with a watcher's place: told at the seat step.
        let server = host_at(&bytes, any_loopback(), |c| {
            c.watchers = 1;
        });
        let at = server.local_addr();
        first_visit(at);
        open_page(&bytes, at);
        let _other = occupant(&server, &bytes);
        press_join();
        let notice = carry(&bytes, &mut used).expect("no pilot's seat is free");
        assert_eq!(notice.title, "The match is full");
        assert_eq!(diagnosis_on_page().code(), "seat/no-free-seat");
        assert!(net_shell::with(|p| p.retry_available()));
        net_shell::with(Page::close);
        server.stop();
        let _ = server.join();
        loopback_only(&used);
    }

    /// **A lost connection keeps the request and comes back with a seat
    /// asked for afresh** (the plan's last row): the offer under review
    /// ended by the host, the stale offer released and RETRY offered a
    /// seat again; READY and the match's first snapshot; the connection
    /// lost in the match and the same request reconnected to the place
    /// the server kept; and the server gone during a review, after which
    /// RETRY finds no reply and says no more than that.
    #[test]
    #[ignore = "archive-backed, on the loopback: MERCS_PRJ, a disposable settings directory (APPDATA) and MERCS_NET_IDENTITY; one test at a time"]
    fn a_lost_offer_and_a_lost_match_come_back_with_a_fresh_seat() {
        println!("troubleshooter: {LOOPBACK_RUN}");
        let bytes = isolated_archive();
        let mut used = Vec::new();
        let server = host_at(&bytes, any_loopback(), |_| {});
        let at = server.local_addr();
        first_visit(at);
        open_page(&bytes, at);
        press_join();
        assert!(carry(&bytes, &mut used).is_none(), "a seat to review");

        // The host ends the connection while the seat is on review.
        for line in server.admin(Admin::Kick("Tester".to_owned())) {
            println!("troubleshooter: host: {line}");
        }
        page_until(|p| p.refusal.is_some(), Duration::from_secs(15));
        let diagnosis = diagnosis_on_page();
        assert_eq!(diagnosis.phase, Phase::Review);
        assert!(matches!(diagnosis.reason, Reason::Lost(_)), "{diagnosis:?}");
        assert!(diagnosis.advice(true)[0].contains("has been released"));
        net_shell::with(|p| {
            assert!(p.offer.is_none(), "the stale offer is let go");
            assert_eq!(p.target(), Some(Target::Address(at.to_string())));
            assert!(p.retry_available());
            // READY has nothing to accept.
            p.accept_seat();
        });
        assert!(net_shell::take_join().is_none());

        // RETRY: a seat asked for and reviewed afresh, then READY.
        press_retry();
        assert!(carry(&bytes, &mut used).is_none(), "seated afresh");
        net_shell::with(|p| {
            assert!(p.offer.as_ref().is_some_and(|o| o.lost().is_none()));
            p.accept_seat();
        });
        assert_eq!(net_shell::take_join().unwrap(), ["--confirm-seat"]);
        let accepted = net_shell::with(|p| p.offer.take()).expect("the accepted offer");
        let slot = accepted.welcome.slot;
        accepted.client.send_reliable(
            ClientReliable::Ready(ClientReady {
                mwm_hash: accepted.welcome.mwm_hash,
                packages: Vec::new(),
            })
            .encode(),
        );
        let until = Instant::now() + Duration::from_secs(10);
        let mut snapshot = false;
        while !snapshot && Instant::now() < until {
            snapshot = matches!(
                accepted.client.wait(Duration::from_millis(200)),
                Some(NetEvent::Datagram { .. })
            );
        }
        assert!(snapshot, "in the match: the server's first snapshot");

        // The connection ends in the match; the page is told as the
        // match's window tells it, and the same request reconnects.
        accepted.client.disconnect("the link failed");
        drop(accepted);
        net_shell::with(|p| {
            p.returned(Some(
                lost_notice("The connection to the server was lost", "timed out")
                    .because(Phase::Match, Reason::Lost(Lost::of("timed out"))),
            ));
        });
        let diagnosis = diagnosis_on_page();
        assert_eq!(diagnosis.code(), "match/lost-silent");
        assert!(diagnosis.advice(true)[0].contains("keeps a pilot's place"));
        std::thread::sleep(Duration::from_millis(500));
        press_retry();
        assert!(carry(&bytes, &mut used).is_none(), "reconnected");
        net_shell::with(|p| {
            let offer = p.offer.as_ref().expect("a seat to review again");
            assert_eq!(offer.welcome.slot, slot, "the place the server kept");
            assert!(offer.lost().is_none());
        });

        // The server goes while the seat is on review.
        server.stop();
        let _ = server.join();
        page_until(|p| p.refusal.is_some(), Duration::from_secs(20));
        assert_eq!(diagnosis_on_page().phase, Phase::Review);
        assert!(net_shell::with(|p| p.offer.is_none()));
        press_retry();
        let notice = carry(&bytes, &mut used).expect("nothing answers now");
        assert_eq!(
            notice.diagnosis.map(|d| d.code()).as_deref(),
            Some("connecting/no-reply")
        );
        net_shell::with(|p| {
            assert_eq!(p.target(), Some(Target::Address(at.to_string())));
            assert!(p.retry_available(), "the request is still there to retry");
            p.close();
        });
        assert_eq!(used.len(), 4);
        loopback_only(&used);
    }
}

#[cfg(test)]
#[path = "net_music_tests.rs"]
mod music_tests;
