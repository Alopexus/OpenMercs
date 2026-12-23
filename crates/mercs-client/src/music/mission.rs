//! **The mission music**: one CD track a mission, as the original plays it,
//! from the remade set or the player's own originals.
//!
//! The rule is the original's in both presets (both Titanium builds read):
//!
//! - **Which track**: the scene's `MUSI` names a `MUS` record whose first
//!   integer is the CD track ([`mercs_assets::mission_music`]). No `MUSI`
//!   (training) or `TRACK0` plays nothing. No event changes it.
//! - **When**: it starts once, when the mission goes live (16-bit
//!   `0x1000F9A7` from the frame loop at `0x1004726B`; 8-bit `0x1000AB00`),
//!   which here is the simulation's first step.
//! - **Looping**: the same track again, never the next. The original plays
//!   it to its end and restarts it at the next poll of the CD's mode, every
//!   362 ticks (`0x1000FB6D`), two seconds at the project's measured 181 Hz.
//! - **Held** (`0x1000FAB2`, `0x1000FAFF`, from the frame loop's pause
//!   block `0x10047A1D`) while the in-mission menu is open, the pause key
//!   has paused the mission, or the window has lost the focus, and resumed
//!   from where it stopped after.
//! - **Through the end**: nothing in victory, defeat or death touches it,
//!   so it plays on through the end sequence and stops when the mission
//!   closes (`0x1000FD09`).
//!
//! What is this project's (the mission-music ADR): **which recording** a
//! track number plays — Enhanced the owner's remade set, remade track NN for
//! CD track NN+1, looped seamlessly; Classic the player's own copy of the
//! originals, with the original's gap — and the level, which is the
//! client's music level (`sound_settings`), the original's *Audio Ctrl*
//! Music slider (`[0x1008B8A4]`, zero is off).
//!
//! **The roll** (wave 5, M10; ADR 0030's amendment): under the seamless
//! loop, a remade track that plays to its end rolls on into a follower the
//! owner's pairing list ([`super::pairing`]) allows, chosen by the music's
//! own generator, and the follower chains on by its own line. A track the
//! list gives no line loops as above, so the list shipped empty changes
//! nothing; `MERCS_MUSIC_ROLL=off` switches it off. The disc loop (Classic's)
//! never rolls: the original plays the same track again.

use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use mercs_assets::mission_music::Selection;
use mercs_audio::music::MusicQueue;
use mercs_campaign::ruleset::{MusicLoop, Presentation, Soundtrack};

use super::Library;
use super::beds::Number;
use super::decode::Decode;
use super::originals::{self, Collection};
use super::pairing::{self, Chooser, Pairing};

/// `MERCS_SOUNDTRACK`: `remade` (or `enhanced`) or `originals` (or
/// `original`, `classic`), over the career's.
pub const SOUNDTRACK_LEVER: &str = "MERCS_SOUNDTRACK";
/// `MERCS_MUSIC_LOOP`: `seamless` (or `enhanced`) or `disc` (or `gap`,
/// `classic`), over the career's.
pub const LOOP_LEVER: &str = "MERCS_MUSIC_LOOP";
/// `MERCS_MISSION_MUSIC`: where the remade set is, over `assets/soundtrack`.
pub const REMADE_LEVER: &str = "MERCS_MISSION_MUSIC";
/// `MERCS_MUSIC_DUMP=<file>`: the mission music's output, as the device was
/// handed it, raw little-endian `f32` at the device's rate and channels.
/// An instrument, as `MERCS_AUDIO_DUMP` is for the mission's sounds.
pub const DUMP_LEVER: &str = "MERCS_MUSIC_DUMP";
/// `MERCS_MUSIC_TAIL=<seconds>`: every track the mission plays starts that
/// many seconds before its end, at go-live, at each loop and at each roll.
/// An instrument, so a track's end and what follows it can be heard (and
/// dumped) in seconds rather than minutes.
pub const TAIL_LEVER: &str = "MERCS_MUSIC_TAIL";

/// The original's CD poll: every `0x16A` = 362 ticks (`0x1000FB6D`), at the
/// project's measured 181 Hz.
pub const POLL_SECONDS: f32 = 362.0 / 181.0;

/// Frames decoded per pass, and kept ahead of the device: a tenth of a
/// second, and two seconds at 48 kHz. The shell's beds keep half a second,
/// and that ran dry once in a stand-in flight's first seconds (a 0.27 s
/// hold of one sample in the music's dump, 1.7 s after go-live). The level,
/// the fade and the hold all act on the output side, so a longer queue
/// delays none of them.
const CHUNK: usize = 4_800;
const AHEAD: usize = 96_000;

/// The track comes in at once, as the CD's play does; the few milliseconds
/// keep its first sample from clicking. A change of level is heard quickly.
const START_SECONDS: f32 = 0.03;
const LEVEL_SECONDS: f32 = 0.15;
/// The mission closing: out quickly, not cut.
const CLOSE_SECONDS: f32 = 0.08;

#[must_use]
pub fn lever_soundtrack(value: &str) -> Option<Soundtrack> {
    match value.trim().to_ascii_lowercase().as_str() {
        "remade" | "enhanced" => Some(Soundtrack::Remade),
        "originals" | "original" | "classic" => Some(Soundtrack::Originals),
        _ => None,
    }
}

#[must_use]
pub fn lever_loop(value: &str) -> Option<MusicLoop> {
    match value.trim().to_ascii_lowercase().as_str() {
        "seamless" | "enhanced" => Some(MusicLoop::Seamless),
        "disc" | "gap" | "classic" => Some(MusicLoop::Disc),
        _ => None,
    }
}

/// **The remade track for a CD track**: NN for NN+1, the owner's rule
/// ("Scalpel is CD TRACK 2, Snake City is CD TRACK 3, etc."); none for the
/// data track or past the disc's last.
#[must_use]
pub fn remade_number(cd: u8) -> Option<Number> {
    (originals::FIRST_CD_TRACK..=originals::LAST_CD_TRACK)
        .contains(&cd)
        .then(|| cd - 1)
}

