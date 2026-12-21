//! **The sound libraries** (ADR 0208): a folder of the project's own samples
//! played in the archive's place for the sounds a library has pools for,
//! under Enhanced only. *Original* is no library at all: every sound is the
//! archive's. *Remade* is Kh0rnz's recordings, provided by Kh0rnz for
//! OpenMercs: autocannons by kind and size, the MechWarrior 2 set (Gauss,
//! lasers, PPC, missiles), a Mech's death blast, and the reactor's cold
//! start, hot start and shutdown.
//!
//! A library is a folder in [`crate::bundled::SOUNDS`] named for it, holding
//! its samples and [`MANIFEST`]: its pools (each a list of files and a gain),
//! which weapon records take which pool (by the catalog's own names,
//! `mercs_sim::weapon_catalog::CATALOG`), and which events take which. A
//! later library is another folder and manifest; the Options row lists every
//! folder that has one.
//!
//! **What plays**: a request whose [`SoundCue`] the library has a pool for
//! plays one of the pool's samples, at 16-bit depth, on the voice the
//! recovered policy gives the request, at the request's own placement and
//! falloff, so a remade shot is placed, panned, faded and stolen as the
//! original's is (`crate::audio::SoundHost`). Anything else plays the
//! archive's resource. The sample is chosen by a **shuffle bag** per pool
//! ([`ShuffleBag`]): every sample once, in a random order, before any
//! repeats, and never the same one twice running across a refill.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use mercs_audio::own::OwnSound;
use mercs_sim::audio::SoundCue;

/// `MERCS_AUDIO_LIBRARY=original|remade|<folder>`: the library for a run,
/// over the Options row's choice. Classic plays the original's whatever it
/// says.
pub const LEVER: &str = "MERCS_AUDIO_LIBRARY";
/// `MERCS_AUDIO_LIBRARY_TRACE=on`: a line for every sample the library
/// plays, its pool and its sample. An instrument.
pub const TRACE_LEVER: &str = "MERCS_AUDIO_LIBRARY_TRACE";
/// `MERCS_AUDIO_LIBRARY_SEED=<number>`: the shuffle's seed, so a run can be
/// flown again with the same draws; otherwise the clock's.
pub const SEED_LEVER: &str = "MERCS_AUDIO_LIBRARY_SEED";
/// `MERCS_AUDIO_LIBRARY_GAIN=<dB>`: added to every pool's gain for a run,
/// for setting the library's level in flight. Held to
/// `-MAX_GAIN_DB..=MAX_GAIN_DB`.
pub const GAIN_LEVER: &str = "MERCS_AUDIO_LIBRARY_GAIN";
/// The name that is no library: the archive's sounds.
pub const ORIGINAL: &str = "original";
/// **The library Enhanced plays unless the player chose another**: the
/// remade one (the owner, checklist 23: "Remade as enhanced's default").
/// Classic plays the original's whatever is chosen.
pub const DEFAULT_LIBRARY: &str = "remade";
/// **Within this long of a Mech's start-up, another start-up asked for by
/// the same Mech is that one**, in seconds: the `STARTING` phase's shortest
/// (`STARTUP_TICKS` at 181 a second, 6.0 s), as a Mech must reach `RUNNING`
/// and be shut down before it can start again.
#[allow(clippy::cast_precision_loss)]
pub const SAME_START_UP_SECONDS: f32 =
    mercs_sim::movement::STARTUP_TICKS as f32 / mercs_sim::mission::MISSION_SECOND_TICKS as f32;
/// A library's manifest, in its folder.
pub const MANIFEST: &str = "library.json";
/// `MERCS_AUDIO_LIBRARY_MANIFEST=<file>`: another manifest in the library's
/// folder for a run, in place of [`MANIFEST`]. The remade library keeps
/// `library-checklist-23.json` there, the library as flown before the
/// owner's selections of 2026-12-10 (ADR 0208), so this lever puts it back.
pub const MANIFEST_LEVER: &str = "MERCS_AUDIO_LIBRARY_MANIFEST";
/// The remade library as flown up to build `wr11-1-2bfa78f4`: checklist 23's
/// picks, one recording a weapon pool (the tests read it; a run reaches it
/// by [`MANIFEST_LEVER`]).
#[cfg(test)]
const FLOWN_MANIFEST: &str = "library-checklist-23.json";
/// The remade library as flown on the uplift's checklist 10 (build
/// `wr12-1-f1420375`, 2026-12-11): the gait changes Kh0rnz's, the large
/// laser his, the small pulse the archive's, the cold start the earlier
/// take, and a landing heard only where the archive asks for one
/// ([`MANIFEST_LEVER`] reaches it).
#[cfg(test)]
const CHECKLIST_10_MANIFEST: &str = "library-checklist-10.json";
/// `MERCS_AUDIO_LOOPS=off`: **the held loops played as flown** (ADR 0275):
/// the machine guns a sound a shot, the jump jets the archive's roar, a
/// burning wreck silent, as before the loops; the library's other pools
/// play on.
pub const LOOPS_LEVER: &str = "MERCS_AUDIO_LOOPS";
/// The most a pool's gain may lift its samples, in decibels.
pub const MAX_GAIN_DB: f32 = 12.0;
/// A pool's voices at once unless its manifest says.
pub const DEFAULT_MAX_VOICES: usize = 4;

/// A manifest's shape.
#[derive(Debug, Clone, serde::Deserialize)]
struct Manifest {
    format: u32,
    name: String,
    #[serde(default)]
    credit: String,
    pools: BTreeMap<String, PoolEntry>,
    #[serde(default)]
    weapons: BTreeMap<String, String>,
    #[serde(default)]
    events: BTreeMap<String, String>,
    /// **A vehicle's engine** (ADR 0275, lane sfxc): a chassis (`TANKA`)
    /// and the held pool it sounds while alive, placed at it.
    #[serde(default)]
    vehicles: BTreeMap<String, String>,
    /// **A sound task's sound** (`mecfire1`) and the held pool played at its
    /// node in the archive's place (ADR 0275, lane sfxc).
    #[serde(default)]
    sound_tasks: BTreeMap<String, String>,
    /// **Every landing heard** (the owner, checklist 10's 7.3, 2026-12-11;
    /// an Enhanced departure): a Mech touching down faster than this many
    /// world units a tick downward, and slower than the archive's own
    /// `LANDING_SOUND_SPEED` (which asks for nothing), takes the soft
    /// landing's sound (251) too. Absent, only the archive's landings sound.
    #[serde(default)]
    landing_floor: Option<f32>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct PoolEntry {
    /// Lifts or lowers every sample in the pool at playback, decibels.
    #[serde(default)]
    gain_db: f32,
    /// The most voices the pool sounds at once; a request past it takes the
    /// pool's own oldest.
    #[serde(default = "default_max_voices")]
    max_voices: usize,
    /// Plays the pool quicker and higher (above 1) or slower and lower, as
    /// one: the voice's playback rate times this. 1 as recorded.
    #[serde(default = "default_rate")]
    rate: f32,
    /// Each play's rate drawn this fraction either way of the pool's, for
    /// variety: 0.02 is a couple of percent. 0 plays every one alike.
    #[serde(default)]
    pitch_spread: f32,
    /// **A held loop** (ADR 0275): its samples go round from their
    /// `loop_start` while it is held, rather than playing once.
    #[serde(default)]
    held: Option<HeldEntry>,
    /// Its samples keep both channels and play unplaced, each to its own
    /// side: what the pilot hears from his own cockpit (the owner,
    /// 2026-12-10). Otherwise a sample is folded to one channel.
    #[serde(default)]
    stereo: bool,
    samples: Vec<SampleEntry>,
}

/// How a held loop is held, in a manifest.
#[derive(Debug, Clone, serde::Deserialize)]
struct HeldEntry {
    /// A weapon's loop is let go once no shot of it has come for this long,
    /// seconds: longer than the weapon's own gap between shots.
    #[serde(default = "default_hold")]
    hold_s: f32,
    /// The least a weapon's loop plays, seconds: a single shot's burst.
    #[serde(default)]
    least_s: f32,
    /// Its fade when let go, seconds.
    #[serde(default = "default_release")]
    release_s: f32,
    /// Its rise from nothing as it starts, seconds (a fire catching).
    #[serde(default)]
    fade_in_s: f32,
    /// A file played once as it is let go (the jets' end), in the folder.
    #[serde(default)]
    tail: Option<SampleEntry>,
    /// **The pool a burst takes when two or more guns of it fire together
    /// from one place** (the owner's note on `MG loopHQ`, 2026-12-11).
    #[serde(default)]
    together: Option<String>,
}

fn default_hold() -> f32 {
    0.2
}

fn default_release() -> f32 {
    0.08
}

/// How a library's held loop is held (ADR 0275); see the manifest's
/// `held`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub hold_s: f32,
    pub least_s: f32,
    pub release_s: f32,
    pub fade_in_s: f32,
    /// The pool a burst of two or more guns together takes (`together`).
    pub together: Option<usize>,
}

fn default_max_voices() -> usize {
    DEFAULT_MAX_VOICES
}

fn default_rate() -> f32 {
    1.0
}

/// The slowest and quickest a pool's rate may play, over the recording's.
pub const RATE_RANGE: std::ops::RangeInclusive<f32> = 0.5..=2.0;
/// The widest a pool's pitch spread may draw, either way.
pub const MAX_PITCH_SPREAD: f32 = 0.25;

#[derive(Debug, Clone, serde::Deserialize)]
struct SampleEntry {
    file: String,
    #[serde(default)]
    source: String,
    /// A held loop's sample: where it goes round from, in its own samples.
    #[serde(default)]
    loop_start: Option<usize>,
}

