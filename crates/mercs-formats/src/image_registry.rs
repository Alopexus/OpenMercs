//! Bounds-checked readers and a pure authoring model for the BWD image
//! registry.
//!
//! The four chunk tags `BMPJ`, `BMID`, `BSEC` and `BMEN` are the authored front
//! end of a 512-slot multi-frame image registry. They name archived images,
//! group them into animation frame sets, give those sets identifiers, and set a
//! frame period and a playback mode.
//!
//! **They are not terrain.** They carry no lattice, no elevation array, no cell
//! record and no grid. The ground this engine draws is a single flat quad at
//! world `Y = 0`; see `docs/formats/environment-parameters.md`. Nothing in this
//! module should ever be extended into a heightfield by analogy.
//!
//! The records are one ordered language rather than four independent records.
//! Their meaning depends on the order they appear in, because the original
//! dispatch keeps two pieces of state across chunks: the current frame set and
//! a pending flag meaning "the next append opens a new set". [`resolve`] is a
//! pure function over an ordered record sequence that reproduces that rule.
//!
//! Three legacy defects are **reported** here rather than reproduced. They are
//! listed on [`AuthoringIssue`]. A fourth is not modelled at all: the original
//! append path writes a value into the identifier array at `+0x0E`, indexed by
//! the frame slot instead of by the identifier, and no reader of that field
//! exists anywhere in the module. It is inert, so this model has no field for
//! it, and this paragraph is the only place it is recorded.
//!
//! Specification: `docs/formats/bwd-image-registry.md`.

use crate::bwd::{
    self, BwdError, BwdFile, IMAGE_APPEND_TAG, IMAGE_BIND_TAG, IMAGE_MODE_TAG, IMAGE_PERIOD_TAG,
    ImageRegistryRecord,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Ordinary BWD chunk header: a four-byte tag and a `u32` complete size.
pub const CHUNK_HEADER_LEN: usize = 8;

/// Complete size of `BMID`, `BSEC` and `BMEN`, which is 12 in every shipped
/// chunk of all three families.
pub const CONTROL_CHUNK_LEN: usize = 12;

/// Chunk offset of the identifier halfword shared by all four records.
pub const ID_OFFSET: usize = 0x08;

/// Chunk offset of the second halfword of `BSEC` and `BMEN`.
pub const VALUE_OFFSET: usize = 0x0a;

/// Chunk offset of the `BMPJ` name field. The field occupies the rest of the
/// chunk, so its length is the complete size minus this offset.
pub const APPEND_NAME_OFFSET: usize = 0x0a;

/// Smallest shipped `BMPJ` size. A shorter chunk is rejected rather than read
/// with a guessed name length: no shorter form exists in shipped data, and
/// accepting one would mean inferring a field width from a size that has never
/// been observed.
pub const APPEND_MIN_CHUNK_LEN: usize = 16;

/// Frame sets in the runtime array.
pub const FRAME_SET_CAPACITY: usize = 512;

/// Frame entries per set. The original rejects an append into a full set, and
/// fourteen shipped sets reach this limit exactly.
pub const FRAMES_PER_SET: usize = 32;

/// Registry identifiers. Array position is the identifier, which is why the
/// accepted range is exactly `0..=511`.
pub const REGISTRY_ID_CAPACITY: usize = 512;

/// Period installed when a multi-frame set is given a mode while its period is
/// still zero, in absolute simulation ticks.
pub const DEFAULT_MULTI_FRAME_PERIOD: u16 = 45;

/// `BMPJ` identifier sentinel that requests name resolution instead of a direct
/// archived image lookup.
pub const NAME_REQUEST_ID: i16 = -1;

/// Identifier state before anything writes to it. Any negative state disables
/// the identifier.
pub const UNINITIALIZED_STATE: i16 = -2;

/// How a `BMPJ` record asks for its image to be located.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageReferenceForm {
    /// The serialized identifier selects an archived image directly.
    Direct,
    /// The sentinel identifier requests a name lookup. Every shipped reference
    /// of this form fails to resolve in a stock install.
    ByName,
}

/// One `BMPJ` record: an image reference appended to the current frame set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageAppendRecord {
    pub chunk_offset: u64,
    /// Archived image identifier, retained raw.
    pub image_id: i16,
    pub form: ImageReferenceForm,
    /// Name bounded to the bytes that exist inside the chunk. The original
    /// consults it only when `form` is [`ImageReferenceForm::ByName`]; it is
    /// retained either way so that authored bytes are never dropped.
    pub name: String,
    /// True when no terminator was found inside the in-chunk name field.
    pub name_unterminated: bool,
}

/// One `BMID` record: a registry identifier bound to the current frame set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BindRecord {
    pub chunk_offset: u64,
    /// Retained raw. The original accepts only `0..=511`.
    pub registry_id: i16,
}

/// One `BSEC` record: a frame period for a registry identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PeriodRecord {
    pub chunk_offset: u64,
    /// Retained raw. The original's period write does **not** range-check this.
    pub registry_id: i16,
    /// Frame period in absolute simulation ticks.
    pub period: i16,
}

/// One `BMEN` record: a playback mode for a registry identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ModeRecord {
    pub chunk_offset: u64,
    /// Retained raw. The original's mode write does range-check this.
    pub registry_id: i16,
    /// Playback mode. Mode 0 disables advancement, mode 1 loops, and mode 2
    /// clears itself to 0 when the frame index returns to zero.
    pub mode: i16,
}

/// One authoring record, in chunk order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum AuthoringRecord {
    Append(ImageAppendRecord),
    Bind(BindRecord),
    Period(PeriodRecord),
    Mode(ModeRecord),
}

impl AuthoringRecord {
    pub fn chunk_offset(&self) -> u64 {
        match self {
            Self::Append(record) => record.chunk_offset,
            Self::Bind(record) => record.chunk_offset,
            Self::Period(record) => record.chunk_offset,
            Self::Mode(record) => record.chunk_offset,
        }
    }
}

/// One frame set produced by the authoring rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FrameSet {
    pub index: usize,
    /// Appended image references, in append order. At most
    /// [`FRAMES_PER_SET`] entries.
    pub frames: Vec<ImageAppendRecord>,
}

impl FrameSet {
    /// A set holding more than one frame is the only kind that receives the
    /// default period, and the only kind that can animate.
    pub fn is_multi_frame(&self) -> bool {
        self.frames.len() > 1
    }
}

/// State of one registry identifier after a chunk sequence has been applied.
///
/// The runtime array also holds a last-advance timestamp, which is a runtime
/// quantity rather than an authored one and is therefore absent here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RegistryIdState {
    pub registry_id: u16,
    /// Owning frame set. Absent when only a period or a mode record touched
    /// this identifier, which is a systematic shipped authoring pattern.
    pub frame_set: Option<usize>,
    pub frame: i16,
    /// Frame period in absolute simulation ticks. The runtime field is
    /// unsigned and the authored halfword is copied into it verbatim.
    pub period: u16,
    pub mode: i16,
    /// Negative disables the identifier. [`UNINITIALIZED_STATE`] means nothing
    /// has bound it.
    pub state: i16,
}

impl RegistryIdState {
    fn uninitialized(registry_id: u16) -> Self {
        Self {
            registry_id,
            frame_set: None,
            frame: 0,
            period: 0,
            mode: 0,
            state: UNINITIALIZED_STATE,
        }
    }

    /// Whether the frame-advance gate would run this identifier at all. The
    /// gate is `state >= 0 && mode != 0 && period > 0`.
    pub fn advances(&self) -> bool {
        self.state >= 0 && self.mode != 0 && self.period > 0
    }
}

