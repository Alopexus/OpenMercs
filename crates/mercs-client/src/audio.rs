//! The sound host: the device behind `mercs_audio::Device`, and the policy
//! in front of it.
//!
//! Authorised by [ADR 0011](../../../docs/decisions/0011-sound-device.md).
//! This is the only crate permitted an audio device dependency, as it is the
//! only one permitted a window, and for the same reason: `mercs-app` stays
//! headless and the soak proves determinism with no device in the graph.
//!
//! The shape is the recovered one, top to bottom. A [`SoundRequest`] the
//! runtime made goes through `mercs_sim::audio`'s policy — the request byte's
//! substitutions, the concurrency gate, the rate fallback, the sixteen-slot
//! scan with its stealing rule — and the slot it wins gets a
//! [`VoiceStream`] primed from an `SFLX` decoder on the named resource,
//! submitting into the [`Mixer`], which the device's output callback reads.
//! Each frame the host answers the mixer's completions with refills, and
//! frees a voice when its stream has finished.
//!
//! **Three things here are host work and say so.** The mixer sums, resamples
//! and clips as this project chose to, not as Miles did. The placement's
//! volume and pan are the original's own laws, applied as its slot update
//! applies them. And the [`Falloff`] by distance is a **labelled stand-in**:
//! every recovered stage — the request builder's volume law, the slot
//! update, the middleware's plain 2D volume and pan calls — is flat within
//! the mission, and the owner's flights say the original is not, so the
//! distance the reading has no law for is given one here, in the host,
//! switchable, until the reading finds what the original does.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mercs_audio::{
    Allocation, BlockDecoder, Kind, MAX_VOICES, Mixer, PcmBlocks, PolicyTable, StreamState,
    VoiceSlot, VoiceStream, WARNING_VOICE, classic_allocate, classic_playback_rate,
    classic_request_options,
};
use mercs_formats::prj_directory;
use mercs_formats::snds::{self, SflxBlockDecoder, SflxDecodeMode, SndsResource};
use mercs_sim::audio::{
    ENEMY_FIRE_SOUND, FULL_VOLUME, PAN_CENTRE, Placement, RequestRefused, SPOKEN_LINE_OPTIONS,
    SoundRequest, SpokenLine, UNITS_PER_METRE, sound_descriptors,
};
use mercs_sim::movement::Vector3;

/// A sound library's held loops (ADR 0275), a part of the host.
#[path = "held_loops.rs"]
pub(crate) mod held_loops;

/// The rate the null device pretends to run at: the original's own.
const NULL_DEVICE_RATE: u32 = 11_025;

/// The environment variable that sets the [`Falloff`]: `off` for the
/// recovered flat law alone, or the reference distance in metres.
pub const FALLOFF_ENV: &str = "MERCS_AUDIO_FALLOFF";
/// The reference distance the default falloff holds full level to, in
/// metres: about three Mech lengths. It was a hundred; a flight's trace
/// showed the sixteen voices oversubscribed by everything within a
/// hundred metres at full level, and the impact beside the player cut in
/// half by a footstep two Mechs away that sounded exactly as loud. At
/// thirty, a footstep at eighty metres is at a third and yields first,
/// and past three hundred nothing is asked for at all.
pub const DEFAULT_FALLOFF_METRES: f32 = 30.0;
/// How many reference distances out a sound is no longer asked for at all;
/// the law reaches silence there rather than stepping to it.
pub const FALLOFF_CUTOFF_RATIO: f32 = 10.0;

/// The sounds the falloff does not touch: played at the recovered level
/// at any distance, as the original plays everything. **The owner's
/// decision, 2026-09-08**: the falloff stays, and some sources are
/// exceptions to it, the nuke first — its blast (resource 226, the
/// loudest explosion sample in the archive) was a tenth of itself at the
/// 150 m the test key fired it from, and a nuke is heard across a map.
/// [`FALLOFF_EXEMPT_ENV`] adds to the list.
pub const FALLOFF_EXEMPT: [i32; 1] = [226];
/// `MERCS_AUDIO_FALLOFF_EXEMPT=<id>,<id>,...`: further sounds the falloff
/// leaves at the recovered level.
pub const FALLOFF_EXEMPT_ENV: &str = "MERCS_AUDIO_FALLOFF_EXEMPT";
/// `MERCS_AUDIO_STARTUP_TWICE=on`: a Mech's start-up asked for again within
/// its six seconds plays again, as before the fix
/// ([`SoundHost::repeated_start_up`]). The control.
pub const START_UP_TWICE_ENV: &str = "MERCS_AUDIO_STARTUP_TWICE";

/// [`FALLOFF_EXEMPT`] and whatever [`FALLOFF_EXEMPT_ENV`] adds.
#[must_use]
pub fn falloff_exempt() -> Vec<i32> {
    let mut exempt = FALLOFF_EXEMPT.to_vec();
    if let Ok(value) = std::env::var(FALLOFF_EXEMPT_ENV) {
        for id in value
            .split(',')
            .filter_map(|id| id.trim().parse::<i32>().ok())
        {
            if !exempt.contains(&id) {
                exempt.push(id);
            }
        }
    }
    exempt
}

/// The pan law the host applies to a placed sound.
///
/// **The original's law is a bug, by the owner's judgement, and this
/// project departs from it deliberately** (2026-09-05). As read at
/// `0x100071E9`, the original takes the sine of the listener's heading
/// less the sound's bearing and multiplies it by ten thousand before the
/// clamp, so any sound a third of a degree off the axis is hard left or
/// hard right — a right-arm laser's own impact, three metres right of the
/// aim line, is hard right at every range. The owner remembers the
/// original doing exactly that and calls it wrong; flown side by side,
/// the soft law is "much better and more as it should be". So the soft
/// law is the default: the same bearing and the same sign, with the sine
/// at its natural scale across the clamp's half-width, hard over only at
/// ninety degrees. `MERCS_AUDIO_PAN=classic` restores the recovered law
/// for comparison and `centre` puts every voice in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanLaw {
    /// The default: the sine at its natural scale.
    Soft,
    /// The recovered law, saturating a third of a degree off the axis.
    Classic,
    /// Every voice in the middle: an instrument.
    Centre,
}

impl PanLaw {
    /// From `MERCS_AUDIO_PAN`; unset or unrecognised is the soft law.
    #[must_use]
    pub fn from_env() -> Self {
        match std::env::var("MERCS_AUDIO_PAN") {
            Ok(value) if value.trim().eq_ignore_ascii_case("classic") => Self::Classic,
            Ok(value)
                if value.trim().eq_ignore_ascii_case("centre")
                    || value.trim().eq_ignore_ascii_case("center") =>
            {
                Self::Centre
            }
            _ => Self::Soft,
        }
    }

    /// **The law a ruleset's sound panning names** (X1, a restarted
    /// flight, whose ruleset already holds the lever): hard over for
    /// Classic's, soft for Enhanced's, and the centre instrument where
    /// `MERCS_AUDIO_PAN=centre` asks for it, which no column carries.
    #[must_use]
    pub fn of_rules(pan: mercs_campaign::ruleset::SoundPan) -> Self {
        match pan {
            mercs_campaign::ruleset::SoundPan::HardOver => Self::Classic,
            mercs_campaign::ruleset::SoundPan::Soft if Self::from_env() == Self::Centre => {
                Self::Centre
            }
            mercs_campaign::ruleset::SoundPan::Soft => Self::Soft,
        }
    }

    /// One phrase for the start-up log.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Soft => {
                "pan soft (the owner's law): the sine at its natural scale, hard over at ninety degrees"
            }
            Self::Classic => {
                "pan classic (as recovered): hard over a third of a degree off the axis"
            }
            Self::Centre => "pan centre: every voice in the middle",
        }
    }
}

/// The resources an environment variable lists, comma-separated.
fn resource_list(name: &str) -> Vec<i32> {
    std::env::var(name)
        .ok()
        .map(|value| {
            value
                .split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// A gain by distance from the listener. **Host work, a labelled stand-in,
/// not a recovery.**
///
/// What the original does with distance, as read: the request builder
/// `0x10007081` takes the volume from `0x10007648`, which is `100` less
/// the square of the distance in hectometres over `2,500` — one percent
/// off at five kilometres — cut off at fifty; the slot update
/// `0x1000635D` hands that volume to `AIL_set_sample_volume` unchanged;
/// the routine tried before the allocator, `0x1003F9D5`, is a stub that
/// returns zero. Nothing in that path makes a distant sound quieter, and
/// the owner's flights of the original say distant sounds are quieter.
/// Until the reading finds where, this is the host's own law: full level
/// within the reference distance, then inverse with distance, and past
/// the cutoff the request is not made — so a footstep across the map takes
/// no voice from an impact beside the listener. Off, every sound plays
/// at the recovered level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Falloff {
    /// Full level within this many world units.
    pub reference_units: f32,
    /// Beyond this many world units the request is dropped.
    pub cutoff_units: f32,
}

impl Falloff {
    /// The default: [`DEFAULT_FALLOFF_METRES`] and its cutoff.
    #[must_use]
    pub fn default_law() -> Self {
        Self::with_reference_metres(DEFAULT_FALLOFF_METRES)
    }

    /// A law holding full level to `metres` and cutting off at
    /// [`FALLOFF_CUTOFF_RATIO`] times that.
    #[must_use]
    pub fn with_reference_metres(metres: f32) -> Self {
        let reference_units = metres.max(1.0) * UNITS_PER_METRE;
        Self {
            reference_units,
            cutoff_units: reference_units * FALLOFF_CUTOFF_RATIO,
        }
    }

    /// The law [`FALLOFF_ENV`] asks for: unset is the default, `off` is
    /// none, and a number is the reference distance in metres. Anything
    /// else is the default, so a typo does not silence a flight.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        match std::env::var(FALLOFF_ENV) {
            Err(_) => Some(Self::default_law()),
            Ok(value) => Self::parse(&value),
        }
    }

    /// [`Self::from_env`]'s reading of one value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        if value.eq_ignore_ascii_case("off") {
            return None;
        }
        match value.parse::<f32>() {
            Ok(metres) if metres.is_finite() && metres > 0.0 => {
                Some(Self::with_reference_metres(metres))
            }
            _ => Some(Self::default_law()),
        }
    }

    /// The gain for a sound `distance_units` from the listener, or `None`
    /// past the cutoff, where the request is not to be made. Full within
    /// the reference; beyond it the inverse law, shifted so it reaches
    /// zero exactly at the cutoff instead of stepping there.
    #[must_use]
    pub fn gain(&self, distance_units: f32) -> Option<f32> {
        if distance_units.is_nan() || distance_units >= self.cutoff_units {
            return None;
        }
        if distance_units <= self.reference_units {
            return Some(1.0);
        }
        let floor = self.reference_units / self.cutoff_units;
        let inverse = self.reference_units / distance_units;
        Some(((inverse - floor) / (1.0 - floor)).clamp(0.0, 1.0))
    }

    /// One line for the start-up log; the host appends its exemptions.
    #[must_use]
    pub fn describe(law: Option<Self>) -> String {
        match law {
            None => "falloff off: every sound at the recovered level".to_string(),
            Some(law) => format!(
                "falloff (host stand-in): full to {:.0} m, inverse beyond, dropped past {:.0} m",
                law.reference_units / UNITS_PER_METRE,
                law.cutoff_units / UNITS_PER_METRE
            ),
        }
    }
}
/// And its channel count, stereo as the original opens the device.
const NULL_DEVICE_CHANNELS: usize = 2;

