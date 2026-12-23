//! The shell music.
//!
//! The original played CD audio tracks; this client plays the owner's own
//! eight, one bed per shell room, under [ADR 0030] and the divergence row
//! beside it. `MERCS_MUSIC=off` turns it off, `MERCS_MUSIC_VOLUME` sets the
//! level, and a missing or unreadable track is silence rather than a refusal
//! to start the game.
//!
//! The pieces, in the order the sound travels:
//!
//! - [`beds`] decides what should be playing, from the room and the
//!   situation. Pure, and the owner's assignment is readable there.
//! - [`Library`] finds the files on disk, by the number each filename opens
//!   with rather than by title.
//! - [`track::Track`] decodes one file as the output needs it, over
//!   [`opus`], which is the vendored libopus.
//! - `mercs_audio::music::MusicQueue` holds decoded frames, resamples to the
//!   device and carries the fade.
//!
//! A mission's track is [`mission`]'s, and [`pairing`] is the owner's list of
//! which remade track may follow which when one ends (M10).
//!
//! [ADR 0030]: ../../../../docs/decisions/0030-the-shell-music.md

pub mod beds;
pub mod decode;
pub mod mission;
pub mod opus;
pub mod originals;
pub mod pairing;
pub mod track;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mercs_audio::music::MusicQueue;

use beds::{Cue, Number, Situation};
use track::Track;

/// How long a bed takes to fade out and the next to fade in. The two run in
/// sequence rather than over each other: the change is a settling rather
/// than a cut, and a true crossfade would mean decoding two tracks at once
/// for a transition nobody stays to listen to.
const FADE_SECONDS: f32 = 1.4;

/// Music gives way to narration faster than it changes rooms — a briefing
/// that has started talking should not be competed with for a second and a
/// half.
const DUCK_SECONDS: f32 = 0.35;

/// How long the music level's sample lasts.
pub const SAMPLE_TIME: std::time::Duration = std::time::Duration::from_secs(4);

/// Frames decoded per pass. A tenth of a second at 48 kHz, which keeps the
/// decode off the audio thread and the work per frame small.
const CHUNK: usize = 4_800;

/// Frames kept ahead of the device. Half a second absorbs a slow frame
/// without the fade lagging behind the picture.
const AHEAD: usize = 24_000;

/// The eight tracks on disk, by the number their filename opens with.
///
/// Identity is the **number**, not the title: the owner renamed two tracks
/// between the assignment and the build, and expects to revise their metadata
/// again. Nothing here depends on a title beyond reporting it.
pub struct Library {
    root: PathBuf,
    tracks: HashMap<Number, Entry>,
}

struct Entry {
    path: PathBuf,
    title: String,
}

impl Library {
    /// Find the music. `MERCS_SHELL_MUSIC` overrides the location, as
    /// `MERCS_SHELL_ASSETS` does for the rooms; else `shell-music` beside
    /// the exe, else the build tree's (`crate::bundled`, B15).
    #[must_use]
    pub fn discover() -> Self {
        Self::at(&crate::bundled::SHELL_MUSIC.root())
    }

    /// Read a directory of tracks. A file that does not open with a number
    /// is ignored, which is what keeps `README.md` and the WAV masters beside
    /// them out of the rotation.
    #[must_use]
    pub fn at(root: &Path) -> Self {
        let mut tracks = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("opus") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Some((number, title)) = numbered(stem) else {
                    continue;
                };
                tracks.insert(
                    number,
                    Entry {
                        path: path.clone(),
                        title: title.to_string(),
                    },
                );
            }
        }
        Self {
            root: root.to_path_buf(),
            tracks,
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    #[must_use]
    pub fn title(&self, number: Number) -> Option<&str> {
        self.tracks.get(&number).map(|e| e.title.as_str())
    }

    #[must_use]
    pub fn numbers(&self) -> Vec<Number> {
        let mut numbers: Vec<Number> = self.tracks.keys().copied().collect();
        numbers.sort_unstable();
        numbers
    }

    /// Read and demux one track.
    pub fn open(&self, number: Number) -> Result<Track, String> {
        let entry = self
            .tracks
            .get(&number)
            .ok_or_else(|| format!("track {number} is not in {}", self.root.display()))?;
        let bytes = std::fs::read(&entry.path).map_err(|e| format!("{}: {e}", entry.title))?;
        Track::open(&bytes).map_err(|e| format!("{}: {e}", entry.title))
    }
}

/// Split `04 Preemptive Tension` into its number and its title.
fn numbered(stem: &str) -> Option<(Number, &str)> {
    let (head, rest) = stem.split_once(' ')?;
    let number: Number = head.parse().ok()?;
    if number == 0 {
        return None;
    }
    Some((number, rest.trim()))
}