/// The remade set: `MERCS_MISSION_MUSIC` ([`REMADE_LEVER`]), else
/// `soundtrack` beside the exe, else the repository's own
/// (`crate::bundled`, B15).
#[must_use]
pub fn remade_library() -> Library {
    Library::at(
        &crate::bundled::SOUNDTRACK
            .root_with(std::env::var_os(REMADE_LEVER))
            .0,
    )
}

/// What a mission will play, decided once when it is built.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A remade track, by its number and title.
    Remade {
        number: Number,
        title: String,
        library: PathBuf,
    },
    /// A file of the player's collection.
    Original { path: PathBuf, title: String },
    /// Nothing, and why.
    Silent(String),
}

/// The mission's music, as decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub scene: String,
    pub selection: Selection,
    pub source: Source,
    pub music_loop: MusicLoop,
    pub soundtrack: Soundtrack,
    /// Why the source is not what the soundtrack asked for, where it is not:
    /// Classic with no folder plays the remade set, and says so.
    pub note: Option<String>,
    /// The owner's pairing list (M10), read by [`Plan::with_pairing`] where
    /// the plan could roll; empty otherwise, and as shipped.
    pub pairing: Pairing,
}

impl Plan {
    /// **Decide**: the scene's track (the recovered rule), then the
    /// recording the soundtrack names.
    #[must_use]
    pub fn decide(
        scene: &str,
        selection: Selection,
        presentation: &Presentation,
        remade: &Library,
        originals: Option<&Collection>,
    ) -> Self {
        let mut plan = Self {
            scene: scene.to_string(),
            selection: selection.clone(),
            source: Source::Silent(String::new()),
            music_loop: presentation.music_loop,
            soundtrack: presentation.soundtrack,
            note: None,
            pairing: Pairing::default(),
        };
        let Some(cd) = selection.track() else {
            plan.source = Source::Silent(selection.describe());
            return plan;
        };
        let remade_source = |why: &str| match remade_number(cd) {
            Some(number) => match remade.title(number) {
                Some(title) => Source::Remade {
                    number,
                    title: title.to_string(),
                    library: remade.root().to_path_buf(),
                },
                None => Source::Silent(format!(
                    "remade track {number:02} is not in {}{why}",
                    remade.root().display()
                )),
            },
            None => Source::Silent(format!("CD track {cd} is not on the disc{why}")),
        };
        match presentation.soundtrack {
            Soundtrack::Remade => plan.source = remade_source(""),
            Soundtrack::Originals => match originals {
                None => {
                    plan.note = Some(
                        "no original soundtrack folder is set (Options, Presentation, Music; or MERCS_ORIGINAL_MUSIC), so the remade set plays".to_string(),
                    );
                    plan.source = remade_source("");
                }
                Some(collection) => match collection.for_cd(cd) {
                    Some(found) => {
                        plan.source = Source::Original {
                            path: found.path.clone(),
                            title: found.title.clone(),
                        };
                    }
                    None => {
                        plan.note = Some(format!(
                            "the original soundtrack has no CD track {cd} it can stand by ({}), so the remade set plays",
                            collection.summary()
                        ));
                        plan.source = remade_source("");
                    }
                },
            },
        }
        plan
    }

    /// The log's line: the scene, the track, the recording, the loop.
    #[must_use]
    pub fn describe(&self) -> String {
        let recording = match &self.source {
            Source::Remade { number, title, .. } => format!("remade {number:02} {title}"),
            Source::Original { path, title } => format!(
                "the original \"{title}\" ({})",
                path.file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            ),
            Source::Silent(why) => return format!("music: {} {}", self.scene, why),
        };
        let looped = match self.music_loop {
            MusicLoop::Seamless => "looped seamlessly",
            MusicLoop::Disc => "looped as the disc (to its end, then the next 2 s poll)",
        };
        let mut line = format!(
            "music: {} {}: {recording}, {looped}",
            self.scene,
            self.selection.describe()
        );
        if let Some(note) = &self.note {
            line.push_str("; ");
            line.push_str(note);
        }
        if self.rolls() {
            line.push_str(&format!(
                "; rolls on by the pairing list ({} tracks listed)",
                self.pairing.tracks()
            ));
        }
        line
    }

    /// True when there is something to play.
    #[must_use]
    pub fn audible(&self) -> bool {
        !matches!(self.source, Source::Silent(_))
    }

    /// **Whether this plan can roll at all**: the seamless loop (the disc
    /// loop is the original's, the same track again) and a remade track
    /// (the list names the remade set's numbers).
    #[must_use]
    pub fn may_roll(&self) -> bool {
        self.music_loop == MusicLoop::Seamless && matches!(self.source, Source::Remade { .. })
    }

    /// True when the track may roll into another: it may, and the list
    /// names followers for some track.
    #[must_use]
    pub fn rolls(&self) -> bool {
        self.may_roll() && !self.pairing.is_empty()
    }

    /// **Read the pairing list** where the plan may roll and
    /// `MERCS_MUSIC_ROLL` leaves it on: the file `MERCS_MUSIC_PAIRING`
    /// names, else `pairing.txt` beside the remade set. Each read says on
    /// the log what it found; a missing or malformed list is empty.
    #[must_use]
    pub fn with_pairing(mut self) -> Self {
        let Source::Remade { library, .. } = &self.source else {
            return self;
        };
        if !self.may_roll() {
            return self;
        }
        if !pairing::roll_on() {
            println!("music: the roll is off ({})", pairing::ROLL_LEVER);
            return self;
        }
        let path = pairing::list_path(library);
        let (list, line) = Pairing::read(&path);
        println!("{line}");
        let missing = list.missing(&Library::at(library).numbers());
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|n| format!("{n:02}")).collect();
            println!(
                "music: the pairing list names {} not in {}, never chosen",
                names.join(" "),
                library.display()
            );
        }
        self.pairing = list;
        self
    }

    /// The plan for a built mission: the scene root's `MUSI` through the
    /// archive's `MUS` group, and the career's presentation.
    #[must_use]
    pub fn for_mission(
        archive: &[u8],
        scene: &str,
        closure: &[(String, Vec<u8>)],
        presentation: &Presentation,
    ) -> Self {
        let root = closure
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(scene))
            .or_else(|| closure.first());
        let selection = root.map_or(Selection::NoMusic, |(_, bytes)| {
            mercs_assets::mission_music::selection(archive, bytes)
        });
        let originals = if presentation.soundtrack == Soundtrack::Originals {
            crate::sound_settings::original_music().map(|dir| originals::scan(&dir))
        } else {
            None
        };
        if let Some(collection) = &originals {
            println!("music: original soundtrack {}", collection.summary());
            for refusal in &collection.refusals {
                println!("music: original soundtrack refused {refusal}");
            }
        }
        Self::decide(
            scene,
            selection,
            presentation,
            &remade_library(),
            originals.as_ref(),
        )
        .with_pairing()
    }

    fn open(&self) -> Result<Box<dyn Decode>, String> {
        match &self.source {
            Source::Remade {
                number, library, ..
            } => {
                let track = Library::at(library).open(*number)?;
                Ok(Box::new(track))
            }
            Source::Original { path, .. } => originals::open(path),
            Source::Silent(why) => Err(why.clone()),
        }
    }
}