/// The `SNDS` group, resident for the process's life.
///
/// **Leaked once, deliberately.** A stream's decoder borrows the resource it
/// plays, and a decoder that lives beside the archive's owner in one struct
/// cannot borrow from it; copying the group once and leaking the copy gives
/// every decoder a `'static` resource to borrow. The group is a few
/// megabytes, and there is one of it.
struct SoundBank {
    bytes: &'static [u8],
    /// Each resource's range within `bytes`, by identifier.
    ranges: HashMap<i32, (usize, usize)>,
    /// How many of them came from the loose `keating` directory rather than
    /// from the archive.
    loose: usize,
}

impl SoundBank {
    fn load(archive: &[u8]) -> Self {
        let mut copy = Vec::new();
        let mut ranges = HashMap::new();
        if let Ok(group) = prj_directory::parse_group(archive, "SNDS") {
            for entry in &group.resources {
                let Ok(content) = prj_directory::resource_content(archive, entry) else {
                    continue;
                };
                let start = copy.len();
                copy.extend_from_slice(content);
                ranges.insert(i32::from(entry.id), (start, copy.len()));
            }
        }
        // **And the loose sounds beside the archive**, under the synthetic
        // identifiers `mercs_assets::loose_sounds` hands the mission tables.
        // A file's bytes begin with the same `SFLX` header an archive
        // resource's content does, so nothing below this line needs to know
        // which kind it has: the decoder, the policy and the voice channel
        // all take an identifier. See that module for why they exist at all.
        let loose = mercs_assets::loose_sounds::registry();
        let mut loaded = 0usize;
        for (index, sound) in loose.sounds().iter().enumerate() {
            let Ok(content) = std::fs::read(&sound.path) else {
                continue;
            };
            let Ok(index) = i32::try_from(index) else {
                continue;
            };
            let start = copy.len();
            copy.extend_from_slice(&content);
            ranges.insert(
                mercs_assets::loose_sounds::LOOSE_SOUND_BASE + index,
                (start, copy.len()),
            );
            loaded += 1;
        }
        Self {
            bytes: Box::leak(copy.into_boxed_slice()),
            ranges,
            loose: loaded,
        }
    }

    /// How many of the resources came from the loose directory.
    fn loose(&self) -> usize {
        self.loose
    }

    fn resources(&self) -> usize {
        self.ranges.len()
    }

    /// A fresh decoder on the resource, and the rate the voice must run at
    /// where the container fixes one; `None` for an identifier the group does
    /// not carry or a format nothing here plays.
    ///
    /// An `SFLX` stream is the recovered path and plays at the policy's rate.
    /// A `RIFF` resource — the class the crash `0xEE` names, which the
    /// original hands to the middleware's file-image entry rather than the
    /// streaming loop — is played as plain samples at the file's own rate,
    /// which is host work; see [`PcmBlocks`].
    /// A decoder on the resource, the container's own rate for a `RIFF`,
    /// and how many samples the whole sound is.
    fn decoder(&self, resource: i32) -> Option<(Box<dyn BlockDecoder>, Option<i32>, usize)> {
        let (start, end) = *self.ranges.get(&resource)?;
        let content = &self.bytes[start..end];
        match snds::parse(content).ok()? {
            SndsResource::Sflx(stream) => {
                let length = stream.header().block_count as usize * mercs_audio::BLOCK_UNIT_BYTES;
                let decoder: SflxBlockDecoder<'static> =
                    stream.decoder(SflxDecodeMode::Strict).ok()?;
                Some((Box::new(decoder), None, length))
            }
            SndsResource::Riff(sample) => {
                let pcm = PcmBlocks::from_riff(content, &sample)?;
                let rate = pcm.rate();
                let length = pcm.remaining();
                Some((Box::new(pcm), Some(rate), length))
            }
        }
    }

    /// A resource's samples whole, in the voice's format: what a sound
    /// task's file sample is. A `RIFF` is the original's: the middleware's
    /// file-image entry (`AIL_allocate_file_sample`, `0x10007428`) parses a
    /// `WAVE` and nothing else. An `SFLX` is **this client's correction**
    /// (W8, the owner's Q26): decoded whole, every block, at the policy's
    /// rate, which the update overwrites every pass with its pitch draw
    /// anyway. The original cannot open one, so `iva1are1`'s windmills are
    /// silent there; whether this client plays one is the runner's choice
    /// (`sound_tasks::sflx_wanted`).
    fn file_sample(&self, resource: i32) -> Option<PcmBlocks> {
        let (start, end) = *self.ranges.get(&resource)?;
        let content = &self.bytes[start..end];
        match snds::parse(content).ok()? {
            SndsResource::Riff(sample) => PcmBlocks::from_riff(content, &sample),
            SndsResource::Sflx(stream) => {
                let mut samples =
                    vec![mercs_audio::SILENCE; stream.output_len(SflxDecodeMode::Strict).ok()?];
                let report = stream
                    .decode_into(&mut samples, SflxDecodeMode::Strict)
                    .ok()?;
                samples.truncate(report.samples_written);
                (!samples.is_empty())
                    .then(|| PcmBlocks::from_samples(samples, mercs_audio::DEFAULT_PLAYBACK_RATE))
            }
        }
    }
}

/// One voice the host is playing.
struct Voice {
    body: VoiceBody,
    resource: i32,
}

/// What a voice plays.
enum VoiceBody {
    /// The archive's resource, streamed block by block (the recovered path).
    Streamed {
        stream: VoiceStream,
        decoder: Box<dyn BlockDecoder>,
    },
    /// **A sound library's sample** (ADR 0208), whole at 16 bits on the
    /// slot the policy gave the request, in the resource's place: finished
    /// when the mixer's voice falls idle.
    Library { pool: usize },
}

/// The device, or its absence, and everything above it.
pub struct SoundHost {
    policy: PolicyTable,
    slots: Vec<VoiceSlot>,
    voices: Vec<Option<Voice>>,
    mixer: Arc<Mutex<Mixer>>,
    /// The output stream, kept alive for as long as sound is wanted; `None`
    /// on the null device.
    stream: Option<cpal::Stream>,
    /// Set by the stream's error callback. A device that goes away —
    /// headphones unplugged, the default output changed — stops calling for
    /// samples, and with the stream still held nothing drained the mixer:
    /// every voice stayed busy, the spoken line never ended and its queue
    /// grew for the rest of the mission. [`Self::service`] drops the stream,
    /// which puts the null device's drain in its place, and opens the default
    /// device again at [`Self::reopen_at`].
    lost: Arc<std::sync::atomic::AtomicBool>,
    reopen_at: Option<f32>,
    output_rate: u32,
    channels: usize,
    bank: SoundBank,
    /// Decoded once per flight, outside the audio callback.
    warning: Option<PcmBlocks>,
    description: String,
    /// Frames the null device has yet to drain, so its voices still complete.
    null_backlog: f32,
    /// Where the mix is written as raw little-endian `f32` frames at the
    /// device's rate and channel count, when `MERCS_AUDIO_DUMP` names a
    /// file: what the device was handed, real or null. An instrument.
    dump: Option<std::io::BufWriter<std::fs::File>>,
    /// A resource whose every open and cut is printed, when
    /// `MERCS_AUDIO_TRACE` names one: an instrument.
    trace: Option<i32>,
    /// The sounds the falloff leaves alone; see [`FALLOFF_EXEMPT`].
    exempt: Vec<i32>,
    /// Resources never opened, from `MERCS_AUDIO_MUTE=a,b,c`; and, when
    /// `MERCS_AUDIO_SOLO=a,b` names any, only those are opened. Instruments
    /// for hearing one sound without another.
    muted: Vec<i32>,
    solo: Vec<i32>,
    /// Requests those two switches kept out of the pool.
    pub silenced: u64,
    /// **Each Mech's start-up asked for this flight**, by the actor its cue
    /// names, with the host's clock when it was: see
    /// [`Self::repeated_start_up`].
    start_ups: HashMap<u32, f32>,
    /// `MERCS_AUDIO_STARTUP_TWICE=on`: a repeated start-up plays again, as
    /// it did before the fix. The control.
    start_up_twice: bool,
    /// Start-ups not played because the same Mech's had just been asked for.
    pub repeated_start_ups: u64,
    /// Which pan law the host applies; see [`PanLaw`].
    pan_law: PanLaw,
    /// Requests the runtime made.
    pub requested: u64,
    /// Voices opened for them.
    pub played: u64,
    /// Refused by the policy: the concurrency gate, an exclusive resident,
    /// or no stealable slot.
    pub refused: u64,
    /// Of the refused, those refused because every slot was busy and none
    /// could be stolen — the count that says the sixteen voices are full.
    pub no_slot: u64,
    /// Dropped by the [`Falloff`] before the policy: past its cutoff.
    pub out_of_range: u64,
    /// Voices the host's own rule took from a quieter resident after the
    /// recovered allocator had refused for a full pool.
    pub yielded: u64,
    /// Requests naming a resource the bank has no `SFLX` stream for.
    pub missing: u64,
    /// The distance law, or none for the recovered level alone.
    pub falloff: Option<Falloff>,
    /// Per-resource counts, for the census a flight's closing line prints.
    census: HashMap<i32, ResourceCensus>,
    /// Seconds of service so far, the clock a voice's life is measured on.
    clock: f32,
    /// When each slot's current voice opened, on that clock.
    opened_at: Vec<f32>,
    /// The falloff gain each slot's current voice was opened at.
    gains: Vec<f32>,
    /// How many samples each slot's current voice is in full, for the
    /// fraction it has left.
    lengths: Vec<f64>,
    /// **Sounds of the project's own played on their own voices**, and of
    /// those, the ones that took a voice still sounding (the one nearest its
    /// end). See [`Self::own_play`].
    pub own_played: u64,
    pub own_taken: u64,
    /// The slot the **spoken line** holds, the original's `[0x100A65B4]`.
    ///
    /// One line speaks at a time; committing another stops this one first. See
    /// [`Self::speak`].
    voice_slot: Option<usize>,
    /// The second clip of the line in [`Self::voice_slot`], waiting for the
    /// first to end — the original chains it onto the same voice at
    /// `0x100104A5`.
    voice_tail: Option<i32>,
    /// **Lines waiting their turn.** `0x100A6318` is eight entries of `0x53`
    /// bytes chained through `+0x4F`, and `0x1000FEC0` appends to it; the
    /// pump `0x100105C5` commits the head and will not drop an entry whose
    /// priority at `+0x18` is `0x50` or above. The mission tables' completion
    /// lines are enqueued at exactly `0x50` (`0x10010B21`), and so are 131 of
    /// the 140 described sounds through their own request byte, so in
    /// practice a line **waits** rather than taking the voice from the one
    /// speaking.
    ///
    /// **This project spoke every line at once**, and the owner heard the
    /// consequence on the training contract: where the instructor has two or
    /// three lines in a row, each was cut off a moment in by the next. The
    /// queue is what was missing, not the superseding — which the same pump
    /// does, but only to an entry below `0x50`.
    voice_queue: std::collections::VecDeque<SpokenLine>,
    /// **The sound library the flight plays** (ADR 0208), or none for the
    /// archive's sounds alone: Classic's look, *Original* on the Options
    /// row, or `MERCS_AUDIO_LIBRARY=original`.
    library: Option<crate::sound_library::Library>,
    /// **The library's held loops sounding** (ADR 0275), on the held
    /// voices.
    held: held_loops::HeldLoops,
    /// **Whether the view is the cockpit** (`Pilot::cockpit_view`), for the
    /// library's sounds chosen by the view (the landings, ADR 0208).
    cockpit_view: bool,
    /// **Each piece of the mission's scenery's building sound**, by its
    /// index (`crate::sound_library::structure_kind`): the bank's, a large
    /// building's or none; `None` until the flight's client has told it
    /// ([`Self::set_structures`]).
    structures: Option<Vec<Option<crate::sound_library::StructureSound>>>,
}