/// The player.
pub struct Music {
    library: Library,
    queue: Arc<Mutex<MusicQueue>>,
    // Preserve the decoder's exact read-ahead when replaying from About.
    suspended_queue: Option<MusicQueue>,
    _stream: Option<cpal::Stream>,
    failed: Arc<AtomicBool>,
    playing: Option<(Number, Track)>,
    cue: Cue,
    /// Where each bed had got to, so re-entering a room does not restart the
    /// track the player just walked away from. Keyed by [`Cue::key`], which
    /// is one name per bed rather than one per track list.
    rotation: HashMap<&'static str, usize>,
    volume: f32,
    /// The room transition's curtain, `0.0` settled and `1.0` at black.
    ///
    /// The music is scaled by what is left of it, so a bed leaves in step
    /// with the picture going dark rather than ahead of it, and the next one
    /// arrives as the picture returns. The owner asked for that on
    /// 2026-09-20 after flying the shell sound beside this.
    curtain: f32,
    enabled: bool,
    /// Tracks that failed to open, so a broken file is reported once rather
    /// than retried every frame.
    ///
    /// By whether the number is of the missions' soundtrack, where a
    /// screen's own track ([`Cue::Feature`]) is, or of the shell's.
    refused: HashMap<(bool, Number), String>,
    /// **The music level moved where no music plays**: the main menu's track
    /// is heard until then, so the level can be judged.
    sample_until: Option<std::time::Instant>,
    /// **Fed between frames too** ([`FEED_LEVER`]): a page that draws only on
    /// input left the decoder unfed and the bed ran dry (the touch shell's
    /// Options page over the title, checklist 9's block 7.1).
    between_frames: bool,
    /// The feed's own record, for the run log: when it last ran, and since
    /// the last line how often it found the queue dry with a track playing
    /// and the longest wait between two feeds.
    feeds: FeedLog,
    /// The fade a bed is held at its level with: [`FADE_SECONDS`], or the
    /// main menu's first play's longer rise.
    holding_fade: f32,
    /// The credits' track while they roll.
    credits: Option<CreditsTrack>,
}

/// The remade soundtrack's "Opening Cinematic", behind the credits.
const CREDITS_TRACK: Number = 21;

/// **The credits' track** ([`Music::start_credits`]): once through, on the
/// output the shell's own music leaves to it.
#[derive(Default)]
struct CreditsTrack {
    /// `None` once decoded to its end, or where it did not open.
    track: Option<Track>,
    /// The shell's music has gone quiet and this has the output.
    live: bool,
    /// Skipped: fading out.
    leaving: bool,
}

impl CreditsTrack {
    /// Keep `queue` ahead, up to the track's last frame.
    fn feed(&mut self, queue: &Mutex<MusicQueue>) {
        while let Some(track) = &mut self.track {
            if queue.lock().map_or(AHEAD, |q| q.queued()) >= AHEAD {
                return;
            }
            let mut frames = Vec::with_capacity(CHUNK);
            if let Err(reason) = track.fill(&mut frames, CHUNK) {
                eprintln!("music: the credits go on in silence ({reason})");
                self.track = None;
                return;
            }
            let done = frames.is_empty() || track.finished();
            if let Ok(mut queue) = queue.lock() {
                queue.push(&frames);
            }
            if done {
                self.track = None;
            }
        }
    }
}

/// Whether the main menu's track has started yet in this run of the program.
/// The shell's player is made afresh for every window handler (the title's,
/// a career's, the one after a mission), so this is the program's, not the
/// player's.
static MAIN_MENU_STARTED: AtomicBool = AtomicBool::new(false);

/// **The main menu's first play**: the mark it starts at, the first time the
/// track starts in this run and where the levers leave a mark past 0; `None`
/// every time after (and under `MERCS_MENU_MUSIC=start`), which is the start.
fn main_menu_first_play() -> Option<f32> {
    if MAIN_MENU_STARTED.swap(true, Ordering::Relaxed) {
        return None;
    }
    let from = beds::main_menu_from(
        std::env::var(beds::MAIN_MENU_LEVER).ok().as_deref(),
        std::env::var(beds::MAIN_MENU_FROM_LEVER).ok().as_deref(),
    );
    (from > 0.0).then_some(from)
}

/// `MERCS_MUSIC_FEED=frames` feeds the decoder on drawn frames alone, as
/// every build before 2026-12-11 did; unset or anything else, between frames
/// as well (every pass of the shell's event loop, at most every
/// [`FEED_EVERY`]).
pub const FEED_LEVER: &str = "MERCS_MUSIC_FEED";

/// The least time between two feeds made between frames: the queue holds
/// half a second, so this is fifty times what it needs, and it keeps the
/// lock the output shares off a loop that polls.
const FEED_EVERY: std::time::Duration = std::time::Duration::from_millis(10);

/// Whether the decoder is fed between frames too, by [`FEED_LEVER`]'s value.
#[must_use]
pub fn feeds_between_frames(lever: Option<&str>) -> bool {
    !matches!(lever.map(str::trim), Some("frames" | "flown"))
}

/// What the feed saw, reported as `music: ...` lines at most every
/// [`FeedLog::EVERY`] and once more when the player goes.
#[derive(Default)]
struct FeedLog {
    last: Option<std::time::Instant>,
    reported: Option<std::time::Instant>,
    /// When the queue was last looked at between frames without a feed.
    looked: Option<std::time::Instant>,
    /// Whether the queue was dry when last seen, so one run-out is counted
    /// once however often it is looked at.
    dry_now: bool,
    /// Since the last line: the times the queue was found run out while a
    /// track played, and the longest wait between two feeds.
    dry: u32,
    longest: std::time::Duration,
    /// Over the player's life.
    dry_total: u32,
    longest_total: std::time::Duration,
    feeds_total: u64,
}