/// The live half of the identifier array: what the per-update pass at
/// `0x10001C74` reads and writes, and what the two setters it shares with the
/// world loader and the effect spawner write into.
///
/// [`RegistryAuthoring`] is what the chunks say. This is what a mission does
/// with it once its clock runs. It is presentation state — nothing here enters
/// the simulation crate — but it is driven by the simulation's own mission
/// tick, because the pass reads `0x100A663C` for its time and nothing else.
///
/// Two things the pass does are easy to get wrong from the specification's
/// prose and are pinned by the tests below. **A zero timestamp means "start
/// counting at the next update"**: the pass tests `+0x0A` for zero at
/// `0x10001CE4` and writes the current tick into it before subtracting, so the
/// rewind, which writes zero, restarts a set from its first frame at the next
/// update rather than from a free-running phase. And **the play-once clear
/// tests where the frame landed**, at `0x10001DAD`: after the steps, a mode-2
/// identifier whose new frame is below its old one has wrapped, and it is set
/// to frame 0 with mode 0 regardless of where the steps left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryClock {
    /// Indexed by registry identifier, all [`REGISTRY_ID_CAPACITY`] of them.
    ids: Vec<RegistryIdState>,
    /// Each entry's `+0x0A`: the tick it last advanced at, or zero for "start
    /// counting at the next update".
    last_advance: Vec<i32>,
    /// Per frame set, which of its slots hold an image (`image_id >= 1`). The
    /// pass tests the slot it is about to show, not the set's length, which is
    /// how a set ends and why an image identifier of zero can never sit in the
    /// middle of one.
    occupied: Vec<[bool; FRAMES_PER_SET]>,
}

impl RegistryClock {
    /// Start a clock over an authored registry, every timestamp at zero.
    ///
    /// The original's array is zero at process start and its once-per-process
    /// reset was not read; zero is the value the pass treats as "not started",
    /// so this is the state a fresh mission's identifiers are in.
    #[must_use]
    pub fn new(authoring: &RegistryAuthoring) -> Self {
        let ids = (0..REGISTRY_ID_CAPACITY)
            .map(|id| {
                let id = id as u16;
                authoring
                    .id(id)
                    .copied()
                    .unwrap_or_else(|| RegistryIdState::uninitialized(id))
            })
            .collect();
        let occupied = authoring
            .frame_sets
            .iter()
            .map(|set| {
                let mut slots = [false; FRAMES_PER_SET];
                for (slot, frame) in set.frames.iter().take(FRAMES_PER_SET).enumerate() {
                    slots[slot] = frame.image_id >= 1;
                }
                slots
            })
            .collect();
        Self {
            ids,
            last_advance: vec![0; REGISTRY_ID_CAPACITY],
            occupied,
        }
    }

    /// The identifier's live state.
    #[must_use]
    pub fn state(&self, registry_id: u16) -> Option<&RegistryIdState> {
        self.ids.get(usize::from(registry_id))
    }

    /// **The frame a draw shows now, or `None` where the draw shows
    /// nothing**: the texture queries `0x1000219E` (a face) and `0x100022CA`
    /// (a sprite) answer `-1` for an identifier whose mode is 0 or whose state
    /// is negative (`0x100021C3`–`0x100021DE`, `0x100022EF`–`0x1000230A`),
    /// and the submitters then draw nothing (`0x1000114C`, `0x10001433`). So
    /// a play-once set that has finished, its advance having set mode 0,
    /// disappears.
    #[must_use]
    pub fn shown_frame(&self, registry_id: u16) -> Option<usize> {
        let state = self.state(registry_id)?;
        if state.mode == 0 {
            return None;
        }
        self.frame(registry_id)
    }

    /// The frame the identifier sits on, or `None` for a disabled identifier.
    /// A draw asks [`Self::shown_frame`], which also hides a stopped set.
    #[must_use]
    pub fn frame(&self, registry_id: u16) -> Option<usize> {
        let state = self.state(registry_id)?;
        if state.state < 0 {
            return None;
        }
        usize::try_from(state.frame).ok()
    }

    /// How many leading slots of the identifier's set hold an image: the frames
    /// a draw can ever show.
    #[must_use]
    pub fn frames_shown(&self, registry_id: u16) -> usize {
        self.state(registry_id)
            .and_then(|state| state.frame_set)
            .and_then(|set| self.occupied.get(set))
            .map_or(0, |slots| slots.iter().take_while(|held| **held).count())
    }

    fn occupied(&self, set: Option<usize>, frame: usize) -> bool {
        set.and_then(|set| self.occupied.get(set))
            .is_some_and(|slots| slots[frame])
    }

    /// The per-update pass, with `now` the mission tick.
    ///
    /// Per identifier: skip unless `state >= 0`, `mode != 0` and `period > 0`;
    /// a zero timestamp becomes `now`; `steps` is the signed truncating
    /// quotient of the elapsed ticks by the period, and a step count of zero or
    /// less leaves everything alone, timestamp included. Each step advances the
    /// frame modulo 32 and falls back to 0 when the slot it reached holds no
    /// image. Then the play-once clear, and the timestamp keeps the remainder
    /// so a period that does not divide the update interval does not drift.
    pub fn advance(&mut self, now: i32) {
        for id in 0..self.ids.len() {
            let entry = self.ids[id];
            if entry.state < 0 || entry.mode == 0 || entry.period == 0 {
                continue;
            }
            if self.last_advance[id] == 0 {
                self.last_advance[id] = now;
            }
            let elapsed = now.wrapping_sub(self.last_advance[id]);
            let period = i32::from(entry.period);
            let steps = elapsed / period;
            let remainder = elapsed - steps * period;
            if steps <= 0 {
                continue;
            }
            let start = usize::try_from(entry.frame).unwrap_or(0);
            let mut frame = start;
            for _ in 0..steps {
                frame = (frame + 1) % FRAMES_PER_SET;
                if !self.occupied(entry.frame_set, frame) {
                    frame = 0;
                }
            }
            if entry.mode == PLAY_ONCE_MODE && frame < start {
                self.ids[id].mode = 0;
                frame = 0;
            }
            self.ids[id].frame = frame as i16;
            self.last_advance[id] = now.wrapping_sub(remainder);
        }
    }

    /// The frame setter at `0x10002106`: show `frame` and start counting at
    /// the next update.
    ///
    /// A frame of 32 or more is read as 0. A disabled identifier is left alone,
    /// and so is one whose set holds no image in that slot — the setter checks
    /// the slot before writing, so a rewind to an empty frame is a no-op rather
    /// than a blank.
    pub fn rewind(&mut self, registry_id: u16, frame: u16) {
        let Some(index) = self.index(registry_id) else {
            return;
        };
        let frame = usize::from(frame);
        let frame = if frame >= FRAMES_PER_SET { 0 } else { frame };
        let entry = self.ids[index];
        if entry.state < 0 || !self.occupied(entry.frame_set, frame) {
            return;
        }
        self.ids[index].frame = frame as i16;
        self.last_advance[index] = 0;
    }

    /// The mode setter at `0x10002094`, which the loader reaches with `2` for
    /// every effect placement's identifier and the spawner with the effect
    /// record's own mode.
    ///
    /// The mode is written unless the identifier is uninitialised, and a zero
    /// period is replaced by [`DEFAULT_MULTI_FRAME_PERIOD`] either way — the
    /// default-period gate lives inside the setter, at `0x100020DE`.
    pub fn set_mode(&mut self, registry_id: u16, mode: i16) {
        let Some(index) = self.index(registry_id) else {
            return;
        };
        if self.ids[index].state != UNINITIALIZED_STATE {
            self.ids[index].mode = mode;
        }
        if self.ids[index].period == 0 {
            self.ids[index].period = DEFAULT_MULTI_FRAME_PERIOD;
        }
    }