/// The events a manifest's `events` names: two held loops, held by the
/// state the client reads (ADR 0275), the player's jump jets and a burning
/// wreck; then the player's own gait changes and the landings, by the
/// archive's resource and by whose and from which view they are heard
/// ([`Library::body_event`]); then the explosions of the owner's report of
/// 2026-12-11 ([`Library::resolve`], [`Library::structure_pool`],
/// [`Library::nuke_pool`]).
const EVENTS: [&str; 25] = [
    "mech_death",
    "reactor_cold_start",
    "reactor_hot_start",
    "reactor_shutdown",
    "jump_jets",
    "wreck_fire",
    "gait_walk",
    "gait_run",
    "gait_stop",
    "land_hard_cockpit",
    "land_soft_cockpit",
    "land_hard",
    "land_soft",
    "reactor_cold_start_own",
    "vehicle_death",
    "dropship_death",
    "mech_arm_lost",
    "mech_leg_lost",
    "ground_blast",
    "structure_bank",
    "structure_large",
    "nuke_close",
    "nuke_mid",
    "nuke_dist",
    "nuke_shockwave",
];
/// [`EVENTS`]' cold start of the player's own Mech (stereo, unplaced: the
/// owner's selections of 2026-12-10 and his answer to D22 on checklist 10),
/// where the manifest has one; else `reactor_cold_start`'s.
const REACTOR_COLD_START_OWN: usize = 13;
/// [`EVENTS`]' held loops, by their index there.
pub const JUMP_JETS: usize = 4;
pub const WRECK_FIRE: usize = 5;
/// [`EVENTS`]' gait changes and landings, by their index there.
const GAIT_WALK: usize = 6;
const GAIT_RUN: usize = 7;
const GAIT_STOP: usize = 8;
const LAND_HARD_COCKPIT: usize = 9;
const LAND_SOFT_COCKPIT: usize = 10;
const LAND_HARD: usize = 11;
const LAND_SOFT: usize = 12;
/// [`EVENTS`]' explosions (the owner's selection report of 2026-12-11), by
/// their index there: a vehicle's and a DropShip's death blast (each the
/// Mech's death where the manifest has none, as flown), an arm and a leg
/// blown off, a missile's blast on the ground, a building's fall (a bank's
/// floors and a small building, a large one), the nuke by the listener's
/// distance, and its shockwave.
const VEHICLE_DEATH: usize = 14;
const DROPSHIP_DEATH: usize = 15;
const MECH_ARM_LOST: usize = 16;
const MECH_LEG_LOST: usize = 17;
const GROUND_BLAST: usize = 18;
const STRUCTURE_BANK: usize = 19;
const STRUCTURE_LARGE: usize = 20;
const NUKE_CLOSE: usize = 21;
const NUKE_MID: usize = 22;
const NUKE_DIST: usize = 23;
const NUKE_SHOCKWAVE: usize = 24;
/// **The nuke's mid set is heard from this far**, world units (500 m): the
/// blast's own reach, effect 22's splash over its life
/// (`mercs_sim::effects::NUKE_RADIUS_PER_TICK`, 50,680 units); nearer is
/// the close set (the owner's D18 left the distances to us).
pub const NUKE_MID_FROM_UNITS: f32 = 50_000.0;
/// **The nuke's distant set from this far** (1.5 km, three reaches).
pub const NUKE_DIST_FROM_UNITS: f32 = 150_000.0;
/// **The shockwave's speed**, world units a second (200 m/s, slower than
/// the blast's sound, which the archive's placement delays at about 330
/// m/s, `mercs_sim::audio::DELAY_TICKS_PER_UNIT`): so it follows the blast
/// by more the farther the listener is.
pub const SHOCKWAVE_UNITS_PER_SECOND: f32 = 20_000.0;
/// The least the shockwave follows the blast by, seconds, even at its foot.
pub const SHOCKWAVE_LEAST_GAP_SECONDS: f32 = 0.5;
/// **A destroyed piece of scenery smaller than this is a prop** (a
/// crystal, a pod, a lamp: 187 of 771 destructible placements in the 108
/// scenes), world units of bounding radius: no building's sound, as no
/// sound before. The census's first break (750 to 999 holds 22).
pub const PROP_RADIUS_UNITS: f32 = 750.0;
/// **A building smaller than this takes the bank's sounds** (the owner's
/// D19: "smaller buildings with glass windows"; no data tells glass, so
/// size alone): the census's second break (2,500 to 3,499 holds 22), with
/// most of the "Building" and "Structure" placements under it.
pub const SMALL_BUILDING_RADIUS_UNITS: f32 = 2_500.0;
/// **The Inner Sphere bank's ten floors** (bet1scn1's "Destroy 3rd Floor of
/// Bank", and bet4scn1's same building): the placements of these
/// resources' keys 1 to 19, `S_1FLRAA` to `S_1FLRAJ`, 3,558 units each.
const BANK_FLOORS: [&str; 2] = ["BET1ARE1", "BET4ARE1"];
/// **The DropShips placed as scenery** (the owner's D17: "at the position of
/// a dropship at the time of its destruction"), by placement: every
/// destructible static of the 108 scenes whose model is a DropShip's
/// (`V_BDROPA`, `V_BDROPC`, `V_BDROPE`, `V_BDRPWS`, `V_BCRSHD`, `S_1CRIER`),
/// 32 in 26 scenes, 31 placements (`MCC4ARE4` serves two; lane sfxb's
/// census, 2026-12-12). A DropShip that flies
/// is an actor, and its death is [`SoundCue::DropShipDeath`].
const STATIC_DROPSHIPS: [(&str, i16); 31] = [
    ("BIG1ARE2", 1),
    ("BUZ1ARE8", 1),
    ("DOM1ARE3", 1),
    ("DOU1ARE2", 1),
    ("GRA3ARE2", 1),
    ("GRA4ARE2", 1),
    ("GRA5ARE2", 1),
    ("MCC1ARE6", 1),
    ("MCC4ARE4", 1),
    ("OUT1ARE5", 1),
    ("OUT2ARE5", 1),
    ("OUT3ARE3", 1),
    ("REC1ARE3", 1),
    ("REC2ARE2", 1),
    ("REC2ARE3", 1),
    ("REC2ARE4", 1),
    ("REC2ARE5", 1),
    ("REC2ARE6", 1),
    ("ROG1ARE2", 1),
    ("ROG1ARE2", 3),
    ("SIG1ARE3", 1),
    ("SIG2ARE1", 92),
    ("SIG3ARE1", 7),
    ("SIG4ARE1", 140),
    ("SUR1ARE2", 1),
    ("TRA1ARE2", 1),
    ("TRA2ARE2", 1),
    ("TRA3ARE2", 1),
    ("TRA4ARE2", 1),
    ("WOL1ARE3", 1),
    ("WOL1ARE4", 1),
];

/// What a destroyed piece of scenery sounds as ([`structure_kind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureSound {
    /// The bank's set: a floor of the Inner Sphere bank, or a small
    /// building.
    Bank,
    /// A large building's.
    Large,
    /// A DropShip's ([`STATIC_DROPSHIPS`]).
    DropShip,
}

/// **The sound a destroyed piece of scenery takes** (the owner's D17 and
/// D19): a DropShip's, the bank's (its floors, or a small building), a
/// large building's, or `None` for a prop (nothing, as before).
/// `resource` and `key` are its placement's (`MissionWorld::scenery_keys`),
/// `radius` its collider's bounding radius.
#[must_use]
pub fn structure_kind(resource: &str, key: i16, radius: f32) -> Option<StructureSound> {
    if STATIC_DROPSHIPS.contains(&(resource, key)) {
        return Some(StructureSound::DropShip);
    }
    if BANK_FLOORS.contains(&resource) && (1..=19).contains(&key) {
        return Some(StructureSound::Bank);
    }
    if radius < PROP_RADIUS_UNITS {
        return None;
    }
    Some(if radius < SMALL_BUILDING_RADIUS_UNITS {
        StructureSound::Bank
    } else {
        StructureSound::Large
    })
}

/// **When the nuke's shockwave is heard**, in the simulation's ticks after
/// its request: its travel at [`SHOCKWAVE_UNITS_PER_SECOND`] over
/// `distance` world units, and never sooner than
/// [`SHOCKWAVE_LEAST_GAP_SECONDS`] after the blast's own `blast_delay_ticks`.
#[must_use]
pub fn shockwave_delay_ticks(blast_delay_ticks: i32, distance: f32) -> i32 {
    #[allow(clippy::cast_precision_loss)]
    let second = mercs_sim::mission::MISSION_SECOND_TICKS as f32;
    #[allow(clippy::cast_possible_truncation)]
    let travel = (distance.max(0.0) / SHOCKWAVE_UNITS_PER_SECOND * second).round() as i32;
    #[allow(clippy::cast_possible_truncation)]
    let gap = (SHOCKWAVE_LEAST_GAP_SECONDS * second).round() as i32;
    travel.max(blast_delay_ticks.max(0) + gap)
}
/// The archive's gait-change sounds the library plays in place of
/// (`mercs_sim::audio::GAIT_TRANSITION_SOUNDS`): `STOP2WLK` from a stand,
/// `WALK2RUN` as a run is reached, `WLK2STOP` from a walk. `RUN2WLK` (294)
/// and the reverse's two have no file and stay the archive's.
const STOP_TO_WALK: i32 = mercs_sim::audio::GAIT_TRANSITION_SOUNDS[0][1];
const WALK_TO_RUN: i32 = mercs_sim::audio::GAIT_TRANSITION_SOUNDS[2][2];
const WALK_TO_STOP: i32 = mercs_sim::audio::GAIT_TRANSITION_SOUNDS[1][0];
/// **A body's sound within this many world units of the listener is his
/// own Mech's** (a metre): the same reach the networked client tells his
/// own by (`mercs_netclient::told::HIS_REACH`), as no other body stands
/// inside his.
pub const OWN_REACH_UNITS: f32 = 100.0;

/// **How a request is heard**, for the events chosen by whose they are and
/// from which view: whether it is the player's own Mech's, and whether the
/// view is the cockpit (`Pilot::cockpit_view`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hearing {
    pub own: bool,
    pub cockpit: bool,
}

/// **Every sample once before any repeats**, in a random order, and never
/// the same one twice running: a bag refilled when it is spent, its first
/// draw swapped away from the last one's.
#[derive(Debug, Clone)]
pub struct ShuffleBag {
    len: usize,
    order: Vec<usize>,
    last: Option<usize>,
}

impl ShuffleBag {
    #[must_use]
    pub fn new(len: usize) -> Self {
        Self {
            len,
            order: Vec::new(),
            last: None,
        }
    }

    /// The next sample's index, drawing from `random`.
    pub fn next(&mut self, random: &mut Random) -> usize {
        if self.len <= 1 {
            return 0;
        }
        if self.order.is_empty() {
            let mut order: Vec<usize> = (0..self.len).collect();
            for i in (1..order.len()).rev() {
                order.swap(i, random.below(i + 1));
            }
            // Drawn from the back: the bag's first draw is its last element.
            if order.last().copied() == self.last {
                let end = order.len() - 1;
                order.swap(end, random.below(end));
            }
            self.order = order;
        }
        let next = self.order.pop().unwrap_or(0);
        self.last = Some(next);
        next
    }
}

/// The library's own random stream: `xorshift64*`, nothing the simulation
/// or the presentation's draws share.
#[derive(Debug, Clone)]
pub struct Random(u64);

impl Random {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `-1.0..1.0`, even.
    pub fn signed_unit(&mut self) -> f32 {
        // The top 24 bits, a float's whole mantissa.
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        unit * 2.0 - 1.0
    }