impl FeedLog {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(2);

    /// A feed is starting with `ahead` frames queued; `playing` a track.
    fn feed(&mut self, now: std::time::Instant, ahead: usize, playing: bool) {
        if let Some(last) = self.last {
            let gap = now.saturating_duration_since(last);
            self.longest = self.longest.max(gap);
            self.longest_total = self.longest_total.max(gap);
        }
        self.last = Some(now);
        self.feeds_total += 1;
        self.seen(now, ahead, playing);
    }

    /// **Between frames with the feed there off** (`MERCS_MUSIC_FEED=frames`):
    /// the queue looked at, not fed, so a page that draws nothing shows on
    /// the log as the run-out it is.
    fn watch(&mut self, now: std::time::Instant, ahead: usize) {
        if let Some(last) = self.last {
            let gap = now.saturating_duration_since(last);
            self.longest = self.longest.max(gap);
            self.longest_total = self.longest_total.max(gap);
        }
        self.seen(now, ahead, true);
    }

    fn seen(&mut self, now: std::time::Instant, ahead: usize, playing: bool) {
        // One frame is what the queue holds on to when it has run out.
        let dry = playing && ahead <= 1;
        if dry && !self.dry_now {
            self.dry += 1;
            self.dry_total += 1;
        }
        self.dry_now = dry;
        if (self.dry > 0 || self.dry_now)
            && self
                .reported
                .is_none_or(|at| now.saturating_duration_since(at) >= Self::EVERY)
        {
            println!(
                "music: the queue ran dry {} time(s) since the last line{}, the longest wait between feeds {:.0} ms ({FEED_LEVER}={})",
                self.dry,
                if self.dry_now { " and is dry now" } else { "" },
                self.longest.as_secs_f32() * 1000.0,
                if feeds_between_frames(std::env::var(FEED_LEVER).ok().as_deref()) {
                    "unset: fed between frames too"
                } else {
                    "frames: fed on drawn frames alone"
                },
            );
            self.reported = Some(now);
            self.dry = 0;
            self.longest = std::time::Duration::ZERO;
        }
    }
}

impl Music {
    /// The whole opening fits the eight-second queue. Use the shell's
    /// output and level, leaving the menu's cue and first play untouched.
    pub fn start_opening(&mut self) {
        if !self.enabled || self._stream.is_none() {
            return;
        }
        let mut clip = MusicQueue::new();
        if self.volume > 0.0 {
            self.fade_to(0., 0.05 / self.volume);
            match crate::opening::soundtrack(&mission::remade_library()) {
                Ok(frames) => {
                    clip.fade_to(self.volume, 0.0);
                    clip.push(&frames);
                    println!("music: opening with 20 Starlight Hunt from 4.53 s");
                }
                Err(error) => eprintln!("music: silent opening ({error})"),
            }
        }
        if let Ok(mut queue) = self.queue.lock() {
            self.suspended_queue = Some(std::mem::replace(&mut *queue, clip));
        }
    }

    pub fn skip_opening(&self) {
        self.fade_to(0.0, 0.15 / self.volume.max(0.05));
    }

    pub fn end_opening(&mut self) {
        if let Some(mut previous) = self.suspended_queue.take()
            && let Ok(mut queue) = self.queue.lock()
        {
            previous.fade_to(0., 0.);
            *queue = previous;
        }
    }

    /// **The credits' track in place of the shell's music**, which goes
    /// quiet first and waits where it was ([`Self::end_credits`]): once
    /// through, at the music level, whatever the shell's own music is set to
    /// do. Its length in seconds, or `None` where the file does not open; the
    /// shell's music makes room either way.
    pub fn start_credits(&mut self) -> Option<f32> {
        let track = match mission::remade_library().open(CREDITS_TRACK) {
            Ok(track) => Some(track),
            Err(reason) => {
                eprintln!("music: the credits roll in silence ({reason})");
                None
            }
        };
        let seconds = track.as_ref().map(|track| track.seconds() as f32);
        if let Some(seconds) = seconds {
            println!("music: the credits over {CREDITS_TRACK} Opening Cinematic, {seconds:.1} s");
        }
        if self.enabled && self._stream.is_some() {
            self.fade_to(0.0, DUCK_SECONDS);
            self.credits = Some(CreditsTrack {
                track,
                ..CreditsTrack::default()
            });
        }
        seconds
    }

    /// Seconds of the credits' track heard so far; `None` with none playing.
    #[must_use]
    pub fn credits_position(&self) -> Option<f32> {
        if !self.credits.as_ref().is_some_and(|c| c.live) || self.failed.load(Ordering::Relaxed) {
            return None;
        }
        let queue = self.queue.lock().ok()?;
        Some((queue.played() as f64 / f64::from(mercs_audio::music::RATE)) as f32)
    }