/// How many lines wait behind the one speaking: `0x100A6318`'s eight slots.
///
/// A line arriving at a full queue is dropped rather than displacing one,
/// which is what the original's insert does when it finds no free slot.
pub const VOICE_QUEUE_DEPTH: usize = 8;

/// What one resource did over a run: an instrument for reading a refusal
/// count, not a recovery of anything.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResourceCensus {
    /// Requests naming it.
    pub requested: u64,
    /// Of those, dropped by the falloff for range before the policy.
    pub out_of_range: u64,
    /// Voices opened for it.
    pub opened: u64,
    /// Requests for it refused because every slot was busy.
    pub refused_no_slot: u64,
    /// Requests for it refused by its own concurrency limit, or by a
    /// resident of it that refuses the same resource
    /// (`RequestRefused::Concurrency`).
    pub refused_concurrency: u64,
    /// Requests for it refused because a resident holds the exclusive bit
    /// and it asked for it too (`RequestRefused::Exclusive`).
    pub refused_exclusive: u64,
    /// How many times it was holding a slot when some request was refused
    /// for no slot — the count that names what fills the pool.
    pub holding_at_refusal: u64,
    /// Voices of it freed, and the seconds they lived in total.
    pub freed: u64,
    pub seconds_lived: f32,
    /// Of the freed, those ended before their stream had finished: taken
    /// by a later request, recovered stealing or the host's yield alike.
    pub cut_short: u64,
}

impl SoundHost {
    /// Open the default output device, or fall back to the null device with
    /// the reason in [`Self::description`].
    pub fn open(archive: &[u8]) -> Self {
        let mut host = Self::null(archive);
        match Self::open_stream(host.mixer.clone(), host.lost.clone()) {
            Ok((stream, rate, channels, description)) => {
                host.stream = Some(stream);
                host.output_rate = rate;
                host.channels = channels;
                host.description = description;
            }
            Err(reason) => {
                host.description =
                    format!("no output device ({reason}); sounds are decoded and discarded");
            }
        }
        host
    }

    /// Apply `law` to every voice opened from now on (X1: a restarted
    /// flight's, from its ruleset).
    pub fn set_pan_law(&mut self, law: PanLaw) {
        if law != self.pan_law {
            println!("audio: {}", law.describe());
        }
        self.pan_law = law;
    }

    /// The host with no device: the policy, the decoders and the mixer all
    /// run, and the mixer's output is discarded at the original's rate.
    pub fn null(archive: &[u8]) -> Self {
        let host = Self::null_inner(archive);
        if host.dump.is_some() {
            host.mixer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .capture();
        }
        host
    }

    fn null_inner(archive: &[u8]) -> Self {
        let descriptors = sound_descriptors();
        let mut policy = PolicyTable::new();
        policy.install(&descriptors);
        let bank = SoundBank::load(archive);
        let mut mixer = Mixer::new();
        mixer.set_levels(crate::sound_settings::levels());
        Self {
            policy,
            slots: vec![
                VoiceSlot {
                    busy: false,
                    options: 0,
                    resource: 0,
                };
                MAX_VOICES
            ],
            voices: (0..MAX_VOICES).map(|_| None).collect(),
            mixer: Arc::new(Mutex::new(mixer)),
            stream: None,
            lost: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            reopen_at: None,
            output_rate: NULL_DEVICE_RATE,
            channels: NULL_DEVICE_CHANNELS,
            description: format!("null device; {} sound resources", bank.resources()),
            warning: bank.file_sample(ENEMY_FIRE_SOUND),
            bank,
            null_backlog: 0.0,
            dump: std::env::var("MERCS_AUDIO_DUMP")
                .ok()
                .and_then(|path| std::fs::File::create(path).ok())
                .map(std::io::BufWriter::new),
            exempt: falloff_exempt(),
            trace: std::env::var("MERCS_AUDIO_TRACE")
                .ok()
                .and_then(|value| value.trim().parse().ok()),
            muted: resource_list("MERCS_AUDIO_MUTE"),
            solo: resource_list("MERCS_AUDIO_SOLO"),
            silenced: 0,
            start_ups: HashMap::new(),
            start_up_twice: std::env::var(START_UP_TWICE_ENV).is_ok_and(|v| {
                let v = v.trim();
                v == "1" || v.eq_ignore_ascii_case("on")
            }),
            repeated_start_ups: 0,
            pan_law: PanLaw::from_env(),
            requested: 0,
            played: 0,
            refused: 0,
            no_slot: 0,
            out_of_range: 0,
            yielded: 0,
            missing: 0,
            falloff: Falloff::from_env(),
            census: HashMap::new(),
            own_played: 0,
            own_taken: 0,
            clock: 0.0,
            opened_at: vec![0.0; MAX_VOICES],
            voice_slot: None,
            voice_tail: None,
            voice_queue: std::collections::VecDeque::new(),
            gains: vec![1.0; MAX_VOICES],
            lengths: vec![1.0; MAX_VOICES],
            library: None,
            held: held_loops::HeldLoops::default(),
            cockpit_view: true,
            structures: None,
        }
    }

    /// **The view the player hears from**: the cockpit's, or another
    /// (`Pilot::cockpit_view`), for the library's sounds by view (ADR 0208).
    pub fn set_cockpit_view(&mut self, cockpit: bool) {
        self.cockpit_view = cockpit;
    }

    /// The library's `landing_floor` (every landing heard, an Enhanced
    /// departure), and whether its trace is on; `None` with no library
    /// (Classic, *Original*) or a manifest with none.
    #[must_use]
    pub fn landing_floor(&self) -> Option<(f32, bool)> {
        let library = self.library.as_ref()?;
        library
            .landing_floor()
            .map(|floor| (floor, library.tracing()))
    }

    /// **Play this library in the archive's place** for the sounds it has
    /// pools for, or none (ADR 0208). Set once a flight, before its first
    /// request.
    pub fn set_library(&mut self, library: Option<crate::sound_library::Library>) {
        self.stop_held();
        self.library = library;
        self.start_ups.clear();
        self.structures = None;
    }

    /// **The building sound of each piece of the flight's scenery**, by
    /// its index ([`crate::sound_library::structure_kind`]); once a flight.
    pub fn set_structures(
        &mut self,
        structures: Vec<Option<crate::sound_library::StructureSound>>,
    ) {
        self.structures = Some(structures);
    }

    /// Whether [`Self::set_structures`] has been told this flight's, or
    /// there is no library to want them.
    #[must_use]
    pub fn structures_told(&self) -> bool {
        self.structures.is_some() || self.library.is_none()
    }

    /// **A start-up asked for again is the one already playing** (the
    /// owner, checklist 23: "Lets just fix it and have it play once rather
    /// than twice, consider it a bug-fix. No recovery required."). On
    /// bet1scn1 the simulation asks for each friendly Mech's start-up twice,
    /// one to four ticks apart, from the same place (ADR 0208's
    /// *Evidence*), and both played, the archive's sound as well as the
    /// library's: one sound started twice a moment apart. Whatever the
    /// simulation asks, the host plays a Mech's start-up once within
    /// [`crate::sound_library::SAME_START_UP_SECONDS`] of its first; a
    /// restart comes later than that. Both presets, as a fix; the
    /// simulation's requests are as they were, so nothing it carries moves.
    /// `true` where the request is that repeat and is not played.
    fn repeated_start_up(&mut self, request: &SoundRequest) -> bool {
        let mercs_sim::audio::SoundCue::ReactorStart { actor } = request.cue else {
            return false;
        };
        let clock = self.clock;
        let repeat = self
            .start_ups
            .get(&actor)
            .is_some_and(|&first| clock - first < crate::sound_library::SAME_START_UP_SECONDS);
        if !repeat {
            self.start_ups.insert(actor, clock);
            return false;
        }
        if self.start_up_twice {
            return false;
        }
        self.repeated_start_ups += 1;
        if self.trace == Some(request.resource) {
            println!(
                "audio trace: {} for actor {actor} at {clock:.2} s is that Mech's start-up again, not played",
                request.resource
            );
        }
        true
    }

    /// The library's spread by pool and sample, where one plays.
    #[must_use]
    pub fn library_census(&self) -> Option<String> {
        self.library
            .as_ref()
            .map(crate::sound_library::Library::census)
    }

    /// **The slot a library pool's next sample takes from its own pool**,
    /// where the pool already sounds its [`crate::sound_library::Library::max_voices`]:
    /// the oldest of them, whose tail the new sample's start covers. An
    /// autocannon fires four times a second and a remade shot rings for
    /// three to seven, so without it one held trigger fills every voice the
    /// fight has; the original's 1.6 s shot reaches six or seven at most.
    fn pool_overflow(&self, pool: usize) -> Option<usize> {
        let library = self.library.as_ref()?;
        let mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        let own: Vec<usize> = (0..MAX_VOICES)
            .filter(|&slot| {
                matches!(
                    self.voices[slot].as_ref().map(|v| &v.body),
                    Some(VoiceBody::Library { pool: p }) if *p == pool
                ) && mixer.is_playing(slot)
            })
            .collect();
        if own.len() < library.max_voices(pool) {
            return None;
        }
        own.into_iter()
            .min_by(|a, b| self.opened_at[*a].total_cmp(&self.opened_at[*b]))
    }

    /// **Host work, a labelled stand-in, and only with the [`Falloff`] on.**
    /// When the recovered allocator refuses a request because every slot is
    /// busy and none outranks, the original stops there; and in the
    /// original the same sixteen voices are filled the same way, by every
    /// actor's footsteps and fire at full level from anywhere, so what
    /// keeps an impact beside the listener audible there is not read. Here
    /// the falloff knows how loud each voice is and the mixer how much each
    /// has left, so a request at least as loud as some resident takes the
    /// resident with the least to lose — its level times the **fraction**
    /// of itself it has left to play, the oldest among equals. The fraction
    /// and not the seconds: a flight showed the seconds making every short
    /// sound the victim of every long one, a laser's 1.7 s or a launch's
    /// 2.8 s outliving impact after impact cut with half of its 0.8 s to
    /// go. A request quieter than everything playing is still refused.
    fn yield_quietest(&self, gain: f32) -> Option<usize> {
        self.falloff?;
        let mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        // What each candidate stands to lose: its level times the fraction
        // of itself it has left. A footstep three quarters through loses
        // less than a launch a third through, and both less than an impact
        // that has only just begun, however short it is.
        #[allow(clippy::cast_possible_truncation)]
        let loss = |index: usize| {
            self.gains[index]
                * (mixer.remaining_samples(index) / self.lengths[index].max(1.0)).min(1.0) as f32
        };
        self.slots
            .iter()
            .enumerate()
            .filter(|(index, slot)| slot.busy && self.gains[*index] <= gain)
            .min_by(|a, b| {
                loss(a.0)
                    .total_cmp(&loss(b.0))
                    .then(self.opened_at[a.0].total_cmp(&self.opened_at[b.0]))
            })
            .map(|(index, _)| index)
    }

