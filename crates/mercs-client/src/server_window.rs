//! **The dedicated server in a window** (ADR 0159): `mercs-client
//! --server-window [server options]`.
//!
//! A mode of the client's executable, because the shell's toolkit lives in
//! this crate alone (ADR 0021). The match is hosted **in this process**
//! through `mercs-server`'s library, started the one way the headless
//! server starts it (`mercs_server::launch`): the options a host gives
//! become an [`Args`], the same the headless server reads from its command
//! line and its `--config` file, so a config saved here starts the
//! headless server and one written for it opens here.
//!
//! The window has three pages, in the shell's look
//! (`campaign::draw_server_window`, the menu pages' controls):
//!
//! 1. **The settings** ([`Form`]): the options a host sets, with the
//!    server's defaults as each field's hint, loaded from and saved to a
//!    config file; START.
//! 2. **Running**: what the full-screen console shows (ADR 0154), laid out
//!    for a window: the header, the log coloured by `status::tone`, the
//!    match, the pilots and watchers with Kick and Ban (asked to confirm),
//!    the kept slots, the bans with Unban, the last second's health, the
//!    command line (the console's own editing, history and Tab:
//!    `mercs_server::screen::View`), End match and Stop server. Every one
//!    of them is a console line carried out through `console::run`, so a
//!    button means what the typed command means.
//! 3. **The end report**: how the match ended, the scores and the lines
//!    the headless server says at its end; back to the settings, or start
//!    again.
//!
//! The window presents through `softbuffer`: the shell's CPU path, which
//! a server window needs nothing more than (no GPU device is opened, so a
//! server window beside a game holds none of its GPU).
//!
//! This module is the window's state, testable without the toolkit, and
//! its loop; the pages are drawn in `campaign` (`screens::server_page`).

use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mercs_net::msg::{MatchEnd, ScoreBoard, Tick};
use mercs_render::raster::Framebuffer;
use mercs_server::cli::Args;
use mercs_server::host::{HostHandle, HostReport};
use mercs_server::launch;
use mercs_server::screen::{Action, Key, View};
use mercs_server::status::{self, Person, ServerStatus, Tone};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId};

use crate::machine::{SERVER_STATE, ServerStage, ServerState};
use crate::ui;

/// The option that opens the server's window.
pub(crate) const OPTION: &str = "--server-window";
/// The option that opens it running the server its options describe, as
/// START would (a launcher's; `Fly-Fleet.ps1`).
pub(crate) const OPTION_START: &str = "--server-window-start";

/// How many log lines the window keeps, as the full-screen console does.
pub(crate) const LOG_LINES: usize = 5_000;

/// How often the window looks at the host when nothing else wakes it.
const POLL: Duration = Duration::from_millis(100);

/// Whether the command line asks for the server's window.
pub(crate) fn wanted(arguments: &[String]) -> bool {
    arguments.iter().any(|a| a == OPTION || a == OPTION_START)
}

// ------------------------------------------------------------ the settings

/// **The options the settings page shows as text**, each with what its
/// field says when it is empty (the server's own default).
pub(crate) const TEXT_OPTIONS: [&str; 18] = [
    "name",
    "password",
    "bind",
    "port",
    "discovery-port",
    "pilots",
    "rules-from",
    "end-after",
    "prj",
    "bans",
    "log",
    "cert",
    "rejoin-grace",
    "rewind-ms",
    "watchers",
    "snapshot-hz",
    "relief-warm",
    "warm-threads",
];

/// The rules presets a host chooses among.
pub(crate) const RULES: [&str; 3] = ["enhanced", "classic", "custom"];

/// Where the match is played: a MercNet map (`--map`) or a scene of the
/// archive (`--scene`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Map(String),
    Scene(String),
}

/// **The settings page's options**: every option as it stands (those the
/// page shows and those it does not, kept as a config gave them), and the
/// words in its text fields.
#[derive(Debug, Clone)]
pub(crate) struct Form {
    args: Args,
    text: BTreeMap<&'static str, String>,
    /// The config file the page loads and saves.
    pub config_path: String,
    /// **List on the internet** (`--master`, ADR 0157): the master's
    /// address typed, empty for the default master (`master on`).
    pub master_url: String,
}

impl Form {
    /// **The form over `args`**: the server's options (`--config` is the
    /// file the page loads and saves, not an option it keeps).
    pub(crate) fn from_args(mut args: Args) -> Self {
        let config_path = args
            .get("config")
            .map(str::to_owned)
            .or_else(|| default_config().map(|p| p.display().to_string()))
            .unwrap_or_default();
        args.remove("config");
        // The window has no terminal console; a config's `plain` and
        // `help` mean nothing here.
        args.remove("help");
        let text = TEXT_OPTIONS
            .iter()
            .map(|&o| (o, args.get(o).unwrap_or_default().to_owned()))
            .collect();
        let master_url = match args.get("master").map(str::trim) {
            None | Some("on" | "true" | "yes" | "default") => String::new(),
            Some(url) => url.to_owned(),
        };
        Self {
            args,
            text,
            config_path,
            master_url,
        }
    }

    /// Whether the server lists itself on the internet's master.
    #[must_use]
    pub(crate) fn listed(&self) -> bool {
        self.args.has("master")
    }

    pub(crate) fn set_listed(&mut self, on: bool) {
        if on {
            self.args.set("master", "on");
        } else {
            self.args.remove("master");
        }
    }

    /// Whether a listed server asks its router to map the game port
    /// (`--portmap`, ADR 0162): on unless `portmap off`.
    #[must_use]
    pub(crate) fn mapping(&self) -> bool {
        !matches!(
            self.args.get("portmap").map(str::trim),
            Some("off" | "false" | "no" | "none" | "never")
        )
    }

    /// Off writes `portmap "off"` (quoted: a config file's bare `off`
    /// leaves an option out); on leaves the option out (the default
    /// with `master`).
    pub(crate) fn set_mapping(&mut self, on: bool) {
        if on {
            self.args.remove("portmap");
        } else {
            self.args.set("portmap", "off");
        }
    }