    /// Keep the credits' track at its level and ahead of the device.
    pub fn feed_credits(&mut self) {
        let Some(credits) = &mut self.credits else {
            return;
        };
        self.volume = crate::sound_settings::music_gain();
        if let Ok(mut queue) = self.queue.lock() {
            if !credits.live {
                if !queue.settled() || queue.gain() > 1e-4 {
                    return;
                }
                self.suspended_queue = Some(std::mem::take(&mut *queue));
                queue.fade_to(self.volume, 0.0);
                credits.live = true;
            } else if !credits.leaving {
                queue.fade_to(self.volume, DUCK_SECONDS);
            }
        }
        credits.feed(&self.queue);
    }

    /// Skipped: the track goes with the picture.
    pub fn leave_credits(&mut self, seconds: f32) {
        if let Some(credits) = &mut self.credits {
            credits.leaving = true;
        }
        self.fade_to(0.0, seconds / self.volume.max(0.05));
    }

    /// The shell's own music back, where it was.
    pub fn end_credits(&mut self) {
        if self.credits.take().is_some_and(|credits| credits.live) {
            self.end_opening();
        }
    }

    /// Open the device and find the tracks. A machine with no output device,
    /// or no music on disk, gets a player that does nothing.
    #[must_use]
    pub fn new() -> Self {
        let enabled = !matches!(
            std::env::var("MERCS_MUSIC").as_deref(),
            Ok("off" | "0" | "none")
        );
        // The machine's music level (`sound_settings`, its default the
        // beds' 0.55 under menu sound; `MERCS_MUSIC_VOLUME` over it), which
        // the mission's track plays at too.
        let volume = crate::sound_settings::music_gain();
        let queue = Arc::new(Mutex::new(MusicQueue::new()));
        let failed = Arc::new(AtomicBool::new(false));
        let stream = if enabled {
            open_stream(&queue, &failed)
        } else {
            None
        };
        let music = Self {
            library: Library::discover(),
            queue,
            suspended_queue: None,
            _stream: stream,
            failed,
            playing: None,
            cue: Cue::Silence,
            rotation: HashMap::new(),
            volume,
            curtain: 0.0,
            enabled,
            refused: HashMap::new(),
            sample_until: None,
            between_frames: feeds_between_frames(std::env::var(FEED_LEVER).ok().as_deref()),
            feeds: FeedLog::default(),
            holding_fade: FADE_SECONDS,
            credits: None,
        };
        // One line beside the mission's own "audio:" lines, so a run log says
        // what the music is doing and which decoder is in the build.
        println!(
            "music: {:?} in {}, {}, level {:.2} [{}]",
            music.library.numbers(),
            music.library.root().display(),
            if music.available() {
                "playing"
            } else if !music.enabled {
                "off"
            } else {
                "unavailable"
            },
            music.volume,
            opus::version(),
        );
        music
    }

    /// True when music can actually be heard: on, with a device, and with
    /// something to play.
    #[must_use]
    pub fn available(&self) -> bool {
        self.enabled
            && self._stream.is_some()
            && !self.failed.load(Ordering::Relaxed)
            && !self.library.is_empty()
    }

    /// What is playing, for `--selftest` output and the run log.
    #[must_use]
    pub fn describe(&self) -> String {
        if !self.enabled {
            return "music off (MERCS_MUSIC)".to_string();
        }
        if self.library.is_empty() {
            return format!("no music in {}", self.library.root().display());
        }
        if self._stream.is_none() || self.failed.load(Ordering::Relaxed) {
            return "music: no output device".to_string();
        }
        let level = self.queue.lock().map_or(0.0, |q| q.gain());
        match &self.playing {
            Some((number, track)) => format!(
                "music: {number:02} {} ({:.0}s) at {level:.2}",
                self.title(*number),
                track.seconds()
            ),
            None => format!("music: silent at {level:.2}"),
        }
    }