    /// The per-resource census, one row per resource that ever held a slot
    /// while a request was refused, most often first, then the rest that
    /// were refused; a line each.
    #[must_use]
    pub fn census_report(&self) -> String {
        let mut rows: Vec<(i32, ResourceCensus)> = self
            .census
            .iter()
            .map(|(id, census)| (*id, *census))
            .collect();
        rows.sort_by(|a, b| {
            b.1.requested
                .cmp(&a.1.requested)
                .then(b.1.holding_at_refusal.cmp(&a.1.holding_at_refusal))
        });
        let mut out = String::new();
        for (id, c) in rows.iter().take(24) {
            let policy = self.policy.get(*id);
            let priority = mercs_sim::audio::classic_request_priority(policy);
            let life = if c.freed > 0 {
                format!("{:.2} s", c.seconds_lived / c.freed as f32)
            } else {
                "-".to_string()
            };
            out.push_str(&format!(
                "audio census: resource {id} priority {priority}: {} requested, {} opened, {} out of range, refused {} for no slot, {} at its limit, {} exclusive; holding a slot at {} refusals, mean life {life}, {} of {} freed cut short\n",
                c.requested, c.opened, c.out_of_range, c.refused_no_slot, c.refused_concurrency, c.refused_exclusive, c.holding_at_refusal, c.cut_short, c.freed
            ));
        }
        out
    }

    /// How many sounds came from the archive and how many from the loose
    /// `keating` directory beside it, which is how a run that cannot find
    /// the instructor's lines says so.
    #[must_use]
    pub fn bank_description(&self) -> String {
        format!(
            "{} sound resources, {} of them loose files beside the archive ({}=<directory> names it)",
            self.bank.resources(),
            self.bank.loose(),
            mercs_assets::loose_sounds::DIRECTORY_ENV,
        )
    }

    /// The counters, one line, for the self-test and the flight's close.
    #[must_use]
    pub fn summary(&self) -> String {
        let (rendered, clipped) = self
            .mixer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clipping();
        #[allow(clippy::cast_precision_loss)]
        let clipped_percent = if rendered > 0 {
            clipped as f64 * 100.0 / rendered as f64
        } else {
            0.0
        };
        format!(
            "{} requests, {} voices opened ({} by yielding a quieter voice), {} refused ({} for no slot), {} out of range, {} silenced by mute or solo, {} repeated start-ups not played ({START_UP_TWICE_ENV}=on plays them), {} missing, {} live; {clipped_percent:.1}% of frames clipped",
            self.requested,
            self.played,
            self.yielded,
            self.refused,
            self.no_slot,
            self.out_of_range,
            self.silenced,
            self.repeated_start_ups,
            self.missing,
            self.live_voices()
        )
    }

    fn open_stream(
        mixer: Arc<Mutex<Mixer>>,
        lost: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<(cpal::Stream, u32, usize, String), String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default output device".to_string())?;
        let name = device
            .name()
            .unwrap_or_else(|_| "unnamed device".to_string());
        let supported = device
            .default_output_config()
            .map_err(|error| format!("{name}: {error}"))?;
        let rate = supported.sample_rate().0;
        let channels = usize::from(supported.channels());
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let stream = match format {
            cpal::SampleFormat::F32 => {
                build_stream::<f32>(&device, &config, mixer, lost, channels, rate)
            }
            cpal::SampleFormat::I16 => {
                build_stream::<i16>(&device, &config, mixer, lost, channels, rate)
            }
            cpal::SampleFormat::U16 => {
                build_stream::<u16>(&device, &config, mixer, lost, channels, rate)
            }
            cpal::SampleFormat::I32 => {
                build_stream::<i32>(&device, &config, mixer, lost, channels, rate)
            }
            other => return Err(format!("{name}: unsupported sample format {other}")),
        }
        .map_err(|error| format!("{name}: {error}"))?;
        stream.play().map_err(|error| format!("{name}: {error}"))?;
        Ok((
            stream,
            rate,
            channels,
            format!("{name}, {rate} Hz, {channels} channels, {format}"),
        ))
    }

    /// Let go of a stream its device has abandoned, and try the default
    /// device again a little later — and again, at a pace that costs nothing,
    /// until one opens. Between the two the null device's drain runs, so the
    /// voices and the spoken lines still finish on time, unheard.
    fn recover_device(&mut self) {
        const RETRY_SECONDS: f32 = 2.0;
        if self.lost.swap(false, std::sync::atomic::Ordering::Relaxed) && self.stream.is_some() {
            self.stream = None;
            self.null_backlog = 0.0;
            self.reopen_at = Some(self.clock + RETRY_SECONDS);
            eprintln!("audio: the output device went away; looking for another");
        }
        if self.stream.is_some() || self.reopen_at.is_none_or(|at| self.clock < at) {
            return;
        }
        match Self::open_stream(self.mixer.clone(), self.lost.clone()) {
            Ok((stream, rate, channels, description)) => {
                eprintln!("audio: {description}");
                self.stream = Some(stream);
                self.output_rate = rate;
                self.channels = channels;
                self.description = description;
                self.reopen_at = None;
            }
            Err(_) => self.reopen_at = Some(self.clock + RETRY_SECONDS),
        }
    }

    /// What the host opened, for the client's first audio line.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Voices playing now.
    #[must_use]
    pub fn live_voices(&self) -> usize {
        self.slots.iter().filter(|slot| slot.busy).count()
    }

    /// Speak one line: `0x10010329`, and the pump that precedes it.
    ///
    /// **One voice, and a second line waits for it — corrected 2026-09-12.**
    /// This read *and the new line takes it*, which is one arm of the pump
    /// read as the whole of it. There is a real queue: `0x100A6318` is eight
    /// entries of `0x53` bytes chained through `+0x4F`, `0x1000FEC0` appends
    /// to it, and the pump `0x100105C5` commits the head. What the pump stops
    /// (`[0x102EC738]`) is an entry whose **priority at `+0x18` is below
    /// `0x50`**, and the mission tables' completion lines are enqueued at
    /// exactly `0x50` by `0x10010B21` while 131 of the 140 described sounds
    /// carry `0x50` in their own request byte. So in practice a line waits.
    ///
    /// The owner flew both faults. The first was orders in quick succession
    /// stacking several copies of a line milliseconds apart, which the stop
    /// fixed; the second was the training instructor's consecutive lines each
    /// being cut off a moment in by the next, which is this. A line already in
    /// the queue, or already speaking, is refused rather than queued twice —
    /// `0x10010199`, on the clips' identity — and a line arriving at a full
    /// queue is dropped, as the insert does when it finds no free slot.
    ///
    /// **The tail follows the head on that same voice.** The committer
    /// registers it through three `[0x102EC718]` calls against the handle it
    /// just opened, so the second clip begins when the first ends. Here the
    /// tail is held and started by [`Self::service`] when the channel's slot
    /// falls idle, which is the same ordering by a different mechanism — this
    /// host has no callback into the mixer.
    ///
    /// A line is always non-placed: the computer and the lance are in the
    /// cockpit, not in the world.
    pub fn speak(&mut self, line: &SpokenLine) {
        // **A line waits for the one speaking.** The original's queue holds
        // it; only an entry below priority `0x50` is taken off the voice, and
        // every line this client commits is at or above it. See
        // [`Self::voice_queue`].
        if self.speaking() {
            // The insert refuses a line already in the queue rather than
            // queueing it twice — `0x10010199`, on the clips' identity.
            if self.voice_queue.contains(line) || self.voicing_line() == Some(*line) {
                return;
            }
            if self.voice_queue.len() < VOICE_QUEUE_DEPTH {
                self.voice_queue.push_back(*line);
            }
            return;
        }
        self.commit(line);
    }

    /// Whether the voice channel has something to say, now or next.
    #[must_use]
    pub fn speaking(&self) -> bool {
        self.voice_slot.is_some_and(|slot| self.slots[slot].busy) || self.voice_tail.is_some()
    }

    /// Everything waiting, dropped: the ending's voice flush, and what a
    /// caller wants when the mission it was talking about is over.
    pub fn flush_voice(&mut self) {
        self.voice_queue.clear();
        self.voice_tail = None;
        if let Some(slot) = self.voice_slot.take() {
            self.free(slot);
        }
    }

    /// **Whether the voice channel speaks a radio line now**: the mission's
    /// own or a lancemate's, not the Mech's computer (a line headed by one
    /// of `messages::COMPUTER`'s sounds). The cockpit's comms panel shows RX
    /// by it (the owner, 2026-10-30).
    #[must_use]
    pub fn voicing_radio(&self) -> bool {
        self.voicing_line().is_some_and(|line| {
            !mercs_sim::messages::COMPUTER
                .iter()
                .any(|message| message.sound == line.head)
        })
    }

    /// The line on the voice channel now, for the refusal above.
    fn voicing_line(&self) -> Option<SpokenLine> {
        let slot = self.voice_slot?;
        if !self.slots[slot].busy {
            return None;
        }
        Some(SpokenLine {
            head: self.slots[slot].resource,
            tail: self.voice_tail,
        })
    }

    /// Put a line on the voice channel now, stopping whatever is there.
    fn commit(&mut self, line: &SpokenLine) {
        // The pump's stop, before anything is opened.
        if let Some(slot) = self.voice_slot.take() {
            self.free(slot);
        }
        self.voice_tail = line.tail;
        let request = SoundRequest {
            resource: line.head,
            cue: mercs_sim::audio::SoundCue::Unnamed,
            options: SPOKEN_LINE_OPTIONS,
            position: None,
            // Non-placed, at full level and **centred**, which is what
            // `0x10010451` hands the enqueue: volume `0x64` and pan `0x40`.
            // The pan was zero here — below `PAN_MIN`, so every line the
            // computer and the lance spoke came from hard left.
            placement: Placement {
                delay_ticks: 0,
                volume: FULL_VOLUME,
                pan: PAN_CENTRE,
            },
        };
        self.request(&request, Kind::Speech);
        self.voice_slot = self.slot_playing(line.head);
        // A head that took no slot leaves the tail nothing to follow, and the
        // original's committer likewise gives up when the enqueue fails.
        if self.voice_slot.is_none() {
            self.voice_tail = None;
        }
    }

    /// The resource the voice channel is speaking, if any.
    ///
    /// Public because the audio probe watches it too: it is the one
    /// observation that tells three lines played in turn from three lines
    /// cutting each other off, which is what [`Self::voice_queue`] is for.
    #[must_use]
    pub fn voicing(&self) -> Option<i32> {
        self.voice_slot
            .filter(|slot| self.slots[*slot].busy)
            .map(|slot| self.slots[slot].resource)
    }