    /// **A config file's options** (`Args::parse_config` with the server's
    /// own options: what the headless server reads).
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let args = Args::parse_config(&text, &launch::known_options())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut form = Self::from_args(args);
        form.config_path = path.display().to_string();
        Ok(form)
    }

    /// A text field's words.
    pub(crate) fn text(&mut self, option: &'static str) -> &mut String {
        self.text.entry(option).or_default()
    }

    /// **The options as they stand**: the text fields' words over the rest
    /// (an empty field: the server's default).
    #[must_use]
    pub(crate) fn args(&self) -> Args {
        let mut args = self.args.clone();
        // Listed: the master typed, else the default one.
        if args.has("master") {
            let url = self.master_url.trim();
            args.set("master", if url.is_empty() { "on" } else { url });
        }
        for (&option, words) in &self.text {
            if words.is_empty() {
                args.remove(option);
            } else {
                args.set(option, words);
            }
        }
        args
    }

    /// **The config file's text**: a line saying what it is, then
    /// [`Args::config_text`] of [`Self::args`].
    pub(crate) fn config_text(&self) -> Result<String, String> {
        let options = self.args().config_text(&launch::known_options())?;
        Ok(format!(
            "# OpenMercs dedicated server: mercs-server --config <this file>, or mercs-client --server-window --config <this file>\n{options}"
        ))
    }

    /// Save [`Self::config_text`] at `path`.
    pub(crate) fn save(&self, path: &Path) -> Result<(), String> {
        let text = self.config_text()?;
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
        {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Where the match is played (`--map` over `--scene`; the server's
    /// default scene when neither).
    #[must_use]
    pub(crate) fn place(&self) -> Place {
        match (self.args.get("map"), self.args.get("scene")) {
            (Some(map), _) => Place::Map(map.to_owned()),
            (None, Some(scene)) => Place::Scene(scene.to_owned()),
            (None, None) => Place::Scene("bet1scn1".to_owned()),
        }
    }

    pub(crate) fn set_place(&mut self, place: Place) {
        match place {
            Place::Map(id) => {
                self.args.set("map", &id);
                self.args.remove("scene");
                // A map's mode is the map's own.
                self.args.remove("team");
            }
            Place::Scene(scene) => {
                self.args.remove("map");
                self.args.set("scene", &scene);
            }
        }
    }

    /// The rules preset (`enhanced` when none is given).
    #[must_use]
    pub(crate) fn rules(&self) -> String {
        self.args.get("rules").unwrap_or("enhanced").to_owned()
    }

    pub(crate) fn set_rules(&mut self, rules: &str) {
        if rules == "enhanced" {
            self.args.remove("rules");
        } else {
            self.args.set("rules", rules);
        }
    }

    /// The Mechs offered (`--mech`'s list), in order; empty: the server's
    /// default (`cat00std`).
    #[must_use]
    pub(crate) fn mechs(&self) -> Vec<String> {
        self.args
            .get("mech")
            .map(|m| {
                m.split(',')
                    .map(str::trim)
                    .filter(|m| !m.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Offer `configuration` too, or no longer.
    pub(crate) fn toggle_mech(&mut self, configuration: &str) {
        let mut mechs = self.mechs();
        if let Some(at) = mechs
            .iter()
            .position(|m| m.eq_ignore_ascii_case(configuration))
        {
            mechs.remove(at);
        } else {
            mechs.push(configuration.to_owned());
        }
        if mechs.is_empty() {
            self.args.remove("mech");
        } else {
            self.args.set("mech", &mechs.join(","));
        }
    }

    #[must_use]
    pub(crate) fn flag(&self, option: &str) -> bool {
        self.args.has(option)
    }

    pub(crate) fn set_flag(&mut self, option: &str, on: bool) {
        self.args.set_flag(option, on);
    }

    /// The archive the server reads: `prj`'s field, else `MERCS_PRJ`.
    #[must_use]
    pub(crate) fn archive_path(&self) -> Option<String> {
        self.text
            .get("prj")
            .filter(|p| !p.is_empty())
            .cloned()
            .or_else(|| std::env::var("MERCS_PRJ").ok().filter(|p| !p.is_empty()))
    }
}

/// The config file the window keeps by default: `server.cfg` in the
/// settings directory beside the server's certificate.
#[must_use]
pub(crate) fn default_config() -> Option<PathBuf> {
    launch::settings_file("server.cfg")
}

/// **What a field says when it is empty**: the server's own default.
#[must_use]
pub(crate) fn default_words(option: &str, place: &Place) -> String {
    let file = |name: &str| {
        launch::settings_file(name).map_or_else(|| "none".to_owned(), |p| p.display().to_string())
    };
    match option {
        "name" => "OpenMercs".to_owned(),
        "password" => "none".to_owned(),
        // ADR 0291: every address, so friends can join.
        "bind" => format!("{} (every address)", mercs_server::addresses::DEFAULT_BIND),
        "port" => mercs_net::discovery::GAME_PORT.to_string(),
        "discovery-port" => format!("{} (0: off)", mercs_net::discovery::DISCOVERY_PORT),
        "pilots" => match place {
            Place::Map(_) => "max: one a start".to_owned(),
            Place::Scene(_) => "1, or max".to_owned(),
        },
        "rules-from" => "a career save or a ruleset".to_owned(),
        "end-after" => "never: the match's objectives".to_owned(),
        "prj" => std::env::var("MERCS_PRJ").unwrap_or_else(|_| "MERCS_PRJ is not set".to_owned()),
        "bans" => file("bans.txt"),
        "log" => "none".to_owned(),
        "cert" => file("server.cert"),
        "rejoin-grace" => format!("{} s", mercs_server::host::DEFAULT_REJOIN_GRACE.as_secs()),
        "rewind-ms" => format!(
            "{} (0: off)",
            mercs_server::rewind::DEFAULT_REWIND_CAP.as_millis()
        ),
        "watchers" => "7".to_owned(),
        "snapshot-hz" => "30".to_owned(),
        "relief-warm" => "2500 m (0: off)".to_owned(),
        "warm-threads" => format!(
            "{}",
            std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1))
        ),
        _ => String::new(),
    }
}

// ------------------------------------------------------------- the archive

/// A MercNet map the settings page offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapEntry {
    pub id: String,
    pub title: String,
    pub free_for_all: bool,
    pub starts: usize,
}

/// **What the archive offers a server**: the MercNet maps beside it, the
/// mission scenes in it, and the Mechs its spawns fly.
#[derive(Debug, Clone, Default)]
pub(crate) struct Catalogue {
    /// The archive read; empty before one is.
    pub archive: String,
    pub maps: Vec<MapEntry>,
    pub scenes: Vec<String>,
    /// Each Mech offered: its configuration and its label.
    pub mechs: Vec<(String, String)>,
    pub error: Option<String>,
}

impl Catalogue {
    /// **Read `archive`** (seconds: every scene's spawns are walked).
    #[must_use]
    pub(crate) fn read(archive: &str) -> Self {
        let mut out = Self {
            archive: archive.to_owned(),
            ..Self::default()
        };
        let bytes = match std::fs::read(archive) {
            Ok(bytes) => bytes,
            Err(e) => {
                out.error = Some(format!("{archive}: {e}"));
                return out;
            }
        };
        for path in mercs_assets::mwm::maps_beside_archive(Path::new(archive)) {
            if let Ok(map) = mercs_assets::mwm::MercNetMap::read(&path) {
                out.maps.push(MapEntry {
                    title: map.display_name().unwrap_or_default(),
                    free_for_all: map.free_for_all(),
                    starts: map.starts().len(),
                    id: map.id,
                });
            }
        }
        match mercs_addons::active() {
            Ok(profile) => {
                // List validated metadata without rebuilding the archive's
                // resource index for every layout. Launch checks the closure.
                for (id, layout) in profile.maps() {
                    out.maps.retain(|entry| !entry.id.eq_ignore_ascii_case(id));
                    let template = if layout.team() { "BAS1" } else { "FRE2" };
                    if !out.maps.iter().any(|entry| entry.id == template) {
                        out.error = Some(format!("{id} requires Missions/{template}.MWM"));
                        continue;
                    }
                    out.maps.push(MapEntry {
                        title: layout.title.clone(),
                        free_for_all: !layout.team(),
                        starts: layout.starts.len(),
                        id: id.clone(),
                    });
                }
            }
            Err(error) => out.error = Some(error),
        }
        let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
        out.scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
        // Mechs alone (ADR 0298), as the multiplayer page offers them.
        out.mechs = mercs_server::offered_mechs(&bytes)
            .into_iter()
            .map(|m| {
                let label = format!(
                    "{} {}t",
                    crate::designations::chassis_name(&m.configuration)
                        .unwrap_or_else(|| m.display_name.trim()),
                    m.tonnage
                );
                (m.configuration, label)
            })
            .collect();
        out
    }
}

// ------------------------------------------------------------ the pages

/// **What a row's button or a footer's asks**, before it is confirmed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Confirm {
    Kick(Person),
    Ban(Person),
    EndMatch,
    Stop,
}

impl Confirm {
    /// **The console line it is**: what the console's command means is
    /// what the button does (`kick <slot>`, `ban <slot>`, `end`, `quit`).
    /// A slot names one seated connection or one kept slot exactly, where
    /// two pilots may share a name.
    #[must_use]
    pub(crate) fn line(&self) -> String {
        match self {
            Self::Kick(p) => format!("kick {}", p.slot),
            Self::Ban(p) => format!("ban {}", p.slot),
            Self::EndMatch => "end".to_owned(),
            Self::Stop => "quit".to_owned(),
        }
    }

    /// The question the window asks.
    #[must_use]
    pub(crate) fn question(&self) -> (String, String, &'static str) {
        match self {
            Self::Kick(p) => (
                format!("Kick {}?", p.name),
                if p.pilot.is_some() {
                    "Their connection is closed and their slot is not kept: their Mech falls. They may join again, as a newcomer.".to_owned()
                } else {
                    "Their connection is closed. They may join again.".to_owned()
                },
                "KICK",
            ),
            Self::Ban(p) => (
                format!("Ban {}?", p.name),
                format!(
                    "They are kicked and their identity key ({}) is banned, kept in the bans file, until it is unbanned.",
                    p.key
                ),
                "BAN",
            ),
            Self::EndMatch => (
                "End the match?".to_owned(),
                "The match ends two seconds from now, every pilot is told, and the server stops."
                    .to_owned(),
                "END MATCH",
            ),
            Self::Stop => (
                "Stop the server?".to_owned(),
                "The server stops at once; every pilot's connection closes.".to_owned(),
                "STOP SERVER",
            ),
        }
    }
}

/// **How a match came to its end**, for the end report.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ended {
    pub ended: Option<(MatchEnd, Tick)>,
    pub ticks: u64,
    pub overruns: u64,
    pub scores: ScoreBoard,
    /// What the headless server says at its end (`launch::report_lines`).
    pub lines: Vec<String>,
    /// The status as last seen running.
    pub last: ServerStatus,
    pub ran_seconds: f64,
}

impl Ended {
    fn of(report: &HostReport, last: ServerStatus, ran_seconds: f64) -> Self {
        Self {
            ended: report.ended,
            ticks: report.ticks,
            overruns: report.overruns,
            scores: report.scores.clone(),
            lines: launch::report_lines(report),
            last,
            ran_seconds,
        }
    }

    /// **How it ended**, in words.
    #[must_use]
    pub(crate) fn reason(&self) -> String {
        match self.ended {
            Some((MatchEnd::Objectives, tick)) => format!("its objectives, at tick {tick}"),
            Some((MatchEnd::Host, tick)) => format!("ended by the host, at tick {tick}"),
            Some((MatchEnd::Won(team), tick)) => {
                format!("squad {} won, at tick {tick}", status::squad(team))
            }
            None => "the server was stopped before the match ended".to_owned(),
        }
    }
}

/// Where the window stands.
pub(crate) enum Phase {
    Settings,
    /// The match assembling on a thread of its own.
    Starting {
        since: Instant,
        done: mpsc::Receiver<Result<launch::Started, String>>,
    },
    Running {
        handle: Box<HostHandle>,
        /// On the master's list (`--master`, ADR 0157) while it is kept.
        listing: Option<mercs_server::listing::ListingThread>,
        since: Instant,
    },
    Ended(Box<Ended>),
}

/// The pages a phase draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Settings,
    Starting,
    Running,
    Ended,
}