    /// Drive the player. Call once a frame with what the shell is showing.
    ///
    /// `curtain` is [`crate::shell_environment::Environment::curtain`]: `0.0`
    /// in a settled room and `1.0` at black between two of them. `settled` is
    /// [`crate::shell_environment::Environment::room_settled`], false from the
    /// moment a screen asks for a different room until the transition has
    /// swapped to it.
    ///
    /// **A bed change waits for `settled`.** The curtain does not begin to
    /// rise the instant a screen changes — the outgoing room's exit and camera
    /// have their own say — so a change taken on the curtain alone starts the
    /// next track before the picture has begun to leave the last room. The
    /// level still follows the curtain throughout, so the outgoing track fades
    /// exactly with the picture whatever the cue is doing.
    pub fn update(&mut self, situation: &Situation, curtain: f32, settled: bool) {
        if !self.available() {
            return;
        }
        // The level as the Options page or the in-mission menu last left it.
        self.volume = crate::sound_settings::music_gain();
        self.curtain = curtain.clamp(0.0, 1.0);
        let mut wanted = beds::cue(situation);
        let now = std::time::Instant::now();
        if crate::sound_settings::take_sample(|level| level == crate::sound_settings::Level::Music)
            .is_some()
        {
            self.sample_until = Some(now + SAMPLE_TIME);
        }
        // A level moved under music is heard in that music.
        if wanted != Cue::Silence || self.sample_until.is_some_and(|until| now >= until) {
            self.sample_until = None;
        }
        if self.sample_until.is_some() {
            wanted = Cue::Single(beds::MAIN_MENU);
        }
        if !settled && wanted != self.cue {
            // A room is on its way. Hold the bed that is playing, at whatever
            // the curtain leaves of it, and take the change when it arrives.
            self.fade_to(self.level(), FADE_SECONDS);
            self.feed();
            return;
        }
        if wanted == self.cue {
            // Hold the bed at its level, and keep the decoder ahead.
            if self.playing.is_some() {
                self.fade_to(self.level(), self.holding_fade);
            }
            self.feed();
            return;
        }
        // The same bed in another of its forms — the Dropship gaining or
        // losing its between-missions track — is not a change to fade for.
        // The track playing is still one of this bed's, so the cue is
        // swapped under it and it plays on.
        if wanted.key() == self.cue.key()
            && let Some((number, _)) = &self.playing
            && wanted.tracks().contains(number)
        {
            self.cue = wanted;
            self.fade_to(self.level(), FADE_SECONDS);
            self.feed();
            return;
        }
        // Otherwise the bed is changing. Fade what is playing away first;
        // the change itself is taken once the output is actually silent, so
        // a room change is a settling rather than a cut.
        // **Behind the curtain a change is free.** A room transition has
        // already taken the music to nothing by the time the picture is
        // black, so a further settling would only leave the room the player
        // has just arrived in silent. Off a transition — two panels of one
        // room, or a duck for narration — the settling is what it was.
        let covered = self.covered();
        let seconds = if covered {
            0.0
        } else if wanted == Cue::Silence {
            DUCK_SECONDS
        } else {
            FADE_SECONDS
        };
        self.fade_to(0.0, seconds);
        if covered || self.silent() {
            if let Some((number, _)) = &self.playing {
                // Remember where this bed had got to before leaving it.
                if let Some(at) = self.cue.tracks().iter().position(|n| n == number) {
                    self.rotation.insert(self.cue.key(), at);
                }
            }
            self.playing = None;
            self.cue = wanted;
            if let Ok(mut queue) = self.queue.lock() {
                queue.clear();
            }
            self.feed();
        }
    }

    /// Whether the music level's sample has played its time, and waits for a
    /// frame's [`Self::update`] to end it.
    #[must_use]
    pub fn sample_over(&self) -> bool {
        self.sample_until
            .is_some_and(|until| std::time::Instant::now() >= until)
    }

    /// Whether what plays is a screen's own track.
    fn featuring(&self) -> bool {
        matches!(self.cue, Cue::Feature(_))
    }

    /// The title of a track of the cue playing.
    fn title(&self, number: Number) -> String {
        if self.featuring() {
            mission::remade_library().title(number).map(str::to_owned)
        } else {
            self.library.title(number).map(str::to_owned)
        }
        .unwrap_or_else(|| "?".into())
    }

    /// The level the music should be at now: its own, less whatever the
    /// room transition's curtain has taken.
    fn level(&self) -> f32 {
        self.volume * (1.0 - self.curtain)
    }

    /// True once the picture is dark enough that a track may be swapped
    /// underneath it without being heard.
    fn covered(&self) -> bool {
        self.curtain >= 0.99
    }

    fn silent(&self) -> bool {
        self.queue
            .lock()
            .is_ok_and(|q| q.settled() && q.gain() <= 1e-4)
    }