    /// A number in `0..n`, `n > 0`.
    pub fn below(&mut self, n: usize) -> usize {
        #[allow(clippy::cast_possible_truncation)]
        let n64 = n.max(1) as u64;
        #[allow(clippy::cast_possible_truncation)]
        let pick = (self.next_u64() % n64) as usize;
        pick
    }
}

/// One sample of a pool, decoded whole to mono 16-bit (a stereo pool's, its
/// left channel, with its right beside it).
pub struct Sample {
    pub file: String,
    pub source: String,
    pub sound: OwnSound,
    /// A stereo pool's right channel, as long as [`Self::sound`].
    pub right: Option<std::sync::Arc<[i16]>>,
    /// A held loop's loop start, in its samples.
    pub loop_start: Option<usize>,
    plays: u64,
}

/// A pool: its samples, its gain and its bag.
pub struct Pool {
    pub name: String,
    /// The gain its samples play at over the request's own level, linear.
    pub gain: f32,
    pub max_voices: usize,
    /// Its playback rate over the recording's (`rate` in the manifest).
    pub rate: f32,
    /// How far either way each play's rate is drawn (`pitch_spread`).
    pub pitch_spread: f32,
    pub samples: Vec<Sample>,
    /// A held loop's holding, and the file it plays as it is let go.
    pub held: Option<Held>,
    pub tail: Option<Sample>,
    /// Its samples keep both channels and play unplaced (`stereo`).
    pub stereo: bool,
    bag: ShuffleBag,
}

/// What the library chose for a request.
pub struct Pick {
    pub pool: usize,
    pub sound: OwnSound,
    pub gain: f32,
    /// The play's rate over the recording's: the pool's, drawn within its
    /// spread. The voice runs at the sample's own rate times this.
    pub rate: f32,
    /// A stereo sample's right channel ([`Sample::right`]).
    pub right: Option<std::sync::Arc<[i16]>>,
    /// A held loop's loop start ([`Sample::loop_start`]).
    pub loop_start: Option<usize>,
    /// The file, for the trace.
    pub file: String,
}

/// Audition a louder nearby blast without hard clipping the decoded sample.
/// This acts once at load time. The knee above half scale leaves room for
/// the initial peak and the delayed wave remains a separate, unchanged cue.
fn lift_blast(samples: &mut [i16], gain: f32) {
    const KNEE: f32 = 0.5;
    const ROOM: f32 = 0.39;
    for sample in samples {
        let x = f32::from(*sample) * gain / 32768.0;
        let excess = x.abs() - KNEE;
        let y = if excess > 0.0 {
            (KNEE + ROOM * (excess / ROOM).tanh()).copysign(x)
        } else {
            x
        };
        #[allow(clippy::cast_possible_truncation)]
        let limited = (y * 32768.0).round() as i16;
        *sample = limited;
    }
}

/// A library, loaded.
pub struct Library {
    pub id: String,
    pub name: String,
    pub credit: String,
    pub folder: PathBuf,
    /// The manifest it was read from, in [`Library::folder`].
    pub manifest: String,
    pools: Vec<Pool>,
    /// The pool each catalog record takes, by its index.
    weapons: Vec<Option<usize>>,
    events: [Option<usize>; EVENTS.len()],
    /// The held pool each vehicle chassis sounds, by its name upper-cased,
    /// and each sound task's sound, by its name lower-cased (the manifest's
    /// `vehicles` and `sound_tasks`).
    vehicles: HashMap<String, usize>,
    sound_tasks: HashMap<String, usize>,
    /// **Whether the held loops play** ([`LOOPS_LEVER`]): off, a weapon
    /// with a held pool takes the archive's sound and the held events none.
    pub loops: bool,
    /// Shorten ground vehicle audibility in the cockpit (checklist 11 E10).
    pub shorter_engines: bool,
    /// The reactors heard starting so far this mission, each with when its
    /// latest start-up was first asked for (the host's clock) and whether it
    /// took the hot start: a later start-up is a restart, hot.
    started: HashMap<u32, (f32, bool)>,
    random: Random,
    trace: bool,
    /// Requests the library played, and those it left to the archive.
    pub played: u64,
    /// The manifest's `landing_floor`: every landing heard faster than it.
    landing_floor: Option<f32>,
}

impl Library {
    // Overlay only named one-shot events. Keep the caller's hearing, placement,
    // falloff, shuffle and voice policy, and leave every held loop untouched.
    fn overlay(&mut self, addons: &mercs_addons::Resolved, gain: f32) {
        for (at, event) in EVENTS.iter().enumerate() {
            let Some(bytes) = addons.sound(event) else {
                continue;
            };
            let sound = OwnSound::from_wav(bytes).expect("validated canonical ADDONS PCM");
            self.events[at] = Some(self.pools.len());
            self.pools.push(Pool {
                name: format!("addons.{event}"),
                gain: 10f32.powf(gain.clamp(-MAX_GAIN_DB, MAX_GAIN_DB) / 20.0),
                max_voices: DEFAULT_MAX_VOICES,
                rate: 1.0,
                pitch_spread: 0.0,
                samples: vec![Sample {
                    file: format!("{event}.wav"),
                    source: "ADDONS".into(),
                    sound,
                    right: None,
                    loop_start: None,
                    plays: 0,
                }],
                held: None,
                tail: None,
                stereo: false,
                bag: ShuffleBag::new(1),
            });
        }
    }

    /// The library in `folder` by its manifest `manifest` (a file name in
    /// the folder, [`MANIFEST`] unless a lever says), its samples decoded
    /// whole. `gain_db` is added to every pool's (the run's lever).
    pub fn load(
        folder: &Path,
        manifest: &str,
        gain_db: f32,
        seed: u64,
        trace: bool,
    ) -> Result<Self, String> {
        if manifest.contains(['/', '\\']) || !manifest.ends_with(".json") {
            return Err(format!(
                "manifest {manifest} is not a .json file name in {}",
                folder.display()
            ));
        }
        let file = manifest.to_owned();
        let path = folder.join(manifest);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest: Manifest =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if manifest.format != 1 {
            return Err(format!(
                "{}: format {} (this build reads 1)",
                path.display(),
                manifest.format
            ));
        }
        let mut pools = Vec::new();
        let mut index = BTreeMap::new();
        for (name, entry) in &manifest.pools {
            let load_sample = |sample: &SampleEntry| -> Result<Sample, String> {
                let file = folder.join(&sample.file);
                let (sound, right) = if entry.stereo {
                    decode_stereo(&file)?
                } else {
                    (decode(&file)?, None)
                };
                if let Some(start) = sample.loop_start
                    && start >= sound.samples.len()
                {
                    return Err(format!(
                        "{}: {}'s loop_start {start} is past its {} samples",
                        path.display(),
                        sample.file,
                        sound.samples.len()
                    ));
                }
                Ok(Sample {
                    file: sample.file.clone(),
                    source: sample.source.clone(),
                    sound,
                    right,
                    loop_start: sample.loop_start,
                    plays: 0,
                })
            };
            let mut samples = Vec::new();
            for sample in &entry.samples {
                // A load turns the window's loop between samples (ADR 0315).
                crate::flight_loading::breathe();
                samples.push(load_sample(sample)?);
            }
            let tail = match entry.held.as_ref().and_then(|held| held.tail.as_ref()) {
                Some(tail) => Some(load_sample(tail)?),
                None => None,
            };
            let held = entry.held.as_ref().map(|held| Held {
                hold_s: held.hold_s.max(0.0),
                least_s: held.least_s.max(0.0),
                release_s: held.release_s.max(0.001),
                fade_in_s: held.fade_in_s.max(0.0),
                together: None,
            });
            if samples.is_empty() {
                continue;
            }
            let db = (entry.gain_db + gain_db).clamp(-MAX_GAIN_DB, MAX_GAIN_DB);
            if !RATE_RANGE.contains(&entry.rate) {
                return Err(format!(
                    "{}: pool {name}'s rate {} is outside {:?}",
                    path.display(),
                    entry.rate,
                    RATE_RANGE
                ));
            }
            if !(0.0..=MAX_PITCH_SPREAD).contains(&entry.pitch_spread) {
                return Err(format!(
                    "{}: pool {name}'s pitch_spread {} is outside 0 to {MAX_PITCH_SPREAD}",
                    path.display(),
                    entry.pitch_spread
                ));
            }
            index.insert(name.clone(), pools.len());
            pools.push(Pool {
                name: name.clone(),
                gain: 10f32.powf(db / 20.0),
                max_voices: entry.max_voices.max(1),
                rate: entry.rate,
                pitch_spread: entry.pitch_spread,
                bag: ShuffleBag::new(samples.len()),
                samples,
                held,
                tail,
                stereo: entry.stereo,
            });
        }
        let mut weapons = vec![None; mercs_sim::weapon_catalog::CATALOG_LEN];
        for (weapon, pool) in &manifest.weapons {
            let Some(at) = mercs_sim::weapon_catalog::CATALOG
                .iter()
                .position(|entry| entry.name == weapon.as_str())
            else {
                return Err(format!("{}: no weapon record {weapon}", path.display()));
            };
            weapons[at] = Some(
                *index
                    .get(pool)
                    .ok_or_else(|| format!("{}: {weapon} names no pool {pool}", path.display()))?,
            );
        }
        let mut events = [None; EVENTS.len()];
        for (event, pool) in &manifest.events {
            let Some(at) = EVENTS.iter().position(|e| e == event) else {
                return Err(format!("{}: no event {event}", path.display()));
            };
            events[at] = Some(
                *index
                    .get(pool)
                    .ok_or_else(|| format!("{}: {event} names no pool {pool}", path.display()))?,
            );
        }
        // Checklist 12. Only the bundled close and mid pools, before mixing.
        // An explicit recorded-level comparison also leaves the samples untouched.
        if file == MANIFEST
            && folder == crate::bundled::SOUNDS.root().join(DEFAULT_LIBRARY)
            && std::env::var_os(crate::bundled::SOUNDS.lever).is_none()
            && std::env::var("MERCS_AUDIO_NUKE")
                .map_or(true, |s| s.trim().eq_ignore_ascii_case("lift"))
        {
            for (event, gain) in [(NUKE_CLOSE, 1.6), (NUKE_MID, 1.25)] {
                if let Some(at) = events[event]
                    && pools[at].name == EVENTS[event]
                {
                    for sample in &mut pools[at].samples {
                        lift_blast(std::sync::Arc::make_mut(&mut sample.sound.samples), gain);
                    }
                }
            }
        }
        // The held loops' places and pairs (lane sfxc): each names a held
        // pool, or the manifest does not load.
        let held_pool = |what: &str, pool: &str| -> Result<usize, String> {
            index
                .get(pool)
                .copied()
                .filter(|at| pools[*at].held.is_some())
                .ok_or_else(|| format!("{}: {what} names no held pool {pool}", path.display()))
        };
        let mut pairs = Vec::new();
        for (name, entry) in &manifest.pools {
            if let (Some(together), Some(&at)) = (
                entry.held.as_ref().and_then(|h| h.together.as_ref()),
                index.get(name),
            ) {
                pairs.push((at, held_pool(name, together)?));
            }
        }
        let mut vehicles = HashMap::new();
        for (chassis, pool) in &manifest.vehicles {
            vehicles.insert(chassis.to_ascii_uppercase(), held_pool(chassis, pool)?);
        }
        let mut sound_tasks = HashMap::new();
        for (sound, pool) in &manifest.sound_tasks {
            sound_tasks.insert(sound.to_ascii_lowercase(), held_pool(sound, pool)?);
        }
        for (at, pair) in pairs {
            if let Some(held) = pools[at].held.as_mut() {
                held.together = Some(pair);
            }
        }
        Ok(Self {
            id: folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            name: manifest.name,
            credit: manifest.credit,
            folder: folder.to_path_buf(),
            manifest: file,
            pools,
            weapons,
            events,
            vehicles,
            sound_tasks,
            loops: true,
            shorter_engines: !std::env::var("MERCS_AUDIO_GROUND_ENGINES")
                .is_ok_and(|word| word.trim().eq_ignore_ascii_case("flown")),
            started: HashMap::new(),
            random: Random::new(seed),
            trace,
            played: 0,
            landing_floor: manifest.landing_floor.filter(|floor| *floor < 0.0),
        })
    }