    /// The slot a resource was just opened in, for the voice channel to hold.
    ///
    /// The most recently opened, so a line whose clip is already sounding
    /// elsewhere in the world takes its own voice rather than adopting one.
    fn slot_playing(&self, resource: i32) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.busy && slot.resource == resource)
            .max_by(|a, b| {
                self.opened_at[a.0]
                    .partial_cmp(&self.opened_at[b.0])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
    }

    /// Start the held tail once the head's voice has finished, and forget the
    /// channel when it has nothing left to say.
    fn advance_voice_line(&mut self) {
        let Some(slot) = self.voice_slot else {
            // Nothing speaking: the next line waiting takes the channel.
            if let Some(next) = self.voice_queue.pop_front() {
                self.commit(&next);
            }
            return;
        };
        if self.slots[slot].busy {
            return;
        }
        self.voice_slot = None;
        let Some(tail) = self.voice_tail.take() else {
            if let Some(next) = self.voice_queue.pop_front() {
                self.commit(&next);
            }
            return;
        };
        let request = SoundRequest {
            resource: tail,
            cue: mercs_sim::audio::SoundCue::Unnamed,
            options: SPOKEN_LINE_OPTIONS,
            position: None,
            // Non-placed, at full level and **centred**, which is what
            // `0x10010451` hands the enqueue: volume `0x64` and pan `0x40`.
            // The pan was zero here — below `PAN_MIN`, so every line the
            // computer and the lance spoke came from hard left.
            placement: Placement {
                delay_ticks: 0,
                volume: FULL_VOLUME,
                pan: PAN_CENTRE,
            },
        };
        self.request(&request, Kind::Speech);
        self.voice_slot = self.slot_playing(tail);
    }

    /// Ask for a sound, as the original's one-shot call asks the
    /// middleware: through the policy, into a voice, at the placement's
    /// own level. What the probe and a non-positional request use. `kind`
    /// is what the player's levels take it for.
    pub fn request(&mut self, request: &SoundRequest, kind: Kind) {
        if self.repeated_start_up(request) || self.jets_held(request) {
            return;
        }
        let pool = self.library_pool(request, None);
        if pool.is_none() && request.cue.library_only() {
            return;
        }
        if let Some(pool) = pool.filter(|pool| self.is_held_pool(*pool)) {
            self.held_shot(pool, request, 1.0);
            return;
        }
        if let Some(pool) = pool.filter(|pool| self.is_stereo_pool(*pool)) {
            self.stereo_shot(pool, request, 1.0);
            return;
        }
        self.request_at_gain(request, kind, 1.0, pool);
    }

    /// Whether the library's `pool` plays both channels unplaced (ADR
    /// 0208): a one-shot of it is [`Self::stereo_shot`]'s.
    fn is_stereo_pool(&self, pool: usize) -> bool {
        self.library
            .as_ref()
            .is_some_and(|library| library.stereo(pool) && library.held(pool).is_none())
    }

    /// Whether the library's `pool` is a held loop (ADR 0275).
    fn is_held_pool(&self, pool: usize) -> bool {
        self.library
            .as_ref()
            .and_then(|library| library.held(pool))
            .is_some()
    }

    /// The library's pool for a request, if one plays and has one (ADR
    /// 0208). Once a request: a reactor's start-up is noted here, on the
    /// host's clock, so the same start-up asked for again is not a restart.
    /// The request is the player's own Mech's where it has no place or is
    /// within [`crate::sound_library::OWN_REACH_UNITS`] of `listener`.
    fn library_pool(&mut self, request: &SoundRequest, listener: Option<Vector3>) -> Option<usize> {
        let clock = self.clock;
        let own = match (request.position, listener) {
            (None, _) => true,
            (Some(at), Some(listener)) => {
                let (dx, dy, dz) = (at.x - listener.x, at.y - listener.y, at.z - listener.z);
                (dx * dx + dy * dy + dz * dz).sqrt() <= crate::sound_library::OWN_REACH_UNITS
            }
            (Some(_), None) => false,
        };
        let hearing = crate::sound_library::Hearing {
            own,
            cockpit: self.cockpit_view,
        };
        let distance = match (request.position, listener) {
            (Some(at), Some(listener)) => {
                let (dx, dy, dz) = (at.x - listener.x, at.y - listener.y, at.z - listener.z);
                (dx * dx + dy * dy + dz * dz).sqrt()
            }
            _ => 0.0,
        };
        let structures = self.structures.as_deref();
        let library = self.library.as_mut()?;
        // **The explosions of the owner's report of 2026-12-11** the host
        // chooses: a building's by its piece, the nuke's by the distance.
        let pool = match request.cue {
            mercs_sim::audio::SoundCue::Structure { scenery } => library.structure_pool(
                structures
                    .and_then(|kinds| kinds.get(usize::try_from(scenery).ok()?).copied())
                    .flatten(),
            ),
            mercs_sim::audio::SoundCue::Nuke => library.nuke_pool(distance, false),
            mercs_sim::audio::SoundCue::NukeShockwave => library.nuke_pool(distance, true),
            cue => library.resolve(cue, request.resource, hearing, clock),
        };
        // The trace's line of where an explosion of the report was placed.
        if library.tracing()
            && let Some(pool) = pool
            && !matches!(
                request.cue,
                mercs_sim::audio::SoundCue::Unnamed
                    | mercs_sim::audio::SoundCue::Weapon { .. }
                    | mercs_sim::audio::SoundCue::ReactorStart { .. }
                    | mercs_sim::audio::SoundCue::ReactorShutdown
            )
        {
            let at = request.position.unwrap_or_default();
            println!(
                "audio library: {:?} to pool {} at {:.2} s, at ({:.0}, {:.0}, {:.0}), {distance:.0} units from the listener",
                request.cue,
                library.name_of(pool),
                clock,
                at.x,
                at.y,
                at.z
            );
        }
        pool
    }

    /// The falloff's line for the start-up log, with the sounds exempt from
    /// it.
    #[must_use]
    pub fn falloff_description(&self) -> String {
        let law = Falloff::describe(self.falloff);
        if self.falloff.is_none() || self.exempt.is_empty() {
            return law;
        }
        let ids: Vec<String> = self.exempt.iter().map(i32::to_string).collect();
        format!(
            "{law}; exempt from it at the recovered level: {} ({}=<ids> adds)",
            ids.join(", "),
            FALLOFF_EXEMPT_ENV
        )
    }

    /// Ask for a sound heard from `listener`: the [`Falloff`], if there is
    /// one, scales the placement's volume by the distance between the
    /// listener and the request's position, and drops the request past
    /// its cutoff before it can take a slot. A request with no position
    /// is the listener's own and is not scaled.
    pub fn request_heard_from(
        &mut self,
        request: &SoundRequest,
        kind: Kind,
        listener: Vector3,
        listener_heading_degrees: f32,
    ) {
        // Both the local simulation and the server still send ENEMYFIR
        // events. Only the persistent warning may play it during flight.
        if request.resource == ENEMY_FIRE_SOUND
            || self.repeated_start_up(request)
            || self.jets_held(request)
        {
            return;
        }
        let mut request = *request;
        if self.pan_law == PanLaw::Soft
            && let Some(at) = request.position
        {
            // The same bearing and the same sign as the recovered law, with
            // the sine at its natural scale across the clamp's half-width.
            let bearing = (at.x - listener.x).atan2(at.z - listener.z).to_degrees();
            let swing = (listener_heading_degrees - bearing).to_radians().sin();
            let half_width = (mercs_sim::audio::PAN_MAX - mercs_sim::audio::PAN_CENTRE) as f32;
            #[allow(clippy::cast_possible_truncation)]
            let pan = mercs_sim::audio::PAN_CENTRE + (swing * half_width).round() as i32;
            request.placement.pan = pan.clamp(mercs_sim::audio::PAN_MIN, mercs_sim::audio::PAN_MAX);
        }
        let request = &request;
        let pool = self.library_pool(request, Some(listener));
        // A sound only a library plays, with no pool for it: nothing
        // (ADR 0208; the archive has no sound for it).
        if pool.is_none() && request.cue.library_only() {
            return;
        }
        // **The falloff, unless the sound is exempt from it**: an exempt
        // request takes the recovered level at any distance, as one with no
        // position does.
        let gain = match (self.falloff, request.position) {
            (Some(law), Some(at)) if !self.exempt.contains(&request.resource) => {
                let (dx, dy, dz) = (at.x - listener.x, at.y - listener.y, at.z - listener.z);
                let distance = (dx * dx + dy * dy + dz * dz).sqrt();
                match law.gain(distance) {
                    Some(gain) => gain,
                    None => {
                        self.requested += 1;
                        self.out_of_range += 1;
                        let census = self.census.entry(request.resource).or_default();
                        census.requested += 1;
                        census.out_of_range += 1;
                        if self.trace == Some(request.resource) {
                            println!(
                                "audio trace: {} dropped at {:.2} s, {:.0} units from the listener: at ({:.0}, {:.0}, {:.0}), listener ({:.0}, {:.0}, {:.0})",
                                request.resource,
                                self.clock,
                                distance,
                                at.x,
                                at.y,
                                at.z,
                                listener.x,
                                listener.y,
                                listener.z
                            );
                        }
                        return;
                    }
                }
            }
            _ => 1.0,
        };
        if let Some(pool) = pool.filter(|pool| self.is_held_pool(*pool)) {
            self.held_shot(pool, request, gain);
            return;
        }
        if let Some(pool) = pool.filter(|pool| self.is_stereo_pool(*pool)) {
            self.stereo_shot(pool, request, gain);
            return;
        }
        self.request_at_gain(request, kind, gain, pool);
    }

    fn request_at_gain(
        &mut self,
        request: &SoundRequest,
        kind: Kind,
        gain: f32,
        pool: Option<usize>,
    ) {
        self.requested += 1;
        if self.silenced_by_filter(request.resource) {
            self.silenced += 1;
            return;
        }
        self.census.entry(request.resource).or_default().requested += 1;
        let policy = self.policy.get(request.resource);
        let options = classic_request_options(request.options, policy);
        let rate = classic_playback_rate(policy);
        let mut yielded = false;
        // A library's pool at its voices takes its own oldest (ADR 0208).
        let reused = pool.and_then(|pool| self.pool_overflow(pool));
        let allocation = match reused {
            Some(slot) => Allocation::Stolen(slot),
            None => classic_allocate(&self.slots, request.resource, options, policy),
        };
        let slot = match allocation {
            Allocation::Idle(slot) | Allocation::Stolen(slot) => slot,
            Allocation::Refused(reason) => {
                let taken = if reason == RequestRefused::NoSlot {
                    self.yield_quietest(gain)
                } else {
                    None
                };
                match taken {
                    Some(slot) => {
                        yielded = true;
                        slot
                    }
                    None => {
                        self.refused += 1;
                        {
                            let census = self.census.entry(request.resource).or_default();
                            match reason {
                                RequestRefused::Concurrency => census.refused_concurrency += 1,
                                RequestRefused::Exclusive => census.refused_exclusive += 1,
                                RequestRefused::NoSlot => {}
                            }
                        }
                        if self.trace == Some(request.resource) {
                            let live: Vec<String> = self
                                .voices
                                .iter()
                                .enumerate()
                                .filter(|(_, voice)| {
                                    voice
                                        .as_ref()
                                        .is_some_and(|v| v.resource == request.resource)
                                })
                                .map(|(slot, _)| format!("{:.2}", self.gains[slot]))
                                .collect();
                            println!(
                                "audio trace: {} refused at {:.2} s ({reason:?}) at gain {gain:.2}, {} of it live at gains [{}], options {:#06x}, cue {:?}",
                                request.resource,
                                self.clock,
                                live.len(),
                                live.join(", "),
                                options,
                                request.cue
                            );
                        }
                        if reason == RequestRefused::NoSlot {
                            self.no_slot += 1;
                            self.census
                                .entry(request.resource)
                                .or_default()
                                .refused_no_slot += 1;
                            for slot in &self.slots {
                                if slot.busy {
                                    self.census
                                        .entry(slot.resource)
                                        .or_default()
                                        .holding_at_refusal += 1;
                                }
                            }
                        }
                        return;
                    }
                }
            }
        };
        // **A library's sample in the resource's place** (ADR 0208): on the
        // slot the policy gave, at the placement's volume and pan and the
        // falloff's gain, times the pool's own.
        if let Some(pool) = pool
            && let Some(pick) = self
                .library
                .as_mut()
                .and_then(|library| library.pick(pool, request.resource))
        {
            self.free_for(slot, Some(request.resource));
            {
                let pan = if self.pan_law == PanLaw::Centre {
                    mercs_sim::audio::PAN_CENTRE
                } else {
                    request.placement.pan
                };
                let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
                // The pool's rate, drawn within its spread, over the
                // sample's own: quicker and higher above 1.
                #[allow(clippy::cast_possible_truncation)]
                let rate = (pick.sound.rate as f32 * pick.rate).round() as i32;
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
                mixer.play_library(
                    slot,
                    kind,
                    pick.sound.samples.clone(),
                    rate,
                    request.placement.volume as f32 / 100.0 * gain * pick.gain,
                    pan as f32 / 127.0,
                );
            }
            if self
                .library
                .as_ref()
                .is_some_and(|l| l.tracing() && l.body_pool(pick.pool))
            {
                println!(
                    "audio library: {} placed {} for {} at {:.3} s in slot {slot}, 1 channel, pan {}, volume {}, gain {gain:.3}",
                    self.library.as_ref().map_or("", |l| l.name_of(pick.pool)),
                    pick.file,
                    request.resource,
                    self.clock,
                    request.placement.pan,
                    request.placement.volume
                );
            }
            self.voices[slot] = Some(Voice {
                body: VoiceBody::Library { pool: pick.pool },
                resource: request.resource,
            });
            self.opened(
                slot,
                request,
                options,
                gain,
                yielded,
                pick.sound.samples.len(),
            );
            return;
        }
        let Some((mut decoder, container_rate, length)) = self.bank.decoder(request.resource)
        else {
            self.missing += 1;
            return;
        };
        self.free_for(slot, Some(request.resource));
        if self.trace == Some(request.resource) {
            println!(
                "audio trace: {} opened at {:.2} s in slot {slot}, gain {gain:.2}, volume {}, pan {}, yielded {yielded}",
                request.resource, self.clock, request.placement.volume, request.placement.pan
            );
        }
        let stream = {
            let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            let mut stream = VoiceStream::new(slot, container_rate.unwrap_or(rate), &mut *mixer);
            // The placement's volume and pan, as the slot update sets them
            // on the sample: the volume's hundred is full level, and the pan
            // runs `0` left to `127` right about the centre `64`. The
            // falloff's gain, host work, multiplies the volume.
            #[allow(clippy::cast_precision_loss)]
            {
                mixer.set_kind(slot, kind);
                mixer.set_gain(slot, request.placement.volume as f32 / 100.0 * gain);
                let pan = if self.pan_law == PanLaw::Centre {
                    mercs_sim::audio::PAN_CENTRE
                } else {
                    request.placement.pan
                };
                mixer.set_pan(slot, pan as f32 / 127.0);
            }
            stream.prime(&mut *decoder, &mut *mixer);
            stream
        };
        self.voices[slot] = Some(Voice {
            body: VoiceBody::Streamed { stream, decoder },
            resource: request.resource,
        });
        self.opened(slot, request, options, gain, yielded, length);
    }

    /// The slot's bookkeeping once a voice is open on it, either kind.
    fn opened(
        &mut self,
        slot: usize,
        request: &SoundRequest,
        options: u16,
        gain: f32,
        yielded: bool,
        length: usize,
    ) {
        self.slots[slot] = VoiceSlot {
            busy: true,
            options,
            resource: request.resource,
        };
        self.policy.voice_started(request.resource);
        self.played += 1;
        if yielded {
            self.yielded += 1;
        }
        self.census.entry(request.resource).or_default().opened += 1;
        self.opened_at[slot] = self.clock;
        self.gains[slot] = gain;
        #[allow(clippy::cast_precision_loss)]
        {
            self.lengths[slot] = length as f64;
        }
    }

    /// **Hold the sound while the mission holds** — the mission menu, or `P`
    /// — and let it go on where it stopped. Ours, as the menu is (ADR 0031):
    /// whether the original's menu held its sound is not read.
    pub fn set_paused(&mut self, paused: bool) {
        self.mixer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_paused(paused);
    }

    fn silenced_by_filter(&self, resource: i32) -> bool {
        self.muted.contains(&resource) || (!self.solo.is_empty() && !self.solo.contains(&resource))
    }

    /// One uninterrupted sample loop per warning interval. The mixer holds
    /// its cursor through a pause and fades the last 10 ms on release.
    pub fn set_incoming(&mut self, active: bool, held: bool) {
        let Some(pcm) = &self.warning else { return };
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        if !active || self.silenced_by_filter(ENEMY_FIRE_SOUND) {
            if held {
                mixer.stop(WARNING_VOICE);
            } else {
                mixer.release(WARNING_VOICE, 0.010);
            }
            return;
        }
        if !held && (!mixer.is_playing(WARNING_VOICE) || mixer.releasing(WARNING_VOICE)) {
            Self::start_loop(&mut mixer, WARNING_VOICE, Kind::Effects, pcm, 1.0);
            mixer.set_pan(WARNING_VOICE, 64.0 / 127.0);
        }
        mixer.set_held(WARNING_VOICE, held);
    }

    fn start_loop(mixer: &mut Mixer, voice: usize, kind: Kind, pcm: &PcmBlocks, gain: f32) {
        use mercs_audio::Device;
        mixer.stop(voice);
        mixer.set_sample_type(voice, mercs_audio::SAMPLE_TYPE_MONO_8);
        mixer.set_playback_rate(voice, pcm.rate());
        mixer.submit(voice, 0, pcm.samples());
        mixer.set_looping(voice, true);
        mixer.set_kind(voice, kind);
        mixer.set_gain(voice, gain);
        mixer.start(voice);
    }

    /// **Open a sound task's voice** in its own slot (`0..EMITTER_SLOTS`),
    /// the resource's samples whole and looping, as the update allocates a
    /// file sample and sets its loop count to zero (`0x10007428`,
    /// `0x100074C8`). `false` where the bank holds no such resource, which
    /// leaves the slot free, as the handler's failed load does
    /// (`0x10007437`). An `SFLX` opens too, decoded whole: the runner
    /// decides whether to ask (the original's entry cannot open one; see
    /// [`SoundBank::file_sample`]).
    pub fn emitter_open(&mut self, slot: usize, kind: Kind, resource: i32) -> bool {
        if slot >= mercs_audio::emitter::EMITTER_SLOTS {
            return false;
        }
        let Some(pcm) = self.bank.file_sample(resource) else {
            return false;
        };
        let voice = MAX_VOICES + slot;
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        Self::start_loop(&mut mixer, voice, kind, &pcm, 0.0);
        true
    }

    /// **A pass's placement of a sound task's voice**: the volume (`0..=127`
    /// as the middleware takes it; the update's is at most 25), the pan
    /// (`0` left to `127` right) and the rate, as the update sets all three
    /// every pass (`0x1000753D`–`0x1000755B`). The volume maps to a gain as
    /// a one-shot's does, a hundred to full.
    pub fn emitter_set(&mut self, slot: usize, volume: i32, pan: i32, rate: i32) {
        use mercs_audio::Device;
        let voice = MAX_VOICES + slot;
        let pan = if self.pan_law == PanLaw::Centre {
            mercs_sim::audio::PAN_CENTRE
        } else {
            pan
        };
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        #[allow(clippy::cast_precision_loss)]
        {
            mixer.set_gain(voice, volume as f32 / 100.0);
            mixer.set_pan(voice, pan as f32 / 127.0);
        }
        mixer.set_playback_rate(voice, rate);
    }

    /// End a sound task's voice and free its slot (`0x1000759C`).
    pub fn emitter_close(&mut self, slot: usize) {
        self.mixer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stop(MAX_VOICES + slot);
    }

    /// **Hold the sound tasks' voices** where they are, or let them go on.
    pub fn set_emitters_held(&mut self, held: bool) {
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        for slot in 0..mercs_audio::emitter::EMITTER_SLOTS {
            mixer.set_held(MAX_VOICES + slot, held);
        }
    }

    /// **Play a sound of the project's own** (the owner's thunder) on the
    /// voices kept for them (`mercs_audio::own::OWN_VOICES`, after the
    /// one-shots' sixteen and the sound tasks' eight), once, at full depth:
    /// `volume` `0..=1`, `pan` `0` left to `127` right as a placed sound's,
    /// held from the start while `held`. No fight's sound can take one of
    /// these voices and none of these can take a fight's. With every one
    /// sounding, the one with the least left to play is taken. The voice it
    /// took. The mute and solo instruments name archive sounds and leave
    /// these alone, so `MERCS_AUDIO_SOLO` can set the fight's sounds aside
    /// to hear one of these.
    pub fn own_play(
        &mut self,
        sound: &mercs_audio::own::OwnSound,
        kind: Kind,
        volume: f32,
        pan: i32,
        held: bool,
    ) -> usize {
        let pan = if self.pan_law == PanLaw::Centre {
            mercs_sim::audio::PAN_CENTRE
        } else {
            pan
        };
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        let voices = mercs_audio::FIRST_OWN_VOICE..mercs_audio::FIRST_HELD_VOICE;
        let voice = match voices.clone().find(|v| !mixer.is_playing(*v)) {
            Some(idle) => idle,
            None => {
                self.own_taken += 1;
                voices
                    .min_by(|a, b| {
                        mixer
                            .remaining_samples(*a)
                            .total_cmp(&mixer.remaining_samples(*b))
                    })
                    .unwrap_or(mercs_audio::FIRST_OWN_VOICE)
            }
        };
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
        mixer.play_wide(
            voice,
            kind,
            sound.samples.clone(),
            sound.rate as i32,
            volume,
            pan as f32 / 127.0,
        );
        mixer.set_held(voice, held);
        self.own_played += 1;
        voice
    }

    /// **Hold the project's own sounds** where they are, or let them go on:
    /// the mission menu, the pause key and a lost focus, as the sound
    /// tasks' and the music's hold.
    /// **An archive sound's samples, whole**, at full depth, and its rate:
    /// for a sound of the project's own made from one (item 10's rock
    /// breaking, `dressing::rubble`). Decoded as a sound task's file sample
    /// is; `None` where the archive has none.
    #[must_use]
    pub fn archive_sound(&self, resource: i32) -> Option<mercs_audio::own::OwnSound> {
        let pcm = self.bank.file_sample(resource)?;
        let samples: Vec<i16> = pcm
            .samples()
            .iter()
            .map(|&s| (i16::from(s) - 128) << 8)
            .collect();
        Some(mercs_audio::own::OwnSound {
            samples: samples.into(),
            rate: u32::try_from(pcm.rate()).ok()?,
        })
    }

    pub fn set_own_held(&mut self, held: bool) {
        let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        for voice in mercs_audio::FIRST_OWN_VOICE..mercs_audio::MIXER_VOICES {
            mixer.set_held(voice, held);
        }
    }

    /// **The pan a placed sound gets** heard from `listener` facing
    /// `heading_degrees`, by the host's [`PanLaw`]: the soft law the owner
    /// chose, the recovered law (`0x100071E9`) under `classic`, or the centre.
    /// The bearing is the one [`Self::request_heard_from`] takes.
    #[must_use]
    pub fn pan_for(&self, listener: Vector3, heading_degrees: f32, at: Vector3) -> i32 {
        let bearing = (at.x - listener.x).atan2(at.z - listener.z).to_degrees();
        match self.pan_law {
            PanLaw::Centre => mercs_sim::audio::PAN_CENTRE,
            PanLaw::Classic => mercs_sim::audio::classic_pan(heading_degrees, bearing),
            PanLaw::Soft => {
                let swing = (heading_degrees - bearing).to_radians().sin();
                let half_width = (mercs_sim::audio::PAN_MAX - mercs_sim::audio::PAN_CENTRE) as f32;
                #[allow(clippy::cast_possible_truncation)]
                let pan = mercs_sim::audio::PAN_CENTRE + (swing * half_width).round() as i32;
                pan.clamp(mercs_sim::audio::PAN_MIN, mercs_sim::audio::PAN_MAX)
            }
        }
    }

    /// Answer the mixer's completions with refills, and free the voices
    /// whose streams have finished. `seconds` is the frame's real time, which
    /// only the null device needs: it drains that much output so its voices
    /// complete as a real device's would.
    pub fn service(&mut self, seconds: f32) {
        self.clock += seconds.max(0.0);
        self.recover_device();
        let completions = {
            let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
            // The player's levels as the mission menu last left them.
            mixer.set_levels(crate::sound_settings::levels());
            if self.stream.is_none() {
                self.null_backlog += seconds.clamp(0.0, 0.25) * self.output_rate as f32;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let frames = self.null_backlog.floor() as usize;
                self.null_backlog -= frames as f32;
                let mut discard = vec![0.0f32; frames * self.channels];
                mixer.render(&mut discard, self.channels, self.output_rate);
            }
            if let Some(dump) = self.dump.as_mut() {
                use std::io::Write;
                for sample in mixer.take_capture() {
                    let _ = dump.write_all(&sample.to_le_bytes());
                }
            }
            mixer.take_completions()
        };
        for (slot, count) in completions.iter().enumerate() {
            for _ in 0..*count {
                let Some(Voice {
                    body: VoiceBody::Streamed { stream, decoder },
                    ..
                }) = self.voices[slot].as_mut()
                else {
                    break;
                };
                let mut mixer = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
                stream.on_buffer_complete(&mut **decoder, &mut *mixer);
            }
            if self.finished(slot) {
                self.free(slot);
            }
        }
        // The line's second clip, once its first has ended. The original hangs
        // it off the head's own voice; here the channel is polled, which is the
        // same ordering with the callback this host does not have.
        self.advance_voice_line();
        self.service_held();
    }

    /// Silence a slot and return it to the pool.
    fn free(&mut self, slot: usize) {
        self.free_for(slot, None);
    }

    /// Whether the slot's voice has played out: its stream finished, or a
    /// library sample's mixer voice idle.
    fn finished(&self, slot: usize) -> bool {
        match self.voices[slot].as_ref().map(|v| &v.body) {
            Some(VoiceBody::Streamed { stream, .. }) => stream.state() == StreamState::Finished,
            Some(VoiceBody::Library { .. }) => !self
                .mixer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_playing(slot),
            None => false,
        }
    }

    /// Free a slot, naming the resource that is taking it if one is.
    fn free_for(&mut self, slot: usize, taken_by: Option<i32>) {
        let finished = self.finished(slot);
        if let Some(voice) = self.voices[slot].take() {
            if self.trace == Some(voice.resource) && !finished {
                let remaining = self
                    .mixer
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remaining_samples(slot);
                println!(
                    "audio trace: {} cut at {:.2} s after {:.2} s played, {:.2} s left ({:.0}% of it), gain {:.2}, taken by {:?}",
                    voice.resource,
                    self.clock,
                    self.clock - self.opened_at[slot],
                    remaining / f64::from(NULL_DEVICE_RATE),
                    remaining * 100.0 / self.lengths[slot].max(1.0),
                    self.gains[slot],
                    taken_by
                );
            }
            self.policy.voice_ended(voice.resource);
            let census = self.census.entry(voice.resource).or_default();
            census.freed += 1;
            census.seconds_lived += self.clock - self.opened_at[slot];
            if !finished {
                census.cut_short += 1;
            }
            self.mixer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .stop(slot);
        }
        self.slots[slot] = VoiceSlot {
            busy: false,
            options: 0,
            resource: 0,
        };
    }
}