    fn fade_to(&self, level: f32, seconds: f32) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.fade_to(level, seconds);
        }
    }

    /// **Keep the decoder ahead between frames.** The shell draws a settled
    /// page only on input, and [`Self::update`] runs with a drawn frame; the
    /// shell's event loop calls this on every pass, so a page that draws
    /// nothing still hears its bed whole. It feeds and nothing else (no cue,
    /// fade or level changes between frames). [`FEED_LEVER`] `=frames` makes
    /// it do nothing, as before.
    pub fn keep_fed(&mut self) {
        if self.credits.is_some() {
            self.feed_credits();
            return;
        }
        if self.suspended_queue.is_some() || !self.available() || self.playing.is_none() {
            return;
        }
        if !self.between_frames {
            // As flown: no feed here. The record looks at the queue alone.
            let now = std::time::Instant::now();
            if self
                .feeds
                .looked
                .is_none_or(|at| now.saturating_duration_since(at) >= FEED_EVERY)
            {
                self.feeds.looked = Some(now);
                let ahead = self.queue.lock().map_or(AHEAD, |q| q.queued());
                self.feeds.watch(now, ahead);
            }
            return;
        }
        if self
            .feeds
            .last
            .is_some_and(|last| last.elapsed() < FEED_EVERY)
        {
            return;
        }
        self.feed();
    }

    /// Keep the queue ahead of the device, opening the next track when one
    /// ends so a bed plays through rather than stopping at a track boundary.
    fn feed(&mut self) {
        let key = self.cue.key();
        let tracks = self.cue.tracks().to_vec();
        if tracks.is_empty() {
            // Silence is not a wait between feeds.
            self.feeds.last = None;
            return;
        }
        let ahead = self.queue.lock().map_or(AHEAD, |q| q.queued());
        self.feeds
            .feed(std::time::Instant::now(), ahead, self.playing.is_some());
        // Each pass may need to move on to the next track; the bound stops a
        // bed of unreadable files from spinning here.
        for _ in 0..=tracks.len() {
            let ahead = self.queue.lock().map_or(AHEAD, |q| q.queued());
            if ahead >= AHEAD {
                return;
            }
            if self.playing.is_none() && !self.start(key, &tracks) {
                return;
            }
            let Some((_, playing)) = &mut self.playing else {
                return;
            };
            let mut frames = Vec::with_capacity(CHUNK);
            match playing.fill(&mut frames, CHUNK) {
                Ok(_) => {}
                Err(reason) => {
                    self.refuse(reason);
                    self.playing = None;
                    continue;
                }
            }
            let finished = playing.finished();
            if let Ok(mut queue) = self.queue.lock() {
                queue.push(&frames);
            }
            if !finished {
                // Room remains, so go round again and decode more.
                continue;
            }
            self.advance(key, &tracks);
        }
    }

    /// Open the track this bed is due to play. Returns false when none of
    /// them can be opened, which leaves the bed silent rather than looping
    /// over failures.
    fn start(&mut self, key: &'static str, tracks: &[Number]) -> bool {
        // A bed can gain or lose a track — the Dropship's does — so the
        // remembered position is taken modulo what it now holds.
        let start = self.rotation.get(key).copied().unwrap_or(0) % tracks.len();
        for offset in 0..tracks.len() {
            let at = (start + offset) % tracks.len();
            let number = tracks[at];
            if self.refused.contains_key(&(self.featuring(), number)) {
                continue;
            }
            let opened = if self.featuring() {
                mission::remade_library().open(number)
            } else {
                self.library.open(number)
            };
            match opened {
                Ok(mut track) => {
                    // **The main menu's first play skips the intro** (the
                    // owner, 2026-12-10), once a run of the program, and
                    // comes in over a fade of its own.
                    // A sample skips it too, and leaves that first play be.
                    let from = if self.sample_until.is_some() {
                        Some(beds::MAIN_MENU_FROM_SECONDS)
                    } else {
                        (self.cue == Cue::Single(beds::MAIN_MENU))
                            .then(main_menu_first_play)
                            .flatten()
                    };
                    if let Some(seconds) = from {
                        track.start_at(seconds);
                    }
                    self.rotation.insert(key, at);
                    self.playing = Some((number, track));
                    // A few lines a session, and the record of which bed the
                    // owner actually heard when they report on a flight.
                    match from {
                        Some(seconds) => {
                            // The queue's fade is a rate over full scale, so
                            // the rise to the level takes the time asked.
                            self.holding_fade =
                                beds::MAIN_MENU_FADE_IN_SECONDS / self.volume.max(0.05);
                            self.fade_to(self.level(), self.holding_fade);
                            println!(
                                "{} from {seconds:.1} s, fading in over {:.1} s (the main menu's first play this run; {}=start plays it from its start)",
                                self.describe(),
                                beds::MAIN_MENU_FADE_IN_SECONDS,
                                beds::MAIN_MENU_LEVER,
                            );
                        }
                        None => {
                            self.holding_fade = FADE_SECONDS;
                            self.fade_to(self.level(), FADE_SECONDS);
                            println!("{} from its start", self.describe());
                        }
                    }
                    return true;
                }
                Err(reason) => self.refuse_track(number, reason),
            }
        }
        false
    }

    /// Move to the next track in the bed. A bed of one loops, and does so by
    /// rewinding rather than re-reading the file.
    fn advance(&mut self, key: &'static str, tracks: &[Number]) {
        let at = self.rotation.get(key).copied().unwrap_or(0) % tracks.len();
        let next = (at + 1) % tracks.len();
        self.rotation.insert(key, next);
        let title = self.title(tracks[at]);
        if tracks[next] == tracks[at]
            && let Some((number, playing)) = &mut self.playing
        {
            match playing.rewind() {
                // The loop, on the run log: a bed of one goes round from its
                // start (the main menu's included, whatever its first play).
                Ok(()) => println!("music: {number:02} {title} looped to its start (0.0 s)"),
                Err(reason) => {
                    self.refuse(reason);
                    self.playing = None;
                }
            }
            return;
        }
        self.playing = None;
    }

    fn refuse(&mut self, reason: String) {
        if let Some((number, _)) = self.playing.as_ref().map(|(n, _)| (*n, ())) {
            self.refuse_track(number, reason);
        }
    }

    fn refuse_track(&mut self, number: Number, reason: String) {
        let key = (self.featuring(), number);
        if self.refused.insert(key, reason.clone()).is_none() {
            eprintln!("shell music: track {number:02} will not play: {reason}");
        }
    }
}