    /// **The pool a request's cue takes**, if the library has one, noting
    /// a reactor's start-up so its next is a restart. Called once a
    /// request, before the falloff can drop it; `clock` is the host's, in
    /// seconds.
    ///
    /// **A start-up asked for again within [`SAME_START_UP_SECONDS`] of the
    /// same Mech's last is that start-up** and takes its pool: on bet1scn1
    /// each friendly Mech's start-up is asked for twice, one to four ticks
    /// apart, from the same place (ADR 0208's *Evidence*), and counting
    /// requests played the hot start over the cold at every opening.
    ///
    /// A request the simulation names nothing of may still be one of the
    /// library's events by its resource and how it is heard
    /// ([`Self::body_event`]).
    pub fn resolve(
        &mut self,
        cue: SoundCue,
        resource: i32,
        hearing: Hearing,
        clock: f32,
    ) -> Option<usize> {
        match cue {
            SoundCue::Unnamed => self.body_event(resource, hearing),
            SoundCue::Weapon { catalog } => {
                let pool = self
                    .weapons
                    .get(usize::try_from(catalog).ok()?)
                    .copied()??;
                // A held loop with the loops off is the archive's again.
                (self.loops || self.held(pool).is_none()).then_some(pool)
            }
            SoundCue::MechDeath => self.events[0],
            SoundCue::ReactorStart { actor } => {
                let previous = self.started.get(&actor).copied();
                let hot = match previous {
                    None => false,
                    Some((at, hot)) if clock - at < SAME_START_UP_SECONDS => hot,
                    Some(_) => true,
                };
                if previous.is_none_or(|(at, _)| clock - at >= SAME_START_UP_SECONDS) {
                    self.started.insert(actor, (clock, hot));
                }
                if hot {
                    self.events[2]
                } else if hearing.own && self.events[REACTOR_COLD_START_OWN].is_some() {
                    self.events[REACTOR_COLD_START_OWN]
                } else {
                    self.events[1]
                }
            }
            SoundCue::ReactorShutdown => self.events[3],
            // A vehicle's or a DropShip's blast is the Mech's death where
            // the manifest names none (as every manifest flown did).
            SoundCue::VehicleDeath => self.events[VEHICLE_DEATH].or(self.events[0]),
            SoundCue::DropShipDeath => self.events[DROPSHIP_DEATH].or(self.events[0]),
            SoundCue::LimbLost { leg } => {
                self.events[if leg { MECH_LEG_LOST } else { MECH_ARM_LOST }]
            }
            SoundCue::GroundBlast => self.events[GROUND_BLAST],
            // The host's to choose: it knows the piece and the distance
            // ([`Self::structure_pool`], [`Self::nuke_pool`]).
            SoundCue::Structure { .. } | SoundCue::Nuke | SoundCue::NukeShockwave => None,
        }
    }

    /// **A building's fall** ([`structure_kind`]'s answer): the bank's
    /// pool, a large building's, a DropShip's, or nothing for a prop.
    #[must_use]
    pub fn structure_pool(&self, kind: Option<StructureSound>) -> Option<usize> {
        self.events[match kind? {
            StructureSound::Bank => STRUCTURE_BANK,
            StructureSound::Large => STRUCTURE_LARGE,
            StructureSound::DropShip => DROPSHIP_DEATH,
        }]
    }

    /// **The nuke heard from `distance` world units** (the owner's D18): the
    /// close set within [`NUKE_MID_FROM_UNITS`], the mid set within
    /// [`NUKE_DIST_FROM_UNITS`], the distant set past it (the close set
    /// where the manifest has no other); `shockwave` its shockwave's pool.
    /// None where the manifest has no nuke: the archive's blast plays.
    #[must_use]
    pub fn nuke_pool(&self, distance: f32, shockwave: bool) -> Option<usize> {
        let close = self.events[NUKE_CLOSE]?;
        if shockwave {
            return self.events[NUKE_SHOCKWAVE];
        }
        let set = if distance < NUKE_MID_FROM_UNITS {
            NUKE_CLOSE
        } else if distance < NUKE_DIST_FROM_UNITS {
            NUKE_MID
        } else {
            NUKE_DIST
        };
        Some(self.events[set].unwrap_or(close))
    }

    /// **The player's own gait changes and the landings** (the owner's
    /// D20 and D21, 2026-12-10): `STOP2WLK`, `WALK2RUN` and `WLK2STOP` of
    /// his own Mech take the gait pools; a landing takes the hard or the
    /// soft pool by the archive's own choice of 250 or 251 (the impact's
    /// speed against `LANDING_HARD_SPEED`, made in the simulation), the
    /// cockpit's set for his own Mech in the cockpit view and the outside
    /// set otherwise. Anything else, and an event the manifest has no pool
    /// for, is the archive's.
    #[must_use]
    pub fn body_event(&self, resource: i32, hearing: Hearing) -> Option<usize> {
        let cockpit = hearing.own && hearing.cockpit;
        let event = match resource {
            STOP_TO_WALK if hearing.own => GAIT_WALK,
            WALK_TO_RUN if hearing.own => GAIT_RUN,
            WALK_TO_STOP if hearing.own => GAIT_STOP,
            mercs_sim::audio::LANDING_HARD_SOUND if cockpit => LAND_HARD_COCKPIT,
            mercs_sim::audio::LANDING_SOFT_SOUND if cockpit => LAND_SOFT_COCKPIT,
            mercs_sim::audio::LANDING_HARD_SOUND => LAND_HARD,
            mercs_sim::audio::LANDING_SOFT_SOUND => LAND_SOFT,
            _ => return None,
        };
        self.events[event]
    }

    /// Whether `pool` is a gait change's or a landing's (for the trace).
    #[must_use]
    pub fn body_pool(&self, pool: usize) -> bool {
        self.events[GAIT_WALK..=LAND_SOFT].contains(&Some(pool))
    }

    /// **Every landing heard** (the manifest's `landing_floor`, an Enhanced
    /// departure): the downward speed, world units a tick and below zero,
    /// past which a touch-down the archive leaves silent takes the soft
    /// landing's sound. `None`: the archive's landings alone.
    #[must_use]
    pub fn landing_floor(&self) -> Option<f32> {
        self.landing_floor
    }

    /// Whether `pool` plays both channels, unplaced.
    #[must_use]
    pub fn stereo(&self, pool: usize) -> bool {
        self.pools.get(pool).is_some_and(|p| p.stereo)
    }

    /// A pool's gain, linear.
    #[must_use]
    pub fn pool_gain(&self, pool: usize) -> Option<f32> {
        self.pools.get(pool).map(|p| p.gain)
    }

    /// **A held loop's holding**, where `pool` is one.
    #[must_use]
    pub fn held(&self, pool: usize) -> Option<Held> {
        self.pools.get(pool).and_then(|p| p.held)
    }

    /// **The pool a held event plays** ([`JUMP_JETS`], [`WRECK_FIRE`]),
    /// where the library has one and the loops are on.
    #[must_use]
    pub fn held_event(&self, event: usize) -> Option<usize> {
        if !self.loops {
            return None;
        }
        self.events.get(event).copied().flatten()
    }

    /// **The engine a vehicle chassis sounds while alive** (the manifest's
    /// `vehicles`, by the chassis's name in any case), where the loops are
    /// on.
    #[must_use]
    pub fn vehicle_pool(&self, chassis: &str) -> Option<usize> {
        if !self.loops {
            return None;
        }
        self.vehicles.get(&chassis.to_ascii_uppercase()).copied()
    }

    /// **The held pool a sound task plays in its sound's place** (the
    /// manifest's `sound_tasks`, by the sound's name in any case), where the
    /// loops are on.
    #[must_use]
    pub fn task_pool(&self, sound: &str) -> Option<usize> {
        if !self.loops {
            return None;
        }
        self.sound_tasks.get(&sound.to_ascii_lowercase()).copied()
    }

    /// Whether the trace is on.
    #[must_use]
    pub fn tracing(&self) -> bool {
        self.trace
    }

    /// The pool's name.
    #[must_use]
    pub fn name_of(&self, pool: usize) -> &str {
        self.pools.get(pool).map_or("", |p| p.name.as_str())
    }

    /// **A held loop's tail**, the file it plays once as it is let go.
    pub fn pick_tail(&mut self, pool: usize) -> Option<Pick> {
        let entry = self.pools.get_mut(pool)?;
        let gain = entry.gain;
        let rate = entry.rate;
        let tail = entry.tail.as_mut()?;
        tail.plays += 1;
        self.played += 1;
        Some(Pick {
            pool,
            sound: tail.sound.clone(),
            gain,
            rate,
            right: tail.right.clone(),
            loop_start: None,
            file: tail.file.clone(),
        })
    }

    /// The most voices `pool` sounds at once.
    #[must_use]
    pub fn max_voices(&self, pool: usize) -> usize {
        self.pools.get(pool).map_or(1, |p| p.max_voices)
    }

    /// The pool's name.
    #[cfg(test)]
    #[must_use]
    pub fn pool_name(&self, pool: usize) -> &str {
        self.pools.get(pool).map_or("", |p| p.name.as_str())
    }