/// What the transport is to do this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Nothing,
    /// The mission went live: play from the top.
    Start,
    /// A disc loop's poll found the track ended: play it again.
    Restart,
}

/// Where the track is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Before the mission goes live, or while the level is zero then.
    Waiting,
    Playing,
    /// Played to its end, waiting for the poll (a disc loop).
    Ended,
}

/// What a frame tells the transport.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    /// The mission has gone live.
    pub live: bool,
    /// The menu, the pause key or a lost focus holds the mission.
    pub held: bool,
    /// The music level is above zero.
    pub on: bool,
    /// The track has played out to its last frame.
    pub ended: bool,
    /// Real seconds since the last frame.
    pub seconds: f32,
}

/// **The original's CD transport**, as a state machine with no device:
/// started once at go-live, and under the disc loop restarted at the first
/// poll after its end, the poll's clock running only while not held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    state: State,
    music_loop: MusicLoop,
    /// Seconds since the last poll, counted while playing and not held.
    poll: f32,
}

impl Transport {
    #[must_use]
    pub fn new(music_loop: MusicLoop) -> Self {
        Self {
            state: State::Waiting,
            music_loop,
            poll: 0.0,
        }
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    pub fn step(&mut self, input: Input) -> Order {
        match self.state {
            // The original starts nothing at a level of zero; raising it
            // starts the track (`0x1000F6D0`).
            State::Waiting => {
                if input.live && input.on {
                    self.state = State::Playing;
                    self.poll = 0.0;
                    return Order::Start;
                }
                Order::Nothing
            }
            State::Playing | State::Ended => {
                if input.held {
                    return Order::Nothing;
                }
                self.poll += input.seconds.max(0.0);
                if self.music_loop == MusicLoop::Seamless {
                    // The player runs the end into the start; nothing waits.
                    return Order::Nothing;
                }
                if self.state == State::Playing && input.ended {
                    self.state = State::Ended;
                }
                if self.poll >= POLL_SECONDS {
                    self.poll -= POLL_SECONDS * (self.poll / POLL_SECONDS).floor();
                    if self.state == State::Ended {
                        self.state = State::Playing;
                        return Order::Restart;
                    }
                }
                Order::Nothing
            }
        }
    }
}

/// What opens a follower: its decoder and its title.
type Opener = Box<dyn FnMut(Number) -> Result<(Box<dyn Decode>, String), String>>;

/// **The roll's state** (M10): the list, the music's own generator, the
/// track playing now, and what opens the next.
struct Roller {
    pairing: Pairing,
    chooser: Chooser,
    playing: Number,
    title: String,
    /// The numbers the remade set holds: a follower it lacks is never
    /// chosen.
    present: Vec<Number>,
    /// Followers that would not open, never chosen again this mission.
    refused: Vec<Number>,
    open: Opener,
    /// Every track played, in order, the first included.
    history: Vec<Number>,
}

impl Roller {
    /// For a plan that rolls: the remade set's folder, and the seed said.
    fn for_plan(plan: &Plan) -> Option<Self> {
        let Source::Remade {
            number,
            title,
            library,
        } = &plan.source
        else {
            return None;
        };
        let library = Library::at(library);
        let (chooser, from) = Chooser::from_env();
        println!(
            "music: the roll's seed is {} (from {from}; {} to hear these rolls again)",
            chooser.seed(),
            pairing::SEED_LEVER
        );
        Some(Self {
            pairing: plan.pairing.clone(),
            chooser,
            playing: *number,
            title: title.clone(),
            present: library.numbers(),
            refused: Vec::new(),
            history: vec![*number],
            open: Box::new(move |n| {
                let track = library.open(n)?;
                let title = library.title(n).unwrap_or("?").to_string();
                Ok((Box::new(track) as Box<dyn Decode>, title))
            }),
        })
    }