impl Default for Music {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Music {
    /// **The bed leaves before a mission's track can start.** The player is
    /// dropped with the shell's window handler as a mission launches; the
    /// bed fades out over the duck's time rather than being cut, and the
    /// mission's track starts once that mission goes live, so the two never
    /// overlap. A fresh player brings the beds back in the shell.
    fn drop(&mut self) {
        // The feed's record over the player's life, for the run log.
        if self.feeds.feeds_total > 0 {
            println!(
                "music: the player goes after {} feeds; the queue ran dry {} time(s), the longest wait between feeds {:.0} ms",
                self.feeds.feeds_total,
                self.feeds.dry_total,
                self.feeds.longest_total.as_secs_f32() * 1000.0,
            );
        }
        if !self.available() || self.playing.is_none() {
            return;
        }
        let audible = self.queue.lock().is_ok_and(|q| q.gain() > 1e-3);
        if !audible {
            return;
        }
        self.fade_to(0.0, DUCK_SECONDS);
        std::thread::sleep(std::time::Duration::from_secs_f32(DUCK_SECONDS + 0.03));
    }
}

fn open_stream(queue: &Arc<Mutex<MusicQueue>>, failed: &Arc<AtomicBool>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let config = supported.config();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, queue.clone(), failed.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, queue.clone(), failed.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, queue.clone(), failed.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, queue.clone(), failed.clone()),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    queue: Arc<Mutex<MusicQueue>>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let mut scratch = Vec::new();
    device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            if crate::lifecycle::silence_if_off_screen(out) {
                return;
            }
            scratch.resize(out.len(), 0.0);
            queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .render(&mut scratch, channels, rate);
            for (out, &sample) in out.iter_mut().zip(&scratch) {
                *out = T::from_sample(sample);
            }
        },
        move |e| {
            failed.store(true, Ordering::Relaxed);
            eprintln!("shell music: {e}");
        },
        None,
    )
}