/// **The window's state**: the settings, the archive's offer, where the
/// server stands, the log, the command line and what waits to be
/// confirmed.
pub(crate) struct ServerWindow {
    pub form: Form,
    pub catalogue: Catalogue,
    catalogue_loading: Option<mpsc::Receiver<Catalogue>>,
    pub phase: Phase,
    /// Every line said and typed, with its tone, the newest last.
    pub log: VecDeque<(String, Tone)>,
    /// Lines pushed in all (the log's revision).
    pub pushed: u64,
    said: Option<mpsc::Receiver<String>>,
    /// The command line: the full-screen console's own editing, history
    /// and Tab.
    pub line: View,
    pub status: ServerStatus,
    pub confirm: Option<Confirm>,
    /// A line for the footer: a save, a load, a start that failed.
    pub notice: Option<String>,
    /// Rows the log asks to be scrolled by (PgUp, PgDn), and whether it
    /// was asked to follow the newest again (Esc).
    pub scroll_pages: i32,
    pub follow: bool,
    /// The settings' map list asks to open on the chosen map: at the
    /// window's opening, after LOAD and back from a match (ADR 0159).
    pub show_place: bool,
}

impl ServerWindow {
    #[must_use]
    pub(crate) fn new(form: Form) -> Self {
        Self {
            form,
            catalogue: Catalogue::default(),
            catalogue_loading: None,
            phase: Phase::Settings,
            log: VecDeque::new(),
            pushed: 0,
            said: None,
            line: View::new(120, 40),
            status: ServerStatus::default(),
            confirm: None,
            notice: None,
            scroll_pages: 0,
            follow: false,
            show_place: true,
        }
    }

    /// **Take the server's said lines** (`log::capture`): those said so
    /// far, and every one from now on, into this window's log instead of
    /// standard output.
    pub(crate) fn capture(&mut self) {
        let (recent, said) = mercs_server::log::capture();
        for line in recent {
            self.push(line);
        }
        self.said = Some(said);
    }

    /// The page the phase draws.
    #[must_use]
    pub(crate) fn page(&self) -> Page {
        match self.phase {
            Phase::Settings => Page::Settings,
            Phase::Starting { .. } => Page::Starting,
            Phase::Running { .. } => Page::Running,
            Phase::Ended(_) => Page::Ended,
        }
    }

    /// A line for the log, its tone the console's.
    pub(crate) fn push(&mut self, line: String) {
        let tone = status::tone(&line);
        self.log.push_back((line, tone));
        self.pushed += 1;
        if self.log.len() > LOG_LINES {
            self.log.pop_front();
        }
    }