    fn index(&self, registry_id: u16) -> Option<usize> {
        let index = usize::from(registry_id);
        (index < self.ids.len()).then_some(index)
    }
}

/// The playback mode that clears itself once its set has wrapped.
pub const PLAY_ONCE_MODE: i16 = 2;
/// The playback mode that loops.
pub const LOOPING_MODE: i16 = 1;

/// A legacy behaviour that this model reports instead of reproducing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum AuthoringIssue {
    /// An append into a set that already holds [`FRAMES_PER_SET`] frames. The
    /// original rejects it as well; it is reported so authored overflow is
    /// visible rather than silent.
    FrameSetFull {
        chunk_offset: u64,
        frame_set: usize,
        image_id: i16,
    },
    /// The stream asked for a frame set beyond the 512-set array. The original
    /// has no such check, because its set counter is only reset once per
    /// process; see the reset hazard in the specification.
    FrameSetCapacityExhausted { chunk_offset: u64 },
    /// `BMID` with an identifier outside `0..=511`. The original checks and
    /// skips the bind. No shipped chunk exercises this.
    BindIdOutOfRange { chunk_offset: u64, registry_id: i16 },
    /// `BSEC` with an identifier outside `0..=511`. The original's period write
    /// is **unchecked** and stores a halfword before the identifier array; the
    /// range-checked mode write that follows is skipped. Exactly one shipped
    /// chunk carries `-1`. This model performs no write at all.
    UncheckedPeriodTarget { chunk_offset: u64, registry_id: i16 },
    /// `BMEN` with an identifier outside `0..=511`. The original checks and
    /// skips the write.
    ModeIdOutOfRange { chunk_offset: u64, registry_id: i16 },
}

/// The registry produced by applying one ordered chunk sequence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RegistryAuthoring {
    /// Frame sets in allocation order. Index is the runtime set index.
    pub frame_sets: Vec<FrameSet>,
    /// Identifier states in ascending identifier order.
    pub ids: Vec<RegistryIdState>,
    /// Legacy behaviours that were reported rather than reproduced.
    pub issues: Vec<AuthoringIssue>,
}

impl RegistryAuthoring {
    pub fn id(&self, registry_id: u16) -> Option<&RegistryIdState> {
        self.ids
            .iter()
            .find(|state| state.registry_id == registry_id)
    }

    pub fn frame_set(&self, index: usize) -> Option<&FrameSet> {
        self.frame_sets.get(index)
    }