/// `--selftest-music`: the beds, heard without flying.
///
/// The shell's own `--selftest-shell` never reaches this player — it draws
/// screens without building the window handler that owns it — so this is the
/// instrument for the assignment. It drives the **real** [`Music`], with the
/// real device and the real files, through one situation per bed, and reports
/// what each chose, how much it decoded and where the fade had got to.
///
/// It reports what it found rather than asserting: a machine with no output
/// device or no music on disk is a legitimate answer, and says so.
pub fn selftest() {
    let mut music = Music::new();
    if !music.available() {
        println!("selftest-music: nothing to play — {}", music.describe());
        return;
    }
    // Each step is held for a second of wall-clock decoding, which is far
    // more than a frame, so a bed that cannot keep the queue fed shows up
    // here as a queue that does not fill.
    let walk: [(&str, Situation); 6] = [
        (
            "the starport",
            Situation {
                room: Some("spaceport"),
                ..Situation::default()
            },
        ),
        (
            "the office",
            Situation {
                room: Some("office"),
                ..Situation::default()
            },
        ),
        (
            "the MechBay",
            Situation {
                room: Some("mechbay"),
                ..Situation::default()
            },
        ),
        (
            "the Dropship, just departed",
            Situation {
                room: Some("dropship"),
                deployed: true,
                ..Situation::default()
            },
        ),
        (
            "the Dropship, between missions",
            Situation {
                room: Some("dropship"),
                deployed: true,
                between_missions: true,
                ..Situation::default()
            },
        ),
        (
            "repairs on deployment",
            Situation {
                room: Some("mechbay"),
                deployed: true,
                working: true,
                ..Situation::default()
            },
        ),
    ];
    for (where_, situation) in walk {
        // A bed change fades the old one away before it takes, so the walk
        // has to run the player rather than call it once.
        // A change fades the old bed out and the new one in, 1.4 s each,
        // so a step must outlast both or the level reported is mid-ramp.
        for _ in 0..875 {
            music.update(&situation, 0.0, true);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let queued = music.queue.lock().map_or(0, |q| q.queued());
        println!(
            "selftest-music: {where_:<32} {} | {queued} frames queued",
            music.describe()
        );
    }
    println!("selftest-music: a briefing starts");
    let quiet = Situation {
        room: Some("mechbay"),
        yielding: true,
        ..Situation::default()
    };
    for _ in 0..120 {
        music.update(&quiet, 0.0, true);
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    println!("selftest-music: {}", music.describe());
    drop(music);
    selftest_mission();
}

/// `--selftest-music`'s second part: **a mission's track and its ends**
/// (M10), the real [`mission::MissionMusic`] on the real device and files,
/// as a mission plays sig2scn1's CD track 9 (remade 08) under Enhanced,
/// pairing list and roll levers as set. Each track is heard from a few
/// seconds before its end (`MERCS_MUSIC_TAIL`, 3 s where unset), so a
/// dozen seconds show what follows an end: the same track again with the
/// list empty, as before; a follower and its chain with a list that names
/// them.
fn selftest_mission() {
    use mercs_assets::mission_music::Selection;
    use mercs_campaign::ruleset::Presentation;
    let selection = Selection::Track {
        track: 9,
        name: "TRACK9".to_string(),
        second: 0,
    };
    let plan = mission::Plan::decide(
        "sig2scn1",
        selection,
        &Presentation::ENHANCED,
        &mission::remade_library(),
        None,
    )
    .with_pairing();
    println!("selftest-music: the mission's track: {}", plan.describe());
    let mut player = mission::MissionMusic::new(plan).with_default_tail(3.0);
    // 14 s of frames at 250 a second: four or five 3 s tails.
    for _ in 0..3_500 {
        player.update(true, false, 0.004);
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    println!("selftest-music: the mission's track: {}", player.describe());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        Library::discover()
    }

    /// **The credits' track plays once, whole**, and says nothing more: its
    /// own frames in their order, 163.2 s of them, then the queue runs out
    /// with no loop. Played through the device's side of the queue.
    #[test]
    fn the_credits_track_plays_once_to_its_end() {
        let library =
            Library::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/soundtrack"));
        assert_eq!(library.title(CREDITS_TRACK), Some("Opening Cinematic"));
        let track = library.open(CREDITS_TRACK).unwrap();
        assert!(
            (track.seconds() - 163.2).abs() < 0.001,
            "{}",
            track.seconds()
        );
        let mut credits = CreditsTrack {
            track: Some(track),
            ..CreditsTrack::default()
        };
        let queue = Mutex::new(MusicQueue::new());
        queue.lock().unwrap().fade_to(1.0, 0.0);
        let mut out = vec![0.0; 48_000 / 5 * 2];
        let (mut passes, mut energy) = (0, 0.0_f64);
        loop {
            credits.feed(&queue);
            let mut queue = queue.lock().unwrap();
            if queue.queued() <= 1 {
                break;
            }
            queue.render(&mut out, 2, 48_000);
            energy += out.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
            passes += 1;
            assert!(passes < 1_000, "it loops");
        }
        assert!(credits.track.is_none());
        assert_eq!(queue.lock().unwrap().played(), 7_833_600 - 1);
        assert!(energy > 0.0);
        // Fed again, nothing more comes.
        credits.feed(&queue);
        assert!(queue.lock().unwrap().queued() <= 1);
    }

    /// A track that is not there is none, and holds nothing up.
    #[test]
    fn no_credits_track_is_silence() {
        let queue = Mutex::new(MusicQueue::new());
        CreditsTrack::default().feed(&queue);
        assert_eq!(queue.lock().unwrap().queued(), 0);
        assert!(
            Library::at(Path::new("no-such-folder"))
                .open(CREDITS_TRACK)
                .is_err()
        );
    }

    #[test]
    fn a_filename_gives_up_its_number_and_its_title() {
        assert_eq!(
            numbered("04 Preemptive Tension"),
            Some((4, "Preemptive Tension"))
        );
        assert_eq!(
            numbered("01 Idle Giants (Götterdämmerung Cover)"),
            Some((1, "Idle Giants (Götterdämmerung Cover)"))
        );
        // The files that share the directory with the music.
        assert_eq!(numbered("README"), None);
        assert_eq!(numbered("desktop"), None);
        assert_eq!(numbered("00 nothing"), None);
    }

    /// Decode every track end to end and hold it to what its own container
    /// promised. This is the real proof of the vendored decoder: 24 minutes
    /// of the owner's music through libopus, with the pre-skip discarded and
    /// the encoder's padding trimmed.
    #[test]
    #[ignore = "decodes 24 minutes of audio"]
    fn every_track_decodes_to_the_length_its_container_declares() {
        // every_number_the_beds_name_is_on_disk
        // The assignment in [`beds`] names tracks 1 to 8; the directory must
        // actually hold them. This is the check that catches a rename that
        // drops a number, which is the one way the owner's renaming could
        // silently remove a track from the game.
        {
            let library = library();
            assert_eq!(
                library.numbers(),
                (1..=8).collect::<Vec<Number>>(),
                "every_number_the_beds_name_is_on_disk: in {}",
                library.root().display()
            );
        }
        // every_remade_track_decodes_to_its_declared_length (music/mission.rs:
        // the remade library, through the seam the player uses; 67 minutes)
        mission::tests::every_remade_track_decodes_to_its_declared_length();
        let library = library();
        assert!(!library.is_empty(), "no music found");
        for number in library.numbers() {
            let mut track = library.open(number).expect("the track opens");
            let expected = (track.seconds() * 48_000.0).round() as usize;
            let mut frames = Vec::new();
            let mut produced = 0;
            while !track.finished() {
                frames.clear();
                let got = track.fill(&mut frames, CHUNK).expect("the track decodes");
                if got == 0 {
                    break;
                }
                produced += got;
                assert!(
                    frames.iter().all(|[l, r]| l.is_finite() && r.is_finite()),
                    "track {number:02} decoded a sample that is not a number"
                );
            }
            assert_eq!(
                produced,
                expected,
                "track {number:02} ({}) played {produced} frames against {expected} declared",
                library.title(number).unwrap_or("?")
            );
        }
    }

    /// A track that loops must start again from silence at the beginning,
    /// not continue the decoder into its own opening.
    #[test]
    #[ignore = "reads the owner's music"]
    fn a_rewound_track_plays_the_same_opening_again() {
        let library = library();
        let mut track = library.open(1).expect("track 1 opens");
        let mut first = Vec::new();
        track.fill(&mut first, CHUNK).expect("decodes");
        track.rewind().expect("rewinds");
        let mut again = Vec::new();
        track.fill(&mut again, CHUNK).expect("decodes");
        assert_eq!(first, again);
    }
}