    /// **Look at everything that moves on its own**: the said lines, the
    /// archive's read, the match's assembly, the host's status and its
    /// end. Whether anything changed.
    pub(crate) fn pump(&mut self) -> bool {
        let mut changed = false;
        let said: Vec<String> = self
            .said
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for line in said {
            self.push(line);
            changed = true;
        }
        changed |= self.pump_catalogue();
        let phase = std::mem::replace(&mut self.phase, Phase::Settings);
        self.phase = match phase {
            Phase::Starting { since, done } => match done.try_recv() {
                Ok(Ok(started)) => {
                    changed = true;
                    self.status = started.handle.status();
                    Phase::Running {
                        handle: Box::new(started.handle),
                        listing: started.listing,
                        since: Instant::now(),
                    }
                }
                Ok(Err(e)) => {
                    changed = true;
                    mercs_server::say!("mercs-server: {e}");
                    mercs_server::log::close();
                    self.notice = Some(format!("The server did not start: {e}"));
                    Phase::Settings
                }
                Err(mpsc::TryRecvError::Empty) => Phase::Starting { since, done },
                Err(mpsc::TryRecvError::Disconnected) => {
                    changed = true;
                    self.notice = Some("The server's start failed (its thread ended).".to_owned());
                    mercs_server::log::close();
                    Phase::Settings
                }
            },
            Phase::Running {
                handle,
                listing,
                since,
            } => {
                let now = handle.status();
                if now != self.status {
                    self.status = now;
                    changed = true;
                }
                if handle.is_finished() {
                    changed = true;
                    self.confirm = None;
                    // The end page's log opens on the end's lines.
                    self.follow = true;
                    let report = handle.join();
                    // Off the master's list, as the headless server's
                    // listing ends when its run returns.
                    drop(listing);
                    launch::say_report(&report);
                    mercs_server::log::close();
                    // The report's lines, said just now.
                    let said: Vec<String> = self
                        .said
                        .as_ref()
                        .map(|rx| rx.try_iter().collect())
                        .unwrap_or_default();
                    for line in said {
                        self.push(line);
                    }
                    Phase::Ended(Box::new(Ended::of(
                        &report,
                        self.status.clone(),
                        since.elapsed().as_secs_f64(),
                    )))
                } else {
                    Phase::Running {
                        handle,
                        listing,
                        since,
                    }
                }
            }
            other => other,
        };
        changed
    }

    /// **The archive's offer**, read again on a thread of its own when the
    /// archive named is not the one read.
    fn pump_catalogue(&mut self) -> bool {
        if let Some(rx) = &self.catalogue_loading {
            return match rx.try_recv() {
                Ok(catalogue) => {
                    self.catalogue = catalogue;
                    self.catalogue_loading = None;
                    true
                }
                Err(mpsc::TryRecvError::Empty) => false,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.catalogue_loading = None;
                    true
                }
            };
        }
        let Some(archive) = self.form.archive_path() else {
            return false;
        };
        if archive == self.catalogue.archive || !Path::new(&archive).is_file() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(Catalogue::read(&archive));
        });
        self.catalogue_loading = Some(rx);
        self.catalogue.archive = String::new();
        true
    }

    /// Whether the archive's offer is being read.
    #[must_use]
    pub(crate) fn reading_archive(&self) -> bool {
        self.catalogue_loading.is_some()
    }

    /// **START**: the settings' options, the log opened, and the match
    /// assembled and the host started on a thread of their own
    /// (`launch::begin`, `launch::start`: the headless server's start).
    pub(crate) fn start(&mut self) {
        if !matches!(self.phase, Phase::Settings | Phase::Ended(_)) {
            return;
        }
        let args = self.form.args();
        if self.form.archive_path().is_none() {
            self.notice =
                Some("Name the archive (MW2.PRJ) under Files, or set MERCS_PRJ.".to_owned());
            return;
        }
        let mut args = args;
        if args.get("prj").is_none()
            && let Some(prj) = self.form.archive_path()
        {
            args.set("prj", &prj);
        }
        if let Err(e) = launch::begin(&args) {
            self.notice = Some(format!("The server did not start: {e}"));
            return;
        }
        mercs_server::say!(
            "mercs-server: started from the window with {}",
            args.names().join(", ")
        );
        self.notice = None;
        self.status = ServerStatus::default();
        self.line = View::new(120, 40);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(launch::start(&args));
        });
        self.phase = Phase::Starting {
            since: Instant::now(),
            done: rx,
        };
    }

    /// **A console line, carried out**: logged as the console logs a typed
    /// line, shown in the log, and run through the console's own meaning
    /// (`console::run`).
    pub(crate) fn submit(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if !matches!(self.phase, Phase::Running { .. }) {
            return;
        }
        mercs_server::log::to_file(&format!("console: {line}"));
        self.push(format!("> {line}"));
        let Phase::Running { handle, .. } = &self.phase else {
            return;
        };
        mercs_server::console::run(handle, line);
        // The host publishes its status after every command.
        self.status = handle.status();
        self.follow = true;
    }

    /// **A key at the command line** (the console's: `screen::View::key`).
    pub(crate) fn key(&mut self, key: Key) {
        match key {
            Key::PageUp => self.scroll_pages -= 1,
            Key::PageDown => self.scroll_pages += 1,
            Key::Esc => self.follow = true,
            key => {
                if let Action::Submit(line) = self.line.key(key, &self.status) {
                    self.submit(&line);
                }
            }
        }
    }

    /// Ask to confirm `what`.
    pub(crate) fn ask(&mut self, what: Confirm) {
        self.confirm = Some(what);
    }

    /// **Confirmed**: its console line carried out, if the one it names is
    /// still there (a slot whose person left, or another took, is not
    /// touched).
    pub(crate) fn confirmed(&mut self) {
        let Some(what) = self.confirm.take() else {
            return;
        };
        if let Confirm::Kick(p) | Confirm::Ban(p) = &what {
            let still = self
                .status
                .people
                .iter()
                .any(|now| now.slot == p.slot && now.key == p.key);
            if !still {
                self.notice = Some(format!("{} is no longer in slot {}.", p.name, p.slot));
                return;
            }
        }
        self.submit(&what.line());
    }

    /// **Unban** a name from the bans' list.
    pub(crate) fn unban(&mut self, name: &str) {
        self.submit(&format!("unban {name}"));
    }

    /// Back to the settings after a match.
    pub(crate) fn back_to_settings(&mut self) {
        if matches!(self.phase, Phase::Ended(_)) {
            self.phase = Phase::Settings;
            self.show_place = true;
        }
    }

    /// **The config file**: saved, or loaded in place of the settings.
    pub(crate) fn save_config(&mut self) {
        let path = PathBuf::from(&self.form.config_path);
        self.notice = Some(match self.form.save(&path) {
            Ok(()) => format!(
                "Saved {}: mercs-server --config starts the same server.",
                path.display()
            ),
            Err(e) => format!("Not saved: {e}"),
        });
    }

    pub(crate) fn load_config(&mut self) {
        let path = PathBuf::from(&self.form.config_path);
        match Form::load(&path) {
            Ok(form) => {
                self.form = form;
                self.show_place = true;
                self.notice = Some(format!("Loaded {}.", path.display()));
            }
            Err(e) => self.notice = Some(format!("Not loaded: {e}")),
        }
    }

    /// **The window closes**: a running server is stopped and its end
    /// said, as `quit` does.
    pub(crate) fn close(&mut self) {
        match std::mem::replace(&mut self.phase, Phase::Settings) {
            Phase::Running {
                handle, listing, ..
            } => {
                mercs_server::say!("mercs-server: stopping (the window closed)");
                let report = handle.join();
                drop(listing);
                launch::say_report(&report);
            }
            Phase::Starting { done, .. } => {
                // The assembly finishes on its thread; its host is stopped.
                if let Ok(Ok(started)) = done.recv() {
                    mercs_server::say!("mercs-server: stopping (the window closed)");
                    let report = started.handle.join();
                    drop(started.listing);
                    launch::say_report(&report);
                }
            }
            _ => {}
        }
        mercs_server::log::close();
        mercs_server::log::release();
    }

    /// How long the match has been assembling, for the starting page.
    #[must_use]
    pub(crate) fn starting_seconds(&self) -> f64 {
        match &self.phase {
            Phase::Starting { since, .. } => since.elapsed().as_secs_f64(),
            _ => 0.0,
        }
    }

    /// **How the server stands**, for the launcher that started the window
    /// (ADR 0340).
    #[must_use]
    pub(crate) fn state(&self) -> ServerState {
        let stage = match &self.phase {
            Phase::Settings => ServerStage::Settings,
            Phase::Starting { .. } => ServerStage::Starting,
            Phase::Ended(_) => ServerStage::Ended,
            Phase::Running { handle, .. } => {
                return ServerState {
                    stage: ServerStage::Open,
                    join: Some(from_this_computer(handle.local_addr())),
                    fingerprint: mercs_net::identity::hex(&handle.fingerprint()),
                    password: self.form.args().get("password").is_some(),
                };
            }
        };
        ServerState {
            stage,
            ..ServerState::default()
        }
    }

    /// The end report, on the end's page.
    #[must_use]
    pub(crate) fn ended(&self) -> Option<&Ended> {
        match &self.phase {
            Phase::Ended(e) => Some(e),
            _ => None,
        }
    }
}