/// Play two sounds through the real device and report: the clan LRM's
/// launch (resource 634, the first weapon sound the catalog names) and the
/// crash, for four seconds of wall time. What `--audio-probe` runs, so the
/// device can be checked without flying a mission.
pub fn probe(archive: &[u8]) {
    let mut host = SoundHost::open(archive);
    println!("audio: {}", host.description());
    // **`MERCS_AUDIO_PROBE=<ids>` speaks them on the voice channel instead**,
    // which is the path a mission table's completion sound takes and the one
    // the third campaign flight reported silent. Ordinary requests otherwise.
    let spoken: Vec<i32> = std::env::var("MERCS_AUDIO_PROBE")
        .ok()
        .map(|value| {
            value
                .split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default();
    if spoken.is_empty() {
        for resource in [634, mercs_sim::audio::CRASH_SOUND] {
            let request = SoundRequest {
                resource,
                cue: mercs_sim::audio::SoundCue::Unnamed,
                options: 0,
                position: None,
                placement: mercs_sim::audio::classic_placement(None, false, 0.0)
                    .expect("a non-positional request always places"),
            };
            host.request(&request, Kind::Effects);
        }
    } else {
        // **Committed in one go, as a step that completes three objectives
        // does**, and then serviced until the channel falls quiet. The queue
        // is what makes each play in full; a host that supersedes shows here
        // as three lines heard for a fraction of a second each.
        for resource in &spoken {
            let Some(line) = mercs_sim::audio::SpokenLine::new(*resource, -1) else {
                println!("audio: SNDS {resource} is not a line");
                continue;
            };
            host.speak(&line);
        }
        println!(
            "audio: {} lines committed in one step, {} live",
            spoken.len(),
            host.live_voices()
        );
        let started = std::time::Instant::now();
        let mut last = started;
        let mut heard: Vec<(i32, f32)> = Vec::new();
        let mut current: Option<(i32, f32)> = None;
        while started.elapsed().as_secs_f32() < 120.0 {
            std::thread::sleep(std::time::Duration::from_millis(16));
            let now = std::time::Instant::now();
            host.service(now.duration_since(last).as_secs_f32());
            last = now;
            let at = started.elapsed().as_secs_f32();
            match (current, host.voicing()) {
                (Some((was, from)), Some(playing)) if was != playing => {
                    heard.push((was, at - from));
                    current = Some((playing, at));
                }
                (None, Some(playing)) => current = Some((playing, at)),
                (Some((was, from)), None) => {
                    heard.push((was, at - from));
                    current = None;
                }
                _ => {}
            }
            if current.is_none() && heard.len() >= spoken.len() {
                break;
            }
        }
        for (resource, seconds) in &heard {
            println!("audio: SNDS {resource} was heard for {seconds:.2} s");
        }
        println!(
            "audio: {} of {} lines heard, over {:.2} s",
            heard.len(),
            spoken.len(),
            started.elapsed().as_secs_f32()
        );
    }
    println!("audio: {}", host.summary());
    let started = std::time::Instant::now();
    let mut last = started;
    while started.elapsed().as_secs_f32() < 4.0 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        let now = std::time::Instant::now();
        host.service(now.duration_since(last).as_secs_f32());
        last = now;
        if host.live_voices() == 0 && started.elapsed().as_secs_f32() > 0.5 {
            break;
        }
    }
    println!(
        "audio: {} voices live after {:.2} s",
        host.live_voices(),
        started.elapsed().as_secs_f32()
    );
}

/// The output callback: the mixer rendered into the device's own sample
/// type. One scratch buffer, grown to the callback's size and kept.
fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    lost: Arc<std::sync::atomic::AtomicBool>,
    channels: usize,
    rate: u32,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let mut scratch: Vec<f32> = Vec::new();
    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            if crate::lifecycle::silence_if_off_screen(data) {
                return;
            }
            scratch.clear();
            scratch.resize(data.len(), 0.0);
            mixer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .render(&mut scratch, channels, rate);
            for (out, sample) in data.iter_mut().zip(&scratch) {
                *out = T::from_sample(*sample);
            }
        },
        move |error| {
            eprintln!("audio: stream error: {error}");
            lost.store(true, std::sync::atomic::Ordering::Relaxed);
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn archive() -> Option<Vec<u8>> {
        std::env::var("MERCS_PRJ")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
    }

    fn render_warning(host: &SoundHost, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames];
        host.mixer
            .lock()
            .unwrap()
            .render(&mut out, 1, NULL_DEVICE_RATE);
        out
    }

    #[test]
    fn incoming_warning_holds_one_cursor_and_releases_between_intervals() {
        let mut host = SoundHost::null(&[]);
        host.set_incoming(true, false);
        assert!(!host.mixer.lock().unwrap().is_playing(WARNING_VOICE));
        host.warning = Some(PcmBlocks::from_samples(vec![150, 160, 170, 180], 11025));
        host.set_incoming(true, false);
        let first = render_warning(&host, 4);
        assert!(first[0] > 0.0 && first[0] != first[1]);
        for frame in 0..13 {
            host.set_incoming(true, false);
            assert_eq!(render_warning(&host, 1)[0], first[frame % 4]);
        }
        host.set_incoming(true, true);
        assert_eq!(render_warning(&host, 9), vec![0.0; 9]);
        host.set_incoming(true, false);
        assert_eq!(render_warning(&host, 1)[0], first[1]);
        host.set_paused(true);
        assert_eq!(render_warning(&host, 9), vec![0.0; 9]);
        host.set_paused(false);
        assert_eq!(render_warning(&host, 1)[0], first[2]);
        host.set_incoming(false, false);
        let tail = render_warning(&host, 120);
        assert!(tail[0] > tail[100] && tail[100] > 0.0);
        assert!(tail[111..].iter().all(|&v| v == 0.0));
        assert!(!host.mixer.lock().unwrap().is_playing(WARNING_VOICE));
        host.set_incoming(true, false);
        assert_eq!(render_warning(&host, 4), first);
        host.set_incoming(false, false);
        host.set_incoming(true, false);
        assert_eq!(render_warning(&host, 4), first);
        host.set_library(None);
        assert_eq!(render_warning(&host, 4), vec![0.0; 4]);
        host.muted.push(ENEMY_FIRE_SOUND);
        host.set_incoming(true, false);
        assert_eq!(render_warning(&host, 4), vec![0.0; 4]);
    }

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn incoming_warning_overlaps_match_one_copy_of_the_archive_sample() {
        let mut host = SoundHost::null(&archive().expect("set MERCS_PRJ"));
        let frames = host.warning.as_ref().unwrap().samples().len();
        let request = SoundRequest {
            resource: ENEMY_FIRE_SOUND,
            options: 0,
            cue: Default::default(),
            position: None,
            placement: Placement {
                delay_ticks: 0,
                volume: FULL_VOLUME,
                pan: PAN_CENTRE,
            },
        };
        host.set_incoming(true, false);
        let single = render_warning(&host, frames);
        assert!(single.iter().any(|&v| v.abs() > 0.01));
        for chunk in single.chunks(317) {
            for _ in 0..3 {
                host.request_heard_from(&request, Kind::Effects, Vector3::default(), 0.0);
            }
            host.set_incoming(true, false);
            assert_eq!(render_warning(&host, chunk.len()), chunk);
            assert_eq!(host.live_voices(), 0, "no duplicate one-shots");
        }
        host.set_incoming(false, false);
        assert!(render_warning(&host, 256)[128..].iter().all(|&v| v == 0.0));
    }

    /// **One line speaks at a time, and its second clip follows the first.**
    ///
    /// The two properties [`SoundHost::speak`] is built from, both recovered:
    /// the pump stops `[0x100A65B4]` before committing the next line, and the
    /// committer chains the tail onto the head's own voice. Without them, two
    /// orders in quick succession layer and *All points* speaks both pilots at
    /// once — which is what a flight reported.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_line_holds_one_voice_and_its_tail_follows_its_head() {
        let Some(bytes) = archive() else {
            return;
        };
        let mut host = SoundHost::null(&bytes);
        // Two distinct clan LRM/SRM launches, which the catalog names and the
        // archive certainly holds.
        let (head, tail) = (634, 628);

        host.speak(&SpokenLine {
            head,
            tail: Some(tail),
        });
        assert_eq!(
            host.voicing(),
            Some(head),
            "the head takes the channel at once"
        );
        assert_eq!(host.voice_tail, Some(tail), "and the tail waits on it");

        // Run the clock out past the head. The null device drains its own
        // output, so servicing advances the voice exactly as a real one would.
        for _ in 0..400 {
            host.service(0.05);
            if host.voicing() == Some(tail) {
                break;
            }
        }
        assert_eq!(
            host.voicing(),
            Some(tail),
            "the tail begins when the head ends, and not before"
        );
        assert_eq!(host.voice_tail, None, "and nothing is left of the line");

        // **A second line waits for the one speaking, and never layers.**
        // Corrected 2026-09-12 with the queue: this used to assert that the
        // new line took the channel, which is one arm of the pump read as the
        // whole of it. The pump stops an entry below priority `0x50` and every
        // line this host commits is at or above it, so the second waits.
        host.speak(&SpokenLine { head, tail: None });
        assert_eq!(
            host.voicing(),
            Some(tail),
            "the line already speaking keeps the channel"
        );
        let speaking = host
            .slots
            .iter()
            .filter(|slot| slot.busy && (slot.resource == head || slot.resource == tail))
            .count();
        assert_eq!(speaking, 1, "and the waiting line does not layer over it");

        // And it takes the channel when the first has finished.
        for _ in 0..400 {
            host.service(0.05);
            if host.voicing() == Some(head) {
                break;
            }
        }
        assert_eq!(
            host.voicing(),
            Some(head),
            "the waiting line begins when the channel falls idle"
        );

        // a_line_whose_clip_will_not_open_leaves_no_tail_hanging: a line with
        // nothing to say leaves the channel alone (a fresh host, the same
        // archive).
        {
            let mut host = SoundHost::null(&bytes);
            // A resource the archive does not hold cannot open a voice, and the
            // committer gives up on the whole line when its head fails.
            host.speak(&SpokenLine {
                head: 30_000,
                tail: Some(30_001),
            });
            assert_eq!(
                host.voicing(),
                None,
                "a_line_whose_clip_will_not_open_leaves_no_tail_hanging"
            );
            assert_eq!(
                host.voice_tail, None,
                "a_line_whose_clip_will_not_open_leaves_no_tail_hanging"
            );
        }
    }

    /// **A busy soundscape cannot take the voice**, which is the other half of
    /// the channel and the one a flight kept finding: lines going missing on
    /// occasion.
    ///
    /// A line is enqueued with [`SPOKEN_LINE_OPTIONS`] — `0x150`, the exclusive
    /// bit and a priority — where this project passed nothing. The bit is what
    /// the allocator reads, so that is what this asserts: the resident admitted
    /// for a line **carries it**, and `classic_allocate` therefore **skips that
    /// slot** for every ordinary request, however full the pool is.
    ///
    /// The first version of this test drove a flood of sounds at a full pool and
    /// checked the line survived. It passed without the fix — the allocator
    /// steals the *last* stealable resident and the line happened not to be it —
    /// so it was measuring luck. Asking the allocator directly cannot be
    /// satisfied by luck.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_line_holds_its_slot_against_every_ordinary_request() {
        use mercs_sim::audio::{Allocation, classic_allocate, option};

        let Some(bytes) = archive() else {
            return;
        };
        let mut host = SoundHost::null(&bytes);
        let (line, noise) = (634, 628);
        let shot = |resource| SoundRequest {
            resource,
            cue: mercs_sim::audio::SoundCue::Unnamed,
            options: 0,
            position: None,
            placement: Placement {
                delay_ticks: 0,
                volume: FULL_VOLUME,
                pan: PAN_CENTRE,
            },
        };

        // Fill every voice with ordinary sounds, then speak into the full pool.
        for _ in 0..MAX_VOICES * 2 {
            host.request(&shot(noise), Kind::Effects);
        }
        assert!(host.slots.iter().all(|slot| slot.busy), "the pool is full");
        host.speak(&SpokenLine {
            head: line,
            tail: None,
        });
        assert_eq!(
            host.voicing(),
            Some(line),
            "a line finds a slot even against a full pool"
        );
        let held = host.voice_slot.expect("the line holds a slot");

        // **The bit is on the resident**, which is what makes the rest true.
        assert_ne!(
            host.slots[held].options & option::EXCLUSIVE,
            0,
            "the line was admitted without the exclusive bit: {:#06x}",
            host.slots[held].options
        );

        // So the allocator will not give that slot to anything ordinary. Asked
        // a hundred times over, it never once answers with the line's slot.
        let ordinary = classic_request_options(0, host.policy.get(noise));
        for _ in 0..100 {
            match classic_allocate(&host.slots, noise, ordinary, host.policy.get(noise)) {
                Allocation::Idle(slot) | Allocation::Stolen(slot) => assert_ne!(
                    slot, held,
                    "an ordinary sound was handed the slot the line is speaking on"
                ),
                Allocation::Refused(_) => {}
            }
        }
    }

    /// The stand-in's shape: full within the reference, inverse beyond,
    /// The nuke's blast is exempt from the falloff, and the lever adds ids
    /// without repeating them.
    #[test]
    fn the_nukes_blast_is_exempt_from_the_falloff() {
        assert!(FALLOFF_EXEMPT.contains(&226));
        let exempt = falloff_exempt();
        assert!(exempt.contains(&226));
        assert_eq!(exempt.iter().filter(|id| **id == 226).count(), 1);
    }

    /// nothing past the cutoff, and `off` is no law at all.
    #[test]
    fn the_falloff_is_full_near_inverse_far_and_dropped_past_its_cutoff() {
        let law = Falloff::with_reference_metres(100.0);
        let near = |value: Option<f32>, expected: f32| {
            let value = value.expect("in range");
            assert!(
                (value - expected).abs() < 1e-3,
                "{value} against {expected}"
            );
        };
        assert_eq!(law.gain(0.0), Some(1.0));
        assert_eq!(law.gain(5_000.0), Some(1.0));
        assert_eq!(law.gain(10_000.0), Some(1.0), "the reference itself");
        near(law.gain(20_000.0), (0.5 - 0.1) / 0.9);
        near(law.gain(50_000.0), (0.2 - 0.1) / 0.9);
        near(law.gain(99_990.0), 0.0);
        assert_eq!(
            law.gain(100_000.0),
            None,
            "the cutoff is ten references out"
        );
        assert_eq!(Falloff::parse("off"), None);
        assert_eq!(Falloff::parse("OFF"), None);
        assert_eq!(
            Falloff::parse("250"),
            Some(Falloff::with_reference_metres(250.0))
        );
        assert_eq!(
            Falloff::parse("nonsense"),
            Some(Falloff::default_law()),
            "a typo keeps the default rather than silencing the flight"
        );
        assert_eq!(Falloff::parse("-5"), Some(Falloff::default_law()));
    }

    /// **A Mech's start-up plays once** (the owner, checklist 23): the same
    /// Mech's start-up asked for again within its six seconds is not
    /// requested of the pool, through either entry; another Mech's is; a
    /// restart after the six seconds is; a new flight forgets them; and the
    /// control lever plays the repeat as before.
    #[test]
    fn a_mechs_start_up_asked_for_twice_plays_once() {
        let start_up = |actor| SoundRequest {
            resource: mercs_sim::audio::STARTUP_SOUND,
            cue: mercs_sim::audio::SoundCue::ReactorStart { actor },
            options: 0,
            position: Some(Vector3::default()),
            placement: Placement {
                delay_ticks: 0,
                volume: FULL_VOLUME,
                pan: PAN_CENTRE,
            },
        };
        let mut host = SoundHost::null(&[]);
        host.start_up_twice = false;
        // bet1scn1's opening: each lancemate asked for twice, a tick apart.
        host.clock = 0.32;
        host.request_heard_from(&start_up(3), Kind::Effects, Vector3::default(), 0.0);
        host.request_heard_from(&start_up(3), Kind::Effects, Vector3::default(), 0.0);
        host.clock = 0.53;
        host.request_heard_from(&start_up(4), Kind::Effects, Vector3::default(), 0.0);
        host.clock = 0.55;
        host.request(&start_up(4), Kind::Effects);
        assert_eq!((host.requested, host.repeated_start_ups), (2, 2));
        // A restart is later than the start-up's six seconds.
        host.clock = 0.32 + crate::sound_library::SAME_START_UP_SECONDS + 20.0;
        host.request(&start_up(3), Kind::Effects);
        assert_eq!((host.requested, host.repeated_start_ups), (3, 2));
        // Any other sound is untouched.
        let mut shot = start_up(3);
        shot.cue = mercs_sim::audio::SoundCue::Unnamed;
        host.request(&shot, Kind::Effects);
        host.request(&shot, Kind::Effects);
        assert_eq!((host.requested, host.repeated_start_ups), (5, 2));
        // A new flight starts with none heard.
        host.set_library(None);
        host.request(&start_up(3), Kind::Effects);
        assert_eq!((host.requested, host.repeated_start_ups), (6, 2));
        // The control: the repeat plays as it did.
        host.start_up_twice = true;
        host.request(&start_up(3), Kind::Effects);
        assert_eq!((host.requested, host.repeated_start_ups), (7, 2));
    }
}