    /// **The follower** of the track that ended, opened; none where the
    /// list allows none that opens, and the track then loops as before.
    fn next(&mut self) -> Option<(Number, Box<dyn Decode>)> {
        loop {
            let (present, refused) = (&self.present, &self.refused);
            let next = self.pairing.next(
                self.playing,
                |n| present.contains(&n) && !refused.contains(&n),
                &mut self.chooser,
            )?;
            match (self.open)(next) {
                Ok((decoder, title)) => {
                    self.playing = next;
                    self.title = title;
                    self.history.push(next);
                    return Some((next, decoder));
                }
                Err(why) => {
                    eprintln!("music: the follower {next:02} will not play: {why}");
                    self.refused.push(next);
                }
            }
        }
    }
}

/// Skip a fresh track on to `tail` seconds before its end ([`TAIL_LEVER`]).
fn to_tail(decoder: &mut dyn Decode, tail: f32) -> Result<(), String> {
    let rate = f64::from(decoder.rate());
    let total = (decoder.seconds() * rate).max(0.0) as usize;
    let keep = (f64::from(tail.max(0.0)) * rate) as usize;
    let mut skip = total.saturating_sub(keep);
    let mut scratch = Vec::with_capacity(CHUNK);
    while skip > 0 && !decoder.finished() {
        scratch.clear();
        let got = decoder.fill(&mut scratch, skip.min(CHUNK))?;
        if got == 0 {
            break;
        }
        skip -= got;
    }
    Ok(())
}

/// Back to the first frame, or with [`TAIL_LEVER`] to its tail.
fn rewind(decoder: &mut dyn Decode, tail: Option<f32>) -> Result<(), String> {
    decoder.rewind()?;
    match tail {
        Some(tail) => to_tail(decoder, tail),
        None => Ok(()),
    }
}

/// Frames in a follower's fade in, at `rate`.
fn ramp_frames(rate: u32) -> usize {
    (START_SECONDS * rate as f32).round() as usize
}

/// **The player**: the plan, its own output stream, and the transport.
pub struct MissionMusic {
    plan: Plan,
    queue: Arc<Mutex<MusicQueue>>,
    _stream: Option<cpal::Stream>,
    /// There is a device to play to.
    output: bool,
    failed: Arc<AtomicBool>,
    decoder: Option<Box<dyn Decode>>,
    transport: Transport,
    /// The decoder has handed out its last frame (a disc loop's wait).
    decoded_out: bool,
    level: f32,
    held: bool,
    refused: Option<String>,
    dump: Option<std::io::BufWriter<std::fs::File>>,
    restarts: u32,
    /// Frames of the client's on which the queue had run dry mid-track:
    /// the frame thread fell further behind than the queue holds.
    dry: u32,
    /// The queue's starvation count when the track started: what the
    /// device asked for before go-live is not an underrun.
    starved_at_start: u64,
    /// The roll (M10), where the plan rolls; `None` is the loop as before.
    roll: Option<Roller>,
    /// Frames of a follower's opening already brought in, while its fade
    /// is under way ([`MissionMusic::ramp_in`]).
    ramp: Option<usize>,
    /// [`TAIL_LEVER`]: each track from this many seconds before its end.
    tail: Option<f32>,
}

impl MissionMusic {
    /// Open the device for a plan with something to play, unless
    /// `MERCS_MUSIC=off`. A machine with no output device is silence.
    #[must_use]
    pub fn new(plan: Plan) -> Self {
        let enabled = !matches!(
            std::env::var("MERCS_MUSIC").as_deref(),
            Ok("off" | "0" | "none")
        );
        let queue = Arc::new(Mutex::new(MusicQueue::new()));
        let failed = Arc::new(AtomicBool::new(false));
        let stream = if enabled && plan.audible() {
            super::open_stream(&queue, &failed)
        } else {
            None
        };
        let dump = std::env::var_os(DUMP_LEVER).and_then(|path| {
            let file = std::fs::File::create(Path::new(&path)).ok()?;
            if let Ok(mut q) = queue.lock() {
                q.capture();
            }
            Some(std::io::BufWriter::new(file))
        });
        if !enabled {
            println!("music: off (MERCS_MUSIC)");
        } else if plan.audible() && stream.is_none() {
            println!("music: no output device, so the mission is silent");
        }
        let roll = if stream.is_some() && plan.rolls() {
            Roller::for_plan(&plan)
        } else {
            None
        };
        let tail = std::env::var(TAIL_LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|t| t.is_finite() && *t > 0.0);
        if let Some(tail) = tail {
            println!("music: each track from {tail:.1} s before its end ({TAIL_LEVER})");
        }
        Self {
            transport: Transport::new(plan.music_loop),
            roll,
            ramp: None,
            tail,
            plan,
            queue,
            output: stream.is_some(),
            _stream: stream,
            failed,
            decoder: None,
            decoded_out: false,
            level: 0.0,
            held: false,
            refused: None,
            dump,
            restarts: 0,
            dry: 0,
            starved_at_start: 0,
        }
    }

    /// [`TAIL_LEVER`]'s tail where the lever is unset (`--selftest-music`).
    #[must_use]
    pub fn with_default_tail(mut self, seconds: f32) -> Self {
        if self.tail.is_none() {
            println!("music: each track from {seconds:.1} s before its end (the self-test's)");
            self.tail = Some(seconds);
        }
        self
    }

    /// The player with no output device, playing all the same: its queue
    /// fills and nothing empties it.
    #[cfg(test)]
    #[must_use]
    pub fn deviceless(plan: Plan) -> Self {
        let mut music = Self::new(Plan {
            source: Source::Silent("no device".to_string()),
            ..plan.clone()
        });
        music.plan = plan;
        music.output = true;
        music
    }

    #[cfg(test)]
    #[must_use]
    pub fn state(&self) -> State {
        self.transport.state()
    }

    /// Frames decoded and waiting for the device.
    #[cfg(test)]
    #[must_use]
    pub fn queued(&self) -> usize {
        self.queue.lock().map_or(0, |q| q.queued())
    }

    fn available(&self) -> bool {
        self.output && !self.failed.load(Ordering::Relaxed) && self.refused.is_none()
    }

    /// **Once a frame**: whether the mission is live, whether it is held,
    /// and the frame's real seconds.
    pub fn update(&mut self, live: bool, held: bool, seconds: f32) {
        if !self.available() {
            return;
        }
        let level = crate::sound_settings::music_gain();
        let queued = self.queue.lock().map_or(0, |q| q.queued());
        // **Run dry mid-track**: the frame thread fell further behind than
        // the queue holds, and the output held its last frame. Counted and
        // said, as an underrun is audible.
        if self.transport.state() == State::Playing
            && !held
            && !self.decoded_out
            && self.decoder.is_some()
            && queued <= 1
        {
            self.dry += 1;
            if self.dry <= 3 {
                println!(
                    "music: the queue ran dry mid-track ({}), the frame {seconds:.2} s after the last",
                    self.dry
                );
            }
        }
        let order = self.transport.step(Input {
            live,
            held,
            on: level > 0.0,
            ended: self.decoded_out && queued <= 1,
            seconds,
        });
        match order {
            Order::Nothing => {}
            Order::Start => self.start(level),
            Order::Restart => self.restart(),
        }
        if held != self.held {
            self.held = held;
            if let Ok(mut queue) = self.queue.lock() {
                queue.set_held(held);
            }
            if self.transport.state() != State::Waiting {
                println!(
                    "music: {}",
                    if held {
                        "held with the mission"
                    } else {
                        "resumed where it was held"
                    }
                );
            }
        }
        if (level - self.level).abs() > 1e-4 && self.transport.state() != State::Waiting {
            self.level = level;
            if let Ok(mut queue) = self.queue.lock() {
                queue.fade_to(level, LEVEL_SECONDS);
            }
        }
        if !held {
            self.feed();
        }
        self.write_dump();
    }