    /// **The next sample of `pool`**, from its bag; `resource` is the
    /// archive's sound it plays in place of, for the trace.
    pub fn pick(&mut self, pool: usize, resource: i32) -> Option<Pick> {
        let entry = self.pools.get_mut(pool)?;
        let sample = entry.bag.next(&mut self.random);
        let count = entry.samples.len();
        // A pool with no spread draws nothing, so its plays leave the
        // stream as they found it.
        let rate = if entry.pitch_spread > 0.0 {
            entry.rate * (1.0 + entry.pitch_spread * self.random.signed_unit())
        } else {
            entry.rate
        };
        let chosen = entry.samples.get_mut(sample)?;
        chosen.plays += 1;
        self.played += 1;
        if self.trace {
            println!(
                "audio library: {} plays {} for {resource} (pool {}, sample {} of {}, {}, rate {rate:.3})",
                self.id,
                chosen.file,
                entry.name,
                sample + 1,
                count,
                chosen.source
            );
        }
        Some(Pick {
            pool,
            sound: chosen.sound.clone(),
            gain: entry.gain,
            rate,
            right: chosen.right.clone(),
            loop_start: chosen.loop_start,
            file: chosen.file.clone(),
        })
    }

    /// One line for the start-up log.
    #[must_use]
    pub fn describe(&self) -> String {
        let samples: usize = self.pools.iter().map(|p| p.samples.len()).sum();
        let weapons = self.weapons.iter().filter(|w| w.is_some()).count();
        let held = self.pools.iter().filter(|p| p.held.is_some()).count();
        format!(
            "sound library {} ({}): {} pools ({held} held loops, {}), {samples} samples, {weapons} weapon records, from {}{}; {}",
            self.id,
            self.name,
            self.pools.len(),
            if self.loops {
                "on".to_owned()
            } else {
                format!("off by {LOOPS_LEVER}")
            },
            self.folder.display(),
            if self.manifest == MANIFEST {
                String::new()
            } else {
                format!(" by {} ({MANIFEST_LEVER})", self.manifest)
            },
            self.credit
        )
    }

    /// **The spread**: each pool's plays by sample, for a flight's closing
    /// lines.
    #[must_use]
    pub fn census(&self) -> String {
        let mut out = format!(
            "audio library {}: {} samples played\n",
            self.id, self.played
        );
        for pool in &self.pools {
            let total: u64 = pool.samples.iter().chain(&pool.tail).map(|s| s.plays).sum();
            if total == 0 {
                continue;
            }
            let each: Vec<String> = pool
                .samples
                .iter()
                .chain(&pool.tail)
                .map(|s| format!("{} {}", s.file, s.plays))
                .collect();
            out.push_str(&format!(
                "audio library {}: pool {} {total}: {}\n",
                self.id,
                pool.name,
                each.join(", ")
            ));
        }
        out
    }
}