/// **Where a game on this computer joins a server bound at `bound`**: the
/// loopback for one that listens everywhere, else the one address it has.
fn from_this_computer(bound: SocketAddr) -> SocketAddr {
    let ip = match bound.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    SocketAddr::new(ip, bound.port())
}

/// **The launcher that started this window** (ADR 0340): told how the
/// server stands in the file [`SERVER_STATE`] names, whenever that changes;
/// a line `show` on standard input brings the window to the front.
struct Launcher {
    file: PathBuf,
    told: Option<ServerState>,
    asked: mpsc::Receiver<()>,
}

impl Launcher {
    fn from_env() -> Option<Self> {
        let file = std::env::var_os(SERVER_STATE).filter(|f| !f.is_empty())?;
        let (ask, asked) = mpsc::channel();
        // Ends with the launcher: the server goes on without it.
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                if line.trim() == "show" && ask.send(()).is_err() {
                    break;
                }
            }
        });
        Some(Self {
            file: PathBuf::from(file),
            told: None,
            asked,
        })
    }

    /// Written beside and moved into place, so that it is never read half
    /// written. One that could not be written is tried again.
    fn tell(&mut self, state: ServerState) {
        if self.told.as_ref() == Some(&state) {
            return;
        }
        let pending = self.file.with_extension("pending");
        let written = serde_json::to_vec(&state)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&pending, bytes))
            .and_then(|()| std::fs::rename(&pending, &self.file));
        if written.is_ok() {
            self.told = Some(state);
        }
    }
}

/// **A key, as the command line reads it**, from the toolkit's: the keys
/// the console's command line answers (`screen::Key`).
#[must_use]
pub(crate) fn console_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Key> {
    use egui::Key as K;
    Some(match key {
        K::Enter => Key::Enter,
        K::Backspace => Key::Backspace,
        K::Delete => Key::Delete,
        K::ArrowLeft => Key::Left,
        K::ArrowRight => Key::Right,
        K::ArrowUp => Key::Up,
        K::ArrowDown => Key::Down,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::Tab if modifiers.shift => Key::BackTab,
        K::Tab => Key::Tab,
        K::Escape => Key::Esc,
        K::U if modifiers.ctrl => Key::ClearLine,
        _ => return None,
    })
}

// ------------------------------------------------------------- the window

/// **Open the server's window**: `arguments` are the client's, the
/// server's options among them (any `mercs-server` takes, `--config` too).
/// Returns the process's exit code.
pub(crate) fn run(arguments: &[String]) -> i32 {
    let start_now = arguments.iter().any(|a| a == OPTION_START);
    let words: Vec<String> = arguments
        .iter()
        .filter(|a| *a != OPTION && *a != OPTION_START)
        .cloned()
        .collect();
    let args = match launch::options(words) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("mercs-client --server-window: {e}");
            return 2;
        }
    };
    let mut form = Form::from_args(args.clone());
    // No options given: the window's own config, if one was saved.
    if args.names().is_empty()
        && let Some(path) = default_config()
        && path.is_file()
    {
        match Form::load(&path) {
            Ok(saved) => form = saved,
            Err(e) => eprintln!("mercs-client --server-window: {e}"),
        }
    }
    let mut window = ServerWindow::new(form);
    window.capture();
    if start_now {
        window.start();
    }
    let event_loop = match crate::new_event_loop() {
        Ok(event_loop) => event_loop,
        Err(e) => {
            eprintln!("mercs-client --server-window: no event loop: {e}");
            window.close();
            return 1;
        }
    };
    let mut app = App::new(window);
    let result = event_loop.run_app(&mut app);
    app.window.close();
    if let Err(e) = result {
        eprintln!("mercs-client --server-window: {e}");
        return 1;
    }
    0
}

/// The window's frame height at which one point is one pixel.
const REFERENCE_HEIGHT: f32 = 900.0;

/// **Input from a file** (`MERCS_SERVER_WINDOW_INPUT=<file>`; ADR 0159's
/// run): a line appended to the file is input to the window's toolkit, in
/// the window's pixels, as the platform would hand it: `click <x> <y>`,
/// `wheel <x> <y> <lines>` (negative: down), `text <words>`, `key <name>`
/// (`Enter`, `Tab`, `ShiftTab`, `Up`, `Down`, `PageUp`, `PageDown`,
/// `Escape`, `Backspace`, `Home`, `End`). A test's lever: winit answers a
/// posted move with a leave when the real pointer is elsewhere, and this
/// PC's desk has a shell window over every other, so neither posted nor
/// real input reaches the window from outside here.
pub(crate) struct Remote {
    path: PathBuf,
    read: usize,
    due: VecDeque<(Instant, egui::Event)>,
}

impl Remote {
    fn from_env() -> Option<Self> {
        Self::from_lever("MERCS_SERVER_WINDOW_INPUT")
    }

    /// The input file a lever names, for another window that takes its
    /// input the same way (the first-run setup's, `install_window`).
    pub(crate) fn from_lever(lever: &str) -> Option<Self> {
        let path = std::env::var_os(lever)?;
        Some(Self {
            path: PathBuf::from(path),
            read: 0,
            due: VecDeque::new(),
        })
    }

    /// Whether input read from the file is still to be handed over.
    pub(crate) fn waiting(&self) -> bool {
        !self.due.is_empty()
    }