    fn start(&mut self, level: f32) {
        match self.plan.open().and_then(|mut decoder| {
            if let Some(tail) = self.tail {
                to_tail(decoder.as_mut(), tail)?;
            }
            Ok(decoder)
        }) {
            Ok(decoder) => {
                if let Ok(mut queue) = self.queue.lock() {
                    queue.clear();
                    queue.set_rate(decoder.rate());
                    queue.fade_to(level, START_SECONDS);
                    self.starved_at_start = queue.starved();
                }
                self.level = level;
                println!(
                    "music: started at go-live, {} ({:.0} s at {} Hz), level {level:.2}",
                    self.plan.describe(),
                    decoder.seconds(),
                    decoder.rate()
                );
                self.decoder = Some(decoder);
                self.decoded_out = false;
            }
            Err(why) => self.refuse(why),
        }
    }

    fn restart(&mut self) {
        let Some(decoder) = self.decoder.as_mut() else {
            return;
        };
        if let Err(why) = rewind(decoder.as_mut(), self.tail) {
            self.refuse(why);
            return;
        }
        self.decoded_out = false;
        self.restarts += 1;
        if self.restarts <= 3 {
            println!(
                "music: the disc's poll restarts the track ({})",
                self.restarts
            );
        }
    }

    fn refuse(&mut self, why: String) {
        eprintln!("music: the mission's track will not play: {why}");
        self.refused = Some(why);
        self.decoder = None;
    }

    /// Keep the queue ahead of the device. A seamless loop rewinds the
    /// moment the decoder runs out, so the end runs into the start, unless
    /// the pairing list rolls the track on into a follower (M10); a disc
    /// loop stops decoding and lets the transport's poll restart it.
    fn feed(&mut self) {
        for _ in 0..24 {
            let ahead = self.queue.lock().map_or(AHEAD, |q| q.queued());
            if ahead >= AHEAD || self.decoded_out {
                return;
            }
            let Some(decoder) = self.decoder.as_mut() else {
                return;
            };
            let mut frames = Vec::with_capacity(CHUNK);
            if let Err(why) = decoder.fill(&mut frames, CHUNK) {
                self.refuse(why);
                return;
            }
            let finished = decoder.finished();
            let rate = decoder.rate();
            if finished && self.plan.music_loop == MusicLoop::Disc {
                // The queue holds its last frame while the disc loop waits
                // for its poll, so that frame is silence: the CD's stop is
                // quiet, not the track's last sample held as a level.
                frames.push([0.0, 0.0]);
            }
            self.ramp_in(&mut frames, rate);
            if let Ok(mut queue) = self.queue.lock() {
                queue.push(&frames);
            }
            if finished {
                match self.plan.music_loop {
                    MusicLoop::Seamless => {
                        if self.roll_on() {
                            continue;
                        }
                        let Some(decoder) = self.decoder.as_mut() else {
                            return;
                        };
                        if let Err(why) = rewind(decoder.as_mut(), self.tail) {
                            self.refuse(why);
                            return;
                        }
                        self.restarts += 1;
                        if self.restarts <= 3 {
                            println!("music: looped seamlessly ({})", self.restarts);
                        }
                    }
                    MusicLoop::Disc => self.decoded_out = true,
                }
            }
        }
    }

    /// **The roll**: where the list names a follower for the track that
    /// ended, open it and play on from its first frame, faded in over the
    /// start's 0.03 s as a track comes in at go-live. False where it names
    /// none, and the track loops as before.
    fn roll_on(&mut self) -> bool {
        let Some(roller) = self.roll.as_mut() else {
            return false;
        };
        let (from, from_title) = (roller.playing, roller.title.clone());
        let Some((number, mut decoder)) = roller.next() else {
            return false;
        };
        let title = roller.title.clone();
        let rolls = roller.history.len() - 1;
        if let Some(tail) = self.tail
            && let Err(why) = to_tail(decoder.as_mut(), tail)
        {
            self.refuse(why);
            return true;
        }
        println!(
            "music: rolled from remade {from:02} {from_title} into remade {number:02} {title} ({:.0} s), by the pairing list (roll {rolls})",
            decoder.seconds()
        );
        self.decoder = Some(decoder);
        self.ramp = Some(0);
        true
    }

    /// **A follower's fade in**, written into its first frames as they are
    /// queued: the queue's own ramp acts on what is heard now, up to two
    /// seconds before the join, so it cannot place a fade at the join. The
    /// same linear 0.03 s ([`START_SECONDS`]) a track takes at go-live.
    fn ramp_in(&mut self, frames: &mut [[f32; 2]], rate: u32) {
        let Some(done) = self.ramp else {
            return;
        };
        let total = ramp_frames(rate);
        for (i, frame) in frames.iter_mut().enumerate() {
            let at = done + i;
            if at >= total {
                break;
            }
            let gain = at as f32 / total as f32;
            frame[0] *= gain;
            frame[1] *= gain;
        }
        let done = done + frames.len();
        self.ramp = (done < total).then_some(done);
    }

    fn write_dump(&mut self) {
        let Some(dump) = self.dump.as_mut() else {
            return;
        };
        let samples = self
            .queue
            .lock()
            .map(|mut q| q.take_capture())
            .unwrap_or_default();
        use std::io::Write;
        for sample in samples {
            let _ = dump.write_all(&sample.to_le_bytes());
        }
    }