/// A file decoded whole to mono 16-bit at its own rate.
pub(crate) fn decode(path: &Path) -> Result<OwnSound, String> {
    let mut decoder = crate::music::originals::Symphonia::open(path)?;
    let mut frames = Vec::new();
    while !decoder.finished() {
        use crate::music::decode::Decode;
        if decoder.fill(&mut frames, 65_536)? == 0 {
            break;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let samples: Vec<i16> = frames
        .iter()
        .map(|[left, right]| ((left + right) * 0.5 * 32_767.0).clamp(-32_768.0, 32_767.0) as i16)
        .collect();
    if samples.is_empty() {
        return Err(format!("{}: no samples", path.display()));
    }
    use crate::music::decode::Decode;
    Ok(OwnSound {
        samples: samples.into(),
        rate: decoder.rate(),
    })
}

/// One channel of a sample, whole, at 16 bits.
pub type Channel = std::sync::Arc<[i16]>;

/// **A file decoded whole to two channels of 16-bit** at its own rate: the
/// left as the sound, the right beside it (a mono file's one channel on
/// both).
pub(crate) fn decode_stereo(path: &Path) -> Result<(OwnSound, Option<Channel>), String> {
    let mut decoder = crate::music::originals::Symphonia::open(path)?;
    let mut frames = Vec::new();
    while !decoder.finished() {
        use crate::music::decode::Decode;
        if decoder.fill(&mut frames, 65_536)? == 0 {
            break;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let to_i16 = |v: f32| (v * 32_767.0).clamp(-32_768.0, 32_767.0) as i16;
    let left: Vec<i16> = frames.iter().map(|[l, _]| to_i16(*l)).collect();
    let right: Vec<i16> = frames.iter().map(|[_, r]| to_i16(*r)).collect();
    if left.is_empty() {
        return Err(format!("{}: no samples", path.display()));
    }
    use crate::music::decode::Decode;
    Ok((
        OwnSound {
            samples: left.into(),
            rate: decoder.rate(),
        },
        Some(right.into()),
    ))
}

/// The libraries this build can offer: [`ORIGINAL`], then every folder in
/// the sounds bundle holding a [`MANIFEST`], by name.
#[must_use]
pub fn offered() -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(crate::bundled::SOUNDS.root())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join(MANIFEST).is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    let mut out = vec![ORIGINAL.to_string()];
    out.extend(found);
    out
}

/// The lever's library, where it is set and not empty.
#[must_use]
pub fn lever() -> Option<String> {
    std::env::var(LEVER)
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty())
}

/// **The library a flight plays**: none under Classic's look, else the
/// lever's, else the Options row's (`sound.json`), loaded from the sounds
/// bundle; `None` for [`ORIGINAL`] or a library that will not load, which
/// is said in the log. The second value is the start-up log's line.
#[must_use]
pub fn for_flight(classic_look: bool) -> (Option<Library>, String) {
    let chosen = lever().unwrap_or_else(|| crate::sound_settings::current().library);
    if classic_look {
        return (
            None,
            format!("sound library original: Classic plays the original's (chosen: {chosen})"),
        );
    }
    if chosen == ORIGINAL {
        return (None, "sound library original: the archive's sounds".into());
    }
    let gain = std::env::var(GAIN_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let seed = std::env::var(SEED_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64)
        });
    let trace = std::env::var(TRACE_LEVER).is_ok_and(|v| {
        let v = v.trim();
        v == "1" || v.eq_ignore_ascii_case("on")
    });
    let manifest = std::env::var(MANIFEST_LEVER)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| MANIFEST.to_owned());
    let loops = !std::env::var(LOOPS_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
    let folder = crate::bundled::SOUNDS.root().join(&chosen);
    match Library::load(&folder, &manifest, gain, seed, trace) {
        Ok(mut library) => {
            library.loops = loops;
            if let Ok(addons) = mercs_addons::active() {
                library.overlay(addons, gain);
            }
            let line = format!(
                "{}; gain {gain:+.1} dB ({GAIN_LEVER}), seed {seed} ({SEED_LEVER})",
                library.describe()
            );
            (Some(library), line)
        }
        Err(reason) => (
            None,
            format!("sound library {chosen} does not load ({reason}); the archive's sounds play"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addons_chirp_only_overrides_the_local_cold_start() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/chirp");
        let addons =
            mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&sample).unwrap()])
                .unwrap();
        let mut library =
            Library::load(&sample.with_file_name("host"), MANIFEST, 0.0, 1, false).unwrap();
        assert!(library.events[REACTOR_COLD_START_OWN].is_none());
        library.overlay(&addons, 0.0);
        let own = Hearing {
            own: true,
            cockpit: true,
        };
        let pool = library
            .resolve(SoundCue::ReactorStart { actor: 1 }, 0, own, 0.0)
            .unwrap();
        let picked = library.pick(pool, 0).unwrap();
        assert_eq!(picked.sound.rate, 22050);
        assert_eq!(picked.sound.samples.len(), 5512);
        assert!(
            library
                .resolve(SoundCue::ReactorStart { actor: 2 }, 0, AWAY, 0.0)
                .is_none()
        );
        assert!(
            library
                .resolve(SoundCue::ReactorStart { actor: 1 }, 0, own, 10.0)
                .is_none()
        );
    }

    /// A request heard from away from the player's own Mech, in the cockpit.
    const AWAY: Hearing = Hearing {
        own: false,
        cockpit: true,
    };

    /// **No repeats until the pool is spent, never the same twice running**,
    /// and the spread even: over many bags every sample is drawn the same
    /// number of times, give or take the bag in progress.
    #[test]
    fn the_bag_spends_every_sample_before_a_repeat_and_never_repeats_running() {
        for len in 2..=9 {
            let mut bag = ShuffleBag::new(len);
            let mut random = Random::new(0x5EED + len as u64);
            let draws: Vec<usize> = (0..len * 200).map(|_| bag.next(&mut random)).collect();
            for window in draws.chunks(len) {
                let mut seen = window.to_vec();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(
                    seen.len(),
                    len,
                    "a bag of {len} holds each once: {window:?}"
                );
            }
            assert!(
                draws.windows(2).all(|w| w[0] != w[1]),
                "a bag of {len} never draws the same twice running"
            );
            let mut counts = vec![0usize; len];
            for d in &draws {
                counts[*d] += 1;
            }
            assert!(counts.iter().all(|&c| c == 200), "{counts:?}");
        }
        let mut one = ShuffleBag::new(1);
        let mut random = Random::new(1);
        assert!((0..10).all(|_| one.next(&mut random) == 0));
    }

    /// The order is not the same bag after bag.
    #[test]
    fn the_bags_order_changes_from_one_bag_to_the_next() {
        let mut bag = ShuffleBag::new(6);
        let mut random = Random::new(42);
        let bags: Vec<Vec<usize>> = (0..20)
            .map(|_| (0..6).map(|_| bag.next(&mut random)).collect())
            .collect();
        let mut distinct = bags.clone();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() > 10, "{bags:?}");
    }

    /// **The shipped library loads**: every file its manifest names decodes,
    /// every weapon and event it names exists, the autocannons are told
    /// apart by size, and a reactor's second start-up is its hot start,
    /// while the same start-up asked for again a tick later is still cold.
    #[test]
    fn the_remade_library_loads_and_tells_the_autocannons_apart() {
        let folder = crate::bundled::SOUNDS.root().join("remade");
        let mut library =
            Library::load(&folder, MANIFEST, 0.0, 7, false).expect("the remade library loads");
        let index =
            |name: &str| mercs_sim::weapon_catalog::index_of(name).expect("a catalog record");
        let files = |library: &Library, p: usize| -> Vec<String> {
            library.pools[p]
                .samples
                .iter()
                .map(|s| s.file.clone())
                .collect()
        };
        let ac2 = library.resolve(
            SoundCue::Weapon {
                catalog: index("AC2"),
            },
            0,
            AWAY,
            0.0,
        );
        let ac20 = library.resolve(
            SoundCue::Weapon {
                catalog: index("AC20"),
            },
            0,
            AWAY,
            0.0,
        );
        assert!(ac2.is_some() && ac20.is_some() && ac2 != ac20);
        assert_eq!(library.pool_name(ac20.unwrap()), "ac20");
        assert_eq!(library.resolve(SoundCue::Unnamed, 0, AWAY, 0.0), None);
        // The mission's opening asks for a start-up twice, a tick apart
        // (bet1scn1's lancemates): one start-up, cold both times.
        let start = |library: &mut Library, actor, clock| {
            let pool = library.resolve(SoundCue::ReactorStart { actor }, 0, AWAY, clock);
            library.pool_name(pool.expect("a reactor pool")).to_owned()
        };
        assert_eq!(start(&mut library, 3, 0.32), "reactor_cold_start");
        assert_eq!(start(&mut library, 3, 0.33), "reactor_cold_start");
        assert_eq!(start(&mut library, 4, 0.53), "reactor_cold_start");
        assert_eq!(start(&mut library, 4, 0.55), "reactor_cold_start");
        // A restart is at least the start-up's own six seconds later; asked
        // for twice too, it is hot both times, and the next restart hot.
        let restart = 0.32 + SAME_START_UP_SECONDS + 20.0;
        assert_eq!(start(&mut library, 3, restart), "reactor_hot_start");
        assert_eq!(start(&mut library, 3, restart + 0.02), "reactor_hot_start");
        assert_eq!(start(&mut library, 4, restart), "reactor_hot_start");
        assert_eq!(start(&mut library, 3, restart + 30.0), "reactor_hot_start");
        assert_eq!(start(&mut library, 9, restart + 30.0), "reactor_cold_start");
        // The cold start (checklist 10's D22): the new take, stereo for the
        // player's own Mech, a mono fold of it for another's; the hot start
        // as it was. The manifest as flown on checklist 10 has the earlier
        // take, one channel, for every Mech.
        let own = Hearing {
            own: true,
            cockpit: true,
        };
        let cold = library.resolve(SoundCue::ReactorStart { actor: 20 }, 0, own, 0.0);
        let cold = cold.expect("the player's cold start");
        assert_eq!(library.pool_name(cold), "reactor_cold_start_own");
        assert!(library.stereo(cold));
        assert_eq!(
            files(&library, cold),
            ["mw-2-reactor-start-up-new.ogg".to_owned()]
        );
        let theirs = library.events[1].expect("another Mech's cold start");
        assert!(!library.stereo(theirs));
        assert_eq!(
            files(&library, theirs),
            ["mw-2-reactor-start-up-new-mono.ogg".to_owned()]
        );
        let restart = library.resolve(SoundCue::ReactorStart { actor: 20 }, 0, own, 60.0);
        assert_eq!(library.pool_name(restart.unwrap()), "reactor_hot_start");
        let mut checklist_10 = Library::load(&folder, CHECKLIST_10_MANIFEST, 0.0, 7, false)
            .expect("checklist 10's library loads");
        let cold = checklist_10.resolve(SoundCue::ReactorStart { actor: 20 }, 0, own, 0.0);
        assert_eq!(
            files(&checklist_10, cold.unwrap()),
            ["mech-power-cold-start-v4.ogg".to_owned()]
        );
        // Every landing heard: the library's floor, between a standing
        // Mech's nothing and the archive's own threshold; none in the
        // manifests as flown.
        let floor = library.landing_floor().expect("a landing floor");
        assert!(floor < 0.0 && floor > mercs_sim::audio::LANDING_SOUND_SPEED);
        assert_eq!(checklist_10.landing_floor(), None);
        assert!(library.resolve(SoundCue::MechDeath, 0, AWAY, 0.0).is_some());
        // **The gait changes and the landings** (the owner's D20 and D21):
        // by the archive's resource, whose and the view; stereo for his own
        // landing from the cockpit, mono placed otherwise. The gait changes
        // are the archive's again (checklist 10, 7.3 and E14): Kh0rnz's
        // only in the manifest as flown on checklist 10. The flown
        // manifest of checklist 23 has none.
        let mut flown =
            Library::load(&folder, FLOWN_MANIFEST, 0.0, 7, false).expect("the flown library loads");
        let (cockpit, chase) = (
            Hearing {
                own: true,
                cockpit: true,
            },
            Hearing {
                own: true,
                cockpit: false,
            },
        );
        let chase_away = Hearing {
            own: false,
            cockpit: false,
        };
        for (resource, hearing, pool) in [
            (339, cockpit, "gait_walk"),
            (339, chase, "gait_walk"),
            (348, cockpit, "gait_run"),
            (352, chase, "gait_stop"),
        ] {
            let found = checklist_10.resolve(SoundCue::Unnamed, resource, hearing, 0.0);
            assert_eq!(found.map(|p| checklist_10.pool_name(p)), Some(pool));
            assert!(found.is_some_and(|p| checklist_10.stereo(p)));
        }
        for (resource, hearing, pool, stereo) in [
            (339, cockpit, None, false),
            (348, cockpit, None, false),
            (352, chase, None, false),
            (339, AWAY, None, false),
            (294, cockpit, None, false),
            (293, cockpit, None, false),
            (338, cockpit, None, false),
            (250, cockpit, Some("land_hard_cockpit"), true),
            (251, cockpit, Some("land_soft_cockpit"), true),
            (250, chase, Some("land_hard"), false),
            (251, chase, Some("land_soft"), false),
            (250, AWAY, Some("land_hard"), false),
            (251, chase_away, Some("land_soft"), false),
            (249, cockpit, None, false),
        ] {
            let found = library.resolve(SoundCue::Unnamed, resource, hearing, 0.0);
            assert_eq!(
                found.map(|p| library.pool_name(p)),
                pool,
                "{resource} heard {hearing:?}"
            );
            assert_eq!(
                found.is_some_and(|p| library.stereo(p)),
                stereo,
                "{resource}"
            );
            assert!(found.is_none_or(|p| library.body_pool(p) && library.held(p).is_none()));
            assert_eq!(
                flown.resolve(SoundCue::Unnamed, resource, hearing, 0.0),
                None,
                "the flown manifest plays {resource} as the archive's"
            );
        }
        // The soft landing is the hard one's four takes, 251's level under
        // 250's.
        let (hard, soft) = (
            library.events[LAND_HARD_COCKPIT].unwrap(),
            library.events[LAND_SOFT_COCKPIT].unwrap(),
        );
        assert_eq!(library.pools[hard].samples.len(), 4);
        assert_eq!(files(&library, hard), files(&library, soft));
        assert!(library.pool_gain(soft).unwrap() < library.pool_gain(hard).unwrap());
        assert!(offered().iter().any(|l| l == "remade"));
        assert_eq!(offered()[0], ORIGINAL);
    }

    /// **Every file of the remade library is one channel of Ogg Vorbis at
    /// 44,100 Hz**, whole and not empty: the files `library.json` names (a
    /// missing one is a fault) and every other file in the folder bar the
    /// manifest and the readme. **A stereo pool's files are two channels**
    /// (the owner's exception of 2026-12-10, ADR 0275: what the pilot hears
    /// from his own cockpit), and no other file is. The loader mixes any file down and plays any
    /// rate, so nothing else notices a stereo or 48,000 Hz file, a WAV
    /// renamed `.ogg` or a truncated copy; this does, and names the file and
    /// what is wrong. The folder is the sounds bundle's `remade` (so
    /// `MERCS_SOUNDS` points it at a copy).
    #[test]
    fn every_file_of_the_remade_library_is_mono_ogg_vorbis_at_44100_hz() {
        use symphonia::core::codecs::{CODEC_TYPE_VORBIS, DecoderOptions};
        use symphonia::core::errors::Error as Fault;
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        /// What is wrong with one file, or `None`.
        fn fault(path: &Path, channels_wanted: usize) -> Option<String> {
            let bytes = match std::fs::read(path) {
                Ok(bytes) => bytes,
                Err(e) => return Some(format!("unreadable ({e})")),
            };
            if !bytes.starts_with(b"OggS") {
                let head: Vec<u8> = bytes.iter().take(4).copied().collect();
                return Some(format!("not an Ogg container (starts {head:02x?})"));
            }
            // The last page of a whole stream carries the end-of-stream flag.
            let last = bytes.windows(4).rposition(|w| w == b"OggS");
            if last.is_none_or(|at| bytes.get(at + 5).is_none_or(|flags| flags & 4 == 0)) {
                return Some("truncated (the last Ogg page does not end the stream)".into());
            }
            let stream =
                MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
            let mut format = match symphonia::default::get_probe().format(
                &Hint::new(),
                stream,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            ) {
                Ok(probed) => probed.format,
                Err(e) => return Some(format!("does not open ({e})")),
            };
            let Some(track) = format.tracks().first() else {
                return Some("no audio track".into());
            };
            let (id, params) = (track.id, track.codec_params.clone());
            let mut wrong = Vec::new();
            if params.codec != CODEC_TYPE_VORBIS {
                wrong.push(format!("codec {:?} is not Vorbis", params.codec));
            }
            match params.channels {
                Some(channels) if channels.count() == channels_wanted => {}
                Some(channels) => wrong.push(format!(
                    "{} channels, not {channels_wanted}",
                    channels.count()
                )),
                None => wrong.push("no channel count".into()),
            }
            if params.sample_rate != Some(44_100) {
                wrong.push(format!("{:?} Hz, not 44100", params.sample_rate));
            }
            if !wrong.is_empty() {
                return Some(wrong.join("; "));
            }
            let mut decoder =
                match symphonia::default::get_codecs().make(&params, &DecoderOptions::default()) {
                    Ok(decoder) => decoder,
                    Err(e) => return Some(format!("no decoder ({e})")),
                };
            let mut frames = 0usize;
            loop {
                let packet = match format.next_packet() {
                    Ok(packet) => packet,
                    Err(Fault::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        break;
                    }
                    Err(e) => return Some(format!("decode error ({e})")),
                };
                if packet.track_id() != id {
                    continue;
                }
                match decoder.decode(&packet) {
                    Ok(decoded) => frames += decoded.frames(),
                    Err(e) => return Some(format!("decode error ({e})")),
                }
            }
            (frames == 0).then(|| "zero length".into())
        }

        let folder = crate::bundled::SOUNDS.root().join("remade");
        // The files either manifest names (the flown one is the lever's).
        let mut named = std::collections::BTreeSet::new();
        let mut stereo = std::collections::BTreeSet::new();
        let manifests = [MANIFEST, FLOWN_MANIFEST, CHECKLIST_10_MANIFEST];
        for file in manifests {
            let text = std::fs::read_to_string(folder.join(file)).expect("the manifest reads");
            let manifest: Manifest = serde_json::from_str(&text).expect("the manifest parses");
            for pool in manifest.pools.values() {
                let tail = pool.held.as_ref().and_then(|held| held.tail.as_ref());
                for sample in pool.samples.iter().chain(tail) {
                    named.insert(sample.file.clone());
                    if pool.stereo {
                        stereo.insert(sample.file.clone());
                    }
                }
            }
        }
        assert!(!stereo.is_empty(), "the jets' pool is stereo");
        let mut files = named.clone();
        for entry in std::fs::read_dir(&folder)
            .expect("the folder reads")
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && !manifests.contains(&name.as_str()) && name != "README.md"
            {
                files.insert(name);
            }
        }
        assert!(!named.is_empty(), "the library names no file");
        let faults: Vec<String> = files
            .iter()
            .filter_map(|name| {
                let path = folder.join(name);
                let found = if path.is_file() {
                    fault(&path, if stereo.contains(name) { 2 } else { 1 })
                } else {
                    Some("missing (the library names it)".into())
                };
                found.map(|what| {
                    let how = if named.contains(name) {
                        ""
                    } else {
                        " (not named by the library)"
                    };
                    format!("{}{how}: {what}", path.display())
                })
            })
            .collect();
        assert!(
            faults.is_empty(),
            "the remade library:\n{}",
            faults.join("\n")
        );
    }

    /// **The owner's selections, as built** (2026-12-10): every catalog
    /// record resolves to the pool his selections give it, or to none (the
    /// archive's: the machine guns, the flamers, the lasers he keeps as the
    /// archive's, NARC, AMS, the nuke, the torpedo, the infantry's SRMs);
    /// each pool holds his takes. And **the flown library** (checklist 23:
    /// one recording a pool, the death blast's five; the AC 2 his AC 5
    /// played 6% quicker and higher and 2 dB softer) still loads by its
    /// manifest, the lever's. In both a weapon's every play is drawn within
    /// 2% of its pool's rate, an event's plays as recorded.
    #[test]
    fn the_remade_pools_are_his_picks_and_a_weapons_pitch_is_drawn() {
        let folder = crate::bundled::SOUNDS.root().join("remade");
        let mut library =
            Library::load(&folder, MANIFEST, 0.0, 11, false).expect("the remade library loads");
        let records: [(&[&str], &str); 17] = [
            (&["AC2", "cuAC2", "cLBAC2"], "ac2"),
            (&["AC5", "uAC5", "cuAC5", "cLBAC5"], "ac5"),
            (&["AC10", "cuAC10", "LBAC10", "cLBAC10"], "ac10"),
            (&["AC20", "cuAC20", "cLBAC20"], "ac20"),
            (&["GAUSS", "cGAUSS"], "gauss"),
            (&["LRM5", "LRM10", "cLRM5", "cLRM10"], "lrm5"),
            (&["LRM15", "LRM20", "cLRM15", "cLRM20"], "lrm20"),
            (&["SRM2", "cSRM2", "SSRM2", "cSSRM2"], "srm2"),
            (&["SRM4", "cSRM4", "cSSRM4"], "srm4"),
            (&["SRM6", "cSRM6", "cSSRM6"], "srm6"),
            (&["ArrowIV", "cArrowIV"], "arrow_iv"),
            (&["LPLAS", "cLPLAS"], "large_pulse"),
            (&["SPLAS", "cSPLAS"], "small_pulse"),
            (&["MPLAS", "cMPLAS"], "medium_pulse"),
            (&["PPC", "erPPC", "cerPPC"], "ppc"),
            (&["MGun"], "mgun"),
            (&["cMGun"], "cmgun"),
        ];
        for (index, entry) in mercs_sim::weapon_catalog::CATALOG.iter().enumerate() {
            let expected = records
                .iter()
                .find(|(names, _)| names.contains(&entry.name))
                .map(|(_, pool)| *pool);
            let catalog = u32::try_from(index).expect("a catalog index");
            let resolved = library
                .resolve(SoundCue::Weapon { catalog }, 0, AWAY, 0.0)
                .map(|pool| library.pool_name(pool).to_owned());
            assert_eq!(resolved.as_deref(), expected, "{}", entry.name);
        }
        let at = |library: &Library, name: &str| {
            library
                .pools
                .iter()
                .position(|p| p.name == name)
                .unwrap_or_else(|| panic!("no pool {name}"))
        };
        let files = |library: &Library, name: &str| -> Vec<String> {
            library.pools[at(library, name)]
                .samples
                .iter()
                .map(|s| s.file.clone())
                .collect()
        };
        let hq =
            |stem: &str| -> Vec<String> { (1..=3).map(|n| format!("{stem}{n}.ogg")).collect() };
        for (pool, takes) in [
            ("ac2", hq("ac-2-hq-")),
            ("ac5", hq("ac-5-hq-")),
            ("ac10", hq("ac10-hq-")),
            ("ac20", hq("ac20-hq-")),
            (
                "gauss",
                vec!["gauss-1-hq.ogg".into(), "gauss-2-hq.ogg".into()],
            ),
            ("lrm5", hq("mw-2-lrm-5-")),
            (
                "lrm20",
                vec![
                    "mw-2-lrm-20-1.ogg".into(),
                    "mw-2-lrm-20-2-recut.ogg".into(),
                    "mw-2-lrm-20-3.ogg".into(),
                ],
            ),
            ("srm2", vec!["mw-2-srm-2-hq.ogg".into()]),
            ("srm4", vec!["mw-2-srm-4-hq.ogg".into()]),
            ("srm6", vec!["mw-2-srm-6-hq.ogg".into()]),
            ("arrow_iv", hq("arrow-iv-hq-")),
            ("large_pulse", vec!["mw2-lp.ogg".into()]),
            ("medium_pulse", vec!["mw2-mpl.ogg".into()]),
            ("small_pulse", vec!["mw2-spl.ogg".into()]),
            ("ppc", vec!["mw-2-ppc-1.ogg".into()]),
        ] {
            assert_eq!(files(&library, pool), takes, "{pool}");
            let entry = &library.pools[at(&library, pool)];
            assert!(
                (entry.rate - 1.0).abs() < 1e-6 && entry.max_voices == 4,
                "{pool}"
            );
        }
        // The death blast: his ten HQ takes (D2), the flown five gone.
        assert_eq!(
            files(&library, "mech_explosion"),
            (1..=10)
                .map(|n| format!("mech-explosion-hq-{n}.ogg"))
                .collect::<Vec<_>>()
        );
        // **The held loops** (ADR 0275): the machine guns his two, each
        // going round from a loop start inside it, held past the recovered
        // gun's gap between shots (11 ticks, 61 ms) and played for a tap at
        // least as long as the paced gun's (60 ticks), so a held burst's
        // second shot finds its loop still going; the jets stereo with their
        // end as the tail; the fire a held event. The loops off, the machine
        // guns are the archive's again and no held event plays.
        for (pool, file) in [("mgun", "lmg-loop-hq.ogg"), ("cmgun", "hmg-loop-hq.ogg")] {
            assert_eq!(files(&library, pool), [file], "{pool}");
            let entry = &library.pools[at(&library, pool)];
            let held = entry.held.expect("a held loop");
            assert!(
                held.hold_s > 0.061 * 2.0 && held.least_s > 60.0 / 181.0,
                "{pool}"
            );
            let start = entry.samples[0].loop_start.expect("a loop start");
            assert!(
                start > 0 && start < entry.samples[0].sound.samples.len(),
                "{pool}"
            );
            assert!(entry.samples[0].right.is_none(), "{pool} mono");
        }
        let jets = library.held_event(JUMP_JETS).expect("the jets' pool");
        let jets = &library.pools[jets];
        assert_eq!(jets.name, "jump_jets");
        assert!(jets.held.is_some() && jets.samples[0].right.is_some());
        assert!(jets.tail.as_ref().is_some_and(|t| t.right.is_some()));
        let fire = library.held_event(WRECK_FIRE).expect("the fire's pool");
        assert_eq!(library.pools[fire].name, "wreck_fire");
        assert!(library.pools[fire].samples[0].right.is_none());
        // **Lane sfxc**: the second machine gun loop is the Inner Sphere
        // gun's pair and the Clan gun has none; each vehicle chassis takes
        // its kind's engine, the helicopter its rotor task's, the fire cards
        // the wreck's fire; every one a mono loop going round from inside it.
        let mgun = library.pools[at(&library, "mgun")].held;
        let pair = mgun.and_then(|h| h.together).expect("mgun's pair");
        assert_eq!(library.pools[pair].name, "mgun_together");
        assert_eq!(
            library.pools[at(&library, "cmgun")]
                .held
                .and_then(|h| h.together),
            None
        );
        for (chassis, pool) in [
            ("tanka", "engine_tank"),
            ("TANKC", "engine_tank"),
            ("TANKE", "engine_tank_heavy"),
            ("TANKB", "engine_wheeled"),
            ("SAVANNA", "engine_hover"),
            ("PEGASUS", "engine_hover"),
            ("VEHICLEI", "engine_hover"),
        ] {
            let found = library.vehicle_pool(chassis).map(|p| library.pool_name(p));
            assert_eq!(found, Some(pool), "{chassis}");
        }
        assert_eq!(
            library.vehicle_pool("AIRCRFTA"),
            None,
            "it sounds by its task"
        );
        let task = |library: &Library, sound: &str| {
            library
                .task_pool(sound)
                .map(|p| library.pool_name(p).to_owned())
        };
        assert_eq!(
            task(&library, "HELICPTR").as_deref(),
            Some("engine_helicopter")
        );
        assert_eq!(task(&library, "mecfire1").as_deref(), Some("wreck_fire"));
        assert_eq!(task(&library, "jettaxi"), None);
        for (pool, file) in [
            ("mgun_together", "mg-loophq.ogg"),
            ("engine_tank", "tank-hq.ogg"),
            ("engine_tank_heavy", "tank-heavy-hq.ogg"),
            ("engine_wheeled", "wheeled-tank-hq.ogg"),
            ("engine_hover", "hover-vehicle-hq.ogg"),
            ("engine_helicopter", "helicopter-hq.ogg"),
        ] {
            assert_eq!(files(&library, pool), [file], "{pool}");
            let entry = &library.pools[at(&library, pool)];
            let start = entry.samples[0].loop_start.expect("a loop start");
            assert!(
                entry.held.is_some()
                    && entry.samples[0].right.is_none()
                    && start > 0
                    && start < entry.samples[0].sound.samples.len(),
                "{pool}"
            );
        }
        library.loops = false;
        assert_eq!(library.vehicle_pool("TANKA"), None);
        assert_eq!(library.task_pool("mecfire1"), None);
        let mgun = mercs_sim::weapon_catalog::index_of("MGun").expect("a catalog record");
        assert_eq!(
            library.resolve(SoundCue::Weapon { catalog: mgun }, 0, AWAY, 0.0),
            None
        );
        assert_eq!(library.held_event(JUMP_JETS), None);
        assert_eq!(library.held_event(WRECK_FIRE), None);
        library.loops = true;
        let mut flown = Library::load(&folder, FLOWN_MANIFEST, 0.0, 11, false)
            .expect("the flown library loads");
        for (pool, file) in [
            ("ac2", "ac-5-8-v2.ogg"),
            ("ac5", "ac-5-8-v2.ogg"),
            ("ac10", "ac-10-1-v4.ogg"),
            ("ac20", "ac-20-shot-1-v2.ogg"),
            ("uac5", "uac5-1-is.ogg"),
            ("uac10", "uac10-2-b.ogg"),
            ("uac20", "uac20-shot-2-v2.ogg"),
            ("lbx5", "lbx-5-4.ogg"),
            ("lbx10", "lbx-10-1.ogg"),
            ("gauss", "mw-2-gauss-1.ogg"),
            ("large_laser", "mw-2-ll.ogg"),
            ("large_pulse", "mw2-lp.ogg"),
            ("medium_pulse", "mw2-mpl.ogg"),
            ("ppc", "mw-2-ppc-1.ogg"),
            ("lrm", "mw-2-lrm-20-2.ogg"),
            ("srm", "mw-2-srm-1.ogg"),
        ] {
            assert_eq!(files(&flown, pool), [file], "flown {pool}");
        }
        assert_eq!(files(&flown, "mech_explosion").len(), 5);
        let ac2 = &flown.pools[at(&flown, "ac2")];
        assert!((ac2.rate - 1.06).abs() < 1e-6);
        assert!((ac2.gain - 10f32.powf(-2.0 / 20.0)).abs() < 1e-6);
        for (library, rate) in [(&mut library, 1.0), (&mut flown, 1.06)] {
            // Every pool a weapon takes spreads 2% (and a weapon pool's pair,
            // lane sfxc); the events none.
            for (index, pool) in library.pools.iter().enumerate() {
                let weapon = library.weapons.contains(&Some(index))
                    || library
                        .pools
                        .iter()
                        .any(|p| p.held.and_then(|h| h.together) == Some(index));
                let spread = if weapon { 0.02 } else { 0.0 };
                assert!((pool.pitch_spread - spread).abs() < 1e-6, "{}", pool.name);
            }
            // A weapon's plays: within 2% of its pool's rate, and not alike.
            let ac2 = at(library, "ac2");
            let rates: Vec<f32> = (0..64)
                .map(|_| library.pick(ac2, 622).expect("a sample").rate)
                .collect();
            assert!(rates.iter().all(|r| (r / rate - 1.0).abs() <= 0.02 + 1e-6));
            let low = rates.iter().copied().fold(f32::MAX, f32::min);
            let high = rates.iter().copied().fold(f32::MIN, f32::max);
            assert!(high - low > 0.02, "64 plays spread only {low}..{high}");
            // An event's: as recorded, every time.
            let death = at(library, "mech_explosion");
            assert!((0..8).all(|_| library.pick(death, 267).expect("a sample").rate == 1.0));
        }
        // A manifest is a file name in the library's folder, nothing else.
        assert!(Library::load(&folder, "../remade/library.json", 0.0, 1, false).is_err());
    }

    /// **The explosions of the owner's report of 2026-12-11** (ADR 0208):
    /// a vehicle's death the Sharp ten, a DropShip's its four, an arm and a
    /// leg blown off their ten each, a missile's blast on the ground the
    /// twelve, a building the bank's four (its floors and a small building)
    /// or the seven (a large one) and a prop nothing, the nuke's set by the
    /// listener's distance and its shockwave later the farther he is; every
    /// one mono and placed. **And the manifests as flown play them as
    /// flown**: a vehicle's and a DropShip's blast the Mech's death pool,
    /// the rest nothing of the library's (the archive's sound, or none
    /// where only a library plays one).
    #[test]
    fn the_explosions_take_his_pools_and_the_flown_manifests_play_as_flown() {
        let mut blast = [i16::MIN, -10000, 0, 10000, i16::MAX];
        super::lift_blast(&mut blast, 1.6);
        assert_eq!(blast[1..4], [-16000, 0, 16000]);
        assert!(blast.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(blast.iter().all(|x| x.unsigned_abs() < 29200));
        let folder = crate::bundled::SOUNDS.root().join("remade");
        let mut library =
            Library::load(&folder, MANIFEST, 0.0, 5, false).expect("the remade library loads");
        let count = |library: &Library, pool: Option<usize>| {
            pool.map(|p| {
                (
                    library.pool_name(p).to_owned(),
                    library.pools[p].samples.len(),
                )
            })
        };
        let named = |name: &str, n: usize| Some((name.to_owned(), n));
        for (cue, pool) in [
            (SoundCue::MechDeath, named("mech_explosion", 10)),
            (SoundCue::VehicleDeath, named("vehicle_explosion", 10)),
            (SoundCue::DropShipDeath, named("dropship_explosion", 4)),
            (SoundCue::LimbLost { leg: false }, named("mech_arm", 10)),
            (SoundCue::LimbLost { leg: true }, named("mech_leg", 10)),
            (SoundCue::GroundBlast, named("ground_explosion", 12)),
            (SoundCue::Nuke, None),
            (SoundCue::Structure { scenery: 3 }, None),
        ] {
            let found = library.resolve(cue, 227, AWAY, 0.0);
            assert_eq!(count(&library, found), pool, "{cue:?}");
            assert!(found.is_none_or(|p| !library.stereo(p) && library.held(p).is_none()));
        }
        for (kind, pool) in [
            (Some(StructureSound::Bank), named("building_bank", 4)),
            (Some(StructureSound::Large), named("building_destroy", 7)),
            (
                Some(StructureSound::DropShip),
                named("dropship_explosion", 4),
            ),
            (None, None),
        ] {
            assert_eq!(count(&library, library.structure_pool(kind)), pool);
        }
        for (distance, shockwave, pool) in [
            (0.0, false, named("nuke_close", 4)),
            (NUKE_MID_FROM_UNITS - 1.0, false, named("nuke_close", 4)),
            (NUKE_MID_FROM_UNITS, false, named("nuke_mid", 3)),
            (NUKE_DIST_FROM_UNITS, false, named("nuke_dist", 3)),
            (10.0, true, named("nuke_shockwave", 3)),
        ] {
            assert_eq!(
                count(&library, library.nuke_pool(distance, shockwave)),
                pool
            );
        }
        // The bank's floors by their placement, a building by its size.
        let kind = |resource, key, radius| structure_kind(resource, key, radius);
        assert_eq!(kind("BET1ARE1", 5, 3_558.0), Some(StructureSound::Bank));
        assert_eq!(kind("BET4ARE1", 19, 3_558.0), Some(StructureSound::Bank));
        assert_eq!(kind("BET4ARE2", 1, 4_004.0), Some(StructureSound::Large));
        assert_eq!(kind("SIG1ARE1", 3, 779.0), Some(StructureSound::Bank));
        assert_eq!(kind("SIG1ARE1", 3, 500.0), None);
        assert_eq!(
            kind("SIG4ARE1", 140, 5_846.0),
            Some(StructureSound::DropShip)
        );
        assert_eq!(kind("ROG1ARE2", 1, 1_640.0), Some(StructureSound::DropShip));
        // The shockwave: half a second after the blast at its foot, by its
        // own travel at 200 m/s far off (a kilometre: five seconds).
        assert_eq!(shockwave_delay_ticks(0, 0.0), 91);
        assert_eq!(shockwave_delay_ticks(549, 100_000.0), 905);
        assert!(
            SoundCue::LimbLost { leg: true }.library_only()
                && SoundCue::Structure { scenery: 0 }.library_only()
                && SoundCue::NukeShockwave.library_only()
                && !SoundCue::Nuke.library_only()
                && !SoundCue::GroundBlast.library_only()
                && !SoundCue::VehicleDeath.library_only()
        );
        // As flown: checklist 10's, and checklist 23's.
        for manifest in [CHECKLIST_10_MANIFEST, FLOWN_MANIFEST] {
            let mut flown =
                Library::load(&folder, manifest, 0.0, 5, false).expect("a flown library loads");
            let death = flown.resolve(SoundCue::MechDeath, 267, AWAY, 0.0);
            assert_eq!(
                count(&flown, death),
                named("mech_explosion", 5),
                "{manifest}"
            );
            for cue in [SoundCue::VehicleDeath, SoundCue::DropShipDeath] {
                assert_eq!(
                    flown.resolve(cue, 267, AWAY, 0.0),
                    death,
                    "{manifest} {cue:?}"
                );
            }
            for cue in [
                SoundCue::LimbLost { leg: false },
                SoundCue::LimbLost { leg: true },
                SoundCue::GroundBlast,
            ] {
                assert_eq!(
                    flown.resolve(cue, 227, AWAY, 0.0),
                    None,
                    "{manifest} {cue:?}"
                );
            }
            for kind in [
                StructureSound::Bank,
                StructureSound::Large,
                StructureSound::DropShip,
            ] {
                assert_eq!(flown.structure_pool(Some(kind)), None);
            }
            assert_eq!(flown.nuke_pool(0.0, false), None);
            assert_eq!(flown.nuke_pool(0.0, true), None);
        }
    }

    /// A pool's rate outside [`RATE_RANGE`], or a spread over
    /// [`MAX_PITCH_SPREAD`], is a manifest that does not load.
    #[test]
    fn a_pool_outside_the_rates_is_refused() {
        let dir = std::env::temp_dir().join(format!("mercs-sound-rate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        std::fs::copy(
            crate::bundled::SOUNDS
                .root()
                .join("remade")
                .join("mw-2-ppc-1.ogg"),
            dir.join("a.ogg"),
        )
        .expect("a sample");
        let manifest = |rate: f32, spread: f32| {
            format!(
                r#"{{"format":1,"name":"t","pools":{{"p":{{"rate":{rate},"pitch_spread":{spread},"samples":[{{"file":"a.ogg"}}]}}}}}}"#
            )
        };
        let load = |rate: f32, spread: f32| {
            std::fs::write(dir.join(MANIFEST), manifest(rate, spread)).expect("a manifest");
            Library::load(&dir, MANIFEST, 0.0, 1, false).err()
        };
        let quick = load(3.0, 0.0);
        let wide = load(1.0, 0.5);
        let fine = load(1.06, 0.02);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(quick.is_some_and(|e| e.contains("rate")));
        assert!(wide.is_some_and(|e| e.contains("pitch_spread")));
        assert_eq!(fine, None);
    }
}