    /// The file's new lines, as events due from now.
    pub(crate) fn read(&mut self, scale: f32) {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return;
        };
        let Some(fresh) = text.get(self.read..) else {
            return;
        };
        let Some(end) = fresh.rfind('\n') else {
            return;
        };
        let lines: Vec<String> = fresh[..end].lines().map(str::to_owned).collect();
        self.read += end + 1;
        let now = Instant::now();
        let mut at = self.due.back().map_or(now, |(t, _)| (*t).max(now));
        let scale = scale.max(0.01);
        let point = |x: &str, y: &str| {
            egui::pos2(
                x.parse::<f32>().unwrap_or(0.0) / scale,
                y.parse::<f32>().unwrap_or(0.0) / scale,
            )
        };
        let step = Duration::from_millis(120);
        for line in lines {
            let words: Vec<&str> = line.split_whitespace().collect();
            println!("server window: remote input {line}");
            match words.as_slice() {
                ["click", x, y] => {
                    let pos = point(x, y);
                    for pressed in [true, false] {
                        self.due.push_back((at, egui::Event::PointerMoved(pos)));
                        at += step;
                        self.due.push_back((
                            at,
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ));
                        at += step;
                    }
                }
                ["wheel", x, y, lines] => {
                    self.due
                        .push_back((at, egui::Event::PointerMoved(point(x, y))));
                    at += step;
                    self.due.push_back((
                        at,
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Line,
                            delta: egui::vec2(0.0, lines.parse().unwrap_or(0.0)),
                            modifiers: egui::Modifiers::NONE,
                        },
                    ));
                    at += step;
                }
                ["key", name] => {
                    let (key, shift) = match *name {
                        "Enter" => (egui::Key::Enter, false),
                        "Tab" => (egui::Key::Tab, false),
                        "ShiftTab" => (egui::Key::Tab, true),
                        "Up" => (egui::Key::ArrowUp, false),
                        "Down" => (egui::Key::ArrowDown, false),
                        "PageUp" => (egui::Key::PageUp, false),
                        "PageDown" => (egui::Key::PageDown, false),
                        "Escape" => (egui::Key::Escape, false),
                        "Backspace" => (egui::Key::Backspace, false),
                        "Home" => (egui::Key::Home, false),
                        "End" => (egui::Key::End, false),
                        _ => continue,
                    };
                    let modifiers = if shift {
                        egui::Modifiers::SHIFT
                    } else {
                        egui::Modifiers::NONE
                    };
                    for pressed in [true, false] {
                        self.due.push_back((
                            at,
                            egui::Event::Key {
                                key,
                                physical_key: None,
                                pressed,
                                repeat: false,
                                modifiers,
                            },
                        ));
                        at += Duration::from_millis(40);
                    }
                    at += step;
                }
                ["text", ..] => {
                    let text = line.trim_start().strip_prefix("text ").unwrap_or("");
                    for c in text.chars() {
                        self.due.push_back((at, egui::Event::Text(c.to_string())));
                        at += Duration::from_millis(40);
                    }
                }
                _ => {}
            }
        }
    }

    /// The events due by now.
    pub(crate) fn take_due(&mut self) -> Vec<egui::Event> {
        let now = Instant::now();
        let mut out = Vec::new();
        while self.due.front().is_some_and(|(t, _)| *t <= now) {
            if let Some((_, e)) = self.due.pop_front() {
                out.push(e);
            }
        }
        out
    }
}

struct App {
    window: ServerWindow,
    launcher: Option<Launcher>,
    remote: Option<Remote>,
    os_window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    ui: ui::UiHost,
    paint: Option<ui::UiPaint>,
    layer: Framebuffer,
    frame: Framebuffer,
    dirty: bool,
}