    /// For the log at the mission's end.
    #[must_use]
    pub fn describe(&self) -> String {
        if let Some(why) = &self.refused {
            return format!("music: refused ({why})");
        }
        let (played, starved, rate) = self
            .queue
            .lock()
            .map_or((0, 0, 0), |q| (q.played(), q.starved(), q.rate()));
        let mut line = format!(
            "music: {:?}, {} frames heard at {} Hz, {} loops, {} frames starved since it started, dry on {} client frames",
            self.transport.state(),
            played,
            rate,
            self.restarts,
            starved.saturating_sub(self.starved_at_start),
            self.dry
        );
        if let Some(roller) = &self.roll {
            let order: Vec<String> = roller.history.iter().map(|n| format!("{n:02}")).collect();
            line.push_str(&format!(
                ", {} rolls by the pairing list ({})",
                roller.history.len() - 1,
                order.join(" -> ")
            ));
        }
        line
    }
}

impl Drop for MissionMusic {
    /// **The mission closes and the track stops** (`0x1000FD09`): faded out
    /// over a few tens of milliseconds so it is not cut with a click.
    fn drop(&mut self) {
        if !self.available() || self.transport.state() == State::Waiting {
            return;
        }
        if let Ok(mut queue) = self.queue.lock() {
            queue.fade_to(0.0, CLOSE_SECONDS);
        }
        std::thread::sleep(std::time::Duration::from_secs_f32(CLOSE_SECONDS + 0.02));
        self.write_dump();
        println!("{}", self.describe());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mercs_assets::mission_music::Selection;

    fn track(cd: u8) -> Selection {
        Selection::Track {
            track: cd,
            name: format!("TRACK{cd}"),
            second: 0,
        }
    }

    fn remade() -> Library {
        remade_library()
    }

    #[test]
    fn remade_track_nn_plays_for_cd_track_nn_plus_one() {
        assert_eq!(remade_number(1), None, "the data track");
        assert_eq!(remade_number(2), Some(1), "Scalpel");
        assert_eq!(remade_number(9), Some(8));
        assert_eq!(remade_number(22), Some(21), "Opening Cinematic");
        assert_eq!(remade_number(23), None);
        assert_eq!(remade_number(0), None);
    }

    #[test]
    fn the_levers_take_both_spellings_of_each() {
        assert_eq!(lever_soundtrack("Remade"), Some(Soundtrack::Remade));
        assert_eq!(lever_soundtrack("classic"), Some(Soundtrack::Originals));
        assert_eq!(lever_soundtrack("x"), None);
        assert_eq!(lever_loop("gap"), Some(MusicLoop::Disc));
        assert_eq!(lever_loop("enhanced"), Some(MusicLoop::Seamless));
        assert_eq!(lever_loop(""), None);
    }

    /// The committed set holds all 21, numbered 01 to 21: what makes every
    /// CD track 2 to 22 a remade one.
    #[test]
    fn the_committed_remade_set_holds_all_twenty_one() {
        assert_eq!(remade().numbers(), (1..=21).collect::<Vec<Number>>());
        assert_eq!(remade().title(1), Some("Scalpel"));
        assert_eq!(remade().title(21), Some("Opening Cinematic"));
    }

    /// **Each preset's recording**, from the same recovered track: Enhanced
    /// the remade set; Classic the player's originals, the remade set where
    /// no folder is set (and said); training silent in both.
    #[test]
    fn each_preset_plays_its_recording_of_the_scene_s_track() {
        let library = remade();
        let enhanced = Plan::decide(
            "sig2scn1",
            track(9),
            &Presentation::ENHANCED,
            &library,
            None,
        );
        assert!(matches!(
            &enhanced.source,
            Source::Remade { number: 8, title, .. } if title == "Glittering Gold"
        ));
        assert_eq!(enhanced.music_loop, MusicLoop::Seamless);
        assert!(enhanced.note.is_none());
        assert!(
            enhanced
                .describe()
                .contains("CD track 9: remade 08 Glittering Gold")
        );

        let classic = Plan::decide("sig2scn1", track(9), &Presentation::CLASSIC, &library, None);
        assert!(matches!(classic.source, Source::Remade { number: 8, .. }));
        assert_eq!(classic.music_loop, MusicLoop::Disc);
        assert!(
            classic
                .note
                .as_deref()
                .is_some_and(|n| n.contains("no original"))
        );

        let files = (1..=21u32)
            .map(|n| originals::Found {
                path: PathBuf::from(format!("{n:02} Original.ogg")),
                title: format!("Original {n}"),
                tag: Some(n),
                leading: Some(n),
                named: None,
            })
            .collect();
        let collection = originals::order(Path::new("originals"), files);
        let classic = Plan::decide(
            "sig2scn1",
            track(9),
            &Presentation::CLASSIC,
            &library,
            Some(&collection),
        );
        assert_eq!(
            classic.source,
            Source::Original {
                path: PathBuf::from("08 Original.ogg"),
                title: "Original 8".to_string()
            }
        );

        for presentation in [Presentation::CLASSIC, Presentation::ENHANCED] {
            let training = Plan::decide(
                "tra1scn1",
                Selection::NoMusic,
                &presentation,
                &library,
                None,
            );
            assert!(!training.audible());
            let zero = Plan::decide(
                "x",
                Selection::TrackZero {
                    name: "TRACK0".into(),
                },
                &presentation,
                &library,
                None,
            );
            assert!(!zero.audible());
        }
    }

    fn frame(live: bool, held: bool, ended: bool, seconds: f32) -> Input {
        Input {
            live,
            held,
            on: true,
            ended,
            seconds,
        }
    }

    /// **Once, at go-live**, and not before; a level of zero starts nothing
    /// until it is raised.
    #[test]
    fn the_track_starts_once_when_the_mission_goes_live() {
        let mut transport = Transport::new(MusicLoop::Seamless);
        assert_eq!(
            transport.step(frame(false, false, false, 0.1)),
            Order::Nothing
        );
        assert_eq!(transport.step(frame(true, false, false, 0.1)), Order::Start);
        for _ in 0..1000 {
            assert_eq!(
                transport.step(frame(true, false, false, 0.1)),
                Order::Nothing
            );
        }
        let mut quiet = Transport::new(MusicLoop::Disc);
        let off = Input {
            on: false,
            ..frame(true, false, false, 0.1)
        };
        assert_eq!(quiet.step(off), Order::Nothing);
        assert_eq!(quiet.state(), State::Waiting);
        assert_eq!(quiet.step(frame(true, false, false, 0.1)), Order::Start);
    }

    /// **The disc loop**: the track plays out, and the next two-second poll
    /// restarts it, counted from go-live; never sooner, never later.
    #[test]
    fn a_disc_loop_restarts_at_the_first_poll_after_the_end() {
        let mut transport = Transport::new(MusicLoop::Disc);
        assert_eq!(transport.step(frame(true, false, false, 0.0)), Order::Start);
        // 0.5 s of frames, then the track ends at 0.5 s; the poll is at 2 s.
        let mut t = 0.0;
        let mut restarted_at = None;
        for i in 0..400 {
            let ended = t >= 0.5;
            if transport.step(frame(true, false, ended, 0.01)) == Order::Restart {
                restarted_at = Some(t);
                break;
            }
            t += 0.01;
            assert!(i < 399, "never restarted");
        }
        let at = restarted_at.expect("restarted");
        assert!(
            (at - (POLL_SECONDS - 0.01)).abs() < 0.02,
            "restarted at {at}"
        );
        assert_eq!(transport.state(), State::Playing);
    }

    /// **Held, the poll stops**: a track that ended just before the menu
    /// opened restarts only once the mission is let go and the poll comes.
    #[test]
    fn a_held_mission_holds_the_poll() {
        let mut transport = Transport::new(MusicLoop::Disc);
        transport.step(frame(true, false, false, 0.0));
        transport.step(frame(true, false, true, 1.5));
        for _ in 0..100 {
            assert_eq!(transport.step(frame(true, true, true, 1.0)), Order::Nothing);
        }
        assert_eq!(
            transport.step(frame(true, false, true, 0.4)),
            Order::Nothing
        );
        assert_eq!(
            transport.step(frame(true, false, true, 0.2)),
            Order::Restart
        );
    }

    /// A seamless loop never waits for a poll: the player rewinds as the
    /// decoder runs out.
    #[test]
    fn a_seamless_loop_never_asks_for_a_restart() {
        let mut transport = Transport::new(MusicLoop::Seamless);
        transport.step(frame(true, false, false, 0.0));
        for _ in 0..100 {
            assert_eq!(
                transport.step(frame(true, false, true, 0.5)),
                Order::Nothing
            );
        }
    }

    /// A track for the feeder's tests: `frames` frames of one level, its
    /// number over a hundred, so the queue says which track it holds.
    struct Tone {
        value: f32,
        frames: usize,
        at: usize,
    }

    impl Decode for Tone {
        fn rate(&self) -> u32 {
            mercs_audio::music::RATE
        }
        fn fill(&mut self, out: &mut Vec<[f32; 2]>, frames: usize) -> Result<usize, String> {
            let take = frames.min(self.frames - self.at);
            out.extend(std::iter::repeat_n([self.value, self.value], take));
            self.at += take;
            Ok(take)
        }
        fn finished(&self) -> bool {
            self.at >= self.frames
        }
        fn rewind(&mut self) -> Result<(), String> {
            self.at = 0;
            Ok(())
        }
        fn seconds(&self) -> f64 {
            self.frames as f64 / 48_000.0
        }
    }

    const TONE: usize = 10_000;

    fn tone(n: Number) -> Box<dyn Decode> {
        Box::new(Tone {
            value: f32::from(n) / 100.0,
            frames: TONE,
            at: 0,
        })
    }

    fn roller(list: &str, seed: u64, opens: impl Fn(Number) -> bool + 'static) -> Roller {
        Roller {
            pairing: Pairing::parse(list).expect("the test list reads"),
            chooser: Chooser::new(seed),
            playing: 8,
            title: "Tone 8".to_string(),
            present: (1..=21).collect(),
            refused: Vec::new(),
            history: vec![8],
            open: Box::new(move |n| {
                if opens(n) {
                    Ok((tone(n), format!("Tone {n}")))
                } else {
                    Err(format!("tone {n} is broken"))
                }
            }),
        }
    }

    /// The player with no device, playing tone 08 at full level, as the
    /// mission's track does once it has started.
    fn player(presentation: &Presentation, roll: Option<Roller>) -> MissionMusic {
        let plan = Plan::decide("sig2scn1", track(9), presentation, &remade(), None);
        let queue = Arc::new(Mutex::new(MusicQueue::new()));
        queue.lock().expect("queue").fade_to(1.0, 0.0);
        MissionMusic {
            transport: Transport::new(plan.music_loop),
            plan,
            queue,
            _stream: None,
            output: false,
            failed: Arc::new(AtomicBool::new(false)),
            decoder: Some(tone(8)),
            decoded_out: false,
            level: 1.0,
            held: false,
            refused: None,
            dump: None,
            restarts: 0,
            dry: 0,
            starved_at_start: 0,
            roll,
            ramp: None,
            tail: None,
        }
    }

    /// The feeder run until `frames` frames have been queued, drained as the
    /// device would at the queue's own rate: every frame, in order.
    fn heard(music: &mut MissionMusic, frames: usize) -> Vec<f32> {
        let mut out = Vec::new();
        while out.len() < frames {
            music.feed();
            if music.decoder.is_none() || music.decoded_out {
                break;
            }
            let mut queue = music.queue.lock().expect("queue");
            let n = queue.queued().saturating_sub(1);
            let mut buffer = vec![0.0; n * 2];
            queue.render(&mut buffer, 2, mercs_audio::music::RATE);
            out.extend(buffer.chunks(2).map(|f| f[0]));
        }
        out.truncate(frames);
        out
    }

    /// **The control: an empty list, or one with no line for the track,
    /// changes nothing.** The plan does not roll, and a player given a list
    /// that names other tracks queues exactly the frames the player with
    /// none does: the same track again and again.
    #[test]
    fn an_empty_list_or_no_line_changes_nothing() {
        let plan = Plan::decide(
            "sig2scn1",
            track(9),
            &Presentation::ENHANCED,
            &remade(),
            None,
        );
        assert!(plan.may_roll());
        assert!(!plan.rolls(), "the empty list rolls nothing");
        let with = Plan {
            pairing: Pairing::parse("08 -> 03").expect("reads"),
            ..plan.clone()
        };
        assert!(with.rolls());
        assert_eq!(
            with.describe(),
            format!(
                "{}; rolls on by the pairing list (1 tracks listed)",
                plan.describe()
            )
        );

        let mut alone = player(&Presentation::ENHANCED, None);
        let mut listed = player(
            &Presentation::ENHANCED,
            Some(roller("05 -> 06\n06 -> 05", 1, |_| true)),
        );
        let a = heard(&mut alone, 60_000);
        let b = heard(&mut listed, 60_000);
        assert_eq!(a.len(), 60_000);
        assert_eq!(a, b, "a list with no line for 08 queues what no list does");
        assert!(a.iter().all(|&s| s == 0.08), "08 again, unfaded");
        assert_eq!(alone.restarts, listed.restarts);
        assert!(alone.restarts >= 5);
        assert_eq!(listed.roll.as_ref().expect("roller").history, vec![8]);
    }

    /// **A filled list rolls, chains, and never picks a track it does not
    /// name**: every join is one the list allows (22, not in the set, never
    /// comes), every follower comes in over the start's 0.03 s from
    /// silence, and nothing is lost or doubled at a join.
    #[test]
    fn a_filled_list_rolls_and_chains_by_its_lines_only() {
        let list = "08 -> 03\n03 -> 08, 11, 22\n11 -> 03\n";
        let mut music = player(&Presentation::ENHANCED, Some(roller(list, 3, |_| true)));
        let frames = heard(&mut music, 40 * TONE);
        let history = music.roll.as_ref().expect("roller").history.clone();
        assert!(history.len() >= 40, "{} tracks", history.len());
        let pairing = Pairing::parse(list).expect("reads");
        for join in history.windows(2) {
            assert!(
                pairing.followers(join[0]).contains(&join[1]) && join[1] != 22,
                "{:02} -> {:02}",
                join[0],
                join[1]
            );
        }
        for n in [3, 8, 11] {
            assert!(history.contains(&n), "{n:02} never played: {history:?}");
        }
        assert_eq!(music.restarts, 0, "a track with followers never loops");
        let ramp = ramp_frames(mercs_audio::music::RATE);
        assert_eq!(ramp, 1_440);
        for (k, &number) in history.iter().enumerate().take(40) {
            let value = f32::from(number) / 100.0;
            let at = k * TONE;
            if k == 0 {
                assert_eq!(
                    frames[0], value,
                    "the first track comes in by the queue's fade"
                );
                continue;
            }
            assert_eq!(
                frames[at], 0.0,
                "track {k} ({number:02}) opens from silence"
            );
            let half = frames[at + ramp / 2];
            assert!((half - value / 2.0).abs() < 1e-4, "half way: {half}");
            assert_eq!(
                frames[at + ramp],
                value,
                "track {k} at its level after the fade"
            );
            assert_eq!(frames[at + TONE - 1], value, "track {k} plays to its end");
            assert_eq!(frames[at - 1], f32::from(history[k - 1]) / 100.0);
        }
    }

    /// A follower that will not open is never chosen again, and with none
    /// left the track loops as before.
    #[test]
    fn a_follower_that_will_not_open_is_passed_over() {
        let mut music = player(
            &Presentation::ENHANCED,
            Some(roller("08 -> 03, 11", 9, |n| n != 3)),
        );
        heard(&mut music, 10 * TONE);
        let state = music.roll.as_ref().expect("roller");
        assert_eq!(state.history, vec![8, 11], "11 has no line, so it loops");
        assert!(state.refused.len() <= 1);
        assert!(music.restarts >= 5);

        let mut broken = player(
            &Presentation::ENHANCED,
            Some(roller("08 -> 03", 9, |_| false)),
        );
        let frames = heard(&mut broken, 5 * TONE);
        assert!(frames.iter().all(|&s| s == 0.08), "08 loops, as before");
        assert_eq!(broken.roll.as_ref().expect("roller").refused, vec![3]);
    }

    /// **Classic's disc loop never rolls**: the original plays the same
    /// track again. The plan does not, and a player given a list anyway
    /// stops at the end for the poll, as before.
    #[test]
    fn the_disc_loop_never_rolls() {
        let plan = Plan {
            pairing: Pairing::parse("08 -> 03").expect("reads"),
            ..Plan::decide(
                "sig2scn1",
                track(9),
                &Presentation::CLASSIC,
                &remade(),
                None,
            )
        };
        assert!(!plan.may_roll() && !plan.rolls());
        let mut music = player(
            &Presentation::CLASSIC,
            Some(roller("08 -> 03", 1, |_| true)),
        );
        heard(&mut music, 3 * TONE);
        assert!(music.decoded_out, "waiting for the poll");
        assert_eq!(music.roll.as_ref().expect("roller").history, vec![8]);
    }

    /// The tail instrument starts a track that many seconds before its end.
    #[test]
    fn the_tail_starts_a_track_before_its_end() {
        let mut long = Tone {
            value: 0.5,
            frames: 48_000 * 10,
            at: 0,
        };
        to_tail(&mut long, 2.0).expect("skips");
        assert_eq!(long.frames - long.at, 96_000);
        let mut short = Tone {
            value: 0.5,
            frames: 1_000,
            at: 0,
        };
        to_tail(&mut short, 2.0).expect("skips");
        assert_eq!(short.at, 0, "shorter than its tail: from the top");
    }

    /// Every remade track opens and decodes to the length its container
    /// declares, through the seam the player uses.
    pub(crate) fn every_remade_track_decodes_to_its_declared_length() {
        let library = remade();
        for number in library.numbers() {
            let mut track: Box<dyn Decode> = Box::new(library.open(number).expect("opens"));
            let expected = (track.seconds() * 48_000.0).round() as usize;
            let mut produced = 0;
            let mut frames = Vec::new();
            while !track.finished() {
                frames.clear();
                let got = track.fill(&mut frames, CHUNK).expect("decodes");
                if got == 0 {
                    break;
                }
                produced += got;
            }
            assert_eq!(produced, expected, "remade {number:02}");
        }
    }
}