    /// Identifiers whose owning frame set holds more than one frame.
    ///
    /// This population is the subject of the corpus identity in the
    /// specification: across the whole archive it equals the number of authored
    /// period records, per resource, with no mismatches.
    pub fn multi_frame_ids(&self) -> usize {
        self.ids
            .iter()
            .filter(|state| {
                state
                    .frame_set
                    .and_then(|index| self.frame_sets.get(index))
                    .is_some_and(FrameSet::is_multi_frame)
            })
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageRegistryError {
    ChunkTooSmall {
        offset: u64,
        tag: String,
        minimum: usize,
        actual: usize,
    },
    ChunkTagMismatch {
        offset: u64,
        expected: String,
        actual: String,
    },
    DeclaredChunkSizeMismatch {
        offset: u64,
        declared: usize,
        actual: usize,
    },
    FixedChunkSizeMismatch {
        offset: u64,
        tag: String,
        expected: usize,
        actual: usize,
    },
    Container(BwdError),
}

impl Display for ImageRegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooSmall {
                offset,
                tag,
                minimum,
                actual,
            } => write!(
                formatter,
                "image registry {tag:?} chunk at offset {offset} needs {minimum} bytes, but has {actual}"
            ),
            Self::ChunkTagMismatch {
                offset,
                expected,
                actual,
            } => write!(
                formatter,
                "image registry chunk at offset {offset} is {actual:?}, not {expected:?}"
            ),
            Self::DeclaredChunkSizeMismatch {
                offset,
                declared,
                actual,
            } => write!(
                formatter,
                "image registry chunk at offset {offset} declares {declared} bytes, but has {actual}"
            ),
            Self::FixedChunkSizeMismatch {
                offset,
                tag,
                expected,
                actual,
            } => write!(
                formatter,
                "image registry {tag:?} chunk at offset {offset} must be {expected} bytes, but is {actual}"
            ),
            Self::Container(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ImageRegistryError {}

impl From<BwdError> for ImageRegistryError {
    fn from(error: BwdError) -> Self {
        Self::Container(error)
    }
}

/// Reads one `BMPJ` chunk.
///
/// The name field occupies the rest of the chunk, so it is six bytes at the
/// 16-byte form and ten at the 20-byte form. It is bounded to the bytes that
/// exist, and a missing terminator is reported rather than chased past the
/// record.
pub fn parse_append(
    chunk: &[u8],
    chunk_offset: u64,
) -> Result<ImageAppendRecord, ImageRegistryError> {
    check_chunk(chunk, chunk_offset, IMAGE_APPEND_TAG, APPEND_MIN_CHUNK_LEN)?;
    let image_id = i16_at(chunk, ID_OFFSET);
    let (name, name_unterminated) = bounded_name(&chunk[APPEND_NAME_OFFSET..]);
    Ok(ImageAppendRecord {
        chunk_offset,
        image_id,
        form: classify_image_reference(image_id),
        name,
        name_unterminated,
    })
}

/// Reads one fixed 12-byte `BMID` chunk.
pub fn parse_bind(chunk: &[u8], chunk_offset: u64) -> Result<BindRecord, ImageRegistryError> {
    check_fixed_chunk(chunk, chunk_offset, IMAGE_BIND_TAG, CONTROL_CHUNK_LEN)?;
    Ok(BindRecord {
        chunk_offset,
        registry_id: i16_at(chunk, ID_OFFSET),
    })
}

/// Reads one fixed 12-byte `BSEC` chunk.
pub fn parse_period(chunk: &[u8], chunk_offset: u64) -> Result<PeriodRecord, ImageRegistryError> {
    check_fixed_chunk(chunk, chunk_offset, IMAGE_PERIOD_TAG, CONTROL_CHUNK_LEN)?;
    Ok(PeriodRecord {
        chunk_offset,
        registry_id: i16_at(chunk, ID_OFFSET),
        period: i16_at(chunk, VALUE_OFFSET),
    })
}

/// Reads one fixed 12-byte `BMEN` chunk.
pub fn parse_mode(chunk: &[u8], chunk_offset: u64) -> Result<ModeRecord, ImageRegistryError> {
    check_fixed_chunk(chunk, chunk_offset, IMAGE_MODE_TAG, CONTROL_CHUNK_LEN)?;
    Ok(ModeRecord {
        chunk_offset,
        registry_id: i16_at(chunk, ID_OFFSET),
        mode: i16_at(chunk, VALUE_OFFSET),
    })
}

/// Classifies how a `BMPJ` record asks for its image to be located.
pub fn classify_image_reference(image_id: i16) -> ImageReferenceForm {
    if image_id == NAME_REQUEST_ID {
        ImageReferenceForm::ByName
    } else {
        ImageReferenceForm::Direct
    }
}

/// Whether a serialized identifier is inside the runtime array.
pub fn registry_id_in_range(registry_id: i16) -> bool {
    registry_id >= 0 && (registry_id as usize) < REGISTRY_ID_CAPACITY
}

/// Collects every image-registry authoring record in this resource, in chunk
/// order. Order is meaning here, so the sequence must not be sorted or grouped.
pub fn authoring_records(
    bytes: &[u8],
    file: &BwdFile,
) -> Result<Vec<AuthoringRecord>, ImageRegistryError> {
    let mut records = Vec::new();
    for chunk in &file.chunks {
        let Some(kind) = bwd::classify_image_registry_tag(&chunk.tag) else {
            continue;
        };
        let payload = bwd::chunk_bytes(bytes, chunk)?;
        records.push(match kind {
            ImageRegistryRecord::Append => {
                AuthoringRecord::Append(parse_append(payload, chunk.offset)?)
            }
            ImageRegistryRecord::Bind => AuthoringRecord::Bind(parse_bind(payload, chunk.offset)?),
            ImageRegistryRecord::Period => {
                AuthoringRecord::Period(parse_period(payload, chunk.offset)?)
            }
            ImageRegistryRecord::Mode => AuthoringRecord::Mode(parse_mode(payload, chunk.offset)?),
        });
    }
    Ok(records)
}

/// Reads and resolves one resource in a single call.
pub fn resolve_file(bytes: &[u8], file: &BwdFile) -> Result<RegistryAuthoring, ImageRegistryError> {
    Ok(resolve(&authoring_records(bytes, file)?))
}

/// Applies an ordered authoring sequence and returns the resulting registry.
///
/// This is a pure function over the sequence. The original resets its set
/// counter once per process, gated on a sentinel the reset itself clears, so a
/// long-lived process never returns the counter to zero. That is the deliberate
/// divergence here: every call starts from a clean registry, which is what a
/// reimplementation holding one process across missions has to do anyway.
pub fn resolve(records: &[AuthoringRecord]) -> RegistryAuthoring {
    let mut frame_sets: Vec<FrameSet> = Vec::new();
    let mut ids: BTreeMap<u16, RegistryIdState> = BTreeMap::new();
    let mut issues = Vec::new();
    let mut current_set: usize = 0;
    let mut pending = false;

    for record in records {
        match record {
            AuthoringRecord::Append(append) => {
                if pending {
                    current_set += 1;
                    pending = false;
                }
                if current_set >= FRAME_SET_CAPACITY {
                    issues.push(AuthoringIssue::FrameSetCapacityExhausted {
                        chunk_offset: append.chunk_offset,
                    });
                    continue;
                }
                ensure_frame_set(&mut frame_sets, current_set);
                let set = &mut frame_sets[current_set];
                if set.frames.len() >= FRAMES_PER_SET {
                    issues.push(AuthoringIssue::FrameSetFull {
                        chunk_offset: append.chunk_offset,
                        frame_set: current_set,
                        image_id: append.image_id,
                    });
                    continue;
                }
                set.frames.push(append.clone());
            }
            AuthoringRecord::Bind(bind) => {
                let Some(registry_id) = accepted_id(bind.registry_id) else {
                    issues.push(AuthoringIssue::BindIdOutOfRange {
                        chunk_offset: bind.chunk_offset,
                        registry_id: bind.registry_id,
                    });
                    continue;
                };
                if current_set >= FRAME_SET_CAPACITY {
                    issues.push(AuthoringIssue::FrameSetCapacityExhausted {
                        chunk_offset: bind.chunk_offset,
                    });
                    continue;
                }
                ensure_frame_set(&mut frame_sets, current_set);
                let state = ids
                    .entry(registry_id)
                    .or_insert_with(|| RegistryIdState::uninitialized(registry_id));
                state.frame_set = Some(current_set);
                state.frame = 0;
                state.state = 1;
                apply_mode(state, 1, &frame_sets);
                // Only the next append opens a new set, so consecutive binds
                // alias several identifiers onto this one.
                pending = true;
            }
            AuthoringRecord::Period(period) => {
                let Some(registry_id) = accepted_id(period.registry_id) else {
                    // The original writes here anyway, outside the array. The
                    // range-checked mode write that follows is skipped, so
                    // nothing at all happens in this model.
                    issues.push(AuthoringIssue::UncheckedPeriodTarget {
                        chunk_offset: period.chunk_offset,
                        registry_id: period.registry_id,
                    });
                    continue;
                };
                let state = ids
                    .entry(registry_id)
                    .or_insert_with(|| RegistryIdState::uninitialized(registry_id));
                state.period = period.period as u16;
                apply_mode(state, 1, &frame_sets);
            }
            AuthoringRecord::Mode(mode) => {
                let Some(registry_id) = accepted_id(mode.registry_id) else {
                    issues.push(AuthoringIssue::ModeIdOutOfRange {
                        chunk_offset: mode.chunk_offset,
                        registry_id: mode.registry_id,
                    });
                    continue;
                };
                let state = ids
                    .entry(registry_id)
                    .or_insert_with(|| RegistryIdState::uninitialized(registry_id));
                apply_mode(state, mode.mode, &frame_sets);
            }
        }
    }

    RegistryAuthoring {
        frame_sets,
        ids: ids.into_values().collect(),
        issues,
    }
}

fn accepted_id(registry_id: i16) -> Option<u16> {
    registry_id_in_range(registry_id).then_some(registry_id as u16)
}

fn ensure_frame_set(frame_sets: &mut Vec<FrameSet>, index: usize) {
    while frame_sets.len() <= index {
        let next = frame_sets.len();
        frame_sets.push(FrameSet {
            index: next,
            frames: Vec::new(),
        });
    }
}

/// The mode write shared by `BMID`, `BSEC` and `BMEN`.
///
/// The default period lives here rather than in the binder, which is why an
/// authored period of zero on a multi-frame set still ends at the default, and
/// why a single-frame set never receives a period at all.
fn apply_mode(state: &mut RegistryIdState, mode: i16, frame_sets: &[FrameSet]) {
    state.mode = mode;
    let multi_frame = state
        .frame_set
        .and_then(|index| frame_sets.get(index))
        .is_some_and(FrameSet::is_multi_frame);
    if state.period == 0 && multi_frame {
        state.period = DEFAULT_MULTI_FRAME_PERIOD;
    }
}

fn bounded_name(field: &[u8]) -> (String, bool) {
    match field.iter().position(|byte| *byte == 0) {
        Some(end) => (String::from_utf8_lossy(&field[..end]).into_owned(), false),
        None => (String::from_utf8_lossy(field).into_owned(), true),
    }
}

fn check_chunk(
    chunk: &[u8],
    chunk_offset: u64,
    tag: &str,
    minimum: usize,
) -> Result<(), ImageRegistryError> {
    if chunk.len() < CHUNK_HEADER_LEN || chunk.len() < minimum {
        return Err(ImageRegistryError::ChunkTooSmall {
            offset: chunk_offset,
            tag: tag.to_owned(),
            minimum: minimum.max(CHUNK_HEADER_LEN),
            actual: chunk.len(),
        });
    }
    if &chunk[0..4] != tag.as_bytes() {
        return Err(ImageRegistryError::ChunkTagMismatch {
            offset: chunk_offset,
            expected: tag.to_owned(),
            actual: String::from_utf8_lossy(&chunk[0..4]).into_owned(),
        });
    }
    let declared = usize::try_from(u32::from_le_bytes(
        chunk[4..8].try_into().expect("checked chunk header"),
    ))
    .unwrap_or(usize::MAX);
    if declared != chunk.len() {
        return Err(ImageRegistryError::DeclaredChunkSizeMismatch {
            offset: chunk_offset,
            declared,
            actual: chunk.len(),
        });
    }
    Ok(())
}

fn check_fixed_chunk(
    chunk: &[u8],
    chunk_offset: u64,
    tag: &str,
    expected: usize,
) -> Result<(), ImageRegistryError> {
    check_chunk(chunk, chunk_offset, tag, expected)?;
    if chunk.len() != expected {
        return Err(ImageRegistryError::FixedChunkSizeMismatch {
            offset: chunk_offset,
            tag: tag.to_owned(),
            expected,
            actual: chunk.len(),
        });
    }
    Ok(())
}

fn i16_at(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("checked range"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    /// Builds one standalone chunk with its tag and complete size written.
    fn chunk(tag: &[u8; 4], size: usize) -> Vec<u8> {
        assert!(size >= CHUNK_HEADER_LEN, "fixture needs a chunk header");
        let mut bytes = vec![0_u8; size];
        bytes[0..4].copy_from_slice(tag);
        bytes[4..8].copy_from_slice(&(size as u32).to_le_bytes());
        bytes
    }

    fn append_chunk(image_id: i16, size: usize) -> Vec<u8> {
        let mut bytes = chunk(b"BMPJ", size);
        bytes[ID_OFFSET..ID_OFFSET + 2].copy_from_slice(&image_id.to_le_bytes());
        bytes
    }

    fn control_chunk(tag: &[u8; 4], registry_id: i16, value: i16) -> Vec<u8> {
        let mut bytes = chunk(tag, CONTROL_CHUNK_LEN);
        bytes[ID_OFFSET..ID_OFFSET + 2].copy_from_slice(&registry_id.to_le_bytes());
        bytes[VALUE_OFFSET..VALUE_OFFSET + 2].copy_from_slice(&value.to_le_bytes());
        bytes
    }

    fn append(image_id: i16) -> AuthoringRecord {
        AuthoringRecord::Append(parse_append(&append_chunk(image_id, 20), 0).unwrap())
    }

    fn bind(registry_id: i16) -> AuthoringRecord {
        AuthoringRecord::Bind(parse_bind(&control_chunk(b"BMID", registry_id, 0), 0).unwrap())
    }

    fn period(registry_id: i16, ticks: i16) -> AuthoringRecord {
        AuthoringRecord::Period(
            parse_period(&control_chunk(b"BSEC", registry_id, ticks), 0).unwrap(),
        )
    }

    fn mode(registry_id: i16, value: i16) -> AuthoringRecord {
        AuthoringRecord::Mode(parse_mode(&control_chunk(b"BMEN", registry_id, value), 0).unwrap())
    }

    #[test]
    fn reads_the_four_records_at_their_shipped_sizes() {
        let appended = parse_append(&append_chunk(4242, 20), 12).unwrap();
        assert_eq!(appended.chunk_offset, 12);
        assert_eq!(appended.image_id, 4242);
        assert_eq!(appended.form, ImageReferenceForm::Direct);

        assert_eq!(
            parse_bind(&control_chunk(b"BMID", 330, 0), 32).unwrap(),
            BindRecord {
                chunk_offset: 32,
                registry_id: 330,
            }
        );
        assert_eq!(
            parse_period(&control_chunk(b"BSEC", 330, 91), 44).unwrap(),
            PeriodRecord {
                chunk_offset: 44,
                registry_id: 330,
                period: 91,
            }
        );
        assert_eq!(
            parse_mode(&control_chunk(b"BMEN", 330, 2), 56).unwrap(),
            ModeRecord {
                chunk_offset: 56,
                registry_id: 330,
                mode: 2,
            }
        );
    }

    /// The name field occupies the rest of the chunk, so an unterminated name
    /// stops at six bytes in the short form and ten in the long form. The
    /// bytes after the record are never consulted.
    #[test]
    fn bounds_an_unterminated_append_name_to_the_chunk() {
        for (size, expected) in [(16_usize, "ABCDEF"), (20, "ABCDEFGHIJ")] {
            let mut bytes = append_chunk(NAME_REQUEST_ID, size);
            let name = b"ABCDEFGHIJ";
            let width = size - APPEND_NAME_OFFSET;
            bytes[APPEND_NAME_OFFSET..].copy_from_slice(&name[..width]);
            // Bytes an over-read would have consumed.
            bytes.extend_from_slice(b"OVERRUN!");
            let record = parse_append(&bytes[..size], 0).unwrap();
            assert_eq!(record.form, ImageReferenceForm::ByName);
            assert_eq!(record.name, expected);
            assert_eq!(record.name.len(), width);
            assert!(record.name_unterminated);
        }
    }

    #[test]
    fn reports_a_terminated_append_name() {
        let mut bytes = append_chunk(NAME_REQUEST_ID, 20);
        bytes[APPEND_NAME_OFFSET..APPEND_NAME_OFFSET + 4].copy_from_slice(b"SKY\0");
        let record = parse_append(&bytes, 0).unwrap();
        assert_eq!(record.name, "SKY");
        assert!(!record.name_unterminated);
    }

    /// **Every malformed registry chunk is refused with its own error** (the
    /// tests' audit, 2026-12-08: 3 tests of one shape folded into rows; the
    /// two resolver tests stay apart). Each family must refuse a chunk shorter
    /// than the fields it reads with a bounded error instead of a short read or
    /// a panic. A row is the test it replaces, the error the parser gave
    /// (`None` when it gave none) and the error it must give.
    #[test]
    fn rejects_what_it_should() {
        let mut rows: Vec<(String, Option<ImageRegistryError>, ImageRegistryError)> = Vec::new();
        for size in [8_usize, 9, 11, 13] {
            let truncated = format!("rejects_truncated_chunks_of_every_family: {size} bytes");
            assert!(
                matches!(
                    parse_append(&chunk(b"BMPJ", size), 4),
                    Err(ImageRegistryError::ChunkTooSmall {
                        minimum: APPEND_MIN_CHUNK_LEN,
                        ..
                    })
                ),
                "{truncated}: BMPJ"
            );
            for (tag, parsed) in [
                (*b"BMID", parse_bind(&chunk(b"BMID", size), 4).err()),
                (*b"BSEC", parse_period(&chunk(b"BSEC", size), 4).err()),
                (*b"BMEN", parse_mode(&chunk(b"BMEN", size), 4).err()),
            ] {
                let tag = String::from_utf8_lossy(&tag).into_owned();
                let expected = if size < CONTROL_CHUNK_LEN {
                    ImageRegistryError::ChunkTooSmall {
                        offset: 4,
                        tag: tag.clone(),
                        minimum: CONTROL_CHUNK_LEN,
                        actual: size,
                    }
                } else {
                    ImageRegistryError::FixedChunkSizeMismatch {
                        offset: 4,
                        tag: tag.clone(),
                        expected: CONTROL_CHUNK_LEN,
                        actual: size,
                    }
                };
                rows.push((format!("{truncated}: {tag}"), parsed, expected));
            }
        }
        let mut bytes = append_chunk(1, 20);
        bytes[4..8].copy_from_slice(&16_u32.to_le_bytes());
        rows.push((
            "rejects_a_chunk_whose_declared_size_disagrees_with_its_bytes".to_owned(),
            parse_append(&bytes, 0).err(),
            ImageRegistryError::DeclaredChunkSizeMismatch {
                offset: 0,
                declared: 16,
                actual: 20,
            },
        ));
        rows.push((
            "rejects_a_chunk_read_as_the_wrong_family".to_owned(),
            parse_bind(&control_chunk(b"BSEC", 1, 1), 0).err(),
            ImageRegistryError::ChunkTagMismatch {
                offset: 0,
                expected: "BMID".to_owned(),
                actual: "BSEC".to_owned(),
            },
        ));
        assert_eq!(rows.len(), 14, "the rows");
        for (test, got, want) in rows {
            assert_eq!(got, Some(want), "{test}");
        }
    }

    /// Two appends and one bind: one set of two frames, one identifier, and the
    /// default period installed because the set is multi-frame.
    fn two_appends_and_a_bind_install_the_default_period() {
        let resolved = resolve(&[append(10), append(11), bind(300)]);
        assert_eq!(resolved.frame_sets.len(), 1);
        assert_eq!(resolved.frame_sets[0].frames.len(), 2);
        assert!(resolved.frame_sets[0].is_multi_frame());
        assert_eq!(resolved.ids.len(), 1);
        let state = resolved.id(300).unwrap();
        assert_eq!(state.frame_set, Some(0));
        assert_eq!(state.period, DEFAULT_MULTI_FRAME_PERIOD);
        assert_eq!(state.mode, 1);
        assert_eq!(state.state, 1);
        assert_eq!(state.frame, 0);
        assert!(state.advances());
        assert!(resolved.issues.is_empty());
        assert_eq!(resolved.multi_frame_ids(), 1);
    }

    /// The discriminator the corpus identity rests on: a single-frame set gets
    /// no period at all, so it never animates and never accounts for a period
    /// record.
    fn one_append_and_a_bind_install_no_period() {
        let resolved = resolve(&[append(10), bind(300)]);
        assert_eq!(resolved.frame_sets.len(), 1);
        assert_eq!(resolved.frame_sets[0].frames.len(), 1);
        assert!(!resolved.frame_sets[0].is_multi_frame());
        let state = resolved.id(300).unwrap();
        assert_eq!(state.period, 0);
        assert_eq!(state.mode, 1);
        assert!(!state.advances());
        assert_eq!(resolved.multi_frame_ids(), 0);
    }

    /// Consecutive binds alias, because only an append opens a new set.
    fn consecutive_binds_alias_one_frame_set() {
        let resolved = resolve(&[append(10), bind(300), bind(301)]);
        assert_eq!(resolved.frame_sets.len(), 1);
        assert_eq!(resolved.ids.len(), 2);
        assert_eq!(resolved.id(300).unwrap().frame_set, Some(0));
        assert_eq!(resolved.id(301).unwrap().frame_set, Some(0));
    }

    fn an_append_after_a_bind_opens_a_disjoint_set() {
        let resolved = resolve(&[append(10), bind(300), append(11), bind(301)]);
        assert_eq!(resolved.frame_sets.len(), 2);
        assert_eq!(resolved.frame_sets[0].frames[0].image_id, 10);
        assert_eq!(resolved.frame_sets[1].frames[0].image_id, 11);
        assert_eq!(resolved.id(300).unwrap().frame_set, Some(0));
        assert_eq!(resolved.id(301).unwrap().frame_set, Some(1));
    }

    /// The 32-frame limit is reached by shipped data, so the boundary and the
    /// first rejection both need coverage.
    fn a_frame_set_accepts_thirty_two_frames_and_rejects_the_thirty_third() {
        let records: Vec<_> = (0..33).map(|index| append(index as i16 + 1)).collect();
        let resolved = resolve(&records);
        assert_eq!(resolved.frame_sets.len(), 1);
        assert_eq!(resolved.frame_sets[0].frames.len(), FRAMES_PER_SET);
        assert_eq!(resolved.frame_sets[0].frames[31].image_id, 32);
        assert_eq!(
            resolved.issues,
            vec![AuthoringIssue::FrameSetFull {
                chunk_offset: 0,
                frame_set: 0,
                image_id: 33,
            }]
        );
    }

    fn binds_accept_the_last_identifier_and_reject_both_ends() {
        let resolved = resolve(&[append(10), bind(512), bind(-1), bind(511)]);
        assert_eq!(resolved.ids.len(), 1);
        assert_eq!(resolved.ids[0].registry_id, 511);
        assert_eq!(
            resolved.issues,
            vec![
                AuthoringIssue::BindIdOutOfRange {
                    chunk_offset: 0,
                    registry_id: 512,
                },
                AuthoringIssue::BindIdOutOfRange {
                    chunk_offset: 0,
                    registry_id: -1,
                },
            ]
        );
    }

    /// The period write is unchecked in the original and stores a halfword
    /// before the identifier array. It is reported here, and nothing is
    /// written; the range-checked mode write that follows is skipped as well.
    fn an_out_of_range_period_target_is_reported_without_a_write() {
        let resolved = resolve(&[append(10), append(11), bind(300), period(-1, 18)]);
        assert_eq!(resolved.ids.len(), 1);
        assert_eq!(resolved.id(300).unwrap().period, DEFAULT_MULTI_FRAME_PERIOD);
        assert_eq!(
            resolved.issues,
            vec![AuthoringIssue::UncheckedPeriodTarget {
                chunk_offset: 0,
                registry_id: -1,
            }]
        );
    }

    /// An authored period of zero still reaches the default, because the mode
    /// write that follows the period write installs it.
    fn an_authored_period_of_zero_falls_back_to_the_default() {
        let resolved = resolve(&[append(10), append(11), bind(300), period(300, 0)]);
        let state = resolved.id(300).unwrap();
        assert_eq!(state.period, DEFAULT_MULTI_FRAME_PERIOD);
        assert_eq!(state.mode, 1);

        // A single-frame set has no default to fall back to.
        let single = resolve(&[append(10), bind(301), period(301, 0)]);
        assert_eq!(single.id(301).unwrap().period, 0);
    }

    fn an_authored_period_overwrites_the_default_and_forces_mode_one() {
        let resolved = resolve(&[
            append(10),
            append(11),
            bind(300),
            mode(300, 2),
            period(300, 91),
        ]);
        let state = resolved.id(300).unwrap();
        assert_eq!(state.period, 91);
        assert_eq!(state.mode, 1);
    }

    fn a_mode_record_changes_only_the_mode() {
        let resolved = resolve(&[
            append(10),
            append(11),
            bind(300),
            period(300, 18),
            mode(300, 2),
        ]);
        let state = resolved.id(300).unwrap();
        assert_eq!(state.mode, 2);
        assert_eq!(state.period, 18);
        assert_eq!(state.frame_set, Some(0));
    }

    fn an_out_of_range_mode_target_is_rejected() {
        let resolved = resolve(&[append(10), bind(300), mode(-1, 2)]);
        assert_eq!(resolved.ids.len(), 1);
        assert_eq!(
            resolved.issues,
            vec![AuthoringIssue::ModeIdOutOfRange {
                chunk_offset: 0,
                registry_id: -1,
            }]
        );
    }

    /// The shipped pattern where a period record names an identifier that no
    /// bind in the same resource ever bound. The identifier keeps its
    /// uninitialised state, so the frame gate leaves it alone.
    fn a_period_for_an_unbound_identifier_leaves_it_disabled() {
        let resolved = resolve(&[period(300, 18)]);
        let state = resolved.id(300).unwrap();
        assert_eq!(state.frame_set, None);
        assert_eq!(state.period, 18);
        assert_eq!(state.state, UNINITIALIZED_STATE);
        assert!(!state.advances());
        assert!(resolved.issues.is_empty());
    }

    /// A bind before any append binds an empty set, which is neither a frame
    /// nor a defect. It must not invent a frame or a period.
    fn a_bind_before_any_append_binds_an_empty_set() {
        let resolved = resolve(&[bind(300)]);
        assert_eq!(resolved.frame_sets.len(), 1);
        assert!(resolved.frame_sets[0].frames.is_empty());
        let state = resolved.id(300).unwrap();
        assert_eq!(state.frame_set, Some(0));
        assert_eq!(state.period, 0);
        assert!(!state.advances());
    }

    /// The set array holds 512 sets. A stream that asks for a 513th is refused
    /// rather than allowed to run past the array as the original would.
    fn the_five_hundred_and_thirteenth_frame_set_is_refused() {
        let mut records = Vec::new();
        for index in 0..FRAME_SET_CAPACITY + 1 {
            records.push(append(index as i16 % 1000 + 1));
            records.push(bind(index as i16 % 512));
        }
        let resolved = resolve(&records);
        assert_eq!(resolved.frame_sets.len(), FRAME_SET_CAPACITY);
        assert_eq!(
            resolved.issues,
            vec![
                AuthoringIssue::FrameSetCapacityExhausted { chunk_offset: 0 },
                AuthoringIssue::FrameSetCapacityExhausted { chunk_offset: 0 },
            ]
        );
        // The final bind found no set to bind to and changed nothing.
        assert_eq!(resolved.id(0).unwrap().frame_set, Some(0));
    }

    /// Walking a synthetic container keeps the records in chunk order, because
    /// order carries the meaning.
    #[test]
    fn walks_a_container_in_chunk_order() {
        let mut bytes = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for part in [
            append_chunk(10, 20),
            append_chunk(11, 16),
            control_chunk(b"BMID", 330, 0),
            control_chunk(b"BSEC", 330, 91),
            control_chunk(b"BMEN", 330, 2),
        ] {
            bytes.extend_from_slice(&part);
        }
        // A neighbouring world chunk that must be ignored by this walk.
        let start = bytes.len();
        bytes.extend_from_slice(&[b'R', b'E', b'V', 0, 12, 0, 0, 0, b'1', b'.', b'0', 0]);
        assert_eq!(bytes.len(), start + 12);
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&20_u32.to_le_bytes());

        let file = bwd::parse(&bytes).unwrap();
        let records = authoring_records(&bytes, &file).unwrap();
        assert_eq!(records.len(), 5);
        assert_eq!(records[0].chunk_offset(), 12);
        assert!(matches!(records[0], AuthoringRecord::Append(_)));
        assert!(matches!(records[2], AuthoringRecord::Bind(_)));
        assert!(matches!(records[4], AuthoringRecord::Mode(_)));

        let resolved = resolve_file(&bytes, &file).unwrap();
        assert_eq!(resolved.frame_sets.len(), 1);
        assert_eq!(resolved.frame_sets[0].frames.len(), 2);
        let state = resolved.id(330).unwrap();
        assert_eq!(state.period, 91);
        assert_eq!(state.mode, 2);
        assert_eq!(resolved.multi_frame_ids(), 1);
    }

    /// A malformed record inside an otherwise valid container fails the walk
    /// rather than being skipped, so no partial registry is produced.
    #[test]
    fn a_malformed_record_fails_the_walk() {
        let mut bytes = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        bytes.extend_from_slice(&chunk(b"BMPJ", 12));
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&12_u32.to_le_bytes());

        let file = bwd::parse(&bytes).unwrap();
        assert_eq!(
            authoring_records(&bytes, &file),
            Err(ImageRegistryError::ChunkTooSmall {
                offset: 12,
                tag: "BMPJ".to_owned(),
                minimum: APPEND_MIN_CHUNK_LEN,
                actual: 12,
            })
        );
    }

    /// The identity the corpus rests on, in miniature: the identifiers with a
    /// multi-frame set are exactly the ones a period record is authored for.
    fn multi_frame_identifiers_match_the_authored_period_records() {
        let records = vec![
            append(10),
            bind(300),
            append(11),
            append(12),
            bind(301),
            bind(302),
            append(13),
            bind(303),
            period(301, 18),
            period(302, 18),
        ];
        let period_records = records
            .iter()
            .filter(|record| matches!(record, AuthoringRecord::Period(_)))
            .count();
        let resolved = resolve(&records);
        assert_eq!(resolved.frame_sets.len(), 3);
        assert_eq!(resolved.multi_frame_ids(), period_records);
        assert_eq!(resolved.ids.len(), 4);
    }

    /// **The tests' audit, 2026-12-09: 15 tests folded into one table** of
    /// independent rows (the facts of `resolve` over a list of authoring records). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn resolve_reads_its_records_as_these_rows_say() {
        run_rows(&[
            (
                "two_appends_and_a_bind_install_the_default_period",
                two_appends_and_a_bind_install_the_default_period,
            ),
            (
                "one_append_and_a_bind_install_no_period",
                one_append_and_a_bind_install_no_period,
            ),
            (
                "consecutive_binds_alias_one_frame_set",
                consecutive_binds_alias_one_frame_set,
            ),
            (
                "an_append_after_a_bind_opens_a_disjoint_set",
                an_append_after_a_bind_opens_a_disjoint_set,
            ),
            (
                "a_frame_set_accepts_thirty_two_frames_and_rejects_the_thirty_third",
                a_frame_set_accepts_thirty_two_frames_and_rejects_the_thirty_third,
            ),
            (
                "binds_accept_the_last_identifier_and_reject_both_ends",
                binds_accept_the_last_identifier_and_reject_both_ends,
            ),
            (
                "an_out_of_range_period_target_is_reported_without_a_write",
                an_out_of_range_period_target_is_reported_without_a_write,
            ),
            (
                "an_authored_period_of_zero_falls_back_to_the_default",
                an_authored_period_of_zero_falls_back_to_the_default,
            ),
            (
                "an_authored_period_overwrites_the_default_and_forces_mode_one",
                an_authored_period_overwrites_the_default_and_forces_mode_one,
            ),
            (
                "a_mode_record_changes_only_the_mode",
                a_mode_record_changes_only_the_mode,
            ),
            (
                "an_out_of_range_mode_target_is_rejected",
                an_out_of_range_mode_target_is_rejected,
            ),
            (
                "a_period_for_an_unbound_identifier_leaves_it_disabled",
                a_period_for_an_unbound_identifier_leaves_it_disabled,
            ),
            (
                "a_bind_before_any_append_binds_an_empty_set",
                a_bind_before_any_append_binds_an_empty_set,
            ),
            (
                "the_five_hundred_and_thirteenth_frame_set_is_refused",
                the_five_hundred_and_thirteenth_frame_set_is_refused,
            ),
            (
                "multi_frame_identifiers_match_the_authored_period_records",
                multi_frame_identifiers_match_the_authored_period_records,
            ),
        ]);
    }

    // ----- the runtime clock -------------------------------------------------

    fn frame_record(image_id: i16) -> ImageAppendRecord {
        ImageAppendRecord {
            chunk_offset: 0,
            image_id,
            form: ImageReferenceForm::Direct,
            name: String::new(),
            name_unterminated: false,
        }
    }

    /// One identifier, `id`, on a set of `frames` images, with the given period
    /// and mode and an enabled state.
    fn clocked(id: u16, frames: &[i16], period: u16, mode: i16) -> RegistryClock {
        RegistryClock::new(&RegistryAuthoring {
            frame_sets: vec![FrameSet {
                index: 0,
                frames: frames.iter().copied().map(frame_record).collect(),
            }],
            ids: vec![RegistryIdState {
                registry_id: id,
                frame_set: Some(0),
                frame: 0,
                period,
                mode,
                state: 0,
            }],
            issues: Vec::new(),
        })
    }

    /// **Tick zero cannot start a clock.** The pass writes the current tick
    /// into a zero timestamp and then subtracts it; at tick zero that leaves
    /// zero, which the next pass reads as "not started" again. The mission
    /// clock is never zero when anything spawns, so this is a property of the
    /// compare and not something to work around.
    #[test]
    fn tick_zero_never_starts_a_clock() {
        let mut clock = clocked(3, &[10, 11, 12], 10, LOOPING_MODE);
        clock.advance(0);
        clock.advance(0);
        clock.advance(10);
        assert_eq!(clock.frame(3), Some(0), "still not started");
        clock.advance(20);
        assert_eq!(clock.frame(3), Some(1), "started at ten, stepped at twenty");
    }

    /// The gate: a disabled identifier, a zero mode and a zero period each skip
    /// the advance entirely.
    #[test]
    fn the_clock_skips_what_the_gate_skips() {
        let mut idle = clocked(3, &[10, 11], 10, 0);
        idle.advance(100);
        idle.advance(200);
        assert_eq!(idle.frame(3), Some(0), "mode 0 never advances");

        let mut unperiodic = clocked(3, &[10, 11], 0, 1);
        unperiodic.advance(100);
        unperiodic.advance(200);
        assert_eq!(unperiodic.frame(3), Some(0), "period 0 never advances");

        let disabled = RegistryClock::new(&RegistryAuthoring::default());
        assert_eq!(
            disabled.frame(3),
            None,
            "an unbound identifier shows nothing"
        );
        assert_eq!(disabled.frames_shown(3), 0);
    }

    /// **A zero timestamp starts counting at that update.** The first advance
    /// after a rewind moves nothing, and the first frame is shown for one full
    /// period before the set steps.
    #[test]
    fn a_zero_timestamp_starts_counting_at_the_next_update() {
        let mut clock = clocked(3, &[10, 11, 12], 10, LOOPING_MODE);
        clock.advance(5_000);
        assert_eq!(clock.frame(3), Some(0), "nothing elapsed yet");
        clock.advance(5_009);
        assert_eq!(clock.frame(3), Some(0));
        clock.advance(5_010);
        assert_eq!(clock.frame(3), Some(1));
        // Rewinding writes the zero back, so the same holds again from here.
        clock.rewind(3, 0);
        clock.advance(9_000);
        assert_eq!(clock.frame(3), Some(0));
        clock.advance(9_010);
        assert_eq!(clock.frame(3), Some(1));
    }

    /// The divide truncates and the remainder is kept: 25 ticks at a period of
    /// 10 is two steps and five ticks carried, so the third step lands at 30
    /// and not at 35.
    #[test]
    fn the_divide_truncates_and_the_remainder_carries() {
        let mut clock = clocked(3, &[10, 11, 12, 13, 14, 15], 10, LOOPING_MODE);
        clock.advance(100);
        clock.advance(125);
        assert_eq!(clock.frame(3), Some(2));
        clock.advance(129);
        assert_eq!(clock.frame(3), Some(2), "nine ticks since the last step");
        clock.advance(130);
        assert_eq!(clock.frame(3), Some(3), "the fifth carried tick counts");
        // A clock that runs backwards leaves everything alone.
        clock.advance(50);
        assert_eq!(clock.frame(3), Some(3));
    }

    /// The wrap tests the slot the step reaches, not the set's length: a set
    /// of three frames in a 32-slot array wraps at the fourth slot.
    #[test]
    fn a_set_wraps_at_its_first_empty_slot() {
        let mut clock = clocked(3, &[10, 11, 12], 10, LOOPING_MODE);
        assert_eq!(clock.frames_shown(3), 3);
        clock.advance(100);
        let mut seen = Vec::new();
        for tick in (110..=170).step_by(10) {
            clock.advance(tick);
            seen.push(clock.frame(3).unwrap());
        }
        assert_eq!(seen, [1, 2, 0, 1, 2, 0, 1]);
        // A hole in the middle ends the set there, as the runtime reads it.
        let mut holed = clocked(3, &[10, 0, 12], 10, LOOPING_MODE);
        assert_eq!(holed.frames_shown(3), 1);
        holed.advance(100);
        holed.advance(110);
        assert_eq!(holed.frame(3), Some(0), "slot 1 is empty, so back to 0");
    }

    /// **Mode 2 clears when the frame lands below where it started**, and lands
    /// on 0 regardless of where the steps left it. After that the identifier
    /// never moves again.
    #[test]
    fn a_play_once_set_stops_on_its_first_frame_after_wrapping() {
        let mut clock = clocked(3, &[10, 11, 12, 13], 10, PLAY_ONCE_MODE);
        clock.advance(100);
        clock.advance(130);
        assert_eq!(clock.frame(3), Some(3), "on its last frame, still mode 2");
        assert_eq!(clock.state(3).map(|s| s.mode), Some(2));
        // Five steps from frame 3 would land on 0 then 1 2 3 0 → 0 anyway;
        // three steps land on 2, below 3, so the clear fires and writes 0.
        clock.advance(160);
        assert_eq!(clock.frame(3), Some(0));
        assert_eq!(clock.state(3).map(|s| s.mode), Some(0));
        clock.advance(1_000);
        assert_eq!(clock.frame(3), Some(0), "stopped");

        // A step that does not cross the wrap leaves mode 2 in place.
        let mut running = clocked(3, &[10, 11, 12, 13], 10, PLAY_ONCE_MODE);
        running.advance(100);
        running.advance(110);
        assert_eq!(running.frame(3), Some(1));
        assert_eq!(running.state(3).map(|s| s.mode), Some(2));
    }

    /// The frame setter's three refusals: a disabled identifier, an empty slot,
    /// and an out-of-range identifier; and its one substitution, 32 read as 0.
    #[test]
    fn the_rewind_checks_the_slot_before_writing() {
        let mut clock = clocked(3, &[10, 11, 12], 10, LOOPING_MODE);
        clock.advance(100);
        clock.advance(110);
        assert_eq!(clock.frame(3), Some(1));
        clock.rewind(3, 5);
        assert_eq!(clock.frame(3), Some(1), "slot 5 holds no image: no write");
        clock.rewind(3, 2);
        assert_eq!(clock.frame(3), Some(2));
        clock.rewind(3, 40);
        assert_eq!(clock.frame(3), Some(0), "32 or more reads as 0");
        clock.rewind(600, 0);
        clock.rewind(9, 0); // unbound: state -2, refused
        assert_eq!(clock.frame(9), None);
    }

    /// The mode setter writes the mode unless nothing ever bound the
    /// identifier, and supplies the default period either way.
    #[test]
    fn the_mode_setter_defaults_the_period_inside_itself() {
        let mut clock = clocked(3, &[10, 11], 0, 0);
        clock.set_mode(3, PLAY_ONCE_MODE);
        assert_eq!(
            clock.state(3).map(|s| (s.mode, s.period)),
            Some((2, DEFAULT_MULTI_FRAME_PERIOD))
        );
        let mut kept = clocked(3, &[10, 11], 18, 0);
        kept.set_mode(3, LOOPING_MODE);
        assert_eq!(kept.state(3).map(|s| (s.mode, s.period)), Some((1, 18)));
        // An uninitialised identifier takes the period and not the mode.
        let mut unbound = RegistryClock::new(&RegistryAuthoring::default());
        unbound.set_mode(3, LOOPING_MODE);
        assert_eq!(
            unbound.state(3).map(|s| (s.mode, s.period, s.state)),
            Some((0, DEFAULT_MULTI_FRAME_PERIOD, UNINITIALIZED_STATE))
        );
    }
}