impl App {
    fn new(window: ServerWindow) -> Self {
        let mut ui = ui::UiHost::new();
        ui.set_reference_height(REFERENCE_HEIGHT);
        Self {
            window,
            launcher: Launcher::from_env(),
            remote: Remote::from_env(),
            os_window: None,
            surface: None,
            ui,
            paint: None,
            layer: Framebuffer::new(1, 1),
            frame: Framebuffer::new(1, 1),
            dirty: true,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == (self.layer.width, self.layer.height) {
            return;
        }
        self.layer = Framebuffer::new(width, height);
        self.frame = Framebuffer::new(width, height);
        self.paint = None;
        self.dirty = true;
    }

    fn draw(&mut self) {
        let size = (self.layer.width, self.layer.height);
        if size.0 <= 1 || size.1 <= 1 {
            return;
        }
        let Self { ui, window, .. } = self;
        let (paint, run) = ui.run(size, |context| {
            crate::campaign::draw_server_window(context, window);
        });
        self.dirty = run.repaint_now;
        let changed = paint.paint_changed(self.paint.as_ref(), &mut self.layer);
        self.paint = Some(paint);
        if changed || self.frame.colour.len() != self.layer.colour.len() {
            self.present();
        }
    }

    /// The layer over the field's black, through the surface.
    fn present(&mut self) {
        let black = mercs_shell::theme::palette::FIELD_BLACK.array();
        for texel in &mut self.frame.colour {
            *texel = black;
        }
        mercs_render::mesh2d::composite(&mut self.frame, &self.layer);
        let Some(surface) = &mut self.surface else {
            return;
        };
        let (Some(width), Some(height)) = (
            NonZeroU32::new(self.frame.width),
            NonZeroU32::new(self.frame.height),
        ) else {
            return;
        };
        let shown: Result<(), String> = 'show: {
            if let Err(e) = surface.resize(width, height) {
                break 'show Err(format!("the surface would not resize: {e}"));
            }
            let mut buffer = match surface.buffer_mut() {
                Ok(buffer) => buffer,
                Err(e) => break 'show Err(format!("the surface would not lend a buffer: {e}")),
            };
            for (word, texel) in buffer.iter_mut().zip(&self.frame.colour) {
                *word =
                    (u32::from(texel[0]) << 16) | (u32::from(texel[1]) << 8) | u32::from(texel[2]);
            }
            buffer
                .present()
                .map_err(|e| format!("the buffer would not present: {e}"))
        };
        if let Err(e) = shown {
            eprintln!("server window: {e}");
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.os_window.is_some() {
            return;
        }
        let attributes = crate::branding::named(
            Window::default_attributes()
                .with_title("OpenMercs dedicated server")
                .with_window_icon(crate::branding::window_icon())
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0))
                .with_min_inner_size(winit::dpi::LogicalSize::new(800.0, 540.0)),
        );
        let os_window = match event_loop.create_window(attributes) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("server window: no window: {e}");
                event_loop.exit();
                return;
            }
        };
        let context = match softbuffer::Context::new(os_window.clone()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("server window: no drawing context: {e}");
                event_loop.exit();
                return;
            }
        };
        match softbuffer::Surface::new(&context, os_window.clone()) {
            Ok(surface) => self.surface = Some(surface),
            Err(e) => {
                eprintln!("server window: no drawing surface: {e}");
                event_loop.exit();
                return;
            }
        }
        let size = os_window.inner_size();
        self.resize(size.width, size.height);
        os_window.request_redraw();
        self.os_window = Some(os_window);
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + POLL));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                self.draw();
                return;
            }
            _ => {}
        }
        self.ui.window_event(&event);
        if let Some(w) = &self.os_window {
            w.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let mut changed = self.window.pump();
        if let Some(launcher) = &mut self.launcher {
            launcher.tell(self.window.state());
            if launcher.asked.try_iter().count() > 0
                && let Some(w) = &self.os_window
            {
                w.set_minimized(false);
                w.focus_window();
            }
        }
        if let Some(remote) = &mut self.remote {
            remote.read(self.ui.scale());
            for event in remote.take_due() {
                self.ui.push_event(event);
                changed = true;
            }
        }
        let busy = matches!(self.window.page(), Page::Starting) || self.window.reading_archive();
        if let Some(w) = &self.os_window
            && (changed || self.dirty || busy || self.ui.has_input() || self.paint.is_none())
        {
            w.request_redraw();
        }
        let wait = if self.remote.as_ref().is_some_and(|r| !r.due.is_empty()) {
            Duration::from_millis(20)
        } else {
            POLL
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + wait));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_server::status::State;

    fn person(slot: u8, name: &str, pilot: Option<usize>, state: State) -> Person {
        Person {
            slot,
            name: name.to_owned(),
            pilot,
            state,
            key: format!("{slot:08x}"),
            ..Person::default()
        }
    }

    /// **The settings saved by the window are what the headless server
    /// reads**: a form's config, read back by the server's own parser
    /// (`launch::options` with `--config`, as `mercs-server --config` does),
    /// gives the form's options.
    #[test]
    fn a_config_saved_by_the_window_starts_the_headless_server_the_same() {
        let known = launch::known_options();
        let mut form = Form::from_args(Args::default());
        *form.text("name") = "R2 server".to_owned();
        *form.text("password") = "no".to_owned();
        *form.text("port") = "47163".to_owned();
        *form.text("bind") = "127.0.0.1".to_owned();
        *form.text("discovery-port") = "0".to_owned();
        *form.text("pilots") = "4".to_owned();
        *form.text("log") = r"C:\OpenMercs\logs\run 1\server.log".to_owned();
        *form.text("end-after") = "600".to_owned();
        form.set_place(Place::Map("FRE2".to_owned()));
        form.set_rules("classic");
        form.toggle_mech("cat00std");
        form.toggle_mech("tbr00std");
        form.set_flag("regeneration", true);
        form.set_flag("no-bans", true);
        let file = std::env::temp_dir().join(format!("server-window-{}.cfg", std::process::id()));
        form.save(&file).unwrap();
        let headless =
            launch::options(["--config".to_owned(), file.display().to_string()]).unwrap();
        let _ = std::fs::remove_file(&file);
        let mut expected = form.args();
        expected.set("config", &file.display().to_string());
        assert_eq!(headless, expected);
        assert_eq!(headless.get("mech"), Some("cat00std,tbr00std"));
        assert_eq!(headless.get("password"), Some("no"), "a value, not an off");
        assert_eq!(headless.get("map"), Some("FRE2"));
        assert!(headless.get("scene").is_none());
        assert_eq!(
            headless.names().len(),
            known.iter().filter(|o| expected.has(o.name)).count(),
            "nothing the usage lacks"
        );
        // An empty field is the server's default: not written at all.
        *form.text("password") = String::new();
        assert!(!form.config_text().unwrap().contains("password"));
    }

    /// **An empty bind field listens on every interface** (ADR 0291): its
    /// hint says the server's default, and the options it gives start a
    /// server there (read only: nothing is bound).
    #[test]
    fn an_empty_bind_field_says_and_gives_every_interface() {
        let words = default_words("bind", &Place::Map("FRE2".to_owned()));
        assert!(words.starts_with("0.0.0.0 "), "{words}");
        let form = Form::from_args(Args::default());
        assert!(!form.config_text().unwrap().contains("\nbind"));
        assert_eq!(
            launch::bind_ip(&form.args()),
            Ok(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
        );
    }

    /// **List on the internet** writes `master on`, or `master <url>` with
    /// a master typed, and reads back from the config so.
    #[test]
    fn list_on_the_internet_writes_master_on_or_its_url() {
        let mut form = Form::from_args(Args::default());
        assert!(!form.listed());
        assert!(!form.config_text().unwrap().contains("master"));
        form.set_listed(true);
        assert_eq!(form.args().get("master"), Some("on"));
        assert!(form.config_text().unwrap().contains("\nmaster on\n"));
        form.master_url = "http://127.0.0.1:8787".to_owned();
        let text = form.config_text().unwrap();
        assert!(text.contains("\nmaster http://127.0.0.1:8787\n"), "{text}");
        let back = Form::from_args(Args::parse_config(&text, &launch::known_options()).unwrap());
        assert!(back.listed());
        assert_eq!(back.master_url, "http://127.0.0.1:8787");
        assert_eq!(back.args(), form.args());
        let on =
            Form::from_args(Args::parse_config("master on\n", &launch::known_options()).unwrap());
        assert!(on.listed() && on.master_url.is_empty());
        form.set_listed(false);
        assert!(!form.args().has("master"));
    }

    /// **The router's mapping** (ADR 0162): on by default, off written as
    /// `portmap off`, read back from a config file.
    #[test]
    fn the_router_switch_writes_portmap_off() {
        let mut form = Form::from_args(Args::default());
        form.set_listed(true);
        assert!(form.mapping());
        assert!(!form.config_text().unwrap().contains("portmap"));
        form.set_mapping(false);
        assert!(!form.mapping());
        let text = form.config_text().unwrap();
        // Quoted: a config's bare `off` leaves an option out.
        assert!(text.contains("\nportmap \"off\"\n"), "{text}");
        let back = Form::from_args(Args::parse_config(&text, &launch::known_options()).unwrap());
        assert!(!back.mapping());
        form.set_mapping(true);
        assert!(form.mapping() && !form.args().has("portmap"));
    }

    /// **A config written for the headless server opens in the window**,
    /// the options the page does not show kept as given and written back.
    #[test]
    fn a_headless_config_opens_in_the_window_and_keeps_what_it_does_not_show() {
        let text = "# the R2\nmap BAS1\nname = \"R2 team\"\nkill 3@10\nlink latency=75ms\nregeneration\nport 47100\n";
        let args = Args::parse_config(text, &launch::known_options()).unwrap();
        let form = Form::from_args(args.clone());
        assert_eq!(form.place(), Place::Map("BAS1".to_owned()));
        assert_eq!(form.clone().text("name").as_str(), "R2 team");
        assert!(form.flag("regeneration"));
        assert_eq!(form.args(), args);
        let back =
            Args::parse_config(&form.config_text().unwrap(), &launch::known_options()).unwrap();
        assert_eq!(back, args);
        // A scene chosen in place of the map, its mode the host's.
        let mut form = form;
        form.set_place(Place::Scene("bet1scn1".to_owned()));
        form.set_flag("team", true);
        let a = form.args();
        assert_eq!((a.get("map"), a.get("scene")), (None, Some("bet1scn1")));
        assert!(a.has("team"));
        form.set_place(Place::Map("FRE2".to_owned()));
        assert!(!form.args().has("team"), "a map's mode is the map's");
    }

    /// **A pilot's row asks the console's commands**: Kick is `kick
    /// <slot>`, Ban `ban <slot>`, each meaning what the typed command
    /// means (`console::parse`); End match is `end`, Stop server `quit`.
    #[test]
    fn a_rows_buttons_are_the_consoles_commands() {
        use mercs_server::console::{Command, parse};
        use mercs_server::host::Admin;
        let bot2 = person(1, "Bot2", Some(1), State::Playing);
        let kick = Confirm::Kick(bot2.clone());
        assert_eq!(kick.line(), "kick 1");
        assert_eq!(
            parse(&kick.line()),
            Command::Admin(Admin::Kick("1".to_owned()))
        );
        let gone = person(2, "Gone", Some(2), State::Kept(30.0));
        assert_eq!(
            parse(&Confirm::Ban(gone).line()),
            Command::Admin(Admin::Ban("2".to_owned()))
        );
        assert_eq!(parse(&Confirm::EndMatch.line()), Command::End);
        assert_eq!(parse(&Confirm::Stop.line()), Command::Quit);
        assert!(kick.question().0.contains("Bot2"));

        // Confirmed with nobody running: nothing is carried out, and a
        // row whose slot changed hands is not touched.
        let mut w = ServerWindow::new(Form::from_args(Args::default()));
        w.status.people = vec![Person {
            key: "9f9f9f9f".to_owned(),
            ..person(1, "Newcomer", Some(1), State::Playing)
        }];
        w.ask(kick);
        w.confirmed();
        assert!(w.confirm.is_none());
        assert!(
            w.notice
                .as_deref()
                .is_some_and(|n| n.contains("no longer in slot 1")),
            "{:?}",
            w.notice
        );
        assert!(w.log.is_empty(), "nothing was run");
    }

    /// **The command line is the console's**: typed keys, Tab over the
    /// status's names, Enter; the line submitted is logged as typed.
    #[test]
    fn the_command_line_completes_and_submits_as_the_console_does() {
        let mut w = ServerWindow::new(Form::from_args(Args::default()));
        w.status.people = vec![
            person(0, "Bot1", Some(0), State::Playing),
            person(1, "Bot2", Some(1), State::Playing),
        ];
        for c in "kick B".chars() {
            w.key(Key::Char(c));
        }
        w.key(Key::Tab);
        assert_eq!(w.line.input(), "kick Bot1");
        w.key(Key::Tab);
        assert_eq!(w.line.input(), "kick Bot2");
        assert_eq!(w.line.hint(), Some("Tab: Bot1  [Bot2]"));
        assert_eq!(w.line.cursor(), "kick Bot2".len());
        w.key(Key::Enter);
        assert_eq!(w.line.input(), "");
        // Not running: the line is not carried out, nor logged.
        assert!(w.log.is_empty());
        w.key(Key::Up);
        assert_eq!(w.line.input(), "kick Bot2", "the history");
        assert_eq!(
            console_key(egui::Key::Tab, egui::Modifiers::SHIFT),
            Some(Key::BackTab)
        );
        assert_eq!(
            console_key(egui::Key::U, egui::Modifiers::CTRL),
            Some(Key::ClearLine)
        );
        assert_eq!(console_key(egui::Key::A, egui::Modifiers::NONE), None);
        w.key(Key::PageUp);
        assert_eq!(w.scroll_pages, -1);
    }

    /// **What the launcher is told** (ADR 0340): a server on every address
    /// is joined over the loopback, one on a single address at that one.
    /// The file changes with the state and is not written again without.
    #[test]
    fn the_launcher_is_told_where_a_game_on_this_computer_joins() {
        for (bound, join) in [
            ("0.0.0.0:47100", "127.0.0.1:47100"),
            ("127.0.0.1:47163", "127.0.0.1:47163"),
            ("192.168.7.32:47100", "192.168.7.32:47100"),
            ("[::]:47100", "[::1]:47100"),
        ] {
            assert_eq!(
                from_this_computer(bound.parse().unwrap()),
                join.parse().unwrap()
            );
        }
        let w = ServerWindow::new(Form::from_args(Args::default()));
        assert_eq!(w.state(), ServerState::default());
        let file = std::env::temp_dir().join(format!("server-state-{}.json", std::process::id()));
        let mut launcher = Launcher {
            file: file.clone(),
            told: None,
            asked: mpsc::channel().1,
        };
        let read = || serde_json::from_slice::<ServerState>(&std::fs::read(&file).unwrap());
        launcher.tell(w.state());
        assert_eq!(read().unwrap(), w.state());
        let open = ServerState {
            stage: ServerStage::Open,
            join: Some("127.0.0.1:47163".parse().unwrap()),
            fingerprint: "ab".repeat(32),
            password: true,
        };
        launcher.tell(open.clone());
        assert_eq!(read().unwrap(), open);
        std::fs::remove_file(&file).unwrap();
        launcher.tell(open);
        assert!(!file.exists(), "written again with nothing new");
    }

    #[test]
    fn the_log_takes_the_consoles_tones() {
        let mut w = ServerWindow::new(Form::from_args(Args::default()));
        w.push("server: Bot2 joined as pilot 1 (slot 1, connection 3)".to_owned());
        w.push("server: refused connection 4: banned Bot3".to_owned());
        w.push("> kick 1".to_owned());
        let tones: Vec<Tone> = w.log.iter().map(|(_, t)| *t).collect();
        assert_eq!(tones, [Tone::Good, Tone::Warn, Tone::Typed]);
        for n in 0..LOG_LINES + 5 {
            w.push(format!("line {n}"));
        }
        assert_eq!(w.log.len(), LOG_LINES);
        assert_eq!(w.pushed, (LOG_LINES + 8) as u64);
    }

    /// **CLAN MECHS AND TECHNOLOGY is a config line, off by default** (ADR
    /// 0296): a form nobody touched allows them and writes nothing; barred,
    /// the file says `no-clan`, which the headless server reads back.
    #[test]
    fn the_clan_switch_is_a_config_line_and_allowed_by_default() {
        let mut form = Form::from_args(Args::default());
        assert!(!form.flag("no-clan"));
        assert!(!form.config_text().unwrap().contains("no-clan"));
        form.set_flag("no-clan", true);
        let text = form.config_text().unwrap();
        let back = Args::parse_config(&text, &launch::known_options()).unwrap();
        assert!(back.has("no-clan"), "{text}");
        assert!(Form::from_args(back).args().has("no-clan"));
    }

    /// **The server window's switch, as stills** (ADR 0296): the settings
    /// page with Clan Mechs allowed and barred, a Timber Wolf among the
    /// Mechs offered. Written to `MERCS_RENDER_OUT`; the archive's Mechs
    /// from `MERCS_PRJ`.
    #[test]
    #[ignore = "stills: MERCS_RENDER_OUT and MERCS_PRJ"]
    fn the_clan_switch_as_stills() {
        let (Ok(out), Ok(prj)) = (
            std::env::var("MERCS_RENDER_OUT"),
            std::env::var("MERCS_PRJ"),
        ) else {
            panic!("MERCS_RENDER_OUT and MERCS_PRJ");
        };
        let catalogue = Catalogue::read(&prj);
        for (name, barred) in [("allowed", false), ("barred", true)] {
            let mut form = Form::from_args(Args::default());
            form.set_place(Place::Map("FRE2".to_owned()));
            form.toggle_mech("cat00std");
            form.toggle_mech("tbr00std");
            form.set_flag("no-clan", barred);
            let mut w = ServerWindow::new(form);
            w.catalogue = catalogue.clone();
            let mut host = ui::UiHost::new();
            host.set_reference_height(REFERENCE_HEIGHT);
            let size = (1280, 800);
            let mut paint = None;
            for _ in 0..3 {
                let (painted, _) = host.run(size, |context| {
                    crate::campaign::draw_server_window(context, &mut w);
                });
                paint = Some(painted);
            }
            let mut frame = Framebuffer::new(size.0, size.1);
            for texel in &mut frame.colour {
                *texel = mercs_shell::theme::palette::FIELD_BLACK.array();
            }
            paint.expect("a frame").paint(&mut frame);
            let path = Path::new(&out).join(format!("server-window-clan-{name}.png"));
            std::fs::write(
                &path,
                mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour),
            )
            .unwrap();
            println!("wrote {}", path.display());
        }
    }
}
